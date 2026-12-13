//! On-field players, stored as parallel arrays (one entry per player) so the hot
//! loops walk contiguous memory and nothing is allocated per tick.
//!
//! Movement model: each player has a desired velocity, and the actual velocity
//! moves toward it, limited by `max_accel` (yards/s²) and capped at `max_speed`
//! (yards/s). Ratings will set these two per player; Phase 0 uses
//! position-based defaults.

use crate::math::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Offense,
    Defense,
}

/// A player's on-field slot for the current play. The offense's left is −y.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Slot {
    Qb,
    Rb,
    /// Split end, on the line, wide to the offense's left.
    X,
    /// Flanker, off the line, wide right.
    Z,
    Slot,
    Te,
    Lt,
    Lg,
    C,
    Rg,
    Rt,
    /// Edge rusher over the offense's right side.
    Le,
    Dt,
    Nt,
    /// Edge rusher over the offense's left side.
    Re,
    Mlb,
    Wlb,
    Cb1,
    Cb2,
    Nb,
    Fs,
    Ss,
}

impl Slot {
    pub const ALL: [Slot; 22] = [
        Slot::Qb,
        Slot::Rb,
        Slot::X,
        Slot::Z,
        Slot::Slot,
        Slot::Te,
        Slot::Lt,
        Slot::Lg,
        Slot::C,
        Slot::Rg,
        Slot::Rt,
        Slot::Le,
        Slot::Dt,
        Slot::Nt,
        Slot::Re,
        Slot::Mlb,
        Slot::Wlb,
        Slot::Cb1,
        Slot::Cb2,
        Slot::Nb,
        Slot::Fs,
        Slot::Ss,
    ];

    pub fn from_index(i: u8) -> Option<Slot> {
        Self::ALL.get(usize::from(i)).copied()
    }

    pub fn side(self) -> Side {
        if (self as u8) <= (Slot::Rt as u8) {
            Side::Offense
        } else {
            Side::Defense
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Slot::Qb => "QB",
            Slot::Rb => "RB",
            Slot::X => "X",
            Slot::Z => "Z",
            Slot::Slot => "SL",
            Slot::Te => "TE",
            Slot::Lt => "LT",
            Slot::Lg => "LG",
            Slot::C => "C",
            Slot::Rg => "RG",
            Slot::Rt => "RT",
            Slot::Le => "LE",
            Slot::Dt => "DT",
            Slot::Nt => "NT",
            Slot::Re => "RE",
            Slot::Mlb => "MLB",
            Slot::Wlb => "WLB",
            Slot::Cb1 => "CB",
            Slot::Cb2 => "CB",
            Slot::Nb => "NB",
            Slot::Fs => "FS",
            Slot::Ss => "SS",
        }
    }

    /// Placeholder physical profile (top speed, acceleration) until ratings exist.
    fn default_motion(self) -> (f32, f32) {
        match self {
            Slot::X | Slot::Z | Slot::Slot | Slot::Cb1 | Slot::Cb2 | Slot::Nb => (10.0, 9.0),
            Slot::Rb | Slot::Fs | Slot::Ss => (9.6, 9.0),
            Slot::Qb | Slot::Te | Slot::Mlb | Slot::Wlb => (8.8, 8.0),
            Slot::Le | Slot::Re => (8.6, 8.0),
            Slot::Dt | Slot::Nt => (7.6, 7.0),
            Slot::Lt | Slot::Lg | Slot::C | Slot::Rg | Slot::Rt => (7.2, 6.5),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Players {
    pub slot: Vec<Slot>,
    pub pos: Vec<Vec2>,
    pub vel: Vec<Vec2>,
    /// Where the player is trying to go this tick, if anywhere.
    pub goal: Vec<Option<Vec2>>,
    pub max_speed: Vec<f32>,
    pub max_accel: Vec<f32>,
}

impl Players {
    pub fn len(&self) -> usize {
        self.slot.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slot.is_empty()
    }

    pub fn push(&mut self, slot: Slot, pos: Vec2) {
        let (speed, accel) = slot.default_motion();
        self.slot.push(slot);
        self.pos.push(pos);
        self.vel.push(Vec2::ZERO);
        self.goal.push(None);
        self.max_speed.push(speed);
        self.max_accel.push(accel);
    }

    pub fn index_of(&self, slot: Slot) -> Option<usize> {
        self.slot.iter().position(|&s| s == slot)
    }

    /// Moves every player one tick toward their goal (or to a stop).
    pub fn step(&mut self, dt: f32) {
        for i in 0..self.len() {
            let desired = match self.goal[i] {
                Some(goal) => {
                    let to_goal = goal - self.pos[i];
                    let dist = to_goal.length();
                    // Never faster than the speed from which the player can still
                    // stop at the goal (v² = 2·a·d), so arrivals don't overshoot.
                    let stoppable = (2.0 * self.max_accel[i] * dist).sqrt();
                    to_goal.normalized_or_zero() * self.max_speed[i].min(stoppable)
                }
                None => Vec2::ZERO,
            };
            let dv = (desired - self.vel[i]).clamp_length(self.max_accel[i] * dt);
            self.vel[i] = (self.vel[i] + dv).clamp_length(self.max_speed[i]);
            self.pos[i] += self.vel[i] * dt;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::DT;

    #[test]
    fn sides_split_at_right_tackle() {
        assert_eq!(Slot::Rt.side(), Side::Offense);
        assert_eq!(Slot::Le.side(), Side::Defense);
        assert_eq!(
            Slot::ALL
                .iter()
                .filter(|s| s.side() == Side::Offense)
                .count(),
            11
        );
    }

    #[test]
    fn player_reaches_goal_without_exceeding_limits() {
        let mut p = Players::default();
        p.push(Slot::X, Vec2::new(0.0, 0.0));
        p.goal[0] = Some(Vec2::new(20.0, 0.0));
        let mut prev = Vec2::ZERO;
        for _ in 0..30 * 5 {
            p.step(DT);
            assert!(p.vel[0].length() <= p.max_speed[0] + 1e-4);
            assert!((p.vel[0] - prev).length() <= p.max_accel[0] * DT + 1e-4);
            prev = p.vel[0];
        }
        assert!((p.pos[0] - Vec2::new(20.0, 0.0)).length() < 0.5);
    }
}
