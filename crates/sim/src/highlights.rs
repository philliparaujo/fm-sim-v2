//! Which plays are worth showing (R3): the key moments a watcher sees in
//! "key moments" mode, and the shorter highlight reel.
//!
//! The rules are data ([`Rules`]): each kind of moment can be turned on or
//! off, and the thresholds are fields. A play matches on its record
//! ([`PlayRecord`]), so the reason can be shown with the clip.
//!
//! Tuning knobs: `Rules::key_moments` (scoring plays but not made extra
//! points, turnovers, going for it on 4th down, red-zone snaps, field
//! goals and extra points missed, onside kicks, explosive plays of 20+
//! yards passing, 15+ rushing or 40+ returning a kick, sacks; 3rd downs,
//! the last two minutes of each half and every kickoff are there to turn
//! on)
//! and `Rules::highlights` (scoring without the tries, turnovers,
//! explosive plays and sacks).

use serde::{Deserialize, Serialize};

use crate::events::{Outcome, PlayKind};
use crate::game::{PlayRecord, RED_ZONE, TWO_MINUTES};
use crate::kicking::KickKind;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules {
    pub scoring: bool,
    /// 2-point tries, good or not, when `scoring` is on. Made extra points
    /// never count.
    pub tries: bool,
    pub turnovers: bool,
    pub third_down: bool,
    /// Going for it (not punts or field goals).
    pub fourth_down: bool,
    /// Field goals tried, and missed extra points.
    pub place_kicks: bool,
    /// Every kickoff. Off, one still shows for its result (a score, a
    /// turnover, a big return) or as an onside kick.
    pub kickoffs: bool,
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
    /// Yards running back a kickoff or a punt.
    pub explosive_return: f32,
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
            third_down: false,
            fourth_down: true,
            place_kicks: true,
            kickoffs: false,
            red_zone: true,
            two_minute: false,
            explosive: true,
            sacks: true,
            red_zone_yard: RED_ZONE,
            two_minute_seconds: TWO_MINUTES,
            explosive_pass: 20.0,
            explosive_run: 15.0,
            explosive_return: 40.0,
        }
    }

    pub fn highlights() -> Self {
        Self {
            tries: false,
            fourth_down: false,
            place_kicks: false,
            red_zone: false,
            ..Self::key_moments()
        }
    }

    /// Why `r` is worth showing ("Touchdown", "Sack", "3rd down"), or
    /// `None`. The most notable reason comes first.
    pub fn reason(&self, r: &PlayRecord) -> Option<&'static str> {
        let points: i32 = (0..2)
            .map(|t| i32::from(r.score[t]) - i32::from(r.before[t]))
            .sum();
        if r.situation == "Try" {
            return (self.place_kicks && points == 0).then_some("Missed extra point");
        }
        if r.situation == crate::game::TWO_POINT_LABEL {
            return (self.scoring && self.tries).then_some(if points > 0 {
                "2-point conversion"
            } else {
                "2-point try"
            });
        }
        if self.scoring && points > 0 {
            return Some(match (r.outcome, points) {
                (Outcome::Safety, _) => "Safety",
                (_, 6) => "Touchdown",
                (_, 3) => "Field goal",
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
                PlayKind::Kick => r.return_yards >= self.explosive_return,
                _ => false,
            };
            if big {
                return Some("Big play");
            }
        }
        if self.place_kicks && r.play == KickKind::FieldGoal.label() {
            return Some("Missed field goal");
        }
        if r.play == KickKind::Onside.label() && (self.kickoffs || self.place_kicks) {
            return Some("Onside kick");
        }
        if self.kickoffs && r.play == KickKind::Kickoff.label() {
            return Some("Kickoff");
        }
        let downs = r.downs?;
        let went = matches!(r.kind, PlayKind::Pass | PlayKind::Run);
        if self.fourth_down && downs.down == 4 && went {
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
            let extra_point = r.situation == "Try" && r.score != r.before;
            if extra_point {
                assert!(key.reason(r).is_none(), "{r:?}");
            } else if r.score != r.before || r.turnover {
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
    fn kicks_and_fourth_downs_follow_their_rules() {
        let key = Rules::key_moments();
        let mut kicks = 0;
        for r in (7..12).flat_map(log) {
            let why = key.reason(&r);
            match r.play.as_str() {
                "Kickoff" => {
                    kicks += 1;
                    let big = r.score != r.before || r.turnover || r.return_yards >= 40.0;
                    assert_eq!(why.is_some(), big, "{r:?}");
                    let all = Rules {
                        kickoffs: true,
                        ..key
                    };
                    assert!(all.reason(&r).is_some());
                }
                "Onside Kick" | "Field Goal" => {
                    kicks += 1;
                    assert!(why.is_some(), "missed {r:?}");
                }
                "Punt" => assert!(!matches!(why, Some("4th down" | "Kickoff"))),
                _ => {}
            }
            let went = matches!(r.kind, PlayKind::Pass | PlayKind::Run);
            if went && r.downs.is_some_and(|d| d.down == 4) {
                assert!(why.is_some(), "missed {r:?}");
            }
            assert!(!matches!(why, Some("3rd down" | "Two-minute drill")));
        }
        assert!(kicks > 20);
    }

    #[test]
    fn rules_read_from_partial_json() {
        let r: Rules = serde_json::from_str(r#"{"sacks": false}"#).unwrap();
        assert!(!r.sacks && r.scoring);
        assert_eq!(r.explosive_run, 15.0);
    }
}
