// Listens to the commentary booth call whole games, on a made-up clock (no
// browser; its voices start late and aren't quite on pace, as real ones
// are): plays a league to a given week, watches games the
// way the Watch screen does, and prints what's said and when.
// `node scripts/booth.mjs [seed] [weeks] [full | key] [games] [quiet]`
// `weeks` can be "title", for the championship game. With `top` for the
// mode it's the best plays of the week and the season. It fails if
// - a line has something broken in it or runs long,
// - Collinsworth says the same thing twice in one game,
// - a score is given that isn't the one on the board (which is also how a
//   play would be given away before it's shown), or
// - a play doesn't turn out as the booth was told it would.
// Then it says how much of the game they talked, and how often they gave
// the down and the spot. Requires `npm run wasm` first.

import { readFile } from "node:fs/promises";
import { initSync, League, snapshotFlags, snapshotLayout, tickHz } from "../src/wasm/fm_sim.js";
import { Booth } from "../src/lib/booth/booth.ts";
import { readDesk } from "../src/lib/booth/desk.ts";
import { callClip } from "../src/lib/booth/replays.ts";
import { PhraseBook, spokenFor } from "../src/lib/booth/words.ts";

const [seed = "1", weeks = "5", mode = "full", games = "1", quiet = ""] = process.argv.slice(2);
initSync({ module: await readFile(new URL("../src/wasm/fm_sim_bg.wasm", import.meta.url)) });
const HZ = tickHz();
const [HEADER, STRIDE] = snapshotLayout();
const [CARRIER] = snapshotFlags();
const BROKEN = /undefined|NaN|null|Infinity|\{|\}|\[object|  | ,|\.\.\.\.|,\.|\.,|[a-z]\.[A-Z]|\ba (8\d?|11|18)\b|\ban (?!8|11\b|18\b)\d|(?<![.\d])1 (yards|plays|runs|tackles|catches)\b|\bone (yards|plays|runs|tackles|catches|times|targets|touchdowns|snaps)\b|--|^[a-z]/;
const LONGEST = 10;
/** About how long a voice takes to start, s. */
const LAG = 0.3;
const DOWN = /\b([1-4](st|nd|rd|th)|first|second|third|fourth) (and|down)\b/i;
const SPOT = /\b(at|from|to|on|inside|across) (midfield|(the|their own) ([A-Z][\w. ]+ )?\d+)\b/;

/** Equal, whatever the order of the keys, and but for rounding. */
const same = (a, z) =>
  typeof a === "number" && typeof z === "number"
    ? Math.abs(a - z) < 1e-3
    : a && z && typeof a === "object"
      ? Object.keys(a).length === Object.keys(z).length && Object.keys(a).every((k) => same(a[k], z[k]))
      : a === z;

const rng = (a) => () => {
  a = (a + 0x6d2b79f5) | 0;
  let t = Math.imul(a ^ (a >>> 15), 1 | a);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};

/** The best plays, each by itself. */
function top() {
  const names = JSON.parse(league.names());
  const plays = JSON.parse(league.plays());
  const lists = { week: plays.filter((p) => p.latest), season: plays.slice(0, 10) };
  let broken = 0;
  for (const [of, list] of Object.entries(lists))
    for (const [k, saved] of list.entries()) {
      const clip = league.clip(saved.i);
      let now = null;
      let wall = 0;
      const voice = {
        say: (line, rate, done) => (now = { left: spokenFor(line.text) / rate, done }),
        cut: () => (now = null),
      };
      const booth = callClip(readDesk(league, saved.home, saved.away), names, saved, JSON.parse(clip.playInfo()), JSON.parse(clip.ahead()), voice, talk, { rank: k + 1, of });
      if (!quiet) console.log(`-- ${of} #${k + 1}: ${saved.reason}, ${saved.label}`);
      booth.online = (line) => {
        if (!line) return;
        if (!quiet) console.log(`${wall.toFixed(1).padStart(6)} ${line.who ? "   CC" : "AI"}  ${line.text}`);
        if (!BROKEN.test(line.text)) return;
        broken++;
        console.log(`!! broken: ${line.text}`);
      };
      let [stage, ticks, over] = [-1, 0, 0];
      while (!clip.isDone() || (booth.busy && over < 10)) {
        wall += 1 / HZ;
        if (now && (now.left -= 1 / HZ) <= 0) {
          const { done } = now;
          now = null;
          done();
        }
        booth.tick(1 / HZ);
        if (clip.isDone()) {
          over += 1 / HZ;
          continue;
        }
        clip.step(1);
        const s = clip.snapshot();
        ticks = s[6] === stage ? ticks + 1 : 0;
        stage = s[6];
        booth.step(stage, ticks);
        for (let i = 0; stage === 1 && i < s[4]; i++) {
          const at = HEADER + i * STRIDE;
          if (s[at + 4] & CARRIER) booth.running(i, i < 11 ? 110 - s[at] : s[at] - 10, i < 11 ? s[at] - s[8] : 110 - s[at] - 40, Math.hypot(s[at + 2], s[at + 3]));
        }
      }
      if (!quiet) console.log(`       (${over.toFixed(1)} s after the clip)`);
      clip.free();
    }
  process.exit(broken ? 1 : 0);
}

/** The league `n` weeks in, and how many it took if it ended first. */
function play(n) {
  const l = new League(BigInt(seed), 0);
  l.autoDraft();
  let i = 0;
  for (; i < n && JSON.parse(l.state()).stage !== "Done"; i++) l.simWeek();
  return [l, i];
}
const [league] = play(weeks === "title" ? play(99)[1] - 1 : Number(weeks));
const talk = new PhraseBook(rng(Number(seed)));
const noise = rng(Number(seed) + 7);
if (mode === "top") top();
league.startWeek();
const memory = { right: 2, wrong: 3 };
let bad = 0;
const complain = (what, text) => {
  bad++;
  console.log(`!! ${what}: ${text}`);
};
const all = { plays: 0, downs: 0, spots: 0, heard: 0 };
const slate = JSON.parse(league.pendingWeek()).games;
for (let g = 0; g < Math.min(Number(games), slate.length); g++) {
  const b = league.watchGame(g, mode, "");
  const desk = readDesk(league, slate[g][0], slate[g][1]);
  let wall = 0;
  let talking = [0, 0];
  let now = null;
  let score = [0, 0];
  const lines = [];
  const voice = {
    say: (line, rate, done) => (now = { line, left: LAG * (0.6 + 0.8 * noise()) + (spokenFor(line.text) / rate) * (0.9 + 0.2 * noise()), done }),
    lasts: (line, rate) => LAG + spokenFor(line.text) / rate,
    cut: () => {
      if (now) lines.at(-1).cut = true;
      now = null;
    },
  };
  const booth = new Booth(desk, voice, { key: mode === "key", talk, memory });
  let situation = "pregame";
  let play = -1;
  booth.online = (line) => line && lines.push({ ...line, at: wall, situation, play, score });
  const pass = (dt) => {
    wall += dt;
    if (now) {
      talking[now.line.who] += dt;
      now.left -= dt;
      if (now.left <= 0) {
        const { done } = now;
        now = null;
        done();
      }
    }
    booth.tick(dt);
  };
  // The pregame's cards, which hold for as long with the sound off.
  booth.welcome();
  for (let i = 0; i < 10.2 * HZ; i++) pass(1 / HZ);
  let stage = -1;
  let ticks = 0;
  let info = null;
  let told = null;
  while (!b.isOver()) {
    pass(1 / HZ);
    b.step(1);
    const s = b.snapshot();
    ticks = s[6] === stage && s[5] === play ? ticks + 1 : 0;
    stage = s[6];
    if (stage === 4) continue;
    if (s[5] !== play) {
      const ahead = JSON.parse(b.ahead());
      // Between key moments there's nothing on yet.
      if (!ahead.now) continue;
      play = s[5];
      info = JSON.parse(b.playInfo());
      situation = `Q${info.period} ${info.clock} ${info.situation}`;
      score = info.score;
      if (!same(ahead.now?.info, info) || (told && !same(told, info))) complain("not the play foretold", situation);
      told = ahead.next?.info;
      info.ahead = ahead.now;
      booth.play(ahead, JSON.parse(b.log()));
      all.plays++;
    }
    if (stage === 2 && ticks === 0) {
      score = info.ahead.record.score;
      const log = JSON.parse(b.playLog());
      if (!same(log.events, info.ahead.log.events) || !same(log.result, info.ahead.log.result)) complain("didn't turn out as foretold", situation);
    } else if (stage === 1 && s[6] === 1) {
      // A score counts from the moment it happens.
      if (info.ahead.log.events.some((e) => (e.type === "Touchdown" || e.type === "FieldGoal") && e.tick <= ticks)) score = info.ahead.record.score;
    }
    booth.step(stage, ticks);
    if (stage === 1) {
      for (let i = 0; i < s[4]; i++) {
        const at = HEADER + i * STRIDE;
        if (!(s[at + 4] & CARRIER)) continue;
        const own = i < 11;
        booth.running(i, own ? 110 - s[at] : s[at] - 10, own ? s[at] - s[8] : 110 - s[at] - 40, Math.hypot(s[at + 2], s[at + 3]));
      }
    }
  }
  const length = wall;
  const during = [...talking];
  situation = "final";
  // Key moments may leave out the last of the scoring.
  score = JSON.parse(b.log()).at(-1).score;
  booth.final(JSON.parse(b.log()), JSON.parse(b.boxScore()), info);
  do pass(1 / HZ);
  while (booth.busy);
  const seen = new Set();
  for (const l of lines) {
    const broken = BROKEN.exec(l.text);
    if (broken) complain(`broken (${broken[0]})`, l.text);
    if (spokenFor(l.text) > LONGEST) complain("too long", l.text);
    if (l.who === 1 && l.text.split(" ").length > 7 && seen.has(l.text)) complain("said twice", l.text);
    if (!l.cut) seen.add(l.text);
    for (const [, a, z] of l.text.matchAll(/\b(\d+) to (\d+)\b/g))
      if (!/won it, |these/.test(l.text) && (Math.max(...l.score) !== Number(a) || Math.min(...l.score) !== Number(z))) complain(`wrong score (it's ${l.score.join("-")} in ${l.situation})`, l.text);
  }
  if (!quiet) {
    let last = "";
    for (const l of lines) {
      if (l.situation !== last) console.log(`-- ${l.situation}`);
      last = l.situation;
      const t = `${Math.floor(l.at / 60)}:${String(Math.floor(l.at % 60)).padStart(2, "0")}`;
      console.log(`${t.padStart(6)} ${l.who ? "   CC" : "AI"}  ${l.text}${l.cut ? " [cut off]" : ""}`);
    }
  }
  const plays = (re) => new Set(lines.filter((l) => l.play >= 0 && re.test(l.text)).map((l) => l.play)).size;
  all.downs += plays(DOWN);
  all.spots += plays(SPOT);
  all.heard += new Set(lines.filter((l) => l.situation !== "final" && l.play >= 0).map((l) => l.play)).size;
  const pct = (x) => `${Math.round((100 * x) / length)}%`;
  console.log(`${desk.sides[1].name} at ${desk.sides[0].name}: ${(length / 60).toFixed(1)} min, talking ${pct(during[0] + during[1])} (${pct(during[0])} Michaels, ${pct(during[1])} Collinsworth), ${lines.length} lines, ${lines.filter((l) => l.cut).length} cut off (${lines.filter((l) => l.cut && !l.who).length} of them Michaels'), ${Math.round(wall - length)} s of sign-off`);
  b.free();
}
const share = (n) => `${Math.round((100 * n) / all.plays)}%`;
console.log(`${all.plays} plays: the down on ${share(all.downs)}, the spot on ${share(all.spots)}, nothing said on ${share(all.plays - all.heard)}`);
if (bad) {
  console.error(`${bad} bad lines`);
  process.exit(1);
}
