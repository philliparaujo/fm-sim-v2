<script lang="ts">
  // The week. On top, how last week went (`LastWeek`). Then your matchup
  // (with both teams' OVRs) and how to play it (Q2's watch modes and P3's
  // coach mode): any of those buttons runs practice first, and stops only if
  // a starter got hurt in it. The practice focus and game plan are under them. Then
  // the bracket, in the playoffs, and the week's other games with last
  // week's scores (`Around`). Beside it: the standings with the
  // playoff seeds if the season ended today, and your leaders.
  // Finishing a week lands here again, on the next one. A spectator has no
  // team: the week is its game of the week (`featured`: the best records,
  // then the best teams) to watch or sim. After the last game it's
  // `SeasonOver`, with the last week under it.
  import Around from "../components/Around.svelte";
  import BoxSheet from "../components/BoxSheet.svelte";
  import Bracket from "../components/Bracket.svelte";
  import LastWeek from "../components/LastWeek.svelte";
  import Confirm from "../components/Confirm.svelte";
  import Dialog from "../components/Dialog.svelte";
  import Ovr from "../components/Ovr.svelte";
  import PlayerDetail from "../components/PlayerDetail.svelte";
  import Practice from "../components/Practice.svelte";
  import StandingsTable from "../components/StandingsTable.svelte";
  import TeamLogo from "../components/TeamLogo.svelte";
  import {
    after,
    bySeed,
    CONFERENCES,
    ink,
    installs,
    opponentOf,
    overall,
    upcoming,
    parse,
    POSITION_KEYS,
    ratings,
    record,
    statLine,
    type GameResult,
    type PendingWeek,
    type PlayerLine,
    type Session,
    type Standing,
    type StatKind,
    type TrainingView,
  } from "../lib/league";
  import SeasonOver from "./SeasonOver.svelte";
  import { loadWatchPrefs, saveWatchPrefs, type WatchSpec } from "./Watch.svelte";

  type Props = {
    session: Session;
    rev: number;
    changed: () => Promise<void>;
    onwatch: (spec: WatchSpec) => void;
    onweek: (results: GameResult[]) => Promise<void>;
    onroster: () => void;
    ontraining: () => void;
    onplays: (i: number) => void;
    onallplays: () => void;
    onstandings: () => void;
    onschedule: () => void;
    onexit: () => void;
  };
  let { session, rev, changed, onwatch, onweek, onroster, ontraining, onplays, onallplays, onstandings, onschedule, onexit }: Props = $props();
  let detail = $state<number | null>(null);
  let box = $state.raw<number | GameResult | null>(null);

  let prefs = $state(loadWatchPrefs());
  /** What's running, for its button. */
  let busy = $state<"" | "practice" | "week" | "many">("");
  let error = $state("");

  const st = $derived(after(rev, () => session.state));
  const me = $derived(after(rev, () => session.team));
  /** Bumped by each game simmed on its own. */
  let ahead = $state(0);
  const pending = $derived(after(rev + ahead, () => parse<PendingWeek>(session.league.pendingWeek())));
  const matchup = $derived(after(rev, () => opponentOf(session, session.human, pending)));
  const standings = $derived(after(rev, () => parse<Standing[]>(session.league.standings())));

  $effect(() => saveWatchPrefs(prefs));

  const message = (e: unknown) => (e instanceof Error ? e.message : String(e));
  const painted = () => new Promise<void>((r) => requestAnimationFrame(() => setTimeout(r, 0)));

  // ---- Practice ----
  // (Read only with a game of your own, so never for a spectator.)
  const trainingView = $derived(after(rev, () => parse<TrainingView>(session.league.training(Math.max(0, session.human)))));
  const plan = $derived(trainingView.plan);
  const gamePlan = $derived.by(() => {
    const sc = trainingView.scouting;
    if (!plan.game_plan || !sc) return "none";
    const i = installs().find((x) => x.install === sc.best);
    const bonus = sc.installs.find(([x]) => x === sc.best)?.[1] ?? 0;
    return `${i?.label ?? sc.best} (+${(bonus * 100).toFixed(1)})`;
  });
  const ratingNames = new Map(ratings().map((r) => [r.attr, r.name]));
  const positionOf = Object.fromEntries(Object.entries(POSITION_KEYS).map(([label, key]) => [key, label]));
  const report = $derived(pending?.report ?? null);
  /**
   * The week's focus points, as practiced once it's been run (the staff may
   * plan something else by then), each with how many points it has. The plan
   * lists all three; only `points` count with a game plan on.
   */
  const focus = $derived.by(() => {
    const points = pending ? report?.focus : plan.focus.slice(0, trainingView.points);
    if (!points) return null;
    const n = new Map<string, number>();
    for (const f of points) {
      const label = `${positionOf[f.position] ?? f.position} ${ratingNames.get(f.attr) ?? f.attr}`;
      n.set(label, (n.get(label) ?? 0) + 1);
    }
    return [...n];
  });
  /** Intensity does something only with injuries or fatigue on. */
  const intensityMatters = $derived(st.injuries || st.fatigue);
  let showReport = $state(false);

  // ---- Playing the week ----
  /** The game waiting on a starter hurt in practice, to go on with. */
  let held = $state<(() => void) | null>(null);

  /**
   * Runs practice if it hasn't been. False when a starter got hurt in it:
   * `next` waits for "Play on".
   */
  async function practiced(next: () => void): Promise<boolean> {
    if (pending || !matchup) return true;
    parse<null>(session.league.startWeek());
    await changed();
    if (!pending || !(pending as NonNullable<PendingWeek>).startersHurt.length) return true;
    held = next;
    return false;
  }

  async function run(what: "practice" | "week", job: () => Promise<void>) {
    busy = what;
    error = "";
    try {
      await painted();
      await job();
    } catch (e) {
      error = message(e);
    } finally {
      busy = "";
    }
  }

  const practice = () =>
    run("practice", async () => {
      parse<null>(session.league.startWeek());
      await changed();
    });

  const simWeek = () =>
    run("week", async () => {
      if (!(await practiced(simWeek))) return;
      held = null;
      await onweek(parse<GameResult[]>(session.league.finishWeek()));
    });

  /** Your game, or game `k` of the week as a spectator. */
  const watch = (mode: WatchSpec["mode"], k?: number) =>
    run("practice", async () => {
      if (!(await practiced(() => watch(mode, k)))) return;
      held = null;
      onwatch(k === undefined ? { ...prefs, mode } : { ...prefs, mode, game: k });
    });

  /** Just these games of the week, to follow the league before (or after) your own. */
  const simGames = (games: number[]) =>
    run("practice", async () => {
      if (!(await practiced(() => simGames(games)))) return;
      held = null;
      for (const k of games) {
        parse<GameResult>(session.league.simGame(k));
        // Each score shows as it comes in; the run is saved once, below.
        ahead++;
        await painted();
      }
      await changed();
    });

  // Several weeks at once run one week per task, so the page keeps
  // painting (a whole season is several seconds of sim) and can stop early,
  // and the run is saved after each week (leaving mid-way loses nothing).
  let progress = $state<{ label: string; done: number; total: number } | null>(null);
  let stopping = false;
  /** Asking before many weeks go by: to the end of the season, or to the playoffs. */
  let asking = $state<{ toEnd: boolean } | null>(null);
  async function simMany(toEnd: boolean) {
    busy = "many";
    held = null;
    error = "";
    stopping = false;
    const rounds = st.roundLabels.length;
    const regular = st.stage === "Regular" ? Math.max(0, st.weeks - st.week) : 0;
    const total = regular + (toEnd ? (st.stage === "Regular" ? rounds : Math.max(1, rounds - (st.playoffRound ?? 0))) : 0);
    progress = { label: st.label, done: 0, total };
    try {
      await painted();
      for (;;) {
        const now = parse<{ stage: string; label: string }>(session.league.state());
        if (now.stage === "Done" || (!toEnd && now.stage !== "Regular") || stopping) break;
        progress = { label: now.label, done: progress.done, total };
        await painted();
        parse<unknown>(session.league.simWeek());
        await changed();
        progress = { label: now.label, done: progress.done + 1, total: Math.max(total, progress.done + 1) };
      }
    } catch (e) {
      error = message(e);
      await changed();
    } finally {
      busy = "";
      progress = null;
    }
  }

  /** The week's games (the started week's, else the next), each with its index. */
  const weekGames = $derived(after(rev, () => (pending?.games ?? upcoming(session)).map((g, k) => [g, k] as const)));
  /** A spectator's game of the week: the best combined record, then the
   * best combined team OVR (all there is to go on in week 1). */
  const featured = $derived.by(() => {
    if (!session.spectator) return null;
    const pct = (t: number) => {
      const s = standings.find((x) => x.team === t);
      const n = s ? s.wins + s.losses + s.ties : 0;
      return s && n ? (s.wins + s.ties / 2) / n : 0.5;
    };
    const score = ([h, a]: readonly [number, number]) => 100 * (pct(h) + pct(a)) + session.teams[h].ovr.overall + session.teams[a].ovr.overall;
    let best: (typeof weekGames)[number] | null = null;
    for (const g of weekGames) if (!best || score(g[0]) > score(best[0])) best = g;
    return best;
  });
  const otherGames = $derived(weekGames.filter(([g, k]) => !g.includes(session.human) && k !== featured?.[1]));

  // ---- Beside the week ----
  let table = $state<"division" | "race">((localStorage.getItem("fm-sim-week-table") as "division" | "race" | null) ?? "division");
  $effect(() => localStorage.setItem("fm-sim-week-table", table));
  const division = $derived(me ? bySeed(session, standings.filter((s) => s.division === me.division)) : []);
  /**
   * The race for the playoffs, a table for each conference (your own, or a
   * spectator's both): the teams in, by seed, then the next few out, and
   * you.
   */
  const race = $derived.by(() => {
    const conferences = Array.from({ length: st.conferences }, (_, c) => c).filter((c) => !me || c === session.conferenceOf(me.id));
    return conferences.map((c): [number, Standing[]] => {
      const rows = standings.filter((s) => session.conferenceOf(s.team) === c);
      const near = st.seeds.length ? 0 : st.playoffTeams / st.conferences + 3;
      return [c, bySeed(session, rows).filter((s, k) => k < near || session.projectedSeed(s.team) || s.team === session.human)];
    });
  });
  const showRace = $derived(!me || table === "race" || st.stage === "Playoffs");

  /** Your team's season lines; a spectator's leaders are the league's. */
  const lines = $derived(
    after(rev, () => parse<PlayerLine[]>(session.spectator ? session.league.seasonLines(false) : session.league.teamSeason(session.human))),
  );
  const LEADERS: [string, StatKind, (l: PlayerLine) => number][] = [
    ["Passing", "pass", (l) => l.pass_yards ?? 0],
    ["Rushing", "rush", (l) => l.rush_yards ?? 0],
    ["Receiving", "receive", (l) => l.receiving_yards ?? 0],
    ["Defense", "defend", (l) => (l.tackles ?? 0) + 4 * (l.sacks ?? 0) + 5 * (l.interceptions ?? 0) + 2 * (l.passes_defended ?? 0)],
  ];
  const leaders = $derived(
    LEADERS.map(([label, kind, f]) => {
      const best = lines.filter((l) => f(l) > 0).sort((a, b) => f(b) - f(a))[0];
      return [label, kind, best] as const;
    }),
  );

  const SITUATIONS: [keyof WatchSpec["situations"], string][] = [
    ["third_down", "3rd down"],
    ["fourth_down", "4th down (going for it)"],
    ["red_zone", "Red zone"],
    ["two_minute", "Two-minute drill"],
    ["two_point", "2-point tries"],
  ];
  const RULES: [keyof WatchSpec["rules"], string][] = [
    ["scoring", "Scores"],
    ["turnovers", "Turnovers"],
    ["fourth_down", "4th downs gone for"],
    ["place_kicks", "Field goals, missed extra points, onside kicks"],
    ["kickoffs", "Every kickoff"],
    ["third_down", "3rd downs"],
    ["red_zone", "Red zone"],
    ["two_minute", "Last 2:00 of a half"],
    ["explosive", "Big plays (20+ pass, 15+ run, 40+ kick return)"],
    ["sacks", "Sacks"],
  ];
</script>

<div class="hub table">
  {#if progress}
    <div class="simming" role="status">
      <div class="felt-panel">
        <b class="bc">Simming: {progress.label}</b>
        <div class="bar"><span style:width="{(100 * progress.done) / Math.max(1, progress.total)}%"></span></div>
        <span class="muted">{progress.done} of {progress.total} weeks</span>
        <button onclick={() => (stopping = true)}>Stop after this week</button>
      </div>
    </div>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <div class="cols">
    <div class="main">
      {#if st.stage !== "Done"}{@render lastWeek()}{/if}
      {#if st.stage === "Done"}
        <SeasonOver {session} {rev} {standings} onplayer={(id) => (detail = id)} {onroster} {onexit} />
        {@render lastWeek()}
      {:else}
        <section class="felt-panel">
          {#if matchup && me}
            {@const opp = session.teams[matchup.opponent]}
            <h1 class="bc">{pending?.label ?? st.label}{#if session.divisional(session.human, opp.id)}<span class="div-tag" title="A division game: it counts toward the division title">DIVISION</span>{/if}</h1>
            {@render versus(matchup.home ? [opp.id, me.id] : [me.id, opp.id])}

            {#if held}
              <div class="held" role="alert">
                <b class="bc">Hurt in practice</b>
                {#each pending?.startersHurt ?? [] as [id, sub] (id)}
                  <p>
                    <button class="link" onclick={() => (detail = id)}>{session.name(id)}</button>, a starter at {session.names[String(id)]?.[2]}, misses this week.
                    {#if sub !== null}<button class="link" onclick={() => (detail = sub)}>{session.name(sub)}</button> <Ovr ovr={session.ovr(sub)?.ovr ?? 0} size="0.8rem" /> starts for him.{:else}Nobody's left to replace him.{/if}
                  </p>
                {/each}
                <div class="row">
                  <button class="primary" onclick={() => held?.()}>Play on</button>
                  <button onclick={onroster}>Roster</button>
                </div>
              </div>
            {:else}
              <div class="modes">
                <button class="mode" disabled={busy !== ""} onclick={() => watch("full")} title="Every snap, live (coach mode if it's on)">Watch the game</button>
                <button class="mode" disabled={busy !== ""} onclick={() => watch("key")} title="The plays that matter (the rules below)">Key moments</button>
                <button class="mode" disabled={busy !== ""} onclick={simWeek} title="Straight to the scores">{busy === "week" ? "Simming…" : "Sim the week"}</button>
              </div>
            {/if}

            <div class="plan">
              {#if !pending}
                <span class="plan-lines">
                  {@render focusLine()}
                  <span><b>Game plan:</b> {gamePlan}</span>
                </span>
                <span class="plan-buttons">
                  <button onclick={ontraining}>Training</button>
                  <button disabled={busy !== ""} onclick={practice} title="Optional: see how practice went before playing. The game buttons run it for you.">Run practice</button>
                </span>
              {:else if report}
                <span class="plan-lines">
                  {@render focusLine()}
                  <span><b>Game plan:</b> {trainingView.prepared ? (installs().find((x) => x.install === trainingView.prepared)?.label ?? trainingView.prepared) : "none"}</span>
                </span>
                <span class="plan-buttons"><button onclick={() => (showReport = true)}>Practice report</button></span>
              {/if}
            </div>

            <details class="options">
              <summary>Watching options{prefs.coach === "off" ? "" : " (coach mode on)"}</summary>
              <div class="row">
                <label><input type="radio" bind:group={prefs.coach} value="off" /> Off (the AI coaches)</label>
                <label><input type="radio" bind:group={prefs.coach} value="every" /> Call every snap</label>
                <label><input type="radio" bind:group={prefs.coach} value="situations" /> Call plays in…</label>
              </div>
              {#if prefs.coach === "situations"}
                <div class="row checks">
                  {#each SITUATIONS as [k, label] (k)}
                    <label><input type="checkbox" bind:checked={prefs.situations[k]} /> {label}</label>
                  {/each}
                </div>
              {/if}
              <b>Key moments shown</b>
              {@render rules()}
            </details>
          {:else if featured}
            {@const [[home, away], k] = featured}
            <h1 class="bc">{pending?.label ?? st.label}<span class="div-tag" title="The week's best matchup: the best records, then the best teams">GAME OF THE WEEK</span></h1>
            {@render versus([away, home])}
            <div class="modes">
              <button class="mode" disabled={busy !== ""} onclick={() => watch("full", k)} title="Every snap, live">Watch the game</button>
              <button class="mode" disabled={busy !== ""} onclick={() => watch("key", k)} title="The plays that matter (the rules below)">Key moments</button>
              <button class="mode" disabled={busy !== ""} onclick={simWeek} title="Every game of the week, straight to the scores">{busy === "week" ? "Simming…" : "Sim the week"}</button>
            </div>
            <details class="options">
              <summary>Key moment rules</summary>
              {@render rules()}
            </details>
          {:else}
            <h1 class="bc">{pending?.label ?? st.label}</h1>
            <p>{st.stage !== "Playoffs"
                ? "No game for you this week."
                : st.alive.includes(session.human)
                  ? `You have a bye: the #${session.seedOf(session.human)} seed rests this round.`
                  : "Your season is over: the playoffs go on without you."}</p>
            <button class="primary" disabled={busy !== ""} onclick={simWeek}>{busy === "week" ? "Simming…" : "Sim the week"}</button>
          {/if}
          <div class="row end-row">
            {#if st.stage === "Regular"}<button disabled={busy !== ""} onclick={() => (asking = { toEnd: false })}>Sim to the playoffs</button>{/if}
            <button disabled={busy !== ""} onclick={() => (asking = { toEnd: true })}>Sim to the end of the season</button>
          </div>
        </section>

        {#if st.stage === "Playoffs"}<Bracket {session} rev={rev + ahead} onopen={(g) => (box = g)} compact />{/if}
        <Around {session} {rev} {pending} games={otherGames} busy={busy !== ""} onwatch={watch} onsim={simGames} {onschedule} />
      {/if}
    </div>

    <div class="side">
      <section class="felt-panel">
        {#if st.stage === "Done"}
          <h2 class="bc">Final standings</h2>
          <StandingsTable {session} rows={overall(session, standings)} numbered />
        {:else}
          <div class="table-head">
            <h2 class="bc">{showRace ? (st.stage === "Playoffs" ? "The playoffs" : "Playoff race") : session.divisionName(me?.division ?? 0)}</h2>
            <span class="tabs">
              {#if me && st.stage !== "Playoffs"}
                <button class:active={table === "division"} onclick={() => (table = "division")}>Division</button>
                <button class:active={table === "race"} onclick={() => (table = "race")}>Playoff race</button>
              {/if}
              <button onclick={onstandings} title="The standings page">Full standings ›</button>
            </span>
          </div>
          {#if showRace}
            {#each race as [c, rows] (c)}
              {#if race.length > 1}<h3 class="bc">{CONFERENCES[c]}</h3>{/if}
              <StandingsTable {session} {rows} cut />
            {/each}
          {:else}
            <StandingsTable {session} rows={division} />
          {/if}
        {/if}
      </section>

      <section class="felt-panel">
        <h2 class="bc">{me ? "Your leaders" : "League leaders"}</h2>
        <table class="stats leaders">
          <tbody>
            {#each leaders as [label, kind, l] (label)}
              <tr>
                <td class="muted">{label}</td>
                {#if l}
                  {@const o = session.ovr(l.id)}
                  <td>
                    <button class="link" onclick={() => (detail = l.id)}>{session.name(l.id)}</button>
                    <span class="muted">{session.names[String(l.id)]?.[2] ?? ""}{#if !me}, {session.teams[session.names[String(l.id)]?.[3] ?? 0]?.abbr ?? ""}{/if}</span>
                    {#if o}<Ovr ovr={o.ovr} pct={o.pct} size="0.75rem" />{/if}
                    <div class="muted line">{statLine(l, session.names[String(l.id)]?.[2] ?? "", kind)}</div>
                  </td>
                {:else}
                  <td class="muted">—</td>
                {/if}
              </tr>
            {/each}
          </tbody>
        </table>
      </section>
    </div>
  </div>
</div>

{#snippet lastWeek()}
  <LastWeek {session} {rev} {onplays} {onallplays} onplayer={(id) => (detail = id)} />
{/snippet}

{#snippet versus(ids: number[])}
  <div class="versus">
    {#each ids.map((id) => session.teams[id]) as t, k (t.id)}
      <div class="pennant" style:background={t.colors[0]} style:color={ink(t.colors[0])} style:border-color={t.colors[1]}>
        <span class="crest"><TeamLogo team={t} size="2.6rem" /><b class="bc">{t.abbr}</b></span>
        <span>{t.name}</span>
        <small>{record(t.record)}</small>
        <span class="team-ovr">
          <span>OVR <Ovr ovr={t.ovr.overall} size="0.9rem" /></span>
          <span>OFF <Ovr ovr={t.ovr.offense} size="0.9rem" /></span>
          <span>DEF <Ovr ovr={t.ovr.defense} size="0.9rem" /></span>
        </span>
      </div>
      {#if k === 0}<span class="at bc">at</span>{/if}
    {/each}
  </div>
{/snippet}

{#snippet focusLine()}
  {#if focus}
    <span class="focus" title={intensityMatters ? `Intensity: ${plan.intensity}` : undefined}>
      <b>Focus:</b>
      {#each focus as [label, n] (label)}<span class="chip">{label}{n > 1 ? ` ×${n}` : ""}</span>{:else}<span class="warn">none, so nobody grows</span>{/each}
    </span>
  {/if}
{/snippet}

{#snippet rules()}
  <div class="row checks">
    {#each RULES as [k, label] (k)}
      <label><input type="checkbox" bind:checked={prefs.rules[k]} /> {label}</label>
    {/each}
  </div>
{/snippet}

{#if showReport && report}
  <Dialog title="This week's practice" width="42rem" onclose={() => (showReport = false)}>
    <Practice {session} {report} onplayer={(id) => (detail = id)} />
  </Dialog>
{/if}

{#if box !== null}<BoxSheet {session} game={box} onclose={() => (box = null)} />{/if}

{#if detail !== null}
  {@const team = session.teams[session.names[String(detail)]?.[3] ?? session.human] ?? null}
  <PlayerDetail {session} id={detail} colors={team?.colors} pattern={team?.pattern} teamName={team?.name} onclose={() => (detail = null)} />
{/if}

{#if asking}
  {@const { toEnd } = asking}
  <Confirm title={toEnd ? "Sim the rest of the season?" : "Sim to the playoffs?"} yes={toEnd ? "Sim to the end" : "Sim to the playoffs"} onyes={() => simMany(toEnd)} onclose={() => (asking = null)}>
    {session.spectator ? "Every game is played at once." : "Your games are played for you."} You can stop after any week.
  </Confirm>
{/if}

<style>
  .hub {
    min-height: 100%;
  }
  .cols {
    display: grid;
    grid-template-columns: minmax(0, 1.5fr) minmax(0, 1fr);
    gap: 1rem;
    max-width: 100rem;
    margin: 0 auto;
  }
  .main,
  .side {
    display: flex;
    flex-direction: column;
    gap: 1rem;
    min-width: 0;
  }
  h1 {
    margin: 0 0 0.6rem;
    font-size: var(--t-2xl);
  }
  h2 {
    margin: 0 0 0.4rem;
    font-size: var(--t-lg);
    color: var(--gold);
  }
  h3 {
    margin: 0.6rem 0 0.2rem;
    font-size: var(--t-md);
  }
  .table-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.3rem 1rem;
    margin-bottom: 0.3rem;
  }
  .table-head h2 {
    margin: 0;
  }
  .tabs {
    display: inline-flex;
    gap: 0.25rem;
  }
  .versus {
    display: flex;
    align-items: center;
    gap: 0.8rem;
    flex-wrap: wrap;
  }
  .crest {
    display: flex;
    align-items: center;
    gap: 0.45rem;
  }
  .at {
    font-size: var(--t-2xl);
    color: var(--muted);
  }
  .pennant {
    flex: 1;
    min-width: 11rem;
    display: flex;
    flex-direction: column;
    padding: 0.6rem 0.8rem;
    border: 4px solid;
    border-radius: 8px;
    box-shadow: 0 4px 10px rgba(0, 0, 0, 0.4);
  }
  .pennant b {
    font-size: var(--t-3xl);
    line-height: 1;
  }
  .team-ovr {
    display: flex;
    gap: 0.6rem;
    margin-top: 0.35rem;
    font-size: var(--t-xs);
    font-family: var(--bc);
  }
  .held {
    margin-top: 0.8rem;
    padding: 0.6rem 0.8rem;
    background: rgba(180, 60, 40, 0.25);
    border: 1px solid #ff9a8a;
    border-radius: 6px;
  }
  .held p {
    margin: 0.3rem 0;
  }
  .modes {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(9rem, 1fr));
    gap: 0.5rem;
    margin-top: 0.8rem;
  }
  .mode {
    padding: 0.6rem 0.5rem;
    font-family: var(--bc);
    font-size: var(--t-lg);
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.03em;
    color: var(--gold);
    background: rgba(0, 0, 0, 0.35);
  }
  .plan {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.4rem 1rem;
    margin-top: 0.7rem;
    font-size: var(--t-sm);
  }
  .plan-lines {
    display: grid;
    gap: 0.35rem;
  }
  .focus {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.3rem;
  }
  .chip {
    padding: 0.05rem 0.45rem;
    background: rgba(0, 0, 0, 0.3);
    border-radius: 4px;
  }
  .plan-buttons {
    display: flex;
    flex: none;
    gap: 0.35rem;
  }
  .warn {
    color: #ffb36b;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem 1rem;
    align-items: center;
  }
  .checks {
    margin: 0.4rem 0;
    font-size: var(--t-md);
  }
  .end-row {
    margin-top: 0.8rem;
  }
  .options {
    margin-top: 0.6rem;
  }
  summary {
    cursor: pointer;
    color: var(--gold);
  }
  .error {
    color: #ff8a7a;
  }
  .simming {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: grid;
    place-items: center;
    background: rgba(0, 0, 0, 0.45);
  }
  .simming .felt-panel {
    background: var(--felt-dark);
    border-color: rgba(255, 255, 255, 0.18);
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.5);
    padding: 1.1rem 1.3rem;
    display: grid;
    gap: 0.5rem;
    min-width: min(22rem, 90vw);
    justify-items: start;
  }
  .simming b {
    font-size: var(--t-xl);
    color: var(--gold);
  }
  .bar {
    width: 100%;
    height: 0.6rem;
    background: rgba(0, 0, 0, 0.4);
    border-radius: 4px;
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    background: var(--gold);
    transition: width 0.2s;
  }
  .leaders td {
    vertical-align: top;
    text-align: left;
    white-space: normal;
  }
  .line {
    font-size: var(--t-xs);
  }
  @media (max-width: 820px) {
    .cols {
      grid-template-columns: 1fr;
    }
    .plan {
      flex-wrap: wrap;
    }
  }
</style>
