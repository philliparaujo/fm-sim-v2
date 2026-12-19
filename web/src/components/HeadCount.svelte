<script lang="ts">
  // A position's head count against what the roster wants (`draft::needs`:
  // starters and backups): red when short, green when over, with the cap
  // in the tooltip. The draft's roster box and the roster page share it.
  import type { Need } from "../lib/league";

  let { need, label = true }: { need: Need; label?: boolean } = $props();
  const level = $derived(need.have < need.want ? "short" : need.have > need.want ? "plenty" : "enough");
</script>

<span class="count {level}" title="{need.have} {need.position}: {need.want} recommended (starters and backups), {need.cap} at most">
  <b>{need.have}</b>/{need.want}{label ? ` ${need.position}` : ""}
</span>

<style>
  .count {
    white-space: nowrap;
  }
  .short {
    color: #ff8a7a;
  }
  .plenty {
    color: #7fe08f;
  }
</style>
