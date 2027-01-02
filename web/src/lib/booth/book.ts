// The booth's scorebook: the game so far, as the commentators remember it.
// Drives, scoring runs, play-calling, what each player has done today, and
// what he did that somebody in the booth would bring up again (a drop, a
// pick, getting beaten deep). It reads the play-by-play log and the box
// score, which cover the plays a key-moments watcher never saw, and the
// events of the ones that were shown.

import type { Injury, PlayerLine, PlayRecord, TeamStats } from "../league";

export type Box = { score: [number, number]; stats: [TeamStats, TeamStats]; players: [PlayerLine[], PlayerLine[]]; injuries: Injury[] };
export type Downs = { down: number; distance: number; yard: number };
export type Rec = PlayRecord & { downs: Downs | null; converted: boolean; seconds: number; return_yards: number };

export type Ending = "touchdown" | "field goal" | "miss" | "punt" | "interception" | "fumble" | "downs" | "safety" | "clock";
export type Drive = {
  team: number;
  /** Yards from their own goal line where it began, and where the last play of it was snapped. */
  from: number;
  plays: number;
  yards: number;
  runs: number;
  passes: number;
  runYards: number;
  passYards: number;
  firsts: number;
  period: number;
  end: Ending | null;
};

/** What sticks in the memory about a player. */
export type NoteKind = "touchdown" | "drop" | "fumble" | "picked" | "pick" | "sack" | "beaten" | "big" | "miss" | "kick";
export type Note = { id: number; kind: NoteKind; play: number; period: number; yards?: number };

const scrimmage = (r: Rec) => r.kind === "Pass" || r.kind === "Run";
export const isTry = (r: Rec) => r.situation === "Try" || r.situation === "2-point try";
const KICKOFFS = ["Kickoff", "Onside Kick"];
/** The player ids in a play's text, in order. */
export const idsIn = (text: string): number[] => [...text.matchAll(/\{(\d+)\}/g)].map((m) => Number(m[1]));

/** The game in possessions. */
export function drives(log: Rec[]): Drive[] {
  const all: Drive[] = [];
  let open: Drive | null = null;
  let last: Rec | null = null;
  const close = (end: Ending) => {
    if (open) open.end = end;
    open = null;
  };
  for (const r of log) {
    const half = (p: number) => (p <= 2 ? 1 : p <= 4 ? 2 : p);
    if (last && open && half(last.period) !== half(r.period)) close("clock");
    if (open && (KICKOFFS.includes(r.play) || (r.downs && r.team !== (open as Drive).team))) close("downs");
    last = r;
    // A punt or a field goal has no downs of its own.
    if (open && (r.play === "Punt" || r.play === "Field Goal")) {
      close(r.play === "Punt" ? "punt" : r.score[r.team] > r.before[r.team] ? "field goal" : "miss");
      continue;
    }
    if (isTry(r) || KICKOFFS.includes(r.play) || !r.downs) continue;
    if (!open) {
      open = { team: r.team, from: r.downs.yard, plays: 0, yards: 0, runs: 0, passes: 0, runYards: 0, passYards: 0, firsts: 0, period: r.period, end: null };
      all.push(open);
    }
    const d = open as Drive;
    if (scrimmage(r)) {
      d.plays++;
      d.yards += r.yards;
      if (r.kind === "Run") {
        d.runs++;
        d.runYards += r.yards;
      } else {
        d.passes++;
        d.passYards += r.yards;
      }
      if (r.converted) d.firsts++;
    }
    if (r.outcome === "Touchdown" && !r.turnover) close("touchdown");
    else if (r.outcome === "Interception") close("interception");
    else if (r.outcome === "Safety") close("safety");
    else if (r.turnover) close("fumble");
  }
  return all;
}

/** Points in a row by the side that scored last: [side, points]. */
export function unanswered(log: Rec[]): [number, number] | null {
  let side = -1;
  let points = 0;
  for (const r of log) {
    for (const t of [0, 1]) {
      const n = r.score[t] - r.before[t];
      if (n <= 0) continue;
      if (t !== side) points = 0;
      side = t;
      points += n;
    }
  }
  return side < 0 ? null : [side, points];
}

/** Times the lead has changed hands, the last play that did it, and the most each side has led by. */
export function swings(log: Rec[]): { changes: number; flipped: number; most: [number, number] } {
  let leader = -1;
  let changes = 0;
  let flipped = -1;
  const most: [number, number] = [0, 0];
  for (const r of log) {
    const margin = r.score[0] - r.score[1];
    if (margin === 0) continue;
    const now = margin > 0 ? 0 : 1;
    if (leader >= 0 && now !== leader) {
      changes++;
      flipped = r.index;
    }
    leader = now;
    most[now] = Math.max(most[now], Math.abs(margin));
  }
  return { changes, flipped, most };
}

/** A play from scrimmage that was shown, as only watching it tells. */
export type Seen = { play: number; team: number; pass: boolean; complete: boolean; yards: number; pressured: boolean; blitz: boolean; man: boolean;
  half: 1 | 2;
  /** A pass's yards in the air and after the catch, and the seconds it was held. */
  air: number | null; yac: number | null; held: number | null;
  /** Who ran it, his yards before anybody touched him, and the tackles he got out of. */
  runner: number | null; clean: number | null; broken: number;
  /** Who threw it, where it went against where he wanted it ("on target", "high"), and how far past the line. */
  passer: number | null; placed: string | null; deep: number | null;
  /** The chance the throw had of being caught, 0–1 (`lab`). */
  odds: number | null };

export class Book {
  seen: Seen[] = [];
  /** Every play before the one on screen, then with it once it's over. */
  log: Rec[] = [];
  box: Box | null = null;
  private notes: Note[] = [];
  private noted = new Set<number>();

  /** Everything up to (not including) play `index`. */
  upTo(index: number, log: Rec[], box: Box) {
    this.log = log.filter((r) => r.index < index);
    this.box = box;
    for (const r of this.log) this.note(r);
  }

  /** The play on screen is over. */
  after(index: number, log: Rec[], box: Box) {
    this.log = log.filter((r) => r.index <= index);
    this.box = box;
  }

  /** Remembers what a play did, from its text. Call it for the play on screen once the booth has talked about it. */
  note(r: Rec) {
    if (this.noted.has(r.index)) return;
    this.noted.add(r.index);
    const ids = idsIn(r.text ?? "");
    const add = (id: number | undefined, kind: NoteKind) => id !== undefined && this.notes.push({ id, kind, play: r.index, period: r.period, yards: r.yards });
    if (isTry(r)) return;
    if (r.outcome === "Interception") add(ids[0], "pick");
    else if (r.outcome === "Sack") add(ids[1], "sack");
    else if (r.outcome === "FumbleLost" && !r.text.startsWith("Field")) add(ids[0], "fumble");
    else if (r.outcome === "Touchdown") add(ids[0], "touchdown");
    else if (r.text.startsWith("Pass dropped")) add(ids[0], "drop");
    else if (scrimmage(r) && r.yards >= 25) add(ids[0], "big");
  }

  /** Something the text doesn't say (who threw the pick, who was beaten). */
  remember(note: Note) {
    this.notes.push(note);
  }

  /** What he did before play `index`, latest last. */
  recall(id: number, kind: NoteKind, index = Infinity): Note[] {
    return this.notes.filter((n) => n.id === id && n.kind === kind && n.play < index);
  }

  line(id: number): PlayerLine | null {
    return this.box?.players.flat().find((l) => l.id === id) ?? null;
  }

  /** The drive going on (or just over). */
  drive(): Drive | null {
    return drives(this.log).at(-1) ?? null;
  }

  /** A team's last plays from scrimmage, latest first. */
  recent(team: number, n: number): Rec[] {
    return this.log.filter((r) => r.team === team && scrimmage(r) && r.downs).slice(-n).reverse();
  }

  /** Passes in a row a team has completed (positive) or missed (negative). */
  rhythm(team: number): number {
    let n = 0;
    for (const r of this.recent(team, 60)) {
      if (r.kind !== "Pass" || r.outcome === "Sack") continue;
      const good = r.outcome !== "Incomplete" && r.outcome !== "Interception";
      if (n === 0) n = good ? 1 : -1;
      else if (good === n > 0) n += good ? 1 : -1;
      else break;
    }
    return n;
  }
}
