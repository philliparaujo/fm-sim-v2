<script lang="ts">
  // A play drawn on the chalkboard, upfield at the top: the routes with the
  // order the passer reads them (a dashed line is a play fake or where he
  // rolls), or the run's path with the blocks and pulls, the defense in
  // faint X's. The strong side is drawn on the right.
  import { chalk } from "../lib/analytics";

  let { pass, concept, formation }: { pass: boolean; concept: number; formation: number } = $props();
  const c = $derived(chalk(pass, concept, formation));

  const S = 10;
  /** Yards shown: as deep as the routes go (15 at least), and the backfield. */
  const top = $derived(Math.min(34, Math.max(pass ? 14 : 9, ...c.routes.flatMap((r) => r.points.map((p) => p[0] + 2.5)))));
  const BACK = 9;
  const wide = $derived(Math.min(27, 2 + Math.max(...c.offense.map(([, p]) => Math.abs(p[1])), ...c.routes.flatMap((r) => r.points.map((p) => Math.abs(p[1]))))));
  const x = (p: [number, number]) => p[1] * S;
  const y = (p: [number, number]) => -Math.min(p[0], top - 0.8) * S;
  const path = (pts: [number, number][]) => pts.map((p, k) => `${k ? "L" : "M"}${x(p).toFixed(1)} ${y(p).toFixed(1)}`).join("");
  const LINE = ["C", "LG", "RG", "LT", "RT", "G", "T", "OL"];
  const id = $props.id();
</script>

<svg viewBox="{-wide * S} {-top * S} {2 * wide * S} {(top + BACK) * S}" role="img" aria-label="Play diagram from {c.formation}">
  <defs>
    {#each [["route", "#f1f4ee"], ["run", "#d95926"], ["pull", "#e8c547"]] as [name, color] (name)}
      <marker id="{id}-{name}" viewBox="0 0 8 8" refX="6" refY="4" markerWidth="5" markerHeight="5" orient="auto-start-reverse"><path d="M0 0L8 4L0 8Z" fill={color} /></marker>
    {/each}
  </defs>
  {#each Array.from({ length: Math.floor(top / 5) + 1 }, (_, k) => k * 5) as d (d)}
    <line class="yard" class:los={d === 0} x1={-wide * S} x2={wide * S} y1={-d * S} y2={-d * S} />
    {#if d}<text class="mark" x={-wide * S + 4} y={-d * S - 3}>{d}</text>{/if}
  {/each}
  {#each c.defense as d, k (k)}
    <path class="def" d="M{x(d) - 4} {y(d) - 4}l8 8m0 -8l-8 8" />
  {/each}
  {#each c.blocks as b, k (k)}<path class="block" d={path(b)} />{/each}
  {#each c.pulls as b, k (k)}<path class="pull" d={path(b)} marker-end="url(#{id}-pull)" />{/each}
  {#each c.routes as r, k (k)}<path class="route" d={path(r.points)} marker-end="url(#{id}-route)" />{/each}
  {#if c.run.length > 1}<path class="run" class:fake={c.fake} d={path(c.run)} marker-end="url(#{id}-run)" />{/if}
  {#if c.roll}<path class="run fake" d={path(c.roll)} marker-end="url(#{id}-run)" />{/if}
  {#each c.offense as [role, p], k (k)}
    {#if LINE.includes(role)}
      <rect class="man" x={x(p) - 6} y={y(p) - 6} width="12" height="12" />
    {:else}
      <circle class="man" cx={x(p)} cy={y(p)} r="7" />
    {/if}
  {/each}
  {#each c.routes as r, k (k)}
    {#if r.read}
      {@const end = r.points[r.points.length - 1]}
      <text class="read" x={x(end) + 9} y={y(end) + 10}>{r.read}</text>
    {/if}
  {/each}
</svg>
<p class="muted cap">
  {c.formation}.
  {#if pass}Numbers: the order he reads them.{#if c.fake || c.roll}&nbsp;Dashed: the fake or the rollout.{/if}{:else}Orange: the ball. {#if c.pulls.length}Gold: pulling linemen.{/if}{/if}
</p>

<style>
  svg {
    display: block;
    width: 100%;
    max-height: 24rem;
    background: var(--slate);
    border-radius: 4px;
  }
  .yard {
    stroke: rgba(255, 255, 255, 0.1);
  }
  .los {
    stroke: rgba(255, 255, 255, 0.45);
    stroke-width: 2;
  }
  .mark {
    fill: var(--muted);
    font-size: 9px;
  }
  .man {
    fill: var(--slate);
    stroke: var(--chalk);
    stroke-width: 2;
  }
  .def {
    stroke: rgba(241, 244, 238, 0.35);
    stroke-width: 1.5;
    fill: none;
  }
  .block,
  .route,
  .pull,
  .run {
    fill: none;
    stroke-width: 2;
    stroke-linejoin: round;
  }
  .block {
    stroke: rgba(241, 244, 238, 0.4);
    stroke-width: 1.5;
  }
  .route {
    stroke: var(--chalk);
  }
  .pull {
    stroke: var(--gold);
  }
  .run {
    stroke: #d95926;
    stroke-width: 3;
  }
  .fake {
    stroke-dasharray: 5 5;
    stroke-width: 2;
  }
  .read {
    fill: var(--gold);
    font-size: 13px;
    font-weight: 700;
  }
  .cap {
    margin: 0.3rem 0 0;
    font-size: var(--t-sm);
  }
</style>
