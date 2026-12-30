//! Decisions, run at 10 Hz. Each player turns his job and what he sees into a
//! movement goal; the QB also decides when and where to throw.
//!
//! The passing game (Phase 2) lives in its own modules: the QB's pocket and
//! read in `qb`, coverage technique in `coverage`, and the ball in the air
//! in `passing`. What's here:
//! - Receivers run their route paths, carrying through each break the speed
//!   their body can turn at (more for better route runners), steering
//!   along each leg as a line ([`crate::playbook::Route::goal`]). Anyone
//!   tracking a thrown ball goes to where he can meet it on its arc (in
//!   stride if he can).
//! - Blocks are contests (`trench`): pass blockers set between their man
//!   and the QB and give ground as he wins; rushers work around their
//!   blocker on their move's side; free blockers help a neighbor; a back
//!   checking for the blitz picks up a free rusher or chips on his way out.
//!   Run blockers meet their man where he's going (`LEAD_CAP`) and drive
//!   him away from the aiming point; whoever has nobody climbs to the nearest free defender ahead; pullers
//!   (`run_game`) cross to the hole and take whoever shows. On a draw the
//!   free linemen just show pass.
//! - Rushers attack the QB, edge rushers by the arc (a looping end on a
//!   stunt goes inside first; a rusher fooled by a draw stays after the
//!   QB); run defenders fit their gaps (`run_game`). A player losing a run
//!   block gives ground (`trench::give_ground`).
//! - The designed ball carrier heads for the mesh until he has the ball.
//! - Pursuers take intercept angles (the point where they'd meet the
//!   carrier if both hold their line, `PURSUIT_HORIZON`); the ball carrier picks the heading
//!   (of 17) that gains the most ground without running into a tackler who
//!   can get there first, counting the open ground upfield of where that
//!   lane runs out (`TURN_UP`), misjudged by his `vision`. The designed hole pulls
//!   him only while it's open (`DESIGN_OPEN`). He runs flat out into
//!   daylight and throttles back (`PATIENCE`) when his lane closes within
//!   `OPEN_LANE` seconds, so he can cut. A scrambling QB runs the same way.
//! - Receivers run-blocking in space stalk: they set up between their man
//!   and the ball (`STALK`) and mirror him instead of charging. Backs and
//!   tight ends attack their man (a kick-out, a lead block).
//! - Duels with the ball carrier are in `duel`.
//! - Nobody but the ball carrier runs out of the field of play: a goal past
//!   a boundary pulls up just inside it ([`in_field`]).
//! - Kick plays (`kicking`): cover men run their lanes to the ball,
//!   returners get under it, and return blockers set up, then block like
//!   run blockers once there's a returner (dropping a man who's got behind
//!   them). On a dynamic kickoff nobody else moves until the ball is down.

use crate::coverage;
use crate::defense::{Zone, ZoneKind};
use crate::duel;
use crate::kicking;
use crate::math::{Vec2, cos, side_sign, sin};
use crate::passing;
use crate::personnel::Role;
use crate::play::{BlockKind, Flea, Job, Phase, Play};
use crate::playbook::{
    Coverage, OffensePlay, PASS_CONCEPTS, PassTrick, Route, RouteKind, RunScheme,
};
use crate::players::{DEFENSE, Goal, OFFENSE, ON_FIELD, Position, Side};
use crate::qb;
use crate::run_game;
use crate::slide;
use crate::trench;
use crate::units::{DT, FIELD_WIDTH, TOTAL_LENGTH};

/// A back checking for the blitz picks up a free rusher this close to him
/// or the QB, and chips an engaged one this close.
/// The average player's; each has his own (`Skills::pickup`).
pub(crate) const PICKUP_RANGE: f32 = 4.0;
/// How often a man defender whose man stays in to block rushes the QB,
/// rather than dropping into the middle (always in Cover 0).
const GREEN_DOG: f32 = 0.65;
/// When a blocker with nobody to block leaks out: seconds after the snap,
/// and after the passer starts reading (a deep shot keeps him in longer),
/// and how far from the passer (yards) every free rusher must be.
const LEAK_AT: f32 = 2.4;
const LEAK_AFTER: f32 = 1.2;
const LEAK_CLEAR: f32 = 7.0;
const PICKUP_QB_RANGE: f32 = 5.0;
const CHIP_RANGE: f32 = 1.8;
/// A free pass blocker goes to help on a rusher this close.
/// The average player's; each has his own (`Skills::help_range`).
pub(crate) const HELP_RANGE: f32 = 3.0;
/// Pursuers aim where they'd meet the ball carrier at most this far ahead
/// (seconds).
/// The average player's; each has his own (`Skills::pursuit`).
pub(crate) const PURSUIT_HORIZON: f32 = 2.0;
/// How far inside the boundary (yards) a goal past it pulls up.
const IN_FIELD: f32 = 0.5;
/// A spy: yards past the line, closer once the passer is out of the
/// pocket, and how near the line (yards behind it) the passer is when he
/// comes for him whatever he makes of it.
const SPY_DEPTH: f32 = 7.0;
const SPY_CLOSE: f32 = 4.0;
const SPY_LINE: f32 = 1.5;
/// A contain rusher level with the passer (`CONTAIN_DEPTH` in front of him
/// or deeper) aims this far short of him and this far outside him (yards)
/// until he's `CONTAIN_CLOSE` away.
const CONTAIN_SHORT: f32 = 0.0;
const CONTAIN_WIDE: f32 = 1.4;
const CONTAIN_CLOSE: f32 = 2.5;
const CONTAIN_DEPTH: f32 = 1.5;
/// A ball carrier runs flat out when his lane stays clear for `OPEN_LANE`
/// seconds or more, and down to `PATIENCE` of his speed when it's shut.
const OPEN_LANE: f32 = 0.4;
/// The average player's; each has his own (`Skills::throttle`).
pub(crate) const PATIENCE: f32 = 0.8;
/// The designed lane pulls a back fully when it gains this many yards, and
/// a fifth as hard when it's filled.
const DESIGN_OPEN: f32 = 3.0;
/// A receiver stalk-blocking sets up this far from his man, on his way to
/// the ball.
const STALK: f32 = 1.0;
/// A run blocker on his way to a defender aims where the defender will be
/// when he gets there, looking at most this far ahead (seconds).
/// The average player's; each has his own (`Skills::lead`).
pub(crate) const LEAD_CAP: f32 = 0.6;

pub(crate) fn think(p: &mut Play) {
    p.release_screen();
    promote_pending(p);
    advance_routes(p);
    retarget_blocks(p);
    check_release(p);
    trench::help(p);
    for d in trench::reps(p) {
        if let Some(b) = p.engaged[d] {
            p.shed(d, b);
        }
    }
    if let Some(h) = p.holder
        && Side::of(h) == Side::Offense
    {
        let err = run_game::VISION_ERROR * (1.0 - p.players.skills[h].vision);
        for k in 0..p.vision_noise.len() {
            p.vision_noise[k] = err * p.rng.normal();
        }
    }
    if p.falling() {
        // The play is over but for landing.
        for i in 0..ON_FIELD {
            p.players.goal[i] = decide(p, i);
        }
        return;
    }
    slide::consider(p);
    duel::commit(p);
    for i in 0..ON_FIELD {
        p.players.goal[i] = decide(p, i).map(|g| if p.holder == Some(i) { g } else { in_field(g) });
    }
    if p.phase == Phase::Backfield && p.holder == Some(p.qb) && p.is_pass() && p.wrap.is_none() {
        qb::think(p);
    }
}

/// Nobody but the ball carrier heads out of the field of play: a goal past
/// a sideline or an end line (a deep man staying over a route into the end
/// zone, a pursuit angle on a ball sailing out) pulls up `IN_FIELD` inside
/// it.
fn in_field(g: Goal) -> Goal {
    let point = Vec2::new(
        g.point.x.clamp(IN_FIELD, TOTAL_LENGTH - IN_FIELD),
        g.point.y.clamp(IN_FIELD, FIELD_WIDTH - IN_FIELD),
    );
    if point == g.point {
        g
    } else {
        Goal::arrive(point)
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
    if p.phase == Phase::Backfield {
        coverage::carry(p);
        if p.is_pass() {
            coverage::plaster(p);
            leak_out(p);
        }
    }
    // A man defender whose man stays in to block comes after the QB
    // instead, or robs the middle.
    if p.phase == Phase::Backfield {
        for d in DEFENSE {
            if let Job::Man { man, .. } = p.job[d]
                && matches!(
                    p.job[man],
                    Job::Block {
                        kind: BlockKind::Pass,
                        ..
                    }
                )
            {
                let all_out = p.setup.defense.coverage == Coverage::Cover0;
                if !all_out && !p.rng.chance(GREEN_DOG) {
                    let middle = Zone::new(ZoneKind::Middle, p.ball_y(), p.los_x());
                    p.job[d] = Job::Zone(middle);
                    continue;
                }
                let y = p.players.pos[d].y;
                let lane = side_sign(y - p.ball_y());
                let edge = p.outside_tackles(y);
                p.job[d] = Job::Rush {
                    lane,
                    edge,
                    via: None,
                };
            }
        }
    }
}

/// A back or tight end kept in to block with nobody to block slips out (at `LEAK_AT`) as a checkdown instead of standing there: nobody
/// free is coming near the passer, and he isn't helping on a block.
fn leak_out(p: &mut Play) {
    let t = p.tick as f32 * DT;
    let read_at = match p.setup.offense.play {
        OffensePlay::Pass { concept } => PASS_CONCEPTS[concept].read_at,
        _ => return,
    };
    if t < LEAK_AT.max(read_at + LEAK_AFTER) || p.scramble || p.trick() == PassTrick::Screen {
        return;
    }
    let qb = p.players.pos[p.qb];
    let coming = DEFENSE.clone().any(|d| {
        matches!(p.job[d], Job::Rush { .. })
            && p.engaged[d].is_none()
            && p.players.pos[d].distance(qb) < LEAK_CLEAR
    });
    if coming {
        return;
    }
    for o in OFFENSE {
        let idle = p.roles[o].is_eligible()
            && matches!(
                p.job[o],
                Job::Block {
                    kind: BlockKind::Pass,
                    target: None,
                    ..
                }
            )
            && p.engaged[o].is_none()
            && !p.contest.iter().flatten().any(|c| c.helper == Some(o));
        if !idle {
            continue;
        }
        let me = p.players.pos[o];
        let dy = me.y - p.ball_y();
        let outside = if dy.abs() > 0.3 {
            side_sign(dy)
        } else {
            -side_sign(qb.y - p.ball_y() + 1e-3)
        };
        p.job[o] = Job::Route {
            route: Route::build(RouteKind::Check, me, outside, p.los_x()),
            next: 0,
            start: p.tick,
        };
        p.progression.push(o);
    }
}

/// A receiver moves on to his next waypoint once he's on top of this one
/// or past it.
fn advance_routes(p: &mut Play) {
    for i in OFFENSE {
        let pos = p.players.pos[i];
        if let Job::Route { route, next, .. } = &mut p.job[i] {
            *next = route.advance(*next, pos);
        }
    }
}

fn retarget_blocks(p: &mut Play) {
    for b in OFFENSE {
        let Job::Block {
            kind,
            target,
            anchor,
        } = p.job[b]
        else {
            continue;
        };
        if p.engaged[b].is_some() || p.tick < p.stun_until[b] {
            continue;
        }
        if kind == BlockKind::Return {
            if p.holder.is_none() && target.is_none() {
                // Setting up the return; nobody to block for yet.
                continue;
            }
            let me = p.players.pos[b];
            if let Some(d) = target
                && (p.players.pos[d].x < me.x - 2.0 || p.players.pos[d].distance(me) > 12.0)
            {
                if let Job::Block { target, .. } = &mut p.job[b] {
                    *target = None;
                }
            } else if target.is_some_and(|d| p.engaged[d].is_none()) {
                continue;
            }
        } else if target.is_some_and(|d| p.engaged[d].is_none()) {
            continue;
        }
        if kind == BlockKind::Pull {
            let pick = run_game::pull_target(p, b, anchor);
            if let Job::Block { target, .. } = &mut p.job[b] {
                *target = pick;
            }
            continue;
        }
        if kind == BlockKind::Screen {
            let pick = run_game::screen_target(p, b);
            if let Job::Block { target, .. } = &mut p.job[b] {
                *target = pick;
            }
            continue;
        }
        let me = p.players.pos[b];
        let range = match kind {
            BlockKind::Pass => 4.5,
            BlockKind::Run | BlockKind::Pull | BlockKind::Screen => 9.0,
            BlockKind::Return => 10.0,
        };
        let threat = |d: usize| match kind {
            BlockKind::Pass => matches!(p.job[d], Job::Rush { .. }),
            BlockKind::Run | BlockKind::Pull | BlockKind::Screen | BlockKind::Return => {
                p.players.pos[d].x - me.x > -1.5
            }
        };
        let pick = DEFENSE
            .filter(|&d| {
                p.engaged[d].is_none()
                    && threat(d)
                    && p.blockable(d)
                    && p.players.pos[d].distance(me) < range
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

/// A back checking for the blitz before he releases: he picks up a free
/// rusher bearing down, or chips an edge rusher on his way out.
fn check_release(p: &mut Play) {
    if !matches!(p.phase, Phase::Snap { .. } | Phase::Backfield) {
        return;
    }
    let qb_at = p.players.pos[p.qb];
    for o in OFFENSE {
        let Job::Route { route, start, .. } = &p.job[o] else {
            continue;
        };
        if route.kind != RouteKind::Check || p.tick >= *start {
            continue;
        }
        let me = p.players.pos[o];
        let free = DEFENSE.clone().find(|&d| {
            matches!(p.job[d], Job::Rush { .. })
                && p.engaged[d].is_none()
                && (p.players.pos[d].distance(me) < p.players.skills[o].pickup
                    || p.players.pos[d].distance(qb_at) < PICKUP_QB_RANGE)
                && !p
                    .job
                    .iter()
                    .any(|j| matches!(j, Job::Block { target: Some(t), .. } if *t == d))
        });
        if let Some(d) = free {
            p.job[o] = Job::Block {
                kind: BlockKind::Pass,
                target: Some(d),
                anchor: me,
            };
            continue;
        }
        for d in DEFENSE {
            if let Some(mut c) = p.contest[d]
                && c.pass
                && !c.chipped
                && p.players.pos[d].distance(me) < CHIP_RANGE
            {
                c.edge -= p.players.skills[o].chip;
                c.chipped = true;
                p.contest[d] = Some(c);
            }
        }
    }
}

fn decide(p: &Play, i: usize) -> Option<Goal> {
    if p.holder == Some(i) && p.phase == Phase::Run {
        return Some(steer(p, i));
    }
    if kicking::held(p, i) {
        return None;
    }
    if let Some(goal) = duel::wrap_goal(p, i) {
        return Some(goal);
    }
    if let Some(c) = p.contest[i]
        && !c.pass
        && c.edge < 0.0
    {
        return Some(trench::give_ground(p, i, c.blocker));
    }
    let me = p.players.pos[i];
    match &p.job[i] {
        Job::Qb => match p.phase {
            Phase::Snap { .. } => Some(Goal::arrive(me)),
            // Feet set while he throws, unless he's throwing on the move.
            Phase::Backfield if p.windup.is_some() && !p.extending => Some(Goal::arrive(me)),
            Phase::Backfield if p.scramble => Some(steer(p, i)),
            // The flea flicker's handoff first.
            Phase::Backfield if p.flea == Some(Flea::Mesh) => Some(Goal::arrive(p.qb_mesh)),
            Phase::Backfield if p.is_pass() => Some(Goal::arrive(p.pocket)),
            Phase::Backfield => Some(Goal::arrive(p.qb_mesh)),
            _ => None,
        },
        Job::Route { route, next, start } => {
            if p.tick < *start {
                return Some(Goal::arrive(route.start));
            }
            Some(route.goal(*next, me, &p.players.phys[i], p.players.skills[i].route))
        }
        Job::Block {
            kind,
            target,
            anchor,
        } => Some(block_goal(p, i, *kind, *target, *anchor)),
        // A QB keeping it by design shows pass (or steps to the play)
        // until he goes.
        Job::Carrier if i == p.qb && (p.tick < p.carrier_start || p.holder != Some(i)) => {
            Some(Goal::arrive(p.qb_mesh))
        }
        Job::Carrier if p.tick < p.carrier_start => Some(Goal::arrive(me)),
        // To the mesh until he has the ball, then for the hole.
        Job::Carrier => Some(if p.holder != Some(i) && p.toss.is_some() {
            // A toss: flat out for the sideline; the pitch leads him.
            Goal::through(p.mesh)
        } else if p.holder != Some(i) {
            Goal::with_speed(p.mesh, 5.0)
        } else {
            Goal::through(p.aim.unwrap_or(p.mesh))
        }),
        Job::Rush { lane, edge, via } => Some(rush_goal(p, i, *lane, *edge, *via)),
        Job::Fit { gap, contain } => {
            Some(run_game::fit_goal(p, i, *gap, *contain).unwrap_or_else(|| pursue_goal(p, i)))
        }
        Job::Man {
            man,
            cushion,
            snap_x,
        } => Some(coverage::man_goal(p, i, *man, *cushion, *snap_x)),
        Job::Zone(z) => Some(coverage::zone_goal(p, i, z)),
        Job::Spy => Some(spy_goal(p, i)),
        Job::PlayBall => Some(if p.phase == Phase::Air {
            play_ball_goal(p, i)
        } else {
            pursue_goal(p, i)
        }),
        Job::Pursue => Some(pursue_goal(p, i)),
        Job::Escort => escort_goal(p, i),
        Job::Recover => Some(recover_goal(p)),
        Job::Cover { lane } => {
            Some(kicking::cover_goal(p, i, *lane).unwrap_or_else(|| pursue_goal(p, i)))
        }
        Job::Field => Some(kicking::field_goal(p, i)),
        Job::Idle => None,
    }
}

/// Where the passer is: what rushers go after (a rusher fooled by a draw
/// keeps after him, or after the spot he showed pass from once he takes
/// off on a QB draw) and what pass blockers protect.
fn qb_spot(p: &Play) -> Vec2 {
    if p.draw_runner(p.qb) {
        p.qb_mesh
    } else {
        p.players.pos[p.qb]
    }
}

fn block_goal(p: &Play, b: usize, kind: BlockKind, target: Option<usize>, anchor: Vec2) -> Goal {
    let Some(d) = target else {
        return match kind {
            // On a draw the free linemen just show pass, ready to climb.
            BlockKind::Pass if p.scheme == Some(RunScheme::Draw) => Goal::arrive(anchor),
            BlockKind::Pass => {
                // Nobody coming: slide to the rusher the protection set
                // him to help on, while he's still rushing.
                if let Some(r) = p.slide[b]
                    && matches!(p.job[r], Job::Rush { .. })
                {
                    return trench::pass_set(p, b, r, qb_spot(p));
                }
                // Otherwise help on the nearest rusher in a block.
                let me = p.players.pos[b];
                let help = DEFENSE
                    .filter(|&d| p.contest[d].is_some_and(|c| c.pass))
                    .filter(|&d| p.players.pos[d].distance(me) < p.players.skills[b].help_range)
                    .min_by(|&a, &c| {
                        p.players.pos[a]
                            .distance(me)
                            .total_cmp(&p.players.pos[c].distance(me))
                    });
                match help {
                    Some(r) => trench::pass_set(p, b, r, qb_spot(p)),
                    None => Goal::arrive(anchor),
                }
            }
            // Nobody to block nearby: climb to the second level.
            BlockKind::Run => Goal::arrive(Vec2::new(anchor.x + 3.0, anchor.y)),
            BlockKind::Pull => run_game::pull_goal(p, b, anchor),
            BlockKind::Screen => run_game::screen_goal(p, b, anchor),
            BlockKind::Return => Goal::arrive(anchor),
        };
    };
    let mut them = p.players.pos[d];
    match kind {
        BlockKind::Pass => trench::pass_set(p, b, d, qb_spot(p)),
        BlockKind::Run | BlockKind::Pull | BlockKind::Screen | BlockKind::Return => {
            if p.engaged[b].is_none() {
                // Meet him where he's going, not where he is.
                let me = p.players.pos[b];
                let lead =
                    (them.distance(me) / p.players.phys[b].speed).min(p.players.skills[b].lead);
                them += p.players.vel[d] * lead;
            }
            let lane_y = match kind {
                BlockKind::Return | BlockKind::Screen => {
                    p.holder.map_or(anchor.y, |h| p.players.pos[h].y)
                }
                _ => p.aim.map_or(p.ball_y(), |a| a.y),
            };
            let away = side_sign(them.y - lane_y);
            let drive = Vec2::new(1.0, away * 0.8).normalized_or_zero();
            let me = p.players.pos[b];
            if p.engaged[b] != Some(d) {
                if p.players.position[b] == Position::Wr {
                    // A receiver's stalk block: get in his path to the ball
                    // and mirror him, rather than chase him.
                    let ball = p
                        .holder
                        .map_or(p.aim.unwrap_or(p.mesh), |h| p.players.pos[h]);
                    let dp = p.players.pos[d];
                    let spot = dp + (ball - dp).normalized_or_zero() * STALK;
                    return Goal::with_speed(spot, p.players.vel[d].length());
                }
                // Go and meet him.
                return Goal::through(them);
            }
            if let Some(c) = p.contest[d]
                && c.edge > 0.0
            {
                // He's losing it: the defender is moving him.
                return trench::give_ground(p, b, d);
            }
            // Drive him from where he has hold of him, steering toward the
            // design, never back toward his own side of him.
            let mut push = ((them - me).normalized_or_zero() + drive * 0.6).normalized_or_zero();
            push.x = push.x.max(0.3);
            Goal::through(them + push.normalized_or_zero())
        }
    }
}

/// A spy mirrors the quarterback from `SPY_DEPTH` past the line, and comes
/// for him once he sees him run (`Play::tuck`). He doesn't
/// cover anybody and he doesn't rush.
fn spy_goal(p: &Play, i: usize) -> Goal {
    let q = p.players.pos[p.qb];
    if q.x > p.los_x() - SPY_LINE {
        return pursue_goal(p, i);
    }
    let depth = if p.extending { SPY_CLOSE } else { SPY_DEPTH };
    Goal::arrive(Vec2::new(p.los_x() + depth, q.y))
}

fn rush_goal(p: &Play, i: usize, lane: f32, edge: bool, via: Option<(Vec2, u32)>) -> Goal {
    let me = p.players.pos[i];
    // An edge rusher who has beaten his man bends the corner: straight at
    // the QB, where he'll be.
    let free = p.past_block & (1 << i) != 0 && p.contest[i].is_none();
    // Keeping contain: he rushes until he's level with the passer, then
    // stays beside him and no deeper until he's close enough to take.
    if !free && p.contain & (1 << i) != 0 && p.phase == Phase::Backfield {
        let q = p.players.pos[p.qb];
        if me.x < q.x + CONTAIN_DEPTH && me.distance(q) > CONTAIN_CLOSE && !p.scramble {
            let spot = q + Vec2::new(CONTAIN_SHORT, lane * CONTAIN_WIDE);
            return match p.contest[i] {
                Some(c) => trench::rush_goal(p, &c, spot),
                None => Goal::through(spot),
            };
        }
    }
    let target = if free && !p.draw_runner(p.qb) {
        let q = p.players.pos[p.qb];
        let lead = (me.distance(q) / p.players.phys[i].speed).min(0.5);
        q + p.players.vel[p.qb] * lead
    } else {
        trench::rush_aim(me, qb_spot(p), lane, edge)
    };
    if p.tick < p.slip_until[i] {
        // Just beat a block: flatten to the QB past the blocker's hip.
        return Goal::through(target);
    }
    if let Some(c) = p.contest[i] {
        return trench::rush_goal(p, &c, target);
    }
    if let Some((point, until)) = via
        && p.tick < until
        && me.distance(point) > 0.6
    {
        return Goal::through(point);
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
/// Where the loose ball will be in a moment.
fn recover_goal(p: &Play) -> Goal {
    Goal::through(p.ball.pos.xy() + p.ball.vel.xy() * 0.3)
}

fn pursue_goal(p: &Play, i: usize) -> Goal {
    let me = p.players.pos[i];
    let Some(c) = p.holder else {
        if p.phase == Phase::Loose {
            return recover_goal(p);
        }
        let spot = p.pass.map_or(p.ball.pos.xy(), |pass| pass.catch);
        return Goal::through(spot);
    };
    if c == i {
        return Goal::arrive(me);
    }
    let (cp, cv) = (p.players.pos[c], p.players.vel[c]);
    // With nobody deep, the free safety is the last man: he keeps his depth
    // in front of a run until it gets to him.
    let last = p.setup.defense.coverage == Coverage::Cover0
        && p.phase == Phase::Run
        && p.roles[i] == Role::Fs
        && Side::of(c) == Side::Offense;
    if last && me.x - cp.x > LAST_MAN {
        let depth = me.x.max(p.los_x() + LAST_MAN_DEPTH);
        return Goal::arrive(Vec2::new(depth, cp.y + cv.y * 0.5));
    }
    let speed = p.players.phys[i].speed.max(1.0);
    let horizon = p.players.skills[i].pursuit;
    duel::approach(p, i, Goal::through(intercept(me, speed, cp, cv, horizon)))
}

/// Where a pursuer at `me` with top speed `speed` meets a runner at `cp`
/// moving at `cv`, if both hold their line: the earliest time t with
/// |cp + cv·t − me| = speed·t (up to his `horizon`, his `pursuit`). A
/// runner he can't catch, he chases toward where the runner will be at the
/// horizon (the angle that cuts him off soonest).
fn intercept(me: Vec2, speed: f32, cp: Vec2, cv: Vec2, horizon: f32) -> Vec2 {
    let d = cp - me;
    // |d + cv t|² = s² t²  →  (cv² − s²) t² + 2 d·cv t + d² = 0.
    let a = cv.length_sq() - speed * speed;
    let b = 2.0 * d.dot(cv);
    let c = d.length_sq();
    let t = if a.abs() < 1e-4 {
        if b < 0.0 { -c / b } else { horizon }
    } else {
        let disc = b * b - 4.0 * a * c;
        if disc < 0.0 {
            horizon
        } else {
            let r = disc.sqrt();
            let (t1, t2) = ((-b - r) / (2.0 * a), (-b + r) / (2.0 * a));
            let lo = t1.min(t2);
            let hi = t1.max(t2);
            if lo > 0.0 {
                lo
            } else if hi > 0.0 {
                hi
            } else {
                horizon
            }
        }
    };
    cp + cv * t.min(horizon)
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

/// Runs the ball carrier `c` along his best lane: flat out into daylight,
/// throttled back (to `PATIENCE` of his speed) when it closes within a few
/// steps, so he can still cut.
fn steer(p: &Play, c: usize) -> Goal {
    if p.sneaking(c) {
        // Head down behind his center, no looking for a lane.
        let ph = &p.players.phys[c];
        return Goal::velocity(p.players.pos[c], Vec2::new(ph.speed, 0.0), ph.cut);
    }
    let (heading, _) = lane(p, c);
    let clear = lane_time(p, c, heading);
    let ph = &p.players.phys[c];
    let open = (clear / OPEN_LANE).clamp(0.0, 1.0);
    let throttle = p.players.skills[c].throttle;
    let pace = throttle + (1.0 - throttle) * open;
    Goal::velocity(p.players.pos[c], heading * (ph.speed * pace), ph.cut)
}

/// The last man in Cover 0 waits for a run this far past the line (yards),
/// until the runner is this close to being level with him.
const LAST_MAN_DEPTH: f32 = 9.0;
const LAST_MAN: f32 = 4.0;
/// Lane samples: seconds along each heading at the runner's top speed.
const LANE_SAMPLES: [f32; 6] = [0.2, 0.4, 0.6, 0.85, 1.1, 1.4];
/// From the end of each lane, seconds straight upfield checked for open
/// ground; that ground counts at `TURN_UP` of a yard gained now, after a
/// `TURN_UP_CUT`-second cut.
const TURN_UP_SAMPLES: [f32; 3] = [0.3, 0.6, 1.0];
const TURN_UP: f32 = 0.5;
const TURN_UP_CUT: f32 = 0.15;
/// How much later (seconds) a blocked tackler gets to a spot, for the
/// runner's eye: one losing his block, and one holding his own. A passer
/// taking off runs at men in pass sets, not run blocks: his blockers don't
/// know he's going, so a rusher near his path just comes off and has him.
const BLOCKED: (f32, f32) = (1.2, 0.5);
const SCRAMBLE_BLOCKED: (f32, f32) = (0.5, 0.15);
/// A scrambling passer's own way out (`Skills::escape`): what the widest
/// heading is worth to him over straight ahead, in yards, at a full lean.
const ESCAPE_LANE: f32 = 3.0;

/// Picks a runner's heading: of 17 headings within 80° of straight ahead,
/// the one that gains the most ground before a tackler can meet him there,
/// with a little credit for open space and for keeping his line. Returns it
/// and the ground (yards) it gains.
pub(crate) fn lane(p: &Play, c: usize) -> (Vec2, f32) {
    let side = Side::of(c);
    let dir = side.attack_dir();
    let me = p.players.pos[c];
    let speed = p.players.phys[c].speed;
    let heading_now = p.players.vel[c].normalized_or_zero();
    let design = match p.setup.offense.play {
        OffensePlay::Run { .. } if side == Side::Offense && me.x < p.los_x() + 1.5 => p.aim,
        _ => None,
    };
    let pressing = me.x < p.los_x() - run_game::PRESS_DEPTH;
    let pull = p.scheme.map_or(0.4, |s| run_game::design_pull(s, pressing));
    let misjudge = side == Side::Offense;
    let escaping = c == p.qb && p.is_pass() && p.phase == Phase::Backfield;
    // Each heading: how far upfield it gets him before a tackler can be
    // there, and the time to spare at the end of it.
    let lanes: Vec<(Vec2, f32, f32)> = (0..p.vision_noise.len())
        .map(|k| {
            let angle = (-80.0 + 10.0 * k as f32).to_radians();
            let heading = Vec2::new(dir * cos(angle), sin(angle));
            let mut gained = 0.0;
            let mut space = 0.0;
            let mut end = None;
            for t in LANE_SAMPLES {
                let q = me + heading * (speed * t);
                if q.y < 0.5 || q.y > FIELD_WIDTH - 0.5 {
                    break;
                }
                let margin = margin_at(p, c, q, t);
                if margin < 0.0 {
                    break;
                }
                gained = (q.x - me.x) * dir;
                space = margin.min(1.0);
                end = Some((q, t));
            }
            // Where the lane runs out he can turn upfield: the ground
            // that's open there counts too, so open grass wide beats a
            // crease straight ahead that's about to close.
            if let Some((q, t)) = end {
                let up = Vec2::new(dir, 0.0);
                let mut beyond = 0.0;
                for s in TURN_UP_SAMPLES {
                    if margin_at(p, c, q + up * (speed * s), t + TURN_UP_CUT + s) < 0.0 {
                        break;
                    }
                    beyond = speed * s;
                }
                gained += TURN_UP * beyond;
            }
            (heading, gained, space)
        })
        .collect();
    // The design only pulls him while its own lane is open: a filled hole
    // sends him looking elsewhere.
    let design_open = design.map_or(1.0, |aim| {
        let to = (aim - me).normalized_or_zero();
        let toward = lanes
            .iter()
            .max_by(|a, b| a.0.dot(to).total_cmp(&b.0.dot(to)))
            .expect("there are headings");
        (toward.1 / DESIGN_OPEN).clamp(0.2, 1.0)
    });
    let mut best = (f32::NEG_INFINITY, Vec2::new(dir, 0.0), 0.0);
    for (&(heading, gained, space), noise) in lanes.iter().zip(&p.vision_noise) {
        let mut score = gained + space + 0.4 * heading.dot(heading_now);
        if misjudge {
            score += noise;
        }
        if escaping {
            let wide = heading.y.abs() * 2.0 - 1.0;
            score += ESCAPE_LANE * 0.5 * p.players.skills[c].escape * wide;
        }
        if let Some(aim) = design {
            let q = me + heading * speed * 0.6;
            score -= (q.y - aim.y).abs() * pull * design_open;
        }
        if score > best.0 {
            best = (score, heading, gained);
        }
    }
    (best.1, best.2)
}

/// How long (seconds) runner `c` can run along `heading` at top speed
/// before a tackler could meet him.
fn lane_time(p: &Play, c: usize, heading: Vec2) -> f32 {
    let me = p.players.pos[c];
    let speed = p.players.phys[c].speed;
    let mut clear = 0.0;
    for t in LANE_SAMPLES {
        if margin_at(p, c, me + heading * (speed * t), t) < 0.0 {
            break;
        }
        clear = t;
    }
    clear
}

/// Seconds to spare for runner `c` at `q`, `t` seconds from now: how much
/// later than him the quickest tackler gets there.
fn margin_at(p: &Play, c: usize, q: Vec2, t: f32) -> f32 {
    Side::of(c)
        .opponents()
        .map(|d| reach_time(p, c, d, q) - t)
        .fold(f32::INFINITY, f32::min)
}

/// How long tackler `d` needs to reach `q`: later if he's blocked,
/// stumbling, or still in coverage.
fn reach_time(p: &Play, c: usize, d: usize, q: Vec2) -> f32 {
    let mut t = p.players.pos[d].distance(q) / p.players.phys[d].speed;
    let blocked = if c == p.qb && p.is_pass() && p.phase == Phase::Backfield {
        SCRAMBLE_BLOCKED
    } else {
        BLOCKED
    };
    if p.engaged[d].is_some() {
        // Locked up by his blocker he's barely a threat; holding his own he
        // can still shed into the lane.
        let locked = p.contest[d].is_none_or(|c| c.edge < 0.0);
        t += if locked { blocked.0 } else { blocked.1 };
    }
    if p.tick < p.stun_until[d] {
        t += 0.5;
    }
    // Still in coverage: he has to see the runner first.
    if matches!(p.job[d], Job::Man { .. } | Job::Zone(_) | Job::Spy) {
        t += p.sees_run(d);
    }
    t
}
