<script lang="ts">
  // Sim viewer: runs a WASM game at a fixed 30 Hz, interpolates between ticks
  // for smooth rendering, and shows the score, each play's calls, events and
  // result. Coach mode hands one team's decisions to the watcher.
  import { onMount } from "svelte";
  import {
    H,
    STAGE,
    Sim,
    loadSim,
    type Answer,
    type Decision,
    type PlayEvent,
    type PlayInfo,
    type PlayLog,
    type SimMeta,
  } from "./lib/sim";
  import { FieldScene, TEAM_COLORS, type CameraMode } from "./render/scene";

  // Optional URL overrides for debugging and sharing views:
  // ?cam=game&seed=7&speed=4&overlays=0&callouts=0 (cam: all22, broadcast, game);
  // &skip=600 starts that many ticks in, &pause=1 starts paused (to look at a moment);
  // &coach=0 (or 1) coaches that team, &calls=1 also picks its play calls.
  const params = new URLSearchParams(window.location.search);
  const skip = Math.max(0, Math.floor(Number(params.get("skip")) || 0));

  let canvas = $state<HTMLCanvasElement>();
  let stage = $state<HTMLDivElement>();
  let status = $state("Loading simulation…");
  const cams: CameraMode[] = ["all22", "broadcast", "game"];
  let mode = $state<CameraMode>(cams.find((c) => c === params.get("cam")) ?? "game");
  let speed = $state(Number(params.get("speed")) || 1);
  let paused = $state(params.get("pause") === "1");
  let overlays = $state(params.get("overlays") !== "0");
  let callouts = $state(params.get("callouts") !== "0");
  let seed = $state(Number(params.get("seed")) || 1);
  let tick = $state(0);
  let hash = $state("");
  let tickHz = $state(30);
  let info = $state<PlayInfo | null>(null);
  let feed = $state<string[]>([]);
  let summary = $state("");
  let board = $state({ period: 1, clock: 900, score: [0, 0], possession: 0, stage: 0 });
  let coach = $state(params.get("coach") === "0" ? 0 : params.get("coach") === "1" ? 1 : -1);
  let coachCalls = $state(params.get("calls") === "1");
  let decision = $state<Decision | null>(null);
  const TEAM_NAMES = ["Blue", "Red"];

  let meta: SimMeta | null = null;
  let sim: Sim | null = null;
  let scene: FieldScene | null = null;
  let prev: Float32Array = new Float32Array();
  let curr: Float32Array = new Float32Array();
  let accumulator = 0;
  let seenPlay = -1;
  let seenEvents = -1;

  function restart() {
    if (!meta || !canvas || !stage) return;
    sim?.free();
    scene?.dispose();
    sim = new Sim(BigInt(Math.max(0, Math.floor(seed))));
    sim.setCoach(coach, coachCalls);
    decision = null;
    if (skip > 1) sim.step(skip - 1);
    prev = sim.snapshot();
    if (skip > 0) sim.step(1);
    curr = sim.snapshot();
    accumulator = 0;
    hash = "";
    summary = "";
    seenPlay = -1;
    seenEvents = -1;
    scene = new FieldScene(canvas, meta);
    scene.setMode(mode);
    scene.setOverlays(overlays);
    scene.setCallouts(callouts);
    scene.resize(stage.clientWidth, stage.clientHeight);
    syncPlay();
  }

  function setCamera(next: CameraMode) {
    mode = next;
    scene?.setMode(next);
  }

  function toggleOverlays() {
    overlays = !overlays;
    scene?.setOverlays(overlays);
  }

  function setCoach(team: number, calls: boolean) {
    coach = team;
    coachCalls = calls;
    sim?.setCoach(team, calls);
  }

  function answer(a: Answer) {
    if (sim?.answer(JSON.stringify(a))) decision = null;
  }

  function clockLabel(seconds: number): string {
    const s = Math.max(0, Math.ceil(seconds));
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
  }

  function periodLabel(p: number): string {
    return p <= 4 ? `Q${p}` : p === 5 ? "OT" : `${p - 4}OT`;
  }

  function toggleCallouts() {
    callouts = !callouts;
    scene?.setCallouts(callouts);
  }

  /** Pulls per-play facts from the sim when the play or its event count changes. */
  function syncPlay() {
    if (!sim || !scene) return;
    board = {
      period: curr[H.period],
      clock: curr[H.clock],
      score: [curr[H.score0], curr[H.score1]],
      possession: curr[H.possession],
      stage: curr[H.stage],
    };
    if (curr[H.stage] === STAGE.waiting) {
      decision ??= JSON.parse(sim.pendingDecision()) as Decision | null;
    }
    // A new game starts at play 0, never the index the last one ended on.
    const playIndex = curr[H.playIndex];
    if (playIndex !== seenPlay) {
      seenPlay = playIndex;
      seenEvents = -1;
      info = JSON.parse(sim.playInfo()) as PlayInfo;
      scene.setPlay(info);
      feed = [];
    }
    const events = curr[H.events];
    if (events !== seenEvents && info) {
      seenEvents = events;
      const log = JSON.parse(sim.playLog()) as PlayLog;
      scene.setLog(log);
      const labels = info.players.map((p) => p.label);
      feed = log.events
        .map((e) => describe(e, labels))
        .filter((line): line is string => line !== null)
        .slice(-6);
      if (log.summary) summary = log.summary;
    }
  }

  function describe(e: PlayEvent, labels: string[]): string | null {
    const who = (key: string) => labels[Number(e[key])] ?? "?";
    const at = `${(e.tick / tickHz).toFixed(1)}s`;
    const text = (() => {
      switch (e.type) {
        case "Snap":
          return "Snap";
        case "Handoff":
          return `Handoff to ${who("to")}`;
        case "Pitch":
          return `${who("from")} pitches to ${who("to")}`;
        case "Throw":
          return `${who("passer")} throws to ${who("target")} (${String(e.trajectory)}, ${String(e.placement)})`;
        case "Jam":
          return e.won ? `${who("defender")} jams ${who("receiver")}` : `${who("receiver")} beats the jam`;
        case "ThrowAway":
          return `${who("passer")} throws it away`;
        case "Catch":
          return e.contested
            ? `Contested catch by ${who("player")}`
            : `Caught by ${who("player")} (${Number(e.separation).toFixed(1)} yd open)`;
        case "Fingertips":
          return `Off ${who("player")}'s fingertips`;
        case "Tip":
          return `Tipped by ${who("player")}`;
        case "PunchOut":
          return `${who("player")} punches it away from ${who("receiver")}`;
        case "KnockedLoose":
          return `${who("by")} knocks it loose from ${who("player")}`;
        case "CaughtOutOfBounds":
          return `${who("player")} catches it out of bounds`;
        case "Drop":
          return `Dropped by ${who("player")}`;
        case "Breakup":
          return `Broken up by ${who("player")}`;
        case "Batted":
          return `Batted down by ${who("player")}`;
        case "Interception":
          return `Intercepted by ${who("player")}`;
        case "Shed":
          return `${who("player")} sheds ${who("blocker")}`;
        case "BeatBlock":
          return `${who("rusher")} beats ${who("blocker")} with a ${String(e.using)}`;
        case "Pressure":
          return `Pressure from ${who("by")}`;
        case "Scramble":
          return `${who("passer")} scrambles`;
        case "Duel": {
          const mv = String(e.mv);
          const tries = mv === "run through" ? `${who("carrier")} runs at ${who("defender")}` : `${who("carrier")} tries a ${mv} on ${who("defender")}`;
          const res: Record<string, string> = {
            escaped: `${who("defender")} misses (${String(e.tech)})`,
            wrapped: `${who("defender")} wraps him up`,
            gang: `${who("defender")} piles on`,
            down: `${who("defender")} brings him down (${String(e.tech)})`,
            pushed: `${who("defender")} pushes him out`,
          };
          const result = String(e.result);
          if (result === "gang") return res.gang;
          if (result === "broke free") return `${who("carrier")} breaks free from ${who("defender")}`;
          return `${tries}: ${res[result] ?? result}`;
        }
        case "Fumble":
          return `FUMBLE! ${who("by")} knocks it from ${who("carrier")}`;
        case "Recovery":
          return e.scoop ? `${who("player")} scoops it up` : `${who("player")} recovers`;
        case "Tackle":
          return `Tackled by ${who("tackler")}`;
        case "Sack":
          return `Sacked by ${who("by")}`;
        case "OutOfBounds":
          return "Out of bounds";
        case "Touchdown":
          return "Touchdown";
        case "Safety":
          return "Safety";
        case "Incomplete":
          return "Incomplete";
        case "Kick":
          return `${who("kicker")}: ${String(e.kind)}`;
        case "Blocked":
          return `BLOCKED by ${who("by")}`;
        case "KickCatch":
          return e.fair ? `Fair catch by ${who("player")}` : `Fielded by ${who("player")}`;
        case "Muff":
          return `MUFFED by ${who("player")}`;
        case "FieldGoal":
          return e.good ? "It's good" : "No good";
        case "Touchback":
          return "Touchback";
        case "Downed":
          return Number(e.player) === 255 ? "Comes to rest" : `Downed by ${who("player")}`;
        case "Kneel":
          return "Kneel";
        case "Spike":
          return "Spiked to stop the clock";
        default:
          return null;
      }
    })();
    return text && `${at}  ${text}`;
  }

  onMount(() => {
    let raf = 0;
    let last = performance.now();
    let disposed = false;

    const frame = (now: number) => {
      const elapsed = Math.min((now - last) / 1000, 0.25);
      last = now;
      if (sim && scene && meta) {
        const dt = 1 / meta.tickHz;
        if (!paused) accumulator += elapsed * speed;
        let steps = 0;
        while (accumulator >= dt && steps < 240) {
          sim.step(1);
          prev = curr;
          curr = sim.snapshot();
          accumulator -= dt;
          steps++;
          syncPlay();
        }
        scene.update(prev, curr, Math.min(accumulator / dt, 1), elapsed, paused ? 0 : elapsed * speed);
        scene.render();
        tick = sim.tick();
      }
      raf = requestAnimationFrame(frame);
    };

    const observer = new ResizeObserver(() => {
      if (stage) scene?.resize(stage.clientWidth, stage.clientHeight);
    });
    if (stage) observer.observe(stage);

    loadSim()
      .then((m) => {
        if (disposed) return;
        meta = m;
        tickHz = m.tickHz;
        restart();
        status = "";
        raf = requestAnimationFrame(frame);
      })
      .catch((err: unknown) => {
        status = `Failed to load the simulation: ${String(err)}`;
      });

    return () => {
      disposed = true;
      cancelAnimationFrame(raf);
      observer.disconnect();
      scene?.dispose();
      sim?.free();
    };
  });
</script>

<main>
  <header>
    <div class="brand">
      <span class="name">FM SIM</span>
      <span class="sub">v2 · game viewer (phase 5)</span>
    </div>
    <div class="controls">
      <div class="group" role="group" aria-label="Camera">
        <button class:active={mode === "all22"} onclick={() => setCamera("all22")}>All-22</button>
        <button class:active={mode === "broadcast"} onclick={() => setCamera("broadcast")}>
          Broadcast
        </button>
        <button class:active={mode === "game"} onclick={() => setCamera("game")}>Game</button>
      </div>
      <div class="group" role="group" aria-label="Speed">
        <button class:active={paused} onclick={() => (paused = !paused)}>
          {paused ? "Play" : "Pause"}
        </button>
        {#each [0.25, 1, 4] as s (s)}
          <button class:active={!paused && speed === s} onclick={() => ((speed = s), (paused = false))}>
            {s}×
          </button>
        {/each}
      </div>
      <div class="group" role="group" aria-label="Coach">
        <button class:active={coach < 0} onclick={() => setCoach(-1, coachCalls)}>AI</button>
        {#each TEAM_NAMES as name, t (t)}
          <button class:active={coach === t} onclick={() => setCoach(t, coachCalls)}>Coach {name}</button>
        {/each}
        <button class:active={coachCalls} disabled={coach < 0} onclick={() => setCoach(coach, !coachCalls)}>
          Call plays
        </button>
      </div>
      <button class:active={overlays} onclick={toggleOverlays}>Overlays</button>
      <button class:active={callouts} onclick={toggleCallouts}>Callouts</button>
      <label class="seed">
        Seed
        <input type="number" min="0" bind:value={seed} onchange={restart} />
      </label>
      <button onclick={() => (hash = sim?.stateHash() ?? "")}>Hash</button>
      <span class="readout">
        t {(tick / tickHz).toFixed(1)}s{hash ? ` · ${hash}` : ""}
      </span>
    </div>
  </header>
  <div class="stage" bind:this={stage}>
    <canvas bind:this={canvas}></canvas>
    {#if info}
      <aside class="hud">
        <div class="bug">
          {#each TEAM_NAMES as name, t (t)}
            <span class="team" style:border-color={TEAM_COLORS[t]}>
              {name}
              <b>{board.score[t]}</b>{#if board.possession === t && board.stage !== STAGE.final}<i>●</i>{/if}
            </span>
          {/each}
          <span class="clock">
            {board.stage === STAGE.final ? "Final" : `${periodLabel(board.period)} ${clockLabel(board.clock)}`}
          </span>
        </div>
        <div class="situation">{info.situation}</div>
        {#if info.kick}
          <div class="call">
            <span class="off" style:color={TEAM_COLORS[info.possession]}>{TEAM_NAMES[info.possession].toUpperCase().slice(0, 3)}</span>
            {info.play} · timeouts {info.timeouts[0]}–{info.timeouts[1]}
          </div>
        {:else}
          <div class="call">
            <span class="off" style:color={TEAM_COLORS[info.offense_slots]}>OFF</span>
            {info.formation} ({info.personnel}) · {info.play}
          </div>
          <div class="call">
            <span class="def" style:color={TEAM_COLORS[1 - info.offense_slots]}>DEF</span>
            {info.package} · {info.coverage}
          </div>
        {/if}
        {#if feed.length}
          <ol class="feed">
            {#each feed as line, k (k)}<li>{line}</li>{/each}
          </ol>
        {/if}
        {#if summary}<div class="summary">{summary}</div>{/if}
      </aside>
    {/if}
    {#if decision}
      <aside class="decision">
        <div class="situation">{TEAM_NAMES[decision.team]}: {decision.situation} · {decision.clock}</div>
        {#if decision.type === "Timeout"}
          <div>Call a timeout?{decision.recommended ? " (recommended)" : ""}</div>
          <button onclick={() => answer({ Timeout: true })}>Timeout</button>
          <button onclick={() => answer({ Timeout: false })}>Let it run</button>
        {:else if decision.type === "FourthDown"}
          {@const d = decision}
          <div>4th down. Expected points: go {d.values.go.toFixed(2)}, punt {d.values.punt.toFixed(2)}{d.values.field_goal === null ? "" : `, field goal ${d.values.field_goal.toFixed(2)} (${Math.round(d.fg_chance * 100)}%)`}</div>
          {#each ["Go", "Punt", "FieldGoal"] as const as c (c)}
            <button class:active={d.recommended === c} disabled={c === "FieldGoal" && d.values.field_goal === null} onclick={() => answer({ FourthDown: c })}>
              {c === "FieldGoal" ? "Field goal" : c}
            </button>
          {/each}
        {:else if decision.type === "Try"}
          {@const d = decision}
          {#each ["Kick", "TwoPoint"] as const as c (c)}
            <button class:active={d.recommended === c} onclick={() => answer({ Try: c })}>
              {c === "Kick" ? "Kick the extra point" : "Go for two"}
            </button>
          {/each}
        {:else}
          <div>{decision.type === "OffenseCall" ? "Offense" : "Defense"}: pick a call</div>
          {#each decision.options as option, k (k)}
            <button class:active={k === 0} onclick={() => answer({ Call: k })}>{option}</button>
          {/each}
        {/if}
      </aside>
    {/if}
    {#if status}<p class="status">{status}</p>{/if}
  </div>
</main>

<style>
  main {
    display: flex;
    flex-direction: column;
    height: 100dvh;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem 1rem;
    padding: 0.5rem 0.75rem;
    background: #0f1511;
    border-bottom: 2px solid #e8c547;
  }
  .brand {
    display: flex;
    align-items: baseline;
    gap: 0.6rem;
  }
  .name {
    font-weight: 800;
    font-size: 1.25rem;
    letter-spacing: 0.06em;
  }
  .sub {
    color: #9aa79d;
    font-size: 0.8rem;
  }
  .controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
  }
  .group {
    display: flex;
  }
  .group button + button {
    border-left: none;
  }
  button {
    font: inherit;
    font-size: 0.8rem;
    padding: 0.3rem 0.6rem;
    color: #e9efe9;
    background: #18211b;
    border: 1px solid #34443a;
    cursor: pointer;
  }
  button.active {
    background: #e8c547;
    color: #111;
    border-color: #e8c547;
  }
  .seed {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    font-size: 0.8rem;
    color: #9aa79d;
  }
  .seed input {
    width: 5.5rem;
    font: inherit;
    padding: 0.25rem 0.4rem;
    color: #e9efe9;
    background: #18211b;
    border: 1px solid #34443a;
  }
  .readout {
    font-variant-numeric: tabular-nums;
    font-size: 0.8rem;
    color: #9aa79d;
  }
  .stage {
    position: relative;
    flex: 1;
    min-height: 0;
  }
  canvas {
    display: block;
    width: 100%;
    height: 100%;
  }
  .hud {
    position: absolute;
    top: 0.6rem;
    left: 0.6rem;
    max-width: min(26rem, calc(100% - 1.2rem));
    padding: 0.55rem 0.7rem;
    background: rgba(10, 14, 11, 0.82);
    border-left: 3px solid #e8c547;
    font-size: 0.8rem;
    line-height: 1.35;
    pointer-events: none;
  }
  .bug {
    display: flex;
    gap: 0.6rem;
    align-items: baseline;
    margin-bottom: 0.3rem;
    font-variant-numeric: tabular-nums;
  }
  .bug .team {
    padding-left: 0.35rem;
    border-left: 4px solid;
  }
  .bug b {
    margin-left: 0.3rem;
    font-size: 1.05rem;
  }
  .bug i {
    margin-left: 0.2rem;
    font-style: normal;
    font-size: 0.6rem;
    color: #e8c547;
  }
  .bug .clock {
    margin-left: auto;
    color: #cfd8d1;
  }
  .decision {
    position: absolute;
    right: 0.6rem;
    bottom: 0.6rem;
    max-width: min(30rem, calc(100% - 1.2rem));
    padding: 0.55rem 0.7rem;
    background: rgba(10, 14, 11, 0.92);
    border-left: 3px solid #e8c547;
    font-size: 0.8rem;
    line-height: 1.5;
  }
  .decision button {
    margin: 0.3rem 0.3rem 0 0;
  }
  button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .situation {
    font-weight: 800;
    font-size: 0.95rem;
    letter-spacing: 0.02em;
    margin-bottom: 0.2rem;
  }
  .call {
    color: #cfd8d1;
  }
  .off,
  .def {
    display: inline-block;
    width: 2.2rem;
    font-weight: 700;
    font-size: 0.7rem;
  }
  .feed {
    margin: 0.35rem 0 0;
    padding: 0;
    list-style: none;
    color: #9aa79d;
    font-variant-numeric: tabular-nums;
  }
  .summary {
    margin-top: 0.35rem;
    font-weight: 700;
    color: #e8c547;
  }
  .status {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    margin: 0;
    color: #9aa79d;
  }
</style>
