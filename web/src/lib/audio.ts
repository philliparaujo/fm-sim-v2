// Game audio (Q4, R1), all synthesized with Web Audio: nothing is loaded.
//
// - Effects: the snap (a low thud and a click), a catch (a short pop), a
//   hit (a noise burst with a thump, louder for big hits), the whistle,
//   and a kick.
// - Crowd: a filtered-noise bed whose level follows the game (`crowd`),
//   with swells for big moments (`roar`) and a groan.
// - Music: a short brass-like sting for scores and a slow chord loop for
//   the menus (off until the player turns it on).
//
// Volume, mute and music persist in localStorage. The context starts on the first
// user gesture (`unlock`), as browsers require.
//
// Tuning knobs: the levels in `LEVEL`, the crowd's resting level
// (`CROWD_REST`) and its filter, and the music's chords (`CHORDS`).

const KEY = "fm-sim-audio";
const LEVEL = { snap: 0.5, catch: 0.35, hit: 0.55, whistle: 0.22, kick: 0.5, sting: 0.25, music: 0.12 };
const CROWD_REST = 0.08;
/** Menu loop: a I–vi–IV–V in C, one chord per two seconds. */
const CHORDS = [
  [261.63, 329.63, 392.0],
  [220.0, 261.63, 329.63],
  [174.61, 220.0, 261.63],
  [196.0, 246.94, 293.66],
];

type Settings = { volume: number; muted: boolean; music: boolean };

class Sound {
  private ctx: AudioContext | null = null;
  private master: GainNode | null = null;
  private crowdGain: GainNode | null = null;
  private musicGain: GainNode | null = null;
  private noise: AudioBuffer | null = null;
  private musicTimer = 0;
  private musicOn = false;
  settings: Settings = { volume: 0.7, muted: false, music: false };
  private listeners = new Set<() => void>();

  constructor() {
    try {
      const saved = JSON.parse(localStorage.getItem(KEY) ?? "null") as Partial<Settings> | null;
      if (saved) this.settings = { ...this.settings, ...saved };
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
    if (this.musicOn) this.startMusic();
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
    if (patch.music !== undefined) {
      if (this.settings.music && this.musicOn) this.startMusic();
      else this.stopMusicLoop();
    }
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

  whistle() {
    const ctx = this.live;
    if (!ctx) return;
    const at = ctx.currentTime;
    for (const f of [2900, 3150]) {
      const o = ctx.createOscillator();
      o.type = "sine";
      o.frequency.value = f;
      const lfo = ctx.createOscillator();
      lfo.frequency.value = 38;
      const depth = ctx.createGain();
      depth.gain.value = 90;
      lfo.connect(depth).connect(o.frequency);
      const g = ctx.createGain();
      g.gain.setValueAtTime(0.0001, at);
      g.gain.exponentialRampToValueAtTime(LEVEL.whistle, at + 0.02);
      g.gain.setValueAtTime(LEVEL.whistle, at + 0.32);
      g.gain.exponentialRampToValueAtTime(0.0001, at + 0.42);
      o.connect(g).connect(this.master!);
      o.start(at);
      lfo.start(at);
      o.stop(at + 0.45);
      lfo.stop(at + 0.45);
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
      g.gain.setTargetAtTime(CROWD_REST, ctx.currentTime, 0.8);
      src.connect(lp).connect(bp).connect(g).connect(this.master);
      src.start();
      this.crowdGain = g;
      (g as GainNode & { src?: AudioBufferSourceNode }).src = src;
    } else if (!on && this.crowdGain) {
      const g = this.crowdGain as GainNode & { src?: AudioBufferSourceNode };
      g.gain.setTargetAtTime(0.0001, ctx.currentTime, 0.3);
      g.src?.stop(ctx.currentTime + 1.5);
      this.crowdGain = null;
    }
  }

  /** The crowd swells (`amount` 0–1), then settles. */
  roar(amount = 1) {
    const ctx = this.ctx;
    const g = this.crowdGain;
    if (!ctx || !g) return;
    const at = ctx.currentTime;
    g.gain.cancelScheduledValues(at);
    g.gain.setTargetAtTime(CROWD_REST + 0.35 * amount, at, 0.15);
    g.gain.setTargetAtTime(CROWD_REST, at + 1.2 + 1.5 * amount, 1.2);
  }

  /** A disappointed crowd: a short dip and murmur. */
  groan() {
    const ctx = this.ctx;
    const g = this.crowdGain;
    if (!ctx || !g) return;
    const at = ctx.currentTime;
    g.gain.cancelScheduledValues(at);
    g.gain.setTargetAtTime(CROWD_REST * 1.8, at, 0.1);
    g.gain.setTargetAtTime(CROWD_REST * 0.7, at + 0.5, 0.4);
    g.gain.setTargetAtTime(CROWD_REST, at + 1.8, 1);
  }

  /** A rising brass-like sting, for scores. */
  sting() {
    const ctx = this.live;
    if (!ctx) return;
    const notes = [392.0, 523.25, 659.25, 783.99];
    notes.forEach((f, i) => {
      const at = ctx.currentTime + i * 0.11;
      const last = i === notes.length - 1;
      for (const detune of [-6, 6]) {
        const o = ctx.createOscillator();
        o.type = "sawtooth";
        o.frequency.value = f;
        o.detune.value = detune;
        const lp = ctx.createBiquadFilter();
        lp.type = "lowpass";
        lp.frequency.value = 2200;
        o.connect(lp).connect(this.env(ctx, LEVEL.sting / 2, 0.02, last ? 0.9 : 0.16, at));
        o.start(at);
        o.stop(at + (last ? 1.0 : 0.2));
      }
    });
  }

  /** The menu music loop on or off (it also obeys the music setting). */
  music(on: boolean) {
    this.musicOn = on;
    if (on && this.settings.music) this.startMusic();
    else this.stopMusicLoop();
  }

  private startMusic() {
    const ctx = this.ctx;
    if (!ctx || !this.master || this.musicGain) return;
    const g = ctx.createGain();
    g.gain.value = 0.0001;
    g.gain.setTargetAtTime(LEVEL.music, ctx.currentTime, 1);
    g.connect(this.master);
    this.musicGain = g;
    let k = 0;
    const play = () => {
      if (!this.musicGain) return;
      const chord = CHORDS[k++ % CHORDS.length];
      const at = ctx.currentTime;
      chord.forEach((f, i) => {
        const o = ctx.createOscillator();
        o.type = i === 0 ? "triangle" : "sine";
        o.frequency.value = i === 0 ? f / 2 : f;
        const e = ctx.createGain();
        e.gain.setValueAtTime(0.0001, at);
        e.gain.exponentialRampToValueAtTime(0.3, at + 0.4);
        e.gain.exponentialRampToValueAtTime(0.0001, at + 2.1);
        o.connect(e).connect(g);
        o.start(at);
        o.stop(at + 2.2);
      });
      // A plucked melody note on the beat.
      [0, 0.5, 1, 1.5].forEach((t, i) => {
        const o = ctx.createOscillator();
        o.type = "square";
        o.frequency.value = chord[(i + k) % 3] * 2;
        const lp = ctx.createBiquadFilter();
        lp.type = "lowpass";
        lp.frequency.value = 1200;
        const e = ctx.createGain();
        e.gain.setValueAtTime(0.0001, at + t);
        e.gain.exponentialRampToValueAtTime(0.06, at + t + 0.01);
        e.gain.exponentialRampToValueAtTime(0.0001, at + t + 0.3);
        o.connect(lp).connect(e).connect(g);
        o.start(at + t);
        o.stop(at + t + 0.35);
      });
    };
    play();
    this.musicTimer = window.setInterval(play, 2000);
  }

  private stopMusicLoop() {
    window.clearInterval(this.musicTimer);
    const g = this.musicGain;
    if (g && this.ctx) {
      g.gain.setTargetAtTime(0.0001, this.ctx.currentTime, 0.3);
      window.setTimeout(() => g.disconnect(), 1500);
    }
    this.musicGain = null;
  }
}

export const sound = new Sound();
