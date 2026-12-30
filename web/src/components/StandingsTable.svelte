<script lang="ts">
  // A standings table, the same everywhere (the week page, the standings):
  // each team with its playoff seed if the season ended today (once a game has been played), its record,
  // and OVR. `cut`, for rows in playoff order, draws the line under the last
  // team in. `full` adds the division record, the points and the streak. In the playoffs, beaten teams are dimmed.
  import { record, type Session, type Standing } from "../lib/league";
  import Ovr from "./Ovr.svelte";
  import TeamTag from "./TeamTag.svelte";

  type Props = { session: Session; rows: Standing[]; cut?: boolean; full?: boolean; numbered?: boolean };
  let { session, rows, cut = false, full = false, numbered = false }: Props = $props();

  const st = $derived(session.state);
  const seeds = $derived(rows.map((s) => session.projectedSeed(s.team)));
  /** The last row in the playoffs, when they come first. */
  const last = $derived(cut ? seeds.lastIndexOf(Math.max(0, ...seeds)) : -1);
  const set = $derived(st.seeds.length > 0);
  const beaten = (team: number) => set && (st.stage === "Done" ? team !== st.champion : !st.alive.includes(team));
  const diff = (s: Standing) => s.points_for - s.points_against;
  const run = (s: Standing) => (+s.streak.slice(1) >= 3 ? { W: "pos", L: "neg" }[s.streak[0]] : "");
</script>

<div class="scroll">
  <table class="stats">
    <thead>
      <tr>
        {#if numbered}<th class="n"></th>{/if}
        <th class="team">Team</th>
        {#if session.started}<th title={set ? "Playoff seed" : "Playoff seed if the season ended today"}>Seed</th>{/if}
        <th>W-L</th>
        <th>OVR</th>
        {#if full}
          <th title="Division record">Div</th>
          <th title="Points for less points against">Diff</th>
          <th title="Current streak">Strk</th>
        {/if}
      </tr>
    </thead>
    <tbody>
      {#each rows as s, k (s.team)}
        {@const team = session.teams[s.team]}
        <tr class:me={s.team === session.human} class:cut={k === last && k < rows.length - 1} class:beaten={beaten(s.team)}>
          {#if numbered}<td class="n muted">{k + 1}</td>{/if}
          <td class="team"><TeamTag {team} name />{#if st.champion === s.team}{" "}🏆{/if}</td>
          {#if session.started}<td class="seed">{seeds[k] || ""}</td>{/if}
          <td>{record([s.wins, s.losses, s.ties])}</td>
          <td><Ovr ovr={team.ovr.overall} size="0.75rem" /></td>
          {#if full}
            <td>{record([s.division_wins, s.division_losses, s.division_ties])}</td>
            <td class:pos={diff(s) > 0} class:neg={diff(s) < 0} title="{s.points_for} for, {s.points_against} against">{diff(s) > 0 ? "+" : ""}{diff(s)}</td>
            <td class={run(s)}>{s.streak || "–"}</td>
          {/if}
        </tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  .scroll {
    overflow-x: auto;
  }
  th.team,
  td.team {
    text-align: left;
  }
  .n {
    width: 1.6rem;
    text-align: right !important;
  }
  .seed {
    font-family: var(--bc);
    font-weight: 700;
    color: var(--gold);
  }
  tr.me td {
    background: rgba(232, 197, 71, 0.12);
    font-weight: 700;
  }
  tr.beaten td {
    opacity: 0.55;
  }
  tr.cut td {
    border-bottom: 2px dashed var(--gold);
  }
  .pos {
    color: #7fe0a0;
  }
  .neg {
    color: #f08a7a;
  }
</style>
