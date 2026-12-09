// The chart canvas: panes, zoom/pan, crosshair readout, drawing interaction, legends.
import { For, Show, createEffect, createMemo, createSignal, on, onCleanup, onMount } from "solid-js";
import { themeKey } from "../lib/settings";
import { hitDrawing } from "./drawings";
import {
  POINTS_NEEDED, fmtPrice, fmtVal, fromPix, heikinAshi, idxAt, paneAt, plotR, readColors, toPix, uid,
  type Bar, type ChartType, type Drawing, type Frame, type IndicatorResult, type PaneFrame, type Pt,
} from "./model";
import { fitPanes, paint, seriesColors, visibleRange } from "./render";
import { deleteSelected, drawings, selected, setSelected, setTool, tool, updateDrawings } from "./state";

const AXIS_W = 66;
const AXIS_H = 22;
const MIN_PANE = 56;

export interface ChartViewProps {
  symbol: string;
  bars: Bar[];
  /** Changes when the view should refit (symbol, range or interval changed). */
  fitKey: string;
  type: ChartType;
  log: boolean;
  results: IndicatorResult[];
  compare: { symbol: string; bars: Bar[] } | null;
  onVisible: (bars: Bar[]) => void;
  onEdit: (id: string) => void;
  onRemove: (id: string) => void;
}

export function ChartView(props: ChartViewProps) {
  let wrap!: HTMLDivElement;
  let canvas!: HTMLCanvasElement;
  const [size, setSize] = createSignal({ w: 900, h: 520 });
  const [spacing, setSpacing] = createSignal(8);
  const [rightIdx, setRightIdx] = createSignal(0);
  const [weights, setWeights] = createSignal<Record<string, number>>({});
  const [hover, setHover] = createSignal<{ x: number; y: number; pane: number } | null>(null);
  const [draft, setDraft] = createSignal<Drawing | null>(null);
  const [measure, setMeasure] = createSignal<Drawing | null>(null);
  const [textEdit, setTextEdit] = createSignal<{ x: number; y: number; pt: Pt } | null>(null);
  let sized = false;

  const overlays = createMemo(() => {
    let k = 0;
    const o: { res: IndicatorResult; color0: number }[] = [];
    const panes: { res: IndicatorResult; color0: number }[] = [];
    for (const res of props.results) {
      const entry = { res, color0: k };
      k += res.series.filter((s) => s.style !== "hist" && s.style !== "volume").length;
      if (res.error) continue;
      (res.overlay ? o : panes).push(entry);
    }
    return { overlays: o, panes };
  });

  const sameKeys = (a: string[], b: string[]) => a.length === b.length && a.every((k, i) => k === b[i]);
  /** Pane and legend keys: stable across hover and pan so the legend DOM is not rebuilt per mouse move. */
  const paneKeys = createMemo(() => ["main", ...overlays().panes.map((p) => p.res.id)], [], { equals: sameKeys });
  const overlayKeys = createMemo(() => overlays().overlays.map((o) => o.res.id), [], { equals: sameKeys });

  const disp = createMemo(() => (props.type === "ha" ? heikinAshi(props.bars) : props.bars));

  /** Compare series mapped onto bar indices, scaled so its first visible value meets the main close. */
  const compareValues = (i0: number): { values: (number | null)[]; base: number | null } | null => {
    const c = props.compare;
    if (!c || !c.bars.length || !props.bars.length) return null;
    const raw: (number | null)[] = [];
    let j = 0;
    for (const b of props.bars) {
      while (j + 1 < c.bars.length && c.bars[j + 1].t <= b.t) j++;
      raw.push(c.bars[j].t <= b.t ? c.bars[j].close : null);
    }
    const first = raw.findIndex((v, i) => i >= i0 && v != null);
    if (first < 0) return null;
    const mainBase = props.bars[first].close;
    const k = mainBase / (raw[first] as number);
    return { values: raw.map((v) => (v == null ? null : v * k)), base: mainBase };
  };

  // CSS variables change in an effect of the settings module, after memos run: re-read them once
  // that has happened (a microtask later) instead of inside the frame memo.
  const [colors, setColors] = createSignal(readColors());
  createEffect(on(themeKey, () => queueMicrotask(() => setColors(readColors())), { defer: true }));

  const frame = createMemo((): Frame => {
    const { w, h } = size();
    const o = overlays();
    const avail = Math.max(60, h - AXIS_H);
    const wt = weights();
    const list = [{ key: "main", w: wt.main ?? 6 }, ...o.panes.map((p) => ({ key: p.res.id, w: wt[p.res.id] ?? (p.res.kind === "volume" ? 1 : 1.3) }))];
    const total = list.reduce((a, b) => a + b.w, 0);
    const minH = Math.min(MIN_PANE, avail / list.length);
    const heights = list.map((p) => Math.max(minH, (p.w / total) * avail));
    const scale = avail / heights.reduce((a, b) => a + b, 0);
    let top = 0;
    const panes: PaneFrame[] = list.map((p, i) => {
      const hh = heights[i] * scale;
      const pane: PaneFrame = {
        key: p.key, main: i === 0, top, h: hh, lo: 0, hi: 1, log: i === 0 && props.log && props.bars.every((b) => b.low > 0),
        res: i === 0 ? undefined : o.panes[i - 1].res, color0: i === 0 ? 0 : o.panes[i - 1].color0,
      };
      top += hh;
      return pane;
    });
    const f: Frame = {
      W: w, H: h, axisW: AXIS_W, axisH: AXIS_H, spacing: spacing(), rightIdx: rightIdx(), type: props.type,
      bars: props.bars, disp: disp(), panes, overlays: o.overlays, compare: null, pctBase: null,
      hover: hover(), c: colors(), drawings: drawings(), selected: selected(), draft: draft(), measure: measure(), symbol: props.symbol,
    };
    const cmp = compareValues(visibleRange(f)[0]);
    if (cmp && props.compare) { f.compare = { symbol: props.compare.symbol, values: cmp.values }; f.pctBase = cmp.base; }
    fitPanes(f);
    return f;
  });

  // Repaint on any frame change.
  let raf = 0;
  createEffect(() => {
    const f = frame();
    cancelAnimationFrame(raf);
    raf = requestAnimationFrame(() => {
      const dpr = window.devicePixelRatio || 1;
      if (canvas.width !== Math.round(f.W * dpr) || canvas.height !== Math.round(f.H * dpr)) {
        canvas.width = Math.round(f.W * dpr);
        canvas.height = Math.round(f.H * dpr);
      }
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      paint(ctx, f);
    });
  });
  onCleanup(() => cancelAnimationFrame(raf));

  // ---- view: fit, clamp, report visible bars
  const margin = () => (props.results.some((r) => r.kind === "ichimoku" && !r.error) ? 28 : 8);
  const fit = () => {
    const n = props.bars.length;
    const pw = Math.max(50, size().w - AXIS_W);
    const sp = Math.max(1.2, Math.min(40, pw / (n + margin())));
    setSpacing(sp);
    setRightIdx(Math.max(n - 1, 0) + margin());
  };
  const clampRight = (r: number, sp = spacing()) => {
    const n = props.bars.length;
    const pw = Math.max(50, size().w - AXIS_W);
    return Math.max(Math.min(3, n - 1), Math.min(r, n - 1 + 0.6 * (pw / sp)));
  };
  createEffect(() => { void props.fitKey; if (sized) fit(); });
  createEffect(() => {
    // New data under the same key (refresh) keeps the view; first data for a key fits it.
    if (props.bars.length && !sized) { sized = true; fit(); }
  });
  createEffect(() => {
    const f = frame();
    const [a, b] = visibleRange(f);
    const lo = Math.max(0, Math.ceil(idxAt(f, 0))), hi = Math.min(f.bars.length - 1, Math.floor(f.rightIdx));
    void a; void b;
    if (hi >= lo) props.onVisible(f.bars.slice(lo, hi + 1));
  });

  onMount(() => {
    const ro = new ResizeObserver(() => setSize({ w: Math.max(200, wrap.clientWidth), h: Math.max(160, wrap.clientHeight) }));
    ro.observe(wrap);
    setSize({ w: Math.max(200, wrap.clientWidth), h: Math.max(160, wrap.clientHeight) });
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      const r = wrap.getBoundingClientRect();
      const x = e.clientX - r.left;
      const f = frame();
      const idx = idxAt(f, Math.min(x, plotR(f)));
      const sp = Math.max(1.2, Math.min(80, spacing() * Math.exp(-e.deltaY * 0.0015)));
      setSpacing(sp);
      setRightIdx(clampRight(idx + (plotR(f) - Math.min(x, plotR(f))) / sp, sp));
    };
    wrap.addEventListener("wheel", wheel, { passive: false });
    onCleanup(() => { ro.disconnect(); wrap.removeEventListener("wheel", wheel); });
  });

  // ---- pointer interaction
  const local = (e: MouseEvent) => { const r = wrap.getBoundingClientRect(); return { x: e.clientX - r.left, y: e.clientY - r.top }; };
  type Drag =
    | { kind: "pan"; x0: number; right0: number }
    | { kind: "move"; id: string; x0: number; y0: number; orig: Pt[] }
    | { kind: "handle"; id: string; idx: number }
    | { kind: "pane"; i: number; y0: number; w0: number[] };
  let drag: Drag | null = null;

  const ptAt = (x: number, y: number): Pt => { const f = frame(); return fromPix(f, f.panes[0], Math.min(x, plotR(f)), y); };

  const commit = (d: Drawing) => {
    setDraft(null);
    if (d.kind === "measure") { setMeasure(d); return; }
    updateDrawings((l) => [...l, d]);
    setSelected(d.id);
    setTool("cursor");
  };

  const onDown = (e: MouseEvent) => {
    if (e.button !== 0) return;
    wrap.focus();
    const { x, y } = local(e);
    const f = frame();
    const pi = paneAt(f, y);
    const inMain = pi === 0 && x < plotR(f);
    const t = tool();
    if (t !== "cursor" && inMain) {
      const pt = ptAt(x, y);
      if (t === "text") { e.preventDefault(); setTextEdit({ x, y, pt }); return; }
      if (t === "measure" && !draft()) setMeasure(null);
      let d = draft();
      if (!d) d = { id: uid(), kind: t, pts: [] };
      const pts = d.pts.slice(0, d.pts.length ? -1 : 0);
      pts.push(pt);
      if (pts.length >= POINTS_NEEDED[t]) commit({ ...d, pts });
      else setDraft({ ...d, pts: [...pts, pt] });
      return;
    }
    if (t !== "cursor" && !inMain) return;
    setMeasure(null);
    if (inMain) {
      const list = drawings();
      const sel = list.find((d) => d.id === selected());
      for (const d of sel ? [sel, ...list.slice().reverse()] : list.slice().reverse()) {
        const hit = hitDrawing(f, f.panes[0], d, x, y);
        if (!hit) continue;
        setSelected(d.id);
        drag = hit === "body" ? { kind: "move", id: d.id, x0: x, y0: y, orig: d.pts } : { kind: "handle", id: d.id, idx: hit.handle };
        return;
      }
    }
    setSelected(null);
    drag = { kind: "pan", x0: x, right0: rightIdx() };
  };

  const onMove = (e: MouseEvent) => {
    const { x, y } = local(e);
    const f = frame();
    if (drag) {
      const dg = drag;
      if (dg.kind === "pan") setRightIdx(clampRight(dg.right0 - (x - dg.x0) / spacing()));
      else if (dg.kind === "move") {
        const m = f.panes[0];
        const next = dg.orig.map((p) => {
          const q = toPix(f, m, p);
          return fromPix(f, m, q.x + (x - dg.x0), q.y + (y - dg.y0));
        });
        updateDrawings((l) => l.map((d) => (d.id === dg.id ? { ...d, pts: next } : d)));
      } else if (dg.kind === "handle") {
        const pt = ptAt(x, y);
        updateDrawings((l) => l.map((d) => (d.id === dg.id ? { ...d, pts: d.pts.map((p, i) => (i === dg.idx ? pt : p)) } : d)));
      } else if (dg.kind === "pane") {
        const avail = f.H - AXIS_H;
        const total = dg.w0.reduce((a, b) => a + b, 0);
        const dw = ((y - dg.y0) / avail) * total;
        const [a, b] = [dg.w0[dg.i], dg.w0[dg.i + 1]];
        const na = Math.max(total * 0.06, Math.min(a + b - total * 0.06, a + dw));
        const keys = f.panes.map((p) => p.key);
        setWeights({ ...weights(), ...Object.fromEntries(f.panes.map((p, i) => [p.key, dg.w0[i]])), [keys[dg.i]]: na, [keys[dg.i + 1]]: a + b - na });
      }
    }
    const pane = paneAt(f, y);
    setHover(x >= 0 && x <= plotR(f) && pane >= 0 ? { x, y, pane } : null);
    const d = draft();
    if (d && pane === 0) {
      const pts = d.pts.slice();
      pts[pts.length - 1] = ptAt(x, y);
      setDraft({ ...d, pts });
    }
    wrap.style.cursor = drag?.kind === "pan" ? "grabbing" : tool() !== "cursor" ? "crosshair" : pane === 0 && x < plotR(f) && drawings().some((dr) => hitDrawing(f, f.panes[0], dr, x, y)) ? "move" : "crosshair";
  };
  const onUp = () => { drag = null; };
  const onLeave = () => setHover(null);
  // A drag continues when the pointer leaves the chart.
  const onWinMove = (e: MouseEvent) => { if (drag && !wrap.contains(e.target as Node)) onMove(e); };
  window.addEventListener("mouseup", onUp);
  window.addEventListener("mousemove", onWinMove);
  onCleanup(() => { window.removeEventListener("mouseup", onUp); window.removeEventListener("mousemove", onWinMove); });

  const onKey = (e: KeyboardEvent) => {
    const tag = (e.target as HTMLElement).tagName;
    if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
    if (e.key === "Delete" || e.key === "Backspace") { deleteSelected(); e.preventDefault(); }
    else if (e.key === "Escape") { setDraft(null); setMeasure(null); setSelected(null); setTool("cursor"); setTextEdit(null); }
  };

  const startPaneDrag = (i: number) => (e: MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    const f = frame();
    const total = f.panes.reduce((a, p) => a + p.h, 0);
    drag = { kind: "pane", i, y0: local(e).y, w0: f.panes.map((p) => (p.h / total) * 10) };
  };

  // ---- legends
  const readIdx = () => {
    const f = frame();
    const h = hover();
    const i = h ? Math.max(0, Math.min(f.bars.length - 1, Math.round(idxAt(f, h.x)))) : f.bars.length - 1;
    return i;
  };
  const ohlcv = () => {
    const i = readIdx();
    const b = props.bars[i];
    if (!b) return null;
    const prev = props.bars[i - 1]?.close ?? b.open;
    return { b, chg: b.close - prev, pct: prev ? ((b.close - prev) / prev) * 100 : 0 };
  };
  const step = () => { const p = frame().panes[0]; return Math.max(1e-6, (p.hi - p.lo) / 200); };
  const legendVals = (res: IndicatorResult, color0: number) => {
    const i = readIdx();
    const cols = seriesColors(res, color0, frame().c);
    return res.series.map((s, k) => ({ name: s.name, color: cols[k] ?? frame().c.dim, v: s.values[i - s.shift] ?? null, hist: s.style === "hist" || s.style === "volume" }));
  };

  const finishText = (value: string) => {
    const te = textEdit();
    setTextEdit(null);
    if (te && value.trim()) commit({ id: uid(), kind: "text", pts: [te.pt], text: value.trim() });
    else setTool("cursor");
  };

  return (
    <div class="cv" ref={wrap} tabindex="0" onMouseDown={onDown} onMouseMove={onMove} onMouseLeave={onLeave} onKeyDown={onKey} onDblClick={() => fit()} data-testid="chart-view">
      <canvas ref={canvas} data-testid="chart-canvas" style={{ width: `${size().w}px`, height: `${size().h}px` }} />
      <For each={paneKeys()}>
        {(key, i) => {
          const pane = () => frame().panes.find((p) => p.key === key) ?? frame().panes[0];
          return (
            <>
              <Show when={i() > 0}>
                <div class="cv-split" style={{ top: `${pane().top - 3}px`, width: `${plotR(frame())}px` }} onMouseDown={startPaneDrag(i() - 1)} data-testid={`pane-split-${i()}`} />
              </Show>
              <Show when={i() === 0} fallback={
                <div class="cv-legend" style={{ top: `${pane().top + 3}px` }} data-testid={`legend-${pane().res?.kind}`}>
                  <b>{pane().res?.label}</b>
                  <For each={legendVals(pane().res!, pane().color0)}>{(s) => <span style={{ color: s.color }}>{fmtVal(s.v)}</span>}</For>
                  <button class="cv-btn" onClick={() => props.onEdit(key)} data-tip="Edit this indicator's settings">Edit</button>
                  <button class="cv-btn" onClick={() => props.onRemove(key)} data-tip="Remove this indicator">×</button>
                </div>
              }>
                <div class="cv-legend" style={{ top: "3px" }}>
                  <b>{props.symbol}</b>
                  <Show when={ohlcv()}>
                    {(r) => (
                      <>
                        <span class="dim" data-tip="Open">O {fmtPrice(r().b.open, step())}</span>
                        <span class="dim" data-tip="High">H {fmtPrice(r().b.high, step())}</span>
                        <span class="dim" data-tip="Low">L {fmtPrice(r().b.low, step())}</span>
                        <span class="dim" data-tip="Close">C {fmtPrice(r().b.close, step())}</span>
                        <span class={r().chg >= 0 ? "up" : "down"} data-tip="Change from the previous bar">{r().chg >= 0 ? "+" : ""}{fmtPrice(r().chg, step())} ({r().pct >= 0 ? "+" : ""}{r().pct.toFixed(2)}%)</span>
                        <span class="dim" data-tip="Volume">V {fmtVal(r().b.volume)}</span>
                      </>
                    )}
                  </Show>
                  <Show when={props.compare}><span style={{ color: frame().c.coral }}>vs {props.compare!.symbol}</span></Show>
                </div>
                <For each={overlayKeys()}>
                  {(id, k) => {
                    const o = () => frame().overlays.find((x) => x.res.id === id) ?? frame().overlays[0];
                    return (
                      <div class="cv-legend sub" style={{ top: `${3 + 18 * (k() + 1)}px` }} data-testid={`legend-${o().res.kind}`}>
                        <b>{o().res.label}</b>
                        <For each={legendVals(o().res, o().color0)}>{(s) => <span style={{ color: s.color }}>{fmtVal(s.v)}</span>}</For>
                        <button class="cv-btn" onClick={() => props.onEdit(id)} data-tip="Edit this indicator's settings">Edit</button>
                        <button class="cv-btn" onClick={() => props.onRemove(id)} data-tip="Remove this indicator">×</button>
                      </div>
                    );
                  }}
                </For>
              </Show>
            </>
          );
        }}
      </For>
      <Show when={textEdit()}>
        {(te) => (
          <input class="cv-text" style={{ left: `${te().x}px`, top: `${te().y - 12}px` }} placeholder="note, Enter to place" data-testid="draw-text-input"
            ref={(el) => queueMicrotask(() => el.focus())}
            onKeyDown={(e) => { e.stopPropagation(); if (e.key === "Enter") finishText(e.currentTarget.value); else if (e.key === "Escape") { setTextEdit(null); setTool("cursor"); } }}
            onBlur={(e) => finishText(e.currentTarget.value)} />
        )}
      </Show>
    </div>
  );
}
