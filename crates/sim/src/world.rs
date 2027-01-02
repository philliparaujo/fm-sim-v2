//! The world the viewer watches: a full game (`game`), play by play.
//!
//! Between plays the world holds a dead-ball pause and a pre-snap look so a
//! watcher can read the formation. When a coached team has a decision to
//! make the world waits for [`World::answer`]; when the game ends it shows
//! the final for `FINAL_TICKS`, then starts the next game (seed + 1). A
//! world made from a league game ([`World::from_game`]) stays on the final.
//!
//! A watcher can skip plays ([`World::skip_play`], [`World::sim_until`]):
//! they run headless, exactly as they would on screen. Each play keeps its
//! pre-snap state, so it can be watched again ([`Replay`]) from any camera.
//!
//! Play `n` of a game uses random stream `derive(seed, n)` for everything
//! that happens in it, so any play replays on its own from its setup and
//! index.

use serde::{Deserialize, Serialize};

use crate::ball::BallState;
use crate::body::body;
use crate::events::{Event, PlayResult};
use crate::game::{
    Answer, Coach, Decision, Game, GameConfig, PlayRecord, clock_label, recommended,
};
use crate::personnel::Squad;
use crate::play::{Phase, Play, PlaySetup};
use crate::playbook::{DefenseCall, OffenseCall};
use crate::players::ON_FIELD;
use crate::rng::Pcg32;
use crate::units::{DT, ENDZONE_DEPTH, FIELD_WIDTH, TOTAL_LENGTH, yard_line_to_x};

/// Snapshot layout: a header, then one fixed-size record per player.
/// Header: ball x, y, z, ball state, player count, play index, stage
/// (0 pre-snap, 1 live, 2 dead, 3 waiting on a decision, 4 final), event
/// count, line of scrimmage x, first-down x (past the goal line when there
/// is none), period, game clock (seconds), score of team 0, score of team
/// 1, the team in the offense slots, the team with the ball (the kicking
/// team on a kick).
pub const SNAPSHOT_HEADER: usize = 16;
/// Per-player record: x, y, vx, vy, flags (`FLAG_*` bits), height of his
/// feet off the turf (jumping), then his body (see [`crate::body`]): facing
/// (radians), pose code (index into [`crate::body::POSES`]), pose time, pose
/// direction (radians).
pub const SNAPSHOT_STRIDE: usize = 10;
pub const FLAG_CARRIER: u8 = 1;
pub const FLAG_ENGAGED: u8 = 2;
pub const FLAG_STUNNED: u8 = 4;
/// Watching the ball in the air.
pub const FLAG_TRACKING: u8 = 8;
/// The receiver the QB is looking at.
pub const FLAG_READ: u8 = 16;
/// Knocked off his feet (a truck, a stiff-arm, a tackle).
pub const FLAG_DOWN: u8 = 32;

/// Pause after the whistle, then the pre-snap look, then the final, in ticks.
const DEAD_BALL_TICKS: u64 = 45;
const PRE_SNAP_TICKS: u64 = 36;
const FINAL_TICKS: u64 = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    PreSnap { snap_at: u64 },
    Live,
    Dead { next_at: u64 },
    Waiting,
    Final { restart_at: u64 },
}

/// The scoreboard as of the snap of the current play.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Board {
    pub score: [u16; 2],
    pub period: u8,
    /// Seconds left in the period at the snap.
    pub clock: f32,
    pub timeouts: [u8; 2],
    /// The team with the ball (the kicking team on a kick).
    pub possession: usize,
    /// The team in the offense slots (the receiving team on a kick).
    pub offense_slots: usize,
    /// The down and distance, or the kind of play ("Kickoff", "2-point try").
    pub situation: String,
    /// The play's name ("Mesh", "Punt").
    pub play: String,
    pub los_x: f32,
    /// Past the goal line when there's no line to gain (kicks, goal to go).
    pub first_down_x: f32,
    /// The clock runs during this play.
    pub timed: bool,
}

#[derive(Clone, Debug)]
pub struct World {
    pub seed: u64,
    pub tick: u64,
    /// Games finished; game `n` is seeded `seed + n`.
    pub games: u64,
    /// The index of `play` in its game.
    index: u64,
    pub game: Game,
    pub play: Play,
    pub board: Board,
    config: GameConfig,
    stage: Stage,
    /// Start the next game after the final.
    restart: bool,
    /// `play` as it was at the snap, and the play before it.
    start: Play,
    last: Option<Replay>,
}

impl World {
    pub fn new(seed: u64) -> Self {
        Self::with_config(seed, GameConfig::smart())
    }

    pub fn with_config(seed: u64, config: GameConfig) -> Self {
        let game = new_game(seed, config.clone());
        let mut w = Self::from_game(game);
        w.restart = true;
        w
    }

    /// Watches `game` (not yet started) to its final, and stays there.
    pub fn from_game(mut game: Game) -> Self {
        let config = game.config.clone();
        let play = game.next_play().expect("a new game opens with a kickoff");
        let board = board(&game, &play);
        Self {
            seed: game.seed,
            tick: 0,
            games: 0,
            index: 0,
            start: play.clone(),
            game,
            play,
            board,
            config,
            stage: Stage::PreSnap {
                snap_at: PRE_SNAP_TICKS,
            },
            restart: false,
            last: None,
        }
    }

    /// The game is over and its final is showing.
    pub fn is_final(&self) -> bool {
        matches!(self.stage, Stage::Final { .. })
    }

    /// The play on the field has been run (it's dead, or the world waits
    /// on a decision or shows the final).
    pub fn play_done(&self) -> bool {
        matches!(
            self.stage,
            Stage::Dead { .. } | Stage::Waiting | Stage::Final { .. }
        )
    }

    /// Runs the play on the field to its end headless (if it hasn't been
    /// run) and sets up the next. Returns the record of the play run, if
    /// one was; nothing happens while a decision waits or at the final.
    pub fn skip_play(&mut self) -> Option<&PlayRecord> {
        match self.stage {
            Stage::PreSnap { .. } | Stage::Live => {
                while !self.play.is_over() {
                    self.play.step();
                }
                self.game.finish_play(&self.play);
                self.next_play();
                self.game.log.last()
            }
            Stage::Dead { .. } => {
                self.next_play();
                None
            }
            Stage::Waiting | Stage::Final { .. } => None,
        }
    }

    /// Skips plays until `stop` holds or the game ends, answering any
    /// decision with the recommendation. Calls `each` with every play run
    /// (its replay and record).
    pub fn sim_until(
        &mut self,
        stop: impl Fn(&World) -> bool,
        mut each: impl FnMut(&Replay, &PlayRecord),
    ) {
        while !self.is_final() && !stop(self) {
            if let Some(d) = self.decision().cloned() {
                self.answer(recommended(&d));
                continue;
            }
            if let Some((replay, rec)) = self.run_play() {
                each(&replay, &rec);
            }
        }
    }

    /// Runs the next play headless (past any dead-ball pause): its replay
    /// and its record. `None` while a decision waits or at the final.
    pub fn run_play(&mut self) -> Option<(Replay, PlayRecord)> {
        if matches!(self.stage, Stage::Dead { .. }) {
            self.next_play();
        }
        if !matches!(self.stage, Stage::PreSnap { .. } | Stage::Live) {
            return None;
        }
        let replay = self.replay_current();
        self.skip_play().cloned().map(|rec| (replay, rec))
    }

    /// The play on the field from its snap, to watch again.
    fn replay_current(&self) -> Replay {
        Replay::new(self.start.clone(), self.board.clone(), self.index)
    }

    /// The last play run, to watch again.
    pub fn replay(&self) -> Option<Replay> {
        if self.play_done() {
            Some(self.replay_current())
        } else {
            self.last.clone()
        }
    }

    /// The index of the play on the field in its game.
    pub fn play_index(&self) -> u64 {
        self.index
    }

    /// Hands decisions for `team` to the watcher from the next one on
    /// (`None`: the AI decides everything).
    pub fn set_coach(&mut self, coach: Option<Coach>) {
        self.config.coach = coach;
        self.game.config.coach = coach;
    }

    /// The decision the world is waiting on.
    pub fn decision(&self) -> Option<&Decision> {
        match self.stage {
            Stage::Waiting => self.game.decision(),
            _ => None,
        }
    }

    /// The decision with the situation it's for, for the viewer.
    pub fn decision_info(&self) -> Option<DecisionInfo<'_>> {
        self.decision().map(|decision| DecisionInfo {
            decision,
            situation: self.game.upcoming(),
            clock: clock_label(self.game.clock),
        })
    }

    pub fn answer(&mut self, answer: Answer) {
        if self.stage == Stage::Waiting {
            self.game.answer(answer);
            self.next_play();
        }
    }

    /// Advances the world by one tick.
    pub fn step(&mut self) {
        self.tick += 1;
        match self.stage {
            Stage::PreSnap { snap_at } => {
                if self.tick >= snap_at {
                    self.stage = Stage::Live;
                    self.play.step();
                }
            }
            Stage::Live => {
                self.play.step();
                if self.play.is_over() {
                    self.game.finish_play(&self.play);
                    self.stage = Stage::Dead {
                        next_at: self.tick + DEAD_BALL_TICKS,
                    };
                }
            }
            Stage::Dead { next_at } => {
                // Players pull up and the ball settles while the next play is set.
                self.play.step();
                if self.tick >= next_at {
                    self.next_play();
                }
            }
            Stage::Waiting => {}
            Stage::Final { restart_at } => {
                if self.restart && self.tick >= restart_at {
                    self.games += 1;
                    self.game = new_game(self.seed.wrapping_add(self.games), self.config.clone());
                    self.next_play();
                }
            }
        }
    }

    fn next_play(&mut self) {
        match self.game.next_play() {
            Some(play) => {
                let done = std::mem::replace(&mut self.start, play.clone());
                self.last = Some(Replay::new(done, self.board.clone(), self.index));
                self.index = self.game.play_index;
                self.board = board(&self.game, &play);
                self.play = play;
                self.stage = Stage::PreSnap {
                    snap_at: self.tick + PRE_SNAP_TICKS,
                };
            }
            None if self.game.over => {
                self.board.score = self.game.score;
                self.board.clock = 0.0;
                self.board.situation = "Final".to_string();
                self.stage = Stage::Final {
                    restart_at: self.tick + FINAL_TICKS,
                };
            }
            None => self.stage = Stage::Waiting,
        }
    }

    /// The game clock now: the snap's, less the live play's time.
    pub fn clock(&self) -> f32 {
        match self.stage {
            Stage::Live if self.board.timed => {
                (self.board.clock - self.play.tick as f32 * DT).max(0.0)
            }
            Stage::Live | Stage::PreSnap { .. } => self.board.clock,
            _ => self.game.clock,
        }
    }

    /// The score now (it changes at the whistle).
    fn score(&self) -> [u16; 2] {
        match self.stage {
            Stage::PreSnap { .. } | Stage::Live => self.board.score,
            _ => self.game.score,
        }
    }

    fn stage_code(&self) -> u8 {
        match self.stage {
            Stage::PreSnap { .. } => 0,
            Stage::Live => 1,
            Stage::Dead { .. } => 2,
            Stage::Waiting => 3,
            Stage::Final { .. } => 4,
        }
    }

    /// Writes the render snapshot (see [`SNAPSHOT_HEADER`], [`SNAPSHOT_STRIDE`]) into `out`.
    pub fn write_snapshot(&self, out: &mut Vec<f32>) {
        let score = self.score();
        write_snapshot(
            &self.play,
            &self.board,
            [
                self.index as f32,
                f32::from(self.stage_code()),
                self.clock(),
                f32::from(score[0]),
                f32::from(score[1]),
            ],
            out,
        );
    }

    /// FNV-1a hash over the full physical state, for determinism checks.
    pub fn state_hash(&self) -> u64 {
        let mut h = Fnv::default();
        h.u64(self.tick);
        h.u64(self.index);
        h.u64(u64::from(self.game.score[0]) << 16 | u64::from(self.game.score[1]));
        h.f32s(&[self.game.clock]);
        let p = &self.play;
        for i in 0..p.players.len() {
            let (pos, vel) = (p.players.pos[i], p.players.vel[i]);
            h.f32s(&[pos.x, pos.y, vel.x, vel.y, p.players.z[i]]);
        }
        let (b, bv) = (p.ball.pos, p.ball.vel);
        h.f32s(&[b.x, b.y, b.z, bv.x, bv.y, bv.z]);
        h.u64(p.ball.state as u64);
        h.u64(p.events.len() as u64);
        h.0
    }

    pub fn ball_is_held(&self) -> bool {
        self.play.ball.state == BallState::Held
    }

    /// Static facts about the current play, for the viewer.
    pub fn play_info(&self) -> PlayInfo<'_> {
        play_info(&self.play, &self.board, self.index, self.games)
    }

    /// What has happened on the current play so far.
    pub fn play_log(&self) -> PlayLog<'_> {
        play_log(&self.play, &self.board, self.index)
    }
}

/// The render snapshot of `p` (see [`SNAPSHOT_HEADER`]): `live` is the
/// play index, stage code, clock and score, which the caller knows.
fn write_snapshot(p: &Play, board: &Board, live: [f32; 5], out: &mut Vec<f32>) {
    out.clear();
    let b = p.ball.pos;
    let [index, stage, clock, s0, s1] = live;
    out.extend_from_slice(&[
        b.x,
        b.y,
        b.z,
        f32::from(p.ball.state as u8),
        p.players.len() as f32,
        index,
        stage,
        p.events.len() as f32,
        board.los_x,
        board.first_down_x,
        f32::from(board.period),
        clock,
        s0,
        s1,
        board.offense_slots as f32,
        board.possession as f32,
    ]);
    for i in 0..p.players.len() {
        let (pos, vel) = (p.players.pos[i], p.players.vel[i]);
        let mut flags = 0;
        if p.holder == Some(i) {
            flags |= FLAG_CARRIER;
        }
        if p.engaged[i].is_some() {
            flags |= FLAG_ENGAGED;
        }
        if p.tick < p.stun_until[i] {
            flags |= FLAG_STUNNED;
        }
        if p.tick < p.floored[i] {
            flags |= FLAG_DOWN;
        }
        if p.phase == Phase::Air && p.tracking(i) {
            flags |= FLAG_TRACKING;
        }
        if p.phase == Phase::Backfield && p.eyes == Some(i) {
            flags |= FLAG_READ;
        }
        let b = body(p, i);
        out.extend_from_slice(&[
            pos.x,
            pos.y,
            vel.x,
            vel.y,
            f32::from(flags),
            p.players.z[i],
            b.facing,
            f32::from(b.pose.code()),
            b.t,
            b.dir,
        ]);
    }
}

fn play_info<'a>(p: &'a Play, b: &Board, index: u64, games: u64) -> PlayInfo<'a> {
    let formation = p.setup.offense.formation();
    let kick = p.setup.kick;
    let slot_team = |i: usize| {
        if i < 11 {
            b.offense_slots
        } else {
            1 - b.offense_slots
        }
    };
    PlayInfo {
        index,
        game: games,
        situation: b.situation.clone(),
        score: b.score,
        period: b.period,
        clock: clock_label(b.clock),
        timeouts: b.timeouts,
        possession: b.possession,
        offense_slots: b.offense_slots,
        los_x: b.los_x,
        first_down_x: b.first_down_x,
        kick: kick.map(|k| k.label()),
        formation: if kick.is_some() { "" } else { formation.name },
        personnel: if kick.is_some() {
            ""
        } else {
            formation.personnel.label()
        },
        play: b.play.clone(),
        package: if kick.is_some() {
            ""
        } else {
            p.setup.defense.package.label()
        },
        coverage: if kick.is_some() {
            String::new()
        } else {
            p.setup.defense.coverage_label()
        },
        players: (0..ON_FIELD)
            .map(|i| PlayerInfo {
                id: p.setup.profiles[i].id,
                label: p.roles[i].label(),
                position: p.players.position[i].label(),
                offense: i < 11,
                team: slot_team(i),
                mass: p.players.phys[i].mass,
            })
            .collect(),
        diagram: &p.diagram,
    }
}

fn play_log<'a>(p: &'a Play, b: &Board, index: u64) -> PlayLog<'a> {
    PlayLog {
        index,
        events: &p.events,
        result: p.result.as_ref(),
        summary: p.summary(),
        text: p.text(),
        by: p.made_by(b.possession),
        live: p.phase != Phase::Dead && p.phase != Phase::PreSnap,
    }
}

/// A play watched again from its snap: an instant replay, or a clip in a
/// highlight reel. It runs exactly as it did (same setup, same random
/// stream), shows the scoreboard as it was at the snap, and holds a
/// moment at each end.
#[derive(Clone, Debug)]
pub struct Replay {
    pub play: Play,
    pub board: Board,
    pub index: u64,
    tick: u64,
    stage: Stage,
}

impl Replay {
    pub fn new(play: Play, board: Board, index: u64) -> Self {
        Self {
            play,
            board,
            index,
            tick: 0,
            stage: Stage::PreSnap {
                snap_at: PRE_SNAP_TICKS,
            },
        }
    }

    pub fn step(&mut self) {
        self.tick += 1;
        match self.stage {
            Stage::PreSnap { snap_at } if self.tick >= snap_at => {
                self.stage = Stage::Live;
                self.play.step();
            }
            Stage::Live => {
                self.play.step();
                if self.play.is_over() {
                    self.stage = Stage::Dead {
                        next_at: self.tick + DEAD_BALL_TICKS,
                    };
                }
            }
            Stage::Dead { next_at } => {
                self.play.step();
                if self.tick >= next_at {
                    self.stage = Stage::Final { restart_at: 0 };
                }
            }
            _ => {}
        }
    }

    /// The index of the play in its game.
    pub fn index(&self) -> u64 {
        self.index
    }

    /// The clip has run and held its last frame.
    pub fn is_done(&self) -> bool {
        matches!(self.stage, Stage::Final { .. })
    }

    pub fn write_snapshot(&self, out: &mut Vec<f32>) {
        let (stage, clock) = match self.stage {
            Stage::PreSnap { .. } => (0.0, self.board.clock),
            Stage::Live => {
                let used = if self.board.timed {
                    self.play.tick as f32 * DT
                } else {
                    0.0
                };
                (1.0, (self.board.clock - used).max(0.0))
            }
            _ => (2.0, self.board.clock),
        };
        let s = self.board.score;
        write_snapshot(
            &self.play,
            &self.board,
            [
                self.index as f32,
                stage,
                clock,
                f32::from(s[0]),
                f32::from(s[1]),
            ],
            out,
        );
    }

    pub fn play_info(&self) -> PlayInfo<'_> {
        play_info(&self.play, &self.board, self.index, 0)
    }

    pub fn play_log(&self) -> PlayLog<'_> {
        play_log(&self.play, &self.board, self.index)
    }
}

fn new_game(seed: u64, config: GameConfig) -> Game {
    let mut team_rng = Pcg32::derive(seed, u64::MAX);
    let squads = [
        Squad::placeholder(&mut team_rng),
        Squad::placeholder(&mut team_rng),
    ];
    Game::new(seed, squads, config)
}

pub(crate) fn board(game: &Game, play: &Play) -> Board {
    let kick = game.current_kick();
    let first_down_x = match kick {
        Some(_) => TOTAL_LENGTH,
        None if game.downs.goal_to_go() => TOTAL_LENGTH,
        None => ENDZONE_DEPTH + game.downs.line_to_gain(),
    };
    let (label, situation) = game.current();
    let timed = !matches!(kick, Some(k) if k == crate::kicking::KickKind::ExtraPoint)
        && situation != crate::game::TWO_POINT_LABEL;
    Board {
        score: game.score,
        period: game.period,
        clock: game.clock,
        timeouts: game.timeouts,
        possession: game.offense,
        offense_slots: game.offense_slots(),
        situation: if situation.is_empty() {
            label.to_string()
        } else {
            situation.to_string()
        },
        play: label.to_string(),
        los_x: play.setup.los_x,
        first_down_x,
        timed,
    }
}

/// A lone scrimmage play `index` seeded `seed` (1st and 10 at the 25,
/// Uniform calls, its own random stream), for the harness's debug views.
pub fn scrimmage_play(seed: u64, index: u64, squads: &[Squad; 2]) -> Play {
    let mut rng = Pcg32::derive(seed, index);
    let offense = OffenseCall::uniform(&mut rng);
    let defense = DefenseCall::uniform(offense.formation().personnel, &mut rng);
    let setup = PlaySetup::new(
        yard_line_to_x(25.0),
        FIELD_WIDTH / 2.0,
        offense,
        defense,
        &squads[0],
        &squads[1],
    );
    Play::new(setup, rng)
}

#[derive(Serialize)]
pub struct DecisionInfo<'a> {
    #[serde(flatten)]
    pub decision: &'a Decision,
    pub situation: String,
    pub clock: String,
}

#[derive(Serialize)]
pub struct PlayInfo<'a> {
    pub index: u64,
    /// Games finished before this one.
    pub game: u64,
    pub situation: String,
    pub score: [u16; 2],
    pub period: u8,
    pub clock: String,
    pub timeouts: [u8; 2],
    pub possession: usize,
    pub offense_slots: usize,
    pub los_x: f32,
    pub first_down_x: f32,
    pub kick: Option<&'static str>,
    pub formation: &'static str,
    pub personnel: &'static str,
    pub play: String,
    pub package: &'static str,
    pub coverage: String,
    pub players: Vec<PlayerInfo>,
    pub diagram: &'a crate::play::Diagram,
}

#[derive(Serialize)]
pub struct PlayerInfo {
    /// His id in the squad (a league player's id).
    pub id: u32,
    pub label: &'static str,
    pub position: &'static str,
    pub offense: bool,
    /// Which team (0 or 1) he plays for.
    pub team: usize,
    /// Pounds.
    pub mass: f32,
}

#[derive(Serialize)]
pub struct PlayLog<'a> {
    pub index: u64,
    pub events: &'a [Event],
    pub result: Option<&'a PlayResult>,
    pub summary: Option<String>,
    /// The summary with players' ids, and the team that made the play
    /// (`Play::text`, `Play::made_by`).
    pub text: Option<String>,
    pub by: usize,
    pub live: bool,
}

struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv {
    fn bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }

    fn u64(&mut self, v: u64) {
        self.bytes(&v.to_le_bytes());
    }

    fn f32s(&mut self, vs: &[f32]) {
        for v in vs {
            self.bytes(&v.to_bits().to_le_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(seed: u64, ticks: u32) -> World {
        let mut w = World::new(seed);
        for _ in 0..ticks {
            w.step();
        }
        w
    }

    #[test]
    fn same_seed_same_world() {
        assert_eq!(run(11, 3000).state_hash(), run(11, 3000).state_hash());
    }

    #[test]
    fn different_seed_different_world() {
        assert_ne!(run(11, 3000).state_hash(), run(12, 3000).state_hash());
    }

    #[test]
    fn the_game_keeps_running_plays() {
        let w = run(5, 30 * 300);
        assert!(
            w.play_index() >= 20,
            "only {} plays in 5 minutes",
            w.play_index()
        );
        assert!(w.game.clock < crate::game::QUARTER || w.game.period > 1);
    }

    #[test]
    fn a_play_replays_alone_from_its_setup() {
        // Each play inside a running world matches the play rebuilt from
        // the setup it was built from (before `Play::new` adjusted it).
        for seed in [9u64, 3, 21] {
            let config = crate::game::GameConfig {
                highlights: true,
                ..crate::game::GameConfig::smart()
            };
            let mut w = World::with_config(seed, config);
            for i in 1..40u64 {
                while w.play_index() < i {
                    w.step();
                }
                assert_eq!(
                    w.stage_code(),
                    0,
                    "a new play starts with the pre-snap look"
                );
                let (index, setup) = w.game.snap.clone().expect("highlights keep the setup");
                assert_eq!(index, i);
                let mut alone = Play::new(setup, Pcg32::derive(w.game.seed, i));
                let mut inside = w.play.clone();
                assert_eq!(alone.run(), inside.run(), "seed {seed} play {i}");
            }
        }
    }

    #[test]
    fn snapshot_has_documented_layout() {
        let w = run(3, 10);
        let mut buf = Vec::new();
        w.write_snapshot(&mut buf);
        assert_eq!(buf.len(), SNAPSHOT_HEADER + SNAPSHOT_STRIDE * ON_FIELD);
        assert_eq!(buf[4] as usize, ON_FIELD);
        assert_eq!(buf[10], 1.0);
    }

    #[test]
    fn a_coached_world_waits_for_an_answer() {
        let mut w = World::new(4);
        w.set_coach(Some(Coach::every_snap(0)));
        let mut waited = false;
        for _ in 0..30 * 120 {
            w.step();
            if let Some(d) = w.decision().cloned() {
                waited = true;
                w.answer(crate::game::recommended(&d));
            }
        }
        assert!(waited);
    }
}
