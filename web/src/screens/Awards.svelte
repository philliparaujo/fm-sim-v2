<script lang="ts">
  // The season's awards, once it ends: the MVP and the players of the year
  // with their runners-up, the All-League teams with their key stats, and how
  // many each team had. A card opened on an All-League player steps down the
  // whole first team, then the second and third (big leagues name more:
  // `stats::all_league_teams`).
  // The players of the week are under them, and lead until then.
  import Ovr from "../components/Ovr.svelte";
  import PlayerDetail from "../components/PlayerDetail.svelte";
  import PlayersOfWeek from "../components/PlayersOfWeek.svelte";
  import TeamTag from "../components/TeamTag.svelte";
  import { after, allLeagueTeams, AWARD_LIST, TEAM_PLACES, parse, points, statLine, type Awards, type PlayerLine, type Session } from "../lib/league";

  let { session, rev }: { session: Session; rev: number } = $props();

  let detail = $state<number | null>(null);
  const awards = $derived(after(rev, () => parse<Awards | null>(session.league.awards())));
  const seasonLines = $derived(after(rev, () => new Map(parse<PlayerLine[]>(session.league.seasonLines(false)).map((l) => [l.id, l]))));
  const detailTeam = $derived(detail === null ? null : (session.teams[session.names[String(detail)]?.[3] ?? -1] ?? null));

  const named = $derived(allLeagueTeams(awards));
  /** The All-League teams side by side: [slot, each team's pick]. */
  const allLeague = $derived.by(() => {
    const rest = named.slice(1).map((t) => [...t]);
    return (named[0] ?? []).map(([slot, id]) => {
      const others = rest.map((t) => {
        const k = t.findIndex(([s2]) => s2 === slot);
        return k >= 0 ? t.splice(k, 1)[0][1] : null;
      });
      return [slot, [id, ...others]] as const;
    });
  });
  /** Each team down the table in turn (each player once), for the card's arrows. */
  const picks = $derived([...new Set(named.flatMap((_, k) => allLeague.flatMap(([, ids]) => ids[k] ?? [])))]);
  const place = $derived.by(() => {
    const k = named.findIndex((t) => t.some(([, id]) => id === detail));
    return k < 0 ? "" : named.length > 1 ? TEAM_PLACES[k] : "All-League";
  });
  /** Selections per team: [team, how many on each All-League team], most first. */
  const byTeam = $derived.by(() => {
    const count = session.teams.map(() => named.map(() => 0));
    named.forEach((t, k) => {
      for (const [, id] of t) {
        const of = session.names[String(id)]?.[3];
        if (of !== undefined && count[of]) count[of][k] += 1;
      }
    });
    const sum = (c: number[]) => c.reduce((a, b) => a + b, 0);
    return count
      .map((c, team) => [team, c, sum(c)] as const)
      .filter(([, , n]) => n > 0)
      .sort((a, z) => z[2] - a[2] || z[1][0] - a[1][0] || a[0] - z[0]);
  });
  const most = $derived(Math.max(1, ...byTeam.map(([, , n]) => n)));
  const pts = (id: number) => {
    const l = seasonLines.get(id);
    const n = session.names[String(id)];
    return l && n ? points(l, n[2]) : 0;
  };
  /** What award `k` was ranked by: its own score, or his points. */
  const awardPts = (k: string, id: number, place: number) =>
    (k === "mvp" ? awards?.mvp_scores : k === "offensive_player" ? awards?.offensive_scores : undefined)?.[place] ?? pts(id);
  /** How that score differs from his points. */
  const scoring = (k: string) =>
    k === "mvp" ? "A quarterback's points count 1.5 times, and every team win adds 8" : k === "offensive_player" && awards?.offensive_scores?.length ? "A quarterback's points count 0.85 times" : undefined;
</script>

<div class="league table">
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
              <span class="line muted">{seasonLines.get(id) ? statLine(seasonLines.get(id) as PlayerLine, n[2]) : ""}</span>
              <span class="fp" title={scoring(k)}><b>{awardPts(k, id, 0).toFixed(1)}</b> pts</span>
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
        <h2 class="bc" title="A league names one All-League team for about every 12 teams in it">All-League team{named.length > 1 ? "s" : ""}</h2>
        <table class="stats all-table" style:--teams={named.length}>
          <thead><tr><th></th>{#each named as _, k (k)}<th>{named.length > 1 ? ["First team", "Second team", "Third team"][k] : ""}</th>{/each}</tr></thead>
          <tbody>
            {#each allLeague as [slot, ids], k (k)}
              <tr class:group={k > 0 && allLeague[k - 1][0] !== slot}>
                <td class="pos bc">{slot}</td>
                {#each ids as id, n (n)}<td>{#if id !== null}{@render pick(id)}{:else}<span class="muted">—</span>{/if}</td>{/each}
              </tr>
            {/each}
          </tbody>
        </table>
      </section>
      <div class="side">
        <section class="felt-panel">
          <h2 class="bc">Selections by team</h2>
          {#each byTeam as [team, counts, n] (team)}
            <div class="count" class:me={team === session.human} title={named.length > 1 ? counts.map((c, k) => `${c} ${TEAM_PLACES[k]}`).join(", ") : undefined}>
              <TeamTag team={session.teams[team]} />
              <span class="bar">{#each counts as c, k (k)}<i class="t{k}" style:width="{(100 * c) / most}%"></i>{/each}</span>
              <b>{n}</b>
            </div>
          {/each}
          {#if named.length > 1}<p class="muted small">{#each named as _, k (k)}<i class="key t{k}"></i> {TEAM_PLACES[k]} {/each}</p>{/if}
        </section>
      </div>
    </div>
  {/if}
  <PlayersOfWeek {session} {rev} onplayer={(id) => (detail = id)} />
  {#if !awards}<p class="muted">The season's awards are handed out when it ends.</p>{/if}
</div>

{#snippet pick(id: number)}
  {@const n = session.names[String(id)]}
  {@const l = seasonLines.get(id)}
  <button class="who" class:me={n?.[3] === session.human} onclick={() => (detail = id)}>
    {#if n}<TeamTag team={session.teams[n[3]]} />{/if}
    <b>{n?.[0] ?? `#${id}`}</b>
    {#if n}<Ovr ovr={n[4]} pct={n[5]} size="0.7rem" />{/if}
    {#if n && l}<span class="stat muted">{statLine(l, n[2])}</span>{/if}
  </button>
{/snippet}

{#if detail !== null}
  <PlayerDetail {session} id={detail} colors={detailTeam?.colors} pattern={detailTeam?.pattern} teamName={detailTeam?.name ?? ""} list={picks} {place} onnav={(id) => (detail = id)} onclose={() => (detail = null)} />
{/if}

<style>
  .league {
    min-height: 100%;
    display: flex;
    flex-direction: column;
    gap: 0.9rem;
  }
  h2 {
    margin: 0 0 0.5rem;
    color: var(--gold);
    font-size: var(--t-lg);
  }
  h3 {
    margin: 0 0 0.4rem;
    color: var(--gold);
    font-size: var(--t-md);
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
    font-size: var(--t-lg);
  }
  .winner .line {
    font-size: var(--t-xs);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .fp b {
    color: var(--gold);
    font-family: var(--bc);
    font-size: var(--t-lg);
  }
  .runner {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    font-size: var(--t-sm);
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
    align-items: start;
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 0.9rem;
  }
  /* Beside the name, or under it where there's no room. */
  .stat {
    display: inline-block;
    margin-left: 0.3rem;
    font-size: var(--t-xs);
  }
  .all-table th {
    text-align: left;
  }
  .all-table td {
    white-space: normal;
    vertical-align: middle;
    text-align: left;
    width: calc(92% / var(--teams));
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
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
    min-width: 0;
  }
  .count {
    display: grid;
    grid-template-columns: auto 1fr 1.4rem;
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
  .t0 {
    background: var(--gold);
  }
  .t1 {
    background: #8aa497;
  }
  .t2 {
    background: #55685e;
  }
  .key {
    display: inline-block;
    width: 0.7rem;
    height: 0.55rem;
    margin: 0 0.15rem 0 0.4rem;
    border-radius: 2px;
  }
  .small {
    font-size: var(--t-xs);
  }
  @media (max-width: 900px) {
    .lower {
      grid-template-columns: 1fr;
    }
  }
</style>
