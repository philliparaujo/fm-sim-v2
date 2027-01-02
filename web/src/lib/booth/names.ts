// What the booth calls a player. A broadcast uses a man's whole name when
// he first comes up, and his last name once everybody knows him, which for
// a quarterback is right away. Somebody who hasn't been heard of in some
// time may get his whole name back. His position comes with it only where
// it says something: a lineman's or a defender's, now and then, and not
// that the man who threw it is the quarterback.
//
// So the writers (`calls`, `color`, `threads`…) don't write a last name:
// `Man.last` is a mark that stands for him, and it's filled in when a line
// is settled on, by how often he has been named on the air. A call that
// has to land with the tackle gets the longest form there's time for.
// Names written out (`Man.name`) stay as they are, and count.

import type { Man } from "./desk.ts";

const OPEN = "\u0001";
const SHUT = "\u0002";
const MARK = /\u0001(\d+)\u0002/g;
export const markOf = (id: number): string => `${OPEN}${id}${SHUT}`;

/** His last name, his whole one, or that with his position. */
export type Form = 0 | 1 | 2;

const TITLE: Record<string, string> = { QB: "quarterback", RB: "running back", WR: "receiver", TE: "tight end", OT: "offensive tackle", OG: "guard", C: "center", OL: "lineman", DE: "defensive end", DT: "defensive tackle", DL: "defensive lineman", LB: "linebacker", CB: "cornerback", S: "safety", K: "kicker", P: "punter" };
export const titleOf = (m: Man): string => TITLE[m.position] ?? TITLE[m.group] ?? "player";
/** What they do goes without saying, in a call of the play. */
const OBVIOUS = ["QB", "RB", "WR", "TE", "K", "P"];
/** And in any talk at all. */
const PLAIN = ["QB", "K", "P"];

/** Unheard of for this many plays, he may be named in full again. */
const AWAY = 30;

type Heard = { /** Plays he's been named on. */ times: number; last: number };
/** Where a line goes: the play it's about, and who has come up on it already (named short from there). */
export type Setting = { play: number; here: Set<number>; /** About to be named, in lines that are settled but not said yet. */ coming: Set<number>; /** It's talk, and not the call of a play. */ talk?: boolean };

export class Names {
  private men: Map<number, Man>;
  private heard = new Map<number, Heard>();

  constructor(men: Map<number, Man>) {
    this.men = men;
  }

  /** His last name isn't enough by itself: somebody else who has it has come up, or neither of them has. */
  private shared(m: Man): boolean {
    for (const p of this.men.values()) if (p.id !== m.id && p.surname === m.surname && (this.heard.has(p.id) || !this.heard.has(m.id))) return true;
    return false;
  }

  private form(m: Man, at: Setting): Form {
    if (at.here.has(m.id)) return 0;
    const h = this.heard.get(m.id);
    const times = (h?.times ?? 0) + (at.coming.has(m.id) ? 1 : 0);
    // The same each time it's asked, but different from man to man and from one time to the next.
    const dice = ((m.id * 7 + times * 13) % 10) / 10;
    if (times === 0) return dice < 0.4 && !(at.talk ? PLAIN : OBVIOUS).includes(m.group) ? 2 : 1;
    if (m.group === "QB") return 0;
    if (times === 1) return dice < 0.4 ? 1 : 0;
    return h && !at.coming.has(m.id) && at.play - h.last >= AWAY && dice < 0.5 ? 1 : 0;
  }

  /** `text` with its marks filled in, each man no longer than `most`. It says nothing about what was said: see `note`. */
  fill(text: string, at: Setting, most: Form = 2): string {
    if (!text.includes(OPEN)) return text;
    const done = new Set<number>();
    return text
      .replace(MARK, (_, digits: string, k: number) => {
        const m = this.men.get(Number(digits));
        if (!m) return "he";
        const form = done.has(m.id) || this.within(text, m) ? 0 : (Math.min(most, this.form(m, at)) as Form);
        done.add(m.id);
        const name = form > 0 || this.shared(m) ? m.name : m.surname;
        if (form < 2) return name;
        const title = titleOf(m);
        const starts = k === 0 || /(^|[^.][.!?]["']?\s+)$/.test(text.slice(0, k));
        // "Their receiver, receiver Moreno": once will do.
        if (text.slice(Math.max(0, k - 40), k + digits.length + 40).toLowerCase().includes(TITLE[m.position] ?? "-")) return name;
        return `${starts ? title.charAt(0).toUpperCase() + title.slice(1) : title} ${name}`;
      })
      .replace(/s's\b/g, "s'");
  }
  /** He's written out in the line itself. */
  private within(text: string, m: Man): boolean {
    return text.includes(m.name);
  }

  /** Everybody a (filled-in) line names. */
  private in(text: string): Man[] {
    const found: Man[] = [];
    for (const m of this.men.values()) if (text.includes(m.surname) && new RegExp(`\\b${m.surname.replace(/[^\w ]/g, "\\$&")}\\b`).test(text) && (text.includes(m.name) || !this.shared(m))) found.push(m);
    return found;
  }

  /** The last one named in some (filled-in) lines, who "he" is after them. */
  latest(texts: string[]): Man | null {
    for (const text of [...texts].reverse()) {
      const men = this.in(text).map((m) => ({ m, at: text.lastIndexOf(m.surname) }));
      if (men.length) return men.sort((a, z) => z.at - a.at)[0].m;
    }
    return null;
  }
  /** Where in a line somebody is first named, or Infinity. */
  first(text: string): number {
    return Math.min(Infinity, ...this.in(text).map((m) => Math.min(...[text.indexOf(m.surname), text.indexOf(m.name)].filter((k) => k >= 0))));
  }
  /** He's been on the air in this game. */
  known(m: Man): boolean {
    return this.heard.has(m.id);
  }
  /** One of these (filled-in) lines names him. */
  on(m: Man, texts: Iterable<string>): boolean {
    for (const text of texts) if (this.in(text).includes(m)) return true;
    return false;
  }
  /** The players a (filled-in) line names, by id. */
  ids(text: string): number[] {
    return this.in(text).map((m) => m.id);
  }
  /** A line with a blank for everybody in it, to tell whether it's the same one again. */
  shape(text: string): string {
    let out = this.plain(text);
    for (const m of this.in(text)) out = out.replaceAll(m.name, "~").replaceAll(m.surname, "~");
    return out;
  }
  /** By his last name, unless somebody else has it. */
  short(m: Man): string {
    return this.shared(m) ? m.name : m.surname;
  }

  /** They've come up in this setting. */
  note(text: string, at: Setting) {
    for (const m of this.in(text)) at.here.add(m.id);
  }
  /** About to be said, before whatever is written next. */
  expect(texts: string[], at: Setting) {
    for (const text of texts) for (const m of this.in(text)) at.coming.add(m.id);
  }

  /** It's on the air. */
  said(text: string, play: number) {
    for (const m of this.in(text)) {
      const h = this.heard.get(m.id);
      this.heard.set(m.id, { times: (h?.times ?? 0) + (h?.last === play ? 0 : 1), last: play });
    }
  }

  /** The line with everybody's last name alone, to tell whether it's been said before. */
  plain(text: string): string {
    let out = text;
    for (const m of this.in(text)) out = out.replace(new RegExp(`${titleOf(m)} (?=${m.name})`, "gi"), "").replaceAll(m.name, m.surname);
    return out;
  }
}
