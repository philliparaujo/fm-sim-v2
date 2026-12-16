//! Which plays are worth showing (R3): the key moments a watcher sees in
//! "key moments" mode, and the shorter highlight reel.
//!
//! The rules are data ([`Rules`]): each kind of moment can be turned on or
//! off, and the thresholds are fields. A play matches on its record
//! ([`PlayRecord`]), so the reason can be shown with the clip.
//!
//! Tuning knobs: `Rules::key_moments` (R3's list: scoring plays and
//! turnovers, 3rd and 4th downs, red-zone snaps, the last two minutes of
//! each half, explosive plays of 20+ yards passing or 15+ rushing, sacks)
//! and `Rules::highlights` (scoring without the tries, turnovers,
//! explosive plays and sacks).

use serde::{Deserialize, Serialize};

use crate::events::{Outcome, PlayKind};
use crate::game::{PlayRecord, RED_ZONE, TWO_MINUTES};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules {
    pub scoring: bool,
    /// Extra points and 2-point tries, when `scoring` is on.
    pub tries: bool,
    pub turnovers: bool,
    pub third_down: bool,
    pub fourth_down: bool,
    pub red_zone: bool,
    pub two_minute: bool,
    pub explosive: bool,
    pub sacks: bool,
    /// Snaps from this yard line on (yards from the offense's own goal).
    pub red_zone_yard: f32,
    /// Seconds left in the 2nd or 4th period (or overtime).
    pub two_minute_seconds: f32,
    pub explosive_pass: f32,
    pub explosive_run: f32,
}

impl Default for Rules {
    fn default() -> Self {
        Self::key_moments()
    }
}

impl Rules {
    pub fn key_moments() -> Self {
        Self {
            scoring: true,
            tries: true,
            turnovers: true,
            third_down: true,
            fourth_down: true,
            red_zone: true,
            two_minute: true,
            explosive: true,
            sacks: true,
            red_zone_yard: RED_ZONE,
            two_minute_seconds: TWO_MINUTES,
            explosive_pass: 20.0,
            explosive_run: 15.0,
        }
    }

    pub fn highlights() -> Self {
        Self {
            tries: false,
            third_down: false,
            fourth_down: false,
            red_zone: false,
            two_minute: false,
            ..Self::key_moments()
        }
    }

    /// Why `r` is worth showing ("Touchdown", "Sack", "3rd down"), or
    /// `None`. The most notable reason comes first.
    pub fn reason(&self, r: &PlayRecord) -> Option<&'static str> {
        let points: i32 = (0..2)
            .map(|t| i32::from(r.score[t]) - i32::from(r.before[t]))
            .sum();
        let try_play = r.situation == "Try" || r.situation == crate::game::TWO_POINT_LABEL;
        if self.scoring && points > 0 && (self.tries || !try_play) {
            return Some(match (r.outcome, points) {
                (Outcome::Safety, _) => "Safety",
                (_, 6) => "Touchdown",
                (_, 3) => "Field goal",
                (_, 2) => "2-point conversion",
                (_, 1) => "Extra point",
                _ => "Score",
            });
        }
        if self.turnovers && r.turnover {
            return Some(match r.outcome {
                Outcome::Interception => "Interception",
                _ => "Fumble",
            });
        }
        if self.sacks && r.outcome == Outcome::Sack {
            return Some("Sack");
        }
        if self.explosive {
            let big = match r.kind {
                PlayKind::Pass => r.yards >= self.explosive_pass,
                PlayKind::Run => r.yards >= self.explosive_run,
                _ => false,
            };
            if big {
                return Some("Big play");
            }
        }
        let downs = r.downs?;
        if self.fourth_down && downs.down == 4 {
            return Some("4th down");
        }
        if self.red_zone && downs.yard >= self.red_zone_yard {
            return Some("Red zone");
        }
        if self.two_minute
            && (r.period == 2 || r.period >= 4)
            && r.seconds <= self.two_minute_seconds
        {
            return Some("Two-minute drill");
        }
        if self.third_down && downs.down == 3 {
            return Some("3rd down");
        }
        None
    }

    /// The situation `r` was snapped in, if a notable one ("4th down",
    /// "Red zone", "Two-minute drill", "3rd down"), whichever rules are on.
    /// It says nothing about the result, so it can label a key moment
    /// before the snap.
    pub fn situation(&self, r: &PlayRecord) -> Option<&'static str> {
        let downs = r.downs?;
        if downs.down == 4 {
            Some("4th down")
        } else if downs.yard >= self.red_zone_yard {
            Some("Red zone")
        } else if (r.period == 2 || r.period >= 4) && r.seconds <= self.two_minute_seconds {
            Some("Two-minute drill")
        } else if downs.down == 3 {
            Some("3rd down")
        } else {
            None
        }
    }

    /// The plays of `log` that match, with why.
    pub fn select<'a>(&self, log: &'a [PlayRecord]) -> Vec<(&'a PlayRecord, &'static str)> {
        log.iter()
            .filter_map(|r| self.reason(r).map(|why| (r, why)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Game, GameConfig};
    use crate::personnel::Squad;
    use crate::rng::Pcg32;

    fn log(seed: u64) -> Vec<PlayRecord> {
        let mut rng = Pcg32::derive(seed, u64::MAX);
        let squads = [Squad::placeholder(&mut rng), Squad::placeholder(&mut rng)];
        let mut g = Game::new(seed, squads, GameConfig::smart());
        g.play_out();
        g.log
    }

    #[test]
    fn every_score_and_turnover_is_a_key_moment() {
        let log = log(7);
        let key = Rules::key_moments();
        for r in &log {
            if r.score != r.before || r.turnover {
                assert!(key.reason(r).is_some(), "missed {r:?}");
            }
        }
    }

    #[test]
    fn highlights_are_a_subset_of_key_moments() {
        let log = log(8);
        let (key, hl) = (Rules::key_moments(), Rules::highlights());
        let k = key.select(&log).len();
        let h = hl.select(&log).len();
        assert!(
            h > 0 && h < k && k < log.len(),
            "{h} of {k} of {}",
            log.len()
        );
        assert!(
            log.iter()
                .all(|r| hl.reason(r).is_none() || key.reason(r).is_some())
        );
    }

    #[test]
    fn rules_read_from_partial_json() {
        let r: Rules = serde_json::from_str(r#"{"sacks": false}"#).unwrap();
        assert!(!r.sacks && r.scoring);
        assert_eq!(r.explosive_run, 15.0);
    }
}
