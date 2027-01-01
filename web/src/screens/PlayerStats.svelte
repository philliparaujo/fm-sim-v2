<script lang="ts">
  // Every player's season: "All" is the leaders in each category, then a
  // sortable table for each (passing, rushing, receiving, blocking, defense,
  // coverage, special teams), filtered by team, position and starters, regular season
  // or playoffs, with each player's points in that category alone
  // (`categoryPoints`). Zeros are dim, and a rate with nothing to divide by
  // is blank. Sorted by a rate, players with only a few plays behind theirs
  // come last. Click a player for his card.
  import Ovr from "../components/Ovr.svelte";
  import PlayerDetail from "../components/PlayerDetail.svelte";
  import TeamPicker from "../components/TeamPicker.svelte";
  import TeamTag from "../components/TeamTag.svelte";
  import { keep } from "../lib/keep.svelte";
  import { after, categoryPoints, parse, points as fantasy, ratingAgainst, starters, type PlayerLine, type Session } from "../lib/league";
  import { enough, fmt, STAT_CATS } from "../lib/statcols";

  let { session, rev }: { session: Session; rev: number } = $props();

  const CATS = STAT_CATS;
  const ui = keep("players", () => ({
    all: true,
    startersOnly: false,
    cat: "passing",
    team: -1,
    position: "",
    postseason: false,
    sort: null as { key: string; desc: boolean } | null,
  }));
  const { all, startersOnly, cat, team, position, postseason, sort } = $derived(ui);
  let detail = $state<number | null>(null);

  const lines = $derived(after(rev, () => parse<PlayerLine[]>(session.league.seasonLines(postseason))));
  const starting = $derived(after(rev, () => starters(session)));
  const current = $derived(CATS.find((c) => c.key === cat) ?? CATS[0]);
  const positions = $derived([...new Set(lines.filter(current.has).map((l) => session.names[String(l.id)]?.[2]).filter(Boolean))].sort() as string[]);

  type Row = { l: PlayerLine; name: string; pos: string; team: number; ovr: number; pct: number; pts: number };
  const rows = $derived.by(() => {
    const out: Row[] = [];
    for (const l of lines) {
      const n = session.names[String(l.id)];
      if (!n || !current.has(l)) continue;
      if (team >= 0 && n[3] !== team) continue;
      if (position && n[2] !== position) continue;
      if (startersOnly && !starting.has(l.id)) continue;
      out.push({ l, name: n[0], pos: n[2], team: n[3], ovr: n[4], pct: n[5], pts: categoryPoints(l, current.key) });
    }
    const s = sort ?? { key: current.sort, desc: true };
    const c = current.cols.find((x) => x.key === s.key);
    const key = (r: Row): number | string =>
      s.key === "name" ? r.name : s.key === "ovr" ? r.ovr : s.key === "games" ? r.l.games : s.key === "pts" ? r.pts : c ? c.get(r.l) : 0;
    out.sort((a, b) => {
      const [x, y] = [key(a), key(b)];
      if (typeof x === "string") return (s.desc ? -1 : 1) * x.localeCompare(String(y));
      // Players without the number go last either way, after those with too
      // few plays for it to mean much.
      const last = (r: Row, x: number) => (Number.isNaN(x) ? 2 : enough(current, c, r.l) ? 0 : 1);
      const [p, q] = [last(a, x), last(b, y as number)];
      if (p !== q) return p - q;
      return s.desc ? (y as number) - x : x - (y as number);
    });
    return out;
  });

  function sortBy(key: string) {
    const s = sort ?? { key: current.sort, desc: true };
    const low = key === "name" || current.cols.find((c) => c.key === key)?.low;
    ui.sort = s.key === key ? { key, desc: !s.desc } : { key, desc: !low };
  }
  const arrow = (key: string) => {
    const s = sort ?? { key: current.sort, desc: true };
    return s.key === key ? (s.desc ? " ▼" : " ▲") : "";
  };

  // ---- Leaders ----
  /** Players in each category. */
  const LEAD = 3;
  /** [label, [[id, value]]], in the league's order, then points. */
  const leaders = $derived.by(() => {
    void rev;
    if (!all) return [];
    const list = parse<[string, [number, number][]][]>(session.league.leaders(LEAD));
    const top = (keep: (g: string) => boolean): [number, number][] =>
      parse<PlayerLine[]>(session.league.seasonLines(false))
        .map((l) => [l.id, fantasy(l, session.names[String(l.id)]?.[2] ?? "")] as [number, number])
        .filter(([id, v]) => v > 0 && keep(session.names[String(id)]?.[2] ?? ""))
        .sort((a, b) => b[1] - a[1])
        .slice(0, LEAD);
    const offense = (g: string) => ["QB", "RB", "WR", "TE"].includes(g);
    const defense = (g: string) => ["DE", "DT", "LB", "CB", "S"].includes(g);
    // Cornerbacks and safeties thrown at enough to tell.
    const shut = parse<PlayerLine[]>(session.league.seasonLines(false))
      .filter((l) => ["CB", "S"].includes(session.names[String(l.id)]?.[2] ?? "") && (l.cover_targets ?? 0) >= 3 * l.games)
      .map((l) => [l.id, ratingAgainst(l)] as [number, number])
      .sort((a, b) => a[1] - b[1])
      .slice(0, LEAD);
    const at = list.findIndex(([label]) => label === "Field goals");
    list.splice(at < 0 ? list.length : at, 0, ["Passer rating against", shut]);
    return [...list, ["Points: offense", top(offense)], ["Points: blocking", top((g) => ["OT", "OG", "C"].includes(g))], ["Points: defense", top(defense)]] as [string, [number, number][]][];
  });
  const leaderFmt = (label: string, v: number) =>
    label.startsWith("Passer rating") || label === "Punt average" || label.startsWith("Points") ? v.toFixed(1) : String(Math.round(v));
</script>

<div class="page table">
  <div class="bar">
      <span class="seg">
        <button class:active={all} onclick={() => (ui.all = true)} title="The leaders in every category">All</button>
        {#each CATS as c (c.key)}
          <button
            class:active={!all && cat === c.key}
            onclick={() => {
              ui.all = false;
              if (ui.cat === c.key) return;
              ui.cat = c.key;
              ui.sort = null;
              ui.position = "";
            }}>{c.label}</button
          >
        {/each}
      </span>
    {#if !all}
      <TeamPicker {session} bind:value={ui.team} all="All teams" />
      <select bind:value={ui.position} aria-label="Position">
        <option value="">All positions</option>
        {#each positions as p (p)}<option value={p}>{p}</option>{/each}
      </select>
      <label class="small" title="Players at the top of their team's depth chart now"><input type="checkbox" bind:checked={ui.startersOnly} /> Starters</label>
      <label class="small"><input type="checkbox" bind:checked={ui.postseason} /> Playoffs</label>
    {/if}
  </div>

  {#if !all}
    <div class="wrap felt-panel">
      {#if rows.length === 0}
        <p class="muted">No {current.label.toLowerCase()} stats yet.</p>
      {:else}
        <table class="stats">
          <thead>
            <tr>
              <th>#</th>
              <th class="left"><button class="sort" onclick={() => sortBy("name")}>Player{arrow("name")}</button></th>
              <th class="left">Team</th>
              <th class="left">Pos</th>
              <th><button class="sort" onclick={() => sortBy("ovr")}>OVR{arrow("ovr")}</button></th>
              <th><button class="sort" onclick={() => sortBy("games")}>G{arrow("games")}</button></th>
              {#each current.cols as c (c.key)}<th title={c.title ?? ""}><button class="sort" onclick={() => sortBy(c.key)}>{c.label}{arrow(c.key)}</button></th>{/each}
              <th class="pts" title="Fantasy-style points from {current.label.toLowerCase()} alone"><button class="sort" onclick={() => sortBy("pts")}>Pts{arrow("pts")}</button></th>
            </tr>
          </thead>
          <tbody>
            {#each rows as r, k (r.l.id)}
              {@const t = session.teams[r.team]}
              <tr class:me={r.team === session.human}>
                <td class="muted">{k + 1}</td>
                <td class="left"><button class="link" onclick={() => (detail = r.l.id)}>{r.name}</button></td>
                <td class="left"><TeamTag team={t} /></td>
                <td class="left">{r.pos}</td>
                <td><Ovr ovr={r.ovr} pct={r.pct} size="0.75rem" /></td>
                <td>{r.l.games}</td>
                {#each current.cols as c (c.key)}{@const x = c.get(r.l)}<td class:zero={x === 0}>{fmt(x, c.digits)}</td>{/each}
                <td class="pts">{r.pts.toFixed(1)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </div>
  {:else}
    <div class="leaders">
      {#each leaders as [label, list] (label)}
        <section class="felt-panel leader-card">
          <h3 class="bc">{label}</h3>
          {#each list as [id, v], k (id)}
            {@const n = session.names[String(id)]}
            {#if n}
              <button class="leader" class:first={k === 0} class:me={n[3] === session.human} onclick={() => (detail = id)}>
                <span class="rank bc">{k + 1}</span>
                <TeamTag team={session.teams[n[3]]} />
                <span class="nm">{n[0]}</span>
                <span class="muted pos">{n[2]}</span>
                <b class="v">{leaderFmt(label, v)}</b>
              </button>
            {/if}
          {:else}
            <div class="muted">No one yet.</div>
          {/each}
        </section>
      {/each}
    </div>
  {/if}
</div>

{#if detail !== null}
  {@const n = session.names[String(detail)]}
  {@const t = n ? session.teams[n[3]] : null}
  <PlayerDetail {session} id={detail} colors={t?.colors} pattern={t?.pattern} teamName={t?.name ?? ""} onclose={() => (detail = null)} />
{/if}

<style>
  .page {
    min-height: 100%;
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
    margin-bottom: 0.6rem;
  }
  .seg {
    display: inline-flex;
    flex-wrap: wrap;
    gap: 0.2rem;
  }
  .wrap {
    overflow-x: auto;
  }
  table.stats .left {
    text-align: left;
  }
  tr.me td {
    color: var(--gold);
    font-weight: 700;
  }
  th.pts,
  td.pts {
    color: var(--gold);
  }
  tr.me td.pts {
    color: var(--gold);
  }
  .leaders {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(19rem, 100%), 1fr));
    gap: 0.8rem;
  }
  .leader-card h3 {
    margin: 0 0 0.35rem;
    color: var(--gold);
    font-size: var(--t-md);
  }
  .leader {
    display: grid;
    grid-template-columns: 1rem auto minmax(0, 1fr) auto 3.2rem;
    align-items: center;
    gap: 0.4rem;
    width: 100%;
    padding: 0.18rem 0.2rem;
    border: 0;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
    border-radius: 0;
    background: none;
    text-align: left;
    font-size: var(--t-sm);
  }
  .leader:hover .nm {
    text-decoration: underline;
  }
  .leader.first {
    padding: 0.35rem 0.2rem;
    font-size: var(--t-md);
  }
  .leader.first .v {
    color: var(--gold);
    font-size: var(--t-lg);
  }
  .leader .rank {
    color: var(--muted);
  }
  .leader .nm {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .leader .pos {
    font-size: var(--t-xs);
  }
  .leader .v {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .leader.me .nm {
    color: var(--gold);
    font-weight: 700;
  }
  .zero {
    color: var(--muted);
    opacity: 0.7;
  }
  .small {
    font-size: var(--t-sm);
  }
</style>
