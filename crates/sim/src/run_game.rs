//! The run game (plan §5.4): gaps, how each concept is blocked, how the
//! defense fits it, and how the back reads it.
//!
//! - Gaps are measured off the actual line at the snap: A between center
//!   and guard, B guard–tackle, C outside the tackle (to an attached tight
//!   end), D outside that. [`gaps`] lists all eight, left to right.
//! - Blocking by scheme ([`assign`]). Zone: every lineman and attached tight
//!   end blocks the man nearest his play-side gap; whoever has nobody helps
//!   a neighbor and climbs (the contest's double team). Power: the play side
//!   blocks down, the back-side guard pulls through the hole, and a fullback
//!   or tight end kicks out the end man on the line. Counter: both back-side
//!   guard and tackle pull; the guard kicks out, the tackle leads. Draw: the
//!   line pass-sets (riding rushers upfield, no doubles) until the late
//!   handoff, then run-blocks whoever it has; the rush is fooled for
//!   `DRAW_READ` × `diagnose`. Trap: the play-side tackle is left free and
//!   the back-side guard pulls to kick him out. Duo: everyone takes the man
//!   in front (doubles where nobody is), straight ahead. Lead: the same,
//!   with a fullback (or tight end) leading on the play-side linebacker.
//!   Sweep (the toss): the play side blocks down, the play-side guard pulls
//!   around them, and the back runs flat for the sideline while the QB
//!   pitches it to him in the air (`play`'s `TOSS_*`); then he turns up. Buck
//!   sweep: a wide handoff behind both guards. Split zone: zone,
//!   with a fullback or tight end crossing to kick out the back-side end.
//! - Fits ([`assign_fits`]): before the snap every front defender owns a
//!   gap. Ends own the C gaps; the rest take the closest free gaps within
//!   `FIT_REACH` (a box safety or nickel only an outside one), and anyone
//!   left over doubles his nearest gap. Whoever has the outermost gap on a
//!   side keeps contain. Linemen attack their gap at the snap of a run,
//!   meeting it at `FIT_LINE`; linebackers and box defenders once they read
//!   it (`RUN_READ` × `diagnose`), at `FIT_BACKER` or `FIT_ALLEY` past the
//!   line. The secondary comes up to pursue after its full `diagnose`, but
//!   sees a run off tackle or wider sooner (`WIDE_READ`: it's the force),
//!   and sooner in man coverage, where a receiver's block gives it away
//!   (`MAN_READ`). A jet's motion tips it before the snap: the edge and the
//!   secondary on that side have `MOTION_READ` of the wait.
//! - A fitting defender fills his gap when the ball comes to it and flows
//!   with it, staying a step inside, when it goes away; a contain defender
//!   stays outside the ball. Once the runner is past the line or close,
//!   he pursues. Blocks decide who controls each gap.
//! - The back aims at the designed gap. He scores lanes by the ground he
//!   can gain before a tackler gets there (see `agents`); `vision` sets how
//!   badly he misjudges them (`VISION_ERROR`). He presses the aiming point
//!   until he's near the line (`PRESS_DEPTH`), then the scheme sets how
//!   strongly he sticks to it ([`design_pull`]): a zone back cuts back or
//!   bounces freely, a gap-scheme back hits his hole. The outside zone's
//!   mesh and aiming point are wider and flatter (`WIDE_AIM`, `WIDE_MESH`).
//!
//! Tuning knobs are the constants below.

use crate::math::{Vec2, side_sign};
use crate::personnel::Role;
use crate::play::{BlockKind, Job, Phase, Play};
use crate::playbook::{
    Coverage, Gap, OffensePlay, RUN_CONCEPTS, RunCarrier, RunConcept, RunScheme,
};
use crate::players::{DEFENSE, Goal, OFFENSE, Position};

/// How far (yards) a back's read of a lane can be off, for vision 0.
pub(crate) const VISION_ERROR: f32 = 2.5;
/// Score cost per yard of straying from the designed gap: while the back
/// is still pressing it (more than `PRESS_DEPTH` behind the line) he sticks
/// to it hard; at the line the scheme decides how freely he cuts.
pub(crate) fn design_pull(scheme: RunScheme, pressing: bool) -> f32 {
    if pressing {
        return PRESS_PULL;
    }
    match scheme {
        RunScheme::Zone | RunScheme::SplitZone | RunScheme::Draw => 0.25,
        RunScheme::Sweep | RunScheme::Buck => 0.35,
        RunScheme::Power
        | RunScheme::Counter
        | RunScheme::Trap
        | RunScheme::Duo
        | RunScheme::Lead => 0.55,
    }
}
pub(crate) const PRESS_DEPTH: f32 = 1.5;
const PRESS_PULL: f32 = 0.9;
/// Seconds before the back starts to the mesh: the draw's delay, the
/// counter step, the trap's jab step (so the puller gets there first).
pub(crate) fn carrier_delay(scheme: RunScheme) -> f32 {
    match scheme {
        RunScheme::Draw => 0.3,
        RunScheme::Counter => 0.3,
        RunScheme::Trap | RunScheme::Buck => 0.2,
        _ => 0.0,
    }
}
/// Run keys (linemen firing out low) are quick to read: a front defender
/// sees run in this share of his `diagnose` time.
const RUN_READ: f32 = 0.6;
/// The secondary's share of its `diagnose` time on a run off tackle or
/// wider, on any run while in man coverage, and (the front's too) on the
/// side a jet is running to.
const WIDE_READ: f32 = 0.85;
const MAN_READ: f32 = 0.6;
const MOTION_READ: f32 = 0.4;
/// A draw is built to fool the rush: a rushing lineman takes this many
/// times his `diagnose` to see the handoff.
/// The average player's; each has his own (`Skills::draw_read`).
pub(crate) const DRAW_READ: f32 = 2.0;
/// A defender takes a free gap only within this (yards across).
const FIT_REACH: f32 = 4.0;
/// Gap widths outside the tackle when no tight end is attached.
const C_WIDTH: f32 = 1.3;
const D_WIDTH: f32 = 3.5;
/// An attached tight end is within this of his tackle.
const ATTACHED: f32 = 2.6;
/// Front defenders: within these of the ball before the snap.
const BOX_DEPTH: f32 = 8.5;
const BOX_WIDTH: f32 = 9.0;
/// Where a fitting defender meets the play: a lineman just across the line,
/// a linebacker a little past it, an alley player deeper.
const FIT_LINE: f32 = -0.3;
const FIT_BACKER: f32 = 2.0;
const FIT_ALLEY: f32 = 3.0;
/// Within this of his gap the ball is coming to him: fill.
const FILL: f32 = 2.0;
/// A flowing defender stays this far inside the ball.
const INSIDE: f32 = 1.2;
/// A contain defender stays this far outside the ball.
const OUTSIDE: f32 = 1.2;
/// The fit ends (pursuit) once the runner is this far past the line or
/// this close.
const PAST_LINE: f32 = 0.5;
const CLOSE: f32 = 2.5;
/// A screen's lead blocker looks this far for a man, and weighs how close
/// he is to himself this much against how close he is to the runner.
const SCREEN_RANGE: f32 = 9.0;
const SCREEN_NEAR: f32 = 0.7;
/// How far past the line they'll take a man before the catch.
const SCREEN_HOLD: f32 = 3.0;

/// The eight gaps, left (−y) to right.
pub(crate) fn gaps(p: &Play) -> [f32; 8] {
    let mut line: Vec<f32> = OFFENSE
        .filter(|&i| p.roles[i].is_lineman())
        .map(|i| p.players.pos[i].y)
        .collect();
    line.sort_by(f32::total_cmp);
    let (lt, lg, c, rg, rt) = (line[0], line[1], line[2], line[3], line[4]);
    let attached = |tackle: f32, out: f32| {
        OFFENSE
            .filter(|&i| p.roles[i].is_tight_end())
            .map(|i| p.players.pos[i].y)
            .filter(|&y| (y - tackle) * out > 0.0 && (y - tackle).abs() < ATTACHED)
            .min_by(|a, b| (a - tackle).abs().total_cmp(&(b - tackle).abs()))
    };
    let outside = |tackle: f32, out: f32| match attached(tackle, out) {
        Some(te) => ((tackle + te) / 2.0, te + out * C_WIDTH),
        None => (tackle + out * C_WIDTH, tackle + out * D_WIDTH),
    };
    let (lc, ld) = outside(lt, -1.0);
    let (rc, rd) = outside(rt, 1.0);
    [
        ld,
        lc,
        (lt + lg) / 2.0,
        (lg + c) / 2.0,
        (c + rg) / 2.0,
        (rg + rt) / 2.0,
        rc,
        rd,
    ]
}

/// The outside zone stretches the defense: the back aims `WIDE_AIM` outside
/// the D gap, at the line rather than past it, so his track runs flat to
/// the sideline before he turns up; under center he takes the ball
/// `WIDE_MESH` off the ball (the QB reaching `WIDE_QB` toward him).
pub(crate) const WIDE_AIM: f32 = 1.5;
pub(crate) const WIDE_MESH: f32 = 2.0;
pub(crate) const WIDE_QB: f32 = 1.1;

/// Whether `concept` runs wide: the stretch (zone to the D gap) or a sweep.
pub(crate) fn is_wide(concept: &RunConcept) -> bool {
    (concept.scheme == RunScheme::Zone && concept.gap == Gap::D)
        || matches!(concept.scheme, RunScheme::Sweep | RunScheme::Buck)
}

/// Index into [`gaps`] of `gap` on side `side` (+1 right, −1 left).
pub(crate) fn gap_index(gap: Gap, side: f32) -> usize {
    if side > 0.0 {
        4 + gap.depth()
    } else {
        3 - gap.depth()
    }
}

/// Defenders in the front: the line, linebackers, and anyone else lined up
/// in the box.
fn front(p: &Play) -> Vec<usize> {
    DEFENSE
        .filter(|&d| {
            // Cover 0's free safety is the last man, not a gap filler.
            if p.setup.defense.coverage == Coverage::Cover0 && p.roles[d] == Role::Fs {
                return false;
            }
            let at = p.players.pos[d];
            matches!(p.players.position[d], Position::Dl | Position::Lb)
                || (at.x - p.los_x() < BOX_DEPTH && (at.y - p.ball_y()).abs() < BOX_WIDTH)
        })
        .collect()
}

/// Gives every front defender his gap before the snap.
pub(crate) fn assign_fits(p: &mut Play) {
    let gaps = p.gaps;
    let mut taken = [false; 8];
    let mut fits: Vec<Option<(usize, bool)>> = vec![None; 22];
    let front = front(p);
    // Ends: the C gap on their side; contain unless someone has the D gap.
    for &d in &front {
        if matches!(p.roles[d], Role::DeL | Role::DeR) {
            let k = if p.roles[d] == Role::DeL { 1 } else { 6 };
            taken[k] = true;
            fits[d] = Some((k, true));
        }
    }
    // The rest: closest defender–gap pairs first. A box defender who isn't
    // a linebacker only takes an outside gap. Whoever is left with nothing
    // within `FIT_REACH` doubles the nearest gap instead (a plus-one).
    let mut left: Vec<usize> = front
        .iter()
        .copied()
        .filter(|&d| fits[d].is_none())
        .collect();
    let allowed = |d: usize, k: usize| {
        matches!(p.players.position[d], Position::Dl | Position::Lb) || matches!(k, 0 | 1 | 6 | 7)
    };
    while !left.is_empty() {
        let best = left
            .iter()
            .flat_map(|&d| (0..8).map(move |k| (d, k)))
            .filter(|&(d, k)| !taken[k] && allowed(d, k))
            .map(|(d, k)| (d, k, (gaps[k] - p.players.pos[d].y).abs()))
            .filter(|&(_, _, dist)| dist <= FIT_REACH)
            .min_by(|a, b| a.2.total_cmp(&b.2));
        let (d, k) = match best {
            Some((d, k, _)) => {
                taken[k] = true;
                (d, k)
            }
            None => {
                let d = left[0];
                let y = p.players.pos[d].y;
                let k = (0..8)
                    .filter(|&k| allowed(d, k))
                    .min_by(|&a, &b| (gaps[a] - y).abs().total_cmp(&(gaps[b] - y).abs()))
                    .unwrap_or(0);
                (d, k)
            }
        };
        fits[d] = Some((k, k == 0 || k == 7));
        left.retain(|&o| o != d);
    }
    // With the D gap taken, the end plays his C gap square.
    for (c, dg) in [(1, 0), (6, 7)] {
        if taken[dg] {
            for f in fits.iter_mut().flatten() {
                if f.0 == c {
                    f.1 = false;
                }
            }
        }
    }
    p.fit = fits;
}

/// Defenders read run: linemen at once (on a draw, after `DRAW_READ` × their
/// `diagnose`: they were rushing the passer), the rest of the front after `RUN_READ` ×
/// their `diagnose`, the secondary after their full `diagnose` (they come
/// up to pursue).
pub(crate) fn read_run(p: &mut Play, linemen_now: bool) {
    let (wide, jet) = match p.setup.offense.play {
        OffensePlay::Run { concept, right } => {
            let c = &RUN_CONCEPTS[concept];
            let side = if right { 1.0 } else { -1.0 };
            (
                c.gap.depth() >= 2,
                (c.carrier == RunCarrier::Jet).then_some(side),
            )
        }
        _ => (false, None),
    };
    let man = p.setup.defense.coverage.is_man();
    for d in DEFENSE {
        let motion = if jet.is_some_and(|s| (p.players.pos[d].y - p.ball_y()) * s > 0.0) {
            MOTION_READ
        } else {
            1.0
        };
        let Some((gap, contain)) = p.fit[d] else {
            if !matches!(p.job[d], Job::Pursue) {
                let mut share = if wide { WIDE_READ } else { 1.0 };
                if man {
                    share = share.min(MAN_READ);
                }
                let r = p.players.skills[d].diagnose * share.min(motion);
                p.schedule(d, (r, r + 0.3), Job::Pursue);
            }
            continue;
        };
        let job = Job::Fit { gap, contain };
        if p.players.position[d] == Position::Dl && linemen_now {
            p.job[d] = job;
            p.pending[d] = None;
        } else if p.players.position[d] == Position::Dl {
            // Fooled: he was rushing the passer.
            let sk = &p.players.skills[d];
            let r = sk.diagnose * sk.draw_read;
            p.schedule(d, (r, r + 0.2), job);
        } else {
            let r = p.players.skills[d].diagnose * RUN_READ * motion;
            p.schedule(d, (r, r + 0.15), job);
        }
    }
}

/// Where a fitting defender goes. `None`: the fit is over, pursue.
pub(crate) fn fit_goal(p: &Play, d: usize, gap: usize, contain: bool) -> Option<Goal> {
    let me = p.players.pos[d];
    let ball = match (p.holder, p.carrier) {
        (Some(h), _) if h != p.qb || p.phase != Phase::Backfield => p.players.pos[h],
        (_, Some(c)) => p.players.pos[c],
        _ => p.ball.pos.xy(),
    };
    let los = p.los_x();
    let handed_off = p.phase == Phase::Run && p.holder.is_some();
    if handed_off && (ball.x > los + PAST_LINE || me.distance(ball) < CLOSE) {
        return None;
    }
    let gy = p.gaps[gap];
    let depth = los
        + match p.players.position[d] {
            Position::Dl => FIT_LINE,
            Position::Lb => FIT_BACKER,
            _ => FIT_ALLEY,
        };
    if contain {
        let out = side_sign(gy - p.ball_y());
        let y = if (ball.y - gy) * out > -OUTSIDE {
            ball.y + out * OUTSIDE
        } else {
            gy
        };
        return Some(Goal::through(Vec2::new(depth, y)));
    }
    let off = ball.y - gy;
    if off.abs() < FILL {
        Some(Goal::through(Vec2::new(depth, gy + off * 0.5)))
    } else {
        let y = ball.y - side_sign(off) * INSIDE;
        Some(Goal::with_speed(Vec2::new(depth + 0.8, y), 3.0))
    }
}

/// Run blocking by scheme. `side` is +1 for a play to the right.
pub(crate) fn assign(p: &mut Play, concept: &RunConcept, side: f32, carrier: usize) {
    let los = p.los_x();
    let hole = Vec2::new(los + 1.0, p.gaps[gap_index(concept.gap, side)]);
    // Linemen and attached tight ends, by y.
    let mut line: Vec<usize> = OFFENSE
        .filter(|&i| {
            p.roles[i].is_lineman()
                || (p.roles[i].is_tight_end()
                    && (p.players.pos[i].y - p.ball_y()).abs() < 6.0
                    && p.players.pos[i].x > los - 1.5)
        })
        .collect();
    line.sort_by(|&a, &b| p.players.pos[a].y.total_cmp(&p.players.pos[b].y));
    let ol: Vec<usize> = line
        .iter()
        .copied()
        .filter(|&i| p.roles[i].is_lineman())
        .collect();
    // Back side first in `ol_back`: the guard is second from the back end.
    let ol_back: Vec<usize> = if side > 0.0 {
        ol.clone()
    } else {
        ol.iter().rev().copied().collect()
    };
    let pullers: Vec<usize> = match concept.scheme {
        RunScheme::Power | RunScheme::Trap => vec![ol_back[1]],
        RunScheme::Counter => vec![ol_back[1], ol_back[0]],
        RunScheme::Sweep => vec![ol_back[3]],
        RunScheme::Buck => vec![ol_back[3], ol_back[1]],
        _ => Vec::new(),
    };
    let front = front(p);
    let line_end = |out: f32| {
        front
            .iter()
            .copied()
            .filter(|&d| p.players.position[d] == Position::Dl)
            .max_by(|&a, &b| (p.players.pos[a].y * out).total_cmp(&(p.players.pos[b].y * out)))
    };
    let emol = line_end(side);
    // Nearest the hole: the tackle a trap kicks out, the linebacker a lead
    // block takes on.
    let nearest = |want: &dyn Fn(usize) -> bool| {
        front.iter().copied().filter(|&d| want(d)).min_by(|&a, &b| {
            p.players.pos[a]
                .distance(hole)
                .total_cmp(&p.players.pos[b].distance(hole))
        })
    };
    let tackle = nearest(&|d| matches!(p.roles[d], Role::DtL | Role::DtR));
    let backer = nearest(&|d| p.players.position[d] == Position::Lb);
    // Who kicks out the end man: a fullback (or a second running back),
    // else a play-side tight end;
    // on counter and trap the pulling guard. A lead blocker takes the
    // linebacker; split zone's crosses back to the back-side end.
    let fullback = OFFENSE
        .clone()
        .find(|&i| matches!(p.roles[i], Role::Fb | Role::Rb2) && i != carrier);
    // On a QB run the back is a blocker: he kicks out or leads.
    let lead_back = if carrier == p.qb {
        OFFENSE.clone().find(|&i| p.roles[i] == Role::Rb)
    } else {
        None
    };
    let play_te = line
        .iter()
        .copied()
        .filter(|&i| p.roles[i].is_tight_end() && (p.players.pos[i].y - p.ball_y()) * side > 0.0)
        .max_by(|&a, &b| (p.players.pos[a].y * side).total_cmp(&(p.players.pos[b].y * side)));
    let any_te = line.iter().copied().find(|&i| p.roles[i].is_tight_end());
    let (kicker, kicked) = match concept.scheme {
        RunScheme::Power => (fullback.or(lead_back).or(play_te), emol),
        RunScheme::Counter => (Some(pullers[0]), emol),
        RunScheme::Trap => (Some(pullers[0]), tackle.or(emol)),
        RunScheme::Lead => (fullback.or(play_te), backer.or(emol)),
        RunScheme::SplitZone => (fullback.or(any_te), line_end(-side)),
        _ => (None, None),
    };
    let draw = concept.scheme == RunScheme::Draw;
    let kind = if draw {
        BlockKind::Pass
    } else {
        BlockKind::Run
    };
    let others: Vec<usize> = OFFENSE
        .filter(|&i| i != p.qb && i != carrier && !line.contains(&i))
        .collect();
    for &b in line.iter().chain(&others) {
        p.job[b] = Job::Block {
            kind: if line.contains(&b) {
                kind
            } else {
                BlockKind::Run
            },
            target: None,
            anchor: p.players.pos[b]
                + if draw {
                    Vec2::new(-1.5, 0.0)
                } else {
                    Vec2::ZERO
                },
        };
    }
    for &b in &pullers {
        p.job[b] = Job::Block {
            kind: BlockKind::Pull,
            target: None,
            anchor: hole,
        };
    }
    let mut free_front: Vec<usize> = front.clone();
    if let (Some(k), Some(e)) = (kicker, kicked) {
        if let Job::Block { target, .. } = &mut p.job[k] {
            *target = Some(e);
        }
        free_front.retain(|&d| d != e);
    }
    // Front blockers: zone steps play side, gap schemes block down, the
    // downhill schemes take the man in front.
    let step = match concept.scheme {
        RunScheme::Zone | RunScheme::SplitZone => side * 0.9,
        RunScheme::Power
        | RunScheme::Counter
        | RunScheme::Trap
        | RunScheme::Sweep
        | RunScheme::Buck => -side * 0.9,
        RunScheme::Draw | RunScheme::Duo | RunScheme::Lead => 0.0,
    };
    let blockers: Vec<usize> = line
        .iter()
        .copied()
        .filter(|&b| !pullers.contains(&b) && Some(b) != kicker)
        .collect();
    let rushers: Vec<usize> = if draw {
        free_front
            .iter()
            .copied()
            .filter(|&d| matches!(p.job[d], Job::Rush { .. }))
            .collect()
    } else {
        free_front.clone()
    };
    p.match_blocks(&blockers, &rushers, |play, (b, d)| {
        let spot = play.players.pos[b] + Vec2::new(1.0, step);
        let lb = if play.players.position[d] == Position::Dl {
            0.0
        } else {
            0.8
        };
        spot.distance(play.players.pos[d]) - play.players.pos[b].distance(play.players.pos[d]) + lb
    });
    // Receivers and extra backs stalk the secondary.
    let rest: Vec<usize> = others
        .iter()
        .copied()
        .filter(|&b| Some(b) != kicker)
        .collect();
    let secondary: Vec<usize> = DEFENSE.filter(|d| !front.contains(d)).collect();
    p.match_blocks(&rest, &secondary, |_, _| 0.0);
}

/// A pulling lineman: across behind the line to the hole, then up through
/// it, blocking the first defender who shows there.
pub(crate) fn pull_goal(p: &Play, b: usize, hole: Vec2) -> Goal {
    let me = p.players.pos[b];
    if (hole.y - me.y).abs() > 1.0 && me.x < p.los_x() + 0.5 {
        Goal::with_speed(Vec2::new(p.los_x() - 1.2, hole.y), 4.0)
    } else {
        Goal::through(Vec2::new(hole.x + 3.0, hole.y))
    }
}

/// Whom a puller takes: the nearest free defender at the point of attack.
pub(crate) fn pull_target(p: &Play, b: usize, hole: Vec2) -> Option<usize> {
    let me = p.players.pos[b];
    if (hole.y - me.y).abs() > 3.0 {
        return None;
    }
    DEFENSE
        .filter(|&d| {
            let at = p.players.pos[d];
            p.engaged[d].is_none()
                && (at.y - hole.y).abs() < 3.0
                && at.x > p.los_x() - 2.0
                && at.x < p.los_x() + 5.0
        })
        .min_by(|&a, &c| {
            p.players.pos[a]
                .distance(me)
                .total_cmp(&p.players.pos[c].distance(me))
        })
}

/// Whom a screen's lead blocker takes: the free defender nearest the man
/// he's leading (then himself) whom no other leader has, but not a rusher
/// the line let go or anyone already behind the play.
pub(crate) fn screen_target(p: &Play, b: usize) -> Option<usize> {
    let man = p.screen_man?;
    let runner = p.players.pos[man];
    // Until he has it they hold their spots, taking only who comes to them.
    let caught = p.holder == Some(man);
    let deepest = if caught {
        f32::INFINITY
    } else {
        p.los_x() + SCREEN_HOLD
    };
    let me = p.players.pos[b];
    let taken = |d: usize| {
        OFFENSE.clone().any(|o| {
            o != b
                && matches!(p.job[o], Job::Block { kind: BlockKind::Screen, target: Some(t), .. } if t == d)
        })
    };
    let cost = |d: usize| {
        let at = p.players.pos[d];
        at.distance(runner) + SCREEN_NEAR * at.distance(me)
    };
    DEFENSE
        .filter(|&d| {
            let at = p.players.pos[d];
            p.engaged[d].is_none()
                && p.past_block & (1 << d) == 0
                && !matches!(p.job[d], Job::Rush { .. })
                && at.x > runner.x.max(me.x - 1.0)
                && at.x < deepest
                && at.distance(me) < SCREEN_RANGE
                && !taken(d)
        })
        .min_by(|&a, &c| cost(a).total_cmp(&cost(c)))
}

/// A screen's lead blocker with nobody to block: to his spot until the
/// ball is caught, then up the field ahead of the runner.
pub(crate) fn screen_goal(p: &Play, b: usize, anchor: Vec2) -> Goal {
    match p.screen_man {
        Some(r) if p.holder == Some(r) => {
            let at = p.players.pos[r];
            Goal::through(Vec2::new(at.x + 6.0, (at.y + p.players.pos[b].y) / 2.0))
        }
        _ => Goal::arrive(anchor),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formation::FORMATIONS;
    use crate::personnel::Squad;
    use crate::play::PlaySetup;
    use crate::playbook::{DefenseCall, OffenseCall, OffensePlay, RUN_CONCEPTS};
    use crate::rng::Pcg32;
    use crate::units::{FIELD_WIDTH, yard_line_to_x};

    fn run_play(seed: u64, formation: &str, concept: &str, right: bool) -> Play {
        let mut rng = Pcg32::derive(seed, 11);
        let squads = [Squad::placeholder(&mut rng), Squad::placeholder(&mut rng)];
        let formation = FORMATIONS
            .iter()
            .position(|f| f.name == formation)
            .expect("known formation");
        let concept = RUN_CONCEPTS
            .iter()
            .position(|c| c.name == concept)
            .expect("known concept");
        let offense = OffenseCall {
            formation,
            play: OffensePlay::Run { concept, right },
        };
        let defense = DefenseCall::uniform(offense.formation().personnel, &mut rng);
        let setup = PlaySetup::new(
            yard_line_to_x(30.0),
            FIELD_WIDTH / 2.0,
            offense,
            defense,
            &squads[0],
            &squads[1],
        );
        Play::new(setup, rng)
    }

    #[test]
    fn gaps_run_left_to_right() {
        for f in FORMATIONS {
            let p = run_play(1, f.name, "Inside Zone", true);
            assert!(
                p.gaps.windows(2).all(|w| w[0] < w[1]),
                "{}: {:?}",
                f.name,
                p.gaps
            );
        }
    }

    #[test]
    fn every_front_defender_fits_a_gap_and_both_edges_are_contained() {
        for seed in 0..40 {
            for f in FORMATIONS {
                let p = run_play(seed, f.name, "Power", seed % 2 == 0);
                for d in DEFENSE {
                    if matches!(p.players.position[d], Position::Dl | Position::Lb) {
                        let fit = p.fit[d];
                        assert!(fit.is_some_and(|(k, _)| k < 8), "{}: {d} {fit:?}", f.name);
                    }
                }
                let contain = |gaps: [usize; 2]| {
                    p.fit
                        .iter()
                        .flatten()
                        .any(|&(k, contain)| contain && gaps.contains(&k))
                };
                assert!(
                    contain([0, 1]) && contain([6, 7]),
                    "{}: {:?}",
                    f.name,
                    p.fit
                );
            }
        }
    }

    fn pullers(p: &Play) -> Vec<Role> {
        OFFENSE
            .filter(|&o| {
                matches!(
                    p.job[o],
                    Job::Block {
                        kind: BlockKind::Pull,
                        ..
                    }
                )
            })
            .map(|o| p.roles[o])
            .collect()
    }

    #[test]
    fn power_pulls_the_back_side_guard_and_kicks_out_the_end() {
        let p = run_play(5, "I-Form Pro", "Power", true);
        assert_eq!(pullers(&p), vec![Role::Lg]);
        let fb = OFFENSE
            .clone()
            .find(|&o| p.roles[o] == Role::Fb)
            .expect("a fullback");
        let Job::Block {
            target: Some(d), ..
        } = p.job[fb]
        else {
            panic!("the fullback kicks out: {:?}", p.debug_job(fb));
        };
        assert_eq!(p.players.position[d], Position::Dl);
        // The end man on the line, on the play side.
        let emol = DEFENSE
            .filter(|&d| p.players.position[d] == Position::Dl)
            .max_by(|&a, &b| p.players.pos[a].y.total_cmp(&p.players.pos[b].y));
        assert_eq!(Some(d), emol);
    }

    #[test]
    fn counter_pulls_the_back_side_guard_and_tackle() {
        let p = run_play(5, "Singleback", "Counter", false);
        let mut pulled = pullers(&p);
        pulled.sort_by_key(|r| r.label());
        assert_eq!(pulled, vec![Role::Rg, Role::Rt]);
    }

    #[test]
    fn zone_pulls_nobody() {
        let p = run_play(5, "Gun Doubles", "Outside Zone", true);
        assert!(pullers(&p).is_empty());
    }
}
