//! What the viewer draws of each player's body: which way he faces and what
//! pose he's in. Nothing here moves anyone; it reads the play.
//!
//! - Facing: a passer in the pocket squares up to the receiver he's
//!   reading; a blocker, a tackler in a duel and a man in a pile face their
//!   man; a defender backpedaling (moving toward his own goal slower than
//!   `BACKPEDAL` before the ball is out) faces the ball, and an offensive
//!   player sliding back (a pass set) faces upfield; anyone else faces where
//!   he's moving, or the ball when he's standing (`STILL`).
//! - Poses recorded as they happen ([`Play::show`]): a juke, spin,
//!   stiff-arm, truck or hurdle that beat a tackler, the tackler lunging past
//!   him, a big hit, and a fall (a tackle, a truck, a stiff-arm, a missed
//!   dive). A fall's time is seconds since he started going down.
//! - Poses read off the play each tick: a carrier setting up the move he's
//!   chosen as the tackler closes (within `SET_RANGE`: a plant for a juke or
//!   spin, an arm cocked for a stiff-arm, a dropped shoulder for a truck), a
//!   tackler breaking down, diving or lining up a big hit, a pile (tacklers
//!   wrapping, the carrier driving), a block, and the passer's throwing
//!   motion. Their time is how close it is (0 to 1).
//!
//! - Size: [`stature`] is his height from his standing reach.
//!
//! Tuning knobs are the constants below.

use crate::duel::{Move, Tech};
use crate::math::{Vec2, atan2};
use crate::play::{Phase, Play};
use crate::players::Side;
use crate::qb::THROW_MOTION;
use crate::units::{DT, seconds_to_ticks};

/// A carrier shows the move he's chosen once the tackler is this close
/// (yards), and a tackler his technique.
const SET_RANGE: f32 = 2.8;
/// Contact range, where a set-up pose is complete.
const CONTACT: f32 = 1.4;
/// A defender moving toward his own goal slower than this (yards/s) is
/// backpedaling: he still faces the ball.
const BACKPEDAL: f32 = 5.0;
/// Below this speed (yards/s) a player faces the ball.
const STILL: f32 = 0.8;
/// Standing reach over height: a 6'3" player reaches about 8'3".
const REACH_OVER_HEIGHT: f32 = 1.32;

/// A player's height (yards) from his standing reach (`Skills::height`).
pub fn stature(reach: f32) -> f32 {
    reach / REACH_OVER_HEIGHT
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Stand,
    Juke,
    Spin,
    StiffArm,
    Truck,
    Hurdle,
    Lunge,
    BigHit,
    Fall,
    SetJuke,
    SetStiffArm,
    SetTruck,
    BreakDown,
    Dive,
    Wrap,
    Held,
    Block,
    Throw,
}

/// Every pose, in code order (a pose's snapshot code is its index here).
pub const POSES: [Pose; 18] = [
    Pose::Stand,
    Pose::Juke,
    Pose::Spin,
    Pose::StiffArm,
    Pose::Truck,
    Pose::Hurdle,
    Pose::Lunge,
    Pose::BigHit,
    Pose::Fall,
    Pose::SetJuke,
    Pose::SetStiffArm,
    Pose::SetTruck,
    Pose::BreakDown,
    Pose::Dive,
    Pose::Wrap,
    Pose::Held,
    Pose::Block,
    Pose::Throw,
];

impl Pose {
    pub fn label(self) -> &'static str {
        match self {
            Pose::Stand => "stand",
            Pose::Juke => "juke",
            Pose::Spin => "spin",
            Pose::StiffArm => "stiffArm",
            Pose::Truck => "truck",
            Pose::Hurdle => "hurdle",
            Pose::Lunge => "lunge",
            Pose::BigHit => "bigHit",
            Pose::Fall => "fall",
            Pose::SetJuke => "setJuke",
            Pose::SetStiffArm => "setStiffArm",
            Pose::SetTruck => "setTruck",
            Pose::BreakDown => "breakDown",
            Pose::Dive => "dive",
            Pose::Wrap => "wrap",
            Pose::Held => "held",
            Pose::Block => "block",
            Pose::Throw => "throw",
        }
    }

    pub fn code(self) -> u8 {
        POSES.iter().position(|&p| p == self).unwrap_or(0) as u8
    }
}

/// One player's body this tick.
#[derive(Clone, Copy, Debug)]
pub struct Body {
    /// Radians, sim frame (0 = +x).
    pub facing: f32,
    pub pose: Pose,
    /// Recorded moves: share done (0 to 1); falls: seconds since he started
    /// down; set-ups: how close the contact is (0 to 1).
    pub t: f32,
    /// Radians, sim frame: the pose's direction (the cut, the fall, the man
    /// he's taking on).
    pub dir: f32,
}

pub fn body(p: &Play, i: usize) -> Body {
    let face = facing(p, i);
    let (pose, t, dir) = pose(p, i);
    let dir = if dir == Vec2::ZERO { face } else { dir };
    Body {
        facing: angle(face),
        pose,
        t,
        dir: angle(dir),
    }
}

fn angle(v: Vec2) -> f32 {
    atan2(v.y, v.x)
}

fn forward(i: usize) -> Vec2 {
    if Side::of(i) == Side::Offense {
        Vec2::new(1.0, 0.0)
    } else {
        Vec2::new(-1.0, 0.0)
    }
}

fn facing(p: &Play, i: usize) -> Vec2 {
    let pl = &p.players;
    let me = pl.pos[i];
    let toward = |o: Vec2| {
        let d = o - me;
        if d.length() > 0.05 { d } else { forward(i) }
    };
    if i == p.qb && p.is_pass() && p.phase == Phase::Backfield && !p.scramble {
        return match p.eyes {
            Some(r) => toward(pl.pos[r]),
            None => forward(i),
        };
    }
    if let Some(o) = p.engaged[i] {
        return toward(pl.pos[o]);
    }
    if let Some(w) = p.wrap
        && w.has(i)
    {
        return toward(pl.pos[w.carrier]);
    }
    if let Some(d) = p.duel[i] {
        return toward(pl.pos[d.carrier]);
    }
    let v = pl.vel[i];
    let speed = v.length();
    let ball = p.ball.pos.xy();
    if speed < STILL {
        return toward(ball);
    }
    let backing = v.dot(forward(i)) < 0.0 && speed < BACKPEDAL;
    if backing && p.holder != Some(i) && matches!(p.phase, Phase::Backfield) {
        return if Side::of(i) == Side::Defense {
            toward(ball)
        } else {
            forward(i)
        };
    }
    v
}

fn pose(p: &Play, i: usize) -> (Pose, f32, Vec2) {
    let pl = &p.players;
    let me = pl.pos[i];
    if p.tick < p.floored[i] {
        return match p.pose[i] {
            Some((Pose::Fall, start, _, dir)) => (Pose::Fall, (p.tick - start) as f32 * DT, dir),
            _ => (Pose::Fall, 1.0, pl.vel[i]),
        };
    }
    if let Some((pose, start, end, dir)) = p.pose[i]
        && pose != Pose::Fall
        && p.tick < end
    {
        let t = (p.tick - start) as f32 / (end - start).max(1) as f32;
        return (pose, t, dir);
    }
    if let Some(w) = p.wrap {
        if w.carrier == i {
            return (Pose::Held, 1.0, pl.vel[i]);
        }
        if w.has(i) {
            return (Pose::Wrap, 1.0, pl.pos[w.carrier] - me);
        }
    }
    let close = |d: f32| (1.0 - (d - CONTACT) / (SET_RANGE - CONTACT)).clamp(0.0, 1.0);
    if p.holder == Some(i) {
        // The nearest tackler he's set up a move for.
        let set = Side::of(i)
            .opponents()
            .filter_map(|d| {
                let duel = p.duel[d].filter(|x| x.carrier == i)?;
                let dist = pl.pos[d].distance(me);
                let pose = match duel.mv {
                    Move::Juke | Move::Spin => Pose::SetJuke,
                    Move::StiffArm => Pose::SetStiffArm,
                    Move::Truck => Pose::SetTruck,
                    _ => return None,
                };
                (dist < SET_RANGE).then_some((dist, pose, pl.pos[d] - me))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((dist, pose, dir)) = set {
            return (pose, close(dist), dir);
        }
    }
    if let Some(duel) = p.duel[i] {
        let to = pl.pos[duel.carrier] - me;
        let dist = to.length();
        if dist < SET_RANGE {
            let pose = match duel.tech {
                Tech::BreakDown => Some(Pose::BreakDown),
                Tech::Dive => Some(Pose::Dive),
                Tech::BigHit => Some(Pose::BigHit),
                _ => None,
            };
            if let Some(pose) = pose {
                // A big hit he's lining up shows at its start.
                let t = if pose == Pose::BigHit {
                    0.0
                } else {
                    close(dist)
                };
                return (pose, t, to);
            }
        }
    }
    if let Some(o) = p.engaged[i] {
        return (Pose::Block, 1.0, pl.pos[o] - me);
    }
    if i == p.qb
        && let Some((release, _)) = p.windup
    {
        let motion = seconds_to_ticks(THROW_MOTION).max(1) as f32;
        let left = release.saturating_sub(p.tick) as f32;
        return (
            Pose::Throw,
            (1.0 - left / motion).clamp(0.0, 1.0),
            Vec2::ZERO,
        );
    }
    (Pose::Stand, 0.0, Vec2::ZERO)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pose_codes_follow_the_list() {
        for (k, pose) in POSES.iter().enumerate() {
            assert_eq!(pose.code() as usize, k);
        }
    }
}
