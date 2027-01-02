<script module lang="ts">
  // Kept while the game is open, so coming back from a run finds the list as it was.
  const ui = $state({
    tab: "runs" as "runs" | "hall",
    find: "",
    size: 0,
    only: { runs: "", hall: "" },
    sort: { runs: ["date", -1], hall: ["finish", 1] } as Record<"runs" | "hall", [key: string, dir: 1 | -1]>,
  });
  export function browse(tab: "runs" | "hall") {
    ui.tab = tab;
  }
</script>

<script lang="ts">
  // Every saved run and every season in the hall of fame: a table of each,
  // sorted by any column, and filtered by team, league size and how it
  // went. What's shown can be deleted together. A season in the hall whose
  // run is still saved can be opened.
  import Confirm from "../components/Confirm.svelte";
  import { deleteRun, finishRank, FINISHED, playedOn, recordPct, removeHall, type HallEntry, type RunSlot } from "../lib/store";

  type Run = Omit<RunSlot, "data">;
  type Props = { runs: Run[]; hall: HallEntry[]; error: string; onresume: (id: number) => void; onchange: () => Promise<void>; onback: () => void };
  let { runs, hall, error, onresume, onchange, onback }: Props = $props();

  /** One line of either table. */
  type Row = {
    id: number;
    name: string;
    colors: [string, string];
    seed: number;
    teams: number;
    record: string;
    /** A run's week, or how the season ended. */
    at: string;
    champion: string;
    honors: string[];
    date: number;
    /** The save to open, if there is one. */
    run: number | null;
  };
  const rows = $derived.by((): Row[] =>
    ui.tab === "runs"
      ? runs.map((r) => ({
          id: r.id,
          name: r.teamName,
          colors: r.colors,
          seed: r.seed,
          teams: r.teams ?? 0,
          record: r.record ? r.record.filter((n, i) => i < 2 || n).join("-") : "",
          at: r.label,
          champion: "",
          honors: [],
          date: r.updated,
          run: r.id,
        }))
      : hall.map((h) => ({
          id: h.id ?? -1,
          name: h.teamName,
          colors: h.colors,
          seed: h.seed,
          teams: h.teams ?? 0,
          record: h.record,
          at: h.finish,
          champion: h.champion,
          honors: h.honors,
          date: h.date,
          run: runs.find((r) => r.id === h.slot && r.seed === h.seed)?.id ?? null,
        })),
  );

  const ONLY = {
    runs: [["", "All runs"], ["open", "In progress"], ["done", "Season over"]],
    hall: [["", "Every finish"], ["champions", "Champions"], ["final", "Made the final"], ["playoffs", "Made the playoffs"], ["missed", "Missed the playoffs"]],
  } as const;
  const WANT: Record<string, (r: Row) => boolean> = {
    "": () => true,
    open: (r) => r.at !== FINISHED,
    done: (r) => r.at === FINISHED,
    champions: (r) => finishRank(r.at) === 0,
    final: (r) => finishRank(r.at) <= 1,
    playoffs: (r) => finishRank(r.at) < 9,
    missed: (r) => finishRank(r.at) === 9,
  };
  const sizes = $derived([...new Set(rows.map((r) => r.teams))].filter(Boolean).sort((a, b) => a - b));
  const size = $derived(sizes.includes(ui.size) ? ui.size : 0);

  type Col = [key: string, label: string, title: string, get: (r: Row) => number | string, first: 1 | -1];
  const COLS = $derived.by((): Col[] => {
    const base: Record<string, Col> = {
      name: ["name", "Team", "", (r) => r.name, 1],
      teams: ["teams", "League", "Teams in the league", (r) => r.teams, -1],
      record: ["record", "Record", "", (r) => recordPct(r.record), -1],
      date: ["date", ui.tab === "runs" ? "Last played" : "Finished", "", (r) => r.date, -1],
    };
    return ui.tab === "runs"
      ? [base.name, base.teams, base.record, ["finish", "Up to", "", (r) => (r.at === "Draft" ? -1 : r.at === FINISHED ? 999 : Number(r.at.match(/^Week (\d+)/)?.[1] ?? 500)), -1], base.date]
      : [base.name, base.teams, base.record, ["finish", "Finish", "Best finish first, then the better record", (r) => finishRank(r.at), 1], ["honors", "Awards", "Awards and All-League players", (r) => r.honors.length, -1], ["champion", "Champion", "Who won the league", (r) => r.champion, 1], base.date];
  });
  const sort = $derived(ui.sort[ui.tab]);
  const shown = $derived.by(() => {
    const find = ui.find.trim().toLowerCase();
    const get = (COLS.find(([k]) => k === sort[0]) ?? COLS[0])[3];
    const cmp = (a: number | string, b: number | string) => (typeof a === "string" ? a.localeCompare(String(b)) : a - Number(b));
    return rows
      .filter((r) => (!find || r.name.toLowerCase().includes(find) || String(r.seed) === find) && (!size || r.teams === size) && WANT[ui.only[ui.tab]](r))
      .sort((a, b) => sort[1] * cmp(get(a), get(b)) || recordPct(b.record) - recordPct(a.record) || b.date - a.date);
  });
  const by = (key: string, first: 1 | -1) => {
    ui.sort[ui.tab] = [key, sort[0] === key ? (-sort[1] as 1 | -1) : first];
  };

  let asking = $state.raw<{ rows: Row[]; tab: "runs" | "hall" } | null>(null);
  async function remove(what: { rows: Row[]; tab: "runs" | "hall" }) {
    for (const r of what.rows) await (what.tab === "runs" ? deleteRun(r.id) : removeHall(r.id));
    await onchange();
  }
</script>

<div class="title table">
  <section class="felt-panel">
    <header>
      <button onclick={onback}>‹ Back</button>
      <nav aria-label="Lists">
        <button class:active={ui.tab === "runs"} onclick={() => browse("runs")}>Saved runs <small>{runs.length}</small></button>
        <button class:active={ui.tab === "hall"} onclick={() => browse("hall")}>Hall of fame <small>{hall.length}</small></button>
      </nav>
    </header>
    {#if error}<p class="error">{error}</p>{/if}
    <div class="filters">
      <input type="search" placeholder="Team or seed" aria-label="Team or seed" bind:value={ui.find} />
      <select aria-label="How it went" bind:value={ui.only[ui.tab]}>
        {#each ONLY[ui.tab] as [k, label] (k)}<option value={k}>{label}</option>{/each}
      </select>
      <select aria-label="League size" value={size} onchange={(e) => (ui.size = Number(e.currentTarget.value))}>
        <option value={0}>Any league size</option>
        {#each sizes as n (n)}<option value={n}>{n} teams</option>{/each}
      </select>
      <span class="muted">{shown.length === rows.length ? rows.length : `${shown.length} of ${rows.length}`}</span>
      {#if shown.length}
        <button class="all" onclick={() => (asking = { rows: shown, tab: ui.tab })}>{ui.tab === "runs" ? "Delete" : "Remove"} {shown.length === rows.length ? "all" : "these"} {shown.length}</button>
      {/if}
    </div>
    <div class="scroll">
      <table class="stats">
        <thead>
          <tr>
            {#each COLS as [key, label, title, , first] (key)}
              <th class:left={key === "name" || key === "finish" || key === "champion"} aria-sort={sort[0] === key ? (sort[1] > 0 ? "ascending" : "descending") : undefined}>
                <button class="sort" class:on={sort[0] === key} title={title || undefined} onclick={() => by(key, first)}>{label}{sort[0] === key ? (sort[1] > 0 ? " ▲" : " ▼") : ""}</button>
              </th>
            {/each}
            <th></th>
          </tr>
        </thead>
        <tbody>
          {#each shown as r (`${ui.tab} ${r.id}`)}
            <tr>
              <td class="left" title="Seed {r.seed}"><i style:background="linear-gradient(135deg, {r.colors[0]} 50%, {r.colors[1]} 50%)"></i> <b>{r.name}</b></td>
              <td>{r.teams || "?"}</td>
              <td>{r.record || "–"}</td>
              <td class="left" class:champ={ui.tab === "hall" && finishRank(r.at) === 0}>{r.at}{ui.tab === "hall" && finishRank(r.at) === 0 ? " 🏆" : ""}</td>
              {#if ui.tab === "hall"}
                <td title={r.honors.join("\n") || undefined}>{r.honors.length || "–"}</td>
                <td class="left muted">{r.champion}</td>
              {/if}
              <td title={new Date(r.date).toLocaleString()}>{playedOn(r.date)}</td>
              <td class="acts">
                {#if r.run !== null}<button class:primary={ui.tab === "runs"} onclick={() => onresume(r.run as number)}>{ui.tab === "runs" && r.at !== FINISHED ? "Continue" : "Open"}</button>{/if}
                <button onclick={() => (asking = { rows: [r], tab: ui.tab })} aria-label="{ui.tab === 'runs' ? 'Delete the run with' : 'Remove from the hall of fame:'} {r.name}">✕</button>
              </td>
            </tr>
          {:else}
            <tr><td class="left muted" colspan={COLS.length + 1}>{rows.length ? "None like that." : ui.tab === "runs" ? "No saved runs yet." : "Finish a season to enter the hall."}</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
  </section>
</div>

{#if asking}
  {@const a = asking}
  {@const one = a.rows.length === 1}
  {@const noun = a.tab === "runs" ? "run" : "season"}
  <Confirm
    title={a.tab === "runs" ? `Delete ${one ? "this run" : `${a.rows.length} runs`}?` : `Remove ${one ? "this season" : `${a.rows.length} seasons`}?`}
    yes={`${a.tab === "runs" ? "Delete" : "Remove"} ${one ? `the ${noun}` : `all ${a.rows.length}`}`}
    onyes={() => void remove(a)}
    onclose={() => (asking = null)}
  >
    {one ? `The season with the ${a.rows[0].name} goes` : "They go"}{a.tab === "runs" ? " for good. Seasons in the hall of fame stay there." : " from the hall of fame for good. Saved runs stay."}
  </Confirm>
{/if}

<style>
  .title {
    min-height: 100%;
  }
  section {
    max-width: 72rem;
    margin: 0 auto;
  }
  header,
  .filters,
  nav {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: center;
  }
  header {
    gap: 1rem;
    margin-bottom: 0.8rem;
  }
  .filters {
    margin-bottom: 0.6rem;
  }
  .all {
    margin-left: auto;
  }
  .scroll {
    overflow-x: auto;
  }
  table {
    width: 100%;
  }
  th,
  td {
    text-align: right;
    white-space: nowrap;
  }
  .left {
    text-align: left;
  }
  .sort {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
  }
  .sort.on {
    color: var(--gold);
  }
  td i {
    display: inline-block;
    width: 1rem;
    height: 1rem;
    margin-right: 0.3rem;
    border-radius: 3px;
    vertical-align: -0.15rem;
  }
  .champ {
    color: var(--gold);
    font-weight: 700;
  }
  .acts button {
    padding: 0.15rem 0.5rem;
  }
  .error {
    color: #ff8a7a;
  }
</style>
