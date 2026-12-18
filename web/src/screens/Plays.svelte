<script lang="ts">
  // The plays of the week and of the season, on the broadcast field: the
  // league keeps each week's best plays (`League.plays`, rated on yards,
  // scores, takeaways, broken tackles and how late and close the game was)
  // so they can be watched again. Pick one from the list, or let them run
  // one after another; any camera, any speed, again from the snap.
  import { onMount } from "svelte";
  import AudioControls from "../components/AudioControls.svelte";
  import TeamTag from "../components/TeamTag.svelte";
  import { sound } from "../lib/audio";
  import { after, matchColors, namedSummary, parse, tierColor, type Clip, type SavedPlay, type Session } from "../lib/league";
  import { H, loadSim, type PlayInfo, type PlayLog, type SimMeta } from "../lib/sim";
  import { FieldScene, type CameraMode } from "../render/scene";

  type Props = { session: Session; rev: number; start: number; onback: () => void };
  let { session, rev, start, onback }: Props = $props();

  const plays = $derived(after(rev, () => parse<SavedPlay[]>(session.league.plays())));
  const week = $derived(plays.filter((p) => p.latest));
  const season = $derived(plays.slice(0, 10));
  /** The list stepped through: the week's plays, then the season's. */
  const order = $derived([...week, ...season.filter((p) => !p.latest)]);

  let canvas = $state<HTMLCanvasElement>();
  let stage = $state<HTMLDivElement>();
  // svelte-ignore state_referenced_locally
  let current = $state(start);
  let error = $state("");
  let speed = $state(1);
  let paused = $state(false);
  let auto = $state(true);
  let done = $state(false);
  let camera = $state<CameraMode>((localStorage.getItem("fm-sim-camera") as CameraMode | null) ?? "broadcast");
  let board = $state({ period: 1, clock: 0, score: [0, 0] });
  let info = $state<PlayInfo | null>(null);

  let meta: SimMeta | null = null;
  let clip: Clip | null = null;
  let scene: FieldScene | null = null;
  let prev: Float32Array = new Float32Array();
  let curr: Float32Array = new Float32Array();
  let accumulator = 0;
  let doneAt = 0;
  let seenEvents = -1;
  let heard = 0;

  const play = $derived(plays.find((p) => p.i === current) ?? null);
  const colors = $derived(play ? matchColors(session.teams[play.home], session.teams[play.away]) : (["#fff", "#000"] as [string, string]));

  function load(i: number) {
    if (!meta || !scene) return;
    clip?.free();
    clip = null;
    try {
      clip = session.league.clip(i);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      return;
    }
    current = i;
    done = false;
    doneAt = 0;
    seenEvents = -1;
    heard = 0;
    const p = plays.find((x) => x.i === i);
    if (p) scene.setTeamColors(matchColors(session.teams[p.home], session.teams[p.away]));
    const raw = JSON.parse(clip.playInfo()) as PlayInfo;
    info = raw;
    scene.setPlay({
      ...raw,
      players: raw.players.map((x) => {
        const n = session.names[String(x.id)];
        return { ...x, color: (n && tierColor(n[4])) ?? undefined, name: n ? n[0].split(" ").slice(-1)[0] : undefined };
      }),
    });
    prev = clip.snapshot();
    curr = prev;
    readBoard();
  }

  function readBoard() {
    board = { period: curr[H.period], clock: curr[H.clock], score: [curr[H.score0], curr[H.score1]] };
  }

  function step(by: number) {
    const k = order.findIndex((p) => p.i === current);
    const next = order[k + by];
    if (next) load(next.i);
  }

  function again() {
    if (!clip) return;
    clip.restart();
    done = false;
    doneAt = 0;
    seenEvents = -1;
    heard = 0;
    prev = clip.snapshot();
    curr = prev;
  }

  function setCamera(next: CameraMode) {
    camera = next;
    scene?.setMode(next);
    try {
      localStorage.setItem("fm-sim-camera", next);
    } catch {
      // Not remembered; it still applies now.
    }
  }

  function key(e: KeyboardEvent) {
    if (e.key === " ") {
      paused = !paused;
      e.preventDefault();
    } else if (e.key === "ArrowRight") step(1);
    else if (e.key === "ArrowLeft") step(-1);
    else if (e.key === "r" || e.key === "R") again();
    else if (e.key === "Escape") onback();
  }

  onMount(() => {
    let raf = 0;
    let last = performance.now();
    let disposed = false;
    sound.crowd(true);
    const frame = (now: number) => {
      const elapsed = Math.min((now - last) / 1000, 0.25);
      last = now;
      if (clip && scene && meta) {
        const dt = 1 / meta.tickHz;
        if (!paused && !done) accumulator += elapsed * speed;
        while (accumulator >= dt && clip && !done) {
          clip.step(1);
          prev = curr;
          curr = clip.snapshot();
          accumulator -= dt;
          const events = curr[H.events];
          if (events !== seenEvents) {
            seenEvents = events;
            const log = JSON.parse(clip.playLog()) as PlayLog;
            scene.setLog(log);
            for (const e of log.events.slice(heard)) {
              if (e.type === "Snap") sound.snap();
              else if (e.type === "Catch") sound.catch();
              else if (e.type === "Tackle" || e.type === "Sack") sound.hit(0.7);
              else if (e.type === "Touchdown" || e.type === "Interception") sound.roar(1);
            }
            heard = log.events.length;
          }
          if (clip.isDone()) {
            done = true;
            doneAt = now;
            accumulator = 0;
          }
        }
        readBoard();
        if (done && auto && !paused && doneAt && now - doneAt > 1500) {
          const k = order.findIndex((p) => p.i === current);
          if (k + 1 < order.length) load(order[k + 1].i);
          else doneAt = 0;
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
    Promise.all([loadSim(), document.fonts.load('700 40px "Barlow Condensed"').catch(() => [])])
      .then(([m]) => {
        if (disposed || !canvas || !stage) return;
        meta = m;
        scene = new FieldScene(canvas, m);
        scene.setMode(camera);
        scene.setOverlays(false);
        scene.setCallouts(true);
        scene.resize(stage.clientWidth, stage.clientHeight);
        load(plays.some((p) => p.i === start) ? start : (order[0]?.i ?? 0));
        raf = requestAnimationFrame(frame);
      })
      .catch((e: unknown) => (error = String(e)));
    return () => {
      disposed = true;
      cancelAnimationFrame(raf);
      observer.disconnect();
      window.removeEventListener("keydown", key);
      sound.crowd(false);
      scene?.dispose();
      clip?.free();
    };
  });

  const periodLabel = (p: number) => (p <= 4 ? ["1ST", "2ND", "3RD", "4TH"][p - 1] : p === 5 ? "OT" : `${p - 4}OT`);
  const clockLabel = (s: number) => {
    const n = Math.max(0, Math.ceil(s));
    return `${Math.floor(n / 60)}:${String(n % 60).padStart(2, "0")}`;
  };
  const CAMS: [CameraMode, string][] = [
    ["broadcast", "Broadcast"],
    ["game", "Game"],
    ["all22", "All-22"],
  ];
</script>

<div class="plays">
  <aside>
    <button class="back" onclick={onback}>← Back</button>
    {#each [["Plays of the week", week], ["Plays of the season", season]] as [title, list] (title)}
      {#if (list as SavedPlay[]).length}
        <h2 class="bc">{title}{title === "Plays of the week" && week[0] ? ` · ${week[0].label}` : ""}</h2>
        {#each list as SavedPlay[] as p, k (p.i)}
          <button class="item" class:on={p.i === current} onclick={() => load(p.i)}>
            <span class="rank bc">{k + 1}</span>
            <TeamTag team={session.teams[p.team]} />
            <span class="what">
              <b>{p.reason}</b>
              <span class="muted">{title === "Plays of the season" ? `${p.label} · ` : ""}Q{p.record.period} {p.record.clock}</span>
              <small>{namedSummary(session, p.record.summary, p.roles)}</small>
            </span>
          </button>
        {/each}
      {/if}
    {:else}
      <p class="muted">No plays yet: the best plays of each week are kept here.</p>
    {/each}
  </aside>
  <div class="main">
    <div class="stage" bind:this={stage}>
      <canvas bind:this={canvas}></canvas>
      {#if play}
        <div class="tag bc">{play.latest ? "Play of the week" : "Play of the season"} · {play.reason}</div>
        <div class="bug bc">
          {#each [1, 0] as k (k)}
            {@const team = session.teams[k === 0 ? play.home : play.away]}
            <span class="side" style:background={colors[k]}>
              <TeamTag {team} color={colors[k]} size="1.1rem" />
              <b>{board.score[k]}</b>
            </span>
          {/each}
          <span class="clock">{periodLabel(board.period)} {clockLabel(board.clock)}</span>
          {#if info}<span class="sit">{info.situation}</span>{/if}
        </div>
        {#if done}
          <div class="lower">
            <TeamTag team={session.teams[play.team]} />
            <span>{namedSummary(session, play.record.summary, play.roles)}</span>
          </div>
        {/if}
      {/if}
      {#if error}<p class="error">{error}</p>{/if}
    </div>
    <div class="controls">
      <div class="group">
        <button onclick={() => step(-1)} aria-label="Previous play" title="Previous (←)">⏮</button>
        <button class:active={paused} onclick={() => (paused = !paused)} aria-label={paused ? "Play" : "Pause"}>{paused ? "▶" : "❚❚"}</button>
        <button onclick={again} title="From the snap (R)">⟲ Again</button>
        <button onclick={() => step(1)} aria-label="Next play" title="Next (→)">⏭</button>
      </div>
      <div class="group">
        {#each [0.25, 0.5, 1, 2] as s (s)}
          <button class:active={!paused && speed === s} onclick={() => ((speed = s), (paused = false))}>{s}×</button>
        {/each}
      </div>
      <div class="group">
        {#each CAMS as [c, label] (c)}
          <button class:active={camera === c} onclick={() => setCamera(c)}>{label}</button>
        {/each}
      </div>
      <label class="auto"><input type="checkbox" bind:checked={auto} /> Play them all</label>
      <AudioControls />
    </div>
  </div>
</div>

<style>
  .plays {
    display: grid;
    grid-template-columns: minmax(16rem, 22rem) 1fr;
    height: 100%;
    background: #0b0f0c;
  }
  aside {
    overflow: auto;
    padding: 0.6rem;
    border-right: 1px solid var(--line);
  }
  .back {
    margin-bottom: 0.4rem;
  }
  h2 {
    margin: 0.7rem 0 0.35rem;
    font-size: 1rem;
    color: var(--gold);
  }
  .item {
    display: grid;
    grid-template-columns: 1.1rem auto 1fr;
    gap: 0.4rem;
    align-items: start;
    width: 100%;
    margin-bottom: 0.25rem;
    padding: 0.35rem 0.4rem;
    text-align: left;
    background: rgba(255, 255, 255, 0.03);
  }
  .item.on {
    border-color: var(--gold);
    background: rgba(232, 197, 71, 0.12);
  }
  .item .rank {
    color: var(--gold);
  }
  .item .what {
    display: grid;
    gap: 0.05rem;
    min-width: 0;
  }
  .item .what .muted {
    font-size: 0.75rem;
  }
  .item small {
    font-size: 0.75rem;
    color: #c9d2cb;
  }
  .main {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .stage {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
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
    background: var(--gold);
    color: #111;
    font-size: 0.95rem;
    box-shadow: 0 2px 6px #0008;
  }
  .bug {
    position: absolute;
    left: 50%;
    bottom: 0.8rem;
    transform: translateX(-50%);
    display: flex;
    align-items: stretch;
    background: #111;
    box-shadow: 0 3px 10px #000a;
    font-size: 1.1rem;
  }
  .bug .side {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    padding: 0.2rem 0.6rem;
    background: rgba(0, 0, 0, 0.2);
  }
  .bug .side b {
    min-width: 1.6rem;
    text-align: right;
    color: #fff;
    text-shadow: 0 1px 2px #000;
  }
  .bug .clock,
  .bug .sit {
    display: flex;
    align-items: center;
    padding: 0 0.7rem;
    color: #fff;
  }
  .bug .sit {
    background: #2a2a2a;
    color: var(--gold);
  }
  .lower {
    position: absolute;
    left: 50%;
    bottom: 3.6rem;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 0.5rem;
    max-width: 80%;
    padding: 0.35rem 0.7rem;
    background: rgba(10, 14, 11, 0.9);
    border-left: 4px solid var(--gold);
    font-size: 1rem;
  }
  .controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 1rem;
    padding: 0.4rem 0.6rem;
    border-top: 1px solid var(--line);
  }
  .group {
    display: flex;
    gap: 0.2rem;
  }
  .auto {
    display: flex;
    align-items: center;
    gap: 0.3rem;
    font-size: 0.85rem;
  }
  .error {
    position: absolute;
    top: 3rem;
    left: 1rem;
    color: #ff8a7a;
  }
  @media (max-width: 760px) {
    .plays {
      grid-template-columns: 1fr;
      grid-template-rows: 14rem 1fr;
    }
  }
</style>
