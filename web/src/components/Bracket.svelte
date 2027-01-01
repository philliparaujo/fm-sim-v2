<script lang="ts">
  // The playoff bracket, a column for each round: games played (click one
  // for its box score), each team with its seed and its season's record, this round's still to play (with the score of one
  // already simmed or watched) and the seeds resting, and the champion under the final.
  import { after, parse, record, upcoming, type GameResult, type PendingWeek, type Score, type Session } from "../lib/league";
  import TeamTag from "./TeamTag.svelte";

  type Props = {
    session: Session;
    rev: number;
    /** A game's box score: its place in the results, or one played ahead of its week. */
    onopen: (game: number | GameResult) => void;
    /** Narrow columns: teams by their letters. */
    compact?: boolean;
    /** The champion under the final. */
    crown?: boolean;
  };
  let { session, rev, onopen, compact = false, crown = true }: Props = $props();

  const st = $derived(after(rev, () => session.state));
  const games = $derived(after(rev, () => parse<Score[]>(session.league.scores()).map((s, i) => [s, i] as const).filter(([s]) => s[1] !== null)));
  const bracket = $derived(st.roundLabels.map((_, round) => games.filter(([s]) => s[1] === round)));
  /** The round being played: its games [home, away], and the seeds resting. */
  const next = $derived(st.stage === "Playoffs" ? after(rev, () => upcoming(session)) : []);
  /** Those already played, by home team. */
  const ahead = $derived(after(rev, () => {
    const p = parse<PendingWeek>(session.league.pendingWeek());
    return new Map((p?.shown ?? []).map((g) => [p?.games[g.game][0], g]));
  }));
  const resting = $derived(st.alive.filter((t) => st.stage === "Playoffs" && !next.some((g) => g.includes(t))));
</script>

{#snippet rec(team: number)}<span class="muted rec">{record(session.teams[team].record)}</span>{/snippet}

{#snippet sides(home: number, away: number, score: [number, number] | null)}
  {#each [[away, score?.[1], score?.[0]], [home, score?.[0], score?.[1]]] as const as [team, pts, other] (team)}
    <span class="mside" class:won={score && (pts ?? 0) > (other ?? 0)} class:me={team === session.human}>
      <span class="muted seed">{session.seedOf(team)}</span>
      <TeamTag team={session.teams[team]} name={!compact} />
      {@render rec(team)}
      {#if score}<b>{pts}</b>{/if}
    </span>
  {/each}
{/snippet}

<div class="bracket" class:compact>
  {#each bracket as games, round (round)}
    <section class="felt-panel">
      <h3 class="bc">{st.roundLabels[round]}</h3>
      {#each games as [s, i] (i)}
        <button class="matchup" onclick={() => onopen(i)} title="Box score">{@render sides(s[2], s[3], s[4])}</button>
      {:else}
        {#if round === st.playoffRound}
          {#each next as [home, away] (home)}
            {@const g = ahead.get(home)}
            {#if g}
              <button class="matchup" onclick={() => onopen(parse<GameResult>(session.league.simGame(g.game)))} title="Box score">{@render sides(home, away, g.score)}</button>
            {:else}
              <div class="matchup pending">{@render sides(home, away, null)}</div>
            {/if}
          {/each}
          {#each resting as team (team)}
            <p class="bye"><span class="muted seed">{session.seedOf(team)}</span> <TeamTag team={session.teams[team]} name={!compact} /> {@render rec(team)} <span class="muted">bye</span></p>
          {/each}
        {:else}
          <p class="muted">To be decided.</p>
        {/if}
      {/each}
      {#if crown && st.champion !== null && round === bracket.length - 1}
        <p class="champ">🏆 <TeamTag team={session.teams[st.champion]} name size="1.3rem" /></p>
      {/if}
    </section>
  {/each}
</div>

<style>
  h3 {
    margin: 0 0 0.4rem;
    color: var(--gold);
    font-size: var(--t-md);
  }
  .bracket {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(17rem, 100%), 1fr));
    gap: 0.9rem;
    align-items: start;
  }
  .bracket.compact {
    grid-template-columns: repeat(auto-fit, minmax(min(10.5rem, 100%), 1fr));
    gap: 0.5rem;
  }
  .matchup {
    display: grid;
    gap: 0.25rem;
    width: 100%;
    margin-bottom: 0.5rem;
    padding: 0.45rem 0.5rem;
    background: rgba(0, 0, 0, 0.25);
    text-align: left;
    border-radius: 4px;
  }
  .matchup.pending {
    border: 1px dashed rgba(255, 255, 255, 0.15);
  }
  .matchup .mside {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    opacity: 0.6;
  }
  .matchup.pending .mside,
  .matchup .mside.won {
    opacity: 1;
  }
  .matchup .mside.won b {
    color: var(--gold);
  }
  .matchup .mside b {
    margin-left: auto;
    font-size: var(--t-lg);
  }
  .rec {
    font-size: var(--t-sm);
    white-space: nowrap;
  }
  .bye {
    margin: 0.3rem 0.5rem;
  }
  .seed {
    min-width: 1rem;
    font-family: var(--bc);
  }
  .champ {
    margin: 0.6rem 0 0.2rem;
    font-size: var(--t-xl);
  }
  .me :global(.team-name) {
    color: var(--gold);
    font-weight: 700;
  }
</style>
