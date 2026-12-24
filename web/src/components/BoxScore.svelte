<script lang="ts">
  // A game's box score: the line score, the team stats side by side, and
  // each side's players: a summary (the starting QB, the leading rusher and
  // the two leading receivers), then passing, rushing, receiving, defense,
  // kicking and returns in the season tables' columns (`statcols`), with
  // each player's OVR and points in that category. Teams show in the colors
  // they wore on the field, as on the score bug.
  import { categoryPoints, type PlayerLine, type Session, type TeamStats } from "../lib/league";
  import { fmt, STAT_CATS } from "../lib/statcols";
  import Ovr from "./Ovr.svelte";
  import TeamTag from "./TeamTag.svelte";

  type Props = {
    session: Session;
    /** League team ids: [home, away]. */
    teams: [number, number];
    score: [number, number];
    stats: [TeamStats, TeamStats];
    players: [PlayerLine[], PlayerLine[]];
  };
  let { session, teams, score, stats, players }: Props = $props();

  const t = $derived(teams.map((id) => session.teams[id]));
  const worn = $derived(session.colors(teams[0], teams[1]));
  const periods = $derived(Math.max(4, ...stats.map((s) => s.by_period.length)));
  const pl = (p: number) => (p <= 4 ? `${p}` : p === 5 ? "OT" : `${p - 4}OT`);
  const n = (v: number) => Math.round(v);
  const pct = (a: number, b: number) => (b ? `${a}/${b}` : "0/0");
  const time = (s: number) => `${Math.floor(s / 60)}:${String(Math.round(s % 60)).padStart(2, "0")}`;

  const ROWS: [string, (s: TeamStats) => string][] = [
    ["First downs", (s) => `${s.first_downs}`],
    ["Total yards", (s) => `${n(s.pass_yards - s.sack_yards + s.rush_yards)}`],
    ["Passing", (s) => `${s.completions}/${s.pass_attempts}, ${n(s.pass_yards - s.sack_yards)} yds`],
    ["Rushing", (s) => `${s.rushes}-${n(s.rush_yards)}`],
    ["Sacked", (s) => `${s.sacks}-${n(s.sack_yards)}`],
    ["3rd down", (s) => pct(s.third_conversions, s.third_downs)],
    ["4th down", (s) => pct(s.fourth_conversions, s.fourth_downs)],
    ["Turnovers", (s) => `${s.interceptions + s.fumbles_lost}`],
    ["Fumbles–lost", (s) => `${s.fumbles ?? 0}-${s.fumbles_lost}`],
    ["Red zone TDs", (s) => pct(s.red_zone_tds ?? 0, s.red_zone_trips ?? 0)],
    ["Punts", (s) => (s.punts ? `${s.punts}, ${(s.punt_yards / s.punts).toFixed(1)} avg` : "0")],
    ["Field goals", (s) => pct(s.fg_made, s.fg_attempts)],
    ["Returns", (s) => `${s.kick_returns + s.punt_returns}-${n(s.kick_return_yards + s.punt_return_yards)}`],
    ["Possession", (s) => time(s.possession)],
  ];

  /** A game's columns: the season tables' own, less the per-game ones. */
  const SECTIONS = STAT_CATS.map((c) => ({ ...c, cols: c.cols.filter((x) => !x.season) }));
  /** The tab: -1 is the summary. */
  let section = $state(-1);

  // Lines leave out their zeros: read a missing stat as 0.
  const lines = $derived(
    players.map((side) => side.map((l) => new Proxy(l, { get: (o, k) => (o as Record<string | symbol, number>)[k] ?? 0 }))),
  );
  type Lead = [string, PlayerLine, string];
  /** Each side's starting QB, leading rusher and two leading receivers, with their lines. */
  const summary = $derived(
    lines.map((side): Lead[] => {
      const top = (keep: (l: PlayerLine) => boolean, key: (l: PlayerLine) => number, count: number) =>
        side.filter(keep).sort((a, b) => key(b) - key(a)).slice(0, count);
      const out: Lead[] = [];
      /** ", 2 TD", or nothing when there were none. */
      const opt = (v: number, what: string) => (v ? `, ${v} ${what}` : "");
      for (const l of top((l) => l.pass_attempts > 0, (l) => l.pass_attempts, 1)) {
        out.push(["Passing", l, `${l.completions}/${l.pass_attempts}, ${n(l.pass_yards)} yds${opt(l.pass_tds, "TD")}${opt(l.interceptions_thrown, "INT")}`]);
      }
      for (const l of top((l) => l.rushes > 0, (l) => l.rush_yards, 1)) {
        out.push(["Rushing", l, `${l.rushes} car, ${n(l.rush_yards)} yds${opt(l.rush_tds, "TD")}`]);
      }
      for (const l of top((l) => l.receptions > 0, (l) => l.receiving_yards, 2)) {
        out.push(["Receiving", l, `${l.receptions} rec, ${n(l.receiving_yards)} yds${opt(l.receiving_tds, "TD")}`]);
      }
      return out;
    }),
  );
</script>

<div class="box">
  <table class="stats line">
    <thead>
      <tr>
        <th></th>
        {#each Array.from({ length: periods }, (_, i) => i + 1) as p (p)}<th>{pl(p)}</th>{/each}
        <th>T</th>
      </tr>
    </thead>
    <tbody>
      {#each [0, 1] as side (side)}
        <tr>
          <td><TeamTag team={t[side]} color={worn[side]} /></td>
          {#each Array.from({ length: periods }, (_, i) => i) as p (p)}<td>{stats[side].by_period[p] ?? 0}</td>{/each}
          <td><b>{score[side]}</b></td>
        </tr>
      {/each}
    </tbody>
  </table>

  <table class="stats team">
    <thead>
      <tr>
        <th></th>
        {#each [0, 1] as side (side)}<th><TeamTag team={t[side]} color={worn[side]} /></th>{/each}
      </tr>
    </thead>
    <tbody>
      {#each ROWS as [label, f] (label)}
        <tr><td>{label}</td><td>{f(stats[0])}</td><td>{f(stats[1])}</td></tr>
      {/each}
    </tbody>
  </table>

  <div class="tabs">
    <button class:active={section === -1} onclick={() => (section = -1)}>Summary</button>
    {#each SECTIONS as s, k (s.key)}
      <button class:active={section === k} onclick={() => (section = k)}>{s.label}</button>
    {/each}
  </div>
  {#if section === -1}
    {#each [0, 1] as side (side)}
      <table class="stats players summary">
        <thead>
          <tr>
            <th colspan="2"><TeamTag team={t[side]} color={worn[side]} /> leaders</th>
            <th>OVR</th>
            <th></th>
          </tr>
        </thead>
        <tbody>
          {#each summary[side] as [what, l], k (k)}
            {@const o = session.ovr(l.id)}
            <tr>
              <td class="muted">{what}</td>
              <td>{session.name(l.id)} <span class="muted">{session.names[String(l.id)]?.[2] ?? ""}</span></td>
              <td>{#if o}<Ovr ovr={o.ovr} pct={o.pct} size="0.75rem" />{/if}</td>
              <td class="line">{summary[side][k][2]}</td>
            </tr>
          {:else}
            <tr><td class="muted">None</td></tr>
          {/each}
        </tbody>
      </table>
    {/each}
  {:else}
  {#each [0, 1] as side (side)}
    {@const s = SECTIONS[section]}
    {@const sortCol = s.cols.find((c) => c.key === s.sort)}
    {@const rows = lines[side].filter(s.has).sort((a, b) => (sortCol ? sortCol.get(b) - sortCol.get(a) : categoryPoints(b, s.key) - categoryPoints(a, s.key)))}
    <table class="stats players">
      <thead>
        <tr>
          <th><TeamTag team={t[side]} color={worn[side]} /> {s.label}</th>
          <th>OVR</th>
          {#each s.cols as c (c.key)}<th title={c.title ?? ""}>{c.label}</th>{/each}
          <th class="pts" title="Fantasy-style points from {s.label.toLowerCase()} alone">Pts</th>
        </tr>
      </thead>
      <tbody>
        {#each rows as l (l.id)}
          {@const o = session.ovr(l.id)}
          {@const pos = session.names[String(l.id)]?.[2] ?? ""}
          <tr>
            <td>{session.name(l.id)} <span class="muted">{pos}</span></td>
            <td>{#if o}<Ovr ovr={o.ovr} pct={o.pct} size="0.75rem" />{/if}</td>
            {#each s.cols as c (c.key)}<td>{fmt(c.get(l), c.digits)}</td>{/each}
            <td class="pts">{categoryPoints(l, s.key).toFixed(1)}</td>
          </tr>
        {:else}
          <tr><td class="muted">None</td></tr>
        {/each}
      </tbody>
    </table>
  {/each}
  {/if}
</div>

<style>
  .box {
    display: flex;
    flex-direction: column;
    gap: 0.8rem;
  }
  .pts {
    color: var(--gold);
  }
  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem;
  }
  .summary td.line {
    text-align: left;
    white-space: nowrap;
  }
  .players td:first-child {
    max-width: 12rem;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
