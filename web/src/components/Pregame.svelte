<script lang="ts" module>
  import { parse, statLine, type DepthView, type PlayerLine, type PlayerView, type Session, type Team } from "../lib/league";

  /** A team as the intro shows it: its OVRs' league ranks, its best unit and the players to watch. */
  export type Preview = {
    team: Team;
    rec: string;
    ranks: { overall: number; offense: number; defense: number };
    unit: { group: string; ovr: number; rank: number } | null;
    /** Each with his season line, or where he ranks at his position before he has one. */
    stars: { player: PlayerView; about: string }[];
  };

  /** Stars shown for each team, at most one from each position group. */
  const STARS = 3;
  /** The groups a unit can be (not the specialists), and how a broadcast names them. */
  const UNITS: Record<string, string> = {
    QB: "Quarterback",
    RB: "Backfield",
    WR: "Receivers",
    TE: "Tight ends",
    OL: "Offensive line",
    DL: "Defensive line",
    LB: "Linebackers",
    CB: "Cornerbacks",
    S: "Safeties",
  };
  export const unitName = (g: string) => UNITS[g] ?? g;

  /** 1 for the league's best at `get`. */
  function rankOf(teams: Team[], team: Team, get: (x: Team) => number): number {
    return teams.filter((x) => get(x) > get(team)).length + 1;
  }

  export function preview(session: Session, id: number, rec: string): Preview {
    const team = session.teams[id];
    const all = session.teams;
    const groupOvr = (g: string) => (x: Team) => x.ovr.groups.find(([p]) => p === g)?.[1] ?? 0;
    const units = team.ovr.groups
      .filter(([g]) => g in UNITS)
      .map(([group, ovr]) => ({ group, ovr, rank: rankOf(all, team, groupOvr(group)) }))
      .sort((a, z) => a.rank - z.rank || z.ovr - a.ovr);

    // The healthy starters, best OVR first, one from each group.
    const roster = new Map(parse<PlayerView[]>(session.league.roster(id)).map((p) => [p.id, p]));
    const depth = parse<DepthView>(session.league.depthChart(id));
    const starters: PlayerView[] = [];
    for (const [pos, ids] of Object.entries(depth.order)) {
      if (!(pos in UNITS)) continue;
      const healthy = ids.map((k) => roster.get(k)).filter((p): p is PlayerView => !!p && p.out === 0);
      starters.push(...healthy.slice(0, depth.starters[pos] ?? 1));
    }
    starters.sort((a, z) => z.ovr - a.ovr || z.pct - a.pct);
    const lines = new Map(parse<PlayerLine[]>(session.league.teamSeason(id)).map((l) => [l.id, l]));
    const stars: Preview["stars"] = [];
    const used = new Set<string>();
    for (const p of starters) {
      if (stars.length >= STARS) break;
      if (used.has(p.group)) continue;
      used.add(p.group);
      const line = lines.get(p.id);
      // Linemen's lines are empty: they get their rank instead.
      const shown = line && line.games > 0 ? statLine(line) : "";
      stars.push({ player: p, about: shown || `Better than ${p.pct}% of ${p.group}s` });
    }
    return {
      team,
      rec,
      ranks: {
        overall: rankOf(all, team, (x) => x.ovr.overall),
        offense: rankOf(all, team, (x) => x.ovr.offense),
        defense: rankOf(all, team, (x) => x.ovr.defense),
      },
      unit: units[0] ?? null,
      stars,
    };
  }
</script>

<script lang="ts">
  // The pregame open, before the kickoff: the matchup (records, OVRs and
  // their league ranks), then each team's card, away first: its best unit
  // and its players to watch (the best healthy starters, one from a
  // group, with their season lines once they have one). Each card holds
  // for `HOLD` ms; a click moves on, Skip ends it. The game waits for it.
  import { onMount } from "svelte";
  import TeamLogo from "./TeamLogo.svelte";
  import Ovr from "./Ovr.svelte";
  import { ink, ordinal, rankColor } from "../lib/league";

  type Props = {
    session: Session;
    /** [home, away]. */
    teams: [number, number];
    colors: [string, string];
    /** Under each name: [home, away] records (or seeds). */
    subs: [string, string];
    onclose: () => void;
  };
  let { session, teams, colors, subs, onclose }: Props = $props();

  /** How long each card holds, ms: the matchup, then each team's. */
  const HOLD = [2600, 3800, 3800];

  const sides = $derived([preview(session, teams[0], subs[0]), preview(session, teams[1], subs[1])]);
  const heading = $derived(
    session.state.label + (session.state.stage !== "Playoffs" && session.divisional(teams[0], teams[1]) ? " · Division game" : ""),
  );
  const count = $derived(session.teams.length);
  /** Card k: 0 the matchup, 1 the away team, 2 home. */
  let card = $state(0);
  let timer = 0;

  const rankTier = (rank: number) => rankColor(count > 1 ? (100 * (count - rank)) / (count - 1) : 50);

  function next() {
    window.clearTimeout(timer);
    if (card >= HOLD.length - 1) return onclose();
    card++;
    timer = window.setTimeout(next, HOLD[card]);
  }

  onMount(() => {
    timer = window.setTimeout(next, HOLD[0]);
    return () => window.clearTimeout(timer);
  });

  export function advance() {
    next();
  }
</script>

<div class="pregame bc" role="presentation" onclick={next} onpointerdown={(e) => e.stopPropagation()} onpointerup={(e) => e.stopPropagation()}>
  {#key card}
    {#if card === 0}
      <div class="matchup">
        <div class="head">{heading}</div>
        <div class="teams">
          {#each [1, 0] as k (k)}
            {@const s = sides[k]}
            <div class="side" style:background={colors[k]} style:color={ink(colors[k])}>
              <TeamLogo team={s.team} size="3rem" />
              <span class="abbr">{s.team.abbr}</span>
              <span class="name">{s.team.name}</span>
              {#if s.rec}<span class="rec">{s.rec}</span>{/if}
            </div>
            {#if k === 1}<div class="at">at</div>{/if}
          {/each}
        </div>
        <div class="tale">
          {#each [["Team", "overall"], ["Offense", "offense"], ["Defense", "defense"]] as const as [label, key] (key)}
            <div class="line">
              {#each [1, 0] as k (k)}
                {@const s = sides[k]}
                {@const r = s.ranks[key]}
                <span class="val" class:left={k === 1}>
                  <Ovr ovr={s.team.ovr[key]} tier={rankTier(r)} size="1.15rem" />
                  <small>{ordinal(r)}</small>
                </span>
                {#if k === 1}<span class="label">{label}</span>{/if}
              {/each}
            </div>
          {/each}
        </div>
      </div>
    {:else}
      {@const k = card === 1 ? 1 : 0}
      {@const s = sides[k]}
      <div class="card">
        <div class="strip" style:background={colors[k]} style:color={ink(colors[k])}>
          <TeamLogo team={s.team} size="2.4rem" />
          <span class="abbr">{s.team.abbr}</span>
          <span class="name">{s.team.name}{#if s.rec}<small>{s.rec}</small>{/if}</span>
          <span class="title">Players to watch</span>
        </div>
        {#each s.stars as { player: p, about }, n (p.id)}
          <div class="star" style:--c={colors[k]} style:animation-delay="{120 + n * 110}ms">
            <Ovr ovr={p.ovr} size="1.5rem" />
            <span class="who">
              <b>{p.name}</b>
              <span class="pos">#{p.number} · {p.position}</span>
            </span>
            <span class="what">{about}</span>
          </div>
        {/each}
        {#if s.unit}
          <div class="unit">
            <span class="label">Best unit</span>
            <b>{unitName(s.unit.group)}</b>
            <Ovr ovr={s.unit.ovr} tier={rankTier(s.unit.rank)} size="1rem" />
            <small>{ordinal(s.unit.rank)} of {count}</small>
          </div>
        {/if}
      </div>
    {/if}
  {/key}
  <div class="foot">
    <span class="pips">{#each HOLD as _, n (n)}<i class:on={n <= card}></i>{/each}</span>
    <button
      onclick={(e) => {
        e.stopPropagation();
        onclose();
      }}>Skip</button
    >
  </div>
</div>

<style>
  .pregame {
    position: absolute;
    inset: 0;
    z-index: 6;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.8rem;
    padding: 1rem;
    background: radial-gradient(ellipse at center, rgba(8, 12, 9, 0.55), rgba(4, 6, 5, 0.85));
    cursor: pointer;
    animation: fade 0.3s ease-out;
  }
  .matchup,
  .card {
    width: min(40rem, 100%);
    animation: sweep 0.35s ease-out;
  }
  .head {
    padding: 0.2rem 0.8rem;
    background: var(--gold);
    color: #111;
    font-size: 1rem;
    text-align: center;
    letter-spacing: 0.08em;
  }
  .teams {
    display: flex;
    align-items: stretch;
  }
  .teams .side {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 0.7rem 0.5rem;
    box-shadow: 0 6px 20px #000a;
  }
  .teams .abbr {
    font-size: clamp(2.4rem, 9vw, 4.2rem);
    font-weight: 800;
    line-height: 1;
  }
  .teams .name {
    font-size: 1.05rem;
  }
  .teams .rec {
    font-size: 0.85rem;
    opacity: 0.85;
  }
  .at {
    display: flex;
    align-items: center;
    padding: 0 0.8rem;
    background: #111;
    color: var(--muted);
    font-size: 1.2rem;
  }
  .tale {
    background: rgba(15, 18, 16, 0.94);
    padding: 0.3rem 0;
  }
  .tale .line {
    display: grid;
    grid-template-columns: 1fr 7rem 1fr;
    align-items: center;
    padding: 0.2rem 1rem;
  }
  .tale .label {
    text-align: center;
    color: var(--muted);
    font-size: 0.9rem;
  }
  .tale .val {
    display: flex;
    align-items: baseline;
    gap: 0.4rem;
  }
  .tale .val.left {
    justify-content: flex-end;
  }
  .tale small,
  .unit small {
    color: var(--muted);
    font-size: 0.8rem;
  }
  .strip {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    padding: 0.45rem 0.9rem;
    box-shadow: 0 6px 20px #000a;
  }
  .strip .abbr {
    font-size: 2rem;
    font-weight: 800;
    line-height: 1;
  }
  .strip .name {
    display: flex;
    flex-direction: column;
    font-size: 1.05rem;
    line-height: 1.1;
  }
  .strip .name small {
    font-size: 0.75rem;
    opacity: 0.85;
  }
  .strip .title {
    margin-left: auto;
    font-size: 0.9rem;
    letter-spacing: 0.08em;
    opacity: 0.9;
  }
  .star {
    display: grid;
    grid-template-columns: auto 12rem 1fr;
    align-items: center;
    gap: 0.8rem;
    padding: 0.45rem 0.9rem;
    background: rgba(15, 18, 16, 0.94);
    border-left: 0.4rem solid var(--c);
    border-top: 1px solid rgba(255, 255, 255, 0.06);
    animation: slide 0.3s ease-out backwards;
  }
  .who {
    display: flex;
    flex-direction: column;
    line-height: 1.15;
  }
  .who b {
    font-size: 1.15rem;
  }
  .pos {
    color: var(--muted);
    font-size: 0.8rem;
  }
  .what {
    font-size: 0.9rem;
    text-transform: none;
    letter-spacing: 0;
  }
  .unit {
    display: flex;
    align-items: baseline;
    gap: 0.5rem;
    padding: 0.4rem 0.9rem;
    background: #1d2420;
    animation: slide 0.3s ease-out 0.5s backwards;
  }
  .unit .label {
    color: var(--gold);
    font-size: 0.85rem;
    letter-spacing: 0.06em;
  }
  .foot {
    display: flex;
    align-items: center;
    gap: 0.8rem;
  }
  .pips {
    display: flex;
    gap: 0.3rem;
  }
  .pips i {
    width: 1.4rem;
    height: 3px;
    background: rgba(255, 255, 255, 0.25);
  }
  .pips i.on {
    background: var(--gold);
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
  @keyframes sweep {
    from {
      transform: scaleX(0.6);
      opacity: 0;
    }
  }
  @keyframes slide {
    from {
      transform: translateX(-1.5rem);
      opacity: 0;
    }
  }
  @media (max-width: 640px) {
    .star {
      grid-template-columns: auto 1fr;
    }
    .what {
      grid-column: 2;
      font-size: 0.8rem;
    }
    .strip .title {
      display: none;
    }
  }
</style>
