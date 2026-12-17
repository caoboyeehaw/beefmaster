// Robustness tools: parameter sweep heatmap, walk-forward, Monte Carlo.
import { For, Show, createSignal } from "solid-js";
import { Heat } from "../components/BtParts";
import type { HeatCell } from "../components/BtParts";
import { LineChart } from "../components/SvgCharts";
import { call } from "../lib/backend";
import type { McResult } from "../lib/bindings/McResult";
import type { SweepResult } from "../lib/bindings/SweepResult";
import type { WalkForwardResult } from "../lib/bindings/WalkForwardResult";
import { dateStr, num, pct, pnlClass, usd } from "../lib/fmt";
import type { BacktestRequest, StrategyInfo } from "../lib/types";

const METRIC_OPTS: [string, string, string][] = [
  ["sharpe", "Sharpe", "Return above cash per unit of volatility."],
  ["cagr", "CAGR", "Compound annual growth."],
  ["total_return", "Total return", "Ending equity over starting equity."],
  ["calmar", "Calmar", "CAGR over max drawdown."],
  ["sortino", "Sortino", "Return per unit of downside volatility."],
  ["max_drawdown", "Max drawdown", "Lower is better."],
  ["vol", "Volatility", "Annualised volatility."],
  ["profit_factor", "Profit factor", "Gross profit over gross loss."],
  ["win_rate", "Win rate", "Share of winning trades."],
];
const RISK_KEYS: [string, string, number, number, number][] = [
  ["risk.stop_loss_pct", "Stop-loss %", 3, 20, 5],
  ["risk.trailing_stop_pct", "Trailing stop %", 3, 20, 5],
  ["risk.take_profit_pct", "Take-profit %", 5, 40, 5],
  ["risk.max_position_pct", "Max position %", 20, 100, 5],
];

interface AxisForm { key: string; min: number; max: number; steps: number }
const linspace = (a: AxisForm) => {
  const n = Math.max(2, Math.min(40, Math.round(a.steps)));
  const raw = Array.from({ length: n }, (_, i) => a.min + ((a.max - a.min) * i) / (n - 1));
  const whole = Number.isInteger(a.min) && Number.isInteger(a.max) && (a.max - a.min) / (n - 1) >= 1;
  return [...new Set(raw.map((v) => (whole ? Math.round(v) : Number(v.toPrecision(4)))))];
};

const cfgText = (c: Record<string, number>) => {
  const e = Object.entries(c);
  return e.length ? e.map(([k, v]) => `${k}=${v}`).join(" ") : "defaults";
};
const err = (e: unknown) => (e instanceof Error ? e.message : String(e));

export function Robustness(props: { buildReq: () => BacktestRequest; info: () => StrategyInfo | undefined }) {
  // Axis choices: the strategy's parameters, then the risk controls.
  const keys = () => [
    ...(props.info()?.params ?? []).map((p) => ({ key: p.key, label: p.label, min: p.min, max: p.max, def: p.default })),
    ...RISK_KEYS.map(([key, label, min, max, def]) => ({ key, label, min, max, def })),
  ];
  const seedAxis = (key: string): AxisForm => {
    const k = keys().find((x) => x.key === key);
    if (!k) return { key, min: 1, max: 10, steps: 5 };
    const lo = Math.max(k.min, k.def * 0.5), hi = Math.min(k.max, Math.max(k.def * 1.5, lo + 1e-6));
    return { key, min: Number(lo.toPrecision(4)), max: Number(hi.toPrecision(4)), steps: 5 };
  };

  // ---- sweep
  const [ax, setAx] = createSignal<AxisForm | null>(null);
  const [ay, setAy] = createSignal<AxisForm | null>(null);
  const [metric, setMetric] = createSignal("sharpe");
  const [sweep, setSweep] = createSignal<SweepResult | null>(null);
  const [sweepErr, setSweepErr] = createSignal("");
  const [sweepBusy, setSweepBusy] = createSignal(false);
  const axisX = () => ax() ?? seedAxis(keys()[0]?.key ?? "");
  const runSweep = async () => {
    setSweepBusy(true); setSweepErr(""); setSweep(null);
    const x = axisX(), y = ay();
    try {
      setSweep(await call<SweepResult>("sweep", {
        spec: { request: props.buildReq(), metric: metric(), x: { key: x.key, values: linspace(x) }, y: y ? { key: y.key, values: linspace(y) } : null },
      }));
    } catch (e) { setSweepErr(err(e)); }
    setSweepBusy(false);
  };
  const sweepHeat = () => {
    const s = sweep();
    if (!s) return null;
    const vals = s.cells.flat().filter((v): v is number => v != null).sort((a, b) => a - b);
    const med = vals.length ? vals[Math.floor(vals.length / 2)] : 0;
    const dev = Math.max(1e-9, ...vals.map((v) => Math.abs(v - med)));
    const isPct = ["cagr", "total_return", "max_drawdown", "vol", "win_rate"].includes(s.metric);
    const fmt = (v: number) => (isPct ? `${(v * 100).toFixed(1)}%` : num(v, 2));
    const yv = s.y_values.length ? s.y_values : [null];
    return {
      cols: s.x_values.map(String),
      rows: s.cells.map((row, r) => ({
        label: yv[r] == null ? s.metric : String(yv[r]),
        cells: row.map((v, c): HeatCell => ({
          v, z: v == null ? null : ((v - med) / dev) * (s.higher_is_better ? 1 : -1), text: v == null ? "n/a" : fmt(v),
          best: s.best != null && v != null && s.best.x === s.x_values[c] && (s.best.y ?? null) === (yv[r] ?? null),
          tip: `${s.x_key}=${s.x_values[c]}${yv[r] != null ? `, ${s.y_key}=${yv[r]}` : ""}: ${s.metric} ${v == null ? "failed" : fmt(v)}`,
        })),
      })),
    };
  };

  // ---- walk-forward
  const [isY, setIsY] = createSignal(2);
  const [oosY, setOosY] = createSignal(0.5);
  const [score, setScore] = createSignal("sharpe");
  const [wf, setWf] = createSignal<WalkForwardResult | null>(null);
  const [wfErr, setWfErr] = createSignal("");
  const [wfBusy, setWfBusy] = createSignal(false);
  const runWf = async () => {
    setWfBusy(true); setWfErr(""); setWf(null);
    try { setWf(await call<WalkForwardResult>("walk_forward", { spec: { request: props.buildReq(), is_years: isY(), oos_years: oosY(), score: score(), axes: [] } })); }
    catch (e) { setWfErr(err(e)); }
    setWfBusy(false);
  };

  // ---- Monte Carlo
  const [mode, setMode] = createSignal<"daily" | "trades">("daily");
  const [paths, setPaths] = createSignal(1000);
  const [ddTh, setDdTh] = createSignal(20);
  const [mc, setMc] = createSignal<McResult | null>(null);
  const [mcErr, setMcErr] = createSignal("");
  const [mcBusy, setMcBusy] = createSignal(false);
  const runMc = async () => {
    setMcBusy(true); setMcErr(""); setMc(null);
    try { setMc(await call<McResult>("monte_carlo", { request: props.buildReq(), spec: { mode: mode(), paths: paths(), dd_threshold_pct: ddTh(), seed: 42, horizon: null } })); }
    catch (e) { setMcErr(err(e)); }
    setMcBusy(false);
  };
  const mcX = (m: McResult) => m.p50.map((_, i) => i);
  const mcBands = (m: McResult) => [
    { xs: mcX(m), lo: m.p05, hi: m.p95, color: "var(--teal-hi)", opacity: 0.14 },
    { xs: mcX(m), lo: m.p25, hi: m.p75, color: "var(--teal-hi)", opacity: 0.26 },
  ];
  const mcSeries = (m: McResult) => [
    { name: "Median", color: "var(--teal-hi)", xs: mcX(m), ys: m.p50 },
    { name: "Real run", color: "var(--coral)", xs: m.actual.map((_, i) => i), ys: m.actual },
  ];

  const axisForm = (get: () => AxisForm | null, set: (a: AxisForm | null) => void, id: string, optional: boolean) => (
    <div class="bt-axis">
      <select data-testid={`sweep-${id}-key`} value={get()?.key ?? ""} onChange={(e) => set(e.currentTarget.value ? seedAxis(e.currentTarget.value) : null)} data-tip="Which setting to vary on this axis.">
        <Show when={optional}><option value="">(none)</option></Show>
        <For each={keys()}>{(k) => <option value={k.key} selected={get()?.key === k.key}>{k.label}</option>}</For>
      </select>
      <Show when={get()}>
        {(a) => (
          <>
            <label data-tip="Smallest value tried.">from<input type="number" step="any" data-testid={`sweep-${id}-min`} value={a().min} onInput={(e) => set({ ...a(), min: Number(e.currentTarget.value) })} /></label>
            <label data-tip="Largest value tried.">to<input type="number" step="any" data-testid={`sweep-${id}-max`} value={a().max} onInput={(e) => set({ ...a(), max: Number(e.currentTarget.value) })} /></label>
            <label data-tip="How many evenly spaced values (2 to 40). The grid is limited to 400 runs.">steps<input type="number" min="2" max="40" data-testid={`sweep-${id}-steps`} value={a().steps} onInput={(e) => set({ ...a(), steps: Number(e.currentTarget.value) || 5 })} /></label>
          </>
        )}
      </Show>
    </div>
  );

  return (
    <div class="bt-robust" data-testid="bt-robust">
      <section class="bt-card">
        <h3 data-tip="Re-run the strategy over a grid of one or two settings and colour each cell by the chosen metric. A good setting sits in a broad green area; a lone bright cell is probably luck.">Parameter sweep</h3>
        <div class="bt-row">
          <div class="bt-axes">
            <div class="dim small">X axis</div>{axisForm(() => ax() ?? axisX(), setAx, "x", false)}
            <div class="dim small">Y axis (optional)</div>{axisForm(ay, setAy, "y", true)}
          </div>
          <label data-tip="The result each cell shows.">Metric
            <select data-testid="sweep-metric" value={metric()} onChange={(e) => setMetric(e.currentTarget.value)}>
              <For each={METRIC_OPTS}>{([v, l, tip]) => <option value={v} title={tip}>{l}</option>}</For>
            </select>
          </label>
          <button class="btn primary" data-testid="run-sweep" disabled={sweepBusy()} onClick={runSweep}>{sweepBusy() ? "Sweeping…" : "Run sweep"}</button>
        </div>
        <Show when={sweepErr()}><div class="err" data-testid="sweep-error">{sweepErr()}</div></Show>
        <Show when={sweepHeat()}>
          {(h) => (
            <>
              <Heat testid="sweep-heat" cols={h().cols} rows={h().rows} corner={sweep()!.y_key ? `${sweep()!.y_key} ↓ / ${sweep()!.x_key} →` : sweep()!.x_key} />
              <div class="dim small" data-testid="sweep-best">
                <Show when={sweep()!.best} fallback="every run failed">
                  best {sweep()!.metric}: {num(sweep()!.best!.value, 3)} at {sweep()!.x_key}={sweep()!.best!.x}{sweep()!.best!.y != null ? `, ${sweep()!.y_key}=${sweep()!.best!.y}` : ""} · {sweep()!.runs} runs, {sweep()!.failed} failed. Outlined cell = best.
                </Show>
              </div>
              <Show when={sweep()!.best}>
                <div class="small" data-testid="sweep-luck">
                  <span data-tip={`Deflated Sharpe: the chance the best cell's true Sharpe beats what the luckiest of ${sweep()!.trials} settings with no real edge would show. 0.95 or more passes.`}>
                    Deflated Sharpe {sweep()!.deflated_sharpe == null ? "—" : num(sweep()!.deflated_sharpe!)}: chance the best of {sweep()!.trials} settings beats luck
                  </span>
                  <Show when={sweep()!.pbo != null}>
                    {" · "}<span data-tip="Probability of backtest overfitting: split the dates in half every way, pick the best Sharpe on one half, and count how often it ranks in the bottom half of the other. Near 50%: the winner is luck.">
                      Overfit chance {pct(sweep()!.pbo!, 0)}: how often the winner lands in the bottom half on unseen dates
                    </span>
                  </Show>
                </div>
              </Show>
            </>
          )}
        </Show>
      </section>

      <section class="bt-card">
        <h3 data-tip="Optimise settings on a window of the past, trade the next unseen window with the winner, then roll forward. Only the unseen windows are joined, so the stitched curve is an honest picture of what optimising would have delivered.">Walk-forward</h3>
        <div class="bt-row">
          <label data-tip="Years of history each fold uses to pick its best settings.">In-sample years<input type="number" min="0.5" step="0.5" data-testid="wf-is" value={isY()} onInput={(e) => setIsY(Number(e.currentTarget.value) || 2)} /></label>
          <label data-tip="Years traded unseen after each in-sample window; also how far the folds step forward.">Out-of-sample years<input type="number" min="0.25" step="0.25" data-testid="wf-oos" value={oosY()} onInput={(e) => setOosY(Number(e.currentTarget.value) || 0.5)} /></label>
          <label data-tip="What the in-sample search maximises.">Optimise
            <select data-testid="wf-score" value={score()} onChange={(e) => setScore(e.currentTarget.value)}><option value="sharpe">Sharpe</option><option value="calmar">Calmar</option></select>
          </label>
          <button class="btn primary" data-testid="run-wf" disabled={wfBusy()} onClick={runWf}>{wfBusy() ? "Optimising…" : "Run walk-forward"}</button>
        </div>
        <div class="dim small">Uses the strategy's standard parameter grid. Needs more history than the window total: widen Start in Setup.</div>
        <Show when={wfErr()}><div class="err" data-testid="wf-error">{wfErr()}</div></Show>
        <Show when={wf()}>
          {(w) => (
            <>
              <LineChart testid="wf-chart" yfmt={(v) => usd(v, 0)} series={[
                { name: "Walk-forward", color: "var(--coral)", xs: w().t, ys: w().equity },
                { name: "Request settings", color: "var(--teal-hi)", xs: w().t, ys: w().default_equity, dash: "4 3" },
                { name: "Buy & hold", color: "var(--dim)", xs: w().t, ys: w().benchmark, dash: "2 3" },
              ]} />
              <div class="dim small"><span class="swatch" style={{ background: "var(--coral)" }} /> walk-forward (out-of-sample only) <span class="swatch" style={{ background: "var(--teal-hi)" }} /> your settings, same windows <span class="swatch" style={{ background: "var(--dim)" }} /> buy &amp; hold</div>
              <table class="grid bt-wf-stats" data-testid="wf-stats">
                <thead><tr><th></th><th class="r">Walk-forward</th><th class="r">Your settings</th><th class="r">Buy &amp; hold</th></tr></thead>
                <tbody>
                  <For each={[["Total return", "total", true, "Return over the stitched out-of-sample windows."], ["CAGR", "cagr", true, "Annualised over those windows."], ["Sharpe", "sharpe", false, "Return above cash per unit of volatility, out-of-sample."], ["Max drawdown", "max_dd", true, "Worst fall inside the stitched curve."], ["Calmar", "calmar", false, "CAGR over max drawdown."]] as [string, "total" | "cagr" | "sharpe" | "max_dd" | "calmar", boolean, string][]}>
                    {([label, k, isPct, tip]) => <tr data-tip={tip}><td>{label}</td>
                      <td class="r">{isPct ? pct(w().oos[k]) : num(w().oos[k])}</td><td class="r dim">{isPct ? pct(w().default[k]) : num(w().default[k])}</td><td class="r dim">{isPct ? pct(w().bench[k]) : num(w().bench[k])}</td></tr>}
                  </For>
                  <tr data-tip={`Deflated Sharpe: the chance the walk-forward's true Sharpe beats what the luckiest of the ${w().configs} settings tried in each window would show on the same days, if none had a real edge. 0.95 or more passes.`}><td>Deflated Sharpe</td><td class="r" data-testid="wf-dsr">{w().deflated_sharpe == null ? "—" : num(w().deflated_sharpe!)}</td><td class="dim" colspan="2">chance the pick from {w().configs} settings beats luck</td></tr>
                  <tr data-tip="Mean out-of-sample score over mean in-sample score. Near 1: the optimum held up on unseen data. Near 0 or negative: it was curve-fit."><td>Efficiency (OOS / IS)</td><td class="r">{w().efficiency == null ? "—" : num(w().efficiency!)}</td><td></td><td></td></tr>
                  <tr data-tip="Share of folds whose unseen window ended with a gain."><td>Folds profitable</td><td class="r">{pct(w().folds_profitable, 0)}</td><td></td><td></td></tr>
                  <tr data-tip="Share of folds where the walk-forward pick beat buy and hold."><td>Folds beating buy &amp; hold</td><td class="r">{pct(w().folds_beat_bench, 0)}</td><td></td><td></td></tr>
                </tbody>
              </table>
              <div class="scroll tall">
                <table class="grid" data-testid="wf-folds">
                  <thead><tr><th>#</th><th>Out-of-sample window</th><th>Settings picked in-sample</th><th class="r" data-tip="Score the picked settings had in-sample.">IS score</th><th class="r" data-tip="Score the same settings got on the unseen window.">OOS score</th><th class="r">OOS return</th><th class="r">Buy &amp; hold</th><th class="r" data-tip="Trades entered inside the window.">Trades</th></tr></thead>
                  <tbody>
                    <For each={w().folds}>
                      {(f, i) => <tr><td>{i() + 1}</td><td>{dateStr(f.oos_start)} to {dateStr(f.oos_end)}</td><td class="mono">{cfgText(f.chosen)}</td><td class="r">{num(f.is_score)}</td><td class="r">{num(f.oos_score)}</td><td class={`r ${pnlClass(f.oos_ret)}`}>{pct(f.oos_ret)}</td><td class={`r ${pnlClass(f.bench_ret)}`}>{pct(f.bench_ret)}</td><td class="r">{f.oos_trades}</td></tr>}
                    </For>
                  </tbody>
                </table>
              </div>
              <div class="dim small">{w().notes.join(" ")}</div>
            </>
          )}
        </Show>
      </section>

      <section class="bt-card">
        <h3 data-tip="Shuffle the order of this run's own returns many times to see how much of the result was luck of the sequence. Wide bands mean the outcome depended heavily on order.">Monte Carlo</h3>
        <div class="bt-row">
          <label data-tip="Daily: resample the equity curve's daily returns. Trades: resample the dollar result of each trade and add them up. Trades needs at least 5.">Resample
            <select data-testid="mc-mode" value={mode()} onChange={(e) => setMode(e.currentTarget.value as "daily" | "trades")}><option value="daily">Daily returns</option><option value="trades">Trades</option></select>
          </label>
          <label data-tip="Number of simulated paths, up to 5000.">Paths<input type="number" min="100" max="5000" step="100" data-testid="mc-paths" value={paths()} onInput={(e) => setPaths(Number(e.currentTarget.value) || 1000)} /></label>
          <label data-tip="Probability of a drawdown at least this deep is reported separately.">Drawdown %<input type="number" min="1" max="99" data-testid="mc-dd" value={ddTh()} onInput={(e) => setDdTh(Number(e.currentTarget.value) || 20)} /></label>
          <button class="btn primary" data-testid="run-mc" disabled={mcBusy()} onClick={runMc}>{mcBusy() ? "Simulating…" : "Run Monte Carlo"}</button>
        </div>
        <Show when={mcErr()}><div class="err" data-testid="mc-error">{mcErr()}</div></Show>
        <Show when={mc()}>
          {(m) => (
            <>
              <LineChart testid="mc-chart" bands={mcBands(m())} series={mcSeries(m())} yfmt={(v) => usd(v, 0)} xfmt={(v) => `${m().mode === "daily" ? "day" : "trade"} ${Math.round(v)}`} />
              <div class="dim small"><span class="swatch" style={{ background: "var(--teal-hi)" }} /> median, shaded 25-75% and 5-95% of {m().paths} paths <span class="swatch" style={{ background: "var(--coral)" }} /> the real run</div>
              <div class="bt-cards">
                <table class="grid" data-testid="mc-stats">
                  <tbody>
                    <tr data-tip="Share of simulated paths that end below the starting equity."><td>Probability of loss</td><td class="r">{pct(m().prob_loss, 1)}</td></tr>
                    <tr data-tip={`Share of paths whose worst fall from a peak reached ${m().dd_threshold_pct}%.`}><td>Probability of {m().dd_threshold_pct}% drawdown</td><td class="r" data-testid="mc-prob-dd">{pct(m().prob_dd_threshold, 1)}</td></tr>
                    <tr data-tip="Half the paths had a smaller worst drawdown than this."><td>Median max drawdown</td><td class="r">{pct(m().median_max_dd)}</td></tr>
                    <tr data-tip="Only 1 path in 20 had a worse drawdown than this: a sensible worst case to plan for."><td>95th percentile max drawdown</td><td class="r">{pct(m().p95_max_dd)}</td></tr>
                    <tr data-tip="Middle ending equity across paths."><td>Median final equity</td><td class="r">{usd(m().median_final, 0)}</td></tr>
                    <tr data-tip="1 path in 20 ended below this."><td>5th percentile final</td><td class="r">{usd(m().p05_final, 0)}</td></tr>
                    <tr data-tip="1 path in 20 ended above this."><td>95th percentile final</td><td class="r">{usd(m().p95_final, 0)}</td></tr>
                    <tr data-tip="Where the real run's ending equity ranks among the simulated ones. Near 50% is typical; far above means the real sequence was lucky."><td>Real run percentile</td><td class="r">{pct(m().actual_percentile, 0)}</td></tr>
                    <tr data-tip="Worst fall of the real run, for comparison."><td>Real max drawdown</td><td class="r">{pct(m().actual_max_dd)}</td></tr>
                  </tbody>
                </table>
                <table class="grid" data-testid="mc-dd-table">
                  <thead><tr><th data-tip="Drawdown depth">Drawdown of at least</th><th class="r" data-tip="Share of paths that reached it.">Probability</th></tr></thead>
                  <tbody><For each={m().dd_probs}>{(d) => <tr><td>{d.threshold_pct}%</td><td class="r">{pct(d.prob, 1)}</td></tr>}</For></tbody>
                </table>
              </div>
              <Show when={m().notes.length}><div class="note">{m().notes.join(" ")}</div></Show>
            </>
          )}
        </Show>
      </section>
    </div>
  );
}
