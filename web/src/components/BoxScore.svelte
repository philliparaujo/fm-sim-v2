<script lang="ts">
  // A game's box score: the line score, the team stats side by side, and
  // each side's passing, rushing, receiving, defense and kicking, with
  // each player's OVR. Teams show in the colors they wore on the field.
  import { type PlayerLine, type Session, type TeamStats } from "../lib/league";
  import Ovr from "./Ovr.svelte";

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
    ["Punts", (s) => (s.punts ? `${s.punts}, ${(s.punt_yards / s.punts).toFixed(1)} avg` : "0")],
    ["Field goals", (s) => pct(s.fg_made, s.fg_attempts)],
    ["Returns", (s) => `${s.kick_returns + s.punt_returns}-${n(s.kick_return_yards + s.punt_return_yards)}`],
    ["Possession", (s) => time(s.possession)],
  ];

  type Section = { title: string; cols: [string, (l: PlayerLine) => string][]; keep: (l: PlayerLine) => boolean; sort: (l: PlayerLine) => number };
  const SECTIONS: Section[] = [
    {
      title: "Passing",
      keep: (l) => l.pass_attempts > 0,
      sort: (l) => l.pass_attempts,
      cols: [
        ["C/Att", (l) => `${l.completions}/${l.pass_attempts}`],
        ["Yds", (l) => `${n(l.pass_yards)}`],
        ["TD", (l) => `${l.pass_tds}`],
        ["Int", (l) => `${l.interceptions_thrown}`],
        ["Sk", (l) => `${l.sacked}`],
      ],
    },
    {
      title: "Rushing",
      keep: (l) => l.rushes > 0,
      sort: (l) => l.rush_yards,
      cols: [
        ["Car", (l) => `${l.rushes}`],
        ["Yds", (l) => `${n(l.rush_yards)}`],
        ["Avg", (l) => (l.rush_yards / l.rushes).toFixed(1)],
        ["TD", (l) => `${l.rush_tds}`],
        ["Long", (l) => `${n(l.rush_long)}`],
      ],
    },
    {
      title: "Receiving",
      keep: (l) => l.targets > 0,
      sort: (l) => l.receiving_yards,
      cols: [
        ["Tgt", (l) => `${l.targets}`],
        ["Rec", (l) => `${l.receptions}`],
        ["Yds", (l) => `${n(l.receiving_yards)}`],
        ["TD", (l) => `${l.receiving_tds}`],
        ["Long", (l) => `${n(l.receiving_long)}`],
        ["YAC", (l) => `${n(l.yards_after_catch)}`],
      ],
    },
    {
      title: "Defense",
      keep: (l) => l.tackles + l.sacks + l.interceptions + l.passes_defended + l.forced_fumbles > 0,
      sort: (l) => l.tackles + 3 * l.sacks + 4 * l.interceptions,
      cols: [
        ["Tkl", (l) => `${l.tackles}`],
        ["TFL", (l) => `${l.tackles_for_loss}`],
        ["Sk", (l) => `${l.sacks}`],
        ["Int", (l) => `${l.interceptions}`],
        ["PD", (l) => `${l.passes_defended}`],
      ],
    },
    {
      title: "Kicking",
      keep: (l) => l.fg_attempts + l.xp_attempts + l.punts > 0,
      sort: (l) => l.fg_attempts + l.punts,
      cols: [
        ["FG", (l) => pct(l.fg_made, l.fg_attempts)],
        ["XP", (l) => pct(l.xp_made, l.xp_attempts)],
        ["Long", (l) => `${n(l.fg_long)}`],
        ["Punts", (l) => `${l.punts}`],
        ["Avg", (l) => (l.punts ? (l.punt_yards / l.punts).toFixed(1) : "–")],
      ],
    },
    {
      title: "Returns",
      keep: (l) => l.kick_returns + l.punt_returns > 0,
      sort: (l) => l.kick_return_yards + l.punt_return_yards,
      cols: [
        ["KR", (l) => `${l.kick_returns}-${n(l.kick_return_yards)}`],
        ["PR", (l) => `${l.punt_returns}-${n(l.punt_return_yards)}`],
        ["TD", (l) => `${l.return_tds}`],
        ["", () => ""],
        ["", () => ""],
      ],
    },
  ];
  let section = $state(0);
  // Lines leave out their zeros: read a missing stat as 0.
  const lines = $derived(
    players.map((side) => side.map((l) => new Proxy(l, { get: (o, k) => (o as Record<string | symbol, number>)[k] ?? 0 }))),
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
          <td><span class="chip" style:background={worn[side]}></span>{t[side].abbr}</td>
          {#each Array.from({ length: periods }, (_, i) => i) as p (p)}<td>{stats[side].by_period[p] ?? 0}</td>{/each}
          <td><b>{score[side]}</b></td>
        </tr>
      {/each}
    </tbody>
  </table>

  <table class="stats team">
    <thead><tr><th></th><th>{t[0].abbr}</th><th>{t[1].abbr}</th></tr></thead>
    <tbody>
      {#each ROWS as [label, f] (label)}
        <tr><td>{label}</td><td>{f(stats[0])}</td><td>{f(stats[1])}</td></tr>
      {/each}
    </tbody>
  </table>

  <div class="tabs">
    {#each SECTIONS as s, k (s.title)}
      <button class:active={section === k} onclick={() => (section = k)}>{s.title}</button>
    {/each}
  </div>
  {#each [0, 1] as side (side)}
    {@const s = SECTIONS[section]}
    {@const rows = lines[side].filter(s.keep).sort((a, b) => s.sort(b) - s.sort(a))}
    <table class="stats players">
      <thead>
        <tr>
          <th><span class="chip" style:background={worn[side]}></span>{t[side].abbr} {s.title}</th>
          <th>OVR</th>
          {#each s.cols as [h], k (k)}<th>{h}</th>{/each}
        </tr>
      </thead>
      <tbody>
        {#each rows as l (l.id)}
          {@const o = session.ovr(l.id)}
          <tr>
            <td>{session.name(l.id)} <span class="muted">{session.names[String(l.id)]?.[2] ?? ""}</span></td>
            <td>{#if o}<Ovr ovr={o.ovr} pct={o.pct} size="0.75rem" />{/if}</td>
            {#each s.cols as [, f], k (k)}<td>{f(l)}</td>{/each}
          </tr>
        {:else}
          <tr><td class="muted">None</td></tr>
        {/each}
      </tbody>
    </table>
  {/each}
</div>

<style>
  .box {
    display: flex;
    flex-direction: column;
    gap: 0.8rem;
  }
  .chip {
    display: inline-block;
    width: 0.7rem;
    height: 0.7rem;
    margin-right: 0.35rem;
    border-radius: 2px;
    vertical-align: -0.05rem;
  }
  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem;
  }
  .players td:first-child {
    max-width: 12rem;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
