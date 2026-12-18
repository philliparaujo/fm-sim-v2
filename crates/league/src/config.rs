//! League shape: teams, divisions, the playoff bracket and the draft's
//! length. A new run picks a size from `TEAM_OPTIONS` ([`LeagueConfig::sized`]:
//! divisions of 4; a 4-team playoff, 8 from 16 teams) and a draft of
//! `ROUND_OPTIONS` rounds. The schedule generator works for any even team
//! count split into equal-sized, even divisions.

use serde::{Deserialize, Serialize};

/// League sizes a new run can pick.
pub const TEAM_OPTIONS: [usize; 3] = [8, 12, 16];
/// Draft lengths a new run can pick (rounds).
pub const ROUND_OPTIONS: [usize; 5] = [4, 6, 9, 12, 15];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeagueConfig {
    pub teams: usize,
    pub divisions: usize,
    /// Teams that make the playoff bracket (single elimination, by seed).
    pub playoff_teams: usize,
    /// Rounds in the draft.
    #[serde(default = "standard_rounds")]
    pub draft_rounds: usize,
}

fn standard_rounds() -> usize {
    crate::draft::ROUNDS
}

impl LeagueConfig {
    /// 12 teams in 3 divisions of 4; 4-team playoff; a 9-round draft.
    pub const fn standard() -> Self {
        Self {
            teams: 12,
            divisions: 3,
            playoff_teams: 4,
            draft_rounds: crate::draft::ROUNDS,
        }
    }

    /// `teams` (one of `TEAM_OPTIONS`) in divisions of 4, with a
    /// `rounds`-round draft (one of `ROUND_OPTIONS`).
    pub fn sized(teams: usize, rounds: usize) -> Result<Self, String> {
        if !TEAM_OPTIONS.contains(&teams) {
            return Err(format!("a league has {TEAM_OPTIONS:?} teams, not {teams}"));
        }
        if !ROUND_OPTIONS.contains(&rounds) {
            return Err(format!(
                "a draft has {ROUND_OPTIONS:?} rounds, not {rounds}"
            ));
        }
        let c = Self {
            teams,
            divisions: teams / 4,
            playoff_teams: if teams >= 16 { 8 } else { 4 },
            draft_rounds: rounds,
        };
        c.validate()?;
        Ok(c)
    }

    pub fn division_size(&self) -> usize {
        self.teams / self.divisions
    }

    /// Full round robin (teams − 1) plus a second meeting with each division rival.
    pub fn regular_season_games(&self) -> usize {
        (self.teams - 1) + (self.division_size() - 1)
    }

    pub fn playoff_rounds(&self) -> usize {
        self.playoff_teams.trailing_zeros() as usize
    }

    /// Checks the shape the schedule generator relies on.
    pub fn validate(&self) -> Result<(), String> {
        if self.teams < 2 || !self.teams.is_multiple_of(2) {
            return Err(format!(
                "team count must be even and ≥ 2, got {}",
                self.teams
            ));
        }
        if self.divisions == 0 || !self.teams.is_multiple_of(self.divisions) {
            return Err("teams must split evenly into divisions".into());
        }
        if !self.division_size().is_multiple_of(2) {
            return Err("division size must be even so every team plays each week".into());
        }
        if !self.playoff_teams.is_power_of_two() || self.playoff_teams > self.teams {
            return Err("playoff teams must be a power of two no larger than the league".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_size_is_valid() {
        for teams in TEAM_OPTIONS {
            for rounds in ROUND_OPTIONS {
                let c = LeagueConfig::sized(teams, rounds).unwrap();
                assert_eq!(c.division_size(), 4);
            }
        }
        assert_eq!(
            LeagueConfig::sized(12, 9).unwrap(),
            LeagueConfig::standard()
        );
        assert!(LeagueConfig::sized(10, 9).is_err());
        assert_eq!(LeagueConfig::sized(16, 9).unwrap().playoff_rounds(), 3);
    }

    #[test]
    fn standard_preset_shape() {
        let c = LeagueConfig::standard();
        c.validate().unwrap();
        assert_eq!(c.division_size(), 4);
        assert_eq!(c.regular_season_games(), 14);
        assert_eq!(c.playoff_rounds(), 2);
    }
}
