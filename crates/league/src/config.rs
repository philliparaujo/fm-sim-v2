//! League shape: teams, divisions, the season's length, the playoff
//! bracket and the draft's length. A new run picks any even number of teams
//! in `TEAMS`, and everything else follows from it unless it's picked too
//! ([`LeagueConfig::custom`]): a season of any length in `GAMES` (the
//! standard is everyone once and division rivals twice, and 17 games from
//! 18 teams), a bracket of any size ([`LeagueConfig::playoff_options`]) and a
//! draft of any length in `ROUNDS`.
//!
//! Divisions have 4 teams, and the first few 6 when the teams don't divide
//! ([`LeagueConfig::division_sizes`]): 14 teams are divisions of 6, 4 and 4.
//!
//! 32 teams play as the NFL does: two conferences of four divisions, 17
//! games, and 14 playoff teams, seven a conference, with the top seed of
//! each resting in the first round and the conference champions meeting in
//! the final. Bigger leagues keep the eight divisions. In general each
//! conference plays its own bracket, and when a field isn't a power of two
//! its best seeds get byes.

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

/// League sizes a new run can pick (even numbers; there are colors for 40).
pub const TEAMS: RangeInclusive<usize> = 4..=40;
/// Draft lengths a new run can pick (rounds).
pub const ROUNDS: RangeInclusive<usize> = 1..=20;
/// Season lengths a new run can pick (regular-season games).
pub const GAMES: RangeInclusive<usize> = 4..=30;
/// From this many teams the league splits into two conferences.
const CONFERENCE_TEAMS: usize = 32;
/// Its standard bracket (the NFL's) and divisions.
const CONFERENCE_PLAYOFFS: usize = 14;
const CONFERENCE_DIVISIONS: usize = 8;
/// From `LONG_SEASON` teams, playing everyone once is too long: the
/// standard is the NFL's 17 games.
const LONG_SEASON: usize = 18;
const LONG_SEASON_GAMES: usize = 17;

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

    /// The sizes a new run can pick.
    pub fn team_options() -> Vec<usize> {
        TEAMS.step_by(2).collect()
    }

    /// `teams` (one of `team_options`), with a `rounds`-round draft and the
    /// standard season and bracket.
    pub fn sized(teams: usize, rounds: usize) -> Result<Self, String> {
        Self::custom(teams, rounds, None, None)
    }

    /// The standard bracket for a league of `teams`.
    pub fn standard_playoff_teams(teams: usize) -> usize {
        match teams {
            CONFERENCE_TEAMS.. => CONFERENCE_PLAYOFFS,
            24.. => 12,
            16.. => 8,
            8.. => 4,
            _ => 2,
        }
    }

    /// The brackets a league of `teams` can pick: any number short of
    /// everyone, the same from each conference.
    pub fn playoff_options(teams: usize) -> Vec<usize> {
        let per = Self::conferences_for(teams);
        (2..teams).filter(|n| n.is_multiple_of(per)).collect()
    }

    fn conferences_for(teams: usize) -> usize {
        if teams >= CONFERENCE_TEAMS { 2 } else { 1 }
    }

    /// `sized`, with a season of `games` (in `GAMES`, `None` for the
    /// standard) and a bracket of `playoff_teams` (one of
    /// `playoff_options(teams)`; `None` for the standard).
    pub fn custom(
        teams: usize,
        rounds: usize,
        games: Option<usize>,
        playoff_teams: Option<usize>,
    ) -> Result<Self, String> {
        if !TEAMS.contains(&teams) || !teams.is_multiple_of(2) {
            return Err(format!(
                "a league has an even number of teams from {} to {}, not {teams}",
                TEAMS.start(),
                TEAMS.end()
            ));
        }
        if !ROUNDS.contains(&rounds) {
            return Err(format!(
                "a draft has {} to {} rounds, not {rounds}",
                ROUNDS.start(),
                ROUNDS.end()
            ));
        }
        if let Some(g) = games
            && !GAMES.contains(&g)
        {
            return Err(format!(
                "a season has {} to {} games, not {g}",
                GAMES.start(),
                GAMES.end()
            ));
        }
        let playoff_teams = playoff_teams.unwrap_or(Self::standard_playoff_teams(teams));
        if !Self::playoff_options(teams).contains(&playoff_teams) {
            return Err(format!(
                "{playoff_teams} teams can't make the playoffs of a {teams}-team league"
            ));
        }
        let conferences = Self::conferences_for(teams);
        let c = Self {
            teams,
            divisions: if conferences > 1 {
                CONFERENCE_DIVISIONS
            } else {
                teams / 4
            },
            conferences,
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

    /// How many teams each division has, in order: as even as they can be
    /// with an even number in each, the bigger ones spread over the
    /// conferences.
    pub fn division_sizes(&self) -> Vec<usize> {
        let size = self.teams / self.divisions / 2 * 2;
        let bigger = (self.teams - size * self.divisions) / 2;
        let per = self.divisions / self.conferences;
        (0..self.divisions)
            .map(|d| {
                // Its place when the conferences take turns.
                let turn = d % per * self.conferences + d / per;
                size + if turn < bigger { 2 } else { 0 }
            })
            .collect()
    }

    /// The size every division has, when it's the same.
    pub fn even_divisions(&self) -> Option<usize> {
        let sizes = self.division_sizes();
        sizes.iter().all(|&n| n == sizes[0]).then_some(sizes[0])
    }

    /// The standard season: a full round robin (teams − 1) plus a second
    /// meeting with each of three division rivals; 17 games in a big league.
    pub fn standard_games(&self) -> usize {
        if self.teams >= LONG_SEASON {
            return LONG_SEASON_GAMES;
        }
        (self.teams - 1) + 3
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
        if self.divisions == 0 || self.teams < 2 * self.divisions {
            return Err("a division has at least two teams".into());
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
        if self.regular_season_games() == 0 {
            return Err("a season has games".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_size_is_valid() {
        for teams in LeagueConfig::team_options() {
            for rounds in ROUNDS {
                let c = LeagueConfig::sized(teams, rounds).unwrap();
                let sizes = c.division_sizes();
                assert_eq!(sizes.iter().sum::<usize>(), teams);
                assert!(
                    sizes.iter().all(|n| [4, 6].contains(n)),
                    "{teams}: {sizes:?}"
                );
                assert!(GAMES.contains(&c.standard_games()));
            }
            for n in LeagueConfig::playoff_options(teams) {
                let c = LeagueConfig::custom(teams, 9, None, Some(n)).unwrap();
                assert_eq!(
                    c.playoff_games().iter().sum::<usize>(),
                    n - 1,
                    "{n} of {teams}"
                );
            }
        }
        assert_eq!(
            LeagueConfig::sized(12, 9).unwrap(),
            LeagueConfig::standard()
        );
        assert!(LeagueConfig::sized(11, 9).is_err());
        assert!(LeagueConfig::sized(42, 9).is_err());
        assert!(LeagueConfig::sized(12, 0).is_err());
        let c = LeagueConfig::custom(8, 9, Some(6), Some(2)).unwrap();
        assert_eq!((c.regular_season_games(), c.playoff_rounds()), (6, 1));
        assert!(
            LeagueConfig::custom(8, 9, None, Some(8)).is_err(),
            "all eight"
        );
        assert!(LeagueConfig::custom(12, 9, Some(3), None).is_err());
        assert_eq!(LeagueConfig::sized(16, 9).unwrap().playoff_rounds(), 3);
        assert!(
            LeagueConfig::custom(32, 9, None, Some(13)).is_err(),
            "the same from each conference"
        );
    }

    #[test]
    fn leagues_that_do_not_divide_by_four_have_a_few_bigger_divisions() {
        let sizes = |n| LeagueConfig::sized(n, 9).unwrap().division_sizes();
        assert_eq!(sizes(6), [6]);
        assert_eq!(sizes(14), [6, 4, 4]);
        assert_eq!(sizes(20), [4; 5]);
        assert_eq!(sizes(34), [6, 4, 4, 4, 4, 4, 4, 4]);
        assert_eq!(sizes(36), [6, 4, 4, 4, 6, 4, 4, 4]);
        // Seven of ten: the first seed rests, then two and two.
        let c = LeagueConfig::custom(10, 9, None, Some(7)).unwrap();
        assert_eq!(c.playoff_games(), [3, 2, 1]);
    }

    #[test]
    fn thirty_two_teams_are_shaped_like_the_nfl() {
        let c = LeagueConfig::sized(32, 9).unwrap();
        assert_eq!(
            (c.divisions, c.conferences, c.even_divisions()),
            (8, 2, Some(4))
        );
        assert_eq!((c.regular_season_games(), c.playoff_teams), (17, 14));
        assert_eq!(c.playoff_games(), [6, 4, 2, 1]);
        assert_eq!(c.round_label(0), "Wild Card Round");
        assert_eq!(c.round_label(3), "Final");
        let of: Vec<usize> = (0..8).map(|d| c.conference_of(d)).collect();
        assert_eq!(of, [0, 0, 0, 0, 1, 1, 1, 1]);
    }

    #[test]
    fn standard_preset_shape() {
        let c = LeagueConfig::standard();
        c.validate().unwrap();
        assert_eq!(c.even_divisions(), Some(4));
        assert_eq!(c.regular_season_games(), 14);
        assert_eq!(c.playoff_rounds(), 2);
    }
}
