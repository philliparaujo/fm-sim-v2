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
    red_zone: boolean;
    two_minute: boolean;
    explosive: boolean;
    sacks: boolean;
  };
  export type WatchSpec = {
    mode: "full" | "key" | "highlights";
    coach: "off" | "every" | "situations";
    situations: Situations;
    rules: KeyRules;
    /** Another game of the week to watch (its index in the week's games); unset for yours. */
    game?: number;
  };

  const PREFS = "fm-sim-watch";
  const DEFAULTS: WatchSpec = {
    mode: "key",
    coach: "off",
    situations: { third_down: true, fourth_down: true, red_zone: true, two_minute: true, two_point: true },
    rules: {
      scoring: true,
      turnovers: true,
      third_down: true,
      fourth_down: true,
      red_zone: true,
      two_minute: true,
      explosive: true,
      sacks: true,
    },
  };

  export function loadWatchPrefs(): WatchSpec {
    try {
      const saved = JSON.parse(localStorage.getItem(PREFS) ?? "null") as Partial<WatchSpec> | null;
      return {
        ...DEFAULTS,
        ...saved,
        situations: { ...DEFAULTS.situations, ...saved?.situations },
        rules: { ...DEFAULTS.rules, ...saved?.rules },
      };
    } catch {
      return structuredClone(DEFAULTS);
    }
  }

  export function saveWatchPrefs(p: WatchSpec) {
    try {
      localStorage.setItem(PREFS, JSON.stringify(p));
    } catch {
      // Not saved; it still applies now.
    }
  }
</script>

<script lang="ts">
  // The game, as TV (Q1): a broadcast package over the field (score bug,
  // down and distance, lower thirds for each play, banners for the big
  // ones), three cameras (§7), speeds, instant replays from any camera,
  // sim to the end of the quarter or the game, the highlight reel and the
  // box score. Coach mode puts a chalkboard up when the game asks you.
  // Phones: tap the field to pause, swipe across it to change camera.
  import { onMount } from "svelte";
  import AudioControls from "../components/AudioControls.svelte";
  import BoxScore from "../components/BoxScore.svelte";
  import { sound } from "../lib/audio";
  import { describe } from "../lib/describe";
  import {
    Broadcast,
    ink,
    matchColors,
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
  import { H, STAGE, loadSim, type Answer, type Decision, type PlayEvent, type PlayInfo, type PlayLog, type SimMeta } from "../lib/sim";
  import { FieldScene, type CameraMode } from "../render/scene";

  type Props = {
    session: Session;
    spec: WatchSpec;
    ondone: (results: GameResult[]) => Promise<void>;
    onquit: () => void;
  };
  let { session, spec, ondone, onquit }: Props = $props();

  type Box = { score: [number, number]; stats: [TeamStats, TeamStats]; players: [PlayerLine[], PlayerLine[]] };
  type Clip = { record: PlayRecord; reason: string; roles: [string, number][] };

  let canvas = $state<HTMLCanvasElement>();
  let stage = $state<HTMLDivElement>();
  let error = $state("");
  let camera = $state<CameraMode>((localStorage.getItem("fm-sim-camera") as CameraMode | null) ?? "broadcast");
  let speed = $state(1);
  let paused = $state(false);
  /** Jersey numbers on the tokens instead of roles (roles by default). */
  let numbers = $state(localStorage.getItem("fm-sim-labels") === "numbers");
  let info = $state<PlayInfo | null>(null);
  let feed = $state<string[]>([]);
  let board = $state({ period: 1, clock: 900, score: [0, 0], possession: 0, stage: 0 });
  let decision = $state<Decision | null>(null);
  let clip = $state("");
  let lower = $state<{ text: string; team: number; big: string } | null>(null);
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
  let teams = $state<[number, number]>([0, 0]);
  let colors = $state<[string, string]>(["#2f7de1", "#e04a3c"]);
  /** Under each abbreviation: the record coming in (from week 2), and the
   * seed in the playoffs. */
  let subs = $state<[string, string]>(["", ""]);

  function teamLine(id: number): string {
    const st = session.state;
    const rec = record(session.teams[id]?.record);
    if (st.stage === "Playoffs") {
      const seed = st.seeds.indexOf(id);
      return seed >= 0 ? `#${seed + 1} seed · ${rec}` : rec;
    }
    return st.stage === "Regular" && st.week >= 1 ? rec : "";
  }

  const t = $derived(teams.map((id) => session.teams[id]));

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
    scene.setTeamColors(colors);
    scene.setMode(camera);
    scene.setOverlays(false);
    scene.setCallouts(true);
    scene.resize(stage.clientWidth, stage.clientHeight);
    prev = b.snapshot();
    curr = prev;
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
      decision ??= JSON.parse(b.pendingDecision()) as Decision | null;
    }
    const playIndex = curr[H.playIndex];
    if (playIndex !== seenPlay) {
      seenPlay = playIndex;
      seenEvents = -1;
      heard = 0;
      info = JSON.parse(b.playInfo()) as PlayInfo;
      scene.setPlay(labeled(info));
      feed = [];
      if (panel === "plays") log = parse<PlayRecord[]>(b.log());
      if (panel === "box" && !clip) box = parse<Box>(b.boxScore());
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
      if (onScreen) hear(playLog.events.slice(heard));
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

  /** "Jalen Hayes" → "J. Hayes". */
  function shortName(full: string): string {
    const parts = full.split(" ");
    return parts.length > 1 ? `${parts[0][0]}. ${parts.slice(1).join(" ")}` : full;
  }

  /** A summary with names for the roles ("WR2" → "J. Smith"), from
   * [role, id] pairs (the play on screen's by default). */
  function named(text: string, roles?: [string, number][]): string {
    const pairs = roles ?? info?.players.map((p) => [p.label, p.id] as [string, number]) ?? [];
    // One-letter roles ("A", "X") only where they stand alone after "to" or "by".
    let out = text;
    for (const [label, id] of [...pairs].sort((a, z) => z[0].length - a[0].length)) {
      const name = session.names[String(id)]?.[0];
      if (!name) continue;
      const pattern = label.length < 2 ? `(?<=\\b(?:to|by) )${label}\\b` : `\\b${label}\\b`;
      out = out.replace(new RegExp(pattern, "g"), name);
    }
    return out;
  }

  function showResult(playLog: PlayLog) {
    const r = playLog.result;
    if (!r || !info) return;
    const has = (type: string) => playLog.events.some((e) => e.type === type);
    let big = "";
    if (r.outcome === "Touchdown") big = "Touchdown";
    else if (r.outcome === "Interception") big = "Interception";
    else if (r.outcome === "FumbleLost") big = "Fumble";
    else if (r.outcome === "Safety") big = "Safety";
    else if (playLog.events.some((e) => e.type === "FieldGoal" && e.good) && info.kick === "Field Goal") big = "Field goal";
    else if (has("Blocked")) big = "Blocked";
    // Whose banner: the scorer's team on a touchdown (a return TD is the
    // receiving team's, not the kicking team's), the defense's on a takeaway
    // or a safety.
    const teamOf = (type: string) => {
      const e = playLog.events.find((x) => x.type === type);
      return typeof e?.carrier === "number" ? info?.players[e.carrier]?.team : undefined;
    };
    let team = big === "Interception" || big === "Fumble" ? 1 - info.possession : info.possession;
    if (big === "Touchdown") team = teamOf("Touchdown") ?? team;
    if (big === "Safety") {
      const tackled = teamOf("Safety");
      team = tackled === undefined ? 1 - info.offense_slots : 1 - tackled;
    }
    lower = { text: named(playLog.summary ?? ""), team, big };
    window.clearTimeout(lowerTimer);
    lowerTimer = window.setTimeout(() => (lower = null), big ? 4200 : 3000);
  }

  /** Sounds for new events (quiet at high speed). */
  function hear(events: PlayEvent[]) {
    if (speed > 4) return;
    for (const e of events) {
      switch (e.type) {
        case "Snap":
          sound.snap();
          break;
        case "Catch":
        case "KickCatch":
          sound.catch();
          break;
        case "Tackle":
          sound.hit(0.5);
          break;
        case "Duel":
          if (e.result === "down" || e.result === "wrapped") sound.hit(e.tech === "big hit" ? 1 : 0.6);
          break;
        case "Sack":
          sound.hit(0.9);
          sound.roar(0.6);
          break;
        case "Fumble":
          sound.hit(0.8);
          sound.roar(0.8);
          break;
        case "Interception":
          sound.roar(1);
          break;
        case "Touchdown":
          sound.roar(1);
          sound.sting();
          break;
        case "Safety":
          sound.roar(0.8);
          break;
        case "FieldGoal":
          if (e.good) sound.roar(0.6);
          else sound.groan();
          break;
        case "Incomplete":
        case "Drop":
          sound.groan();
          break;
        case "Kick":
          sound.kick();
          break;
      }
    }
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
  function nextCamera(by: number) {
    const i = CAMS.findIndex(([c]) => c === camera);
    setCamera(CAMS[(i + by + CAMS.length) % CAMS.length][0]);
  }

  function answer(a: Answer) {
    if (b?.answer(JSON.stringify(a))) decision = null;
  }

  function jump(f: () => void) {
    if (!b) return;
    f();
    decision = null;
    curr = b.snapshot();
    sync(true);
  }
  const replay = () => jump(() => b?.replay());
  const simPeriod = () => jump(() => b?.simPeriod());
  const simToEnd = () => jump(() => b?.simToEnd());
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
    box = parse<Box>(b.boxScore());
    reel = parse<Clip[]>(b.reel());
    panel = "";
  }

  function showReel() {
    final = false;
    panel = "reel";
    if (b) reel = parse<Clip[]>(b.reel());
  }

  function openPanel(p: typeof panel) {
    if (!b) return;
    panel = panel === p ? "" : p;
    if (panel === "box") box = parse<Box>(b.boxScore());
    if (panel === "reel") reel = parse<Clip[]>(b.reel());
    if (panel === "plays") log = parse<PlayRecord[]>(b.log());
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
    if (confirm("Sim the rest of the game?")) simToEnd();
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
    else if (quick && Math.hypot(dx, dy) < 12 && e.pointerType !== "mouse") paused = !paused;
  }

  function key(e: KeyboardEvent) {
    if ((e.target as HTMLElement).closest("input, select, textarea")) return;
    if (e.key === " ") {
      paused = !paused;
      e.preventDefault();
    } else if (e.key === "r" || e.key === "R") replay();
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
        const holding = decision !== null || final;
        if (!paused && !holding) accumulator += elapsed * speed;
        let steps = 0;
        while (accumulator >= dt && steps < 600) {
          b.step(1);
          prev = curr;
          curr = b.snapshot();
          accumulator -= dt;
          steps++;
          sync();
          if (decision || final) {
            accumulator = 0;
            break;
          }
        }
        scene.update(prev, curr, Math.min(accumulator / dt, 1), elapsed, paused ? 0 : elapsed * speed);
        scene.render();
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
      sound.crowd(false);
      scene?.dispose();
      b?.free();
    };
  });

  const periodLabel = (p: number) => (p <= 4 ? ["1ST", "2ND", "3RD", "4TH"][p - 1] : p === 5 ? "OT" : `${p - 4}OT`);
  const clockLabel = (s: number) => {
    const n = Math.max(0, Math.ceil(s));
    return `${Math.floor(n / 60)}:${String(n % 60).padStart(2, "0")}`;
  };
  const modeLabel = { full: "Live", key: "Key moments", highlights: "Highlights" } as const;
  const SPEEDS = [0.5, 1, 2, 4, 8];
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
      <div class="tag bc" class:replay={clip}>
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

      <!-- Lower third: the result of the play. -->
      {#if lower}
        {#if lower.big}
          <div class="big bc" style:background={colors[lower.team]} style:color={ink(colors[lower.team])}>
            <b>{lower.big}</b><span>{t[lower.team].name}</span>
          </div>
        {/if}
        <div class="lower bc" style:--c={colors[lower.team]}>
          <span class="abbr" style:color={ink(colors[lower.team])}>{t[lower.team].abbr}</span>
          <span class="text">{lower.text}</span>
        </div>
      {/if}

      <!-- The score bug. -->
      <div class="bug bc">
        {#each [1, 0] as k (k)}
          <div class="side" class:mine={teams[k] === session.human} style:background={colors[k]} style:color={ink(colors[k])}>
            {#if teams[k] === session.human}<span class="you" title="Your team">YOU</span>{/if}
            <span class="name">
              <span class="abbr">{t[k].abbr}</span>
              {#if subs[k]}<span class="rec">{subs[k]}</span>{/if}
            </span>
            <span class="tos">
              {#each [0, 1, 2] as n (n)}<i class:used={n >= info.timeouts[k]}></i>{/each}
            </span>
            <span class="pts">{board.score[k]}</span>
            {#if board.possession === k && board.stage !== STAGE.final}<span class="ball">◆</span>{/if}
          </div>
        {/each}
        <div class="clock">
          {#if board.stage === STAGE.final && !clip}FINAL{:else}{periodLabel(board.period)} <b>{clockLabel(board.clock)}</b>{/if}
        </div>
        {#if board.stage !== STAGE.final || clip}<div class="down">{info.situation}</div>{/if}
      </div>

      {#if feed.length && camera !== "all22"}
        <ol class="feed">{#each feed as line, k (k)}<li>{line}</li>{/each}</ol>
      {/if}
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
              <span class="team" style:background={colors[k]} style:color={ink(colors[k])}>{t[k].abbr} <b>{box.score[k]}</b></span>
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
        <button class="close" onclick={() => (panel = "")} aria-label="Close">✕</button>
        {#if panel === "box" && box}
          <BoxScore {session} teams={teams} score={box.score} stats={box.stats} players={box.players} />
        {:else if panel === "reel"}
          <h3 class="bc">Highlights</h3>
          {#each reel as c, k (k)}
            <button class="play" onclick={() => playClip(k)}>
              <b>{c.reason}</b> · Q{c.record.period} {c.record.clock} · {t[c.record.team]?.abbr} · {named(c.record.summary, c.roles)}
            </button>
          {:else}
            <p class="muted">No highlights yet.</p>
          {/each}
          {#if isFinal}<button class="primary" onclick={finishGame}>Back to the final</button>{/if}
        {:else if panel === "plays"}
          <h3 class="bc">Play by play</h3>
          {#each [...log].reverse() as r (r.index)}
            <div class="pbp">
              <span class="muted">Q{r.period} {r.clock}</span>
              <span class="chip" style:background={colors[r.team]}></span>
              <span>{r.situation ? `${r.situation}: ` : ""}{r.play} — {r.summary}</span>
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
    <div class="group">
      <button class:active={paused} onclick={() => (paused = !paused)} aria-label={paused ? "Play" : "Pause"}>{paused ? "▶" : "❚❚"}</button>
      {#each SPEEDS as s (s)}
        <button class:active={!paused && speed === s} onclick={() => ((speed = s), (paused = false))}>{s}×</button>
      {/each}
    </div>
    <div class="group">
      {#each CAMS as [c, label] (c)}
        <button class:active={camera === c} onclick={() => setCamera(c)}>{label}</button>
      {/each}
    </div>
    <div class="group">
      {#if clip && clip !== "Replay" && spec.mode === "highlights"}
        <button onclick={skipClip}>Skip to the final</button>
      {:else if clip}
        <button onclick={skipClip}>Back to live</button>
      {:else}
        <button onclick={replay} disabled={final}>Replay</button>
      {/if}
      <button onclick={simPeriod} disabled={isFinal || spec.mode === "highlights"}>Sim quarter</button>
      <button onclick={simToEnd} disabled={isFinal || spec.mode === "highlights"}>Sim game</button>
    </div>
    <div class="group">
      <button class:active={panel === "box"} onclick={() => openPanel("box")}>Box</button>
      <button class:active={panel === "plays"} onclick={() => openPanel("plays")}>Plays</button>
      <button class:active={panel === "reel"} onclick={() => openPanel("reel")}>Reel</button>
    </div>
    <div class="group">
      <button
        class:active={numbers}
        title="Label colors by OVR: gold top 5%, purple top 10%, blue top 25%, red bottom 25%"
        onclick={() => {
          numbers = !numbers;
          localStorage.setItem("fm-sim-labels", numbers ? "numbers" : "roles");
          seenPlay = -1;
          sync();
        }}>{numbers ? "Numbers" : "Roles"}</button
      >
      {#if spec.mode !== "highlights" && coaching()}
        <button
          class:active={coachOn}
          onclick={() => {
            coachOn = !coachOn;
            applyCoach();
          }}>Coach {coachOn ? "on" : "off"}</button
        >
      {/if}
    </div>
    <AudioControls />
    <button class="leave" onclick={leave}>{isFinal ? "Final" : "Leave"}</button>
  </div>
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
    font-size: 0.95rem;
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
    font-size: 0.85rem;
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
  .bug {
    position: absolute;
    left: 50%;
    bottom: 0.8rem;
    transform: translateX(-50%);
    display: flex;
    align-items: stretch;
    background: #111;
    box-shadow: 0 4px 14px #000a;
    font-size: 1.15rem;
    white-space: nowrap;
  }
  .side {
    position: relative;
    display: flex;
    align-items: center;
    gap: 0.45rem;
    padding: 0.25rem 0.7rem;
    min-width: 7.5rem;
  }
  .side .name {
    display: flex;
    flex-direction: column;
    line-height: 1.05;
  }
  .side .abbr {
    font-size: 1.25rem;
    font-weight: 800;
  }
  .side .rec {
    font-size: 0.68rem;
    font-weight: 600;
    opacity: 0.85;
    white-space: nowrap;
  }
  .side .pts {
    margin-left: auto;
    font-size: 1.6rem;
    font-weight: 800;
    min-width: 1.6rem;
    text-align: right;
  }
  .side.mine {
    box-shadow: inset 0 -4px 0 var(--gold);
  }
  .side .you {
    position: absolute;
    left: 50%;
    top: -1.25rem;
    transform: translateX(-50%);
    padding: 0 0.5rem;
    background: var(--gold);
    color: #111;
    font-size: 0.8rem;
    font-weight: 800;
    letter-spacing: 0.08em;
    line-height: 1.25rem;
    border-radius: 3px 3px 0 0;
  }
  .side .ball {
    position: absolute;
    left: 0.15rem;
    top: 0.05rem;
    font-size: 0.6rem;
    color: var(--gold);
  }
  .tos {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .tos i {
    display: block;
    width: 0.8rem;
    height: 3px;
    background: currentColor;
  }
  .tos i.used {
    opacity: 0.2;
  }
  .clock {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    padding: 0 0.8rem;
    background: #1d2420;
    color: #fff;
  }
  .down {
    display: flex;
    align-items: center;
    padding: 0 0.8rem;
    background: var(--gold);
    color: #111;
    font-weight: 700;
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
    font-size: 1.05rem;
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
    font-size: 1rem;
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
    font-size: 0.75rem;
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
    font-size: 0.9rem;
    line-height: 1.4;
    z-index: 5;
  }
  .coach .head {
    font-size: 1.1rem;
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
    font-size: 1.8rem;
    margin-bottom: 0.7rem;
  }
  .score .team {
    padding: 0.2rem 0.9rem;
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
    width: min(34rem, 100%);
    z-index: 8;
    overflow: auto;
    padding: 0.8rem;
    background: rgba(12, 16, 13, 0.96);
    border-left: 3px solid var(--gold);
  }
  .drawer .close {
    float: right;
  }
  .drawer h3 {
    margin: 0 0 0.5rem;
    color: var(--gold);
  }
  .play {
    display: block;
    width: 100%;
    text-align: left;
    margin-bottom: 0.3rem;
  }
  .pbp {
    display: grid;
    grid-template-columns: 4.6rem 0.6rem 1fr 3rem;
    gap: 0.4rem;
    align-items: baseline;
    font-size: 0.8rem;
    padding: 0.2rem 0;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
  }
  .chip {
    width: 0.6rem;
    height: 0.6rem;
    border-radius: 2px;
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
  .leave {
    margin-left: auto;
  }
  @media (max-width: 640px) {
    .bug {
      font-size: 0.9rem;
      bottom: 0.4rem;
    }
    .side {
      min-width: 5.2rem;
      padding: 0.2rem 0.45rem;
    }
    .side .abbr {
      font-size: 1rem;
    }
    .side .pts {
      font-size: 1.25rem;
    }
    .down {
      display: none;
    }
    .lower {
      bottom: 3.2rem;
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
