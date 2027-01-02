//! A run (D6: one season): generate the league, draft, play the weeks with
//! training, the playoffs, and the awards (plan §6's run flow).
//!
//! [`Run`] holds everything and saves to versioned JSON ([`Run::save`],
//! [`Run::load`]; `SAVE_VERSION`). Every random draw comes from the run's
//! seed: generation and the draft order from fixed streams, each game from
//! its own key (`game_seed`), each week's practice from another
//! (`PRACTICE`), so a run replays exactly.
//!
//! A week ([`Run::sim_week`], or [`Run::start_week`], the watched game
//! ([`Run::human_game`]), then [`Run::finish_week`]):
//! 1. Training for every team: the human team's plan, or the CPU's
//!    (`training::cpu_plan`). Focus growth, move unlocks, practice
//!    injuries.
//! 2. The games, all headless and Smart-called, with each team's
//!    tendencies, aggressiveness, install bonus and practice intensity
//!    (energy at kickoff). Fatigue is on; injuries follow the run's toggle
//!    (D16).
//! 3. Injuries: players who sat count down a game; new ones are out for
//!    the weeks the game drew.
//!
//! Standings ([`Run::standings`]) rank by win percentage, then
//! head-to-head among the tied teams, point differential, and a seeded
//! coin. The playoffs (D8), in each conference (a league without them is
//! one): the division winners by record, then the best other teams; the
//! best seed left hosts the worst, and so on in, after byes for the top
//! seeds when the field isn't a power of two (`LeagueConfig::byes`). Then
//! the conference champions meet. The home team has the crowd behind it
//! (`GameConfig::home`), except in the final, on a neutral field.

use serde::{Deserialize, Serialize};
use sim::calling::{CallMode, Tendencies};
use sim::game::{BoxScore, Game, GameConfig, TeamStats};
use sim::personnel::Squad;
use sim::player_stats::PlayerLine;
use sim::players::Position;
use sim::rng::{Pcg32, splitmix64};
use sim::saved::SavedPlay;
use sim::wear::{Injury, Wear};

use crate::config::LeagueConfig;
use crate::depth;
use crate::draft::{self, Draft, Pick};
use crate::names;
use crate::player::{DraftSlot, Player, number_for};
use crate::schedule::{self, Schedule};
use crate::stats::{self, Awards, SeasonStats};
use crate::team::{self, Team};
use crate::training::{self, PracticeReport, ScoutingReport, TrainingPlan};

pub const SAVE_VERSION: u32 = 2;
const GENERATE: u64 = 0x6e6e_0000;
const SCHEDULE: u64 = 0x5c4e_0000;
const DRAFT: u64 = 0xd4af_0000;
const PRACTICE: u64 = 0x9ac7_0000;
const GAMES: u64 = 0x6a3e_0000_0000;
const COIN: u64 = 0xc014_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    Draft,
    Regular,
    Playoffs,
    Done,
}

/// One game's box score.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GameResult {
    /// Regular-season week (0-based), or the week after the season for the
    /// playoffs.
    pub week: usize,
    /// Playoff round (0 the semifinals), if a playoff game.
    pub round: Option<u8>,
    pub home: usize,
    pub away: usize,
    pub seed: u64,
    /// [home, away].
    pub score: [u16; 2],
    pub periods: u8,
    pub stats: [TeamStats; 2],
    pub players: [Vec<PlayerLine>; 2],
    pub injuries: Vec<Injury>,
    /// Every snap from scrimmage (`sim::analytics::unpack`; empty for games
    /// played before it was kept).
    #[serde(default)]
    pub snaps: String,
}

impl GameResult {
    pub fn winner(&self) -> Option<usize> {
        match self.score[0].cmp(&self.score[1]) {
            std::cmp::Ordering::Greater => Some(self.home),
            std::cmp::Ordering::Less => Some(self.away),
            std::cmp::Ordering::Equal => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Standing {
    pub team: usize,
    pub division: usize,
    pub wins: u32,
    pub losses: u32,
    pub ties: u32,
    pub points_for: u32,
    pub points_against: u32,
    pub division_wins: u32,
    pub division_losses: u32,
    pub division_ties: u32,
    /// The current run of results: "W3", "L1", "T1" ("" before a game).
    #[serde(default)]
    pub streak: String,
}

impl Standing {
    pub fn games(&self) -> u32 {
        self.wins + self.losses + self.ties
    }

    pub fn pct(&self) -> f32 {
        if self.games() == 0 {
            return 0.0;
        }
        (self.wins as f32 + 0.5 * self.ties as f32) / self.games() as f32
    }

    pub fn diff(&self) -> i32 {
        self.points_for as i32 - self.points_against as i32
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Run {
    pub version: u32,
    pub seed: u64,
    pub config: LeagueConfig,
    /// The team the player runs; `None` for an all-CPU run.
    pub human: Option<usize>,
    /// Injuries on (D16).
    pub injuries: bool,
    /// Fatigue on: players tire, and backups rotate in (`sim::wear`).
    #[serde(default = "on")]
    pub fatigue: bool,
    pub stage: Stage,
    /// Regular-season weeks played.
    pub week: usize,
    pub teams: Vec<Team>,
    /// Everyone generated, by id − 1: rosters and the draft pool.
    pub players: Vec<Player>,
    pub schedule: Schedule,
    pub draft: Draft,
    pub results: Vec<GameResult>,
    /// Playoff seeds, best first: one conference's, then the other's.
    pub seeds: Vec<usize>,
    pub champion: Option<usize>,
    pub season: SeasonStats,
    pub postseason: SeasonStats,
    pub awards: Option<Awards>,
    /// What happened, newest last ("Week 3: J. Smith (RB, ALB) out 2 weeks").
    pub news: Vec<String>,
    /// A week whose training is done and whose games aren't.
    #[serde(default)]
    pub pending: Option<Pending>,
    /// The human team's practice report from the last week played.
    #[serde(default)]
    pub practiced: Option<PracticeReport>,
    /// Saved plays to watch again: the last week's best (`WEEK_PLAYS`)
    /// and the season's (`SEASON_PLAYS`), best first.
    #[serde(default)]
    pub plays: Vec<WeekPlay>,
    /// This week's games already played for [`Run::sim_game`], by their keys,
    /// so that finishing the week needn't play them again (it would get the
    /// same result): never saved.
    #[serde(skip)]
    pub played: Vec<(u64, BoxScore)>,
    /// CPU teams told to always or never game-plan, by team (the staff's
    /// rule for the rest): for `harness gameplan`, never saved.
    #[serde(skip)]
    pub game_plans: Vec<Option<bool>>,
}

/// One of the week's best plays ([`Run::plays`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WeekPlay {
    pub week: usize,
    pub round: Option<u8>,
    /// "Week 3", "Semifinals".
    pub label: String,
    pub home: usize,
    pub away: usize,
    /// The team that made the play (`PlayRecord::by`).
    pub team: usize,
    pub play: SavedPlay,
}

/// The plays of the week kept from each week (`Run::plays`).
pub const WEEK_PLAYS: usize = 10;
/// The plays of the season kept.
pub const SEASON_PLAYS: usize = 10;

/// A started week ([`Run::start_week`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pending {
    /// (home, away).
    pub games: Vec<(usize, usize)>,
    pub round: Option<u8>,
    key_base: u64,
    pub label: String,
    /// Players out at kickoff, who count down a game.
    sitting: Vec<u32>,
    /// The human team's practice.
    #[serde(default)]
    pub report: Option<PracticeReport>,
    /// Other teams' games the user has simmed or watched already
    /// ([`Run::sim_game`]). They count when the week is finished.
    #[serde(default)]
    pub shown: Vec<Shown>,
}

/// A game of the started week whose result the user has seen.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shown {
    /// Its place in [`Pending::games`].
    pub game: usize,
    pub score: [u16; 2],
    pub periods: u8,
}

/// The human team's last week ([`Run::last_week`]).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LastWeek {
    pub label: String,
    pub week: usize,
    pub round: Option<u8>,
    /// Its game's index in `results`; `None` on a bye.
    pub game: Option<usize>,
    /// Its seed in its conference had the season ended before the week, and
    /// after it (`None`: out of the playoffs, or a playoff round).
    pub seeds: [Option<usize>; 2],
    pub report: Option<PracticeReport>,
}

/// A week's best players ([`Run::players_of_week`]).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WeekHonors {
    pub label: String,
    /// (award, player id, his line): offense and defense.
    pub league: Vec<(&'static str, u32, PlayerLine)>,
    /// Each team's player of the game: (team, player id, his line).
    pub teams: Vec<(usize, u32, PlayerLine)>,
}

fn on() -> bool {
    true
}

/// The play-calling sliders' range (the same CPU teams are drawn in).
pub const PLAYBOOK_RANGE: (f32, f32) = (0.05, 0.95);

impl Run {
    /// A new standard league: teams, base rosters, the draft pool and
    /// order, and the schedule.
    pub fn new(seed: u64, human: Option<usize>) -> Self {
        Self::with_config(seed, human, LeagueConfig::standard())
    }

    /// A new league of the given shape.
    pub fn with_config(seed: u64, human: Option<usize>, config: LeagueConfig) -> Self {
        let mut rng = Pcg32::derive(seed, GENERATE);
        let mut teams = team::identities(config.teams, &mut rng);
        let mut next_id = 1;
        let mut players = team::base_rosters(&mut teams, &mut next_id, &mut rng);
        let picks = config.teams * config.draft_rounds;
        let prospects = team::prospects(picks, &mut next_id, &mut rng);
        let mut pool: Vec<u32> = prospects.iter().map(|p| p.id).collect();
        if config.empty_rosters {
            // Everyone goes back in the pool: the league's talent is the
            // same, and nobody starts with any of it.
            for p in &mut players {
                p.team = None;
                p.number = 0;
                pool.push(p.id);
            }
            for t in &mut teams {
                t.roster.clear();
            }
        }
        players.extend(prospects);
        let schedule = schedule::generate(&config, &mut Pcg32::derive(seed, SCHEDULE));
        let draft = Draft::new(
            config.teams,
            config.total_rounds(),
            pool,
            &mut Pcg32::derive(seed, DRAFT),
        );
        let human = human.filter(|&h| h < config.teams);
        Self {
            version: SAVE_VERSION,
            seed,
            config,
            human,
            injuries: true,
            fatigue: true,
            stage: Stage::Draft,
            week: 0,
            teams,
            players,
            schedule,
            draft,
            results: Vec::new(),
            seeds: Vec::new(),
            champion: None,
            season: SeasonStats::new(),
            postseason: SeasonStats::new(),
            awards: None,
            news: Vec::new(),
            pending: None,
            practiced: None,
            plays: Vec::new(),
            played: Vec::new(),
            game_plans: Vec::new(),
        }
    }

    pub fn save(&self) -> String {
        serde_json::to_string(self).expect("a run serializes")
    }

    pub fn load(json: &str) -> Result<Run, String> {
        let mut v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let version = v.get("version").and_then(serde_json::Value::as_u64);
        if version != Some(u64::from(SAVE_VERSION)) {
            return Err(format!(
                "save version {version:?} isn't {SAVE_VERSION} (this build's)"
            ));
        }
        // A plan from before game plans named its install: it game-planned.
        if let Some(teams) = v.get_mut("teams").and_then(|t| t.as_array_mut()) {
            for t in teams {
                // Retired (turf-green) colors become their replacements.
                if let Some(colors) = t.get_mut("colors").and_then(|c| c.as_array_mut())
                    && let Some((_, (c1, c2))) = names::RETIRED_COLORS
                        .iter()
                        .find(|(old, _)| colors.first().and_then(|c| c.as_str()) == Some(old))
                {
                    *colors = vec![(*c1).into(), (*c2).into()];
                }
                if let Some(plan) = t.get_mut("training").and_then(|p| p.as_object_mut())
                    && !plan.contains_key("game_plan")
                {
                    let on = plan.get("install").is_some_and(|i| !i.is_null());
                    plan.insert("game_plan".into(), on.into());
                }
            }
        }
        let mut run: Run = serde_json::from_value(v).map_err(|e| e.to_string())?;
        run.give_linemen_builds();
        // Saves from before teams had logos and uniform patterns.
        for t in run.teams.iter_mut().filter(|t| t.emblem.is_empty()) {
            t.emblem = names::emblem(&t.nickname).to_string();
            t.pattern = names::PATTERNS[t.id % names::PATTERNS.len()];
        }
        // Or from when awards kept fewer runners-up and no scores.
        if run.awards.as_ref().is_some_and(|a| a.mvp_scores.is_empty()) {
            let fresh = run.compute_awards();
            if let Some(a) = &mut run.awards {
                a.mvp = fresh.mvp;
                a.mvp_runners_up = fresh.mvp_runners_up;
                a.mvp_scores = fresh.mvp_scores;
                a.offensive_player = fresh.offensive_player;
                a.offensive_runners_up = fresh.offensive_runners_up;
                a.offensive_scores = fresh.offensive_scores;
                a.defensive_player = fresh.defensive_player;
                a.defensive_runners_up = fresh.defensive_runners_up;
            }
        }
        // Or from when most had a pattern.
        team::mostly_plain(&mut run.teams);
        Ok(run)
    }

    /// Saves from before offensive linemen had builds: each team's get them
    /// in its line's order (tackle, guard, center, guard, tackle, ...), and
    /// everyone else's in id order.
    fn give_linemen_builds(&mut self) {
        for t in 0..self.teams.len() {
            let line = depth::order(&self.teams[t].depth, &self.roster(t), Position::Ol);
            for (k, id) in line.into_iter().enumerate() {
                if let Some(p) = self.player_mut(id)
                    && p.style.is_none()
                {
                    p.style = team::style(Position::Ol, k);
                }
            }
        }
        let left = self
            .players
            .iter_mut()
            .filter(|p| p.position == Position::Ol && p.style.is_none());
        for (k, p) in left.enumerate() {
            p.style = team::style(Position::Ol, k);
        }
    }

    pub fn player(&self, id: u32) -> Option<&Player> {
        self.players.get((id as usize).checked_sub(1)?)
    }

    fn player_mut(&mut self, id: u32) -> Option<&mut Player> {
        self.players.get_mut((id as usize).checked_sub(1)?)
    }

    pub fn roster(&self, team: usize) -> Vec<&Player> {
        self.teams[team]
            .roster
            .iter()
            .filter_map(|&id| self.player(id))
            .collect()
    }

    /// Prospects still in the draft pool.
    pub fn pool(&self) -> Vec<&Player> {
        self.draft
            .pool
            .iter()
            .filter_map(|&id| self.player(id))
            .collect()
    }

    // ---- Draft ----

    /// The CPU makes picks until the human team is on the clock or the
    /// draft ends. Returns the picks made.
    pub fn draft_until_human(&mut self) -> Vec<Pick> {
        let mut made = Vec::new();
        while self.stage == Stage::Draft {
            match self.draft.on_clock() {
                Some(t) if Some(t) != self.human => made.extend(self.cpu_pick(t)),
                Some(_) => break,
                None => {
                    self.finish_draft();
                    break;
                }
            }
        }
        made
    }

    /// One CPU pick, if a CPU team is on the clock.
    pub fn draft_next(&mut self) -> Option<Pick> {
        let t = self.draft.on_clock()?;
        if Some(t) == self.human || self.stage != Stage::Draft {
            return None;
        }
        let made = self.cpu_pick(t);
        if self.draft.done() {
            self.finish_draft();
        }
        // A pass is still a pick made.
        made.or_else(|| self.draft.picks.last().copied())
    }

    /// The human team's pick.
    pub fn draft_pick(&mut self, player: u32) -> Result<Pick, String> {
        let t = self.draft.on_clock().ok_or("the draft is over")?;
        if Some(t) != self.human {
            return Err("it isn't your pick".into());
        }
        if !self.draft.pool.contains(&player) {
            return Err(format!("player {player} isn't available"));
        }
        let position = self
            .player(player)
            .map(|p| p.position)
            .ok_or("no such player")?;
        if let Some(why) = self.draft_block(t, position) {
            return Err(why);
        }
        Ok(self.take(t, player))
    }

    /// Why team `t` can't take a `position` now: the group is at its cap
    /// or, in a draft from empty rosters, it needs its picks left for the spots it has to fill (a base
    /// roster's), or the ones left are all needed by teams short of theirs.
    /// So every team always ends with at least a base roster.
    pub fn draft_block(&self, t: usize, position: Position) -> Option<String> {
        if !draft::allowed(&self.roster(t), position) {
            return Some(format!("your {} group is full", position.label()));
        }
        if !self.config.empty_rosters {
            return None;
        }
        let short = |team: usize, p: Position| {
            let have = self.roster(team).iter().filter(|x| x.position == p).count();
            team::base_count(p).saturating_sub(have)
        };
        if short(t, position) > 0 {
            return None;
        }
        let missing: Vec<(Position, usize)> = Position::ALL
            .into_iter()
            .map(|p| (p, short(t, p)))
            .filter(|&(_, n)| n > 0)
            .collect();
        let left = self.draft.order[self.draft.picks.len()..]
            .iter()
            .filter(|&&x| x == t)
            .count();
        if missing.iter().map(|m| m.1).sum::<usize>() >= left {
            let list: Vec<String> = missing
                .iter()
                .map(|(p, n)| format!("{n} {}", p.label()))
                .collect();
            return Some(format!(
                "your last {left} picks have to fill your roster: {}",
                list.join(", ")
            ));
        }
        let supply = self
            .pool()
            .iter()
            .filter(|p| p.position == position)
            .count();
        let demand: usize = (0..self.teams.len()).map(|o| short(o, position)).sum();
        (supply <= demand).then(|| {
            format!(
                "you have enough at {}, and the ones left are needed by teams short of theirs",
                position.label()
            )
        })
    }

    /// The CPU's choice for team `t` from the players it may take.
    fn choose(&self, t: usize) -> Option<u32> {
        let mut pool = self.pool();
        if self.config.empty_rosters {
            let open: Vec<bool> = Position::ALL
                .into_iter()
                .map(|p| self.draft_block(t, p).is_none())
                .collect();
            pool.retain(|p| open[p.position as usize]);
        }
        let roster = self.roster(t);
        // With every other group full, a spare kicker beats passing.
        draft::choose(&roster, self.teams[t].strategy, &pool).or_else(|| {
            pool.iter()
                .filter(|p| draft::allowed(&roster, p.position))
                .max_by_key(|p| p.ovr())
                .map(|p| p.id)
        })
    }

    /// The best pick for the team on the clock, by its strategy.
    pub fn suggest(&self) -> Option<u32> {
        let t = self.draft.on_clock()?;
        self.choose(t)
    }

    /// Finishes the draft, picking for the human team too.
    pub fn auto_draft(&mut self) -> Vec<Pick> {
        let mut made = Vec::new();
        while let Some(t) = self.draft.on_clock() {
            made.extend(self.cpu_pick(t));
        }
        self.finish_draft();
        made
    }

    /// Every team's draft graded, best first; none until it's over. Players
    /// count as they were drafted, so the grades never change afterward.
    pub fn draft_grades(&self) -> Vec<draft::Grade> {
        if self.stage == Stage::Draft {
            return Vec::new();
        }
        let gains: Vec<f32> = (0..self.teams.len())
            .map(|t| {
                let roster = self.roster(t);
                let before = roster.iter().copied().filter(|p| p.drafted.is_none());
                team::drafted_strength(roster.iter().copied()) - team::drafted_strength(before)
            })
            .collect();
        draft::grades(&gains)
    }

    fn draft_rng(&self) -> Pcg32 {
        Pcg32::derive(self.seed, DRAFT ^ (self.draft.picks.len() as u64 + 1) << 20)
    }

    fn cpu_pick(&mut self, t: usize) -> Option<Pick> {
        match self.choose(t) {
            Some(id) => Some(self.take(t, id)),
            None => {
                // Nobody fits under the caps: the team passes.
                self.draft.picks.push(Pick {
                    round: self.draft.round(),
                    overall: self.draft.picks.len() as u16 + 1,
                    team: t,
                    player: 0,
                });
                None
            }
        }
    }

    fn take(&mut self, t: usize, id: u32) -> Pick {
        let pick = Pick {
            round: self.draft.round(),
            overall: self.draft.picks.len() as u16 + 1,
            team: t,
            player: id,
        };
        self.draft.picks.push(pick);
        self.draft.pool.retain(|&p| p != id);
        let taken: Vec<u8> = self.roster(t).iter().map(|p| p.number).collect();
        let mut rng = self.draft_rng();
        let p = self.player_mut(id).expect("pool ids exist");
        p.team = Some(t);
        p.drafted = Some(DraftSlot {
            round: pick.round,
            pick: pick.overall,
            team: t,
        });
        p.number = number_for(p.position, &taken, &mut rng);
        self.teams[t].roster.push(id);
        if self.draft.done() {
            self.finish_draft();
        }
        pick
    }

    fn finish_draft(&mut self) {
        if self.stage == Stage::Draft {
            self.stage = Stage::Regular;
            self.news.push("The draft is complete.".into());
            // The human team starts with the staff planning its week, so
            // it practices from week 1 whether or not it visits the plan.
            if let Some(h) = self.human
                && self.teams[h].training.focus.is_empty()
            {
                self.teams[h].training = training::cpu_plan(&self.roster(h), false);
            }
        }
    }

    // ---- Depth chart and training ----

    pub fn set_depth(
        &mut self,
        team: usize,
        position: Position,
        order: Vec<u32>,
    ) -> Result<(), String> {
        let t = self.teams.get(team).ok_or("no such team")?;
        if order.iter().any(|id| !t.roster.contains(id)) {
            return Err("that order lists players not on the roster".into());
        }
        let t = &mut self.teams[team];
        if order.is_empty() {
            t.depth.manual.remove(&position);
        } else {
            t.depth.manual.insert(position, order);
        }
        Ok(())
    }

    /// Moves one of `team`'s players to another position (and line build,
    /// `player::parse_label`). His ratings stay, so his OVR is his ratings
    /// judged by the new position. He comes off every hand-set depth order
    /// (the new position's order takes him by OVR), and off the fullback
    /// spot if he's no longer a back or a tight end.
    pub fn set_position(&mut self, team: usize, id: u32, label: &str) -> Result<(), String> {
        let (position, style) =
            crate::player::parse_label(label).ok_or_else(|| format!("no position {label}"))?;
        if !self.teams.get(team).is_some_and(|t| t.roster.contains(&id)) {
            return Err("that player isn't on the roster".into());
        }
        self.player_mut(id)
            .expect("roster ids exist")
            .move_to(position, style);
        let depth = &mut self.teams[team].depth;
        for order in depth.manual.values_mut() {
            order.retain(|&x| x != id);
        }
        depth.manual.retain(|_, order| !order.is_empty());
        if depth.fullback == Some(id) && !matches!(position, Position::Rb | Position::Te) {
            depth.fullback = None;
        }
        Ok(())
    }

    pub fn set_fullback(&mut self, team: usize, player: Option<u32>) -> Result<(), String> {
        if let Some(id) = player {
            let ok = self.teams.get(team).is_some_and(|t| t.roster.contains(&id))
                && self
                    .player(id)
                    .is_some_and(|p| matches!(p.position, Position::Rb | Position::Te));
            if !ok {
                return Err("the fullback must be one of your RBs or TEs".into());
            }
        }
        self.teams[team].depth.fullback = player;
        Ok(())
    }

    /// Names kickoff returner `slot` (0, who also returns punts, or 1).
    /// Naming the man in the other spot swaps the two.
    pub fn set_returner(
        &mut self,
        team: usize,
        slot: usize,
        player: Option<u32>,
    ) -> Result<(), String> {
        if let Some(id) = player
            && !self.teams.get(team).is_some_and(|t| t.roster.contains(&id))
        {
            return Err("the returner must be on your roster".into());
        }
        let depth = &mut self.teams.get_mut(team).ok_or("no such team")?.depth;
        let (this, other) = match slot {
            0 => (&mut depth.returner, &mut depth.returner2),
            1 => (&mut depth.returner2, &mut depth.returner),
            _ => return Err("there are two returners".into()),
        };
        if player.is_some() && *other == player {
            *other = *this;
        }
        *this = player;
        Ok(())
    }

    /// A team's practice plan. On auto the staff's focus fills it now (and
    /// again each week).
    pub fn set_training(&mut self, team: usize, mut plan: TrainingPlan) -> Result<(), String> {
        if plan.focus.len() > training::FOCUS_POINTS {
            return Err(format!("at most {} focus points", training::FOCUS_POINTS));
        }
        if team >= self.teams.len() {
            return Err("no such team".into());
        }
        if plan.auto {
            plan.focus = training::staff_focus(&self.roster(team), training::FOCUS_POINTS);
        }
        self.teams[team].training = plan;
        Ok(())
    }

    /// The share of the regular season played (1 in the playoffs).
    fn progress(&self) -> f32 {
        match self.stage {
            Stage::Playoffs | Stage::Done => 1.0,
            _ => self.week as f32 / self.schedule.weeks().max(1) as f32,
        }
    }

    /// `team`'s practice as it would run this week: what's left to the
    /// staff (the focus, whether to game-plan) decided. All three focus
    /// points are listed; a game plan drops the last.
    pub fn week_plan(&self, team: usize) -> TrainingPlan {
        let mut plan = self.teams[team].training.clone();
        if plan.staff_game_plan {
            plan.game_plan = self.opponent(team).is_some_and(|o| {
                training::game_plan_advised(&self.teams[o].tendencies, self.progress())
            });
        }
        if plan.auto {
            plan.focus = training::staff_focus(&self.roster(team), training::FOCUS_POINTS);
        }
        plan
    }

    /// A team's play-calling sliders and 4th-down/2-point aggressiveness
    /// (each clamped to `PLAYBOOK_RANGE`).
    pub fn set_playbook(
        &mut self,
        team: usize,
        tendencies: Tendencies,
        aggression: f32,
    ) -> Result<(), String> {
        let t = self.teams.get_mut(team).ok_or("no such team")?;
        let (lo, hi) = PLAYBOOK_RANGE;
        let c = |x: f32| x.clamp(lo, hi);
        t.tendencies = Tendencies {
            pass: c(tendencies.pass),
            deep: c(tendencies.deep),
            outside: c(tendencies.outside),
            heavy: c(tendencies.heavy),
            blitz: c(tendencies.blitz),
            man: c(tendencies.man),
            two_high: c(tendencies.two_high),
            base: c(tendencies.base),
            qb_run: tendencies.qb_run.map(|x| x.clamp(0.0, 1.0)),
            qb_watch: tendencies.qb_watch.map(|x| x.clamp(0.0, 1.0)),
        };
        t.aggression = aggression.clamp(0.0, 1.0);
        Ok(())
    }

    /// The squad `team` would field this week (the install its practice
    /// prepared, against `opponent`'s tendencies).
    pub fn squad(&self, team: usize, opponent: Option<usize>) -> Squad {
        let t = &self.teams[team];
        let bonus = match opponent {
            Some(o) => training::install_bonus(t.prepared, &self.teams[o].tendencies),
            None => [0.0; crate::ratings::ATTRS],
        };
        depth::squad(&t.depth, &self.roster(team), &bonus)
    }

    /// This week's games: (home, away).
    pub fn upcoming(&self) -> Vec<(usize, usize)> {
        match self.stage {
            Stage::Regular => self
                .schedule
                .games_in_week(self.week)
                .map(|g| (g.home, g.away))
                .collect(),
            Stage::Playoffs => self.playoff_round(),
            _ => Vec::new(),
        }
    }

    pub fn opponent(&self, team: usize) -> Option<usize> {
        self.upcoming().into_iter().find_map(|(h, a)| {
            if h == team {
                Some(a)
            } else if a == team {
                Some(h)
            } else {
                None
            }
        })
    }

    pub fn scouting(&self, team: usize) -> Option<ScoutingReport> {
        let o = self.opponent(team)?;
        Some(training::scouting_report(
            o,
            &self.teams[o].tendencies,
            &self.roster(o),
            self.progress(),
        ))
    }

    // ---- The season ----

    fn game_seed(&self, key: u64) -> u64 {
        splitmix64(self.seed ^ GAMES ^ key)
    }

    /// Plays the next week (or playoff round). Returns the indices of its
    /// games in `results`.
    pub fn sim_week(&mut self) -> Result<Vec<usize>, String> {
        self.start_week()?;
        self.finish_week(None)
    }

    /// Step 1 of a week: training. The games wait for
    /// [`Run::finish_week`], so the human team's can be watched first
    /// ([`Run::human_game`]). Does nothing if the week has started.
    pub fn start_week(&mut self) -> Result<(), String> {
        match self.stage {
            Stage::Draft => return Err("finish the draft first".into()),
            Stage::Done => return Err("the season is over".into()),
            _ => {}
        }
        if self.pending.is_some() {
            return Ok(());
        }
        let games = self.upcoming();
        let label = self.week_label();
        let round = (self.stage == Stage::Playoffs).then_some(self.round());
        let key_base = match round {
            Some(r) => 1000 + u64::from(r) * 16,
            None => self.week as u64 * 16,
        };
        let playing: Vec<usize> = games.iter().flat_map(|&(h, a)| [h, a]).collect();
        let mut practice = Pcg32::derive(self.seed, PRACTICE ^ key_base);
        let mut report = None;
        let progress = self.progress();
        for &t in &playing {
            let opponent = self.opponent(t).expect("playing teams have opponents");
            if Some(t) != self.human {
                let told = self.game_plans.get(t).copied().flatten();
                let game_plan = told.unwrap_or_else(|| {
                    training::game_plan_advised(&self.teams[opponent].tendencies, progress)
                });
                self.teams[t].training = training::cpu_plan(&self.roster(t), game_plan);
            } else {
                self.teams[t].training = self.week_plan(t);
            }
            let mut plan = self.teams[t].training.clone();
            // With injuries and fatigue off, intensity would only add
            // growth: every team practices at normal intensity.
            if !self.injuries && !self.fatigue {
                plan.intensity = training::Intensity::Normal;
            }
            self.teams[t].prepared = plan
                .game_plan
                .then(|| training::best_install(&self.teams[opponent].tendencies));
            let ids = self.teams[t].roster.clone();
            let human = Some(t) == self.human;
            let before: Vec<(u32, crate::ratings::Ratings, u8)> = if human {
                self.roster(t)
                    .iter()
                    .map(|p| (p.id, p.ratings, p.ovr()))
                    .collect()
            } else {
                Vec::new()
            };
            let mut unlocked = Vec::new();
            {
                let mut mine: Vec<&mut Player> = self
                    .players
                    .iter_mut()
                    .filter(|p| ids.contains(&p.id))
                    .collect();
                unlocked.extend(training::train(&mut mine, &plan));
            }
            let mut mine = PracticeReport::default();
            if human {
                mine.focus = Some(plan.focus.iter().take(plan.points()).copied().collect());
                mine.growth = training::growth(&before, &self.roster(t));
                mine.moves = unlocked.clone();
            }
            for (id, m) in unlocked {
                let p = self.player(id).expect("trained players exist");
                let line = format!(
                    "{label}: {} ({}) learned the {}",
                    p.name,
                    self.tag(p),
                    m.label()
                );
                self.news.push(line);
            }
            if self.injuries {
                let hurt =
                    training::practice_injuries(&self.roster(t), plan.intensity, &mut practice);
                if human {
                    mine.hurt = hurt.clone();
                }
                for id in hurt {
                    let p = self.player_mut(id).expect("roster ids exist");
                    p.out = 1;
                    let p = self.player(id).expect("roster ids exist");
                    let line = format!(
                        "{label}: {} ({}) hurt in practice, out this week",
                        p.name,
                        self.tag(p)
                    );
                    self.news.push(line);
                }
            }
            if human {
                report = Some(mine);
            }
        }
        let sitting = self
            .players
            .iter()
            .filter(|p| p.out > 0)
            .map(|p| p.id)
            .collect();
        self.pending = Some(Pending {
            games,
            round,
            key_base,
            label,
            sitting,
            report,
            shown: Vec::new(),
        });
        Ok(())
    }

    /// Plays game `k` of the week now, and shows its box score: any game but
    /// the human team's. The week records this same result when it's
    /// finished. Starts the week if it hasn't been.
    pub fn sim_game(&mut self, k: usize) -> Result<GameResult, String> {
        self.start_week()?;
        let pending = self.pending.as_ref().expect("just started");
        let &(home, away) = pending.games.get(k).ok_or("no such game this week")?;
        if self.human_game_index(&pending.games) == Some(k) {
            return Err("that's your team's game".into());
        }
        let (round, key) = (pending.round, pending.key_base + k as u64);
        let b = match self.played.iter().find(|p| p.0 == key) {
            Some((_, b)) => b.clone(),
            None => {
                let b = self.box_score(home, away, round, key);
                self.played.push((key, b.clone()));
                b
            }
        };
        let pending = self.pending.as_mut().expect("just started");
        if pending.shown.iter().all(|s| s.game != k) {
            pending.shown.push(Shown {
                game: k,
                score: b.score,
                periods: b.periods,
            });
        }
        Ok(self.result(home, away, round, self.game_seed(key), b))
    }

    /// The human team's starters hurt in this week's practice, each with
    /// who starts in his place.
    pub fn starters_hurt(&self) -> Vec<(u32, Option<u32>)> {
        let report = self.pending.as_ref().and_then(|p| p.report.as_ref());
        let (Some(team), Some(report)) = (self.human, report) else {
            return Vec::new();
        };
        let hurt = &report.hurt;
        let roster = self.roster(team);
        let mut out = Vec::new();
        for position in Position::ALL {
            let order = depth::order(&self.teams[team].depth, &roster, position);
            let healthy = |id: &u32| self.player(*id).is_some_and(|p| p.out == 0);
            let n = depth::starting(position);
            let fit = |id: &&u32| healthy(id) || hurt.contains(id);
            let before: Vec<u32> = order.iter().filter(fit).take(n).copied().collect();
            let mut new = order
                .iter()
                .filter(|id| healthy(id))
                .take(n)
                .filter(|id| !before.contains(id))
                .copied();
            for &id in before.iter().filter(|id| hurt.contains(id)) {
                out.push((id, new.next()));
            }
        }
        out
    }

    /// The human team's game this week, set up exactly as the headless
    /// sim plays it: (its index in the week, home, away, the game). `None`
    /// before [`Run::start_week`] or when the human team isn't playing.
    pub fn human_game(&self) -> Option<(usize, usize, usize, Game)> {
        let pending = self.pending.as_ref()?;
        let human = self.human?;
        let k = pending
            .games
            .iter()
            .position(|&(h, a)| h == human || a == human)?;
        self.pending_game(k)
    }

    /// Game `k` of the started week, set up exactly as the headless sim
    /// plays it (so watching it, with no coach, shows the result the week
    /// will record): (k, home, away, the game). `None` before
    /// [`Run::start_week`] or past the week's games.
    pub fn pending_game(&self, k: usize) -> Option<(usize, usize, usize, Game)> {
        let pending = self.pending.as_ref()?;
        let &(home, away) = pending.games.get(k)?;
        let (squads, config) = self.matchup(home, away, pending.round.is_some());
        let seed = self.game_seed(pending.key_base + k as u64);
        Some((k, home, away, Game::new(seed, squads, config)))
    }

    /// Steps 2 and 3 of a week: the games (the human team's from
    /// `watched`, if it was watched), injuries and stats. Starts the week
    /// first if it hasn't been. Returns the indices of its games in
    /// `results`.
    pub fn finish_week(&mut self, watched: Option<BoxScore>) -> Result<Vec<usize>, String> {
        self.start_week()?;
        let Pending {
            games,
            round,
            key_base,
            label,
            sitting,
            report,
            shown: _,
        } = self.pending.take().expect("started above");
        self.practiced = report;
        let human = self.human_game_index(&games);
        let mut watched = watched;
        let mut played = std::mem::take(&mut self.played);
        let mut indices = Vec::new();
        let mut best: Vec<WeekPlay> = Vec::new();
        for (k, &(home, away)) in games.iter().enumerate() {
            let key = key_base + k as u64;
            let b = match watched.take_if(|_| Some(k) == human) {
                Some(b) => b,
                None => match played.iter().position(|p| p.0 == key) {
                    Some(i) => played.swap_remove(i).1,
                    None => self.box_score(home, away, round, key),
                },
            };
            let seed = self.game_seed(key);
            best.extend(b.saved.iter().map(|s| WeekPlay {
                week: self.week,
                round,
                label: label.clone(),
                home,
                away,
                team: [home, away][s.record.by.unwrap_or(s.record.team).min(1)],
                play: s.clone(),
            }));
            indices.push(self.results.len());
            self.results.push(self.result(home, away, round, seed, b));
        }
        self.keep_plays(best);
        for id in sitting {
            if let Some(p) = self.player_mut(id) {
                p.out = p.out.saturating_sub(1);
            }
        }
        for &i in &indices {
            let r = self.results[i].clone();
            for inj in &r.injuries {
                let team = [r.home, r.away][inj.team];
                let weeks = inj.weeks;
                if let Some(p) = self.player_mut(inj.id) {
                    p.out = p.out.max(weeks);
                }
                let p = self.player(inj.id).expect("injured players exist");
                let how_long = match weeks {
                    0 => "for the rest of the game".to_string(),
                    1 => "1 week".to_string(),
                    n => format!("{n} weeks"),
                };
                let line = format!(
                    "{label}: {} ({}, {}) out {how_long}",
                    p.name,
                    p.position_label(),
                    self.teams[team].abbr
                );
                self.news.push(line);
            }
            let book = if round.is_some() {
                &mut self.postseason
            } else {
                &mut self.season
            };
            for side in &r.players {
                stats::add_game(book, side);
            }
        }
        self.advance();
        Ok(indices)
    }

    fn human_game_index(&self, games: &[(usize, usize)]) -> Option<usize> {
        let h = self.human?;
        games.iter().position(|&(a, b)| a == h || b == h)
    }

    /// Plays weeks until the regular season is over.
    pub fn sim_to_playoffs(&mut self) -> Result<(), String> {
        if self.stage == Stage::Draft {
            self.auto_draft();
        }
        while self.stage == Stage::Regular {
            self.sim_week()?;
        }
        Ok(())
    }

    /// The last week's (or playoff round's) best players, league-wide and
    /// for each team that played.
    pub fn players_of_week(&self) -> Option<WeekHonors> {
        let last = self.results.last()?;
        Some(self.honors_of(last.week, last.round))
    }

    /// The last week, as the human team's (a spectator's has no game), or
    /// `None` before the first game.
    pub fn last_week(&self) -> Option<LastWeek> {
        let last = self.results.last()?;
        let (week, round) = (last.week, last.round);
        let mine = |t: usize| Some(t) == self.human;
        let seeds = match (round, self.human) {
            (None, Some(team)) => {
                [week, week + 1].map(|w| self.seed_in(&self.seeds_through(w), team))
            }
            _ => [None; 2],
        };
        Some(LastWeek {
            label: self.label_of(week, round),
            week,
            round,
            game: self
                .results
                .iter()
                .position(|g| g.week == week && g.round == round && (mine(g.home) || mine(g.away))),
            seeds,
            report: self.practiced.clone(),
        })
    }

    fn label_of(&self, week: usize, round: Option<u8>) -> String {
        match round {
            Some(r) => self.config.round_label(usize::from(r)),
            None => format!("Week {}", week + 1),
        }
    }

    /// `team`'s seed (from 1) in its conference, from everyone's `seeds`.
    fn seed_in(&self, seeds: &[usize], team: usize) -> Option<usize> {
        let at = seeds.iter().position(|&t| t == team)?;
        Some(at % self.config.conference_seeds().max(1) + 1)
    }

    /// The playoff seeds: the real ones once they're set, and until then
    /// what they'd be if the season ended today.
    pub fn projected_seeds(&self) -> Vec<usize> {
        if self.seeds.is_empty() {
            self.seeds_through(usize::MAX)
        } else {
            self.seeds.clone()
        }
    }

    /// Every week's (and playoff round's) honors so far, in order, from the
    /// box scores.
    pub fn weekly_honors(&self) -> Vec<WeekHonors> {
        let mut weeks: Vec<(usize, Option<u8>)> =
            self.results.iter().map(|g| (g.week, g.round)).collect();
        weeks.dedup();
        weeks
            .into_iter()
            .map(|(week, round)| self.honors_of(week, round))
            .collect()
    }

    fn honors_of(&self, week: usize, round: Option<u8>) -> WeekHonors {
        let games: Vec<&GameResult> = self
            .results
            .iter()
            .filter(|g| g.week == week && g.round == round)
            .collect();
        let label = self.label_of(week, round);
        struct Scored {
            score: f32,
            id: u32,
            line: PlayerLine,
            defense: bool,
        }
        let scored = |side: &[PlayerLine]| -> Vec<Scored> {
            side.iter()
                .filter_map(|l| {
                    let p = self.player(l.id)?;
                    Some(Scored {
                        score: stats::week_score(p.position, l),
                        id: l.id,
                        line: *l,
                        defense: matches!(
                            p.position,
                            Position::Dl | Position::Lb | Position::Cb | Position::S
                        ),
                    })
                })
                .collect()
        };
        let best = |all: &mut dyn Iterator<Item = &Scored>| {
            all.filter(|x| x.score > 0.0)
                .max_by(|a, b| a.score.total_cmp(&b.score).then(b.id.cmp(&a.id)))
                .map(|x| (x.id, x.line))
        };
        let everyone: Vec<Scored> = games
            .iter()
            .flat_map(|g| g.players.iter().flat_map(|side| scored(side)))
            .collect();
        let mut league = Vec::new();
        type Keep = fn(&Scored) -> bool;
        let picks: [(&'static str, Keep); 2] =
            [("Offense", |x| !x.defense), ("Defense", |x| x.defense)];
        for (award, keep) in picks {
            if let Some((id, l)) = best(&mut everyone.iter().filter(|x| keep(x))) {
                league.push((award, id, l));
            }
        }
        let mut teams = Vec::new();
        for g in &games {
            for (side, team) in [g.home, g.away].into_iter().enumerate() {
                if let Some((id, l)) = best(&mut scored(&g.players[side]).iter()) {
                    teams.push((team, id, l));
                }
            }
        }
        teams.sort_by_key(|x| x.0);
        WeekHonors {
            label,
            league,
            teams,
        }
    }

    /// Plays weeks until the season is over.
    pub fn sim_to_end(&mut self) -> Result<(), String> {
        if self.stage == Stage::Draft {
            self.auto_draft();
        }
        while self.stage != Stage::Done {
            self.sim_week()?;
        }
        Ok(())
    }

    /// The game `home` v `away` with this week's lineups and plans.
    pub fn matchup(&self, home: usize, away: usize, playoff: bool) -> ([Squad; 2], GameConfig) {
        let squads = [self.squad(home, Some(away)), self.squad(away, Some(home))];
        let (h, a) = (&self.teams[home], &self.teams[away]);
        let config = GameConfig {
            playoff,
            modes: [CallMode::Smart; 2],
            tendencies: [h.tendencies, a.tendencies],
            aggression: [h.aggression, a.aggression],
            coach: None,
            wear: Wear {
                fatigue: self.fatigue,
                injuries: self.injuries,
                fresh: [h.training.intensity.fresh(), a.training.intensity.fresh()],
            },
            highlights: true,
            // The final is on a neutral field.
            home: if playoff && self.round() + 1 >= self.rounds() {
                0.0
            } else {
                1.0
            },
        };
        (squads, config)
    }

    fn box_score(&self, home: usize, away: usize, round: Option<u8>, key: u64) -> BoxScore {
        let (squads, config) = self.matchup(home, away, round.is_some());
        Game::new(self.game_seed(key), squads, config).play_out()
    }

    /// Adds a week's plays: its best `WEEK_PLAYS` stay as the plays of the
    /// week, and the season's best `SEASON_PLAYS` stay too.
    fn keep_plays(&mut self, mut week: Vec<WeekPlay>) {
        let by_rating = |a: &WeekPlay, b: &WeekPlay| b.play.rating.total_cmp(&a.play.rating);
        week.sort_by(by_rating);
        week.truncate(WEEK_PLAYS);
        // Plays an older engine saved can't be watched any more.
        self.plays.retain(|p| p.play.engine == sim::saved::ENGINE);
        let mut all: Vec<WeekPlay> = self.plays.drain(..).chain(week.iter().cloned()).collect();
        all.sort_by(by_rating);
        let mut kept: Vec<WeekPlay> = all.iter().take(SEASON_PLAYS).cloned().collect();
        for p in week {
            if !kept.contains(&p) {
                kept.push(p);
            }
        }
        kept.sort_by(by_rating);
        self.plays = kept;
    }

    /// The plays of the last week played (best first).
    pub fn week_plays(&self) -> Vec<&WeekPlay> {
        let Some(last) = self.results.last() else {
            return Vec::new();
        };
        self.plays
            .iter()
            .filter(|p| p.week == last.week && p.round == last.round)
            .collect()
    }

    /// The season's best plays so far (best first).
    pub fn season_plays(&self) -> Vec<&WeekPlay> {
        self.plays.iter().take(SEASON_PLAYS).collect()
    }

    fn result(
        &self,
        home: usize,
        away: usize,
        round: Option<u8>,
        seed: u64,
        b: BoxScore,
    ) -> GameResult {
        GameResult {
            week: self.week,
            round,
            home,
            away,
            seed,
            score: b.score,
            periods: b.periods,
            stats: b.stats,
            players: b.players,
            injuries: b.injuries,
            snaps: sim::analytics::pack(&b.snaps),
        }
    }

    fn tag(&self, p: &Player) -> String {
        match p.team {
            Some(t) => format!("{}, {}", p.position_label(), self.teams[t].abbr),
            None => p.position_label().to_string(),
        }
    }

    pub fn week_label(&self) -> String {
        match self.stage {
            Stage::Playoffs => self.config.round_label(usize::from(self.round())),
            _ => format!("Week {}", self.week + 1),
        }
    }

    fn rounds(&self) -> u8 {
        self.config.playoff_rounds() as u8
    }

    /// The playoff round being played (0 the first).
    pub fn round(&self) -> u8 {
        self.results
            .iter()
            .filter_map(|r| r.round)
            .max()
            .map_or(0, |r| {
                let games = self.results.iter().filter(|g| g.round == Some(r)).count();
                let of = self.config.playoff_games();
                if games >= of.get(usize::from(r)).copied().unwrap_or(1) {
                    r + 1
                } else {
                    r
                }
            })
    }

    /// Whether `team` is still in the playoffs: seeded, and not beaten.
    pub fn alive(&self, team: usize) -> bool {
        self.seeds.contains(&team)
            && !self.results.iter().any(|g| {
                g.round.is_some()
                    && (g.home == team || g.away == team)
                    && g.winner().is_some_and(|w| w != team)
            })
    }

    /// This round's playoff games: (home, away), the better seed at home.
    /// A conference's top seeds may have a bye (`LeagueConfig::byes`).
    fn playoff_round(&self) -> Vec<(usize, usize)> {
        let brackets: Vec<Vec<usize>> = self
            .seeds
            .chunks(self.config.conference_seeds().max(1))
            .map(|c| c.iter().copied().filter(|&t| self.alive(t)).collect())
            .collect();
        if brackets.len() == 2 && brackets.iter().all(|b| b.len() == 1) {
            let champions = brackets.iter().map(|b| b[0]).collect();
            let ranked = self.rank(&self.records(usize::MAX), champions, usize::MAX);
            return vec![(ranked[0], ranked[1])];
        }
        brackets
            .iter()
            .flat_map(|alive| {
                let playing = &alive[LeagueConfig::byes(alive.len())..];
                let n = playing.len();
                (0..n / 2).map(move |i| (playing[i], playing[n - 1 - i]))
            })
            .collect()
    }

    fn advance(&mut self) {
        match self.stage {
            Stage::Regular => {
                self.week += 1;
                if self.week >= self.schedule.weeks() {
                    self.seeds = self.seeds_through(usize::MAX);
                    let names: Vec<String> = self
                        .seeds
                        .chunks(self.config.conference_seeds())
                        .map(|c| {
                            let c: Vec<&str> =
                                c.iter().map(|&t| self.teams[t].abbr.as_str()).collect();
                            c.join(", ")
                        })
                        .collect();
                    self.news
                        .push(format!("Playoff seeds: {}", names.join(" | ")));
                    self.stage = Stage::Playoffs;
                }
            }
            Stage::Playoffs => {
                let last = self
                    .results
                    .iter()
                    .rev()
                    .find(|r| r.round.is_some())
                    .cloned();
                if self.round() >= self.rounds()
                    && let Some(final_game) = last
                {
                    let champ = final_game.winner().expect("playoff games have a winner");
                    self.champion = Some(champ);
                    self.news.push(format!(
                        "{} win the championship!",
                        self.teams[champ].name()
                    ));
                    self.stage = Stage::Done;
                    self.awards = Some(self.compute_awards());
                }
            }
            _ => {}
        }
    }

    fn compute_awards(&self) -> Awards {
        let table = self.standings();
        let mut wins = vec![0.0; self.teams.len()];
        for s in &table {
            wins[s.team] = s.wins as f32 + 0.5 * s.ties as f32;
        }
        let mut snaps = vec![(0u32, 0u32); self.teams.len()];
        for r in self.results.iter().filter(|r| r.round.is_none()) {
            for (side, team) in [r.home, r.away].into_iter().enumerate() {
                let o = r.players[side]
                    .iter()
                    .map(|l| l.snaps_offense)
                    .max()
                    .unwrap_or(0);
                let d = r.players[side]
                    .iter()
                    .map(|l| l.snaps_defense)
                    .max()
                    .unwrap_or(0);
                snaps[team].0 += o;
                snaps[team].1 += d;
            }
        }
        stats::awards(&self.season, &self.players, &wins, &snaps)
    }

    // ---- Standings ----

    pub fn division_of(&self, team: usize) -> usize {
        self.schedule
            .divisions
            .iter()
            .position(|d| d.contains(&team))
            .unwrap_or(0)
    }

    /// The regular-season games of the first `through` weeks.
    fn season_games(&self, through: usize) -> impl Iterator<Item = &GameResult> {
        self.results
            .iter()
            .filter(move |r| r.round.is_none() && r.week < through)
    }

    fn records(&self, through: usize) -> Vec<Standing> {
        let mut table: Vec<Standing> = (0..self.teams.len())
            .map(|t| Standing {
                team: t,
                division: self.division_of(t),
                ..Default::default()
            })
            .collect();
        for r in self.season_games(through) {
            let same = self.division_of(r.home) == self.division_of(r.away);
            for (side, t) in [r.home, r.away].into_iter().enumerate() {
                let (mine, theirs) = (r.score[side], r.score[1 - side]);
                let s = &mut table[t];
                s.points_for += u32::from(mine);
                s.points_against += u32::from(theirs);
                let (w, l, d) = match mine.cmp(&theirs) {
                    std::cmp::Ordering::Greater => (1, 0, 0),
                    std::cmp::Ordering::Less => (0, 1, 0),
                    std::cmp::Ordering::Equal => (0, 0, 1),
                };
                s.wins += w;
                s.losses += l;
                s.ties += d;
                let kind = if w == 1 {
                    'W'
                } else if l == 1 {
                    'L'
                } else {
                    'T'
                };
                let run = match s.streak.strip_prefix(kind) {
                    Some(n) => n.parse::<u32>().unwrap_or(0) + 1,
                    None => 1,
                };
                s.streak = format!("{kind}{run}");
                if same {
                    s.division_wins += w;
                    s.division_losses += l;
                    s.division_ties += d;
                }
            }
        }
        table
    }

    /// Win share in games among `group`.
    fn head_to_head(&self, team: usize, group: &[usize], through: usize) -> f32 {
        let (mut w, mut n) = (0.0, 0.0);
        for r in self.season_games(through) {
            let side = if r.home == team && group.contains(&r.away) {
                0
            } else if r.away == team && group.contains(&r.home) {
                1
            } else {
                continue;
            };
            n += 1.0;
            w += match r.score[side].cmp(&r.score[1 - side]) {
                std::cmp::Ordering::Greater => 1.0,
                std::cmp::Ordering::Equal => 0.5,
                std::cmp::Ordering::Less => 0.0,
            };
        }
        if n == 0.0 { 0.5 } else { w / n }
    }

    /// Ranks `teams` best first by `table`, the records after `through`
    /// weeks (the tiebreaks in the module header).
    fn rank(&self, table: &[Standing], mut teams: Vec<usize>, through: usize) -> Vec<usize> {
        let coin = |t: usize| splitmix64(self.seed ^ COIN ^ t as u64);
        teams.sort_by(|&a, &b| table[b].pct().total_cmp(&table[a].pct()));
        let mut out = Vec::new();
        let mut i = 0;
        while i < teams.len() {
            let pct = table[teams[i]].pct();
            let tied: Vec<usize> = teams[i..]
                .iter()
                .copied()
                .take_while(|&t| table[t].pct() == pct)
                .collect();
            let mut group = tied.clone();
            group.sort_by(|&a, &b| {
                self.head_to_head(b, &tied, through)
                    .total_cmp(&self.head_to_head(a, &tied, through))
                    .then(table[b].diff().cmp(&table[a].diff()))
                    .then(coin(a).cmp(&coin(b)))
            });
            i += tied.len();
            out.extend(group);
        }
        out
    }

    /// Every team, best first. Level teams from one division are in the
    /// order that decides the division (their games against each other, not
    /// against everyone level with them), so its leader is always on top.
    pub fn standings(&self) -> Vec<Standing> {
        let table = self.records(usize::MAX);
        let mut order = self.rank(&table, (0..self.teams.len()).collect(), usize::MAX);
        for division in &self.schedule.divisions {
            let spots: Vec<usize> = (0..order.len())
                .filter(|&i| division.contains(&order[i]))
                .collect();
            let ranked = self.rank(&table, division.clone(), usize::MAX);
            for (i, t) in spots.into_iter().zip(ranked) {
                order[i] = t;
            }
        }
        order.into_iter().map(|t| table[t].clone()).collect()
    }

    /// The playoff seeds on the records after `through` weeks: one
    /// conference's, then the other's.
    fn seeds_through(&self, through: usize) -> Vec<usize> {
        let table = self.records(through);
        let size = self.config.divisions / self.config.conferences;
        self.schedule
            .divisions
            .chunks(size)
            .flat_map(|conference| {
                let winners = conference
                    .iter()
                    .map(|d| self.rank(&table, d.clone(), through)[0])
                    .collect();
                let mut seeds = self.rank(&table, winners, through);
                let rest = conference
                    .iter()
                    .flatten()
                    .copied()
                    .filter(|t| !seeds.contains(t))
                    .collect();
                seeds.extend(self.rank(&table, rest, through));
                seeds.truncate(self.config.conference_seeds());
                seeds
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_divisions_leader_is_first_of_it_in_the_standings() {
        for seed in 1..=1 {
            let mut run = Run::new(seed, None);
            run.auto_draft();
            while run.stage == Stage::Regular {
                run.sim_week().unwrap();
                let table = run.records(usize::MAX);
                let all = run.standings();
                assert!(all.windows(2).all(|w| w[0].pct() >= w[1].pct()));
                for division in &run.schedule.divisions {
                    let first = all.iter().find(|s| division.contains(&s.team));
                    let leader = run.rank(&table, division.clone(), usize::MAX)[0];
                    assert_eq!(first.map(|s| s.team), Some(leader));
                }
            }
        }
    }

    #[test]
    fn draft_grades_come_after_the_draft_and_stay_put() {
        let mut run = Run::new(5, None);
        assert!(run.draft_grades().is_empty());
        run.auto_draft();
        let grades = run.draft_grades();
        assert_eq!(grades.len(), run.teams.len());
        assert!(grades.windows(2).all(|w| w[0].gain >= w[1].gain));
        for _ in 0..3 {
            run.sim_week().unwrap();
        }
        let wr = run
            .roster(0)
            .into_iter()
            .find(|p| p.position == Position::Wr);
        let wr = wr.unwrap().id;
        run.set_position(0, wr, "TE").unwrap();
        assert_eq!(run.draft_grades(), grades, "practice and moves don't count");
    }

    #[test]
    fn kickers_and_punters_go_late_and_only_as_upgrades() {
        let (mut taken, mut early) = (0, 0);
        for seed in 1..=6 {
            let mut run = Run::new(seed, None);
            run.auto_draft();
            for pick in &run.draft.picks {
                let p = run.player(pick.player).unwrap();
                if matches!(p.position, Position::K | Position::P) {
                    taken += 1;
                    early += usize::from(pick.round <= 3);
                }
            }
        }
        eprintln!("specialists drafted: {taken} in 6 drafts, {early} in rounds 1-3");
        assert!((6..=50).contains(&taken), "{taken}");
        assert!(
            early * 4 <= taken,
            "{early} of {taken} in the first three rounds"
        );
    }

    #[test]
    fn every_league_size_and_draft_runs_to_a_champion() {
        for (teams, rounds, games, playoffs) in [
            (8, 4, None, None),
            (16, 15, None, None),
            (8, 4, Some(6), Some(2)),
            (32, 4, Some(6), None),
            (10, 1, Some(5), Some(7)),
            (22, 3, Some(9), Some(12)),
            (38, 2, Some(7), Some(6)),
        ] {
            let config = LeagueConfig::custom(teams, rounds, games, playoffs).unwrap();
            let mut run = Run::with_config(5, Some(1), config);
            run.fatigue = false;
            run.auto_draft();
            for t in 0..teams {
                assert_eq!(run.roster(t).len(), 40 + rounds, "team {t}");
            }
            let mut labels = Vec::new();
            let mut weeks = 0;
            while run.stage != Stage::Done {
                if run.stage == Stage::Regular {
                    weeks += 1;
                }
                if run.stage == Stage::Playoffs {
                    labels.push(run.week_label());
                }
                run.sim_week().unwrap();
            }
            assert!(run.champion.is_some());
            labels.dedup();
            let want: &[&str] = if teams == 32 {
                &[
                    "Wild Card Round",
                    "Divisional Round",
                    "Conference Championships",
                    "Final",
                ]
            } else if teams == 38 {
                &["Divisional Round", "Conference Championships", "Final"]
            } else if teams == 22 {
                &["Round 1", "Quarterfinals", "Semifinals", "Final"]
            } else if teams == 16 || teams == 10 {
                &["Quarterfinals", "Semifinals", "Final"]
            } else if playoffs == Some(2) {
                &["Final"]
            } else {
                &["Semifinals", "Final"]
            };
            assert_eq!(labels, want);
            assert_eq!(weeks, run.config.regular_season_games());
            assert_eq!(run.seeds.len(), run.config.playoff_teams);
            let games = |r: usize| {
                let of = |g: &&GameResult| g.round == Some(r as u8);
                run.results.iter().filter(of).count()
            };
            let played: Vec<usize> = (0..run.config.playoff_rounds()).map(games).collect();
            assert_eq!(played, run.config.playoff_games());
            let awards = run.awards.as_ref().unwrap();
            let named = [&awards.all_league, &awards.second_team, &awards.third_team]
                .iter()
                .filter(|t| t.len() == 24)
                .count();
            assert_eq!(named, stats::all_league_teams(teams));
            if teams == 32 {
                check_conference_bracket(&run);
            }
        }
    }

    /// Seven seeds a conference, its division winners on top; the first
    /// seed rests, then hosts the worst seed left.
    fn check_conference_bracket(run: &Run) {
        let conference = |t: usize| run.config.conference_of(run.division_of(t));
        for (c, seeds) in run.seeds.chunks(7).enumerate() {
            assert!(seeds.iter().all(|&t| conference(t) == c), "{seeds:?}");
            let mut divisions: Vec<usize> =
                seeds[..4].iter().map(|&t| run.division_of(t)).collect();
            divisions.sort_unstable();
            divisions.dedup();
            assert_eq!(divisions.len(), 4, "four division winners first");
            let game = |round: u8, t: usize| {
                let of = |g: &&GameResult| g.round == Some(round) && (g.home == t || g.away == t);
                run.results.iter().find(of)
            };
            assert!(game(0, seeds[0]).is_none(), "the first seed has a bye");
            for (hi, lo) in [(1, 6), (2, 5), (3, 4)] {
                let g = game(0, seeds[hi]).expect("plays the wild card round");
                assert_eq!((g.home, g.away), (seeds[hi], seeds[lo]));
            }
            let lowest = seeds[1..]
                .iter()
                .rev()
                .find(|&&t| game(0, t).and_then(GameResult::winner) == Some(t))
                .unwrap();
            let g = game(1, seeds[0]).unwrap();
            assert_eq!((g.home, g.away), (seeds[0], *lowest));
        }
        let last = run.results.last().unwrap();
        assert_ne!(conference(last.home), conference(last.away));
    }

    #[test]
    fn a_draft_from_nothing_fills_every_roster() {
        for (teams, rounds, seed) in [(8, 4, 1), (12, 9, 2), (32, 15, 3)] {
            let config = LeagueConfig {
                empty_rosters: true,
                ..LeagueConfig::sized(teams, rounds).unwrap()
            };
            let mut run = Run::with_config(seed, Some(0), config);
            assert!(run.teams.iter().all(|t| t.roster.is_empty()));
            assert_eq!(run.pool().len(), run.players.len());
            // The human hoards quarterbacks, then takes whoever he can.
            let mut refused = 0;
            while run.stage == Stage::Draft {
                run.draft_until_human();
                if run.stage != Stage::Draft {
                    break;
                }
                let pool: Vec<u32> = run.pool().iter().map(|p| p.id).collect();
                let qb = run
                    .pool()
                    .iter()
                    .find(|p| p.position == Position::Qb)
                    .map(|p| p.id);
                let took = qb
                    .into_iter()
                    .chain(pool)
                    .any(|id| match run.draft_pick(id) {
                        Ok(_) => true,
                        Err(_) => {
                            refused += 1;
                            false
                        }
                    });
                assert!(took, "nobody he can take");
            }
            assert!(refused > 0);
            for t in 0..teams {
                let roster = run.roster(t);
                assert_eq!(roster.len(), team::BASE_SIZE + rounds, "team {t}");
                for (p, n) in team::BASE {
                    let have = roster.iter().filter(|x| x.position == p).count();
                    assert!(have >= n && have <= team::cap(p), "team {t}: {have} {p:?}");
                }
            }
            // The teams the CPU built are close to each other.
            let s: Vec<f32> = (1..teams)
                .map(|t| team::strength(run.roster(t).into_iter()))
                .collect();
            let (lo, hi) = s
                .iter()
                .fold((f32::MAX, f32::MIN), |(lo, hi), &x| (lo.min(x), hi.max(x)));
            println!("{teams} teams: strength {lo:.1} to {hi:.1}");
            assert!(hi - lo < 9.0, "strengths {s:?}");
            run.sim_week().unwrap();
        }
    }

    #[test]
    fn a_full_run_goes_from_the_draft_to_a_champion() {
        let mut run = Run::new(11, Some(0));
        let made = run.draft_until_human();
        assert_eq!(run.draft.on_clock(), Some(0));
        assert_eq!(made.len(), run.draft.picks.len());
        let pick = run.suggest().unwrap();
        run.draft_pick(pick).unwrap();
        assert!(run.draft_pick(pick).is_err(), "not our turn, or taken");
        run.auto_draft();
        assert_eq!(run.stage, Stage::Regular);
        for t in &run.teams {
            assert_eq!(t.roster.len(), 40 + run.config.draft_rounds, "{}", t.abbr);
        }
        // Save mid-season and pick up from the save.
        run.sim_week().unwrap();
        let saved = run.save();
        let mut resumed = Run::load(&saved).unwrap();
        assert_eq!(resumed, run);
        run.sim_to_end().unwrap();
        resumed.sim_to_end().unwrap();
        assert_eq!(
            run.champion, resumed.champion,
            "a run replays from its save"
        );
        assert_eq!(run.stage, Stage::Done);
        assert_eq!(run.results.len(), 84 + 3);
        let champ = run.champion.unwrap();
        assert!(run.seeds.contains(&champ));
        let awards = run.awards.as_ref().unwrap();
        assert!(awards.mvp.is_some() && awards.defensive_player.is_some());
        // Twelve teams name one All-League team.
        assert_eq!(awards.all_league.len(), 24);
        assert!(awards.second_team.is_empty() && awards.third_team.is_empty());
        // The best offense is the Offensive Player of the Year, the MVP or
        // not: the winner leads his position, and no skill player beats him.
        let best = |of: &[Position]| {
            run.season
                .values()
                .filter(|l| run.player(l.id).is_some_and(|p| of.contains(&p.position)))
                .map(stats::offense_score)
                .fold(0.0, f32::max)
        };
        let id = awards.offensive_player.unwrap();
        let won = stats::offense_score(&run.season[&id]);
        assert!(won >= best(&[Position::Rb, Position::Wr, Position::Te]));
        assert_eq!(won, best(&[run.player(id).unwrap().position]));
        assert_eq!(awards.offensive_scores.len(), 5);
        assert!(awards.offensive_scores.windows(2).all(|w| w[0] >= w[1]));
        assert_eq!(awards.mvp_runners_up.len(), 4);
        assert_eq!(awards.mvp_scores.len(), 5);
        assert!(awards.mvp_scores.windows(2).all(|w| w[0] >= w[1]));
        // A save from before the scores gets them back, and the same MVP.
        let mut old = run.clone();
        let a = old.awards.as_mut().unwrap();
        a.mvp_scores.clear();
        a.mvp_runners_up.truncate(2);
        assert_eq!(Run::load(&old.save()).unwrap().awards, run.awards);
        // Every week and playoff round has its players of the week.
        let honors = run.weekly_honors();
        assert_eq!(honors.len(), 14 + 2);
        assert!(honors.iter().all(|h| h.league.len() == 2));
        assert_eq!(honors.last(), run.players_of_week().as_ref());
        // Linemen are picked by their blocking, which follows their OVR.
        let line: Vec<(f32, &PlayerLine)> = run
            .season
            .values()
            .filter(|l| l.pass_blocks + l.run_blocks > 500)
            .filter_map(|l| Some((f32::from(run.player(l.id)?.ovr()), l)))
            .collect();
        let n = line.len() as f32;
        let mean = |f: &dyn Fn(f32, &PlayerLine) -> f32| {
            line.iter().map(|(o, l)| f(*o, l)).sum::<f32>() / n
        };
        let (mo, ms) = (mean(&|o, _| o), mean(&|_, l| stats::block_score(l)));
        let cov = mean(&|o, l| (o - mo) * (stats::block_score(l) - ms));
        let r = cov
            / (mean(&|o, _| (o - mo).powi(2)) * mean(&|_, l| (stats::block_score(l) - ms).powi(2)))
                .sqrt();
        println!("OL: {n} regulars, mean score {ms:.0}, r with OVR {r:.2}");
        assert!(r > 0.3, "blocking follows OVR: {r}");
        let count = |s: &str| awards.all_league.iter().filter(|(p, _)| p == s).count();
        assert_eq!([count("OT"), count("OG"), count("C")], [2, 2, 1]);
        let table = run.standings();
        assert_eq!(table.iter().map(Standing::games).sum::<u32>(), 2 * 84);
        assert!(table[0].pct() >= table[11].pct());
    }

    #[test]
    fn a_watched_week_matches_the_headless_one() {
        let mut a = Run::new(12, Some(3));
        a.auto_draft();
        let mut b = a.clone();
        a.sim_week().unwrap();
        b.start_week().unwrap();
        // A save in the middle of the week picks up where it was.
        let mut b = Run::load(&b.save()).unwrap();
        let (_, home, away, mut game) = b.human_game().expect("the human team plays");
        assert!(home == 3 || away == 3);
        let watched = game.play_out();
        b.finish_week(Some(watched)).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn the_best_plays_are_kept_and_replay() {
        let mut run = Run::new(15, Some(1));
        run.auto_draft();
        for _ in 0..3 {
            run.sim_week().unwrap();
            let week = run.week_plays();
            assert!(
                !week.is_empty() && week.len() <= WEEK_PLAYS,
                "{} this week",
                week.len()
            );
            assert!(week.iter().all(|p| p.week + 1 == run.week));
        }
        assert!(run.plays.len() <= SEASON_PLAYS + WEEK_PLAYS);
        assert!(
            run.plays
                .windows(2)
                .all(|w| w[0].play.rating >= w[1].play.rating)
        );
        let back = Run::load(&run.save()).unwrap();
        for p in &back.plays {
            let mut replay = p.play.replay().expect("decodes");
            assert_eq!(
                replay.play.run().yards,
                p.play.record.yards,
                "{}",
                p.play.record.summary
            );
            assert!(p.team == p.home || p.team == p.away);
        }
    }

    #[test]
    fn last_week_tells_the_seed_and_the_practice() {
        let mut run = Run::new(5, Some(1));
        run.fatigue = false;
        run.auto_draft();
        assert!(run.last_week().is_none());
        let mut before = None;
        while run.stage == Stage::Regular {
            run.sim_week().unwrap();
            let last = run.last_week().unwrap();
            assert!(last.report.is_some());
            let g = &run.results[last.game.expect("no byes at this size")];
            assert!(g.week == last.week && (g.home == 1 || g.away == 1));
            // One week's seed after is the next one's before.
            if last.week > 0 {
                assert_eq!(last.seeds[0], before);
            }
            before = last.seeds[1];
        }
        // The projection ends as the real seeds.
        assert_eq!(run.projected_seeds(), run.seeds);
        let last = run.last_week().unwrap();
        assert_eq!(
            last.seeds[1],
            run.seeds.iter().position(|&t| t == 1).map(|i| i % run
                .config
                .conference_seeds()
                .max(1)
                + 1)
        );
        run.sim_week().unwrap();
        assert_eq!(run.last_week().unwrap().seeds, [None; 2]);
    }

    #[test]
    fn a_starter_hurt_in_practice_is_named_with_his_replacement() {
        let mut run = Run::new(5, Some(1));
        run.auto_draft();
        run.start_week().unwrap();
        // Hurt the top receiver and a backup by hand.
        let order = depth::order(&run.teams[1].depth, &run.roster(1), Position::Wr);
        let n = depth::starting(Position::Wr);
        for p in &mut run.players {
            p.out = u32::from(p.id == order[0] || p.id == order[n]) as _;
        }
        let report = run.pending.as_mut().unwrap().report.as_mut().unwrap();
        report.hurt = vec![order[0], order[n]];
        assert_eq!(run.starters_hurt(), [(order[0], Some(order[n + 1]))]);
    }

    #[test]
    fn a_player_moves_to_another_position() {
        let mut run = Run::new(16, Some(0));
        run.auto_draft();
        let wr = run
            .roster(0)
            .iter()
            .find(|p| p.position == Position::Wr)
            .unwrap()
            .id;
        run.set_depth(0, Position::Wr, vec![wr]).unwrap();
        run.set_position(0, wr, "RB").unwrap();
        let p = run.player(wr).unwrap();
        assert_eq!((p.position, p.position_label()), (Position::Rb, "RB"));
        assert_eq!(p.natural, Some((Position::Wr, None)), "he came in a WR");
        run.set_position(0, wr, "TE").unwrap();
        assert_eq!(run.player(wr).unwrap().natural, Some((Position::Wr, None)));
        run.set_position(0, wr, "WR").unwrap();
        assert_eq!(run.player(wr).unwrap().natural, None, "back home");
        run.set_position(0, wr, "RB").unwrap();
        assert!(
            !run.teams[0].depth.manual.contains_key(&Position::Wr),
            "off the WR order"
        );
        assert!(depth::order(&run.teams[0].depth, &run.roster(0), Position::Rb).contains(&wr));
        let ot = run
            .roster(0)
            .iter()
            .find(|p| p.position_label() == "OT")
            .unwrap()
            .id;
        run.set_position(0, ot, "OG").unwrap();
        assert_eq!(run.player(ot).unwrap().position_label(), "OG");
        assert!(run.set_position(0, ot, "OL").is_err());
        let theirs = run.roster(1)[0].id;
        assert!(run.set_position(0, theirs, "QB").is_err());
    }

    #[test]
    fn a_game_simmed_ahead_is_the_one_the_week_records() {
        let mut run = Run::new(14, Some(2));
        run.auto_draft();
        let mut plain = run.clone();
        let games = run.upcoming();
        let mine = games.iter().position(|&(h, a)| h == 2 || a == 2).unwrap();
        let k = (mine + 1) % games.len();
        assert!(run.sim_game(mine).is_err(), "not the human team's");
        let first = run.sim_game(k).unwrap();
        assert_eq!(run.sim_game(k).unwrap(), first);
        let shown = &run.pending.as_ref().unwrap().shown;
        assert_eq!((shown.len(), shown[0].score), (1, first.score));
        // Saved and loaded in between, it's still that game.
        let mut loaded = Run::load(&run.save()).unwrap();
        for r in [&mut run, &mut loaded, &mut plain] {
            r.sim_week().unwrap();
        }
        assert_eq!(run.results[k], first);
        assert_eq!(run.save(), plain.save());
        assert_eq!(loaded.save(), plain.save());
    }

    #[test]
    fn any_game_watched_shows_the_result_the_week_records() {
        let mut run = Run::new(14, Some(2));
        run.auto_draft();
        run.start_week().unwrap();
        let k = run
            .pending
            .as_ref()
            .unwrap()
            .games
            .iter()
            .position(|&(h, a)| h != 2 && a != 2)
            .expect("a game without the human team");
        let (_, home, away, mut game) = run.pending_game(k).unwrap();
        let watched = game.play_out();
        let games = run.finish_week(None).unwrap();
        let r = &run.results[games[k]];
        assert_eq!((r.home, r.away), (home, away));
        assert_eq!(r.score, watched.score);
        assert_eq!(r.players, watched.players);
    }

    #[test]
    fn the_week_one_pick_and_one_practice_at_a_time() {
        let mut run = Run::new(13, Some(5));
        // One CPU pick at a time, up to the human team's turn.
        while run.draft.on_clock() != Some(5) {
            let n = run.draft.picks.len();
            assert!(run.draft_next().is_some());
            assert_eq!(run.draft.picks.len(), n + 1);
        }
        assert!(run.draft_next().is_none(), "the human team picks itself");
        run.auto_draft();
        // Practice is written up before the game.
        let focus = training::focus_options(Position::Wr)[0];
        run.set_training(
            5,
            TrainingPlan {
                focus: vec![
                    training::Focus {
                        position: Position::Wr,
                        attr: focus,
                    };
                    2
                ],
                ..Default::default()
            },
        )
        .unwrap();
        assert!(run.players_of_week().is_none());
        run.start_week().unwrap();
        let report = run.pending.as_ref().unwrap().report.clone().unwrap();
        let wrs = run
            .roster(5)
            .iter()
            .filter(|p| p.position == Position::Wr)
            .count();
        assert_eq!(report.growth.len(), wrs, "every receiver grew");
        let practiced = &run.teams[5].training;
        assert_eq!(
            report.focus.as_deref(),
            Some(&practiced.focus[..practiced.points().min(practiced.focus.len())])
        );
        assert!(
            report
                .growth
                .iter()
                .all(|g| g.attrs == [(focus, g.attrs[0].1)])
        );
        run.finish_week(None).unwrap();
        let honors = run.players_of_week().unwrap();
        assert_eq!(honors.label, "Week 1");
        assert_eq!(honors.teams.len(), 12);
        assert!(honors.league.len() >= 2);
        // The rest of the regular season at once.
        run.sim_to_playoffs().unwrap();
        assert_eq!(run.stage, Stage::Playoffs);
        assert_eq!(run.week, run.schedule.weeks());
        let r = team::ratings(run.roster(5).into_iter());
        // The specialists can pull it just past both.
        assert!(r.overall >= r.offense.min(r.defense) - 1.0);
        assert!(r.overall <= r.offense.max(r.defense) + 1.0);
        assert_eq!(r.groups.len(), 11);
    }

    #[test]
    fn a_spectator_watches_the_draft_and_a_season_to_a_champion() {
        let config = LeagueConfig::custom(8, 4, Some(6), Some(2)).unwrap();
        let mut run = Run::with_config(9, None, config);
        run.fatigue = false;
        // With nobody to wait for, "until the human's pick" is the whole draft.
        let made = run.draft_until_human();
        assert_eq!(run.stage, Stage::Regular);
        assert_eq!(made.len(), run.draft.order.len());
        assert!(run.human_game().is_none());
        while run.stage != Stage::Done {
            run.finish_week(None).unwrap();
        }
        assert!(run.champion.is_some());
        // Every team practiced all season: its starters grew.
        for t in 0..run.teams.len() {
            let g = team::gains(run.roster(t).into_iter());
            assert!(g.overall > 0.0, "team {t}: {g:?}");
            assert!(g.groups.iter().all(|&(_, x)| x >= 0.0), "team {t}: {g:?}");
        }
    }

    #[test]
    fn saves_from_another_version_are_refused() {
        let run = Run::new(1, None);
        let version = format!("\"version\":{SAVE_VERSION}");
        let saved = run.save();
        assert!(saved.contains(&version));
        let saved = saved.replacen(&version, "\"version\":99", 1);
        assert!(Run::load(&saved).is_err());
    }

    #[test]
    fn the_staff_decides_whether_to_game_plan() {
        let mut run = Run::new(9, Some(0));
        run.auto_draft();
        assert!(run.teams[0].training.staff_game_plan, "a new run's default");
        let report = run.scouting(0).expect("a game in week 1");
        let plan = run.week_plan(0);
        assert_eq!(plan.game_plan, report.advised);
        assert_eq!(plan.focus.len(), training::FOCUS_POINTS);
        // Late in the season it always pays, and practice does what it says.
        run.week = run.schedule.weeks() - 1;
        assert!(run.week_plan(0).game_plan);
        run.start_week().unwrap();
        assert!(run.teams[0].prepared.is_some());
        // Set by hand, it stays.
        let mut off = run.teams[0].training.clone();
        (off.staff_game_plan, off.game_plan) = (false, false);
        run.set_training(0, off).unwrap();
        assert!(!run.week_plan(0).game_plan);
    }
}
