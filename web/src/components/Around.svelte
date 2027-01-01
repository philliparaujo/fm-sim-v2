<script lang="ts">
  // Around the league, on the week page: this week's other games, each to
  // watch or to sim on its own before the week is (`League.simGame`; the
  // week then records that result), or every one of last week's scores. A
  // score opens its box score. Earlier weeks are on the schedule page.
  import { after, parse, type GameResult, type LastWeek, type PendingWeek, type Score, type Session } from "../lib/league";
  import { keep } from "../lib/keep.svelte";
  import BoxSheet from "./BoxSheet.svelte";
  import GameLine from "./GameLine.svelte";

  type Props = {
    session: Session;
    rev: number;
    pending: PendingWeek;
    /** This week's other games: [home, away], and its place in the week's. */
    games: (readonly [[number, number], number])[];
    busy: boolean;
    onwatch: (mode: "full" | "key", k: number) => void;
    /** Sims these games of the week alone. */
    onsim: (games: number[]) => void;
    onschedule: () => void;
  };
  let { session, rev, pending, games, busy, onwatch, onsim, onschedule }: Props = $props();

  const ui = keep("around", () => ({ week: "this" as "this" | "last" }));
  const last = $derived(after(rev, () => parse<LastWeek>(session.league.lastWeek())));
  const scores = $derived(
    after(rev, () => parse<Score[]>(session.league.scores()).map((s, i) => [s, i] as const).filter(([s]) => s[0] === last?.week && s[1] === last?.round)),
  );
  const week = $derived(!last ? "this" : games.length ? ui.week : "last");
  const shown = $derived(new Map((pending?.shown ?? []).map((g) => [g.game, g])));
  const left = $derived(games.filter(([, k]) => !shown.has(k)).map(([, k]) => k));
  let box = $state.raw<number | GameResult | null>(null);
</script>

{#if games.length || last}
  <section class="felt-panel">
    <div class="head">
      <h2 class="bc">Around the league</h2>
      <span class="seg">
        <button class:active={week === "this"} disabled={!games.length} onclick={() => (ui.week = "this")}>This week</button>
        {#if last}<button class:active={week === "last"} onclick={() => (ui.week = "last")}>{last.label} scores</button>{/if}
      </span>
      <span class="end">
        {#if week === "this" && left.length > 1}<button disabled={busy} onclick={() => onsim(left)} title="Plays these games only: yours and the week wait">Sim these {left.length}</button>{/if}
        <button onclick={onschedule} title="Every week's games">Schedule ›</button>
      </span>
    </div>
    <div class="games">
      {#if week === "this"}
        {#each games as [[home, away], k] (k)}
          {@const s = shown.get(k)}
          <GameLine {session} {home} {away} score={s?.score ?? null} records={s ? null : undefined} ot={(s?.periods ?? 4) > 4} division={pending ? pending.round === null : session.state.stage === "Regular"}>
            <button disabled={busy} onclick={() => onwatch("full", k)}>Watch</button>
            <button disabled={busy} onclick={() => onwatch("key", k)}>Key moments</button>
            {#if s}
              <button onclick={() => (box = parse<GameResult>(session.league.simGame(k)))}>Box score</button>
            {:else}
              <button disabled={busy} onclick={() => onsim([k])} title="Just this game, straight to the score">Sim</button>
            {/if}
          </GameLine>
        {/each}
      {:else}
        {#each scores as [s, i] (i)}
          <GameLine {session} home={s[2]} away={s[3]} score={s[4]} records={null} ot={s[5] > 4} division={s[1] === null} onclick={() => (box = i)} />
        {/each}
      {/if}
    </div>
  </section>
{/if}
{#if box !== null}<BoxSheet {session} game={box} onclose={() => (box = null)} />{/if}

<style>
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.3rem 0.9rem;
    margin-bottom: 0.5rem;
  }
  h2 {
    margin: 0;
    font-size: var(--t-lg);
    color: var(--gold);
  }
  .seg,
  .end {
    display: inline-flex;
    flex-wrap: wrap;
    gap: 0.25rem;
  }
  .end {
    margin-left: auto;
  }
  .games {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(24rem, 100%), 1fr));
    gap: 0 0.6rem;
  }
  .games :global(.actions button) {
    padding: 0.15rem 0.35rem;
    white-space: nowrap;
  }
</style>
