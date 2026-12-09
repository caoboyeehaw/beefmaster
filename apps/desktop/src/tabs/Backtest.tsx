import { For, Show, createEffect, createSignal, on, onMount } from "solid-js";
import { LineChart } from "../components/SvgCharts";
import { call } from "../lib/backend";
import { dateStr, dayTs, num, pct, pnlClass, usd } from "../lib/fmt";
import { backtestSeed, catalog, catalogError, loadCatalog, setBacktestSeed, viewCode } from "../lib/store";
import type { BacktestRequest, BacktestResult, Metrics } from "../lib/types";

const METRICS: [keyof Metrics, string, (v: number) => string][] = [
  ["total_return", "Total return", (v) => pct(v)], ["cagr", "CAGR", (v) => pct(v)], ["vol", "Volatility", (v) => pct(v)],
  ["sharpe", "Sharpe", (v) => num(v)], ["sortino", "Sortino", (v) => num(v)], ["max_drawdown", "Max drawdown", (v) => pct(v)],
  ["calmar", "Calmar", (v) => num(v)], ["win_rate", "Win rate", (v) => pct(v)], ["profit_factor", "Profit factor", (v) => num(v)],
  ["exposure", "Exposure", (v) => pct(v)], ["trades", "Trades", (v) => num(v, 0)],
];

export function Backtest() {
  onMount(() => void loadCatalog());
  const [sid, setSid] = createSignal("");
  const [params, setParams] = createSignal<Record<string, number>>({});
  const [symbols, setSymbols] = createSignal("SPY");
  const [start, setStart] = createSignal(dateStr(Date.now() / 1000 - 5 * 365 * 86400));
  const [end, setEnd] = createSignal(dateStr(Date.now() / 1000));
  const [cash, setCash] = createSignal(100000);
  const [result, setResult] = createSignal<BacktestResult | null>(null);
  const [error, setError] = createSignal("");
  const [busy, setBusy] = createSignal(false);

  const info = () => catalog().find((s) => s.id === sid());
  const pick = (id: string) => {
    const s = catalog().find((x) => x.id === id);
    setSid(id);
    setParams(Object.fromEntries((s?.params ?? []).map((p) => [p.key, p.default])));
    if (s?.required_symbols.length) setSymbols(s.required_symbols.join(","));
    setResult(null);
  };
  createEffect(on([catalog, backtestSeed], () => {
    const c = catalog();
    if (!c.length) return;
    const seed = backtestSeed();
    // "Backtest this" from Research: pick the strategy and run it right away.
    if (seed && c.some((s) => s.id === seed)) { pick(seed); setBacktestSeed(null); queueMicrotask(() => void run()); }
    else if (!sid()) pick(c[0].id);
  }));

  const run = async () => {
    setBusy(true); setError(""); setResult(null);
    const req: BacktestRequest = { strategy: sid(), params: params(), symbols: symbols().split(/[\s,]+/).filter(Boolean).map((s) => s.toUpperCase()), start: dayTs(start()), end: dayTs(end()), initial_cash: cash() };
    try { setResult(await call<BacktestResult>("backtest", { request: req })); } catch (e) { setError(e instanceof Error ? e.message : String(e)); }
    setBusy(false);
  };
  const series = () => {
    const r = result();
    if (!r) return [];
    const xs = r.t;
    return [
      { name: "Strategy", color: "var(--coral)", xs, ys: r.equity },
      { name: `Buy & hold ${r.benchmark_symbol}`, color: "var(--dim)", xs, ys: r.benchmark, dash: "4 3" },
    ];
  };

  return (
    <div class="tab backtest" data-testid="view-backtest">
      <section class="pane">
        <h3>Setup</h3>
        <Show when={catalogError()}><div class="err">{catalogError()}</div></Show>
        <div class="form col">
          <label>Strategy
            <select data-testid="strategy-select" value={sid()} onChange={(e) => pick(e.currentTarget.value)}>
              <For each={catalog()}>{(s) => <option value={s.id} selected={s.id === sid()}>{s.name}</option>}</For>
            </select>
          </label>
          <Show when={info()}><div class="dim small">{info()!.description}</div></Show>
          <Show when={info()}><button class="btn" data-testid="bt-view-code" onClick={() => viewCode(sid())}>View code</button></Show>
          <For each={info()?.params ?? []}>
            {(p) => <label>{p.label}<input type="number" step="any" min={p.min} max={p.max} data-testid={`param-${p.key}`} value={params()[p.key] ?? p.default} onInput={(e) => setParams({ ...params(), [p.key]: Number(e.currentTarget.value) })} /></label>}
          </For>
          <label>Symbols<input data-testid="bt-symbols" value={symbols()} onInput={(e) => setSymbols(e.currentTarget.value)} /></label>
          <label>Start<input type="date" data-testid="bt-start" value={start()} onInput={(e) => setStart(e.currentTarget.value)} /></label>
          <label>End<input type="date" data-testid="bt-end" value={end()} onInput={(e) => setEnd(e.currentTarget.value)} /></label>
          <label>Starting cash<input type="number" value={cash()} onInput={(e) => setCash(Number(e.currentTarget.value) || 100000)} /></label>
          <button class="btn primary" data-testid="run-backtest" disabled={busy() || !sid()} onClick={run}>{busy() ? "Running…" : "Run backtest"}</button>
        </div>
        <Show when={error()}><div class="err" data-testid="bt-error">{error()}</div></Show>
      </section>

      <section class="pane wide">
        <h3>Equity vs buy & hold <Show when={result()}><span class="dim">{result()!.symbols.join(", ")}</span></Show></h3>
        <LineChart series={series()} testid="equity-chart" yfmt={(v) => usd(v, 0)} />
        <Show when={result()?.synthetic_option_prices}><div class="note">synthetic option prices (Black-Scholes on VIX / realized vol): no free historical chains</div></Show>
        <Show when={result()?.notes?.length}><div class="note">{result()!.notes.join(" · ")}</div></Show>
        <Show when={!result() && !busy()}><div class="empty">run a strategy to see results</div></Show>
        <Show when={result()}>
          {(r) => (
            <div class="bt-lower">
              <table class="grid" data-testid="metrics-table">
                <thead><tr><th>Metric</th><th class="r" colSpan={2}>Value</th></tr></thead>
                <tbody>
                  <tr><th></th><th class="r">Strategy</th><th class="r">{r().benchmark_symbol}</th></tr>
                  <For each={METRICS}>{([k, label, f]) => {
                    const cell = (m: Metrics) => (m[k] == null ? "—" : f(m[k] as number));
                    return <tr><td>{label}</td><td class="r">{cell(r().metrics)}</td><td class="r dim">{cell(r().benchmark_metrics)}</td></tr>;
                  }}</For>
                </tbody>
              </table>
              <div class="scroll tall">
                <table class="grid" data-testid="trades-table">
                  <thead><tr><th>Entry</th><th>Exit</th><th>Symbol</th><th>Type</th><th class="r">Return</th><th class="r">P/L</th></tr></thead>
                  <tbody>
                    <For each={r().trades} fallback={<tr><td colSpan={6} class="empty">no trades</td></tr>}>
                      {(t) => <tr><td>{dateStr(t.entry_t)}</td><td>{t.open ? "open" : dateStr(t.exit_t)}</td><td>{t.symbol}</td><td>{t.label}</td><td class={`r ${pnlClass(t.ret)}`}>{pct(t.ret)}</td><td class={`r ${pnlClass(t.pnl)}`}>{usd(t.pnl)}</td></tr>}
                    </For>
                  </tbody>
                </table>
              </div>
            </div>
          )}
        </Show>
      </section>
    </div>
  );
}
