//! Special teams (plan §5.6): kickoffs, punts, field goals and extra points,
//! played with the same bodies, ball and open-field systems as scrimmage
//! plays.
//!
//! Orientation: on a kick play the team the ball is kicked *to* takes the
//! offense slots (0..11) and attacks +x like any offense; the kicking team
//! takes the defense slots and kicks toward −x. So a return is an ordinary
//! run (return blocks are run-block contests, tackles are duels), and a
//! kicking-team recovery is the defense's (`Outcome::FumbleLost`). The game
//! layer (`game`) turns the result back into field position for the right
//! team.
//!
//! Kickoffs follow the 2025 NFL dynamic kickoff. The kicker kicks from his
//! 35; his ten teammates line up on the receiving 40, the receiving team's
//! front nine in its setup zone (its 30–35), and nobody but the kicker and
//! the returners moves until the ball lands or is caught. In the air into
//! the end zone (or caught there): touchback at the receiving 35. Landing
//! short of the landing zone (the receiving 20) or out of bounds: the
//! receiving 40. Landing in the zone, it's live for both teams. The kicker
//! aims for the landing zone, and drives it through the end zone
//! `KICKOFF_DEEP` of the time, more the less accurate he is. How long the
//! ball hangs changes nothing there. Onside kicks use the old alignment: a
//! bouncing kick the kicking team may recover once it has gone
//! `ONSIDE_RESTRAINT` yards.
//!
//! Kicks fly with exact ballistics (`ball`, no drag). A kick's speed is
//! capped by `kick_power`; its direction is spread by `kick_accuracy`, more
//! when he kicks near full effort (`BASE_SPREAD` + `EFFORT_SPREAD` ×
//! effort²), and its speed by `SPEED_SPREAD`.
//! - Field goals and extra points rise at `FG_ANGLE` with `FG_HEADROOM`
//!   more speed than it takes to clear the bar by `FG_MARGIN`. Good if the
//!   ball passes between the uprights above the bar. Blocks: `FG_BLOCK` (and
//!   `FG_BLOCK_LONG` per yard over 40), `PAT_BLOCK`, `PUNT_BLOCK`; a blocked
//!   ball comes off low and is live.
//! - Punts: snapped `PUNT_DEPTH` deep, kicked `PUNT_TIME` after the snap at
//!   `PUNT_ANGLE` and `PUNT_EFFORT` of his power. A punt that would carry
//!   inside the opponent's 10 is kicked short and high for about the 10
//!   instead (`POOCH_*`), with backspin: its first bounce checks up
//!   (`POOCH_CHECK`), more for a punter who can pin.
//! - The returner decides `DECIDE` seconds before the ball comes down: he
//!   lets a punt landing inside his 10 (`LET_GO_X`) go, and fair-catches when
//!   the coverage would be on him within `FAIR_CATCH` seconds of the catch.
//!   He muffs `MUFF_PUNT` / `MUFF_KICKOFF` of catches for average hands (×
//!   (1 − hands) / 0.04).
//! - An untouched punt on the ground is downed when a cover man gets to it
//!   slow enough (`DOWN_RANGE`, `DOWN_SPEED`), or once it has lain still for
//!   `REST_WHISTLE`; into the end zone it's a touchback.
//! - On punts the receiving line holds up the cover men at the snap, then
//!   peels back to set up the return (`PEEL`). A kick returner fields the
//!   ball on the move, starting `RUN_UP` yards deep.
//! - A kickoff's cover men, who stood still until the ball came down, take
//!   `KICKOFF_REACT` to get after the returner.
//! - Return blockers pair off with the cover men when the return starts,
//!   nearest first (`pair_blocks`).

use serde::{Deserialize, Serialize};

use crate::ball::{BallState, REST_HEIGHT, landing_point, launch_velocity};
use crate::events::{EventKind, KickResult, Outcome, PlayResult};
use crate::math::{Vec2, Vec3, cos, sin};
use crate::personnel::{Role, Squad};
use crate::play::{BlockKind, GOAL_DEFENSE, Job, Phase, Play};
use crate::players::{DEFENSE, Goal, OFFENSE, ON_FIELD, Position, Side};
use crate::skills::Profile;
use crate::units::{DT, FIELD_WIDTH, GRAVITY, TOTAL_LENGTH, seconds_to_ticks};

const MID: f32 = FIELD_WIDTH / 2.0;

/// Kickoffs: the kicker's approach (seconds to the ball), the share he
/// kicks through the end zone, hang times he aims for, and the line past
/// which a kick lands short of the landing zone (the receiving 20, as x).
const KICKOFF_APPROACH: f32 = 0.7;
const KICKOFF_DEEP: f32 = 0.2;
/// The `kick_accuracy` that puts `KICKOFF_DEEP` of them through.
const AVERAGE_ACCURACY: f32 = 0.055;
const KICKOFF_HANG: (f32, f32) = (3.8, 4.3);
const LANDING_ZONE_END: f32 = GOAL_DEFENSE + 20.0;
/// Touchback spots: kickoffs in the air into the end zone, and everything
/// else; kickoffs short or out of bounds go to the 40.
const KICKOFF_TOUCHBACK: f32 = 35.0;
const TOUCHBACK: f32 = 20.0;
const KICKOFF_SHORT: f32 = 40.0;
const ONSIDE_RESTRAINT: f32 = 10.0;
/// Long snaps, yards/s.
/// The average player's; each has his own (`Skills::long_snap`).
pub(crate) const LONG_SNAP: f32 = 20.0;
const PUNT_DEPTH: f32 = 14.5;
const PUNT_TIME: f32 = 2.0;
const PUNT_ANGLE: (f32, f32) = (0.98, 1.08);
const PUNT_EFFORT: (f32, f32) = (0.94, 1.0);
/// Pooch punts: kicked when a full punt would land inside this x (the
/// receiving 10), aimed between these x at this launch angle.
const POOCH_X: f32 = GOAL_DEFENSE + 10.0;
const POOCH_TARGET: (f32, f32) = (GOAL_DEFENSE + 10.0, GOAL_DEFENSE + 16.0);
const POOCH_ANGLE: f32 = 1.15;
/// A punt at least this steep (up over out) is a pooch. Its first bounce
/// keeps `POOCH_CHECK` of the speed it would have (backspin), and
/// `POOCH_CHECK_PIN` more per yard of the punter's `pin` (less is better).
const POOCH_STEEP: f32 = 2.1;
const POOCH_CHECK: f32 = 0.55;
const POOCH_CHECK_PIN: f32 = 0.22;
const FG_HOLD: f32 = 7.0;
const FG_TIME: f32 = 1.3;
const FG_ANGLE: f32 = 0.68;
const FG_MARGIN: f32 = 1.0;
const FG_HEADROOM: f32 = 1.05;
/// Goal posts: half the width between the uprights, the crossbar height.
const UPRIGHT_HALF: f32 = 18.5 / 3.0 / 2.0;
const CROSSBAR: f32 = 10.0 / 3.0;
const BASE_SPREAD: f32 = 0.5;
const EFFORT_SPREAD: f32 = 1.0;
const SPEED_SPREAD: f32 = 0.015;
const FG_BLOCK: f32 = 0.008;
const FG_BLOCK_LONG: f32 = 0.0005;
const PAT_BLOCK: f32 = 0.006;
const PUNT_BLOCK: f32 = 0.004;
/// The returner's call, this many seconds before the ball comes down.
const DECIDE: f32 = 1.2;
const LET_GO_X: f32 = GOAL_DEFENSE + 10.0;
/// Kickoffs coming down this deep in the end zone are let go (touchback).
const KICKOFF_LET_GO: f32 = GOAL_DEFENSE - 1.0;
/// The average player's; each has his own (`Skills::fair_catch`).
pub(crate) const FAIR_CATCH: f32 = 1.7;
const MUFF_PUNT: f32 = 0.015;
const MUFF_KICKOFF: f32 = 0.006;
/// A returner catches a ball this close (yards) and this low.
const CATCH_REACH: f32 = 1.2;
const CATCH_HEIGHT: f32 = 2.4;
const DOWN_RANGE: f32 = 1.0;
const DOWN_SPEED: f32 = 3.0;
const REST_WHISTLE: f32 = 1.0;
const PEEL: f32 = 0.8;
/// Seconds before a kickoff's cover men, who stood still until the ball
/// came down, are after him.
const KICKOFF_REACT: (f32, f32) = (0.65, 1.1);
/// A kick returner fields the ball coming forward, from this many yards deep.
const RUN_UP: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum KickKind {
    Kickoff,
    Onside,
    Punt,
    FieldGoal,
    ExtraPoint,
}

impl KickKind {
    pub fn label(self) -> &'static str {
        match self {
            KickKind::Kickoff => "Kickoff",
            KickKind::Onside => "Onside Kick",
            KickKind::Punt => "Punt",
            KickKind::FieldGoal => "Field Goal",
            KickKind::ExtraPoint => "Extra Point",
        }
    }

    pub fn is_place_kick(self) -> bool {
        matches!(self, KickKind::FieldGoal | KickKind::ExtraPoint)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum KickOutcome {
    /// Field goal or extra point through the uprights.
    Good,
    NoGood,
    /// Blocked: the play's result says who came up with the ball.
    Blocked,
    /// Receiving team at [`KickResult::next_yard`].
    Touchback,
    /// A kickoff short of the landing zone or out of bounds: receiving team
    /// at its 40.
    Short,
    FairCatch,
    /// The receiving team has it where the play ended.
    Returned,
    /// The coverage downed a punt where it lay.
    Downed,
    /// Out of bounds untouched: receiving team's ball there.
    OutOfBounds,
    /// The kicking team got it back (onside kick, muff, return fumble).
    Recovered,
}

/// The returner's call on a kick coming down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Catch,
    FairCatch,
    LetGo,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct KickState {
    pub kind: KickKind,
    pub kicker: usize,
    /// Who takes the snap and holds the ball for the kick (none on kickoffs).
    holder: Option<usize>,
    /// Where the ball is kicked from.
    spot: Vec2,
    snap_arrive: u32,
    kick_at: u32,
    launched: Option<u32>,
    /// Predicted first ground contact, and its tick.
    land: Vec2,
    land_tick: u32,
    plan: Option<Field>,
    fielder: Option<usize>,
    /// Dynamic kickoff: players may move.
    released: bool,
    landed: Option<Vec2>,
    caught_x: Option<f32>,
    rest_since: Option<u32>,
    /// Seconds in the air, once it came down or was caught.
    hang: f32,
    outcome: Option<KickOutcome>,
    next_yard: Option<f32>,
}

impl KickState {
    /// Whether player `i` may pick up a loose ball at `ball_x`: on an
    /// onside kick, the kicking team only once it has gone 10 yards.
    pub fn may_recover(&self, i: usize, ball_x: f32) -> bool {
        self.kind != KickKind::Onside
            || Side::of(i) == Side::Offense
            || ball_x <= self.spot.x - ONSIDE_RESTRAINT
    }
}

/// On-field roles: the receiving unit (offense slots), then the kicking unit.
pub(crate) fn roles(kind: KickKind) -> [Role; ON_FIELD] {
    use Position::{Cb, Dl, Lb, Ol, Rb, S, Te, Wr};
    use Role::{Gunner, K, Ls, P, Ret, St};
    let kickoff_team = [
        K,
        St(Lb),
        St(Lb),
        St(Lb),
        St(S),
        St(S),
        St(Cb),
        St(Cb),
        St(Te),
        St(Rb),
        St(Wr),
    ];
    let (receive, kick): ([Role; 11], [Role; 11]) = match kind {
        KickKind::Kickoff => (
            [
                Ret(Rb),
                Ret(Wr),
                St(Te),
                St(Te),
                St(Lb),
                St(Lb),
                St(Lb),
                St(S),
                St(Cb),
                St(Wr),
                St(Rb),
            ],
            kickoff_team,
        ),
        KickKind::Onside => (
            [
                St(Wr),
                St(Wr),
                St(Wr),
                St(Wr),
                St(Te),
                St(Te),
                St(Rb),
                St(Rb),
                St(Cb),
                St(Cb),
                St(S),
            ],
            kickoff_team,
        ),
        KickKind::Punt => (
            [
                Ret(Wr),
                St(Cb),
                St(Cb),
                St(Cb),
                St(Cb),
                St(Lb),
                St(Lb),
                St(Lb),
                St(Te),
                St(Dl),
                St(Dl),
            ],
            [
                P,
                Ls,
                St(Ol),
                St(Ol),
                St(Te),
                St(Te),
                St(Lb),
                St(Lb),
                St(S),
                Gunner(Cb),
                Gunner(Cb),
            ],
        ),
        KickKind::FieldGoal | KickKind::ExtraPoint => (
            [
                St(Dl),
                St(Dl),
                St(Dl),
                St(Dl),
                St(Lb),
                St(Lb),
                St(Lb),
                St(Cb),
                St(Cb),
                St(S),
                St(S),
            ],
            [
                K,
                P,
                Ls,
                St(Ol),
                St(Ol),
                St(Ol),
                St(Ol),
                St(Te),
                St(Te),
                St(Lb),
                St(Lb),
            ],
        ),
    };
    let mut out = [Role::C; ON_FIELD];
    out[..11].copy_from_slice(&receive);
    out[11..].copy_from_slice(&kick);
    out
}

/// Profiles in on-field order, from the back of each squad's depth chart.
pub(crate) fn profiles(kind: KickKind, receiving: &Squad, kicking: &Squad) -> [Profile; ON_FIELD] {
    let roles = roles(kind);
    let r = receiving.reserves(&roles[..11]);
    let k = kicking.reserves(&roles[11..]);
    let mut out = [r[0]; ON_FIELD];
    out[..11].copy_from_slice(&r);
    out[11..].copy_from_slice(&k);
    out
}

/// Alignment for a kick from `los` (the tee, or the line of scrimmage) with
/// the ball at `by`.
pub(crate) fn spots(kind: KickKind, los: f32, by: f32) -> [Vec2; ON_FIELD] {
    let v = Vec2::new;
    let mut s = [Vec2::ZERO; ON_FIELD];
    match kind {
        KickKind::Kickoff => {
            let deep = (los - 62.0).max(GOAL_DEFENSE + 1.0);
            s[0] = v(deep, MID - 5.0);
            s[1] = v(deep, MID + 5.0);
            for (k, y) in [8.0, 14.5, 21.0, MID, 32.3, 38.8, 45.3].iter().enumerate() {
                s[2 + k] = v(los - 30.5, *y);
            }
            s[9] = v(los - 34.5, 19.0);
            s[10] = v(los - 34.5, 34.0);
            s[11] = v(los + 1.5, MID);
            let lanes = [4.0, 9.5, 15.0, 20.5, 24.2, 29.2, 32.9, 38.3, 43.8, 49.3];
            for (k, y) in lanes.iter().enumerate() {
                s[12 + k] = v(los - 24.5, *y);
            }
        }
        KickKind::Onside => {
            let front = [7.0, 13.0, 19.0, 24.0, 29.3, 34.3, 40.3, 46.3];
            for (k, y) in front.iter().enumerate() {
                s[k] = v(los - 11.5, *y);
            }
            s[8] = v(los - 19.0, 16.0);
            s[9] = v(los - 19.0, 37.0);
            s[10] = v(los - 27.0, MID);
            s[11] = v(los + 2.0, MID);
            let lanes = [5.0, 10.0, 15.0, 19.5, 23.0, 30.3, 34.0, 38.5, 43.5, 48.5];
            for (k, y) in lanes.iter().enumerate() {
                s[12 + k] = v(los + 1.0, *y);
            }
        }
        KickKind::Punt => {
            let (g1, g2) = (6.5, FIELD_WIDTH - 6.5);
            s[0] = v((los - 46.0).max(GOAL_DEFENSE + 4.0), by + (MID - by) * 0.5);
            s[1] = v(los - 1.3, g1 - 0.9);
            s[2] = v(los - 1.3, g1 + 0.9);
            s[3] = v(los - 1.3, g2 - 0.9);
            s[4] = v(los - 1.3, g2 + 0.9);
            for (k, dy) in [-5.0, -3.0, -1.0, 1.0, 3.0, 5.0].iter().enumerate() {
                s[5 + k] = v(los - 1.0, by + dy);
            }
            s[11] = v((los + PUNT_DEPTH).min(TOTAL_LENGTH - 1.0), by);
            s[12] = v(los + 0.75, by);
            s[13] = v(los + 0.75, by - 1.3);
            s[14] = v(los + 0.75, by + 1.3);
            s[15] = v(los + 0.75, by - 2.6);
            s[16] = v(los + 0.75, by + 2.6);
            s[17] = v(los + 1.5, by - 3.8);
            s[18] = v(los + 1.5, by + 3.8);
            s[19] = v(los + 5.5, by + 0.8);
            s[20] = v(los + 0.75, g1);
            s[21] = v(los + 0.75, g2);
        }
        KickKind::FieldGoal | KickKind::ExtraPoint => {
            for (k, dy) in [-0.6, 0.6, -1.9, 1.9, -3.2, 3.2].iter().enumerate() {
                s[k] = v(los - 0.9, by + dy);
            }
            s[6] = v(los - 2.5, by);
            s[7] = v(los - 0.9, by - 4.9);
            s[8] = v(los - 0.9, by + 4.9);
            s[9] = v(los - 7.0, by);
            s[10] = v((los - 25.0).max(GOAL_DEFENSE - 8.0), MID);
            s[11] = v(los + FG_HOLD + 2.5, by + 1.5);
            s[12] = v(los + FG_HOLD, by - 0.5);
            s[13] = v(los + 0.75, by);
            for (k, dy) in [-1.3, 1.3, -2.6, 2.6, -3.9, 3.9].iter().enumerate() {
                s[14 + k] = v(los + 0.75, by + dy);
            }
            s[20] = v(los + 1.4, by - 5.0);
            s[21] = v(los + 1.4, by + 5.0);
        }
    }
    for p in &mut s {
        p.y = p.y.clamp(0.5, FIELD_WIDTH - 0.5);
    }
    s
}

/// Jobs at the snap, and the kick's state.
pub(crate) fn assign(p: &mut Play, kind: KickKind) {
    let (los, by) = (p.los_x(), p.ball_y());
    let kicker = 11;
    let mut k = KickState {
        kind,
        kicker,
        holder: None,
        spot: Vec2::new(los, MID),
        snap_arrive: 0,
        kick_at: 0,
        launched: None,
        land: Vec2::ZERO,
        land_tick: 0,
        plan: None,
        fielder: None,
        released: false,
        landed: None,
        caught_x: None,
        rest_since: None,
        hang: 0.0,
        outcome: None,
        next_yard: None,
    };
    let anchor = |p: &Play, i: usize| Job::Block {
        kind: BlockKind::Return,
        target: None,
        anchor: p.players.pos[i],
    };
    match kind {
        KickKind::Kickoff | KickKind::Onside => {
            k.kick_at = seconds_to_ticks(KICKOFF_APPROACH);
            for i in OFFENSE {
                p.job[i] = match (kind, i) {
                    (KickKind::Kickoff, 0 | 1) => Job::Field,
                    (KickKind::Kickoff, _) => anchor(p, i),
                    _ => Job::Idle,
                };
            }
            for i in DEFENSE {
                p.job[i] = Job::Cover {
                    lane: p.players.pos[i].y,
                };
            }
            p.ball.pos = Vec3::new(los, MID, 0.25);
        }
        KickKind::Punt => {
            k.holder = Some(kicker);
            k.spot = p.players.pos[kicker];
            let from = Vec3::new(los + 0.4, by, 0.4);
            let to = (p.players.pos[kicker] + Vec2::new(-0.3, 0.0)).extend(1.2);
            let snap = long_snap(p);
            let ticks = seconds_to_ticks((to - from).length() / snap).max(1);
            k.snap_arrive = ticks;
            k.kick_at = seconds_to_ticks(PUNT_TIME);
            p.job[0] = Job::Field;
            for (j, g) in [(1, 20), (2, 20), (3, 21), (4, 21)] {
                p.job[j] = Job::Block {
                    kind: BlockKind::Return,
                    target: Some(g),
                    anchor: p.players.pos[j],
                };
            }
            for i in 5..11 {
                p.job[i] = anchor(p, i);
            }
            let line: Vec<usize> = (5..11).collect();
            let protect: Vec<usize> = (12..20).collect();
            p.match_blocks(&line, &protect, |_, _| 0.0);
            p.job[kicker] = Job::Cover { lane: MID };
            p.job[12..20].fill(Job::Idle);
            for i in [20, 21] {
                p.job[i] = Job::Cover {
                    lane: p.players.pos[i].y,
                };
            }
            p.ball.pos = from;
            p.ball.launch(launch_velocity(from, to, ticks as f32 * DT));
        }
        KickKind::FieldGoal | KickKind::ExtraPoint => {
            let holder = 12;
            k.holder = Some(holder);
            k.spot = Vec2::new(los + FG_HOLD, by);
            let from = Vec3::new(los + 0.4, by, 0.4);
            let to = k.spot.extend(0.5);
            let snap = long_snap(p);
            let ticks = seconds_to_ticks((to - from).length() / snap).max(1);
            k.snap_arrive = ticks;
            k.kick_at = seconds_to_ticks(FG_TIME);
            p.job[0..9].fill(Job::Pursue);
            p.job[9..11].fill(Job::Idle);
            p.job[kicker] = Job::Cover { lane: MID };
            p.job[12..ON_FIELD].fill(Job::Idle);
            p.ball.pos = from;
            p.ball.launch(launch_velocity(from, to, ticks as f32 * DT));
        }
    }
    p.kick = Some(k);
}

/// The long snapper's snap speed.
fn long_snap(p: &Play) -> f32 {
    DEFENSE
        .clone()
        .find(|&i| p.roles[i] == Role::Ls)
        .map_or(LONG_SNAP, |i| p.players.skills[i].long_snap)
}

/// The snap (or the kicker's approach on a kickoff).
pub(crate) fn snap(p: &mut Play) {
    let k = p.kick.expect("kick play");
    if !matches!(k.kind, KickKind::Kickoff | KickKind::Onside) {
        p.event(EventKind::Snap);
    }
    p.phase = Phase::Kick;
}

/// One tick of a kick play before anyone has the ball to run with.
pub(crate) fn tick(p: &mut Play, prev: Vec3) {
    let k = p.kick.expect("kick play");
    if k.launched.is_none() {
        if let Some(h) = k.holder
            && p.holder.is_none()
            && p.tick >= k.snap_arrive
        {
            p.holder = Some(h);
            p.ball.state = BallState::Held;
        }
        if p.tick >= k.kick_at {
            launch(p);
        }
        return;
    }
    if k.kind.is_place_kick() {
        through_the_uprights(p, prev);
        return;
    }
    let ball = p.ball.pos;
    match p.ball.state {
        BallState::InFlight => {
            if ball.y < 0.0 || ball.y > FIELD_WIDTH || ball.x < 0.0 {
                let spot = Vec2::new(ball.x.max(GOAL_DEFENSE), ball.y.clamp(0.0, FIELD_WIDTH));
                match k.kind {
                    _ if ball.x < GOAL_DEFENSE => touchback(p),
                    KickKind::Kickoff => short(p),
                    _ => out_of_bounds(p, spot),
                }
                return;
            }
            decide(p);
            try_catch(p);
        }
        BallState::Loose if k.landed.is_none() => landed(p),
        _ => bouncing(p),
    }
}

/// Puts the kick in the air (or has it blocked).
fn launch(p: &mut Play) {
    let mut k = p.kick.expect("kick play");
    let i = k.kicker;
    let sk = p.players.skills[i];
    let block = match k.kind {
        KickKind::Punt => PUNT_BLOCK,
        KickKind::ExtraPoint => PAT_BLOCK,
        KickKind::FieldGoal => FG_BLOCK + FG_BLOCK_LONG * (k.spot.x - 40.0).max(0.0),
        _ => 0.0,
    };
    let from = match k.kind {
        KickKind::Kickoff | KickKind::Onside => k.spot.extend(0.25),
        KickKind::Punt => (p.players.pos[i] + Vec2::new(-0.5, 0.0)).extend(0.9),
        KickKind::FieldGoal | KickKind::ExtraPoint => k.spot.extend(0.25),
    };
    k.launched = Some(p.tick);
    p.holder = None;
    p.ball.pos = from;
    if p.rng.chance(block) {
        let by = OFFENSE
            .min_by(|&a, &b| {
                let d = |j: usize| p.players.pos[j].distance(from.xy());
                d(a).total_cmp(&d(b))
            })
            .expect("eleven receivers");
        p.event(EventKind::Blocked { by: by as u8 });
        k.outcome = Some(KickOutcome::Blocked);
        p.kick = Some(k);
        let vel = Vec3::new(
            p.rng.range(-4.0, 6.0),
            p.rng.range(-4.0, 4.0),
            p.rng.range(1.0, 4.0),
        );
        p.ball.launch(vel);
        p.loose(from.xy());
        return;
    }
    let vel = match k.kind {
        KickKind::Kickoff => {
            let deep = p
                .rng
                .chance(KICKOFF_DEEP * sk.kick_accuracy / AVERAGE_ACCURACY);
            let x = if deep {
                p.rng.range(1.0, 7.0)
            } else {
                p.rng.range(GOAL_DEFENSE + 1.0, GOAL_DEFENSE + 6.0)
            };
            let to = Vec3::new(x, MID + p.rng.range(-8.0, 8.0), REST_HEIGHT);
            let hang = p
                .rng
                .range(KICKOFF_HANG.0 + sk.kick_hang, KICKOFF_HANG.1 + sk.kick_hang);
            aim(from, to, hang, sk.kick_power)
        }
        KickKind::Onside => {
            let side = if p.rng.chance(0.5) { 1.0 } else { -1.0 };
            Vec3::new(
                -p.rng.range(10.0, 14.0),
                side * p.rng.range(1.0, 5.0),
                p.rng.range(1.5, 3.0),
            )
        }
        KickKind::Punt => punt_velocity(p, from, &sk),
        KickKind::FieldGoal | KickKind::ExtraPoint => fg_velocity(from, sk.kick_power),
    };
    // A pooch punt comes down with backspin, and checks up.
    let pooch = k.kind == KickKind::Punt && vel.z > vel.xy().length() * POOCH_STEEP;
    let vel = if k.kind == KickKind::Onside {
        vel
    } else {
        let effort = (vel.length() / sk.kick_power).min(1.0);
        let sigma = sk.kick_accuracy * (BASE_SPREAD + EFFORT_SPREAD * effort * effort);
        let turn = p.rng.normal() * sigma;
        let speed = 1.0 + p.rng.normal() * SPEED_SPREAD;
        vel.xy().rotated(turn).extend(vel.z) * speed
    };
    p.ball.launch(vel);
    if pooch {
        p.ball.check = (POOCH_CHECK + POOCH_CHECK_PIN * sk.pin).clamp(0.0, 1.0);
    }
    p.event(EventKind::Kick {
        kicker: i as u8,
        kind: k.kind.label(),
    });
    k.land = landing_point(from, vel, REST_HEIGHT).unwrap_or(from.xy());
    let t = flight_time(from, vel);
    k.land_tick = p.tick + seconds_to_ticks(t);
    match k.kind {
        KickKind::Kickoff => {
            k.fielder = [0, 1].into_iter().min_by(|&a, &b| {
                let d = |j: usize| p.players.pos[j].distance(k.land);
                d(a).total_cmp(&d(b))
            });
            k.plan = Some(if k.land.x < KICKOFF_LET_GO {
                Field::LetGo
            } else {
                Field::Catch
            });
        }
        KickKind::Onside => {
            k.released = true;
            p.kick = Some(k);
            p.loose(from.xy());
            return;
        }
        KickKind::Punt => {
            k.fielder = Some(0);
            for i in 12..20 {
                p.schedule(
                    i,
                    (0.1, 0.35),
                    Job::Cover {
                        lane: p.players.pos[i].y,
                    },
                );
            }
            for i in 5..11 {
                let lane = MID + (p.players.pos[i].y - MID) * 0.4;
                let wall = Vec2::new(k.land.x + 12.0, lane);
                p.schedule(
                    i,
                    (PEEL, PEEL + 0.3),
                    Job::Block {
                        kind: BlockKind::Return,
                        target: None,
                        anchor: wall,
                    },
                );
            }
        }
        KickKind::FieldGoal | KickKind::ExtraPoint => {}
    }
    p.kick = Some(k);
}

/// Launch velocity carrying the ball from `from` to `to` with about `hang`
/// seconds in the air, flatter if that needs more than `power`; at full
/// power at 45° if even that can't reach.
fn aim(from: Vec3, to: Vec3, hang: f32, power: f32) -> Vec3 {
    let d = from.xy().distance(to.xy());
    let best = (2.0 * d / GRAVITY).sqrt();
    let mut t = hang;
    while t > best {
        let v = launch_velocity(from, to, t);
        if v.length() <= power {
            return v;
        }
        t -= 0.05;
    }
    let dir = (to.xy() - from.xy()).normalized_or_zero();
    let c = core::f32::consts::FRAC_1_SQRT_2;
    (dir * (power * c)).extend(power * c)
}

fn punt_velocity(p: &mut Play, from: Vec3, sk: &crate::skills::Skills) -> Vec3 {
    let power = sk.kick_power;
    let theta = p
        .rng
        .range(PUNT_ANGLE.0 + sk.punt_loft, PUNT_ANGLE.1 + sk.punt_loft);
    // A higher punt hangs longer without losing its distance.
    let level = sin(2.0 * (theta - sk.punt_loft)) / sin(2.0 * theta);
    let v = power * p.rng.range(PUNT_EFFORT.0, PUNT_EFFORT.1) * level.sqrt();
    let aim_y = MID + p.rng.range(-6.0, 6.0);
    let range = v * v * sin(2.0 * theta) / GRAVITY;
    let dir = (Vec2::new(from.x - range, aim_y) - from.xy()).normalized_or_zero();
    let full = (dir * (v * cos(theta))).extend(v * sin(theta));
    let land = landing_point(from, full, REST_HEIGHT).unwrap_or(from.xy());
    if land.x >= POOCH_X {
        return full;
    }
    let target = Vec2::new(
        p.rng
            .range(POOCH_TARGET.0 + sk.pin, POOCH_TARGET.1 + sk.pin),
        aim_y,
    );
    let d = from.xy().distance(target);
    let v = (GRAVITY * d / sin(2.0 * POOCH_ANGLE)).sqrt().min(power);
    let dir = (target - from.xy()).normalized_or_zero();
    (dir * (v * cos(POOCH_ANGLE))).extend(v * sin(POOCH_ANGLE))
}

/// A field goal's launch: at `FG_ANGLE`, toward the middle of the posts,
/// fast enough to clear the bar with room to spare (or as hard as he can).
fn fg_velocity(from: Vec3, power: f32) -> Vec3 {
    let target = Vec2::new(0.0, MID);
    let d = from.xy().distance(target);
    let (s, c) = (sin(FG_ANGLE), cos(FG_ANGLE));
    let rise = d * s / c + from.z - CROSSBAR - FG_MARGIN;
    let v = if rise > 0.0 {
        ((GRAVITY * d * d / (2.0 * c * c * rise)).sqrt() * FG_HEADROOM).min(power)
    } else {
        power
    };
    let dir = (target - from.xy()).normalized_or_zero();
    (dir * (v * c)).extend(v * s)
}

/// A kicker's chance to make a field goal of `distance` yards (from the
/// hold to the posts): the launch `fg_velocity` makes, the spread `launch`
/// puts on it, and the chance it's blocked. For play calling.
pub fn fg_chance(kicker: &crate::skills::Skills, distance: f32) -> f32 {
    use crate::math::normal_cdf;
    let from = Vec3::new(distance, MID, 0.25);
    let vel = fg_velocity(from, kicker.kick_power);
    let speed = vel.length();
    let effort = (speed / kicker.kick_power).min(1.0);
    let sigma = kicker.kick_accuracy * (BASE_SPREAD + EFFORT_SPREAD * effort * effort);
    let tolerance = UPRIGHT_HALF / distance;
    let wide = 2.0 * normal_cdf(tolerance / sigma) - 1.0;
    // The slowest kick on this line that still clears the bar.
    let (s, c) = (sin(FG_ANGLE), cos(FG_ANGLE));
    let rise = distance * s / c + from.z - CROSSBAR;
    let long = if rise <= 0.0 {
        0.0
    } else {
        let need = (GRAVITY * distance * distance / (2.0 * c * c * rise)).sqrt();
        normal_cdf((speed - need) / (speed * SPEED_SPREAD))
    };
    let block = FG_BLOCK + FG_BLOCK_LONG * (distance - 40.0).max(0.0);
    wide * long * (1.0 - block)
}

/// Seconds until a ball launched from `from` at `vel` comes down.
fn flight_time(from: Vec3, vel: Vec3) -> f32 {
    let (a, b, c) = (-0.5 * GRAVITY, vel.z, from.z - REST_HEIGHT);
    let disc = (b * b - 4.0 * a * c).max(0.0);
    ((-b - disc.sqrt()) / (2.0 * a)).max(0.0)
}

fn through_the_uprights(p: &mut Play, prev: Vec3) {
    let ball = p.ball.pos;
    let k = p.kick.expect("kick play");
    if p.ball.state == BallState::InFlight && prev.x > 0.0 && ball.x <= 0.0 {
        let t = prev.x / (prev.x - ball.x);
        let y = prev.y + (ball.y - prev.y) * t;
        let z = prev.z + (ball.z - prev.z) * t;
        let good = (y - MID).abs() <= UPRIGHT_HALF && z >= CROSSBAR;
        p.event(EventKind::FieldGoal { good });
        if let Some(k) = &mut p.kick {
            k.hang = k.launched.map_or(0.0, |t| (p.tick - t) as f32 * DT);
        }
        set_outcome(
            p,
            if good {
                KickOutcome::Good
            } else {
                KickOutcome::NoGood
            },
        );
        p.finish(Outcome::Kicked, k.spot);
    } else if p.ball.state == BallState::Loose {
        p.event(EventKind::FieldGoal { good: false });
        set_outcome(p, KickOutcome::NoGood);
        p.finish(Outcome::Kicked, k.spot);
    }
}

/// The returner's call, once the ball is near enough to coming down.
fn decide(p: &mut Play) {
    let mut k = p.kick.expect("kick play");
    if k.plan.is_some() || p.tick + seconds_to_ticks(DECIDE) < k.land_tick {
        return;
    }
    let left = k.land_tick.saturating_sub(p.tick) as f32 * DT;
    let cover = DEFENSE
        .map(|d| p.players.pos[d].distance(k.land) / p.players.phys[d].speed)
        .fold(f32::INFINITY, f32::min);
    let fair_catch = k
        .fielder
        .map_or(FAIR_CATCH, |f| p.players.skills[f].fair_catch);
    k.plan = Some(if k.land.x < LET_GO_X {
        Field::LetGo
    } else if cover - left < fair_catch {
        Field::FairCatch
    } else {
        Field::Catch
    });
    p.kick = Some(k);
}

fn try_catch(p: &mut Play) {
    let k = p.kick.expect("kick play");
    let (Some(f), Some(Field::Catch | Field::FairCatch)) = (k.fielder, k.plan) else {
        return;
    };
    let ball = p.ball.pos;
    if ball.z > CATCH_HEIGHT
        || p.ball.vel.z > 0.0
        || p.players.pos[f].distance(ball.xy()) > CATCH_REACH
    {
        return;
    }
    let fair = k.plan == Some(Field::FairCatch);
    let at = p.players.pos[f];
    p.event(EventKind::KickCatch {
        player: f as u8,
        fair,
    });
    let mut k = k;
    k.caught_x = Some(at.x);
    k.hang = airtime(p, &k);
    let base = if k.kind == KickKind::Punt {
        MUFF_PUNT
    } else {
        MUFF_KICKOFF
    };
    let sk = &p.players.skills[f];
    let muff = base * (1.0 - sk.hands).max(0.0) / 0.04 * sk.muff;
    if p.rng.chance(muff.min(0.5)) {
        p.event(EventKind::Muff { player: f as u8 });
        k.released = true;
        k.landed = Some(at);
        p.kick = Some(k);
        let vel =
            p.ball.vel.xy() * 0.15 + Vec2::new(p.rng.range(-2.0, 2.0), p.rng.range(-2.0, 2.0));
        p.ball.launch(vel.extend(p.rng.range(1.0, 2.5)));
        p.loose(at);
        return;
    }
    p.kick = Some(k);
    if fair {
        set_outcome(p, KickOutcome::FairCatch);
        p.finish(Outcome::Downed, at);
        return;
    }
    if at.x < GOAL_DEFENSE {
        // Caught in the end zone: he takes a knee.
        touchback(p);
        return;
    }
    start_return(p, f);
}

/// The returner has it: everyone plays the return.
fn start_return(p: &mut Play, r: usize) {
    release(p);
    p.holder = Some(r);
    p.ball.state = BallState::Held;
    p.phase = Phase::Run;
    for i in OFFENSE.filter(|&i| i != r) {
        if matches!(p.job[i], Job::Field) {
            p.job[i] = Job::Escort;
        }
    }
    let react = match p.kick {
        Some(k) if k.kind == KickKind::Kickoff => KICKOFF_REACT,
        _ => (0.05, 0.3),
    };
    for d in DEFENSE {
        p.schedule(d, react, Job::Pursue);
    }
    pair_blocks(p);
}

/// Return blockers who aren't in a block take the cover men coming, one
/// each, nearest first; a man already past a blocker is no use to him.
fn pair_blocks(p: &mut Play) {
    let blockers: Vec<usize> = OFFENSE
        .filter(|&i| {
            p.engaged[i].is_none()
                && matches!(
                    p.job[i],
                    Job::Block {
                        kind: BlockKind::Return,
                        ..
                    }
                )
        })
        .collect();
    let cover: Vec<usize> = DEFENSE.filter(|&d| p.engaged[d].is_none()).collect();
    for &b in &blockers {
        if let Job::Block { target, .. } = &mut p.job[b] {
            *target = None;
        }
    }
    p.match_blocks(&blockers, &cover, |p, (b, d)| {
        if p.players.pos[d].x < p.players.pos[b].x - 2.0 {
            50.0
        } else {
            0.0
        }
    });
}

/// Dynamic kickoff: the ball is down or caught, so everyone may go.
fn release(p: &mut Play) {
    let Some(mut k) = p.kick else {
        return;
    };
    if k.released {
        return;
    }
    k.released = true;
    p.kick = Some(k);
    for i in OFFENSE {
        if let Job::Block {
            kind: BlockKind::Return,
            target: None,
            anchor,
        } = &mut p.job[i]
        {
            anchor.x -= 6.0;
        }
    }
    pair_blocks(p);
}

fn landed(p: &mut Play) {
    let mut k = p.kick.expect("kick play");
    let at = p.ball.pos.xy();
    k.landed = Some(at);
    k.hang = airtime(p, &k);
    p.kick = Some(k);
    match k.kind {
        KickKind::Kickoff if at.x < GOAL_DEFENSE => touchback(p),
        KickKind::Kickoff if at.x > LANDING_ZONE_END => short(p),
        KickKind::Kickoff => {
            release(p);
            p.loose(at);
        }
        KickKind::Punt if at.x < GOAL_DEFENSE => touchback(p),
        _ => {}
    }
}

/// An untouched punt on the ground: the coverage downs it.
fn bouncing(p: &mut Play) {
    let ball = p.ball.pos;
    if ball.x < GOAL_DEFENSE {
        touchback(p);
        return;
    }
    if ball.y < 0.0 || ball.y > FIELD_WIDTH {
        out_of_bounds(p, Vec2::new(ball.x, ball.y.clamp(0.0, FIELD_WIDTH)));
        return;
    }
    let mut k = p.kick.expect("kick play");
    if p.ball.is_at_rest() {
        let since = *k.rest_since.get_or_insert(p.tick);
        p.kick = Some(k);
        if p.tick >= since + seconds_to_ticks(REST_WHISTLE) {
            downed(p, None);
            return;
        }
    }
    if ball.z > 1.0 || p.ball.vel.xy().length() > DOWN_SPEED {
        return;
    }
    let by = DEFENSE
        .clone()
        .find(|&d| p.players.pos[d].distance(ball.xy()) < DOWN_RANGE && p.tick >= p.stun_until[d]);
    if let Some(d) = by {
        downed(p, Some(d));
    }
}

fn airtime(p: &Play, k: &KickState) -> f32 {
    k.launched.map_or(0.0, |t| (p.tick - t) as f32 * DT)
}

fn set_outcome(p: &mut Play, outcome: KickOutcome) {
    if let Some(k) = &mut p.kick {
        k.outcome = Some(outcome);
    }
}

fn touchback(p: &mut Play) {
    let k = p.kick.expect("kick play");
    let yard = match k.kind {
        KickKind::Kickoff if k.landed.is_none_or(|l| l.x < GOAL_DEFENSE) => KICKOFF_TOUCHBACK,
        _ => TOUCHBACK,
    };
    p.event(EventKind::Touchback);
    if let Some(k) = &mut p.kick {
        k.outcome = Some(KickOutcome::Touchback);
        k.next_yard = Some(yard);
    }
    p.finish(Outcome::Downed, Vec2::new(GOAL_DEFENSE, MID));
}

fn short(p: &mut Play) {
    if let Some(k) = &mut p.kick {
        k.outcome = Some(KickOutcome::Short);
        k.next_yard = Some(KICKOFF_SHORT);
    }
    let at = p.ball.pos.xy();
    p.finish(
        Outcome::Downed,
        Vec2::new(at.x, at.y.clamp(0.0, FIELD_WIDTH)),
    );
}

fn out_of_bounds(p: &mut Play, spot: Vec2) {
    p.event(EventKind::OutOfBounds { carrier: u8::MAX });
    set_outcome(p, KickOutcome::OutOfBounds);
    p.finish(Outcome::OutOfBounds, spot);
}

fn downed(p: &mut Play, by: Option<usize>) {
    p.event(EventKind::Downed {
        player: by.map_or(u8::MAX, |d| d as u8),
    });
    set_outcome(p, KickOutcome::Downed);
    let b = p.ball.pos;
    p.finish(Outcome::Downed, Vec2::new(b.x, b.y.clamp(0.0, FIELD_WIDTH)));
}

/// Whether player `i` must stand still: on a dynamic kickoff, everyone but
/// the kicker and the returners until the ball lands or is caught.
pub(crate) fn held(p: &Play, i: usize) -> bool {
    p.kick.is_some_and(|k| {
        k.kind == KickKind::Kickoff
            && !k.released
            && i != k.kicker
            && !matches!(p.job[i], Job::Field)
    })
}

/// A cover man's run: the kicker's approach, then lanes that squeeze to
/// where the ball comes down. `None` once there's a runner or a loose ball
/// to chase (he pursues).
pub(crate) fn cover_goal(p: &Play, i: usize, lane: f32) -> Option<Goal> {
    let k = p.kick?;
    let me = p.players.pos[i];
    if k.launched.is_none() {
        return Some(if i != k.kicker {
            // Gunners get downfield.
            Goal::through(Vec2::new(me.x - 20.0, lane))
        } else {
            match k.kind {
                KickKind::Kickoff | KickKind::Onside => Goal::with_speed(k.spot, 4.0),
                KickKind::Punt => Goal::arrive(me),
                KickKind::FieldGoal | KickKind::ExtraPoint => {
                    Goal::arrive(k.spot + Vec2::new(0.7, 0.4))
                }
            }
        });
    }
    if p.holder.is_some() || p.phase != Phase::Kick || k.landed.is_some() {
        return None;
    }
    if i == k.kicker {
        // He hangs back as the last man (on a kickoff, behind his
        // teammates until they're released).
        let x = match k.kind {
            KickKind::Kickoff => (k.land.x + 15.0).max(k.spot.x - 15.0),
            _ => k.land.x + 15.0,
        };
        return Some(Goal::arrive(Vec2::new(x, MID)));
    }
    let squeeze = (me.distance(k.land) / 25.0).clamp(0.15, 1.0);
    let y = k.land.y + (lane - k.land.y) * squeeze;
    Some(Goal::through(Vec2::new(k.land.x, y)))
}

/// Where a returner goes: under the ball, or (the other kickoff returner)
/// ahead of it to lead the return; well clear of a punt he's letting go.
pub(crate) fn field_goal(p: &Play, i: usize) -> Goal {
    let me = p.players.pos[i];
    let Some(k) = p.kick.filter(|k| k.launched.is_some()) else {
        return Goal::arrive(me);
    };
    if k.fielder != Some(i) {
        let side = if me.y < k.land.y { -1.0 } else { 1.0 };
        return Goal::arrive(k.land + Vec2::new(5.0, side * 3.0));
    }
    match k.plan {
        Some(Field::LetGo) => Goal::arrive(k.land + Vec2::new(6.0, 0.0)),
        // A kickoff he takes on the move: he waits a few yards deep, then
        // comes forward through the catch.
        Some(Field::Catch) if k.kind == KickKind::Kickoff => {
            let left = k.land_tick.saturating_sub(p.tick) as f32 * DT;
            let start = k.land - Vec2::new(RUN_UP, 0.0);
            let run = (2.0 * RUN_UP / p.players.phys[i].accel).sqrt();
            if left > run || me.distance(start) > 1.0 && left > 0.5 * run {
                Goal::arrive(start)
            } else {
                Goal::through(k.land + Vec2::new(RUN_UP, 0.0))
            }
        }
        _ => Goal::arrive(k.land),
    }
}

/// Fills in a finished kick play's result.
pub(crate) fn finalize(p: &Play, r: &mut PlayResult) {
    let Some(k) = p.kick else {
        return;
    };
    let mut outcome = k.outcome.unwrap_or(match r.outcome {
        Outcome::FumbleLost => KickOutcome::Recovered,
        _ => KickOutcome::Returned,
    });
    let mut next_yard = k.next_yard;
    let receiving_has_it = !matches!(r.outcome, Outcome::FumbleLost | Outcome::Kicked);
    let in_end_zone = r.spot_x <= GOAL_DEFENSE + 1e-3;
    if receiving_has_it
        && outcome != KickOutcome::Blocked
        && (r.outcome == Outcome::Safety || (r.outcome == Outcome::OutOfBounds && in_end_zone))
    {
        // Downed or run out of his own end zone after a kick: a touchback.
        outcome = KickOutcome::Touchback;
        next_yard = Some(TOUCHBACK);
        r.outcome = Outcome::Downed;
    }
    if outcome == KickOutcome::Blocked && r.outcome == Outcome::Safety {
        r.outcome = Outcome::Downed;
        next_yard = Some(TOUCHBACK);
    }
    let ended = k.caught_x.or(k.landed.map(|l| l.x)).unwrap_or(r.spot_x);
    let distance = match k.kind {
        KickKind::FieldGoal | KickKind::ExtraPoint => k.spot.x,
        KickKind::Punt => p.los_x() - ended.max(GOAL_DEFENSE),
        _ => k.spot.x - ended.max(GOAL_DEFENSE),
    };
    let hang = match (k.launched, outcome) {
        (_, KickOutcome::Blocked) | (None, _) => 0.0,
        (Some(t), _) if k.hang == 0.0 => (r.ticks - t) as f32 * DT,
        _ => k.hang,
    };
    let return_yards = match (k.caught_x, outcome) {
        (Some(c), KickOutcome::Returned) => r.spot_x.min(crate::play::GOAL_OFFENSE) - c,
        _ => 0.0,
    };
    r.kind = crate::events::PlayKind::Kick;
    r.kick = Some(KickResult {
        kind: k.kind,
        outcome,
        distance,
        hang,
        return_yards,
        next_yard,
    });
}

/// One line describing a kick play, in the receiving team's terms.
/// `name` puts a name to a slot.
pub(crate) fn summary(
    p: &Play,
    r: &PlayResult,
    kr: &KickResult,
    name: &dyn Fn(usize) -> String,
) -> String {
    let yards = |x: f32| (x - GOAL_DEFENSE).round() as i32;
    let spot = |x: f32| {
        let y = yards(x);
        match y {
            50 => "the 50".to_string(),
            y if y < 50 => format!("the receiving {y}"),
            y => format!("the kicking {}", 100 - y),
        }
    };
    let kind = kr.kind.label();
    let d = kr.distance.round() as i32;
    let who = |f: &dyn Fn(&EventKind) -> Option<u8>| {
        p.events
            .iter()
            .find_map(|e| f(&e.kind))
            .map(|i| name(usize::from(i)))
    };
    let by = |n: Option<String>| n.map_or(String::new(), |n| format!(" by {n}"));
    let returner = by(who(&|e| match *e {
        EventKind::KickCatch { player, .. } => Some(player),
        EventKind::Recovery { player, .. } if player < 11 => Some(player),
        _ => None,
    }));
    if kr.outcome != KickOutcome::Blocked && r.outcome == Outcome::FumbleLost {
        let got = p.events.iter().rev().find_map(|e| match e.kind {
            EventKind::Recovery { player, .. } => Some(name(usize::from(player))),
            _ => None,
        });
        let back = if r.defensive_td { ", touchdown" } else { "" };
        return match who(&|e| e.dropped(Some(kr.kind))) {
            Some(f) => format!("{kind} fumbled by {f}, recovered{}{back}", by(got)),
            None => format!("{kind}, recovered{}{back}", by(got)),
        };
    }
    match kr.outcome {
        KickOutcome::Good => format!("{kind} from {d} yards is good"),
        KickOutcome::NoGood => format!("{kind} from {d} yards is no good"),
        KickOutcome::Blocked => format!("{kind} blocked"),
        KickOutcome::Touchback => format!("{kind}, touchback"),
        KickOutcome::Short => format!("{kind} short of the landing zone, ball at the 40"),
        KickOutcome::FairCatch => format!("{kind} {d} yards, fair catch at {}", spot(r.spot_x)),
        KickOutcome::Downed => format!("{kind} {d} yards, downed at {}", spot(r.spot_x)),
        KickOutcome::OutOfBounds => {
            format!("{kind} {d} yards, out of bounds at {}", spot(r.spot_x))
        }
        KickOutcome::Recovered => format!("{kind}, recovered by the kicking team"),
        KickOutcome::Returned if r.outcome == Outcome::Touchdown => {
            format!(
                "{kind} returned {} yards{returner} for a touchdown",
                kr.return_yards.round() as i32
            )
        }
        KickOutcome::Returned => format!(
            "{kind} {d} yards, returned {}{returner} to {}",
            kr.return_yards.round() as i32,
            spot(r.spot_x)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::personnel::DefPackage;
    use crate::play::PlaySetup;
    use crate::playbook::{Coverage, DefenseCall, OffenseCall, OffensePlay};
    use crate::rng::Pcg32;

    pub(crate) fn kick(seed: u64, kind: KickKind, los: f32, by: f32) -> Play {
        let mut rng = Pcg32::new(seed, 77);
        let a = Squad::placeholder(&mut rng);
        let b = Squad::placeholder(&mut rng);
        let off = OffenseCall {
            formation: 0,
            play: OffensePlay::Run {
                concept: 0,
                right: true,
            },
        };
        let def = DefenseCall {
            package: DefPackage::Base,
            coverage: Coverage::Cover3,
            watch: Default::default(),
        };
        let setup = PlaySetup::kick(kind, los, by, off, def, &a, &b);
        Play::new(setup, Pcg32::derive(seed, 5))
    }

    struct Tally {
        n: f32,
        distance: f32,
        hang: f32,
        returns: f32,
        return_yards: f32,
        outcomes: Vec<KickOutcome>,
    }

    impl Tally {
        fn share(&self, o: KickOutcome) -> f32 {
            self.outcomes.iter().filter(|&&x| x == o).count() as f32 / self.n
        }
    }

    fn tally(kind: KickKind, los: f32, n: u64) -> Tally {
        let mut t = Tally {
            n: n as f32,
            distance: 0.0,
            hang: 0.0,
            returns: 0.0,
            return_yards: 0.0,
            outcomes: Vec::new(),
        };
        for seed in 0..n {
            let r = kick(seed, kind, los, MID).run().clone();
            let k = r.kick.expect("kick plays have a kick result");
            assert_eq!(r.kind, crate::events::PlayKind::Kick);
            t.distance += k.distance / t.n;
            t.hang += k.hang / t.n;
            if k.outcome == KickOutcome::Returned {
                t.returns += 1.0;
                t.return_yards += k.return_yards;
            }
            t.outcomes.push(k.outcome);
        }
        t
    }

    #[test]
    fn kickoffs_carry_to_the_goal_line_and_most_are_returned() {
        let t = tally(KickKind::Kickoff, 75.0, 150);
        assert!(
            (54.0..66.0).contains(&t.distance),
            "distance {}",
            t.distance
        );
        assert!((3.5..4.6).contains(&t.hang), "hang {}", t.hang);
        let tb = t.share(KickOutcome::Touchback);
        assert!((0.05..0.45).contains(&tb), "touchbacks {tb}");
        assert!(t.returns / t.n > 0.5);
        let avg = t.return_yards / t.returns;
        assert!((14.0..32.0).contains(&avg), "return average {avg}");
    }

    #[test]
    fn punts_are_fair_caught_or_returned() {
        let t = tally(KickKind::Punt, 75.0, 150);
        assert!((43.0..55.0).contains(&t.distance), "gross {}", t.distance);
        assert!((4.0..5.2).contains(&t.hang), "hang {}", t.hang);
        assert!(t.share(KickOutcome::FairCatch) > 0.2);
        assert!(t.returns / t.n > 0.25);
        // From midfield the punter pooches it short of the goal line.
        let pooch = tally(KickKind::Punt, 55.0, 100);
        assert!(pooch.share(KickOutcome::Touchback) < 0.3);
    }

    #[test]
    fn field_goals_get_harder_with_distance() {
        let make = |los: f32| tally(KickKind::FieldGoal, los, 150).share(KickOutcome::Good);
        let (short, long) = (make(30.0), make(50.0));
        assert!(short > 0.85, "37-yard make rate {short}");
        assert!(long < short && long > 0.4, "57-yard make rate {long}");
        let pat = tally(KickKind::ExtraPoint, 25.0, 100).share(KickOutcome::Good);
        assert!(pat > 0.9, "extra points {pat}");
    }

    #[test]
    fn the_analytic_make_chance_tracks_the_kicks() {
        let mut rng = Pcg32::new(0, 77);
        let a = Squad::placeholder(&mut rng);
        let k = a
            .players
            .iter()
            .find(|(p, _)| *p == Position::K)
            .unwrap()
            .1
            .skills;
        let close = fg_chance(&k, 30.0);
        let far = fg_chance(&k, 60.0);
        assert!(close > 0.9 && far < close, "{close} {far}");
        assert_eq!(fg_chance(&k, 90.0), 0.0);
    }

    #[test]
    fn onside_kicks_are_sometimes_recovered() {
        let t = tally(KickKind::Onside, 75.0, 150);
        let rec = t.share(KickOutcome::Recovered);
        assert!(rec > 0.0 && rec < 0.3, "recovered {rec}");
        assert!(t.distance < 20.0, "onside kicks travel {}", t.distance);
    }
}
