<script lang="ts">
  // Picks a team, wherever a page shows one team's: closed, its logo, tag
  // and full name with ‹ › beside it to step through the league (every
  // team's as wide, so the arrows stay put); open,
  // every team by division (and conference) with its record, yours marked.
  // Typing filters by city, nickname or abbreviation; the arrows move,
  // Enter picks, Escape closes. With `all`, the first choice (−1) is every
  // team, under that name.
  import { CONFERENCES, record, type Session, type Team } from "../lib/league";
  import TeamLogo from "./TeamLogo.svelte";
  import TeamTag from "./TeamTag.svelte";

  type Props = { session: Session; value: number; all?: string; onpick?: (team: number) => void };
  let { session, value = $bindable(), all = undefined, onpick = undefined }: Props = $props();

  const uid = $props.id();
  let open = $state(false);
  let query = $state("");
  /** The team the arrows are on. */
  let active = $state(-1);
  let root: HTMLDivElement;
  let trigger: HTMLButtonElement;
  let input = $state<HTMLInputElement>();
  let place = $state("");

  const divisions = $derived.by(() => {
    const out: Team[][] = [];
    for (const t of session.teams) (out[t.division] ??= []).push(t);
    return out;
  });
  /** Every choice in order, for ‹ › and the arrows. */
  const order = $derived([...(all ? [-1] : []), ...divisions.flat().map((t) => t.id)]);
  const words = (t: Team) => [t.abbr, t.name, ...t.name.split(" ")].map((w) => w.toLowerCase());
  const fits = (t: Team, q: string) => q === "" || words(t).some((w) => w.startsWith(q));
  const q = $derived(query.trim().toLowerCase());
  const shown = $derived(order.filter((id) => (id < 0 ? q === "" : fits(session.teams[id], q))));
  const at = $derived(shown.includes(active) ? active : shown[0]);
  const chosen = $derived(session.teams[value] ?? null);

  function pick(id: number) {
    value = id;
    onpick?.(id);
    close();
  }
  function step(by: number) {
    const k = order.indexOf(value);
    value = order[(k + by + order.length) % order.length];
    onpick?.(value);
  }
  function show() {
    // Under the button, kept on the screen.
    const r = trigger.getBoundingClientRect();
    const width = Math.min(innerWidth - 16, divisions.length > 4 ? 1080 : Math.max(420, 270 * Math.min(4, divisions.length)));
    const left = Math.max(8, Math.min(r.left, innerWidth - width - 8));
    place = `left:${left}px; top:${r.bottom + 4}px; width:${width}px; max-height:${innerHeight - r.bottom - 12}px`;
    query = "";
    active = value;
    open = true;
    queueMicrotask(() => input?.focus());
  }
  function close(refocus = true) {
    if (!open) return;
    open = false;
    if (refocus) trigger.focus();
  }

  function key(e: KeyboardEvent) {
    const k = shown.indexOf(at);
    let to: number | null = null;
    if (e.key === "ArrowDown") to = shown[Math.min(shown.length - 1, k + 1)];
    else if (e.key === "ArrowUp") to = shown[Math.max(0, k - 1)];
    else if ((e.key === "ArrowRight" || e.key === "ArrowLeft") && q === "" && at >= 0) {
      // The same row of the next division over.
      const d = session.teams[at].division;
      const next = divisions[d + (e.key === "ArrowRight" ? 1 : -1)];
      if (next) to = next[Math.min(next.length - 1, divisions[d].findIndex((t) => t.id === at))].id;
    } else if (e.key === "Enter") {
      if (at !== undefined) pick(at);
    } else if (e.key === "Escape") close();
    else if (e.key === "Tab") return close(false);
    else return;
    e.preventDefault();
    e.stopPropagation();
    if (to !== null && to !== undefined) {
      active = to;
      document.getElementById(`${uid}-${to}`)?.scrollIntoView({ block: "nearest" });
    }
  }
</script>

<svelte:window
  onpointerdown={(e) => open && !root.contains(e.target as Node) && close(false)}
  onresize={() => close(false)}
/>

<div class="picker" bind:this={root}>
  <button class="step" onclick={() => step(-1)} aria-label="Previous team" title="Previous team">‹</button>
  <button class="current" bind:this={trigger} onclick={() => (open ? close() : show())} aria-haspopup="listbox" aria-expanded={open} title="Pick a team">
    {#if chosen}
      <TeamLogo team={chosen} size="1.5rem" /> <TeamTag team={chosen} name />
    {:else}
      <b>{all}</b>
    {/if}
    <span class="more" aria-hidden="true">▾</span>
  </button>
  <button class="step" onclick={() => step(1)} aria-label="Next team" title="Next team">›</button>

  {#if open}
    <div class="panel" style={place}>
      <input
        bind:this={input}
        bind:value={query}
        onkeydown={key}
        oninput={() => (active = shown[0] ?? -1)}
        type="text"
        placeholder="City, nickname or abbreviation"
        autocomplete="off"
        spellcheck="false"
        role="combobox"
        aria-label="Find a team"
        aria-expanded="true"
        aria-controls="{uid}-list"
        aria-activedescendant={at === undefined ? undefined : `${uid}-${at}`}
      />
      <div id="{uid}-list" role="listbox" aria-label="Teams">
        {#if all && q === ""}
          <button id="{uid}--1" class="team all" role="option" tabindex="-1" aria-selected={value === -1} class:at={at === -1} onclick={() => pick(-1)}>{all}</button>
        {/if}
        <div class="grid" class:wide={divisions.length > 4}>
          {#each divisions as teams, d (d)}
            {@const list = teams.filter((t) => shown.includes(t.id))}
            {#if list.length}
              <div role="group" aria-label={session.divisionName(d)}>
                <div class="bc division" aria-hidden="true">
                  {#if session.state.conferences > 1}<span class="conf">{CONFERENCES[session.conferenceOf(teams[0].id)]}</span>{/if}
                  {session.divisionName(d).replace(/^(Red|Blue) /, "")}
                </div>
                {#each list as t (t.id)}
                  <button id="{uid}-{t.id}" class="team" role="option" tabindex="-1" aria-selected={value === t.id} class:at={at === t.id} onclick={() => pick(t.id)}>
                    <TeamLogo team={t} size="1.4rem" />
                    <TeamTag team={t} />
                    <span class="name">{t.name}</span>
                    {#if t.id === session.human}<span class="you bc">You</span>{/if}
                    <span class="rec">{record(t.record)}</span>
                  </button>
                {/each}
              </div>
            {/if}
          {/each}
        </div>
        {#if shown.length === 0}<p class="muted">No team matches.</p>{/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .picker {
    display: inline-flex;
    align-items: stretch;
    gap: 0.2rem;
  }
  .current {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    width: 19rem;
    min-width: 0;
    font-size: var(--t-md);
    white-space: nowrap;
  }
  .current :global(.team-name) {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .more {
    margin-left: auto;
  }
  .step {
    padding: 0 0.55rem;
    font-size: var(--t-xl);
    line-height: 1;
  }
  .panel {
    position: fixed;
    z-index: 40;
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    padding: 0.6rem;
    background: #10251a;
    border: 1px solid rgba(255, 255, 255, 0.25);
    border-radius: 8px;
    box-shadow: 0 14px 36px rgba(0, 0, 0, 0.6);
  }
  input {
    width: 100%;
  }
  [role="listbox"] {
    overflow: auto;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(15.5rem, 1fr));
    gap: 0.5rem 0.8rem;
  }
  .division {
    margin: 0 0 0.15rem;
    font-size: var(--t-sm);
    color: var(--gold);
  }
  .conf {
    color: var(--ink);
  }
  .team {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    width: 100%;
    padding: 0.22rem 0.35rem;
    text-align: left;
    background: none;
    border-color: transparent;
  }
  .team.all {
    width: auto;
    margin-bottom: 0.3rem;
    font-weight: 700;
    border-color: var(--line);
  }
  .team .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .team.at {
    background: rgba(255, 255, 255, 0.12);
    border-color: rgba(255, 255, 255, 0.4);
  }
  .team[aria-selected="true"] {
    background: rgba(244, 239, 225, 0.22);
  }
  .you {
    font-size: var(--t-xs);
    color: var(--gold);
  }
  .rec {
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  @media (max-width: 640px) {
    .picker {
      max-width: 100%;
    }
    .current {
      flex: 0 1 19rem;
    }
  }
</style>
