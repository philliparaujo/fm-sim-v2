//! On-field players for one play, stored as parallel arrays (one entry per
//! player) so hot loops walk contiguous memory and nothing allocates per tick.
//!
//! Index convention: the offense is always `0..11` and the defense `11..22`
//! ([`OFFENSE`], [`DEFENSE`]).
//!
//! Movement model (knobs live in [`Physical`]):
//! - A player may have a [`Goal`]: a point plus the speed he wants to have
//!   when he gets there. He never runs faster than the speed from which he can
//!   still brake to that exit speed (v² = v_exit² + 2·cut·d), so arrivals and
//!   route breaks don't overshoot.
//! - The change in velocity each tick is split along his heading and across
//!   it. Speeding up along it is limited by `accel`; braking and turning
//!   (across it) by the larger `cut`, because players plant and redirect
//!   harder than they accelerate. AGILITY sets `cut` (`league::ratings`).
//! - Blocks and stumbles scale top speed and acceleration through
//!   `speed_scale` and `accel_scale`, which the play sets every tick.
//! - A player can jump ([`Players::jump`]): he leaves the ground at his
//!   `leap` speed and comes down under gravity. In the air he can't steer, so
//!   he keeps the velocity he took off with.

use core::ops::Range;

use serde::{Deserialize, Serialize};

use crate::math::Vec2;
use crate::rng::Pcg32;
use crate::skills::{Profile, Skills};
use crate::units::GRAVITY;

pub const OFFENSE: Range<usize> = 0..11;
pub const DEFENSE: Range<usize> = 11..22;
pub const ON_FIELD: usize = 22;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Side {
    Offense,
    Defense,
}

impl Side {
    pub fn of(index: usize) -> Side {
        if index < OFFENSE.end {
            Side::Offense
        } else {
            Side::Defense
        }
    }

    pub fn players(self) -> Range<usize> {
        match self {
            Side::Offense => OFFENSE,
            Side::Defense => DEFENSE,
        }
    }

    pub fn opponents(self) -> Range<usize> {
        match self {
            Side::Offense => DEFENSE,
            Side::Defense => OFFENSE,
        }
    }

    /// Direction this side's ball carrier runs: the offense attacks +x.
    pub fn attack_dir(self) -> f32 {
        match self {
            Side::Offense => 1.0,
            Side::Defense => -1.0,
        }
    }
}

/// What a player is on the roster (his role on a given play is a
/// [`crate::personnel::Role`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Position {
    Qb,
    Rb,
    Wr,
    Te,
    Ol,
    Dl,
    Lb,
    Cb,
    S,
    /// Placekicker: kickoffs, field goals, extra points.
    K,
    /// Punter; he also holds for kicks.
    P,
}

impl Position {
    pub const ALL: [Position; 11] = [
        Position::Qb,
        Position::Rb,
        Position::Wr,
        Position::Te,
        Position::Ol,
        Position::Dl,
        Position::Lb,
        Position::Cb,
        Position::S,
        Position::K,
        Position::P,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Position::Qb => "QB",
            Position::Rb => "RB",
            Position::Wr => "WR",
            Position::Te => "TE",
            Position::Ol => "OL",
            Position::Dl => "DL",
            Position::Lb => "LB",
            Position::Cb => "CB",
            Position::S => "S",
            Position::K => "K",
            Position::P => "P",
        }
    }
}

/// A player's physical profile. The league layer sets these from ratings
/// (`league::ratings`); [`Physical::placeholder`] draws them around
/// position averages for exhibition squads.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Physical {
    /// Top speed, yards/s (about 10 for a 4.4 forty).
    pub speed: f32,
    /// Acceleration while speeding up, yards/s².
    pub accel: f32,
    /// Braking and turning acceleration, yards/s².
    pub cut: f32,
    /// Body weight, pounds.
    pub mass: f32,
    /// Pushing power for his size (STRENGTH), a multiplier on mass ×
    /// acceleration in blocks, collisions and press coverage: 1 is average.
    pub strength: f32,
}

impl Default for Physical {
    fn default() -> Self {
        Self {
            speed: 9.0,
            accel: 7.6,
            cut: 11.4,
            mass: 230.0,
            strength: 1.0,
        }
    }
}

impl Physical {
    pub fn placeholder(position: Position, rng: &mut Pcg32) -> Self {
        let (speed, accel, mass) = match position {
            Position::Qb => (8.6, 7.4, 222.0),
            Position::Rb => (9.6, 8.6, 214.0),
            Position::Wr => (10.0, 8.6, 200.0),
            Position::Te => (9.0, 7.6, 250.0),
            Position::Ol => (7.6, 6.2, 312.0),
            Position::Dl => (8.2, 6.8, 292.0),
            Position::Lb => (9.1, 7.8, 240.0),
            Position::Cb => (9.9, 8.6, 196.0),
            Position::S => (9.6, 8.2, 206.0),
            Position::K => (8.2, 7.0, 196.0),
            Position::P => (8.2, 7.0, 212.0),
        };
        let accel = accel + rng.normal() * 0.35;
        Self {
            speed: speed + rng.normal() * 0.25,
            accel,
            cut: accel * 1.5,
            mass: mass + rng.normal() * 10.0,
            strength: 1.0,
        }
    }

    /// Pushing power in blocks and collisions: mass × acceleration, scaled
    /// by STRENGTH.
    pub fn force(&self) -> f32 {
        self.mass * self.accel * self.strength
    }

    /// Pushing power hand to hand in a block: mass and strength count in
    /// full, acceleration by its square root (it's mostly leverage once two
    /// linemen are locked up).
    pub fn push(&self) -> f32 {
        self.mass * self.strength * self.accel.max(0.0).sqrt()
    }
}

/// Where a player is trying to go, and how fast he wants to be moving when he
/// gets there (0 to stop on the spot, `INFINITY` to run through it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Goal {
    pub point: Vec2,
    pub exit_speed: f32,
}

impl Goal {
    pub const fn arrive(point: Vec2) -> Self {
        Self {
            point,
            exit_speed: 0.0,
        }
    }

    pub const fn through(point: Vec2) -> Self {
        Self {
            point,
            exit_speed: f32::INFINITY,
        }
    }

    pub const fn with_speed(point: Vec2, exit_speed: f32) -> Self {
        Self { point, exit_speed }
    }

    /// Run at velocity `v` from `from`: a point a step ahead along it, with
    /// the exit speed set so the braking cap comes out at `v`'s speed (`cut`
    /// is the runner's braking).
    pub fn velocity(from: Vec2, v: Vec2, cut: f32) -> Self {
        const STEP: f32 = 0.2;
        let speed = v.length();
        if speed < 0.05 {
            return Self::arrive(from);
        }
        let d = speed * STEP;
        let exit = (speed * speed - 2.0 * cut * d).max(0.0).sqrt();
        Self::with_speed(from + v * STEP, exit)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Players {
    pub position: Vec<Position>,
    pub phys: Vec<Physical>,
    pub skills: Vec<Skills>,
    pub pos: Vec<Vec2>,
    pub vel: Vec<Vec2>,
    /// Height of the feet above the turf (0 unless jumping), and its rate.
    pub z: Vec<f32>,
    pub vz: Vec<f32>,
    /// What each player is trying to do this tick; `None` means pull up and stop.
    pub goal: Vec<Option<Goal>>,
    pub speed_scale: Vec<f32>,
    pub accel_scale: Vec<f32>,
    /// Carried along at his current velocity this tick, whatever his goal
    /// (a juke's cut, a shove, a fall).
    pub locked: Vec<bool>,
}

impl Players {
    pub fn len(&self) -> usize {
        self.pos.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pos.is_empty()
    }

    pub fn push(&mut self, position: Position, profile: Profile, pos: Vec2) {
        self.position.push(position);
        self.phys.push(profile.phys);
        self.skills.push(profile.skills);
        self.pos.push(pos);
        self.vel.push(Vec2::ZERO);
        self.z.push(0.0);
        self.vz.push(0.0);
        self.goal.push(None);
        self.speed_scale.push(1.0);
        self.accel_scale.push(1.0);
        self.locked.push(false);
    }

    pub fn airborne(&self, i: usize) -> bool {
        self.z[i] > 0.0 || self.vz[i] > 0.0
    }

    /// Leaves the ground at full leap (no effect if already in the air).
    pub fn jump(&mut self, i: usize) {
        if !self.airborne(i) {
            self.vz[i] = self.skills[i].leap;
        }
    }

    /// Moves every player one tick toward their goal (or to a stop).
    pub fn step(&mut self, dt: f32) {
        for i in 0..self.len() {
            if self.airborne(i) {
                self.pos[i] += self.vel[i] * dt;
                self.z[i] += self.vz[i] * dt - 0.5 * GRAVITY * dt * dt;
                self.vz[i] -= GRAVITY * dt;
                if self.z[i] <= 0.0 {
                    self.z[i] = 0.0;
                    self.vz[i] = 0.0;
                }
                continue;
            }
            if self.locked[i] {
                self.pos[i] += self.vel[i] * dt;
                continue;
            }
            self.vel[i] = next_velocity(
                &self.phys[i],
                self.pos[i],
                self.vel[i],
                self.goal[i],
                self.speed_scale[i],
                self.accel_scale[i],
                dt,
            );
            self.pos[i] += self.vel[i] * dt;
        }
    }
}

/// A grounded player's velocity after `dt` seconds of moving toward `goal`
/// (the movement model in the module header). Shared with anything that
/// predicts where a player will run, so predictions match the real thing.
pub fn next_velocity(
    ph: &Physical,
    pos: Vec2,
    vel: Vec2,
    goal: Option<Goal>,
    speed_scale: f32,
    accel_scale: f32,
    dt: f32,
) -> Vec2 {
    let top = ph.speed * speed_scale;
    let desired = match goal {
        Some(goal) => {
            let to_goal = goal.point - pos;
            let brake_cap =
                (goal.exit_speed * goal.exit_speed + 2.0 * ph.cut * to_goal.length()).sqrt();
            to_goal.normalized_or_zero() * top.min(brake_cap)
        }
        None => Vec2::ZERO,
    };
    let mut dv = desired - vel;
    let heading = vel.normalized_or_zero();
    if heading == Vec2::ZERO {
        dv = dv.clamp_length(ph.accel * accel_scale * dt);
    } else {
        // Elliptical limit: `accel` (or `cut` when braking) along the
        // heading, `cut` across it.
        let along = dv.dot(heading);
        let across = (dv - heading * along).length();
        let a_along = if along > 0.0 { ph.accel } else { ph.cut } * accel_scale;
        let a_across = ph.cut * accel_scale;
        let need = ((along / a_along).powi(2) + (across / a_across).powi(2)).sqrt();
        if need > dt {
            dv = dv * (dt / need);
        }
    }
    (vel + dv).clamp_length(ph.speed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::DT;

    fn runner() -> Players {
        let mut p = Players::default();
        let phys = Physical {
            speed: 10.0,
            accel: 8.0,
            cut: 12.0,
            mass: 200.0,
            strength: 1.0,
        };
        let skills = Skills::placeholder(Position::Wr, &mut Pcg32::new(1, 1));
        p.push(
            Position::Wr,
            Profile {
                phys,
                skills,
                ..Profile::default()
            },
            Vec2::ZERO,
        );
        p
    }

    #[test]
    fn jumper_keeps_his_momentum_and_lands() {
        let mut p = runner();
        p.vel[0] = Vec2::new(6.0, 0.0);
        p.goal[0] = Some(Goal::arrive(Vec2::new(0.0, 10.0)));
        p.jump(0);
        let apex = p.skills[0].jump_apex();
        let mut top: f32 = 0.0;
        let mut ticks = 0;
        while ticks == 0 || p.airborne(0) {
            p.step(DT);
            top = top.max(p.z[0]);
            ticks += 1;
            if p.airborne(0) {
                assert_eq!(p.vel[0], Vec2::new(6.0, 0.0), "can't steer in the air");
            }
        }
        assert!((top - apex).abs() < 0.05, "peaked at {top}, apex {apex}");
        assert!((20..30).contains(&ticks), "hang time {ticks} ticks");
    }

    #[test]
    fn player_arrives_without_exceeding_limits() {
        let mut p = runner();
        p.goal[0] = Some(Goal::arrive(Vec2::new(20.0, 0.0)));
        let mut prev = Vec2::ZERO;
        for _ in 0..30 * 5 {
            p.step(DT);
            assert!(p.vel[0].length() <= 10.0 + 1e-4);
            assert!((p.vel[0] - prev).length() <= 12.0 * DT + 1e-4);
            prev = p.vel[0];
        }
        assert!((p.pos[0] - Vec2::new(20.0, 0.0)).length() < 0.5);
        assert!(p.vel[0].length() < 0.5);
    }

    #[test]
    fn run_through_goal_keeps_speed() {
        let mut p = runner();
        p.goal[0] = Some(Goal::through(Vec2::new(8.0, 0.0)));
        for _ in 0..30 {
            p.step(DT);
        }
        assert!(p.vel[0].length() > 7.0, "slowed to {}", p.vel[0].length());
    }

    #[test]
    fn side_ranges_split_eleven_and_eleven() {
        assert_eq!(OFFENSE.len(), 11);
        assert_eq!(DEFENSE.len(), 11);
        assert_eq!(Side::of(10), Side::Offense);
        assert_eq!(Side::of(11), Side::Defense);
    }
}
