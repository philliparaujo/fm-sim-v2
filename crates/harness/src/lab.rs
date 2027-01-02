//! One-on-one matchups in the lab: every player average except the ones
//! being tested, at each of `TIERS`.

use std::process::ExitCode;

use league::ratings::{self, ATTRS, Attr, Body, Style};
use sim::ep;
use sim::events::{EventKind, Outcome};
use sim::kicking::{KickKind, KickOutcome, fg_chance};
use sim::personnel::{DefPackage, OffPersonnel, Role, Squad};
use sim::play::{Phase, Play, PlaySetup};
use sim::playbook::{
    Coverage, DefenseCall, OffenseCall, OffensePlay, PASS_CONCEPTS, PassTrick, QbWatch,
};
use sim::player_stats::PlayerLine;
use sim::players::Position;
use sim::rng::Pcg32;
use sim::skills::Profile;
use sim::units::{DT, ENDZONE_DEPTH, FIELD_WIDTH, yard_line_to_x};

/// (name, OVR).
const TIERS: [(&str, f32); 4] = [
    ("poor", 55.0),
    ("average", 66.0),
    ("great", 80.0),
    ("elite", 93.0),
];
const AVERAGE: f32 = 66.0;

/// A typical player at a position whose OVR is `ovr`.
pub fn man(id: u32, position: Position, style: Option<Style>, ovr: f32) -> Profile {
    let (height, weight) = ratings::body_mean(position, style);
    let body = Body {
        position,
        style,
        height,
        weight,
    };
    let (mut lo, mut hi) = (-5.0f32, 5.0f32);
    for _ in 0..24 {
        let q = (lo + hi) / 2.0;
        let r = ratings::from_quality(position, style, q, &[0.0; ATTRS]);
        if ratings::ovr_exact(&body, &r) < ovr {
            lo = q;
        } else {
            hi = q;
        }
    }
    let r = ratings::from_quality(position, style, lo, &[0.0; ATTRS]);
    ratings::profile(id, &body, &r, &[])
}

/// An average team, with `ovr(position, depth)` for the players it names.
pub fn squad(ovr: impl Fn(Position, usize) -> Option<f32>) -> Squad {
    use Position::*;
    use Style::*;
    let (t, g, c) = (Some(Tackle), Some(Guard), Some(Center));
    let (e, i) = (Some(Edge), Some(Interior));
    let depth: [(Position, Vec<Option<Style>>); 11] = [
        (Qb, vec![None; 1]),
        (Rb, vec![None; 2]),
        (Wr, vec![None; 4]),
        (Te, vec![None; 3]),
        (Ol, vec![t, g, c, g, t]),
        (Dl, vec![e, i, i, e, i]),
        (Lb, vec![None; 3]),
        (Cb, vec![None; 4]),
        (S, vec![None; 2]),
        (K, vec![None; 1]),
        (P, vec![None; 1]),
    ];
    let mut players = Vec::new();
    for (position, styles) in depth {
        for (k, style) in styles.into_iter().enumerate() {
            let id = players.len() as u32 + 1;
            let o = ovr(position, k).unwrap_or(AVERAGE);
            players.push((position, man(id, position, style, o)));
        }
    }
    Squad {
        players,
        returner: None,
        returner2: None,
        fullback: None,
    }
}

/// A random dropback (no trick) between the 20s in a coverage `want` takes.
fn dropback(seed: u64, k: u64, off: &Squad, def: &Squad, want: impl Fn(Coverage) -> bool) -> Play {
    let mut rng = Pcg32::derive(seed, k);
    let offense = loop {
        let c = OffenseCall::uniform(&mut rng);
        if let OffensePlay::Pass { concept } = c.play
            && PASS_CONCEPTS[concept].trick == PassTrick::None
        {
            break c;
        }
    };
    let defense = loop {
        let c = DefenseCall::uniform(offense.formation().personnel, &mut rng);
        if want(c.coverage) {
            break c;
        }
    };
    let los = yard_line_to_x(rng.range(20.0, 75.0));
    let setup = PlaySetup::new(los, FIELD_WIDTH / 2.0, offense, defense, off, def);
    Play::new(setup, rng)
}

fn each<R: Send>(n: u64, f: impl Fn(u64) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()) as u64;
    let f = &f;
    std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|t| s.spawn(move || (t..n).step_by(threads as usize).map(f).collect::<Vec<_>>()))
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect()
    })
}

fn pct(n: usize, d: usize) -> f32 {
    100.0 * n as f32 / d.max(1) as f32
}

/// `rush [n] [seed]`: one lineman at each tier among average players:
/// how often he's doubled, and his wins (in 2.5 s), pressures and sacks
/// per rush, alone and doubled, beside an average teammate's.
pub fn rush(n: u64, seed: u64) -> ExitCode {
    /// (doubled, won, pressured, sacked).
    type Rush = (bool, bool, bool, bool);
    for (title, role, slot, mate) in [
        ("an end", Role::DeL, 0, Role::DeR),
        ("a tackle", Role::DtL, 1, Role::DtR),
    ] {
        println!(
            "{title:<10}      doubled |  alone: win%  press%  sack% | doubled: win%  press%  sack% |  all: win%  press%  sack% | other side's all"
        );
        for (name, ovr) in TIERS {
            let off = squad(|_, _| None);
            let def = squad(|p, k| (p == Position::Dl && k == slot).then_some(ovr));
            let plays: Vec<[Option<Rush>; 2]> = each(n, |k| {
                let mut p = dropback(seed, k, &off, &def, |_| true);
                p.run();
                [role, mate].map(|r| {
                    let d = (11..22).find(|&d| p.roles[d] == r)?;
                    p.rushed(d).then(|| {
                        let by = |f: &dyn Fn(&EventKind) -> bool| p.events.iter().any(|e| f(&e.kind));
                        (
                            p.was_doubled(d),
                            p.events.iter().any(|e| {
                                e.tick as f32 * DT <= 2.5 && matches!(e.kind, EventKind::BeatBlock { rusher, .. } if usize::from(rusher) == d)
                            }),
                            by(&|e| matches!(e, EventKind::Pressure { by } if usize::from(*by) == d)),
                            by(&|e| matches!(e, EventKind::Sack { by, .. } if usize::from(*by) == d)),
                        )
                    })
                })
            });
            let line = |rows: &[Rush]| {
                let c = |f: &dyn Fn(&Rush) -> bool| {
                    pct(rows.iter().filter(|r| f(r)).count(), rows.len())
                };
                format!(
                    "{:5.1} {:7.1} {:6.2}",
                    c(&|r| r.1),
                    c(&|r| r.2),
                    c(&|r| r.3)
                )
            };
            let his: Vec<Rush> = plays.iter().filter_map(|p| p[0]).collect();
            let other: Vec<Rush> = plays.iter().filter_map(|p| p[1]).collect();
            let (two, one): (Vec<Rush>, Vec<Rush>) = his.iter().partition(|r| r.0);
            println!(
                "  {name:<9} {ovr:3.0} {:6.1}% |        {} |          {} |      {} | {} ({:.0}% doubled)",
                pct(two.len(), his.len()),
                line(&one),
                line(&two),
                line(&his),
                line(&other),
                pct(other.iter().filter(|r| r.0).count(), other.len())
            );
        }
    }
    ExitCode::SUCCESS
}

/// `cover [n] [seed]`: every receiver at one tier against every corner (and
/// safety) at another: in man, how far the man in coverage is from his
/// receiver 2, 3 and 5 seconds in (with the passer still holding it), and
/// throws to receivers, in man and in zone.
pub fn cover(n: u64, seed: u64) -> ExitCode {
    #[derive(Default, Clone)]
    struct Cell {
        gap: [(f32, u32); 3],
        /// (thrown, caught, picked, yards).
        throws: (u32, u32, u32, f32),
    }
    for zone in [false, true] {
        println!(
            "{} (yards to his man at 2, 3 and 5 s | comp%  yds/target  INT%  share of dropbacks thrown to a receiver)",
            if zone { "ZONE" } else { "MAN" }
        );
        for (off_name, a) in TIERS {
            for (def_name, b) in TIERS {
                let off = squad(|p, _| (p == Position::Wr).then_some(a));
                let def = squad(|p, _| matches!(p, Position::Cb | Position::S).then_some(b));
                let cells = each(n, |k| {
                    let mut c = Cell::default();
                    let mut p = dropback(seed, k, &off, &def, |x| x.is_man() != zone);
                    let man = p.diagram.man.clone();
                    let mut target = None;
                    let mut seen = 0;
                    while p.result.is_none() {
                        p.step();
                        let t = p.tick as f32 * DT;
                        for (i, at) in [2.0f32, 3.0, 5.0].into_iter().enumerate() {
                            if (t - at).abs() < DT * 0.5 && p.phase == Phase::Backfield {
                                for &[d, r] in &man {
                                    let (d, r) = (usize::from(d), usize::from(r));
                                    if p.players.position[r] == Position::Wr
                                        && p.players.position[d] == Position::Cb
                                    {
                                        c.gap[i].0 += p.players.pos[d].distance(p.players.pos[r]);
                                        c.gap[i].1 += 1;
                                    }
                                }
                            }
                        }
                        for e in &p.events[seen..] {
                            if let EventKind::Throw { target: t, .. } = e.kind {
                                target = Some(usize::from(t));
                            }
                        }
                        seen = p.events.len();
                    }
                    if let Some(t) = target
                        && p.players.position[t] == Position::Wr
                    {
                        let r = p.result.as_ref().expect("over");
                        c.throws.0 += 1;
                        c.throws.1 += u32::from(r.is_completion());
                        c.throws.2 += u32::from(r.outcome == Outcome::Interception);
                        c.throws.3 += if r.is_completion() { r.yards } else { 0.0 };
                    }
                    c
                });
                let gap = |i: usize| {
                    let (s, m) = cells
                        .iter()
                        .fold((0.0, 0), |x, c| (x.0 + c.gap[i].0, x.1 + c.gap[i].1));
                    s / m.max(1) as f32
                };
                let t = cells.iter().fold((0, 0, 0, 0.0), |x, c| {
                    let y = c.throws;
                    (x.0 + y.0, x.1 + y.1, x.2 + y.2, x.3 + y.3)
                });
                println!(
                    "  {off_name:>7} WR v {def_name:<7} DB  {:.2} {:.2} {:.2} | {:5.1} {:6.2} {:5.1} {:5.1}%",
                    gap(0),
                    gap(1),
                    gap(2),
                    pct(t.1 as usize, t.0 as usize),
                    t.3 / t.0.max(1) as f32,
                    pct(t.2 as usize, t.0 as usize),
                    pct(t.0 as usize, cells.len())
                );
            }
        }
    }
    ExitCode::SUCCESS
}

/// `fronts [n] [seed]`: the same plays and coverages against each defensive
/// package, every player average: what runs gain (and how many succeed or
/// are stuffed) and dropbacks net, by the offense's personnel. `n` of each.
pub fn fronts(n: u64, seed: u64) -> ExitCode {
    use DefPackage::*;
    use OffPersonnel::*;
    let team = squad(|_, _| None);
    println!("yards a carry, success, stuffed | net yards a dropback, success, completions");
    for groups in [&[P10, P11][..], &[P12], &[P13, P21]] {
        for package in [Dime, Nickel, Odd, Base, FiveTwo] {
            let line = [false, true].map(|pass| {
                let plays = each(n, |k| {
                    let mut rng = Pcg32::derive(seed, 2 * k + u64::from(pass));
                    let offense = loop {
                        let c = OffenseCall::uniform(&mut rng);
                        let plain = match c.play {
                            OffensePlay::Pass { concept } => {
                                pass && PASS_CONCEPTS[concept].trick == PassTrick::None
                            }
                            OffensePlay::Run { .. } => !pass,
                            _ => false,
                        };
                        if plain && groups.contains(&c.formation().personnel) {
                            break c;
                        }
                    };
                    let coverage = DefenseCall::uniform(P11, &mut rng).coverage;
                    let defense = DefenseCall {
                        package,
                        coverage,
                        watch: QbWatch::None,
                    };
                    let los = yard_line_to_x(rng.range(20.0, 75.0));
                    let middle = FIELD_WIDTH / 2.0;
                    let setup = PlaySetup::new(los, middle, offense, defense, &team, &team);
                    let mut p = Play::new(setup, rng);
                    while p.result.is_none() {
                        p.step();
                    }
                    let r = p.result.as_ref().expect("over");
                    (r.yards, r.is_completion())
                });
                let m = plays.len();
                let share =
                    |f: &dyn Fn(f32) -> bool| pct(plays.iter().filter(|p| f(p.0)).count(), m);
                (
                    plays.iter().map(|p| p.0).sum::<f32>() / m as f32,
                    share(&|y| y >= 4.0),
                    share(&|y| y < 0.5),
                    pct(plays.iter().filter(|p| p.1).count(), m),
                )
            });
            let who: Vec<_> = groups.iter().map(|g| g.label()).collect();
            let [r, p] = line;
            println!(
                "  {:<6} v {:<13} {:5.2} {:5.1}% {:5.1}% | {:5.2} {:5.1}% {:5.1}%",
                who.join("/"),
                package.label(),
                r.0,
                r.1,
                r.2,
                p.0,
                p.1,
                p.3
            );
        }
    }
    ExitCode::SUCCESS
}

/// `late [n] [seed]`: how long the passer has the ball over `n` leagues'
/// regular seasons (week-one rosters, Smart calls), what dropbacks do by
/// how long he held it, how long plays last, and his scrambles: how many,
/// which way, and who meets him.
pub fn late(n: u64, seed: u64) -> ExitCode {
    #[derive(Clone, Copy)]
    struct Drop {
        held: f32,
        length: f32,
        thrown: bool,
        caught: bool,
        picked: bool,
        sack: bool,
        ran: bool,
        away: bool,
        yards: f32,
        outside: bool,
        /// A scramble: past a tackle when he crossed (or was stopped), met
        /// first by a lineman, and by one who was blocked when he left.
        wide: bool,
        lineman: bool,
        blocked: bool,
        slid: bool,
    }
    let all: Vec<Drop> = each(n, |i| {
        let mut run = league::Run::new(seed.wrapping_add(i), None);
        run.auto_draft();
        let mut out = Vec::new();
        for (k, g) in run.schedule.games.iter().enumerate() {
            let (squads, config) = run.matchup(g.home, g.away, false);
            let key = seed
                .wrapping_add(i)
                .wrapping_mul(1_000)
                .wrapping_add(k as u64);
            let mut game = sim::game::Game::new(key, squads, config);
            while !game.over {
                let Some(mut p) = game.next_play() else {
                    if let Some(d) = game.decision().cloned() {
                        game.answer(sim::game::recommended(&d));
                    }
                    continue;
                };
                if !p.is_pass() || p.setup.kick.is_some() {
                    p.run();
                    game.finish_play(&p);
                    continue;
                }
                let qb = p.passer();
                let (mut held, mut outside) = (0.0f32, false);
                let mut left: Option<Vec<usize>> = None;
                let mut met = None;
                let mut seen = 0;
                let mut wide = false;
                while p.result.is_none() {
                    let blocked: Vec<usize> = (11..22).filter(|&d| p.is_blocked(d)).collect();
                    p.step();
                    let at = p.players.pos[qb];
                    let across = (at.y - p.setup.ball_y).abs();
                    if matches!(p.phase, Phase::Backfield | Phase::Snap { .. }) {
                        held = p.tick as f32 * DT;
                        outside |= across > 4.5;
                        wide = across > 4.0;
                    }
                    for e in &p.events[seen..] {
                        match e.kind {
                            EventKind::Scramble { passer } if usize::from(passer) == qb => {
                                left.get_or_insert(blocked.clone());
                            }
                            EventKind::Duel {
                                carrier: c,
                                defender: d,
                                ..
                            }
                            | EventKind::Tackle {
                                carrier: c,
                                tackler: d,
                            }
                            | EventKind::Sack { passer: c, by: d }
                                if usize::from(c) == qb && left.is_some() =>
                            {
                                met.get_or_insert(usize::from(d));
                            }
                            _ => {}
                        }
                    }
                    seen = p.events.len();
                }
                let r = p.result.clone().expect("over");
                let line = met.filter(|&d| p.players.position[d] == Position::Dl);
                out.push(Drop {
                    held,
                    length: r.ticks as f32 * DT,
                    thrown: r.is_attempt() && !r.throwaway,
                    caught: r.is_completion(),
                    picked: r.outcome == Outcome::Interception,
                    sack: r.outcome == Outcome::Sack,
                    ran: left.is_some() && !r.is_attempt(),
                    away: r.throwaway,
                    yards: r.yards,
                    slid: p
                        .events
                        .iter()
                        .any(|e| matches!(e.kind, EventKind::Slide { .. })),
                    outside,
                    wide,
                    lineman: line.is_some(),
                    blocked: line.is_some_and(|d| left.as_ref().is_some_and(|b| b.contains(&d))),
                });
                game.finish_play(&p);
            }
        }
        out
    })
    .into_iter()
    .flatten()
    .collect();
    let share =
        |of: &[Drop], f: &dyn Fn(&Drop) -> bool| pct(of.iter().filter(|d| f(d)).count(), of.len());
    let mean = |of: &[Drop], f: &dyn Fn(&Drop) -> f32| {
        of.iter().map(f).sum::<f32>() / of.len().max(1) as f32
    };
    println!(
        "{} dropbacks. Held over 4 s {:.1}%, 5 s {:.1}%, 6 s {:.1}%, 8 s {:.1}% (NFL, roughly: 4 s 12%, 5 s 4-5%, 6 s 2%)",
        all.len(),
        share(&all, &|d| d.held > 4.0),
        share(&all, &|d| d.held > 5.0),
        share(&all, &|d| d.held > 6.0),
        share(&all, &|d| d.held > 8.0)
    );
    println!(
        "pass plays last {:.1} s; over 6 s {:.0}%, 8 s {:.0}%, 10 s {:.1}%",
        mean(&all, &|d| d.length),
        share(&all, &|d| d.length > 6.0),
        share(&all, &|d| d.length > 8.0),
        share(&all, &|d| d.length > 10.0)
    );
    println!(
        "held (s)     share  yd/dropback  thrown  comp%  yd/throw   INT%  sack%  ran%  away%  left the pocket"
    );
    for (a, b) in [
        (0.0, 2.0),
        (2.0, 3.0),
        (3.0, 4.0),
        (4.0, 5.0),
        (5.0, 6.0),
        (6.0, 99.0),
    ] {
        let g: Vec<Drop> = all
            .iter()
            .copied()
            .filter(|d| d.held > a && d.held <= b)
            .collect();
        let t: Vec<Drop> = g.iter().copied().filter(|d| d.thrown).collect();
        println!(
            "{a:3.0} to {b:<3.0}   {:5.1}%  {:10.2}  {:5.0}%  {:5.1}  {:8.2}  {:5.1}  {:5.1}  {:4.1}  {:5.1}  {:5.0}%",
            pct(g.len(), all.len()),
            mean(&g, &|d| d.yards),
            share(&g, &|d| d.thrown),
            share(&t, &|d| d.caught),
            mean(&t, &|d| if d.caught { d.yards } else { 0.0 }),
            share(&t, &|d| d.picked),
            share(&g, &|d| d.sack),
            share(&g, &|d| d.ran),
            share(&g, &|d| d.away),
            share(&g, &|d| d.outside)
        );
    }
    let ran: Vec<Drop> = all.iter().copied().filter(|d| d.ran).collect();
    println!(
        "scrambles {:.1}% of dropbacks (NFL 4-5): {:.1} yards, {:.0}% for nothing or less, {:.0}% sacks, {:.0}% outside the tackles; met first by a lineman {:.0}%, one who was blocked {:.0}%; ends in a slide {:.0}%",
        pct(ran.len(), all.len()),
        mean(&ran, &|d| d.yards),
        share(&ran, &|d| d.yards <= 0.0),
        share(&ran, &|d| d.sack),
        share(&ran, &|d| d.wide),
        share(&ran, &|d| d.lineman),
        share(&ran, &|d| d.blocked),
        share(&ran, &|d| d.slid)
    );
    ExitCode::SUCCESS
}

/// An average team whose passer has these ratings on top of an average one's.
fn with_passer(change: &[(Attr, f32)]) -> Squad {
    let mut s = squad(|_, _| None);
    let (height, weight) = ratings::body_mean(Position::Qb, None);
    let body = Body {
        position: Position::Qb,
        style: None,
        height,
        weight,
    };
    let mut r = ratings::mean(Position::Qb, None);
    for &(a, x) in change {
        r[a as usize] = (r[a as usize] + x).clamp(0.0, 1.0);
    }
    s.players[0].1 = ratings::profile(1, &body, &r, &[]);
    s
}

/// What a dropback was worth, in yards: an interception is 45 lost, a
/// touchdown 20 more.
fn worth(p: &Play) -> f32 {
    let r = p.result.as_ref().expect("over");
    r.yards
        + match r.outcome {
            Outcome::Interception | Outcome::FumbleLost => -45.0,
            Outcome::Touchdown => 20.0,
            _ => 0.0,
        }
}

/// `legs [n] [seed]`: a pocket passer and a mobile one against no watch, a
/// contain rush and a spy: what a dropback is worth and what he runs for;
/// and which way a mobile one leaves by his ESC.
pub fn legs(n: u64, seed: u64) -> ExitCode {
    use Attr::*;
    let def = squad(|_, _| None);
    let mobile = [(Spd, 0.3), (Acc, 0.3), (Agi, 0.2), (Elu, 0.3), (Scr, 0.35)];
    let line = |name: &str, off: &Squad, watch: QbWatch| {
        let rows = each(n, |k| {
            let mut p = dropback(seed, k, off, &def, |_| true);
            let mut setup = p.setup;
            setup.defense.watch = watch;
            p = Play::new(setup, Pcg32::derive(seed + 1, k));
            p.run();
            let r = p.result.clone().expect("over");
            let ran = r.scramble && !r.is_attempt();
            let across = (p.players.pos[p.passer()].y - p.setup.ball_y).abs();
            (
                worth(&p),
                ran,
                r.yards,
                r.outcome == Outcome::Sack,
                across > 5.0,
            )
        });
        let ran: Vec<_> = rows.iter().filter(|r| r.1 && !r.3).collect();
        println!(
            "  {name:<26} worth {:5.2}  sack {:4.1}%  runs {:4.1}% for {:4.1}  ({:.0}% outside)",
            rows.iter().map(|r| r.0).sum::<f32>() / rows.len() as f32,
            pct(rows.iter().filter(|r| r.3).count(), rows.len()),
            pct(ran.len(), rows.len()),
            ran.iter().map(|r| r.2).sum::<f32>() / ran.len().max(1) as f32,
            pct(ran.iter().filter(|r| r.4).count(), ran.len())
        );
    };
    for (who, change) in [("pocket", &[(Scr, -0.2f32)][..]), ("mobile", &mobile[..])] {
        for (w, watch) in [
            ("no watch", QbWatch::None),
            ("contain", QbWatch::Contain),
            ("spy", QbWatch::Spy),
        ] {
            line(&format!("{who}, {w}"), &with_passer(change), watch);
        }
    }
    for esc in [-0.4, 0.0, 0.4] {
        let mut c = mobile.to_vec();
        c.push((Esc, esc));
        line(
            &format!("mobile, ESC {:.0}", 50.0 + 100.0 * esc),
            &with_passer(&c),
            QbWatch::None,
        );
    }
    ExitCode::SUCCESS
}

/// `passer [n] [seed]`: what one generation σ more of each rating adds to a
/// passer's dropbacks, in points a game (36 dropbacks, 13 yards a point).
pub fn passer(n: u64, seed: u64) -> ExitCode {
    use Attr::*;
    let def = squad(|_, _| None);
    let value = |change: &[(Attr, f32)]| {
        let off = with_passer(change);
        let v = each(n, |k| {
            let mut p = dropback(seed, k, &off, &def, |_| true);
            p.run();
            worth(&p)
        });
        v.iter().sum::<f32>() / v.len() as f32
    };
    for a in [
        Tha, Thp, Dac, Tch, Pro, Ant, Qkr, Pkt, Bld, Cmp, Tup, Tor, Imp, Spd, Acc, Agi, Gun, Ppt,
        Scr,
    ] {
        // Two σ up against two down: a quarter of the difference is one.
        let d = 2.0 * a.spread();
        let per = (value(&[(a, d)]) - value(&[(a, -d)])) / 4.0;
        println!("  {} {:<22} {:+.2}", a.abbr(), a.label(), per * 36.0 / 13.0);
    }
    ExitCode::SUCCESS
}

/// A typical player at `position` with these ratings on top of his own.
fn changed(position: Position, id: u32, change: &[(Attr, f32)]) -> Profile {
    let (height, weight) = ratings::body_mean(position, None);
    let body = Body {
        position,
        style: None,
        height,
        weight,
    };
    let mut r = ratings::mean(position, None);
    for &(a, x) in change {
        r[a as usize] = (r[a as usize] + x).clamp(0.0, 1.0);
    }
    ratings::profile(id, &body, &r, &[])
}

/// What the receiving team came out of a kick with, in expected points.
fn kick_worth(p: &Play) -> f32 {
    let r = p.result.as_ref().expect("over");
    let yard = (r.spot_x - ENDZONE_DEPTH).clamp(1.0, 99.0);
    match (r.outcome, r.kick.and_then(|k| k.next_yard)) {
        (Outcome::Touchdown, _) => 7.0,
        _ if r.defensive_td => -7.0,
        (Outcome::FumbleLost, _) => -ep::first_down(100.0 - yard),
        (_, Some(y)) => ep::first_down(y),
        _ => ep::first_down(yard),
    }
}

/// `kicks [n] [seed]`: what a σ of each rating that matters on a kick is
/// worth, in points a game: the punter's and the kicker's (a game's 4 punts
/// and 5 kickoffs, and its field goals), and the returner's.
pub fn kicks(n: u64, seed: u64) -> ExitCode {
    use Attr::*;
    const PUNTS: f32 = 4.0;
    const KICKOFFS: f32 = 5.0;
    const FIELD_GOALS: f32 = 1.9;
    let average = squad(|_, _| None);
    let played = |kind: KickKind, off: &Squad, def: &Squad| {
        each(n, |k| {
            let mut rng = Pcg32::derive(seed, k);
            // The kicking team's yard line, as the receiving team sees it.
            let yard = match kind {
                KickKind::Punt => rng.range(20.0, 58.0),
                _ => 35.0,
            };
            let offense = OffenseCall::uniform(&mut rng);
            let defense = DefenseCall::uniform(offense.formation().personnel, &mut rng);
            let setup = PlaySetup::kick(
                kind,
                yard_line_to_x(100.0 - yard),
                FIELD_WIDTH / 2.0,
                offense,
                defense,
                off,
                def,
            );
            let mut p = Play::new(setup, rng);
            p.run();
            let r = p.result.as_ref().expect("over");
            let back = r.kick.map_or(0.0, |k| k.return_yards);
            let ran = r.kick.is_some_and(|k| k.outcome == KickOutcome::Returned);
            let dropped = p
                .events
                .iter()
                .any(|e| e.kind.dropped(Some(kind)).is_some());
            let lost = dropped && r.outcome == Outcome::FumbleLost;
            (kick_worth(&p), ran, back, dropped, lost)
        })
    };
    let value = |kind: KickKind, off: &Squad, def: &Squad| {
        let v: Vec<f32> = played(kind, off, def).iter().map(|x| x.0).collect();
        v.iter().sum::<f32>() / v.len() as f32
    };
    let team = |position: Position, change: &[(Attr, f32)]| {
        let mut s = average.clone();
        for (at, p) in &mut s.players {
            if *at == position {
                *p = changed(position, p.id, change);
            }
        }
        s
    };
    let returner = |change: &[(Attr, f32)]| {
        let mut s = average.clone();
        s.returner = Some(changed(Position::Wr, 90, change));
        s.returner2 = Some(changed(Position::Wr, 91, change));
        s
    };
    let fgs = |change: &[(Attr, f32)]| {
        let k = changed(Position::K, 1, change).skills;
        // Tries from 22 to 57 yards, more of them in the middle.
        let tries: Vec<f32> = (0..36)
            .map(|i| 22.0 + i as f32)
            .flat_map(|d| vec![d; if (30.0..52.0).contains(&d) { 2 } else { 1 }])
            .collect();
        3.0 * tries.iter().map(|&d| fg_chance(&k, d)).sum::<f32>() / tries.len() as f32
    };
    type Points<'a> = &'a dyn Fn(&[(Attr, f32)]) -> f32;
    // Two σ up against two down.
    let per = |a: Attr, f: Points| {
        let d = 2.0 * a.spread();
        (f(&[(a, d)]) - f(&[(a, -d)])) / 4.0
    };
    for (who, x) in [("average", 0.0), ("BSC +2σ", 2.0), ("BSC -2σ", -2.0)] {
        for kind in [KickKind::Kickoff, KickKind::Punt] {
            let all = played(kind, &returner(&[(Bsc, x * Bsc.spread())]), &average);
            let ran: Vec<_> = all.iter().filter(|a| a.1 || a.4).collect();
            let share = |f: &dyn Fn(f32, bool, bool) -> bool| {
                pct(ran.iter().filter(|a| f(a.2, a.3, a.4)).count(), ran.len())
            };
            println!(
                "{who:>8} {:<8} run back {:4.1}%  {:4.1} yds  40+ {:.1}%  fumbled {:.1}%  lost {:.1}%  EP {:+.2}",
                kind.label(),
                pct(ran.len(), all.len()),
                ran.iter().map(|a| a.2).sum::<f32>() / ran.len().max(1) as f32,
                share(&|y, _, _| y >= 40.0),
                share(&|_, d, _| d),
                share(&|_, _, l| l),
                all.iter().map(|a| a.0).sum::<f32>() / all.len() as f32,
            );
        }
    }
    println!("punter (punts only)");
    for a in [Kpw, Kac, Hng, Pin] {
        let v = per(a, &|c| {
            -value(KickKind::Punt, &average, &team(Position::P, c))
        });
        println!("  {} {:<22} {:+.3}", a.abbr(), a.label(), PUNTS * v);
    }
    println!("kicker (kickoffs, then field goals)");
    for a in [Kpw, Kac, Hng] {
        let v = per(a, &|c| {
            -value(KickKind::Kickoff, &average, &team(Position::K, c))
        });
        println!(
            "  {} {:<22} {:+.3}  {:+.3}",
            a.abbr(),
            a.label(),
            KICKOFFS * v,
            FIELD_GOALS * per(a, &fgs)
        );
    }
    println!("returner (kickoffs, then punts)");
    for a in [
        Spd, Acc, Agi, Jkm, Elu, Sfa, Trk, Str, Vis, Bsc, Fld, Cth, Rta,
    ] {
        let of = |kind: KickKind| per(a, &|c| value(kind, &returner(c), &average));
        println!(
            "  {} {:<22} {:+.3}  {:+.3}",
            a.abbr(),
            a.label(),
            KICKOFFS * of(KickKind::Kickoff),
            PUNTS * of(KickKind::Punt)
        );
    }
    ExitCode::SUCCESS
}

/// `awards [n] [seed] [teams]`: who wins the offensive awards over `n`
/// seasons, and how often a quarterback would be Offensive Player of the
/// Year at other weights (`stats::OPOY_PASSER`).
pub fn awards(n: u64, seed: u64, teams: u64) -> ExitCode {
    use league::config::LeagueConfig;
    use league::season::Run;
    use league::stats;
    let config = match LeagueConfig::custom(teams as usize, 9, None, None) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let runs = each(n, |k| {
        let mut run = Run::with_config(seed + k, None, config.clone());
        run.sim_to_end().expect("an all-CPU season finishes");
        run
    });
    let mut winners = std::collections::BTreeMap::<&str, [u32; 3]>::new();
    // The best other player's points over the best quarterback's.
    let mut ratios = Vec::new();
    let mut both = 0;
    for run in &runs {
        let a = run.awards.as_ref().expect("the season is over");
        let position = |id: u32| run.player(id).expect("a player").position;
        for (k, id) in [a.mvp, a.offensive_player].into_iter().enumerate() {
            winners
                .entry(position(id.expect("a winner")).label())
                .or_default()[k] += 1;
        }
        for &id in &a.offensive_runners_up {
            winners.entry(position(id).label()).or_default()[2] += 1;
        }
        both += u32::from(a.mvp == a.offensive_player);
        let best = |passer: bool| {
            run.season
                .values()
                .filter(|l| match position(l.id) {
                    Position::Qb => passer,
                    Position::Rb | Position::Wr | Position::Te => !passer,
                    _ => false,
                })
                .map(stats::offense_score)
                .fold(0.0, f32::max)
        };
        ratios.push(best(false) / best(true));
    }
    println!("{n} seasons of {teams} teams: MVP, OPOY, OPOY runners-up by position: {winners:?}");
    println!("the MVP won both {both} times");
    for w in (70..=100).step_by(3).map(|w| w as f32 / 100.0) {
        let passers = ratios.iter().filter(|&&r| r < w).count();
        println!(
            "  a passer's points x {w:.2}: a passer wins {:.0}%",
            100.0 * passers as f32 / ratios.len() as f32
        );
    }
    ExitCode::SUCCESS
}

/// `corners [n] [seed]`: over `n` leagues' regular seasons, what starting
/// corners and safeties gave up in coverage by their OVR, and how each
/// ranks in defensive points.
pub fn corners(n: u64, seed: u64) -> ExitCode {
    use league::season::Run;
    use league::stats;
    let runs = each(n, |k| {
        let mut run = Run::new(seed + k, None);
        run.sim_to_playoffs().expect("an all-CPU season finishes");
        run
    });
    for position in [Position::Cb, Position::S, Position::Lb] {
        println!(
            "{} (snaps | targets a game  comp%  yds/target  TD  INT  rating | yds/cover snap | points/game: without coverage, with)",
            position.label()
        );
        let mut rows = Vec::new();
        for run in &runs {
            for l in run.season.values().filter(|l| l.coverage_snaps >= 200) {
                let p = run.player(l.id).expect("a player");
                if p.position == position {
                    rows.push((p.ovr(), *l));
                }
            }
        }
        for (lo, hi) in [(0, 60), (60, 68), (68, 75), (75, 82), (82, 100)] {
            let mut t = PlayerLine::default();
            let mut old = 0.0;
            let mut count = 0;
            for (_, l) in rows.iter().filter(|(o, _)| (lo..hi).contains(o)) {
                t.add(l);
                count += 1;
                old += stats::defense_score(&PlayerLine {
                    cover_saved: 0.0,
                    cover_tds: 0,
                    ..*l
                });
            }
            let games = t.games.max(1) as f32;
            let targets = t.cover_targets.max(1) as f32;
            println!(
                "  {lo:>3}-{hi:<3} {count:>4} men {:5.1} | {:4.1}  {:4.1}  {:5.2}  {:.2}  {:.2}  {:5.1} | {:.2} | {:.2} {:.2}",
                t.coverage_snaps as f32 / games,
                targets / games,
                100.0 * t.cover_catches as f32 / targets,
                t.cover_yards / targets,
                t.cover_tds as f32 / games,
                t.cover_interceptions as f32 / games,
                t.rating_against().unwrap_or(0.0),
                t.cover_yards / t.coverage_snaps.max(1) as f32,
                old / games,
                stats::defense_score(&t) / games,
            );
        }
    }
    // Each season's best at each position, and who the awards go to.
    for position in [Position::Dl, Position::Lb, Position::Cb, Position::S] {
        let best: f32 = runs
            .iter()
            .map(|run| {
                run.season
                    .values()
                    .filter(|l| l.position == Some(position))
                    .map(stats::defense_score)
                    .fold(0.0, f32::max)
            })
            .sum();
        println!(
            "best {:<2} {:.0} points a season",
            position.label(),
            best / runs.len() as f32
        );
    }
    let mut winners = std::collections::BTreeMap::<&str, (u32, u32)>::new();
    for run in &runs {
        let wins = vec![0.0; run.teams.len()];
        let snaps = vec![(1, 1); run.teams.len()];
        let a = stats::awards(&run.season, &run.players, &wins, &snaps);
        let label = |id: u32| run.player(id).expect("a player").position.label();
        if let Some(id) = a.defensive_player {
            winners.entry(label(id)).or_default().0 += 1;
        }
        for &id in &a.defensive_runners_up {
            winners.entry(label(id)).or_default().1 += 1;
        }
    }
    println!("defensive player of the year, and runners-up: {winners:?}");
    ExitCode::SUCCESS
}
