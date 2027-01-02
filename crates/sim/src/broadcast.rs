//! A watched game in one of Q2's watch modes ([`Watch`]): the whole game
//! live, only the key moments, or a sim with its highlights shown after.
//! Every mode plays the same full-length game; only what's on screen
//! differs, so with no coach the result matches the headless sim exactly.
//!
//! What's on screen is the live world or a clip ([`Replay`]): an instant
//! replay, a key moment, or a reel highlight. Every play run (watched or
//! skipped) that the highlight rules pick goes into the reel, so a reel
//! is ready at the final in any mode.
//!
//! Tuning knobs: the rules (`highlights::Rules`) for the key moments
//! (set per broadcast) and for the reel (`Rules::highlights`).

use crate::ep::FourthDownValues;
use crate::game::{Answer, BoxScore, Coach, Game, PlayRecord};
use crate::highlights::Rules;
use crate::world::{DecisionInfo, PlayInfo, PlayLog, Replay, World};

/// A key moment's label when its situation isn't a notable one.
pub const KEY_MOMENT: &str = "Key moment";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Watch {
    /// Every snap, live.
    Full,
    /// Plays run headless; the ones the key-moment rules pick are shown.
    KeyMoments,
    /// The game runs headless, then its highlight reel plays.
    Highlights,
}

#[derive(Clone, Debug)]
pub struct Clip {
    pub replay: Replay,
    pub record: PlayRecord,
    pub reason: &'static str,
}

#[derive(Clone, Debug)]
struct Showing {
    replay: Replay,
    label: String,
}

#[derive(Clone, Debug)]
pub struct Broadcast {
    pub world: World,
    pub mode: Watch,
    key: Rules,
    reel_rules: Rules,
    /// Highlights of the plays run so far, in order.
    pub reel: Vec<Clip>,
    showing: Option<Showing>,
    /// In highlights mode, the next reel clip to show.
    next_clip: usize,
    /// Plays in the log when the reel last looked.
    seen: usize,
    /// The box score at the snap of the key moment last shown: it's shown
    /// after it has been played, so the game's own already counts it.
    before: Option<BoxScore>,
    /// And what its choices were worth, if it was 4th down.
    fourth: Option<FourthDownValues>,
}

/// A play before it's shown: run to its end, its record, and the box
/// score on either side of it.
pub struct Coming {
    pub replay: Replay,
    pub record: PlayRecord,
    pub before: BoxScore,
    pub after: BoxScore,
    /// The plays just before it that aren't shown.
    pub missed: Vec<PlayRecord>,
    /// On 4th down, what each choice was worth (`Game::fourth_values`).
    pub fourth: Option<FourthDownValues>,
}

impl Broadcast {
    pub fn new(game: Game, mode: Watch, key: Rules) -> Self {
        let mut b = Self {
            world: World::from_game(game),
            mode,
            key,
            reel_rules: Rules::highlights(),
            reel: Vec::new(),
            showing: None,
            next_clip: 0,
            seen: 0,
            before: None,
            fourth: None,
        };
        if mode == Watch::Highlights {
            b.world.set_coach(None);
            b.sim_until(|_| false);
            // The whole reel is still to show.
            b.next_clip = 0;
        }
        b
    }

    /// Hands a team's decisions to the watcher (Full and KeyMoments).
    pub fn set_coach(&mut self, coach: Option<Coach>) {
        if self.mode != Watch::Highlights {
            self.world.set_coach(coach);
        }
    }

    pub fn step(&mut self) {
        if let Some(s) = &mut self.showing {
            s.replay.step();
            if s.replay.is_done() {
                self.showing = None;
            }
            return;
        }
        match self.mode {
            Watch::Full => {
                self.world.step();
                self.collect_watched();
            }
            Watch::KeyMoments => self.next_key_moment(),
            Watch::Highlights => {
                if let Some(c) = self.reel.get(self.next_clip) {
                    self.showing = Some(Showing {
                        replay: c.replay.clone(),
                        label: c.reason.to_string(),
                    });
                    self.next_clip += 1;
                } else {
                    self.world.step();
                }
            }
        }
    }

    /// Adds the play just finished on screen to the reel, if it's a
    /// highlight.
    fn collect_watched(&mut self) {
        if self.world.game.log.len() > self.seen {
            self.seen = self.world.game.log.len();
            let rec = self.world.game.log.last().expect("just grew").clone();
            if let (Some(why), Some(replay)) = (self.reel_rules.reason(&rec), self.world.replay()) {
                self.reel.push(Clip {
                    replay,
                    record: rec,
                    reason: why,
                });
            }
        }
    }

    /// Runs plays headless up to the next key moment and shows it; stops
    /// at a decision for the watcher, or the final.
    fn next_key_moment(&mut self) {
        while !self.world.is_final() && self.world.decision().is_none() {
            let before = self.world.game.stat_sheet();
            let fourth = self.world.game.fourth_values();
            let Some((replay, rec)) = self.world.run_play() else {
                continue;
            };
            if let Some(why) = self.reel_rules.reason(&rec) {
                self.reel.push(Clip {
                    replay: replay.clone(),
                    record: rec.clone(),
                    reason: why,
                });
            }
            if self.key.reason(&rec).is_some() {
                // Labeled by its situation, not its result: it's shown
                // from the snap.
                let label = self.key.situation(&rec).unwrap_or(KEY_MOMENT);
                self.showing = Some(Showing {
                    replay,
                    label: label.to_string(),
                });
                self.before = Some(before);
                self.fourth = fourth;
                break;
            }
        }
        self.seen = self.world.game.log.len();
        if self.world.is_final() && self.showing.is_none() {
            // Hold the final on screen.
            self.world.step();
        }
    }

    /// Runs plays headless until `stop` holds or the game ends (decisions
    /// take the recommendation), collecting highlights.
    pub fn sim_until(&mut self, stop: impl Fn(&World) -> bool) {
        self.showing = None;
        let rules = self.reel_rules;
        let reel = &mut self.reel;
        self.world.sim_until(stop, |replay, rec| {
            if let Some(why) = rules.reason(rec) {
                reel.push(Clip {
                    replay: replay.clone(),
                    record: rec.clone(),
                    reason: why,
                });
            }
        });
        self.seen = self.world.game.log.len();
        if self.mode == Watch::Highlights {
            self.next_clip = self.reel.len();
        }
    }

    /// To the start of the next period (or the final).
    pub fn sim_period(&mut self) {
        let period = self.world.game.period;
        self.sim_until(|w| w.game.period != period);
    }

    pub fn sim_to_end(&mut self) {
        self.sim_until(|_| false);
    }

    /// Shows the last play again.
    pub fn replay(&mut self) -> bool {
        match self.world.replay() {
            Some(replay) => {
                self.showing = Some(Showing {
                    replay,
                    label: "Replay".into(),
                });
                true
            }
            None => false,
        }
    }

    /// Shows reel clip `i`.
    pub fn play_clip(&mut self, i: usize) -> bool {
        match self.reel.get(i) {
            Some(c) => {
                self.showing = Some(Showing {
                    replay: c.replay.clone(),
                    label: c.reason.to_string(),
                });
                true
            }
            None => false,
        }
    }

    /// Back to the live game; in highlights mode, past the rest of the reel.
    pub fn stop_clip(&mut self) {
        self.showing = None;
        if self.mode == Watch::Highlights {
            self.next_clip = self.reel.len();
        }
    }

    /// What the clip on screen is ("Replay", "Touchdown"), if one is.
    pub fn clip_label(&self) -> Option<&str> {
        self.showing.as_ref().map(|s| s.label.as_str())
    }

    /// The game is over and nothing is left to show.
    pub fn is_over(&self) -> bool {
        self.world.is_final()
            && self.showing.is_none()
            && (self.mode != Watch::Highlights || self.next_clip >= self.reel.len())
    }

    pub fn write_snapshot(&self, out: &mut Vec<f32>) {
        match &self.showing {
            Some(s) => s.replay.write_snapshot(out),
            None => self.world.write_snapshot(out),
        }
    }

    pub fn play_info(&self) -> PlayInfo<'_> {
        match &self.showing {
            Some(s) => s.replay.play_info(),
            None => self.world.play_info(),
        }
    }

    pub fn play_log(&self) -> PlayLog<'_> {
        match &self.showing {
            Some(s) => s.replay.play_log(),
            None => self.world.play_log(),
        }
    }

    pub fn decision_info(&self) -> Option<DecisionInfo<'_>> {
        if self.showing.is_some() {
            return None;
        }
        self.world.decision_info()
    }

    pub fn answer(&mut self, answer: Answer) {
        self.world.answer(answer);
    }

    pub fn box_score(&self) -> BoxScore {
        self.world.game.box_score()
    }

    /// The box score at the snap of the play on screen, so that a
    /// commentator can't give it away. (Once it's dead, and on a clip
    /// watched again, it's the last one's.)
    pub fn box_before(&self) -> BoxScore {
        match (&self.before, self.mode, &self.showing) {
            (Some(b), Watch::KeyMoments, Some(_)) => b.clone(),
            _ => self.world.game.stat_sheet(),
        }
    }

    pub fn log(&self) -> &[PlayRecord] {
        &self.world.game.log
    }

    /// What the play on screen will come to, and the one shown after it,
    /// so that the commentators can time what they say. They're run on a
    /// copy, and play out the same when they're shown, unless the coach
    /// has a say first: there's no next one then. Ask before the snap.
    pub fn ahead(&self) -> (Option<Coming>, Option<Coming>) {
        let mut w = self.world.clone();
        let run = |w: &mut World| {
            let before = w.game.stat_sheet();
            let fourth = w.game.fourth_values();
            let (mut replay, record) = w.run_play()?;
            Some(Coming {
                fourth,
                record,
                before,
                after: w.game.stat_sheet(),
                missed: Vec::new(),
                replay: {
                    replay.play.run();
                    replay
                },
            })
        };
        match (&self.showing, self.mode) {
            (Some(s), Watch::KeyMoments) => {
                let mut replay = s.replay.clone();
                let index = replay.index();
                let now = self.world.game.log.iter().rfind(|r| r.index == index);
                let now = now.map(|record| {
                    replay.play.run();
                    Coming {
                        replay,
                        fourth: self.fourth,
                        record: record.clone(),
                        before: self.box_before(),
                        after: w.game.stat_sheet(),
                        missed: Vec::new(),
                    }
                });
                let mut missed = Vec::new();
                let next = loop {
                    match run(&mut w) {
                        Some(c) if self.key.reason(&c.record).is_some() => {
                            break Some(Coming { missed, ..c });
                        }
                        Some(c) => missed.push(c.record),
                        None => break None,
                    }
                };
                (now, next)
            }
            (None, Watch::Full) => {
                let now = run(&mut w);
                let next = now.as_ref().and_then(|_| run(&mut w));
                (now, next)
            }
            _ => (None, None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::GameConfig;
    use crate::personnel::Squad;
    use crate::rng::Pcg32;

    fn game(seed: u64) -> Game {
        let mut rng = Pcg32::derive(seed, u64::MAX);
        let squads = [Squad::placeholder(&mut rng), Squad::placeholder(&mut rng)];
        Game::new(seed, squads, GameConfig::smart())
    }

    fn headless(seed: u64) -> BoxScore {
        game(seed).play_out()
    }

    fn watch(mut b: Broadcast) -> Broadcast {
        let mut ticks = 0;
        while !b.is_over() {
            b.step();
            ticks += 1;
            assert!(ticks < 2_000_000, "the broadcast never ended");
        }
        b
    }

    #[test]
    fn every_mode_plays_the_headless_game() {
        let want = headless(21);
        for mode in [Watch::Full, Watch::KeyMoments, Watch::Highlights] {
            let b = watch(Broadcast::new(game(21), mode, Rules::key_moments()));
            let got = b.box_score();
            assert_eq!((got.score, got.plays), (want.score, want.plays), "{mode:?}");
            assert_eq!(got.stats, want.stats, "{mode:?}");
            assert!(!b.reel.is_empty(), "{mode:?} made no reel");
        }
    }

    #[test]
    fn the_box_before_a_key_moment_leaves_it_out() {
        let mut b = Broadcast::new(game(25), Watch::KeyMoments, Rules::key_moments());
        let mut moments = 0;
        while !b.is_over() {
            let was = b.showing.is_some();
            b.step();
            if !was && b.showing.is_some() {
                moments += 1;
                let (before, log) = (b.box_before(), b.log());
                assert_eq!(before.plays + 1, log.len());
                assert_eq!(before.score, log.last().unwrap().before);
            }
        }
        assert!(moments > 5);
    }

    #[test]
    fn what_was_coming_comes() {
        for mode in [Watch::Full, Watch::KeyMoments] {
            let mut b = Broadcast::new(game(26), mode, Rules::key_moments());
            let mut seen = None;
            let mut next: Option<PlayRecord> = None;
            let mut checked = 0;
            while !b.is_over() && checked < 25 {
                b.step();
                let index = b.play_info().index;
                if seen == Some(index) || (mode == Watch::KeyMoments && b.showing.is_none()) {
                    continue;
                }
                seen = Some(index);
                let (now, later) = b.ahead();
                let now = now.expect("a play is on");
                assert_eq!(now.record.index, index, "{mode:?}");
                if let Some(next) = &next {
                    assert_eq!(next, &now.record, "{mode:?}");
                }
                next = later.map(|c| c.record);
                let mut real = b.clone();
                while real.play_log().result.is_none() {
                    real.step();
                }
                assert_eq!(real.play_log().events, now.replay.play_log().events);
                // (The team stats settle a little more by the next snap.)
                let (real, seen) = (real.box_score(), &now.after);
                assert_eq!(real.score, seen.score);
                assert_eq!(real.players, seen.players);
                assert_eq!(real.injuries, seen.injuries);
                checked += 1;
            }
            assert_eq!(checked, 25, "{mode:?}");
        }
    }

    #[test]
    fn skipping_a_period_matches_too() {
        let want = headless(22);
        let mut b = Broadcast::new(game(22), Watch::Full, Rules::key_moments());
        for _ in 0..30 * 60 {
            b.step();
        }
        b.sim_period();
        assert_eq!(b.world.game.period, 2);
        assert!(b.replay(), "the last play replays");
        assert!(b.clip_label().is_some());
        b.sim_to_end();
        assert_eq!(b.box_score().score, want.score);
    }

    #[test]
    fn a_clip_runs_like_the_play() {
        let mut b = Broadcast::new(game(23), Watch::Highlights, Rules::key_moments());
        let c = b.reel[0].clone();
        let mut alone = c.replay.play.clone();
        assert_eq!(alone.run().yards, c.record.yards);
        assert!(b.play_clip(0));
        let mut ticks = 0;
        while b.clip_label().is_some() {
            b.step();
            ticks += 1;
        }
        assert!(ticks > 30, "the clip showed");
    }

    #[test]
    fn highlights_mode_shows_the_whole_reel() {
        let mut b = Broadcast::new(game(24), Watch::Highlights, Rules::key_moments());
        assert!(!b.is_over(), "the reel is still to show");
        let mut shown = 0;
        let mut last = None;
        while !b.is_over() {
            b.step();
            if b.showing.is_some() && b.next_clip != last.unwrap_or(usize::MAX) {
                last = Some(b.next_clip);
                shown += 1;
            }
        }
        assert_eq!(shown, b.reel.len(), "every clip played");
    }
}
