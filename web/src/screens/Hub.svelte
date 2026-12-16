<script lang="ts">
  // The week: your matchup, how to play it (Q2's watch modes and P3's
  // coach mode), the division, and the news. At the end of the run: the
  // champion, the awards, and your entry in the hall of fame (P5).
  import { addHall } from "../lib/store";
  import {
    after,
    ink,
    opponentOf,
    parse,
    record,
    type Awards,
    type GameResult,
    type PendingWeek,
    type Session,
    type Standing,
  } from "../lib/league";
  import { loadWatchPrefs, saveWatchPrefs, type WatchSpec } from "./Watch.svelte";

  type Props = {
    session: Session;
    rev: number;
    changed: () => Promise<void>;
    onwatch: (spec: WatchSpec) => void;
    onweek: (results: GameResult[]) => Promise<void>;
    onroster: () => void;
    onexit: () => void;
  };
  let { session, rev, changed, onwatch, onweek, onroster, onexit }: Props = $props();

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

  $effect(() => saveWatchPrefs(prefs));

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

  async function simSeason() {
    if (!confirm("Sim the rest of the season? Your games are played for you.")) return;
    busy = true;
    try {
      parse<null>(session.league.simToEnd());
      await changed();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  function play(mode: WatchSpec["mode"]) {
    onwatch({ ...prefs, mode });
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
  const AWARDS: [keyof Omit<Awards, "all_league">, string][] = [
    ["mvp", "MVP"],
    ["offensive_player", "Offensive Player of the Year"],
    ["defensive_player", "Defensive Player of the Year"],
    ["offensive_rookie", "Offensive Rookie of the Year"],
    ["defensive_rookie", "Defensive Rookie of the Year"],
  ];
  function honors(a: Awards): string[] {
    const mine = (id: number) => session.names[String(id)]?.[3] === session.human;
    const out: string[] = [];
    for (const [k, label] of AWARDS) {
      const id = a[k];
      if (id !== null && mine(id)) out.push(`${label}: ${session.name(id)}`);
    }
    for (const [slot, id] of a.all_league) if (mine(id)) out.push(`All-League ${slot}: ${session.name(id)}`);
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
  {#if error}<p class="error">{error}</p>{/if}
  {#if st.stage === "Done"}
    {@const champ = st.champion !== null ? session.teams[st.champion] : null}
    <section class="felt-panel end">
      <h1 class="bc">Season over</h1>
      {#if champ}
        <div class="banner bc" style:background={champ.colors[0]} style:color={ink(champ.colors[0])}>
          🏆 {champ.name} — champions
        </div>
      {/if}
      <p>Your {me.name}: {record(me.record)} · <b>{finish()}</b></p>
      {#if awards}
        <h2 class="bc">Awards</h2>
        <table class="stats">
          <tbody>
            {#each AWARDS as [k, label] (k)}
              {@const id = awards[k]}
              <tr><td>{label}</td><td>{id !== null ? session.tag(id) : "—"}</td></tr>
            {/each}
          </tbody>
        </table>
        {@const mine = honors(awards)}
        {#if mine.length}
          <h2 class="bc">Your honors</h2>
          <ul>{#each mine as h (h)}<li>{h}</li>{/each}</ul>
        {/if}
        <p class="muted">Your run is in the hall of fame.</p>
      {/if}
      <div class="row">
        <button class="primary" onclick={onexit}>Back to the title screen</button>
      </div>
    </section>
  {:else}
    <div class="cols">
      <section class="felt-panel match">
        <h1 class="bc">{pending?.label ?? st.label}</h1>
        {#if matchup}
          {@const opp = session.teams[matchup.opponent]}
          {@const sides = matchup.home ? [opp, me] : [me, opp]}
          <div class="versus">
            {#each sides as t, k (t.id)}
              <div class="pennant" style:background={t.colors[0]} style:color={ink(t.colors[0])} style:border-color={t.colors[1]}>
                <b class="bc">{t.abbr}</b>
                <span>{t.name}</span>
                <small>{record(t.record)}{k === 1 ? " · home" : " · away"}</small>
              </div>
              {#if k === 0}<span class="at bc">at</span>{/if}
            {/each}
          </div>

          <h2 class="bc">How to play it</h2>
          <div class="modes">
            <button class="mode" onclick={() => play("full")}>
              <b class="bc">Watch the game</b><small>Every snap, live. Coach mode if it's on.</small>
            </button>
            <button class="mode" onclick={() => play("key")}>
              <b class="bc">Key moments</b><small>The game runs; you see the plays that matter (rules below).</small>
            </button>
            <button class="mode" onclick={() => play("highlights")}>
              <b class="bc">Sim + highlights</b><small>The result, then the highlight reel.</small>
            </button>
            <button class="mode" disabled={busy} onclick={simWeek}>
              <b class="bc">Sim it</b><small>Straight to the scores.</small>
            </button>
          </div>

          <h2 class="bc">Coach mode</h2>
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
          <p class="muted small">
            With coach mode on you decide timeouts late in a half, 4th downs and tries, and pick plays where you chose to.
            It applies when you watch the full game or the key moments.
          </p>
          <details>
            <summary>Key moment rules</summary>
            <div class="row checks">
              {#each RULES as [k, label] (k)}
                <label><input type="checkbox" bind:checked={prefs.rules[k]} /> {label}</label>
              {/each}
            </div>
          </details>
        {:else}
          <p>{st.stage === "Playoffs" ? "Your season is over: the playoffs go on without you." : "No game for you this week."}</p>
          <button class="primary" disabled={busy} onclick={simWeek}>Sim the week</button>
        {/if}
        <div class="row end-row">
          <button disabled={busy} onclick={simSeason}>Sim to the end of the season</button>
          <button onclick={onroster}>Roster</button>
        </div>
      </section>

      <div class="side">
        <section class="felt-panel">
          <h2 class="bc">Division</h2>
          <table class="stats">
            <thead><tr><th>Team</th><th>W-L</th><th>PF</th><th>PA</th></tr></thead>
            <tbody>
              {#each division as s (s.team)}
                <tr class:me={s.team === session.human}>
                  <td>{session.teams[s.team].name}</td>
                  <td>{record([s.wins, s.losses, s.ties])}</td>
                  <td>{s.points_for}</td>
                  <td>{s.points_against}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </section>
        <section class="felt-panel news">
          <h2 class="bc">News</h2>
          {#each st.news as n, k (k)}<div class="item">{n}</div>{:else}<div class="muted">Nothing yet.</div>{/each}
        </section>
      </div>
    </div>
  {/if}
</div>

<style>
  .hub {
    min-height: 100%;
  }
  .cols {
    display: grid;
    grid-template-columns: minmax(0, 1.5fr) minmax(0, 1fr);
    gap: 1rem;
    max-width: 80rem;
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
  .modes {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(11rem, 1fr));
    gap: 0.5rem;
  }
  .mode {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 0.2rem;
    padding: 0.6rem 0.7rem;
    text-align: left;
    background: rgba(0, 0, 0, 0.35);
  }
  .mode b {
    font-size: 1.1rem;
    color: var(--gold);
  }
  .mode small {
    color: var(--muted);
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
  .news {
    max-height: 26rem;
    overflow: auto;
  }
  .item {
    font-size: 0.85rem;
    padding: 0.25rem 0;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
  }
  .end {
    max-width: 44rem;
    margin: 0 auto;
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
  @media (max-width: 820px) {
    .cols {
      grid-template-columns: 1fr;
    }
  }
</style>
