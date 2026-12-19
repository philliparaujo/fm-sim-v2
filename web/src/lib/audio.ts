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
// - Crowd: a filtered-noise bed. The crowd is the home team's. Its resting
//   level (`mood`) is `CROWD_REST`, times `HOME_DEFENSE` with the home
//   defense on the field (it makes noise to drown the snap count), times
//   `THIRD_DOWN` or `FOURTH_DOWN` (all of it on defense, `OFFENSE_SHARE` of
//   it on offense), times `FOURTH_QUARTER` late, and `CLOSE` more if it's
//   within `CLOSE_MARGIN`. A play that's good for the home team swells it
//   (`HOME_ROAR` × the size); one that's good for the visitors quiets it to
//   `HUSH` of its rest, with a far smaller cheer from the visiting fans
//   (`AWAY_ROAR`). `hear` reads a play's events for both game screens.
// - The crowd follows the play as it happens (`follow`, every tick): a
//   runner past the line with room in front of him builds it (fully at
//   `LIVE_GAIN` yards and `LIVE_ROOM` of room), a deep ball in the air holds
//   its breath (`LIVE_AIR` up to `LIVE_DEEP` yards downfield), a rusher
//   closing on the passer (within `LIVE_RUSH` yards) gets the defense's fans
//   going, and a takeaway return is all theirs. Good for the home team,
//   a second layer of cheering rises (`LIVE_ROAR` × that); good
//   for the visitors, the home crowd sinks (to `HUSH`) under a small
//   visiting cheer (`AWAY_ROAR`). It rises with `LIVE_RISE` and settles with
//   `LIVE_FALL` (time constants, s), so a long run swells all the way to
//   the touchdown, and the event reactions land on top of it. That layer is
//   voices, not hiss: `FORMANTS.length` groups, each noise through the two
//   vowel formants of an open "ahh" (F2 at `F2_LEVEL`, `FORMANT_Q` wide)
//   under a top cut at `LIVE_TOP` (plain noise in a wide band is static),
//   each swelling and fading on its own slow random envelope (`BABBLE`
//   deep, `BABBLE_HZ` fast), the way a crowd's voices come and go.
//
// Volume and mute persist in localStorage. The context starts on the first
// user gesture (`unlock`), as browsers require.

import { H, P, STAGE, type PlayEvent, type SimMeta } from "./sim";

const KEY = "fm-sim-audio";
const LEVEL = { snap: 0.5, catch: 0.35, hit: 0.55, kick: 0.5, ui: 0.18 };
const CROWD_REST = 0.07;
const HOME_DEFENSE = 1.7;
const THIRD_DOWN = 1.3;
const FOURTH_DOWN = 1.55;
const OFFENSE_SHARE = 0.4;
const FOURTH_QUARTER = 1.2;
const CLOSE = 1.2;
const CLOSE_MARGIN = 8;
const CROWD_MAX = 0.32;
const HOME_ROAR = 0.4;
const AWAY_ROAR = 0.08;
const HUSH = 0.35;
const LIVE_ROAR = 0.25;
const LIVE_GAIN = 30;
const LIVE_ROOM = 8;
const LIVE_AIR = 0.45;
const LIVE_DEEP = 40;
const LIVE_RUSH = 3.5;
const LIVE_RISE = 0.35;
const LIVE_FALL = 0.9;
/** Each voice group's vowel formants (F1, F2), Hz: open vowels, a little apart so the groups don't fuse. */
const FORMANTS: [number, number][] = [
  [560, 1060],
  [690, 1220],
  [820, 1400],
];
const FORMANT_Q: [number, number] = [3, 4];
const F2_LEVEL = 0.55;
const LIVE_TOP = 1800;
/** How deep and how fast (the highest wobble, Hz) each group's voices swell and fade. */
const BABBLE = 0.45;
const BABBLE_HZ = 5;

type Settings = { volume: number; muted: boolean };
export type UiSound = "click" | "confirm" | "tab" | "toggle" | "open" | "close";

/** What the crowd is watching: does the home team have the ball, the down (0 on kicks), the quarter, and the home team's lead. */
export type CrowdMood = { homeOffense: boolean; down: number; period: number; margin: number };

/** What a play's events mean for the crowd: does the home team have the ball, and each on-field slot's team (0 home, 1 away). */
export type PlayView = { homeOffense: boolean; teamOf: (slot: number) => number | undefined };

class Sound {
  private ctx: AudioContext | null = null;
  private master: GainNode | null = null;
  private crowdGain: GainNode | null = null;
  /** The home crowd's dip under a visitors' play, on the bed. */
  private duck: GainNode | null = null;
  /** The live layer's cheering (`follow`). */
  private liveGain: GainNode | null = null;
  private liveSrcs: AudioBufferSourceNode[] = [];
  private liveTarget = [0, 1];
  private noise: AudioBuffer | null = null;
  private rest = CROWD_REST;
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
    this.apply();
    // Two seconds of white noise, shared by every noisy sound.
    const n = ctx.createBuffer(1, ctx.sampleRate * 2, ctx.sampleRate);
    const d = n.getChannelData(0);
    for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
    this.noise = n;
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

  /** The crowd bed on (a game is on screen) or off. */
  crowd(on: boolean) {
    const ctx = this.ctx;
    if (!ctx || !this.master || !this.noise) return;
    if (on && !this.crowdGain) {
      const src = ctx.createBufferSource();
      src.buffer = this.noise;
      src.loop = true;
      const lp = ctx.createBiquadFilter();
      lp.type = "lowpass";
      lp.frequency.value = 900;
      const bp = ctx.createBiquadFilter();
      bp.type = "peaking";
      bp.frequency.value = 420;
      bp.gain.value = 6;
      const g = ctx.createGain();
      g.gain.value = 0.0001;
      g.gain.setTargetAtTime(this.rest, ctx.currentTime, 0.8);
      const duck = ctx.createGain();
      src.connect(lp).connect(bp).connect(g).connect(duck).connect(this.master);
      src.start();
      this.crowdGain = g;
      this.duck = duck;
      (g as GainNode & { src?: AudioBufferSourceNode }).src = src;
      // The live layer: people on their feet (see the header).
      const lg = ctx.createGain();
      lg.gain.value = 0.0001;
      const top = ctx.createBiquadFilter();
      top.type = "lowpass";
      top.frequency.value = LIVE_TOP;
      top.Q.value = 0.5;
      top.connect(lg).connect(this.master);
      this.liveSrcs = FORMANTS.flatMap(([f1, f2], k) => {
        const voices = ctx.createBufferSource();
        voices.buffer = this.noise;
        voices.loop = true;
        voices.playbackRate.value = 0.94 + 0.06 * k;
        const group = ctx.createGain();
        group.gain.value = 1 / Math.sqrt(FORMANTS.length);
        for (const [f, q, level] of [
          [f1, FORMANT_Q[0], 1],
          [f2, FORMANT_Q[1], F2_LEVEL],
        ]) {
          const band = ctx.createBiquadFilter();
          band.type = "bandpass";
          band.frequency.value = f;
          band.Q.value = q;
          const g = ctx.createGain();
          // A narrow band passes little of the noise: lift it back by its width.
          g.gain.value = level * Math.sqrt(q);
          voices.connect(band).connect(g).connect(group);
        }
        // The swell: a slow random wobble added to the group's gain.
        const babble = ctx.createBufferSource();
        babble.buffer = this.wobble(ctx);
        babble.loop = true;
        const depth = ctx.createGain();
        depth.gain.value = BABBLE / Math.sqrt(FORMANTS.length);
        babble.connect(depth).connect(group.gain);
        group.connect(top);
        const start = ctx.currentTime;
        voices.start(start, 0.37 * k);
        babble.start(start);
        return [voices, babble];
      });
      this.liveGain = lg;
      this.liveTarget = [0, 1];
    } else if (!on && this.crowdGain) {
      const g = this.crowdGain as GainNode & { src?: AudioBufferSourceNode };
      g.gain.setTargetAtTime(0.0001, ctx.currentTime, 0.3);
      g.src?.stop(ctx.currentTime + 1.5);
      this.liveGain?.gain.setTargetAtTime(0.0001, ctx.currentTime, 0.3);
      for (const src of this.liveSrcs) src.stop(ctx.currentTime + 1.5);
      this.crowdGain = null;
      this.duck = null;
      this.liveGain = null;
      this.liveSrcs = [];
      this.rest = CROWD_REST;
    }
  }

  /** Four seconds of slow random wobble (−1 to 1) that loops cleanly: a
   * few sines at whole cycles per buffer, up to `BABBLE_HZ`, random phases. */
  private wobble(ctx: AudioContext): AudioBuffer {
    const seconds = 4;
    const b = ctx.createBuffer(1, ctx.sampleRate * seconds, ctx.sampleRate);
    const d = b.getChannelData(0);
    const parts = Array.from({ length: 5 }, () => ({
      cycles: 2 + Math.floor(Math.random() * (BABBLE_HZ * seconds - 2)),
      phase: Math.random() * 2 * Math.PI,
      level: 0.5 + Math.random() * 0.5,
    }));
    let peak = 0;
    for (let i = 0; i < d.length; i++) {
      const t = (2 * Math.PI * i) / d.length;
      d[i] = parts.reduce((sum, p) => sum + p.level * Math.sin(p.cycles * t + p.phase), 0);
      peak = Math.max(peak, Math.abs(d[i]));
    }
    for (let i = 0; i < d.length; i++) d[i] /= peak || 1;
    return b;
  }

  /** Sets the crowd's resting level for the next play (see the header). */
  mood(m: CrowdMood) {
    const def = !m.homeOffense;
    const downs = m.down === 4 ? FOURTH_DOWN : m.down === 3 ? THIRD_DOWN : 1;
    let level = CROWD_REST * (def ? HOME_DEFENSE * downs : 1 + (downs - 1) * OFFENSE_SHARE);
    if (m.period >= 4) level *= FOURTH_QUARTER * (Math.abs(m.margin) <= CLOSE_MARGIN ? CLOSE : 1);
    this.rest = Math.min(CROWD_MAX, level);
    const ctx = this.ctx;
    if (ctx && this.crowdGain) this.crowdGain.gain.setTargetAtTime(this.rest, ctx.currentTime + 0.6, 1.2);
  }

  /** A play good for one side (`size` 0–1): the home crowd roars, or hushes while the visitors' fans cheer. */
  react(forHome: boolean, size: number) {
    const ctx = this.ctx;
    const g = this.crowdGain;
    if (!ctx || !g) return;
    const at = ctx.currentTime;
    const s = Math.min(1, Math.max(0, size));
    g.gain.cancelScheduledValues(at);
    if (forHome) {
      g.gain.setTargetAtTime(this.rest + HOME_ROAR * s, at, 0.15);
      g.gain.setTargetAtTime(this.rest, at + 1.2 + 1.5 * s, 1.2);
    } else {
      g.gain.setTargetAtTime(this.rest + AWAY_ROAR * s, at, 0.1);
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
    g.gain.setTargetAtTime(this.rest * 1.5, at, 0.1);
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

/** The down in a situation line ("3rd & 4 at OPP 39"); 0 for anything else (kicks). */
export function downOf(situation: string): number {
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
