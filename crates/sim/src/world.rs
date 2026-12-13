//! The simulated world: players, ball, clock, and randomness for one game.
//!
//! Phase 0: the world runs a throwing drill ([`crate::drill`]) so the whole
//! pipeline (physics → snapshot → WASM → renderer) can be exercised end to end.
//! Real plays replace the drill in Phase 1.

use crate::ball::{Ball, BallState};
use crate::drill::{self, Drill};
use crate::players::Players;
use crate::rng::Pcg32;
use crate::units::{DT, TICK_HZ, yard_line_to_x};

/// Ticks between decision updates (decisions run at 10 Hz, physics at 30 Hz).
pub const DECISION_INTERVAL: u64 = (TICK_HZ / 10) as u64;

/// Snapshot layout: a header, then one fixed-size record per player.
/// Header: ball x, y, z, ball state (as f32), player count.
pub const SNAPSHOT_HEADER: usize = 5;
/// Per-player record: x, y, vx, vy.
pub const SNAPSHOT_STRIDE: usize = 4;

#[derive(Clone, Debug)]
pub struct World {
    pub seed: u64,
    pub tick: u64,
    /// Line of scrimmage as a field `x` coordinate.
    pub los_x: f32,
    pub players: Players,
    pub ball: Ball,
    pub(crate) rng: Pcg32,
    pub(crate) drill: Drill,
}

impl World {
    pub fn new(seed: u64) -> Self {
        let mut world = Self {
            seed,
            tick: 0,
            los_x: yard_line_to_x(25.0),
            players: Players::default(),
            ball: Ball::held_at(crate::math::Vec3::ZERO),
            rng: Pcg32::derive(seed, 0),
            drill: Drill::default(),
        };
        drill::reset(&mut world);
        world
    }

    /// Advances the world by one tick.
    pub fn step(&mut self) {
        self.tick += 1;
        drill::update(self);
        self.players.step(DT);
        self.ball.step(DT, &mut self.rng);
    }

    pub fn is_decision_tick(&self) -> bool {
        self.tick.is_multiple_of(DECISION_INTERVAL)
    }

    /// Writes the render snapshot (see [`SNAPSHOT_HEADER`], [`SNAPSHOT_STRIDE`]) into `out`.
    pub fn write_snapshot(&self, out: &mut Vec<f32>) {
        out.clear();
        let b = self.ball.pos;
        out.extend_from_slice(&[
            b.x,
            b.y,
            b.z,
            f32::from(self.ball.state as u8),
            self.players.len() as f32,
        ]);
        for (p, v) in self.players.pos.iter().zip(&self.players.vel) {
            out.extend_from_slice(&[p.x, p.y, v.x, v.y]);
        }
    }

    /// FNV-1a hash over the full physical state, for determinism checks.
    pub fn state_hash(&self) -> u64 {
        let mut h = Fnv::default();
        h.u64(self.tick);
        for (p, v) in self.players.pos.iter().zip(&self.players.vel) {
            h.f32s(&[p.x, p.y, v.x, v.y]);
        }
        let (b, bv) = (self.ball.pos, self.ball.vel);
        h.f32s(&[b.x, b.y, b.z, bv.x, bv.y, bv.z]);
        h.u64(self.ball.state as u64);
        h.0
    }

    pub fn ball_is_held(&self) -> bool {
        self.ball.state == BallState::Held
    }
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
    fn snapshot_has_documented_layout() {
        let w = run(3, 10);
        let mut buf = Vec::new();
        w.write_snapshot(&mut buf);
        assert_eq!(buf.len(), SNAPSHOT_HEADER + SNAPSHOT_STRIDE * 22);
        assert_eq!(buf[4] as usize, 22);
    }
}
