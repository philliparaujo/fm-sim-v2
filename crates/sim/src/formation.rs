//! Offensive formations as data, and the structural read of an alignment
//! (receiver numbering, strength, end of the line) that both the route
//! assigner and the defense work from.
//!
//! A formation fixes the five linemen and lists the QB plus five skill spots.
//! Each spot is a depth behind the line of scrimmage plus a lateral position,
//! measured either from the ball or in from a sideline. Wide receivers use the
//! sideline, so they stay outside the numbers whichever hash the ball is on.
//! Formations are written strong right; [`Formation::align_side`] mirrors
//! the skill spots for a strong-left look (the play picks the side).

use crate::math::Vec2;
use crate::personnel::{OffPersonnel, Role};
use crate::units::FIELD_WIDTH;

#[derive(Clone, Copy, Debug)]
pub enum Lat {
    /// Yards from the ball; + is the offense's right (+y).
    Ball(f32),
    /// Yards in from a sideline: + measures from the right (+y) sideline, − from the left.
    Sideline(f32),
}

#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub role: Role,
    /// Yards behind the line of scrimmage.
    pub depth: f32,
    pub lat: Lat,
}

#[derive(Clone, Debug)]
pub struct Formation {
    pub name: &'static str,
    pub personnel: OffPersonnel,
    pub under_center: bool,
    /// The QB first, then five skill players.
    pub skill: [Spot; 6],
}

/// Linemen stand this far behind the line of scrimmage.
pub const LINE_DEPTH: f32 = 0.75;
const OL_SPLIT: f32 = 1.4;
const UNDER_CENTER: f32 = 1.65;
const GUN: f32 = 5.0;
const ON_LINE: f32 = 0.8;
const OFF_LINE: f32 = 1.8;
const SLOT_DEPTH: f32 = 1.4;
const INLINE: f32 = 0.9;
const TE_SPLIT: f32 = 4.2;
const WIDE: f32 = 7.0;
const SLOT_IN: f32 = 13.0;

const fn spot(role: Role, depth: f32, lat: Lat) -> Spot {
    Spot { role, depth, lat }
}

use Lat::{Ball, Sideline};
use Role::{A, Fb, H, Qb, Rb, Rb2, U, X, Y, Z};

pub const FORMATIONS: &[Formation] = &[
    // 11 personnel
    Formation {
        name: "Gun Doubles",
        personnel: OffPersonnel::P11,
        under_center: false,
        skill: [
            spot(Qb, GUN, Ball(0.0)),
            spot(Rb, GUN, Ball(-1.8)),
            spot(X, ON_LINE, Sideline(-WIDE)),
            spot(H, SLOT_DEPTH, Sideline(-SLOT_IN)),
            spot(Y, INLINE, Ball(TE_SPLIT)),
            spot(Z, OFF_LINE, Sideline(WIDE)),
        ],
    },
    Formation {
        name: "Gun Trips Right",
        personnel: OffPersonnel::P11,
        under_center: false,
        skill: [
            spot(Qb, GUN, Ball(0.0)),
            spot(Rb, GUN, Ball(-1.8)),
            spot(X, ON_LINE, Sideline(-WIDE)),
            spot(Y, INLINE, Ball(TE_SPLIT)),
            spot(H, SLOT_DEPTH, Sideline(SLOT_IN)),
            spot(Z, OFF_LINE, Sideline(WIDE)),
        ],
    },
    Formation {
        name: "Singleback",
        personnel: OffPersonnel::P11,
        under_center: true,
        skill: [
            spot(Qb, UNDER_CENTER, Ball(0.0)),
            spot(Rb, 7.0, Ball(0.0)),
            spot(X, ON_LINE, Sideline(-WIDE)),
            spot(H, SLOT_DEPTH, Sideline(-SLOT_IN)),
            spot(Y, INLINE, Ball(TE_SPLIT)),
            spot(Z, OFF_LINE, Sideline(WIDE)),
        ],
    },
    // 12 personnel
    Formation {
        name: "Singleback Ace",
        personnel: OffPersonnel::P12,
        under_center: true,
        skill: [
            spot(Qb, UNDER_CENTER, Ball(0.0)),
            spot(Rb, 7.0, Ball(0.0)),
            spot(U, INLINE, Ball(-TE_SPLIT)),
            spot(Y, INLINE, Ball(TE_SPLIT)),
            spot(X, ON_LINE, Sideline(-WIDE)),
            spot(Z, OFF_LINE, Sideline(WIDE)),
        ],
    },
    Formation {
        name: "Gun Y-Off",
        personnel: OffPersonnel::P12,
        under_center: false,
        skill: [
            spot(Qb, GUN, Ball(0.0)),
            spot(Rb, GUN, Ball(1.8)),
            spot(U, 2.0, Ball(-3.4)),
            spot(Y, INLINE, Ball(TE_SPLIT)),
            spot(X, ON_LINE, Sideline(-WIDE)),
            spot(Z, OFF_LINE, Sideline(WIDE)),
        ],
    },
    // 12 personnel with a fullback (a tight end in the backfield)
    Formation {
        name: "I-Form Pro",
        personnel: OffPersonnel::P12,
        under_center: true,
        skill: [
            spot(Qb, UNDER_CENTER, Ball(0.0)),
            spot(Fb, 4.3, Ball(0.0)),
            spot(Rb, 7.0, Ball(0.0)),
            spot(Y, INLINE, Ball(TE_SPLIT)),
            spot(X, ON_LINE, Sideline(-WIDE)),
            spot(Z, OFF_LINE, Sideline(WIDE)),
        ],
    },
    Formation {
        name: "Strong I",
        personnel: OffPersonnel::P12,
        under_center: true,
        skill: [
            spot(Qb, UNDER_CENTER, Ball(0.0)),
            spot(Fb, 4.3, Ball(1.6)),
            spot(Rb, 7.0, Ball(0.0)),
            spot(Y, INLINE, Ball(TE_SPLIT)),
            spot(X, ON_LINE, Sideline(-WIDE)),
            spot(Z, OFF_LINE, Sideline(WIDE)),
        ],
    },
    // 13 personnel
    Formation {
        name: "I-Form Tight",
        personnel: OffPersonnel::P13,
        under_center: true,
        skill: [
            spot(Qb, UNDER_CENTER, Ball(0.0)),
            spot(Fb, 4.3, Ball(0.0)),
            spot(Rb, 7.0, Ball(0.0)),
            spot(U, INLINE, Ball(-TE_SPLIT)),
            spot(Y, INLINE, Ball(TE_SPLIT)),
            spot(Z, OFF_LINE, Sideline(9.0)),
        ],
    },
    // 21 personnel: two running backs
    Formation {
        name: "Gun Split Backs",
        personnel: OffPersonnel::P21,
        under_center: false,
        skill: [
            spot(Qb, GUN, Ball(0.0)),
            spot(Rb, GUN, Ball(-1.8)),
            spot(Rb2, GUN, Ball(1.8)),
            spot(Y, INLINE, Ball(TE_SPLIT)),
            spot(X, ON_LINE, Sideline(-WIDE)),
            spot(Z, OFF_LINE, Sideline(WIDE)),
        ],
    },
    Formation {
        name: "Pistol Pony",
        personnel: OffPersonnel::P21,
        under_center: false,
        skill: [
            spot(Qb, 4.0, Ball(0.0)),
            spot(Rb, 7.0, Ball(0.0)),
            spot(Rb2, 4.3, Ball(-1.8)),
            spot(Y, INLINE, Ball(TE_SPLIT)),
            spot(X, ON_LINE, Sideline(-WIDE)),
            spot(Z, OFF_LINE, Sideline(WIDE)),
        ],
    },
    // 10 personnel
    Formation {
        name: "Gun Spread",
        personnel: OffPersonnel::P10,
        under_center: false,
        skill: [
            spot(Qb, GUN, Ball(0.0)),
            spot(Rb, GUN, Ball(1.8)),
            spot(X, ON_LINE, Sideline(-WIDE)),
            spot(H, SLOT_DEPTH, Sideline(-SLOT_IN)),
            spot(A, SLOT_DEPTH, Sideline(SLOT_IN)),
            spot(Z, OFF_LINE, Sideline(WIDE)),
        ],
    },
    Formation {
        name: "Gun Trips Open",
        personnel: OffPersonnel::P10,
        under_center: false,
        skill: [
            spot(Qb, GUN, Ball(0.0)),
            spot(Rb, GUN, Ball(-1.8)),
            spot(X, ON_LINE, Sideline(-WIDE)),
            spot(A, SLOT_DEPTH, Sideline(18.0)),
            spot(H, SLOT_DEPTH, Sideline(SLOT_IN)),
            spot(Z, OFF_LINE, Sideline(WIDE)),
        ],
    },
    // New formations go last: saved plays name one by its index.
    Formation {
        name: "Gun Bunch",
        personnel: OffPersonnel::P11,
        under_center: false,
        skill: [
            spot(Qb, GUN, Ball(0.0)),
            spot(Rb, GUN, Ball(-1.8)),
            spot(X, ON_LINE, Sideline(-WIDE)),
            spot(H, OFF_LINE, Ball(7.6)),
            spot(Y, INLINE, Ball(9.2)),
            spot(Z, OFF_LINE, Ball(10.8)),
        ],
    },
    Formation {
        name: "Pistol Doubles",
        personnel: OffPersonnel::P11,
        under_center: false,
        skill: [
            spot(Qb, 4.0, Ball(0.0)),
            spot(Rb, 7.0, Ball(0.0)),
            spot(X, ON_LINE, Sideline(-WIDE)),
            spot(H, SLOT_DEPTH, Sideline(-SLOT_IN)),
            spot(Y, INLINE, Ball(TE_SPLIT)),
            spot(Z, OFF_LINE, Sideline(WIDE)),
        ],
    },
];

impl Formation {
    /// Whether a fullback (or a second back) lines up in the backfield.
    pub fn has_fullback(&self) -> bool {
        self.skill.iter().any(|s| matches!(s.role, Fb | Rb2))
    }

    /// On-field order: LT, LG, C, RG, RT, then the skill spots (QB first).
    pub fn roles(&self) -> [Role; 11] {
        let mut roles = [Role::C; 11];
        roles[..5].copy_from_slice(&[Role::Lt, Role::Lg, Role::C, Role::Rg, Role::Rt]);
        for (r, s) in roles[5..].iter_mut().zip(&self.skill) {
            *r = s.role;
        }
        roles
    }

    /// Field positions in [`Formation::roles`] order.
    pub fn align(&self, los_x: f32, ball_y: f32) -> [Vec2; 11] {
        self.align_side(los_x, ball_y, false)
    }

    /// [`Formation::align`], with the skill spots mirrored across the ball
    /// when `mirrored` (the strong side to the offense's left). The line
    /// keeps its order, left tackle on the left.
    pub fn align_side(&self, los_x: f32, ball_y: f32, mirrored: bool) -> [Vec2; 11] {
        let mut out = [Vec2::ZERO; 11];
        for (k, p) in out[..5].iter_mut().enumerate() {
            *p = Vec2::new(los_x - LINE_DEPTH, ball_y + (k as f32 - 2.0) * OL_SPLIT);
        }
        for (p, s) in out[5..].iter_mut().zip(&self.skill) {
            let side = if mirrored { -1.0 } else { 1.0 };
            let y = match s.lat {
                Lat::Ball(dy) => ball_y + side * dy,
                Lat::Sideline(inset) if (inset < 0.0) != mirrored => inset.abs(),
                Lat::Sideline(inset) => FIELD_WIDTH - inset.abs(),
            };
            *p = Vec2::new(los_x - s.depth, y);
        }
        out
    }
}

/// The structure of an offensive alignment, as both sides read it.
#[derive(Clone, Debug)]
pub struct OffenseRead {
    /// Receivers on each side (index 0 = offense's left, 1 = right), outside → in.
    pub sides: [Vec<usize>; 2],
    /// Backs in the backfield.
    pub backs: Vec<usize>,
    /// +1 if the offense is strong to its right, −1 if to its left.
    pub strong: f32,
    /// y of the outermost player attached to the line on each side.
    pub line_ends: [f32; 2],
}

impl OffenseRead {
    pub fn new(roles: &[Role; 11], spots: &[Vec2; 11], los_x: f32, ball_y: f32) -> Self {
        let mut sides: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
        let mut backs = Vec::new();
        let mut line_ends = [ball_y, ball_y];
        let mut tight_end_side = None;
        for (i, (&role, &p)) in roles.iter().zip(spots).enumerate() {
            let dy = p.y - ball_y;
            let depth = los_x - p.x;
            let attached =
                role.is_lineman() || (role.is_tight_end() && depth < 1.3 && dy.abs() < 6.0);
            if attached {
                line_ends[0] = line_ends[0].min(p.y);
                line_ends[1] = line_ends[1].max(p.y);
            }
            if role == Role::Y {
                tight_end_side = Some(usize::from(dy > 0.0));
            }
            if !role.is_eligible() {
                continue;
            }
            if role.is_back() && dy.abs() < 4.0 && depth > 2.5 {
                backs.push(i);
            } else {
                sides[usize::from(dy > 0.0)].push(i);
            }
        }
        for side in &mut sides {
            side.sort_by(|&a, &b| {
                (spots[b].y - ball_y)
                    .abs()
                    .total_cmp(&(spots[a].y - ball_y).abs())
            });
        }
        let strong = match sides[1].len().cmp(&sides[0].len()) {
            core::cmp::Ordering::Greater => 1.0,
            core::cmp::Ordering::Less => -1.0,
            core::cmp::Ordering::Equal => match tight_end_side {
                Some(0) => -1.0,
                _ => 1.0,
            },
        };
        Self {
            sides,
            backs,
            strong,
            line_ends,
        }
    }

    /// Index into [`OffenseRead::sides`] for the strong side.
    pub fn strong_index(&self) -> usize {
        usize::from(self.strong > 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::{HASH_INSET, yard_line_to_x};

    #[test]
    fn formations_match_their_personnel() {
        for f in FORMATIONS {
            let roles = f.roles();
            let backs = roles
                .iter()
                .filter(|r| matches!(r, Role::Rb | Role::Rb2))
                .count();
            let tes = roles
                .iter()
                .filter(|r| r.is_tight_end() || **r == Role::Fb)
                .count();
            let wrs = roles
                .iter()
                .filter(|r| matches!(r, Role::X | Role::Z | Role::H | Role::A))
                .count();
            assert_eq!((backs, tes, wrs), f.personnel.counts(), "{}", f.name);
            assert_eq!(roles.iter().filter(|r| **r == Role::Qb).count(), 1);
        }
    }

    #[test]
    fn nobody_overlaps_at_the_snap() {
        let los = yard_line_to_x(30.0);
        for ball_y in [HASH_INSET, FIELD_WIDTH / 2.0, FIELD_WIDTH - HASH_INSET] {
            for f in FORMATIONS {
                let spots = f.align(los, ball_y);
                for a in 0..11 {
                    assert!(spots[a].x < los, "{} offside", f.name);
                    assert!((0.0..=FIELD_WIDTH).contains(&spots[a].y));
                    for b in a + 1..11 {
                        assert!(spots[a].distance(spots[b]) > 0.84, "{} overlaps", f.name);
                    }
                }
            }
        }
    }

    #[test]
    fn trips_reads_strong_right() {
        let f = FORMATIONS
            .iter()
            .find(|f| f.name == "Gun Trips Right")
            .unwrap();
        let los = yard_line_to_x(30.0);
        let ball_y = FIELD_WIDTH / 2.0;
        let read = OffenseRead::new(&f.roles(), &f.align(los, ball_y), los, ball_y);
        assert_eq!(read.strong, 1.0);
        assert_eq!(read.sides[1].len(), 3);
        assert_eq!(read.sides[0].len(), 1);
        assert_eq!(read.backs.len(), 1);
        let roles = f.roles();
        assert_eq!(roles[read.sides[1][0]], Role::Z, "#1 is the widest");
    }
}
