<script lang="ts">
  // Around the league: standings by division, the schedule and scores
  // (any game's box score), the stat leaders, the playoff bracket and the
  // awards.
  import BoxScore from "../components/BoxScore.svelte";
  import Ovr from "../components/Ovr.svelte";
  import { after, ink, parse, record, type Awards, type GameResult, type Schedule, type Session, type Standing } from "../lib/league";

  let { session, rev }: { session: Session; rev: number } = $props();

  type Tab = "standings" | "schedule" | "leaders" | "playoffs" | "awards";
  let tab = $state<Tab>("standings");
  let mineOnly = $state(false);
  let open = $state<number | null>(null);

  type Score = [number, number | null, number, number, [number, number]];
  const st = $derived(after(rev, () => session.state));
  const standings = $derived(after(rev, () => parse<Standing[]>(session.league.standings())));
  const schedule = $derived(after(rev, () => parse<Schedule>(session.league.schedule())));
  const scores = $derived(after(rev, () => parse<Score[]>(session.league.scores())));
  const leaders = $derived(after(rev, () => parse<Record<string, [number, number][]>>(session.league.leaders(5))));
  const awards = $derived(after(rev, () => parse<Awards | null>(session.league.awards())));
  const openGame = $derived(open === null ? null : parse<GameResult>(session.league.game(open)));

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
    ["offensive_rookie", "Offensive Rookie of the Year"],
    ["defensive_rookie", "Defensive Rookie of the Year"],
  ];
  const fmt = (label: string, v: number) => (label === "Passer rating" || label === "Punt average" ? v.toFixed(1) : String(Math.round(v)));
</script>

<div class="league table">
  <div class="tabs">
    {#each [["standings", "Standings"], ["schedule", "Schedule"], ["leaders", "Leaders"], ["playoffs", "Playoffs"], ["awards", "Awards"]] as [k, label] (k)}
      <button class:active={tab === k} onclick={() => (tab = k as Tab)}>{label}</button>
    {/each}
  </div>

  {#if tab === "standings"}
    <div class="divs">
      {#each schedule.divisions as _, d (d)}
        <section class="felt-panel">
          <h2 class="bc">Division {d + 1}</h2>
          <table class="stats">
            <thead><tr><th>Team</th><th>W-L-T</th><th>OVR</th><th>OFF</th><th>DEF</th><th>Div</th><th>PF</th><th>PA</th><th>Diff</th></tr></thead>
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
                </tr>
              {/each}
            </tbody>
          </table>
        </section>
      {/each}
    </div>
    <p class="muted small">Ties break on head-to-head, point differential, then a coin. Division winners and the best other team make the playoffs (seeds in brackets).</p>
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
    <section class="felt-panel">
      {#if st.seeds.length}
        <h2 class="bc">Seeds</h2>
        <ol>{#each st.seeds as s (s)}<li>{session.teams[s].name} ({record(session.teams[s].record)})</li>{/each}</ol>
        <h2 class="bc">Games</h2>
        {#each playoffGames as [s, i] (i)}
          {@const [hc, ac] = session.colors(s[2], s[3])}
          <button class="game" onclick={() => (open = i)}>
            <span class="muted">{s[1] === 0 ? "Semifinal" : "Final"}</span>
            <span class="t" style:background={ac} style:color={ink(ac)}>{session.teams[s[3]].abbr}</span>
            {s[4][1]}
            <span class="muted">at</span>
            <span class="t" style:background={hc} style:color={ink(hc)}>{session.teams[s[2]].abbr}</span>
            {s[4][0]}
          </button>
        {:else}
          <p class="muted">The playoffs haven't started.</p>
        {/each}
        {#if st.champion !== null}<p class="champ bc">🏆 {session.teams[st.champion].name}</p>{/if}
      {:else}
        <p class="muted">Seeds are set when the regular season ends: the {schedule.divisions.length} division winners, then the best other team.</p>
      {/if}
    </section>
  {:else if tab === "awards"}
    <section class="felt-panel">
      {#if awards}
        <table class="stats">
          <tbody>
            {#each AWARDS as [k, label] (k)}
              {@const id = awards[k]}
              <tr><td>{label}</td><td>{id !== null ? session.tag(id) : "—"}</td></tr>
            {/each}
          </tbody>
        </table>
        <h2 class="bc">All-League</h2>
        <table class="stats">
          <tbody>
            {#each awards.all_league as [slot, id] (slot + id)}
              <tr class:me={session.names[String(id)]?.[3] === session.human}><td>{slot}</td><td>{session.tag(id)}</td></tr>
            {/each}
          </tbody>
        </table>
      {:else}
        <p class="muted">Awards are handed out when the season ends.</p>
      {/if}
    </section>
  {/if}
</div>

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
    grid-template-columns: repeat(auto-fill, minmax(min(24rem, 100%), 1fr));
    gap: 0.9rem;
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
