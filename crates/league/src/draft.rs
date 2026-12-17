//! The snake draft (D9): `ROUNDS` rounds in a random order that reverses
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
//! - **Scouting**: a CPU team doesn't see a prospect's true OVR. Its scouts
//!   misjudge each one by a fixed amount (the same every time the team
//!   looks at him), drawn with the team's own spread, from `SCOUT_BEST` to
//!   `SCOUT_WORST` OVR σ ([`scouting`]). Teams that scout badly reach for
//!   busts and pass on gems, so leagues come out uneven, and a player who
//!   reads the ratings himself has an edge over every CPU board. This is
//!   the draft's difficulty, tuned once for everyone (P4).
//! - Plus a little noise (`NOISE` σ) so boards differ.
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

pub const ROUNDS: usize = 9;
const EMPTY: f32 = 45.0;
const DEPTH_FLOOR: f32 = 50.0;
const URGENCY: f32 = 4.0;
const NOISE: f32 = 1.5;
const SPECIALIST: f32 = 0.7;
/// An average starter's OVR: the bar a starting slot is measured against.
pub const STARTER_BAR: f32 = 66.0;
/// What a missing backup counts, in OVR points at a starting slot.
const MISSING_BACKUP: f32 = 3.0;
/// The range of team scouting spreads (OVR σ of the misjudgment).
const SCOUT_BEST: f32 = 3.0;
const SCOUT_WORST: f32 = 12.0;

/// A team's scouting spread (OVR σ), from its draw `u` in 0–1.
pub fn scouting(u: f32) -> f32 {
    SCOUT_BEST + (SCOUT_WORST - SCOUT_BEST) * u
}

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
}

impl Draft {
    /// A random first-round order, snaking.
    pub fn new(teams: usize, pool: Vec<u32>, rng: &mut Pcg32) -> Self {
        let mut first: Vec<usize> = (0..teams).collect();
        for i in (1..teams).rev() {
            let j = rng.below(i as u32 + 1) as usize;
            first.swap(i, j);
        }
        let mut order = Vec::with_capacity(teams * ROUNDS);
        for round in 0..ROUNDS {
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
        let teams = self.order.len() / ROUNDS;
        (self.picks.len() / teams.max(1)) as u8 + 1
    }
}

/// Whether `team` can take a player at `position` (under the cap).
pub fn allowed(roster: &[&Player], position: Position) -> bool {
    roster.iter().filter(|p| p.position == position).count() < team::cap(position)
}

/// How much `team` (its roster, its strategy) wants `prospect`, whom its
/// scouts see `misjudged` OVR off, with the rest of the pool for urgency.
/// `None` if it can't take him.
pub fn value(
    roster: &[&Player],
    strategy: Strategy,
    prospect: &Player,
    misjudged: f32,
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
    let ovr = f32::from(prospect.ovr()) + misjudged;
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
    let v = match strategy {
        Strategy::BestAvailable => ovr + 0.4 * upgrade + 0.2 * depth,
        Strategy::Positional => 0.5 * ovr + 1.2 * upgrade + 0.5 * depth,
        Strategy::Value => ovr * premium(position) + 0.7 * upgrade + 0.3 * depth,
    };
    Some(if specialist { SPECIALIST * v } else { v } + urgency)
}

/// The prospect `team` takes, seeing each one `misjudge(him)` OVR off.
pub fn choose(
    roster: &[&Player],
    strategy: Strategy,
    pool: &[&Player],
    misjudge: impl Fn(&Player) -> f32,
    rng: &mut Pcg32,
) -> Option<u32> {
    let mut best: Option<(f32, u32)> = None;
    for p in pool {
        let Some(v) = value(roster, strategy, p, misjudge(p), pool) else {
            continue;
        };
        let v = v + rng.normal() * NOISE;
        if best.is_none_or(|(b, _)| v > b) {
            best = Some((v, p.id));
        }
    }
    best.map(|(_, id)| id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snake_order_reverses_each_round() {
        let d = Draft::new(4, Vec::new(), &mut Pcg32::new(1, 1));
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
        let needy = value(&[&weak_qb], Strategy::Positional, &prospect, 0.0, &pool).unwrap();
        let set = value(&[&good_qb], Strategy::Positional, &prospect, 0.0, &pool).unwrap();
        assert!(needy > set + 5.0, "{needy} vs {set}");
        // At the cap, he can't be taken.
        let full = [&good_qb, &weak_qb, &good_qb];
        assert!(value(&full, Strategy::Positional, &prospect, 0.0, &pool).is_none());
    }
}
