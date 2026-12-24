//! League shape: teams, divisions, the season's length, the playoff
//! bracket and the draft's length. A new run picks a size from
//! `TEAM_OPTIONS` (divisions of 4), a season of `GAME_OPTIONS` games (or
//! the standard: everyone once, division rivals twice), a bracket of
//! `PLAYOFF_OPTIONS` teams ([`LeagueConfig::playoff_options`]; the standard
//! is 4, 8 from 16 teams) and a draft of `ROUND_OPTIONS` rounds
//! ([`LeagueConfig::custom`]). The schedule generator works for any even
//! team count split into equal-sized, even divisions.
//!
//! 32 teams play as the NFL does: two conferences of four divisions, 17
//! games, and 14 playoff teams, seven a conference, with the top seed of
//! each resting in the first round and the conference champions meeting in
//! the final. In general each conference plays its own bracket, and when a
//! conference's field isn't a power of two its best seeds get byes.

use serde::{Deserialize, Serialize};

/// League sizes a new run can pick.
pub const TEAM_OPTIONS: [usize; 4] = [8, 12, 16, 32];
/// Draft lengths a new run can pick (rounds).
pub const ROUND_OPTIONS: [usize; 5] = [4, 6, 9, 12, 15];
/// Season lengths a new run can pick (regular-season games), besides the
/// standard for its size.
pub const GAME_OPTIONS: [usize; 7] = [6, 8, 10, 12, 14, 17, 20];
/// Playoff brackets a new run can pick (teams; fewer than the league, and
/// 14 only with conferences: see [`LeagueConfig::playoff_options`]).
pub const PLAYOFF_OPTIONS: [usize; 4] = [2, 4, 8, 14];
/// From this many teams the league splits into two conferences.
const CONFERENCE_TEAMS: usize = 32;
/// Its standard season and bracket (the NFL's).
const CONFERENCE_GAMES: usize = 17;
const CONFERENCE_PLAYOFFS: usize = 14;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeagueConfig {
    pub teams: usize,
    pub divisions: usize,
    /// Conferences the divisions split into, in order: 1 (none) or 2.
    #[serde(default = "one")]
    pub conferences: usize,
    /// Teams that make the playoff bracket (single elimination, by seed),
    /// the same number from each conference.
    pub playoff_teams: usize,
    /// Rounds in the draft.
    #[serde(default = "standard_rounds")]
    pub draft_rounds: usize,
    /// Regular-season games; `None` is the standard length
    /// ([`LeagueConfig::standard_games`]).
    #[serde(default)]
    pub games: Option<usize>,
    /// Teams start with nobody: the players of their base rosters go in the
    /// draft pool, and the draft runs long enough to fill the rosters
    /// ([`LeagueConfig::total_rounds`]).
    #[serde(default)]
    pub empty_rosters: bool,
}

fn one() -> usize {
    1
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
            conferences: 1,
            playoff_teams: 4,
            draft_rounds: crate::draft::ROUNDS,
            games: None,
            empty_rosters: false,
        }
    }

    /// `teams` (one of `TEAM_OPTIONS`) in divisions of 4, with a
    /// `rounds`-round draft (one of `ROUND_OPTIONS`).
    pub fn sized(teams: usize, rounds: usize) -> Result<Self, String> {
        Self::custom(teams, rounds, None, None)
    }

    /// The standard bracket for a league of `teams`.
    pub fn standard_playoff_teams(teams: usize) -> usize {
        match teams {
            CONFERENCE_TEAMS.. => CONFERENCE_PLAYOFFS,
            16.. => 8,
            _ => 4,
        }
    }

    /// The brackets a league of `teams` can pick.
    pub fn playoff_options(teams: usize) -> Vec<usize> {
        PLAYOFF_OPTIONS
            .into_iter()
            .filter(|&n| n < teams && (n.is_power_of_two() || teams >= CONFERENCE_TEAMS))
            .collect()
    }

    /// `sized`, with a season of `games` (one of `GAME_OPTIONS`, `None` for
    /// the standard) and a bracket of `playoff_teams` (one of
    /// `playoff_options(teams)`; `None` for the standard).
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
        let brackets = Self::playoff_options(teams);
        if !brackets.contains(&playoff_teams) {
            return Err(format!(
                "a {teams}-team league's playoffs take {brackets:?} teams, not {playoff_teams}"
            ));
        }
        let c = Self {
            teams,
            divisions: teams / 4,
            conferences: if teams >= CONFERENCE_TEAMS { 2 } else { 1 },
            playoff_teams,
            draft_rounds: rounds,
            games,
            empty_rosters: false,
        };
        c.validate()?;
        Ok(c)
    }

    /// The draft's rounds: `draft_rounds`, after a base roster's worth when
    /// teams start empty.
    pub fn total_rounds(&self) -> usize {
        let base = if self.empty_rosters {
            crate::team::BASE_SIZE
        } else {
            0
        };
        base + self.draft_rounds
    }

    pub fn division_size(&self) -> usize {
        self.teams / self.divisions
    }

    /// The standard season: a full round robin (teams − 1) plus a second
    /// meeting with each division rival; with conferences, the NFL's 17.
    pub fn standard_games(&self) -> usize {
        if self.conferences > 1 {
            return CONFERENCE_GAMES;
        }
        (self.teams - 1) + (self.division_size() - 1)
    }

    pub fn regular_season_games(&self) -> usize {
        self.games.unwrap_or(self.standard_games())
    }

    /// The conference division `d` is in.
    pub fn conference_of(&self, d: usize) -> usize {
        d * self.conferences / self.divisions
    }

    /// Playoff teams from each conference.
    pub fn conference_seeds(&self) -> usize {
        self.playoff_teams / self.conferences
    }

    /// How many of `alive` teams in one conference's bracket sit the round
    /// out: the best seeds, enough that the next round is a power of two.
    pub fn byes(alive: usize) -> usize {
        alive.next_power_of_two() - alive
    }

    /// The games of each playoff round, first to last.
    pub fn playoff_games(&self) -> Vec<usize> {
        let mut games = Vec::new();
        let mut alive = self.conference_seeds();
        while alive > 1 {
            let n = (alive - Self::byes(alive)) / 2;
            games.push(n * self.conferences);
            alive -= n;
        }
        // Then the conference champions meet.
        if self.conferences > 1 {
            games.push(self.conferences / 2);
        }
        games
    }

    pub fn playoff_rounds(&self) -> usize {
        self.playoff_games().len()
    }

    /// A playoff round's name, counting back from the final: "Final",
    /// "Semifinals", "Quarterfinals" ("Conference Championships",
    /// "Divisional Round", "Wild Card Round" with conferences), or
    /// "Round n".
    pub fn round_label(&self, round: usize) -> String {
        let conferences = self.conferences > 1;
        match self.playoff_rounds().saturating_sub(round) {
            1 => "Final".into(),
            2 if conferences => "Conference Championships".into(),
            3 if conferences => "Divisional Round".into(),
            4 if conferences => "Wild Card Round".into(),
            2 => "Semifinals".into(),
            3 => "Quarterfinals".into(),
            _ => format!("Round {}", round + 1),
        }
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
        if !matches!(self.conferences, 1 | 2) || !self.divisions.is_multiple_of(self.conferences) {
            return Err("divisions must split evenly into one or two conferences".into());
        }
        if self.playoff_teams < 2
            || self.playoff_teams > self.teams
            || !self.playoff_teams.is_multiple_of(self.conferences)
        {
            return Err("each conference sends the same number of teams to the playoffs".into());
        }
        if self.regular_season_games() < 2 * (self.division_size() - 1) {
            return Err("a season must have room to play each division rival twice".into());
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
        assert!(
            LeagueConfig::custom(16, 9, None, Some(14)).is_err(),
            "14 needs conferences"
        );
    }

    #[test]
    fn thirty_two_teams_are_shaped_like_the_nfl() {
        let c = LeagueConfig::sized(32, 9).unwrap();
        assert_eq!((c.divisions, c.conferences, c.division_size()), (8, 2, 4));
        assert_eq!((c.regular_season_games(), c.playoff_teams), (17, 14));
        assert_eq!(c.playoff_games(), [6, 4, 2, 1]);
        assert_eq!(c.round_label(0), "Wild Card Round");
        assert_eq!(c.round_label(3), "Final");
        let of: Vec<usize> = (0..8).map(|d| c.conference_of(d)).collect();
        assert_eq!(of, [0, 0, 0, 0, 1, 1, 1, 1]);
        for n in LeagueConfig::playoff_options(32) {
            let c = LeagueConfig::custom(32, 9, None, Some(n)).unwrap();
            assert_eq!(c.playoff_games().iter().sum::<usize>(), n - 1, "{n} teams");
        }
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
