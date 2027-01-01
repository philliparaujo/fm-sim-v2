//! The quarterback on a pass play (plan §5.3, §5.4): his drop, his feel for
//! the pocket, and his read.
//!
//! - Pocket: once his drop is done he climbs a step (`CLIMB`) if the middle
//!   is holding. He measures pressure as the time the quickest defender
//!   needs to get to him: a blocked defender counts `ENGAGED_DELAY` slower,
//!   less the more he's beating his block (`WIN_READ`), a stumbling one
//!   `STUN_DELAY`. When that gets short (his `feel`, from POCKET PRESENCE)
//!   he tries spots around him (step up, slide, drift, or escape wide, out
//!   to `MOVES`), each judged by the rush there and halfway there, and
//!   moves to the safest. All the while he slides away from rushers closing
//!   on him ([`drift`]): those within `DRIFT_RANGE`, a blocked one at
//!   `DRIFT_BLOCKED` of the weight and one beating his block at
//!   `DRIFT_WINNING`, by up to `DRIFT_STEP` a decision. Range and step
//!   scale with his feel, so a passer with presence moves earlier and
//!   farther, and the pocket moves as it collapses. He gives ground
//!   sideways, not back: a push straight back moves him `DRIFT_BACK` as
//!   far, spots past `SET_DEEP` cost `DEEP_COST` a yard, and he never goes
//!   past `DEEPEST`.
//! - Spots cost `MOVE_COST` a yard: he doesn't wander for pressure that
//!   isn't real.
//! - Leaving the pocket: he prefers the tackle box (`OUTSIDE_BOX` per yard
//!   outside it, less for an improviser: IMPROVISATION, his `extend`), but
//!   once the rush is close (`ESCAPE_AT` of his feel) the box no longer
//!   holds him and ground is cheap (`ESCAPE_COST` a yard), so he escapes
//!   where it's open. Outside it he's extending the play: `extend` more
//!   seconds before he must get rid of it, rolling on toward the sideline
//!   (`ROLL_STEP`, no closer than `ROLL_SIDELINE`), throwing on the move,
//!   looking at every receiver in front of him, and his receivers run the
//!   scramble drill ([`scramble_drill`]). While he's still in the pocket
//!   after a few seconds (`WORK_AT`), receivers whose routes are run don't
//!   stand and wait: they work to open grass ([`work_open`]).
//! - Read: he works the concept's progression in order. He gets to each
//!   receiver when that route is designed to come open (a beat early, to
//!   throw with anticipation). For the receiver he's on, he asks the
//!   trajectory solver for the best throw, and lets it go if the throw is
//!   open enough. The bar starts high and drops the longer he holds the ball,
//!   and drops further when he's about to be hit. A long throw misses by
//!   more, so it needs more room: the bar rises past `DEEP_FROM`, slowly
//!   and then fast (`DEEP_NEED`, `DEEP_CURVE`), so a deep post is on and a
//!   50-yard bomb needs him wide open. He trusts a good route runner into a tighter window:
//!   the bar moves `TRUST` yards per unit of the receiver's `route` skill
//!   away from 0.5 (so a back, a poor route runner, needs more room). A
//!   receiver who is clearly covered gets a quick glance (`GLANCE`); others
//!   get `READ_TIME`. His processing (`read_time`) bends both, the glance
//!   most (`GLANCE_PROCESS`, `READ_PROCESS`): a quick one is off a covered
//!   man and on to the open one sooner.
//! - The shot: a route straight up the field (`RouteKind::is_shot`) gets a
//!   look as it comes open (`SHOT_LOOK`) wherever he is in his reads, unless
//!   he's under fire; he throws it if it clears the same bar.
//! - Down and distance: past his first read (the play's design), a throw
//!   that would be caught short of the line to gain counts `STICKS` yards
//!   less open per yard short (up to `STICKS_SHORT` yards), times
//!   `STICKS_DOWN` for the down: a little on 1st, fully on 3rd and 4th. So
//!   on 3rd and 8 he'd rather fit one in at the sticks than dump it to a
//!   wide-open back at 2 yards. Screens are exempt.
//! - Backs wait: on a pass that isn't a screen, he won't throw to a back
//!   (RB or FB) in his normal reads until he's held the ball `BACK_WAIT`
//!   seconds: the checkdown is for when the routes downfield are covered.
//!   Under pressure, hot, or when it's time to get rid of it, the back is
//!   fair game; until then a glance at him moves the read on.
//! - Hot: if a rusher comes free early, he goes straight to his quickest
//!   route and takes what's there.
//! - When he's late, he throws the best of all his reads (down and
//!   distance counted). About to be hit (the rush his throwing motion plus
//!   `PANIC` away), he throws the best of those in front of where he's
//!   looking (`PANIC_VIEW_COS`): no time to turn and find the checkdown.
//!   If nothing is catchable and he's out of the box, he throws it away
//!   (`THROW_AWAY` of the margin), still a beat before the hit; inside it
//!   that would be grounding, so he holds on and tries to escape. A throw
//!   all but out when he's wrapped up still comes out (`duel::DELIVER`).
//! - Nerves (COMPOSURE): under fire, a jumpier passer forces the ball into
//!   tighter windows (`NERVES_FORCE` yards lower a bar per unit of
//!   `nerves` over 1) and, about to be hit, sees less of the field
//!   (`NERVES_VIEW` on the view cosine); a composed one the reverse.
//! - Throwing takes `THROW_MOTION` from deciding to release. He re-aims at
//!   release, but he's committed, and a rusher who wraps him up before then
//!   sacks him.
//! - He feels pressure he can see. A defender coming from behind his line of
//!   sight (blind side) registers `BLIND` seconds late.
//! - Where he looks (`Play::eyes`) is visible to zone defenders.
//! - A rusher who gets to him in the pocket can still be slipped: his feel
//!   counts in the duel (`duel::SLIP`).
//! - Scramble: once he's reading, if a lane gives him clear ground to
//!   `SCRAMBLE_GAIN` past the line, he may take off when he feels pressure or, with
//!   his first reads covered (`LOOK_FIRST` seconds in), of his own accord
//!   (`UNFORCED` as likely). The odds per decision are `SCRAMBLE_BASE` plus
//!   `SCRAMBLE_LEGS` × how much of a runner he is (`calling::runner`).
//!   Mostly he tucks it and runs (`TUCK`); otherwise he runs still looking
//!   to throw (to anyone open enough) until he nears the line.
//! - A back throwing the halfback pass rolls out instead of working a
//!   pocket, throws to whoever is open, scrambles like a runner
//!   (`TRICK_SCRAMBLE`), and runs it if nothing is there within `TRICK_LOOK`.

use crate::agents;
use crate::calling;
use crate::events::EventKind;
use crate::math::{Vec2, exp};
use crate::passing::{self, ThrowPlan};
use crate::play::{GOAL_OFFENSE, Job, Play};
use crate::playbook::{OffensePlay, PASS_CONCEPTS, PassTrick, RouteKind};
use crate::players::{DEFENSE, OFFENSE};
use crate::units::{DECISION_INTERVAL, DT, FIELD_WIDTH, seconds_to_ticks};

/// Seconds to hit at which the QB starts moving in the pocket.
/// The average player's; each has his own (`Skills::feel`).
pub(crate) const FEEL: f32 = 1.6;
/// Pocket spots he considers, relative to where he stands.
const MOVES: [(f32, f32); 20] = [
    (1.5, 0.0),
    (1.0, 1.5),
    (1.0, -1.5),
    (0.0, 2.0),
    (0.0, -2.0),
    (-0.8, 0.0),
    (-0.6, 1.8),
    (-0.6, -1.8),
    (0.0, 4.0),
    (0.0, -4.0),
    (0.0, 5.5),
    (0.0, -5.5),
    (1.0, 3.5),
    (1.0, -3.5),
    // Escaping wide.
    (0.0, 7.0),
    (0.0, -7.0),
    (0.5, 8.5),
    (0.5, -8.5),
    (1.0, 6.0),
    (1.0, -6.0),
];
/// The step up he takes after his drop (yards), this long after he sets.
const CLIMB: f32 = 1.0;
const CLIMB_AT: f32 = 0.4;
/// Cost per yard outside the tackle box (for an average improviser; less
/// for a better one), until the rush is within `ESCAPE_AT` of his feel.
const OUTSIDE_BOX: f32 = 0.3;
const ESCAPE_AT: f32 = 0.5;
/// Pocket feel, for an average feel (scaled by his): rushers within
/// `DRIFT_RANGE` push him away, blocked ones at `DRIFT_BLOCKED` of the
/// weight, ones beating their block at `DRIFT_WINNING`, by up to
/// `DRIFT_STEP` yards a decision.
const DRIFT_RANGE: f32 = 6.0;
const DRIFT_BLOCKED: f32 = 0.2;
const DRIFT_WINNING: f32 = 0.6;
const DRIFT_STEP: f32 = 0.35;
/// Extra seconds he holds the ball once he's escaped the box.
/// The average player's; each has his own (`Skills::extend`).
pub(crate) const EXTEND: f32 = 2.5;
/// Extending, he rolls on this far a decision toward the sideline, and
/// stops this far from it (and climbs, `ROLL_DEPTH`).
const ROLL_STEP: f32 = 0.3;
const ROLL_SIDELINE: f32 = 7.0;
/// Scramble drill: a receiver who has settled within `DRILL_SETTLED` of
/// his route's end works `DRILL_SLIDE` toward the passer's side, at a depth
/// between `DRILL_SHORT` and `DRILL_DEEP` past the line (short ones go up,
/// deep ones come back).
const DRILL_SETTLED: f32 = 1.5;
const DRILL_SLIDE: f32 = 7.0;
const DRILL_SHORT: f32 = 6.0;
const DRILL_DEEP: f32 = 16.0;
/// Working open: from `WORK_AT` seconds after the snap, and `WORK_WAIT`
/// after his route was to come open, a receiver who has settled moves
/// `WORK_STEP` yards to the spot nearby with the most room, if it beats
/// where he is by `WORK_GAIN` yards (less for a better route runner). Room
/// is the distance to the nearest defender (a teammate counts double), as
/// far as `WORK_ROOM`; he looks again every `WORK_AGAIN` seconds.
const WORK_AT: f32 = 2.6;
const WORK_WAIT: f32 = 0.4;
const WORK_STEP: f32 = 5.0;
const WORK_GAIN: f32 = 1.0;
const WORK_ROOM: f32 = 9.0;
const WORK_AGAIN: f32 = 0.7;
/// Score cost per yard moved (escaping, less), and how much better a spot
/// must be to move.
const MOVE_COST: f32 = 0.08;
const ESCAPE_COST: f32 = 0.03;
const MOVE_GAIN: f32 = 0.05;
/// Escaping, what a spot his way is worth to him (seconds of the rush, at a
/// full lean, `Skills::escape`): one outside the box if he likes the edge,
/// a step up the middle if he'd rather climb. It also bends what leaving
/// the box costs, by `ESCAPE_BOX`.
const ESCAPE_STYLE: f32 = 0.18;
const ESCAPE_BOX: f32 = 0.5;
/// Tackle box half-width, and the depth band he stays in (yards behind the
/// line): past `SET_DEEP` each yard costs `DEEP_COST`, and he never goes
/// past `DEEPEST`. He escapes sideways, not back.
const BOX: f32 = 4.5;
const SHALLOWEST: f32 = 3.5;
const SET_DEEP: f32 = 8.0;
const DEEP_COST: f32 = 0.3;
const DEEPEST: f32 = 9.5;
/// He slides away from rushers mostly sideways: a push straight back moves
/// him `DRIFT_BACK` as far.
const DRIFT_BACK: f32 = 0.3;
/// Extending, he works back up toward `ROLL_DEPTH` behind the line,
/// `ROLL_CLIMB` a decision.
const ROLL_DEPTH: f32 = 6.0;
const ROLL_CLIMB: f32 = 0.1;
/// Blocked and stumbling defenders count this much slower to get to him;
/// a blocked one beating his block (contest edge 0–1) up to `WIN_READ` of
/// the delay less.
const ENGAGED_DELAY: f32 = 0.8;
const WIN_READ: f32 = 0.5;
const STUN_DELAY: f32 = 0.4;
const TACKLE_REACH: f32 = 1.0;
/// A defender more than this far behind the QB's line of sight (cosine of
/// the angle off where he's looking) is on his blind side, felt `BLIND` late.
const BLIND_COS: f32 = 0.0;
/// The average player's; each has his own (`Skills::blind`).
pub(crate) const BLIND: f32 = 0.6;
/// Seconds from deciding to throw to the ball leaving his hand.
/// The average player's; each has his own (`Skills::throw_motion`).
pub(crate) const THROW_MOTION: f32 = 0.25;

/// He gets to a receiver this long before the route's designed open time.
/// The average player's; each has his own (`Skills::anticipate`).
pub(crate) const ANTICIPATE: f32 = 0.2;
/// Time on one read, or less if the receiver is clearly covered.
/// The average player's; each has his own (`Skills::read_time`).
pub(crate) const READ_TIME: f32 = 0.5;
const GLANCE: f32 = 0.2;
/// How his read time (processing) bends each: the glance and the read take
/// e^(this × how far his read time is from average) as long.
const GLANCE_PROCESS: f32 = 5.0;
const READ_PROCESS: f32 = 2.0;
const COVERED: f32 = -1.0;
/// The QB leads a receiver along the path he'll really run (speeding up,
/// braking for breaks), sampled this often and this far ahead.
const LEAD_STEP: f32 = 0.1;
const LEAD_STEPS: usize = 40;
/// How open a throw must be (yards a defender's hands stay from the ball):
/// high at first, lowering as he holds it; lower still when hot or about to
/// be hit; whatever is catchable when it's time to get rid of it.
/// The average player's; each has his own (`Skills::open_bar`).
pub(crate) const OPEN_EARLY: f32 = 2.2;
const OPEN_DECAY: f32 = 0.4;
const OPEN_LATE: f32 = 0.2;
const OPEN_PRESSURED: f32 = 0.05;
const OPEN_DESPERATE: f32 = 0.7;
/// A throw longer than `DEEP_FROM` yards needs more room: `DEEP_NEED` ×
/// the square of the extra yards ÷ `DEEP_CURVE`.
const DEEP_FROM: f32 = 28.0;
const DEEP_CURVE: f32 = 12.0;
/// A route up the field (`RouteKind::is_shot`) gets a look for this long as
/// it comes open, whatever his read.
const SHOT_LOOK: f32 = 0.35;
/// The average player's; each has his own (`Skills::deep_need`).
pub(crate) const DEEP_NEED: f32 = 0.065;
/// How much tighter a window (yards) he throws into per unit of the
/// receiver's `route` skill above 0.5, and how much more room he wants
/// below it.
const TRUST: f32 = 0.6;
/// Down and distance (see the module header).
const STICKS: f32 = 0.15;
const STICKS_SHORT: f32 = 8.0;
const STICKS_DOWN: [f32; 4] = [0.4, 0.6, 1.0, 1.0];
/// Seconds to hit that count as pressured.
const UNDER_FIRE: f32 = 0.8;
/// About to be hit: the rush this many seconds more than his throwing
/// motion away. He throws it away at `THROW_AWAY` of the margin.
const PANIC: f32 = 0.03;
const THROW_AWAY: f32 = 0.5;
/// Holding it this long past `LATE` with nobody open, he throws it away.
const THROW_AWAY_LATE: f32 = 0.6;
/// About to be hit he has no time to turn his head: he only throws to
/// receivers within this angle (cosine) of where he's looking, so 0 is
/// anyone in front of his shoulders.
const PANIC_VIEW_COS: f32 = 0.0;
/// Per unit of `nerves` over 1: how much lower his bar under fire, and how
/// much narrower his view about to be hit.
pub(crate) const NERVES_FORCE: f32 = 0.5;
pub(crate) const NERVES_VIEW: f32 = 0.6;
/// He checks for a free rusher at this time, and gets the ball out by `LATE`.
const HOT_CHECK: f32 = 0.5;
/// The average player's; each has his own (`Skills::late`).
pub(crate) const LATE: f32 = 4.0;
/// Seconds into his reads before he'll check it down to a back (see the
/// module header).
const BACK_WAIT: f32 = 0.4;
/// A scramble lane must be clear to this far past the line (yards, before
/// anyone can get to him).
const SCRAMBLE_GAIN: f32 = 3.5;
/// The odds he takes off per decision (ten a second) with a lane open and
/// the rush on him, and how much a pure runner's go up.
const SCRAMBLE_BASE: f32 = 0.125;
const SCRAMBLE_LEGS: f32 = 0.5;
/// The odds without the rush on him, as a share of those, and the seconds
/// into his reads before he'll think of it.
const UNFORCED: f32 = 0.35;
const LOOK_FIRST: f32 = 0.8;
/// How often he tucks it once he takes off, rather than look to throw.
const TUCK: f32 = 0.8;
/// A back throwing the halfback pass takes off with these odds.
const TRICK_SCRAMBLE: f32 = 0.08;
/// How long a back throwing the halfback pass looks before he runs it.
const TRICK_LOOK: f32 = 0.8;
/// A scrambler stops looking to throw this close to the line.
const SCRAMBLE_LAST_LOOK: f32 = 1.0;

pub(crate) fn think(p: &mut Play) {
    let OffensePlay::Pass { concept } = p.setup.offense.play else {
        return;
    };
    if p.windup.is_some() {
        return;
    }
    let concept = &PASS_CONCEPTS[concept];
    let t = p.tick as f32 * DT;
    let me = p.players.pos[p.qb];
    let sk = p.players.skills[p.qb];
    let hit = time_to_hit(p, me);
    let pressed = hit < UNDER_FIRE;
    let covered = !p.trick_passer && t >= concept.read_at + LOOK_FIRST;
    if !p.scramble && t >= concept.read_at && (pressed || covered) {
        let odds = if p.trick_passer {
            // He's a runner first.
            TRICK_SCRAMBLE
        } else {
            let legs = calling::runner(&p.setup.profiles[p.qb]);
            (SCRAMBLE_BASE + SCRAMBLE_LEGS * legs) * if pressed { 1.0 } else { UNFORCED }
        };
        if p.rng.chance(odds) && me.x + agents::lane(p, p.qb).1 >= p.los_x() + SCRAMBLE_GAIN {
            p.scramble = true;
            if !p.trick_passer && p.rng.chance(TUCK) {
                p.tuck();
            }
            p.event(EventKind::Scramble { passer: p.qb as u8 });
        }
    }
    // Nothing there for the halfback: he runs it.
    if p.trick_passer && !p.scramble && (p.tick - p.trick_from) as f32 * DT > TRICK_LOOK {
        p.scramble = true;
        p.event(EventKind::Scramble { passer: p.qb as u8 });
    }
    if p.scramble && (p.tucked || me.x > p.los_x() - SCRAMBLE_LAST_LOOK) {
        return;
    }
    if !p.scramble && !p.trick_passer && !p.climbed && t >= concept.read_at + CLIMB_AT {
        // Step up, unless the middle is closing.
        p.climbed = true;
        let up = p.pocket + Vec2::new(CLIMB, 0.0);
        if time_to_hit(p, up) >= hit {
            p.pocket = up;
        }
    }
    if !p.scramble && !p.trick_passer && t >= concept.read_at * 0.8 {
        drift(p, me);
        if hit < sk.feel {
            move_in_pocket(p, me, hit);
        }
        if !p.extending && (me.y - p.ball_y()).abs() > BOX {
            p.extending = true;
            p.extending_at = Some(p.tick);
        }
        if p.extending {
            roll(p, me);
            scramble_drill(p, me);
        } else if t >= WORK_AT {
            work_open(p, t);
        }
    }
    let late = if p.extending {
        sk.late + sk.extend
    } else {
        sk.late
    };
    if p.progression.is_empty() {
        if t > concept.read_at + 2.0 {
            p.start_throw(None);
        }
        return;
    }
    if t < concept.read_at {
        p.eyes = Some(p.progression[p.read_index]);
        return;
    }

    if !p.hot && t >= HOT_CHECK && free_rusher(p, me) {
        p.hot = true;
        let quickest = (0..p.progression.len())
            .min_by(|&a, &b| open_at(p, p.progression[a]).total_cmp(&open_at(p, p.progression[b])));
        if let Some(k) = quickest {
            p.read_index = k;
            p.read_since = p.tick;
        }
    }

    let held = t - concept.read_at;
    let mut need = (sk.open_bar - OPEN_DECAY * held).max(OPEN_LATE);
    if p.hot {
        need = need.min(OPEN_LATE);
    }
    if hit < UNDER_FIRE {
        need = need.min(OPEN_PRESSURED - NERVES_FORCE * (sk.nerves - 1.0));
    }
    if p.scramble {
        need = need.max(OPEN_LATE);
    }

    let r = p.progression[p.read_index];
    p.eyes = Some(r);
    let screen = concept.trick == PassTrick::Screen;
    // A back is the checkdown: not yet, unless the rush says so.
    let back_waits =
        p.roles[r].is_back() && !screen && !p.hot && hit >= UNDER_FIRE && held < BACK_WAIT;
    // A trick passer throws to whoever is open now: the fake was the timing.
    // Extending, he throws to whoever is open in front of him.
    if p.extending && !p.scramble && hit >= UNDER_FIRE {
        let ahead = (p.pocket - me).normalized_or_zero() + Vec2::new(1.0, 0.0);
        let best = p
            .progression
            .clone()
            .into_iter()
            .filter(|&o| (p.players.pos[o] - me).normalized_or_zero().dot(ahead) >= 0.0)
            .filter_map(|o| plan_for(p, o))
            .map(|plan| {
                let room = plan.open + trust(p, plan.target)
                    - sticks(p, &plan)
                    - deep(&plan, sk.deep_need);
                (room, plan.target)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((room, target)) = best {
            p.eyes = Some(target);
            if room >= need {
                p.start_throw(Some(target));
                return;
            }
        }
    }
    // The shot: a deep route just coming open gets a look whatever his read.
    if !screen && !p.trick_passer && !p.scramble && !p.hot && hit >= UNDER_FIRE {
        let shot = OFFENSE
            .filter(|&o| match &p.job[o] {
                Job::Route { route, .. } => {
                    let since = t + sk.anticipate - route.kind.open_at();
                    route.kind.is_shot() && (0.0..SHOT_LOOK).contains(&since)
                }
                _ => false,
            })
            .filter_map(|o| plan_for(p, o))
            .map(|plan| {
                let room = plan.open + trust(p, plan.target) - deep(&plan, sk.deep_need);
                (room, plan.target)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((room, target)) = shot
            && room >= need
        {
            p.eyes = Some(target);
            p.start_throw(Some(target));
            return;
        }
    }
    if t >= open_at(p, r) - sk.anticipate || p.trick_passer {
        let plan = if back_waits { None } else { plan_for(p, r) };
        if let Some(plan) = plan
            && plan.open + trust(p, r)
                - if screen || r == p.progression[0] {
                    0.0
                } else {
                    sticks(p, &plan)
                }
                >= need + deep(&plan, sk.deep_need)
        {
            p.start_throw(Some(plan.target));
            return;
        }
        let on = (p.tick - p.read_since) as f32 * DT;
        let covered = plan.is_none_or(|pl| pl.open < COVERED);
        // A quick processor gets off a covered man much faster, and off one
        // who might still come open a little faster.
        let slow = sk.read_time / READ_TIME - 1.0;
        let spent = if covered {
            GLANCE * exp(GLANCE_PROCESS * slow)
        } else {
            READ_TIME * exp(READ_PROCESS * slow)
        };
        if on >= spent - 1e-4 {
            p.read_index = (p.read_index + 1) % p.progression.len();
            // He moved on between decisions: the next read has the rest.
            p.read_since = (p.read_since + (spent / DT) as u32)
                .clamp(p.tick - (DECISION_INTERVAL - 1), p.tick);
        }
    }

    let margin = sk.throw_motion + PANIC;
    if hit < margin || t > late {
        let deep = |plan: &ThrowPlan| {
            deep(plan, sk.deep_need) - trust(p, plan.target)
                + if screen { 0.0 } else { sticks(p, plan) }
        };
        let looking = (p.players.pos[p.eyes.unwrap_or(r)] - me).normalized_or_zero();
        let view = PANIC_VIEW_COS + NERVES_VIEW * (sk.nerves - 1.0);
        // A back throwing the halfback pass is rolling out facing the field.
        let in_view = |o: usize| {
            t > late
                || p.trick_passer
                || o == r
                || (p.players.pos[o] - me).normalized_or_zero().dot(looking) >= view
        };
        let best = p
            .progression
            .clone()
            .into_iter()
            .filter(|&o| in_view(o))
            .filter_map(|r| plan_for(p, r))
            .max_by(|a, b| (a.open - deep(a)).total_cmp(&(b.open - deep(b))));
        match best {
            Some(plan) if plan.open >= OPEN_DESPERATE => p.start_throw(Some(plan.target)),
            // Inside the box with nobody near, that's grounding: he holds on.
            // (Not on a screen: he throws it at the back's feet.)
            _ if (hit < sk.throw_motion + THROW_AWAY * PANIC && (p.extending || screen))
                || t > late + THROW_AWAY_LATE =>
            {
                p.start_throw(None)
            }
            _ => {}
        }
    }
}

/// How much tighter a window he'll throw `r` (see `TRUST`).
fn trust(p: &Play, r: usize) -> f32 {
    TRUST * (p.players.skills[r].route - 0.5)
}

/// How much less open a throw counts for landing short of the line to
/// gain (see `STICKS`).
fn sticks(p: &Play, plan: &ThrowPlan) -> f32 {
    let gained = plan.catch.x - p.los_x();
    let short = (p.setup.to_go - gained).clamp(0.0, STICKS_SHORT);
    let down = usize::from(p.setup.down.clamp(1, 4) - 1);
    STICKS * short * STICKS_DOWN[down]
}

/// The extra room a throw needs for its length (`DEEP_FROM`), for a passer
/// whose `deep_need` is `per_yard`.
fn deep(plan: &ThrowPlan, per_yard: f32) -> f32 {
    let over = (plan.from.xy().distance(plan.catch.xy()) - DEEP_FROM).max(0.0);
    per_yard * over * over / DEEP_CURVE
}

/// The best throw to receiver `r` right now, if he's running a route.
pub(crate) fn plan_for(p: &Play, r: usize) -> Option<ThrowPlan> {
    let Job::Route { route, next, start } = &p.job[r] else {
        return None;
    };
    let rp = p.players.pos[r];
    let ph = p.players.phys[r];
    let wait = start.saturating_sub(p.tick) as f32 * DT;
    let path = route.timeline(
        *next,
        rp,
        p.players.vel[r],
        &ph,
        p.players.skills[r].route,
        wait,
        LEAD_STEP,
        LEAD_STEPS,
    );
    let lead = |s: f32| {
        let x = s / LEAD_STEP;
        let k = (x as usize).min(LEAD_STEPS - 2);
        path[k].lerp(path[k + 1], (x - k as f32).min(1.0))
    };
    passing::solve(&p.players, &p.engaged, p.qb, r, DEFENSE, lead)
}

fn open_at(p: &Play, r: usize) -> f32 {
    match &p.job[r] {
        Job::Route { route, .. } => route.kind.open_at(),
        _ => f32::INFINITY,
    }
}

/// Seconds until the quickest defender could get to `spot`, as the QB
/// feels it (blind-side rushers late).
pub(crate) fn time_to_hit(p: &Play, spot: Vec2) -> f32 {
    let me = p.players.pos[p.qb];
    let facing = p.eyes.map_or(Vec2::new(1.0, 0.0), |r| {
        (p.players.pos[r] - me).normalized_or_zero()
    });
    DEFENSE
        .map(|d| {
            let dp = p.players.pos[d];
            let mut t = (dp.distance(spot) - TACKLE_REACH).max(0.0) / p.players.phys[d].speed;
            if p.engaged[d].is_some() {
                let winning = p.contest[d].map_or(0.0, |c| c.edge.clamp(0.0, 1.0));
                t += ENGAGED_DELAY * (1.0 - WIN_READ * winning);
            }
            if p.tick < p.stun_until[d] {
                t += STUN_DELAY;
            }
            if (dp - me).normalized_or_zero().dot(facing) < BLIND_COS {
                t += p.players.skills[p.qb].blind;
            }
            t
        })
        .fold(f32::INFINITY, f32::min)
}

fn move_in_pocket(p: &mut Play, me: Vec2, hit: f32) {
    let (los, ball_y) = (p.los_x(), p.ball_y());
    let sk = p.players.skills[p.qb];
    // Escaping, the box no longer holds him, and ground is cheap.
    let (wide, cost) = if hit < ESCAPE_AT * sk.feel || p.extending {
        (0.0, ESCAPE_COST)
    } else {
        (
            OUTSIDE_BOX * EXTEND / sk.extend.max(0.5) * (1.0 - ESCAPE_BOX * sk.escape),
            MOVE_COST,
        )
    };
    let penalty = |c: Vec2| {
        ((c.y - ball_y).abs() - BOX).max(0.0) * wide
            + (c.x - (los - SHALLOWEST)).max(0.0) * 0.6
            + ((los - SET_DEEP) - c.x).max(0.0) * DEEP_COST
    };
    let leaving = hit < ESCAPE_AT * sk.feel || p.extending;
    let likes = |c: Vec2| {
        let out = (c.y - ball_y).abs() - BOX;
        let way = if out > 0.0 {
            out.min(1.0)
        } else if c.x > me.x + 0.5 {
            -1.0
        } else {
            0.0
        };
        if leaving {
            ESCAPE_STYLE * sk.escape * way
        } else {
            0.0
        }
    };
    let best = MOVES
        .iter()
        .map(|&(dx, dy)| {
            let mut c = me + Vec2::new(dx, dy);
            c.y = c.y.clamp(2.0, FIELD_WIDTH - 2.0);
            c.x = c.x.max(los - DEEPEST);
            // The rush on the way there counts too.
            let there = time_to_hit(p, c).min(time_to_hit(p, me.lerp(c, 0.5)) + 0.1);
            (there - cost * me.distance(c) - penalty(c) + likes(c), c)
        })
        .max_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((score, spot)) = best
        && score > hit - penalty(me) + MOVE_GAIN
    {
        p.pocket = spot;
    }
}

/// Feel: he slides away from rushers closing on him (a blocked one counts
/// `DRIFT_BLOCKED` as much, one beating his block `DRIFT_WINNING`), up to
/// `DRIFT_STEP` yards a decision, range and step scaled by his feel, inside
/// the box unless he has already left it.
fn drift(p: &mut Play, me: Vec2) {
    let scale = p.players.skills[p.qb].feel / FEEL;
    let range = DRIFT_RANGE * scale;
    let mut push = Vec2::ZERO;
    for d in DEFENSE {
        let off = me - p.players.pos[d];
        let near = (1.0 - off.length() / range).max(0.0);
        if near > 0.0 {
            let w = match p.contest[d] {
                _ if p.engaged[d].is_none() => 1.0,
                Some(c) if c.edge >= 0.0 => DRIFT_WINNING,
                _ => DRIFT_BLOCKED,
            };
            push += off.normalized_or_zero() * (near * near * w);
        }
    }
    if push == Vec2::ZERO {
        return;
    }
    let (los, ball_y) = (p.los_x(), p.ball_y());
    let mut push = push.clamp_length(1.0);
    if push.x < 0.0 {
        push.x *= DRIFT_BACK;
    }
    let mut spot = p.pocket + push * (DRIFT_STEP * scale);
    spot.x = spot.x.clamp(los - DEEPEST, los - SHALLOWEST);
    let half = if p.extending {
        FIELD_WIDTH
    } else {
        BOX.max((me.y - ball_y).abs())
    };
    spot.y = spot
        .y
        .clamp(ball_y - half, ball_y + half)
        .clamp(ROLL_SIDELINE * 0.5, FIELD_WIDTH - ROLL_SIDELINE * 0.5);
    p.pocket = spot;
}

/// Extending: he keeps rolling toward the sideline he's on, `ROLL_STEP` a
/// decision, until `ROLL_SIDELINE` from it.
fn roll(p: &mut Play, me: Vec2) {
    let side = (me.y - p.ball_y()).signum();
    let stop = if side > 0.0 {
        FIELD_WIDTH - ROLL_SIDELINE
    } else {
        ROLL_SIDELINE
    };
    let y = p.pocket.y + side * ROLL_STEP;
    if (stop - y) * side > 0.0 {
        p.pocket.y = y;
    }
    let up = p.los_x() - ROLL_DEPTH;
    if p.pocket.x < up {
        p.pocket.x = (p.pocket.x + ROLL_CLIMB).min(up);
    }
}

/// Scramble drill: with the passer extending, each receiver who has run
/// his route and settled works toward the passer's side (`DRILL_SLIDE`),
/// short ones up the field and deep ones back toward him (`DRILL_SHORT`,
/// `DRILL_DEEP`). Once each.
fn scramble_drill(p: &mut Play, me: Vec2) {
    let side = (me.y - p.ball_y()).signum();
    let los = p.los_x();
    for k in 0..p.progression.len() {
        let r = p.progression[k];
        if p.drilled & (1 << r) != 0 {
            continue;
        }
        let pos = p.players.pos[r];
        let Job::Route { route, next, .. } = &mut p.job[r] else {
            continue;
        };
        let last = route.points.len() - 1;
        if *next < last
            || pos.distance(route.points[last]) > DRILL_SETTLED
            || matches!(route.kind, RouteKind::Screen | RouteKind::Tunnel)
        {
            continue;
        }
        let x = los + (pos.x - los).clamp(DRILL_SHORT, DRILL_DEEP);
        let y = (pos.y + side * DRILL_SLIDE)
            .clamp(ROLL_SIDELINE * 0.3, FIELD_WIDTH - ROLL_SIDELINE * 0.3);
        route.extend_to(Vec2::new(x, y));
        p.drilled |= 1 << r;
    }
}

/// A few seconds in with the passer still in the pocket, each receiver who
/// has run his route and settled looks for open grass (the `WORK_*` knobs)
/// and goes there, instead of standing covered.
fn work_open(p: &mut Play, t: f32) {
    let los = p.los_x();
    for k in 0..p.progression.len() {
        let r = p.progression[k];
        if p.tick < p.worked[r] {
            continue;
        }
        let pos = p.players.pos[r];
        let Job::Route { route, next, .. } = &p.job[r] else {
            continue;
        };
        let last = route.points.len() - 1;
        if *next < last
            || pos.distance(route.points[last]) > DRILL_SETTLED
            || t < route.kind.open_at() + WORK_WAIT
            || matches!(
                route.kind,
                RouteKind::Screen | RouteKind::Tunnel | RouteKind::Check | RouteKind::Swing
            )
        {
            continue;
        }
        let room = |at: Vec2| {
            let foe = DEFENSE.map(|d| p.players.pos[d].distance(at));
            let friend = p
                .progression
                .iter()
                .filter(|&&o| o != r)
                .map(|&o| 0.5 * p.players.pos[o].distance(at));
            foe.chain(friend).fold(WORK_ROOM, f32::min)
        };
        const DIAGONAL: f32 = core::f32::consts::FRAC_1_SQRT_2;
        let best = [
            (1.0, 0.0),
            (-1.0, 0.0),
            (0.0, 1.0),
            (0.0, -1.0),
            (DIAGONAL, DIAGONAL),
            (DIAGONAL, -DIAGONAL),
            (-DIAGONAL, DIAGONAL),
            (-DIAGONAL, -DIAGONAL),
        ]
        .into_iter()
        .map(|(x, y)| pos + Vec2::new(x, y) * WORK_STEP)
        .filter(|at| {
            at.x > los + 1.0
                && at.x < GOAL_OFFENSE + 8.0
                && (ROLL_SIDELINE * 0.5..FIELD_WIDTH - ROLL_SIDELINE * 0.5).contains(&at.y)
        })
        .map(|at| (room(at), at))
        .max_by(|a, b| a.0.total_cmp(&b.0));
        let need = WORK_GAIN * (1.5 - p.players.skills[r].route);
        let Some((_, to)) = best.filter(|(there, _)| *there > room(pos) + need) else {
            continue;
        };
        if let Job::Route { route, .. } = &mut p.job[r] {
            route.extend_to(to);
        }
        p.worked[r] = p.tick + seconds_to_ticks(WORK_AGAIN);
    }
}

/// A rusher nobody is blocking, close enough to matter.
fn free_rusher(p: &Play, me: Vec2) -> bool {
    DEFENSE.clone().any(|d| {
        matches!(p.job[d], Job::Rush { .. })
            && p.engaged[d].is_none()
            && p.players.pos[d].distance(me) < 7.0
            && !p
                .job
                .iter()
                .any(|j| matches!(j, Job::Block { target: Some(t), .. } if *t == d))
    })
}
