//! Phase 0 throwing drill: a stand-in for real plays that exercises the 3D ball,
//! player movement, decision timing and per-rep random streams.
//!
//! Each rep: both units line up (offense 11 personnel shotgun, defense 4-2-5
//! nickel); the QB throws to a random spot with a random trajectory; the
//! nearest receiver and defender run to it; the ball lands, bounces and rolls;
//! both chase it; then the rep resets. Replaced by real plays in Phase 1, along
//! with these hard-coded alignments (formations become data).

use crate::ball::{Ball, BallState, Trajectory, ground_distance, launch_velocity};
use crate::math::{Vec2, Vec3};
use crate::players::{Players, Side, Slot};
use crate::rng::Pcg32;
use crate::units::{FIELD_WIDTH, seconds_to_ticks};
use crate::world::World;

/// QB release height (yards).
const RELEASE_HEIGHT: f32 = 2.2;
/// Height the throw is aimed at (a receiver's chest).
const CATCH_HEIGHT: f32 = 1.5;

/// (slot, yards off the line of scrimmage, yards from the ball; +y = offense's right).
const OFFENSE_11_SHOTGUN: [(Slot, f32, f32); 11] = [
    (Slot::Lt, 0.8, -2.8),
    (Slot::Lg, 0.8, -1.4),
    (Slot::C, 0.8, 0.0),
    (Slot::Rg, 0.8, 1.4),
    (Slot::Rt, 0.8, 2.8),
    (Slot::Te, 0.9, 4.2),
    (Slot::X, 0.8, -21.0),
    (Slot::Z, 1.8, 19.0),
    (Slot::Slot, 1.8, -14.0),
    (Slot::Qb, 5.0, 0.0),
    (Slot::Rb, 5.2, 1.6),
];

const DEFENSE_425_NICKEL: [(Slot, f32, f32); 11] = [
    (Slot::Le, 1.0, 5.4),
    (Slot::Dt, 1.0, 1.0),
    (Slot::Nt, 1.0, -0.7),
    (Slot::Re, 1.0, -4.0),
    (Slot::Mlb, 5.5, -1.0),
    (Slot::Wlb, 5.5, 3.0),
    (Slot::Cb1, 6.5, -21.0),
    (Slot::Cb2, 7.0, 19.0),
    (Slot::Nb, 5.0, -14.0),
    (Slot::Fs, 13.0, -5.0),
    (Slot::Ss, 11.0, 8.0),
];

#[derive(Clone, Debug, Default)]
pub(crate) struct Drill {
    rep: u64,
    phase: Phase,
    /// The receiver and defender assigned to go get the ball this rep.
    chasers: [Option<usize>; 2],
}

#[derive(Clone, Copy, Debug, Default)]
enum Phase {
    #[default]
    Setup,
    PreThrow {
        throw_at: u64,
    },
    BallInAir,
    BallLoose {
        reset_at: Option<u64>,
    },
}

/// Lines both units up for a new rep with a fresh random stream.
pub(crate) fn reset(w: &mut World) {
    w.drill.rep += 1;
    w.rng = Pcg32::derive(w.seed, w.drill.rep);
    let ball_y = FIELD_WIDTH / 2.0;

    let mut players = Players::default();
    for &(slot, depth, dy) in &OFFENSE_11_SHOTGUN {
        players.push(slot, Vec2::new(w.los_x - depth, ball_y + dy));
    }
    for &(slot, depth, dy) in &DEFENSE_425_NICKEL {
        players.push(slot, Vec2::new(w.los_x + depth, ball_y + dy));
    }
    w.players = players;

    let qb = qb_hand(w);
    w.ball = Ball::held_at(qb);
    let delay = seconds_to_ticks(w.rng.range(1.0, 1.6));
    w.drill.phase = Phase::PreThrow {
        throw_at: w.tick + u64::from(delay),
    };
    w.drill.chasers = [None, None];
}

pub(crate) fn update(w: &mut World) {
    match w.drill.phase {
        Phase::Setup => reset(w),
        Phase::PreThrow { throw_at } => {
            w.ball.pos = qb_hand(w);
            if w.tick >= throw_at {
                throw(w);
            }
        }
        Phase::BallInAir => {
            if w.ball.state == BallState::Loose {
                w.drill.phase = Phase::BallLoose { reset_at: None };
            }
        }
        Phase::BallLoose { reset_at } => {
            if w.is_decision_tick() {
                let spot = w.ball.pos.xy();
                for i in w.drill.chasers.into_iter().flatten() {
                    w.players.goal[i] = Some(spot);
                }
            }
            match reset_at {
                None if w.ball.is_at_rest() => {
                    w.drill.phase = Phase::BallLoose {
                        reset_at: Some(w.tick + u64::from(seconds_to_ticks(1.0))),
                    };
                }
                Some(at) if w.tick >= at => reset(w),
                _ => {}
            }
        }
    }
}

fn throw(w: &mut World) {
    let from = qb_hand(w);
    let target = Vec3::new(
        w.los_x + w.rng.range(5.0, 40.0),
        w.rng.range(4.0, FIELD_WIDTH - 4.0),
        CATCH_HEIGHT,
    );
    let trajectory = match w.rng.below(3) {
        0 => Trajectory::Bullet,
        1 => Trajectory::Touch,
        _ => Trajectory::Lob,
    };
    let t = trajectory.flight_time(ground_distance(from, target));
    w.ball.launch(launch_velocity(from, target, t));

    let spot = target.xy();
    let receiver = nearest(&w.players, spot, |s| {
        matches!(s, Slot::X | Slot::Z | Slot::Slot | Slot::Te | Slot::Rb)
    });
    let defender = nearest(&w.players, spot, |s| {
        s.side() == Side::Defense && !matches!(s, Slot::Le | Slot::Dt | Slot::Nt | Slot::Re)
    });
    w.drill.chasers = [receiver, defender];
    for i in w.drill.chasers.into_iter().flatten() {
        w.players.goal[i] = Some(spot);
    }
    w.drill.phase = Phase::BallInAir;
}

fn qb_hand(w: &World) -> Vec3 {
    let qb = w
        .players
        .index_of(Slot::Qb)
        .expect("drill always fields a QB");
    w.players.pos[qb].extend(RELEASE_HEIGHT)
}

fn nearest(players: &Players, spot: Vec2, eligible: impl Fn(Slot) -> bool) -> Option<usize> {
    (0..players.len())
        .filter(|&i| eligible(players.slot[i]))
        .min_by(|&a, &b| {
            let da = (players.pos[a] - spot).length_sq();
            let db = (players.pos[b] - spot).length_sq();
            da.total_cmp(&db)
        })
}

#[cfg(test)]
mod tests {
    use crate::world::World;

    #[test]
    fn drill_cycles_through_many_reps() {
        let mut w = World::new(5);
        for _ in 0..30 * 120 {
            w.step();
        }
        assert!(w.drill.rep >= 10, "only {} reps in 2 minutes", w.drill.rep);
    }
}
