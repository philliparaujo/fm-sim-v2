<script lang="ts">
  // The standings: by division, by conference (in a league that has them)
  // or overall, each team with its playoff seed (if the season ended today,
  // until it does), a division's in seed order, so its leader is on top
  // when records are level. A table in playoff order has a line under the last team
  // in.
  import StandingsTable from "../components/StandingsTable.svelte";
  import { keep } from "../lib/keep.svelte";
  import { after, bySeed, CONFERENCES, overall, parse, type Session, type Standing } from "../lib/league";

  let { session, rev }: { session: Session; rev: number } = $props();

  const ui = keep("standings", () => ({ view: "division" as "division" | "conference" | "overall" }));

  const st = $derived(after(rev, () => session.state));
  const standings = $derived(after(rev, () => parse<Standing[]>(session.league.standings())));
  const two = $derived(st.conferences > 1);
  const view = $derived(ui.view === "conference" && !two ? "overall" : ui.view);
  const divisions = $derived([...new Set(session.teams.map((t) => t.division))].sort((a, b) => a - b));
</script>

<div class="page table">
  <div class="bar">
    <span class="seg">
      <button class:active={view === "division"} onclick={() => (ui.view = "division")}>Division</button>
      {#if two}<button class:active={view === "conference"} onclick={() => (ui.view = "conference")}>Conference</button>{/if}
      <button class:active={view === "overall"} onclick={() => (ui.view = "overall")}>Overall</button>
    </span>
  </div>
  {#if view === "division"}
    <div class="divs">
      {#each divisions as d (d)}
        <section class="felt-panel">
          <h2 class="bc">{session.divisionName(d)}</h2>
          <StandingsTable {session} rows={bySeed(session, standings.filter((s) => s.division === d))} full />
        </section>
      {/each}
    </div>
  {:else if view === "conference"}
    <div class="divs">
      {#each CONFERENCES as name, c (c)}
        <section class="felt-panel">
          <h2 class="bc">{name} Conference</h2>
          <StandingsTable {session} rows={bySeed(session, standings.filter((s) => session.conferenceOf(s.team) === c))} full cut />
        </section>
      {/each}
    </div>
  {:else}
    <section class="felt-panel">
      <h2 class="bc">Overall</h2>
      <StandingsTable {session} rows={two ? overall(session, standings) : bySeed(session, standings)} full numbered cut={!two} />
    </section>
  {/if}
</div>

<style>
  .page {
    min-height: 100%;
  }
  h2 {
    margin: 0 0 0.5rem;
    color: var(--gold);
    font-size: var(--t-lg);
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem 1rem;
    margin-bottom: 0.7rem;
  }
  .seg {
    display: inline-flex;
    gap: 0.2rem;
  }
  .divs {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(31rem, 100%), 1fr));
    gap: 0.9rem;
  }
</style>
