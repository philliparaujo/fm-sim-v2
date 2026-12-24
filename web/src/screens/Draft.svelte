<script lang="ts">
  // The draft, on the table: the prospects as cards, the order, your picks.
  // The CPU picks one at a time ("Next pick", with the pick announced),
  // one at a time on a timer up to your pick ("Watch to my pick", `PACES`
  // seconds a pick, stoppable), or all the way to you at once; you pick a
  // card (or take the suggestion), or let the CPU finish the draft for you.
  // Beside it: your top needs (starting talent and depth, `draft::needs`),
  // your roster's count at each position against what it wants (red
  // short, white enough, green plenty), your picks and the latest ones. A
  // prospect's full card steps through the list shown with arrows. After
  // the draft: every pick in order, or grouped by team. A spectator has no
  // pick: the CPU's picks are watched one at a time or simmed to the end,
  // with only the latest picks beside the pool.
  import HeadCount from "../components/HeadCount.svelte";
  import Ovr from "../components/Ovr.svelte";
  import PlayerCard from "../components/PlayerCard.svelte";
  import PlayerDetail from "../components/PlayerDetail.svelte";
  import TeamTag from "../components/TeamTag.svelte";
  import { after, POSITIONS, parse, type DraftView, type Need, type Pick, type PlayerView, type Session } from "../lib/league";

  type Props = { session: Session; rev: number; changed: () => Promise<void>; ondone: () => void };
  let { session, rev, changed, ondone }: Props = $props();

  let filter = $state<string>("All");
  let shown = $state(60);
  let detail = $state<number | null>(null);
  let error = $state("");
  let busy = $state(false);

  const st = $derived(after(rev, () => session.state));
  const draft = $derived(after(rev, () => parse<DraftView>(session.league.draft())));
  const onClock = $derived(st.onClock);
  const myTurn = $derived(st.stage === "Draft" && onClock === session.human);
  /** Every prospect's card. Drafting doesn't change them, so they're read once. */
  // svelte-ignore state_referenced_locally
  const cards = new Map(parse<PlayerView[]>(session.league.draftPool()).map((p) => [p.id, p]));
  const left = $derived(draft.pool.map((id) => cards.get(id)).filter((p): p is PlayerView => p !== undefined));
  const filtered = $derived(left.filter((p) => filter === "All" || p.group === filter || p.position === filter));
  const pool = $derived(filtered.slice(0, shown));
  const needOf = $derived(new Map(draft.needs.map((n) => [n.position, n])));
  const counts = $derived(POSITIONS.map((pos) => needOf.get(pos)).filter((n): n is Need => n !== undefined));
  const topNeeds = $derived(draft.needs.filter((n) => n.score > 0.5).slice(0, 5));
  /** Why a position is a need, in words. */
  function why(n: Need): string[] {
    const parts: string[] = [];
    const empty = n.starting - n.starters.length;
    if (empty > 0) parts.push(empty === 1 ? "a starting spot empty" : `${empty} starting spots empty`);
    const weak = n.starters.filter((o) => o < n.bar);
    if (weak.length) parts.push(`${weak.length === 1 ? "Weak starter" : `${weak.length} weak starters`} (${weak.join(", ")} OVR)`);
    if (n.have < n.want) parts.push(`Thin: ${n.have} of ${n.want}`);
    return parts.length ? parts.map((x) => x[0].toUpperCase() + x.slice(1)) : ["Could be better"];
  }
  const take_label = $derived.by(() => {
    const p = cards.get(draft.suggestion ?? 0);
    return p ? `${p.position} ${p.name}` : "";
  });
  const teams = $derived(Math.max(1, draft.order.length / Math.max(1, draft.rounds)));
  const inRound = $derived(((st.pick - 1) % teams) + 1);
  const recent = $derived([...draft.picks].reverse().slice(0, 14));
  const myPicks = $derived(draft.picks.filter((p) => p.team === session.human && p.player));
  const upNext = $derived(draft.order.slice(draft.picks.length, draft.picks.length + 12));

  async function act(f: () => void) {
    busy = true;
    error = "";
    try {
      f();
      await changed();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  /** The pick just made, announced at the top. */
  let announced = $state<Pick | null>(null);

  const next = () =>
    act(() => {
      announced = parse<Pick | null>(session.league.draftNext());
    });
  const simToMe = () =>
    act(() => {
      const made = parse<Pick[]>(session.league.draftUntilHuman());
      announced = made[made.length - 1] ?? null;
    });
  const take = (id: number) =>
    act(() => {
      announced = parse<Pick>(session.league.draftPick(id));
    });
  const auto = () => {
    watching = false;
    return act(() => parse<Pick[]>(session.league.autoDraft()));
  };

  // ---- Watch to my pick: one CPU pick every `pace` seconds ----
  const PACES = [1, 2, 3];
  const savedPace = Number(localStorage.getItem("fm-sim-draft-pace"));
  let pace = $state(PACES.includes(savedPace) ? savedPace : 2);
  let watching = $state(false);
  $effect(() => {
    try {
      localStorage.setItem("fm-sim-draft-pace", String(pace));
    } catch {
      // Not remembered.
    }
  });
  $effect(() => {
    if (!watching) return;
    if (myTurn || st.stage !== "Draft") {
      watching = false;
      return;
    }
    const timer = setTimeout(() => void next(), pace * 1000);
    return () => clearTimeout(timer);
  });

  // ---- After the draft ----
  let historyBy = $state<"pick" | "team">("pick");
  let historyTeam = $state(-1);
  const made = $derived(draft.picks.filter((p) => p.player && (historyTeam < 0 || p.team === historyTeam)));
  const byTeam = $derived(
    session.teams
      .filter((t) => historyTeam < 0 || t.id === historyTeam)
      .map((t) => [t, draft.picks.filter((p) => p.team === t.id && p.player)] as const),
  );
  /** A drafted player's OVR and percentile (he's on a roster now). */
  const ovrOf = (id: number) => session.ovr(id);
  const posOf = (id: number) => session.names[String(id)]?.[2] ?? "";
</script>

<div class="draft table">
  {#if st.stage !== "Draft"}
    <div class="felt-panel history">
      <div class="hist-head">
        <h2 class="bc">Draft results</h2>
        <span class="views">
          <button class:active={historyBy === "pick"} onclick={() => (historyBy = "pick")}>In order</button>
          <button class:active={historyBy === "team"} onclick={() => (historyBy = "team")}>By team</button>
        </span>
        <select bind:value={historyTeam} aria-label="Team">
          <option value={-1}>Every team</option>
          {#each session.teams as t (t.id)}<option value={t.id}>{t.name}{t.id === session.human ? " (you)" : ""}</option>{/each}
        </select>
        {#if st.week === 0}<button class="primary" onclick={ondone}>On to the season</button>{/if}
      </div>
      {#snippet row(p: Pick, team = true)}
        {@const o = ovrOf(p.player)}
        <tr class:me={p.team === session.human} onclick={() => (detail = p.player)}>
          <td class="muted">{p.round}.{((p.overall - 1) % teams) + 1}</td>
          <td class="muted">{p.overall}</td>
          {#if team}<td><TeamTag team={session.teams[p.team]} /></td>{/if}
          <td class="pl">{session.name(p.player)}</td>
          <td>{posOf(p.player)}</td>
          <td>{#if o}<Ovr ovr={o.ovr} pct={o.pct} size="0.8rem" />{/if}</td>
        </tr>
      {/snippet}
      {#if historyBy === "pick"}
        <table class="stats">
          <thead><tr><th>Rd</th><th>#</th><th>Team</th><th class="pl">Player</th><th>Pos</th><th>OVR</th></tr></thead>
          <tbody>{#each made as p (p.overall)}{@render row(p)}{/each}</tbody>
        </table>
      {:else}
        <div class="by-team">
          {#each byTeam as [t, picks] (t.id)}
            <section class:me={t.id === session.human}>
              <h3><TeamTag team={t} name /></h3>
              <table class="stats">
                <tbody>{#each picks as p (p.overall)}{@render row(p, false)}{/each}</tbody>
              </table>
            </section>
          {/each}
        </div>
      {/if}
    </div>
  {:else}
    <div class="clock felt-panel" class:mine={myTurn}>
      <div class="bc big">
        Round {st.round} of {draft.rounds}, pick {inRound} <span class="muted overall">({st.pick} of {draft.order.length} overall)</span>:
        {#if myTurn}<span class="you">You're on the clock</span>{:else}{session.teams[onClock ?? 0]?.name} on the clock{/if}
      </div>
      {#if announced && announced.player}
        {@const o = ovrOf(announced.player)}
        <div class="announce">
          <span class="muted">Pick {announced.overall}:</span>
          <TeamTag team={session.teams[announced.team]} />
          <span>take <b>{session.name(announced.player)}</b>, {posOf(announced.player)}</span>
          {#if o}<Ovr ovr={o.ovr} pct={o.pct} size="0.9rem" />{/if}
        </div>
      {/if}
      <div class="actions">
        {#if !myTurn}
          <button class="primary" disabled={busy || watching} onclick={next}>Next pick</button>
          {#if watching}
            <button class="primary" onclick={() => (watching = false)}>Stop</button>
          {:else}
            <button disabled={busy} onclick={() => (watching = true)} title={session.spectator ? "The CPU picks one at a time to the end" : "The CPU picks one at a time until you're on the clock"}
              >{session.spectator ? "Watch the draft" : "Watch to my pick"}</button
            >
          {/if}
          <label class="pace" title="Seconds a pick">
            <select bind:value={pace} aria-label="Seconds a pick">
              {#each PACES as s (s)}<option value={s}>{s} s/pick</option>{/each}
            </select>
          </label>
          {#if !session.spectator}<button disabled={busy || watching} onclick={simToMe}>Sim to my pick</button>{/if}
        {/if}
        {#if myTurn && draft.suggestion}
          <button class="primary" disabled={busy} onclick={() => take(draft.suggestion ?? 0)}>
            Take the suggestion: {take_label}
          </button>
        {/if}
        <button disabled={busy} onclick={auto}>{session.spectator ? "Sim the rest of the draft" : "Auto-draft the rest"}</button>
      </div>
      <div class="order">
        <span class="muted">Next:</span>
        {#each upNext as t, k (k)}
          <span class="slot" class:me={t === session.human}><TeamTag team={session.teams[t]} /></span>
        {/each}
      </div>
      {#if error}<p class="error">{error}</p>{/if}
    </div>

    <div class="layout">
      <section>
        <div class="filters">
          {#each ["All", ...POSITIONS] as pos (pos)}
            <button class:active={filter === pos} onclick={() => ((filter = pos), (shown = 60))}>{pos}</button>
          {/each}
        </div>
        <div class="cards">
          {#each pool as p (p.id)}
            <PlayerCard compact player={p} selected={p.id === draft.suggestion} note={p.id === draft.suggestion ? "Suggested" : ""} onclick={() => (detail = p.id)}>
              {#if myTurn}
                <button
                  class="primary take"
                  disabled={busy || p.group in draft.blocked}
                  title={draft.blocked[p.group] ?? ""}
                  onclick={(e) => {
                    e.stopPropagation();
                    void take(p.id);
                  }}>Draft</button
                >
              {/if}
            </PlayerCard>
          {/each}
        </div>
        {#if filtered.length > shown}
          <button class="more" onclick={() => (shown += 60)}>Show more <span class="muted">({filtered.length - shown} left)</span></button>
        {/if}
      </section>
      <aside class="felt-panel">
        {#if !session.spectator}
        <h3 class="bc">Top needs</h3>
        {#each topNeeds as n, k (n.position)}
          <button class="need" onclick={() => ((filter = n.position), (shown = 60))} title="Show {n.position} prospects">
            <span class="rank">{k + 1}</span>
            <b>{n.position}</b>
            <span class="why">{#each why(n) as w (w)}<span>{w}</span>{/each}</span>
          </button>
        {:else}
          <div class="muted">No glaring needs.</div>
        {/each}
        <h3 class="bc">Your roster</h3>
        <div class="counts">
          {#each counts as n (n.position)}<HeadCount need={n} />{/each}
        </div>
        <h3 class="bc">Your picks</h3>
        {#each myPicks as p (p.overall)}
          {@const o = ovrOf(p.player)}
          <div class="pick">R{p.round}.{p.overall} {posOf(p.player)} {session.name(p.player)} {#if o}<Ovr ovr={o.ovr} pct={o.pct} size="0.75rem" />{/if}</div>
        {:else}
          <div class="muted">None yet</div>
        {/each}
        {/if}
        <h3 class="bc">Latest picks</h3>
        {#each recent as p (p.overall)}
          {@const o = p.player ? ovrOf(p.player) : null}
          <div class="pick">
            <span class="muted">{p.overall}.</span> <TeamTag team={session.teams[p.team]} /> {p.player ? `${posOf(p.player)} ${session.name(p.player)}` : "passed"}
            {#if o}<Ovr ovr={o.ovr} pct={o.pct} size="0.75rem" />{/if}
          </div>
        {/each}
      </aside>
    </div>
  {/if}
</div>

{#if detail !== null}
  <PlayerDetail league={session.league} id={detail} onclose={() => (detail = null)} list={filtered.map((p) => p.id)} onnav={(id) => (detail = id)}>
    {#snippet actions(p)}
      {#if myTurn && draft.pool.includes(p.id)}
        <button
          class="primary"
          disabled={busy || p.group in draft.blocked}
          title={draft.blocked[p.group] ?? ""}
          onclick={async () => {
            await take(p.id);
            detail = null;
          }}>Draft {p.position} {p.name}</button
        >
      {/if}
    {/snippet}
  </PlayerDetail>
{/if}

<style>
  .draft {
    min-height: 100%;
    display: flex;
    flex-direction: column;
    gap: 0.9rem;
  }
  .announce {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.35rem;
    margin-top: 0.4rem;
    font-size: 1.05rem;
  }
  .clock.mine {
    border-color: var(--gold);
    box-shadow: 0 0 0 2px var(--gold);
  }
  .big {
    font-size: 1.3rem;
  }
  .you {
    color: var(--gold);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    margin: 0.5rem 0;
  }
  .order {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem;
    align-items: center;
    font-size: 0.8rem;
  }
  .slot {
    display: inline-flex;
    border-radius: 3px;
  }
  .slot.me {
    outline: 2px solid var(--gold);
  }
  .layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 16rem;
    gap: 1rem;
    align-items: start;
  }
  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem;
    margin-bottom: 0.7rem;
  }
  .layout .cards {
    grid-template-columns: repeat(auto-fill, minmax(9.5rem, 1fr));
    gap: 0.5rem;
  }
  .take {
    margin-top: 0.15rem;
    padding: 0.15rem 0.4rem;
    width: 100%;
  }
  .more {
    margin-top: 0.8rem;
  }
  aside h3 {
    margin: 0.6rem 0 0.3rem;
    color: var(--gold);
    font-size: 0.95rem;
  }
  aside h3:first-child {
    margin-top: 0;
  }
  .overall {
    font-size: 0.9rem;
  }
  .counts {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    font-size: 0.85rem;
  }
  .need {
    display: grid;
    grid-template-columns: 1.1rem 2.2rem 1fr;
    gap: 0.3rem;
    width: 100%;
    text-align: left;
    background: none;
    border: none;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    padding: 0.25rem 0;
    font-size: 0.82rem;
    color: inherit;
    align-items: baseline;
  }
  .need:hover {
    background: rgba(255, 255, 255, 0.06);
  }
  .need .rank {
    color: var(--gold);
    font-family: var(--bc);
  }
  .need .why {
    display: flex;
    flex-direction: column;
    opacity: 0.85;
  }
  .pick {
    font-size: 0.82rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .error {
    color: #ff8a7a;
  }
  .pace select {
    padding: 0.3rem 0.3rem;
  }
  .history {
    overflow-x: auto;
  }
  .history > table {
    max-width: 40rem;
  }
  .hist-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 0.8rem;
    margin-bottom: 0.6rem;
  }
  .hist-head h2 {
    margin: 0;
    color: var(--gold);
  }
  .views {
    display: flex;
    gap: 0.25rem;
  }
  .history tr {
    cursor: pointer;
  }
  .history tr:hover td {
    background: rgba(255, 255, 255, 0.05);
  }
  .history tr.me td {
    background: rgba(227, 182, 76, 0.1);
  }
  .history td.pl,
  .history th.pl {
    text-align: left;
  }
  .by-team {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(19rem, 1fr));
    gap: 0.7rem;
  }
  .by-team section {
    padding: 0.4rem 0.5rem;
    background: rgba(0, 0, 0, 0.18);
    border-radius: 6px;
  }
  .by-team section.me {
    box-shadow: 0 0 0 1px var(--gold);
  }
  .by-team h3 {
    margin: 0 0 0.25rem;
    font-size: 0.95rem;
  }
  @media (max-width: 760px) {
    .layout {
      grid-template-columns: 1fr;
    }
  }
</style>
