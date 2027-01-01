// The season's snaps for the analytics tab: `League.snaps()` decoded into
// records, and what a set of them adds up to (`tally`). One snap is one play
// from scrimmage; kneels, spikes, kicks and penalties aren't in it. Games
// played before snaps were kept have none.
import type { League } from "../wasm/fm_sim";
import { drawPlay, playbookInfo } from "../wasm/fm_sim";
import { parse, passerRating } from "./league";

export type PassInfo = { name: string; family: string; depth: number };
export type RunInfo = { name: string; family: string; gap: "A" | "B" | "C" | "D" };
type Playbook = { passes: PassInfo[]; runs: RunInfo[]; formations: string[]; /** Each formation's: "11" is one back, one tight end. */ personnel: string[]; coverages: string[]; man: boolean[]; packages: string[]; fields: string[] };

let book: Playbook | null = null;
export function playbook(): Playbook {
  book ??= parse<Playbook>(playbookInfo());
  return book;
}

/** `sim::analytics::Snap`, with who played whom. Flags are 0 or 1. */
export type Snap = {
  week: number;
  offense: number;
  defense: number;
  playoff: number;
  pass: number;
  concept: number;
  right: number;
  formation: number;
  coverage: number;
  package: number;
  down: number;
  distance: number;
  yard: number;
  yards: number;
  /** Runs: yards before contact. Throws: how far downfield the ball was aimed. */
  before: number;
  /** Runs: yards after contact. Completions: after the catch. */
  after: number;
  throw: number;
  /** Yards right of the ball a throw was aimed. */
  lateral: number;
  complete: number;
  sack: number;
  interception: number;
  fumble_lost: number;
  touchdown: number;
  scramble: number;
  throwaway: number;
  pressured: number;
  success: number;
  thrown: number;
  passer: number;
  player: number;
  /** How many the defense sent (0: a game from before that was kept, for passes or for runs). */
  rushers: number;
  /** Dropbacks: the best of them was double-teamed. */
  doubled: number;
  /** Throws: a good ball the receiver dropped. */
  dropped: number;
  /** Throws: who was covering the receiver (0: nobody, or from before it was kept). */
  cover: number;
  /** Throws: yards from the receiver to the nearest defender as the ball got there (0: from before it was kept). */
  separation: number;
};

/** Every snap of the season so far, in the order played. */
export function readSnaps(league: League): Snap[] {
  const keys = ["week", "offense", "defense", "playoff", ...playbook().fields];
  const flat = league.snaps();
  const out: Snap[] = [];
  for (let at = 0; at + keys.length <= flat.length; at += keys.length) {
    const s: Record<string, number> = {};
    for (let k = 0; k < keys.length; k++) s[keys[k]] = flat[at + k];
    out.push(s as Snap);
  }
  return out;
}

/** A concept's key: its kind and place in the playbook. */
export const conceptKey = (s: { pass: number; concept: number }) => `${s.pass ? "p" : "r"}${s.concept}`;
export function conceptInfo(key: string): (PassInfo | RunInfo) & { pass: boolean; concept: number } {
  const pass = key[0] === "p";
  const concept = Number(key.slice(1));
  return { ...(pass ? playbook().passes : playbook().runs)[concept], pass, concept };
}

export const median = (list: number[]): number | null => {
  if (!list.length) return null;
  const s = [...list].sort((a, b) => a - b);
  const m = s.length >> 1;
  return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2;
};

/** Whether the defense was in man coverage. */
export const inMan = (s: Snap): boolean => playbook().man[s.coverage];
/** A dropback the passer ran with himself (he can also scramble, then throw). */
export const scrambled = (s: Snap): boolean => !!s.scramble && !s.thrown && !s.throwaway && !s.sack;
/** Five or more rushed the passer. */
export const blitzed = (s: Snap): boolean => s.rushers >= 5;
/** A called run the quarterback carried: designed, a keep or a sneak. */
export const quarterbackRun = (s: Snap): boolean => !s.pass && s.player === s.passer;

/** A play's type: a pass's family; a run's by who carries it, or where it goes. */
export function playType(s: Snap): string {
  if (s.pass) return playbook().passes[s.concept].family;
  const { family, gap } = playbook().runs[s.concept];
  if (family === "Jet" || family === "QB run" || family === "Read option") return family;
  return gap === "A" || gap === "B" ? "Inside run" : "Outside run";
}

/** The offense's backs and tight ends, as they're called: "11" is one back and one tight end, so three receivers. */
export const personnel = (s: Snap): string => playbook().personnel[s.formation];
export const personnelName = (p: string): string => {
  const [backs, ends] = [Number(p[0]), Number(p[1])];
  return `${backs} RB, ${ends} TE, ${5 - backs - ends} WR`;
};
/** Two backs, or two tight ends or more (`calling::is_heavy`). */
export const isHeavy = (p: string): boolean => Number(p[0]) + Number(p[1]) >= 3;
export const heavy = (s: Snap): boolean => isHeavy(personnel(s));
/** The defense has three linebackers and no nickel back: a 4-3, a 5-2 or the goal line. */
export const inBase = (s: Snap): boolean => ["4-3 Base", "5-2", "5-3 Goal Line"].includes(playbook().packages[s.package]);

/** How far past the line a throw was aimed: [name, from, to], in yards. */
export const DEPTHS: [string, number, number][] = [
  ["Deep (20+)", 20, 999],
  ["Medium (10\u201319)", 10, 20],
  ["Short (0\u20139)", 0, 10],
  ["Behind the line", -999, 0],
];
export const depthOf = (s: Snap): number => DEPTHS.findIndex(([, lo, hi]) => s.before >= lo && s.before < hi);

/** What a set of snaps adds up to. `null` where there's nothing to divide by. */
export type Tally = ReturnType<typeof tally>;
export function tally(list: Snap[]) {
  const sum = (of: Snap[], get: (s: Snap) => number) => of.reduce((a, s) => a + get(s), 0);
  const per = (x: number, n: number) => (n ? x / n : null);
  const pct = (x: number, n: number) => (n ? (100 * x) / n : null);
  const count = (of: Snap[], keep: (s: Snap) => unknown) => of.reduce((a, s) => a + (keep(s) ? 1 : 0), 0);
  const passes = list.filter((s) => s.pass);
  const runs = list.filter((s) => !s.pass);
  const throws = passes.filter((s) => s.thrown);
  const attempts = passes.filter((s) => s.thrown || s.throwaway);
  const caught = passes.filter((s) => s.complete);
  const ran = passes.filter(scrambled);
  const counted = passes.filter((s) => s.rushers > 0);
  const blitzes = passes.filter(blitzed);
  const man = attempts.filter(inMan);
  const zone = attempts.filter((s) => !inMan(s));
  /** Throws recorded with who was near them. */
  const tracked = throws.filter((s) => s.separation > 0);
  const catchable = count(tracked, (s) => s.complete || s.dropped);
  const aimed = (k: number) => throws.filter((s) => depthOf(s) === k);
  const gain = (of: Snap[]) => per(sum(of, (s) => s.yards), of.length);
  const type = (name: string) => runs.filter((s) => playType(s) === name);
  const carry = (of: Snap[]) => per(sum(of, (s) => s.yards), of.length);
  const games = new Set(list.map((s) => s.week * 1000 + s.offense)).size;
  return {
    plays: list.length,
    dropbacks: passes.length,
    attempts: attempts.length,
    completions: caught.length,
    runs: runs.length,
    yards: sum(list, (s) => s.yards),
    average: per(sum(list, (s) => s.yards), list.length),
    median: median(list.map((s) => s.yards)),
    success: pct(count(list, (s) => s.success), list.length),
    explosive: pct(count(list, explosive), list.length),
    touchdown: pct(count(list, (s) => s.touchdown), list.length),
    turnover: pct(count(list, (s) => s.interception || s.fumble_lost), list.length),
    // Passing.
    completion: pct(caught.length, attempts.length),
    perAttempt: per(sum(attempts, (s) => s.yards), attempts.length),
    perDropback: per(sum(passes, (s) => s.yards), passes.length),
    time: per(sum(throws, (s) => s.throw), throws.length),
    depth: per(sum(throws, (s) => s.before), throws.length),
    airYards: per(sum(caught, (s) => s.yards - s.after), caught.length),
    afterCatch: per(sum(caught, (s) => s.after), caught.length),
    sack: pct(count(passes, (s) => s.sack), passes.length),
    pressure: pct(count(passes, (s) => s.pressured), passes.length),
    interception: pct(count(attempts, (s) => s.interception), attempts.length),
    passTouchdown: pct(count(attempts, (s) => s.touchdown && s.complete), attempts.length),
    rating: attempts.length
      ? passerRating(attempts.length, caught.length, sum(caught, (s) => s.yards), count(caught, (s) => s.touchdown), count(attempts, (s) => s.interception))
      : null,
    separation: per(sum(tracked, (s) => s.separation), tracked.length),
    drop: pct(count(tracked, (s) => s.dropped), catchable),
    perDeep: gain(aimed(0)),
    perMedium: gain(aimed(1)),
    perShort: gain(aimed(2)),
    perBehind: gain(aimed(3)),
    deepShare: pct(aimed(0).length, throws.length),
    shortShare: pct(aimed(2).length + aimed(3).length, throws.length),
    perHeavyPass: gain(passes.filter(heavy)),
    perLightPass: gain(passes.filter((s) => !heavy(s))),
    perBasePass: gain(passes.filter(inBase)),
    perNickelPass: gain(passes.filter((s) => !inBase(s))),
    heavy: pct(count(list, heavy), list.length),
    base: pct(count(list, inBase), list.length),
    passes: pct(passes.length, list.length),
    passSuccess: pct(count(passes, (s) => s.success), passes.length),
    passExplosive: pct(count(passes, explosive), passes.length),
    throwaway: pct(count(passes, (s) => s.throwaway), passes.length),
    scramble: pct(ran.length, passes.length),
    perScramble: carry(ran),
    blitz: pct(blitzes.length, counted.length),
    perBlitz: carry(blitzes),
    doubled: pct(count(counted, (s) => s.doubled), counted.length),
    man: pct(count(list, inMan), list.length),
    completionMan: pct(count(man, (s) => s.complete), man.length),
    completionZone: pct(count(zone, (s) => s.complete), zone.length),
    // Rushing.
    perCarry: per(sum(runs, (s) => s.yards), runs.length),
    runMedian: median(runs.map((s) => s.yards)),
    beforeContact: per(sum(runs, (s) => s.before), runs.length),
    afterContact: per(sum(runs, (s) => s.after), runs.length),
    stuffed: pct(count(runs, (s) => s.yards < 0.5), runs.length),
    runSuccess: pct(count(runs, (s) => s.success), runs.length),
    runExplosive: pct(count(runs, explosive), runs.length),
    runTouchdown: pct(count(runs, (s) => s.touchdown), runs.length),
    runFumble: pct(count(runs, (s) => s.fumble_lost), runs.length),
    perHeavyRun: carry(runs.filter(heavy)),
    perLightRun: carry(runs.filter((s) => !heavy(s))),
    perBaseRun: carry(runs.filter(inBase)),
    perNickelRun: carry(runs.filter((s) => !inBase(s))),
    perInside: carry(type("Inside run")),
    perOutside: carry(type("Outside run")),
    perJet: carry(type("Jet")),
    quarterbackRuns: per(count(runs, quarterbackRun), games),
  };
}

/** The usual lines for a big play: 20 yards by air, 10 on the ground. */
export const explosive = (s: Snap): boolean => s.yards >= (s.pass ? 20 : 10);

export function groupBy<K>(list: Snap[], key: (s: Snap) => K): Map<K, Snap[]> {
  const out = new Map<K, Snap[]>();
  for (const s of list) {
    const k = key(s);
    const g = out.get(k);
    if (g) g.push(s);
    else out.set(k, [s]);
  }
  return out;
}

/** The value of `key` most of `list` has. */
export function commonest(list: Snap[], key: (s: Snap) => number): number {
  let best = 0;
  let most = -1;
  for (const [k, g] of groupBy(list, key)) {
    if (g.length > most) [best, most] = [k, g.length];
  }
  return best;
}

type Spot = [number, number];
/** `sim::analytics::Chalk`: spots are yards past the line, and right of the ball. */
export type Chalk = {
  formation: string;
  offense: [string, Spot][];
  defense: Spot[];
  routes: { kind: string; read: number | null; points: Spot[] }[];
  run: Spot[];
  fake: boolean;
  blocks: [Spot, Spot][];
  pulls: Spot[][];
  roll: [Spot, Spot] | null;
};

export function chalk(pass: boolean, concept: number, formation: number): Chalk {
  return parse<Chalk>(drawPlay(pass, concept, formation));
}
