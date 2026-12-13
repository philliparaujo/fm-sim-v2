// Paints the field markings onto a canvas used as the turf texture.
// Texture space matches sim space: x along the field, y sideline to sideline
// (y = 0 is the top sideline in the All-22 view).

import type { FieldDims } from "../lib/sim";

const PX_PER_YARD = 20;

const TURF_A = "#2e6a35";
const TURF_B = "#2a6231";
const ENDZONE = "#1d4f45";
const LINE = "rgba(255,255,255,0.92)";

export function paintField(field: FieldDims): HTMLCanvasElement {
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
  ctx.fillStyle = ENDZONE;
  ctx.fillRect(0, 0, px(field.endzone), canvas.height);
  ctx.fillRect(px(goalRight), 0, px(field.endzone), canvas.height);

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
  }

  return canvas;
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
