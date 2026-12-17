<script lang="ts">
  // The draft, on the table: the prospects as cards, the order, your picks.
  // The CPU picks one at a time ("Next pick", with the pick announced) or
  // all the way to you; you pick a card (or take the suggestion), or let
  // the CPU finish the draft for you. Beside it: your top needs (starting
  // talent and depth, `draft::needs`), your roster's count at each position
  // against what it wants (red short, white enough, green plenty), your
  // picks and the latest ones. A prospect's full card steps through the
  // list shown with arrows.
  import Ovr from "../components/Ovr.svelte";
  import PlayerCard from "../components/PlayerCard.svelte";
  import PlayerDetail from "../components/PlayerDetail.svelte";
  import { after, POSITIONS, parse, type DraftView, type Need, type Pick, type PlayerView, type Session } from "../lib/league";

  type Props = { session: Session; rev: number; changed: () => Promise<void>; ondone: () => void };
  let { session, rev, changed, ondone }: Props = $props();

  let filter = $state<string>("All");
  let shown = $state(48);
  let detail = $state<number | null>(null);
  let error = $state("");
  let busy = $state(false);

  const st = $derived(after(rev, () => session.state));
  const draft = $derived(after(rev, () => parse<DraftView>(session.league.draft())));
  const mine = $derived(after(rev, () => parse<PlayerView[]>(session.league.roster(session.human))));
  const onClock = $derived(st.onClock);
  const myTurn = $derived(st.stage === "Draft" && onClock === session.human);
  const filtered = $derived(draft.pool.filter((p) => filter === "All" || p.group === filter || p.position === filter));
  const pool = $derived(filtered.slice(0, shown));
  const needOf = $derived(new Map(draft.needs.map((n) => [n.position, n])));
  const counts = $derived(
    POSITIONS.map((pos) => {
      const n = needOf.get(pos);
      const have = mine.filter((p) => p.group === pos).length;
      const want = n?.want ?? 0;
      return { pos, have, want, cap: n?.cap ?? 0, level: have < want ? "short" : have > want ? "plenty" : "enough" };
    }),
  );
  const topNeeds = $derived(draft.needs.filter((n) => n.score > 0.5).slice(0, 5));
  /** Why a position is a need, in words. */
  function why(n: Need): string {
    const parts: string[] = [];
    const empty = n.starting - n.starters.length;
    if (empty > 0) parts.push(empty === 1 ? "a starting spot empty" : `${empty} starting spots empty`);
    const weak = n.starters.filter((o) => o < n.bar);
    if (weak.length) parts.push(`${weak.length === 1 ? "weak starter" : `${weak.length} weak starters`} (${weak.join(", ")} OVR)`);
    if (n.have < n.want) parts.push(`thin: ${n.have} of ${n.want}`);
    return parts.join(" · ") || "could be better";
  }
  const take_label = $derived.by(() => {
    const p = draft.pool.find((x) => x.id === draft.suggestion);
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
  const auto = () => act(() => parse<Pick[]>(session.league.autoDraft()));
  const abbr = (t: number) => session.teams[t]?.abbr ?? "?";
  /** A drafted player's OVR and percentile (he's on a roster now). */
  const ovrOf = (id: number) => session.ovr(id);
  const posOf = (id: number) => session.names[String(id)]?.[2] ?? "";
</script>

<div class="draft table">
  {#if st.stage !== "Draft"}
    <div class="done felt-panel">
      <h2 class="bc">The draft is complete</h2>
      <p>Your class: {myPicks.map((p) => session.name(p.player)).join(", ") || "none"}.</p>
      <button class="primary" onclick={ondone}>On to the season</button>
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
          <span class="slot" style:background={session.teams[announced.team]?.colors[0]}>{abbr(announced.team)}</span>
          <span>take <b>{session.name(announced.player)}</b>, {posOf(announced.player)}</span>
          {#if o}<Ovr ovr={o.ovr} pct={o.pct} size="0.9rem" />{/if}
        </div>
      {/if}
      <div class="actions">
        {#if !myTurn}
          <button class="primary" disabled={busy} onclick={next}>Next pick</button>
          <button disabled={busy} onclick={simToMe}>Sim to my pick</button>
        {/if}
        {#if myTurn && draft.suggestion}
          <button class="primary" disabled={busy} onclick={() => take(draft.suggestion ?? 0)}>
            Take the suggestion: {take_label}
          </button>
        {/if}
        <button disabled={busy} onclick={auto}>Auto-draft the rest</button>
      </div>
      <div class="order">
        <span class="muted">Next:</span>
        {#each upNext as t, k (k)}
          <span class="slot" class:me={t === session.human} style:background={session.teams[t]?.colors[0]}>{abbr(t)}</span>
        {/each}
      </div>
      {#if error}<p class="error">{error}</p>{/if}
    </div>

    <div class="layout">
      <section>
        <div class="filters">
          {#each ["All", ...POSITIONS] as pos (pos)}
            <button class:active={filter === pos} onclick={() => ((filter = pos), (shown = 48))}>{pos}</button>
          {/each}
        </div>
        <div class="cards">
          {#each pool as p (p.id)}
            <PlayerCard player={p} selected={p.id === draft.suggestion} note={p.id === draft.suggestion ? "Suggested" : ""} onclick={() => (detail = p.id)}>
              {#if myTurn}
                <button
                  class="primary take"
                  disabled={busy}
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
          <button class="more" onclick={() => (shown += 48)}>Show more</button>
        {/if}
      </section>
      <aside class="felt-panel">
        <h3 class="bc">Top needs</h3>
        {#each topNeeds as n, k (n.position)}
          <button class="need" onclick={() => ((filter = n.position), (shown = 48))} title="Show {n.position} prospects">
            <span class="rank">{k + 1}</span>
            <b>{n.position}</b>
            <span class="why">{why(n)}</span>
          </button>
        {:else}
          <div class="muted">No glaring needs.</div>
        {/each}
        <h3 class="bc">Your roster</h3>
        <div class="counts">
          {#each counts as c (c.pos)}
            <span class={c.level} title="{c.have} {c.pos}: {c.want} recommended (starters and backups), {c.cap} at most">
              <b>{c.have}</b>/{c.want} {c.pos}
            </span>
          {/each}
        </div>
        <div class="key muted"><span class="short">short</span> · enough · <span class="plenty">plenty</span>, against the recommended depth</div>
        <h3 class="bc">Your picks</h3>
        {#each myPicks as p (p.overall)}
          {@const o = ovrOf(p.player)}
          <div class="pick">R{p.round}.{p.overall} {posOf(p.player)} {session.name(p.player)} {#if o}<Ovr ovr={o.ovr} pct={o.pct} size="0.75rem" />{/if}</div>
        {:else}
          <div class="muted">None yet</div>
        {/each}
        <h3 class="bc">Latest picks</h3>
        {#each recent as p (p.overall)}
          {@const o = p.player ? ovrOf(p.player) : null}
          <div class="pick">
            <span class="muted">{p.overall}.</span> {abbr(p.team)}: {p.player ? `${posOf(p.player)} ${session.name(p.player)}` : "passed"}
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
      {#if myTurn && draft.pool.some((x) => x.id === p.id)}
        <button
          class="primary"
          disabled={busy}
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
    padding: 0.05rem 0.35rem;
    border-radius: 3px;
    color: #fff;
    text-shadow: 0 0 2px #000;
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
  .take {
    margin-top: 0.3rem;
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
  .short {
    color: #ff8a7a;
  }
  .plenty {
    color: #7fe08f;
  }
  .key {
    font-size: 0.72rem;
    margin-top: 0.2rem;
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
  .done {
    max-width: 36rem;
    margin: 2rem auto;
    text-align: center;
  }
  @media (max-width: 760px) {
    .layout {
      grid-template-columns: 1fr;
    }
  }
</style>
