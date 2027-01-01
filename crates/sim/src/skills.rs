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
//! - `reaction`: seconds to pick up a thrown ball (BREAK ON BALL).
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
//!
//! Finer technique. Each of these replaces what was one tuning constant for
//! everybody, and its default *is* that constant (named after each), so a
//! player left at the default plays exactly as before. Units are the
//! constant's; "×" marks a plain multiplier (1 is average).
//!
//! The passer (`qb`, `play`, `passing`):
//! - `throw_motion`: seconds from deciding to throw to release
//!   (`qb::THROW_MOTION`).
//! - `feel`: seconds-to-hit at which he starts moving in the pocket
//!   (`qb::FEEL`); `blind`: how late he feels a blind-side rusher, seconds
//!   (`qb::BLIND`).
//! - `anticipate`: how early he gets to a route before it's designed to come
//!   open, seconds (`qb::ANTICIPATE`); `read_time`: seconds on one read
//!   (`qb::READ_TIME`).
//! - `open_bar`: how open a throw must be at first, yards (`qb::OPEN_EARLY`);
//!   `deep_need`: how much extra room a long throw needs
//!   (`qb::DEEP_NEED`). Together, how much risk he takes.
//! - `nerves` ×: how much pressure gets to him (1 is average): under fire
//!   a jumpier passer forces throws (`qb::NERVES_FORCE`) and sees less of
//!   the field (`qb::NERVES_VIEW`); `extend`: extra seconds he holds the ball once out
//!   of the pocket (`qb::EXTEND`); `late`: seconds by which he gets the ball
//!   out (`qb::LATE`).
//! - `on_the_move`: aim spread added per yard/s of his own speed
//!   (`play::ON_THE_MOVE`); `poise` ×: on the spread a defender in his face
//!   adds; `deep_spread` ×: on his spread for throws of 30 yards and more
//!   (scaling in from 10); `touch`: share of his spread that goes into the
//!   ball's speed, which is what puts it long or short
//!   (`passing::SPEED_SHARE`).
//! - `escape`: which way he leaves the pocket, −1 (steps up, through the
//!   middle) to 1 (breaks outside); 0 has no preference (`qb::ESCAPE_STYLE`,
//!   `agents::ESCAPE_LANE`).
//!
//! Receivers (`coverage`, `passing`, `play`):
//! - `release`: knocked off the odds a press defender wins his jam.
//! - `fingertips`, `diving`, `leaping`: catch odds multipliers for a ball
//!   at his fingertips, a diving catch and one in the air
//!   (`passing::FINGERTIPS`, `DIVING`, `LEAPING`).
//! - `traffic`: catch odds multiplier with a defender's hands in the window
//!   (`passing::RIVAL_OFFENSE`); `secure`: seconds he must hold on before
//!   the catch is his (`play::SECURE`).
//! - `fast_penalty`: catch odds lost per yard/s of a ball over 25 yd/s
//!   (`passing::FAST_PENALTY`).
//! - `track`: seconds before the ball arrives that he turns to play it
//!   (`play::TARGET_ADJUST`); `stride`: share of his speed he keeps through
//!   a clean catch (`play::CATCH_KEEP`).
//!
//! Ball carriers (`agents`, `duel`, `play`), returners (`kicking`) and
//! backs in protection:
//! - `throttle`: share of his speed he slows to when his lane shuts
//!   (`agents::PATIENCE`).
//! - `leg_drive`: yards/s he keeps driving when wrapped up
//!   (`duel::WRAP_DRIVE`); `fall_lean`: his forward lean when he's brought
//!   down still driving, yards/s (`play::FALL_LEAN`).
//! - `pickup`: how close a free rusher must be for a back checking the blitz
//!   to pick him up, yards (`agents::PICKUP_RANGE`); `chip`: what his chip
//!   takes off a rusher's edge (`trench::CHIP`).
//! - `muff` ×: on a returner's muff odds; `fair_catch`: how close (seconds)
//!   the coverage must be at the catch for him to fair-catch
//!   (`kicking::FAIR_CATCH`).
//!
//! Blockers (`trench`, `agents`, `kicking`):
//! - `punch`: how far a perfect blocker's punch sets a rusher back, in edge
//!   (`trench::PUNCH`); `anchor`: yards/s an engaged rusher drives him back
//!   (`trench::ADVANCE`); `mirror_lead`: seconds of the rusher's run he
//!   mirrors ahead (`trench::MIRROR_LEAD`); `help_range`: yards he looks to
//!   help a teammate when nobody comes (`agents::HELP_RANGE`).
//! - `drive`: yards/s he drives a defender he's beating (`trench::DRIVE`);
//!   `fire`: how much faster than the defender holds he comes off the ball,
//!   yards/s (`trench::FIRE`); `lead`: seconds ahead he aims at a defender
//!   on the move (`agents::LEAD_CAP`).
//! - `long_snap`: speed of his long snap, yards/s (`kicking::LONG_SNAP`).
//!
//! Defenders (`trench`, `play`, `agents`, `coverage`, `run_game`, `duel`):
//! - `bend`: yards/s he works around a blocker per unit of edge
//!   (`trench::ROUND_SPEED`); `counter`: how far a move must stall before he
//!   counters it (`trench::STALL`); `double`: the share of his gains he
//!   keeps against a double team (`trench::HELP_SCALE`); `hold`: yards/s he
//!   fights back to his spot in a run block (`trench::HOLD`); `bat` ×: on
//!   his odds of getting his hands up at the throw.
//! - `pursuit`: seconds ahead he leads a ball carrier
//!   (`agents::PURSUIT_HORIZON`).
//! - `squeeze`: how far an underneath zone defender leaves his landmark for
//!   the receiver in his area (`coverage::ZONE_SQUEEZE`); `eyes` ×: on how
//!   far the QB's eyes pull him; `draw_read`: how many of his `diagnose`
//!   a draw fools him for (`run_game::DRAW_READ`).
//! - `jam`: his jam odds at even force (`coverage::JAM_BASE`); `close`: the
//!   share of the gap to his spot in man coverage he makes up per second
//!   (`coverage::CATCH_UP`).
//! - `pick`: catch odds multiplier on a ball he plays
//!   (`passing::DEFENDER_HANDS`); `over_shoulder`: and on one coming over
//!   his shoulder (`passing::FROM_BEHIND`).
//! - `strip` ×: on the odds he punches a ball out at the catch and knocks
//!   it loose in a tackle.
//! - `dive_reach`: extra yards a diving tackle reaches (`duel::DIVE_REACH`);
//!   `retry`: seconds before he can try again after a miss (`duel::RETRY`);
//!   `engaged_grab`: his odds of grabbing a runner while blocked and holding
//!   his own (`duel::ENGAGED_GRAB`).
//!
//! Kickers and punters (`kicking`):
//! - `kick_hang`: seconds added to a kickoff's hang time; `punt_loft`:
//!   radians added to a punt's launch angle (it hangs longer and goes as
//!   far).
//! - `pin`: yards a pooch punt's target moves from the goal line (less is
//!   closer, and bites more when it lands: `kicking::POOCH_CHECK_PIN`).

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
    // The passer.
    pub throw_motion: f32,
    pub feel: f32,
    pub blind: f32,
    pub anticipate: f32,
    pub read_time: f32,
    pub open_bar: f32,
    pub deep_need: f32,
    pub nerves: f32,
    pub extend: f32,
    pub late: f32,
    pub on_the_move: f32,
    pub poise: f32,
    pub deep_spread: f32,
    pub touch: f32,
    // Receivers.
    pub release: f32,
    pub fingertips: f32,
    pub diving: f32,
    pub leaping: f32,
    pub traffic: f32,
    pub secure: f32,
    pub fast_penalty: f32,
    pub track: f32,
    pub stride: f32,
    // Ball carriers, returners, backs in protection.
    pub throttle: f32,
    pub leg_drive: f32,
    pub fall_lean: f32,
    pub pickup: f32,
    pub chip: f32,
    pub muff: f32,
    pub fair_catch: f32,
    // Blockers.
    pub punch: f32,
    pub anchor: f32,
    pub mirror_lead: f32,
    pub help_range: f32,
    pub drive: f32,
    pub fire: f32,
    pub lead: f32,
    pub long_snap: f32,
    // Defenders.
    pub bend: f32,
    pub counter: f32,
    pub double: f32,
    pub hold: f32,
    pub bat: f32,
    pub pursuit: f32,
    pub squeeze: f32,
    pub eyes: f32,
    pub draw_read: f32,
    pub jam: f32,
    pub close: f32,
    pub pick: f32,
    pub over_shoulder: f32,
    pub strip: f32,
    pub dive_reach: f32,
    pub retry: f32,
    pub engaged_grab: f32,
    // Kickers and punters.
    pub kick_hang: f32,
    pub punt_loft: f32,
    pub pin: f32,
    /// How well he plays the ball against a receiver in coverage: −1 to 1,
    /// 0 the average defender (`passing::contested`).
    pub contest: f32,
    // Added since.
    pub escape: f32,
}

impl Default for Skills {
    /// The basic skills at 0; the finer technique at the constants it
    /// replaced (an average player).
    fn default() -> Self {
        use crate::{agents, coverage, duel, kicking, passing, play, qb, run_game, trench};
        Self {
            arm: 0.0,
            accuracy: 0.0,
            hands: 0.0,
            reach: 0.0,
            height: 0.0,
            leap: 0.0,
            reaction: 0.0,
            mirror: 0.0,
            route: 0.0,
            power: 0.0,
            finesse: 0.0,
            pass_block: 0.0,
            run_block: 0.0,
            shed: 0.0,
            vision: 0.0,
            diagnose: 0.0,
            scramble: 0.0,
            juke: 0.0,
            spin: 0.0,
            stiff_arm: 0.0,
            truck: 0.0,
            hurdle: 0.0,
            flair: 0.0,
            tackle: 0.0,
            hit: 0.0,
            ball_security: 0.0,
            kick_power: 0.0,
            kick_accuracy: 0.0,
            throw_motion: qb::THROW_MOTION,
            feel: qb::FEEL,
            blind: qb::BLIND,
            anticipate: qb::ANTICIPATE,
            read_time: qb::READ_TIME,
            open_bar: qb::OPEN_EARLY,
            deep_need: qb::DEEP_NEED,
            nerves: 1.0,
            extend: qb::EXTEND,
            late: qb::LATE,
            on_the_move: play::ON_THE_MOVE,
            poise: 1.0,
            deep_spread: 1.0,
            touch: passing::SPEED_SHARE,
            release: 0.0,
            fingertips: passing::FINGERTIPS,
            diving: passing::DIVING,
            leaping: passing::LEAPING,
            traffic: passing::RIVAL_OFFENSE,
            secure: play::SECURE,
            fast_penalty: passing::FAST_PENALTY,
            track: play::TARGET_ADJUST,
            stride: play::CATCH_KEEP,
            throttle: agents::PATIENCE,
            leg_drive: duel::WRAP_DRIVE,
            fall_lean: play::FALL_LEAN,
            pickup: agents::PICKUP_RANGE,
            chip: trench::CHIP,
            muff: 1.0,
            fair_catch: kicking::FAIR_CATCH,
            punch: trench::PUNCH,
            anchor: trench::ADVANCE,
            mirror_lead: trench::MIRROR_LEAD,
            help_range: agents::HELP_RANGE,
            drive: trench::DRIVE,
            fire: trench::FIRE,
            lead: agents::LEAD_CAP,
            long_snap: kicking::LONG_SNAP,
            bend: trench::ROUND_SPEED,
            counter: trench::STALL,
            double: trench::HELP_SCALE,
            hold: trench::HOLD,
            bat: 1.0,
            pursuit: agents::PURSUIT_HORIZON,
            squeeze: coverage::ZONE_SQUEEZE,
            eyes: 1.0,
            draw_read: run_game::DRAW_READ,
            jam: coverage::JAM_BASE,
            close: coverage::CATCH_UP,
            pick: passing::DEFENDER_HANDS,
            over_shoulder: passing::FROM_BEHIND,
            strip: 1.0,
            dive_reach: duel::DIVE_REACH,
            retry: duel::RETRY,
            engaged_grab: duel::ENGAGED_GRAB,
            kick_hang: 0.0,
            punt_loft: 0.0,
            pin: 0.0,
            contest: 0.0,
            escape: 0.0,
        }
    }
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
            Qb => (26.5, 0.0415),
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
                Dl => (0.5, 0.5, 0.2, 0.2, 0.5, 0.3, 0.28, 0.0),
                Lb => (0.4, 0.4, 0.3, 0.3, 0.45, 0.4, 0.42, 0.0),
                Cb => (0.2, 0.35, 0.15, 0.2, 0.3, 0.45, 0.57, 0.0),
                S => (0.3, 0.35, 0.2, 0.25, 0.35, 0.45, 0.52, 0.0),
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
            Rb => (0.3, 0.3, 0.8),
            Wr => (0.25, 0.2, 0.65),
            Te => (0.35, 0.35, 0.65),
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
            ..Self::default()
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
    /// How fast he gets his wind back on the sideline and at breaks, a
    /// multiplier (RECOVERY): 1 is average.
    pub recovery: f32,
    /// How long an injury keeps him out, a multiplier on the draw that sets
    /// it (TOUGHNESS): 1 is average, lower heals faster.
    pub severity: f32,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            id: 0,
            phys: Physical::default(),
            skills: Skills::default(),
            drain: 1.0,
            fragility: 1.0,
            recovery: 1.0,
            severity: 1.0,
        }
    }
}

impl Profile {
    pub fn placeholder(position: Position, rng: &mut Pcg32) -> Self {
        let phys = Physical::placeholder(position, rng);
        let skills = Skills::placeholder(position, rng);
        Self {
            phys,
            skills,
            ..Self::default()
        }
    }
}
