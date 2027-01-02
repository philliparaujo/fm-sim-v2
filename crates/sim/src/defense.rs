//! Defensive alignment and assignments, worked out at the snap from the
//! offense's actual alignment (plan §5.2): corners go to the widest receivers,
//! the nickel and dime to the slots, the front sets to the strength, and man
//! matchups are paired by where players stand, not by their labels.
//!
//! Fronts: the 4-3 family sets ends outside the line and tackles on the
//! guards. The 3-3-5 puts its tackle on the center (a nose) and its ends on
//! the tackles' outside shoulders (`ODD_END`), the linebackers stacked
//! behind; the 5-2 walks the strong linebacker up outside the strong end
//! and pinches the tackles over the guards; the mug puts both nickel
//! linebackers in the A gaps (`MUG`), tackles out on the guards' outside
//! shoulders. The 5-3 goal line puts a nose on the center, tackles in the
//! B gaps and the linebackers up at `GOAL_LINE` depth. A zone call with more defenders than zones sends the extra
//! one (the middle linebacker first).
//!
//! Each defender gets one [`Assignment`]: rush, a man, or a zone. A zone is a
//! landmark plus the radius he patrols. Near the goal line every spot is
//! squeezed into the room behind the line ([`compressed`]): deep ones stay
//! `DEEP_ROOM` inside the end line, underneath ones and corners' cushions
//! shrink. The coverage shell decides who plays
//! deep; underneath zones go to the remaining defenders left to right.
//! Tampa 2 sends the middle linebacker to a deep-middle spot between the
//! halves (`TAMPA_MIDDLE`); the fire zone drops the weak-side end into the
//! weak curl-flat behind three deep, and the linebackers left over rush.
//! The safety blitz is Cover 1 with the strong safety coming. Drop 8
//! drops that end too, and nobody replaces him. The bracket puts the free
//! safety over the best receiver (`BRACKET`). How each assignment is played (mirroring, press, reading the QB's eyes) is in
//! `coverage`.

use serde::Serialize;

use crate::formation::OffenseRead;
use crate::math::{Vec2, lerp, side_sign};
use crate::personnel::{DefPackage, Role};
use crate::playbook::{Coverage, DefenseCall};
use crate::rng::Pcg32;
use crate::units::{FIELD_WIDTH, TOTAL_LENGTH};

/// The 3-3-5's ends: yards either side of the ball (the tackles' outside
/// shoulders).
const ODD_END: f32 = 3.3;
/// The mug: linebackers' (depth, yards either side of the ball: the A
/// gaps) and the tackles' yards either side (the guards' outside
/// shoulders).
const MUG: (f32, f32, f32) = (1.4, 0.7, 1.9);
/// The 5-2: tackles' yards either side (over the guards), and how far
/// outside the strong end the walked-up linebacker sets.
const FIVE_TWO: (f32, f32) = (1.4, 2.0);
/// The 4-3's linebackers: their depth (the others' is `BACKERS`), and the
/// yards to the strong side of the strong, middle and weak ones, spread
/// over the gaps. Any closer and blockers get to them before they've read
/// the run; in this spot three of them hold runs to about 0.4 yards less
/// than nickel does, and give up about that much more a dropback to three
/// receivers (`harness fronts`).
const BASE: (f32, [f32; 3]) = (5.0, [4.0, -0.5, -3.5]);
const BACKERS: f32 = 4.5;
/// The strong safety's depth and yards to the strong side in the run fronts
/// (4-3, 5-2), when one safety is high and he's the eighth man in the box.
const IN_THE_BOX: (f32, f32) = (7.0, 2.0);
/// The 5-3 goal line: tackles' yards either side of the nose (the B
/// gaps), and the linebackers' depth and spacing.
const GOAL_LINE: (f32, f32, f32) = (2.2, 3.0, 3.5);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum ZoneKind {
    DeepHalf,
    DeepThird,
    DeepQuarter,
    Flat,
    CurlFlat,
    Hook,
    Middle,
}

impl ZoneKind {
    pub fn is_deep(self) -> bool {
        matches!(
            self,
            ZoneKind::DeepHalf | ZoneKind::DeepThird | ZoneKind::DeepQuarter
        )
    }

    /// (landmark depth past the line of scrimmage, patrol radius).
    fn geometry(self) -> (f32, f32) {
        match self {
            ZoneKind::DeepHalf => (18.0, 13.0),
            ZoneKind::DeepThird => (16.0, 10.0),
            ZoneKind::DeepQuarter => (15.0, 8.0),
            ZoneKind::Flat => (4.0, 8.0),
            ZoneKind::CurlFlat => (7.0, 8.0),
            ZoneKind::Hook => (7.0, 7.0),
            ZoneKind::Middle => (9.0, 8.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Zone {
    pub kind: ZoneKind,
    pub spot: Vec2,
    pub radius: f32,
}

impl Zone {
    pub(crate) fn new(kind: ZoneKind, y: f32, los_x: f32) -> Self {
        let (depth, radius) = kind.geometry();
        Self {
            kind,
            spot: Vec2::new(
                los_x + compressed(depth, los_x, kind.is_deep()),
                y.clamp(2.0, FIELD_WIDTH - 2.0),
            ),
            radius,
        }
    }
}

/// Tampa 2's middle linebacker: the depth of his deep-middle landmark and
/// the radius he patrols.
const TAMPA_MIDDLE: (f32, f32) = (13.0, 9.0);
/// The bracket's free safety: how far from the ball to the receiver's side
/// he shades (0–1), and the radius he patrols.
const BRACKET: (f32, f32) = (0.7, 12.0);

/// Near the goal line the field is short. A deep spot stays `DEEP_ROOM`
/// inside the end line; an underneath one (and a corner's cushion) shrinks
/// with the room behind the line, full depth from `ROOM_FULL` yards of it.
const DEEP_ROOM: f32 = 4.0;
const ROOM_FULL: f32 = 20.0;

/// `depth` past the line of scrimmage, squeezed into the room there is.
fn compressed(depth: f32, los_x: f32, deep: bool) -> f32 {
    let room = TOTAL_LENGTH - los_x;
    if deep {
        depth.min(room - DEEP_ROOM)
    } else {
        depth * (room / ROOM_FULL).min(1.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Assignment {
    Rush,
    /// Cover this offensive player (an index into the offense, `0..11`).
    Man(usize),
    Zone(Zone),
}

#[derive(Clone, Debug)]
pub struct DefenseAlignment {
    pub roles: [Role; 11],
    pub spots: [Vec2; 11],
    pub jobs: [Assignment; 11],
}

/// How far off his man a corner plays when he isn't pressing.
const MAN_OFF: f32 = 4.5;
/// How often Cover 1 sends its extra man instead of keeping a robber.
const COVER_1_BLITZ: f32 = 0.75;

/// Lines the defense up against the offense and hands out assignments.
pub fn align(
    call: &DefenseCall,
    off_roles: &[Role; 11],
    off_spots: &[Vec2; 11],
    los_x: f32,
    ball_y: f32,
    rng: &mut Pcg32,
) -> DefenseAlignment {
    let read = OffenseRead::new(off_roles, off_spots, los_x, ball_y);
    let roles = call.package.roles();
    let coverage = call.coverage;
    let s = read.strong;
    let press = coverage.is_man() && rng.chance(0.5);
    let blitz = coverage == Coverage::Cover1 && rng.chance(COVER_1_BLITZ);
    let at = |depth: f32, y: f32| Vec2::new(los_x + depth, y);

    // Slot defenders take the inside receivers: strong #2, weak #2, strong #3, weak #3.
    let strong = read.strong_index();
    let slot_targets: Vec<usize> = [(strong, 1), (1 - strong, 1), (strong, 2), (1 - strong, 2)]
        .into_iter()
        .filter_map(|(side, n)| read.sides[side].get(n).copied())
        .collect();
    let mut slots = slot_targets.iter();

    let package = call.package;
    // The run fronts bring the other safety down when one is high.
    let run_front = matches!(package, DefPackage::Base | DefPackage::FiveTwo);
    let mut spots = [Vec2::ZERO; 11];
    for (k, &role) in roles.iter().enumerate() {
        let jitter = rng.range(-0.3, 0.3);
        spots[k] = match (package, role) {
            (DefPackage::Odd, Role::DeL) => at(1.0, ball_y - ODD_END),
            (DefPackage::Odd, Role::DeR) => at(1.0, ball_y + ODD_END),
            (DefPackage::Odd, Role::DtL) => at(1.0, ball_y),
            (DefPackage::Odd, Role::Slb) => at(5.0, ball_y + s * 4.0 + jitter),
            (DefPackage::Odd, Role::Mlb) => at(5.0, ball_y + jitter),
            (DefPackage::Odd, Role::Wlb) => at(5.0, ball_y - s * 4.0 + jitter),
            (DefPackage::Mug, Role::DtL) => at(1.0, ball_y - MUG.2),
            (DefPackage::Mug, Role::DtR) => at(1.0, ball_y + MUG.2),
            (DefPackage::Mug, Role::Mlb) => at(MUG.0, ball_y + s * MUG.1),
            (DefPackage::Mug, Role::Wlb) => at(MUG.0, ball_y - s * MUG.1),
            (DefPackage::FiveTwo, Role::DtL) => at(1.0, ball_y - FIVE_TWO.0),
            (DefPackage::FiveTwo, Role::DtR) => at(1.0, ball_y + FIVE_TWO.0),
            (DefPackage::FiveTwo, Role::Slb) => {
                let end = read.line_ends[usize::from(s > 0.0)] + s * 1.3;
                at(1.0, end + s * FIVE_TWO.1)
            }
            (DefPackage::GoalLine, Role::DtL) => at(1.0, ball_y - GOAL_LINE.0),
            (DefPackage::GoalLine, Role::DtR) => at(1.0, ball_y + GOAL_LINE.0),
            (DefPackage::GoalLine, Role::Nt) => at(1.0, ball_y),
            (DefPackage::GoalLine, Role::Slb) => at(GOAL_LINE.1, ball_y + s * GOAL_LINE.2 + jitter),
            (DefPackage::GoalLine, Role::Mlb) => at(GOAL_LINE.1, ball_y + jitter),
            (DefPackage::GoalLine, Role::Wlb) => at(GOAL_LINE.1, ball_y - s * GOAL_LINE.2 + jitter),
            (DefPackage::FiveTwo, Role::Mlb) => at(4.5, ball_y + s * 1.5 + jitter),
            (DefPackage::FiveTwo, Role::Wlb) => at(4.5, ball_y - s * 1.5 + jitter),
            (DefPackage::Base, Role::Slb) => at(BASE.0, ball_y + s * BASE.1[0] + jitter),
            (DefPackage::Base, Role::Mlb) => at(BASE.0, ball_y + s * BASE.1[1] + jitter),
            (DefPackage::Base, Role::Wlb) => at(BASE.0, ball_y + s * BASE.1[2] + jitter),
            (_, Role::DeL) => at(1.0, read.line_ends[0] - 1.3),
            (_, Role::DeR) => at(1.0, read.line_ends[1] + 1.3),
            (_, Role::DtL) => at(1.0, ball_y - if s > 0.0 { 0.6 } else { 2.0 }),
            (_, Role::DtR) => at(1.0, ball_y + if s > 0.0 { 2.0 } else { 0.6 }),
            (_, Role::Mlb) => {
                let shade = if package == DefPackage::Nickel {
                    1.8
                } else {
                    0.5
                };
                at(BACKERS, ball_y + s * shade + jitter)
            }
            (_, Role::Wlb) => at(BACKERS, ball_y - s * 2.2 + jitter),
            (_, Role::Cb1 | Role::Cb2) => {
                let side = usize::from(role == Role::Cb2);
                let rec = read.sides[side].first().map_or_else(
                    || Vec2::new(los_x, if side == 0 { 12.0 } else { FIELD_WIDTH - 12.0 }),
                    |&r| off_spots[r],
                );
                corner_spot(rec, ball_y, los_x, coverage, press, side == strong)
            }
            (_, Role::Nb | Role::Db) => match slots.next() {
                Some(&r) => {
                    let rec = off_spots[r];
                    let inside = side_sign(ball_y - rec.y);
                    at(if press { 1.5 } else { 5.0 }, rec.y + inside * 1.0)
                }
                None => at(5.0, ball_y + s * 6.0),
            },
            (_, Role::Ss) if run_front && !coverage.is_man() && !two_high(coverage) => {
                at(IN_THE_BOX.0, ball_y + s * IN_THE_BOX.1)
            }
            (_, Role::Fs | Role::Ss) => safety_spot(role, coverage, s, los_x, ball_y),
            _ => unreachable!("offensive role in a defensive package"),
        };
    }

    let jobs = if coverage.is_man() {
        man_jobs(
            coverage, &roles, &mut spots, off_roles, off_spots, &read, los_x, ball_y, press, blitz,
        )
    } else {
        zone_jobs(coverage, &roles, &spots, los_x, ball_y, s)
    };
    DefenseAlignment { roles, spots, jobs }
}

/// Whether the strong safety stays out of the box: he's deep, or has a
/// job outside it.
fn two_high(c: Coverage) -> bool {
    !matches!(
        c,
        Coverage::Cover0
            | Coverage::Cover1
            | Coverage::Cover3
            | Coverage::FireZone
            | Coverage::DropEight
            | Coverage::Bracket
    )
}

fn corner_spot(
    rec: Vec2,
    ball_y: f32,
    los_x: f32,
    coverage: Coverage,
    press: bool,
    strong_side: bool,
) -> Vec2 {
    let inside = side_sign(ball_y - rec.y);
    let (depth, leverage) = match coverage {
        Coverage::Cover0
        | Coverage::Cover1
        | Coverage::Cover2Man
        | Coverage::SafetyBlitz
        | Coverage::Bracket => (if press { 1.0 } else { 5.5 }, 0.8),
        Coverage::Cover2 | Coverage::Tampa2 | Coverage::TwoFire => (5.0, -1.2),
        Coverage::Cover6 if !strong_side => (5.0, -1.2),
        Coverage::Cover8 | Coverage::Cloud if strong_side => (5.0, -1.2),
        Coverage::Cover3
        | Coverage::FireZone
        | Coverage::Cloud
        | Coverage::Invert
        | Coverage::DropEight => (7.0, -0.8),
        Coverage::Cover4 | Coverage::Cover6 | Coverage::Cover8 => (7.0, 0.5),
    };
    Vec2::new(
        los_x + compressed(depth, los_x, false),
        rec.y + inside * leverage,
    )
}

fn safety_spot(role: Role, coverage: Coverage, s: f32, los_x: f32, ball_y: f32) -> Vec2 {
    let at = |depth: f32, y: f32| Vec2::new(los_x + compressed(depth, los_x, depth > 10.0), y);
    let strong_side = role == Role::Ss;
    match coverage {
        Coverage::Cover2
        | Coverage::Cover2Man
        | Coverage::Cover4
        | Coverage::Cover6
        | Coverage::Cover8
        | Coverage::TwoFire
        | Coverage::Tampa2 => {
            // Two high: the strong safety takes the strong half.
            let side = if strong_side { s } else { -s };
            let landmark = if side > 0.0 {
                FIELD_WIDTH * 0.78
            } else {
                FIELD_WIDTH * 0.22
            };
            at(12.0, lerp(ball_y, landmark, 0.65))
        }
        Coverage::Cover1
        | Coverage::Cover3
        | Coverage::FireZone
        | Coverage::Cloud
        | Coverage::Invert
        | Coverage::DropEight
        | Coverage::SafetyBlitz
        | Coverage::Bracket
            if !strong_side =>
        {
            at(13.0, lerp(ball_y, FIELD_WIDTH / 2.0, 0.5))
        }
        // The strong safety: back to take a third, over the weak side on
        // his way to the flat there, or up on the edge to blitz.
        Coverage::Cloud => at(11.0, lerp(ball_y, FIELD_WIDTH * (0.5 + s * 0.28), 0.7)),
        Coverage::Invert => at(9.0, ball_y - s * 8.0),
        Coverage::SafetyBlitz => at(3.5, ball_y + s * 6.0),
        Coverage::Cover0 if !strong_side => at(7.0, ball_y - s * 5.0),
        _ => at(7.0, ball_y + s * 6.5),
    }
}

#[allow(clippy::too_many_arguments)]
fn man_jobs(
    coverage: Coverage,
    roles: &[Role; 11],
    spots: &mut [Vec2; 11],
    off_roles: &[Role; 11],
    off_spots: &[Vec2; 11],
    read: &OffenseRead,
    los_x: f32,
    ball_y: f32,
    press: bool,
    blitz: bool,
) -> [Assignment; 11] {
    let mut jobs = [Assignment::Rush; 11];
    let mut pool: Vec<usize> = (0..11).filter(|&k| !roles[k].is_d_line()).collect();
    if coverage == Coverage::Cover2Man {
        // Both safeties split the deep field in halves; everyone else plays man.
        let find = |role: Role| roles.iter().position(|&r| r == role).expect("safety");
        let (fs, ss) = (find(Role::Fs), find(Role::Ss));
        let (left, right) = if spots[fs].y <= spots[ss].y {
            (fs, ss)
        } else {
            (ss, fs)
        };
        jobs[left] = Assignment::Zone(Zone::new(ZoneKind::DeepHalf, FIELD_WIDTH * 0.25, los_x));
        jobs[right] = Assignment::Zone(Zone::new(ZoneKind::DeepHalf, FIELD_WIDTH * 0.75, los_x));
        pool.retain(|&k| k != fs && k != ss);
    }
    if matches!(coverage, Coverage::Cover1 | Coverage::SafetyBlitz) {
        let fs = roles
            .iter()
            .position(|&r| r == Role::Fs)
            .expect("every package has a FS");
        jobs[fs] = Assignment::Zone(Zone {
            radius: 18.0,
            ..Zone::new(ZoneKind::DeepThird, FIELD_WIDTH / 2.0, los_x)
        });
        pool.retain(|&k| k != fs);
    }

    if coverage == Coverage::SafetyBlitz {
        pool.retain(|&k| roles[k] != Role::Ss);
    }
    if coverage == Coverage::Bracket {
        let fs = roles
            .iter()
            .position(|&r| r == Role::Fs)
            .expect("every package has a FS");
        // Their best receiver: the first on the depth chart out there.
        let star = [Role::X, Role::Z, Role::H]
            .iter()
            .find_map(|&r| off_roles.iter().position(|&o| o == r));
        let y = star.map_or(ball_y, |r| lerp(ball_y, off_spots[r].y, BRACKET.0));
        spots[fs].y = y;
        jobs[fs] = Assignment::Zone(Zone {
            radius: BRACKET.1,
            ..Zone::new(ZoneKind::DeepHalf, y, los_x)
        });
        pool.retain(|&k| k != fs);
    }

    // Widest receivers first, backs last.
    let mut receivers: Vec<usize> = read.sides.iter().flatten().copied().collect();
    receivers.sort_by(|&a, &b| {
        (off_spots[b].y - ball_y)
            .abs()
            .total_cmp(&(off_spots[a].y - ball_y).abs())
    });
    receivers.extend(&read.backs);

    for &r in &receivers {
        let wide = matches!(off_roles[r], Role::X | Role::Z | Role::H | Role::A);
        let cost = |k: usize| {
            let penalty = match roles[k].position() {
                crate::players::Position::Lb if wide => 15.0,
                crate::players::Position::S if wide => 5.0,
                crate::players::Position::Cb if off_roles[r].is_back() => 6.0,
                _ => 0.0,
            };
            spots[k].distance(off_spots[r]) + penalty
        };
        let Some((at, &k)) = pool
            .iter()
            .enumerate()
            .min_by(|a, b| cost(*a.1).total_cmp(&cost(*b.1)))
        else {
            break;
        };
        pool.remove(at);
        jobs[k] = Assignment::Man(r);
        // Defensive backs walk out over their man; linebackers keep their spot.
        let rec = off_spots[r];
        let inside = side_sign(ball_y - rec.y);
        match roles[k] {
            Role::Cb1 | Role::Cb2 | Role::Nb | Role::Db => {
                let depth = if press { 1.0 } else { MAN_OFF };
                spots[k] = Vec2::new(los_x + depth, rec.y + inside * 0.8);
            }
            Role::Fs | Role::Ss if !off_roles[r].is_back() => {
                spots[k] = Vec2::new(los_x + 5.0, rec.y + inside * 1.0);
            }
            _ => {}
        }
    }

    // Leftovers: Cover 1 (unless it's a blitz), 2-Man and the bracket keep one as a
    // robber in the middle; the rest blitz.
    if matches!(
        coverage,
        Coverage::Cover1 | Coverage::Cover2Man | Coverage::Bracket
    ) && !blitz
        && let Some(&k) = pool.first()
    {
        jobs[k] = Assignment::Zone(Zone::new(ZoneKind::Middle, ball_y, los_x));
    }
    jobs
}

fn zone_jobs(
    coverage: Coverage,
    roles: &[Role; 11],
    spots: &[Vec2; 11],
    los_x: f32,
    ball_y: f32,
    strong: f32,
) -> [Assignment; 11] {
    use ZoneKind::*;
    let w = FIELD_WIDTH;
    let mut jobs = [Assignment::Rush; 11];
    let find = |role: Role| {
        roles
            .iter()
            .position(|&r| r == role)
            .expect("role in package")
    };
    let (cb1, cb2, fs, ss) = (
        find(Role::Cb1),
        find(Role::Cb2),
        find(Role::Fs),
        find(Role::Ss),
    );
    // Safeties ordered left to right.
    let (s_left, s_right) = if spots[fs].y <= spots[ss].y {
        (fs, ss)
    } else {
        (ss, fs)
    };
    let zone = |kind: ZoneKind, y: f32| Assignment::Zone(Zone::new(kind, y, los_x));

    // The weak-side end, in the packages that have him drop.
    let weak_end = roles
        .iter()
        .position(|&r| r == if strong > 0.0 { Role::DeL } else { Role::DeR })
        .unwrap_or_else(|| find(Role::DeL));
    // Halfway from the ball to the sideline, on the strong or weak side.
    let curl = |strong_side: bool| {
        if (strong > 0.0) == strong_side {
            (ball_y + w) / 2.0
        } else {
            ball_y / 2.0
        }
    };
    let sorted = |mut zones: Vec<(ZoneKind, f32)>| {
        zones.sort_by(|a, b| a.1.total_cmp(&b.1));
        zones
    };

    let mut deep = Vec::new();
    // Cover 8 is Cover 6 with the sides changed round.
    let s = if coverage == Coverage::Cover8 {
        -strong
    } else {
        strong
    };
    let cover6_under;
    let made_under;
    let under: &[(ZoneKind, f32)] = match coverage {
        Coverage::Cover6 | Coverage::Cover8 => {
            // Quarters to the strength, halves to the weak side.
            let (strong_cb, weak_cb) = if s > 0.0 { (cb2, cb1) } else { (cb1, cb2) };
            let (strong_s, weak_s) = if s > 0.0 {
                (s_right, s_left)
            } else {
                (s_left, s_right)
            };
            let flip = |y: f32| if s > 0.0 { y } else { w - y };
            deep.extend([
                (strong_cb, zone(DeepQuarter, flip(w * 7.0 / 8.0))),
                (strong_s, zone(DeepQuarter, flip(w * 5.0 / 8.0))),
                (weak_s, zone(DeepHalf, flip(w * 0.25))),
                (weak_cb, zone(Flat, flip(8.0))),
            ]);
            let mut list = [
                (Hook, ball_y - s * 5.0),
                (Hook, ball_y + s * 3.0),
                (CurlFlat, (ball_y + flip(w)) / 2.0),
            ];
            list.sort_by(|a, b| a.1.total_cmp(&b.1));
            cover6_under = list;
            &cover6_under
        }
        Coverage::Cover2 => {
            deep.extend([
                (cb1, zone(Flat, 8.0)),
                (cb2, zone(Flat, w - 8.0)),
                (s_left, zone(DeepHalf, w * 0.25)),
                (s_right, zone(DeepHalf, w * 0.75)),
            ]);
            &[(Hook, ball_y - 5.0), (Middle, ball_y), (Hook, ball_y + 5.0)]
        }
        Coverage::Tampa2 => {
            // The middle linebacker runs to the deep middle, between the
            // halves.
            let mlb = find(Role::Mlb);
            let middle = Zone {
                kind: DeepThird,
                spot: Vec2::new(los_x + compressed(TAMPA_MIDDLE.0, los_x, true), w / 2.0),
                radius: TAMPA_MIDDLE.1,
            };
            deep.extend([
                (cb1, zone(Flat, 8.0)),
                (cb2, zone(Flat, w - 8.0)),
                (s_left, zone(DeepHalf, w * 0.25)),
                (s_right, zone(DeepHalf, w * 0.75)),
                (mlb, Assignment::Zone(middle)),
            ]);
            &[(Hook, ball_y - 6.0), (Hook, ball_y + 6.0)]
        }
        Coverage::FireZone => {
            // The weak-side end drops into the weak curl-flat; the
            // linebackers left over come.
            deep.extend([
                (cb1, zone(DeepThird, w / 6.0)),
                (cb2, zone(DeepThird, w * 5.0 / 6.0)),
                (fs, zone(DeepThird, w / 2.0)),
                (weak_end, zone(CurlFlat, curl(false))),
            ]);
            made_under = sorted(vec![(Hook, ball_y), (CurlFlat, curl(true))]);
            &made_under
        }
        Coverage::DropEight => {
            deep.extend([
                (cb1, zone(DeepThird, w / 6.0)),
                (cb2, zone(DeepThird, w * 5.0 / 6.0)),
                (fs, zone(DeepThird, w / 2.0)),
            ]);
            // With only three linemen they all rush.
            if roles.iter().filter(|r| r.is_d_line()).count() > 3 {
                deep.push((weak_end, zone(CurlFlat, curl(false))));
                made_under = sorted(vec![
                    (Hook, ball_y - s * 5.0),
                    (Middle, ball_y),
                    (Hook, ball_y + s * 5.0),
                    (CurlFlat, curl(true)),
                ]);
            } else {
                made_under = sorted(vec![
                    (CurlFlat, curl(false)),
                    (Hook, ball_y - 5.0),
                    (Middle, ball_y),
                    (Hook, ball_y + 5.0),
                    (CurlFlat, curl(true)),
                ]);
            }
            &made_under
        }
        Coverage::Cloud => {
            let flip = |y: f32| if s > 0.0 { y } else { w - y };
            let (strong_cb, weak_cb) = if s > 0.0 { (cb2, cb1) } else { (cb1, cb2) };
            deep.extend([
                (strong_cb, zone(Flat, flip(w - 8.0))),
                (ss, zone(DeepThird, flip(w * 5.0 / 6.0))),
                (fs, zone(DeepThird, w / 2.0)),
                (weak_cb, zone(DeepThird, flip(w / 6.0))),
            ]);
            made_under = sorted(vec![
                (CurlFlat, curl(false)),
                (Hook, ball_y - s * 3.0),
                (Hook, ball_y + s * 6.0),
            ]);
            &made_under
        }
        Coverage::Invert => {
            let middle = Zone {
                kind: DeepThird,
                spot: Vec2::new(los_x + compressed(TAMPA_MIDDLE.0, los_x, true), w / 2.0),
                radius: TAMPA_MIDDLE.1,
            };
            deep.extend([
                (cb1, zone(DeepHalf, w * 0.22)),
                (cb2, zone(DeepHalf, w * 0.78)),
                (fs, Assignment::Zone(middle)),
            ]);
            &[
                (Flat, 8.0),
                (Hook, ball_y - 5.0),
                (Hook, ball_y + 5.0),
                (Flat, w - 8.0),
            ]
        }
        Coverage::TwoFire => {
            deep.extend([
                (cb1, zone(Flat, 8.0)),
                (cb2, zone(Flat, w - 8.0)),
                (s_left, zone(DeepHalf, w * 0.25)),
                (s_right, zone(DeepHalf, w * 0.75)),
            ]);
            &[(Hook, ball_y - 5.0), (Hook, ball_y + 5.0)]
        }
        Coverage::Cover3 => {
            deep.extend([
                (cb1, zone(DeepThird, w / 6.0)),
                (cb2, zone(DeepThird, w * 5.0 / 6.0)),
                (fs, zone(DeepThird, w / 2.0)),
            ]);
            &[
                (CurlFlat, ball_y / 2.0),
                (Hook, ball_y - 5.0),
                (Hook, ball_y + 5.0),
                (CurlFlat, (ball_y + w) / 2.0),
            ]
        }
        _ => {
            deep.extend([
                (cb1, zone(DeepQuarter, w / 8.0)),
                (s_left, zone(DeepQuarter, w * 3.0 / 8.0)),
                (s_right, zone(DeepQuarter, w * 5.0 / 8.0)),
                (cb2, zone(DeepQuarter, w * 7.0 / 8.0)),
            ]);
            &[(Flat, 8.0), (Middle, ball_y), (Flat, w - 8.0)]
        }
    };
    for &(k, job) in &deep {
        jobs[k] = job;
    }
    let mut rest: Vec<usize> = (0..11)
        .filter(|&k| !roles[k].is_d_line() && !deep.iter().any(|&(d, _)| d == k))
        .collect();
    // More defenders than zones: the extra one comes (the middle
    // linebacker first).
    for blitzer in [Role::Mlb, Role::Slb, Role::Wlb] {
        if rest.len() > under.len() {
            rest.retain(|&k| roles[k] != blitzer);
        }
    }
    rest.sort_by(|&a, &b| spots[a].y.total_cmp(&spots[b].y));
    for (&k, &(kind, y)) in rest.iter().zip(under) {
        jobs[k] = zone(kind, y);
    }
    jobs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formation::FORMATIONS;
    use crate::personnel::DefPackage;
    use crate::units::{HASH_INSET, yard_line_to_x};

    fn every_alignment(mut check: impl FnMut(&DefenseAlignment, &[Role; 11], f32)) {
        let los = yard_line_to_x(35.0);
        let mut rng = Pcg32::new(3, 3);
        for f in FORMATIONS {
            for ball_y in [HASH_INSET, FIELD_WIDTH - HASH_INSET] {
                for package in DefPackage::ALL {
                    for coverage in Coverage::ALL.into_iter().filter(|&c| package.allows(c)) {
                        let call = DefenseCall {
                            package,
                            coverage,
                            watch: Default::default(),
                        };
                        let roles = f.roles();
                        let d = align(&call, &roles, &f.align(los, ball_y), los, ball_y, &mut rng);
                        check(&d, &roles, los);
                    }
                }
            }
        }
    }

    #[test]
    fn defense_lines_up_onside_and_in_bounds() {
        every_alignment(|d, _, los| {
            for p in &d.spots {
                assert!(p.x > los, "offside: {p:?}");
                assert!((0.0..=FIELD_WIDTH).contains(&p.y), "out of bounds: {p:?}");
            }
        });
    }

    #[test]
    fn every_eligible_receiver_is_covered_in_man() {
        every_alignment(|d, off_roles, _| {
            let men: Vec<usize> = d
                .jobs
                .iter()
                .filter_map(|j| {
                    if let Assignment::Man(r) = j {
                        Some(*r)
                    } else {
                        None
                    }
                })
                .collect();
            if men.is_empty() {
                return;
            }
            let eligible = off_roles.iter().filter(|r| r.is_eligible()).count();
            assert_eq!(men.len(), eligible);
            let mut unique = men.clone();
            unique.sort_unstable();
            unique.dedup();
            assert_eq!(unique.len(), men.len(), "someone is doubled by accident");
        });
    }

    #[test]
    fn zone_shells_use_seven_in_coverage() {
        every_alignment(|d, _, _| {
            let zones = d
                .jobs
                .iter()
                .filter(|j| matches!(j, Assignment::Zone(_)))
                .count();
            let rush = d.jobs.iter().filter(|j| **j == Assignment::Rush).count();
            if zones == 8 {
                assert_eq!(rush, 3, "drop eight");
            } else if zones >= 7 {
                assert_eq!((zones, rush), (7, 4));
            }
        });
    }

    #[test]
    fn zone_blitzes_send_five_and_drop_eight_sends_three() {
        let los = yard_line_to_x(35.0);
        let mut rng = Pcg32::new(4, 3);
        for f in FORMATIONS {
            for package in DefPackage::ALL {
                for (coverage, rushers) in [
                    (Coverage::FireZone, 5),
                    (Coverage::TwoFire, 5),
                    (Coverage::DropEight, 3),
                    (Coverage::Cloud, 4),
                    (Coverage::Cover8, 4),
                    (Coverage::Invert, 4),
                ] {
                    if !package.allows(coverage) {
                        continue;
                    }
                    let call = DefenseCall {
                        package,
                        coverage,
                        watch: Default::default(),
                    };
                    let spots = f.align(los, 26.0);
                    let d = align(&call, &f.roles(), &spots, los, 26.0, &mut rng);
                    let rush = d.jobs.iter().filter(|j| **j == Assignment::Rush).count();
                    assert_eq!(rush, rushers, "{} {}", package.label(), coverage.label());
                }
            }
        }
    }
}
