//! What happened on a play: a log of [`Event`]s, and the [`PlayResult`] the
//! harness, stats and (later) game flow read.
//!
//! Player references are on-field indices (offense `0..11`, defense `11..22`).

use serde::Serialize;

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
    Throw {
        passer: u8,
        target: Option<u8>,
        /// Where the ball is aimed (yards; z is height).
        x: f32,
        y: f32,
        z: f32,
        trajectory: &'static str,
    },
    ThrowAway {
        passer: u8,
    },
    Catch {
        player: u8,
    },
    Drop {
        player: u8,
    },
    Breakup {
        player: u8,
    },
    Batted {
        player: u8,
    },
    Interception {
        player: u8,
    },
    Incomplete,
    Shed {
        player: u8,
        blocker: u8,
    },
    MissedTackle {
        carrier: u8,
        defender: u8,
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum PlayKind {
    Pass,
    Run,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Outcome {
    Tackle,
    OutOfBounds,
    Touchdown,
    Incomplete,
    Interception,
    Sack,
    Safety,
    Whistle,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PlayResult {
    pub kind: PlayKind,
    pub outcome: Outcome,
    /// Yards gained by the offense from the line of scrimmage (0 on
    /// incompletions and interceptions).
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
    /// Whoever had the ball when the play ended.
    pub carrier: Option<u8>,
    pub throwaway: bool,
    /// An interception returned for a touchdown.
    pub defensive_td: bool,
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
