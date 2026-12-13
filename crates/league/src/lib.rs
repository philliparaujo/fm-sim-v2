//! FM Sim league layer: everything outside a single game.
//!
//! Phase 0 holds the league shape ([`config`]) and the schedule generator
//! ([`schedule`]). Rosters, draft, training and stats arrive in Phase 6.

pub mod config;
pub mod schedule;

pub use config::LeagueConfig;
