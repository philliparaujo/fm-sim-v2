<script lang="ts">
  // The plays of the week and of the season, on the broadcast field: the
  // league keeps each week's best plays (`League.plays`, rated on yards,
  // scores, takeaways, broken tackles and how late and close the game was)
  // so they can be watched again. Pick one from the list, or let them run
  // one after another as a countdown to #1 (each list's own "Count down"
  // starts at its last); any camera, any speed, again from the snap. The
  // commentators call each one (`lib/booth/replays`); the next waits up to
  // `LAST_WORD` for the end of a sentence.
  import { onMount } from "svelte";
  import AudioControls from "../components/AudioControls.svelte";
  import BoothBar from "../components/BoothBar.svelte";
  import BoothSettings from "../components/BoothSettings.svelte";
  import Menu from "../components/Menu.svelte";
  import PlayItem from "../components/PlayItem.svelte";
  import ScoreBug from "../components/ScoreBug.svelte";
  import TeamTag from "../components/TeamTag.svelte";
  import { moodOf, sound } from "../lib/audio";
  import type { Booth, Line } from "../lib/booth/booth";
  import { readDesk, type Desk } from "../lib/booth/desk";
  import { callClip } from "../lib/booth/replays";
  import { Speaker, captioned, loadBooth, phrases, saveBooth, type BoothPrefs } from "../lib/booth/voice";
  import { after, matchColors, matchKits, named, parse, tierColor, type Clip, type SavedPlay, type Session } from "../lib/league";
  import { H, P, STAGE, loadSim, type PlayInfo, type PlayLog, type SimMeta } from "../lib/sim";
  import { FieldScene, type CameraMode } from "../render/scene";

  type Props = { session: Session; rev: number; start: number; onback: () => void };
  let { session, rev, start, onback }: Props = $props();

  const plays = $derived(after(rev, () => parse<SavedPlay[]>(session.league.plays())));
  const week = $derived(plays.filter((p) => p.latest));
  const season = $derived(plays.slice(0, 10));
  /**
   * The list stepped through, a countdown: the week's plays from the last
   * up to #1, then the season's the same way (those not already shown).
   */
  const order = $derived([...[...week].reverse(), ...[...season].reverse().filter((p) => !p.latest)]);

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

  // ---- The booth ----
  /** The next play comes up this long after one ends, ms, or this long at the most if they're still talking. */
  const HOLD = 1500;
  const LAST_WORD = 6000;
  let booth: Booth | null = null;
  let speaker: Speaker | null = null;
  let boothPrefs = $state.raw(loadBooth());
  let caption = $state.raw<Line | null>(null);
  let talking = $state(false);
  let captionTimer = 0;
  let stageTicks = 0;
  const desks = new Map<string, Desk>();

  /** They take up the play on screen, from the snap. */
  function call(p: SavedPlay, raw: PlayInfo) {
    booth?.hush();
    booth = null;
    caption = null;
    stageTicks = 0;
    if (!clip || !speaker || boothPrefs.mode === "off") return;
    try {
      const key = `${p.home}-${p.away}`;
      const desk = desks.get(key) ?? readDesk(session.league, p.home, p.away);
      desks.set(key, desk);
      const [list, of] = p.latest && week.includes(p) ? ([week, "week"] as const) : ([season, "season"] as const);
      booth = callClip(desk, session.names, p, raw, parse<PlayLog>(clip.ahead()), speaker, phrases, { rank: list.indexOf(p) + 1, of });
      booth.speed = speed;
      booth.online = (line) => {
        window.clearTimeout(captionTimer);
        talking = line !== null;
        if (line) caption = line;
        else captionTimer = window.setTimeout(() => (caption = null), 900);
      };
    } catch (e) {
      console.error("No commentary:", e);
    }
  }
  function setBooth(p: BoothPrefs) {
    boothPrefs = p;
    saveBooth(p);
    booth?.hush();
    speaker?.use(p);
    if (booth) booth.off = p.mode === "off";
  }
  /** Where the play is, and the man with the ball. */
  function callTick() {
    if (!booth || !meta) return;
    booth.step(curr[H.stage], stageTicks);
    if (curr[H.stage] !== STAGE.live) return;
    for (let i = 0; i < curr[H.players]; i++) {
      const at = meta.layout.header + i * meta.layout.stride;
      if (!(curr[at + P.flags] & meta.flags.carrier)) continue;
      const speed = Math.hypot(curr[at + P.vx], curr[at + P.vy]);
      const [x, los, goal] = [curr[at + P.x], curr[H.losX], meta.field.length - meta.field.endzone];
      if (i < 11) booth.running(i, goal - x, x - los, speed);
      else booth.running(i, x - meta.field.endzone, goal - x - 40, speed);
    }
  }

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
    if (p) {
      scene.setTeamKits(matchKits(session.teams[p.home], session.teams[p.away]));
      scene.setHome(session.teams[p.home] ?? null);
    }
    const raw = JSON.parse(clip.playInfo()) as PlayInfo;
    info = raw;
    sound.mood(moodOf(raw));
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
    if (p) call(p, raw);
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
    if (play && info) call(play, info);
  }

  function setSpeed(s: number) {
    speed = s;
    paused = false;
    if (booth) booth.speed = s;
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
        speaker?.pause(paused);
        if (!paused) {
          speaker?.tick(elapsed);
          booth?.tick(elapsed);
        }
        if (!paused && !done) accumulator += elapsed * speed;
        while (accumulator >= dt && clip && !done) {
          clip.step(1);
          prev = curr;
          curr = clip.snapshot();
          stageTicks = curr[H.stage] === prev[H.stage] ? stageTicks + 1 : 0;
          accumulator -= dt;
          callTick();
          const events = curr[H.events];
          if (events !== seenEvents) {
            seenEvents = events;
            const log = JSON.parse(clip.playLog()) as PlayLog;
            scene.setLog(log);
            if (info) {
              const players = info.players;
              const homeOffense = info.possession === 0;
              sound.hear(log.events.slice(heard), { homeOffense, teamOf: (k) => players[k]?.team });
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
        if (done && auto && !paused && doneAt && now - doneAt > (booth?.busy ? LAST_WORD : HOLD)) {
          const k = order.findIndex((p) => p.i === current);
          if (k + 1 < order.length) load(order[k + 1].i);
          else doneAt = 0;
        }
        scene.update(prev, curr, Math.min(accumulator / dt, 1), elapsed, paused ? 0 : elapsed * speed);
        scene.render();
        sound.follow(!paused && !done ? curr : null, meta);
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
        speaker = new Speaker(boothPrefs);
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
      window.clearTimeout(captionTimer);
      booth?.hush();
      speaker?.dispose();
      sound.crowd(false);
      scene?.dispose();
      clip?.free();
    };
  });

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
        <div class="head">
          <h2 class="bc">{title}{title === "Plays of the week" && week[0] ? ` · ${week[0].label}` : ""}</h2>
          <button
            class="countdown"
            title="Play them from #{(list as SavedPlay[]).length} up to #1"
            onclick={() => {
              const l = list as SavedPlay[];
              auto = true;
              paused = false;
              load(l[l.length - 1].i);
            }}>Count down ▶</button
          >
        </div>
        {#each list as SavedPlay[] as p, k (p.i)}
          <PlayItem
            team={session.teams[p.team]}
            rank={k + 1} points={p.rating}
            active={p.i === current}
            reason={p.reason}
            when="{title === 'Plays of the season' ? `${p.label} · ` : ''}Q{p.record.period} {p.record.clock}"
            summary={named(session, p.record)}
            onclick={() => load(p.i)}
          />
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
        <ScoreBug
          teams={[session.teams[play.home], session.teams[play.away]]}
          {colors}
          score={[board.score[0], board.score[1]]}
          period={board.period}
          clock={board.clock}
          situation={info?.situation ?? ""}
          possession={info?.possession ?? null}
          human={session.human}
        />
        {#if done}
          <div class="lower">
            <TeamTag team={session.teams[play.team]} />
            <span>{named(session, play.record)}</span>
          </div>
        {/if}
      {/if}
      {#if caption && captioned(boothPrefs)}
        <BoothBar line={caption} {talking} onskip={() => (booth?.skip(), talking || (caption = null))} />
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
          <button class:active={!paused && speed === s} onclick={() => setSpeed(s)}>{s}×</button>
        {/each}
      </div>
      <div class="group">
        {#each CAMS as [c, label] (c)}
          <button class:active={camera === c} onclick={() => setCamera(c)}>{label}</button>
        {/each}
      </div>
      <label class="auto"><input type="checkbox" bind:checked={auto} /> Play them all</label>
      <Menu label="⚙" aria="Settings" title="Commentary">
        {#snippet children()}
          <BoothSettings prefs={boothPrefs} onchange={setBooth} />
        {/snippet}
      </Menu>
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
    font-size: var(--t-md);
    color: var(--gold);
  }
  .head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 0.5rem;
  }
  .countdown {
    font-size: var(--t-xs);
    padding: 0.15rem 0.45rem;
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
    font-size: var(--t-md);
    box-shadow: 0 2px 6px #0008;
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
    font-size: var(--t-md);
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
    font-size: var(--t-sm);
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
