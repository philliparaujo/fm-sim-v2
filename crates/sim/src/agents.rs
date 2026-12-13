//! Decisions, run at 10 Hz. Each player turns his job and what he sees into a
//! movement goal; the QB also decides when and where to throw.
//!
//! The passing game (Phase 2) lives in its own modules: the QB's pocket and
//! read in `qb`, coverage technique in `coverage`, and the ball in the air
//! in `passing`. What's here:
//! - Receivers run their route paths, carrying through each break the speed
//!   their body can turn at (more for better route runners). Anyone tracking a thrown ball goes to
//!   where he can meet it on its arc (in stride if he can).
//! - Blockers stay between their man and the QB (pass) or drive their man
//!   away from the run's aiming point (run), picking up free rushers.
//! - Rushers attack the QB, working around a blocker toward their lane.
//! - Pursuers take intercept angles; the ball carrier picks the heading
//!   (of 17) that gains the most ground without running into a tackler who
//!   can get there first.
//!
//! Still Phase 1 placeholders: blocking and shedding (Phase 3) and the ball
//! carrier (Phase 4).

use crate::coverage;
use crate::math::{Vec2, cos, side_sign, sin};
use crate::passing;
use crate::play::{BlockKind, Job, Phase, Play};
use crate::playbook::OffensePlay;
use crate::players::{DEFENSE, Goal, OFFENSE, ON_FIELD, Side};
use crate::qb;
use crate::units::{DT, FIELD_WIDTH};

/// Odds a blocked defender sheds his block, per decision (0.1 s), at equal force.
const SHED_PASS_RUSH: f32 = 0.03;
const SHED_RUN: f32 = 0.04;

pub(crate) fn think(p: &mut Play) {
    promote_pending(p);
    advance_routes(p);
    retarget_blocks(p);
    shed_blocks(p);
    for i in 0..ON_FIELD {
        p.players.goal[i] = decide(p, i);
    }
    if p.phase == Phase::Backfield && p.holder == Some(p.qb) && p.is_pass() {
        qb::think(p);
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

/// A receiver moves on to his next waypoint once he's on top of this one
/// or past it.
fn advance_routes(p: &mut Play) {
    for i in OFFENSE {
        let pos = p.players.pos[i];
        if let Job::Route { route, next, .. } = &mut p.job[i] {
            while *next + 1 < route.points.len() {
                let at = route.points[*next];
                let from = if *next == 0 {
                    route.start
                } else {
                    route.points[*next - 1]
                };
                let passed = (pos - at).dot(at - from) > 0.0;
                if pos.distance(at) >= 0.5 && !passed {
                    break;
                }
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
            // Feet set while he throws.
            Phase::Backfield if p.windup.is_some() => Some(Goal::arrive(me)),
            Phase::Backfield if p.is_pass() => Some(Goal::arrive(p.pocket)),
            Phase::Backfield => Some(Goal::arrive(p.qb_mesh)),
            _ => None,
        },
        Job::Route { route, next, start } => {
            if p.tick < *start {
                return Some(Goal::arrive(route.start));
            }
            let ph = p.players.phys[i];
            let exit = route.break_speed(*next, ph.speed, ph.cut, p.players.skills[i].route);
            Some(Goal::with_speed(route.points[*next], exit))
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
        Job::Man { man, cushion } => Some(coverage::man_goal(p, i, *man, *cushion)),
        Job::Zone(z) => Some(coverage::zone_goal(p, z)),
        Job::PlayBall => Some(if p.phase == Phase::Air {
            play_ball_goal(p, i)
        } else {
            pursue_goal(p, i)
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

/// Go meet the ball on its arc: in stride for a receiver who can, otherwise
/// at the earliest point he can get his hands to, arriving as it does.
fn play_ball_goal(p: &Play, i: usize) -> Goal {
    let me = p.players.pos[i];
    let speed = p.players.phys[i].speed * p.players.speed_scale[i];
    let m = passing::meet_ball(
        &p.ball,
        me,
        p.players.vel[i],
        speed,
        p.players.phys[i].cut,
        &p.players.skills[i],
        Side::of(i) == Side::Offense,
    );
    if m.in_stride {
        Goal::with_speed(m.point, p.players.vel[i].length())
    } else {
        Goal::with_speed(m.point, me.distance(m.point) / m.at.max(DT))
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
