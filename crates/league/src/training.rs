//! Weekly training (plan §6, D20): focus, intensity, a game-plan install,
//! and move unlocks.
//!
//! - **Focus:** `FOCUS_POINTS` points a week, each on a (position group,
//!   attribute). Every player in the group gains `GAIN` × the intensity's
//!   growth × his headroom (1.2 − rating, so stars grow slower). Points
//!   stacked on one item shrink (`DIMINISH` per extra point), and no
//!   attribute gains more than `WEEK_CAP` a week.
//! - **Intensity:** growth against fatigue and injury
//!   ([`Intensity::growth`], [`Intensity::fresh`] — the energy the team
//!   starts its game with — and [`Intensity::injury`], a player's chance of
//!   a practice injury that costs him the week's game). With injuries and
//!   fatigue both off it would only add growth, so the run trains at
//!   normal intensity (`season::Run::start_week`).
//! - **Game plan:** a week spent preparing for the opponent instead of
//!   growing ([`TrainingPlan::game_plan`]). It costs a focus point (two
//!   instead of three that week) and installs whichever install pays most
//!   against this opponent ([`best_install`]): `INSTALL` × a factor from
//!   his tendencies (the scouting report; `install_factor`,
//!   `INSTALL_RANGE`) added to the attributes it drills, for that game
//!   only. A factor under 1 is a smaller bonus, never a penalty. Picking
//!   the install is no choice (the biggest bonus always wins), so it's
//!   automatic; the choice is growth for the season against a better
//!   Sunday, which tilts toward the game plan as the season runs out.
//! - **Move unlocks:** a player whose ratings cross a move's threshold
//!   (`ratings::Move`) learns it.
//! - CPU teams plan their own week ([`cpu_plan`]): points on their weakest
//!   starting groups' key attributes and normal intensity; a game plan
//!   once the regular season is past `CPU_GAME_PLAN` of the way, or when
//!   the best install's factor reaches `CPU_GAME_PLAN_FACTOR`. A plan stays until it's changed, so
//!   the human team practices every week whether or not it visits the
//!   plan.
//! - The human team's week is written up ([`PracticeReport`]): who grew
//!   and by how much, moves learned, practice injuries.
//! - Focus choices ([`focus_options`]): a position's OVR attributes, most
//!   weighted first (training anything else doesn't show in his OVR). A
//!   line's are every build's, their weights summed.

use serde::{Deserialize, Serialize};
use sim::calling::Tendencies;
use sim::players::Position;
use sim::rng::Pcg32;

use crate::player::Player;
use crate::ratings::{self, ATTRS, Attr, Move, Ratings, Style};

pub const FOCUS_POINTS: usize = 3;
const GAIN: f32 = 0.012;
const DIMINISH: f32 = 0.6;
const WEEK_CAP: f32 = 0.025;
const INSTALL: f32 = 0.04;
const INSTALL_RANGE: (f32, f32) = (0.5, 1.5);
/// The CPU game-plans from this far through the regular season (and in
/// the playoffs), or against an opponent whose best install reaches
/// `CPU_GAME_PLAN_FACTOR`.
const CPU_GAME_PLAN: f32 = 0.5;
const CPU_GAME_PLAN_FACTOR: f32 = 1.3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Intensity {
    Light,
    #[default]
    Normal,
    Hard,
}

impl Intensity {
    /// Growth multiplier.
    pub fn growth(self) -> f32 {
        match self {
            Intensity::Light => 0.6,
            Intensity::Normal => 1.0,
            Intensity::Hard => 1.4,
        }
    }

    /// Energy at kickoff.
    pub fn fresh(self) -> f32 {
        match self {
            Intensity::Light => 1.0,
            Intensity::Normal => 0.98,
            Intensity::Hard => 0.94,
        }
    }

    /// Each player's chance of a practice injury.
    pub fn injury(self) -> f32 {
        match self {
            Intensity::Light => 0.0,
            Intensity::Normal => 0.001,
            Intensity::Hard => 0.004,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Install {
    RunOffense,
    PassOffense,
    RunDefense,
    PassDefense,
    PassRush,
}

impl Install {
    pub const ALL: [Install; 5] = [
        Install::RunOffense,
        Install::PassOffense,
        Install::RunDefense,
        Install::PassDefense,
        Install::PassRush,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Install::RunOffense => "Run game",
            Install::PassOffense => "Passing game",
            Install::RunDefense => "Run defense",
            Install::PassDefense => "Pass coverage",
            Install::PassRush => "Pass rush",
        }
    }

    /// The attributes it drills.
    pub fn attrs(self) -> &'static [Attr] {
        use Attr::*;
        match self {
            Install::RunOffense => &[Rbk, Vis, Jkm, Rbp],
            Install::PassOffense => &[Pbk, Rte, Cth, Awr, Pro],
            Install::RunDefense => &[Bsh, Tak, Prc, Hld, Pur],
            Install::PassDefense => &[Mcv, Awr, Zcv, Dsc],
            Install::PassRush => &[Pmv, Fmv, Bnd],
        }
    }
}

/// One focus point: an attribute for a position group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Focus {
    pub position: Position,
    pub attr: Attr,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TrainingPlan {
    /// Up to [`TrainingPlan::points`]; repeats stack.
    pub focus: Vec<Focus>,
    pub intensity: Intensity,
    /// Spend a focus point on a game plan: the best install against each
    /// week's opponent.
    #[serde(default)]
    pub game_plan: bool,
}

impl TrainingPlan {
    /// Focus points this plan has: `FOCUS_POINTS`, less one for a game plan.
    pub fn points(&self) -> usize {
        FOCUS_POINTS - usize::from(self.game_plan)
    }
}

/// How much an install is worth against this opponent: what he does a lot
/// of is what preparing for pays.
pub fn install_factor(install: Install, opponent: &Tendencies) -> f32 {
    let d = Tendencies::default();
    let f = match install {
        Install::RunOffense => 1.0 + 2.0 * (opponent.two_high - d.two_high),
        Install::PassOffense => 1.0 + 2.0 * (opponent.blitz - d.blitz),
        Install::RunDefense => (1.0 - opponent.pass) / (1.0 - d.pass),
        Install::PassDefense => opponent.pass / d.pass * (1.0 + opponent.deep - d.deep),
        Install::PassRush => opponent.pass / d.pass,
    };
    f.clamp(INSTALL_RANGE.0, INSTALL_RANGE.1)
}

/// The install that pays most against `opponent` (ties to the first).
pub fn best_install(opponent: &Tendencies) -> Install {
    let mut best = Install::ALL[0];
    for &i in &Install::ALL[1..] {
        if install_factor(i, opponent) > install_factor(best, opponent) {
            best = i;
        }
    }
    best
}

/// The rating bonus each drilled attribute gets from `install` against
/// `opponent` (0–1 scale).
pub fn install_value(install: Install, opponent: &Tendencies) -> f32 {
    INSTALL * install_factor(install, opponent)
}

/// The rating bonus an install gives for one game.
pub fn install_bonus(install: Option<Install>, opponent: &Tendencies) -> Ratings {
    let mut b = [0.0; ATTRS];
    if let Some(i) = install {
        let f = install_factor(i, opponent);
        for &a in i.attrs() {
            b[a as usize] = INSTALL * f;
        }
    }
    b
}

/// What a team learns about its opponent.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ScoutingReport {
    pub team: usize,
    pub tendencies: Tendencies,
    /// Each install's bonus to the attributes it drills against them
    /// (0–1 scale), and the factor behind it.
    pub installs: Vec<(Install, f32, f32)>,
    /// The one a game plan would install.
    pub best: Install,
    /// Their best players: (id, OVR).
    pub threats: Vec<(u32, u8)>,
}

pub fn scouting_report(team: usize, tendencies: &Tendencies, roster: &[&Player]) -> ScoutingReport {
    let mut threats: Vec<(u32, u8)> = roster.iter().map(|p| (p.id, p.ovr())).collect();
    threats.sort_by_key(|&(id, o)| (std::cmp::Reverse(o), id));
    threats.truncate(5);
    ScoutingReport {
        team,
        tendencies: *tendencies,
        installs: Install::ALL
            .iter()
            .map(|&i| {
                (
                    i,
                    install_value(i, tendencies),
                    install_factor(i, tendencies),
                )
            })
            .collect(),
        best: best_install(tendencies),
        threats,
    }
}

/// A week of focus training. Returns the moves players unlocked.
pub fn train(players: &mut [&mut Player], plan: &TrainingPlan) -> Vec<(u32, Move)> {
    let mut points: Vec<(Focus, usize)> = Vec::new();
    for f in plan.focus.iter().take(plan.points()) {
        match points.iter_mut().find(|(g, _)| g == f) {
            Some((_, n)) => *n += 1,
            None => points.push((*f, 1)),
        }
    }
    let mut unlocked = Vec::new();
    for p in players.iter_mut() {
        let mut gained = [0.0f32; ATTRS];
        for &(f, n) in &points {
            if f.position != p.position {
                continue;
            }
            let stacked: f32 = (0..n).map(|k| DIMINISH.powi(k as i32)).sum();
            let r = p.ratings[f.attr as usize];
            let g = GAIN * plan.intensity.growth() * stacked * (1.2 - r).max(0.0);
            gained[f.attr as usize] += g;
        }
        for (i, g) in gained.iter().enumerate() {
            if *g > 0.0 {
                p.ratings[i] = (p.ratings[i] + g.min(WEEK_CAP)).min(1.0);
            }
        }
        unlocked.extend(p.unlock().into_iter().map(|m| (p.id, m)));
    }
    unlocked
}

/// One player's week of practice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Growth {
    pub id: u32,
    /// OVR before and after.
    pub ovr: (u8, u8),
    /// Each attribute that grew, and by how much (0–1 scale).
    pub attrs: Vec<(Attr, f32)>,
}

/// What a week of practice did for a team.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PracticeReport {
    pub growth: Vec<Growth>,
    pub moves: Vec<(u32, Move)>,
    /// Hurt in practice: out of this week's game.
    pub hurt: Vec<u32>,
}

/// The growth between `before` (id, ratings, OVR) and the players now.
pub fn growth(before: &[(u32, Ratings, u8)], after: &[&Player]) -> Vec<Growth> {
    let mut out = Vec::new();
    for p in after {
        let Some((_, r, ovr)) = before.iter().find(|(id, _, _)| *id == p.id) else {
            continue;
        };
        let attrs: Vec<(Attr, f32)> = Attr::ALL
            .iter()
            .map(|&a| (a, p.rating(a) - r[a as usize]))
            .filter(|&(_, g)| g > 1e-6)
            .collect();
        if !attrs.is_empty() {
            out.push(Growth {
                id: p.id,
                ovr: (*ovr, p.ovr()),
                attrs,
            });
        }
    }
    out
}

/// The attributes worth a focus point at `position`: those its OVR uses,
/// most weighted first.
pub fn focus_options(position: Position) -> Vec<Attr> {
    let mut w = focus_weights(position);
    w.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    w.into_iter().map(|(a, _)| a).collect()
}

/// The OVR weights a focus point on `position` serves: a line's builds'
/// summed.
fn focus_weights(position: Position) -> Vec<(Attr, f32)> {
    use ratings::Style::*;
    let builds: &[Style] = match position {
        Position::Ol => &[Tackle, Guard, Center],
        Position::Dl => &[Edge, Interior],
        _ => return ratings::weights(position, None).to_vec(),
    };
    let mut out: Vec<(Attr, f32)> = Vec::new();
    for &b in builds {
        for &(a, w) in ratings::weights(position, Some(b)) {
            match out.iter_mut().find(|(x, _)| *x == a) {
                Some((_, sum)) => *sum += w,
                None => out.push((a, w)),
            }
        }
    }
    out
}

/// Players hurt in practice this week (each misses the game).
pub fn practice_injuries(players: &[&Player], intensity: Intensity, rng: &mut Pcg32) -> Vec<u32> {
    players
        .iter()
        .filter(|p| p.out == 0)
        .filter(|_| rng.chance(intensity.injury()))
        .map(|p| p.id)
        .collect()
}

/// The CPU's plan: focus its weakest starting groups' key attributes, and
/// a game plan late in the season (`progress`: the share of the regular
/// season played, 1 in the playoffs) or against an opponent it pays well
/// against.
pub fn cpu_plan(roster: &[&Player], opponent: &Tendencies, progress: f32) -> TrainingPlan {
    let mut groups: Vec<(f32, Position)> = Position::ALL
        .iter()
        .filter(|&&p| !matches!(p, Position::K | Position::P))
        .map(|&position| {
            let mut ovrs: Vec<u8> = roster
                .iter()
                .filter(|p| p.position == position)
                .map(|p| p.ovr())
                .collect();
            ovrs.sort_unstable_by(|a, b| b.cmp(a));
            let n = crate::depth::starting(position).min(ovrs.len()).max(1);
            let avg = ovrs.iter().take(n).map(|&o| f32::from(o)).sum::<f32>() / n as f32;
            (avg, position)
        })
        .collect();
    groups.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let key = |p: Position, k: usize| {
        let mut w = focus_weights(p);
        w.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        w[k.min(w.len() - 1)].0
    };
    let mut focus = vec![
        Focus {
            position: groups[0].1,
            attr: key(groups[0].1, 0),
        },
        Focus {
            position: groups[0].1,
            attr: key(groups[0].1, 1),
        },
        Focus {
            position: groups[1].1,
            attr: key(groups[1].1, 0),
        },
    ];
    let game_plan = progress >= CPU_GAME_PLAN
        || install_factor(best_install(opponent), opponent) >= CPU_GAME_PLAN_FACTOR;
    let plan = TrainingPlan {
        focus: Vec::new(),
        intensity: Intensity::Normal,
        game_plan,
    };
    focus.truncate(plan.points());
    TrainingPlan { focus, ..plan }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wr(rng: &mut Pcg32) -> Player {
        Player::generate(1, Position::Wr, None, 0.0, rng)
    }

    #[test]
    fn focus_points_shrink_and_cap() {
        let mut rng = Pcg32::new(4, 4);
        let base = wr(&mut rng);
        let route = |n: usize, intensity: Intensity| {
            let mut p = base.clone();
            let plan = TrainingPlan {
                focus: vec![
                    Focus {
                        position: Position::Wr,
                        attr: Attr::Rte
                    };
                    n
                ],
                intensity,
                game_plan: false,
            };
            train(&mut [&mut p], &plan);
            p.rating(Attr::Rte) - base.rating(Attr::Rte)
        };
        let (one, two, three) = (
            route(1, Intensity::Normal),
            route(2, Intensity::Normal),
            route(3, Intensity::Normal),
        );
        assert!(one > 0.0 && two > one && three > two);
        assert!(two - one < one, "returns shrink");
        assert!(route(3, Intensity::Hard) <= WEEK_CAP + 1e-6);
        // Other groups don't change.
        let mut lb = Player::generate(2, Position::Lb, None, 0.0, &mut rng);
        let before = lb.ratings;
        let plan = TrainingPlan {
            focus: vec![Focus {
                position: Position::Wr,
                attr: Attr::Spd,
            }],
            ..Default::default()
        };
        train(&mut [&mut lb], &plan);
        assert_eq!(lb.ratings, before);
    }

    #[test]
    fn the_season_gains_are_what_practice_added() {
        let mut rng = Pcg32::new(5, 5);
        let mut p = wr(&mut rng);
        let g = p.season_gains().expect("new players keep their start");
        assert_eq!((g.ovr, g.attrs.len(), g.moves.len()), (p.ovr(), 0, 0));
        let before = p.rating(Attr::Rte);
        let plan = TrainingPlan {
            focus: vec![
                Focus {
                    position: Position::Wr,
                    attr: Attr::Rte
                };
                3
            ],
            ..Default::default()
        };
        for _ in 0..10 {
            train(&mut [&mut p], &plan);
        }
        let attrs = p.season_gains().unwrap().attrs;
        assert_eq!(attrs.len(), 1);
        assert_eq!(attrs[0].0, Attr::Rte);
        assert!((attrs[0].1 - (p.rating(Attr::Rte) - before)).abs() < 1e-6);
        // A save from before the start was kept has no gains to show.
        p.start.clear();
        assert!(p.season_gains().is_none());
    }

    #[test]
    fn installs_pay_more_against_what_the_opponent_likes() {
        let passing = Tendencies {
            pass: 0.66,
            ..Tendencies::default()
        };
        let running = Tendencies {
            pass: 0.46,
            ..Tendencies::default()
        };
        assert!(
            install_factor(Install::PassRush, &passing)
                > install_factor(Install::PassRush, &running)
        );
        assert!(
            install_factor(Install::RunDefense, &running)
                > install_factor(Install::RunDefense, &passing)
        );
        let b = install_bonus(Some(Install::PassRush), &passing);
        assert!(b[Attr::Pmv as usize] > INSTALL);
        assert_eq!(b[Attr::Spd as usize], 0.0);
        // A game plan installs the best one.
        let best = install_factor(best_install(&passing), &passing);
        assert!(
            Install::ALL
                .iter()
                .all(|&i| install_factor(i, &passing) <= best)
        );
        // Even the weakest install is a bonus.
        for i in Install::ALL {
            assert!(install_value(i, &running) > 0.0);
        }
    }

    #[test]
    fn a_game_plan_costs_a_focus_point() {
        let mut rng = Pcg32::new(4, 4);
        let base = wr(&mut rng);
        let route = |game_plan: bool| {
            let mut p = base.clone();
            let f = Focus {
                position: Position::Wr,
                attr: Attr::Rte,
            };
            let plan = TrainingPlan {
                focus: vec![f; FOCUS_POINTS],
                intensity: Intensity::Normal,
                game_plan,
            };
            train(&mut [&mut p], &plan);
            p.rating(Attr::Rte) - base.rating(Attr::Rte)
        };
        assert!(route(true) < route(false));
    }
}
