<script lang="ts">
  // One game, the same everywhere (the week's schedule, the schedule page,
  // results around the league): away at home, each in the colors it wore,
  // with its name where there's room, its record and, once played, its score. The winner's side is
  // bright and marked ▸, the loser's dimmed. Division games and yours are
  // tagged. Clickable when `onclick` is set (a box score); `children` adds
  // buttons at the end (watch).
  import type { Snippet } from "svelte";
  import TeamTag from "./TeamTag.svelte";
  import { record, type Session } from "../lib/league";

  type Props = {
    session: Session;
    home: number;
    away: number;
    /** [home, away], once played. */
    score?: [number, number] | null;
    /** [home, away] records to show; the current ones by default, null for none. */
    records?: [string, string] | null;
    ot?: boolean;
    /** Before the teams ("Wk 3"). */
    label?: string;
    /** Tag division games (the regular season's). */
    division?: boolean;
    active?: boolean;
    onclick?: () => void;
    children?: Snippet;
  };
  let { session, home, away, score = null, records = undefined, ot = false, label = "", division = true, active = false, onclick = undefined, children = undefined }: Props = $props();

  const worn = $derived(session.colors(home, away));
  const recs = $derived(records === null ? null : records ?? [record(session.teams[home]?.record), record(session.teams[away]?.record)]);
  const winner = $derived(score ? (score[0] > score[1] ? home : score[0] < score[1] ? away : -1) : null);
  const mine = $derived(home === session.human || away === session.human);
  /** [team, worn color, record, points], away first. */
  const sides = $derived([
    [away, worn[1], recs?.[1], score?.[1]],
    [home, worn[0], recs?.[0], score?.[0]],
  ] as const);
</script>

{#snippet body()}
  {#if label}<span class="label muted">{label}</span>{/if}
  {#each sides as [team, color, rec, pts], k (k)}
    <span class="side" class:won={winner === team} class:lost={winner !== null && winner !== -1 && winner !== team} class:me={team === session.human}>
      <TeamTag team={session.teams[team]} {color} name />
      {#if rec !== undefined}<small class="rec">{rec}</small>{/if}
      {#if score}<b class="pts">{pts}</b>{/if}
    </span>
    {#if k === 0}<span class="at muted">at</span>{/if}
  {/each}
  {#if ot}<span class="muted small">OT</span>{/if}
  {#if division && session.divisional(home, away)}<span class="div-tag" title="Division game">DIV</span>{/if}
  {#if mine}<span class="you">You</span>{/if}
  {#if children}<span class="actions">{@render children()}</span>{/if}
{/snippet}

<div class="fit">
  {#if onclick}
    <button class="game-line" class:on={active} class:mine {onclick} title="Box score">{@render body()}</button>
  {:else}
    <div class="game-line" class:mine>{@render body()}</div>
  {/if}
</div>

<style>
  /* The names show where there's room for both, in columns. What doesn't fit
     (the buttons, in a narrow column) goes under them. */
  .fit {
    container-type: inline-size;
  }
  .side :global(.team-name) {
    display: none;
  }
  @container (min-width: 46rem) {
    .side {
      flex: 0 1 17rem;
      min-width: 0;
    }
    .side :global(.team-name) {
      display: inline;
      flex: 1;
      min-width: 0;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
  }
  .game-line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.2rem 0.4rem;
    width: 100%;
    margin-bottom: 0.2rem;
    padding: 0.25rem 0.4rem;
    font-variant-numeric: tabular-nums;
    text-align: left;
    background: rgba(0, 0, 0, 0.2);
    border: 1px solid transparent;
    border-radius: 3px;
  }
  button.game-line:hover {
    border-color: rgba(255, 255, 255, 0.2);
  }
  .game-line.on {
    outline: 2px solid var(--gold);
    outline-offset: -2px;
    background: rgba(227, 182, 76, 0.12);
  }
  .label {
    min-width: 2.6rem;
    font-size: var(--t-xs);
  }
  .side {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
  }
  .side.lost {
    opacity: 0.5;
  }
  .side.won .pts {
    color: #fff;
  }
  .side.won .pts::before {
    content: "▸";
    margin-right: 0.15rem;
    color: var(--gold);
  }
  .rec {
    min-width: 2.2rem;
    color: var(--muted);
    font-size: var(--t-xs);
  }
  .pts {
    min-width: 2rem;
    text-align: right;
    color: var(--muted);
  }
  .at {
    font-size: var(--t-sm);
  }
  .small {
    font-size: var(--t-xs);
  }
  .you {
    margin-left: auto;
    font-size: var(--t-xs);
    color: var(--gold);
  }
  .actions {
    display: inline-flex;
    gap: 0.25rem;
    margin-left: auto;
  }
  .you + .actions {
    margin-left: 0.4rem;
  }
</style>
