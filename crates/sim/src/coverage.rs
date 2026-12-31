//! Playing coverage (plan §5.3): how each defender plays the assignment
//! `defense` gave him.
//!
//! - Man: a defender sees his receiver a share (`EYES_ON_HIM`) of his
//!   `mirror` seconds late (the play keeps
//!   a short memory of every offensive player's path for this) and projects
//!   that picture to the present. When the receiver breaks, the defender keeps
//!   driving the old way until he sees it, and that is where separation
//!   comes from: sharper breaks and slower mirrors make more. He starts at
//!   his alignment cushion and gives ground as the receiver eats it
//!   (`CLOSE_RATE` of every yard he runs), so an off defender backpedals at
//!   the snap and turns to run over the last `TURN` yards of it. He settles in a trail
//!   position: over the top with no deep help (Cover 0), at the hip
//!   otherwise. He plays where the receiver is going, not where he is: the
//!   spot is projected `MAN_LEAD` seconds ahead along the path he sees, so
//!   he stays in front of a vertical stem and overruns a break (separation
//!   comes at the break, not on the stem). He runs at the velocity he sees
//!   the receiver run (less what the cushion gives up), corrected toward
//!   that spot at `CATCH_UP` per second: in phase with him, a reaction time
//!   behind.
//! - Press: a defender aligned on his man jams him at the snap. Winning
//!   (odds from force) delays the release; a whiff leaves him stumbling.
//! - Zone: a defender sinks to his landmark and plays the most dangerous
//!   receiver in his area. Underneath, that's the nearest one within the
//!   zone's radius, played where he'll be `ZONE_LEAD` seconds on and
//!   `UNDERCUT` yards toward the QB: in the throwing lane in front of him. Deep, it's every receiver past `DEEP_ALERT` in his
//!   lateral band, however deep he goes (an outside deep zone's band runs
//!   to the sideline: nobody gets outside a deep half or third). He stays
//!   deeper than the deepest of them, with more cushion the faster each is
//!   running, and splits the difference across between where they'll be
//!   `DEEP_LEAD` seconds on, so two routes
//!   in his area both stay in front of him (`DEEP_SHADE` of the way from his
//!   landmark toward the middle of the threats). With no one
//!   threatening him, a deep defender bails to his landmark at a backpedal
//!   (`BAIL_STEP`), so he can still come up on a run. Every zone defender also drifts toward where the QB is
//!   looking (`EYES_*`), so looking a defender off works.
//! - Carrying a back: a zone's landmarks leave nobody for a back who runs
//!   deep up the sideline (the wheel) while a post holds the deep man. Once
//!   a back is `CARRY_DEPTH` past the line and running upfield at
//!   `CARRY_SPEED`, the nearest underneath zone defender within
//!   `CARRY_RANGE` turns and runs with him, man to man ([`carry`]).
//! - Nobody covers past the end line: every coverage spot stays
//!   `END_LINE_ROOM` inside it, and a deep defender's cushion shrinks with
//!   the room his receiver has left (`END_SQUEEZE`), so near the goal line
//!   he plays the end zone instead of standing at the back of it.

use crate::defense::Zone;
use crate::events::EventKind;
use crate::math::{Vec2, lerp, side_sign};
use crate::play::{Job, Play};
use crate::playbook::{Coverage, PassTrick};
use crate::players::{DEFENSE, Goal, OFFENSE};
use crate::units::{DT, TOTAL_LENGTH, seconds_to_ticks};

/// How far ahead (seconds, along the path he sees) a man defender plays
/// his receiver.
/// A set share, and seconds per second of his `mirror`: a sharp one sits
/// on the break instead of overrunning it.
const MAN_LEAD: (f32, f32) = (0.03, 1.15);
/// His lag seeing his man's breaks, as a share of his `mirror`: with nobody
/// else to watch he sees them sooner.
const EYES_ON_HIM: f32 = 0.45;
/// Underneath zones: how far ahead they play the receiver in the zone, and
/// how far toward the QB from there (yards), into the throwing lane.
const ZONE_LEAD: f32 = 0.5;
const UNDERCUT: f32 = 1.0;
/// Deep zones split the difference between where the threats will be this
/// far ahead (seconds).
const DEEP_LEAD: f32 = 0.5;
/// Coverage spots stay this far (yards) inside the end line.
const END_LINE_ROOM: f32 = 1.0;
/// Cushion the receiver eats per yard he runs downfield.
const CLOSE_RATE: f32 = 0.5;
/// Cushion left (yards over the trail) at which he starts turning to run.
const TURN: f32 = 4.0;
/// Share of the gap to his spot a man defender makes up per second.
/// The average player's; each has his own (`Skills::close`).
pub(crate) const CATCH_UP: f32 = 3.5;
/// Trail depth over the receiver: with no help, and with deep help.
const TRAIL_NO_HELP: f32 = 1.35;
const TRAIL_HELP: f32 = 0.6;
/// Inside leverage, yards.
const LEVERAGE: f32 = 1.0;
/// A defender this close to his man at the snap presses him.
const PRESS_RANGE: f32 = 2.5;
/// Jam odds at equal force, and how much a force edge moves them.
/// The average player's; each has his own (`Skills::jam`).
pub(crate) const JAM_BASE: f32 = 0.45;
const JAM_FORCE: f32 = 0.6;
/// A won jam delays the release by this much (seconds); a whiff stuns the
/// defender for `WHIFF`.
const JAM_DELAY: (f32, f32) = (0.25, 0.5);
const WHIFF: f32 = 0.35;
/// How far toward the QB's target an underneath or deep zone defender
/// drifts, and the range at which the look pulls him.
const EYES_UNDER: f32 = 1.8;
const EYES_DEEP: f32 = 1.0;
const EYES_RANGE: f32 = 6.0;
/// How far an underneath defender moves from his landmark toward the
/// receiver in his zone (0 = stays home, 1 = on top of him).
/// The average player's; each has his own (`Skills::squeeze`).
pub(crate) const ZONE_SQUEEZE: f32 = 0.75;
/// Deep defenders pick up receivers this far past the line of scrimmage.
const DEEP_ALERT: f32 = 6.0;
/// Depth a deep defender keeps over his receiver: a base cushion plus
/// `OVER_THE_TOP_PER_SPEED` yards for each yard/s the receiver is running
/// downfield. He never comes up past his landmark before the throw.
const OVER_THE_TOP: f32 = 3.5;
const OVER_THE_TOP_PER_SPEED: f32 = 0.2;
/// In the end zone a deep defender's cushion is at most this share of the
/// room his receiver has left before the end line.
const END_SQUEEZE: f32 = 0.5;
/// How far across a deep defender leans from his landmark toward the
/// middle of the deep threats in his band (0 = stays home, 1 = on them).
const DEEP_SHADE: f32 = 0.3;
/// A deep zone whose landmark is this far from the middle of the field is
/// an outside one: its band runs to the sideline.
const OUTSIDE_DEEP: f32 = 3.0;
/// A deep defender's goal stays this far (yards) ahead of him on his way
/// back to his landmark, so he gets there at a backpedal (about 5 yards/s).
const BAIL_STEP: f32 = 1.0;

/// When a zone defender carries a back up the field (see the module header).
const CARRY_DEPTH: f32 = 1.0;
const CARRY_SPEED: f32 = 3.0;
const CARRY_RANGE: f32 = 10.0;
/// When zones turn to man on a broken play (see [`plaster`]).
const PLASTER_AT: f32 = 3.0;
const PLASTER_RANGE: f32 = 14.0;

/// Hands a back running a wheel to an underneath zone defender, who carries him.
pub(crate) fn carry(p: &mut Play) {
    let los = p.los_x();
    for r in OFFENSE {
        let going = p.roles[r].is_back()
            && matches!(&p.job[r], Job::Route { route, .. } if route.kind.depth() > CARRY_RANGE)
            && p.players.pos[r].x > los + CARRY_DEPTH
            && p.players.vel[r].x > CARRY_SPEED;
        if !going
            || DEFENSE
                .clone()
                .any(|d| matches!(p.job[d], Job::Man { man, .. } if man == r))
        {
            continue;
        }
        let at = p.players.pos[r];
        let nearest = DEFENSE
            .filter(|&d| matches!(&p.job[d], Job::Zone(z) if !z.kind.is_deep()))
            .map(|d| (p.players.pos[d].distance(at), d))
            .filter(|(away, _)| *away < CARRY_RANGE)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, d)) = nearest {
            p.job[d] = Job::Man {
                man: r,
                cushion: (p.players.pos[d].x - at.x).max(1.0),
                snap_x: at.x,
            };
        }
    }
}

/// Once a play breaks down, zones have nothing left to protect: from
/// `PLASTER_AT` seconds in (or a beat after the passer leaves the pocket),
/// each underneath zone defender takes the nearest receiver nobody has,
/// within `PLASTER_RANGE`, and stays on him. The deep ones keep everybody
/// in front of them.
pub(crate) fn plaster(p: &mut Play) {
    let t = p.tick as f32 * DT;
    let since = p.extending_at.map_or(0.0, |at| (p.tick - at) as f32 * DT);
    if p.trick() == PassTrick::Screen {
        return;
    }
    for d in DEFENSE {
        if !matches!(&p.job[d], Job::Zone(z) if !z.kind.is_deep()) {
            continue;
        }
        // Each sees it in his own time.
        let see = p.players.skills[d].diagnose;
        if t < PLASTER_AT + see && (p.extending_at.is_none() || since < see) {
            continue;
        }
        let me = p.players.pos[d];
        let open = OFFENSE
            .filter(|&r| {
                matches!(p.job[r], Job::Route { .. })
                    && !DEFENSE
                        .clone()
                        .any(|o| matches!(p.job[o], Job::Man { man, .. } if man == r))
            })
            .map(|r| (p.players.pos[r].distance(me), r))
            .filter(|(away, _)| *away < PLASTER_RANGE)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, r)) = open {
            p.job[d] = Job::Man {
                man: r,
                cushion: 0.0,
                snap_x: p.players.pos[r].x,
            };
        }
    }
}

pub(crate) fn man_goal(p: &Play, d: usize, man: usize, cushion: f32, snap_x: f32) -> Goal {
    let lag = p.players.skills[d].mirror * EYES_ON_HIM;
    let (rp, rv) = p.lagged(man, lag);
    // Where he thinks the receiver is now, from what he saw `lag` ago.
    let seen = rp + rv * lag;
    let trail = if p.setup.defense.coverage == Coverage::Cover0 {
        TRAIL_NO_HELP
    } else {
        TRAIL_HELP
    };
    let inside = side_sign(p.ball_y() - seen.y);
    // Every yard he runs downfield eats `CLOSE_RATE` of the cushion, so
    // until it's gone the defender gives ground at the rest of his speed.
    let ran = (seen.x - snap_x).max(0.0);
    let left = cushion - CLOSE_RATE * ran;
    let cushion_now = left.max(trail);
    let ahead = seen + rv * (MAN_LEAD.0 + MAN_LEAD.1 * p.players.skills[d].mirror);
    let mut spot = ahead + Vec2::new(cushion_now, inside * LEVERAGE);
    let end = TOTAL_LENGTH - END_LINE_ROOM;
    let at_end = spot.x >= end;
    spot.x = spot.x.min(end);
    // He opens up and runs over the last `TURN` yards of cushion, so he's
    // at the receiver's speed by the time it's gone.
    let turning = ((left - trail) / TURN).clamp(0.0, 1.0);
    let eaten = rv.x.max(0.0) * CLOSE_RATE * turning;
    let me = p.players.pos[d];
    let ph = &p.players.phys[d];
    let close = p.players.skills[d].close;
    let mut v = rv - Vec2::new(eaten, 0.0) + (spot - me) * close;
    if at_end {
        v.x = v.x.min((end - me.x) * close);
    }
    Goal::velocity(me, v.clamp_length(ph.speed), ph.cut)
}

pub(crate) fn zone_goal(p: &Play, d: usize, z: &Zone) -> Goal {
    let deep = z.kind.is_deep();
    // A deep defender bails toward his landmark at a backpedal while he
    // reads the play, rather than sprinting there at the snap.
    let me = p.players.pos[d];
    let landmark = if deep {
        Vec2::new(z.spot.x.min(me.x.max(p.los_x()) + BAIL_STEP), z.spot.y)
    } else {
        z.spot
    };
    // Which way is the sideline from an outside deep zone (0: a middle one).
    let mid = crate::units::FIELD_WIDTH / 2.0;
    let outward = if (z.spot.y - mid).abs() > OUTSIDE_DEEP {
        side_sign(z.spot.y - mid)
    } else {
        0.0
    };
    let in_area = |r: usize| {
        let rp = p.players.pos[r];
        if deep {
            let across = rp.y - z.spot.y;
            (across.abs() < z.radius || across * outward > 0.0) && rp.x > p.los_x() + DEEP_ALERT
        } else {
            rp.distance(z.spot) < z.radius
        }
    };
    let threats = OFFENSE
        .filter(|&r| p.roles[r].is_eligible() && !matches!(p.job[r], Job::Block { .. }))
        .filter(|&r| in_area(r));
    let (mut spot, speed) = if deep {
        // Deeper than the deepest, between them all across.
        let mut over = f32::NEG_INFINITY;
        let (mut lo, mut hi, mut speed) = (f32::INFINITY, f32::NEG_INFINITY, 0.0f32);
        for r in threats {
            let (rp, rv) = (p.players.pos[r], p.players.vel[r]);
            // He can only go so deep: the cushion shrinks to `END_SQUEEZE`
            // of the room the receiver has left before the end line.
            let room = (TOTAL_LENGTH - END_LINE_ROOM - rp.x).max(0.0);
            let cushion =
                (OVER_THE_TOP + OVER_THE_TOP_PER_SPEED * rv.x.max(0.0)).min(END_SQUEEZE * room);
            over = over.max(rp.x + cushion);
            let y = rp.y + rv.y * DEEP_LEAD;
            lo = lo.min(y);
            hi = hi.max(y);
            speed = speed.max(rv.length());
        }
        if over.is_finite() {
            let across = lerp(z.spot.y, (lo + hi) / 2.0, DEEP_SHADE);
            (Vec2::new(over.max(landmark.x), across), speed)
        } else {
            (landmark, 0.0)
        }
    } else {
        let nearest = threats.min_by(|&a, &b| {
            let key = |r: usize| p.players.pos[r].distance(z.spot);
            key(a).total_cmp(&key(b))
        });
        match nearest {
            None => (landmark, 0.0),
            Some(r) => {
                let (rp, rv) = (p.players.pos[r], p.players.vel[r]);
                let squeeze = p.players.skills[d].squeeze;
                let ahead = rp + rv * ZONE_LEAD;
                let qb = p.players.pos[p.qb];
                let lane = ahead + (qb - ahead).normalized_or_zero() * UNDERCUT;
                (z.spot.lerp(lane, squeeze), rv.length() * 0.9)
            }
        }
    };
    if let Some(e) = p.eyes {
        let look = p.players.pos[e];
        if look.distance(z.spot) < z.radius + EYES_RANGE {
            let drift = if deep { EYES_DEEP } else { EYES_UNDER } * p.players.skills[d].eyes;
            let to = look - spot;
            spot += to.normalized_or_zero() * drift.min(to.length() * 0.3);
        }
    }
    if !deep {
        let off = spot - z.spot;
        let limit = z.radius * 0.9;
        if off.length() > limit {
            spot = z.spot + off.normalized_or_zero() * limit;
        }
    }
    spot.x = spot.x.min(TOTAL_LENGTH - END_LINE_ROOM);
    if speed > 0.0 {
        Goal::with_speed(spot, speed)
    } else {
        Goal::arrive(spot)
    }
}

/// Jams at the snap: every man defender aligned on a receiver (not a back)
/// gets his hands on him.
pub(crate) fn press(p: &mut Play) {
    for d in DEFENSE {
        let Job::Man { man, .. } = p.job[d] else {
            continue;
        };
        if p.roles[man].is_back()
            || !matches!(p.job[man], Job::Route { .. })
            || p.players.pos[d].distance(p.players.pos[man]) > PRESS_RANGE
        {
            continue;
        }
        let (fd, fr) = (p.players.phys[d].force(), p.players.phys[man].force());
        let (jam, release) = (p.players.skills[d].jam, p.players.skills[man].release);
        let odds = (jam + JAM_FORCE * (fd - fr) / (fd + fr) - release).clamp(0.15, 0.8);
        let won = p.rng.chance(odds);
        if won {
            let delay = seconds_to_ticks(p.rng.range(JAM_DELAY.0, JAM_DELAY.1));
            if let Job::Route { start, .. } = &mut p.job[man] {
                *start += delay;
            }
        } else {
            p.stun_until[d] = p.tick + seconds_to_ticks(WHIFF);
        }
        p.event(EventKind::Jam {
            defender: d as u8,
            receiver: man as u8,
            won,
        });
    }
}
