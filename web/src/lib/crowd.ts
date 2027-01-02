// The sound of a crowd, made of people: a loop is `voices` of them at once,
// each a voice of his own, with no noise in it anywhere (filtered noise is
// static, however it's filtered). `audio.ts` plays the loops.
//
// A voice is one cycle of a throat's buzz, already shaped by a mouth (a
// wavetable: harmonics falling off, lifted around a vowel's formants), read
// at his pitch. What makes it somebody is how the pitch and the loudness
// move: he talks, in syllables and sentences with a breath between them.
//
// Everybody only ever talks. Shouts and held notes were tried, and a
// person yelling is what the ear goes to, which is no good behind two men
// trying to call a game. So an excited crowd (`buzz`) is more people
// talking at once than a calm one (`murmur`), quicker and a little higher
// and brighter, and nobody in either of them is much nearer than the rest:
// it's a room, not a face in it. The lot of them come and go in slow waves
// (`WAVES`).
//
// Everything is random from a seed, and the loop's end runs into its start.
// It takes a second or two to make, so `crowd.worker.ts` does. No imports,
// so a script can listen to it.

export type Kind = "murmur" | "buzz";
type Vowel = [f1: number, f2: number, f3: number];
type Crowd = {
  voices: number;
  /** Lowest and highest voices' pitch, Hz: men's, women's. */
  pitch: [number, number][];
  /** Nothing much over this, Hz: it's a long way off. */
  top: number;
  /** How long a syllable takes, s, and the most of a breath between two sentences. */
  pace: number;
  breath: number;
};

/** How loud a loop is, RMS. */
const LEVEL = 0.15;
const TABLE = 1024;
/** Waves in a loop: how many, and how deep. */
const WAVES = [
  [2, 0.1],
  [5, 0.08],
  [9, 0.05],
];
/** Each throat's formant widths, Hz: wide, as they are from across a stadium. */
const WIDTHS = [150, 200, 280];
/** How much nearer than the rest some of them are (a standard deviation or so, in logs). */
const SPREAD = 0.35;
const VOWELS: Vowel[] = [
  [300, 870, 2240],
  [460, 1100, 2300],
  [560, 1480, 2400],
  [640, 1190, 2390],
  [420, 1750, 2500],
  [520, 920, 2400],
];
const MAKEUP: Record<Kind, Crowd> = {
  murmur: {
    voices: 150,
    pitch: [
      [85, 145],
      [160, 225],
    ],
    top: 1000,
    pace: 0.15,
    breath: 2.2,
  },
  buzz: {
    voices: 190,
    pitch: [
      [95, 170],
      [170, 255],
    ],
    top: 1350,
    pace: 0.13,
    breath: 0.9,
  },
};

/** One cycle of a voice at `pitch`, through a mouth shaped for `vowel`. */
function cycle(pitch: number, vowel: Vowel, top: number, random: () => number): Float32Array {
  const table = new Float32Array(TABLE + 1);
  for (let h = 1; h * pitch < top * 2 && h < 40; h++) {
    const f = h * pitch;
    let mouth = 0.08;
    vowel.forEach((at, k) => (mouth += [1, 0.5, 0.15][k] / (1 + ((f - at) / WIDTHS[k]) ** 2)));
    const level = (mouth / Math.pow(h, 0.8)) / (1 + (f / top) ** 4);
    const phase = random() * 2 * Math.PI;
    for (let i = 0; i < TABLE; i++) table[i] += level * Math.sin((2 * Math.PI * h * i) / TABLE + phase);
  }
  // The same loudness, whatever the vowel.
  let sum = 0;
  for (let i = 0; i < TABLE; i++) sum += table[i] ** 2;
  const k = 1 / Math.sqrt(sum / TABLE);
  for (let i = 0; i < TABLE; i++) table[i] *= k;
  table[TABLE] = table[0];
  return table;
}

/** A syllable: when it starts and how long it lasts, s, how loud, and his pitch through it (× his own). */
type Sound = { at: number; lasts: number; level: number; pitch: [number, number, number] };

function* talking(seconds: number, { pace, breath }: Crowd, random: () => number): Generator<Sound> {
  let t = -random() * 2;
  while (t < seconds) {
    // A sentence: its tune falls.
    const syllables = 4 + Math.floor(random() * 10);
    const quick = pace * (0.85 + random() * 0.5);
    for (let k = 0; k < syllables && t < seconds; k++) {
      const lasts = quick * (0.8 + random() * 0.8);
      const tune = 1.08 - (0.16 * k) / syllables + (random() - 0.5) * 0.1;
      yield { at: t, lasts, level: 0.6 + random() * 0.4, pitch: [tune * 0.98, tune * 1.02, tune * 0.97] };
      t += lasts * 0.9;
    }
    t += 0.2 + random() * breath;
  }
}

/** A loop of a crowd, `[left, right]`. */
export function crowd(kind: Kind, rate: number, seconds: number, random: () => number): [Float32Array<ArrayBuffer>, Float32Array<ArrayBuffer>] {
  const all = MAKEUP[kind];
  const length = Math.round(rate * seconds);
  const out: [Float32Array<ArrayBuffer>, Float32Array<ArrayBuffer>] = [new Float32Array(length), new Float32Array(length)];
  for (let v = 0; v < all.voices; v++) {
    const [low, high] = all.pitch[random() < 0.62 ? 0 : 1];
    const pitch = low * Math.pow(high / low, random());
    // His mouth's his own size, and he says more than one vowel.
    const size = 0.9 + random() * 0.25;
    const mouths = [0, 1].map(() => {
      const vowel = VOWELS[Math.floor(random() * VOWELS.length)];
      return cycle(pitch, vowel.map((f) => f * size) as Vowel, all.top, random);
    });
    const near = Math.exp((random() + random() + random() - 1.5) * 2 * SPREAD);
    const side = random();
    const [left, right] = [near * Math.cos((side * Math.PI) / 2), near * Math.sin((side * Math.PI) / 2)];
    for (const s of talking(seconds, all, random)) {
      const table = mouths[random() < 0.5 ? 0 : 1];
      const from = Math.round(s.at * rate);
      const n = Math.round(s.lasts * rate);
      let phase = random() * TABLE;
      const [a, b, c] = s.pitch;
      for (let i = 0; i < n; i++) {
        const x = i / n;
        const shape = Math.sin(Math.PI * x);
        const tune = x < 0.3 ? a + ((b - a) * x) / 0.3 : b + ((c - b) * (x - 0.3)) / 0.7;
        phase += (pitch * tune * TABLE) / rate;
        if (phase >= TABLE) phase -= TABLE;
        const k = phase | 0;
        const y = (table[k] + (table[k + 1] - table[k]) * (phase - k)) * shape * s.level;
        // Past the end is the start again.
        const at = (from + i + length) % length;
        out[0][at] += y * left;
        out[1][at] += y * right;
      }
    }
  }
  const phases = WAVES.map(() => random() * 2 * Math.PI);
  for (let i = 0; i < length; i++) {
    const swell = WAVES.reduce((s, [n, deep], k) => s + deep * Math.sin((2 * Math.PI * n * i) / length + phases[k]), 1);
    out[0][i] *= swell;
    out[1][i] *= swell;
  }
  let sum = 0;
  for (const ch of out) for (let i = 0; i < length; i++) sum += ch[i] ** 2;
  const k = LEVEL / Math.sqrt(sum / (2 * length));
  for (const ch of out) for (let i = 0; i < length; i++) ch[i] *= k;
  return out;
}
