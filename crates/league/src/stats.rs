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
//!   - Offensive / Defensive Player of the Year: the best `offense_score`
//!     (MVP excluded) and `defense_score`.
//!   - No rookie awards: every run starts with a draft, so most of the
//!     league's best players are rookies and the awards would repeat.
//!   - Each award names `RUNNERS_UP` runners-up, the next best by the same
//!     score.
//!   - All-League first and second teams: the best at each starting slot
//!     (`ALL_LEAGUE`), then the next as many: skill players and defenders
//!     by their scores, linemen, kickers and punters by OVR among regulars
//!     (`REGULAR` of their team's snaps) and kicking numbers.
//! - Percentiles: where a player's rating sits among every generated
//!   player at his position (the league and the draft pool).
//! - Players of the week ([`week_score`]): `offense_score` for offensive
//!   players, `defense_score` for defenders, kickers by points.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sim::player_stats::PlayerLine;
use sim::players::Position;

use crate::player::Player;
use crate::ratings::Attr;

const MVP_WIN: f32 = 8.0;
const MVP_PASSER: f32 = 1.5;
const RUNNERS_UP: usize = 2;
const REGULAR: f32 = 0.5;
const ALL_LEAGUE: [(Position, usize); 11] = [
    (Position::Qb, 1),
    (Position::Rb, 1),
    (Position::Wr, 3),
    (Position::Te, 1),
    (Position::Ol, 5),
    (Position::Dl, 4),
    (Position::Lb, 3),
    (Position::Cb, 2),
    (Position::S, 2),
    (Position::K, 1),
    (Position::P, 1),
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

/// A defender's points: splash plays over volume.
pub const DEFENSE_POINTS: [(&str, f32); 9] = [
    ("tackles", 1.0),
    ("tackles_for_loss", 1.0),
    ("sacks", 4.0),
    ("pressures", 0.5),
    ("interceptions", 5.0),
    ("passes_defended", 2.0),
    ("forced_fumbles", 3.0),
    ("fumble_recoveries", 2.0),
    ("defensive_tds", 6.0),
];

/// A kicker's points: 3 a field goal and 1 an extra point made, −2 a
/// field goal missed (so +5 a make and −2 an attempt).
pub const KICKER_POINTS: [(&str, f32); 3] =
    [("fg_made", 5.0), ("fg_attempts", -2.0), ("xp_made", 1.0)];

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
        "tackles" => l.tackles as f32,
        "tackles_for_loss" => l.tackles_for_loss as f32,
        "sacks" => l.sacks as f32,
        "pressures" => l.pressures as f32,
        "interceptions" => l.interceptions as f32,
        "passes_defended" => l.passes_defended as f32,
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
    /// The All-League second team, as `all_league`.
    #[serde(default)]
    pub second_team: Vec<(String, u32)>,
    /// The runners-up, best first: MVP, Offensive and Defensive Player of
    /// the Year.
    #[serde(default)]
    pub mvp_runners_up: Vec<u32>,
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
) -> Vec<u32> {
    let mut all: Vec<(f32, u32)> = candidates
        .map(|(p, l)| (score(p, l), p.id))
        .filter(|(s, _)| *s > 0.0)
        .collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    all.into_iter().take(n).map(|(_, id)| id).collect()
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
    let team_wins = |p: &Player| p.team.map_or(0.0, |t| wins[t]);
    let mvps = ranked(
        with(),
        |p, l| {
            let s = off(p, l);
            let passer = if p.position == Position::Qb {
                MVP_PASSER
            } else {
                1.0
            };
            if s > 0.0 {
                s * passer + MVP_WIN * team_wins(p)
            } else {
                0.0
            }
        },
        1 + RUNNERS_UP,
    );
    let mvp = mvps.first().copied();
    let offensive = ranked(
        with().filter(|(p, _)| Some(p.id) != mvp),
        off,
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
    let (mut all_league, mut second_team) = (Vec::new(), Vec::new());
    for (position, n) in ALL_LEAGUE {
        let mut ranked: Vec<(f32, u32)> = with()
            .filter(|(p, _)| p.position == position)
            .map(|(p, l)| {
                let ovr = f32::from(p.ovr());
                let s = match position {
                    Position::Ol => {
                        if regular(p, l) {
                            ovr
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
        for (k, (_, id)) in ranked.into_iter().take(2 * n).enumerate() {
            let team = if k < n {
                &mut all_league
            } else {
                &mut second_team
            };
            team.push((position.label().to_string(), id));
        }
    }
    Awards {
        mvp,
        offensive_player: offensive.first().copied(),
        defensive_player: defensive.first().copied(),
        all_league,
        second_team,
        mvp_runners_up: mvps.into_iter().skip(1).collect(),
        offensive_runners_up: offensive.into_iter().skip(1).collect(),
        defensive_runners_up: defensive.into_iter().skip(1).collect(),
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
