<script lang="ts">
  // An OVR as a badge, colored by its tier (its percentile at his position:
  // `tierColor`); a plain badge when the percentile isn't known or is
  // mid-pack.
  import { tierColor } from "../lib/league";

  let { ovr, pct = null, size = "1em" }: { ovr: number; pct?: number | null; size?: string } = $props();
  const tier = $derived(pct === null ? null : tierColor(pct));
</script>

<span class="ovr-badge" style:--tier={tier ?? "#d9d2bd"} style:font-size={size} title={pct === null ? "OVR" : `OVR ${ovr} · better than ${pct}% at his position`}>{ovr}</span>
