<script lang="ts">
  // The depth order, in the film room: every position group on the board,
  // starters above the line with the spot each plays (LT ... RT, DE/DT).
  // It goes by OVR (the lines by build). "Start" on a backup puts him in
  // for the weakest starter he could replace; "Edit order" on a group shows
  // arrows to set it by hand, and "Automatic" goes back to OVR. Open a
  // player to move him to another position (a WR to RB, an OT to OG): his
  // card shows his OVR at each. The fullback (O4) and the kick returners
  // have their own page (`Specials`).
  import Ovr from "../components/Ovr.svelte";
  import PlayerDetail from "../components/PlayerDetail.svelte";
  import { after, POSITIONS, parse, spotLabel, withStarter, type DepthView, type PlayerView, type Session } from "../lib/league";

  type Props = { session: Session; rev: number; changed: () => Promise<void> };
  let { session, rev, changed }: Props = $props();

  let error = $state("");
  let detail = $state<{ id: number; list: number[] } | null>(null);
  /** The group whose arrows are showing. */
  let editing = $state("");

  const team = $derived(session.human);
  const chart = $derived(after(rev, () => parse<DepthView>(session.league.depthChart(team))));
  const players = $derived(after(rev, () => new Map(parse<PlayerView[]>(session.league.roster(team)).map((p) => [p.id, p]))));

  async function setOrder(pos: string, order: number[]) {
    error = "";
    try {
      parse<null>(session.league.setDepth(team, pos, JSON.stringify(order)));
      await changed();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  function move(pos: string, i: number, by: number) {
    const order = [...chart.order[pos]];
    const j = i + by;
    if (j < 0 || j >= order.length) return;
    [order[i], order[j]] = [order[j], order[i]];
    void setOrder(pos, order);
  }
</script>

<div class="depth">
  <div class="board">
    {#if error}<p class="error">{error}</p>{/if}
    <div class="groups">
      {#each POSITIONS as pos (pos)}
        {@const order = chart.order[pos] ?? []}
        {@const n = chart.starters[pos] ?? 1}
        {@const manual = chart.manual.includes(pos)}
        {@const edit = editing === pos}
        <section>
          <header>
            <h2 class="chalk">{pos}</h2>
            {#if manual}<button onclick={() => setOrder(pos, [])} title="You set this order: go back to the best OVR">Automatic</button>{/if}
            {#if order.length > 1}<button class="edit" class:active={edit} onclick={() => (editing = edit ? "" : pos)}>{edit ? "Done" : "Edit order"}</button>{/if}
          </header>
          <ol>
            {#each order as id, k (id)}
              {@const p = players.get(id)}
              {#if p}
                <li class:out={p.out > 0} class:first={k === n}>
                  <span class="role">{k < n ? spotLabel(chart, pos, k) : ""}</span>
                  <button class="link who" onclick={() => (detail = { id, list: order })}>{p.name}</button>
                  <span class="build">{p.position !== pos ? p.position : ""}{#if p.out > 0}<b class="hurt">OUT {p.out}</b>{/if}</span>
                  <Ovr ovr={p.ovr} pct={p.pct} size="0.8rem" />
                  <span class="act">
                    {#if edit}
                      <button disabled={k === 0} onclick={() => move(pos, k, -1)} aria-label="Move {p.name} up">▲</button>
                      <button disabled={k === order.length - 1} onclick={() => move(pos, k, 1)} aria-label="Move {p.name} down">▼</button>
                    {:else if k >= n && p.out === 0}
                      <button title="Make {p.name} a starter" onclick={() => setOrder(pos, withStarter(chart, players, id))}>Start</button>
                    {/if}
                  </span>
                </li>
              {/if}
            {/each}
          </ol>
        </section>
      {/each}
    </div>
  </div>
</div>

{#if detail}
  {@const d = detail}
  <PlayerDetail
    league={session.league}
    id={d.id}
    colors={session.team?.colors}
    pattern={session.team?.pattern}
    teamName={session.team?.name}
    list={d.list}
    onnav={(id) => (detail = { ...d, id })}
    onclose={() => (detail = null)}
    onposition={() => void changed()}
  />
{/if}

<style>
  .depth {
    padding: 1rem;
    min-height: 100%;
    background: #2b2018;
  }
  .groups {
    columns: 21rem;
    column-gap: 1.8rem;
  }
  section {
    break-inside: avoid;
    margin-bottom: 1.1rem;
  }
  header {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    border-bottom: 2px solid rgba(241, 244, 238, 0.35);
    padding-bottom: 0.2rem;
  }
  h2 {
    margin: 0;
    font-size: var(--t-xl);
  }
  header button {
    padding: 0.1rem 0.5rem;
    font-size: var(--t-xs);
  }
  .edit {
    margin-left: auto;
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: grid;
    grid-template-columns: 2.6rem minmax(0, 1fr) auto auto 4.2rem;
    gap: 0.45rem;
    align-items: center;
    min-height: 1.75rem;
    font-size: var(--t-sm);
  }
  li.first {
    margin-top: 0.15rem;
    padding-top: 0.15rem;
    border-top: 1px dashed rgba(241, 244, 238, 0.5);
  }
  li.out {
    opacity: 0.65;
  }
  .role {
    font-family: var(--bc);
    font-weight: 700;
    opacity: 0.85;
  }
  .board .who {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    border: none;
  }
  .build {
    font-size: var(--t-xs);
    opacity: 0.85;
  }
  .hurt {
    margin-left: 0.3rem;
    color: #ff8a7a;
  }
  .act {
    display: flex;
    justify-content: flex-end;
    gap: 0.2rem;
  }
  .act button {
    padding: 0.05rem 0.4rem;
    font-size: var(--t-xs);
  }
  .error {
    color: #ff8a7a;
  }
</style>
