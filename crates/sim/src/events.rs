//! What happened on a play: a log of [`Event`]s, and the [`PlayResult`] the
//! harness, stats and game flow read.
//!
//! Player references are on-field indices (offense `0..11`, defense `11..22`).

use serde::{Deserialize, Serialize};

use crate::kicking::{KickKind, KickOutcome};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Event {
    /// Ticks since the snap.
    pub tick: u32,
    #[serde(flatten)]
    pub kind: EventKind,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type")]
pub enum EventKind {
    Snap,
    Handoff {
        from: u8,
        to: u8,
    },
    /// A pitch: the QB tosses it to the back, or the back pitches it back
    /// (who has it when he gathers it).
    Pitch {
        from: u8,
        to: u8,
    },
    /// The QB keeps it on the zone read.
    Keep {
        qb: u8,
    },
    /// A press jam at the snap; `won` is the defender's.
    Jam {
        defender: u8,
        receiver: u8,
        won: bool,
    },
    Throw {
        passer: u8,
        target: u8,
        /// Where the ball is aimed (yards; z is height).
        x: f32,
        y: f32,
        z: f32,
        trajectory: &'static str,
        /// How the release compares with the aim: "on target", "high", "behind", ...
        placement: &'static str,
        /// How open the QB judged the throw: yards the nearest defender's
        /// hands stay from the ball (negative: he can get a hand on it).
        open: f32,
        /// Actual release point and velocity, to draw the flight.
        ox: f32,
        oy: f32,
        oz: f32,
        vx: f32,
        vy: f32,
        vz: f32,
    },
    ThrowAway {
        passer: u8,
    },
    /// The ball is in his hands; he still has to secure it.
    Catch {
        player: u8,
        /// A defender's hands were in the window too.
        contested: bool,
        /// Yards to the nearest defender at the catch.
        separation: f32,
    },
    /// A clean ball, dropped.
    Drop {
        player: u8,
    },
    /// Got a fingertip or a diving hand to it, but couldn't hold it.
    Fingertips {
        player: u8,
    },
    /// The ball popped up off him and is still live.
    Tip {
        player: u8,
    },
    Breakup {
        player: u8,
    },
    /// A defender knocked the ball out of a receiver's hands at the catch.
    PunchOut {
        player: u8,
        receiver: u8,
    },
    /// A hard hit jarred a fresh catch loose.
    KnockedLoose {
        player: u8,
        by: u8,
    },
    /// Caught, but his feet came down out of bounds.
    CaughtOutOfBounds {
        player: u8,
    },
    Batted {
        player: u8,
    },
    Interception {
        player: u8,
    },
    Incomplete,
    /// A run defender gets off his block.
    Shed {
        player: u8,
        blocker: u8,
    },
    /// A pass rusher beats his block.
    BeatBlock {
        rusher: u8,
        blocker: u8,
        using: &'static str,
    },
    /// First unblocked defender close to the passer.
    Pressure {
        by: u8,
    },
    /// A runner gives himself up before `ahead_of` can hit him.
    Slide {
        carrier: u8,
        ahead_of: u8,
    },
    /// The QB leaves the pocket to run.
    Scramble {
        passer: u8,
    },
    /// A ball carrier's duel with a tackler: the carrier's move, the
    /// tackler's technique, and how it came out: "escaped", "wrapped" (held
    /// up), "down", "pushed" (toward the sideline and held), "gang" (joined
    /// a pile) or "broke free" (out of a pile).
    Duel {
        carrier: u8,
        defender: u8,
        mv: &'static str,
        tech: &'static str,
        result: &'static str,
    },
    Fumble {
        carrier: u8,
        by: u8,
    },
    /// Fell on a loose ball, or scooped it up on the run.
    Recovery {
        player: u8,
        scoop: bool,
    },
    Tackle {
        carrier: u8,
        tackler: u8,
    },
    Sack {
        passer: u8,
        by: u8,
    },
    OutOfBounds {
        carrier: u8,
    },
    Touchdown {
        carrier: u8,
    },
    Safety {
        carrier: u8,
    },
    /// The play ran too long and was blown dead (a safety valve, not football).
    Whistle,
    /// A kickoff, punt, field goal or extra point leaves the kicker's foot.
    Kick {
        kicker: u8,
        kind: &'static str,
    },
    /// A rusher got a hand on the kick.
    Blocked {
        by: u8,
    },
    /// A returner caught the kick (or signaled for a fair catch first).
    KickCatch {
        player: u8,
        fair: bool,
    },
    /// The kick went through his hands.
    Muff {
        player: u8,
    },
    /// A field goal or extra point through the uprights, or not.
    FieldGoal {
        good: bool,
    },
    /// The kick died in or went through the end zone.
    Touchback,
    /// The coverage downed a punt (`player` is `u8::MAX` when it came to rest on its own).
    Downed {
        player: u8,
    },
    /// The QB takes a knee.
    Kneel,
    /// The QB spikes the ball to stop the clock.
    Spike,
}

impl EventKind {
    /// Who fumbled or muffed it, on a play that is `kick`. An onside kick
    /// that gets away isn't a fumble.
    pub fn dropped(&self, kick: Option<KickKind>) -> Option<u8> {
        match *self {
            Self::Fumble { carrier: p, .. } => Some(p),
            Self::Muff { player: p } if kick != Some(KickKind::Onside) => Some(p),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayKind {
    Pass,
    Run,
    /// A kickoff, punt, field goal or extra point (see [`PlayResult::kick`]).
    Kick,
    Kneel,
    Spike,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Tackle,
    OutOfBounds,
    Touchdown,
    Incomplete,
    Interception,
    Sack,
    Safety,
    Whistle,
    /// The defense recovered a fumble.
    FumbleLost,
    /// Whistled dead without a tackle: a kneel, a fair catch, a downed
    /// punt, a touchback.
    Downed,
    /// A field goal or extra point try ended (see [`KickResult`]).
    Kicked,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PlayResult {
    pub kind: PlayKind,
    pub outcome: Outcome,
    /// Yards gained by the offense from the line of scrimmage (0 on
    /// incompletions and interceptions; to where the ball came out on a
    /// lost fumble).
    pub yards: f32,
    /// Where the ball ended up.
    pub spot_x: f32,
    pub spot_y: f32,
    /// Play length from the snap, in ticks.
    pub ticks: u32,
    pub time_to_throw: Option<f32>,
    /// Completions only: yards past the line of scrimmage at the catch, and after it.
    pub air_yards: Option<f32>,
    pub yac: Option<f32>,
    /// The intended receiver of a pass.
    pub target: Option<u8>,
    /// The defender in coverage on the target when the ball got there, if
    /// anyone was near, and the yards from the target to the nearest one.
    pub cover: Option<u8>,
    pub separation: Option<f32>,
    /// Whoever had the ball when the play ended.
    pub carrier: Option<u8>,
    pub throwaway: bool,
    /// An interception or lost fumble returned for a touchdown.
    pub defensive_td: bool,
    /// Pass rush: rushers who engaged a blocker, and how many of them beat
    /// it within 2.5 s of the snap.
    pub pass_rushers: u8,
    pub rush_wins: u8,
    /// Run plays: defenders who engaged a run blocker, and how many shed
    /// him within 2.5 s of the snap.
    pub run_blocked: u8,
    pub run_sheds: u8,
    /// Seconds after the snap an unblocked defender first got close to the
    /// passer, if one did before the ball was out.
    pub pressure: Option<f32>,
    pub scramble: bool,
    /// Yards past the line where a defender first got to the offense's ball
    /// carrier (a runner, a receiver after the catch, a scrambling QB).
    pub contact_x: Option<f32>,
    /// The ball came loose at some point (whoever recovered).
    pub fumble: bool,
    /// Kick plays only: what the kick did.
    pub kick: Option<KickResult>,
}

/// How a kick play went. On kick plays the receiving team is the offense in
/// [`PlayResult`] terms (it attacks +x; see `kicking`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct KickResult {
    pub kind: KickKind,
    pub outcome: KickOutcome,
    /// Field goals: the kick's length (yards, from the hold to the goal
    /// posts). Punts: gross yards from the line to where it came down or
    /// was caught (to the goal line on a touchback). Kickoffs: yards from
    /// the tee to there.
    pub distance: f32,
    /// Seconds the kick was in the air (0 if blocked).
    pub hang: f32,
    /// Yards the receiving team ran it back from where it got the ball.
    pub return_yards: f32,
    /// Touchbacks and short kickoffs: the receiving team's yard line.
    pub next_yard: Option<f32>,
}

impl PlayResult {
    pub fn is_completion(&self) -> bool {
        self.air_yards.is_some()
    }

    /// A pass attempt for stats: thrown, not a sack.
    pub fn is_attempt(&self) -> bool {
        self.kind == PlayKind::Pass && self.outcome != Outcome::Sack && self.time_to_throw.is_some()
    }
}
