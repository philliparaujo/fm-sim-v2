<script lang="ts">
  // The week's practice, in the film room: three focus points (a rating
  // for a position group, from the ratings its OVR uses; repeats stack),
  // the intensity, and the game plan: a focus point traded for the install
  // that pays most against the next opponent (the scouting report prices
  // each one). The focus is the staff's by default ("Staff picks", which
  // replans each week where it adds most to the starters); picking your
  // own turns that off, and your plan then stays until it's changed. Intensity only shows
  // with injuries or fatigue on: it trades growth for those, so without
  // them the week is always Normal (`Run::start_week`). The board keeps
  // its words short; the longer explanations are on hover.
  // The playbook: the team's play-calling sliders (the same ones CPU teams
  // are drawn with), used whenever the game calls plays for it.
  import {
    after,
    focusOptions,
    POSITIONS,
    POSITION_KEYS,
    installs,
    parse,
    ratings,
    type Intensity,
    type Scouting,
    type Session,
    type Tendencies,
    type TrainingPlan,
    type TrainingView,
  } from "../lib/league";

  type Props = { session: Session; rev: number; changed: () => Promise<void> };
  let { session, rev, changed }: Props = $props();

  const team = $derived(session.human);
  const view = $derived(after(rev, () => parse<TrainingView>(session.league.training(team))));
  const plan = $derived(view.plan);
  const points = $derived(view.points);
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
    save({ ...plan, auto: false, focus: [...plan.focus, { position: POSITION_KEYS[newPos], attr: newAttr }].slice(0, points) });
  const removeFocus = (k: number) => save({ ...plan, auto: false, focus: plan.focus.filter((_, i) => i !== k) });
  const setAuto = (auto: boolean) => save({ ...plan, auto });
  const setIntensity = (intensity: Intensity) => save({ ...plan, intensity });
  // A game plan takes a focus point: the last one goes.
  const setGamePlan = (game_plan: boolean) =>
    save({ ...plan, game_plan, focus: game_plan ? plan.focus.slice(0, points - 1) : plan.focus });

  const INTENSITY: [Intensity, string][] = [
    ["Light", "Less growth; fresher legs at kickoff; fewer practice injuries."],
    ["Normal", "The usual week."],
    ["Hard", "More growth; tired legs at kickoff; more practice injuries."],
  ];
  const TENDENCIES: [Exclude<keyof Scouting["tendencies"], "qb_run">, string][] = [
    ["pass", "Pass"],
    ["deep", "Deep shots"],
    ["outside", "Outside runs"],
    ["heavy", "Heavy personnel"],
    ["blitz", "Blitz"],
    ["man", "Man coverage"],
    ["two_high", "Two-high safeties"],
  ];
  /** Playbook sliders: [key, name, low end, high end, what it does]. */
  type Slider = [keyof Tendencies | "aggression", string, string, string, string];
  const OFFENSE_SLIDERS: Slider[] = [
    ["pass", "Run / pass", "Run", "Pass", "The share of pass calls on ordinary downs."],
    ["deep", "Pass depth", "Short", "Deep", "How much the pass calls lean to deep concepts."],
    ["outside", "Run direction", "Inside", "Outside", "The share of runs aimed outside the tackles."],
    ["heavy", "Personnel", "Spread", "Heavy", "How often two backs or two tight ends come on."],
    ["qb_run", "QB runs", "Pocket", "Runner", "How often designed QB runs and read options are called. Until it's moved it follows the starting QB: his speed and his urge to run."],
  ];
  const DEFENSE_SLIDERS: Slider[] = [
    ["blitz", "Pressure", "Rush four", "Blitz", "How often the defense brings pressure (Cover 0 and 1, the mug front)."],
    ["man", "Coverage", "Zone", "Man", "Man coverage rather than zone."],
    ["two_high", "Shell", "One high", "Two high", "Two deep safeties rather than one."],
    ["aggression", "4th downs and 2-pointers", "Cautious", "Aggressive", "Going for it on 4th down and for two after touchdowns."],
  ];
  const mine = $derived(after(rev, () => session.teams[team]));
  /** A slider's setting; QB runs follow the starting QB until set. */
  const of = (t: (typeof session.teams)[number], k: Slider[0]): number =>
    k === "aggression" ? t.aggression : k === "qb_run" ? (t.tendencies.qb_run ?? t.qb_runner) : t.tendencies[k];
  const value = (k: Slider[0]) => of(mine, k);
  const average = (k: Slider[0]) =>
    session.teams.filter((t) => t.id !== team).reduce((sum, t) => sum + of(t, k), 0) / Math.max(1, session.teams.length - 1);
  async function setSlider(k: Slider[0], x: number | null) {
    error = "";
    const tendencies = { ...mine.tendencies };
    let aggression = mine.aggression;
    if (k === "aggression") aggression = x ?? aggression;
    else if (k === "qb_run") tendencies.qb_run = x;
    else tendencies[k] = x ?? tendencies[k];
    try {
      parse<null>(session.league.setPlaybook(team, JSON.stringify({ tendencies, aggression })));
      await changed();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  const st = $derived(after(rev, () => session.state));
  const intensityMatters = $derived(st.injuries || st.fatigue);
  const started = $derived(after(rev, () => parse<{ label: string } | null>(session.league.pendingWeek())));
  const bonus = (i: string) => scouting?.installs.find(([x]) => x === i)?.[1] ?? 0;
  const pts = (x: number) => `+${(x * 100).toFixed(1)}`;
</script>

<div class="training">
  <div class="board">
    <h1 class="chalk">This week's practice</h1>
    {#if error}<p class="error">{error}</p>{/if}
    {#if started}
      <p class="chalk note">{started.label}'s practice is done: changes apply from next week.</p>
    {:else if plan.auto}
      <p class="chalk note">The staff picks the focus each week: wherever it adds most to your starters.</p>
    {:else}
      <p class="chalk note">Runs every week until you change it.</p>
    {/if}
    <div class="grid">
      <section>
        <h2 class="chalk" title="Each point grows one rating for every player in a position group: the ratings that make up its OVR, most important first. Points stack, with diminishing returns.">
          Focus ({plan.focus.length}/{points})
        </h2>
        <label
          class="chalk staff"
          title="The staff replans the focus every week: each point on the rating that adds most to your starters' OVR, weighted by how much each spot matters and how far the group trails the rest of the team. A rating drilled all season grows slower, so the plan moves around."
        >
          <input type="checkbox" checked={plan.auto ?? false} onchange={(e) => setAuto(e.currentTarget.checked)} />
          Staff picks
        </label>
        <ul>
          {#each plan.focus as f, k (k)}
            <li class="chalk">
              {positionOf[f.position] ?? f.position} · {byAttr.get(f.attr)?.name ?? f.attr}
              <button onclick={() => removeFocus(k)} aria-label="Remove">✕</button>
            </li>
          {/each}
        </ul>
        {#if plan.focus.length < points}
          <div class="add">
            <select value={newPos} onchange={(e) => pickPosition(e.currentTarget.value)} aria-label="Position">
              {#each TRAINABLE as p (p)}<option value={p}>{p}</option>{/each}
            </select>
            <select bind:value={newAttr} aria-label="Rating">
              {#each choices as a (a)}<option value={a}>{byAttr.get(a)?.name ?? a}</option>{/each}
            </select>
            <button class="primary" onclick={addFocus}>Add</button>
          </div>
        {/if}

        {#if intensityMatters}
          <h2 class="chalk">Intensity</h2>
          <div class="seg">
            {#each INTENSITY as [i, about] (i)}
              <label class="chalk" title={about} class:on={plan.intensity === i}>
                <input type="radio" name="intensity" checked={plan.intensity === i} onchange={() => setIntensity(i)} />
                {i}
              </label>
            {/each}
          </div>
          <p class="chalk note">{INTENSITY.find(([i]) => i === plan.intensity)?.[1]}</p>
        {/if}
      </section>

      <section>
        <h2
          class="chalk"
          title="Trade a focus point for the install that pays most against this opponent: its bonus goes on those ratings for every player, for this game only. Growth lasts the season; a game plan lasts a Sunday."
        >
          Game plan
        </h2>
        <label class="radio chalk">
          <input type="radio" name="gameplan" checked={!plan.game_plan} onchange={() => setGamePlan(false)} />
          <b>None</b> — {points} focus points
        </label>
        <label class="radio chalk">
          <input type="radio" name="gameplan" checked={plan.game_plan} onchange={() => setGamePlan(true)} />
          <b>Game plan</b> — {points - 1} focus points + {#if scouting}{installs().find((i) => i.install === scouting.best)?.label}{:else}the best install{/if}
        </label>
        {#if scouting}
          <table class="installs chalk">
            <tbody>
              {#each installs() as i (i.install)}
                <tr class:best={i.install === scouting.best}>
                  <td>{i.label}{i.install === scouting.best ? " ★" : ""}</td>
                  <td class="num">{pts(bonus(i.install))}</td>
                  <td><small>{i.attrs.join(", ")}</small></td>
                </tr>
              {/each}
            </tbody>
          </table>
          <p class="chalk note">Rating bonus vs {session.teams[scouting.team]?.abbr}. ★ is installed.</p>
        {/if}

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

      <section>
        <h2 class="chalk" title="How your team calls plays whenever the game calls them for you (and the play coach mode suggests).">Playbook</h2>
        <p class="chalk note">Gold tick: league average.</p>
        {#each [["Offense", OFFENSE_SLIDERS], ["Defense and game", DEFENSE_SLIDERS]] as [title, list] (title)}
          <h3 class="chalk">{title}</h3>
          {#each list as Slider[] as [k, name, lo, hi, about] (k)}
            {@const x = value(k)}
            <label class="slider chalk" title="{name}: {about}">
              <span class="name">{name}</span>
              <small class="lo">{lo}</small>
              <span class="track">
                <input
                  type="range"
                  min={k === "aggression" || k === "qb_run" ? 0 : 5}
                  max={k === "aggression" || k === "qb_run" ? 100 : 95}
                  step="5"
                  value={Math.round(x * 100)}
                  onchange={(e) => setSlider(k, Number(e.currentTarget.value) / 100)}
                  aria-label={name}
                />
                <i class="avg" style:left="{average(k) * 100}%"></i>
              </span>
              <small class="hi">{hi}</small>
              <span class="num">{Math.round(x * 100)}%</span>
            </label>
            {#if k === "qb_run"}
              <p class="chalk note auto">
                {#if mine.tendencies.qb_run === null}
                  Following your QB ({Math.round(mine.qb_runner * 100)}%).
                {:else}
                  Your QB: {Math.round(mine.qb_runner * 100)}%. <button class="link" onclick={() => setSlider("qb_run", null)}>Follow him</button>
                {/if}
              </p>
            {/if}
          {/each}
        {/each}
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
    margin: 0.8rem 0 0.3rem;
    font-size: 1.25rem;
  }
  h3 {
    margin: 0.5rem 0 0.15rem;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(21rem, 100%), 1fr));
    gap: 2rem;
  }
  .slider {
    display: grid;
    grid-template-columns: 4.2rem 1fr 4.2rem 2.4rem;
    gap: 0 0.4rem;
    align-items: center;
    margin: 0.15rem 0;
    font-size: 0.85rem;
  }
  .slider .name {
    grid-column: 1 / -1;
    font-size: 0.82rem;
    opacity: 0.9;
  }
  .slider .lo {
    text-align: right;
    opacity: 0.75;
  }
  .slider .hi {
    opacity: 0.75;
  }
  .slider .track {
    position: relative;
  }
  .slider input {
    width: 100%;
  }
  .slider .avg {
    position: absolute;
    top: -0.1rem;
    width: 2px;
    height: 0.5rem;
    background: var(--gold);
    pointer-events: none;
  }
  .seg {
    display: flex;
    gap: 0.3rem;
  }
  .seg label {
    padding: 0.15rem 0.6rem;
    border: 1px solid rgba(241, 244, 238, 0.4);
    border-radius: 4px;
    cursor: pointer;
  }
  .seg label.on {
    border-color: var(--gold);
    color: var(--gold);
  }
  .seg input {
    display: none;
  }
  h2[title] {
    cursor: help;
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
  .staff {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    font-size: 0.85rem;
    margin-bottom: 0.3rem;
  }
  .note {
    font-size: 0.82rem;
    opacity: 0.8;
    margin: 0.2rem 0 0.4rem;
  }
  .note.auto {
    margin-top: -0.2rem;
  }
  .note .link {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
  }
  .radio {
    display: block;
    padding: 0.2rem 0;
    font-size: 0.9rem;
  }
  .installs {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.85rem;
  }
  .installs td {
    padding: 0.1rem 0.4rem 0.1rem 0;
  }
  .installs small {
    opacity: 0.7;
  }
  .installs tr.best {
    color: var(--gold);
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
</style>
