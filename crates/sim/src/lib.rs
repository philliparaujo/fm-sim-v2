//! FM Sim play and game simulation.
//!
//! The sim is deterministic: the same inputs and seed always produce the same
//! result, on every platform (native harness and the browser's WASM build).
//! That rule shapes the whole crate:
//! - all randomness comes from [`rng::Pcg32`] streams derived from the game seed;
//! - time advances in fixed ticks ([`units::TICK_HZ`]);
//! - transcendental math goes through [`math`] (backed by `libm`), never the
//!   platform's own `sin`/`cos`, which can differ between targets.
//!
//! World units are yards and seconds. Pixels only exist in the renderer.

mod agents;
pub mod analytics;
pub mod ball;
pub mod body;
pub mod broadcast;
pub mod calling;
mod collide;
mod coverage;
pub mod defense;
mod duel;
pub mod ep;
mod ep_table;
pub mod events;
pub mod formation;
pub mod game;
pub mod highlights;
pub mod kicking;
pub mod math;
pub mod passing;
pub mod personnel;
pub mod play;
pub mod playbook;
pub mod player_stats;
pub mod players;
mod qb;
pub mod rng;
mod run_game;
pub mod saved;
pub mod skills;
mod slide;
mod trench;
pub mod units;
pub mod wear;
pub mod world;

pub use world::World;
