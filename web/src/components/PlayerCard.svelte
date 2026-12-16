<script lang="ts">
  // A player as a card on the table (R2: no portrait): number, name,
  // position and OVR on his team's colors, and his key ratings as grades.
  import { gradeColor, ink, type PlayerView } from "../lib/league";

  type Props = {
    player: PlayerView;
    colors?: [string, string];
    /** Shown in the footer instead of the key ratings count. */
    note?: string;
    selected?: boolean;
    onclick?: () => void;
    children?: import("svelte").Snippet;
  };
  let { player, colors = ["#3b4a40", "#d8d2bd"], note, selected = false, onclick, children }: Props = $props();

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
    <span class="number">{player.number || ""}</span>
    <span class="pos">{player.position}</span>
    <span class="ovr"><b>{player.ovr}</b><small>OVR</small></span>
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
  <div class="foot">
    {#if player.rookie}<span class="tag">Rookie</span>{/if}
    {#each player.moves as m (m)}<span class="tag move">{m}</span>{/each}
    {#if player.out > 0}<span class="tag hurt">Out {player.out} wk</span>{/if}
    {#if note}<span class="note">{note}</span>{/if}
  </div>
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
    filter: grayscale(0.6);
  }
  .top {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    color: var(--ink1);
    font-family: var(--bc);
  }
  .number {
    font-size: 1.5rem;
    font-weight: 800;
    line-height: 1;
    min-width: 1.8rem;
  }
  .pos {
    padding: 0.05rem 0.35rem;
    font-size: 0.85rem;
    font-weight: 700;
    color: var(--c1);
    background: var(--c2);
    border-radius: 3px;
  }
  .ovr {
    margin-left: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    line-height: 0.9;
  }
  .ovr b {
    font-size: 1.35rem;
  }
  .ovr small {
    font-size: 0.55rem;
    opacity: 0.85;
  }
  .name {
    margin-top: 0.2rem;
    font-weight: 800;
    font-size: 0.98rem;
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
    font-size: 0.55rem;
    color: #b9c2bb;
  }
  .grade b {
    font-size: 0.85rem;
    font-family: var(--bc);
  }
  .foot {
    display: flex;
    flex-wrap: wrap;
    gap: 0.2rem;
    margin-top: auto;
    font-size: 0.65rem;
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
