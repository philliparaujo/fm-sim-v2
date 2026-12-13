//! Decisions, run at 10 Hz. Each player turns his job and what he sees into a
//! movement goal; the QB also decides when and where to throw.
//!
//! These are Phase 1 behaviors, simple on purpose but built on the real
//! geometry, so later phases replace them one system at a time:
//! - QB: drops to his pocket spot, slides away from free rushers, works his
//!   progression, and throws when a receiver's projected separation clears a
//!   bar that lowers the longer he holds the ball. Under heavy pressure or
//!   late, he throws to the best option or throws it away.
//! - Receivers run their route paths; the target plays the ball.
//! - Blockers stay between their man and the QB (pass) or drive their man
//!   away from the run's aiming point (run), picking up free rushers.
//! - Rushers attack the QB, working around a blocker toward their lane.
//! - Man defenders trail their receiver with leverage and a shrinking
//!   cushion; zone defenders sink to a landmark and shade the most dangerous
//!   receiver in their area.
//! - Pursuers take intercept angles; the ball carrier picks the heading
//!   (of 17) that gains the most ground without running into a tackler who
//!   can get there first.

use crate::math::{Vec2, cos, lerp, side_sign, sin};
use crate::play::{BlockKind, Job, Phase, Play, trajectory_for};
use crate::playbook::OffensePlay;
use crate::playbook::PASS_CONCEPTS;
use crate::players::{DEFENSE, Goal, OFFENSE, ON_FIELD, Side};
use crate::units::{DT, FIELD_WIDTH};

/// Odds a blocked defender sheds his block, per decision (0.1 s), at equal force.
const SHED_PASS_RUSH: f32 = 0.03;
const SHED_RUN: f32 = 0.04;
/// Seconds a defender takes to break on a thrown ball, as the QB judges it.
const REACT_TO_THROW: f32 = 0.4;
/// How open a receiver must look (yards a defender stays from the catch point)
/// to throw: high at first, lowering as the QB holds the ball, then whatever
/// is best under pressure.
const OPEN_EARLY: f32 = 2.0;
const OPEN_DECAY: f32 = 0.6;
const OPEN_LATE: f32 = 0.6;
const OPEN_DESPERATE: f32 = 0.0;

pub(crate) fn think(p: &mut Play) {
    promote_pending(p);
    advance_routes(p);
    retarget_blocks(p);
    shed_blocks(p);
    for i in 0..ON_FIELD {
        p.players.goal[i] = decide(p, i);
    }
    if p.phase == Phase::Backfield && p.holder == Some(p.qb) && p.is_pass() {
        qb_read(p);
    }
}

fn promote_pending(p: &mut Play) {
    for i in 0..ON_FIELD {
        if let Some((at, _)) = p.pending[i]
            && p.tick >= at
        {
            let (_, job) = p.pending[i].take().expect("checked above");
            p.job[i] = job;
        }
    }
    // A man defender whose man stays in to block comes after the QB instead.
    if p.phase == Phase::Backfield {
        for d in DEFENSE {
            if let Job::Man { man, .. } = p.job[d]
                && matches!(p.job[man], Job::Block { .. })
            {
                let lane = side_sign(p.players.pos[d].y - p.ball_y());
                p.job[d] = Job::Rush { lane };
            }
        }
    }
}

fn advance_routes(p: &mut Play) {
    for i in OFFENSE {
        let pos = p.players.pos[i];
        if let Job::Route { route, next, .. } = &mut p.job[i] {
            while *next + 1 < route.points.len() && pos.distance(route.points[*next]) < 1.0 {
                *next += 1;
            }
        }
    }
}

fn retarget_blocks(p: &mut Play) {
    for b in OFFENSE {
        let Job::Block { kind, target, .. } = p.job[b] else {
            continue;
        };
        if p.engaged[b].is_some() || p.tick < p.stun_until[b] {
            continue;
        }
        if target.is_some_and(|d| p.engaged[d].is_none()) {
            continue;
        }
        let me = p.players.pos[b];
        let range = match kind {
            BlockKind::Pass => 4.5,
            BlockKind::Run => 7.0,
        };
        let threat = |d: usize| match kind {
            BlockKind::Pass => matches!(p.job[d], Job::Rush { .. }),
            BlockKind::Run => p.players.pos[d].x - me.x > -1.5,
        };
        let pick = DEFENSE
            .filter(|&d| {
                p.engaged[d].is_none() && threat(d) && p.players.pos[d].distance(me) < range
            })
            .min_by(|&a, &c| {
                p.players.pos[a]
                    .distance(me)
                    .total_cmp(&p.players.pos[c].distance(me))
            });
        if let Job::Block { target, .. } = &mut p.job[b] {
            *target = pick;
        }
    }
}

fn shed_blocks(p: &mut Play) {
    let pass_rush = p.is_pass() && matches!(p.phase, Phase::Snap { .. } | Phase::Backfield);
    let base = if pass_rush { SHED_PASS_RUSH } else { SHED_RUN };
    for d in DEFENSE {
        if let Some(b) = p.engaged[d] {
            let ratio = p.players.phys[d].force() / p.players.phys[b].force();
            if p.rng.chance(base * ratio) {
                p.shed(d, b);
            }
        }
    }
}

fn decide(p: &Play, i: usize) -> Option<Goal> {
    if p.holder == Some(i) && p.phase == Phase::Run {
        return Some(steer(p, i));
    }
    let me = p.players.pos[i];
    match &p.job[i] {
        Job::Qb => match p.phase {
            Phase::Snap { .. } => Some(Goal::arrive(me)),
            Phase::Backfield if p.is_pass() => Some(Goal::arrive(p.pocket)),
            Phase::Backfield => Some(Goal::arrive(p.qb_mesh)),
            _ => None,
        },
        Job::Route { route, next, start } => {
            if p.tick < *start {
                return Some(Goal::arrive(route.start));
            }
            let speed = p.players.phys[i].speed;
            Some(Goal::with_speed(
                route.points[*next],
                route.exit[*next] * speed,
            ))
        }
        Job::Block {
            kind,
            target,
            anchor,
        } => Some(block_goal(p, *kind, *target, *anchor)),
        Job::Carrier => Some(if me.distance(p.mesh) > 0.8 {
            Goal::with_speed(p.mesh, 5.0)
        } else {
            Goal::through(p.aim.unwrap_or(p.mesh))
        }),
        Job::Rush { lane } => Some(rush_goal(p, i, *lane)),
        Job::Man { man, cushion } => Some(man_goal(p, *man, *cushion)),
        Job::Zone(z) => Some(zone_goal(p, z)),
        Job::PlayBall => Some(match p.pass {
            Some(pass) => {
                // Time the run so he gets there as the ball does, not early and waiting.
                let left = pass.arrive_at.saturating_sub(p.tick).max(1) as f32 * DT;
                Goal::with_speed(pass.catch, me.distance(pass.catch) / left)
            }
            None => pursue_goal(p, i),
        }),
        Job::Pursue => Some(pursue_goal(p, i)),
        Job::Escort => escort_goal(p, i),
        Job::Idle => None,
    }
}

fn qb_spot(p: &Play) -> Vec2 {
    p.players.pos[p.holder.unwrap_or(p.qb)]
}

fn block_goal(p: &Play, kind: BlockKind, target: Option<usize>, anchor: Vec2) -> Goal {
    let Some(d) = target else {
        return match kind {
            BlockKind::Pass => Goal::arrive(anchor),
            // Nobody to block nearby: climb to the second level.
            BlockKind::Run => Goal::arrive(Vec2::new(anchor.x + 3.0, anchor.y)),
        };
    };
    let them = p.players.pos[d];
    match kind {
        BlockKind::Pass => {
            let to_qb = (qb_spot(p) - them).normalized_or_zero();
            let mut spot = them + to_qb * 0.7;
            spot.x = spot.x.min(p.los_x() - 0.3);
            Goal::arrive(spot)
        }
        BlockKind::Run => {
            let lane_y = p.aim.map_or(p.ball_y(), |a| a.y);
            let away = side_sign(them.y - lane_y);
            let drive = Vec2::new(1.0, away * 0.8).normalized_or_zero();
            Goal::arrive(them + drive * 0.6)
        }
    }
}

fn rush_goal(p: &Play, i: usize, lane: f32) -> Goal {
    let me = p.players.pos[i];
    let target = qb_spot(p);
    let side_step = Vec2::new(0.0, lane);
    if p.tick < p.slip_until[i] {
        // Just beat a block: rip past it toward the lane side.
        let dir = (target - me).normalized_or_zero();
        return Goal::through(me + dir * 2.0 + side_step * 1.5);
    }
    if p.engaged[i].is_some() {
        return Goal::through(target + side_step * 1.5);
    }
    Goal::through(target)
}

fn man_goal(p: &Play, man: usize, cushion: f32) -> Goal {
    let (rp, rv) = (p.players.pos[man], p.players.vel[man]);
    let t = p.tick as f32 * DT;
    let inside = side_sign(p.ball_y() - rp.y);
    let cushion_now = (cushion - 2.5 * t).max(0.8);
    let spot = rp + rv * 0.25 + Vec2::new(cushion_now, inside * 0.7);
    Goal::with_speed(spot, rv.length())
}

fn zone_goal(p: &Play, z: &crate::defense::Zone) -> Goal {
    let deep = z.kind.is_deep();
    let threat = OFFENSE
        .filter(|&r| p.roles[r].is_eligible() && !matches!(p.job[r], Job::Block { .. }))
        .filter(|&r| p.players.pos[r].distance(z.spot) < z.radius)
        .min_by(|&a, &b| {
            let key = |r: usize| {
                let rp = p.players.pos[r];
                if deep { -rp.x } else { rp.distance(z.spot) }
            };
            key(a).total_cmp(&key(b))
        });
    let Some(r) = threat else {
        return Goal::arrive(z.spot);
    };
    let (rp, rv) = (p.players.pos[r], p.players.vel[r]);
    if deep {
        // Stay on top of the deepest receiver in the zone.
        let spot = Vec2::new((rp.x + 2.5).max(z.spot.x - 3.0), lerp(z.spot.y, rp.y, 0.65));
        Goal::with_speed(spot, rv.length())
    } else {
        let mut spot = z.spot.lerp(rp + rv * 0.3, 0.6);
        let off = spot - z.spot;
        let limit = z.radius * 0.8;
        if off.length() > limit {
            spot = z.spot + off.normalized_or_zero() * limit;
        }
        Goal::with_speed(spot, rv.length() * 0.8)
    }
}

/// Where a pursuer should run to meet the ball carrier (or the ball).
fn pursue_goal(p: &Play, i: usize) -> Goal {
    let me = p.players.pos[i];
    let Some(c) = p.holder else {
        let spot = p.pass.map_or(p.ball.pos.xy(), |pass| pass.catch);
        return Goal::through(spot);
    };
    if c == i {
        return Goal::arrive(me);
    }
    let (cp, cv) = (p.players.pos[c], p.players.vel[c]);
    let speed = p.players.phys[i].speed.max(1.0);
    let mut meet = cp;
    for _ in 0..3 {
        let t = (meet.distance(me) / speed).min(1.5);
        meet = cp + cv * t;
    }
    Goal::through(meet)
}

fn escort_goal(p: &Play, i: usize) -> Option<Goal> {
    let c = p.holder?;
    let cp = p.players.pos[c];
    let side = Side::of(c);
    let dir = side.attack_dir();
    let me = p.players.pos[i];
    let threat = side
        .opponents()
        .filter(|&d| {
            (p.players.pos[d].x - cp.x) * dir > -2.0 && p.players.pos[d].distance(cp) < 12.0
        })
        .min_by(|&a, &b| {
            let key =
                |d: usize| p.players.pos[d].distance(cp) + 0.5 * p.players.pos[d].distance(me);
            key(a).total_cmp(&key(b))
        });
    Some(match threat {
        Some(d) => {
            let dp = p.players.pos[d];
            Goal::arrive(dp + (cp - dp).normalized_or_zero() * 0.6)
        }
        None => Goal::with_speed(cp + Vec2::new(dir * 4.0, 0.0), p.players.vel[c].length()),
    })
}

/// Picks the ball carrier's heading: of 17 headings within 80° of straight
/// ahead, the one that gains the most ground before a tackler can meet him
/// there, with a little credit for open space and for keeping his line.
fn steer(p: &Play, c: usize) -> Goal {
    const SAMPLES: [f32; 6] = [0.2, 0.4, 0.6, 0.85, 1.1, 1.4];
    let side = Side::of(c);
    let dir = side.attack_dir();
    let me = p.players.pos[c];
    let speed = p.players.phys[c].speed;
    let heading_now = p.players.vel[c].normalized_or_zero();
    let design = match p.setup.offense.play {
        OffensePlay::Run { .. } if side == Side::Offense && me.x < p.los_x() + 1.5 => p.aim,
        _ => None,
    };
    // How long each tackler needs to reach a point.
    let reach = |d: usize, q: Vec2| {
        let mut t = p.players.pos[d].distance(q) / p.players.phys[d].speed;
        if p.engaged[d].is_some() {
            t += 0.6;
        }
        if p.tick < p.stun_until[d] {
            t += 0.5;
        }
        t
    };
    let mut best = (f32::NEG_INFINITY, Vec2::new(dir, 0.0));
    for k in 0..17 {
        let angle = (-80.0 + 10.0 * k as f32).to_radians();
        let heading = Vec2::new(dir * cos(angle), sin(angle));
        let mut gained = 0.0;
        let mut space = 0.0;
        for t in SAMPLES {
            let q = me + heading * (speed * t);
            if q.y < 0.5 || q.y > FIELD_WIDTH - 0.5 {
                break;
            }
            let margin = side
                .opponents()
                .map(|d| reach(d, q) - t)
                .fold(f32::INFINITY, f32::min);
            if margin < 0.0 {
                break;
            }
            gained = (q.x - me.x) * dir;
            space = margin.min(1.0);
        }
        let mut score = gained + space + 0.4 * heading.dot(heading_now);
        if let Some(aim) = design {
            let q = me + heading * speed * 0.6;
            score -= (q.y - aim.y).abs() * 0.4;
        }
        if score > best.0 {
            best = (score, heading);
        }
    }
    Goal::through(me + best.1 * 5.0)
}

/// What the QB sees when he looks at a receiver: projected separation at the
/// spot the ball would meet him.
struct Look {
    receiver: usize,
    open: f32,
    catch: Vec2,
}

fn look(p: &Play, r: usize) -> Option<Look> {
    let Job::Route { route, next, .. } = &p.job[r] else {
        return None;
    };
    let from = p.players.pos[p.qb];
    let rp = p.players.pos[r];
    let speed = p.players.phys[r].speed * 0.92;
    let mut catch = rp;
    let mut flight = 0.5;
    for _ in 0..3 {
        catch = route.predict(*next, rp, speed, flight + 0.1);
        let d = from.distance(catch);
        flight = trajectory_for(d).flight_time(d);
    }
    // A defender either keeps going the way he's moving (a trailing man
    // defender) or breaks on the ball once he reads the throw.
    let open = DEFENSE
        .map(|d| {
            let (dp, dv) = (p.players.pos[d], p.players.vel[d]);
            let carry_on = (dp + dv * flight).distance(catch);
            let break_on =
                dp.distance(catch) - p.players.phys[d].speed * (flight - REACT_TO_THROW).max(0.0);
            carry_on.min(break_on)
        })
        .fold(f32::INFINITY, f32::min);
    Some(Look {
        receiver: r,
        open,
        catch,
    })
}

fn qb_read(p: &mut Play) {
    let OffensePlay::Pass { concept } = p.setup.offense.play else {
        return;
    };
    let concept = &PASS_CONCEPTS[concept];
    let t = p.tick as f32 * DT;
    let me = p.players.pos[p.qb];

    let free_rusher = DEFENSE
        .filter(|&d| p.engaged[d].is_none())
        .min_by(|&a, &b| {
            p.players.pos[a]
                .distance(me)
                .total_cmp(&p.players.pos[b].distance(me))
        });
    let pressure = free_rusher.map_or(f32::INFINITY, |d| p.players.pos[d].distance(me));
    if let Some(d) = free_rusher
        && pressure < 3.5
    {
        let away = (me - p.players.pos[d]).normalized_or_zero();
        let mut spot = me + away * 1.5;
        spot.x = spot.x.clamp(p.los_x() - 11.0, p.los_x() - 3.0);
        spot.y = spot.y.clamp(p.ball_y() - 6.0, p.ball_y() + 6.0);
        p.pocket = spot;
    }
    if t < concept.read_at {
        return;
    }
    let held = t - concept.read_at;
    if p.progression.is_empty() {
        if held > 2.0 {
            p.throw_away();
        }
        return;
    }

    let current = p.progression[p.read_index % p.progression.len()];
    let need = (OPEN_EARLY - OPEN_DECAY * held).max(OPEN_LATE);
    if let Some(l) = look(p, current)
        && l.open >= need
    {
        p.throw(l.receiver, l.catch);
        return;
    }
    if (p.tick - p.read_since) as f32 * DT >= 0.6 {
        p.read_index = (p.read_index + 1) % p.progression.len();
        p.read_since = p.tick;
    }

    let late = t > 4.5;
    if pressure < 1.6 || late {
        let best = p
            .progression
            .clone()
            .into_iter()
            .filter_map(|r| look(p, r))
            .max_by(|a, b| a.open.total_cmp(&b.open));
        match best {
            Some(l) if l.open >= OPEN_DESPERATE => p.throw(l.receiver, l.catch),
            _ if (late || pressure < 1.2) && p.rng.chance(0.5) => p.throw_away(),
            _ => {}
        }
    }
}
