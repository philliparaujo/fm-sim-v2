<script lang="ts">
  // After a week: a box score (yours first; click any game around the
  // league to open its box score instead) and every score, with each
  // team's record after it.
  import BoxScore from "../components/BoxScore.svelte";
  import GameLine from "../components/GameLine.svelte";
  import { playoffRounds, roundLabel, type GameResult, type Session } from "../lib/league";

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
  let picked = $state<GameResult | null>(null);
  const shown = $derived(picked ?? mine ?? results[0] ?? null);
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
    {#if shown}
      <section class="felt-panel">
        {#key shown}
          <BoxScore {session} teams={[shown.home, shown.away]} score={shown.score} stats={shown.stats} players={shown.players} />
        {/key}
      </section>
    {/if}
    <aside>
      <section class="felt-panel">
        <h2 class="bc">Around the league <span class="muted small">click a game for its box score</span></h2>
        {#each results as g (g.home)}
          <GameLine
            {session}
            home={g.home}
            away={g.away}
            score={g.score}
            ot={g.periods > 4}
            division={g.round === null}
            active={g === shown}
            onclick={() => (picked = g)}
          />
        {/each}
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
  .small {
    font-size: 0.72rem;
    font-family: system-ui, sans-serif;
  }
  @media (max-width: 820px) {
    .cols {
      grid-template-columns: 1fr;
    }
  }
</style>
