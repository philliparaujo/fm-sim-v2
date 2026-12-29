<script lang="ts">
  // One saved play or highlight in a list, the same everywhere (the week's
  // and the season's plays, a game's highlight reel): its rank, the team
  // that made it, why it stood out and when, what happened, its points (how
  // good it was to watch), and ▶.
  import TeamTag from "./TeamTag.svelte";
  import type { Team } from "../lib/league";

  type Props = {
    team: Team;
    /** The colors the team wore, to match the field. */
    color?: string;
    reason: string;
    when: string;
    summary: string;
    rank?: number;
    points?: number;
    active?: boolean;
    onclick: () => void;
  };
  let { team, color = undefined, reason, when, summary, rank = undefined, points = undefined, active = false, onclick }: Props = $props();
</script>

<button class="play-item" class:on={active} class:ranked={rank !== undefined} {onclick}>
  {#if rank !== undefined}<span class="rank bc">{rank}</span>{/if}
  <TeamTag {team} {color} />
  <span class="what">
    <span><b>{reason}</b> <span class="muted">{when}</span></span>
    <small>{summary}</small>
  </span>
  <span class="end">
    {#if points !== undefined}<span class="pts" title="How good it was to watch: yards, scores, takeaways, moves, how long it lasted, and a little for a close finish"><b>{points.toFixed(1)}</b> pts</span>{/if}
    <span class="go">▶</span>
  </span>
</button>

<style>
  .play-item {
    display: grid;
    grid-template-columns: auto 1fr auto;
    gap: 0.45rem;
    align-items: start;
    width: 100%;
    margin-bottom: 0.25rem;
    padding: 0.35rem 0.45rem;
    text-align: left;
    background: rgba(255, 255, 255, 0.03);
  }
  .play-item.ranked {
    grid-template-columns: 1.1rem auto 1fr auto;
  }
  .play-item.on {
    border-color: var(--gold);
    background: rgba(232, 197, 71, 0.12);
  }
  .rank,
  .go {
    color: var(--gold);
  }
  .end {
    display: grid;
    gap: 0.1rem;
    justify-items: end;
  }
  .pts {
    font-size: var(--t-xs);
    color: #c9d2cb;
    white-space: nowrap;
  }
  .pts b {
    color: #fff;
  }
  .what {
    display: grid;
    gap: 0.1rem;
    min-width: 0;
  }
  .what .muted {
    font-size: var(--t-xs);
  }
  small {
    font-size: var(--t-xs);
    color: #c9d2cb;
  }
</style>
