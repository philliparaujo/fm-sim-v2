<script lang="ts">
  // A player as a card on the table (R2: no portrait): position, number,
  // name and OVR (a tier-colored badge) on his team's colors, and his key
  // ratings as grades. `compact` drops the fixed height (the draft board
  // fits more cards to a screen).
  import { gradeColor, ink, type PlayerView } from "../lib/league";
  import Ovr from "./Ovr.svelte";

  type Props = {
    player: PlayerView;
    colors?: [string, string];
    /** Shown in the footer instead of the key ratings count. */
    note?: string;
    selected?: boolean;
    compact?: boolean;
    onclick?: () => void;
    children?: import("svelte").Snippet;
  };
  let { player, colors = ["#3b4a40", "#d8d2bd"], note, selected = false, compact = false, onclick, children }: Props = $props();

  const keyRatings = $derived(
    player.key
      .map((k) => player.ratings.find((r) => r.attr === k))
      .filter((r) => r !== undefined)
      .slice(0, 4),
  );
</script>

<div
  class="card"
  class:selected
  class:compact
  class:out={player.out > 0}
  style:--c1={colors[0]}
  style:--c2={colors[1]}
  style:--ink1={ink(colors[0])}
  role="button"
  tabindex="0"
  onclick={() => onclick?.()}
  onkeydown={(e) => (e.key === "Enter" || e.key === " ") && onclick?.()}
>
  <div class="top">
    <span class="pos">{player.position}</span>
    {#if player.number}<span class="number">#{player.number}</span>{/if}
    <span class="ovr"><small>OVR</small><Ovr ovr={player.ovr} pct={player.pct} size="1.3rem" /></span>
  </div>
  <div class="name">{player.name}</div>
  <div class="grades">
    {#each keyRatings as r (r.attr)}
      <span class="grade" title={r.name}>
        <small>{r.attr}</small>
        <b style:color={gradeColor(r.grade)}>{r.grade}</b>
      </span>
    {/each}
  </div>
  {#if (player.rookie && player.team !== null) || player.moves.length || player.out > 0 || note}
    <div class="foot">
      {#if player.rookie && player.team !== null}<span class="tag">Rookie</span>{/if}
      {#each player.moves as m (m)}<span class="tag move">{m}</span>{/each}
      {#if player.out > 0}<span class="tag hurt">Out {player.out} wk</span>{/if}
      {#if note}<span class="note">{note}</span>{/if}
    </div>
  {/if}
  {@render children?.()}
</div>

<style>
  .card {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    min-height: 9.5rem;
    padding: 0.5rem 0.6rem 0.45rem;
    background: linear-gradient(180deg, var(--c1) 0 2.4rem, #f4efe1 2.4rem);
    color: #1c1c1c;
    border: 3px solid #f4efe1;
    border-radius: 8px;
    box-shadow:
      0 0 0 1px rgba(0, 0, 0, 0.4),
      0 4px 10px rgba(0, 0, 0, 0.45);
    cursor: pointer;
    transition:
      transform 0.12s,
      box-shadow 0.12s;
    user-select: none;
  }
  .card:hover {
    transform: translateY(-3px) rotate(-0.4deg);
    box-shadow:
      0 0 0 1px rgba(0, 0, 0, 0.4),
      0 10px 18px rgba(0, 0, 0, 0.5);
  }
  .card.selected {
    outline: 3px solid var(--gold);
    outline-offset: 2px;
  }
  .card.out {
    border-color: #e03a2c;
  }
  .card.compact {
    min-height: 0;
    gap: 0.15rem;
    padding: 0.35rem 0.5rem 0.35rem;
    background: linear-gradient(180deg, var(--c1) 0 2rem, #f4efe1 2rem);
  }
  .compact .name {
    margin-top: 0.1rem;
    font-size: var(--t-md);
  }
  .top {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    color: var(--ink1);
    font-family: var(--bc);
  }
  .number {
    font-family: var(--body);
    font-size: var(--t-xs);
    opacity: 0.85;
  }
  .pos {
    padding: 0.05rem 0.35rem;
    font-size: var(--t-sm);
    font-weight: 700;
    color: var(--c1);
    background: var(--c2);
    border-radius: 3px;
  }
  .ovr {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 0.25rem;
  }
  .ovr small {
    font-size: var(--t-xs);
    opacity: 0.85;
  }
  .name {
    margin-top: 0.2rem;
    font-weight: 800;
    font-size: var(--t-md);
    line-height: 1.1;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .grades {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 0.2rem;
  }
  .grade {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 0.1rem 0;
    background: #1d2420;
    border-radius: 3px;
  }
  .grade small {
    font-size: var(--t-xs);
    color: #b9c2bb;
  }
  .grade b {
    font-size: var(--t-sm);
    font-family: var(--bc);
  }
  .foot {
    display: flex;
    flex-wrap: wrap;
    gap: 0.2rem;
    margin-top: auto;
    font-size: var(--t-xs);
  }
  .tag {
    padding: 0 0.3rem;
    border-radius: 2px;
    background: #d9d2bd;
  }
  .tag.move {
    background: #cfe3ff;
  }
  .tag.hurt {
    background: #e04a3c;
    color: #fff;
  }
  .note {
    margin-left: auto;
    color: #555;
  }
</style>
