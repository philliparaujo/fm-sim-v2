//! Open field (plan §5.5): ball-carrier duels, tackling, yards after
//! contact and fumbles.
//!
//! - A duel starts when a defender who can make the play gets within
//!   `DUEL_RANGE` of the ball carrier and is closing ([`commit`], at the
//!   decision rate). The defender picks a technique ([`Tech`]): break down,
//!   wrap up, big hit, dive at the legs, or push him out of bounds. The
//!   carrier picks a move ([`Move`]): juke, spin, stiff-arm, truck, hurdle,
//!   protect the ball, or just run through it. A carrier sees what's coming
//!   (his `vision`) and leans toward the move that beats it. Contact that
//!   comes too fast to plan is a duel chosen on the spot.
//! - How often he tries a move at all is his `flair`; which one, mostly how
//!   good he is at each (`juke` … `hurdle`), then the geometry: a heavy back
//!   trucks a defender squared up in front of him, a stiff-arm is for a
//!   tackler coming from the side, a hurdle for one diving at his legs.
//!   Nobody makes a move on a tackler he can't see coming from behind.
//! - Contact resolves through a rock-paper-scissors table ([`edge`]): a
//!   juke beats a big hit and loses to a defender who breaks down; a hurdle
//!   beats a dive and gets him hit in the air by anything else. On top go
//!   the move's skill against the tackler's (`tackle`, or `hit` for a big
//!   hit), their momentum (mass × speed), and how far the tackler had to
//!   reach. The carrier escapes with odds `logistic(SLOPE × (score −
//!   CENTER))`, and each move costs him its share of speed. A move that
//!   works plays out as a burst the viewer can see: a juke cuts `JUKE_CUT`
//!   yards/s sideways, a spin swings him around the tackler, who lunges
//!   past; a stiff-arm or a truck drives the tackler back (`SHOVE`) and puts
//!   him on the ground. Each also shows as a pose on the bodies (`body`).
//! - Big hits come from momentum: a defender picks one more the faster he
//!   closes (`IMPACT`), and more on a receiver still securing the catch.
//!   The hit's force, for the duel and the ball, is his mass × closing
//!   speed.
//! - Otherwise the tackler gets him: a big hit or a dive at the legs puts
//!   him down on the spot (the pile falls with both players' momentum, in
//!   `play`); a wrap-up usually holds him ([`Wrap`]). A wrapped carrier
//!   keeps driving at up to `WRAP_DRIVE` yards/s, slowed by every tackler's
//!   grip against his drive (mass and `truck`), until the tacklers finish
//!   him (`DOWN_RATE`) or, against a single tackler, he breaks free
//!   (`BREAK_RATE`). Teammates arriving join the pile (gang tackles).
//! - A blocked defender only gets a hand on him once he's holding his own
//!   in the block (`ENGAGED_GRAB`): a weak grip if it holds, speed lost if
//!   it doesn't (and a swipe that gets nothing isn't first contact, for the
//!   yards before and after it).
//! - Fumbles: every hit risks the ball, `FUMBLE` × the technique's force
//!   (a big hit most, a pile-on strip some) × (1.4 − `ball_security`)² ÷
//!   `LOOSE`, more
//!   from behind, far less for a carrier protecting the ball, far more for a
//!   passer in the pocket with the ball out (`FUMBLE_POCKET`). The loose ball
//!   and its recovery are in `play`.
//! - A passer in the pocket slips a rusher more the more he felt him coming
//!   (`SLIP` per unit of his `feel` over the average's), and one wrapped up
//!   with the throw all but out (`DELIVER`) still gets it off.
//!
//! Tuning knobs are the constants below.

use crate::body::Pose;
use crate::events::EventKind;
use crate::math::{Vec2, logistic};
use crate::play::{Phase, Play};
use crate::players::{Goal, Side};
use crate::qb;
use crate::units::{DECISION_INTERVAL, DT, FIELD_WIDTH, GRAVITY, seconds_to_ticks};

/// A defender this close and closing starts a duel; one trailing within
/// `TRAIL_RANGE` does even if he isn't gaining (he'll dive).
const DUEL_RANGE: f32 = 3.0;
const TRAIL_RANGE: f32 = 2.2;
/// Contact: a tackler this close gets his shot; a diving one further.
pub(crate) const TACKLE_RANGE: f32 = 1.4;
/// The average player's; each has his own (`Skills::dive_reach`).
pub(crate) const DIVE_REACH: f32 = 0.6;
/// Escape odds: logistic(`SLOPE` × (score − `CENTER`)).
const SLOPE: f32 = 2.5;
const CENTER: f32 = 1.2;
/// Score per unit of the move's skill over the tackler's.
const SKILL: f32 = 0.9;
/// Score per unit of momentum advantage ((mc − md) / (mc + md)), for the
/// power moves and the big hit, and for the rest.
const MOMENTUM: f32 = 0.8;
const MOMENTUM_LIGHT: f32 = 0.25;
/// A tackler who has to stretch for him (at `TACKLE_RANGE`) gives up this.
const STRETCH: f32 = 0.5;
/// A carrier who reads the technique favors a move by 1 + `READ` × its
/// edge (and shuns one by the same factor).
const READ: f32 = 2.0;
/// A tackler breaking down gathers himself within `BREAK_DOWN_RANGE`,
/// coming on at this share of his top speed.
const BREAK_DOWN_RANGE: f32 = 2.0;
const BREAK_DOWN_SPEED: f32 = 0.75;
/// A wrap-up puts him down on the spot with odds `FINISH` + 0.3 × the
/// tackler's `tackle`, less for a carrier with more momentum.
const FINISH: f32 = 0.15;
/// A wrapped carrier drives on at up to this speed (yards/s).
/// The average player's; each has his own (`Skills::leg_drive`).
pub(crate) const WRAP_DRIVE: f32 = 3.0;
/// Grip that stops a carrier's drive dead, per unit of his drive.
const WRAP_HOLD: f32 = 2.0;
/// Tacklers finish a wrapped carrier at this rate (per second, per unit of
/// grip over his drive), and a single tackler loses him at this rate per
/// unit of drive over grip.
const DOWN_RATE: f32 = 3.5;
const BREAK_RATE: f32 = 1.6;
/// Longest a pile stays up (seconds).
const WRAP_MAX: f32 = 2.0;
/// Teammates this close to a wrapped carrier join the tackle.
const JOIN_RANGE: f32 = 1.3;
/// A blocked defender holding his own grabs at these odds, rising to
/// `ENGAGED_GRAB_WINNING` as he wins the block; his grip is weak.
/// The average player's; each has his own (`Skills::engaged_grab`).
pub(crate) const ENGAGED_GRAB: f32 = 0.15;
const ENGAGED_GRAB_WINNING: f32 = 0.45;
const ENGAGED_GRIP: f32 = 0.5;
/// A carrier who slips a blocked defender's grab keeps this share of speed.
const GRABBED_SPEED: f32 = 0.85;
/// Score for a passer in the pocket per unit of his feel over the
/// average's (as a share of it): one who feels the rush slips sacks.
const SLIP: f32 = 1.2;
/// And for any passer there: a rusher comes at him off balance.
const POCKET: f32 = 0.25;
/// A passer wrapped up this close (seconds) to releasing still gets it
/// off.
const DELIVER: f32 = 0.11;
/// Seconds before a defender who missed can try again.
/// The average player's; each has his own (`Skills::retry`).
pub(crate) const RETRY: f32 = 0.8;
/// Fumble odds per hit, for `ball_security` 0.4, before the technique's
/// force; more from behind, far less protecting the ball.
const FUMBLE: f32 = 0.012;
const FUMBLE_BEHIND: f32 = 1.8;
/// 1.4 − `ball_security` for an ordinary carrier. The odds go with the
/// square of it, so a loose carrier fumbles far more than a sure one.
const LOOSE: f32 = 0.78;
const FUMBLE_PROTECT: f32 = 0.25;
/// A passer in the pocket has the ball out, ready to throw: far easier to
/// strip.
const FUMBLE_POCKET: f32 = 9.0;
/// Takeoff speed of a hurdle (yards/s up).
const HURDLE_VZ: f32 = 3.4;
/// A juke's sideways cut (yards/s) and how long it lasts; a spin's swing
/// around the tackler (the body turns a full circle in `SPIN_TIME`).
const JUKE_CUT: f32 = 6.5;
const JUKE_TIME: f32 = 0.3;
const SPIN_SWING: f32 = 3.8;
const SPIN_TIME: f32 = 0.45;
/// How hard a stiff-arm or a truck drives the tackler back (yards/s), for
/// `SHOVE_TIME`.
const SHOVE: f32 = 4.5;
const SHOVE_TIME: f32 = 0.3;
/// A big hit's weight in the defender's choice, and the closing speed
/// (yards/s, for a 230 lb hitter) at which it is that likely; it grows as
/// the square of his impact, and doubles on a receiver securing a catch.
const BIG_HIT: f32 = 0.15;
const IMPACT: f32 = 7.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Move {
    /// Just run through it.
    None,
    Juke,
    Spin,
    StiffArm,
    Truck,
    Hurdle,
    /// Both arms over the ball.
    Protect,
}

const MOVES: [Move; 7] = [
    Move::None,
    Move::Juke,
    Move::Spin,
    Move::StiffArm,
    Move::Truck,
    Move::Hurdle,
    Move::Protect,
];

impl Move {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Move::None => "run through",
            Move::Juke => "juke",
            Move::Spin => "spin",
            Move::StiffArm => "stiff-arm",
            Move::Truck => "truck",
            Move::Hurdle => "hurdle",
            Move::Protect => "protect",
        }
    }

    fn skill(self, p: &Play, h: usize) -> f32 {
        let s = &p.players.skills[h];
        match self {
            Move::None | Move::Protect => 0.5,
            Move::Juke => s.juke,
            Move::Spin => s.spin,
            Move::StiffArm => s.stiff_arm,
            Move::Truck => s.truck,
            Move::Hurdle => s.hurdle,
        }
    }

    /// The share of his speed he keeps when it works.
    fn keep(self) -> f32 {
        match self {
            Move::None => 0.6,
            Move::Juke => 0.8,
            Move::Spin => 0.7,
            Move::StiffArm => 0.85,
            Move::Truck => 0.7,
            Move::Hurdle => 0.9,
            Move::Protect => 0.7,
        }
    }

    /// How long a tackler he beats with it is out of the play (seconds).
    fn floored(self) -> f32 {
        match self {
            Move::None | Move::Protect => 0.5,
            Move::Juke | Move::Spin => 0.7,
            Move::StiffArm => 0.8,
            Move::Truck | Move::Hurdle => 1.2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tech {
    BreakDown,
    WrapUp,
    BigHit,
    Dive,
    PushOut,
}

#[cfg(test)]
const TECHS: [Tech; 5] = [
    Tech::BreakDown,
    Tech::WrapUp,
    Tech::BigHit,
    Tech::Dive,
    Tech::PushOut,
];

impl Tech {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Tech::BreakDown => "break down",
            Tech::WrapUp => "wrap up",
            Tech::BigHit => "big hit",
            Tech::Dive => "dive",
            Tech::PushOut => "push out",
        }
    }

    /// How hard the hit is on the ball.
    fn force(self) -> f32 {
        match self {
            Tech::BigHit => 3.0,
            Tech::PushOut => 0.8,
            Tech::Dive => 0.7,
            _ => 1.0,
        }
    }

    /// How firmly he holds on when he gets him.
    fn grip(self) -> f32 {
        match self {
            Tech::BreakDown => 1.1,
            Tech::WrapUp => 1.0,
            Tech::BigHit => 0.9,
            Tech::Dive => 1.2,
            Tech::PushOut => 0.6,
        }
    }
}

/// The carrier's edge for `mv` against `tech`, before skill and momentum:
/// the rock-paper-scissors table.
pub(crate) fn edge(mv: Move, tech: Tech) -> f32 {
    use Move as M;
    use Tech as T;
    match (mv, tech) {
        (M::None, T::BreakDown) => -0.5,
        (M::None, T::WrapUp) => -0.4,
        (M::None, T::BigHit) => -0.1,
        (M::None, T::Dive) => -0.3,
        (M::None, T::PushOut) => -0.3,
        (M::Juke, T::BreakDown) => -0.2,
        (M::Juke, T::WrapUp) => 0.5,
        (M::Juke, T::BigHit) => 0.7,
        (M::Juke, T::Dive) => 0.3,
        (M::Juke, T::PushOut) => 0.4,
        (M::Spin, T::BreakDown) => 0.0,
        (M::Spin, T::WrapUp) => 0.55,
        (M::Spin, T::BigHit) => 0.3,
        (M::Spin, T::Dive) => -0.5,
        (M::Spin, T::PushOut) => 0.0,
        (M::StiffArm, T::BreakDown) => 0.1,
        (M::StiffArm, T::WrapUp) => 0.2,
        (M::StiffArm, T::BigHit) => -0.3,
        (M::StiffArm, T::Dive) => -0.4,
        (M::StiffArm, T::PushOut) => 0.4,
        (M::Truck, T::BreakDown) => 0.4,
        (M::Truck, T::WrapUp) => 0.1,
        (M::Truck, T::BigHit) => -0.1,
        (M::Truck, T::Dive) => -0.6,
        (M::Truck, T::PushOut) => 0.2,
        (M::Hurdle, T::Dive) => 0.9,
        (M::Hurdle, _) => -0.7,
        (M::Protect, _) => -0.7,
    }
}

/// A duel in progress: a defender's committed technique against the
/// carrier's move.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Duel {
    pub carrier: usize,
    pub mv: Move,
    pub tech: Tech,
}

/// A carrier being held up: who's on him (bit per player), how hard, and
/// since when.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Wrap {
    pub carrier: usize,
    pub tacklers: u32,
    pub first: usize,
    pub grip: f32,
    pub since: u32,
}

impl Wrap {
    pub(crate) fn has(&self, i: usize) -> bool {
        self.tacklers & (1 << i) != 0
    }
}

/// How the defender `d` comes at the carrier `h`: in front (> 0.4), from
/// the side, or from behind (< −0.3), as the cosine between the carrier's
/// heading and the direction to the defender.
fn facing(p: &Play, h: usize, d: usize) -> f32 {
    let heading = p.players.vel[h].normalized_or_zero();
    let to = (p.players.pos[d] - p.players.pos[h]).normalized_or_zero();
    if heading == Vec2::ZERO {
        1.0
    } else {
        heading.dot(to)
    }
}

/// Speed at which `d` closes on `h` (yards/s).
fn closing(p: &Play, h: usize, d: usize) -> f32 {
    let to_h = (p.players.pos[h] - p.players.pos[d]).normalized_or_zero();
    (p.players.vel[d] - p.players.vel[h]).dot(to_h)
}

/// How hard `d` would hit `h`: closing speed scaled by his mass, over
/// `IMPACT`.
fn impact(p: &Play, h: usize, d: usize) -> f32 {
    closing(p, h, d).max(0.0) * p.players.phys[d].mass / 230.0 / IMPACT
}

/// Momentum edge of the carrier over a big hitter: the hitter brings his
/// mass times his closing speed.
fn hit_edge(p: &Play, h: usize, d: usize) -> f32 {
    let mc = p.players.phys[h].mass * p.players.vel[h].length();
    let md = p.players.phys[d].mass * closing(p, h, d).max(0.0);
    (mc - md) / (mc + md + 1.0)
}

fn momentum_edge(p: &Play, h: usize, d: usize) -> f32 {
    let m = |i: usize| p.players.phys[i].mass * p.players.vel[i].length();
    let (mc, md) = (m(h), m(d));
    (mc - md) / (mc + md + 1.0)
}

/// Whether `d` can make a play on the ball carrier at all.
fn able(p: &Play, d: usize) -> bool {
    p.tick >= p.tackle_ready[d] && p.tick >= p.stun_until[d] && !p.players.airborne(d)
}

fn in_pocket(p: &Play, h: usize) -> bool {
    p.phase == Phase::Backfield && h == p.qb && !p.scramble
}

fn pick<T: Copy>(p: &mut Play, options: &[(T, f32)]) -> T {
    let total: f32 = options.iter().map(|o| o.1.max(0.0)).sum();
    let mut x = p.rng.range(0.0, total.max(1e-6));
    for &(o, w) in options {
        x -= w.max(0.0);
        if x <= 0.0 {
            return o;
        }
    }
    options[0].0
}

/// The defender's technique.
fn pick_tech(p: &mut Play, h: usize, d: usize) -> Tech {
    let sk = p.players.skills[d];
    let front = facing(p, h, d);
    let behind = front < -0.3;
    if in_pocket(p, h) {
        let hit = if behind { 1.2 } else { 0.4 } * (0.3 + sk.hit);
        return pick(p, &[(Tech::WrapUp, 1.0 + sk.tackle), (Tech::BigHit, hit)]);
    }
    let ch = p.players.skills[h];
    let shifty = ch.flair * ch.juke.max(ch.spin);
    let force = impact(p, h, d).min(1.6);
    let defenseless = if p.secure.is_some() { 2.0 } else { 1.0 };
    let cy = p.players.pos[h].y;
    let near_side = cy.min(FIELD_WIDTH - cy) < 4.0;
    let outside = if cy < FIELD_WIDTH / 2.0 {
        p.players.pos[d].y > cy
    } else {
        p.players.pos[d].y < cy
    };
    let weights = [
        (
            Tech::BreakDown,
            if behind {
                0.0
            } else {
                0.5 * (0.5 + sk.tackle) * (0.5 + 2.0 * shifty)
            },
        ),
        (Tech::WrapUp, 1.2 * (0.5 + sk.tackle)),
        (
            Tech::BigHit,
            if behind {
                0.05
            } else {
                BIG_HIT * (0.2 + sk.hit) * force * force * defenseless
            },
        ),
        (Tech::Dive, if behind { 1.2 } else { 0.25 }),
        (Tech::PushOut, if near_side && outside { 2.0 } else { 0.0 }),
    ];
    pick(p, &weights)
}

/// The carrier's move against `tech`.
fn pick_move(p: &mut Play, h: usize, d: usize, tech: Tech) -> Move {
    let sk = p.players.skills[h];
    let front = facing(p, h, d);
    if in_pocket(p, h) {
        return pick(
            p,
            &[
                (Move::None, 1.0),
                (Move::Spin, 0.3 * sk.spin * sk.scramble),
                (Move::Protect, 0.3),
            ],
        );
    }
    if front < -0.3 {
        // He never sees him coming.
        return Move::None;
    }
    let speed = p.players.vel[h].length();
    let heavy = p.players.phys[h].mass / p.players.phys[d].mass;
    let crowd = Side::of(h)
        .opponents()
        .filter(|&o| o != d && p.players.pos[o].distance(p.players.pos[h]) < DUEL_RANGE)
        .count() as f32;
    // He reads the technique with odds of his vision.
    let read = p.rng.chance(sk.vision);
    let mut weights = [(Move::None, 0.0); 7];
    for (k, mv) in MOVES.iter().enumerate() {
        let geo = match mv {
            Move::None => 0.0,
            Move::Juke | Move::Spin => (speed / 6.0).clamp(0.3, 1.2),
            Move::StiffArm => {
                if front < 0.7 {
                    1.6
                } else {
                    0.6
                }
            }
            Move::Truck => {
                if front > 0.7 {
                    heavy * heavy
                } else {
                    0.3
                }
            }
            Move::Hurdle => {
                if front > 0.7 {
                    0.5
                } else {
                    0.1
                }
            }
            Move::Protect => 0.0,
        };
        let mut w = match mv {
            Move::None => 0.3 + 1.6 * (1.0 - sk.flair),
            Move::Protect => 0.03 + 0.12 * crowd + 0.1 * (1.0 - sk.ball_security),
            _ => {
                let skill = mv.skill(p, h);
                2.5 * sk.flair * (0.15 + skill) * (0.15 + skill) * geo
            }
        };
        if read && !matches!(mv, Move::None | Move::Protect) {
            let e = edge(*mv, tech);
            w *= if e > 0.0 {
                1.0 + READ * e
            } else {
                1.0 / (1.0 - READ * e)
            };
        }
        weights[k] = (*mv, w);
    }
    pick(p, &weights)
}

/// Starts duels with defenders closing on the ball carrier, and drops
/// stale ones. Called at the decision rate.
pub(crate) fn commit(p: &mut Play) {
    let Some(h) = p
        .holder
        .filter(|_| matches!(p.phase, Phase::Run | Phase::Backfield))
    else {
        p.duel.fill(None);
        return;
    };
    for d in Side::of(h).opponents() {
        let dist = p.players.pos[d].distance(p.players.pos[h]);
        if let Some(duel) = p.duel[d]
            && (duel.carrier != h || dist > DUEL_RANGE + 2.0)
        {
            p.duel[d] = None;
        }
        let blocked = p.engaged[d].is_some();
        if p.duel[d].is_some()
            || blocked
            || !able(p, d)
            || dist > DUEL_RANGE
            || (closing(p, h, d) < 0.5 && dist > TRAIL_RANGE)
            || in_pocket(p, h)
        {
            continue;
        }
        p.duel[d] = Some(choose(p, h, d));
    }
}

fn choose(p: &mut Play, h: usize, d: usize) -> Duel {
    let tech = pick_tech(p, h, d);
    let mv = pick_move(p, h, d, tech);
    Duel {
        carrier: h,
        mv,
        tech,
    }
}

/// How fast a defender in a duel approaches: a tackler breaking down
/// comes under control.
pub(crate) fn approach(p: &Play, d: usize, goal: Goal) -> Goal {
    match p.duel[d] {
        Some(duel)
            if duel.tech == Tech::BreakDown
                && p.players.pos[d].distance(p.players.pos[duel.carrier]) < BREAK_DOWN_RANGE =>
        {
            let speed = p.players.phys[d].speed * BREAK_DOWN_SPEED;
            Goal::with_speed(goal.point, speed.min(goal.exit_speed))
        }
        _ => goal,
    }
}

/// Where a tackler in the pile goes: with the carrier.
pub(crate) fn wrap_goal(p: &Play, i: usize) -> Option<Goal> {
    let w = p.wrap?;
    w.has(i).then(|| {
        let c = w.carrier;
        Goal::through(p.players.pos[c] + p.players.vel[c] * 0.2)
    })
}

/// The carrier's speed scale while he's held up, and the tacklers'.
pub(crate) fn wrap_scale(p: &Play, i: usize) -> Option<f32> {
    let w = p.wrap?;
    if i == w.carrier {
        let free = (1.0 - w.grip / (drive(p, i) * WRAP_HOLD)).max(0.0);
        Some(p.players.skills[i].leg_drive * free / p.players.phys[i].speed.max(1.0))
    } else {
        None
    }
}

/// A carrier's leg drive through contact.
fn drive(p: &Play, h: usize) -> f32 {
    let sk = &p.players.skills[h];
    p.players.phys[h].mass / 215.0 * (0.7 + 0.6 * sk.truck)
}

fn grip(p: &Play, d: usize, tech: Tech) -> f32 {
    tech.grip() * (0.6 + 0.8 * p.players.skills[d].tackle) * p.players.phys[d].mass / 230.0
}

/// Contact this tick between the ball carrier `h` and whoever can reach
/// him. Ends the play (tackle, fumble) through `Play`.
pub(crate) fn contact(p: &mut Play, h: usize) {
    if p.wrap.is_some_and(|w| w.carrier != h) {
        p.wrap = None;
    }
    if p.wrap.is_some() {
        hold(p, h);
        return;
    }
    let me = p.players.pos[h];
    for d in Side::of(h).opponents() {
        let dist = p.players.pos[d].distance(me);
        let dive = p.duel[d].is_some_and(|x| x.tech == Tech::Dive && x.carrier == h);
        let reach = TACKLE_RANGE
            + if dive {
                p.players.skills[d].dive_reach
            } else {
                0.0
            };
        if dist > reach || !able(p, d) {
            continue;
        }
        // A defender his blocker controls can't get a hand free; one still
        // rushing the passer after a draw handoff hasn't seen who has it.
        if p.engaged[d].is_some() {
            let Some(c) = p.contest[d].filter(|c| c.edge >= 0.0) else {
                continue;
            };
            let grab = p.players.skills[d].engaged_grab;
            let odds = grab + (ENGAGED_GRAB_WINNING - grab) * c.edge.min(1.0);
            if p.rng.chance(odds) {
                p.touched(h);
                start_wrap(p, h, d, ENGAGED_GRIP * grip(p, d, Tech::WrapUp));
                hit(p, h, d, 0.5);
                return;
            }
            p.tackle_ready[d] = p.tick + seconds_to_ticks(p.players.skills[d].retry);
            p.players.vel[h] = p.players.vel[h] * GRABBED_SPEED;
            continue;
        }
        if p.draw_runner(h) && p.fooled(d) {
            continue;
        }
        let duel = match p.duel[d].filter(|x| x.carrier == h) {
            Some(x) => x,
            None => choose(p, h, d),
        };
        p.duel[d] = None;
        p.touched(h);
        let stretch = ((dist - 1.0) / (reach - 1.0)).clamp(0.0, 1.0);
        if resolve(p, h, d, duel, stretch) {
            return;
        }
    }
}

/// The carrier's score in the duel: his edge from the table, skill,
/// momentum, and how far the tackler reached.
fn score(p: &Play, h: usize, d: usize, duel: Duel, stretch: f32) -> f32 {
    let sk = &p.players.skills[d];
    let tackler = if duel.tech == Tech::BigHit {
        sk.hit
    } else {
        sk.tackle
    };
    let power =
        matches!(duel.mv, Move::None | Move::Truck | Move::StiffArm) || duel.tech == Tech::BigHit;
    let mom = if power { MOMENTUM } else { MOMENTUM_LIGHT };
    let momentum = if duel.tech == Tech::BigHit {
        hit_edge(p, h, d)
    } else {
        momentum_edge(p, h, d)
    };
    let mut s = edge(duel.mv, duel.tech)
        + SKILL * (duel.mv.skill(p, h) - tackler)
        + mom * momentum
        + STRETCH * stretch;
    if facing(p, h, d) < -0.3 {
        // Chased down from behind: an arm at his back.
        s += 0.2;
    }
    if in_pocket(p, h) {
        // A passer who felt him coming slips him.
        s += POCKET + SLIP * (p.players.skills[h].feel / qb::FEEL - 1.0);
    }
    s
}

/// Resolves the duel at contact. Returns whether the play is over (or the
/// ball is out).
fn resolve(p: &mut Play, h: usize, d: usize, duel: Duel, stretch: f32) -> bool {
    let s = score(p, h, d, duel, stretch);
    let escape = logistic(SLOPE * (s - CENTER));
    p.tackle_ready[d] = p.tick + seconds_to_ticks(p.players.skills[d].retry);
    if p.rng.chance(escape) {
        escaped(p, h, d, duel);
        return false;
    }
    let force = if duel.tech == Tech::BigHit {
        duel.tech.force() * impact(p, h, d).clamp(0.4, 1.6)
    } else {
        duel.tech.force()
    };
    let result = match duel.tech {
        Tech::BigHit => "down",
        Tech::Dive if p.rng.chance(0.6) => "down",
        Tech::PushOut => "pushed",
        _ => {
            let finish = FINISH + 0.3 * p.players.skills[d].tackle - 0.4 * momentum_edge(p, h, d);
            if p.rng.chance(finish) {
                "down"
            } else {
                "wrapped"
            }
        }
    };
    p.event(EventKind::Duel {
        carrier: h as u8,
        defender: d as u8,
        mv: duel.mv.label(),
        tech: duel.tech.label(),
        result,
    });
    if duel.mv == Move::Hurdle && p.players.airborne(h) {
        // Hit in the air: he goes down hard.
        p.players.vel[h] = p.players.vel[h] * 0.3;
    }
    if duel.tech == Tech::BigHit {
        let to = p.players.pos[h] - p.players.pos[d];
        p.show(d, Pose::BigHit, 0.3, to);
    }
    if hit(
        p,
        h,
        d,
        force
            * if duel.mv == Move::Protect {
                FUMBLE_PROTECT
            } else {
                1.0
            },
    ) {
        return true;
    }
    match result {
        "down" => {
            p.tackled(h, d);
            true
        }
        "pushed" => {
            let out = if p.players.pos[h].y < FIELD_WIDTH / 2.0 {
                -1.0
            } else {
                1.0
            };
            p.players.vel[h].y += out * 4.0;
            start_wrap(p, h, d, grip(p, d, duel.tech));
            false
        }
        _ => {
            start_wrap(p, h, d, grip(p, d, duel.tech));
            false
        }
    }
}

/// The carrier's move worked: it plays out as bursts the viewer can see.
fn escaped(p: &mut Play, h: usize, d: usize, duel: Duel) {
    p.event(EventKind::Duel {
        carrier: h as u8,
        defender: d as u8,
        mv: duel.mv.label(),
        tech: duel.tech.label(),
        result: "escaped",
    });
    let v = p.players.vel[h];
    let speed = v.length();
    let forward = if Side::of(h) == Side::Offense {
        Vec2::new(1.0, 0.0)
    } else {
        Vec2::new(-1.0, 0.0)
    };
    let heading = if speed > 0.5 { v / speed } else { forward };
    let away = (p.players.pos[h] - p.players.pos[d]).normalized_or_zero();
    // Sideways, away from the tackler.
    let mut side = Vec2::new(-heading.y, heading.x);
    if side.dot(away) < 0.0 {
        side = -side;
    }
    let mut floored = duel.mv.floored();
    match duel.tech {
        Tech::BigHit => floored += 0.4,
        Tech::Dive => floored += 0.6,
        _ => {}
    }
    let keep = heading * speed * duel.mv.keep();
    // The tackler grabs at air: he carries on the way he was going.
    let dv = p.players.vel[d];
    let lunge = dv.normalized_or_zero() * dv.length().max(3.0) * 0.8;
    p.stun_until[d] = p.tick + seconds_to_ticks(floored);
    let at_him = -away;
    match duel.mv {
        Move::Juke => {
            p.burst(h, heading * speed * 0.5 + side * JUKE_CUT, JUKE_TIME);
            p.show(h, Pose::Juke, JUKE_TIME + 0.1, side);
            p.burst(d, lunge, 0.3);
            p.show(d, Pose::Lunge, 0.5, lunge);
        }
        Move::Spin => {
            p.burst(h, heading * speed * 0.45 + side * SPIN_SWING, SPIN_TIME);
            p.show(h, Pose::Spin, SPIN_TIME, side);
            p.burst(d, lunge, 0.3);
            p.show(d, Pose::Lunge, 0.5, lunge);
        }
        Move::StiffArm => {
            p.burst(d, -away * SHOVE, SHOVE_TIME);
            p.floor(d, floored);
            p.burst(h, keep + side * 1.0, 0.15);
            p.show(h, Pose::StiffArm, 0.4, at_him);
        }
        Move::Truck => {
            p.burst(d, -away * SHOVE + heading * 1.5, SHOVE_TIME + 0.1);
            p.floor(d, floored);
            p.burst(h, keep, 0.2);
            p.show(h, Pose::Truck, 0.4, at_him);
        }
        Move::Hurdle => {
            p.players.vel[h] = keep;
            p.players.vz[h] = HURDLE_VZ;
            p.show(h, Pose::Hurdle, 2.0 * HURDLE_VZ / GRAVITY, heading);
            p.burst(d, lunge, 0.3);
            p.floor(d, floored);
        }
        Move::None | Move::Protect => {
            // Bounced off him.
            p.burst(h, keep + side * 1.5, 0.15);
            p.burst(d, lunge, 0.25);
            if duel.tech == Tech::Dive {
                p.floor(d, floored);
            } else {
                p.show(d, Pose::Lunge, 0.4, lunge);
            }
        }
    }
}

/// A hit on the carrier: the ball may come out. Returns whether it did.
fn hit(p: &mut Play, h: usize, d: usize, force: f32) -> bool {
    let behind = if facing(p, h, d) < -0.3 {
        FUMBLE_BEHIND
    } else {
        1.0
    };
    let loose = (1.4 - p.players.skills[h].ball_security) / LOOSE;
    let security = loose * loose * LOOSE;
    let pocket = if in_pocket(p, h) { FUMBLE_POCKET } else { 1.0 };
    let odds = FUMBLE * force * behind * security * pocket * p.players.skills[d].strip;
    if p.rng.chance(odds) {
        p.fumble(h, d);
        return true;
    }
    false
}

fn start_wrap(p: &mut Play, h: usize, d: usize, grip: f32) {
    p.wrap = Some(Wrap {
        carrier: h,
        tacklers: 1 << d,
        first: d,
        grip,
        since: p.tick,
    });
    // No throwing with a man hanging on, unless the ball is all but out:
    // then it comes out as he's hit.
    if in_pocket(p, h)
        && p.windup
            .is_some_and(|(at, _)| at > p.tick + seconds_to_ticks(DELIVER))
    {
        p.windup = None;
    }
}

/// A carrier held up: others pile on, and at the decision rate the
/// tacklers finish him or he breaks free.
fn hold(p: &mut Play, h: usize) {
    let Some(mut w) = p.wrap else {
        return;
    };
    let me = p.players.pos[h];
    for d in Side::of(h).opponents() {
        let free = p.engaged[d].is_none() || p.contest[d].is_some_and(|c| c.edge >= 0.0);
        if w.has(d) || !free || !able(p, d) || p.players.pos[d].distance(me) > JOIN_RANGE {
            continue;
        }
        if p.draw_runner(h) && p.fooled(d) {
            continue;
        }
        w.tacklers |= 1 << d;
        let blocked = if p.engaged[d].is_some() {
            ENGAGED_GRIP
        } else {
            1.0
        };
        w.grip += blocked * grip(p, d, Tech::WrapUp);
        p.wrap = Some(w);
        p.event(EventKind::Duel {
            carrier: h as u8,
            defender: d as u8,
            mv: Move::None.label(),
            tech: Tech::WrapUp.label(),
            result: "gang",
        });
        if hit(p, h, d, 0.6) {
            return;
        }
    }
    if !(p.tick - w.since).is_multiple_of(DECISION_INTERVAL) {
        return;
    }
    let dt = DT * DECISION_INTERVAL as f32;
    let drive = drive(p, h);
    let held_long = (p.tick - w.since) as f32 * DT >= WRAP_MAX;
    let down = DOWN_RATE * (w.grip / drive).max(0.2) * dt;
    if held_long || p.rng.chance(down) {
        p.tackled(h, w.first);
        return;
    }
    if w.tacklers.count_ones() == 1 && p.rng.chance(BREAK_RATE * (drive - w.grip).max(0.0) * dt) {
        p.wrap = None;
        let d = w.first;
        p.stun_until[d] = p.tick + seconds_to_ticks(0.7);
        p.tackle_ready[d] = p.tick + seconds_to_ticks(p.players.skills[d].retry);
        p.event(EventKind::Duel {
            carrier: h as u8,
            defender: d as u8,
            mv: Move::None.label(),
            tech: Tech::WrapUp.label(),
            result: "broke free",
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::personnel::Squad;
    use crate::play::PlaySetup;
    use crate::playbook::{DefenseCall, OffenseCall};
    use crate::players::OFFENSE;
    use crate::rng::Pcg32;
    use crate::units::yard_line_to_x;

    /// Runs `n` Uniform plays with every offensive player's skills changed
    /// by `tweak`, and returns their duel events (move, result) and plays
    /// with a fumble and a recovery.
    fn duels(n: u64, tweak: impl Fn(&mut crate::skills::Skills)) -> (Vec<(String, String)>, u32) {
        let mut out = Vec::new();
        let mut recovered = 0;
        for seed in 0..n {
            let mut rng = Pcg32::derive(seed, 11);
            let squads = [Squad::placeholder(&mut rng), Squad::placeholder(&mut rng)];
            let offense = OffenseCall::uniform(&mut rng);
            let defense = DefenseCall::uniform(offense.formation().personnel, &mut rng);
            let setup = PlaySetup::new(
                yard_line_to_x(30.0),
                FIELD_WIDTH / 2.0,
                offense,
                defense,
                &squads[0],
                &squads[1],
            );
            let mut p = Play::new(setup, rng);
            for i in OFFENSE {
                tweak(&mut p.players.skills[i]);
            }
            p.run();
            let mut fumbled = false;
            for e in &p.events {
                match e.kind {
                    EventKind::Duel { mv, result, .. }
                        if result != "gang" && result != "broke free" =>
                    {
                        out.push((mv.to_string(), result.to_string()));
                    }
                    EventKind::Fumble { .. } => fumbled = true,
                    EventKind::Recovery { .. } if fumbled => recovered += 1,
                    _ => {}
                }
            }
        }
        (out, recovered)
    }

    fn moves_tried(d: &[(String, String)]) -> f32 {
        let tried = d
            .iter()
            .filter(|(mv, _)| mv != "run through" && mv != "protect")
            .count();
        tried as f32 / d.len().max(1) as f32
    }

    fn escaped(d: &[(String, String)], mv: &str) -> f32 {
        let tries: Vec<_> = d.iter().filter(|(m, _)| m == mv).collect();
        tries.iter().filter(|(_, r)| r == "escaped").count() as f32 / tries.len().max(1) as f32
    }

    #[test]
    fn flair_makes_runners_try_more_moves() {
        let (showy, _) = duels(300, |s| s.flair = 1.0);
        let (plain, _) = duels(300, |s| s.flair = 0.05);
        let (a, b) = (moves_tried(&showy), moves_tried(&plain));
        assert!(a > b + 0.3, "moves tried: {a} with flair, {b} without");
    }

    #[test]
    fn move_skill_makes_moves_work() {
        let all = |v: f32| {
            move |s: &mut crate::skills::Skills| {
                s.flair = 1.0;
                (s.juke, s.spin, s.stiff_arm, s.truck, s.hurdle) = (v, v, v, v, v);
            }
        };
        let (good, _) = duels(400, all(1.0));
        let (poor, _) = duels(400, all(0.0));
        for mv in ["juke", "spin", "stiff-arm"] {
            let (a, b) = (escaped(&good, mv), escaped(&poor, mv));
            assert!(a > b + 0.1, "{mv}: {a} escaped when skilled, {b} when not");
        }
        // Skilled movers also reach for moves more.
        assert!(moves_tried(&good) > moves_tried(&poor) + 0.1);
    }

    #[test]
    fn jukes_and_spins_move_the_carrier_sideways() {
        // After a juke or spin that works, the carrier is carried well off
        // the line he was running (not just slowed for a tick).
        let mut lateral = Vec::new();
        for seed in 0..300 {
            let mut rng = Pcg32::derive(seed, 11);
            let squads = [Squad::placeholder(&mut rng), Squad::placeholder(&mut rng)];
            let offense = OffenseCall::uniform(&mut rng);
            let defense = DefenseCall::uniform(offense.formation().personnel, &mut rng);
            let setup = PlaySetup::new(
                yard_line_to_x(30.0),
                FIELD_WIDTH / 2.0,
                offense,
                defense,
                &squads[0],
                &squads[1],
            );
            let mut p = Play::new(setup, rng);
            for i in OFFENSE {
                let s = &mut p.players.skills[i];
                (s.flair, s.juke, s.spin) = (1.0, 1.0, 1.0);
            }
            let mut seen = 0;
            let mut watch: Vec<(usize, Vec2, Vec2, u32)> = Vec::new();
            while p.result.is_none() {
                let before = p.players.vel.clone();
                p.step();
                for e in &p.events[seen..] {
                    if let EventKind::Duel {
                        carrier,
                        mv: "juke" | "spin",
                        result: "escaped",
                        ..
                    } = e.kind
                    {
                        let h = carrier as usize;
                        let heading = before[h].normalized_or_zero();
                        watch.push((h, p.players.pos[h], heading, p.tick + 9));
                    }
                }
                seen = p.events.len();
                watch.retain(|&(h, from, heading, at)| {
                    if p.tick < at {
                        return true;
                    }
                    let side = Vec2::new(-heading.y, heading.x);
                    lateral.push((p.players.pos[h] - from).dot(side).abs());
                    false
                });
            }
        }
        assert!(lateral.len() > 30, "only {} jukes and spins", lateral.len());
        let mean = lateral.iter().sum::<f32>() / lateral.len() as f32;
        assert!(mean > 1.0, "carried {mean} yd sideways in 0.3 s");
    }

    #[test]
    fn fumbles_come_loose_and_get_recovered() {
        let (_, recovered) = duels(300, |s| s.ball_security = 0.0);
        assert!(recovered > 0, "no fumble was recovered");
    }

    #[test]
    fn every_move_has_a_counter_and_a_mark() {
        // Rock-paper-scissors: each move beats some technique and loses to
        // another (protecting the ball only ever costs him).
        for mv in MOVES {
            if matches!(mv, Move::None | Move::Protect) {
                continue;
            }
            let best = TECHS.iter().map(|&t| edge(mv, t)).fold(f32::MIN, f32::max);
            let worst = TECHS.iter().map(|&t| edge(mv, t)).fold(f32::MAX, f32::min);
            assert!(best > 0.0 && worst < 0.0, "{mv:?}: {worst}..{best}");
        }
        // And each technique is beaten by something.
        for t in TECHS {
            assert!(MOVES.iter().any(|&m| edge(m, t) > 0.0), "{t:?}");
        }
    }
}
