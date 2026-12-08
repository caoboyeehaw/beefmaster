import { For, Show, createResource, createSignal } from "solid-js";
import { Candles, type Overlays } from "../components/Candles";
import { call } from "../lib/backend";
import { num } from "../lib/fmt";
import { setSymbol, symbol } from "../lib/store";
import type { Bar } from "../lib/types";

const DAY = 86400;
// Yahoo limits intraday history: 5m ≈ 60 days, 1h ≈ 730 days.
const RANGES: [string, number][] = [["1M", 30], ["3M", 91], ["6M", 182], ["1Y", 365], ["5Y", 1826]];
const INTERVALS = ["1d", "1h", "5m"];

export function Charts() {
  const [input, setInput] = createSignal(symbol());
  const [interval, setInterval_] = createSignal("1d");
  const [range, setRange] = createSignal("6M");
  const [ov, setOv] = createSignal<Overlays>({ sma20: true, sma50: true, bb: false });
  const [error, setError] = createSignal("");

  const [bars] = createResource(() => ({ s: symbol(), i: interval(), r: range() }), async ({ s, i, r }) => {
    const days = Math.min(RANGES.find((x) => x[0] === r)![1], i === "5m" ? 55 : i === "1h" ? 700 : 99999);
    const end = Math.floor(Date.now() / 1000);
    try {
      setError("");
      const raw = await call<Bar[]>("history", { symbol: s, start: end - days * DAY, end, interval: i });
      const seen = new Set<number>();
      return raw.sort((a, b) => a.t - b.t).filter((b) => !seen.has(b.t) && seen.add(b.t));
    } catch (e) { setError(e instanceof Error ? e.message : String(e)); return []; }
  });
  const last = () => { const b = bars(); return b?.length ? b[b.length - 1] : undefined; };
  const toggle = (k: keyof Overlays) => setOv({ ...ov(), [k]: !ov()[k] });

  return (
    <div class="tab charts" data-testid="view-charts">
      <div class="toolbar">
        <input data-testid="chart-symbol" value={input()} onInput={(e) => setInput(e.currentTarget.value)} onKeyDown={(e) => e.key === "Enter" && setSymbol(input().trim().toUpperCase())} />
        <div class="seg" data-testid="interval-picker">
          <For each={INTERVALS}>{(i) => <button classList={{ on: interval() === i }} data-testid={`interval-${i}`} onClick={() => setInterval_(i)}>{i}</button>}</For>
        </div>
        <div class="seg" data-testid="range-picker">
          <For each={RANGES}>{([r]) => <button classList={{ on: range() === r }} data-testid={`range-${r}`} onClick={() => setRange(r)}>{r}</button>}</For>
        </div>
        <label class="chk"><input type="checkbox" checked={ov().sma20} onChange={() => toggle("sma20")} />SMA 20</label>
        <label class="chk"><input type="checkbox" checked={ov().sma50} onChange={() => toggle("sma50")} />SMA 50</label>
        <label class="chk"><input type="checkbox" data-testid="bb-toggle" checked={ov().bb} onChange={() => toggle("bb")} />Bollinger 20,2</label>
        <span class="grow" />
        <Show when={last()}>{(b) => <span class="dim">{symbol()} O {num(b().open)} H {num(b().high)} L {num(b().low)} C {num(b().close)}</span>}</Show>
      </div>
      <Show when={error()}><div class="err">{error()}</div></Show>
      <div class="chart-wrap">
        <Candles bars={bars() ?? []} overlays={ov()} />
        <Show when={bars.loading}><div class="overlay">loading…</div></Show>
      </div>
    </div>
  );
}
