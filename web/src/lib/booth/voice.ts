// The booth's voices: the browser's own speech (`speechSynthesis`), with
// nothing to load. Only the British ones are offered, and, where a browser
// has them (Edge, Safari), the lifelike ones; the plain American ones sound
// like a phone menu. A browser with neither offers all its English voices.
//
// Voices differ a lot in pace, so each one's is measured as it speaks and
// its rate is set to match what the booth planned for (`spokenFor`). How
// long it takes to get going is measured too, and the booth is told
// (`lasts`), so that nobody starts what he can't finish. These voices hardly
// move their pitch: each line gets one of its own. Some are online ones: the
// browser sends the text of the lines to whoever made it, to be read.
//
// With the sound muted, no voices, or captions only, a line just takes as
// long as it would take to say, so the game's pacing doesn't change.

import { sound } from "../audio";
import type { Line, Voice } from "./booth.ts";
import type { Memory } from "./threads.ts";
import { PhraseBook, forVoice, sentences, spokenFor, type Who } from "./words.ts";

export type BoothPrefs = {
  /** Heard, captioned only, or nobody in the booth. */
  mode: "voice" | "captions" | "off";
  /** What's heard is captioned as well. */
  captions: boolean;
  /** Each commentator's voice by name; "" for the best there is. */
  voices: [string, string];
};

const KEY = "fm-sim-booth";
const DEFAULTS: BoothPrefs = { mode: "voice", captions: true, voices: ["", ""] };

export function loadBooth(): BoothPrefs {
  forget();
  try {
    return { ...DEFAULTS, ...(JSON.parse(localStorage.getItem(KEY) ?? "null") as Partial<BoothPrefs> | null) };
  } catch {
    return structuredClone(DEFAULTS);
  }
}
export function saveBooth(p: BoothPrefs) {
  try {
    localStorage.setItem(KEY, JSON.stringify(p));
  } catch {
    // Not saved; it still applies now.
  }
}
/** Lines are shown as they're said: always, if there's no voice to say them. */
export const captioned = (p: BoothPrefs): boolean => p.mode === "captions" || (p.mode === "voice" && (p.captions || !castVoices(p.voices)[0]));

/** An earlier version could download voices (400 MB): whoever did gets the room back. */
function forget() {
  try {
    if (localStorage.getItem("fm-sim-voices-on") === null) return;
    localStorage.removeItem("fm-sim-voices-on");
    void caches.delete("fm-sim-voices-1");
  } catch {
    // No storage, so nothing stored.
  }
}

const MEMORY = "fm-sim-booth-memory";
/** How Collinsworth's predictions have gone, over all the games watched. */
export function loadMemory(): Memory {
  try {
    const m = JSON.parse(localStorage.getItem(MEMORY) ?? "null") as Partial<Memory> | null;
    return { right: Number(m?.right) || 0, wrong: Number(m?.wrong) || 0 };
  } catch {
    return { right: 0, wrong: 0 };
  }
}
export function saveMemory(m: Memory) {
  try {
    localStorage.setItem(MEMORY, JSON.stringify(m));
  } catch {
    // He'll have forgotten by the next game.
  }
}

/** What the two of them have said lately, over everything watched in a visit. */
export const phrases = new PhraseBook();
const PHRASES = "fm-sim-booth-phrases";
try {
  const saved = localStorage.getItem(PHRASES);
  if (saved) phrases.load(saved);
} catch {
  // They start afresh.
}
export function savePhrases() {
  try {
    localStorage.setItem(PHRASES, phrases.save());
  } catch {
    // They'll repeat themselves sooner.
  }
}

/** Names of men's voices on Windows, Edge, macOS and Android, which suit the two of them best. */
const MEN = /\b(Andrew|Brian|Guy|Christopher|Eric|Roger|Steffan|Davis|Tony|Jason|Ryan|William|Liam|David|Mark|George|James|Alex|Tom|Thomas|Aaron|Evan|Nathan|Daniel|Oliver|Arthur|Fred|Reed|Eddy|Rocko|Male)\b/i;
/** Joke voices macOS lists beside the real ones. */
const NOVELTY = /\b(Albert|Bad News|Bahh|Bells|Boing|Bubbles|Cellos|Good News|Jester|Organ|Superstar|Trinoids|Whisper|Wobble|Zarvox|Deranged|Hysterical|Junior|Ralph|Grandma|Grandpa)\b/i;
const LIFELIKE = /Natural|Neural|Premium|Enhanced|Siri/i;
const lang = (v: SpeechSynthesisVoice) => v.lang.replace("_", "-");
const british = (v: SpeechSynthesisVoice) => /^en-GB/i.test(lang(v));
const worth = (v: SpeechSynthesisVoice): number =>
  (LIFELIKE.test(v.name) ? 60 : 0) +
  (british(v) ? 24 : 0) +
  (MEN.test(v.name) ? 20 : 0) +
  (/^Google/.test(v.name) ? 4 : 0) +
  // Of the lifelike ones, the Americans sound like a broadcast.
  (/^en-US/i.test(lang(v)) && LIFELIKE.test(v.name) ? 26 : 0) -
  (/Multilingual/i.test(v.name) ? 1 : 0);
/** The least a voice is worth for Collinsworth to have it, and not share Michaels' at a pitch of his own. */
const GOOD = 44;

/** The voices to choose from, best first (they load a little after the page). */
export function boothVoices(): SpeechSynthesisVoice[] {
  if (typeof speechSynthesis === "undefined") return [];
  const all = speechSynthesis
    .getVoices()
    .filter((v) => /^en\b/i.test(lang(v)) && !NOVELTY.test(v.name))
    .sort((a, z) => worth(z) - worth(a) || a.name.localeCompare(z.name));
  const good = all.filter((v) => british(v) || LIFELIKE.test(v.name));
  return good.length ? good : all;
}

export function onVoices(f: () => void): () => void {
  if (typeof speechSynthesis === "undefined") return () => {};
  speechSynthesis.addEventListener("voiceschanged", f);
  return () => speechSynthesis.removeEventListener("voiceschanged", f);
}

/** Who speaks for each of them: the one picked, or the best nobody else has. One good voice between them beats a good one and a bad one. */
export function castVoices(picked: [string, string]): [SpeechSynthesisVoice | null, SpeechSynthesisVoice | null] {
  const all = boothVoices();
  const named = picked.map((name) => all.find((v) => v.name === name) ?? null);
  const other = (taken: SpeechSynthesisVoice | null) => {
    const best = all.find((v) => v !== taken) ?? taken;
    return taken && best && worth(taken) >= GOOD && worth(best) < GOOD ? taken : best;
  };
  const first = named[0] ?? other(named[1]);
  return [first, named[1] ?? other(first)];
}

/** With only one voice to share, they're told apart by pitch. */
const PITCH = [1, 0.9];
const PITCH_SHARED = [1.12, 0.78];
/** A shout is this much higher and louder than a murmur. */
const LIFT = 0.42;
const QUIET = 0.7;
/** How far one line's pitch is from the next's, either way. */
const SWAY = 0.07;
/** How far a voice's pace is corrected. */
const PACE: [number, number] = [0.85, 1.35];
/** Before it's been measured, a voice is taken to need this long to start, s: here, or over the network. */
const LAG = { local: 0.1, online: 0.35 };
/** What's measured counts this much against what was thought. */
const LEARN = 0.35;

/** What's being said: by the browser, or by nobody (its caption gets its time). */
type Now = { done: () => void; /** For nobody: seconds to go. */ left: number; spoken?: SpeechSynthesisUtterance[] };
/** What a voice is like: the rate it needs to keep to the plan, how long a planned second still takes it then, and how long it takes to start, s. */
type Manner = { pace: number; drag: number; lag: number };
const manner = (v: SpeechSynthesisVoice | null): Manner => ({ pace: 1, drag: 1, lag: v?.localService === false ? LAG.online : LAG.local });

export class Speaker implements Voice {
  /** Says nothing aloud: captions, and the time they take. */
  silent = false;
  private cast: [SpeechSynthesisVoice | null, SpeechSynthesisVoice | null] = [null, null];
  private picked: [string, string] = ["", ""];
  private manners: [Manner, Manner] = [manner(null), manner(null)];
  /** Held here while it's said: a browser may drop an utterance nothing refers to. */
  private now: Now | null = null;
  private stop: () => void;
  private paused = false;

  constructor(prefs: BoothPrefs) {
    this.use(prefs);
    this.stop = onVoices(() => this.pick(this.picked));
  }

  use(prefs: BoothPrefs) {
    this.silent = prefs.mode !== "voice";
    this.pick(prefs.voices);
  }
  private pick(picked: [string, string]) {
    this.picked = picked;
    const was = this.cast;
    this.cast = castVoices(picked);
    for (const k of [0, 1]) if (this.cast[k]?.name !== was[k]?.name) this.manners[k] = manner(this.cast[k]);
  }

  private unheard(who: Who): boolean {
    return this.silent || sound.settings.muted || sound.settings.volume === 0 || !this.cast[who];
  }

  lasts(line: Line, rate: number): number {
    const planned = spokenFor(line.text) / rate;
    const { drag, lag } = this.manners[line.who];
    return this.unheard(line.who) ? planned : lag + planned * drag;
  }

  say(line: Line, rate: number, done: () => void) {
    const planned = spokenFor(line.text) / rate;
    if (this.unheard(line.who)) this.now = { left: planned, done };
    else this.speak(line, rate, planned, done);
  }

  private speak(line: Line, rate: number, planned: number, done: () => void) {
    const voice = this.cast[line.who]!;
    const mine = this.manners[line.who];
    const now: Now = { left: planned, done };
    this.now = now;
    const base = (this.cast[0] === this.cast[1] ? PITCH_SHARED : PITCH)[line.who] + LIFT * (line.energy - 0.3);
    // An online voice pauses for the network before each thing it's given, so it gets the whole line at once.
    const parts = voice.localService ? sentences(line.text) : [line.text];
    const asked = performance.now();
    let began = 0;
    let held = false;
    now.spoken = parts.map((text, k) => {
      const u = new SpeechSynthesisUtterance(forVoice(text));
      u.voice = voice;
      u.lang = voice.lang;
      // No two alike: a question goes up, and the last word on something comes down.
      const sway = ((text.length * 5) % 7) / 3 - 1;
      const turn = text.endsWith("?") ? 0.08 : k > 0 && k === parts.length - 1 && line.energy < 0.6 ? -0.06 : 0;
      u.pitch = Math.min(2, Math.max(0.5, base + SWAY * sway + turn));
      u.rate = Math.min(2, rate * mine.pace * (1 - 0.05 * sway));
      u.volume = Math.min(1, sound.settings.volume * (QUIET + (1 - QUIET) * line.energy) * 1.3);
      u.onstart = () => {
        began ||= performance.now();
        if (this.now === now) sound.talkOver(true);
      };
      u.onpause = () => (held = true);
      u.onerror = () => {
        // It couldn't be said (no permission to speak yet, no network): its caption still gets its time.
        if (this.now === now) this.now = { left: planned, done };
      };
      if (k === parts.length - 1)
        u.onend = () => {
          if (this.now !== now) return;
          if (began && !held) this.learn(mine, (began - asked) / 1000, (performance.now() - began) / 1000, planned);
          this.end();
        };
      return u;
    });
    for (const u of now.spoken) speechSynthesis.speak(u);
  }
  /** How a line compared with the plan, for next time. */
  private learn(mine: Manner, lag: number, took: number, planned: number) {
    mine.lag += LEARN * (Math.min(1.5, lag) - mine.lag);
    if (planned < 1) return;
    const off = took / planned;
    const was = mine.pace;
    if (planned > 1.5) mine.pace = Math.min(PACE[1], Math.max(PACE[0], was * (1 + 0.4 * (off - 1))));
    // What the new rate doesn't make up for.
    mine.drag += LEARN * (Math.min(1.6, Math.max(0.7, (off * was) / mine.pace)) - mine.drag);
  }

  private end() {
    const was = this.now;
    this.now = null;
    sound.talkOver(false);
    was?.done();
  }

  cut() {
    const was = this.now;
    this.now = null;
    sound.talkOver(false);
    if (was?.spoken) speechSynthesis.cancel();
  }

  /** Time passing, for the lines nobody hears. */
  tick(dt: number) {
    if (!this.now || this.now.spoken) return;
    this.now.left -= dt;
    if (this.now.left <= 0) this.end();
  }

  /** Stops in place, or goes on from there. */
  pause(on: boolean) {
    if (on === this.paused) return;
    this.paused = on;
    if (!this.now?.spoken) return;
    if (on) speechSynthesis.pause();
    else speechSynthesis.resume();
  }

  dispose() {
    this.stop();
    this.cut();
    // A paused browser voice stays paused for the next page otherwise.
    if (this.paused && typeof speechSynthesis !== "undefined") speechSynthesis.resume();
  }
}
