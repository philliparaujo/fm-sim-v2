//! Measurement harness.
//!
//! - `plays [n] [seed]`: runs `n` independent plays (random spot, Uniform calls)
//!   and reports basic metrics plus speed.
//! - `play [seed] [index]`: prints one scrimmage play's calls and event log.
//! - `bench [ticks]`: runs the scrimmage world headless and reports speed.
//! - `determinism`: runs several seeds twice and fails if any run differs.
//! - `schedule [seed]`: prints a Standard-league schedule.
//! - `hash [seed] [ticks]`: prints the world's state hash after `ticks` ticks.
//!   CI compares it with the WASM build's hash to prove cross-platform determinism.
//!
//! Metrics are reported only; target bands (plan §8) are enforced in Phase 8.

use std::process::ExitCode;
use std::time::Instant;

use league::{LeagueConfig, schedule};
use sim::World;
use sim::events::{Outcome, PlayKind, PlayResult};
use sim::personnel::Squad;
use sim::play::{Play, PlaySetup};
use sim::playbook::{Coverage, DefenseCall, OffenseCall, PASS_CONCEPTS};
use sim::rng::Pcg32;
use sim::units::{FIELD_WIDTH, HASH_INSET, TICK_HZ, yard_line_to_x};
use sim::world::{Situation, scrimmage_play};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg_u64 = |i: usize, default: u64| {
        args.get(i)
            .and_then(|s| s.replace('_', "").parse().ok())
            .unwrap_or(default)
    };
    match args.first().map(String::as_str) {
        Some("plays") => plays(arg_u64(1, 20_000), arg_u64(2, 1)),
        Some("play") => print_play(arg_u64(1, 1), arg_u64(2, 0)),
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
                "usage: harness <plays [n] [seed] | play [seed] [index] | bench [ticks] | \
                 determinism | schedule [seed] | hash [seed] [ticks]>"
            );
            ExitCode::FAILURE
        }
    }
}

/// A random independent play: any spot between the 5s, any hash, Uniform calls.
fn random_play(seed: u64, index: u64, squads: &[Squad; 2]) -> Play {
    let mut rng = Pcg32::derive(seed, index);
    let los_x = yard_line_to_x(rng.range(5.0, 95.0));
    let ball_y = match rng.below(3) {
        0 => HASH_INSET,
        1 => FIELD_WIDTH / 2.0,
        _ => FIELD_WIDTH - HASH_INSET,
    };
    let offense = OffenseCall::uniform(&mut rng);
    let defense = DefenseCall::uniform(offense.formation().personnel, &mut rng);
    let setup = PlaySetup::new(los_x, ball_y, offense, defense, &squads[0], &squads[1]);
    Play::new(setup, rng)
}

#[derive(Default)]
struct Line {
    plays: u32,
    attempts: u32,
    completions: u32,
    pass_yards: f32,
    ints: u32,
    sacks: u32,
    sack_yards: f32,
    dropbacks: u32,
    throw_time: f32,
    throws: u32,
    air: f32,
    yac: f32,
    carries: u32,
    rush_yards: f32,
    stuffed: u32,
    explosive_runs: u32,
    tds: u32,
}

impl Line {
    fn add(&mut self, r: &PlayResult) {
        self.plays += 1;
        self.tds += u32::from(r.outcome == Outcome::Touchdown);
        match r.kind {
            PlayKind::Pass => {
                self.dropbacks += 1;
                if r.outcome == Outcome::Sack {
                    self.sacks += 1;
                    self.sack_yards += r.yards;
                }
                if r.is_attempt() {
                    self.attempts += 1;
                    self.ints += u32::from(r.outcome == Outcome::Interception);
                    if let Some(t) = r.time_to_throw {
                        self.throw_time += t;
                        self.throws += 1;
                    }
                    if r.is_completion() {
                        self.completions += 1;
                        self.pass_yards += r.yards;
                        self.air += r.air_yards.unwrap_or(0.0);
                        self.yac += r.yac.unwrap_or(0.0);
                    }
                }
            }
            PlayKind::Run => {
                self.carries += 1;
                self.rush_yards += r.yards;
                self.stuffed += u32::from(r.yards <= 0.0);
                self.explosive_runs += u32::from(r.yards >= 10.0);
            }
        }
    }

    fn pct(n: u32, d: u32) -> f32 {
        if d == 0 {
            0.0
        } else {
            100.0 * n as f32 / d as f32
        }
    }

    fn per(x: f32, d: u32) -> f32 {
        if d == 0 { 0.0 } else { x / d as f32 }
    }

    fn passing(&self) -> String {
        format!(
            "comp {:>5.1}%  Y/A {:>4.1}  INT {:>4.1}%  sack {:>4.1}%  TTT {:.2}s  aDOT {:>4.1}  YAC {:>4.1}",
            Self::pct(self.completions, self.attempts),
            Self::per(self.pass_yards, self.attempts),
            Self::pct(self.ints, self.attempts),
            Self::pct(self.sacks, self.dropbacks),
            Self::per(self.throw_time, self.throws),
            Self::per(self.air, self.completions),
            Self::per(self.yac, self.completions),
        )
    }

    fn rushing(&self) -> String {
        format!(
            "YPC {:>4.1}  stuffed {:>4.1}%  10+ {:>4.1}%",
            Self::per(self.rush_yards, self.carries),
            Self::pct(self.stuffed, self.carries),
            Self::pct(self.explosive_runs, self.carries),
        )
    }
}

fn plays(n: u64, seed: u64) -> ExitCode {
    let mut team_rng = Pcg32::derive(seed, u64::MAX);
    let squads = [
        Squad::placeholder(&mut team_rng),
        Squad::placeholder(&mut team_rng),
    ];
    let mut all = Line::default();
    let mut by_coverage: Vec<Line> = Coverage::ALL.iter().map(|_| Line::default()).collect();
    let mut by_concept: Vec<Line> = PASS_CONCEPTS.iter().map(|_| Line::default()).collect();
    let mut outcomes = [0u32; 8];
    let mut ticks = 0u64;
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut event_counts: std::collections::BTreeMap<String, u32> = Default::default();

    let start = Instant::now();
    for i in 0..n {
        let mut play = random_play(seed, i, &squads);
        let r = play.run().clone();
        ticks += u64::from(r.ticks);
        hash = (hash ^ u64::from(r.ticks) ^ u64::from(r.yards.to_bits()))
            .wrapping_mul(0x0100_0000_01b3);
        all.add(&r);
        let coverage = Coverage::ALL
            .iter()
            .position(|&c| c == play.setup.defense.coverage)
            .expect("known coverage");
        by_coverage[coverage].add(&r);
        if let sim::playbook::OffensePlay::Pass { concept } = play.setup.offense.play {
            by_concept[concept].add(&r);
        }
        outcomes[r.outcome as usize] += 1;
        for e in &play.events {
            let name = format!("{:?}", e.kind);
            let name = name
                .split([' ', '{'])
                .next()
                .unwrap_or_default()
                .to_string();
            *event_counts.entry(name).or_default() += 1;
        }
    }
    let secs = start.elapsed().as_secs_f64();

    let plays_per_sec = n as f64 / secs;
    println!(
        "{n} plays in {secs:.2} s: {plays_per_sec:.0} plays/s, {:.0} µs/play, {:.1} s avg play; \
         ~{:.0} ms per 130-play game",
        1e6 / plays_per_sec,
        ticks as f64 / n as f64 / f64::from(TICK_HZ),
        130_000.0 / plays_per_sec
    );
    println!("result hash {hash:016x}\n");
    println!("pass {:>6} plays  {}", all.dropbacks, all.passing());
    println!("run  {:>6} plays  {}", all.carries, all.rushing());
    println!(
        "touchdowns {:.1}% of plays\n",
        Line::pct(all.tds, all.plays)
    );

    let names = [
        "tackle",
        "out of bounds",
        "touchdown",
        "incomplete",
        "interception",
        "sack",
        "safety",
        "whistle",
    ];
    let shares: Vec<String> = names
        .iter()
        .zip(outcomes)
        .filter(|(_, c)| *c > 0)
        .map(|(name, c)| format!("{name} {:.1}%", Line::pct(c, all.plays)))
        .collect();
    println!("outcomes: {}", shares.join(", "));
    let events: Vec<String> = event_counts
        .iter()
        .map(|(name, c)| format!("{name} {:.2}", *c as f32 / n as f32))
        .collect();
    println!("events per play: {}\n", events.join(", "));

    println!("by coverage:");
    for (c, line) in Coverage::ALL.iter().zip(&by_coverage) {
        println!(
            "  {:<8} {}  |  {}",
            c.label(),
            line.passing(),
            line.rushing()
        );
    }
    println!("by pass concept:");
    for (c, line) in PASS_CONCEPTS.iter().zip(&by_concept) {
        println!("  {:<15} {}", c.name, line.passing());
    }
    ExitCode::SUCCESS
}

fn print_play(seed: u64, index: u64) -> ExitCode {
    let world = World::new(seed);
    let mut play = scrimmage_play(seed, index, &Situation::new_drive(), &world.squads);
    let f = play.setup.offense.formation();
    println!(
        "{} ({}) {}  vs  {} {}",
        f.name,
        f.personnel.label(),
        play.setup.offense.play_name(),
        play.setup.defense.package.label(),
        play.setup.defense.coverage.label()
    );
    play.run();
    for e in &play.events {
        println!("  {:>5.2}s  {:?}", e.tick as f32 / TICK_HZ as f32, e.kind);
    }
    println!("{}", play.summary().unwrap_or_default());
    println!("{:?}", play.result);
    ExitCode::SUCCESS
}

fn bench(ticks: u64) -> ExitCode {
    let mut world = World::new(1);
    let start = Instant::now();
    for _ in 0..ticks {
        world.step();
    }
    let secs = start.elapsed().as_secs_f64();
    let sim_seconds = ticks as f64 / f64::from(TICK_HZ);
    println!(
        "{ticks} ticks ({sim_seconds:.0} s of game time, {} plays) in {secs:.3} s",
        world.play_index
    );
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
            (w.state_hash(), w.play_index)
        };
        let ((a, plays), (b, _)) = (run(), run());
        let status = if a == b { "ok" } else { "MISMATCH" };
        ok &= a == b;
        println!("seed {seed:>20}: {a:016x} after {plays} plays {status}");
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
