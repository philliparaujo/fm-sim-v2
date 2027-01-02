// The commentary booth: AI Michaels calls the plays and Claude Collinsworth
// explains them. This is the director. It's told each play a little before
// it's shown, and the one after it (`Broadcast.ahead`), writes what the two
// of them have to say (`calls`, `color`, `coach`, `craft`, `insights`, `threads`,
// `segments`), and times it.
//
// How it's paced. The game never waits for them. Instead they work around
// it, as a real booth does:
//
// - Michaels' call is a few `Beat`s, each due at a tick of the play. Big
//   ones cut in on anybody; small ones give way, so a dull run goes by
//   without a word if Collinsworth is in the middle of something.
// - Collinsworth talks across plays, a sentence or two at a time (a
//   "chunk"). He starts one only if it will be over before the next beat
//   that matters (`room`), which may be in the play after this one. So he
//   stops just short of a big play, and the watcher hears only that he's
//   stopped, as he does before plenty of plays that come to nothing.
// - A story that was interrupted is picked up again, by name ("Back to
//   Moreno"): nobody remembers who "he" was. A point about a play that's
//   gone by is let go.
// - Each play gives him ideas with a score. The best is said if it clears
//   a bar that drops the longer he's been quiet. After a big play there's
//   always something, once the crowd has had its moment.
// - Key moments are already the big plays, one after another, so there he
//   speaks only now and then, and briefly, and nobody sums up what wasn't
//   shown unless the score changed.
//
// - Nobody is cut off for the sake of an ordinary play. Michaels finishes
//   what he's saying, and a call that can't wait for that is let go.
//   Collinsworth starts only what there's time for, as far ahead as anybody
//   can see (two plays), and only a big play stops him.
//
// Everything is written a play ahead. What's said before a snap is written
// before its result is looked at, so it can't give it away.
//
// It knows nothing of the DOM or of time: it's told how long has passed
// (`tick`) and where the play is (`step`), and hands each line to a
// `Voice` that says when it's finished.

import type { Injury } from "../league";
import type { Decision, FourthDownValues, PlayInfo, PlayLog } from "../sim";
import { Book, isTry, type Box, type Rec } from "./book.ts";
import { PRE_SNAP, clinch, clockCall, heatOf, hurt, openField, script, setup, type Beat, type Heat } from "./calls.ts";
import { advice, profile, reading, tips, trends, type Idea, type Tip, type Turn } from "./color.ts";
import type { Desk } from "./desk.ts";
import { LAB, SPRINT, caughtOdds, clocked } from "./lab.ts";
import { Moment, resultOf } from "./moment.ts";
import { Names, type Setting } from "./names.ts";
import { clipOpen, newQuarter, opening, recap, report, rewatch, signOff, stakes, whyBest } from "./segments.ts";
import { tagOf, type Tag } from "./tags.ts";
import { adjustments, castThreads, fillIn, type Memory, type Thread } from "./threads.ts";
import { chats, playingFor } from "./topics.ts";
import { PhraseBook, count, sentences, spokenFor, type Who } from "./words.ts";

/** Snapshot stages (`sim::STAGE`, which Node can't load: it comes with the WASM). */
const STAGE = { preSnap: 0, live: 1, dead: 2 } as const;
const HZ = 30;
/** Ticks a play that's over stays on screen. */
const DEAD = 45;

export type Line = { who: Who; text: string; /** 0 flat to 1 shouting. */ energy: number; /** They can leave it at this: the thought is finished, and it wasn't a question. */ stop?: boolean };
export interface Voice {
  /** Says a line at `rate` times its ordinary speed, and calls `done` at the end of it. */
  say(line: Line, rate: number, done: () => void): void;
  /** Stops in the middle of a word. */
  cut(): void;
  /** How long it will take, s, where that's known better than by its length. */
  lasts?(line: Line, rate: number): number | null;
}

/** A play before it's shown, as `Broadcast.ahead` has it. */
export type Coming = { info: PlayInfo; log: PlayLog; record: Rec; before: Box; after: Box; missed: Rec[]; fourth: FourthDownValues | null };
export type Ahead = { now: Coming | null; next: Coming | null };

/** What they have to say about one play, written before it starts. */
type Plan = {
  m: Moment;
  end: number;
  /** Before the snap: where things stand, or the start of a quarter. */
  open: Turn[];
  beats: Beat[];
  tip: { beat: Beat; key: string; tip: Tip | null; after: Turn[] | null } | null;
  /** When it's over: Michaels again, a man hurt, and what Collinsworth makes of it. */
  after: string;
  energy: number;
  /** What the play did for somebody's day. */
  tag: Tag | null;
  injury: Turn[];
  first: Chosen | null;
  second: Chosen | null;
  /** It has just been won. */
  sealed: boolean;
  done: boolean;
};
type Chosen = { key: string; score: number; again?: number; whole?: boolean; tone?: Idea["tone"]; turns: Turn[] };

/** Something being talked about: a reaction to a play dies with it, a story can wait. */
type Talk = {
  key: string;
  kind: "play" | "story";
  chunks: Line[];
  at: number;
  from: number;
  /** It isn't begun after this; if it's `dated`, it isn't gone on with either. */
  until: number;
  dated: boolean;
  /** Begun only if there's time for all of it, and not stopped for a small play (a joke, or a tale). */
  whole: boolean;
  cut: boolean;
  /** About a play that matters so much that the ordinary ones after it can go by. */
  big: boolean;
  /** When its last chunk ended. */
  last: number;
  /** Called as chunk `known` starts: by then it's been brought up. */
  known: number;
  onstart?: () => void;
};
type Saying = { line: Line; pri: number; started: number; lasts: number; talk: Talk | null };

/** Faster than this, they stop trying. */
export const TOP_SPEED = 2;
/** An idea must score this to be said straight after another; each quiet second takes `EASE` off it. */
const BAR = 88;
const EASE = 3.2;
/** In key moments: the longest he goes on, and the least between two of his, s. */
const KEY_LONGEST = 4.6;
/** The first half of a thought that's nothing without the rest: no use in key moments. */
const STUB = /^(Watch |That's the math|Well, that's the risk|That's film|This is what makes|That's the play fake|You run the ball|And now you've|The throw's fine|I still like|.* set that up\.$|.* again\.$|.* long night\.$|There wasn't a lot)/;
/** What they say about a team's habits, which can wait a few games before it's heard again. */
const SELDOM = /^(side|first-run|first-pass|far|three|anchor|pressure|picked|blitz-works|blitz-burn)\b/;
const SELDOM_GAMES = 3;
/** And over one of the best plays, which stays up for him. */
const CLIP_LONGEST = 4.4;
const KEY_APART = 3;
/** Between two lines: the same man, and the other, s. */
const BREATH = 0.12;
const TURN = 0.22;
/** A sentence is over this long before the next thing that matters, s. */
const CLEAR = 0.3;
/** A chunk is at least about this long, s, so that he isn't chopped into words. */
const CHUNK = 2.2;
/** And a sentence no longer than this, if leaving out first names and positions will do it. */
const LONG_WINDED = 9;

/** How he gets back to a story: when what's left of it says who it's about, and when it doesn't. */
const RESUME = ["Anyway.", "So, as I was saying.", "As I was saying.", "Where was I? Right."];
const backTo = (who: string): string[] => [`Back to ${who}.`, `Anyway, ${who}.`, `So, ${who}.`, `I was talking about ${who}.`];
/** A story waits this long for a stretch with nothing worth calling in it, s. */
const PATIENCE = 25;
/** What he thinks of a player's day holds for this many plays. */
const MIND = 45;
/** Halftime comparisons he makes in a game, at the most. */
const SPLITS = 2;
/** Plays between two of Michaels' running counts. */
const TAGS_APART = 2;

/** The score in a line, high side first ("21-14"), or "". */
function scoreIn(text: string): string {
  if (/\bno score\b/i.test(text)) return "0-0";
  const [, a, b] = /\b(\d+) to (\d+)\b/.exec(text) ?? [];
  if (a) return `${Math.max(Number(a), Number(b))}-${Math.min(Number(a), Number(b))}`;
  const tied = /\b(?:tied|even),? at (\d+)\b/i.exec(text)?.[1];
  return tied ? `${tied}-${tied}` : "";
}
/** A beat that can be this late, s, is how a play came out, not something happening in it. */
const RESULT = 1.5;
/** An idea about why the play went as it did, which is all there's time for in key moments; its first sentence can stand alone. */
const EXPLAINS = /^(open|tight|mismatch|yac|time|poise|drop|breakup|int|sacks?|held|blitz|broke|hole|scr|run|shed|fum|fg|ret|go|lab-(odds|window|contact|quick-sack)|day|season|redeem|back|trick|fake|jet|coach|dime|bail|leak|held-up|blown-up|allowed|safety|why)\b/;
/** An idea that sets the second half next to the first. */
const SPLIT = /^(adjust|switch)-/;
/** How a line starts, which is what a listener would know it by. */
const opener = (text: string): string => text.replace(new RegExp(`^(Per )?${LAB},? `), "").split(" ").slice(0, 4).join(" ");
/** An opener with enough words in it to be remembered. */
const known = (start: string): boolean => start.split(" ").filter((w) => !/[~#]/.test(w)).length >= 3;

export class Booth {
  private voice: Voice;
  private desk: Desk;
  private book = new Book();
  private names: Names;
  private talk: PhraseBook;
  private key: boolean;
  private threads: Thread[];
  private teased = new Set<string>();
  /** Real seconds since they came on. */
  private clock = 0;
  private now: Saying | null = null;
  private pending: { beat: Beat; who: Who; until: number } | null = null;
  private talks: Talk[] = [];
  /** When the last line ended, and the last of Collinsworth's talks. */
  private quietSince = 0;
  private restUntil = 0;
  private lastTalk = -20;
  private lastWho: Who = 0;
  private plan: Plan | null = null;
  private next: Plan | null = null;
  /** Where the play on screen is, in ticks after the snap. */
  private at = -PRE_SNAP;
  private beats: Beat[] = [];
  private tipped = false;
  private marks = { marks: 0 };
  private told = new Map<string, number>();
  private spoken = new Set<string>();
  /** What has been said on the play on screen, for the names in it. */
  private onAir = new Set<string>();
  private openers = new Set<string>();
  /** Every number they've put to somebody: who, and the number. */
  private figures = new Set<string>();
  /** What he last said of a player's day, and the play it was on. */
  private minds = new Map<number, { good: boolean; at: number }>();
  /** The score as one of them last gave it (`scoreIn`). */
  private given = "0-0";
  /** Michaels has started a call he has to finish ("Here's Moreno..."). */
  private promised = false;
  private plays = 0;
  /** The times the clock has been called, and the play the last one was on. */
  private clocks = new Set<string>();
  private clockSaid = -10;
  private tagSaid = -10;
  /** The fastest the man with the ball has gone on this play, yd/s. */
  private top = 0;
  /** What has been said about timeouts. */
  private outs = new Set<string>();
  /** And the fastest anybody has been clocked at tonight, mph. */
  private fastest = 0;
  /** Each side's quarterback, as far as the listener knows. */
  private passers: [number, number] = [-1, -1];
  /** What the last thing said was part of. */
  private lastTalkOn: Talk | null = null;
  /** The play the last of the game's stories was brought up on, and what they chatted about last. */
  private storyAt = -10;
  private lastChat: string | undefined;
  private over = false;
  /** Michaels has said that it's won. */
  private sealed = false;
  /** It's one play by itself, not a game. */
  private alone = false;
  /** His predictions, kept between games by whoever runs the booth. */
  memory: Memory;
  speed = 1;
  /** Off the air: they follow the game, and say nothing. */
  off = false;
  /** Called with each line as it starts, and null when it ends. */
  online: (line: Line | null) => void = () => {};

  constructor(desk: Desk, voice: Voice, options: { key: boolean; talk?: PhraseBook; memory?: Memory }) {
    this.desk = desk;
    this.voice = voice;
    this.key = options.key;
    this.talk = options.talk ?? new PhraseBook();
    this.names = new Names(desk.men);
    this.memory = options.memory ?? { right: 0, wrong: 0 };
    this.threads = castThreads(desk, this.talk, this.memory);
  }

  // ---- Talking ----

  /** `dt` real seconds have passed (not while paused). */
  tick(dt: number) {
    this.clock += dt;
    if (this.now) {
      // A voice that never reports back doesn't stop the show.
      if (this.clock - this.now.started <= 2 * this.now.lasts + 2) return;
      this.stop();
    }
    if (this.pending) {
      const { beat, who, until } = this.pending;
      this.pending = null;
      if (this.clock <= until) return this.speak({ who, text: beat.text, energy: beat.energy }, beat.pri, null);
    }
    this.converse();
  }

  private speak(line: Line, pri: number, talk: Talk | null) {
    if (this.off || this.speed > TOP_SPEED) return;
    const rate = this.rate(line);
    const saying: Saying = { line, pri, started: this.clock, lasts: this.length(line), talk };
    this.now = saying;
    const plain = this.names.plain(line.text);
    this.names.said(line.text, this.playing);
    this.onAir.add(line.text);
    this.spoken.add(plain);
    const shape = this.shape(line.text);
    this.spoken.add(shape);
    if (line.who === 1) {
      this.openers.add(opener(shape));
    }
    if (line.who === 1) this.talk.heard(shape);
    // Another game's score isn't this one's.
    const score = scoreIn(line.text);
    const real = [this.plan?.m.info.score, this.plan?.m.rec?.score].some((s) => s && score === `${Math.max(...s)}-${Math.min(...s)}`);
    if (real) this.given = score;
    this.online(line);
    this.voice.say(line, rate, () => {
      if (this.now === saying) this.finished();
    });
  }
  private finished() {
    const was = this.now;
    this.now = null;
    this.quietSince = this.clock;
    if (was) {
      this.lastWho = was.line.who;
      this.lastTalkOn = was.talk;
    }
    if (was?.talk) {
      this.lastTalk = was.talk.last = this.clock;
      if (was.talk.at >= was.talk.chunks.length) this.rest();
    }
    this.online(null);
  }
  /** Cuts off whoever is talking. */
  private stop() {
    if (!this.now) return;
    const talk = this.now.talk;
    if (talk) {
      talk.at--;
      talk.cut = true;
    }
    this.voice.cut();
    this.finished();
  }
  /** A while with nobody explaining anything. */
  private rest() {
    this.restUntil = this.clock + (1.6 + 3.4 * this.talk.rand()) / Math.max(1, this.speed);
  }

  /** Quicker when it's exciting, and when the game runs faster; and never quite the same twice. */
  private rate(line: Line): number {
    const wobble = ((line.text.length * 7) % 9) / 9 - 0.5;
    return (line.who === 0 ? 1.04 + 0.16 * line.energy : 1.05 + 0.13 * line.energy + 0.05 * wobble) * (this.speed > 1 ? 1 + 0.25 * Math.min(1, this.speed - 1) : 1);
  }
  private length(line: Line): number {
    const rate = this.rate(line);
    return this.voice.lasts?.(line, rate) ?? spokenFor(line.text) / rate;
  }

  /** Something due on the play. */
  private cue(due: Beat, who: Who = 0) {
    if (this.off || this.speed > TOP_SPEED || !due.text) return;
    // Whoever did it gets named, if he hasn't been on this play.
    const beat = due.or && due.of && !this.names.on(due.of, this.onAir) ? { ...due, text: due.or } : due;
    const promised = this.promised;
    this.promised = false;
    const line: Line = { who, text: beat.text, energy: beat.energy };
    const now = this.now;
    if (!now) {
      // In the middle of something, an ordinary play goes by.
      if (this.underway && beat.pri <= 1 && !promised) return;
      this.promised = beat.tick > 0 && beat.text.endsWith("...");
      return this.speak(line, beat.pri, null);
    }
    const left = now.started + now.lasts - this.clock;
    const ending = !now.talk || now.talk.at >= now.talk.chunks.length;
    // How a play came out is always said, if it has to wait for Michaels' own sentence.
    const late = beat.tick > 0 && beat.pri >= 2 && beat.late >= RESULT && !now.talk ? Math.max(beat.late, left + 0.3) : beat.late;
    // It can wait for the end of the sentence, if that's soon enough.
    if (left <= late && (beat.pri >= 2 || ending)) {
      const held = this.pending?.beat;
      // A fumble and who fell on it: one doesn't replace the other.
      const both = held?.pri === 3 && beat.pri === 3 ? { ...beat, text: `${held.text} ${beat.text}` } : beat;
      if (!held || held.pri <= beat.pri) this.pending = { beat: both, who, until: this.clock + late };
      return;
    }
    // Michaels stops himself only for the kind of thing nobody would finish a sentence over.
    if (now.talk ? beat.pri >= 2 : beat.pri === 3 && now.pri <= 1) {
      this.stop();
      this.speak(line, beat.pri, null);
    }
  }

  /** He's partway through something. */
  private get underway(): boolean {
    const t = this.talks[0];
    return !!t && t.at > 0 && t.at < t.chunks.length && this.clock - t.last < 1.5;
  }

  /** Real seconds until Michaels has something to say that can't be talked over. */
  private room(pri = 2, big = false): number {
    const plan = this.plan;
    if (!plan || this.over) return Infinity;
    const wait = (ticks: number) => ticks / HZ / this.speed - CLEAR;
    // At the end of a close one, the game comes first.
    const close = plan.m.late && plan.m.clock <= 300 && !big;
    const least = this.promised ? 0 : close ? 1 : pri;
    const due = this.beats.find((b) => b.pri >= least);
    if (due) return wait(due.tick - this.at);
    const next = this.next?.beats.find((b) => b.pri >= (close ? 1 : pri));
    return next ? wait(plan.end - this.at + DEAD + PRE_SNAP + next.tick) : Infinity;
  }

  /** The conversation goes on, if there's time for the next bit of it. */
  private converse() {
    while (this.talks.length) {
      const t = this.talks[0];
      const gone = t.at >= t.chunks.length || (this.clock > t.until && (t.at === 0 || t.dated));
      if (!gone) break;
      this.talks.shift();
    }
    const t = this.talks[0];
    if (!t || this.clock < t.from) return;
    if (t.at === 0 && !t.cut && t.kind === "story" && this.plan && this.clock < this.restUntil) return;
    const line = t.chunks[t.at];
    // The score has changed since it was written.
    const told = this.plan && !this.over && line.who === 0 ? /\b(\d+) to (\d+)\b/.exec(line.text) : null;
    if (told && !t.key.startsWith("grudge")) {
      const m = this.plan!.m;
      const moved = this.at >= Number((m.last("FieldGoal") ?? m.last("Touchdown"))?.tick ?? this.plan!.end);
      const s = (moved && m.rec?.score) || m.info.score;
      if (Math.max(...s) !== Number(told[1]) || Math.min(...s) !== Number(told[2])) return void this.talks.shift();
    }
    if (this.clock < this.quietSince + (line.who === this.lastWho ? BREATH : TURN)) return;
    // A big play has just happened: nobody starts a story in the middle of that.
    const plan = this.plan;
    if (plan && !plan.done && plan.m.heat >= 2 && this.at > 0 && !this.beats.some((b) => b.pri >= 2)) return;
    const since = t.at > 0 ? this.clock - t.last : 0;
    const late = t.at > 0 && (since > 3.5 || t.cut || this.lastTalkOn !== t);
    // Only the stories are worth picking up again. A point about a play that's gone by: let it go.
    if (late && !this.threads.some((x) => x.key === t.key) && !(t.key === "chat" && !t.whole && since < 15)) return this.drop();
    // An answer that comes late is no answer.
    if (t.at > 0 && line.who !== t.chunks[t.at - 1].who && (late || since > 1.8)) return this.drop();
    const said = late ? this.pickUp(t, line) : line;
    if (!said) return this.drop();
    // A story also waits for a play that's worth calling, unless it has waited long enough.
    const room = this.room(t.at === 0 && t.kind === "story" && t.key !== "call" && this.clock - t.from < PATIENCE ? 1 : 2, t.big);
    if (t.at === 0) {
      const lasts = t.chunks.map((c) => this.length(c) + TURN);
      if (lasts.reduce((a, b) => a + b, 0) > room) {
        // Not all of it, then. A point about a play can stop early, if most of it has been made, or Michaels had something to add first, and not on a question; the rest wait for their time.
        const size = (k: number) => t.chunks.slice(0, k).reduce((n, c) => n + c.text.length, 0);
        let fits = 0;
        for (let k = 0, sum = 0; k < lasts.length && (sum += lasts[k]) <= room; k++) if (t.chunks[k].stop) fits = k + 1;
        const alone = fits > 0 && t.chunks[0].who === 0;
        if (t.whole || t.kind !== "play" || !fits || (!alone && size(fits) < 0.5 * size(t.chunks.length))) return;
        t.chunks.length = fits;
      }
    } else {
      // A question isn't asked without the time to answer it.
      const answer = said.text.endsWith("?") ? t.chunks[t.at + 1] : undefined;
      if (this.length(said) + (answer ? TURN + this.length(answer) : 0) > room) return;
    }
    if (t.at === t.known && !t.cut) t.onstart?.();
    t.at++;
    t.cut = false;
    this.speak(said, 1, t);
  }
  /** Lets go of what they were talking about. */
  private drop() {
    this.talks.shift();
    this.rest();
  }

  /** The next of a talk that something came between, so that it's plain who it's about; or null if it can't be. */
  private pickUp(t: Talk, line: Line): Line | null {
    const before = t.chunks.slice(0, t.at).map((c) => c.text);
    const at = (re: RegExp) => re.exec(line.text)?.index ?? Infinity;
    const named = this.names.first(line.text);
    const cities = this.desk.sides.map((s) => s.city);
    const city = Math.min(...cities.map((c) => at(new RegExp(c.replace(/\W/g, "\\$&")))));
    let lead = "";
    if (at(/\b(he|him|his)\b/i) < named) {
      const who = this.names.latest(before);
      if (!who) return null;
      lead = this.talk.say("back-to", backTo(this.names.short(who)));
    } else if (at(/\b(they|them|their)\b/i) < Math.min(city, named)) {
      const last = before.join(" ");
      const whose = cities.map((c) => ({ c, k: last.lastIndexOf(c) })).sort((a, z) => z.k - a.k)[0];
      if (whose.k < 0) return null;
      lead = this.talk.say("back-to", backTo(whose.c));
    } else if (Math.min(city, named) > 60) return null;
    else if (line.who === 1) lead = this.talk.say("resume", RESUME);
    return lead ? { ...line, text: `${lead} ${line.text}` } : line;
  }

  /** A conversation in the bits it's said in. */
  private chunks(turns: Turn[]): Line[] {
    const all: Line[] = [];
    for (const turn of turns) {
      const energy = turn.energy ?? 0.3;
      let open: Line | null = null;
      for (const s of sentences(turn.text)) {
        // A question he answers himself is half a thought.
        if (open && (spokenFor(open.text) < CHUNK || spokenFor(s) < 1 || open.text.endsWith("?"))) open.text += ` ${s}`;
        else all.push((open = { who: turn.who, text: s, energy }));
      }
      if (open) open.stop = !open.text.endsWith("?");
    }
    return all;
  }
  private start(key: string, kind: Talk["kind"], turns: Turn[], o: { from?: number; until?: number; onstart?: () => void; ahead?: boolean; dated?: boolean; whole?: boolean; known?: number; big?: boolean } = {}) {
    const now: Setting = { play: this.playing, here: new Set(), coming: new Set() };
    for (const text of this.onAir) this.names.note(text, now);
    const chunks = this.chunks(this.named(turns, now).filter((t) => t.text)).filter((c) => c.who === 0 || !this.stale(c.text));
    if (!chunks.length || this.off || this.speed > TOP_SPEED) return;
    const talk: Talk = { key, kind, chunks, at: 0, from: this.clock + (o.from ?? 0), until: this.clock + (o.until ?? 1e9), dated: o.dated ?? false, whole: o.whole ?? false, cut: false, big: o.big ?? false, last: this.clock, known: o.known ? Math.min(o.known, chunks.length - 1) : 0, onstart: o.onstart };
    if (o.ahead) this.talks.unshift(talk);
    else this.talks.push(talk);
  }

  /** Said already this game, or something that starts just like it. */
  private stale(text: string): boolean {
    if (text.split(" ").length <= 6) return false;
    const shape = this.shape(text);
    return this.spoken.has(shape) || (known(opener(shape)) && this.openers.has(opener(shape)));
  }
  /** A line without who or how many. */
  private shape(text: string): string {
    return this.desk.sides.reduce((s, x) => s.replaceAll(x.city, "~"), this.names.shape(text)).replace(/\d+(\.\d+)?|\b(one|two|three|four|five|six|seven|eight|nine|ten)\b/gi, "#").replace(/# (\w+?)s\b/g, "# $1");
  }
  /** The numbers in something said, each with whoever it's about: what he has heard once he needn't hear again. */
  private numbers(turns: Turn[]): string[] {
    const text = turns.map((t) => t.text).join(" ");
    const who = [...this.names.ids(text).map(String), ...this.desk.sides.filter((s) => text.includes(s.city)).map((s) => s.city)];
    const ns = text.replace(/\b\d+ to \d+\b/g, "").match(/\d+(\.\d+)?/g)?.filter((n) => n.includes(".") || Number(n) >= 10) ?? [];
    return [...new Set(ns)].flatMap((n) => who.map((w) => `${w}|${n}`));
  }
  /** Most of its numbers have been given already. */
  private heard(turns: Turn[], more: string[] = []): boolean {
    const mine = this.numbers(turns);
    return mine.filter((x) => this.figures.has(x) || more.includes(x)).length > mine.length / 2;
  }

  /** The play on screen, -1 before the kickoff. */
  private get playing(): number {
    return this.plan?.m.info.index ?? -1;
  }
  /** What they're called in something to be said about `at`, in the order it's said. */
  private named(turns: Turn[], setting: Setting): Turn[] {
    const at = { ...setting, talk: true };
    return turns.map((turn) => {
      // A sentence that's long already goes with less of their names.
      const forms = ([2, 1, 0] as const).map((most) => this.names.fill(turn.text, at, most));
      const text = forms.find((x) => sentences(x).every((s) => spokenFor(s) <= LONG_WINDED)) ?? forms[2];
      this.names.note(text, at);
      return { ...turn, text };
    });
  }

  /** Cuts them off and clears what they had lined up. */
  hush() {
    this.talks = [];
    this.pending = null;
    this.stop();
  }
  /** Cuts off what's being said, and the rest of that talk. */
  skip() {
    const talk = this.now?.talk;
    this.stop();
    if (talk) this.talks = this.talks.filter((t) => t !== talk);
    this.rest();
  }
  /** They're talking, or about to. */
  get busy(): boolean {
    return this.now !== null || this.pending !== null || this.talks.length > 0;
  }

  // ---- Before the game ----

  /** They come on, over the pregame's cards. What isn't said by the kickoff is said over it. */
  welcome() {
    this.talk.newGame();
    this.start("open", "story", opening(this.desk, this.talk, this.key));
    // The line, and what he makes of it, belong before the game; the first of the stories can go over the kickoff.
    const call = this.threads.at(-1)!;
    const hurt = report(this.desk, this.talk, this.key);
    const covered = hurt.told.map((id) => `sub:${id}`);
    if (hurt.first.length) this.start("out", "story", hurt.first, { until: 12, dated: true });
    const injuries = () => this.start("report", "story", hurt.turns, { until: this.key ? 12 : 40, dated: true, known: 1, onstart: () => covered.forEach((k) => this.teased.add(k)) });
    if (this.key) injuries();
    if (this.key) return this.start(call.key, "story", call.brief?.() ?? call.tease(), { known: 1, onstart: () => this.teased.add(call.key) });
    this.tease(call);
    injuries();
    if (!this.desk.playoffs || this.desk.title) this.start("records", "story", stakes(this.desk, this.talk), { until: 45 });
    const story = this.threads.find((x) => x !== call && !covered.includes(x.key));
    if (story) this.tease(story);
  }
  private tease(t: Thread, until?: number) {
    if (this.teased.has(t.key) || this.talks.some((x) => x.key === t.key)) return;
    // It has been brought up once Collinsworth has said his piece.
    const turns = t.tease();
    const his = turns.findIndex((x) => x.who === 1);
    this.start(t.key, "story", turns, { until, known: t.told ? 0 : Math.max(0, this.chunks(turns.slice(0, Math.max(0, his))).length), onstart: () => {
      this.teased.add(t.key);
      this.talk.story(t.key.split(":")[0]);
      for (const x of this.numbers(turns)) this.figures.add(x);
    } });
  }

  // ---- The game ----

  /**
   * A new play is on screen, before its snap. `ahead` is how it will turn
   * out and the one to be shown after it; `log` the game's plays (any from
   * this one on are left out).
   */
  play(ahead: Ahead, log: Rec[]) {
    const { now, next } = ahead;
    if (this.over || !now) return;
    const before = log.filter((r) => r.index < now.info.index);
    const was = this.plan?.m ?? null;
    const ready = this.next?.m.info.index === now.info.index ? this.next : null;
    const plan = ready ?? this.write(now, before, was);
    this.plan = plan;
    this.onAir.clear();
    this.plays++;
    this.at = -PRE_SNAP;
    this.marks = { marks: 0 };
    this.top = 0;
    this.tipped = false;
    this.beats = [...plan.beats];
    this.promised = false;
    // The score, if nobody has given it since it changed.
    const line = plan.m.scoreline(now.info.score);
    const due = scoreIn(line);
    const coming = this.talks.some((t) => t.chunks.slice(t.at).some((c) => scoreIn(c.text) === due));
    if (was && now.info.score.some((x) => x > 0) && this.given !== due && !coming && !plan.open.length && !now.info.kick?.startsWith("Extra") && !now.info.situation.startsWith("2-point")) {
      const s = plan.m.standing(now.info.score);
      const text = this.key ? `${line}, ${now.info.score[0] === now.info.score[1] ? "all tied up" : plan.m.side(now.info.score[0] > now.info.score[1] ? 0 : 1).city}.` : `${s.charAt(0).toUpperCase()}${s.slice(1)}.`;
      const pri = !this.now?.talk && (this.key || plan.m.period >= 4) ? 2 : 1;
      const [first] = this.beats;
      // In key moments it can't be let go: it's said with whatever else there is before the snap, after the shout if need be.
      if (this.key && first && first.tick <= -PRE_SNAP) this.beats[0] = { ...first, text: `${text} ${first.text}`, pri: 2, late: 3 };
      else this.beats.unshift({ tick: -PRE_SNAP, text, energy: 0.25, pri, late: this.key ? 3 : 1.6 });
    }
    // In key moments the last play is long gone.
    if (this.key) this.talks = this.talks.filter((t) => t.kind === "story" || t.at > 0 || t.chunks[0].who === 1);
    // The score has moved on, in a play that wasn't shown.
    if (was?.rec && was.rec.score.join() !== now.info.score.join()) this.talks = this.talks.filter((t) => t.kind === "story");
    // The pregame is over: the greetings are, too.
    if (was === null) this.talks = this.talks.filter((t) => t.key !== "open" || t.at > 0);
    // Overtime in key moments goes with whatever is next: it can't be missed.
    const snap = this.beats[0];
    if (this.key && plan.open.length && plan.m.period > 4 && snap && snap.tick <= -PRE_SNAP) {
      this.beats[0] = { ...snap, text: `${plan.open[0].text} ${snap.text}`, pri: 2, late: 3 };
      plan.open = [];
    }
    // The second half starts with its score, whatever happens next.
    if (!this.key && was && was.period < 3 && plan.m.period === 3 && plan.open[0]?.who === 0) {
      const [half, ...rest] = plan.open;
      this.beats.unshift({ tick: -PRE_SNAP, text: half.text, energy: half.energy ?? 0.3, pri: 2, late: 3 });
      plan.open = rest;
    }
    if (plan.open.length) {
      // A new quarter's points are made one at a time, so that each of them gets finished.
      const points: Turn[][] = [];
      for (const turn of plan.open) if (!points.length || (turn.who === 0 && !this.key)) points.push([turn]);
        else if (turn.who === 1 && points.at(-1)!.at(-1)!.who === 1) points.push([turn]);
        else points.at(-1)!.push(turn);
      for (const [k, turns] of [...points.entries()].reverse()) {
        for (const x of this.numbers(turns)) this.figures.add(x);
        this.start(`q${k}:${plan.m.info.index}`, this.key ? "play" : "story", turns, { until: this.key ? (plan.m.period > 4 ? 8 : 4) : plan.m.period === 3 ? 26 : 12, dated: true, ahead: true });
      }
    }
    // What each side ought to change, and then whether it does.
    if (!this.key && was && was.period < 3 && plan.m.period === 3)
      for (const x of adjustments(plan.m)) {
        this.threads.push(x);
        this.tease(x, 45);
      }
    if (plan.tip && !this.busy) this.beats.unshift(plan.tip.beat);
    this.next = next ? this.write(next, [...before, now.record, ...next.missed], plan.m) : null;
  }

  /** Writes a play's commentary. */
  private write(c: Coming, log: Rec[], was: Moment | null): Plan {
    const { info, record, before, after } = c;
    const t = this.talk;
    this.book.upTo(info.index, log, before);
    const m = new Moment(this.desk, this.book, t, info, before, this.names);
    // The play on screen comes first, and whoever is named in that.
    if (was && this.plan?.m === was) this.names.expect([...this.plan.beats.map((b) => b.text), ...(was.heat >= 2 ? [this.plan.after, ...(this.plan.first?.turns ?? []).map((x) => x.text)] : [])], m.setting);

    // ---- Before the snap: nothing here knows how it comes out. ----
    const last = log.at(-1);
    const turned = was !== null && was.period !== m.period;
    let open: Turn[] = [];
    if (turned) {
      open = newQuarter(m, this.key);
      if (m.period === 3) for (const x of this.threads.filter((x) => this.teased.has(x.key)).slice(this.key ? -1 : -3)) if (!this.key || x.key === "call") open.push(...(x.half?.(m) ?? []));
    } else if (this.key && was?.rec) open = recap(m, was.rec, log.filter((r) => r.index > was.info.index));
    open = this.named(open, m.setting);
    const newDrive = !!last && (last.team !== m.o || !last.downs || last.turnover);
    let clock = this.alone || (this.key && !m.late) ? "" : clockCall(m, this.clocks, this.plays - this.clockSaid);
    // How many timeouts there are is news once.
    const outs = /, (\w+ timeouts?) for ([^,]+)\.$/.exec(clock);
    if (outs && this.outs.has(outs[0])) clock = clock.replace(outs[0], ".");
    else if (outs) this.outs.add(outs[0]);
    const beats: Beat[] = [];
    // Somebody new is throwing it: that can't go by.
    const qb = m.man(5);
    const fresh = !m.kick && m.downs && qb?.group === "QB" && !this.alone && qb.id !== this.passers[m.o] ? this.passers[m.o] : -1;
    if (!m.kick && m.downs && qb?.group === "QB") this.passers[m.o] = qb.id;
    const old = this.desk.men.get(fresh);
    const lead = (open.length && !this.key) || this.alone ? null : setup(m, { key: this.key, newDrive, clock });
    if (old && qb) {
      const city = m.offense.city;
      const text = this.names.fill(t.say("new-qb", [`New quarterback for ${city}. It's ${qb.name}, in for ${old.last}.`, `And ${qb.name} is in at quarterback for ${city}, in place of ${old.last}.`, `There's a change at quarterback. ${qb.name} is in, and ${old.last} is out, for ${city}.`]), m.setting);
      this.names.note(text, m.setting);
      beats.push({ tick: -PRE_SNAP, text, energy: 0.4, pri: 2, late: 3 });
    } else if (lead) {
      lead.text = this.names.fill(lead.text, m.setting);
      this.names.note(lead.text, m.setting);
      beats.push(lead);
      if (clock) this.clockSaid = this.plays;
    }
    let tip: Plan["tip"] = null;
    if (!this.key && !this.alone && !lead && !open.length) {
      const idea = this.best(tips(m))[0] as (Idea & { tip?: Tip }) | undefined;
      if (idea && (idea.score >= 62 || t.chance(0.22))) {
        const turn = this.named(idea.make(), m.setting)[0];
        tip = { beat: { tick: -PRE_SNAP + 4, text: turn.text, energy: turn.energy ?? 0.3, pri: 1, late: 0.3 }, key: idea.key, tip: idea.tip ?? null, after: null };
      }
    }

    // ---- From here it does. ----
    m.events = c.log.events;
    m.result = resultOf(c.log);
    m.rec = record;
    m.after = after;
    m.fourth = c.fourth;
    m.heat = heatOf(m);
    m.alone = this.alone;
    this.book.after(info.index, [...log, record], after);
    this.see(m);
    const call = script(m, m.heat as Heat);
    // Collinsworth hasn't the time for it in key moments.
    const lost = this.key && !this.alone && m.result.outcome === "FumbleLost" ? m.man(m.last("Fumble")?.carrier) : undefined;
    const drops = lost ? this.book.recall(lost.id, "fumble", info.index).length + 1 : 0;
    if (lost && drops >= 2 && !call.after) call.after = `That's ${count(drops)} fumbles now for ${lost.last}.`;
    const sealed = this.sealed || this.alone ? "" : clinch(m);
    if (sealed) {
      this.sealed = true;
      call.after = sealed;
      call.energy = 0.75;
    }
    // Some of them nobody needs told.
    if (m.heat > 0 || !t.chance(0.3)) beats.push(...call.beats);
    beats.sort((a, z) => a.tick - z.tick);
    const plan: Plan = { m, end: m.result.ticks, open, beats, tip, after: call.after && this.named([{ who: 0, text: call.after }], m.setting)[0].text, energy: call.energy, tag: null, injury: this.named(this.injury(m, before, after), m.setting), first: null, second: null, sealed: !!sealed, done: false };
    if (isTry(record) && m.heat < 2) return plan;
    const found = this.alone ? null : tagOf(m);
    // Nobody's counting tackles with the game on the line.
    const tag = found?.key.endsWith(":tackles") && m.late && m.clock <= 240 ? null : found;
    plan.tag = tag && { ...tag, text: this.named([{ who: 0, text: tag.text }], m.setting)[0].text };
    if (this.key && m.heat < 2) return plan;
    if (tip?.tip) {
      const said = reading(m, tip.tip).find((i) => i.key.startsWith("tip"));
      tip.after = said && m.heat < 3 ? this.named(said.make(), m.setting) : null;
    }
    // A dull play may go by without its call, and then they've still to be named.
    const at: Setting = m.heat >= 1 ? m.setting : { ...m.setting, here: new Set() };
    const star = m.man(m.result.carrier) ?? m.man(m.result.target);
    const ideas = (this.alone
      ? [...whyBest(m), ...reading(m, null), ...(star ? profile(m, star).filter((i) => !/^(last|honor):/.test(i.key)) : [])]
      : [...reading(m, null), ...trends(m), ...playingFor(m), ...this.watching(m)]
    ).filter((i) => (!this.key || EXPLAINS.test(i.key)) && (!isTry(record) || /^(coach|back)/.test(i.key)));
    // Nobody talks up a man who has just been helped off.
    const down = after.injuries.slice(before.injuries.length).map((x) => x.id);
    const hurting = (c: Chosen | null) => (c && down.length && this.names.ids(c.turns.map((x) => x.text).join(" ")).some((id) => down.includes(id)) ? null : c);
    plan.first = hurting(this.choose(ideas, [this.plan?.first?.key, this.plan?.second?.key], at));
    if (plan.first && m.heat >= 2 && !this.key) plan.second = hurting(this.choose(ideas, [plan.first.key, this.plan?.first?.key, this.plan?.second?.key], at));
    if (plan.first?.key.startsWith("thread:reach") && plan.second?.key.startsWith("season")) plan.second = null;
    // One of them gives a number, not both.
    if (plan.tag && plan.first && (/^(day|season|sofar|sacks|tackles|line|breakup)/.test(plan.first.key) || this.heard([{ who: 0, text: plan.tag.text }], this.numbers(plan.first.turns)))) plan.tag = null;
    return plan;
  }

  /** The stories they're following, when a play is part of one. */
  private watching(m: Moment): Idea[] {
    return this.threads
      .filter((x) => this.teased.has(x.key) && x.watch)
      .flatMap((x) => {
        const w = x.watch!(m);
        return w ? [{ key: `thread:${x.key}`, again: 5, ...w }] : [];
      });
  }

  /** What only watching a play tells, for the patterns (`insights`). */
  private see(m: Moment) {
    const r = m.result!;
    if (m.kick || !m.downs || (r.kind !== "Pass" && r.kind !== "Run")) return;
    const cover = m.info.coverage.split(",")[0];
    const thrown = m.last("Throw");
    this.book.seen.push({
      play: m.info.index,
      team: m.o,
      pass: r.kind === "Pass" && !r.scramble,
      complete: r.kind === "Pass" && !["Incomplete", "Interception", "Sack"].includes(r.outcome),
      yards: r.yards,
      half: m.period <= 2 ? 1 : 2,
      air: r.air_yards,
      yac: r.yac,
      held: r.time_to_throw,
      runner: r.kind === "Run" || r.scramble ? (m.man(r.carrier)?.id ?? null) : null,
      clean: r.contact_x === null ? null : Math.max(0, Math.min(r.yards, r.contact_x)),
      broken: m.broken.length,
      pressured: r.pressure !== null || r.outcome === "Sack",
      blitz: r.pass_rushers >= 5,
      odds: caughtOdds(m),
      passer: thrown ? (m.passer?.id ?? null) : null,
      placed: thrown && !r.throwaway ? String(thrown.placement ?? "") || null : null,
      deep: thrown ? Number(thrown.x) - m.info.los_x : null,
      man: ["Cover 0", "Cover 1", "Cover 2 Man", "Cover 1 Bracket", "Safety Blitz"].includes(cover),
    });
  }

  /** The best of some ideas, best first, with a little chance in it, and none that's used up. */
  private best(ideas: Idea[]): Idea[] {
    const splits = [...this.told.keys()].filter((k) => SPLIT.test(k)).length;
    return ideas
      .filter((i) => {
        if (splits >= SPLITS && SPLIT.test(i.key)) return false;
        if (SELDOM.test(i.key) && this.talk.since(i.key.split(":")[0]) < SELDOM_GAMES) return false;
        // He doesn't change his mind about a man from one play to the next.
        const mind = i.tone && this.minds.get(i.tone.id);
        if (mind && mind.good !== i.tone!.good && this.plays - mind.at < MIND) return false;
        const last = this.told.get(i.key);
        return last === undefined || (i.again !== undefined && this.plays - last >= i.again);
      })
      .map((i) => ({ ...i, score: i.score + 9 * this.talk.rand() }))
      .sort((a, z) => z.score - a.score);
  }
  private choose(ideas: Idea[], not: (string | undefined)[], at: Setting): Chosen | null {
    const topic = (k: string) => k.split(":").slice(0, k.startsWith("thread") ? 2 : 1).join(":");
    const used = not.filter((k): k is string => !!k).map(topic);
    for (const i of this.best(ideas).slice(0, 14)) {
      if (used.includes(topic(i.key))) continue;
      const here = new Set(at.here);
      let turns = this.named(i.make().filter((t) => t.text), { ...at, here });
      // If they said it a game or two ago, there may be another way to put it, or something else to say.
      const old = () => this.chunks(turns).some((c) => c.who === 1 && this.talk.recent(this.shape(c.text)));
      if (old()) turns = this.named(i.make().filter((t) => t.text), { ...at, here });
      if (old()) continue;
      // Nothing of any length is said twice in a game.
      if (!turns.length || this.chunks(turns).some((c) => (c.who === 1 ? this.stale(c.text) : c.text.split(" ").length > 4 && this.spoken.has(this.shape(c.text)))) || (!/^(day|thread)/.test(i.key) && this.heard(turns))) continue;
      if (this.key) {
        turns = this.brief(turns);
        const fits = (ts: Turn[]) => ts.reduce((n, t) => n + spokenFor(t.text) / 1.1, 0) <= (this.alone ? CLIP_LONGEST : KEY_LONGEST);
        if (!turns.length) continue;
        while (turns.length > 1 && !fits(turns)) turns = turns.slice(0, -1);
        if (!fits(turns) || turns.at(-1)!.text.endsWith("?")) continue;
      }
      for (const id of here) at.here.add(id);
      return { key: i.key, score: i.score, again: i.again, whole: i.whole, tone: i.tone, turns };
    }
    return null;
  }
  /** As much of what he'd say as there's time for between two key moments: the first sentence or two. */
  private brief(turns: Turn[]): Turn[] {
    const [first] = turns;
    if (first.who === 0) return turns;
    const all = sentences(first.text);
    let n = all.length;
    while (n > 1 && (spokenFor(all.slice(0, n).join(" ")) / 1.1 > (this.alone ? CLIP_LONGEST : KEY_LONGEST) || all[n - 1].endsWith("?"))) n--;
    const text = all.slice(0, n).join(" ");
    // Half a thought isn't worth it.
    return n < all.length && (spokenFor(text) < 1.9 || STUB.test(text)) ? [] : [{ ...first, text }];
  }

  /** Where the play on screen is: its stage, and the ticks since that stage began. Call it every tick. */
  step(stage: number, ticks: number) {
    const plan = this.plan;
    if (!plan || this.over) return;
    this.at = stage === STAGE.preSnap ? ticks - PRE_SNAP : stage === STAGE.live ? ticks : stage === STAGE.dead ? plan.end + ticks : this.at;
    while (this.beats.length && this.beats[0].tick <= this.at) {
      const beat = this.beats.shift()!;
      if (plan.tip && beat === plan.tip.beat) this.guess(plan);
      else if ((this.at - beat.tick) / HZ <= beat.late + 0.5) {
        // Something's happening: what was left to say about the last play is old.
        if (beat.pri >= 2 && beat.tick > 0 && !plan.m.kick && !(plan.m.rec && isTry(plan.m.rec))) this.talks = this.talks.filter((t) => t.kind === "story");
        this.cue(beat);
      }
    }
    if (stage === STAGE.dead && !plan.done) {
      plan.done = true;
      this.ended(plan);
    }
  }
  private guess(plan: Plan) {
    const { beat, key } = plan.tip!;
    if (this.now || this.talks.length || this.length({ who: 1, text: beat.text, energy: beat.energy }) > this.room()) return;
    this.tipped = true;
    this.told.set(key, this.plays);
    this.cue(beat, 1);
  }

  /** The ball carrier's progress, each tick: `toGoal` yards to go, `gone` past the line, and his speed, yd/s. */
  running(slot: number, toGoal: number, gone: number, speed: number) {
    const m = this.plan?.m;
    this.top = Math.max(this.top, speed);
    if (!m || this.over || (this.now && !this.now.talk)) return;
    // The catch comes first.
    if (this.beats.some((b) => b.tick - this.at < (b.tick < this.plan!.end ? 0.8 : m.result?.outcome === "Touchdown" ? 0 : 0.5) * HZ)) return;
    const beat = openField(m, slot, toGoal, gone, this.marks);
    if (beat) this.cue(beat);
  }

  /** The play on screen is over: what there is to say about it. */
  private ended(plan: Plan) {
    const { m } = plan;
    const first = this.still(plan.first);
    const second = this.still(plan.second);
    const heat = m.heat;
    const r = m.result!;
    const turns: Turn[] = [];
    const after: Turn[] = plan.after ? [{ who: 0, text: plan.after, energy: plan.energy }] : [];
    turns.push(...after, ...plan.injury);
    // His day, where there's a place for it: not on top of a score, or of everything else.
    const tag = plan.tag && m.rec!.score.join() === m.rec!.before.join() && !plan.injury.length && this.plays - this.tagSaid >= TAGS_APART && this.plays - (this.told.get(plan.tag.key) ?? -99) >= 4 && this.talk.chance(plan.tag.worth * (this.key ? 0.5 : 1)) && !this.heard([{ who: 0, text: plan.tag.text }]) ? plan.tag : null;
    const count = (): Turn[] => {
      if (!tag) return [];
      this.told.set(tag.key, this.plays);
      this.tagSaid = this.plays;
      for (const x of this.numbers([{ who: 0, text: tag.text }])) this.figures.add(x);
      return [{ who: 0, text: tag.text, energy: 0.3 }];
    };
    const mph = (this.top * 3600) / 1760;
    const sprint = mph >= SPRINT && mph > this.fastest && !plan.injury.length && m.rec!.yards >= 20 && !m.rec!.turnover && this.plays - (this.told.get("speed") ?? -99) >= 25;
    const tip = this.tipped && plan.tip?.after ? plan.tip.after : null;
    const pace = Math.max(1, this.speed);
    const quiet = this.clock - Math.max(this.lastTalk, this.restUntil - 3);

    if (this.key) {
      this.talks = [];
      const from = (heat >= 3 && !this.alone ? 0.7 : 0.3) / pace;
      // One of them, if there's time before the next one gets going: Michaels when it's a score, mostly.
      const mine = this.chunks(first?.turns ?? []).reduce((n, c) => n + this.length(c) + TURN, from);
      const scored = m.rec!.score.join() !== m.rec!.before.join();
      const apart = this.clock - this.lastTalk >= KEY_APART;
      if (first && (apart || this.alone) && mine <= this.room() && !plan.injury.length && (this.alone || !scored || r.outcome === "Safety" || m.rec!.turnover || this.talk.chance(0.55))) return this.start("play", "play", first.turns, { from, until: 6, big: heat >= 3, onstart: () => this.use(first) });
      return this.start("play", "play", turns.length || heat < 2 ? turns : count(), { from, until: scored ? 4 : 2.5 });
    }
    // The clock's running out on it, and they're taking a knee.
    if (this.sealed && !plan.sealed && r.kind === "Kneel") return;
    // The score before the try is what there is to talk about.
    const owed = (isTry(m.rec!) || (m.kick !== null && /^(Kickoff|Onside)/.test(m.kick) && m.rec!.score.join() === m.rec!.before.join() && !m.rec!.turnover)) && !plan.injury.length ? this.talks.find((t) => t.kind === "play" && t.big && t.at === 0 && t.chunks.some((c) => c.who === 1)) : undefined;
    if (owed && heat < 3) {
      owed.from = Math.max(owed.from, this.clock + 0.45 / pace);
      owed.until = this.clock + 9;
      return;
    }
    if (heat >= 2 || tip || plan.injury.length || plan.sealed) {
      // It changes the subject, but a story can wait.
      // A man down doesn't stop a sentence half made.
      const going = heat < 2 && !tip && this.underway ? this.talks[0] : null;
      // And what came before something big isn't worth going back to.
      this.talks = this.talks.filter((t) => t === going || (t.kind === "story" && !t.dated && !t.whole && t.at < t.chunks.length && (heat < 3 || t.at === 0) && !plan.sealed));
      const victory = plan.sealed && heat < 3;
      const chosen = tip || sprint || victory ? null : first;
      if (!after.length || r.outcome === "Sack") turns.push(...count());
      if (victory) turns.push({ who: 1, text: this.talk.say("victory", [`That's the best play in football, Al. You take the snap, and you kneel down.`, `The prettiest formation there is. Nobody gets hurt, and everybody goes home happy.`, `Now just hold on to it. Both hands. That's all you have to do.`]), energy: 0.45 });
      else if (tip) turns.push(...tip);
      else if (sprint) {
        this.told.set("speed", this.plays);
        this.fastest = mph;
        turns.push(...this.named(clocked(m, mph), m.setting));
      } else if (chosen) turns.push(...chosen.turns);
      this.start("play", "play", turns, { from: (heat >= 3 ? 1.2 : heat >= 2 ? 0.45 : 0.15) / pace, until: going ? 12 : heat >= 3 ? 9 : 6, ahead: !going, big: heat >= 3, onstart: () => chosen && this.use(chosen) });
      if (second && heat >= 3 && !tip) {
        this.start("more", "play", second.turns, { until: 12, onstart: () => this.use(second) });
      }
      return;
    }
    if (this.talks.some((t) => t.at < t.chunks.length)) return;
    if (first && first.score >= BAR - EASE * quiet && this.clock >= this.restUntil) return this.start("play", "play", [...(first.score < 74 ? count() : []), ...first.turns], { until: 4, onstart: () => this.use(first) });
    if (tag) this.start("play", "play", count(), { until: 1.6 });
    // Nothing much is going on: a story they haven't got to, or something else worth knowing.
    const coming = this.next?.m ?? m;
    const story = this.threads.find((x) => !this.teased.has(x.key) && (!x.ok || x.ok(coming)));
    if (quiet < 6) return;
    if (story && m.period <= 2 && this.plays - this.storyAt >= 9) {
      this.storyAt = this.plays;
      return this.tease(story);
    }
    if (m.late || m.twoMinute) return;
    const chat = this.choose(chats(m), [this.lastChat], { play: this.playing, here: new Set(), coming: new Set() });
    if (!chat) return;
    this.start("chat", "story", chat.turns, {
      until: 12,
      whole: chat.whole,
      onstart: () => {
        this.use(chat);
        this.lastChat = chat.key;
      },
    });
  }
  private use(c: Chosen) {
    if (SELDOM.test(c.key)) this.talk.story(c.key.split(":")[0]);
    this.told.set(c.key, this.plays);
    if (c.tone) this.minds.set(c.tone.id, { good: c.tone.good, at: this.plays });
    for (const x of this.numbers(c.turns)) this.figures.add(x);
  }
  /** An idea chosen a play ago, if it hasn't been used since. */
  private still(c: Chosen | null): Chosen | null {
    return c && (c.again === undefined ? !this.told.has(c.key) : this.plays - (this.told.get(c.key) ?? -1e9) >= c.again) ? c : null;
  }

  /** Who's down, and who has to play now. */
  private injury(m: Moment, before: Box, after: Box): Turn[] {
    const turns: Turn[] = [];
    const fresh: Injury[] = after.injuries.slice(before.injuries.length);
    for (const i of fresh) {
      const p = this.desk.men.get(i.id);
      const side = m.side(i.team);
      // What they were following him for is over.
      const done = this.threads.filter((x) => x.key !== "call" && x.who?.includes(i.id)).map((x) => x.key);
      this.threads = this.threads.filter((x) => !done.includes(x.key));
      this.talks = this.talks.filter((x) => x.at > 0 || !done.includes(x.key));
      if (!p || !side.starters.has(p.id) || turns.length) continue;
      turns.push({ who: 0, text: hurt(m, p, i.weeks), energy: 0.1 });
      const gone = new Set(after.injuries.map((x) => x.id));
      const next = (side.depth.order[p.group] ?? []).map((id) => this.desk.men.get(id)).find((x) => x && x.id !== p.id && x.out === 0 && !gone.has(x.id) && !side.starters.has(x.id));
      // A new quarterback is news by himself.
      if (next && p.group === "QB" && (this.passers[i.team === 0 ? 0 : 1] = next.id)) turns[0].text += ` So it's ${next.name} at quarterback for ${side.city}.`;
      if (this.key) continue;
      // With the game all but over, it's only him that matters.
      const text = next && !(m.period >= 4 && m.clock <= 150)
        ? this.talk.say("next-man", [
            `You hate to see it. ${next.name} is the next man in, and it's a big job all of a sudden.`,
            /^(OT|OG|C|OL|CB|S)$/.test(p.group) && `That's the part of this game nobody likes. So now it's ${next.name}, and they're going to go right after him.`,
            `You just hope he's all right. ${next.name} is going to have to grow up in a hurry.`,
            `And that changes what ${side.city} can do. You're going to see ${next.name} now, and a lot of help for ${next.name}.`,
          ])
        : this.talk.say("hurt-c", [`You just hope he's all right.`, `You hate to see it.`]);
      const pick = this.threads.some((x) => x.key === "call" && x.who?.includes(i.id) && this.teased.has(x.key));
      turns.push({ who: 1, text: pick ? `That's the man I picked tonight. Forget the pick. I just hope he's all right.` : text, energy: 0.1 });
      // And now he's one to follow.
      if (next && !this.threads.some((x) => x.key === `sub:${next.id}`)) {
        const story = fillIn(this.talk, p, next);
        this.threads.unshift(story);
        this.teased.add(story.key);
      }
    }
    return turns;
  }

  /** The coach has a decision to make: what the analyst would do. */
  asked(d: Decision) {
    if (!this.plan || this.over) return;
    const turns = advice(this.talk, d);
    if (!turns.length) return;
    this.stop();
    this.beats = [];
    this.next = null;
    this.talks = this.talks.filter((t) => t.kind === "story");
    this.start("advice", "play", turns, { until: 4, ahead: true });
  }

  /** What to say over the last play shown again; `watchAgain` says it, once the view has moved. */
  again(): Turn[] {
    return this.plan?.done ? rewatch(this.plan.m) : [];
  }
  watchAgain(turns: Turn[]) {
    this.hush();
    this.start("again", "play", turns, { until: 4 });
  }

  /** The watcher skipped ahead: whatever they were saying is old. */
  skipped() {
    this.hush();
    this.plan = null;
    this.next = null;
    this.beats = [];
  }

  /** The final whistle. */
  final(log: Rec[], box: Box, info: PlayInfo) {
    if (this.over) return;
    this.book.upTo(Infinity, log, box);
    const m = new Moment(this.desk, this.book, this.talk, info, box, this.names);
    const s = log.at(-1)?.score ?? [0, 0];
    const won = s[0] === s[1] ? -1 : s[0] > s[1] ? 0 : 1;
    const told = this.threads.filter((x) => this.teased.has(x.key) && x.close);
    const ends = told.map((x) => x.close!(m, won)).filter((x): x is Turn[] => !!x);
    // His prediction is the last thing settled.
    const close = this.key ? ends.slice(-1) : ends.slice(-3);
    this.talks = [];
    // How the last play came out, if he was still on his way to it.
    const last = this.pending?.beat;
    const result: Turn[] = last && last.tick > 0 && last.pri >= 2 && last.late >= RESULT ? [{ who: 0, text: last.text, energy: last.energy }] : [];
    this.pending = null;
    // He finishes his sentence, if he's nearly there.
    if (this.now?.talk && this.now.started + this.now.lasts - this.clock > 6) this.stop();
    this.over = true;
    // By name first, or a line they've used can't be told from a new one.
    const lines = this.named(signOff(this.desk, this.book, m, close.flat(), this.key), { play: this.playing, here: new Set(), coming: new Set() });
    this.start("end", "story", [...result, ...lines.filter((x) => x.who === 0 || !this.chunks([x]).some((c) => this.talk.recent(this.shape(c.text))))]);
    this.restUntil = 0;
  }

  // ---- A play from the past ----

  /** One play by itself, out of the list of the best (`replays`). */
  clip(c: Coming, place: { rank: number; of: "week" | "season" }) {
    this.alone = true;
    const plan = this.write(c, [], null);
    this.plan = plan;
    this.beats = [...plan.beats];
    // Its number comes first, whatever else there's time for.
    const time = ((plan.beats.find((b) => b.pri >= 2)?.tick ?? 99) + PRE_SNAP) / HZ - 0.2;
    const turn = clipOpen(plan.m, this.talk, place, time);
    const text = this.names.fill(turn.text, plan.m.setting, 1);
    this.pending = { beat: { tick: 0, text, energy: turn.energy ?? 0.3, pri: 2, late: 1 }, who: 0, until: this.clock + 1 };
  }
}
