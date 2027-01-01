<script lang="ts" module>
  // How much a card shows: remembered, and the same from player to player.
  type View = "key" | "groups" | "all" | "games";
  const VIEWS: [View, string, string][] = [
    ["key", "Key", "The ratings his OVR uses, his season and his OVR by position (1)"],
    ["groups", "Groups", "And every group's grade, his strengths and practice (2)"],
    ["all", "All", "And every rating (3)"],
    ["games", "Games", "His line in every game this season (4)"],
  ];
  /** About the tallest card in each view: its top edge is pinned for that, so the arrows stay put from player to player. */
  const TALLEST: Record<View, string> = { key: "33rem", groups: "45rem", all: "120rem", games: "45rem" };
  const SAVED = "fm-sim-card";
  const start = (): View => {
    const v = localStorage.getItem(SAVED);
    return v === "groups" || v === "all" || v === "games" ? v : "key";
  };
</script>

<script lang="ts">
  // A player's card. Up top his jersey (team colors, his number), name,
  // build (and, moved off it, the position he came in at) and OVR. Then what matters for the job: a radar of the ratings
  // his position's OVR uses (each spoke how far above or below the
  // position's average he is, on a straight σ scale from his percentile
  // among every player there: percentiles bunch everyone good at 90–99,
  // which drew every star as the same full polygon), the same ratings as bars with their grades, and his
  // strengths and weaknesses (key ratings in the top or bottom quarter).
  // Then his season, what practice has added since it began (OVR then and
  // now, each rating's gain, also drawn on the bars and in the chips, and
  // moves learned), his ball-carrier moves, his OVR at the other
  // positions (with `onposition`, on your own team, a click moves him
  // there). A switch (or 1, 2, 3) sets how much shows: the key ratings, every
  // group's grade and percentile too, or every rating under its group, the
  // groups his OVR uses first; or (4) his game log instead, once there are
  // games, each opening its box score. It's remembered, so it stays put from player
  // to player. With a `list`, arrows (and the arrow keys) step through it
  // without closing.
  import Jersey from "./Jersey.svelte";
  import type { Pattern } from "../lib/kit";
  import type { Snippet } from "svelte";
  import { gradeColor, gradeInk, heightLabel, ink, ITS_STATS, parse, pctClass, ratings, type LoggedGame, type PlayerView, type Rating, type Session, type StatKind } from "../lib/league";
  import { onMount } from "svelte";
  import { sound } from "../lib/audio";
  import BoxSheet from "./BoxSheet.svelte";
  import Dialog from "./Dialog.svelte";
  import GameLog from "./GameLog.svelte";
  import Ovr from "./Ovr.svelte";

  type Props = {
    session: Session;
    id: number;
    colors?: [string, string];
    pattern?: Pattern;
    teamName?: string;
    onclose: () => void;
    /** Players to step through (in order), and how to show another. */
    list?: number[];
    onnav?: (id: number) => void;
    /** Where in the list he is (e.g. "1st team"), over the count. */
    place?: string;
    /** Buttons for the footer (e.g. "Draft"). */
    actions?: Snippet<[PlayerView]>;
    /** Given, the position chips move him (your team), then this runs. */
    onposition?: () => void;
  };
  let { session, id, colors = ["#3b4a40", "#d8d2bd"], pattern = "solid", teamName = "", onclose, list = [], onnav, place = "", actions, onposition }: Props = $props();

  onMount(() => sound.ui("open"));

  const league = $derived(session.league);
  let moved = $state(0);
  const p = $derived.by(() => {
    void moved;
    return parse<PlayerView>(league.player(id));
  });
  const log = $derived(parse<LoggedGame[]>(league.gameLog(id)));
  /** The game whose box score is open over the card. */
  let box = $state<number | null>(null);
  const about = new Map(ratings().map((r) => [r.abbr, r.about]));
  const pct = $derived(new Map((p.percentiles?.ratings ?? []).map((r) => [r.attr, r.pct])));
  /** A single rating's percentile as shown: only outside the middle half (his OVR's and the groups' always show). */
  const pctText = (pc: number | undefined) => (pctClass(pc) ? `${Math.round(pc ?? 0)}%` : "");
  const gain = $derived(new Map((p.gains?.ratings ?? []).map((r) => [r.attr, r.gain])));
  /** Gains big enough to show (a tenth of a point rounds away). */
  const grown = $derived(
    (p.gains?.ratings ?? [])
      .filter((r) => r.gain >= 0.1)
      .sort((a, b) => Number(p.key.includes(b.attr)) - Number(p.key.includes(a.attr)) || b.gain - a.gain),
  );
  const nameOf = $derived(new Map(p.ratings.map((r) => [r.attr, r.name])));
  const plus = (g: number | undefined) => (g !== undefined && g >= 0.1 ? `+${g.toFixed(1)}` : "");
  const sections = $derived(new Map((p.sections ?? []).map((s) => [s.group, s])));
  /** Every card group with its ratings; the ones his OVR uses first. */
  const groups = $derived.by(() => {
    const m = new Map<string, Rating[]>();
    for (const r of p.ratings) {
      const rows = m.get(r.group) ?? [];
      rows.push(r);
      m.set(r.group, rows);
    }
    // Key ratings first in each group.
    for (const rows of m.values()) rows.sort((a, b) => Number(p.key.includes(b.attr)) - Number(p.key.includes(a.attr)));
    const uses = (g: string) => Number(sections.get(g)?.key ?? false);
    return [...m.entries()].sort((a, b) => uses(b[0]) - uses(a[0]));
  });
  /** The ratings his OVR uses, in the order the position lists them. */
  const keys = $derived(p.key.map((k) => p.ratings.find((r) => r.attr === k)).filter((r): r is Rating => r !== undefined && !r.style));
  const strengths = $derived(
    keys
      .filter((r) => (pct.get(r.attr) ?? 50) >= 75)
      .sort((a, b) => (pct.get(b.attr) ?? 0) - (pct.get(a.attr) ?? 0))
      .slice(0, 3),
  );
  const weaknesses = $derived(
    keys
      .filter((r) => (pct.get(r.attr) ?? 50) <= 25)
      .sort((a, b) => (pct.get(a.attr) ?? 0) - (pct.get(b.attr) ?? 0))
      .slice(0, 3),
  );

  // ---- The radar ----
  const R = 78;
  const C = 100;
  const spokes = $derived(keys.slice(0, 10));
  const angle = (k: number) => -Math.PI / 2 + (2 * Math.PI * k) / Math.max(spokes.length, 1);
  const point = (k: number, frac: number): [number, number] => [C + R * frac * Math.cos(angle(k)), C + R * frac * Math.sin(angle(k))];
  const ring = (frac: number) =>
    spokes
      .map((_, k) => point(k, frac))
      .map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`)
      .join(" ");
  /** σ above the position's average, from a percentile (Acklam's inverse normal, to ~1e-9; clamped to ±2.5σ). */
  function zOf(pctile: number): number {
    const q = Math.min(0.994, Math.max(0.006, pctile / 100));
    const a = [-39.69683028665376, 220.9460984245205, -275.9285104469687, 138.357751867269, -30.66479806614716, 2.506628277459239];
    const b = [-54.47609879822406, 161.5858368580409, -155.6989798598866, 66.80131188771972, -13.28068155288572];
    const c = [-0.007784894002430293, -0.3223964580411365, -2.400758277161838, -2.549732539343734, 4.374664141464968, 2.938163982698783];
    const d = [0.007784695709041462, 0.3224671290700398, 2.445134137142996, 3.754408661907416];
    const tail = (t: number) =>
      (((((c[0] * t + c[1]) * t + c[2]) * t + c[3]) * t + c[4]) * t + c[5]) / ((((d[0] * t + d[1]) * t + d[2]) * t + d[3]) * t + 1);
    if (q < 0.02425) return tail(Math.sqrt(-2 * Math.log(q)));
    if (q > 1 - 0.02425) return -tail(Math.sqrt(-2 * Math.log(1 - q)));
    const u = q - 0.5;
    const r = u * u;
    return ((((((a[0] * r + a[1]) * r + a[2]) * r + a[3]) * r + a[4]) * r + a[5]) * u) / (((((b[0] * r + b[1]) * r + b[2]) * r + b[3]) * r + b[4]) * r + 1);
  }
  /** Radius of a σ score: the average at half, each σ a fifth more or less. */
  const SIGMA = 0.2;
  const radius = (z: number) => Math.min(1, Math.max(0.04, 0.5 + SIGMA * z));
  /** Rings at −1σ, the average, +1σ and +2σ. */
  const RINGS = [-1, 0, 1, 2];
  const shape = $derived(
    spokes
      .map((r, k) => point(k, radius(zOf(pct.get(r.attr) ?? 50))))
      .map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`)
      .join(" "),
  );

  // ---- Other positions ----
  const elsewhere = $derived.by(() => {
    if (p.group === "K" || p.group === "P") return [];
    void moved;
    const all = parse<[string, number][]>(league.positionOvrs(id));
    return all.filter(([l]) => l !== "K" && l !== "P");
  });
  let moveError = $state("");
  function moveTo(label: string) {
    if (!onposition || p.team === null || label === p.position) return;
    const r = parse<{ error: string } | null>(league.setPosition(p.team, id, label));
    if (r?.error) {
      moveError = r.error;
      return;
    }
    moveError = "";
    moved++;
    onposition();
  }

  const at = $derived(list.indexOf(id));
  const step = (by: number) => {
    if (!onnav || at < 0) return;
    const next = list[at + by];
    if (next !== undefined) onnav(next);
  };
  let chosen = $state(start());
  /** No games yet, no game log. */
  const views = $derived(VIEWS.filter(([v]) => v !== "games" || log.length > 0));
  const view = $derived(chosen === "games" && !log.length ? "key" : chosen);
  function setView(v: View) {
    chosen = v;
    try {
      localStorage.setItem(SAVED, v);
    } catch {
      // Not remembered; it still applies now.
    }
  }
  function onkey(e: KeyboardEvent) {
    if (e.ctrlKey || e.metaKey || e.altKey || box !== null) return;
    const picked = views[["1", "2", "3", "4"].indexOf(e.key)];
    if (picked) return setView(picked[0]);
    if (e.key === "ArrowLeft") step(-1);
    else if (e.key === "ArrowRight") step(1);
  }

  const LINES: [string, string][] = [
    ["games", "G"],
    ["pass_attempts", "Att"],
    ["completions", "Cmp"],
    ["pass_yards", "Pass yds"],
    ["pass_tds", "Pass TD"],
    ["interceptions_thrown", "INT"],
    ["rushes", "Rush"],
    ["rush_yards", "Rush yds"],
    ["rush_tds", "Rush TD"],
    ["receptions", "Rec"],
    ["receiving_yards", "Rec yds"],
    ["receiving_tds", "Rec TD"],
    ["pass_blocks", "Pass blk"],
    ["pass_blocks_lost", "Lost"],
    ["run_blocks", "Run blk"],
    ["run_blocks_lost", "Lost"],
    ["pressures_allowed", "Pres allowed"],
    ["sacks_allowed", "Sk allowed"],
    ["tackles", "Tkl"],
    ["sacks", "Sacks"],
    ["interceptions", "Def INT"],
    ["passes_defended", "PD"],
    ["forced_fumbles", "FF"],
    ["cover_targets", "Thrown at"],
    ["cover_catches", "Allowed"],
    ["cover_yards", "Yds allowed"],
    ["cover_tds", "TD allowed"],
    ["fg_made", "FG"],
    ["fg_attempts", "FGA"],
    ["punts", "Punts"],
    ["kick_return_yards", "KR yds"],
    ["punt_return_yards", "PR yds"],
  ];
  /** Which of them are passing, rushing and receiving, to put his position's own first. */
  const KIND: [StatKind, RegExp][] = [
    ["pass", /^(pass_(attempts|yards|tds)|completions|interceptions_thrown)$/],
    ["rush", /^rush/],
    ["receive", /^recei?/],
  ];
  const line = $derived.by(() => {
    const first = ITS_STATS[p.group] ?? [];
    const place = (key: string) => {
      if (key === "games") return -1;
      const kind = KIND.find(([, of]) => of.test(key))?.[0];
      const k = kind ? first.indexOf(kind) : -1;
      // His position's, then the rest as listed, then ball stats that aren't his job.
      return k >= 0 ? k : kind ? 20 : 10;
    };
    return p.season ? LINES.filter(([k]) => (p.season?.[k] ?? 0) > 0).sort((a, b) => place(a[0]) - place(b[0])) : [];
  });
  const ord = (n: number) => {
    const r = Math.round(n);
    const s = r % 100 >= 11 && r % 100 <= 13 ? "th" : ({ 1: "st", 2: "nd", 3: "rd" } as Record<number, string>)[r % 10] ?? "th";
    return `${r}${s}`;
  };
</script>

<svelte:window onkeydown={onkey} />

<Dialog card label={p.name} pin={TALLEST[view]} {onclose}>
    <header style:background={colors[0]} style:color={ink(colors[0])}>
      {#if list.length > 1 && at >= 0}
        <button class="nav" disabled={at === 0} onclick={() => step(-1)} aria-label="Previous player" title="Previous (←)">‹</button>
      {/if}
      <Jersey {colors} {pattern} number={p.number || ""} label={p.position} />
      <div class="who">
        <div class="name bc">{p.name}</div>
        <div class="meta">
          {p.position}{#if p.natural}<span class="natural" title="He came in at {p.natural}">(natural {p.natural})</span>{/if} · {heightLabel(p.height)}, {Math.round(p.weight)} lb{teamName ? ` · ${teamName}` : ""}
          {#if p.drafted}· rd {p.drafted.round}, pick {p.drafted.pick}{/if}
          {#if p.rookie}· rookie{/if}
        </div>
        {#if p.out > 0}<div class="hurt">INJURED · out {p.out} more week{p.out > 1 ? "s" : ""}</div>{/if}
      </div>
      <div class="ovr bc">
        <Ovr ovr={p.ovr} pct={p.pct} size="2rem" />
        <small title="Better than {p.pct}% of the league at his position">{ord(p.pct)} pct</small>
      </div>
      {#if list.length > 1 && at >= 0}
        <span class="count">{#if place}<b>{place}</b>{/if}{at + 1} / {list.length}</span>
        <button class="nav" disabled={at === list.length - 1} onclick={() => step(1)} aria-label="Next player" title="Next (→)">›</button>
      {/if}
      <button class="close" onclick={onclose} aria-label="Close">✕</button>
    </header>
    <div class="body">
      <div class="actions">
        {#if actions}{@render actions(p)}{/if}
        <div class="views" role="group" aria-label="How much to show">
          {#each views as [v, label, what] (v)}
            <button class:on={view === v} aria-pressed={view === v} title={what} onclick={() => setView(v)}>{label}</button>
          {/each}
        </div>
      </div>
      {#if view === "games"}
        <GameLog {session} player={p} {log} onopen={(g) => (box = g)} />
      {:else}
      <div class="top">
        {#if spokes.length >= 3}
          <svg class="radar" viewBox="0 0 200 200" role="img" aria-label="Key ratings against his position's average (the middle ring)">
            {#each RINGS as z (z)}<polygon points={ring(radius(z))} class="ring" class:mid={z === 0} />{/each}
            {#each spokes as _, k (k)}
              {@const [x, y] = point(k, 1)}
              <line x1={C} y1={C} x2={x} y2={y} class="spoke" />
            {/each}
            <polygon points={shape} class="shape" style:fill={colors[0]} style:stroke={colors[0]} />
            {#each spokes as r, k (r.attr)}
              {@const [x, y] = point(k, 1.2)}
              <text {x} y={y + 3} text-anchor="middle" class="spoke-label">{r.attr}</text>
            {/each}
          </svg>
        {/if}
        <div class="keys">
          <h3>Key ratings</h3>
          {#each keys as r (r.attr)}
            {@const pc = pct.get(r.attr)}
            {@const g = gain.get(r.attr) ?? 0}
            <div class="bar-row" title={about.get(r.attr) ?? r.name}>
              <span class="label">{r.name}</span>
              <span class="bar"
                ><span class="fill" style:width="{Math.max(2, Math.min(100, r.rating - g))}%" style:background={gradeColor(r.grade)}></span
                >{#if g >= 0.1}<span class="grew" style:width="{Math.min(g, 100 - r.rating + g)}%" title="+{g.toFixed(1)} this season"></span>{/if}</span
              >
              <span class="value num">{r.rating}</span>
              <span class="up num">{plus(g)}</span>
              <b class="grade" style:color={gradeInk(r.grade)}>{r.grade}</b>
              <span class="pct num {pctClass(pc)}" title={pctText(pc) && "Percentile at his position"}>{pctText(pc)}</span>
            </div>
          {/each}
          {#if view !== "key" && (strengths.length || weaknesses.length)}
            <div class="sw">
              {#if strengths.length}<div><b class="plus">Strengths</b> {strengths.map((r) => r.name).join(", ")}</div>{/if}
              {#if weaknesses.length}<div><b class="minus">Weaknesses</b> {weaknesses.map((r) => r.name).join(", ")}</div>{/if}
            </div>
          {/if}
        </div>
      </div>

      {#if view !== "key"}
        <div class="groups" class:brief={view === "groups"}>
          {#each groups as [group, rows] (group)}
            {@const sec = sections.get(group)}
            <section class:uses={sec?.key}>
              <h3>
                <span>{group}</span>
                {#if sec}
                  <span class="sec {pctClass(sec.pct)}" title={sec.key ? "Graded on the ratings his OVR uses here" : "Graded on all of this group's ratings"}>
                    <b>{sec.grade}</b> <small>{ord(sec.pct)} pct</small>
                  </span>
                {/if}
              </h3>
              {#if view === "all"}
                {#each rows as r (r.attr)}
                  {@const pc = pct.get(r.attr)}
                  <div class="rating" class:key={p.key.includes(r.attr)} title={about.get(r.attr) ?? ""}>
                    <span class="abbr">{r.attr}</span>
                    <span class="label">{r.name}{r.style ? " (style)" : ""}</span>
                    <span class="chip {r.style ? '' : pctClass(pc)}">
                      <span class="value num">{r.rating}</span>
                      <b class="grade">{r.grade}</b>
                    </span>
                    <span class="up num">{plus(gain.get(r.attr))}</span>
                    <span class="pct num {r.style ? '' : pctClass(pc)}">{pctText(pc)}</span>
                  </div>
                {/each}
              {/if}
            </section>
          {/each}
        </div>
        <div class="legend">
          <i class="elite">top 10%</i> <i class="good">top 25%</i> <i class="weak">bottom 25%</i> <i class="poor">bottom 10%</i> at his position
        </div>
      {/if}

      {#if line.length}
        <div class="season">
          <b class="bc">Season</b>
          {#each line as [k, label] (k)}<span><b>{Math.round(p.season?.[k] ?? 0)}</b> {label}</span>{/each}
        </div>
      {/if}

      {#if view !== "key" && p.gains && (grown.length || p.gains.moves.length)}
        <div class="season gains">
          <b class="bc">Practice</b>
          <span title="His OVR when the season began, and now">OVR <b>{p.gains.ovr}</b> → <b>{p.ovr}</b>{#if p.ovr !== p.gains.ovr}<span class="up"> {p.ovr > p.gains.ovr ? "+" : ""}{p.ovr - p.gains.ovr}</span>{/if}</span>
          {#each grown as r (r.attr)}<span class:key={p.key.includes(r.attr)}>{nameOf.get(r.attr) ?? r.attr} <span class="up">+{r.gain.toFixed(1)}</span></span>{/each}
          {#each p.gains.moves as m (m)}<span>learned <b>{m}</b></span>{/each}
        </div>
      {/if}

      {#if p.moveList?.length && (view !== "key" || p.moveList.some((m) => m.has))}
        <div class="moves">
          <b class="bc">Moves</b>
          {#each p.moveList.filter((m) => view !== "key" || m.has) as m (m.name)}
            <span
              class="move"
              class:has={m.has}
              title="{m.about}{m.has
                ? ''
                : ` Needs ${m.needs
                    .filter(([, min, his]) => his < min)
                    .map(([a, min, his]) => `${a} ${min} (has ${Math.round(his) >= min ? his.toFixed(1) : Math.round(his)})`)
                    .join(', ')}.`}">{m.has ? "✓" : "🔒"} {m.name}</span
            >
          {/each}
        </div>
      {/if}

      {#if elsewhere.length}
        <div class="positions">
          <b class="bc">{onposition ? "Move to" : "OVR by position"}</b>
          {#each elsewhere as [label, ovr] (label)}
            {#if onposition}
              <button class="pos-chip" class:here={label === p.position} disabled={label === p.position} onclick={() => moveTo(label)} title={label === p.position ? "His position" : `Move him to ${label}`}>
                {label} <Ovr {ovr} size="0.75rem" />
              </button>
            {:else}
              <span class="pos-chip" class:here={label === p.position}>{label} <Ovr {ovr} size="0.75rem" /></span>
            {/if}
          {/each}
          {#if moveError}<span class="hurt">{moveError}</span>{/if}
        </div>
      {/if}
      {/if}
    </div>
</Dialog>
{#if box !== null}<BoxSheet {session} game={box} onclose={() => (box = null)} />{/if}

<style>
  :global(.jersey) {
    width: 4.2rem;
    flex: none;
    filter: drop-shadow(0 2px 3px rgba(0, 0, 0, 0.4));
  }
  :global(.jnum) {
    font-family: var(--bc);
    font-size: 34px;
    font-weight: 800;
  }
  :global(.jpos) {
    font-family: var(--bc);
    font-size: 11px;
    letter-spacing: 1px;
  }
  .top {
    display: grid;
    grid-template-columns: minmax(12rem, 15rem) 1fr;
    gap: 0.8rem;
    align-items: center;
  }
  .radar {
    width: 100%;
    overflow: visible;
  }
  .ring {
    fill: none;
    stroke: #d6cdb3;
    stroke-width: 0.8;
  }
  .ring.mid {
    stroke: #b9ae8f;
    stroke-dasharray: 3 2;
  }
  .spoke {
    stroke: #ddd5bf;
    stroke-width: 0.8;
  }
  .shape {
    fill-opacity: 0.4;
    stroke-width: 2;
    stroke-linejoin: round;
  }
  .spoke-label {
    font-family: var(--bc);
    font-size: 11px;
    fill: #555;
  }
  .bar-row {
    display: grid;
    grid-template-columns: minmax(7rem, 10rem) 1fr 1.8rem 2rem 1.6rem 2.2rem;
    gap: 0.4rem;
    align-items: center;
    font-size: var(--t-sm);
    padding: 0.05rem 0;
  }
  .bar {
    height: 0.55rem;
    border-radius: 3px;
    background: #e5dec9;
    overflow: hidden;
    display: flex;
  }
  .fill {
    display: block;
    height: 100%;
    border-radius: 3px;
  }
  /* This season's gain, after what he started with. */
  .grew {
    display: block;
    height: 100%;
    margin-left: -3px;
    border-radius: 0 3px 3px 0;
    background: repeating-linear-gradient(135deg, #1d8048 0 3px, #5fb37f 3px 6px);
  }
  .up {
    color: #1d8048;
    font-size: var(--t-xs);
    font-weight: 700;
  }
  .gains .key {
    font-weight: 700;
  }
  .bar-row .value {
    text-align: right;
  }
  .bar-row .grade {
    font-family: var(--bc);
  }
  .sw {
    margin-top: 0.45rem;
    font-size: var(--t-sm);
  }
  .plus {
    color: #1d8048;
  }
  .minus {
    color: #b3202c;
  }
  .season,
  .moves,
  .positions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.25rem 0.7rem;
    margin-top: 0.55rem;
    padding: 0.35rem 0.6rem;
    background: #ebe4d0;
    border-radius: 6px;
    font-size: var(--t-sm);
  }
  .season > .bc,
  .moves > .bc,
  .positions > .bc {
    color: #555;
    min-width: 4.5rem;
  }
  .move {
    color: #666;
    cursor: help;
  }
  .move.has {
    color: #1e7a45;
    font-weight: 700;
  }
  .pos-chip {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    padding: 0.1rem 0.35rem;
    font-size: var(--t-xs);
    font-family: var(--bc);
    color: #333;
    background: #fbf8ef;
    border: 1px solid #d6cdb3;
    border-radius: 4px;
  }
  button.pos-chip:hover:not(:disabled) {
    border-color: #333;
  }
  .pos-chip.here {
    background: #333;
    color: #fff;
    opacity: 1;
  }
  header {
    display: flex;
    align-items: center;
    gap: 0.9rem;
    flex: none;
    box-sizing: border-box;
    min-height: 6rem;
    padding: 0.7rem 1rem;
  }
  .number {
    font-size: var(--t-lg);
    opacity: 0.85;
  }
  .who {
    min-width: 0;
  }
  .name {
    font-size: var(--t-2xl);
    font-weight: 800;
  }
  .meta {
    font-size: var(--t-sm);
    opacity: 0.9;
  }
  .natural {
    margin-left: 0.3em;
    font-style: italic;
  }
  .ovr {
    margin-left: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
  }
  .ovr small {
    margin-top: 0.15rem;
    font-size: var(--t-xs);
  }
  .count {
    font-size: var(--t-sm);
    opacity: 0.85;
    white-space: nowrap;
  }
  .count b {
    margin-right: 0.4rem;
  }
  .nav {
    background: rgba(0, 0, 0, 0.3);
    color: #fff;
    border: none;
    font-size: var(--t-2xl);
    line-height: 1;
    padding: 0.15rem 0.6rem 0.3rem;
  }
  .nav:disabled {
    opacity: 0.3;
  }
  .close {
    background: rgba(0, 0, 0, 0.3);
    color: #fff;
    border: none;
  }
  .body {
    min-height: 0;
    overflow: auto;
    padding: 0.8rem 1rem 1rem;
  }
  .body :global(table.stats th),
  .body :global(table.stats td) {
    border-color: rgba(0, 0, 0, 0.1);
  }
  .body :global(table.stats th) {
    color: #555;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
    margin-bottom: 0.4rem;
  }
  .views {
    display: flex;
    margin-left: auto;
  }
  .views button {
    padding: 0.2rem 0.8rem;
    color: #333;
    background: #fbf8ef;
    border-color: #b9ae8f;
    border-radius: 0;
  }
  .views button + button {
    border-left: none;
  }
  .views .on {
    color: #fff;
    background: #333;
    border-color: #333;
  }
  .hurt {
    display: inline-block;
    margin-top: 0.2rem;
    padding: 0 0.35rem;
    border-radius: 3px;
    background: #e03a2c;
    color: #fff;
    font-size: var(--t-xs);
    font-weight: 700;
  }
  .legend i {
    font-style: normal;
    padding: 0 0.3rem;
    border-radius: 3px;
  }
  .legend {
    margin: 0.4rem 0;
    font-size: var(--t-xs);
  }
  .groups {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(20rem, 100%), 1fr));
    gap: 0.7rem;
    align-items: start;
    margin-top: 0.7rem;
  }
  .groups.brief {
    grid-template-columns: repeat(auto-fill, minmax(min(15rem, 100%), 1fr));
    gap: 0.4rem 0.6rem;
  }
  .brief h3 {
    margin: 0;
    padding: 0;
    border: none;
  }
  .brief section {
    padding: 0.25rem 0.5rem;
  }
  section.uses {
    border-color: #a89a72;
  }
  section {
    background: #fbf8ef;
    border: 1px solid #ddd5bf;
    border-radius: 6px;
    padding: 0.4rem 0.6rem 0.5rem;
  }
  h3 {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin: 0 0 0.3rem;
    font-family: var(--bc);
    text-transform: uppercase;
    font-size: var(--t-sm);
    color: #555;
    border-bottom: 2px solid #e2dbc6;
    padding-bottom: 0.2rem;
  }
  .sec {
    display: inline-flex;
    align-items: baseline;
    gap: 0.3rem;
    padding: 0 0.4rem;
    border-radius: 4px;
    text-transform: none;
    color: #333;
  }
  .sec b {
    font-size: var(--t-md);
  }
  .sec small {
    font-size: var(--t-xs);
    font-family: var(--body);
  }
  .rating {
    display: grid;
    grid-template-columns: 2.6rem 1fr 4.2rem 2rem 2.4rem;
    gap: 0.35rem;
    align-items: center;
    font-size: var(--t-sm);
    padding: 0.06rem 0;
  }
  .rating.key .label {
    font-weight: 700;
  }
  .abbr {
    font-family: var(--bc);
    color: #666;
  }
  .label {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .chip {
    display: flex;
    justify-content: space-between;
    gap: 0.3rem;
    padding: 0 0.35rem;
    border-radius: 4px;
  }
  .grade {
    font-family: var(--bc);
  }
  .pct {
    text-align: center;
    border-radius: 3px;
    font-size: var(--t-xs);
    color: #666;
  }
  /* Percentile colors: strong for the top and bottom 10%, soft for 25%. */
  .elite {
    background: #1d8048;
    color: #fff;
  }
  .good {
    background: #c3e6cb;
    color: #12361f;
  }
  .weak {
    background: #f5d2c8;
    color: #5f1a0e;
  }
  .poor {
    background: #c0392b;
    color: #fff;
  }
  @media (max-width: 640px) {
    /* The arrows and the close button get their own row, so a long name can't move them. */
    header {
      flex-wrap: wrap;
      gap: 0.5rem;
    }
    header::before {
      content: "";
      order: -1;
      flex-basis: 100%;
    }
    header .nav,
    header .close {
      order: -2;
    }
    header .close {
      margin-left: auto;
    }
    .who {
      flex: 1 1 0;
    }
    .count {
      display: none;
    }
    .top {
      grid-template-columns: 1fr;
    }
    .radar {
      max-width: 14rem;
      justify-self: center;
    }
  }
</style>
