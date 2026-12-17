// Compare: overlay the last few runs and line their metrics up side by side. A best value is
// bolded only when the ticked runs cover the same window.
import { For, Show, createSignal } from "solid-js";
import { LineChart } from "../components/SvgCharts";
import { clearRuns, dropRun, runs } from "../lib/btHistory";
import { dateStr, num, pct } from "../lib/fmt";
import type { BacktestResult, Metrics } from "../lib/types";

/** First and last bar of a run, as dates. */
const windowOf = (r: BacktestResult) => (r.t.length ? `${dateStr(r.t[0])} → ${dateStr(r.t[r.t.length - 1])}` : "—");

const COLORS = ["var(--coral)", "var(--teal-hi)", "var(--gold)", "var(--green)", "var(--link)", "var(--red)"];

// [key, label, format, higher is better, tip]
const ROWS: [keyof Metrics, string, (v: number) => string, boolean, string][] = [
  ["total_return", "Total return", (v) => pct(v), true, "Ending equity over starting equity, minus 1."],
  ["cagr", "CAGR", (v) => pct(v), true, "Compound annual growth rate."],
  ["vol", "Volatility", (v) => pct(v), false, "Annualised standard deviation of daily returns."],
  ["sharpe", "Sharpe", (v) => num(v), true, "Return above cash per unit of volatility."],
  ["sortino", "Sortino", (v) => num(v), true, "Return per unit of downside volatility."],
  ["max_drawdown", "Max drawdown", (v) => pct(v), false, "Largest fall from a peak."],
  ["calmar", "Calmar", (v) => num(v), true, "CAGR over max drawdown."],
  ["win_rate", "Win rate", (v) => pct(v, 0), true, "Share of winning trades."],
  ["profit_factor", "Profit factor", (v) => num(v), true, "Gross profit over gross loss."],
  ["exposure", "Time in market", (v) => pct(v, 0), false, "Share of days with a position open."],
  ["trades", "Trades", (v) => num(v, 0), true, "Number of round trips."],
];

export function BacktestCompare() {
  const [off, setOff] = createSignal<Set<number>>(new Set<number>());
  const shown = () => runs().filter((r) => !off().has(r.id));
  const toggle = (id: number) => { const s = new Set(off()); if (s.has(id)) s.delete(id); else s.add(id); setOff(s); };
  const colorOf = (id: number) => COLORS[runs().findIndex((r) => r.id === id) % COLORS.length];
  const series = () => shown().map((r) => ({
    name: r.label, color: colorOf(r.id), xs: r.result.t, ys: r.result.equity.map((e) => (e / r.result.equity[0]) * 100),
  }));
  /** The ticked runs cover the same dates, so a "best" means something. */
  const sameWindow = () => new Set(shown().map((r) => windowOf(r.result))).size <= 1;
  const best = (k: keyof Metrics, higher: boolean) => {
    if (!sameWindow()) return null;
    const vals = shown().map((r) => r.result.metrics[k] as number | null);
    const ok = vals.filter((v): v is number => v != null);
    if (ok.length < 2) return null;
    return higher ? Math.max(...ok) : Math.min(...ok);
  };

  return (
    <div class="bt-compare" data-testid="bt-compare">
      <Show when={runs().length} fallback={<div class="empty">run a backtest: the last 6 runs are kept here for comparison</div>}>
        <div class="bt-row">
          <h3 class="grow" data-tip="Every run is kept in memory (last 6) until the app closes. Tick runs to overlay them.">Last {runs().length} runs</h3>
          <button class="btn" data-testid="compare-clear" onClick={() => { clearRuns(); setOff(new Set<number>()); }}>Clear</button>
        </div>
        <LineChart testid="compare-chart" series={series()} yfmt={(v) => num(v, 0)} />
        <div class="dim small">equity rebased to 100 at each run's start</div>
        <div class="scroll">
          <table class="grid bt-compare-table" data-testid="compare-table">
            <thead>
              <tr>
                <th></th>
                <For each={runs()}>
                  {(r) => (
                    <th class="r">
                      <label class="bt-run" data-tip={r.label}>
                        <input type="checkbox" checked={!off().has(r.id)} onChange={() => toggle(r.id)} />
                        <span class="swatch" style={{ background: colorOf(r.id) }} />
                        <span class="bt-run-name">{r.label}</span>
                      </label>
                      <button class="x" data-tip="Remove this run" onClick={() => dropRun(r.id)}>×</button>
                    </th>
                  )}
                </For>
              </tr>
            </thead>
            <tbody>
              <tr data-tip="First and last bar of each run" data-testid="compare-window">
                <td>Window</td>
                <For each={runs()}>{(r) => <td class="r small" classList={{ dim: off().has(r.id) }}>{windowOf(r.result)}</td>}</For>
              </tr>
              <For each={ROWS}>
                {([k, label, f, higher, tip]) => {
                  const b = () => best(k, higher);
                  return (
                    <tr data-tip={tip}>
                      <td>{label}</td>
                      <For each={runs()}>
                        {(r) => {
                          const v = r.result.metrics[k] as number | null;
                          return <td class="r" classList={{ "bt-best": v != null && b() === v && !off().has(r.id) }}>{v == null ? "—" : f(v)}</td>;
                        }}
                      </For>
                    </tr>
                  );
                }}
              </For>
            </tbody>
          </table>
        </div>
        <Show when={sameWindow()} fallback={<div class="note" data-testid="compare-windows-differ">The ticked runs cover different windows, so no best is marked. Tick runs over the same dates to compare them.</div>}>
          <div class="dim small">Bold = best of the ticked runs (same window).</div>
        </Show>
      </Show>
    </div>
  );
}
