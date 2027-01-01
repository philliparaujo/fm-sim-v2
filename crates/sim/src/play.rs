//! One play, from the snap to the whistle.
//!
//! [`Play::new`] lines both sides up from a [`PlaySetup`] (spot, calls,
//! player profiles) and hands out jobs. [`Play::step`] advances one tick:
//! decisions at 10 Hz (see `agents`), movement, body contact, the ball, then
//! the interactions that change the play's state: snap, handoff, the catch
//! contest, tackles, boundaries. Every random draw comes from the play's own
//! stream, so a play replays exactly from (setup, stream).
//!
//! The catch contest (plan §5.3), each tick the ball is in the air:
//! - The passer's release carries his aim error (`passing::perturb`), worse
//!   on the move (`ON_THE_MOVE` per yard/s of his speed, from THROW ON THE
//!   RUN, and up to `ACROSS_BODY` more again throwing back across his
//!   body) or with a defender on him.
//! - Defenders pick the ball up after their `reaction` (later with their back
//!   to the passer); rushers near him may get their hands up. Anyone tracking
//!   it goes to meet it on its arc and jumps when that gets his hands to it.
//! - The ball's path this tick is swept through every player's hand zone (or
//!   body, if he isn't tracking it); the first one it meets gets the chance.
//! - A receiver catches it, drops it, or it pops up off him; a defender
//!   intercepts or breaks it up, or only grazes it and it carries on
//!   (`GRAZE_MISS`); a rusher at the line bats it. Tipped balls
//!   stay live. An opponent with his hands in the window too makes the catch
//!   harder, and can punch it out (`PUNCH_OUT`).
//! - A catch costs the receiver speed unless he takes it in stride: less
//!   for a ball behind him, off his body or in traffic (`CATCH_KEEP` and
//!   the costs after it).
//! - A catch must be secured: for `SECURE` seconds (and until he lands, if he
//!   caught it in the air) a hard hit can knock it loose, and his feet must
//!   come down in bounds.
//!
//! Feature alignment: on `FEATURE_ALIGN` of normal pass plays the offense
//! moves its best wide receivers to the concept's first `FEATURE_READS`
//! wide-receiver reads (by depth rank: X, then Z, H, A), so WR1 runs the
//! primary route wherever it is, the slot included. The rest fill the
//! remaining spots in rank order. Other plays line up by the depth chart.
//!
//! Blocks are contests (`trench`), runs are blocked and fit by gap
//! (`run_game`). On a pass the back whose concept has him check-release
//! stays in to block instead when the front shows `STAY_IN_FRONT` or more
//! defenders on the line in the box (`BOX_WIDTH`, `ON_THE_LINE`), and
//! `STAY_IN` of the time anyway (`STAY_IN_DEEP` on a concept that throws
//! deep, `MAX_PROTECT_DEPTH`). Linemen and backs with nobody to block
//! slide toward the most dangerous rusher near them (`SLIDE_RANGE`,
//! `SLIDE_COST`) and double him (`trench::help`), so a great rusher draws
//! the help; a back can go wide to do it (`BACK_RANGE`). An end who badly
//! outmatches his tackle keeps the back in more often (`EDGE_HELP`), and a
//! tight end on his side who isn't an early read (`EDGE_TE`). Pressure is logged when an unblocked defender first gets
//! within `PRESSURE_RANGE` of the passer.
//!
//! Tackles are duels (`duel`). A tackled runner and his tackler go down
//! over `FALL_TIME`, moving with their combined momentum, and a runner
//! still driving leans forward (`FALL_LEAN` × his drive): so he falls
//! forward a little (half a yard or so), and a big hit drives him back. The ball is
//! spotted where he lands. Moves and shoves play out as short bursts
//! (`burst`) the movement model doesn't steer, and a player knocked off his
//! feet stays down (`floor`) for a while.
//!
//! Fumbles (plan §5.5): the ball pops out of the carrier's arm and bounces
//! (`ball`). Players within `LOOSE_RANGE` go after it once they react. A
//! player who gets to it (`RECOVER_RANGE`, low enough to grab) wins it, or
//! with others around it, a scrum does: weighted by how close each is,
//! his `hands` and his mass. A recoverer running clear of opponents scoops
//! it and keeps going; otherwise he falls on it and the play is dead. A
//! ball out of bounds stays with the team that fumbled it.
//!
//! Plays built on something other than a plain dropback or handoff:
//! - Designed QB runs (QB draw, QB power): the QB is the ball carrier. He
//!   shows pass (the draw) or gives the pullers a start (power), and takes
//!   off `QB_DRAW_GO` / `QB_POWER_GO` after the snap.
//! - The zone read: the back-side end is left unblocked. He crashes the
//!   mesh `READ_CRASH_ODDS` of the time, otherwise he sits on the edge. At
//!   the mesh (ridden `READ_RIDE`) the QB keeps it if the end is coming
//!   (within `READ_CRASH` yards across, or moving in along the line faster
//!   than `READ_CLOSING`), and runs for the edge he left; he misreads
//!   `READ_MISS` × his `diagnose`.
//! - Screens: the line sets; `SCREEN_LEAD` before the QB looks, the center
//!   and guards let their rushers go and get out in front of where the
//!   back (or the receiver on a tunnel screen) will catch it, while the
//!   tackles keep blocking and the QB drops to `SCREEN_DEPTH` to draw the
//!   rush. The back shows a block first, then slips out behind them. Each
//!   leader takes a different defender (`run_game::screen_target`).
//! - The sneak: the QB goes straight ahead `QB_SNEAK_GO` after the snap.
//! - The jet sweep: a receiver is in motion at the snap (`JET_*`) and takes
//!   the handoff at speed on his way past the QB.
//! - Roll-outs: on a sprint-out from the snap, on a bootleg after the run
//!   fake, the QB heads for the strong side (`ROLL_OUT`) and throws on the
//!   move, as if he had escaped there.
//! - Play action: the back runs to the mesh and the QB fakes the handoff
//!   (no sooner than `PA_FAKE`); the front plays the run from the snap and
//!   a few of the secondary bite (`PA_BITE`), until `PA_SHOW` after the
//!   fake. The back
//!   then stays in to block.
//! - Run fakes (the flea flicker and halfback pass): the defense reads run
//!   and remembers its pass jobs; once the pass shows, each defender goes
//!   back to his after his `diagnose`. The line keeps rushing, and in the
//!   secondary only `FAKE_BITE` of them bite at all (`SWEEP_BITE` on the
//!   halfback pass's sweep, which looks more like a run). The flea flicker hands off, and the
//!   back pitches it back `FLEA_PITCH` later; the halfback pass is a toss
//!   sweep whose back pulls up and throws (he is the passer from then on;
//!   the defense sees it once he has set, `HB_SET` after he has it), and
//!   his throw spreads `TRICK_SPREAD` more than his accuracy alone.
//!
//! Kick plays (`kicking`) are plays too: [`PlaySetup::kick`] lines up the
//! kicking and receiving units, and the kick, the catch and the return run
//! on the same ball, bodies and duels. The QB taking a knee or spiking the
//! ball are plays as well (`OffensePlay::Kneel`, `OffensePlay::Spike`):
//! the defense stands, and he's down (`KNEEL_TIME`) or the ball is
//! (`SPIKE_TIME`).

use serde::Serialize;

use crate::agents;
use crate::ball::{Ball, BallState, REST_HEIGHT, launch_velocity};
use crate::body::Pose;
use crate::collide;
use crate::coverage;
use crate::defense::{self, Assignment, Zone, ZoneKind};
use crate::duel::{self, Duel, Wrap};
use crate::events::{Event, EventKind, Outcome, PlayKind, PlayResult};
use crate::formation::{LINE_DEPTH, OffenseRead};
use crate::kicking::{self, KickKind, KickOutcome, KickState};
use crate::math::{Vec2, Vec3, side_sign};
use crate::passing::{self, Attempt, ThrowPlan, Touch};
use crate::personnel::{Role, Squad};
use crate::playbook::{
    DefenseCall, Gap, OffenseCall, OffensePlay, PASS_CONCEPTS, PassConcept, PassTrick, QbWatch,
    RUN_CONCEPTS, Read, Route, RouteKind, RunCarrier, RunConcept, RunScheme,
};
use crate::players::{DEFENSE, OFFENSE, ON_FIELD, Players, Position, Side};
use crate::qb;
use crate::rng::Pcg32;
use crate::run_game;
use crate::skills::Profile;
use crate::trench::{self, Contest};
use crate::units::{
    DECISION_INTERVAL, DT, ENDZONE_DEPTH, FIELD_LENGTH, FIELD_WIDTH, TOTAL_LENGTH, seconds_to_ticks,
};

const SNAP_SPEED: f32 = 14.0;
/// A blocker and defender this close (center to center) engage.
const ENGAGE_RANGE: f32 = 1.05;
/// A pass blocker's reach: he punches a rusher this close.
const PASS_ENGAGE_RANGE: f32 = 1.3;
const DISENGAGE_RANGE: f32 = 1.7;
/// Blocker and defender who meet again within this many seconds of
/// breaking contact pick their contest up where it was.
const RESUME: f32 = 1.0;
const HANDOFF_RANGE: f32 = 1.2;
/// The toss sweep: the back runs flat for a spot `TOSS_WIDTH` outside the
/// ball, and `TOSS_TIME` after the snap the QB pitches it to where he'll be
/// `TOSS_FLIGHT` later. He gathers it within `TOSS_REACH` of his hands once
/// it has flown `TOSS_GATHER` of the way; a pitch that hits the ground is a
/// loose ball. With it he turns up for the edge like the outside zone.
const TOSS_WIDTH: f32 = 8.0;
const TOSS_TIME: f32 = 0.25;
const TOSS_FLIGHT: f32 = 0.45;
const TOSS_REACH: f32 = 1.1;
const TOSS_GATHER: f32 = 0.7;
/// Seconds a tackled runner and his tackler fall before they're down, and
/// the forward lean (yards/s) of a runner still driving.
const FALL_TIME: f32 = 0.45;
/// The average player's; each has his own (`Skills::fall_lean`).
pub(crate) const FALL_LEAN: f32 = 1.4;
/// The share of that lean a runner tackled behind the line gets.
const STOOD_UP: f32 = 0.4;
/// In a contain call: an underneath zone, a deep one, and a man defender.
const CONTAIN_EYES: (f32, f32, f32) = (0.1, 0.35, 0.6);
const MAX_PLAY_SECONDS: f32 = 25.0;
/// Seconds after the snap a kneeling QB is down, and a spike hits the turf.
pub(crate) const KNEEL_TIME: f32 = 0.8;
const SPIKE_TIME: f32 = 0.6;
/// Loose balls: who goes after it, and how close (and low) a player must
/// get to grab it; anyone within `SCRUM_RANGE` then fights for it. A
/// recoverer this fast with no opponent within `SCOOP_CLEAR` picks it up
/// on the run.
const LOOSE_RANGE: f32 = 15.0;
const RECOVER_RANGE: f32 = 0.8;
const RECOVER_HEIGHT: f32 = 1.0;
const SCRUM_RANGE: f32 = 1.6;
const SCOOP_SPEED: f32 = 3.0;
const SCOOP_CLEAR: f32 = 2.0;
/// An unblocked defender this close to the passer is pressure.
const PRESSURE_RANGE: f32 = 2.5;
/// A rusher who beats his block this soon after the snap counts as a
/// pass-rush win (the usual 2.5-second standard).
pub(crate) const RUSH_WIN_WINDOW: f32 = 2.5;
/// Share of four-man rushes that run an end–tackle stunt, and how long the
/// looping end takes on his way inside.
const STUNT: f32 = 0.15;
const LOOP_TIME: f32 = 0.7;
/// Pass protection: a front with this many defenders within `ON_THE_LINE`
/// yards of the line and `BOX_WIDTH` of the ball keeps the back in; so does
/// `STAY_IN` of other dropbacks, and `STAY_IN_DEEP` of those on concepts
/// that throw `MAX_PROTECT_DEPTH` yards or deeper (max protection for a
/// shot down the field).
const STAY_IN_FRONT: usize = 5;
const ON_THE_LINE: f32 = 2.5;
const BOX_WIDTH: f32 = 7.0;
const STAY_IN: f32 = 0.5;
const STAY_IN_DEEP: f32 = 0.7;
const MAX_PROTECT_DEPTH: f32 = 12.0;
/// Odds a normal pass play lines its best wide receivers up on the
/// concept's first wide-receiver reads, and how many of those reads.
const FEATURE_ALIGN: f32 = 0.7;
const FEATURE_READS: usize = 2;
/// Slide protection: a pass blocker with nobody to block slides to help on
/// the rusher within `SLIDE_RANGE` yards across of him likeliest to beat
/// his man (the most pass-rush skill over his blocker's pass blocking),
/// less `SLIDE_COST` per yard across.
const SLIDE_RANGE: f32 = 5.0;
/// A receiver called on to block this far (yards) from every lineman has
/// nobody to block; the second man in and the ones inside him run these.
const BESIDE: f32 = 3.0;
const SPLIT_OUT: [RouteKind; 2] = [RouteKind::QuickOut, RouteKind::Hook];
const SLIDE_COST: f32 = 0.2;
/// A back who has stayed in can go farther to help, at less a yard.
const BACK_RANGE: f32 = 9.0;
const BACK_COST: f32 = 0.07;
/// How far off a blocker's reading of each rusher's threat can be: the best
/// rusher draws the most help, but not every snap.
const SLIDE_NOISE: f32 = 0.6;
/// Help for an outmatched tackle: the edge an end has on him (his best rush
/// skill less the tackle's pass blocking) that's no worry, the odds the
/// back stays in per unit past it, and the edge from which a tight end on
/// that side who isn't one of the first `FEATURE_READS` reads stays too.
const EDGE_FINE: f32 = 0.15;
const EDGE_HELP: f32 = 0.5;
const EDGE_TE: f32 = 0.35;
/// How often that tight end does stay.
const EDGE_TE_ODDS: f32 = 0.25;
/// Trick plays and QB runs (see the module header).
const SCREEN_LEAD: f32 = 0.8;
const SCREEN_DEPTH: f32 = 9.0;
/// Where a screen's leaders set up: the first this far outside the catch,
/// each of the others this much farther in.
const SCREEN_WIDEST: f32 = 1.5;
const SCREEN_SPREAD: f32 = 2.5;
const PA_FAKE: f32 = 0.6;
const PA_SHOW: f32 = 0.0;
const PA_BITE: f32 = 0.08;
const READ_CRASH_ODDS: f32 = 0.45;
const READ_CRASH: f32 = 3.0;
const READ_CLOSING: f32 = 1.0;
const READ_MISS: f32 = 0.25;
const READ_RIDE: f32 = 0.6;
const QB_DRAW_GO: f32 = 0.5;
const QB_POWER_GO: f32 = 0.35;
const QB_SNEAK_GO: f32 = 0.1;
/// Everyone behind him pushes: a sneaking QB goes down moving forward at
/// least this fast (yards/s).
const SNEAK_PUSH: f32 = 3.5;
/// The jet sweep: its man starts `JET_WIDE` from the ball, already running
/// across at `JET_SPEED`, and passes this deep behind the line (under
/// center, in the gun); the QB under center steps back `JET_STEP`.
const JET_WIDE: f32 = 6.5;
const JET_SPEED: f32 = 5.0;
const JET_DEPTH: (f32, f32) = (3.2, 4.2);
const JET_STEP: f32 = 0.9;
/// Where a bootleg or sprint-out rolls: yards behind the line, and across.
const ROLL_OUT: (f32, f32) = (6.5, 7.0);
const FLEA_PITCH: f32 = 0.55;
const FAKE_BITE: f32 = 0.25;
const SWEEP_BITE: f32 = 0.3;
const HB_SET: f32 = 0.4;
/// A back throwing the halfback pass sprays it this much more than his
/// accuracy alone.
const TRICK_SPREAD: f32 = 1.2;
/// The offense lines up strong to the wide side of the field this often
/// (strong to either side at random from the middle).
const STRONG_TO_FIELD: f32 = 0.75;
/// Where the halfback rolls to (upfield, toward the sideline) as he reads.
const HB_ROLL: Vec2 = Vec2::new(2.0, 6.0);
/// Ticks of offensive movement kept for man coverage's late view of it.
const TRAIL_TICKS: usize = 24;

/// Any passer's spread grows by up to `BOMB_SPREAD` on throws longer than
/// `BOMB_FROM` yards, in full `BOMB_OVER` past that.
const BOMB_FROM: f32 = 26.0;
const BOMB_OVER: f32 = 14.0;
const BOMB_SPREAD: f32 = 0.35;
/// Throw accuracy: spread grows per yard/s of the passer's own speed (more
/// throwing across his body), and when an unblocked defender is on him
/// (within 1.5 yards) or close (3).
/// The average player's; each has his own (`Skills::on_the_move`).
pub(crate) const ON_THE_MOVE: f32 = 0.08;
const ACROSS_BODY: f32 = 1.0;
const HIT_AS_HE_THROWS: f32 = 1.0;
const CROWDED: f32 = 0.4;
const THROW_AWAY_SPEED: f32 = 18.0;
/// The targeted receiver keeps running his route (the ball is thrown to
/// it) and turns to play it this long before it gets there, or for the
/// last `TRACK_SHARE` of a long flight (he finds a deep ball over his
/// shoulder); a defender with his back to the passer picks it up
/// `BACK_TURNED` late.
/// The average player's; each has his own (`Skills::track`).
pub(crate) const TARGET_ADJUST: f32 = 0.45;
const TRACK_SHARE: f32 = 0.5;
const BACK_TURNED: f32 = 0.5;
/// Rushers within `HANDS_UP_RANGE` of the passer, facing him, get their hands
/// up at the throw with these odds (lower if blocked), for `HANDS_UP_TIME`.
const HANDS_UP_RANGE: f32 = 3.0;
const HANDS_UP: f32 = 0.15;
const HANDS_UP_ENGAGED: f32 = 0.06;
const HANDS_UP_TIME: f32 = 0.4;
/// A defender at the line who touches a rising pass bats it; rarely he catches it.
const BATTED_PICK: f32 = 0.05;
/// How far past his reach an opponent's hands still count as in the window.
const RIVAL_SLACK: f32 = 0.25;
/// A defender this close to the target when the ball gets there is the one
/// in coverage, if nobody was playing the target man-to-man (yards). For
/// the stats only.
const COVERED: f32 = 10.0;
/// A rival's chance to punch the ball out at the catch, for an average DB's hands.
const PUNCH_OUT: f32 = 0.25;
/// Share of failed catches that pop up (and stay catchable) rather than
/// fall, for receivers and for defenders' breakups.
const TIP_UP: f32 = 0.2;
const BREAKUP_UP: f32 = 0.15;
/// A defender who only gets his fingertips to the ball misses it entirely
/// this often; it carries on, and he can't touch it again.
const GRAZE_MISS: f32 = 0.5;
/// Players this close to a tipped ball go after it.
const TIP_RANGE: f32 = 10.0;
/// Seconds a receiver has to hold on before the catch is his.
/// The average player's; each has his own (`Skills::secure`).
pub(crate) const SECURE: f32 = 0.3;
/// Speed a receiver keeps through a catch in stride, less `CATCH_BEHIND`
/// per yard the ball is behind him, `CATCH_REACH` per yard it is off his
/// body (to the side, or above or below his chest), and `CATCH_TRAFFIC` for
/// a contested ball; never under `CATCH_MIN`.
/// The average player's; each has his own (`Skills::stride`).
pub(crate) const CATCH_KEEP: f32 = 0.8;
const CATCH_BEHIND: f32 = 0.45;
const CATCH_REACH: f32 = 0.3;
const CATCH_TRAFFIC: f32 = 0.3;
const CATCH_MIN: f32 = 0.2;
const CHEST: f32 = 1.3;
/// A defender closing faster than `HIT_SPEED` (yards/s) on a receiver who
/// hasn't secured the ball can knock it loose: `HIT_LOOSE` per yard/s over,
/// up to `HIT_LOOSE_MAX`, less for good hands.
const HIT_RANGE: f32 = 1.0;
const HIT_SPEED: f32 = 4.0;
const HIT_LOOSE: f32 = 0.08;
const HIT_LOOSE_MAX: f32 = 0.45;
/// Seconds before a receiver's teammates turn into blockers after the catch.
const ESCORT_REACT: (f32, f32) = (0.4, 0.8);
/// Goal lines as field x.
pub(crate) const GOAL_OFFENSE: f32 = ENDZONE_DEPTH + FIELD_LENGTH;
pub(crate) const GOAL_DEFENSE: f32 = ENDZONE_DEPTH;

/// Collision energy (½ × reduced mass × closing speed², lb·yd²/s²) that
/// counts as 1 in an [`Impact`]: about a 200 lb runner and a 250 lb tackler
/// meeting at 8 yd/s.
const IMPACT_UNIT: f32 = 3500.0;

/// A tackle's collision: who hit whom, and how hard (1 is a solid hit).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Impact {
    pub carrier: u8,
    pub tackler: u8,
    pub energy: f32,
}

/// Everything needed to run a play: replaying it needs this plus its random stream.
#[derive(Clone, Debug)]
pub struct PlaySetup {
    pub los_x: f32,
    pub ball_y: f32,
    /// The calls (scrimmage plays; a kick play keeps the ones it was given
    /// but doesn't read them).
    pub offense: OffenseCall,
    pub defense: DefenseCall,
    /// Player profiles in on-field order.
    pub profiles: [Profile; ON_FIELD],
    /// A kick play: the receiving team is the offense (see `kicking`), and
    /// `los_x` is the tee or the kicking team's line of scrimmage.
    pub kick: Option<KickKind>,
    /// The down and the yards to the line to gain (1st and 10 unless the
    /// game says otherwise): the QB weighs throws by them.
    pub down: u8,
    pub to_go: f32,
}

impl PlaySetup {
    /// Fills the called personnel from each squad's depth.
    pub fn new(
        los_x: f32,
        ball_y: f32,
        offense: OffenseCall,
        defense: DefenseCall,
        offense_squad: &Squad,
        defense_squad: &Squad,
    ) -> Self {
        let off = offense_squad.fill(&offense.formation().roles());
        let def = defense_squad.fill(&defense.package.roles());
        let mut profiles = [off[0]; ON_FIELD];
        profiles[..11].copy_from_slice(&off);
        profiles[11..].copy_from_slice(&def);
        Self {
            los_x,
            ball_y,
            offense,
            defense,
            profiles,
            kick: None,
            down: 1,
            to_go: 10.0,
        }
    }

    /// A kick from `los_x` (play coordinates: the kick goes toward −x),
    /// `receiving` in the offense slots.
    pub fn kick(
        kind: KickKind,
        los_x: f32,
        ball_y: f32,
        offense: OffenseCall,
        defense: DefenseCall,
        receiving: &Squad,
        kicking: &Squad,
    ) -> Self {
        Self {
            los_x,
            ball_y,
            offense,
            defense,
            profiles: kicking::profiles(kind, receiving, kicking),
            kick: Some(kind),
            down: 1,
            to_go: 10.0,
        }
    }
}

/// The flea flicker's ball: going to the mesh, with the back (since a
/// tick), or pitched back to the QB (on a tick).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Flea {
    Mesh,
    Handed(u32),
    Pitched(u32),
}

/// A toss sweep's pitch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Toss {
    Pending,
    /// Pitched on this tick.
    InFlight(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Phase {
    PreSnap,
    /// Shotgun snap in the air; the QB has it at `arrive`.
    Snap {
        arrive: u32,
    },
    /// The QB has the ball behind the line: dropping, reading, handing off.
    Backfield,
    /// A pass in the air (or tipped).
    Air,
    /// Someone is running with the ball after a handoff, catch or interception.
    Run,
    /// A fumble on the ground (or bouncing).
    Loose,
    /// A kick play from the snap until someone has the ball to run with
    /// (or it's loose).
    Kick,
    Dead,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlockKind {
    Pass,
    Run,
    /// Pulling to the hole (`anchor`), then blocking whoever shows there.
    Pull,
    /// Leading a screen: out to `anchor`, then ahead of the man with it.
    Screen,
    /// A return block: set up at `anchor` until there's a returner to block for.
    Return,
}

#[derive(Clone, Debug)]
pub(crate) enum Job {
    Qb,
    Route {
        route: Route,
        next: usize,
        start: u32,
    },
    Block {
        kind: BlockKind,
        target: Option<usize>,
        anchor: Vec2,
    },
    /// Designed ball carrier, heading for the mesh.
    Carrier,
    Rush {
        lane: f32,
        /// Lined up outside the tackles: he rushes the arc, up the field to
        /// the QB's depth outside him, then in.
        edge: bool,
        /// A stunt: go through this point until this tick first.
        via: Option<(Vec2, u32)>,
    },
    /// Run defense: own gap `gap` (index into `Play::gaps`), and keep the
    /// ball inside if `contain`.
    Fit {
        gap: usize,
        contain: bool,
    },
    Man {
        man: usize,
        /// Depth over him at the snap, and where he lined up downfield.
        cushion: f32,
        snap_x: f32,
    },
    Zone(Zone),
    /// Mirror the quarterback, and get him if he runs.
    Spy,
    /// Go get the ball in the air.
    PlayBall,
    Pursue,
    /// Block for a teammate with the ball.
    Escort,
    /// Go get the loose ball.
    Recover,
    /// Kick coverage: down the field in his lane (`kicking`).
    Cover {
        lane: f32,
    },
    /// A returner getting under the kick.
    Field,
    Idle,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PassInfo {
    pub target: Option<usize>,
    pub catch: Vec2,
    pub thrown_at: u32,
    /// The defender playing the target man-to-man at the throw, if one is.
    pub man: Option<usize>,
    /// When the ball got there (caught, touched or grounded): the defender
    /// in coverage on the target (see [`Play::arrive`]) and the yards of
    /// separation from the nearest one.
    pub arrival: Option<(Option<usize>, f32)>,
}

/// A catch not yet secured.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Secure {
    player: usize,
    until: u32,
    landed: bool,
    at: Vec2,
    /// Defenders already checked for a big hit (bit per player index).
    hit_checked: u32,
}

/// Static picture of the play for debug overlays.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Diagram {
    pub routes: Vec<RouteLine>,
    pub zones: Vec<ZoneMark>,
    /// (defender, receiver) pairs.
    pub man: Vec<[u8; 2]>,
    pub rushers: Vec<u8>,
    /// (blocker, defender) pairs set at the snap.
    pub blocks: Vec<[u8; 2]>,
    pub run: Option<RunLine>,
}

#[derive(Clone, Debug, Serialize)]
pub struct RouteLine {
    pub player: u8,
    pub kind: &'static str,
    /// Start, then waypoints.
    pub points: Vec<Vec2>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ZoneMark {
    pub player: u8,
    pub kind: ZoneKind,
    pub spot: Vec2,
    pub radius: f32,
}

#[derive(Clone, Debug, Serialize)]
pub struct RunLine {
    pub carrier: u8,
    pub mesh: Vec2,
    pub aim: Vec2,
}

/// A floored player's braking, as a share of his acceleration: a shove or
/// a fall carries him a yard or so, not across the field.
const FLOORED_STOP: f32 = 1.6;

#[derive(Clone, Debug)]
pub struct Play {
    pub setup: PlaySetup,
    pub tick: u32,
    pub phase: Phase,
    pub roles: [Role; ON_FIELD],
    pub players: Players,
    pub ball: Ball,
    pub holder: Option<usize>,
    pub events: Vec<Event>,
    pub result: Option<PlayResult>,
    pub diagram: Diagram,
    /// Each tackle's collision, for injury risk (`game`).
    pub impacts: Vec<Impact>,
    pub(crate) rng: Pcg32,
    pub(crate) job: Vec<Job>,
    /// A job switch waiting on the player's reaction time: (tick, job).
    pub(crate) pending: Vec<Option<(u32, Job)>>,
    pub(crate) engaged: Vec<Option<usize>>,
    /// The block each engaged defender is in.
    pub(crate) contest: Vec<Option<Contest>>,
    /// The block each defender last broke contact in, and when.
    broken: Vec<Option<(Contest, u32)>>,
    /// The rusher each free pass blocker slides to help on.
    pub(crate) slide: Vec<Option<usize>>,
    /// The line's eight gaps (y), left to right, measured at the snap.
    pub(crate) gaps: [f32; 8],
    /// Each defender's run fit: (gap index, contain).
    pub(crate) fit: Vec<Option<(usize, bool)>>,
    pub(crate) scheme: Option<RunScheme>,
    /// A toss sweep's pitch: still to come, or in the air.
    pub(crate) toss: Option<Toss>,
    /// Tick the designed ball carrier starts for the mesh.
    pub(crate) carrier_start: u32,
    /// The ball carrier's misjudgment of each lane this decision.
    pub(crate) vision_noise: [f32; 17],
    /// The QB has left the pocket to run.
    pub(crate) scramble: bool,
    /// Rushers (bits) keeping the passer in the pocket.
    pub(crate) contain: u32,
    /// When the passer left the pocket.
    pub(crate) extending_at: Option<u32>,
    /// Whether the runner will give himself up before a hit (`slide`),
    /// once it comes to that, and where he did.
    pub(crate) gives_up: Option<bool>,
    pub(crate) slid: Option<Vec2>,
    /// He has given up on throwing it.
    pub(crate) tucked: bool,
    pressure_at: Option<f32>,
    /// Defenders (bits) who engaged a pass blocker, and who beat one in the window.
    rush_engaged: u32,
    rush_won: u32,
    /// Rushers (bits) who have beaten a pass block on this play.
    pub(crate) past_block: u32,
    /// Who rushed the passer at the snap (bits), the best of them, and who
    /// was double-teamed at some point.
    pub(crate) rushers: u32,
    pub(crate) top_rusher: Option<usize>,
    /// How many the defense's call sent at the snap, on a pass or a run.
    pub(crate) sent: u8,
    /// Who was in coverage at the snap (bits), for the stats.
    pub(crate) coverers: u32,
    pub(crate) doubled: u32,
    /// The same for run blocks on a run play: engaged, and shed in the window.
    run_engaged: u32,
    run_shed: u32,
    contact_x: Option<f32>,
    pub(crate) stun_until: Vec<u32>,
    /// On the ground until this tick (shown in the viewer).
    pub(crate) floored: Vec<u32>,
    /// Velocity he's carried along at, whatever his goal, until a tick.
    burst: Vec<Option<(Vec2, u32)>>,
    /// A move or knock his body is showing, for the viewer: the pose, its
    /// first and end ticks, and its direction (see `body`).
    pub(crate) pose: Vec<Option<(Pose, u32, u32, Vec2)>>,
    /// A tackle going down: the carrier, his tackler, and when they land.
    falling: Option<(usize, usize, u32)>,
    pub(crate) slip_until: Vec<u32>,
    pub(crate) tackle_ready: Vec<u32>,
    /// Each defender's duel with the ball carrier, once he's committed.
    pub(crate) duel: Vec<Option<Duel>>,
    /// The ball carrier being held up.
    pub(crate) wrap: Option<Wrap>,
    /// Where the ball first came out, and whether the defense has it now.
    fumble_x: Option<f32>,
    fumble_lost: bool,
    touch_ready: Vec<u32>,
    pub(crate) qb: usize,
    pub(crate) carrier: Option<usize>,
    pub(crate) mesh: Vec2,
    pub(crate) qb_mesh: Vec2,
    pub(crate) aim: Option<Vec2>,
    pub(crate) pocket: Vec2,
    /// He has taken his step up after the drop.
    pub(crate) climbed: bool,
    /// He has left the tackle box and is extending the play (`qb`).
    pub(crate) extending: bool,
    /// The jet sweep's man and the way he's running.
    jet: Option<(usize, f32)>,
    /// The strong side (+1 right), where a roll-out goes.
    roll_side: f32,
    /// Receivers (bits by player index) who have run their scramble drill.
    pub(crate) drilled: u32,
    /// When each receiver may next work to open grass, once his route is run
    /// (tick; 0: he hasn't yet).
    pub(crate) worked: [u32; ON_FIELD],
    pub(crate) progression: Vec<usize>,
    pub(crate) read_index: usize,
    pub(crate) read_since: u32,
    pub(crate) pass: Option<PassInfo>,
    /// The receiver the QB is looking at.
    pub eyes: Option<usize>,
    /// The QB saw a free rusher and went to his hot read.
    pub(crate) hot: bool,
    /// The QB is in his throwing motion: (release tick, target; `None` to
    /// throw it away).
    pub(crate) windup: Option<(u32, Option<usize>)>,
    hands_up: Vec<u32>,
    pub(crate) secure: Option<Secure>,
    /// Ring buffer of offensive (position, velocity) per tick.
    trail: Vec<[(Vec2, Vec2); 11]>,
    trail_head: usize,
    catch_x: Option<f32>,
    intercepted: bool,
    throwaway: bool,
    /// Kick plays: the kick's state.
    pub(crate) kick: Option<KickState>,
    /// A screen's release tick.
    screen_at: Option<u32>,
    /// Who a screen is for, once the line has released.
    pub(crate) screen_man: Option<usize>,
    /// The zone read's unblocked end (and whether he crashes, for tests).
    pub(crate) read_key: Option<(usize, bool)>,
    pub(crate) flea: Option<Flea>,
    /// The defense's pass jobs, kept through a run fake.
    faked: Option<Vec<Job>>,
    /// Someone other than the QB is throwing (the halfback pass): no
    /// pocket work.
    pub(crate) trick_passer: bool,
    /// When the defense sees the halfback pass.
    reveal_at: Option<u32>,
    /// The tick the halfback became the passer.
    pub(crate) trick_from: u32,
}

/// Lines the best wide receivers up on the concept's first wide-receiver
/// reads (see the module header): swaps profiles among the WR slots.
fn feature_receivers(
    profiles: &mut [Profile; ON_FIELD],
    roles: &[Role; 11],
    read: &OffenseRead,
    c: &PassConcept,
) {
    let rank = |r: Role| match r {
        Role::X => Some(0),
        Role::Z => Some(1),
        Role::H => Some(2),
        Role::A => Some(3),
        _ => None,
    };
    let mut wrs: Vec<usize> = (0..11).filter(|&i| rank(roles[i]).is_some()).collect();
    wrs.sort_by_key(|&i| rank(roles[i]));
    let strong = read.strong_index();
    let mut order: Vec<usize> = Vec::new();
    for r in c.progression {
        let slot = match *r {
            Read::Strong(n) => read.sides[strong].get(usize::from(n)).copied(),
            Read::Weak(n) => read.sides[1 - strong].get(usize::from(n)).copied(),
            Read::Back => None,
        };
        if let Some(s) = slot
            && rank(roles[s]).is_some()
            && !order.contains(&s)
        {
            order.push(s);
            if order.len() == FEATURE_READS {
                break;
            }
        }
    }
    for &s in &wrs {
        if !order.contains(&s) {
            order.push(s);
        }
    }
    let ranked: Vec<Profile> = wrs.iter().map(|&i| profiles[i]).collect();
    for (profile, &slot) in ranked.into_iter().zip(&order) {
        profiles[slot] = profile;
    }
}

/// Who runs the jet sweep: the slot receiver, else the flanker.
fn jet_man(roles: &[Role], spots: &[Vec2]) -> Option<usize> {
    let find = |want: Role| (0..11.min(spots.len())).find(|&i| roles[i] == want);
    find(Role::H).or_else(|| find(Role::Z))
}

/// Whether the offense lines up mirrored, strong to its left: mostly to
/// the wide side of the field (`STRONG_TO_FIELD`).
fn strong_left(ball_y: f32, rng: &mut Pcg32) -> bool {
    let field_left = ball_y > crate::units::FIELD_WIDTH / 2.0 + 1.0;
    let field_right = ball_y < crate::units::FIELD_WIDTH / 2.0 - 1.0;
    let to_field = rng.chance(STRONG_TO_FIELD);
    if field_left {
        to_field
    } else if field_right {
        !to_field
    } else {
        rng.chance(0.5)
    }
}

impl Play {
    pub fn new(mut setup: PlaySetup, mut rng: Pcg32) -> Self {
        if let Some(kind) = setup.kick {
            return Self::new_kick(setup, kind, rng);
        }
        let (los_x, ball_y) = (setup.los_x, setup.ball_y);
        let formation = setup.offense.formation();
        let off_roles = formation.roles();
        let mut off_spots = formation.align_side(los_x, ball_y, strong_left(ball_y, &mut rng));
        if let OffensePlay::Run { concept, right } = setup.offense.play
            && RUN_CONCEPTS[concept].carrier == RunCarrier::Jet
            && let Some(man) = jet_man(&off_roles, &off_spots)
        {
            // In motion toward the play as the ball is snapped.
            let side = if right { 1.0 } else { -1.0 };
            let depth = if formation.under_center {
                JET_DEPTH.0
            } else {
                JET_DEPTH.1
            };
            off_spots[man] = Vec2::new(los_x - depth, ball_y - side * JET_WIDE);
        }
        let defense = defense::align(
            &setup.defense,
            &off_roles,
            &off_spots,
            los_x,
            ball_y,
            &mut rng,
        );

        let read = OffenseRead::new(&off_roles, &off_spots, los_x, ball_y);
        if let OffensePlay::Pass { concept } = setup.offense.play {
            let c = &PASS_CONCEPTS[concept];
            if matches!(
                c.trick,
                PassTrick::None | PassTrick::PlayAction | PassTrick::Boot | PassTrick::Rollout
            ) && rng.chance(FEATURE_ALIGN)
            {
                feature_receivers(&mut setup.profiles, &off_roles, &read, c);
            }
        }

        let mut roles = [Role::C; ON_FIELD];
        roles[..11].copy_from_slice(&off_roles);
        roles[11..].copy_from_slice(&defense.roles);
        let mut spots = [Vec2::ZERO; ON_FIELD];
        spots[..11].copy_from_slice(&off_spots);
        spots[11..].copy_from_slice(&defense.spots);
        let qb = off_roles
            .iter()
            .position(|&r| r == Role::Qb)
            .expect("formations have a QB");

        let mut play = Self::blank(setup, roles, &spots, qb, rng);
        play.assign_defense(&defense.jobs);
        play.gaps = run_game::gaps(&play);
        run_game::assign_fits(&mut play);
        play.assign_offense(&read);
        if matches!(
            play.setup.offense.play,
            OffensePlay::Kneel | OffensePlay::Spike
        ) {
            // Nobody contests a kneel or a spike.
            for d in DEFENSE {
                play.job[d] = Job::Idle;
            }
        }
        play.build_diagram();
        play
    }

    fn new_kick(setup: PlaySetup, kind: KickKind, rng: Pcg32) -> Self {
        let roles = kicking::roles(kind);
        let spots = kicking::spots(kind, setup.los_x, setup.ball_y);
        let mut play = Self::blank(setup, roles, &spots, 11, rng);
        kicking::assign(&mut play, kind);
        play.build_diagram();
        play
    }

    /// Players lined up at `spots`, nobody with a job yet. `qb` is the
    /// passer (on a kick play, the kicker).
    fn blank(
        setup: PlaySetup,
        roles: [Role; ON_FIELD],
        spots: &[Vec2; ON_FIELD],
        qb: usize,
        rng: Pcg32,
    ) -> Self {
        let (los_x, ball_y) = (setup.los_x, setup.ball_y);
        let mut players = Players::default();
        for i in 0..ON_FIELD {
            players.push(roles[i].position(), setup.profiles[i], spots[i]);
        }
        let mut start = [(Vec2::ZERO, Vec2::ZERO); 11];
        for (k, slot) in start.iter_mut().enumerate() {
            *slot = (spots[k], Vec2::ZERO);
        }
        Self {
            tick: 0,
            phase: Phase::PreSnap,
            roles,
            players,
            ball: Ball::held_at(Vec3::new(los_x, ball_y, REST_HEIGHT)),
            holder: None,
            events: Vec::new(),
            impacts: Vec::new(),
            result: None,
            diagram: Diagram::default(),
            rng,
            job: vec![Job::Idle; ON_FIELD],
            pending: vec![None; ON_FIELD],
            engaged: vec![None; ON_FIELD],
            contest: vec![None; ON_FIELD],
            slide: vec![None; ON_FIELD],
            broken: vec![None; ON_FIELD],
            gaps: [0.0; 8],
            fit: vec![None; ON_FIELD],
            scheme: None,
            toss: None,
            carrier_start: 0,
            vision_noise: [0.0; 17],
            scramble: false,
            tucked: false,
            pressure_at: None,
            rush_engaged: 0,
            rush_won: 0,
            past_block: 0,
            rushers: 0,
            top_rusher: None,
            sent: 0,
            coverers: 0,
            doubled: 0,
            run_engaged: 0,
            run_shed: 0,
            contact_x: None,
            stun_until: vec![0; ON_FIELD],
            floored: vec![0; ON_FIELD],
            burst: vec![None; ON_FIELD],
            pose: vec![None; ON_FIELD],
            falling: None,
            slip_until: vec![0; ON_FIELD],
            tackle_ready: vec![0; ON_FIELD],
            duel: vec![None; ON_FIELD],
            wrap: None,
            fumble_x: None,
            fumble_lost: false,
            touch_ready: vec![0; ON_FIELD],
            qb,
            carrier: None,
            mesh: Vec2::ZERO,
            qb_mesh: Vec2::ZERO,
            aim: None,
            pocket: spots[qb],
            climbed: false,
            extending: false,
            jet: None,
            roll_side: 1.0,
            drilled: 0,
            worked: [0; ON_FIELD],
            progression: Vec::new(),
            read_index: 0,
            read_since: 0,
            pass: None,
            eyes: None,
            hot: false,
            windup: None,
            hands_up: vec![0; ON_FIELD],
            secure: None,
            trail: vec![start; TRAIL_TICKS],
            trail_head: 0,
            catch_x: None,
            intercepted: false,
            throwaway: false,
            kick: None,
            screen_at: None,
            screen_man: None,
            contain: 0,
            extending_at: None,
            gives_up: None,
            slid: None,
            read_key: None,
            flea: None,
            faked: None,
            trick_passer: false,
            reveal_at: None,
            trick_from: 0,
            setup,
        }
    }

    pub fn is_pass(&self) -> bool {
        self.setup.offense.is_pass()
    }

    pub(crate) fn trick(&self) -> PassTrick {
        match self.setup.offense.play {
            OffensePlay::Pass { concept } => PASS_CONCEPTS[concept].trick,
            _ => PassTrick::None,
        }
    }

    /// The passer (or the QB on a run).
    pub fn passer(&self) -> usize {
        self.qb
    }

    /// Whether defender `d` rushed the passer at the snap, and whether two
    /// men blocked him at some point.
    pub fn rushed(&self, d: usize) -> bool {
        self.rushers & (1 << d) != 0
    }

    /// Whether a blocker has hold of defender `d` right now.
    pub fn is_blocked(&self, d: usize) -> bool {
        self.engaged[d].is_some()
    }

    pub fn was_doubled(&self, d: usize) -> bool {
        self.doubled & (1 << d) != 0
    }

    /// Whether a back is blocking (stayed in, or picked up a rusher).
    pub fn back_blocking(&self) -> bool {
        OFFENSE
            .filter(|&i| self.roles[i].is_back())
            .any(|i| matches!(self.job[i], Job::Block { .. }))
    }

    pub fn is_over(&self) -> bool {
        self.phase == Phase::Dead
    }

    /// Advances one tick. The first call snaps the ball.
    pub fn step(&mut self) {
        if self.phase == Phase::PreSnap {
            self.snap();
        }
        self.tick += 1;
        if self.phase != Phase::Dead && (self.tick - 1).is_multiple_of(DECISION_INTERVAL) {
            agents::think(self);
        }
        self.apply_scales();
        for i in 0..ON_FIELD {
            let locked = match self.burst[i] {
                Some((v, until)) if self.tick <= until => {
                    self.players.vel[i] = v;
                    true
                }
                _ => {
                    self.burst[i] = None;
                    false
                }
            };
            self.players.locked[i] = locked;
        }
        self.players.step(DT);
        collide::resolve(&mut self.players, self.holder);
        self.record_trail();
        let prev_ball = self.ball.pos;
        match self.holder {
            Some(h) => self.ball.pos = self.carry_point(h),
            None => self.ball.step(DT, &mut self.rng),
        }
        if self.phase != Phase::Dead {
            self.interact(prev_ball);
        }
    }

    /// Runs the play to the whistle and returns its result.
    pub fn run(&mut self) -> &PlayResult {
        while self.result.is_none() {
            self.step();
        }
        self.result.as_ref().expect("loop ends on a result")
    }

    pub(crate) fn los_x(&self) -> f32 {
        self.setup.los_x
    }

    pub(crate) fn ball_y(&self) -> f32 {
        self.setup.ball_y
    }

    pub(crate) fn schedule(&mut self, i: usize, delay: (f32, f32), job: Job) {
        let at = self.tick + seconds_to_ticks(self.rng.range(delay.0, delay.1));
        self.pending[i] = Some((at, job));
    }

    pub(crate) fn event(&mut self, kind: EventKind) {
        self.events.push(Event {
            tick: self.tick,
            kind,
        });
    }

    // ---- Setup ----

    fn assign_defense(&mut self, jobs: &[Assignment; 11]) {
        for (k, job) in jobs.iter().enumerate() {
            let i = 11 + k;
            let me = self.players.pos[i];
            self.job[i] = match *job {
                Assignment::Rush => {
                    let dy = me.y - self.ball_y();
                    let lane = if dy.abs() < 1.5 {
                        if self.rng.chance(0.5) { 1.0 } else { -1.0 }
                    } else {
                        side_sign(dy)
                    };
                    Job::Rush {
                        lane,
                        edge: self.outside_tackles(me.y),
                        via: None,
                    }
                }
                Assignment::Man(r) => Job::Man {
                    man: r,
                    cushion: (me.x - self.players.pos[r].x).max(1.0),
                    snap_x: self.players.pos[r].x,
                },
                Assignment::Zone(z) => Job::Zone(z),
            };
        }
        self.watch_quarterback();
        self.stunt();
    }

    /// Hands out the call's contain or spy (`QbWatch`). The spy is somebody
    /// the coverage can spare: a linebacker (or defensive back) sent on the
    /// rush, else whoever has the middle, else the hook zone nearest the
    /// ball. With nobody to spare, the ends contain instead.
    fn watch_quarterback(&mut self) {
        let mut watch = self.setup.defense.watch;
        if watch == QbWatch::Spy {
            let off = |d: usize| (self.players.pos[d].y - self.ball_y()).abs();
            let spare = DEFENSE
                .filter_map(|d| {
                    let rank = match &self.job[d] {
                        Job::Rush { .. } if !self.roles[d].is_d_line() => 0,
                        Job::Zone(z) if z.kind == ZoneKind::Middle => 1,
                        Job::Zone(z) if z.kind == ZoneKind::Hook => 2,
                        _ => return None,
                    };
                    Some((rank, off(d), d))
                })
                .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
            match spare {
                Some((_, _, d)) => self.job[d] = Job::Spy,
                None => watch = QbWatch::Contain,
            }
        }
        if watch == QbWatch::Contain {
            for side in [-1.0, 1.0] {
                let edge = DEFENSE
                    .filter(|&d| matches!(self.job[d], Job::Rush { .. }))
                    .map(|d| ((self.players.pos[d].y - self.ball_y()) * side, d))
                    .filter(|(out, _)| *out > 0.0)
                    .max_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, d)) = edge {
                    self.contain |= 1 << d;
                    if let Job::Rush { lane, .. } = &mut self.job[d] {
                        *lane = side;
                    }
                }
            }
        }
    }

    /// Sometimes an end and tackle on one side trade lanes: the tackle
    /// crashes outside into the offensive tackle, the end loops inside
    /// behind him.
    fn stunt(&mut self) {
        let line: Vec<usize> = DEFENSE
            .filter(|&d| self.roles[d].is_d_line() && matches!(self.job[d], Job::Rush { .. }))
            .collect();
        if line.len() != 4 || self.contain != 0 || !self.is_pass() || !self.rng.chance(STUNT) {
            return;
        }
        let (end, tackle, out) = if self.rng.chance(0.5) {
            (Role::DeL, Role::DtL, -1.0)
        } else {
            (Role::DeR, Role::DtR, 1.0)
        };
        let find = |r: Role| line.iter().copied().find(|&d| self.roles[d] == r);
        let (Some(e), Some(t)) = (find(end), find(tackle)) else {
            return;
        };
        let inside = Vec2::new(self.los_x() - 1.0, self.players.pos[t].y - out * 0.8);
        self.job[t] = Job::Rush {
            lane: out,
            edge: true,
            via: None,
        };
        self.job[e] = Job::Rush {
            lane: -out,
            edge: false,
            via: Some((inside, seconds_to_ticks(LOOP_TIME))),
        };
    }

    /// Whether a defender at `y` is lined up outside the offensive tackles.
    pub(crate) fn outside_tackles(&self, y: f32) -> bool {
        let wide = OFFENSE
            .filter(|&o| self.roles[o].is_lineman())
            .map(|o| (self.players.pos[o].y - self.ball_y()).abs())
            .fold(0.0, f32::max);
        (y - self.ball_y()).abs() > wide + 0.3
    }

    fn assign_offense(&mut self, read: &OffenseRead) {
        let (los, ball_y) = (self.los_x(), self.ball_y());
        let under_center = self.setup.offense.formation().under_center;
        self.job[self.qb] = Job::Qb;
        match self.setup.offense.play {
            OffensePlay::Pass { concept } => {
                let c = &PASS_CONCEPTS[concept];
                let strong = read.strong_index();
                self.roll_side = read.strong;
                let rb = OFFENSE
                    .clone()
                    .find(|&i| self.roles[i] == Role::Rb)
                    .expect("formations have an RB");
                if c.trick == PassTrick::HalfbackPass {
                    // A toss sweep, blocked as one; the routes go on top.
                    let sweep = RUN_CONCEPTS
                        .iter()
                        .find(|r| r.scheme == RunScheme::Sweep)
                        .expect("the playbook has a sweep");
                    // To the back's side, so he gets wide.
                    let qb_y = self.players.pos[self.qb].y;
                    let dy = self.players.pos[rb].y - qb_y;
                    let side = if dy.abs() > 0.5 {
                        side_sign(dy)
                    } else {
                        read.strong
                    };
                    self.setup_run(sweep, side, rb, under_center);
                    self.pocket = self.qb_mesh;
                }
                let mut split_out = Vec::new();
                for (side, list) in read.sides.iter().enumerate() {
                    let routes = if side == strong { &c.strong } else { &c.weak };
                    let outside = if side == 1 { 1.0 } else { -1.0 };
                    for (n, &r) in list.iter().enumerate() {
                        let mut kind = routes.get(n).copied().unwrap_or(RouteKind::Hitch);
                        // Kept in to block, but split out where there's
                        // nobody to block: he runs a route instead.
                        if kind == RouteKind::Block && !self.on_the_line(r) {
                            kind = SPLIT_OUT[(n - 1).min(SPLIT_OUT.len() - 1)];
                            split_out.push(r);
                        }
                        self.give_route(r, kind, outside);
                    }
                }
                let edge = self.worst_edge();
                if c.trick != PassTrick::HalfbackPass {
                    let stay_in = c.back == RouteKind::Check && {
                        let front = DEFENSE
                            .filter(|&d| {
                                let at = self.players.pos[d];
                                at.x - los < ON_THE_LINE && (at.y - ball_y).abs() < BOX_WIDTH
                            })
                            .count();
                        front >= STAY_IN_FRONT || {
                            let odds = if c.depth() >= MAX_PROTECT_DEPTH {
                                STAY_IN_DEEP
                            } else {
                                STAY_IN
                            };
                            let help = edge.map_or(0.0, |(_, x)| EDGE_HELP * (x - EDGE_FINE));
                            self.rng.chance(odds + help.max(0.0))
                        }
                    };
                    for (n, &b) in read.backs.iter().enumerate() {
                        let kind = if n == 0 && !stay_in {
                            c.back
                        } else {
                            RouteKind::Block
                        };
                        let dy = self.players.pos[b].y - ball_y;
                        let outside = if dy.abs() > 0.5 {
                            side_sign(dy)
                        } else {
                            -read.strong
                        };
                        self.give_route(b, kind, outside);
                    }
                    for i in OFFENSE.filter(|&i| self.roles[i].is_lineman()) {
                        self.job[i] = Job::Block {
                            kind: BlockKind::Pass,
                            target: None,
                            anchor: self.players.pos[i] + Vec2::new(-1.5, 0.0),
                        };
                    }
                    let depth = if under_center {
                        c.drop
                    } else {
                        c.drop.max(6.0)
                    };
                    self.pocket = Vec2::new(los - depth, ball_y);
                    if c.trick == PassTrick::Rollout {
                        self.roll_out();
                    }
                }
                if matches!(
                    c.trick,
                    PassTrick::FleaFlicker | PassTrick::PlayAction | PassTrick::Boot
                ) {
                    // The handoff first: the back meets the QB as on an
                    // inside run, then runs at the line.
                    let qb_spot = self.players.pos[self.qb];
                    let mut rb_side = side_sign(self.players.pos[rb].y - qb_spot.y + 1e-3);
                    if c.trick == PassTrick::Boot && under_center {
                        // Away from where he'll roll.
                        rb_side = -read.strong;
                    }
                    if under_center {
                        self.mesh = Vec2::new(los - 4.2, ball_y + rb_side * 0.9);
                        self.qb_mesh = Vec2::new(los - 3.6, ball_y + rb_side * 0.25);
                    } else {
                        self.mesh = qb_spot + Vec2::new(0.7, rb_side * 0.7);
                        self.qb_mesh = qb_spot;
                    }
                    self.aim = Some(Vec2::new(los + 1.0, ball_y + rb_side));
                    self.carrier = Some(rb);
                    self.job[rb] = Job::Carrier;
                    self.flea = Some(Flea::Mesh);
                }
                self.progression = c
                    .progression
                    .iter()
                    .filter_map(|read_spec| {
                        use crate::playbook::Read;
                        match *read_spec {
                            Read::Strong(n) => read.sides[strong].get(usize::from(n)).copied(),
                            Read::Weak(n) => read.sides[1 - strong].get(usize::from(n)).copied(),
                            Read::Back => read.backs.first().copied(),
                        }
                    })
                    .filter(|&r| matches!(self.job[r], Job::Route { .. }))
                    .chain(split_out)
                    .collect();
                if c.trick == PassTrick::None
                    && let Some((d, x)) = edge
                    && x >= EDGE_TE
                    && self.rng.chance(EDGE_TE_ODDS)
                {
                    let (at, ball) = (self.players.pos[d].y, self.ball_y());
                    let te = OFFENSE
                        .filter(|&o| self.roles[o].is_tight_end())
                        .find(|&o| {
                            let y = self.players.pos[o].y;
                            (y - at).abs() < 3.0
                                && (y - ball) * (at - ball) > 0.0
                                && matches!(self.job[o], Job::Route { .. })
                                && !self.progression.iter().take(FEATURE_READS).any(|&r| r == o)
                        });
                    if let Some(te) = te {
                        self.give_route(te, RouteKind::Block, 1.0);
                        self.progression.retain(|&r| r != te);
                    }
                }
                if c.trick != PassTrick::HalfbackPass {
                    let blockers: Vec<usize> = OFFENSE
                        .filter(|&i| {
                            matches!(
                                self.job[i],
                                Job::Block {
                                    kind: BlockKind::Pass,
                                    ..
                                }
                            )
                        })
                        .collect();
                    let rushers: Vec<usize> = DEFENSE
                        .filter(|&d| matches!(self.job[d], Job::Rush { .. }))
                        .collect();
                    self.match_blocks(&blockers, &rushers, |_, _| 0.0);
                    self.slide_protection(&blockers, &rushers);
                }
                if c.trick == PassTrick::Screen {
                    self.clear_for_tunnel();
                    self.screen_at = Some(seconds_to_ticks(c.read_at - SCREEN_LEAD));
                }
            }
            OffensePlay::Kneel | OffensePlay::Spike => {
                for i in OFFENSE.filter(|&i| self.roles[i].is_lineman()) {
                    self.job[i] = Job::Block {
                        kind: BlockKind::Pass,
                        target: None,
                        anchor: self.players.pos[i],
                    };
                }
                let at = self.players.pos[self.qb];
                self.qb_mesh = at + Vec2::new(-1.0, 0.0);
            }
            OffensePlay::Run { concept, right } => {
                let side = if right { 1.0 } else { -1.0 };
                let c = &RUN_CONCEPTS[concept];
                let rb = OFFENSE
                    .clone()
                    .find(|&i| self.roles[i] == Role::Rb)
                    .expect("formations have an RB");
                let carrier = match c.carrier {
                    RunCarrier::Qb | RunCarrier::Sneak => self.qb,
                    RunCarrier::Jet => jet_man(&self.roles, &self.players.pos).unwrap_or(rb),
                    RunCarrier::Fullback => OFFENSE
                        .clone()
                        .find(|&i| matches!(self.roles[i], Role::Fb | Role::Rb2))
                        .unwrap_or(rb),
                    RunCarrier::Back | RunCarrier::Read => rb,
                };
                self.setup_run(c, side, carrier, under_center);
                if c.carrier == RunCarrier::Jet && carrier != rb {
                    // The QB holds the ball out where he runs by.
                    let qb_spot = self.players.pos[self.qb];
                    let back = if under_center { -JET_STEP } else { 0.0 };
                    self.qb_mesh = qb_spot + Vec2::new(back, 0.0);
                    self.mesh = Vec2::new(self.players.pos[carrier].x, qb_spot.y);
                    self.carrier_start = 0;
                    self.jet = Some((carrier, side));
                }
                if c.carrier.is_qb() {
                    let go = if c.scheme == RunScheme::Draw {
                        QB_DRAW_GO
                    } else if c.carrier == RunCarrier::Sneak {
                        self.qb_mesh = self.players.pos[self.qb];
                        QB_SNEAK_GO
                    } else {
                        // A step toward the play while the pullers go.
                        self.qb_mesh = self.players.pos[self.qb] + Vec2::new(0.0, side * 0.5);
                        QB_POWER_GO
                    };
                    self.carrier_start = seconds_to_ticks(go);
                }
                if c.carrier == RunCarrier::Read {
                    self.set_read(side);
                }
            }
        }
    }

    /// A tunnel screen's nearest teammate takes the defender over the man
    /// it's for, who comes back inside past the block.
    fn clear_for_tunnel(&mut self) {
        let Some(man) = OFFENSE.clone().find(|&o| {
            matches!(&self.job[o], Job::Route { route, .. } if route.kind == RouteKind::Tunnel)
        }) else {
            return;
        };
        let at = self.players.pos[man];
        let nearest = |a: &usize, b: &usize| {
            let d = |i: usize| self.players.pos[i].distance(at);
            d(*a).total_cmp(&d(*b))
        };
        let mate = OFFENSE
            .filter(|&o| {
                matches!(
                    self.job[o],
                    Job::Block {
                        kind: BlockKind::Run,
                        ..
                    }
                )
            })
            .min_by(nearest);
        let over = DEFENSE.min_by(nearest);
        if let Some(mate) = mate
            && let Job::Block { target, .. } = &mut self.job[mate]
        {
            *target = over;
        }
    }

    /// A run's mesh, aiming point and blocking: `concept` to `side` (+1
    /// right) with `carrier` running it.
    fn setup_run(&mut self, c: &RunConcept, side: f32, carrier: usize, under_center: bool) {
        let (los, ball_y) = (self.los_x(), self.ball_y());
        let gap_y = self.gaps[run_game::gap_index(c.gap, side)];
        let wide = run_game::is_wide(c);
        let aim = if wide {
            Vec2::new(los, gap_y + side * run_game::WIDE_AIM)
        } else {
            Vec2::new(los + 1.0, gap_y)
        };
        let qb_spot = self.players.pos[self.qb];
        let rb_side = side_sign(self.players.pos[carrier].y - qb_spot.y + 1e-3);
        if c.scheme == RunScheme::Draw {
            // The QB shows pass; the back takes it late beside him.
            let drop = if under_center {
                los - 4.0
            } else {
                qb_spot.x - 0.5
            };
            self.qb_mesh = Vec2::new(drop, ball_y);
            self.mesh = self.qb_mesh + Vec2::new(0.6, rb_side * 0.7);
        } else if under_center {
            let (rb, qb) = if wide {
                (run_game::WIDE_MESH, run_game::WIDE_QB)
            } else {
                (0.9, 0.25)
            };
            self.mesh = Vec2::new(los - 4.2, ball_y + side * rb);
            self.qb_mesh = Vec2::new(los - 3.6, ball_y + side * qb);
        } else {
            // The back takes the ball at the QB's hip on his own side, then
            // cuts to the aiming point.
            self.mesh = qb_spot + Vec2::new(0.7, rb_side * 0.7);
            self.qb_mesh = qb_spot;
        }
        if c.scheme == RunScheme::Sweep {
            // A toss: the back runs flat for the sideline and the
            // QB reverse-pivots (or turns, from the gun) and pitches.
            let rb = self.players.pos[carrier];
            self.mesh = Vec2::new(rb.x.min(los - 4.0) + 1.0, ball_y + side * TOSS_WIDTH);
            self.qb_mesh = if under_center {
                qb_spot + Vec2::new(-0.8, side * 0.5)
            } else {
                qb_spot
            };
            self.toss = Some(Toss::Pending);
        }
        self.aim = Some(aim);
        self.carrier = Some(carrier);
        self.scheme = Some(c.scheme);
        self.carrier_start = seconds_to_ticks(run_game::carrier_delay(c.scheme));
        self.job[carrier] = Job::Carrier;
        run_game::assign(self, c, side, carrier);
    }

    /// The zone read's key: the back-side end man, left unblocked, who
    /// crashes the mesh or sits on the edge.
    fn set_read(&mut self, side: f32) {
        let key = DEFENSE
            .filter(|&d| self.players.position[d] == Position::Dl)
            .max_by(|&a, &b| {
                (-side * self.players.pos[a].y).total_cmp(&(-side * self.players.pos[b].y))
            });
        let Some(key) = key else {
            return;
        };
        for o in OFFENSE {
            if let Job::Block { target, .. } = &mut self.job[o]
                && *target == Some(key)
            {
                *target = None;
            }
        }
        let crash = self.rng.chance(READ_CRASH_ODDS);
        self.fit[key] = Some(if crash {
            // He squeezes down inside on the back.
            (run_game::gap_index(Gap::B, -side), false)
        } else {
            // He sits: contain from the outside gap.
            (run_game::gap_index(Gap::D, -side), true)
        });
        self.read_key = Some((key, crash));
    }

    /// Whether a blocker may take `d`: not the zone read's key before the read.
    pub(crate) fn blockable(&self, d: usize) -> bool {
        self.read_key.is_none_or(|(k, _)| k != d)
    }

    fn give_route(&mut self, r: usize, kind: RouteKind, outside: f32) {
        let start = self.players.pos[r];
        self.job[r] = if kind == RouteKind::Block {
            Job::Block {
                kind: BlockKind::Pass,
                target: None,
                anchor: start + Vec2::new(-0.5, 0.0),
            }
        } else if kind == RouteKind::Stalk {
            Job::Block {
                kind: BlockKind::Run,
                target: None,
                anchor: start,
            }
        } else {
            Job::Route {
                route: Route::build(kind, start, outside, self.los_x()),
                next: 0,
                start: seconds_to_ticks(kind.release_delay()),
            }
        };
    }

    /// Whether receiver `r` is lined up beside the line, close enough to
    /// block a rusher.
    fn on_the_line(&self, r: usize) -> bool {
        let at = self.players.pos[r].y;
        OFFENSE
            .filter(|&o| self.roles[o].is_lineman())
            .any(|o| (self.players.pos[o].y - at).abs() < BESIDE)
    }

    /// The end with the most on the tackle across from him, and how much
    /// (his best rush skill less the tackle's pass blocking).
    fn worst_edge(&self) -> Option<(usize, f32)> {
        DEFENSE
            .filter(|&d| self.roles[d].is_d_line() && matches!(self.job[d], Job::Rush { .. }))
            .filter(|&d| self.outside_tackles(self.players.pos[d].y))
            .filter_map(|d| {
                let at = self.players.pos[d];
                let tackle = OFFENSE
                    .filter(|&o| self.roles[o].is_lineman())
                    .min_by(|&a, &b| {
                        let far = |o: usize| self.players.pos[o].distance(at);
                        far(a).total_cmp(&far(b))
                    })?;
                let sk = &self.players.skills[d];
                let edge = sk.power.max(sk.finesse) - self.players.skills[tackle].pass_block;
                Some((d, edge))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Sends each free pass blocker to help on the most dangerous rusher
    /// near him (`SLIDE_RANGE`, `SLIDE_COST`).
    fn slide_protection(&mut self, blockers: &[usize], rushers: &[usize]) {
        let blocked_by = |d: usize| {
            blockers
                .iter()
                .copied()
                .find(|&b| matches!(self.job[b], Job::Block { target: Some(t), .. } if t == d))
        };
        let threat: Vec<(usize, f32)> = rushers
            .iter()
            .map(|&d| {
                let sk = &self.players.skills[d];
                let held = blocked_by(d).map_or(0.0, |b| self.players.skills[b].pass_block);
                (d, sk.power.max(sk.finesse) - held)
            })
            .collect();
        for &b in blockers {
            if !matches!(self.job[b], Job::Block { target: None, .. }) {
                continue;
            }
            let y = self.players.pos[b].y;
            let (range, cost) = if self.roles[b].is_back() {
                (BACK_RANGE, BACK_COST)
            } else {
                (SLIDE_RANGE, SLIDE_COST)
            };
            let seen: Vec<(usize, f32)> = threat
                .iter()
                .map(|&(d, t)| (d, t + self.rng.range(0.0, SLIDE_NOISE)))
                .collect();
            self.slide[b] = seen
                .into_iter()
                .filter(|&(d, _)| (self.players.pos[d].y - y).abs() <= range)
                .map(|(d, t)| (d, t - cost * (self.players.pos[d].y - y).abs()))
                .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
                .map(|(d, _)| d);
        }
    }

    /// Pairs blockers with defenders, closest (plus `penalty`) first, one each.
    pub(crate) fn match_blocks(
        &mut self,
        blockers: &[usize],
        defenders: &[usize],
        penalty: impl Fn(&Self, (usize, usize)) -> f32,
    ) {
        let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
        for &b in blockers {
            for &d in defenders {
                let cost =
                    self.players.pos[b].distance(self.players.pos[d]) + penalty(self, (b, d));
                pairs.push((cost, b, d));
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut b_used, mut d_used) = ([false; ON_FIELD], [false; ON_FIELD]);
        for (_, b, d) in pairs {
            if b_used[b] || d_used[d] {
                continue;
            }
            b_used[b] = true;
            d_used[d] = true;
            if let Job::Block { target, .. } = &mut self.job[b] {
                *target = Some(d);
            }
        }
    }

    fn build_diagram(&mut self) {
        let mut d = Diagram::default();
        for (i, job) in self.job.iter().enumerate() {
            let p = i as u8;
            match job {
                Job::Route { route, .. } => d.routes.push(RouteLine {
                    player: p,
                    kind: route.kind.label(),
                    points: core::iter::once(route.start)
                        .chain(route.points.iter().copied())
                        .collect(),
                }),
                Job::Zone(z) => d.zones.push(ZoneMark {
                    player: p,
                    kind: z.kind,
                    spot: z.spot,
                    radius: z.radius,
                }),
                Job::Man { man, .. } => d.man.push([p, *man as u8]),
                Job::Rush { .. } => d.rushers.push(p),
                Job::Block {
                    target: Some(t), ..
                } => d.blocks.push([p, *t as u8]),
                _ => {}
            }
        }
        d.run = match (self.carrier, self.aim) {
            (Some(c), Some(aim)) => Some(RunLine {
                carrier: c as u8,
                mesh: self.mesh,
                aim,
            }),
            _ => None,
        };
        self.diagram = d;
    }

    // ---- Per tick ----

    fn snap(&mut self) {
        if self.kick.is_some() {
            kicking::snap(self);
            return;
        }
        self.event(EventKind::Snap);
        if let Some((man, side)) = self.jet {
            // He's already running when the ball is snapped.
            self.players.vel[man] = Vec2::new(0.0, side * JET_SPEED);
        }
        coverage::press(self);
        self.sent = DEFENSE
            .filter(|&d| matches!(self.job[d], Job::Rush { .. }))
            .count() as u8;
        self.coverers = DEFENSE
            .filter(|&d| matches!(self.job[d], Job::Man { .. } | Job::Zone(_)))
            .fold(0, |bits, d| bits | 1 << d);
        if self.is_pass() {
            self.count_rushers();
        }
        if !self.is_pass() && self.scheme != Some(RunScheme::Draw) {
            run_game::read_run(self, true);
        } else if matches!(
            self.trick(),
            PassTrick::HalfbackPass | PassTrick::PlayAction | PassTrick::Boot
        ) {
            self.fake_run();
        }
        if self.setup.offense.formation().under_center {
            self.holder = Some(self.qb);
            self.phase = Phase::Backfield;
            return;
        }
        let from = Vec3::new(self.los_x() - LINE_DEPTH * 0.5, self.ball_y(), 0.35);
        let to = (self.players.pos[self.qb] + Vec2::new(0.3, 0.0)).extend(1.3);
        let ticks = seconds_to_ticks((to - from).length() / SNAP_SPEED).max(1);
        self.ball.pos = from;
        self.ball
            .launch(launch_velocity(from, to, ticks as f32 * DT));
        self.phase = Phase::Snap { arrive: ticks };
    }

    fn apply_scales(&mut self) {
        for i in 0..ON_FIELD {
            let (speed, accel) = if let Some(scale) = duel::wrap_scale(self, i) {
                (scale, 1.0)
            } else if self.tick < self.floored[i] {
                // On the ground: he slides to a stop, he doesn't run.
                (0.0, FLOORED_STOP)
            } else if self.tick < self.stun_until[i] {
                (0.6, 0.35)
            } else if self.engaged[i].is_some() {
                trench::scales(self, i)
            } else {
                (1.0, 1.0)
            };
            self.players.speed_scale[i] = speed;
            self.players.accel_scale[i] = accel;
        }
    }

    fn record_trail(&mut self) {
        self.trail_head = (self.trail_head + 1) % TRAIL_TICKS;
        let row = &mut self.trail[self.trail_head];
        for (k, slot) in row.iter_mut().enumerate() {
            *slot = (self.players.pos[k], self.players.vel[k]);
        }
    }

    /// Where offensive player `r` was, and how he was moving, `seconds` ago.
    pub(crate) fn lagged(&self, r: usize, seconds: f32) -> (Vec2, Vec2) {
        let back = ((seconds / DT).round() as usize).min(TRAIL_TICKS - 1);
        self.trail[(self.trail_head + TRAIL_TICKS - back) % TRAIL_TICKS][r]
    }

    /// Whether player `i` is watching the ball in the air.
    pub fn tracking(&self, i: usize) -> bool {
        matches!(self.job[i], Job::PlayBall) || self.tick < self.hands_up[i]
    }

    fn carry_point(&self, h: usize) -> Vec3 {
        let facing = self.players.vel[h].normalized_or_zero();
        let height = if self.phase == Phase::Backfield && h == self.qb {
            1.5
        } else {
            1.1
        };
        (self.players.pos[h] + facing * 0.3).extend(height)
    }

    fn interact(&mut self, prev_ball: Vec3) {
        if let Some((h, d, until)) = self.falling {
            if self.holder == Some(h) {
                if self.tick >= until {
                    self.falling = None;
                    self.down(h, d);
                }
                return;
            }
            // He got rid of it as he went down: the two land, and the play
            // goes on without them.
            self.falling = None;
        }
        match self.phase {
            Phase::Snap { arrive } if self.tick >= arrive => {
                self.holder = Some(self.qb);
                self.phase = Phase::Backfield;
            }
            Phase::Backfield
                if matches!(
                    self.setup.offense.play,
                    OffensePlay::Kneel | OffensePlay::Spike
                ) =>
            {
                self.kneel_or_spike();
            }
            Phase::Backfield => {
                if self.reveal_at.is_some_and(|at| self.tick >= at) {
                    self.reveal_at = None;
                    self.reveal_pass();
                }
                if let Some(f) = self.flea {
                    self.flea_tick(f);
                } else if let (Some(_), Some(c)) = (self.toss, self.carrier) {
                    self.toss_tick(c);
                } else if let (false, Some(c)) = (self.is_pass(), self.carrier) {
                    let close =
                        self.players.pos[c].distance(self.players.pos[self.qb]) < HANDOFF_RANGE;
                    if c == self.qb {
                        // A designed QB run: he takes off when it's time.
                        if self.holder == Some(c) && self.tick >= self.carrier_start {
                            self.run_is_on();
                        }
                    } else if close
                        && self.tick >= 6
                        && (self.read_key.is_none() || self.tick >= seconds_to_ticks(READ_RIDE))
                    {
                        match self.read_key.take() {
                            Some((key, _)) if self.qb_keeps(key, c) => self.keep_on_read(c),
                            _ => self.handoff(c),
                        }
                    } else if self.tick >= seconds_to_ticks(3.0) {
                        // The back never got there: the QB keeps it.
                        self.phase = Phase::Run;
                    }
                }
                if let Some(h) = self.holder {
                    self.check_boundaries(h);
                    if self.phase != Phase::Dead {
                        self.check_tackles(h);
                    }
                }
                // A QB going down sees no more pressure; a throw already in
                // its motion still comes out as he's hit (and the play goes
                // on, see the top of this function).
                let going_down = self.falling.is_some();
                if self.phase == Phase::Backfield && self.holder == Some(self.qb) && !going_down {
                    self.check_pressure();
                    if self.scramble && self.players.pos[self.qb].x > self.los_x() {
                        self.cross_line();
                    }
                }
                if self.phase == Phase::Backfield
                    && let Some((at, target)) = self.windup
                    && self.tick >= at
                {
                    self.windup = None;
                    match target.and_then(|r| qb::plan_for(self, r)) {
                        Some(plan) => self.throw(plan),
                        None => self.throw_away(),
                    }
                }
            }
            Phase::Air => {
                self.check_touch(prev_ball);
                if self.phase == Phase::Air {
                    if self.ball.state == BallState::Loose {
                        self.arrive();
                        self.event(EventKind::Incomplete);
                        self.finish(Outcome::Incomplete, Vec2::new(self.los_x(), self.ball_y()));
                    } else {
                        self.jumps();
                    }
                }
            }
            Phase::Loose => self.check_recovery(),
            Phase::Kick => kicking::tick(self, prev_ball),
            Phase::Run => {
                if self.secure.is_some() {
                    self.securing();
                }
                if let (Phase::Run, Some(h)) = (self.phase, self.holder) {
                    // A catch in the air is judged where he comes down.
                    if self.secure.is_none() || !self.players.airborne(h) {
                        self.check_boundaries(h);
                    }
                    if self.phase != Phase::Dead {
                        self.check_tackles(h);
                    }
                }
            }
            _ => {}
        }
        if self.phase != Phase::Dead {
            self.update_engagements();
            if self.tick as f32 * DT >= MAX_PLAY_SECONDS {
                self.event(EventKind::Whistle);
                let spot = self
                    .holder
                    .map_or(Vec2::new(self.los_x(), self.ball_y()), |h| {
                        self.players.pos[h]
                    });
                self.finish(Outcome::Whistle, spot);
            }
        }
    }

    fn kneel_or_spike(&mut self) {
        let qb = self.qb;
        let at = self.players.pos[qb];
        if self.setup.offense.play == OffensePlay::Kneel {
            if self.tick >= seconds_to_ticks(KNEEL_TIME) {
                self.event(EventKind::Kneel);
                self.floor(qb, 1.0);
                self.finish(Outcome::Downed, at);
            }
        } else if self.tick >= seconds_to_ticks(SPIKE_TIME) {
            self.event(EventKind::Spike);
            self.holder = None;
            self.ball.pos = at.extend(1.0);
            self.ball.launch(Vec3::new(0.0, 0.0, -6.0));
            self.finish(Outcome::Incomplete, Vec2::new(self.los_x(), self.ball_y()));
        }
    }

    /// The toss sweep's pitch: thrown when it's time, gathered when it gets
    /// to the back's hands, loose if it hits the ground first.
    fn toss_tick(&mut self, c: usize) {
        match self.toss {
            Some(Toss::Pending)
                if self.holder == Some(self.qb) && self.tick >= seconds_to_ticks(TOSS_TIME) =>
            {
                self.pitch(c);
            }
            Some(Toss::InFlight(at)) => {
                let ball = self.ball.pos;
                let late = self.tick >= at + seconds_to_ticks(TOSS_FLIGHT * TOSS_GATHER);
                if late && ball.xy().distance(self.players.pos[c]) < TOSS_REACH && ball.z < 2.2 {
                    self.toss = None;
                    self.ball.state = BallState::Held;
                    if self.trick() == PassTrick::HalfbackPass {
                        self.become_passer(c);
                    } else {
                        self.take_handoff(c);
                    }
                } else if self.ball.state == BallState::Loose {
                    self.toss = None;
                    self.event(EventKind::Muff { player: c as u8 });
                    self.loose(ball.xy());
                }
            }
            _ => {}
        }
    }

    /// The QB pitches it to where the back will be `TOSS_FLIGHT` from now,
    /// running flat out for the toss spot.
    fn pitch(&mut self, c: usize) {
        let me = self.players.pos[c];
        let dir = (self.mesh - me).normalized_or_zero();
        let ph = self.players.phys[c];
        let v0 = self.players.vel[c].dot(dir).max(0.0).min(ph.speed);
        let t_acc = ((ph.speed - v0) / ph.accel).clamp(0.0, TOSS_FLIGHT);
        let run = v0 * t_acc + 0.5 * ph.accel * t_acc * t_acc + ph.speed * (TOSS_FLIGHT - t_acc);
        let from = self.carry_point(self.qb);
        let to = (me + dir * run).extend(1.1);
        self.holder = None;
        self.ball.pos = from;
        self.ball.launch(launch_velocity(from, to, TOSS_FLIGHT));
        self.toss = Some(Toss::InFlight(self.tick));
        self.event(EventKind::Pitch {
            from: self.qb as u8,
            to: c as u8,
        });
        self.job[self.qb] = Job::Idle;
    }

    /// The flea flicker's ball: handed to the back, carried at the line,
    /// pitched back, and gathered by the QB (or loose).
    fn flea_tick(&mut self, f: Flea) {
        let qb = self.qb;
        let Some(rb) = self.carrier else {
            self.flea = None;
            return;
        };
        match f {
            Flea::Mesh if self.trick().fakes_handoff() => {
                // The fake: the back carries on into the line to block.
                let close = self.players.pos[rb].distance(self.players.pos[qb]) < HANDOFF_RANGE;
                let faked = close && self.tick >= seconds_to_ticks(PA_FAKE);
                if faked || self.tick >= seconds_to_ticks(1.2) {
                    self.flea = None;
                    self.reveal_at = Some(self.tick + seconds_to_ticks(PA_SHOW));
                    self.job[rb] = Job::Block {
                        kind: BlockKind::Pass,
                        target: None,
                        anchor: self.players.pos[rb] + Vec2::new(0.8, 0.0),
                    };
                    if self.trick() == PassTrick::Boot {
                        self.roll_out();
                    }
                }
            }
            Flea::Mesh => {
                let close = self.players.pos[rb].distance(self.players.pos[qb]) < HANDOFF_RANGE;
                if self.holder == Some(qb) && close && self.tick >= 6 {
                    self.event(EventKind::Handoff {
                        from: qb as u8,
                        to: rb as u8,
                    });
                    self.holder = Some(rb);
                    self.flea = Some(Flea::Handed(self.tick));
                    self.fake_run();
                } else if self.tick >= seconds_to_ticks(2.0) {
                    // They never met: he just throws.
                    self.flea = None;
                }
            }
            Flea::Handed(at)
                if self.holder == Some(rb) && self.tick >= at + seconds_to_ticks(FLEA_PITCH) =>
            {
                let to = self.players.pos[qb] + self.players.vel[qb] * TOSS_FLIGHT;
                let from = self.carry_point(rb);
                self.holder = None;
                self.ball.pos = from;
                self.ball
                    .launch(launch_velocity(from, to.extend(1.3), TOSS_FLIGHT));
                self.flea = Some(Flea::Pitched(self.tick));
                self.event(EventKind::Pitch {
                    from: rb as u8,
                    to: qb as u8,
                });
                self.job[rb] = Job::Block {
                    kind: BlockKind::Pass,
                    target: None,
                    anchor: self.players.pos[rb],
                };
            }
            Flea::Pitched(at) => {
                let ball = self.ball.pos;
                let late = self.tick >= at + seconds_to_ticks(TOSS_FLIGHT * TOSS_GATHER);
                if late && ball.xy().distance(self.players.pos[qb]) < TOSS_REACH && ball.z < 2.2 {
                    self.flea = None;
                    self.ball.state = BallState::Held;
                    self.holder = Some(qb);
                    self.read_since = self.tick;
                    self.reveal_pass();
                } else if self.ball.state == BallState::Loose {
                    self.flea = None;
                    self.event(EventKind::Muff { player: qb as u8 });
                    self.loose(ball.xy());
                }
            }
            Flea::Handed(_) => {}
        }
    }

    /// A run fake: the defense reads run, keeping its pass jobs for when
    /// it sees the pass.
    fn fake_run(&mut self) {
        self.faked = Some(DEFENSE.map(|d| self.job[d].clone()).collect());
        run_game::read_run(self, true);
        // The linebackers play the run and the line keeps rushing; in the
        // secondary only some bite.
        let saved = self.faked.clone().unwrap_or_default();
        let bite = match self.trick() {
            PassTrick::HalfbackPass => SWEEP_BITE,
            PassTrick::PlayAction | PassTrick::Boot => PA_BITE,
            _ => FAKE_BITE,
        };
        for (d, job) in DEFENSE.zip(saved) {
            if self.players.position[d] == Position::Dl {
                self.job[d] = job;
                self.pending[d] = None;
            } else if self.fit[d].is_none() && !self.rng.chance(bite) {
                self.pending[d] = None;
            }
        }
    }

    /// `c` is the QB pushing the pile on a sneak.
    pub(crate) fn sneaking(&self, c: usize) -> bool {
        c == self.qb
            && matches!(self.setup.offense.play, OffensePlay::Run { concept, .. }
                if RUN_CONCEPTS[concept].carrier == RunCarrier::Sneak)
    }

    /// The QB leaves the pocket by design, toward the strong side.
    fn roll_out(&mut self) {
        self.extending = true;
        self.pocket = Vec2::new(
            self.los_x() - ROLL_OUT.0,
            self.ball_y() + self.roll_side * ROLL_OUT.1,
        );
    }

    /// The pass shows: each defender goes back to his pass job once he
    /// sees it (his `diagnose`).
    fn reveal_pass(&mut self) {
        let Some(saved) = self.faked.take() else {
            return;
        };
        for (d, job) in DEFENSE.zip(saved) {
            let r = self.players.skills[d].diagnose;
            self.schedule(d, (r * 0.5, r), job);
        }
    }

    /// The halfback pass: the back has the toss, pulls up, and is the
    /// passer from here.
    fn become_passer(&mut self, c: usize) {
        self.holder = Some(c);
        self.qb = c;
        self.job[c] = Job::Qb;
        self.trick_passer = true;
        self.trick_from = self.tick;
        // He keeps rolling toward the sideline, throwing on the run.
        let at = self.players.pos[c];
        let side = side_sign(self.players.vel[c].y);
        self.pocket = Vec2::new(
            at.x + HB_ROLL.x,
            (at.y + side * HB_ROLL.y).clamp(3.0, crate::units::FIELD_WIDTH - 3.0),
        );
        self.read_since = self.tick;
        self.reveal_at = Some(self.tick + seconds_to_ticks(HB_SET));
    }

    /// A screen's release: the line lets its rushers go and heads for the
    /// screen side to lead the back.
    pub(crate) fn release_screen(&mut self) {
        let Some(at) = self.screen_at else {
            return;
        };
        if self.tick < at {
            return;
        }
        self.screen_at = None;
        if self.phase != Phase::Backfield {
            return;
        }
        let target = OFFENSE.clone().find_map(|o| match &self.job[o] {
            Job::Route { route, .. }
                if matches!(route.kind, RouteKind::Screen | RouteKind::Tunnel) =>
            {
                route.points.last().map(|&p| (o, p))
            }
            _ => None,
        });
        let Some((man, spot)) = target else {
            return;
        };
        self.screen_man = Some(man);
        if self.roles[man].is_back() {
            // He gives ground to draw the rush on.
            self.pocket.x = self.pocket.x.min(self.los_x() - SCREEN_DEPTH);
        }
        let out = side_sign(spot.y - self.ball_y());
        let mut line: Vec<usize> = OFFENSE
            .filter(|&o| matches!(self.roles[o], Role::Lg | Role::C | Role::Rg))
            .collect();
        line.sort_by(|&a, &b| {
            self.players.pos[a]
                .distance(spot)
                .total_cmp(&self.players.pos[b].distance(spot))
        });
        let slip = self.tick + seconds_to_ticks(0.3);
        for (k, &b) in line.iter().enumerate() {
            if let Some(d) = self.engaged[b] {
                self.engaged[b] = None;
                self.engaged[d] = None;
                self.contest[d] = None;
                self.past_block |= 1 << d;
                self.slip_until[d] = slip;
            }
            self.slide[b] = None;
            self.job[b] = Job::Block {
                kind: BlockKind::Screen,
                target: None,
                // The first one out goes widest.
                anchor: Vec2::new(
                    self.los_x() + 0.5,
                    spot.y + out * (SCREEN_WIDEST - SCREEN_SPREAD * k as f32),
                ),
            };
        }
    }

    fn handoff(&mut self, c: usize) {
        self.event(EventKind::Handoff {
            from: self.qb as u8,
            to: c as u8,
        });
        self.take_handoff(c);
    }

    /// The back has the ball: the run is on.
    fn take_handoff(&mut self, c: usize) {
        self.holder = Some(c);
        self.job[self.qb] = Job::Idle;
        self.run_is_on();
    }

    /// The QB reads the zone read's key (`READ_*`): keep it if he's
    /// coming for the back.
    fn qb_keeps(&mut self, key: usize, back: usize) -> bool {
        let (k, mesh) = (self.players.pos[key], self.players.pos[back]);
        let inward = -self.players.vel[key].y * side_sign(k.y - mesh.y);
        let crashing = (k.y - mesh.y).abs() < READ_CRASH || inward > READ_CLOSING;
        let miss = READ_MISS * self.players.skills[self.qb].diagnose;
        crashing != self.rng.chance(miss)
    }

    /// The QB pulls it on the zone read and runs for the edge the end left.
    fn keep_on_read(&mut self, back: usize) {
        let qb = self.qb;
        self.event(EventKind::Keep { qb: qb as u8 });
        let play_side = side_sign(self.aim.map_or(1.0, |a| a.y - self.ball_y()));
        let edge = self.gaps[run_game::gap_index(Gap::D, -play_side)];
        self.aim = Some(Vec2::new(
            self.los_x(),
            edge - play_side * run_game::WIDE_AIM,
        ));
        self.carrier = Some(qb);
        self.job[qb] = Job::Carrier;
        self.job[back] = Job::Escort;
        self.run_is_on();
    }

    /// The ball carrier has it in his hands past the mesh: the run is on,
    /// and the defense comes after him.
    fn run_is_on(&mut self) {
        self.phase = Phase::Run;
        if self.scheme == Some(RunScheme::Draw) {
            // The pass set was the bait: now everyone run-blocks.
            for b in OFFENSE {
                if let Job::Block { kind, .. } = &mut self.job[b]
                    && *kind == BlockKind::Pass
                {
                    *kind = BlockKind::Run;
                }
            }
            run_game::read_run(self, false);
        }
        for d in DEFENSE {
            let reading = matches!(self.job[d], Job::Fit { .. } | Job::Pursue)
                || matches!(self.pending[d], Some((_, Job::Fit { .. } | Job::Pursue)));
            if reading {
                continue;
            }
            let delay = match self.players.position[d] {
                Position::Dl => (0.15, 0.35),
                Position::Lb => (0.25, 0.5),
                _ => (0.45, 0.9),
            };
            self.schedule(d, delay, Job::Pursue);
        }
    }

    /// Notes who is rushing at the snap, for the stats.
    fn count_rushers(&mut self) {
        let skill = |d: usize| {
            let sk = &self.players.skills[d];
            sk.power.max(sk.finesse)
        };
        let rushers: Vec<usize> = DEFENSE
            .filter(|&d| matches!(self.job[d], Job::Rush { .. }))
            .collect();
        self.top_rusher = rushers
            .iter()
            .copied()
            .max_by(|&a, &b| skill(a).total_cmp(&skill(b)));
        self.rushers = rushers.iter().fold(0, |a, &d| a | 1 << d);
    }

    /// First unblocked defender within `PRESSURE_RANGE` of the passer.
    fn check_pressure(&mut self) {
        if self.pressure_at.is_some() {
            return;
        }
        let me = self.players.pos[self.qb];
        let by = DEFENSE.clone().find(|&d| {
            self.engaged[d].is_none() && self.players.pos[d].distance(me) < PRESSURE_RANGE
        });
        if let Some(d) = by {
            self.pressure_at = Some(self.tick as f32 * DT);
            self.event(EventKind::Pressure { by: d as u8 });
        }
    }

    /// Seconds defender `d` takes to see the passer take off: his
    /// `diagnose`, or in a contain call, which has everyone watching for it,
    /// `CONTAIN_EYES` of that.
    pub(crate) fn sees_run(&self, d: usize) -> f32 {
        let r = self.players.skills[d].diagnose;
        if self.contain == 0 {
            return r;
        }
        r * match &self.job[d] {
            Job::Zone(z) if !z.kind.is_deep() => CONTAIN_EYES.0,
            Job::Zone(_) => CONTAIN_EYES.1,
            _ => CONTAIN_EYES.2,
        }
    }

    /// The QB tucks it to run: the underneath defenders see it and come up.
    /// (Deep ones, and those on a man, wait until he crosses the line.)
    pub(crate) fn tuck(&mut self) {
        self.tucked = true;
        for d in DEFENSE {
            let looking = match &self.job[d] {
                Job::Zone(z) => !z.kind.is_deep(),
                job => matches!(job, Job::Spy),
            };
            if looking {
                let r = self.sees_run(d);
                self.schedule(d, (r * 0.6, r), Job::Pursue);
            }
        }
    }

    /// The scrambling QB crosses the line: he's a runner now, and the
    /// coverage comes up.
    fn cross_line(&mut self) {
        self.phase = Phase::Run;
        self.windup = None;
        for d in DEFENSE {
            if matches!(self.job[d], Job::Pursue) {
                continue;
            }
            let r = self.sees_run(d);
            self.schedule(d, (r * 0.5, r), Job::Pursue);
        }
        let qb = self.qb;
        for o in OFFENSE.filter(|&o| o != qb) {
            if matches!(self.job[o], Job::Route { .. }) {
                self.schedule(o, (0.3, 0.6), Job::Escort);
            }
        }
    }

    fn check_boundaries(&mut self, h: usize) {
        let p = self.players.pos[h];
        let side = Side::of(h);
        let crossed = match side {
            Side::Offense => p.x >= GOAL_OFFENSE,
            Side::Defense => p.x <= GOAL_DEFENSE,
        };
        if crossed {
            self.event(EventKind::Touchdown { carrier: h as u8 });
            self.finish(Outcome::Touchdown, p);
            return;
        }
        let out = p.y < 0.0 || p.y > FIELD_WIDTH || p.x < 0.0 || p.x > TOTAL_LENGTH;
        if out {
            let spot = Vec2::new(p.x.clamp(0.0, TOTAL_LENGTH), p.y.clamp(0.0, FIELD_WIDTH));
            self.event(EventKind::OutOfBounds { carrier: h as u8 });
            if side == Side::Offense && spot.x <= GOAL_DEFENSE {
                self.event(EventKind::Safety { carrier: h as u8 });
                self.finish(Outcome::Safety, spot);
            } else {
                self.finish(Outcome::OutOfBounds, spot);
            }
        }
    }

    fn check_tackles(&mut self, h: usize) {
        duel::contact(self, h);
    }

    /// A defender gets his hands on the ball carrier `h`: the first time
    /// marks where contact came (offense carriers past the pocket).
    pub(crate) fn touched(&mut self, h: usize) {
        if self.contact_x.is_none()
            && Side::of(h) == Side::Offense
            && (h != self.qb || self.scramble || self.phase == Phase::Run)
        {
            self.contact_x = Some(self.players.pos[h].x - self.los_x());
        }
    }

    /// Still rushing the passer after a draw handoff: he hasn't seen who
    /// has the ball.
    pub(crate) fn fooled(&self, d: usize) -> bool {
        matches!(self.job[d], Job::Rush { .. })
    }

    /// Whether `h` is running a draw past rushers who think it's a pass:
    /// the back after the handoff, or the QB once he takes off on his own.
    pub(crate) fn draw_runner(&self, h: usize) -> bool {
        h != self.qb || (self.scheme == Some(RunScheme::Draw) && self.phase == Phase::Run)
    }

    /// Carries player `i` along at `v` for `seconds`, whatever his goal.
    pub(crate) fn burst(&mut self, i: usize, v: Vec2, seconds: f32) {
        self.burst[i] = Some((v, self.tick + seconds_to_ticks(seconds)));
        self.players.vel[i] = v;
    }

    /// Knocks player `i` off his feet for `seconds` (he can't move or tackle).
    /// He falls the way he's being carried.
    pub(crate) fn floor(&mut self, i: usize, seconds: f32) {
        let until = self.tick + seconds_to_ticks(seconds);
        if self.tick >= self.floored[i] {
            let dir = self.burst[i].map_or(self.players.vel[i], |(v, _)| v);
            self.pose[i] = Some((Pose::Fall, self.tick, until, dir));
        }
        self.floored[i] = self.floored[i].max(until);
        self.stun_until[i] = self.stun_until[i].max(until);
    }

    /// Shows a pose on player `i` for `seconds` (the viewer's; it moves
    /// nothing).
    pub(crate) fn show(&mut self, i: usize, pose: Pose, seconds: f32, dir: Vec2) {
        let end = self.tick + seconds_to_ticks(seconds).max(1);
        self.pose[i] = Some((pose, self.tick, end, dir));
    }

    pub(crate) fn falling(&self) -> bool {
        self.falling.is_some()
    }

    /// Carrier `h` is brought down by `d`: the two fall together, moving with
    /// their combined momentum, the carrier leaning forward if he's still
    /// driving; the ball is spotted where he lands (`down`).
    pub(crate) fn tackled(&mut self, h: usize, d: usize) {
        self.wrap = None;
        self.duel.fill(None);
        let (mc, md) = (self.players.phys[h].mass, self.players.phys[d].mass);
        let closing = (self.players.vel[h] - self.players.vel[d]).length();
        self.impacts.push(Impact {
            carrier: h as u8,
            tackler: d as u8,
            energy: 0.5 * mc * md / (mc + md) * closing * closing / IMPACT_UNIT,
        });
        let mut pile = (self.players.vel[h] * mc + self.players.vel[d] * md) / (mc + md);
        let forward = if Side::of(h) == Side::Offense {
            1.0
        } else {
            -1.0
        };
        if pile.x * forward > -1.0 {
            let sk = self.players.skills[h];
            let drive = mc / 215.0 * (0.7 + 0.6 * sk.truck);
            // Met behind the line, he's going into men coming forward.
            let met = if h < 11 && self.players.pos[h].x < self.los_x() {
                STOOD_UP
            } else {
                1.0
            };
            pile.x += forward * sk.fall_lean * drive * met;
        }
        if self.sneaking(h) {
            pile.x = pile.x.max(SNEAK_PUSH);
        }
        for i in [h, d] {
            self.burst(i, pile, FALL_TIME);
            self.floor(i, FALL_TIME + 0.6);
        }
        // The tackler lands on him.
        if let Some(fall) = &mut self.pose[d] {
            fall.3 = self.players.pos[h] - self.players.pos[d] + pile * 0.2;
        }
        self.falling = Some((h, d, self.tick + seconds_to_ticks(FALL_TIME)));
    }

    /// `h` is on his way down, credited to `d`, and lands in `seconds`.
    pub(crate) fn fall(&mut self, h: usize, d: usize, seconds: f32) {
        self.falling = Some((h, d, self.tick + seconds_to_ticks(seconds)));
    }

    /// The tackle lands: spot the ball.
    fn down(&mut self, h: usize, d: usize) {
        // A runner who slid is down where he started to.
        let mut spot = self.slid.unwrap_or(self.players.pos[h]);
        spot.y = spot.y.clamp(0.0, FIELD_WIDTH);
        let offense_carrier = Side::of(h) == Side::Offense;
        let dropback =
            offense_carrier && self.is_pass() && self.phase == Phase::Backfield && h == self.qb;
        if dropback && spot.x > self.los_x() {
            // He fell past the line: a run, not a sack.
            if !self.scramble {
                self.scramble = true;
                self.event(EventKind::Scramble { passer: h as u8 });
            }
        } else if dropback {
            self.event(EventKind::Sack {
                passer: h as u8,
                by: d as u8,
            });
            if spot.x <= GOAL_DEFENSE {
                self.event(EventKind::Safety { carrier: h as u8 });
                self.finish(Outcome::Safety, spot);
            } else {
                self.finish(Outcome::Sack, spot);
            }
            return;
        }
        self.event(EventKind::Tackle {
            carrier: h as u8,
            tackler: d as u8,
        });
        let over = if offense_carrier {
            spot.x >= GOAL_OFFENSE
        } else {
            spot.x <= GOAL_DEFENSE
        };
        if over {
            // He fell across the goal line.
            self.event(EventKind::Touchdown { carrier: h as u8 });
            self.finish(Outcome::Touchdown, spot);
        } else if offense_carrier && spot.x <= GOAL_DEFENSE {
            self.event(EventKind::Safety { carrier: h as u8 });
            self.finish(Outcome::Safety, spot);
        } else {
            self.finish(Outcome::Tackle, spot);
        }
    }

    fn jumps(&mut self) {
        for i in 0..ON_FIELD {
            if !matches!(self.job[i], Job::PlayBall)
                || self.players.airborne(i)
                || self.tick < self.stun_until[i]
            {
                continue;
            }
            let (pos, vel) = (self.players.pos[i], self.players.vel[i]);
            if passing::should_jump(
                self.ball.pos,
                self.ball.vel,
                pos,
                vel,
                &self.players.skills[i],
            ) {
                self.players.jump(i);
            }
        }
    }

    fn check_touch(&mut self, prev: Vec3) {
        let next = passing::ball_at(self.ball.pos, self.ball.vel, DT);
        let touch = passing::first_touch(prev, self.ball.pos, next, &self.players, |i| {
            let able = i != self.qb
                && self.players.position[i] != Position::Ol
                && self.tick >= self.touch_ready[i];
            able.then(|| self.tracking(i))
        });
        if let Some(t) = touch {
            self.contact(t);
        }
    }

    /// The nearest opponent of `i` who also has his hands where the ball is.
    fn rival(&self, i: usize, ball: Vec3) -> Option<usize> {
        Side::of(i)
            .opponents()
            .filter(|&j| {
                let sk = &self.players.skills[j];
                let feet = self.players.z[j];
                self.tracking(j)
                    && self.tick >= self.touch_ready[j]
                    && self.players.position[j] != Position::Ol
                    && self.players.pos[j].distance(ball.xy()) <= sk.reach + RIVAL_SLACK
                    && ball.z >= feet + passing::REACH_LOW
                    && ball.z <= feet + sk.height + RIVAL_SLACK
            })
            .min_by(|&a, &b| {
                let d = |j: usize| self.players.pos[j].distance(ball.xy());
                d(a).total_cmp(&d(b))
            })
    }

    fn contact(&mut self, t: Touch) {
        let i = t.player;
        let player = i as u8;
        let at_the_line = Side::of(i) == Side::Defense
            && self.ball.vel.z > 0.0
            && self.ball.pos.xy().distance(self.players.pos[self.qb]) < 5.0;
        if !at_the_line {
            self.arrive();
        }
        if !t.tracking {
            // Off his body: it caroms away.
            self.event(EventKind::Tip { player });
            let up = self.rng.chance(TIP_UP);
            self.deflect(i, up);
            return;
        }
        let side = Side::of(i);
        let ball = self.ball.pos;
        let rival = self.rival(i, ball);
        let heading = self.players.vel[i];
        let attempt = Attempt {
            airborne: self.players.airborne(i),
            ball_speed: (self.ball.vel - heading.extend(self.players.vz[i])).length(),
            rival: rival.is_some(),
            defender: side == Side::Defense,
            from_behind: side == Side::Defense
                && heading.length() > 1.5
                && heading.dot(self.ball.vel.xy()) > 0.0,
        };
        let odds = if at_the_line {
            BATTED_PICK
        } else {
            let odds = passing::catch_odds(&self.players.skills[i], &t, &attempt);
            match rival {
                Some(j) if side == Side::Offense => {
                    odds * passing::contested(self.players.skills[j].contest)
                }
                _ => odds,
            }
        };
        let caught = self.rng.chance(odds);
        match side {
            Side::Offense if caught => {
                if let Some(j) = rival {
                    let sj = &self.players.skills[j];
                    let punch = PUNCH_OUT * sj.strip * sj.hands / 0.6;
                    if self.rng.chance(punch) {
                        self.event(EventKind::PunchOut {
                            player: j as u8,
                            receiver: player,
                        });
                        let up = self.rng.chance(TIP_UP);
                        self.deflect(i, up);
                        return;
                    }
                }
                self.catch(i, rival.is_some());
            }
            Side::Offense => {
                let tip_odds = if t.fingertips { TIP_UP * 1.5 } else { TIP_UP };
                let up = self.rng.chance(tip_odds);
                self.event(if up {
                    EventKind::Tip { player }
                } else if t.fingertips {
                    EventKind::Fingertips { player }
                } else {
                    EventKind::Drop { player }
                });
                self.deflect(i, up);
            }
            Side::Defense if caught => self.intercept(i),
            Side::Defense if t.fingertips && !at_the_line && self.rng.chance(GRAZE_MISS) => {
                self.touch_ready[i] = u32::MAX;
            }
            Side::Defense => {
                self.event(if at_the_line {
                    EventKind::Batted { player }
                } else {
                    EventKind::Breakup { player }
                });
                let up = self.rng.chance(BREAKUP_UP);
                self.deflect(i, up);
            }
        }
    }

    fn catch(&mut self, i: usize, contested: bool) {
        let at = self.players.pos[i];
        let separation = DEFENSE
            .map(|d| self.players.pos[d].distance(at))
            .fold(f32::INFINITY, f32::min);
        self.event(EventKind::Catch {
            player: i as u8,
            contested,
            separation,
        });
        self.holder = Some(i);
        self.phase = Phase::Run;
        if !self.players.airborne(i) {
            // Only a ball he takes in stride keeps him at speed.
            let v = self.players.vel[i];
            let heading = v.normalized_or_zero();
            let off = self.ball.pos.xy() - at;
            let ahead = off.dot(heading);
            let side = (off - heading * ahead).length();
            let height = (self.ball.pos.z - CHEST).abs();
            let traffic = if contested { CATCH_TRAFFIC } else { 0.0 };
            let stride = self.players.skills[i].stride;
            let keep =
                stride - CATCH_BEHIND * (-ahead).max(0.0) - CATCH_REACH * (side + height) - traffic;
            self.players.vel[i] = v * keep.clamp(CATCH_MIN, stride);
        }
        self.secure = Some(Secure {
            player: i,
            until: self.tick + seconds_to_ticks(self.players.skills[i].secure),
            landed: false,
            at: self.ball.pos.xy(),
            hit_checked: 0,
        });
        self.hands_up.fill(0);
        for d in DEFENSE {
            self.schedule(d, (0.1, 0.4), Job::Pursue);
        }
        for o in OFFENSE.filter(|&o| o != i) {
            self.pending[o] = None;
            if o == self.qb {
                self.job[o] = Job::Idle;
            } else if !matches!(
                self.job[o],
                Job::Block {
                    kind: BlockKind::Screen,
                    ..
                }
            ) {
                // Teammates see the catch and turn to block.
                self.schedule(o, ESCORT_REACT, Job::Escort);
            }
        }
        self.securing();
    }

    /// A fresh catch: a big hit can still knock it loose, and his feet must
    /// come down in bounds.
    fn securing(&mut self) {
        let Some(mut s) = self.secure else {
            return;
        };
        let i = s.player;
        for d in Side::of(i).opponents() {
            let bit = 1u32 << d;
            let gap = self.players.pos[i] - self.players.pos[d];
            if s.hit_checked & bit != 0
                || self.tick < self.stun_until[d]
                || gap.length() > HIT_RANGE
            {
                continue;
            }
            s.hit_checked |= bit;
            let closing = (self.players.vel[d] - self.players.vel[i]).dot(gap.normalized_or_zero());
            if closing <= HIT_SPEED {
                continue;
            }
            let odds = ((closing - HIT_SPEED) * HIT_LOOSE).min(HIT_LOOSE_MAX)
                * (1.0 - 0.3 * self.players.skills[i].hands);
            if self.rng.chance(odds) {
                self.secure = None;
                self.event(EventKind::KnockedLoose {
                    player: i as u8,
                    by: d as u8,
                });
                self.holder = None;
                self.phase = Phase::Air;
                self.touch_ready[i] = self.tick + seconds_to_ticks(0.5);
                let push = self.players.vel[d] * 0.4;
                let up = self.rng.range(1.0, 2.5);
                self.ball.launch(push.extend(up));
                self.retrack();
                return;
            }
        }
        if !s.landed && !self.players.airborne(i) {
            s.landed = true;
            if !in_bounds(self.players.pos[i]) {
                self.secure = None;
                self.event(EventKind::CaughtOutOfBounds { player: i as u8 });
                self.event(EventKind::Incomplete);
                self.finish(Outcome::Incomplete, Vec2::new(self.los_x(), self.ball_y()));
                return;
            }
        }
        if s.landed && self.tick >= s.until {
            self.catch_x = Some(s.at.x);
            self.secure = None;
            return;
        }
        self.secure = Some(s);
    }

    fn intercept(&mut self, i: usize) {
        if !in_bounds(self.players.pos[i]) {
            self.event(EventKind::CaughtOutOfBounds { player: i as u8 });
            self.event(EventKind::Incomplete);
            self.finish(Outcome::Incomplete, Vec2::new(self.los_x(), self.ball_y()));
            return;
        }
        self.holder = Some(i);
        self.phase = Phase::Run;
        self.intercepted = true;
        self.hands_up.fill(0);
        self.event(EventKind::Interception { player: i as u8 });
        for o in OFFENSE {
            self.schedule(o, (0.3, 0.7), Job::Pursue);
        }
        for d in DEFENSE.filter(|&d| d != i) {
            self.job[d] = Job::Escort;
            self.pending[d] = None;
        }
        self.engaged.fill(None);
        self.contest.fill(None);
    }

    /// The ball glances off player `i`: popping up (`up`), still live for
    /// anyone to catch, or knocked to the turf, where nobody gets to it.
    fn deflect(&mut self, i: usize, up: bool) {
        let spin = self.rng.range(-1.2, 1.2);
        let v = self.ball.vel.xy().rotated(spin);
        if up {
            self.touch_ready[i] = self.tick + seconds_to_ticks(0.4);
            let vel = (v * 0.25).extend(self.rng.range(1.5, 3.5));
            self.ball.launch(vel);
            self.retrack();
        } else {
            self.touch_ready.fill(self.tick + seconds_to_ticks(1.0));
            let vel = (v * 0.15).extend(self.rng.range(-4.0, -1.5));
            self.ball.launch(vel);
        }
    }

    /// A loose ball in the air: everyone near it goes after it.
    fn retrack(&mut self) {
        let ball = self.ball.pos.xy();
        for i in 0..ON_FIELD {
            if i == self.qb
                || self.players.position[i] == Position::Ol
                || matches!(self.job[i], Job::PlayBall)
                || self.players.pos[i].distance(ball) > TIP_RANGE
            {
                continue;
            }
            let r = self.players.skills[i].reaction;
            self.schedule(i, (r, r + 0.15), Job::PlayBall);
        }
    }

    /// A catch still being secured when the play goes on without it (he's
    /// down, out, in the end zone, or fumbles) was a catch.
    fn secured(&mut self) {
        if let Some(s) = self.secure.take() {
            self.catch_x = Some(s.at.x);
        }
    }

    /// The ball comes out of `h`'s arm, knocked loose by `by`.
    pub(crate) fn fumble(&mut self, h: usize, by: usize) {
        self.event(EventKind::Fumble {
            carrier: h as u8,
            by: by as u8,
        });
        let at = self.players.pos[h];
        if self.fumble_x.is_none() {
            self.fumble_x = Some(at.x);
        }
        self.ball.pos = self.carry_point(h);
        let pop = Vec2::new(1.0, 0.0).rotated(
            self.rng
                .range(-core::f32::consts::PI, core::f32::consts::PI),
        ) * self.rng.range(1.0, 4.0);
        let vel = self.players.vel[h] * 0.4 + pop;
        self.ball.launch(vel.extend(self.rng.range(0.5, 3.0)));
        self.secured();
        self.stun_until[h] = self.tick + seconds_to_ticks(0.15);
        self.loose(at);
    }

    /// The ball is loose near `at`: players close to it go after it once
    /// they react, everyone else pursues.
    pub(crate) fn loose(&mut self, at: Vec2) {
        self.holder = None;
        self.wrap = None;
        self.windup = None;
        self.duel.fill(None);
        self.engaged.fill(None);
        self.contest.fill(None);
        self.phase = Phase::Loose;
        for i in 0..ON_FIELD {
            self.pending[i] = None;
            if self.players.pos[i].distance(at) < LOOSE_RANGE {
                let r = self.players.skills[i].reaction;
                self.schedule(i, (r, r + 0.2), Job::Recover);
            } else {
                self.job[i] = Job::Pursue;
            }
        }
    }

    /// Who gets the loose ball, if anyone yet.
    fn check_recovery(&mut self) {
        let ball = self.ball.pos;
        if !in_bounds(ball.xy()) || (self.kick.is_some() && ball.x < 0.0) {
            // Out of bounds: the fumbling team keeps it.
            self.event(EventKind::OutOfBounds { carrier: u8::MAX });
            let spot = Vec2::new(
                ball.x.clamp(GOAL_DEFENSE, GOAL_OFFENSE),
                ball.y.clamp(0.0, FIELD_WIDTH),
            );
            self.finish(Outcome::OutOfBounds, spot);
            return;
        }
        if ball.z > RECOVER_HEIGHT {
            return;
        }
        let at = ball.xy();
        let can = |i: usize| {
            self.tick >= self.stun_until[i]
                && !self.players.airborne(i)
                && self.kick.is_none_or(|k| k.may_recover(i, ball.x))
        };
        if !(0..ON_FIELD).any(|i| can(i) && self.players.pos[i].distance(at) < RECOVER_RANGE) {
            return;
        }
        let scrum: Vec<(usize, f32)> = (0..ON_FIELD)
            .filter(|&i| can(i))
            .map(|i| (i, self.players.pos[i].distance(at)))
            .filter(|&(_, d)| d < SCRUM_RANGE)
            .map(|(i, d)| {
                let w = (SCRUM_RANGE - d + 0.3)
                    * (0.5 + self.players.skills[i].hands)
                    * self.players.phys[i].mass
                    / 230.0;
                (i, w)
            })
            .collect();
        let total: f32 = scrum.iter().map(|x| x.1).sum();
        let mut roll = self.rng.range(0.0, total);
        let mut w = scrum[0].0;
        for &(i, weight) in &scrum {
            roll -= weight;
            if roll <= 0.0 {
                w = i;
                break;
            }
        }
        let side = Side::of(w);
        let scoop = !self.ball.is_at_rest()
            && self.players.vel[w].length() > SCOOP_SPEED
            && side
                .opponents()
                .all(|o| self.players.pos[o].distance(at) > SCOOP_CLEAR);
        self.event(EventKind::Recovery {
            player: w as u8,
            scoop,
        });
        // Possession is the offense's unless a defender has it.
        self.fumble_lost = side == Side::Defense;
        self.holder = Some(w);
        if !scoop {
            let spot = Vec2::new(at.x.clamp(0.0, TOTAL_LENGTH), at.y.clamp(0.0, FIELD_WIDTH));
            let outcome = match side {
                Side::Defense if spot.x <= GOAL_DEFENSE => Outcome::Touchdown,
                Side::Offense if spot.x >= GOAL_OFFENSE => Outcome::Touchdown,
                Side::Offense if spot.x <= GOAL_DEFENSE => Outcome::Safety,
                _ => Outcome::Tackle,
            };
            match outcome {
                Outcome::Touchdown => self.event(EventKind::Touchdown { carrier: w as u8 }),
                Outcome::Safety => self.event(EventKind::Safety { carrier: w as u8 }),
                _ => {}
            }
            self.finish(outcome, spot);
            return;
        }
        self.phase = Phase::Run;
        for i in 0..ON_FIELD {
            self.pending[i] = None;
            if i == w {
                continue;
            }
            if Side::of(i) == side {
                self.job[i] = Job::Escort;
            } else {
                self.schedule(i, (0.2, 0.5), Job::Pursue);
            }
        }
    }

    fn update_engagements(&mut self) {
        for i in 0..ON_FIELD {
            if let Some(j) = self.engaged[i]
                && (self.players.pos[i].distance(self.players.pos[j]) > DISENGAGE_RANGE
                    || self.holder == Some(i)
                    || self.holder == Some(j))
            {
                let (d, b) = if Side::of(i) == Side::Defense {
                    (i, j)
                } else {
                    (j, i)
                };
                let apart = self.players.pos[i].distance(self.players.pos[j]) > DISENGAGE_RANGE;
                match self.contest[d] {
                    // He slipped off the block while winning it: beaten.
                    Some(c) if apart && c.edge >= trench::ESCAPE => {
                        self.shed(d, b);
                        continue;
                    }
                    // Otherwise the fight picks up where it was if they
                    // meet again soon.
                    Some(c) => self.broken[d] = Some((c, self.tick)),
                    None => {}
                }
                self.engaged[i] = None;
                self.engaged[j] = None;
                self.contest[d] = None;
            }
        }
        for b in OFFENSE {
            let Job::Block {
                kind,
                target: Some(d),
                ..
            } = self.job[b]
            else {
                continue;
            };
            // Pass sets and stalk blocks in space reach further than a
            // lineman firing off the ball.
            let reach = if matches!(kind, BlockKind::Pass | BlockKind::Return)
                || self.players.position[b] != Position::Ol
            {
                PASS_ENGAGE_RANGE
            } else {
                ENGAGE_RANGE
            };
            let free = self.engaged[b].is_none()
                && self.engaged[d].is_none()
                && self.tick >= self.stun_until[b]
                && self.tick >= self.slip_until[d]
                && self.holder != Some(d);
            if free && self.players.pos[b].distance(self.players.pos[d]) < reach {
                self.engaged[b] = Some(d);
                self.engaged[d] = Some(b);
                if kind == BlockKind::Return {
                    // Two players meeting at speed in the open field: they
                    // collide and move together.
                    let (mb, md) = (self.players.phys[b].mass, self.players.phys[d].mass);
                    let v = (self.players.vel[b] * mb + self.players.vel[d] * md) / (mb + md);
                    self.players.vel[b] = v;
                    self.players.vel[d] = v;
                }
                let c = match self.broken[d].take() {
                    Some((c, at))
                        if c.blocker == b && self.tick < at + seconds_to_ticks(RESUME) =>
                    {
                        c
                    }
                    _ => trench::engage(self, b, d),
                };
                if c.pass {
                    self.rush_engaged |= 1 << d;
                } else if !self.is_pass() {
                    self.run_engaged |= 1 << d;
                }
                self.contest[d] = Some(c);
            }
        }
    }

    // ---- Called by agents ----

    /// Starts the throwing motion; the ball comes out `THROW_MOTION` later.
    pub(crate) fn start_throw(&mut self, target: Option<usize>) {
        let motion = self.players.skills[self.qb].throw_motion;
        self.windup = Some((self.tick + seconds_to_ticks(motion), target));
    }

    /// Throws `plan`, with the passer's aim error on top.
    pub(crate) fn throw(&mut self, plan: ThrowPlan) {
        let qb = self.qb;
        let me = self.players.pos[qb];
        let carry = self.players.vel[qb].extend(0.0);
        let near = DEFENSE
            .filter(|&d| self.engaged[d].is_none())
            .map(|d| self.players.pos[d].distance(me))
            .fold(f32::INFINITY, f32::min);
        let sk = self.players.skills[qb];
        // On the run: worse the faster he's going, and worse again throwing
        // back across his body.
        let throw_dir = (plan.catch.xy() - plan.from.xy()).normalized_or_zero();
        let across = (-carry.xy().normalized_or_zero().dot(throw_dir)).max(0.0);
        let mut sigma =
            sk.accuracy * (1.0 + sk.on_the_move * carry.length() * (1.0 + ACROSS_BODY * across));
        if self.trick_passer {
            // A back throwing off a sweep: not his craft.
            sigma *= TRICK_SPREAD;
        }
        if near < 1.5 {
            sigma *= 1.0 + HIT_AS_HE_THROWS * sk.poise;
        } else if near < 3.0 {
            sigma *= 1.0 + CROWDED * sk.poise;
        }
        // Deep throws: his deep accuracy takes over from 10 yards to 30.
        let long = ((plan.from.xy().distance(plan.catch.xy()) - 10.0) / 20.0).clamp(0.0, 1.0);
        sigma *= 1.0 + (sk.deep_spread - 1.0) * long;
        // And a bomb is harder for anyone.
        let bomb =
            ((plan.from.xy().distance(plan.catch.xy()) - BOMB_FROM) / BOMB_OVER).clamp(0.0, 1.0);
        sigma *= 1.0 + BOMB_SPREAD * bomb;
        let vel = carry + passing::perturb(plan.vel - carry, sigma, sk.touch, &mut self.rng);
        let target = plan.target;
        let placement = passing::placement(plan.from, vel, plan.catch, self.players.vel[target]);
        self.release(plan.from, vel, Some(target), plan.catch.xy());
        self.event(EventKind::Throw {
            passer: qb as u8,
            target: target as u8,
            x: plan.catch.x,
            y: plan.catch.y,
            z: plan.catch.z,
            trajectory: plan.kind.label(),
            placement,
            open: plan.open.min(30.0),
            ox: plan.from.x,
            oy: plan.from.y,
            oz: plan.from.z,
            vx: vel.x,
            vy: vel.y,
            vz: vel.z,
        });
        self.start_tracking(target, plan.flight);
    }

    /// Who picks the ball up, and when.
    fn start_tracking(&mut self, target: usize, flight: f32) {
        let adjust = (flight - self.players.skills[target].track)
            .min(flight * (1.0 - TRACK_SHARE))
            .max(0.1);
        self.schedule(target, (adjust, adjust), Job::PlayBall);
        let qb_at = self.players.pos[self.qb];
        for d in DEFENSE {
            let (pos, vel) = (self.players.pos[d], self.players.vel[d]);
            let facing = vel.length() < 1.5 || vel.dot(qb_at - pos) >= 0.0;
            match self.job[d] {
                Job::Man { .. } | Job::Zone(_) | Job::Spy => {
                    let r =
                        self.players.skills[d].reaction + if facing { 0.0 } else { BACK_TURNED };
                    self.schedule(d, (r, r + 0.1), Job::PlayBall);
                }
                _ => {
                    if facing && pos.distance(qb_at) < HANDS_UP_RANGE {
                        let base = if self.engaged[d].is_some() {
                            HANDS_UP_ENGAGED
                        } else {
                            HANDS_UP
                        };
                        let odds = base * self.players.skills[d].bat;
                        if self.rng.chance(odds) {
                            self.hands_up[d] = self.tick + seconds_to_ticks(HANDS_UP_TIME);
                        }
                    }
                    // A rusher let go on a screen turns and chases.
                    let delay = if self.screen_man.is_some() {
                        (0.15, 0.4)
                    } else {
                        (0.4, 0.8)
                    };
                    self.schedule(d, delay, Job::Pursue);
                }
            }
        }
    }

    pub(crate) fn throw_away(&mut self) {
        let me = self.players.pos[self.qb];
        let from = me.extend(passing::RELEASE_HEIGHT);
        let y = if me.y < FIELD_WIDTH / 2.0 {
            -3.0
        } else {
            FIELD_WIDTH + 3.0
        };
        let aim = Vec3::new(me.x + 8.0, y, 1.0);
        let flight = from.xy().distance(aim.xy()) / THROW_AWAY_SPEED;
        self.release(from, launch_velocity(from, aim, flight), None, aim.xy());
        self.throwaway = true;
        self.event(EventKind::ThrowAway {
            passer: self.qb as u8,
        });
        for d in DEFENSE {
            self.schedule(d, (0.4, 0.8), Job::Pursue);
        }
    }

    fn release(&mut self, from: Vec3, vel: Vec3, target: Option<usize>, catch: Vec2) {
        self.ball.pos = from;
        self.ball.launch(vel);
        self.holder = None;
        self.phase = Phase::Air;
        let man = target.and_then(|t| {
            DEFENSE
                .filter(|&d| matches!(self.job[d], Job::Man { man, .. } if man == t))
                .min_by(|&a, &b| {
                    let d = |i: usize| self.players.pos[i].distance(self.players.pos[t]);
                    d(a).total_cmp(&d(b))
                })
        });
        self.pass = Some(PassInfo {
            target,
            catch,
            thrown_at: self.tick,
            man,
            arrival: None,
        });
    }

    /// The pass has got to its target, or come down: notes who had him, for
    /// the coverage stats. That's the man playing him man-to-man, or the
    /// nearest defender within `COVERED` (nobody, past that).
    fn arrive(&mut self) {
        let Some(p) = self.pass else {
            return;
        };
        let (Some(t), None) = (p.target, p.arrival) else {
            return;
        };
        let at = self.players.pos[t];
        let (near, gap) = DEFENSE.map(|d| (d, self.players.pos[d].distance(at))).fold(
            (0, f32::INFINITY),
            |a, b| {
                if b.1 < a.1 { b } else { a }
            },
        );
        let cover = p.man.or((gap <= COVERED).then_some(near));
        if let Some(p) = &mut self.pass {
            p.arrival = Some((cover, gap));
        }
    }

    /// Defender `d` beats `b`'s block.
    pub(crate) fn shed(&mut self, d: usize, b: usize) {
        let contest = self.contest[d].take();
        self.engaged[d] = None;
        self.engaged[b] = None;
        // A beaten pass blocker has turned his hips: he rarely recovers.
        let beaten = if contest.is_some_and(|c| c.pass) {
            1.2
        } else {
            0.6
        };
        self.stun_until[b] = self.tick + seconds_to_ticks(beaten);
        self.slip_until[d] = self.tick + seconds_to_ticks(0.4);
        match contest {
            Some(c) if c.pass => {
                self.past_block |= 1 << d;
                if self.tick as f32 * DT <= RUSH_WIN_WINDOW {
                    self.rush_won |= 1 << d;
                }
                self.event(EventKind::BeatBlock {
                    rusher: d as u8,
                    blocker: b as u8,
                    using: c.mv.label(),
                });
            }
            _ => {
                if self.tick as f32 * DT <= RUSH_WIN_WINDOW {
                    self.run_shed |= self.run_engaged & (1 << d);
                }
                self.event(EventKind::Shed {
                    player: d as u8,
                    blocker: b as u8,
                });
            }
        }
    }

    // ---- Result ----

    pub(crate) fn finish(&mut self, outcome: Outcome, spot: Vec2) {
        self.secured();
        let los = self.los_x();
        let defensive_td = (self.intercepted || self.fumble_lost) && spot.x <= GOAL_DEFENSE;
        let outcome = if self.intercepted {
            Outcome::Interception
        } else if self.fumble_lost {
            Outcome::FumbleLost
        } else {
            outcome
        };
        let yards = match outcome {
            Outcome::Incomplete | Outcome::Interception => 0.0,
            // The offense's yards run to where it lost the ball.
            Outcome::FumbleLost => self.fumble_x.unwrap_or(los).min(GOAL_OFFENSE) - los,
            Outcome::Touchdown => GOAL_OFFENSE - los,
            _ => spot.x - los,
        };
        let completion = self.catch_x.filter(|_| !self.intercepted);
        let mut result = PlayResult {
            kind: match self.setup.offense.play {
                OffensePlay::Pass { .. } => PlayKind::Pass,
                OffensePlay::Run { .. } => PlayKind::Run,
                OffensePlay::Kneel => PlayKind::Kneel,
                OffensePlay::Spike => PlayKind::Spike,
            },
            outcome,
            yards,
            spot_x: spot.x,
            spot_y: spot.y,
            ticks: self.tick,
            time_to_throw: self.pass.map(|p| p.thrown_at as f32 * DT),
            air_yards: completion.map(|c| c.min(GOAL_OFFENSE) - los),
            yac: completion.map(|c| spot.x.min(GOAL_OFFENSE) - c.min(GOAL_OFFENSE)),
            target: self.pass.and_then(|p| p.target).map(|t| t as u8),
            cover: self
                .pass
                .and_then(|p| p.arrival)
                .and_then(|a| a.0)
                .map(|d| d as u8),
            separation: self.pass.and_then(|p| p.arrival).map(|a| a.1),
            carrier: self.holder.map(|h| h as u8),
            throwaway: self.throwaway,
            defensive_td,
            pass_rushers: self.rush_engaged.count_ones() as u8,
            rush_wins: self.rush_won.count_ones() as u8,
            run_blocked: self.run_engaged.count_ones() as u8,
            run_sheds: self.run_shed.count_ones() as u8,
            pressure: self.pressure_at,
            scramble: self.scramble,
            contact_x: self.contact_x,
            fumble: self.fumble_x.is_some(),
            kick: None,
        };
        kicking::finalize(self, &mut result);
        self.result = Some(result);
        self.phase = Phase::Dead;
        self.players.goal.fill(None);
    }

    /// What player `i` is doing, and the state of his block, for traces.
    pub fn debug_job(&self, i: usize) -> String {
        let job = match &self.job[i] {
            Job::Qb => "qb".to_string(),
            Job::Route { route, .. } => format!("route {}", route.kind.label()),
            Job::Block { kind, target, .. } => match target {
                Some(t) => format!("{kind:?} block on {t}"),
                None => format!("{kind:?} block"),
            },
            Job::Carrier => "carrier".to_string(),
            Job::Rush { .. } => "rush".to_string(),
            Job::Fit { gap, contain } => {
                format!("fit gap {gap}{}", if *contain { " contain" } else { "" })
            }
            Job::Man { man, .. } => format!("man on {man}"),
            Job::Zone(z) => format!("zone {:?}", z.kind),
            Job::Spy => "spy".to_string(),
            Job::PlayBall => "play ball".to_string(),
            Job::Pursue => "pursue".to_string(),
            Job::Escort => "escort".to_string(),
            Job::Recover => "recover".to_string(),
            Job::Cover { .. } => "cover".to_string(),
            Job::Field => "field".to_string(),
            Job::Idle => "idle".to_string(),
        };
        let block = match self.engaged[i] {
            Some(o) => {
                let d = if Side::of(i) == Side::Defense { i } else { o };
                match self.contest[d] {
                    Some(c) => format!(
                        " [vs {o} edge {:+.2}{}]",
                        c.edge,
                        if c.helper.is_some() { " doubled" } else { "" }
                    ),
                    None => format!(" [vs {o}]"),
                }
            }
            None => String::new(),
        };
        format!("{job}{block}")
    }

    /// One line describing how the play ended, for logs and the viewer:
    /// players go by their roles ("WR2").
    pub fn summary(&self) -> Option<String> {
        self.describe(&|i| self.roles[i].label().to_string())
    }

    /// The same line with each player as his id in braces ("{1043}"), for
    /// the screens to put names to. Roles aren't enough for that: both
    /// ends are "DE" and both outside corners "CB".
    pub fn text(&self) -> Option<String> {
        self.describe(&|i| format!("{{{}}}", self.setup.profiles[i].id))
    }

    /// How the play ended, with `name` for the players (by slot).
    fn describe(&self, name: &dyn Fn(usize) -> String) -> Option<String> {
        let r = self.result.as_ref()?;
        let who = |i: Option<u8>| i.map_or("?".to_string(), |i| name(usize::from(i)));
        // The last event that `f` finds a player in.
        let last = |f: &dyn Fn(&EventKind) -> Option<u8>| {
            self.events.iter().rev().find_map(|e| f(&e.kind))
        };
        if let Some(k) = &r.kick {
            return Some(kicking::summary(self, r, k, name));
        }
        match r.kind {
            PlayKind::Kneel => return Some("QB kneels".to_string()),
            PlayKind::Spike => return Some("QB spikes the ball".to_string()),
            _ => {}
        }
        let yards = |y: f32| {
            let n = y.round() as i32;
            match n {
                0 => "no gain".to_string(),
                1 | -1 => format!("{n} yard"),
                _ => format!("{n} yards"),
            }
        };
        // Who had the ball when it first came out.
        let fumbler = self.events.iter().find_map(|e| e.kind.dropped(None));
        let recovered = last(&|e| match *e {
            EventKind::Recovery { player, .. } => Some(player),
            _ => None,
        });
        Some(match r.outcome {
            Outcome::Interception => {
                let by = last(&|e| match *e {
                    EventKind::Interception { player } => Some(player),
                    _ => None,
                });
                let back = if r.defensive_td {
                    ", returned for a touchdown"
                } else {
                    ""
                };
                format!("Intercepted by {}{back}", who(by.or(r.carrier)))
            }
            Outcome::FumbleLost => {
                let back = if r.defensive_td {
                    " and returned for a touchdown"
                } else {
                    ""
                };
                format!(
                    "Fumble by {}, recovered by {}{back}",
                    who(fumbler),
                    who(recovered.or(r.carrier))
                )
            }
            Outcome::Incomplete if r.throwaway => "Thrown away".to_string(),
            Outcome::Incomplete => {
                let to = who(r.target);
                // What last happened to it in the air.
                let end = self.events.iter().rev().find_map(|e| match e.kind {
                    EventKind::Drop { player } if Some(player) == r.target => {
                        Some(format!("Pass dropped by {to}"))
                    }
                    EventKind::Breakup { player } | EventKind::PunchOut { player, .. } => {
                        Some(format!("Pass to {to} broken up by {}", who(Some(player))))
                    }
                    EventKind::Batted { player } => {
                        Some(format!("Pass to {to} batted down by {}", who(Some(player))))
                    }
                    EventKind::KnockedLoose { by, .. } => {
                        Some(format!("Pass to {to} knocked loose by {}", who(Some(by))))
                    }
                    _ => None,
                });
                end.unwrap_or_else(|| format!("Pass to {to} incomplete"))
            }
            Outcome::Sack => {
                let (passer, by) = self
                    .events
                    .iter()
                    .rev()
                    .find_map(|e| match e.kind {
                        EventKind::Sack { passer, by } => Some((passer, by)),
                        _ => None,
                    })
                    .unzip();
                format!(
                    "{} sacked by {} for {}",
                    who(passer),
                    who(by),
                    yards(r.yards)
                )
            }
            Outcome::Safety => {
                let by = last(&|e| match *e {
                    EventKind::Tackle { tackler: d, .. } | EventKind::Sack { by: d, .. } => Some(d),
                    _ => None,
                });
                match by {
                    Some(d) => format!("Safety by {}", who(Some(d))),
                    None => "Safety".to_string(),
                }
            }
            _ => {
                let finish = match r.outcome {
                    Outcome::Touchdown => ", touchdown",
                    // Nobody holding it at the whistle: it was fumbled out.
                    Outcome::OutOfBounds if r.carrier.is_none() => ", fumbled out of bounds",
                    Outcome::OutOfBounds => ", out of bounds",
                    _ if self.slid.is_some() => ", and slides",
                    _ => "",
                };
                // A fumble his own team got back.
                let kept = match (fumbler, recovered) {
                    (Some(f), Some(g)) if f == g => ", recovers the fumble".to_string(),
                    (Some(_), Some(g)) => format!(", fumble recovered by {}", who(Some(g))),
                    _ => String::new(),
                };
                let had = who(fumbler.or(r.carrier).or(r.target));
                let gain = yards(r.yards);
                if r.is_completion() {
                    format!("Pass to {had} complete for {gain}{kept}{finish}")
                } else if r.kind == PlayKind::Pass && !r.scramble && fumbler.is_some() {
                    format!("Fumble by {had} for {gain}{kept}{finish}")
                } else if r.scramble {
                    format!("{had} scrambles for {gain}{kept}{finish}")
                } else {
                    format!("{had} runs for {gain}{kept}{finish}")
                }
            }
        })
    }

    /// The team that made the play, for the screens to credit: whoever
    /// scored, took the ball away, made the stop (a sack, a safety, a 4th
    /// down short) or ran a kick back. `team` had the ball (on a kick, it
    /// kicked).
    pub fn made_by(&self, team: usize) -> usize {
        let other = 1 - team;
        let Some(r) = self.result.as_ref() else {
            return team;
        };
        let theirs = match &r.kick {
            // The receiving team is the offense in the result's terms.
            Some(_) if r.defensive_td => false,
            Some(_) if r.outcome == Outcome::Touchdown => true,
            Some(k) => match k.outcome {
                KickOutcome::Blocked | KickOutcome::NoGood | KickOutcome::Short => true,
                KickOutcome::Returned => r.outcome != Outcome::FumbleLost,
                _ => false,
            },
            None => {
                let scrimmage = matches!(r.kind, PlayKind::Pass | PlayKind::Run);
                let short = scrimmage
                    && self.setup.down == 4
                    && r.outcome != Outcome::Touchdown
                    && r.yards < self.setup.to_go;
                short
                    || matches!(
                        r.outcome,
                        Outcome::Interception
                            | Outcome::FumbleLost
                            | Outcome::Sack
                            | Outcome::Safety
                    )
            }
        };
        if theirs { other } else { team }
    }
}

fn in_bounds(p: Vec2) -> bool {
    (0.0..=FIELD_WIDTH).contains(&p.y) && (0.0..=TOTAL_LENGTH).contains(&p.x)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formation::FORMATIONS;
    use crate::units::yard_line_to_x;

    fn setup(seed: u64) -> (PlaySetup, Pcg32) {
        let mut rng = Pcg32::derive(seed, 0);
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
        (setup, rng)
    }

    #[test]
    fn receivers_work_open_when_the_passer_holds_the_ball() {
        const LOOKS: [f32; 3] = [0.5, 0.8, 1.1];
        const PLAYS: u64 = 1500;
        let room = |p: &Play, r: usize| {
            DEFENSE
                .map(|d| p.players.pos[d].distance(p.players.pos[r]))
                .fold(f32::MAX, f32::min)
        };
        // At each look: (moves still on, room, room had he stood still).
        let mut looks = [(0, 0.0, 0.0); LOOKS.len()];
        let (mut moves, mut plays) = (0, 0);
        for seed in 0..PLAYS {
            let (s, rng) = setup(seed);
            let mut p = Play::new(s, rng);
            let mut worked = false;
            while p.result.is_none() && !matches!(p.phase, Phase::Air | Phase::Run) {
                let old = (p.tick as f32 * DT > 2.5).then(|| p.clone());
                p.step();
                let Some(mut still) = old else { continue };
                let Some(r) = (0..11).find(|&r| p.worked[r] > still.worked[r]) else {
                    continue;
                };
                assert!(!p.scramble && !p.extending);
                worked = true;
                moves += 1;
                // The same play, with nobody working open.
                still.worked = [u32::MAX; ON_FIELD];
                let (mut go, from) = (p.clone(), p.tick);
                for (at, look) in LOOKS.iter().zip(&mut looks) {
                    while go.tick < from + seconds_to_ticks(*at) && go.result.is_none() {
                        go.step();
                    }
                    while still.tick < go.tick && still.result.is_none() {
                        still.step();
                    }
                    if go.phase == Phase::Backfield && still.phase == Phase::Backfield {
                        look.0 += 1;
                        look.1 += room(&go, r);
                        look.2 += room(&still, r);
                    }
                }
            }
            plays += u32::from(worked);
        }
        for (at, (n, go, still)) in LOOKS.iter().zip(looks) {
            let k = n as f32;
            println!(
                "room after {at} s: {:.2} against {:.2} standing still ({n})",
                go / k,
                still / k
            );
        }
        println!("receivers worked open on {plays} of {PLAYS} plays, {moves} moves");
        assert!(plays >= 60, "{plays} plays");
        let (n, go, still) = looks[1];
        assert!(n >= 20 && go > still, "{go} against {still}, {n} looks");
    }

    #[test]
    fn a_toss_is_pitched_through_the_air_to_a_back_running_wide() {
        let toss = RUN_CONCEPTS
            .iter()
            .position(|c| c.scheme == RunScheme::Sweep)
            .expect("the playbook has a toss");
        let (mut pitched, mut gathered, mut wide, mut edge, mut n) = (0, 0, 0.0, 0.0, 0);
        for seed in 0..60 {
            let (mut s, rng) = setup(seed);
            s.offense = OffenseCall {
                formation: (seed % FORMATIONS.len() as u64) as usize,
                play: OffensePlay::Run {
                    concept: toss,
                    right: seed % 2 == 0,
                },
            };
            let mut p = Play::new(s, rng);
            let mid = p.ball_y();
            let mut gather = None;
            let mut out = 0.0f32;
            while p.result.is_none() {
                p.step();
                if let Some(c) = p.carrier
                    && p.players.pos[c].x < p.los_x()
                {
                    out = out.max((p.players.pos[c].y - mid).abs());
                }
                if gather.is_none() && p.holder.is_some() && p.holder == p.carrier {
                    gather = Some((p.tick, p.players.pos[p.carrier.unwrap()]));
                }
            }
            n += 1;
            let pitch = p
                .events
                .iter()
                .find(|e| matches!(e.kind, EventKind::Pitch { .. }));
            assert!(
                !p.events
                    .iter()
                    .any(|e| matches!(e.kind, EventKind::Handoff { .. })),
                "seed {seed}: a toss is never handed off"
            );
            if let (Some(e), Some((t, at))) = (pitch, gather) {
                pitched += 1;
                // In the air for a while, and gathered wide of the ball.
                assert!(
                    t - e.tick >= 8,
                    "seed {seed}: caught {} ticks after the pitch",
                    t - e.tick
                );
                gathered += 1;
                wide += (at.y - mid).abs();
                edge += out;
            } else if pitch.is_some() {
                pitched += 1;
            }
        }
        assert!(pitched * 100 >= n * 95, "{pitched} pitches in {n} tosses");
        assert!(
            gathered * 100 >= pitched * 90,
            "{gathered} of {pitched} pitches gathered"
        );
        let (wide, edge) = (wide / gathered as f32, edge / gathered as f32);
        // Gathered outside the QB (less so when a mirrored set already has
        // the back on the play side) and carried wider still before he
        // turns up.
        assert!(wide > 1.5, "gathered {wide:.1} yd outside the ball");
        assert!(
            edge > 7.0,
            "reached {edge:.1} yd outside the ball behind the line"
        );
    }

    /// Plays `seeds` of `name`, each to the whistle.
    fn plays_of(name: &str, seeds: std::ops::Range<u64>) -> Vec<Play> {
        seeds
            .map(|seed| {
                let mut p = play_of(name, seed);
                p.run();
                p
            })
            .collect()
    }

    /// `name` (a pass or run concept) lined up, in a formation it can be
    /// run from.
    fn play_of(name: &str, seed: u64) -> Play {
        let pass = PASS_CONCEPTS.iter().position(|c| c.name == name);
        let run = RUN_CONCEPTS.iter().position(|c| c.name == name);
        let (mut s, rng) = setup(seed);
        let play = match (pass, run) {
            (Some(concept), _) => OffensePlay::Pass { concept },
            (_, Some(concept)) => OffensePlay::Run {
                concept,
                right: seed.is_multiple_of(2),
            },
            _ => panic!("no concept {name}"),
        };
        let formation = (0..FORMATIONS.len())
            .map(|k| (k + seed as usize) % FORMATIONS.len())
            .find(|&f| OffenseCall::legal(&FORMATIONS[f], play))
            .expect("a formation for it");
        s.offense = OffenseCall { formation, play };
        s.defense = DefenseCall::uniform(s.offense.formation().personnel, &mut Pcg32::new(seed, 9));
        Play::new(s, rng)
    }

    fn count(plays: &[Play], f: impl Fn(&Play) -> bool) -> usize {
        plays.iter().filter(|p| f(p)).count()
    }

    fn rb_of(p: &Play) -> usize {
        OFFENSE.clone().find(|&i| p.roles[i] == Role::Rb).unwrap()
    }

    #[test]
    fn qb_runs_are_run_by_the_qb() {
        for name in ["QB Draw", "QB Power"] {
            let plays = plays_of(name, 0..40);
            let qb_ran = count(&plays, |p| {
                let qb = p.roles[..11].iter().position(|&r| r == Role::Qb).unwrap();
                let r = p.result.as_ref().unwrap();
                r.kind == PlayKind::Run
                    && !p
                        .events
                        .iter()
                        .any(|e| matches!(e.kind, EventKind::Handoff { .. }))
                    && (r.carrier == Some(qb as u8) || r.fumble)
            });
            assert!(qb_ran >= 36, "{name}: the QB ran {qb_ran} of 40");
            let yards: f32 = plays.iter().map(|p| p.result.as_ref().unwrap().yards).sum();
            assert!(
                yards / 40.0 > 0.5,
                "{name}: {:.1} yards a carry",
                yards / 40.0
            );
        }
    }

    #[test]
    fn the_zone_read_hands_off_or_keeps_by_the_end() {
        let plays = plays_of("Zone Read", 0..80);
        let kept = |p: &Play| {
            p.events
                .iter()
                .any(|e| matches!(e.kind, EventKind::Keep { .. }))
        };
        let keeps = count(&plays, kept);
        let gives = count(&plays, |p| {
            p.events
                .iter()
                .any(|e| matches!(e.kind, EventKind::Handoff { .. }))
        });
        assert!(
            keeps >= 15 && gives >= 25,
            "{keeps} keeps, {gives} handoffs of 80"
        );
        assert!(keeps + gives >= 76, "{keeps} keeps, {gives} handoffs of 80");
    }

    /// On the screens caught: the mean time of the throw, and how many
    /// linemen are out within 8 yards of the receiver and level with him
    /// or ahead when he catches it.
    fn screen_leaders(name: &str) -> (usize, f32, f32) {
        let (mut n, mut time, mut leaders) = (0, 0.0, 0);
        for seed in 0..80 {
            let mut p = play_of(name, seed);
            while p.result.is_none() && p.catch_x.is_none() {
                p.step();
            }
            let (Some(pass), Some(r)) = (p.pass, p.holder) else {
                continue;
            };
            if pass.target != Some(r) {
                continue;
            }
            n += 1;
            time += pass.thrown_at as f32 * DT;
            let at = p.players.pos[r];
            leaders += OFFENSE
                .filter(|&o| p.roles[o].is_lineman())
                .filter(|&o| {
                    let b = p.players.pos[o];
                    b.distance(at) < 8.0 && b.x > at.x - 0.5
                })
                .count();
        }
        let of = n as f32;
        (n, time / of, leaders as f32 / of)
    }

    #[test]
    fn screens_wait_for_blockers_to_lead_the_way() {
        for (name, soonest) in [("RB Screen", 1.6), ("Tunnel Screen", 1.0)] {
            let (n, time, leaders) = screen_leaders(name);
            eprintln!("{name}: {n} of 80 caught, thrown at {time:.2} s, {leaders:.1} leaders");
            assert!(n >= 50, "{name}: {n} of 80 caught");
            assert!(time > soonest, "{name}: thrown at {time:.2} s");
            assert!(leaders >= 2.0, "{name}: {leaders:.1} linemen in front");
        }
    }

    #[test]
    fn play_action_fakes_the_run_then_throws_deep_with_the_back_in_to_block() {
        let plays = plays_of("PA Crossers", 0..60);
        let handed = count(&plays, |p| {
            p.events
                .iter()
                .any(|e| matches!(e.kind, EventKind::Handoff { .. }))
        });
        assert_eq!(handed, 0, "it's only a fake");
        let to_back = count(&plays, |p| {
            p.pass.is_some_and(|x| x.target == Some(rb_of(p)))
        });
        // He slips out late when there's nobody to block.
        assert!(to_back <= 6, "{to_back}: the back is blocking");
        let thrown = count(&plays, |p| p.pass.is_some());
        assert!(thrown >= 40, "{thrown} of 60 thrown");
    }

    #[test]
    fn screens_go_to_the_back_behind_a_released_line() {
        let plays = plays_of("RB Screen", 0..60);
        let to_back = count(&plays, |p| {
            let rb = rb_of(p) as u8;
            p.events
                .iter()
                .any(|e| matches!(e.kind, EventKind::Throw { target, .. } if target == rb))
        });
        assert!(to_back >= 30, "{to_back} of 60 screens thrown to the back");
        let released = count(&plays, |p| {
            // The tackles stay in.
            let mut inside =
                OFFENSE.filter(|&o| matches!(p.roles[o], Role::Lg | Role::C | Role::Rg));
            inside.all(|o| {
                !matches!(
                    p.job[o],
                    Job::Block {
                        kind: BlockKind::Pass,
                        ..
                    }
                )
            })
        });
        assert!(released >= 45, "the line released on {released} of 60");
        let bubble = plays_of("Bubble Screen", 0..40);
        let quick = count(&bubble, |p| {
            p.pass.is_some_and(|x| x.thrown_at as f32 * DT < 1.0)
        });
        assert!(quick >= 20, "{quick} of 40 bubbles out quick");
    }

    fn runs_of(name: &str, formation: &str, n: u64) -> Vec<Play> {
        let concept = RUN_CONCEPTS.iter().position(|c| c.name == name).unwrap();
        let formation = crate::formation::FORMATIONS
            .iter()
            .position(|f| f.name == formation)
            .unwrap();
        (0..n)
            .map(|seed| {
                let mut rng = Pcg32::derive(seed, 5);
                let squads = [Squad::placeholder(&mut rng), Squad::placeholder(&mut rng)];
                let offense = OffenseCall {
                    formation,
                    play: OffensePlay::Run {
                        concept,
                        right: seed % 2 == 0,
                    },
                };
                assert!(OffenseCall::legal(offense.formation(), offense.play));
                let defense = DefenseCall::uniform(offense.formation().personnel, &mut rng);
                let mut p = Play::new(
                    PlaySetup::new(50.0, 26.0, offense, defense, &squads[0], &squads[1]),
                    rng,
                );
                p.run();
                p
            })
            .collect()
    }

    #[test]
    fn a_sneak_usually_gets_a_yard() {
        let plays = runs_of("QB Sneak", "I-Form Pro", 200);
        let made = count(&plays, |p| {
            p.result.as_ref().is_some_and(|r| r.yards >= 0.7)
        });
        assert!((130..=190).contains(&made), "{made} of 200");
    }

    #[test]
    fn the_jet_sweep_and_fullback_runs_go_to_their_men() {
        for (name, formation, role) in [
            ("Jet Sweep", "Gun Doubles", Role::H),
            ("Jet Sweep", "I-Form Tight", Role::Z),
            ("FB Dive", "I-Form Pro", Role::Fb),
        ] {
            let plays = runs_of(name, formation, 60);
            let given = count(&plays, |p| {
                p.events.iter().any(|e| {
                    matches!(e.kind, EventKind::Handoff { to, .. }
                        if p.roles[usize::from(to)] == role)
                })
            });
            assert!(given >= 55, "{name}: {given} of 60 handed off");
        }
    }

    #[test]
    fn roll_outs_get_the_passer_outside() {
        for name in ["Boot", "Boot Flood", "Sprint Out", "Sprint Smash"] {
            let plays = plays_of(name, 0..60);
            let outside = count(&plays, |p| {
                p.events.iter().any(|e| {
                    matches!(e.kind, EventKind::Throw { oy, .. }
                        if (oy - p.ball_y()).abs() > 3.0)
                })
            });
            assert!(outside >= 30, "{name}: {outside} of 60 thrown on the move");
        }
    }

    #[test]
    fn the_flea_flicker_goes_back_to_the_qb_and_deep() {
        let plays = plays_of("Flea Flicker", 0..40);
        let flicked = count(&plays, |p| {
            let rb = rb_of(p) as u8;
            let back = p
                .events
                .iter()
                .any(|e| matches!(e.kind, EventKind::Pitch { from, .. } if from == rb));
            let thrown = p
                .events
                .iter()
                .any(|e| matches!(e.kind, EventKind::Throw { .. }));
            back && thrown
        });
        assert!(flicked >= 25, "{flicked} of 40 flicked back and thrown");
    }

    #[test]
    fn the_halfback_throws_the_halfback_pass() {
        let plays = plays_of("HB Pass", 0..40);
        let by_back = count(&plays, |p| {
            let rb = rb_of(p) as u8;
            p.events
                .iter()
                .any(|e| matches!(e.kind, EventKind::Throw { passer, .. } if passer == rb))
        });
        assert!(by_back >= 20, "the back threw {by_back} of 40");
    }

    /// 400 dropbacks by a mobile passer against the same calls with this
    /// `watch`: (yards on his runs, runs for 8 or more, sacks).
    fn mobile_dropbacks(watch: QbWatch) -> (f32, usize, usize) {
        let (mut yards, mut long, mut sacks) = (0.0, 0, 0);
        for seed in 0..1200 {
            let (mut s, rng) = setup(seed);
            if !matches!(s.offense.play, OffensePlay::Pass { concept } if PASS_CONCEPTS[concept].trick == PassTrick::None)
            {
                continue;
            }
            s.defense.watch = watch;
            for (k, role) in s.offense.formation().roles().iter().enumerate() {
                if *role == Role::Qb {
                    s.profiles[k].phys.speed = 9.6;
                    s.profiles[k].skills.scramble = 0.8;
                }
            }
            let mut p = Play::new(s, rng);
            if watch == QbWatch::Spy {
                assert!(
                    p.contain != 0 || p.job.iter().any(|j| matches!(j, Job::Spy)),
                    "somebody watches him"
                );
            }
            let r = p.run().clone();
            sacks += usize::from(r.outcome == Outcome::Sack);
            if r.scramble && !r.is_attempt() && r.outcome != Outcome::Sack {
                yards += r.yards;
                long += usize::from(r.yards >= 8.0);
            }
        }
        (yards, long, sacks)
    }

    #[test]
    fn a_spy_or_contain_takes_away_a_quarterbacks_legs() {
        let (free, free_long, _) = mobile_dropbacks(QbWatch::None);
        let (spied, spied_long, _) = mobile_dropbacks(QbWatch::Spy);
        let (kept, ..) = mobile_dropbacks(QbWatch::Contain);
        println!("yards {free} {spied} {kept}, long {free_long} {spied_long}");
        assert!(spied < free * 0.85, "spy: {free} -> {spied}");
        assert!(kept < free, "contain: {free} -> {kept}");
        assert!(spied_long < free_long, "{free_long} -> {spied_long}");
    }

    #[test]
    fn nobody_split_out_stays_in_to_block() {
        for name in ["PA Yankee", "PA Deep Dig", "PA Shot", "Max Protect Shot"] {
            for p in plays_of(name, 0..60) {
                for o in OFFENSE {
                    let blocking = p.players.position[o] == Position::Wr
                        && matches!(p.job[o], Job::Block { .. });
                    assert!(
                        !blocking || p.on_the_line(o),
                        "{name}: {} blocks nobody",
                        p.roles[o].label()
                    );
                }
            }
        }
    }

    #[test]
    fn plays_end_and_replay_identically() {
        for seed in 0..200 {
            let (s, rng) = setup(seed);
            let mut a = Play::new(s.clone(), rng.clone());
            let mut b = Play::new(s, rng);
            let ra = a.run().clone();
            let rb = b.run().clone();
            assert_eq!(ra, rb, "seed {seed}");
            assert_eq!(a.events, b.events);
            assert!(
                ra.ticks < seconds_to_ticks(MAX_PLAY_SECONDS),
                "seed {seed} hit the time limit"
            );
        }
    }

    #[test]
    fn pass_plays_throw_or_sack_and_runs_hand_off() {
        let (mut runs, mut handoffs) = (0, 0);
        for seed in 0..200 {
            let (s, rng) = setup(seed);
            let mut p = Play::new(s, rng);
            let r = p.run().clone();
            let has = |f: fn(&EventKind) -> bool| p.events.iter().any(|e| f(&e.kind));
            match r.kind {
                // A scrambler may run it himself; a strip sack may be
                // recovered by anyone.
                PlayKind::Pass => assert!(
                    has(|k| matches!(k, EventKind::Throw { .. } | EventKind::ThrowAway { .. }))
                        || r.outcome == Outcome::Sack
                        || r.outcome == Outcome::Safety
                        || r.scramble
                        || r.fumble,
                    "seed {seed}: {r:?}"
                ),
                PlayKind::Run => {
                    let OffensePlay::Run { concept, .. } = p.setup.offense.play else {
                        unreachable!()
                    };
                    if RUN_CONCEPTS[concept].carrier.is_qb() {
                        continue;
                    }
                    // Penetration can blow up the mesh, but that should be rare.
                    runs += 1;
                    handoffs += usize::from(has(|k| {
                        matches!(
                            k,
                            EventKind::Handoff { .. }
                                | EventKind::Pitch { .. }
                                | EventKind::Keep { .. }
                        )
                    }));
                }
                kind => panic!("seed {seed}: a scrimmage call ended as {kind:?}"),
            }
        }
        assert!(
            handoffs * 100 >= runs * 95,
            "{handoffs} handoffs in {runs} runs"
        );
    }
}
