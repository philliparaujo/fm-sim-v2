<script lang="ts">
  // A played game's box score in a dialog: from its index in the league's
  // results (`League.game`), or the game itself (one played ahead of its
  // week, which isn't among them yet).
  import BoxScore from "./BoxScore.svelte";
  import Dialog from "./Dialog.svelte";
  import { parse, type GameResult, type Session } from "../lib/league";

  let { session, game, onclose }: { session: Session; game: number | GameResult; onclose: () => void } = $props();
  const g = $derived(typeof game === "number" ? parse<GameResult>(session.league.game(game)) : game);
  const when = $derived(g.round === null ? `Week ${g.week + 1}` : session.state.roundLabels[g.round]);
</script>

<Dialog title="{when}: {session.teams[g.away].name} at {session.teams[g.home].name}" width="50rem" {onclose}>
  <BoxScore {session} teams={[g.home, g.away]} score={g.score} stats={g.stats} players={g.players} />
</Dialog>
