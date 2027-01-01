//! Plays saved to watch again later (the league's plays of the week).
//!
//! A play replays exactly from what `Play::new` was given: the setup
//! before the play was built (`Play::new` adjusts it), the game's seed and
//! the play's index (its random stream). [`SavedPlay`] keeps those, the
//! scoreboard at the snap and the play's record. The 22 player profiles
//! are stored compactly: each profile's numbers as little-endian f32s in
//! base64, about 12 KB a play. A play saved before the profiles gained a
//! number doesn't restore (the engine changed too, so it wouldn't have
//! gone the way it did).
//!
//! What makes a play worth saving is [`rating`]: yards gained (a kick's run
//! back too, and long gains more), a 4th down made, points
//! scored, takeaways (more in the red zone) and sacks (a strip sack is
//! both), the moves and broken tackles that beat a defender, and how long a
//! scrimmage play stayed alive; all scaled up a little when the game is
//! close late, and again for a play that ties it, takes the lead, or takes
//! the ball from a team trying to. In the last two minutes or overtime a
//! kick or a takeaway that does it gets a bonus (`CLUTCH`), so a winning
//! field goal can make the list. The screens show it as the play's points. A game keeps its
//! best `KEEP` plays rated at least `MIN_RATING` (`Game::saved`, when the
//! game's `highlights` config is on).
//!
//! Tuning knobs: the rating's weights (`PER_YARD`,
//! `PER_BIG_YARD`, `BIG_GAIN`, `BIG_ENOUGH`, `RETURN`, `FOURTH_DOWN`, `TOUCHDOWN`, `SCORE`,
//! `TAKEAWAY`, `POINTS_OFF`, `PICK_SIX`, `PER_KICK_YARD`, `LONG_KICK`, `SACK`, `ESCAPE`, `BROKE_FREE`, `LONG_PLAY`, `PER_SECOND`,
//! `MAX_SECONDS`), its late-game factors (`CLOSE`, `CLOSE_MARGIN`, `LEAD_CHANGE`, `TWO_MINUTE`, `CLUTCH`), `MIN_RATING` and `KEEP`.

use serde::{Deserialize, Serialize};

use crate::events::{Event, EventKind, Outcome, PlayKind};
use crate::game::{PlayRecord, RED_ZONE, TWO_MINUTES, TWO_POINT_LABEL};
use crate::highlights::Rules;
use crate::kicking::KickKind;
use crate::play::{Play, PlaySetup};
use crate::playbook::{DefenseCall, OffenseCall};
use crate::players::{ON_FIELD, Physical};
use crate::rng::Pcg32;
use crate::skills::{Profile, Skills};
use crate::units::TICK_HZ;
use crate::world::{Board, Replay};

const PER_YARD: f32 = 0.5;
/// Each yard past `BIG_GAIN` on top, up to `BIG_ENOUGH`, where yards stop
/// counting: a long gain is one to see whether or not he's caught from
/// behind.
const PER_BIG_YARD: f32 = 0.5;
const BIG_GAIN: f32 = 20.0;
const BIG_ENOUGH: f32 = 80.0;
/// A kick returner's yards count this much (he starts with room to run).
const RETURN: f32 = 0.58;
/// On top of its yards: enough that a touchdown of 20 yards or so beats a
/// takeaway in the open field, and one from inside the 10 makes the list
/// (a 1-yard plunge still doesn't, on its own).
const TOUCHDOWN: f32 = 16.0;
/// Going for it on 4th down and making it.
const FOURTH_DOWN: f32 = 10.0;
/// A field goal or a safety.
const SCORE: f32 = 6.0;
const TAKEAWAY: f32 = 27.0;
/// A takeaway in the red zone: points off the board.
const POINTS_OFF: f32 = 10.0;
const SACK: f32 = 8.0;
/// Each move or broken tackle that beat a defender.
const ESCAPE: f32 = 7.0;
/// Breaking out of a pile.
const BROKE_FREE: f32 = 9.0;
/// Each second a run, pass or long return lasted past `LONG_PLAY` (about an average
/// play), up to `MAX_SECONDS` of them.
const PER_SECOND: f32 = 2.0;
const LONG_PLAY: f32 = 4.0;
const MAX_SECONDS: f32 = 8.0;
/// The 4th quarter or overtime with the margin at the snap within
/// `CLOSE_MARGIN`.
const CLOSE: f32 = 1.04;
const CLOSE_MARGIN: i32 = 8;
/// A play that ties the game or puts the team ahead, late and close.
const LEAD_CHANGE: f32 = 1.05;
/// The last two minutes of the 4th quarter or overtime, close.
const TWO_MINUTE: f32 = 1.03;
/// A kick or a takeaway that ties it, wins it or saves it in the last two
/// minutes or overtime (a touchdown has its points already), on top.
const CLUTCH: f32 = 25.0;
/// A takeaway run back for a touchdown, on top of both.
const PICK_SIX: f32 = 22.0;
/// Each yard of a field goal past `LONG_KICK`.
const PER_KICK_YARD: f32 = 1.0;
const LONG_KICK: f32 = 35.0;
pub const MIN_RATING: f32 = 15.0;
/// Goes up with any change to how a play plays out from the same setup.
pub const ENGINE: u32 = 1;
pub const KEEP: usize = 3;

/// How good `r` was to watch (0 for kneels, spikes and tries).
/// `kick` is a field goal's length.
pub fn rating(r: &PlayRecord, events: &[Event], kick: f32) -> f32 {
    let try_play = r.situation == "Try" || r.situation == TWO_POINT_LABEL;
    if try_play || matches!(r.kind, PlayKind::Kneel | PlayKind::Spike) {
        return 0.0;
    }
    let points = |t: usize| i32::from(r.score[t]) - i32::from(r.before[t]);
    let scored = points(0).max(points(1));
    let mut v = 0.0;
    let scrimmage = matches!(r.kind, PlayKind::Pass | PlayKind::Run);
    // A kick's yards are the run back.
    let yards = if !scrimmage {
        RETURN * r.return_yards
    } else if r.turnover {
        0.0
    } else {
        r.yards
    };
    v += PER_YARD * yards.clamp(0.0, BIG_ENOUGH)
        + PER_BIG_YARD * (yards.min(BIG_ENOUGH) - BIG_GAIN).max(0.0);
    if scrimmage && r.converted && r.downs.is_some_and(|d| d.down == 4) {
        v += FOURTH_DOWN;
    }
    for t in 0..2 {
        v += match points(t) {
            p if p >= 6 => TOUCHDOWN,
            3 => SCORE + PER_KICK_YARD * (kick - LONG_KICK).max(0.0),
            p if p > 0 => SCORE,
            _ => 0.0,
        };
    }
    // A strip sack: the passer lost it before he threw.
    let strip = r.kind == PlayKind::Pass
        && r.turnover
        && !events
            .iter()
            .any(|e| matches!(e.kind, EventKind::Throw { .. }))
        && events
            .iter()
            .any(|e| matches!(e.kind, EventKind::Fumble { .. }));
    let red_zone = r.downs.is_some_and(|d| d.yard >= RED_ZONE);
    if r.turnover {
        v += TAKEAWAY;
        if red_zone {
            v += POINTS_OFF;
        }
        if scored == 6 {
            v += PICK_SIX;
        }
    }
    if r.outcome == Outcome::Sack || strip {
        v += SACK;
    }
    for e in events {
        v += match e.kind {
            EventKind::Duel {
                result: "escaped", ..
            } => ESCAPE,
            EventKind::Duel {
                result: "broke free",
                ..
            } => BROKE_FREE,
            _ => 0.0,
        };
    }
    if (scrimmage && r.outcome != Outcome::Incomplete) || r.return_yards >= BIG_GAIN {
        let seconds = events
            .last()
            .map_or(0.0, |e| e.tick as f32 / TICK_HZ as f32);
        v += PER_SECOND * (seconds - LONG_PLAY).clamp(0.0, MAX_SECONDS);
    }
    let late = r.period >= 4;
    let margin = i32::from(r.before[0]) - i32::from(r.before[1]);
    if late && margin.abs() <= CLOSE_MARGIN {
        v *= CLOSE;
        let after = i32::from(r.score[0]) - i32::from(r.score[1]);
        // Tied up, or the lead changed hands (or a tie broken).
        let changed =
            (after == 0 && margin != 0) || after.signum() != margin.signum() && after != 0;
        // A takeaway from a team that was behind or tied: it kept the lead.
        let offense_margin = if r.team == 0 { margin } else { -margin };
        let saved = r.turnover && offense_margin <= 0;
        let last = r.period > 4 || r.seconds <= TWO_MINUTES;
        if changed || saved {
            v *= LEAD_CHANGE;
            if last && scored < 6 {
                v += CLUTCH;
            }
        }
        if last {
            v *= TWO_MINUTE;
        }
    }
    v
}

/// A play to watch again: everything to rebuild it, and what happened.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedPlay {
    /// The engine it was played on (`ENGINE`; 0 before that was kept).
    #[serde(default)]
    pub engine: u32,
    pub seed: u64,
    pub index: u64,
    pub setup: SavedSetup,
    pub board: Board,
    pub record: PlayRecord,
    pub rating: f32,
    /// Why it stood out ("Touchdown", "Interception", "Big play").
    pub reason: String,
}

impl SavedPlay {
    pub fn new(
        seed: u64,
        index: u64,
        setup: &PlaySetup,
        board: Board,
        record: PlayRecord,
        rating: f32,
    ) -> Self {
        let reason = Rules::highlights()
            .reason(&record)
            .unwrap_or("Big play")
            .to_string();
        Self {
            engine: ENGINE,
            seed,
            index,
            setup: SavedSetup::new(setup),
            board,
            record,
            rating,
            reason,
        }
    }

    /// The play from its snap, to watch (`None` if the saved setup doesn't
    /// decode, or the engine has changed since and would play it out some
    /// other way).
    pub fn replay(&self) -> Option<Replay> {
        if self.engine != ENGINE {
            return None;
        }
        let setup = self.setup.restore()?;
        let play = Play::new(setup, Pcg32::derive(self.seed, self.index));
        Some(Replay::new(play, self.board.clone(), self.index))
    }
}

/// Keeps `play` among `kept` if it's one of the best `KEEP`, best first.
pub fn keep(kept: &mut Vec<SavedPlay>, play: SavedPlay) {
    if play.rating < MIN_RATING {
        return;
    }
    let at = kept.partition_point(|k| k.rating >= play.rating);
    if at < KEEP {
        kept.insert(at, play);
        kept.truncate(KEEP);
    }
}

/// A [`PlaySetup`] with its profiles packed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedSetup {
    los_x: f32,
    ball_y: f32,
    offense: OffenseCall,
    defense: DefenseCall,
    kick: Option<KickKind>,
    down: u8,
    to_go: f32,
    ids: Vec<u32>,
    /// Every profile's numbers (`write_flat`), little-endian f32s in base64.
    profiles: String,
}

impl SavedSetup {
    pub fn new(s: &PlaySetup) -> Self {
        let mut flat = Vec::with_capacity(ON_FIELD * PROFILE_FLAT);
        for p in &s.profiles {
            p.write_flat(&mut flat);
        }
        let bytes: Vec<u8> = flat.iter().flat_map(|x| x.to_le_bytes()).collect();
        Self {
            los_x: s.los_x,
            ball_y: s.ball_y,
            offense: s.offense,
            defense: s.defense,
            kick: s.kick,
            down: s.down,
            to_go: s.to_go,
            ids: s.profiles.iter().map(|p| p.id).collect(),
            profiles: base64(&bytes),
        }
    }

    pub fn restore(&self) -> Option<PlaySetup> {
        let bytes = unbase64(&self.profiles)?;
        if bytes.len() != ON_FIELD * PROFILE_FLAT * 4 || self.ids.len() != ON_FIELD {
            return None;
        }
        let mut nums = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b));
        let mut profiles = [Profile::default(); ON_FIELD];
        for (p, &id) in profiles.iter_mut().zip(&self.ids) {
            *p = Profile::read_flat(id, &mut nums)?;
        }
        Some(PlaySetup {
            los_x: self.los_x,
            ball_y: self.ball_y,
            offense: self.offense,
            defense: self.defense,
            profiles,
            kick: self.kick,
            down: self.down,
            to_go: self.to_go,
        })
    }
}

/// `write_flat` and `read_flat` for a struct of f32s: its fields in order.
/// A field left out of the list doesn't compile (`read_flat` builds the
/// whole struct).
macro_rules! flat {
    ($ty:ident { $($f:ident),* $(,)? }) => {
        impl $ty {
            pub const FLAT: usize = [$(stringify!($f)),*].len();

            pub fn write_flat(&self, out: &mut Vec<f32>) {
                $(out.push(self.$f);)*
            }

            pub fn read_flat(v: &mut impl Iterator<Item = f32>) -> Option<Self> {
                Some(Self { $($f: v.next()?,)* })
            }
        }
    };
}

flat!(Physical {
    speed,
    accel,
    cut,
    mass,
    strength
});
flat!(Skills {
    arm,
    accuracy,
    hands,
    reach,
    height,
    leap,
    reaction,
    mirror,
    route,
    power,
    finesse,
    pass_block,
    run_block,
    shed,
    vision,
    diagnose,
    scramble,
    juke,
    spin,
    stiff_arm,
    truck,
    hurdle,
    flair,
    tackle,
    hit,
    ball_security,
    kick_power,
    kick_accuracy,
    throw_motion,
    feel,
    blind,
    anticipate,
    read_time,
    open_bar,
    deep_need,
    nerves,
    extend,
    late,
    on_the_move,
    poise,
    deep_spread,
    touch,
    release,
    fingertips,
    diving,
    leaping,
    traffic,
    secure,
    fast_penalty,
    track,
    stride,
    throttle,
    leg_drive,
    fall_lean,
    pickup,
    chip,
    muff,
    fair_catch,
    punch,
    anchor,
    mirror_lead,
    help_range,
    drive,
    fire,
    lead,
    long_snap,
    bend,
    counter,
    double,
    hold,
    bat,
    pursuit,
    squeeze,
    eyes,
    draw_read,
    jam,
    close,
    pick,
    over_shoulder,
    strip,
    dive_reach,
    retry,
    engaged_grab,
    kick_hang,
    punt_loft,
    pin,
    contest,
    escape,
});

const PROFILE_FLAT: usize = Physical::FLAT + Skills::FLAT + 4;

impl Profile {
    fn write_flat(&self, out: &mut Vec<f32>) {
        self.phys.write_flat(out);
        self.skills.write_flat(out);
        out.extend([self.drain, self.fragility, self.recovery, self.severity]);
    }

    fn read_flat(id: u32, v: &mut impl Iterator<Item = f32>) -> Option<Self> {
        Some(Self {
            id,
            phys: Physical::read_flat(v)?,
            skills: Skills::read_flat(v)?,
            drain: v.next()?,
            fragility: v.next()?,
            recovery: v.next()?,
            severity: v.next()?,
        })
    }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub(crate) fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for k in 0..4 {
            if k <= c.len() {
                out.push(B64[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

pub(crate) fn unbase64(s: &str) -> Option<Vec<u8>> {
    let value = |c: u8| B64.iter().position(|&x| x == c).map(|v| v as u32);
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    for q in s.as_bytes().chunks(4) {
        if q.len() != 4 {
            return None;
        }
        let pad = q.iter().filter(|&&c| c == b'=').count();
        let mut n = 0;
        for &c in &q[..4 - pad] {
            n = (n << 6) | value(c)?;
        }
        n <<= 6 * pad as u32;
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        out.extend_from_slice(&bytes[..3 - pad]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Game, GameConfig};
    use crate::personnel::Squad;

    #[test]
    fn base64_round_trips() {
        for n in 0..10u8 {
            let bytes: Vec<u8> = (0..n).map(|i| i.wrapping_mul(97).wrapping_add(n)).collect();
            assert_eq!(unbase64(&base64(&bytes)).as_deref(), Some(&bytes[..]));
        }
    }

    fn record(kind: PlayKind, outcome: Outcome, yards: f32, yard: f32) -> PlayRecord {
        PlayRecord {
            index: 0,
            period: 2,
            clock: String::new(),
            team: 1,
            situation: "1st & 10".into(),
            play: String::new(),
            summary: String::new(),
            text: String::new(),
            by: None,
            score: [10, 7],
            downs: Some(crate::game::Downs::first(yard, 26.0)),
            converted: false,
            before: [10, 7],
            seconds: 600.0,
            kind,
            outcome,
            yards,
            turnover: outcome == Outcome::FumbleLost,
            return_yards: 0.0,
        }
    }

    #[test]
    fn a_late_strip_sack_in_the_red_zone_beats_a_long_run() {
        let ev = |kind| Event { tick: 0, kind };
        let mut strip = record(PlayKind::Pass, Outcome::FumbleLost, -7.0, 85.0);
        // 4th quarter, four minutes left, the offense down three.
        strip.period = 4;
        strip.seconds = 240.0;
        let events = [ev(EventKind::Fumble { carrier: 0, by: 12 })];
        let run = record(PlayKind::Run, Outcome::Tackle, 45.0, 30.0);
        assert!(
            rating(&strip, &events, 0.0) > rating(&run, &[], 0.0),
            "{} vs {}",
            rating(&strip, &events, 0.0),
            rating(&run, &[], 0.0)
        );
    }

    #[test]
    fn a_touchdown_from_twenty_beats_a_pick_at_midfield() {
        let mut td = record(PlayKind::Pass, Outcome::Touchdown, 22.0, 78.0);
        td.score = [10, 13];
        let mut pick = record(PlayKind::Pass, Outcome::Interception, 0.0, 50.0);
        pick.turnover = true;
        assert!(
            rating(&td, &[], 0.0) > rating(&pick, &[], 0.0),
            "{} vs {}",
            rating(&td, &[], 0.0),
            rating(&pick, &[], 0.0)
        );
        let mut short = record(PlayKind::Run, Outcome::Touchdown, 3.0, 97.0);
        short.score = [10, 13];
        assert!(rating(&short, &[], 0.0) >= MIN_RATING);
    }

    #[test]
    fn a_long_play_outrates_a_quick_clutch_one() {
        let ev = |tick| Event {
            tick,
            kind: EventKind::Fumble { carrier: 0, by: 12 },
        };
        let run = record(PlayKind::Run, Outcome::Tackle, 30.0, 30.0);
        let long = rating(&run, &[ev(300)], 0.0);
        let mut clutch = run.clone();
        clutch.period = 4;
        clutch.seconds = 60.0;
        assert!(rating(&clutch, &[ev(90)], 0.0) > rating(&run, &[ev(90)], 0.0));
        assert!(long > rating(&clutch, &[ev(90)], 0.0));
        assert_eq!(
            rating(&run, &[ev(3000)], 0.0),
            20.0 + PER_SECOND * MAX_SECONDS
        );
    }

    #[test]
    fn a_saved_play_replays_exactly() {
        let mut rng = Pcg32::derive(31, u64::MAX);
        let squads = [Squad::placeholder(&mut rng), Squad::placeholder(&mut rng)];
        let config = GameConfig {
            highlights: true,
            ..GameConfig::smart()
        };
        let b = Game::new(31, squads, config).play_out();
        assert!(
            !b.saved.is_empty() && b.saved.len() <= KEEP,
            "{} saved",
            b.saved.len()
        );
        assert!(b.saved.windows(2).all(|w| w[0].rating >= w[1].rating));
        for s in &b.saved {
            let json = serde_json::to_string(s).unwrap();
            let back: SavedPlay = serde_json::from_str(&json).unwrap();
            let mut replay = back.replay().expect("decodes");
            assert_eq!(
                replay.play.run().yards,
                s.record.yards,
                "{}",
                s.record.summary
            );
            assert!(json.len() < 16_000, "{} bytes", json.len());
        }
    }
}
