//! Measurement harness.
//!
//! - `plays [n] [seed]`: runs `n` independent plays (random spot, Uniform
//!   calls, squads drawn from a pool of `SQUAD_POOL`) and reports metrics plus speed: passing and rushing lines, the pass
//!   rush and run game by concept, how targeted balls ended (the catch
//!   contest), targets by formation role (X, Z, Y, RB, ...), throw types
//!   and placement, the open field (duels by move
//!   and technique, yards after contact, fumbles), and balance tables:
//!   pass concepts, routes and run concepts against each coverage, and run
//!   concepts against each front.
//! - `pocket [n] [seed]`: the same plays with every passer's pocket
//!   ratings low, average and high, and what changes: sacks, pressure
//!   that becomes a sack, time to throw, leaving the tackle box, throws
//!   from outside it, scrambles and yards per dropback.
//! - `play [seed] [index]`: prints one scrimmage play's calls and event log.
//! - `trace [seed] [index]`: replays that play and prints, every 0.1 s, the
//!   ball, the pass target (or carrier) and the two defenders nearest him.
//! - `field [seed] [index] [every]`: replays that play and prints all 22
//!   players' spots, jobs and blocks every `every` decisions (0.1 s each).
//! - `games [n] [seed]`: plays `n` full Smart-vs-Smart games (squads from
//!   the pool) and reports the game-level bands: points, 3rd-down rate,
//!   passing and rushing lines, kicking, overtime and ties, and speed.
//! - `game [seed]`: prints one game's play-by-play and box score.
//! - `ep [n] [seed]`: measures the expected-points tables (`sim::ep`) from
//!   `n` games and rewrites `crates/sim/src/ep_table.rs`.
//! - `bench [ticks]`: runs the scrimmage world headless and reports speed.
//! - `determinism`: runs several seeds' worlds and full games, and a whole
//!   league run, twice and fails if any run differs.
//! - `schedule [seed]`: prints a Standard-league schedule.
//! - `season [seed]`: plays a whole all-CPU run (draft, 14 weeks,
//!   playoffs) and prints the draft's first round, standings, playoffs,
//!   leaders, awards and injuries.
//! - `seasons [n] [seed]`: plays `n` runs on all cores and reports the
//!   game bands with league rosters (fatigue and injuries on), injuries
//!   and snap shares, target shares by depth (WR1, TE1, RB1, ...), how
//!   well team strength predicts winning, and speed.
//! - `nfl [n] [seed]`: plays `n` runs' regular-season schedules (week-one
//!   rosters, Smart calls) and prints play-level measures beside typical
//!   NFL values: time to throw, depth of target, air yards and yards after
//!   the catch, separation, targets by depth and position, yards before
//!   and after contact, stuffs and explosive runs, and the defensive
//!   packages used inside the 2 and on 3rd/4th and 1.
//! - `rush [n] [seed]`: one pass rusher at each of four tiers (poor to
//!   elite) in a game of average players: how often he's doubled, and his
//!   wins, pressures and sacks alone and doubled, beside a teammate's.
//! - `cover [n] [seed]`: receivers at each tier against defensive backs at
//!   each tier, in man and in zone: separation, and what throws at them do.
//! - `late [n] [seed]`: how long passers hold the ball and what comes of it
//!   by how long, how long pass plays last, and scrambles: how many, which
//!   way, and whether a lineman meets them.
//! - `coach [n] [seed]`: coach mode against the AI. One side of each of
//!   `n` games (alternating) calls every snap from coach mode's three
//!   suggestions by a fixed policy (always the recommendation, always the
//!   second or third, or at random) and takes the recommended answer to
//!   every other decision; the other side is the AI. Reports the coached
//!   side's win% and point margin per policy, beside the AI coaching itself.
//! - `bands [n] [seed]`: `seasons`, then fails unless every band (`BANDS`,
//!   plan §8) holds. CI runs it.
//! - `concepts [n] [seed]`: how each pass and run concept does over `n`
//!   league runs (calls, average and median yards, big plays, sacks, time to
//!   throw), and which ones the week's and season's best plays come from.
//!   With `CONCEPT=<part of a pass concept's name>` in the environment, also
//!   how it does against each coverage.
//! - `targets [n] [seed]`: the season-long numbers beside their targets over
//!   `n` 32-team league runs: the pass rush and who gets the sacks, the
//!   backs' carries and yards before contact, runs inside, outside and by
//!   jet, each coverage, quarterbacks' running by kind, season leaders and
//!   what the best plays are.
//! - `units [n] [seed]`: how each stat and unit score (`league::units`)
//!   goes with point differential over `n` 32-team seasons: over the whole
//!   season, and the first half's against the second half's points. Then
//!   what each unit is worth in points a game (least squares), to set the
//!   weights by.
//! - `gameplan [n] [seed]`: whether a game plan pays. `n` 12-team seasons,
//!   each played three times from the same draft with a third of the league
//!   never game-planning, a third every week and a third by the staff's
//!   rule, turning so every team tries all three. Reports each choice's
//!   regular-season win % and its starters' OVR at season's end.
//! - `legs [n] [seed]`: a pocket and a mobile passer against no watch, a
//!   contain rush and a spy, and which way he leaves by his ESC.
//! - `passer [n] [seed]`: what a σ of each passing rating is worth in
//!   points a game, to set the QB's OVR weights by.
//! - `kicks [n] [seed]`: what a σ of each kicker's, punter's and returner's
//!   rating is worth on a kickoff, a punt and a field goal, in expected
//!   points, and how often returners fumble.
//! - `awards [n] [seed] [teams]`: the positions that win the offensive awards
//!   over `n` seasons, and how often a passer would at other weights.
//! - `corners [n] [seed]`: what corners, safeties and linebackers allow by
//!   their OVR over `n` league seasons (targets, yards, passer rating
//!   against), the defensive points that gives them, and who wins the
//!   defense's awards.
//! - `fronts [n] [seed]`: the same plays against each defensive package
//!   with every player average: runs and dropbacks, by the offense's
//!   personnel.
//! - `hash [seed] [ticks]`: prints the world's state hash after `ticks` ticks.
//!   CI compares it with the WASM build's hash to prove cross-platform determinism.
//!
//! Metrics are reported; `bands` enforces the target bands (plan §8) on
//! league seasons, the game as it's played.

mod lab;

use std::process::ExitCode;
use std::time::Instant;

use league::season::{GameResult, Stage};
use league::stats::{self, Category};
use league::{LeagueConfig, Run, schedule, team};
use sim::World;
use sim::analytics::{self, Snap};
use sim::events::{EventKind, Outcome, PlayKind, PlayResult};
use sim::game::{BoxScore, Game, GameConfig, TeamStats};
use sim::math::Vec3;
use sim::personnel::{DefPackage, Role, Squad};
use sim::play::{Play, PlaySetup};
use sim::playbook::{Coverage, DefenseCall, OffenseCall, OffensePlay, PASS_CONCEPTS, RUN_CONCEPTS};
use sim::rng::Pcg32;
use sim::units::{FIELD_WIDTH, HASH_INSET, TICK_HZ, yard_line_to_x};
use sim::world::scrimmage_play;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg_u64 = |i: usize, default: u64| {
        args.get(i)
            .and_then(|s| s.replace('_', "").parse().ok())
            .unwrap_or(default)
    };
    match args.first().map(String::as_str) {
        Some("plays") => plays(arg_u64(1, 20_000), arg_u64(2, 1)),
        Some("pocket") => pocket(arg_u64(1, 20_000), arg_u64(2, 1)),
        Some("play") => print_play(arg_u64(1, 1), arg_u64(2, 0)),
        Some("trace") => trace(arg_u64(1, 1), arg_u64(2, 0)),
        Some("field") => field(arg_u64(1, 1), arg_u64(2, 0), arg_u64(3, 3)),
        Some("games") => games(arg_u64(1, 200), arg_u64(2, 1)),
        Some("game") => print_game(arg_u64(1, 1)),
        Some("ep") => ep(arg_u64(1, 2000), arg_u64(2, 1)),
        Some("bench") => bench(arg_u64(1, 1_000_000)),
        Some("determinism") => determinism(),
        Some("schedule") => print_schedule(arg_u64(1, 1)),
        Some("season") => print_season(arg_u64(1, 1)),
        Some("seasons") => seasons(arg_u64(1, 8), arg_u64(2, 1), false),
        Some("bands") => seasons(arg_u64(1, 8), arg_u64(2, 1), true),
        Some("coach") => coach(arg_u64(1, 400), arg_u64(2, 1)),
        Some("concepts") => concepts(arg_u64(1, 8), arg_u64(2, 1)),
        Some("targets") => targets(arg_u64(1, 5), arg_u64(2, 1)),
        Some("units") => unit_weights(arg_u64(1, 6), arg_u64(2, 1)),
        Some("gameplan") => gameplan(arg_u64(1, 32), arg_u64(2, 1)),
        Some("rush") => lab::rush(arg_u64(1, 12_000), arg_u64(2, 1)),
        Some("cover") => lab::cover(arg_u64(1, 3_000), arg_u64(2, 1)),
        Some("legs") => lab::legs(arg_u64(1, 12_000), arg_u64(2, 1)),
        Some("passer") => lab::passer(arg_u64(1, 30_000), arg_u64(2, 1)),
        Some("corners") => lab::corners(arg_u64(1, 24), arg_u64(2, 1)),
        Some("awards") => lab::awards(arg_u64(1, 48), arg_u64(2, 1), arg_u64(3, 12)),
        Some("fronts") => lab::fronts(arg_u64(1, 12_000), arg_u64(2, 1)),
        Some("kicks") => lab::kicks(arg_u64(1, 30_000), arg_u64(2, 1)),
        Some("late") => lab::late(arg_u64(1, 6), arg_u64(2, 1)),
        Some("nfl") => nfl(arg_u64(1, 4), arg_u64(2, 1)),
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
                "usage: harness <plays [n] [seed] | pocket [n] [seed] | play [seed] [index] | trace [seed] [index] | games [n] [seed] | game [seed] | ep [n] [seed] | bench [ticks] | \
                 determinism | schedule [seed] | season [seed] | seasons [n] [seed] | bands [n] [seed] | coach [n] [seed] | concepts [n] [seed] | targets [n] [seed] | rush, cover, late, legs, passer, kicks, corners [n] [seed] | awards [n] [seed] [teams] | hash [seed] [ticks]>"
            );
            ExitCode::FAILURE
        }
    }
}

/// Squads in the `plays` pool: each play draws its offense and defense from
/// it, so the metrics average over a league's worth of rosters rather than
/// one pairing.
const SQUAD_POOL: usize = 32;

/// A random independent play: any spot between the 5s, any hash, Uniform
/// calls, two different squads from the pool.
fn random_play(seed: u64, index: u64, squads: &[Squad]) -> Play {
    let mut rng = Pcg32::derive(seed, index);
    let n = squads.len() as u32;
    let off = rng.below(n) as usize;
    let def = (off + 1 + rng.below(n - 1) as usize) % squads.len();
    let los_x = yard_line_to_x(rng.range(5.0, 95.0));
    let ball_y = match rng.below(3) {
        0 => HASH_INSET,
        1 => FIELD_WIDTH / 2.0,
        _ => FIELD_WIDTH - HASH_INSET,
    };
    let offense = OffenseCall::uniform(&mut rng);
    let defense = DefenseCall::uniform(offense.formation().personnel, &mut rng);
    let setup = PlaySetup::new(los_x, ball_y, offense, defense, &squads[off], &squads[def]);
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
            PlayKind::Kick | PlayKind::Kneel | PlayKind::Spike => {}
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

/// How targeted throws played out, from the event log.
#[derive(Default)]
struct Contest {
    targets: u32,
    /// First thing that happened to the ball after the throw.
    first: std::collections::BTreeMap<&'static str, u32>,
    contested_catches: u32,
    catches: u32,
    separation: f32,
    /// Catches by separation: under 1 yard, 1–2, 2–3, 3–5, 5+.
    sep_bins: [u32; 5],
    open: f32,
    /// (throws, completions) by trajectory.
    kinds: std::collections::BTreeMap<&'static str, (u32, u32)>,
    placement: std::collections::BTreeMap<&'static str, u32>,
    jams: u32,
    jams_won: u32,
    /// By target position (WR, TE, RB): (targets, completions, separation sum, catches).
    by_target: std::collections::BTreeMap<&'static str, (u32, u32, f32, u32)>,
    /// By coverage: (separation sum, catches).
    by_coverage: std::collections::BTreeMap<&'static str, (f32, u32)>,
    /// By the target's route, against man (true) or zone.
    by_route: std::collections::BTreeMap<(&'static str, bool), RouteRow>,
    /// By throw depth past the line (under 10, 10–20, 20+): targets,
    /// completions, the receiver got a hand on it, he failed to hold it,
    /// and summed distance from the aim spot where the ball passes it.
    by_depth: [(u32, u32, u32, u32, f32); 3],
    /// By the target's formation role (X, Z, H, Y, Rb, ...): targets,
    /// completions, summed air yards.
    by_role: std::collections::BTreeMap<String, (u32, u32, f32)>,
}

impl Contest {
    fn add(&mut self, play: &Play, r: &PlayResult) {
        for e in &play.events {
            if let EventKind::Jam { won, .. } = e.kind {
                self.jams += 1;
                self.jams_won += u32::from(won);
            }
        }
        let Some(at) = play
            .events
            .iter()
            .position(|e| matches!(e.kind, EventKind::Throw { .. }))
        else {
            return;
        };
        let EventKind::Throw {
            trajectory,
            placement,
            open,
            target,
            x,
            y,
            z,
            ox,
            oy,
            oz,
            vx,
            vy,
            vz,
            ..
        } = play.events[at].kind
        else {
            unreachable!()
        };
        let complete = r.is_completion();
        let man = play.setup.defense.coverage.is_man();
        let route = play
            .diagram
            .routes
            .iter()
            .find(|l| l.player == target)
            .map_or("(none)", |l| l.kind);
        let route_row = self.by_route.entry((route, man)).or_default();
        route_row.0 += 1;
        route_row.1 += u32::from(complete);
        route_row.4 += r.yac.unwrap_or(0.0);
        // How far from the aim spot the ball is when it passes it.
        let (from, vel, aim) = (
            Vec3::new(ox, oy, oz),
            Vec3::new(vx, vy, vz),
            Vec3::new(x, y, z),
        );
        let h = vel.xy();
        let s = ((aim.xy() - from.xy()).dot(h) / h.length_sq().max(1e-6)).max(0.0);
        let miss = (sim::passing::ball_at(from, vel, s) - aim).length();
        let air = x - play.setup.los_x;
        let depth = if air < 10.0 {
            0
        } else if air < 20.0 {
            1
        } else {
            2
        };
        let by_depth = &mut self.by_depth[depth];
        by_depth.0 += 1;
        by_depth.1 += u32::from(complete);
        by_depth.4 += miss;
        let receiver_touch = play.events[at + 1..].iter().find_map(|e| match e.kind {
            EventKind::Catch { player, .. } => Some(player == target),
            EventKind::Drop { player }
            | EventKind::Fingertips { player }
            | EventKind::Tip { player } => (player == target).then_some(false),
            _ => None,
        });
        if let Some(caught) = receiver_touch {
            by_depth.2 += 1;
            by_depth.3 += u32::from(!caught);
        }
        let role = self
            .by_role
            .entry(format!("{:?}", play.roles[usize::from(target)]))
            .or_default();
        role.0 += 1;
        role.1 += u32::from(complete);
        role.2 += air;
        let group = play.players.position[usize::from(target)].label();
        let row = self.by_target.entry(group).or_default();
        row.0 += 1;
        row.1 += u32::from(r.is_completion());
        self.targets += 1;
        self.open += open.min(5.0);
        let k = self.kinds.entry(trajectory).or_default();
        k.0 += 1;
        k.1 += u32::from(r.is_completion());
        *self.placement.entry(placement).or_default() += 1;
        let first = play.events[at + 1..]
            .iter()
            .find_map(|e| match e.kind {
                EventKind::Catch { .. } => Some("catch"),
                EventKind::Drop { .. } => Some("drop"),
                EventKind::Fingertips { .. } => Some("fingertips"),
                EventKind::Tip { player } if player < 11 => Some("tip (offense)"),
                EventKind::Tip { .. } => Some("tip (defense)"),
                EventKind::Breakup { .. } => Some("breakup"),
                EventKind::PunchOut { .. } => Some("punch out"),
                EventKind::Batted { .. } => Some("batted"),
                EventKind::Interception { .. } => Some("interception"),
                EventKind::Incomplete => Some("untouched"),
                _ => None,
            })
            .unwrap_or("other");
        *self.first.entry(first).or_default() += 1;
        for e in &play.events[at + 1..] {
            match e.kind {
                EventKind::Catch {
                    contested,
                    separation,
                    ..
                } => {
                    self.catches += 1;
                    self.contested_catches += u32::from(contested);
                    self.separation += separation.min(10.0);
                    let bin = match separation {
                        x if x < 1.0 => 0,
                        x if x < 2.0 => 1,
                        x if x < 3.0 => 2,
                        x if x < 5.0 => 3,
                        _ => 4,
                    };
                    self.sep_bins[bin] += 1;
                    let row = self.by_target.entry(group).or_default();
                    row.2 += separation.min(10.0);
                    row.3 += 1;
                    let cov = self
                        .by_coverage
                        .entry(play.setup.defense.coverage.label())
                        .or_default();
                    cov.0 += separation.min(10.0);
                    cov.1 += 1;
                    let route_row = self.by_route.entry((route, man)).or_default();
                    route_row.2 += separation.min(10.0);
                    route_row.3 += 1;
                }
                EventKind::KnockedLoose { .. } => {
                    *self.first.entry("(then knocked loose)").or_default() += 1;
                }
                EventKind::CaughtOutOfBounds { .. } => {
                    *self.first.entry("(then out of bounds)").or_default() += 1;
                }
                _ => {}
            }
        }
    }

    fn report(&self) {
        let pct = |n: u32| Line::pct(n, self.targets);
        println!(
            "targets {}: QB-judged open {:.2} yd avg; separation at catch {:.2} yd; \
             contested catches {:.1}% of catches",
            self.targets,
            Line::per(self.open, self.targets),
            Line::per(self.separation, self.catches),
            Line::pct(self.contested_catches, self.catches),
        );
        let sep: Vec<String> = ["<1", "1-2", "2-3", "3-5", "5+"]
            .iter()
            .zip(self.sep_bins)
            .map(|(k, n)| format!("{k} {:.0}%", Line::pct(n, self.catches)))
            .collect();
        println!("  separation at catch (yd): {}", sep.join(", "));
        let first: Vec<String> = self
            .first
            .iter()
            .map(|(k, n)| format!("{k} {:.1}%", pct(*n)))
            .collect();
        println!("  first touch: {}", first.join(", "));
        let kinds: Vec<String> = self
            .kinds
            .iter()
            .map(|(k, (n, c))| format!("{k} {:.0}% (comp {:.0}%)", pct(*n), Line::pct(*c, *n)))
            .collect();
        println!("  throws: {}", kinds.join(", "));
        let placement: Vec<String> = self
            .placement
            .iter()
            .map(|(k, n)| format!("{k} {:.1}%", pct(*n)))
            .collect();
        println!("  placement: {}", placement.join(", "));
        let roles: Vec<String> = self
            .by_role
            .iter()
            .map(|(k, (n, c, air))| {
                format!(
                    "{k} {:.0}% (comp {:.0}%, aDOT {:.1})",
                    pct(*n),
                    Line::pct(*c, *n),
                    Line::per(*air, *n)
                )
            })
            .collect();
        println!("  targets by role: {}", roles.join(", "));
        let by: Vec<String> = self
            .by_target
            .iter()
            .map(|(k, (n, c, sep, caught))| {
                format!(
                    "{k} {:.0}% of targets (comp {:.0}%, sep {:.1})",
                    pct(*n),
                    Line::pct(*c, *n),
                    Line::per(*sep, *caught)
                )
            })
            .collect();
        println!("  targets: {}", by.join(", "));
        let by: Vec<String> = self
            .by_coverage
            .iter()
            .map(|(k, (sep, n))| format!("{k} {:.1}", Line::per(*sep, *n)))
            .collect();
        println!("  separation by coverage: {}", by.join(", "));
        for (k, label) in ["under 10", "10-20", "20+"].iter().enumerate() {
            let (n, comp, touched, failed, miss) = self.by_depth[k];
            println!(
                "  thrown {label:<8} yd: {:>4.1}% of targets, comp {:>4.1}%, \
                 receiver failed to hold {:>4.1}% of the balls he touched, \
                 ball passes {:.2} yd from the aim",
                pct(n),
                Line::pct(comp, n),
                Line::pct(failed, touched),
                Line::per(miss, n)
            );
        }
        println!("  by route (man | zone): targets, comp, separation at catch, yards after catch");
        let routes: std::collections::BTreeSet<&str> =
            self.by_route.keys().map(|&(r, _)| r).collect();
        for r in routes {
            let cell = |man: bool| {
                let (n, c, sep, caught, yac) =
                    self.by_route.get(&(r, man)).copied().unwrap_or_default();
                format!(
                    "{n:>5} {:>4.0}% {:>4.1} {:>4.1}",
                    Line::pct(c, n),
                    Line::per(sep, caught),
                    Line::per(yac, c)
                )
            };
            println!("    {r:<10} {}  |  {}", cell(true), cell(false));
        }
        println!(
            "  press: {} jams, {:.0}% won by the defender\n",
            self.jams,
            Line::pct(self.jams_won, self.jams)
        );
    }
}

/// One route against man or zone: targets, completions, separation sum,
/// catches, yards after the catch.
type RouteRow = (u32, u32, f32, u32, f32);

/// The line of scrimmage: pass rush, pressure, scrambles and how runs got
/// their yards.
#[derive(Default)]
struct Trench {
    dropbacks: u32,
    /// Rushers who engaged a blocker, and how many beat him within 2.5 s.
    rushers: u32,
    rush_wins: u32,
    /// Dropbacks where no rusher won within 2.5 s.
    held_up: u32,
    pressures: u32,
    pressure_time: f32,
    sacks: u32,
    scrambles: u32,
    scramble_yards: f32,
    /// Pass-rush wins by move.
    moves: std::collections::BTreeMap<&'static str, u32>,
    /// Pass-rush wins within 2.5 s by ends and by interior linemen.
    edge_wins: u32,
    inside_wins: u32,
    /// Pressures and sacks by ends, tackles and everyone else.
    pressure_by: [u32; 3],
    sack_by: [u32; 3],
    /// Run plays: defenders engaged by a run blocker, and those who shed
    /// within 2.5 s.
    run_blocked: u32,
    run_sheds: u32,
    sheds: u32,
    /// Runs by concept, and yards before first contact per concept.
    by_concept: Vec<(Line, f32, u32)>,
    /// Runs by yards gained: lost, 0-2, 3-5, 6-9, 10-19, 20+.
    bins: [u32; 6],
    /// Run tackles by the tackler's position group: (tackles, yards).
    tacklers: std::collections::BTreeMap<&'static str, (u32, f32)>,
}

impl Trench {
    fn add(&mut self, play: &Play, r: &PlayResult) {
        for e in &play.events {
            match e.kind {
                EventKind::BeatBlock { using, rusher, .. } => {
                    *self.moves.entry(using).or_default() += 1;
                    if e.tick as f32 <= 2.5 * TICK_HZ as f32 {
                        match play.roles[usize::from(rusher)] {
                            Role::DeL | Role::DeR => self.edge_wins += 1,
                            Role::DtL | Role::DtR => self.inside_wins += 1,
                            _ => {}
                        }
                    }
                }
                EventKind::Shed { .. } => self.sheds += 1,
                EventKind::Pressure { by } | EventKind::Sack { by, .. } => {
                    let k = match play.roles[usize::from(by)] {
                        Role::DeL | Role::DeR => 0,
                        Role::DtL | Role::DtR => 1,
                        _ => 2,
                    };
                    if matches!(e.kind, EventKind::Sack { .. }) {
                        self.sack_by[k] += 1;
                    } else {
                        self.pressure_by[k] += 1;
                    }
                }
                _ => {}
            }
        }
        match play.setup.offense.play {
            OffensePlay::Pass { .. } => {
                self.dropbacks += 1;
                self.rushers += u32::from(r.pass_rushers);
                self.rush_wins += u32::from(r.rush_wins);
                self.held_up += u32::from(r.rush_wins == 0);
                if let Some(t) = r.pressure {
                    self.pressures += 1;
                    self.pressure_time += t;
                }
                self.sacks += u32::from(r.outcome == Outcome::Sack);
                if r.scramble {
                    self.scrambles += 1;
                    self.scramble_yards += r.yards;
                }
            }
            OffensePlay::Kneel | OffensePlay::Spike => {}
            OffensePlay::Run { concept, .. } => {
                if self.by_concept.is_empty() {
                    self.by_concept = RUN_CONCEPTS
                        .iter()
                        .map(|_| (Line::default(), 0.0, 0))
                        .collect();
                }
                self.run_blocked += u32::from(r.run_blocked);
                self.run_sheds += u32::from(r.run_sheds);
                let row = &mut self.by_concept[concept];
                row.0.add(r);
                if let Some(x) = r.contact_x {
                    row.1 += x;
                    row.2 += 1;
                }
                let bin = match r.yards {
                    y if y < 0.0 => 0,
                    y if y < 3.0 => 1,
                    y if y < 6.0 => 2,
                    y if y < 10.0 => 3,
                    y if y < 20.0 => 4,
                    _ => 5,
                };
                self.bins[bin] += 1;
                let tackler = play.events.iter().find_map(|e| match e.kind {
                    EventKind::Tackle { tackler, .. } => Some(tackler),
                    _ => None,
                });
                if let Some(t) = tackler {
                    let row = self
                        .tacklers
                        .entry(play.players.position[usize::from(t)].label())
                        .or_default();
                    row.0 += 1;
                    row.1 += r.yards;
                }
            }
        }
    }

    fn report(&self) {
        println!(
            "pass rush: {:.1} rushers engaged per dropback, win rate {:.1}% per rusher \
             (within 2.5 s); pass-block win rate {:.1}%",
            Line::per(self.rushers as f32, self.dropbacks),
            Line::pct(self.rush_wins, self.rushers),
            Line::pct(self.held_up, self.dropbacks),
        );
        println!(
            "  pressure {:.1}% of dropbacks (at {:.2} s avg), sacks {:.1}% ({:.0}% of pressures), \
             scrambles {:.1}% ({:.1} yd avg)",
            Line::pct(self.pressures, self.dropbacks),
            Line::per(self.pressure_time, self.pressures),
            Line::pct(self.sacks, self.dropbacks),
            Line::pct(self.sacks, self.pressures),
            Line::pct(self.scrambles, self.dropbacks),
            Line::per(self.scramble_yards, self.scrambles),
        );
        println!(
            "  wins within 2.5 s per dropback: ends {:.2}, tackles {:.2}",
            Line::per(self.edge_wins as f32, self.dropbacks),
            Line::per(self.inside_wins as f32, self.dropbacks),
        );
        let share = |v: [u32; 3]| {
            let n: u32 = v.iter().sum();
            format!(
                "ends {:.0}%, tackles {:.0}%, others {:.0}%",
                Line::pct(v[0], n),
                Line::pct(v[1], n),
                Line::pct(v[2], n)
            )
        };
        println!(
            "  pressures by: {}; sacks by: {}",
            share(self.pressure_by),
            share(self.sack_by)
        );
        let total: u32 = self.moves.values().sum();
        let moves: Vec<String> = self
            .moves
            .iter()
            .map(|(k, n)| format!("{k} {:.0}%", Line::pct(*n, total)))
            .collect();
        println!("  rush wins by move: {}", moves.join(", "));
        let carries: u32 = self.bins.iter().sum();
        let bins: Vec<String> = ["<0", "0-2", "3-5", "6-9", "10-19", "20+"]
            .iter()
            .zip(self.bins)
            .map(|(k, n)| format!("{k} {:.0}%", Line::pct(n, carries)))
            .collect();
        println!(
            "run: yards {}; run-defense sheds {:.2} per run; run-block win rate {:.1}% \
             (blocks held 2.5 s)",
            bins.join(", "),
            Line::per(self.sheds as f32, carries),
            100.0 - Line::pct(self.run_sheds, self.run_blocked),
        );
        let tackles: u32 = self.tacklers.values().map(|t| t.0).sum();
        let by: Vec<String> = self
            .tacklers
            .iter()
            .map(|(k, (n, y))| {
                format!(
                    "{k} {:.0}% (at {:.1} yd)",
                    Line::pct(*n, tackles),
                    Line::per(*y, *n)
                )
            })
            .collect();
        println!("  run tackles by: {}", by.join(", "));
        for (c, (line, contact, n)) in RUN_CONCEPTS.iter().zip(&self.by_concept) {
            println!(
                "  {:<13} {:>5} runs  {}  before contact {:>4.1}",
                c.name,
                line.carries,
                line.rushing(),
                Line::per(*contact, *n)
            );
        }
        println!();
    }
}

/// The open field, from the duel events: how often each move and
/// technique comes up and works, yards after contact, and fumbles.
#[derive(Default)]
struct OpenField {
    plays: u32,
    /// Duels at contact (not pile-ons): by move and by technique,
    /// (duels, carrier escaped).
    by_move: std::collections::BTreeMap<&'static str, (u32, u32)>,
    by_tech: std::collections::BTreeMap<&'static str, (u32, u32)>,
    matrix: std::collections::BTreeMap<(&'static str, &'static str), (u32, u32)>,
    /// Duel results: escaped, wrapped, down, pushed, gang, broke free.
    results: std::collections::BTreeMap<&'static str, u32>,
    /// By the carrier's flair (low < 0.4, mid, high > 0.6): (duels, moves
    /// tried); and moves by the move's own skill (low, mid, high):
    /// (tried, worked).
    by_flair: [(u32, u32); 3],
    by_skill: [(u32, u32); 3],
    /// Runs with a contact point: yards before and after it; and the same
    /// for catches, from the catch.
    contact_runs: u32,
    before: f32,
    after: f32,
    contact_catches: u32,
    catch_before: f32,
    catch_after: f32,
    /// Catches by yards after the catch: under 3, 3-5, 6-9, 10-19, 20+.
    yac_bins: [u32; 5],
    /// Runs with contact by yards after it: under 0, 0-1, 1-3, 3-5, 5-10, 10+.
    after_bins: [u32; 6],
    /// Tackles, and how many of them had more than one tackler on.
    tackles: u32,
    gang_tackles: u32,
    touches: u32,
    fumbles: u32,
    lost: u32,
    strip_sacks: u32,
    sacks: u32,
    fumble_tds: u32,
}

fn tier(x: f32) -> usize {
    if x < 0.4 {
        0
    } else if x <= 0.6 {
        1
    } else {
        2
    }
}

impl OpenField {
    fn add(&mut self, play: &Play, r: &PlayResult) {
        self.plays += 1;
        let handoff = play
            .events
            .iter()
            .any(|e| matches!(e.kind, EventKind::Handoff { .. } | EventKind::Pitch { .. }));
        self.touches += u32::from(handoff || r.is_completion() || r.scramble);
        let mut piled = false;
        for e in &play.events {
            match e.kind {
                EventKind::Duel {
                    carrier,
                    mv,
                    tech,
                    result,
                    ..
                } => {
                    *self.results.entry(result).or_default() += 1;
                    if matches!(result, "gang" | "broke free") {
                        piled |= result == "gang";
                        continue;
                    }
                    let escaped = u32::from(result == "escaped");
                    for row in [
                        self.by_move.entry(mv).or_default(),
                        self.by_tech.entry(tech).or_default(),
                        self.matrix.entry((mv, tech)).or_default(),
                    ] {
                        row.0 += 1;
                        row.1 += escaped;
                    }
                    let sk = play.players.skills[usize::from(carrier)];
                    let tried = !matches!(mv, "run through" | "protect");
                    let f = &mut self.by_flair[tier(sk.flair)];
                    f.0 += 1;
                    f.1 += u32::from(tried);
                    let skill = match mv {
                        "juke" => Some(sk.juke),
                        "spin" => Some(sk.spin),
                        "stiff-arm" => Some(sk.stiff_arm),
                        "truck" => Some(sk.truck),
                        "hurdle" => Some(sk.hurdle),
                        _ => None,
                    };
                    if let Some(skill) = skill {
                        let row = &mut self.by_skill[tier(skill)];
                        row.0 += 1;
                        row.1 += escaped;
                    }
                }
                EventKind::Tackle { .. } => {
                    self.tackles += 1;
                    self.gang_tackles += u32::from(piled);
                }
                EventKind::Sack { .. } => self.sacks += 1,
                EventKind::Fumble { carrier, .. } => {
                    self.fumbles += 1;
                    let in_pocket = play.events.iter().all(|e| {
                        !matches!(
                            e.kind,
                            EventKind::Throw { .. }
                                | EventKind::Handoff { .. }
                                | EventKind::Pitch { .. }
                        )
                    }) && usize::from(carrier)
                        == play.roles.iter().position(|&x| x == Role::Qb).unwrap_or(99)
                        && !r.scramble;
                    self.strip_sacks += u32::from(in_pocket);
                }
                _ => {}
            }
        }
        if r.outcome == Outcome::FumbleLost {
            self.lost += 1;
            self.fumble_tds += u32::from(r.defensive_td);
        }
        if r.kind == PlayKind::Run
            && let Some(x) = r.contact_x
        {
            self.contact_runs += 1;
            self.before += x;
            self.after += r.yards - x;
            let bin = match r.yards - x {
                y if y < 0.0 => 0,
                y if y < 1.0 => 1,
                y if y < 3.0 => 2,
                y if y < 5.0 => 3,
                y if y < 10.0 => 4,
                _ => 5,
            };
            self.after_bins[bin] += 1;
        }
        if let Some(yac) = r.yac {
            let bin = match yac {
                y if y < 3.0 => 0,
                y if y < 6.0 => 1,
                y if y < 10.0 => 2,
                y if y < 20.0 => 3,
                _ => 4,
            };
            self.yac_bins[bin] += 1;
        }
        if let (Some(air), Some(x)) = (r.air_yards, r.contact_x)
            && r.outcome != Outcome::FumbleLost
        {
            self.contact_catches += 1;
            self.catch_before += (x - air).max(0.0);
            self.catch_after += r.yards - x.max(air);
        }
    }

    fn report(&self) {
        let duels: u32 = self.by_move.values().map(|v| v.0).sum();
        let escaped = self.results.get("escaped").copied().unwrap_or(0);
        let broke = self.results.get("broke free").copied().unwrap_or(0);
        println!(
            "open field: {:.2} duels per play; missed tackles {:.2} per play ({:.1}% of duels escaped, {} broke out of a pile); {:.0}% of tackles had help",
            Line::per(duels as f32, self.plays),
            Line::per((escaped + broke) as f32, self.plays),
            Line::pct(escaped, duels),
            broke,
            Line::pct(self.gang_tackles, self.tackles),
        );
        let results: Vec<String> = self
            .results
            .iter()
            .map(|(k, n)| format!("{k} {n}"))
            .collect();
        println!("  duel results: {}", results.join(", "));
        println!(
            "  runs: {:.1} yd before contact, {:.1} after (per carry with contact)",
            Line::per(self.before, self.contact_runs),
            Line::per(self.after, self.contact_runs),
        );
        println!(
            "  catches: {:.1} yd from the catch to first contact, {:.1} after it (per catch with contact)",
            Line::per(self.catch_before, self.contact_catches),
            Line::per(self.catch_after, self.contact_catches),
        );
        let bins: Vec<String> = ["<0", "0-1", "1-3", "3-5", "5-10", "10+"]
            .iter()
            .zip(self.after_bins)
            .map(|(k, n)| format!("{k} {:.0}%", Line::pct(n, self.contact_runs)))
            .collect();
        println!("  runs, yards after contact: {}", bins.join(", "));
        let catches: u32 = self.yac_bins.iter().sum();
        let bins: Vec<String> = ["<3", "3-5", "6-9", "10-19", "20+"]
            .iter()
            .zip(self.yac_bins)
            .map(|(k, n)| format!("{k} {:.0}%", Line::pct(n, catches)))
            .collect();
        println!("  yards after catch: {}", bins.join(", "));
        println!(
            "  fumbles {:.2}% of touches ({} of {}), {:.0}% lost, {} returned for TDs; strip sacks {} ({:.1}% of sacks)",
            Line::pct(self.fumbles, self.touches),
            self.fumbles,
            self.touches,
            Line::pct(self.lost, self.fumbles),
            self.fumble_tds,
            self.strip_sacks,
            Line::pct(self.strip_sacks, self.sacks + self.strip_sacks),
        );
        let techs: Vec<&str> = self.by_tech.keys().copied().collect();
        println!(
            "  carrier escape % by move (rows) and technique (columns), n in brackets:\n    {:<12} {:>6} {}",
            "",
            "all",
            techs.iter().map(|t| format!("{t:>12}")).collect::<String>()
        );
        for (mv, (n, e)) in &self.by_move {
            let cells: String = techs
                .iter()
                .map(|t| {
                    let (n, e) = self.matrix.get(&(*mv, *t)).copied().unwrap_or_default();
                    if n < 20 {
                        format!("{:>12}", format!("({n})"))
                    } else {
                        format!("{:>12}", format!("{:.0}% ({n})", Line::pct(e, n)))
                    }
                })
                .collect();
            println!(
                "    {mv:<12} {:>5.0}% {cells}   {:.0}% of duels",
                Line::pct(*e, *n),
                Line::pct(*n, duels)
            );
        }
        let techs: Vec<String> = self
            .by_tech
            .iter()
            .map(|(k, (n, e))| {
                format!(
                    "{k} {:.0}% (carrier escapes {:.0}%)",
                    Line::pct(*n, duels),
                    Line::pct(*e, *n)
                )
            })
            .collect();
        println!("  techniques: {}", techs.join(", "));
        let f = |i: usize| Line::pct(self.by_flair[i].1, self.by_flair[i].0);
        let k = |i: usize| Line::pct(self.by_skill[i].1, self.by_skill[i].0);
        println!(
            "  moves tried by flair (low/mid/high): {:.0}% / {:.0}% / {:.0}%; \
             moves that worked by the move's skill: {:.0}% / {:.0}% / {:.0}%\n",
            f(0),
            f(1),
            f(2),
            k(0),
            k(1),
            k(2)
        );
    }
}

/// Plays against what the defense called: yards and success (4+ yards, a
/// first-and-10 standard) per play.
#[derive(Default)]
struct Balance {
    /// Pass concept × coverage, per dropback: (plays, yards, successes).
    pass: std::collections::BTreeMap<(usize, usize), (u32, f32, u32)>,
    /// Target's route × coverage: (targets, completions, yards).
    route: std::collections::BTreeMap<(&'static str, usize), (u32, u32, f32)>,
    /// Run concept × coverage and × front: (runs, yards, successes).
    run: std::collections::BTreeMap<(usize, usize), (u32, f32, u32)>,
    front: std::collections::BTreeMap<(usize, usize), (u32, f32, u32)>,
}

impl Balance {
    fn add(&mut self, play: &Play, r: &PlayResult) {
        let cov = Coverage::ALL
            .iter()
            .position(|&c| c == play.setup.defense.coverage)
            .expect("known coverage");
        let front = DefPackage::ALL
            .iter()
            .position(|&f| f == play.setup.defense.package)
            .expect("known package");
        let yards = match r.outcome {
            Outcome::Interception | Outcome::FumbleLost => -45.0_f32.min(r.yards),
            _ => r.yards,
        };
        let success = u32::from(
            r.yards >= 4.0 && !matches!(r.outcome, Outcome::Interception | Outcome::FumbleLost),
        );
        let bump = |row: &mut (u32, f32, u32)| {
            row.0 += 1;
            row.1 += yards;
            row.2 += success;
        };
        match play.setup.offense.play {
            OffensePlay::Pass { concept } => {
                bump(self.pass.entry((concept, cov)).or_default());
                if let Some(t) = r.target
                    && r.is_attempt()
                {
                    let route = play
                        .diagram
                        .routes
                        .iter()
                        .find(|l| l.player == t)
                        .map_or("(none)", |l| l.kind);
                    let row = self.route.entry((route, cov)).or_default();
                    row.0 += 1;
                    if r.is_completion() {
                        row.1 += 1;
                        row.2 += r.yards;
                    }
                }
            }
            OffensePlay::Kneel | OffensePlay::Spike => {}
            OffensePlay::Run { concept, .. } => {
                bump(self.run.entry((concept, cov)).or_default());
                bump(self.front.entry((concept, front)).or_default());
            }
        }
    }

    /// One table: rows by name, a column per label, each cell yards per
    /// play and success rate; then each row's spread and best and worst
    /// column.
    fn table(
        title: &str,
        rows: &[&str],
        cols: &[&str],
        cell: impl Fn(usize, usize) -> (u32, f32, u32),
    ) {
        println!("{title} (yards per play / success %; lost INTs and fumbles count -45 yd):");
        println!(
            "  {:<15} {:>11}{}",
            "",
            "all",
            cols.iter().map(|c| format!("{c:>12}")).collect::<String>()
        );
        let mut overall = Vec::new();
        for (i, name) in rows.iter().enumerate() {
            let mut all = (0u32, 0.0f32, 0u32);
            let mut cells = String::new();
            let mut best = (f32::MIN, "");
            let mut worst = (f32::MAX, "");
            for (j, col) in cols.iter().enumerate() {
                let (n, y, s) = cell(i, j);
                all.0 += n;
                all.1 += y;
                all.2 += s;
                if n < 30 {
                    cells += &format!("{:>12}", format!("({n})"));
                    continue;
                }
                let ypp = y / n as f32;
                if ypp > best.0 {
                    best = (ypp, col);
                }
                if ypp < worst.0 {
                    worst = (ypp, col);
                }
                cells += &format!("{:>12}", format!("{ypp:.1}/{:.0}%", Line::pct(s, n)));
            }
            if all.0 == 0 {
                continue;
            }
            let ypp = all.1 / all.0 as f32;
            overall.push((ypp, *name));
            println!(
                "  {name:<15} {:>11}{cells}   best vs {}, worst vs {}",
                format!("{ypp:.1}/{:.0}%", Line::pct(all.2, all.0)),
                best.1,
                worst.1
            );
        }
        overall.sort_by(|a, b| a.0.total_cmp(&b.0));
        if let (Some(lo), Some(hi)) = (overall.first(), overall.last()) {
            let mean = overall.iter().map(|o| o.0).sum::<f32>() / overall.len() as f32;
            println!(
                "  spread: {:.1} to {:.1} yd per play (mean {mean:.1}); lowest {}, highest {}\n",
                lo.0, hi.0, lo.1, hi.1
            );
        }
    }

    fn report(&self) {
        let covs: Vec<&str> = Coverage::ALL.iter().map(|c| c.label()).collect();
        let concepts: Vec<&str> = PASS_CONCEPTS.iter().map(|c| c.name).collect();
        Self::table("pass concepts vs coverage", &concepts, &covs, |i, j| {
            self.pass.get(&(i, j)).copied().unwrap_or_default()
        });
        let routes: Vec<&str> = self
            .route
            .keys()
            .map(|k| k.0)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        println!("routes vs coverage (yards per target / completion %):");
        println!(
            "  {:<11} {:>11}{}",
            "",
            "all",
            covs.iter().map(|c| format!("{c:>12}")).collect::<String>()
        );
        for route in &routes {
            let mut all = (0u32, 0u32, 0.0f32);
            let mut cells = String::new();
            for j in 0..covs.len() {
                let (n, c, y) = self.route.get(&(*route, j)).copied().unwrap_or_default();
                all.0 += n;
                all.1 += c;
                all.2 += y;
                cells += &if n < 25 {
                    format!("{:>12}", format!("({n})"))
                } else {
                    format!(
                        "{:>12}",
                        format!("{:.1}/{:.0}%", y / n as f32, Line::pct(c, n))
                    )
                };
            }
            println!(
                "  {route:<11} {:>11}{cells}",
                format!(
                    "{:.1}/{:.0}%",
                    all.2 / all.0.max(1) as f32,
                    Line::pct(all.1, all.0)
                )
            );
        }
        println!();
        let runs: Vec<&str> = RUN_CONCEPTS.iter().map(|c| c.name).collect();
        Self::table("run concepts vs coverage", &runs, &covs, |i, j| {
            self.run.get(&(i, j)).copied().unwrap_or_default()
        });
        let fronts: Vec<&str> = DefPackage::ALL.iter().map(|f| f.label()).collect();
        Self::table("run concepts vs front", &runs, &fronts, |i, j| {
            self.front.get(&(i, j)).copied().unwrap_or_default()
        });
    }
}

fn game_squads(seed: u64, index: u64) -> [Squad; 2] {
    let mut team_rng = Pcg32::derive(seed, u64::MAX);
    let pool: Vec<Squad> = (0..SQUAD_POOL)
        .map(|_| Squad::placeholder(&mut team_rng))
        .collect();
    let mut rng = Pcg32::derive(seed ^ 0x6a3e, index);
    let a = rng.below(SQUAD_POOL as u32) as usize;
    let b = (a + 1 + rng.below(SQUAD_POOL as u32 - 1) as usize) % SQUAD_POOL;
    [pool[a].clone(), pool[b].clone()]
}

/// Plays `n` Smart games on all cores; each with its single-thread ms.
fn run_games(n: u64, seed: u64) -> Vec<(Game, f64)> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()) as u64;
    std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                s.spawn(move || {
                    (0..n)
                        .filter(|i| i % threads == t)
                        .map(|i| {
                            let mut g = Game::new(
                                seed.wrapping_add(i),
                                game_squads(seed, i),
                                GameConfig::smart(),
                            );
                            let t0 = Instant::now();
                            g.play_out();
                            (g, t0.elapsed().as_secs_f64() * 1000.0)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect()
    })
}

fn games(n: u64, seed: u64) -> ExitCode {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let start = Instant::now();
    let results: Vec<(BoxScore, f64)> = run_games(n, seed)
        .into_iter()
        .map(|(g, ms)| (g.box_score(), ms))
        .collect();
    let wall = start.elapsed().as_secs_f64();
    let summaries: Vec<(Summary, f64)> = results
        .iter()
        .map(|(b, ms)| {
            let s = Summary {
                score: b.score,
                periods: b.periods,
                plays: b.plays,
                stats: b.stats.clone(),
            };
            (s, *ms)
        })
        .collect();
    report_bands(&summaries);
    let ms: f64 = summaries.iter().map(|(_, m)| m).sum();
    println!(
        "speed    {:.1} ms/game (one thread), {:.2} s wall on {threads} threads",
        ms / f64::from(summaries.len().max(1) as u32),
        wall,
    );
    ExitCode::SUCCESS
}

/// Play-level measures from league games (drafted rosters, Smart calls)
/// beside typical recent NFL values (approximate league averages, Next
/// Gen Stats and charting services; `NFL_*` below).
#[derive(Default)]
struct NflMeasures {
    dropbacks: u32,
    sacks: u32,
    scrambles: u32,
    attempts: u32,
    completions: u32,
    targets: u32,
    interceptions: u32,
    pass_yards: f32,
    ttt: f32,
    ttt_n: u32,
    air: f32,
    air_completed: f32,
    yac: f32,
    separation: f32,
    catches_measured: u32,
    /// Targets by depth (behind the line, 0-9, 10-19, 20+): targets, completions.
    depth: [(u32, u32); 4],
    /// Targets by the target's position: WR, TE, RB.
    by_position: [u32; 3],
    drops: u32,
    runs: u32,
    run_yards: f32,
    before_contact: f32,
    stuffed: u32,
    ten_plus: u32,
    explosive_passes: u32,
    /// Goal line (inside the 2) and 3rd/4th and 1: snaps, and how many in
    /// each defensive package.
    heavy_spots: u32,
    heavy_packages: std::collections::BTreeMap<&'static str, u32>,
}

impl NflMeasures {
    fn add(&mut self, play: &Play, r: &PlayResult, downs: Option<sim::game::Downs>) {
        if play.setup.kick.is_some() || matches!(r.kind, PlayKind::Kneel | PlayKind::Spike) {
            return;
        }
        if let Some(d) = downs
            && (d.yard >= 98.0 || (d.down >= 3 && d.distance <= 1.0))
        {
            self.heavy_spots += 1;
            *self
                .heavy_packages
                .entry(play.setup.defense.package.label())
                .or_default() += 1;
        }
        match r.kind {
            PlayKind::Run => {
                self.runs += 1;
                self.run_yards += r.yards;
                // A run nobody touched was all before contact.
                self.before_contact += r.contact_x.unwrap_or(r.yards).min(r.yards.max(0.0));
                self.stuffed += u32::from(r.yards <= 0.0);
                self.ten_plus += u32::from(r.yards >= 10.0);
            }
            PlayKind::Pass => {
                self.dropbacks += 1;
                self.sacks += u32::from(r.outcome == Outcome::Sack);
                self.scrambles += u32::from(r.scramble);
                // A throwaway is an attempt (an incompletion), not a target.
                if r.throwaway {
                    self.attempts += 1;
                    return;
                }
                let Some(throw) = play.events.iter().find_map(|e| match e.kind {
                    EventKind::Throw { target, x, .. } => Some((target, x)),
                    _ => None,
                }) else {
                    return;
                };
                self.attempts += 1;
                let (target, x) = throw;
                self.targets += 1;
                if let Some(t) = r.time_to_throw {
                    self.ttt += t;
                    self.ttt_n += 1;
                }
                let air = x - play.setup.los_x;
                self.air += air;
                let bin = match air {
                    a if a < 0.0 => 0,
                    a if a < 10.0 => 1,
                    a if a < 20.0 => 2,
                    _ => 3,
                };
                self.depth[bin].0 += 1;
                let complete = r.is_completion();
                self.depth[bin].1 += u32::from(complete);
                match play.players.position[usize::from(target)] {
                    sim::players::Position::Wr => self.by_position[0] += 1,
                    sim::players::Position::Te => self.by_position[1] += 1,
                    _ => self.by_position[2] += 1,
                }
                self.interceptions += u32::from(r.outcome == Outcome::Interception);
                if complete {
                    self.completions += 1;
                    self.pass_yards += r.yards;
                    self.air_completed += r.air_yards.unwrap_or(0.0);
                    self.yac += r.yac.unwrap_or(0.0);
                    self.explosive_passes += u32::from(r.yards >= 20.0);
                }
                for e in &play.events {
                    match e.kind {
                        EventKind::Catch { separation, .. } => {
                            self.separation += separation.min(10.0);
                            self.catches_measured += 1;
                        }
                        EventKind::Drop { player } if player == target => self.drops += 1,
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    fn report(&self) {
        let per = |a: f32, n: u32| a / n.max(1) as f32;
        let pct = |a: u32, n: u32| 100.0 * a as f32 / n.max(1) as f32;
        let row = |name: &str, sim: f32, nfl: &str| {
            println!("  {name:<34} {sim:>7.2}   {nfl}");
        };
        println!(
            "  {:<34} {:>7}   NFL (typical recent season, approximate)",
            "", "sim"
        );
        println!("passing");
        row(
            "completion %",
            pct(self.completions, self.attempts),
            "64-65",
        );
        row(
            "yards per attempt",
            per(self.pass_yards, self.attempts),
            "~7.0 (gross, no sacks)",
        );
        row("INT %", pct(self.interceptions, self.attempts), "2.2-2.4");
        row(
            "sack % of dropbacks",
            pct(self.sacks, self.dropbacks),
            "6.5-7",
        );
        row(
            "scrambles % of dropbacks",
            pct(self.scrambles, self.dropbacks),
            "4-5",
        );
        row(
            "time to throw (s)",
            per(self.ttt, self.ttt_n),
            "2.75-2.85 (Next Gen Stats)",
        );
        row(
            "average depth of target (yd)",
            per(self.air, self.targets),
            "7.8-8.2",
        );
        row(
            "completed air yards per catch",
            per(self.air_completed, self.completions),
            "~6.0",
        );
        row(
            "yards after catch per catch",
            per(self.yac, self.completions),
            "5.2-5.5",
        );
        row(
            "separation at the catch (yd)",
            per(self.separation, self.catches_measured),
            "~3 (NGS: at catch or incompletion)",
        );
        row("drops % of targets", pct(self.drops, self.targets), "3-4");
        row(
            "20+ yd completions % of attempts",
            pct(self.explosive_passes, self.attempts),
            "~8",
        );
        let labels = ["behind the line", "0-9 yd", "10-19 yd", "20+ yd"];
        let nfl = [
            "~18% of targets, comp ~80%",
            "~43%, comp ~74%",
            "~26%, comp ~57%",
            "~13%, comp ~36%",
        ];
        for k in 0..4 {
            let (n, c) = self.depth[k];
            println!(
                "  targets {:<26} {:>5.1}% comp {:>4.1}%   {}",
                labels[k],
                pct(n, self.targets),
                pct(c, n),
                nfl[k]
            );
        }
        let t: u32 = self.by_position.iter().sum();
        println!(
            "  targets WR / TE / RB              {:.0} / {:.0} / {:.0}%   ~59 / 21 / 20%",
            pct(self.by_position[0], t),
            pct(self.by_position[1], t),
            pct(self.by_position[2], t)
        );
        println!("rushing");
        row("yards per carry", per(self.run_yards, self.runs), "4.2-4.4");
        let before = per(self.before_contact, self.runs);
        row(
            "yards before contact per carry",
            before,
            "~1.4 (RBs; charting)",
        );
        row(
            "yards after contact per carry",
            per(self.run_yards, self.runs) - before,
            "~2.9",
        );
        row("stuffed (0 or less) %", pct(self.stuffed, self.runs), "~17");
        row("10+ yd runs %", pct(self.ten_plus, self.runs), "~11");
        let packages: Vec<String> = self
            .heavy_packages
            .iter()
            .map(|(k, n)| format!("{k} {:.0}%", pct(*n, self.heavy_spots)))
            .collect();
        println!(
            "defense inside the 2 and on 3rd/4th and 1 ({} snaps): {}",
            self.heavy_spots,
            packages.join(", ")
        );
    }
}

fn nfl(n: u64, seed: u64) -> ExitCode {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()) as u64;
    let start = Instant::now();
    let parts: Vec<NflMeasures> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                s.spawn(move || {
                    let mut m = NflMeasures::default();
                    for i in (0..n).filter(|i| i % threads == t) {
                        let mut run = Run::new(seed.wrapping_add(i), None);
                        run.auto_draft();
                        let games: Vec<(usize, usize)> = run
                            .schedule
                            .games
                            .iter()
                            .map(|g| (g.home, g.away))
                            .collect();
                        for (k, (home, away)) in games.into_iter().enumerate() {
                            let (squads, config) = run.matchup(home, away, false);
                            let game_seed = seed
                                .wrapping_add(i)
                                .wrapping_mul(1_000)
                                .wrapping_add(k as u64);
                            let mut g = Game::new(game_seed, squads, config);
                            while !g.over {
                                match g.next_play() {
                                    Some(mut play) => {
                                        let r = play.run().clone();
                                        g.finish_play(&play);
                                        let downs = g.log.last().and_then(|l| l.downs);
                                        m.add(&play, &r, downs);
                                    }
                                    None => {
                                        if let Some(d) = g.decision().cloned() {
                                            g.answer(sim::game::recommended(&d));
                                        }
                                    }
                                }
                            }
                        }
                    }
                    m
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut all = NflMeasures::default();
    for p in parts {
        all.dropbacks += p.dropbacks;
        all.sacks += p.sacks;
        all.scrambles += p.scrambles;
        all.attempts += p.attempts;
        all.targets += p.targets;
        all.completions += p.completions;
        all.interceptions += p.interceptions;
        all.pass_yards += p.pass_yards;
        all.ttt += p.ttt;
        all.ttt_n += p.ttt_n;
        all.air += p.air;
        all.air_completed += p.air_completed;
        all.yac += p.yac;
        all.separation += p.separation;
        all.catches_measured += p.catches_measured;
        for k in 0..4 {
            all.depth[k].0 += p.depth[k].0;
            all.depth[k].1 += p.depth[k].1;
        }
        for k in 0..3 {
            all.by_position[k] += p.by_position[k];
        }
        all.drops += p.drops;
        all.runs += p.runs;
        all.run_yards += p.run_yards;
        all.before_contact += p.before_contact;
        all.stuffed += p.stuffed;
        all.ten_plus += p.ten_plus;
        all.explosive_passes += p.explosive_passes;
        all.heavy_spots += p.heavy_spots;
        for (k, v) in p.heavy_packages {
            *all.heavy_packages.entry(k).or_default() += v;
        }
    }
    println!(
        "{n} runs' regular seasons, week-one rosters, {} dropbacks, {} runs ({:.1} s)",
        all.dropbacks,
        all.runs,
        start.elapsed().as_secs_f64()
    );
    all.report();
    ExitCode::SUCCESS
}

/// How a coached side picks among the three suggested calls.
#[derive(Clone, Copy)]
enum Policy {
    Ai,
    Pick(usize),
    Random,
}

fn coach(n: u64, seed: u64) -> ExitCode {
    use sim::game::{Answer, Coach, Decision, recommended};
    let policies = [
        ("AI (no coach)", Policy::Ai),
        ("recommended", Policy::Pick(0)),
        ("second", Policy::Pick(1)),
        ("third", Policy::Pick(2)),
        ("random", Policy::Random),
    ];
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()) as u64;
    for (name, policy) in policies {
        let results: Vec<(f32, f32)> = std::thread::scope(|s| {
            let handles: Vec<_> = (0..threads)
                .map(|t| {
                    s.spawn(move || {
                        (0..n)
                            .filter(|i| i % threads == t)
                            .map(|i| {
                                let side = (i % 2) as usize;
                                let mut config = GameConfig::smart();
                                if !matches!(policy, Policy::Ai) {
                                    config.coach = Some(Coach::every_snap(side));
                                }
                                let mut g =
                                    Game::new(seed.wrapping_add(i), game_squads(seed, i), config);
                                let mut rng = Pcg32::derive(seed ^ 0xc0ac4, i);
                                while !g.over {
                                    match g.next_play() {
                                        Some(mut p) => {
                                            p.run();
                                            g.finish_play(&p);
                                        }
                                        None if g.over => {}
                                        None => {
                                            let d = g
                                                .decision()
                                                .cloned()
                                                .expect("waiting on a decision");
                                            let answer = match (&d, policy) {
                                                (
                                                    Decision::OffenseCall { .. }
                                                    | Decision::DefenseCall { .. },
                                                    Policy::Pick(k),
                                                ) => Answer::Call(k),
                                                (
                                                    Decision::OffenseCall { .. }
                                                    | Decision::DefenseCall { .. },
                                                    Policy::Random,
                                                ) => Answer::Call(rng.below(3) as usize),
                                                _ => recommended(&d),
                                            };
                                            g.answer(answer);
                                        }
                                    }
                                }
                                let b = g.box_score();
                                let (me, them) =
                                    (f32::from(b.score[side]), f32::from(b.score[1 - side]));
                                let won = if me > them {
                                    1.0
                                } else if me < them {
                                    0.0
                                } else {
                                    0.5
                                };
                                (won, me - them)
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap())
                .collect()
        });
        let k = results.len() as f32;
        let win = results.iter().map(|r| r.0).sum::<f32>() / k;
        let margin = results.iter().map(|r| r.1).sum::<f32>() / k;
        let se = (win * (1.0 - win) / k).sqrt();
        println!(
            "{name:<14} coached side wins {:5.1}% (±{:.1})  margin {margin:+5.1}",
            win * 100.0,
            se * 100.0
        );
    }
    ExitCode::SUCCESS
}

/// What the band report reads from a game.
struct Summary {
    score: [u16; 2],
    periods: u8,
    plays: usize,
    stats: [TeamStats; 2],
}

/// The target bands (plan §8): name, low, high.
const BANDS: [(&str, f32, f32); 7] = [
    ("points per team", 20.0, 25.0),
    ("3rd-down conversion %", 37.0, 43.0),
    ("completion %", 62.0, 67.0),
    ("yards per attempt", 6.5, 7.5),
    ("interception %", 2.0, 3.0),
    ("sack %", 6.0, 8.0),
    ("yards per carry", 4.0, 4.6),
];

/// The game-level bands (plan §8) over these games; returns each band's
/// value, in `BANDS` order.
fn report_bands(results: &[(Summary, f64)]) -> [f32; 7] {
    let mut t = TeamStats::default();
    let (mut points, mut plays, mut ot, mut ties) = (0u64, 0usize, 0u32, 0u32);
    let mut margins = Vec::new();
    for (b, _) in results {
        plays += b.plays;
        points += u64::from(b.score[0]) + u64::from(b.score[1]);
        ot += u32::from(b.periods > 4);
        ties += u32::from(b.score[0] == b.score[1]);
        margins.push((i32::from(b.score[0]) - i32::from(b.score[1])).abs());
        for s in &b.stats {
            add_stats(&mut t, s);
        }
    }
    let g = results.len() as f32;
    let teams = 2.0 * g;
    let pct = |a: u32, b: u32| 100.0 * a as f32 / b.max(1) as f32;
    let per = |x: f32| x / teams;
    let dropbacks = t.pass_attempts + t.sacks;
    println!(
        "{} games ({} plays each)",
        results.len(),
        plays / results.len().max(1)
    );
    println!(
        "points per team {:.1}  [20-25]   OT {:.1}%  ties {:.1}%  one-score games {:.0}%",
        points as f32 / teams,
        pct(ot, results.len() as u32),
        pct(ties, results.len() as u32),
        100.0 * margins.iter().filter(|&&m| m <= 8).count() as f32 / g,
    );
    println!(
        "3rd down {:.1}% [37-43]   4th down {:.1}% ({:.2}/team-game)   drives/team {:.1}   plays/team {:.1}",
        pct(t.third_conversions, t.third_downs),
        pct(t.fourth_conversions, t.fourth_downs),
        per(t.fourth_downs as f32),
        per(t.drives as f32),
        per(t.plays as f32),
    );
    println!(
        "red zone {:.1} trips/team  TD {:.0}% [NFL ~55-60%]  scored {:.0}% [~85%]",
        per(t.red_zone_trips as f32),
        pct(t.red_zone_tds, t.red_zone_trips),
        pct(t.red_zone_scores, t.red_zone_trips),
    );
    println!(
        "passing  comp {:.1}% [62-67]  Y/A {:.2} [6.5-7.5]  INT {:.1}% [2-3]  sack {:.1}% [6-8]  {:.0} yds/team  {:.1} TD",
        pct(t.completions, t.pass_attempts),
        t.pass_yards / t.pass_attempts.max(1) as f32,
        pct(t.interceptions, t.pass_attempts),
        pct(t.sacks, dropbacks),
        per(t.pass_yards - t.sack_yards),
        per(t.pass_tds as f32),
    );
    println!(
        "rushing  {:.1} att  YPC {:.2} [4.0-4.6]  {:.0} yds/team  {:.1} TD",
        per(t.rushes as f32),
        t.rush_yards / t.rushes.max(1) as f32,
        per(t.rush_yards),
        per(t.rush_tds as f32),
    );
    // NFL references are rough recent-season figures per team-game.
    println!(
        "turnovers  INT {:.2}/team [NFL ~0.7-0.8]  fumbles {:.2}/team [~1.0-1.2], lost {:.2} [~0.45-0.55] ({:.0}% lost [~45-50%])  giveaways {:.2} [~1.2-1.3]",
        per(t.interceptions as f32),
        per(t.fumbles as f32),
        per(t.fumbles_lost as f32),
        pct(t.fumbles_lost, t.fumbles),
        per((t.interceptions + t.fumbles_lost) as f32),
    );
    println!(
        "kicking  FG {:.1}% ({:.2}/team, long {:.0})  XP {:.1}%  2-pt {}/{}  punts {:.1}/team gross {:.1} net {:.1}",
        pct(t.fg_made, t.fg_attempts),
        per(t.fg_attempts as f32),
        t.fg_long,
        pct(t.xp_made, t.xp_attempts),
        t.two_point_made,
        t.two_point_attempts,
        per(t.punts as f32),
        t.punt_yards / t.punts.max(1) as f32,
        t.punt_net / t.punts.max(1) as f32,
    );
    println!(
        "returns  KR {:.1} avg ({:.0}% touchbacks)  PR {:.1} avg ({:.0}% of punts)  return TDs {}  def TDs {}  safeties {}  onside {}/{}",
        t.kick_return_yards / t.kick_returns.max(1) as f32,
        pct(t.touchbacks, t.kickoffs),
        t.punt_return_yards / t.punt_returns.max(1) as f32,
        pct(t.punt_returns, t.punts),
        t.return_tds,
        t.defensive_tds,
        t.safeties,
        t.onside_recovered,
        t.onside_attempts,
    );
    println!(
        "clock    timeouts {:.2}/team  kneels {:.2}/team  spikes {:.2}/team  possession {:.1} min",
        per(t.timeouts_used as f32),
        per(t.kneels as f32),
        per(t.spikes as f32),
        per(t.possession) / 60.0,
    );
    [
        points as f32 / teams,
        pct(t.third_conversions, t.third_downs),
        pct(t.completions, t.pass_attempts),
        t.pass_yards / t.pass_attempts.max(1) as f32,
        pct(t.interceptions, t.pass_attempts),
        pct(t.sacks, dropbacks),
        t.rush_yards / t.rushes.max(1) as f32,
    ]
}

fn add_stats(t: &mut TeamStats, s: &TeamStats) {
    t.plays += s.plays;
    t.first_downs += s.first_downs;
    t.pass_attempts += s.pass_attempts - s.spikes;
    t.completions += s.completions;
    t.pass_yards += s.pass_yards;
    t.pass_tds += s.pass_tds;
    t.interceptions += s.interceptions;
    t.sacks += s.sacks;
    t.sack_yards += s.sack_yards;
    t.rushes += s.rushes - s.kneels;
    t.rush_yards += s.rush_yards + s.kneels as f32;
    t.rush_tds += s.rush_tds;
    t.fumbles += s.fumbles;
    t.fumbles_lost += s.fumbles_lost;
    t.third_downs += s.third_downs;
    t.third_conversions += s.third_conversions;
    t.fourth_downs += s.fourth_downs;
    t.fourth_conversions += s.fourth_conversions;
    t.punts += s.punts;
    t.punt_yards += s.punt_yards;
    t.punt_net += s.punt_net;
    t.fg_attempts += s.fg_attempts;
    t.fg_made += s.fg_made;
    t.fg_long = t.fg_long.max(s.fg_long);
    t.xp_attempts += s.xp_attempts;
    t.xp_made += s.xp_made;
    t.two_point_attempts += s.two_point_attempts;
    t.two_point_made += s.two_point_made;
    t.kick_returns += s.kick_returns;
    t.kick_return_yards += s.kick_return_yards;
    t.punt_returns += s.punt_returns;
    t.punt_return_yards += s.punt_return_yards;
    t.return_tds += s.return_tds;
    t.defensive_tds += s.defensive_tds;
    t.safeties += s.safeties;
    t.kickoffs += s.kickoffs;
    t.touchbacks += s.touchbacks;
    t.onside_attempts += s.onside_attempts;
    t.onside_recovered += s.onside_recovered;
    t.timeouts_used += s.timeouts_used;
    t.kneels += s.kneels;
    t.spikes += s.spikes;
    t.possession += s.possession;
    t.drives += s.drives;
    t.red_zone_trips += s.red_zone_trips;
    t.red_zone_tds += s.red_zone_tds;
    t.red_zone_scores += s.red_zone_scores;
}

/// Points a scoring play is worth in the expected-points table (a
/// touchdown with its try).
const TD_VALUE: f32 = 6.95;

/// Measures the expected-points tables from `n` games and rewrites
/// `crates/sim/src/ep_table.rs`.
fn ep(n: u64, seed: u64) -> ExitCode {
    let results = run_games(n, seed);
    let mut value = [(0f64, 0u32); 101];
    let mut convert = [(0u32, 0u32); 21];
    let (mut two_made, mut two_tries) = (0u32, 0u32);
    for (g, _) in &results {
        let log = &g.log;
        let before = |i: usize| if i == 0 { [0, 0] } else { log[i - 1].score };
        let half = |period: u8| period.div_ceil(2);
        for (i, r) in log.iter().enumerate() {
            let Some(d) = r.downs else { continue };
            if d.down >= 3 {
                let k = (d.distance.round() as usize).clamp(1, 20);
                convert[k].1 += 1;
                convert[k].0 += u32::from(r.converted);
            }
            if d.down != 1 || r.period > 4 {
                continue;
            }
            // The next score this half, from this team's side.
            let mut points = 0.0;
            for (j, later) in log.iter().enumerate().skip(i) {
                if half(later.period) != half(r.period) {
                    break;
                }
                let (b, a) = (before(j), later.score);
                if a != b {
                    let (team, delta) = if a[0] != b[0] {
                        (0, a[0] - b[0])
                    } else {
                        (1, a[1] - b[1])
                    };
                    let p = if delta >= 6 {
                        TD_VALUE
                    } else {
                        f32::from(delta)
                    };
                    points = if team == r.team { p } else { -p };
                    break;
                }
            }
            let y = (d.yard.round() as usize).clamp(1, 99);
            value[y].0 += f64::from(points);
            value[y].1 += 1;
        }
        for s in &g.stats {
            two_made += s.two_point_made;
            two_tries += s.two_point_attempts;
        }
    }
    // Smooth over ±`W` yards, weighted by count.
    const W: usize = 4;
    let mut first = [0f32; 101];
    for (y, f) in first.iter_mut().enumerate().take(100).skip(1) {
        let (lo, hi) = (y.saturating_sub(W).max(1), (y + W).min(99));
        let (sum, count) = (lo..=hi).fold((0.0, 0), |(s, c), k| (s + value[k].0, c + value[k].1));
        *f = (sum / f64::from(count.max(1))) as f32;
    }
    first[0] = 2.0 * first[1] - first[2];
    first[100] = 2.0 * first[99] - first[98];
    // Never worth less closer in (thin samples near the goal lines).
    for y in (0..100).rev() {
        first[y] = first[y].min(first[y + 1]);
    }
    let mut conv = [0f32; 21];
    let mut floor = 1.0f32;
    for k in 1..=20 {
        let (m, t) = convert[k];
        let rate = m as f32 / t.max(1) as f32;
        floor = floor.min(if t < 30 { floor } else { rate });
        conv[k] = floor;
    }
    conv[0] = conv[1];
    let two = two_made as f32 / two_tries.max(1) as f32;
    let mut out = String::from(
        "//! Generated by `harness ep` (see `ep`). Do not edit by hand.\n\n\
         #![allow(clippy::approx_constant)]\n\n\
         /// Expected points of 1st and 10 (or 1st and goal) by yards from the\n\
         /// offense's own goal line, 0–100: the next score in the half, from\n\
         /// the offense's side.\n\
         pub const FIRST_DOWN: [f32; 101] = [\n",
    );
    for row in first.chunks(10) {
        let cells: Vec<String> = row.iter().map(|v| format!("{v:.2}")).collect();
        out += &format!("    {},\n", cells.join(", "));
    }
    out += "];\n\n/// Share of 3rd and 4th downs converted, by yards to go (index 1–20; 20\n\
            /// stands for 20 or more).\npub const CONVERT: [f32; 21] = [\n";
    for row in conv.chunks(11) {
        let cells: Vec<String> = row.iter().map(|v| format!("{v:.2}")).collect();
        out += &format!("    {},\n", cells.join(", "));
    }
    out += &format!(
        "];\n\n/// Share of 2-point tries converted.\npub const TWO_POINT: f32 = {two:.2};\n"
    );
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../sim/src/ep_table.rs");
    if let Err(e) = std::fs::write(path, out) {
        eprintln!("writing {path}: {e}");
        return ExitCode::FAILURE;
    }
    println!(
        "{} games: 1st down at own 25 {:.2}, the 50 {:.2}, opp 25 {:.2}; convert 1 {:.2} 5 {:.2} 10 {:.2}; 2-pt {:.2} ({two_tries})",
        results.len(),
        first[25],
        first[50],
        first[75],
        conv[1],
        conv[5],
        conv[10],
        two
    );
    ExitCode::SUCCESS
}

fn print_game(seed: u64) -> ExitCode {
    let mut g = Game::new(seed, game_squads(seed, 0), GameConfig::smart());
    let b = g.play_out();
    for r in &g.log {
        println!(
            "Q{} {:>5}  T{} {:<22} {:<28} {:<60} {}-{}",
            r.period, r.clock, r.team, r.situation, r.play, r.summary, r.score[0], r.score[1]
        );
    }
    println!(
        "final {}-{} ({} periods, {} plays)",
        b.score[0], b.score[1], b.periods, b.plays
    );
    ExitCode::SUCCESS
}

/// The pocket ratings `pocket` sets on every passer, low to high.
const POCKET_TIERS: [f32; 3] = [0.15, 0.5, 0.85];

/// Every squad's QBs given the pocket skills of a passer whose pocket
/// ratings (PKT, BLD, CMP, IMP) are all `rating`, through the league's
/// own mapping, the rest left as drawn.
fn with_pocket(squads: &[Squad], rating: f32) -> Vec<Squad> {
    use league::ratings::{self, Attr, Body};
    use sim::players::Position;
    let mut r = ratings::mean(Position::Qb, None);
    for a in [Attr::Pkt, Attr::Bld, Attr::Cmp, Attr::Imp] {
        r[a as usize] = rating;
    }
    let body = Body {
        position: Position::Qb,
        style: None,
        height: 75.0,
        weight: 220.0,
    };
    let pocket = ratings::profile(0, &body, &r, &[]).skills;
    squads
        .iter()
        .map(|s| {
            let mut s = s.clone();
            for (position, profile) in &mut s.players {
                if *position == Position::Qb {
                    let sk = &mut profile.skills;
                    sk.feel = pocket.feel;
                    sk.blind = pocket.blind;
                    sk.nerves = pocket.nerves;
                    sk.extend = pocket.extend;
                }
            }
            s
        })
        .collect()
}

/// `pocket [n] [seed]`: the same `n` random plays with every passer's
/// pocket ratings at each of `POCKET_TIERS`, and what the pass game does
/// with them: sacks, how often pressure becomes a sack, time to throw, how
/// often he leaves the tackle box and throws from outside it, scrambles,
/// and yards per dropback (sacks and scrambles counted).
fn pocket(n: u64, seed: u64) -> ExitCode {
    let mut team_rng = Pcg32::derive(seed, u64::MAX);
    let base: Vec<Squad> = (0..SQUAD_POOL)
        .map(|_| Squad::placeholder(&mut team_rng))
        .collect();
    println!(
        "pocket ratings  dropbacks  sack%  sack/press  TTT   left box  thrown outside  scramble  comp%  yd/dropback  slipped  deepest  9+ deep  comp outside"
    );
    for rating in POCKET_TIERS {
        let squads = with_pocket(&base, rating);
        let (mut dropbacks, mut sacks, mut pressured, mut left, mut outside) = (0u32, 0, 0, 0, 0);
        let (mut scrambles, mut attempts, mut completions) = (0u32, 0, 0);
        let (mut yards, mut ttt, mut thrown) = (0.0f32, 0.0f32, 0u32);
        let (mut reached, mut slipped) = (0u32, 0u32);
        let (mut deepest_sum, mut very_deep) = (0.0f32, 0u32);
        let (mut outside_att, mut outside_comp) = (0u32, 0u32);
        for i in 0..n {
            let mut play = random_play(seed, i, &squads);
            if !play.is_pass() {
                continue;
            }
            let qb = play.passer();
            let ball_y = play.setup.ball_y;
            let (mut wide, mut threw_wide, mut was_pressured) = (false, false, false);
            let mut done = false;
            let los = play.setup.los_x;
            let mut deepest = 0.0f32;
            let mut seen = 0;
            while !play.is_over() {
                play.step();
                let backfield = play.phase == sim::play::Phase::Backfield;
                let out = (play.players.pos[qb].y - ball_y).abs() > 4.5;
                wide |= backfield && out;
                if backfield && !done {
                    deepest = deepest.max(los - play.players.pos[qb].x);
                }
                for e in &play.events[seen..] {
                    match e.kind {
                        EventKind::Pressure { .. } => was_pressured = true,
                        EventKind::Throw { .. } => {
                            threw_wide |= out;
                            done = true;
                        }
                        EventKind::Scramble { .. } => done = true,
                        EventKind::Duel {
                            carrier, result, ..
                        } if !done && usize::from(carrier) == qb && result != "gang" => {
                            reached += 1;
                            slipped += u32::from(result == "escaped");
                        }
                        _ => {}
                    }
                }
                seen = play.events.len();
            }
            let r = play.result.clone().expect("over");
            dropbacks += 1;
            deepest_sum += deepest;
            very_deep += u32::from(deepest >= 9.0);
            sacks += u32::from(r.outcome == Outcome::Sack);
            pressured += u32::from(was_pressured);
            left += u32::from(wide);
            outside += u32::from(threw_wide);
            if threw_wide && r.is_attempt() {
                outside_att += 1;
                outside_comp += u32::from(r.is_completion());
            }
            scrambles += u32::from(r.scramble);
            attempts += u32::from(r.is_attempt());
            completions += u32::from(r.is_completion());
            yards += r.yards;
            if let Some(t) = r.time_to_throw {
                ttt += t;
                thrown += 1;
            }
        }
        let pct = |a: u32, b: u32| 100.0 * a as f32 / b.max(1) as f32;
        println!(
            "{rating:>14.2}  {dropbacks:>9}  {:>5.1}  {:>9.0}%  {:.2}  {:>7.1}%  {:>13.1}%  {:>7.1}%  {:>5.1}  {:>11.2}  {:>6.0}%  {:>6.1}  {:>6.1}%  {:>11.1}%",
            pct(sacks, dropbacks),
            pct(sacks, pressured),
            ttt / thrown.max(1) as f32,
            pct(left, dropbacks),
            pct(outside, dropbacks),
            pct(scrambles, dropbacks),
            pct(completions, attempts),
            yards / dropbacks.max(1) as f32,
            pct(slipped, reached),
            deepest_sum / dropbacks.max(1) as f32,
            pct(very_deep, dropbacks),
            pct(outside_comp, outside_att),
        );
    }
    ExitCode::SUCCESS
}

fn plays(n: u64, seed: u64) -> ExitCode {
    let mut team_rng = Pcg32::derive(seed, u64::MAX);
    let squads: Vec<Squad> = (0..SQUAD_POOL)
        .map(|_| Squad::placeholder(&mut team_rng))
        .collect();
    let mut all = Line::default();
    let mut by_coverage: Vec<Line> = Coverage::ALL.iter().map(|_| Line::default()).collect();
    let mut by_concept: Vec<Line> = PASS_CONCEPTS.iter().map(|_| Line::default()).collect();
    let mut outcomes = [0u32; 9];
    let mut contest = Contest::default();
    let mut trench = Trench::default();
    let mut open = OpenField::default();
    let mut balance = Balance::default();
    let mut ticks = 0u64;
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut event_counts: std::collections::BTreeMap<String, u32> = Default::default();
    let (mut pass_plays, mut backs_blocking) = (0u32, 0u32);

    let start = Instant::now();
    for i in 0..n {
        let mut play = random_play(seed, i, &squads);
        let r = play.run().clone();
        ticks += u64::from(r.ticks);
        hash = (hash ^ u64::from(r.ticks) ^ u64::from(r.yards.to_bits()))
            .wrapping_mul(0x0100_0000_01b3);
        all.add(&r);
        contest.add(&play, &r);
        trench.add(&play, &r);
        open.add(&play, &r);
        balance.add(&play, &r);
        let coverage = Coverage::ALL
            .iter()
            .position(|&c| c == play.setup.defense.coverage)
            .expect("known coverage");
        by_coverage[coverage].add(&r);
        if let OffensePlay::Pass { concept } = play.setup.offense.play {
            by_concept[concept].add(&r);
            pass_plays += 1;
            backs_blocking += u32::from(play.back_blocking());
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
    println!(
        "a back blocking on {:.0}% of pass plays",
        100.0 * backs_blocking as f32 / pass_plays.max(1) as f32
    );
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
        "fumble lost",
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
    trench.report();
    open.report();
    contest.report();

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
    println!();
    balance.report();
    ExitCode::SUCCESS
}

fn print_play(seed: u64, index: u64) -> ExitCode {
    let world = World::new(seed);
    let mut play = scrimmage_play(seed, index, &world.game.squads);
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

fn trace(seed: u64, index: u64) -> ExitCode {
    let world = World::new(seed);
    let fresh = || scrimmage_play(seed, index, &world.game.squads);
    let mut probe = fresh();
    let r = probe.run().clone();
    let Some(focus) = r.target.or(r.carrier).map(usize::from) else {
        eprintln!("no target or carrier to follow");
        return ExitCode::FAILURE;
    };
    let mut play = fresh();
    let at = |p: sim::math::Vec2| format!("({:5.1},{:5.1})", p.x, p.y);
    let route = play
        .diagram
        .routes
        .iter()
        .find(|l| usize::from(l.player) == focus)
        .map_or("no route", |l| l.kind);
    if let Some(l) = play
        .diagram
        .routes
        .iter()
        .find(|l| usize::from(l.player) == focus)
    {
        let points: Vec<String> = l.points.iter().map(|&p| at(p)).collect();
        println!("route {}", points.join(" -> "));
    }
    println!(
        "{} {} vs {}; following {} ({}, {route})",
        play.setup.offense.formation().name,
        play.setup.offense.play_name(),
        play.setup.defense.coverage.label(),
        play.roles[focus].label(),
        focus
    );
    while !play.is_over() {
        play.step();
        if play.tick % 3 != 0 {
            continue;
        }
        let me = play.players.pos[focus];
        let mut near: Vec<usize> = (11..22).collect();
        near.sort_by(|&a, &b| {
            play.players.pos[a]
                .distance(me)
                .total_cmp(&play.players.pos[b].distance(me))
        });
        let b = play.ball.pos;
        let mut line = format!(
            "{:4.1}s ball ({:5.1},{:5.1},{:4.1})  {} {} v{:4.1}",
            play.tick as f32 / TICK_HZ as f32,
            b.x,
            b.y,
            b.z,
            play.roles[focus].label(),
            at(me),
            play.players.vel[focus].length()
        );
        for &d in &near[..2] {
            line += &format!(
                "  {} {} {:4.1}yd",
                play.roles[d].label(),
                at(play.players.pos[d]),
                play.players.pos[d].distance(me)
            );
        }
        if play.eyes == Some(focus) {
            line += "  <- QB eyes";
        }
        println!("{line}");
    }
    for e in &play.events {
        println!("  {:>5.2}s  {:?}", e.tick as f32 / TICK_HZ as f32, e.kind);
    }
    ExitCode::SUCCESS
}

/// Every player's spot and job, every `every` decisions (0.1 s each).
fn field(seed: u64, index: u64, every: u64) -> ExitCode {
    let world = World::new(seed);
    let mut play = scrimmage_play(seed, index, &world.game.squads);
    println!(
        "{} {} vs {} {}; LOS {:.1}",
        play.setup.offense.formation().name,
        play.setup.offense.play_name(),
        play.setup.defense.package.label(),
        play.setup.defense.coverage.label(),
        play.setup.los_x
    );
    let period = 3 * every.max(1) as u32;
    let show = |play: &Play| {
        println!(
            "{:.1}s  ball ({:5.1},{:5.1}) held by {:?}",
            play.tick as f32 / TICK_HZ as f32,
            play.ball.pos.x,
            play.ball.pos.y,
            play.holder
        );
        for i in 0..22 {
            let p = play.players.pos[i];
            println!(
                "  {i:>2} {:<4} ({:5.1},{:5.1}) {}",
                play.roles[i].label(),
                p.x,
                p.y,
                play.debug_job(i)
            );
        }
    };
    show(&play);
    while !play.is_over() {
        play.step();
        if play.tick.is_multiple_of(period) {
            show(&play);
        }
    }
    for e in &play.events {
        println!("  {:>5.2}s  {:?}", e.tick as f32 / TICK_HZ as f32, e.kind);
    }
    println!("{}", play.summary().unwrap_or_default());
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
        world.play_index()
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
            (w.state_hash(), w.play_index())
        };
        let ((a, plays), (b, _)) = (run(), run());
        let status = if a == b { "ok" } else { "MISMATCH" };
        ok &= a == b;
        println!("seed {seed:>20}: {a:016x} after {plays} plays {status}");
        // A whole game headless, twice.
        let game = || {
            let mut g = Game::new(seed, game_squads(seed, 0), GameConfig::smart());
            let b = g.play_out();
            (b.score, b.plays, format!("{:?}", b.stats))
        };
        let (a, b) = (game(), game());
        ok &= a == b;
        println!(
            "seed {seed:>20}: game {}-{} in {} plays {}",
            a.0[0],
            a.0[1],
            a.1,
            if a == b { "ok" } else { "MISMATCH" }
        );
    }
    // A whole league run, twice: the saves must match byte for byte.
    let season = || {
        let mut run = Run::new(7, Some(3));
        run.sim_to_end().expect("an auto-drafted run finishes");
        (run.save(), run.champion)
    };
    let (a, b) = (season(), season());
    ok &= a == b;
    println!(
        "season 7: champion {:?}, save {} bytes {}",
        a.1,
        a.0.len(),
        if a == b { "ok" } else { "MISMATCH" }
    );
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

/// Team strength (`team::strength`) right after the draft.
fn strengths(run: &Run) -> Vec<f32> {
    (0..run.teams.len())
        .map(|t| team::strength(run.roster(t).into_iter()))
        .collect()
}

fn print_season(seed: u64) -> ExitCode {
    let start = Instant::now();
    let mut run = Run::new(seed, None);
    run.auto_draft();
    let strength = strengths(&run);
    let names: Vec<String> = run.teams.iter().map(|t| t.abbr.clone()).collect();
    let abbr = |t: usize| names[t].clone();
    println!("Draft, round 1:");
    for pick in run.draft.picks.iter().take(run.teams.len()) {
        if let Some(p) = run.player(pick.player) {
            println!(
                "  {:>2}. {:<4} {:<20} {:<3} OVR {}",
                pick.overall,
                abbr(pick.team),
                p.name,
                p.position_label(),
                p.ovr()
            );
        }
    }
    if let Err(e) = run.sim_to_end() {
        eprintln!("{e}");
        return ExitCode::FAILURE;
    }
    let secs = start.elapsed().as_secs_f64();
    println!("\nStandings:");
    for s in run.standings() {
        let t = &run.teams[s.team];
        println!(
            "  {:<26} div {}  {:>2}-{:>2}-{}  PF {:>3} PA {:>3}  strength {:.1}",
            t.name(),
            s.division + 1,
            s.wins,
            s.losses,
            s.ties,
            s.points_for,
            s.points_against,
            strength[s.team],
        );
    }
    println!("\nPlayoffs:");
    for r in run.results.iter().filter(|r| r.round.is_some()) {
        println!(
            "  {:<10} {} {} - {} {}{}",
            if r.round == Some(0) {
                "semifinal"
            } else {
                "final"
            },
            abbr(r.away),
            r.score[1],
            r.score[0],
            abbr(r.home),
            if r.periods > 4 { " (OT)" } else { "" }
        );
    }
    if let Some(c) = run.champion {
        println!("Champion: {}", run.teams[c].name());
    }
    let who = |id: u32| {
        run.player(id).map_or("?".to_string(), |p| {
            let team = p.team.map_or("FA".to_string(), abbr);
            format!(
                "{} ({} {}, OVR {})",
                p.name,
                p.position_label(),
                team,
                p.ovr()
            )
        })
    };
    println!("\nLeaders:");
    for c in Category::ALL {
        let top: Vec<String> = stats::leaders(&run.season, c, 3)
            .into_iter()
            .map(|(id, v)| format!("{} {v:.0}", who(id)))
            .collect();
        println!("  {:<16} {}", c.label(), top.join(" | "));
    }
    if let Some(a) = &run.awards {
        println!("\nAwards:");
        let line = |label: &str, id: Option<u32>| {
            println!("  {label:<26} {}", id.map_or("-".to_string(), who));
        };
        line("MVP", a.mvp);
        line("Offensive Player", a.offensive_player);
        line("Defensive Player", a.defensive_player);
        let team: Vec<String> = a
            .all_league
            .iter()
            .map(|(slot, id)| format!("{slot} {}", run.player(*id).map_or("?", |p| &p.name)))
            .collect();
        println!("  All-League: {}", team.join(", "));
    }
    let injuries: usize = run.results.iter().map(|r| r.injuries.len()).sum();
    println!(
        "\n{} games, {injuries} injuries ({:.2} per team-game); {} news items; {secs:.1} s",
        run.results.len(),
        injuries as f32 / (2 * run.results.len()) as f32,
        run.news.len(),
    );
    ExitCode::SUCCESS
}

/// Pearson correlation.
/// Each position group's starters' OVR (`team::ratings`), right after the draft.
fn group_ovrs(run: &Run) -> Vec<Vec<f32>> {
    (0..run.teams.len())
        .map(|t| {
            team::ratings(run.roster(t).into_iter())
                .groups
                .iter()
                .map(|&(_, o)| o)
                .collect()
        })
        .collect()
}

/// Ordinary least squares of `ys` on `xs` (with an intercept, first), by
/// the normal equations. `None` if they're singular.
fn least_squares(xs: &[Vec<f32>], ys: &[f32]) -> Option<Vec<f64>> {
    let k = xs.first()?.len() + 1;
    let mut a = vec![vec![0.0f64; k + 1]; k];
    for (x, &y) in xs.iter().zip(ys) {
        let row: Vec<f64> = std::iter::once(1.0)
            .chain(x.iter().map(|&v| f64::from(v)))
            .collect();
        for i in 0..k {
            for j in 0..k {
                a[i][j] += row[i] * row[j];
            }
            a[i][k] += row[i] * f64::from(y);
        }
    }
    for c in 0..k {
        let pivot = (c..k).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[pivot][c].abs() < 1e-9 {
            return None;
        }
        a.swap(c, pivot);
        for i in 0..k {
            if i != c {
                let f = a[i][c] / a[c][c];
                for j in c..=k {
                    a[i][j] -= f * a[c][j];
                }
            }
        }
    }
    Some((0..k).map(|i| a[i][k] / a[i][i]).collect())
}

fn correlation(xs: &[f32], ys: &[f32]) -> f32 {
    let n = xs.len() as f32;
    let (mx, my) = (xs.iter().sum::<f32>() / n, ys.iter().sum::<f32>() / n);
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for (x, y) in xs.iter().zip(ys) {
        sxy += (x - mx) * (y - my);
        sxx += (x - mx) * (x - mx);
        syy += (y - my) * (y - my);
    }
    sxy / (sxx * syy).sqrt().max(1e-9)
}

/// A finished run, with its teams' strength and group OVRs right after
/// the draft, and its time (s).
type SeasonRun = (Run, Vec<f32>, Vec<Vec<f32>>, f64);

fn seasons(n: u64, seed: u64, check: bool) -> ExitCode {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()) as u64;
    let start = Instant::now();
    let runs: Vec<SeasonRun> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                s.spawn(move || {
                    (0..n)
                        .filter(|i| i % threads == t)
                        .map(|i| {
                            let t0 = Instant::now();
                            let mut run = Run::new(seed.wrapping_add(i), None);
                            run.auto_draft();
                            let strength = strengths(&run);
                            let groups = group_ovrs(&run);
                            run.sim_to_end().expect("an all-CPU run finishes");
                            (run, strength, groups, t0.elapsed().as_secs_f64())
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect()
    });
    let wall = start.elapsed().as_secs_f64();
    let games: Vec<&GameResult> = runs.iter().flat_map(|(r, _, _, _)| &r.results).collect();
    let summaries: Vec<(Summary, f64)> = games
        .iter()
        .map(|g| {
            let s = Summary {
                score: g.score,
                periods: g.periods,
                plays: 0,
                stats: g.stats.clone(),
            };
            (s, 0.0)
        })
        .collect();
    println!(
        "{} runs, {} games (league rosters, fatigue and injuries on)",
        runs.len(),
        games.len()
    );
    let values = report_bands(&summaries);
    // Injuries.
    let injuries: Vec<_> = games.iter().flat_map(|g| &g.injuries).collect();
    let weeks = |w: u8| injuries.iter().filter(|i| i.weeks == w).count() as f32;
    let total = injuries.len().max(1) as f32;
    println!(
        "injuries {:.2} per team-game; out after the game: 0 wk {:.0}%  1 wk {:.0}%  2 wk {:.0}%",
        injuries.len() as f32 / (2 * games.len()) as f32,
        100.0 * weeks(0) / total,
        100.0 * weeks(1) / total,
        100.0 * weeks(2) / total,
    );
    // Snap shares by depth (OVR order) at rotating positions.
    let mut shares: Vec<(sim::players::Position, usize, f32, f32)> = Vec::new();
    for (position, depth) in [
        (sim::players::Position::Rb, 2),
        (sim::players::Position::Wr, 4),
        (sim::players::Position::Te, 2),
        (sim::players::Position::Dl, 6),
        (sim::players::Position::Lb, 4),
        (sim::players::Position::Cb, 4),
    ] {
        for k in 0..depth {
            let (mut share, mut count) = (0.0f32, 0.0f32);
            for (run, _, _, _) in &runs {
                for t in 0..run.teams.len() {
                    let mut group: Vec<_> = run
                        .roster(t)
                        .into_iter()
                        .filter(|p| p.position == position)
                        .collect();
                    group.sort_by_key(|p| (std::cmp::Reverse(p.ovr()), p.id));
                    let Some(p) = group.get(k) else { continue };
                    let team_snaps: u32 = run
                        .results
                        .iter()
                        .filter(|r| r.round.is_none())
                        .flat_map(|r| {
                            let side = if r.home == t {
                                0
                            } else if r.away == t {
                                1
                            } else {
                                return None;
                            };
                            let offense = position_is_offense(position);
                            r.players[side]
                                .iter()
                                .map(|l| {
                                    if offense {
                                        l.snaps_offense
                                    } else {
                                        l.snaps_defense
                                    }
                                })
                                .max()
                        })
                        .sum();
                    let mine = run.season.get(&p.id).map_or(0, |l| {
                        if position_is_offense(position) {
                            l.snaps_offense
                        } else {
                            l.snaps_defense
                        }
                    });
                    share += mine as f32 / team_snaps.max(1) as f32;
                    count += 1.0;
                }
            }
            shares.push((position, k, share / count.max(1.0), count));
        }
    }
    let line: Vec<String> = shares
        .iter()
        .map(|(p, k, s, _)| format!("{}{} {:.0}%", p.label(), k + 1, 100.0 * s))
        .collect();
    println!("snaps    {}", line.join("  "));
    // Target shares by depth (OVR order): does the ball go to the best?
    let mut by_rank: Vec<(String, u32)> = Vec::new();
    let mut all_targets = 0u32;
    for (run, _, _, _) in &runs {
        for t in 0..run.teams.len() {
            let roster = run.roster(t);
            for (position, depth) in [
                (sim::players::Position::Wr, 4),
                (sim::players::Position::Te, 3),
                (sim::players::Position::Rb, 2),
            ] {
                let mut group: Vec<_> = roster.iter().filter(|p| p.position == position).collect();
                group.sort_by_key(|p| (std::cmp::Reverse(p.ovr()), p.id));
                for (k, p) in group.iter().enumerate() {
                    let n = run.season.get(&p.id).map_or(0, |l| l.targets);
                    all_targets += n;
                    let key = format!("{}{}", position.label(), (k + 1).min(depth));
                    match by_rank.iter_mut().find(|(k2, _)| *k2 == key) {
                        Some(e) => e.1 += n,
                        None => by_rank.push((key, n)),
                    }
                }
            }
        }
    }
    let line: Vec<String> = by_rank
        .iter()
        .map(|(k, n)| format!("{k} {:.0}%", 100.0 * *n as f32 / all_targets.max(1) as f32))
        .collect();
    println!(
        "targets  {}  (the last of each group counts the rest)",
        line.join("  ")
    );
    // Scoring as the season goes (training grows players).
    let by_weeks: Vec<String> = [(0, 4), (4, 9), (9, 14)]
        .iter()
        .map(|&(a, b)| {
            let g: Vec<_> = games
                .iter()
                .filter(|g| g.round.is_none() && (a..b).contains(&g.week))
                .collect();
            let pts: u32 = g.iter().map(|g| u32::from(g.score[0] + g.score[1])).sum();
            format!(
                "weeks {}-{} {:.1}",
                a + 1,
                b,
                pts as f32 / (2 * g.len().max(1)) as f32
            )
        })
        .collect();
    println!("points   {}", by_weeks.join("  "));
    // How far the leaders get (per run, then averaged).
    let mut tops = [0.0f32; 5];
    for (run, _, _, _) in &runs {
        for (k, c) in [
            Category::PassYards,
            Category::RushYards,
            Category::ReceivingYards,
            Category::Sacks,
            Category::Interceptions,
        ]
        .into_iter()
        .enumerate()
        {
            tops[k] += stats::leaders(&run.season, c, 1)
                .first()
                .map_or(0.0, |l| l.1);
        }
    }
    let r = runs.len() as f32;
    println!(
        "leaders  pass {:.0} yd  rush {:.0} yd  receiving {:.0} yd  sacks {:.1}  INT {:.1}  (14 games)",
        tops[0] / r,
        tops[1] / r,
        tops[2] / r,
        tops[3] / r,
        tops[4] / r,
    );
    // Does strength predict winning?
    let (mut xs, mut ys) = (Vec::new(), Vec::new());
    let mut champ_rank = 0.0;
    let (mut gx, mut gy) = (Vec::new(), Vec::new());
    for (run, _, groups, _) in &runs {
        for s in run.standings() {
            gx.push(groups[s.team].clone());
            gy.push(s.pct());
        }
    }
    for (run, strength, _, _) in &runs {
        for s in run.standings() {
            xs.push(strength[s.team]);
            ys.push(s.pct());
        }
        if let Some(c) = run.champion {
            champ_rank += strength.iter().filter(|&&x| x > strength[c]).count() as f32 + 1.0;
        }
    }
    let spread = {
        let m = xs.iter().sum::<f32>() / xs.len() as f32;
        (xs.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / xs.len() as f32).sqrt()
    };
    println!(
        "strength σ {:.1} OVR after the draft; r(strength, win%) {:.2}; champion's strength rank {:.1} of 12",
        spread,
        correlation(&xs, &ys),
        champ_rank / runs.len() as f32,
    );
    // Which groups win games: win% per group OVR point, all groups at once
    // (least squares), against each group's share of team strength.
    if let Some(b) = least_squares(&gx, &gy) {
        let weights: Vec<f32> = sim::players::Position::ALL
            .iter()
            .map(|&p| team::starters(p).iter().sum())
            .collect();
        let total: f32 = weights.iter().sum();
        let line: Vec<String> = sim::players::Position::ALL
            .iter()
            .enumerate()
            .map(|(k, p)| {
                format!(
                    "{} {:+.1}% ({:.0}%)",
                    p.label(),
                    b[k + 1] * 100.0,
                    weights[k] / total * 100.0
                )
            })
            .collect();
        println!(
            "  win% per group OVR (share of strength): {}",
            line.join("  ")
        );
    }
    let done = runs
        .iter()
        .filter(|(r, _, _, _)| r.stage == Stage::Done)
        .count();
    let secs: f64 = runs.iter().map(|(_, _, _, s)| s).sum();
    println!(
        "speed    {:.1} s per run (one thread), {:.1} s wall on {threads} threads; {done}/{} runs finished",
        secs / runs.len() as f64,
        wall,
        runs.len()
    );
    if !check {
        return ExitCode::SUCCESS;
    }
    let mut ok = done == runs.len();
    for ((name, lo, hi), v) in BANDS.iter().zip(values) {
        let inside = (*lo..=*hi).contains(&v);
        ok &= inside;
        println!(
            "band     {name:<22} {v:6.2}  [{lo}-{hi}]  {}",
            if inside { "ok" } else { "OUT" }
        );
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        eprintln!("bands: out of band");
        ExitCode::FAILURE
    }
}

fn position_is_offense(p: sim::players::Position) -> bool {
    use sim::players::Position::*;
    matches!(p, Qb | Rb | Wr | Te | Ol)
}

/// `n` finished all-CPU runs of `config`, from `seed` on.
fn finished_runs(n: u64, seed: u64, config: &LeagueConfig) -> Vec<Run> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()) as u64;
    std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                s.spawn(move || {
                    (0..n)
                        .filter(|i| i % threads == t)
                        .map(|i| {
                            let mut run =
                                Run::with_config(seed.wrapping_add(i), None, config.clone());
                            run.auto_draft();
                            run.sim_to_end().expect("an all-CPU run finishes");
                            run
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect()
    })
}

/// Whether a game plan pays (see the module header).
fn gameplan(n: u64, seed: u64) -> ExitCode {
    const CHOICES: [(&str, Option<bool>); 3] = [
        ("never", Some(false)),
        ("every week", Some(true)),
        ("staff decides", None),
    ];
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()) as u64;
    // Each draft's teams: [choice] -> (win %, starters' OVR at the end).
    type Tries = Vec<[(f32, f32); 3]>;
    let teams: Tries = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                s.spawn(move || {
                    let mut out: Tries = Vec::new();
                    for i in (0..n).filter(|i| i % threads == t) {
                        let mut drafted = Run::new(seed.wrapping_add(i), None);
                        drafted.auto_draft();
                        let first = out.len();
                        out.resize(first + drafted.teams.len(), Default::default());
                        for turn in 0..3 {
                            let mut run = drafted.clone();
                            let choice = |t: usize| (t + turn) % 3;
                            run.game_plans =
                                (0..run.teams.len()).map(|t| CHOICES[choice(t)].1).collect();
                            while run.stage == Stage::Regular {
                                run.sim_week().expect("a week plays");
                            }
                            let ovr = strengths(&run);
                            for r in run.standings() {
                                out[first + r.team][choice(r.team)] = (r.pct(), ovr[r.team]);
                            }
                        }
                    }
                    out
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect()
    });
    println!(
        "{} team-seasons each way, from the same drafts",
        teams.len()
    );
    let mean = |xs: &[f32]| xs.iter().sum::<f32>() / xs.len() as f32;
    // Against the staff's rule, team by team, with a standard error.
    let versus = |xs: &[f32]| {
        let m = mean(xs);
        let var = xs.iter().map(|x| (x - m).powi(2)).sum::<f32>() / (xs.len() - 1) as f32;
        (m, (var / xs.len() as f32).sqrt())
    };
    for (k, (name, _)) in CHOICES.iter().enumerate() {
        let win: Vec<f32> = teams.iter().map(|t| 100.0 * t[k].0).collect();
        let ovr: Vec<f32> = teams.iter().map(|t| t[k].1).collect();
        let gap: Vec<f32> = teams.iter().map(|t| 100.0 * (t[k].0 - t[2].0)).collect();
        let (d, se) = versus(&gap);
        println!(
            "{name:<14} win {:.1}%   starters' OVR at season's end {:.2}   vs. staff {d:+.1} ± {se:.1} pts of win%",
            mean(&win),
            mean(&ovr)
        );
    }
    ExitCode::SUCCESS
}

/// What a team's stats and units are worth (see the module header).
fn unit_weights(n: u64, seed: u64) -> ExitCode {
    use league::units::{self, Unit};
    let config = LeagueConfig::sized(32, league::draft::ROUNDS).expect("a real size");
    let runs = finished_runs(n, seed, &config);
    /// Each team's points a game better than its opponents.
    fn margins(games: &[GameResult], teams: usize) -> Vec<f32> {
        let mut sum = vec![(0.0, 0.0); teams];
        for g in games {
            let d = f32::from(g.score[0]) - f32::from(g.score[1]);
            for (t, d) in [(g.home, d), (g.away, -d)] {
                sum[t].0 += d;
                sum[t].1 += 1.0f32;
            }
        }
        sum.iter().map(|(d, n)| d / n.max(1.0)).collect()
    }
    let mut whole: Vec<(Vec<units::UnitScores>, Vec<f32>)> = Vec::new();
    let mut halves = Vec::new();
    for r in &runs {
        let games: Vec<GameResult> = r
            .results
            .iter()
            .filter(|g| g.round.is_none())
            .cloned()
            .collect();
        let mid = games.iter().map(|g| g.week + 1).max().unwrap_or(0) / 2;
        let (first, second): (Vec<_>, Vec<_>) = games.iter().cloned().partition(|g| g.week < mid);
        let t = r.teams.len();
        whole.push((units::scores(&games, t), margins(&games, t)));
        halves.push((units::scores(&first, t), margins(&second, t)));
    }
    let corr = |xy: &[(f32, f32)]| {
        let n = xy.len() as f32;
        let (mx, my) = (
            xy.iter().map(|p| p.0).sum::<f32>() / n,
            xy.iter().map(|p| p.1).sum::<f32>() / n,
        );
        let s = |f: &dyn Fn(&(f32, f32)) -> f32| xy.iter().map(f).sum::<f32>();
        s(&|p| (p.0 - mx) * (p.1 - my))
            / (s(&|p| (p.0 - mx).powi(2)) * s(&|p| (p.1 - my).powi(2)))
                .sqrt()
                .max(1e-9)
    };
    type Seasons = [(Vec<units::UnitScores>, Vec<f32>)];
    let pairs = |of: &Seasons, get: &dyn Fn(&[units::UnitScores], usize) -> f32| {
        let xy: Vec<(f32, f32)> = of
            .iter()
            .flat_map(|(u, m)| (0..m.len()).map(|t| (get(u, t), m[t])))
            .collect();
        corr(&xy)
    };
    println!(
        "{n} seasons of 32 teams. Correlation with point differential a game: the whole season's, and the second half's from the first half's numbers"
    );
    for (k, unit) in Unit::ALL.into_iter().enumerate() {
        let score = |u: &[units::UnitScores], t: usize| u[k].scores[t];
        println!(
            "{:<28} {:>5.2} {:>5.2}",
            unit.label().to_uppercase(),
            pairs(&whole, &score),
            pairs(&halves, &score)
        );
        for (i, p) in unit.parts().iter().enumerate() {
            let z = |u: &[units::UnitScores], t: usize| u[k].parts[t][i].z;
            println!(
                "  {:<26} {:>5.2} {:>5.2}   weight {:.0}",
                p.label,
                pairs(&whole, &z),
                pairs(&halves, &z),
                p.weight.abs()
            );
        }
    }
    // Least squares: points a game for one deviation of each unit.
    let units: Vec<usize> = (3..8).collect();
    let (mut rows, mut ys) = (Vec::new(), Vec::new());
    for (u, m) in &whole {
        for t in 0..m.len() {
            let x: Vec<f32> = units
                .iter()
                .map(|&k| (u[k].scores[t] - 50.0) / 10.0)
                .collect();
            rows.push(x);
            ys.push(m[t]);
        }
    }
    println!("\npoints a game for one deviation of each unit, the others equal:");
    for (&k, b) in units
        .iter()
        .zip(least_squares(&rows, &ys).unwrap_or_default().iter().skip(1))
    {
        println!("  {:<26} {b:>5.2}", Unit::ALL[k].label());
    }
    let (mut rows, mut ys) = (Vec::new(), Vec::new());
    for (u, m) in &whole {
        for t in 0..m.len() {
            rows.push([1, 2, 7].map(|k| (u[k].scores[t] - 50.0) / 10.0).to_vec());
            ys.push(m[t]);
        }
    }
    let b = least_squares(&rows, &ys).unwrap_or_default();
    println!(
        "  offense {:.2}, defense {:.2}, special teams {:.2}",
        b[1], b[2], b[3]
    );
    // And for one of each stat, within its side of the ball.
    for k in [3, 4, 5, 6, 7] {
        let unit = Unit::ALL[k];
        let (mut rows, mut ys) = (Vec::new(), Vec::new());
        for (u, m) in &whole {
            for t in 0..m.len() {
                let mut x: Vec<f32> = u[k].parts[t].iter().map(|p| p.z).collect();
                x.extend(
                    units
                        .iter()
                        .filter(|&&j| j != k)
                        .map(|&j| (u[j].scores[t] - 50.0) / 10.0),
                );
                rows.push(x);
                ys.push(m[t]);
            }
        }
        let b = least_squares(&rows, &ys).unwrap_or_default();
        let line: Vec<String> = unit
            .parts()
            .iter()
            .zip(b.iter().skip(1))
            .map(|(p, b)| format!("{} {b:.2}", p.label))
            .collect();
        println!("  {}: {}", unit.label(), line.join(", "));
    }
    ExitCode::SUCCESS
}

/// How a 32-team league's seasons compare with the NFL where the averages
/// (`bands`) don't show it: who gets the carries and what a back's rating
/// is worth, contact, the pass rush, quarterback runs, runs by kind, man
/// and zone, season leaders and the season's best plays. The targets are
/// in brackets.
fn targets(n: u64, seed: u64) -> ExitCode {
    use sim::playbook::RunCarrier;
    use sim::players::Position;
    let config = LeagueConfig::sized(32, league::draft::ROUNDS).expect("a real size");
    let runs = finished_runs(n, seed, &config);
    let games: usize = runs.iter().map(|r| r.results.len()).sum();
    let team_games = 2.0 * games as f32;
    let snaps: Vec<Snap> = runs
        .iter()
        .flat_map(|r| &r.results)
        .flat_map(|g| analytics::unpack(&g.snaps))
        .collect();
    let mean = |of: &[&Snap], f: &dyn Fn(&Snap) -> f32| {
        of.iter().map(|s| f(s)).sum::<f32>() / of.len().max(1) as f32
    };
    let pct = |of: &[&Snap], f: &dyn Fn(&Snap) -> bool| {
        100.0 * of.iter().filter(|s| f(s)).count() as f32 / of.len().max(1) as f32
    };
    let passes: Vec<&Snap> = snaps.iter().filter(|s| s.pass).collect();
    let rushes: Vec<&Snap> = snaps.iter().filter(|s| !s.pass).collect();
    let tried: Vec<&Snap> = passes
        .iter()
        .copied()
        .filter(|s| s.thrown || s.throwaway)
        .collect();
    let points: f32 = runs
        .iter()
        .flat_map(|r| &r.results)
        .map(|g| f32::from(g.score[0] + g.score[1]))
        .sum();
    println!(
        "{games} games: {:.1} points  comp {:.1}%  Y/A {:.2}  INT {:.1}%  sack {:.1}%  YPC {:.2}",
        points / team_games,
        pct(&tried, &|s| s.complete),
        mean(&tried, &|s| s.yards),
        pct(&tried, &|s| s.interception),
        pct(&passes, &|s| s.sack),
        mean(&rushes, &|s| s.yards),
    );

    // Backs.
    let mut carries = [0.0f32; 3];
    let mut tiers = [(0u32, 0.0f32, 0.0f32); 5];
    for r in &runs {
        for t in 0..r.teams.len() {
            let mut c: Vec<f32> = r
                .players
                .iter()
                .filter(|p| p.team == Some(t) && p.position == Position::Rb)
                .filter_map(|p| r.season.get(&p.id))
                .map(|l| l.rushes as f32 / 17.0)
                .collect();
            c.sort_by(|a, b| b.total_cmp(a));
            for (k, x) in c.iter().take(3).enumerate() {
                carries[k] += x / (runs.len() * r.teams.len()) as f32;
            }
        }
        for p in r.players.iter().filter(|p| p.position == Position::Rb) {
            if let Some(l) = r.season.get(&p.id) {
                let t = &mut tiers[(usize::from(p.ovr()).saturating_sub(48) / 8).min(4)];
                t.0 += l.rushes;
                t.1 += l.rush_before;
                t.2 += l.rush_yards;
            }
        }
    }
    println!(
        "\nbefore contact {:.2} [2.5]  after {:.2} [1.9]   RB carries a game {:.1} / {:.1} / {:.1} [13-16 / 6-8 / 1-3]",
        mean(&rushes, &|s| s.before),
        mean(&rushes, &|s| s.after),
        carries[0],
        carries[1],
        carries[2],
    );
    for (k, (n, before, yards)) in tiers.iter().enumerate() {
        let c = (*n).max(1) as f32;
        println!(
            "  RB OVR {:>2}+  {n:>6} carries  YPC {:.2}  before {:.2}  after {:.2}{}",
            48 + 8 * k,
            yards / c,
            before / c,
            (yards - before) / c,
            if k == 4 { "  [1.5 over the first]" } else { "" },
        );
    }

    // Who the passes go to: (targets, catches, yards) of the QBs, RBs, WRs
    // and TEs, and each team's leading back's receiving yards.
    let mut thrown = [(0u32, 0u32, 0.0f32); 4];
    let mut lead = 0.0;
    for r in &runs {
        for (t, _) in r.teams.iter().enumerate() {
            let yards =
                |p: &league::player::Player| r.season.get(&p.id).map_or(0.0, |l| l.receiving_yards);
            lead += r
                .players
                .iter()
                .filter(|p| p.team == Some(t) && p.position == Position::Rb)
                .map(yards)
                .fold(0.0, f32::max)
                / (runs.len() * r.teams.len()) as f32;
        }
        for p in &r.players {
            if let (Some(l), Some(k)) = (
                r.season.get(&p.id),
                [Position::Qb, Position::Rb, Position::Wr, Position::Te]
                    .iter()
                    .position(|&x| x == p.position),
            ) {
                thrown[k].0 += l.targets;
                thrown[k].1 += l.receptions;
                thrown[k].2 += l.receiving_yards;
            }
        }
    }
    let targets: u32 = thrown.iter().map(|t| t.0).sum();
    println!("\ntargets [WR 59 / TE 21 / RB 20%]");
    for (k, label) in [(2, "WR"), (3, "TE"), (1, "RB")] {
        let (n, caught, yards) = thrown[k];
        println!(
            "  {label}  {:>4.1}%  comp {:.1}%  {:.1} yards a team-game",
            100.0 * n as f32 / targets.max(1) as f32,
            100.0 * caught as f32 / n.max(1) as f32,
            yards / team_games,
        );
    }
    println!("  a team's leading receiving back: {lead:.0} yards a season");

    // Runs by kind.
    println!("\nruns           calls/g    YPC  median  stuff%   10+%   40+%");
    let kind = |s: &Snap| {
        let c = &RUN_CONCEPTS[usize::from(s.concept)];
        match c.carrier {
            RunCarrier::Jet => 2,
            RunCarrier::Sneak => 4,
            RunCarrier::Fullback => 5,
            RunCarrier::Qb => 3,
            RunCarrier::Read if s.player == s.passer => 3,
            _ if c.gap.depth() <= 1 => 0,
            _ => 1,
        }
    };
    let names = [
        "inside [3.7-4.3]",
        "outside [4.3-4.8]",
        "jet [5.5]",
        "QB designed",
        "sneak",
        "fullback",
    ];
    for (k, name) in names.iter().enumerate() {
        let of: Vec<&Snap> = rushes.iter().copied().filter(|s| kind(s) == k).collect();
        let mut y: Vec<f32> = of.iter().map(|s| s.yards).collect();
        y.sort_by(f32::total_cmp);
        println!(
            "  {name:<18}{:>5.2}{:>7.2}{:>8.1}{:>8.1}{:>7.1}{:>7.2}",
            of.len() as f32 / team_games,
            mean(&of, &|s| s.yards),
            y.get(y.len() / 2).copied().unwrap_or(0.0),
            pct(&of, &|s| s.yards < 0.5),
            pct(&of, &|s| s.yards >= 10.0),
            pct(&of, &|s| s.yards >= 40.0),
        );
    }

    println!("\ncoverage      calls%   comp%  net/db  sack%  succ%    YPC   10+%   40+%");
    for (k, c) in Coverage::ALL.iter().enumerate() {
        let of = |list: &[&Snap]| -> Vec<Snap> {
            list.iter()
                .filter(|s| usize::from(s.coverage) == k)
                .map(|s| **s)
                .collect()
        };
        let (p, a, r) = (of(&passes), of(&tried), of(&rushes));
        let (p, a, r): (Vec<&Snap>, Vec<&Snap>, Vec<&Snap>) =
            (p.iter().collect(), a.iter().collect(), r.iter().collect());
        println!(
            "  {:<12}{:>6.1}{:>8.1}{:>8.2}{:>7.1}{:>7.1}{:>7.2}{:>7.1}{:>7.2}",
            c.label(),
            100.0 * (p.len() + r.len()) as f32 / snaps.len() as f32,
            pct(&a, &|s| s.complete),
            mean(&p, &|s| s.yards),
            pct(&p, &|s| s.sack),
            pct(&p, &|s| s.success),
            mean(&r, &|s| s.yards),
            pct(&r, &|s| s.yards >= 10.0),
            pct(&r, &|s| s.yards >= 40.0),
        );
    }

    // The rush.
    println!(
        "\nrush     five or more {:.1}% of dropbacks [25-30]   best rusher doubled {:.0}%   pressure {:.1}%",
        pct(&passes, &|s| s.rushers >= 5),
        pct(&passes, &|s| s.doubled),
        pct(&passes, &|s| s.pressured),
    );
    for (name, lo, hi) in [("up to 4", 0, 4), ("5", 5, 5), ("6 or more", 6, 9)] {
        let of: Vec<&Snap> = passes
            .iter()
            .copied()
            .filter(|s| (lo..=hi).contains(&s.rushers))
            .collect();
        println!(
            "  {name:<10} net {:.2} a dropback  sack {:.1}%  time to throw {:.2}",
            mean(&of, &|s| s.yards),
            pct(&of, &|s| s.sack),
            mean(
                &of.iter().copied().filter(|s| s.thrown).collect::<Vec<_>>(),
                &|s| s.throw
            ),
        );
    }
    let mut sacks = [0u32; 11];
    let mut rushers: Vec<(&str, u8, u32, u32, u32, u32)> = Vec::new();
    for r in &runs {
        for p in &r.players {
            let Some(l) = r.season.get(&p.id) else {
                continue;
            };
            sacks[p.position as usize] += l.sacks;
            if p.position == Position::Dl {
                let label = p.position_label();
                rushers.push((
                    label,
                    p.ovr(),
                    l.pass_rushes,
                    l.doubled,
                    l.rush_wins,
                    l.sacks,
                ));
            }
        }
    }
    let total: u32 = sacks.iter().sum();
    println!(
        "  sacks by DL {:.0}%  LB {:.0}%  CB and S {:.0}%   [NFL ~75 / 18 / 7]",
        100.0 * sacks[Position::Dl as usize] as f32 / total as f32,
        100.0 * sacks[Position::Lb as usize] as f32 / total as f32,
        100.0 * (sacks[Position::Cb as usize] + sacks[Position::S as usize]) as f32 / total as f32,
    );
    type Rusher = (&'static str, u8, u32, u32, u32, u32);
    for label in ["DE", "DT"] {
        for (lo, hi) in [(0, 59), (60, 69), (70, 79), (80, 99)] {
            let sum = |f: fn(&Rusher) -> u32| -> f32 {
                rushers
                    .iter()
                    .filter(|x| x.0 == label && (lo..=hi).contains(&x.1))
                    .map(f)
                    .sum::<u32>() as f32
            };
            let n = sum(|x| x.2).max(1.0);
            println!(
                "  {label} OVR {lo:>2}-{hi}  doubled {:>4.1}%  wins {:>4.1}%  sacks {:.2}%",
                100.0 * sum(|x| x.3) / n,
                100.0 * sum(|x| x.4) / n,
                100.0 * sum(|x| x.5) / n,
            );
        }
    }

    // Quarterbacks on the ground.
    let ran = |s: &Snap| s.scramble && !s.thrown && !s.throwaway && !s.sack;
    let ran_with: Vec<&Snap> = passes.iter().copied().filter(|s| ran(s)).collect();
    println!(
        "\nQB       scrambles {:.1}% of dropbacks [4-5] for {:.1} yards each   leaves to run at all {:.1}%",
        pct(&passes, &ran),
        mean(&ran_with, &|s| s.yards),
        pct(&passes, &|s| s.scramble),
    );
    let mut quick = vec![(0u32, 0.0f32, 0u32, 0u32, 0.0f32, 0u32); 4];
    for r in &runs {
        for p in r.players.iter().filter(|p| p.position == Position::Qb) {
            let Some(l) = r.season.get(&p.id).filter(|l| l.pass_attempts > 150) else {
                continue;
            };
            let run = sim::calling::runner(&p.profile(&[0.0; league::ratings::ATTRS]));
            let t = match run {
                x if x < 0.25 => 0,
                x if x < 0.5 => 1,
                x if x < 0.75 => 2,
                _ => 3,
            };
            let q = &mut quick[t];
            q.0 += 1;
            q.1 += l.games as f32;
            q.2 += l.scrambles;
            q.3 += l.rushes - l.scrambles;
            q.4 += l.rush_yards;
            q.5 += l.pass_attempts + l.sacked + l.scrambles;
        }
    }
    for ((name, want), q) in [
        ("pocket", "[2-3%, 0-1, <150]"),
        ("some legs", "[4-5%, 1-2, 200-300]"),
        ("runner", ""),
        ("mobile", "[8-12%, 4-7, 600-900]"),
    ]
    .iter()
    .zip(&quick)
    {
        println!(
            "  {name:<10}{:>4} QBs  scramble {:.1}%  designed (and sneaks, kneels) {:.1} a game  {:.0} yards a season  {want}",
            q.0,
            100.0 * q.2 as f32 / q.5.max(1) as f32,
            q.3 as f32 / q.1.max(1.0),
            q.4 / q.1.max(1.0) * 17.0,
        );
    }

    println!("\nseason leaders (median, max)");
    type Get = fn(&sim::player_stats::PlayerLine) -> f32;
    let leaders: [(&str, Get, Option<Position>); 10] = [
        ("sacks [17-23]", |l| l.sacks as f32, None),
        (
            "tackles for loss [20-28]",
            |l| l.tackles_for_loss as f32,
            None,
        ),
        ("sacked [50-65]", |l| l.sacked as f32, None),
        ("rushing yards [1700-2000]", |l| l.rush_yards, None),
        (
            "QB rushing yards [700-1000]",
            |l| l.rush_yards,
            Some(Position::Qb),
        ),
        ("carries [300-370]", |l| l.rushes as f32, None),
        ("receiving yards [1600-1900]", |l| l.receiving_yards, None),
        ("passing yards [4600-5000]", |l| l.pass_yards, None),
        ("tackles [160-170]", |l| l.tackles as f32, None),
        ("LB sacks", |l| l.sacks as f32, Some(Position::Lb)),
    ];
    for (name, get, only) in leaders {
        let mut top: Vec<f32> = runs
            .iter()
            .map(|r| {
                r.season
                    .values()
                    .filter(|l| only.is_none_or(|p| l.position == Some(p)))
                    .map(get)
                    .fold(0.0, f32::max)
            })
            .collect();
        top.sort_by(f32::total_cmp);
        println!(
            "  {name:<28}{:>7.0}{:>7.0}",
            top[top.len() / 2],
            top[top.len() - 1]
        );
    }
    let thousand = runs
        .iter()
        .flat_map(|r| r.season.values())
        .filter(|l| l.rush_yards >= 1000.0)
        .count() as f32;
    println!(
        "  1,000-yard rushers a season {:.0} [12-16]",
        thousand / n as f32
    );

    let best: Vec<_> = runs
        .iter()
        .flat_map(|r| r.plays.iter().take(league::season::SEASON_PLAYS))
        .collect();
    let of = |f: &dyn Fn(&sim::game::PlayRecord) -> bool| {
        100.0 * best.iter().filter(|p| f(&p.play.record)).count() as f32 / best.len().max(1) as f32
    };
    println!(
        "\nseason's best plays  touchdowns {:.0}%  passes {:.0}%  runs {:.0}%  returns {:.0}%  takeaways {:.0}%",
        of(&|r| r.score != r.before),
        of(&|r| r.kind == PlayKind::Pass && !r.turnover),
        of(&|r| r.kind == PlayKind::Run && !r.turnover),
        of(&|r| !matches!(r.kind, PlayKind::Pass | PlayKind::Run)),
        of(&|r| r.turnover),
    );
    ExitCode::SUCCESS
}

/// How the playbook's concepts do in league play, and what the highlights
/// are made of.
fn concepts(n: u64, seed: u64) -> ExitCode {
    let runs = finished_runs(n, seed, &LeagueConfig::standard());
    let snaps: Vec<Snap> = runs
        .iter()
        .flat_map(|r| &r.results)
        .flat_map(|g| analytics::unpack(&g.snaps))
        .collect();
    // Saved plays by concept: the weeks' and the season's ten.
    let mut best: std::collections::BTreeMap<String, u32> = Default::default();
    let mut season = best.clone();
    let mut total = [0u32; 2];
    for r in &runs {
        for (k, p) in r.plays.iter().enumerate() {
            let name = p.play.record.play.clone();
            let name = name
                .trim_end_matches(" Left")
                .trim_end_matches(" Right")
                .to_string();
            if k < league::season::SEASON_PLAYS {
                *season.entry(name.clone()).or_default() += 1;
                total[1] += 1;
            }
            *best.entry(name).or_default() += 1;
            total[0] += 1;
        }
    }
    println!(
        "{} runs, {} snaps; {} of the weeks' and {} of the seasons' best plays",
        runs.len(),
        snaps.len(),
        total[0],
        total[1]
    );
    let names: Vec<(bool, usize, &str)> = PASS_CONCEPTS
        .iter()
        .enumerate()
        .map(|(i, c)| (true, i, c.name))
        .chain(
            RUN_CONCEPTS
                .iter()
                .enumerate()
                .map(|(i, c)| (false, i, c.name)),
        )
        .collect();
    if let Ok(which) = std::env::var("CONCEPT") {
        for (k, c) in Coverage::ALL.iter().enumerate() {
            let of: Vec<&Snap> = snaps
                .iter()
                .filter(|s| {
                    s.pass
                        && PASS_CONCEPTS[usize::from(s.concept)].name.contains(&which)
                        && usize::from(s.coverage) == k
                })
                .collect();
            let n = of.len().max(1) as f32;
            println!(
                "{:<12} {:>5} avg {:>5.2} 40+ {:>5.2}% sack {:>5.1}% deep wide throws {:>5.1}% comp {:>5.1}%",
                c.label(),
                of.len(),
                of.iter().map(|s| s.yards).sum::<f32>() / n,
                100.0 * of.iter().filter(|s| s.yards >= 40.0).count() as f32 / n,
                100.0 * of.iter().filter(|s| s.sack).count() as f32 / n,
                100.0 * of.iter().filter(|s| s.thrown && s.before > 12.0).count() as f32 / n,
                100.0
                    * of.iter()
                        .filter(|s| s.thrown && s.before > 12.0 && s.complete)
                        .count() as f32
                    / of.iter()
                        .filter(|s| s.thrown && s.before > 12.0)
                        .count()
                        .max(1) as f32,
            );
        }
    }
    println!(
        "{:<18}{:>7}{:>7}{:>7}{:>7}{:>7}{:>7}{:>7}{:>7}{:>7}{:>7}{:>7}{:>7}",
        "",
        "calls",
        "avg",
        "median",
        "succ%",
        "20+%",
        "40+%",
        "TD%",
        "sack%",
        "INT%",
        "TTT",
        "best",
        "season"
    );
    for (pass, i, name) in names {
        let of: Vec<&Snap> = snaps
            .iter()
            .filter(|s| s.pass == pass && usize::from(s.concept) == i)
            .collect();
        let n = of.len().max(1) as f32;
        let mut yards: Vec<f32> = of.iter().map(|s| s.yards).collect();
        yards.sort_by(f32::total_cmp);
        let pct = |f: &dyn Fn(&Snap) -> bool| 100.0 * of.iter().filter(|s| f(s)).count() as f32 / n;
        let thrown: Vec<f32> = of
            .iter()
            .filter(|s| s.throw > 0.0)
            .map(|s| s.throw)
            .collect();
        println!(
            "{name:<18}{:>7}{:>7.2}{:>7.1}{:>7.1}{:>7.1}{:>7.2}{:>7.1}{:>7.1}{:>7.1}{:>7.2}{:>7}{:>7}",
            of.len(),
            yards.iter().sum::<f32>() / n,
            yards.get(yards.len() / 2).copied().unwrap_or(0.0),
            pct(&|s| s.success),
            pct(&|s| s.yards >= 20.0),
            pct(&|s| s.yards >= 40.0),
            pct(&|s| s.touchdown),
            pct(&|s| s.sack),
            pct(&|s| s.interception),
            thrown.iter().sum::<f32>() / thrown.len().max(1) as f32,
            best.get(name).copied().unwrap_or(0),
            season.get(name).copied().unwrap_or(0),
        );
    }
    ExitCode::SUCCESS
}
