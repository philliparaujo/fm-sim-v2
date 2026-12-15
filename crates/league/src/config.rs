//! League shape. Only the Standard preset ships, but the generator works for any
//! even team count split into equal-sized, even divisions.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeagueConfig {
    pub teams: usize,
    pub divisions: usize,
    /// Teams that make the playoff bracket (single elimination, by seed).
    pub playoff_teams: usize,
}

impl LeagueConfig {
    /// 12 teams in 3 divisions of 4; 4-team playoff.
    pub const fn standard() -> Self {
        Self {
            teams: 12,
            divisions: 3,
            playoff_teams: 4,
        }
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
    fn standard_preset_shape() {
        let c = LeagueConfig::standard();
        c.validate().unwrap();
        assert_eq!(c.division_size(), 4);
        assert_eq!(c.regular_season_games(), 14);
        assert_eq!(c.playoff_rounds(), 2);
    }
}
