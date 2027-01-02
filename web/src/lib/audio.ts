// Game audio (Q4, R1), all synthesized with Web Audio: nothing is loaded.
// There's no music.
//
// - Effects: the snap (a low thud and a click), a catch (a short pop), a
//   hit (a noise burst with a thump, louder for big hits) and a kick (no
//   whistle).
// - Menus (`ui`): a soft tick for a button, a brighter two-note chime for a
//   primary action, a tab switch, a toggle, a card opening and closing.
//   App wires every button and form control to them, so screens don't call
//   them.
// - Crowd: hundreds of made-up voices (`crowd.ts`), never noise, which is
//   static however it's filtered, and never anybody shouting, which pulls
//   the ear off the game. There are two loops of them, a calm crowd and an
//   excited one, and the more is riding on the play the more of it is the
//   excited one (`excite`). All of it rings a little in the stands
//   (`ECHO`), and it only ever swells and settles: nothing jumps. The
//   crowd is the home team's. How loud it is before and during a play
//   (`mood`) comes from how much is riding on it (`stakes`, 0–1): 3rd and
//   4th down, the red zone and the goal line, the 4th quarter, and above
//   all the last minutes of a close game. With the home defense on the
//   field it makes the noise it can, to drown the snap count
//   (`DEFENSE_RISE` at the most); with the home offense it keeps down
//   (`OFFENSE_SHARE` of that). From `LOUD` up there's a second crowd's
//   worth of it under the first (`FULL`): a full house. A big play leaves a
//   buzz behind it, or a pall (`BUZZ`), which takes a few plays to go
//   (`BUZZ_LEFT` of it each play).
// - A play that's good for the home team swells it (`HOME_ROAR` × the size,
//   and more the more was riding on it); one that's good for the visitors
//   quiets it to `HUSH` of its rest, with a far smaller cheer from the
//   visiting fans (`AWAY_ROAR`). `hear` reads a play's events for both game
//   screens.
// - The crowd follows the play as it happens (`follow`, every tick): a
//   runner past the line with room in front of him builds it (fully at
//   `LIVE_GAIN` yards and `LIVE_ROOM` of room), a deep ball in the air holds
//   its breath (`LIVE_AIR` up to `LIVE_DEEP` yards downfield), a rusher
//   closing on the passer (within `LIVE_RUSH` yards) gets the defense's fans
//   going, and a takeaway return is all theirs. Good for the home team,
//   a second layer of it rises (`LIVE_ROAR` × that); good
//   for the visitors, the home crowd sinks (to `HUSH`) under a small
//   visiting cheer (`AWAY_ROAR`). It rises with `LIVE_RISE` and settles with
//   `LIVE_FALL` (time constants, s), so a long run swells all the way to
//   the touchdown, and the event reactions land on top of it.
// - While a commentator is talking (`talkOver`) the crowd sits at
//   `UNDER_TALK` of itself, so he's heard over it (`UNDER_ROAR` when it's at
//   its loudest).
//
// Volume and mute persist in localStorage. The context starts on the first
// user gesture (`unlock`), as browsers require.

import type { Kind } from "./crowd";
import { H, P, STAGE, type PlayEvent, type PlayInfo, type SimMeta } from "./sim";

const KEY = "fm-sim-audio";
const LEVEL = { snap: 0.5, catch: 0.35, hit: 0.55, kick: 0.5, ui: 0.18 };
const CROWD_REST = 0.07;
const HOME_DEFENSE = 0.105;
const DEFENSE_RISE = 0.27;
const OFFENSE_SHARE = 0.3;
const CROWD_MAX = 0.4;
const LOUD = 0.42;
const FULL = 0.12;
const BUZZ = 0.5;
const BUZZ_LEFT = 0.6;
const HOME_ROAR = 0.26;
const AWAY_ROAR = 0.08;
const HUSH = 0.35;
const LIVE_ROAR = 0.16;
const LIVE_GAIN = 30;
const LIVE_ROOM = 8;
const LIVE_AIR = 0.45;
const LIVE_DEEP = 40;
const LIVE_RUSH = 3.5;
const LIVE_RISE = 0.6;
const LIVE_FALL = 1.2;
/** How soon a reaction gets going (a time constant, s): it's a lot of people, and they don't all see it at once. */
const REACT_RISE = 0.4;
/** The crowd's loops: samples a second (there's nothing high in them) and seconds. */
const LOOP = { rate: 24000, seconds: 14 };
/** How much of the crowd comes back off the stands, and how long that lasts, s. */
const ECHO = 0.18;
const ECHO_LASTS = 1.1;
const UNDER_TALK = 0.5;
const UNDER_ROAR = 0.62;

type Settings = { volume: number; muted: boolean };
export type UiSound = "click" | "confirm" | "tab" | "toggle" | "open" | "close";

/** What the crowd is watching: does the home team have the ball, the down (0 on kicks), the yards to the goal line, the quarter and the seconds left in it, and the home team's lead. */
export type CrowdMood = { homeOffense: boolean; down: number; toGoal: number; period: number; clock: number; margin: number };

/** How much is riding on a play, 0–1. */
function stakes(m: CrowdMood): number {
  const behind = Math.abs(m.margin);
  const late = m.period >= 4;
  let s = [0.08, 0, 0.06, 0.36, 0.58][m.down] ?? 0;
  if (m.down > 0 && m.toGoal <= 20) s += m.toGoal <= 5 ? 0.24 : 0.14;
  if (late) s += 0.08;
  if (late && behind <= 8) s += m.clock <= 120 || m.period > 4 ? 0.42 : m.clock <= 300 ? 0.3 : 0.14;
  if (m.period === 2 && m.clock <= 120) s += 0.08;
  // It's been decided, and they know it.
  if (behind > 16 && m.period >= 3) s *= late ? 0.35 : 0.6;
  return Math.min(1, s);
}

/** What a play's events mean for the crowd: does the home team have the ball, and each on-field slot's team (0 home, 1 away). */
export type PlayView = { homeOffense: boolean; teamOf: (slot: number) => number | undefined };

class Sound {
  private ctx: AudioContext | null = null;
  private master: GainNode | null = null;
  /** The whole crowd, under the commentary (`talkOver`). */
  private stands: GainNode | null = null;
  private crowdGain: GainNode | null = null;
  /** The home crowd's dip under a visitors' play, on the bed. */
  private duck: GainNode | null = null;
  /** The live layer (`follow`). */
  private liveGain: GainNode | null = null;
  private crowdSrcs: AudioBufferSourceNode[] = [];
  private liveTarget = [0, 1];
  private noise: AudioBuffer | null = null;
  private rest = CROWD_REST;
  /** The crowd's loops, once they're made, and whether there's a game waiting for them. */
  private loops: Partial<Record<Kind, AudioBuffer>> = {};
  private wanted = false;
  /** How much of the bed is calm, and how much excited. */
  private calm: GainNode | null = null;
  private excited: GainNode | null = null;
  /** And more of them, when it matters most. */
  private full: GainNode | null = null;
  /** What's riding on the play, and what the last few did to the home crowd (−1 to 1). */
  private tense = 0;
  private buzz = 0;
  settings: Settings = { volume: 0.7, muted: false };
  private listeners = new Set<() => void>();

  constructor() {
    try {
      const saved = JSON.parse(localStorage.getItem(KEY) ?? "null") as Partial<Settings> | null;
      if (saved) this.settings = { volume: saved.volume ?? this.settings.volume, muted: saved.muted ?? this.settings.muted };
    } catch {
      // Private mode or a bad value: keep the defaults.
    }
  }

  /** Call from a user gesture; later calls do nothing. */
  unlock() {
    if (this.ctx) {
      if (this.ctx.state === "suspended") void this.ctx.resume();
      return;
    }
    const Ctx = window.AudioContext;
    if (!Ctx) return;
    const ctx = new Ctx();
    this.ctx = ctx;
    this.master = ctx.createGain();
    this.master.connect(ctx.destination);
    this.stands = ctx.createGain();
    // So that one layer on top of another doesn't crackle.
    const limit = ctx.createDynamicsCompressor();
    limit.threshold.value = -14;
    limit.ratio.value = 3;
    limit.attack.value = 0.02;
    limit.release.value = 0.3;
    this.stands.connect(limit).connect(this.master);
    const echo = ctx.createConvolver();
    echo.buffer = this.echo(ctx);
    const back = ctx.createGain();
    back.gain.value = ECHO;
    this.stands.connect(echo).connect(back).connect(limit);
    this.apply();
    // Two seconds of white noise, shared by every noisy sound.
    const n = ctx.createBuffer(1, ctx.sampleRate * 2, ctx.sampleRate);
    const d = n.getChannelData(0);
    for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
    this.noise = n;
    const maker = new Worker(new URL("./crowd.worker.ts", import.meta.url), { type: "module" });
    maker.onmessage = ({ data }: MessageEvent<{ kind: Kind; left: Float32Array<ArrayBuffer>; right: Float32Array<ArrayBuffer> }>) => {
      const loop = ctx.createBuffer(2, data.left.length, LOOP.rate);
      loop.copyToChannel(data.left, 0);
      loop.copyToChannel(data.right, 1);
      this.loops[data.kind] = loop;
      if (!this.loops.murmur || !this.loops.buzz) return;
      maker.terminate();
      if (this.wanted) this.crowd(true);
    };
    maker.postMessage({ kinds: ["murmur", "buzz"] satisfies Kind[], ...LOOP });
  }

  /** What a stadium does to a voice: scattered returns, dying away, the high ones first. */
  private echo(ctx: AudioContext): AudioBuffer {
    const n = Math.round(ctx.sampleRate * ECHO_LASTS);
    const b = ctx.createBuffer(2, n, ctx.sampleRate);
    for (const ch of [0, 1]) {
      const d = b.getChannelData(ch);
      let dull = 0;
      for (let i = Math.round(0.02 * ctx.sampleRate); i < n; i++) {
        const x = i / n;
        dull += (Math.random() * 2 - 1 - dull) * (0.25 - 0.18 * x);
        d[i] = dull * Math.exp(-5 * x);
      }
    }
    return b;
  }

  onChange(f: () => void): () => void {
    this.listeners.add(f);
    return () => this.listeners.delete(f);
  }

  set(patch: Partial<Settings>) {
    this.settings = { ...this.settings, ...patch };
    try {
      localStorage.setItem(KEY, JSON.stringify(this.settings));
    } catch {
      // Not saved; it still applies now.
    }
    this.apply();
    this.listeners.forEach((f) => f());
  }

  private apply() {
    if (!this.master || !this.ctx) return;
    const v = this.settings.muted ? 0 : this.settings.volume;
    this.master.gain.setTargetAtTime(v, this.ctx.currentTime, 0.05);
  }

  private get live(): AudioContext | null {
    return this.ctx && this.master && !this.settings.muted ? this.ctx : null;
  }

  private env(ctx: AudioContext, peak: number, attack: number, decay: number, at = ctx.currentTime): GainNode {
    const g = ctx.createGain();
    g.gain.setValueAtTime(0.0001, at);
    g.gain.exponentialRampToValueAtTime(Math.max(peak, 0.0002), at + attack);
    g.gain.exponentialRampToValueAtTime(0.0001, at + attack + decay);
    g.connect(this.master!);
    return g;
  }

  private burst(ctx: AudioContext, filter: BiquadFilterType, freq: number, q: number, peak: number, decay: number) {
    const src = ctx.createBufferSource();
    src.buffer = this.noise;
    src.playbackRate.value = 0.8 + Math.random() * 0.4;
    const f = ctx.createBiquadFilter();
    f.type = filter;
    f.frequency.value = freq;
    f.Q.value = q;
    src.connect(f).connect(this.env(ctx, peak, 0.004, decay));
    src.start(ctx.currentTime, Math.random() * 1.5);
    src.stop(ctx.currentTime + decay + 0.05);
  }

  private thump(ctx: AudioContext, from: number, to: number, peak: number, decay: number) {
    const o = ctx.createOscillator();
    o.type = "sine";
    o.frequency.setValueAtTime(from, ctx.currentTime);
    o.frequency.exponentialRampToValueAtTime(to, ctx.currentTime + decay);
    o.connect(this.env(ctx, peak, 0.003, decay));
    o.start();
    o.stop(ctx.currentTime + decay + 0.05);
  }

  /** A short tone: a `type` wave from `freq` Hz gliding to `to`, `delay` s from now. */
  private tone(ctx: AudioContext, type: OscillatorType, freq: number, to: number, peak: number, decay: number, delay = 0) {
    const at = ctx.currentTime + delay;
    const o = ctx.createOscillator();
    o.type = type;
    o.frequency.setValueAtTime(freq, at);
    o.frequency.exponentialRampToValueAtTime(to, at + decay);
    const lp = ctx.createBiquadFilter();
    lp.type = "lowpass";
    lp.frequency.value = 3000;
    o.connect(lp).connect(this.env(ctx, peak, 0.004, decay, at));
    o.start(at);
    o.stop(at + decay + 0.05);
  }

  snap() {
    const ctx = this.live;
    if (!ctx) return;
    this.thump(ctx, 140, 60, LEVEL.snap, 0.12);
    this.burst(ctx, "highpass", 2500, 0.7, LEVEL.snap * 0.4, 0.03);
  }

  catch() {
    const ctx = this.live;
    if (!ctx) return;
    this.burst(ctx, "bandpass", 900, 2.5, LEVEL.catch, 0.06);
    this.thump(ctx, 320, 180, LEVEL.catch * 0.5, 0.05);
  }

  /** `power` 0–1: a wrap-up to a big hit. */
  hit(power = 0.5) {
    const ctx = this.live;
    if (!ctx) return;
    const p = 0.4 + 0.6 * Math.min(1, Math.max(0, power));
    this.thump(ctx, 110, 45, LEVEL.hit * p, 0.18);
    this.burst(ctx, "lowpass", 1400, 0.8, LEVEL.hit * p * 0.8, 0.1 + 0.08 * p);
  }

  kick() {
    const ctx = this.live;
    if (!ctx) return;
    this.thump(ctx, 220, 70, LEVEL.kick, 0.1);
    this.burst(ctx, "bandpass", 1600, 1.2, LEVEL.kick * 0.5, 0.04);
  }

  /** A menu sound. */
  ui(kind: UiSound) {
    const ctx = this.live;
    if (!ctx) return;
    const v = LEVEL.ui;
    switch (kind) {
      case "click":
        this.tone(ctx, "triangle", 1250, 900, v * 0.7, 0.045);
        break;
      case "confirm":
        this.tone(ctx, "triangle", 660, 660, v, 0.09);
        this.tone(ctx, "triangle", 990, 990, v, 0.16, 0.07);
        break;
      case "tab":
        this.tone(ctx, "sine", 520, 780, v * 0.8, 0.07);
        this.burst(ctx, "highpass", 4000, 0.7, v * 0.25, 0.02);
        break;
      case "toggle":
        this.tone(ctx, "square", 880, 880, v * 0.35, 0.03);
        break;
      case "open":
        this.burst(ctx, "bandpass", 1800, 1.5, v * 0.5, 0.12);
        this.tone(ctx, "sine", 400, 700, v * 0.6, 0.1);
        break;
      case "close":
        this.tone(ctx, "sine", 700, 380, v * 0.6, 0.09);
        break;
    }
  }

  /** The crowd on (a game is on screen) or off. */
  crowd(on: boolean) {
    this.wanted = on;
    const ctx = this.ctx;
    const { murmur, buzz } = this.loops;
    if (!ctx || !this.stands) return;
    if (on && !this.crowdGain && murmur && buzz) {
      const level = (gain: number, to: AudioNode): GainNode => {
        const g = ctx.createGain();
        g.gain.value = gain;
        g.connect(to);
        return g;
      };
      // Each from its own place in the loop and at its own pace, so that no two are saying the same thing.
      const people = (loop: AudioBuffer, rate: number, to: AudioNode) => {
        const src = ctx.createBufferSource();
        src.buffer = loop;
        src.loop = true;
        src.playbackRate.value = rate;
        src.connect(to);
        src.start(0, Math.random() * loop.duration);
        this.crowdSrcs.push(src);
      };
      this.duck = level(1, this.stands);
      this.crowdGain = level(0.0001, this.duck);
      this.crowdGain.gain.setTargetAtTime(this.rest, ctx.currentTime, 0.8);
      this.calm = level(1, this.crowdGain);
      this.excited = level(0.0001, this.crowdGain);
      // Under the bed's dip, too: a big play for the visitors silences all of it.
      this.full = level(0.0001, this.duck);
      this.liveGain = level(0.0001, this.stands);
      people(murmur, 1, this.calm);
      people(murmur, 0.93, this.calm);
      people(buzz, 1, this.excited);
      people(buzz, 0.94, this.excited);
      people(buzz, 1.05, this.full);
      people(buzz, 0.9, this.full);
      people(buzz, 0.97, this.liveGain);
      this.liveTarget = [0, 1];
      this.excite(this.tense, 0.8);
    } else if (!on && this.crowdGain) {
      for (const g of [this.crowdGain, this.full, this.liveGain]) {
        g?.gain.cancelScheduledValues(ctx.currentTime);
        g?.gain.setTargetAtTime(0.0001, ctx.currentTime, 0.3);
      }
      for (const src of this.crowdSrcs) src.stop(ctx.currentTime + 1.5);
      this.crowdSrcs = [];
      this.crowdGain = this.calm = this.excited = this.full = this.liveGain = this.duck = null;
      this.tense = 0;
      this.buzz = 0;
      this.rest = CROWD_REST;
    }
  }

  /** Somebody in the booth is talking (see the header). */
  talkOver(on: boolean) {
    if (this.ctx && this.stands) this.stands.gain.setTargetAtTime(on ? UNDER_TALK + (UNDER_ROAR - UNDER_TALK) * this.tense : 1, this.ctx.currentTime, on ? 0.12 : 0.4);
  }

  /** Sets how loud the crowd is for the next play (see the header). */
  mood(m: CrowdMood) {
    const s = stakes(m);
    this.buzz *= BUZZ_LEFT;
    // Their own offense they let hear itself think; but near the goal line, or at the end, nobody's sitting.
    this.tense = m.homeOffense ? s * OFFENSE_SHARE : s;
    const level = (m.homeOffense ? CROWD_REST : HOME_DEFENSE) + DEFENSE_RISE * Math.pow(this.tense, 1.2);
    this.rest = Math.min(CROWD_MAX, level * (1 + (this.buzz > 0 ? 0.6 : 0.45) * this.buzz));
    const ctx = this.ctx;
    if (!ctx || !this.crowdGain) return;
    // It builds as they line up.
    this.crowdGain.gain.setTargetAtTime(this.rest, ctx.currentTime + 0.2, 0.7);
    this.excite(this.tense * (1 + 0.3 * Math.min(0, this.buzz)), 0.8);
  }
  /** From calm to excited, and on to a full house, as far as `tense` takes it. */
  private excite(tense: number, over: number, at = this.ctx?.currentTime ?? 0) {
    const mix = Math.min(1, Math.max(0, 0.08 + 1.1 * tense)) * (Math.PI / 2);
    const loud = Math.pow(Math.min(1, Math.max(0, (tense - LOUD) / (1 - LOUD))), 1.1);
    for (const [g, level] of [
      [this.calm, 0.75 * Math.cos(mix)],
      [this.excited, 0.75 * Math.sin(mix)],
      [this.full, FULL * loud],
    ] as const) {
      g?.gain.cancelScheduledValues(at);
      g?.gain.setTargetAtTime(Math.max(level, 0.0001), at, over);
    }
  }

  /** A play good for one side (`size` 0–1): the home crowd swells, or hushes under the visitors' fans. */
  react(forHome: boolean, size: number) {
    const ctx = this.ctx;
    const g = this.crowdGain;
    if (!ctx || !g) return;
    const at = ctx.currentTime;
    const s = Math.min(1, Math.max(0, size));
    this.buzz = Math.min(1, Math.max(-1, this.buzz + (forHome ? BUZZ : -BUZZ) * s));
    g.gain.cancelScheduledValues(at);
    if (forHome) {
      g.gain.setTargetAtTime(this.rest + HOME_ROAR * s * (1 + 0.35 * this.tense), at, REACT_RISE);
      g.gain.setTargetAtTime(this.rest, at + 1.5 + 1.5 * s, 1.6);
      this.excite(Math.max(this.tense, 0.45 + 0.45 * s), REACT_RISE);
      this.excite(this.tense, 1.6, at + 1.5 + 1.5 * s);
    } else {
      this.excite(0, 0.5);
      this.excite(this.tense, 1.5, at + 2 + 2 * s);
      g.gain.setTargetAtTime(this.rest + AWAY_ROAR * s, at, REACT_RISE);
      g.gain.setTargetAtTime(this.rest * (1 - (1 - HUSH) * s), at + 0.5, 0.4);
      g.gain.setTargetAtTime(this.rest, at + 2 + 2 * s, 1.5);
    }
  }

  /** A home crowd let down: a short murmur, then a dip. */
  groan() {
    const ctx = this.ctx;
    const g = this.crowdGain;
    if (!ctx || !g) return;
    const at = ctx.currentTime;
    g.gain.cancelScheduledValues(at);
    g.gain.setTargetAtTime(this.rest * 1.3, at, 0.25);
    g.gain.setTargetAtTime(this.rest * 0.7, at + 0.5, 0.4);
    g.gain.setTargetAtTime(this.rest, at + 1.8, 1);
  }

  /** Sounds and crowd reactions for a play's new events. */
  hear(events: PlayEvent[], view: PlayView) {
    const home = view.homeOffense;
    const slot = (e: PlayEvent, key: string) => view.teamOf(Number(e[key]));
    for (const e of events) {
      switch (e.type) {
        case "Snap":
          this.snap();
          break;
        case "Catch":
        case "KickCatch":
          this.catch();
          break;
        case "Tackle":
          this.hit(0.5);
          break;
        case "Duel":
          if (e.result === "down" || e.result === "wrapped") this.hit(e.tech === "big hit" ? 1 : 0.6);
          break;
        case "Sack":
          this.hit(0.9);
          this.react(!home, 0.6);
          break;
        case "Fumble":
          this.hit(0.8);
          this.react(!home, 0.4);
          break;
        case "Recovery": {
          const t = slot(e, "player");
          if (t !== undefined) this.react(t === 0, 0.8);
          break;
        }
        case "Interception":
          this.react(!home, 1);
          break;
        case "Touchdown": {
          const t = slot(e, "carrier");
          this.react(t === undefined ? home : t === 0, 1);
          break;
        }
        case "Safety":
          this.react(!home, 0.8);
          break;
        case "FieldGoal":
          if (e.good) this.react(home, 0.6);
          else if (home) this.groan();
          else this.react(true, 0.6);
          break;
        case "Incomplete":
        case "Drop":
          if (home) this.groan();
          else this.react(true, 0.3);
          break;
        case "Kick":
          this.kick();
          break;
      }
    }
  }

  /** The live play, every tick (see the header). Pass `null` to let it settle (paused, or watching too fast to follow). */
  follow(s: Float32Array | null, meta: SimMeta) {
    const ctx = this.ctx;
    if (!ctx || !this.liveGain || !this.duck) return;
    const { forHome, level } = s ? excitement(s, meta) : { forHome: true, level: 0 };
    const target = forHome ? [LIVE_ROAR * level, 1] : [AWAY_ROAR * level, 1 - (1 - HUSH) * level];
    const [live, duck] = this.liveTarget;
    if (Math.abs(target[0] - live) < 0.005 && Math.abs(target[1] - duck) < 0.01) return;
    const at = ctx.currentTime;
    this.liveGain.gain.setTargetAtTime(Math.max(target[0], 0.0001), at, target[0] > live ? LIVE_RISE : LIVE_FALL);
    this.duck.gain.setTargetAtTime(target[1], at, target[1] < duck ? LIVE_RISE : LIVE_FALL);
    this.liveTarget = target;
  }
}

export const sound = new Sound();

/** What a play on screen is to the crowd. */
export function moodOf(info: PlayInfo): CrowdMood {
  const at = /at (?:(OWN|OPP) (\d+)|the 50)/.exec(info.situation);
  const yard = at?.[2] ? Number(at[2]) : 50;
  const [m, s] = info.clock.split(":").map(Number);
  return { homeOffense: info.possession === 0, down: downOf(info.situation), toGoal: at?.[1] === "OWN" ? 100 - yard : yard, period: info.period, clock: m * 60 + s, margin: info.score[0] - info.score[1] };
}

/** The down in a situation line ("3rd & 4 at OPP 39"); 0 for anything else (kicks). */
function downOf(situation: string): number {
  const m = /^([1-4])(st|nd|rd|th)\b/i.exec(situation);
  return m ? Number(m[1]) : 0;
}

/** How exciting the live play is (0–1), and for whom (see the header). */
function excitement(s: Float32Array, meta: SimMeta): { forHome: boolean; level: number } {
  const calm = { forHome: true, level: 0 };
  if (s[H.stage] !== STAGE.live) return calm;
  const { header, stride } = meta.layout;
  const n = s[H.players];
  const at = (i: number, k: number) => s[header + i * stride + k];
  const clamp = (x: number) => Math.min(1, Math.max(0, x));
  const los = s[H.losX];
  // Offense attacks toward the line to gain.
  const dir = Math.sign(s[H.firstDownX] - los) || 1;
  const offenseTeam = s[H.offenseSlots];
  const half = n / 2;
  let c = -1;
  for (let i = 0; i < n; i++) if (at(i, P.flags) & meta.flags.carrier) c = i;
  if (c < 0) {
    // A pass in the air: the deeper, the more they hold their breath.
    if (s[H.ballState] !== 1) return calm;
    const deep = clamp(((s[H.ballX] - los) * dir) / LIVE_DEEP);
    return { forHome: offenseTeam === 0, level: LIVE_AIR * deep * deep };
  }
  const offense = c < half;
  const team = offense ? offenseTeam : 1 - offenseTeam;
  const cx = at(c, P.x);
  const cy = at(c, P.y);
  let near = Infinity;
  for (let i = offense ? half : 0; i < (offense ? n : half); i++) {
    if (at(i, P.flags) & meta.flags.engaged) continue;
    near = Math.min(near, Math.hypot(at(i, P.x) - cx, at(i, P.y) - cy));
  }
  const room = clamp((near - 1.5) / LIVE_ROOM);
  if (!offense) {
    // A takeaway coming back the other way.
    return { forHome: team === 0, level: 0.5 + 0.5 * room };
  }
  const gain = (cx - los) * dir;
  if (gain <= 0) {
    // Behind the line: a rusher closing on him gets the defense's fans up.
    const rush = clamp(1 - near / LIVE_RUSH);
    return { forHome: team !== 0, level: 0.4 * rush };
  }
  const speed = clamp(Math.hypot(at(c, P.vx), at(c, P.vy)) / 8);
  return { forHome: team === 0, level: clamp(Math.pow(clamp(gain / LIVE_GAIN), 0.8) * (0.4 + 0.6 * room) + 0.25 * room * speed) };
}
