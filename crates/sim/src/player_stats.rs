//! Per-player box-score lines, credited from each play's events and result.
//!
//! [`credit`] reads one finished play. Who did what comes from the events
//! (the passer from `Throw`, the ball carrier from the first `Handoff` or
//! `Pitch`, tacklers from `Tackle` and `Sack`, and so on); yardage comes from
//! the [`PlayResult`], so a player's yards add up to his team's.
//!
//! Conventions:
//! - Pass yards and receiving yards are the play's yards on a completion;
//!   sack yards aren't charged to passing (as in the team line).
//! - A tackle for loss is a tackle of an offensive ball carrier on a play
//!   from scrimmage that lost yards; a sack counts as one too.
//! - Coverage: a throw counts against the defender who was playing its
//!   target man-to-man when it was thrown, or else the nearest to him when
//!   it got there (within 10 yards; `Play::arrive`), whoever makes the
//!   tackle. Every defender not rushing has a coverage snap.
//! - Pass defenses are breakups, punch-outs and interceptions.
//! - An offensive lineman has a pass block on every dropback and a run
//!   block on every run; he loses it if a defender beats him within
//!   `RUSH_WIN_WINDOW`. A pressure or a sack is charged to the last lineman
//!   its rusher beat (to nobody if he came free).
//! - Special-teams tackles count as tackles.
//! - A 2-point try counts only as a snap (as in the team line).

use serde::{Deserialize, Serialize};

use crate::events::{EventKind, Outcome, PlayKind, PlayResult};
use crate::kicking::{KickKind, KickOutcome};
use crate::personnel::Role;
use crate::play::{Play, RUSH_WIN_WINDOW};
use crate::players::{DEFENSE, ON_FIELD, Position};
use crate::units::TICK_HZ;

/// Zero fields are left out of the JSON (most of a line is zeros).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerLine {
    #[serde(skip_serializing_if = "zero")]
    pub id: u32,
    pub position: Option<Position>,
    /// Games with at least one snap (1 in a single game's line).
    #[serde(skip_serializing_if = "zero")]
    pub games: u32,
    #[serde(skip_serializing_if = "zero")]
    pub snaps_offense: u32,
    #[serde(skip_serializing_if = "zero")]
    pub snaps_defense: u32,
    #[serde(skip_serializing_if = "zero")]
    pub snaps_special: u32,
    #[serde(skip_serializing_if = "zero")]
    pub pass_attempts: u32,
    #[serde(skip_serializing_if = "zero")]
    pub completions: u32,
    #[serde(skip_serializing_if = "zero")]
    pub pass_yards: f32,
    #[serde(skip_serializing_if = "zero")]
    pub pass_tds: u32,
    #[serde(skip_serializing_if = "zero")]
    pub interceptions_thrown: u32,
    #[serde(skip_serializing_if = "zero")]
    pub sacked: u32,
    #[serde(skip_serializing_if = "zero")]
    pub rushes: u32,
    #[serde(skip_serializing_if = "zero")]
    pub rush_yards: f32,
    #[serde(skip_serializing_if = "zero")]
    pub rush_tds: u32,
    #[serde(skip_serializing_if = "zero")]
    pub rush_long: f32,
    /// Rushing yards before a defender touched him.
    #[serde(skip_serializing_if = "zero")]
    pub rush_before: f32,
    /// Dropbacks a passer ran with past where he could throw, counted in
    /// his rushes too.
    #[serde(skip_serializing_if = "zero")]
    pub scrambles: u32,
    #[serde(skip_serializing_if = "zero")]
    pub scramble_yards: f32,
    #[serde(skip_serializing_if = "zero")]
    pub fumbles: u32,
    #[serde(skip_serializing_if = "zero")]
    pub fumbles_lost: u32,
    #[serde(skip_serializing_if = "zero")]
    pub targets: u32,
    #[serde(skip_serializing_if = "zero")]
    pub receptions: u32,
    #[serde(skip_serializing_if = "zero")]
    pub receiving_yards: f32,
    #[serde(skip_serializing_if = "zero")]
    pub receiving_tds: u32,
    #[serde(skip_serializing_if = "zero")]
    pub receiving_long: f32,
    #[serde(skip_serializing_if = "zero")]
    pub yards_after_catch: f32,
    #[serde(skip_serializing_if = "zero")]
    pub drops: u32,
    /// An offensive lineman's snaps pass blocking, and how many he lost
    /// (beaten within 2.5 s).
    #[serde(skip_serializing_if = "zero")]
    pub pass_blocks: u32,
    #[serde(skip_serializing_if = "zero")]
    pub pass_blocks_lost: u32,
    /// And run blocking (his man shed him within 2.5 s).
    #[serde(skip_serializing_if = "zero")]
    pub run_blocks: u32,
    #[serde(skip_serializing_if = "zero")]
    pub run_blocks_lost: u32,
    /// Pressures and sacks by a rusher who had beaten him.
    #[serde(skip_serializing_if = "zero")]
    pub pressures_allowed: u32,
    #[serde(skip_serializing_if = "zero")]
    pub sacks_allowed: u32,
    #[serde(skip_serializing_if = "zero")]
    pub tackles: u32,
    #[serde(skip_serializing_if = "zero")]
    pub tackles_for_loss: u32,
    #[serde(skip_serializing_if = "zero")]
    pub sacks: u32,
    #[serde(skip_serializing_if = "zero")]
    pub pressures: u32,
    /// Snaps he rushed the passer, how many he beat his block on within
    /// 2.5 s, and how many he was double-teamed on.
    #[serde(skip_serializing_if = "zero")]
    pub pass_rushes: u32,
    #[serde(skip_serializing_if = "zero")]
    pub rush_wins: u32,
    #[serde(skip_serializing_if = "zero")]
    pub doubled: u32,
    #[serde(skip_serializing_if = "zero")]
    pub interceptions: u32,
    #[serde(skip_serializing_if = "zero")]
    pub passes_defended: u32,
    /// Pass plays he dropped into coverage on, and the throws at the man he
    /// had (`PlayResult::cover`), with what came of them.
    #[serde(skip_serializing_if = "zero")]
    pub coverage_snaps: u32,
    #[serde(skip_serializing_if = "zero")]
    pub cover_targets: u32,
    #[serde(skip_serializing_if = "zero")]
    pub cover_catches: u32,
    #[serde(skip_serializing_if = "zero")]
    pub cover_yards: f32,
    #[serde(skip_serializing_if = "zero")]
    pub cover_tds: u32,
    /// Throws at his man that were picked off, by him or anyone.
    #[serde(skip_serializing_if = "zero")]
    pub cover_interceptions: u32,
    /// Yards he gave up fewer than an average defender at his position
    /// would have on his coverage snaps (`EXPECTED`); negative for more.
    #[serde(skip_serializing_if = "zero")]
    pub cover_saved: f32,
    #[serde(skip_serializing_if = "zero")]
    pub forced_fumbles: u32,
    #[serde(skip_serializing_if = "zero")]
    pub fumble_recoveries: u32,
    #[serde(skip_serializing_if = "zero")]
    pub defensive_tds: u32,
    #[serde(skip_serializing_if = "zero")]
    pub fg_attempts: u32,
    #[serde(skip_serializing_if = "zero")]
    pub fg_made: u32,
    #[serde(skip_serializing_if = "zero")]
    pub fg_long: f32,
    #[serde(skip_serializing_if = "zero")]
    pub xp_attempts: u32,
    #[serde(skip_serializing_if = "zero")]
    pub xp_made: u32,
    #[serde(skip_serializing_if = "zero")]
    pub punts: u32,
    #[serde(skip_serializing_if = "zero")]
    pub punt_yards: f32,
    #[serde(skip_serializing_if = "zero")]
    pub kick_returns: u32,
    #[serde(skip_serializing_if = "zero")]
    pub kick_return_yards: f32,
    #[serde(skip_serializing_if = "zero")]
    pub punt_returns: u32,
    #[serde(skip_serializing_if = "zero")]
    pub punt_return_yards: f32,
    #[serde(skip_serializing_if = "zero")]
    pub return_tds: u32,
}

impl PlayerLine {
    pub fn new(id: u32, position: Position) -> Self {
        Self {
            id,
            position: Some(position),
            ..Self::default()
        }
    }

    pub fn snaps(&self) -> u32 {
        self.snaps_offense + self.snaps_defense + self.snaps_special
    }

    pub fn touchdowns(&self) -> u32 {
        self.pass_tds + self.rush_tds + self.receiving_tds + self.defensive_tds + self.return_tds
    }

    /// Scrimmage yards: rushing plus receiving.
    pub fn scrimmage_yards(&self) -> f32 {
        self.rush_yards + self.receiving_yards
    }

    /// NFL passer rating (0–158.3), or `None` without an attempt.
    pub fn passer_rating(&self) -> Option<f32> {
        rating(
            self.pass_attempts,
            self.completions,
            self.pass_yards,
            self.pass_tds,
            self.interceptions_thrown,
        )
    }

    /// The passer rating on throws at the man he was covering, or `None`
    /// without one.
    pub fn rating_against(&self) -> Option<f32> {
        rating(
            self.cover_targets,
            self.cover_catches,
            self.cover_yards,
            self.cover_tds,
            self.cover_interceptions,
        )
    }

    /// Adds another line (a later game) into this one.
    pub fn add(&mut self, o: &PlayerLine) {
        if self.position.is_none() {
            self.position = o.position;
        }
        self.games += o.games;
        self.snaps_offense += o.snaps_offense;
        self.snaps_defense += o.snaps_defense;
        self.snaps_special += o.snaps_special;
        self.pass_attempts += o.pass_attempts;
        self.completions += o.completions;
        self.pass_yards += o.pass_yards;
        self.pass_tds += o.pass_tds;
        self.interceptions_thrown += o.interceptions_thrown;
        self.sacked += o.sacked;
        self.rushes += o.rushes;
        self.rush_yards += o.rush_yards;
        self.rush_tds += o.rush_tds;
        self.rush_long = self.rush_long.max(o.rush_long);
        self.rush_before += o.rush_before;
        self.scrambles += o.scrambles;
        self.scramble_yards += o.scramble_yards;
        self.fumbles += o.fumbles;
        self.fumbles_lost += o.fumbles_lost;
        self.targets += o.targets;
        self.receptions += o.receptions;
        self.receiving_yards += o.receiving_yards;
        self.receiving_tds += o.receiving_tds;
        self.receiving_long = self.receiving_long.max(o.receiving_long);
        self.yards_after_catch += o.yards_after_catch;
        self.drops += o.drops;
        self.pass_blocks += o.pass_blocks;
        self.pass_blocks_lost += o.pass_blocks_lost;
        self.run_blocks += o.run_blocks;
        self.run_blocks_lost += o.run_blocks_lost;
        self.pressures_allowed += o.pressures_allowed;
        self.sacks_allowed += o.sacks_allowed;
        self.tackles += o.tackles;
        self.tackles_for_loss += o.tackles_for_loss;
        self.sacks += o.sacks;
        self.pressures += o.pressures;
        self.pass_rushes += o.pass_rushes;
        self.rush_wins += o.rush_wins;
        self.doubled += o.doubled;
        self.interceptions += o.interceptions;
        self.passes_defended += o.passes_defended;
        self.coverage_snaps += o.coverage_snaps;
        self.cover_targets += o.cover_targets;
        self.cover_catches += o.cover_catches;
        self.cover_yards += o.cover_yards;
        self.cover_tds += o.cover_tds;
        self.cover_interceptions += o.cover_interceptions;
        self.cover_saved += o.cover_saved;
        self.forced_fumbles += o.forced_fumbles;
        self.fumble_recoveries += o.fumble_recoveries;
        self.defensive_tds += o.defensive_tds;
        self.fg_attempts += o.fg_attempts;
        self.fg_made += o.fg_made;
        self.fg_long = self.fg_long.max(o.fg_long);
        self.xp_attempts += o.xp_attempts;
        self.xp_made += o.xp_made;
        self.punts += o.punts;
        self.punt_yards += o.punt_yards;
        self.kick_returns += o.kick_returns;
        self.kick_return_yards += o.kick_return_yards;
        self.punt_returns += o.punt_returns;
        self.punt_return_yards += o.punt_return_yards;
        self.return_tds += o.return_tds;
    }
}

/// Yards an average regular at each position gives up per coverage snap
/// (`harness corners`): corners are thrown at most.
fn expected(position: Option<Position>) -> f32 {
    match position {
        Some(Position::Cb) => 0.94,
        Some(Position::S) => 0.69,
        _ => 0.83,
    }
}

fn rating(attempts: u32, completions: u32, yards: f32, tds: u32, picks: u32) -> Option<f32> {
    if attempts == 0 {
        return None;
    }
    let att = attempts as f32;
    let part = |x: f32| x.clamp(0.0, 2.375);
    let a = part((completions as f32 / att - 0.3) * 5.0);
    let b = part((yards / att - 3.0) * 0.25);
    let c = part(tds as f32 / att * 20.0);
    let d = part(2.375 - picks as f32 / att * 25.0);
    Some((a + b + c + d) / 6.0 * 100.0)
}

fn zero<T: Default + PartialEq>(x: &T) -> bool {
    *x == T::default()
}

/// Where each on-field slot's player is: (team, index into that team's lines).
pub type OnField = [(usize, usize); ON_FIELD];

/// Credits one finished play to the players in it (`counts`: false for a
/// 2-point try, which only counts as a snap).
pub fn credit(
    lines: &mut [Vec<PlayerLine>; 2],
    play: &Play,
    r: &PlayResult,
    kick: Option<KickKind>,
    on: &OnField,
    counts: bool,
) {
    for (slot, _) in on.iter().enumerate() {
        let l = at(lines, on, slot as u8);
        match kick {
            Some(_) => l.snaps_special += 1,
            None if slot < 11 => l.snaps_offense += 1,
            None => l.snaps_defense += 1,
        }
    }
    if !counts {
        return;
    }
    if kick.is_none() && matches!(r.kind, PlayKind::Pass | PlayKind::Run) {
        credit_blocks(lines, on, play, r);
    }
    let team = |slot: u8| on[usize::from(slot).min(ON_FIELD - 1)].0;
    let scrimmage = kick.is_none();
    let mut thrower = None;
    let mut target = None;
    let mut catcher = None;
    let mut runner = None;
    let mut scrambler = None;
    let mut fumbler = None;
    let mut returner = None;
    let mut kicker = None;
    for e in &play.events {
        if let Some(p) = e.kind.dropped(kick) {
            at(lines, on, p).fumbles += 1;
            fumbler = Some(p);
        }
        match e.kind {
            EventKind::Handoff { to, .. } | EventKind::Pitch { to, .. } => {
                runner.get_or_insert(to);
            }
            EventKind::Throw {
                passer, target: t, ..
            } => {
                thrower = Some(passer);
                target = Some(t);
            }
            EventKind::ThrowAway { passer } => thrower = Some(passer),
            EventKind::Scramble { passer } => scrambler = Some(passer),
            EventKind::Catch { player, .. } => catcher = Some(player),
            EventKind::Interception { player } => {
                let l = at(lines, on, player);
                l.interceptions += 1;
                l.passes_defended += 1;
            }
            EventKind::Breakup { player } | EventKind::PunchOut { player, .. } => {
                at(lines, on, player).passes_defended += 1;
            }
            EventKind::Drop { player } => at(lines, on, player).drops += 1,
            EventKind::Pressure { by } => at(lines, on, by).pressures += 1,
            EventKind::Tackle { carrier, tackler } if team(carrier) != team(tackler) => {
                let l = at(lines, on, tackler);
                l.tackles += 1;
                if scrimmage && usize::from(carrier) < 11 && r.yards < 0.0 {
                    l.tackles_for_loss += 1;
                }
            }
            EventKind::Sack { passer, by } => {
                at(lines, on, passer).sacked += 1;
                let l = at(lines, on, by);
                l.sacks += 1;
                l.tackles += 1;
                l.tackles_for_loss += 1;
            }
            EventKind::Fumble { carrier, by } if team(by) != team(carrier) => {
                at(lines, on, by).forced_fumbles += 1;
            }
            EventKind::Recovery { player, .. } => {
                if fumbler.is_some_and(|f| team(f) != team(player)) {
                    at(lines, on, player).fumble_recoveries += 1;
                }
            }
            EventKind::Touchdown { carrier } if r.defensive_td => {
                at(lines, on, carrier).defensive_tds += 1;
            }
            EventKind::KickCatch { player, fair } if !fair => {
                returner.get_or_insert(player);
            }
            EventKind::Kick { kicker: k, .. } => kicker = Some(k),
            _ => {}
        }
    }
    if r.outcome == Outcome::FumbleLost
        && let Some(f) = fumbler
    {
        at(lines, on, f).fumbles_lost += 1;
    }
    let td = r.outcome == Outcome::Touchdown && !r.defensive_td;
    if let Some(kind) = kick {
        credit_kick(lines, on, r, kind, kicker, returner, td);
        return;
    }
    let qb = play.roles[..11]
        .iter()
        .position(|&role| role == Role::Qb)
        .map(|s| s as u8);
    let rush = matches!(r.kind, PlayKind::Run | PlayKind::Kneel) || (r.scramble && !r.is_attempt());
    if r.kind == PlayKind::Pass {
        for d in DEFENSE.filter(|&d| play.coverers & (1 << d) != 0) {
            let l = at(lines, on, d as u8);
            l.coverage_snaps += 1;
            l.cover_saved += expected(l.position);
        }
    }
    if let Some(d) = r.cover.filter(|_| r.is_attempt() && !r.throwaway) {
        let d = at(lines, on, d);
        d.cover_targets += 1;
        d.cover_interceptions += u32::from(r.outcome == Outcome::Interception);
        if r.is_completion() {
            d.cover_catches += 1;
            d.cover_yards += r.yards;
            d.cover_saved -= r.yards;
            d.cover_tds += u32::from(td);
        }
    }
    if r.is_attempt() {
        let Some(passer) = thrower.or(qb) else {
            return;
        };
        let p = at(lines, on, passer);
        p.pass_attempts += 1;
        p.interceptions_thrown += u32::from(r.outcome == Outcome::Interception);
        if let Some(t) = target
            && !r.throwaway
        {
            at(lines, on, t).targets += 1;
        }
        if r.is_completion() {
            let p = at(lines, on, passer);
            p.completions += 1;
            p.pass_yards += r.yards;
            p.pass_tds += u32::from(td);
            if let Some(c) = catcher.or(target) {
                let c = at(lines, on, c);
                c.receptions += 1;
                c.receiving_yards += r.yards;
                c.receiving_long = c.receiving_long.max(r.yards);
                c.yards_after_catch += r.yac.unwrap_or(0.0);
                c.receiving_tds += u32::from(td);
            }
        }
    } else if rush && r.outcome != Outcome::Sack {
        let Some(carrier) = runner.or(scrambler).or(qb) else {
            return;
        };
        let c = at(lines, on, carrier);
        c.rushes += 1;
        c.rush_yards += r.yards;
        c.rush_before += r.contact_x.unwrap_or(r.yards).min(r.yards);
        if r.scramble && scrambler == Some(carrier) {
            c.scrambles += 1;
            c.scramble_yards += r.yards;
        }
        c.rush_long = c.rush_long.max(r.yards);
        c.rush_tds += u32::from(td);
    }
}

/// The offensive linemen's blocks, won and lost.
fn credit_blocks(lines: &mut [Vec<PlayerLine>; 2], on: &OnField, play: &Play, r: &PlayResult) {
    let pass = r.kind == PlayKind::Pass || r.scramble;
    let mut lineman = [false; ON_FIELD];
    for slot in 0..11u8 {
        let l = at(lines, on, slot);
        if l.position == Some(Position::Ol) {
            lineman[usize::from(slot)] = true;
            if pass {
                l.pass_blocks += 1;
            } else {
                l.run_blocks += 1;
            }
        }
    }
    // Who beat whom: the last lineman each rusher got past, and the
    // linemen already charged with a loss.
    let mut past: [Option<u8>; ON_FIELD] = [None; ON_FIELD];
    let mut lost = [false; ON_FIELD];
    let mut won = [false; ON_FIELD];
    for d in 11..ON_FIELD {
        let l = at(lines, on, d as u8);
        l.pass_rushes += play.rushers >> d & 1;
        l.doubled += (play.doubled & play.rushers) >> d & 1;
    }
    for e in &play.events {
        match e.kind {
            EventKind::BeatBlock {
                rusher: by,
                blocker,
                ..
            }
            | EventKind::Shed {
                player: by,
                blocker,
            } => {
                let b = usize::from(blocker);
                let quick = e.tick as f32 <= RUSH_WIN_WINDOW * TICK_HZ as f32;
                let d = usize::from(by);
                if quick && play.rushers >> d & 1 == 1 && !won[d] {
                    won[d] = true;
                    at(lines, on, by).rush_wins += 1;
                }
                if !lineman[b] {
                    past[usize::from(by)] = None;
                    continue;
                }
                past[usize::from(by)] = Some(blocker);
                if quick && !lost[b] {
                    lost[b] = true;
                    let l = at(lines, on, blocker);
                    if pass {
                        l.pass_blocks_lost += 1;
                    } else {
                        l.run_blocks_lost += 1;
                    }
                }
            }
            EventKind::Pressure { by } if pass => {
                if let Some(b) = past[usize::from(by)] {
                    at(lines, on, b).pressures_allowed += 1;
                }
            }
            EventKind::Sack { by, .. } => {
                if let Some(b) = past[usize::from(by)] {
                    at(lines, on, b).sacks_allowed += 1;
                }
            }
            _ => {}
        }
    }
}

fn credit_kick(
    lines: &mut [Vec<PlayerLine>; 2],
    on: &OnField,
    r: &PlayResult,
    kind: KickKind,
    kicker: Option<u8>,
    returner: Option<u8>,
    td: bool,
) {
    let Some(k) = r.kick else {
        return;
    };
    if let Some(kicker) = kicker {
        let l = at(lines, on, kicker);
        match kind {
            KickKind::FieldGoal => {
                l.fg_attempts += 1;
                if k.outcome == KickOutcome::Good {
                    l.fg_made += 1;
                    l.fg_long = l.fg_long.max(k.distance);
                }
            }
            KickKind::ExtraPoint => {
                l.xp_attempts += 1;
                l.xp_made += u32::from(k.outcome == KickOutcome::Good);
            }
            KickKind::Punt => {
                l.punts += 1;
                l.punt_yards += k.distance;
            }
            KickKind::Kickoff | KickKind::Onside => {}
        }
    }
    let returned = k.outcome == KickOutcome::Returned && r.outcome != Outcome::FumbleLost;
    if let Some(ret) = returner
        && returned
    {
        let l = at(lines, on, ret);
        match kind {
            KickKind::Punt => {
                l.punt_returns += 1;
                l.punt_return_yards += k.return_yards;
            }
            // Falling on an onside kick isn't a return.
            KickKind::Kickoff => {
                l.kick_returns += 1;
                l.kick_return_yards += k.return_yards;
            }
            _ => {}
        }
        l.return_tds += u32::from(td);
    }
}

fn at<'a>(lines: &'a mut [Vec<PlayerLine>; 2], on: &OnField, slot: u8) -> &'a mut PlayerLine {
    let (t, i) = on[usize::from(slot).min(ON_FIELD - 1)];
    &mut lines[t][i]
}
