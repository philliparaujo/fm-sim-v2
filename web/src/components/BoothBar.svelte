<script lang="ts">
  // The commentary's caption: who's talking and what he's saying. A line
  // stays a moment after it's been said, so short ones can be read. A
  // click cuts him off.
  import type { Line } from "../lib/booth/booth";
  import { BOOTH } from "../lib/booth/segments";

  type Props = {
    line: Line;
    /** He's still saying it. */
    talking: boolean;
    /** At the foot of the screen, off the final's score. */
    low?: boolean;
    onskip: () => void;
  };
  let { line, talking, low = false, onskip }: Props = $props();
</script>

<button
  class="booth"
  class:analyst={line.who === 1}
  class:low
  title="Skip this line"
  onclick={onskip}
  onpointerdown={(e) => e.stopPropagation()}
  onpointerup={(e) => e.stopPropagation()}
>
  <span class="name bc">{BOOTH[line.who]}<span class="wave" class:talking aria-hidden="true"><i></i><i></i><i></i></span></span>
  <span class="text" class:loud={line.energy >= 0.8}>{line.text}</span>
</button>

<style>
  .booth {
    --who: var(--gold);
    position: absolute;
    top: 2.9rem;
    left: 50%;
    transform: translateX(-50%);
    z-index: 7;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.1rem;
    width: max-content;
    max-width: min(36rem, 94%);
    padding: 0.3rem 0.9rem 0.4rem;
    color: var(--ink);
    background: rgba(10, 14, 11, 0.82);
    border: 0;
    border-top: 2px solid var(--who);
    border-radius: 0 0 4px 4px;
    box-shadow: 0 3px 10px #0008;
  }
  .booth.analyst {
    --who: #7fc4e8;
  }
  .booth.low {
    top: auto;
    bottom: 0.8rem;
    z-index: 11;
    background: rgba(10, 14, 11, 0.95);
  }
  .name {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    color: var(--who);
    font-size: var(--t-xs);
    letter-spacing: 0.06em;
  }
  .text {
    font-size: var(--t-md);
    line-height: 1.3;
    text-align: center;
    text-wrap: balance;
  }
  .text.loud {
    font-weight: 700;
  }
  .wave {
    display: flex;
    align-items: center;
    gap: 2px;
    height: 0.6rem;
  }
  .wave i {
    width: 2px;
    height: 30%;
    background: var(--who);
  }
  .wave.talking i {
    animation: talk 0.5s ease-in-out infinite alternate;
  }
  .wave i:nth-child(2) {
    animation-delay: -0.2s;
  }
  .wave i:nth-child(3) {
    animation-delay: -0.35s;
  }
  @keyframes talk {
    to {
      height: 100%;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .wave.talking i {
      animation: none;
      height: 70%;
    }
  }
  @media (max-width: 640px) {
    .text {
      font-size: var(--t-sm);
    }
  }
</style>
