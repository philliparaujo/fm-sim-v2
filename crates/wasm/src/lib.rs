//! Browser API. Kept thin: it owns sim objects and copies state out as flat
//! arrays (per-tick snapshots) or JSON (per-play facts); all logic lives in
//! the `sim` and `league` crates.

use sim::World;
use sim::game::{Answer, Coach, Game, GameConfig};
use sim::personnel::Squad;
use sim::rng::Pcg32;
use sim::units::{ENDZONE_DEPTH, FIELD_WIDTH, GRAVITY, HASH_INSET, TICK_HZ, TOTAL_LENGTH};
use sim::world::{
    FLAG_CARRIER, FLAG_DOWN, FLAG_ENGAGED, FLAG_READ, FLAG_STUNNED, FLAG_TRACKING, SNAPSHOT_HEADER,
    SNAPSHOT_STRIDE,
};
use wasm_bindgen::prelude::*;

/// A running game the page can step and read from.
#[wasm_bindgen]
pub struct Sim {
    world: World,
    buf: Vec<f32>,
}

#[wasm_bindgen]
impl Sim {
    #[wasm_bindgen(constructor)]
    pub fn new(seed: u64) -> Sim {
        Sim {
            world: World::new(seed),
            buf: Vec::new(),
        }
    }

    /// Advances `ticks` physics ticks.
    pub fn step(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.world.step();
        }
    }

    /// Ticks elapsed since the sim started.
    pub fn tick(&self) -> f64 {
        self.world.tick as f64
    }

    /// Current state; layout given by `snapshotLayout()`.
    pub fn snapshot(&mut self) -> Vec<f32> {
        self.world.write_snapshot(&mut self.buf);
        self.buf.clone()
    }

    /// JSON: the current play's situation, calls, player labels and diagram.
    #[wasm_bindgen(js_name = playInfo)]
    pub fn play_info(&self) -> String {
        to_json(&self.world.play_info())
    }

    /// JSON: the current play's events so far, and its result once it's over.
    #[wasm_bindgen(js_name = playLog)]
    pub fn play_log(&self) -> String {
        to_json(&self.world.play_log())
    }

    /// JSON: the decision the game is waiting on (snapshot stage 3), or `null`.
    #[wasm_bindgen(js_name = pendingDecision)]
    pub fn pending_decision(&self) -> String {
        to_json(&self.world.decision_info())
    }

    /// Answers the pending decision with JSON like `{"FourthDown":"Go"}`
    /// (see `sim::game::Answer`). Returns false if it doesn't parse.
    pub fn answer(&mut self, json: &str) -> bool {
        match serde_json::from_str::<Answer>(json) {
            Ok(a) => {
                self.world.answer(a);
                true
            }
            Err(_) => false,
        }
    }

    /// Hands team `team`'s decisions (and, with `calls`, every play call) to
    /// the page; a team outside 0–1 gives them back to the AI.
    #[wasm_bindgen(js_name = setCoach)]
    pub fn set_coach(&mut self, team: i32, calls: bool) {
        let coach = (0..2).contains(&team).then_some(Coach {
            team: team as usize,
            calls,
        });
        self.world.set_coach(coach);
    }

    /// Hex hash of the full state, for checking determinism from the page.
    #[wasm_bindgen(js_name = stateHash)]
    pub fn state_hash(&self) -> String {
        format!("{:016x}", self.world.state_hash())
    }
}

/// JSON: a whole game played headless (Smart calls both ways): the box
/// score and the play-by-play.
#[wasm_bindgen(js_name = simulateGame)]
pub fn simulate_game(seed: u64) -> String {
    let mut rng = Pcg32::derive(seed, u64::MAX);
    let squads = [Squad::placeholder(&mut rng), Squad::placeholder(&mut rng)];
    let mut game = Game::new(seed, squads, GameConfig::smart());
    let box_score = game.play_out();
    to_json(&serde_json::json!({ "box": box_score, "log": game.log }))
}

fn to_json(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).unwrap_or_else(|e| format!("{{\"error\":\"{e}\"}}"))
}

#[wasm_bindgen(js_name = tickHz)]
pub fn tick_hz() -> u32 {
    TICK_HZ
}

/// [header length, per-player stride].
#[wasm_bindgen(js_name = snapshotLayout)]
pub fn snapshot_layout() -> Vec<u32> {
    vec![SNAPSHOT_HEADER as u32, SNAPSHOT_STRIDE as u32]
}

/// Per-player flag bits: [carrier, engaged, stunned, tracking, read, down].
#[wasm_bindgen(js_name = snapshotFlags)]
pub fn snapshot_flags() -> Vec<u8> {
    vec![
        FLAG_CARRIER,
        FLAG_ENGAGED,
        FLAG_STUNNED,
        FLAG_TRACKING,
        FLAG_READ,
        FLAG_DOWN,
    ]
}

/// Pose names in snapshot code order (see `sim::body`).
#[wasm_bindgen(js_name = poseNames)]
pub fn pose_names() -> Vec<String> {
    sim::body::POSES
        .iter()
        .map(|p| p.label().to_string())
        .collect()
}

/// [total length, width, end zone depth, hash inset] in yards.
#[wasm_bindgen(js_name = fieldDims)]
pub fn field_dims() -> Vec<f32> {
    vec![TOTAL_LENGTH, FIELD_WIDTH, ENDZONE_DEPTH, HASH_INSET]
}

/// Gravity in yards/s², to draw a pass's flight from its release.
#[wasm_bindgen]
pub fn gravity() -> f32 {
    GRAVITY
}

/// Number of regular-season games in the Standard league preset.
#[wasm_bindgen(js_name = standardSeasonGames)]
pub fn standard_season_games() -> u32 {
    league::LeagueConfig::standard().regular_season_games() as u32
}
