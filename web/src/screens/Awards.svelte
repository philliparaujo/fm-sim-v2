<script lang="ts">
  // The season's awards, once it ends: the MVP and the players of the year
  // with their runners-up, the All-League teams with their key stats, and how
  // many each team had. A card opened on an All-League player steps down the
  // whole first team, then the second.
  // The players of the week are under them, and lead until then.
  import Ovr from "../components/Ovr.svelte";
  import PlayerDetail from "../components/PlayerDetail.svelte";
  import PlayersOfWeek from "../components/PlayersOfWeek.svelte";
  import TeamTag from "../components/TeamTag.svelte";
  import { after, AWARD_LIST, parse, points, statLine, type Awards, type PlayerLine, type Session } from "../lib/league";

  let { session, rev }: { session: Session; rev: number } = $props();

  let detail = $state<number | null>(null);
  const awards = $derived(after(rev, () => parse<Awards | null>(session.league.awards())));
  const seasonLines = $derived(after(rev, () => new Map(parse<PlayerLine[]>(session.league.seasonLines(false)).map((l) => [l.id, l]))));
  const detailTeam = $derived(detail === null ? null : (session.teams[session.names[String(detail)]?.[3] ?? -1] ?? null));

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
  /** The first team down the table, then the second (each player once), for the card's arrows. */
  const firstTeam = $derived(new Set(allLeague.map(([, id]) => id)));
  const picks = $derived([...new Set([...firstTeam, ...allLeague.flatMap(([, , id]) => (id === null ? [] : [id]))])]);
  const place = $derived(detail === null || !picks.includes(detail) ? "" : firstTeam.has(detail) ? "1st team" : "2nd team");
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
              <span class="fp" title={k === "mvp" ? "A quarterback's points count 1.5 times, and every team win adds 8" : undefined}><b>{awardPts(k, id, 0).toFixed(1)}</b> pts</span>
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
            <div class="count" class:me={team === session.human} title="{first} first team, {second} second team">
              <TeamTag team={session.teams[team]} />
              <span class="bar"><i class="first" style:width="{(100 * first) / most}%"></i><i class="second" style:width="{(100 * second) / most}%"></i></span>
              <b>{first + second}</b>
            </div>
          {/each}
          <p class="muted small"><i class="key first"></i> first team <i class="key second"></i> second team</p>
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
    font-size: var(--t-xs);
  }
  @media (max-width: 900px) {
    .lower {
      grid-template-columns: 1fr;
    }
  }
</style>
