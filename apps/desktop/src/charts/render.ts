// Canvas painter: grid, price series, indicators, drawings, crosshair. Reads only the Frame.
import { axisTag, paintDrawing } from "./drawings";
import { axisLabel, decimalsFor, fmtFull, fmtPrice, fmtVal, idxAt, isIntraday, niceTicks, plotR, xOf, yOf, type Frame, type IndicatorResult, type PaneFrame } from "./model";

const BAND_KINDS = ["bb", "keltner", "donchian"];

export const visibleRange = (f: Frame): [number, number] => [Math.max(0, Math.floor(idxAt(f, 0)) - 1), Math.min(f.bars.length - 1, Math.ceil(f.rightIdx) + 1)];

/** Series colors: lines take successive palette slots; histograms color themselves by sign. */
export function seriesColors(res: IndicatorResult, color0: number, c: Frame["c"]): (string | null)[] {
  let k = 0;
  return res.series.map((s) => {
    if (s.style === "hist" || s.style === "volume") return null;
    if (res.kind === "supertrend") return s.name === "Up" ? c.green : c.red;
    if (BAND_KINDS.includes(res.kind)) return c.series[color0 % c.series.length];
    return c.series[(color0 + k++) % c.series.length];
  });
}

/** Vertical value range of every pane for the visible bars (mutates `lo`/`hi`). */
export function fitPanes(f: Frame) {
  const [i0, i1] = visibleRange(f);
  for (const p of f.panes) {
    let lo = Infinity, hi = -Infinity;
    const take = (v: number | null | undefined) => {
      if (v != null && Number.isFinite(v)) { lo = Math.min(lo, v); hi = Math.max(hi, v); }
    };
    if (p.main) {
      for (let i = i0; i <= i1; i++) {
        const b = f.disp[i];
        if (!b) continue;
        if (f.type === "line" || f.type === "area") take(b.close); else { take(b.low); take(b.high); }
        const cv = f.compare?.values[i];
        take(cv);
      }
    } else if (p.res) {
      let zero = false;
      for (const s of p.res.series) {
        if (s.style === "hist" || s.style === "volume") zero = true;
        for (let i = i0; i <= i1; i++) take(s.values[i - s.shift] ?? null);
      }
      if (zero) take(0);
      for (const l of p.res.levels) take(l);
      if (p.res.kind === "volume") lo = 0;
      if (p.res.y_min != null) lo = p.res.y_min;
      if (p.res.y_max != null) hi = p.res.y_max;
    }
    if (!Number.isFinite(lo) || !Number.isFinite(hi)) { lo = 0; hi = 1; }
    if (hi - lo < 1e-9) { lo -= 1; hi += 1; }
    const fixed = !p.main && p.res?.y_min != null && p.res?.y_max != null;
    if (!fixed) {
      if (p.main && p.log && lo > 0) {
        const a = Math.log(lo), b = Math.log(hi), pad = (b - a) * 0.06;
        lo = Math.exp(a - pad); hi = Math.exp(b + pad);
      } else {
        const pad = (hi - lo) * (p.main ? 0.06 : 0.08);
        lo = p.res?.kind === "volume" ? 0 : lo - pad;
        hi += pad;
      }
    }
    p.lo = lo; p.hi = hi;
  }
}

export function paint(ctx: CanvasRenderingContext2D, f: Frame) {
  const { c, W, H } = f;
  const R = plotR(f);
  ctx.clearRect(0, 0, W, H);
  ctx.fillStyle = c.ink;
  ctx.fillRect(0, 0, W, H);
  ctx.lineWidth = 1;
  ctx.textAlign = "left";

  const [i0, i1] = visibleRange(f);
  const intraday = isIntraday(f.bars);
  const gridBottom = H - f.axisH;

  // Time grid and axis labels.
  const stepBars = Math.max(1, Math.ceil(95 / f.spacing));
  const first = Math.max(0, Math.ceil(i0 / stepBars) * stepBars);
  ctx.strokeStyle = c.panel2;
  ctx.fillStyle = c.dim;
  ctx.font = `11px ${c.font}`;
  ctx.textBaseline = "middle";
  let prevT: number | null = first - stepBars >= 0 ? f.bars[first - stepBars]?.t ?? null : null;
  for (let i = first; i <= i1; i += stepBars) {
    const b = f.bars[i];
    if (!b) break;
    const x = Math.round(xOf(f, i)) + 0.5;
    if (x < 0 || x > R) continue;
    ctx.beginPath(); ctx.moveTo(x, 0); ctx.lineTo(x, gridBottom); ctx.stroke();
    ctx.textAlign = "center";
    ctx.fillText(axisLabel(b.t, prevT, intraday), Math.min(Math.max(x, 24), R - 24), gridBottom + f.axisH / 2);
    prevT = b.t;
  }
  ctx.textAlign = "left";
  ctx.strokeStyle = c.line;
  ctx.beginPath(); ctx.moveTo(0, gridBottom + 0.5); ctx.lineTo(W, gridBottom + 0.5); ctx.stroke();
  ctx.beginPath(); ctx.moveTo(R + 0.5, 0); ctx.lineTo(R + 0.5, gridBottom); ctx.stroke();

  // Panes.
  f.panes.forEach((p, pi) => {
    if (pi > 0) { ctx.strokeStyle = c.line; ctx.beginPath(); ctx.moveTo(0, p.top - 0.5); ctx.lineTo(W, p.top - 0.5); ctx.stroke(); }
    paintAxis(ctx, f, p);
    ctx.save();
    ctx.beginPath(); ctx.rect(0, p.top, R, p.h); ctx.clip();
    if (p.main) paintMain(ctx, f, p, i0, i1); else paintIndicator(ctx, f, p, i0, i1);
    ctx.restore();
  });

  // Drawings live on the main pane.
  const main = f.panes[0];
  for (const d of f.drawings) paintDrawing(ctx, f, main, d, d.id === f.selected);
  if (f.draft) paintDrawing(ctx, f, main, f.draft, true);
  if (f.measure) paintDrawing(ctx, f, main, f.measure, false);

  // Last price tag.
  const lb = f.bars[f.bars.length - 1];
  if (lb) {
    const y = yOf(main, lb.close);
    if (y >= main.top && y <= main.top + main.h) {
      const prev = f.bars[f.bars.length - 2]?.close ?? lb.open;
      const col = lb.close >= prev ? c.green : c.red;
      ctx.save();
      ctx.beginPath(); ctx.rect(0, main.top, R, main.h); ctx.clip();
      ctx.strokeStyle = col; ctx.setLineDash([2, 3]);
      ctx.beginPath(); ctx.moveTo(0, Math.round(y) + 0.5); ctx.lineTo(R, Math.round(y) + 0.5); ctx.stroke();
      ctx.restore();
      axisTag(ctx, f, y, fmtPrice(lb.close, (main.hi - main.lo) / 200), col, c.ink);
    }
  }

  // Crosshair.
  if (f.hover) {
    const hi = Math.max(0, Math.min(f.bars.length - 1, Math.round(idxAt(f, f.hover.x))));
    const x = Math.round(xOf(f, hi)) + 0.5;
    ctx.save();
    ctx.strokeStyle = c.dim;
    ctx.setLineDash([3, 3]);
    ctx.beginPath(); ctx.moveTo(x, 0); ctx.lineTo(x, gridBottom); ctx.stroke();
    const p = f.panes[f.hover.pane];
    if (p) {
      const y = Math.round(f.hover.y) + 0.5;
      ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(R, y); ctx.stroke();
      ctx.setLineDash([]);
      const v = valueAt(p, f.hover.y);
      axisTag(ctx, f, f.hover.y, p.main ? fmtPrice(v, (p.hi - p.lo) / 200) : fmtVal(v), c.panel2, c.cream);
    }
    ctx.setLineDash([]);
    const bar = f.bars[hi];
    if (bar) {
      const label = fmtFull(bar.t, intraday);
      ctx.font = `11px ${c.font}`;
      const w = ctx.measureText(label).width + 12;
      const tx = Math.max(0, Math.min(x - w / 2, R - w));
      ctx.fillStyle = c.panel2;
      ctx.fillRect(tx, gridBottom + 1, w, f.axisH - 1);
      ctx.fillStyle = c.cream;
      ctx.textAlign = "left"; ctx.textBaseline = "middle";
      ctx.fillText(label, tx + 6, gridBottom + f.axisH / 2);
    }
    ctx.restore();
  }
}

function valueAt(p: PaneFrame, y: number): number {
  const a = p.log ? Math.log(p.lo) : p.lo, b = p.log ? Math.log(p.hi) : p.hi;
  const v = a + (1 - (y - p.top) / p.h) * (b - a);
  return p.log ? Math.exp(v) : v;
}

function paintAxis(ctx: CanvasRenderingContext2D, f: Frame, p: PaneFrame) {
  const { c } = f;
  const R = plotR(f);
  const { ticks, step } = niceTicks(p.lo, p.hi, Math.max(2, Math.floor(p.h / 42)));
  ctx.font = `11px ${c.mono}`;
  ctx.textBaseline = "middle";
  ctx.textAlign = "left";
  for (const v of ticks) {
    const y = Math.round(yOf(p, v)) + 0.5;
    if (y < p.top + 6 || y > p.top + p.h - 6) continue;
    ctx.strokeStyle = c.panel2;
    ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(R, y); ctx.stroke();
    ctx.fillStyle = c.dim;
    const d = decimalsFor(step);
    ctx.fillText(!p.main && Math.abs(v) >= 1e4 ? fmtVal(v) : v.toLocaleString("en-US", { minimumFractionDigits: d, maximumFractionDigits: d }), R + 5, y);
    if (p.main && f.compare && f.pctBase) {
      ctx.fillStyle = c.faint;
      const pct = (v / f.pctBase - 1) * 100;
      ctx.fillText(`${pct >= 0 ? "+" : ""}${pct.toFixed(1)}%`, 6, y);
    }
  }
}

function line(ctx: CanvasRenderingContext2D, f: Frame, p: PaneFrame, vals: (number | null)[], shift: number, i0: number, i1: number) {
  ctx.beginPath();
  let pen = false;
  for (let i = Math.max(0, i0 - shift - 1); i <= Math.min(vals.length - 1, i1 - shift + 1); i++) {
    const v = vals[i];
    if (v == null) { pen = false; continue; }
    const x = xOf(f, i + shift), y = yOf(p, v);
    if (pen) ctx.lineTo(x, y); else ctx.moveTo(x, y);
    pen = true;
  }
  ctx.stroke();
}

function fillBetween(ctx: CanvasRenderingContext2D, f: Frame, p: PaneFrame, a: IndicatorResult["series"][number], b: IndicatorResult["series"][number], i0: number, i1: number, color: string) {
  ctx.fillStyle = color;
  ctx.globalAlpha = 0.1;
  let run: number[] = [];
  const flush = () => {
    if (run.length > 1) {
      ctx.beginPath();
      run.forEach((i, k) => { const x = xOf(f, i + a.shift), y = yOf(p, a.values[i] as number); if (k) ctx.lineTo(x, y); else ctx.moveTo(x, y); });
      for (let k = run.length - 1; k >= 0; k--) ctx.lineTo(xOf(f, run[k] + b.shift), yOf(p, b.values[run[k] - a.shift + b.shift] as number));
      ctx.closePath();
      ctx.fill();
    }
    run = [];
  };
  for (let i = Math.max(0, i0 - 1); i <= Math.min(a.values.length - 1, i1 + 1); i++) {
    const j = i - a.shift + b.shift;
    if (a.values[i] != null && b.values[j] != null) run.push(i); else flush();
  }
  flush();
  ctx.globalAlpha = 1;
}

function paintSeries(ctx: CanvasRenderingContext2D, f: Frame, p: PaneFrame, res: IndicatorResult, color0: number, i0: number, i1: number) {
  const cols = seriesColors(res, color0, f.c);
  const zeroY = yOf(p, 0);
  res.series.forEach((s, si) => {
    const col = cols[si];
    if (s.fill_to != null && col) fillBetween(ctx, f, p, s, res.series[s.fill_to], i0, i1, col);
    if (s.style === "hist" || s.style === "volume") {
      const bw = Math.max(1, Math.floor(f.spacing * 0.7));
      for (let i = Math.max(0, i0); i <= Math.min(s.values.length - 1, i1); i++) {
        const v = s.values[i];
        if (v == null) continue;
        const up = s.style === "volume" ? f.bars[i].close >= f.bars[i].open : v >= 0;
        ctx.fillStyle = up ? f.c.green : f.c.red;
        ctx.globalAlpha = s.style === "volume" ? 0.55 : 0.8;
        const y = yOf(p, v), x = Math.round(xOf(f, i) - bw / 2);
        ctx.fillRect(x, Math.min(y, zeroY), bw, Math.max(1, Math.abs(zeroY - y)));
      }
      ctx.globalAlpha = 1;
      return;
    }
    ctx.strokeStyle = col ?? f.c.cream;
    ctx.fillStyle = col ?? f.c.cream;
    ctx.lineWidth = 1.25;
    ctx.setLineDash([]);
    if (s.style === "dots") {
      for (let i = Math.max(0, i0); i <= Math.min(s.values.length - 1, i1); i++) {
        const v = s.values[i];
        if (v == null) continue;
        ctx.fillStyle = v < f.bars[i].close ? f.c.green : f.c.red;
        const x = xOf(f, i), y = yOf(p, v);
        ctx.fillRect(x - 1.5, y - 1.5, 3, 3);
      }
      return;
    }
    if (BAND_KINDS.includes(res.kind) && s.name === "Middle") { ctx.globalAlpha = 0.6; ctx.setLineDash([4, 3]); }
    line(ctx, f, p, s.values, s.shift, i0, i1);
    ctx.setLineDash([]);
    ctx.globalAlpha = 1;
  });
  ctx.lineWidth = 1;
}

function paintMain(ctx: CanvasRenderingContext2D, f: Frame, p: PaneFrame, i0: number, i1: number) {
  const { c } = f;
  const bw = Math.max(1, Math.floor(f.spacing * 0.7));
  if (f.type === "line" || f.type === "area") {
    ctx.beginPath();
    let started = false;
    for (let i = i0; i <= i1; i++) {
      const b = f.disp[i];
      if (!b) continue;
      const x = xOf(f, i), y = yOf(p, b.close);
      if (started) ctx.lineTo(x, y); else ctx.moveTo(x, y);
      started = true;
    }
    if (f.type === "area" && started) {
      const x1 = xOf(f, Math.min(i1, f.disp.length - 1)), x0 = xOf(f, Math.max(i0, 0));
      ctx.save();
      ctx.lineTo(x1, p.top + p.h); ctx.lineTo(x0, p.top + p.h); ctx.closePath();
      ctx.fillStyle = c.link; ctx.globalAlpha = 0.14; ctx.fill();
      ctx.restore();
    }
    ctx.strokeStyle = c.link; ctx.lineWidth = 1.5; ctx.setLineDash([]);
    ctx.beginPath();
    started = false;
    for (let i = i0; i <= i1; i++) {
      const b = f.disp[i];
      if (!b) continue;
      const x = xOf(f, i), y = yOf(p, b.close);
      if (started) ctx.lineTo(x, y); else ctx.moveTo(x, y);
      started = true;
    }
    ctx.stroke();
  } else {
    for (let i = i0; i <= i1; i++) {
      const b = f.disp[i];
      if (!b) continue;
      const up = b.close >= b.open;
      const col = up ? c.green : c.red;
      const x = Math.round(xOf(f, i));
      const yh = yOf(p, b.high), yl = yOf(p, b.low), yo = yOf(p, b.open), yc = yOf(p, b.close);
      ctx.strokeStyle = col; ctx.fillStyle = col; ctx.lineWidth = 1;
      if (f.type === "ohlc") {
        const t = Math.max(2, Math.floor(f.spacing * 0.35));
        ctx.beginPath();
        ctx.moveTo(x + 0.5, yh); ctx.lineTo(x + 0.5, yl);
        ctx.moveTo(x - t, Math.round(yo) + 0.5); ctx.lineTo(x + 0.5, Math.round(yo) + 0.5);
        ctx.moveTo(x + 0.5, Math.round(yc) + 0.5); ctx.lineTo(x + t, Math.round(yc) + 0.5);
        ctx.stroke();
      } else {
        ctx.beginPath(); ctx.moveTo(x + 0.5, yh); ctx.lineTo(x + 0.5, yl); ctx.stroke();
        ctx.fillRect(Math.round(x - bw / 2), Math.min(yo, yc), bw, Math.max(1, Math.abs(yc - yo)));
      }
    }
  }
  for (const o of f.overlays) paintSeries(ctx, f, p, o.res, o.color0, i0, i1);

  if (f.compare) {
    ctx.strokeStyle = c.coral; ctx.lineWidth = 1.5; ctx.setLineDash([]);
    line(ctx, f, p, f.compare.values, 0, i0, i1);
    ctx.lineWidth = 1;
  }
}

function paintIndicator(ctx: CanvasRenderingContext2D, f: Frame, p: PaneFrame, i0: number, i1: number) {
  const res = p.res;
  if (!res) return;
  const R = plotR(f);
  ctx.strokeStyle = f.c.faint;
  ctx.setLineDash([2, 4]);
  for (const l of res.levels) {
    const y = Math.round(yOf(p, l)) + 0.5;
    ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(R, y); ctx.stroke();
  }
  ctx.setLineDash([]);
  paintSeries(ctx, f, p, res, p.color0, i0, i1);
}
