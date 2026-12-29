<script lang="ts">
  // The strip at the top of the week page: how last week went. Your result
  // and record, your seed if the season ended today and how it moved, the
  // week's top play with a play button, who got hurt, and the box score,
  // every play, every score and practice a click away. A spectator's
  // has the play and the scores.
  import { after, namedSummary, parse, record, shortName, type GameResult, type LastWeek, type SavedPlay, type Score, type Session } from "../lib/league";
  import BoxSheet from "./BoxSheet.svelte";
  import Dialog from "./Dialog.svelte";
  import GameLine from "./GameLine.svelte";
  import PlayItem from "./PlayItem.svelte";
  import Practice from "./Practice.svelte";
  import TeamTag from "./TeamTag.svelte";

  type Props = {
    session: Session;
    rev: number;
    onplays: (i: number) => void;
    onallplays: () => void;
    onplayer: (id: number) => void;
  };
  let { session, rev, onplays, onallplays, onplayer }: Props = $props();

  const last = $derived(after(rev, () => parse<LastWeek>(session.league.lastWeek())));
  const game = $derived(last && last.game !== null ? parse<GameResult>(session.league.game(last.game)) : null);
  const side = $derived(game?.home === session.human ? 0 : 1);
  const verdict = $derived.by(() => {
    if (!game) return "";
    const [us, them] = [game.score[side], game.score[1 - side]];
    return us > them ? "Won" : us < them ? "Lost" : "Tied";
  });
  const scores = $derived(
    after(rev, () => parse<Score[]>(session.league.scores()).map((s, i) => [s, i] as const).filter(([s]) => s[0] === last?.week && s[1] === last?.round)),
  );
  const top = $derived(after(rev, () => parse<SavedPlay[]>(session.league.plays()).find((p) => p.latest) ?? null));

  /** Your seed today and which way it moved (nothing while you're out): [text, "up", "down" or ""]. */
  const seed = $derived.by((): [string, string] | null => {
    if (!last || last.round !== null || !session.team) return null;
    const [was, now] = last.seeds;
    if (now === null) return null;
    // Before the first week, the order means nothing.
    if (last.week === 0 || was === now) return [`#${now} seed`, ""];
    return [`#${now} seed`, was === null || now < was ? "up" : "down"];
  });

  const hurt = $derived.by(() => {
    const inGame = (game?.injuries ?? [])
      .filter((i) => i.team === side && i.weeks > 0)
      .map((i) => `${session.names[String(i.id)]?.[2] ?? ""} ${shortName(session.name(i.id))} (${i.weeks} wk${i.weeks > 1 ? "s" : ""})`);
    const atPractice = (last?.report?.hurt ?? []).map((id) => `${session.names[String(id)]?.[2] ?? ""} ${shortName(session.name(id))} (practice)`);
    return [...inGame, ...atPractice].join(", ");
  });

  let sheet = $state<"scores" | "practice" | null>(null);
  let box = $state<number | null>(null);
</script>

{#if last}
  <section class="felt-panel strip" aria-label="Last week">
    <div class="head">
      <h2 class="bc">{last.label}</h2>
      {#if game}
        {@const opp = session.teams[side === 0 ? game.away : game.home]}
        <span class="result bc {verdict.toLowerCase()}">{verdict} {game.score[side]}–{game.score[1 - side]}{game.periods > 4 ? " (OT)" : ""}</span>
        <span>{side === 0 ? "vs" : "at"} <TeamTag team={opp} name /></span>
        <span><b>{record(session.team?.record)}</b></span>
      {/if}
      {#if seed}<span class="seed {seed[1]}">{seed[0]}{seed[1] === "up" ? " ▲" : seed[1] === "down" ? " ▼" : ""}</span>{/if}
      <span class="links">
        {#if last.game !== null}<button onclick={() => (box = last.game)}>Box score</button>{/if}
        {#if top}<button onclick={onallplays}>All plays</button>{/if}
        <button onclick={() => (sheet = "scores")}>Every score</button>
        {#if last.report}<button onclick={() => (sheet = "practice")}>Practice</button>{/if}
      </span>
    </div>
    {#if top}
      <PlayItem
        team={session.teams[top.team]}
        points={top.rating}
        reason="Top play: {top.reason}"
        when="Q{top.record.period} {top.record.clock}"
        summary={namedSummary(session, top.record.summary, top.roles)}
        onclick={() => onplays(top.i)}
      />
    {/if}
    {#if hurt}<p class="hurt"><b>Hurt:</b> {hurt}</p>{/if}
  </section>
{/if}

{#if sheet === "scores" && last}
  <Dialog title="{last.label} scores" width="44rem" onclose={() => (sheet = null)}>
    {#each scores as [s, i] (i)}
      <GameLine {session} home={s[2]} away={s[3]} score={s[4]} records={null} ot={s[5] > 4} division={s[1] === null} onclick={() => (box = i)} />
    {/each}
  </Dialog>
{:else if sheet === "practice" && last?.report}
  <Dialog title="{last.label} practice" width="42rem" onclose={() => (sheet = null)}>
    <Practice {session} report={last.report} {onplayer} />
  </Dialog>
{/if}
{#if box !== null}<BoxSheet {session} game={box} onclose={() => (box = null)} />{/if}

<style>
  .strip {
    display: grid;
    gap: 0.45rem;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.3rem 0.9rem;
  }
  h2 {
    margin: 0;
    font-size: var(--t-lg);
    color: var(--gold);
  }
  .result {
    padding: 0 0.5rem;
    font-size: var(--t-xl);
    border-radius: 4px;
    background: #666;
  }
  .result.won {
    background: #2fbf71;
    color: #111;
  }
  .result.lost {
    background: #b8372b;
  }
  .seed.up {
    color: #9be89b;
  }
  .seed.down {
    color: #ffb0a2;
  }
  .links {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
    margin-left: auto;
  }
  .hurt {
    margin: 0;
    font-size: var(--t-sm);
    color: #ffb0a2;
  }
</style>
