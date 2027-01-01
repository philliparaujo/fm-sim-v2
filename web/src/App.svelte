<script lang="ts">
  // The game: a run from the title screen through the draft, the weeks
  // and the playoffs to the champion and the hall of fame (plan §6, §9
  // Phase 7), with a team of your own or as a spectator (no depth chart or
  // training to run). Five tabs, some with pages of their own on a second
  // row; each opens on the page it was left on, scrolled as it was, and a
  // page keeps its own tabs, filters and sorts (`lib/keep`).
  // This shell owns the run (`Session`) and which screen is up;
  // every change to the run goes through `changed`, which refreshes the
  // cached views and saves the run to its slot.
  import { onMount, tick } from "svelte";
  import AudioControls from "./components/AudioControls.svelte";
  import TagCard from "./components/TagCard.svelte";
  import { sound } from "./lib/audio";
  import { forget } from "./lib/keep.svelte";
  import { record, SPECTATOR_COLORS, type Session } from "./lib/league";
  import { loadSim } from "./lib/sim";
  import Analytics from "./screens/Analytics.svelte";
  import Awards from "./screens/Awards.svelte";
  import Key from "./components/Key.svelte";
  import Depth from "./screens/Depth.svelte";
  import Specials from "./screens/Specials.svelte";
  import Draft from "./screens/Draft.svelte";
  import Hub from "./screens/Hub.svelte";
  import PlayerStats from "./screens/PlayerStats.svelte";
  import Plays from "./screens/Plays.svelte";
  import Roster from "./screens/Roster.svelte";
  import Schedule from "./screens/Schedule.svelte";
  import Standings from "./screens/Standings.svelte";
  import TeamStats from "./screens/TeamStats.svelte";
  import Title from "./screens/Title.svelte";
  import TopPlays from "./screens/TopPlays.svelte";
  import Training from "./screens/Training.svelte";
  import Watch, { type WatchSpec } from "./screens/Watch.svelte";

  type Screen =
    | "title"
    | "draft"
    | "hub"
    | "roster"
    | "depth"
    | "specials"
    | "training"
    | "standings"
    | "schedule"
    | "teams"
    | "players"
    | "analytics"
    | "top"
    | "awards"
    | "plays"
    | "watch";

  let ready = $state(false);
  let failed = $state("");
  let screen = $state<Screen>("title");
  let session = $state.raw<Session | null>(null);
  /** Bumped after every change to the run, so screens re-read it. */
  let rev = $state(0);
  let watchSpec = $state<WatchSpec | null>(null);
  /** The saved play to start the plays screen on, and where it was opened from. */
  let playStart = $state(0);
  let playsFrom = $state<Screen>("hub");
  /** Whether the last save is under way, done, or didn't work. */
  let saved = $state<"saving" | "saved" | "failed">("saved");
  let main: HTMLElement;

  async function changed() {
    if (!session) return;
    session.refresh();
    rev++;
    await save();
  }

  async function save() {
    if (!session) return;
    saved = "saving";
    try {
      await session.save();
      saved = "saved";
    } catch (e) {
      // The run goes on in memory; the header offers another try.
      console.error("saving the run failed", e);
      saved = "failed";
    }
  }

  /** Opens a screen, scrolled to where it was left. */
  async function go(next: Screen) {
    scrolled[screen] = main.scrollTop;
    screen = next;
    const tab = bar?.tabs.find(([, pages]) => pages.some(([s]) => s === next));
    if (tab) last[tab[0]] = next;
    await tick();
    main.scrollTop = scrolled[next] ?? 0;
  }

  /** The run the pages' choices are from. */
  let keptFor = "";
  function start(s: Session) {
    session?.league.free();
    session = s;
    rev++;
    const run = `${s.slot} ${s.seed}`;
    if (run !== keptFor) {
      forget();
      last = {};
      scrolled = {};
      keptFor = run;
    }
    go(s.state.stage === "Draft" ? "draft" : "hub");
  }

  function exit() {
    session?.league.free();
    session = null;
    screen = "title";
  }

  function watch(spec: WatchSpec) {
    watchSpec = spec;
    go("watch");
  }

  function plays(i: number) {
    playStart = i;
    playsFrom = screen;
    go("plays");
  }

  /** A week finished: on to the next one, from the top of the page. */
  async function weekDone() {
    await changed();
    await go("hub");
    main.scrollTop = 0;
  }

  /** Back from a game that isn't the week's last: one watched to the end shows its score now. */
  async function gameLeft() {
    go("hub");
    await changed();
  }

  /** Menu sounds for every control: tabs, primary actions, toggles, closing, and a plain click for the rest. */
  function uiClick(e: MouseEvent) {
    const el = (e.target as Element | null)?.closest("button, summary, input[type=checkbox], input[type=radio]");
    if (!el || (el as HTMLButtonElement).disabled) return;
    if (el.closest("nav")) sound.ui("tab");
    else if (el.matches("input, summary")) sound.ui("toggle");
    else if (el.matches(".primary")) sound.ui("confirm");
    else if (el.matches(".close, [aria-label=Close]")) sound.ui("close");
    else sound.ui("click");
  }
  function uiChange(e: Event) {
    if ((e.target as Element | null)?.matches("select")) sound.ui("toggle");
  }

  onMount(() => {
    const unlock = () => sound.unlock();
    window.addEventListener("pointerdown", unlock);
    window.addEventListener("keydown", unlock);
    window.addEventListener("click", uiClick, true);
    window.addEventListener("change", uiChange, true);
    loadSim()
      .then(() => (ready = true))
      .catch((e: unknown) => (failed = String(e)));
    return () => {
      window.removeEventListener("pointerdown", unlock);
      window.removeEventListener("keydown", unlock);
      window.removeEventListener("click", uiClick, true);
      window.removeEventListener("change", uiChange, true);
    };
  });

  /** The tabs, each with its pages. */
  type Tab = [string, [Screen, string][]];
  const TABS: Tab[] = [
    ["Week", [["hub", "Week"]]],
    [
      "Roster",
      [
        ["roster", "Formation"],
        ["depth", "Depth order"],
        ["specials", "Fullback and returners"],
      ],
    ],
    ["Training", [["training", "Training"]]],
    [
      "League",
      [
        ["standings", "Standings"],
        ["schedule", "Schedule"],
        ["top", "Top plays"],
        ["awards", "Awards"],
        ["draft", "Draft results"],
      ],
    ],
    [
      "Stats",
      [
        ["teams", "Teams"],
        ["players", "Players"],
        ["analytics", "Analytics"],
      ],
    ],
  ];
  const DRAFT_TABS: Tab[] = [
    ["Draft", [["draft", "Draft"]]],
    ["Roster", [["roster", "Formation"]]],
    ["Schedule", [["schedule", "Schedule"]]],
  ];
  /** Pages for running a team of your own, which a spectator doesn't have. */
  const OWN_TEAM: Screen[] = ["depth", "specials", "training"];

  /** The top bar: re-read after each change to the run. */
  const bar = $derived.by(() => {
    void rev;
    if (!session) return null;
    const tabs = (session.state.stage === "Draft" ? DRAFT_TABS : TABS)
      .map(([label, pages]): Tab => [label, pages.filter(([s]) => !(session?.spectator && OWN_TEAM.includes(s)))])
      .filter(([, pages]) => pages.length);
    return { team: session.team, colors: session.team?.colors ?? SPECTATOR_COLORS, tabs };
  });
  const here = $derived(bar?.tabs.find(([, pages]) => pages.some(([s]) => s === screen)) ?? null);

  let keyOpen = $state(false);

  /** The page each tab was last on. */
  let last = $state<Record<string, Screen>>({});
  /** And how far down each page was. */
  let scrolled: Partial<Record<Screen, number>> = {};
  /** Opens a tab where it was left. */
  function openTab([label, pages]: Tab) {
    const was = last[label];
    go(pages.some(([s]) => s === was) ? was : pages[0][0]);
  }
</script>

<div class="app">
  {#if session && bar && here}
    <nav aria-label="Main" style:--c1={bar.colors[0]} style:--c2={bar.colors[1]}>
      <button class="brand bc" onclick={exit} title="Back to the title screen">FM SIM</button>
      {#if bar.team}
        <span class="team bc"><i></i>{bar.team.abbr} <span class="muted">{record(bar.team.record)}</span></span>
      {:else}
        <span class="team bc" title="Watching the season without a team"><i></i>Spectating</span>
      {/if}
      <div class="tabs">
        {#each bar.tabs as tab (tab[0])}
          <button class:active={tab === here} aria-current={tab === here ? "page" : undefined} onclick={() => openTab(tab)}>{tab[0]}</button>
        {/each}
      </div>
      {#if saved === "failed"}
        <span class="saved failed" role="alert">Save failed · <button class="link" onclick={save}>Retry</button></span>
      {:else}
        <span class="saved muted">{saved === "saving" ? "Saving…" : "Saved"}</span>
      {/if}
      <button onclick={() => (keyOpen = true)} title="What the OVR colors and rating abbreviations mean">Key</button>
      <AudioControls />
    </nav>
    {#if here[1].length > 1}
      <nav class="pages" aria-label={here[0]}>
        {#each here[1] as [page, label] (page)}
          <button class:active={screen === page} aria-current={screen === page ? "page" : undefined} onclick={() => go(page)}>{label}</button>
        {/each}
      </nav>
    {/if}
  {/if}
  <main bind:this={main}>
    {#if failed}
      <p class="status">Failed to load the simulation: {failed}</p>
    {:else if !ready}
      <p class="status">Loading…</p>
    {:else if screen === "title" || !session}
      <Title onstart={start} />
    {:else if screen === "draft"}
      <Draft {session} {rev} {changed} ondone={() => go("hub")} />
    {:else if screen === "hub"}
      <Hub {session} {rev} {changed} onwatch={watch} onweek={weekDone} onroster={() => go("roster")} ontraining={() => go("training")} onplays={plays} onallplays={() => go("top")} onstandings={() => go("standings")} onschedule={() => go("schedule")} onexit={exit} />
    {:else if screen === "roster"}
      <Roster {session} {rev} {changed} />
    {:else if screen === "depth"}
      <Depth {session} {rev} {changed} />
    {:else if screen === "specials"}
      <Specials {session} {rev} {changed} />
    {:else if screen === "training"}
      <Training {session} {rev} {changed} onback={() => go("hub")} />
    {:else if screen === "standings"}
      <Standings {session} {rev} />
    {:else if screen === "schedule"}
      <Schedule {session} {rev} />
    {:else if screen === "top"}
      <TopPlays {session} {rev} onplays={plays} />
    {:else if screen === "awards"}
      <Awards {session} {rev} />
    {:else if screen === "teams"}
      <TeamStats {session} {rev} />
    {:else if screen === "players"}
      <PlayerStats {session} {rev} />
    {:else if screen === "analytics"}
      <Analytics {session} {rev} />
    {:else if screen === "plays"}
      <Plays {session} {rev} start={playStart} onback={() => go(playsFrom)} />
    {:else if screen === "watch" && watchSpec}
      <Watch {session} spec={watchSpec} ondone={weekDone} onquit={gameLeft} />
    {/if}
  </main>
  {#if session}<TagCard {session} {rev} />{/if}
  {#if keyOpen}<Key onclose={() => (keyOpen = false)} />{/if}
</div>

<style>
  .app {
    display: flex;
    flex-direction: column;
    height: 100dvh;
  }
  nav {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.3rem 0.8rem;
    padding: 0.25rem 0.7rem;
    background: #0f1511;
    border-bottom: 3px solid var(--c1);
  }
  .brand {
    background: none;
    border: none;
    font-size: var(--t-xl);
    font-weight: 800;
    color: var(--gold);
    padding: 0;
  }
  .team {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    font-size: var(--t-lg);
  }
  .team i {
    width: 0.9rem;
    height: 0.9rem;
    background: linear-gradient(135deg, var(--c1) 50%, var(--c2) 50%);
    border-radius: 2px;
  }
  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem;
  }
  .pages {
    gap: 0.25rem;
    padding: 0.25rem 0.7rem;
    background: #17221b;
    border-bottom: 1px solid var(--line);
  }
  .pages button:not(.active) {
    background: none;
    border-color: transparent;
  }
  .pages button {
    padding: 0.2rem 0.7rem;
  }
  .saved {
    margin-left: auto;
    font-size: var(--t-xs);
  }
  .failed {
    color: #ff9a8a;
    font-weight: 700;
  }
  main {
    flex: 1;
    min-height: 0;
    overflow: auto;
    position: relative;
  }
  .status {
    display: grid;
    place-items: center;
    height: 100%;
    margin: 0;
    color: var(--muted);
  }
  @media (max-width: 640px) {
    .saved:not(.failed) {
      display: none;
    }
    nav {
      padding: 0.35rem 0.5rem;
    }
  }
</style>
