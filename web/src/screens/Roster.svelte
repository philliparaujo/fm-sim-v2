<script lang="ts">
  // Rosters on the table. One strip up top (the team, its record, and its
  // OVRs: overall, offense, defense and each position group, colored by
  // league rank, with the group's head count against what it wants, as
  // the draft shows it, and what this season's practice has added to each:
  // now against the same players at their season-start ratings), then the formation: starters as cards where they line
  // up, backups as small chips under them. The defense shows its base
  // eleven, with the nickel back set apart as the sub who comes on against
  // three receivers; the kicker, punter and returner fill the offense's
  // open corner. Any card opens the player; on your team that is also
  // where you move him to another position.
  import HeadCount from "../components/HeadCount.svelte";
  import MiniCard from "../components/MiniCard.svelte";
  import Ovr from "../components/Ovr.svelte";
  import PlayerDetail from "../components/PlayerDetail.svelte";
  import { after, parse, rankColor, record, type DepthView, type Need, type PlayerView, type Session, type Team } from "../lib/league";

  let { session, rev, changed }: { session: Session; rev: number; changed: () => Promise<void> } = $props();

  /** Your team, or a spectator's first. */
  const first = () => Math.max(0, session.human);
  let team = $state(first());
  let detail = $state<number | null>(null);

  const t = $derived(after(rev, () => session.teams[team]));
  const players = $derived(after(rev, () => parse<PlayerView[]>(session.league.roster(team))));
  const depth = $derived(after(rev, () => parse<DepthView>(session.league.depthChart(team))));
  const needs = $derived(after(rev, () => new Map(parse<Need[]>(session.league.needs(team)).map((n) => [n.position, n]))));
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
  const BIG: [string, (x: Team) => number, (x: Team) => number][] = [
    ["Team", (x) => x.ovr.overall, (x) => x.gains.overall],
    ["Offense", (x) => x.ovr.offense, (x) => x.gains.offense],
    ["Defense", (x) => x.ovr.defense, (x) => x.gains.defense],
  ];
  const groupGain = (pos: string) => t.gains.groups.find(([p]) => p === pos)?.[1] ?? 0;
  /** Whether a season gain shows: a tenth or more either way. */
  const shows = (g: number) => Math.abs(g) >= 0.05;
  /** A season gain as shown: "+1.4". */
  const signed = (g: number) => (g >= 0 ? "+" : "−") + Math.abs(g).toFixed(1);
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
  /** The nickel back: the sub, not one of the base eleven. */
  const NICKEL: Slot = ["CB", 2, "NICKEL", 2, 2];
  const DEFENSE: Slot[] = [
    ["CB", 0, "CB1", 1, 1],
    ["DL", 0, "DE", 3, 1],
    ["DL", 1, "DT", 4, 1],
    ["DL", 2, "DT", 6, 1],
    ["DL", 3, "DE", 7, 1],
    ["CB", 1, "CB2", 9, 1],
    ["LB", 0, "LB", 3, 2],
    ["LB", 1, "MLB", 5, 2],
    ["LB", 2, "LB", 7, 2],
    ["S", 0, "FS", 4, 3],
    ["S", 1, "SS", 6, 3],
  ];
  const SPECIAL: Slot[] = [
    ["K", 0, "K", 7, 3],
    ["P", 0, "P", 8, 3],
  ];

  /** A slot's starter and the backups shown under him: the group's backups dealt out in depth order over its starters. */
  function slotPlayers(pos: string, k: number): { starter: PlayerView | null; backups: PlayerView[] } {
    const order = (depth.order[pos] ?? []).map((id) => byId.get(id)).filter((p): p is PlayerView => p !== undefined);
    const n = depth.starters[pos] ?? 1;
    const backups = order.slice(n).filter((_, i) => i % n === k);
    return { starter: order[k] ?? null, backups };
  }
  const returner = $derived(depth.returner !== null ? (byId.get(depth.returner) ?? null) : null);

</script>

{#snippet slot([pos, k, label, col, row]: Slot, cls = "")}
  {@const s = slotPlayers(pos, k)}
  <div class="slot {cls}" style:grid-column={col} style:grid-row={row}>
    {#if s.starter}
      <MiniCard player={s.starter} colors={t.colors} slot={label} onclick={() => (detail = s.starter?.id ?? null)} />
    {:else}
      <div class="empty bc">{label}<small>empty</small></div>
    {/if}
    {#each s.backups as b (b.id)}
      <MiniCard player={b} colors={t.colors} small onclick={() => (detail = b.id)} />
    {/each}
  </div>
{/snippet}

<div class="roster table">
  <div class="head felt-panel">
    <select bind:value={team} aria-label="Team">
      {#each session.teams as x (x.id)}<option value={x.id}>{x.name}{x.id === session.human ? " (you)" : ""}</option>{/each}
    </select>
    <span class="bc rec">{record(t.record)}</span>
    <span class="muted small">{players.length} players</span>
    {#if hurt}<span class="hurt-count">{hurt} injured</span>{/if}
    {#each BIG as [label, get, gained] (label)}
      {@const r = rank(get)}
      {@const g = gained(t)}
      <div class="big" title="{label}: {ord(r.rank)} of {session.teams.length}{shows(g) ? `; ${signed(g)} this season from practice` : ''}">
        <span class="bc">{label}</span>
        <Ovr ovr={get(t)} tier={rankColor(r.pct)} size="1.25rem" />
        {#if shows(g)}<small class="gain" class:down={g < 0}>{signed(g)}</small>{/if}
        <small class="muted">{ord(r.rank)}</small>
      </div>
    {/each}
    <div class="groups">
      {#each t.ovr.groups as [pos, ovr] (pos)}
        {@const r = rank(groupOvr(pos))}
        {@const n = needs.get(pos)}
        {@const g = groupGain(pos)}
        <div class="group" title="{pos} starters: {ord(r.rank)} in the league{shows(g) ? `; ${signed(g)} this season from practice` : ''}">
          <span class="bc">{pos}</span>
          <Ovr {ovr} tier={rankColor(r.pct)} size="0.85rem" />
          <small class="muted">{ord(r.rank)}</small>
          <small class="gain" class:down={g < 0} class:none={!shows(g)}>{shows(g) ? signed(g) : "·"}</small>
          {#if n}<small><HeadCount need={n} label={false} /></small>{/if}
        </div>
      {/each}
    </div>
  </div>

  {#if players.length === 0}
    <p class="muted">No players yet: the draft fills the roster.</p>
  {:else}
    <div class="scroll">
      <section class="side">
        <h2 class="bc">Offense <Ovr ovr={t.ovr.offense} size="0.9rem" /> <span class="st-label">Special teams ↘</span></h2>
        <div class="formation">
          {#each OFFENSE as s (s[2] + s[1] + s[0])}{@render slot(s)}{/each}
          {#each SPECIAL as s (s[2])}{@render slot(s, "special")}{/each}
          {#if returner}
            <div class="slot special" style:grid-column={9} style:grid-row={3}>
              <MiniCard player={returner} colors={t.colors} slot="KR/PR" onclick={() => (detail = returner?.id ?? null)} />
            </div>
          {/if}
        </div>
      </section>
      <section class="side">
        <h2 class="bc">Defense <Ovr ovr={t.ovr.defense} size="0.9rem" /></h2>
        <div class="formation">
          {#each DEFENSE as s (s[2] + s[1] + s[0])}{@render slot(s)}{/each}
          {@render slot(NICKEL, "sub")}
        </div>
      </section>
    </div>
  {/if}
</div>

{#if detail !== null}
  <PlayerDetail
    league={session.league}
    id={detail}
    colors={t.colors}
    teamName={t.name}
    onclose={() => (detail = null)}
    list={players.map((p) => p.id)}
    onnav={(id) => (detail = id)}
    onposition={team === session.human ? () => void changed() : undefined}
  />
{/if}

<style>
  .roster {
    min-height: 100%;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem 1rem;
    align-items: center;
    padding: 0.45rem 0.8rem;
  }
  .rec {
    font-size: 1.2rem;
  }
  .hurt-count {
    padding: 0 0.35rem;
    border-radius: 3px;
    background: #e03a2c;
    color: #fff;
    font-size: 0.75rem;
    font-weight: 700;
  }
  .big {
    display: flex;
    align-items: center;
    gap: 0.35rem;
  }
  .big .bc {
    font-size: 0.95rem;
    color: var(--gold);
  }
  .big small {
    font-size: 0.68rem;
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
  .gain {
    color: #7ee29b;
    font-weight: 700;
  }
  .gain.down {
    color: #f08a7e;
  }
  .gain.none {
    opacity: 0.35;
  }
  .group .bc {
    font-size: 0.75rem;
  }
  .group small {
    font-size: 0.62rem;
  }
  .scroll {
    overflow-x: auto;
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }
  .side h2 {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    margin: 0 0 0.25rem;
    font-size: 1rem;
    color: var(--gold);
  }
  .st-label {
    margin-left: auto;
    margin-right: 0.5rem;
    font-size: 0.75rem;
    color: var(--muted);
  }
  .formation {
    display: grid;
    grid-template-columns: repeat(9, minmax(6.6rem, 1fr));
    grid-template-rows: repeat(3, auto);
    gap: 0.3rem 0.45rem;
    min-width: 62rem;
    padding: 0.45rem 0.6rem;
    border-radius: 6px;
    background:
      repeating-linear-gradient(90deg, transparent 0 calc(100% / 9 - 1px), rgba(255, 255, 255, 0.05) calc(100% / 9 - 1px) calc(100% / 9)),
      rgba(0, 0, 0, 0.18);
  }
  .slot {
    display: flex;
    flex-direction: column;
    gap: 0.18rem;
    min-width: 0;
  }
  .slot.special {
    padding-top: 0.15rem;
    border-top: 1px dashed rgba(255, 255, 255, 0.25);
  }
  /* The nickel: a dashed frame and a "sub" tag, not one of the eleven. */
  .slot.sub {
    position: relative;
    padding: 0.25rem;
    border: 1px dashed rgba(244, 239, 225, 0.45);
    border-radius: 7px;
    opacity: 0.92;
  }
  .slot.sub::before {
    content: "sub";
    position: absolute;
    top: -0.55rem;
    left: 0.4rem;
    padding: 0 0.2rem;
    font-size: 0.6rem;
    color: var(--muted);
    background: #0f3b23;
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
  @media (max-width: 760px) {
    .groups {
      margin-left: 0;
    }
  }
</style>
