<script lang="ts">
  // A played game's box score in a dialog, from its index in the league's
  // results (`League.game`).
  import BoxScore from "./BoxScore.svelte";
  import Dialog from "./Dialog.svelte";
  import { parse, type GameResult, type Session } from "../lib/league";

  let { session, game, onclose }: { session: Session; game: number; onclose: () => void } = $props();
  const g = $derived(parse<GameResult>(session.league.game(game)));
  const when = $derived(g.round === null ? `Week ${g.week + 1}` : session.state.roundLabels[g.round]);
</script>

<Dialog title="{when}: {session.teams[g.away].name} at {session.teams[g.home].name}" width="50rem" {onclose}>
  <BoxScore {session} teams={[g.home, g.away]} score={g.score} stats={g.stats} players={g.players} />
</Dialog>
