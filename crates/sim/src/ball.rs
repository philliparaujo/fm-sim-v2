//! The ball as a 3D body: held, in flight under gravity, or loose on the
//! ground (bouncing, then rolling).
//!
//! Model and tuning knobs:
//! - Flight is exact constant-gravity kinematics, with no air drag (yet), so a
//!   throw solved by [`launch_velocity`] lands exactly where it was aimed.
//! - A football bounces unpredictably. Each ground contact draws a random
//!   restitution (`BOUNCE_RESTITUTION`), random horizontal speed loss
//!   (`BOUNCE_SPEED_KEEP`), and a random deflection of its heading
//!   (`BOUNCE_DEFLECT_SIGMA`), with an occasional wild hop (`WILD_HOP_*`).
//! - Once bounces are too weak (`MIN_BOUNCE_VZ`), the ball rolls and slows at
//!   `ROLL_DECEL` until it comes to rest. A loose ball at rest is still live;
//!   recovering it is a player's job.

use crate::math::{Vec2, Vec3};
use crate::rng::Pcg32;
use crate::units::GRAVITY;

/// Height of the ball's center when lying on the turf (yards).
pub const REST_HEIGHT: f32 = 0.1;
const BOUNCE_RESTITUTION: (f32, f32) = (0.3, 0.6);
const BOUNCE_SPEED_KEEP: (f32, f32) = (0.5, 0.85);
const BOUNCE_DEFLECT_SIGMA: f32 = 0.3;
const WILD_HOP_CHANCE: f32 = 0.15;
const WILD_HOP_MAX: f32 = 1.4;
const MIN_BOUNCE_VZ: f32 = 1.2;
const ROLL_DECEL: f32 = 6.0;
const REST_SPEED: f32 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum BallState {
    /// Carried by a player; its position follows the carrier.
    Held = 0,
    /// Thrown or kicked; hasn't touched the ground yet.
    InFlight = 1,
    /// Has touched the ground: bouncing, rolling, or at rest.
    Loose = 2,
}

#[derive(Clone, Debug)]
pub struct Ball {
    pub pos: Vec3,
    pub vel: Vec3,
    pub state: BallState,
    /// How much of its speed the first bounce keeps, on top of the usual
    /// loss: under 1 for a kick with backspin. A launch clears it.
    pub check: f32,
}

impl Ball {
    pub fn held_at(pos: Vec3) -> Self {
        Self {
            pos,
            vel: Vec3::ZERO,
            state: BallState::Held,
            check: 1.0,
        }
    }

    /// Releases the ball with velocity `vel` (a throw or kick).
    pub fn launch(&mut self, vel: Vec3) {
        self.vel = vel;
        self.state = BallState::InFlight;
        self.check = 1.0;
    }

    pub fn is_at_rest(&self) -> bool {
        self.state == BallState::Loose && self.vel == Vec3::ZERO
    }

    /// Advances the ball by `dt` seconds. Held balls are positioned by their carrier.
    pub fn step(&mut self, dt: f32, rng: &mut Pcg32) {
        match self.state {
            BallState::Held => {}
            BallState::InFlight | BallState::Loose => {
                let rolling = self.state == BallState::Loose
                    && self.pos.z <= REST_HEIGHT
                    && self.vel.z == 0.0;
                if rolling {
                    self.roll(dt);
                } else {
                    self.fly(dt, rng);
                }
            }
        }
    }

    fn fly(&mut self, dt: f32, rng: &mut Pcg32) {
        // Exact for constant acceleration: p += v·dt + ½·a·dt², v += a·dt.
        self.pos += self.vel * dt;
        self.pos.z -= 0.5 * GRAVITY * dt * dt;
        self.vel.z -= GRAVITY * dt;
        if self.pos.z <= REST_HEIGHT && self.vel.z < 0.0 {
            self.bounce(rng);
        }
    }

    fn bounce(&mut self, rng: &mut Pcg32) {
        self.state = BallState::Loose;
        self.pos.z = REST_HEIGHT;

        let mut deflect = rng.normal() * BOUNCE_DEFLECT_SIGMA;
        if rng.chance(WILD_HOP_CHANCE) {
            deflect = rng.range(-WILD_HOP_MAX, WILD_HOP_MAX);
        }
        let horizontal = self.vel.xy().rotated(deflect)
            * rng.range(BOUNCE_SPEED_KEEP.0, BOUNCE_SPEED_KEEP.1)
            * core::mem::replace(&mut self.check, 1.0);
        let vz = -self.vel.z * rng.range(BOUNCE_RESTITUTION.0, BOUNCE_RESTITUTION.1);

        self.vel = horizontal.extend(if vz < MIN_BOUNCE_VZ { 0.0 } else { vz });
    }

    fn roll(&mut self, dt: f32) {
        let v = self.vel.xy();
        let speed = v.length();
        let new_speed = speed - ROLL_DECEL * dt;
        if new_speed <= REST_SPEED {
            self.vel = Vec3::ZERO;
            return;
        }
        let v = v * (new_speed / speed);
        self.pos += (v * dt).extend(0.0);
        self.vel = v.extend(0.0);
    }
}

/// Launch velocity that carries the ball from `from` to `to` in exactly `t` seconds.
pub fn launch_velocity(from: Vec3, to: Vec3, t: f32) -> Vec3 {
    let d = to - from;
    Vec3::new(d.x / t, d.y / t, (d.z + 0.5 * GRAVITY * t * t) / t)
}

/// How a pass is thrown: faster and flatter, or slower and higher (named by
/// `passing::classify` from the launch velocity).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trajectory {
    Bullet,
    Touch,
    Lob,
}

impl Trajectory {
    pub fn label(self) -> &'static str {
        match self {
            Trajectory::Bullet => "bullet",
            Trajectory::Touch => "touch",
            Trajectory::Lob => "lob",
        }
    }
}

/// Horizontal distance between two points (ignores height).
pub fn ground_distance(a: Vec3, b: Vec3) -> f32 {
    (a.xy() - b.xy()).length()
}

/// Where a flying ball will be at its next crossing of height `z`, if any.
pub fn landing_point(pos: Vec3, vel: Vec3, z: f32) -> Option<Vec2> {
    // Solve pos.z + vel.z·t − ½g·t² = z for the later root.
    let a = -0.5 * GRAVITY;
    let (b, c) = (vel.z, pos.z - z);
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 {
        return None;
    }
    let t = (-b - disc.sqrt()) / (2.0 * a);
    (t >= 0.0).then(|| pos.xy() + vel.xy() * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::{DT, TICK_HZ};

    #[test]
    fn solved_throw_arrives_on_target() {
        let from = Vec3::new(30.0, 26.0, 2.0);
        let to = Vec3::new(55.0, 12.0, 1.5);
        let ticks = 45; // 1.5 s
        let t = ticks as f32 / TICK_HZ as f32;
        let mut ball = Ball::held_at(from);
        ball.launch(launch_velocity(from, to, t));
        let mut rng = Pcg32::new(1, 1);
        for _ in 0..ticks {
            ball.step(DT, &mut rng);
        }
        assert!((ball.pos - to).length() < 1e-3, "ended at {:?}", ball.pos);
    }

    #[test]
    fn landing_point_matches_flight() {
        let from = Vec3::new(30.0, 26.0, 2.0);
        let to = Vec3::new(50.0, 30.0, 0.0);
        let v = launch_velocity(from, to, 1.2);
        let p = landing_point(from, v, 0.0).unwrap();
        assert!((p - to.xy()).length() < 1e-3);
    }

    #[test]
    fn loose_ball_bounces_then_comes_to_rest_above_ground() {
        for seed in 0..50 {
            let mut rng = Pcg32::new(seed, 9);
            let mut ball = Ball::held_at(Vec3::new(30.0, 26.0, 2.0));
            ball.launch(launch_velocity(ball.pos, Vec3::new(60.0, 26.0, 0.0), 1.6));
            let mut ticks = 0;
            while !ball.is_at_rest() {
                ball.step(DT, &mut rng);
                assert!(ball.pos.z >= REST_HEIGHT - 1e-4);
                ticks += 1;
                assert!(ticks < 30 * 20, "ball never settled (seed {seed})");
            }
        }
    }
}
