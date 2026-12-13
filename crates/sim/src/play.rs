//! One play, from the snap to the whistle.
//!
//! [`Play::new`] lines both sides up from a [`PlaySetup`] (spot, calls,
//! physical profiles) and hands out jobs. [`Play::step`] advances one tick:
//! decisions at 10 Hz (see `agents`), movement, body contact, the ball, then
//! the interactions that change the play's state: snap, handoff, catches,
//! tackles, boundaries. Every random draw comes from the play's own stream, so
//! a play replays exactly from (setup, stream).
//!
//! Phase 1 placeholders, each replaced by the system named in plan §5:
//! - blocks are shed by a per-decision chance scaled by force (Phase 3 engagements);
//! - a catch resolves on first touch with flat odds (Phase 2 contests);
//! - a tackle succeeds by a chance on contact (Phase 4 duels);
//! - the QB reads projected separation (Phase 2 progressions).

use serde::Serialize;

use crate::agents;
use crate::ball::{Ball, BallState, REST_HEIGHT, Trajectory, launch_velocity};
use crate::collide;
use crate::defense::{self, Assignment, Zone, ZoneKind};
use crate::events::{Event, EventKind, Outcome, PlayKind, PlayResult};
use crate::formation::{LINE_DEPTH, OffenseRead};
use crate::math::{Vec2, Vec3, side_sign};
use crate::personnel::{Role, Squad};
use crate::playbook::{
    DefenseCall, OffenseCall, OffensePlay, PASS_CONCEPTS, RUN_CONCEPTS, Route, RouteKind,
};
use crate::players::{DEFENSE, OFFENSE, ON_FIELD, Physical, Players, Position, Side};
use crate::rng::Pcg32;
use crate::units::{
    DECISION_INTERVAL, DT, ENDZONE_DEPTH, FIELD_LENGTH, FIELD_WIDTH, TOTAL_LENGTH, seconds_to_ticks,
};

const SNAP_SPEED: f32 = 14.0;
pub(crate) const RELEASE_HEIGHT: f32 = 2.2;
pub(crate) const CATCH_HEIGHT: f32 = 1.5;
/// Horizontal reach for touching a ball in the air, and the band of heights
/// a player can get his hands to (the top includes a jump).
const REACH: f32 = 0.9;
const REACH_LOW: f32 = 0.25;
const REACH_HIGH: f32 = 2.8;
const TACKLE_RANGE: f32 = 1.0;
const ENGAGE_RANGE: f32 = 1.05;
const DISENGAGE_RANGE: f32 = 1.7;
const HANDOFF_RANGE: f32 = 1.2;
/// A blocked defender can only arm-tackle: his tackle odds scale by this.
const ENGAGED_TACKLE: f32 = 0.25;
/// Chance a rusher in the throwing lane gets a hand on the ball.
const BATTED: f32 = 0.1;
const MAX_PLAY_SECONDS: f32 = 25.0;
/// Goal lines as field x.
pub(crate) const GOAL_OFFENSE: f32 = ENDZONE_DEPTH + FIELD_LENGTH;
pub(crate) const GOAL_DEFENSE: f32 = ENDZONE_DEPTH;

/// Everything needed to run a play: replaying it needs this plus its random stream.
#[derive(Clone, Debug)]
pub struct PlaySetup {
    pub los_x: f32,
    pub ball_y: f32,
    pub offense: OffenseCall,
    pub defense: DefenseCall,
    /// Physical profiles in on-field order.
    pub phys: [Physical; ON_FIELD],
}

impl PlaySetup {
    /// Fills the called personnel from each squad's depth.
    pub fn new(
        los_x: f32,
        ball_y: f32,
        offense: OffenseCall,
        defense: DefenseCall,
        offense_squad: &Squad,
        defense_squad: &Squad,
    ) -> Self {
        let off = offense_squad.fill(&offense.formation().roles());
        let def = defense_squad.fill(&defense.package.roles());
        let mut phys = [off[0]; ON_FIELD];
        phys[..11].copy_from_slice(&off);
        phys[11..].copy_from_slice(&def);
        Self {
            los_x,
            ball_y,
            offense,
            defense,
            phys,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Phase {
    PreSnap,
    /// Shotgun snap in the air; the QB has it at `arrive`.
    Snap {
        arrive: u32,
    },
    /// The QB has the ball behind the line: dropping, reading, handing off.
    Backfield,
    /// A pass in the air (or tipped).
    Air,
    /// Someone is running with the ball after a handoff, catch or interception.
    Run,
    Dead,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlockKind {
    Pass,
    Run,
}

#[derive(Clone, Debug)]
pub(crate) enum Job {
    Qb,
    Route {
        route: Route,
        next: usize,
        start: u32,
    },
    Block {
        kind: BlockKind,
        target: Option<usize>,
        anchor: Vec2,
    },
    /// Designed ball carrier, heading for the mesh.
    Carrier,
    Rush {
        lane: f32,
    },
    Man {
        man: usize,
        cushion: f32,
    },
    Zone(Zone),
    /// Go get the ball in the air.
    PlayBall,
    Pursue,
    /// Block for a teammate with the ball.
    Escort,
    Idle,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PassInfo {
    pub target: Option<usize>,
    pub catch: Vec2,
    pub thrown_at: u32,
    /// Tick the ball reaches its aim point.
    pub arrive_at: u32,
}

/// Static picture of the play for debug overlays.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Diagram {
    pub routes: Vec<RouteLine>,
    pub zones: Vec<ZoneMark>,
    /// (defender, receiver) pairs.
    pub man: Vec<[u8; 2]>,
    pub rushers: Vec<u8>,
    /// (blocker, defender) pairs set at the snap.
    pub blocks: Vec<[u8; 2]>,
    pub run: Option<RunLine>,
}

#[derive(Clone, Debug, Serialize)]
pub struct RouteLine {
    pub player: u8,
    pub kind: &'static str,
    /// Start, then waypoints.
    pub points: Vec<Vec2>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ZoneMark {
    pub player: u8,
    pub kind: ZoneKind,
    pub spot: Vec2,
    pub radius: f32,
}

#[derive(Clone, Debug, Serialize)]
pub struct RunLine {
    pub carrier: u8,
    pub mesh: Vec2,
    pub aim: Vec2,
}

#[derive(Clone, Debug)]
pub struct Play {
    pub setup: PlaySetup,
    pub tick: u32,
    pub phase: Phase,
    pub roles: [Role; ON_FIELD],
    pub players: Players,
    pub ball: Ball,
    pub holder: Option<usize>,
    pub events: Vec<Event>,
    pub result: Option<PlayResult>,
    pub diagram: Diagram,
    pub(crate) rng: Pcg32,
    pub(crate) job: Vec<Job>,
    /// A job switch waiting on the player's reaction time: (tick, job).
    pub(crate) pending: Vec<Option<(u32, Job)>>,
    pub(crate) engaged: Vec<Option<usize>>,
    pub(crate) stun_until: Vec<u32>,
    pub(crate) slip_until: Vec<u32>,
    tackle_ready: Vec<u32>,
    touch_ready: Vec<u32>,
    pub(crate) qb: usize,
    pub(crate) carrier: Option<usize>,
    pub(crate) mesh: Vec2,
    pub(crate) qb_mesh: Vec2,
    pub(crate) aim: Option<Vec2>,
    pub(crate) pocket: Vec2,
    pub(crate) progression: Vec<usize>,
    pub(crate) read_index: usize,
    pub(crate) read_since: u32,
    pub(crate) pass: Option<PassInfo>,
    catch_x: Option<f32>,
    intercepted: bool,
    throwaway: bool,
}

impl Play {
    pub fn new(setup: PlaySetup, mut rng: Pcg32) -> Self {
        let (los_x, ball_y) = (setup.los_x, setup.ball_y);
        let formation = setup.offense.formation();
        let off_roles = formation.roles();
        let off_spots = formation.align(los_x, ball_y);
        let defense = defense::align(
            &setup.defense,
            &off_roles,
            &off_spots,
            los_x,
            ball_y,
            &mut rng,
        );

        let mut roles = [Role::C; ON_FIELD];
        roles[..11].copy_from_slice(&off_roles);
        roles[11..].copy_from_slice(&defense.roles);
        let mut players = Players::default();
        for i in 0..ON_FIELD {
            let spot = if i < 11 {
                off_spots[i]
            } else {
                defense.spots[i - 11]
            };
            players.push(roles[i].position(), setup.phys[i], spot);
        }
        let qb = off_roles
            .iter()
            .position(|&r| r == Role::Qb)
            .expect("formations have a QB");

        let mut play = Self {
            tick: 0,
            phase: Phase::PreSnap,
            roles,
            players,
            ball: Ball::held_at(Vec3::new(los_x, ball_y, REST_HEIGHT)),
            holder: None,
            events: Vec::new(),
            result: None,
            diagram: Diagram::default(),
            rng,
            job: vec![Job::Idle; ON_FIELD],
            pending: vec![None; ON_FIELD],
            engaged: vec![None; ON_FIELD],
            stun_until: vec![0; ON_FIELD],
            slip_until: vec![0; ON_FIELD],
            tackle_ready: vec![0; ON_FIELD],
            touch_ready: vec![0; ON_FIELD],
            qb,
            carrier: None,
            mesh: Vec2::ZERO,
            qb_mesh: Vec2::ZERO,
            aim: None,
            pocket: off_spots[qb],
            progression: Vec::new(),
            read_index: 0,
            read_since: 0,
            pass: None,
            catch_x: None,
            intercepted: false,
            throwaway: false,
            setup,
        };
        play.assign_defense(&defense.jobs);
        let read = OffenseRead::new(&off_roles, &off_spots, los_x, ball_y);
        play.assign_offense(&read);
        play.build_diagram();
        play
    }

    pub fn is_pass(&self) -> bool {
        self.setup.offense.is_pass()
    }

    pub fn is_over(&self) -> bool {
        self.phase == Phase::Dead
    }

    /// Advances one tick. The first call snaps the ball.
    pub fn step(&mut self) {
        if self.phase == Phase::PreSnap {
            self.snap();
        }
        self.tick += 1;
        if self.phase != Phase::Dead && (self.tick - 1).is_multiple_of(DECISION_INTERVAL) {
            agents::think(self);
        }
        self.apply_scales();
        self.players.step(DT);
        collide::resolve(&mut self.players, self.holder);
        let prev_ball = self.ball.pos;
        match self.holder {
            Some(h) => self.ball.pos = self.carry_point(h),
            None => self.ball.step(DT, &mut self.rng),
        }
        if self.phase != Phase::Dead {
            self.interact(prev_ball);
        }
    }

    /// Runs the play to the whistle and returns its result.
    pub fn run(&mut self) -> &PlayResult {
        while self.result.is_none() {
            self.step();
        }
        self.result.as_ref().expect("loop ends on a result")
    }

    pub(crate) fn los_x(&self) -> f32 {
        self.setup.los_x
    }

    pub(crate) fn ball_y(&self) -> f32 {
        self.setup.ball_y
    }

    pub(crate) fn schedule(&mut self, i: usize, delay: (f32, f32), job: Job) {
        let at = self.tick + seconds_to_ticks(self.rng.range(delay.0, delay.1));
        self.pending[i] = Some((at, job));
    }

    fn event(&mut self, kind: EventKind) {
        self.events.push(Event {
            tick: self.tick,
            kind,
        });
    }

    // ---- Setup ----

    fn assign_defense(&mut self, jobs: &[Assignment; 11]) {
        for (k, job) in jobs.iter().enumerate() {
            let i = 11 + k;
            let me = self.players.pos[i];
            self.job[i] = match *job {
                Assignment::Rush => {
                    let dy = me.y - self.ball_y();
                    let lane = if dy.abs() < 1.5 {
                        if self.rng.chance(0.5) { 1.0 } else { -1.0 }
                    } else {
                        side_sign(dy)
                    };
                    Job::Rush { lane }
                }
                Assignment::Man(r) => Job::Man {
                    man: r,
                    cushion: (me.x - self.players.pos[r].x).max(1.0),
                },
                Assignment::Zone(z) => Job::Zone(z),
            };
        }
    }

    fn assign_offense(&mut self, read: &OffenseRead) {
        let (los, ball_y) = (self.los_x(), self.ball_y());
        let under_center = self.setup.offense.formation().under_center;
        self.job[self.qb] = Job::Qb;
        match self.setup.offense.play {
            OffensePlay::Pass { concept } => {
                let c = &PASS_CONCEPTS[concept];
                let strong = read.strong_index();
                for (side, list) in read.sides.iter().enumerate() {
                    let routes = if side == strong { &c.strong } else { &c.weak };
                    let outside = if side == 1 { 1.0 } else { -1.0 };
                    for (n, &r) in list.iter().enumerate() {
                        self.give_route(
                            r,
                            routes.get(n).copied().unwrap_or(RouteKind::Hitch),
                            outside,
                        );
                    }
                }
                for (n, &b) in read.backs.iter().enumerate() {
                    let kind = if n == 0 { c.back } else { RouteKind::Block };
                    let dy = self.players.pos[b].y - ball_y;
                    let outside = if dy.abs() > 0.5 {
                        side_sign(dy)
                    } else {
                        -read.strong
                    };
                    self.give_route(b, kind, outside);
                }
                for i in OFFENSE.filter(|&i| self.roles[i].is_lineman()) {
                    self.job[i] = Job::Block {
                        kind: BlockKind::Pass,
                        target: None,
                        anchor: self.players.pos[i] + Vec2::new(-1.5, 0.0),
                    };
                }
                let depth = if under_center {
                    c.drop
                } else {
                    c.drop.max(6.0)
                };
                self.pocket = Vec2::new(los - depth, ball_y);
                self.progression = c
                    .progression
                    .iter()
                    .filter_map(|read_spec| {
                        use crate::playbook::Read;
                        match *read_spec {
                            Read::Strong(n) => read.sides[strong].get(usize::from(n)).copied(),
                            Read::Weak(n) => read.sides[1 - strong].get(usize::from(n)).copied(),
                            Read::Back => read.backs.first().copied(),
                        }
                    })
                    .filter(|&r| matches!(self.job[r], Job::Route { .. }))
                    .collect();
                let blockers: Vec<usize> = OFFENSE
                    .filter(|&i| matches!(self.job[i], Job::Block { .. }))
                    .collect();
                let rushers: Vec<usize> = DEFENSE
                    .filter(|&d| matches!(self.job[d], Job::Rush { .. }))
                    .collect();
                self.match_blocks(&blockers, &rushers, |_, _| 0.0);
            }
            OffensePlay::Run { concept, right } => {
                let side = if right { 1.0 } else { -1.0 };
                let aim = Vec2::new(los + 1.0, ball_y + side * RUN_CONCEPTS[concept].aim);
                let carrier = OFFENSE
                    .clone()
                    .find(|&i| self.roles[i] == Role::Rb)
                    .expect("formations have an RB");
                let qb_spot = self.players.pos[self.qb];
                if under_center {
                    self.mesh = Vec2::new(los - 4.2, ball_y + side * 0.9);
                    self.qb_mesh = Vec2::new(los - 3.6, ball_y + side * 0.25);
                } else {
                    // The back takes the ball at the QB's hip on his own side, then
                    // cuts to the aiming point.
                    let rb_side = side_sign(self.players.pos[carrier].y - qb_spot.y);
                    self.mesh = qb_spot + Vec2::new(0.7, rb_side * 0.7);
                    self.qb_mesh = qb_spot;
                }
                self.aim = Some(aim);
                self.carrier = Some(carrier);
                self.job[carrier] = Job::Carrier;
                let blockers: Vec<usize> =
                    OFFENSE.filter(|&i| i != self.qb && i != carrier).collect();
                for &b in &blockers {
                    self.job[b] = Job::Block {
                        kind: BlockKind::Run,
                        target: None,
                        anchor: self.players.pos[b],
                    };
                }
                let defenders: Vec<usize> = DEFENSE.collect();
                self.match_blocks(&blockers, &defenders, |play, (b, d)| {
                    let wide = matches!(play.roles[b], Role::X | Role::Z | Role::H | Role::A);
                    match (wide, play.players.position[d]) {
                        (false, Position::Cb | Position::S) => 10.0,
                        (true, Position::Dl | Position::Lb) => 10.0,
                        _ => 0.0,
                    }
                });
            }
        }
    }

    fn give_route(&mut self, r: usize, kind: RouteKind, outside: f32) {
        let start = self.players.pos[r];
        self.job[r] = if kind == RouteKind::Block {
            Job::Block {
                kind: BlockKind::Pass,
                target: None,
                anchor: start + Vec2::new(-0.5, 0.0),
            }
        } else {
            Job::Route {
                route: Route::build(kind, start, outside, self.los_x()),
                next: 0,
                start: seconds_to_ticks(kind.release_delay()),
            }
        };
    }

    /// Pairs blockers with defenders, closest (plus `penalty`) first, one each.
    fn match_blocks(
        &mut self,
        blockers: &[usize],
        defenders: &[usize],
        penalty: impl Fn(&Self, (usize, usize)) -> f32,
    ) {
        let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
        for &b in blockers {
            for &d in defenders {
                let cost =
                    self.players.pos[b].distance(self.players.pos[d]) + penalty(self, (b, d));
                pairs.push((cost, b, d));
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut b_used, mut d_used) = ([false; ON_FIELD], [false; ON_FIELD]);
        for (_, b, d) in pairs {
            if b_used[b] || d_used[d] {
                continue;
            }
            b_used[b] = true;
            d_used[d] = true;
            if let Job::Block { target, .. } = &mut self.job[b] {
                *target = Some(d);
            }
        }
    }

    fn build_diagram(&mut self) {
        let mut d = Diagram::default();
        for (i, job) in self.job.iter().enumerate() {
            let p = i as u8;
            match job {
                Job::Route { route, .. } => d.routes.push(RouteLine {
                    player: p,
                    kind: route.kind.label(),
                    points: core::iter::once(route.start)
                        .chain(route.points.iter().copied())
                        .collect(),
                }),
                Job::Zone(z) => d.zones.push(ZoneMark {
                    player: p,
                    kind: z.kind,
                    spot: z.spot,
                    radius: z.radius,
                }),
                Job::Man { man, .. } => d.man.push([p, *man as u8]),
                Job::Rush { .. } => d.rushers.push(p),
                Job::Block {
                    target: Some(t), ..
                } => d.blocks.push([p, *t as u8]),
                _ => {}
            }
        }
        d.run = match (self.carrier, self.aim) {
            (Some(c), Some(aim)) => Some(RunLine {
                carrier: c as u8,
                mesh: self.mesh,
                aim,
            }),
            _ => None,
        };
        self.diagram = d;
    }

    // ---- Per tick ----

    fn snap(&mut self) {
        self.event(EventKind::Snap);
        if self.setup.offense.formation().under_center {
            self.holder = Some(self.qb);
            self.phase = Phase::Backfield;
            return;
        }
        let from = Vec3::new(self.los_x() - LINE_DEPTH * 0.5, self.ball_y(), 0.35);
        let to = (self.players.pos[self.qb] + Vec2::new(0.3, 0.0)).extend(1.3);
        let ticks = seconds_to_ticks((to - from).length() / SNAP_SPEED).max(1);
        self.ball.pos = from;
        self.ball
            .launch(launch_velocity(from, to, ticks as f32 * DT));
        self.phase = Phase::Snap { arrive: ticks };
    }

    fn apply_scales(&mut self) {
        for i in 0..ON_FIELD {
            let (speed, accel) = if self.tick < self.stun_until[i] {
                (0.6, 0.35)
            } else if self.engaged[i].is_some() {
                (0.4, 0.8)
            } else {
                (1.0, 1.0)
            };
            self.players.speed_scale[i] = speed;
            self.players.accel_scale[i] = accel;
        }
    }

    fn carry_point(&self, h: usize) -> Vec3 {
        let facing = self.players.vel[h].normalized_or_zero();
        let height = if self.phase == Phase::Backfield && h == self.qb {
            1.5
        } else {
            1.1
        };
        (self.players.pos[h] + facing * 0.3).extend(height)
    }

    fn interact(&mut self, prev_ball: Vec3) {
        match self.phase {
            Phase::Snap { arrive } if self.tick >= arrive => {
                self.holder = Some(self.qb);
                self.phase = Phase::Backfield;
            }
            Phase::Backfield => {
                if let (false, Some(c)) = (self.is_pass(), self.carrier) {
                    let close =
                        self.players.pos[c].distance(self.players.pos[self.qb]) < HANDOFF_RANGE;
                    if close && self.tick >= 6 {
                        self.handoff(c);
                    } else if self.tick >= seconds_to_ticks(3.0) {
                        // The back never got there: the QB keeps it.
                        self.phase = Phase::Run;
                    }
                }
                if let Some(h) = self.holder {
                    self.check_boundaries(h);
                    if self.phase != Phase::Dead {
                        self.check_tackles(h);
                    }
                }
            }
            Phase::Air => {
                self.check_catch(prev_ball);
                if self.phase == Phase::Air && self.ball.state == BallState::Loose {
                    self.event(EventKind::Incomplete);
                    self.finish(Outcome::Incomplete, Vec2::new(self.los_x(), self.ball_y()));
                }
            }
            Phase::Run => {
                if let Some(h) = self.holder {
                    self.check_boundaries(h);
                    if self.phase != Phase::Dead {
                        self.check_tackles(h);
                    }
                }
            }
            _ => {}
        }
        if self.phase != Phase::Dead {
            self.update_engagements();
            if self.tick as f32 * DT >= MAX_PLAY_SECONDS {
                self.event(EventKind::Whistle);
                let spot = self
                    .holder
                    .map_or(Vec2::new(self.los_x(), self.ball_y()), |h| {
                        self.players.pos[h]
                    });
                self.finish(Outcome::Whistle, spot);
            }
        }
    }

    fn handoff(&mut self, c: usize) {
        self.holder = Some(c);
        self.phase = Phase::Run;
        self.event(EventKind::Handoff {
            from: self.qb as u8,
            to: c as u8,
        });
        self.job[self.qb] = Job::Idle;
        for d in DEFENSE {
            let delay = match self.players.position[d] {
                Position::Dl => (0.15, 0.35),
                Position::Lb => (0.25, 0.5),
                _ => (0.45, 0.9),
            };
            self.schedule(d, delay, Job::Pursue);
        }
    }

    fn check_boundaries(&mut self, h: usize) {
        let p = self.players.pos[h];
        let side = Side::of(h);
        let crossed = match side {
            Side::Offense => p.x >= GOAL_OFFENSE,
            Side::Defense => p.x <= GOAL_DEFENSE,
        };
        if crossed {
            self.event(EventKind::Touchdown { carrier: h as u8 });
            self.finish(Outcome::Touchdown, p);
            return;
        }
        let out = p.y < 0.0 || p.y > FIELD_WIDTH || p.x < 0.0 || p.x > TOTAL_LENGTH;
        if out {
            let spot = Vec2::new(p.x.clamp(0.0, TOTAL_LENGTH), p.y.clamp(0.0, FIELD_WIDTH));
            self.event(EventKind::OutOfBounds { carrier: h as u8 });
            if side == Side::Offense && spot.x <= GOAL_DEFENSE {
                self.event(EventKind::Safety { carrier: h as u8 });
                self.finish(Outcome::Safety, spot);
            } else {
                self.finish(Outcome::OutOfBounds, spot);
            }
        }
    }

    fn check_tackles(&mut self, h: usize) {
        let me = self.players.pos[h];
        let carrier_momentum = self.players.phys[h].mass * self.players.vel[h].length();
        for d in Side::of(h).opponents() {
            if self.tick < self.tackle_ready[d]
                || self.tick < self.stun_until[d]
                || self.players.pos[d].distance(me) > TACKLE_RANGE
            {
                continue;
            }
            let in_pocket = self.phase == Phase::Backfield;
            let mut chance = if in_pocket { 0.8 } else { 0.68 };
            let momentum = self.players.phys[d].mass * self.players.vel[d].length();
            chance += 0.12 * (momentum - carrier_momentum) / (momentum + carrier_momentum + 1.0);
            if self.engaged[d].is_some() {
                chance *= ENGAGED_TACKLE;
            }
            if self.rng.chance(chance) {
                self.tackled(h, d);
                return;
            }
            self.event(EventKind::MissedTackle {
                carrier: h as u8,
                defender: d as u8,
            });
            self.stun_until[d] = self.tick + seconds_to_ticks(0.5);
            self.tackle_ready[d] = self.tick + seconds_to_ticks(0.8);
        }
    }

    fn tackled(&mut self, h: usize, d: usize) {
        let spot = self.players.pos[h];
        let offense_carrier = Side::of(h) == Side::Offense;
        if offense_carrier && self.is_pass() && self.phase == Phase::Backfield && h == self.qb {
            self.event(EventKind::Sack {
                passer: h as u8,
                by: d as u8,
            });
            if spot.x <= GOAL_DEFENSE {
                self.event(EventKind::Safety { carrier: h as u8 });
                self.finish(Outcome::Safety, spot);
            } else {
                self.finish(Outcome::Sack, spot);
            }
            return;
        }
        self.event(EventKind::Tackle {
            carrier: h as u8,
            tackler: d as u8,
        });
        if offense_carrier && spot.x <= GOAL_DEFENSE {
            self.event(EventKind::Safety { carrier: h as u8 });
            self.finish(Outcome::Safety, spot);
        } else {
            self.finish(Outcome::Tackle, spot);
        }
    }

    /// Finds the first player whose hands the ball passed through this tick.
    fn check_catch(&mut self, prev: Vec3) {
        let (a, b) = (prev, self.ball.pos);
        let seg = (b - a).xy();
        let seg_sq = seg.length_sq();
        let mut best: Option<(f32, usize)> = None;
        for i in 0..ON_FIELD {
            if i == self.qb || self.roles[i].is_lineman() || self.tick < self.touch_ready[i] {
                continue;
            }
            let p = self.players.pos[i];
            let s = if seg_sq > 1e-9 {
                ((p - a.xy()).dot(seg) / seg_sq).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let q = a + (b - a) * s;
            let d = q.xy().distance(p);
            if d < REACH
                && (REACH_LOW..=REACH_HIGH).contains(&q.z)
                && best.is_none_or(|(bd, _)| d < bd)
            {
                best = Some((d, i));
            }
        }
        if let Some((_, i)) = best {
            self.contact(i);
        }
    }

    fn contact(&mut self, i: usize) {
        let ball = self.ball.pos;
        let side = Side::of(i);
        let contested = side
            .opponents()
            .any(|j| self.players.pos[j].distance(ball.xy()) < 1.0);
        if side == Side::Offense {
            let targeted = self.pass.is_some_and(|p| p.target == Some(i));
            let chance = if targeted { 0.9 } else { 0.7 } - if contested { 0.25 } else { 0.0 };
            if self.rng.chance(chance) {
                self.catch(i);
            } else {
                self.event(EventKind::Drop { player: i as u8 });
                self.deflect(i);
            }
            return;
        }
        // Placeholder odds until Phase 2's catch contests. A defender near
        // the passer only gets a hand up in time now and then; downfield, a
        // first touch is an interception, a breakup, or a ball that gets past him.
        let at_the_line =
            self.ball.vel.z > 0.0 && ball.xy().distance(self.players.pos[self.qb]) < 4.0;
        let roll = self.rng.next_f32();
        let (pick, breakup) = if at_the_line {
            (0.0, BATTED)
        } else if contested {
            (0.1, 0.45)
        } else {
            (0.18, 0.4)
        };
        if roll < pick {
            self.intercept(i);
        } else if roll < pick + breakup {
            let player = i as u8;
            self.event(if at_the_line {
                EventKind::Batted { player }
            } else {
                EventKind::Breakup { player }
            });
            self.deflect(i);
        } else {
            self.touch_ready[i] = self.tick + seconds_to_ticks(1.0);
        }
    }

    fn catch(&mut self, i: usize) {
        let at = self.ball.pos.xy();
        let in_bounds = (0.0..=FIELD_WIDTH).contains(&at.y) && (0.0..=TOTAL_LENGTH).contains(&at.x);
        if !in_bounds {
            self.event(EventKind::Incomplete);
            self.finish(Outcome::Incomplete, Vec2::new(self.los_x(), self.ball_y()));
            return;
        }
        self.holder = Some(i);
        self.phase = Phase::Run;
        self.catch_x = Some(at.x);
        self.event(EventKind::Catch { player: i as u8 });
        for d in DEFENSE {
            self.schedule(d, (0.1, 0.4), Job::Pursue);
        }
        for o in OFFENSE.filter(|&o| o != i) {
            self.job[o] = if o == self.qb { Job::Idle } else { Job::Escort };
            self.pending[o] = None;
        }
    }

    fn intercept(&mut self, i: usize) {
        self.holder = Some(i);
        self.phase = Phase::Run;
        self.intercepted = true;
        self.event(EventKind::Interception { player: i as u8 });
        for o in OFFENSE {
            self.schedule(o, (0.3, 0.7), Job::Pursue);
        }
        for d in DEFENSE.filter(|&d| d != i) {
            self.job[d] = Job::Escort;
            self.pending[d] = None;
        }
        self.engaged.fill(None);
    }

    /// The ball glances off player `i` and stays live.
    fn deflect(&mut self, i: usize) {
        self.touch_ready[i] = self.tick + seconds_to_ticks(0.5);
        let spin = self.rng.range(-1.2, 1.2);
        let horizontal = self.ball.vel.xy().rotated(spin) * 0.25;
        let up = self.rng.range(1.0, 3.5);
        self.ball.launch(horizontal.extend(up));
    }

    fn update_engagements(&mut self) {
        for i in 0..ON_FIELD {
            if let Some(j) = self.engaged[i]
                && (self.players.pos[i].distance(self.players.pos[j]) > DISENGAGE_RANGE
                    || self.holder == Some(i)
                    || self.holder == Some(j))
            {
                self.engaged[i] = None;
                self.engaged[j] = None;
            }
        }
        for b in OFFENSE {
            let Job::Block {
                target: Some(d), ..
            } = self.job[b]
            else {
                continue;
            };
            let free = self.engaged[b].is_none()
                && self.engaged[d].is_none()
                && self.tick >= self.stun_until[b]
                && self.tick >= self.slip_until[d]
                && self.holder != Some(d);
            if free && self.players.pos[b].distance(self.players.pos[d]) < ENGAGE_RANGE {
                self.engaged[b] = Some(d);
                self.engaged[d] = Some(b);
            }
        }
    }

    // ---- Called by agents ----

    pub(crate) fn throw(&mut self, target: usize, catch: Vec2) {
        let from = self.players.pos[self.qb].extend(RELEASE_HEIGHT);
        let distance = from.xy().distance(catch);
        let sigma = 0.25 + 0.012 * distance;
        let aim = Vec3::new(
            catch.x + self.rng.normal() * sigma,
            catch.y + self.rng.normal() * sigma,
            (CATCH_HEIGHT + self.rng.normal() * 0.25).clamp(0.7, 2.4),
        );
        let trajectory = trajectory_for(distance);
        let flight = trajectory.flight_time(from.xy().distance(aim.xy()));
        self.release(from, aim, flight, Some(target));
        self.event(EventKind::Throw {
            passer: self.qb as u8,
            target: Some(target as u8),
            x: aim.x,
            y: aim.y,
            z: aim.z,
            trajectory: match trajectory {
                Trajectory::Bullet => "bullet",
                Trajectory::Touch => "touch",
                Trajectory::Lob => "lob",
            },
        });
        self.job[target] = Job::PlayBall;
        self.pending[target] = None;
        for d in DEFENSE {
            let (delay, job) = match self.job[d] {
                Job::Man { man, .. } if man == target => ((0.1, 0.3), Job::PlayBall),
                Job::Man { .. } | Job::Zone(_) => ((0.25, 0.55), Job::PlayBall),
                _ => ((0.4, 0.8), Job::Pursue),
            };
            self.schedule(d, delay, job);
        }
    }

    pub(crate) fn throw_away(&mut self) {
        let me = self.players.pos[self.qb];
        let from = me.extend(RELEASE_HEIGHT);
        let y = if me.y < FIELD_WIDTH / 2.0 {
            -3.0
        } else {
            FIELD_WIDTH + 3.0
        };
        let aim = Vec3::new(me.x + 8.0, y, 1.0);
        let flight = Trajectory::Touch.flight_time(from.xy().distance(aim.xy()));
        self.release(from, aim, flight, None);
        self.throwaway = true;
        self.event(EventKind::ThrowAway {
            passer: self.qb as u8,
        });
        for d in DEFENSE {
            self.schedule(d, (0.4, 0.8), Job::Pursue);
        }
    }

    fn release(&mut self, from: Vec3, aim: Vec3, flight: f32, target: Option<usize>) {
        self.ball.pos = from;
        self.ball.launch(launch_velocity(from, aim, flight));
        self.holder = None;
        self.phase = Phase::Air;
        self.pass = Some(PassInfo {
            target,
            catch: aim.xy(),
            thrown_at: self.tick,
            arrive_at: self.tick + seconds_to_ticks(flight),
        });
    }

    pub(crate) fn shed(&mut self, d: usize, b: usize) {
        self.engaged[d] = None;
        self.engaged[b] = None;
        self.stun_until[b] = self.tick + seconds_to_ticks(0.6);
        self.slip_until[d] = self.tick + seconds_to_ticks(0.4);
        self.event(EventKind::Shed {
            player: d as u8,
            blocker: b as u8,
        });
    }

    // ---- Result ----

    fn finish(&mut self, outcome: Outcome, spot: Vec2) {
        let los = self.los_x();
        let outcome = if self.intercepted {
            Outcome::Interception
        } else {
            outcome
        };
        let defensive_td = self.intercepted && spot.x <= GOAL_DEFENSE;
        let yards = match outcome {
            Outcome::Incomplete | Outcome::Interception => 0.0,
            Outcome::Touchdown => GOAL_OFFENSE - los,
            _ => spot.x - los,
        };
        let completion = self.catch_x.filter(|_| !self.intercepted);
        self.result = Some(PlayResult {
            kind: if self.is_pass() {
                PlayKind::Pass
            } else {
                PlayKind::Run
            },
            outcome,
            yards,
            spot_x: spot.x,
            spot_y: spot.y,
            ticks: self.tick,
            time_to_throw: self.pass.map(|p| p.thrown_at as f32 * DT),
            air_yards: completion.map(|c| c.min(GOAL_OFFENSE) - los),
            yac: completion.map(|c| spot.x.min(GOAL_OFFENSE) - c.min(GOAL_OFFENSE)),
            target: self.pass.and_then(|p| p.target).map(|t| t as u8),
            carrier: self.holder.map(|h| h as u8),
            throwaway: self.throwaway,
            defensive_td,
        });
        self.phase = Phase::Dead;
        self.players.goal.fill(None);
    }

    /// One line describing how the play ended, for logs and the viewer.
    pub fn summary(&self) -> Option<String> {
        let r = self.result.as_ref()?;
        let who = |i: Option<u8>| i.map_or("?", |i| self.roles[usize::from(i)].label());
        let yards = |y: f32| {
            let n = y.round() as i32;
            match n {
                0 => "no gain".to_string(),
                1 | -1 => format!("{n} yard"),
                _ => format!("{n} yards"),
            }
        };
        Some(match r.outcome {
            Outcome::Interception if r.defensive_td => {
                format!(
                    "Intercepted by {}, returned for a touchdown",
                    who(r.carrier)
                )
            }
            Outcome::Interception => format!("Intercepted by {}", who(r.carrier)),
            Outcome::Incomplete if r.throwaway => "Thrown away".to_string(),
            Outcome::Incomplete => format!("Pass to {} incomplete", who(r.target)),
            Outcome::Sack => {
                let by = self.events.iter().rev().find_map(|e| match e.kind {
                    EventKind::Sack { by, .. } => Some(by),
                    _ => None,
                });
                format!("Sacked by {} for {}", who(by), yards(r.yards))
            }
            Outcome::Safety => "Safety".to_string(),
            _ => {
                let finish = match r.outcome {
                    Outcome::Touchdown => ", touchdown".to_string(),
                    Outcome::OutOfBounds => ", out of bounds".to_string(),
                    _ => String::new(),
                };
                if r.is_completion() {
                    format!(
                        "Pass to {} complete for {}{finish}",
                        who(r.carrier),
                        yards(r.yards)
                    )
                } else {
                    format!("{} runs for {}{finish}", who(r.carrier), yards(r.yards))
                }
            }
        })
    }
}

/// Phase 1 trajectory pick by distance; the Phase 2 solver will also clear defenders.
pub(crate) fn trajectory_for(distance: f32) -> Trajectory {
    if distance < 12.0 {
        Trajectory::Bullet
    } else if distance < 28.0 {
        Trajectory::Touch
    } else {
        Trajectory::Lob
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::yard_line_to_x;

    fn setup(seed: u64) -> (PlaySetup, Pcg32) {
        let mut rng = Pcg32::derive(seed, 0);
        let squads = [Squad::placeholder(&mut rng), Squad::placeholder(&mut rng)];
        let offense = OffenseCall::uniform(&mut rng);
        let defense = DefenseCall::uniform(offense.formation().personnel, &mut rng);
        let setup = PlaySetup::new(
            yard_line_to_x(30.0),
            FIELD_WIDTH / 2.0,
            offense,
            defense,
            &squads[0],
            &squads[1],
        );
        (setup, rng)
    }

    #[test]
    fn plays_end_and_replay_identically() {
        for seed in 0..200 {
            let (s, rng) = setup(seed);
            let mut a = Play::new(s.clone(), rng.clone());
            let mut b = Play::new(s, rng);
            let ra = a.run().clone();
            let rb = b.run().clone();
            assert_eq!(ra, rb, "seed {seed}");
            assert_eq!(a.events, b.events);
            assert!(
                ra.ticks < seconds_to_ticks(MAX_PLAY_SECONDS),
                "seed {seed} hit the time limit"
            );
        }
    }

    #[test]
    fn pass_plays_throw_or_sack_and_runs_hand_off() {
        let (mut runs, mut handoffs) = (0, 0);
        for seed in 0..200 {
            let (s, rng) = setup(seed);
            let mut p = Play::new(s, rng);
            let r = p.run().clone();
            let has = |f: fn(&EventKind) -> bool| p.events.iter().any(|e| f(&e.kind));
            match r.kind {
                PlayKind::Pass => assert!(
                    has(|k| matches!(k, EventKind::Throw { .. } | EventKind::ThrowAway { .. }))
                        || r.outcome == Outcome::Sack
                        || r.outcome == Outcome::Safety,
                    "seed {seed}: {r:?}"
                ),
                PlayKind::Run => {
                    // Penetration can blow up the mesh, but that should be rare.
                    runs += 1;
                    handoffs += usize::from(has(|k| matches!(k, EventKind::Handoff { .. })));
                }
            }
        }
        assert!(
            handoffs * 100 >= runs * 95,
            "{handoffs} handoffs in {runs} runs"
        );
    }
}
