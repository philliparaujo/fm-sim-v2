<script lang="ts">
  // The broadcast score bug, the same on a live game and a saved play: each
  // side in the colors it wore (away first), its record (or playoff seed)
  // under the abbreviation, timeouts, the score, who has the ball; then the
  // clock and the down and distance. Your team is marked YOU.
  import { ink, type Team } from "../lib/league";

  type Props = {
    /** [home, away]. */
    teams: [Team, Team];
    colors: [string, string];
    score: [number, number];
    period: number;
    clock: number;
    /** Shows FINAL instead of the clock. */
    final?: boolean;
    situation?: string;
    /** [home, away] timeouts left; leave out to hide them. */
    timeouts?: [number, number];
    /** 0 or 1, the side with the ball. */
    possession?: number | null;
    /** Under each abbreviation: [home, away]. */
    subs?: [string, string];
    human?: number;
  };
  let { teams, colors, score, period, clock, final = false, situation = "", timeouts, possession = null, subs = ["", ""], human = -1 }: Props = $props();

  const periodLabel = (p: number) => (p <= 4 ? ["1ST", "2ND", "3RD", "4TH"][p - 1] : p === 5 ? "OT" : `${p - 4}OT`);
  const clockLabel = (s: number) => {
    const n = Math.max(0, Math.ceil(s));
    return `${Math.floor(n / 60)}:${String(n % 60).padStart(2, "0")}`;
  };
</script>

<div class="bug bc">
  {#each [1, 0] as k (k)}
    <div class="side" class:mine={teams[k].id === human} style:background={colors[k]} style:color={ink(colors[k])}>
      {#if teams[k].id === human}<span class="you" title="Your team">YOU</span>{/if}
      <span class="name">
        <span class="abbr">{teams[k].abbr}</span>
        {#if subs[k]}<span class="rec">{subs[k]}</span>{/if}
      </span>
      {#if timeouts}
        <span class="tos">
          {#each [0, 1, 2] as n (n)}<i class:used={n >= timeouts[k]}></i>{/each}
        </span>
      {/if}
      <span class="pts">{score[k]}</span>
      {#if possession === k && !final}<span class="ball">◆</span>{/if}
    </div>
  {/each}
  <div class="clock">
    {#if final}FINAL{:else}{periodLabel(period)} <b>{clockLabel(clock)}</b>{/if}
  </div>
  {#if !final && situation}<div class="down">{situation}</div>{/if}
</div>

<style>
  .bug {
    position: absolute;
    left: 50%;
    bottom: 0.8rem;
    transform: translateX(-50%);
    display: flex;
    align-items: stretch;
    background: #111;
    box-shadow: 0 4px 14px #000a;
    font-size: var(--t-lg);
    white-space: nowrap;
  }
  .side {
    position: relative;
    display: flex;
    align-items: center;
    gap: 0.45rem;
    padding: 0.25rem 0.7rem;
    min-width: 7.5rem;
  }
  .name {
    display: flex;
    flex-direction: column;
    line-height: 1.05;
  }
  .abbr {
    font-size: var(--t-xl);
    font-weight: 800;
  }
  .rec {
    font-size: var(--t-xs);
    font-weight: 600;
    opacity: 0.85;
    white-space: nowrap;
  }
  .pts {
    margin-left: auto;
    font-size: var(--t-2xl);
    font-weight: 800;
    min-width: 1.6rem;
    text-align: right;
  }
  .side.mine {
    box-shadow: inset 0 -4px 0 var(--gold);
  }
  .you {
    position: absolute;
    left: 50%;
    top: -1.25rem;
    transform: translateX(-50%);
    padding: 0 0.5rem;
    background: var(--gold);
    color: #111;
    font-size: var(--t-sm);
    font-weight: 800;
    letter-spacing: 0.08em;
    line-height: 1.25rem;
    border-radius: 3px 3px 0 0;
  }
  .ball {
    position: absolute;
    left: 0.15rem;
    top: 0.05rem;
    font-size: var(--t-xs);
    color: var(--gold);
  }
  .tos {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .tos i {
    display: block;
    width: 0.8rem;
    height: 3px;
    background: currentColor;
  }
  .tos i.used {
    opacity: 0.2;
  }
  .clock {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    padding: 0 0.8rem;
    background: #1d2420;
    color: #fff;
  }
  .down {
    display: flex;
    align-items: center;
    padding: 0 0.8rem;
    background: var(--gold);
    color: #111;
    font-weight: 700;
  }
  @media (max-width: 640px) {
    .bug {
      font-size: var(--t-md);
      bottom: 0.4rem;
    }
    .side {
      min-width: 5.2rem;
      padding: 0.2rem 0.45rem;
    }
    .abbr {
      font-size: var(--t-md);
    }
    .pts {
      font-size: var(--t-xl);
    }
    .down {
      display: none;
    }
  }
</style>
