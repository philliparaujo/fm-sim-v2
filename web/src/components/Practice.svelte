<script lang="ts">
  // What a week of practice did for your team: who grew and in what, moves
  // learned, and who got hurt.
  import { ratings, type PracticeReport, type Session } from "../lib/league";
  import Ovr from "./Ovr.svelte";

  let { session, report, onplayer }: { session: Session; report: PracticeReport; onplayer: (id: number) => void } = $props();

  const names = new Map(ratings().map((r) => [r.attr, r.name]));
  const total = (g: PracticeReport["growth"][number]) => g.attrs.reduce((s, x) => s + x[1], 0);
  const growth = $derived([...report.growth].sort((a, b) => b.ovr[1] - b.ovr[0] - (a.ovr[1] - a.ovr[0]) || total(b) - total(a)));
</script>

{#each report.hurt as id (id)}
  <p class="bad">{session.tag(id)} was hurt in practice: out that week.</p>
{/each}
{#each report.moves as [id, move] (id + move)}
  <p class="good">{session.name(id)} learned the {move.toLowerCase()}.</p>
{/each}
{#each growth as g (g.id)}
  <button class="grow" onclick={() => onplayer(g.id)}>
    <span>{session.names[String(g.id)]?.[2]} {session.name(g.id)}</span>
    <span class="gains muted">{g.attrs.map(([a, d]) => `+${(d * 100).toFixed(1)} ${names.get(a) ?? a}`).join(", ")}</span>
    <span class="ovrs">
      {#if g.ovr[1] > g.ovr[0]}<b class="good">+{g.ovr[1] - g.ovr[0]}</b>{/if}
      <Ovr ovr={g.ovr[1]} size="0.8rem" />
    </span>
  </button>
{:else}
  <p class="muted">Nobody grew: training had no focus.</p>
{/each}

<style>
  p {
    margin: 0.2rem 0;
  }
  .grow {
    display: grid;
    grid-template-columns: minmax(9rem, 13rem) 1fr auto;
    gap: 0.6rem;
    align-items: center;
    width: 100%;
    padding: 0.2rem;
    text-align: left;
    background: none;
    border: none;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 0;
  }
  .grow:hover {
    background: rgba(255, 255, 255, 0.06);
  }
  .ovrs {
    white-space: nowrap;
  }
  .good {
    color: #9be89b;
  }
  .bad {
    color: #ff9a8a;
  }
</style>
