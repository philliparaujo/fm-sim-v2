<script lang="ts">
  // A player's full card: every rating by group, with grade, value, the
  // percentile among his position, and what it does; his season line.
  import { gradeColor, heightLabel, ink, parse, ratings, type League, type PlayerView } from "../lib/league";
  import Ovr from "./Ovr.svelte";

  type Props = { league: League; id: number; colors?: [string, string]; teamName?: string; onclose: () => void };
  let { league, id, colors = ["#3b4a40", "#d8d2bd"], teamName = "", onclose }: Props = $props();

  const p = $derived(parse<PlayerView>(league.player(id)));
  const about = new Map(ratings().map((r) => [r.abbr, r.about]));
  const pct = $derived(new Map((p.percentiles?.ratings ?? []).map((r) => [r.attr, r.pct])));
  let keyOnly = $state(true);
  const groups = $derived.by(() => {
    const m = new Map<string, PlayerView["ratings"]>();
    for (const r of p.ratings) {
      if (keyOnly && !p.key.includes(r.attr)) continue;
      const list = m.get(r.group) ?? [];
      list.push(r);
      m.set(r.group, list);
    }
    return [...m.entries()];
  });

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
</script>

<div class="scrim" role="presentation" onclick={onclose}>
  <div
    class="detail"
    role="dialog"
    aria-modal="true"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => e.key === "Escape" && onclose()}
  >
    <header style:background={colors[0]} style:color={ink(colors[0])}>
      {#if p.number}<span class="number">#{p.number}</span>{/if}
      <div>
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
      <button class="close" onclick={onclose} aria-label="Close">✕</button>
    </header>
    <div class="body">
      {#if p.out > 0}<p class="hurt">Injured: out {p.out} more week{p.out > 1 ? "s" : ""}.</p>{/if}
      {#if p.moves.length}<p>Moves: {p.moves.join(", ")}</p>{/if}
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
      <label class="toggle"><input type="checkbox" bind:checked={keyOnly} /> Key ratings for his position only</label>
      <div class="groups">
        {#each groups as [group, list] (group)}
          <section>
            <h3>{group}</h3>
            {#each list as r (r.attr)}
              {@const pc = pct.get(r.attr)}
              <div class="rating" class:key={p.key.includes(r.attr)} title={about.get(r.attr) ?? ""}>
                <span class="abbr">{r.attr}</span>
                <span class="label">{r.name}{r.style ? " (style)" : ""}</span>
                <span class="bar"><i style:width="{Math.max(2, Math.min(100, r.rating))}%" style:background={gradeColor(r.grade)}></i></span>
                <span class="value num">{r.rating}</span>
                <b class="grade" style:color={gradeColor(r.grade)}>{r.grade}</b>
                <span class="pct num muted">{pc === undefined ? "" : `${Math.round(pc)}%`}</span>
              </div>
            {/each}
          </section>
        {/each}
      </div>
      <p class="muted small">Grades compare each rating with the ideal for the job (a style rating's ideal can be in the middle). % is his percentile among every player at his position. Hover a rating for what it does.</p>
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
    width: min(56rem, 100%);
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
  .hurt {
    color: #b3202c;
    font-weight: 700;
  }
  .toggle {
    display: block;
    margin: 0.6rem 0;
    font-size: 0.85rem;
  }
  .groups {
    columns: 2 22rem;
    column-gap: 1.4rem;
  }
  section {
    break-inside: avoid;
    margin-bottom: 0.8rem;
  }
  h3 {
    margin: 0 0 0.25rem;
    font-family: var(--bc);
    text-transform: uppercase;
    font-size: 0.85rem;
    color: #555;
    border-bottom: 2px solid #d9d2bd;
  }
  .rating {
    display: grid;
    grid-template-columns: 2.6rem 1fr 4.5rem 1.8rem 1.6rem 2.2rem;
    gap: 0.35rem;
    align-items: center;
    font-size: 0.8rem;
    padding: 0.08rem 0;
  }
  .rating.key .label {
    font-weight: 700;
  }
  .abbr {
    font-family: var(--bc);
    color: #555;
  }
  .label {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .bar {
    height: 0.45rem;
    background: #ddd6c2;
    border-radius: 3px;
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
  }
  .value {
    text-align: right;
  }
  .grade {
    font-family: var(--bc);
    text-shadow: 0 0 1px #000;
  }
  .pct {
    text-align: right;
    color: #666;
  }
  .small {
    font-size: 0.75rem;
    color: #666;
  }
</style>
