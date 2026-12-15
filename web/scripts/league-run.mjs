// Plays a whole league run through the WASM API, the way the screens will:
// the human team drafts (taking the suggestion), sets training, sims week
// by week, saves and reloads mid-season, and finishes with a champion.
// `node scripts/league-run.mjs [seed]`. Requires `npm run wasm` first.

import { readFile } from "node:fs/promises";
import { initSync, League } from "../src/wasm/fm_sim.js";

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

let weeks = 0;
while (check(league.state()).stage !== "Done") {
  check(league.simWeek());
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
console.log(
  `${weeks} weeks played; champion ${teams[state.champion].name}; MVP ${mvp.name} (${mvp.position}, OVR ${mvp.ovr}); ${secs.toFixed(1)} s`,
);
