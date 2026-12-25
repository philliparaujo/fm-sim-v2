<script lang="ts">
  // An OVR as a badge, colored by its tier (`tierColor`: OVR means the same
  // rank at every position). `tier` overrides the color (team OVRs go by
  // league rank). Team OVRs come with decimals, for ranking: shown rounded. `pct`, his live percentile, goes in the tooltip.
  import { PLAIN_TIER, tierColor } from "../lib/league";

  let {
    ovr: exact,
    pct = null,
    tier = undefined,
    size = "1em",
  }: { ovr: number; pct?: number | null; tier?: string | null; size?: string } = $props();
  const ovr = $derived(Math.round(exact));
  const color = $derived(tier === undefined ? tierColor(ovr) : tier);
</script>

<span class="ovr-badge" style:--tier={color ?? PLAIN_TIER} style:font-size={size} title={pct === null ? `OVR ${ovr}` : `OVR ${ovr} · better than ${pct}% at his position`}>{ovr}</span>
