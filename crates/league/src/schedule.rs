//! Regular-season schedule: a full round robin (every pair meets once), then a
//! round robin inside each division (division rivals meet a second time),
//! and again from the top for a longer season, cut off at the league's
//! number of games. Every team plays exactly once per week. Team order is shuffled from the run
//! seed, so divisions and matchups differ every run.
//!
//! Home field: whichever team has had fewer home games; on a tie, a
//! rematch goes to the team that was away the last time, and a first
//! meeting alternates by week and pairing. So every team's home and away games
//! stay within one or two of each other.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use sim::rng::Pcg32;

use crate::config::LeagueConfig;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    pub week: usize,
    pub home: usize,
    pub away: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schedule {
    /// `divisions[d]` lists the team ids in division `d`.
    pub divisions: Vec<Vec<usize>>,
    pub games: Vec<Game>,
}

impl Schedule {
    pub fn weeks(&self) -> usize {
        self.games.iter().map(|g| g.week + 1).max().unwrap_or(0)
    }

    pub fn games_in_week(&self, week: usize) -> impl Iterator<Item = &Game> {
        self.games.iter().filter(move |g| g.week == week)
    }
}

/// Builds a season for teams `0..config.teams`. Panics if the config is invalid.
pub fn generate(config: &LeagueConfig, rng: &mut Pcg32) -> Schedule {
    config
        .validate()
        .unwrap_or_else(|e| panic!("invalid league config: {e}"));

    let mut order: Vec<usize> = (0..config.teams).collect();
    shuffle(&mut order, rng);
    let divisions: Vec<Vec<usize>> = order
        .chunks(config.division_size())
        .map(<[usize]>::to_vec)
        .collect();

    let mut games = Vec::new();
    let mut homes = vec![0usize; config.teams];
    let mut last_home: HashMap<(usize, usize), usize> = HashMap::new();
    let mut add = |week: usize, i: usize, a: usize, b: usize| {
        let pair = (a.min(b), a.max(b));
        let (home, away) = if homes[a] != homes[b] {
            if homes[a] < homes[b] { (a, b) } else { (b, a) }
        } else {
            match last_home.get(&pair) {
                Some(&h) if h == a => (b, a),
                Some(_) => (a, b),
                None if (week + i).is_multiple_of(2) => (a, b),
                None => (b, a),
            }
        };
        homes[home] += 1;
        last_home.insert(pair, home);
        games.push(Game { week, home, away });
    };

    let full = round_robin(&order);
    let division_rounds: Vec<_> = divisions.iter().map(|d| round_robin(d)).collect();
    // Each week's pairings: the full round robin's rounds, then the
    // divisions', over and over.
    let mut weeks: Vec<Vec<(usize, usize)>> = Vec::new();
    while weeks.len() < config.regular_season_games() {
        weeks.extend(full.iter().cloned());
        for r in 0..config.division_size() - 1 {
            weeks.push(
                division_rounds
                    .iter()
                    .flat_map(|d| d[r].iter().copied())
                    .collect(),
            );
        }
    }
    weeks.truncate(config.regular_season_games());
    for (week, round) in weeks.iter().enumerate() {
        for (i, &(a, b)) in round.iter().enumerate() {
            add(week, i, a, b);
        }
    }

    Schedule { divisions, games }
}

/// Circle-method round robin: `n − 1` rounds of `n / 2` pairings (n even).
fn round_robin(teams: &[usize]) -> Vec<Vec<(usize, usize)>> {
    let n = teams.len();
    let mut ring = teams.to_vec();
    let mut rounds = Vec::with_capacity(n - 1);
    for _ in 0..n - 1 {
        rounds.push((0..n / 2).map(|i| (ring[i], ring[n - 1 - i])).collect());
        // Keep the first team fixed; rotate the rest.
        ring[1..].rotate_right(1);
    }
    rounds
}

fn shuffle<T>(items: &mut [T], rng: &mut Pcg32) {
    for i in (1..items.len()).rev() {
        let j = rng.below(i as u32 + 1) as usize;
        items.swap(i, j);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_team_gets_its_share_of_home_games() {
        for (teams, games) in [(12, 14), (8, 10), (16, 17), (12, 6), (8, 20)] {
            let c = LeagueConfig::custom(teams, 9, Some(games), None).unwrap();
            for seed in 0..5 {
                let s = generate(&c, &mut Pcg32::new(seed, 1));
                for t in 0..teams {
                    let home = s.games.iter().filter(|g| g.home == t).count() as i64;
                    let away = s.games.iter().filter(|g| g.away == t).count() as i64;
                    assert!(
                        (home - away).abs() <= 2,
                        "{teams} teams, {games} games, team {t}: {home} home, {away} away"
                    );
                }
            }
        }
    }

    fn standard(seed: u64) -> Schedule {
        generate(&LeagueConfig::standard(), &mut Pcg32::new(seed, 1))
    }

    #[test]
    fn every_team_plays_once_per_week_for_fourteen_weeks() {
        let s = standard(3);
        assert_eq!(s.weeks(), 14);
        assert_eq!(s.games.len(), 84);
        for week in 0..s.weeks() {
            let mut seen = [0u8; 12];
            for g in s.games_in_week(week) {
                seen[g.home] += 1;
                seen[g.away] += 1;
            }
            assert!(seen.iter().all(|&n| n == 1), "week {week}: {seen:?}");
        }
    }

    #[test]
    fn any_season_length_plays_everyone_every_week() {
        for (teams, games) in [(8, 6), (8, 20), (16, 10), (12, 17)] {
            let c = LeagueConfig::custom(teams, 9, Some(games), None).unwrap();
            let s = generate(&c, &mut Pcg32::new(5, 1));
            assert_eq!(s.weeks(), games);
            for week in 0..games {
                let mut seen = vec![0u8; teams];
                for g in s.games_in_week(week) {
                    seen[g.home] += 1;
                    seen[g.away] += 1;
                }
                assert!(seen.iter().all(|&n| n == 1), "{teams} teams, week {week}");
            }
        }
    }

    #[test]
    fn rivals_meet_twice_and_everyone_else_once() {
        let s = standard(8);
        let division_of: HashMap<usize, usize> = s
            .divisions
            .iter()
            .enumerate()
            .flat_map(|(d, teams)| teams.iter().map(move |&t| (t, d)))
            .collect();
        let mut meetings: HashMap<(usize, usize), u32> = HashMap::new();
        for g in &s.games {
            *meetings
                .entry((g.home.min(g.away), g.home.max(g.away)))
                .or_default() += 1;
        }
        for a in 0..12 {
            for b in a + 1..12 {
                let expected = if division_of[&a] == division_of[&b] {
                    2
                } else {
                    1
                };
                assert_eq!(meetings[&(a, b)], expected, "teams {a} and {b}");
            }
        }
    }

    #[test]
    fn same_seed_same_schedule() {
        assert_eq!(standard(42).games, standard(42).games);
        assert_ne!(standard(42).games, standard(43).games);
    }
}
