<script lang="ts" module>
  // What the week hub hands the game screen: the watch mode (Q2), coach
  // mode (P3) and the key-moment rules (R3). Saved between visits.
  export type Situations = {
    third_down: boolean;
    fourth_down: boolean;
    red_zone: boolean;
    two_minute: boolean;
    two_point: boolean;
  };
  export type KeyRules = {
    scoring: boolean;
    turnovers: boolean;
    third_down: boolean;
    fourth_down: boolean;
    place_kicks: boolean;
    kickoffs: boolean;
    red_zone: boolean;
    two_minute: boolean;
    explosive: boolean;
    sacks: boolean;
  };
  export type WatchSpec = {
    mode: "full" | "key";
    coach: "off" | "every" | "situations";
    situations: Situations;
    rules: KeyRules;
    /** Another game of the week to watch (its index in the week's games); unset for yours. */
    game?: number;
  };

  const PREFS = "fm-sim-watch";
  /** Raised when the key-moment defaults change: rules saved before then start over from them. */
  const RULES_VERSION = 3;
  const DEFAULTS: WatchSpec = {
    mode: "key",
    coach: "off",
    situations: { third_down: true, fourth_down: true, red_zone: true, two_minute: true, two_point: true },
    rules: {
      scoring: true,
      turnovers: true,
      third_down: false,
      fourth_down: true,
      place_kicks: true,
      kickoffs: false,
      red_zone: true,
      two_minute: false,
      explosive: true,
      sacks: true,
    },
  };

  export function loadWatchPrefs(): WatchSpec {
    try {
      const saved = JSON.parse(localStorage.getItem(PREFS) ?? "null") as (Partial<WatchSpec> & { rulesVersion?: number }) | null;
      return {
        ...DEFAULTS,
        ...saved,
        situations: { ...DEFAULTS.situations, ...saved?.situations },
        rules: { ...DEFAULTS.rules, ...(saved?.rulesVersion === RULES_VERSION ? saved.rules : {}) },
      };
    } catch {
      return structuredClone(DEFAULTS);
    }
  }

  export function saveWatchPrefs(p: WatchSpec) {
    try {
      localStorage.setItem(PREFS, JSON.stringify({ ...p, rulesVersion: RULES_VERSION }));
    } catch {
      // Not saved; it still applies now.
    }
  }
</script>

<script lang="ts">
  // The game, as TV (Q1): a broadcast package over the field (a pregame
  // open with each team's stars and best unit, the score bug, down and
  // distance, lower thirds for each play until the next snap, brief
  // banners for the big ones), three cameras (§7), speeds (remembered), instant replays from any camera,
  // sim to the end of the quarter or the game, and a stats panel (box score,
  // plays, highlight reel) beside the game, which plays on. Coach mode
  // puts a chalkboard up when the game asks you. Two commentators call it
  // (`lib/booth`): they're told each play a little ahead, so that they can
  // talk around it, and the game never waits for them.
  // Keys: space, - and +, 1-3 or C (camera), R (replay), S (stats), Escape.
  // Phones: tap the field to pause, swipe across it to change camera.
  import { onMount } from "svelte";
  import AudioControls from "../components/AudioControls.svelte";
  import BoothBar from "../components/BoothBar.svelte";
  import BoothSettings from "../components/BoothSettings.svelte";
  import BoxScore from "../components/BoxScore.svelte";
  import Confirm from "../components/Confirm.svelte";
  import Menu from "../components/Menu.svelte";
  import PlayItem from "../components/PlayItem.svelte";
  import Pregame from "../components/Pregame.svelte";
  import { fade } from "svelte/transition";
  import ScoreBug from "../components/ScoreBug.svelte";
  import TeamTag from "../components/TeamTag.svelte";
  import { moodOf, sound } from "../lib/audio";
  import type { Box as BoothBox, Rec } from "../lib/booth/book";
  import { Booth, type Ahead, type Line } from "../lib/booth/booth";
  import { readDesk } from "../lib/booth/desk";
  import { Speaker, captioned, loadBooth, loadMemory, phrases, saveBooth, saveMemory, savePhrases, type BoothPrefs } from "../lib/booth/voice";
  import { describe } from "../lib/describe";
  import {
    Broadcast,
    ink,
    matchColors,
    matchKits,
    named,
    shortName,
    parse,
    record,
    tierColor,
    type GameResult,
    type PendingWeek,
    type PlayerLine,
    type PlayRecord,
    type Session,
    type TeamStats,
  } from "../lib/league";
  import { H, P, STAGE, loadSim, type Answer, type Decision, type PlayEvent, type PlayInfo, type PlayLog, type SimMeta } from "../lib/sim";
  import { FieldScene, type CameraMode } from "../render/scene";

  type Props = {
    session: Session;
    spec: WatchSpec;
    ondone: (results: GameResult[]) => Promise<void>;
    onquit: () => void;
  };
  let { session, spec, ondone, onquit }: Props = $props();

  type Box = { score: [number, number]; stats: [TeamStats, TeamStats]; players: [PlayerLine[], PlayerLine[]] };
  type Clip = { record: PlayRecord; reason: string };

  let canvas = $state<HTMLCanvasElement>();
  let stage = $state<HTMLDivElement>();
  let error = $state("");
  let camera = $state<CameraMode>((localStorage.getItem("fm-sim-camera") as CameraMode | null) ?? "broadcast");
  const SPEEDS = [0.5, 1, 1.5, 2, 8];
  const savedSpeed = Number(localStorage.getItem("fm-sim-speed"));
  let speed = $state(SPEEDS.includes(savedSpeed) ? savedSpeed : 1);
  let paused = $state(false);
  /** Asking before simming to the final. */
  let asking = $state(false);
  /** Jersey numbers on the tokens instead of roles (roles by default). */
  let numbers = $state(localStorage.getItem("fm-sim-labels") === "numbers");
  let info = $state<PlayInfo | null>(null);
  let feed = $state<string[]>([]);
  let board = $state({ period: 1, clock: 900, score: [0, 0], possession: 0, stage: 0 });
  let decision = $state<Decision | null>(null);
  let clip = $state("");
  /** The lower third: the last play's result, until the next snap. */
  let lower = $state<{ text: string; team: number } | null>(null);
  /** The banner across the field for a big play (touchdown, takeaway, field goal...): briefer. */
  let big = $state<{ text: string; team: number } | null>(null);
  /** The pregame open is up: the game waits for it. */
  let intro = $state(false);
  let pregame = $state<ReturnType<typeof Pregame>>();
  let panel = $state<"" | "box" | "plays" | "reel">("");
  let final = $state(false);
  let box = $state.raw<Box | null>(null);
  let reel = $state.raw<Clip[]>([]);
  let log = $state.raw<PlayRecord[]>([]);
  let finishing = $state(false);
  let isFinal = $state(false);
  /** The clip on screen was picked from the reel. */
  let reelClip = $state(false);
  /** The final comes up by itself once; after that, from "Final". */
  let autoFinal = true;
  /** Watching another team's game: no coach mode, and the week waits for yours. */
  const spectating = () => spec.game !== undefined;
  const coaching = () => !spectating() && spec.coach !== "off";
  let coachOn = $state(coaching());

  let meta: SimMeta | null = null;
  let b: Broadcast | null = null;
  let scene: FieldScene | null = null;
  let prev: Float32Array = new Float32Array();
  let curr: Float32Array = new Float32Array();
  let accumulator = 0;
  let seenPlay = -1;
  let seenEvents = -1;
  let heard = 0;
  let lowerTimer = 0;
  let bigTimer = 0;
  let teams = $state<[number, number]>([0, 0]);
  let colors = $state<[string, string]>(["#2f7de1", "#e04a3c"]);
  /** Under each abbreviation: the record coming in (from week 2), and the
   * seed in the playoffs. */
  let subs = $state<[string, string]>(["", ""]);

  function teamLine(id: number): string {
    const st = session.state;
    const rec = record(session.teams[id]?.record);
    if (st.stage === "Playoffs") {
      const seed = session.seedOf(id);
      return seed ? `#${seed} · ${rec}` : rec;
    }
    return st.stage === "Regular" && st.week >= 1 ? rec : "";
  }

  const t = $derived(teams.map((id) => session.teams[id]));

  // ---- The booth ----
  let booth: Booth | null = null;
  let speaker: Speaker | null = null;
  let boothPrefs = $state.raw(loadBooth());
  /** The line on screen, and whether it's still being said. */
  let caption = $state.raw<Line | null>(null);
  let talking = $state(false);
  let captionTimer = 0;
  /** A caption stays this long after its line, ms. */
  const CAPTION_MS = 900;
  /** The play the booth is on. */
  let called = -1;
  /** Ticks since the play's stage last changed. */
  let stageTicks = 0;

  function hire(home: number, away: number) {
    // A game without its commentators is still a game.
    try {
      speaker = new Speaker(boothPrefs);
      booth = new Booth(readDesk(session.league, home, away), speaker, { key: spec.mode === "key", talk: phrases, memory: loadMemory() });
      booth.online = (line) => {
        window.clearTimeout(captionTimer);
        talking = line !== null;
        if (line) caption = line;
        else captionTimer = window.setTimeout(() => (caption = null), CAPTION_MS);
      };
      direct(boothPrefs);
    } catch (e) {
      console.error("No commentary:", e);
      booth = null;
    }
  }
  /** Puts the settings to work. */
  function direct(p: BoothPrefs) {
    boothPrefs = p;
    if (!booth || !speaker) return;
    if ((p.mode !== "voice") !== speaker.silent || (p.mode === "off") !== booth.off) booth.hush();
    speaker.use(p);
    booth.off = p.mode === "off";
    booth.speed = speed;
  }
  function setBooth(p: BoothPrefs) {
    direct(p);
    saveBooth(p);
  }

  /** The play on screen is the game itself, and the next one the booth hasn't called. */
  function callPlay(i: PlayInfo) {
    // While the coach is asked something, in key moments, the play on file is one that wasn't shown.
    if (!booth || !b || lookingBack || i.index <= called || curr[H.stage] === STAGE.waiting) return;
    const ahead = parse<Ahead>(b.ahead());
    if (!ahead.now) return;
    called = i.index;
    booth.play(ahead, parse<Rec[]>(b.log()));
  }
  /** Where the play is, and the man with the ball, for the calls in the open field. */
  function callTick() {
    if (!booth || !meta || lookingBack || intro) return;
    booth.step(curr[H.stage], stageTicks);
    if (curr[H.stage] !== STAGE.live) return;
    for (let i = 0; i < curr[H.players]; i++) {
      const at = meta.layout.header + i * meta.layout.stride;
      if (!(curr[at + P.flags] & meta.flags.carrier)) continue;
      const speed = Math.hypot(curr[at + P.vx], curr[at + P.vy]);
      const [x, los, goal] = [curr[at + P.x], curr[H.losX], meta.field.length - meta.field.endzone];
      // Slots 0-10 go toward the far goal line, the rest the other way.
      if (i < 11) booth.running(i, goal - x, x - los, speed);
      else booth.running(i, x - meta.field.endzone, goal - x - RETURN_START, speed);
    }
  }
  /** A return is a long one from about here, yards out from the goal line he started at. */
  const RETURN_START = 40;

  // ---- Setup ----
  function start(m: SimMeta) {
    if (!canvas || !stage) return;
    meta = m;
    try {
      b =
        spec.game === undefined
          ? session.league.watch(spec.mode, JSON.stringify(spec.rules))
          : session.league.watchGame(spec.game, spec.mode, JSON.stringify(spec.rules));
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      return;
    }
    applyCoach();
    const [home, away] = b.teams();
    teams = [home, away];
    subs = [teamLine(home), teamLine(away)];
    colors = matchColors(session.teams[home], session.teams[away]);
    scene = new FieldScene(canvas, m);
    scene.setTeamKits(matchKits(session.teams[home], session.teams[away]));
    scene.setHome(session.teams[home] ?? null);
    scene.setMode(camera);
    scene.setOverlays(false);
    scene.setCallouts(true);
    scene.resize(stage.clientWidth, stage.clientHeight);
    prev = b.snapshot();
    curr = prev;
    hire(home, away);
    intro = true;
    booth?.welcome();
    sync(true);
  }

  function applyCoach() {
    b?.setCoach(coaching() && coachOn, spec.coach === "every", JSON.stringify(spec.situations));
  }

  // ---- Per tick ----
  function sync(force = false) {
    if (!b || !scene) return;
    const label = b.clipLabel();
    if (label !== clip || force) {
      // A reel clip watched after the final: back to the reel.
      const reelEnded = clip !== "" && label === "" && !autoFinal && b.isFinal();
      clip = label;
      if (!label) reelClip = false;
      seenPlay = -1;
      prev = curr;
      lower = null;
      big = null;
      if (reelEnded) {
        panel = "reel";
        reel = parse<Clip[]>(b.reel());
      }
    }
    board = {
      period: curr[H.period],
      clock: curr[H.clock],
      score: [curr[H.score0], curr[H.score1]],
      possession: curr[H.possession],
      stage: curr[H.stage],
    };
    if (curr[H.stage] === STAGE.waiting && !clip) {
      if (!decision) {
        decision = JSON.parse(b.pendingDecision()) as Decision | null;
        if (decision) booth?.asked(decision);
      }
    }
    const playIndex = curr[H.playIndex];
    if (playIndex !== seenPlay) {
      seenPlay = playIndex;
      seenEvents = -1;
      heard = 0;
      info = JSON.parse(b.playInfo()) as PlayInfo;
      if (!intro) callPlay(info);
      scene.setPlay(labeled(info));
      sound.mood(moodOf(info));
      feed = [];
      if (panel === "plays") log = parse<PlayRecord[]>(b.log());
      if (panel === "reel") reel = parse<Clip[]>(b.reel());
      if (panel === "box" && !clip) box = parse<Box>(b.boxScore());
    }
    // The snap clears the last play's graphics.
    if (curr[H.stage] === STAGE.live && prev[H.stage] !== STAGE.live) {
      lower = null;
      big = null;
    }
    const events = curr[H.events];
    if (events !== seenEvents && info) {
      seenEvents = events;
      const playLog = JSON.parse(b.playLog()) as PlayLog;
      scene.setLog(playLog);
      const labels = info.players.map((p) => p.label);
      feed = playLog.events
        .map((e) => describe(e, labels, meta?.tickHz ?? 30))
        .filter((line): line is string => line !== null)
        .slice(-4);
      // Only what happens on screen: not a finished play the view jumped to.
      const onScreen = prev[H.stage] === STAGE.live || curr[H.stage] === STAGE.live;
      if (onScreen) {
        hear(playLog.events.slice(heard));
      }
      heard = playLog.events.length;
      if (onScreen && playLog.result && playLog.summary) showResult(playLog);
      // The play is in the books as soon as it ends: an open box score shows it.
      if (panel === "box" && playLog.result && !clip) box = parse<Box>(b.boxScore());
    }
    isFinal = b.isFinal();
    if (autoFinal && b.isOver()) finishGame();
  }

  /** Jersey numbers (or roles) on the tokens, colored by the player's OVR tier at his position. */
  function labeled(p: PlayInfo): PlayInfo {
    return {
      ...p,
      players: p.players.map((x) => {
        const n = session.names[String(x.id)];
        return {
          ...x,
          label: numbers && n ? String(n[1]) : x.label,
          color: (n && tierColor(n[4])) ?? undefined,
          name: n ? shortName(n[0]) : undefined,
        };
      }),
    };
  }

  /** What happened on a play, with full names. */
  const told = (play: { summary: string | null; text: string }) => named(session, play, (full) => full);

  function showResult(playLog: PlayLog) {
    const r = playLog.result;
    if (!r || !info) return;
    const has = (type: string) => playLog.events.some((e) => e.type === type);
    let banner = "";
    if (r.outcome === "Touchdown") banner = "Touchdown";
    else if (r.outcome === "Interception") banner = "Interception";
    else if (r.outcome === "FumbleLost") banner = "Fumble";
    else if (r.outcome === "Safety") banner = "Safety";
    else if (playLog.events.some((e) => e.type === "FieldGoal" && e.good) && info.kick === "Field Goal") banner = "Field goal";
    else if (has("Blocked")) banner = "Blocked";
    // The team that made the play: the defense on a takeaway or a stop, the
    // returner's on a return.
    const team = playLog.by ?? info.possession;
    lower = { text: told(playLog), team };
    window.clearTimeout(lowerTimer);
    lowerTimer = window.setTimeout(() => (lower = null), LOWER_MS);
    window.clearTimeout(bigTimer);
    big = banner ? { text: banner, team } : null;
    // Wall time, so it's shorter at higher speeds, where the game moves on sooner.
    if (big) bigTimer = window.setTimeout(() => (big = null), Math.max(BIG_MIN_MS, BIG_MS / Math.max(1, speed)));
  }

  /** How long the lower third holds, ms, if the next snap doesn't clear it first. */
  const LOWER_MS = 3000;
  /** How long a big play's banner holds at 1× (ms), and the least at any speed. */
  const BIG_MS = 1600;
  const BIG_MIN_MS = 700;

  /** Sounds for new events (quiet at high speed): slot 0 is the home team. */
  function hear(events: PlayEvent[]) {
    if (speed > 4 || !info) return;
    const players = info.players;
    sound.hear(events, { homeOffense: info.possession === 0, teamOf: (k) => players[k]?.team });
  }

  // ---- Controls ----
  function setCamera(next: CameraMode) {
    camera = next;
    scene?.setMode(next);
    try {
      localStorage.setItem("fm-sim-camera", next);
    } catch {
      // Not remembered; it still applies now.
    }
  }
  const CAMS: [CameraMode, string][] = [
    ["broadcast", "Broadcast"],
    ["game", "Game"],
    ["all22", "All-22"],
  ];
  function setSpeed(next: number) {
    speed = next;
    if (booth) booth.speed = next;
    try {
      localStorage.setItem("fm-sim-speed", String(next));
    } catch {
      // Not remembered; it still applies now.
    }
  }
  /** A step up or down the speeds. */
  const changeSpeed = (by: number) => setSpeed(SPEEDS[Math.min(SPEEDS.length - 1, Math.max(0, SPEEDS.indexOf(speed) + by))]);
  function togglePause() {
    paused = !paused;
  }
  function nextCamera(by: number) {
    const i = CAMS.findIndex(([c]) => c === camera);
    setCamera(CAMS[(i + by + CAMS.length) % CAMS.length][0]);
  }

  /** The open is over: on to the kickoff. */
  function endIntro() {
    intro = false;
    if (info) callPlay(info);
  }

  function setNumbers(on: boolean) {
    numbers = on;
    localStorage.setItem("fm-sim-labels", on ? "numbers" : "roles");
    seenPlay = -1;
    sync();
  }

  function answer(a: Answer) {
    if (b?.answer(JSON.stringify(a))) decision = null;
  }

  /** Moves the view: `ahead` in the game, or to a clip. */
  function jump(f: () => void, ahead = false) {
    if (!b) return;
    f();
    intro = false;
    if (ahead) booth?.skipped();
    else booth?.hush();
    decision = null;
    curr = b.snapshot();
    sync(true);
  }
  function replay() {
    if (!b) return;
    const again = booth?.again() ?? [];
    jump(() => b?.replay());
    if (lookingBack) booth?.watchAgain(again);
  }
  const simPeriod = () => jump(() => b?.simPeriod(), true);
  const simToEnd = () => jump(() => b?.simToEnd(), true);
  const playClip = (i: number) => {
    reelClip = true;
    panel = "";
    final = false;
    paused = false;
    jump(() => b?.playClip(i));
  };
  const skipClip = () => jump(() => b?.stopClip());

  function finishGame() {
    if (!b) return;
    autoFinal = false;
    final = true;
    // Another team's game, seen to its end: the week page has its score.
    if (spec.game !== undefined) parse<GameResult>(session.league.simGame(spec.game));
    box = parse<Box>(b.boxScore());
    reel = parse<Clip[]>(b.reel());
    panel = "";
    if (!info || !booth) return;
    booth.final(parse<Rec[]>(b.log()), box as unknown as BoothBox, info);
    saveMemory(booth.memory);
    savePhrases();
  }

  function showReel() {
    final = false;
    panel = "reel";
    if (b) reel = parse<Clip[]>(b.reel());
  }

  /** Opens the stats on a tab (the box score's summary). */
  function openPanel(p: "box" | "plays" | "reel") {
    if (!b) return;
    panel = p;
    if (panel === "box") box = parse<Box>(b.boxScore());
    if (panel === "reel") reel = parse<Clip[]>(b.reel());
    if (panel === "plays") log = parse<PlayRecord[]>(b.log());
  }

  function closePanel() {
    panel = "";
  }

  const weekGames = () => parse<PendingWeek>(session.league.pendingWeek())?.games ?? [];
  /** You still have your own game to play this week. */
  const myGameWaits = () => spectating() && weekGames().some((g) => g.includes(session.human));
  /** Watching another team's game, with other games of the week still to
   * be played (and watched, if you like): the week waits for you. */
  const othersWait = () => spectating() && weekGames().length > 1;

  async function finishWeek() {
    if (!b || finishing) return;
    if (myGameWaits()) return onquit();
    finishing = true;
    try {
      const results = parse<GameResult[]>(session.league.finishWatched(b));
      await ondone(results);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      finishing = false;
    }
  }

  function leave() {
    if (!b) return onquit();
    if (b.isFinal()) return finishGame();
    asking = true;
  }

  // Touch: tap to pause, swipe across to change camera.
  let touch: { x: number; y: number; t: number } | null = null;
  function down(e: PointerEvent) {
    touch = { x: e.clientX, y: e.clientY, t: performance.now() };
  }
  function up(e: PointerEvent) {
    if (!touch) return;
    const dx = e.clientX - touch.x;
    const dy = e.clientY - touch.y;
    const quick = performance.now() - touch.t < 500;
    touch = null;
    if (Math.abs(dx) > 60 && Math.abs(dx) > 2 * Math.abs(dy)) nextCamera(dx < 0 ? 1 : -1);
    else if (quick && Math.hypot(dx, dy) < 12 && e.pointerType !== "mouse") togglePause();
  }

  function key(e: KeyboardEvent) {
    if (asking || e.ctrlKey || e.metaKey || e.altKey) return;
    if ((e.target as HTMLElement).closest("input, select, textarea")) return;
    if (intro) {
      // Escape skips the open; space, enter or → moves on a card.
      if (e.key === "Escape") endIntro();
      else if (e.key === " " || e.key === "Enter" || e.key === "ArrowRight") pregame?.advance();
      else return;
      e.preventDefault();
      return;
    }
    if (e.key === " ") {
      togglePause();
      e.preventDefault();
    } else if (e.key === "Escape") closePanel();
    else if (e.key === "-" || e.key === "_") changeSpeed(-1);
    else if (e.key === "+" || e.key === "=") changeSpeed(1);
    else if (final) return;
    else if (e.key === "s" || e.key === "S") panel ? closePanel() : openPanel("box");
    else if (e.key === "r" || e.key === "R") replay();
    else if (e.key === "c" || e.key === "C") nextCamera(1);
    else if (e.key === "1") setCamera("broadcast");
    else if (e.key === "2") setCamera("game");
    else if (e.key === "3") setCamera("all22");
  }

  onMount(() => {
    let raf = 0;
    let last = performance.now();
    let disposed = false;
    sound.crowd(true);

    const frame = (now: number) => {
      const elapsed = Math.min((now - last) / 1000, 0.25);
      last = now;
      if (b && scene && meta) {
        const dt = 1 / meta.tickHz;
        const holding = decision !== null || final || intro || asking;
        const quiet = paused || asking;
        speaker?.pause(quiet);
        if (!quiet) {
          speaker?.tick(elapsed);
          booth?.tick(elapsed);
        }
        if (!paused && !holding) accumulator += elapsed * speed;
        let steps = 0;
        while (accumulator >= dt && steps < 600) {
          b.step(1);
          prev = curr;
          curr = b.snapshot();
          stageTicks = curr[H.stage] === prev[H.stage] && curr[H.playIndex] === prev[H.playIndex] ? stageTicks + 1 : 0;
          accumulator -= dt;
          steps++;
          sync();
          callTick();
          if (decision || final) {
            accumulator = 0;
            break;
          }
        }
        scene.update(prev, curr, Math.min(accumulator / dt, 1), elapsed, paused ? 0 : elapsed * speed);
        scene.render();
        // The crowd follows the play, when it's watched at a speed it can.
        sound.follow(!paused && speed <= 4 ? curr : null, meta);
      }
      raf = requestAnimationFrame(frame);
    };

    const observer = new ResizeObserver(() => {
      if (stage) scene?.resize(stage.clientWidth, stage.clientHeight);
    });
    if (stage) observer.observe(stage);
    window.addEventListener("keydown", key);

    // The field's labels are drawn in the display font, so it loads first.
    Promise.all([loadSim(), document.fonts.load('700 40px "Barlow Condensed"').catch(() => [])])
      .then(([m]) => {
        if (disposed) return;
        start(m);
        raf = requestAnimationFrame(frame);
      })
      .catch((e: unknown) => (error = String(e)));

    return () => {
      disposed = true;
      cancelAnimationFrame(raf);
      observer.disconnect();
      window.removeEventListener("keydown", key);
      window.clearTimeout(lowerTimer);
      window.clearTimeout(bigTimer);
      window.clearTimeout(captionTimer);
      booth?.hush();
      speaker?.dispose();
      sound.crowd(false);
      scene?.dispose();
      b?.free();
    };
  });

  /** A look back (a replay, a play from the reel) rather than the game going
   * on: in key moments, the moments themselves are the game. */
  const lookingBack = $derived(clip !== "" && (clip === "Replay" || reelClip || spec.mode === "full"));

  /** Every move and block as text over the field. */
  let calls = $state(localStorage.getItem("fm-sim-feed") === "on");
  function setCalls(on: boolean) {
    calls = on;
    localStorage.setItem("fm-sim-feed", on ? "on" : "off");
  }

  const modeLabel = { full: "Live", key: "Key moments" } as const;
</script>

<div class="watch">
  <div
    class="stage"
    bind:this={stage}
    onpointerdown={down}
    onpointerup={up}
    role="application"
    aria-label="The field. Tap to pause; swipe to change camera."
  >
    <canvas bind:this={canvas}></canvas>

    {#if info && t[0]}
      <!-- Top left: what's on screen. -->
      <div class="tag bc" class:replay={lookingBack}>
        {#if clip}
          {clip === "Replay" || clip === "Key moment" ? clip : spec.mode === "key" && !reelClip ? `Key moment · ${clip}` : `Highlight · ${clip}`}
        {:else if isFinal}Final{:else}{modeLabel[spec.mode]}{/if}
      </div>

      <!-- The play call, when the camera is close enough to care. -->
      {#if !info.kick && board.stage === STAGE.preSnap}
        <div class="call bc">
          <span style:background={colors[info.offense_slots]} style:color={ink(colors[info.offense_slots])}>{t[info.offense_slots].abbr}</span>
          {info.formation} · {info.play}
          <i>vs</i>
          {info.package} {info.coverage}
        </div>
      {/if}

      <!-- The banner for a big play, then the lower third: the result of the play. -->
      {#if big}
        <div class="big bc" style:background={colors[big.team]} style:color={ink(colors[big.team])} out:fade={{ duration: 250 }}>
          <b>{big.text}</b><span>{t[big.team].name}</span>
        </div>
      {/if}
      {#if lower}
        <div class="lower bc" style:--c={colors[lower.team]}>
          <span class="abbr" style:color={ink(colors[lower.team])}>{t[lower.team].abbr}</span>
          <span class="text">{lower.text}</span>
        </div>
      {/if}

      <!-- The score bug. -->
      <ScoreBug
        teams={[t[0], t[1]]}
        {colors}
        score={[board.score[0], board.score[1]]}
        period={board.period}
        clock={board.clock}
        final={board.stage === STAGE.final && !clip}
        situation={info.situation}
        timeouts={[info.timeouts[0], info.timeouts[1]]}
        possession={board.possession}
        {subs}
        human={session.human}
      />

      {#if calls && feed.length && camera !== "all22"}
        <ol class="feed">{#each feed as line, k (k)}<li>{line}</li>{/each}</ol>
      {/if}
    {/if}

    {#if caption && captioned(boothPrefs)}
      <BoothBar line={caption} {talking} low={final} onskip={() => (booth?.skip(), talking || (caption = null))} />
    {/if}

    {#if intro && t[0] && t[1]}
      <Pregame bind:this={pregame} {session} {teams} {colors} {subs} onclose={endIntro} />
    {/if}

    {#if decision}
      {@const d = decision}
      <div class="coach board">
        <div class="chalk head">{t[d.team]?.abbr}: {d.situation} · {d.clock}</div>
        {#if d.type === "Timeout"}
          <div class="chalk">Call a timeout?{d.recommended ? " (the staff says yes)" : ""}</div>
          <div class="opts">
            <button class:active={d.recommended} onclick={() => answer({ Timeout: true })}>Timeout</button>
            <button class:active={!d.recommended} onclick={() => answer({ Timeout: false })}>Let it run</button>
          </div>
        {:else if d.type === "FourthDown"}
          <div class="chalk">
            4th down. Expected points: go {d.values.go.toFixed(2)}, punt {d.values.punt.toFixed(2)}{d.values.field_goal === null
              ? ""
              : `, field goal ${d.values.field_goal.toFixed(2)} (${Math.round(d.fg_chance * 100)}%)`}
          </div>
          <div class="opts">
            {#each ["Go", "Punt", "FieldGoal"] as const as c (c)}
              <button class:active={d.recommended === c} disabled={c === "FieldGoal" && d.values.field_goal === null} onclick={() => answer({ FourthDown: c })}>
                {c === "FieldGoal" ? "Field goal" : c === "Go" ? "Go for it" : "Punt"}
              </button>
            {/each}
          </div>
        {:else if d.type === "Try"}
          <div class="opts">
            {#each ["Kick", "TwoPoint"] as const as c (c)}
              <button class:active={d.recommended === c} onclick={() => answer({ Try: c })}>
                {c === "Kick" ? "Kick the extra point" : "Go for two"}
              </button>
            {/each}
          </div>
        {:else}
          <div class="chalk">{d.type === "OffenseCall" ? "Your call on offense" : "Your call on defense"} (first is the staff's pick)</div>
          <div class="opts calls">
            {#each d.options as option, k (k)}
              <button class:active={k === 0} onclick={() => answer({ Call: k })}>{option}</button>
            {/each}
          </div>
        {/if}
      </div>
    {/if}

    {#if final && box && t[0]}
      <div class="final">
        <div class="sheet">
          <div class="score bc">
            {#each [1, 0] as k (k)}
              <span class="team" style:background={colors[k]} style:color={ink(colors[k])}>{t[k].abbr} <b>{box.score[k]}</b>{#if subs[k]}<small>{subs[k]}</small>{/if}</span>
            {/each}
            <span class="label">Final</span>
          </div>
          <div class="row">
            {#if myGameWaits() || othersWait()}
              <button class="primary" onclick={onquit}>Back to the week</button>
              {#if !myGameWaits()}<button disabled={finishing} onclick={finishWeek}>Sim the rest of the week</button>{/if}
            {:else}
              <button class="primary" disabled={finishing} onclick={finishWeek}>Continue</button>
            {/if}
            <button onclick={showReel}>Highlight reel ({reel.length})</button>
          </div>
          <BoxScore {session} teams={teams} score={box.score} stats={box.stats} players={box.players} />
        </div>
      </div>
    {/if}

    {#if panel}
      <div class="drawer">
        <div class="tabs">
          {#each [["box", "Box"], ["plays", "Plays"], ["reel", "Reel"]] as const as [key, label] (key)}
            <button class:active={panel === key} onclick={() => openPanel(key)}>{label}</button>
          {/each}
          <button class="close" onclick={closePanel} title="Close (Escape)" aria-label="Close">✕</button>
        </div>
        {#if isFinal && !clip}<button class="primary back" onclick={finishGame}>Back to the final</button>{/if}
        {#if panel === "box" && box}
          <BoxScore {session} teams={teams} score={box.score} stats={box.stats} players={box.players} />
        {:else if panel === "reel"}
          {#each reel as c, k (k)}
            <PlayItem
              team={t[c.record.by ?? c.record.team]}
              color={colors[c.record.by ?? c.record.team]}
              reason={c.reason}
              when="Q{c.record.period} {c.record.clock}"
              summary={told(c.record)}
              onclick={() => playClip(k)}
            />
          {:else}
            <p class="muted">No highlights yet.</p>
          {/each}
        {:else if panel === "plays"}
          {#each [...log].reverse() as r (r.index)}
            <div class="pbp">
              <span class="muted">Q{r.period} {r.clock}</span>
              <TeamTag team={t[r.team]} color={colors[r.team]} />
              <span>{r.situation ? `${r.situation}: ` : ""}{r.play} — {told(r)}</span>
              <span class="num">{r.score[1]}-{r.score[0]}</span>
            </div>
          {/each}
        {/if}
      </div>
    {/if}

    {#if error}
      <div class="error">
        <p>{error}</p>
        <button onclick={onquit}>Back</button>
      </div>
    {/if}
  </div>

  <div class="controls">
    <button title="{paused ? 'Play' : 'Pause'} (space)" class:active={paused} onclick={togglePause} aria-label={paused ? "Play" : "Pause"}>{paused ? "▶" : "❚❚"}</button>
    <div class="group" role="group" aria-label="Speed">
      <button title="Slower (−)" aria-label="Slower" disabled={speed === SPEEDS[0]} onclick={() => changeSpeed(-1)}>−</button>
      <button class="speed num" title="Back to 1×" onclick={() => setSpeed(1)}>{speed}×</button>
      <button title="Faster (+)" aria-label="Faster" disabled={speed === SPEEDS[SPEEDS.length - 1]} onclick={() => changeSpeed(1)}>+</button>
    </div>
    <button class="camera" title="Change camera (C, or 1 broadcast, 2 game, 3 all-22)" onclick={() => nextCamera(1)}>🎥 {CAMS.find(([c]) => c === camera)?.[1]}</button>
    {#if lookingBack}
      <button onclick={skipClip}>Back to live</button>
    {:else}
      <button title="Replay the last play (R)" onclick={replay} disabled={final}>Replay</button>
    {/if}
    <button title="Box score, plays and highlights (S)" class:active={panel !== ""} disabled={final} onclick={() => (panel ? closePanel() : openPanel("box"))}>Stats</button>
    <div class="right">
      {#if !isFinal}
        <Menu label="Sim" title="Skip ahead">
          {#snippet children(close)}
            <button onclick={() => (close(), simPeriod())}>To the end of the quarter</button>
            <button onclick={() => (close(), (asking = true))}>To the final…</button>
          {/snippet}
        </Menu>
      {/if}
      <AudioControls slider={false} />
      <Menu label="⚙" aria="Settings" title="Labels, event text, coach mode, commentary and sound">
        {#snippet children()}
          <div class="setting" title="Colored by OVR: gold top 5%, purple top 10%, blue top 25%, red bottom 25%">
            Player labels
            <div class="group">
              {#each [[false, "Roles"], [true, "Numbers"]] as const as [on, label] (label)}
                <button class:active={numbers === on} onclick={() => setNumbers(on)}>{label}</button>
              {/each}
            </div>
          </div>
          <div class="setting" title="Every move, block and tackle, written over the field as it happens">
            Event text
            <div class="group">
              {#each [[true, "On"], [false, "Off"]] as const as [on, label] (label)}
                <button class:active={calls === on} onclick={() => setCalls(on)}>{label}</button>
              {/each}
            </div>
          </div>
          {#if coaching()}
            <div class="setting">
              Coach mode
              <div class="group">
                {#each [[true, "On"], [false, "Off"]] as const as [on, label] (label)}
                  <button class:active={coachOn === on} onclick={() => ((coachOn = on), applyCoach())}>{label}</button>
                {/each}
              </div>
            </div>
          {/if}
          <BoothSettings prefs={boothPrefs} onchange={setBooth} />
          <div class="setting">Volume <AudioControls /></div>
        {/snippet}
      </Menu>
      <button onclick={leave}>{isFinal ? "Final" : "Leave"}</button>
    </div>
  </div>
  {#if asking}
    <Confirm title="Sim to the final?" yes="Sim to the final" no="Keep watching" onyes={simToEnd} onclose={() => (asking = false)}>
      The rest of the game is played without you. The box score and the highlights are waiting at the end.
    </Confirm>
  {/if}
</div>

<style>
  .watch {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: #0b0f0c;
  }
  .stage {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
    touch-action: none;
  }
  canvas {
    display: block;
    width: 100%;
    height: 100%;
  }
  .tag {
    position: absolute;
    top: 0.6rem;
    left: 0.6rem;
    padding: 0.15rem 0.6rem;
    background: #c4122f;
    color: #fff;
    font-size: var(--t-md);
    box-shadow: 0 2px 6px #0008;
  }
  .tag.replay {
    background: var(--gold);
    color: #111;
  }
  .call {
    position: absolute;
    top: 0.6rem;
    right: 0.6rem;
    max-width: 60%;
    padding: 0.2rem 0.6rem;
    background: rgba(10, 14, 11, 0.85);
    font-size: var(--t-sm);
    text-align: right;
  }
  .call span {
    padding: 0 0.3rem;
    margin-right: 0.3rem;
  }
  .call i {
    color: var(--muted);
    font-style: normal;
    margin: 0 0.2rem;
  }
  .lower {
    position: absolute;
    left: 50%;
    bottom: 4.2rem;
    transform: translateX(-50%);
    display: flex;
    max-width: min(46rem, 94%);
    background: rgba(15, 18, 16, 0.92);
    border-left: 0.5rem solid var(--c);
    animation: slide 0.25s ease-out;
    box-shadow: 0 3px 10px #0009;
  }
  .lower .abbr {
    display: flex;
    align-items: center;
    padding: 0.3rem 0.6rem;
    background: var(--c);
    font-weight: 800;
  }
  .lower .text {
    padding: 0.3rem 0.8rem;
    font-size: var(--t-lg);
    text-transform: none;
    letter-spacing: 0;
  }
  .big {
    position: absolute;
    top: 32%;
    left: 0;
    right: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 0.6rem 0;
    animation: sweep 0.4s ease-out;
    box-shadow: 0 6px 24px #000b;
    pointer-events: none;
  }
  .big b {
    font-size: clamp(2.2rem, 8vw, 4.6rem);
    line-height: 1;
  }
  .big span {
    font-size: var(--t-md);
  }
  @keyframes slide {
    from {
      transform: translate(-50%, 120%);
      opacity: 0;
    }
  }
  @keyframes sweep {
    from {
      transform: scaleX(0);
    }
  }
  .feed {
    position: absolute;
    left: 0.6rem;
    top: 2.6rem;
    margin: 0;
    padding: 0.3rem 0.5rem;
    list-style: none;
    font-size: var(--t-xs);
    color: #cfd8d1;
    background: rgba(10, 14, 11, 0.6);
    max-width: min(24rem, 60%);
    pointer-events: none;
  }
  .coach {
    position: absolute;
    right: 0.8rem;
    bottom: 4.2rem;
    width: min(30rem, calc(100% - 1.6rem));
    padding: 0.7rem 0.9rem;
    font-size: var(--t-md);
    line-height: 1.4;
    z-index: 5;
  }
  .coach .head {
    font-size: var(--t-lg);
    margin-bottom: 0.3rem;
  }
  .opts {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
    margin-top: 0.45rem;
  }
  .opts.calls {
    flex-direction: column;
  }
  .opts.calls button {
    text-align: left;
    font-family: var(--chalk-font);
  }
  .final {
    position: absolute;
    inset: 0;
    z-index: 10;
    overflow: auto;
    padding: 1rem;
    background: rgba(0, 0, 0, 0.6);
  }
  .sheet {
    max-width: 52rem;
    margin: 0 auto;
    padding: 1rem;
    background: #111713;
    border-top: 4px solid var(--gold);
  }
  .score {
    display: flex;
    align-items: stretch;
    gap: 0;
    font-size: var(--t-2xl);
    margin-bottom: 0.7rem;
  }
  .score .team {
    display: flex;
    align-items: baseline;
    gap: 0.4rem;
    padding: 0.2rem 0.9rem;
  }
  .score .team small {
    font-size: var(--t-sm);
    opacity: 0.85;
  }
  .score .label {
    display: flex;
    align-items: center;
    padding: 0 0.9rem;
    background: var(--gold);
    color: #111;
  }
  .row {
    display: flex;
    gap: 0.4rem;
    margin-bottom: 0.8rem;
  }
  .drawer {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    width: min(24rem, 100%);
    z-index: 8;
    overflow: auto;
    padding: 0.8rem;
    background: rgba(12, 16, 13, 0.96);
    border-left: 3px solid var(--gold);
  }
  .tabs {
    position: sticky;
    top: -0.8rem;
    z-index: 1;
    display: flex;
    gap: 0.25rem;
    margin: -0.8rem -0.8rem 0.6rem;
    padding: 0.6rem 0.8rem;
    background: #0f1511;
  }
  .tabs .close {
    margin-left: auto;
  }
  .back {
    margin-bottom: 0.6rem;
  }
  .setting {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.8rem;
    font-size: var(--t-sm);
  }
  .pbp {
    display: grid;
    grid-template-columns: 4.2rem auto 1fr auto;
    gap: 0.4rem;
    align-items: baseline;
    font-size: var(--t-sm);
    padding: 0.2rem 0;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
  }
  .error {
    position: absolute;
    inset: 0;
    display: grid;
    place-content: center;
    text-align: center;
    background: rgba(0, 0, 0, 0.7);
  }
  .controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem 0.7rem;
    padding: 0.4rem 0.6rem;
    background: #0f1511;
    border-top: 2px solid #222;
  }
  .group {
    display: flex;
  }
  .group button {
    border-radius: 0;
  }
  .group button:first-child {
    border-radius: 3px 0 0 3px;
  }
  .group button:last-child {
    border-radius: 0 3px 3px 0;
  }
  .group button + button {
    border-left: none;
  }
  .speed {
    min-width: 3.2rem;
    text-align: center;
  }
  .camera {
    min-width: 7.2rem;
    text-align: left;
  }
  .right {
    display: flex;
    gap: 0.4rem;
    margin-left: auto;
  }
  @media (max-width: 640px) {
    .lower {
      bottom: 4.4rem;
    }
    .call,
    .feed {
      display: none;
    }
    .controls {
      gap: 0.3rem;
      padding: 0.3rem;
    }
    .controls button {
      padding: 0.45rem 0.55rem;
    }
  }
</style>
