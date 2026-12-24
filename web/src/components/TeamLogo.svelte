<script lang="ts">
  // A team's logo: its emblem in its second color on a disc of its first.
  import { emblemPath } from "../lib/kit";
  import type { Team } from "../lib/league";

  let { team, size = "2rem" }: { team: Team; size?: string } = $props();
</script>

<svg class="logo" viewBox="0 0 100 100" style:width={size} style:height={size} aria-hidden="true">
  <circle cx="50" cy="50" r="47" fill={team.colors[0]} stroke={team.colors[1]} stroke-width="5" />
  <path d={emblemPath(team.emblem)} transform="translate(21 21) scale(0.58)" fill={team.colors[1]} fill-rule="evenodd" />
</svg>

<style>
  .logo {
    flex: none;
    display: inline-block;
    vertical-align: middle;
  }
</style>
