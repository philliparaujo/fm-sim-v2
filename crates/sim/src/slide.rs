//! Giving himself up: a runner who slides before a tackler gets to him.
//! He's down where he started his slide, with no hit, no fumble and no
//! injury from it, for the yard or two he might have fought for.
//!
//! - Quarterbacks, once `PAST` yards past the line: when a tackler is `HIT_COMING`
//!   seconds from him. How often is how much of a power runner he isn't
//!   ([`shy`]): his trucking, his stiff arm and his size. A 215-pound
//!   pocket passer nearly always gets down; a 245-pound bruiser who can
//!   truck hardly ever does.
//! - A small receiver after a catch, now and then (`RECEIVER`), and only
//!   when he's past the line to gain with a crowd (`CROWD`) closing.
//! - Nobody gives up what the play needs: within `REACH` yards of the line
//!   to gain on 3rd or 4th down, short of it at all on 4th, or within
//!   `GOAL` of the goal line, he fights for it.
//!
//! He makes up his mind once a play.

use crate::events::EventKind;
use crate::math::Vec2;
use crate::play::{GOAL_OFFENSE, Phase, Play};
use crate::players::{OFFENSE, Position, Side};

const HIT_COMING: f32 = 0.28;
/// How close a tackler must be (yards), and closing how fast (yards/s).
const NEAR: f32 = 4.0;
const CLOSING: f32 = 1.5;
/// He has this many yards first: nobody slides for no gain.
const PAST: f32 = 3.0;
/// A 220-pound passer with average hands for contact slides this often;
/// per unit of trucking and stiff arm over an average passer's, and per
/// pound over 220, less.
const QB: f32 = 0.85;
const TRUCK: (f32, f32) = (0.15, 1.3);
const STIFF: (f32, f32) = (0.2, 0.6);
const POUND: (f32, f32) = (220.0, 0.012);
/// A receiver: the most he does, all of it at `SMALL` pounds, none at
/// `BIG`; and how many are closing on him.
const RECEIVER: f32 = 0.35;
const SMALL: f32 = 175.0;
const BIG: f32 = 200.0;
const CROWD: usize = 2;
const CROWD_RANGE: f32 = 5.0;
const REACH: f32 = 3.0;
const GOAL: f32 = 4.0;
/// How long he's sliding (seconds), and the speed he keeps.
const SLIDE_TIME: f32 = 0.45;
const SLIDE_SPEED: f32 = 0.7;

/// How often `h` gives himself up when a hit is coming, 0–1.
fn shy(p: &Play, h: usize) -> f32 {
    let (sk, ph) = (&p.players.skills[h], &p.players.phys[h]);
    match p.players.position[h] {
        Position::Qb => (QB
            - TRUCK.1 * (sk.truck - TRUCK.0)
            - STIFF.1 * (sk.stiff_arm - STIFF.0)
            - POUND.1 * (ph.mass - POUND.0))
            .clamp(0.02, 0.98),
        Position::Wr => RECEIVER * ((BIG - ph.mass) / (BIG - SMALL)).clamp(0.0, 1.0),
        _ => 0.0,
    }
}

/// Slides the ball carrier if a hit is coming and he'd rather not take it.
pub(crate) fn consider(p: &mut Play) {
    let Some(h) = p.holder.filter(|h| OFFENSE.contains(h)) else {
        return;
    };
    let me = p.players.pos[h];
    if p.phase != Phase::Run
        || p.gives_up == Some(false)
        || p.wrap.is_some()
        || p.secure.is_some()
        || p.setup.kick.is_some()
        || me.x < p.los_x() + PAST
        || p.sneaking(h)
        || p.players.airborne(h)
        || !matches!(p.players.position[h], Position::Qb | Position::Wr)
    {
        return;
    }
    let receiver = p.players.position[h] == Position::Wr;
    let short = p.setup.to_go - (me.x - p.los_x());
    let needs = short > 0.0 && (p.setup.down >= 4 || (p.setup.down == 3 && short < REACH));
    if needs || GOAL_OFFENSE - me.x < GOAL || (receiver && short > 0.0) {
        return;
    }
    let mut coming = None;
    let mut crowd = 0;
    for d in Side::Offense.opponents() {
        let to = me - p.players.pos[d];
        let away = to.length();
        if p.engaged[d].is_some() || p.tick < p.stun_until[d] || away > CROWD_RANGE {
            continue;
        }
        crowd += 1;
        let closing = (p.players.vel[d] - p.players.vel[h]).dot(to.normalized_or_zero());
        if away < NEAR
            && closing > CLOSING
            && (away - 1.0).max(0.0) / closing < HIT_COMING
            && coming.is_none_or(|(near, _)| away < near)
        {
            coming = Some((away, d));
        }
    }
    let Some((_, d)) = coming.filter(|_| !receiver || crowd >= CROWD) else {
        return;
    };
    let odds = shy(p, h);
    if !p.rng.chance(odds) {
        p.gives_up = Some(false);
        return;
    }
    p.gives_up = Some(true);
    slide(p, h, d);
}

fn slide(p: &mut Play, h: usize, d: usize) {
    p.slid = Some(p.players.pos[h]);
    p.wrap = None;
    p.duel.fill(None);
    let v = p.players.vel[h] * SLIDE_SPEED;
    p.burst(h, v, SLIDE_TIME);
    p.floor(h, SLIDE_TIME + 0.8);
    // Feet first: he leans back.
    if let Some(fall) = &mut p.pose[h] {
        fall.3 = Vec2::ZERO - v;
    }
    p.event(EventKind::Slide {
        carrier: h as u8,
        ahead_of: d as u8,
    });
    p.fall(h, d, SLIDE_TIME);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::personnel::Squad;
    use crate::play::PlaySetup;
    use crate::playbook::{DefenseCall, OffenseCall, OffensePlay, RUN_CONCEPTS};
    use crate::rng::Pcg32;
    use crate::units::{FIELD_WIDTH, yard_line_to_x};

    /// Quarterback draws by a passer of this trucking and weight: (slides,
    /// runs past `PAST`, fumbles on a slide).
    fn runs(truck: f32, pounds: f32) -> (usize, usize, usize) {
        let draw = RUN_CONCEPTS
            .iter()
            .position(|c| c.name == "QB Draw")
            .expect("listed");
        let (mut slid, mut past, mut lost) = (0, 0, 0);
        for seed in 0..300 {
            let mut rng = Pcg32::new(seed, 5);
            let offense = loop {
                let c = OffenseCall::uniform(&mut rng);
                let play = OffensePlay::Run {
                    concept: draw,
                    right: true,
                };
                if OffenseCall::legal(c.formation(), play) {
                    break OffenseCall { play, ..c };
                }
            };
            let defense = DefenseCall::uniform(offense.formation().personnel, &mut rng);
            let squads = [Squad::placeholder(&mut rng), Squad::placeholder(&mut rng)];
            let mut setup = PlaySetup::new(
                yard_line_to_x(40.0),
                FIELD_WIDTH / 2.0,
                offense,
                defense,
                &squads[0],
                &squads[1],
            );
            for (k, role) in offense.formation().roles().iter().enumerate() {
                if *role == crate::personnel::Role::Qb {
                    setup.profiles[k].skills.truck = truck;
                    setup.profiles[k].phys.mass = pounds;
                }
            }
            let mut p = Play::new(setup, rng);
            p.run();
            let r = p.result.as_ref().unwrap();
            past += usize::from(r.yards > PAST);
            if p.slid.is_some() {
                slid += 1;
                // (Not one he had back before he slid.)
                lost += p
                    .events
                    .iter()
                    .skip_while(|e| !matches!(e.kind, EventKind::Slide { .. }))
                    .filter(|e| matches!(e.kind, EventKind::Fumble { .. }))
                    .count();
                assert!(p.impacts.is_empty(), "a slide is no hit");
            }
        }
        (slid, past, lost)
    }

    #[test]
    fn a_pocket_passer_slides_and_a_bruiser_fights_for_it() {
        let (brady, past, lost) = runs(0.1, 218.0);
        let (newton, ..) = runs(0.5, 245.0);
        assert!(past > 60, "{past} long enough");
        assert!(brady * 3 > past, "{brady} of {past}");
        assert!(newton * 4 < brady, "{newton} v {brady}");
        assert_eq!(lost, 0);
    }
}
