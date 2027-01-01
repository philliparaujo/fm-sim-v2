<script lang="ts">
  // The schedule. Left, one team's season (yours, or any team's by the
  // picker): each week's opponent, where, the result (its box score a click
  // away) and the opponent's record now. Right, every game of the week
  // picked on the left, or stepped to. Once the playoffs start, the bracket
  // is on top.
  import BoxSheet from "../components/BoxSheet.svelte";
  import Bracket from "../components/Bracket.svelte";
  import GameLine from "../components/GameLine.svelte";
  import Ovr from "../components/Ovr.svelte";
  import TeamPicker from "../components/TeamPicker.svelte";
  import TeamTag from "../components/TeamTag.svelte";
  import { keep } from "../lib/keep.svelte";
  import { after, parse, record, shortRound, upcoming, type GameResult, type PendingWeek, type Schedule, type Score, type Session } from "../lib/league";

  let { session, rev }: { session: Session; rev: number } = $props();

  // svelte-ignore state_referenced_locally
  const ui = keep("schedule", () => ({ team: Math.max(0, session.human), picked: null as string | null, at: "" }));
  const team = $derived(ui.team);
  let open = $state.raw<number | GameResult | null>(null);

  const st = $derived(after(rev, () => session.state));
  const schedule = $derived(after(rev, () => parse<Schedule>(session.league.schedule())));
  const scores = $derived(after(rev, () => parse<Score[]>(session.league.scores())));

  /** A game, and its index in the results once it's played. */
  type Game = { home: number; away: number; result: number | null };
  type Week = { key: string; label: string; short: string; games: Game[]; playoff: boolean };
  /** Every week, then the playoff rounds played or being played. */
  const weeks = $derived.by((): Week[] => {
    const played = new Map(scores.map((s, i) => [`${s[1] ?? "w"}-${s[0]}-${s[2]}`, i]));
    const by = new Map<number, Game[]>();
    for (const g of schedule.games) {
      const list = by.get(g.week) ?? [];
      list.push({ home: g.home, away: g.away, result: played.get(`w-${g.week}-${g.home}`) ?? null });
      by.set(g.week, list);
    }
    const out = [...by].sort((a, b) => a[0] - b[0]).map(([w, games]): Week => ({ key: `w${w}`, label: `Week ${w + 1}`, short: `${w + 1}`, games, playoff: false }));
    st.roundLabels.forEach((label, round) => {
      let games: Game[] = scores.flatMap((s, i) => (s[1] === round ? [{ home: s[2], away: s[3], result: i }] : []));
      if (!games.length && round === st.playoffRound) games = upcoming(session).map(([home, away]) => ({ home, away, result: null }));
      if (games.length) out.push({ key: `r${round}`, label, short: shortRound(label), games, playoff: true });
    });
    return out;
  });

  /** The week being played, or the last one. */
  const now = $derived(st.stage === "Playoffs" ? `r${st.playoffRound}` : st.stage === "Done" ? (weeks.at(-1)?.key ?? "") : `w${st.week}`);
  /** The week picked; the next one played goes back to showing it. */
  const picked = $derived(ui.at === now ? ui.picked : null);
  const pick = (key: string | null) => ((ui.picked = key), (ui.at = now));
  /** This week's games already simmed or watched on their own: their scores, by home team. */
  const ahead = $derived(
    after(rev, () => {
      const p = parse<PendingWeek>(session.league.pendingWeek());
      return new Map((p?.shown ?? []).map((g) => [p?.games[g.game][0], g]));
    }),
  );
  const at = $derived(Math.max(0, weeks.findIndex((w) => w.key === (picked ?? now))));
  const week = $derived(weeks[at]);

  const season = $derived(
    weeks
      .map((w) => ({ w, g: w.games.find((g) => g.home === team || g.away === team) ?? null }))
      .filter(({ w, g }) => g !== null || !w.playoff),
  );
  /** "W 34–27", from `team`'s side. */
  function result(g: Game): [string, string] {
    if (g.result === null) return ["", ""];
    const s = scores[g.result];
    const [us, them] = g.home === team ? s[4] : [s[4][1], s[4][0]];
    const how = us > them ? "W" : us < them ? "L" : "T";
    return [how, `${how} ${us}–${them}${s[5] > 4 ? " OT" : ""}`];
  }
</script>

<div class="page table">
  {#if st.seeds.length}
    <div class="playoffs"><Bracket {session} {rev} onopen={(i) => (open = i)} /></div>
  {/if}
  <section class="felt-panel">
    <div class="head">
      <TeamPicker {session} bind:value={ui.team} />
      <b class="bc rec">{record(session.teams[team].record)}</b>
    </div>
    <table class="stats">
      <thead><tr><th>Wk</th><th class="left">Opponent</th><th>Result</th><th class="wide" title="The opponent's record now">Their W-L</th><th class="wide" title="The opponent's OVR now">OVR</th></tr></thead>
      <tbody>
        {#each season as { w, g } (w.key)}
          {@const opp = g ? session.teams[g.home === team ? g.away : g.home] : null}
          <tr class:on={w.key === week?.key} onclick={() => pick(w.key)}>
            <td><button class="link" title={w.playoff ? w.label : undefined} aria-label="Show {w.label}'s games" aria-pressed={w.key === week?.key}>{w.short}</button></td>
            {#if g && opp}
              {@const [how, text] = result(g)}
              <td class="left">
                <span class="where muted">{g.home === team ? "vs" : "at"}</span>
                <TeamTag team={opp} name />{#if !w.playoff && session.divisional(team, opp.id)}<span class="div-tag" title="Division game">DIV</span>{/if}
              </td>
              <td>{#if text}<button class="link {how}" title="Box score" onclick={() => (open = g.result)}>{text}</button>{:else}<span class="muted">–</span>{/if}</td>
              <td class="wide">{record(opp.record)}</td>
              <td class="wide"><Ovr ovr={opp.ovr.overall} size="0.75rem" /></td>
            {:else}
              <td class="left muted" colspan="4">Bye</td>
            {/if}
          </tr>
        {/each}
      </tbody>
    </table>
  </section>

  {#if week}
    <section class="felt-panel">
      <div class="head">
        <button class="step" disabled={at === 0} onclick={() => pick(weeks[at - 1].key)} aria-label="The week before">‹</button>
        <h2 class="bc">{week.label}</h2>
        <button class="step" disabled={at === weeks.length - 1} onclick={() => pick(weeks[at + 1].key)} aria-label="The week after">›</button>
        {#if week.key !== now}<button onclick={() => pick(null)}>{st.stage === "Done" ? "Last game" : "This week"}</button>{/if}
      </div>
      {#each week.games as g (g.home)}
        {@const s = g.result === null ? null : scores[g.result]}
        {@const early = g.result === null && week.key === now ? ahead.get(g.home) : undefined}
        <GameLine
          {session}
          home={g.home}
          away={g.away}
          records={null}
          score={s ? s[4] : (early?.score ?? null)}
          ot={(s ? s[5] : (early?.periods ?? 0)) > 4}
          division={!week.playoff}
          onclick={early ? () => (open = parse<GameResult>(session.league.simGame(early.game))) : g.result === null ? undefined : () => (open = g.result)}
        />
      {/each}
    </section>
  {/if}
</div>

{#if open !== null}<BoxSheet {session} game={open} onclose={() => (open = null)} />{/if}

<style>
  .page {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(30rem, 100%), 1fr));
    gap: 1rem;
    align-content: start;
    align-items: start;
    min-height: 100%;
  }
  .playoffs {
    grid-column: 1 / -1;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
    min-height: 2.4rem;
    margin-bottom: 0.5rem;
  }
  .rec {
    font-size: var(--t-xl);
  }
  h2 {
    margin: 0;
    min-width: 6rem;
    text-align: center;
    font-size: var(--t-xl);
    color: var(--gold);
  }
  .step {
    font-size: var(--t-xl);
    line-height: 1.1;
  }
  .left {
    text-align: left !important;
  }
  .where {
    display: inline-block;
    width: 1.4rem;
  }
  tbody tr {
    cursor: pointer;
  }
  tbody tr:hover td {
    background: rgba(255, 255, 255, 0.05);
  }
  tr.on td {
    background: rgba(244, 239, 225, 0.16);
  }
  @media (max-width: 560px) {
    .wide {
      display: none;
    }
  }
  .W {
    color: #9be89b;
  }
  .L {
    color: #ffb0a2;
  }
</style>
