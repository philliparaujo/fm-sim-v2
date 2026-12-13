//! Football technique: the skill side of a player, next to his [`Physical`]
//! body. Each field is a behavior setting in real units (yards, seconds,
//! radians, probabilities) that the sim reads directly. Ratings (Phase 6) will
//! map onto these by straight-line interpolation; until then
//! [`Skills::placeholder`] draws them around position averages.
//!
//! Knob → what it drives:
//! - `arm`: fastest release speed in yards/s (THROWPOWER). The trajectory
//!   solver only uses throws within it, so it caps distance and zip.
//! - `accuracy`: spread of the release angle, radians (THROWACCURACY).
//! - `hands`: chance to secure a clean ball that reaches his hands (CATCHING).
//! - `reach`: horizontal hand reach from his center, yards.
//! - `height`: highest point his hands reach standing, yards.
//! - `leap`: jump takeoff speed, yards/s; his jump peaks at leap² / 2g.
//! - `reaction`: seconds to pick up a thrown ball (AWARENESS).
//! - `mirror`: seconds a man defender lags a receiver's moves (MAN coverage).
//! - `route`: how much tighter he turns at speed at a break (ROUTE
//!   RUNNING), 0–1: up to half again the break radius he can carry.
//!
//! Trench and run-game technique, each a 0–1 quality the engagement
//! contest (`trench`) weighs directly (0.5 is an average starter at the
//! skill's home position):
//! - `power`, `finesse`: pass-rush moves (POWER MOVES, FINESSE MOVES):
//!   bull rush, and speed/rip/swim/spin.
//! - `pass_block`, `run_block`: set, punch and mirror (PASS BLOCK); drive
//!   and sustain (RUN BLOCK).
//! - `shed`: getting off a block to make a play (BLOCK SHEDDING).
//! - `vision`: how well a ball carrier sees the running lanes (VISION):
//!   he misjudges each lane by up to (1 − vision) × `run_game::VISION_ERROR`.
//! - `diagnose`: seconds a defender takes to read run (PLAY RECOGNITION).
//! - `scramble`: a passer's urge to take off when the pocket breaks down,
//!   as odds per decision (0–1).

use serde::Serialize;

use crate::players::{Physical, Position};
use crate::rng::Pcg32;
use crate::units::GRAVITY;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Skills {
    pub arm: f32,
    pub accuracy: f32,
    pub hands: f32,
    pub reach: f32,
    pub height: f32,
    pub leap: f32,
    pub reaction: f32,
    pub mirror: f32,
    pub route: f32,
    pub power: f32,
    pub finesse: f32,
    pub pass_block: f32,
    pub run_block: f32,
    pub shed: f32,
    pub vision: f32,
    pub diagnose: f32,
    pub scramble: f32,
}

impl Skills {
    pub fn placeholder(position: Position, rng: &mut Pcg32) -> Self {
        use Position::*;
        // (hands, reach, height, leap, reaction, mirror, route)
        let (hands, reach, height, leap, reaction, mirror, route) = match position {
            Qb => (0.75, 0.85, 2.62, 3.2, 0.35, 0.45, 0.3),
            Rb => (0.955, 0.85, 2.52, 3.6, 0.3, 0.45, 0.45),
            Wr => (0.975, 0.95, 2.66, 3.9, 0.25, 0.4, 0.6),
            Te => (0.965, 0.95, 2.78, 3.4, 0.3, 0.45, 0.45),
            Ol => (0.3, 0.9, 2.76, 2.6, 0.5, 0.6, 0.0),
            Dl => (0.4, 1.0, 2.8, 3.2, 0.35, 0.5, 0.0),
            Lb => (0.55, 0.92, 2.7, 3.5, 0.3, 0.32, 0.0),
            Cb => (0.62, 0.92, 2.6, 3.9, 0.25, 0.22, 0.0),
            S => (0.62, 0.92, 2.65, 3.8, 0.22, 0.28, 0.0),
        };
        let (arm, accuracy) = match position {
            Qb => (26.5, 0.03),
            _ => (19.0, 0.08),
        };
        // (power, finesse, pass_block, run_block, shed, vision, diagnose, scramble)
        let (power, finesse, pass_block, run_block, shed, vision, diagnose, scramble) =
            match position {
                Qb => (0.1, 0.1, 0.1, 0.1, 0.2, 0.5, 0.5, 0.25),
                Rb => (0.2, 0.2, 0.4, 0.35, 0.3, 0.55, 0.5, 0.0),
                Wr => (0.1, 0.2, 0.15, 0.3, 0.3, 0.45, 0.5, 0.0),
                Te => (0.25, 0.2, 0.45, 0.5, 0.35, 0.4, 0.5, 0.0),
                Ol => (0.2, 0.1, 0.5, 0.5, 0.3, 0.3, 0.5, 0.0),
                Dl => (0.5, 0.5, 0.2, 0.2, 0.5, 0.3, 0.3, 0.0),
                Lb => (0.4, 0.4, 0.3, 0.3, 0.45, 0.4, 0.45, 0.0),
                Cb => (0.2, 0.35, 0.15, 0.2, 0.3, 0.45, 0.6, 0.0),
                S => (0.3, 0.35, 0.2, 0.25, 0.35, 0.45, 0.55, 0.0),
            };
        let mut n = |sd: f32| rng.normal() * sd;
        let q = |x: f32, noise: f32| (x + noise).clamp(0.0, 1.0);
        Self {
            arm: arm + n(1.2),
            accuracy: (accuracy + n(0.004)).max(0.012),
            hands: (hands + n(0.015)).clamp(0.1, 0.995),
            reach: reach + n(0.04),
            height: height + n(0.06),
            leap: leap + n(0.2),
            reaction: (reaction + n(0.04)).max(0.1),
            mirror: (mirror + n(0.04)).max(0.1),
            route: (route + n(0.08)).clamp(0.0, 1.0),
            power: q(power, n(0.1)),
            finesse: q(finesse, n(0.1)),
            pass_block: q(pass_block, n(0.1)),
            run_block: q(run_block, n(0.1)),
            shed: q(shed, n(0.1)),
            vision: q(vision, n(0.1)),
            diagnose: (diagnose + n(0.08)).max(0.15),
            scramble: q(scramble, n(0.1)),
        }
    }

    /// Highest point of his jump above the ground, yards.
    pub fn jump_apex(&self) -> f32 {
        self.leap * self.leap / (2.0 * GRAVITY)
    }
}

/// Everything the play needs to know about one player.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Profile {
    pub phys: Physical,
    pub skills: Skills,
}

impl Profile {
    pub fn placeholder(position: Position, rng: &mut Pcg32) -> Self {
        let phys = Physical::placeholder(position, rng);
        let skills = Skills::placeholder(position, rng);
        Self { phys, skills }
    }
}
