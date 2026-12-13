<script lang="ts">
  // Phase 0 sim viewer: runs the WASM world at a fixed 30 Hz, interpolates
  // between ticks for smooth rendering, and offers camera and speed controls.
  import { onMount } from "svelte";
  import { Sim, loadSim, type SimMeta } from "./lib/sim";
  import { FieldScene, type CameraMode } from "./render/scene";

  // Optional URL overrides for debugging and sharing views: ?cam=broadcast&seed=7&speed=4
  const params = new URLSearchParams(window.location.search);

  let canvas = $state<HTMLCanvasElement>();
  let stage = $state<HTMLDivElement>();
  let status = $state("Loading simulation…");
  let mode = $state<CameraMode>(params.get("cam") === "broadcast" ? "broadcast" : "all22");
  let speed = $state(Number(params.get("speed")) || 1);
  let seed = $state(Number(params.get("seed")) || 1);
  let tick = $state(0);
  let hash = $state("");
  let tickHz = $state(30);

  let meta: SimMeta | null = null;
  let sim: Sim | null = null;
  let scene: FieldScene | null = null;
  let prev: Float32Array = new Float32Array();
  let curr: Float32Array = new Float32Array();
  let accumulator = 0;

  function restart() {
    if (!meta || !canvas || !stage) return;
    sim?.free();
    scene?.dispose();
    sim = new Sim(BigInt(Math.max(0, Math.floor(seed))));
    curr = sim.snapshot();
    prev = curr;
    accumulator = 0;
    hash = "";
    scene = new FieldScene(canvas, meta, sim.rosterSlots());
    scene.setMode(mode);
    scene.resize(stage.clientWidth, stage.clientHeight);
  }

  $effect(() => {
    scene?.setMode(mode);
  });

  onMount(() => {
    let raf = 0;
    let last = performance.now();
    let disposed = false;

    const frame = (now: number) => {
      const elapsed = Math.min((now - last) / 1000, 0.25);
      last = now;
      if (sim && scene && meta) {
        const dt = 1 / meta.tickHz;
        accumulator += elapsed * speed;
        let steps = 0;
        while (accumulator >= dt && steps < 240) {
          sim.step(1);
          prev = curr;
          curr = sim.snapshot();
          accumulator -= dt;
          steps++;
        }
        scene.update(prev, curr, Math.min(accumulator / dt, 1), elapsed);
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
      <span class="sub">v2 · sim viewer (phase 0)</span>
    </div>
    <div class="controls">
      <div class="group" role="group" aria-label="Camera">
        <button class:active={mode === "all22"} onclick={() => (mode = "all22")}>All-22</button>
        <button class:active={mode === "broadcast"} onclick={() => (mode = "broadcast")}>
          Broadcast
        </button>
      </div>
      <div class="group" role="group" aria-label="Speed">
        {#each [0.25, 1, 4] as s (s)}
          <button class:active={speed === s} onclick={() => (speed = s)}>{s}×</button>
        {/each}
      </div>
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
  .status {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    margin: 0;
    color: #9aa79d;
  }
</style>
