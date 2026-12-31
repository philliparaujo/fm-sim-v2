<script lang="ts">
  // A player's game log, on his card: each game his team has played, with
  // the opponent, the result (its box score a click away) and his line in
  // the columns for his position (`logCats`), then his season's totals. The
  // playoffs follow under their own totals. A game he missed says so.
  import { shortRound, type LoggedGame, type PlayerLine, type PlayerView, type Session } from "../lib/league";
  import { fmt, logCats } from "../lib/statcols";
  import TeamTag from "./TeamTag.svelte";

  let { session, player, log, onopen }: { session: Session; player: PlayerView; log: LoggedGame[]; onopen: (game: number) => void } = $props();

  const cats = $derived(logCats(player.group, [player.season, player.postseason].filter((l): l is PlayerLine => !!l)));
  const width = $derived(cats.reduce((n, c) => n + c.cols.length, 0));
  const parts = $derived(
    [
      { label: "Season", games: log.filter((g) => g.round === null), total: player.season },
      { label: "Playoffs", games: log.filter((g) => g.round !== null), total: player.postseason },
    ].filter((p) => p.games.length),
  );
  /** ["W", "W 34\u201327"], from his team's side. */
  function result(g: LoggedGame): [string, string] {
    const [us, them] = g.home === player.team ? g.score : [g.score[1], g.score[0]];
    const how = us > them ? "W" : us < them ? "L" : "T";
    return [how, `${how} ${us}\u2013${them}${g.periods > 4 ? " OT" : ""}`];
  }
</script>

{#snippet cells(line: PlayerLine)}
  {#each cats as c (c.key)}
    {#each c.cols as col, k (col.key)}<td class:first={k === 0}>{fmt(col.get(line), col.digits)}</td>{/each}
  {/each}
{/snippet}

<div class="scroll">
  <table class="stats">
    <thead>
      <tr class="cats">
        <th colspan="3"></th>
        {#each cats as c (c.key)}<th class="first" colspan={c.cols.length}>{c.label}</th>{/each}
      </tr>
      <tr>
        <th>Wk</th><th class="left">Opponent</th><th class="left">Result</th>
        {#each cats as c (c.key)}
          {#each c.cols as col, k (col.key)}<th class:first={k === 0} title={col.title}>{col.label}</th>{/each}
        {/each}
      </tr>
    </thead>
    {#each parts as part (part.label)}
      <tbody>
        {#each part.games as g (g.game)}
          {@const opp = session.teams[g.home === player.team ? g.away : g.home]}
          {@const [how, text] = result(g)}
          <tr class="game" onclick={() => onopen(g.game)}>
            <td title={g.round === null ? undefined : session.state.roundLabels[g.round]}>{g.round === null ? g.week + 1 : shortRound(session.state.roundLabels[g.round])}</td>
            <td class="left"><span class="where">{g.home === player.team ? "vs" : "at"}</span> <TeamTag team={opp} /></td>
            <td class="left"><button class="result {how}" title="Box score">{text}</button></td>
            {#if g.line}
              {@render cells(g.line)}
            {:else}
              <td class="missed" colspan={width}>{g.hurt ? "Out injured" : "Did not play"}</td>
            {/if}
          </tr>
        {/each}
        {#if part.total}
          <tr class="total">
            <td colspan="3">{part.label}, {part.total.games} game{part.total.games === 1 ? "" : "s"}</td>
            {@render cells(part.total)}
          </tr>
        {/if}
      </tbody>
    {/each}
  </table>
</div>

<style>
  .scroll {
    overflow-x: auto;
  }
  .left {
    text-align: left !important;
  }
  .where {
    display: inline-block;
    min-width: 1.2rem;
    color: #666;
  }
  .cats th {
    text-align: left;
    border-bottom: none;
  }
  /* A line between categories. */
  .first {
    border-left: 1px solid #d6cdb3;
  }
  .game {
    cursor: pointer;
  }
  .game:hover {
    background: #ebe4d0;
  }
  .result {
    padding: 0;
    border: 0;
    background: none;
    color: #555;
    font: inherit;
    font-weight: 700;
    cursor: pointer;
  }
  .game:hover .result {
    text-decoration: underline;
  }
  .result.W {
    color: #1d8048;
  }
  .result.L {
    color: #b3202c;
  }
  td.missed {
    text-align: left;
    color: #666;
    font-style: italic;
    border-left: 1px solid #d6cdb3;
  }
  .total td {
    font-weight: 700;
    background: #ebe4d0;
  }
</style>
