<script lang="ts">
  // The end of the run: the champion, how your season went, the bracket, the awards and
  // your players' honors. Your run enters the hall of fame here (P5); a
  // spectator's doesn't.
  import BoxSheet from "../components/BoxSheet.svelte";
  import Bracket from "../components/Bracket.svelte";
  import Ovr from "../components/Ovr.svelte";
  import TeamLogo from "../components/TeamLogo.svelte";
  import TeamTag from "../components/TeamTag.svelte";
  import { after, ink, overall, parse, record, statLine, type Awards, type GameResult, type PlayerAward, type PlayerLine, type Score, type Session, type Standing } from "../lib/league";
  import { addHall } from "../lib/store";

  type Props = { session: Session; rev: number; standings: Standing[]; onplayer: (id: number) => void; onroster: () => void; onexit: () => void };
  let { session, rev, standings, onplayer, onroster, onexit }: Props = $props();

  const st = $derived(after(rev, () => session.state));
  const me = $derived(after(rev, () => session.team));
  const awards = $derived(after(rev, () => parse<Awards | null>(session.league.awards())));
  const seasonLines = $derived(after(rev, () => new Map(parse<PlayerLine[]>(session.league.seasonLines(false)).map((l) => [l.id, l]))));
  const scores = $derived(after(rev, () => parse<Score[]>(session.league.scores())));

  function finish(): string {
    if (st.champion === session.human) return "Champions";
    if (!st.seeds.includes(session.human)) return "Missed the playoffs";
    const last = scores.filter((g) => g[1] !== null && (g[2] === session.human || g[3] === session.human)).pop();
    return `Lost in the ${st.roundLabels[last?.[1] ?? 0].toLowerCase()}`;
  }
  const AWARDS: [PlayerAward, string][] = [
    ["mvp", "MVP"],
    ["offensive_player", "Offensive Player of the Year"],
    ["defensive_player", "Defensive Player of the Year"],
  ];
  function honors(a: Awards): string[] {
    const mine = (id: number) => session.names[String(id)]?.[3] === session.human;
    const out: string[] = [];
    for (const [k, label] of AWARDS) {
      const id = a[k];
      if (id !== null && mine(id)) out.push(`${label}: ${session.name(id)}`);
    }
    for (const [slot, id] of a.all_league) if (mine(id)) out.push(`All-League ${slot}: ${session.name(id)}`);
    for (const [slot, id] of a.second_team ?? []) if (mine(id)) out.push(`All-League 2nd team ${slot}: ${session.name(id)}`);
    return out;
  }

  // The run enters the hall when it ends (once: `addHall` checks).
  let entered = false;
  $effect(() => {
    if (awards && me && !entered) {
      entered = true;
      void addHall({
        slot: session.slot,
        teams: session.teams.length,
        seed: session.seed,
        date: Date.now(),
        teamName: me.name,
        colors: me.colors,
        record: record(me.record),
        finish: finish(),
        champion: st.champion !== null ? session.teams[st.champion].name : "?",
        honors: honors(awards),
      });
    }
  });

  let box = $state.raw<number | GameResult | null>(null);
  const champ = $derived(st.champion !== null ? session.teams[st.champion] : null);
  const place = $derived(overall(session, standings).findIndex((s) => s.team === session.human) + 1);
  const mine = $derived(standings.find((s) => s.team === session.human));
</script>

<section class="felt-panel">
  <h1 class="bc">Season over</h1>
  {#if champ}
    <div class="banner bc" style:background={champ.colors[0]} style:color={ink(champ.colors[0])}>
      <TeamLogo team={champ} /> {champ.name} — champions 🏆
    </div>
  {/if}
  {#if me}
  <div class="summary">
    <div><span class="muted">Your {me.name}</span><b class="bc big">{record(me.record)}</b><span>{finish()}</span></div>
    <div><span class="muted">League rank</span><b class="bc big">{place}</b><span class="muted">of {standings.length}{st.seeds.includes(session.human) ? ` · seed ${session.seedOf(session.human)}` : ""}</span></div>
    {#if mine}
      <div><span class="muted">Points</span><b class="bc big">{mine.points_for}–{mine.points_against}</b><span class="muted">{mine.points_for - mine.points_against >= 0 ? "+" : ""}{mine.points_for - mine.points_against}</span></div>
    {/if}
    <div><span class="muted">Team OVR</span><Ovr ovr={me.ovr.overall} size="1.6rem" /><span class="muted">OFF {Math.round(me.ovr.offense)} · DEF {Math.round(me.ovr.defense)}</span></div>
  </div>
  {/if}
  <h2 class="bc">Playoffs</h2>
  <Bracket {session} {rev} onopen={(i) => (box = i)} compact={st.roundLabels.length > 2} crown={false} />
  {#if awards}
    <h2 class="bc">Awards</h2>
    <div class="award-grid">
      {#each AWARDS as [k, label] (k)}
        {@const id = awards[k]}
        {@const n = id !== null ? session.names[String(id)] : null}
        {@const l = id !== null ? seasonLines.get(id) : undefined}
        <button class="award-card" class:me={n?.[3] === session.human} disabled={id === null} onclick={() => id !== null && onplayer(id)}>
          <span class="bc label">{label}</span>
          {#if n}
            <span class="who">
              <TeamTag team={session.teams[n[3]]} />
              <b>{n[0]}</b> <span class="muted">{n[2]}</span>
              <Ovr ovr={n[4]} pct={n[5]} size="0.75rem" />
            </span>
            {#if l}<span class="muted line">{statLine(l, n[2])}</span>{/if}
          {:else}
            <span class="muted">—</span>
          {/if}
        </button>
      {/each}
    </div>
    {#if me}
      {@const honored = honors(awards)}
      {#if honored.length}
        <h2 class="bc">Your honors</h2>
        <ul class="honors">{#each honored as h (h)}<li>{h}</li>{/each}</ul>
      {/if}
    {/if}
  {/if}
  <div class="row">
    <button class="primary" onclick={onexit}>Back to the title screen</button>
    <button onclick={onroster}>Roster</button>
  </div>
</section>

{#if box !== null}<BoxSheet {session} game={box} onclose={() => (box = null)} />{/if}

<style>
  .summary {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(9rem, 1fr));
    gap: 0.6rem;
    margin: 0.4rem 0;
  }
  .summary > div {
    display: grid;
    justify-items: start;
    gap: 0.1rem;
    padding: 0.5rem 0.7rem;
    background: rgba(0, 0, 0, 0.22);
    border-radius: 6px;
  }
  .summary .big {
    font-size: var(--t-2xl);
    line-height: 1.1;
  }
  .award-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(16rem, 100%), 1fr));
    gap: 0.5rem;
  }
  .award-card {
    display: grid;
    align-content: start;
    gap: 0.2rem;
    padding: 0.5rem 0.6rem;
    text-align: left;
    background: rgba(0, 0, 0, 0.22);
    min-width: 0;
  }
  .award-card .label {
    color: var(--gold);
    font-size: var(--t-sm);
  }
  .award-card .who {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    flex-wrap: wrap;
  }
  .award-card.me b {
    color: var(--gold);
  }
  .award-card .line {
    font-size: var(--t-xs);
  }
  .honors {
    margin: 0.2rem 0 0.8rem;
    padding-left: 1.2rem;
  }
  .banner {
    padding: 0.8rem 1rem;
    font-size: var(--t-2xl);
    border-radius: 6px;
    margin-bottom: 0.6rem;
  }
  h1 {
    margin: 0 0 0.6rem;
    font-size: var(--t-2xl);
  }
  h2 {
    margin: 1rem 0 0.4rem;
    font-size: var(--t-lg);
    color: var(--gold);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem 1rem;
    align-items: center;
  }
</style>
