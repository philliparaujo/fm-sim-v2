<script lang="ts">
  // The players of the week: the last week's across the league, with every
  // team's best and every earlier week's folded under them. Nothing before
  // the first games.
  import TeamTag from "./TeamTag.svelte";
  import { after, parse, points, statLine, type PlayerLine, type Session, type WeekHonors } from "../lib/league";

  let { session, rev, onplayer }: { session: Session; rev: number; onplayer: (id: number) => void } = $props();

  const last = $derived(after(rev, () => parse<WeekHonors | null>(session.league.playersOfWeek())));
  /** Every earlier week's, latest first. */
  const earlier = $derived(after(rev, () => parse<[string, WeekHonors["league"]][]>(session.league.weeklyHonors()).reverse()).filter(([label]) => label !== last?.label));
</script>

{#snippet honor(id: number, l: PlayerLine, award = "")}
  {@const n = session.names[String(id)]}
  {#if n}
    <button class="who" class:me={n[3] === session.human} onclick={() => onplayer(id)}>
      {#if award}<span class="award bc">{award}</span>{/if}
      <TeamTag team={session.teams[n[3]]} />
      <b>{n[0]}</b> <span class="muted">{n[2]}</span>
      <span class="line muted">{statLine(l, n[2])}</span>
      <span class="fp" title="Fantasy-style points"><b>{points(l, n[2]).toFixed(1)}</b> pts</span>
    </button>
  {/if}
{/snippet}

{#if last}
  <section class="felt-panel">
    <h2 class="bc">Players of the week <small class="muted">{last.label}</small></h2>
    {#each last.league as [award, id, l] (award)}{@render honor(id, l, award)}{/each}
    <details>
      <summary class="bc">Each team's best</summary>
      {#each last.teams as [t, id, l] (t)}{@render honor(id, l)}{/each}
    </details>
    {#if earlier.length}
      <details>
        <summary class="bc">Earlier weeks</summary>
        {#each earlier as [label, league] (label)}
          <div class="week">
            <span class="muted">{label}</span>
            <div>{#each league as [award, id, l] (award)}{@render honor(id, l)}{/each}</div>
          </div>
        {/each}
      </details>
    {/if}
  </section>
{/if}

<style>
  section {
    width: 100%;
    max-width: 46rem;
    box-sizing: border-box;
  }
  h2 {
    margin: 0 0 0.5rem;
    color: var(--gold);
    font-size: var(--t-lg);
  }
  summary {
    margin: 0.6rem 0 0.2rem;
    cursor: pointer;
    color: var(--gold);
    font-size: var(--t-md);
  }
  .week {
    display: grid;
    grid-template-columns: 5rem 1fr;
    align-items: center;
    border-top: 1px solid rgba(255, 255, 255, 0.08);
  }
  .week > div {
    min-width: 0;
  }
  .who {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    width: 100%;
    min-width: 0;
    padding: 0.18rem 0;
    text-align: left;
    background: none;
    border: none;
  }
  .who b {
    white-space: nowrap;
  }
  .who:hover > b {
    text-decoration: underline;
  }
  .who .line {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .award {
    min-width: 4rem;
    color: var(--gold);
  }
  .fp {
    margin-left: auto;
    white-space: nowrap;
  }
  .me > b {
    color: var(--gold);
  }
</style>
