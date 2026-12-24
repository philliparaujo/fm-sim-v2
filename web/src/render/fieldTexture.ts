// Paints the field markings onto a canvas used as the turf texture: stripes,
// lines, hashes, yard numbers with arrows toward the nearer goal line, and,
// for a league game, the home team's end zones (its color and name) and its
// logo at midfield. The team's colors are toned down toward the
// turf (`TONE_ENDZONE`, `TONE_LOGO`, `LOGO_ALPHA`) so players wearing them
// still stand out against the paint. Texture space matches sim space: x along the
// field, y sideline to sideline (y = 0 is the top sideline in the All-22
// view).

import { emblemPath } from "../lib/kit";
import type { FieldDims } from "../lib/sim";

const PX_PER_YARD = 20;

const TURF_A = "#2e6a35";
const TURF_B = "#2a6231";
const ENDZONE = "#1d4f45";
const LINE = "rgba(255,255,255,0.92)";
/** How far the team colors are mixed toward the dark turf: end zones, and the midfield logo (drawn at `LOGO_ALPHA` over the grass). */
const TONE_ENDZONE = 0.4;
const TONE_LOGO = 0.3;
const LOGO_ALPHA = 0.55;
const TONE_TO = "#1f4a26";

/** `a` mixed `k` of the way toward `b` (both #rrggbb). */
function mix(a: string, b: string, k: number): string {
  const rgb = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
  const [x, y] = [rgb(a), rgb(b)];
  if (x.some(Number.isNaN) || y.some(Number.isNaN)) return a;
  return `#${x.map((v, i) => Math.round(v + (y[i] - v) * k).toString(16).padStart(2, "0")).join("")}`;
}

/** The home team, to paint its end zones and midfield. */
export type FieldBrand = { emblem: string; name: string; colors: [string, string] };

export function paintField(field: FieldDims, brand: FieldBrand | null = null): HTMLCanvasElement {
  const canvas = document.createElement("canvas");
  canvas.width = Math.round(field.length * PX_PER_YARD);
  canvas.height = Math.round(field.width * PX_PER_YARD);
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("2D canvas unavailable");

  const px = (yards: number) => yards * PX_PER_YARD;
  const goalLeft = field.endzone;
  const goalRight = field.length - field.endzone;

  // Turf in 5-yard stripes, end zones solid.
  for (let x = goalLeft, i = 0; x < goalRight; x += 5, i++) {
    ctx.fillStyle = i % 2 === 0 ? TURF_A : TURF_B;
    ctx.fillRect(px(x), 0, px(5), canvas.height);
  }
  ctx.fillStyle = brand ? mix(brand.colors[0], TONE_TO, TONE_ENDZONE) : ENDZONE;
  ctx.fillRect(0, 0, px(field.endzone), canvas.height);
  ctx.fillRect(px(goalRight), 0, px(field.endzone), canvas.height);
  if (brand) {
    // The name runs along each end zone, reading toward the field.
    ctx.save();
    ctx.fillStyle = mix(brand.colors[1], TONE_TO, TONE_ENDZONE);
    ctx.strokeStyle = "rgba(255,255,255,0.6)";
    ctx.lineWidth = px(0.12);
    ctx.font = `800 ${px(field.endzone * 0.55)}px "Barlow Condensed", "Arial Narrow", sans-serif`;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    const name = brand.name.toUpperCase();
    for (const [x, turn] of [
      [field.endzone / 2, -Math.PI / 2],
      [field.length - field.endzone / 2, Math.PI / 2],
    ] as const) {
      ctx.save();
      ctx.translate(px(x), canvas.height / 2);
      ctx.rotate(turn);
      const fit = Math.min(1, (px(field.width) * 0.8) / ctx.measureText(name).width);
      ctx.scale(fit, 1);
      ctx.fillText(name, 0, 0);
      ctx.strokeText(name, 0, 0);
      ctx.restore();
    }
    ctx.restore();
    // Midfield: the emblem in a ring.
    const mid = px(field.length / 2);
    const r = px(5.5);
    ctx.save();
    ctx.globalAlpha = LOGO_ALPHA;
    ctx.fillStyle = mix(brand.colors[0], TONE_TO, TONE_LOGO);
    ctx.beginPath();
    ctx.arc(mid, canvas.height / 2, r, 0, Math.PI * 2);
    ctx.fill();
    ctx.lineWidth = px(0.35);
    ctx.strokeStyle = mix(brand.colors[1], TONE_TO, TONE_LOGO);
    ctx.stroke();
    ctx.globalAlpha = 0.7;
    ctx.fillStyle = mix(brand.colors[1], TONE_TO, TONE_LOGO);
    // Upright from the near (bottom) sideline, like the yard numbers there.
    const across = px(7);
    ctx.translate(mid - across / 2, canvas.height / 2 - across / 2);
    ctx.scale(across / 100, across / 100);
    ctx.fill(new Path2D(emblemPath(brand.emblem)), "evenodd");
    ctx.restore();
  }

  ctx.strokeStyle = LINE;
  const line = (x0: number, y0: number, x1: number, y1: number, widthYards: number) => {
    ctx.lineWidth = px(widthYards);
    ctx.beginPath();
    ctx.moveTo(px(x0), px(y0));
    ctx.lineTo(px(x1), px(y1));
    ctx.stroke();
  };

  // Yard lines every 5 yards; goal lines are wider.
  for (let x = goalLeft; x <= goalRight + 1e-3; x += 5) {
    const isGoal = Math.abs(x - goalLeft) < 1e-3 || Math.abs(x - goalRight) < 1e-3;
    line(x, 0, x, field.width, isGoal ? 0.22 : 0.11);
  }

  // One-yard ticks along both sidelines and both hash marks.
  const tick = 2 / 3;
  for (let x = goalLeft + 1; x < goalRight; x++) {
    if ((x - goalLeft) % 5 === 0) continue;
    for (const y of [1, field.hashInset, field.width - field.hashInset, field.width - 1]) {
      line(x, y - tick / 2, x, y + tick / 2, 0.11);
    }
  }

  // Boundary.
  ctx.lineWidth = px(0.3);
  ctx.strokeRect(px(0.15), px(0.15), canvas.width - px(0.3), canvas.height - px(0.3));

  // Yard numbers, readable from each sideline.
  ctx.fillStyle = LINE;
  ctx.font = `600 ${px(2)}px "Arial Narrow", "Roboto Condensed", Arial, sans-serif`;
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  for (let yl = 10; yl <= 90; yl += 10) {
    const label = String(yl <= 50 ? yl : 100 - yl);
    const x = px(goalLeft + yl);
    drawNumber(ctx, label, x, px(field.width - 9), 0);
    drawNumber(ctx, label, x, px(9), Math.PI);
    // Arrows point to the nearer goal line (none at midfield).
    if (yl !== 50) {
      const toward = yl < 50 ? -1 : 1;
      for (const y of [field.width - 9, 9]) arrow(ctx, x + toward * px(2.15), px(y + (y > field.width / 2 ? -0.55 : 0.55)), toward, px(0.45));
    }
  }

  return canvas;
}

/** A small triangle pointing along x (`toward` ±1), `size` from tip to base. */
function arrow(ctx: CanvasRenderingContext2D, x: number, y: number, toward: number, size: number) {
  ctx.beginPath();
  ctx.moveTo(x + toward * size, y);
  ctx.lineTo(x, y - size * 0.6);
  ctx.lineTo(x, y + size * 0.6);
  ctx.closePath();
  ctx.fill();
}

function drawNumber(
  ctx: CanvasRenderingContext2D,
  text: string,
  x: number,
  y: number,
  rotation: number,
) {
  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(rotation);
  ctx.fillText(text, 0, 0);
  ctx.restore();
}
