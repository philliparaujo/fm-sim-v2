// How the booth puts things: numbers, yard lines and lists as people say
// them, how long a line takes to say, and the phrase book, which keeps the
// commentators from repeating themselves.

/** 0 calls the plays, 1 explains them. */
export type Who = 0 | 1;

export const ordinal = (n: number): string => {
  const s = ["th", "st", "nd", "rd"];
  const v = n % 100;
  return n + (s[(v - 20) % 10] ?? s[v] ?? s[0]);
};
const SMALL = ["no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];
/** Small counts as words ("three"), the rest as digits. */
export const count = (n: number): string => SMALL[n] ?? String(n);
export const some = (n: number, one: string, many = `${one}s`): string => `${count(n)} ${n === 1 ? one : many}`;
/** Yards are always digits: "1 yard", "12 yards". */
export const yards = (n: number): string => `${n} yard${Math.abs(n) === 1 ? "" : "s"}`;
const TIMES = ["zero times", "once", "twice"];
export const times = (n: number): string => TIMES[n] ?? `${count(n)} times`;
/** "a 72", "an 86". */
export const an = (n: number): string => `${/^(8|11|18)(?!\d\d)/.test(String(n)) ? "an" : "a"} ${n}`;
export const upper = (s: string): string => s.charAt(0).toUpperCase() + s.slice(1);
export const list = (items: string[]): string => (items.length < 2 ? (items[0] ?? "") : `${items.slice(0, -1).join(", ")} and ${items[items.length - 1]}`);
/** "Hayes'", "Smith's". */
export const his = (name: string): string => `${name}${/s$/.test(name) ? "'" : "'s"}`;
export const round = (x: number): number => Math.round(x) || 0;

/** A spoken word runs about this long (s) at the voices' ordinary rate, and each stop adds a breath. */
const PER_CHAR = 0.062;
const PER_STOP = 0.22;
const LEAD = 0.25;
/** About how long a line takes to say, in seconds. Digits are longer said than written. */
export function spokenFor(text: string): number {
  const digits = text.match(/\d+/g) ?? [];
  const extra = digits.reduce((n, d) => n + 4 * d.length, 0);
  return LEAD + PER_CHAR * (text.length + extra) + PER_STOP * (text.match(/[.!?,;:—]/g)?.length ?? 0);
}

/** A line's sentences: a voice says one at a time, so that there's somewhere to stop. */
export const sentences = (text: string): string[] => text.split(/(?<=[^.\s][.!?]["']?)(?<!\b(?:St|Mt|Ft|Jr|Sr|vs|No)\.) (?=["'A-Z0-9])/);

/** What a voice is given to read: "AI" is spelled out, capitals aren't, and a zero is said as in sports. */
export const forVoice = (text: string): string =>
  text
    .replace(/\bAI\b/g, "A.I.")
    .replace(/\b(?![OD][PR]OY)(?=[A-Z]*[AEIOU])[A-Z]{3,}\b/g, (w) => w.charAt(0) + w.slice(1).toLowerCase())
    .replace(/\b0 and (?=\d)/g, "oh and ")
    .replace(/(?<=\d) to 0\b/g, " to nothing")
    .replace(/—/g, ", ");

/** From this much energy, he's shouting. */
export const SHOUT = 0.75;

/** An AI joke: a phrase marked with `*` is one, and they come this many phrases apart at the least. */
const JOKE = "*";
const BETWEEN_JOKES = 28;
/** Games until one of Collinsworth's lines comes round again. */
const REST_GAMES = 8;

/**
 * Picks among ways to say something: the ones used least, at random. What
 * it has used carries over from game to game, so a season doesn't sound
 * like one broadcast.
 */
export class PhraseBook {
  private used = new Map<string, number>();
  private sinceJoke = BETWEEN_JOKES / 2;
  /** The games they've called, and the one each of Collinsworth's longer lines was last heard in. */
  private games = 0;
  private lately = new Map<string, number>();
  rand: () => number;

  constructor(rand: () => number = Math.random) {
    this.rand = rand;
  }

  /** Another game. */
  newGame() {
    this.games++;
    for (const [line, game] of this.lately) if (this.games - game > REST_GAMES) this.lately.delete(line);
  }
  /** A line of some length (without who or how many) was heard, and whether it was in one of the last few games. */
  heard(line: string) {
    for (const s of sentences(line)) if (s.split(" ").length >= 7) this.lately.set(s, this.games);
  }
  recent(line: string): boolean {
    return sentences(line).some((s) => {
      const game = this.lately.get(s);
      return game !== undefined && game < this.games && this.games - game <= REST_GAMES;
    });
  }

  /** A kind of story was told in this game; and, before the next one starts, how many games have gone by without it (Infinity if it's been a while). */
  story(kind: string) {
    this.lately.set(`story:${kind}`, this.games);
  }
  since(kind: string): number {
    const game = this.lately.get(`story:${kind}`);
    return game === undefined ? Infinity : this.games - game;
  }

  /** All of it, to keep for the next visit, and back again. */
  save(): string {
    return JSON.stringify({ used: [...this.used], games: this.games, lately: [...this.lately] });
  }
  load(saved: string) {
    const s = JSON.parse(saved) as { used: [string, number][]; games: number; lately: [string, number][] };
    this.used = new Map(s.used);
    this.lately = new Map(s.lately);
    this.games = s.games;
  }

  chance(p: number): boolean {
    return this.rand() < p;
  }

  /** A remark and the answer that goes with it. */
  pair(key: string, options: [string, string][]): [string, string] {
    const [a, b] = this.say(key, options.map((o) => o.join("|"))).split("|");
    return [a, b];
  }

  /** One of `options`, which keep their places (leave out the ones that don't fit as false). */
  say(key: string, options: (string | false | null | undefined)[]): string {
    this.sinceJoke++;
    const open = options
      .map((text, k) => ({ text, id: `${key}#${k}` }))
      .filter((o): o is { text: string; id: string } => !!o.text && (!o.text.startsWith(JOKE) || this.sinceJoke > BETWEEN_JOKES));
    if (!open.length) return "";
    const uses = (o: { id: string }) => this.used.get(o.id) ?? 0;
    const least = Math.min(...open.map(uses));
    const fresh = open.filter((o) => uses(o) === least);
    const pick = fresh[Math.floor(this.rand() * fresh.length)];
    this.used.set(pick.id, least + 1);
    // "Sioux Falls' ball", as `his` has it, and "1 yard".
    const text = pick.text.replace(/s's\b/g, "s'").replace(/(?<=\d)\.0\b/g, "").replace(/(?<![.\d])1 (yard|point|second)s\b/g, "1 $1");
    if (!text.startsWith(JOKE)) return text;
    this.sinceJoke = 0;
    return text.slice(JOKE.length);
  }
}
