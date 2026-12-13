// Prints the WASM build's state hash for (seed, ticks). CI compares this with
// `cargo run -p harness -- hash <seed> <ticks>` to prove the browser and native
// builds simulate identically. Requires `npm run wasm` first.

import { readFile } from "node:fs/promises";
import { Sim, initSync } from "../src/wasm/fm_sim.js";

const [seed = "42", ticks = "18000"] = process.argv.slice(2);
const bytes = await readFile(new URL("../src/wasm/fm_sim_bg.wasm", import.meta.url));
initSync({ module: bytes });

const sim = new Sim(BigInt(seed));
sim.step(Number(ticks));
console.log(sim.stateHash());
