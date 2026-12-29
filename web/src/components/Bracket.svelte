<script lang="ts">
  // The playoff bracket, a column for each round: games played (click one
  // for its box score), each team with its seed and its season's record, this round's still to play with the seeds resting,
  // and the champion under the final.
  import { after, parse, record, upcoming, type Score, type Session } from "../lib/league";
  import TeamTag from "./TeamTag.svelte";

  type Props = {
    session: Session;
    rev: number;
    onopen: (game: number) => void;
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
  const resting = $derived(st.alive.filter((t) => st.stage === "Playoffs" && !next.some((g) => g.includes(t))));
</script>

{#snippet rec(team: number)}<span class="muted rec">{record(session.teams[team].record)}</span>{/snippet}

<div class="bracket" class:compact>
  {#each bracket as games, round (round)}
    <section class="felt-panel">
      <h3 class="bc">{st.roundLabels[round]}</h3>
      {#each games as [s, i] (i)}
        {@const winner = s[4][0] > s[4][1] ? s[2] : s[3]}
        <button class="matchup" onclick={() => onopen(i)} title="Box score">
          {#each [[s[3], s[4][1]], [s[2], s[4][0]]] as [team, pts] (team)}
            <span class="mside" class:won={team === winner} class:me={team === session.human}>
              <span class="muted seed">{session.seedOf(team)}</span>
              <TeamTag team={session.teams[team]} name={!compact} />
              {@render rec(team)}
              <b>{pts}</b>
            </span>
          {/each}
        </button>
      {:else}
        {#if round === st.playoffRound}
          {#each next as [home, away] (home)}
            <div class="matchup pending">
              {#each [away, home] as team (team)}
                <span class="mside" class:me={team === session.human}>
                  <span class="muted seed">{session.seedOf(team)}</span>
                  <TeamTag team={session.teams[team]} name={!compact} />
                  {@render rec(team)}
                </span>
              {/each}
            </div>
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
