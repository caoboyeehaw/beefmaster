// Importance heat map for the News world map: every placed headline adds a soft radial blob at
// its country, weighted by importance; blobs add up and map through a theme color ramp.
//
// Importance of one headline (0..1): (0.15 + 0.85 * severity / 10) * 0.5^(age hours / 24).
// Severity is the backend's rule score (0 routine .. 10 critical), so a routine story still
// counts a little and a critical one counts fully; a day-old story weighs half as much as a new
// one. A headline that names several countries adds full weight at the first and half at the rest.
import type { NewsItem } from "../lib/types";
import { type Proj, project, rgb } from "./worldmap";

/** Blob radius in map degrees (so it scales with zoom like the land does). */
const RADIUS_DEG = 14;
/** The field shown as "hot" is at least this much weight, so one routine story never glows red. */
const MIN_FULL_SCALE = 2;
/** Field cells per CSS pixel: the heat canvas is drawn at a quarter resolution and upscaled. */
export const HEAT_RES = 0.25;
const HALF_LIFE_H = 24;

export interface Blob { lon: number; lat: number; w: number }
export interface HeatField { blobs: Blob[]; scale: number }

export function importance(i: NewsItem, now = Date.now() / 1000): number {
  const sev = Math.max(0, Math.min(10, i.severity ?? 0));
  const ageH = Math.max(0, (now - Number(i.published)) / 3600);
  return (0.15 + 0.85 * (sev / 10)) * 0.5 ** (ageH / HALF_LIFE_H);
}

/** Sum the headlines' weights per country centre (one blob per country). */
export function heatField(items: NewsItem[], center: (id: string) => [number, number] | undefined): HeatField {
  const now = Date.now() / 1000;
  const acc = new Map<string, number>();
  for (const i of items) {
    const w = importance(i, now);
    i.countries.forEach((id, k) => acc.set(id, (acc.get(id) ?? 0) + (k === 0 ? w : w / 2)));
  }
  const blobs: Blob[] = [];
  for (const [id, w] of acc) {
    const c = center(id);
    if (c && w > 0) blobs.push({ lon: c[0], lat: c[1], w });
  }
  // Full scale: the strongest point of the field (blob centres plus their neighbours' tails).
  let peak = 0;
  for (const b of blobs) peak = Math.max(peak, heatAt({ blobs, scale: 1 }, b.lon, b.lat));
  return { blobs, scale: Math.max(MIN_FULL_SCALE, peak) };
}

/** Smooth kernel: 1 at the centre, 0 at the radius, flat derivative at both ends. */
const kernel = (d2: number) => (d2 >= 1 ? 0 : (1 - d2) * (1 - d2));

/** Heat 0..1 at a map point (for the hover tooltip; no canvas involved). */
export function heatAt(f: HeatField, lon: number, lat: number): number {
  let s = 0;
  for (const b of f.blobs) s += b.w * kernel(((lon - b.lon) ** 2 + (lat - b.lat) ** 2) / RADIUS_DEG ** 2);
  return Math.min(1, s / f.scale);
}

export function heatWord(v: number): string {
  return v < 0.05 ? "none" : v < 0.25 ? "low" : v < 0.5 ? "moderate" : v < 0.75 ? "high" : "very high";
}

export interface HeatColors { stops: string[]; alpha: number }
/** Ramp stops (cool to hot) and the hottest opacity from CSS variables, so both themes work. */
export function heatColors(el: Element): HeatColors {
  const cs = getComputedStyle(el);
  const d = ["#2b6cb0", "#2fb3a3", "#f2c14e", "#e0483a"];
  const alpha = Number(cs.getPropertyValue("--map-heat-alpha").trim());
  return { stops: d.map((v, k) => cs.getPropertyValue(`--map-heat-${k}`).trim() || v), alpha: alpha > 0 ? alpha : 0.6 };
}

/** 256-entry RGBA lookup: color through the stops, alpha rising with heat (weak = faint). */
function lut(stops: string[], maxAlpha: number): Uint8ClampedArray {
  const cols = stops.map(rgb);
  const out = new Uint8ClampedArray(256 * 4);
  for (let i = 0; i < 256; i++) {
    const v = i / 255;
    const t = v * (cols.length - 1);
    const k = Math.min(cols.length - 2, Math.floor(t));
    const f = t - k;
    for (let c = 0; c < 3; c++) out[i * 4 + c] = cols[k][c] + (cols[k + 1][c] - cols[k][c]) * f;
    out[i * 4 + 3] = 255 * maxAlpha * Math.min(1, v * 4) ** 0.9 * (0.55 + 0.45 * v);
  }
  return out;
}

/** Paint the field for view `p` into `canvas`, a reduced-resolution canvas (HEAT_RES cells per
 *  CSS pixel) that CSS stretches over the map. Only called when items or the view settle. */
export function paintHeat(canvas: HTMLCanvasElement, p: Proj, f: HeatField, col: HeatColors) {
  const W = Math.max(1, Math.round(p.w * HEAT_RES)), H = Math.max(1, Math.round(p.h * HEAT_RES));
  if (canvas.width !== W || canvas.height !== H) { canvas.width = W; canvas.height = H; }
  const ctx = canvas.getContext("2d")!;
  const field = new Float32Array(W * H);
  const r = RADIUS_DEG * p.k * HEAT_RES; // radius in cells
  for (const b of f.blobs) {
    const [x, y] = project(p, b.lon, b.lat);
    const cx = x * HEAT_RES, cy = y * HEAT_RES;
    const x0 = Math.max(0, Math.floor(cx - r)), x1 = Math.min(W - 1, Math.ceil(cx + r));
    const y0 = Math.max(0, Math.floor(cy - r)), y1 = Math.min(H - 1, Math.ceil(cy + r));
    for (let j = y0; j <= y1; j++) {
      const dy = (j + 0.5 - cy) / r;
      for (let i = x0; i <= x1; i++) {
        const dx = (i + 0.5 - cx) / r;
        const k = kernel(dx * dx + dy * dy);
        if (k) field[j * W + i] += b.w * k;
      }
    }
  }
  const table = lut(col.stops, col.alpha);
  const img = ctx.createImageData(W, H);
  const d = img.data;
  for (let n = 0; n < field.length; n++) {
    if (!field[n]) continue;
    const i = Math.min(255, Math.round((field[n] / f.scale) * 255)) * 4;
    d[n * 4] = table[i]; d[n * 4 + 1] = table[i + 1]; d[n * 4 + 2] = table[i + 2]; d[n * 4 + 3] = table[i + 3];
  }
  ctx.putImageData(img, 0, 0);
}
