<script lang="ts">
  // A small player card for the formation view: position and number on
  // his team's color, his name, his OVR badge and his three best traits
  // (key ratings by grade). `small` is a backup's one-line chip under the
  // starter. An injured player gets a red frame and an OUT badge, so the
  // holes in a lineup show at a glance.
  import { gradeInk, ink, topTraits, type PlayerView } from "../lib/league";
  import Ovr from "./Ovr.svelte";

  type Props = {
    player: PlayerView;
    colors: [string, string];
    /** The slot's label ("LT", "WR2"); his position if not given. */
    slot?: string;
    small?: boolean;
    onclick?: () => void;
  };
  let { player, colors, slot, small = false, onclick }: Props = $props();
  const short = $derived.by(() => {
    const [first, ...rest] = player.name.split(" ");
    return rest.length ? `${first[0]}. ${rest.join(" ")}` : player.name;
  });
</script>

<button
  class="mini"
  class:small
  class:out={player.out > 0}
  style:--c1={colors[0]}
  style:--ink1={ink(colors[0])}
  onclick={() => onclick?.()}
  title="{player.name}, {player.position} #{player.number}{player.out > 0 ? ` (out ${player.out} wk)` : ''}"
>
  {#if small}
    <span class="num">#{player.number}</span>
    <span class="name">{short}</span>
    {#if player.out > 0}<span class="out-chip">OUT</span>{/if}
    <Ovr ovr={player.ovr} pct={player.pct} size="0.8rem" />
  {:else}
    <span class="band"><b>{slot ?? player.position}</b><span class="num">#{player.number}</span></span>
    <span class="body">
      <span class="name">{short}</span>
      <Ovr ovr={player.ovr} pct={player.pct} size="1.05rem" />
    </span>
    <span class="traits">
      {#each topTraits(player) as r (r.attr)}<span title={r.name}><b style:color={gradeInk(r.grade)}>{r.grade}</b>{r.attr}</span>{/each}
    </span>
    {#if player.out > 0}<span class="hurt">OUT · {player.out} wk</span>{:else if player.rookie}<span class="rookie">R</span>{/if}
  {/if}
</button>

<style>
  .mini {
    position: relative;
    display: flex;
    flex-direction: column;
    width: 100%;
    padding: 0;
    overflow: hidden;
    text-align: left;
    color: #1c1c1c;
    background: #f4efe1;
    border: 2px solid #f4efe1;
    border-radius: 6px;
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.45);
  }
  .mini:hover {
    transform: translateY(-1px);
  }
  .mini.out {
    border-color: #e03a2c;
    box-shadow:
      0 0 0 1px #e03a2c,
      0 0 10px rgba(224, 58, 44, 0.55);
  }
  .mini.out .band {
    background: repeating-linear-gradient(135deg, var(--c1) 0 6px, #e03a2c 6px 9px);
  }
  .mini.out .name {
    text-decoration: line-through;
    text-decoration-color: rgba(198, 47, 34, 0.7);
  }
  .band {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    padding: 0.1rem 0.35rem;
    background: var(--c1);
    color: var(--ink1);
    font-family: var(--bc);
    font-size: var(--t-sm);
  }
  .band .num {
    font-family: var(--body);
    font-size: var(--t-xs);
    opacity: 0.85;
  }
  .body {
    display: flex;
    align-items: center;
    gap: 0.3rem;
    padding: 0.25rem 0.35rem;
  }
  .name {
    flex: 1;
    min-width: 0;
    font-weight: 700;
    font-size: var(--t-sm);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .traits span {
    white-space: nowrap;
  }
  .traits {
    display: flex;
    gap: 0.35rem;
    padding: 0 0.35rem 0.2rem;
    font-size: var(--t-xs);
    font-weight: 600;
    color: #555;
  }
  .traits b {
    margin-right: 0.08rem;
    font-family: var(--bc);
    font-size: var(--t-xs);
    filter: brightness(0.8);
  }
  .hurt,
  .rookie {
    position: absolute;
    right: 0.25rem;
    top: 1.35rem;
    font-size: var(--t-xs);
    font-weight: 700;
  }
  .hurt {
    top: auto;
    bottom: 0.2rem;
    padding: 0 0.25rem;
    border-radius: 2px;
    background: #e03a2c;
    color: #fff;
  }
  .out-chip {
    padding: 0 0.2rem;
    border-radius: 2px;
    background: #e03a2c;
    color: #fff;
    font-size: var(--t-xs);
    font-weight: 700;
  }
  .rookie {
    color: #2a6bb0;
  }
  .small {
    flex-direction: row;
    align-items: center;
    gap: 0.3rem;
    padding: 0.1rem 0.3rem;
    background: rgba(244, 239, 225, 0.82);
    border-width: 1px;
    box-shadow: none;
  }
  .small .num {
    font-size: var(--t-xs);
    color: #555;
    min-width: 1.6rem;
  }
  .small .name {
    font-weight: 600;
    font-size: var(--t-xs);
  }
</style>
