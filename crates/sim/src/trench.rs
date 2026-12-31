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
//!   (`GET_OFF` of his acceleration for a speed rush, cut for a spin,
//!   `Physical::push` for the rest: mass and strength, and acceleration by
//!   its square root, so a quick lineman has an edge, not a free pass). Its spread depends on the move ([`RushMove::shape`]): a spin
//!   wins or loses big.
//! - The blocker's punch sets the starting `edge` (`PUNCH`). A second
//!   blocker on the same defender (a double team: a free lineman sliding
//!   to help, `play`'s slide protection, or one beside him) scales the defender's gains by `HELP_SCALE` and drags them by
//!   `HELP_DRAG`; a back's chip knocks `CHIP` off once.
//! - Pass rush moves: speed rush, bull rush, rip, swim, spin. A rusher
//!   starts with one that suits him and where he lines up, and switches to
//!   a counter when it stalls (`edge` falls `STALL` below its best for the
//!   move), which gains him `COUNTER`.
//! - The pocket collapses: every engaged rusher drives his blocker back
//!   toward the QB at `ADVANCE` yards/s, a bull rusher faster by
//!   `BULL_PUSH` × his power advantage. As `edge` grows the rusher works
//!   round the blocker's shoulder faster (`ROUND_SPEED`) and the blocker
//!   gives up that side (`GIVE`).
//! - An edge rusher (lined up outside the tackles) rushes the arc: up the
//!   field to a point `EDGE_ARC` outside the QB until he's within `ARC_TURN`
//!   of the QB's depth, then turns in ([`rush_aim`]), so ends win or lose
//!   on the outside rather than crashing into the middle. Once he has
//!   beaten his man he bends the corner, straight at where the QB is going
//!   (`agents`).
//! - A defender who breaks contact (`DISENGAGE_RANGE` in `play`) with at
//!   least `ESCAPE` of `edge` has beaten the block; otherwise the contest
//!   resumes where it was if the two meet again soon (`RESUME` in `play`).
//! - Pass sets: a blocker meets his man between him and the QB
//!   (`SET_CONTACT`), then absorbs rather than drives (`SET_ABSORB`),
//!   mirroring where the rusher is going (`MIRROR_LEAD`), never closer to
//!   the line than his set depth (`SET_TACKLE`, `SET_INSIDE`). In a draw's
//!   set he takes the rusher's inside and rides him upfield instead.
//! - Run blocks use the same contest with `shed` against `run_block`
//!   (`RUN_DRIFT`, `KICKOFF_DRIFT`, `PUNT_DRIFT`, `RUN_SPREAD`). A defender sheds faster when the ball
//!   carrier comes near him (`NEAR_BALL`). The run blocker comes off the
//!   ball faster than the defender holds his spot (`FIRE` over `HOLD`), and
//!   faster again while he's winning (`DRIVE`). A defender losing a run
//!   block gives ground at `YIELD` × the blocker's advantage, and a blocker
//!   losing one gives ground the same way, so the line moves both ways.
//! - A pass contest becomes a run contest once the rusher stops rushing (he
//!   has read a draw, or the ball is gone).
//!
//! Tuning knobs are the constants below; player knobs are the trench skills
//! in [`crate::skills::Skills`].

use crate::kicking::KickKind;
use crate::math::{Vec2, side_sign};
use crate::personnel::Role;
use crate::play::{BlockKind, Job, Phase, Play};
use crate::playbook::RunScheme;
use crate::players::{DEFENSE, Goal, Position, Side};

/// Mean `edge` gain per rep at even skill, and per unit of skill advantage.
const DRIFT: f32 = 0.028;
const SKILL: f32 = 0.12;
/// How fast a pass rusher's advantage in skill flattens out ([`soft`]).
const SOFT: f32 = 2.0;
/// Per unit of the move's physical advantage (a ratio, about ±0.3).
const PHYS: f32 = 0.1;
/// How much of his edge in acceleration a speed rusher gets to use.
const GET_OFF: f32 = 0.5;
/// Starting `edge` for a blocker of `pass_block` 0 (better blockers punch
/// the rusher back further: down to −`PUNCH` at 1), and its spread.
/// The average player's; each has his own (`Skills::punch`).
pub(crate) const PUNCH: f32 = 0.5;
const PUNCH_SPREAD: f32 = 0.15;
/// And in a run block, where a defender sometimes just wins at the snap
/// and is in the backfield.
const RUN_PUNCH_SPREAD: f32 = 0.44;
/// The most a blocker can bank against a rusher.
const FLOOR: f32 = -0.6;
/// A defender who breaks contact (`DISENGAGE_RANGE` in `play`) with at least
/// this much `edge` has slipped the block: he's beaten it.
pub(crate) const ESCAPE: f32 = 0.5;
/// A second blocker on the defender.
/// The average player's; each has his own (`Skills::double`).
pub(crate) const HELP_SCALE: f32 = 0.6;
const HELP_DRAG: f32 = 0.035;
/// A back's chip on his way out.
/// The average player's; each has his own (`Skills::chip`).
pub(crate) const CHIP: f32 = 0.35;
/// How far `edge` falls below its best for the move before he counters,
/// after at least `STALL_REPS` reps on it.
/// The average player's; each has his own (`Skills::counter`).
pub(crate) const STALL: f32 = 0.2;
const STALL_REPS: u8 = 5;
/// What a counter gains him: the blocker is set for the first move.
const COUNTER: f32 = 0.15;
/// How fast an engaged rusher drives his blocker toward the QB (yards/s):
/// everyone a little, a bull rusher more for each unit of advantage.
/// The average player's; each has his own (`Skills::anchor`).
pub(crate) const ADVANCE: f32 = 1.0;
const BULL_PUSH: f32 = 2.2;
/// How much faster (yards/s) a rusher works round the blocker per unit of
/// `edge` he has gained, and how much ground the blocker gives up on that
/// side (yards at `edge` 1).
/// The average player's; each has his own (`Skills::bend`).
pub(crate) const ROUND_SPEED: f32 = 2.5;
const GIVE: f32 = 0.8;
/// An edge rusher's arc runs this far outside the QB, until he's within
/// `ARC_TURN` of the QB's depth and turns in.
const EDGE_ARC: f32 = 2.5;
const ARC_TURN: f32 = 1.0;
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
/// The average player's; each has his own (`Skills::mirror_lead`).
pub(crate) const MIRROR_LEAD: f32 = 0.25;
/// Run blocks.
const RUN_DRIFT: f32 = -0.094;
/// Blocks on a kick, in the open field, are harder to hold: on a punt,
/// whose cover men have a running start, most of all.
const KICKOFF_DRIFT: f32 = -0.07;
const PUNT_DRIFT: f32 = 0.07;
const RUN_SPREAD: f32 = 0.23;
/// Per unit of the physical advantage in a run block (mass and strength):
/// big bodies are hard to move.
const RUN_PHYS: f32 = 0.32;
const NEAR_BALL: f32 = 0.25;
const NEAR_BALL_RANGE: f32 = 2.5;
/// How fast an engaged run defender fights toward his spot, how much
/// faster a run blocker comes off the ball (he knows the snap count), and
/// how much faster again a winning blocker drives him (yards/s).
/// The average player's; each has his own (`Skills::hold`).
pub(crate) const HOLD: f32 = 0.6;
/// The average player's; each has his own (`Skills::fire`).
pub(crate) const FIRE: f32 = 0.8;
/// The average player's; each has his own (`Skills::drive`).
pub(crate) const DRIVE: f32 = 1.6;
/// How fast (yards/s per unit of the blocker's advantage, `-edge`) a
/// defender losing a run block is moved off his spot.
const YIELD: f32 = 2.0;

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
    let edge =
        -sk_b.punch * pb + p.rng.normal() * if pass { PUNCH_SPREAD } else { RUN_PUNCH_SPREAD };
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
        advance: sk_b.anchor,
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

/// A pass-rush mismatch, flattened: each bit more of it counts less.
fn soft(edge: f32) -> f32 {
    edge / (1.0 + SOFT * edge.abs())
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
        let (sk_b, sk_d) = (&p.players.skills[b], &p.players.skills[d]);
        let (ph_b, ph_d) = (p.players.phys[b], p.players.phys[d]);
        let force = (ph_d.push() - ph_b.push()) / (ph_d.push() + ph_b.push());
        let mut gain = if c.pass {
            let (skill, phys) = match c.mv {
                RushMove::Speed => (
                    sk_d.finesse,
                    GET_OFF * (ph_d.accel - ph_b.accel) / ph_b.accel,
                ),
                RushMove::Bull => (sk_d.power, force * 2.0),
                RushMove::Rip | RushMove::Swim => (sk_d.finesse, force),
                RushMove::Spin => (sk_d.finesse, (ph_d.cut - ph_b.cut) / ph_b.cut),
            };
            let (spread, bias) = c.mv.shape();
            let mean = DRIFT + bias + SKILL * soft(skill - sk_b.pass_block) + PHYS * phys;
            c.advance = sk_b.anchor;
            if c.mv == RushMove::Bull {
                c.advance +=
                    BULL_PUSH * (0.1 + force * 2.0 + sk_d.power - sk_b.pass_block).max(0.0);
            }
            mean + spread * p.rng.normal()
        } else {
            let drift = match p.setup.kick {
                Some(KickKind::Punt) => PUNT_DRIFT,
                Some(_) => KICKOFF_DRIFT,
                None => RUN_DRIFT,
            };
            let mut mean = drift + SKILL * (sk_d.shed - sk_b.run_block) + RUN_PHYS * force;
            if let Some(h) = p.holder
                && Side::of(h) == Side::Offense
                && p.players.pos[h].distance(p.players.pos[d]) < NEAR_BALL_RANGE
            {
                mean += NEAR_BALL;
            }
            mean + RUN_SPREAD * p.rng.normal()
        };
        if c.helper.is_some() {
            gain = gain.min(gain * sk_d.double) - HELP_DRAG;
        }
        c.edge = (c.edge + gain).max(FLOOR);
        c.reps = c.reps.saturating_add(1);
        if c.edge > c.best {
            c.best = c.edge;
        }
        if c.pass && c.reps >= STALL_REPS && c.edge < c.best - sk_d.counter {
            let inside = p.players.position[d] == Position::Dl;
            c.mv = c.mv.counter(inside && p.rng.chance(0.5));
            c.edge = (c.edge + COUNTER).min(0.95);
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
    let draw_set = p.scheme == Some(RunScheme::Draw) && p.phase == Phase::Backfield;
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
            // The blocker sliding to him first, then anyone free beside him.
            let free = |o: usize| {
                o != c.blocker
                    && p.engaged[o].is_none()
                    && matches!(p.job[o], Job::Block { target: None, .. })
                    && p.players.pos[o].distance(p.players.pos[d]) < 1.6
            };
            c.helper = (0..11)
                .find(|&o| p.slide[o] == Some(d) && free(o))
                .or_else(|| (0..11).find(|&o| free(o)));
        }
        if c.pass && c.helper.is_some() {
            p.doubled |= 1 << d;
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
    let (sk_b, sk_d) = (&p.players.skills[c.blocker], &p.players.skills[d]);
    if c.pass {
        if i == d {
            ((c.advance + 0.4 + sk_d.bend * c.edge.max(0.0)) / top, 0.8)
        } else {
            (0.7, 1.0)
        }
    } else {
        let winning = (-c.edge).max(0.0);
        if i == d && c.edge < 0.0 {
            // Losing it: he gives ground (see `give_ground`).
            ((YIELD * winning) / top, 0.8)
        } else if i == d {
            ((sk_d.hold + 1.5 * c.edge) / top, 0.8)
        } else if c.edge > 0.0 {
            ((YIELD * c.edge) / top, 1.0)
        } else {
            ((sk_d.hold + sk_b.fire + sk_b.drive * winning) / top, 1.0)
        }
    }
}

/// Where player `i`, losing a run block to `other`, goes: wherever he's
/// being moved (away from `other`, never toward `other`'s side of the
/// line), at `YIELD` × the winner's advantage. Movement has to be given
/// this way because a player braking (turning against his motion) is
/// stronger than one pushing, so contact alone would let him hold any spot.
pub(crate) fn give_ground(p: &Play, i: usize, other: usize) -> Goal {
    let me = p.players.pos[i];
    let mut away = (me - p.players.pos[other]).normalized_or_zero();
    // The defender gives ground downfield (+x), the blocker into his
    // backfield.
    away.x = match Side::of(i) {
        Side::Defense => away.x.max(0.0),
        Side::Offense => away.x.min(0.0),
    };
    Goal::through(me + away.normalized_or_zero() * 2.0)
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

/// Where a rusher is heading: the QB, or for an edge rusher still short of
/// the QB's depth, a point `EDGE_ARC` outside him at that depth (the arc).
pub(crate) fn rush_aim(me: Vec2, qb: Vec2, lane: f32, edge: bool) -> Vec2 {
    if edge && me.x > qb.x + ARC_TURN {
        Vec2::new(qb.x - 0.5, qb.y + lane * EDGE_ARC)
    } else {
        qb
    }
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
    let them = p.players.pos[d] + p.players.vel[d] * p.players.skills[b].mirror_lead;
    let draw_set = p.scheme == Some(RunScheme::Draw) && p.phase == Phase::Backfield;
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
        scrimmage(seed, OffensePlay::Pass { concept: 0 })
    }

    fn scrimmage(seed: u64, play: OffensePlay) -> Play {
        let mut rng = Pcg32::derive(seed, 7);
        let squads = [Squad::placeholder(&mut rng), Squad::placeholder(&mut rng)];
        let offense = OffenseCall { formation: 0, play };
        let defense = DefenseCall {
            package: DefPackage::Nickel,
            coverage: Coverage::Cover3,
            watch: Default::default(),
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

    #[test]
    fn an_edge_rusher_arcs_outside_the_qb_then_turns_in() {
        let qb = Vec2::new(30.0, 26.0);
        let deep = rush_aim(Vec2::new(36.0, 20.0), qb, -1.0, true);
        assert!(deep.y < qb.y - 2.0 && deep.x < qb.x, "aims at {deep:?}");
        let level = rush_aim(Vec2::new(30.5, 22.0), qb, -1.0, true);
        assert_eq!(level, qb);
        let inside = rush_aim(Vec2::new(36.0, 24.0), qb, -1.0, false);
        assert_eq!(inside, qb);
    }

    #[test]
    fn a_winning_run_block_drives_the_defender_back() {
        let (mut moved, mut blocks) = (0.0, 0);
        for seed in 0..20 {
            let mut p = scrimmage(
                seed,
                OffensePlay::Run {
                    concept: 0,
                    right: true,
                },
            );
            // Let the line get into its blocks, then rig them all won.
            while p.tick < 24 {
                p.step();
            }
            let held: Vec<(usize, Vec2)> = DEFENSE
                .filter(|&d| p.contest[d].is_some_and(|c| !c.pass))
                .map(|d| (d, p.players.pos[d]))
                .collect();
            for _ in 0..30 {
                for &(d, _) in &held {
                    if let Some(c) = &mut p.contest[d] {
                        c.edge = FLOOR;
                    }
                }
                p.step();
            }
            for (d, at) in held {
                if p.contest[d].is_some() {
                    moved += p.players.pos[d].x - at.x;
                    blocks += 1;
                }
            }
        }
        let avg = moved / blocks.max(1) as f32;
        assert!(blocks > 20 && avg > 0.5, "{blocks} blocks, moved {avg} yd");
    }
}
