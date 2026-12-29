<script lang="ts">
  // What a team's unit score is made of: each stat, the league's average,
  // the team's rank in it and how much it counts; for the offense, the
  // defense and the whole, the units they're made of (click one for its
  // own).
  import type { Session } from "../lib/league";
  import { ABOUT_SCORES, MADE_OF, place, showStat, type Unit, type UnitScores } from "../lib/units";
  import Dialog from "./Dialog.svelte";

  type Props = { session: Session; units: UnitScores[]; unit: Unit; team: number; onunit: (unit: Unit) => void; onclose: () => void };
  let { session, units, unit, team, onunit, onclose }: Props = $props();

  const u = $derived(units.find((x) => x.unit === unit) ?? units[0]);
  const from = $derived((MADE_OF[unit] ?? []).map((k) => units.find((x) => x.unit === k)).filter((x) => x !== undefined));
  const count = $derived(session.teams.length);
  const tone = (rank: number) => (rank <= Math.max(3, count / 8) ? "top" : rank > count - Math.max(3, count / 8) ? "bottom" : "");
</script>

<Dialog title="{session.teams[team].name}: {u.label.toLowerCase()}" width="38rem" {onclose}>
  <p class="score" title={ABOUT_SCORES}><b class="bc">{u.scores[team].toFixed(0)}</b> <span>{place(u.ranks[team], count)}</span></p>
  {#if from.length}
    <table class="stats">
      <thead><tr><th>Unit</th><th>Score</th><th>Rank</th></tr></thead>
      <tbody>
        {#each from as x (x.unit)}
          <tr>
            <td><button class="link" onclick={() => onunit(x.unit)}>{x.label}</button></td>
            <td><b>{x.scores[team].toFixed(0)}</b></td>
            <td class={tone(x.ranks[team])}>{x.ranks[team]}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {:else}
    <table class="stats">
      <thead>
        <tr><th>{u.allowed ? "Allowed" : "Stat"}</th><th>{session.teams[team].abbr}</th><th>League</th><th>Rank</th><th title="Share of the score">Counts</th></tr>
      </thead>
      <tbody>
        {#each u.stats as s, k (s.label)}
          {@const p = u.parts[team][k]}
          <tr title={s.about}>
            <td>{s.label}</td>
            <td><b>{showStat(p.value, s.show)}</b></td>
            <td class="muted">{showStat(u.averages[k], s.show)}</td>
            <td class={p.value === null ? "" : tone(p.rank)}>{p.value === null ? "–" : p.rank}</td>
            <td class="muted">{Math.abs(s.weight)}%</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</Dialog>

<style>
  .score {
    display: flex;
    align-items: baseline;
    gap: 0.6rem;
    margin: 0 0 0.4rem;
  }
  .score b {
    font-size: var(--t-3xl);
    line-height: 1;
  }
  .top {
    color: #7fe0a0;
  }
  .bottom {
    color: #f08a7a;
  }
</style>
