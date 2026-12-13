//! Browser API. Kept thin: it owns sim objects and copies state out in flat
//! arrays; all logic lives in the `sim` and `league` crates.

use sim::World;
use sim::players::Slot;
use sim::units::{ENDZONE_DEPTH, FIELD_WIDTH, HASH_INSET, TICK_HZ, TOTAL_LENGTH};
use sim::world::{SNAPSHOT_HEADER, SNAPSHOT_STRIDE};
use wasm_bindgen::prelude::*;

/// A running simulation the page can step and read snapshots from.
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

    /// One slot index per player, in snapshot order (see `slotLabel`).
    #[wasm_bindgen(js_name = rosterSlots)]
    pub fn roster_slots(&self) -> Vec<u8> {
        self.world.players.slot.iter().map(|&s| s as u8).collect()
    }

    /// Hex hash of the full state, for checking determinism from the page.
    #[wasm_bindgen(js_name = stateHash)]
    pub fn state_hash(&self) -> String {
        format!("{:016x}", self.world.state_hash())
    }
}

#[wasm_bindgen(js_name = slotLabel)]
pub fn slot_label(slot: u8) -> String {
    Slot::from_index(slot).map_or("?", Slot::label).to_string()
}

/// True if the slot plays offense.
#[wasm_bindgen(js_name = slotIsOffense)]
pub fn slot_is_offense(slot: u8) -> bool {
    Slot::from_index(slot).is_some_and(|s| s.side() == sim::players::Side::Offense)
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

/// [total length, width, end zone depth, hash inset] in yards.
#[wasm_bindgen(js_name = fieldDims)]
pub fn field_dims() -> Vec<f32> {
    vec![TOTAL_LENGTH, FIELD_WIDTH, ENDZONE_DEPTH, HASH_INSET]
}

/// Number of regular-season games in the Standard league preset.
#[wasm_bindgen(js_name = standardSeasonGames)]
pub fn standard_season_games() -> u32 {
    league::LeagueConfig::standard().regular_season_games() as u32
}
