//! Body contact: players are discs that can't overlap.
//!
//! Every pair (22 players → 231 pairs, cheap enough to check directly) that
//! overlaps is pushed apart, the lighter player moving more. Their closing
//! speed along the contact line is removed inelastically, conserving momentum,
//! so a heavier or faster player drives a lighter one back. That's what holds
//! a blocked rusher up and slows a runner who bumps a defender. It's a
//! placeholder: real engagements (Phase 3) and tackling duels (Phase 4) layer
//! on top.
//!
//! The ball carrier passes through his own teammates: runners slip through
//! creases between blockers that discs this size would otherwise seal.

use crate::math::Vec2;
use crate::players::{Players, Side};

/// Body radius in yards (contact at twice this).
pub const BODY_RADIUS: f32 = 0.42;
const CONTACT: f32 = 2.0 * BODY_RADIUS;

pub fn resolve(players: &mut Players, carrier: Option<usize>) {
    let n = players.len();
    for i in 0..n {
        for j in i + 1..n {
            if carrier.is_some_and(|c| (c == i || c == j) && Side::of(i) == Side::of(j)) {
                continue;
            }
            let d = players.pos[j] - players.pos[i];
            let dist_sq = d.length_sq();
            if dist_sq >= CONTACT * CONTACT {
                continue;
            }
            let dist = dist_sq.sqrt();
            // Exactly stacked players separate along +x (deterministic).
            let normal = if dist > 1e-5 {
                d / dist
            } else {
                Vec2::new(1.0, 0.0)
            };
            let (mi, mj) = (players.phys[i].mass, players.phys[j].mass);
            let (wi, wj) = (mj / (mi + mj), mi / (mi + mj));
            let overlap = CONTACT - dist;
            players.pos[i] -= normal * (overlap * wi);
            players.pos[j] += normal * (overlap * wj);
            let closing = (players.vel[j] - players.vel[i]).dot(normal);
            if closing < 0.0 {
                players.vel[i] += normal * (closing * wi);
                players.vel[j] -= normal * (closing * wj);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::players::{Physical, Position};
    use crate::rng::Pcg32;
    use crate::skills::{Profile, Skills};

    fn body(mass: f32) -> Profile {
        Profile {
            phys: Physical {
                speed: 9.0,
                accel: 8.0,
                cut: 12.0,
                mass,
                strength: 1.0,
            },
            skills: Skills::placeholder(Position::Lb, &mut Pcg32::new(1, 1)),
            ..Profile::default()
        }
    }

    #[test]
    fn overlap_is_removed_and_momentum_kept() {
        let mut p = Players::default();
        p.push(Position::Ol, body(300.0), Vec2::new(0.0, 0.0));
        p.push(Position::Lb, body(200.0), Vec2::new(0.5, 0.0));
        p.vel[0] = Vec2::new(3.0, 0.0);
        p.vel[1] = Vec2::new(-4.0, 0.0);
        let momentum = |p: &Players| p.vel[0] * 300.0 + p.vel[1] * 200.0;
        let before = momentum(&p);
        resolve(&mut p, None);
        assert!((p.pos[1].x - p.pos[0].x - CONTACT).abs() < 1e-5);
        assert!((momentum(&p) - before).length() < 1e-3);
        assert!(p.vel[1].x - p.vel[0].x >= -1e-5, "no longer closing");
        assert!(p.vel[0].x > 0.0, "the heavier player keeps driving");
    }
}
