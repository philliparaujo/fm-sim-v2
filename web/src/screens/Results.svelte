<script lang="ts">
  // After a week: your game's box score, the other scores, the injuries
  // and anything else the week brought.
  import BoxScore from "../components/BoxScore.svelte";
  import { ink, playoffRounds, roundLabel, type GameResult, type Session } from "../lib/league";

  type Props = { session: Session; results: GameResult[]; oncontinue: () => void };
  let { session, results, oncontinue }: Props = $props();

  const mine = $derived(results.find((r) => r.home === session.human || r.away === session.human) ?? null);
  const others = $derived(results.filter((r) => r !== mine));
  const won = $derived.by(() => {
    if (!mine) return null;
    const side = mine.home === session.human ? 0 : 1;
    const [us, them] = [mine.score[side], mine.score[1 - side]];
    return us > them ? "Win" : us < them ? "Loss" : "Tie";
  });
  const label = $derived(
    results[0]?.round === null || results[0]?.round === undefined
      ? `Week ${(results[0]?.week ?? 0) + 1}`
      : roundLabel(results[0].round, playoffRounds(session.state.playoffTeams || 4)),
  );
  const news = $derived(session.state.news.slice(0, 12));
</script>

<div class="results table">
  <header class="felt-panel">
    <h1 class="bc">{label} results</h1>
    {#if mine && won}
      <div class="verdict bc {won.toLowerCase()}">{won}</div>
    {/if}
    <button class="primary" onclick={oncontinue}>Continue</button>
  </header>
  <div class="cols">
    {#if mine}
      <section class="felt-panel">
        <BoxScore {session} teams={[mine.home, mine.away]} score={mine.score} stats={mine.stats} players={mine.players} />
      </section>
    {/if}
    <aside>
      <section class="felt-panel">
        <h2 class="bc">Around the league</h2>
        {#each others as g (g.home)}
          {@const h = session.teams[g.home]}
          {@const a = session.teams[g.away]}
          {@const [hc, ac] = session.colors(g.home, g.away)}
          <div class="game">
            <span class="t" style:background={ac} style:color={ink(ac)}>{a.abbr}</span>
            <b class:win={g.score[1] > g.score[0]}>{g.score[1]}</b>
            <span class="at">at</span>
            <span class="t" style:background={hc} style:color={ink(hc)}>{h.abbr}</span>
            <b class:win={g.score[0] > g.score[1]}>{g.score[0]}</b>
            {#if g.periods > 4}<span class="muted">OT</span>{/if}
            {#if session.divisional(g.home, g.away)}<span class="div-tag" title="Division game">DIV</span>{/if}
          </div>
        {:else}
          <p class="muted">No other games.</p>
        {/each}
      </section>
      <section class="felt-panel">
        <h2 class="bc">News</h2>
        {#each news as n, k (k)}<div class="item">{n}</div>{/each}
      </section>
    </aside>
  </div>
</div>

<style>
  .results {
    min-height: 100%;
  }
  header {
    display: flex;
    align-items: center;
    gap: 1rem;
    margin-bottom: 1rem;
  }
  header button {
    margin-left: auto;
  }
  h1 {
    margin: 0;
  }
  h2 {
    margin: 0 0 0.5rem;
    color: var(--gold);
    font-size: 1.05rem;
  }
  .verdict {
    font-size: 1.6rem;
    padding: 0 0.7rem;
    border-radius: 4px;
  }
  .verdict.win {
    background: #2fbf71;
    color: #111;
  }
  .verdict.loss {
    background: #e04a3c;
  }
  .verdict.tie {
    background: #888;
  }
  .cols {
    display: grid;
    grid-template-columns: minmax(0, 1.6fr) minmax(0, 1fr);
    gap: 1rem;
  }
  aside {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }
  .game {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    padding: 0.25rem 0;
    font-variant-numeric: tabular-nums;
  }
  .t {
    padding: 0 0.35rem;
    border-radius: 2px;
    font-weight: 700;
    min-width: 2.8rem;
    text-align: center;
  }
  .game b {
    min-width: 1.6rem;
    text-align: right;
    color: var(--muted);
  }
  .game b.win {
    color: #fff;
  }
  .at {
    color: var(--muted);
    font-size: 0.8rem;
  }
  .item {
    font-size: 0.85rem;
    padding: 0.2rem 0;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
  }
  @media (max-width: 820px) {
    .cols {
      grid-template-columns: 1fr;
    }
  }
</style>
