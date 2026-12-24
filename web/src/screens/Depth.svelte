<script lang="ts">
  // The depth chart, in the film room: each position's order chalked on
  // the board, starters above the line. Move a player up or down to set
  // the order by hand (the rest follow by OVR); "Auto" goes back to OVR.
  // The fullback (O4) and the returner are named here too. The lines show
  // each starter's spot (LT ... RT, DE/DT) and each player's build: the auto
  // order puts builds in their spots, but anyone can play anywhere. Open a
  // player to move him to another position (a WR to RB, an OT to OG): his
  // card shows his OVR at each.
  import PlayerDetail from "../components/PlayerDetail.svelte";
  import { after, POSITIONS, parse, type DepthView, type PlayerView, type Session } from "../lib/league";

  type Props = { session: Session; rev: number; changed: () => Promise<void> };
  let { session, rev, changed }: Props = $props();

  let error = $state("");
  let detail = $state<number | null>(null);
  let position = $state<string>("QB");

  const team = $derived(session.human);
  const chart = $derived(after(rev, () => parse<DepthView>(session.league.depthChart(team))));
  const players = $derived(after(rev, () => new Map(parse<PlayerView[]>(session.league.roster(team)).map((p) => [p.id, p]))));
  const backs = $derived([...players.values()].filter((p) => p.group === "RB" || p.group === "TE"));

  async function apply(result: string) {
    error = "";
    try {
      parse<null>(result);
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
    void apply(session.league.setDepth(team, pos, JSON.stringify(order)));
  }

  const auto = (pos: string) => apply(session.league.setDepth(team, pos, "[]"));
  /** The spots the lines' starters play. */
  const SPOTS: Record<string, string[]> = { OL: ["LT", "LG", "C", "RG", "RT"], DL: ["DE", "DT", "DT", "DE"] };
  const label = (pos: string, k: number) => (pos === "TE" && k === 2 ? "TE3/FB" : (SPOTS[pos]?.[k] ?? `${pos}${k + 1}`));
</script>

<div class="depth">
  <div class="board">
    <div class="tabs">
      {#each POSITIONS as pos (pos)}
        <button class:active={position === pos} onclick={() => (position = pos)}>
          {pos}{chart.manual.includes(pos) ? "*" : ""}
        </button>
      {/each}
    </div>
    {#if error}<p class="error">{error}</p>{/if}
    <div class="sheet">
      <div class="col">
        <h2 class="chalk">
          {position}
          <small>{chart.manual.includes(position) ? "set by hand" : "by OVR"}</small>
          {#if chart.manual.includes(position)}<button onclick={() => auto(position)}>Auto</button>{/if}
        </h2>
        <ol>
          {#each chart.order[position] ?? [] as id, k (id)}
            {@const p = players.get(id)}
            {#if k === (chart.starters[position] ?? 1)}<li class="line chalk" aria-hidden="true">— backups —</li>{/if}
            <li class="slot" class:out={(p?.out ?? 0) > 0}>
              <span class="role chalk">{k < (chart.starters[position] ?? 1) ? label(position, k) : ""}</span>
              <button class="who" onclick={() => (detail = id)}>
                <span class="chalk">{p?.number ?? ""} {p?.name ?? `#${id}`}{#if p && SPOTS[position]}<small class="build"> {p.position}</small>{/if}</span>
                <span class="chalk ovr">{p?.ovr ?? ""}</span>
                {#if p && p.out > 0}<span class="hurt">OUT {p.out}</span>{/if}
              </button>
              <button disabled={k === 0} onclick={() => move(position, k, -1)} aria-label="Up">▲</button>
              <button disabled={k === (chart.order[position]?.length ?? 0) - 1} onclick={() => move(position, k, 1)} aria-label="Down">▼</button>
            </li>
          {/each}
        </ol>
      </div>
      <div class="col specials">
        <h2 class="chalk">Fullback</h2>
        <p class="chalk note">The lead blocker in I formations: your next tight end (after the TEs the formation already uses) unless you name one. Two-RB sets play your RB2.</p>
        <select
          value={chart.fullback ?? -1}
          onchange={(e) => apply(session.league.setFullback(team, BigInt(Number(e.currentTarget.value))))}
        >
          <option value={-1}>Next TE (auto)</option>
          {#each backs as p (p.id)}<option value={p.id}>{p.position} {p.name} ({p.ovr})</option>{/each}
        </select>
        <h2 class="chalk">Returner</h2>
        <p class="chalk note">Kicks and punts. Auto picks the most dangerous ball carrier who isn't a top starter.</p>
        <select
          value={chart.namedReturner ?? -1}
          onchange={(e) => apply(session.league.setReturner(team, BigInt(Number(e.currentTarget.value))))}
        >
          <option value={-1}>Auto{chart.namedReturner === null && chart.returner !== null ? ` (${players.get(chart.returner)?.name ?? ""})` : ""}</option>
          {#each [...players.values()] as p (p.id)}<option value={p.id}>{p.position} {p.name} ({p.ovr})</option>{/each}
        </select>
        <p class="chalk note">Injured players sit; the next one up plays. Open a player to move him to another position.</p>
      </div>
    </div>
  </div>
</div>

{#if detail !== null}
  <PlayerDetail league={session.league} id={detail} colors={session.team?.colors} pattern={session.team?.pattern} teamName={session.team?.name} onclose={() => (detail = null)} onposition={() => void changed()} />
{/if}

<style>
  .depth {
    padding: 1rem;
    min-height: 100%;
    background: #2b2018;
  }
  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    margin-bottom: 0.8rem;
  }
  .sheet {
    display: grid;
    grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr);
    gap: 1.5rem;
  }
  h2 {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    margin: 0 0 0.5rem;
    font-size: 1.4rem;
  }
  h2 small {
    font-size: 0.8rem;
    opacity: 0.7;
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .slot {
    display: grid;
    grid-template-columns: 2.6rem 1fr auto auto;
    gap: 0.3rem;
    align-items: center;
    padding: 0.15rem 0;
  }
  .slot.out {
    opacity: 0.55;
  }
  .role {
    font-size: 0.9rem;
  }
  .who {
    display: flex;
    gap: 0.6rem;
    align-items: center;
    text-align: left;
    border: none !important;
    padding: 0.2rem 0.3rem;
  }
  .build {
    opacity: 0.6;
    font-size: 0.75em;
  }
  .who .ovr {
    margin-left: auto;
    opacity: 0.8;
  }
  .hurt {
    color: #ff8a7a;
    font-weight: 700;
    font-size: 0.75rem;
  }
  .line {
    margin: 0.35rem 0;
    text-align: center;
    border-top: 2px dashed rgba(241, 244, 238, 0.5);
    font-size: 0.8rem;
    opacity: 0.7;
    padding-top: 0.15rem;
  }
  .specials select {
    width: 100%;
  }
  .note {
    font-size: 0.8rem;
    opacity: 0.8;
    margin: 0.2rem 0 0.4rem;
  }
  .specials h2 {
    margin-top: 1rem;
  }
  .specials h2:first-child {
    margin-top: 0;
  }
  .error {
    color: #ff8a7a;
  }
  @media (max-width: 720px) {
    .sheet {
      grid-template-columns: 1fr;
    }
  }
</style>
