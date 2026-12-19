//! Weekly training (plan §6, D20): focus, intensity, a game-plan install,
//! and move unlocks.
//!
//! - **Focus:** `FOCUS_POINTS` points a week, each on a (position group,
//!   attribute). Every player in the group gains `GAIN` × the intensity's
//!   growth × his headroom (1.2 − rating, so stars grow slower) × the
//!   season's wear on it: what practice has already added to that rating
//!   this season divides the gain by 1 + added / `SEASON_SOFT`, so drilling
//!   the same rating all season gives under half what it used to, and
//!   spreading the work pays. Points stacked on one item shrink
//!   (`DIMINISH` per extra point), and no attribute gains more than
//!   `WEEK_CAP` a week.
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
//! - The staff's plan ([`cpu_plan`]), every CPU team's each week and the
//!   human team's when it's on auto (`TrainingPlan::auto`, the default):
//!   each point goes where it adds the most OVR to the starters, this
//!   week, at normal intensity. A (group, rating) is worth, summed over the
//!   group's starters, his slot's weight in team strength
//!   (`team::starters`: the QB's most) × the rating's share of his OVR (his
//!   own build's weights) × the gain it would give him (headroom and the
//!   season's wear, as above), × how far the group trails the team's other
//!   starters (`NEED` per OVR point, within `NEED_RANGE`). Points go one at a time to the best, a repeat counting
//!   `DIMINISH` less, so the plan moves around as ratings grow. A game plan
//!   once the regular season is past `CPU_GAME_PLAN` of the way, or when
//!   the best install's factor reaches `CPU_GAME_PLAN_FACTOR`. A human plan
//!   off auto stays until it's changed.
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
const SEASON_SOFT: f32 = 0.025;
/// The staff's plan (see the module header).
const NEED: f32 = 0.06;
const NEED_RANGE: (f32, f32) = (0.5, 2.0);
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
    /// The staff picks the focus each week ([`cpu_plan`]); intensity and
    /// the game plan stay the team's.
    #[serde(default)]
    pub auto: bool,
}

/// One point's gain to `attr` for `p` (before stacking, intensity and the
/// weekly cap): his headroom and the season's wear on it.
fn gain(p: &Player, attr: Attr) -> f32 {
    let r = p.ratings[attr as usize];
    let added = p
        .start_ratings()
        .map_or(0.0, |s| (r - s[attr as usize]).max(0.0));
    GAIN * (1.2 - r).max(0.0) / (1.0 + added / SEASON_SOFT)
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
            gained[f.attr as usize] += gain(p, f.attr) * plan.intensity.growth() * stacked;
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

/// The staff's plan: each focus point where it adds the most to the
/// starters' OVR (see the module header), and a game plan late in the
/// season (`progress`: the share of the regular season played, 1 in the
/// playoffs) or against an opponent it pays well against.
pub fn cpu_plan(roster: &[&Player], opponent: &Tendencies, progress: f32) -> TrainingPlan {
    let game_plan = progress >= CPU_GAME_PLAN
        || install_factor(best_install(opponent), opponent) >= CPU_GAME_PLAN_FACTOR;
    let plan = TrainingPlan {
        focus: Vec::new(),
        intensity: Intensity::Normal,
        game_plan,
        auto: true,
    };
    TrainingPlan {
        focus: staff_focus(roster, plan.points()),
        ..plan
    }
}

/// The staff's `points` focus points for this roster (see the module
/// header).
pub fn staff_focus(roster: &[&Player], points: usize) -> Vec<Focus> {
    let starters = |position: Position| {
        let mut group: Vec<&Player> = roster
            .iter()
            .copied()
            .filter(|p| p.position == position && p.out == 0)
            .collect();
        group.sort_by_key(|p| (std::cmp::Reverse(p.ovr()), p.id));
        group.truncate(crate::depth::starting(position).max(1));
        group
    };
    let groups: Vec<(Position, Vec<&Player>)> = Position::ALL
        .iter()
        .filter(|&&p| !matches!(p, Position::K | Position::P))
        .map(|&p| (p, starters(p)))
        .filter(|(_, g)| !g.is_empty())
        .collect();
    let mean = |g: &[&Player]| g.iter().map(|p| f32::from(p.ovr())).sum::<f32>() / g.len() as f32;
    let team = groups.iter().map(|(_, g)| mean(g)).sum::<f32>() / groups.len().max(1) as f32;
    // Every (group, rating) a point could go to, and what it's worth.
    let mut options: Vec<(Focus, f32)> = Vec::new();
    for (position, group) in &groups {
        let need = (1.0 + NEED * (team - mean(group))).clamp(NEED_RANGE.0, NEED_RANGE.1);
        for attr in focus_options(*position) {
            let slots = crate::team::starters(*position);
            let value: f32 = group
                .iter()
                .zip(slots)
                .map(|(p, slot)| {
                    let w = ratings::weights(p.position, p.style);
                    let total: f32 = w.iter().map(|x| x.1).sum();
                    let weight = w.iter().find(|x| x.0 == attr).map_or(0.0, |x| x.1);
                    slot * weight / total * gain(p, attr)
                })
                .sum();
            let focus = Focus {
                position: *position,
                attr,
            };
            options.push((focus, value * need));
        }
    }
    let mut focus: Vec<Focus> = Vec::new();
    for _ in 0..points {
        let worth = |(f, v): &(Focus, f32)| {
            v * DIMINISH.powi(focus.iter().filter(|g| *g == f).count() as i32)
        };
        let best = options
            .iter()
            .max_by(|a, b| worth(a).total_cmp(&worth(b)))
            .map(|(f, _)| *f);
        focus.extend(best);
    }
    focus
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
                auto: false,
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
                auto: false,
            };
            train(&mut [&mut p], &plan);
            p.rating(Attr::Rte) - base.rating(Attr::Rte)
        };
        assert!(route(true) < route(false));
    }

    #[test]
    fn a_rating_drilled_all_season_wears() {
        let mut rng = Pcg32::new(6, 6);
        let mut p = wr(&mut rng);
        let start = p.rating(Attr::Rte);
        let plan = TrainingPlan {
            focus: vec![Focus {
                position: Position::Wr,
                attr: Attr::Rte,
            }],
            ..Default::default()
        };
        train(&mut [&mut p], &plan);
        let first = p.rating(Attr::Rte) - start;
        for _ in 0..12 {
            train(&mut [&mut p], &plan);
        }
        let before = p.rating(Attr::Rte);
        train(&mut [&mut p], &plan);
        let last = p.rating(Attr::Rte) - before;
        assert!(last < first * 0.6, "{first} then {last}");
    }

    #[test]
    fn the_staff_spreads_its_points_over_a_season() {
        let mut rng = Pcg32::new(7, 7);
        let mut roster: Vec<Player> = Vec::new();
        for position in Position::ALL {
            for k in 0..crate::depth::starting(position) {
                let style = crate::depth::line_pattern(position).map(|l| l[k % l.len()]);
                let id = roster.len() as u32 + 1;
                roster.push(Player::generate(id, position, style, 0.0, &mut rng));
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        for week in 0..14 {
            let plan = {
                let refs: Vec<&Player> = roster.iter().collect();
                cpu_plan(&refs, &Tendencies::default(), week as f32 / 14.0 * 0.4)
            };
            for f in &plan.focus {
                seen.insert((f.position, f.attr));
            }
            let mut refs: Vec<&mut Player> = roster.iter_mut().collect();
            train(&mut refs, &plan);
        }
        assert!(seen.len() >= 8, "the staff drilled only {seen:?}");
    }
}
