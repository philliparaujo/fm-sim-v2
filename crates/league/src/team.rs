//! Teams, base rosters and the prospect pool (plan §6, D9, O5, O6).
//!
//! Base rosters: `BASE` players a team (40), every team the same total
//! strength but with random strong and weak position groups. Each group
//! gets a quality offset (`GROUP_SPREAD` σ, summing to `BASE_LEVEL` across
//! the team: a little under an average starter, so the draft's best
//! players start); starters are drawn around it (`STARTER_SD`), backups
//! `BACKUP_DROP` lower. Then each team's qualities are shifted until its
//! strength ([`strength`]) matches the league's (`LEVEL_PASSES`).
//!
//! Strength: a weighted mean of starters' OVR (`STARTERS`, the depth a
//! position plays with and how much each slot matters: the QB most).
//! [`ratings`] gives the same mean for the offense, the defense and each
//! position group (the team OVRs the screens show).
//!
//! Prospects: `PROSPECTS` per position for the standard draft (152,
//! kickers and punters included, for 12 teams × 9 rounds; other leagues
//! and drafts scale each count by their picks, at least `MIN_PROSPECTS`),
//! quality `PROSPECT_BASE` +
//! `PROSPECT_SCALE` × Exp(1), at most `PROSPECT_TOP`: the first round is
//! stars (high 80s), the first four rounds are mostly starters for
//! someone, and the late rounds are backups.

use serde::{Deserialize, Serialize};
use sim::calling::Tendencies;
use sim::players::Position;
use sim::rng::Pcg32;

use crate::names;
use crate::player::{Player, number_for};
use crate::ratings::{self, Ratings, Style};
use crate::training::{Install, TrainingPlan};

/// Base roster: (position, players). 40 in all: at least one backup at
/// every spot but the kickers (the backup tight end plays fullback), and two
/// or three on the line, at receiver and at corner, for packages, rotation
/// and injuries.
pub const BASE: [(Position, usize); 11] = [
    (Position::Qb, 2),
    (Position::Rb, 2),
    (Position::Wr, 5),
    (Position::Te, 2),
    (Position::Ol, 8),
    (Position::Dl, 7),
    (Position::Lb, 4),
    (Position::Cb, 5),
    (Position::S, 3),
    (Position::K, 1),
    (Position::P, 1),
];

/// Players on a base roster.
pub const BASE_SIZE: usize = {
    let (mut sum, mut k) = (0, 0);
    while k < BASE.len() {
        sum += BASE[k].1;
        k += 1;
    }
    sum
};

/// Players a base roster has at `position`: also the fewest a team drafts
/// when it starts empty.
pub fn base_count(position: Position) -> usize {
    BASE.iter().find(|(p, _)| *p == position).map_or(0, |b| b.1)
}

/// Draft pool for the standard draft: (position, prospects). 152 in all.
pub const PROSPECTS: [(Position, usize); 11] = [
    (Position::Qb, 8),
    (Position::Rb, 12),
    (Position::Wr, 20),
    (Position::Te, 10),
    (Position::Ol, 24),
    (Position::Dl, 22),
    (Position::Lb, 16),
    (Position::Cb, 18),
    (Position::S, 10),
    (Position::K, 6),
    (Position::P, 6),
];

/// Roster caps per position (O5).
pub fn cap(position: Position) -> usize {
    match position {
        Position::Qb => 3,
        Position::Rb => 4,
        Position::Wr => 7,
        Position::Te => 4,
        Position::Ol => 10,
        Position::Dl => 9,
        Position::Lb => 7,
        Position::Cb => 7,
        Position::S => 5,
        Position::K | Position::P => 2,
    }
}

/// How much each starting slot counts in team strength, best first.
///
/// Set from what wins in the sim: `harness seasons` regresses win% on every
/// group's OVR at once, and each group's total here is halfway between the
/// first guesses and that measurement (108 runs: per group OVR point, QB
/// and DL about 1% of win%, RB and OL 0.6%, WR, TE and CB 0.2–0.3%, S
/// 0.1%, LB and the specialists about nothing).
pub fn starters(position: Position) -> &'static [f32] {
    match position {
        Position::Qb => &[4.4],
        Position::Rb => &[2.3],
        Position::Wr => &[0.9, 0.7, 0.5],
        Position::Te => &[1.1],
        Position::Ol => &[0.85; 5],
        Position::Dl => &[1.15; 4],
        Position::Lb => &[0.5, 0.45, 0.25],
        Position::Cb => &[0.9, 0.8, 0.5],
        Position::S => &[0.6, 0.6],
        Position::K => &[0.25],
        Position::P => &[0.25],
    }
}

/// The share of its group's weight each backup gets in the team's OVRs,
/// best first: a little, by how much he plays (a quarterback only if the
/// starter's hurt; a second back a quarter of the snaps). The kicker and
/// punter have none.
fn backups(position: Position) -> &'static [f32] {
    match position {
        Position::Qb => &[0.04],
        Position::Rb => &[0.15],
        Position::Wr => &[0.06],
        Position::Te => &[0.1],
        Position::Ol => &[0.04],
        Position::Dl => &[0.08, 0.06],
        Position::Lb => &[0.05],
        Position::Cb => &[0.06],
        Position::S => &[0.05],
        Position::K | Position::P => &[],
    }
}

const GROUP_SPREAD: f32 = 0.6;
const BASE_LEVEL: f32 = -0.35;
const STARTER_SD: f32 = 0.5;
const BACKUP_DROP: f32 = 1.1;
const LEVEL_PASSES: usize = 4;
/// An empty starting slot's OVR, for strength.
const EMPTY_SLOT: f32 = 35.0;
/// OVR per unit of quality, for leveling.
const OVR_PER_Q: f32 = 9.0;
const PROSPECT_BASE: f32 = -1.0;
const PROSPECT_SCALE: f32 = 1.0;
/// No prospect is better than this (a generational talent breaks the sim's
/// trench and coverage contests).
const PROSPECT_TOP: f32 = 2.0;

/// The CPU's draft style (v1's three strategies).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Strategy {
    /// Takes the best player, need second.
    BestAvailable,
    /// Fills starting holes first.
    Positional,
    /// Best player, weighted toward premium positions.
    Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Team {
    pub id: usize,
    pub city: String,
    pub nickname: String,
    pub abbr: String,
    pub colors: [String; 2],
    /// How the second color goes on the uniform.
    #[serde(default)]
    pub pattern: names::Pattern,
    /// The logo's shape (`names::NICKNAMES`).
    #[serde(default)]
    pub emblem: String,
    pub roster: Vec<u32>,
    pub depth: crate::depth::DepthChart,
    pub tendencies: Tendencies,
    /// 4th-down and 2-point aggressiveness, 0–1.
    pub aggression: f32,
    pub strategy: Strategy,
    pub training: TrainingPlan,
    /// The install this week's practice prepared (a game plan), for its game.
    #[serde(default)]
    pub prepared: Option<Install>,
}

impl Team {
    pub fn name(&self) -> String {
        format!("{} {}", self.city, self.nickname)
    }
}

/// `n` teams with distinct identities and play-calling styles.
pub fn identities(n: usize, rng: &mut Pcg32) -> Vec<Team> {
    let cities = names::distinct(names::CITIES.len(), n, rng);
    let nicks = names::distinct(names::NICKNAMES.len(), n, rng);
    let colors = names::distinct(names::COLORS.len(), n.min(names::COLORS.len()), rng);
    let mut teams: Vec<Team> = (0..n)
        .map(|id| {
            let (city, abbr) = names::CITIES[cities[id]];
            let (nickname, emblem) = names::NICKNAMES[nicks[id]];
            let (c1, c2) = names::COLORS[colors[id % colors.len()]];
            let d = Tendencies::default();
            let mut vary = |x: f32, sd: f32| (x + rng.normal() * sd).clamp(0.05, 0.95);
            let tendencies = Tendencies {
                pass: vary(d.pass, 0.05),
                deep: vary(d.deep, 0.12),
                outside: vary(d.outside, 0.1),
                heavy: vary(d.heavy, 0.1),
                blitz: vary(d.blitz, 0.1),
                man: vary(d.man, 0.12),
                two_high: vary(d.two_high, 0.12),
                base: vary(d.base, 0.2),
                qb_run: None,
                qb_watch: None,
            };
            let strategy = match rng.below(3) {
                0 => Strategy::BestAvailable,
                1 => Strategy::Positional,
                _ => Strategy::Value,
            };
            Team {
                id,
                city: city.to_string(),
                nickname: nickname.to_string(),
                abbr: abbr.to_string(),
                colors: [c1.to_string(), c2.to_string()],
                pattern: *names::pick(&names::PATTERNS, rng),
                emblem: emblem.to_string(),
                roster: Vec::new(),
                depth: Default::default(),
                tendencies,
                aggression: (0.2 + rng.normal() * 0.12).clamp(0.0, 0.7),
                strategy,
                training: TrainingPlan::default(),
                prepared: None,
            }
        })
        .collect();
    mostly_plain(&mut teams);
    teams
}

/// One team in this many has a pattern on its uniform; the rest are plain.
const PATTERNED: usize = 4;

/// Leaves the drawn pattern on one team in `PATTERNED`, as few of each as
/// it can, and makes the rest solid. Teams are taken in strides, so the
/// patterned ones aren't all in the first divisions. Doing it again changes
/// nothing.
pub(crate) fn mostly_plain(teams: &mut [Team]) {
    let n = teams.len();
    let quota = n / PATTERNED;
    let each = quota.div_ceil(names::PATTERNS.len() - 1);
    let mut kept: Vec<names::Pattern> = Vec::new();
    // A stride that shares no factor with the league's size (up to 40).
    let stride = if n.is_multiple_of(5) { 7 } else { 5 };
    for id in (0..n).map(|k| k * stride % n) {
        let p = teams[id].pattern;
        let used = kept.iter().filter(|&&k| k == p).count();
        if p == names::Pattern::Solid || kept.len() >= quota || used >= each {
            teams[id].pattern = names::Pattern::Solid;
        } else {
            kept.push(p);
        }
    }
}

/// Line style for the `k`th lineman generated: half ends and half tackles
/// on defense; on offense tackle, guard, center, guard, tackle, over again
/// (two tackles and two guards for every center).
pub(crate) fn style(position: Position, k: usize) -> Option<Style> {
    match position {
        Position::Dl => Some(if k.is_multiple_of(2) {
            Style::Edge
        } else {
            Style::Interior
        }),
        Position::Ol => Some(match k % 5 {
            0 | 4 => Style::Tackle,
            1 | 3 => Style::Guard,
            _ => Style::Center,
        }),
        _ => None,
    }
}

/// A player still being generated: quality and fixed noise, so the team
/// can be re-leveled without redrawing.
struct Draft {
    position: Position,
    style: Option<Style>,
    q: f32,
    noise: Ratings,
}

impl Draft {
    fn ratings(&self, shift: f32) -> Ratings {
        ratings::from_quality(self.position, self.style, self.q + shift, &self.noise)
    }
}

/// Team strength: weighted mean OVR of its best players at each starting
/// slot, and slightly of their `backups`, from OVRs before rounding.
pub fn strength<'a>(players: impl Iterator<Item = &'a Player>) -> f32 {
    let mut by: Vec<Vec<f32>> = vec![Vec::new(); Position::ALL.len()];
    for p in players {
        by[p.position as usize].push(p.ovr_exact());
    }
    strength_of(&mut by)
}

/// [`strength`] with every player as he was drafted: practice and moves
/// since don't count.
pub fn drafted_strength<'a>(players: impl Iterator<Item = &'a Player>) -> f32 {
    let mut by: Vec<Vec<f32>> = vec![Vec::new(); Position::ALL.len()];
    for p in players {
        by[p.came_in_at().0 as usize].push(p.drafted_ovr_exact());
    }
    strength_of(&mut by)
}

fn strength_of(by: &mut [Vec<f32>]) -> f32 {
    weighted(by, &Position::ALL)
}

/// The weighted mean OVR of `positions`' starting slots and `backups`
/// (who take their share out of their starters' weight).
fn weighted(by: &mut [Vec<f32>], positions: &[Position]) -> f32 {
    let (mut sum, mut total) = (0.0, 0.0);
    for &position in positions {
        let g = &mut by[position as usize];
        g.sort_unstable_by(|a, b| b.total_cmp(a));
        let group: f32 = starters(position).iter().sum();
        let bench: f32 = backups(position).iter().sum();
        let slots = starters(position)
            .iter()
            .map(|w| w * (1.0 - bench))
            .chain(backups(position).iter().map(|share| share * group));
        for (k, w) in slots.enumerate() {
            sum += w * g.get(k).copied().unwrap_or(EMPTY_SLOT);
            total += w;
        }
    }
    sum / total
}

/// A team's OVRs: overall (its strength), offense, defense, and each
/// position group's, to a hundredth: the screens round them, and rank teams
/// on the decimals.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TeamRatings {
    pub overall: f32,
    pub offense: f32,
    pub defense: f32,
    /// (position label, OVR), in `Position::ALL` order.
    pub groups: Vec<(&'static str, f32)>,
}

pub fn ratings<'a>(players: impl Iterator<Item = &'a Player>) -> TeamRatings {
    let mut by: Vec<Vec<f32>> = vec![Vec::new(); Position::ALL.len()];
    for p in players {
        by[p.position as usize].push(p.ovr_exact());
    }
    let round = |x: f32| (x * 100.0).round() / 100.0;
    let (overall, offense, defense, groups) = unrounded(&mut by);
    TeamRatings {
        overall: round(overall),
        offense: round(offense),
        defense: round(defense),
        groups: groups.into_iter().map(|(p, x)| (p, round(x))).collect(),
    }
}

/// Overall, offense, defense and each group, before rounding.
#[allow(clippy::type_complexity)]
fn unrounded(by: &mut [Vec<f32>]) -> (f32, f32, f32, Vec<(&'static str, f32)>) {
    use Position::*;
    (
        weighted(by, &Position::ALL),
        weighted(by, &[Qb, Rb, Wr, Te, Ol]),
        weighted(by, &[Dl, Lb, Cb, S]),
        Position::ALL
            .iter()
            .map(|&p| (p.label(), weighted(by, &[p])))
            .collect(),
    )
}

/// What the season's practice has done for a team: each of its OVRs now
/// against the same players at their season-start ratings (at the
/// positions they play now, so a move or a signing isn't counted as
/// growth). Unrounded: a week of practice moves a team by tenths.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TeamGains {
    pub overall: f32,
    pub offense: f32,
    pub defense: f32,
    /// (position label, gain), in `Position::ALL` order.
    pub groups: Vec<(&'static str, f32)>,
}

pub fn gains<'a>(players: impl Iterator<Item = &'a Player>) -> TeamGains {
    let mut now: Vec<Vec<f32>> = vec![Vec::new(); Position::ALL.len()];
    let mut then: Vec<Vec<f32>> = vec![Vec::new(); Position::ALL.len()];
    for p in players {
        let at = p.position as usize;
        now[at].push(p.ovr_exact());
        then[at].push(p.start_ovr_exact());
    }
    let (o1, f1, d1, g1) = unrounded(&mut now);
    let (o0, f0, d0, g0) = unrounded(&mut then);
    let tenth = |x: f32| (x * 10.0).round() / 10.0;
    TeamGains {
        overall: tenth(o1 - o0),
        offense: tenth(f1 - f0),
        defense: tenth(d1 - d0),
        groups: g1
            .into_iter()
            .zip(g0)
            .map(|((p, a), (_, b))| (p, tenth(a - b)))
            .collect(),
    }
}

/// Base rosters for every team, as new players with ids from `next_id`.
pub fn base_rosters(teams: &mut [Team], next_id: &mut u32, rng: &mut Pcg32) -> Vec<Player> {
    let mut drafts: Vec<Vec<Draft>> = Vec::new();
    for _ in teams.iter() {
        let mut offsets: Vec<f32> = BASE.iter().map(|_| rng.normal() * GROUP_SPREAD).collect();
        let mean = offsets.iter().sum::<f32>() / offsets.len() as f32;
        for o in &mut offsets {
            *o += BASE_LEVEL - mean;
        }
        let mut team = Vec::new();
        for (g, &(position, count)) in BASE.iter().enumerate() {
            let starting = starters(position).len();
            for k in 0..count {
                let backup = if k >= starting { BACKUP_DROP } else { 0.0 };
                team.push(Draft {
                    position,
                    style: style(position, k),
                    q: offsets[g] - backup + rng.normal() * STARTER_SD,
                    noise: core::array::from_fn(|_| rng.normal()),
                });
            }
        }
        drafts.push(team);
    }
    // Level every team to the league's mean strength.
    let mut shifts = vec![0.0; teams.len()];
    for _ in 0..LEVEL_PASSES {
        let s: Vec<f32> = drafts
            .iter()
            .zip(&shifts)
            .map(|(team, &shift)| {
                let mut by: Vec<Vec<f32>> = vec![Vec::new(); Position::ALL.len()];
                for d in team {
                    // Leveled at the build's mean body (the body is drawn
                    // with the player, below).
                    let (height, weight) = ratings::body_mean(d.position, d.style);
                    let body = ratings::Body {
                        position: d.position,
                        style: d.style,
                        height,
                        weight,
                    };
                    by[d.position as usize].push(ratings::ovr_exact(&body, &d.ratings(shift)));
                }
                strength_of(&mut by)
            })
            .collect();
        let target = s.iter().sum::<f32>() / s.len() as f32;
        for (shift, s) in shifts.iter_mut().zip(&s) {
            *shift += (target - s) / OVR_PER_Q;
        }
    }
    let mut players = Vec::new();
    for (t, team) in drafts.iter().enumerate() {
        let mut numbers = Vec::new();
        for d in team {
            let mut p =
                Player::with_ratings(*next_id, d.position, d.style, d.ratings(shifts[t]), rng);
            *next_id += 1;
            p.team = Some(t);
            p.number = number_for(p.position, &numbers, rng);
            numbers.push(p.number);
            teams[t].roster.push(p.id);
            players.push(p);
        }
    }
    players
}

/// A model of one league's rostered players once the draft is done, as if
/// they all played `position`: (line style, quality). `teams` base rosters'
/// worth, starters and backups at every position, then the prospects a
/// draft takes (the best `ROUNDS` × teams of the pool). OVR's scale is set
/// on it ([`ratings::ovr`]): the same mix for every position, so a player
/// of the same quality has the same OVR at each. (By each position's own
/// players, one that rosters mostly backups, like center, would read high.)
pub(crate) fn rostered_qualities(
    position: Position,
    teams: usize,
    rng: &mut Pcg32,
) -> Vec<(Option<Style>, f32)> {
    let mut qualities = Vec::new();
    // The offsets are centered over the team's groups, which takes a little
    // of their spread.
    let groups = BASE.len() as f32;
    let spread = GROUP_SPREAD * ((groups - 1.0) / groups).sqrt();
    for _ in 0..teams {
        for (group, count) in BASE {
            let offset = BASE_LEVEL + rng.normal() * spread;
            for k in 0..count {
                let backup = if k >= starters(group).len() {
                    BACKUP_DROP
                } else {
                    0.0
                };
                qualities.push(offset - backup + rng.normal() * STARTER_SD);
            }
        }
    }
    let pool: usize = PROSPECTS.iter().map(|p| p.1).sum();
    let mut drawn: Vec<f32> = (0..pool).map(|_| prospect_quality(rng)).collect();
    drawn.sort_by(|a, b| b.total_cmp(a));
    qualities.extend(drawn.into_iter().take(crate::draft::ROUNDS * teams));
    qualities
        .into_iter()
        .enumerate()
        .map(|(k, q)| (style(position, k), q))
        .collect()
}

fn prospect_quality(rng: &mut Pcg32) -> f32 {
    let exp = -(1.0 - rng.next_f32()).max(1e-6).ln();
    (PROSPECT_BASE + PROSPECT_SCALE * exp).min(PROSPECT_TOP)
}

/// The fewest prospects at a position in any draft.
const MIN_PROSPECTS: usize = 2;

/// The draft pool for `picks` picks, as new players with ids from `next_id`.
pub fn prospects(picks: usize, next_id: &mut u32, rng: &mut Pcg32) -> Vec<Player> {
    let standard = 12 * crate::draft::ROUNDS;
    let mut out = Vec::new();
    for (position, count) in PROSPECTS {
        let count = (count * picks).div_ceil(standard).max(MIN_PROSPECTS);
        for k in 0..count {
            let q = prospect_quality(rng);
            let mut p = Player::generate(*next_id, position, style(position, k), q, rng);
            p.rookie = true;
            *next_id += 1;
            out.push(p);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_rosters_are_level_but_differ_by_group() {
        let mut rng = Pcg32::new(5, 5);
        let mut teams = identities(12, &mut rng);
        let mut id = 1;
        let players = base_rosters(&mut teams, &mut id, &mut rng);
        assert_eq!(players.len(), 12 * 40);
        let s: Vec<f32> = (0..12)
            .map(|t| strength(players.iter().filter(|p| p.team == Some(t))))
            .collect();
        let (lo, hi) = s
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), &x| (lo.min(x), hi.max(x)));
        assert!(hi - lo < 1.5, "strengths {s:?}");
        // But their QBs differ a lot.
        let qbs: Vec<u8> = (0..12)
            .map(|t| {
                players
                    .iter()
                    .filter(|p| p.team == Some(t) && p.position == Position::Qb)
                    .map(Player::ovr)
                    .max()
                    .unwrap()
            })
            .collect();
        let spread = qbs.iter().max().unwrap() - qbs.iter().min().unwrap();
        assert!(spread >= 10, "QBs {qbs:?}");
    }

    #[test]
    fn most_uniforms_are_plain() {
        for n in crate::config::LeagueConfig::team_options() {
            for seed in 0..20 {
                let mut teams = identities(n, &mut Pcg32::new(seed, 1));
                let patterned = teams
                    .iter()
                    .filter(|t| t.pattern != names::Pattern::Solid)
                    .count();
                assert!((1..=n / 4).contains(&patterned), "{patterned} of {n}");
                let before = teams.clone();
                mostly_plain(&mut teams);
                assert_eq!(teams, before);
            }
        }
    }

    #[test]
    fn prospects_drop_off_sharply() {
        let mut rng = Pcg32::new(6, 6);
        let mut id = 1;
        let mut pool = prospects(12 * crate::draft::ROUNDS, &mut id, &mut rng);
        assert_eq!(pool.len(), 152);
        pool.sort_by_key(|p| std::cmp::Reverse(p.ovr()));
        let top = pool[0].ovr();
        let tenth = pool[9].ovr();
        let median = pool[76].ovr();
        assert!(top >= 82 && tenth > median + 8, "{top} {tenth} {median}");
    }
}
