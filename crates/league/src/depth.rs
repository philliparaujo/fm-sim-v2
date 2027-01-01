//! Depth charts: who starts and who's next, per position, and the sim
//! [`Squad`] a game is played with.
//!
//! - Auto by default: each position by OVR. The lines go by build
//!   ([`line_pattern`]): the defensive line end, tackle, tackle, end (and
//!   backups the same way, so rotation swaps an end for an end;
//!   `sim::wear`), the offensive line's best five start, lined up LT, LG,
//!   C, RG, RT by tackles, guards and centers (a spot nobody is built for
//!   takes the best left), and the backups the same way. A build is a
//!   default, not a rule: set by hand, anyone can play anywhere on his line.
//! - Overrides: a position's order set by hand ([`DepthChart::manual`]);
//!   players it doesn't list follow by OVR.
//! - The FB slot (O4) goes to the tight end after the formation's own
//!   (`sim::personnel`), unless the chart names a fullback (an RB or a TE).
//!   Two-back sets play the second RB.
//! - Two men go back for kickoffs, and the first also returns punts. Each
//!   is named, or picked automatically: the most dangerous ball carrier
//!   left (`return_score`) who isn't a top starter.
//! - Injured players (`Player::out`) are left out.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sim::personnel::Squad;
use sim::players::Position;

use crate::player::Player;
use crate::ratings::{Attr, Ratings, Style};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DepthChart {
    /// Hand-set orders (player ids, first starts).
    pub manual: BTreeMap<Position, Vec<u32>>,
    /// An RB or TE for the fullback slot.
    pub fullback: Option<u32>,
    /// The first kickoff returner, who also returns punts.
    pub returner: Option<u32>,
    #[serde(default)]
    pub returner2: Option<u32>,
}

/// Starters a position puts on the field (the top of the depth chart).
pub fn starting(position: Position) -> usize {
    crate::team::starters(position).len()
}

/// The builds a line's spots want, in depth-chart order (and again for the
/// backups): end, tackle, tackle, end; tackle, guard, center, guard,
/// tackle (LT, LG, C, RG, RT).
pub fn line_pattern(position: Position) -> Option<&'static [Style]> {
    match position {
        Position::Dl => Some(&[Style::Edge, Style::Interior, Style::Interior, Style::Edge]),
        Position::Ol => Some(&[
            Style::Tackle,
            Style::Guard,
            Style::Center,
            Style::Guard,
            Style::Tackle,
        ]),
        _ => None,
    }
}

/// A position's order: manual entries first, then the rest by OVR (each
/// line by its spots' builds, [`line_pattern`]). Includes injured players.
pub fn order(chart: &DepthChart, roster: &[&Player], position: Position) -> Vec<u32> {
    let mut group: Vec<&Player> = roster
        .iter()
        .copied()
        .filter(|p| p.position == position)
        .collect();
    group.sort_by_key(|p| (std::cmp::Reverse(p.ovr()), p.id));
    let manual: Vec<u32> = chart
        .manual
        .get(&position)
        .map(|m| {
            m.iter()
                .copied()
                .filter(|id| group.iter().any(|p| p.id == *id))
                .collect()
        })
        .unwrap_or_default();
    let rest: Vec<&Player> = group
        .into_iter()
        .filter(|p| !manual.contains(&p.id))
        .collect();
    let mut out = manual;
    match line_pattern(position) {
        Some(pattern) if out.is_empty() && position == Position::Ol => {
            // The best five start, wherever they're built to play; then
            // the starters and the backups each go in by build.
            let n = starting(position).min(rest.len());
            out.extend(arrange(&rest[..n], pattern));
            out.extend(arrange(&rest[n..], pattern));
        }
        Some(pattern) if out.is_empty() => {
            // Each spot takes the best player built for it, or the best
            // left if nobody is.
            let mut left = rest;
            for &want in pattern.iter().cycle() {
                if left.is_empty() {
                    break;
                }
                let at = left.iter().position(|p| p.style == Some(want)).unwrap_or(0);
                out.push(left.remove(at).id);
            }
        }
        _ => out.extend(rest.iter().map(|p| p.id)),
    }
    out
}

/// `players` (best first) in `pattern`'s spots: each spot the best player
/// built for it, then the spots nobody fits take who's left, best first.
fn arrange(players: &[&Player], pattern: &[Style]) -> Vec<u32> {
    let mut left: Vec<&Player> = players.to_vec();
    let mut spots: Vec<Option<u32>> = vec![None; players.len()];
    for (k, spot) in spots.iter_mut().enumerate() {
        let want = pattern[k % pattern.len()];
        if let Some(at) = left.iter().position(|p| p.style == Some(want)) {
            *spot = Some(left.remove(at).id);
        }
    }
    let mut rest = left.into_iter();
    spots
        .into_iter()
        .map(|s| {
            s.or_else(|| rest.next().map(|p| p.id))
                .expect("one player per spot")
        })
        .collect()
}

/// What makes a good returner, and each rating's share, by what each is
/// worth (`harness kicks`) with ball security leaned on: a return is more
/// often fumbled than run back 40 yards.
pub const RETURN_WEIGHTS: [(Attr, f32); 5] = [
    (Attr::Spd, 0.35),
    (Attr::Bsc, 0.25),
    (Attr::Jkm, 0.25),
    (Attr::Elu, 0.1),
    (Attr::Fld, 0.05),
];

/// How good a returner he'd be (0–1).
pub fn return_score(p: &Player) -> f32 {
    RETURN_WEIGHTS.iter().map(|&(a, w)| w * p.rating(a)).sum()
}

/// The two kickoff returners (the first also returns punts): each named,
/// or the best ball carrier left who isn't a top starter.
pub fn returners(chart: &DepthChart, roster: &[&Player]) -> [Option<u32>; 2] {
    let healthy = |id: u32| roster.iter().any(|p| p.id == id && p.out == 0);
    let first = chart.returner.filter(|&id| healthy(id));
    let second = chart
        .returner2
        .filter(|&id| healthy(id) && Some(id) != first);
    let mut taken: Vec<u32> = [first, second].into_iter().flatten().collect();
    for (position, top) in [(Position::Rb, 1), (Position::Wr, 2), (Position::Cb, 2)] {
        taken.extend(
            order(chart, roster, position)
                .into_iter()
                .filter(|&id| healthy(id))
                .take(top),
        );
    }
    let mut candidates: Vec<&Player> = roster
        .iter()
        .copied()
        .filter(|p| {
            p.out == 0
                && matches!(p.position, Position::Rb | Position::Wr | Position::Cb)
                && !taken.contains(&p.id)
        })
        .collect();
    candidates.sort_by(|a, b| {
        return_score(b)
            .total_cmp(&return_score(a))
            .then(a.id.cmp(&b.id))
    });
    let mut next = candidates.into_iter().map(|p| p.id);
    let first = first.or_else(|| next.next());
    [first, second.or_else(|| next.next())]
}

/// The squad for a game: healthy players in depth order, each with the
/// week's install `bonus`.
pub fn squad(chart: &DepthChart, roster: &[&Player], bonus: &Ratings) -> Squad {
    let find = |id: u32| roster.iter().find(|p| p.id == id).copied();
    let fullback = chart
        .fullback
        .and_then(find)
        .filter(|p| p.out == 0 && matches!(p.position, Position::Rb | Position::Te));
    let mut players = Vec::new();
    for position in Position::ALL {
        let ids: Vec<u32> = order(chart, roster, position)
            .into_iter()
            .filter(|&id| find(id).is_some_and(|p| p.out == 0))
            .collect();
        for id in ids {
            let p = find(id).expect("ordered from the roster");
            players.push((position, p.profile(bonus)));
        }
    }
    let [returner, returner2] =
        returners(chart, roster).map(|id| id.and_then(find).map(|p| p.profile(bonus)));
    Squad {
        players,
        returner,
        returner2,
        fullback: fullback.map(|f| f.id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::team;
    use sim::rng::Pcg32;

    fn roster() -> Vec<Player> {
        let mut rng = Pcg32::new(2, 2);
        let mut teams = team::identities(1, &mut rng);
        let mut id = 1;
        team::base_rosters(&mut teams, &mut id, &mut rng)
    }

    #[test]
    fn the_line_goes_end_tackle_tackle_end() {
        let players = roster();
        let r: Vec<&Player> = players.iter().collect();
        let line = order(&DepthChart::default(), &r, Position::Dl);
        let style = |id: u32| r.iter().find(|p| p.id == id).unwrap().style;
        let styles: Vec<_> = line.iter().map(|&id| style(id)).collect();
        assert_eq!(styles[0], Some(Style::Edge));
        assert_eq!(styles[1], Some(Style::Interior));
        assert_eq!(styles[2], Some(Style::Interior));
        assert_eq!(styles[3], Some(Style::Edge));
    }

    #[test]
    fn the_best_five_linemen_start_each_at_his_build() {
        let mut rng = Pcg32::new(3, 3);
        let mut id = 0;
        let mut man = |style: Style, q: f32| {
            id += 1;
            Player::generate(id, Position::Ol, Some(style), q, &mut rng)
        };
        // Two good tackles, a good guard, two good centers; a poor guard.
        let line = [
            man(Style::Tackle, 1.0),
            man(Style::Tackle, 0.9),
            man(Style::Guard, 1.0),
            man(Style::Center, 1.1),
            man(Style::Center, 0.8),
            man(Style::Guard, -2.0),
        ];
        let r: Vec<&Player> = line.iter().collect();
        let order = order(&DepthChart::default(), &r, Position::Ol);
        let style = |id: u32| r.iter().find(|p| p.id == id).unwrap().style.unwrap();
        // The poor guard sits; the second center plays guard.
        assert_eq!(order[5], 6);
        let spots: Vec<Style> = order[..5].iter().map(|&id| style(id)).collect();
        assert_eq!(spots[0], Style::Tackle);
        assert_eq!(spots[1], Style::Guard);
        assert_eq!(spots[2], Style::Center);
        assert_eq!(spots[3], Style::Center);
        assert_eq!(spots[4], Style::Tackle);
    }

    #[test]
    fn manual_order_and_fullback_and_injuries_shape_the_squad() {
        let mut players = roster();
        let wrs: Vec<u32> = players
            .iter()
            .filter(|p| p.position == Position::Wr)
            .map(|p| p.id)
            .collect();
        let te = players
            .iter()
            .find(|p| p.position == Position::Te)
            .unwrap()
            .id;
        let mut chart = DepthChart::default();
        chart.manual.insert(Position::Wr, vec![wrs[3], wrs[2]]);
        chart.fullback = Some(te);
        // The second listed receiver is hurt.
        players.iter_mut().find(|p| p.id == wrs[2]).unwrap().out = 1;
        let r: Vec<&Player> = players.iter().collect();
        let s = squad(&chart, &r, &[0.0; crate::ratings::ATTRS]);
        let ids = |pos: Position| -> Vec<u32> {
            s.players
                .iter()
                .filter(|(p, _)| *p == pos)
                .map(|(_, p)| p.id)
                .collect()
        };
        assert_eq!(ids(Position::Wr)[0], wrs[3]);
        assert!(!ids(Position::Wr).contains(&wrs[2]));
        assert_eq!(s.fullback, Some(te), "the named TE plays fullback");
        let fb = s.fill(&[sim::personnel::Role::Fb])[0];
        assert_eq!(fb.id, te);
        assert!(s.returner.is_some());
    }

    #[test]
    fn two_returners_go_back_and_a_named_one_keeps_his_spot() {
        let players = roster();
        let r: Vec<&Player> = players.iter().collect();
        let mut chart = DepthChart::default();
        let [Some(a), Some(b)] = returners(&chart, &r) else {
            panic!("two returners");
        };
        let score = |id: u32| return_score(r.iter().find(|p| p.id == id).unwrap());
        assert!(a != b && score(a) >= score(b));
        // Named second, the best returner leaves the first spot to the next.
        chart.returner2 = Some(a);
        assert_eq!(returners(&chart, &r), [Some(b), Some(a)]);
        // Named twice, he plays the first spot only.
        chart.returner = Some(a);
        assert_eq!(returners(&chart, &r), [Some(a), Some(b)]);
        // Both go back for a kickoff, in order; the first for a punt.
        let s = squad(&chart, &r, &[0.0; crate::ratings::ATTRS]);
        use sim::personnel::Role::Ret;
        let ids: Vec<u32> = s
            .reserves(&[Ret(Position::Rb), Ret(Position::Wr)])
            .iter()
            .map(|p| p.id)
            .collect();
        assert_eq!(ids, [a, b]);
        assert_eq!(s.reserves(&[Ret(Position::Wr)])[0].id, a);
    }
}
