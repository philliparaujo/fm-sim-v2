// What a man has done today, in the breath after he does some more of it:
// "That's five catches for Moreno." Michaels keeps the running count that
// a broadcast puts in a corner of the screen: catches and yards, yards on
// the ground, sacks, tackles for loss, passes knocked down. Never carries
// or attempts, which nobody is waiting for.

import { isTry } from "./book.ts";
import { jobOf } from "./color.ts";
import type { Man } from "./desk.ts";
import type { Moment } from "./moment.ts";
import { count, ordinal, round, some, upper } from "./words.ts";

/** `worth` 0–1 is how likely it ought to be said. */
export type Tag = { key: string; text: string; worth: number };

/** A round number he has just gone past: every 50 of them. */
const passed = (was: number, now: number, each: number): number => (Math.floor(now / each) > Math.floor(was / each) ? Math.floor(now / each) * each : 0);

/** The best there is to say about the play just over, or null. */
export function tagOf(m: Moment): Tag | null {
  const r = m.result;
  const rec = m.rec;
  if (!r || !rec || m.kick || !m.after || (r.kind !== "Run" && r.kind !== "Pass")) return null;
  if (isTry(rec)) return null;
  // Nobody's counting, with a championship to be won.
  if (m.desk.title && m.period >= 4 && m.clock <= 150) return null;
  const t = m.talk;
  const tags: Tag[] = [];
  const add = (p: Man, kind: string, worth: number, options: (string | false)[]) => {
    const text = t.say(`tag-${kind}`, options);
    if (text) tags.push({ key: `tag:${p.id}:${kind}`, text, worth });
  };
  const v = (p: Man, k: string) => round(m.stat(p.id, k));
  const was = (p: Man, k: string) => round(m.statWas(p.id, k));
  const today = m.period >= 3 ? "on the day" : "already";

  const who = m.man(r.carrier);
  if (who && rec.team === m.o && !rec.turnover && r.yards >= 3) {
    if (r.kind === "Pass" && v(who, "receptions") > was(who, "receptions")) {
      const [n, yds, tds] = [v(who, "receptions"), v(who, "receiving_yards"), v(who, "receiving_tds")];
      const mark = passed(was(who, "receiving_yards"), yds, 50);
      if (n >= 3 || yds >= 40)
        add(who, "catches", mark ? 0.75 : n >= 5 ? 0.5 : 0.35, [
          `That's ${some(n, "catch", "catches")} for ${who.last}, ${yds} yards.`,
          `${upper(some(n, "catch", "catches"))} now for ${who.last}.`,
          `${who.last} is up to ${yds} yards ${today}.`,
          mark > 0 && `And that puts ${who.last} over ${mark} yards receiving.`,
          tds > 0 && `${who.last} has ${yds} yards and ${tds === 1 ? "a touchdown" : some(tds, "touchdown")}.`,
        ]);
    }
    if (r.kind === "Run" && v(who, "rush_yards") >= 30 && who.group !== "QB") {
      const [yds, tds] = [v(who, "rush_yards"), v(who, "rush_tds")];
      const mark = passed(was(who, "rush_yards"), yds, 50);
      add(who, "rushing", mark ? 0.8 : r.yards >= 7 ? 0.5 : 0.25, [
        `${who.last} has ${yds} yards on the ground.`,
        `That's ${yds} yards rushing ${today} for ${who.last}.`,
        mark > 0 && `And ${who.last} is over ${mark} yards rushing.`,
        tds > 0 && `${yds} yards and ${tds === 1 ? "a touchdown" : some(tds, "touchdown")} for ${who.last}.`,
      ]);
    }
  }
  const qb = m.man(5);
  if (qb?.group === "QB" && r.kind === "Pass" && r.yards > 0) {
    const yds = v(qb, "pass_yards");
    const mark = passed(was(qb, "pass_yards"), yds, 50);
    const tds = v(qb, "pass_tds");
    if (mark >= 100) add(qb, "passing", 0.6, [`${qb.last} is over ${mark} yards passing.`, `That's ${yds} yards through the air now for ${qb.last}.`, tds > 0 && `${qb.last} has ${yds} yards and ${tds === 1 ? "a touchdown" : some(tds, "touchdown")}.`]);
  }

  // Where he is on the day, now and then, after a throw.
  if (qb?.group === "QB" && !rec.turnover && r.kind === "Pass" && m.passer?.id === qb.id && m.has("Throw")) {
    const [done, tried] = [v(qb, "completions"), v(qb, "pass_attempts")];
    const run = m.book.rhythm(m.o);
    if (tried >= 9) add(qb, "line", run >= 5 ? 0.75 : tried % 5 === 0 ? 0.5 : 0.22, [`${qb.last} is ${done} of ${tried}.`, `That makes ${qb.last} ${done} for ${tried}.`, `${done} of ${tried} now for ${qb.last}, ${v(qb, "pass_yards")} yards.`, run >= 5 && `That's ${count(run)} completions in a row for ${qb.last}.`, run <= -3 && `${upper(count(-run))} straight misses for ${qb.last}.`]);
  }

  // ---- The defense ----
  const sacker = m.man(m.last("Sack")?.by);
  if (r.outcome === "Sack" && sacker) {
    const n = v(sacker, "sacks");
    const year = m.desk.underway && !m.desk.playoffs ? round(m.season(sacker.id, "sacks")) : 0;
    add(sacker, "sacks", 0.9, [n >= 2 && `That's ${count(n)} sacks today for ${sacker.last}.`, n >= 2 && `The ${ordinal(n)} sack of the day for ${sacker.last}.`, year >= 3 && year > n && `That gives ${sacker.last} ${count(year)} sacks on the season.`, n === 1 && year <= 2 && `That's the first sack today for ${sacker.last}.`]);
  }
  // And whose man it was.
  const beat = m.events.filter((e) => e.type === "BeatBlock" && e.rusher === m.last("Sack")?.by).at(-1);
  const on = m.man(beat?.blocker);
  if (r.outcome === "Sack" && on?.group === "OL" && v(on, "sacks_allowed") >= 2) add(on, "allowed", 0.92, [`And that's ${count(v(on, "sacks_allowed"))} sacks ${on.last} has allowed.`, `${on.last} has been beaten for ${count(v(on, "sacks_allowed"))} sacks today.`]);
  const tackler = m.tackler;
  if (tackler && r.outcome !== "Sack" && m.teamOf(m.last("Tackle")?.tackler) === m.d) {
    const [tfl, all] = [v(tackler, "tackles_for_loss"), v(tackler, "tackles")];
    const year = m.desk.underway && !m.desk.playoffs ? round(m.season(tackler.id, "tackles_for_loss")) : 0;
    if (tfl > was(tackler, "tackles_for_loss")) add(tackler, "loss", 0.75, [year >= 6 && `${tackler.last} has ${year} tackles for loss this season.`, tfl >= 2 && `That's ${count(tfl)} tackles for loss for ${tackler.last}.`, tfl === 1 && `A tackle for loss for ${tackler.last}.`, tfl === 1 && `${tackler.last}, the ${jobOf(tackler)}, with the tackle for loss.`]);
    else if (all >= 7) add(tackler, "tackles", 0.5, [`${tackler.last} is all over the field. That's ${count(all)} tackles.`, `That's ${count(all)} tackles now for ${tackler.last}.`, m.names.known(tackler) && `${tackler.last} again. ${upper(count(all))} stops ${today}.`]);
  }
  const broke = m.man(m.last("Breakup")?.player ?? m.last("PunchOut")?.player ?? m.last("Batted")?.player);
  if (broke && r.outcome === "Incomplete") {
    const n = v(broke, "passes_defended");
    const year = m.desk.underway && !m.desk.playoffs ? round(m.season(broke.id, "passes_defended")) : 0;
    add(broke, "breakups", n >= 2 ? 0.85 : 0.45, [year >= 6 && `That's ${year} passes ${broke.last} has broken up this season.`, n >= 2 && `That's ${count(n)} passes ${broke.last} has broken up.`, n >= 2 && `The ${ordinal(n)} ball ${broke.last} has knocked down ${today === "already" ? "already" : "today"}.`, n === 1 && `${broke.last} with the breakup.`]);
  }
  const hurry = m.man(r.pressure);
  if (hurry && r.outcome === "Incomplete") {
    const n = v(hurry, "pressures");
    if (n >= 3) add(hurry, "pressures", 0.6, [`That's ${count(n)} times now ${hurry.last} has gotten to the quarterback.`, `${hurry.last} forced that. His ${ordinal(n)} pressure ${today === "already" ? "already" : "today"}.`]);
  }
  return tags.sort((a, z) => z.worth - a.worth)[0] ?? null;
}
