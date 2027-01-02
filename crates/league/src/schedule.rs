//! Regular-season schedule, for any shape [`LeagueConfig`] allows. Every
//! team plays once a week.
//!
//! When the divisions are all of one size and the season has room for every
//! rival ([`tidy`]), each division rival is met equally often, and more often
//! than anyone else ([`division_meetings`]):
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
//! Any other shape (divisions of 4 and 6 together, one division, a season
//! too short for the above) is paired up week by week ([`fitted_weeks`]):
//! each week's pairings are the ones that even out who has met whom, with
//! rivals due `RIVAL` times as many meetings as others, and teams of the
//! other conference a little fewer (`ACROSS`). The week with the most division games
//! goes last.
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

/// [`fitted_weeks`]: meetings due with a division rival and with a team from
/// the other conference, against 1 for the rest. Rivals meet twice before
/// anyone else need meet once. Those outside the division vary by up to
/// `LUCK` either way, so who gets left out of a short season is chance, and
/// some opponents come from the other conference.
const RIVAL: f32 = 2.5;
const ACROSS: f32 = 0.85;
const LUCK: f32 = 0.2;
/// Fresh starts it makes at each week, keeping the best pairings.
const TRIES: usize = 12;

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
    let mut from = order.iter().copied();
    let divisions: Vec<Vec<usize>> = config
        .division_sizes()
        .into_iter()
        .map(|n| from.by_ref().take(n).collect())
        .collect();
    let weeks = match tidy(config) {
        Some(size) => tidy_weeks(config, size, &divisions, rng),
        None => fitted_weeks(config, &divisions, rng),
    };
    let games = home_and_away(config.teams, &weeks);
    Schedule { divisions, games }
}

/// The division size, when the league takes the regular schedule: even
/// divisions that pair up, and room to meet every rival.
fn tidy(config: &LeagueConfig) -> Option<usize> {
    let size = config.even_divisions()?;
    let pairs_up = config.conferences == 1 || (config.divisions / 2).is_multiple_of(2);
    (config.divisions > 1 && pairs_up && config.regular_season_games() >= size - 1).then_some(size)
}

/// Whole weeks of division games and of paired divisions (see the module
/// header).
fn tidy_weeks(
    config: &LeagueConfig,
    size: usize,
    divisions: &[Vec<usize>],
    rng: &mut Pcg32,
) -> Vec<Vec<(usize, usize)>> {
    // The division weeks: each round robin's rounds, over and over.
    let total = config.regular_season_games();
    let rounds: Vec<_> = divisions.iter().map(|d| round_robin(d)).collect();
    let per_cycle = size - 1;
    let inside = per_cycle * division_meetings(size, config);
    let mut division_weeks = (0..inside).map(|k| -> Vec<(usize, usize)> {
        rounds
            .iter()
            .flat_map(|d| d[k % per_cycle].iter().copied())
            .collect()
    });
    // The rest: as many crossover rounds as needed, in a random order that
    // repeats if it must (so repeats are as far apart as they can be).
    let mut crossover = crossover_rounds(config, size, divisions);
    crossover.truncate(total - inside);
    shuffle(&mut crossover, rng);
    let mut crossover = crossover.into_iter().cycle();
    let mut played = 0;
    (0..total)
        .map(|week| {
            // Division weeks evenly through the season, the last one last.
            let round = if (played + 1) * total <= (week + 1) * inside {
                played += 1;
                division_weeks.next()
            } else {
                crossover.next()
            };
            round.expect("weeks are counted")
        })
        .collect()
}

/// Weeks paired up one at a time, for shapes the regular schedule doesn't
/// fit (see the module header). Each starts from a random pairing and swaps
/// partners between two games while that evens the meetings out.
fn fitted_weeks(
    config: &LeagueConfig,
    divisions: &[Vec<usize>],
    rng: &mut Pcg32,
) -> Vec<Vec<(usize, usize)>> {
    let n = config.teams;
    let mut division = vec![0; n];
    for (d, teams) in divisions.iter().enumerate() {
        for &t in teams {
            division[t] = d;
        }
    }
    let due = |a: usize, b: usize| {
        let (x, y) = (division[a], division[b]);
        if x == y {
            RIVAL
        } else if config.conference_of(x) != config.conference_of(y) {
            ACROSS
        } else {
            1.0
        }
    };
    let mut share = vec![vec![0.0f32; n]; n];
    for a in 0..n {
        for b in a + 1..n {
            let luck = if division[a] == division[b] {
                1.0
            } else {
                rng.range(1.0 - LUCK, 1.0 + LUCK)
            };
            share[a][b] = due(a, b) * luck;
            share[b][a] = share[a][b];
        }
    }
    let mut met = vec![vec![0.0f32; n]; n];
    let mut weeks = Vec::new();
    for _ in 0..config.regular_season_games() {
        // What one more meeting of a pair costs: the more often they've met
        // for what they're due, the more.
        let cost = |a: usize, b: usize| {
            let x = (met[a][b] + 1.0) / share[a][b];
            x * x * x
        };
        let mut best: Option<(f32, Vec<(usize, usize)>)> = None;
        for _ in 0..TRIES {
            let mut order: Vec<usize> = (0..n).collect();
            shuffle(&mut order, rng);
            let mut pairs: Vec<(usize, usize)> = order.chunks(2).map(|p| (p[0], p[1])).collect();
            let mut better = true;
            while better {
                better = false;
                for i in 0..pairs.len() {
                    for j in i + 1..pairs.len() {
                        let ((a, b), (c, d)) = (pairs[i], pairs[j]);
                        let now = cost(a, b) + cost(c, d);
                        for (p, q) in [((a, c), (b, d)), ((a, d), (b, c))] {
                            if cost(p.0, p.1) + cost(q.0, q.1) < now - 1e-4 {
                                (pairs[i], pairs[j]) = (p, q);
                                better = true;
                                break;
                            }
                        }
                    }
                }
            }
            let total: f32 = pairs.iter().map(|&(a, b)| cost(a, b)).sum();
            if best.as_ref().is_none_or(|(x, _)| total < x - 1e-4) {
                best = Some((total, pairs));
            }
        }
        let (_, pairs) = best.expect("tried");
        for &(a, b) in &pairs {
            met[a][b] += 1.0;
            met[b][a] += 1.0;
        }
        weeks.push(pairs);
    }
    shuffle(&mut weeks, rng);
    let rivalries = |w: &Vec<(usize, usize)>| {
        w.iter()
            .filter(|&&(a, b)| division[a] == division[b])
            .count()
    };
    if let Some(k) = (0..weeks.len()).max_by_key(|&k| rivalries(&weeks[k])) {
        let last = weeks.len() - 1;
        weeks.swap(k, last);
    }
    weeks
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

/// How many times each pair of division rivals meets, in divisions of
/// `size`: the fewest (at least twice, if the season has room) that leaves
/// nobody outside the division met as often, when the other games are spread
/// evenly over everyone else.
fn division_meetings(size: usize, config: &LeagueConfig) -> usize {
    let rivals = size - 1;
    let others = config.teams - size;
    let games = config.regular_season_games();
    let most = games / rivals;
    (2..=most)
        .find(|d| (games - rivals * d).div_ceil(others.max(1)) < *d)
        .unwrap_or(most)
}

/// Every week of games between divisions, each pair of teams from
/// different divisions once, in the order a short season takes them (see
/// the module header).
fn crossover_rounds(
    config: &LeagueConfig,
    size: usize,
    divisions: &[Vec<usize>],
) -> Vec<Vec<(usize, usize)>> {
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
    use crate::config::GAMES;

    /// Every league size and season length a new run can pick.
    fn shapes() -> impl Iterator<Item = LeagueConfig> {
        LeagueConfig::team_options().into_iter().flat_map(|teams| {
            GAMES
                .map(Some)
                .chain([None])
                .map(move |games| LeagueConfig::custom(teams, 9, games, None).unwrap())
        })
    }

    #[test]
    fn every_team_gets_its_share_of_home_games() {
        for c in shapes() {
            for seed in 0..3 {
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
            let Some(size) = tidy(&c) else { continue };
            for seed in 0..3 {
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
                let d = division_meetings(size, &c);
                // There's only room to meet twice from two round robins.
                assert!(d >= (games / (size - 1)).min(2), "{what}");
                for div in &s.divisions {
                    for &a in div {
                        assert_eq!(meetings[a].iter().sum::<usize>(), games, "{what}");
                        for b in (0..c.teams).filter(|&b| b != a) {
                            if div.contains(&b) {
                                assert_eq!(meetings[a][b], d, "{what}: rivals {a} and {b}");
                                assert!(hosted[a][b].abs_diff(hosted[b][a]) <= 1, "{what}");
                            } else {
                                assert!(meetings[a][b] < d.max(2), "{what}: {a} and {b}");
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
    fn uneven_leagues_meet_evenly_and_rivals_about_twice_as_often() {
        for c in shapes().filter(|c| tidy(c).is_none()) {
            let s = generate(&c, &mut Pcg32::new(2, 1));
            let what = format!("{} teams, {} games", c.teams, s.weeks());
            let mut meetings = vec![vec![0usize; c.teams]; c.teams];
            for g in &s.games {
                meetings[g.home][g.away] += 1;
                meetings[g.away][g.home] += 1;
            }
            let of = |t: usize| s.divisions.iter().position(|d| d.contains(&t)).unwrap();
            let (mut rivals, mut others) = (Vec::new(), Vec::new());
            for (a, row) in meetings.iter().enumerate() {
                for (b, &n) in row.iter().enumerate().skip(a + 1) {
                    if of(a) == of(b) {
                        rivals.push(n);
                    } else {
                        others.push(n);
                    }
                }
            }
            let mean = |v: &[usize]| v.iter().sum::<usize>() as f32 / v.len().max(1) as f32;
            let spread = |v: &[usize]| v.iter().max().map_or(0, |hi| hi - v.iter().min().unwrap());
            for d in &s.divisions {
                let inside: Vec<usize> = d
                    .iter()
                    .flat_map(|&a| d.iter().filter(move |&&b| b > a).map(move |&b| (a, b)))
                    .map(|(a, b)| meetings[a][b])
                    .collect();
                assert!(spread(&inside) <= 2, "{what}: rivals meet {inside:?}");
            }
            assert!(spread(&others) <= 2, "{what}: others meet {others:?}");
            if c.conferences == 2 && s.weeks() == 17 {
                let conference = |t: usize| c.conference_of(of(t));
                let across = s
                    .games
                    .iter()
                    .filter(|g| conference(g.home) != conference(g.away))
                    .count() as f32;
                let each = 2.0 * across / c.teams as f32;
                assert!((1.5..7.0).contains(&each), "{what}: {each:.1} across");
            }
            if !others.is_empty() {
                let ratio = mean(&rivals) / mean(&others).max(0.1);
                assert!(ratio > 1.4, "{what}: rivals {ratio:.2} times as often");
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
