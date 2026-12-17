<script lang="ts">
  // Full season stats: every player's line in sortable tables by category
  // (passing, rushing, receiving, defense, kicking, returns), filtered by
  // team and position, regular season or playoffs; and team stats for and
  // against. Click a player for his card.
  import Ovr from "./Ovr.svelte";
  import PlayerDetail from "./PlayerDetail.svelte";
  import { after, ink, parse, record, type PlayerLine, type Session, type Standing, type TeamStats } from "../lib/league";

  let { session, rev }: { session: Session; rev: number } = $props();

  type Col = { key: string; label: string; get: (l: PlayerLine) => number; digits?: number; title?: string };
  type Cat = { key: string; label: string; has: (l: PlayerLine) => boolean; sort: string; cols: Col[] };
  const v = (l: PlayerLine, k: string) => l[k] ?? 0;
  const per = (a: number, b: number) => (b ? a / b : 0);
  /** NFL passer rating. */
  function rating(l: PlayerLine): number {
    const att = v(l, "pass_attempts");
    if (!att) return 0;
    const c = (x: number) => Math.max(0, Math.min(2.375, x));
    const a = c((v(l, "completions") / att - 0.3) * 5);
    const b = c((v(l, "pass_yards") / att - 3) * 0.25);
    const t = c((v(l, "pass_tds") / att) * 20);
    const i = c(2.375 - (v(l, "interceptions_thrown") / att) * 25);
    return ((a + b + t + i) / 6) * 100;
  }
  const col = (key: string, label: string, digits = 0, title?: string): Col => ({ key, label, get: (l) => v(l, key), digits, title });

  const CATS: Cat[] = [
    {
      key: "passing",
      label: "Passing",
      has: (l) => v(l, "pass_attempts") > 0,
      sort: "pass_yards",
      cols: [
        col("completions", "Cmp"),
        col("pass_attempts", "Att"),
        { key: "pct", label: "Pct", get: (l) => 100 * per(v(l, "completions"), v(l, "pass_attempts")), digits: 1 },
        col("pass_yards", "Yds"),
        { key: "ypa", label: "Y/A", get: (l) => per(v(l, "pass_yards"), v(l, "pass_attempts")), digits: 1 },
        col("pass_tds", "TD"),
        col("interceptions_thrown", "INT"),
        col("sacked", "Sk", 0, "Times sacked"),
        { key: "rate", label: "Rate", get: rating, digits: 1, title: "Passer rating" },
        { key: "ypg", label: "Yds/G", get: (l) => per(v(l, "pass_yards"), l.games), digits: 1 },
      ],
    },
    {
      key: "rushing",
      label: "Rushing",
      has: (l) => v(l, "rushes") > 0,
      sort: "rush_yards",
      cols: [
        col("rushes", "Att"),
        col("rush_yards", "Yds"),
        { key: "ypc", label: "Avg", get: (l) => per(v(l, "rush_yards"), v(l, "rushes")), digits: 1 },
        col("rush_tds", "TD"),
        col("rush_long", "Long"),
        col("fumbles", "Fum"),
        { key: "ypg", label: "Yds/G", get: (l) => per(v(l, "rush_yards"), l.games), digits: 1 },
      ],
    },
    {
      key: "receiving",
      label: "Receiving",
      has: (l) => v(l, "targets") > 0,
      sort: "receiving_yards",
      cols: [
        col("targets", "Tgt"),
        col("receptions", "Rec"),
        col("receiving_yards", "Yds"),
        { key: "ypr", label: "Avg", get: (l) => per(v(l, "receiving_yards"), v(l, "receptions")), digits: 1 },
        col("receiving_tds", "TD"),
        col("receiving_long", "Long"),
        col("yards_after_catch", "YAC"),
        col("drops", "Drops"),
        { key: "ypg", label: "Yds/G", get: (l) => per(v(l, "receiving_yards"), l.games), digits: 1 },
      ],
    },
    {
      key: "defense",
      label: "Defense",
      has: (l) => v(l, "tackles") + v(l, "sacks") + v(l, "interceptions") + v(l, "passes_defended") > 0,
      sort: "tackles",
      cols: [
        col("tackles", "Tkl"),
        col("tackles_for_loss", "TFL"),
        col("sacks", "Sk"),
        col("pressures", "Pres", 0, "Pressures"),
        col("interceptions", "INT"),
        col("passes_defended", "PD", 0, "Passes defended"),
        col("forced_fumbles", "FF"),
        col("fumble_recoveries", "FR"),
        col("defensive_tds", "TD"),
      ],
    },
    {
      key: "kicking",
      label: "Kicking",
      has: (l) => v(l, "fg_attempts") + v(l, "xp_attempts") + v(l, "punts") > 0,
      sort: "fg_made",
      cols: [
        col("fg_made", "FGM"),
        col("fg_attempts", "FGA"),
        { key: "fgpct", label: "FG%", get: (l) => 100 * per(v(l, "fg_made"), v(l, "fg_attempts")), digits: 1 },
        col("fg_long", "Long"),
        col("xp_made", "XPM"),
        col("xp_attempts", "XPA"),
        col("punts", "Punts"),
        { key: "pavg", label: "P Avg", get: (l) => per(v(l, "punt_yards"), v(l, "punts")), digits: 1 },
      ],
    },
    {
      key: "returns",
      label: "Returns",
      has: (l) => v(l, "kick_returns") + v(l, "punt_returns") > 0,
      sort: "kick_return_yards",
      cols: [
        col("kick_returns", "KR"),
        col("kick_return_yards", "KR Yds"),
        { key: "kravg", label: "KR Avg", get: (l) => per(v(l, "kick_return_yards"), v(l, "kick_returns")), digits: 1 },
        col("punt_returns", "PR"),
        col("punt_return_yards", "PR Yds"),
        { key: "pravg", label: "PR Avg", get: (l) => per(v(l, "punt_return_yards"), v(l, "punt_returns")), digits: 1 },
        col("return_tds", "TD"),
      ],
    },
  ];

  let view = $state<"players" | "teams">("players");
  let cat = $state("passing");
  let team = $state(-1);
  let position = $state("");
  let postseason = $state(false);
  let sort = $state<{ key: string; desc: boolean } | null>(null);
  let teamSort = $state<{ key: string; desc: boolean }>({ key: "ppg", desc: true });
  let detail = $state<number | null>(null);

  const lines = $derived(after(rev, () => parse<PlayerLine[]>(session.league.seasonLines(postseason))));
  const current = $derived(CATS.find((c) => c.key === cat) ?? CATS[0]);
  const positions = $derived([...new Set(lines.filter(current.has).map((l) => session.names[String(l.id)]?.[2]).filter(Boolean))].sort() as string[]);

  type Row = { l: PlayerLine; name: string; pos: string; team: number; ovr: number; pct: number };
  const rows = $derived.by(() => {
    const out: Row[] = [];
    for (const l of lines) {
      const n = session.names[String(l.id)];
      if (!n || !current.has(l)) continue;
      if (team >= 0 && n[3] !== team) continue;
      if (position && n[2] !== position) continue;
      out.push({ l, name: n[0], pos: n[2], team: n[3], ovr: n[4], pct: n[5] });
    }
    const s = sort ?? { key: current.sort, desc: true };
    const c = current.cols.find((x) => x.key === s.key);
    const key = (r: Row): number | string =>
      s.key === "name" ? r.name : s.key === "ovr" ? r.ovr : s.key === "games" ? r.l.games : c ? c.get(r.l) : 0;
    out.sort((a, b) => {
      const [x, y] = [key(a), key(b)];
      const d = typeof x === "string" ? x.localeCompare(String(y)) : x - (y as number);
      return s.desc ? -d : d;
    });
    return out;
  });

  function sortBy(key: string) {
    const s = sort ?? { key: current.sort, desc: true };
    sort = s.key === key ? { key, desc: !s.desc } : { key, desc: key !== "name" };
  }
  const arrow = (key: string) => {
    const s = sort ?? { key: current.sort, desc: true };
    return s.key === key ? (s.desc ? " ▼" : " ▲") : "";
  };
  const fmt = (x: number, digits = 0) => (digits ? x.toFixed(digits) : String(Math.round(x)));

  // ---- Team stats ----
  type Totals = { games: number; for: Partial<TeamStats>; against: Partial<TeamStats> };
  const totals = $derived(after(rev, () => parse<Totals[]>(session.league.teamTotals())));
  const standings = $derived(after(rev, () => parse<Standing[]>(session.league.standings())));
  type TeamCol = { key: string; label: string; get: (t: number) => number; digits?: number; title?: string; low?: boolean; signed?: boolean };
  const tv = (t: number, side: "for" | "against", k: string) => (totals[t]?.[side]?.[k] as number | undefined) ?? 0;
  const g = (t: number) => Math.max(1, totals[t]?.games ?? 0);
  const net = (t: number, side: "for" | "against") => tv(t, side, "pass_yards") - tv(t, side, "sack_yards");
  const yards = (t: number, side: "for" | "against") => net(t, side) + tv(t, side, "rush_yards");
  const turnovers = (t: number, side: "for" | "against") => tv(t, side, "interceptions") + tv(t, side, "fumbles_lost");
  const standing = (t: number) => standings.find((s) => s.team === t);
  const points = (t: number) => (standing(t)?.points_for ?? 0) - (standing(t)?.points_against ?? 0);
  const TEAM_COLS: TeamCol[] = [
    { key: "ovr", label: "OVR", get: (t) => session.teams[t].ovr.overall },
    { key: "ppg", label: "Pts/G", get: (t) => (standing(t)?.points_for ?? 0) / g(t), digits: 1 },
    { key: "oppg", label: "Opp/G", get: (t) => (standing(t)?.points_against ?? 0) / g(t), digits: 1, low: true },
    { key: "pdiff", label: "Pt diff/G", get: (t) => points(t) / g(t), digits: 1, signed: true, title: "Points scored minus allowed, a game" },
    { key: "ypg", label: "Yds/G", get: (t) => yards(t, "for") / g(t), digits: 1 },
    { key: "pass", label: "Pass/G", get: (t) => net(t, "for") / g(t), digits: 1 },
    { key: "rush", label: "Rush/G", get: (t) => tv(t, "for", "rush_yards") / g(t), digits: 1 },
    { key: "ypp", label: "Y/Play", get: (t) => yards(t, "for") / Math.max(1, tv(t, "for", "plays")), digits: 2 },
    { key: "third", label: "3rd%", get: (t) => (100 * tv(t, "for", "third_conversions")) / Math.max(1, tv(t, "for", "third_downs")), digits: 1 },
    { key: "aypg", label: "Yds/G allowed", get: (t) => yards(t, "against") / g(t), digits: 1, low: true },
    { key: "apass", label: "Pass/G allowed", get: (t) => net(t, "against") / g(t), digits: 1, low: true },
    { key: "arush", label: "Rush/G allowed", get: (t) => tv(t, "against", "rush_yards") / g(t), digits: 1, low: true },
    { key: "aypp", label: "Y/Play allowed", get: (t) => yards(t, "against") / Math.max(1, tv(t, "against", "plays")), digits: 2, low: true },
    { key: "ydiff", label: "Yd diff/G", get: (t) => (yards(t, "for") - yards(t, "against")) / g(t), digits: 1, signed: true, title: "Yards gained minus allowed, a game" },
    { key: "sacks", label: "Sacks", get: (t) => tv(t, "against", "sacks"), title: "Sacks by its defense" },
    { key: "sacked", label: "Sacked", get: (t) => tv(t, "for", "sacks"), low: true, title: "Times its QBs were sacked" },
    { key: "take", label: "Takeaways", get: (t) => turnovers(t, "against") },
    { key: "give", label: "Giveaways", get: (t) => turnovers(t, "for"), low: true },
    { key: "todiff", label: "TO diff", get: (t) => turnovers(t, "against") - turnovers(t, "for"), signed: true, title: "Takeaways minus giveaways" },
  ];
  const teamRows = $derived.by(() => {
    void totals;
    const c = TEAM_COLS.find((x) => x.key === teamSort.key) ?? TEAM_COLS[1];
    return session.teams.map((t) => t.id).sort((a, b) => (teamSort.desc ? c.get(b) - c.get(a) : c.get(a) - c.get(b)));
  });
  /** A column's league rank for team `t` (1 the best). */
  function teamRank(c: TeamCol, t: number): number {
    const mine = c.get(t);
    return 1 + session.teams.filter((x) => (c.low ? c.get(x.id) < mine : c.get(x.id) > mine)).length;
  }
  function sortTeams(key: string) {
    const c = TEAM_COLS.find((x) => x.key === key);
    teamSort = teamSort.key === key ? { key, desc: !teamSort.desc } : { key, desc: !c?.low };
  }
</script>

<div class="bar">
  <span class="seg">
    <button class:active={view === "players"} onclick={() => (view = "players")}>Players</button>
    <button class:active={view === "teams"} onclick={() => (view = "teams")}>Teams</button>
  </span>
  {#if view === "players"}
    <span class="seg">
      {#each CATS as c (c.key)}
        <button
          class:active={cat === c.key}
          onclick={() => {
            cat = c.key;
            sort = null;
            position = "";
          }}>{c.label}</button
        >
      {/each}
    </span>
    <select bind:value={team} aria-label="Team">
      <option value={-1}>All teams</option>
      {#each session.teams as t (t.id)}<option value={t.id}>{t.name}</option>{/each}
    </select>
    <select bind:value={position} aria-label="Position">
      <option value="">All positions</option>
      {#each positions as p (p)}<option value={p}>{p}</option>{/each}
    </select>
    <label class="small"><input type="checkbox" bind:checked={postseason} /> Playoffs</label>
    <span class="muted small">{rows.length} players</span>
  {/if}
</div>

{#if view === "players"}
  <div class="wrap felt-panel">
    {#if rows.length === 0}
      <p class="muted">No {current.label.toLowerCase()} stats yet.</p>
    {:else}
      <table class="stats sortable">
        <thead>
          <tr>
            <th>#</th>
            <th class="left" onclick={() => sortBy("name")}>Player{arrow("name")}</th>
            <th class="left">Team</th>
            <th class="left">Pos</th>
            <th onclick={() => sortBy("ovr")}>OVR{arrow("ovr")}</th>
            <th onclick={() => sortBy("games")}>G{arrow("games")}</th>
            {#each current.cols as c (c.key)}<th title={c.title ?? ""} onclick={() => sortBy(c.key)}>{c.label}{arrow(c.key)}</th>{/each}
          </tr>
        </thead>
        <tbody>
          {#each rows as r, k (r.l.id)}
            {@const t = session.teams[r.team]}
            <tr class:me={r.team === session.human}>
              <td class="muted">{k + 1}</td>
              <td class="left"><button class="link" onclick={() => (detail = r.l.id)}>{r.name}</button></td>
              <td class="left"><span class="abbr" style:background={t.colors[0]} style:color={ink(t.colors[0])}>{t.abbr}</span></td>
              <td class="left">{r.pos}</td>
              <td><Ovr ovr={r.ovr} pct={r.pct} size="0.75rem" /></td>
              <td>{r.l.games}</td>
              {#each current.cols as c (c.key)}<td>{fmt(c.get(r.l), c.digits)}</td>{/each}
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>
{:else}
  <div class="wrap felt-panel">
    <table class="stats sortable">
      <thead>
        <tr>
          <th class="left">Team</th>
          <th class="left">W-L-T</th>
          {#each TEAM_COLS as c (c.key)}
            <th title={c.title ?? ""} onclick={() => sortTeams(c.key)}>{c.label}{teamSort.key === c.key ? (teamSort.desc ? " ▼" : " ▲") : ""}</th>
          {/each}
        </tr>
      </thead>
      <tbody>
        {#each teamRows as id (id)}
          {@const t = session.teams[id]}
          <tr class:me={id === session.human}>
            <td class="left"><span class="abbr" style:background={t.colors[0]} style:color={ink(t.colors[0])}>{t.abbr}</span> {t.name}</td>
            <td class="left">{record(t.record)}</td>
            {#each TEAM_COLS as c (c.key)}
              {@const r = teamRank(c, id)}
              <td class:top={r <= 3} class:bottom={r > session.teams.length - 3} title="{c.label}: {r} of {session.teams.length}">
                {#if c.key === "ovr"}<Ovr ovr={c.get(id)} size="0.75rem" />{:else}{c.signed && c.get(id) > 0 ? "+" : ""}{fmt(c.get(id), c.digits)}{/if}
              </td>
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
    <p class="muted small">Regular season. Passing yards are net of sacks. Green: top 3 in the league; red: bottom 3.</p>
  </div>
{/if}

{#if detail !== null}
  {@const n = session.names[String(detail)]}
  {@const t = n ? session.teams[n[3]] : null}
  <PlayerDetail league={session.league} id={detail} colors={t?.colors} teamName={t?.name ?? ""} onclose={() => (detail = null)} />
{/if}

<style>
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
    margin-bottom: 0.6rem;
  }
  .seg {
    display: inline-flex;
    gap: 0.2rem;
  }
  .wrap {
    overflow-x: auto;
  }
  .sortable th {
    cursor: pointer;
    user-select: none;
  }
  .sortable th:first-child {
    cursor: default;
  }
  table.stats .left {
    text-align: left;
  }
  tr.me td {
    color: var(--gold);
    font-weight: 700;
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
    text-align: left;
  }
  .link:hover {
    text-decoration: underline;
  }
  .abbr {
    display: inline-block;
    min-width: 2.4rem;
    padding: 0 0.25rem;
    border-radius: 2px;
    font-weight: 700;
    text-align: center;
  }
  td.top {
    color: #7fe0a0;
  }
  td.bottom {
    color: #f08a7a;
  }
  .small {
    font-size: 0.8rem;
  }
</style>
