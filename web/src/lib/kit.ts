// Team looks: the emblem each logo shows and the pattern its uniform wears.
// The league picks both (`league::names`); this file knows how to draw them,
// for SVG (`EMBLEMS` paths, `PATTERNS` shapes) and for canvas textures.

export type Pattern = "solid" | "stripe" | "twin" | "rim" | "sash" | "chevron" | "stars";

/** What a team wears in a game: its color, the trim, and how the trim goes on. */
export type Kit = { color: string; trim: string; pattern: Pattern };

/** Each emblem as an SVG path in a 100 × 100 box (filled even-odd, so inner shapes cut out). */
export const EMBLEMS: Record<string, string> = {
  star: "M50 6 L61 37 L94 38 L68 58 L77 90 L50 71 L23 90 L32 58 L6 38 L39 37 Z",
  bolt: "M60 4 L20 56 L46 56 L36 96 L80 40 L54 40 Z",
  crown: "M10 78 L6 28 L30 48 L50 14 L70 48 L94 28 L90 78 Z M12 84 H88 V94 H12 Z",
  shield: "M50 6 L88 18 V48 C88 72 70 88 50 96 C30 88 12 72 12 48 V18 Z M50 20 L25 28 V49 C25 65 37 76 50 82 Z",
  hammer: "M14 16 H72 L88 32 V44 H14 Z M40 44 H58 V94 H40 Z",
  paw: "M50 48 C68 48 80 66 76 80 C72 92 60 86 50 86 C40 86 28 92 24 80 C20 66 32 48 50 48 Z M8 46 a10 13 0 1 0 20 0 a10 13 0 1 0 -20 0 Z M28 24 a10 14 0 1 0 20 0 a10 14 0 1 0 -20 0 Z M52 24 a10 14 0 1 0 20 0 a10 14 0 1 0 -20 0 Z M72 46 a10 13 0 1 0 20 0 a10 13 0 1 0 -20 0 Z",
  wing: "M6 22 C40 14 74 20 94 44 C78 40 70 42 66 46 C76 48 82 54 84 62 C72 56 62 56 56 60 C62 62 68 68 68 76 C50 62 18 62 6 22 Z",
  wave: "M4 62 C16 20 54 10 82 34 C66 32 58 44 66 54 C74 62 88 60 96 54 V84 H4 Z",
  snow: "M46 6 H54 V94 H46 Z M10 32 L14 25 L90 68 L86 75 Z M86 25 L90 32 L14 75 L10 68 Z M32 14 L50 30 L68 14 L68 24 L50 40 L32 24 Z M32 86 L50 70 L68 86 L68 76 L50 60 L32 76 Z",
  sun: "M28 50 a22 22 0 1 0 44 0 a22 22 0 1 0 -44 0 Z M45 4 H55 L52 22 H48 Z M45 96 H55 L52 78 H48 Z M4 45 V55 L22 52 V48 Z M96 45 V55 L78 52 V48 Z M14 21 L21 14 L32 28 L28 32 Z M86 21 L79 14 L68 28 L72 32 Z M14 79 L21 86 L32 72 L28 68 Z M86 79 L79 86 L68 72 L72 68 Z",
  flame: "M52 4 C58 28 84 38 82 64 C80 84 66 96 50 96 C32 96 18 84 18 64 C18 50 28 42 32 28 C40 34 42 40 42 46 C52 36 54 22 52 4 Z M50 58 C42 68 38 72 38 79 C38 86 44 90 50 90 C56 90 62 86 62 79 C62 72 58 68 50 58 Z",
  anchor: "M40 16 a10 10 0 1 0 20 0 a10 10 0 1 0 -20 0 Z M45 26 H55 V34 H72 V44 H55 V80 C68 78 76 70 78 60 L70 62 L84 46 L94 64 L86 62 C84 82 68 94 50 94 C32 94 16 82 14 62 L6 64 L16 46 L30 62 L22 60 C24 70 32 78 45 80 V44 H28 V34 H45 Z",
  gear: "M42 4 H58 L60 18 L70 22 L82 14 L92 26 L83 37 L87 46 L97 50 V60 L84 62 L80 72 L88 84 L76 93 L65 84 L58 87 L56 97 H44 L42 87 L33 84 L22 93 L11 82 L20 71 L16 62 L3 60 V48 L16 45 L20 36 L11 24 L23 13 L34 22 L40 18 Z M34 52 a16 16 0 1 0 32 0 a16 16 0 1 0 -32 0 Z",
  arrow: "M50 4 L82 44 H62 V72 L74 84 V96 L50 80 L26 96 V84 L38 72 V44 H18 Z",
  mountain: "M4 86 L38 18 L54 48 L64 34 L96 86 Z M38 34 L29 52 L38 47 L46 52 Z",
  tree: "M50 4 L72 32 H62 L80 56 H68 L88 80 H57 V96 H43 V80 H12 L32 56 H20 L38 32 H28 Z",
  horns: "M4 12 C6 34 20 42 34 42 H66 C80 42 94 34 96 12 C104 44 90 60 70 60 L64 82 L50 94 L36 82 L30 60 C10 60 -4 44 4 12 Z",
  wheel: "M4 50 a46 46 0 1 0 92 0 a46 46 0 1 0 -92 0 Z M16 50 a34 34 0 1 0 68 0 a34 34 0 1 0 -68 0 Z M46 18 H54 V82 H46 Z M18 46 V54 H45 V46 Z M55 46 V54 H82 V46 Z M27 33 L33 27 L45 39 L45 45 L39 45 Z M73 33 L67 27 L55 39 L55 45 L61 45 Z M27 67 L33 73 L45 61 L45 55 L39 55 Z M73 67 L67 73 L55 61 L55 55 L61 55 Z",
  diamond: "M50 4 L88 50 L50 96 L12 50 Z M50 22 L27 50 L50 78 L73 50 Z M50 36 L62 50 L50 64 L38 50 Z",
  skull: "M50 6 C24 6 10 24 10 46 C10 60 17 68 26 73 V92 H38 V82 H45 V92 H55 V82 H62 V92 H74 V73 C83 68 90 60 90 46 C90 24 76 6 50 6 Z M22 46 a11 12 0 1 0 22 0 a11 12 0 1 0 -22 0 Z M56 46 a11 12 0 1 0 22 0 a11 12 0 1 0 -22 0 Z M50 58 L57 71 H43 Z",
  leaf: "M50 4 L60 24 L72 16 L70 38 L94 34 L84 50 L92 58 L68 66 L70 76 L54 72 V96 H46 V72 L30 76 L32 66 L8 58 L16 50 L6 34 L30 38 L28 16 L40 24 Z",
  jaws: "M6 30 C28 10 72 10 94 30 V46 L84 62 L74 46 L62 62 L50 46 L38 62 L26 46 L16 62 L6 46 Z M6 92 V76 L16 66 L26 80 L38 68 L50 82 L62 68 L74 80 L84 66 L94 76 V92 Z M28 30 a6 6 0 1 0 12 0 a6 6 0 1 0 -12 0 Z M60 30 a6 6 0 1 0 12 0 a6 6 0 1 0 -12 0 Z",
  sting: "M50 96 L42 74 C26 68 24 48 34 36 C14 40 4 28 6 12 C24 10 38 18 44 30 H56 C62 18 76 10 94 12 C96 28 86 40 66 36 C76 48 74 68 58 74 Z M36 48 H64 V54 H36 Z M37 60 H63 V66 H37 Z",
  moon: "M64 6 C38 10 22 28 22 52 C22 78 42 96 66 94 C76 93 84 88 90 80 C60 84 46 66 46 48 C46 30 52 16 64 6 Z",
};

export function emblemPath(name: string): string {
  return EMBLEMS[name] ?? EMBLEMS.star;
}

/**
 * Each pattern's trim as an SVG path on a 100 × 100 tile, which wraps round
 * the player's body `KIT_REPEAT` times (so left meets right), shoulders at
 * the top. Bold, since a player is small on screen. The jersey on his card
 * wears one tile.
 */
export const PATTERNS: Record<Pattern, string> = {
  solid: "",
  stripe: "M0 34 H100 V66 H0 Z",
  twin: "M0 18 H100 V38 H0 Z M0 62 H100 V82 H0 Z",
  rim: "M0 0 H100 V20 H0 Z M0 80 H100 V100 H0 Z",
  sash: "M0 100 L50 0 H90 L40 100 Z",
  chevron: "M0 90 L50 45 L100 90 V55 L50 10 L0 55 Z",
  stars: "M50 12 L60 39 L89 40 L66 58 L74 86 L50 70 L26 86 L34 58 L11 40 L40 39 Z",
};
/** Tiles round a player: each about as wide as he is tall. */
const KIT_REPEAT = 4;

/** The side of a player in `kit`, for a texture that goes once round him. */
export function kitCanvas(kit: Kit): HTMLCanvasElement {
  const tile = 128;
  const canvas = document.createElement("canvas");
  canvas.width = tile * KIT_REPEAT;
  canvas.height = tile;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("2D canvas unavailable");
  ctx.fillStyle = kit.color;
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  ctx.fillStyle = kit.trim;
  const trim = new Path2D(PATTERNS[kit.pattern] ?? "");
  for (let k = 0; k < KIT_REPEAT; k++) {
    ctx.setTransform(tile / 100, 0, 0, tile / 100, k * tile, 0);
    ctx.fill(trim);
  }
  return canvas;
}
