//! Season stats, leaders, awards and percentiles (plan §6).
//!
//! - Season lines add up each game's [`PlayerLine`]s (box scores are kept
//!   per game in `season::GameResult`).
//! - Leaders: the top players in a [`Category`], with a minimum workload
//!   for rate stats.
//! - Awards ([`awards`]), regular season only:
//!   - MVP: the best `offense_score` (× `MVP_PASSER` for a quarterback: the
//!     real award almost always goes to a passer), plus `MVP_WIN` per team
//!     win.
//!   - Offensive Player of the Year: the best `offense_score` (the MVP too,
//!     when his is), × `OPOY_PASSER` for a quarterback, so about two in
//!     three go to a skill player (`harness awards`).
//!   - Defensive Player of the Year: the best `defense_score`, which counts
//!     what a defender gave up in coverage against what's usual for his
//!     position (`cover_saved`), so a corner nobody can throw at is in the
//!     running.
//!   - No rookie awards: every run starts with a draft, so most of the
//!     league's best players are rookies and the awards would repeat.
//!   - Each award names `RUNNERS_UP` runners-up, the next best by the same
//!     score.
//!   - All-League teams: the best at each starting slot (`ALL_LEAGUE`), then
//!     the next as many for a second and a third team. A league names one
//!     for about every dozen teams ([`all_league_teams`]), so a spot is as
//!     hard to earn at any size. Skill players and defenders
//!     by their scores, linemen by `block_score` (two tackles, two guards
//!     and a center, each among regulars: `REGULAR` of their team's
//!     snaps), kickers and punters by kicking numbers.
//! - Percentiles: where a player's rating sits among every generated
//!   player at his position (the league and the draft pool).
//! - Players of the week ([`week_score`]): `offense_score` for offensive
//!   players, `defense_score` for defenders, kickers by points.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sim::player_stats::PlayerLine;
use sim::players::Position;

use crate::player::{Player, label_of};
use crate::ratings::{Attr, Style};

const MVP_WIN: f32 = 8.0;
const MVP_PASSER: f32 = 1.5;
const OPOY_PASSER: f32 = 0.85;
const RUNNERS_UP: usize = 4;
const REGULAR: f32 = 0.5;
/// A league names an All-League team for every this many teams in it.
const TEAMS_PER_ALL_LEAGUE: f32 = 12.0;
const ALL_LEAGUE: [(Position, Option<Style>, usize); 13] = [
    (Position::Qb, None, 1),
    (Position::Rb, None, 1),
    (Position::Wr, None, 3),
    (Position::Te, None, 1),
    (Position::Ol, Some(Style::Tackle), 2),
    (Position::Ol, Some(Style::Guard), 2),
    (Position::Ol, Some(Style::Center), 1),
    (Position::Dl, None, 4),
    (Position::Lb, None, 3),
    (Position::Cb, None, 2),
    (Position::S, None, 2),
    (Position::K, None, 1),
    (Position::P, None, 1),
];

pub type SeasonStats = BTreeMap<u32, PlayerLine>;

pub fn add_game(season: &mut SeasonStats, lines: &[PlayerLine]) {
    for l in lines {
        season.entry(l.id).or_default().add(l);
        let s = season.get_mut(&l.id).expect("just added");
        s.id = l.id;
    }
}

/// Fantasy-style points per stat (PPR), for an offensive player's line:
/// (stat, points). The screens read these too (`wasm::pointsInfo`).
pub const OFFENSE_POINTS: [(&str, f32); 9] = [
    ("pass_yards", 0.04),
    ("pass_tds", 4.0),
    ("interceptions_thrown", -2.0),
    ("rush_yards", 0.1),
    ("rush_tds", 6.0),
    ("receiving_yards", 0.1),
    ("receiving_tds", 6.0),
    ("receptions", 0.5),
    ("fumbles_lost", -2.0),
];

/// A defender's points: splash plays over volume, and the yards he saved
/// in coverage (a shutdown corner isn't thrown at, so he makes few plays).
pub const DEFENSE_POINTS: [(&str, f32); 11] = [
    ("tackles", 1.0),
    ("tackles_for_loss", 1.0),
    ("sacks", 4.0),
    ("pressures", 0.5),
    ("interceptions", 5.0),
    ("passes_defended", 2.0),
    ("cover_saved", 0.25),
    ("cover_tds", -2.0),
    ("forced_fumbles", 3.0),
    ("fumble_recoveries", 2.0),
    ("defensive_tds", 6.0),
];

/// A kicker's points: 3 a field goal and 1 an extra point made, −2 a
/// field goal missed (so +5 a make and −2 an attempt).
pub const KICKER_POINTS: [(&str, f32); 3] =
    [("fg_made", 5.0), ("fg_attempts", -2.0), ("xp_made", 1.0)];

/// An offensive lineman's points: a little for every block, and what each
/// kind of lost one costs. An average regular comes out around 7 a game.
pub const BLOCK_POINTS: [(&str, f32); 6] = [
    ("pass_blocks", 0.35),
    ("run_blocks", 0.35),
    ("pass_blocks_lost", -1.0),
    ("run_blocks_lost", -1.0),
    ("pressures_allowed", -1.0),
    ("sacks_allowed", -3.0),
];

/// A stat of a line by its name in the points tables.
fn stat(l: &PlayerLine, name: &str) -> f32 {
    match name {
        "pass_yards" => l.pass_yards,
        "pass_tds" => l.pass_tds as f32,
        "interceptions_thrown" => l.interceptions_thrown as f32,
        "rush_yards" => l.rush_yards,
        "rush_tds" => l.rush_tds as f32,
        "receiving_yards" => l.receiving_yards,
        "receiving_tds" => l.receiving_tds as f32,
        "receptions" => l.receptions as f32,
        "fumbles_lost" => l.fumbles_lost as f32,
        "pass_blocks" => l.pass_blocks as f32,
        "pass_blocks_lost" => l.pass_blocks_lost as f32,
        "run_blocks" => l.run_blocks as f32,
        "run_blocks_lost" => l.run_blocks_lost as f32,
        "pressures_allowed" => l.pressures_allowed as f32,
        "sacks_allowed" => l.sacks_allowed as f32,
        "tackles" => l.tackles as f32,
        "tackles_for_loss" => l.tackles_for_loss as f32,
        "sacks" => l.sacks as f32,
        "pressures" => l.pressures as f32,
        "interceptions" => l.interceptions as f32,
        "passes_defended" => l.passes_defended as f32,
        "cover_saved" => l.cover_saved,
        "cover_tds" => l.cover_tds as f32,
        "forced_fumbles" => l.forced_fumbles as f32,
        "fumble_recoveries" => l.fumble_recoveries as f32,
        "defensive_tds" => l.defensive_tds as f32,
        "fg_made" => l.fg_made as f32,
        "fg_attempts" => l.fg_attempts as f32,
        "xp_made" => l.xp_made as f32,
        _ => unreachable!("no stat {name} in the points tables"),
    }
}

fn points(table: &[(&str, f32)], l: &PlayerLine) -> f32 {
    table.iter().map(|&(k, w)| w * stat(l, k)).sum()
}

/// Fantasy-style offensive production.
pub fn offense_score(l: &PlayerLine) -> f32 {
    points(&OFFENSE_POINTS, l)
}

pub fn defense_score(l: &PlayerLine) -> f32 {
    points(&DEFENSE_POINTS, l)
}

/// An offensive lineman's blocking.
pub fn block_score(l: &PlayerLine) -> f32 {
    points(&BLOCK_POINTS, l)
}

/// How good a game (or a season) was: points for production at his side
/// of the ball (kickers: their kicks; punters none). Players of the week
/// and the stats tables' points.
pub fn week_score(position: Position, l: &PlayerLine) -> f32 {
    if is_offense(position) {
        offense_score(l)
    } else if is_defense(position) {
        defense_score(l)
    } else if position == Position::K {
        points(&KICKER_POINTS, l)
    } else {
        0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Category {
    PassYards,
    PassTds,
    PasserRating,
    RushYards,
    RushTds,
    Receptions,
    ReceivingYards,
    ReceivingTds,
    Tackles,
    Sacks,
    Interceptions,
    FieldGoals,
    PuntAverage,
}

impl Category {
    pub const ALL: [Category; 13] = [
        Category::PassYards,
        Category::PassTds,
        Category::PasserRating,
        Category::RushYards,
        Category::RushTds,
        Category::Receptions,
        Category::ReceivingYards,
        Category::ReceivingTds,
        Category::Tackles,
        Category::Sacks,
        Category::Interceptions,
        Category::FieldGoals,
        Category::PuntAverage,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Category::PassYards => "Passing yards",
            Category::PassTds => "Passing TDs",
            Category::PasserRating => "Passer rating",
            Category::RushYards => "Rushing yards",
            Category::RushTds => "Rushing TDs",
            Category::Receptions => "Receptions",
            Category::ReceivingYards => "Receiving yards",
            Category::ReceivingTds => "Receiving TDs",
            Category::Tackles => "Tackles",
            Category::Sacks => "Sacks",
            Category::Interceptions => "Interceptions",
            Category::FieldGoals => "Field goals",
            Category::PuntAverage => "Punt average",
        }
    }

    /// The stat, or `None` below the workload a rate stat needs (per game).
    pub fn value(self, l: &PlayerLine) -> Option<f32> {
        let games = l.games.max(1) as f32;
        Some(match self {
            Category::PassYards => l.pass_yards,
            Category::PassTds => l.pass_tds as f32,
            Category::PasserRating => {
                if (l.pass_attempts as f32) < 14.0 * games {
                    return None;
                }
                l.passer_rating()?
            }
            Category::RushYards => l.rush_yards,
            Category::RushTds => l.rush_tds as f32,
            Category::Receptions => l.receptions as f32,
            Category::ReceivingYards => l.receiving_yards,
            Category::ReceivingTds => l.receiving_tds as f32,
            Category::Tackles => l.tackles as f32,
            Category::Sacks => l.sacks as f32,
            Category::Interceptions => l.interceptions as f32,
            Category::FieldGoals => l.fg_made as f32,
            Category::PuntAverage => {
                if (l.punts as f32) < 2.0 * games {
                    return None;
                }
                l.punt_yards / l.punts as f32
            }
        })
    }
}

/// The top `n` in a category: (player id, value).
pub fn leaders(season: &SeasonStats, category: Category, n: usize) -> Vec<(u32, f32)> {
    let mut all: Vec<(u32, f32)> = season
        .values()
        .filter_map(|l| category.value(l).map(|v| (l.id, v)))
        .filter(|&(_, v)| v > 0.0)
        .collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    all.truncate(n);
    all
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Awards {
    pub mvp: Option<u32>,
    pub offensive_player: Option<u32>,
    pub defensive_player: Option<u32>,
    /// (slot label, player id), by position.
    pub all_league: Vec<(String, u32)>,
    /// The All-League second team, as `all_league`; empty in a league too
    /// small for one ([`all_league_teams`]).
    #[serde(default)]
    pub second_team: Vec<(String, u32)>,
    /// And the third, in a big league.
    #[serde(default)]
    pub third_team: Vec<(String, u32)>,
    /// The runners-up, best first: MVP, Offensive and Defensive Player of
    /// the Year.
    #[serde(default)]
    pub mvp_runners_up: Vec<u32>,
    /// The MVP race's scores, the winner's first: points (a passer's
    /// × `MVP_PASSER`) plus `MVP_WIN` a team win.
    #[serde(default)]
    pub mvp_scores: Vec<f32>,
    /// The Offensive Player of the Year's, likewise: points (a passer's
    /// × `OPOY_PASSER`). Empty in seasons from before the weight. The
    /// defense's award goes by points alone.
    #[serde(default)]
    pub offensive_scores: Vec<f32>,
    #[serde(default)]
    pub offensive_runners_up: Vec<u32>,
    #[serde(default)]
    pub defensive_runners_up: Vec<u32>,
}

fn is_offense(p: Position) -> bool {
    matches!(
        p,
        Position::Qb | Position::Rb | Position::Wr | Position::Te | Position::Ol
    )
}

fn is_defense(p: Position) -> bool {
    matches!(p, Position::Dl | Position::Lb | Position::Cb | Position::S)
}

/// The top `n` by `score` (positive scores only), best first.
fn ranked<'a>(
    candidates: impl Iterator<Item = (&'a Player, &'a PlayerLine)>,
    score: impl Fn(&Player, &PlayerLine) -> f32,
    n: usize,
) -> Vec<(u32, f32)> {
    let mut all: Vec<(f32, u32)> = candidates
        .map(|(p, l)| (score(p, l), p.id))
        .filter(|(s, _)| *s > 0.0)
        .collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    all.into_iter().take(n).map(|(s, id)| (id, s)).collect()
}

/// How many All-League teams a league of `teams` names: one up to 16 teams,
/// two up to 28, three from 30.
pub fn all_league_teams(teams: usize) -> usize {
    ((teams as f32 / TEAMS_PER_ALL_LEAGUE).round() as usize).clamp(1, 3)
}

/// The season's awards. `wins[team]` and `team_snaps[team]` (offense and
/// defense snaps the team played) come from the standings and box scores.
pub fn awards(
    season: &SeasonStats,
    players: &[Player],
    wins: &[f32],
    team_snaps: &[(u32, u32)],
) -> Awards {
    let with = || {
        season.values().filter_map(|l| {
            players
                .iter()
                .find(|p| p.id == l.id)
                .filter(|p| p.team.is_some())
                .map(|p| (p, l))
        })
    };
    let off = |p: &Player, l: &PlayerLine| {
        if is_offense(p.position) {
            offense_score(l)
        } else {
            0.0
        }
    };
    let def = |p: &Player, l: &PlayerLine| {
        if is_defense(p.position) {
            defense_score(l)
        } else {
            0.0
        }
    };
    let passer = |p: &Player, weight: f32| {
        if p.position == Position::Qb {
            weight
        } else {
            1.0
        }
    };
    let team_wins = |p: &Player| p.team.map_or(0.0, |t| wins[t]);
    let mvps = ranked(
        with(),
        |p, l| {
            let s = off(p, l);
            if s > 0.0 {
                s * passer(p, MVP_PASSER) + MVP_WIN * team_wins(p)
            } else {
                0.0
            }
        },
        1 + RUNNERS_UP,
    );
    let mvp = mvps.first().map(|m| m.0);
    let offensive = ranked(
        with(),
        |p, l| off(p, l) * passer(p, OPOY_PASSER),
        1 + RUNNERS_UP,
    );
    let defensive = ranked(with(), def, 1 + RUNNERS_UP);
    let regular = |p: &Player, l: &PlayerLine| {
        let Some(t) = p.team else { return false };
        let (o, d) = team_snaps[t];
        let mine = if is_offense(p.position) {
            (l.snaps_offense, o)
        } else {
            (l.snaps_defense, d)
        };
        mine.1 > 0 && mine.0 as f32 >= REGULAR * mine.1 as f32
    };
    let mut all_league = [const { Vec::new() }; 3];
    let named = all_league_teams(wins.len());
    for (position, style, n) in ALL_LEAGUE {
        let mut ranked: Vec<(f32, u32)> = with()
            .filter(|(p, _)| p.position == position && (style.is_none() || p.style == style))
            .map(|(p, l)| {
                let ovr = f32::from(p.ovr());
                let s = match position {
                    Position::Ol => {
                        // OVR settles near ties, as for defenders.
                        if regular(p, l) {
                            (block_score(l) + ovr / 10.0).max(0.1)
                        } else {
                            0.0
                        }
                    }
                    Position::K => {
                        3.0 * l.fg_made as f32 + l.xp_made as f32 + l.fg_long / 10.0
                            - 2.0 * (l.fg_attempts - l.fg_made) as f32
                    }
                    Position::P => {
                        if l.punts == 0 {
                            0.0
                        } else {
                            l.punt_yards / l.punts as f32
                        }
                    }
                    Position::Dl | Position::Lb | Position::Cb | Position::S => {
                        def(p, l) + ovr / 10.0
                    }
                    _ => off(p, l),
                };
                (s, p.id)
            })
            .filter(|(s, _)| *s > 0.0)
            .collect();
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        for (k, (_, id)) in ranked.into_iter().take(named * n).enumerate() {
            all_league[k / n].push((label_of(position, style).to_string(), id));
        }
    }
    let [all_league, second_team, third_team] = all_league;
    let ids = |race: Vec<(u32, f32)>| race.into_iter().skip(1).map(|x| x.0).collect();
    Awards {
        mvp,
        offensive_player: offensive.first().map(|x| x.0),
        defensive_player: defensive.first().map(|x| x.0),
        all_league,
        second_team,
        third_team,
        mvp_scores: mvps.iter().map(|m| m.1).collect(),
        offensive_scores: offensive.iter().map(|x| x.1).collect(),
        mvp_runners_up: ids(mvps),
        offensive_runners_up: ids(offensive),
        defensive_runners_up: ids(defensive),
    }
}

/// Percentile (0–100) of `value` among `population`.
pub fn percentile(value: f32, population: impl Iterator<Item = f32>) -> u8 {
    let (mut below, mut total) = (0.0f32, 0.0f32);
    for x in population {
        total += 1.0;
        if x < value {
            below += 1.0;
        } else if x == value {
            below += 0.5;
        }
    }
    if total == 0.0 {
        return 50;
    }
    (100.0 * below / total).round().clamp(0.0, 100.0) as u8
}

/// A player's percentile at each attribute and OVR, among everyone
/// generated at his position.
pub fn rating_percentiles(p: &Player, everyone: &[Player]) -> (Vec<(Attr, u8)>, u8) {
    let peers = || everyone.iter().filter(|q| q.position == p.position);
    let attrs = Attr::ALL
        .iter()
        .map(|&a| (a, percentile(p.rating(a), peers().map(|q| q.rating(a)))))
        .collect();
    let ovr = percentile(f32::from(p.ovr()), peers().map(|q| f32::from(q.ovr())));
    (attrs, ovr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_points_stat_is_a_line_stat() {
        let l = PlayerLine::default();
        for p in Position::ALL {
            assert_eq!(week_score(p, &l), 0.0);
        }
    }

    #[test]
    fn percentiles_and_leaders() {
        assert_eq!(percentile(5.0, [1.0, 2.0, 3.0, 4.0].into_iter()), 100);
        assert_eq!(percentile(0.0, [1.0, 2.0].into_iter()), 0);
        assert_eq!(percentile(2.0, [1.0, 2.0, 3.0].into_iter()), 50);
        let mut s = SeasonStats::new();
        let a = PlayerLine {
            id: 1,
            rush_yards: 900.0,
            games: 14,
            ..Default::default()
        };
        let b = PlayerLine {
            id: 2,
            rush_yards: 1200.0,
            games: 14,
            ..Default::default()
        };
        add_game(&mut s, &[a, b]);
        let top = leaders(&s, Category::RushYards, 5);
        assert_eq!(top, vec![(2, 1200.0), (1, 900.0)]);
        assert!(leaders(&s, Category::PasserRating, 5).is_empty());
    }
}
