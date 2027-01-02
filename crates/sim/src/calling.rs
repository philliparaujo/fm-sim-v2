//! Play calling (plan §5.7): Smart, Tendency and Uniform modes, and the three
//! suggestions coach mode offers.
//!
//! - **Uniform**: random among legal calls ([`OffenseCall::uniform`],
//!   [`DefenseCall::uniform`]).
//! - **Tendency**: the team's sliders ([`Tendencies`]) and nothing else.
//! - **Smart**: the sliders, bent by the situation (down, distance, field
//!   zone, score, time) and by what has worked in this game ([`Memory`]).
//!
//! Calls are drawn by weighted chance. An offensive call is a play type
//! (pass share), then a formation for it, then a concept; a defensive call
//! is a package for the offense's personnel, then a coverage.
//!
//! Coach mode's three suggestions ([`offense_options`], [`defense_options`])
//! are drawn from Smart's weights, so they change from snap to snap, and
//! built to be different kinds of call: on offense always at least one run
//! and one pass, each with its own formation; on defense one pressure look
//! (a blitz or tight man, the all-out one at least `BLITZ_SHARE` of the time),
//! one single-high zone and one two-high shell, each with its own package.
//! The first is drawn exactly as Smart would call the snap, and is the
//! recommendation: a coach who always takes it plays as the AI would
//! (`harness coach`). The others are the alternatives to it.
//!
//! The defense also decides whether to watch the quarterback's legs
//! ([`QbWatch`]): by how much of a runner he is (`WATCH`) and what he has
//! run for so far (`HURT_FROM`, `HURT_BY`), or as often as the playbook
//! says (`Tendencies::qb_watch`); a spy or a contain rush by coverage
//! (`SPY`).
//!
//! The package follows the offense's personnel and the down; the base
//! slider (`Tendencies::base`) settles the looks in between (`BASE_PULL`).
//! What each package is worth: `harness fronts`.
//!
//! Smart's knobs:
//! - Pass share by situation (`pass_share`): long yardage throws, short
//!   yardage and the goal line run, trailing late throws, leading late runs.
//! - Concept depth (`PassConcept::depth`) against what's needed: on 3rd and
//!   4th down a concept that throws short of the sticks is down-weighted
//!   (`SHORT_OF_STICKS`); in the red zone so are concepts deeper than the
//!   field left (`NO_ROOM`). `deep` tilts toward deep concepts everywhere.
//! - Memory: each concept's success rate against each coverage family it
//!   has met (shrunk toward `PRIOR` by `PRIOR_WEIGHT` plays), weighted by
//!   how often the opponent has shown each family; each run gap's success;
//!   the opponent's pass rate; and, on defense, the success each own
//!   coverage family has allowed. A rate above or below `PRIOR` multiplies
//!   a call's weight by exp(`MEMORY_PULL` × difference). Trick plays (the
//!   flea flicker and halfback pass) keep their small weight whatever the
//!   memory or the `deep` tilt says: a surprise stops working if it's
//!   called because it worked. Memory can make screens rarer, never more
//!   common, for the same reason.
//! - Counters: quick concepts against a defense that brings pressure
//!   (`BLITZ_ANSWER`); more runs against two-deep shells (`TWO_HIGH_RUN`);
//!   on defense, two-deep shells against a passing team and eight in the
//!   box against a running one (`TENDENCY_ANSWER`).
//! - The quarterback: his designed runs and the read options are called more
//!   the more of a runner he is (`QB_RUN`, `QB_READ`; [`runner`]), unless the
//!   playbook sets that itself (`Tendencies::qb_run`).
//! - Pressure: an offense whose passer has been hurried more than usual
//!   lately ([`Memory::heat`]) calls more quick passes, screens, draws and
//!   passes with the back blocking, and fewer deep drops; one whose passer
//!   has had time does the reverse (`HEAT_PULL`). `game` has him throw a
//!   little sooner too.
//! - Short yardage and the goal line: on 3rd or 4th and 2 or less, or
//!   inside the 3, the light packages keep `SHORT_LIGHT` of their weight
//!   and base and the 5-2 gain; inside `GOAL_LINE_YARD`, or on 3rd/4th and
//!   1, the 5-3 goal line comes in (`GOAL_LINE`, less against 11 and 10
//!   personnel). A package only plays coverages it allows
//!   (`DefPackage::allows`).

use serde::{Deserialize, Serialize};

use crate::formation::FORMATIONS;
use crate::math::exp;
use crate::personnel::{DefPackage, OffPersonnel};
use crate::playbook::{
    Coverage, DefenseCall, OffenseCall, OffensePlay, PASS_CONCEPTS, PassTrick, QbWatch,
    RUN_CONCEPTS, RouteKind, RunCarrier, RunScheme,
};
use crate::rng::Pcg32;
use crate::skills::Profile;

/// From here in (yards from its own goal line) the offense runs more.
const CLOSE_IN: f32 = 88.0;
const PRIOR: f32 = 0.45;
const PRIOR_WEIGHT: f32 = 4.0;
const MEMORY_PULL: f32 = 3.0;
const SHORT_OF_STICKS: f32 = 0.3;
const NO_ROOM: f32 = 0.3;
const BLITZ_ANSWER: f32 = 1.5;
const TWO_HIGH_RUN: f32 = 0.06;
const TENDENCY_ANSWER: f32 = 1.3;
/// The usual share of dropbacks hurried; how fast a team's own running
/// average moves (per dropback); and how hard it pulls the calls toward
/// quick passes, screens, draws and extra blockers.
const HURRIED: f32 = 0.27;
const HEAT_RATE: f32 = 0.12;
const HEAT_PULL: f32 = 2.5;
/// Within this of the line to gain a sneak gets this many times its weight.
const SNEAK_AT: f32 = 1.0;
const SNEAK: f32 = 60.0;
/// The weight of the quarterback's designed runs, and of the read options,
/// for one who never runs, and per unit of how much of a runner he is
/// ([`runner`]).
const QB_RUN: (f32, f32) = (0.1, 4.0);
const QB_READ: (f32, f32) = (0.3, 2.2);
/// Watching the quarterback ([`watch_level`]): (per unit of runner past,
/// this much of one), and the most it's done unless a coach asks for more.
const WATCH: (f32, f32) = (1.1, 0.25);
const WATCH_MOST: f32 = 0.7;
/// Every yard he has run for past `HURT_FROM` in this game adds this.
const HURT_FROM: f32 = 25.0;
const HURT_BY: f32 = 0.01;
/// Of those, the share with a spy, in man and in zone; the rest contain.
const SPY: (f32, f32) = (0.8, 0.6);
const BLITZ_SHARE: f32 = 0.4;
/// The fire zone's weight per unit of the blitz slider.
const FIRE_ZONE: f32 = 2.7;
/// The safety blitz's and Cover 2 Fire's, the same way.
const SAFETY_BLITZ: f32 = 1.2;
const TWO_FIRE: f32 = 1.0;
/// Dropping eight: its weight on an ordinary down, and how many times that
/// on 3rd and long or against a two-minute drill.
const DROP_EIGHT: f32 = 0.1;
const DROP_EIGHT_LONG: f32 = 5.0;
/// Short yardage (3rd or 4th and 2 or less, or inside the 3): the light
/// packages (nickel, dime, mug) keep this share of their weight.
const SHORT_LIGHT: f32 = 0.35;
/// The goal-line package's weight inside `GOAL_LINE_YARD` or on 3rd/4th
/// and a yard, against heavy personnel (12, 13, 21); against 11 and 10 it
/// gets `GOAL_LINE_11` and `GOAL_LINE_10` of that.
const GOAL_LINE: f32 = 2.2;
const GOAL_LINE_YARD: f32 = 97.0;
const GOAL_LINE_11: f32 = 0.6;
const GOAL_LINE_10: f32 = 0.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum CallMode {
    Smart,
    Tendency,
    Uniform,
}

/// How far the base slider moves the package: at either end, the heavy
/// packages' weights change by e^±`BASE_PULL` and the light ones' by the
/// opposite. Three receivers still bring mostly nickel, and two backs mostly
/// base: it settles the ones in between.
const BASE_PULL: f32 = 0.9;
/// Base against four receivers, for a team that only plays base.
const BASE_10: f32 = 0.1;

/// A team's play-calling sliders, each 0–1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tendencies {
    /// Share of pass calls on an ordinary down.
    pub pass: f32,
    /// Liking for deep concepts.
    pub deep: f32,
    /// Share of runs aimed outside the tackles (C and D gaps).
    pub outside: f32,
    /// Share of heavy personnel (two backs or two tight ends).
    pub heavy: f32,
    /// How often the defense brings pressure (Cover 0, Cover 1).
    pub blitz: f32,
    /// Man coverage rather than zone.
    pub man: f32,
    /// Two deep safeties rather than one.
    pub two_high: f32,
    /// Base personnel (four linemen and three linebackers, or a 5-2)
    /// rather than nickel and dime, against whatever the offense has out
    /// there; ½ follows the offense's personnel alone (`BASE_PULL`).
    #[serde(default = "half")]
    pub base: f32,
    /// How much the quarterback's designed runs and read options are
    /// called, on the scale of [`runner`]; `None` goes by the passer in the
    /// game (`CallSituation::qb`).
    #[serde(default)]
    pub qb_run: Option<f32>,
    /// How often the defense keeps an eye on the quarterback's legs, with
    /// a contain rush or a spy; `None` goes by the passer it faces and what
    /// he has run for in the game ([`watch_level`]).
    #[serde(default)]
    pub qb_watch: Option<f32>,
}

fn half() -> f32 {
    0.5
}

impl Default for Tendencies {
    fn default() -> Self {
        Self {
            pass: 0.56,
            deep: 0.5,
            outside: 0.45,
            heavy: 0.35,
            blitz: 0.35,
            man: 0.4,
            two_high: 0.5,
            base: 0.5,
            qb_run: None,
            qb_watch: None,
        }
    }
}

/// What the caller knows about the snap coming up, from the offense's side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CallSituation {
    pub down: u8,
    pub distance: f32,
    /// Yards from the offense's own goal line.
    pub yard: f32,
    /// Offense's score minus the defense's.
    pub lead: i32,
    pub period: u8,
    /// Seconds left in the period.
    pub clock: f32,
    /// The offense is in its two-minute drill.
    pub hurry: bool,
    /// How much of a runner the offense's quarterback is ([`runner`]).
    pub qb: f32,
}

/// Coverage families for memory: man, one deep safety in zone, two deep.
fn family(c: Coverage) -> usize {
    use Coverage::*;
    match c {
        Cover0 | Cover1 | Cover2Man | SafetyBlitz | Bracket => 0,
        Cover3 | FireZone | Cloud | DropEight => 1,
        Cover2 | Cover4 | Cover6 | Tampa2 | Cover8 | Invert | TwoFire => 2,
    }
}

fn two_high(c: Coverage) -> bool {
    look(c) == Look::TwoHigh
}

fn pressure(c: Coverage) -> bool {
    look(c) == Look::Pressure && c != Coverage::Bracket
}

/// The three kinds of call coach mode offers one of each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    /// A blitz, or tight man with one deep.
    Pressure,
    /// Zone with one safety deep.
    SingleHigh,
    TwoHigh,
}

fn look(c: Coverage) -> Look {
    use Coverage::*;
    match c {
        Cover0 | Cover1 | FireZone | SafetyBlitz | TwoFire | Bracket => Look::Pressure,
        Cover3 | Cloud | DropEight => Look::SingleHigh,
        Cover2 | Cover2Man | Cover4 | Cover6 | Tampa2 | Cover8 | Invert => Look::TwoHigh,
    }
}

/// (plays, successes).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Stat(f32, f32);

impl Stat {
    fn add(&mut self, success: bool) {
        self.0 += 1.0;
        self.1 += f32::from(u8::from(success));
    }

    /// Success rate, shrunk toward `PRIOR`.
    fn rate(self) -> f32 {
        (self.1 + PRIOR * PRIOR_WEIGHT) / (self.0 + PRIOR_WEIGHT)
    }
}

/// What a team has learned in this game.
#[derive(Clone, Debug, PartialEq)]
pub struct Memory {
    /// As the offense: by pass concept, against each coverage family.
    pass: Vec<[Stat; 3]>,
    /// As the offense: by run gap (A–D).
    run: [Stat; 4],
    /// Coverage families, two-deep shells and pressure calls the opponent
    /// has shown, out of `seen`.
    families: [f32; 3],
    two_high: f32,
    pressure: f32,
    seen: f32,
    /// As the offense: how often its passer has been hurried lately (a
    /// running average over dropbacks, from the usual `HURRIED`).
    heat: f32,
    /// As the defense: the opponent's snaps and passes.
    opp_snaps: f32,
    opp_passes: f32,
    /// As the defense: success allowed by each own coverage family.
    allowed: [Stat; 3],
    /// As the defense: yards the opponent's quarterback has run for.
    qb_yards: f32,
}

impl Default for Memory {
    fn default() -> Self {
        Self {
            pass: vec![[Stat::default(); 3]; PASS_CONCEPTS.len()],
            run: [Stat::default(); 4],
            families: [0.0; 3],
            two_high: 0.0,
            pressure: 0.0,
            seen: 0.0,
            heat: HURRIED,
            opp_snaps: 0.0,
            opp_passes: 0.0,
            allowed: [Stat::default(); 3],
            qb_yards: 0.0,
        }
    }
}

impl Memory {
    /// After a dropback: whether he was hurried or sacked.
    pub fn dropback(&mut self, hurried: bool) {
        self.heat += HEAT_RATE * (f32::from(u8::from(hurried)) - self.heat);
    }

    /// How much more (or less, below 0) than usual the passer has been
    /// under fire lately, as a share of dropbacks.
    pub fn heat(&self) -> f32 {
        self.heat - HURRIED
    }

    /// After a snap on offense.
    pub fn offense(&mut self, call: &OffenseCall, defense: &DefenseCall, success: bool) {
        let f = family(defense.coverage);
        match call.play {
            OffensePlay::Pass { concept } => self.pass[concept][f].add(success),
            OffensePlay::Run { concept, .. } => {
                self.run[RUN_CONCEPTS[concept].gap.depth()].add(success);
            }
            OffensePlay::Kneel | OffensePlay::Spike => return,
        }
        self.families[f] += 1.0;
        self.two_high += f32::from(u8::from(two_high(defense.coverage)));
        self.pressure += f32::from(u8::from(pressure(defense.coverage)));
        self.seen += 1.0;
    }

    /// After a snap on defense.
    pub fn defense(&mut self, call: &DefenseCall, offense: &OffenseCall, success: bool) {
        if !matches!(
            offense.play,
            OffensePlay::Pass { .. } | OffensePlay::Run { .. }
        ) {
            return;
        }
        self.opp_snaps += 1.0;
        self.opp_passes += f32::from(u8::from(offense.is_pass()));
        self.allowed[family(call.coverage)].add(success);
    }

    /// As the defense: the opponent's quarterback ran for `yards`.
    pub fn quarterback_ran(&mut self, yards: f32) {
        self.qb_yards += yards.max(0.0);
    }

    /// Shares of the opponent's coverage families (a flat prior early on).
    fn family_mix(&self) -> [f32; 3] {
        let k = 3.0;
        let mut out = [0.0; 3];
        for (o, n) in out.iter_mut().zip(self.families) {
            *o = (n + k / 3.0) / (self.seen + k);
        }
        out
    }

    fn share(&self, n: f32) -> f32 {
        (n + 0.5 * PRIOR_WEIGHT) / (self.seen + PRIOR_WEIGHT * 2.0)
    }
}

/// How much of a runner a quarterback is, 0–1: half his top speed, half his
/// urge to run (`Skills::scramble`). An average one is about 0.2.
pub fn runner(qb: &Profile) -> f32 {
    let speed = ((qb.phys.speed - 8.4) / 1.1).clamp(0.0, 1.0);
    let urge = ((qb.skills.scramble - 0.12) / 0.5).clamp(0.0, 1.0);
    0.5 * (speed + urge)
}

/// How often (0–1) a defense watches a quarterback who is this much of a
/// `runner` by its own judgment: a pocket passer never, a pure runner on
/// most snaps.
pub fn watch_level(runner: f32) -> f32 {
    (WATCH.0 * (runner - WATCH.1)).clamp(0.0, WATCH_MOST)
}

/// The share of these calls that keep an eye on him.
fn watch_share(tend: &Tendencies, memory: Option<&Memory>, sit: &CallSituation) -> f32 {
    tend.qb_watch.unwrap_or_else(|| {
        let hurt = memory.map_or(0.0, |m| (m.qb_yards - HURT_FROM).max(0.0) * HURT_BY);
        (watch_level(sit.qb) + hurt).min(WATCH_MOST)
    })
}

/// Contain or a spy (or neither) for this call. Man coverage turns backs
/// to him, so it takes the spy; zone eyes see him, so the rush contains.
/// With no quarterback to fear, or an all-out blitz, neither.
fn watch(
    tend: &Tendencies,
    memory: Option<&Memory>,
    sit: &CallSituation,
    coverage: Coverage,
    rng: &mut Pcg32,
) -> QbWatch {
    if !rng.chance(watch_share(tend, memory, sit)) {
        return QbWatch::None;
    }
    let spy = if coverage.is_man() { SPY.0 } else { SPY.1 };
    if rng.chance(spy) {
        QbWatch::Spy
    } else {
        QbWatch::Contain
    }
}

/// Whether a play "succeeded" by the usual standard: 40% of the distance
/// on 1st down, 60% on 2nd, all of it on 3rd and 4th.
pub fn success(down: u8, distance: f32, gained: f32, touchdown: bool) -> bool {
    let need = match down {
        1 => 0.4,
        2 => 0.6,
        _ => 1.0,
    };
    touchdown || gained >= need * distance
}

/// The offense's call.
pub fn offense_call(
    mode: CallMode,
    tend: &Tendencies,
    memory: &Memory,
    sit: &CallSituation,
    rng: &mut Pcg32,
) -> OffenseCall {
    if mode == CallMode::Uniform {
        return OffenseCall::uniform(rng);
    }
    let smart = mode == CallMode::Smart;
    let w = OffenseWeights::new(tend, smart.then_some(memory), smart.then_some(sit));
    let pass = rng.chance(w.pass);
    let formation = pick(&w.formations[usize::from(pass)], rng);
    let play = if pass {
        OffensePlay::Pass {
            concept: pick(&w.concepts, rng),
        }
    } else {
        // Only the runs this formation can run.
        let runs: Vec<f32> = w
            .runs
            .iter()
            .enumerate()
            .map(|(concept, &x)| {
                let run = OffensePlay::Run {
                    concept,
                    right: true,
                };
                if OffenseCall::legal(&FORMATIONS[formation], run) {
                    x
                } else {
                    0.0
                }
            })
            .collect();
        OffensePlay::Run {
            concept: pick(&runs, rng),
            right: rng.chance(0.5),
        }
    };
    OffenseCall { formation, play }
}

/// Coach mode: three of Smart's calls, at least one run and one pass,
/// drawn by its weights; the first, Smart's own call, is the recommendation.
pub fn offense_options(
    tend: &Tendencies,
    memory: &Memory,
    sit: &CallSituation,
    rng: &mut Pcg32,
) -> [OffenseCall; 3] {
    let w = OffenseWeights::new(tend, Some(memory), Some(sit));
    let (np, nr) = (
        w.concepts.iter().sum::<f32>().max(1e-6),
        w.runs.iter().sum::<f32>().max(1e-6),
    );
    // Every concept and run, weighted as Smart would call it: (weight, pass, index).
    let mut all: Vec<(f32, bool, usize)> = w
        .concepts
        .iter()
        .enumerate()
        .map(|(i, cw)| (w.pass * cw / np, true, i))
        .chain(
            w.runs
                .iter()
                .enumerate()
                .map(|(i, rw)| ((1.0 - w.pass) * rw / nr, false, i)),
        )
        .collect();
    let draw = |all: &mut Vec<(f32, bool, usize)>, kind: Option<bool>, rng: &mut Pcg32| {
        let weights: Vec<f32> = all
            .iter()
            .map(|&(x, pass, _)| {
                if kind.is_none_or(|k| k == pass) {
                    x.max(1e-6)
                } else {
                    0.0
                }
            })
            .collect();
        all.swap_remove(pick(&weights, rng))
    };
    // The first is Smart's own call, the recommendation.
    let first = draw(&mut all, None, rng);
    let second = draw(&mut all, Some(!first.1), rng);
    let third = draw(&mut all, None, rng);
    [first, second, third].map(|(_, pass, i)| {
        let play = if pass {
            OffensePlay::Pass { concept: i }
        } else {
            OffensePlay::Run {
                concept: i,
                right: rng.chance(0.5),
            }
        };
        let formations: Vec<f32> = w.formations[usize::from(pass)]
            .iter()
            .zip(FORMATIONS)
            .map(|(&x, f)| if OffenseCall::legal(f, play) { x } else { 0.0 })
            .collect();
        OffenseCall {
            formation: pick(&formations, rng),
            play,
        }
    })
}

/// The defense's call against `personnel`.
pub fn defense_call(
    mode: CallMode,
    tend: &Tendencies,
    memory: &Memory,
    sit: &CallSituation,
    personnel: OffPersonnel,
    rng: &mut Pcg32,
) -> DefenseCall {
    if mode == CallMode::Uniform {
        return DefenseCall::uniform(personnel, rng);
    }
    let smart = mode == CallMode::Smart;
    let (packages, coverages) = defense_weights(
        tend,
        smart.then_some(memory),
        smart.then_some(sit),
        personnel,
    );
    let package = DefPackage::ALL[pick(&packages, rng)];
    let coverage = coverage_for(package, &coverages, rng);
    DefenseCall {
        package,
        coverage,
        watch: watch(tend, smart.then_some(memory), sit, coverage, rng),
    }
}

/// A coverage the package can play, by the weights.
fn coverage_for(
    package: DefPackage,
    coverages: &[f32; Coverage::COUNT],
    rng: &mut Pcg32,
) -> Coverage {
    let w: Vec<f32> = Coverage::ALL
        .iter()
        .zip(coverages)
        .map(|(&c, &x)| if package.allows(c) { x.max(1e-6) } else { 0.0 })
        .collect();
    Coverage::ALL[pick(&w, rng)]
}

/// A package that can play `coverage`, by the weights.
fn package_for(coverage: Coverage, packages: &[f32; 7], rng: &mut Pcg32) -> DefPackage {
    let w: Vec<f32> = DefPackage::ALL
        .iter()
        .zip(packages)
        .map(|(&p, &x)| if p.allows(coverage) { x.max(1e-6) } else { 0.0 })
        .collect();
    DefPackage::ALL[pick(&w, rng)]
}

/// Coach mode on defense: a pressure look, a single-high zone and a
/// two-high shell, each drawn by Smart's weights with its own package.
/// The first is Smart's own call (the recommendation); the other two fill
/// in the families it isn't.
pub fn defense_options(
    tend: &Tendencies,
    memory: &Memory,
    sit: &CallSituation,
    personnel: OffPersonnel,
    rng: &mut Pcg32,
) -> [DefenseCall; 3] {
    let (packages, coverages) = defense_weights(tend, Some(memory), Some(sit), personnel);
    let looks = [Look::Pressure, Look::SingleHigh, Look::TwoHigh];
    let package = DefPackage::ALL[pick(&packages, rng)];
    let coverage = coverage_for(package, &coverages, rng);
    let own = DefenseCall {
        package,
        coverage,
        watch: watch(tend, Some(memory), sit, coverage, rng),
    };
    let mut others = looks
        .into_iter()
        .filter(|&kind| kind != look(own.coverage))
        .map(|kind| {
            let mut w: Vec<f32> = Coverage::ALL
                .iter()
                .zip(&coverages)
                .map(|(&c, &x)| if look(c) == kind { x.max(1e-6) } else { 0.0 })
                .collect();
            if kind == Look::Pressure {
                // The blitz shows up often enough to be a real option.
                let total: f32 = w.iter().sum();
                let floor = BLITZ_SHARE / (1.0 - BLITZ_SHARE) * (total - w[0]);
                w[0] = w[0].max(floor);
            }
            let coverage = Coverage::ALL[pick(&w, rng)];
            DefenseCall {
                package: package_for(coverage, &packages, rng),
                coverage,
                watch: watch(tend, Some(memory), sit, coverage, rng),
            }
        });
    let second = others.next().expect("two other families");
    let third = others.next().expect("two other families");
    [own, second, third]
}

/// An index drawn with chance proportional to its weight.
fn pick(w: &[f32], rng: &mut Pcg32) -> usize {
    let total: f32 = w.iter().sum();
    let mut roll = rng.next_f32() * total;
    for (i, &x) in w.iter().enumerate() {
        if roll < x {
            return i;
        }
        roll -= x;
    }
    w.len() - 1
}

struct OffenseWeights {
    pass: f32,
    /// By [play type: run, pass], over `FORMATIONS`.
    formations: [Vec<f32>; 2],
    concepts: Vec<f32>,
    runs: Vec<f32>,
}

impl OffenseWeights {
    fn new(tend: &Tendencies, memory: Option<&Memory>, sit: Option<&CallSituation>) -> Self {
        let mut pass = tend.pass;
        let mut heavy = tend.heavy;
        if let Some(s) = sit {
            pass = pass_share(pass, s);
            let short = s.distance <= 2.0;
            if short || s.yard >= 97.0 {
                heavy += 0.35;
            } else if (s.down >= 3 && s.distance >= 7.0) || s.hurry {
                heavy -= 0.25;
            }
        }
        if let Some(m) = memory
            && m.seen >= 4.0
            && m.share(m.two_high) > 0.55
        {
            pass -= TWO_HIGH_RUN;
        }
        let pass = pass.clamp(0.05, 0.97);
        let heavy = heavy.clamp(0.02, 0.98);
        let formations = [false, true].map(|for_pass| {
            let heavy_n = FORMATIONS.iter().filter(|f| is_heavy(f.personnel)).count() as f32;
            let light_n = FORMATIONS.len() as f32 - heavy_n;
            FORMATIONS
                .iter()
                .map(|f| {
                    let base = if is_heavy(f.personnel) {
                        heavy / heavy_n
                    } else {
                        (1.0 - heavy) / light_n
                    };
                    // Throw from the gun, run from under center, mostly.
                    let fit = if f.under_center != for_pass { 1.6 } else { 1.0 };
                    base * fit
                })
                .collect()
        });
        let mix = memory.map(Memory::family_mix);
        let blitzing = memory.is_some_and(|m| m.seen >= 4.0 && m.share(m.pressure) > 0.4);
        let concepts = PASS_CONCEPTS
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let depth = c.depth();
                if c.trick.is_run_fake() {
                    return c.weight;
                }
                let mut w = c.weight * exp((tend.deep - 0.5) * (depth - 9.0) / 4.0);
                if let Some(s) = sit {
                    if s.down >= 3 && depth < s.distance {
                        w *= SHORT_OF_STICKS;
                    }
                    if depth > 100.0 - s.yard + 8.0 {
                        w *= NO_ROOM;
                    }
                }
                if let (Some(m), Some(mix)) = (memory, mix) {
                    let rate: f32 = (0..3).map(|f| mix[f] * m.pass[i][f].rate()).sum();
                    let pull = exp(MEMORY_PULL * (rate - PRIOR));
                    // Screens too live on surprise: working never makes
                    // one likelier.
                    let screen = c.trick == PassTrick::Screen;
                    w *= if screen { pull.min(1.0) } else { pull };
                }
                // A passer under fire gets it out quicker, behind more
                // blockers; one with time takes his shots.
                if let Some(m) = memory {
                    let quick = if c.trick == PassTrick::Screen {
                        1.0
                    } else {
                        (9.0 - depth) / 6.0
                    };
                    let protected = if c.back == RouteKind::Block { 0.5 } else { 0.0 };
                    w *= exp(HEAT_PULL * m.heat() * (quick + protected).clamp(-1.0, 1.0));
                }
                if blitzing && depth <= 6.0 {
                    w *= BLITZ_ANSWER;
                }
                w
            })
            .collect();
        // The inside and outside shares are split by weight.
        let inside_n: f32 = RUN_CONCEPTS
            .iter()
            .filter(|c| c.gap.depth() <= 1)
            .map(|c| c.weight)
            .sum();
        let outside_n = RUN_CONCEPTS.iter().map(|c| c.weight).sum::<f32>() - inside_n;
        let runs = RUN_CONCEPTS
            .iter()
            .map(|c| {
                let inside = c.gap.depth() <= 1;
                let mut w = c.weight
                    * if inside {
                        (1.0 - tend.outside) / inside_n
                    } else {
                        tend.outside / outside_n
                    };
                if let Some(s) = sit {
                    if s.distance <= 2.0 {
                        w *= if inside { 1.5 } else { 0.7 };
                        if c.scheme == RunScheme::Draw {
                            w *= 0.3;
                        }
                    } else if s.distance >= 8.0 && c.scheme == RunScheme::Draw {
                        w *= 2.0;
                    }
                }
                // The playbook's setting, or else how much of a runner the
                // passer is.
                if let Some(qb) = tend.qb_run.or(sit.map(|s| s.qb)) {
                    w *= match c.carrier {
                        RunCarrier::Qb => QB_RUN.0 + QB_RUN.1 * qb,
                        RunCarrier::Read => QB_READ.0 + QB_READ.1 * qb,
                        _ => 1.0,
                    };
                }
                if c.carrier == RunCarrier::Sneak && sit.is_some_and(|s| s.distance <= SNEAK_AT) {
                    w *= SNEAK;
                }
                if let Some(m) = memory {
                    if c.scheme == RunScheme::Draw {
                        w *= exp(HEAT_PULL * m.heat());
                    }
                    w *= exp(MEMORY_PULL * (m.run[c.gap.depth()].rate() - PRIOR));
                }
                w
            })
            .collect();
        Self {
            pass,
            formations,
            concepts,
            runs,
        }
    }
}

fn is_heavy(p: OffPersonnel) -> bool {
    matches!(p, OffPersonnel::P12 | OffPersonnel::P13 | OffPersonnel::P21)
}

/// Smart's pass share for the situation, from the team's base share.
fn pass_share(base: f32, s: &CallSituation) -> f32 {
    let mut p = match (s.down, s.distance) {
        (1, _) => base,
        (2, d) if d >= 8.0 => base + 0.1,
        (2, d) if d <= 3.0 => base - 0.15,
        (2, _) => base,
        (_, d) if d >= 7.0 => 0.88,
        (_, d) if d >= 4.0 => 0.72,
        (_, d) if d >= 3.0 => 0.55,
        _ => 0.35,
    };
    if s.yard >= 97.0 {
        p -= 0.25;
    } else if s.yard >= CLOSE_IN {
        p -= 0.1;
    }
    let late = s.period >= 4 && s.clock <= 300.0;
    if s.hurry || (late && s.lead < 0) {
        p += 0.25;
    } else if s.period >= 3 && s.lead <= -9 {
        p += 0.15;
    } else if s.period >= 4 && s.lead >= 8 {
        p -= 0.2;
    }
    p
}

fn defense_weights(
    tend: &Tendencies,
    memory: Option<&Memory>,
    sit: Option<&CallSituation>,
    personnel: OffPersonnel,
) -> ([f32; 7], [f32; Coverage::COUNT]) {
    // The package follows the offense's personnel (as Uniform's does):
    // Base, Nickel, Dime, 3-3-5, 5-2, Mug, Goal Line.
    let mut packages = match personnel {
        OffPersonnel::P10 => [0.0, 0.25, 0.6, 0.07, 0.0, 0.08, 0.0],
        OffPersonnel::P11 => [0.13, 0.62, 0.1, 0.07, 0.0, 0.08, 0.0],
        OffPersonnel::P12 => [0.45, 0.4, 0.0, 0.05, 0.1, 0.0, 0.0],
        OffPersonnel::P13 | OffPersonnel::P21 => [0.7, 0.1, 0.0, 0.0, 0.2, 0.0, 0.0],
    };
    let pull = 2.0 * tend.base - 1.0;
    if pull != 0.0 {
        if personnel == OffPersonnel::P10 {
            packages[0] += BASE_10 * pull.max(0.0);
        }
        let (heavy, light) = (exp(BASE_PULL * pull), exp(-BASE_PULL * pull));
        for (w, x) in packages
            .iter_mut()
            .zip([heavy, light, light, light, heavy, light, 1.0])
        {
            *w *= x;
        }
    }
    let (b, m, t) = (tend.blitz, tend.man, tend.two_high);
    // The mug is a pressure look: blitzing teams show it more.
    packages[5] *= 0.5 + b;
    // In `Coverage::ALL`'s order. Variations on a shell share its weight.
    let (z, one) = (1.0 - m, 1.0 - t);
    let mut coverages = [
        b * m * one,
        (0.3 + b) * m * one,
        0.8 * z * t,
        m * t,
        1.1 * z * one,
        0.8 * z * t,
        0.5 * z * t,
        0.5 * z * t,
        FIRE_ZONE * b * z * one,
        0.3 * z * one,
        0.35 * z * t,
        0.35 * z * t,
        DROP_EIGHT * z * one,
        SAFETY_BLITZ * b * m * one,
        TWO_FIRE * b * z * t,
        0.25 * m * one,
    ];
    if let Some(s) = sit {
        let long = s.down >= 3 && s.distance >= 8.0;
        let short = s.down >= 3 && s.distance <= 2.0;
        if long {
            packages[2] += 0.3;
            packages[5] += 0.1;
        } else if short || s.yard >= 97.0 {
            // Heavy fronts: the light packages mostly come off.
            packages[0] += 0.25;
            packages[4] += 0.2;
            for k in [1, 2, 5] {
                packages[k] *= SHORT_LIGHT;
            }
            if s.yard >= GOAL_LINE_YARD || (short && s.distance <= 1.0) {
                packages[6] += GOAL_LINE
                    * match personnel {
                        OffPersonnel::P10 => GOAL_LINE_10,
                        OffPersonnel::P11 => GOAL_LINE_11,
                        _ => 1.0,
                    };
            }
        }
        for (i, c) in Coverage::ALL.iter().enumerate() {
            let w = &mut coverages[i];
            if long || s.hurry {
                if two_high(*c) && !c.is_man() {
                    *w *= 1.6;
                }
                if *c == Coverage::Cover0 {
                    *w *= 0.5;
                }
                if *c == Coverage::DropEight {
                    *w *= DROP_EIGHT_LONG;
                }
            }
            if short || s.yard >= 95.0 {
                if c.is_man() {
                    *w *= 1.5;
                }
                if *c == Coverage::Cover0 {
                    *w *= 1.5;
                }
            }
            // Protecting a late lead: keep everything in front.
            if s.period >= 4 && s.clock <= 120.0 && s.lead < 0 {
                if two_high(*c) && !c.is_man() {
                    *w *= 2.0;
                }
                if *c == Coverage::Cover0 {
                    *w *= 0.2;
                }
            }
        }
    }
    if let Some(m) = memory {
        if m.opp_snaps >= 6.0 {
            let pass = (m.opp_passes + 0.55 * PRIOR_WEIGHT) / (m.opp_snaps + PRIOR_WEIGHT);
            for (i, c) in Coverage::ALL.iter().enumerate() {
                // Two high against a passing team, one high against a running one.
                if (pass > 0.6 && two_high(*c)) || (pass < 0.45 && !two_high(*c)) {
                    coverages[i] *= TENDENCY_ANSWER;
                }
            }
        }
        for (i, c) in Coverage::ALL.iter().enumerate() {
            coverages[i] *= exp(-MEMORY_PULL * (m.allowed[family(*c)].rate() - PRIOR));
        }
    }
    for w in coverages.iter_mut().chain(packages.iter_mut()) {
        *w = w.max(0.0);
    }
    for w in &mut coverages {
        *w += 0.02;
    }
    (packages, coverages)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sit(down: u8, distance: f32, yard: f32) -> CallSituation {
        CallSituation {
            down,
            distance,
            yard,
            lead: 0,
            period: 1,
            clock: 600.0,
            hurry: false,
            qb: 0.2,
        }
    }

    /// The share of base and 5-2 fronts a team with this slider plays.
    fn base_rate(base: f32, personnel: OffPersonnel) -> f32 {
        let t = Tendencies {
            base,
            ..Tendencies::default()
        };
        let (p, _) = defense_weights(&t, None, Some(&sit(1, 10.0, 40.0)), personnel);
        (p[0] + p[4]) / p.iter().sum::<f32>()
    }

    #[test]
    fn the_base_slider_settles_the_personnel_in_between() {
        use OffPersonnel::*;
        for personnel in OffPersonnel::ALL {
            let [low, even, high] = [0.05, 0.5, 0.95].map(|b| base_rate(b, personnel));
            assert!(low <= even && even < high, "{personnel:?}");
        }
        // One tight end or two it decides; four receivers or two backs it
        // mostly doesn't.
        for personnel in [P11, P12] {
            assert!(base_rate(0.95, personnel) - base_rate(0.05, personnel) > 0.3);
        }
        assert!(base_rate(0.95, P10) < 0.45);
        assert!(base_rate(0.05, P21) > 0.55);
    }

    fn pass_rate(s: &CallSituation) -> f32 {
        let mut rng = Pcg32::new(3, 3);
        let m = Memory::default();
        let t = Tendencies::default();
        let n = 2000;
        (0..n)
            .filter(|_| offense_call(CallMode::Smart, &t, &m, s, &mut rng).is_pass())
            .count() as f32
            / n as f32
    }

    #[test]
    fn smart_throws_on_third_and_long_and_runs_on_short() {
        assert!(pass_rate(&sit(3, 12.0, 40.0)) > 0.8);
        assert!(pass_rate(&sit(3, 1.0, 40.0)) < 0.45);
        let first = pass_rate(&sit(1, 10.0, 40.0));
        assert!((0.45..0.65).contains(&first), "{first}");
    }

    #[test]
    fn third_and_long_concepts_reach_the_sticks() {
        let w = OffenseWeights::new(&Tendencies::default(), None, Some(&sit(3, 12.0, 40.0)));
        let total: f32 = w.concepts.iter().sum();
        let deep: f32 = PASS_CONCEPTS
            .iter()
            .zip(&w.concepts)
            .filter(|(c, _)| c.depth() >= 12.0)
            .map(|(_, w)| w)
            .sum();
        // Most of them (the rest are shorter shots with room after the catch).
        assert!(deep / total > 0.5, "{}", deep / total);
    }

    #[test]
    fn memory_favors_what_works() {
        let mut m = Memory::default();
        let call = OffenseCall {
            formation: 0,
            play: OffensePlay::Pass { concept: 3 },
        };
        let d = DefenseCall {
            package: DefPackage::Nickel,
            coverage: Coverage::Cover3,
            watch: QbWatch::None,
        };
        let before = OffenseWeights::new(&Tendencies::default(), Some(&m), None).concepts[3];
        for _ in 0..8 {
            m.offense(&call, &d, true);
        }
        let after = OffenseWeights::new(&Tendencies::default(), Some(&m), None).concepts[3];
        assert!(after > before * 1.5, "{before} -> {after}");
    }

    #[test]
    fn coach_options_mix_kinds_and_change_from_snap_to_snap() {
        let t = Tendencies::default();
        let m = Memory::default();
        let mut rng = Pcg32::new(3, 1);
        let mut offense = std::collections::BTreeSet::new();
        let mut blitzes = 0;
        for (n, s) in [sit(1, 10.0, 30.0), sit(3, 12.0, 40.0), sit(3, 1.0, 60.0)]
            .iter()
            .cycle()
            .take(60)
            .enumerate()
        {
            let o = offense_options(&t, &m, s, &mut rng);
            assert!(o[0] != o[1] && o[1] != o[2] && o[0] != o[2]);
            // Always a run and a pass to choose between.
            assert!(o.iter().any(OffenseCall::is_pass), "{n}: {o:?}");
            assert!(o.iter().any(|c| !c.is_pass()), "{n}: {o:?}");
            offense.extend(o.iter().map(|c| format!("{c:?}")));
            let d = defense_options(&t, &m, s, OffPersonnel::P11, &mut rng);
            // A pressure look, a single-high zone and a two-high shell.
            for kind in [Look::Pressure, Look::SingleHigh, Look::TwoHigh] {
                assert_eq!(d.iter().filter(|c| look(c.coverage) == kind).count(), 1);
            }
            blitzes += usize::from(d.iter().any(|c| {
                matches!(
                    c.coverage,
                    Coverage::Cover0 | Coverage::SafetyBlitz | Coverage::TwoFire
                )
            }));
        }
        assert!(
            offense.len() > 100,
            "only {} different offensive options",
            offense.len()
        );
        assert!(blitzes >= 20, "a blitz offered in {blitzes} of 60 menus");
    }
}
