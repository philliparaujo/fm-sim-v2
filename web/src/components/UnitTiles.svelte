<script lang="ts">
  // One team's unit scores in a row, each with its rank: click one for what
  // it's made of.
  import type { Session } from "../lib/league";
  import { ABOUT_SCORES, place, type Unit, type UnitScores } from "../lib/units";

  let { session, units, team, onunit }: { session: Session; units: UnitScores[]; team: number; onunit: (unit: Unit) => void } = $props();
  const n = $derived(session.teams.length);
</script>

<div class="tiles" title={ABOUT_SCORES}>
  {#each units as u (u.unit)}
    {@const score = u.scores[team]}
    <button class:whole={!u.stats.length} onclick={() => onunit(u.unit)}>
      <span class="bc">{u.label}</span>
      <b class="bc">{score.toFixed(0)}</b>
      <span class="track" aria-hidden="true"><i class:under={score < 50} style:left="{Math.max(0, Math.min(score, 50) - 20) / 0.6}%" style:width="{Math.min(30, Math.abs(score - 50)) / 0.6}%"></i></span>
      <small>{place(u.ranks[team], n)}</small>
    </button>
  {/each}
</div>

<style>
  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(8.2rem, 1fr));
    gap: 0.5rem;
    margin-bottom: 0.8rem;
  }
  button {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: baseline;
    gap: 0.1rem 0.4rem;
    padding: 0.45rem 0.6rem;
    text-align: left;
    background: rgba(0, 0, 0, 0.28);
    border-color: rgba(255, 255, 255, 0.1);
  }
  button.whole {
    background: rgba(0, 0, 0, 0.45);
  }
  span.bc {
    font-size: var(--t-sm);
    color: var(--gold);
  }
  b {
    font-size: var(--t-2xl);
    line-height: 1;
  }
  /* From 20 to 80, filled out from the average in the middle. */
  .track {
    position: relative;
    grid-column: 1 / -1;
    height: 0.35rem;
    margin: 0.25rem 0 0.1rem;
    background: rgba(255, 255, 255, 0.12);
    border-radius: 2px;
  }
  .track::after {
    content: "";
    position: absolute;
    left: 50%;
    top: -2px;
    bottom: -2px;
    width: 1px;
    background: rgba(255, 255, 255, 0.6);
  }
  i {
    position: absolute;
    top: 0;
    bottom: 0;
    background: #6fcf97;
    border-radius: 2px;
  }
  i.under {
    background: #e58a75;
  }
  small {
    grid-column: 1 / -1;
    color: var(--muted);
    font-size: var(--t-sm);
  }
</style>
