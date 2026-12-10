// Shared chart types, coordinate math and formatting. Pure: no DOM, no Solid.
import type { IndicatorResult } from "../lib/bindings/IndicatorResult";
import type { Bar } from "../lib/types";

export type { Bar, IndicatorResult };
export type ChartType = "candle" | "ha" | "line" | "area" | "ohlc";

export const CHART_TYPES: [ChartType, string, string][] = [
  ["candle", "Candles", "Open-high-low-close boxes: green when the bar closed up, red when down"],
  ["ha", "Heikin-Ashi", "Candles built from averaged prices: smoother, trends show as runs of one color"],
  ["ohlc", "OHLC bars", "A vertical high-low line with ticks for the open (left) and close (right)"],
  ["line", "Line", "Closing prices joined by a line"],
  ["area", "Area", "Closing price line with the area below it shaded"],
];

export function heikinAshi(bars: Bar[]): Bar[] {
  const out: Bar[] = [];
  for (let i = 0; i < bars.length; i++) {
    const b = bars[i];
    const close = (b.open + b.high + b.low + b.close) / 4;
    const open = i === 0 ? (b.open + b.close) / 2 : (out[i - 1].open + out[i - 1].close) / 2;
    out.push({ ...b, open, close, high: Math.max(b.high, open, close), low: Math.min(b.low, open, close) });
  }
  return out;
}

// ---------------------------------------------------------------- drawings

export type DrawKind = "trend" | "ray" | "hline" | "vline" | "rect" | "channel" | "fib" | "fibext" | "text" | "measure";
/** A chart point: Unix seconds and price, so a drawing survives interval changes. */
export interface Pt { t: number; p: number }
export interface Drawing { id: string; kind: DrawKind; pts: Pt[]; text?: string }

export const POINTS_NEEDED: Record<DrawKind, number> = { trend: 2, ray: 2, hline: 1, vline: 1, rect: 2, channel: 3, fib: 2, fibext: 3, text: 1, measure: 2 };
export const FIB_LEVELS = [0, 0.236, 0.382, 0.5, 0.618, 0.786, 1];
export const FIB_EXT_LEVELS = [0, 0.618, 1, 1.272, 1.618, 2.618];

export const DRAW_TOOLS: { kind: DrawKind | "cursor"; label: string; tip: string }[] = [
  { kind: "cursor", label: "Select", tip: "Select, move and pan. Drag a drawing to move it, drag its dots to reshape it; Delete removes the selected drawing" },
  { kind: "trend", label: "Trend line", tip: "Trend line: click two points" },
  { kind: "ray", label: "Ray", tip: "Ray: a line from the first point through the second, extended to the right edge" },
  { kind: "hline", label: "Horizontal", tip: "Horizontal line at a price: one click" },
  { kind: "vline", label: "Vertical", tip: "Vertical line at a time: one click" },
  { kind: "rect", label: "Rectangle", tip: "Rectangle: click two opposite corners" },
  { kind: "channel", label: "Channel", tip: "Parallel channel: click two points for the baseline, then a third for the width" },
  { kind: "fib", label: "Fib retracement", tip: "Fibonacci retracement: click the start and end of a move; levels 0 to 1 mark pullback zones" },
  { kind: "fibext", label: "Fib extension", tip: "Fibonacci extension: click the start, the end of the first move, then where the pullback ends; levels project the next leg" },
  { kind: "text", label: "Text", tip: "Text note: click where it goes, then type" },
  { kind: "measure", label: "Measure", tip: "Measure: click two points to read the price move, percent, bars and time between them (not saved)" },
];

// ---------------------------------------------------------------- time <-> bar index

function tailStep(bars: { t: number }[]): number {
  const n = bars.length;
  if (n < 2) return 86400;
  const k = Math.min(20, n - 1);
  return Math.max(1, (bars[n - 1].t - bars[n - 1 - k].t) / k);
}

/** Fractional bar index of a time; extrapolates beyond both ends by the recent bar spacing. */
export function idxOfTime(bars: { t: number }[], t: number): number {
  const n = bars.length;
  if (n === 0) return 0;
  if (n === 1) return (t - bars[0].t) / 86400;
  if (t <= bars[0].t) return (t - bars[0].t) / tailStep(bars);
  if (t >= bars[n - 1].t) return n - 1 + (t - bars[n - 1].t) / tailStep(bars);
  let lo = 0, hi = n - 1;
  while (hi - lo > 1) {
    const mid = (lo + hi) >> 1;
    if (bars[mid].t <= t) lo = mid; else hi = mid;
  }
  return lo + (t - bars[lo].t) / (bars[hi].t - bars[lo].t);
}

export function timeOfIdx(bars: { t: number }[], i: number): number {
  const n = bars.length;
  if (n === 0) return 0;
  if (n === 1) return bars[0].t + i * 86400;
  if (i <= 0) return bars[0].t + i * tailStep(bars);
  if (i >= n - 1) return bars[n - 1].t + (i - (n - 1)) * tailStep(bars);
  const lo = Math.floor(i);
  return bars[lo].t + (i - lo) * (bars[lo + 1].t - bars[lo].t);
}

// ---------------------------------------------------------------- frame geometry

export interface Colors {
  ink: string; panel: string; panel2: string; line: string; cream: string; dim: string; faint: string;
  coral: string; gold: string; green: string; red: string; link: string; teal: string; font: string; mono: string;
  /** Indicator line colors, cycled per series. */
  series: string[];
}

export function readColors(): Colors {
  const css = getComputedStyle(document.documentElement);
  const v = (n: string) => css.getPropertyValue(n).trim();
  const c = { ink: v("--ink"), panel: v("--panel"), panel2: v("--panel-2"), line: v("--line"), cream: v("--cream"), dim: v("--dim"), faint: v("--faint"), coral: v("--coral"), gold: v("--gold"), green: v("--green"), red: v("--red"), link: v("--link"), teal: v("--teal"), font: v("--font-ui"), mono: v("--font-mono") };
  return { ...c, series: [c.gold, c.link, c.teal, c.coral, c.green, c.red] };
}

export interface PaneFrame {
  key: string;
  main: boolean;
  top: number;
  h: number;
  lo: number;
  hi: number;
  log: boolean;
  res?: IndicatorResult;
  /** Index into the series color cycle where this pane's series start. */
  color0: number;
}

export interface Frame {
  W: number;
  H: number;
  axisW: number;
  axisH: number;
  spacing: number;
  /** Logical bar index at the right edge of the plot area. */
  rightIdx: number;
  type: ChartType;
  bars: Bar[];
  disp: Bar[];
  panes: PaneFrame[];
  overlays: { res: IndicatorResult; color0: number }[];
  compare: { symbol: string; values: (number | null)[] } | null;
  pctBase: number | null;
  hover: { x: number; y: number; pane: number } | null;
  c: Colors;
  drawings: Drawing[];
  selected: string | null;
  draft: Drawing | null;
  measure: Drawing | null;
  symbol: string;
}

export const plotR = (f: Frame) => f.W - f.axisW;
export const xOf = (f: Frame, i: number) => plotR(f) - (f.rightIdx - i) * f.spacing;
export const idxAt = (f: Frame, x: number) => f.rightIdx - (plotR(f) - x) / f.spacing;
const tr = (p: PaneFrame, v: number) => (p.log ? Math.log(Math.max(v, 1e-9)) : v);
export const yOf = (p: PaneFrame, v: number) => {
  const a = tr(p, p.lo), b = tr(p, p.hi);
  return p.top + (1 - (tr(p, v) - a) / (b - a || 1)) * p.h;
};
export const valAt = (p: PaneFrame, y: number) => {
  const a = tr(p, p.lo), b = tr(p, p.hi);
  const v = a + (1 - (y - p.top) / p.h) * (b - a);
  return p.log ? Math.exp(v) : v;
};
export const paneAt = (f: Frame, y: number) => f.panes.findIndex((p) => y >= p.top && y < p.top + p.h);

export const toPix = (f: Frame, p: PaneFrame, pt: Pt) => ({ x: xOf(f, idxOfTime(f.bars, pt.t)), y: yOf(p, pt.p) });
export const fromPix = (f: Frame, p: PaneFrame, x: number, y: number): Pt => ({ t: timeOfIdx(f.bars, idxAt(f, x)), p: valAt(p, y) });

// ---------------------------------------------------------------- formatting

export function niceTicks(min: number, max: number, count: number): { ticks: number[]; step: number } {
  const span = max - min;
  if (!(span > 0)) return { ticks: [min], step: 1 };
  const raw = span / Math.max(1, count);
  const mag = 10 ** Math.floor(Math.log10(raw));
  const f = raw / mag;
  const step = (f < 1.5 ? 1 : f < 3 ? 2 : f < 7 ? 5 : 10) * mag;
  const ticks: number[] = [];
  for (let v = Math.ceil(min / step) * step; v <= max + step * 1e-9; v += step) ticks.push(Math.abs(v) < step * 1e-9 ? 0 : v);
  return { ticks, step };
}

export const decimalsFor = (step: number) => Math.min(6, Math.max(0, -Math.floor(Math.log10(step) + 1e-9)));
/** Price text: at least cents for prices of 1 and up, at least 4 decimals below 1. */
export const fmtPrice = (v: number, step = 0.01) => {
  const d = Math.min(6, Math.max(decimalsFor(step), Math.abs(v) >= 1 ? 2 : 4));
  return v.toLocaleString("en-US", { minimumFractionDigits: d, maximumFractionDigits: d });
};
export const fmtVal = (v: number | null | undefined) => {
  if (v == null || !Number.isFinite(v)) return "—";
  const a = Math.abs(v);
  if (a >= 1e9) return `${(v / 1e9).toFixed(2)}B`;
  if (a >= 1e6) return `${(v / 1e6).toFixed(2)}M`;
  if (a >= 1e4) return `${(v / 1e3).toFixed(1)}K`;
  return v.toFixed(a >= 100 ? 2 : a >= 1 ? 3 : 4);
};

const NY = "America/New_York";
const f = (o: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat("en-US", { timeZone: NY, ...o });
const FMT = {
  time: f({ hour: "2-digit", minute: "2-digit", hour12: false }),
  day: f({ month: "short", day: "numeric" }),
  month: f({ month: "short" }),
  year: f({ year: "numeric" }),
  full: f({ year: "numeric", month: "short", day: "numeric" }),
  fullTime: f({ year: "numeric", month: "short", day: "numeric", hour: "2-digit", minute: "2-digit", hour12: false }),
};

export const isIntraday = (bars: { t: number }[]) => {
  if (bars.length < 3) return false;
  const m = bars.length >> 1;
  return bars[m + 1].t - bars[m].t < 20 * 3600;
};
export const fmtFull = (t: number, intraday: boolean) => (intraday ? FMT.fullTime : FMT.full).format(new Date(t * 1000));

/** Axis label for a bar: time on intraday charts (date when the day changes), else day, month or year. */
export function axisLabel(t: number, prevT: number | null, intraday: boolean): string {
  const d = new Date(t * 1000);
  if (intraday) {
    const newDay = prevT == null || FMT.day.format(d) !== FMT.day.format(new Date(prevT * 1000));
    return newDay ? FMT.day.format(d) : FMT.time.format(d);
  }
  if (prevT != null && FMT.year.format(d) !== FMT.year.format(new Date(prevT * 1000))) return FMT.year.format(d);
  if (prevT != null && FMT.month.format(d) !== FMT.month.format(new Date(prevT * 1000))) return FMT.month.format(d);
  return FMT.day.format(d);
}

export const uid = () => Math.random().toString(36).slice(2, 9);

export function fmtDuration(sec: number): string {
  const s = Math.abs(sec);
  if (s < 3600) return `${Math.round(s / 60)}m`;
  if (s < 86400 * 1.5) return `${(s / 3600).toFixed(1)}h`;
  return `${Math.round(s / 86400)}d`;
}
