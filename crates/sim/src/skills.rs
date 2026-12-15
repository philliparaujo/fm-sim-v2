//! Football technique: the skill side of a player, next to his [`Physical`]
//! body. Each field is a behavior setting in real units (yards, seconds,
//! radians, probabilities) that the sim reads directly. The league's ratings
//! map onto these by straight-line interpolation (`league::ratings`);
//! [`Skills::placeholder`] draws them around position averages for
//! exhibition squads.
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
//!
//! Open field (`duel`), each 0–1, 0.5 an average starter at a position
//! that uses it:
//! - `juke`, `spin`, `stiff_arm`, `truck`, `hurdle`: how well a ball carrier
//!   does each move (JUKE MOVE, SPIN MOVE, STIFF ARM, TRUCKING, HURDLE). A
//!   move he's good at is also one he reaches for more often.
//! - `flair`: how often he tries a move at all instead of just running
//!   through contact (ELUSIVENESS style).
//! - `tackle`: wrapping up and finishing (TACKLE).
//! - `hit`: delivering a big hit (HIT POWER): knocks runners back and the
//!   ball loose, but whiffs more.
//! - `ball_security`: holding on through contact (CARRYING).
//!
//! Kicking (`kicking`), for kickers and punters:
//! - `kick_power`: fastest launch speed of a kick, yards/s (KICKPOWER). With
//!   no air drag, 27 yd/s carries a field goal over the bar from about 64.
//! - `kick_accuracy`: spread of a kick's direction, radians (KICKACCURACY).

use serde::Serialize;

use crate::players::{Physical, Position};
use crate::rng::Pcg32;
use crate::units::GRAVITY;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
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
    pub juke: f32,
    pub spin: f32,
    pub stiff_arm: f32,
    pub truck: f32,
    pub hurdle: f32,
    pub flair: f32,
    pub tackle: f32,
    pub hit: f32,
    pub ball_security: f32,
    pub kick_power: f32,
    pub kick_accuracy: f32,
}

impl Skills {
    pub fn placeholder(position: Position, rng: &mut Pcg32) -> Self {
        use Position::*;
        // (hands, reach, height, leap, reaction, mirror, route)
        let (hands, reach, height, leap, reaction, mirror, route) = match position {
            Qb => (0.75, 0.85, 2.62, 3.2, 0.35, 0.45, 0.3),
            K | P => (0.7, 0.85, 2.6, 3.2, 0.35, 0.5, 0.0),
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
                K | P => (0.1, 0.1, 0.1, 0.1, 0.1, 0.4, 0.5, 0.0),
                Rb => (0.2, 0.2, 0.4, 0.35, 0.3, 0.55, 0.5, 0.0),
                Wr => (0.1, 0.2, 0.15, 0.3, 0.3, 0.45, 0.5, 0.0),
                Te => (0.25, 0.2, 0.45, 0.5, 0.35, 0.4, 0.5, 0.0),
                Ol => (0.2, 0.1, 0.5, 0.5, 0.3, 0.3, 0.5, 0.0),
                Dl => (0.5, 0.5, 0.2, 0.2, 0.5, 0.3, 0.3, 0.0),
                Lb => (0.4, 0.4, 0.3, 0.3, 0.45, 0.4, 0.45, 0.0),
                Cb => (0.2, 0.35, 0.15, 0.2, 0.3, 0.45, 0.6, 0.0),
                S => (0.3, 0.35, 0.2, 0.25, 0.35, 0.45, 0.55, 0.0),
            };
        // (juke, spin, stiff_arm, truck, hurdle, flair)
        let (juke, spin, stiff_arm, truck, hurdle, flair) = match position {
            Qb | K | P => (0.3, 0.25, 0.2, 0.15, 0.1, 0.25),
            Rb => (0.5, 0.45, 0.45, 0.45, 0.3, 0.55),
            Wr => (0.5, 0.4, 0.3, 0.2, 0.25, 0.45),
            Te => (0.25, 0.2, 0.45, 0.5, 0.15, 0.3),
            Ol | Dl => (0.1, 0.1, 0.2, 0.3, 0.0, 0.1),
            Lb => (0.25, 0.2, 0.3, 0.35, 0.1, 0.25),
            Cb | S => (0.45, 0.35, 0.25, 0.2, 0.2, 0.4),
        };
        // (tackle, hit, ball_security)
        let (tackle, hit, ball_security) = match position {
            Qb | K | P => (0.2, 0.1, 0.5),
            Rb => (0.3, 0.3, 0.6),
            Wr => (0.25, 0.2, 0.5),
            Te => (0.35, 0.35, 0.55),
            Ol => (0.3, 0.3, 0.3),
            Dl => (0.55, 0.5, 0.3),
            Lb => (0.6, 0.55, 0.4),
            Cb => (0.45, 0.4, 0.45),
            S => (0.55, 0.55, 0.45),
        };
        // (kick power yd/s, kick accuracy rad)
        let (kick_power, kick_accuracy) = match position {
            K => (27.0, 0.040),
            P => (29.5, 0.060),
            _ => (18.0, 0.12),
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
            juke: q(juke, n(0.12)),
            spin: q(spin, n(0.12)),
            stiff_arm: q(stiff_arm, n(0.12)),
            truck: q(truck, n(0.12)),
            hurdle: q(hurdle, n(0.12)),
            flair: q(flair, n(0.12)),
            tackle: q(tackle, n(0.1)),
            hit: q(hit, n(0.1)),
            ball_security: q(ball_security, n(0.1)),
            kick_power: kick_power + n(0.8),
            kick_accuracy: (kick_accuracy + n(0.006)).max(0.015),
        }
    }

    /// Highest point of his jump above the ground, yards.
    pub fn jump_apex(&self) -> f32 {
        self.leap * self.leap / (2.0 * GRAVITY)
    }
}

/// Everything the game needs to know about one player.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Profile {
    /// Who he is, for stats, fatigue and injuries: unique within a squad
    /// (the league's player id; 0 means untracked).
    pub id: u32,
    pub phys: Physical,
    pub skills: Skills,
    /// Fatigue per snap, a multiplier (STAMINA): 1 is average, lower tires
    /// slower (`game` fatigue).
    pub drain: f32,
    /// Injury risk, a multiplier (DURABILITY): 1 is average.
    pub fragility: f32,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            id: 0,
            phys: Physical::default(),
            skills: Skills::default(),
            drain: 1.0,
            fragility: 1.0,
        }
    }
}

impl Profile {
    pub fn placeholder(position: Position, rng: &mut Pcg32) -> Self {
        let phys = Physical::placeholder(position, rng);
        let skills = Skills::placeholder(position, rng);
        Self {
            id: 0,
            phys,
            skills,
            drain: 1.0,
            fragility: 1.0,
        }
    }
}
