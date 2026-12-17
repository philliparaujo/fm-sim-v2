<script lang="ts">
  // Around the league: standings by division, every player's and team's
  // stats, the schedule and scores (any game's box score), the stat
  // leaders, the playoff bracket and the awards.
  import BoxScore from "../components/BoxScore.svelte";
  import Ovr from "../components/Ovr.svelte";
  import PlayerDetail from "../components/PlayerDetail.svelte";
  import StatsTables from "../components/StatsTables.svelte";
  import { after, ink, parse, record, statLine, type Awards, type GameResult, type PlayerLine, type Schedule, type Session, type Standing } from "../lib/league";

  let { session, rev }: { session: Session; rev: number } = $props();

  type Tab = "standings" | "stats" | "schedule" | "leaders" | "playoffs" | "awards";
  let tab = $state<Tab>("standings");
  let mineOnly = $state(false);
  let open = $state<number | null>(null);
  let detail = $state<number | null>(null);

  type Score = [number, number | null, number, number, [number, number]];
  const st = $derived(after(rev, () => session.state));
  const standings = $derived(after(rev, () => parse<Standing[]>(session.league.standings())));
  const schedule = $derived(after(rev, () => parse<Schedule>(session.league.schedule())));
  const scores = $derived(after(rev, () => parse<Score[]>(session.league.scores())));
  const leaders = $derived(after(rev, () => parse<Record<string, [number, number][]>>(session.league.leaders(5))));
  const awards = $derived(after(rev, () => parse<Awards | null>(session.league.awards())));
  const openGame = $derived(open === null ? null : parse<GameResult>(session.league.game(open)));
  const seasonLines = $derived(after(rev, () => new Map(parse<PlayerLine[]>(session.league.seasonLines(false)).map((l) => [l.id, l]))));
  const detailTeam = $derived(detail === null ? null : session.teams[session.names[String(detail)]?.[3] ?? -1] ?? null);
  /** Playoff games by round: the semifinals, then the final. */
  const bracket = $derived([0, 1].map((round) => playoffGames.filter(([s]) => s[1] === round)));

  const weeks = $derived.by(() => {
    const by = new Map<number, { home: number; away: number; result: number | null }[]>();
    for (const g of schedule.games) {
      if (mineOnly && g.home !== session.human && g.away !== session.human) continue;
      const result = scores.findIndex((s) => s[1] === null && s[0] === g.week && s[2] === g.home && s[3] === g.away);
      const list = by.get(g.week) ?? [];
      list.push({ home: g.home, away: g.away, result: result >= 0 ? result : null });
      by.set(g.week, list);
    }
    return [...by.entries()].sort((a, z) => a[0] - z[0]);
  });
  const playoffGames = $derived(scores.map((s, i) => [s, i] as const).filter(([s]) => s[1] !== null));

  const AWARDS: [keyof Omit<Awards, "all_league">, string][] = [
    ["mvp", "Most Valuable Player"],
    ["offensive_player", "Offensive Player of the Year"],
    ["defensive_player", "Defensive Player of the Year"],
  ];
  const fmt = (label: string, v: number) => (label === "Passer rating" || label === "Punt average" ? v.toFixed(1) : String(Math.round(v)));
</script>

<div class="league table">
  <div class="tabs">
    {#each [["standings", "Standings"], ["stats", "Stats"], ["leaders", "Leaders"], ["schedule", "Schedule"], ["playoffs", "Playoffs"], ["awards", "Awards"]] as [k, label] (k)}
      <button class:active={tab === k} onclick={() => (tab = k as Tab)}>{label}</button>
    {/each}
  </div>

  {#if tab === "standings"}
    <div class="divs">
      {#each schedule.divisions as _, d (d)}
        <section class="felt-panel">
          <h2 class="bc">Division {d + 1}</h2>
          <table class="stats">
            <thead><tr><th>Team</th><th>W-L-T</th><th>OVR</th><th>OFF</th><th>DEF</th><th>Div</th><th>PF</th><th>PA</th><th>Diff</th><th>Strk</th></tr></thead>
            <tbody>
              {#each standings.filter((s) => s.division === d) as s (s.team)}
                {@const team = session.teams[s.team]}
                <tr class:me={s.team === session.human}>
                  <td><span class="chip" style:background={team.colors[0]}></span>{team.name}{st.seeds.includes(s.team) ? ` (${st.seeds.indexOf(s.team) + 1})` : ""}</td>
                  <td>{record([s.wins, s.losses, s.ties])}</td>
                  <td><Ovr ovr={team.ovr.overall} size="0.8rem" /></td>
                  <td>{team.ovr.offense}</td>
                  <td>{team.ovr.defense}</td>
                  <td>{record([s.division_wins, s.division_losses, s.division_ties])}</td>
                  <td>{s.points_for}</td>
                  <td>{s.points_against}</td>
                  <td>{s.points_for - s.points_against > 0 ? "+" : ""}{s.points_for - s.points_against}</td>
                  <td class="streak" class:hot={s.streak[0] === "W" && +s.streak.slice(1) >= 3} class:cold={s.streak[0] === "L" && +s.streak.slice(1) >= 3}>{s.streak || "–"}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </section>
      {/each}
    </div>
    <p class="muted small">Ties break on head-to-head, point differential, then a coin. Division winners and the best other team make the playoffs (seeds in brackets).</p>
  {:else if tab === "stats"}
    <StatsTables {session} {rev} />
  {:else if tab === "schedule"}
    <label class="small"><input type="checkbox" bind:checked={mineOnly} /> Only my games</label>
    <div class="weeks">
      {#each weeks as [w, games] (w)}
        <section class="felt-panel">
          <h3 class="bc">Week {w + 1}</h3>
          {#each games as g (g.home)}
            {@const s = g.result === null ? null : scores[g.result]}
            {@const [hc, ac] = session.colors(g.home, g.away)}
            <button class="game" disabled={g.result === null} onclick={() => (open = g.result)}>
              <span class="t" style:background={ac} style:color={ink(ac)}>{session.teams[g.away].abbr}</span>
              {s ? s[4][1] : ""}
              <span class="muted">at</span>
              <span class="t" style:background={hc} style:color={ink(hc)}>{session.teams[g.home].abbr}</span>
              {s ? s[4][0] : ""}
              {#if session.divisional(g.home, g.away)}<span class="div-tag" title="Division game">DIV</span>{/if}
            </button>
          {/each}
        </section>
      {/each}
    </div>
  {:else if tab === "leaders"}
    <div class="leaders">
      {#each Object.entries(leaders) as [label, list] (label)}
        <section class="felt-panel">
          <h3 class="bc">{label}</h3>
          {#each list as [id, v], k (id)}
            {@const o = session.ovr(id)}
            <div class="leader" class:me={session.names[String(id)]?.[3] === session.human}>
              <span class="muted">{k + 1}.</span> {session.tag(id)}
              {#if o}<Ovr ovr={o.ovr} pct={o.pct} size="0.7rem" />{/if}
              <b>{fmt(label, v)}</b>
            </div>
          {:else}
            <div class="muted">No one yet.</div>
          {/each}
        </section>
      {/each}
    </div>
  {:else if tab === "playoffs"}
    {#if st.seeds.length}
      <div class="bracket">
        <section class="felt-panel">
          <h2 class="bc">Seeds</h2>
          {#each st.seeds as s, k (s)}
            {@const t = session.teams[s]}
            <div class="seed" class:me={s === session.human}>
              <b class="bc">{k + 1}</b>
              <span class="t" style:background={t.colors[0]} style:color={ink(t.colors[0])}>{t.abbr}</span>
              {t.name}
              <span class="muted">{record(t.record)}</span>
              <Ovr ovr={t.ovr.overall} size="0.75rem" />
            </div>
          {/each}
        </section>
        {#each bracket as games, round (round)}
          <section class="felt-panel">
            <h2 class="bc">{round === 0 ? "Semifinals" : "Final"}</h2>
            {#each games as [s, i] (i)}
              {@const winner = s[4][0] > s[4][1] ? s[2] : s[3]}
              <button class="matchup" onclick={() => (open = i)}>
                {#each [[s[3], s[4][1]], [s[2], s[4][0]]] as [team, pts] (team)}
                  {@const t = session.teams[team]}
                  <span class="side" class:won={team === winner}>
                    <span class="t" style:background={t.colors[0]} style:color={ink(t.colors[0])}>{t.abbr}</span>
                    <span>{t.name} <span class="muted small">({st.seeds.indexOf(team) + 1})</span></span>
                    <b>{pts}</b>
                  </span>
                {/each}
                <span class="muted small">Box score</span>
              </button>
            {:else}
              <p class="muted">{round === 0 ? "The playoffs haven't started." : "Waiting on the semifinals."}</p>
            {/each}
          </section>
        {/each}
        <section class="felt-panel">
          <h2 class="bc">Champion</h2>
          {#if st.champion !== null}
            <p class="champ bc">🏆 {session.teams[st.champion].name}</p>
          {:else}
            <p class="muted">To be decided.</p>
          {/if}
        </section>
      </div>
    {:else}
      <section class="felt-panel">
        <p class="muted">Seeds are set when the regular season ends: the {schedule.divisions.length} division winners, then the best other team.</p>
      </section>
    {/if}
  {:else if tab === "awards"}
    {#if awards}
      <div class="awards">
        {#each AWARDS as [k, label] (k)}
          {@const id = awards[k]}
          <section class="felt-panel award">
            <h3 class="bc">{label}</h3>
            {#if id !== null}
              {@render player(id, true)}
            {:else}
              <span class="muted">—</span>
            {/if}
          </section>
        {/each}
      </div>
      <h2 class="bc all">All-League</h2>
      <div class="all-league">
        {#each awards.all_league as [slot, id] (slot + id)}
          <div class="felt-panel slot">
            <span class="pos bc">{slot}</span>
            {@render player(id, false)}
          </div>
        {/each}
      </div>
    {:else}
      <section class="felt-panel"><p class="muted">Awards are handed out when the season ends.</p></section>
    {/if}
  {/if}
</div>

{#snippet player(id: number, big: boolean)}
  {@const n = session.names[String(id)]}
  {@const t = n ? session.teams[n[3]] : null}
  {@const l = seasonLines.get(id)}
  <button class="who" class:big class:me={n?.[3] === session.human} onclick={() => (detail = id)}>
    <span class="top">
      {#if t}<span class="t" style:background={t.colors[0]} style:color={ink(t.colors[0])}>{t.abbr}</span>{/if}
      <b>{n?.[0] ?? `#${id}`}</b>
      <span class="muted">{n?.[2] ?? ""}</span>
      {#if n}<Ovr ovr={n[4]} pct={n[5]} size="0.75rem" />{/if}
    </span>
    {#if l}<span class="line muted">{statLine(l) || `${l.games} games`}</span>{/if}
  </button>
{/snippet}

{#if detail !== null}
  <PlayerDetail league={session.league} id={detail} colors={detailTeam?.colors} teamName={detailTeam?.name ?? ""} onclose={() => (detail = null)} />
{/if}

{#if openGame}
  <div class="scrim" role="presentation" onclick={() => (open = null)}>
    <div class="sheet" role="dialog" aria-modal="true" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && (open = null)}>
      <button class="close" onclick={() => (open = null)}>✕</button>
      <BoxScore {session} teams={[openGame.home, openGame.away]} score={openGame.score} stats={openGame.stats} players={openGame.players} />
    </div>
  </div>
{/if}

<style>
  .league {
    min-height: 100%;
  }
  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    margin-bottom: 0.9rem;
  }
  h2 {
    margin: 0 0 0.5rem;
    color: var(--gold);
    font-size: 1.05rem;
  }
  h3 {
    margin: 0 0 0.35rem;
    color: var(--gold);
    font-size: 0.95rem;
  }
  .divs,
  .weeks,
  .leaders {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(31rem, 100%), 1fr));
    gap: 0.9rem;
  }
  .divs section {
    overflow-x: auto;
  }
  .bracket {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(17rem, 100%), 1fr));
    gap: 0.9rem;
    align-items: start;
  }
  .seed {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    padding: 0.2rem 0;
  }
  .seed .muted {
    margin-left: auto;
  }
  .seed.me,
  .who.me b {
    color: var(--gold);
  }
  .matchup {
    display: grid;
    gap: 0.25rem;
    width: 100%;
    margin-bottom: 0.6rem;
    padding: 0.5rem;
    background: rgba(0, 0, 0, 0.25);
    text-align: left;
  }
  .matchup .side {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    opacity: 0.7;
  }
  .matchup .side.won {
    opacity: 1;
    font-weight: 700;
  }
  .matchup .side b {
    margin-left: auto;
    font-size: 1.1rem;
  }
  .awards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(17rem, 100%), 1fr));
    gap: 0.7rem;
  }
  .award h3 {
    margin-bottom: 0.4rem;
  }
  h2.all {
    margin-top: 1rem;
  }
  .all-league {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(19rem, 100%), 1fr));
    gap: 0.4rem;
  }
  .slot {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.35rem 0.6rem;
  }
  .slot .pos {
    min-width: 1.8rem;
    color: var(--gold);
  }
  .who {
    display: grid;
    gap: 0.15rem;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
    min-width: 0;
  }
  .who .top {
    display: flex;
    align-items: center;
    gap: 0.35rem;
  }
  .who.big .top b {
    font-size: 1.05rem;
  }
  .who .line {
    font-size: 0.78rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .who:hover b {
    text-decoration: underline;
  }
  .weeks,
  .leaders {
    grid-template-columns: repeat(auto-fill, minmax(min(16rem, 100%), 1fr));
  }
  .chip {
    display: inline-block;
    width: 0.65rem;
    height: 0.65rem;
    border-radius: 2px;
    margin-right: 0.35rem;
  }
  tr.me td,
  .leader.me {
    color: var(--gold);
    font-weight: 700;
  }
  .game {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    width: 100%;
    margin-bottom: 0.25rem;
    background: rgba(0, 0, 0, 0.25);
    font-variant-numeric: tabular-nums;
  }
  .game:disabled {
    opacity: 0.85;
  }
  .t {
    padding: 0 0.3rem;
    min-width: 2.6rem;
    text-align: center;
    border-radius: 2px;
    font-weight: 700;
  }
  .leader {
    display: flex;
    gap: 0.35rem;
    font-size: 0.85rem;
    padding: 0.1rem 0;
  }
  .leader b {
    margin-left: auto;
  }
  td.streak.hot {
    color: #7fe0a0;
  }
  td.streak.cold {
    color: #f08a7a;
  }
  .champ {
    font-size: 1.5rem;
    color: var(--gold);
  }
  .small {
    font-size: 0.8rem;
  }
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 50;
    background: rgba(0, 0, 0, 0.6);
    overflow: auto;
    padding: 1rem;
  }
  .sheet {
    max-width: 52rem;
    margin: 0 auto;
    padding: 1rem;
    background: #111713;
    border-top: 4px solid var(--gold);
  }
  .close {
    float: right;
  }
</style>
