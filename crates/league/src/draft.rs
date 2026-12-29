//! The snake draft (D9): the league's rounds (`ROUNDS` by default) in a
//! random order that reverses
//! each round, from the prospect pool, within the roster caps
//! (`team::cap`). No cuts, so every pick stays on the roster.
//!
//! CPU value of a prospect for a team ([`value`]):
//! - **Upgrade**: OVR over the weakest starter at his position (a team
//!   short of starters counts the empty slot as `EMPTY` OVR).
//! - **Depth**: a little for a backup (his OVR over `DEPTH_FLOOR`) where
//!   the team has fewer than `depth_want` behind the starters.
//! - **Urgency**: `URGENCY` / (1 + other upgrades left at the position),
//!   so the last good player at a position goes early.
//! - **Strategy** ([`Strategy`]) weighs those against plain OVR; Value
//!   also prefers premium positions (`premium`).
//! - Kickers and punters count `SPECIALIST` as much, and only as an
//!   upgrade on the one the team has (nobody drafts a backup kicker).
//! - CPU teams see every prospect's true ratings and take the best on
//!   their board, with no noise: the same roster and pool always give the
//!   same pick. Boards differ only by strategy and need.
//!
//! Building from nothing (`LeagueConfig::empty_rosters`): until a team has a
//! base roster's worth of players, one who wouldn't fill an empty starting
//! spot counts `BENCH` less, and `DEEP_BENCH` less again once the position
//! has its backups, so teams build a lineup before a bench. `Run` keeps
//! every team able to fill a base roster (`Run::draft_block`).
//!
//! Each team's draft gets a letter ([`grades`]): how much its picks raised
//! the team's OVR (so a good player where the team was weak, at a position
//! that wins games, counts most), curved against the league's other drafts.
//!
//! A team's needs ([`needs`], the draft screen's "top needs"): each
//! position's starting talent and depth, in one score. Talent: every
//! starting slot below `STARTER_BAR` (an average starter's OVR) counts the
//! gap, times the slot's weight in team strength (`team::starters`), so a
//! weak QB outweighs a weak linebacker; an empty slot counts as `EMPTY`.
//! Depth: each player short of [`depth_target`] (the starters plus the
//! backups a position wants) counts `MISSING_BACKUP` OVR points at the
//! position's average slot weight. A position at its roster cap needs
//! nothing (it can't take anyone).

use serde::{Deserialize, Serialize};
use sim::players::Position;
use sim::rng::Pcg32;

use crate::player::Player;
use crate::team::{self, Strategy};

/// The standard draft's rounds.
pub const ROUNDS: usize = 9;
const EMPTY: f32 = 45.0;
const DEPTH_FLOOR: f32 = 50.0;
const URGENCY: f32 = 4.0;
const SPECIALIST: f32 = 0.7;
const BENCH: f32 = 20.0;
const DEEP_BENCH: f32 = 10.0;
/// An average starter's OVR: the bar a starting slot is measured against.
pub const STARTER_BAR: f32 = 66.0;
/// What a missing backup counts, in OVR points at a starting slot.
const MISSING_BACKUP: f32 = 3.0;

/// Backups wanted behind the starters.
fn depth_want(position: Position) -> usize {
    match position {
        Position::Qb | Position::Rb | Position::Te | Position::S => 1,
        Position::Wr | Position::Lb | Position::Cb => 2,
        Position::Ol | Position::Dl => 3,
        Position::K | Position::P => 0,
    }
}

/// Players a position wants: its starters and their backups (one kicker,
/// one punter).
pub fn depth_target(position: Position) -> usize {
    crate::depth::starting(position) + depth_want(position)
}

/// One position's need ([`needs`]).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Need {
    pub position: Position,
    /// Talent plus depth, in weighted OVR points: higher is needier.
    pub score: f32,
    pub talent: f32,
    pub depth: f32,
    /// Players at the position, and how many it wants.
    pub have: usize,
    pub want: usize,
    pub cap: usize,
    /// The starters' OVRs, best first (fewer than it starts if short).
    pub starters: Vec<u8>,
    /// How many starting slots are below an average starter (or empty).
    pub below: usize,
}

/// Every position's need for `roster`, neediest first.
pub fn needs(roster: &[&Player]) -> Vec<Need> {
    let mut out: Vec<Need> = Position::ALL
        .iter()
        .map(|&position| {
            let mut ovrs: Vec<u8> = roster
                .iter()
                .filter(|p| p.position == position)
                .map(|p| p.ovr())
                .collect();
            ovrs.sort_unstable_by(|a, b| b.cmp(a));
            let weights = team::starters(position);
            let mut talent = 0.0;
            let mut below = 0;
            for (k, w) in weights.iter().enumerate() {
                let ovr = ovrs.get(k).map_or(EMPTY, |&o| f32::from(o));
                let gap = (STARTER_BAR - ovr).max(0.0);
                if gap > 0.0 {
                    below += 1;
                }
                talent += w * gap;
            }
            let want = depth_target(position);
            let mean_weight = weights.iter().sum::<f32>() / weights.len() as f32;
            let missing = want.saturating_sub(ovrs.len());
            let depth = missing as f32 * MISSING_BACKUP * mean_weight;
            let full = ovrs.len() >= team::cap(position);
            let score = if full { 0.0 } else { talent + depth };
            Need {
                position,
                score,
                talent,
                depth,
                have: ovrs.len(),
                want,
                cap: team::cap(position),
                starters: ovrs.iter().take(weights.len()).copied().collect(),
                below,
            }
        })
        .collect();
    out.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then(a.position.cmp(&b.position))
    });
    out
}

fn premium(position: Position) -> f32 {
    match position {
        Position::Qb => 1.15,
        Position::Ol | Position::Dl | Position::Cb => 1.05,
        Position::Wr => 1.0,
        Position::Lb | Position::S => 0.95,
        Position::Te | Position::Rb => 0.9,
        Position::K | Position::P => 0.8,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pick {
    pub round: u8,
    /// Overall, from 1.
    pub overall: u16,
    pub team: usize,
    pub player: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Draft {
    /// The team on the clock at each overall pick.
    pub order: Vec<usize>,
    pub picks: Vec<Pick>,
    /// Prospects not yet taken.
    pub pool: Vec<u32>,
    #[serde(default = "standard_rounds")]
    pub rounds: usize,
}

fn standard_rounds() -> usize {
    ROUNDS
}

impl Draft {
    /// `rounds` rounds in a random first-round order, snaking.
    pub fn new(teams: usize, rounds: usize, pool: Vec<u32>, rng: &mut Pcg32) -> Self {
        let mut first: Vec<usize> = (0..teams).collect();
        for i in (1..teams).rev() {
            let j = rng.below(i as u32 + 1) as usize;
            first.swap(i, j);
        }
        let mut order = Vec::with_capacity(teams * rounds);
        for round in 0..rounds {
            if round % 2 == 0 {
                order.extend(first.iter().copied());
            } else {
                order.extend(first.iter().rev().copied());
            }
        }
        Self {
            order,
            picks: Vec::new(),
            pool,
            rounds,
        }
    }

    pub fn done(&self) -> bool {
        self.picks.len() >= self.order.len()
    }

    /// The team on the clock.
    pub fn on_clock(&self) -> Option<usize> {
        self.order.get(self.picks.len()).copied()
    }

    pub fn round(&self) -> u8 {
        let teams = self.order.len() / self.rounds.max(1);
        (self.picks.len() / teams.max(1)) as u8 + 1
    }
}

/// Whether `team` can take a player at `position` (under the cap).
pub fn allowed(roster: &[&Player], position: Position) -> bool {
    roster.iter().filter(|p| p.position == position).count() < team::cap(position)
}

/// How much `team` (its roster, its strategy) wants `prospect`, with the
/// rest of the pool for urgency. `None` if it can't take him.
pub fn value(
    roster: &[&Player],
    strategy: Strategy,
    prospect: &Player,
    pool: &[&Player],
) -> Option<f32> {
    let position = prospect.position;
    if !allowed(roster, position) {
        return None;
    }
    let mut ovrs: Vec<u8> = roster
        .iter()
        .filter(|p| p.position == position)
        .map(|p| p.ovr())
        .collect();
    ovrs.sort_unstable_by(|a, b| b.cmp(a));
    let start = crate::depth::starting(position);
    let weakest = ovrs.get(start - 1).map_or(EMPTY, |&o| f32::from(o));
    let ovr = f32::from(prospect.ovr());
    let upgrade = (ovr - weakest).max(0.0);
    let specialist = matches!(position, Position::K | Position::P);
    if specialist && upgrade <= 0.0 {
        return None;
    }
    let depth = if ovrs.len() < start + depth_want(position) {
        (ovr - DEPTH_FLOOR).max(0.0)
    } else {
        0.0
    };
    let urgency = if upgrade > 0.0 {
        let others = pool
            .iter()
            .filter(|p| p.id != prospect.id && p.position == position)
            .filter(|p| f32::from(p.ovr()) > weakest)
            .count();
        URGENCY / (1.0 + others as f32)
    } else {
        0.0
    };
    let building = roster.len() < team::BASE_SIZE;
    let v = match strategy {
        Strategy::BestAvailable => ovr + 0.4 * upgrade + 0.2 * depth,
        Strategy::Positional => 0.5 * ovr + 1.2 * upgrade + 0.5 * depth,
        Strategy::Value => ovr * premium(position) + 0.7 * upgrade + 0.3 * depth,
    };
    let v = if specialist { SPECIALIST * v } else { v } + urgency;
    let bench = if !building || ovrs.len() < start {
        0.0
    } else if ovrs.len() < start + depth_want(position) {
        BENCH
    } else {
        BENCH + DEEP_BENCH
    };
    Some(v - bench)
}

/// The prospect `team` takes: the most valuable (the first on a tie).
///
/// A position's most valuable is its first with the highest OVR (the rest
/// of [`value`] is the same for all of them), so only those are weighed: the
/// pool can be thousands of players.
pub fn choose(roster: &[&Player], strategy: Strategy, pool: &[&Player]) -> Option<u32> {
    let mut top: [Option<(u8, usize)>; Position::ALL.len()] = Default::default();
    for (k, p) in pool.iter().enumerate() {
        let ovr = p.ovr();
        let t = &mut top[p.position as usize];
        if t.is_none_or(|(o, _)| ovr > o) {
            *t = Some((ovr, k));
        }
    }
    let mut first: Vec<usize> = top.iter().flatten().map(|&(_, k)| k).collect();
    first.sort_unstable();
    let mut best: Option<(f32, u32)> = None;
    for p in first.into_iter().map(|k| pool[k]) {
        let Some(v) = value(roster, strategy, p, pool) else {
            continue;
        };
        if best.is_none_or(|(b, _)| v > b) {
            best = Some((v, p.id));
        }
    }
    best.map(|(_, id)| id)
}

/// One team's draft, graded ([`grades`]).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Grade {
    pub team: usize,
    pub grade: &'static str,
    /// What the picks added to the team's OVR.
    pub gain: f32,
}

/// (standard deviations above the league's average draft at least, letter)
const GRADES: [(f32, &str); 11] = [
    (1.6, "A+"),
    (1.1, "A"),
    (0.75, "A-"),
    (0.4, "B+"),
    (0.0, "B"),
    (-0.4, "B-"),
    (-0.75, "C+"),
    (-1.1, "C"),
    (-1.6, "C-"),
    (-2.2, "D"),
    (f32::NEG_INFINITY, "F"),
];
/// The least a standard deviation counts as, in team OVR, so drafts that
/// are all alike all get about a B.
const GRADE_SD: f32 = 0.4;

/// Grades for each team's draft from what it added (`gains`, by team),
/// best first.
pub fn grades(gains: &[f32]) -> Vec<Grade> {
    let n = gains.len().max(1) as f32;
    let mean = gains.iter().sum::<f32>() / n;
    let var = gains.iter().map(|g| (g - mean).powi(2)).sum::<f32>() / n;
    let sd = var.sqrt().max(GRADE_SD);
    let mut out: Vec<Grade> = gains
        .iter()
        .enumerate()
        .map(|(team, &gain)| {
            let z = (gain - mean) / sd;
            let grade = GRADES.iter().find(|&&(at, _)| z >= at).map_or("F", |g| g.1);
            Grade { team, grade, gain }
        })
        .collect();
    out.sort_by(|a, b| b.gain.total_cmp(&a.gain).then(a.team.cmp(&b.team)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grades_are_curved_and_best_first() {
        let g = grades(&[4.0, 9.0, 6.0, 5.0, 6.0]);
        assert_eq!((g[0].team, g[4].team), (1, 0));
        assert!(g[0].grade.starts_with('A'), "{g:?}");
        assert!(g[4].grade.starts_with('C'), "{g:?}");
        // Drafts all alike are all a B, not A+ to F over nothing.
        let same = grades(&[5.0, 5.01, 4.99]);
        assert!(same.iter().all(|g| g.grade.starts_with('B')), "{same:?}");
    }

    #[test]
    fn snake_order_reverses_each_round() {
        let d = Draft::new(4, ROUNDS, Vec::new(), &mut Pcg32::new(1, 1));
        assert_eq!(d.order.len(), 4 * ROUNDS);
        let r1 = &d.order[0..4];
        let r2: Vec<usize> = d.order[4..8].iter().rev().copied().collect();
        assert_eq!(r1, &r2[..]);
    }

    #[test]
    fn needs_rank_empty_and_weak_starters_first() {
        let mut rng = Pcg32::new(7, 7);
        let weak_qb = Player::generate(1, Position::Qb, None, -2.0, &mut rng);
        let good_wr = Player::generate(2, Position::Wr, None, 1.5, &mut rng);
        let k = Player::generate(3, Position::K, None, 1.5, &mut rng);
        let n = needs(&[&weak_qb, &good_wr, &k]);
        let qb = n.iter().find(|x| x.position == Position::Qb).unwrap();
        assert_eq!((qb.have, qb.want, qb.below), (1, 2, 1));
        assert!(qb.talent > 0.0 && qb.depth > 0.0);
        let wr = n.iter().find(|x| x.position == Position::Wr).unwrap();
        assert!(
            wr.talent < qb.talent,
            "the good WR1 is no need; empty WR2 and WR3 are"
        );
        assert!(n.windows(2).all(|w| w[0].score >= w[1].score));
        let kicker = n.iter().find(|x| x.position == Position::K).unwrap();
        assert_eq!(kicker.score, 0.0);
    }

    #[test]
    fn a_team_with_a_weak_starter_values_the_upgrade() {
        let mut rng = Pcg32::new(3, 3);
        let weak_qb = Player::generate(1, Position::Qb, None, -1.5, &mut rng);
        let good_qb = Player::generate(2, Position::Qb, None, 1.5, &mut rng);
        let prospect = Player::generate(3, Position::Qb, None, 0.8, &mut rng);
        let pool = [&prospect];
        let needy = value(&[&weak_qb], Strategy::Positional, &prospect, &pool).unwrap();
        let set = value(&[&good_qb], Strategy::Positional, &prospect, &pool).unwrap();
        assert!(needy > set + 5.0, "{needy} vs {set}");
        // At the cap, he can't be taken.
        let full = [&good_qb, &weak_qb, &good_qb];
        assert!(value(&full, Strategy::Positional, &prospect, &pool).is_none());
    }
}
