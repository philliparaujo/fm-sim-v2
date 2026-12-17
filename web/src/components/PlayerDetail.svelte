<script lang="ts">
  // A player's full card: his season line, his ball-carrier moves, and
  // every rating by group. Each group has a grade (on the ratings his
  // position's OVR uses there, or all of them if it uses none) and each
  // rating its value, grade and percentile among every player at his
  // position, colored when it stands out either way (`pctClass`). With a
  // `list`, arrows (and the arrow keys) step through it without closing.
  import type { Snippet } from "svelte";
  import { heightLabel, ink, parse, pctClass, ratings, type League, type PlayerView } from "../lib/league";
  import Ovr from "./Ovr.svelte";

  type Props = {
    league: League;
    id: number;
    colors?: [string, string];
    teamName?: string;
    onclose: () => void;
    /** Players to step through (in order), and how to show another. */
    list?: number[];
    onnav?: (id: number) => void;
    /** Buttons for the footer (e.g. "Draft"). */
    actions?: Snippet<[PlayerView]>;
  };
  let { league, id, colors = ["#3b4a40", "#d8d2bd"], teamName = "", onclose, list = [], onnav, actions }: Props = $props();

  const p = $derived(parse<PlayerView>(league.player(id)));
  const about = new Map(ratings().map((r) => [r.abbr, r.about]));
  const pct = $derived(new Map((p.percentiles?.ratings ?? []).map((r) => [r.attr, r.pct])));
  const sections = $derived(new Map((p.sections ?? []).map((s) => [s.group, s])));
  let keyOnly = $state(true);
  const groups = $derived.by(() => {
    const m = new Map<string, PlayerView["ratings"]>();
    for (const r of p.ratings) {
      if (keyOnly && !p.key.includes(r.attr)) continue;
      const rows = m.get(r.group) ?? [];
      rows.push(r);
      m.set(r.group, rows);
    }
    // Key ratings first in each group.
    for (const rows of m.values()) rows.sort((a, b) => Number(p.key.includes(b.attr)) - Number(p.key.includes(a.attr)));
    return [...m.entries()];
  });

  const at = $derived(list.indexOf(id));
  const step = (by: number) => {
    if (!onnav || at < 0) return;
    const next = list[at + by];
    if (next !== undefined) onnav(next);
  };
  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape") onclose();
    else if (e.key === "ArrowLeft") step(-1);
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
    ["tackles", "Tkl"],
    ["sacks", "Sacks"],
    ["interceptions", "Def INT"],
    ["passes_defended", "PD"],
    ["forced_fumbles", "FF"],
    ["fg_made", "FG"],
    ["fg_attempts", "FGA"],
    ["punts", "Punts"],
    ["kick_return_yards", "KR yds"],
    ["punt_return_yards", "PR yds"],
  ];
  const line = $derived(p.season ? LINES.filter(([k]) => (p.season?.[k] ?? 0) > 0) : []);
  const ord = (n: number) => {
    const r = Math.round(n);
    const s = r % 100 >= 11 && r % 100 <= 13 ? "th" : ({ 1: "st", 2: "nd", 3: "rd" } as Record<number, string>)[r % 10] ?? "th";
    return `${r}${s}`;
  };
</script>

<svelte:window onkeydown={onkey} />

<div class="scrim" role="presentation" onclick={onclose}>
  <div class="detail" role="dialog" aria-modal="true" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
    <header style:background={colors[0]} style:color={ink(colors[0])}>
      {#if list.length > 1 && at >= 0}
        <button class="nav" disabled={at === 0} onclick={() => step(-1)} aria-label="Previous player" title="Previous (←)">‹</button>
      {/if}
      {#if p.number}<span class="number">#{p.number}</span>{/if}
      <div class="who">
        <div class="name bc">{p.name}</div>
        <div class="meta">
          {p.position} · {heightLabel(p.height)}, {Math.round(p.weight)} lb{teamName ? ` · ${teamName}` : ""}
          {#if p.drafted}· drafted round {p.drafted.round}, pick {p.drafted.pick}{/if}
          {#if p.rookie}· rookie{/if}
        </div>
      </div>
      <div class="ovr bc">
        <Ovr ovr={p.ovr} pct={p.pct} size="2rem" />
        <small>OVR · better than {p.pct}% of {p.group}s</small>
      </div>
      {#if list.length > 1 && at >= 0}
        <span class="count">{at + 1} / {list.length}</span>
        <button class="nav" disabled={at === list.length - 1} onclick={() => step(1)} aria-label="Next player" title="Next (→)">›</button>
      {/if}
      <button class="close" onclick={onclose} aria-label="Close">✕</button>
    </header>
    <div class="body">
      {#if p.out > 0}<p class="hurt">Injured: out {p.out} more week{p.out > 1 ? "s" : ""}.</p>{/if}
      {#if actions}<div class="actions">{@render actions(p)}</div>{/if}
      {#if line.length}
        <table class="stats line">
          <thead><tr><th></th>{#each line as [, label] (label)}<th>{label}</th>{/each}</tr></thead>
          <tbody>
            <tr>
              <td class="muted">Season</td>
              {#each line as [k] (k)}<td>{Math.round(p.season?.[k] ?? 0)}</td>{/each}
            </tr>
          </tbody>
        </table>
      {/if}
      {#if p.moveList?.length}
        <div class="moves">
          <b>Ball-carrier moves.</b>
          <span class="muted">Every ball carrier jukes, stiff-arms and runs through tacklers; these two he has to unlock, and until he does he never tries them.</span>
          {#each p.moveList as m (m.name)}
            <div class="move" class:has={m.has}>
              <span class="mark">{m.has ? "✓" : "🔒"}</span>
              <b>{m.name}</b>
              <span class="req">
                {#if m.has}unlocked{:else}needs {m.needs
                    .filter(([, min, his]) => his < min)
                    .map(([a, min, his]) => `${a} ${min} (has ${Math.round(his) >= min ? his.toFixed(1) : Math.round(his)})`)
                    .join(", ")}{/if}
              </span>
              <span class="muted about">{m.about}</span>
            </div>
          {/each}
        </div>
      {/if}
      <div class="controls">
        <label class="toggle"><input type="checkbox" bind:checked={keyOnly} /> Key ratings for his position only</label>
        <span class="legend">
          At his position: <i class="elite">top 10%</i> <i class="good">top 25%</i> <i class="weak">bottom 25%</i> <i class="poor">bottom 10%</i>
        </span>
      </div>
      <div class="groups">
        {#each groups as [group, rows] (group)}
          {@const sec = sections.get(group)}
          <section>
            <h3>
              <span>{group}</span>
              {#if sec}
                <span class="sec {pctClass(sec.pct)}" title={sec.key ? "Graded on the ratings his OVR uses here" : "Graded on all of this group's ratings (his OVR uses none of them)"}>
                  <b>{sec.grade}</b> <small>{ord(sec.pct)} pct</small>
                </span>
              {/if}
            </h3>
            {#each rows as r (r.attr)}
              {@const pc = pct.get(r.attr)}
              <div class="rating" class:key={p.key.includes(r.attr)} title={about.get(r.attr) ?? ""}>
                <span class="abbr">{r.attr}</span>
                <span class="label">{r.name}{r.style ? " (style)" : ""}</span>
                <span class="chip {r.style ? '' : pctClass(pc)}">
                  <span class="value num">{r.rating}</span>
                  <b class="grade">{r.grade}</b>
                </span>
                <span class="pct num">{pc === undefined ? "" : `${Math.round(pc)}%`}</span>
              </div>
            {/each}
          </section>
        {/each}
      </div>
      <p class="muted small">
        Grades compare each rating with the ideal for the job (a style rating's ideal is in the middle, so it isn't
        colored). % is his percentile among every player at his position. A group's grade uses the ratings his OVR counts
        in it. Hover a rating for what it does.{#if list.length > 1} ← and → step through the list.{/if}
      </p>
    </div>
  </div>
</div>

<style>
  table.line {
    width: auto;
  }
  table.line th,
  table.line td {
    padding: 0.15rem 0.6rem;
    text-align: right;
  }
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: grid;
    place-items: center;
    background: rgba(0, 0, 0, 0.6);
    padding: 1rem;
  }
  .detail {
    width: min(58rem, 100%);
    max-height: calc(100dvh - 2rem);
    display: flex;
    flex-direction: column;
    background: #f4efe1;
    color: #1c1c1c;
    border-radius: 10px;
    overflow: hidden;
    box-shadow: 0 20px 50px rgba(0, 0, 0, 0.6);
  }
  header {
    display: flex;
    align-items: center;
    gap: 0.9rem;
    padding: 0.7rem 1rem;
  }
  .number {
    font-size: 1.1rem;
    opacity: 0.85;
  }
  .who {
    min-width: 0;
  }
  .name {
    font-size: 1.5rem;
    font-weight: 800;
  }
  .meta {
    font-size: 0.85rem;
    opacity: 0.9;
  }
  .ovr {
    margin-left: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
  }
  .ovr small {
    margin-top: 0.15rem;
    font-size: 0.65rem;
  }
  .count {
    font-size: 0.8rem;
    opacity: 0.85;
    white-space: nowrap;
  }
  .nav {
    background: rgba(0, 0, 0, 0.3);
    color: #fff;
    border: none;
    font-size: 1.6rem;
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
    margin-bottom: 0.6rem;
  }
  .hurt {
    color: #b3202c;
    font-weight: 700;
  }
  .moves {
    margin: 0.6rem 0;
    padding: 0.5rem 0.7rem;
    background: #ebe4d0;
    border-radius: 6px;
    font-size: 0.82rem;
  }
  .move {
    display: grid;
    grid-template-columns: 1.4rem 6rem 1fr;
    gap: 0.1rem 0.4rem;
    margin-top: 0.35rem;
    align-items: baseline;
  }
  .move .about {
    grid-column: 3;
  }
  .move:not(.has) b {
    color: #777;
  }
  .move .req {
    color: #555;
  }
  .move.has .req {
    color: #1e7a45;
    font-weight: 700;
  }
  .controls {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 0.4rem 1rem;
    align-items: center;
    margin: 0.6rem 0;
    font-size: 0.82rem;
  }
  .legend i {
    font-style: normal;
    padding: 0 0.3rem;
    border-radius: 3px;
  }
  .groups {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(20rem, 100%), 1fr));
    gap: 0.7rem;
    align-items: start;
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
    font-size: 0.85rem;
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
    font-size: 1rem;
  }
  .sec small {
    font-size: 0.7rem;
    font-family: system-ui, sans-serif;
  }
  .rating {
    display: grid;
    grid-template-columns: 2.6rem 1fr 4.2rem 2.4rem;
    gap: 0.35rem;
    align-items: center;
    font-size: 0.8rem;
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
    text-align: right;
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
  .small {
    font-size: 0.75rem;
    color: #666;
  }
  @media (max-width: 640px) {
    header {
      flex-wrap: wrap;
      gap: 0.5rem;
    }
    .count {
      display: none;
    }
  }
</style>
