// Drawing tools: geometry, hit testing, painting and per-symbol persistence.
import { FIB_EXT_LEVELS, FIB_LEVELS, fmtDuration, fmtPrice, idxOfTime, plotR, toPix, yOf, type Drawing, type Frame, type PaneFrame } from "./model";

type Seg = [number, number, number, number];
type Box = [number, number, number, number];
interface Level { y: number; x1: number; x2: number; label: string }
interface Shape {
  segs: Seg[];
  rect?: Box;
  handles: { x: number; y: number }[];
  levels: Level[];
  /** Text box of a note or measure readout. */
  label?: { box: Box; lines: string[] };
}

const dist = (px: number, py: number, [x1, y1, x2, y2]: Seg) => {
  const dx = x2 - x1, dy = y2 - y1;
  const l2 = dx * dx + dy * dy;
  const t = l2 === 0 ? 0 : Math.max(0, Math.min(1, ((px - x1) * dx + (py - y1) * dy) / l2));
  return Math.hypot(px - (x1 + t * dx), py - (y1 + t * dy));
};

export function measureLines(f: Frame, d: Drawing): string[] {
  const [a, b] = d.pts;
  if (!b) return [];
  const dp = b.p - a.p;
  const bars = Math.round(idxOfTime(f.bars, b.t) - idxOfTime(f.bars, a.t));
  return [`${dp >= 0 ? "+" : ""}${fmtPrice(dp)} (${dp >= 0 ? "+" : ""}${((dp / a.p) * 100).toFixed(2)}%)`, `${bars} bars, ${fmtDuration(b.t - a.t)}`];
}

function shape(f: Frame, m: PaneFrame, d: Drawing, ctx?: CanvasRenderingContext2D): Shape {
  const pts = d.pts.map((p) => toPix(f, m, p));
  const R = plotR(f), top = m.top, bot = m.top + m.h;
  const [a, b, c] = pts;
  const out: Shape = { segs: [], handles: pts, levels: [] };
  const price = (p: number) => fmtPrice(p, Math.max(1e-6, (m.hi - m.lo) / 200));
  switch (d.kind) {
    case "trend":
      if (b) out.segs.push([a.x, a.y, b.x, b.y]);
      break;
    case "ray":
      if (b) {
        const dx = b.x - a.x, dy = b.y - a.y;
        const k = dx > 0 ? (R - a.x) / dx : dx < 0 ? (0 - a.x) / dx : dy !== 0 ? ((dy > 0 ? bot : top) - a.y) / dy : 0;
        out.segs.push([a.x, a.y, a.x + dx * k, a.y + dy * k]);
      }
      break;
    case "hline":
      out.segs.push([0, a.y, R, a.y]);
      break;
    case "vline":
      out.segs.push([a.x, top, a.x, bot]);
      break;
    case "rect":
      if (b) out.rect = [Math.min(a.x, b.x), Math.min(a.y, b.y), Math.abs(b.x - a.x), Math.abs(b.y - a.y)];
      break;
    case "channel":
      if (b) {
        out.segs.push([a.x, a.y, b.x, b.y]);
        if (c) {
          const dx = b.x - a.x;
          const base = dx === 0 ? a.y : a.y + ((b.y - a.y) * (c.x - a.x)) / dx;
          const off = c.y - base;
          out.segs.push([a.x, a.y + off, b.x, b.y + off]);
        }
      }
      break;
    case "fib":
      if (b) {
        out.segs.push([a.x, a.y, b.x, b.y]);
        const [pa, pb] = d.pts;
        for (const l of FIB_LEVELS) {
          const p = pb.p + (pa.p - pb.p) * l;
          const y = yOf(m, p);
          const x1 = Math.min(a.x, b.x);
          out.levels.push({ y, x1, x2: R, label: `${l} (${price(p)})` });
          out.segs.push([x1, y, R, y]);
        }
      }
      break;
    case "fibext":
      if (b) {
        out.segs.push([a.x, a.y, b.x, b.y]);
        if (c) {
          out.segs.push([b.x, b.y, c.x, c.y]);
          const [pa, pb, pc] = d.pts;
          for (const l of FIB_EXT_LEVELS) {
            const p = pc.p + (pb.p - pa.p) * l;
            const y = yOf(m, p);
            out.levels.push({ y, x1: c.x, x2: R, label: `${l} (${price(p)})` });
            out.segs.push([c.x, y, R, y]);
          }
        }
      }
      break;
    case "text": {
      const text = d.text ?? "";
      let w = 40;
      if (ctx) { ctx.font = `12px ${f.c.font}`; w = ctx.measureText(text).width + 12; }
      out.label = { box: [a.x, a.y - 9, w, 18], lines: [text] };
      out.rect = out.label.box;
      break;
    }
    case "measure":
      if (b) {
        out.rect = [Math.min(a.x, b.x), Math.min(a.y, b.y), Math.abs(b.x - a.x), Math.abs(b.y - a.y)];
        out.segs.push([a.x, a.y, b.x, b.y]);
        const lines = measureLines(f, d);
        let w = 120;
        if (ctx) { ctx.font = `11px ${f.c.mono}`; w = Math.max(...lines.map((l) => ctx.measureText(l).width)) + 12; }
        const bx = Math.max(2, Math.min(b.x + 8, R - w - 2));
        const by = Math.max(top + 2, Math.min(b.y - 17, bot - 40));
        out.label = { box: [bx, by, w, 34], lines };
      }
      break;
  }
  return out;
}

/** "handle:<i>" when a corner/end dot is hit, "body" when the shape is, else null. */
export function hitDrawing(f: Frame, m: PaneFrame, d: Drawing, x: number, y: number): { handle: number } | "body" | null {
  const s = shape(f, m, d);
  const h = s.handles.findIndex((p) => Math.hypot(p.x - x, p.y - y) <= 7);
  if (h >= 0) return { handle: h };
  if (s.segs.some((g) => dist(x, y, g) <= 5)) return "body";
  if (s.rect) {
    const [rx, ry, rw, rh] = s.rect;
    const inside = x >= rx && x <= rx + rw && y >= ry && y <= ry + rh;
    if (d.kind === "rect" || d.kind === "measure") {
      const edge = inside && (x - rx < 5 || rx + rw - x < 5 || y - ry < 5 || ry + rh - y < 5);
      return edge || inside ? "body" : null;
    }
    if (inside) return "body";
  }
  return null;
}

export function paintDrawing(ctx: CanvasRenderingContext2D, f: Frame, m: PaneFrame, d: Drawing, selected: boolean) {
  const c = f.c;
  const s = shape(f, m, d, ctx);
  const R = plotR(f);
  const [pa, pb] = d.pts;
  const color = d.kind === "fib" || d.kind === "fibext" ? c.gold : d.kind === "text" ? c.cream : d.kind === "measure" ? ((pb?.p ?? 0) >= (pa?.p ?? 0) ? c.green : c.red) : c.link;
  ctx.save();
  ctx.beginPath();
  ctx.rect(0, m.top, R, m.h);
  ctx.clip();
  ctx.strokeStyle = color;
  ctx.fillStyle = color;
  ctx.lineWidth = selected ? 2 : 1;
  ctx.setLineDash([]);

  if (d.kind === "rect" && s.rect) {
    ctx.globalAlpha = 0.12;
    ctx.fillRect(...s.rect);
    ctx.globalAlpha = 1;
    ctx.strokeRect(s.rect[0] + 0.5, s.rect[1] + 0.5, s.rect[2], s.rect[3]);
  } else if (d.kind === "measure" && s.rect) {
    ctx.globalAlpha = 0.14;
    ctx.fillRect(...s.rect);
    ctx.globalAlpha = 1;
    ctx.setLineDash([4, 3]);
    ctx.strokeRect(s.rect[0] + 0.5, s.rect[1] + 0.5, s.rect[2], s.rect[3]);
    ctx.setLineDash([]);
  } else if (d.kind === "channel" && s.segs.length === 2) {
    const [l1, l2] = s.segs;
    ctx.globalAlpha = 0.1;
    ctx.beginPath();
    ctx.moveTo(l1[0], l1[1]); ctx.lineTo(l1[2], l1[3]); ctx.lineTo(l2[2], l2[3]); ctx.lineTo(l2[0], l2[1]);
    ctx.closePath();
    ctx.fill();
    ctx.globalAlpha = 1;
  } else if (d.kind === "fib" || d.kind === "fibext") {
    // Alternating bands between neighbouring levels.
    ctx.globalAlpha = 0.07;
    for (let i = 0; i + 1 < s.levels.length; i += 2) {
      const [u, v] = [s.levels[i], s.levels[i + 1]];
      ctx.fillRect(u.x1, Math.min(u.y, v.y), u.x2 - u.x1, Math.abs(v.y - u.y));
    }
    ctx.globalAlpha = 1;
  }

  // Lines. Fib levels are drawn dimmer with labels; the diagonal guide is dashed.
  s.segs.forEach((g, i) => {
    const guide = (d.kind === "fib" && i === 0) || (d.kind === "fibext" && i < 2);
    const lvl = (d.kind === "fib" || d.kind === "fibext") && !guide;
    ctx.setLineDash(guide ? [4, 4] : []);
    ctx.globalAlpha = lvl ? 0.85 : 1;
    ctx.lineWidth = selected && !lvl ? 2 : 1;
    ctx.beginPath();
    ctx.moveTo(g[0], g[1] + (lvl ? 0.5 : 0));
    ctx.lineTo(g[2], g[3] + (lvl ? 0.5 : 0));
    ctx.stroke();
  });
  ctx.globalAlpha = 1;
  ctx.setLineDash([]);

  ctx.font = `11px ${c.mono}`;
  ctx.textBaseline = "bottom";
  for (const l of s.levels) {
    ctx.fillStyle = color;
    ctx.fillText(l.label, l.x1 + 4, l.y - 2);
  }

  if (s.label) {
    const [x, y, w, h] = s.label.box;
    ctx.fillStyle = c.panel;
    ctx.fillRect(x, y, w, h);
    ctx.strokeStyle = d.kind === "measure" ? color : c.line;
    ctx.lineWidth = 1;
    ctx.strokeRect(x + 0.5, y + 0.5, w, h);
    ctx.fillStyle = c.cream;
    ctx.textBaseline = "middle";
    ctx.font = d.kind === "text" ? `12px ${c.font}` : `11px ${c.mono}`;
    s.label.lines.forEach((t, i) => ctx.fillText(t, x + 6, y + (h / s.label!.lines.length) * (i + 0.5)));
  }

  if (selected) {
    ctx.fillStyle = c.ink;
    ctx.strokeStyle = color;
    ctx.lineWidth = 1.5;
    for (const p of s.handles) {
      ctx.beginPath();
      ctx.rect(p.x - 4, p.y - 4, 8, 8);
      ctx.fill();
      ctx.stroke();
    }
  }
  ctx.restore();

  // Price tag of a horizontal line on the price axis.
  if (d.kind === "hline" && pa) {
    const y = yOf(m, pa.p);
    if (y >= m.top && y <= m.top + m.h) axisTag(ctx, f, y, fmtPrice(pa.p, Math.max(1e-6, (m.hi - m.lo) / 200)), color, c.ink);
  }
}

export function axisTag(ctx: CanvasRenderingContext2D, f: Frame, y: number, text: string, bg: string, fg: string) {
  ctx.font = `11px ${f.c.mono}`;
  ctx.fillStyle = bg;
  ctx.fillRect(plotR(f), y - 9, f.axisW, 18);
  ctx.fillStyle = fg;
  ctx.textAlign = "left";
  ctx.textBaseline = "middle";
  ctx.fillText(text, plotR(f) + 5, y);
}

// ---------------------------------------------------------------- persistence

const KEY = "beefmaster.chart.drawings.v1";
const readAll = (): Record<string, Drawing[]> => {
  try { return JSON.parse(localStorage.getItem(KEY) ?? "{}") as Record<string, Drawing[]>; } catch { return {}; }
};
export const loadDrawings = (symbol: string): Drawing[] => (Array.isArray(readAll()[symbol]) ? readAll()[symbol] : []);
export function saveDrawings(symbol: string, list: Drawing[]) {
  const all = readAll();
  const keep = list.filter((d) => d.kind !== "measure");
  if (keep.length) all[symbol] = keep; else delete all[symbol];
  try { localStorage.setItem(KEY, JSON.stringify(all)); } catch { /* storage full or blocked: drawings stay in memory */ }
}
