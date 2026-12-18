<script lang="ts">
  // The week: your matchup (with both teams' OVRs), practice first (the
  // plan, then what it did), how to play the game (Q2's watch modes and
  // P3's coach mode), and around it your team's leaders, the schedule
  // ahead, last week's players and plays of the week, and the division. At
  // the end of the run: the champion, the awards, and your entry in the
  // hall of fame (P5).
  import Ovr from "../components/Ovr.svelte";
  import PlayerDetail from "../components/PlayerDetail.svelte";
  import TeamTag from "../components/TeamTag.svelte";
  import { addHall } from "../lib/store";
  import {
    after,
    ink,
    installs,
    namedSummary,
    opponentOf,
    points,
    upcoming,
    parse,
    POSITION_KEYS,
    ratings,
    playoffRounds,
    record,
    statLine,
    type Awards,
    type PlayerAward,
    type GameResult,
    type PendingWeek,
    type PlayerLine,
    type SavedPlay,
    type Schedule,
    type Session,
    type Standing,
    type TrainingView,
    type WeekHonors,
  } from "../lib/league";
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
    onexit: () => void;
  };
  let { session, rev, changed, onwatch, onweek, onroster, ontraining, onplays, onexit }: Props = $props();
  let detail = $state<number | null>(null);

  let prefs = $state(loadWatchPrefs());
  let busy = $state(false);
  let error = $state("");

  const st = $derived(after(rev, () => session.state));
  const me = $derived(after(rev, () => session.team));
  const pending = $derived(after(rev, () => parse<PendingWeek>(session.league.pendingWeek())));
  const matchup = $derived(after(rev, () => opponentOf(session, session.human, pending)));
  const standings = $derived(after(rev, () => parse<Standing[]>(session.league.standings())));
  const division = $derived(standings.filter((s) => s.division === me.division));
  const awards = $derived(after(rev, () => st.stage === "Done" ? parse<Awards | null>(session.league.awards()) : null));
  const seasonLines = $derived(
    after(rev, () => (st.stage === "Done" ? new Map(parse<PlayerLine[]>(session.league.seasonLines(false)).map((l) => [l.id, l])) : new Map<number, PlayerLine>())),
  );

  $effect(() => saveWatchPrefs(prefs));

  // ---- Practice ----
  const trainingView = $derived(after(rev, () => parse<TrainingView>(session.league.training(session.human))));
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
  const practiced = $derived(pending !== null);
  const report = $derived(pending?.report ?? null);
  const growth = $derived(
    [...(report?.growth ?? [])].sort(
      (a, b) => b.ovr[1] - b.ovr[0] - (a.ovr[1] - a.ovr[0]) || b.attrs.reduce((s, x) => s + x[1], 0) - a.attrs.reduce((s, x) => s + x[1], 0),
    ),
  );
  let showAll = $state(false);

  async function practice() {
    busy = true;
    error = "";
    try {
      parse<null>(session.league.startWeek());
      await changed();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  // ---- Around the week ----
  const lines = $derived(after(rev, () => parse<PlayerLine[]>(session.league.teamSeason(session.human))));
  const LEADERS: [string, (l: PlayerLine) => number][] = [
    ["Passing", (l) => l.pass_yards ?? 0],
    ["Rushing", (l) => l.rush_yards ?? 0],
    ["Receiving", (l) => l.receiving_yards ?? 0],
    ["Defense", (l) => (l.tackles ?? 0) + 4 * (l.sacks ?? 0) + 5 * (l.interceptions ?? 0) + 2 * (l.passes_defended ?? 0)],
  ];
  const leaders = $derived(
    LEADERS.map(([label, f]) => {
      const best = lines.filter((l) => f(l) > 0).sort((a, b) => f(b) - f(a))[0];
      return [label, best] as const;
    }),
  );
  const weekly = $derived(after(rev, () => parse<WeekHonors | null>(session.league.playersOfWeek())));
  const weekPlays = $derived(after(rev, () => parse<SavedPlay[]>(session.league.plays()).filter((p) => p.latest)));
  /** Intensity does something only with injuries or fatigue on. */
  const intensityMatters = $derived(st.injuries || st.fatigue);
  const ptsOf = (id: number, l: PlayerLine) => points(l, session.names[String(id)]?.[2] ?? "").toFixed(1);
  const schedule = $derived(after(rev, () => parse<Schedule>(session.league.schedule())));
  const ahead = $derived(
    st.stage === "Regular"
      ? schedule.games
          .filter((g) => g.week >= st.week && (g.home === session.human || g.away === session.human))
          .sort((a, b) => a.week - b.week)
      : [],
  );
  const recordOf = (t: number) => {
    const s = standings.find((x) => x.team === t);
    return s ? record([s.wins, s.losses, s.ties]) : "0-0";
  };
  const tagOf = (id: number) => {
    const n = session.names[String(id)];
    return n ? `${n[2]}, ${session.teams[n[3]]?.abbr ?? "?"}` : "";
  };

  // Several weeks at once run one week per task, so the page keeps
  // painting (a whole season is several seconds of sim) and can stop early,
  // and the run is saved after each week (leaving mid-way loses nothing).
  let progress = $state<{ label: string; done: number; total: number } | null>(null);
  let stopping = false;
  async function simMany(toEnd: boolean) {
    const what = toEnd ? "the rest of the season" : "to the end of the regular season";
    if (!confirm(`Sim ${what}? Your games are played for you.`)) return;
    busy = true;
    error = "";
    stopping = false;
    const rounds = playoffRounds(st.playoffTeams || 4);
    const regular = st.stage === "Regular" ? Math.max(0, st.weeks - st.week) : 0;
    const total = regular + (toEnd ? (st.stage === "Regular" ? rounds : Math.max(1, rounds - st.round)) : 0);
    progress = { label: st.label, done: 0, total };
    const yieldToPaint = () => new Promise<void>((r) => requestAnimationFrame(() => setTimeout(r, 0)));
    try {
      await yieldToPaint();
      for (;;) {
        const now = parse<{ stage: string; label: string }>(session.league.state());
        if (now.stage === "Done" || (!toEnd && now.stage !== "Regular") || stopping) break;
        progress = { label: now.label, done: progress.done, total };
        await yieldToPaint();
        parse<unknown>(session.league.simWeek());
        await changed();
        progress = { label: now.label, done: progress.done + 1, total: Math.max(total, progress.done + 1) };
      }
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      await changed();
    } finally {
      busy = false;
      progress = null;
    }
  }

  async function simWeek() {
    busy = true;
    error = "";
    try {
      const results = parse<GameResult[]>(session.league.finishWeek());
      await onweek(results);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  function play(mode: WatchSpec["mode"]) {
    onwatch({ ...prefs, mode });
  }

  /** The week's games (the started week's, else the next), each with its index. */
  const weekGames = $derived(after(rev, () => (pending?.games ?? upcoming(session)).map((g, k) => [g, k] as const)));
  const otherGames = $derived(weekGames.filter(([g]) => !g.includes(session.human)));
  /** Another game, as a spectator. With a game of your own, after practice
   * (watching starts the week). */
  function watchOther(k: number, mode: WatchSpec["mode"]) {
    onwatch({ ...prefs, mode, game: k });
  }

  // ---- The end of the run ----
  type Score = [number, number | null, number, number, [number, number]];
  function finish(): string {
    if (st.champion === session.human) return "Champions";
    if (!st.seeds.includes(session.human)) return "Missed the playoffs";
    const scores = parse<Score[]>(session.league.scores());
    const last = scores.filter((g) => g[1] !== null && (g[2] === session.human || g[3] === session.human)).pop();
    return last && last[1] !== null && last[1] >= 1 ? "Lost in the final" : "Lost in the semifinals";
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
    if (st.stage === "Done" && awards && !entered) {
      entered = true;
      void addHall({
        slot: session.slot,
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
    ["third_down", "3rd downs"],
    ["fourth_down", "4th downs"],
    ["red_zone", "Red zone"],
    ["two_minute", "Last 2:00 of a half"],
    ["explosive", "Big plays (20+ pass, 15+ run)"],
    ["sacks", "Sacks"],
  ];
</script>

<div class="hub table">
  {#if progress}
    <div class="simming" role="status">
      <div class="felt-panel">
        <b class="bc">Simming: {progress.label}</b>
        <div class="bar"><span style:width="{(100 * progress.done) / Math.max(1, progress.total)}%"></span></div>
        <span class="muted small">{progress.done} of {progress.total} weeks</span>
        <button onclick={() => (stopping = true)}>Stop after this week</button>
      </div>
    </div>
  {/if}
  {#if error}<p class="error">{error}</p>{/if}
  {#if st.stage === "Done"}
    {@const champ = st.champion !== null ? session.teams[st.champion] : null}
    {@const place = standings.findIndex((s) => s.team === session.human) + 1}
    {@const mine = standings.find((s) => s.team === session.human)}
    <div class="cols">
      <section class="felt-panel end">
        <h1 class="bc">Season over</h1>
        {#if champ}
          <div class="banner bc" style:background={champ.colors[0]} style:color={ink(champ.colors[0])}>
            🏆 {champ.name} — champions
          </div>
        {/if}
        <div class="summary">
          <div><span class="muted">Your {me.name}</span><b class="bc big">{record(me.record)}</b><span>{finish()}</span></div>
          <div><span class="muted">League rank</span><b class="bc big">{place}</b><span class="muted">of {standings.length}{st.seeds.includes(session.human) ? ` · seed ${st.seeds.indexOf(session.human) + 1}` : ""}</span></div>
          {#if mine}
            <div><span class="muted">Points</span><b class="bc big">{mine.points_for}–{mine.points_against}</b><span class="muted">{mine.points_for - mine.points_against >= 0 ? "+" : ""}{mine.points_for - mine.points_against} differential</span></div>
          {/if}
          <div><span class="muted">Team OVR</span><Ovr ovr={me.ovr.overall} size="1.6rem" /><span class="muted">OFF {me.ovr.offense} · DEF {me.ovr.defense}</span></div>
        </div>
        {#if awards}
          <h2 class="bc">Awards</h2>
          <div class="award-grid">
            {#each AWARDS as [k, label] (k)}
              {@const id = awards[k]}
              {@const n = id !== null ? session.names[String(id)] : null}
              {@const l = id !== null ? seasonLines.get(id) : undefined}
              <button class="award-card" class:me={n?.[3] === session.human} disabled={id === null} onclick={() => id !== null && (detail = id)}>
                <span class="bc label">{label}</span>
                {#if n}
                  <span class="who">
                    <TeamTag team={session.teams[n[3]]} />
                    <b>{n[0]}</b> <span class="muted">{n[2]}</span>
                    <Ovr ovr={n[4]} pct={n[5]} size="0.75rem" />
                  </span>
                  {#if l}<span class="muted line">{statLine(l)}</span>{/if}
                {:else}
                  <span class="muted">—</span>
                {/if}
              </button>
            {/each}
          </div>
          {@const honored = honors(awards)}
          <h2 class="bc">Your honors</h2>
          {#if honored.length}
            <ul class="honors">{#each honored as h (h)}<li>{h}</li>{/each}</ul>
          {:else}
            <p class="muted">None of your players made an award list this year.</p>
          {/if}
          <p class="muted">Your run is in the hall of fame on the title screen.</p>
        {/if}
        <div class="row">
          <button class="primary" onclick={onexit}>Back to the title screen</button>
          <button onclick={onroster}>Roster</button>
        </div>
      </section>
      <div class="side">
        {@render yourLeaders()}
        <section class="felt-panel">
          <h2 class="bc">Final standings</h2>
          <table class="stats">
            <thead><tr><th>Team</th><th>W-L</th><th>OVR</th><th>PF</th><th>PA</th></tr></thead>
            <tbody>
              {#each standings as s, k (s.team)}
                <tr class:me={s.team === session.human}>
                  <td><span class="muted">{k + 1}.</span> <TeamTag team={session.teams[s.team]} name />{st.champion === s.team ? " 🏆" : ""}</td>
                  <td>{record([s.wins, s.losses, s.ties])}</td>
                  <td><Ovr ovr={session.teams[s.team].ovr.overall} size="0.7rem" /></td>
                  <td>{s.points_for}</td>
                  <td>{s.points_against}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </section>
      </div>
    </div>
  {:else}
    <div class="cols">
      <section class="felt-panel match">
        {#if matchup}
          {@const opp = session.teams[matchup.opponent]}
          {@const sides = matchup.home ? [opp, me] : [me, opp]}
          <h1 class="bc">{pending?.label ?? st.label}{#if session.divisional(session.human, opp.id)}<span class="div-tag" title="A division game: it counts toward the division title">DIVISION</span>{/if}</h1>
          <div class="versus">
            {#each sides as t, k (t.id)}
              <div class="pennant" style:background={t.colors[0]} style:color={ink(t.colors[0])} style:border-color={t.colors[1]}>
                <b class="bc">{t.abbr}</b>
                <span>{t.name}</span>
                <small>{record(t.record)}{k === 1 ? " · home" : " · away"}</small>
                <span class="team-ovr">
                  <span>OVR <Ovr ovr={t.ovr.overall} size="0.9rem" /></span>
                  <span>OFF <Ovr ovr={t.ovr.offense} size="0.9rem" /></span>
                  <span>DEF <Ovr ovr={t.ovr.defense} size="0.9rem" /></span>
                </span>
              </div>
              {#if k === 0}<span class="at bc">at</span>{/if}
            {/each}
          </div>

          <h2 class="bc"><span class="step">1</span> Practice</h2>
          {#if !practiced}
            <div class="plan">
              <div>
                <b>Focus:</b>
                {#each plan.focus as f, i (i)}{i > 0 ? ", " : " "}{positionOf[f.position] ?? f.position} {ratingNames.get(f.attr) ?? f.attr}{:else}
                  <span class="warn">none: nobody grows this week</span>{/each}
              </div>
              <div>{#if intensityMatters}<b>Intensity:</b> {plan.intensity} · {/if}<b>Game plan:</b> {gamePlan}</div>
            </div>
            <div class="row">
              <button class="primary" disabled={busy} onclick={practice}>Run practice</button>
              <button onclick={ontraining}>Change the plan</button>
            </div>
          {:else if report}
            {@const shown = showAll ? growth : growth.slice(0, 6)}
            <div class="report">
              {#each shown as g (g.id)}
                <div class="grow" role="button" tabindex="0" onclick={() => (detail = g.id)} onkeydown={(e) => e.key === "Enter" && (detail = g.id)}>
                  <span class="who">{session.names[String(g.id)]?.[2]} {session.name(g.id)}</span>
                  <span class="gains muted">{g.attrs.map(([a, d]) => `+${(d * 100).toFixed(1)} ${ratingNames.get(a) ?? a}`).join(", ")}</span>
                  <span class="ovrs">
                    <Ovr ovr={g.ovr[1]} size="0.8rem" />
                    {#if g.ovr[1] > g.ovr[0]}<b class="good">+{g.ovr[1] - g.ovr[0]}</b>{/if}
                  </span>
                </div>
              {:else}
                <p class="muted small">No focus this week, so nobody grew.</p>
              {/each}
              {#if growth.length > 6}
                <button class="link" onclick={() => (showAll = !showAll)}>{showAll ? "Fewer" : `All ${growth.length} players`}</button>
              {/if}
              {#each report.moves as [id, move] (id + move)}
                <p class="good small">{session.name(id)} learned the {move.toLowerCase()}.</p>
              {/each}
              {#each report.hurt as id (id)}
                <p class="bad small">{session.name(id)} ({tagOf(id)}) was hurt in practice: out this week.</p>
              {/each}
            </div>
          {:else}
            <p class="muted small">Practice is done.</p>
          {/if}

          <h2 class="bc"><span class="step">2</span> The game</h2>
          {#if !practiced}<p class="muted small">After practice.</p>{/if}
          <div class="modes">
            <button class="mode" disabled={!practiced} onclick={() => play("full")} title="Every snap, live (coach mode if it's on)"><b class="bc">Watch the game</b></button>
            <button class="mode" disabled={!practiced} onclick={() => play("key")} title="The plays that matter (the rules below)"><b class="bc">Key moments</b></button>
            <button class="mode" disabled={!practiced} onclick={() => play("highlights")} title="The result, then the highlight reel"><b class="bc">Sim + highlights</b></button>
            <button class="mode" disabled={busy || !practiced} onclick={simWeek} title="Straight to the scores"><b class="bc">Sim it</b></button>
          </div>

          <details class="options">
            <summary>Coach mode: {prefs.coach === "off" ? "off" : prefs.coach === "every" ? "every snap" : "chosen situations"} · key moment rules</summary>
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
            <b class="small">Key moments shown</b>
            <div class="row checks">
              {#each RULES as [k, label] (k)}
                <label><input type="checkbox" bind:checked={prefs.rules[k]} /> {label}</label>
              {/each}
            </div>
          </details>
          {@render around(!practiced)}
        {:else}
          <h1 class="bc">{pending?.label ?? st.label}</h1>
          <p>{st.stage === "Playoffs" ? "Your season is over: the playoffs go on without you." : "No game for you this week."}</p>
          <button class="primary" disabled={busy} onclick={simWeek}>Sim the week</button>
          {@render around(false)}
        {/if}
        <div class="row end-row">
          {#if st.stage === "Regular"}<button disabled={busy} onclick={() => simMany(false)}>Sim to the playoffs</button>{/if}
          <button disabled={busy} onclick={() => simMany(true)}>Sim to the end of the season</button>
          <button onclick={onroster}>Roster</button>
        </div>
      </section>

      <div class="side">
        {@render yourLeaders()}

        {#if ahead.length}
          <section class="felt-panel">
            <h2 class="bc">Schedule</h2>
            <div class="sched">
              {#each ahead.slice(0, 6) as g (g.week)}
                {@const home = g.home === session.human}
                {@const opp = session.teams[home ? g.away : g.home]}
                <div class="game" class:now={g.week === st.week}>
                  <span class="muted wk">Wk {g.week + 1}</span>
                  <span class="vs">{home ? "vs" : "at"}</span>
                  <TeamTag team={opp} />
                  <span class="muted">{recordOf(opp.id)}</span>
                  {#if session.divisional(session.human, opp.id)}<span class="div-tag" title="Division game">DIV</span>{/if}
                </div>
              {/each}
              {#if ahead.length > 6}<div class="muted small">…and {ahead.length - 6} more</div>{/if}
            </div>
          </section>
        {/if}

        {#if weekly}
          <section class="felt-panel">
            <h2 class="bc">Players of the week <span class="muted small">{weekly.label}</span></h2>
            {#each weekly.league as [award, id, l] (award)}
              {@const n = session.names[String(id)]}
              <div class="pow">
                <span class="award bc">{award}</span>
                {#if n}<TeamTag team={session.teams[n[3]]} />{/if}
                <button class="link" onclick={() => (detail = id)}>{session.name(id)}</button>
                <span class="muted">{n?.[2] ?? ""}</span>
                <span class="fp" title="Fantasy-style points"><b>{ptsOf(id, l)}</b> pts</span>
                <div class="muted line">{statLine(l)}</div>
              </div>
            {/each}
            <details>
              <summary>Every team's player of the game</summary>
              {#each weekly.teams as [team, id, l] (team)}
                <div class="pow team" class:me={team === session.human}>
                  <TeamTag team={session.teams[team]} />
                  <button class="link" onclick={() => (detail = id)}>{session.name(id)}</button>
                  <span class="muted">{session.names[String(id)]?.[2]}</span>
                  <span class="fp"><b>{ptsOf(id, l)}</b> pts</span>
                  <div class="muted line">{statLine(l)}</div>
                </div>
              {/each}
            </details>
          </section>
        {/if}

        {#if weekPlays.length}
          <section class="felt-panel">
            <h2 class="bc">Plays of the week <span class="muted small">{weekPlays[0].label}</span></h2>
            {#each weekPlays as p, k (p.i)}
              <button class="wplay" onclick={() => onplays(p.i)}>
                <span class="rank bc">{k + 1}</span>
                <TeamTag team={session.teams[p.team]} />
                <span class="what"><b>{p.reason}</b> <span class="muted">Q{p.record.period} {p.record.clock}</span><br /><small>{namedSummary(session, p.record.summary, p.roles)}</small></span>
                <span class="go">▶</span>
              </button>
            {/each}
          </section>
        {/if}

        <section class="felt-panel">
          <h2 class="bc">Division</h2>
          <table class="stats">
            <thead><tr><th>Team</th><th>W-L</th><th>OVR</th><th>PF</th><th>PA</th><th>Diff</th><th>Strk</th></tr></thead>
            <tbody>
              {#each division as s (s.team)}
                {@const team = session.teams[s.team]}
                <tr class:me={s.team === session.human}>
                  <td><TeamTag {team} name /></td>
                  <td>{record([s.wins, s.losses, s.ties])}</td>
                  <td><Ovr ovr={team.ovr.overall} size="0.75rem" /></td>
                  <td>{s.points_for}</td>
                  <td>{s.points_against}</td>
                  <td class:pos={s.points_for > s.points_against} class:neg={s.points_for < s.points_against}>{s.points_for - s.points_against > 0 ? "+" : ""}{s.points_for - s.points_against}</td>
                  <td>{s.streak || "–"}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </section>
      </div>
    </div>
  {/if}
</div>

{#snippet yourLeaders()}
  <section class="felt-panel">
    <h2 class="bc">Your leaders</h2>
    <table class="stats leaders">
      <tbody>
        {#each leaders as [label, l] (label)}
          <tr>
            <td class="muted">{label}</td>
            {#if l}
              {@const o = session.ovr(l.id)}
              <td>
                <button class="link" onclick={() => (detail = l.id)}>{session.name(l.id)}</button>
                <span class="muted">{session.names[String(l.id)]?.[2] ?? ""}</span>
                {#if o}<Ovr ovr={o.ovr} pct={o.pct} size="0.75rem" />{/if}
                <div class="muted line">{statLine(l)}</div>
              </td>
            {:else}
              <td class="muted">—</td>
            {/if}
          </tr>
        {/each}
      </tbody>
    </table>
  </section>
{/snippet}

{#if detail !== null}
  {@const team = session.teams[session.names[String(detail)]?.[3] ?? session.human]}
  <PlayerDetail league={session.league} id={detail} colors={team.colors} teamName={team.name} onclose={() => (detail = null)} />
{/if}

{#snippet around(locked: boolean)}
  {#if otherGames.length}
    <h2 class="bc">Around the league</h2>
    {#if locked}<p class="muted small">Watch other games after practice.</p>{/if}
    <div class="around">
      {#each otherGames as [[home, away], k] (k)}
        {@const h = session.teams[home]}
        {@const a = session.teams[away]}
        <div class="around-game">
          <TeamTag team={a} /> <span class="muted">{recordOf(away)}</span>
          <span class="muted">at</span>
          <TeamTag team={h} /> <span class="muted">{recordOf(home)}</span>
          {#if st.stage === "Regular" && session.divisional(home, away)}<span class="div-tag" title="Division game">DIV</span>{/if}
          <span class="watch-buttons">
            <button disabled={locked || busy} onclick={() => watchOther(k, "full")}>Watch</button>
            <button disabled={locked || busy} onclick={() => watchOther(k, "key")}>Key moments</button>
          </span>
        </div>
      {/each}
    </div>
  {/if}
{/snippet}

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
  .side {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }
  h1 {
    margin: 0 0 0.6rem;
    font-size: 1.8rem;
  }
  h2 {
    margin: 1rem 0 0.4rem;
    font-size: 1.1rem;
    color: var(--gold);
  }
  .versus {
    display: flex;
    align-items: center;
    gap: 0.8rem;
    flex-wrap: wrap;
  }
  .at {
    font-size: 1.4rem;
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
    font-size: 2rem;
    line-height: 1;
  }
  .around {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    margin-bottom: 0.6rem;
  }
  .around-game {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.35rem;
    padding: 0.3rem 0.5rem;
    background: rgba(0, 0, 0, 0.2);
    border-radius: 4px;
  }
  .around-game .watch-buttons {
    margin-left: auto;
    display: flex;
    gap: 0.3rem;
  }
  .around-game .watch-buttons button {
    padding: 0.15rem 0.5rem;
    font-size: 0.85rem;
  }
  .modes {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(11rem, 1fr));
    gap: 0.5rem;
  }
  .mode {
    display: flex;
    justify-content: center;
    padding: 0.6rem 0.7rem;
    background: rgba(0, 0, 0, 0.35);
  }
  .mode b {
    font-size: 1.1rem;
    color: var(--gold);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem 1rem;
    align-items: center;
  }
  .checks {
    margin: 0.4rem 0;
    font-size: 0.9rem;
  }
  .end-row {
    margin-top: 1rem;
  }
  details {
    margin-top: 0.5rem;
  }
  summary {
    cursor: pointer;
    color: var(--gold);
  }
  .small {
    font-size: 0.8rem;
  }
  tr.me td {
    color: var(--gold);
    font-weight: 700;
  }
  td.pos {
    color: #7fe0a0;
  }
  td.neg {
    color: #f08a7a;
  }
  .wplay {
    display: grid;
    grid-template-columns: 1.1rem auto 1fr auto;
    gap: 0.45rem;
    align-items: center;
    width: 100%;
    margin-bottom: 0.25rem;
    padding: 0.3rem 0.45rem;
    text-align: left;
    background: rgba(0, 0, 0, 0.22);
    font-size: 0.85rem;
  }
  .wplay .rank,
  .wplay .go {
    color: var(--gold);
  }
  .wplay small {
    color: var(--muted);
  }
  .fp {
    margin-left: 0.3rem;
    font-size: 0.8rem;
  }
  .fp b {
    color: var(--gold);
  }
  .wk {
    min-width: 2.6rem;
  }
  .vs {
    min-width: 1.2rem;
  }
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
    font-size: 1.6rem;
    line-height: 1.1;
  }
  .award-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(16rem, 100%), 1fr));
    gap: 0.5rem;
  }
  .award-card {
    display: grid;
    gap: 0.2rem;
    padding: 0.5rem 0.6rem;
    text-align: left;
    background: rgba(0, 0, 0, 0.22);
    min-width: 0;
  }
  .award-card .label {
    color: var(--gold);
    font-size: 0.85rem;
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
    font-size: 0.78rem;
  }
  .honors {
    margin: 0.2rem 0;
    padding-left: 1.2rem;
  }
  .banner {
    padding: 0.8rem 1rem;
    font-size: 1.6rem;
    border-radius: 6px;
    margin-bottom: 0.6rem;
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
    font-size: 1.3rem;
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
  .step {
    display: inline-grid;
    place-items: center;
    width: 1.3rem;
    height: 1.3rem;
    margin-right: 0.2rem;
    border-radius: 50%;
    background: var(--gold);
    color: #111;
    font-size: 0.85rem;
  }
  .team-ovr {
    display: flex;
    gap: 0.6rem;
    margin-top: 0.35rem;
    font-size: 0.75rem;
    font-family: var(--bc);
  }
  .plan {
    font-size: 0.9rem;
    margin-bottom: 0.4rem;
  }
  .warn {
    color: #ffb36b;
  }
  .report {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
  }
  .grow {
    display: grid;
    grid-template-columns: minmax(9rem, auto) 1fr auto;
    gap: 0.6rem;
    align-items: center;
    padding: 0.15rem 0.2rem;
    font-size: 0.85rem;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
    cursor: pointer;
  }
  .grow:hover {
    background: rgba(255, 255, 255, 0.05);
  }
  .gains {
    font-size: 0.75rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ovrs {
    white-space: nowrap;
  }
  .good {
    color: #9be89b;
    margin: 0.2rem 0;
  }
  .bad {
    color: #ff9a8a;
    margin: 0.2rem 0;
  }
  button.link {
    padding: 0;
    background: none;
    border: none;
    color: var(--ink);
    text-decoration: underline dotted;
    font-size: inherit;
  }
  .options {
    margin-top: 0.8rem;
  }
  .leaders td {
    vertical-align: top;
    text-align: left;
  }
  .line {
    font-size: 0.75rem;
    white-space: normal;
  }
  .sched {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
  }
  .game {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    font-size: 0.88rem;
  }
  .game.now {
    color: var(--gold);
  }
  .pow {
    padding: 0.25rem 0;
    font-size: 0.88rem;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
  }
  .pow.team {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 0.4rem;
  }
  .pow.team .line {
    flex-basis: 100%;
  }
  .pow.me b {
    color: var(--gold);
  }
  .award {
    display: inline-block;
    min-width: 4.2rem;
    color: var(--gold);
  }
  @media (max-width: 820px) {
    .cols {
      grid-template-columns: 1fr;
    }
  }
</style>
