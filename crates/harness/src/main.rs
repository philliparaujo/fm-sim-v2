//! Measurement harness. Phase 0 commands:
//!
//! - `bench [ticks]`: runs the world headless and reports simulation speed.
//! - `determinism`: runs several seeds twice and fails if any run differs.
//! - `schedule [seed]`: prints a Standard-league schedule.
//! - `hash [seed] [ticks]`: prints the world's state hash after `ticks` ticks.
//!   CI compares it with the WASM build's hash to prove cross-platform determinism.
//!
//! Later phases add full games and seasons, stat reports, and the
//! expected-points table.

use std::process::ExitCode;
use std::time::Instant;

use league::{LeagueConfig, schedule};
use sim::World;
use sim::rng::Pcg32;
use sim::units::TICK_HZ;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg_u64 = |i: usize, default: u64| {
        args.get(i)
            .and_then(|s| s.replace('_', "").parse().ok())
            .unwrap_or(default)
    };
    match args.first().map(String::as_str) {
        Some("bench") => bench(arg_u64(1, 1_000_000)),
        Some("determinism") => determinism(),
        Some("schedule") => print_schedule(arg_u64(1, 1)),
        Some("hash") => {
            let mut w = World::new(arg_u64(1, 42));
            for _ in 0..arg_u64(2, 18_000) {
                w.step();
            }
            println!("{:016x}", w.state_hash());
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!(
                "usage: harness <bench [ticks] | determinism | schedule [seed] | hash [seed] [ticks]>"
            );
            ExitCode::FAILURE
        }
    }
}

fn bench(ticks: u64) -> ExitCode {
    let mut world = World::new(1);
    let start = Instant::now();
    for _ in 0..ticks {
        world.step();
    }
    let secs = start.elapsed().as_secs_f64();
    let sim_seconds = ticks as f64 / f64::from(TICK_HZ);
    println!("{ticks} ticks ({sim_seconds:.0} s of game time) in {secs:.3} s");
    println!(
        "{:.0} ticks/s, {:.0}x real time, final hash {:016x}",
        ticks as f64 / secs,
        sim_seconds / secs,
        world.state_hash()
    );
    ExitCode::SUCCESS
}

fn determinism() -> ExitCode {
    const TICKS: u32 = 30 * 600;
    let mut ok = true;
    for seed in [0, 1, 42, 9_999, u64::MAX] {
        let run = || {
            let mut w = World::new(seed);
            for _ in 0..TICKS {
                w.step();
            }
            w.state_hash()
        };
        let (a, b) = (run(), run());
        let status = if a == b { "ok" } else { "MISMATCH" };
        ok &= a == b;
        println!("seed {seed:>20}: {a:016x} {status}");
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn print_schedule(seed: u64) -> ExitCode {
    let config = LeagueConfig::standard();
    let s = schedule::generate(&config, &mut Pcg32::new(seed, 1));
    for (d, teams) in s.divisions.iter().enumerate() {
        println!("division {d}: {teams:?}");
    }
    for week in 0..s.weeks() {
        let games: Vec<String> = s
            .games_in_week(week)
            .map(|g| format!("{}@{}", g.away, g.home))
            .collect();
        println!("week {:>2}: {}", week + 1, games.join("  "));
    }
    ExitCode::SUCCESS
}
