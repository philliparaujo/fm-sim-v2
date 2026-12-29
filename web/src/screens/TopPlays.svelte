<script lang="ts">
  // The best of the league: the plays of the last week and of the season,
  // each a click from being watched again.
  import PlayItem from "../components/PlayItem.svelte";
  import { after, namedSummary, parse, type SavedPlay, type Session } from "../lib/league";

  let { session, rev, onplays }: { session: Session; rev: number; onplays: (i: number) => void } = $props();

  const plays = $derived(after(rev, () => parse<SavedPlay[]>(session.league.plays())));
  const week = $derived(plays.filter((p) => p.latest));
</script>

{#snippet list(items: SavedPlay[], when: (p: SavedPlay) => string)}
  {#each items as p, k (p.i)}
    <PlayItem
      team={session.teams[p.team]}
      rank={k + 1}
      points={p.rating}
      reason={p.reason}
      when={when(p)}
      summary={namedSummary(session, p.record.summary, p.roles)}
      onclick={() => onplays(p.i)}
    />
  {/each}
{/snippet}

<div class="page table">
  {#if !plays.length}
    <p class="felt-panel muted">The week's best plays show up here after the first games.</p>
  {:else}
    <div class="cols">
      <section class="felt-panel">
        <h2 class="bc">Plays of the week <small class="muted">{week[0]?.label ?? ""}</small></h2>
        {@render list(week.slice(0, 5), (p) => `Q${p.record.period} ${p.record.clock}`)}
      </section>
      <section class="felt-panel">
        <h2 class="bc">Plays of the season</h2>
        {@render list(plays.slice(0, 5), (p) => p.label)}
      </section>
    </div>
  {/if}
</div>

<style>
  .page {
    min-height: 100%;
  }
  .cols {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(30rem, 100%), 1fr));
    gap: 1rem;
    align-items: start;
  }
  h2 {
    margin: 0 0 0.5rem;
    color: var(--gold);
    font-size: var(--t-lg);
  }
</style>
