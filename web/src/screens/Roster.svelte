<script lang="ts">
  // Rosters on the table. The team's OVRs up top (overall, offense,
  // defense, and each position group with its rank in the league), then
  // either the formation (starters as cards where they line up, backups as
  // small chips under them) or a compact list with season stats. Any card
  // opens the player's full ratings.
  import MiniCard from "../components/MiniCard.svelte";
  import Ovr from "../components/Ovr.svelte";
  import PlayerDetail from "../components/PlayerDetail.svelte";
  import { after, gradeColor, parse, POSITIONS, rankColor, record, statLine, tierLegend, topTraits, type DepthView, type PlayerLine, type PlayerView, type Session, type Team } from "../lib/league";

  let { session, rev }: { session: Session; rev: number } = $props();

  const mine = () => session.human;
  let team = $state(mine());
  let detail = $state<number | null>(null);
  let view = $state<"formation" | "list">((localStorage.getItem("fm-sim-roster-view") as "formation" | "list" | null) ?? "formation");
  $effect(() => {
    try {
      localStorage.setItem("fm-sim-roster-view", view);
    } catch {
      // Not remembered.
    }
  });

  const t = $derived(after(rev, () => session.teams[team]));
  const players = $derived(after(rev, () => parse<PlayerView[]>(session.league.roster(team))));
  const depth = $derived(after(rev, () => parse<DepthView>(session.league.depthChart(team))));
  const season = $derived(after(rev, () => new Map(parse<PlayerLine[]>(session.league.teamSeason(team)).map((l) => [l.id, l]))));
  const byId = $derived(new Map(players.map((p) => [p.id, p])));
  const hurt = $derived(players.filter((p) => p.out > 0).length);

  /** A team OVR's rank in the league (1 the best), and a percentile for its tier color. */
  function rank(get: (x: Team) => number): { rank: number; pct: number } {
    const mineV = get(t);
    const better = session.teams.filter((x) => get(x) > mineV).length;
    const n = session.teams.length;
    return { rank: better + 1, pct: n > 1 ? Math.round((100 * (n - 1 - better)) / (n - 1)) : 50 };
  }
  const groupOvr = (pos: string) => (x: Team) => x.ovr.groups.find(([p]) => p === pos)?.[1] ?? 0;
  const BIG: [string, (x: Team) => number][] = [
    ["Team", (x) => x.ovr.overall],
    ["Offense", (x) => x.ovr.offense],
    ["Defense", (x) => x.ovr.defense],
  ];
  const ord = (n: number) => `${n}${n % 10 === 1 && n !== 11 ? "st" : n % 10 === 2 && n !== 12 ? "nd" : n % 10 === 3 && n !== 13 ? "rd" : "th"}`;

  // ---- Formation ----
  // [position, starter index, slot label, grid column, grid row]
  type Slot = [string, number, string, number, number];
  const OFFENSE: Slot[] = [
    ["WR", 0, "WR1", 1, 1],
    ["OL", 0, "LT", 3, 1],
    ["OL", 1, "LG", 4, 1],
    ["OL", 2, "C", 5, 1],
    ["OL", 3, "RG", 6, 1],
    ["OL", 4, "RT", 7, 1],
    ["TE", 0, "TE", 8, 1],
    ["WR", 1, "WR2", 9, 1],
    ["WR", 2, "SLOT", 2, 2],
    ["QB", 0, "QB", 5, 2],
    ["RB", 0, "RB", 5, 3],
  ];
  const DEFENSE: Slot[] = [
    ["CB", 0, "CB1", 1, 1],
    ["DL", 0, "DE", 3, 1],
    ["DL", 1, "DT", 4, 1],
    ["DL", 2, "DT", 6, 1],
    ["DL", 3, "DE", 7, 1],
    ["CB", 1, "CB2", 9, 1],
    ["CB", 2, "NICKEL", 2, 2],
    ["LB", 0, "LB", 3, 2],
    ["LB", 1, "MLB", 5, 2],
    ["LB", 2, "LB", 7, 2],
    ["S", 0, "FS", 4, 3],
    ["S", 1, "SS", 6, 3],
  ];
  const SPECIAL: Slot[] = [
    ["K", 0, "K", 1, 1],
    ["P", 0, "P", 2, 1],
  ];

  /** A slot's starter and the backups shown under him: the group's backups dealt out in depth order over its starters. */
  function slotPlayers(pos: string, k: number): { starter: PlayerView | null; backups: PlayerView[] } {
    const order = (depth.order[pos] ?? []).map((id) => byId.get(id)).filter((p): p is PlayerView => p !== undefined);
    const n = depth.starters[pos] ?? 1;
    const backups = order.slice(n).filter((_, i) => i % n === k);
    return { starter: order[k] ?? null, backups };
  }
  const returner = $derived(depth.returner !== null ? (byId.get(depth.returner) ?? null) : null);

  // ---- List ----
  const groups = $derived(
    POSITIONS.map((pos) => [pos, players.filter((p) => p.group === pos).sort((a, b) => b.ovr - a.ovr)] as const).filter(
      ([, list]) => list.length > 0,
    ),
  );
</script>

{#snippet formation(slots: Slot[], rows: number)}
  <div class="formation" style:grid-template-rows="repeat({rows}, auto)">
    {#each slots as [pos, k, label, col, row] (label + k + pos)}
      {@const s = slotPlayers(pos, k)}
      <div class="slot" style:grid-column={col} style:grid-row={row}>
        {#if s.starter}
          <MiniCard player={s.starter} colors={t.colors} slot={label} onclick={() => (detail = s.starter?.id ?? null)} />
        {:else}
          <div class="empty bc">{label}<small>empty</small></div>
        {/if}
        {#each s.backups as b (b.id)}
          <MiniCard player={b} colors={t.colors} small onclick={() => (detail = b.id)} />
        {/each}
      </div>
    {/each}
  </div>
{/snippet}

<div class="roster table">
  <div class="head felt-panel">
    <select bind:value={team} aria-label="Team">
      {#each session.teams as x (x.id)}<option value={x.id}>{x.name}{x.id === session.human ? " (you)" : ""}</option>{/each}
    </select>
    <span class="bc rec">{record(t.record)}</span>
    <span class="muted">{players.length} players{hurt ? ` · ${hurt} injured` : ""}</span>
    <span class="views">
      <button class:active={view === "formation"} onclick={() => (view = "formation")}>Formation</button>
      <button class:active={view === "list"} onclick={() => (view = "list")}>List</button>
    </span>
  </div>

  <div class="ratings felt-panel">
    {#each BIG as [label, get] (label)}
      {@const r = rank(get)}
      <div class="big">
        <span class="bc">{label}</span>
        <Ovr ovr={get(t)} tier={rankColor(r.pct)} size="1.6rem" />
        <small class="muted">{ord(r.rank)} of {session.teams.length}</small>
      </div>
    {/each}
    <div class="groups">
      {#each t.ovr.groups as [pos, ovr] (pos)}
        {@const r = rank(groupOvr(pos))}
        <div class="group" title="{pos} starters: {ord(r.rank)} in the league">
          <span class="bc">{pos}</span>
          <Ovr {ovr} tier={rankColor(r.pct)} size="0.95rem" />
          <small class="muted">{ord(r.rank)}</small>
        </div>
      {/each}
    </div>
    <div class="legend muted">
      OVR colors: the same OVR is the same rank at every position (team OVRs: by league rank):
      {#each tierLegend() as [label, color] (label)}<span class="ovr-badge" style:--tier={color}>{label}</span>{/each}
    </div>
  </div>

  {#if players.length === 0}
    <p class="muted">No players yet: the draft fills the roster.</p>
  {:else if view === "formation"}
    <div class="scroll">
      <section class="side">
        <h2 class="bc">Offense <Ovr ovr={t.ovr.offense} size="0.9rem" /></h2>
        {@render formation(OFFENSE, 3)}
      </section>
      <section class="side">
        <h2 class="bc">Defense <Ovr ovr={t.ovr.defense} size="0.9rem" /></h2>
        {@render formation(DEFENSE, 3)}
      </section>
      <section class="side">
        <h2 class="bc">Special teams</h2>
        <div class="formation special">
          {#each SPECIAL as [pos, k, label, col, row] (label)}
            {@const s = slotPlayers(pos, k)}
            <div class="slot" style:grid-column={col} style:grid-row={row}>
              {#if s.starter}<MiniCard player={s.starter} colors={t.colors} slot={label} onclick={() => (detail = s.starter?.id ?? null)} />{/if}
            </div>
          {/each}
          {#if returner}
            <div class="slot" style:grid-column={3} style:grid-row={1}>
              <MiniCard player={returner} colors={t.colors} slot="KR/PR" onclick={() => (detail = returner?.id ?? null)} />
            </div>
          {/if}
        </div>
      </section>
    </div>
  {:else}
    <div class="felt-panel list">
      <table class="stats">
        <thead><tr><th>Player</th><th>#</th><th>OVR</th><th class="keys">Top traits</th><th class="season">Season</th></tr></thead>
        {#each groups as [pos, list] (pos)}
          <tbody>
            <tr class="group-row"><td colspan="5" class="bc">{pos} <span class="muted">{list.length}</span></td></tr>
            {#each list as p (p.id)}
              {@const line = season.get(p.id)}
              <tr class="row" onclick={() => (detail = p.id)}>
                <td>
                  <span class="pos">{p.position}</span>
                  {p.name}
                  {#if p.rookie}<span class="tag">R</span>{/if}
                  {#if p.out > 0}<span class="tag hurt">Out {p.out}</span>{/if}
                </td>
                <td class="muted">{p.number}</td>
                <td><Ovr ovr={p.ovr} pct={p.pct} size="0.85rem" /></td>
                <td class="keys">
                  {#each topTraits(p) as r (r.attr)}
                    <span class="key" title={r.name}><b style:color={gradeColor(r.grade)}>{r.grade}</b> <small>{r.attr}</small> {r.rating}</span>
                  {/each}
                  {#each p.moves as m (m)}<span class="tag">{m}</span>{/each}
                </td>
                <td class="season muted">{line ? `${line.games ?? 0} g · ${statLine(line)}` : ""}</td>
              </tr>
            {/each}
          </tbody>
        {/each}
      </table>
    </div>
  {/if}
</div>

{#if detail !== null}
  <PlayerDetail league={session.league} id={detail} colors={t.colors} teamName={t.name} onclose={() => (detail = null)} list={players.map((p) => p.id)} onnav={(id) => (detail = id)} />
{/if}

<style>
  .roster {
    min-height: 100%;
    display: flex;
    flex-direction: column;
    gap: 0.7rem;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
    align-items: center;
  }
  .rec {
    font-size: 1.2rem;
  }
  .views {
    margin-left: auto;
    display: flex;
    gap: 0.25rem;
  }
  .ratings {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.6rem 1.4rem;
  }
  .big {
    display: grid;
    grid-template-columns: auto auto;
    align-items: center;
    gap: 0 0.45rem;
  }
  .big .bc {
    font-size: 1rem;
    color: var(--gold);
  }
  .big small {
    grid-column: 1 / 3;
    font-size: 0.7rem;
  }
  .groups {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem 0.8rem;
    margin-left: auto;
  }
  .group {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.05rem;
    min-width: 2.2rem;
  }
  .group .bc {
    font-size: 0.75rem;
  }
  .group small {
    font-size: 0.62rem;
  }
  .legend {
    flex-basis: 100%;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.35rem;
    font-size: 0.72rem;
  }
  .legend .ovr-badge {
    font-size: 0.7rem;
  }
  .scroll {
    overflow-x: auto;
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
  }
  .side h2 {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    margin: 0 0 0.35rem;
    font-size: 1.05rem;
    color: var(--gold);
  }
  .formation {
    display: grid;
    grid-template-columns: repeat(9, minmax(6.6rem, 1fr));
    gap: 0.4rem 0.45rem;
    min-width: 62rem;
    padding: 0.6rem;
    border-radius: 6px;
    background:
      repeating-linear-gradient(90deg, transparent 0 calc(100% / 9 - 1px), rgba(255, 255, 255, 0.05) calc(100% / 9 - 1px) calc(100% / 9)),
      rgba(0, 0, 0, 0.18);
  }
  .formation.special {
    min-width: 0;
    grid-template-columns: repeat(3, minmax(6.6rem, 9rem));
  }
  .slot {
    display: flex;
    flex-direction: column;
    gap: 0.18rem;
    min-width: 0;
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 0.4rem;
    border: 2px dashed rgba(255, 255, 255, 0.3);
    border-radius: 6px;
    color: var(--muted);
  }
  .list {
    overflow-x: auto;
  }
  .group-row td {
    padding-top: 0.7rem;
    color: var(--gold);
    font-size: 0.95rem;
  }
  .row {
    cursor: pointer;
  }
  .row:hover td {
    background: rgba(255, 255, 255, 0.05);
  }
  .pos {
    display: inline-block;
    min-width: 1.8rem;
    color: var(--muted);
    font-size: 0.75rem;
  }
  .tag {
    margin-left: 0.3rem;
    padding: 0 0.25rem;
    font-size: 0.65rem;
    border-radius: 2px;
    background: #2a6bb0;
    color: #fff;
  }
  .tag.hurt {
    background: #c62f22;
  }
  td.keys,
  th.keys {
    text-align: left;
  }
  .key {
    display: inline-block;
    min-width: 3.4rem;
  }
  .key small {
    color: var(--muted);
    font-size: 0.65rem;
  }
  td.season,
  th.season {
    text-align: left;
    white-space: normal;
    font-size: 0.75rem;
    min-width: 12rem;
  }
  @media (max-width: 760px) {
    .groups {
      margin-left: 0;
    }
  }
</style>
