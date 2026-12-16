<script lang="ts">
  // Rosters on the table: any team's players as cards, by position; a card
  // opens the player's full ratings.
  import PlayerCard from "../components/PlayerCard.svelte";
  import PlayerDetail from "../components/PlayerDetail.svelte";
  import { after, POSITIONS, parse, record, type PlayerView, type Session } from "../lib/league";

  let { session, rev }: { session: Session; rev: number } = $props();

  const mine = () => session.human;
  let team = $state(mine());
  let detail = $state<number | null>(null);
  let sort = $state<"ovr" | "number">("ovr");

  const t = $derived(after(rev, () => session.teams[team]));
  const players = $derived(after(rev, () => parse<PlayerView[]>(session.league.roster(team))));
  const groups = $derived(
    POSITIONS.map((pos) => {
      const list = players.filter((p) => p.group === pos);
      list.sort((a, b) => (sort === "ovr" ? b.ovr - a.ovr : a.number - b.number));
      return [pos, list] as const;
    }).filter(([, list]) => list.length > 0),
  );
  const hurt = $derived(players.filter((p) => p.out > 0).length);
</script>

<div class="roster table">
  <div class="head felt-panel">
    <select bind:value={team} aria-label="Team">
      {#each session.teams as x (x.id)}<option value={x.id}>{x.name}{x.id === session.human ? " (you)" : ""}</option>{/each}
    </select>
    <span class="bc rec">{record(t.record)}</span>
    <span class="muted">{players.length} players{hurt ? ` · ${hurt} injured` : ""}</span>
    <span class="sort">
      Sort
      <button class:active={sort === "ovr"} onclick={() => (sort = "ovr")}>OVR</button>
      <button class:active={sort === "number"} onclick={() => (sort = "number")}>Number</button>
    </span>
  </div>
  {#each groups as [pos, list] (pos)}
    <section>
      <h2 class="bc">{pos} <span class="muted">{list.length}</span></h2>
      <div class="cards">
        {#each list as p (p.id)}
          <PlayerCard player={p} colors={t.colors} onclick={() => (detail = p.id)} />
        {/each}
      </div>
    </section>
  {:else}
    <p class="muted">No players yet: the draft fills the roster.</p>
  {/each}
</div>

{#if detail !== null}
  <PlayerDetail league={session.league} id={detail} colors={t.colors} teamName={t.name} onclose={() => (detail = null)} />
{/if}

<style>
  .roster {
    min-height: 100%;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
    align-items: center;
    margin-bottom: 0.8rem;
  }
  .rec {
    font-size: 1.2rem;
  }
  .sort {
    margin-left: auto;
    display: flex;
    gap: 0.25rem;
    align-items: center;
  }
  h2 {
    margin: 1rem 0 0.5rem;
    font-size: 1.1rem;
    color: var(--gold);
  }
</style>
