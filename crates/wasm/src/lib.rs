//! Browser API. Kept thin: it owns sim objects and copies state out as flat
//! arrays (per-tick snapshots) or JSON (per-play facts); all logic lives in
//! the `sim` and `league` crates.
//!
//! - [`Sim`]: the watched game (the debug viewer).
//! - [`League`]: a run from the draft to the champion (`league::Run`):
//!   JSON views out, plain arguments or JSON in, and a versioned save.

use league::Run;
use league::depth;
use league::player::Player;
use league::ratings::{self, Attr};
use league::season::Stage;
use league::stats::{self, Category};
use league::training::TrainingPlan;
use serde_json::{Value, json};
use sim::World;
use sim::game::{Answer, Coach, Game, GameConfig};
use sim::personnel::Squad;
use sim::players::Position;
use sim::rng::Pcg32;
use sim::units::{ENDZONE_DEPTH, FIELD_WIDTH, GRAVITY, HASH_INSET, TICK_HZ, TOTAL_LENGTH};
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
            team: team as usize,
            calls,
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

/// A player as the screens show him: ratings with grades.
fn player_view(p: &Player) -> Value {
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
        "team": p.team,
        "rookie": p.rookie,
        "drafted": p.drafted,
        "out": p.out,
        "moves": p.moves.iter().map(|m| m.label()).collect::<Vec<_>>(),
        "key": ratings::weights(p.position).iter().map(|(a, _)| a.abbr()).collect::<Vec<_>>(),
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
            "onClock": r.draft.on_clock(),
            "round": r.draft.round(),
            "pick": r.draft.picks.len() + 1,
            "champion": r.champion,
            "seeds": r.seeds,
            "news": r.news.iter().rev().take(30).collect::<Vec<_>>(),
        }))
    }

    /// JSON: every team's identity, record and strength.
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
                    "division": r.division_of(t.id),
                    "strategy": t.strategy,
                    "tendencies": t.tendencies,
                    "strength": league::team::strength(r.roster(t.id).into_iter()),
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
        to_json(&players.into_iter().map(player_view).collect::<Vec<_>>())
    }

    /// JSON: one player, with his season lines and rating percentiles
    /// among everyone generated at his position.
    pub fn player(&self, id: u32) -> String {
        let Some(p) = self.run.player(id) else {
            return error("no such player");
        };
        let (attrs, ovr) = stats::rating_percentiles(p, &self.run.players);
        let mut view = player_view(p);
        view["percentiles"] = json!({
            "ovr": ovr,
            "ratings": attrs.iter().map(|(a, pct)| json!({ "attr": a.abbr(), "pct": pct })).collect::<Vec<_>>(),
        });
        view["season"] = json!(self.run.season.get(&id));
        view["postseason"] = json!(self.run.postseason.get(&id));
        to_json(&view)
    }

    /// JSON: the draft pool, best first, and the picks so far.
    pub fn draft(&self) -> String {
        let mut pool = self.run.pool();
        pool.sort_by_key(|p| (std::cmp::Reverse(p.ovr()), p.id));
        to_json(&json!({
            "pool": pool.into_iter().map(player_view).collect::<Vec<_>>(),
            "picks": self.run.draft.picks,
            "order": self.run.draft.order,
            "suggestion": self.run.suggest(),
        }))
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

    /// JSON: each position's order, the fullback and the returner.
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
        to_json(&json!({
            "order": order,
            "manual": t.depth.manual.keys().map(|p| p.label()).collect::<Vec<_>>(),
            "fullback": t.depth.fullback,
            "returner": depth::returner(&t.depth, &roster),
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

    /// Names the fullback (−1 for the second RB).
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

    /// Names the returner (−1 for automatic).
    #[wasm_bindgen(js_name = setReturner)]
    pub fn set_returner(&mut self, team: usize, player: i64) -> String {
        let id = u32::try_from(player).ok();
        to_json(
            &self
                .run
                .set_returner(team, id)
                .err()
                .map(|e| json!({ "error": e })),
        )
    }

    /// Sets the week's training from JSON like
    /// `{"focus":[{"position":"Wr","attr":"Rte"}],"intensity":"Hard","install":"PassRush"}`.
    #[wasm_bindgen(js_name = setTraining)]
    pub fn set_training(&mut self, team: usize, plan: &str) -> String {
        let result = serde_json::from_str::<TrainingPlan>(plan)
            .map_err(|e| e.to_string())
            .and_then(|plan| self.run.set_training(team, plan));
        to_json(&result.err().map(|e| json!({ "error": e })))
    }

    /// JSON: the team's plan and the scouting report on its next opponent.
    pub fn training(&self, team: usize) -> String {
        let Some(t) = self.run.teams.get(team) else {
            return error("no such team");
        };
        to_json(&json!({ "plan": t.training, "scouting": self.run.scouting(team) }))
    }

    /// Turns injuries on or off (D16).
    #[wasm_bindgen(js_name = setInjuries)]
    pub fn set_injuries(&mut self, on: bool) {
        self.run.injuries = on;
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

    /// JSON: game `index`'s box score (results are in the order played).
    pub fn game(&self, index: usize) -> String {
        match self.run.results.get(index) {
            Some(g) => to_json(g),
            None => error("no such game"),
        }
    }

    /// JSON: every game's score: (week, round, home, away, score).
    pub fn scores(&self) -> String {
        let s: Vec<Value> = self
            .run
            .results
            .iter()
            .map(|g| json!([g.week, g.round, g.home, g.away, g.score]))
            .collect();
        to_json(&s)
    }

    /// JSON: the top `n` in each stat category: {label: [[id, value]]}.
    pub fn leaders(&self, n: usize) -> String {
        let l: serde_json::Map<String, Value> = Category::ALL
            .iter()
            .map(|&c| {
                (
                    c.label().to_string(),
                    json!(stats::leaders(&self.run.season, c, n)),
                )
            })
            .collect();
        to_json(&l)
    }

    /// JSON: the season's awards, once it's over (else `null`).
    pub fn awards(&self) -> String {
        to_json(&self.run.awards)
    }
}
