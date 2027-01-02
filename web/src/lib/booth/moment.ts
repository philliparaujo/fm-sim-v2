// One play as the booth sees it: who's on the field by name, where the ball
// is in the words of a broadcast, and what each man has done today (before
// the play and after it). The play-by-play (`calls`), the analysis
// (`color`) and the set pieces (`segments`) all speak from one of these.

import type { PlayerLine } from "../league";
import type { FourthDownValues, PlayEvent, PlayInfo } from "../sim";
import type { Book, Box, Rec } from "./book.ts";
import type { Desk, Man, Side } from "./desk.ts";
import type { Names, Setting } from "./names.ts";
import { PhraseBook, round } from "./words.ts";

/** A play's result with what the screens don't use (`sim::events::PlayResult`). */
export type Detail = {
  kind: "Pass" | "Run" | "Kick" | "Kneel" | "Spike";
  outcome: string;
  yards: number;
  spot_x: number;
  ticks: number;
  time_to_throw: number | null;
  air_yards: number | null;
  yac: number | null;
  target: number | null;
  cover: number | null;
  separation: number | null;
  carrier: number | null;
  throwaway: boolean;
  defensive_td: boolean;
  pass_rushers: number;
  rush_wins: number;
  /** Defenders who were blocked on a run, and those of them who got off it. */
  run_blocked: number;
  run_sheds: number;
  pressure: number | null;
  scramble: boolean;
  contact_x: number | null;
  fumble: boolean;
  kick: { kind: string; outcome: string; distance: number; hang: number; return_yards: number; next_yard: number | null } | null;
};

const ENDZONE = 10;
const LENGTH = 120;

/** The result as the booth sees it: a lost ball was carried by whoever lost it, not whoever fell on it, and a quarterback who ran around and then threw it didn't scramble. */
export function resultOf(log: { events: PlayEvent[]; result: unknown }): Detail {
  const r = { ...(log.result as Detail) };
  if (r.kick) return r;
  const last = (type: string) => log.events.filter((e) => e.type === type).at(-1);
  if (r.outcome === "FumbleLost") r.carrier = (last("Fumble")?.carrier as number | undefined) ?? r.carrier;
  if (last("Throw")) r.scramble = false;
  return r;
}

export class Moment {
  readonly desk: Desk;
  readonly book: Book;
  readonly talk: PhraseBook;
  readonly names: Names;
  /** Where its lines are said, for the names in them. */
  readonly setting: Setting;
  readonly info: PlayInfo;
  /** The teams as the box score had them at the snap. */
  readonly before: Box;
  after: Box | null = null;
  events: PlayEvent[] = [];
  result: Detail | null = null;
  rec: Rec | null = null;
  /** On 4th down, what each choice was worth (none at the end of a game, when points aren't the point). */
  fourth: FourthDownValues | null = null;
  /** How big it is (`calls.heatOf`), known before it's shown. */
  heat = 0;
  /** It's shown by itself, as one of the best (`Booth.clip`). */
  alone = false;
  /** The team with the ball (on a kick, the kicking team), and the other. */
  readonly o: 0 | 1;
  readonly d: 0 | 1;

  constructor(desk: Desk, book: Book, talk: PhraseBook, info: PlayInfo, before: Box, names: Names) {
    this.names = names;
    this.setting = { play: info.index, here: new Set(), coming: new Set() };
    this.desk = desk;
    this.book = book;
    this.talk = talk;
    this.info = info;
    this.before = before;
    this.o = info.possession === 0 ? 0 : 1;
    this.d = this.o === 0 ? 1 : 0;
  }

  side(team: number): Side {
    return this.desk.sides[team === 0 ? 0 : 1];
  }
  get offense(): Side {
    return this.side(this.o);
  }
  get defense(): Side {
    return this.side(this.d);
  }
  /** Offense at home, on a field that is anybody's. */
  get homeBall(): boolean {
    return this.o === 0;
  }

  /** The man in an on-field slot. */
  man(slot: unknown): Man | null {
    if (slot === null || slot === undefined) return null;
    const p = this.info.players[Number(slot)];
    return p ? (this.desk.men.get(p.id) ?? null) : null;
  }
  /** Whoever threw it, or would have: the quarterback, but for a halfback pass. */
  get passer(): Man | null {
    return this.man(this.last("Throw")?.passer ?? 5);
  }
  /** A play that isn't what it looks like: a flea flicker, or a back who throws it. */
  get trick(): "flea" | "hb" | null {
    return /^Flea/.test(this.info.play) ? "flea" : /^HB Pass/.test(this.info.play) ? "hb" : null;
  }
  teamOf(slot: unknown): 0 | 1 {
    return this.info.players[Number(slot)]?.team === 0 ? 0 : 1;
  }
  /** What to call him (`Man.last`). */
  nm(m: Man | null): string {
    return m?.last ?? "he";
  }

  // ---- What he's done today ----
  was(id: number): PlayerLine | null {
    return this.before.players.flat().find((l) => l.id === id) ?? null;
  }
  /** He's been hurt in this game. */
  hurt(id: number): boolean {
    return (this.after ?? this.before).injuries.some((i) => i.id === id);
  }
  today(id: number): PlayerLine | null {
    return (this.after ?? this.before).players.flat().find((l) => l.id === id) ?? null;
  }
  stat(id: number, key: string): number {
    return this.today(id)?.[key] ?? 0;
  }
  statWas(id: number, key: string): number {
    return this.was(id)?.[key] ?? 0;
  }
  /** This play took his total in `key` past `mark`. */
  crossed(id: number, key: string, mark: number): boolean {
    return this.statWas(id, key) < mark && this.stat(id, key) >= mark;
  }
  /** His season in `key`, today included (the regular season: a playoff game isn't added). */
  season(id: number, key: string): number {
    return (this.desk.men.get(id)?.season?.[key] ?? 0) + (this.desk.playoffs ? 0 : this.stat(id, key));
  }
  seasonRank(id: number, key: string): number {
    return this.desk.rank(id, key, this.desk.playoffs ? 0 : this.stat(id, key));
  }

  // ---- The situation ----
  get kick(): string | null {
    return this.info.kick;
  }
  get downs(): { down: number; distance: number; goal: boolean; yard: number } | null {
    const m = /^([1-4])\w\w & (\w+) at (?:(OWN|OPP) (\d+)|the 50)/.exec(this.info.situation);
    if (!m) return null;
    const yard = m[3] === undefined ? 50 : m[3] === "OWN" ? Number(m[4]) : 100 - Number(m[4]);
    const goal = m[2] === "Goal";
    return { down: Number(m[1]), distance: goal ? 100 - yard : Number(m[2]), goal, yard };
  }
  /** Seconds left in the quarter at the snap. */
  get clock(): number {
    const [m, s] = this.info.clock.split(":").map(Number);
    return m * 60 + s;
  }
  get period(): number {
    return this.info.period;
  }
  /** The offense's lead at the snap. */
  get lead(): number {
    return this.info.score[this.o] - this.info.score[this.d];
  }
  /** Seconds left in the game (overtime counts as none). */
  get left(): number {
    return this.period > 4 ? this.clock : (4 - this.period) * 900 + this.clock;
  }
  /** The fourth quarter or overtime of a one-score game. */
  get late(): boolean {
    return this.period >= 4 && Math.abs(this.lead) <= 8;
  }
  get twoMinute(): boolean {
    return (this.period === 2 || this.period >= 4) && this.clock <= 120;
  }

  // ---- The field ----
  /** A yard line as it's said, `yard` from `team`'s own goal line. */
  spot(team: number, yard: number): string {
    const y = Math.max(1, Math.min(99, round(yard)));
    if (y === 50) return "midfield";
    return y < 50 ? `the ${this.side(team).city} ${y}` : `the ${this.side(1 - team).city} ${100 - y}`;
  }
  /** The same without the team, where it's plain. */
  line(yard: number): string {
    const y = Math.max(1, Math.min(99, round(yard)));
    return y === 50 ? "midfield" : `the ${y < 50 ? y : 100 - y}`;
  }
  /** Where the play ended, in yards from `team`'s own goal line. */
  endYard(team: number): number {
    const x = this.result?.spot_x ?? 0;
    return team === this.info.offense_slots ? x - ENDZONE : LENGTH - ENDZONE - x;
  }

  // ---- The score ----
  /** "14 to 7", the higher first. */
  scoreline(s: [number, number] = this.rec?.score ?? this.info.score): string {
    return `${Math.max(...s)} to ${Math.min(...s)}`;
  }
  /** "Tucson 14, Anaheim 7" or "tied at 14". */
  standing(s: [number, number] = this.rec?.score ?? this.info.score): string {
    if (s[0] === s[1]) return s[0] === 0 ? "no score" : `tied at ${s[0]}`;
    const k = s[0] > s[1] ? 0 : 1;
    return `${this.side(k).city} leads ${this.scoreline(s)}`;
  }

  has(type: string): boolean {
    return this.events.some((e) => e.type === type);
  }
  last(type: string): PlayEvent | undefined {
    return this.events.filter((e) => e.type === type).at(-1);
  }
  /** Tackles the ball carrier got out of. */
  get broken(): PlayEvent[] {
    const carrier = this.result?.carrier;
    return this.events.filter((e) => e.type === "Duel" && (e.result === "escaped" || e.result === "broke free") && (carrier === null || carrier === undefined || e.carrier === carrier));
  }
  /** Who made the tackle. */
  get tackler(): Man | null {
    return this.man(this.last("Tackle")?.tackler);
  }
}
