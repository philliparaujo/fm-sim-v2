//! The playbook as data: routes, pass concepts, run concepts, coverages, and
//! the calls each side makes before the snap.
//!
//! - A route is a few waypoints relative to the receiver's alignment: yards
//!   past the line of scrimmage, and yards toward his near sideline. At the
//!   snap it becomes an absolute path ([`Route`]) the receiver runs and the
//!   QB can sample to lead him. The receiver brakes for each break to the
//!   speed at which his body can make that turn within `BREAK_RADIUS`
//!   ([`Route::break_speed`]), so a slant stem barely slows him and a
//!   comeback nearly stops him. He steers along each leg as a line
//!   ([`Route::goal`], aiming `LOOK_AHEAD` down it), so a rounded break
//!   comes back onto the route. [`Route::timeline`] predicts his path by
//!   running exactly that with the real movement model.
//! - A pass concept gives routes by receiver number (#1 = widest) on the
//!   strong and weak sides, a route for the first back, a drop depth, when the
//!   QB starts reading, and his progression. Each route has a designed time
//!   to be open ([`RouteKind::open_at`]); the QB reads a receiver when his
//!   route gets there, not before.
//! - A run concept names the gap it is designed to hit on the play side and
//!   how it is blocked ([`RunScheme`]); `run_game` turns that into blocks,
//!   pulls and the back's aiming point. Its [`RunCarrier`] says who runs
//!   it: the back, the fullback, a receiver in motion (the jet sweep), the
//!   QB himself (QB draw, QB power, the sneak), or whichever the QB's read
//!   of the unblocked back-side end leaves him (the zone read).
//! - Some pass concepts are built around something else ([`PassTrick`]):
//!   screens (the center and guards let the rush through, then lead for the
//!   back or receiver), play action (a run fake, then the back blocks
//!   while deep routes develop), roll-outs (a bootleg off a run fake, a
//!   sprint-out without one), and the trick plays, the flea flicker
//!   (handoff, pitch back, throw deep) and the halfback pass (a toss sweep
//!   the back pulls up and throws). The bubble screen is plain routes: a
//!   quick throw to the slot with the receivers around him stalk-blocking.
//! - `weight` scales how often play calling picks a concept (trick plays
//!   are rare); `gun` concepts need a shotgun snap.
//!
//! [`OffenseCall::uniform`] and [`DefenseCall::uniform`] are Uniform mode
//! (random among legal calls); Smart and Tendency modes live in `calling`.

use serde::{Deserialize, Serialize};

use crate::formation::{FORMATIONS, Formation};
use crate::math::Vec2;
use crate::personnel::{DefPackage, OffPersonnel};
use crate::players::{Goal, Physical, next_velocity};
use crate::rng::Pcg32;
use crate::units::{DECISION_INTERVAL, DT, FIELD_WIDTH, TOTAL_LENGTH};

/// Routes stay this far inside the sidelines and the end line.
const ROUTE_MARGIN: f32 = 1.5;
/// How tightly (yards) a receiver turns at a break; good route runners
/// take it at speed (`route` skill widens the allowance by up to half).
const BREAK_RADIUS: f32 = 1.2;
/// How far down his route's current leg a receiver aims, yards.
const LOOK_AHEAD: f32 = 2.0;
/// He moves on to the next waypoint within this distance of one (or once
/// he is past it).
const WAYPOINT_REACHED: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum RouteKind {
    Go,
    Fade,
    Seam,
    Slant,
    Hitch,
    Curl,
    /// Sits down at about 8 yards, facing the QB.
    Hook,
    QuickOut,
    Out,
    Dig,
    Post,
    Corner,
    Comeback,
    /// Crosser at about 6 yards.
    Drag,
    /// Crosser at about 3 yards.
    Shallow,
    /// Square-in at about 6 yards.
    In,
    /// Deep crosser at about 14 yards.
    Cross,
    Flat,
    Swing,
    Wheel,
    /// A back's route: out of the backfield to the outside, then breaking
    /// back inside underneath.
    Angle,
    /// Back checks for blitz, then releases short.
    Check,
    /// Stays in to pass block.
    Block,
    /// A back's screen: he sets as if to block, then slips out to the
    /// flat behind the line and waits for the ball.
    Screen,
    /// The slot's bubble: a step back and out, caught behind the line on
    /// the run.
    Bubble,
    /// A receiver blocking the man over him for a quick screen.
    Stalk,
    /// A wide receiver's screen: a step up, then back inside behind the
    /// line, under his blockers.
    Tunnel,
    /// A post that barely bends, up the hashes.
    SkinnyPost,
    /// Crosses the whole field, getting to about 18 yards.
    Over,
    /// Square-in at about 16 yards.
    DeepDig,
    /// Out at about 15 yards.
    DeepOut,
    /// Back to the sideline from about 19 yards.
    DeepComeback,
    /// Breaks to the post, then to the corner.
    PostCorner,
    /// Double moves: sells the short route, then runs by.
    Sluggo,
    OutAndUp,
    HitchAndGo,
    /// Starts inside, then whips back out at about 5 yards.
    Whip,
    /// Starts inside, stops, and comes back out a step (the jerk, or return).
    Jerk,
    /// Back to the QB from about 16 yards.
    DeepCurl,
    /// Sells a block, then sneaks across the field and up the far side.
    Leak,
    /// Sells a block, then slips over the middle.
    Delay,
}

impl RouteKind {
    pub fn label(self) -> &'static str {
        match self {
            RouteKind::Go => "go",
            RouteKind::Fade => "fade",
            RouteKind::Seam => "seam",
            RouteKind::Slant => "slant",
            RouteKind::Hitch => "hitch",
            RouteKind::Curl => "curl",
            RouteKind::Hook => "hook",
            RouteKind::QuickOut => "quick out",
            RouteKind::Out => "out",
            RouteKind::Dig => "dig",
            RouteKind::Post => "post",
            RouteKind::Corner => "corner",
            RouteKind::Comeback => "comeback",
            RouteKind::Drag => "drag",
            RouteKind::Shallow => "shallow",
            RouteKind::In => "in",
            RouteKind::Cross => "cross",
            RouteKind::Flat => "flat",
            RouteKind::Swing => "swing",
            RouteKind::Wheel => "wheel",
            RouteKind::Angle => "angle",
            RouteKind::Check => "check",
            RouteKind::Block => "block",
            RouteKind::Screen => "screen",
            RouteKind::Bubble => "bubble",
            RouteKind::Stalk => "stalk",
            RouteKind::Tunnel => "tunnel screen",
            RouteKind::SkinnyPost => "skinny post",
            RouteKind::Over => "deep over",
            RouteKind::DeepDig => "deep dig",
            RouteKind::DeepOut => "deep out",
            RouteKind::DeepComeback => "deep comeback",
            RouteKind::PostCorner => "post-corner",
            RouteKind::Sluggo => "slant and go",
            RouteKind::OutAndUp => "out and up",
            RouteKind::HitchAndGo => "hitch and go",
            RouteKind::Whip => "whip",
            RouteKind::Jerk => "jerk",
            RouteKind::DeepCurl => "deep curl",
            RouteKind::Leak => "leak",
            RouteKind::Delay => "delay",
        }
    }

    /// Waypoints: (yards past the line of scrimmage, yards toward the near sideline
    /// from the receiver's starting spot). The receiver stops at the last one.
    fn shape(self) -> &'static [(f32, f32)] {
        match self {
            RouteKind::Go => &[(55.0, 0.0)],
            RouteKind::Fade => &[(8.0, 1.5), (50.0, 5.0)],
            RouteKind::Seam => &[(55.0, -1.0)],
            RouteKind::Slant => &[(1.5, 0.0), (7.0, -6.0), (10.0, -18.0)],
            RouteKind::Hitch => &[(6.0, 0.0), (5.0, -0.3)],
            RouteKind::Curl => &[(12.0, 0.0), (10.5, -1.5)],
            RouteKind::Hook => &[(8.0, 0.0), (7.0, -1.0)],
            RouteKind::QuickOut => &[(5.0, 0.0), (5.0, 20.0)],
            RouteKind::Out => &[(9.0, 0.0), (9.0, 20.0)],
            RouteKind::Dig => &[(15.0, 0.0), (15.5, -30.0)],
            RouteKind::Post => &[(11.0, 0.0), (45.0, -18.0)],
            RouteKind::Corner => &[(12.5, 0.0), (33.0, 13.0)],
            RouteKind::Comeback => &[(16.0, 0.0), (14.0, 3.0)],
            RouteKind::Drag => &[(2.0, -2.0), (5.5, -12.0), (6.0, -45.0)],
            RouteKind::Shallow => &[(1.5, -2.0), (3.0, -10.0), (3.0, -45.0)],
            RouteKind::In => &[(6.0, 0.0), (6.0, -25.0)],
            RouteKind::Cross => &[(4.0, -2.0), (12.0, -8.0), (17.0, -40.0)],
            RouteKind::Flat => &[(-1.5, 4.0), (-0.5, 10.0), (2.0, 20.0)],
            RouteKind::Swing => &[(-3.0, 4.0), (-2.5, 9.0), (1.0, 18.0)],
            RouteKind::Wheel => &[(0.0, 5.0), (3.0, 11.0), (45.0, 13.0)],
            RouteKind::Angle => &[(0.0, 3.0), (5.0, -4.0)],
            RouteKind::Check => &[(-3.5, 2.5), (-3.0, 5.0)],
            RouteKind::Block | RouteKind::Stalk => &[],
            RouteKind::Screen => &[(-4.5, 3.5), (-3.5, 7.0)],
            RouteKind::Tunnel => &[(1.0, 0.0), (-0.5, -2.5), (-0.5, -8.0)],
            RouteKind::SkinnyPost => &[(9.0, 0.0), (45.0, -7.0)],
            RouteKind::Over => &[(5.0, -1.0), (18.5, -9.0), (25.0, -40.0)],
            RouteKind::DeepDig => &[(20.0, 0.0), (21.0, -30.0)],
            RouteKind::DeepOut => &[(16.0, 0.0), (16.0, 20.0)],
            RouteKind::DeepComeback => &[(23.0, 0.0), (20.5, 3.0)],
            RouteKind::PostCorner => &[(10.0, 0.0), (15.0, -3.0), (34.0, 11.0)],
            RouteKind::Sluggo => &[(2.0, 0.0), (6.5, -4.0), (50.0, -5.0)],
            RouteKind::OutAndUp => &[(6.0, 0.0), (7.5, 3.0), (50.0, 4.5)],
            RouteKind::HitchAndGo => &[(7.0, 0.0), (6.3, -0.3), (50.0, 0.5)],
            RouteKind::Whip => &[(1.5, 0.0), (5.0, -4.0), (5.0, 9.0)],
            RouteKind::Jerk => &[(1.5, -1.0), (5.0, -6.0), (4.8, -3.5)],
            RouteKind::DeepCurl => &[(16.0, 0.0), (14.0, -1.0)],
            RouteKind::Leak => &[(2.0, -5.0), (9.0, -18.0), (40.0, -26.0)],
            RouteKind::Delay => &[(2.0, -1.0), (5.0, -6.0)],
            RouteKind::Bubble => &[(-2.0, 2.0), (-1.8, 5.0), (1.0, 9.0)],
        }
    }

    /// About how far downfield (yards) the ball is caught on this route,
    /// for play calling.
    pub fn depth(self) -> f32 {
        match self {
            RouteKind::Go => 25.0,
            RouteKind::Seam | RouteKind::Post => 22.0,
            RouteKind::Fade => 20.0,
            RouteKind::Corner | RouteKind::Wheel => 18.0,
            RouteKind::Cross => 15.0,
            RouteKind::Comeback => 15.0,
            RouteKind::Dig => 15.0,
            RouteKind::Curl => 9.0,
            RouteKind::Out => 9.0,
            RouteKind::Hook => 8.0,
            RouteKind::Slant | RouteKind::Hitch | RouteKind::Drag | RouteKind::In => 6.0,
            RouteKind::QuickOut => 5.0,
            RouteKind::Angle => 4.0,
            RouteKind::Shallow => 3.0,
            RouteKind::Flat => 2.0,
            RouteKind::Check => 0.0,
            RouteKind::Swing => -1.0,
            RouteKind::Block | RouteKind::Stalk => 0.0,
            RouteKind::Bubble => -1.0,
            RouteKind::Screen => -3.5,
            RouteKind::Tunnel => -0.5,
            RouteKind::SkinnyPost => 20.0,
            RouteKind::Over => 20.0,
            RouteKind::DeepDig => 18.0,
            RouteKind::DeepOut => 16.0,
            RouteKind::DeepComeback => 18.0,
            RouteKind::PostCorner => 22.0,
            RouteKind::Sluggo => 25.0,
            RouteKind::OutAndUp => 25.0,
            RouteKind::HitchAndGo => 25.0,
            RouteKind::Whip | RouteKind::Jerk | RouteKind::Delay => 5.0,
            RouteKind::DeepCurl => 14.0,
            RouteKind::Leak => 20.0,
        }
    }

    /// Straight up the field: a shot the QB peeks at whatever his read.
    pub fn is_shot(self) -> bool {
        matches!(
            self,
            RouteKind::Go
                | RouteKind::Fade
                | RouteKind::Seam
                | RouteKind::Post
                | RouteKind::SkinnyPost
        )
    }

    /// Seconds after the snap before the receiver releases.
    pub fn release_delay(self) -> f32 {
        match self {
            RouteKind::Check => 0.9,
            RouteKind::Screen | RouteKind::Leak => 0.9,
            RouteKind::Delay => 0.7,
            _ => 0.0,
        }
    }

    /// Seconds after the snap when the route is designed to come open
    /// (about when its break happens): when the QB gets to him.
    pub fn open_at(self) -> f32 {
        match self {
            RouteKind::Bubble => 0.4,
            RouteKind::Slant => 0.8,
            RouteKind::QuickOut | RouteKind::Flat => 1.0,
            RouteKind::Swing => 1.1,
            RouteKind::Hitch | RouteKind::Shallow => 1.2,
            RouteKind::In => 1.4,
            RouteKind::Hook => 1.5,
            RouteKind::Angle => 1.6,
            RouteKind::Drag => 1.6,
            RouteKind::Out => 1.6,
            RouteKind::Check => 1.7,
            RouteKind::Curl => 1.7,
            RouteKind::Seam => 1.7,
            RouteKind::Dig => 2.3,
            RouteKind::Fade => 1.7,
            RouteKind::Go => 1.7,
            RouteKind::Post | RouteKind::Corner | RouteKind::Cross => 2.3,
            // He gets to the break at about 2.3 s, but is only coming back
            // to the ball a beat later.
            RouteKind::Comeback => 2.8,
            RouteKind::Wheel => 2.6,
            RouteKind::Screen => 1.9,
            RouteKind::Tunnel => 1.2,
            RouteKind::SkinnyPost => 2.3,
            RouteKind::Over => 2.8,
            RouteKind::DeepDig => 2.7,
            RouteKind::DeepOut => 2.5,
            RouteKind::DeepComeback => 3.0,
            RouteKind::PostCorner => 3.0,
            RouteKind::Sluggo => 2.5,
            RouteKind::OutAndUp => 2.6,
            RouteKind::HitchAndGo => 2.8,
            RouteKind::Whip => 1.8,
            RouteKind::Jerk => 1.6,
            RouteKind::DeepCurl => 2.5,
            RouteKind::Leak => 3.1,
            RouteKind::Delay => 2.0,
            RouteKind::Block | RouteKind::Stalk => f32::INFINITY,
        }
    }
}

/// A route as an absolute path, built at the snap.
#[derive(Clone, Debug, Serialize)]
pub struct Route {
    pub kind: RouteKind,
    pub start: Vec2,
    pub points: Vec<Vec2>,
    /// How sharp the turn at each waypoint is, as 1 − cos(turn angle): 0
    /// straight on, 1 for a square break, 2 to reverse. The last waypoint
    /// is where he settles (`f32::INFINITY`: stop).
    pub turn: Vec<f32>,
}

impl Route {
    /// `outside` is +1 if the receiver's near sideline is +y, −1 if −y.
    pub fn build(kind: RouteKind, start: Vec2, outside: f32, los_x: f32) -> Self {
        let points: Vec<Vec2> = kind
            .shape()
            .iter()
            .map(|&(down, out)| {
                Vec2::new(
                    (los_x + down).min(TOTAL_LENGTH - ROUTE_MARGIN),
                    (start.y + out * outside).clamp(ROUTE_MARGIN, FIELD_WIDTH - ROUTE_MARGIN),
                )
            })
            .collect();
        let mut turn = vec![f32::INFINITY; points.len()];
        for k in 0..points.len().saturating_sub(1) {
            let before = if k == 0 { start } else { points[k - 1] };
            let d_in = (points[k] - before).normalized_or_zero();
            let d_out = (points[k + 1] - points[k]).normalized_or_zero();
            turn[k] = 1.0 - d_in.dot(d_out).clamp(-1.0, 1.0);
        }
        Self {
            kind,
            start,
            points,
            turn,
        }
    }

    /// Adds a waypoint after the last (a scramble drill): the old last one
    /// becomes a break, the new one where he settles.
    pub fn extend_to(&mut self, to: Vec2) {
        let k = self.points.len() - 1;
        let before = if k == 0 {
            self.start
        } else {
            self.points[k - 1]
        };
        let d_in = (self.points[k] - before).normalized_or_zero();
        let d_out = (to - self.points[k]).normalized_or_zero();
        self.turn[k] = 1.0 - d_in.dot(d_out).clamp(-1.0, 1.0);
        self.points.push(to);
        self.turn.push(f32::INFINITY);
    }

    /// Speed to carry through waypoint `k` for a receiver with top speed
    /// `top`, turning grip `cut` and route skill `skill`: fast enough to
    /// make the turn within the break radius, and no faster.
    pub fn break_speed(&self, k: usize, top: f32, cut: f32, skill: f32) -> f32 {
        let turn = self.turn[k];
        if turn.is_infinite() {
            return 0.0;
        }
        let radius = BREAK_RADIUS * (1.0 + 0.5 * skill);
        // Overshoot of a turn at speed v is about (v²/cut)·(1 − cos θ).
        (cut * radius / turn.max(1e-3)).sqrt().min(top)
    }

    /// The waypoint a receiver at `pos` should head for, given he was
    /// heading for `next`: he moves on once he's close to it or past it.
    pub fn advance(&self, mut next: usize, pos: Vec2) -> usize {
        while next + 1 < self.points.len() {
            let at = self.points[next];
            let from = if next == 0 {
                self.start
            } else {
                self.points[next - 1]
            };
            let passed = (pos - at).dot(at - from) > 0.0;
            if pos.distance(at) >= WAYPOINT_REACHED && !passed {
                break;
            }
            next += 1;
        }
        next
    }

    /// Movement goal for a receiver at `pos` running toward waypoint `next`.
    /// He aims `LOOK_AHEAD` down the leg from the closest point on it, so
    /// after rounding a break he steers back onto the line instead of
    /// drifting toward a waypoint far away; braking still targets the
    /// waypoint, arriving at its break speed.
    pub fn goal(&self, next: usize, pos: Vec2, runner: &Physical, skill: f32) -> Goal {
        let exit = self.break_speed(next, runner.speed, runner.cut, skill);
        let to = self.points[next];
        let from = if next == 0 {
            self.start
        } else {
            self.points[next - 1]
        };
        let leg = to - from;
        let len = leg.length();
        if len < 1e-3 {
            return Goal::with_speed(to, exit);
        }
        let dir = leg / len;
        let along = (pos - from).dot(dir).clamp(0.0, len);
        let left = len - along;
        if left <= LOOK_AHEAD {
            return Goal::with_speed(to, exit);
        }
        let aim = from + dir * (along + LOOK_AHEAD);
        // Braking toward `aim` must still end at `exit` at the waypoint.
        let gap = (left - pos.distance(aim)).max(0.0);
        Goal::with_speed(aim, (exit * exit + 2.0 * runner.cut * gap).sqrt())
    }

    /// Where a receiver at `pos` moving at `vel`, heading for waypoint
    /// `next`, will be every `step` seconds for `n` steps. It runs him with
    /// the same goals, decision rate and movement model as the play does,
    /// after waiting `wait` seconds to release, so the lead matches how he
    /// really rounds each break (unless someone gets in his way).
    #[allow(clippy::too_many_arguments)]
    pub fn timeline(
        &self,
        next: usize,
        pos: Vec2,
        vel: Vec2,
        runner: &Physical,
        skill: f32,
        wait: f32,
        step: f32,
        n: usize,
    ) -> Vec<Vec2> {
        let mut out = Vec::with_capacity(n);
        let (mut at, mut v, mut k) = (pos, vel, next);
        let mut goal = None;
        let per_step = (step / DT).round().max(1.0) as u32;
        let mut tick = 0u32;
        out.push(at);
        while out.len() < n {
            if tick as f32 * DT >= wait && !self.points.is_empty() {
                if tick.is_multiple_of(DECISION_INTERVAL) || goal.is_none() {
                    k = self.advance(k, at);
                    goal = Some(self.goal(k, at, runner, skill));
                }
                v = next_velocity(runner, at, v, goal, 1.0, 1.0, DT);
                at += v * DT;
                // Settled at the end of the route: he stays there.
                let end = self.points.len() - 1;
                if k == end && v.length() < 0.05 && at.distance(self.points[end]) < 0.1 {
                    out.resize(n, at);
                    break;
                }
            }
            tick += 1;
            if tick.is_multiple_of(per_step) {
                out.push(at);
            }
        }
        out
    }

    /// Where a receiver at `pos`, heading for waypoint `next` at `speed`, will be in `t` seconds.
    pub fn predict(&self, next: usize, pos: Vec2, speed: f32, t: f32) -> Vec2 {
        let mut cur = pos;
        let mut left = speed * t;
        for &p in self.points.iter().skip(next) {
            let seg = p - cur;
            let len = seg.length();
            if len >= left {
                return cur + seg * (left / len.max(1e-6));
            }
            left -= len;
            cur = p;
        }
        cur
    }
}

/// A receiver the QB reads: by number on a side (0 = #1, the widest), or the first back.
#[derive(Clone, Copy, Debug)]
pub enum Read {
    Strong(u8),
    Weak(u8),
    Back,
}

impl PassConcept {
    /// How deep the concept throws (yards): the mean depth of its first
    /// three reads.
    pub fn depth(&self) -> f32 {
        let route = |r: &Read| match *r {
            Read::Strong(n) => self.strong[usize::from(n)],
            Read::Weak(n) => self.weak[usize::from(n)],
            Read::Back => self.back,
        };
        let reads: Vec<f32> = self
            .progression
            .iter()
            .take(3)
            .map(|r| route(r).depth())
            .collect();
        reads.iter().sum::<f32>() / reads.len().max(1) as f32
    }
}

#[derive(Clone, Debug)]
pub struct PassConcept {
    pub name: &'static str,
    pub strong: [RouteKind; 3],
    pub weak: [RouteKind; 3],
    /// The first back's route; a second back always stays in to block.
    pub back: RouteKind,
    /// Drop depth behind the line under center (shotgun QBs take a short drop from 5).
    pub drop: f32,
    /// Seconds after the snap before the QB will throw.
    pub read_at: f32,
    pub progression: &'static [Read],
    pub trick: PassTrick,
    /// How often play calling picks it, against 1 for an ordinary concept.
    pub weight: f32,
}

/// A pass concept with a play built around it (see the module header).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassTrick {
    None,
    /// The line pass-sets, then its middle three release (`play`'s
    /// `SCREEN_LEAD` before the QB looks) to lead for the back or receiver.
    Screen,
    /// A fake handoff to the back, who then stays in to block.
    PlayAction,
    /// Play action, then the QB rolls out to the strong side and throws on
    /// the move.
    Boot,
    /// The QB sprints out to the strong side at the snap, no fake.
    Rollout,
    /// Handoff to the back, who pitches it back to the QB.
    FleaFlicker,
    /// A toss sweep the back pulls up and throws.
    HalfbackPass,
}

impl PassTrick {
    /// The QB fakes a handoff, then throws.
    pub fn fakes_handoff(self) -> bool {
        matches!(self, Self::PlayAction | Self::Boot)
    }

    /// A pass dressed up as a run: the trick plays.
    pub fn is_run_fake(self) -> bool {
        matches!(self, Self::FleaFlicker | Self::HalfbackPass)
    }
}

use Read::{Back, Strong, Weak};
use RouteKind::*;

pub const PASS_CONCEPTS: &[PassConcept] = &[
    PassConcept {
        name: "Four Verticals",
        strong: [Go, Seam, Seam],
        weak: [Go, Seam, Hitch],
        back: Check,
        drop: 7.5,
        read_at: 1.4,
        progression: &[Strong(1), Weak(1), Strong(0), Weak(0), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Smash",
        strong: [Hitch, Corner, Drag],
        weak: [Hitch, Corner, Drag],
        back: Flat,
        drop: 6.5,
        read_at: 1.1,
        progression: &[Strong(1), Strong(0), Weak(1), Weak(0), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Slants",
        strong: [Slant, Slant, Flat],
        weak: [Slant, Slant, Flat],
        back: Flat,
        drop: 4.5,
        read_at: 0.8,
        progression: &[Strong(0), Strong(1), Weak(0), Weak(1), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Curl-Flat",
        strong: [Curl, Flat, Seam],
        weak: [Curl, Flat, Seam],
        back: Check,
        drop: 6.5,
        read_at: 1.2,
        progression: &[Strong(0), Strong(1), Weak(0), Weak(1), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Mesh",
        strong: [Corner, Drag, Seam],
        weak: [Go, Shallow, Seam],
        back: Swing,
        drop: 6.0,
        read_at: 1.1,
        progression: &[Strong(1), Weak(1), Back, Strong(0), Weak(0)],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Dagger",
        strong: [Dig, Seam, Flat],
        weak: [Post, Curl, Hitch],
        back: Check,
        drop: 7.5,
        read_at: 1.4,
        progression: &[Strong(1), Strong(0), Weak(0), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Flood",
        strong: [Go, Out, Flat],
        weak: [Post, Drag, Hitch],
        back: Check,
        drop: 7.0,
        read_at: 1.3,
        progression: &[Strong(1), Strong(2), Strong(0), Weak(0), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Quick Outs",
        strong: [QuickOut, Hitch, Flat],
        weak: [QuickOut, Hitch, Flat],
        back: Flat,
        drop: 4.5,
        read_at: 0.8,
        progression: &[Weak(0), Strong(0), Strong(1), Weak(1), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Stick",
        strong: [Fade, Hitch, Flat],
        weak: [Slant, Hitch, Flat],
        back: Check,
        drop: 5.0,
        read_at: 0.9,
        progression: &[Strong(1), Strong(2), Weak(0), Weak(1), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Levels",
        strong: [Dig, In, Seam],
        weak: [Comeback, Curl, Hitch],
        back: Check,
        drop: 7.0,
        read_at: 1.2,
        progression: &[Strong(1), Strong(0), Weak(0), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Y-Cross",
        strong: [Go, Cross, Flat],
        weak: [Post, Drag, Hitch],
        back: Check,
        drop: 7.5,
        read_at: 1.5,
        progression: &[Strong(1), Weak(0), Strong(2), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Drive",
        strong: [Dig, Shallow, Flat],
        weak: [Curl, Hitch, Hitch],
        back: Check,
        drop: 6.5,
        read_at: 1.1,
        progression: &[Strong(1), Strong(0), Weak(0), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Spacing",
        strong: [Hitch, Hitch, Flat],
        weak: [Hitch, Curl, Flat],
        back: Check,
        drop: 5.0,
        read_at: 0.9,
        progression: &[Strong(1), Strong(2), Strong(0), Weak(1), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Snag",
        strong: [Hook, Corner, Flat],
        weak: [Slant, Hitch, Flat],
        back: Check,
        drop: 6.0,
        read_at: 1.1,
        progression: &[Strong(0), Strong(2), Strong(1), Weak(0), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Mills",
        strong: [Post, Dig, Flat],
        weak: [Out, Curl, Hitch],
        back: Check,
        drop: 7.5,
        read_at: 1.5,
        progression: &[Strong(0), Strong(1), Weak(0), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Sail",
        strong: [Go, Corner, Flat],
        weak: [Dig, Drag, Hitch],
        back: Check,
        drop: 7.0,
        read_at: 1.4,
        progression: &[Strong(1), Strong(2), Weak(0), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Comebacks",
        strong: [Comeback, Seam, Flat],
        weak: [Comeback, Hitch, Flat],
        back: Check,
        drop: 7.0,
        read_at: 1.6,
        progression: &[Weak(0), Strong(0), Strong(1), Weak(1), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Post-Wheel",
        strong: [Post, Hitch, Drag],
        weak: [Curl, Hitch, Hitch],
        back: Wheel,
        drop: 7.0,
        read_at: 1.5,
        progression: &[Strong(0), Back, Weak(0), Strong(2), Strong(1)],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Scissors",
        strong: [Post, Corner, Flat],
        weak: [Slant, Hitch, Flat],
        back: Check,
        drop: 7.0,
        read_at: 1.4,
        progression: &[Strong(1), Strong(0), Strong(2), Weak(0), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Slant-Flat",
        strong: [Slant, Flat, Hitch],
        weak: [Slant, Flat, Hitch],
        back: Check,
        drop: 4.5,
        read_at: 0.8,
        progression: &[Weak(0), Weak(1), Strong(0), Strong(1), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Hank",
        strong: [Curl, Hook, Flat],
        weak: [Curl, Hook, Flat],
        back: Check,
        drop: 6.0,
        read_at: 1.2,
        progression: &[Strong(1), Strong(0), Weak(1), Strong(2), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Texas",
        strong: [Hitch, Hook, Flat],
        weak: [Slant, Hook, Flat],
        back: Angle,
        drop: 6.0,
        read_at: 1.1,
        progression: &[Back, Strong(1), Weak(1), Strong(0)],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Shallow Cross",
        strong: [Hook, Shallow, Flat],
        weak: [Dig, Hitch, Flat],
        back: Check,
        drop: 6.0,
        read_at: 1.0,
        progression: &[Strong(1), Weak(0), Strong(0), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Outs",
        strong: [Out, Hook, Flat],
        weak: [Out, Slant, Flat],
        back: Check,
        drop: 6.5,
        read_at: 1.3,
        progression: &[Weak(0), Strong(0), Strong(1), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Dig-Out",
        strong: [Dig, Out, Flat],
        weak: [Dig, In, Flat],
        back: Check,
        drop: 7.0,
        read_at: 1.4,
        progression: &[Weak(0), Strong(0), Strong(1), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Double Ins",
        strong: [In, Hook, Flat],
        weak: [In, Hitch, Flat],
        back: Check,
        drop: 5.5,
        read_at: 1.0,
        progression: &[Weak(0), Strong(0), Strong(1), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Curls",
        strong: [Curl, Curl, Flat],
        weak: [Curl, Curl, Flat],
        back: Check,
        drop: 7.0,
        read_at: 1.4,
        progression: &[Weak(0), Strong(0), Strong(1), Weak(1), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "RB Screen",
        strong: [Go, Go, Go],
        weak: [Go, Go, Hitch],
        back: Screen,
        drop: 7.5,
        read_at: 1.7,
        progression: &[Back],
        trick: PassTrick::Screen,
        weight: 2.4,
    },
    PassConcept {
        name: "Bubble Screen",
        strong: [Stalk, Bubble, Stalk],
        weak: [Stalk, Bubble, Flat],
        back: Check,
        drop: 1.0,
        read_at: 0.3,
        progression: &[Weak(1), Strong(1), Weak(0), Back],
        trick: PassTrick::None,
        weight: 5.8,
    },
    PassConcept {
        name: "Flea Flicker",
        strong: [Go, Post, Drag],
        weak: [Post, Go, Hitch],
        back: Block,
        drop: 7.0,
        read_at: 1.9,
        progression: &[Strong(1), Strong(0), Weak(0), Weak(1)],
        trick: PassTrick::FleaFlicker,
        weight: 0.12,
    },
    PassConcept {
        name: "HB Pass",
        strong: [Go, Post, Corner],
        weak: [Post, Go, Hitch],
        back: Block,
        drop: 0.0,
        read_at: 1.0,
        progression: &[Strong(0), Strong(1), Weak(0), Strong(2)],
        trick: PassTrick::HalfbackPass,
        weight: 0.04,
    },
    // New concepts go last: saved plays name a concept by its index.
    PassConcept {
        name: "Switch",
        strong: [Slant, Wheel, Flat],
        weak: [Hitch, Out, Flat],
        back: Check,
        drop: 7.0,
        read_at: 1.3,
        progression: &[Strong(1), Strong(0), Weak(1), Weak(0), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Corner-Post",
        strong: [Post, Corner, Drag],
        weak: [Dig, Hitch, Flat],
        back: Check,
        drop: 7.5,
        read_at: 1.6,
        progression: &[Strong(1), Strong(0), Weak(0), Strong(2), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Seattle",
        strong: [Hitch, Seam, Flat],
        weak: [Hitch, Seam, Flat],
        back: Check,
        drop: 6.5,
        read_at: 1.1,
        progression: &[Strong(1), Weak(1), Strong(0), Weak(0), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Corner-Wheel",
        strong: [Hitch, Corner, Drag],
        weak: [Curl, Hitch, Hitch],
        back: Wheel,
        drop: 7.0,
        read_at: 1.4,
        progression: &[Strong(1), Strong(0), Back, Weak(0), Strong(2)],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Y-Corner",
        strong: [Dig, Flat, Corner],
        weak: [Post, Hitch, Hitch],
        back: Check,
        drop: 7.0,
        read_at: 1.5,
        progression: &[Strong(2), Strong(0), Weak(0), Strong(1), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    // Long-developing concepts: the back mostly stays in to block.
    PassConcept {
        name: "PA Yankee",
        strong: [Post, Block, Block],
        weak: [Over, Drag, Hitch],
        back: Block,
        drop: 8.0,
        read_at: 1.9,
        progression: &[Strong(0), Weak(0), Weak(1)],
        trick: PassTrick::PlayAction,
        weight: 0.3,
    },
    PassConcept {
        name: "PA Shot",
        strong: [Go, Over, Block],
        weak: [SkinnyPost, Drag, Hitch],
        back: Block,
        drop: 8.0,
        read_at: 1.9,
        progression: &[Strong(0), Strong(1), Weak(0), Weak(1)],
        trick: PassTrick::PlayAction,
        weight: 0.36,
    },
    PassConcept {
        name: "PA Crossers",
        strong: [DeepComeback, Over, Flat],
        weak: [Post, Drag, Hitch],
        back: Block,
        drop: 8.0,
        read_at: 1.8,
        progression: &[Strong(1), Strong(0), Weak(0), Weak(1)],
        trick: PassTrick::PlayAction,
        weight: 0.44,
    },
    PassConcept {
        name: "PA Deep Dig",
        strong: [DeepDig, Block, Block],
        weak: [Go, Hook, Hitch],
        back: Block,
        drop: 8.0,
        read_at: 1.8,
        progression: &[Strong(0), Weak(0), Weak(1)],
        trick: PassTrick::PlayAction,
        weight: 0.5,
    },
    PassConcept {
        name: "Sluggo Seam",
        strong: [Sluggo, Seam, Flat],
        weak: [Curl, Hook, Hitch],
        back: Block,
        drop: 7.5,
        read_at: 1.7,
        progression: &[Strong(0), Strong(1), Weak(0), Weak(1)],
        trick: PassTrick::None,
        weight: 0.3,
    },
    PassConcept {
        name: "Hitch and Go",
        strong: [HitchAndGo, Hook, Flat],
        weak: [HitchAndGo, Drag, Hitch],
        back: Block,
        drop: 7.5,
        read_at: 1.7,
        progression: &[Strong(0), Strong(1), Weak(0), Weak(1)],
        trick: PassTrick::None,
        weight: 0.24,
    },
    PassConcept {
        name: "Out and Up",
        strong: [OutAndUp, Dig, Flat],
        weak: [Post, Hook, Hitch],
        back: Check,
        drop: 7.5,
        read_at: 1.7,
        progression: &[Strong(0), Strong(1), Weak(0), Weak(1), Back],
        trick: PassTrick::None,
        weight: 0.3,
    },
    PassConcept {
        name: "Double Post",
        strong: [Post, SkinnyPost, Flat],
        weak: [DeepDig, Drag, Hitch],
        back: Block,
        drop: 7.5,
        read_at: 1.6,
        progression: &[Strong(1), Strong(0), Weak(0), Weak(1)],
        trick: PassTrick::None,
        weight: 0.32,
    },
    PassConcept {
        name: "Post-Corner",
        strong: [DeepDig, PostCorner, Drag],
        weak: [Curl, Hook, Hitch],
        back: Block,
        drop: 7.5,
        read_at: 1.7,
        progression: &[Strong(1), Strong(0), Weak(0), Strong(2)],
        trick: PassTrick::None,
        weight: 0.24,
    },
    PassConcept {
        name: "Deep Outs",
        strong: [DeepOut, Seam, Flat],
        weak: [DeepOut, Hook, Hitch],
        back: Check,
        drop: 7.5,
        read_at: 1.7,
        progression: &[Weak(0), Strong(0), Strong(1), Weak(1), Back],
        trick: PassTrick::None,
        weight: 0.4,
    },
    PassConcept {
        name: "Deep Comebacks",
        strong: [DeepComeback, Dig, Flat],
        weak: [DeepComeback, Hook, Hitch],
        back: Block,
        drop: 7.5,
        read_at: 1.8,
        progression: &[Strong(1), Weak(0), Strong(0), Weak(1)],
        trick: PassTrick::None,
        weight: 0.4,
    },
    PassConcept {
        name: "Deep Over",
        strong: [Go, Over, Drag],
        weak: [DeepDig, Hook, Hitch],
        back: Block,
        drop: 7.5,
        read_at: 1.7,
        progression: &[Strong(1), Weak(0), Strong(2), Strong(0)],
        trick: PassTrick::None,
        weight: 0.36,
    },
    PassConcept {
        name: "Max Protect Shot",
        strong: [Go, Block, Block],
        weak: [SkinnyPost, Hook, Hitch],
        back: Block,
        drop: 8.0,
        read_at: 1.7,
        progression: &[Weak(0), Strong(0), Weak(1)],
        trick: PassTrick::None,
        weight: 0.24,
    },
    PassConcept {
        name: "Deep Sail",
        strong: [Go, DeepOut, Flat],
        weak: [Post, Drag, Hitch],
        back: Block,
        drop: 7.5,
        read_at: 1.7,
        progression: &[Strong(1), Strong(2), Strong(0), Weak(0), Weak(1)],
        trick: PassTrick::None,
        weight: 0.32,
    },
    PassConcept {
        name: "Tunnel Screen",
        strong: [Tunnel, Stalk, Stalk],
        weak: [Stalk, Stalk, Stalk],
        back: Block,
        drop: 5.5,
        read_at: 1.2,
        progression: &[Strong(0)],
        trick: PassTrick::Screen,
        weight: 1.9,
    },
    // Playtest round 14.
    PassConcept {
        name: "Whip",
        strong: [Go, Whip, Flat],
        weak: [Curl, Hook, Flat],
        back: Check,
        drop: 6.0,
        read_at: 1.2,
        progression: &[Strong(1), Weak(0), Strong(2), Strong(0), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Jerk",
        strong: [Hook, Jerk, Flat],
        weak: [Slant, Hitch, Flat],
        back: Check,
        drop: 5.5,
        read_at: 1.0,
        progression: &[Strong(1), Strong(0), Weak(0), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Tosser",
        strong: [Slant, Slant, Flat],
        weak: [Curl, Jerk, Flat],
        back: Swing,
        drop: 4.5,
        read_at: 0.8,
        progression: &[Strong(1), Strong(0), Back, Weak(0)],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Ohio",
        strong: [Go, Out, Flat],
        weak: [Slant, Drag, Hitch],
        back: Check,
        drop: 6.0,
        read_at: 1.2,
        progression: &[Strong(1), Strong(2), Weak(0), Strong(0), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Fade-Out",
        strong: [Fade, QuickOut, Flat],
        weak: [Slant, Hitch, Flat],
        back: Check,
        drop: 4.5,
        read_at: 0.9,
        progression: &[Strong(1), Strong(0), Weak(0), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Y-Delay",
        strong: [Curl, Go, Delay],
        weak: [Dig, Delay, Hitch],
        back: Flat,
        drop: 6.5,
        read_at: 1.4,
        progression: &[Strong(2), Strong(0), Weak(0), Back],
        trick: PassTrick::None,
        weight: 0.8,
    },
    PassConcept {
        name: "Follow",
        strong: [Shallow, In, Flat],
        weak: [Dig, Hitch, Flat],
        back: Check,
        drop: 6.0,
        read_at: 1.1,
        progression: &[Strong(0), Strong(1), Weak(0), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Texas Dig",
        strong: [Dig, Hook, Flat],
        weak: [Curl, Hitch, Flat],
        back: Angle,
        drop: 6.5,
        read_at: 1.2,
        progression: &[Back, Strong(0), Strong(1), Weak(0)],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Deep Curls",
        strong: [DeepCurl, Flat, Seam],
        weak: [DeepCurl, Drag, Hitch],
        back: Check,
        drop: 7.0,
        read_at: 1.6,
        progression: &[Strong(0), Weak(0), Strong(1), Weak(1), Back],
        trick: PassTrick::None,
        weight: 0.35,
    },
    PassConcept {
        name: "Stutter Seam",
        strong: [Hook, HitchAndGo, Flat],
        weak: [Curl, Drag, Hitch],
        back: Check,
        drop: 7.0,
        read_at: 1.5,
        progression: &[Strong(1), Strong(0), Weak(0), Weak(1), Back],
        trick: PassTrick::None,
        weight: 0.4,
    },
    PassConcept {
        name: "Swing Screen",
        strong: [Stalk, Stalk, Stalk],
        weak: [Hitch, Hitch, Stalk],
        back: Swing,
        drop: 4.0,
        read_at: 0.8,
        progression: &[Back, Weak(0)],
        trick: PassTrick::None,
        weight: 1.6,
    },
    PassConcept {
        name: "PA Leak",
        strong: [Go, Leak, Leak],
        weak: [Post, Drag, Hitch],
        back: Block,
        drop: 8.0,
        read_at: 1.9,
        progression: &[Strong(1), Weak(0), Weak(1), Strong(0)],
        trick: PassTrick::PlayAction,
        weight: 0.3,
    },
    PassConcept {
        name: "PA Glance",
        strong: [SkinnyPost, Flat, Drag],
        weak: [Dig, Drag, Hitch],
        back: Block,
        drop: 7.0,
        read_at: 1.6,
        progression: &[Strong(0), Weak(0), Strong(1), Weak(1)],
        trick: PassTrick::PlayAction,
        weight: 0.35,
    },
    PassConcept {
        name: "PA Slide",
        strong: [Go, Flat, Flat],
        weak: [Dig, Drag, Hitch],
        back: Block,
        drop: 6.5,
        read_at: 1.2,
        progression: &[Strong(1), Weak(1), Weak(0), Strong(0)],
        trick: PassTrick::PlayAction,
        weight: 0.5,
    },
    PassConcept {
        name: "Boot",
        strong: [Comeback, Flat, Drag],
        weak: [Cross, Drag, Hitch],
        back: Block,
        drop: 7.0,
        read_at: 1.6,
        progression: &[Strong(1), Weak(0), Strong(0), Weak(1)],
        trick: PassTrick::Boot,
        weight: 0.5,
    },
    PassConcept {
        name: "Boot Flood",
        strong: [Go, Out, Flat],
        weak: [Over, Drag, Hitch],
        back: Block,
        drop: 7.0,
        read_at: 1.7,
        progression: &[Strong(1), Strong(2), Weak(0), Strong(0)],
        trick: PassTrick::Boot,
        weight: 0.5,
    },
    PassConcept {
        name: "Sprint Out",
        strong: [Curl, Flat, Out],
        weak: [Drag, Hitch, Hitch],
        back: Block,
        drop: 6.0,
        read_at: 1.1,
        progression: &[Strong(1), Strong(0), Strong(2), Weak(0)],
        trick: PassTrick::Rollout,
        weight: 0.4,
    },
    PassConcept {
        name: "Sprint Smash",
        strong: [Hitch, Corner, Flat],
        weak: [Drag, Hitch, Hitch],
        back: Block,
        drop: 6.0,
        read_at: 1.1,
        progression: &[Strong(0), Strong(1), Strong(2), Weak(0)],
        trick: PassTrick::Rollout,
        weight: 0.35,
    },
    // Playtest round 23.
    PassConcept {
        name: "China",
        strong: [In, Corner, Flat],
        weak: [Slant, Hitch, Flat],
        back: Check,
        drop: 6.0,
        read_at: 1.1,
        progression: &[Strong(0), Strong(1), Weak(0), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Bench",
        strong: [QuickOut, DeepOut, Flat],
        weak: [Post, Hook, Hitch],
        back: Check,
        drop: 7.0,
        read_at: 1.4,
        progression: &[Strong(1), Strong(0), Weak(0), Back],
        trick: PassTrick::None,
        weight: 0.5,
    },
    PassConcept {
        name: "Lookie",
        strong: [Hitch, Slant, Flat],
        weak: [Hitch, Slant, Flat],
        back: Check,
        drop: 4.5,
        read_at: 0.8,
        progression: &[Strong(1), Weak(1), Strong(0), Weak(0), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Slot Fade",
        strong: [Hitch, Fade, Flat],
        weak: [Slant, Hitch, Flat],
        back: Check,
        drop: 5.0,
        read_at: 1.1,
        progression: &[Strong(1), Strong(0), Weak(0), Back],
        trick: PassTrick::None,
        weight: 0.7,
    },
    PassConcept {
        name: "Mesh Wheel",
        strong: [Post, Drag, Hook],
        weak: [Corner, Shallow, Hitch],
        back: Wheel,
        drop: 6.5,
        read_at: 1.2,
        progression: &[Strong(1), Weak(1), Back, Weak(0), Strong(2)],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Mesh Sit",
        strong: [Corner, Drag, Hook],
        weak: [Curl, Shallow, Hook],
        back: Swing,
        drop: 6.0,
        read_at: 1.1,
        progression: &[Strong(1), Weak(1), Strong(2), Weak(0), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Dig-Cross",
        strong: [Dig, Cross, Flat],
        weak: [Dig, Drag, Hitch],
        back: Check,
        drop: 7.5,
        read_at: 1.4,
        progression: &[Strong(1), Weak(0), Strong(0), Strong(2), Back],
        trick: PassTrick::None,
        weight: 0.7,
    },
    PassConcept {
        name: "Whip-Dig",
        strong: [Whip, Dig, Flat],
        weak: [Curl, Hook, Flat],
        back: Check,
        drop: 6.5,
        read_at: 1.2,
        progression: &[Strong(0), Strong(1), Weak(0), Back],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Angle-Corner",
        strong: [Hitch, Corner, Flat],
        weak: [Curl, Drag, Hitch],
        back: Angle,
        drop: 6.5,
        read_at: 1.2,
        progression: &[Strong(1), Back, Strong(0), Weak(0)],
        trick: PassTrick::None,
        weight: 1.0,
    },
    PassConcept {
        name: "Shake",
        strong: [PostCorner, Hook, Flat],
        weak: [Dig, Drag, Hitch],
        back: Block,
        drop: 7.5,
        read_at: 1.7,
        progression: &[Strong(0), Strong(1), Weak(0), Weak(1)],
        trick: PassTrick::None,
        weight: 0.3,
    },
    PassConcept {
        name: "Double Moves",
        strong: [Sluggo, OutAndUp, Flat],
        weak: [HitchAndGo, Hook, Hitch],
        back: Block,
        drop: 7.5,
        read_at: 1.7,
        progression: &[Strong(1), Strong(0), Weak(0), Weak(1)],
        trick: PassTrick::None,
        weight: 0.2,
    },
    PassConcept {
        name: "Cross Country",
        strong: [Post, Over, Flat],
        weak: [Over, Drag, Hitch],
        back: Block,
        drop: 8.0,
        read_at: 1.8,
        progression: &[Strong(1), Weak(0), Strong(0), Weak(1)],
        trick: PassTrick::None,
        weight: 0.3,
    },
    PassConcept {
        name: "PA Seam",
        strong: [Comeback, Seam, Flat],
        weak: [Dig, Seam, Hitch],
        back: Block,
        drop: 7.5,
        read_at: 1.6,
        progression: &[Strong(1), Weak(1), Strong(0), Weak(0)],
        trick: PassTrick::PlayAction,
        weight: 0.28,
    },
    PassConcept {
        name: "PA Mills",
        strong: [Post, Dig, Flat],
        weak: [Over, Drag, Hitch],
        back: Block,
        drop: 8.0,
        read_at: 1.8,
        progression: &[Strong(0), Strong(1), Weak(0), Strong(2)],
        trick: PassTrick::PlayAction,
        weight: 0.28,
    },
    PassConcept {
        name: "PA Sluggo",
        strong: [Sluggo, Hook, Flat],
        weak: [Curl, Drag, Hitch],
        back: Block,
        drop: 7.5,
        read_at: 1.7,
        progression: &[Strong(0), Strong(1), Weak(0), Weak(1)],
        trick: PassTrick::PlayAction,
        weight: 0.25,
    },
    PassConcept {
        name: "Boot Over",
        strong: [DeepComeback, Flat, Drag],
        weak: [Over, Drag, Hitch],
        back: Block,
        drop: 7.0,
        read_at: 1.7,
        progression: &[Strong(1), Weak(0), Strong(0), Weak(1)],
        trick: PassTrick::Boot,
        weight: 0.4,
    },
    PassConcept {
        name: "Sprint Comeback",
        strong: [Comeback, QuickOut, Flat],
        weak: [Cross, Hitch, Hitch],
        back: Block,
        drop: 6.0,
        read_at: 1.2,
        progression: &[Strong(1), Strong(0), Strong(2), Weak(0)],
        trick: PassTrick::Rollout,
        weight: 0.35,
    },
];

/// Gaps along the line, counted out from the center on one side: A between
/// center and guard, B guard–tackle, C outside the tackle, D outside the
/// tight end (or where he would be).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Gap {
    A,
    B,
    C,
    D,
}

impl Gap {
    /// 0 for A up to 3 for D.
    pub fn depth(self) -> usize {
        match self {
            Gap::A => 0,
            Gap::B => 1,
            Gap::C => 2,
            Gap::D => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum RunScheme {
    /// Everyone steps play side and blocks the man in his play-side gap;
    /// uncovered linemen double, then climb. The back reads it: press,
    /// cut back or bounce.
    Zone,
    /// Down blocks on the play side, the back-side guard pulls through the
    /// hole, a back or tight end kicks out the end man.
    Power,
    /// Power with both back-side guard and tackle pulling, after a counter
    /// step by the back.
    Counter,
    /// The line sets as if to pass, the QB drops, and the back takes a late
    /// handoff into the rush lanes that opened.
    Draw,
    /// The play-side tackle (or end) is left unblocked; the back-side guard
    /// pulls and kicks him out, and the line blocks down past him.
    Trap,
    /// Downhill: the line drives the man in front of it, doubles where it
    /// can, and the back presses the hole.
    Duo,
    /// A fullback (or tight end) leads through the hole on the play-side
    /// linebacker; the line blocks the man in front of it.
    Lead,
    /// Pin and pull to the perimeter: the play side blocks down, the
    /// play-side guard pulls around them, and the back runs wide.
    Sweep,
    /// The buck sweep: a handoff to the perimeter behind both guards, the
    /// line blocking down.
    Buck,
    /// Zone one way, with a fullback or tight end crossing back to kick out
    /// the back-side end, so the back can cut back.
    SplitZone,
}

#[derive(Clone, Debug)]
pub struct RunConcept {
    pub name: &'static str,
    pub gap: Gap,
    pub scheme: RunScheme,
    pub carrier: RunCarrier,
    /// Needs a shotgun snap.
    pub gun: bool,
    /// How often play calling picks it, against 1 for an ordinary concept.
    pub weight: f32,
}

/// Who runs a run concept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunCarrier {
    Back,
    /// The QB keeps it by design.
    Qb,
    /// The zone read: the back-side end is left unblocked, and the QB
    /// hands off or keeps it by what he does (`play`'s `READ_*`).
    Read,
    /// A receiver in motion, handed the ball at full speed on his way past
    /// the QB.
    Jet,
    /// The fullback (or second back).
    Fullback,
    /// The QB, straight ahead from under center.
    Sneak,
}

impl RunCarrier {
    /// The QB runs it by design.
    pub fn is_qb(self) -> bool {
        matches!(self, Self::Qb | Self::Sneak)
    }
}

pub const RUN_CONCEPTS: &[RunConcept] = &[
    RunConcept {
        name: "Inside Zone",
        gap: Gap::B,
        scheme: RunScheme::Zone,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 1.0,
    },
    RunConcept {
        name: "Outside Zone",
        gap: Gap::D,
        scheme: RunScheme::Zone,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 1.0,
    },
    RunConcept {
        name: "Power",
        gap: Gap::B,
        scheme: RunScheme::Power,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 1.0,
    },
    RunConcept {
        name: "Counter",
        gap: Gap::C,
        scheme: RunScheme::Counter,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 1.0,
    },
    RunConcept {
        name: "Draw",
        gap: Gap::A,
        scheme: RunScheme::Draw,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 1.0,
    },
    RunConcept {
        name: "Tight Zone",
        gap: Gap::A,
        scheme: RunScheme::Zone,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 1.0,
    },
    RunConcept {
        name: "Mid Zone",
        gap: Gap::C,
        scheme: RunScheme::Zone,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 1.0,
    },
    RunConcept {
        name: "Power Off-Tackle",
        gap: Gap::C,
        scheme: RunScheme::Power,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 1.0,
    },
    RunConcept {
        name: "Counter Inside",
        gap: Gap::B,
        scheme: RunScheme::Counter,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 1.0,
    },
    RunConcept {
        name: "Trap",
        gap: Gap::B,
        scheme: RunScheme::Trap,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 1.0,
    },
    RunConcept {
        name: "Duo",
        gap: Gap::A,
        scheme: RunScheme::Duo,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 1.0,
    },
    RunConcept {
        name: "Iso",
        gap: Gap::B,
        scheme: RunScheme::Lead,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 1.0,
    },
    RunConcept {
        name: "Lead Off-Tackle",
        gap: Gap::C,
        scheme: RunScheme::Lead,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 1.0,
    },
    RunConcept {
        name: "Toss Sweep",
        gap: Gap::D,
        scheme: RunScheme::Sweep,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 1.0,
    },
    RunConcept {
        name: "Split Zone",
        gap: Gap::B,
        scheme: RunScheme::SplitZone,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 1.0,
    },
    RunConcept {
        name: "QB Draw",
        gap: Gap::A,
        scheme: RunScheme::Draw,
        carrier: RunCarrier::Qb,
        gun: true,
        weight: 0.35,
    },
    RunConcept {
        name: "QB Power",
        gap: Gap::B,
        scheme: RunScheme::Power,
        carrier: RunCarrier::Qb,
        gun: true,
        weight: 0.4,
    },
    RunConcept {
        name: "Zone Read",
        gap: Gap::B,
        scheme: RunScheme::Zone,
        carrier: RunCarrier::Read,
        gun: true,
        weight: 1.0,
    },
    // New concepts go last: saved plays name a concept by its index.
    RunConcept {
        name: "Duo Off-Guard",
        gap: Gap::B,
        scheme: RunScheme::Duo,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 1.0,
    },
    RunConcept {
        name: "Draw Off-Guard",
        gap: Gap::B,
        scheme: RunScheme::Draw,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 1.0,
    },
    RunConcept {
        name: "Wide Zone Read",
        gap: Gap::D,
        scheme: RunScheme::Zone,
        carrier: RunCarrier::Read,
        gun: true,
        weight: 1.0,
    },
    RunConcept {
        name: "Buck Sweep",
        gap: Gap::D,
        scheme: RunScheme::Buck,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 1.0,
    },
    RunConcept {
        name: "Power Sweep",
        gap: Gap::D,
        scheme: RunScheme::Power,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 0.8,
    },
    RunConcept {
        name: "Counter Sweep",
        gap: Gap::D,
        scheme: RunScheme::Counter,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 0.8,
    },
    RunConcept {
        name: "Wide Draw",
        gap: Gap::C,
        scheme: RunScheme::Draw,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 0.6,
    },
    RunConcept {
        name: "QB Counter",
        gap: Gap::B,
        scheme: RunScheme::Counter,
        carrier: RunCarrier::Qb,
        gun: true,
        weight: 0.3,
    },
    RunConcept {
        name: "Counter Read",
        gap: Gap::C,
        scheme: RunScheme::Counter,
        carrier: RunCarrier::Read,
        gun: true,
        weight: 0.7,
    },
    // Playtest round 14.
    RunConcept {
        name: "Jet Sweep",
        gap: Gap::D,
        scheme: RunScheme::Zone,
        carrier: RunCarrier::Jet,
        gun: false,
        weight: 0.5,
    },
    RunConcept {
        name: "Jet Power",
        gap: Gap::C,
        scheme: RunScheme::Power,
        carrier: RunCarrier::Jet,
        gun: false,
        weight: 0.25,
    },
    RunConcept {
        name: "FB Dive",
        gap: Gap::A,
        scheme: RunScheme::Duo,
        carrier: RunCarrier::Fullback,
        gun: false,
        weight: 0.6,
    },
    RunConcept {
        name: "FB Trap",
        gap: Gap::A,
        scheme: RunScheme::Trap,
        carrier: RunCarrier::Fullback,
        gun: false,
        weight: 0.35,
    },
    RunConcept {
        name: "QB Sneak",
        gap: Gap::A,
        scheme: RunScheme::Duo,
        carrier: RunCarrier::Sneak,
        gun: false,
        weight: 0.05,
    },
    RunConcept {
        name: "QB Sweep",
        gap: Gap::D,
        scheme: RunScheme::Power,
        carrier: RunCarrier::Qb,
        gun: true,
        weight: 0.3,
    },
    RunConcept {
        name: "Trap Off-Tackle",
        gap: Gap::C,
        scheme: RunScheme::Trap,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 0.7,
    },
    RunConcept {
        name: "Split Zone Wide",
        gap: Gap::C,
        scheme: RunScheme::SplitZone,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 0.8,
    },
    // Playtest round 23.
    RunConcept {
        name: "Blast",
        gap: Gap::A,
        scheme: RunScheme::Lead,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 0.4,
    },
    RunConcept {
        name: "Quick Trap",
        gap: Gap::A,
        scheme: RunScheme::Trap,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 0.35,
    },
    RunConcept {
        name: "Duo Off-Tackle",
        gap: Gap::C,
        scheme: RunScheme::Duo,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 0.9,
    },
    RunConcept {
        name: "Split Zone Tight",
        gap: Gap::A,
        scheme: RunScheme::SplitZone,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 0.45,
    },
    RunConcept {
        name: "Pin and Pull",
        gap: Gap::C,
        scheme: RunScheme::Buck,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 0.5,
    },
    RunConcept {
        name: "Quick Toss",
        gap: Gap::C,
        scheme: RunScheme::Sweep,
        carrier: RunCarrier::Back,
        gun: false,
        weight: 0.6,
    },
    RunConcept {
        name: "Power Read",
        gap: Gap::C,
        scheme: RunScheme::Power,
        carrier: RunCarrier::Read,
        gun: true,
        weight: 0.5,
    },
    RunConcept {
        name: "Split Zone Read",
        gap: Gap::B,
        scheme: RunScheme::SplitZone,
        carrier: RunCarrier::Read,
        gun: true,
        weight: 0.5,
    },
    RunConcept {
        name: "QB Iso",
        gap: Gap::A,
        scheme: RunScheme::Lead,
        carrier: RunCarrier::Qb,
        gun: true,
        weight: 0.2,
    },
    RunConcept {
        name: "QB Zone",
        gap: Gap::C,
        scheme: RunScheme::Zone,
        carrier: RunCarrier::Qb,
        gun: true,
        weight: 0.2,
    },
    RunConcept {
        name: "FB Belly",
        gap: Gap::B,
        scheme: RunScheme::Duo,
        carrier: RunCarrier::Fullback,
        gun: false,
        weight: 0.35,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Coverage {
    /// Man everywhere, no deep help, everyone else blitzes.
    Cover0,
    /// Man with a deep middle safety and a robber.
    Cover1,
    /// Two deep halves, five underneath zones.
    Cover2,
    /// Two deep halves, man underneath.
    Cover2Man,
    /// Three deep thirds, four underneath zones.
    Cover3,
    /// Four deep quarters, three underneath zones.
    Cover4,
    /// Quarters to the strength, Cover 2 to the weak side.
    Cover6,
    /// Cover 2 with the middle linebacker running the deep middle.
    Tampa2,
    /// A zone blitz: three deep, three under with the weak-side end
    /// dropping into the flat, five rushing.
    FireZone,
    // New coverages go last: saved snaps name one by its index.
    /// Cover 3 rolled to the strength: that corner sits in the flat and the
    /// strong safety takes his third.
    Cloud,
    /// Cover 6 the other way round: Cover 2 to the strength, quarters to
    /// the weak side.
    Cover8,
    /// Cover 2 turned inside out: the corners run back to the deep halves,
    /// the free safety takes the deep middle and the strong safety drops
    /// into the weak flat.
    Invert,
    /// Three rush and eight cover: three deep, five under.
    DropEight,
    /// The strong safety comes off the edge; man behind him, with the free
    /// safety deep.
    SafetyBlitz,
    /// Two deep halves with only four under them, and a linebacker coming.
    TwoFire,
    /// Man with the free safety over the top of their best receiver, and
    /// an extra man robbing the middle.
    Bracket,
}

impl Coverage {
    pub const COUNT: usize = 16;
    pub const ALL: [Coverage; Self::COUNT] = [
        Coverage::Cover0,
        Coverage::Cover1,
        Coverage::Cover2,
        Coverage::Cover2Man,
        Coverage::Cover3,
        Coverage::Cover4,
        Coverage::Cover6,
        Coverage::Tampa2,
        Coverage::FireZone,
        Coverage::Cloud,
        Coverage::Cover8,
        Coverage::Invert,
        Coverage::DropEight,
        Coverage::SafetyBlitz,
        Coverage::TwoFire,
        Coverage::Bracket,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Coverage::Cover0 => "Cover 0",
            Coverage::Cover1 => "Cover 1",
            Coverage::Cover2 => "Cover 2",
            Coverage::Cover2Man => "Cover 2 Man",
            Coverage::Cover3 => "Cover 3",
            Coverage::Cover4 => "Cover 4",
            Coverage::Cover6 => "Cover 6",
            Coverage::Tampa2 => "Tampa 2",
            Coverage::FireZone => "Fire Zone",
            Coverage::Cloud => "Cover 3 Cloud",
            Coverage::Cover8 => "Cover 8",
            Coverage::Invert => "Cover 2 Invert",
            Coverage::DropEight => "Drop 8",
            Coverage::SafetyBlitz => "Safety Blitz",
            Coverage::TwoFire => "Cover 2 Fire",
            Coverage::Bracket => "Cover 1 Bracket",
        }
    }

    pub fn is_man(self) -> bool {
        matches!(
            self,
            Coverage::Cover0
                | Coverage::Cover1
                | Coverage::Cover2Man
                | Coverage::SafetyBlitz
                | Coverage::Bracket
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OffensePlay {
    Pass {
        concept: usize,
    },
    Run {
        concept: usize,
        right: bool,
    },
    /// The QB takes a knee (victory formation).
    Kneel,
    /// The QB spikes the ball to stop the clock.
    Spike,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OffenseCall {
    pub formation: usize,
    pub play: OffensePlay,
}

impl OffenseCall {
    /// Uniform mode: any formation, a pass 55% of the time, any concept.
    pub fn uniform(rng: &mut Pcg32) -> Self {
        let formation = rng.below(FORMATIONS.len() as u32) as usize;
        let play = if rng.chance(0.55) {
            OffensePlay::Pass {
                concept: rng.below(PASS_CONCEPTS.len() as u32) as usize,
            }
        } else {
            loop {
                let run = OffensePlay::Run {
                    concept: rng.below(RUN_CONCEPTS.len() as u32) as usize,
                    right: rng.chance(0.5),
                };
                if Self::legal(&FORMATIONS[formation], run) {
                    break run;
                }
            }
        };
        Self { formation, play }
    }

    pub fn formation(&self) -> &'static Formation {
        &FORMATIONS[self.formation]
    }

    /// Whether `play` can be run from `formation` (gun-only runs, a sneak
    /// from under center, a fullback run with a fullback).
    pub fn legal(formation: &Formation, play: OffensePlay) -> bool {
        match play {
            OffensePlay::Run { concept, .. } => {
                let c = &RUN_CONCEPTS[concept];
                !(c.gun && formation.under_center)
                    && match c.carrier {
                        RunCarrier::Fullback => formation.has_fullback(),
                        RunCarrier::Sneak => formation.under_center,
                        _ => true,
                    }
            }
            _ => true,
        }
    }

    pub fn is_pass(&self) -> bool {
        matches!(self.play, OffensePlay::Pass { .. })
    }

    pub fn play_name(&self) -> String {
        match self.play {
            OffensePlay::Pass { concept } => PASS_CONCEPTS[concept].name.to_string(),
            OffensePlay::Run { concept, right } => format!(
                "{} {}",
                RUN_CONCEPTS[concept].name,
                if right { "Right" } else { "Left" }
            ),
            OffensePlay::Kneel => "Kneel".to_string(),
            OffensePlay::Spike => "Spike".to_string(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefenseCall {
    pub package: DefPackage,
    pub coverage: Coverage,
    #[serde(default)]
    pub watch: QbWatch,
}

/// What the defense does about a quarterback who runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum QbWatch {
    #[default]
    None,
    /// The outside rushers keep him in the pocket: they stay outside him
    /// and never rush past his depth.
    Contain,
    /// One defender does nothing but mirror him.
    Spy,
}

impl DefenseCall {
    /// The coverage, and what it does about the quarterback.
    pub fn coverage_label(&self) -> String {
        let watch = match self.watch {
            QbWatch::None => "",
            QbWatch::Contain => ", QB contain",
            QbWatch::Spy => ", QB spy",
        };
        format!("{}{watch}", self.coverage.label())
    }

    /// Uniform mode: the package follows the offense's personnel (the defense
    /// substitutes), and the coverage is random.
    pub fn uniform(personnel: OffPersonnel, rng: &mut Pcg32) -> Self {
        let roll = rng.next_f32();
        let package = match personnel {
            OffPersonnel::P10 if roll < 0.6 => DefPackage::Dime,
            OffPersonnel::P10 if roll < 0.85 => DefPackage::Nickel,
            OffPersonnel::P10 if roll < 0.93 => DefPackage::Odd,
            OffPersonnel::P10 => DefPackage::Mug,
            OffPersonnel::P11 if roll < 0.13 => DefPackage::Base,
            OffPersonnel::P11 if roll < 0.75 => DefPackage::Nickel,
            OffPersonnel::P11 if roll < 0.85 => DefPackage::Dime,
            OffPersonnel::P11 if roll < 0.92 => DefPackage::Odd,
            OffPersonnel::P11 => DefPackage::Mug,
            OffPersonnel::P12 if roll < 0.45 => DefPackage::Base,
            OffPersonnel::P12 if roll < 0.85 => DefPackage::Nickel,
            OffPersonnel::P12 if roll < 0.9 => DefPackage::Odd,
            OffPersonnel::P12 => DefPackage::FiveTwo,
            OffPersonnel::P13 | OffPersonnel::P21 if roll < 0.7 => DefPackage::Base,
            OffPersonnel::P13 | OffPersonnel::P21 if roll < 0.8 => DefPackage::Nickel,
            OffPersonnel::P13 | OffPersonnel::P21 => DefPackage::FiveTwo,
        };
        // Cover 0 is a pressure call, so it comes up less often.
        const WEIGHTS: [f32; Coverage::COUNT] = [
            0.5, 1.5, 1.0, 0.6, 1.5, 1.0, 0.7, 0.6, 0.5, 0.5, 0.5, 0.5, 0.4, 0.4, 0.4, 0.5,
        ];
        let mut pick = rng.next_f32() * WEIGHTS.iter().sum::<f32>();
        let mut coverage = Coverage::Cover4;
        for (c, w) in Coverage::ALL.into_iter().zip(WEIGHTS) {
            if pick < w {
                coverage = c;
                break;
            }
            pick -= w;
        }
        Self {
            package,
            coverage,
            watch: QbWatch::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_stay_on_the_field() {
        let los = 105.0;
        for kind in [
            Go,
            Fade,
            Seam,
            Slant,
            Out,
            Corner,
            Wheel,
            Drag,
            Flat,
            Swing,
            Over,
            PostCorner,
            OutAndUp,
            DeepComeback,
            Tunnel,
            Whip,
            Jerk,
            Leak,
            Delay,
        ] {
            for (y, outside) in [(3.0, -1.0), (50.0, 1.0), (26.0, 1.0)] {
                let r = Route::build(kind, Vec2::new(los - 1.0, y), outside, los);
                for p in &r.points {
                    assert!(p.x <= TOTAL_LENGTH - ROUTE_MARGIN + 1e-4);
                    assert!((ROUTE_MARGIN..=FIELD_WIDTH - ROUTE_MARGIN).contains(&p.y));
                }
            }
        }
    }

    #[test]
    fn sharp_breaks_slow_the_receiver_more() {
        let start = Vec2::new(30.0, 10.0);
        let hitch = Route::build(Hitch, start, -1.0, 31.0);
        let out = Route::build(Out, start, -1.0, 31.0);
        let slant = Route::build(Slant, start, -1.0, 31.0);
        let speed = |r: &Route| r.break_speed(0, 10.0, 13.0, 0.5);
        assert!(speed(&hitch) < 3.5, "comeback break nearly stops");
        assert!((3.5..6.0).contains(&speed(&out)), "square break");
        assert!(speed(&slant) > 7.0, "slant stem barely bends");
        assert_eq!(
            hitch.break_speed(hitch.points.len() - 1, 10.0, 13.0, 0.5),
            0.0
        );
    }

    #[test]
    fn timeline_slows_for_the_break() {
        let runner = crate::players::Physical {
            speed: 10.0,
            accel: 8.0,
            cut: 12.0,
            mass: 200.0,
            strength: 1.0,
        };
        let r = Route::build(QuickOut, Vec2::new(29.0, 20.0), -1.0, 30.0);
        let line = r.timeline(0, r.start, Vec2::ZERO, &runner, 0.5, 0.0, 0.1, 30);
        // He gets to the break (5 yards past the line) and turns out.
        let at_break = line
            .iter()
            .position(|p| p.x >= 34.9)
            .expect("reaches the break");
        let flat_out = r.predict(0, r.start, 10.0, at_break as f32 * 0.1);
        assert!(
            line[at_break].y > flat_out.y - 1e-3,
            "no faster than flat out"
        );
        let end = line.last().unwrap();
        assert!((end.x - 35.0).abs() < 0.3 && end.y < 15.0, "{end:?}");
    }

    #[test]
    fn prediction_walks_the_path() {
        let r = Route::build(Out, Vec2::new(29.0, 10.0), -1.0, 30.0);
        // 10 yards up the stem, then 2 yards toward the sideline.
        let p = r.predict(0, r.start, 10.0, 1.2);
        assert!(
            (p.x - 39.0).abs() < 1e-3 && (p.y - 8.0).abs() < 1e-3,
            "{p:?}"
        );
    }
}
