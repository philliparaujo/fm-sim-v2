//! The playbook as data: routes, pass concepts, run concepts, coverages, and
//! the calls each side makes before the snap.
//!
//! - A route is a few waypoints relative to the receiver's alignment: yards
//!   past the line of scrimmage, and yards toward his near sideline. At the
//!   snap it becomes an absolute path ([`Route`]) the receiver runs and the
//!   QB can sample to lead him. The receiver brakes for each break to the
//!   speed at which his body can make that turn within `BREAK_RADIUS`
//!   ([`Route::break_speed`]), so a slant stem barely slows him and a
//!   comeback nearly stops him.
//! - A pass concept gives routes by receiver number (#1 = widest) on the
//!   strong and weak sides, a route for the first back, a drop depth, when the
//!   QB starts reading, and his progression. Each route has a designed time
//!   to be open ([`RouteKind::open_at`]); the QB reads a receiver when his
//!   route gets there, not before.
//! - A run concept gives an aiming point: lateral yards from the ball toward
//!   the play side.
//!
//! Calls here are Uniform mode (random among legal calls). Smart and
//! Tendency modes arrive with game flow in Phase 5.

use serde::Serialize;

use crate::formation::{FORMATIONS, Formation};
use crate::math::Vec2;
use crate::personnel::{DefPackage, OffPersonnel};
use crate::rng::Pcg32;
use crate::units::{FIELD_WIDTH, TOTAL_LENGTH};

/// Routes stay this far inside the sidelines and the end line.
const ROUTE_MARGIN: f32 = 1.5;
/// How tightly (yards) a receiver turns at a break; good route runners
/// take it at speed (`route` skill widens the allowance by up to half).
const BREAK_RADIUS: f32 = 1.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum RouteKind {
    Go,
    Fade,
    Seam,
    Slant,
    Hitch,
    Curl,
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
    /// Back checks for blitz, then releases short.
    Check,
    /// Stays in to pass block.
    Block,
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
            RouteKind::Check => "check",
            RouteKind::Block => "block",
        }
    }

    /// Waypoints: (yards past the line of scrimmage, yards toward the near sideline
    /// from the receiver's starting spot). The receiver stops at the last one.
    fn shape(self) -> &'static [(f32, f32)] {
        match self {
            RouteKind::Go => &[(55.0, 0.0)],
            RouteKind::Fade => &[(8.0, 1.5), (50.0, 5.0)],
            RouteKind::Seam => &[(55.0, -1.0)],
            RouteKind::Slant => &[(1.5, 0.0), (13.0, -11.0), (24.0, -24.0)],
            RouteKind::Hitch => &[(6.0, 0.0), (5.0, -0.3)],
            RouteKind::Curl => &[(12.0, 0.0), (10.5, -1.5)],
            RouteKind::QuickOut => &[(5.0, 0.0), (5.0, 20.0)],
            RouteKind::Out => &[(10.0, 0.0), (10.0, 20.0)],
            RouteKind::Dig => &[(12.0, 0.0), (12.0, -30.0)],
            RouteKind::Post => &[(12.0, 0.0), (45.0, -18.0)],
            RouteKind::Corner => &[(12.0, 0.0), (32.0, 14.0)],
            RouteKind::Comeback => &[(15.0, 0.0), (12.5, 3.0)],
            RouteKind::Drag => &[(2.0, -2.0), (6.0, -12.0), (6.0, -45.0)],
            RouteKind::Shallow => &[(2.0, -2.0), (3.0, -10.0), (3.0, -45.0)],
            RouteKind::In => &[(6.0, 0.0), (6.0, -25.0)],
            RouteKind::Cross => &[(4.0, -2.0), (10.0, -8.0), (14.0, -40.0)],
            RouteKind::Flat => &[(1.0, 4.0), (3.0, 20.0)],
            RouteKind::Swing => &[(-2.0, 4.0), (0.0, 10.0), (4.0, 20.0)],
            RouteKind::Wheel => &[(0.0, 5.0), (3.0, 11.0), (45.0, 13.0)],
            RouteKind::Check => &[(2.0, 1.5), (4.0, 2.5)],
            RouteKind::Block => &[],
        }
    }

    /// Seconds after the snap before the receiver releases.
    pub fn release_delay(self) -> f32 {
        match self {
            RouteKind::Check => 0.9,
            _ => 0.0,
        }
    }

    /// Seconds after the snap when the route is designed to come open
    /// (about when its break happens): when the QB gets to him.
    pub fn open_at(self) -> f32 {
        match self {
            RouteKind::Slant => 0.8,
            RouteKind::QuickOut | RouteKind::Flat => 1.0,
            RouteKind::Swing => 1.1,
            RouteKind::Hitch | RouteKind::Shallow => 1.2,
            RouteKind::In => 1.4,
            RouteKind::Drag => 1.6,
            RouteKind::Out | RouteKind::Check => 1.7,
            RouteKind::Curl => 1.9,
            RouteKind::Seam => 2.0,
            RouteKind::Dig => 2.1,
            RouteKind::Fade => 2.2,
            RouteKind::Comeback => 2.3,
            RouteKind::Go | RouteKind::Post | RouteKind::Corner | RouteKind::Cross => 2.4,
            RouteKind::Wheel => 2.6,
            RouteKind::Block => f32::INFINITY,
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

    /// Where a receiver at `pos`, heading for waypoint `next`, will be every
    /// `step` seconds for `n` steps, running it as he really does: waiting
    /// `wait` seconds to release, speeding up at his `accel` from `v0`, and
    /// braking (at `cut`) to each break's speed, then stopping at the end.
    #[allow(clippy::too_many_arguments)]
    pub fn timeline(
        &self,
        next: usize,
        pos: Vec2,
        v0: f32,
        runner: &crate::players::Physical,
        skill: f32,
        wait: f32,
        step: f32,
        n: usize,
    ) -> Vec<Vec2> {
        let mut out = Vec::with_capacity(n);
        let (mut at, mut k, mut v) = (pos, next, v0);
        let mut clock = 0.0;
        for _ in 0..n {
            out.push(at);
            clock += step;
            if clock <= wait {
                continue;
            }
            let Some(&goal) = self.points.get(k) else {
                continue;
            };
            let d = at.distance(goal);
            let exit = self.break_speed(k, runner.speed, runner.cut, skill);
            let cap = (exit * exit + 2.0 * runner.cut * d)
                .sqrt()
                .min(runner.speed);
            v = if v < cap {
                (v + runner.accel * step).min(cap)
            } else {
                (v - runner.cut * step).max(cap)
            };
            let mut left = v * step;
            while left > 0.0 && k < self.points.len() {
                let seg = self.points[k] - at;
                let len = seg.length();
                if len > left {
                    at += seg * (left / len);
                    break;
                }
                at = self.points[k];
                left -= len;
                if k + 1 < self.points.len() {
                    k += 1;
                } else {
                    v = 0.0;
                    break;
                }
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
    },
    PassConcept {
        name: "Smash",
        strong: [Hitch, Corner, Drag],
        weak: [Hitch, Corner, Drag],
        back: Flat,
        drop: 6.5,
        read_at: 1.1,
        progression: &[Strong(1), Strong(0), Weak(1), Weak(0), Back],
    },
    PassConcept {
        name: "Slants",
        strong: [Slant, Slant, Flat],
        weak: [Slant, Slant, Flat],
        back: Flat,
        drop: 4.5,
        read_at: 0.8,
        progression: &[Strong(0), Strong(1), Weak(0), Weak(1), Back],
    },
    PassConcept {
        name: "Curl-Flat",
        strong: [Curl, Flat, Seam],
        weak: [Curl, Flat, Seam],
        back: Check,
        drop: 6.5,
        read_at: 1.2,
        progression: &[Strong(0), Strong(1), Weak(0), Weak(1), Back],
    },
    PassConcept {
        name: "Mesh",
        strong: [Corner, Drag, Seam],
        weak: [Go, Shallow, Seam],
        back: Swing,
        drop: 6.0,
        read_at: 1.1,
        progression: &[Strong(1), Weak(1), Back, Strong(0), Weak(0)],
    },
    PassConcept {
        name: "Dagger",
        strong: [Dig, Seam, Flat],
        weak: [Post, Curl, Hitch],
        back: Check,
        drop: 7.5,
        read_at: 1.4,
        progression: &[Strong(1), Strong(0), Weak(0), Back],
    },
    PassConcept {
        name: "Flood",
        strong: [Go, Out, Flat],
        weak: [Post, Drag, Hitch],
        back: Check,
        drop: 7.0,
        read_at: 1.3,
        progression: &[Strong(1), Strong(2), Strong(0), Weak(1), Back],
    },
    PassConcept {
        name: "Quick Outs",
        strong: [QuickOut, Hitch, Flat],
        weak: [QuickOut, Hitch, Flat],
        back: Flat,
        drop: 4.5,
        read_at: 0.8,
        progression: &[Strong(0), Weak(0), Strong(1), Weak(1), Back],
    },
    PassConcept {
        name: "Stick",
        strong: [Fade, Hitch, Flat],
        weak: [Slant, Hitch, Flat],
        back: Check,
        drop: 5.0,
        read_at: 0.9,
        progression: &[Strong(1), Strong(2), Weak(0), Weak(1), Back],
    },
    PassConcept {
        name: "Levels",
        strong: [Dig, In, Seam],
        weak: [Go, Curl, Hitch],
        back: Check,
        drop: 7.0,
        read_at: 1.2,
        progression: &[Strong(1), Strong(0), Weak(1), Back],
    },
    PassConcept {
        name: "Y-Cross",
        strong: [Go, Cross, Flat],
        weak: [Post, Drag, Hitch],
        back: Check,
        drop: 7.5,
        read_at: 1.5,
        progression: &[Strong(1), Strong(2), Weak(1), Back],
    },
    PassConcept {
        name: "Drive",
        strong: [Dig, Shallow, Flat],
        weak: [Go, Curl, Hitch],
        back: Check,
        drop: 6.5,
        read_at: 1.1,
        progression: &[Strong(1), Strong(0), Back, Weak(1)],
    },
];

#[derive(Clone, Debug)]
pub struct RunConcept {
    pub name: &'static str,
    /// Lateral yards from the ball toward the play side where the back aims.
    pub aim: f32,
}

pub const RUN_CONCEPTS: &[RunConcept] = &[
    RunConcept {
        name: "Inside Zone",
        aim: 2.0,
    },
    RunConcept {
        name: "Outside Zone",
        aim: 7.0,
    },
    RunConcept {
        name: "Power",
        aim: 3.6,
    },
    RunConcept {
        name: "Dive",
        aim: 0.8,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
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
}

impl Coverage {
    pub const ALL: [Coverage; 7] = [
        Coverage::Cover0,
        Coverage::Cover1,
        Coverage::Cover2,
        Coverage::Cover2Man,
        Coverage::Cover3,
        Coverage::Cover4,
        Coverage::Cover6,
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
        }
    }

    pub fn is_man(self) -> bool {
        matches!(
            self,
            Coverage::Cover0 | Coverage::Cover1 | Coverage::Cover2Man
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OffensePlay {
    Pass { concept: usize },
    Run { concept: usize, right: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
            OffensePlay::Run {
                concept: rng.below(RUN_CONCEPTS.len() as u32) as usize,
                right: rng.chance(0.5),
            }
        };
        Self { formation, play }
    }

    pub fn formation(&self) -> &'static Formation {
        &FORMATIONS[self.formation]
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
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DefenseCall {
    pub package: DefPackage,
    pub coverage: Coverage,
}

impl DefenseCall {
    /// Uniform mode: the package follows the offense's personnel (the defense
    /// substitutes), and the coverage is random.
    pub fn uniform(personnel: OffPersonnel, rng: &mut Pcg32) -> Self {
        let roll = rng.next_f32();
        let package = match personnel {
            OffPersonnel::P10 if roll < 0.7 => DefPackage::Dime,
            OffPersonnel::P10 => DefPackage::Nickel,
            OffPersonnel::P11 if roll < 0.15 => DefPackage::Base,
            OffPersonnel::P11 if roll < 0.9 => DefPackage::Nickel,
            OffPersonnel::P11 => DefPackage::Dime,
            OffPersonnel::P12 if roll < 0.55 => DefPackage::Base,
            OffPersonnel::P12 => DefPackage::Nickel,
            OffPersonnel::P21 | OffPersonnel::P22 if roll < 0.85 => DefPackage::Base,
            OffPersonnel::P21 | OffPersonnel::P22 => DefPackage::Nickel,
        };
        // Cover 0 is a pressure call, so it comes up less often.
        const WEIGHTS: [f32; 7] = [0.5, 1.5, 1.0, 0.6, 1.5, 1.0, 0.7];
        let mut pick = rng.next_f32() * WEIGHTS.iter().sum::<f32>();
        let mut coverage = Coverage::Cover4;
        for (c, w) in Coverage::ALL.into_iter().zip(WEIGHTS) {
            if pick < w {
                coverage = c;
                break;
            }
            pick -= w;
        }
        Self { package, coverage }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_stay_on_the_field() {
        let los = 105.0;
        for kind in [Go, Fade, Seam, Slant, Out, Corner, Wheel, Drag, Flat, Swing] {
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
        assert!(speed(&slant) > 8.0, "slant stem barely bends");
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
        };
        let r = Route::build(QuickOut, Vec2::new(29.0, 20.0), -1.0, 30.0);
        let line = r.timeline(0, r.start, 0.0, &runner, 0.5, 0.0, 0.1, 30);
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
        // 11 yards up the stem, then 2 yards toward the sideline.
        let p = r.predict(0, r.start, 10.0, 1.3);
        assert!(
            (p.x - 40.0).abs() < 1e-3 && (p.y - 8.0).abs() < 1e-3,
            "{p:?}"
        );
    }
}
