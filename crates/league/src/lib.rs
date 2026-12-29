//! FM Sim league layer: everything outside a single game (plan §6).
//!
//! - [`config`]: the league's shape; [`schedule`]: the regular season.
//! - [`ratings`]: attributes, their mapping onto sim settings, OVR and
//!   grades; [`player`]: league players; [`names`]: name pools.
//! - [`team`]: identities, base rosters and the prospect pool.
//! - [`depth`]: depth charts and the squads games are played with.
//! - [`draft`]: the snake draft and CPU picks.
//! - [`training`]: weekly focus, intensity, installs and move unlocks.
//! - [`stats`]: season stats, leaders, awards and percentiles.
//! - [`units`]: how good each team's units have been, on one scale.
//! - [`season`]: a run from the draft to the champion, and saves.

pub mod config;
pub mod depth;
pub mod draft;
pub mod names;
pub mod player;
pub mod ratings;
pub mod schedule;
pub mod season;
pub mod stats;
pub mod team;
pub mod training;
pub mod units;

pub use config::LeagueConfig;
pub use season::Run;
