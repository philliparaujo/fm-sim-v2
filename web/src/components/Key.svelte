<script lang="ts">
  // What the colors and the abbreviations mean: the OVR badge's tiers (the
  // same cutoffs at every position), and every rating by group with what it
  // does. Opened from the top bar on any page.
  import { PLAIN_TIER, ratings, tierLegend } from "../lib/league";
  import Dialog from "./Dialog.svelte";

  let { onclose }: { onclose: () => void } = $props();

  const groups = new Map<string, ReturnType<typeof ratings>>();
  for (const r of ratings()) groups.set(r.group, [...(groups.get(r.group) ?? []), r]);
  let find = $state("");
  const shown = $derived.by(() => {
    const q = find.trim().toLowerCase();
    return [...groups].map(([g, rs]) => [g, rs.filter((r) => !q || r.abbr.toLowerCase().includes(q) || r.name.toLowerCase().includes(q))] as const).filter(([, rs]) => rs.length);
  });
</script>

<Dialog title="Key" width="56rem" {onclose}>
  <h3 class="bc">OVR colors</h3>
  <p>An OVR means the same at every position, and its color always means the rating: how he compares with every player in the league, not his team's rank.</p>
  <div class="tiers">
    {#each tierLegend() as [label, color] (label)}<span><i style:background={color}></i>{label}</span>{/each}
    <span><i style:background={PLAIN_TIER}></i>Everyone else</span>
  </div>
  <div class="head">
    <h3 class="bc">Ratings</h3>
    <input type="search" placeholder="Find a rating" aria-label="Find a rating" bind:value={find} />
  </div>
  <div class="groups">
    {#each shown as [group, rows] (group)}
      <section>
        <h4 class="bc">{group}</h4>
        <dl>
          {#each rows as r (r.attr)}
            <dt class="bc">{r.abbr}</dt>
            <dd><b>{r.name}</b> <span class="muted">{r.about}</span></dd>
          {/each}
        </dl>
      </section>
    {:else}
      <p class="muted">No rating like that.</p>
    {/each}
  </div>
</Dialog>

<style>
  h3 {
    margin: 0 0 0.3rem;
    font-size: var(--t-md);
    color: var(--gold);
  }
  h4 {
    margin: 0 0 0.2rem;
    font-size: var(--t-md);
  }
  p {
    margin: 0 0 0.5rem;
    font-size: var(--t-sm);
  }
  .tiers {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem 1.2rem;
    margin-bottom: 1rem;
    font-size: var(--t-sm);
  }
  .tiers span {
    display: flex;
    align-items: center;
    gap: 0.4rem;
  }
  .tiers i {
    width: 1.5rem;
    height: 1rem;
    border-radius: 4px;
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 0.5rem;
  }
  .groups {
    columns: 24rem;
    column-gap: 1.5rem;
  }
  section {
    break-inside: avoid;
    margin-bottom: 0.9rem;
  }
  dl {
    display: grid;
    grid-template-columns: 2.8rem 1fr;
    gap: 0.15rem 0.4rem;
    margin: 0;
    font-size: var(--t-sm);
  }
  dt {
    color: var(--gold);
  }
  dd {
    margin: 0;
  }
</style>
