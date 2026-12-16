<script lang="ts">
  // The week's practice, in the film room: three focus points (a rating
  // for a position group, from the ratings its OVR uses; repeats stack),
  // the intensity, and an install against the next opponent, with the
  // scouting report that prices it. The plan stays until it's changed.
  import {
    after,
    focusOptions,
    POSITIONS,
    POSITION_KEYS,
    installs,
    parse,
    ratings,
    type Install,
    type Intensity,
    type Scouting,
    type Session,
    type TrainingPlan,
  } from "../lib/league";

  type Props = { session: Session; rev: number; changed: () => Promise<void> };
  let { session, rev, changed }: Props = $props();

  const FOCUS_POINTS = 3;
  const team = $derived(session.human);
  const view = $derived(after(rev, () => parse<{ plan: TrainingPlan; scouting: Scouting | null }>(session.league.training(team))));
  const plan = $derived(view.plan);
  const scouting = $derived(view.scouting);
  const all = ratings();
  const byAttr = new Map(all.map((r) => [r.attr, r]));
  const positionOf = Object.fromEntries(Object.entries(POSITION_KEYS).map(([label, key]) => [key, label]));
  let error = $state("");
  const options = focusOptions();
  const TRAINABLE = POSITIONS.filter((p) => (options[p] ?? []).length > 0);
  let newPos = $state<string>("QB");
  let newAttr = $state<string>(options.QB?.[0] ?? all[0].attr);
  const choices = $derived(options[newPos] ?? []);
  function pickPosition(pos: string) {
    newPos = pos;
    newAttr = options[pos]?.[0] ?? newAttr;
  }

  async function save(next: TrainingPlan) {
    error = "";
    try {
      parse<null>(session.league.setTraining(team, JSON.stringify(next)));
      await changed();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  const addFocus = () =>
    save({ ...plan, focus: [...plan.focus, { position: POSITION_KEYS[newPos], attr: newAttr }].slice(0, FOCUS_POINTS) });
  const removeFocus = (k: number) => save({ ...plan, focus: plan.focus.filter((_, i) => i !== k) });
  const setIntensity = (intensity: Intensity) => save({ ...plan, intensity });
  const setInstall = (install: Install | null) => save({ ...plan, install });

  const INTENSITY: [Intensity, string][] = [
    ["Light", "Less growth; fresher legs at kickoff; fewer practice injuries."],
    ["Normal", "The usual week."],
    ["Hard", "More growth; tired legs at kickoff; more practice injuries."],
  ];
  const TENDENCIES: [keyof Scouting["tendencies"], string][] = [
    ["pass", "Pass"],
    ["deep", "Deep shots"],
    ["outside", "Outside runs"],
    ["heavy", "Heavy personnel"],
    ["blitz", "Blitz"],
    ["man", "Man coverage"],
    ["two_high", "Two-high safeties"],
  ];
  const started = $derived(after(rev, () => parse<{ label: string } | null>(session.league.pendingWeek())));
  const factor = (i: Install) => scouting?.installs.find(([x]) => x === i)?.[1];
</script>

<div class="training">
  <div class="board">
    <h1 class="chalk">This week's practice</h1>
    {#if error}<p class="error">{error}</p>{/if}
    {#if started}
      <p class="chalk note">{started.label}'s practice is done: changes here apply from next week.</p>
    {:else}
      <p class="chalk note">This plan runs every week until you change it: practice happens before each game, on the Week tab.</p>
    {/if}
    <div class="grid">
      <section>
        <h2 class="chalk">Focus ({plan.focus.length}/{FOCUS_POINTS})</h2>
        <p class="chalk note">
          Each point grows one rating for every player in a position group. The choices are the ratings that make up
          that position's OVR, most important first. Stack points for more (with diminishing returns).
        </p>
        <ul>
          {#each plan.focus as f, k (k)}
            <li class="chalk">
              {positionOf[f.position] ?? f.position} · {byAttr.get(f.attr)?.name ?? f.attr}
              <button onclick={() => removeFocus(k)} aria-label="Remove">✕</button>
            </li>
          {/each}
        </ul>
        {#if plan.focus.length < FOCUS_POINTS}
          <div class="add">
            <select value={newPos} onchange={(e) => pickPosition(e.currentTarget.value)} aria-label="Position">
              {#each TRAINABLE as p (p)}<option value={p}>{p}</option>{/each}
            </select>
            <select bind:value={newAttr} aria-label="Rating">
              {#each choices as a (a)}<option value={a}>{byAttr.get(a)?.name ?? a}</option>{/each}
            </select>
            <button class="primary" onclick={addFocus}>Add</button>
          </div>
          <p class="chalk note">{byAttr.get(newAttr)?.about}</p>
        {/if}

        <h2 class="chalk">Intensity</h2>
        {#each INTENSITY as [i, about] (i)}
          <label class="radio chalk">
            <input type="radio" name="intensity" checked={plan.intensity === i} onchange={() => setIntensity(i)} />
            <b>{i}</b> — {about}
          </label>
        {/each}
      </section>

      <section>
        <h2 class="chalk">Install</h2>
        <p class="chalk note">Prepare for this opponent: a boost to the listed ratings in Sunday's game, bigger against what they do a lot of.</p>
        <label class="radio chalk">
          <input type="radio" name="install" checked={plan.install === null} onchange={() => setInstall(null)} /> None
        </label>
        {#each installs() as i (i.install)}
          {@const f = factor(i.install)}
          <label class="radio chalk">
            <input type="radio" name="install" checked={plan.install === i.install} onchange={() => setInstall(i.install)} />
            <b>{i.label}</b>
            {#if f !== undefined}<span class="factor" class:good={f > 1.05} class:bad={f < 0.95}>×{f.toFixed(2)}</span>{/if}
            <small>({i.attrs.join(", ")})</small>
          </label>
        {/each}

        {#if scouting}
          {@const opp = session.teams[scouting.team]}
          <h2 class="chalk">Scouting: {opp.name}</h2>
          {#each TENDENCIES as [k, label] (k)}
            <div class="tend chalk">
              <span>{label}</span>
              <span class="bar"><i style:width="{Math.round(scouting.tendencies[k] * 100)}%"></i></span>
              <span class="num">{Math.round(scouting.tendencies[k] * 100)}%</span>
            </div>
          {/each}
          <h3 class="chalk">Players to watch</h3>
          {#each scouting.threats as [id, ovr] (id)}
            <div class="chalk threat">{session.names[String(id)]?.[2] ?? ""} {session.name(id)} <span>{ovr}</span></div>
          {/each}
        {:else}
          <p class="chalk note">No opponent this week.</p>
        {/if}
      </section>
    </div>
  </div>
</div>

<style>
  .training {
    padding: 1rem;
    min-height: 100%;
    background: #2b2018;
  }
  h1 {
    margin: 0 0 0.6rem;
    font-size: 1.7rem;
  }
  h2 {
    margin: 1rem 0 0.3rem;
    font-size: 1.25rem;
  }
  h3 {
    margin: 0.8rem 0 0.2rem;
  }
  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 2rem;
  }
  ul {
    list-style: none;
    padding: 0;
    margin: 0.3rem 0;
  }
  li {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 0.2rem 0;
    border-bottom: 1px dashed rgba(241, 244, 238, 0.25);
  }
  .add {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
  }
  .add select:nth-child(2) {
    flex: 1;
    min-width: 10rem;
  }
  .note {
    font-size: 0.82rem;
    opacity: 0.8;
    margin: 0.2rem 0 0.4rem;
  }
  .radio {
    display: block;
    padding: 0.2rem 0;
    font-size: 0.9rem;
  }
  .radio small {
    opacity: 0.7;
  }
  .factor {
    margin-left: 0.3rem;
  }
  .factor.good {
    color: #9be89b;
  }
  .factor.bad {
    color: #ff9a8a;
  }
  .tend {
    display: grid;
    grid-template-columns: 9rem 1fr 3rem;
    gap: 0.5rem;
    align-items: center;
    font-size: 0.85rem;
  }
  .bar {
    height: 0.4rem;
    border: 1px solid rgba(241, 244, 238, 0.5);
  }
  .bar i {
    display: block;
    height: 100%;
    background: rgba(241, 244, 238, 0.8);
  }
  .num {
    text-align: right;
  }
  .threat {
    display: flex;
    justify-content: space-between;
    max-width: 18rem;
    font-size: 0.9rem;
  }
  .error {
    color: #ff8a7a;
  }
  @media (max-width: 760px) {
    .grid {
      grid-template-columns: 1fr;
    }
  }
</style>
