// Tiny SVG chart kit for the Education diagrams. Colors come from CSS classes in
// education.css (CSS variables), so dark/light themes and accents just work.
import { For, type JSX, Show } from "solid-js";

export const W = 640;
export const H = 250;
const M = { l: 54, r: 14, t: 12, b: 30 };

export const niceTicks = (lo: number, hi: number, n = 5): number[] => {
  const span = hi - lo || 1;
  const raw = span / n;
  const mag = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * mag).find((s) => s >= raw) ?? raw;
  const out: number[] = [];
  for (let v = Math.ceil(lo / step - 1e-9) * step; v <= hi + 1e-9; v += step) out.push(Math.abs(v) < step * 1e-9 ? 0 : v);
  return out;
};

export interface Scales { X: (v: number) => number; Y: (v: number) => number; x0: number; x1: number; y0: number; y1: number; w: number; h: number }

export function pathD(xs: number[], ys: number[], X: (v: number) => number, Y: (v: number) => number): string {
  let d = "";
  let pen = false;
  xs.forEach((x, i) => {
    const y = ys[i];
    if (!Number.isFinite(y)) { pen = false; return; }
    d += `${pen ? "L" : "M"}${X(x).toFixed(1)},${Y(y).toFixed(1)}`;
    pen = true;
  });
  return d;
}

let clipSeq = 0;

/** Axes + grid; children draw in data space through `X`/`Y` and are clipped to the plot area. */
export function Chart(props: {
  x: [number, number];
  y: [number, number];
  xfmt?: (v: number) => string;
  yfmt?: (v: number) => string;
  xticks?: number[];
  yticks?: number[];
  xlabel?: string;
  ylabel?: string;
  h?: number;
  testid?: string;
  children: (s: Scales) => JSX.Element;
}) {
  const h = () => props.h ?? H;
  const clip = `edu-clip-${++clipSeq}`;
  const s = (): Scales => {
    const [x0, x1] = props.x;
    const [y0, y1] = props.y;
    const hh = h();
    return {
      x0, x1, y0, y1, w: W, h: hh,
      X: (v) => M.l + ((v - x0) / (x1 - x0 || 1)) * (W - M.l - M.r),
      Y: (v) => hh - M.b - ((v - y0) / (y1 - y0 || 1)) * (hh - M.t - M.b),
    };
  };
  const xf = (v: number) => (props.xfmt ?? String)(v);
  const yf = (v: number) => (props.yfmt ?? String)(v);
  return (
    <svg class="edu-svg" viewBox={`0 0 ${W} ${h()}`} role="img" data-testid={props.testid}>
      <For each={props.yticks ?? niceTicks(props.y[0], props.y[1], 5)}>
        {(v) => (
          <g>
            <line class={v === 0 ? "zero" : "gl"} x1={M.l} x2={W - M.r} y1={s().Y(v)} y2={s().Y(v)} />
            <text class="tk" x={M.l - 6} y={s().Y(v) + 4} text-anchor="end">{yf(v)}</text>
          </g>
        )}
      </For>
      <For each={props.xticks ?? niceTicks(props.x[0], props.x[1], 6)}>
        {(v) => (
          <g>
            <line class="gl v" x1={s().X(v)} x2={s().X(v)} y1={M.t} y2={h() - M.b} />
            <text class="tk" x={s().X(v)} y={h() - M.b + 14} text-anchor="middle">{xf(v)}</text>
          </g>
        )}
      </For>
      <Show when={props.xlabel}><text class="al" x={W - M.r} y={h() - 4} text-anchor="end">{props.xlabel}</text></Show>
      <Show when={props.ylabel}><text class="al" x={M.l + 2} y={M.t + 2}>{props.ylabel}</text></Show>
      <defs><clipPath id={clip}><rect x={M.l} y={M.t} width={W - M.l - M.r} height={h() - M.t - M.b} /></clipPath></defs>
      <g clip-path={`url(#${clip})`}>{props.children(s())}</g>
    </svg>
  );
}

export function Slider(props: {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  fmt?: (v: number) => string;
  onInput: (v: number) => void;
  testid?: string;
}) {
  return (
    <label class="edu-slider">
      <span class="sl-l">{props.label}</span>
      <input type="range" min={props.min} max={props.max} step={props.step ?? 1} value={props.value} data-testid={props.testid}
        onInput={(e) => props.onInput(Number(e.currentTarget.value))} />
      <b class="sl-v">{(props.fmt ?? String)(props.value)}</b>
    </label>
  );
}

export function Seg<T extends string>(props: { value: T; options: { id: T; label: string }[]; onChange: (v: T) => void; testid?: string }) {
  return (
    <div class="seg" data-testid={props.testid}>
      <For each={props.options}>{(o) => <button classList={{ on: props.value === o.id }} data-testid={props.testid ? `${props.testid}-${o.id}` : undefined} onClick={() => props.onChange(o.id)}>{o.label}</button>}</For>
    </div>
  );
}

export function Legend(props: { items: { cls: string; label: string }[] }) {
  return (
    <div class="edu-legend">
      <For each={props.items}>{(i) => <span><i class={i.cls} />{i.label}</span>}</For>
    </div>
  );
}

export function Readout(props: { items: { k: string; v: string; cls?: string }[] }) {
  return (
    <dl class="edu-read">
      <For each={props.items}>{(i) => <div><dt>{i.k}</dt><dd class={i.cls}>{i.v}</dd></div>}</For>
    </dl>
  );
}

export const money = (v: number, d = 2) =>
  `${v < 0 ? "-" : ""}$${Math.abs(v).toLocaleString("en-US", { minimumFractionDigits: d, maximumFractionDigits: d })}`;
export const pctS = (v: number, d = 1) => `${(v * 100).toFixed(d)}%`;
export const Offline = (props: { err: unknown }) => (
  <div class="err">Pricing needs the backend (bm-server or the desktop app): {String((props.err as Error)?.message ?? props.err)}</div>
);
