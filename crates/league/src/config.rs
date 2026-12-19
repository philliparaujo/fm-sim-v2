//! League shape: teams, divisions, the season's length, the playoff
//! bracket and the draft's length. A new run picks a size from
//! `TEAM_OPTIONS` (divisions of 4), a season of `GAME_OPTIONS` games (or
//! the standard: everyone once, division rivals twice), a bracket of
//! `PLAYOFF_OPTIONS` teams (fewer than the league; the standard is 4, 8
//! from 16 teams) and a draft of `ROUND_OPTIONS` rounds
//! ([`LeagueConfig::custom`]). The schedule generator works for any even
//! team count split into equal-sized, even divisions.

use serde::{Deserialize, Serialize};

/// League sizes a new run can pick.
pub const TEAM_OPTIONS: [usize; 3] = [8, 12, 16];
/// Draft lengths a new run can pick (rounds).
pub const ROUND_OPTIONS: [usize; 5] = [4, 6, 9, 12, 15];
/// Season lengths a new run can pick (regular-season games), besides the
/// standard for its size.
pub const GAME_OPTIONS: [usize; 7] = [6, 8, 10, 12, 14, 17, 20];
/// Playoff brackets a new run can pick (teams; fewer than the league).
pub const PLAYOFF_OPTIONS: [usize; 3] = [2, 4, 8];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeagueConfig {
    pub teams: usize,
    pub divisions: usize,
    /// Teams that make the playoff bracket (single elimination, by seed).
    pub playoff_teams: usize,
    /// Rounds in the draft.
    #[serde(default = "standard_rounds")]
    pub draft_rounds: usize,
    /// Regular-season games; `None` is the standard length
    /// ([`LeagueConfig::standard_games`]).
    #[serde(default)]
    pub games: Option<usize>,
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
            games: None,
        }
    }

    /// `teams` (one of `TEAM_OPTIONS`) in divisions of 4, with a
    /// `rounds`-round draft (one of `ROUND_OPTIONS`).
    pub fn sized(teams: usize, rounds: usize) -> Result<Self, String> {
        Self::custom(teams, rounds, None, None)
    }

    /// The standard bracket for a league of `teams`.
    pub fn standard_playoff_teams(teams: usize) -> usize {
        if teams >= 16 { 8 } else { 4 }
    }

    /// `sized`, with a season of `games` (one of `GAME_OPTIONS`, `None` for
    /// the standard) and a bracket of `playoff_teams` (one of
    /// `PLAYOFF_OPTIONS`, fewer than `teams`; `None` for the standard).
    pub fn custom(
        teams: usize,
        rounds: usize,
        games: Option<usize>,
        playoff_teams: Option<usize>,
    ) -> Result<Self, String> {
        if !TEAM_OPTIONS.contains(&teams) {
            return Err(format!("a league has {TEAM_OPTIONS:?} teams, not {teams}"));
        }
        if !ROUND_OPTIONS.contains(&rounds) {
            return Err(format!(
                "a draft has {ROUND_OPTIONS:?} rounds, not {rounds}"
            ));
        }
        if let Some(g) = games
            && !GAME_OPTIONS.contains(&g)
        {
            return Err(format!("a season has {GAME_OPTIONS:?} games, not {g}"));
        }
        let playoff_teams = playoff_teams.unwrap_or(Self::standard_playoff_teams(teams));
        if !PLAYOFF_OPTIONS.contains(&playoff_teams) || playoff_teams >= teams {
            return Err(format!(
                "a {teams}-team league's playoffs take {:?} teams, not {playoff_teams}",
                PLAYOFF_OPTIONS
                    .iter()
                    .filter(|&&n| n < teams)
                    .collect::<Vec<_>>()
            ));
        }
        let c = Self {
            teams,
            divisions: teams / 4,
            playoff_teams,
            draft_rounds: rounds,
            games,
        };
        c.validate()?;
        Ok(c)
    }

    pub fn division_size(&self) -> usize {
        self.teams / self.divisions
    }

    /// The standard season: a full round robin (teams − 1) plus a second
    /// meeting with each division rival.
    pub fn standard_games(&self) -> usize {
        (self.teams - 1) + (self.division_size() - 1)
    }

    pub fn regular_season_games(&self) -> usize {
        self.games.unwrap_or(self.standard_games())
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
        let c = LeagueConfig::custom(8, 9, Some(6), Some(2)).unwrap();
        assert_eq!((c.regular_season_games(), c.playoff_rounds()), (6, 1));
        assert!(
            LeagueConfig::custom(8, 9, None, Some(8)).is_err(),
            "all eight"
        );
        assert!(LeagueConfig::custom(12, 9, Some(13), None).is_err());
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
