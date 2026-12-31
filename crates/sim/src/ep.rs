//! Expected points (plan §5.7): what a 1st down is worth by field
//! position, and how often 3rd and 4th downs are converted, both measured
//! from simulated games by `harness ep` (which writes `ep_table`). Game flow
//! compares 4th-down options with them ([`fourth_down`]).
//!
//! Option values, from the offense's side:
//! - Go: converts with `CONVERT[distance]`, to a 1st down `CONVERT_GAIN`
//!   past the sticks (or a touchdown on goal to go, worth `TOUCHDOWN` less
//!   the opponent's 1st down after the kickoff); otherwise the opponent's
//!   1st down here.
//! - Punt: the opponent's 1st down `PUNT_NET` yards on (no closer than
//!   `PUNT_FLOOR` to its goal line).
//! - Field goal: 3 less the opponent's drive after the kickoff when it's
//!   good; when it's not, the opponent's 1st down at the spot of the kick
//!   or the 20.
//!   Coaches like to come away with points (`TAKE_POINTS`) but not to try
//!   long ones (`LONG_FG`, `LONG_FG_COST`).
//! - The team's aggressiveness (0–1) adds `(aggression − ½) × AGGRESSION`
//!   points to going for it.

use serde::{Deserialize, Serialize};

use crate::ep_table::{CONVERT, FIRST_DOWN};

pub use crate::ep_table::TWO_POINT;

const TOUCHDOWN: f32 = 6.95;
const CONVERT_GAIN: f32 = 2.0;
const PUNT_NET: f32 = 41.0;
const PUNT_FLOOR: f32 = 12.0;
/// Where the opponent starts after a kickoff, on average.
pub const AFTER_KICKOFF: f32 = 30.0;
const AGGRESSION: f32 = 2.7;
/// But they like to come away with points: a field goal is worth this much
/// more to them than the table says.
const TAKE_POINTS: f32 = 0.35;
/// Coaches don't like long field goals: each yard past `LONG_FG` (from the
/// kick) costs one this many points.
const LONG_FG: f32 = 52.0;
const LONG_FG_COST: f32 = 0.06;

/// Expected points of a 1st down at `yard` (from the offense's own goal).
pub fn first_down(yard: f32) -> f32 {
    let y = yard.clamp(0.0, 100.0);
    let i = (y as usize).min(99);
    let t = y - i as f32;
    FIRST_DOWN[i] * (1.0 - t) + FIRST_DOWN[i + 1] * t
}

/// Chance to convert a 3rd or 4th down with `distance` to go.
pub fn convert(distance: f32) -> f32 {
    CONVERT[(distance.round() as usize).clamp(1, 20)]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FourthDown {
    Go,
    Punt,
    FieldGoal,
}

/// Each 4th-down option's expected points: (go, punt, field goal). The
/// field goal is `None` out of range (`fg` is the make chance).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct FourthDownValues {
    pub go: f32,
    pub punt: f32,
    pub field_goal: Option<f32>,
}

impl FourthDownValues {
    pub fn new(yard: f32, distance: f32, fg: f32, aggression: f32) -> Self {
        let after_kickoff = first_down(AFTER_KICKOFF);
        let p = convert(distance);
        let made = if yard + distance >= 100.0 {
            TOUCHDOWN - after_kickoff
        } else {
            first_down((yard + distance + CONVERT_GAIN).min(99.0))
        };
        let go = p * made - (1.0 - p) * first_down(100.0 - yard) + (aggression - 0.5) * AGGRESSION;
        let punt = -first_down((100.0 - yard - PUNT_NET).clamp(PUNT_FLOOR, 99.0));
        let field_goal = (fg > 0.05).then(|| {
            fg * (3.0 - after_kickoff + TAKE_POINTS)
                - (1.0 - fg) * first_down((107.0 - yard).max(20.0))
                - LONG_FG_COST * (117.0 - yard - LONG_FG).max(0.0)
        });
        Self {
            go,
            punt,
            field_goal,
        }
    }

    pub fn best(&self) -> FourthDown {
        let mut best = (FourthDown::Punt, self.punt);
        if self.go > best.1 {
            best = (FourthDown::Go, self.go);
        }
        if let Some(fg) = self.field_goal
            && fg > best.1
        {
            best = (FourthDown::FieldGoal, fg);
        }
        best.0
    }
}

/// The usual 4th-down call by the table.
pub fn fourth_down(yard: f32, distance: f32, fg: f32, aggression: f32) -> FourthDown {
    FourthDownValues::new(yard, distance, fg, aggression).best()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deep_in_own_territory_punts_and_short_at_midfield_goes() {
        assert_eq!(fourth_down(20.0, 6.0, 0.0, 0.5), FourthDown::Punt);
        assert_eq!(fourth_down(55.0, 1.0, 0.0, 0.5), FourthDown::Go);
        assert_eq!(fourth_down(75.0, 8.0, 0.85, 0.5), FourthDown::FieldGoal);
    }

    #[test]
    fn first_downs_are_worth_more_closer_in() {
        assert!(first_down(10.0) < first_down(50.0));
        assert!(first_down(50.0) < first_down(90.0));
    }
}
