<script lang="ts">
  // Title: continue a saved run, start a new one (seed, team, and the
  // league's settings: its size, the season's length, the playoff bracket,
  // the draft's length, injuries, fatigue) or watch one without a team,
  // and the hall of fame (P5).
  import { onMount } from "svelte";
  import AudioControls from "../components/AudioControls.svelte";
  import Confirm from "../components/Confirm.svelte";
  import Ovr from "../components/Ovr.svelte";
  import TeamLogo from "../components/TeamLogo.svelte";
  import { League, Session, ink, parse, type Team } from "../lib/league";
  import { deleteRun, listHall, listRuns, loadRun, newSlot, removeHall, type HallEntry, type RunSlot } from "../lib/store";

  let { onstart }: { onstart: (s: Session) => void } = $props();

  let runs = $state<Omit<RunSlot, "data">[]>([]);
  let hall = $state<HallEntry[]>([]);
  let error = $state("");
  let seed = $state(Math.floor(Math.random() * 1_000_000));
  let teams = $state<Team[]>([]);
  let pick = $state<number | null>(null);
  let injuries = $state(true);
  let fatigue = $state(true);
  const options = parse<{
    teams: number[];
    rounds: number[];
    games: number[];
    standard: [number, number];
    emptyRounds: number;
    byTeams: Record<string, [games: number, playoffs: number, brackets: number[]]>;
  }>(League.leagueOptions());
  let size = $state(options.standard[0]);
  let rounds = $state(options.standard[1]);
  /** Start every team with nobody and draft whole rosters. */
  let empty = $state(false);
  // 0: the standard for the league's size.
  let games = $state(0);
  let playoffs = $state(0);
  const standardGames = $derived(options.byTeams[size]?.[0] ?? 14);
  const standardPlayoffs = $derived(options.byTeams[size]?.[1] ?? 4);
  const playoffChoices = $derived(options.byTeams[size]?.[2] ?? []);
  let busy = $state(false);

  async function refresh() {
    try {
      [runs, hall] = await Promise.all([listRuns(), listHall()]);
    } catch (e) {
      error = `Saves are unavailable: ${String(e)}`;
    }
  }

  function preview() {
    if (!playoffChoices.includes(playoffs)) playoffs = 0;
    const l = League.create(BigInt(Math.max(0, Math.floor(seed))), -1, size, rounds, games, playoffs, empty);
    teams = parse<Team[]>(l.teams());
    l.free();
    pick = null;
  }

  /** A new run: with the picked team, or (`spectate`) none, every team the CPU's. */
  async function begin(spectate = false) {
    if (pick === null && !spectate) return;
    busy = true;
    try {
      const s = Math.max(0, Math.floor(seed));
      const league = League.create(BigInt(s), spectate ? -1 : (pick ?? -1), size, rounds, games, playoffs, empty);
      league.setInjuries(injuries);
      league.setFatigue(fatigue);
      const session = new Session(league, await newSlot(), s);
      await session.save();
      onstart(session);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function resume(id: number) {
    error = "";
    try {
      const slot = await loadRun(id);
      if (!slot) throw new Error("that save is gone");
      onstart(new Session(League.load(slot.data), slot.id, slot.seed));
    } catch (e) {
      error = `Can't load that run: ${e instanceof Error ? e.message : String(e)}`;
    }
  }

  /** What's about to be deleted, waiting for a yes. */
  let asking = $state<{ title: string; what: string; yes: string; act: () => Promise<void> } | null>(null);
  const ask = (title: string, what: string, yes: string, act: () => Promise<void>) => {
    asking = {
      title,
      what,
      yes,
      act: async () => {
        await act();
        await refresh();
      },
    };
  };
  const remove = (id: number, name: string) => ask("Delete this run?", `Your season with ${name} goes for good.`, "Delete the run", () => deleteRun(id));
  const removeAll = () =>
    ask("Delete every saved run?", `All ${runs.length} go for good.`, `Delete all ${runs.length}`, async () => {
      for (const r of runs) await deleteRun(r.id);
    });
  const forget = (id: number | undefined, name: string) => {
    if (id !== undefined) ask("Remove this season?", `The ${name} season leaves the hall of fame for good.`, "Remove it", () => removeHall(id));
  };
  const forgetAll = () => ask("Clear the hall of fame?", `All ${hall.length} seasons go for good.`, `Clear all ${hall.length}`, () => removeHall());

  onMount(() => {
    void refresh();
    preview();
  });
</script>

<div class="title table">
  <header>
    <div class="sound"><AudioControls /></div>
    <h1 class="bc">FM <span>SIM</span></h1>
  </header>

  {#if error}<p class="error">{error}</p>{/if}

  <div class="cols">
    <section class="felt-panel">
      <h2 class="bc">New run</h2>
      <div class="row">
        <label>League seed <input type="number" min="0" bind:value={seed} onchange={preview} /></label>
        <button
          onclick={() => {
            seed = Math.floor(Math.random() * 1_000_000);
            preview();
          }}>New league</button
        >
      </div>
      <div class="row settings">
        <label
          >Teams
          <select bind:value={size} onchange={preview}>
            {#each options.teams as n (n)}<option value={n}>{n} ({n >= 32 ? "2 conferences, " : ""}{n / 4} divisions)</option>{/each}
          </select>
        </label>
        <label
          >Season
          <select bind:value={games} onchange={preview}>
            <option value={0}>{standardGames} games (standard)</option>
            {#each options.games.filter((n) => n !== standardGames) as n (n)}<option value={n}>{n} games</option>{/each}
          </select>
        </label>
        <label
          >Playoffs
          <select bind:value={playoffs} onchange={preview}>
            <option value={0}>{standardPlayoffs} teams (standard)</option>
            {#each playoffChoices.filter((n) => n !== standardPlayoffs) as n (n)}<option value={n}>{n} teams</option>{/each}
          </select>
        </label>
        <label
          >Draft
          <select bind:value={rounds} onchange={preview}>
            {#each options.rounds as n (n)}<option value={n}>{n + (empty ? options.emptyRounds : 0)} rounds</option>{/each}
          </select>
        </label>
        <label class="check" title="Every team starts with nobody: the players who would have been on rosters go in the draft pool, and you draft your whole team."
          ><input type="checkbox" bind:checked={empty} onchange={preview} /> Empty rosters</label
        >
        <label class="check" title="Players get hurt in games and practice, and miss games."><input type="checkbox" bind:checked={injuries} /> Injuries</label>
        <label class="check" title="Players tire over a game and backups rotate in; off, starters play every snap at full strength."
          ><input type="checkbox" bind:checked={fatigue} /> Fatigue and rotation</label
        >
      </div>
      <div class="teams">
        {#each teams as t (t.id)}
          <button
            class="pennant"
            class:chosen={pick === t.id}
            style:background={t.colors[0]}
            style:color={ink(t.colors[0])}
            style:border-color={t.colors[1]}
            onclick={() => (pick = t.id)}
          >
            <span class="crest"><TeamLogo team={t} /><b class="bc">{t.abbr}</b>{#if !empty}<span class="ovr" title="Before the draft"><Ovr ovr={t.strength} size="0.95rem" /></span>{/if}</span>
            <span>{t.name}</span>
          </button>
        {/each}
      </div>
      <div class="row starts">
        <button class="primary go" disabled={pick === null || busy} onclick={() => begin()}>
          {pick === null ? "Pick a team" : `Start with the ${teams[pick]?.name}`}
        </button>
        <button class="go watch" disabled={busy} onclick={() => begin(true)} title="Every team is the CPU's: watch the draft and the season, any game you like">
          Watch a season without a team
        </button>
      </div>
    </section>

    <div class="side">
      <section class="felt-panel">
        <h2 class="bc hall-head">
          Continue
          {#if runs.length}<button class="clear" onclick={removeAll}>Clear all</button>{/if}
        </h2>
        {#each runs as r (r.id)}
          <div class="run" title="Seed {r.seed}, saved {new Date(r.updated).toLocaleDateString()}">
            <i style:background="linear-gradient(135deg, {r.colors[0]} 50%, {r.colors[1]} 50%)"></i>
            <div>
              <b>{r.teamName}</b> {@render leagueSize(r.teams)}
              <div class="muted small">
                {r.label}{r.record ? ` · ${r.record[0]}-${r.record[1]}${r.record[2] ? `-${r.record[2]}` : ""}` : ""}
              </div>
            </div>
            <button class="primary" onclick={() => resume(r.id)}>Continue</button>
            <button onclick={() => remove(r.id, r.teamName)} aria-label="Delete run">✕</button>
          </div>
        {:else}
          <p class="muted small">No saved runs yet.</p>
        {/each}
      </section>

      <section class="felt-panel">
        <h2 class="bc hall-head">
          Hall of fame
          {#if hall.length}<button class="clear" onclick={forgetAll}>Clear all</button>{/if}
        </h2>
        {#each hall as h (h.id)}
          <div class="hall" title="Seed {h.seed}, finished {new Date(h.date).toLocaleDateString()}">
            <i style:background="linear-gradient(135deg, {h.colors[0]} 50%, {h.colors[1]} 50%)"></i>
            <div>
              <b>{h.teamName}</b> <span class="muted">{h.record}</span> {@render leagueSize(h.teams)}
              <div class="finish" class:champ={h.finish === "Champions"}>{h.finish}{h.finish === "Champions" ? " 🏆" : ``}</div>
              {#if h.honors.length}<div class="muted small" title={h.honors.join("\n")}>{h.honors.length} award{h.honors.length > 1 ? "s" : ""}</div>{/if}
            </div>
            <button onclick={() => forget(h.id, h.teamName)} aria-label="Remove from the hall of fame">✕</button>
          </div>
        {:else}
          <p class="muted small">Finish a season to enter the hall.</p>
        {/each}
      </section>
    </div>
  </div>
</div>

{#snippet leagueSize(n: number | undefined)}
  {#if n}<span class="size">{n} teams</span>{/if}
{/snippet}

{#if asking}
  {@const a = asking}
  <Confirm title={a.title} yes={a.yes} onyes={() => void a.act()} onclose={() => (asking = null)}>{a.what}</Confirm>
{/if}

<style>
  .size {
    padding: 0 0.35rem;
    font-size: var(--t-xs);
    white-space: nowrap;
    border: 1px solid var(--line);
    border-radius: 3px;
  }
  .crest .ovr {
    margin-left: auto;
  }
  .title {
    min-height: 100%;
  }
  header {
    position: relative;
    text-align: center;
    margin-bottom: 1rem;
  }
  .sound {
    position: absolute;
    top: 0;
    right: 0;
  }
  @media (max-width: 640px) {
    .sound {
      position: static;
      display: flex;
      justify-content: flex-end;
    }
  }
  h1 {
    margin: 0.3rem 0 0;
    font-size: clamp(2.6rem, 9vw, 4.5rem);
    letter-spacing: 0.08em;
    color: #fff;
    text-shadow: 0 4px 0 #0008;
  }
  h1 span {
    color: var(--gold);
  }
  h2 {
    margin: 0 0 0.6rem;
    font-size: var(--t-xl);
    color: var(--gold);
  }
  .cols {
    display: grid;
    grid-template-columns: minmax(0, 1.6fr) minmax(0, 1fr);
    gap: 1rem;
    max-width: 78rem;
    margin: 0 auto;
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
    align-items: center;
  }
  .row input[type="number"] {
    width: 7rem;
  }
  .settings {
    margin: 0.5rem 0 0.8rem;
  }
  .check {
    display: flex;
    gap: 0.3rem;
    align-items: center;
  }
  .teams {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(9.5rem, 1fr));
    gap: 0.55rem;
  }
  .pennant {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 0.1rem;
    padding: 0.5rem 0.6rem;
    border: 3px solid;
    border-radius: 6px;
    text-align: left;
    box-shadow: 0 3px 8px rgba(0, 0, 0, 0.4);
  }
  .crest {
    display: flex;
    align-items: center;
    gap: 0.4rem;
  }
  .pennant b {
    font-size: var(--t-2xl);
    line-height: 1;
  }
  .pennant.chosen {
    outline: 3px solid var(--gold);
    outline-offset: 2px;
    transform: translateY(-2px);
  }
  .starts {
    margin-top: 0.9rem;
    gap: 0.5rem;
  }
  .go {
    flex: 2 1 14rem;
    padding: 0.6rem;
    font-size: var(--t-md);
  }
  .go.watch {
    flex: 1 1 10rem;
    font-size: var(--t-md);
  }
  .run,
  .hall {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.4rem 0;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
  }
  .hall {
    align-items: flex-start;
  }
  .run > div,
  .hall > div {
    flex: 1;
    min-width: 0;
  }
  .run i,
  .hall i {
    flex: none;
    width: 1.4rem;
    height: 1.4rem;
    border-radius: 3px;
  }
  .hall-head {
    display: flex;
    align-items: center;
  }
  .hall-head .clear {
    margin-left: auto;
    font-family: inherit;
    font-size: var(--t-xs);
  }
  .finish {
    font-size: var(--t-sm);
  }
  .finish.champ {
    color: var(--gold);
    font-weight: 700;
  }
  .small {
    font-size: var(--t-xs);
  }
  .error {
    color: #ff8a7a;
    text-align: center;
  }
  @media (max-width: 820px) {
    .cols {
      grid-template-columns: 1fr;
    }
  }
</style>
