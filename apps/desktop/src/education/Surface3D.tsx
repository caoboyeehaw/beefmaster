// Option visualizer: a rotatable, zoomable 3D surface of a strategy's P&L, value or one Greek
// over underlying price x days to expiry, or the same grid in 2D (price curves at a few
// dates, and a heat map). Every number is a grid from Rust (`option_surface`,
// bm-options). Rendering is a small canvas-2D painter (perspective projection, depth-sorted
// quads): no WebGL, no eval, no dependency, so it runs under the strict Tauri CSP.
import { For, Show, createEffect, createResource, createSignal, onCleanup, onMount } from "solid-js";
import { themeKey } from "../lib/settings";
import { STRATEGIES, UNITS, fetchSurface, reorderStrikes, type Metric, type Surface } from "./api";
import { Chart, Offline, Seg, Slider, niceTicks, pathD } from "./charts";

const SPOT = 100;
const SPAN = 0.3;
const METRICS: { id: Metric; label: string }[] = [
  { id: "pnl", label: "P&L" },
  { id: "value", label: "Value" },
  { id: "delta", label: "Delta" },
  { id: "gamma", label: "Gamma" },
  { id: "theta", label: "Theta" },
  { id: "vega", label: "Vega" },
  { id: "rho", label: "Rho" },
];

type RGB = [number, number, number];
interface Pal { ink: RGB; dim: RGB; faint: RGB; cream: RGB; line: RGB; acc: RGB; teal: RGB; green: RGB; red: RGB; font: string }

const parse = (v: string, fb: RGB): RGB => {
  v = v.trim();
  const h = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(v);
  if (h) {
    const x = h[1].length === 3 ? h[1].split("").map((c) => c + c).join("") : h[1];
    return [parseInt(x.slice(0, 2), 16), parseInt(x.slice(2, 4), 16), parseInt(x.slice(4, 6), 16)];
  }
  const m = /^rgba?\((\d+)[ ,]+(\d+)[ ,]+(\d+)/.exec(v);
  return m ? [Number(m[1]), Number(m[2]), Number(m[3])] : fb;
};
const readPalette = (): Pal => {
  const css = getComputedStyle(document.documentElement);
  const c = (n: string, fb: RGB) => parse(css.getPropertyValue(n), fb);
  return {
    ink: c("--ink", [31, 30, 29]), dim: c("--dim", [156, 154, 146]), faint: c("--faint", [111, 109, 102]),
    cream: c("--cream", [240, 238, 230]), line: c("--line", [59, 58, 55]), acc: c("--coral", [217, 119, 87]),
    teal: c("--teal", [63, 167, 160]), green: c("--green", [124, 196, 106]), red: c("--red", [224, 100, 90]),
    font: css.getPropertyValue("--font-ui").trim() || "sans-serif",
  };
};
const mix = (a: RGB, b: RGB, t: number): RGB => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
const css = (c: RGB, a = 1) => `rgba(${Math.round(c[0])},${Math.round(c[1])},${Math.round(c[2])},${a})`;

/** The value range shown (always contains 0) and its color scale, shared by the 3D and 2D views:
 *  green/red around zero when the values cross it, else teal to coral. */
const scaleOf = (sf: Surface, p: Pal) => {
  let zlo = Math.min(0, sf.min), zhi = Math.max(0, sf.max);
  if (zhi - zlo < 1e-9) { zlo -= 0.5; zhi += 0.5; }
  const neutral = mix(p.ink, p.dim, 0.35);
  const diverging = zlo < -0.06 * (zhi - zlo) && zhi > 0.06 * (zhi - zlo);
  const colorAt = (v: number): RGB => {
    if (diverging) return v >= 0 ? mix(neutral, p.green, Math.min(1, v / zhi) ** 0.8) : mix(neutral, p.red, Math.min(1, v / zlo) ** 0.8);
    const t = (v - zlo) / (zhi - zlo);
    return t < 0.5 ? mix(p.teal, mix(p.teal, p.acc, 0.5), t * 2) : mix(mix(p.teal, p.acc, 0.5), p.acc, (t - 0.5) * 2);
  };
  return { zlo, zhi, colorAt };
};

const fmtVal = (m: Metric, v: number) => {
  const d = m === "gamma" ? 4 : m === "value" || m === "pnl" ? 2 : 3;
  const s = Math.abs(v) < 0.5 * 10 ** -d ? (0).toFixed(d) : v.toFixed(d);
  return m === "value" || m === "pnl" ? `${s.startsWith("-") ? "-" : m === "pnl" && v > 0 ? "+" : ""}$${s.replace("-", "")}` : s;
};

interface Hover { i: number; j: number; mx: number; my: number }

export function Surface3D() {
  const [sid, setSid] = createSignal("condor");
  const [metric, setMetric] = createSignal<Metric>("pnl");
  const def = () => STRATEGIES.find((s) => s.id === sid())!;
  const [st, setSt] = createSignal<{ id: string; v: number[] }>({ id: "", v: [] });
  const ks = () => (st().id === sid() ? st().v : def().strikes.map((s) => Math.round(s.rel * SPOT)));
  const [vol, setVol] = createSignal(25);
  const [rate, setRate] = createSignal(4);
  const [days, setDays] = createSignal(60);
  const [hover, setHover] = createSignal<Hover | null>(null);
  const [mode, setMode] = createSignal<"3d" | "2d">("3d");
  const [res] = createResource(
    () => ({
      legs: def().legs(ks(), SPOT), spot: SPOT, vol: vol() / 100, rate: rate() / 100, metric: metric(), spot_span: SPAN,
      days_max: days(), days_min: metric() === "value" || metric() === "pnl" ? 0 : 1, nx: 41, nt: 41,
    }),
    fetchSurface,
  );

  // ---- camera ----
  const view = { yaw: -0.62, pitch: 0.55, zoom: 1 };
  const resetView = () => { view.yaw = -0.62; view.pitch = 0.55; view.zoom = 1; schedule(); };
  let canvas!: HTMLCanvasElement;
  let wrap!: HTMLDivElement;
  let raf = 0;
  let palDirty = true;
  let pal: Pal | undefined;
  let hoverIdx: { i: number; j: number } | null = null;
  const schedule = () => { if (!raf) raf = requestAnimationFrame(() => { raf = 0; draw(); }); };

  // Projected vertices of the last frame (for hover picking).
  let proj: { x: Float32Array; y: Float32Array; d: Float32Array } | null = null;
  let nxLast = 0;

  const draw = () => {
    if (!canvas) return;
    if (palDirty || !pal) { pal = readPalette(); palDirty = false; }
    const p = pal;
    const dpr = window.devicePixelRatio || 1;
    const w = canvas.clientWidth, h = canvas.clientHeight;
    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) { canvas.width = Math.round(w * dpr); canvas.height = Math.round(h * dpr); }
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    const sf: Surface | undefined = res.latest;
    if (!sf) return;
    const nx = sf.spots.length, nt = sf.days.length;

    // z range always contains 0 so the floor means "nothing".
    const { zlo, zhi, colorAt } = scaleOf(sf, p);
    const ZH = 1.2, FLOOR = -ZH / 2;
    const zm = (v: number) => ((v - zlo) / (zhi - zlo) - 0.5) * ZH;
    const X = (i: number) => -1 + (2 * i) / (nx - 1);
    const Y = (j: number) => -1 + (2 * j) / (nt - 1);

    const cy_ = Math.cos(view.yaw), sy_ = Math.sin(view.yaw), cp = Math.cos(view.pitch), sp = Math.sin(view.pitch);
    const DIST = 4.6;
    const S = Math.min(w * 0.3, h * 0.33) * view.zoom;
    const cx = w * 0.5, cy = h * 0.5;
    const P = (x: number, y: number, z: number) => {
      const x1 = x * cy_ - y * sy_, y1 = x * sy_ + y * cy_;
      const up = z * cp + y1 * sp, depth = y1 * cp - z * sp;
      const k = DIST / (DIST + depth);
      return { sx: cx + x1 * k * S, sy: cy - up * k * S, d: depth };
    };

    // vertices
    const vx = new Float32Array(nx * nt), vy = new Float32Array(nx * nt), vd = new Float32Array(nx * nt);
    for (let j = 0; j < nt; j++)
      for (let i = 0; i < nx; i++) {
        const q = P(X(i), Y(j), zm(sf.z[j][i]));
        const k = j * nx + i;
        vx[k] = q.sx; vy[k] = q.sy; vd[k] = q.d;
      }
    proj = { x: vx, y: vy, d: vd };
    nxLast = nx;

    const LX = -0.35, LY = -0.45, LZ = 0.82;

    // faces, far to near
    const faces: { j: number; i: number; d: number }[] = [];
    for (let j = 0; j < nt - 1; j++) for (let i = 0; i < nx - 1; i++) faces.push({ j, i, d: (vd[j * nx + i] + vd[j * nx + i + 1] + vd[(j + 1) * nx + i] + vd[(j + 1) * nx + i + 1]) / 4 });
    faces.sort((a, b) => b.d - a.d);

    // floor and the wall behind: drawn first
    const corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]];
    const fl = corners.map(([x, y]) => P(x, y, FLOOR));
    ctx.lineWidth = 1;
    ctx.fillStyle = css(mix(p.ink, p.cream, 0.04));
    ctx.strokeStyle = css(p.line);
    ctx.beginPath();
    fl.forEach((q, n) => (n ? ctx.lineTo(q.sx, q.sy) : ctx.moveTo(q.sx, q.sy)));
    ctx.closePath();
    ctx.fill();
    ctx.stroke();
    // vertical edges
    corners.forEach(([x, y]) => {
      const a = P(x, y, FLOOR), b = P(x, y, FLOOR + ZH);
      ctx.beginPath(); ctx.moveTo(a.sx, a.sy); ctx.lineTo(b.sx, b.sy); ctx.stroke();
    });
    // floor markers: strikes (teal) and spot (dim)
    const floorLine = (xv: number, col: RGB, dash: number[]) => {
      const a = P((xv - SPOT) / (SPOT * SPAN), -1, FLOOR), b = P((xv - SPOT) / (SPOT * SPAN), 1, FLOOR);
      ctx.setLineDash(dash); ctx.strokeStyle = css(col, 0.9); ctx.beginPath(); ctx.moveTo(a.sx, a.sy); ctx.lineTo(b.sx, b.sy); ctx.stroke(); ctx.setLineDash([]);
    };
    floorLine(SPOT, p.dim, [2, 3]);
    ks().forEach((k) => floorLine(k, p.teal, [5, 3]));

    for (const f of faces) {
      const a = f.j * nx + f.i, b = a + 1, c = a + nx + 1, d = a + nx;
      const zs = [sf.z[f.j][f.i], sf.z[f.j][f.i + 1], sf.z[f.j + 1][f.i + 1], sf.z[f.j + 1][f.i]];
      const avg = (zs[0] + zs[1] + zs[2] + zs[3]) / 4;
      // face normal from model coordinates for a fixed light
      const dxm = 2 / (nx - 1), dym = 2 / (nt - 1);
      const dzx = zm(zs[1]) - zm(zs[0]), dzy = zm(zs[3]) - zm(zs[0]);
      const nxn = -dzx * dym, nyn = -dzy * dxm, nzn = dxm * dym;
      const nl = Math.hypot(nxn, nyn, nzn) || 1;
      const shade = Math.max(0, (nxn * LX + nyn * LY + nzn * LZ) / nl);
      const col = colorAt(avg);
      const k = 0.62 + 0.38 * shade;
      ctx.fillStyle = css([col[0] * k, col[1] * k, col[2] * k]);
      ctx.strokeStyle = css(p.ink, 0.35);
      ctx.lineWidth = 0.6;
      ctx.beginPath();
      ctx.moveTo(vx[a], vy[a]); ctx.lineTo(vx[b], vy[b]); ctx.lineTo(vx[c], vy[c]); ctx.lineTo(vx[d], vy[d]);
      ctx.closePath();
      ctx.fill();
      ctx.stroke();
    }

    // the two boundary rows: today (days_max) and expiry (days_min)
    const row = (j: number, col: RGB) => {
      ctx.strokeStyle = css(col, 0.95); ctx.lineWidth = 2; ctx.beginPath();
      for (let i = 0; i < nx; i++) { const k = j * nx + i; if (i) ctx.lineTo(vx[k], vy[k]); else ctx.moveTo(vx[k], vy[k]); }
      ctx.stroke();
    };
    row(0, p.cream);
    row(nt - 1, p.acc);

    // zero plane outline when the surface crosses it
    if (zlo < 0 && zhi > 0) {
      const z0 = zm(0);
      const q = corners.map(([x, y]) => P(x, y, z0));
      ctx.strokeStyle = css(p.dim, 0.6); ctx.lineWidth = 1; ctx.setLineDash([3, 3]); ctx.beginPath();
      q.forEach((o, n) => (n ? ctx.lineTo(o.sx, o.sy) : ctx.moveTo(o.sx, o.sy)));
      ctx.closePath(); ctx.stroke(); ctx.setLineDash([]);
    }

    // ---- labels ----
    ctx.font = `11px ${p.font}`;
    ctx.fillStyle = css(p.dim);
    ctx.textBaseline = "middle";
    const ctr = P(0, 0, FLOOR);
    const out = (q: { sx: number; sy: number }, dist: number) => {
      const dx = q.sx - ctr.sx, dy = q.sy - ctr.sy, n = Math.hypot(dx, dy) || 1;
      return { x: q.sx + (dx / n) * dist, y: q.sy + (dy / n) * dist };
    };
    // stock-price ticks on the nearer of the two x-axis edges
    const edgeY = P(0, -1, FLOOR).d < P(0, 1, FLOOR).d ? -1 : 1;
    ctx.textAlign = "center";
    for (const v of [70, 85, 100, 115, 130]) {
      const q = P((v - SPOT) / (SPOT * SPAN), edgeY, FLOOR), o = out(q, 12);
      ctx.fillText(String(v), o.x, o.y);
    }
    // day ticks on the nearer y-axis edge
    const edgeX = P(-1, 0, FLOOR).d < P(1, 0, FLOOR).d ? -1 : 1;
    const d0 = sf.days[0], d1 = sf.days[nt - 1];
    for (const v of niceTicks(d0, d1, 4)) {
      const q = P(edgeX, -1 + (2 * (v - d0)) / (d1 - d0), FLOOR), o = out(q, 12);
      ctx.fillText(`${Math.round(v)}d`, o.x, o.y);
    }
    ctx.fillStyle = css(p.cream);
    const mx = P(0, edgeY, FLOOR), my = P(edgeX, 0, FLOOR);
    const mo = out(mx, 28), yo = out(my, 30);
    ctx.fillText("stock price →", mo.x, mo.y);
    ctx.fillText("days to expiry →", yo.x, yo.y);
    // z ticks on the left-most vertical edge
    const left = corners.map(([x, y]) => P(x, y, FLOOR)).reduce((b, q, n, arr) => (q.sx < arr[b].sx ? n : b), 0);
    const [lx, ly] = corners[left];
    ctx.textAlign = "right";
    ctx.fillStyle = css(p.dim);
    for (const v of niceTicks(zlo, zhi, 4)) {
      const q = P(lx, ly, zm(v));
      ctx.fillText(fmtVal(sf.metric, v).replace("+", ""), q.sx - 8, q.sy);
      ctx.strokeStyle = css(p.faint); ctx.lineWidth = 1; ctx.beginPath(); ctx.moveTo(q.sx - 4, q.sy); ctx.lineTo(q.sx, q.sy); ctx.stroke();
    }
    ctx.textAlign = "left";
    ctx.fillStyle = css(p.cream);
    ctx.fillText(`${METRICS.find((m) => m.id === sf.metric)?.label} (${UNITS[sf.metric]})`, 10, 14);
    ctx.fillStyle = css(p.dim);
    ctx.fillText("today: orange edge · expiry: light edge", 10, 30);

    // hover marker
    const hv = hoverIdx;
    if (hv && hv.i < nx && hv.j < nt) {
      const k = hv.j * nx + hv.i;
      const f = P(X(hv.i), Y(hv.j), FLOOR);
      ctx.strokeStyle = css(p.cream, 0.8); ctx.lineWidth = 1; ctx.setLineDash([2, 3]);
      ctx.beginPath(); ctx.moveTo(vx[k], vy[k]); ctx.lineTo(f.sx, f.sy); ctx.stroke(); ctx.setLineDash([]);
      ctx.fillStyle = css(p.cream); ctx.strokeStyle = css(p.ink); ctx.lineWidth = 2;
      ctx.beginPath(); ctx.arc(vx[k], vy[k], 5, 0, Math.PI * 2); ctx.fill(); ctx.stroke();
    }
  };

  const pick = (mx: number, my: number): { i: number; j: number } | null => {
    if (!proj) return null;
    const { x, y, d } = proj;
    let best = -1, bd = Infinity, near = -1, nd = Infinity;
    for (let k = 0; k < x.length; k++) {
      const dd = (x[k] - mx) ** 2 + (y[k] - my) ** 2;
      if (dd < nd) { nd = dd; near = k; }
      if (dd < 12 * 12 && d[k] < bd) { bd = d[k]; best = k; }
    }
    const k = best >= 0 ? best : nd < 28 * 28 ? near : -1;
    return k < 0 ? null : { i: k % nxLast, j: Math.floor(k / nxLast) };
  };

  let drag: { x: number; y: number } | null = null;
  const onDown = (e: PointerEvent) => { drag = { x: e.clientX, y: e.clientY }; canvas.setPointerCapture(e.pointerId); setHover(null); hoverIdx = null; };
  const onMove = (e: PointerEvent) => {
    const r = canvas.getBoundingClientRect();
    if (drag) {
      view.yaw += (e.clientX - drag.x) * 0.008;
      view.pitch = Math.max(0.02, Math.min(1.5, view.pitch + (e.clientY - drag.y) * 0.008));
      drag = { x: e.clientX, y: e.clientY };
      schedule();
      return;
    }
    const h = pick(e.clientX - r.left, e.clientY - r.top);
    hoverIdx = h;
    setHover(h ? { ...h, mx: e.clientX - r.left, my: e.clientY - r.top } : null);
    schedule();
  };
  const onUp = (e: PointerEvent) => { drag = null; if (canvas.hasPointerCapture(e.pointerId)) canvas.releasePointerCapture(e.pointerId); };
  const onLeave = () => { hoverIdx = null; setHover(null); schedule(); };
  const onWheel = (e: WheelEvent) => { e.preventDefault(); view.zoom = Math.max(0.5, Math.min(3.2, view.zoom * Math.exp(-e.deltaY * 0.0012))); schedule(); };
  const onKey = (e: KeyboardEvent) => {
    const k = e.key;
    if (k === "ArrowLeft") view.yaw -= 0.1; else if (k === "ArrowRight") view.yaw += 0.1;
    else if (k === "ArrowUp") view.pitch = Math.min(1.5, view.pitch + 0.08); else if (k === "ArrowDown") view.pitch = Math.max(0.02, view.pitch - 0.08);
    else if (k === "+" || k === "=") view.zoom = Math.min(3.2, view.zoom * 1.1); else if (k === "-") view.zoom = Math.max(0.5, view.zoom / 1.1);
    else if (k === "0") resetView(); else return;
    e.preventDefault();
    schedule();
  };

  onMount(() => {
    canvas.addEventListener("wheel", onWheel, { passive: false });
    const ro = new ResizeObserver(() => schedule());
    ro.observe(wrap);
    onCleanup(() => { canvas.removeEventListener("wheel", onWheel); ro.disconnect(); cancelAnimationFrame(raf); });
  });
  // New data or a theme/accent/font change: repaint (palette re-read inside the frame).
  createEffect(() => { void res.latest; schedule(); });
  createEffect(() => { void themeKey(); palDirty = true; schedule(); });

  const hv = () => {
    const h = hover(), sf = res.latest;
    if (!h || !sf || h.i >= sf.spots.length || h.j >= sf.days.length) return null;
    const v = sf.z[h.j][h.i];
    return { spot: sf.spots[h.i], d: sf.days[h.j], v, m: sf.metric, mx: h.mx, my: h.my };
  };
  const setK = (i: number, v: number) => setSt({ id: sid(), v: reorderStrikes(ks(), i, v) });
  const perContract = () => metric() === "value" || metric() === "pnl";

  return (
    <div class="edu-demo s3d" data-testid="surface3d">
      <div class="s3d-main">
        <Show when={mode() === "2d"}>
          <Show when={res.latest}>{(sf) => <Surface2D sf={sf()} strikes={ks()} perContract={perContract()} />}</Show>
        </Show>
        <div class="s3d-stage" ref={wrap} style={{ display: mode() === "3d" ? undefined : "none" }}>
          <canvas ref={canvas} tabindex="0" aria-label="3D surface of option value over stock price and days to expiry. Drag to rotate, scroll to zoom, arrow keys also rotate." data-testid="surface-canvas"
            onPointerDown={onDown} onPointerMove={onMove} onPointerUp={onUp} onPointerCancel={onUp} onPointerLeave={onLeave} onDblClick={resetView} onKeyDown={onKey} />
          <Show when={hv()}>
            {(h) => (
              <div class="s3d-tip" data-testid="surface-tip" style={{ left: `${Math.min(h().mx + 14, (wrap?.clientWidth ?? 600) - 190)}px`, top: `${Math.max(8, h().my - 56)}px` }}>
                <div>stock <b>${h().spot.toFixed(2)}</b> · <b>{Math.round(h().d * 10) / 10}</b> days left</div>
                <div>{METRICS.find((m) => m.id === h().m)?.label}: <b>{fmtVal(h().m, h().v)}</b>{perContract() ? ` /share · ${fmtVal(h().m, h().v * 100)} /contract` : ""}</div>
              </div>
            )}
          </Show>
          <Show when={res.loading && !res.latest}><div class="s3d-wait dim">Pricing in Rust…</div></Show>
        </div>
        <Show when={res.error}><Offline err={res.error} /></Show>
        <div class="s3d-hint dim small" style={{ display: mode() === "3d" ? undefined : "none" }}>Drag to rotate · wheel to zoom · hover for exact values · double-click (or press 0) to reset · arrow keys and +/− also work. Dashed teal lines on the floor mark your strikes; the grey dotted one marks the stock at $100.</div>
      </div>
      <div class="s3d-ctl edu-ctl">
        <label class="edu-slider"><span class="sl-l">View</span>
          <Seg value={mode()} onChange={setMode} testid="s3d-mode" options={[{ id: "3d", label: "3D" }, { id: "2d", label: "2D" }]} /></label>
        <label class="edu-slider"><span class="sl-l">Strategy</span>
          <select value={sid()} data-testid="s3d-strategy" onChange={(e) => setSid(e.currentTarget.value)}>
            <For each={STRATEGIES}>{(s) => <option value={s.id} selected={s.id === sid()}>{s.name}</option>}</For>
          </select></label>
        <label class="edu-slider"><span class="sl-l">Show</span>
          <select value={metric()} data-testid="s3d-metric" onChange={(e) => setMetric(e.currentTarget.value as Metric)}>
            <For each={METRICS}>{(m) => <option value={m.id} selected={m.id === metric()}>{m.label}</option>}</For>
          </select></label>
        <For each={def().strikes}>{(s, i) => <Slider label={s.label} value={ks()[i()]} min={70} max={130} onInput={(v) => setK(i(), v)} fmt={(v) => `$${v}`} testid={`s3d-k${i()}`} />}</For>
        <Slider label="Volatility" value={vol()} min={5} max={120} onInput={setVol} fmt={(v) => `${v}%`} testid="s3d-vol" />
        <Slider label="Interest rate" value={rate()} min={0} max={10} step={0.25} onInput={setRate} fmt={(v) => `${v.toFixed(2)}%`} testid="s3d-rate" />
        <Slider label="Longest expiry" value={days()} min={7} max={180} onInput={setDays} fmt={(v) => `${v} days`} testid="s3d-days" />
        <Show when={mode() === "3d"}><div class="row"><button class="btn" onClick={resetView} data-testid="s3d-reset">Reset view</button></div></Show>
        <Show when={res.latest}>
          {(sf) => (
            <dl class="edu-read">
              <div><dt>Cost to open (at $100, {days()} days)</dt><dd>{sf().entry >= 0 ? "pay" : "receive"} ${Math.abs(sf().entry * 100).toFixed(2)} per contract</dd></div>
              <div><dt>Surface range</dt><dd>{fmtVal(sf().metric, sf().min)} to {fmtVal(sf().metric, sf().max)}</dd></div>
            </dl>
          )}
        </Show>
        <p class="dim small">Prices are Black-Scholes-Merton (European, no dividends) from bm-options, per share; one contract is 100 shares. Theta is per calendar day, vega per volatility point, rho per 1% rate.</p>
      </div>
    </div>
  );
}

/** Slices shown in the 2D curve chart: today, two dates in between, and the last day. */
const SLICE_CLASS = ["c-acc", "c-gold", "c-link", "c-teal"];

/** The same grid in 2D: the metric against the stock price at a few dates (today to the last
 *  day), and a heat map of every price x date with the same colors as the 3D surface. */
function Surface2D(props: { sf: Surface; strikes: number[]; perContract: boolean }) {
  const sf = () => props.sf;
  const pal = () => { void themeKey(); return readPalette(); };
  const sc = () => scaleOf(sf(), pal());
  const label = () => `${METRICS.find((m) => m.id === sf().metric)?.label} (${UNITS[sf().metric]})`;
  /** Row indexes by days left, most first: today, 2/3, 1/3, the last day. */
  const slices = () => {
    const d = sf().days, n = d.length;
    const order = [...d.keys()].sort((a, b) => d[b] - d[a]);
    return [...new Set([0, Math.round((n - 1) / 3), Math.round((2 * (n - 1)) / 3), n - 1].map((k) => order[k]))];
  };
  const dayLabel = (j: number) => {
    const v = sf().days[j];
    return v < 0.5 ? "at expiry" : `${Math.round(v)} days left`;
  };
  const shortDay = (j: number) => (sf().days[j] < 0.5 ? "expiry" : `${Math.round(sf().days[j])}d left`);
  const [hx, setHx] = createSignal<number | null>(null);
  const [cell, setCell] = createSignal<{ i: number; j: number } | null>(null);
  const nearest = (xs: number[], v: number) => xs.reduce((b, x, i) => (Math.abs(x - v) < Math.abs(xs[b] - v) ? i : b), 0);
  // Heat map geometry (SVG units).
  const HW = 640, HH = 260, L = 64, R = 14, T = 10, B = 30;
  const byDays = () => [...sf().days.keys()].sort((a, b) => sf().days[b] - sf().days[a]);
  const cw = () => (HW - L - R) / sf().spots.length;
  const ch = () => (HH - T - B) / sf().days.length;
  const xOf = (spot: number) => L + ((spot - sf().spots[0]) / (sf().spots[sf().spots.length - 1] - sf().spots[0])) * (HW - L - R - cw()) + cw() / 2;
  return (
    <div class="s2d" data-testid="surface2d">
      <div class="s2d-h"><b>{label()}</b> <span class="dim">against the stock price, at a few dates</span></div>
      <div class="edu-legend">
        <For each={slices()}>{(j, k) => <span><i class={`ln-${["acc", "gold", "link", "teal"][k()]}`} />{dayLabel(j)}</span>}</For>
        <span><i class="ln-faint" />strikes</span>
      </div>
      <div class="s2d-chart" onMouseLeave={() => setHx(null)} onMouseMove={(e) => {
        const r = e.currentTarget.getBoundingClientRect();
        const fx = (e.clientX - r.left) / r.width * 640;
        const s0 = sf().spots[0], s1 = sf().spots[sf().spots.length - 1];
        const v = s0 + ((fx - 54) / (640 - 54 - 14)) * (s1 - s0);
        setHx(v >= s0 && v <= s1 ? nearest(sf().spots, v) : null);
      }}>
        <Chart x={[sf().spots[0], sf().spots[sf().spots.length - 1]]} y={[sc().zlo, sc().zhi]} xfmt={(v) => `$${v}`} yfmt={(v) => fmtVal(sf().metric, v).replace("+", "")} xlabel="stock price" h={280} testid="surface2d-curves">
          {(s) => (
            <>
              <For each={props.strikes}>{(k) => <line class="ln thin dash faint" x1={s.X(k)} x2={s.X(k)} y1={s.Y(sc().zlo)} y2={s.Y(sc().zhi)} />}</For>
              <line class="ln thin c-dim" x1={s.X(SPOT)} x2={s.X(SPOT)} y1={s.Y(sc().zlo)} y2={s.Y(sc().zhi)} stroke-dasharray="2 3" />
              <For each={slices()}>{(j, k) => <path class={`ln ${SLICE_CLASS[k()]}`} d={pathD(sf().spots, sf().z[j], s.X, s.Y)} />}</For>
              <Show when={hx() != null}>
                <line class="ln thin c-dim" x1={s.X(sf().spots[hx()!])} x2={s.X(sf().spots[hx()!])} y1={s.Y(sc().zlo)} y2={s.Y(sc().zhi)} />
                <For each={slices()}>{(j, k) => <circle class={`dot ${SLICE_CLASS[k()]}`} r={4} cx={s.X(sf().spots[hx()!])} cy={s.Y(sf().z[j][hx()!])} />}</For>
              </Show>
            </>
          )}
        </Chart>
        <Show when={hx() != null}>
          <div class="s2d-read" data-testid="surface2d-read">
            <span>stock <b>${sf().spots[hx()!].toFixed(2)}</b></span>
            <For each={slices()}>{(j) => <span>{dayLabel(j)}: <b>{fmtVal(sf().metric, sf().z[j][hx()!])}</b>{props.perContract ? ` (${fmtVal(sf().metric, sf().z[j][hx()!] * 100)}/contract)` : ""}</span>}</For>
          </div>
        </Show>
      </div>
      <div class="s2d-h"><b>Heat map</b> <span class="dim">every stock price (across) and date (down, today at the top)</span></div>
      <svg class="edu-svg s2d-heat" viewBox={`0 0 ${HW} ${HH}`} role="img" data-testid="surface2d-heat" onMouseLeave={() => setCell(null)}>
        <For each={byDays()}>{(j, row) => (
          <For each={sf().spots}>{(_, i) => (
            <rect x={L + i() * cw()} y={T + row() * ch()} width={cw() + 0.5} height={ch() + 0.5} fill={css(sc().colorAt(sf().z[j][i()]))}
              onMouseEnter={() => setCell({ i: i(), j })} />
          )}</For>
        )}</For>
        <For each={props.strikes}>{(k) => <line class="ln thin dash c-teal" x1={xOf(k)} x2={xOf(k)} y1={T} y2={HH - B} />}</For>
        <For each={[70, 85, 100, 115, 130]}>{(v) => <text class="tk" x={xOf(v)} y={HH - B + 14} text-anchor="middle">${v}</text>}</For>
        <For each={[0, Math.floor(byDays().length / 2), byDays().length - 1]}>{(row) => <text class="tk" x={L - 6} y={T + (row + 0.5) * ch() + 4} text-anchor="end">{shortDay(byDays()[row])}</text>}</For>
        <text class="al" x={HW - R} y={HH - 4} text-anchor="end">stock price</text>
        <Show when={cell()}>{(c) => {
          const row = () => byDays().indexOf(c().j);
          return <rect class="s2d-cell" x={L + c().i * cw()} y={T + row() * ch()} width={cw()} height={ch()} />;
        }}</Show>
      </svg>
      <div class="s2d-read dim" data-testid="surface2d-cell">
        <Show when={cell()} fallback={<span>Hover the map for exact values. Same colors as the 3D surface{sc().zlo < 0 && sc().zhi > 0 ? ": green above zero, red below" : ""}.</span>}>
          {(c) => <span>stock <b>${sf().spots[c().i].toFixed(2)}</b> · <b>{Math.round(sf().days[c().j] * 10) / 10}</b> days left · {label()}: <b>{fmtVal(sf().metric, sf().z[c().j][c().i])}</b>{props.perContract ? ` (${fmtVal(sf().metric, sf().z[c().j][c().i] * 100)}/contract)` : ""}</span>}
        </Show>
      </div>
    </div>
  );
}
