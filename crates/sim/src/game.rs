//! A full game (plan §5.6): clock, downs, scoring, kicks, overtime, play
//! calling and decision points. Every snap is a physical [`Play`].
//!
//! Driving it: [`Game::next_play`] builds the next play (calling it for any
//! team the AI runs), or returns `None` while a [`Decision`] waits for an
//! answer ([`Game::answer`]) or once the game is over. Run the play, then
//! hand it back to [`Game::finish_play`]. [`Game::play_out`] does all of
//! that headless. Play `n` of a game runs on random stream `derive(seed, n)`,
//! so it replays alone from its setup; calls and decisions draw from a
//! separate stream (`CALLS`), so answering one differently doesn't change
//! how the plays themselves go.
//!
//! Coordinates: the team with the ball always attacks +x in its plays, so
//! field position is kept as yards from the offense's own goal line (and
//! the ball's y, flipped with the field when possession changes). On kicks
//! the receiving team takes the offense slots (`kicking`).
//!
//! The clock:
//! - 4 × `QUARTER`. The clock runs during live plays (on a kickoff, not
//!   while the ball is in the air) and between plays after a tackle in
//!   bounds, for the play-clock runoff: `RUNOFF_NORMAL`, `RUNOFF_HURRY` in
//!   a two-minute drill, `RUNOFF_MILK` when protecting a lead late.
//! - It stops for incompletions, scores, changes of possession, timeouts,
//!   the two-minute warning, and going out of bounds in the last two
//!   minutes of the first half and the last five of the second. Earlier, a
//!   runner out of bounds only stops it until the ready signal
//!   (`READY_DELAY`).
//! - Three timeouts a half. The offense uses them in its two-minute drill,
//!   the defense when trailing late and the offense is running the clock.
//! - Kneels when kneeling every down left surely runs the clock out
//!   (`can_kneel_out`: each kneel at least the play's `KNEEL_TIME`, the
//!   shortest milking runoff between them, the defense's timeouts in the
//!   4th quarter): leading in the 4th quarter or overtime, or at the end of
//!   the first half (`HALF_KNEEL` seconds or less, short of
//!   `HALF_KNEEL_YARD`). It never kneels on a down that would hand the ball
//!   over with time left. Once it can kneel out the half it milks the
//!   clock. Spikes in a
//!   drill with no timeouts left, a field goal on the last snap of a half
//!   when it's in range and worth it.
//!
//! Overtime (2025 NFL rules, D19): a coin toss; both teams get a
//! possession, then sudden death. Regular season: one `OT_REGULAR` period,
//! two timeouts each, ties allowed. Playoffs: 15-minute periods until
//! someone wins.
//!
//! Decisions: 4th downs by the expected-points table (`ep`) and the team's
//! aggressiveness, with late-game overrides (trailing late, go for it
//! unless a field goal ties or wins; in sudden death, kick when it's in
//! range). 2-point tries by the usual chart from the third quarter on
//! (`TWO_POINT_LEADS`, `TWO_POINT_DEFICITS`), else kick unless very
//! aggressive. Onside kicks (allowed only in the 4th quarter, trailing):
//! within `ONSIDE_REACH`, once a stop with the timeouts left would leave
//! too little time (`onside_wanted`). A coached team ([`Coach`]) answers
//! its own 4th downs, tries, late-half timeouts and, if it calls plays,
//! every snap's call.
//!
//! Home field ([`GameConfig::home`]): the crowd costs the visitors a little
//! blocking, speed of reads and accuracy on offense (`NOISE_*`) and a step
//! of reading the play on defense (`VISIT_READ`): about 2 points a game.
//!
//! Short field: from `SHORT_FIELD` on in, the defense reads and breaks
//! quicker and sheds blocks better (`DIG_IN_*`), which keeps red-zone
//! touchdowns down.
//!
//! Players: each snap is filled from the team's lineup, its squad as
//! fatigue, rotation and injuries leave it (`wear`, when
//! [`GameConfig::wear`] turns them on), and credited to per-player lines
//! (`player_stats`). Injuries draw from their own stream (`INJURIES`).

use serde::{Deserialize, Serialize};

use crate::analytics::Snap;
use crate::calling::{self, CallMode, CallSituation, Memory, Tendencies};
use crate::ep::{self, FourthDown, FourthDownValues};
use crate::events::{Event, KickResult, Outcome, PlayKind, PlayResult};
use crate::kicking::{KickKind, KickOutcome, fg_chance};
use crate::personnel::{DefPackage, Role, Squad};
use crate::play::{Play, PlaySetup};
use crate::playbook::{Coverage, DefenseCall, OffenseCall, OffensePlay};
use crate::player_stats::{self, OnField, PlayerLine};
use crate::players::{DEFENSE, OFFENSE, ON_FIELD, Position};
use crate::rng::Pcg32;
use crate::saved::{self, SavedPlay};
use crate::units::{DT, ENDZONE_DEPTH, FIELD_LENGTH, FIELD_WIDTH, HASH_INSET};
use crate::wear::{self, Injury, TeamWear, Wear};

pub const QUARTER: f32 = 900.0;
const OT_REGULAR: f32 = 600.0;
pub const TWO_MINUTES: f32 = 120.0;
/// Out of bounds stops the clock inside this many seconds of the end of
/// the second and fourth quarters (two and five minutes).
const OOB_STOPS_Q2: f32 = 120.0;
const OOB_STOPS_Q4: f32 = 300.0;
const TIMEOUTS: u8 = 3;
const OT_TIMEOUTS: u8 = 2;
/// In the last two minutes of the half a team this far out from its own
/// goal line hurries to score.
const HURRY_YARD: f32 = 22.0;
const RUNOFF_NORMAL: (f32, f32) = (37.0, 40.0);
const RUNOFF_HURRY: (f32, f32) = (11.0, 17.0);
const RUNOFF_MILK: (f32, f32) = (38.0, 40.0);
const RUNOFF_SPIKE: (f32, f32) = (6.0, 10.0);
const READY_DELAY: f32 = 8.0;
/// Kneeling out the first half: this many seconds or less left after the
/// runoff, short of this yard line.
const HALF_KNEEL: f32 = 30.0;
const HALF_KNEEL_YARD: f32 = 45.0;
const KICKOFF_YARD: f32 = 35.0;
const SAFETY_KICK_YARD: f32 = 20.0;
/// Nobody tries an onside kick from further behind than two scores: it's
/// over. Three plays and a punt take `STAND` seconds besides the runoffs
/// between them, and a side wants this long once it has the ball back: for
/// one drive, or to score and kick again.
const ONSIDE_REACH: i32 = 16;
const STAND: f32 = 30.0;
const ONE_DRIVE: f32 = 25.0;
const TWO_SCORES: f32 = 70.0;
const PAT_YARD: f32 = 85.0;
const TWO_POINT_YARD: f32 = 98.0;
const TWO_POINT_LEADS: [i32; 5] = [1, 4, 5, 12, 15];
const TWO_POINT_DEFICITS: [i32; 6] = [-2, -5, -9, -10, -13, -17];
/// A field goal is tried at the end of a half with this little time left
/// (after the runoff), when the make chance is at least `LAST_KICK`.
const LAST_SNAP: f32 = 8.0;
const LAST_KICK: f32 = 0.3;
/// Field goals longer than this aren't tried.
const MAX_FG: f32 = 66.0;
/// Calls and decisions draw from this stream key (xor the play index).
const CALLS: u64 = 0x5eed_ca11_0000_0000;
/// Injury rolls draw from this stream key (xor the play index).
const INJURIES: u64 = 0x1a7e_0000_0000_0000;
/// Per unit of a passer's heat (`Memory::heat`): how much less room he asks
/// for before he throws, and how much quicker he moves through his reads.
const HURRY_BAR: f32 = 0.5;
const HURRY_READ: f32 = 0.4;
/// Home field (`GameConfig::home`), against the visitors: what their
/// blockers lose off PASS and RUN BLOCK (skill, 0–1), how much longer their
/// passer's reads take and wider he throws, and how much longer their
/// defenders take to read a play and a receiver's break.
const NOISE_BLOCK: f32 = 0.05;
const NOISE_READ: f32 = 0.06;
const NOISE_AIM: f32 = 0.02;
const VISIT_READ: f32 = 0.05;
/// Defending a short field (`Game::dig_in`): from and to these yard lines
/// (from the offense's own goal line) the defense comes to read plays and
/// breaks this share quicker, and sheds run blocks this much better.
const SHORT_FIELD: (f32, f32) = (78.0, 94.0);
const DIG_IN_READ: f32 = 0.85;
const DIG_IN_SHED: f32 = 0.1;
const MID: f32 = FIELD_WIDTH / 2.0;
/// The situation shown for a 2-point try.
pub const TWO_POINT_LABEL: &str = "2-point try";

/// The down, distance and spot.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Downs {
    pub down: u8,
    pub distance: f32,
    /// Yards from the offense's own goal line.
    pub yard: f32,
    pub ball_y: f32,
}

impl Downs {
    pub fn first(yard: f32, ball_y: f32) -> Self {
        Self {
            down: 1,
            distance: (100.0 - yard).min(10.0),
            yard,
            ball_y: ball_y.clamp(HASH_INSET, FIELD_WIDTH - HASH_INSET),
        }
    }

    pub fn line_to_gain(&self) -> f32 {
        (self.yard + self.distance).min(100.0)
    }

    pub fn goal_to_go(&self) -> bool {
        self.line_to_gain() >= 100.0
    }

    /// e.g. "3rd & 4 at OWN 32", "1st & Goal at OPP 6".
    pub fn label(&self) -> String {
        let down = match self.down {
            1 => "1st",
            2 => "2nd",
            3 => "3rd",
            _ => "4th",
        };
        let to_go = if self.goal_to_go() {
            "Goal".to_string()
        } else {
            format!("{}", self.distance.round().max(1.0) as i32)
        };
        format!("{down} & {to_go} at {}", yard_label(self.yard))
    }
}

/// "OWN 32", "the 50", "OPP 6".
pub fn yard_label(yard: f32) -> String {
    match yard.round() as i32 {
        50 => "the 50".to_string(),
        y if y < 50 => format!("OWN {y}"),
        y => format!("OPP {}", 100 - y),
    }
}

/// "12:34".
pub fn clock_label(seconds: f32) -> String {
    let s = seconds.max(0.0).ceil() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Clock {
    Running,
    Stopped,
    /// Starts again at the ready signal (out of bounds, early).
    Ready,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Next {
    /// `offense` kicks off from its `yard` line.
    Kickoff {
        yard: f32,
    },
    Scrimmage,
    /// The extra point or 2-point try after a touchdown by `offense`.
    Try,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TryChoice {
    Kick,
    TwoPoint,
}

/// A coached team: its decisions wait for answers. With `calls` it also
/// picks every snap's call from Smart's three suggestions (P3's "pause
/// every snap"); otherwise it picks them only in the `situations` chosen
/// (P3's "pause in chosen situations") and the AI calls the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Coach {
    pub team: usize,
    pub calls: bool,
    #[serde(default)]
    pub situations: Situations,
}

impl Coach {
    /// Decisions only (timeouts, 4th down, tries); the AI calls plays.
    pub fn decisions(team: usize) -> Self {
        Self {
            team,
            calls: false,
            situations: Situations::default(),
        }
    }

    /// Every snap's call too.
    pub fn every_snap(team: usize) -> Self {
        Self {
            calls: true,
            ..Self::decisions(team)
        }
    }
}

/// Where a coach calls the plays when not calling every snap. They hold
/// for either side of the ball: "3rd down" is the offense's 3rd down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Situations {
    pub third_down: bool,
    /// Going for it on 4th down (the go/kick choice is asked anyway).
    pub fourth_down: bool,
    /// Snaps at or inside the opponent's 20 (`RED_ZONE`).
    pub red_zone: bool,
    /// The last two minutes of a half or an overtime period.
    pub two_minute: bool,
    pub two_point: bool,
}

/// The red zone starts here (yards from the offense's own goal line).
pub const RED_ZONE: f32 = 80.0;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GameConfig {
    pub playoff: bool,
    pub modes: [CallMode; 2],
    pub tendencies: [Tendencies; 2],
    /// 4th-down and 2-point aggressiveness, 0–1 (½ follows expected points).
    pub aggression: [f32; 2],
    pub coach: Option<Coach>,
    /// Fatigue and injuries (off by default).
    pub wear: Wear,
    /// Keep the game's best plays to watch again (`Game::saved`).
    pub highlights: bool,
    /// How much home field counts for the first team: 0 a neutral site, 1
    /// an ordinary home game (`Game::visit`).
    pub home: f32,
}

impl GameConfig {
    /// Both teams called by Smart, default sliders, no coach.
    pub fn smart() -> Self {
        Self::with_modes([CallMode::Smart; 2])
    }

    pub fn with_modes(modes: [CallMode; 2]) -> Self {
        Self {
            playoff: false,
            modes,
            tendencies: [Tendencies::default(); 2],
            aggression: [0.2; 2],
            coach: None,
            wear: Wear::OFF,
            highlights: false,
            home: 0.0,
        }
    }
}

/// A question for a coached team.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type")]
pub enum Decision {
    Timeout {
        team: usize,
        recommended: bool,
    },
    FourthDown {
        team: usize,
        recommended: FourthDown,
        values: FourthDownValues,
        fg_chance: f32,
    },
    Try {
        team: usize,
        recommended: TryChoice,
    },
    /// Pick one of three calls; the first is recommended.
    OffenseCall {
        team: usize,
        options: Vec<String>,
    },
    DefenseCall {
        team: usize,
        options: Vec<String>,
    },
}

/// JSON (as the page sends it): `{"Timeout": true}`, `{"FourthDown": "Punt"}`,
/// `{"Try": "TwoPoint"}`, `{"Call": 1}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Answer {
    Timeout(bool),
    FourthDown(FourthDown),
    Try(TryChoice),
    /// Index into the decision's options.
    Call(usize),
}

/// What the offense does on this snap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    Play,
    Punt,
    FieldGoal,
    Kneel,
    Spike,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pace {
    Normal,
    Hurry,
    Milk,
}

/// What has been settled for the next snap.
#[derive(Clone, Debug, Default)]
struct PreSnap {
    timeouts: [Option<bool>; 2],
    choice: Option<Choice>,
    try_choice: Option<TryChoice>,
    offense: Option<OffenseCall>,
    defense: Option<DefenseCall>,
    /// Coach-mode suggestions on the table.
    offense_options: Option<[OffenseCall; 3]>,
    defense_options: Option<[DefenseCall; 3]>,
}

/// The play in progress, as the game set it up.
#[derive(Clone, Copy, Debug)]
enum Planned {
    Scrimmage {
        offense: OffenseCall,
        defense: DefenseCall,
        downs: Downs,
    },
    TwoPoint {
        offense: OffenseCall,
        defense: DefenseCall,
    },
    Kick(KickKind),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
enum OtStage {
    /// The first possession (by `first`) hasn't ended.
    First,
    /// The other team's first possession.
    Second,
    Sudden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
struct Overtime {
    first: usize,
    stage: OtStage,
    /// `first` has had the ball.
    started: bool,
}

/// One team's box score.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TeamStats {
    /// Points by period (5+ is overtime).
    pub by_period: Vec<u16>,
    pub plays: u32,
    pub first_downs: u32,
    pub pass_attempts: u32,
    pub completions: u32,
    pub pass_yards: f32,
    pub pass_tds: u32,
    pub interceptions: u32,
    pub sacks: u32,
    pub sack_yards: f32,
    pub rushes: u32,
    pub rush_yards: f32,
    pub rush_tds: u32,
    /// Every fumble or muff by the team's players (scrimmage and kicks), kept
    /// or lost.
    #[serde(default)]
    pub fumbles: u32,
    pub fumbles_lost: u32,
    pub third_downs: u32,
    pub third_conversions: u32,
    pub fourth_downs: u32,
    pub fourth_conversions: u32,
    pub punts: u32,
    pub punt_yards: f32,
    /// Punt yards less return yards (touchbacks count 20 off).
    pub punt_net: f32,
    pub fg_attempts: u32,
    pub fg_made: u32,
    pub fg_long: f32,
    pub xp_attempts: u32,
    pub xp_made: u32,
    pub two_point_attempts: u32,
    pub two_point_made: u32,
    pub kick_returns: u32,
    pub kick_return_yards: f32,
    pub punt_returns: u32,
    pub punt_return_yards: f32,
    pub return_tds: u32,
    pub defensive_tds: u32,
    pub safeties: u32,
    pub kickoffs: u32,
    pub touchbacks: u32,
    pub onside_attempts: u32,
    pub onside_recovered: u32,
    pub timeouts_used: u32,
    pub kneels: u32,
    pub spikes: u32,
    /// Seconds with the ball.
    pub possession: f32,
    pub drives: u32,
    /// Drives with a snap inside the opponent's 20, and those that ended
    /// in a touchdown, or in any score (a touchdown or a field goal).
    #[serde(default)]
    pub red_zone_trips: u32,
    #[serde(default)]
    pub red_zone_tds: u32,
    #[serde(default)]
    pub red_zone_scores: u32,
    /// Its own kicks that were blocked.
    #[serde(default)]
    pub fg_blocked: u32,
    #[serde(default)]
    pub xp_blocked: u32,
    #[serde(default)]
    pub punts_blocked: u32,
    /// Kickoffs and punts its returners ran back or muffed, those lost to
    /// a fumble too (`kick_returns` and `punt_returns` leave them out),
    /// and the fumbles and muffs on them. Onside kicks aren't counted.
    #[serde(default)]
    pub return_tries: u32,
    #[serde(default)]
    pub return_fumbles: u32,
    #[serde(default)]
    pub return_fumbles_lost: u32,
}

impl TeamStats {
    pub fn total_yards(&self) -> f32 {
        self.pass_yards - self.sack_yards + self.rush_yards
    }
}

/// One line of the play-by-play.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayRecord {
    pub index: u64,
    pub period: u8,
    pub clock: String,
    /// The team with the ball (on kicks, the kicking team).
    pub team: usize,
    pub situation: String,
    pub play: String,
    pub summary: String,
    /// The summary with each player as his id in braces (`Play::text`).
    #[serde(default)]
    pub text: String,
    /// The team that made the play (`Play::made_by`): not always the one
    /// with the ball. `None` in plays saved before it was kept.
    #[serde(default)]
    pub by: Option<usize>,
    /// The score after the play.
    pub score: [u16; 2],
    /// Down and distance, for plays from scrimmage (not tries or kicks).
    pub downs: Option<Downs>,
    /// A scrimmage play that gained a 1st down or scored.
    pub converted: bool,
    /// The score and the period clock at the snap.
    pub before: [u16; 2],
    pub seconds: f32,
    pub kind: PlayKind,
    pub outcome: Outcome,
    /// Yards gained from the line of scrimmage.
    pub yards: f32,
    /// An interception or a lost fumble.
    pub turnover: bool,
    /// Yards a kick was run back.
    #[serde(default)]
    pub return_yards: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BoxScore {
    pub score: [u16; 2],
    pub periods: u8,
    pub stats: [TeamStats; 2],
    pub plays: usize,
    /// Each team's players who took a snap.
    pub players: [Vec<PlayerLine>; 2],
    pub injuries: Vec<Injury>,
    /// The game's best plays, to watch again (with `config.highlights`).
    #[serde(skip)]
    pub saved: Vec<SavedPlay>,
    /// Every snap from scrimmage, for analytics.
    #[serde(skip)]
    pub snaps: Vec<Snap>,
}

#[derive(Clone, Debug)]
pub struct Game {
    pub seed: u64,
    pub config: GameConfig,
    pub squads: [Squad; 2],
    pub score: [u16; 2],
    /// 1–4, then overtime periods.
    pub period: u8,
    /// Seconds left in the period.
    pub clock: f32,
    pub clock_state: Clock,
    /// The team with the ball (for a kickoff, the kicking team).
    pub offense: usize,
    pub downs: Downs,
    pub next: Next,
    pub timeouts: [u8; 2],
    pub play_index: u64,
    pub over: bool,
    pub stats: [TeamStats; 2],
    pub log: Vec<PlayRecord>,
    /// Per-player lines, by squad entry.
    pub players: [Vec<PlayerLine>; 2],
    pub injuries: Vec<Injury>,
    /// Who plays the next snap (the squads after fatigue and injuries).
    lineups: [Squad; 2],
    wear: [TeamWear; 2],
    memory: [Memory; 2],
    warned: bool,
    /// This drive has snapped inside the opponent's 20.
    red_zone: bool,
    receives_second_half: usize,
    overtime: Option<Overtime>,
    presnap: PreSnap,
    pending: Option<Decision>,
    planned: Option<Planned>,
    /// The play in progress's label and situation, for the log.
    current: (String, String),
    /// The play in progress's index and setup as built, to save it.
    pub(crate) snap: Option<(u64, PlaySetup)>,
    /// The best plays so far, best first (with `config.highlights`).
    pub snaps: Vec<Snap>,
    pub saved: Vec<SavedPlay>,
}

impl Game {
    pub fn new(seed: u64, mut squads: [Squad; 2], config: GameConfig) -> Self {
        for squad in &mut squads {
            // Stats, fatigue and injuries find players by id.
            let unique = squad.players.iter().enumerate().all(|(i, (_, p))| {
                p.id != 0 && squad.players[..i].iter().all(|(_, q)| q.id != p.id)
            });
            if !unique {
                for (i, (_, p)) in squad.players.iter_mut().enumerate() {
                    p.id = i as u32 + 1;
                }
                squad.returner = None;
                squad.returner2 = None;
            }
        }
        let players = [0, 1].map(|t| {
            squads[t]
                .players
                .iter()
                .map(|(pos, p)| PlayerLine::new(p.id, *pos))
                .collect()
        });
        let team_wear =
            [0, 1].map(|t| TeamWear::new(squads[t].players.len(), config.wear.fresh[t]));
        let lineups = [0, 1].map(|t| team_wear[t].lineup(&squads[t], config.wear.fatigue));
        let mut toss = Pcg32::derive(seed, CALLS ^ u64::MAX);
        // The toss winner defers: kicks now, receives the second half.
        let winner = toss.below(2) as usize;
        let mut stats: [TeamStats; 2] = Default::default();
        for s in &mut stats {
            s.by_period = vec![0; 4];
        }
        Self {
            seed,
            config,
            squads,
            score: [0, 0],
            period: 1,
            clock: QUARTER,
            clock_state: Clock::Stopped,
            offense: winner,
            downs: Downs::first(25.0, MID),
            next: Next::Kickoff { yard: KICKOFF_YARD },
            timeouts: [TIMEOUTS; 2],
            play_index: 0,
            over: false,
            stats,
            log: Vec::new(),
            players,
            injuries: Vec::new(),
            lineups,
            wear: team_wear,
            memory: [Memory::default(), Memory::default()],
            warned: false,
            red_zone: false,
            receives_second_half: winner,
            overtime: None,
            presnap: PreSnap::default(),
            pending: None,
            planned: None,
            current: (String::new(), String::new()),
            snap: None,
            saved: Vec::new(),
            snaps: Vec::new(),
        }
    }

    pub fn defense(&self) -> usize {
        1 - self.offense
    }

    /// The team in the offense slots (0–10) of the play in progress: the
    /// receiving team on a kick.
    pub fn offense_slots(&self) -> usize {
        match self.planned {
            Some(Planned::Kick(_)) => self.defense(),
            _ => self.offense,
        }
    }

    /// The play in progress: its label ("Punt", "Mesh") and situation
    /// ("4th & 8 at OWN 30", "2-point try"; empty for a kickoff).
    pub fn current(&self) -> (&str, &str) {
        (&self.current.0, &self.current.1)
    }

    /// The kind of kick, if the play in progress is one.
    pub fn current_kick(&self) -> Option<KickKind> {
        match self.planned {
            Some(Planned::Kick(k)) => Some(k),
            _ => None,
        }
    }

    /// The question waiting for an answer, if any.
    pub fn decision(&self) -> Option<&Decision> {
        self.pending.as_ref()
    }

    /// The situation the next snap comes in ("3rd & 4 at OWN 32", "Try").
    pub fn upcoming(&self) -> String {
        match self.next {
            Next::Kickoff { .. } => "Kickoff".to_string(),
            Next::Try => "Try".to_string(),
            Next::Scrimmage => self.downs.label(),
        }
    }

    /// Answers the pending decision. Answers that don't fit it are ignored.
    pub fn answer(&mut self, answer: Answer) {
        let Some(d) = self.pending.take() else {
            return;
        };
        let ps = &mut self.presnap;
        match (&d, answer) {
            (Decision::Timeout { team, .. }, Answer::Timeout(t)) => ps.timeouts[*team] = Some(t),
            (Decision::FourthDown { .. }, Answer::FourthDown(f)) => {
                ps.choice = Some(match f {
                    FourthDown::Go => Choice::Play,
                    FourthDown::Punt => Choice::Punt,
                    FourthDown::FieldGoal => Choice::FieldGoal,
                });
            }
            (Decision::Try { .. }, Answer::Try(t)) => ps.try_choice = Some(t),
            (Decision::OffenseCall { .. }, Answer::Call(i)) => {
                ps.offense = ps.offense_options.map(|o| o[i.min(2)]);
            }
            (Decision::DefenseCall { .. }, Answer::Call(i)) => {
                ps.defense = ps.defense_options.map(|o| o[i.min(2)]);
            }
            _ => self.pending = Some(d),
        }
    }

    /// Plays the whole game headless; coached decisions take the
    /// recommendation.
    pub fn play_out(&mut self) -> BoxScore {
        while !self.over {
            match self.next_play() {
                Some(mut play) => {
                    play.run();
                    self.finish_play(&play);
                }
                None => {
                    if let Some(d) = self.pending.clone() {
                        self.answer(recommended(&d));
                    }
                }
            }
        }
        self.box_score()
    }

    pub fn box_score(&self) -> BoxScore {
        BoxScore {
            saved: self.saved.clone(),
            snaps: self.snaps.clone(),
            ..self.stat_sheet()
        }
    }

    /// The box score without the saved plays and the snaps.
    pub fn stat_sheet(&self) -> BoxScore {
        BoxScore {
            score: self.score,
            periods: self.period,
            stats: self.stats.clone(),
            plays: self.log.len(),
            players: [0, 1].map(|t| {
                self.players[t]
                    .iter()
                    .filter(|l| l.snaps() > 0)
                    .map(|l| PlayerLine { games: 1, ..*l })
                    .collect()
            }),
            injuries: self.injuries.clone(),
            saved: Vec::new(),
            snaps: Vec::new(),
        }
    }

    /// The squad a team plays its next snap with: after fatigue and
    /// injuries when those are on.
    pub fn lineup(&self, team: usize) -> &Squad {
        &self.lineups[team]
    }

    /// Each squad entry's energy (1 fresh).
    pub fn energy(&self, team: usize) -> &[f32] {
        &self.wear[team].energy
    }

    fn coached(&self, team: usize) -> bool {
        self.config.coach.is_some_and(|c| c.team == team)
    }

    fn coach_calls(&self, team: usize) -> bool {
        self.config.coach.is_some_and(|c| {
            let s = c.situations;
            c.team == team
                && (c.calls
                    || (s.two_point && self.next == Next::Try)
                    || (self.next == Next::Scrimmage
                        && ((s.third_down && self.downs.down == 3)
                            || (s.fourth_down && self.downs.down == 4)
                            || (s.red_zone && self.downs.yard >= RED_ZONE)
                            || (s.two_minute && self.late()))))
        })
    }

    fn calls_rng(&self) -> Pcg32 {
        Pcg32::derive(self.seed, CALLS ^ self.play_index)
    }

    fn lead(&self, team: usize) -> i32 {
        i32::from(self.score[team]) - i32::from(self.score[1 - team])
    }

    /// The last two minutes of a half or an overtime period.
    fn late(&self) -> bool {
        (self.period == 2 || self.period >= 4) && self.clock <= TWO_MINUTES
    }

    /// The next play, or `None` while a decision waits or once it's over.
    pub fn next_play(&mut self) -> Option<Play> {
        loop {
            if self.over || self.pending.is_some() {
                return None;
            }
            if self.clock <= 0.0 && self.next != Next::Try {
                self.end_period();
                continue;
            }
            let built = match self.next {
                Next::Kickoff { yard } => Some(self.kickoff(yard)),
                Next::Try => self.try_play(),
                Next::Scrimmage => self.scrimmage(),
            };
            if let Some(play) = built {
                return Some(play);
            }
            if self.pending.is_some() {
                return None;
            }
        }
    }

    fn kickoff(&mut self, yard: f32) -> Play {
        let k = self.offense;
        let kind = if self.onside_wanted(k) {
            KickKind::Onside
        } else {
            KickKind::Kickoff
        };
        self.current = (kind.label().to_string(), String::new());
        self.kick_play(kind, yard, MID)
    }

    /// Whether the kicking team has to have the ball now: it's behind, but
    /// within reach, and if it kicked deep and got a stop, what the other
    /// side would run off the clock wouldn't leave it enough.
    fn onside_wanted(&self, team: usize) -> bool {
        let deficit = -self.lead(team);
        if self.period != 4 || !(1..=ONSIDE_REACH).contains(&deficit) {
            return false;
        }
        let stops = f32::from(self.timeouts[team]) + f32::from(u8::from(self.clock > TWO_MINUTES));
        let left = self.clock - STAND - (3.0 - stops).max(0.0) * RUNOFF_MILK.0;
        left < if deficit > 8 { TWO_SCORES } else { ONE_DRIVE }
    }

    /// On 4th down, what each choice is worth to a coach who goes by the
    /// numbers alone; `None` on any other play, or with the game on the
    /// line (`fourth_down`'s late overrides).
    pub fn fourth_values(&self) -> Option<FourthDownValues> {
        let late = self.period >= 4 && self.clock <= 300.0;
        if self.next != Next::Scrimmage
            || self.downs.down != 4
            || self.clock <= 0.0
            || late
            || self.overtime.is_some()
        {
            return None;
        }
        let Downs { yard, distance, .. } = self.downs;
        Some(FourthDownValues::new(yard, distance, self.fg_chance(), 0.5))
    }

    /// A kick by the offense from its `yard` line.
    fn kick_play(&mut self, kind: KickKind, yard: f32, ball_y: f32) -> Play {
        let (k, r) = (self.offense, self.defense());
        self.planned = Some(Planned::Kick(kind));
        let los = ENDZONE_DEPTH + FIELD_LENGTH - yard;
        let setup = PlaySetup::kick(
            kind,
            los,
            FIELD_WIDTH - ball_y,
            placeholder_offense(),
            placeholder_defense(),
            &self.lineups[r],
            &self.lineups[k],
        );
        self.presnap = PreSnap::default();
        self.build(setup)
    }

    fn try_play(&mut self) -> Option<Play> {
        let o = self.offense;
        if self.presnap.try_choice.is_none() {
            let rec = self.try_recommendation();
            if self.coached(o) {
                self.pending = Some(Decision::Try {
                    team: o,
                    recommended: rec,
                });
                return None;
            }
            self.presnap.try_choice = Some(rec);
        }
        match self.presnap.try_choice {
            Some(TryChoice::Kick) => {
                self.current = ("Extra Point".to_string(), "Try".to_string());
                Some(self.kick_play(KickKind::ExtraPoint, PAT_YARD, MID))
            }
            _ => {
                self.downs = Downs::first(TWO_POINT_YARD, MID);
                let (offense, defense) = self.calls()?;
                self.current = (offense.play_name(), TWO_POINT_LABEL.to_string());
                self.planned = Some(Planned::TwoPoint { offense, defense });
                Some(self.scrimmage_play(offense, defense))
            }
        }
    }

    fn try_recommendation(&self) -> TryChoice {
        let o = self.offense;
        let lead = self.lead(o);
        let late = self.period >= 4 || (self.period == 3 && self.clock <= 300.0);
        let chart = TWO_POINT_LEADS.contains(&lead) || TWO_POINT_DEFICITS.contains(&lead);
        let tied_ot = self.overtime.is_some() && lead == 0;
        if (late && chart)
            || self.config.aggression[o] >= 0.75
            || (tied_ot && self.config.aggression[o] >= 0.6)
        {
            TryChoice::TwoPoint
        } else {
            TryChoice::Kick
        }
    }

    fn scrimmage(&mut self) -> Option<Play> {
        let (o, d) = (self.offense, self.defense());
        // Timeouts, called after the last play, before the runoff.
        if self.clock_state != Clock::Stopped {
            for team in [o, d] {
                if self.presnap.timeouts[team].is_some() {
                    continue;
                }
                let want = self.timeout_wanted(team);
                if self.coached(team) && self.timeouts[team] > 0 && self.late() {
                    self.pending = Some(Decision::Timeout {
                        team,
                        recommended: want,
                    });
                    return None;
                }
                self.presnap.timeouts[team] = Some(want);
            }
            for team in [o, d] {
                if self.presnap.timeouts[team] == Some(true) && self.timeouts[team] > 0 {
                    self.timeouts[team] -= 1;
                    self.stats[team].timeouts_used += 1;
                    self.clock_state = Clock::Stopped;
                    break;
                }
            }
        }
        // What the offense does: decided on the clock it will snap with.
        let runoff = self.runoff();
        if self.presnap.choice.is_none() {
            let after = self.clock - runoff;
            match self.choice(after) {
                Some(c) => self.presnap.choice = Some(c),
                None if self.coached(o) => {
                    let fg = self.fg_chance();
                    let values = FourthDownValues::new(
                        self.downs.yard,
                        self.downs.distance,
                        fg,
                        self.config.aggression[o],
                    );
                    self.pending = Some(Decision::FourthDown {
                        team: o,
                        recommended: self.fourth_down(after),
                        values,
                        fg_chance: fg,
                    });
                    return None;
                }
                None => {
                    self.presnap.choice = Some(match self.fourth_down(after) {
                        FourthDown::Go => Choice::Play,
                        FourthDown::Punt => Choice::Punt,
                        FourthDown::FieldGoal => Choice::FieldGoal,
                    });
                }
            }
        }
        let choice = self.presnap.choice.expect("settled above");
        if self.clock_state != Clock::Stopped {
            let burn = match choice {
                Choice::Spike => self.calls_rng().range(RUNOFF_SPIKE.0, RUNOFF_SPIKE.1),
                _ => runoff,
            };
            self.clock_state = Clock::Stopped;
            let before = self.clock;
            let out = self.run_clock(burn);
            self.stats[o].possession += before - self.clock;
            if out {
                // The period ran out before the snap.
                self.presnap = PreSnap::default();
                return None;
            }
        }
        let situation = self.downs.label();
        match choice {
            Choice::Punt => {
                self.current = ("Punt".to_string(), situation);
                Some(self.kick_play(KickKind::Punt, self.downs.yard, self.downs.ball_y))
            }
            Choice::FieldGoal => {
                self.current = ("Field Goal".to_string(), situation);
                Some(self.kick_play(KickKind::FieldGoal, self.downs.yard, self.downs.ball_y))
            }
            Choice::Kneel | Choice::Spike => {
                let (play, formation) = if choice == Choice::Kneel {
                    (OffensePlay::Kneel, KNEEL_FORMATION)
                } else {
                    (OffensePlay::Spike, SPIKE_FORMATION)
                };
                let offense = OffenseCall { formation, play };
                let defense = placeholder_defense();
                self.current = (offense.play_name(), situation);
                self.planned = Some(Planned::Scrimmage {
                    offense,
                    defense,
                    downs: self.downs,
                });
                Some(self.scrimmage_play(offense, defense))
            }
            Choice::Play => {
                let (offense, defense) = self.calls()?;
                self.current = (offense.play_name(), situation);
                self.planned = Some(Planned::Scrimmage {
                    offense,
                    defense,
                    downs: self.downs,
                });
                Some(self.scrimmage_play(offense, defense))
            }
        }
    }

    fn scrimmage_play(&mut self, offense: OffenseCall, defense: DefenseCall) -> Play {
        let (o, d) = (self.offense, self.defense());
        if self.downs.yard >= RED_ZONE && !self.red_zone {
            self.red_zone = true;
            self.stats[o].red_zone_trips += 1;
        }
        let mut setup = PlaySetup::new(
            ENDZONE_DEPTH + self.downs.yard,
            self.downs.ball_y,
            offense,
            defense,
            &self.lineups[o],
            &self.lineups[d],
        );
        setup.down = self.downs.down;
        setup.to_go = self.downs.distance;
        // Hurried a lot lately, the passer gets rid of it a bit sooner (a
        // composed one less so); with time, he waits for more.
        let heat = self.memory[o].heat().clamp(-0.15, 0.3);
        if let Some(qb) = setup
            .offense
            .formation()
            .roles()
            .iter()
            .position(|&r| r == Role::Qb)
        {
            let sk = &mut setup.profiles[qb].skills;
            let heat = if heat > 0.0 { heat * sk.nerves } else { heat };
            sk.open_bar *= 1.0 - HURRY_BAR * heat;
            sk.read_time *= 1.0 - HURRY_READ * heat;
            sk.late *= 1.0 - HURRY_READ * heat;
        }
        if self.config.home > 0.0 {
            Self::visit(&mut setup, o == 1, self.config.home);
        }
        let short =
            ((self.downs.yard - SHORT_FIELD.0) / (SHORT_FIELD.1 - SHORT_FIELD.0)).clamp(0.0, 1.0);
        if short > 0.0 {
            Self::dig_in(&mut setup, short);
        }
        self.presnap = PreSnap::default();
        self.build(setup)
    }

    /// Near its goal line the defense has less field to guard: it sits on
    /// routes and comes off the ball low, `short` (0–1) of the way to all
    /// it can.
    fn dig_in(setup: &mut PlaySetup, short: f32) {
        for i in DEFENSE {
            let sk = &mut setup.profiles[i].skills;
            sk.mirror *= 1.0 - DIG_IN_READ * short;
            sk.reaction *= 1.0 - DIG_IN_READ * short;
            sk.diagnose *= 1.0 - DIG_IN_READ * short;
            sk.shed += DIG_IN_SHED * short;
        }
    }

    /// Home field, for the visitors on offense (`offense`) or defense: the
    /// crowd drowns out the snap count and the passer's checks, and a
    /// visiting defense is a step slower to read the play.
    fn visit(setup: &mut PlaySetup, offense: bool, home: f32) {
        let side = if offense { OFFENSE } else { DEFENSE };
        for i in side {
            let sk = &mut setup.profiles[i].skills;
            if offense {
                sk.pass_block -= NOISE_BLOCK * home;
                sk.run_block -= NOISE_BLOCK * home;
                sk.read_time *= 1.0 + NOISE_READ * home;
                sk.accuracy *= 1.0 + NOISE_AIM * home;
            } else {
                sk.diagnose *= 1.0 + VISIT_READ * home;
                sk.mirror *= 1.0 + VISIT_READ * home;
            }
        }
    }

    fn call_situation(&self) -> CallSituation {
        CallSituation {
            down: self.downs.down,
            distance: self.downs.distance,
            yard: self.downs.yard,
            lead: self.lead(self.offense),
            period: self.period,
            clock: self.clock,
            hurry: self.pace() == Pace::Hurry,
            qb: self.lineups[self.offense]
                .players
                .iter()
                .find(|(p, _)| *p == Position::Qb)
                .map_or(0.0, |(_, p)| calling::runner(p)),
        }
    }

    /// Both sides' calls, or `None` while a coach picks one.
    fn calls(&mut self) -> Option<(OffenseCall, DefenseCall)> {
        let (o, d) = (self.offense, self.defense());
        let sit = self.call_situation();
        let mut rng = self.calls_rng();
        if self.presnap.offense.is_none() {
            let tend = &self.config.tendencies[o];
            if self.coach_calls(o) {
                let options = calling::offense_options(tend, &self.memory[o], &sit, &mut rng);
                self.presnap.offense_options = Some(options);
                self.pending = Some(Decision::OffenseCall {
                    team: o,
                    options: options.iter().map(call_label).collect(),
                });
                return None;
            }
            self.presnap.offense = Some(calling::offense_call(
                self.config.modes[o],
                tend,
                &self.memory[o],
                &sit,
                &mut rng,
            ));
        }
        let offense = self.presnap.offense.expect("set above");
        let personnel = offense.formation().personnel;
        if self.presnap.defense.is_none() {
            let tend = &self.config.tendencies[d];
            if self.coach_calls(d) {
                let options =
                    calling::defense_options(tend, &self.memory[d], &sit, personnel, &mut rng);
                self.presnap.defense_options = Some(options);
                self.pending = Some(Decision::DefenseCall {
                    team: d,
                    options: options
                        .iter()
                        .map(|c| format!("{} {}", c.package.label(), c.coverage_label()))
                        .collect(),
                });
                return None;
            }
            self.presnap.defense = Some(calling::defense_call(
                self.config.modes[d],
                tend,
                &self.memory[d],
                &sit,
                personnel,
                &mut rng,
            ));
        }
        Some((offense, self.presnap.defense.expect("set above")))
    }

    fn pace(&self) -> Pace {
        let lead = self.lead(self.offense);
        let late_game = self.period >= 4 && self.clock <= OOB_STOPS_Q4;
        // Kneeling out the half: let it run.
        let kneeling_out = self.period == 2 && self.can_kneel_out(self.clock - RUNOFF_MILK.0);
        if (self.period >= 4 && lead > 0) || kneeling_out {
            Pace::Milk
        } else if (late_game && lead <= 0)
            || (self.period == 2 && self.clock <= TWO_MINUTES && self.downs.yard >= HURRY_YARD)
        {
            Pace::Hurry
        } else {
            Pace::Normal
        }
    }

    /// Seconds the clock would run before the next snap.
    fn runoff(&self) -> f32 {
        let mut rng = self.calls_rng();
        let range = match self.pace() {
            Pace::Normal => RUNOFF_NORMAL,
            Pace::Hurry => RUNOFF_HURRY,
            Pace::Milk => RUNOFF_MILK,
        };
        let mut r = rng.range(range.0, range.1);
        if self.clock_state == Clock::Ready {
            r = (r - READY_DELAY).max(0.0);
        }
        if self.pace() == Pace::Hurry {
            // A drill gets a snap off before the clock runs out.
            r = r.min((self.clock - 2.0).max(0.0));
        }
        match self.clock_state {
            Clock::Stopped => 0.0,
            _ => r,
        }
    }

    fn timeout_wanted(&self, team: usize) -> bool {
        if self.timeouts[team] == 0 || self.clock_state == Clock::Stopped {
            return false;
        }
        if team == self.offense {
            let window = if self.period == 2 { 60.0 } else { TWO_MINUTES };
            self.pace() == Pace::Hurry && self.clock <= window && self.period != 3
        } else {
            let lead = self.lead(team);
            self.period >= 4 && self.clock <= 150.0 && (-16..0).contains(&lead)
        }
    }

    /// The offense's choice, unless it's a 4th-down call (`None`).
    fn choice(&self, after: f32) -> Option<Choice> {
        let o = self.offense;
        let lead = self.lead(o);
        if self.can_kneel_out(after) {
            return Some(Choice::Kneel);
        }
        let half_ends = (self.period == 2 || self.period >= 4) && after <= LAST_SNAP;
        let worth_it = self.period == 2 || (-3..=0).contains(&lead) || self.sudden_death();
        if half_ends && worth_it && self.fg_chance() >= LAST_KICK {
            return Some(Choice::FieldGoal);
        }
        let spike = self.pace() == Pace::Hurry
            && self.clock_state != Clock::Stopped
            && self.timeouts[o] == 0
            && (3.0..=35.0).contains(&self.clock)
            && self.downs.down <= 2;
        if spike {
            return Some(Choice::Spike);
        }
        if self.downs.down < 4 {
            return Some(Choice::Play);
        }
        None
    }

    /// Whether kneeling every down left surely runs out the clock: leading
    /// in the 4th quarter or overtime, or at the end of the first half.
    /// Counts each kneel at its shortest and each runoff between them at
    /// the shortest milking one; in the 4th quarter the defense can stop
    /// the clock with its timeouts (at the half it doesn't).
    fn can_kneel_out(&self, after: f32) -> bool {
        let game = self.period >= 4 && self.lead(self.offense) > 0;
        let half = self.period == 2 && after <= HALF_KNEEL && self.downs.yard < HALF_KNEEL_YARD;
        if !game && !half {
            return false;
        }
        let downs_left = f32::from(4 - self.downs.down.min(4) + 1);
        let stops = if game {
            f32::from(self.timeouts[self.defense()]).min(downs_left - 1.0)
        } else {
            0.0
        };
        let burn = downs_left * crate::play::KNEEL_TIME
            + (downs_left - 1.0 - stops).max(0.0) * RUNOFF_MILK.0;
        after <= burn
    }

    fn sudden_death(&self) -> bool {
        self.overtime.is_some_and(|ot| ot.stage == OtStage::Sudden)
    }

    fn fg_chance(&self) -> f32 {
        let distance = 100.0 - self.downs.yard + ENDZONE_DEPTH + 7.0;
        if distance > MAX_FG {
            return 0.0;
        }
        let kicker = self.lineups[self.offense]
            .players
            .iter()
            .find(|(p, _)| *p == Position::K)
            .map(|(_, prof)| prof.skills);
        kicker.map_or(0.0, |k| fg_chance(&k, distance))
    }

    fn fourth_down(&self, after: f32) -> FourthDown {
        let o = self.offense;
        let fg = self.fg_chance();
        let lead = self.lead(o);
        let late = self.period >= 4 && after <= 150.0;
        if self.sudden_death() && fg >= 0.5 {
            return FourthDown::FieldGoal;
        }
        if late && lead < 0 {
            return if lead >= -3 && fg >= 0.4 {
                FourthDown::FieldGoal
            } else {
                FourthDown::Go
            };
        }
        if let Some(ot) = self.overtime
            && ot.stage == OtStage::Second
            && o != ot.first
            && lead < 0
        {
            // Last chance: a field goal only if it ties or wins.
            return if lead >= -3 && fg >= 0.4 {
                FourthDown::FieldGoal
            } else {
                FourthDown::Go
            };
        }
        ep::fourth_down(
            self.downs.yard,
            self.downs.distance,
            fg,
            self.config.aggression[o],
        )
    }

    /// Runs the clock `seconds`, stopping at the two-minute warning.
    /// Returns whether the period ran out.
    fn run_clock(&mut self, seconds: f32) -> bool {
        let before = self.clock;
        self.clock = (self.clock - seconds).max(0.0);
        let warning_period = self.period == 2 || self.period >= 4;
        if warning_period && !self.warned && before > TWO_MINUTES && self.clock <= TWO_MINUTES {
            self.clock = TWO_MINUTES;
            self.warned = true;
            self.clock_state = Clock::Stopped;
        }
        self.clock <= 0.0
    }

    fn end_period(&mut self) {
        let rest = if self.period == 2 {
            wear::HALFTIME
        } else {
            wear::QUARTER_BREAK
        };
        for (w, squad) in self.wear.iter_mut().zip(&self.squads) {
            w.rest(squad, rest);
        }
        self.refresh_lineups();
        self.presnap = PreSnap::default();
        self.clock_state = Clock::Stopped;
        self.warned = false;
        match self.period {
            1 | 3 => {
                self.period += 1;
                self.clock = QUARTER;
            }
            2 => {
                self.period = 3;
                self.clock = QUARTER;
                self.timeouts = [TIMEOUTS; 2];
                self.offense = 1 - self.receives_second_half;
                self.next = Next::Kickoff { yard: KICKOFF_YARD };
            }
            4 if self.score[0] != self.score[1] => self.over = true,
            4 => self.start_overtime(),
            _ if !self.config.playoff => self.over = true,
            _ => {
                self.period += 1;
                self.clock = QUARTER;
                if self.period % 2 == 1 {
                    self.timeouts = [TIMEOUTS; 2];
                }
            }
        }
        for s in &mut self.stats {
            while s.by_period.len() < usize::from(self.period) {
                s.by_period.push(0);
            }
        }
    }

    fn start_overtime(&mut self) {
        let mut toss = Pcg32::derive(self.seed, CALLS ^ (u64::MAX - 1));
        let first = toss.below(2) as usize;
        self.period = 5;
        self.clock = if self.config.playoff {
            QUARTER
        } else {
            OT_REGULAR
        };
        self.timeouts = if self.config.playoff {
            [TIMEOUTS; 2]
        } else {
            [OT_TIMEOUTS; 2]
        };
        self.offense = 1 - first;
        self.next = Next::Kickoff { yard: KICKOFF_YARD };
        self.overtime = Some(Overtime {
            first,
            stage: OtStage::First,
            started: false,
        });
    }

    // ---- After the play ----

    /// Applies a finished play: score, clock, possession, stats.
    /// A play from its setup, on the play's own random stream.
    fn build(&mut self, setup: PlaySetup) -> Play {
        if self.config.highlights {
            self.snap = Some((self.play_index, setup.clone()));
        }
        Play::new(setup, Pcg32::derive(self.seed, self.play_index))
    }

    pub fn finish_play(&mut self, play: &Play) {
        let Some(r) = play.result.clone() else {
            return;
        };
        let board = self.snap.is_some().then(|| crate::world::board(self, play));
        let on = self.on_field(play);
        let kick = self.current_kick();
        let Some(planned) = self.planned.take() else {
            return;
        };
        let mut dropped = [0; 2];
        for e in &play.events {
            if let Some(p) = e.kind.dropped(kick) {
                dropped[on[usize::from(p)].0] += 1;
            }
        }
        for (s, n) in self.stats.iter_mut().zip(dropped) {
            s.fumbles += n;
        }
        // The kicking team got a returner's fumble or muff: he lost it (a
        // scrimmage play's is in `tally_scrimmage`).
        let receiving = 1 - self.offense;
        if kick.is_some() && r.outcome == Outcome::FumbleLost && dropped[receiving] > 0 {
            self.stats[receiving].fumbles_lost += 1;
        }
        self.tally_kick(play, &r, &on);
        let counts = !matches!(planned, Planned::TwoPoint { .. });
        player_stats::credit(&mut self.players, play, &r, kick, &on, counts);
        self.wear_snap(play, &r, kick, &on);
        let team = self.offense;
        if let Planned::Scrimmage { downs, .. } = &planned {
            self.snaps.extend(Snap::of(play, &r, team, downs.yard));
        }
        let situation = std::mem::take(&mut self.current);
        let clock_label = clock_label(self.clock);
        let period = self.period;
        let (before, seconds) = (self.score, self.clock);
        let live = r.ticks as f32 * DT;
        let timed = !matches!(
            planned,
            Planned::TwoPoint { .. } | Planned::Kick(KickKind::ExtraPoint)
        );
        if timed {
            let mut secs = live;
            if let Some(k) = &r.kick
                && matches!(k.kind, KickKind::Kickoff | KickKind::Onside)
            {
                secs = (live - k.hang).max(0.0);
            }
            let warned = self.warned;
            let before = self.clock;
            self.clock = (self.clock - secs).max(0.0);
            self.stats[team].possession += secs;
            let warning_period = self.period == 2 || self.period >= 4;
            self.clock_state = self.clock_after(&r);
            if warning_period && !warned && before > TWO_MINUTES && self.clock <= TWO_MINUTES {
                self.warned = true;
                self.clock_state = Clock::Stopped;
            }
        }
        let scrimmage = match planned {
            Planned::Scrimmage { downs, .. }
                if r.kind != PlayKind::Kneel && r.kind != PlayKind::Spike =>
            {
                Some(downs)
            }
            _ => None,
        };
        match planned {
            Planned::Scrimmage {
                offense,
                defense,
                downs,
            } => {
                let qb_ran = r.carrier == Some(play.passer() as u8)
                    && !r.is_attempt()
                    && r.outcome != Outcome::Sack;
                self.after_scrimmage(&r, offense, defense, downs, qb_ran);
            }
            Planned::TwoPoint { offense, defense } => self.after_two_point(&r, offense, defense),
            Planned::Kick(kind) => {
                let k = r.kick.expect("kick plays have a kick result");
                self.after_kick(&r, kind, &k);
            }
        }
        self.log.push(PlayRecord {
            index: self.play_index,
            period,
            clock: clock_label,
            team,
            situation: situation.1,
            play: situation.0,
            summary: play.summary().unwrap_or_default(),
            text: play.text().unwrap_or_default(),
            by: Some(play.made_by(team)),
            score: self.score,
            downs: scrimmage,
            converted: scrimmage.is_some()
                && (r.outcome == Outcome::Touchdown
                    || (self.offense == team
                        && self.next == Next::Scrimmage
                        && self.downs.down == 1)),
            before,
            seconds,
            kind: r.kind,
            outcome: r.outcome,
            yards: r.yards,
            turnover: matches!(r.outcome, Outcome::Interception | Outcome::FumbleLost),
            return_yards: r.kick.map_or(0.0, |k| k.return_yards),
        });
        if let (Some((index, setup)), Some(board)) = (self.snap.take(), board) {
            let record = self.log.last().expect("just logged").clone();
            let rating = saved::rating(&record, &play.events, r.kick.map_or(0.0, |k| k.distance));
            if rating >= saved::MIN_RATING {
                let s = SavedPlay::new(self.seed, index, &setup, board, record, rating);
                saved::keep(&mut self.saved, s);
            }
        }
        self.play_index += 1;
    }

    /// Where each on-field slot's player is in his team's squad.
    fn on_field(&self, play: &Play) -> OnField {
        let o = self.offense_slots();
        let mut on = [(0, 0); ON_FIELD];
        for (slot, profile) in play.setup.profiles.iter().enumerate() {
            let team = if slot < 11 { o } else { 1 - o };
            let i = self.squads[team]
                .players
                .iter()
                .position(|(_, p)| p.id == profile.id)
                .unwrap_or(0);
            on[slot] = (team, i);
        }
        on
    }

    /// Fatigue and injuries from a snap, then the next snap's lineups.
    fn wear_snap(&mut self, play: &Play, r: &PlayResult, kick: Option<KickKind>, on: &OnField) {
        let w = self.config.wear;
        if !w.fatigue && !w.injuries {
            return;
        }
        let effort = match (kick, r.kind) {
            (Some(KickKind::FieldGoal | KickKind::ExtraPoint), _) => 0.3,
            (Some(_), _) => 0.6,
            (None, PlayKind::Kneel | PlayKind::Spike) => 0.2,
            (None, _) => 1.0,
        };
        if w.injuries {
            let mut rng = Pcg32::derive(self.seed, INJURIES ^ self.play_index);
            for (slot, &(team, i)) in on.iter().enumerate() {
                if self.wear[team].hurt[i] || on[..slot].contains(&(team, i)) {
                    continue;
                }
                let impact: f32 = play
                    .impacts
                    .iter()
                    .filter(|h| usize::from(h.carrier) == slot || usize::from(h.tackler) == slot)
                    .map(|h| h.energy)
                    .sum();
                let chance = self.wear[team].injury_chance(&self.squads[team], i, effort, impact);
                if rng.chance(chance) {
                    self.wear[team].hurt[i] = true;
                    let (position, profile) = self.squads[team].players[i];
                    self.injuries.push(Injury {
                        team,
                        id: profile.id,
                        position,
                        period: self.period,
                        clock: self.clock,
                        weeks: wear::weeks_out(&mut rng, profile.severity),
                    });
                }
            }
        }
        if w.fatigue {
            for team in 0..2 {
                let mine: Vec<usize> = on.iter().filter(|o| o.0 == team).map(|o| o.1).collect();
                self.wear[team].after_snap(&self.squads[team], &mine, effort);
            }
        }
        self.refresh_lineups();
    }

    fn refresh_lineups(&mut self) {
        let w = self.config.wear;
        if w.fatigue || w.injuries {
            for t in 0..2 {
                self.lineups[t] = self.wear[t].lineup(&self.squads[t], w.fatigue);
            }
        }
    }

    fn clock_after(&self, r: &PlayResult) -> Clock {
        let late_oob = (self.period == 2 && self.clock <= OOB_STOPS_Q2)
            || (self.period >= 4 && self.clock <= OOB_STOPS_Q4);
        match r.outcome {
            Outcome::Tackle | Outcome::Sack | Outcome::Whistle => Clock::Running,
            Outcome::Downed if r.kind == PlayKind::Kneel => Clock::Running,
            Outcome::OutOfBounds if r.kick.is_none() && !late_oob => Clock::Ready,
            _ => Clock::Stopped,
        }
    }

    fn after_scrimmage(
        &mut self,
        r: &PlayResult,
        call: OffenseCall,
        dcall: DefenseCall,
        downs: Downs,
        qb_ran: bool,
    ) {
        let (o, d) = (self.offense, self.defense());
        let touchdown = r.outcome == Outcome::Touchdown;
        let gained = r.yards;
        self.tally_scrimmage(r, &downs);
        let ok = calling::success(downs.down, downs.distance, gained, touchdown);
        if call.is_pass() {
            let hurried = r.pressure.is_some() || r.outcome == Outcome::Sack;
            self.memory[o].dropback(hurried);
        }
        self.memory[o].offense(&call, &dcall, ok);
        self.memory[d].defense(&dcall, &call, ok);
        if qb_ran {
            self.memory[d].quarterback_ran(r.yards);
        }
        match r.outcome {
            Outcome::Touchdown => {
                let s = &mut self.stats[o];
                s.first_downs += 1;
                match downs.down {
                    3 => s.third_conversions += 1,
                    4 => s.fourth_conversions += 1,
                    _ => {}
                }
                self.touchdown(o);
            }
            Outcome::Safety => {
                self.stats[d].safeties += 1;
                self.score(d, 2);
                if !self.over {
                    self.next = Next::Kickoff {
                        yard: SAFETY_KICK_YARD,
                    };
                    self.clock_state = Clock::Stopped;
                }
            }
            Outcome::Interception | Outcome::FumbleLost => {
                if r.defensive_td {
                    self.stats[d].defensive_tds += 1;
                    self.give_ball(d, 98.0, MID);
                    self.touchdown(d);
                } else {
                    let x = r.spot_x - ENDZONE_DEPTH;
                    let yard = if x >= 100.0 { 20.0 } else { 100.0 - x };
                    self.give_ball(d, yard, FIELD_WIDTH - r.spot_y);
                }
            }
            _ => self.advance(r, &downs),
        }
    }

    /// Down and distance after a play that kept the ball.
    fn advance(&mut self, r: &PlayResult, downs: &Downs) {
        let o = self.offense;
        let incomplete = r.outcome == Outcome::Incomplete;
        let yard = if incomplete {
            downs.yard
        } else {
            (r.spot_x - ENDZONE_DEPTH).clamp(1.0, 99.0)
        };
        let ball_y = if incomplete { downs.ball_y } else { r.spot_y };
        if yard >= downs.line_to_gain() {
            self.stats[o].first_downs += 1;
            match downs.down {
                3 => self.stats[o].third_conversions += 1,
                4 => self.stats[o].fourth_conversions += 1,
                _ => {}
            }
            self.downs = Downs::first(yard, ball_y);
        } else if downs.down >= 4 {
            self.give_ball(1 - o, 100.0 - yard, FIELD_WIDTH - ball_y);
        } else {
            self.downs = Downs {
                down: downs.down + 1,
                distance: downs.line_to_gain() - yard,
                yard,
                ball_y: ball_y.clamp(HASH_INSET, FIELD_WIDTH - HASH_INSET),
            };
        }
    }

    /// A kick play's blocks, and its return with any fumbles or muffs. The
    /// kicking team is the one that had the ball.
    fn tally_kick(&mut self, play: &Play, r: &PlayResult, on: &OnField) {
        let Some(k) = r.kick else {
            return;
        };
        let kicking = self.offense;
        let blocked = u32::from(k.outcome == KickOutcome::Blocked);
        let s = &mut self.stats[kicking];
        match k.kind {
            KickKind::FieldGoal => s.fg_blocked += blocked,
            KickKind::ExtraPoint => s.xp_blocked += blocked,
            KickKind::Punt => s.punts_blocked += blocked,
            _ => {}
        }
        if blocked > 0 || !matches!(k.kind, KickKind::Punt | KickKind::Kickoff) {
            return;
        }
        let receiving = 1 - kicking;
        let dropped = |e: &Event| {
            e.kind
                .dropped(Some(k.kind))
                .is_some_and(|p| on[usize::from(p)].0 == receiving)
        };
        let drops = play.events.iter().filter(|e| dropped(e)).count() as u32;
        let s = &mut self.stats[receiving];
        s.return_tries += u32::from(k.outcome == KickOutcome::Returned || drops > 0);
        s.return_fumbles += drops;
        s.return_fumbles_lost += u32::from(drops > 0 && r.outcome == Outcome::FumbleLost);
    }

    fn tally_scrimmage(&mut self, r: &PlayResult, downs: &Downs) {
        let s = &mut self.stats[self.offense];
        match r.kind {
            PlayKind::Kneel => {
                s.kneels += 1;
                s.rushes += 1;
                s.rush_yards += r.yards;
                return;
            }
            PlayKind::Spike => {
                s.spikes += 1;
                s.pass_attempts += 1;
                return;
            }
            _ => {}
        }
        s.plays += 1;
        match downs.down {
            3 => s.third_downs += 1,
            4 => s.fourth_downs += 1,
            _ => {}
        }
        let td = r.outcome == Outcome::Touchdown;
        let rush = r.kind == PlayKind::Run || (r.scramble && !r.is_attempt());
        if r.outcome == Outcome::Sack {
            s.sacks += 1;
            s.sack_yards -= r.yards;
        } else if r.is_attempt() {
            s.pass_attempts += 1;
            if r.is_completion() {
                s.completions += 1;
                s.pass_yards += r.yards;
                s.pass_tds += u32::from(td);
            }
            s.interceptions += u32::from(r.outcome == Outcome::Interception);
        } else if rush {
            s.rushes += 1;
            s.rush_yards += r.yards;
            s.rush_tds += u32::from(td);
        }
        s.fumbles_lost += u32::from(r.outcome == Outcome::FumbleLost);
    }

    fn after_two_point(&mut self, r: &PlayResult, call: OffenseCall, dcall: DefenseCall) {
        let (o, d) = (self.offense, self.defense());
        self.stats[o].two_point_attempts += 1;
        let good = r.outcome == Outcome::Touchdown;
        self.memory[o].offense(&call, &dcall, good);
        self.memory[d].defense(&dcall, &call, good);
        if good {
            self.stats[o].two_point_made += 1;
            self.score(o, 2);
        } else if r.defensive_td {
            self.score(d, 2);
        }
        self.after_try();
    }

    /// After the try: compare in overtime, or the scorer kicks off.
    fn after_try(&mut self) {
        if self.over {
            return;
        }
        if let Some(ot) = self.overtime
            && ot.stage == OtStage::Second
            && self.offense != ot.first
        {
            self.end_second_possession();
            if self.over {
                return;
            }
        }
        self.next = Next::Kickoff { yard: KICKOFF_YARD };
        self.clock_state = Clock::Stopped;
    }

    fn after_kick(&mut self, r: &PlayResult, kind: KickKind, k: &KickResult) {
        let (kicking, receiving) = (self.offense, self.defense());
        match kind {
            KickKind::ExtraPoint => {
                self.stats[kicking].xp_attempts += 1;
                if k.outcome == KickOutcome::Good {
                    self.stats[kicking].xp_made += 1;
                    self.score(kicking, 1);
                } else if r.outcome == Outcome::Touchdown {
                    // Blocked and returned: two for the defense.
                    self.score(receiving, 2);
                }
                self.after_try();
                return;
            }
            KickKind::FieldGoal => {
                let s = &mut self.stats[kicking];
                s.fg_attempts += 1;
                s.plays += 1;
                match k.outcome {
                    KickOutcome::Good => {
                        s.fg_made += 1;
                        if std::mem::take(&mut self.red_zone) {
                            s.red_zone_scores += 1;
                        }
                        s.fg_long = s.fg_long.max(k.distance);
                        self.score(kicking, 3);
                        if !self.over {
                            self.next = Next::Kickoff { yard: KICKOFF_YARD };
                            self.clock_state = Clock::Stopped;
                        }
                    }
                    KickOutcome::NoGood => {
                        let yard = (100.0 - self.downs.yard + 7.0).max(20.0);
                        self.give_ball(receiving, yard.min(99.0), FIELD_WIDTH - self.downs.ball_y);
                    }
                    _ => self.kick_return(r, k, kicking),
                }
                return;
            }
            KickKind::Punt => {
                let s = &mut self.stats[kicking];
                s.punts += 1;
                s.plays += 1;
                s.punt_yards += k.distance;
                let net = match k.outcome {
                    KickOutcome::Touchback => k.distance - 20.0,
                    KickOutcome::Blocked => 0.0,
                    _ => k.distance - k.return_yards,
                };
                s.punt_net += net;
                if k.outcome == KickOutcome::Returned && r.outcome != Outcome::FumbleLost {
                    self.stats[receiving].punt_returns += 1;
                    self.stats[receiving].punt_return_yards += k.return_yards;
                }
            }
            KickKind::Kickoff | KickKind::Onside => {
                let s = &mut self.stats[kicking];
                s.kickoffs += 1;
                if kind == KickKind::Onside {
                    s.onside_attempts += 1;
                    s.onside_recovered += u32::from(k.outcome == KickOutcome::Recovered);
                }
                s.touchbacks += u32::from(k.outcome == KickOutcome::Touchback);
                // Falling on an onside kick isn't a return.
                if kind == KickKind::Kickoff
                    && k.outcome == KickOutcome::Returned
                    && r.outcome != Outcome::FumbleLost
                {
                    self.stats[receiving].kick_returns += 1;
                    self.stats[receiving].kick_return_yards += k.return_yards;
                }
            }
        }
        self.kick_return(r, k, kicking);
    }

    /// Possession after a kick the receiving team could play.
    fn kick_return(&mut self, r: &PlayResult, k: &KickResult, kicking: usize) {
        let receiving = 1 - kicking;
        if r.outcome == Outcome::Touchdown {
            self.stats[receiving].return_tds += 1;
            self.give_ball(receiving, 98.0, MID);
            self.touchdown(receiving);
        } else if r.defensive_td {
            self.stats[kicking].defensive_tds += 1;
            self.give_ball(kicking, 98.0, MID);
            self.touchdown(kicking);
        } else if r.outcome == Outcome::FumbleLost && k.outcome != KickOutcome::Blocked {
            // The kicking team has it back, attacking the other way.
            let yard = (ENDZONE_DEPTH + FIELD_LENGTH - r.spot_x).clamp(1.0, 99.0);
            self.give_ball(kicking, yard, FIELD_WIDTH - r.spot_y);
        } else if let Some(yard) = k.next_yard {
            self.give_ball(receiving, yard, MID);
        } else {
            let yard = (r.spot_x - ENDZONE_DEPTH).clamp(1.0, 99.0);
            self.give_ball(receiving, yard, r.spot_y);
        }
    }

    /// `team` takes over at `yard` (from its own goal), 1st and 10.
    fn give_ball(&mut self, team: usize, yard: f32, ball_y: f32) {
        let changed = team != self.offense;
        self.offense = team;
        self.downs = Downs::first(yard, ball_y);
        self.next = Next::Scrimmage;
        self.clock_state = Clock::Stopped;
        self.stats[team].drives += 1;
        self.red_zone = false;
        if changed {
            self.possession_changed();
        }
    }

    fn possession_changed(&mut self) {
        let Some(mut ot) = self.overtime else {
            return;
        };
        let team = self.offense;
        if team == ot.first && !ot.started {
            ot.started = true;
        } else if ot.stage == OtStage::First && ot.started && team != ot.first {
            ot.stage = OtStage::Second;
        } else if ot.stage == OtStage::Second && team == ot.first {
            self.overtime = Some(ot);
            self.end_second_possession();
            return;
        }
        self.overtime = Some(ot);
    }

    /// The second team's first overtime possession is over.
    fn end_second_possession(&mut self) {
        if self.score[0] != self.score[1] {
            self.over = true;
        } else if let Some(ot) = &mut self.overtime {
            ot.stage = OtStage::Sudden;
        }
    }

    fn touchdown(&mut self, team: usize) {
        if std::mem::take(&mut self.red_zone) && team == self.offense {
            self.stats[team].red_zone_tds += 1;
            self.stats[team].red_zone_scores += 1;
        }
        self.score(team, 6);
        if self.over {
            return;
        }
        self.offense = team;
        self.next = Next::Try;
        self.clock_state = Clock::Stopped;
        if let Some(ot) = self.overtime
            && ot.stage == OtStage::Second
            && team != ot.first
            && self.lead(team) > 0
        {
            // Ahead after both possessions: no try.
            self.over = true;
        }
    }

    /// Points for `team`, and whether that ends overtime.
    fn score(&mut self, team: usize, points: u16) {
        self.score[team] += points;
        let p = usize::from(self.period) - 1;
        let s = &mut self.stats[team];
        while s.by_period.len() <= p {
            s.by_period.push(0);
        }
        s.by_period[p] += points;
        let Some(ot) = self.overtime else {
            return;
        };
        let defense_scored = team != self.offense;
        let scored_on_first = ot.stage == OtStage::First && (defense_scored || !ot.started);
        let scored_on_second = ot.stage == OtStage::Second && team == ot.first;
        let tries = self.next == Next::Try;
        if ot.stage == OtStage::Sudden || scored_on_first || scored_on_second {
            self.over = true;
        } else if ot.stage == OtStage::Second && points == 3 && !tries {
            self.end_second_possession();
        }
    }
}

/// The recommended answer to a decision.
pub fn recommended(d: &Decision) -> Answer {
    match d {
        Decision::Timeout { recommended, .. } => Answer::Timeout(*recommended),
        Decision::FourthDown { recommended, .. } => Answer::FourthDown(*recommended),
        Decision::Try { recommended, .. } => Answer::Try(*recommended),
        Decision::OffenseCall { .. } | Decision::DefenseCall { .. } => Answer::Call(0),
    }
}

fn call_label(c: &OffenseCall) -> String {
    format!("{}: {}", c.formation().name, c.play_name())
}

/// Formations for a kneel (I-Form Tight) and a spike (Singleback): under center.
const KNEEL_FORMATION: usize = 7;
const SPIKE_FORMATION: usize = 2;

/// The calls a kick play carries but doesn't read.
fn placeholder_offense() -> OffenseCall {
    OffenseCall {
        formation: KNEEL_FORMATION,
        play: OffensePlay::Kneel,
    }
}

fn placeholder_defense() -> DefenseCall {
    DefenseCall {
        package: DefPackage::Base,
        coverage: Coverage::Cover3,
        watch: Default::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::EventKind;

    fn squads(seed: u64) -> [Squad; 2] {
        let mut rng = Pcg32::derive(seed, u64::MAX);
        [Squad::placeholder(&mut rng), Squad::placeholder(&mut rng)]
    }

    fn game(seed: u64) -> Game {
        Game::new(seed, squads(seed), GameConfig::smart())
    }

    #[test]
    fn a_full_game_finishes_with_a_plausible_score() {
        for seed in 0..4 {
            let mut g = game(seed);
            let b = g.play_out();
            assert!(g.over);
            assert!(b.plays > 100 && b.plays < 240, "{} plays", b.plays);
            assert!(b.score.iter().all(|&s| s < 70), "{:?}", b.score);
            assert!(g.period >= 4);
        }
    }

    #[test]
    fn sacks_lose_yards_and_lost_returns_are_turnovers() {
        let mut returns = 0;
        for seed in 0..40 {
            let mut g = game(seed);
            let b = g.play_out();
            let mut lost = 0;
            for r in &g.log {
                assert!(r.outcome != Outcome::Sack || r.yards <= 0.0, "{r:?}");
                let kicked = r.kind == PlayKind::Kick;
                if r.outcome == Outcome::FumbleLost && !kicked && r.situation != TWO_POINT_LABEL {
                    lost += 1;
                }
            }
            let [h, a] = &b.stats;
            let dropped = h.return_fumbles_lost + a.return_fumbles_lost;
            returns += dropped;
            // An onside kick caught, then fumbled away, is one more.
            let all = h.fumbles_lost + a.fumbles_lost;
            let onside = h.onside_recovered + a.onside_recovered;
            assert!((lost + dropped..=lost + dropped + onside).contains(&all));
            assert!(all <= h.fumbles + a.fumbles);
        }
        assert!(returns > 0, "no return was lost");
    }

    #[test]
    fn plays_name_who_made_them_and_credit_his_team() {
        let (mut picks, mut returns, mut runs) = (0, 0, 0);
        for seed in 0..40 {
            let mut sides = squads(seed);
            for (_, p) in &mut sides[1].players {
                p.id += 1000;
            }
            let mut g = Game::new(seed, sides, GameConfig::smart());
            while !g.over {
                let Some(mut p) = g.next_play() else {
                    continue;
                };
                p.run();
                let (team, before, n) = (g.offense, g.score, g.log.len());
                g.finish_play(&p);
                if g.log.len() == n {
                    continue;
                }
                let r = g.log.last().unwrap();
                // The same line, with ids for the roles. (These squads are
                // thin: a man can be down twice in some fronts.)
                let mut ids: Vec<u32> = p.setup.profiles.iter().map(|x| x.id).collect();
                let mut text = r.text.clone();
                for (id, role) in ids.iter().zip(&p.roles) {
                    text = text.replace(&format!("{{{id}}}"), role.label());
                }
                ids.sort_unstable();
                ids.dedup();
                assert!(ids.len() < ON_FIELD || text == r.summary, "{r:?}");
                let by = r.by.unwrap();
                for t in 0..2 {
                    assert!(g.score[t] == before[t] || by == t, "{r:?}");
                }
                let named = |slot: u8| {
                    r.text
                        .contains(&format!("{{{}}}", p.setup.profiles[usize::from(slot)].id))
                };
                let kicked = r.kind == PlayKind::Kick;
                let mut fumbled = false;
                let mut ran = None;
                for e in &p.events {
                    match e.kind {
                        EventKind::Interception { player } => {
                            picks += 1;
                            assert!(named(player) && by != team, "{r:?}");
                        }
                        EventKind::Handoff { to, .. } => ran = Some(to),
                        EventKind::Fumble { .. } => fumbled = true,
                        _ => {}
                    }
                }
                if r.kind == PlayKind::Run
                    && let Some(to) = ran
                    && !fumbled
                    && r.outcome != Outcome::Safety
                {
                    runs += 1;
                    assert!(named(to), "{r:?}");
                }
                if r.outcome == Outcome::FumbleLost {
                    // On a kick the kicking team took it from the returner.
                    assert_eq!(
                        by == team,
                        kicked && !r.summary.contains("blocked"),
                        "{r:?}"
                    );
                } else if kicked && r.return_yards > 0.0 {
                    returns += 1;
                    assert_ne!(by, team, "{r:?}");
                }
            }
        }
        assert!(picks > 20 && returns > 100 && runs > 500);
    }

    #[test]
    fn a_home_crowd_helps_the_first_team() {
        // The same games, loud (three times a normal crowd, to show in a
        // small sample) and at a neutral site.
        let margin = |home: f32| -> i32 {
            (0..60)
                .map(|seed| {
                    let config = GameConfig {
                        home,
                        ..GameConfig::smart()
                    };
                    let b = Game::new(seed, squads(seed), config).play_out();
                    b.score[0] as i32 - b.score[1] as i32
                })
                .sum()
        };
        let (loud, neutral) = (margin(3.0), margin(0.0));
        assert!(loud > neutral + 120, "{loud} loud, {neutral} neutral");
    }

    #[test]
    fn same_seed_same_game() {
        let a = game(7).play_out();
        let b = game(7).play_out();
        assert_eq!(a.score, b.score);
        assert_eq!(a.stats, b.stats);
    }

    #[test]
    fn kneel_and_spike_formations_are_under_center() {
        use crate::formation::FORMATIONS;
        assert!(FORMATIONS[KNEEL_FORMATION].under_center);
        assert!(FORMATIONS[SPIKE_FORMATION].under_center);
    }

    #[test]
    fn no_kneel_that_hands_the_ball_over_with_time_left() {
        let mut g = game(1);
        // End of the first half, 4th down at his own 30: punt, don't kneel.
        g.period = 2;
        g.downs = Downs {
            down: 4,
            distance: 7.0,
            yard: 30.0,
            ball_y: MID,
        };
        assert!(!g.can_kneel_out(25.0));
        // 1st down there: kneeling runs it out.
        g.downs.down = 1;
        assert!(g.can_kneel_out(25.0));
        // Leading late on 4th down: only if the kneel itself ends it.
        g.period = 4;
        g.score = [g.score[0] + 7, g.score[1]];
        g.offense = 0;
        g.downs.down = 4;
        assert!(!g.can_kneel_out(1.5));
        assert!(g.can_kneel_out(0.5));
    }

    #[test]
    fn kneeling_out_the_half_milks_the_clock() {
        let mut g = game(1);
        g.period = 2;
        g.clock = 60.0;
        g.clock_state = Clock::Running;
        g.downs = Downs {
            down: 2,
            distance: 10.0,
            yard: 35.0,
            ball_y: MID,
        };
        assert_eq!(g.pace(), Pace::Milk);
    }

    #[test]
    fn downs_advance() {
        let d = Downs::first(25.0, MID);
        assert_eq!(d.label(), "1st & 10 at OWN 25");
        let goal = Downs::first(94.0, MID);
        assert_eq!(goal.label(), "1st & Goal at OPP 6");
    }

    #[test]
    fn clock_stops_at_the_two_minute_warning() {
        let mut g = game(1);
        g.period = 4;
        g.clock = 130.0;
        assert!(!g.run_clock(30.0));
        assert_eq!(g.clock, TWO_MINUTES);
        assert_eq!(g.clock_state, Clock::Stopped);
    }

    #[test]
    fn onside_kicks_are_a_last_resort() {
        let wanted = |period, clock, deficit: u16, timeouts| {
            let mut g = game(1);
            (g.period, g.clock) = (period, clock);
            g.score = [10, 10 + deficit];
            g.timeouts[0] = timeouts;
            g.onside_wanted(0)
        };
        // Time to get a stop, or not.
        assert!(!wanted(4, 110.0, 4, 3));
        assert!(wanted(4, 110.0, 4, 0));
        assert!(!wanted(4, 200.0, 11, 3));
        assert!(wanted(4, 110.0, 11, 1));
        // It's over, or it isn't time yet, or they're ahead.
        assert!(!wanted(4, 60.0, 17, 0));
        assert!(!wanted(3, 20.0, 11, 0));
        assert!(!wanted(4, 60.0, 0, 0));
    }

    #[test]
    fn a_coached_team_is_asked_and_the_game_goes_on() {
        let mut g = game(3);
        g.config.coach = Some(Coach::every_snap(0));
        let mut asked = 0;
        while !g.over {
            match g.next_play() {
                Some(mut p) => {
                    p.run();
                    g.finish_play(&p);
                }
                None if g.over => {}
                None => {
                    let d = g.decision().cloned().expect("waiting on a decision");
                    asked += 1;
                    g.answer(recommended(&d));
                }
            }
        }
        assert!(asked > 30, "asked {asked} times");
    }

    #[test]
    fn player_lines_add_up_and_wear_rotates_and_injures() {
        let mut config = GameConfig::smart();
        config.wear = Wear::ON;
        let mut injuries = 0;
        let mut backups = 0;
        for seed in 0..4 {
            let mut s = squads(seed);
            // Two more linemen each, so the line can rotate.
            for squad in &mut s {
                let dl: Vec<_> = squad
                    .players
                    .iter()
                    .filter(|(p, _)| *p == Position::Dl)
                    .copied()
                    .collect();
                for (k, (_, mut p)) in dl.into_iter().take(2).enumerate() {
                    p.id = 100 + k as u32;
                    squad.players.push((Position::Dl, p));
                }
            }
            let mut g = Game::new(seed, s, config.clone());
            let b = g.play_out();
            for t in 0..2 {
                let lines = &b.players[t];
                let sum = |f: fn(&PlayerLine) -> f32| lines.iter().map(f).sum::<f32>();
                let team = &b.stats[t];
                assert!((sum(|l| l.pass_yards) - team.pass_yards).abs() < 0.5);
                assert!((sum(|l| l.receiving_yards) - team.pass_yards).abs() < 0.5);
                assert!((sum(|l| l.rush_yards) - team.rush_yards).abs() < 0.5);
                assert_eq!(
                    sum(|l| l.receptions as f32) as u32,
                    team.completions,
                    "receptions"
                );
                assert_eq!(sum(|l| l.fg_made as f32) as u32, team.fg_made);
                assert!(sum(|l| l.tackles as f32) > 30.0);
                backups += lines
                    .iter()
                    .filter(|l| l.id >= 100 && l.snaps_defense > 0)
                    .count();
            }
            injuries += b.injuries.len();
        }
        assert!(backups >= 4, "rotation played {backups} backup linemen");
        assert!(
            (1..30).contains(&injuries),
            "{injuries} injuries in 4 games"
        );
    }

    #[test]
    fn overtime_ends_when_the_second_possession_ends_behind() {
        let mut g = game(2);
        g.score = [10, 10];
        g.period = 4;
        g.clock = 0.0;
        g.next = Next::Scrimmage;
        g.end_period();
        assert_eq!(g.period, 5);
        let first = g.overtime.unwrap().first;
        // The first team receives, kicks a field goal...
        g.give_ball(first, 25.0, MID);
        g.score(first, 3);
        // ...then the other team gets the ball and punts it back.
        g.give_ball(1 - first, 25.0, MID);
        assert_eq!(g.overtime.unwrap().stage, OtStage::Second);
        assert!(!g.over);
        g.give_ball(first, 20.0, MID);
        assert!(g.over);
    }
}
