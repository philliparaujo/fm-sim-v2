//! The ball in the air (plan §5.3): how a pass is aimed, thrown and caught.
//!
//! - [`solve`] is the trajectory solver. For one receiver it tries horizontal
//!   ball speeds from a bullet to a lob. Each speed sets a flight time, so it
//!   also sets where the receiver will be (the lead). The solver keeps only
//!   throws the passer's `arm` can make, relative to his own running velocity.
//!   It scores each throw by the worst defender along the flight: someone who
//!   can get a hand up in the throwing lane, or close on the catch point
//!   (at the catch point he breaks on the ball once he reads it,
//!   `READ_FACING`, from at least `BREAK_START` of his speed, and speeds up
//!   as his body really does, so a defender sitting five yards off a
//!   settled curl is behind on a quick throw; in the lane he's assumed flat
//!   out).
//!   The best throw is the plan; its score is how open the throw is.
//! - [`perturb`] is accuracy. The release velocity's yaw, pitch and speed each
//!   get Gaussian error from the passer's `accuracy`, made worse by pressure
//!   and by throwing on the move. Misses therefore come out high, low,
//!   behind, ahead or wide, and [`placement`] names them.
//! - [`meet_ball`] and [`should_jump`] are for players tracking the ball:
//!   where on its remaining arc to meet it, and when to leave their feet to
//!   get their hands up to it.
//! - [`first_touch`] sweeps the ball's path each tick through every player's
//!   3D hand zone. A player lets the ball come to him and plays it at its
//!   closest approach (or just before it would drop out of his reach), so a
//!   well-placed ball is taken cleanly and a wayward one at his fingertips.
//!   Whoever's hands it reaches first gets the first chance. [`catch_odds`]
//!   turns how it arrived into the chance he secures it, less the better
//!   the defender on him plays the ball ([`contested`]).
//!
//! Tuning knobs are the constants below; player-level knobs live in
//! [`crate::skills::Skills`].

use core::ops::Range;

use crate::ball::{Ball, Trajectory, launch_velocity};
use crate::math::{Vec2, Vec3, atan2, cos, exp, sin};
use crate::players::Players;
use crate::rng::Pcg32;
use crate::skills::Skills;
use crate::units::{DT, FIELD_WIDTH, GRAVITY, TOTAL_LENGTH};

/// Ball height at release.
pub const RELEASE_HEIGHT: f32 = 2.3;
/// Where a passer aims on the receiver: chest high.
pub const CHEST: f32 = 1.45;
/// Lowest point a player can get his hands to.
pub const REACH_LOW: f32 = 0.25;
/// A player not tracking the ball can still be hit by it: body radius and
/// shoulder height.
pub const BODY: f32 = 0.45;
const SHOULDER: f32 = 1.9;
/// Extra horizontal reach from a dive at a ball below `DIVE_HEIGHT`.
pub const DIVE: f32 = 0.7;
const DIVE_HEIGHT: f32 = 1.1;
/// Hands farther out than this share of his reach are a fingertip try.
const CLEAN_REACH: f32 = 0.7;
/// Heights a receiver likes to catch the ball at.
const COMFORT: (f32, f32) = (0.9, 2.0);

/// Horizontal ball speeds the solver tries, from a bullet down to a lob (yards/s).
const SPEEDS: [f32; 9] = [30.0, 26.5, 23.5, 21.0, 18.5, 16.5, 14.5, 12.5, 10.5];
/// Points sampled along each candidate flight.
const SAMPLES: usize = 8;
const MIN_FLIGHT: f32 = 0.3;
/// The first yards of a throw are the passer's own space: a defender there
/// is pressure, not a lane threat.
const RELEASE_ZONE: f32 = 1.5;
/// How long a defender takes to break on a throw, as the passer judges it:
/// facing him, or with his back turned.
const READ_FACING: f32 = 0.3;
const READ_BACK: f32 = 0.6;
/// At the catch point a defender breaking on the ball is already moving
/// toward it at no less than this share of his top speed (he's been playing
/// the receiver), and speeds up from there.
const BREAK_START: f32 = 0.75;
/// A blocked defender is slower to get his hands free.
const ENGAGED_READ: f32 = 0.3;
/// A defender who can get a hand on the ball in the lane, well before the
/// catch point, counts this much worse than one contesting the catch.
const LANE_WEIGHT: f32 = 2.0;
/// Each second of flight costs this much in the plan's score.
const FLIGHT_COST: f32 = 0.05;

/// Aim spread multipliers: pitch and speed errors relative to yaw.
const PITCH_SHARE: f32 = 0.8;
/// The average player's; each has his own (`Skills::touch`).
pub(crate) const SPEED_SHARE: f32 = 0.7;

/// Multipliers on `hands` for how the ball arrives.
/// The average player's; each has his own (`Skills::fingertips`).
pub(crate) const FINGERTIPS: f32 = 0.75;
const FINGERTIPS_DEFENDER: f32 = 0.35;
/// The average player's; each has his own (`Skills::diving`).
pub(crate) const DIVING: f32 = 0.55;
/// The average player's; each has his own (`Skills::leaping`).
pub(crate) const LEAPING: f32 = 0.9;
/// An opponent's hands in the window at the same moment.
/// The average player's; each has his own (`Skills::traffic`).
pub(crate) const RIVAL_OFFENSE: f32 = 0.62;
const RIVAL_DEFENSE: f32 = 0.5;
/// How much the covering man's own skill counts there: at the top of his
/// `contest` the receiver holds e^−`CONTEST` as many.
const CONTEST: f32 = 1.0;
/// Defenders catch less of what they touch: they break on it rather than
/// expect it.
/// The average player's; each has his own (`Skills::pick`).
pub(crate) const DEFENDER_HANDS: f32 = 0.86;
/// A defender playing a ball that comes over his shoulder.
/// The average player's; each has his own (`Skills::over_shoulder`).
pub(crate) const FROM_BEHIND: f32 = 0.45;
/// Balls arriving faster than this (yards/s) get harder to hold, per yard/s.
const FAST_BALL: f32 = 25.0;
/// The average player's; each has his own (`Skills::fast_penalty`).
pub(crate) const FAST_PENALTY: f32 = 0.02;

/// A planned throw.
#[derive(Clone, Copy, Debug)]
pub struct ThrowPlan {
    pub target: usize,
    pub from: Vec3,
    /// Aim point (z is hands height).
    pub catch: Vec3,
    /// Ideal launch velocity, world frame.
    pub vel: Vec3,
    pub flight: f32,
    pub kind: Trajectory,
    /// How far (yards) the most dangerous defender's hands stay from the
    /// ball; negative when he can get a hand on it.
    pub open: f32,
}

/// Ball position `s` seconds after leaving `from` at `vel`.
pub fn ball_at(from: Vec3, vel: Vec3, s: f32) -> Vec3 {
    Vec3::new(
        from.x + vel.x * s,
        from.y + vel.y * s,
        from.z + vel.z * s - 0.5 * GRAVITY * s * s,
    )
}

/// Names a throw by how high it climbs above the release point.
pub fn classify(vel: Vec3) -> Trajectory {
    let apex = if vel.z > 0.0 {
        vel.z * vel.z / (2.0 * GRAVITY)
    } else {
        0.0
    };
    if apex < 1.2 {
        Trajectory::Bullet
    } else if apex < 4.5 {
        Trajectory::Touch
    } else {
        Trajectory::Lob
    }
}

/// Plans the best throw from `passer` to `target`, whose position `t`
/// seconds from now is `lead(t)`. `None` if no throw is within his arm.
pub fn solve(
    players: &Players,
    engaged: &[Option<usize>],
    passer: usize,
    target: usize,
    defenders: Range<usize>,
    lead: impl Fn(f32) -> Vec2,
) -> Option<ThrowPlan> {
    let from = players.pos[passer].extend(RELEASE_HEIGHT);
    let carry = players.vel[passer].extend(0.0);
    let arm = players.skills[passer].arm;
    let mut best: Option<(f32, ThrowPlan)> = None;
    for speed in SPEEDS {
        let mut t = 0.6;
        let mut spot = lead(t);
        for _ in 0..3 {
            t = (from.xy().distance(spot) / speed).max(MIN_FLIGHT);
            spot = lead(t);
        }
        let catch = spot.extend(CHEST);
        let vel = launch_velocity(from, catch, t);
        if (vel - carry).length() > arm {
            continue;
        }
        let open = lane_threat(players, engaged, defenders.clone(), from, vel, t);
        let score = open - FLIGHT_COST * t;
        if best.as_ref().is_none_or(|(b, _)| score > *b) {
            best = Some((
                score,
                ThrowPlan {
                    target,
                    from,
                    catch,
                    vel,
                    flight: t,
                    kind: classify(vel),
                    open,
                },
            ));
        }
    }
    best.map(|(_, plan)| plan)
}

/// The closest any defender's hands get to the ball over a flight (yards;
/// negative means he can touch it), lane threats weighted by `LANE_WEIGHT`.
fn lane_threat(
    players: &Players,
    engaged: &[Option<usize>],
    defenders: Range<usize>,
    from: Vec3,
    vel: Vec3,
    flight: f32,
) -> f32 {
    let mut worst = f32::INFINITY;
    for d in defenders {
        let (dp, dv) = (players.pos[d], players.vel[d]);
        let sk = &players.skills[d];
        let speed = players.phys[d].speed;
        let facing = dv.length() < 1.5 || dv.dot(from.xy() - dp) >= 0.0;
        let mut react = if facing { READ_FACING } else { READ_BACK };
        if engaged[d].is_some() {
            react += ENGAGED_READ;
        }
        for k in 1..=SAMPLES {
            let s = flight * k as f32 / SAMPLES as f32;
            let b = ball_at(from, vel, s);
            if b.xy().distance(from.xy()) < RELEASE_ZONE {
                continue;
            }
            // Before he reacts he can only get a hand up where he stands
            // (lower with his back turned); after, he can jump.
            let top = if s < react {
                sk.height - if facing { 0.0 } else { 0.3 }
            } else {
                sk.height + sk.jump_apex()
            };
            if b.z > top || b.z < REACH_LOW {
                continue;
            }
            let carry_on = (dp + dv * s).distance(b.xy());
            // Breaking on it: in the lane, flat out once he reacts; at the
            // catch point he carries on until he reacts, then turns to the
            // ball and runs at it, speeding up as his body can.
            let at_catch = k * 4 >= SAMPLES * 3;
            let break_on = if !at_catch {
                dp.distance(b.xy()) - speed * (s - react).max(0.0)
            } else if s > react {
                let start = dp + dv * react;
                let to = b.xy() - start;
                let along = dv.dot(to.normalized_or_zero()).max(BREAK_START * speed);
                let ph = &players.phys[d];
                to.length() - run_distance(along, speed, ph.accel, ph.cut, s - react)
            } else {
                f32::INFINITY
            };
            let mut m = carry_on.min(break_on) - sk.reach;
            if m < 0.0 && !at_catch {
                m *= LANE_WEIGHT;
            }
            worst = worst.min(m);
        }
    }
    worst
}

/// How far a player gets in `t` seconds running in one direction, starting
/// at `v0` along it (negative: moving the other way, so he brakes at `cut`
/// first), speeding up at `accel` to `top`.
fn run_distance(v0: f32, top: f32, accel: f32, cut: f32, t: f32) -> f32 {
    let mut t = t;
    let mut v = v0.min(top);
    let mut gone = 0.0;
    if v < 0.0 {
        let stop = -v / cut;
        if t <= stop {
            return v * t + 0.5 * cut * t * t;
        }
        gone = -0.5 * v * v / cut;
        t -= stop;
        v = 0.0;
    }
    let up = (top - v) / accel;
    if t <= up {
        gone + v * t + 0.5 * accel * t * t
    } else {
        gone + v * up + 0.5 * accel * up * up + top * (t - up)
    }
}

/// Applies the passer's aim error to a release velocity given relative to
/// his body (so a throw on the run keeps his running velocity on top).
/// `speed_share` is the passer's `touch`: how much of the error goes into
/// the ball's speed.
pub fn perturb(rel: Vec3, sigma: f32, speed_share: f32, rng: &mut Pcg32) -> Vec3 {
    let h = rel.xy();
    let pitch = atan2(rel.z, h.length()) + rng.normal() * sigma * PITCH_SHARE;
    let yaw = rng.normal() * sigma;
    let mag = rel.length() * (1.0 + rng.normal() * sigma * speed_share);
    let dir = h.normalized_or_zero().rotated(yaw);
    (dir * (mag * cos(pitch))).extend(mag * sin(pitch))
}

/// How a thrown ball compares with its aim point, as a viewer would call it.
/// `run` is the receiver's velocity at the throw.
pub fn placement(from: Vec3, vel: Vec3, aim: Vec3, run: Vec2) -> &'static str {
    let h = vel.xy();
    let hs2 = h.length_sq();
    if hs2 < 1e-6 {
        return "on target";
    }
    // Where the ball is when it passes the aim spot.
    let s = ((aim.xy() - from.xy()).dot(h) / hs2).max(0.0);
    let b = ball_at(from, vel, s);
    let off = b.xy() - aim.xy();
    let dz = b.z - aim.z;
    let wide = off.length();
    if wide < 0.7 && (-0.6..0.8).contains(&dz) {
        return "on target";
    }
    let deep = from.xy().distance(aim.xy()) > 20.0;
    let vertical = if dz > 0.0 { dz / 0.8 } else { -dz / 0.6 };
    if vertical >= wide / 0.7 {
        return match (dz > 0.0, deep) {
            (true, true) => "overthrown",
            (true, false) => "high",
            (false, true) => "underthrown",
            (false, false) => "low",
        };
    }
    if run.length() > 2.0 {
        let along = off.dot(run.normalized_or_zero());
        if along.abs() > wide * 0.5 {
            return if along > 0.0 { "ahead" } else { "behind" };
        }
    }
    "wide"
}

/// Where a player tracking the ball should go to meet it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meet {
    pub point: Vec2,
    /// Seconds from now.
    pub at: f32,
    /// True when he can take it in stride without changing course.
    pub in_stride: bool,
}

/// Picks the point on the ball's remaining arc to go after. A receiver
/// (`in_stride`) wants it at a comfortable height (`COMFORT`): first on his
/// current line, else wherever he can get there in time. A defender attacks
/// the earliest point he can get his hands to. Failing those, the earliest
/// reachable point, and failing that, where it comes down. Only points
/// inside the boundaries count.
pub fn meet_ball(
    ball: &Ball,
    pos: Vec2,
    vel: Vec2,
    speed: f32,
    cut: f32,
    sk: &Skills,
    in_stride: bool,
) -> Meet {
    let top = sk.height + sk.jump_apex();
    let mut earliest: Option<Meet> = None;
    let mut comfortable: Option<Meet> = None;
    let mut last = Meet {
        point: ball.pos.xy(),
        at: 0.0,
        in_stride: false,
    };
    for k in 1..=60 {
        let s = k as f32 * DT * 1.5;
        let b = ball_at(ball.pos, ball.vel, s);
        last = Meet {
            point: b.xy(),
            at: s,
            in_stride: false,
        };
        if b.z < REACH_LOW {
            break;
        }
        if b.z > top || !playable(b.xy()) {
            continue;
        }
        let easy = (COMFORT.0..=sk.height.min(COMFORT.1)).contains(&b.z);
        if in_stride && easy && (pos + vel * s).distance(b.xy()) <= sk.reach * 0.5 {
            return Meet {
                point: b.xy(),
                at: s,
                in_stride: true,
            };
        }
        // Time to get there: the run itself, plus redirecting his momentum.
        let to = b.xy() - pos;
        let along = vel.dot(to.normalized_or_zero());
        let redirect = (vel.length() - along).max(0.0) / (2.0 * cut);
        let need = (to.length() - sk.reach * 0.3).max(0.0) / speed + 0.1 + redirect;
        if need <= s {
            earliest = earliest.or(Some(last));
            if !in_stride {
                break;
            }
            if easy && comfortable.is_none() {
                comfortable = Some(last);
            }
        }
    }
    comfortable.or(earliest).unwrap_or(last)
}

/// Inside the boundaries, where a catch can count.
fn playable(p: Vec2) -> bool {
    (0.3..=FIELD_WIDTH - 0.3).contains(&p.y) && (0.3..=TOTAL_LENGTH - 0.3).contains(&p.x)
}

/// Whether a player tracking the ball should jump now: the ball will pass
/// within his reach but above his standing hands, and a jump started now
/// gets his hands to it no later than it arrives.
pub fn should_jump(ball: Vec3, ball_vel: Vec3, pos: Vec2, vel: Vec2, sk: &Skills) -> bool {
    let apex = sk.jump_apex();
    for k in 0..=20 {
        let s = k as f32 * DT;
        let b = ball_at(ball, ball_vel, s);
        if (pos + vel * s).distance(b.xy()) > sk.reach {
            continue;
        }
        let need = b.z - sk.height;
        if need <= 0.0 {
            return false;
        }
        if need > apex {
            continue;
        }
        // Rising time to `need`: leap·u − ½g·u² = need.
        let disc = (sk.leap * sk.leap - 2.0 * GRAVITY * need).max(0.0);
        let rise = (sk.leap - disc.sqrt()) / GRAVITY;
        return rise >= s - DT * 0.5;
    }
    false
}

/// A player the ball reached this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    pub player: usize,
    /// How far along this tick's path (0–1) the ball met him.
    pub along: f32,
    /// Horizontal distance from his center to the ball.
    pub horiz: f32,
    /// Ball height there.
    pub z: f32,
    pub tracking: bool,
    pub dive: bool,
    pub fingertips: bool,
}

/// Sweeps the ball from `a` to `b` through each player's hand zone (or body,
/// if he isn't tracking it) and returns the first one it meets. `next` is
/// where the ball will be a tick later: a player with the ball in reach and
/// still coming closer waits for it. `who(i)` is `None` for players who
/// can't touch it, else whether they are tracking it.
pub fn first_touch(
    a: Vec3,
    b: Vec3,
    next: Vec3,
    players: &Players,
    who: impl Fn(usize) -> Option<bool>,
) -> Option<Touch> {
    let seg = (b - a).xy();
    let seg_sq = seg.length_sq();
    let mut best: Option<Touch> = None;
    for i in 0..players.len() {
        let Some(tracking) = who(i) else {
            continue;
        };
        let p = players.pos[i];
        let along = if seg_sq > 1e-9 {
            ((p - a.xy()).dot(seg) / seg_sq).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let q = a + (b - a) * along;
        let horiz = q.xy().distance(p);
        let feet = players.z[i];
        let sk = &players.skills[i];
        let (lo, hi, reach) = if tracking {
            (feet + REACH_LOW, feet + sk.height, sk.reach)
        } else {
            (feet + 0.2, feet + SHOULDER, BODY)
        };
        if !(lo..=hi).contains(&q.z) {
            continue;
        }
        let dive =
            tracking && feet == 0.0 && q.z < DIVE_HEIGHT && horiz > reach && horiz <= reach + DIVE;
        if horiz > reach && !dive {
            continue;
        }
        // Still coming to him, and still within his band next tick: wait.
        let later = next.xy().distance(p + players.vel[i] * DT);
        let now = b.xy().distance(p);
        if later < now && (lo..=hi).contains(&next.z) {
            continue;
        }
        let touch = Touch {
            player: i,
            along,
            horiz,
            z: q.z,
            tracking,
            dive,
            fingertips: tracking && (dive || horiz > reach * CLEAN_REACH),
        };
        let earlier = best
            .is_none_or(|t| along < t.along - 1e-4 || (along <= t.along + 1e-4 && horiz < t.horiz));
        if earlier {
            best = Some(touch);
        }
    }
    best
}

/// Conditions of a catch attempt beyond the touch itself.
#[derive(Clone, Copy, Debug, Default)]
pub struct Attempt {
    pub airborne: bool,
    /// Ball speed relative to the catcher, yards/s.
    pub ball_speed: f32,
    /// An opponent's hands are in the window too.
    pub rival: bool,
    pub defender: bool,
    /// A defender with the ball coming over his shoulder.
    pub from_behind: bool,
}

/// What a defender with his hands in the window leaves of a receiver's
/// chance to hold it, by his `contest`.
pub fn contested(contest: f32) -> f32 {
    exp(-CONTEST * contest)
}

/// Chance the player secures a ball that reached his hands.
pub fn catch_odds(sk: &Skills, touch: &Touch, a: &Attempt) -> f32 {
    let mut p = sk.hands;
    if touch.fingertips {
        p *= if a.defender {
            FINGERTIPS_DEFENDER
        } else {
            sk.fingertips
        };
    }
    if touch.dive {
        p *= sk.diving;
    }
    if a.airborne {
        p *= sk.leaping;
    }
    if a.ball_speed > FAST_BALL {
        p *= (1.0 - (a.ball_speed - FAST_BALL) * sk.fast_penalty).max(0.8);
    }
    if a.rival {
        p *= if a.defender {
            RIVAL_DEFENSE
        } else {
            sk.traffic
        };
    }
    if a.defender {
        p *= sk.pick;
        if a.from_behind {
            p *= sk.over_shoulder;
        }
    }
    p.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::players::{OFFENSE, Position};
    use crate::skills::Profile;

    fn field(spots: &[(Position, Vec2)]) -> Players {
        let mut rng = Pcg32::new(5, 5);
        let mut p = Players::default();
        for &(pos, at) in spots {
            p.push(pos, Profile::placeholder(pos, &mut rng), at);
        }
        p
    }

    #[test]
    fn planned_throw_reaches_the_lead_point_within_the_arm() {
        let p = field(&[
            (Position::Qb, Vec2::new(20.0, 26.0)),
            (Position::Wr, Vec2::new(35.0, 15.0)),
        ]);
        let target = Vec2::new(45.0, 15.0);
        let plan = solve(&p, &[None, None], 0, 1, 2..2, |_| target).expect("in range");
        assert!(plan.vel.length() <= p.skills[0].arm + 1e-3);
        let end = ball_at(plan.from, plan.vel, plan.flight);
        assert!((end - target.extend(CHEST)).length() < 1e-3);
        assert!(plan.open.is_infinite(), "no defenders, nothing in the way");
    }

    #[test]
    fn solver_lofts_the_ball_over_an_underneath_defender() {
        // A linebacker sits in the lane, 8 yards out, square to the passer.
        let qb = Vec2::new(20.0, 26.0);
        let target = Vec2::new(42.0, 26.0);
        let mut p = field(&[
            (Position::Qb, qb),
            (Position::Wr, target),
            (Position::Lb, Vec2::new(28.0, 26.0)),
        ]);
        p.skills[2].height = 2.7;
        let plan = solve(&p, &[None; 3], 0, 1, 2..3, |_| target).expect("in range");
        assert_ne!(plan.kind, Trajectory::Bullet, "{plan:?}");
        let over = ball_at(plan.from, plan.vel, plan.flight * 8.0 / 22.0);
        let top = p.skills[2].height + p.skills[2].jump_apex();
        assert!(over.z > top - 0.5, "ball at {:.2} over the LB", over.z);
    }

    #[test]
    fn out_of_range_throws_are_refused() {
        let p = field(&[
            (Position::Qb, Vec2::new(10.0, 26.0)),
            (Position::Wr, Vec2::new(90.0, 26.0)),
        ]);
        assert!(solve(&p, &[None, None], 0, 1, 2..2, |_| Vec2::new(95.0, 26.0)).is_none());
    }

    #[test]
    fn zero_spread_throws_exactly() {
        let v = Vec3::new(18.0, -4.0, 5.0);
        let out = perturb(v, 0.0, SPEED_SHARE, &mut Pcg32::new(1, 2));
        assert!((out - v).length() < 1e-4);
        let from = Vec3::new(0.0, 0.0, 2.0);
        let aim = ball_at(from, v, 1.0);
        assert_eq!(placement(from, v, aim, Vec2::ZERO), "on target");
        let high = Vec3::new(v.x, v.y, v.z + 2.0);
        assert_eq!(placement(from, high, aim, Vec2::ZERO), "high");
    }

    #[test]
    fn the_ball_meets_whoever_is_first_along_its_path() {
        // Two defenders beside the line of flight; the nearer one laterally
        // is farther along, so the first one gets it.
        let p = field(&[
            (Position::Cb, Vec2::new(10.3, 0.6)),
            (Position::S, Vec2::new(10.8, 0.1)),
        ]);
        let a = Vec3::new(9.5, 0.0, 1.5);
        let b = Vec3::new(10.5, 0.0, 1.5);
        let next = Vec3::new(11.5, 0.0, 1.5);
        let t = first_touch(a, b, next, &p, |_| Some(true)).expect("touched");
        assert_eq!(t.player, 0);
        // Not tracking: only the body counts, so the ball passes him by.
        assert!(first_touch(a, b, next, &p, |i| (i == 0).then_some(false)).is_none());
    }

    #[test]
    fn a_tracking_player_lets_the_ball_come_to_his_hands() {
        let p = field(&[(Position::Wr, Vec2::new(10.0, 0.3))]);
        // The ball is inside his reach but still closing: no touch yet.
        let (a, b) = (Vec3::new(8.6, 0.0, 1.4), Vec3::new(9.3, 0.0, 1.4));
        let next = Vec3::new(10.0, 0.0, 1.4);
        assert!(first_touch(a, b, next, &p, |_| Some(true)).is_none());
        // A tick later it's as close as it gets: a clean catch.
        let after = Vec3::new(10.7, 0.0, 1.4);
        let t = first_touch(b, next, after, &p, |_| Some(true)).expect("caught");
        assert!(!t.fingertips && t.horiz < 0.35, "{t:?}");
    }

    #[test]
    fn jump_timing_meets_a_high_ball() {
        let p = field(&[(Position::Wr, Vec2::new(30.0, 20.0))]);
        let sk = p.skills[0];
        // A ball coming down through 0.4 yd above his standing reach.
        let from = Vec3::new(10.0, 20.0, 2.3);
        let aim = Vec3::new(30.0, 20.0, sk.height + 0.4);
        let vel = launch_velocity(from, aim, 1.2);
        let mut jumped_at = None;
        for k in 0..36 {
            let s = k as f32 * DT;
            if should_jump(ball_at(from, vel, s), vel, p.pos[0], Vec2::ZERO, &sk) {
                jumped_at = Some(s);
                break;
            }
        }
        let s = jumped_at.expect("he jumps");
        assert!((0.8..1.2).contains(&s), "jumped at {s}");
        assert!(OFFENSE.contains(&0));
    }

    #[test]
    fn harder_catches_are_less_likely() {
        let clean = Touch {
            player: 0,
            along: 0.5,
            horiz: 0.2,
            z: 1.4,
            tracking: true,
            dive: false,
            fingertips: false,
        };
        let sk = Skills {
            hands: 0.9,
            ..Skills::default()
        };
        let base = catch_odds(&sk, &clean, &Attempt::default());
        let tips = catch_odds(
            &sk,
            &Touch {
                fingertips: true,
                ..clean
            },
            &Attempt::default(),
        );
        let fought = catch_odds(
            &sk,
            &clean,
            &Attempt {
                rival: true,
                ..Attempt::default()
            },
        );
        let pick = catch_odds(
            &sk,
            &clean,
            &Attempt {
                defender: true,
                ..Attempt::default()
            },
        );
        assert!(base > tips && base > fought && base > pick);
    }
}
