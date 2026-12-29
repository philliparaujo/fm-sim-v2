//! Unit scores: how good each team's passing, rushing, pass defense, rush
//! defense and special teams have been over the regular season, and its
//! offense, defense and whole from those.
//!
//! - Each stat becomes how many standard deviations a team is above the
//!   league's average (a stat nobody has yet is average), weighted
//!   ([`PASSING`], [`RUSHING`], [`SPECIAL`]) and summed. Averaging ranks
//!   would treat a hair's lead like a rout.
//! - Defense uses the same numbers, allowed, with the signs flipped.
//! - The sums are put on one scale: 50 is average, [`SPREAD`] points a
//!   standard deviation. Early in the season every score is pulled toward
//!   50, by games / (games + [`SETTLE`]).
//! - Offense, defense and overall weigh the units by what they're worth in
//!   points ([`OFFENSE`], [`OVERALL`]).
//!
//! The weights come from `harness units` (9 seasons of 32 teams), which
//! measures what each stat and unit is worth in point differential. A
//! deviation of passing is worth 4.0 points a game, rushing 1.5, pass
//! defense 2.5, rush defense 1.4 and special teams 1.3. Sacks and big plays
//! count little on their own, being in the yards already.
//!
//! 4th downs and 2-point tries aren't special teams: they're the offense's
//! and defense's plays, counted in theirs.

use serde::Serialize;
use sim::analytics::{self, Snap};
use sim::game::TeamStats;

use crate::season::GameResult;

/// Points on the scale for one standard deviation.
pub const SPREAD: f32 = 10.0;
/// Games at which a score is half its full distance from 50.
pub const SETTLE: f32 = 3.0;

/// How a stat is shown.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Show {
    /// A number with this many decimals.
    Number(u8),
    Percent,
}

/// One stat that goes into a unit's score.
pub struct Part {
    pub label: &'static str,
    pub about: &'static str,
    /// Percent of the unit's score, negative where less is better (for the
    /// team that has the ball, or kicks).
    pub weight: f32,
    pub show: Show,
    value: fn(&Side) -> Option<f32>,
}

/// One side's season: its snaps' and kicks' sums.
#[derive(Clone, Copy, Debug, Default)]
struct Side {
    dropbacks: f32,
    attempts: f32,
    pass_yards: f32,
    pass_success: f32,
    interceptions: f32,
    sacks: f32,
    pass_big: f32,
    pass_tds: f32,
    carries: f32,
    rush_yards: f32,
    rush_success: f32,
    stuffed: f32,
    rush_big: f32,
    fumbles: f32,
    games: f32,
    fgs: (f32, f32),
    xps: (f32, f32),
    punts: (f32, f32),
    kick_returns: (f32, f32),
    punt_returns: (f32, f32),
    /// The opponents' kickoff returns, yards and count (their punt returns
    /// are in the punt net).
    kicks_returned: (f32, f32),
    /// Fumbles lost on returns, and the returns: its own, the opponents'.
    dropped: [(f32, f32); 2],
    /// Kicks blocked, and kicks: its own, the opponents'.
    blocked: [(f32, f32); 2],
}

fn rate(x: f32, n: f32) -> Option<f32> {
    (n > 0.0).then_some(x / n)
}

/// The opponents' rate less its own.
fn margin([own, other]: &[(f32, f32); 2]) -> Option<f32> {
    Some(rate(other.0, other.1)? - rate(own.0, own.1)?)
}

const fn part(
    label: &'static str,
    about: &'static str,
    weight: f32,
    show: Show,
    value: fn(&Side) -> Option<f32>,
) -> Part {
    Part {
        label,
        about,
        weight,
        show,
        value,
    }
}

pub const PASSING: [Part; 6] = [
    part(
        "Net yards per dropback",
        "Sacks and scrambles counted",
        35.0,
        Show::Number(2),
        |s| rate(s.pass_yards, s.dropbacks),
    ),
    part(
        "Success %",
        "Dropbacks gaining enough: 40% of the yards to go on 1st down, 60% on 2nd, all on 3rd and 4th",
        30.0,
        Show::Percent,
        |s| rate(s.pass_success, s.dropbacks),
    ),
    part("Interception %", "Per attempt", -15.0, Show::Percent, |s| {
        rate(s.interceptions, s.attempts)
    }),
    part("Sack %", "Per dropback", -5.0, Show::Percent, |s| {
        rate(s.sacks, s.dropbacks)
    }),
    part(
        "20+ yard %",
        "Dropbacks gaining 20 or more",
        5.0,
        Show::Percent,
        |s| rate(s.pass_big, s.dropbacks),
    ),
    part("Touchdown %", "Per attempt", 10.0, Show::Percent, |s| {
        rate(s.pass_tds, s.attempts)
    }),
];

pub const RUSHING: [Part; 5] = [
    part(
        "Success %",
        "Runs gaining enough: 40% of the yards to go on 1st down, 60% on 2nd, all on 3rd and 4th",
        35.0,
        Show::Percent,
        |s| rate(s.rush_success, s.carries),
    ),
    part(
        "Yards per carry",
        "Called runs; scrambles are with the passing",
        35.0,
        Show::Number(2),
        |s| rate(s.rush_yards, s.carries),
    ),
    part(
        "Stuffed %",
        "Runs for no gain or a loss",
        -10.0,
        Show::Percent,
        |s| rate(s.stuffed, s.carries),
    ),
    part(
        "10+ yard %",
        "Runs of 10 or more",
        5.0,
        Show::Percent,
        |s| rate(s.rush_big, s.carries),
    ),
    part("Fumble lost %", "Per carry", -15.0, Show::Percent, |s| {
        rate(s.fumbles, s.carries)
    }),
];

pub const SPECIAL: [Part; 8] = [
    part("Field goal %", "Made", 30.0, Show::Percent, |s| {
        rate(s.fgs.0, s.fgs.1)
    }),
    part(
        "Punt net",
        "Yards a punt, less the return (a touchback costs 20)",
        25.0,
        Show::Number(1),
        |s| rate(s.punts.0, s.punts.1),
    ),
    part("Extra point %", "Made", 5.0, Show::Percent, |s| {
        rate(s.xps.0, s.xps.1)
    }),
    part(
        "Kick return average",
        "Yards a kickoff return",
        15.0,
        Show::Number(1),
        |s| rate(s.kick_returns.0, s.kick_returns.1),
    ),
    part(
        "Kick return average allowed",
        "Yards a return of its kickoffs",
        -5.0,
        Show::Number(1),
        |s| rate(s.kicks_returned.0, s.kicks_returned.1),
    ),
    part(
        "Return fumble margin %",
        "Returns lost to a fumble or muff: the ones it kicked, less its own",
        10.0,
        Show::Percent,
        |s| margin(&s.dropped),
    ),
    part(
        "Punt return average",
        "Yards a punt return",
        5.0,
        Show::Number(1),
        |s| rate(s.punt_returns.0, s.punt_returns.1),
    ),
    part(
        "Block margin %",
        "Field goals, extra points and punts blocked: its opponents', less its own",
        5.0,
        Show::Percent,
        |s| margin(&s.blocked),
    ),
];

/// What passing and rushing are worth, on either side of the ball.
pub const OFFENSE: [f32; 2] = [70.0, 30.0];
/// What the offense, the defense and special teams are worth.
pub const OVERALL: [f32; 3] = [50.0, 35.0, 15.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Unit {
    Overall,
    Offense,
    Defense,
    PassOffense,
    RushOffense,
    PassDefense,
    RushDefense,
    SpecialTeams,
}

impl Unit {
    pub const ALL: [Self; 8] = [
        Self::Overall,
        Self::Offense,
        Self::Defense,
        Self::PassOffense,
        Self::RushOffense,
        Self::PassDefense,
        Self::RushDefense,
        Self::SpecialTeams,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Overall => "Overall",
            Self::Offense => "Offense",
            Self::Defense => "Defense",
            Self::PassOffense => "Pass offense",
            Self::RushOffense => "Rush offense",
            Self::PassDefense => "Pass defense",
            Self::RushDefense => "Rush defense",
            Self::SpecialTeams => "Special teams",
        }
    }

    /// The stats a unit's score is made of (none for those made of units).
    pub fn parts(self) -> &'static [Part] {
        match self {
            Self::PassOffense | Self::PassDefense => &PASSING,
            Self::RushOffense | Self::RushDefense => &RUSHING,
            Self::SpecialTeams => &SPECIAL,
            _ => &[],
        }
    }

    /// Whether its numbers are what it allowed.
    pub fn allowed(self) -> bool {
        matches!(self, Self::PassDefense | Self::RushDefense)
    }
}

/// A team's number in one stat of a unit's score.
#[derive(Clone, Debug, Serialize)]
pub struct PartScore {
    /// `None` with nothing to divide by.
    pub value: Option<f32>,
    /// 1 the best.
    pub rank: usize,
    /// Standard deviations better than the average.
    pub z: f32,
}

/// One unit across the league, by team.
#[derive(Clone, Debug, Serialize)]
pub struct UnitScores {
    pub unit: Unit,
    pub scores: Vec<f32>,
    /// 1 the best; ties share one.
    pub ranks: Vec<usize>,
    /// Each stat's average over the league's teams, in the parts' order.
    pub averages: Vec<Option<f32>>,
    /// Each team's stats, in the parts' order.
    pub parts: Vec<Vec<PartScore>>,
}

/// Every unit's scores (in [`Unit::ALL`]'s order) over the regular season
/// so far, for a league of `teams`.
pub fn scores(results: &[GameResult], teams: usize) -> Vec<UnitScores> {
    let mut sides = vec![[Side::default(); 2]; teams];
    for g in results.iter().filter(|g| g.round.is_none()) {
        let ids = [g.home, g.away];
        for s in analytics::unpack(&g.snaps) {
            let on = usize::from(s.team);
            sides[ids[on]][0].snap(&s);
            sides[ids[1 - on]][1].snap(&s);
        }
        for side in 0..2 {
            sides[ids[side]][0].kicks(&g.stats[side], &g.stats[1 - side]);
        }
    }
    let games: Vec<f32> = sides.iter().map(|s| s[0].games).collect();
    let mut units: Vec<UnitScores> = Unit::ALL
        .iter()
        .map(|&unit| {
            let mine: Vec<&Side> = sides
                .iter()
                .map(|s| &s[usize::from(unit.allowed())])
                .collect();
            weigh(unit, &mine)
        })
        .collect();
    // The units made of other units, from their unsettled sums.
    let of = |units: &[UnitScores], u: Unit| {
        units[Unit::ALL.iter().position(|&x| x == u).expect("listed")]
            .scores
            .clone()
    };
    let mix = |parts: &[(Vec<f32>, f32)]| -> Vec<f32> {
        let sum = (0..teams).map(|t| parts.iter().map(|(s, w)| s[t] * w / 100.0).sum());
        standard(&sum.map(Some).collect::<Vec<_>>()).0
    };
    let offense = mix(&[
        (of(&units, Unit::PassOffense), OFFENSE[0]),
        (of(&units, Unit::RushOffense), OFFENSE[1]),
    ]);
    let defense = mix(&[
        (of(&units, Unit::PassDefense), OFFENSE[0]),
        (of(&units, Unit::RushDefense), OFFENSE[1]),
    ]);
    let overall = mix(&[
        (offense.clone(), OVERALL[0]),
        (defense.clone(), OVERALL[1]),
        (of(&units, Unit::SpecialTeams), OVERALL[2]),
    ]);
    units[0].scores = overall;
    units[1].scores = offense;
    units[2].scores = defense;
    for u in &mut units {
        for (s, n) in u.scores.iter_mut().zip(&games) {
            *s = 50.0 + SPREAD * *s * n / (n + SETTLE);
        }
        u.ranks = ranks(&u.scores);
    }
    units
}

/// One unit's stats for every team, and their weighted sum in standard
/// deviations.
fn weigh(unit: Unit, sides: &[&Side]) -> UnitScores {
    let sign = if unit.allowed() { -1.0 } else { 1.0 };
    let mut parts: Vec<Vec<PartScore>> = sides.iter().map(|_| Vec::new()).collect();
    let mut sums = vec![0.0; sides.len()];
    let mut averages = Vec::new();
    for p in unit.parts() {
        let values: Vec<Option<f32>> = sides.iter().map(|s| (p.value)(s)).collect();
        let (z, average) = standard(&values);
        averages.push(average);
        let better: Vec<f32> = z.iter().map(|z| z * sign * p.weight.signum()).collect();
        let place = ranks(&better);
        for (t, z) in better.iter().enumerate() {
            sums[t] += z * p.weight.abs() / 100.0;
            parts[t].push(PartScore {
                value: values[t],
                rank: place[t],
                z: *z,
            });
        }
    }
    UnitScores {
        unit,
        scores: standard(&sums.iter().copied().map(Some).collect::<Vec<_>>()).0,
        ranks: Vec::new(),
        averages,
        parts,
    }
}

/// Each value in standard deviations from their average (0 where there is
/// none, or they're all the same), and the average.
fn standard(values: &[Option<f32>]) -> (Vec<f32>, Option<f32>) {
    let have: Vec<f32> = values.iter().flatten().copied().collect();
    let Some(mean) = rate(have.iter().sum(), have.len() as f32) else {
        return (vec![0.0; values.len()], None);
    };
    let var = have.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / have.len() as f32;
    let sd = var.sqrt();
    let z = |v: &Option<f32>| match v {
        Some(v) if sd > 1e-6 => (v - mean) / sd,
        _ => 0.0,
    };
    (values.iter().map(z).collect(), Some(mean))
}

fn ranks(scores: &[f32]) -> Vec<usize> {
    let above = |s: &f32| 1 + scores.iter().filter(|x| **x > s + 1e-6).count();
    scores.iter().map(above).collect()
}

impl Side {
    fn snap(&mut self, s: &Snap) {
        let one = |b: bool| f32::from(u8::from(b));
        if s.pass {
            let attempt = s.thrown || s.throwaway;
            self.dropbacks += 1.0;
            self.attempts += one(attempt);
            self.pass_yards += s.yards;
            self.pass_success += one(s.success);
            self.interceptions += one(s.interception);
            self.sacks += one(s.sack);
            self.pass_big += one(s.yards >= 20.0);
            self.pass_tds += one(s.touchdown && s.complete);
        } else {
            self.carries += 1.0;
            self.rush_yards += s.yards;
            self.rush_success += one(s.success);
            self.stuffed += one(s.yards < 0.5);
            self.rush_big += one(s.yards >= 10.0);
            self.fumbles += one(s.fumble_lost);
        }
    }

    /// A game's kicks: its own stats, and its opponent's.
    fn kicks(&mut self, own: &TeamStats, other: &TeamStats) {
        let add = |to: &mut (f32, f32), x: f32, n: u32| {
            to.0 += x;
            to.1 += n as f32;
        };
        self.games += 1.0;
        add(&mut self.fgs, own.fg_made as f32, own.fg_attempts);
        add(&mut self.xps, own.xp_made as f32, own.xp_attempts);
        add(&mut self.punts, own.punt_net, own.punts);
        add(
            &mut self.kick_returns,
            own.kick_return_yards,
            own.kick_returns,
        );
        add(
            &mut self.punt_returns,
            own.punt_return_yards,
            own.punt_returns,
        );
        add(
            &mut self.kicks_returned,
            other.kick_return_yards,
            other.kick_returns,
        );
        let blocked = |s: &TeamStats| (s.fg_blocked + s.xp_blocked + s.punts_blocked) as f32;
        for (k, s) in [own, other].into_iter().enumerate() {
            add(
                &mut self.dropped[k],
                s.return_fumbles_lost as f32,
                s.return_tries,
            );
            add(
                &mut self.blocked[k],
                blocked(s),
                s.fg_attempts + s.xp_attempts + s.punts,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::season::{Run, Stage};

    #[test]
    fn weights_add_up_and_scores_center_on_fifty() {
        for parts in [&PASSING[..], &RUSHING, &SPECIAL] {
            let sum: f32 = parts.iter().map(|p| p.weight.abs()).sum();
            assert!((sum - 100.0).abs() < 1e-3, "{sum}");
        }
        assert_eq!(OFFENSE.iter().sum::<f32>(), 100.0);
        assert_eq!(OVERALL.iter().sum::<f32>(), 100.0);

        let mut run = Run::new(3, None);
        run.auto_draft();
        // Before a game everyone is average.
        for u in scores(&run.results, run.teams.len()) {
            assert!(u.scores.iter().all(|s| *s == 50.0), "{u:?}");
            assert!(u.ranks.iter().all(|r| *r == 1));
        }
        let mut early = 0.0;
        while run.stage == Stage::Regular {
            run.sim_week().unwrap();
            let widest =
                |u: &UnitScores| u.scores.iter().fold(0.0f32, |a, s| a.max((s - 50.0).abs()));
            for u in scores(&run.results, run.teams.len()) {
                let mean = u.scores.iter().sum::<f32>() / u.scores.len() as f32;
                assert!((mean - 50.0).abs() < 0.01, "{:?} {mean}", u.unit);
                assert!(u.scores.iter().all(|s| (10.0..90.0).contains(s)));
                assert!(u.ranks.contains(&1));
                if u.unit == Unit::Overall && early == 0.0 {
                    early = widest(&u);
                }
            }
        }
        // One game pulls every score most of the way back to 50.
        assert!(early <= 0.25 * SPREAD * (run.teams.len() as f32).sqrt());
        // A defense's stats are the ones its opponents gained on it.
        let all = scores(&run.results, run.teams.len());
        let pass_d = &all[5];
        assert_eq!(pass_d.unit, Unit::PassDefense);
        let best = pass_d.ranks.iter().position(|r| *r == 1).unwrap();
        assert!(pass_d.parts[best][0].value < pass_d.averages[0]);
    }
}
