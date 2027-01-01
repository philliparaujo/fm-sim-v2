<script lang="ts">
  // The fullback and the two kick returners: the best candidates for each,
  // with the ratings the job uses, and who's a starter elsewhere (returning
  // tires him and risks an injury). Returners rank by the score automatic
  // goes by (`depth::return_score`), sent from Rust; the first returner
  // also returns punts. Fullbacks are your backs and tight ends, by lead
  // blocking. Each list is the best few healthy ones until "Show all".
  // Any name opens the player.
  import Ovr from "../components/Ovr.svelte";
  import PlayerDetail from "../components/PlayerDetail.svelte";
  import { keep } from "../lib/keep.svelte";
  import { after, gradeColor, parse, slotOf, type DepthView, type PlayerView, type Session } from "../lib/league";

  let { session, rev, changed }: { session: Session; rev: number; changed: () => Promise<void> } = $props();

  /** Healthy candidates listed until "Show all", plus anyone already in the job. */
  const TOP = 6;
  const FULLBACK = ["LBK", "RBK", "PBK", "STR", "SPD"];
  const RETURNER = ["SPD", "ACC", "JKM", "BSC", "FLD"];

  const team = $derived(session.human);
  const chart = $derived(after(rev, () => parse<DepthView>(session.league.depthChart(team))));
  const players = $derived(after(rev, () => parse<PlayerView[]>(session.league.roster(team))));
  const get = (p: PlayerView, attr: string) => p.ratings.find((r) => r.attr === attr);
  const score = (p: PlayerView) => chart.returnScores[String(p.id)] ?? 0;

  /** The tight end who plays fullback when nobody's named: the one after the formation's own. */
  const nextTe = $derived((chart.order.TE ?? []).filter((id) => !players.find((p) => p.id === id)?.out)[1] ?? null);
  const fullback = $derived(chart.fullback ?? nextTe);

  const ui = keep("specials", () => ({ returners: false, backs: false }));
  const allReturners = $derived(ui.returners);
  const allBacks = $derived(ui.backs);
  const ranked = (all: PlayerView[], by: (p: PlayerView) => number) => [...all].sort((a, b) => by(b) - by(a));
  const short = (sorted: PlayerView[], keep: (number | null)[]) => {
    const top = sorted.filter((p) => p.out === 0).slice(0, TOP);
    return sorted.filter((p) => top.includes(p) || keep.includes(p.id));
  };
  const everyBack = $derived(ranked(players.filter((p) => p.group === "RB" || p.group === "TE"), (p) => get(p, "LBK")?.rating ?? 0));
  const everyReturner = $derived(ranked(players.filter((p) => !["QB", "OL", "DL", "K", "P"].includes(p.group)), score));
  const fewBacks = $derived(short(everyBack, [fullback]));
  const fewReturners = $derived(short(everyReturner, chart.returners));
  const backs = $derived(allBacks ? everyBack : fewBacks);
  const returners = $derived(allReturners ? everyReturner : fewReturners);

  let error = $state("");
  let detail = $state<{ id: number; list: number[] } | null>(null);
  async function apply(result: string) {
    error = "";
    try {
      parse<null>(result);
      await changed();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  const setFullback = (id: number | null) => apply(session.league.setFullback(team, BigInt(id ?? -1)));
  const setReturner = (slot: number, id: number | null) => apply(session.league.setReturner(team, slot, BigInt(id ?? -1)));
  const JOBS = [
    ["KR1", "First kick returner, and punts"],
    ["KR2", "Second kick returner"],
  ] as const;
</script>

{#snippet name(p: PlayerView, list: PlayerView[])}
  <td>
    <button class="link" onclick={() => (detail = { id: p.id, list: list.map((x) => x.id) })}>{p.name}</button>
    <span class="muted">{p.position}</span>
    {#if p.out > 0}<span class="out">OUT {p.out}</span>{/if}
  </td>
{/snippet}
{#snippet about(p: PlayerView)}
  {@const slot = slotOf(chart, p)}
  <td><Ovr ovr={p.ovr} pct={p.pct} size="0.8rem" /></td>
  <td class="starts">{#if slot}<span title="Already on the field as a starter">{slot} starter</span>{/if}</td>
{/snippet}
{#snippet cells(p: PlayerView, attrs: string[])}
  {#each attrs as a (a)}
    {@const r = get(p, a)}
    <td class="num" title={r ? `${r.name}: ${r.grade}` : undefined} style:color={r ? gradeColor(r.grade) : undefined}>{r?.rating}</td>
  {/each}
{/snippet}

<div class="specials table">
  {#if error}<p class="out">{error}</p>{/if}
  <section class="felt-panel">
    <header>
      <h2 class="bc" title="Two men go back for kickoffs; KR1 also returns punts. Automatic picks the best scores among players who aren't your top starters: returning tires a man and can get him hurt.">Kick returners</h2>
    </header>
    <div class="scroll">
      <table class="stats">
        <thead>
          <tr>
            <th>Player</th><th></th><th>OVR</th><th></th>
            {#each RETURNER as a (a)}<th>{a}</th>{/each}
            <th title="40% speed, 20% acceleration, 20% juke, 10% ball security, 10% fielding">Return score</th>
          </tr>
        </thead>
        <tbody>
          {#each returners as p (p.id)}
            <tr class:picked={chart.returners.includes(p.id)}>
              {@render name(p, returners)}
              <td class="pick">
                {#each JOBS as [job, what], slot (job)}
                  {@const has = chart.returners[slot] === p.id}
                  <button class:active={has} title={what} aria-pressed={has} disabled={p.out > 0} onclick={() => setReturner(slot, p.id)}>{job}</button>
                {/each}
              </td>
              {@render about(p)}
              {@render cells(p, RETURNER)}
              <td class="num"><b>{score(p).toFixed(1)}</b></td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <div class="auto">
      {#if everyReturner.length > fewReturners.length}
        <button aria-expanded={allReturners} onclick={() => (ui.returners = !allReturners)}>{allReturners ? "Show fewer" : `Show all ${everyReturner.length}`}</button>
      {/if}
      {#each JOBS as [job], slot (job)}
        {#if chart.namedReturners[slot] !== null}
          <button onclick={() => setReturner(slot, null)}>Set {job} to automatic</button>
        {/if}
      {/each}
    </div>
  </section>

  <section class="felt-panel">
    <header>
      <h2 class="bc" title="The lead blocker in I formations. Automatic uses your next tight end after the ones the formation already has. Two-back sets play your second RB instead.">Fullback</h2>
    </header>
    <div class="scroll">
      <table class="stats">
        <thead>
          <tr>
            <th>Player</th><th></th><th>OVR</th><th></th>
            {#each FULLBACK as a (a)}<th>{a}</th>{/each}
          </tr>
        </thead>
        <tbody>
          {#each backs as p (p.id)}
            <tr class:picked={fullback === p.id}>
              {@render name(p, backs)}
              <td class="pick">
                <button class:active={fullback === p.id} aria-pressed={fullback === p.id} disabled={p.out > 0} onclick={() => setFullback(p.id)}>FB</button>
              </td>
              {@render about(p)}
              {@render cells(p, FULLBACK)}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <div class="auto">
      {#if everyBack.length > fewBacks.length}
        <button aria-expanded={allBacks} onclick={() => (ui.backs = !allBacks)}>{allBacks ? "Show fewer" : `Show all ${everyBack.length}`}</button>
      {/if}
      {#if chart.fullback !== null}
        <button onclick={() => setFullback(null)}>Set to automatic</button>
      {/if}
    </div>
  </section>
</div>

{#if detail}
  {@const d = detail}
  <PlayerDetail
    {session}
    id={d.id}
    colors={session.team?.colors}
    pattern={session.team?.pattern}
    teamName={session.team?.name}
    list={d.list}
    onnav={(id) => (detail = { ...d, id })}
    onclose={() => (detail = null)}
    onposition={() => void changed()}
  />
{/if}

<style>
  .specials {
    min-height: 100%;
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(34rem, 100%), 1fr));
    gap: 0.8rem;
    align-content: start;
    align-items: start;
  }
  h2 {
    margin: 0;
    font-size: var(--t-lg);
    color: var(--gold);
  }
  p {
    margin: 0.2rem 0 0.6rem;
    font-size: var(--t-sm);
  }
  .scroll {
    overflow-x: auto;
  }
  td b {
    display: inline-block;
    min-width: 1.5em;
    margin-left: 0.25rem;
    font-family: var(--bc);
    text-align: left;
  }
  .picked {
    background: rgba(244, 239, 225, 0.09);
  }
  .starts {
    font-size: var(--t-xs);
    color: var(--gold);
  }
  .pick button {
    padding: 0.15rem 0.5rem;
  }
  .specials :global(table.stats :is(th, td)) {
    padding-inline: 0.35rem;
  }
  .auto {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem 1.2rem;
    margin-top: 0.6rem;
    font-size: var(--t-sm);
  }
  .out {
    color: #ff8a7a;
    font-weight: 700;
  }
</style>
