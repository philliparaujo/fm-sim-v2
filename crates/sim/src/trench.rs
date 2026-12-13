//! Blocks (plan §5.4): every engagement between a blocker and a defender is
//! a contest, played in reps at the decision rate (10 Hz).
//!
//! - The contest's state is the defender's `edge`: his progress toward
//!   beating the block. Negative means the blocker controls him. At 1 he
//!   wins: he has got past the blocker's hip (his goal has been working him
//!   around the blocker's shoulder as `edge` grew, so he is already there;
//!   nothing teleports) and is free.
//! - Each rep adds a random gain. Its mean is `DRIFT` (blockers tire, so
//!   long reps favor the rusher) plus `SKILL` × (the move's skill − the
//!   blocker's skill) plus `PHYS` × a physical edge the move uses
//!   (acceleration for a speed rush, cut for a spin, force for a bull
//!   rush). Its spread depends on the move ([`RushMove::shape`]): a spin
//!   wins or loses big.
//! - The blocker's punch sets the starting `edge` (`PUNCH`). A second
//!   blocker on the same defender (a double team, or a free lineman
//!   helping) scales the defender's gains by `HELP_SCALE` and drags them by
//!   `HELP_DRAG`; a back's chip knocks `CHIP` off once.
//! - Pass rush moves: speed rush, bull rush, rip, swim, spin. A rusher
//!   starts with one that suits him and where he lines up, and switches to
//!   a counter when it stalls (`edge` falls `STALL` below its best for the
//!   move).
//! - The pocket collapses: every engaged rusher drives his blocker back
//!   toward the QB at `ADVANCE` yards/s, a bull rusher faster by
//!   `BULL_PUSH` × his power advantage. As `edge` grows the rusher works
//!   round the blocker's shoulder faster (`ROUND_SPEED`) and the blocker
//!   gives up that side (`GIVE`).
//! - Pass sets: a blocker meets his man between him and the QB
//!   (`SET_CONTACT`), then absorbs rather than drives (`SET_ABSORB`),
//!   mirroring where the rusher is going (`MIRROR_LEAD`), never closer to
//!   the line than his set depth (`SET_TACKLE`, `SET_INSIDE`). In a draw's
//!   set he takes the rusher's inside and rides him upfield instead.
//! - Run blocks use the same contest with `shed` against `run_block`
//!   (`RUN_DRIFT`, `RUN_SPREAD`). A defender sheds faster when the ball
//!   carrier comes near him (`NEAR_BALL`). The run blocker comes off the
//!   ball faster than the defender holds his spot (`FIRE` over `HOLD`), and
//!   faster again while he's winning (`DRIVE`), so the line moves.
//! - A pass contest becomes a run contest once the rusher stops rushing (he
//!   has read a draw, or the ball is gone).
//!
//! Tuning knobs are the constants below; player knobs are the trench skills
//! in [`crate::skills::Skills`].

use crate::math::{Vec2, side_sign};
use crate::personnel::Role;
use crate::play::{BlockKind, Job, Play};
use crate::playbook::RunScheme;
use crate::players::{DEFENSE, Goal, Position, Side};

/// Mean `edge` gain per rep at even skill, and per unit of skill advantage.
const DRIFT: f32 = 0.022;
const SKILL: f32 = 0.12;
/// Per unit of the move's physical advantage (a ratio, about ±0.3).
const PHYS: f32 = 0.1;
/// Starting `edge` for a blocker of `pass_block` 0 (better blockers punch
/// the rusher back further: down to −`PUNCH` at 1), and its spread.
const PUNCH: f32 = 0.5;
const PUNCH_SPREAD: f32 = 0.15;
/// The most a blocker can bank against a rusher.
const FLOOR: f32 = -0.6;
/// A second blocker on the defender.
const HELP_SCALE: f32 = 0.35;
const HELP_DRAG: f32 = 0.06;
/// A back's chip on his way out.
pub(crate) const CHIP: f32 = 0.35;
/// How far `edge` falls below its best for the move before he counters,
/// after at least `STALL_REPS` reps on it.
const STALL: f32 = 0.2;
const STALL_REPS: u8 = 5;
/// How fast an engaged rusher drives his blocker toward the QB (yards/s):
/// everyone a little, a bull rusher more for each unit of advantage.
const ADVANCE: f32 = 1.0;
const BULL_PUSH: f32 = 2.2;
/// How much faster (yards/s) a rusher works round the blocker per unit of
/// `edge` he has gained, and how much ground the blocker gives up on that
/// side (yards at `edge` 1).
const ROUND_SPEED: f32 = 2.5;
const GIVE: f32 = 0.8;
/// How far behind the line (yards) a tackle and an interior lineman set.
const SET_TACKLE: f32 = 1.5;
const SET_INSIDE: f32 = 0.7;
/// How far in front of the rusher (toward the QB) the blocker aims: inside
/// two body radii to meet him rather than backpedal ahead of him; once
/// engaged, just outside them, so he absorbs the rush instead of driving
/// into it (the rusher sets the pace the pocket gives).
const SET_CONTACT: f32 = 0.6;
const SET_ABSORB: f32 = 0.9;
/// Seconds of the rusher's run a blocker mirrors ahead.
const MIRROR_LEAD: f32 = 0.25;
/// Run blocks.
const RUN_DRIFT: f32 = -0.01;
const RUN_SPREAD: f32 = 0.16;
const NEAR_BALL: f32 = 0.15;
const NEAR_BALL_RANGE: f32 = 2.5;
/// How fast an engaged run defender fights toward his spot, how much
/// faster a run blocker comes off the ball (he knows the snap count), and
/// how much faster again a winning blocker drives him (yards/s).
const HOLD: f32 = 0.6;
const FIRE: f32 = 0.8;
const DRIVE: f32 = 1.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RushMove {
    Speed,
    Bull,
    Rip,
    Swim,
    Spin,
}

impl RushMove {
    pub(crate) fn label(self) -> &'static str {
        match self {
            RushMove::Speed => "speed rush",
            RushMove::Bull => "bull rush",
            RushMove::Rip => "rip",
            RushMove::Swim => "swim",
            RushMove::Spin => "spin",
        }
    }

    /// Spread of a rep's gain, and an adjustment to its mean.
    fn shape(self) -> (f32, f32) {
        match self {
            RushMove::Speed => (0.13, 0.0),
            RushMove::Bull => (0.08, -0.01),
            RushMove::Rip | RushMove::Swim => (0.14, 0.0),
            RushMove::Spin => (0.22, -0.03),
        }
    }

    fn counter(self, inside_option: bool) -> RushMove {
        match self {
            RushMove::Speed if inside_option => RushMove::Spin,
            RushMove::Speed => RushMove::Rip,
            RushMove::Bull => RushMove::Swim,
            RushMove::Rip | RushMove::Swim | RushMove::Spin => RushMove::Bull,
        }
    }

    /// Which way he works around the blocker: +1 toward his rush lane, −1
    /// back inside (a spin comes back across the blocker's face).
    fn side(self) -> f32 {
        match self {
            RushMove::Spin => -1.0,
            _ => 1.0,
        }
    }
}

/// One block in progress, keyed by the defender.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Contest {
    pub blocker: usize,
    pub pass: bool,
    pub edge: f32,
    pub mv: RushMove,
    best: f32,
    reps: u8,
    /// Yards/s the rusher drives the blocker back this rep.
    pub advance: f32,
    pub helper: Option<usize>,
    pub chipped: bool,
    /// Lateral side (+y or −y) the defender is working toward.
    pub lane: f32,
}

/// Starts the contest when `b` and `d` come together.
pub(crate) fn engage(p: &mut Play, b: usize, d: usize) -> Contest {
    let pass = matches!(
        p.job[b],
        Job::Block {
            kind: BlockKind::Pass,
            ..
        }
    ) && matches!(p.job[d], Job::Rush { .. });
    let sk_b = p.players.skills[b];
    let sk_d = p.players.skills[d];
    let pb = if pass {
        sk_b.pass_block
    } else {
        sk_b.run_block
    };
    let edge = -PUNCH * pb + p.rng.normal() * PUNCH_SPREAD;
    let lane = match p.job[d] {
        Job::Rush { lane, .. } => lane,
        _ => side_sign(p.players.pos[d].y - p.players.pos[b].y),
    };
    let mv = if pass {
        first_move(p, b, d, sk_d.power, sk_d.finesse)
    } else {
        RushMove::Bull
    };
    Contest {
        blocker: b,
        pass,
        edge,
        mv,
        best: edge,
        reps: 0,
        advance: ADVANCE,
        helper: None,
        chipped: false,
        lane,
    }
}

/// An edge rusher (lined up outside his blocker) leans on speed; an
/// interior one on power. Better power or finesse tilts the choice.
fn first_move(p: &mut Play, b: usize, d: usize, power: f32, finesse: f32) -> RushMove {
    let outside = (p.players.pos[d].y - p.ball_y()).abs() > (p.players.pos[b].y - p.ball_y()).abs();
    let lean = (power - finesse) * 0.5;
    let roll = p.rng.next_f32();
    if outside {
        let bull = 0.2 + lean.max(0.0);
        if roll < bull {
            RushMove::Bull
        } else if roll < bull + 0.25 {
            RushMove::Rip
        } else {
            RushMove::Speed
        }
    } else {
        let bull = 0.45 + lean;
        if roll < bull {
            RushMove::Bull
        } else if roll < bull + 0.3 {
            RushMove::Swim
        } else {
            RushMove::Rip
        }
    }
}

/// One rep of every contest; returns the defenders who beat their blocks.
pub(crate) fn reps(p: &mut Play) -> Vec<usize> {
    let mut won = Vec::new();
    for d in DEFENSE {
        let Some(mut c) = p.contest[d] else {
            continue;
        };
        let b = c.blocker;
        if c.pass && !matches!(p.job[d], Job::Rush { .. }) {
            // He has read the draw: it's a run block now.
            c.pass = false;
        }
        let (sk_b, sk_d) = (p.players.skills[b], p.players.skills[d]);
        let (ph_b, ph_d) = (p.players.phys[b], p.players.phys[d]);
        let force = (ph_d.force() - ph_b.force()) / (ph_d.force() + ph_b.force());
        let mut gain = if c.pass {
            let (skill, phys) = match c.mv {
                RushMove::Speed => (sk_d.finesse, (ph_d.accel - ph_b.accel) / ph_b.accel),
                RushMove::Bull => (sk_d.power, force * 2.0),
                RushMove::Rip | RushMove::Swim => (sk_d.finesse, force),
                RushMove::Spin => (sk_d.finesse, (ph_d.cut - ph_b.cut) / ph_b.cut),
            };
            let (spread, bias) = c.mv.shape();
            let mean = DRIFT + bias + SKILL * (skill - sk_b.pass_block) + PHYS * phys;
            c.advance = ADVANCE;
            if c.mv == RushMove::Bull {
                c.advance +=
                    BULL_PUSH * (0.1 + force * 2.0 + sk_d.power - sk_b.pass_block).max(0.0);
            }
            mean + spread * p.rng.normal()
        } else {
            let mut mean = RUN_DRIFT + SKILL * (sk_d.shed - sk_b.run_block) + PHYS * force * 2.0;
            if let Some(h) = p.holder
                && Side::of(h) == Side::Offense
                && p.players.pos[h].distance(p.players.pos[d]) < NEAR_BALL_RANGE
            {
                mean += NEAR_BALL;
            }
            mean + RUN_SPREAD * p.rng.normal()
        };
        if c.helper.is_some() {
            gain = gain.min(gain * HELP_SCALE) - HELP_DRAG;
        }
        c.edge = (c.edge + gain).max(FLOOR);
        c.reps = c.reps.saturating_add(1);
        if c.edge > c.best {
            c.best = c.edge;
        }
        if c.pass && c.reps >= STALL_REPS && c.edge < c.best - STALL {
            let inside = p.players.position[d] == Position::Dl;
            c.mv = c.mv.counter(inside && p.rng.chance(0.5));
            c.best = c.edge;
            c.reps = 0;
        }
        p.contest[d] = Some(c);
        if c.edge >= 1.0 {
            won.push(d);
        }
    }
    won
}

/// A free blocker beside a teammate's block lends a hand (a double team),
/// except in a draw's pass set, which invites the rush.
pub(crate) fn help(p: &mut Play) {
    let draw_set = p.scheme == Some(RunScheme::Draw) && p.holder == Some(p.qb);
    for d in DEFENSE {
        let Some(mut c) = p.contest[d] else {
            continue;
        };
        if draw_set {
            c.helper = None;
            p.contest[d] = Some(c);
            continue;
        }
        if let Some(h) = c.helper {
            let still = p.engaged[h].is_none()
                && matches!(p.job[h], Job::Block { target: None, .. })
                && p.players.pos[h].distance(p.players.pos[d]) < 2.0;
            if !still {
                c.helper = None;
            }
        }
        if c.helper.is_none() {
            c.helper = (0..11).find(|&o| {
                o != c.blocker
                    && p.engaged[o].is_none()
                    && matches!(p.job[o], Job::Block { target: None, .. })
                    && p.players.pos[o].distance(p.players.pos[d]) < 1.6
            });
        }
        p.contest[d] = Some(c);
    }
}

/// Speed and acceleration scales for an engaged player this tick.
pub(crate) fn scales(p: &Play, i: usize) -> (f32, f32) {
    let (d, c) = match Side::of(i) {
        Side::Defense => match p.contest[i] {
            Some(c) => (i, c),
            None => return (0.4, 0.8),
        },
        Side::Offense => match p.engaged[i].and_then(|d| p.contest[d].map(|c| (d, c))) {
            Some(dc) => dc,
            None => return (0.4, 0.8),
        },
    };
    let top = p.players.phys[i].speed.max(1.0);
    if c.pass {
        if i == d {
            ((c.advance + 0.4 + ROUND_SPEED * c.edge.max(0.0)) / top, 0.8)
        } else {
            (0.7, 1.0)
        }
    } else {
        let winning = (-c.edge).max(0.0);
        if i == d {
            ((HOLD + 1.5 * c.edge.max(0.0)) / top, 0.8)
        } else {
            ((HOLD + FIRE + DRIVE * winning) / top, 1.0)
        }
    }
}

/// Where an engaged pass rusher pushes: into his blocker and around the
/// shoulder on his move's side, further round as he gains the edge.
pub(crate) fn rush_goal(p: &Play, c: &Contest, qb: Vec2) -> Goal {
    let b = p.players.pos[c.blocker];
    let to_qb = (qb - b).normalized_or_zero();
    let lateral = across(to_qb, c.lane * c.mv.side());
    let round = 0.35 + 0.65 * c.edge.clamp(0.0, 1.0);
    Goal::through(b + to_qb * 0.6 + lateral * round)
}

/// The unit vector across `dir` whose y has the sign of `side`.
fn across(dir: Vec2, side: f32) -> Vec2 {
    let perp = Vec2::new(-dir.y, dir.x);
    if perp.y * side < 0.0 { -perp } else { perp }
}

/// Where a pass blocker sets: between his man and the QB, giving up the
/// rusher's side as the rusher gains the edge, never back into the QB. In a
/// draw's set he takes the rusher's inside instead and rides him upfield
/// past the mesh, opening the middle.
pub(crate) fn pass_set(p: &Play, b: usize, d: usize, qb: Vec2) -> Goal {
    // Mirror: play where the rusher is going, not where he is.
    let them = p.players.pos[d] + p.players.vel[d] * MIRROR_LEAD;
    let draw_set = p.scheme == Some(RunScheme::Draw) && p.holder == Some(p.qb);
    let to_qb = if draw_set {
        Vec2::new(-0.4, side_sign(p.ball_y() - them.y)).normalized_or_zero()
    } else {
        (qb - them).normalized_or_zero()
    };
    let in_block = p.contest[d].is_some_and(|c| c.blocker == b);
    let mut spot = them + to_qb * if in_block { SET_ABSORB } else { SET_CONTACT };
    if let Some(c) = p.contest[d]
        && c.blocker == b
    {
        // Losing the edge: the rusher is getting round him on that side.
        spot -= across(to_qb, c.lane * c.mv.side()) * (GIVE * c.edge.clamp(0.0, 1.0));
    }
    let set = if matches!(p.roles[b], Role::Lt | Role::Rt) {
        SET_TACKLE
    } else {
        SET_INSIDE
    };
    spot.x = spot.x.min(p.los_x() - set);
    if spot.distance(qb) < 1.5 {
        spot = qb + (spot - qb).normalized_or_zero() * 1.5;
    }
    Goal::arrive(spot)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::EventKind;
    use crate::personnel::{DefPackage, Squad};
    use crate::play::PlaySetup;
    use crate::playbook::{Coverage, DefenseCall, OffenseCall, OffensePlay};
    use crate::rng::Pcg32;
    use crate::units::{FIELD_WIDTH, yard_line_to_x};

    fn pass_play(seed: u64) -> Play {
        let mut rng = Pcg32::derive(seed, 7);
        let squads = [Squad::placeholder(&mut rng), Squad::placeholder(&mut rng)];
        let offense = OffenseCall {
            formation: 0,
            play: OffensePlay::Pass { concept: 0 },
        };
        let defense = DefenseCall {
            package: DefPackage::Nickel,
            coverage: Coverage::Cover3,
        };
        let setup = PlaySetup::new(
            yard_line_to_x(30.0),
            FIELD_WIDTH / 2.0,
            offense,
            defense,
            &squads[0],
            &squads[1],
        );
        Play::new(setup, rng)
    }

    /// Sets every lineman's pass-block skill and every rusher's moves.
    fn rate(p: &mut Play, blockers: f32, rushers: f32) {
        for i in 0..p.players.len() {
            let s = &mut p.players.skills[i];
            match p.players.position[i] {
                Position::Ol => s.pass_block = blockers,
                Position::Dl => (s.power, s.finesse) = (rushers, rushers),
                _ => {}
            }
        }
    }

    fn rush_wins(p: &Play) -> usize {
        p.events
            .iter()
            .filter(|e| matches!(e.kind, EventKind::BeatBlock { .. }))
            .count()
    }

    #[test]
    fn better_rushers_win_more() {
        let (mut strong, mut weak) = (0, 0);
        for seed in 0..60 {
            let mut p = pass_play(seed);
            rate(&mut p, 0.1, 0.9);
            p.run();
            strong += rush_wins(&p);
            let mut p = pass_play(seed);
            rate(&mut p, 0.9, 0.1);
            p.run();
            weak += rush_wins(&p);
        }
        assert!(
            strong > 2 * weak,
            "{strong} wins for strong rushers, {weak} for weak"
        );
    }

    /// A contest between the center and the nearest defensive lineman.
    fn center_on_tackle(seed: u64) -> (Play, usize) {
        let mut p = pass_play(seed);
        let c = 2;
        let d = DEFENSE
            .filter(|&d| p.players.position[d] == Position::Dl)
            .min_by(|&a, &b| {
                p.players.pos[a]
                    .distance(p.players.pos[c])
                    .total_cmp(&p.players.pos[b].distance(p.players.pos[c]))
            })
            .expect("a front has linemen");
        let contest = engage(&mut p, c, d);
        p.engaged[c] = Some(d);
        p.engaged[d] = Some(c);
        p.contest[d] = Some(contest);
        (p, d)
    }

    #[test]
    fn a_double_team_holds_the_defender_back() {
        let (mut alone, mut doubled) = (0.0, 0.0);
        for seed in 0..40 {
            let (mut p, d) = center_on_tackle(seed);
            let mut q = p.clone();
            if let Some(c) = &mut q.contest[d] {
                c.helper = Some(1);
            }
            for _ in 0..15 {
                reps(&mut p);
                reps(&mut q);
            }
            alone += p.contest[d].map_or(1.0, |c| c.edge);
            doubled += q.contest[d].map_or(1.0, |c| c.edge);
        }
        assert!(
            doubled < alone - 4.0,
            "edge summed over 40 reps: {doubled} doubled, {alone} alone"
        );
    }

    #[test]
    fn a_stronger_bull_rush_drives_the_blocker_back_faster() {
        let (mut p, d) = center_on_tackle(3);
        p.players.skills[d].power = 1.0;
        p.players.skills[2].pass_block = 0.0;
        if let Some(c) = &mut p.contest[d] {
            c.mv = RushMove::Bull;
        }
        reps(&mut p);
        let advance = p.contest[d].map_or(0.0, |c| c.advance);
        assert!(advance > ADVANCE + 1.0, "bull rush advance {advance}");
    }
}
