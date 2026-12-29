<script lang="ts">
  // The analytics page. On top, the team's record and its unit scores over
  // the whole
  // regular season (`lib/units`), whatever the filters. Then what the snaps
  // of the season say (`lib/analytics`). One row of filters (the team, its offense or defense, down,
  // man or zone, pass rush) scopes everything under it: the advanced numbers
  // with the league's average and the team's rank, the plays called and what
  // they gained (or the same by type of play, man or zone, passer, runner or
  // receiver), the play picked
  // from that table drawn up with how it has done, and charts of where the
  // throws and runs went. It opens on the few numbers that say the most;
  // "Every number" adds the rest.
  import PlayDiagram from "../components/PlayDiagram.svelte";
  import PlayerDetail from "../components/PlayerDetail.svelte";
  import TeamPicker from "../components/TeamPicker.svelte";
  import TeamTag from "../components/TeamTag.svelte";
  import { commonest, conceptInfo, conceptKey, groupBy, inMan, playbook, playType, readSnaps, tally, type RunInfo, type Snap, type Tally } from "../lib/analytics";
  import UnitDetail from "../components/UnitDetail.svelte";
  import UnitTiles from "../components/UnitTiles.svelte";
  import { after, record, type Session } from "../lib/league";
  import { readUnits, type Unit } from "../lib/units";

  let { session, rev }: { session: Session; rev: number } = $props();

  const PASS = "#3987e5";
  const RUN = "#d95926";
  const book = playbook();
  /** Every number, column and chart rather than the main ones: remembered. */
  let full = $state(localStorage.getItem("fm-sim-analytics") === "all");
  function setFull(on: boolean) {
    full = on;
    localStorage.setItem("fm-sim-analytics", on ? "all" : "main");
  }
  /** What shows without it. */
  const MAIN: (keyof Tally | "share")[] = [
    ...(["completion", "perDropback", "passSuccess", "passExplosive", "interception", "sack", "pressure"] as const),
    ...(["perCarry", "beforeContact", "afterContact", "runSuccess", "stuffed", "runExplosive", "runFumble"] as const),
  ];
  const MAIN_COLS: (keyof Tally | "share")[] = ["plays", "share", "average", "success", "explosive", "completion", "perAttempt", "interception", "sack", "stuffed"];

  // ---- Filters ----
  // svelte-ignore state_referenced_locally
  let team = $state(session.human);
  let side = $state<"offense" | "defense">("offense");
  let when = $state("");
  let coverage = $state<"" | "man" | "zone">("");
  let rush = $state<"" | "few" | "blitz">("");
  let playoffs = $state(false);

  const SITUATIONS: [string, string, (s: Snap) => boolean][] = [
    ["", "Every down", () => true],
    ["1", "1st down", (s) => s.down === 1],
    ["2", "2nd down", (s) => s.down === 2],
    ["34", "3rd and 4th down", (s) => s.down >= 3],
    ["long", "3rd and 7 or more", (s) => s.down >= 3 && s.distance >= 7],
    ["short", "2 or fewer to go", (s) => s.distance <= 2],
    ["red", "Red zone", (s) => s.yard >= 80],
    ["own", "Backed up (own 10)", (s) => s.yard <= 10],
  ];

  const all = $derived(after(rev, () => readSnaps(session.league)));
  /** Everyone's snaps that pass the filters but the team's. */
  const pool = $derived.by(() => {
    const fits = SITUATIONS.find(([k]) => k === when)?.[2] ?? (() => true);
    return all.filter(
      (s) => !!s.playoff === playoffs && (!coverage || inMan(s) === (coverage === "man")) &&
        // (0 rushers: a run in a game from before they were counted on runs.)
        (!rush || (s.rushers > 0 && s.rushers >= 5 === (rush === "blitz"))) &&
        fits(s),
    );
  });
  const mine = $derived(team < 0 ? pool : pool.filter((s) => s[side] === team));

  // ---- Unit scores ----
  const units = $derived(after(rev, () => readUnits(session)));
  let unit = $state<Unit | null>(null);

  // ---- The advanced numbers ----
  type Stat = {
    key: keyof Tally;
    label: string;
    title: string;
    digits?: number;
    pct?: boolean;
    /** For the offense: 1 if more is better, −1 if less is, 0 neither. */
    good: number;
  };
  const PASS_STATS: Stat[] = [
    { key: "completion", label: "Completion %", title: "Completions per attempt", pct: true, good: 1 },
    { key: "perAttempt", label: "Yards per attempt", title: "Before sacks", digits: 2, good: 1 },
    { key: "perDropback", label: "Net yards per dropback", title: "Sacks and scrambles counted", digits: 2, good: 1 },
    { key: "passSuccess", label: "Success %", title: "Dropbacks gaining enough: 40% of the yards to go on 1st down, 60% on 2nd, all on 3rd and 4th", pct: true, good: 1 },
    { key: "passExplosive", label: "20+ yard %", title: "Dropbacks gaining 20 or more", pct: true, good: 1 },
    { key: "passTouchdown", label: "Touchdown %", title: "Per attempt", pct: true, good: 1 },
    { key: "interception", label: "Interception %", title: "Per attempt", pct: true, good: -1 },
    { key: "sack", label: "Sack %", title: "Per dropback", pct: true, good: -1 },
    { key: "pressure", label: "Pressure %", title: "Dropbacks with a rusher in the passer's face", pct: true, good: -1 },
    { key: "time", label: "Time to throw", title: "Seconds from the snap to the throw", digits: 2, good: 0 },
    { key: "depth", label: "Depth of target", title: "How far past the line throws are aimed (aDOT)", digits: 1, good: 0 },
    { key: "airYards", label: "Air yards per catch", title: "Yards past the line where it's caught", digits: 1, good: 0 },
    { key: "afterCatch", label: "YAC per catch", title: "Yards after the catch", digits: 1, good: 1 },
    { key: "scramble", label: "Scramble %", title: "Dropbacks the passer ran with himself", pct: true, good: 0 },
    { key: "perScramble", label: "Yards per scramble", title: "Yards when the passer ran with it", digits: 1, good: 1 },
    { key: "blitz", label: "Blitzed %", title: "Dropbacks with five or more rushing", pct: true, good: 0 },
    { key: "perBlitz", label: "Net yards vs blitz", title: "Net yards per dropback with five or more rushing", digits: 2, good: 1 },
    { key: "doubled", label: "Best rusher doubled %", title: "Dropbacks with two blocking the defense's best pass rusher", pct: true, good: 0 },
    { key: "completionMan", label: "Completion % vs man", title: "Against Cover 0, Cover 1 and Cover 2 Man", pct: true, good: 1 },
    { key: "completionZone", label: "Completion % vs zone", title: "Against every other coverage", pct: true, good: 1 },
    { key: "throwaway", label: "Throwaway %", title: "Dropbacks thrown away", pct: true, good: 0 },
  ];
  const RUN_STATS: Stat[] = [
    { key: "perCarry", label: "Yards per carry", title: "Called runs; scrambles are with the passing", digits: 2, good: 1 },
    { key: "runMedian", label: "Median run", title: "Half the runs gain more", digits: 1, good: 1 },
    { key: "beforeContact", label: "Before contact", title: "Yards a carry before a defender touches him (YBC)", digits: 2, good: 1 },
    { key: "afterContact", label: "After contact", title: "Yards a carry after first contact", digits: 2, good: 1 },
    { key: "perInside", label: "Yards per inside run", title: "Handoffs between the tackles", digits: 2, good: 1 },
    { key: "perOutside", label: "Yards per outside run", title: "Handoffs off tackle or wider, jets not counted", digits: 2, good: 1 },
    { key: "perJet", label: "Yards per jet run", title: "Handoffs to a receiver in motion", digits: 2, good: 1 },
    { key: "quarterbackRuns", label: "QB runs a game", title: "Called runs the quarterback carried: designed runs, option keeps and sneaks (scrambles are with the passing)", digits: 1, good: 0 },
    { key: "runSuccess", label: "Success %", title: "Runs gaining enough: 40% of the yards to go on 1st down, 60% on 2nd, all on 3rd and 4th", pct: true, good: 1 },
    { key: "stuffed", label: "Stuffed %", title: "Runs for no gain or a loss", pct: true, good: -1 },
    { key: "runExplosive", label: "10+ yard %", title: "Runs of 10 or more", pct: true, good: 1 },
    { key: "runTouchdown", label: "Touchdown %", title: "Per carry", pct: true, good: 1 },
    { key: "runFumble", label: "Fumble lost %", title: "Per carry", pct: true, good: -1 },
  ];
  const league = $derived(tally(pool));
  const total = $derived(team < 0 ? league : tally(mine));
  const each = $derived.by(() => {
    if (team < 0) return [];
    return [...groupBy(pool, (s) => s[side])].map(([id, list]) => ({ id, t: tally(list) }));
  });
  /** The team's rank at a stat, best first (most first where neither is better). */
  function rank(s: Stat): number | null {
    const v = total[s.key];
    if (v === null) return null;
    const up = (s.good || 1) * (side === "defense" && s.good ? -1 : 1);
    return 1 + each.filter(({ t }) => t[s.key] !== null && up * (t[s.key] as number) > up * v).length;
  }
  const show = (v: number | null, s: { digits?: number; pct?: boolean }) => {
    if (v === null) return "–";
    const text = v.toFixed(s.digits ?? (s.pct ? 1 : 0));
    return (Number(text) === 0 ? text.replace("-", "") : text) + (s.pct ? "%" : "");
  };

  // ---- The table ----
  let by = $state<"plays" | "types" | "coverages" | "passers" | "runners" | "receivers">("plays");
  let atLeast = $state(5);
  let sort = $state<{ key: string; desc: boolean }>({ key: "plays", desc: true });
  type Row = { key: string; name: string; note: string; team: number; t: Tally; share: number };
  type Col = { key: keyof Tally | "share"; label: string; title: string; digits?: number; pct?: boolean };
  const C: Record<string, Col> = {
    calls: { key: "plays", label: "Calls", title: "Times it was run" },
    share: { key: "share", label: "Share", title: "Share of the snaps the filters pick", pct: true },
    avg: { key: "average", label: "Avg", title: "Yards a play, sacks counted", digits: 1 },
    med: { key: "median", label: "Med", title: "Median yards: half the plays gain more", digits: 1 },
    suc: { key: "success", label: "Success", title: "Plays gaining enough: 40% of the yards to go on 1st down, 60% on 2nd, all on 3rd and 4th", pct: true },
    exp: { key: "explosive", label: "Big", title: "Passes of 20 yards or more, runs of 10 or more", pct: true },
    td: { key: "touchdown", label: "TD", title: "Plays that scored", pct: true },
    to: { key: "turnover", label: "TO", title: "Interceptions and fumbles lost", pct: true },
    cmp: { key: "completion", label: "Cmp", title: "Completion percentage", pct: true },
    ypa: { key: "perAttempt", label: "Y/A", title: "Yards per attempt", digits: 1 },
    int: { key: "interception", label: "INT", title: "Interceptions per attempt", pct: true },
    sack: { key: "sack", label: "Sack", title: "Sacks per dropback", pct: true },
    prs: { key: "pressure", label: "Prs", title: "Dropbacks under pressure", pct: true },
    ttt: { key: "time", label: "TTT", title: "Time to throw, in seconds", digits: 2 },
    adot: { key: "depth", label: "aDOT", title: "Average depth of target", digits: 1 },
    yac: { key: "afterCatch", label: "YAC", title: "Yards after the catch, a catch", digits: 1 },
    net: { key: "perDropback", label: "Net", title: "Yards per dropback, sacks and scrambles counted", digits: 1 },
    ypc: { key: "perCarry", label: "YPC", title: "Yards a carry", digits: 1 },
    scr: { key: "scramble", label: "Scr", title: "Dropbacks he ran with himself", pct: true },
    blz: { key: "blitz", label: "Blitz", title: "Dropbacks with five or more rushing", pct: true },
    ybc: { key: "beforeContact", label: "YBC", title: "Yards before contact, a run", digits: 1 },
    aco: { key: "afterContact", label: "YACO", title: "Yards after contact, a run", digits: 1 },
    stf: { key: "stuffed", label: "Stuff", title: "Runs for no gain or a loss", pct: true },
  };
  const every = $derived.by((): Col[] => {
    if (by === "passers") return [{ ...C.calls, label: "Drop", title: "Dropbacks" }, C.cmp, C.ypa, C.suc, C.exp, C.int, C.sack, C.prs, C.blz, C.ttt, C.adot, C.yac, C.scr];
    if (by === "runners") return [{ ...C.calls, label: "Att", title: "Carries" }, { ...C.share, title: "Share of his team's carries" }, C.avg, C.med, C.suc, C.exp, C.stf, C.ybc, C.aco, C.td, C.to];
    if (by === "receivers") return [{ ...C.calls, label: "Tgt", title: "Targets" }, { ...C.share, title: "Share of his team's targets" }, C.cmp, C.ypa, C.suc, C.exp, C.adot, C.yac, C.td, C.int];
    const passing = [C.cmp, C.sack, C.ttt, C.adot, C.yac];
    const running = [C.stf, C.ybc, C.aco];
    if (by === "coverages") {
      return [C.calls, C.share, C.suc, C.exp, C.td, C.to, C.net, C.cmp, C.ypa, C.int, C.sack, C.prs, C.blz, C.ypc, C.stf, C.ybc];
    }
    return [C.calls, C.share, C.avg, C.med, C.suc, C.exp, C.td, C.to, ...passing, ...running];
  });
  const cols = $derived(every.filter((c) => full || MAIN_COLS.includes(c.key)));
  const groups = $derived.by((): Row[] => {
    if (by === "plays") {
      return [...groupBy(mine, conceptKey)].map(([key, list]) => {
        const c = conceptInfo(key);
        return { key, name: c.name, note: c.name.startsWith(c.family) ? "" : c.family, team: -1, t: tally(list), share: (100 * list.length) / mine.length };
      });
    }
    if (by === "types") {
      return [...groupBy(mine, playType)].map(([name, list]) => ({ key: (list[0].pass ? "p" : "r") + name, name, note: "", team: -1, t: tally(list), share: (100 * list.length) / mine.length }));
    }
    if (by === "coverages") {
      return [...groupBy(mine, inMan)].map(([man, list]) => ({
        key: String(man),
        name: man ? "Man" : "Zone",
        note: "",
        team: -1,
        t: tally(list),
        share: (100 * list.length) / mine.length,
      }));
    }
    const list = by === "passers" ? mine.filter((s) => s.pass) : by === "runners" ? mine.filter((s) => !s.pass) : mine.filter((s) => s.thrown);
    // A runner's or receiver's share is of what his own offense did.
    const chances = groupBy(
      pool.filter((s) => (by === "runners" ? !s.pass : s.thrown)),
      (s) => s.offense,
    );
    const share = (g: Snap[]) => {
      const offenses = new Set(g.map((s) => s.offense));
      return (100 * g.length) / [...offenses].reduce((a, o) => a + (chances.get(o)?.length ?? 0), 0);
    };
    return [...groupBy(list, (s) => (by === "passers" ? s.passer : s.player))].map(([id, g]) => {
      const n = session.names[String(id)];
      return { key: String(id), name: session.name(id), note: n?.[2] ?? "", team: n?.[3] ?? -1, t: tally(g), share: by === "passers" ? 0 : share(g) };
    });
  });
  const rows = $derived.by(() => {
    const value = (r: Row) => (sort.key === "share" ? r.share : (r.t[sort.key as keyof Tally] ?? null));
    const list = groups.filter((r) => r.t.plays >= atLeast);
    if (sort.key === "name") return [...list].sort((a, b) => (sort.desc ? -1 : 1) * a.name.localeCompare(b.name));
    // Rows without the number go last either way.
    return [...list].sort((a, b) => {
      const [x, y] = [value(a), value(b)];
      if (x === null || y === null) return x === y ? 0 : x === null ? 1 : -1;
      return sort.desc ? y - x : x - y;
    });
  });
  function sortBy(key: string) {
    sort = sort.key === key ? { key, desc: !sort.desc } : { key, desc: key !== "name" };
  }
  const arrow = (key: string) => (sort.key === key ? (sort.desc ? " ▼" : " ▲") : "");

  // ---- The play picked ----
  let picked = $state<string | null>(null);
  let detail = $state<number | null>(null);
  /** The one picked, or the most called while it has no snaps under the filters. */
  const shown = $derived.by(() => {
    const plays = groupBy(mine, conceptKey);
    if (picked !== null && plays.has(picked)) return { key: picked, list: plays.get(picked)! };
    const [key, list] = [...plays].reduce((a, b) => (b[1].length > a[1].length ? b : a), ["", [] as Snap[]] as [string, Snap[]]);
    return key ? { key, list } : null;
  });
  const splits = $derived.by((): [string, [string, Snap[]][]][] => {
    if (!shown) return [];
    const cut = (get: (s: Snap) => number, name: (k: number) => string): [string, Snap[]][] =>
      [...groupBy(shown.list, get)].sort((a, b) => b[1].length - a[1].length).map(([k, l]) => [name(k), l]);
    return [
      ["Against", cut((s) => Number(inMan(s)), (k) => (k ? "Man" : "Zone"))],
      ["Down", cut((s) => s.down, (k) => ["", "1st", "2nd", "3rd", "4th"][k]).sort((a, b) => a[0].localeCompare(b[0]))],
      ["From", cut((s) => s.formation, (k) => book.formations[k]).slice(0, 6)],
    ];
  });

  // ---- Charts ----
  let tip = $state<{ x: number; y: number; text: string } | null>(null);
  function hover(e: PointerEvent | FocusEvent, text: string) {
    const r = (e.currentTarget as Element).getBoundingClientRect();
    tip = { x: Math.min(innerWidth - 130, Math.max(130, r.left + r.width / 2)), y: r.top, text };
  }
  const leave = () => (tip = null);

  /** Yards gained in bins: a loss, 0–4, then fives up to 30 and beyond. */
  const BINS: [string, number, number][] = [
    ["Loss", -99, -0.5],
    ["0", -0.5, 0.5],
    ["1–3", 0.5, 3.5],
    ["4–6", 3.5, 6.5],
    ["7–9", 6.5, 9.5],
    ["10–14", 9.5, 14.5],
    ["15–19", 14.5, 19.5],
    ["20–29", 19.5, 29.5],
    ["30+", 29.5, 999],
  ];
  const spread = (list: Snap[]) => BINS.map(([label, lo, hi]) => ({ label, n: list.filter((s) => s.yards >= lo && s.yards < hi).length }));

  const throws = $derived(mine.filter((s) => s.thrown));
  const runs = $derived(mine.filter((s) => !s.pass));
  /** More dots than this and the zones alone are shown. */
  const DOTS = 900;
  const SIDES: [string, number, number][] = [
    ["Left", -60, -8],
    ["Middle", -8, 8],
    ["Right", 8, 60],
  ];
  const DEPTHS: [string, number, number][] = [
    ["20+ yards", 20, 99],
    ["10–19", 10, 20],
    ["0–9", 0, 10],
    ["Behind the line", -30, 0],
  ];
  const zones = $derived(
    DEPTHS.map(([depth, lo, hi]) => ({
      depth,
      cells: SIDES.map(([name, l, r]) => ({ name, t: tally(throws.filter((s) => s.before >= lo && s.before < hi && s.lateral >= l && s.lateral < r)) })),
    })),
  );
  // The pass chart, in yards: across −27…27, down from 45 to −8.
  const px = (s: Snap) => Math.max(-26, Math.min(26, s.lateral));
  const py = (s: Snap) => -Math.max(-7, Math.min(44, s.before));
  const outcome = (s: Snap) => (s.complete ? "Caught" : s.interception ? "Intercepted" : "Incomplete");
  const ord = (n: number) => ["", "1st", "2nd", "3rd", "4th"][n];

  const GAPS = ["D", "C", "B", "A"] as const;
  const GAP_NAMES = { A: "Between center and guard", B: "Between guard and tackle", C: "Off tackle", D: "Outside the end" };
  const gapRuns = $derived.by(() => {
    const at = (gap: string, right: boolean) => runs.filter((s) => !!s.right === right && (book.runs[s.concept] as RunInfo).gap === gap);
    return [...GAPS.map((g) => ({ gap: g, right: false })), ...[...GAPS].reverse().map((g) => ({ gap: g, right: true }))].map((x) => ({ ...x, t: tally(at(x.gap, x.right)) }));
  });
  const gapTop = $derived(Math.max(6, ...gapRuns.map((g) => g.t.perCarry ?? 0)));
</script>

{#snippet bars(list: Snap[], color: string, what: string)}
  {@const b = spread(list)}
  {@const most = Math.max(1, ...b.map((x) => x.n))}
  <div class="bars" role="img" aria-label="{what} by yards gained">
    {#each b as x (x.label)}
      {@const share = (100 * x.n) / Math.max(1, list.length)}
      <div class="col" role="presentation" onpointerenter={(e) => hover(e, `${x.label === "Loss" ? "Lost yards" : `${x.label} yards`}: ${x.n} (${share.toFixed(0)}%)`)} onpointerleave={leave}>
        <span class="val">{share >= 0.5 ? `${share.toFixed(0)}%` : ""}</span>
        <i style:height="{(100 * x.n) / most}%" style:background={color}></i>
        <span class="lab">{x.label}</span>
      </div>
    {/each}
  </div>
{/snippet}

{#snippet numbers(title: string, stats: Stat[])}
  <section class="felt-panel">
    <h3 class="bc">{title}</h3>
    <table class="stats">
      <thead>
        <tr>
          <th class="left"></th>
          <th>{team < 0 ? "League" : session.teams[team].abbr}</th>
          {#if team >= 0}<th>League</th><th title="1 is best (or most, for the numbers that aren't good or bad)">Rank</th>{/if}
        </tr>
      </thead>
      <tbody>
        {#each stats.filter((s) => full || MAIN.includes(s.key)) as s (s.key)}
          {@const r = team < 0 ? null : rank(s)}
          <tr title={s.title}>
            <td class="left">{s.label}</td>
            <td><b>{show(total[s.key], s)}</b></td>
            {#if team >= 0}
              <td class="muted">{show(league[s.key], s)}</td>
              <td class:top={s.good && r !== null && r <= 3} class:bottom={s.good && r !== null && r > each.length - 3}>{r ?? "–"}</td>
            {/if}
          </tr>
        {/each}
      </tbody>
    </table>
  </section>
{/snippet}

<div class="table page">
  <div class="bar top">
    <TeamPicker {session} bind:value={team} all="Whole league" />
    {#if team >= 0}<b class="bc rec">{record(session.teams[team].record)}</b>{/if}
    <button class="every" aria-pressed={full} onclick={() => setFull(!full)}>{full ? "Main numbers" : "Every number"}</button>
  </div>
  {#if team >= 0}<UnitTiles {session} {units} {team} onunit={(u) => (unit = u)} />{/if}
  <div class="bar">
    {#if team >= 0}
      <span class="seg">
        <button class:active={side === "offense"} onclick={() => (side = "offense")}>Offense</button>
        <button class:active={side === "defense"} onclick={() => (side = "defense")} title="What offenses did against it">Defense</button>
      </span>
    {/if}
    <select bind:value={when} aria-label="Situation">
      {#each SITUATIONS as [k, label] (k)}<option value={k}>{label}</option>{/each}
    </select>
    <select bind:value={coverage} aria-label="Coverage">
      <option value="">Any coverage</option>
      <option value="man">Man</option>
      <option value="zone">Zone</option>
    </select>
    <select bind:value={rush} aria-label="Pass rush" title="How many the defense sent, on passes and runs. Runs in games played before this was counted are left out">
      <option value="">Any rush</option>
      <option value="few">4 or fewer rushers</option>
      <option value="blitz">Blitz (5 or more)</option>
    </select>
    <label class="small"><input type="checkbox" bind:checked={playoffs} /> Playoffs</label>
  </div>

  {#if mine.length === 0}
    <p class="felt-panel muted">
      {all.length === 0 ? "No plays yet." : "No plays fit those filters."}
    </p>
  {:else}
    <div class="grid two">
      {@render numbers("Passing", PASS_STATS)}
      {@render numbers("Rushing", RUN_STATS)}
    </div>

    <div class="grid main">
      <div class="grid">
        <section class="felt-panel">
          <div class="bar">
            <span class="seg">
              <button class:active={by === "plays"} onclick={() => (by = "plays")}>Plays called</button>
              <button class:active={by === "types"} onclick={() => (by = "types")}>Types of play</button>
              <button class:active={by === "coverages"} onclick={() => (by = "coverages")}>Man and zone</button>
              <button class:active={by === "passers"} onclick={() => (by = "passers")}>Passers</button>
              <button class:active={by === "runners"} onclick={() => (by = "runners")}>Runners</button>
              <button class:active={by === "receivers"} onclick={() => (by = "receivers")}>Receivers</button>
            </span>
            <select bind:value={atLeast} aria-label="At least">
              {#each [1, 5, 20, 50, 100] as n (n)}<option value={n}>{n === 1 ? "All" : `${n} or more`}</option>{/each}
            </select>
          </div>
          <div class="scroll">
            <table class="stats">
              <thead>
                <tr>
                  <th class="left"><button class="sort" onclick={() => sortBy("name")}>{by === "plays" ? "Play" : by === "types" ? "Type" : by === "coverages" ? "Coverage" : "Player"}{arrow("name")}</button></th>
                  {#each cols as c (c.key)}<th title={c.title}><button class="sort" onclick={() => sortBy(c.key)}>{c.label}{arrow(c.key)}</button></th>{/each}
                </tr>
              </thead>
              <tbody>
                {#each rows as r (r.key)}
                  <tr class:me={by === "plays" ? r.key === shown?.key : r.team >= 0 && r.team === session.human && team < 0}>
                    <td class="left">
                      {#if by === "types" || by === "coverages"}
                        <span class="kind">{#if by === "types"}<i class="key" style:background={r.key[0] === "p" ? PASS : RUN}></i>{/if}{r.name} <span class="muted">{r.note}</span></span>
                      {:else}
                        <button class="link" onclick={() => (by === "plays" ? (picked = r.key) : (detail = Number(r.key)))}>
                          {#if by === "plays"}<i class="key" style:background={r.key[0] === "p" ? PASS : RUN}></i>{:else if r.team >= 0}<TeamTag team={session.teams[r.team]} />{/if}
                          {r.name} <span class="muted">{r.note}</span>
                        </button>
                      {/if}
                    </td>
                    {#each cols as c (c.key)}<td>{show(c.key === "share" ? r.share : r.t[c.key], c)}</td>{/each}
                  </tr>
                {:else}
                  <tr><td class="left muted" colspan={cols.length + 1}>Nothing with that many yet.</td></tr>
                {/each}
              </tbody>
            </table>
          </div>
          {#if by === "plays" || by === "types"}<p class="cap"><i class="key" style:background={PASS}></i>Pass <i class="key" style:background={RUN}></i>Run</p>{/if}
        </section>

      <div class="grid charts">
        <section class="felt-panel">
          <h3 class="bc" title="Yards an attempt, and catches of throws. Bluer: more of the throws.">Where the throws went</h3>
          <div class="zones">
            {#each zones as row (row.depth)}
              <span class="depth muted">{row.depth}</span>
              {#each row.cells as z (z.name)}
                <div
                  class="zone"
                  role="presentation"
                  style:background="rgba(57, 135, 229, {0.08 + 0.72 * Math.min(1, z.t.attempts / Math.max(1, throws.length) / 0.3)})"
                  onpointerenter={(e) => hover(e, `${row.depth}, ${z.name.toLowerCase()}: ${z.t.completions} of ${z.t.attempts}, ${Math.round(z.t.yards)} yards, ${show(z.t.touchdown, { pct: true })} TD, ${show(z.t.interception, { pct: true })} INT`)}
                  onpointerleave={leave}
                >
                  <b>{show(z.t.perAttempt, { digits: 1 })}</b>
                  <span>{z.t.completions}/{z.t.attempts}</span>
                </div>
              {/each}
            {/each}
            <span></span>
            {#each SIDES as [name] (name)}<span class="muted side">{name}</span>{/each}
          </div>
        </section>
        {#if full && throws.length <= DOTS}
          <section class="felt-panel">
            <h3 class="bc">Every throw</h3>
            <svg class="throws" viewBox="-27 -45 54 53" role="img" aria-label="Every throw by where it was aimed">
              {#each [0, 10, 20, 30, 40] as d (d)}
                <line x1="-27" x2="27" y1={-d} y2={-d} class:los={d === 0} />
                <text x="-26.5" y={-d - 0.4}>{d === 0 ? "Line" : d}</text>
              {/each}
              {#each throws as s, k (k)}
                <g
                  class={outcome(s)}
                  role="presentation"
                  onpointerenter={(e) =>
                    hover(
                      e,
                      `${conceptInfo(conceptKey(s)).name}: ${session.name(s.passer)} to ${session.name(s.player)}. ${outcome(s)}${s.complete ? ` for ${Math.round(s.yards)}` : ""}${s.touchdown && s.complete ? ", touchdown" : ""}. Week ${s.week + 1}, ${ord(s.down)} and ${s.distance}`,
                    )}
                  onpointerleave={leave}
                >
                  <circle cx={px(s)} cy={py(s)} r="1.1" fill="transparent" stroke="none" />
                  {#if s.complete}<circle cx={px(s)} cy={py(s)} r="0.5" />{:else if s.interception}<path d="M{px(s)} {py(s) - 0.85}l0.8 1.4h-1.6z" />{:else}<path d="M{px(s) - 0.4} {py(s) - 0.4}l0.8 0.8m0 -0.8l-0.8 0.8" />{/if}
                </g>
              {/each}
            </svg>
            <p class="cap legend">
              <svg viewBox="-1 -1 2 2" class="Caught"><circle r="0.7" /></svg>Caught
              <svg viewBox="-1 -1 2 2" class="Incomplete"><path d="M-0.6 -0.6l1.2 1.2m0 -1.2l-1.2 1.2" /></svg>Incomplete
              <svg viewBox="-1 -1 2 2" class="Intercepted"><path d="M0 -0.8l0.8 1.5h-1.6z" /></svg>Intercepted
            </p>
          </section>
        {/if}
        <section class="felt-panel">
          <h3 class="bc" title="Yards a carry by the gap the run was called to (A: beside the center, D: outside the end), and the share of runs that went there.">Where the runs went</h3>
          <div class="bars gaps">
            {#each gapRuns as g (`${g.gap}${g.right}`)}
              <div
                class="col"
                role="presentation"
                onpointerenter={(e) =>
                  hover(e, `${GAP_NAMES[g.gap]}, ${g.right ? "right" : "left"}: ${g.t.runs} runs, ${show(g.t.perCarry, { digits: 1 })} a carry, ${show(g.t.beforeContact, { digits: 1 })} before contact, ${show(g.t.runSuccess, { pct: true, digits: 0 })} successful`)}
                onpointerleave={leave}
              >
                <span class="val">{show(g.t.perCarry, { digits: 1 })}</span>
                <i style:height="{(100 * Math.max(0, g.t.perCarry ?? 0)) / gapTop}%" style:background={RUN}></i>
                <span class="lab">{g.gap}<br /><span class="muted">{((100 * g.t.runs) / Math.max(1, runs.length)).toFixed(0)}%</span></span>
              </div>
            {/each}
          </div>
          <div class="ends muted"><span>← Left</span><span>Center</span><span>Right →</span></div>
        </section>
      </div>
      </div>

      {#if shown}
        {@const c = conceptInfo(shown.key)}
        <section class="felt-panel">
          <h3 class="bc">{c.name} <span class="muted">{c.family}, {shown.list.length} {shown.list.length === 1 ? "call" : "calls"}</span></h3>
          <PlayDiagram pass={c.pass} concept={c.concept} formation={commonest(shown.list, (s) => s.formation)} />
          {@render bars(shown.list, c.pass ? PASS : RUN, c.name)}
          {#if full}<div class="splits">
            {#each splits as [title, list] (title)}
              <table class="stats">
                <thead><tr><th class="left">{title}</th><th>Calls</th><th title="Yards a play">Avg</th><th title="Success rate">Suc</th></tr></thead>
                <tbody>
                  {#each list as [name, l] (name)}
                    {@const t = tally(l)}
                    <tr><td class="left">{name}</td><td>{l.length}</td><td>{show(t.average, { digits: 1 })}</td><td>{show(t.success, { pct: true, digits: 0 })}</td></tr>
                  {/each}
                </tbody>
              </table>
            {/each}
          </div>{/if}
        </section>
      {/if}
    </div>
  {/if}
</div>

{#if tip}<div class="tip" style:left="{tip.x}px" style:top="{tip.y}px">{tip.text}</div>{/if}

{#if unit && team >= 0}
  <UnitDetail {session} {units} {unit} {team} onunit={(u) => (unit = u)} onclose={() => (unit = null)} />
{/if}

{#if detail !== null}
  {@const n = session.names[String(detail)]}
  {@const t = n ? session.teams[n[3]] : null}
  <PlayerDetail league={session.league} id={detail} colors={t?.colors} pattern={t?.pattern} teamName={t?.name ?? ""} onclose={() => (detail = null)} />
{/if}

<style>
  .grid,
  .grid > :global(*) {
    min-width: 0;
  }
  .page {
    min-height: 100%;
    display: flex;
    flex-direction: column;
    gap: 0.8rem;
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
  }
  .rec {
    font-size: var(--t-xl);
  }
  .every {
    margin-left: auto;
  }
  .seg {
    display: inline-flex;
    flex-wrap: wrap;
    flex-wrap: wrap;
    gap: 0.2rem;
  }
  .grid {
    display: grid;
    gap: 0.8rem;
    align-items: start;
  }
  .two {
    grid-template-columns: repeat(auto-fit, minmax(min(20rem, 100%), 1fr));
  }
  .main {
    grid-template-columns: minmax(0, 1.9fr) minmax(0, 1fr);
  }
  .main > * {
    min-width: 0;
  }
  .charts {
    grid-template-columns: repeat(auto-fit, minmax(min(17rem, 100%), 1fr));
  }
  h3 {
    margin: 0 0 0.4rem;
    color: var(--gold);
    font-size: var(--t-md);
  }
  h3 .muted {
    font-size: var(--t-sm);
    font-weight: 400;
  }
  .scroll {
    overflow: auto;
    max-height: 38rem;
    margin-top: 0.5rem;
  }
  .scroll th,
  .scroll td {
    padding-left: 0.3rem;
    padding-right: 0.3rem;
  }
  .scroll thead th {
    position: sticky;
    top: 0;
    background: #14301f;
  }
  table.stats .left {
    text-align: left;
  }
  tr.me td {
    color: var(--gold);
    font-weight: 700;
  }
  td.top {
    color: #7fe0a0;
  }
  td.bottom {
    color: #f08a7a;
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
    text-align: left;
    white-space: nowrap;
  }
  .link:hover {
    text-decoration: underline;
  }
  .kind {
    white-space: nowrap;
  }
  .kind .muted,
  .link .muted {
    font-size: var(--t-xs);
    font-weight: 400;
  }
  .key {
    display: inline-block;
    width: 0.6rem;
    height: 0.6rem;
    margin-right: 0.35rem;
    border-radius: 2px;
  }
  .cap {
    margin: 0.4rem 0 0;
    font-size: var(--t-sm);
  }
  .small {
    font-size: var(--t-sm);
  }
  .bars {
    display: flex;
    gap: 2px;
    height: 7.5rem;
    margin-top: 0.4rem;
  }
  .col {
    flex: 1;
    min-width: 0;
    display: grid;
    grid-template-rows: 1rem minmax(0, 1fr) auto;
    justify-items: center;
    font-size: var(--t-xs);
  }
  .col:hover i {
    filter: brightness(1.2);
  }
  .col i {
    align-self: end;
    width: 100%;
    max-width: 2.4rem;
    border-radius: 4px 4px 0 0;
  }
  .col .lab {
    width: 100%;
    border-top: 1px solid rgba(255, 255, 255, 0.25);
    text-align: center;
    color: var(--muted);
    white-space: nowrap;
  }
  .gaps {
    height: 12rem;
  }
  .gaps .lab {
    color: var(--ink);
    font-size: var(--t-sm);
  }
  .ends {
    display: flex;
    justify-content: space-between;
    font-size: var(--t-sm);
  }
  .splits {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(11rem, 1fr));
    gap: 0.6rem;
    margin-top: 0.6rem;
    align-items: start;
  }
  .zones {
    display: grid;
    grid-template-columns: auto repeat(3, 1fr);
    gap: 2px;
    align-items: center;
  }
  .depth {
    padding-right: 0.5rem;
    font-size: var(--t-sm);
  }
  .side {
    text-align: center;
    font-size: var(--t-sm);
  }
  .zone {
    display: grid;
    justify-items: center;
    padding: 0.55rem 0.2rem;
    border-radius: 4px;
    font-size: var(--t-xs);
  }
  .zone b {
    font-size: var(--t-lg);
  }
  .zone:hover {
    outline: 1px solid var(--ink);
  }
  .throws {
    display: block;
    width: 100%;
    max-height: 30rem;
  }
  .throws line {
    stroke: rgba(255, 255, 255, 0.12);
    stroke-width: 0.12;
  }
  .throws line.los {
    stroke: rgba(255, 255, 255, 0.5);
    stroke-width: 0.25;
  }
  .throws text {
    fill: var(--muted);
    font-size: 1.5px;
  }
  .Caught {
    fill: #3987e5;
  }
  .Intercepted {
    fill: #d95926;
  }
  .Incomplete {
    fill: none;
    stroke: #9aa79d;
    stroke-width: 0.2;
  }
  .legend svg {
    width: 0.8rem;
    height: 0.8rem;
    vertical-align: -0.1rem;
    margin: 0 0.25rem 0 0.5rem;
  }
  .tip {
    position: fixed;
    z-index: 50;
    transform: translate(-50%, calc(-100% - 6px));
    max-width: 16rem;
    padding: 0.35rem 0.55rem;
    background: #0b0f0c;
    border: 1px solid var(--line);
    border-radius: 4px;
    font-size: var(--t-sm);
    pointer-events: none;
  }
  @media (max-width: 900px) {
    .main {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
