// Plays a whole league run through the WASM API, the way the screens do:
// the human team drafts (taking the suggestion), sets training, plays week
// by week (watching some games in each watch mode, one with coach mode
// on), saves and reloads mid-season, and finishes with a champion. A
// watched game without a coach must leave the run exactly as the headless
// sim does.
// `node scripts/league-run.mjs [seed]`. Then a 32-team league drafts from
// empty rosters and plays its
// season headless to the end of a 14-team playoff. Requires `npm run wasm` first.

import { readFile } from "node:fs/promises";
import { drawPlay, initSync, League, playbookInfo } from "../src/wasm/fm_sim.js";

const [seed = "1"] = process.argv.slice(2);
const bytes = await readFile(new URL("../src/wasm/fm_sim_bg.wasm", import.meta.url));
initSync({ module: bytes });

const fail = (msg) => {
  console.error(msg);
  process.exit(1);
};
const check = (json) => {
  const v = JSON.parse(json);
  if (v && v.error) fail(v.error);
  return v;
};

const start = performance.now();
let league = new League(BigInt(seed), 0);
while (check(league.state()).stage === "Draft") {
  league.draftUntilHuman();
  const state = check(league.state());
  if (state.stage !== "Draft") break;
  const { suggestion } = check(league.draft());
  check(league.draftPick(suggestion));
}
const roster = check(league.roster(0));
const wr = roster.filter((p) => p.group === "WR");
check(
  league.setTraining(
    0,
    JSON.stringify({
      focus: [{ position: "Wr", attr: "Rte" }, { position: "Wr", attr: "Rte" }, { position: "Ol", attr: "Pbk" }],
      intensity: "Hard",
      install: "PassOffense",
    }),
  ),
);
check(league.setDepth(0, "WR", JSON.stringify(wr.map((p) => p.id).reverse())));
{
  // Two returners: naming one twice moves him, and -1 is automatic again.
  const auto = check(league.depthChart(0)).returners;
  check(league.setReturner(0, 1, BigInt(auto[0])));
  check(league.setReturner(0, 0, BigInt(auto[0])));
  const named = check(league.depthChart(0));
  if (named.returners[0] !== auto[0] || named.namedReturners[1] !== null) throw new Error("the returners didn't swap");
  check(league.setReturner(0, 0, -1n));
}

/** Steps a watched game to its end, answering any decision as recommended. */
function watchToEnd(b) {
  let ticks = 0;
  while (!b.isOver()) {
    const d = JSON.parse(b.pendingDecision());
    if (d) {
      const a =
        d.type === "Timeout"
          ? { Timeout: d.recommended }
          : d.type === "FourthDown"
            ? { FourthDown: d.recommended }
            : d.type === "Try"
              ? { Try: d.recommended }
              : { Call: 0 };
      if (!b.answer(JSON.stringify(a))) fail("answer refused");
    }
    b.step(30);
    if ((ticks += 30) > 3_000_000) fail("the watched game never ended");
  }
}

const MODES = { 1: "full", 2: "key", 3: "highlights", 4: "key" };
let weeks = 0;
/** Games simmed ahead of their week must be the ones it records, and leave everything else alone. */
function simAhead() {
  const plain = League.load(league.save());
  const week = check(plain.simWeek());
  plain.free();
  const games = check(league.upcoming());
  const k = games.findIndex(([h, a]) => h !== 0 && a !== 0);
  if (k < 0) return check(league.simWeek());
  const ahead = check(league.simGame(k));
  const shown = check(league.pendingWeek()).shown;
  if (shown.length !== 1 || shown[0].game !== k || shown[0].score.join() !== ahead.score.join()) fail("a simmed game isn't shown");
  const done = check(league.finishWeek());
  if (JSON.stringify(done) !== JSON.stringify(week)) fail("simming a game ahead changed the week");
  if (!done.some((g) => g.home === ahead.home && g.score.join() === ahead.score.join())) fail("the week played another game");
}
while (check(league.state()).stage !== "Done") {
  const mode = MODES[weeks];
  if (mode && check(league.upcoming()).some(([h, a]) => h === 0 || a === 0)) {
    const headless = League.load(league.save());
    check(headless.simWeek());
    const b = league.watch(mode, mode === "key" ? JSON.stringify({ third_down: false }) : "");
    const coached = weeks === 4;
    if (coached) b.setCoach(true, false, JSON.stringify({ red_zone: true, two_point: true }));
    if (mode === "full") b.simPeriod();
    watchToEnd(b);
    if (check(b.reel()).length === 0) fail(`no highlights (${mode})`);
    check(league.finishWatched(b));
    b.free();
    if (!coached && league.save() !== headless.save()) fail(`watching (${mode}) changed the result`);
    headless.free();
  } else if (weeks === 5) {
    simAhead();
  } else {
    check(league.simWeek());
  }
  weeks += 1;
  if (weeks === 7) {
    const saved = league.save();
    league.free();
    league = League.load(saved);
  }
}
const state = check(league.state());
const teams = check(league.teams());
const awards = check(league.awards());
const mvp = check(league.player(awards.mvp));
const secs = (performance.now() - start) / 1000;
if (state.champion === null || state.champion === undefined) fail("no champion");

// Every game log adds up to the season's lines.
for (const post of [false, true]) {
  for (const l of check(league.seasonLines(post))) {
    const lines = check(league.gameLog(l.id)).filter((g) => (g.round !== null) === post && g.line).map((g) => g.line);
    const sum = (k) => lines.reduce((a, x) => a + (x[k] ?? 0), 0);
    if (["games", "pass_yards", "rush_yards", "tackles", "punts"].some((k) => Math.abs(sum(k) - (l[k] ?? 0)) > 0.5)) fail(`${l.id}'s game log doesn't add up to his season`);
  }
}

// The analytics tab's data: every game logs its snaps, and every concept can be drawn.
const book = check(playbookInfo());
const width = 4 + book.fields.length;
const snaps = league.snaps();
const perGame = snaps.length / width / check(league.scores()).length;
if (snaps.length % width || perGame < 90 || perGame > 170) fail(`${perGame.toFixed(1)} snaps logged a game`);
for (let k = 0; k < book.passes.length; k++) check(drawPlay(true, k, 0));
for (let k = 0; k < book.runs.length; k++) {
  if (!book.formations.some((_, f) => !JSON.parse(drawPlay(false, k, f)).error)) fail(`${book.runs[k].name} can't be drawn`);
}
// What happened names the players, by id, and credits a team.
for (const p of check(league.plays())) {
  const r = p.record;
  const names = check(league.names());
  for (const [, id] of r.text.matchAll(/\{(\d+)\}/g)) if (!names[id]) fail(`no player ${id} in "${r.text}"`);
  if (![p.home, p.away].includes(p.team)) fail(`"${r.summary}" is credited to a team that wasn't playing`);
}
// The week and stats pages' data.
const last = check(league.lastWeek());
if (last.round === null || state.projected.join() !== state.seeds.join()) fail("the last week or the seeds are off");
const units = check(league.unitScores());
for (const u of units) {
  const mean = u.scores.reduce((a, b) => a + b, 0) / u.scores.length;
  if (u.scores.length !== teams.length || Math.abs(mean - 50) > 0.01 || !u.ranks.includes(1)) fail(`${u.label} scores average ${mean}`);
}
const kicks = check(league.teamTotals()).map((t) => t.for);
if (kicks.some((t) => !t.return_tries) || !kicks.some((t) => t.return_fumbles)) fail("returns weren't counted");
console.log(
  `${weeks} weeks played; champion ${teams[state.champion].name}; MVP ${mvp.name} (${mvp.position}, OVR ${mvp.ovr}); ${secs.toFixed(1)} s`,
);

league.free();
const t0 = performance.now();
const big = League.create(BigInt(seed), 0, 32, 4, 6, 0, true);
big.autoDraft();
const drafted = ((performance.now() - t0) / 1000).toFixed(1);
while (check(big.state()).stage !== "Done") check(big.simWeek());
const end = check(big.state());
if (end.seeds.length !== 14 || end.roundLabels.length !== 4) fail(`a 32-team bracket of ${end.seeds.length} over ${end.roundLabels.length} rounds`);
console.log(`32 teams, 14 in the playoffs: champion ${check(big.teams())[end.champion].name}; draft ${drafted} s, all ${((performance.now() - t0) / 1000).toFixed(1)} s`);
