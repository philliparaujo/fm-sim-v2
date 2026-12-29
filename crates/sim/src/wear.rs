//! Fatigue, rotation and injuries over a game (plan §5.6, D16).
//!
//! Fatigue: every player has an energy level, 1 fresh. Each snap on the
//! field costs `drain(position)` × his STAMINA multiplier
//! ([`Profile::drain`]) × the play's effort (kicks and kneels cost less).
//! Everyone gets `BREATHER` back between plays, players off the field
//! another `BENCH`, and the quarter and half breaks restore
//! `QUARTER_BREAK` and `HALFTIME`. Tired players are slower: top speed
//! loses `SPEED_COST` and acceleration and cutting `ACCEL_COST` of the
//! energy they're missing.
//!
//! Rotation follows the depth chart: a starter whose energy falls under
//! `sub_out(position)` comes off until he's back over `SUB_IN`. The first
//! fresh backup at his position takes his spot and he goes to the back of
//! the line, so the next personnel slot (RB2, the second TE, the FB, the
//! fourth WR) still goes to the next man, not to him. `STARTERS` counts
//! those slots: two RBs, three TEs (Y, U and the fullback). A named
//! fullback who is resting gives the slot back to the next TE. On the defensive line the backup comes
//! from the same kind of spot (ends for ends, tackles for tackles, by the
//! line's end-tackle-tackle-end order) and the two trade places. If every
//! backup is tired, a fresher man from a later starting slot moves up.
//! QBs, linemen and kickers don't rotate.
//!
//! Backs split the work by plan as well as by wind ([`TeamWear::back`]):
//! the first three on the depth chart aim for `BACK_SHARES` of the snaps,
//! the starter more (up to `LEAD_MOST`) the better he is than his backup.
//! The back in the game stays until another is owed `STINT` more snaps than
//! he is, so they come in series; a tired one always sits.
//!
//! Injuries (light, a toggle): each snap a player risks `SNAP_RISK` ×
//! `position_risk` × effort, plus `HIT_RISK` × the energy of each tackle
//! he's part of ([`crate::play::Impact`]); all of it × his DURABILITY
//! multiplier ([`Profile::fragility`]) × (1 + `FATIGUE_RISK` × missing
//! energy). An injured player is out for the game, and for 0–2 more weeks
//! (`WEEKS`). The next man on the depth chart steps in; a position with
//! nobody left borrows from a neighbor (`FALLBACK`).

use serde::{Deserialize, Serialize};

use crate::personnel::Squad;
use crate::players::Position;
use crate::rng::Pcg32;
use crate::skills::Profile;

const BREATHER: f32 = 0.004;
const BENCH: f32 = 0.02;
pub(crate) const QUARTER_BREAK: f32 = 0.08;
pub(crate) const HALFTIME: f32 = 0.35;
const SPEED_COST: f32 = 0.06;
const ACCEL_COST: f32 = 0.10;
const SUB_IN: f32 = 0.95;
const SNAP_RISK: f32 = 0.0003;
const HIT_RISK: f32 = 0.006;
const FATIGUE_RISK: f32 = 2.0;
/// Extra weeks out after the game an injury happens in, with their odds.
const WEEKS: [(u8, f32); 3] = [(0, 0.55), (1, 0.30), (2, 0.15)];
/// The backs' shares of the snaps, starter first; how much more the starter
/// gets per unit he's better than the next man (`back_quality`), and the
/// least and most he can.
const BACK_SHARES: [f32; 3] = [0.6, 0.3, 0.1];
const LEAD_PER_QUALITY: f32 = 0.8;
const LEAD_LEAST: f32 = 0.5;
const LEAD_MOST: f32 = 0.7;
/// Snaps another back must be owed over the one in the game to spell him.
const STINT: f32 = 4.0;
/// Starting slots per position: the ones rotation rests (the TEs are Y, U
/// and the fullback; backs have their own rotation).
const STARTERS: [(Position, usize); 10] = [
    (Position::Qb, 1),
    (Position::Wr, 3),
    (Position::Te, 3),
    (Position::Ol, 5),
    (Position::Dl, 4),
    (Position::Lb, 3),
    (Position::Cb, 3),
    (Position::S, 2),
    (Position::K, 1),
    (Position::P, 1),
];

/// Energy a snap on the field costs at full effort.
fn drain(p: Position) -> f32 {
    match p {
        Position::Qb => 0.004,
        Position::Rb => 0.026,
        Position::Wr => 0.011,
        Position::Te => 0.010,
        Position::Ol => 0.005,
        Position::Dl => 0.034,
        Position::Lb => 0.009,
        Position::Cb | Position::S => 0.008,
        Position::K | Position::P => 0.002,
    }
}

/// Energy under which a starter comes off (0: never).
fn sub_out(p: Position) -> f32 {
    match p {
        Position::Qb | Position::Ol | Position::K | Position::P => 0.0,
        Position::Rb => 0.86,
        Position::Wr | Position::Te | Position::Dl => 0.84,
        Position::Lb | Position::Cb | Position::S => 0.80,
    }
}

fn position_risk(p: Position) -> f32 {
    match p {
        Position::Rb => 1.4,
        Position::Te | Position::Lb => 1.2,
        Position::Dl | Position::S => 1.1,
        Position::Wr | Position::Ol | Position::Cb => 1.0,
        Position::Qb => 0.8,
        Position::K | Position::P => 0.2,
    }
}

/// Who fills in when a position has nobody healthy, in order.
fn fallback(p: Position) -> &'static [Position] {
    use Position::*;
    match p {
        Qb => &[Rb, Wr],
        Rb => &[Wr, Te, Cb],
        Wr => &[Cb, Rb, Te],
        Te => &[Ol, Rb, Dl],
        Ol => &[Dl, Te],
        Dl => &[Ol, Lb],
        Lb => &[S, Dl],
        Cb => &[S, Wr],
        S => &[Cb, Lb],
        K => &[P, Wr],
        P => &[K, Wr],
    }
}

/// Fatigue and injuries in a game; both off for exhibitions.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wear {
    pub fatigue: bool,
    pub injuries: bool,
    /// Each team's energy at kickoff (a hard practice week starts lower).
    pub fresh: [f32; 2],
}

impl Wear {
    pub const OFF: Wear = Wear {
        fatigue: false,
        injuries: false,
        fresh: [1.0; 2],
    };

    pub const ON: Wear = Wear {
        fatigue: true,
        injuries: true,
        fresh: [1.0; 2],
    };
}

/// A player hurt in a game.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Injury {
    pub team: usize,
    pub id: u32,
    pub position: Position,
    pub period: u8,
    /// Seconds left in the period.
    pub clock: f32,
    /// Weeks out after this game.
    pub weeks: u8,
}

/// One team's energy, rest and injuries, per squad entry.
#[derive(Clone, Debug)]
pub(crate) struct TeamWear {
    pub energy: Vec<f32>,
    pub resting: Vec<bool>,
    pub hurt: Vec<bool>,
    /// Snaps each back has played, and the one in the game.
    back_snaps: Vec<u32>,
    last_back: Option<usize>,
}

impl TeamWear {
    pub fn new(players: usize, fresh: f32) -> Self {
        Self {
            energy: vec![fresh.clamp(0.0, 1.0); players],
            resting: vec![false; players],
            hurt: vec![false; players],
            back_snaps: vec![0; players],
            last_back: None,
        }
    }

    /// After a snap: the players on the field (squad indices) tire, the
    /// rest recover.
    pub fn after_snap(&mut self, squad: &Squad, on: &[usize], effort: f32) {
        let backs = |i: &usize| squad.players[*i].0 == Position::Rb;
        if effort >= 1.0 && on.iter().any(&backs) {
            // With two on the field, the series is still the first one's.
            if !self.last_back.is_some_and(|i| on.contains(&i)) {
                self.last_back = on.iter().copied().find(|i| backs(i));
            }
            for i in on.iter().filter(|i| backs(i)) {
                self.back_snaps[*i] += 1;
            }
        }
        for (i, (position, profile)) in squad.players.iter().enumerate() {
            let e = &mut self.energy[i];
            if on.contains(&i) {
                *e -= drain(*position) * profile.drain * effort;
            } else {
                *e += BENCH * profile.recovery;
            }
            *e = (*e + BREATHER * profile.recovery).clamp(0.0, 1.0);
            if self.resting[i] {
                self.resting[i] = *e < SUB_IN;
            } else {
                self.resting[i] = *e < sub_out(*position);
            }
        }
    }

    /// A break in the game: each player gets `amount` back, scaled by his
    /// recovery.
    pub fn rest(&mut self, squad: &Squad, amount: f32) {
        for (e, (_, profile)) in self.energy.iter_mut().zip(&squad.players) {
            *e = (*e + amount * profile.recovery).min(1.0);
        }
    }

    /// Which of the healthy backs (squad indices, in depth order) takes the
    /// next snap (see the module header).
    fn back(&self, squad: &Squad, backs: &[usize]) -> Option<usize> {
        let plan = &backs[..backs.len().min(BACK_SHARES.len())];
        let mut shares = BACK_SHARES;
        if let [first, second, ..] = plan {
            let quality = |i: usize| back_quality(&squad.players[i].1);
            let lead = (BACK_SHARES[0] + LEAD_PER_QUALITY * (quality(*first) - quality(*second)))
                .clamp(LEAD_LEAST, LEAD_MOST);
            for s in &mut shares[1..] {
                *s *= (1.0 - lead) / (1.0 - BACK_SHARES[0]);
            }
            shares[0] = lead;
        }
        let planned: f32 = shares[..plan.len()].iter().sum();
        let played: u32 = plan.iter().map(|&i| self.back_snaps[i]).sum();
        let owed =
            |k: usize| shares[k] / planned * (played + 1) as f32 - self.back_snaps[plan[k]] as f32;
        let fresh = |k: &usize| !self.resting[plan[*k]];
        let next = (0..plan.len())
            .filter(fresh)
            .max_by(|&a, &b| owed(a).total_cmp(&owed(b)).then(b.cmp(&a)));
        let stays = (0..plan.len())
            .filter(fresh)
            .find(|&k| self.last_back == Some(plan[k]));
        match (stays, next) {
            (Some(s), Some(n)) if owed(n) < owed(s) + STINT => Some(plan[s]),
            (_, n) => n.map(|k| plan[k]),
        }
    }

    /// The squad to play the next snap with: healthy players in depth
    /// order with tired starters swapped out (`fatigue`), physical
    /// profiles scaled by energy.
    pub fn lineup(&self, squad: &Squad, fatigue: bool) -> Squad {
        let mut groups: Vec<Vec<usize>> = Position::ALL
            .iter()
            .map(|&p| {
                (0..squad.players.len())
                    .filter(|&i| squad.players[i].0 == p && !self.hurt[i])
                    .collect()
            })
            .collect();
        if fatigue {
            let g = &mut groups[Position::Rb as usize];
            if let Some(lead) = self.back(squad, g) {
                // Then the fresh ones, and the tired ones last.
                g.sort_by_key(|&i| (i != lead, self.resting[i]));
            }
            for (p, starters) in STARTERS {
                let g = &mut groups[p as usize];
                for k in 0..starters.min(g.len()) {
                    if !self.resting[g[k]] {
                        continue;
                    }
                    let edge = |k: usize| p != Position::Dl || k.is_multiple_of(4) || k % 4 == 3;
                    let fresh = |j: &usize| !self.resting[g[*j]];
                    let pick = (starters..g.len())
                        .filter(fresh)
                        .find(|&j| edge(j) == edge(k))
                        .or_else(|| (starters..g.len()).find(fresh));
                    match pick {
                        Some(j) if p == Position::Dl => g.swap(k, j),
                        Some(j) => {
                            let backup = g.remove(j);
                            let tired = std::mem::replace(&mut g[k], backup);
                            g.push(tired);
                        }
                        None => {
                            if let Some(j) = (k + 1..starters.min(g.len())).find(fresh) {
                                g.swap(k, j);
                            }
                        }
                    }
                }
            }
        }
        // Positions short of bodies borrow a neighbor's spare; one with
        // nobody at all shares a neighbor's last man (the punter kicks).
        for (p, need) in Squad::DEPTH {
            while groups[p as usize].len() < need {
                let spare = fallback(p)
                    .iter()
                    .find(|&&q| groups[q as usize].len() > need_of(q));
                if let Some(&q) = spare {
                    let i = groups[q as usize].pop().expect("has a spare");
                    groups[p as usize].push(i);
                    continue;
                }
                if groups[p as usize].is_empty() {
                    let shared = fallback(p)
                        .iter()
                        .find_map(|&q| groups[q as usize].last().copied());
                    if let Some(i) = shared {
                        groups[p as usize].push(i);
                    }
                }
                break;
            }
        }
        let mut players = Vec::with_capacity(squad.players.len());
        for (k, g) in groups.iter().enumerate() {
            for &i in g {
                let profile = squad.players[i].1;
                let profile = if fatigue {
                    tired(profile, self.energy[i])
                } else {
                    profile
                };
                players.push((Position::ALL[k], profile));
            }
        }
        let able = |r: Profile| {
            let i = squad.players.iter().position(|(_, p)| p.id == r.id);
            match i {
                Some(i) if self.hurt[i] => None,
                Some(i) if fatigue => Some(tired(r, self.energy[i])),
                _ => Some(r),
            }
        };
        let returner = squad.returner.and_then(able);
        let returner2 = squad.returner2.and_then(able);
        // A named fullback who is hurt or resting gives the slot back to
        // the next tight end.
        let fullback = squad.fullback.filter(|&id| {
            squad
                .players
                .iter()
                .position(|(_, p)| p.id == id)
                .is_some_and(|i| !self.hurt[i] && !(fatigue && self.resting[i]))
        });
        Squad {
            players,
            returner,
            returner2,
            fullback,
        }
    }

    /// Chance that player `i` is hurt on a snap with this effort and these
    /// tackle impacts.
    pub fn injury_chance(&self, squad: &Squad, i: usize, effort: f32, impact: f32) -> f32 {
        let (position, profile) = &squad.players[i];
        let missing = 1.0 - self.energy[i];
        (SNAP_RISK * position_risk(*position) * effort + HIT_RISK * impact)
            * profile.fragility
            * (1.0 + FATIGUE_RISK * missing)
    }
}

/// How good a back is with the ball, about 0–1.
fn back_quality(p: &Profile) -> f32 {
    let s = &p.skills;
    (s.vision + s.juke + s.truck) / 6.0 + 0.5 * (p.phys.speed - 8.6) / 2.0
}

fn need_of(p: Position) -> usize {
    Squad::DEPTH
        .iter()
        .find(|(q, _)| *q == p)
        .map_or(0, |(_, n)| *n)
}

fn tired(mut profile: Profile, energy: f32) -> Profile {
    let missing = 1.0 - energy;
    profile.phys.speed *= 1.0 - SPEED_COST * missing;
    let a = 1.0 - ACCEL_COST * missing;
    profile.phys.accel *= a;
    profile.phys.cut *= a;
    profile
}

/// Weeks out after the game for a new injury, for a player of this
/// `severity` (his toughness: 1 is average, more is longer).
pub(crate) fn weeks_out(rng: &mut Pcg32, severity: f32) -> u8 {
    let mut u = rng.next_f32() * severity;
    for (w, p) in WEEKS {
        if u < p {
            return w;
        }
        u -= p;
    }
    WEEKS[WEEKS.len() - 1].0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn squad() -> Squad {
        Squad::placeholder(&mut Pcg32::new(3, 3))
    }

    #[test]
    fn a_tired_starter_rests_and_a_backup_takes_his_place() {
        let s = squad();
        let mut w = TeamWear::new(s.players.len(), 1.0);
        let rb1 = s
            .players
            .iter()
            .position(|(p, _)| *p == Position::Rb)
            .unwrap();
        for _ in 0..12 {
            w.after_snap(&s, &[rb1], 1.0);
        }
        assert!(w.resting[rb1], "energy {}", w.energy[rb1]);
        let l = w.lineup(&s, true);
        let backs: Vec<u32> = l
            .players
            .iter()
            .filter(|(p, _)| *p == Position::Rb)
            .map(|(_, p)| p.id)
            .collect();
        let rb2 = s.players[rb1 + 1].1.id;
        assert_eq!(backs, [rb2, s.players[rb1].1.id], "the backup starts");
        let rested = l
            .players
            .iter()
            .find(|(_, p)| p.id == s.players[rb1].1.id)
            .unwrap();
        assert!(rested.1.phys.speed < s.players[rb1].1.phys.speed);
        // Off the field he recovers and goes back in.
        for _ in 0..10 {
            w.after_snap(&s, &[], 1.0);
        }
        assert!(!w.resting[rb1]);
    }

    #[test]
    fn a_tired_back_goes_to_the_back_of_the_line() {
        let mut s = squad();
        let rb1 = s
            .players
            .iter()
            .position(|(p, _)| *p == Position::Rb)
            .unwrap();
        let mut third = s.players[rb1].1;
        third.id = 9_999;
        s.players.insert(rb1 + 2, (Position::Rb, third));
        let (starter, second) = (s.players[rb1].1.id, s.players[rb1 + 1].1.id);
        let mut w = TeamWear::new(s.players.len(), 1.0);
        for _ in 0..12 {
            w.after_snap(&s, &[rb1], 1.0);
        }
        let backs: Vec<u32> = w
            .lineup(&s, true)
            .players
            .iter()
            .filter(|(p, _)| *p == Position::Rb)
            .map(|(_, p)| p.id)
            .collect();
        assert_eq!(backs, [second, 9_999, starter]);
    }

    #[test]
    fn backs_split_the_snaps() {
        let mut s = squad();
        let rb1 = s
            .players
            .iter()
            .position(|(p, _)| *p == Position::Rb)
            .unwrap();
        s.players[rb1 + 1].1 = Profile {
            id: 9_998,
            ..s.players[rb1].1
        };
        let third = Profile {
            id: 9_999,
            ..s.players[rb1].1
        };
        s.players.insert(rb1 + 2, (Position::Rb, third));
        let mut w = TeamWear::new(s.players.len(), 1.0);
        let mut n = [0u32; 3];
        for _ in 0..600 {
            let l = w.lineup(&s, true);
            let id = l
                .players
                .iter()
                .find(|(p, _)| *p == Position::Rb)
                .unwrap()
                .1
                .id;
            let k = s.players.iter().position(|(_, p)| p.id == id).unwrap();
            n[k - rb1] += 1;
            w.after_snap(&s, &[k], 1.0);
        }
        // The plan is 360, 180 and 60; with a snap every time and no drives
        // off, the starter tires and gives a few up.
        assert!((300..=390).contains(&n[0]), "{n:?}");
        assert!((150..=220).contains(&n[1]), "{n:?}");
        assert!((30..=100).contains(&n[2]), "{n:?}");
    }

    #[test]
    fn an_injured_kicker_is_replaced_by_the_punter() {
        let s = squad();
        let mut w = TeamWear::new(s.players.len(), 1.0);
        let k = s
            .players
            .iter()
            .position(|(p, _)| *p == Position::K)
            .unwrap();
        let punter = s
            .players
            .iter()
            .find(|(p, _)| *p == Position::P)
            .unwrap()
            .1
            .id;
        w.hurt[k] = true;
        let l = w.lineup(&s, false);
        let kicker = l.players.iter().find(|(p, _)| *p == Position::K).unwrap();
        assert_eq!(kicker.1.id, punter);
        let punters = l.players.iter().filter(|(p, _)| *p == Position::P).count();
        assert_eq!(punters, 1, "he still punts");
    }

    #[test]
    fn injury_weeks_follow_their_odds() {
        let mut rng = Pcg32::new(1, 2);
        let mut n = [0; 3];
        for _ in 0..10_000 {
            n[usize::from(weeks_out(&mut rng, 1.0))] += 1;
        }
        assert!((5200..5800).contains(&n[0]), "{n:?}");
        assert!((1300..1700).contains(&n[2]), "{n:?}");
    }
}
