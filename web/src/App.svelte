<script lang="ts">
  // The game: a run from the title screen through the draft, the weeks
  // and the playoffs to the champion and the hall of fame (plan §6, §9
  // Phase 7), with a team of your own or as a spectator (no depth chart or
  // training to run). This shell owns the run (`Session`) and which screen is up;
  // every change to the run goes through `changed`, which refreshes the
  // cached views and saves the run to its slot.
  import { onMount } from "svelte";
  import AudioControls from "./components/AudioControls.svelte";
  import { sound } from "./lib/audio";
  import { record, SPECTATOR_COLORS, type GameResult, type Session } from "./lib/league";
  import { loadSim } from "./lib/sim";
  import Analytics from "./screens/Analytics.svelte";
  import Depth from "./screens/Depth.svelte";
  import Draft from "./screens/Draft.svelte";
  import Hub from "./screens/Hub.svelte";
  import LeagueScreen from "./screens/League.svelte";
  import Plays from "./screens/Plays.svelte";
  import Results from "./screens/Results.svelte";
  import Roster from "./screens/Roster.svelte";
  import Title from "./screens/Title.svelte";
  import Training from "./screens/Training.svelte";
  import Watch, { type WatchSpec } from "./screens/Watch.svelte";

  type Screen =
    | "title"
    | "draft"
    | "hub"
    | "roster"
    | "depth"
    | "training"
    | "standings"
    | "schedule"
    | "stats"
    | "analytics"
    | "awards"
    | "plays"
    | "watch"
    | "results";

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
  let weekResults = $state.raw<GameResult[]>([]);
  let saving = $state(false);

  async function changed() {
    if (!session) return;
    session.refresh();
    rev++;
    saving = true;
    try {
      await session.save();
    } finally {
      saving = false;
    }
  }

  function go(next: Screen) {
    screen = next;
  }

  function start(s: Session) {
    session?.league.free();
    session = s;
    rev++;
    screen = s.state.stage === "Draft" ? "draft" : "hub";
  }

  function exit() {
    session?.league.free();
    session = null;
    screen = "title";
  }

  function watch(spec: WatchSpec) {
    watchSpec = spec;
    screen = "watch";
  }

  function plays(i: number) {
    playStart = i;
    playsFrom = screen;
    screen = "plays";
  }

  async function weekDone(results: GameResult[]) {
    weekResults = results;
    await changed();
    screen = "results";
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

  const TABS: [Screen, string][] = [
    ["hub", "Week"],
    ["roster", "Roster"],
    ["depth", "Depth chart"],
    ["training", "Training"],
    ["standings", "Standings"],
    ["schedule", "Schedule"],
    ["stats", "Stats"],
    ["analytics", "Analytics"],
    ["draft", "Draft"],
    ["awards", "Awards"],
  ];
  /** Tabs for running a team of your own, which a spectator doesn't have. */
  const OWN_TEAM: Screen[] = ["depth", "training"];
  const DRAFT_TABS: [Screen, string][] = [
    ["draft", "Draft"],
    ["roster", "Roster"],
    ["schedule", "Schedule"],
  ];
</script>

<div class="app">
  {#if session && screen !== "title" && screen !== "watch" && screen !== "plays"}
    {#key rev}
      {@const team = session.team}
      {@const colors = team?.colors ?? SPECTATOR_COLORS}
      {@const spectator = session.spectator}
      <nav style:--c1={colors[0]} style:--c2={colors[1]}>
        <button class="brand bc" onclick={exit} title="Back to the title screen">FM SIM</button>
        {#if team}
          <span class="team bc"><i></i>{team.abbr} <span class="muted">{record(team.record)}</span></span>
        {:else}
          <span class="team bc" title="Watching the season without a team"><i></i>Spectating</span>
        {/if}
        <div class="tabs">
          {#each (session.state.stage === "Draft" ? DRAFT_TABS : TABS).filter(([s]) => !(spectator && OWN_TEAM.includes(s))) as [s, label] (s)}
            <button class:active={screen === s} onclick={() => go(s)}>{label}</button>
          {/each}
        </div>
        <span class="saved muted">{saving ? "Saving…" : "Saved"}</span>
        <AudioControls />
      </nav>
    {/key}
  {/if}
  <main>
    {#if failed}
      <p class="status">Failed to load the simulation: {failed}</p>
    {:else if !ready}
      <p class="status">Loading…</p>
    {:else if screen === "title" || !session}
      <Title onstart={start} />
    {:else if screen === "draft"}
      <Draft {session} {rev} {changed} ondone={() => go("hub")} />
    {:else if screen === "hub"}
      <Hub {session} {rev} {changed} onwatch={watch} onweek={weekDone} onroster={() => go("roster")} ontraining={() => go("training")} onplays={plays} onexit={exit} />
    {:else if screen === "roster"}
      <Roster {session} {rev} {changed} />
    {:else if screen === "depth"}
      <Depth {session} {rev} {changed} />
    {:else if screen === "training"}
      <Training {session} {rev} {changed} />
    {:else if screen === "standings" || screen === "schedule" || screen === "stats" || screen === "awards"}
      <LeagueScreen {session} {rev} tab={screen} onplays={plays} />
    {:else if screen === "analytics"}
      <Analytics {session} {rev} />
    {:else if screen === "plays"}
      <Plays {session} {rev} start={playStart} onback={() => go(playsFrom)} />
    {:else if screen === "watch" && watchSpec}
      <Watch {session} spec={watchSpec} ondone={weekDone} onquit={() => go("hub")} />
    {:else if screen === "results"}
      <Results {session} results={weekResults} oncontinue={() => go("hub")} />
    {/if}
  </main>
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
    font-size: 1.2rem;
    font-weight: 800;
    color: var(--gold);
    padding: 0;
  }
  .team {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    font-size: 1.05rem;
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
  .saved {
    margin-left: auto;
    font-size: 0.75rem;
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
    .saved {
      display: none;
    }
    nav {
      padding: 0.35rem 0.5rem;
    }
  }
</style>
