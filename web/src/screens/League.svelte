<script lang="ts">
  // Around the league, one tab at a time (the top bar picks it): the
  // standings by division with the playoff bracket, the schedule and scores
  // (any game's box score; filtered by team), every player's and team's
  // stats with the leaders, and the awards with the plays of the season.
  import BoxScore from "../components/BoxScore.svelte";
  import GameLine from "../components/GameLine.svelte";
  import PlayItem from "../components/PlayItem.svelte";
  import Ovr from "../components/Ovr.svelte";
  import PlayerDetail from "../components/PlayerDetail.svelte";
  import StatsTables from "../components/StatsTables.svelte";
  import TeamLogo from "../components/TeamLogo.svelte";
  import TeamTag from "../components/TeamTag.svelte";
  import {
    after,
    AWARD_LIST,
    namedSummary,
    parse,
    points,
    record,
    upcoming,
    statLine,
    type Awards,
    type GameResult,
    type PlayerLine,
    type SavedPlay,
    type Schedule,
    type Session,
    type Standing,
    type WeekHonors,
  } from "../lib/league";

  type Tab = "standings" | "schedule" | "stats" | "awards";
  let { session, rev, tab, onplays }: { session: Session; rev: number; tab: Tab; onplays: (i: number) => void } = $props();

  let teamFilter = $state(-1);
  let open = $state<number | null>(null);
  let detail = $state<number | null>(null);

  type Score = [number, number | null, number, number, [number, number]];
  const st = $derived(after(rev, () => session.state));
  const standings = $derived(after(rev, () => parse<Standing[]>(session.league.standings())));
  const schedule = $derived(after(rev, () => parse<Schedule>(session.league.schedule())));
  const scores = $derived(after(rev, () => parse<Score[]>(session.league.scores())));
  const awards = $derived(after(rev, () => (tab === "awards" ? parse<Awards | null>(session.league.awards()) : null)));
  const openGame = $derived(open === null ? null : parse<GameResult>(session.league.game(open)));
  const seasonLines = $derived(after(rev, () => new Map(parse<PlayerLine[]>(session.league.seasonLines(false)).map((l) => [l.id, l]))));
  const plays = $derived(after(rev, () => (tab === "awards" ? parse<SavedPlay[]>(session.league.plays()).slice(0, 10) : [])));
  const detailTeam = $derived(detail === null ? null : (session.teams[session.names[String(detail)]?.[3] ?? -1] ?? null));
  const playoffGames = $derived(scores.map((s, i) => [s, i] as const).filter(([s]) => s[1] !== null));
  const bracket = $derived(st.roundLabels.map((_, round) => playoffGames.filter(([s]) => s[1] === round)));
  /** Every week's Offensive and Defensive Players of the Week, latest first. */
  const honors = $derived(
    after(rev, () => (tab === "awards" ? parse<[string, WeekHonors["league"]][]>(session.league.weeklyHonors()).reverse() : [])),
  );
  const seedOf = (t: number) => session.seedOf(t);
  /** The round being played: its games [home, away], and the seeds resting. */
  const next = $derived(st.stage === "Playoffs" ? after(rev, () => upcoming(session)) : []);
  const resting = $derived(st.alive.filter((t) => st.stage === "Playoffs" && !next.some((g) => g.includes(t))));

  // ---- Schedule ----
  /** Each regular-season game's records going in: "week-home" → [home, away]. */
  const going = $derived.by(() => {
    const rec = session.teams.map(() => [0, 0, 0] as [number, number, number]);
    const out = new Map<string, [string, string]>();
    for (const s of scores) {
      if (s[1] !== null) continue;
      const [week, , home, away, [hp, ap]] = s;
      out.set(`${week}-${home}`, [record(rec[home]), record(rec[away])]);
      const k = hp > ap ? 0 : hp < ap ? 1 : 2;
      rec[home][k === 2 ? 2 : k]++;
      rec[away][k === 2 ? 2 : 1 - k]++;
    }
    return out;
  });
  const weeks = $derived.by(() => {
    const by = new Map<number, { home: number; away: number; result: number | null }[]>();
    for (const g of schedule.games) {
      if (teamFilter >= 0 && g.home !== teamFilter && g.away !== teamFilter) continue;
      const result = scores.findIndex((s) => s[1] === null && s[0] === g.week && s[2] === g.home && s[3] === g.away);
      const list = by.get(g.week) ?? [];
      list.push({ home: g.home, away: g.away, result: result >= 0 ? result : null });
      by.set(g.week, list);
    }
    return [...by.entries()].sort((a, z) => a[0] - z[0]);
  });
  const filterTeam = $derived(teamFilter >= 0 ? session.teams[teamFilter] : null);

  // ---- Awards ----
  /** The All-League teams side by side: [slot, first team, second team]. */
  const allLeague = $derived.by(() => {
    if (!awards) return [];
    const second = [...(awards.second_team ?? [])];
    return awards.all_league.map(([slot, id]) => {
      const k = second.findIndex(([s2]) => s2 === slot);
      const other = k >= 0 ? second.splice(k, 1)[0][1] : null;
      return [slot, id, other] as const;
    });
  });
  /** Selections per team: [team, first team, second team], most first. */
  const byTeam = $derived.by(() => {
    if (!awards) return [];
    const count = new Map<number, [number, number]>();
    const add = (id: number, k: 0 | 1) => {
      const t = session.names[String(id)]?.[3];
      if (t === undefined) return;
      const c = count.get(t) ?? [0, 0];
      c[k] += 1;
      count.set(t, c);
    };
    for (const [, id] of awards.all_league) add(id, 0);
    for (const [, id] of awards.second_team ?? []) add(id, 1);
    return session.teams
      .map((t) => [t.id, ...(count.get(t.id) ?? [0, 0])] as const)
      .filter(([, a, b]) => a + b > 0)
      .sort((a, z) => z[1] + z[2] - (a[1] + a[2]) || z[1] - a[1] || a[0] - z[0]);
  });
  const most = $derived(Math.max(1, ...byTeam.map(([, a, b]) => a + b)));
  const pts = (id: number) => {
    const l = seasonLines.get(id);
    const n = session.names[String(id)];
    return l && n ? points(l, n[2]) : 0;
  };
  /** What award `k` was ranked by: the MVP score, or his points. */
  const awardPts = (k: string, id: number, place: number) => (k === "mvp" ? (awards?.mvp_scores[place] ?? pts(id)) : pts(id));
</script>

<div class="league table">
  {#if tab === "standings"}
    <div class="divs">
      {#each schedule.divisions as _, d (d)}
        <section class="felt-panel">
          <h2 class="bc">{session.divisionName(d)}</h2>
          <table class="stats">
            <thead><tr><th>Team</th><th>W-L</th><th>OVR</th><th>Div</th><th>PF</th><th>PA</th><th>Diff</th><th>Strk</th></tr></thead>
            <tbody>
              {#each standings.filter((s) => s.division === d) as s (s.team)}
                {@const team = session.teams[s.team]}
                <tr class:me={s.team === session.human}>
                  <td>
                    <TeamLogo {team} size="1.25rem" /> <TeamTag {team} name />
                    {#if st.seeds.includes(s.team)}<span class="seed-tag" title="Playoff seed">#{seedOf(s.team)}</span>{/if}
                  </td>
                  <td>{record([s.wins, s.losses, s.ties])}</td>
                  <td><Ovr ovr={team.ovr.overall} size="0.8rem" /></td>
                  <td>{record([s.division_wins, s.division_losses, s.division_ties])}</td>
                  <td>{s.points_for}</td>
                  <td>{s.points_against}</td>
                  <td class:pos={s.points_for > s.points_against} class:neg={s.points_for < s.points_against}>{s.points_for - s.points_against > 0 ? "+" : ""}{s.points_for - s.points_against}</td>
                  <td class="streak" class:hot={s.streak[0] === "W" && +s.streak.slice(1) >= 3} class:cold={s.streak[0] === "L" && +s.streak.slice(1) >= 3}>{s.streak || "–"}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </section>
      {/each}
    </div>
    {#if st.seeds.length}
      <h2 class="bc section">Playoffs</h2>
      <div class="bracket">
        {#each bracket as games, round (round)}
          <section class="felt-panel">
            <h3 class="bc">{st.roundLabels[round]}</h3>
            {#each games as [s, i] (i)}
              {@const winner = s[4][0] > s[4][1] ? s[2] : s[3]}
              <button class="matchup" onclick={() => (open = i)} title="Box score">
                {#each [[s[3], s[4][1]], [s[2], s[4][0]]] as [team, pts] (team)}
                  <span class="mside" class:won={team === winner} class:me={team === session.human}>
                    <span class="muted seed">{seedOf(team)}</span>
                    <TeamTag team={session.teams[team]} name />
                    <b>{pts}</b>
                  </span>
                {/each}
              </button>
            {:else}
              {#if round === st.playoffRound}
                {#each next as [home, away] (home)}
                  <div class="matchup pending">
                    {#each [away, home] as team (team)}
                      <span class="mside" class:me={team === session.human}>
                        <span class="muted seed">{seedOf(team)}</span>
                        <TeamTag team={session.teams[team]} name />
                        <span class="muted rec">{record(session.teams[team].record)}</span>
                      </span>
                    {/each}
                  </div>
                {/each}
                {#each resting as team (team)}
                  <p class="bye"><span class="muted seed">{seedOf(team)}</span> <TeamTag team={session.teams[team]} name /> <span class="muted">bye</span></p>
                {/each}
              {:else}
                <p class="muted">To be decided.</p>
              {/if}
            {/each}
          </section>
        {/each}
        <section class="felt-panel">
          <h3 class="bc">Champion</h3>
          {#if st.champion !== null}
            <p class="champ"><TeamTag team={session.teams[st.champion]} name size="1.3rem" /> 🏆</p>
          {:else}
            <p class="muted">To be decided.</p>
          {/if}
        </section>
      </div>
    {/if}
  {:else if tab === "stats"}
    <StatsTables {session} {rev} />
  {:else if tab === "schedule"}
    <div class="filter">
      <select bind:value={teamFilter} aria-label="Team">
        <option value={-1}>All teams</option>
        {#each session.teams as t (t.id)}<option value={t.id}>{t.name}{t.id === session.human ? " (you)" : ""}</option>{/each}
      </select>
      {#if filterTeam}<TeamTag team={filterTeam} /> <b class="bc">{record(filterTeam.record)}</b>{/if}
    </div>
    <div class="weeks">
      {#each weeks as [w, games] (w)}
        <section class="felt-panel">
          <h3 class="bc">Week {w + 1}</h3>
          {#each games as g (g.home)}
            {@const s = g.result === null ? null : scores[g.result]}
            <GameLine
              {session}
              home={g.home}
              away={g.away}
              score={s ? s[4] : null}
              records={going.get(`${w}-${g.home}`)}
              onclick={g.result === null ? undefined : () => (open = g.result)}
            />
          {/each}
        </section>
      {/each}
    </div>
  {:else if tab === "awards"}
    {#if awards}
      <div class="awards">
        {#each AWARD_LIST as [k, upKey, label] (k)}
          {@const id = awards[k]}
          {@const up = awards[upKey] ?? []}
          {@const n = id !== null ? session.names[String(id)] : null}
          {@const t = n ? session.teams[n[3]] : null}
          <section class="award" style:--c={t?.colors[0] ?? "#333"}>
            <h3 class="bc">{label}</h3>
            {#if id !== null && n && t}
              <button class="winner" class:me={t.id === session.human} onclick={() => (detail = id)}>
                <span class="top"><TeamTag team={t} /> <b>{n[0]}</b> <span class="muted">{n[2]}</span> <Ovr ovr={n[4]} pct={n[5]} size="0.8rem" /></span>
                <span class="line muted">{seasonLines.get(id) ? statLine(seasonLines.get(id) as PlayerLine) : ""}</span>
                <span class="fp"><b>{awardPts(k, id, 0).toFixed(1)}</b> pts{#if k === "mvp"}&nbsp;<small class="muted" title="A quarterback's points count 1.5 times, and every team win adds 8">with wins and QB bonus</small>{/if}</span>
              </button>
            {:else}
              <span class="muted">—</span>
            {/if}
            {#each up as rid, j (rid)}
              {@const rn = session.names[String(rid)]}
              {#if rn}
                <button class="runner" class:me={rn[3] === session.human} onclick={() => (detail = rid)}>
                  <span class="muted">{j + 2}.</span>
                  <TeamTag team={session.teams[rn[3]]} />
                  <span class="nm">{rn[0]}</span>
                  <span class="muted">{rn[2]}</span>
                  <span class="fp muted">{awardPts(k, rid, j + 1).toFixed(1)}</span>
                </button>
              {/if}
            {/each}
          </section>
        {/each}
      </div>
      <div class="lower">
        <section class="felt-panel">
          <h2 class="bc">All-League teams</h2>
          <table class="stats all-table">
            <thead><tr><th></th><th>First team</th><th>Second team</th></tr></thead>
            <tbody>
              {#each allLeague as [slot, first, second], k (k)}
                <tr class:group={k > 0 && allLeague[k - 1][0] !== slot}>
                  <td class="pos bc">{slot}</td>
                  <td>{@render pick(first)}</td>
                  <td>{#if second !== null}{@render pick(second)}{:else}<span class="muted">—</span>{/if}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </section>
        <div class="side">
          <section class="felt-panel">
            <h2 class="bc">Selections by team</h2>
            {#each byTeam as [team, first, second] (team)}
              <div class="count" class:me={team === session.human}>
                <TeamTag team={session.teams[team]} />
                <span class="bar"><i class="first" style:width="{(100 * first) / most}%"></i><i class="second" style:width="{(100 * second) / most}%"></i></span>
                <b>{first + second}</b>
                <small class="muted">{first} + {second}</small>
              </div>
            {/each}
            <p class="muted small"><i class="key first"></i> first team <i class="key second"></i> second team</p>
          </section>
          {@render weekHonors()}
          {@render seasonPlays()}
        </div>
      </div>
    {:else}
      <section class="felt-panel"><p class="muted">Awards are handed out when the season ends.</p></section>
      {@render weekHonors()}
      {@render seasonPlays()}
    {/if}
  {/if}
</div>

{#snippet weekHonors()}
  {#if honors.length}
    <section class="felt-panel plays">
      <h2 class="bc">Players of the week</h2>
      {#each honors as [label, league] (label)}
        <div class="week-honors">
          <h3 class="bc">{label}</h3>
          {#each league as [award, id, l] (award)}
            {@const n = session.names[String(id)]}
            {#if n}
              <button class="who" class:me={n[3] === session.human} onclick={() => (detail = id)}>
                <TeamTag team={session.teams[n[3]]} />
                <b>{n[0]}</b> <span class="muted">{n[2]}</span>
                <span class="line muted">{statLine(l)}</span>
                <span class="fp"><b>{points(l, n[2]).toFixed(1)}</b> pts</span>
              </button>
            {/if}
          {/each}
        </div>
      {/each}
    </section>
  {/if}
{/snippet}

{#snippet seasonPlays()}
  {#if plays.length}
    <section class="felt-panel plays">
      <h2 class="bc">Plays of the season</h2>
      {#each plays as p, k (p.i)}
        <PlayItem
          team={session.teams[p.team]}
          rank={k + 1} points={p.rating}
          reason={p.reason}
          when={p.label}
          summary={namedSummary(session, p.record.summary, p.roles)}
          onclick={() => onplays(p.i)}
        />
      {/each}
    </section>
  {/if}
{/snippet}

{#snippet pick(id: number)}
  {@const n = session.names[String(id)]}
  {@const l = seasonLines.get(id)}
  <button class="who" class:me={n?.[3] === session.human} onclick={() => (detail = id)}>
    {#if n}<TeamTag team={session.teams[n[3]]} />{/if}
    <b>{n?.[0] ?? `#${id}`}</b>
    {#if n}<Ovr ovr={n[4]} pct={n[5]} size="0.7rem" />{/if}
    {#if l}<span class="line muted">{statLine(l) || `${l.games} games`}</span>{/if}
  </button>
{/snippet}

{#if detail !== null}
  <PlayerDetail league={session.league} id={detail} colors={detailTeam?.colors} pattern={detailTeam?.pattern} teamName={detailTeam?.name ?? ""} onclose={() => (detail = null)} />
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
  h2 {
    margin: 0 0 0.5rem;
    color: var(--gold);
    font-size: 1.05rem;
  }
  h2.section {
    margin: 1rem 0 0.5rem;
  }
  h3 {
    margin: 0 0 0.4rem;
    color: var(--gold);
    font-size: 0.95rem;
  }
  .week-honors {
    padding: 0.35rem 0;
    border-top: 1px solid rgba(255, 255, 255, 0.08);
  }
  .week-honors h3 {
    margin: 0;
    font-size: 0.8rem;
  }
  .week-honors b {
    white-space: nowrap;
  }
  .week-honors .fp {
    margin-left: auto;
    white-space: nowrap;
  }
  .divs {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(31rem, 100%), 1fr));
    gap: 0.9rem;
  }
  .divs section {
    overflow-x: auto;
  }
  .seed-tag {
    margin-left: 0.35rem;
    color: var(--gold);
    font-family: var(--bc);
    font-size: 0.8rem;
  }
  td.pos {
    color: #7fe0a0;
  }
  td.neg {
    color: #f08a7a;
  }
  td.streak.hot {
    color: #7fe0a0;
  }
  td.streak.cold {
    color: #f08a7a;
  }
  tr.me td {
    color: var(--gold);
    font-weight: 700;
  }
  .bracket {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(17rem, 100%), 1fr));
    gap: 0.9rem;
    align-items: start;
  }
  .matchup {
    display: grid;
    gap: 0.25rem;
    width: 100%;
    margin-bottom: 0.5rem;
    padding: 0.45rem 0.5rem;
    background: rgba(0, 0, 0, 0.25);
    text-align: left;
    border-radius: 4px;
  }
  .matchup.pending {
    border: 1px dashed rgba(255, 255, 255, 0.15);
  }
  .matchup .mside {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    opacity: 0.6;
  }
  .matchup.pending .mside,
  .matchup .mside.won {
    opacity: 1;
  }
  .matchup .mside.won b {
    color: var(--gold);
  }
  .matchup .mside b,
  .matchup .mside .rec {
    margin-left: auto;
    font-size: 1.05rem;
    white-space: nowrap;
  }
  .bye {
    margin: 0.3rem 0.5rem;
  }
  .seed {
    min-width: 1rem;
    font-family: var(--bc);
  }
  .champ {
    font-size: 1.3rem;
  }
  .filter {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    margin-bottom: 0.7rem;
  }
  .weeks {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(19rem, 100%), 1fr));
    gap: 0.8rem;
  }
  .awards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(20rem, 100%), 1fr));
    gap: 0.8rem;
  }
  .award {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    padding: 0.7rem 0.8rem;
    background: rgba(0, 0, 0, 0.28);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-top: 4px solid var(--c);
    border-radius: 6px;
  }
  .winner,
  .runner,
  .who {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
    min-width: 0;
  }
  .winner {
    display: grid;
    gap: 0.15rem;
    padding-bottom: 0.4rem;
    margin-bottom: 0.2rem;
    border-bottom: 1px solid rgba(255, 255, 255, 0.1);
  }
  .winner .top {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    font-size: 1.1rem;
  }
  .winner .line,
  .who .line {
    font-size: 0.78rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .fp b {
    color: var(--gold);
    font-family: var(--bc);
    font-size: 1.1rem;
  }
  .runner {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    font-size: 0.85rem;
  }
  .runner .nm {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .runner .fp {
    margin-left: auto;
  }
  .winner:hover b,
  .runner:hover .nm,
  .who:hover b {
    text-decoration: underline;
  }
  .me b,
  .runner.me .nm {
    color: var(--gold);
  }
  .lower {
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(16rem, 1fr);
    gap: 0.9rem;
    margin-top: 0.9rem;
    align-items: start;
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 0.9rem;
  }
  .all-table td {
    vertical-align: middle;
    text-align: left;
    width: 46%;
    max-width: 0;
  }
  .all-table td.pos {
    width: 3rem;
    color: var(--gold);
  }
  .all-table tr.group td {
    border-top: 1px solid rgba(255, 255, 255, 0.18);
  }
  .who {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    width: 100%;
  }
  .who .line {
    min-width: 0;
  }
  .count {
    display: grid;
    grid-template-columns: auto 1fr auto 2.6rem;
    align-items: center;
    gap: 0.45rem;
    padding: 0.15rem 0;
  }
  .count.me b {
    color: var(--gold);
  }
  .bar {
    display: flex;
    height: 0.55rem;
    background: rgba(0, 0, 0, 0.3);
    border-radius: 3px;
    overflow: hidden;
  }
  .first,
  .key.first {
    background: var(--gold);
  }
  .second,
  .key.second {
    background: #8aa497;
  }
  .key {
    display: inline-block;
    width: 0.7rem;
    height: 0.55rem;
    margin: 0 0.15rem 0 0.4rem;
    border-radius: 2px;
  }
  .small {
    font-size: 0.78rem;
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
  @media (max-width: 900px) {
    .lower {
      grid-template-columns: 1fr;
    }
  }
</style>
