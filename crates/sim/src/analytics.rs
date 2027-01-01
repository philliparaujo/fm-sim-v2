//! A compact log of every snap from scrimmage, for play-by-play analytics:
//! what was called, against what, and how it went.
//!
//! [`Snap::of`] reads one finished play; a game's snaps are packed into a
//! base64 string of `BYTES` a snap ([`pack`], [`unpack`]), about 4 KB a
//! game (after `VERSION`; logs from before it have `OLD_BYTES` a snap and
//! nothing about the coverage), which the league keeps with the box score. Kneels, spikes, tries
//! and kicks are left out. Yards are kept to a tenth, times to a twentieth
//! of a second.
//!
//! [`Chalk::draw`] draws a call on the chalkboard: where everyone lines up,
//! the routes with the order the passer reads them, or the run's path,
//! blocks and pulls.
//!
//! [`Snap::FIELDS`] and [`Snap::numbers`] give the same snap as plain
//! numbers for the screens, in one flat array.

use serde::Serialize;

use crate::events::{EventKind, Outcome, PlayKind, PlayResult};
use crate::formation::OffenseRead;
use crate::math::Vec2;
use crate::personnel::{DefPackage, Squad};
use crate::play::{BlockKind, Job, Play, PlaySetup};
use crate::playbook::{
    Coverage, DefenseCall, OffenseCall, OffensePlay, PASS_CONCEPTS, PassTrick, RUN_CONCEPTS,
    RouteKind, RunCarrier,
};
use crate::players::{DEFENSE, OFFENSE};
use crate::rng::Pcg32;
use crate::units::{FIELD_WIDTH, TICK_HZ, yard_line_to_x};

/// Bytes a packed snap takes (a multiple of three, so base64 doesn't pad).
pub const BYTES: usize = 24;
/// What a packed log starts with.
const VERSION: &str = "2:";
const OLD_BYTES: usize = 21;
const TIME: f32 = 20.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Snap {
    /// The offense: 0 the home team, 1 the away team.
    pub team: u8,
    pub pass: bool,
    /// Index into `PASS_CONCEPTS` or `RUN_CONCEPTS`.
    pub concept: u8,
    pub right: bool,
    pub formation: u8,
    /// Indexes into `Coverage::ALL` and `DefPackage::ALL`.
    pub coverage: u8,
    pub package: u8,
    pub down: u8,
    pub distance: u8,
    /// Yards from the offense's own goal line.
    pub yard: u8,
    pub yards: f32,
    /// Runs and scrambles: yards before contact (all of them if nobody
    /// touched him). Throws: how far past the line the ball was aimed.
    pub before: f32,
    /// Completions: yards after the catch. Runs: after contact.
    pub after: f32,
    /// Seconds to the throw (0: none).
    pub throw: f32,
    /// Where a throw was aimed, in yards right of the ball at the snap.
    pub lateral: f32,
    pub seconds: f32,
    pub complete: bool,
    pub sack: bool,
    pub interception: bool,
    pub fumble_lost: bool,
    pub touchdown: bool,
    pub scramble: bool,
    pub throwaway: bool,
    pub pressured: bool,
    /// By the usual standard (`calling::success`).
    pub success: bool,
    /// He got the ball away with a throw at somebody.
    pub thrown: bool,
    /// The passer (or QB), and the target or ball carrier.
    pub passer: u16,
    pub player: u16,
    /// How many the defense sent at the snap (0: not recorded, as on runs
    /// in games from before they were counted), and on pass plays whether
    /// the best of them was double-teamed.
    pub rushers: u8,
    pub doubled: bool,
    /// Throws: a clean ball the target dropped.
    pub dropped: bool,
    /// Throws: who was covering the target (0: nobody, or not recorded),
    /// and the yards to the nearest defender when the ball got there (0:
    /// not recorded).
    pub cover: u16,
    pub separation: f32,
}

impl Snap {
    /// The play just finished, or `None` if it isn't one to count.
    /// `team` is the offense (0 home, 1 away); `yard` its yard line.
    pub fn of(play: &Play, r: &PlayResult, team: usize, yard: f32) -> Option<Self> {
        let call = play.setup.offense;
        let (pass, concept, right) = match call.play {
            OffensePlay::Pass { concept } => (true, concept, false),
            OffensePlay::Run { concept, right } => (false, concept, right),
            _ => return None,
        };
        if play.setup.kick.is_some() || !matches!(r.kind, PlayKind::Pass | PlayKind::Run) {
            return None;
        }
        let throw = play.events.iter().find_map(|e| match e.kind {
            EventKind::Throw {
                passer,
                target,
                x,
                y,
                ..
            } => Some((passer, target, x, y)),
            _ => None,
        });
        let thrown = throw.is_some() && !r.throwaway;
        let complete = r.is_completion();
        let runner = play.events.iter().find_map(|e| match e.kind {
            EventKind::Handoff { to, .. } | EventKind::Pitch { to, .. } => Some(to),
            _ => None,
        });
        let qb = play.passer() as u8;
        let passer = throw.map_or(qb, |t| t.0);
        let player = match throw {
            Some((_, target, ..)) => target,
            None if !pass => runner.unwrap_or(qb),
            None => qb,
        };
        let sack = r.outcome == Outcome::Sack;
        let carried = !pass || (r.scramble && throw.is_none());
        let before = if thrown {
            throw.map_or(0.0, |t| t.2 - play.setup.los_x)
        } else if carried {
            r.contact_x.unwrap_or(r.yards).min(r.yards)
        } else {
            0.0
        };
        let after = if complete {
            r.yac.unwrap_or(0.0)
        } else if carried {
            r.yards - before
        } else {
            0.0
        };
        let touchdown = r.outcome == Outcome::Touchdown && !r.defensive_td;
        let id = |slot: u8| play.setup.profiles[usize::from(slot).min(21)].id as u16;
        let turnover = matches!(r.outcome, Outcome::Interception | Outcome::FumbleLost);
        Some(Self {
            team: team as u8,
            pass,
            concept: concept as u8,
            right,
            formation: call.formation as u8,
            coverage: index(&Coverage::ALL, &play.setup.defense.coverage),
            package: index(&DefPackage::ALL, &play.setup.defense.package),
            down: play.setup.down,
            distance: play.setup.to_go.round().clamp(0.0, 99.0) as u8,
            yard: yard.round().clamp(0.0, 100.0) as u8,
            yards: r.yards,
            before,
            after,
            throw: if thrown {
                r.time_to_throw.unwrap_or(0.0)
            } else {
                0.0
            },
            lateral: if thrown {
                throw.map_or(0.0, |t| t.3 - play.setup.ball_y)
            } else {
                0.0
            },
            seconds: r.ticks as f32 / TICK_HZ as f32,
            complete,
            sack,
            interception: r.outcome == Outcome::Interception,
            fumble_lost: r.outcome == Outcome::FumbleLost,
            touchdown,
            scramble: r.scramble,
            throwaway: r.throwaway,
            pressured: r.pressure.is_some(),
            success: !turnover
                && crate::calling::success(play.setup.down, play.setup.to_go, r.yards, touchdown),
            thrown,
            passer: id(passer),
            player: id(player),
            rushers: play.sent.min(7),
            doubled: play
                .top_rusher
                .is_some_and(|d| play.doubled & (1 << d) != 0),
            dropped: thrown
                && !complete
                && play.events.iter().any(
                    |e| matches!(e.kind, EventKind::Drop { player } if Some(player) == r.target),
                ),
            cover: r.cover.filter(|_| thrown).map_or(0, id),
            separation: r
                .separation
                .filter(|_| thrown)
                .map_or(0.0, |s| s.clamp(0.1, 25.0)),
        })
    }

    /// [`Snap::numbers`]' fields, in order.
    pub const FIELDS: [&'static str; 33] = [
        "team",
        "pass",
        "concept",
        "right",
        "formation",
        "coverage",
        "package",
        "down",
        "distance",
        "yard",
        "yards",
        "before",
        "after",
        "throw",
        "lateral",
        "seconds",
        "complete",
        "sack",
        "interception",
        "fumble_lost",
        "touchdown",
        "scramble",
        "throwaway",
        "pressured",
        "success",
        "thrown",
        "passer",
        "player",
        "rushers",
        "doubled",
        "dropped",
        "cover",
        "separation",
    ];

    pub fn numbers(&self) -> [f32; 33] {
        let b = |x: bool| f32::from(u8::from(x));
        [
            f32::from(self.team),
            b(self.pass),
            f32::from(self.concept),
            b(self.right),
            f32::from(self.formation),
            f32::from(self.coverage),
            f32::from(self.package),
            f32::from(self.down),
            f32::from(self.distance),
            f32::from(self.yard),
            self.yards,
            self.before,
            self.after,
            self.throw,
            self.lateral,
            self.seconds,
            b(self.complete),
            b(self.sack),
            b(self.interception),
            b(self.fumble_lost),
            b(self.touchdown),
            b(self.scramble),
            b(self.throwaway),
            b(self.pressured),
            b(self.success),
            b(self.thrown),
            f32::from(self.passer),
            f32::from(self.player),
            f32::from(self.rushers),
            b(self.doubled),
            b(self.dropped),
            f32::from(self.cover),
            self.separation,
        ]
    }

    fn write(&self, out: &mut Vec<u8>) {
        let bits = |list: [bool; 8]| {
            list.iter()
                .enumerate()
                .fold(0u8, |a, (k, &b)| a | (u8::from(b) << k))
        };
        let tenths = |x: f32| ((x * 10.0).round() as i16).to_le_bytes();
        let time = |s: f32| (s * TIME).round().clamp(0.0, 255.0) as u8;
        out.push(bits([
            self.team == 1,
            self.pass,
            self.right,
            self.complete,
            self.sack,
            self.interception,
            self.fumble_lost,
            self.touchdown,
        ]));
        out.push(bits([
            self.scramble,
            self.throwaway,
            self.pressured,
            self.success,
            self.thrown,
            self.rushers & 1 != 0,
            self.rushers & 2 != 0,
            self.rushers & 4 != 0,
        ]));
        out.push(self.concept);
        out.push(self.formation);
        out.push(self.coverage | (self.package << 4));
        out.push(self.down | (u8::from(self.doubled) << 3) | (u8::from(self.dropped) << 4));
        out.push(self.distance);
        out.push(self.yard);
        out.extend(tenths(self.yards));
        out.extend(tenths(self.before));
        out.extend(tenths(self.after));
        out.push(time(self.throw));
        out.push((self.lateral.round().clamp(-60.0, 60.0) as i8).to_le_bytes()[0]);
        out.push(time(self.seconds));
        out.extend(self.passer.to_le_bytes());
        out.extend(self.player.to_le_bytes());
        out.extend(self.cover.to_le_bytes());
        out.push((self.separation * 10.0).round() as u8);
    }

    /// A packed snap, of `BYTES` or `OLD_BYTES`.
    fn read(b: &[u8]) -> Self {
        let more = |i: usize| b.get(i).copied().unwrap_or(0);
        let bit = |i: usize, k: u8| b[i] & (1 << k) != 0;
        let tenths = |i: usize| f32::from(i16::from_le_bytes([b[i], b[i + 1]])) / 10.0;
        Self {
            team: b[0] & 1,
            pass: bit(0, 1),
            right: bit(0, 2),
            complete: bit(0, 3),
            sack: bit(0, 4),
            interception: bit(0, 5),
            fumble_lost: bit(0, 6),
            touchdown: bit(0, 7),
            scramble: bit(1, 0),
            throwaway: bit(1, 1),
            pressured: bit(1, 2),
            success: bit(1, 3),
            thrown: bit(1, 4),
            concept: b[2],
            formation: b[3],
            coverage: b[4] & 15,
            package: b[4] >> 4,
            down: b[5] & 7,
            doubled: b[5] & 8 != 0,
            dropped: b[5] & 16 != 0,
            rushers: b[1] >> 5,
            distance: b[6],
            yard: b[7],
            yards: tenths(8),
            before: tenths(10),
            after: tenths(12),
            throw: f32::from(b[14]) / TIME,
            lateral: f32::from(i8::from_le_bytes([b[15]])),
            seconds: f32::from(b[16]) / TIME,
            passer: u16::from_le_bytes([b[17], b[18]]),
            player: u16::from_le_bytes([b[19], b[20]]),
            cover: u16::from_le_bytes([more(21), more(22)]),
            separation: f32::from(more(23)) / 10.0,
        }
    }
}

/// A point on the chalkboard: yards past the line, and right of the ball.
type Spot = [f32; 2];

/// A call drawn up (see the module header), strong side right.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Chalk {
    pub formation: &'static str,
    /// (role, where he lines up): the offense, then the defense's front.
    pub offense: Vec<(&'static str, Spot)>,
    pub defense: Vec<Spot>,
    pub routes: Vec<ChalkRoute>,
    /// A run's path, or a play fake's: from the carrier to the hole.
    pub run: Vec<Spot>,
    /// The run is only a fake.
    pub fake: bool,
    /// Who blocks whom, from where to where.
    pub blocks: Vec<[Spot; 2]>,
    /// Pulling linemen's paths.
    pub pulls: Vec<Vec<Spot>>,
    /// Where a rolling passer goes.
    pub roll: Option<[Spot; 2]>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ChalkRoute {
    pub kind: &'static str,
    /// Where he comes in the passer's reads (1 first), if he does.
    pub read: Option<usize>,
    pub points: Vec<Spot>,
}

impl Chalk {
    /// `play` from formation index `formation`, against a nickel Cover 3.
    pub fn draw(formation: usize, play: OffensePlay) -> Self {
        // Which side is strong and whether the back stays in are chance:
        // take the first draw that's strong right with everyone out.
        let want_back = matches!(play, OffensePlay::Pass { concept }
            if PASS_CONCEPTS[concept].back != RouteKind::Block);
        let tries: Vec<(Play, bool)> = (0..60)
            .map(|k| {
                let mut rng = Pcg32::derive(k, 3);
                let squads = [Squad::placeholder(&mut rng), Squad::placeholder(&mut rng)];
                let offense = OffenseCall { formation, play };
                let defense = DefenseCall {
                    package: DefPackage::Nickel,
                    coverage: Coverage::Cover3,
                    watch: Default::default(),
                };
                let setup = PlaySetup::new(
                    yard_line_to_x(30.0),
                    FIELD_WIDTH / 2.0,
                    offense,
                    defense,
                    &squads[0],
                    &squads[1],
                );
                let p = Play::new(setup, rng);
                let mut roles = [p.roles[0]; 11];
                roles.copy_from_slice(&p.roles[..11]);
                let mut spots = [Vec2::ZERO; 11];
                spots.copy_from_slice(&p.players.pos[..11]);
                let strong = OffenseRead::new(&roles, &spots, p.los_x(), p.ball_y()).strong > 0.0;
                (p, strong)
            })
            .collect();
        let out = |p: &Play| {
            OFFENSE
                .clone()
                .any(|i| p.roles[i].is_back() && matches!(p.job[i], Job::Route { .. }))
        };
        let p = tries
            .iter()
            .find(|(p, strong)| *strong && (!want_back || out(p)))
            .or_else(|| tries.iter().find(|(_, strong)| *strong))
            .map_or(&tries[0].0, |(p, _)| p);
        let spot = |at: Vec2| -> Spot {
            let tenth = |x: f32| (x * 10.0).round() / 10.0;
            [tenth(at.x - p.los_x()), tenth(at.y - p.ball_y())]
        };
        let is_run = matches!(play, OffensePlay::Run { .. });
        let mut c = Self {
            formation: p.setup.offense.formation().name,
            offense: OFFENSE
                .map(|i| (p.roles[i].label(), spot(p.players.pos[i])))
                .collect(),
            defense: if is_run {
                DEFENSE.map(|d| spot(p.players.pos[d])).collect()
            } else {
                Vec::new()
            },
            ..Self::default()
        };
        for i in OFFENSE {
            let me = p.players.pos[i];
            match &p.job[i] {
                Job::Route { route, .. } if !route.points.is_empty() => {
                    c.routes.push(ChalkRoute {
                        kind: route.kind.label(),
                        read: p.progression.iter().position(|&r| r == i).map(|k| k + 1),
                        points: std::iter::once(me)
                            .chain(route.points.iter().copied())
                            .map(spot)
                            .collect(),
                    });
                }
                Job::Block {
                    kind: BlockKind::Pull,
                    anchor,
                    ..
                } => c.pulls.push(vec![
                    spot(me),
                    spot(Vec2::new(p.los_x() - 2.0, (me.y + anchor.y) / 2.0)),
                    spot(*anchor + Vec2::new(2.0, 0.0)),
                ]),
                Job::Block {
                    target: Some(d), ..
                } if is_run => c.blocks.push([spot(me), spot(p.players.pos[*d])]),
                _ => {}
            }
        }
        if let (Some(carrier), Some(aim)) = (p.carrier, p.aim) {
            let up = if is_run { 5.0 } else { 0.0 };
            c.run = vec![
                spot(p.players.pos[carrier]),
                spot(if carrier == p.qb {
                    p.players.pos[carrier]
                } else {
                    p.mesh
                }),
                spot(aim),
                spot(aim + Vec2::new(up, 0.0)),
            ];
            c.run.dedup();
            c.fake = !is_run;
        }
        if let OffensePlay::Pass { concept } = play
            && matches!(
                PASS_CONCEPTS[concept].trick,
                PassTrick::Boot | PassTrick::Rollout
            )
        {
            c.roll = Some([spot(p.players.pos[p.qb]), [-6.5, 7.0]]);
        }
        c
    }
}

/// What kind of play a call is, for the screens: "Quick pass", "Dropback",
/// "Deep shot", "Play action", "Screen", "Rollout", "Trick", or a run's
/// blocking family.
pub fn family(play: OffensePlay) -> &'static str {
    use crate::playbook::RunScheme::*;
    match play {
        OffensePlay::Pass { concept } => {
            let c = &PASS_CONCEPTS[concept];
            match c.trick {
                PassTrick::PlayAction => "Play action",
                PassTrick::Boot | PassTrick::Rollout => "Rollout",
                PassTrick::Screen => "Screen",
                PassTrick::FleaFlicker | PassTrick::HalfbackPass => "Trick",
                PassTrick::None if c.depth() < 1.5 => "Screen",
                PassTrick::None if c.read_at < 1.0 => "Quick pass",
                PassTrick::None if c.back == RouteKind::Block || c.depth() >= 15.0 => "Deep shot",
                PassTrick::None => "Dropback",
            }
        }
        OffensePlay::Run { concept, .. } => {
            let c = &RUN_CONCEPTS[concept];
            match (c.carrier, c.scheme) {
                (RunCarrier::Read, _) => "Read option",
                (RunCarrier::Qb | RunCarrier::Sneak, _) => "QB run",
                (RunCarrier::Jet, _) => "Jet",
                (RunCarrier::Fullback, _) => "Fullback",
                (_, Zone | SplitZone) => "Zone",
                (_, Draw) => "Draw",
                (_, Sweep | Buck) => "Sweep",
                (_, Duo | Lead) => "Downhill",
                (_, Power | Counter | Trap) => "Gap",
            }
        }
        _ => "",
    }
}

fn index<T: PartialEq>(all: &[T], x: &T) -> u8 {
    all.iter().position(|c| c == x).unwrap_or(0) as u8
}

pub fn pack(snaps: &[Snap]) -> String {
    let mut bytes = Vec::with_capacity(snaps.len() * BYTES);
    for s in snaps {
        s.write(&mut bytes);
    }
    VERSION.to_string() + &crate::saved::base64(&bytes)
}

/// The snaps in `log` (none if it doesn't decode).
pub fn unpack(log: &str) -> Vec<Snap> {
    let (log, size) = match log.strip_prefix(VERSION) {
        Some(log) => (log, BYTES),
        None => (log, OLD_BYTES),
    };
    crate::saved::unbase64(log)
        .unwrap_or_default()
        .chunks_exact(size)
        .map(Snap::read)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Game, GameConfig};
    use crate::personnel::Squad;
    use crate::playbook::{PassConcept, RunConcept};
    use crate::rng::Pcg32;

    #[test]
    fn a_games_snaps_survive_packing_and_add_up_to_its_box_score() {
        let mut rng = Pcg32::derive(7, u64::MAX);
        let squads = [Squad::placeholder(&mut rng), Squad::placeholder(&mut rng)];
        let b = Game::new(7, squads, GameConfig::smart()).play_out();
        let log = pack(&b.snaps);
        assert_eq!(log.len(), VERSION.len() + b.snaps.len() * BYTES / 3 * 4);
        let back = unpack(&log);
        assert_eq!(back.len(), b.snaps.len());
        for (x, y) in b.snaps.iter().zip(&back) {
            assert!((x.yards - y.yards).abs() < 0.051 && (x.after - y.after).abs() < 0.051);
            assert_eq!(
                (x.concept, x.pass, x.coverage),
                (y.concept, y.pass, y.coverage)
            );
            assert_eq!(
                (x.passer, x.player, x.package, x.down),
                (y.passer, y.player, y.package, y.down)
            );
            assert_eq!((x.rushers, x.doubled), (y.rushers, y.doubled));
            assert_eq!((x.dropped, x.cover), (y.dropped, y.cover));
            assert!((x.separation - y.separation).abs() < 0.051);
            assert!(!x.thrown || x.separation > 0.0, "every throw has one");
            assert_eq!(x.numbers().len(), Snap::FIELDS.len());
            assert!((2..=7).contains(&x.rushers), "every snap has its rush");
        }
        // A log from before coverage was kept still reads.
        let mut old = Vec::new();
        for s in &b.snaps {
            let at = old.len();
            s.write(&mut old);
            old.truncate(at + OLD_BYTES);
        }
        let old = unpack(&crate::saved::base64(&old));
        assert_eq!(old.len(), back.len());
        assert!(old.iter().zip(&back).all(|(o, n)| *o
            == Snap {
                cover: 0,
                separation: 0.0,
                ..*n
            }));
        // What the coverage gave up is what its men were thrown.
        let covered = back.iter().filter(|s| s.cover > 0).count() as u32;
        let targets: u32 = b.players.iter().flatten().map(|l| l.cover_targets).sum();
        assert_eq!(covered, targets);
        for (t, s) in b.stats.iter().enumerate() {
            let of = |f: &dyn Fn(&Snap) -> bool| {
                back.iter()
                    .filter(|s| usize::from(s.team) == t && f(s))
                    .count() as u32
            };
            assert_eq!(of(&|s| s.complete), s.completions);
            assert_eq!(of(&|s| s.sack), s.sacks);
            assert_eq!(of(&|s| s.interception), s.interceptions);
            // A spike is an attempt in the box score, but not a snap here.
            let attempts = of(&|s| s.thrown || s.throwaway);
            assert_eq!(attempts, s.pass_attempts - s.spikes);
        }
    }

    #[test]
    fn every_concept_can_be_drawn_up() {
        use crate::formation::FORMATIONS;
        for (concept, PassConcept { name, .. }) in PASS_CONCEPTS.iter().enumerate() {
            let c = Chalk::draw(0, OffensePlay::Pass { concept });
            assert_eq!(c.offense.len(), 11);
            assert!(c.routes.iter().any(|r| r.read == Some(1)), "{name}: {c:?}");
        }
        for (concept, RunConcept { name, .. }) in RUN_CONCEPTS.iter().enumerate() {
            let play = OffensePlay::Run {
                concept,
                right: true,
            };
            let f = (0..FORMATIONS.len())
                .find(|&f| OffenseCall::legal(&FORMATIONS[f], play))
                .expect("some formation runs it");
            let c = Chalk::draw(f, play);
            assert!(c.run.len() >= 2 && !c.blocks.is_empty(), "{name}: {c:?}");
            assert!(!family(play).is_empty());
        }
    }
}
