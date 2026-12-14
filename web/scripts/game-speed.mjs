// Times whole games in the WASM build (plan §3's ~50 ms per game target):
// `node scripts/game-speed.mjs [games] [seed]`. Requires `npm run wasm` first.

import { readFile } from "node:fs/promises";
import { initSync, simulateGame } from "../src/wasm/fm_sim.js";

const [games = "20", seed = "1"] = process.argv.slice(2);
const bytes = await readFile(new URL("../src/wasm/fm_sim_bg.wasm", import.meta.url));
initSync({ module: bytes });

let plays = 0;
const start = performance.now();
for (let i = 0; i < Number(games); i++) {
  const g = JSON.parse(simulateGame(BigInt(seed) + BigInt(i)));
  plays += g.box.plays;
}
const ms = (performance.now() - start) / Number(games);
console.log(`${games} games, ${(plays / Number(games)).toFixed(0)} plays each: ${ms.toFixed(1)} ms per game`);
