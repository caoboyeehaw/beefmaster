// Candles + volume + SMA/Bollinger overlays on lightweight-charts (flat, square theme).
import { CandlestickSeries, ColorType, HistogramSeries, LineSeries, createChart, type UTCTimestamp } from "lightweight-charts";
import { Show, createEffect, onCleanup, onMount } from "solid-js";
import { themeKey } from "../lib/settings";
import type { Bar } from "../lib/types";

export interface Overlays { sma20: boolean; sma50: boolean; bb: boolean }

const sma = (xs: number[], n: number) => xs.map((_, i) => (i + 1 < n ? null : xs.slice(i + 1 - n, i + 1).reduce((a, b) => a + b, 0) / n));
const stdev = (xs: number[], n: number) =>
  xs.map((_, i) => {
    if (i + 1 < n) return null;
    const w = xs.slice(i + 1 - n, i + 1);
    const m = w.reduce((a, b) => a + b, 0) / n;
    return Math.sqrt(w.reduce((a, b) => a + (b - m) ** 2, 0) / n);
  });

/** Rebuilt when the theme changes (lightweight-charts takes colors at creation). */
export function Candles(props: { bars: Bar[]; overlays: Overlays }) {
  return <Show when={themeKey()} keyed>{(_key: string) => <CandlesInner {...props} />}</Show>;
}

function CandlesInner(props: { bars: Bar[]; overlays: Overlays }) {
  let host!: HTMLDivElement;
  let dispose: (() => void) | undefined;
  let redraw: (() => void) | undefined;

  onMount(() => {
    const css = getComputedStyle(document.documentElement);
    const v = (n: string) => css.getPropertyValue(n).trim();
    const chart = createChart(host, {
      autoSize: true,
      layout: { background: { type: ColorType.Solid, color: v("--ink") }, textColor: v("--dim"), fontFamily: v("--font-ui"), fontSize: 11 },
      grid: { vertLines: { color: v("--panel-2") }, horzLines: { color: v("--panel-2") } },
      rightPriceScale: { borderColor: v("--line") },
      timeScale: { borderColor: v("--line"), timeVisible: true },
    });
    const candles = chart.addSeries(CandlestickSeries, { upColor: v("--green"), downColor: v("--red"), borderVisible: false, wickUpColor: v("--green"), wickDownColor: v("--red") });
    const vol = chart.addSeries(HistogramSeries, { priceFormat: { type: "volume" }, priceScaleId: "" });
    vol.priceScale().applyOptions({ scaleMargins: { top: 0.82, bottom: 0 } });
    const line = (color: string) => chart.addSeries(LineSeries, { color, lineWidth: 1, priceLineVisible: false, lastValueVisible: false });
    const s20 = line(v("--gold")), s50 = line(v("--link")), bbU = line(v("--faint")), bbL = line(v("--faint"));

    redraw = () => {
      const bars = props.bars;
      const t = (b: Bar) => b.t as UTCTimestamp;
      candles.setData(bars.map((b) => ({ time: t(b), open: b.open, high: b.high, low: b.low, close: b.close })));
      vol.setData(bars.map((b) => ({ time: t(b), value: b.volume, color: b.close >= b.open ? v("--green") + "66" : v("--red") + "66" })));
      const closes = bars.map((b) => b.close);
      const mk = (vals: (number | null)[], on: boolean) => (on ? bars.flatMap((b, i) => (vals[i] == null ? [] : [{ time: t(b), value: vals[i] as number }])) : []);
      s20.setData(mk(sma(closes, 20), props.overlays.sma20));
      s50.setData(mk(sma(closes, 50), props.overlays.sma50));
      const m = sma(closes, 20), sd = stdev(closes, 20);
      bbU.setData(mk(m.map((x, i) => (x == null ? null : x + 2 * (sd[i] as number))), props.overlays.bb));
      bbL.setData(mk(m.map((x, i) => (x == null ? null : x - 2 * (sd[i] as number))), props.overlays.bb));
      if (bars.length) chart.timeScale().fitContent();
    };
    redraw();
    dispose = () => chart.remove();
  });
  createEffect(() => {
    void props.bars; void props.overlays.sma20; void props.overlays.sma50; void props.overlays.bb;
    redraw?.();
  });
  onCleanup(() => dispose?.());
  return <div class="candles" ref={host} data-testid="candles" />;
}
