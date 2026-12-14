//! The world the viewer watches: a running scrimmage of real plays.
//!
//! One offense drives against one defense (placeholder squads) with Uniform
//! play calls. Downs and distance advance from each play's result; a score,
//! turnover or failed 4th down starts a new drive from the 25. Between plays
//! the world holds a dead-ball pause and a pre-snap look so a watcher can
//! read the formation. Full game flow (clock, kicks, possessions) is Phase 5.
//!
//! Play `n` of a world uses random stream `derive(seed, n)` for its calls and
//! everything that happens in it, so any play replays on its own from its
//! setup and index.

use serde::Serialize;

use crate::ball::BallState;
use crate::body::{body, stature};
use crate::events::{Event, Outcome, PlayResult};
use crate::personnel::Squad;
use crate::play::{GOAL_OFFENSE, Phase, Play, PlaySetup};
use crate::playbook::{DefenseCall, OffenseCall};
use crate::players::ON_FIELD;
use crate::rng::Pcg32;
use crate::units::{FIELD_WIDTH, HASH_INSET, yard_line_to_x};

/// Snapshot layout: a header, then one fixed-size record per player.
/// Header: ball x, y, z, ball state, player count, play index, stage
/// (0 pre-snap, 1 live, 2 dead), event count, line of scrimmage x, first-down x.
pub const SNAPSHOT_HEADER: usize = 10;
/// Per-player record: x, y, vx, vy, flags (`FLAG_*` bits), height of his
/// feet off the turf (jumping), then his body (see [`crate::body`]): facing
/// (radians), pose code (index into [`crate::body::POSES`]), pose time, pose
/// direction (radians).
pub const SNAPSHOT_STRIDE: usize = 10;
pub const FLAG_CARRIER: u8 = 1;
pub const FLAG_ENGAGED: u8 = 2;
pub const FLAG_STUNNED: u8 = 4;
/// Watching the ball in the air.
pub const FLAG_TRACKING: u8 = 8;
/// The receiver the QB is looking at.
pub const FLAG_READ: u8 = 16;
/// Knocked off his feet (a truck, a stiff-arm, a tackle).
pub const FLAG_DOWN: u8 = 32;

/// Pause after the whistle, then the pre-snap look, in ticks.
const DEAD_BALL_TICKS: u64 = 45;
const PRE_SNAP_TICKS: u64 = 36;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Situation {
    pub down: u8,
    /// Yards to the line to gain.
    pub distance: f32,
    pub los_x: f32,
    pub ball_y: f32,
}

impl Situation {
    pub fn new_drive() -> Self {
        Self {
            down: 1,
            distance: 10.0,
            los_x: yard_line_to_x(25.0),
            ball_y: FIELD_WIDTH / 2.0,
        }
    }

    pub fn first_down_x(&self) -> f32 {
        (self.los_x + self.distance).min(GOAL_OFFENSE)
    }

    /// e.g. "3rd & 4 at OWN 32", "1st & Goal at OPP 6".
    pub fn label(&self) -> String {
        let down = match self.down {
            1 => "1st",
            2 => "2nd",
            3 => "3rd",
            _ => "4th",
        };
        let yard = (self.los_x - yard_line_to_x(0.0)).round() as i32;
        let spot = match yard {
            50 => "the 50".to_string(),
            y if y < 50 => format!("OWN {y}"),
            y => format!("OPP {}", 100 - y),
        };
        let to_go = if self.first_down_x() >= GOAL_OFFENSE {
            "Goal".to_string()
        } else {
            format!("{}", self.distance.round().max(1.0) as i32)
        };
        format!("{down} & {to_go} at {spot}")
    }

    /// The next situation after `r`.
    pub fn after(&self, r: &PlayResult) -> Self {
        match r.outcome {
            Outcome::Touchdown | Outcome::Interception | Outcome::FumbleLost | Outcome::Safety => {
                return Self::new_drive();
            }
            _ => {}
        }
        let incomplete = r.outcome == Outcome::Incomplete;
        let los_x = if incomplete {
            self.los_x
        } else {
            r.spot_x.clamp(yard_line_to_x(1.0), yard_line_to_x(99.0))
        };
        let ball_y = if incomplete {
            self.ball_y
        } else {
            r.spot_y.clamp(HASH_INSET, FIELD_WIDTH - HASH_INSET)
        };
        let line_to_gain = self.first_down_x();
        if los_x >= line_to_gain {
            Self {
                down: 1,
                distance: (GOAL_OFFENSE - los_x).min(10.0),
                los_x,
                ball_y,
            }
        } else if self.down >= 4 {
            Self::new_drive()
        } else {
            Self {
                down: self.down + 1,
                distance: line_to_gain - los_x,
                los_x,
                ball_y,
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    PreSnap { snap_at: u64 },
    Live,
    Dead { next_at: u64 },
}

#[derive(Clone, Debug)]
pub struct World {
    pub seed: u64,
    pub tick: u64,
    pub play_index: u64,
    pub situation: Situation,
    pub play: Play,
    pub squads: [Squad; 2],
    stage: Stage,
}

impl World {
    pub fn new(seed: u64) -> Self {
        let mut team_rng = Pcg32::derive(seed, u64::MAX);
        let squads = [
            Squad::placeholder(&mut team_rng),
            Squad::placeholder(&mut team_rng),
        ];
        let situation = Situation::new_drive();
        let play = scrimmage_play(seed, 0, &situation, &squads);
        Self {
            seed,
            tick: 0,
            play_index: 0,
            situation,
            play,
            squads,
            stage: Stage::PreSnap {
                snap_at: PRE_SNAP_TICKS,
            },
        }
    }

    /// Advances the world by one tick.
    pub fn step(&mut self) {
        self.tick += 1;
        match self.stage {
            Stage::PreSnap { snap_at } => {
                if self.tick >= snap_at {
                    self.stage = Stage::Live;
                    self.play.step();
                }
            }
            Stage::Live => {
                self.play.step();
                if self.play.is_over() {
                    self.stage = Stage::Dead {
                        next_at: self.tick + DEAD_BALL_TICKS,
                    };
                }
            }
            Stage::Dead { next_at } => {
                // Players pull up and the ball settles while the next play is set.
                self.play.step();
                if self.tick >= next_at {
                    self.next_play();
                }
            }
        }
    }

    fn next_play(&mut self) {
        if let Some(r) = &self.play.result {
            self.situation = self.situation.after(r);
        }
        self.play_index += 1;
        self.play = scrimmage_play(self.seed, self.play_index, &self.situation, &self.squads);
        self.stage = Stage::PreSnap {
            snap_at: self.tick + PRE_SNAP_TICKS,
        };
    }

    fn stage_code(&self) -> u8 {
        match self.stage {
            Stage::PreSnap { .. } => 0,
            Stage::Live => 1,
            Stage::Dead { .. } => 2,
        }
    }

    /// Writes the render snapshot (see [`SNAPSHOT_HEADER`], [`SNAPSHOT_STRIDE`]) into `out`.
    pub fn write_snapshot(&self, out: &mut Vec<f32>) {
        out.clear();
        let p = &self.play;
        let b = p.ball.pos;
        out.extend_from_slice(&[
            b.x,
            b.y,
            b.z,
            f32::from(p.ball.state as u8),
            p.players.len() as f32,
            self.play_index as f32,
            f32::from(self.stage_code()),
            p.events.len() as f32,
            self.situation.los_x,
            self.situation.first_down_x(),
        ]);
        for i in 0..p.players.len() {
            let (pos, vel) = (p.players.pos[i], p.players.vel[i]);
            let mut flags = 0;
            if p.holder == Some(i) {
                flags |= FLAG_CARRIER;
            }
            if p.engaged[i].is_some() {
                flags |= FLAG_ENGAGED;
            }
            if p.tick < p.stun_until[i] {
                flags |= FLAG_STUNNED;
            }
            if p.tick < p.floored[i] {
                flags |= FLAG_DOWN;
            }
            if p.phase == Phase::Air && p.tracking(i) {
                flags |= FLAG_TRACKING;
            }
            if p.phase == Phase::Backfield && p.eyes == Some(i) {
                flags |= FLAG_READ;
            }
            let b = body(p, i);
            out.extend_from_slice(&[
                pos.x,
                pos.y,
                vel.x,
                vel.y,
                f32::from(flags),
                p.players.z[i],
                b.facing,
                f32::from(b.pose.code()),
                b.t,
                b.dir,
            ]);
        }
    }

    /// FNV-1a hash over the full physical state, for determinism checks.
    pub fn state_hash(&self) -> u64 {
        let mut h = Fnv::default();
        h.u64(self.tick);
        h.u64(self.play_index);
        let p = &self.play;
        for i in 0..p.players.len() {
            let (pos, vel) = (p.players.pos[i], p.players.vel[i]);
            h.f32s(&[pos.x, pos.y, vel.x, vel.y, p.players.z[i]]);
        }
        let (b, bv) = (p.ball.pos, p.ball.vel);
        h.f32s(&[b.x, b.y, b.z, bv.x, bv.y, bv.z]);
        h.u64(p.ball.state as u64);
        h.u64(p.events.len() as u64);
        h.0
    }

    pub fn ball_is_held(&self) -> bool {
        self.play.ball.state == BallState::Held
    }

    /// Static facts about the current play, for the viewer.
    pub fn play_info(&self) -> PlayInfo<'_> {
        let p = &self.play;
        let formation = p.setup.offense.formation();
        PlayInfo {
            index: self.play_index,
            situation: self.situation.label(),
            los_x: self.situation.los_x,
            first_down_x: self.situation.first_down_x(),
            formation: formation.name,
            personnel: formation.personnel.label(),
            play: p.setup.offense.play_name(),
            package: p.setup.defense.package.label(),
            coverage: p.setup.defense.coverage.label(),
            players: (0..ON_FIELD)
                .map(|i| PlayerInfo {
                    label: p.roles[i].label(),
                    position: p.players.position[i].label(),
                    offense: i < 11,
                    height: stature(p.players.skills[i].height),
                    mass: p.players.phys[i].mass,
                })
                .collect(),
            diagram: &p.diagram,
        }
    }

    /// What has happened on the current play so far.
    pub fn play_log(&self) -> PlayLog<'_> {
        PlayLog {
            index: self.play_index,
            events: &self.play.events,
            result: self.play.result.as_ref(),
            summary: self.play.summary(),
            live: self.play.phase != Phase::Dead && self.play.phase != Phase::PreSnap,
        }
    }
}

/// Play `index` of a scrimmage seeded `seed`: Uniform calls, its own random stream.
pub fn scrimmage_play(seed: u64, index: u64, situation: &Situation, squads: &[Squad; 2]) -> Play {
    let mut rng = Pcg32::derive(seed, index);
    let offense = OffenseCall::uniform(&mut rng);
    let defense = DefenseCall::uniform(offense.formation().personnel, &mut rng);
    let setup = PlaySetup::new(
        situation.los_x,
        situation.ball_y,
        offense,
        defense,
        &squads[0],
        &squads[1],
    );
    Play::new(setup, rng)
}

#[derive(Serialize)]
pub struct PlayInfo<'a> {
    pub index: u64,
    pub situation: String,
    pub los_x: f32,
    pub first_down_x: f32,
    pub formation: &'static str,
    pub personnel: &'static str,
    pub play: String,
    pub package: &'static str,
    pub coverage: &'static str,
    pub players: Vec<PlayerInfo>,
    pub diagram: &'a crate::play::Diagram,
}

#[derive(Serialize)]
pub struct PlayerInfo {
    pub label: &'static str,
    pub position: &'static str,
    pub offense: bool,
    /// Yards tall.
    pub height: f32,
    /// Pounds.
    pub mass: f32,
}

#[derive(Serialize)]
pub struct PlayLog<'a> {
    pub index: u64,
    pub events: &'a [Event],
    pub result: Option<&'a PlayResult>,
    pub summary: Option<String>,
    pub live: bool,
}

struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv {
    fn bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }

    fn u64(&mut self, v: u64) {
        self.bytes(&v.to_le_bytes());
    }

    fn f32s(&mut self, vs: &[f32]) {
        for v in vs {
            self.bytes(&v.to_bits().to_le_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(seed: u64, ticks: u32) -> World {
        let mut w = World::new(seed);
        for _ in 0..ticks {
            w.step();
        }
        w
    }

    #[test]
    fn same_seed_same_world() {
        assert_eq!(run(11, 3000).state_hash(), run(11, 3000).state_hash());
    }

    #[test]
    fn different_seed_different_world() {
        assert_ne!(run(11, 3000).state_hash(), run(12, 3000).state_hash());
    }

    #[test]
    fn scrimmage_keeps_running_plays() {
        let w = run(5, 30 * 300);
        assert!(
            w.play_index >= 25,
            "only {} plays in 5 minutes",
            w.play_index
        );
    }

    #[test]
    fn a_play_replays_alone_from_its_index() {
        // Play 7 inside a running world matches play 7 rebuilt from scratch.
        let mut w = World::new(9);
        while w.play_index < 7 {
            w.step();
        }
        let mut alone = scrimmage_play(9, 7, &w.situation, &w.squads);
        let mut inside = w.play.clone();
        assert_eq!(alone.run(), inside.run());
    }

    #[test]
    fn snapshot_has_documented_layout() {
        let w = run(3, 10);
        let mut buf = Vec::new();
        w.write_snapshot(&mut buf);
        assert_eq!(buf.len(), SNAPSHOT_HEADER + SNAPSHOT_STRIDE * ON_FIELD);
        assert_eq!(buf[4] as usize, ON_FIELD);
    }

    #[test]
    fn downs_advance() {
        let s = Situation::new_drive();
        let short = PlayResult {
            kind: crate::events::PlayKind::Run,
            outcome: Outcome::Tackle,
            yards: 3.0,
            spot_x: s.los_x + 3.0,
            spot_y: s.ball_y,
            ticks: 100,
            time_to_throw: None,
            air_yards: None,
            yac: None,
            target: None,
            carrier: Some(1),
            throwaway: false,
            defensive_td: false,
            fumble: false,
            pass_rushers: 0,
            rush_wins: 0,
            run_blocked: 0,
            run_sheds: 0,
            pressure: None,
            scramble: false,
            contact_x: None,
        };
        let next = s.after(&short);
        assert_eq!((next.down, next.distance.round() as i32), (2, 7));
        assert_eq!(next.label(), "2nd & 7 at OWN 28");
        let long = PlayResult {
            spot_x: s.los_x + 12.0,
            ..short
        };
        assert_eq!(s.after(&long).down, 1);
    }
}
