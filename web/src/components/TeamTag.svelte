<script lang="ts">
  // A team's abbreviation as a tag in its color, bold (so it never reads as
  // plain text), optionally followed by its name. `color` overrides the
  // team's own (the colors worn in a game, `matchColors`).
  import { ink, type Team } from "../lib/league";

  let { team, color = undefined, name = false, size = undefined }: { team: Team; color?: string; name?: boolean; size?: string } = $props();
  const bg = $derived(color ?? team.colors[0]);
</script>

<span class="team-tag" style:background={bg} style:color={ink(bg)} style:font-size={size} title={team.name}>{team.abbr}</span>{#if name}<span class="team-name">{team.name}</span>{/if}

<style>
  .team-name {
    margin-left: 0.35rem;
  }
</style>
