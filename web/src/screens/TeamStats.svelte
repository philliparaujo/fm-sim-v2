<script lang="ts">
  // Every team's regular season, yours marked: the unit scores with the
  // points, whole games' averages for and against (points, yards, first
  // downs), then the numbers on offense, on defense (allowed), special
  // teams, and the situations (3rd and 4th downs, 2-point tries, the red
  // zone) for and against, with the league's average on top. Any column sorts; click a unit score for what
  // it's made of.
  import Ovr from "../components/Ovr.svelte";
  import TeamTag from "../components/TeamTag.svelte";
  import UnitDetail from "../components/UnitDetail.svelte";
  import { keep } from "../lib/keep.svelte";
  import { after, parse, record, type Session } from "../lib/league";
  import { fmt } from "../lib/statcols";
  import { leagueTotals, netPassing, perGame, total, turnovers as lost, type Side, type Totals } from "../lib/totals";
  import { ABOUT_SCORES, readUnits, type Unit } from "../lib/units";

  let { session, rev }: { session: Session; rev: number } = $props();

  const ui = keep("teams", () => ({ view: "summary", sort: { key: "Overall", desc: true } }));
  const sort = $derived(ui.sort);
  /** In a column's `get`: the league as one average team. */
  const LEAGUE = -1;
  type Col = {
    key: string;
    label: string;
    /** NaN with nothing to divide by. */
    get: (t: number) => number;
    digits?: number;
    title?: string;
    pct?: boolean;
    /** Less is better. */
    low?: boolean;
    signed?: boolean;
    show?: (x: number) => string;
    /** The count behind a rate, in its tooltip. */
    note?: (t: number) => string;
    unit?: Unit;
  };

  const totals = $derived(after(rev, () => parse<Totals[]>(session.league.teamTotals())));
  const league = $derived(leagueTotals(totals));
  const units = $derived(after(rev, () => readUnits(session)));

  const of = (t: number): Totals => (t === LEAGUE ? league : (totals[t] ?? { games: 0, for: {}, against: {} }));
  const tv = (t: number, side: Side, k: string) => total(of(t), side, k);
  const games = (t: number) => of(t).games || NaN;
  /** A count, for the league a team's average. */
  const sum = (t: number, x: number) => (t === LEAGUE ? x / totals.length : x);
  const net = (t: number, side: Side) => netPassing(of(t), side);
  const yards = (t: number, side: Side) => net(t, side) + tv(t, side, "rush_yards");
  const turnovers = (t: number, side: Side) => lost(of(t), side);
  const points = (t: number, side: Side) => tv(t, side, "points");
  const other = (side: Side): Side => (side === "for" ? "against" : "for");

  const unitCol = (unit: Unit, label: string): Col => ({
    key: unit,
    label,
    unit,
    get: (t) => units.find((u) => u.unit === unit)?.scores[t] ?? 50,
    title: `Unit score. ${ABOUT_SCORES}`,
  });
  /** A rate, with "12/20" in its tooltip. */
  const ratio = (key: string, label: string, side: Side, got: string, of: string, low: boolean, title: string): Col => ({
    key: `${key}-${side}`,
    label,
    title,
    pct: true,
    digits: 1,
    low,
    get: (t) => (100 * tv(t, side, got)) / (tv(t, side, of) || NaN),
    note: (t) => `${tv(t, side, got)}/${tv(t, side, of)}`,
  });
  const average = (key: string, label: string, side: Side, sum: string, of: string, low: boolean, title: string): Col => ({
    key: `${key}-${side}`,
    label,
    title,
    digits: 1,
    low,
    get: (t) => tv(t, side, sum) / (tv(t, side, of) || NaN),
  });

  /** The same columns for the offense, and for what the defense allowed. */
  const play = (side: Side): Col[] => {
    const low = side === "against";
    const what = low ? "allowed" : "";
    return [
      { key: "ppg", label: "Pts/G", get: (t) => points(t, side) / games(t), digits: 1, low, title: `Points ${what} a game` },
      { key: "ypg", label: "Yds/G", get: (t) => yards(t, side) / games(t), digits: 1, low, title: `Yards ${what} a game` },
      { key: "fd", label: "1st/G", get: (t) => tv(t, side, "first_downs") / games(t), digits: 1, low, title: `First downs ${what} a game` },
      { key: "ypp", label: "Yds/Play", get: (t) => yards(t, side) / (tv(t, side, "plays") || NaN), digits: 2, low },
      { key: "pass", label: "Pass/G", get: (t) => net(t, side) / games(t), digits: 1, low, title: `Passing yards ${what} a game, net of sacks` },
      { key: "ptd", label: "Pass TD", get: (t) => sum(t, tv(t, side, "pass_tds")), low },
      { key: "int", label: "INT", get: (t) => sum(t, tv(t, side, "interceptions")), low: !low, title: low ? "Interceptions made" : "Interceptions thrown" },
      { key: "sacks", label: low ? "Sacks" : "Sacked", get: (t) => sum(t, tv(t, side, "sacks")), low: !low },
      { key: "rush", label: "Rush/G", get: (t) => tv(t, side, "rush_yards") / games(t), digits: 1, low, title: `Rushing yards ${what} a game` },
      { key: "ypc", label: "Yds/Carry", get: (t) => tv(t, side, "rush_yards") / (tv(t, side, "rushes") || NaN), digits: 1, low },
      { key: "rtd", label: "Rush TD", get: (t) => sum(t, tv(t, side, "rush_tds")), low },
      { key: "fl", label: "Fum lost", get: (t) => sum(t, tv(t, side, "fumbles_lost")), low: !low, title: low ? "Fumbles recovered" : "Fumbles lost" },
    ];
  };
  const kicks = (t: number, side: Side) => tv(t, side, "fg_attempts") + tv(t, side, "xp_attempts") + tv(t, side, "punts");
  const blocks = (t: number, side: Side) => tv(t, side, "fg_blocked") + tv(t, side, "xp_blocked") + tv(t, side, "punts_blocked");
  const count = (key: string, label: string, side: Side, n: (t: number) => number, of: (t: number) => number, low: boolean, title: string, note = (t: number) => `${n(t)}`): Col => ({
    key: `${key}-${side}`,
    label,
    title,
    pct: true,
    digits: 1,
    low,
    get: (t) => (100 * n(t)) / (of(t) || NaN),
    note,
  });
  const dropped = (side: Side, label: string, low: boolean, title: string) =>
    count("fumble", label, side, (t) => tv(t, side, "return_fumbles"), (t) => tv(t, side, "return_tries"), low, title, (t) => `${tv(t, side, "return_fumbles")}, ${tv(t, side, "return_fumbles_lost")} lost`);
  const situations = (side: Side): Col[] => {
    const low = side === "against";
    const what = low ? "allowed" : "";
    const word = low ? "Opp " : "";
    return [
      ratio("third", `${word}3rd down`, side, "third_conversions", "third_downs", low, `3rd downs converted ${what}`),
      ratio("fourth", `${word}4th down`, side, "fourth_conversions", "fourth_downs", low, `4th downs converted ${what}, when gone for`),
      ratio("two", `${word}2-pt`, side, "two_point_made", "two_point_attempts", low, `2-point tries converted ${what}`),
      ratio("rz", `${word}Red zone TD`, side, "red_zone_tds", "red_zone_trips", low, `Drives inside the 20 that ended in a touchdown ${what}`),
    ];
  };
  /** Whole games, its own and its opponents'. */
  const whole = (side: Side): Col[] =>
    perGame(side).map((s) => ({ ...s, key: `${s.key}-${side}`, label: `${side === "against" && s.key !== "tog" ? "Opp " : ""}${SHORT[s.key] ?? s.label}`, digits: s.digits ?? 1, get: (t: number) => s.get(of(t)) }));
  const SHORT: Record<string, string> = { ppg: "Pts", ypg: "Yards", fdg: "1st downs", pypg: "Pass yds", rypg: "Rush yds", ypp: "Yds/play", third: "3rd down", top: "Poss" };
  const diff = (key: string, label: string, get: (t: number, side: Side) => number, title: string, by: (t: number) => number = () => 1, digits = 0): Col => ({
    key,
    label,
    title,
    digits,
    signed: true,
    get: (t) => (get(t, "for") - get(t, "against")) / by(t),
  });

  const VIEWS: [string, string, Col[]][] = [
    [
      "summary",
      "Summary",
      [
        { key: "ovr", label: "OVR", get: (t) => (t === LEAGUE ? session.teams.reduce((a, x) => a + x.ovr.overall, 0) / session.teams.length : session.teams[t].ovr.overall) },
        diff("pdiff", "Pts +/−", points, "Points scored minus allowed, a game", games, 1),
        unitCol("Overall", "Overall"),
        unitCol("Offense", "Offense"),
        unitCol("PassOffense", "Pass off"),
        unitCol("RushOffense", "Rush off"),
        unitCol("Defense", "Defense"),
        unitCol("PassDefense", "Pass def"),
        unitCol("RushDefense", "Rush def"),
        unitCol("SpecialTeams", "Special"),
        diff("todiff", "TO +/−", (t, side) => turnovers(t, other(side)), "Takeaways minus giveaways"),
      ],
    ],
    ["games", "Per game", [...whole("for").filter((c) => c.key !== "plays-for"), ...whole("against").filter((c) => !["plays-against", "top-against"].includes(c.key))]],
    ["offense", "Offense", play("for")],
    ["defense", "Defense", play("against")],
    [
      "special",
      "Special teams",
      [
        ratio("fg", "FG %", "for", "fg_made", "fg_attempts", false, "Field goals made"),
        average("pavg", "Punt avg", "for", "punt_yards", "punts", false, "Yards a punt"),
        average("pnet", "Punt net", "for", "punt_net", "punts", false, "Yards a punt, less the return (a touchback costs 20)"),
        average("kr", "KR avg", "for", "kick_return_yards", "kick_returns", false, "Yards a kickoff return"),
        average("pr", "PR avg", "for", "punt_return_yards", "punt_returns", false, "Yards a punt return"),
        average("kr", "Opp KR", "against", "kick_return_yards", "kick_returns", true, "Yards a kickoff return allowed"),
        average("pr", "Opp PR", "against", "punt_return_yards", "punt_returns", true, "Yards a punt return allowed"),
        count("blocked", "Kicks blocked", "against", (t) => blocks(t, "against"), (t) => kicks(t, "against"), false, "Its opponents' field goals, extra points and punts it blocked"),
        dropped("for", "Ret fum", true, "Its kickoff and punt returns fumbled or muffed"),
      ],
    ],
    ["situations", "Situational", [...situations("for"), ...situations("against")]],
  ];
  const cols = $derived((VIEWS.find(([k]) => k === ui.view) ?? VIEWS[0])[2]);

  function view(key: string) {
    if (key === ui.view) return;
    ui.view = key;
    const first = (VIEWS.find(([k]) => k === key) ?? VIEWS[0])[2][0];
    ui.sort = key === "summary" ? { key: "Overall", desc: true } : { key: first.key, desc: !first.low };
  }
  function sortBy(c: Col) {
    ui.sort = sort.key === c.key ? { key: c.key, desc: !sort.desc } : { key: c.key, desc: !c.low };
  }
  const rows = $derived.by(() => {
    void totals;
    const c = cols.find((x) => x.key === sort.key) ?? cols[0];
    // Teams without the number go last.
    const v = (t: number) => (Number.isNaN(c.get(t)) ? -Infinity : sort.desc ? c.get(t) : -c.get(t));
    return session.teams.map((t) => t.id).sort((a, b) => v(b) - v(a) || a - b);
  });
  /** Each column's league ranks, 1 the best (null without the number). */
  const ranks = $derived(
    new Map(
      cols.map((c) => {
        void totals;
        const all = session.teams.map((t) => (c.low ? -1 : 1) * c.get(t.id));
        return [c.key, all.map((x) => (Number.isNaN(x) ? null : 1 + all.filter((y) => y > x + 1e-9).length))];
      }),
    ),
  );
  /** A top rank worth coloring: not one half the league shares (every extra point made). */
  const top = (key: string, r: number | null) => r !== null && r <= 3 && (ranks.get(key) ?? []).filter((x) => x === r).length <= 3;
  const last = $derived(session.teams.length - 3);
  const show = (c: Col, x: number) => (Number.isNaN(x) ? "" : c.show ? c.show(x) : `${c.signed && x > 0 ? "+" : ""}${fmt(x, c.digits)}${c.pct ? "%" : ""}`);

  let open = $state<{ unit: Unit; team: number } | null>(null);
</script>

<div class="page table">
  <div class="bar">
    <span class="seg">
      {#each VIEWS as [key, label] (key)}<button class:active={ui.view === key} onclick={() => view(key)}>{label}</button>{/each}
    </span>
  </div>
  <div class="wrap felt-panel">
    <table class="stats">
      <thead>
        <tr>
          <th class="rank"></th>
          <th class="left">Team</th>
          <th class="left">W-L</th>
          {#each cols as c (c.key)}
            <th title={c.title} aria-sort={sort.key === c.key ? (sort.desc ? "descending" : "ascending") : undefined}>
              <button class="sort" onclick={() => sortBy(c)}>{c.label}{sort.key === c.key ? (sort.desc ? " ▼" : " ▲") : ""}</button>
            </th>
          {/each}
        </tr>
      </thead>
      <tbody>
        {#if totals.some((t) => t.games)}
          <tr class="league">
            <td></td>
            <td class="left" colspan="2">League average</td>
            {#each cols as c (c.key)}<td>{c.signed ? "" : c.unit ? "50" : show(c, c.get(LEAGUE))}</td>{/each}
          </tr>
        {/if}
        {#each rows as id, k (id)}
          <tr class:me={id === session.human}>
            <td class="rank muted">{k + 1}</td>
            <td class="left"><TeamTag team={session.teams[id]} name /></td>
            <td class="left">{record(session.teams[id].record)}</td>
            {#each cols as c (c.key)}
              {@const r = ranks.get(c.key)?.[id] ?? null}
              {@const x = c.get(id)}
              <td class:top={top(c.key, r)} class:bottom={r !== null && r > last} class:zero={x === 0} title={r === null ? undefined : `${c.label}: ${r} of ${session.teams.length}${c.note ? ` (${c.note(id)})` : ""}`}>
                {#if c.key === "ovr"}
                  <Ovr ovr={x} size="0.8rem" />
                {:else if c.unit}
                  <button class="link" onclick={() => (open = { unit: c.unit as Unit, team: id })}>{fmt(x)}</button>
                {:else}
                  {show(c, x)}
                {/if}
              </td>
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
</div>

{#if open}
  <UnitDetail {session} {units} unit={open.unit} team={open.team} onunit={(unit) => open && (open = { ...open, unit })} onclose={() => (open = null)} />
{/if}

<style>
  .page {
    min-height: 100%;
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem 1rem;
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
  .left {
    text-align: left !important;
  }
  tr.me td {
    background: rgba(232, 197, 71, 0.12);
    font-weight: 700;
  }
  tr.league td {
    color: var(--gold);
    border-bottom: 1px solid var(--line);
  }
  .top {
    color: #7fe0a0;
  }
  .bottom {
    color: #f08a7a;
  }
  .zero {
    color: var(--muted);
  }
  .rank {
    width: 1.6rem;
    text-align: right !important;
  }
</style>
