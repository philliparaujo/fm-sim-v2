//! Ratings (plan §4, D10): what a player is, as 0–1 attributes, and how
//! each one becomes the sim's settings.
//!
//! Every attribute is a straight line onto one or more sim settings
//! ([`profile`]). Two kinds:
//! - **Absolute**: the same line for every position, so a fast lineman and
//!   a fast receiver run the same speed. SPD, ACC, AGI, STR, JMP, STA, DUR,
//!   THP, THA, KPW, KAC, and the 0–1 technique skills (RTE, VIS, ELU, BSC,
//!   PBK, RBK, PMV, FMV, BSH, TAK, HIT), which the sim reads directly.
//! - **Against his position** (CTH, AWR, MCV, PRC): 0.5 is the position's
//!   average, and the setting scales from there (`RELATIVE`). These are
//!   settings whose sensible range differs by position (a safety's hands
//!   and a receiver's are different scales).
//!
//! Generation means per position ([`mean`]) are set so an average player
//! reproduces the placeholder profiles the sim was tuned on (a test checks
//! it). A player's quality `q` (0 is an average starter, 1 per σ) moves
//! the attributes his position's OVR uses (`ρ` = `QUALITY_CORR`, scaled by
//! `QUALITY_SPREAD`); the others vary on their own.
//!
//! OVR ([`ovr`]): a weighted average of a small set per position
//! (`weights`), of each attribute's closeness to its ideal (1, except ELU
//! 0.9 and HIT 0.8: a runner who always tries moves, or a hitter who
//! always goes for the big one, is worse), put on a scale where the
//! average starter is 60 and one σ of starters is `OVR_PER_SIGMA`.
//!
//! Grades ([`grade`]): letters from that same closeness (`GRADES`).
//!
//! Move unlocks (D20): the spin and the hurdle are moves a ball carrier
//! has only once ELU (spin) or JMP and ELU (hurdle) reach `UNLOCKS`'s
//! thresholds; until then the sim's skill for them is 0.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use sim::players::{Physical, Position};
use sim::rng::Pcg32;
use sim::skills::{Profile, Skills};

pub const ATTRS: usize = 26;
pub type Ratings = [f32; ATTRS];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Attr {
    Spd,
    Acc,
    Agi,
    Str,
    Jmp,
    Sta,
    Dur,
    Thp,
    Tha,
    Cth,
    Rte,
    Awr,
    Mcv,
    Vis,
    Elu,
    Bsc,
    Pbk,
    Rbk,
    Pmv,
    Fmv,
    Bsh,
    Tak,
    Hit,
    Prc,
    Kpw,
    Kac,
}

impl Attr {
    pub const ALL: [Attr; ATTRS] = [
        Attr::Spd,
        Attr::Acc,
        Attr::Agi,
        Attr::Str,
        Attr::Jmp,
        Attr::Sta,
        Attr::Dur,
        Attr::Thp,
        Attr::Tha,
        Attr::Cth,
        Attr::Rte,
        Attr::Awr,
        Attr::Mcv,
        Attr::Vis,
        Attr::Elu,
        Attr::Bsc,
        Attr::Pbk,
        Attr::Rbk,
        Attr::Pmv,
        Attr::Fmv,
        Attr::Bsh,
        Attr::Tak,
        Attr::Hit,
        Attr::Prc,
        Attr::Kpw,
        Attr::Kac,
    ];

    pub fn abbr(self) -> &'static str {
        INFO[self as usize].0
    }

    pub fn label(self) -> &'static str {
        INFO[self as usize].1
    }

    /// The value that plays best.
    pub fn ideal(self) -> f32 {
        INFO[self as usize].2
    }

    /// Generation spread (σ, rating units) around the position mean.
    pub fn spread(self) -> f32 {
        INFO[self as usize].3
    }

    pub fn from_abbr(abbr: &str) -> Option<Attr> {
        Attr::ALL
            .into_iter()
            .find(|a| a.abbr().eq_ignore_ascii_case(abbr))
    }
}

/// (abbreviation, name, ideal, generation σ)
const INFO: [(&str, &str, f32, f32); ATTRS] = [
    ("SPD", "Speed", 1.0, 0.07),
    ("ACC", "Acceleration", 1.0, 0.09),
    ("AGI", "Agility", 1.0, 0.12),
    ("STR", "Strength", 1.0, 0.12),
    ("JMP", "Jumping", 1.0, 0.10),
    ("STA", "Stamina", 1.0, 0.15),
    ("DUR", "Durability", 1.0, 0.15),
    ("THP", "Throw power", 1.0, 0.085),
    ("THA", "Throw accuracy", 1.0, 0.08),
    ("CTH", "Catching", 1.0, 0.12),
    ("RTE", "Route running", 1.0, 0.12),
    ("AWR", "Awareness", 1.0, 0.11),
    ("MCV", "Man coverage", 1.0, 0.10),
    ("VIS", "Vision", 1.0, 0.10),
    ("ELU", "Elusiveness", 0.9, 0.12),
    ("BSC", "Ball security", 1.0, 0.10),
    ("PBK", "Pass blocking", 1.0, 0.10),
    ("RBK", "Run blocking", 1.0, 0.10),
    ("PMV", "Power moves", 1.0, 0.10),
    ("FMV", "Finesse moves", 1.0, 0.10),
    ("BSH", "Block shedding", 1.0, 0.10),
    ("TAK", "Tackling", 1.0, 0.10),
    ("HIT", "Hit power", 0.8, 0.10),
    ("PRC", "Play recognition", 1.0, 0.10),
    ("KPW", "Kick power", 1.0, 0.05),
    ("KAC", "Kick accuracy", 1.0, 0.067),
];

/// How strongly quality moves the attributes his OVR uses, and how far.
const QUALITY_CORR: f32 = 0.75;
const QUALITY_SPREAD: f32 = 1.3;
const OVR_PER_SIGMA: f32 = 10.0;
/// Relative attributes: the setting is the position's base × (`RELATIVE.0`
/// − `RELATIVE.1` × rating) for times (lower is better), so 0.5 gives the
/// base, 1 gives 0.4 of it and 0 gives 1.6 of it.
const RELATIVE: (f32, f32) = (1.6, 1.2);
/// Catching: the chance to drop a clean ball is the position's base ×
/// (`DROPS.0` − `DROPS.1` × CTH).
const DROPS: (f32, f32) = (1.7, 1.4);
/// (closeness at least, letter)
const GRADES: [(f32, &str); 12] = [
    (0.90, "A+"),
    (0.82, "A"),
    (0.76, "A-"),
    (0.70, "B+"),
    (0.64, "B"),
    (0.58, "B-"),
    (0.53, "C+"),
    (0.47, "C"),
    (0.42, "C-"),
    (0.37, "D+"),
    (0.32, "D"),
    (0.27, "D-"),
];

/// Moves a ball carrier unlocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Move {
    Spin,
    Hurdle,
}

impl Move {
    pub const ALL: [Move; 2] = [Move::Spin, Move::Hurdle];

    pub fn label(self) -> &'static str {
        match self {
            Move::Spin => "Spin move",
            Move::Hurdle => "Hurdle",
        }
    }

    /// Whether these ratings have earned it.
    pub fn earned(self, r: &Ratings) -> bool {
        UNLOCKS
            .iter()
            .filter(|(m, _, _)| *m == self)
            .all(|&(_, a, min)| r[a as usize] >= min)
    }
}

/// (move, attribute, at least): every row for a move must hold.
const UNLOCKS: [(Move, Attr, f32); 3] = [
    (Move::Spin, Attr::Elu, 0.6),
    (Move::Hurdle, Attr::Jmp, 0.65),
    (Move::Hurdle, Attr::Elu, 0.5),
];

/// The defensive line's two builds: ends (lighter, quicker, finesse) and
/// tackles (heavier, power). The depth chart lines them up end, tackle,
/// tackle, end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style {
    Edge,
    Interior,
}

/// Generation mean of each attribute for a position (and line style).
pub fn mean(position: Position, style: Option<Style>) -> Ratings {
    use Position::*;
    // SPD ACC AGI STR JMP STA DUR THP THA CTH RTE AWR MCV VIS ELU BSC PBK RBK PMV FMV BSH TAK HIT PRC KPW KAC
    match (position, style) {
        (Qb, _) => [
            0.444, 0.5, 0.5, 0.45, 0.4, 0.5, 0.5, 0.607, 0.6, 0.5, 0.3, 0.5, 0.5, 0.5, 0.3, 0.5,
            0.1, 0.1, 0.1, 0.1, 0.2, 0.2, 0.1, 0.5, 0.0, 0.0,
        ],
        (Rb, _) => [
            0.722, 0.8, 0.6, 0.5, 0.6, 0.5, 0.5, 0.07, 0.0, 0.5, 0.45, 0.5, 0.5, 0.55, 0.5, 0.6,
            0.4, 0.35, 0.2, 0.2, 0.3, 0.3, 0.3, 0.5, 0.0, 0.0,
        ],
        (Wr, _) => [
            0.833, 0.8, 0.6, 0.4, 0.75, 0.5, 0.5, 0.07, 0.0, 0.5, 0.6, 0.5, 0.5, 0.45, 0.5, 0.5,
            0.15, 0.3, 0.1, 0.2, 0.3, 0.25, 0.2, 0.5, 0.0, 0.0,
        ],
        (Te, _) => [
            0.556, 0.55, 0.45, 0.55, 0.5, 0.5, 0.5, 0.07, 0.0, 0.5, 0.45, 0.5, 0.5, 0.4, 0.25,
            0.55, 0.45, 0.5, 0.25, 0.2, 0.35, 0.35, 0.35, 0.5, 0.0, 0.0,
        ],
        (Ol, _) => [
            0.167, 0.2, 0.4, 0.6, 0.1, 0.5, 0.5, 0.07, 0.0, 0.5, 0.0, 0.5, 0.5, 0.3, 0.1, 0.3, 0.5,
            0.5, 0.2, 0.1, 0.3, 0.3, 0.3, 0.5, 0.0, 0.0,
        ],
        (Dl, Some(Style::Edge)) => [
            0.472, 0.5, 0.45, 0.6, 0.4, 0.5, 0.5, 0.07, 0.0, 0.5, 0.0, 0.5, 0.5, 0.3, 0.1, 0.3,
            0.2, 0.2, 0.45, 0.65, 0.5, 0.55, 0.5, 0.5, 0.0, 0.0,
        ],
        (Dl, _) => [
            0.278, 0.3, 0.45, 0.6, 0.4, 0.5, 0.5, 0.07, 0.0, 0.5, 0.0, 0.5, 0.5, 0.3, 0.1, 0.3,
            0.2, 0.2, 0.6, 0.4, 0.5, 0.55, 0.5, 0.5, 0.0, 0.0,
        ],
        (Lb, _) => [
            0.583, 0.6, 0.5, 0.55, 0.55, 0.5, 0.5, 0.07, 0.0, 0.5, 0.0, 0.5, 0.5, 0.4, 0.25, 0.4,
            0.3, 0.3, 0.4, 0.4, 0.45, 0.6, 0.55, 0.5, 0.0, 0.0,
        ],
        (Cb, _) => [
            0.806, 0.8, 0.6, 0.4, 0.75, 0.5, 0.5, 0.07, 0.0, 0.5, 0.0, 0.5, 0.5, 0.45, 0.45, 0.45,
            0.15, 0.2, 0.2, 0.35, 0.3, 0.45, 0.4, 0.5, 0.0, 0.0,
        ],
        (S, _) => [
            0.722, 0.7, 0.55, 0.45, 0.7, 0.5, 0.5, 0.07, 0.0, 0.5, 0.0, 0.5, 0.5, 0.45, 0.45, 0.45,
            0.2, 0.25, 0.3, 0.35, 0.35, 0.55, 0.55, 0.5, 0.0, 0.0,
        ],
        (K, _) => [
            0.333, 0.4, 0.4, 0.3, 0.4, 0.5, 0.5, 0.07, 0.0, 0.5, 0.0, 0.5, 0.5, 0.4, 0.3, 0.5, 0.1,
            0.1, 0.1, 0.1, 0.1, 0.2, 0.1, 0.5, 0.5625, 0.667,
        ],
        (P, _) => [
            0.333, 0.4, 0.4, 0.3, 0.4, 0.5, 0.5, 0.07, 0.0, 0.5, 0.0, 0.5, 0.5, 0.4, 0.3, 0.5, 0.1,
            0.1, 0.1, 0.1, 0.1, 0.2, 0.1, 0.5, 0.719, 0.444,
        ],
    }
}

/// OVR weights: a small set per position.
pub fn weights(position: Position) -> &'static [(Attr, f32)] {
    use Attr::*;
    match position {
        Position::Qb => &[(Tha, 4.0), (Thp, 3.0), (Awr, 2.0), (Spd, 1.0)],
        Position::Rb => &[
            (Spd, 3.0),
            (Acc, 2.0),
            (Elu, 2.0),
            (Vis, 2.0),
            (Bsc, 1.0),
            (Str, 1.0),
            (Cth, 1.0),
        ],
        Position::Wr => &[(Spd, 3.0), (Cth, 3.0), (Rte, 3.0), (Acc, 1.0), (Jmp, 1.0)],
        Position::Te => &[
            (Cth, 2.0),
            (Rte, 2.0),
            (Rbk, 2.0),
            (Pbk, 1.0),
            (Spd, 1.0),
            (Str, 1.0),
        ],
        Position::Ol => &[(Pbk, 3.0), (Rbk, 3.0), (Str, 2.0), (Agi, 1.0)],
        Position::Dl => &[
            (Pmv, 2.0),
            (Fmv, 2.0),
            (Bsh, 2.0),
            (Str, 2.0),
            (Acc, 1.0),
            (Tak, 1.0),
        ],
        Position::Lb => &[(Tak, 3.0), (Prc, 2.0), (Bsh, 2.0), (Spd, 2.0), (Mcv, 1.0)],
        Position::Cb => &[(Mcv, 3.0), (Spd, 3.0), (Awr, 2.0), (Acc, 1.0), (Jmp, 1.0)],
        Position::S => &[
            (Spd, 2.0),
            (Awr, 2.0),
            (Tak, 2.0),
            (Mcv, 1.0),
            (Prc, 1.0),
            (Hit, 1.0),
        ],
        Position::K => &[(Kac, 3.0), (Kpw, 2.0)],
        Position::P => &[(Kpw, 3.0), (Kac, 2.0)],
    }
}

/// How close a rating is to its attribute's ideal (1 at the ideal).
pub fn closeness(attr: Attr, rating: f32) -> f32 {
    1.0 - (rating - attr.ideal()).abs()
}

pub fn grade(attr: Attr, rating: f32) -> &'static str {
    letter(closeness(attr, rating))
}

pub fn letter(closeness: f32) -> &'static str {
    GRADES
        .iter()
        .find(|(min, _)| closeness >= *min)
        .map_or("F", |(_, l)| l)
}

/// The weighted closeness behind OVR.
fn raw_ovr(position: Position, r: &Ratings) -> f32 {
    let w = weights(position);
    let total: f32 = w.iter().map(|(_, w)| w).sum();
    w.iter()
        .map(|&(a, w)| w * closeness(a, r[a as usize]))
        .sum::<f32>()
        / total
}

/// Overall rating: 60 is an average starter, `OVR_PER_SIGMA` per σ.
pub fn ovr(position: Position, r: &Ratings) -> u8 {
    let (mean, sd) = reference()[position as usize];
    let v = 60.0 + OVR_PER_SIGMA * (raw_ovr(position, r) - mean) / sd;
    v.round().clamp(1.0, 99.0) as u8
}

/// Raw OVR mean and σ among starters (q ~ N(0, 1)) at each position, from
/// a fixed sample.
fn reference() -> &'static [(f32, f32); 11] {
    static REF: OnceLock<[(f32, f32); 11]> = OnceLock::new();
    REF.get_or_init(|| {
        let mut out = [(0.0, 1.0); 11];
        for position in Position::ALL {
            let mut rng = Pcg32::new(0x0_5ca1e, position as u64);
            let n = 800;
            let raws: Vec<f32> = (0..n)
                .map(|k| {
                    let style = style_for(position, k);
                    let q = rng.normal();
                    raw_ovr(position, &generate(position, style, q, &mut rng))
                })
                .collect();
            let m = raws.iter().sum::<f32>() / n as f32;
            let var = raws.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / n as f32;
            out[position as usize] = (m, var.sqrt().max(1e-4));
        }
        out
    })
}

/// A sample's line style: alternate ends and tackles.
fn style_for(position: Position, k: usize) -> Option<Style> {
    (position == Position::Dl).then_some(if k.is_multiple_of(2) {
        Style::Edge
    } else {
        Style::Interior
    })
}

/// Ratings for a player of quality `q` (0 an average starter).
pub fn generate(position: Position, style: Option<Style>, q: f32, rng: &mut Pcg32) -> Ratings {
    let noise: Ratings = core::array::from_fn(|_| rng.normal());
    from_quality(position, style, q, &noise)
}

/// Ratings from quality and fixed per-attribute noise (so a roster can be
/// re-leveled without redrawing its players).
pub fn from_quality(position: Position, style: Option<Style>, q: f32, noise: &Ratings) -> Ratings {
    let m = mean(position, style);
    let used = weights(position);
    let own = (1.0 - QUALITY_CORR * QUALITY_CORR).sqrt();
    core::array::from_fn(|i| {
        let a = Attr::ALL[i];
        let z = if used.iter().any(|(u, _)| *u == a) {
            QUALITY_SPREAD * QUALITY_CORR * q + own * noise[i]
        } else {
            noise[i]
        };
        (m[i] + a.spread() * z).clamp(0.0, 1.0)
    })
}

/// Body size means: (height in inches, weight in pounds).
pub fn body_mean(position: Position, style: Option<Style>) -> (f32, f32) {
    use Position::*;
    match (position, style) {
        (Qb, _) => (75.0, 222.0),
        (Rb, _) => (70.5, 214.0),
        (Wr, _) => (73.0, 200.0),
        (Te, _) => (76.5, 250.0),
        (Ol, _) => (77.0, 312.0),
        (Dl, Some(Style::Edge)) => (76.5, 260.0),
        (Dl, _) => (75.5, 307.0),
        (Lb, _) => (74.0, 240.0),
        (Cb, _) => (71.5, 196.0),
        (S, _) => (72.5, 206.0),
        (K, _) => (72.5, 196.0),
        (P, _) => (74.5, 212.0),
    }
}

/// Position bases for the relative settings and body reach:
/// (hands, reaction s, mirror s, diagnose s, reach yd, hand height yd).
fn base(position: Position) -> (f32, f32, f32, f32, f32, f32) {
    use Position::*;
    match position {
        Qb => (0.75, 0.35, 0.45, 0.5, 0.85, 2.62),
        K | P => (0.7, 0.35, 0.5, 0.5, 0.85, 2.6),
        Rb => (0.955, 0.3, 0.45, 0.5, 0.85, 2.52),
        Wr => (0.975, 0.25, 0.4, 0.5, 0.95, 2.66),
        Te => (0.965, 0.3, 0.45, 0.5, 0.95, 2.78),
        Ol => (0.3, 0.5, 0.6, 0.5, 0.9, 2.76),
        Dl => (0.4, 0.35, 0.5, 0.3, 1.0, 2.8),
        Lb => (0.55, 0.3, 0.32, 0.45, 0.92, 2.7),
        Cb => (0.62, 0.25, 0.22, 0.6, 0.92, 2.6),
        S => (0.62, 0.22, 0.28, 0.55, 0.92, 2.65),
    }
}

fn lerp(lo: f32, hi: f32, t: f32) -> f32 {
    lo + (hi - lo) * t
}

/// A player's body and ratings, plus the moves he has, as the sim's profile.
pub struct Body {
    pub position: Position,
    pub style: Option<Style>,
    pub height: f32,
    pub weight: f32,
}

/// The sim profile for these ratings (the mapping in the module header).
pub fn profile(id: u32, body: &Body, r: &Ratings, moves: &[Move]) -> Profile {
    let at = |a: Attr| r[a as usize];
    let p = body.position;
    let (hands, reaction, mirror, diagnose, reach, hand_height) = base(p);
    let (mean_height, _) = body_mean(p, body.style);
    let taller = body.height - mean_height;
    let time = |base: f32, a: Attr| base * (RELATIVE.0 - RELATIVE.1 * at(a));
    let accel = lerp(5.4, 9.4, at(Attr::Acc));
    let phys = Physical {
        speed: lerp(7.0, 10.6, at(Attr::Spd)),
        accel,
        cut: accel * lerp(1.25, 1.75, at(Attr::Agi)),
        mass: body.weight,
        strength: lerp(0.8, 1.2, at(Attr::Str)),
    };
    let elu = at(Attr::Elu);
    let has = |m: Move| moves.contains(&m);
    let skills = Skills {
        arm: lerp(18.0, 32.0, at(Attr::Thp)),
        accuracy: lerp(0.06, 0.01, at(Attr::Tha)),
        hands: (1.0 - (1.0 - hands) * (DROPS.0 - DROPS.1 * at(Attr::Cth))).clamp(0.1, 0.995),
        reach: reach + taller * 0.012,
        height: hand_height + taller * 0.033,
        leap: lerp(2.4, 4.4, at(Attr::Jmp)),
        reaction: time(reaction, Attr::Awr).max(0.1),
        mirror: time(mirror, Attr::Mcv).max(0.1),
        route: at(Attr::Rte),
        power: at(Attr::Pmv),
        finesse: at(Attr::Fmv),
        pass_block: at(Attr::Pbk),
        run_block: at(Attr::Rbk),
        shed: at(Attr::Bsh),
        vision: at(Attr::Vis),
        diagnose: time(diagnose, Attr::Prc).max(0.15),
        scramble: if p == Position::Qb {
            0.55 * at(Attr::Spd)
        } else {
            0.0
        },
        juke: elu,
        spin: if has(Move::Spin) { 0.9 * elu } else { 0.0 },
        stiff_arm: 0.9 * at(Attr::Str),
        truck: 0.9 * at(Attr::Str),
        hurdle: if has(Move::Hurdle) {
            0.6 * at(Attr::Jmp)
        } else {
            0.0
        },
        flair: 0.1 + 0.8 * elu,
        tackle: at(Attr::Tak),
        hit: at(Attr::Hit),
        ball_security: at(Attr::Bsc),
        kick_power: lerp(18.0, 34.0, at(Attr::Kpw)),
        kick_accuracy: lerp(0.10, 0.01, at(Attr::Kac)),
    };
    Profile {
        id,
        phys,
        skills,
        drain: lerp(1.4, 0.6, at(Attr::Sta)),
        fragility: lerp(1.6, 0.4, at(Attr::Dur)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn average(position: Position, style: Option<Style>) -> Profile {
        let (height, weight) = body_mean(position, style);
        let body = Body {
            position,
            style,
            height,
            weight,
        };
        profile(1, &body, &mean(position, style), &[])
    }

    #[test]
    fn an_average_player_matches_the_placeholder_the_sim_was_tuned_on() {
        let close = |a: f32, b: f32, tol: f32, what: &str, p: Position| {
            assert!((a - b).abs() <= tol, "{} {what}: {a} vs {b}", p.label());
        };
        for position in Position::ALL {
            let style = (position == Position::Dl).then_some(Style::Edge);
            let p = average(position, style);
            let mut rng = Pcg32::new(1, 1);
            // The placeholder's means: average many draws.
            let n = 400;
            let mut sum = Profile::default();
            let (mut speed, mut accel, mut hands, mut arm, mut kick) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for _ in 0..n {
                let q = Profile::placeholder(position, &mut rng);
                speed += q.phys.speed;
                accel += q.phys.accel;
                hands += q.skills.hands;
                arm += q.skills.arm;
                kick += q.skills.kick_power;
                sum.skills.pass_block += q.skills.pass_block;
                sum.skills.tackle += q.skills.tackle;
                sum.skills.mirror += q.skills.mirror;
            }
            let n = n as f32;
            if position != Position::Dl {
                close(p.phys.speed, speed / n, 0.05, "speed", position);
                close(p.phys.accel, accel / n, 0.06, "accel", position);
            }
            close(p.skills.hands, hands / n, 0.01, "hands", position);
            close(
                p.skills.mirror,
                sum.skills.mirror / n,
                0.02,
                "mirror",
                position,
            );
            close(
                p.skills.pass_block,
                sum.skills.pass_block / n,
                0.03,
                "pb",
                position,
            );
            close(
                p.skills.tackle,
                sum.skills.tackle / n,
                0.03,
                "tackle",
                position,
            );
            if position == Position::Qb {
                close(p.skills.arm, arm / n, 0.2, "arm", position);
            }
            if matches!(position, Position::K | Position::P) {
                close(p.skills.kick_power, kick / n, 0.2, "kick power", position);
            }
            close(p.phys.strength, 1.0, 0.1, "strength", position);
        }
    }

    #[test]
    fn ovr_centers_starters_at_sixty_and_rises_with_quality() {
        let mut rng = Pcg32::new(9, 9);
        for position in Position::ALL {
            let n = 300;
            let avg: f32 = (0..n)
                .map(|k| {
                    let q = rng.normal();
                    ovr(
                        position,
                        &generate(position, style_for(position, k), q, &mut rng),
                    ) as f32
                })
                .sum::<f32>()
                / n as f32;
            assert!((avg - 60.0).abs() < 2.5, "{}: {avg}", position.label());
            let star = ovr(position, &generate(position, None, 2.5, &mut rng));
            let scrub = ovr(position, &generate(position, None, -2.0, &mut rng));
            assert!(
                star > 72 && scrub < 50,
                "{}: {star} {scrub}",
                position.label()
            );
        }
    }

    #[test]
    fn grades_run_from_f_to_a_plus() {
        assert_eq!(grade(Attr::Spd, 1.0), "A+");
        assert_eq!(grade(Attr::Spd, 0.5), "C");
        assert_eq!(grade(Attr::Spd, 0.1), "F");
        // Past its ideal, hit power grades down again.
        assert_eq!(grade(Attr::Hit, 0.8), "A+");
        assert!(closeness(Attr::Hit, 1.0) < closeness(Attr::Hit, 0.85));
    }

    #[test]
    fn moves_unlock_at_their_thresholds() {
        let mut r = mean(Position::Rb, None);
        r[Attr::Elu as usize] = 0.55;
        assert!(!Move::Spin.earned(&r));
        r[Attr::Elu as usize] = 0.6;
        assert!(Move::Spin.earned(&r));
        r[Attr::Jmp as usize] = 0.7;
        assert!(Move::Hurdle.earned(&r));
    }
}
