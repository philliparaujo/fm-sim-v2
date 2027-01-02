//! Browser API. Kept thin: it owns sim objects and copies state out as flat
//! arrays (per-tick snapshots) or JSON (per-play facts); all logic lives in
//! the `sim` and `league` crates.
//!
//! - [`Sim`]: the watched game (the debug viewer).
//! - [`League`]: a run from the draft to the champion (`league::Run`):
//!   JSON views out, plain arguments or JSON in, and a versioned save.
//! - [`Broadcast`]: the human team's game of the week, in a watch mode
//!   (`sim::broadcast`), handed back to the league when it's over.
//! - [`Clip`]: one of the league's saved plays (`League::plays`), to watch
//!   again.

use league::Run;
use league::depth;
use league::player::Player;
use league::ratings::{self, Attr};
use league::season::Stage;
use league::stats::{self, Category};
use league::training::TrainingPlan;
use league::units;
use serde_json::{Value, json};
use sim::World;
use sim::analytics::{self, Chalk, Snap};
use sim::broadcast::{self, Watch};
use sim::formation::FORMATIONS;
use sim::game::{Answer, Coach, Game, GameConfig, Situations};
use sim::highlights::Rules;
use sim::personnel::{DefPackage, Squad};
use sim::playbook::{Coverage, OffenseCall, OffensePlay, PASS_CONCEPTS, RUN_CONCEPTS};
use sim::players::Position;
use sim::rng::Pcg32;
use sim::units::{ENDZONE_DEPTH, FIELD_WIDTH, GRAVITY, HASH_INSET, TICK_HZ, TOTAL_LENGTH};
use sim::world::Replay;
use sim::world::{
    FLAG_CARRIER, FLAG_DOWN, FLAG_ENGAGED, FLAG_READ, FLAG_STUNNED, FLAG_TRACKING, SNAPSHOT_HEADER,
    SNAPSHOT_STRIDE,
};
use wasm_bindgen::prelude::*;

/// A running game the page can step and read from.
#[wasm_bindgen]
pub struct Sim {
    world: World,
    buf: Vec<f32>,
}

#[wasm_bindgen]
impl Sim {
    #[wasm_bindgen(constructor)]
    pub fn new(seed: u64) -> Sim {
        Sim {
            world: World::new(seed),
            buf: Vec::new(),
        }
    }

    /// Advances `ticks` physics ticks.
    pub fn step(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.world.step();
        }
    }

    /// Ticks elapsed since the sim started.
    pub fn tick(&self) -> f64 {
        self.world.tick as f64
    }

    /// Current state; layout given by `snapshotLayout()`.
    pub fn snapshot(&mut self) -> Vec<f32> {
        self.world.write_snapshot(&mut self.buf);
        self.buf.clone()
    }

    /// JSON: the current play's situation, calls, player labels and diagram.
    #[wasm_bindgen(js_name = playInfo)]
    pub fn play_info(&self) -> String {
        to_json(&self.world.play_info())
    }

    /// JSON: the current play's events so far, and its result once it's over.
    #[wasm_bindgen(js_name = playLog)]
    pub fn play_log(&self) -> String {
        to_json(&self.world.play_log())
    }

    /// JSON: the decision the game is waiting on (snapshot stage 3), or `null`.
    #[wasm_bindgen(js_name = pendingDecision)]
    pub fn pending_decision(&self) -> String {
        to_json(&self.world.decision_info())
    }

    /// Answers the pending decision with JSON like `{"FourthDown":"Go"}`
    /// (see `sim::game::Answer`). Returns false if it doesn't parse.
    pub fn answer(&mut self, json: &str) -> bool {
        match serde_json::from_str::<Answer>(json) {
            Ok(a) => {
                self.world.answer(a);
                true
            }
            Err(_) => false,
        }
    }

    /// Hands team `team`'s decisions (and, with `calls`, every play call) to
    /// the page; a team outside 0–1 gives them back to the AI.
    #[wasm_bindgen(js_name = setCoach)]
    pub fn set_coach(&mut self, team: i32, calls: bool) {
        let coach = (0..2).contains(&team).then_some(Coach {
            calls,
            ..Coach::decisions(team as usize)
        });
        self.world.set_coach(coach);
    }

    /// Hex hash of the full state, for checking determinism from the page.
    #[wasm_bindgen(js_name = stateHash)]
    pub fn state_hash(&self) -> String {
        format!("{:016x}", self.world.state_hash())
    }
}

/// JSON: a whole game played headless (Smart calls both ways): the box
/// score and the play-by-play.
#[wasm_bindgen(js_name = simulateGame)]
pub fn simulate_game(seed: u64) -> String {
    let mut rng = Pcg32::derive(seed, u64::MAX);
    let squads = [Squad::placeholder(&mut rng), Squad::placeholder(&mut rng)];
    let mut game = Game::new(seed, squads, GameConfig::smart());
    let box_score = game.play_out();
    to_json(&serde_json::json!({ "box": box_score, "log": game.log }))
}

fn to_json(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).unwrap_or_else(|e| format!("{{\"error\":\"{e}\"}}"))
}

#[wasm_bindgen(js_name = tickHz)]
pub fn tick_hz() -> u32 {
    TICK_HZ
}

/// [header length, per-player stride].
#[wasm_bindgen(js_name = snapshotLayout)]
pub fn snapshot_layout() -> Vec<u32> {
    vec![SNAPSHOT_HEADER as u32, SNAPSHOT_STRIDE as u32]
}

/// Per-player flag bits: [carrier, engaged, stunned, tracking, read, down].
#[wasm_bindgen(js_name = snapshotFlags)]
pub fn snapshot_flags() -> Vec<u8> {
    vec![
        FLAG_CARRIER,
        FLAG_ENGAGED,
        FLAG_STUNNED,
        FLAG_TRACKING,
        FLAG_READ,
        FLAG_DOWN,
    ]
}

/// Pose names in snapshot code order (see `sim::body`).
#[wasm_bindgen(js_name = poseNames)]
pub fn pose_names() -> Vec<String> {
    sim::body::POSES
        .iter()
        .map(|p| p.label().to_string())
        .collect()
}

/// [total length, width, end zone depth, hash inset] in yards.
#[wasm_bindgen(js_name = fieldDims)]
pub fn field_dims() -> Vec<f32> {
    vec![TOTAL_LENGTH, FIELD_WIDTH, ENDZONE_DEPTH, HASH_INSET]
}

/// Gravity in yards/s², to draw a pass's flight from its release.
#[wasm_bindgen]
pub fn gravity() -> f32 {
    GRAVITY
}

/// Number of regular-season games in the Standard league preset.
#[wasm_bindgen(js_name = standardSeasonGames)]
pub fn standard_season_games() -> u32 {
    league::LeagueConfig::standard().regular_season_games() as u32
}

/// JSON: every rating, in display order: its training name (`attr`, as
/// `setTraining` takes it), abbreviation, name, group, whether it's a
/// style (a tendency rather than more-is-better), and what it does.
#[wasm_bindgen(js_name = ratingInfo)]
pub fn rating_info() -> String {
    let all: Vec<Value> = Attr::ALL
        .iter()
        .map(|&a| {
            json!({
                "attr": a,
                "abbr": a.abbr(),
                "name": a.label(),
                "group": a.group().label(),
                "style": a.kind() == ratings::Kind::Style,
                "about": a.about(),
            })
        })
        .collect();
    to_json(&all)
}

/// JSON: the ratings worth a focus point at each position, {QB: [attr]},
/// most weighted first (`attr` as `setTraining` takes it).
#[wasm_bindgen(js_name = focusInfo)]
pub fn focus_info() -> String {
    let m: serde_json::Map<String, Value> = Position::ALL
        .iter()
        .map(|&p| {
            (
                p.label().to_string(),
                json!(league::training::focus_options(p)),
            )
        })
        .collect();
    to_json(&m)
}

/// JSON: the OVR color tiers: {tiers: [[name, lowest OVR]], best first,
/// bottom: [name, highest OVR]}.
#[wasm_bindgen(js_name = tierInfo)]
pub fn tier_info() -> String {
    to_json(&json!({ "tiers": ratings::TIERS, "bottom": ratings::BOTTOM_TIER }))
}

/// JSON: the training installs: [{install, label, attrs (abbreviations)}].
#[wasm_bindgen(js_name = installInfo)]
pub fn install_info() -> String {
    let all: Vec<Value> = league::training::Install::ALL
        .iter()
        .map(|&i| {
            json!({
                "install": i,
                "label": i.label(),
                "attrs": i.attrs().iter().map(|a| a.abbr()).collect::<Vec<_>>(),
            })
        })
        .collect();
    to_json(&all)
}

/// JSON: fantasy-style points per stat, {offense, defense, kicker}: each
/// [[stat, points]] (`league::stats`), for points on the screens.
#[wasm_bindgen(js_name = pointsInfo)]
pub fn points_info() -> String {
    to_json(&json!({
        "offense": stats::OFFENSE_POINTS,
        "defense": stats::DEFENSE_POINTS,
        "kicker": stats::KICKER_POINTS,
        "blocking": stats::BLOCK_POINTS,
    }))
}

/// JSON: the playbook, for the analytics screen: every pass and run concept
/// ({name, family, depth} or {name, family, gap}; its place is its index in
/// `League.snaps`), the formations, coverages and packages, and the fields
/// of a snap (`League.snaps`).
#[wasm_bindgen(js_name = playbookInfo)]
pub fn playbook_info() -> String {
    let passes: Vec<Value> = PASS_CONCEPTS
        .iter()
        .enumerate()
        .map(|(concept, c)| {
            json!({
                "name": c.name,
                "family": analytics::family(OffensePlay::Pass { concept }),
                "depth": c.depth(),
            })
        })
        .collect();
    let runs: Vec<Value> = RUN_CONCEPTS
        .iter()
        .enumerate()
        .map(|(concept, c)| {
            json!({
                "name": c.name,
                "family": analytics::family(OffensePlay::Run { concept, right: true }),
                "gap": c.gap,
            })
        })
        .collect();
    to_json(&json!({
        "passes": passes,
        "runs": runs,
        "formations": FORMATIONS.iter().map(|f| f.name).collect::<Vec<_>>(),
        // "11": one back, one tight end.
        "personnel": FORMATIONS.iter().map(|f| f.personnel.label()).collect::<Vec<_>>(),
        "coverages": Coverage::ALL.map(Coverage::label),
        "man": Coverage::ALL.map(Coverage::is_man),
        "packages": DefPackage::ALL.map(DefPackage::label),
        "fields": &Snap::FIELDS[..],
    }))
}

/// JSON: a concept drawn up from a formation (`analytics::Chalk`), runs to
/// the right. An error if the formation can't run it.
#[wasm_bindgen(js_name = drawPlay)]
pub fn draw_play(pass: bool, concept: usize, formation: usize) -> String {
    let known = if pass {
        concept < PASS_CONCEPTS.len()
    } else {
        concept < RUN_CONCEPTS.len()
    };
    if !known || formation >= FORMATIONS.len() {
        return error("no such play");
    }
    let play = if pass {
        OffensePlay::Pass { concept }
    } else {
        OffensePlay::Run {
            concept,
            right: true,
        }
    };
    if !OffenseCall::legal(&FORMATIONS[formation], play) {
        return error("that formation can't run it");
    }
    to_json(&Chalk::draw(formation, play))
}

/// A league run: draft, depth charts, training, weekly sims, standings,
/// stats and saves. Errors come back as JSON `{"error": "..."}`.
#[wasm_bindgen]
pub struct League {
    run: Run,
}

fn error(e: impl std::fmt::Display) -> String {
    json!({ "error": e.to_string() }).to_string()
}

fn position(name: &str) -> Result<Position, String> {
    Position::ALL
        .into_iter()
        .find(|p| p.label().eq_ignore_ascii_case(name))
        .ok_or_else(|| format!("no position {name}"))
}

fn team_arg(team: i32) -> Option<usize> {
    usize::try_from(team).ok()
}

/// Rostered players' OVRs at each position, for OVR percentiles (everyone's
/// while a draft from empty rosters is on).
fn rostered_ovrs(run: &Run) -> Vec<Vec<f32>> {
    let all = run.config.empty_rosters && run.stage == league::season::Stage::Draft;
    let mut by: Vec<Vec<f32>> = vec![Vec::new(); Position::ALL.len()];
    for p in run.players.iter().filter(|p| all || p.team.is_some()) {
        by[p.position as usize].push(f32::from(p.ovr()));
    }
    by
}

/// His OVR's percentile among rostered players at his position.
fn ovr_pct(p: &Player, by: &[Vec<f32>]) -> u8 {
    stats::percentile(f32::from(p.ovr()), by[p.position as usize].iter().copied())
}

/// A player as the screens show him: ratings with grades, and his OVR's
/// percentile among rostered players at his position (`pct`).
/// A team's needs at every position, neediest first ([`league::draft::needs`]).
fn needs_view(run: &Run, team: usize) -> Vec<Value> {
    league::draft::needs(&run.roster(team))
        .into_iter()
        .map(|n| {
            json!({
                "position": n.position.label(),
                "score": n.score,
                "talent": n.talent,
                "depth": n.depth,
                "have": n.have,
                "want": n.want,
                "cap": n.cap,
                "starters": n.starters,
                "starting": depth::starting(n.position),
                "bar": league::draft::STARTER_BAR,
                "below": n.below,
            })
        })
        .collect()
}

fn player_view(p: &Player, by: &[Vec<f32>]) -> Value {
    let grades: Vec<Value> = Attr::ALL
        .iter()
        .map(|&a| {
            json!({
                "attr": a.abbr(),
                "name": a.label(),
                "group": a.group().label(),
                "style": a.kind() == ratings::Kind::Style,
                "rating": (p.rating(a) * 100.0).round(),
                "grade": ratings::grade(a, p.rating(a)),
            })
        })
        .collect();
    json!({
        "id": p.id,
        "name": p.name,
        "number": p.number,
        "position": p.position_label(),
        "group": p.position.label(),
        "height": p.height,
        "weight": p.weight,
        "ovr": p.ovr(),
        "pct": ovr_pct(p, by),
        "team": p.team,
        "rookie": p.rookie,
        "drafted": p.drafted,
        "out": p.out,
        "moves": p.moves.iter().map(|m| m.label()).collect::<Vec<_>>(),
        "natural": p.natural.map(|(pos, style)| league::player::label_of(pos, style)),
        "key": ratings::weights(p.position, p.style).iter().map(|(a, _)| a.abbr()).collect::<Vec<_>>(),
        "ratings": grades,
    })
}

#[wasm_bindgen]
impl League {
    /// A new league; `human` is the team the player runs (−1 for none).
    #[wasm_bindgen(constructor)]
    pub fn new(seed: u64, human: i32) -> League {
        League {
            run: Run::new(seed, team_arg(human)),
        }
    }

    /// A new league of `teams` teams, a `rounds`-round draft, a season of
    /// `games` games (0 for the standard) and a bracket of `playoffs` teams
    /// (0 for the standard); see `leagueOptions`. `empty`: every team
    /// starts with nobody and drafts its whole roster (that many rounds
    /// more, `leagueOptions().emptyRounds`). Throws for a shape it
    /// doesn't offer.
    pub fn create(
        seed: u64,
        human: i32,
        teams: usize,
        rounds: usize,
        games: usize,
        playoffs: usize,
        empty: bool,
    ) -> Result<League, JsError> {
        let some = |n: usize| (n > 0).then_some(n);
        let mut config =
            league::config::LeagueConfig::custom(teams, rounds, some(games), some(playoffs))
                .map_err(|e| JsError::new(&e))?;
        config.empty_rosters = empty;
        Ok(League {
            run: Run::with_config(seed, team_arg(human), config),
        })
    }

    /// JSON: the league sizes, draft lengths, season lengths and brackets
    /// a new run can pick, and the standard ones: {teams, rounds: [fewest,
    /// most], games: [fewest, most], standard: [teams, rounds], emptyRounds,
    /// byTeams: {teams: {games, playoffs (the standard ones), brackets (the
    /// ones it can pick), divisions (each one's size), conferences}}}.
    #[wasm_bindgen(js_name = leagueOptions)]
    pub fn league_options() -> String {
        use league::config::{GAMES, LeagueConfig, ROUNDS};
        let s = LeagueConfig::standard();
        let by: serde_json::Map<String, Value> = LeagueConfig::team_options()
            .into_iter()
            .filter_map(|n| LeagueConfig::sized(n, s.draft_rounds).ok())
            .map(|c| {
                (
                    c.teams.to_string(),
                    json!({
                        "games": c.standard_games(),
                        "playoffs": c.playoff_teams,
                        "brackets": LeagueConfig::playoff_options(c.teams),
                        "divisions": c.division_sizes(),
                        "conferences": c.conferences,
                    }),
                )
            })
            .collect();
        to_json(&json!({
            "teams": LeagueConfig::team_options(),
            "rounds": [ROUNDS.start(), ROUNDS.end()],
            "games": [GAMES.start(), GAMES.end()],
            "standard": [s.teams, s.draft_rounds],
            "emptyRounds": league::team::BASE_SIZE,
            "byTeams": by,
        }))
    }

    /// Restores a run from `save()`; throws if the save is from another
    /// version or doesn't parse.
    pub fn load(json: &str) -> Result<League, JsError> {
        Run::load(json)
            .map(|run| League { run })
            .map_err(|e| JsError::new(&e))
    }

    /// The whole run as versioned JSON (for IndexedDB).
    pub fn save(&self) -> String {
        self.run.save()
    }

    /// JSON: stage, week, who's on the clock, champion, the latest news.
    pub fn state(&self) -> String {
        let r = &self.run;
        let stage = match r.stage {
            Stage::Draft => "Draft",
            Stage::Regular => "Regular",
            Stage::Playoffs => "Playoffs",
            Stage::Done => "Done",
        };
        to_json(&json!({
            "stage": stage,
            "week": r.week,
            "weeks": r.schedule.weeks(),
            "label": r.week_label(),
            "human": r.human,
            "injuries": r.injuries,
            "fatigue": r.fatigue,
            "teams": r.config.teams,
            "draftRounds": r.config.total_rounds(),
            "playoffTeams": r.config.playoff_teams,
            "conferences": r.config.conferences,
            "roundLabels": (0..r.config.playoff_rounds()).map(|k| r.config.round_label(k)).collect::<Vec<_>>(),
            "playoffRound": (r.stage == Stage::Playoffs).then(|| r.round()),
            "alive": r.seeds.iter().filter(|&&t| r.alive(t)).collect::<Vec<_>>(),
            "onClock": r.draft.on_clock(),
            "round": r.draft.round(),
            "pick": r.draft.picks.len() + 1,
            "champion": r.champion,
            "seeds": r.seeds,
            "projected": r.projected_seeds(),
            "news": r.news.iter().rev().take(30).collect::<Vec<_>>(),
        }))
    }

    /// JSON: every team's identity, record, strength and OVRs (overall,
    /// offense, defense, position groups).
    pub fn teams(&self) -> String {
        let r = &self.run;
        let table = r.standings();
        let teams: Vec<Value> = r
            .teams
            .iter()
            .map(|t| {
                let s = table.iter().find(|s| s.team == t.id);
                json!({
                    "id": t.id,
                    "name": t.name(),
                    "abbr": t.abbr,
                    "colors": t.colors,
                    "pattern": t.pattern,
                    "emblem": t.emblem,
                    "division": r.division_of(t.id),
                    "strategy": t.strategy,
                    "tendencies": t.tendencies,
                    "aggression": t.aggression,
                    "qb_runner": qb_runner(r, t.id),
                    "qb_watched": sim::calling::watch_level(qb_runner(r, t.id)),
                    "strength": league::team::strength(r.roster(t.id).into_iter()),
                    "ovr": league::team::ratings(r.roster(t.id).into_iter()),
                    "gains": league::team::gains(r.roster(t.id).into_iter()),
                    "record": s.map(|s| [s.wins, s.losses, s.ties]),
                })
            })
            .collect();
        to_json(&teams)
    }

    /// JSON: a team's players, by position and OVR.
    pub fn roster(&self, team: usize) -> String {
        if team >= self.run.teams.len() {
            return error("no such team");
        }
        let mut players = self.run.roster(team);
        players.sort_by_key(|p| (p.position, std::cmp::Reverse(p.ovr()), p.id));
        let by = rostered_ovrs(&self.run);
        to_json(
            &players
                .into_iter()
                .map(|p| player_view(p, &by))
                .collect::<Vec<_>>(),
        )
    }

    /// JSON: one player, with his season lines and rating percentiles
    /// among everyone generated at his position.
    pub fn player(&self, id: u32) -> String {
        let Some(p) = self.run.player(id) else {
            return error("no such player");
        };
        let (attrs, ovr) = stats::rating_percentiles(p, &self.run.players);
        let mut view = player_view(p, &rostered_ovrs(&self.run));
        view["percentiles"] = json!({
            "ovr": ovr,
            "ratings": attrs.iter().map(|(a, pct)| json!({ "attr": a.abbr(), "pct": pct })).collect::<Vec<_>>(),
        });
        // Each card group's grade and percentile, on the attributes that
        // count for his position (`ratings::group_weights`).
        let pct_of = |a: Attr| {
            attrs
                .iter()
                .find(|(x, _)| *x == a)
                .map_or(0.0, |(_, p)| f32::from(*p))
        };
        view["sections"] = ratings::group_weights(p.position, p.style)
            .into_iter()
            .map(|(g, key, w)| {
                let total: f32 = w.iter().map(|(_, w)| w).sum::<f32>().max(1e-6);
                let close: f32 = w
                    .iter()
                    .map(|&(a, w)| w * ratings::closeness(a, p.rating(a)))
                    .sum::<f32>()
                    / total;
                let pct: f32 = w.iter().map(|&(a, w)| w * pct_of(a)).sum::<f32>() / total;
                json!({ "group": g.label(), "key": key, "grade": ratings::letter(close), "pct": pct.round() })
            })
            .collect();
        // Ball carriers' unlockable moves: which he has and what each takes.
        let carrier = matches!(
            p.position,
            Position::Qb | Position::Rb | Position::Wr | Position::Te
        );
        view["moveList"] = if carrier {
            ratings::Move::ALL
                .iter()
                .map(|&m| {
                    json!({
                        "name": m.label(),
                        "has": p.moves.contains(&m),
                        "about": m.about(),
                        "needs": m.needs().map(|(a, min)| json!([a.abbr(), (min * 100.0).round(), (p.rating(a) * 1000.0).floor() / 10.0])).collect::<Vec<_>>(),
                    })
                })
                .collect()
        } else {
            json!([])
        };
        // The season's practice: OVR then and now, what grew, moves learned.
        view["gains"] = p.season_gains().map_or(Value::Null, |g| {
            json!({
                "ovr": g.ovr,
                "ratings": g.attrs.iter().map(|(a, g)| json!({ "attr": a.abbr(), "gain": (g * 1000.0).round() / 10.0 })).collect::<Vec<_>>(),
                "moves": g.moves.iter().map(|m| m.label()).collect::<Vec<_>>(),
            })
        });
        view["season"] = json!(self.run.season.get(&id));
        view["postseason"] = json!(self.run.postseason.get(&id));
        to_json(&view)
    }

    /// JSON: a team's needs at every position, neediest first (as in
    /// `draft`): what the roster page shows against each group.
    pub fn needs(&self, team: usize) -> String {
        if team >= self.run.teams.len() {
            return error("no such team");
        }
        to_json(&needs_view(&self.run, team))
    }

    /// JSON: every player still in the draft pool, as the cards show him.
    /// It can be thousands, and drafting doesn't change them: read it once
    /// and follow `draft().pool`.
    #[wasm_bindgen(js_name = draftPool)]
    pub fn draft_pool(&self) -> String {
        let by = rostered_ovrs(&self.run);
        let views: Vec<Value> = self
            .run
            .pool()
            .into_iter()
            .map(|p| player_view(p, &by))
            .collect();
        to_json(&views)
    }

    /// JSON: the draft pool's ids, best first, the picks so far, the
    /// rounds, once it's over each team's grade (`grades`, best first:
    /// team, letter, what the picks added to its OVR), why the human team can't take a position now (`blocked`:
    /// {position: reason}), and the human team's needs (every position, neediest first: score,
    /// talent and depth parts, players and the number wanted, the roster
    /// cap, starters' OVRs, the starting slots, the bar a starter is
    /// measured against, and the slots below it).
    pub fn draft(&self) -> String {
        let mut pool = self.run.pool();
        pool.sort_by_cached_key(|p| (std::cmp::Reverse(p.ovr()), p.id));
        let blocked: serde_json::Map<String, Value> = self
            .run
            .human
            .filter(|_| self.run.stage == league::season::Stage::Draft)
            .into_iter()
            .flat_map(|h| Position::ALL.map(|p| (p, self.run.draft_block(h, p))))
            .filter_map(|(p, why)| Some((p.label().to_string(), json!(why?))))
            .collect();
        let needs = self
            .run
            .human
            .map_or_else(Vec::new, |h| needs_view(&self.run, h));
        to_json(&json!({
            "pool": pool.into_iter().map(|p| p.id).collect::<Vec<_>>(),
            "blocked": blocked,
            "picks": self.run.draft.picks,
            "order": self.run.draft.order,
            "rounds": self.run.config.total_rounds(),
            "suggestion": self.run.suggest(),
            "grades": self.run.draft_grades(),
            "needs": needs,
        }))
    }

    /// One CPU pick (none if the human team is on the clock). JSON: the
    /// pick, or `null`.
    #[wasm_bindgen(js_name = draftNext)]
    pub fn draft_next(&mut self) -> String {
        to_json(&self.run.draft_next())
    }

    /// CPU picks until the human team is on the clock. JSON: the picks.
    #[wasm_bindgen(js_name = draftUntilHuman)]
    pub fn draft_until_human(&mut self) -> String {
        to_json(&self.run.draft_until_human())
    }

    /// The human team's pick. JSON: the pick, or an error.
    #[wasm_bindgen(js_name = draftPick)]
    pub fn draft_pick(&mut self, player: u32) -> String {
        match self.run.draft_pick(player) {
            Ok(pick) => to_json(&pick),
            Err(e) => error(e),
        }
    }

    /// Finishes the draft, picking for the human team too.
    #[wasm_bindgen(js_name = autoDraft)]
    pub fn auto_draft(&mut self) -> String {
        to_json(&self.run.auto_draft())
    }

    /// JSON: each position's order and starter count, the fullback, the two
    /// returners (who returns, and who's named) and every player's return
    /// score by id (what automatic goes by, 0–100).
    #[wasm_bindgen(js_name = depthChart)]
    pub fn depth_chart(&self, team: usize) -> String {
        let Some(t) = self.run.teams.get(team) else {
            return error("no such team");
        };
        let roster = self.run.roster(team);
        let order: serde_json::Map<String, Value> = Position::ALL
            .iter()
            .map(|&p| {
                (
                    p.label().to_string(),
                    json!(depth::order(&t.depth, &roster, p)),
                )
            })
            .collect();
        let starters: serde_json::Map<String, Value> = Position::ALL
            .iter()
            .map(|&p| (p.label().to_string(), json!(depth::starting(p))))
            .collect();
        let scores: serde_json::Map<String, Value> = roster
            .iter()
            .map(|p| (p.id.to_string(), json!(100.0 * depth::return_score(p))))
            .collect();
        to_json(&json!({
            "order": order,
            "starters": starters,
            "manual": t.depth.manual.keys().map(|p| p.label()).collect::<Vec<_>>(),
            "fullback": t.depth.fullback,
            "returners": depth::returners(&t.depth, &roster),
            "namedReturners": [t.depth.returner, t.depth.returner2],
            "returnScores": scores,
        }))
    }

    /// Sets a position's order (player ids, JSON array; empty for auto).
    #[wasm_bindgen(js_name = setDepth)]
    pub fn set_depth(&mut self, team: usize, position_name: &str, ids: &str) -> String {
        let result = position(position_name).and_then(|p| {
            let ids: Vec<u32> = serde_json::from_str(ids).map_err(|e| e.to_string())?;
            self.run.set_depth(team, p, ids)
        });
        to_json(&result.map_err(|e| json!({ "error": e })).err())
    }

    /// Moves one of `team`'s players to another position: "QB" ... "P",
    /// the lines by build ("OT", "OG", "C", "DE", "DT").
    #[wasm_bindgen(js_name = setPosition)]
    pub fn set_position(&mut self, team: usize, player: u32, label: &str) -> String {
        to_json(
            &self
                .run
                .set_position(team, player, label)
                .err()
                .map(|e| json!({ "error": e })),
        )
    }

    /// JSON: a player's OVR at every position he could move to:
    /// [[label, OVR]] (his ratings judged by each).
    #[wasm_bindgen(js_name = positionOvrs)]
    pub fn position_ovrs(&self, player: u32) -> String {
        let Some(p) = self.run.player(player) else {
            return error("no such player");
        };
        let all: Vec<Value> = league::player::POSITION_LABELS
            .iter()
            .filter_map(|&l| {
                let (position, style) = league::player::parse_label(l)?;
                Some(json!([l, p.ovr_at(position, style)]))
            })
            .collect();
        to_json(&all)
    }

    /// Names the fullback (−1 for the default: the next tight end).
    #[wasm_bindgen(js_name = setFullback)]
    pub fn set_fullback(&mut self, team: usize, player: i64) -> String {
        let id = u32::try_from(player).ok();
        to_json(
            &self
                .run
                .set_fullback(team, id)
                .err()
                .map(|e| json!({ "error": e })),
        )
    }

    /// Names kickoff returner `slot` (0, who also returns punts, or 1);
    /// −1 for automatic.
    #[wasm_bindgen(js_name = setReturner)]
    pub fn set_returner(&mut self, team: usize, slot: usize, player: i64) -> String {
        let id = u32::try_from(player).ok();
        to_json(
            &self
                .run
                .set_returner(team, slot, id)
                .err()
                .map(|e| json!({ "error": e })),
        )
    }

    /// Sets a team's playbook from JSON {tendencies, aggression}.
    #[wasm_bindgen(js_name = setPlaybook)]
    pub fn set_playbook(&mut self, team: usize, json: &str) -> String {
        #[derive(serde::Deserialize)]
        struct Playbook {
            tendencies: sim::calling::Tendencies,
            aggression: f32,
        }
        let r = serde_json::from_str::<Playbook>(json)
            .map_err(|e| e.to_string())
            .and_then(|p| self.run.set_playbook(team, p.tendencies, p.aggression));
        to_json(&r.err().map(|e| json!({ "error": e })))
    }

    /// Sets the week's training from JSON like
    /// `{"focus":[{"position":"Wr","attr":"Rte"}],"intensity":"Hard","game_plan":true}`
    /// (optionally `auto` and `staff_game_plan`: leave the focus, or whether
    /// to game-plan, to the staff).
    #[wasm_bindgen(js_name = setTraining)]
    pub fn set_training(&mut self, team: usize, plan: &str) -> String {
        let result = serde_json::from_str::<TrainingPlan>(plan)
            .map_err(|e| e.to_string())
            .and_then(|plan| self.run.set_training(team, plan));
        to_json(&result.err().map(|e| json!({ "error": e })))
    }

    /// JSON: the team's plan for this week with the staff's choices made
    /// (`Run::week_plan`), its focus points (fewer with a game plan), what
    /// the point a game plan drops would add ([position, attr, points on
    /// that rating], if all three are used), the install this week's
    /// practice prepared, and the scouting report on its next opponent.
    pub fn training(&self, team: usize) -> String {
        let Some(t) = self.run.teams.get(team) else {
            return error("no such team");
        };
        let plan = self.run.week_plan(team);
        let dropped = (plan.focus.len() == league::training::FOCUS_POINTS)
            .then(|| league::training::last_point(&self.run.roster(team), &plan.focus))
            .flatten()
            .map(|(f, gain)| json!([f.position, f.attr, 100.0 * gain]));
        to_json(&json!({
            "points": plan.points(),
            "plan": plan,
            "dropped": dropped,
            "prepared": t.prepared,
            "scouting": self.run.scouting(team),
        }))
    }

    /// Turns injuries on or off (D16).
    #[wasm_bindgen(js_name = setInjuries)]
    pub fn set_injuries(&mut self, on: bool) {
        self.run.injuries = on;
    }

    /// Turns fatigue on or off: off, nobody tires and starters play every
    /// snap (no rotation).
    #[wasm_bindgen(js_name = setFatigue)]
    pub fn set_fatigue(&mut self, on: bool) {
        self.run.fatigue = on;
    }

    /// Plays the next week or playoff round. JSON: its games' box scores.
    #[wasm_bindgen(js_name = simWeek)]
    pub fn sim_week(&mut self) -> String {
        match self.run.sim_week() {
            Ok(games) => {
                let r: Vec<_> = games.iter().map(|&i| &self.run.results[i]).collect();
                to_json(&r)
            }
            Err(e) => error(e),
        }
    }

    /// Runs the week's training; the games wait for `finishWeek` (or
    /// `finishWatched`). Returns `null` or an error.
    #[wasm_bindgen(js_name = startWeek)]
    pub fn start_week(&mut self) -> String {
        to_json(&self.run.start_week().err().map(|e| json!({ "error": e })))
    }

    /// JSON: this week's games, [[home, away]] (the playoff round's once
    /// the regular season is over).
    pub fn upcoming(&self) -> String {
        to_json(&self.run.upcoming())
    }

    /// JSON: the started week (label, games, round, the practice report,
    /// and `startersHurt`: [starter hurt in practice, who replaces him]),
    /// or `null`.
    #[wasm_bindgen(js_name = pendingWeek)]
    pub fn pending_week(&self) -> String {
        let Some(pending) = &self.run.pending else {
            return "null".into();
        };
        let mut v = json!(pending);
        v["startersHurt"] = json!(self.run.starters_hurt());
        to_json(&v)
    }

    /// The human team's game this week, to watch: `mode` is "full",
    /// "key" (key moments) or "highlights"; `rules` is JSON for the key
    /// moments (`sim::highlights::Rules`, fields optional; empty for R3's
    /// list). Starts the week if it hasn't been. Throws if the human team
    /// isn't playing.
    pub fn watch(&mut self, mode: &str, rules: &str) -> Result<Broadcast, JsError> {
        self.run.start_week().map_err(|e| JsError::new(&e))?;
        let (k, ..) = self
            .run
            .human_game()
            .ok_or_else(|| JsError::new("your team isn't playing this week"))?;
        self.watch_game(k, mode, rules)
    }

    /// Game `k` of the week (`pendingWeek().games[k]`) to watch, any
    /// team's: as `watch`. Another team's game is a spectator's (no coach
    /// mode); the week records the same result when it's played.
    #[wasm_bindgen(js_name = watchGame)]
    pub fn watch_game(&mut self, k: usize, mode: &str, rules: &str) -> Result<Broadcast, JsError> {
        let mode = match mode {
            "full" => Watch::Full,
            "key" => Watch::KeyMoments,
            "highlights" => Watch::Highlights,
            m => return Err(JsError::new(&format!("no watch mode {m}"))),
        };
        let rules = if rules.trim().is_empty() {
            Rules::key_moments()
        } else {
            serde_json::from_str(rules).map_err(|e| JsError::new(&e.to_string()))?
        };
        self.run.start_week().map_err(|e| JsError::new(&e))?;
        let (_, home, away, game) = self
            .run
            .pending_game(k)
            .ok_or_else(|| JsError::new("no such game this week"))?;
        let side = if Some(home) == self.run.human {
            Some(0)
        } else if Some(away) == self.run.human {
            Some(1)
        } else {
            None
        };
        Ok(Broadcast {
            inner: broadcast::Broadcast::new(game, mode, rules),
            home,
            away,
            side,
            buf: Vec::new(),
        })
    }

    /// Plays game `k` of the week now (`pendingWeek().games[k]`; not the
    /// human team's) and puts it among `pendingWeek().shown`: the week
    /// records the same result when it's finished. Starts the week if it
    /// hasn't been. JSON: its box score. Again, it's the same one.
    #[wasm_bindgen(js_name = simGame)]
    pub fn sim_game(&mut self, k: usize) -> String {
        match self.run.sim_game(k) {
            Ok(r) => to_json(&r),
            Err(e) => error(e),
        }
    }

    /// Plays the started week's games headless. JSON: their box scores.
    #[wasm_bindgen(js_name = finishWeek)]
    pub fn finish_week(&mut self) -> String {
        self.week_results(None)
    }

    /// Plays the started week, with the human team's game as watched
    /// (another team's watched game plays out the same headless). JSON:
    /// the week's box scores.
    #[wasm_bindgen(js_name = finishWatched)]
    pub fn finish_watched(&mut self, watched: &Broadcast) -> String {
        if !watched.inner.world.game.over {
            return error("that game isn't over");
        }
        let mine = watched.side.map(|_| watched.inner.box_score());
        self.week_results(mine)
    }

    fn week_results(&mut self, watched: Option<sim::game::BoxScore>) -> String {
        match self.run.finish_week(watched) {
            Ok(games) => {
                let r: Vec<_> = games.iter().map(|&i| &self.run.results[i]).collect();
                to_json(&r)
            }
            Err(e) => error(e),
        }
    }

    /// JSON: {id: [name, number, position, team, OVR, OVR percentile]}
    /// for every rostered player, to label box scores and the field. The
    /// percentile is among rostered players at his position.
    pub fn names(&self) -> String {
        let by = rostered_ovrs(&self.run);
        let m: serde_json::Map<String, Value> = self
            .run
            .players
            .iter()
            .filter(|p| p.team.is_some())
            .map(|p| {
                (
                    p.id.to_string(),
                    json!([
                        p.name,
                        p.number,
                        p.position_label(),
                        p.team,
                        p.ovr(),
                        ovr_pct(p, &by)
                    ]),
                )
            })
            .collect();
        to_json(&m)
    }

    /// JSON: the season lines of a team's players (regular season).
    #[wasm_bindgen(js_name = teamSeason)]
    pub fn team_season(&self, team: usize) -> String {
        let Some(t) = self.run.teams.get(team) else {
            return error("no such team");
        };
        let lines: Vec<&sim::player_stats::PlayerLine> = t
            .roster
            .iter()
            .filter_map(|id| self.run.season.get(id))
            .collect();
        to_json(&lines)
    }

    /// JSON: every player's season line, the regular season's or (with
    /// `postseason`) the playoffs'.
    #[wasm_bindgen(js_name = seasonLines)]
    pub fn season_lines(&self, postseason: bool) -> String {
        let s = if postseason {
            &self.run.postseason
        } else {
            &self.run.season
        };
        to_json(&s.values().collect::<Vec<_>>())
    }

    /// JSON: each team's regular-season totals: [{games, for, against}],
    /// `for` its own team stats (and `points`) summed and `against` its
    /// opponents'.
    #[wasm_bindgen(js_name = teamTotals)]
    pub fn team_totals(&self) -> String {
        type Sums = serde_json::Map<String, Value>;
        fn add(into: &mut Sums, stats: &sim::game::TeamStats) {
            let Ok(Value::Object(m)) = serde_json::to_value(stats) else {
                return;
            };
            for (k, v) in m {
                if let Some(x) = v.as_f64() {
                    let sum = into.get(&k).and_then(Value::as_f64).unwrap_or(0.0) + x;
                    into.insert(k, json!(sum));
                }
            }
        }
        let n = self.run.teams.len();
        let mut out: Vec<(u32, Sums, Sums)> = vec![(0, Sums::new(), Sums::new()); n];
        for g in self.run.results.iter().filter(|g| g.round.is_none()) {
            for (side, team) in [(0, g.home), (1, g.away)] {
                let t = &mut out[team];
                t.0 += 1;
                for (sums, k) in [(&mut t.1, side), (&mut t.2, 1 - side)] {
                    add(sums, &g.stats[k]);
                    let points = sums.get("points").and_then(Value::as_f64).unwrap_or(0.0)
                        + f64::from(g.score[k]);
                    sums.insert("points".into(), json!(points));
                }
            }
        }
        let v: Vec<Value> = out
            .into_iter()
            .map(|(games, f, a)| json!({ "games": games, "for": f, "against": a }))
            .collect();
        to_json(&v)
    }

    /// JSON: every unit's scores over the regular season (`league::units`):
    /// [{unit, label, allowed, stats: [{label, about, weight, show}],
    /// scores, ranks, averages, parts}], `scores` and `ranks` by team, and
    /// `parts` each team's number, rank and deviations in each of `stats`.
    #[wasm_bindgen(js_name = unitScores)]
    pub fn unit_scores(&self) -> String {
        let out: Vec<Value> = units::scores(&self.run.results, self.run.teams.len())
            .iter()
            .map(|u| {
                let stats: Vec<Value> = u
                    .unit
                    .parts()
                    .iter()
                    .map(|p| {
                        json!({
                            "label": p.label,
                            "about": p.about,
                            "weight": p.weight,
                            "show": p.show,
                        })
                    })
                    .collect();
                let mut v = json!(u);
                v["label"] = json!(u.unit.label());
                v["allowed"] = json!(u.unit.allowed());
                v["stats"] = json!(stats);
                v
            })
            .collect();
        to_json(&out)
    }

    /// JSON: the human team's last week (`Run::last_week`: its game, its
    /// playoff seed before and after, its practice), or `null`.
    #[wasm_bindgen(js_name = lastWeek)]
    pub fn last_week(&self) -> String {
        to_json(&self.run.last_week())
    }

    /// JSON: the last week's players of the week (league-wide and each
    /// team's), or `null` before the first game.
    #[wasm_bindgen(js_name = playersOfWeek)]
    pub fn players_of_week(&self) -> String {
        to_json(&self.run.players_of_week())
    }

    /// JSON: every week's and playoff round's players of the week so far:
    /// [[label, [[award, player id, his line]]]].
    #[wasm_bindgen(js_name = weeklyHonors)]
    pub fn weekly_honors(&self) -> String {
        let all: Vec<Value> = self
            .run
            .weekly_honors()
            .into_iter()
            .map(|h| json!([h.label, h.league]))
            .collect();
        to_json(&all)
    }

    /// Plays weeks until the regular season is over.
    #[wasm_bindgen(js_name = simToPlayoffs)]
    pub fn sim_to_playoffs(&mut self) -> String {
        to_json(
            &self
                .run
                .sim_to_playoffs()
                .err()
                .map(|e| json!({ "error": e })),
        )
    }

    /// Plays out the rest of the run (drafting for everyone if needed).
    #[wasm_bindgen(js_name = simToEnd)]
    pub fn sim_to_end(&mut self) -> String {
        to_json(&self.run.sim_to_end().err().map(|e| json!({ "error": e })))
    }

    /// JSON: standings, best first.
    pub fn standings(&self) -> String {
        to_json(&self.run.standings())
    }

    /// JSON: the schedule (week, home, away) and divisions.
    pub fn schedule(&self) -> String {
        to_json(&self.run.schedule)
    }

    /// Every snap from scrimmage this season, flat: for each, the week, the
    /// offense's and defense's teams, whether it was a playoff game (0 or 1),
    /// then `playbookInfo`'s fields. Games played before snaps were kept
    /// have none.
    pub fn snaps(&self) -> Vec<f32> {
        let mut out = Vec::new();
        for g in &self.run.results {
            for s in analytics::unpack(&g.snaps) {
                let (o, d) = if s.team == 0 {
                    (g.home, g.away)
                } else {
                    (g.away, g.home)
                };
                out.extend([
                    g.week as f32,
                    o as f32,
                    d as f32,
                    f32::from(u8::from(g.round.is_some())),
                ]);
                out.extend(s.numbers());
            }
        }
        out
    }

    /// JSON: game `index`'s box score (results are in the order played).
    pub fn game(&self, index: usize) -> String {
        match self.run.results.get(index) {
            Some(g) => to_json(g),
            None => error("no such game"),
        }
    }

    /// JSON: every game a player's team has played, in order, with his line:
    /// [{game, week, round, home, away, score, periods, line, hurt}]. `game`
    /// is its index (`game`), `line` is `null` if he didn't play, and `hurt`
    /// then says whether an injury from an earlier game kept him out (one
    /// from practice isn't in the results).
    #[wasm_bindgen(js_name = gameLog)]
    pub fn game_log(&self, id: u32) -> String {
        let Some(team) = self.run.player(id).and_then(|p| p.team) else {
            return "[]".into();
        };
        // The last week he's out through.
        let mut out_through = None;
        let mut log = Vec::new();
        for (k, g) in self.run.results.iter().enumerate() {
            let side = match (g.home == team, g.away == team) {
                (true, _) => 0,
                (_, true) => 1,
                _ => continue,
            };
            // Every playoff round is saved under the week after the season.
            let week = g.week + g.round.map_or(0, usize::from);
            let line = g.players[side].iter().find(|l| l.id == id && l.games > 0);
            log.push(json!({
                "game": k,
                "week": g.week,
                "round": g.round,
                "home": g.home,
                "away": g.away,
                "score": g.score,
                "periods": g.periods,
                "line": line,
                "hurt": line.is_none() && out_through.is_some_and(|w| week <= w),
            }));
            if let Some(i) = g.injuries.iter().find(|i| i.id == id) {
                out_through = out_through.max(Some(week + usize::from(i.weeks)));
            }
        }
        to_json(&log)
    }

    /// JSON: every game's score: (week, round, home, away, score, periods).
    pub fn scores(&self) -> String {
        let s: Vec<Value> = self
            .run
            .results
            .iter()
            .map(|g| json!([g.week, g.round, g.home, g.away, g.score, g.periods]))
            .collect();
        to_json(&s)
    }

    /// JSON: the top `n` in each stat category, in the categories' order:
    /// [[label, [[id, value]]]].
    pub fn leaders(&self, n: usize) -> String {
        let l: Vec<Value> = Category::ALL
            .iter()
            .map(|&c| json!([c.label(), stats::leaders(&self.run.season, c, n)]))
            .collect();
        to_json(&l)
    }

    /// JSON: the saved plays, best first: [{i, week, round, label, home,
    /// away, team (that made the play), latest (one of the last week's),
    /// rating, reason, record}].
    pub fn plays(&self) -> String {
        let latest = self.run.week_plays();
        let all: Vec<Value> = self
            .run
            .plays
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                // One saved by an older engine doesn't replay: it's left out.
                p.play.replay()?;
                Some(json!({
                    "i": i,
                    "week": p.week,
                    "round": p.round,
                    "label": p.label,
                    "home": p.home,
                    "away": p.away,
                    "team": p.team,
                    "latest": latest.iter().any(|x| std::ptr::eq(*x, p)),
                    "rating": p.play.rating,
                    "reason": p.play.reason,
                    "record": p.play.record,
                }))
            })
            .collect();
        to_json(&all)
    }

    /// Saved play `i` of `plays()`, to watch.
    pub fn clip(&self, i: usize) -> Result<Clip, JsError> {
        let p = self
            .run
            .plays
            .get(i)
            .ok_or_else(|| JsError::new("no such play"))?;
        let replay = p
            .play
            .replay()
            .ok_or_else(|| JsError::new("that play didn't save"))?;
        Ok(Clip {
            start: replay.clone(),
            replay,
            home: p.home,
            away: p.away,
            buf: Vec::new(),
        })
    }

    /// JSON: the season's awards, once it's over (else `null`).
    pub fn awards(&self) -> String {
        to_json(&self.run.awards)
    }
}

/// The human team's game of the week in a watch mode (from
/// `League::watch`). Snapshots and play info as `Sim` gives them; while a
/// clip (a replay or a highlight) is on, they come from the clip.
#[wasm_bindgen]
pub struct Broadcast {
    inner: broadcast::Broadcast,
    home: usize,
    away: usize,
    /// The human team's side: 0 home, 1 away; `None` watching other teams.
    side: Option<usize>,
    buf: Vec<f32>,
}

#[wasm_bindgen]
impl Broadcast {
    pub fn step(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.inner.step();
        }
    }

    pub fn snapshot(&mut self) -> Vec<f32> {
        self.inner.write_snapshot(&mut self.buf);
        self.buf.clone()
    }

    #[wasm_bindgen(js_name = playInfo)]
    pub fn play_info(&self) -> String {
        to_json(&self.inner.play_info())
    }

    #[wasm_bindgen(js_name = playLog)]
    pub fn play_log(&self) -> String {
        to_json(&self.inner.play_log())
    }

    #[wasm_bindgen(js_name = pendingDecision)]
    pub fn pending_decision(&self) -> String {
        to_json(&self.inner.decision_info())
    }

    pub fn answer(&mut self, json: &str) -> bool {
        match serde_json::from_str::<Answer>(json) {
            Ok(a) => {
                self.inner.answer(a);
                true
            }
            Err(_) => false,
        }
    }

    /// Coach mode for the human team (P3): off, decisions plus every
    /// snap's call (`calls`), or decisions plus the calls in the chosen
    /// `situations` (JSON `sim::game::Situations`, fields optional).
    #[wasm_bindgen(js_name = setCoach)]
    pub fn set_coach(&mut self, on: bool, calls: bool, situations: &str) {
        let situations: Situations = serde_json::from_str(situations).unwrap_or_default();
        let coach = self.side.filter(|_| on).map(|team| Coach {
            team,
            calls,
            situations,
        });
        self.inner.set_coach(coach);
    }

    /// Skips to the start of the next period.
    #[wasm_bindgen(js_name = simPeriod)]
    pub fn sim_period(&mut self) {
        self.inner.sim_period();
    }

    #[wasm_bindgen(js_name = simToEnd)]
    pub fn sim_to_end(&mut self) {
        self.inner.sim_to_end();
    }

    /// Shows the last play again; false if there's none yet.
    pub fn replay(&mut self) -> bool {
        self.inner.replay()
    }

    /// Shows highlight `i` of `reel()`.
    #[wasm_bindgen(js_name = playClip)]
    pub fn play_clip(&mut self, i: usize) -> bool {
        self.inner.play_clip(i)
    }

    #[wasm_bindgen(js_name = stopClip)]
    pub fn stop_clip(&mut self) {
        self.inner.stop_clip();
    }

    /// The clip on screen ("Replay", "Touchdown"), or "" for the live game.
    #[wasm_bindgen(js_name = clipLabel)]
    pub fn clip_label(&self) -> String {
        self.inner.clip_label().unwrap_or_default().to_string()
    }

    /// The game is over and nothing is left to show.
    #[wasm_bindgen(js_name = isOver)]
    pub fn is_over(&self) -> bool {
        self.inner.is_over()
    }

    /// The final whistle has gone (clips may still be showing).
    #[wasm_bindgen(js_name = isFinal)]
    pub fn is_final(&self) -> bool {
        self.inner.world.game.over
    }

    /// League team ids: [home, away]; and the human team's side (0 home,
    /// 1 away, 2 watching other teams).
    pub fn teams(&self) -> Vec<u32> {
        vec![
            self.home as u32,
            self.away as u32,
            self.side.map_or(2, |s| s as u32),
        ]
    }

    /// JSON: the highlights so far: [{record, reason}].
    pub fn reel(&self) -> String {
        let r: Vec<Value> = self
            .inner
            .reel
            .iter()
            .map(|c| json!({ "record": c.record, "reason": c.reason }))
            .collect();
        to_json(&r)
    }

    /// JSON: the play-by-play so far.
    pub fn log(&self) -> String {
        to_json(&self.inner.log())
    }

    /// JSON: the box score so far.
    #[wasm_bindgen(js_name = boxScore)]
    pub fn box_score(&self) -> String {
        to_json(&self.inner.box_score())
    }

    /// JSON: the box score at the snap of the play on screen. In key
    /// moments the play has been run by then, and `boxScore` and `log`
    /// count it.
    #[wasm_bindgen(js_name = boxBefore)]
    pub fn box_before(&self) -> String {
        to_json(&self.inner.box_before())
    }

    /// JSON, before the snap: the play on screen as it will turn out, and
    /// the next one to be shown: {now, next}, each {info, log, record,
    /// before, after, missed, fourth} (what `playInfo` and `playLog` will
    /// give, its line of the play-by-play, the box score on either side of
    /// it, the plays before it that aren't shown, and on a 4th down what
    /// each choice was worth: {go, punt, field_goal}) or null.
    pub fn ahead(&self) -> String {
        let (now, next) = self.inner.ahead();
        let view = |c: Option<sim::broadcast::Coming>| {
            c.map(|c| {
                json!({
                    "info": c.replay.play_info(),
                    "log": c.replay.play_log(),
                    "record": c.record,
                    "before": c.before,
                    "after": c.after,
                    "missed": c.missed,
                    "fourth": c.fourth,
                })
            })
        };
        to_json(&json!({ "now": view(now), "next": view(next) }))
    }
}

/// A saved play to watch again (`League::clip`): it runs from the snap to
/// the end of the play, and can start over.
#[wasm_bindgen]
pub struct Clip {
    replay: Replay,
    start: Replay,
    home: usize,
    away: usize,
    buf: Vec<f32>,
}

#[wasm_bindgen]
impl Clip {
    pub fn step(&mut self, ticks: u32) {
        for _ in 0..ticks {
            if !self.replay.is_done() {
                self.replay.step();
            }
        }
    }

    pub fn snapshot(&mut self) -> Vec<f32> {
        self.replay.write_snapshot(&mut self.buf);
        self.buf.clone()
    }

    #[wasm_bindgen(js_name = playInfo)]
    pub fn play_info(&self) -> String {
        to_json(&self.replay.play_info())
    }

    #[wasm_bindgen(js_name = playLog)]
    pub fn play_log(&self) -> String {
        to_json(&self.replay.play_log())
    }

    /// The play log as it will be when the play is over.
    pub fn ahead(&self) -> String {
        let mut replay = self.start.clone();
        replay.play.run();
        to_json(&replay.play_log())
    }

    /// The play has run and settled.
    #[wasm_bindgen(js_name = isDone)]
    pub fn is_done(&self) -> bool {
        self.replay.is_done()
    }

    /// Back to the snap.
    pub fn restart(&mut self) {
        self.replay = self.start.clone();
    }

    /// League team ids: [home, away].
    pub fn teams(&self) -> Vec<u32> {
        vec![self.home as u32, self.away as u32]
    }
}

/// How much of a runner a team's starting (healthy) quarterback is
/// (`calling::runner`): what its playbook's QB runs go by unless set.
fn qb_runner(r: &Run, team: usize) -> f32 {
    let roster = r.roster(team);
    depth::order(&r.teams[team].depth, &roster, Position::Qb)
        .into_iter()
        .find_map(|id| roster.iter().find(|p| p.id == id && p.out == 0))
        .map_or(0.0, |p| {
            sim::calling::runner(&p.profile(&[0.0; ratings::ATTRS]))
        })
}
