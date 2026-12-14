// Hand-rolled SVG charts: equity curves and the option risk profile. Flat, no deps.
import { For, Show, createEffect, createMemo, createSignal, onCleanup } from "solid-js";
import { dateStr, num, usd } from "../lib/fmt";
import type { RiskProfile } from "../lib/types";

const W = 800;
const H = 300;
const M = { l: 64, r: 16, t: 12, b: 28 };

const ticks = (lo: number, hi: number, n = 5) => {
  const span = hi - lo || 1;
  const raw = span / n;
  const mag = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * mag).find((s) => s >= raw) ?? raw;
  const out: number[] = [];
  for (let v = Math.ceil(lo / step) * step; v <= hi + 1e-9; v += step) out.push(v);
  return out;
};

export interface Series { name: string; color: string; xs: number[]; ys: number[]; dash?: string }

function Axes(p: { x: (v: number) => number; y: (v: number) => number; yt: number[]; xt: { v: number; label: string }[]; yfmt: (v: number) => string }) {
  return (
    <>
      <For each={p.yt}>
        {(v) => (
          <g>
            <line x1={M.l} x2={W - M.r} y1={p.y(v)} y2={p.y(v)} class="grid" />
            <text x={M.l - 6} y={p.y(v) + 4} text-anchor="end" class="axis">{p.yfmt(v)}</text>
          </g>
        )}
      </For>
      <For each={p.xt}>{(t) => <text x={p.x(t.v)} y={H - 8} text-anchor="middle" class="axis">{t.label}</text>}</For>
    </>
  );
}

export interface Band { xs: number[]; lo: number[]; hi: number[]; color: string; opacity?: number }

/** A vertical marker at x, with optional labels just left and right of it (e.g. in-sample / out-of-sample). */
export interface Mark { x: number; left?: string; right?: string }

/** A stretch of the first series to trace (e.g. a trade from entry to exit). */
export interface Span { from: number; to: number; label?: string }

/** Index of the x in sorted `xs` nearest to `v`. */
function nearest(xs: number[], v: number) {
  let lo = 0, hi = xs.length - 1;
  while (hi - lo > 1) { const mid = (lo + hi) >> 1; if (xs[mid] < v) lo = mid; else hi = mid; }
  return Math.abs(xs[hi] - v) < Math.abs(xs[lo] - v) ? hi : lo;
}

/** Equity vs benchmark. xs are unix seconds unless `xfmt` says otherwise; `bands` are shaded ranges.
 *  Hovering shows a dot on every line at the cursor with their values; `span` traces a stretch of
 *  the first series with a dot running from its start to its end. Dots are HTML over the SVG so
 *  they stay round although the SVG stretches. */
export function LineChart(props: { series: Series[]; bands?: Band[]; testid?: string; yfmt?: (v: number) => string; xfmt?: (v: number) => string; span?: Span | null; marks?: Mark[] }) {
  const g = createMemo(() => {
    const bands = props.bands ?? [];
    const xs = [...props.series.flatMap((s) => s.xs), ...bands.flatMap((b) => b.xs)];
    const ys = [...props.series.flatMap((s) => s.ys), ...bands.flatMap((b) => [...b.lo, ...b.hi])];
    if (!xs.length) return null;
    const x0 = Math.min(...xs), x1 = Math.max(...xs);
    let y0 = Math.min(...ys), y1 = Math.max(...ys);
    const pad = (y1 - y0) * 0.05 || 1;
    y0 -= pad; y1 += pad;
    const x = (v: number) => M.l + ((v - x0) / (x1 - x0 || 1)) * (W - M.l - M.r);
    const y = (v: number) => H - M.b - ((v - y0) / (y1 - y0)) * (H - M.t - M.b);
    const inv = (px: number) => x0 + ((px - M.l) / (W - M.l - M.r)) * (x1 - x0);
    const xf = props.xfmt ?? ((v: number) => dateStr(v).slice(0, 7));
    const xt = Array.from({ length: 5 }, (_, i) => { const v = x0 + ((x1 - x0) * i) / 4; return { v, label: xf(v) }; });
    return { x, y, inv, yt: ticks(y0, y1), xt };
  });
  const yf = (v: number) => (props.yfmt ?? ((n: number) => num(n, 0)))(v);
  const tipX = (v: number) => (props.xfmt ? props.xfmt(v) : dateStr(v));
  const at = (px: number, py: number) => ({ left: `${(px / W) * 100}%`, top: `${(py / H) * 100}%` });

  // Cursor hover: the data x under the mouse, then each series' nearest point.
  const [hover, setHover] = createSignal<number | null>(null);
  const onMove = (e: MouseEvent) => {
    const c = g(); if (!c) return;
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const px = ((e.clientX - r.left) / r.width) * W;
    setHover(px < M.l || px > W - M.r ? null : c.inv(px));
  };
  const points = createMemo(() => {
    const c = g(), h = hover();
    if (!c || h == null) return [];
    return props.series.filter((s) => s.xs.length).map((s) => {
      const i = nearest(s.xs, h);
      return { name: s.name, color: s.color, t: s.xs[i], v: s.ys[i], px: c.x(s.xs[i]), py: c.y(s.ys[i]) };
    });
  });

  // Span: the traced stretch of the first series and a dot that runs along it.
  const seg = createMemo(() => {
    const s = props.series[0], sp = props.span;
    if (!s?.xs.length || !sp) return null;
    const a = nearest(s.xs, sp.from), b = Math.max(a, nearest(s.xs, sp.to));
    return { s, a, b };
  });
  const [run, setRun] = createSignal(0);
  createEffect(() => {
    if (!seg()) return;
    let raf = 0;
    const start = performance.now();
    const step = (t: number) => { setRun(Math.min(1, (t - start) / 900)); if (t - start < 900) raf = requestAnimationFrame(step); };
    setRun(0);
    raf = requestAnimationFrame(step);
    onCleanup(() => cancelAnimationFrame(raf));
  });
  const mover = createMemo(() => {
    const z = seg(), c = g();
    if (!z || !c) return null;
    const i = z.a + Math.round(run() * (z.b - z.a));
    return { px: c.x(z.s.xs[i]), py: c.y(z.s.ys[i]) };
  });

  return (
    <div class="lc" onMouseMove={onMove} onMouseLeave={() => setHover(null)}>
      <svg viewBox={`0 0 ${W} ${H}`} class="chart" data-testid={props.testid} preserveAspectRatio="none">
        <Show when={g()}>
          {(c) => (
            <>
              <Axes x={c().x} y={c().y} yt={c().yt} xt={c().xt} yfmt={props.yfmt ?? ((v) => num(v, 0))} />
              <For each={props.bands ?? []}>
                {(b) => <polygon fill={b.color} fill-opacity={b.opacity ?? 0.18} stroke="none" points={[...b.xs.map((v, i) => [v, b.hi[i]]), ...b.xs.map((_, i) => [b.xs[b.xs.length - 1 - i], b.lo[b.xs.length - 1 - i]])].map(([px, py]) => `${c().x(px).toFixed(1)},${c().y(py).toFixed(1)}`).join(" ")} />}
              </For>
              <For each={props.marks ?? []}>
                {(m) => (
                  <g class="lc-mark">
                    <line x1={c().x(m.x)} x2={c().x(m.x)} y1={M.t} y2={H - M.b} />
                    <Show when={m.left}><text x={c().x(m.x) - 6} y={M.t + 12} text-anchor="end" class="axis">{m.left}</text></Show>
                    <Show when={m.right}><text x={c().x(m.x) + 6} y={M.t + 12} text-anchor="start" class="axis">{m.right}</text></Show>
                  </g>
                )}
              </For>
              <For each={props.series}>
                {(s) => <polyline fill="none" stroke={s.color} stroke-width="1.5" stroke-dasharray={s.dash} points={s.xs.map((v, i) => `${c().x(v).toFixed(1)},${c().y(s.ys[i]).toFixed(1)}`).join(" ")} />}
              </For>
              <Show when={seg()}>
                {(z) => (
                  <>
                    <rect class="lc-span" x={c().x(z().s.xs[z().a])} width={Math.max(1, c().x(z().s.xs[z().b]) - c().x(z().s.xs[z().a]))} y={M.t} height={H - M.t - M.b} />
                    <polyline fill="none" stroke="var(--gold)" stroke-width="3" points={z().s.xs.slice(z().a, z().b + 1).map((v, k) => `${c().x(v).toFixed(1)},${c().y(z().s.ys[z().a + k]).toFixed(1)}`).join(" ")} />
                  </>
                )}
              </Show>
              <Show when={points()[0]}>{(p) => <line class="lc-guide" x1={p().px} x2={p().px} y1={M.t} y2={H - M.b} />}</Show>
            </>
          )}
        </Show>
      </svg>
      <Show when={seg() && g()}>
        <i class="lc-dot lc-entry" style={at(g()!.x(seg()!.s.xs[seg()!.a]), g()!.y(seg()!.s.ys[seg()!.a]))} data-tip="entry" />
        <i class="lc-dot lc-exit" style={at(g()!.x(seg()!.s.xs[seg()!.b]), g()!.y(seg()!.s.ys[seg()!.b]))} data-tip="exit" />
      </Show>
      <Show when={mover()}>{(m) => <i class="lc-dot lc-mover" data-testid={props.testid ? `${props.testid}-mover` : undefined} style={at(m().px, m().py)} />}</Show>
      <For each={points()}>{(p) => <i class="lc-dot" style={{ ...at(p.px, p.py), background: p.color }} />}</For>
      <Show when={points().length}>
        <div class="lc-tip" data-testid={props.testid ? `${props.testid}-tip` : undefined}
          style={points()[0].px > W * 0.6 ? { right: `${(1 - points()[0].px / W) * 100 + 1}%` } : { left: `${(points()[0].px / W) * 100 + 1}%` }}>
          <b>{tipX(points()[0].t)}</b>
          <For each={points()}>{(p) => <span><i style={{ background: p.color }} />{p.name}<em>{yf(p.v)}</em></span>}</For>
        </div>
      </Show>
    </div>
  );
}

/** Payoff diagram: P/L at expiry and today vs underlying price. */
export function RiskChart(props: { profile: RiskProfile | null; spot: number; testid?: string }) {
  const g = createMemo(() => {
    const p = props.profile;
    if (!p || !p.spots.length) return null;
    const xs = p.spots;
    const ys = [...p.pl_expiry, ...p.pl_today, 0];
    const x0 = xs[0], x1 = xs[xs.length - 1];
    let y0 = Math.min(...ys), y1 = Math.max(...ys);
    const pad = (y1 - y0) * 0.08 || 1;
    y0 -= pad; y1 += pad;
    const x = (v: number) => M.l + ((v - x0) / (x1 - x0 || 1)) * (W - M.l - M.r);
    const y = (v: number) => H - M.b - ((v - y0) / (y1 - y0)) * (H - M.t - M.b);
    const xt = ticks(x0, x1, 6).map((v) => ({ v, label: num(v, 0) }));
    return { p, x, y, yt: ticks(y0, y1), xt };
  });
  const pts = (c: NonNullable<ReturnType<typeof g>>, ys: number[]) => c.p.spots.map((s, i) => `${c.x(s).toFixed(1)},${c.y(ys[i]).toFixed(1)}`).join(" ");
  return (
    <svg viewBox={`0 0 ${W} ${H}`} class="chart" data-testid={props.testid} preserveAspectRatio="none">
      <Show when={g()} fallback={<text x={W / 2} y={H / 2} text-anchor="middle" class="axis">add legs to see the risk profile</text>}>
        {(c) => (
          <>
            <Axes x={c().x} y={c().y} yt={c().yt} xt={c().xt} yfmt={(v) => usd(v, 0)} />
            <line x1={M.l} x2={W - M.r} y1={c().y(0)} y2={c().y(0)} class="zero" />
            <line x1={c().x(props.spot)} x2={c().x(props.spot)} y1={M.t} y2={H - M.b} class="spotline" />
            <polyline fill="none" stroke="var(--teal-hi)" stroke-width="1.5" stroke-dasharray="4 3" points={pts(c(), c().p.pl_today)} />
            <polyline fill="none" stroke="var(--coral)" stroke-width="1.75" points={pts(c(), c().p.pl_expiry)} />
            <For each={c().p.breakevens}>
              {(b) => (
                <g>
                  <rect x={c().x(b) - 3} y={c().y(0) - 3} width="6" height="6" fill="var(--gold)" />
                  <text x={c().x(b)} y={c().y(0) - 8} text-anchor="middle" class="axis">{num(b, 2)}</text>
                </g>
              )}
            </For>
            <text x={M.l + 6} y={M.t + 10} class="axis" fill="var(--coral)">expiry</text>
            <text x={M.l + 52} y={M.t + 10} class="axis" fill="var(--teal-hi)">today</text>
          </>
        )}
      </Show>
    </svg>
  );
}
