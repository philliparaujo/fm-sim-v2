//! Ratings (plan §4, D10): what a player is, as 0–1 attributes, and how
//! each one becomes the sim's settings.
//!
//! Every attribute is a straight line onto one or more sim settings
//! ([`profile`]). Three kinds of line:
//! - **Absolute**: the same line for every position, so a fast lineman and
//!   a fast receiver run the same speed. SPD, ACC, AGI, STR, JMP, STA, DUR,
//!   THP, THA, KPW, KAC, and the 0–1 technique skills the sim reads directly
//!   (RTE, VIS, ELU, BSC, PBK, RBK, PMV, FMV, BSH, TAK, HIT, JKM, SPM, SFA,
//!   TRK, HRD).
//! - **Against his position** (CTH, AWR, MCV, PRC): 0.5 is the position's
//!   average, and the setting scales from there (`RELATIVE`). These are
//!   settings whose sensible range differs by position (a safety's hands
//!   and a receiver's are different scales).
//! - **Around the old constant** (everything from QKR on): each sim setting
//!   that used to be one tuning constant for everybody. A rating of 0.5 gives
//!   exactly that constant, and the setting moves `±spread` of it at 0 and 1
//!   ([`around`]), or by a fixed offset for settings whose average is 0
//!   ([`offset`]). The spreads are in [`profile`]; they are first guesses,
//!   not tuned.
//!
//! [`Attr::group`] sorts the attributes for display; [`Attr::kind`] says
//! whether more is better (a skill) or it's a tendency (a style, ideal 0.5,
//! where either end plays differently rather than worse).
//!
//! Generation means per position ([`mean`]) are set so an average player
//! reproduces the placeholder profiles the sim was tuned on (a test checks
//! it). An "around" attribute averages 0.5 at the positions that use it;
//! skills a position never practices average well below (`untrained`), so a
//! back moved to corner covers like a back. A player's
//! quality `q` (0 is an average starter, 1 per σ) moves the attributes his
//! position's OVR uses (`ρ` = `QUALITY_CORR`, scaled by `QUALITY_SPREAD`);
//! the others vary on their own. On top of that each player has a shape:
//! his own noise over those key attributes, less its OVR-weighted mean,
//! times `SPECIALIZE`, so where he is good and where he is only fine
//! varies from player to player at the same quality without moving his
//! OVR much. A star is a burner with ordinary hands or a technician who
//! isn't fast, not 90 at everything.
//!
//! OVR ([`ovr`]): a weighted average of a set per position (`weights`; the
//! lines have one per build, so a tackle is judged on pass blocking and
//! feet, a guard on run blocking and power, a center on awareness, an end
//! on finesse and bend, a tackle inside on power, then get-off), of each attribute's
//! closeness to its ideal (1, except ELU 0.9 and HIT 0.8: a runner who
//! always tries moves, or a hitter who always goes for the big one, is
//! worse), plus his body's fit ([`body_fit`], weighted `BODY_WEIGHT` per
//! position: a 200-pound tackle is a poor tackle whatever his ratings),
//! put on one scale for every position by percentile: the weighted score's
//! rank among a league's rostered players after the draft if they all
//! played his position (and build): a fixed sample of
//! `team::rostered_qualities`, a model of the base rosters and the draft,
//! the same mix of starters and backups for every position. As a normal score, times
//! `OVR_PER_SIGMA`, plus `OVR_CENTER` (the median rostered player; the
//! average starter is about 66). So an OVR means the same rank at every
//! position, and [`TIERS`] (the colors the screens give OVRs) are plain
//! OVR cutoffs: the top 5%, 10% and 25% and the bottom 25% of a new
//! league's players at a position.
//!
//! Grades ([`grade`]): letters from that same closeness (`GRADES`).
//!
//! Move unlocks (D20): the spin and the hurdle are moves a ball carrier
//! has only once SPM (spin) or HRD and JMP (hurdle) reach `UNLOCKS`'s
//! thresholds; until then the sim's skill for them is 0.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use sim::players::{Physical, Position};
use sim::rng::Pcg32;
use sim::skills::{Profile, Skills};

pub const ATTRS: usize = 85;
pub type Ratings = [f32; ATTRS];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Attr {
    // The original set.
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
    #[serde(alias = "Awr")]
    Brk,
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
    // Ball-carrier moves, split out of ELU and STR.
    Jkm,
    Spm,
    Sfa,
    Trk,
    Hrd,
    // Passing.
    Qkr,
    Pkt,
    Bld,
    Ant,
    Pro,
    Gun,
    Cmp,
    Imp,
    Ppt,
    Tor,
    Tup,
    Dac,
    Tch,
    Scr,
    // Receiving.
    Rls,
    Spc,
    Cit,
    Sft,
    Btr,
    Cis,
    // Ball carrying.
    Pat,
    Lgd,
    Ffw,
    // Blocking.
    Bpu,
    Pnc,
    Anc,
    Ftw,
    Ppa,
    Rbp,
    Gof,
    Lbk,
    Lsn,
    // Pass rush and run defense.
    Bnd,
    Rpl,
    Dta,
    Hld,
    Bat,
    // Coverage and pursuit.
    Pur,
    Zcv,
    Dsc,
    Prs,
    Cls,
    Bsk,
    Stp,
    // Tackling.
    Dvr,
    Mtr,
    Sht,
    // Special teams.
    Hng,
    Pin,
    Fld,
    Rta,
    // The body over a season.
    Rcv,
    Tgh,
    // Added since: each goes at the end, so older saves still line up.
    Esc,
}

/// Where an attribute sits on a player card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Group {
    Physical,
    Passing,
    Receiving,
    BallCarrying,
    Blocking,
    PassRush,
    Coverage,
    Tackling,
    SpecialTeams,
}

impl Group {
    pub fn label(self) -> &'static str {
        match self {
            Group::Physical => "Physical",
            Group::Passing => "Passing",
            Group::Receiving => "Receiving",
            Group::BallCarrying => "Ball carrying",
            Group::Blocking => "Blocking",
            Group::PassRush => "Pass rush & run defense",
            Group::Coverage => "Coverage",
            Group::Tackling => "Tackling & pursuit",
            Group::SpecialTeams => "Special teams",
        }
    }
}

/// More is better, or a tendency.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Skill,
    Style,
}

impl Attr {
    pub const ALL: [Attr; ATTRS] = {
        let mut all = [Attr::Spd; ATTRS];
        let mut i = 0;
        while i < ATTRS {
            all[i] = INFO[i].0;
            i += 1;
        }
        all
    };

    pub fn abbr(self) -> &'static str {
        INFO[self as usize].1
    }

    pub fn label(self) -> &'static str {
        INFO[self as usize].2
    }

    pub fn group(self) -> Group {
        INFO[self as usize].3
    }

    pub fn kind(self) -> Kind {
        INFO[self as usize].4
    }

    /// The value that plays best (for a style, the middle).
    pub fn ideal(self) -> f32 {
        INFO[self as usize].5
    }

    /// Generation spread (σ, rating units) around the position mean.
    pub fn spread(self) -> f32 {
        INFO[self as usize].6
    }

    /// What it does, in a line.
    pub fn about(self) -> &'static str {
        INFO[self as usize].7
    }

    pub fn from_abbr(abbr: &str) -> Option<Attr> {
        Attr::ALL
            .into_iter()
            .find(|a| a.abbr().eq_ignore_ascii_case(abbr))
    }
}

use Group as G;
use Kind::{Skill as K, Style as Y};

/// (attribute, abbreviation, name, group, kind, ideal, generation σ, what
/// it does).
type Row = (
    Attr,
    &'static str,
    &'static str,
    Group,
    Kind,
    f32,
    f32,
    &'static str,
);

/// Every attribute's row, in `Attr` order.
#[rustfmt::skip]
const INFO: [Row; ATTRS] = [
    (Attr::Spd, "SPD", "Speed", G::Physical, K, 1.0, 0.07, "Top speed."),
    (Attr::Acc, "ACC", "Acceleration", G::Physical, K, 1.0, 0.09, "How fast he gets to top speed."),
    (Attr::Agi, "AGI", "Agility", G::Physical, K, 1.0, 0.12, "How sharply he changes direction."),
    (Attr::Str, "STR", "Strength", G::Physical, K, 1.0, 0.12, "Force in contact and in blocks."),
    (Attr::Jmp, "JMP", "Jumping", G::Physical, K, 1.0, 0.10, "How high he gets for a ball."),
    (Attr::Sta, "STA", "Stamina", G::Physical, K, 1.0, 0.15, "How slowly he tires during a game."),
    (Attr::Dur, "DUR", "Durability", G::Physical, K, 1.0, 0.15, "How rarely he gets hurt."),
    (Attr::Thp, "THP", "Throw power", G::Passing, K, 1.0, 0.085, "Fastest throw: distance and zip."),
    (Attr::Tha, "THA", "Throw accuracy", G::Passing, K, 1.0, 0.08, "How close his throws land to the aim point."),
    (Attr::Cth, "CTH", "Catching", G::Receiving, K, 1.0, 0.12, "Securing a ball that reaches his hands."),
    (Attr::Rte, "RTE", "Route running", G::Receiving, K, 1.0, 0.12, "How sharply he breaks at speed."),
    (Attr::Brk, "BRK", "Break on ball", G::Coverage, K, 1.0, 0.11, "How fast a defender reacts to a throw and breaks on the ball."),
    (Attr::Mcv, "MCV", "Man coverage", G::Coverage, K, 1.0, 0.10, "How closely he mirrors his man."),
    (Attr::Vis, "VIS", "Vision", G::BallCarrying, K, 1.0, 0.10, "Seeing running lanes and what a tackler will do."),
    (Attr::Elu, "ELU", "Elusiveness", G::BallCarrying, K, 0.9, 0.12, "How often he tries a move instead of running through contact."),
    (Attr::Bsc, "BSC", "Ball security", G::BallCarrying, K, 1.0, 0.10, "Holding on through contact."),
    (Attr::Pbk, "PBK", "Pass blocking", G::Blocking, K, 1.0, 0.10, "Set, punch and mirror in pass protection."),
    (Attr::Rbk, "RBK", "Run blocking", G::Blocking, K, 1.0, 0.10, "Winning and sustaining a run block."),
    (Attr::Pmv, "PMV", "Power moves", G::PassRush, K, 1.0, 0.10, "Bull rush."),
    (Attr::Fmv, "FMV", "Finesse moves", G::PassRush, K, 1.0, 0.10, "Speed rush, rip, swim, spin."),
    (Attr::Bsh, "BSH", "Block shedding", G::PassRush, K, 1.0, 0.10, "Getting off a run block."),
    (Attr::Tak, "TAK", "Tackling", G::Tackling, K, 1.0, 0.10, "Wrapping up and finishing."),
    (Attr::Hit, "HIT", "Hit power", G::Tackling, K, 0.8, 0.10, "Going for the big hit: knocks the ball loose, misses more."),
    (Attr::Prc, "PRC", "Play recognition", G::Tackling, K, 1.0, 0.10, "How fast he reads run."),
    (Attr::Kpw, "KPW", "Kick power", G::SpecialTeams, K, 1.0, 0.05, "Fastest kick: distance."),
    (Attr::Kac, "KAC", "Kick accuracy", G::SpecialTeams, K, 1.0, 0.067, "How straight his kicks fly."),
    (Attr::Jkm, "JKM", "Juke move", G::BallCarrying, K, 1.0, 0.12, "How well his juke works (and how often he picks it)."),
    (Attr::Spm, "SPM", "Spin move", G::BallCarrying, K, 1.0, 0.12, "How well his spin works, once he has it."),
    (Attr::Sfa, "SFA", "Stiff arm", G::BallCarrying, K, 1.0, 0.12, "How well his stiff arm works."),
    (Attr::Trk, "TRK", "Trucking", G::BallCarrying, K, 1.0, 0.12, "Running over a tackler; leg drive in a pile."),
    (Attr::Hrd, "HRD", "Hurdle", G::BallCarrying, K, 1.0, 0.12, "How well his hurdle works, once he has it."),
    (Attr::Qkr, "QKR", "Quick release", G::Passing, K, 1.0, 0.12, "Time from deciding to throw to the ball leaving his hand."),
    (Attr::Pkt, "PKT", "Pocket presence", G::Passing, K, 1.0, 0.12, "How early he feels pressure and moves in the pocket."),
    (Attr::Bld, "BLD", "Blind-side feel", G::Passing, K, 1.0, 0.12, "How late a rusher from his blind side registers."),
    (Attr::Ant, "ANT", "Anticipation", G::Passing, K, 1.0, 0.12, "How early he throws before a route comes open."),
    (Attr::Pro, "PRO", "Processing", G::Passing, K, 1.0, 0.12, "How fast he gets off a covered receiver and on to his next read."),
    (Attr::Gun, "GUN", "Gunslinger", G::Passing, Y, 0.5, 0.12, "How tight a window he'll throw into, deep most of all."),
    (Attr::Cmp, "CMP", "Composure", G::Passing, K, 1.0, 0.12, "Keeping his eyes downfield under pressure instead of forcing it."),
    (Attr::Imp, "IMP", "Improvisation", G::Passing, K, 1.0, 0.12, "How long he extends a play out of the pocket."),
    (Attr::Ppt, "PPT", "Pocket patience", G::Passing, Y, 0.5, 0.12, "How long he'll hold the ball before getting rid of it."),
    (Attr::Tor, "TOR", "Throw on the run", G::Passing, K, 1.0, 0.12, "Accuracy while moving."),
    (Attr::Tup, "TUP", "Throw under pressure", G::Passing, K, 1.0, 0.12, "Accuracy with a rusher in his face."),
    (Attr::Dac, "DAC", "Deep accuracy", G::Passing, K, 1.0, 0.12, "Accuracy on throws past 10 yards, fully at 30."),
    (Attr::Tch, "TCH", "Touch", G::Passing, K, 1.0, 0.12, "Getting the distance right: fewer balls long or short."),
    (Attr::Scr, "SCR", "Scramble", G::Passing, Y, 0.5, 0.12, "How readily he takes off when the pocket breaks down."),
    (Attr::Rls, "RLS", "Release", G::Receiving, K, 1.0, 0.12, "Beating a press jam."),
    (Attr::Spc, "SPC", "Spectacular catch", G::Receiving, K, 1.0, 0.12, "Fingertip, diving and leaping catches."),
    (Attr::Cit, "CIT", "Catch in traffic", G::Receiving, K, 1.0, 0.12, "Catching with a defender's hands there; securing it fast."),
    (Attr::Sft, "SFT", "Soft hands", G::Receiving, K, 1.0, 0.12, "Holding on to fastballs."),
    (Attr::Btr, "BTR", "Ball tracking", G::Receiving, K, 1.0, 0.12, "How early he turns to play the ball in the air."),
    (Attr::Cis, "CIS", "Catch in stride", G::Receiving, K, 1.0, 0.12, "Speed kept through a catch."),
    (Attr::Pat, "PAT", "Patience", G::BallCarrying, Y, 0.5, 0.12, "How much he slows to wait for a lane."),
    (Attr::Lgd, "LGD", "Leg drive", G::BallCarrying, K, 1.0, 0.12, "Driving forward while wrapped up."),
    (Attr::Ffw, "FFW", "Falls forward", G::BallCarrying, K, 1.0, 0.12, "Yards gained falling as he's tackled."),
    (Attr::Bpu, "BPU", "Blitz pickup", G::Blocking, K, 1.0, 0.12, "A back's range picking up blitzers, and his chip."),
    (Attr::Pnc, "PNC", "Punch", G::Blocking, K, 1.0, 0.12, "How far his first punch sets a rusher back."),
    (Attr::Anc, "ANC", "Anchor", G::Blocking, K, 1.0, 0.12, "Giving ground slowly to a rusher."),
    (Attr::Ftw, "FTW", "Footwork", G::Blocking, K, 1.0, 0.12, "Mirroring where a rusher is going."),
    (Attr::Ppa, "PPA", "Protection awareness", G::Blocking, K, 1.0, 0.12, "How far he looks to help when nobody comes."),
    (Attr::Rbp, "RBP", "Drive blocking", G::Blocking, K, 1.0, 0.12, "Moving a defender he's beating."),
    (Attr::Gof, "GOF", "Get-off", G::Blocking, K, 1.0, 0.12, "Firing off the ball on a run."),
    (Attr::Lbk, "LBK", "Blocking in space", G::Blocking, K, 1.0, 0.12, "Taking an angle on a moving defender."),
    (Attr::Lsn, "LSN", "Long snapping", G::SpecialTeams, K, 1.0, 0.12, "Speed of his snaps on punts and kicks."),
    (Attr::Bnd, "BND", "Bend", G::PassRush, K, 1.0, 0.12, "Working around a blocker once he's winning."),
    (Attr::Rpl, "RPL", "Rush plan", G::PassRush, K, 1.0, 0.12, "How soon he goes to his counter when a move stalls."),
    (Attr::Dta, "DTA", "Double-team anchor", G::PassRush, K, 1.0, 0.12, "Still winning against two blockers."),
    (Attr::Hld, "HLD", "Hold the point", G::PassRush, K, 1.0, 0.12, "Fighting back to his spot in a run block."),
    (Attr::Bat, "BAT", "Batting passes", G::PassRush, K, 1.0, 0.12, "Getting his hands up at the throw."),
    (Attr::Pur, "PUR", "Pursuit", G::Tackling, K, 1.0, 0.12, "Taking a cut-off angle on a ball carrier."),
    (Attr::Zcv, "ZCV", "Zone coverage", G::Coverage, K, 1.0, 0.12, "Closing on the receiver in his zone."),
    (Attr::Dsc, "DSC", "Discipline", G::Coverage, K, 1.0, 0.12, "Not biting on the QB's eyes or a draw."),
    (Attr::Prs, "PRS", "Press", G::Coverage, K, 1.0, 0.12, "Winning a jam at the line."),
    (Attr::Cls, "CLS", "Closing", G::Coverage, K, 1.0, 0.12, "Making up ground on his man in man coverage."),
    (Attr::Bsk, "BSK", "Ball skills", G::Coverage, K, 1.0, 0.12, "Getting a hand on the ball, catching it, and fighting for it at the catch."),
    (Attr::Stp, "STP", "Strip", G::Tackling, K, 1.0, 0.12, "Punching the ball out at the catch and in a tackle."),
    (Attr::Dvr, "DVR", "Diving reach", G::Tackling, K, 1.0, 0.12, "How far a diving tackle reaches."),
    (Attr::Mtr, "MTR", "Motor", G::Tackling, K, 1.0, 0.12, "How fast he's back in the play after a miss."),
    (Attr::Sht, "SHT", "Shed tackle", G::Tackling, K, 1.0, 0.12, "Grabbing a runner while still blocked."),
    (Attr::Hng, "HNG", "Hang time", G::SpecialTeams, K, 1.0, 0.12, "How long his punts hang: shorter returns. Nothing on kickoffs."),
    (Attr::Pin, "PIN", "Coffin corner", G::SpecialTeams, K, 1.0, 0.12, "Dropping a short punt near the goal line with the backspin to stay there."),
    (Attr::Fld, "FLD", "Fielding", G::SpecialTeams, K, 1.0, 0.12, "A returner's hands: fewer muffs."),
    (Attr::Rta, "RTA", "Return aggression", G::SpecialTeams, Y, 0.5, 0.12, "How rarely he fair-catches."),
    (Attr::Rcv, "RCV", "Recovery", G::Physical, K, 1.0, 0.12, "Getting his wind back on the sideline and at breaks."),
    (Attr::Tgh, "TGH", "Toughness", G::Physical, K, 1.0, 0.12, "How fast he comes back from an injury."),
    (Attr::Esc, "ESC", "Escape outside", G::Passing, Y, 0.5, 0.16, "Where he goes when he leaves the pocket: high breaks for the sideline, low steps up and runs through the middle."),
];

/// The first attribute whose sim setting sits "around" an old constant;
/// every attribute from here on averages 0.5 at every position.
const FIRST_AROUND: Attr = Attr::Qkr;

/// How strongly quality moves the attributes his OVR uses, and how far.
const QUALITY_CORR: f32 = 0.75;
const QUALITY_SPREAD: f32 = 1.3;
/// How much a player's key attributes spread around his quality (σ of
/// generation noise, on top of the `1 − ρ²` share every attribute has).
/// 0 gives the old even stars; more makes them specialists.
const SPECIALIZE: f32 = 0.4;
const OVR_PER_SIGMA: f32 = 10.0;
/// The median rostered player's OVR.
pub const OVR_CENTER: f32 = 60.0;
/// OVR tiers: (name, lowest OVR) for the top 5%, 10% and 25% (z 1.64,
/// 1.28, 0.67 on the scale above, rounded up), and the bottom 25% (at most
/// this OVR).
pub const TIERS: [(&str, u8); 3] = [("Top 5%", 77), ("Top 10%", 73), ("Top 25%", 67)];
pub const BOTTOM_TIER: (&str, u8) = ("Bottom 25%", 53);
/// The OVR scale's sample: at least this many players per position, and
/// its knots (normal scores from −`KNOTS_Z` to `KNOTS_Z`, `KNOT_STEP`
/// apart; past the ends, it goes on at the slope of the outer σ).
const SCALE_SAMPLE: usize = 4000;
/// Body fit: height (inches) and weight (pounds) within `FIT_FREE` of the
/// position's (build's) mean are free; past that each costs up to half the
/// fit, all of it `FIT_RANGE` further out.
const FIT_FREE: (f32, f32) = (2.0, 15.0);
const FIT_RANGE: (f32, f32) = (8.0, 60.0);
/// The OVR scales: one per position, plus one per line build.
const SLOTS: usize = 11 + 5;
const KNOTS_Z: f32 = 2.5;
const KNOT_STEP: f32 = 0.25;
/// Relative attributes: the setting is the position's base × (`RELATIVE.0`
/// − `RELATIVE.1` × rating) for times (lower is better), so 0.5 gives the
/// base, 1 gives 0.4 of it and 0 gives 1.6 of it.
const RELATIVE: (f32, f32) = (1.6, 1.2);
/// How much further (yards) a defensive back's hands reach at the top of
/// his coverage and ball skills (and how much less at the bottom). With
/// [`mirror_time`] and `passing::CONTEST`, it's what makes an elite corner
/// one (`harness cover`): a matched pair of elites goes like a matched
/// pair of average ones.
const DB_REACH: f32 = 0.3;
/// Man coverage, as a share of the position's base mirror time: the usual
/// relative setting, squared, so the best are well clear of the good.
fn mirror_time(mcv: f32) -> f32 {
    let x = RELATIVE.0 - RELATIVE.1 * mcv;
    x * x
}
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
        self.needs().all(|(a, min)| r[a as usize] >= min)
    }

    /// The ratings it takes: (attribute, at least).
    pub fn needs(self) -> impl Iterator<Item = (Attr, f32)> {
        UNLOCKS
            .iter()
            .filter(move |(m, _, _)| *m == self)
            .map(|&(_, a, min)| (a, min))
    }

    /// What it does in a tackle duel (`sim::duel`).
    pub fn about(self) -> &'static str {
        match self {
            Move::Spin => {
                "Spins off a tackler who wraps up or goes for the big hit; a diving tackler takes him down. SPM sets how well it works."
            }
            Move::Hurdle => {
                "Leaps a diving tackler; against anyone else it fails. HRD sets how well it works."
            }
        }
    }
}

/// (move, attribute, at least): every row for a move must hold.
const UNLOCKS: [(Move, Attr, f32); 3] = [
    (Move::Spin, Attr::Spm, 0.55),
    (Move::Hurdle, Attr::Hrd, 0.35),
    (Move::Hurdle, Attr::Jmp, 0.65),
];

/// A lineman's build. The defensive line has two: ends (lighter, quicker,
/// finesse) and tackles (heavier, power), lined up end, tackle, tackle,
/// end. The offensive line has three ([`OL_SHIFTS`]): tackles (taller,
/// quicker feet, pass blockers), guards (heavier, stronger, run blockers)
/// and centers (smaller, the line's eyes), lined up tackle, guard, center,
/// guard, tackle. Any lineman can play any spot on his line; the build is
/// what he's best at and where the depth chart puts him by default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style {
    Edge,
    Interior,
    Tackle,
    Guard,
    Center,
}

/// Each offensive line build's generation means, as shifts from the
/// line's: (attribute, shift). Over a line of two tackles, two guards and
/// a center every shift sums to 0, so the average line is the one the sim
/// was tuned on.
pub const OL_SHIFTS: [(Style, &[(Attr, f32)]); 3] = [
    (
        Style::Tackle,
        &[
            (Attr::Agi, 0.05),
            (Attr::Pbk, 0.04),
            (Attr::Rbk, -0.03),
            (Attr::Str, -0.03),
            (Attr::Ftw, 0.05),
            (Attr::Anc, -0.03),
            (Attr::Ppa, -0.05),
            (Attr::Lbk, -0.04),
        ],
    ),
    (
        Style::Guard,
        &[
            (Attr::Agi, -0.03),
            (Attr::Pbk, -0.03),
            (Attr::Rbk, 0.04),
            (Attr::Str, 0.04),
            (Attr::Ftw, -0.04),
            (Attr::Anc, 0.05),
            (Attr::Ppa, -0.05),
            (Attr::Lbk, -0.04),
        ],
    ),
    (
        Style::Center,
        &[
            (Attr::Agi, -0.04),
            (Attr::Pbk, -0.02),
            (Attr::Rbk, -0.02),
            (Attr::Str, -0.02),
            (Attr::Ftw, -0.02),
            (Attr::Anc, -0.04),
            (Attr::Ppa, 0.20),
            (Attr::Lbk, 0.16),
        ],
    ),
];

/// Generation mean of each attribute for a position (and line style).
pub fn mean(position: Position, style: Option<Style>) -> Ratings {
    use Position::*;
    // SPD ACC AGI STR JMP STA DUR THP THA CTH RTE BRK MCV VIS ELU BSC PBK RBK PMV FMV BSH TAK HIT PRC KPW KAC
    let core: [f32; 26] = match (position, style) {
        (Qb, _) => [
            0.444, 0.5, 0.5, 0.45, 0.4, 0.5, 0.5, 0.607, 0.6, 0.5, 0.3, 0.5, 0.5, 0.5, 0.3, 0.5,
            0.1, 0.1, 0.1, 0.1, 0.2, 0.2, 0.1, 0.5, 0.0, 0.0,
        ],
        (Rb, _) => [
            0.722, 0.8, 0.6, 0.5, 0.6, 0.5, 0.5, 0.07, 0.0, 0.5, 0.45, 0.5, 0.5, 0.55, 0.5, 0.8,
            0.4, 0.35, 0.2, 0.2, 0.3, 0.3, 0.3, 0.5, 0.0, 0.0,
        ],
        (Wr, _) => [
            0.833, 0.8, 0.6, 0.4, 0.75, 0.5, 0.5, 0.07, 0.0, 0.5, 0.6, 0.5, 0.5, 0.35, 0.5, 0.65,
            0.15, 0.3, 0.1, 0.2, 0.3, 0.25, 0.2, 0.5, 0.0, 0.0,
        ],
        (Te, _) => [
            0.556, 0.55, 0.45, 0.55, 0.5, 0.5, 0.5, 0.07, 0.0, 0.5, 0.45, 0.5, 0.5, 0.4, 0.25,
            0.65, 0.45, 0.5, 0.25, 0.2, 0.35, 0.35, 0.35, 0.5, 0.0, 0.0,
        ],
        (Ol, _) => [
            0.167, 0.2, 0.4, 0.6, 0.1, 0.5, 0.5, 0.07, 0.0, 0.5, 0.0, 0.5, 0.5, 0.3, 0.1, 0.3, 0.5,
            0.5, 0.2, 0.1, 0.3, 0.3, 0.3, 0.5, 0.0, 0.0,
        ],
        (Dl, Some(Style::Edge)) => [
            0.472, 0.5, 0.45, 0.56, 0.4, 0.5, 0.5, 0.07, 0.0, 0.5, 0.0, 0.5, 0.5, 0.3, 0.1, 0.3,
            0.2, 0.2, 0.45, 0.65, 0.5, 0.55, 0.5, 0.5, 0.0, 0.0,
        ],
        (Dl, _) => [
            0.278, 0.3, 0.45, 0.64, 0.4, 0.5, 0.5, 0.07, 0.0, 0.5, 0.0, 0.5, 0.5, 0.3, 0.1, 0.3,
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
    };
    // JKM SPM SFA TRK HRD: the placeholder's move skills.
    let moves: [f32; 5] = match position {
        Qb | K | P => [0.3, 0.25, 0.2, 0.15, 0.1],
        Rb => [0.5, 0.45, 0.45, 0.45, 0.3],
        Wr => [0.5, 0.4, 0.3, 0.2, 0.25],
        Te => [0.25, 0.2, 0.45, 0.5, 0.15],
        Ol | Dl => [0.1, 0.1, 0.2, 0.3, 0.0],
        Lb => [0.25, 0.2, 0.3, 0.35, 0.1],
        Cb | S => [0.45, 0.35, 0.25, 0.2, 0.2],
    };
    let mut m = [0.5; ATTRS];
    m[..26].copy_from_slice(&core);
    m[Attr::Jkm as usize..FIRST_AROUND as usize].copy_from_slice(&moves);
    for &(a, x) in untrained(position) {
        m[a as usize] = x;
    }
    if position == Ol
        && let Some((_, shifts)) = OL_SHIFTS.iter().find(|(s, _)| Some(*s) == style)
    {
        for &(a, d) in *shifts {
            m[a as usize] += d;
        }
    }
    m
}

/// Skills a position doesn't practice, and their means: what a player
/// brings to them if he's moved. He hardly uses them at his own position
/// (and for MCV and PRC `base` makes up the difference), so they tell when
/// he plays somewhere else: a receiver has the speed for corner, not the
/// coverage.
fn untrained(position: Position) -> &'static [(Attr, f32)] {
    use Attr::*;
    match position {
        Position::Qb => &[
            (Mcv, 0.2),
            (Zcv, 0.2),
            (Prs, 0.2),
            (Cls, 0.2),
            (Bsk, 0.2),
            (Prc, 0.2),
            (Rls, 0.2),
            (Cit, 0.3),
        ],
        Position::Rb => &[
            (Rls, 0.3),
            (Mcv, 0.2),
            (Zcv, 0.2),
            (Prs, 0.2),
            (Cls, 0.2),
            (Bsk, 0.2),
            (Prc, 0.2),
            (Qkr, 0.2),
            (Pkt, 0.2),
            (Bld, 0.2),
            (Tor, 0.2),
            (Dac, 0.2),
            (Tch, 0.2),
        ],
        Position::Wr => &[
            (Lgd, 0.35),
            (Mcv, 0.2),
            (Zcv, 0.2),
            (Prs, 0.2),
            (Cls, 0.2),
            (Bsk, 0.2),
            (Prc, 0.2),
            (Qkr, 0.2),
            (Pkt, 0.2),
            (Bld, 0.2),
            (Tor, 0.2),
            (Dac, 0.2),
            (Tch, 0.2),
        ],
        Position::Te | Position::Ol | Position::K | Position::P => &[
            (Mcv, 0.2),
            (Zcv, 0.2),
            (Prs, 0.2),
            (Cls, 0.2),
            (Bsk, 0.2),
            (Prc, 0.2),
            (Qkr, 0.2),
            (Pkt, 0.2),
            (Bld, 0.2),
            (Tor, 0.2),
            (Dac, 0.2),
            (Tch, 0.2),
        ],
        Position::Dl => &[
            (Mcv, 0.2),
            (Zcv, 0.25),
            (Prs, 0.25),
            (Bsk, 0.25),
            (Rls, 0.2),
            (Cit, 0.3),
            (Qkr, 0.2),
            (Pkt, 0.2),
            (Bld, 0.2),
            (Tor, 0.2),
            (Dac, 0.2),
            (Tch, 0.2),
        ],
        Position::Lb => &[
            (Mcv, 0.3),
            (Rls, 0.2),
            (Cit, 0.3),
            (Bnd, 0.4),
            (Rpl, 0.35),
            (Qkr, 0.2),
            (Pkt, 0.2),
            (Bld, 0.2),
            (Tor, 0.2),
            (Dac, 0.2),
            (Tch, 0.2),
        ],
        Position::Cb => &[
            (Prc, 0.25),
            (Pur, 0.4),
            (Vis, 0.3),
            (Lgd, 0.3),
            (Rls, 0.25),
            (Cit, 0.3),
            (Spc, 0.4),
            (Qkr, 0.2),
            (Pkt, 0.2),
            (Bld, 0.2),
            (Tor, 0.2),
            (Dac, 0.2),
            (Tch, 0.2),
        ],
        Position::S => &[
            (Mcv, 0.4),
            (Prs, 0.35),
            (Vis, 0.3),
            (Lgd, 0.3),
            (Rls, 0.25),
            (Cit, 0.3),
            (Spc, 0.4),
            (Qkr, 0.2),
            (Pkt, 0.2),
            (Bld, 0.2),
            (Tor, 0.2),
            (Dac, 0.2),
            (Tch, 0.2),
        ],
    }
}

/// The body fit's weight in OVR, against the attributes' (`weights`).
fn body_weight(position: Position) -> f32 {
    use Position::*;
    match position {
        Dl => 4.0,
        Ol | Lb => 3.0,
        Rb => 2.0,
        Te | Cb | S => 1.5,
        Wr => 1.0,
        Qb => 0.5,
        K | P => 0.0,
    }
}

/// How well a body fits a position (and build): 1 within `FIT_FREE` of its
/// mean height and weight, down to 0 at `FIT_RANGE` past that.
pub fn body_fit(body: &Body) -> f32 {
    let (h, w) = body_mean(body.position, body.style);
    let past = |d: f32, free: f32, range: f32| ((d.abs() - free).max(0.0) / range).min(1.0);
    1.0 - 0.5 * past(body.height - h, FIT_FREE.0, FIT_RANGE.0)
        - 0.5 * past(body.weight - w, FIT_FREE.1, FIT_RANGE.1)
}

/// OVR weights: a set per position, and per line build (a line player
/// without one is judged on the line's set).
pub fn weights(position: Position, style: Option<Style>) -> &'static [(Attr, f32)] {
    use Attr::*;
    match (position, style) {
        (Position::Ol, Some(Style::Tackle)) => {
            return &[
                (Pbk, 4.0),
                (Rbk, 2.0),
                (Ftw, 2.0),
                (Agi, 1.5),
                (Str, 1.5),
                (Pnc, 1.0),
                (Anc, 1.0),
            ];
        }
        (Position::Ol, Some(Style::Guard)) => {
            return &[
                (Rbk, 4.0),
                (Pbk, 2.0),
                (Str, 2.5),
                (Anc, 1.5),
                (Rbp, 1.5),
                (Pnc, 1.0),
                (Gof, 1.0),
            ];
        }
        (Position::Ol, Some(Style::Center)) => {
            return &[
                (Pbk, 3.0),
                (Rbk, 3.0),
                (Ppa, 3.0),
                (Lbk, 1.5),
                (Str, 1.5),
                (Anc, 1.0),
            ];
        }
        (Position::Dl, Some(Style::Edge)) => {
            return &[
                (Fmv, 3.0),
                (Bnd, 2.0),
                (Acc, 2.0),
                (Pmv, 1.5),
                (Spd, 1.0),
                (Bsh, 1.0),
                (Tak, 1.0),
                (Rpl, 1.0),
            ];
        }
        (Position::Dl, Some(Style::Interior)) => {
            return &[
                (Pmv, 3.0),
                (Bsh, 3.0),
                (Str, 3.0),
                (Hld, 1.5),
                (Dta, 1.5),
                (Acc, 1.0),
                (Fmv, 1.0),
                (Tak, 1.0),
            ];
        }
        _ => {}
    }
    match position {
        Position::Qb => &[
            // By what each is worth on the field (`harness passer`).
            (Tha, 5.0),
            (Dac, 2.0),
            (Thp, 2.0),
            (Pkt, 2.0),
            (Tch, 1.0),
            (Pro, 1.5),
            (Tor, 1.0),
            (Qkr, 1.0),
            (Spd, 1.0),
        ],
        Position::Rb => &[
            (Spd, 3.0),
            (Acc, 2.0),
            (Vis, 2.0),
            (Jkm, 2.0),
            (Bsc, 1.0),
            (Str, 1.0),
            (Trk, 1.0),
            (Lgd, 1.0),
            (Cth, 1.0),
        ],
        Position::Wr => &[
            (Spd, 3.0),
            (Cth, 3.0),
            (Rte, 3.0),
            (Acc, 1.0),
            (Jmp, 1.0),
            (Rls, 1.0),
            (Cit, 1.0),
            (Spc, 1.0),
        ],
        Position::Te => &[
            // By what each is worth on the field: he gets open by running
            // away from linebackers.
            (Spd, 3.0),
            (Acc, 2.0),
            (Cth, 2.0),
            (Rbk, 2.0),
            (Rte, 1.0),
            (Pbk, 1.0),
            (Str, 1.0),
            (Cit, 1.0),
        ],
        Position::Ol => &[
            (Pbk, 3.0),
            (Rbk, 3.0),
            (Str, 2.0),
            (Agi, 1.0),
            (Pnc, 1.0),
            (Anc, 1.0),
            (Rbp, 1.0),
        ],
        Position::Dl => &[
            (Pmv, 2.0),
            (Fmv, 2.0),
            (Bsh, 2.0),
            (Str, 2.0),
            (Acc, 1.0),
            (Tak, 1.0),
            (Bnd, 1.0),
            (Hld, 1.0),
        ],
        Position::Lb => &[
            (Tak, 3.0),
            (Prc, 2.0),
            (Bsh, 2.0),
            (Spd, 2.0),
            (Mcv, 1.0),
            (Zcv, 1.0),
            (Pur, 1.0),
        ],
        Position::Cb => &[
            (Mcv, 3.0),
            (Zcv, 3.0),
            (Spd, 3.0),
            (Brk, 2.0),
            (Acc, 1.0),
            (Jmp, 1.0),
            (Prs, 1.0),
            (Cls, 1.0),
            (Bsk, 1.0),
        ],
        Position::S => &[
            (Spd, 2.0),
            (Brk, 2.0),
            (Tak, 2.0),
            (Zcv, 2.0),
            (Mcv, 1.0),
            (Prc, 2.0),
            (Hit, 1.0),
            (Bsk, 1.0),
            (Pur, 1.0),
        ],
        // By what each is worth too (`harness kicks`): a kickoff's hang time
        // is worth nothing (nobody moves until it's fielded).
        Position::K => &[(Kac, 3.0), (Kpw, 1.5)],
        Position::P => &[(Kpw, 3.0), (Pin, 1.5), (Hng, 0.5)],
    }
}

/// A card group, whether his OVR uses any of it, and the attributes (and
/// weights) its grade is on.
pub type GroupWeights = (Group, bool, Vec<(Attr, f32)>);

/// The attributes behind each card group's grade at `position`, in group
/// order: (group, whether his OVR uses any of it, [(attribute, weight)]).
/// A group his OVR uses is graded on those attributes at their OVR
/// weights; any other group on all its skills (not its styles) equally.
pub fn group_weights(position: Position, style: Option<Style>) -> Vec<GroupWeights> {
    let used = weights(position, style);
    let mut groups: Vec<Group> = Attr::ALL.iter().map(|a| a.group()).collect();
    groups.sort();
    groups.dedup();
    groups
        .into_iter()
        .map(|g| {
            let key: Vec<(Attr, f32)> = used
                .iter()
                .copied()
                .filter(|(a, _)| a.group() == g)
                .collect();
            if key.is_empty() {
                let all = Attr::ALL
                    .iter()
                    .filter(|a| a.group() == g && a.kind() == Kind::Skill)
                    .map(|&a| (a, 1.0))
                    .collect();
                (g, false, all)
            } else {
                (g, true, key)
            }
        })
        .collect()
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

/// The weighted closeness behind OVR, with the body's fit.
fn raw_ovr(body: &Body, r: &Ratings) -> f32 {
    let w = weights(body.position, body.style);
    let fit = body_weight(body.position);
    let total: f32 = w.iter().map(|(_, w)| w).sum::<f32>() + fit;
    (w.iter()
        .map(|&(a, w)| w * closeness(a, r[a as usize]))
        .sum::<f32>()
        + fit * body_fit(body))
        / total
}

/// The OVR scale a position (and line build) is on.
fn slot(position: Position, style: Option<Style>) -> usize {
    match style {
        None => position as usize,
        Some(s) => Position::ALL.len() + s as usize,
    }
}

/// Overall rating at `body`'s position and build: the weighted score's
/// percentile among a league's rostered players there, as `OVR_CENTER` +
/// `OVR_PER_SIGMA` × its normal score.
pub fn ovr(body: &Body, r: &Ratings) -> u8 {
    ovr_exact(body, r).round() as u8
}

/// [`ovr`] before rounding, for team ratings.
pub fn ovr_exact(body: &Body, r: &Ratings) -> f32 {
    let z = scale(
        &reference()[slot(body.position, body.style)],
        raw_ovr(body, r),
    );
    (OVR_CENTER + OVR_PER_SIGMA * z).clamp(1.0, 99.0)
}

/// A raw score's normal score on a position's knots (raw score at each
/// knot's z).
fn scale(knots: &[f32], raw: f32) -> f32 {
    let z = |k: usize| -KNOTS_Z + KNOT_STEP * k as f32;
    let last = knots.len() - 1;
    let sigma = (1.0 / KNOT_STEP) as usize;
    if raw <= knots[0] {
        return z(0) + (raw - knots[0]) * (z(sigma) - z(0)) / (knots[sigma] - knots[0]);
    }
    if raw >= knots[last] {
        let from = last - sigma;
        return z(last) + (raw - knots[last]) * (z(last) - z(from)) / (knots[last] - knots[from]);
    }
    let k = knots.partition_point(|&x| x <= raw) - 1;
    z(k) + KNOT_STEP * (raw - knots[k]) / (knots[k + 1] - knots[k])
}

/// Each scale's knots (`slot`), from a fixed sample of leagues' rostered
/// players: at a position, all of them; at a line build, those of it.
fn reference() -> &'static Vec<Vec<f32>> {
    static REF: OnceLock<Vec<Vec<f32>>> = OnceLock::new();
    REF.get_or_init(|| {
        let knots = (2.0 * KNOTS_Z / KNOT_STEP).round() as usize + 1;
        let builds = [
            Style::Edge,
            Style::Interior,
            Style::Tackle,
            Style::Guard,
            Style::Center,
        ];
        let mut scales: Vec<(Position, Option<Style>)> =
            Position::ALL.iter().map(|&p| (p, None)).collect();
        for s in builds {
            let line = if matches!(s, Style::Edge | Style::Interior) {
                Position::Dl
            } else {
                Position::Ol
            };
            scales.push((line, Some(s)));
        }
        debug_assert!(scales.len() == SLOTS);
        debug_assert!(
            scales
                .iter()
                .enumerate()
                .all(|(k, &(p, s))| slot(p, s) == k)
        );
        scales
            .into_iter()
            .map(|(position, build)| {
                let mut rng = Pcg32::new(0x0_5ca1e, slot(position, build) as u64);
                let mut raws = Vec::new();
                while raws.len() < SCALE_SAMPLE {
                    for (style, q) in crate::team::rostered_qualities(position, 12, &mut rng) {
                        if build.is_some() && style != build {
                            continue;
                        }
                        let r = generate(position, style, q, &mut rng);
                        let (height, weight) =
                            crate::player::draw_body(position, style, &r, &mut rng);
                        let body = Body {
                            position,
                            style: build,
                            height,
                            weight,
                        };
                        raws.push(raw_ovr(&body, &r));
                    }
                }
                raws.sort_by(f32::total_cmp);
                let n = raws.len();
                let mut out: Vec<f32> = (0..knots)
                    .map(|k| {
                        let at = normal_cdf(-KNOTS_Z + KNOT_STEP * k as f32) * n as f32 - 0.5;
                        let i = (at.floor().max(0.0) as usize).min(n - 2);
                        let f = (at - i as f32).clamp(0.0, 1.0);
                        raws[i] + f * (raws[i + 1] - raws[i])
                    })
                    .collect();
                for k in 1..knots {
                    out[k] = out[k].max(out[k - 1] + 1e-5);
                }
                out
            })
            .collect()
    })
}

/// The standard normal CDF (Abramowitz and Stegun 7.1.26, to 1.5e-7).
fn normal_cdf(z: f32) -> f32 {
    let x = f64::from(z.abs()) / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * x);
    let poly = t
        * (0.254_829_592
            + t * (-0.284_496_736
                + t * (1.421_413_741 + t * (-1.453_152_027 + t * 1.061_405_429))));
    let erf = 1.0 - poly * (-x * x).exp();
    let p = 0.5 * (1.0 + erf);
    (if z < 0.0 { 1.0 - p } else { p }) as f32
}

/// What a running quarterback's legs add to his ratings.
const LEGS: [(Attr, f32); 6] = [
    (Attr::Spd, 0.25),
    (Attr::Acc, 0.25),
    (Attr::Agi, 0.15),
    (Attr::Elu, 0.25),
    (Attr::Jkm, 0.2),
    (Attr::Vis, 0.05),
];

/// Ratings for a player of quality `q` (0 an average starter).
pub fn generate(position: Position, style: Option<Style>, q: f32, rng: &mut Pcg32) -> Ratings {
    let noise: Ratings = core::array::from_fn(|_| rng.normal());
    from_quality(position, style, q, &noise)
}

/// Ratings from quality and fixed per-attribute noise (so a roster can be
/// re-leveled without redrawing its players).
pub fn from_quality(position: Position, style: Option<Style>, q: f32, noise: &Ratings) -> Ratings {
    let m = mean(position, style);
    let used = weights(position, style);
    let own = (1.0 - QUALITY_CORR * QUALITY_CORR).sqrt();
    let total: f32 = used.iter().map(|(_, w)| w).sum();
    let level = used
        .iter()
        .map(|&(a, w)| w * noise[a as usize])
        .sum::<f32>()
        / total.max(1e-6);
    // Some quarterbacks are runners: one in three has some of it, one in
    // ten all of it.
    let legs = if position == Position::Qb {
        ((noise[Attr::Scr as usize] - 0.45) / 0.85).clamp(0.0, 1.0)
    } else {
        0.0
    };
    core::array::from_fn(|i| {
        let a = Attr::ALL[i];
        let legs = LEGS
            .iter()
            .find(|(l, _)| *l == a)
            .map_or(0.0, |(_, x)| x * legs);
        let z = if used.iter().any(|(u, _)| *u == a) {
            QUALITY_SPREAD * QUALITY_CORR * q + own * noise[i] + SPECIALIZE * (noise[i] - level)
        } else {
            noise[i]
        };
        (m[i] + a.spread() * z + legs).clamp(0.0, 1.0)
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
        (Ol, Some(Style::Tackle)) => (78.0, 312.0),
        (Ol, Some(Style::Guard)) => (76.5, 318.0),
        (Ol, Some(Style::Center)) => (75.5, 302.0),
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
/// (hands, reaction s, mirror s, diagnose s, reach yd, hand height yd), for
/// his position's average ratings: where MCV or PRC averages below 0.5
/// there ([`untrained`]), the mirror and diagnose times at 0.5 are that
/// much quicker.
fn base(position: Position) -> (f32, f32, f32, f32, f32, f32) {
    use Position::*;
    let (hands, reaction, mirror, diagnose, reach, height) = match position {
        Qb => (0.75, 0.35, 0.45, 0.5, 0.85, 2.62),
        K | P => (0.7, 0.35, 0.5, 0.5, 0.85, 2.6),
        Rb => (0.955, 0.3, 0.45, 0.5, 0.85, 2.52),
        Wr => (0.975, 0.25, 0.4, 0.5, 0.95, 2.66),
        Te => (0.965, 0.3, 0.45, 0.5, 0.95, 2.78),
        Ol => (0.3, 0.5, 0.6, 0.5, 0.9, 2.76),
        Dl => (0.4, 0.35, 0.5, 0.28, 1.0, 2.8),
        Lb => (0.55, 0.3, 0.32, 0.42, 0.92, 2.7),
        Cb => (0.62, 0.25, 0.22, 0.57, 0.92, 2.6),
        S => (0.62, 0.22, 0.28, 0.52, 0.92, 2.65),
    };
    let average = |a: Attr| {
        untrained(position)
            .iter()
            .find(|(b, _)| *b == a)
            .map_or(1.0, |(_, x)| match a {
                Attr::Mcv => mirror_time(*x),
                _ => RELATIVE.0 - RELATIVE.1 * x,
            })
    };
    (
        hands,
        reaction,
        mirror / average(Attr::Mcv),
        diagnose / average(Attr::Prc),
        reach,
        height,
    )
}

fn lerp(lo: f32, hi: f32, t: f32) -> f32 {
    lo + (hi - lo) * t
}

/// A setting around its old constant `average`: exactly `average` at a
/// rating of 0.5, `average` × (1 ± `spread`) at 1 and 0. A negative spread
/// is for settings where less is better (times, odds against him).
pub fn around(average: f32, rating: f32, spread: f32) -> f32 {
    average * (1.0 + spread * (2.0 * rating - 1.0))
}

/// A setting whose average is 0: ±`range` at 1 and 0.
pub fn offset(rating: f32, range: f32) -> f32 {
    range * (2.0 * rating - 1.0)
}

/// How far a back's running ratings carry onto the field, as a share of
/// their distance from the average back's: blocking and the defense decide
/// more of a run than the runner does.
const BACK_SPREAD: f32 = 0.4;
const CARRYING: [Attr; 13] = [
    Attr::Str,
    Attr::Lgd,
    Attr::Pat,
    Attr::Spd,
    Attr::Acc,
    Attr::Agi,
    Attr::Vis,
    Attr::Elu,
    Attr::Jkm,
    Attr::Spm,
    Attr::Sfa,
    Attr::Trk,
    Attr::Hrd,
];

/// A player's body and ratings, plus the moves he has, as the sim's profile.
pub struct Body {
    pub position: Position,
    pub style: Option<Style>,
    pub height: f32,
    pub weight: f32,
}

/// The sim profile for these ratings (the mapping in the module header).
pub fn profile(id: u32, body: &Body, r: &Ratings, moves: &[Move]) -> Profile {
    use Attr::*;
    let at = |a: Attr| {
        let x = r[a as usize];
        if body.position == Position::Rb && CARRYING.contains(&a) {
            // A great back is worth less over an average one than his
            // ratings say (`BACK_SPREAD`).
            let m = mean(Position::Rb, None)[a as usize];
            m + BACK_SPREAD * (x - m)
        } else {
            x
        }
    };
    let avg = Skills::default();
    let near = |average: f32, a: Attr, spread: f32| around(average, at(a), spread);
    let p = body.position;
    let (hands, reaction, mirror, diagnose, reach, hand_height) = base(p);
    let (mean_height, _) = body_mean(p, body.style);
    let taller = body.height - mean_height;
    let time = |base: f32, a: Attr| base * (RELATIVE.0 - RELATIVE.1 * at(a));
    let accel = lerp(5.4, 9.4, at(Acc));
    let phys = Physical {
        speed: lerp(7.0, 10.6, at(Spd)),
        accel,
        cut: accel * lerp(1.25, 1.75, at(Agi)),
        mass: body.weight,
        strength: lerp(0.8, 1.2, at(Str)),
    };
    let has = |m: Move| moves.contains(&m);
    // How well he plays the ball in coverage (±1), and a defensive back's
    // hands get to more of them.
    let contest = offset((at(Mcv) + at(Zcv) + 2.0 * at(Bsk)) / 4.0, 1.0);
    let long_arms = if matches!(p, Position::Cb | Position::S) {
        DB_REACH * contest
    } else {
        0.0
    };
    let skills = Skills {
        arm: lerp(18.0, 32.0, at(Thp)),
        accuracy: lerp(0.0730, 0.0196, at(Tha)),
        hands: (1.0 - (1.0 - hands) * (DROPS.0 - DROPS.1 * at(Cth))).clamp(0.1, 0.995),
        reach: reach + taller * 0.012 + long_arms,
        height: hand_height + taller * 0.033,
        leap: lerp(2.4, 4.4, at(Jmp)),
        reaction: time(reaction, Brk).max(0.1),
        mirror: (mirror * mirror_time(at(Mcv))).max(0.05),
        route: at(Rte),
        power: at(Pmv),
        finesse: at(Fmv),
        pass_block: at(Pbk),
        run_block: at(Rbk),
        shed: at(Bsh),
        vision: at(Vis),
        diagnose: time(diagnose, Prc).max(0.15),
        // A quick passer who likes to run takes off most.
        scramble: if p == Position::Qb {
            0.55 * at(Spd) * 2.0 * at(Scr)
        } else {
            0.0
        },
        juke: at(Jkm),
        spin: if has(Move::Spin) { at(Spm) } else { 0.0 },
        stiff_arm: at(Sfa),
        truck: at(Trk),
        hurdle: if has(Move::Hurdle) { at(Hrd) } else { 0.0 },
        flair: 0.1 + 0.8 * at(Elu),
        tackle: at(Tak),
        hit: at(Hit),
        ball_security: at(Bsc),
        kick_power: lerp(18.0, 34.0, at(Kpw)),
        kick_accuracy: lerp(0.10, 0.01, at(Kac)),
        throw_motion: near(avg.throw_motion, Qkr, -0.4),
        feel: near(avg.feel, Pkt, 0.5),
        blind: near(avg.blind, Bld, -0.6),
        anticipate: near(avg.anticipate, Ant, 0.75),
        read_time: near(avg.read_time, Pro, -0.4),
        // A gunslinger throws into tighter windows, deep ones most.
        open_bar: near(avg.open_bar, Gun, -0.2),
        deep_need: near(avg.deep_need, Gun, -0.2),
        nerves: near(avg.nerves, Cmp, -0.8),
        extend: near(avg.extend, Imp, 0.5),
        late: near(avg.late, Ppt, 0.25),
        on_the_move: near(avg.on_the_move, Tor, -0.6),
        poise: near(avg.poise, Tup, -0.5),
        deep_spread: near(avg.deep_spread, Dac, -0.4),
        touch: near(avg.touch, Tch, -0.5),
        release: offset(at(Rls), 0.25),
        fingertips: near(avg.fingertips, Spc, 0.25),
        diving: near(avg.diving, Spc, 0.4),
        leaping: near(avg.leaping, Spc, 0.1),
        traffic: near(avg.traffic, Cit, 0.3),
        secure: near(avg.secure, Cit, -0.4),
        fast_penalty: near(avg.fast_penalty, Sft, -0.7),
        track: near(avg.track, Btr, 0.5),
        stride: near(avg.stride, Cis, 0.06),
        throttle: near(avg.throttle, Pat, -0.15),
        leg_drive: near(avg.leg_drive, Lgd, 0.4),
        fall_lean: near(avg.fall_lean, Ffw, 0.5),
        pickup: near(avg.pickup, Bpu, 0.4),
        chip: near(avg.chip, Bpu, 0.5),
        muff: near(avg.muff, Fld, -0.6),
        fair_catch: near(avg.fair_catch, Rta, -0.5),
        punch: near(avg.punch, Pnc, 0.4),
        anchor: near(avg.anchor, Anc, -0.5),
        mirror_lead: near(avg.mirror_lead, Ftw, 0.6),
        help_range: near(avg.help_range, Ppa, 0.4),
        drive: near(avg.drive, Rbp, 0.4),
        fire: near(avg.fire, Gof, 0.5),
        lead: near(avg.lead, Lbk, 0.5),
        long_snap: near(avg.long_snap, Lsn, 0.25),
        bend: near(avg.bend, Bnd, 0.4),
        counter: near(avg.counter, Rpl, -0.6),
        double: near(avg.double, Dta, 0.5),
        hold: near(avg.hold, Hld, 0.5),
        bat: near(avg.bat, Bat, 0.8),
        pursuit: near(avg.pursuit, Pur, 0.5),
        squeeze: near(avg.squeeze, Zcv, 0.25),
        eyes: near(avg.eyes, Dsc, -0.6),
        draw_read: near(avg.draw_read, Dsc, -0.5),
        jam: near(avg.jam, Prs, 0.4),
        close: near(avg.close, Cls, 0.4),
        pick: near(avg.pick, Bsk, 0.4),
        over_shoulder: near(avg.over_shoulder, Bsk, 0.5),
        strip: near(avg.strip, Stp, 0.8),
        dive_reach: near(avg.dive_reach, Dvr, 0.6),
        retry: near(avg.retry, Mtr, -0.5),
        engaged_grab: near(avg.engaged_grab, Sht, 0.6),
        kick_hang: offset(at(Hng), 0.4),
        punt_loft: offset(at(Hng), 0.06),
        pin: offset(at(Pin), -4.0),
        contest,
        escape: offset(at(Esc), 1.0),
    };
    Profile {
        id,
        phys,
        skills,
        drain: lerp(1.4, 0.6, at(Sta)),
        fragility: lerp(1.6, 0.4, at(Dur)),
        recovery: around(1.0, at(Rcv), 0.4),
        severity: around(1.0, at(Tgh), -0.4),
    }
}

/// Ratings in a save: a list in `Attr` order (serde has no arrays this
/// long). A save from before the newest attributes gets them at average;
/// one with a count nothing had is refused.
pub mod as_list {
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serializer};

    use super::{ATTRS, Attr, Ratings};

    /// Ratings from a save's list: attributes added since are average.
    pub fn filled(mut v: Vec<f32>) -> Option<Ratings> {
        if v.len() >= Attr::Esc as usize {
            v.resize(v.len().max(ATTRS), 0.5);
        }
        v.try_into().ok()
    }

    pub fn serialize<S: Serializer>(r: &Ratings, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(r.iter())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Ratings, D::Error> {
        let v = Vec::<f32>::deserialize(d)?;
        let n = v.len();
        filled(v).ok_or_else(|| D::Error::custom(format!("{n} ratings, expected {ATTRS}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_saves_get_the_new_attributes_at_average() {
        let old = vec![0.3; Attr::Esc as usize];
        let r = as_list::filled(old).expect("an older save loads");
        assert_eq!((r[0], r[Attr::Esc as usize]), (0.3, 0.5));
        assert!(as_list::filled(vec![0.3; 40]).is_none());
        // A practice plan that named the old attribute still reads.
        let a: Attr = serde_json::from_str("\"Awr\"").unwrap();
        assert_eq!(a, Attr::Brk);
    }

    #[test]
    fn stars_are_specialists() {
        // A star's key ratings, in σ above his position's mean: they
        // should spread well apart, not sit level at his quality.
        let mut rng = Pcg32::new(7, 1);
        for position in [Position::Wr, Position::Dl, Position::Cb, Position::Qb] {
            let style = crate::team::style(position, 0);
            let m = mean(position, style);
            let used = weights(position, style);
            let n = 400;
            let mut sd = 0.0;
            for _ in 0..n {
                let r = generate(position, style, 2.0, &mut rng);
                let z: Vec<f32> = used
                    .iter()
                    .map(|&(a, _)| (r[a as usize] - m[a as usize]) / a.spread())
                    .collect();
                let mu = z.iter().sum::<f32>() / z.len() as f32;
                sd += (z.iter().map(|x| (x - mu).powi(2)).sum::<f32>() / z.len() as f32).sqrt();
            }
            let sd = sd / n as f32;
            assert!(
                sd > 0.75,
                "{position:?}: a star's key ratings spread {sd:.2} σ"
            );
        }
    }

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
    fn the_table_is_in_attr_order_and_abbreviations_are_unique() {
        for (i, row) in INFO.iter().enumerate() {
            assert_eq!(row.0 as usize, i, "{} out of order", row.1);
            assert_eq!(Attr::from_abbr(row.1), Some(row.0));
            assert!(row.5 > 0.0 && row.6 > 0.0 && !row.7.is_empty());
        }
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
                sum.skills.juke += q.skills.juke;
                sum.skills.truck += q.skills.truck;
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
            close(p.skills.juke, sum.skills.juke / n, 0.03, "juke", position);
            close(
                p.skills.truck,
                sum.skills.truck / n,
                0.03,
                "truck",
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
    fn an_average_rating_gives_exactly_the_old_constants() {
        // Every setting that replaced a constant is that constant at 0.5,
        // to the bit, so an average player plays as the sim was tuned.
        let mut r = mean(Position::Wr, None);
        r[FIRST_AROUND as usize..].fill(0.5);
        let body = Body {
            position: Position::Wr,
            style: None,
            height: 73.0,
            weight: 200.0,
        };
        let p = profile(1, &body, &r, &[]);
        let a = Skills::default();
        // Every field from `throw_motion` on.
        let pick = |s: &Skills| {
            [
                s.throw_motion,
                s.feel,
                s.blind,
                s.anticipate,
                s.read_time,
                s.open_bar,
                s.deep_need,
                s.nerves,
                s.extend,
                s.late,
                s.on_the_move,
                s.poise,
                s.deep_spread,
                s.touch,
                s.release,
                s.fingertips,
                s.diving,
                s.leaping,
                s.traffic,
                s.secure,
                s.fast_penalty,
                s.track,
                s.stride,
                s.throttle,
                s.leg_drive,
                s.fall_lean,
                s.pickup,
                s.chip,
                s.muff,
                s.fair_catch,
                s.punch,
                s.anchor,
                s.mirror_lead,
                s.help_range,
                s.drive,
                s.fire,
                s.lead,
                s.long_snap,
                s.bend,
                s.counter,
                s.double,
                s.hold,
                s.bat,
                s.pursuit,
                s.squeeze,
                s.eyes,
                s.draw_read,
                s.jam,
                s.close,
                s.pick,
                s.over_shoulder,
                s.strip,
                s.dive_reach,
                s.retry,
                s.engaged_grab,
                s.kick_hang,
                s.punt_loft,
                s.pin,
            ]
        };
        assert_eq!(pick(&p.skills), pick(&a));
        assert_eq!((p.recovery, p.severity), (1.0, 1.0));
        // And they move: a 1 differs from a 0 for each.
        let hi = profile(1, &body, &[1.0; ATTRS], &[]);
        let lo = profile(1, &body, &[0.0; ATTRS], &[]);
        for (k, (h, l)) in pick(&hi.skills).iter().zip(pick(&lo.skills)).enumerate() {
            assert!(h != &l, "setting {k} doesn't move");
        }
    }

    #[test]
    fn ovr_means_the_same_rank_at_every_position() {
        let mut rng = Pcg32::new(9, 9);
        for position in Position::ALL {
            let mut v: Vec<u8> = Vec::new();
            while v.len() < 3000 {
                for (style, q) in crate::team::rostered_qualities(position, 12, &mut rng) {
                    let r = generate(position, style, q, &mut rng);
                    let (height, weight) = crate::player::draw_body(position, style, &r, &mut rng);
                    let body = Body {
                        position,
                        style,
                        height,
                        weight,
                    };
                    v.push(ovr(&body, &r));
                }
            }
            v.sort_unstable();
            let at = |f: f32| v[(f * (v.len() - 1) as f32) as usize];
            let (median, p95) = (at(0.5), at(0.95));
            assert!(
                (median as f32 - OVR_CENTER).abs() <= 1.0 && (75..=79).contains(&p95),
                "{}: median {median}, 95th {p95}",
                position.label()
            );
            let (height, weight) = body_mean(position, None);
            let body = Body {
                position,
                style: None,
                height,
                weight,
            };
            let star = ovr(&body, &generate(position, None, 2.5, &mut rng));
            let scrub = ovr(&body, &generate(position, None, -2.5, &mut rng));
            assert!(
                star as f32 > OVR_CENTER + 18.0 && (scrub as f32) < OVR_CENTER - 5.0,
                "{}: {star} {scrub}",
                position.label()
            );
        }
    }

    #[test]
    fn line_builds_have_their_own_scale_and_body() {
        let mut rng = Pcg32::new(11, 11);
        for (position, build) in [
            (Position::Ol, Style::Tackle),
            (Position::Ol, Style::Guard),
            (Position::Ol, Style::Center),
            (Position::Dl, Style::Edge),
            (Position::Dl, Style::Interior),
        ] {
            let mut v: Vec<u8> = Vec::new();
            while v.len() < 2000 {
                for (style, q) in crate::team::rostered_qualities(position, 12, &mut rng) {
                    if style != Some(build) {
                        continue;
                    }
                    let r = generate(position, style, q, &mut rng);
                    let (height, weight) = crate::player::draw_body(position, style, &r, &mut rng);
                    let body = Body {
                        position,
                        style,
                        height,
                        weight,
                    };
                    v.push(ovr(&body, &r));
                }
            }
            v.sort_unstable();
            let median = v[v.len() / 2];
            assert!(
                (median as f32 - OVR_CENTER).abs() <= 1.5,
                "{build:?}: median {median}"
            );
        }
        // A pass blocker is worth more at tackle than at guard; a run
        // blocker the other way.
        let at = |style: Style, r: &Ratings| {
            let (height, weight) = body_mean(Position::Ol, Some(style));
            ovr(
                &Body {
                    position: Position::Ol,
                    style: Some(style),
                    height,
                    weight,
                },
                r,
            )
        };
        let mut pass = mean(Position::Ol, Some(Style::Tackle));
        pass[Attr::Pbk as usize] = 0.9;
        pass[Attr::Ftw as usize] = 0.9;
        assert!(at(Style::Tackle, &pass) > at(Style::Guard, &pass));
        let mut run = mean(Position::Ol, Some(Style::Guard));
        run[Attr::Rbk as usize] = 0.9;
        run[Attr::Rbp as usize] = 0.9;
        assert!(at(Style::Guard, &run) > at(Style::Tackle, &run));
        // A receiver's body costs him at tackle.
        let (height, weight) = body_mean(Position::Ol, Some(Style::Tackle));
        let mut body = Body {
            position: Position::Ol,
            style: Some(Style::Tackle),
            height,
            weight,
        };
        assert_eq!(body_fit(&body), 1.0);
        let big = ovr(&body, &pass);
        (body.height, body.weight) = body_mean(Position::Wr, None);
        assert!(body_fit(&body) < 0.4);
        assert!(ovr(&body, &pass) + 8 < big, "{} {big}", ovr(&body, &pass));
    }

    #[test]
    fn a_moved_player_brings_his_body_not_the_skills() {
        // The same quality, at his own position and moved.
        let mut rng = Pcg32::new(17, 17);
        let mut mean_at =
            |from: Position, build: Option<Style>, to: Position, as_: Option<Style>| {
                let n = 400;
                (0..n)
                    .map(|_| {
                        let r = generate(from, build, 0.0, &mut rng);
                        let (height, weight) = crate::player::draw_body(from, build, &r, &mut rng);
                        let body = Body {
                            position: to,
                            style: as_,
                            height,
                            weight,
                        };
                        ovr_exact(&body, &r)
                    })
                    .sum::<f32>()
                    / n as f32
            };
        for from in [Position::Rb, Position::Wr] {
            let own = mean_at(from, None, from, None);
            let corner = mean_at(from, None, Position::Cb, None);
            assert!(corner < own - 8.0, "{from:?}: {own} there, {corner} at CB");
        }
        // The builds of one line are on one scale: nobody gains by moving.
        let builds = [Style::Tackle, Style::Guard, Style::Center];
        for from in builds {
            let own = mean_at(Position::Ol, Some(from), Position::Ol, Some(from));
            for to in builds.into_iter().filter(|&b| b != from) {
                let there = mean_at(Position::Ol, Some(from), Position::Ol, Some(to));
                assert!(there < own, "{from:?} {own}, at {to:?} {there}");
            }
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
        // A style is best in the middle.
        assert_eq!(Attr::Gun.kind(), Kind::Style);
        assert_eq!(grade(Attr::Gun, 0.5), "A+");
    }

    #[test]
    fn moves_unlock_at_their_thresholds() {
        let mut r = mean(Position::Rb, None);
        r[Attr::Spm as usize] = 0.5;
        assert!(!Move::Spin.earned(&r));
        r[Attr::Spm as usize] = 0.55;
        assert!(Move::Spin.earned(&r));
        r[Attr::Hrd as usize] = 0.4;
        r[Attr::Jmp as usize] = 0.6;
        assert!(!Move::Hurdle.earned(&r));
        r[Attr::Jmp as usize] = 0.7;
        assert!(Move::Hurdle.earned(&r));
    }

    #[test]
    fn ratings_survive_a_save() {
        #[derive(Serialize, Deserialize)]
        struct W(#[serde(with = "as_list")] Ratings);
        let mut rng = Pcg32::new(3, 3);
        let r = generate(Position::Cb, None, 0.4, &mut rng);
        let json = serde_json::to_string(&W(r)).unwrap();
        assert_eq!(serde_json::from_str::<W>(&json).unwrap().0, r);
        assert!(serde_json::from_str::<W>("[0.5, 0.5]").is_err());
    }
}
