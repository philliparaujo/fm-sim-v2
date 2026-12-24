//! Regular-season schedule. Every team plays once a week, and at every
//! season length each division rival is met equally often, at least twice,
//! and more often than anyone else ([`division_meetings`]).
//!
//! - Division games: that many round robins inside each division. They are
//!   spread over the season, the last of them in the final week.
//! - The other weeks ([`crossover_rounds`]) pair whole divisions, so rivals
//!   share opponents: each week of a pairing matches the two divisions'
//!   teams up differently, and four weeks (for divisions of 4) play it
//!   out. With an odd number of divisions half-divisions pair up instead.
//!   With conferences the order is the NFL's: all of one division from the
//!   conference and one from the other, then a game against each of the
//!   conference's other divisions and one more across, so a 17-game season
//!   is 6 + 4 + 4 + 2 + 1. A season longer than the list goes round again.
//!
//! Team order is shuffled from the run seed, so divisions and matchups
//! differ every run.
//!
//! Home field ([`home_and_away`]): teams that meet more than once take
//! turns hosting, so rivals trade home games, and the pairs that meet an
//! odd number of times are split so that every team's home and away games
//! are within one of each other.

use std::collections::{BTreeMap, HashMap};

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

    // The division weeks: each round robin's rounds, over and over.
    let total = config.regular_season_games();
    let rounds: Vec<_> = divisions.iter().map(|d| round_robin(d)).collect();
    let per_cycle = config.division_size() - 1;
    let inside = per_cycle * division_meetings(config);
    let mut division_weeks = (0..inside).map(|k| -> Vec<(usize, usize)> {
        rounds
            .iter()
            .flat_map(|d| d[k % per_cycle].iter().copied())
            .collect()
    });
    // The rest: as many crossover rounds as needed, in a random order that
    // repeats if it must (so repeats are as far apart as they can be).
    let mut crossover = crossover_rounds(config, &divisions);
    crossover.truncate(total - inside);
    shuffle(&mut crossover, rng);
    let mut crossover = crossover.into_iter().cycle();
    let mut played = 0;
    let mut weeks = Vec::with_capacity(total);
    for week in 0..total {
        // Division weeks evenly through the season, the last one last.
        let round = if (played + 1) * total <= (week + 1) * inside {
            played += 1;
            division_weeks.next()
        } else {
            crossover.next()
        };
        weeks.push(round.expect("weeks are counted"));
    }
    let games = home_and_away(config.teams, &weeks);
    Schedule { divisions, games }
}

/// Who hosts each week's pairings: see the module header.
fn home_and_away(teams: usize, weeks: &[Vec<(usize, usize)>]) -> Vec<Game> {
    let key = |a: usize, b: usize| (a.min(b), a.max(b));
    let mut meetings: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for &(a, b) in weeks.iter().flatten() {
        *meetings.entry(key(a, b)).or_default() += 1;
    }
    // Pairs that meet an odd number of times: one of them hosts one more.
    let mut odd: Vec<Vec<usize>> = vec![Vec::new(); teams];
    for (&(a, b), _) in meetings.iter().filter(|(_, n)| !n.is_multiple_of(2)) {
        odd[a].push(b);
        odd[b].push(a);
    }
    // Walk those pairs in trails, each team hosting the next one along: a
    // team in the middle of a trail hosts one and visits one. Starting with
    // the teams that have an odd number left, only a trail's ends are one
    // off, and each team ends at most one trail.
    let mut next_host: HashMap<(usize, usize), usize> = HashMap::new();
    for odd_ends in [true, false] {
        for start in 0..teams {
            if odd_ends && odd[start].len().is_multiple_of(2) {
                continue;
            }
            let mut at = start;
            while let Some(to) = odd[at].pop() {
                odd[to].retain(|&t| t != at);
                next_host.insert(key(at, to), at);
                at = to;
            }
        }
    }
    let mut homes = vec![0usize; teams];
    let mut games = Vec::new();
    for (week, round) in weeks.iter().enumerate() {
        for &(a, b) in round {
            // The rest take turns, the first at whoever has hosted less.
            let fewer = if homes[a] <= homes[b] { a } else { b };
            let home = *next_host.get(&key(a, b)).unwrap_or(&fewer);
            let away = a + b - home;
            next_host.insert(key(a, b), away);
            homes[home] += 1;
            games.push(Game { week, home, away });
        }
    }
    games
}

/// How many times each pair of division rivals meets: the fewest (at least
/// twice) that leaves nobody outside the division met as often, when the
/// other games are spread evenly over everyone else.
pub fn division_meetings(config: &LeagueConfig) -> usize {
    let rivals = config.division_size() - 1;
    let others = config.teams - config.division_size();
    let games = config.regular_season_games();
    let most = games / rivals;
    (2..=most)
        .find(|d| (games - rivals * d).div_ceil(others.max(1)) < *d)
        .unwrap_or(most)
}

/// Every week of games between divisions, each pair of teams from
/// different divisions once, in the order a short season takes them (see
/// the module header).
fn crossover_rounds(config: &LeagueConfig, divisions: &[Vec<usize>]) -> Vec<Vec<(usize, usize)>> {
    let size = config.division_size();
    // Week `r` of a pairing: each team meets the one `r` places along.
    let week = |blocks: &[(&[usize], &[usize])], r: usize| -> Vec<(usize, usize)> {
        blocks
            .iter()
            .flat_map(|(x, y)| (0..x.len()).map(move |i| (x[i], y[(i + r) % y.len()])))
            .collect()
    };
    let n = divisions.len();
    if !n.is_multiple_of(2) {
        // Pair half-divisions: 2n of them, in a round robin whose first
        // round (each division's own halves) is left out.
        let halves: Vec<&[usize]> = divisions
            .iter()
            .map(|d| &d[..size / 2])
            .chain(divisions.iter().rev().map(|d| &d[size / 2..]))
            .collect();
        let ids: Vec<usize> = (0..halves.len()).collect();
        return round_robin(&ids)
            .iter()
            .skip(1)
            .flat_map(|round| {
                let blocks: Vec<_> = round.iter().map(|&(a, b)| (halves[a], halves[b])).collect();
                (0..size / 2).map(move |r| week(&blocks, r))
            })
            .collect();
    }
    let blocks = |pairs: &[(usize, usize)]| -> Vec<(&[usize], &[usize])> {
        pairs
            .iter()
            .map(|&(a, b)| (&divisions[a][..], &divisions[b][..]))
            .collect()
    };
    if config.conferences == 1 {
        let ids: Vec<usize> = (0..n).collect();
        return round_robin(&ids)
            .iter()
            .flat_map(|round| (0..size).map(|r| week(&blocks(round), r)))
            .collect();
    }
    let half = n / 2;
    let ids: Vec<usize> = (0..half).collect();
    let within: Vec<_> = round_robin(&ids)
        .iter()
        .map(|round| {
            let other = round.iter().map(|&(a, b)| (a + half, b + half));
            blocks(&round.iter().copied().chain(other).collect::<Vec<_>>())
        })
        .collect();
    let across: Vec<_> = (0..half)
        .map(|s| {
            let pairs: Vec<_> = (0..half).map(|a| (a, half + (a + s) % half)).collect();
            blocks(&pairs)
        })
        .collect();
    let all = |b: &[(&[usize], &[usize])]| (0..size).map(|r| week(b, r)).collect::<Vec<_>>();
    let mut out = all(&within[0]);
    out.extend(all(&across[0]));
    // One game against each of the other divisions of the conference, and
    // one more across; then the rest of those pairings.
    let rest: Vec<_> = within[1..].iter().chain(&across[1..]).collect();
    for r in 0..size {
        out.extend(rest.iter().map(|b| week(b, r)));
    }
    out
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
    use crate::config::{GAME_OPTIONS, TEAM_OPTIONS};

    /// Every league size and season length a new run can pick.
    fn shapes() -> impl Iterator<Item = LeagueConfig> {
        TEAM_OPTIONS.into_iter().flat_map(|teams| {
            GAME_OPTIONS
                .into_iter()
                .map(Some)
                .chain([None])
                .map(move |games| LeagueConfig::custom(teams, 9, games, None).unwrap())
        })
    }

    #[test]
    fn every_team_gets_its_share_of_home_games() {
        for c in shapes() {
            for seed in 0..20 {
                let s = generate(&c, &mut Pcg32::new(seed, 1));
                for t in 0..c.teams {
                    let home = s.games.iter().filter(|g| g.home == t).count() as i64;
                    let away = s.games.iter().filter(|g| g.away == t).count() as i64;
                    assert!(
                        (home - away).abs() <= 1,
                        "{} teams, {} games, team {t}: {home} home, {away} away",
                        c.teams,
                        s.weeks()
                    );
                }
            }
        }
    }

    #[test]
    fn rivals_meet_equally_often_and_more_than_anyone_else() {
        for c in shapes() {
            for seed in 0..5 {
                let s = generate(&c, &mut Pcg32::new(seed, 1));
                let games = c.regular_season_games();
                let what = format!("{} teams, {games} games", c.teams);
                let mut meetings = vec![vec![0usize; c.teams]; c.teams];
                let mut hosted = meetings.clone();
                for g in &s.games {
                    meetings[g.home][g.away] += 1;
                    meetings[g.away][g.home] += 1;
                    hosted[g.home][g.away] += 1;
                }
                let d = division_meetings(&c);
                assert!(d >= 2, "{what}");
                for div in &s.divisions {
                    for &a in div {
                        assert_eq!(meetings[a].iter().sum::<usize>(), games, "{what}");
                        for b in (0..c.teams).filter(|&b| b != a) {
                            if div.contains(&b) {
                                assert_eq!(meetings[a][b], d, "{what}: rivals {a} and {b}");
                                assert!(hosted[a][b].abs_diff(hosted[b][a]) <= 1, "{what}");
                            } else {
                                assert!(meetings[a][b] < d, "{what}: {a} and {b}");
                            }
                        }
                    }
                }
                // The season ends on division games.
                assert!(
                    s.games_in_week(games - 1).all(|g| s
                        .divisions
                        .iter()
                        .any(|d| d.contains(&g.home) && d.contains(&g.away))),
                    "{what}"
                );
            }
        }
    }

    #[test]
    fn seventeen_games_in_conferences_split_like_the_nfl() {
        let c = LeagueConfig::sized(32, 9).unwrap();
        let s = generate(&c, &mut Pcg32::new(4, 1));
        let conference = |t: usize| {
            let d = s.divisions.iter().position(|d| d.contains(&t)).unwrap();
            c.conference_of(d)
        };
        for t in 0..32 {
            let across = s
                .games
                .iter()
                .filter(|g| g.home == t || g.away == t)
                .filter(|g| conference(g.home) != conference(g.away))
                .count();
            assert_eq!(across, 5, "team {t}: 12 in the conference, 5 outside");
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
        for c in shapes() {
            let s = generate(&c, &mut Pcg32::new(5, 1));
            assert_eq!(s.weeks(), c.regular_season_games());
            for week in 0..s.weeks() {
                let mut seen = vec![0u8; c.teams];
                for g in s.games_in_week(week) {
                    seen[g.home] += 1;
                    seen[g.away] += 1;
                }
                assert!(
                    seen.iter().all(|&n| n == 1),
                    "{} teams, week {week}",
                    c.teams
                );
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
