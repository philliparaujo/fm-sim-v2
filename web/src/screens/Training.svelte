<script lang="ts">
  // The week's practice, in the film room (headings in chalk, the rest in
  // plain type): three focus points (a rating for a position group, from
  // the ratings its OVR uses; repeats stack), the intensity, the game plan
  // and the scouting report. The focus is the staff's by default ("Staff
  // picks", which replans each week where it adds most to the starters);
  // picking your own turns that off, and your plan then stays until it's
  // changed. Intensity only shows with injuries or fatigue on: it trades
  // growth for those, so without them the week is always Normal
  // (`Run::start_week`).
  // The game plan says what it adds (this game), what it costs (the third
  // focus point's growth, for good) and whether the staff would (why, in
  // its tooltip: `training::game_plan_advised`), and can be left to them.
  // Scouting shows the unusual tendencies (`UNUSUAL`) against the league's
  // average; the rest, and every install, fold out.
  // The playbook: the team's play-calling sliders (the same ones CPU teams
  // are drawn with), used whenever the game calls plays for it.
  import Ovr from "../components/Ovr.svelte";
  import PlayerDetail from "../components/PlayerDetail.svelte";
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
    type Tendencies,
    type TrainingPlan,
    type TrainingView,
  } from "../lib/league";

  type Props = { session: Session; rev: number; changed: () => Promise<void>; onback: () => void };
  let { session, rev, changed, onback }: Props = $props();

  const team = $derived(session.human);
  const view = $derived(after(rev, () => parse<TrainingView>(session.league.training(team))));
  const plan = $derived(view.plan);
  /** Focus points a week (a game plan uses the last). */
  const POINTS = 3;
  const scouting = $derived(view.scouting);
  const all = ratings();
  const byAttr = new Map(all.map((r) => [r.attr, r]));
  const byAbbr = new Map(all.map((r) => [r.abbr, r.name]));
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
    save({ ...plan, auto: false, focus: [...plan.focus, { position: POSITION_KEYS[newPos], attr: newAttr }].slice(0, POINTS) });
  const removeFocus = (k: number) => save({ ...plan, auto: false, focus: plan.focus.filter((_, i) => i !== k) });
  const setAuto = (auto: boolean) => save({ ...plan, auto });
  const setIntensity = (intensity: Intensity) => save({ ...plan, intensity });

  // ---- Game plan ----
  type Choice = "off" | "on" | "staff";
  const CHOICES: [Choice, string][] = [
    ["off", "Off"],
    ["on", "On every week"],
    ["staff", "Staff decides"],
  ];
  const choice = $derived<Choice>(plan.staff_game_plan ? "staff" : plan.game_plan ? "on" : "off");
  const setChoice = (c: Choice) => save({ ...plan, game_plan: c === "on", staff_game_plan: c === "staff" });
  const install = $derived(scouting ? installs().find((i) => i.install === scouting.best) : undefined);
  const dropped = $derived(view.dropped);
  /** What makes each install pay. */
  const BECAUSE: Record<Install, string> = {
    RunOffense: "they play two deep safeties far more than most",
    PassOffense: "they blitz far more than most",
    RunDefense: "they run far more than most",
    PassDefense: "they throw far more than most",
    PassRush: "they throw far more than most",
  };
  /** Why the staff would or wouldn't. */
  const why = $derived(
    !scouting || !install
      ? ""
      : !scouting.advised
        ? "It's early, so growth pays for longer, and no install pays unusually well against them."
        : scouting.late
          ? "With this much of the season gone, growth has little time left to pay."
          : `Because ${BECAUSE[install.install]}.`,
  );
  const list = (xs: string[]) => (xs.length > 1 ? `${xs.slice(0, -1).join(", ")} and ${xs[xs.length - 1]}` : (xs[0] ?? ""));

  const INTENSITY: [Intensity, string][] = [
    ["Light", "Less growth; fresher legs at kickoff; fewer practice injuries."],
    ["Normal", "The usual week."],
    ["Hard", "More growth; tired legs at kickoff; more practice injuries."],
  ];
  /** [tendency, name, in words when it's high and when it's low, the installs that answer each]. */
  type Auto = "qb_run" | "qb_watch";
  const TENDENCIES: [Exclude<keyof Scouting["tendencies"], Auto>, string, [string, string], [Install[], Install[]]][] = [
    ["pass", "Pass", ["they throw a lot", "they run a lot"], [["PassRush", "PassDefense"], ["RunDefense"]]],
    ["deep", "Deep shots", ["they go deep often", "they rarely go deep"], [["PassDefense"], []]],
    ["outside", "Outside runs", ["they run wide", "they run inside"], [[], []]],
    ["heavy", "Heavy personnel", ["extra backs and tight ends", "spread out"], [[], []]],
    ["base", "Base personnel", ["they stay big with three linebackers", "they go small with a nickel back"], [[], []]],
    ["blitz", "Blitz", ["they blitz often", "they rarely blitz"], [["PassOffense"], []]],
    ["man", "Man coverage", ["mostly man", "mostly zone"], [[], []]],
    ["two_high", "Two deep safeties", ["often two deep, so running pays", "usually one deep"], [["RunOffense"], []]],
  ];
  /** Standard deviations from the league's average that make a tendency unusual. */
  const UNUSUAL = 1;
  const report = $derived(
    scouting
      ? TENDENCIES.map(([k, label, words, answers]) => {
          const x = scouting.tendencies[k];
          const league = session.teams.map((t) => t.tendencies[k]);
          const avg = league.reduce((s, v) => s + v, 0) / league.length;
          const sd = Math.sqrt(league.reduce((s, v) => s + (v - avg) ** 2, 0) / league.length);
          const side = sd > 0 && Math.abs(x - avg) >= UNUSUAL * sd ? (x > avg ? 0 : 1) : null;
          const answer = side === null ? [] : installs().filter((i) => answers[side].includes(i.install));
          return { k, label, x, avg, words: side === null ? "" : words[side], answer };
        })
      : [],
  );
  const pc = (x: number) => `${Math.round(x * 100)}%`;
  let detail = $state<number | null>(null);

  /** Playbook sliders: [key, name, low end, high end, what it does]. */
  type Slider = [keyof Tendencies | "aggression", string, string, string, string];
  const OFFENSE_SLIDERS: Slider[] = [
    ["pass", "Run / pass", "Run", "Pass", "The share of pass calls on ordinary downs."],
    ["deep", "Pass depth", "Short", "Deep", "How much the pass calls lean to deep concepts."],
    ["outside", "Run direction", "Inside", "Outside", "The share of runs aimed outside the tackles."],
    ["heavy", "Personnel", "Spread", "Heavy", "How often two backs or two tight ends come on."],
    ["qb_run", "QB runs", "Pocket", "Runner", "How often designed QB runs and read options are called. On auto it follows the starting QB: his speed and his urge to run."],
  ];
  const DEFENSE_SLIDERS: Slider[] = [
    ["base", "Personnel", "Nickel", "Base", "Three linebackers or a nickel back. The offense's personnel, the down and the distance still come first: this settles the looks that could go either way, two tight ends or two backs most of all. Base holds up better against the run, nickel against the pass."],
    ["blitz", "Pressure", "Rush four", "Blitz", "How often the defense brings pressure (Cover 0 and 1, the mug front)."],
    ["man", "Coverage", "Zone", "Man", "Man coverage rather than zone."],
    ["two_high", "Shell", "One high", "Two high", "Two deep safeties rather than one."],
    ["qb_watch", "QB contain and spy", "Ignore him", "Every snap", "How often the ends keep the QB in the pocket or a defender spies him, at the cost of some pass rush or coverage. On auto it follows the QB you face and what he runs for in the game."],
    ["aggression", "4th downs and 2-pointers", "Cautious", "Aggressive", "Going for it on 4th down and for two after touchdowns."],
  ];
  const mine = $derived(after(rev, () => session.teams[team]));
  const foe = $derived(scouting ? session.teams[scouting.team] : undefined);
  /** What a team on auto does against the league's average QB. */
  const watched = $derived(session.teams.reduce((s, t) => s + t.qb_watched, 0) / session.teams.length);
  const isAuto = (k: Slider[0]): k is Auto => k === "qb_run" || k === "qb_watch";
  /** A slider's setting; the QB ones follow the QBs until set. */
  const of = (t: (typeof session.teams)[number], k: Slider[0]): number =>
    k === "aggression" ? t.aggression : k === "qb_run" ? (t.tendencies.qb_run ?? t.qb_runner) : k === "qb_watch" ? (t.tendencies.qb_watch ?? (t.id === team ? foe?.qb_watched : undefined) ?? watched) : t.tendencies[k];
  const value = (k: Slider[0]) => of(mine, k);
  const average = (k: Slider[0]) =>
    session.teams.filter((t) => t.id !== team).reduce((sum, t) => sum + of(t, k), 0) / Math.max(1, session.teams.length - 1);
  async function setSlider(k: Slider[0], x: number | null) {
    error = "";
    const tendencies = { ...mine.tendencies };
    let aggression = mine.aggression;
    if (k === "aggression") aggression = x ?? aggression;
    else if (isAuto(k)) tendencies[k] = x;
    else tendencies[k] = x ?? tendencies[k];
    try {
      parse<null>(session.league.setPlaybook(team, JSON.stringify({ tendencies, aggression })));
      await changed();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /** What `harness gameplan` found. */
  const MEASURED = 
    "Over 576 simulated team-seasons each way, game-planning every week (50.9% wins) and letting the staff decide (50.6%) did about as well. Never doing it won 48.5%, though those starters finished 0.1 OVR better.";
  const st = $derived(after(rev, () => session.state));
  const intensityMatters = $derived(st.injuries || st.fatigue);
  const started = $derived(after(rev, () => parse<{ label: string } | null>(session.league.pendingWeek())));
  const bonus = (i: string) => scouting?.installs.find(([x]) => x === i)?.[1] ?? 0;
  const pts = (x: number) => `+${(x * 100).toFixed(1)}`;
</script>

{#snippet tendency(r: (typeof report)[number])}
  <div class="tend" class:odd={r.words} title={r.answer.length ? `Answer: ${r.answer.map((i) => `${i.label} (${pts(bonus(i.install))})`).join(" or ")}` : undefined}>
    <span>{r.label}</span>
    <span class="bar" title="The tick is the league's average, {pc(r.avg)}"><i style:width={pc(r.x)}></i><u style:left={pc(r.avg)}></u></span>
    <span class="num">{pc(r.x)}</span>
    {#if r.words}<small>{r.words[0].toUpperCase() + r.words.slice(1)}</small>{/if}
  </div>
{/snippet}

<div class="training">
  <div class="board">
    <div class="top">
      <button onclick={onback}>← Back to the week</button>
      <h1 class="chalk">This week's practice</h1>
    </div>
    {#if error}<p class="error">{error}</p>{/if}
    {#if started}
      <p class="note">{started.label}'s practice is done: changes apply from next week.</p>
    {/if}
    <div class="grid">
      <section>
        <h2 class="chalk" title="Each point grows one rating for every player in a position group: the ratings that make up its OVR, most important first. Points stack, with diminishing returns.">
          Focus
        </h2>
        <label
          class="staff"
          title="The staff replans the focus every week: each point on the rating that adds most to your starters' OVR, weighted by how much each spot matters and how far the group trails the rest of the team. A rating drilled all season grows slower, so the plan moves around."
        >
          <input type="checkbox" checked={plan.auto ?? false} onchange={(e) => setAuto(e.currentTarget.checked)} />
          Staff picks each week
        </label>
        <ul>
          {#each plan.focus as f, k (k)}
            {@const lost = plan.game_plan && k >= view.points}
            <li>
              <span class:lost><b>{positionOf[f.position] ?? f.position}</b> {byAttr.get(f.attr)?.name ?? f.attr}</span>
              {#if lost}<small>lost to the game plan</small>{/if}
              <button onclick={() => removeFocus(k)} aria-label="Remove {byAttr.get(f.attr)?.name ?? f.attr}">✕</button>
            </li>
          {/each}
        </ul>
        {#if plan.focus.length < POINTS}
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
          <div class="seg" role="group" aria-label="Intensity">
            {#each INTENSITY as [i, about] (i)}
              <button class:active={plan.intensity === i} title={about} onclick={() => setIntensity(i)}>{i}</button>
            {/each}
          </div>
        {/if}

        <h2 class="chalk" title={MEASURED}>Game plan</h2>
        <div class="seg" role="group" aria-label="Game plan">
          {#each CHOICES as [c, label] (c)}
            <button class:active={choice === c} title={MEASURED} onclick={() => setChoice(c)}>{label}</button>
          {/each}
        </div>
        {#if scouting && install}
          <p class="verdict" class:yes={scouting.advised} title={why}><b>{scouting.advised ? "Recommended" : "Not recommended"}</b> this week</p>
          <dl>
            <dt>Adds</dt>
            <dd title="{list(install.attrs.map((a) => byAbbr.get(a) ?? a))}, for every player who uses them">
              <b>{install.label}</b> {pts(bonus(install.install))}, this game
            </dd>
            <dt>Costs</dt>
            <dd>
              {#if dropped}
                {positionOf[dropped[0]] ?? dropped[0]} {byAttr.get(dropped[1])?.name ?? dropped[1]} +{dropped[2].toFixed(1)}, for good
              {:else}
                Nothing: a focus point is free
              {/if}
            </dd>
          </dl>
        {:else}
          <p class="note">No game this week.</p>
        {/if}
      </section>

      <section>
        {#if scouting}
          {@const opp = session.teams[scouting.team]}
          <h2 class="chalk">Scouting: {opp.name}</h2>
          {#each report.filter((r) => r.words) as r (r.k)}
            {@render tendency(r)}
          {:else}
            <p class="note">Nothing unusual about how they play.</p>
          {/each}
          <h3 class="chalk">Players to watch</h3>
          {#each scouting.threats as [id, ovr] (id)}
            <button class="threat" onclick={() => (detail = id)}>
              <span><b>{session.names[String(id)]?.[2] ?? ""}</b> {session.name(id)}</span>
              <Ovr {ovr} pct={session.ovr(id)?.pct} size="0.85rem" />
            </button>
          {/each}
          <details>
            <summary>Full report</summary>
            {#each report.filter((r) => !r.words) as r (r.k)}{@render tendency(r)}{/each}
            <h3 class="chalk">Installs against them</h3>
            <table class="installs">
              <tbody>
                {#each [...installs()].sort((a, b) => bonus(b.install) - bonus(a.install)) as i (i.install)}
                  <tr class:best={i.install === scouting.best}>
                    <td title={i.attrs.map((a) => byAbbr.get(a) ?? a).join(", ")}>{i.label}</td>
                    <td class="num">{pts(bonus(i.install))}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </details>
        {:else}
          <h2 class="chalk">Scouting</h2>
          <p class="note">No opponent this week.</p>
        {/if}
      </section>

      <section>
        <h2 class="chalk" title="How your team calls plays whenever the game calls them for you (and the play coach mode suggests).">Playbook</h2>
        {#each [["Offense", OFFENSE_SLIDERS], ["Defense and game", DEFENSE_SLIDERS]] as [title, list] (title)}
          <h3 class="chalk">{title}</h3>
          {#each list as Slider[] as [k, name, lo, hi, about] (k)}
            {@const x = value(k)}
            <label class="slider" title="{name}: {about}">
              <span class="name">
                {name}
                {#if isAuto(k)}
                  {#if mine.tendencies[k] === null}
                    <small>auto</small>
                  {:else}
                    <button class="auto" title="Follow the quarterback again" onclick={(e) => (e.preventDefault(), setSlider(k, null))}>Back to auto</button>
                  {/if}
                {/if}
              </span>
              <small class="lo">{lo}</small>
              <span class="track">
                <input
                  type="range"
                  min={k === "aggression" || isAuto(k) ? 0 : 5}
                  max={k === "aggression" || isAuto(k) ? 100 : 95}
                  step="5"
                  value={Math.round(x * 100)}
                  onchange={(e) => setSlider(k, Number(e.currentTarget.value) / 100)}
                  aria-label={name}
                />
                <i class="avg" style:left="{average(k) * 100}%" title="League average"></i>
              </span>
              <small class="hi">{hi}</small>
              <span class="num">{Math.round(x * 100)}%</span>
            </label>
          {/each}
        {/each}
      </section>
    </div>
  </div>
</div>

{#if detail !== null && scouting}
  {@const opp = session.teams[scouting.team]}
  <PlayerDetail
    {session}
    id={detail}
    colors={opp.colors}
    pattern={opp.pattern}
    teamName={opp.name}
    list={scouting.threats.map(([id]) => id)}
    onnav={(id) => (detail = id)}
    onclose={() => (detail = null)}
  />
{/if}

<style>
  .training {
    padding: 1rem;
    min-height: 100%;
    background: #2b2018;
  }
  .top {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem 1rem;
    margin-bottom: 0.4rem;
  }
  .lost {
    text-decoration: line-through;
    opacity: 0.6;
  }
  li small {
    margin-left: auto;
    color: var(--gold);
  }
  h1 {
    margin: 0;
    font-size: var(--t-2xl);
  }
  h2 {
    margin: 0.8rem 0 0.3rem;
    font-size: var(--t-xl);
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
    font-size: var(--t-sm);
  }
  .slider .name {
    grid-column: 1 / -1;
    font-size: var(--t-sm);
    opacity: 0.9;
  }
  .slider .name small {
    opacity: 0.75;
  }
  .slider .auto {
    padding: 0 0.4rem;
    font-size: var(--t-sm);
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
    flex-wrap: wrap;
    gap: 0.3rem;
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
    gap: 0.6rem;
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
    font-size: var(--t-sm);
    margin-bottom: 0.3rem;
  }
  .note {
    font-size: var(--t-sm);
    opacity: 0.8;
    margin: 0.2rem 0 0.4rem;
  }
  details {
    margin-top: 0.6rem;
    font-size: var(--t-sm);
  }
  summary {
    cursor: pointer;
  }
  .verdict {
    margin: 0.5rem 0;
    padding: 0.4rem 0.6rem;
    font-size: var(--t-sm);
    border-left: 3px solid rgba(241, 244, 238, 0.4);
    background: rgba(0, 0, 0, 0.2);
  }
  .verdict.yes {
    border-color: var(--gold);
  }
  .verdict.yes b {
    color: var(--gold);
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 0.3rem 0.7rem;
    margin: 0;
    font-size: var(--t-sm);
  }
  dt {
    opacity: 0.8;
  }
  dd {
    margin: 0;
  }
  .installs {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--t-sm);
  }
  .installs td {
    padding: 0.1rem 0.4rem 0.1rem 0;
  }
  .installs tr.best {
    color: var(--gold);
  }
  .tend {
    display: grid;
    grid-template-columns: 8.5rem 1fr 2.8rem;
    gap: 0.1rem 0.6rem;
    align-items: center;
    padding: 0.2rem 0;
    font-size: var(--t-sm);
  }
  .tend small {
    grid-column: 1 / -1;
    color: var(--gold);
  }
  .bar {
    position: relative;
    height: 0.5rem;
    background: rgba(241, 244, 238, 0.15);
  }
  .bar i {
    display: block;
    height: 100%;
    background: rgba(241, 244, 238, 0.6);
  }
  .odd .bar i {
    background: var(--gold);
  }
  .bar u {
    position: absolute;
    top: -0.2rem;
    width: 2px;
    height: 0.9rem;
    background: #fff;
  }
  .num {
    text-align: right;
  }
  .board .threat {
    display: flex;
    justify-content: space-between;
    align-items: center;
    width: 100%;
    padding: 0.2rem 0.3rem;
    text-align: left;
    border: none;
    border-bottom: 1px solid rgba(241, 244, 238, 0.15);
    border-radius: 0;
  }
  .board .threat:hover {
    background: rgba(241, 244, 238, 0.1);
  }
  .error {
    color: #ff8a7a;
  }
</style>
