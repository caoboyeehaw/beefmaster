import { For, Show, createEffect, createMemo, createSignal, on, onMount } from "solid-js";
import { Heat, StatTable } from "../components/BtParts";
import type { HeatCell, StatRow } from "../components/BtParts";
import { LineChart, type Span } from "../components/SvgCharts";
import { call } from "../lib/backend";
import { saveRun } from "../lib/btHistory";
import { dateStr, dayTs, num, pct, pnlClass, usd } from "../lib/fmt";
import { backtestSeed, blends, catalog, catalogError, loadBlends, loadCatalog, openBlend, setBacktestSeed, viewCode } from "../lib/store";
import type { BacktestSeed } from "../lib/store";
import type { Blend } from "../lib/bindings/Blend";
import type { GenFilter } from "../lib/bindings/GenFilter";
import type { GenList } from "../lib/bindings/GenList";
import type { GenRow } from "../lib/bindings/GenRow";
import type { BacktestRequest, BacktestResult, Metrics, RiskControls, StrategyInfo } from "../lib/types";
import { BacktestCompare } from "./BacktestCompare";
import { Robustness } from "./BacktestRobust";

const METRICS: [keyof Metrics, string, (v: number) => string, string][] = [
  ["total_return", "Total return", (v) => pct(v), "Ending equity over starting equity, minus 1."],
  ["cagr", "CAGR", (v) => pct(v), "Compound annual growth rate: the steady yearly return that gives the same ending equity."],
  ["vol", "Volatility", (v) => pct(v), "Annualised standard deviation of daily returns. How bumpy the ride was."],
  ["sharpe", "Sharpe", (v) => num(v), "Daily return above the cash yield, divided by its standard deviation, annualised. Above 1 is decent, above 2 is rare. ± is one standard error, counting skew and fat tails: the true Sharpe is likely within two of them."],
  ["sortino", "Sortino", (v) => num(v), "Like Sharpe but only downside moves count as risk."],
  ["max_drawdown", "Max drawdown", (v) => pct(v), "Largest fall from a peak to a later low."],
  ["calmar", "Calmar", (v) => num(v), "CAGR divided by the max drawdown: return per unit of worst-case pain."],
  ["win_rate", "Win rate", (v) => pct(v), "Share of trades that made money."],
  ["profit_factor", "Profit factor", (v) => num(v), "Total profit of winning trades over total loss of losing trades. Above 1 means profitable."],
  ["exposure", "Time in market", (v) => pct(v), "Share of trading days with any position open. The rest of the time the account sat in cash."],
  ["trades", "Trades", (v) => num(v, 0), "Number of round trips, including one still open at the end."],
];

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const VIEWS = ["Summary", "Charts", "Trades", "Robustness", "Compare"] as const;
type View = (typeof VIEWS)[number];

/** A saved blend as a strategy: `blend:<id>`, its own symbols, no parameters. */
const blendInfo = (b: Blend): StrategyInfo => ({
  id: `blend:${b.id}`, name: `Blend: ${b.name}`, category: "equity", citation: "Beefmaster blend",
  description: `${(b.description || "Your behavior tree").replace(/[.\s]+$/, "")}. Walks the tree each day per symbol; prompt nodes follow their branches as written (no model in the loop).`,
  params: [], required_symbols: b.symbols, optional_symbols: [], min_symbols: 1, max_symbols: 20, synthetic_options: false,
});

/** A generated rule as a strategy: its own symbols, no parameters. */
const genInfo = (g: GenRow): StrategyInfo => ({
  id: g.id, name: `${g.id}: ${g.label}`, category: g.options ? "options" : "equity", citation: "Generated rule",
  description: `Generated rule: ${g.label}. Fixed symbols, no parameters.`,
  params: [], required_symbols: g.symbols, optional_symbols: [], min_symbols: g.symbols.length, max_symbols: g.symbols.length, synthetic_options: g.options,
});
/** Generated rules opened here this session (module-level: survives tab switches). */
const [gens, setGens] = createSignal<GenRow[]>([]);
const addGen = (g: GenRow) => { if (!gens().some((x) => x.id === g.id)) setGens([...gens(), g]); };
/** One generated rule by its exact id, or null. */
async function findGen(id: string): Promise<GenRow | null> {
  const filter: Partial<GenFilter> = { text: id, limit: 20 };
  const l = await call<GenList>("generated_list", { filter });
  return l.rows.find((r) => r.id === id) ?? null;
}

const opt = (s: string) => (s.trim() === "" || !Number.isFinite(Number(s)) ? null : Number(s));
const cap = (v: number | null | undefined, f: (x: number) => string) => (v == null ? "—" : f(v));

interface RiskForm { sizing: "fixed" | "vol_target"; target: number; window: number; maxPos: number; stop: string; take: string; trail: string; rebalance: "daily" | "weekly" | "monthly" }
const RISK0: RiskForm = { sizing: "fixed", target: 15, window: 20, maxPos: 100, stop: "", take: "", trail: "", rebalance: "daily" };

export function Backtest() {
  onMount(() => { void loadCatalog(); void loadBlends(); });
  /** Every strategy plus the saved blends and the generated rules opened here. */
  const strategies = () => [...catalog(), ...blends().map(blendInfo), ...gens().map(genInfo)];
  const isBlend = () => sid().startsWith("blend:");
  const isGen = () => gens().some((g) => g.id === sid());
  const [sid, setSid] = createSignal("");
  const [params, setParams] = createSignal<Record<string, number>>({});
  const [symbols, setSymbols] = createSignal("SPY");
  const [start, setStart] = createSignal(dateStr(Date.now() / 1000 - 5 * 365 * 86400));
  const [end, setEnd] = createSignal(dateStr(Date.now() / 1000));
  const [cash, setCash] = createSignal(100000);
  /** Square-root market impact coefficient (0 = off); see BacktestRequest.impact. */
  const [impact, setImpact] = createSignal(0);
  const [rk, setRk] = createSignal<RiskForm>({ ...RISK0 });
  const setR = <K extends keyof RiskForm>(k: K, v: RiskForm[K]) => setRk({ ...rk(), [k]: v });
  const [result, setResult] = createSignal<BacktestResult | null>(null);
  const [error, setError] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  const [view, setView] = createSignal<View>("Summary");
  /** BacktestRequest.realistic_option_costs: delta/DTE/VIX spreads, SPY vol by tenor, BEY cash. */
  const [realOpt, setRealOpt] = createSignal(false);

  const info = () => strategies().find((s) => s.id === sid());
  const pick = (id: string) => {
    const s = strategies().find((x) => x.id === id);
    setSid(id);
    setParams(Object.fromEntries((s?.params ?? []).map((p) => [p.key, p.default])));
    if (s?.required_symbols.length) setSymbols(s.required_symbols.join(","));
    setResult(null);
  };
  /** Pick the seed's strategy, then its params, symbols and window where it has them. */
  const applySeed = (seed: BacktestSeed) => {
    pick(seed.strategy);
    if (seed.params) setParams({ ...params(), ...seed.params });
    if (seed.symbols?.length && !isBlend() && !isGen()) setSymbols(seed.symbols.join(","));
    if (seed.start) setStart(seed.start);
    if (seed.end) setEnd(seed.end);
  };
  const [genId, setGenId] = createSignal("");
  /** Look a generated rule up by id and pick it. */
  const openGen = async (raw: string) => {
    const id = raw.trim().toLowerCase();
    if (!id) return;
    setError("");
    try {
      const g = await findGen(id);
      if (!g) { setError(`no generated rule ${id}`); return; }
      addGen(g); pick(g.id); setGenId("");
    } catch (e) { setError(e instanceof Error ? e.message : String(e)); }
  };
  createEffect(on([catalog, blends, backtestSeed, gens], () => {
    const c = strategies();
    if (!catalog().length) return;
    const seed = backtestSeed();
    if (seed) {
      // A generated rule is listed from its row: add it, and this runs again.
      if (seed.gen && !gens().some((g) => g.id === seed.gen!.id)) { addGen(seed.gen); return; }
      // "Backtest this": pick the strategy with the sender's settings and run it right away.
      if (c.some((s) => s.id === seed.strategy)) { setBacktestSeed(null); applySeed(seed); queueMicrotask(() => void run()); return; }
      if (seed.strategy.startsWith("gen_")) {
        setBacktestSeed(null);
        void findGen(seed.strategy).then((g) => (g ? setBacktestSeed({ ...seed, gen: g }) : setError(`no generated rule ${seed.strategy}`))).catch((e) => setError(String(e)));
        return;
      }
      // A blend not loaded yet waits; anything else is unknown.
      if (!seed.strategy.startsWith("blend:")) { setBacktestSeed(null); setError(`unknown strategy ${seed.strategy}`); }
    }
    if (!sid()) pick(c[0].id);
  }));

  const riskControls = (): RiskControls => {
    const r = rk();
    return { sizing: r.sizing, target_vol_pct: r.target, vol_window: r.window, max_position_pct: r.maxPos, stop_loss_pct: opt(r.stop), take_profit_pct: opt(r.take), trailing_stop_pct: opt(r.trail), rebalance: r.rebalance };
  };
  const baseReq = (): BacktestRequest => ({
    strategy: sid(), params: params(), symbols: symbols().split(/[\s,]+/).filter(Boolean).map((s) => s.toUpperCase()),
    start: dayTs(start()), end: dayTs(end()), initial_cash: cash(), risk: riskControls(), impact: impact(),
  });
  const buildReq = (): BacktestRequest => ({ ...baseReq(), realistic_option_costs: realOpt() });
  const riskTag = () => {
    const r = rk();
    const t = [impact() > 0 ? `impact ${impact()}` : "", r.sizing === "vol_target" ? `vol ${r.target}%` : "", r.maxPos < 100 ? `max ${r.maxPos}%` : "", opt(r.stop) != null ? `SL ${r.stop}%` : "", opt(r.take) != null ? `TP ${r.take}%` : "", opt(r.trail) != null ? `trail ${r.trail}%` : "", r.rebalance !== "daily" ? r.rebalance : ""];
    return t.filter(Boolean).join(" ");
  };

  const run = async () => {
    setBusy(true); setError(""); setResult(null);
    try {
      const res = await call<BacktestResult>("backtest", { request: buildReq() });
      setResult(res);
      saveRun(`${res.name} · ${res.symbols.join("+")}${riskTag() ? ` · ${riskTag()}` : ""}${realOpt() ? " · real option costs" : ""}`, res);
    } catch (e) { setError(e instanceof Error ? e.message : String(e)); }
    setBusy(false);
  };

  const [span, setSpan] = createSignal<Span | null>(null);
  const series = () => {
    const r = result();
    if (!r) return [];
    return [
      { name: "Strategy", color: "var(--coral)", xs: r.t, ys: r.equity },
      { name: `Buy & hold ${r.benchmark_symbol}`, color: "var(--dim)", xs: r.t, ys: r.benchmark, dash: "4 3" },
      // The symbols you typed, as if simply bought at the start (equal weight).
      ...(r.hold?.length ? [{ name: `Buy & hold ${r.symbols.join(" + ")}`, color: "var(--teal-hi)", xs: r.t, ys: r.hold, dash: "2 2" }] : []),
    ];
  };

  // ---- derived chart data
  const underwater = () => {
    const r = result();
    if (!r) return { series: [], bands: [] };
    const ys = r.drawdown.map((d) => -d);
    return { series: [{ name: "Drawdown", color: "var(--red)", xs: r.t, ys }], bands: [{ xs: r.t, lo: ys, hi: ys.map(() => 0), color: "var(--red)", opacity: 0.22 }] };
  };
  const rolling = () => {
    const r = result();
    if (!r) return [];
    const pick = (v: (number | null)[], name: string, color: string) => {
      const xs: number[] = [], ys: number[] = [];
      v.forEach((y, i) => { if (y != null) { xs.push(r.t[i]); ys.push(y); } });
      return { name, color, xs, ys };
    };
    return [pick(r.analytics.rolling_sharpe_6m, "6 months", "var(--teal-hi)"), pick(r.analytics.rolling_sharpe_12m, "12 months", "var(--gold)")].filter((s) => s.xs.length > 1);
  };
  const monthly = createMemo(() => {
    const r = result();
    if (!r) return { cols: MONTHS, rows: [] as { label: string; cells: HeatCell[]; extra: HeatCell }[] };
    const a = r.analytics;
    const scale = Math.max(0.02, ...a.monthly.map((m) => Math.abs(m.ret)));
    const yscale = Math.max(0.05, ...a.yearly.map((m) => Math.abs(m.ret)));
    const cell = (v: number | null, name: string, sc: number): HeatCell => ({ v, z: v == null ? null : v / sc, text: v == null ? "" : (v * 100).toFixed(1), tip: v == null ? "" : `${name}: ${pct(v)}` });
    const rows = a.yearly.map((y) => ({
      label: String(y.year),
      cells: MONTHS.map((_, mi) => { const m = a.monthly.find((x) => x.year === y.year && x.month === mi + 1); return cell(m ? m.ret : null, `${MONTHS[mi]} ${y.year}`, scale); }),
      extra: cell(y.ret, `${y.year} total`, yscale),
    }));
    return { cols: MONTHS, rows };
  });

  const benchRows = (r: BacktestResult): StatRow[] => {
    const b = r.analytics.vs_benchmark;
    return [
      { label: "Alpha (annual)", value: pct(b.alpha), tip: "Return per year not explained by market exposure: strategy excess return minus beta times the benchmark's excess return." },
      { label: "Beta", value: num(b.beta), tip: "How much the strategy moves per 1% move in the benchmark. 1 = same swings, 0 = unrelated." },
      { label: "Correlation", value: num(b.correlation), tip: "How closely daily returns track the benchmark: 1 identical, 0 unrelated, -1 opposite." },
      { label: "Tracking error", value: pct(b.tracking_error), tip: "Annualised standard deviation of the daily gap between strategy and benchmark returns." },
      { label: "Information ratio", value: num(b.information_ratio), tip: "Average yearly gap to the benchmark divided by the tracking error." },
      { label: "Up capture", value: cap(b.up_capture, (v) => pct(v, 0)), tip: "Share of the benchmark's gains on its up days that the strategy captured." },
      { label: "Down capture", value: cap(b.down_capture, (v) => pct(v, 0)), tip: "Share of the benchmark's losses on its down days that the strategy suffered. Below 100% is good." },
    ];
  };
  const tradeRows = (r: BacktestResult): StatRow[] => {
    const t = r.analytics.trade_stats;
    return [
      { label: "Average trade", value: usd(t.avg_trade), tip: "Mean profit or loss per trade in dollars.", cls: pnlClass(t.avg_trade) },
      { label: "Average win", value: cap(t.avg_win, (v) => usd(v)), tip: "Mean profit of the winning trades.", cls: "up" },
      { label: "Average loss", value: cap(t.avg_loss, (v) => usd(v)), tip: "Mean loss of the losing trades.", cls: "down" },
      { label: "Payoff ratio", value: cap(t.payoff_ratio, (v) => num(v)), tip: "Average win divided by the size of the average loss." },
      { label: "Best trade", value: usd(t.best_trade), tip: "Largest single trade profit.", cls: "up" },
      { label: "Worst trade", value: usd(t.worst_trade), tip: "Largest single trade loss.", cls: "down" },
      { label: "Avg holding period", value: `${num(t.avg_holding_days, 1)} d`, tip: "Mean calendar days from entry to exit." },
      { label: "Max consecutive losses", value: String(t.max_consecutive_losses), tip: "Longest run of losing trades in a row, by exit date. Plan for a streak at least this long." },
      { label: "Expectancy", value: usd(t.expectancy), tip: "Win rate times average win plus loss rate times average loss: what one more trade is worth on average.", cls: pnlClass(t.expectancy) },
      { label: "Expectancy (return)", value: pct(t.expectancy_pct), tip: "The same average, on each trade's return over the capital it put at risk.", cls: pnlClass(t.expectancy_pct) },
    ];
  };
  const distRows = (r: BacktestResult): StatRow[] => {
    const d = r.analytics.distribution;
    return [
      { label: "Skew", value: num(d.skew), tip: "Asymmetry of daily returns. Negative means the big days are the losing ones." },
      { label: "Excess kurtosis", value: num(d.kurtosis), tip: "Tail weight of daily returns compared with a normal curve (0). Higher means rarer, larger moves." },
      { label: "VaR 95% (1 day)", value: pct(d.var95), tip: "On 95% of days the loss was smaller than this (historical, from this run's own daily returns)." },
      { label: "CVaR 95% (1 day)", value: pct(d.cvar95), tip: "Average loss on the worst 5% of days: how bad it gets when VaR is breached." },
      { label: "Best day", value: pct(d.best_day), tip: "Largest one-day gain.", cls: "up" },
      { label: "Worst day", value: pct(d.worst_day), tip: "Largest one-day loss.", cls: "down" },
      { label: "Positive months", value: pct(d.positive_months, 0), tip: "Share of calendar months that ended with a gain." },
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
              <optgroup label="Strategies">
                <For each={catalog()}>{(s) => <option value={s.id} selected={s.id === sid()}>{s.name}</option>}</For>
              </optgroup>
              <Show when={blends().length}>
                <optgroup label="Blends">
                  <For each={blends()}>{(b) => <option value={`blend:${b.id}`} selected={`blend:${b.id}` === sid()} data-testid={`strategy-blend-${b.id}`}>Blend: {b.name}</option>}</For>
                </optgroup>
              </Show>
              <Show when={gens().length}>
                <optgroup label="Generated rules">
                  <For each={gens()}>{(g) => <option value={g.id} selected={g.id === sid()} data-testid={`strategy-gen-${g.id}`}>{g.id}: {g.label}</option>}</For>
                </optgroup>
              </Show>
            </select>
          </label>
          <label data-tip="A generated rule by id (they are listed in Blend > Zoo > Generated)">Generated rule
            <input data-testid="bt-gen-id" placeholder="gen_0346, then Enter" value={genId()} onInput={(e) => setGenId(e.currentTarget.value)} onChange={(e) => void openGen(e.currentTarget.value)} />
          </label>
          <Show when={info()}><div class="dim small">{info()!.description}</div></Show>
          <Show when={info()}>
            <Show when={isBlend()} fallback={<Show when={!isGen()}><button class="btn" data-testid="bt-view-code" onClick={() => viewCode(sid())}>View code</button></Show>}>
              <button class="btn" data-testid="bt-open-blend" onClick={() => openBlend(sid().slice(6))}>Open blend</button>
            </Show>
          </Show>
          <For each={info()?.params ?? []}>
            {(p) => <label>{p.label}<input type="number" step="any" min={p.min} max={p.max} data-testid={`param-${p.key}`} value={params()[p.key] ?? p.default} onInput={(e) => setParams({ ...params(), [p.key]: Number(e.currentTarget.value) })} /></label>}
          </For>
          <label>Symbols<input data-testid="bt-symbols" value={symbols()} disabled={isBlend() || isGen()} data-tip={isBlend() ? "A blend trades its own symbols: change them in the Blend tab" : isGen() ? "A generated rule trades its own symbols" : undefined} onInput={(e) => setSymbols(e.currentTarget.value)} /></label>
          <label>Start<input type="date" data-testid="bt-start" value={start()} onInput={(e) => setStart(e.currentTarget.value)} /></label>
          <label>End<input type="date" data-testid="bt-end" value={end()} onInput={(e) => setEnd(e.currentTarget.value)} /></label>
          <label>Starting cash<input type="number" value={cash()} onInput={(e) => setCash(Number(e.currentTarget.value) || 100000)} /></label>
          <label data-tip="Volume-aware fills. Off charges every stock fill the flat 2 bps slippage. On, a fill also pays the square-root market impact: coefficient x the stock's daily volatility x the square root of the order's share of its average daily dollar volume, both from the 20 days before the fill, capped at 10%. Big orders in thin names cost more; names with no volume history pay only the flat slippage. Raise Starting cash to see what size does to a strategy.">Market impact
            <select data-testid="bt-impact" value={String(impact())} onChange={(e) => setImpact(Number(e.currentTarget.value))}>
              <option value="0">off</option><option value="0.5">low (0.5)</option><option value="1">typical (1.0)</option><option value="2">high (2.0)</option>
            </select>
          </label>

          <details class="bt-risk" data-testid="bt-risk" open={info()?.category === "equity"}>
            <summary data-tip="Sizing, stops and rebalance frequency applied on top of the strategy. Left alone they change nothing. They act on stock positions only, not option combos.">Risk and sizing</summary>
            <div class="form col">
              <label data-tip="Fixed uses the strategy's own weight. Vol-target scales each position down when its recent volatility is above the target (never up: no leverage), and sizes it when the strategy opens or rebalances it.">Sizing
                <select data-testid="risk-sizing" value={rk().sizing} onChange={(e) => setR("sizing", e.currentTarget.value as RiskForm["sizing"])}>
                  <option value="fixed">Fixed fraction</option><option value="vol_target">Volatility target</option>
                </select>
              </label>
              <Show when={rk().sizing === "vol_target"}>
                <label data-tip="Annualised volatility each position is sized to.">Target vol %<input type="number" min="1" step="1" data-testid="risk-target" value={rk().target} onInput={(e) => setR("target", Number(e.currentTarget.value) || 15)} /></label>
                <label data-tip="Trading days of past returns used to measure each symbol's volatility.">Vol window (days)<input type="number" min="2" max="504" step="1" value={rk().window} onInput={(e) => setR("window", Number(e.currentTarget.value) || 20)} /></label>
              </Show>
              <label data-tip="No single stock position may exceed this share of equity.">Max position %<input type="number" min="1" max="100" step="1" data-testid="risk-maxpos" value={rk().maxPos} onInput={(e) => setR("maxPos", Number(e.currentTarget.value) || 100)} /></label>
              <label data-tip="Sell when the close is this far below the average entry price. Fills at the next open, so a gap can cost more. Blank = off.">Stop-loss %<input type="number" min="0" step="0.5" placeholder="off" data-testid="risk-stop" value={rk().stop} onInput={(e) => setR("stop", e.currentTarget.value)} /></label>
              <label data-tip="Sell when the close is this far above the average entry price. Blank = off.">Take-profit %<input type="number" min="0" step="0.5" placeholder="off" data-testid="risk-take" value={rk().take} onInput={(e) => setR("take", e.currentTarget.value)} /></label>
              <label data-tip="Sell when the close falls this far below the highest close since entry: the stop rises with the price. Blank = off.">Trailing stop %<input type="number" min="0" step="0.5" placeholder="off" data-testid="risk-trail" value={rk().trail} onInput={(e) => setR("trail", e.currentTarget.value)} /></label>
              <label data-tip="Stock orders reach the market only on the last bar of each week or month (stops still act at once). Strategies that already trade monthly are unaffected.">Rebalance
                <select data-testid="risk-rebalance" value={rk().rebalance} onChange={(e) => setR("rebalance", e.currentTarget.value as RiskForm["rebalance"])}>
                  <option value="daily">Daily (as the strategy asks)</option><option value="weekly">Weekly</option><option value="monthly">Monthly</option>
                </select>
              </label>
            </div>
          </details>
          <label class="chk" data-tip="Option fills pay part of a modelled bid-ask spread that widens for out-of-the-money and short-dated legs and when the VIX is high (never below one tick), instead of a flat 2.5% of mid. SPY's vol follows the VIX term structure by expiry, and cash earns the T-bill yield as a bond-equivalent rate. Off reproduces earlier results.">
            <input type="checkbox" data-testid="bt-real-option-costs" checked={realOpt()} onChange={(e) => setRealOpt(e.currentTarget.checked)} />Realistic option costs
          </label>
          <button class="btn primary" data-testid="run-backtest" disabled={busy() || !sid()} onClick={run}>{busy() ? "Running…" : "Run backtest"}</button>
        </div>
        <Show when={error()}><div class="err" data-testid="bt-error">{error()}</div></Show>
      </section>

      <section class="pane wide">
        <div class="seg bt-views" data-testid="bt-views">
          <For each={VIEWS}>{(v) => <button classList={{ on: view() === v }} data-testid={`bt-view-${v.toLowerCase()}`} onClick={() => setView(v)}>{v}</button>}</For>
        </div>
        <Show when={result()?.synthetic_option_prices}><div class="note">synthetic option prices (Black-Scholes on VIX / realized vol): no free historical chains</div></Show>
        <Show when={result()?.notes?.length}><div class="note">{result()!.notes.join(" · ")}</div></Show>

        <Show when={view() === "Summary" || view() === "Charts" || view() === "Trades"}>
          <Show when={!result()}><div class="empty">{busy() ? "running…" : "run a strategy to see results"}</div></Show>
        </Show>

        <Show when={view() === "Summary" && result()}>
          {(r) => (
            <>
              <h3>Equity vs buy & hold <span class="dim">{r().symbols.join(", ")}</span></h3>
              <div class="dim small bt-legend" data-testid="equity-legend">
                <span><span class="swatch" style={{ background: "var(--coral)" }} /> strategy</span>
                <span><span class="swatch" style={{ background: "var(--dim)" }} /> {r().benchmark_symbol} bought and held</span>
                <Show when={r().hold?.length}><span><span class="swatch" style={{ background: "var(--teal-hi)" }} /> {r().symbols.join(" + ")} bought and held{r().symbols.length > 1 ? " (equal weight)" : ""}</span></Show>
              </div>
              <LineChart series={series()} testid="equity-chart" yfmt={(v) => usd(v, 0)} />
              <div class="bt-cards">
                <div class="bt-stats">
                  <h3>Performance</h3>
                  <table class="grid" data-testid="metrics-table">
                    <thead><tr><th></th><th class="r">Strategy</th><th class="r">{r().benchmark_symbol}</th></tr></thead>
                    <tbody>
                      <For each={METRICS}>{([k, label, f, tip]) => {
                        const cell = (m: Metrics) => (m[k] == null ? "—" : k === "sharpe" && m.sharpe_se != null ? `${f(m.sharpe)} ± ${num(m.sharpe_se)}` : f(m[k] as number));
                        return <tr data-tip={tip}><td>{label}</td><td class="r">{cell(r().metrics)}</td><td class="r dim">{cell(r().benchmark_metrics)}</td></tr>;
                      }}</For>
                    </tbody>
                  </table>
                </div>
                <StatTable title={`Versus ${r().benchmark_symbol}`} rows={benchRows(r())} testid="bt-vs-benchmark" />
                <StatTable title="Trades" rows={tradeRows(r())} testid="bt-trade-stats" />
                <StatTable title="Daily returns" rows={distRows(r())} testid="bt-distribution" />
              </div>
              <h3>Worst drawdowns</h3>
              <table class="grid bt-dd" data-testid="drawdown-table">
                <thead><tr>
                  <th>#</th>
                  <th class="r" data-tip="Fall from the peak to the lowest point of the episode.">Depth</th>
                  <th data-tip="Last close at the old high, before the fall.">Peak</th>
                  <th data-tip="Date of the lowest point.">Trough</th>
                  <th data-tip="First close back at the old high. Blank while still under water.">Recovered</th>
                  <th class="r" data-tip="Calendar days from peak to trough.">To trough</th>
                  <th class="r" data-tip="Calendar days from peak to recovery, or to the last bar if not recovered.">Length</th>
                </tr></thead>
                <tbody>
                  <For each={r().analytics.drawdowns} fallback={<tr><td colSpan={7} class="empty">no drawdowns</td></tr>}>
                    {(d, i) => <tr><td>{i() + 1}</td><td class="r down">{pct(-d.depth)}</td><td>{dateStr(d.start_t)}</td><td>{dateStr(d.trough_t)}</td><td>{d.recovery_t == null ? "not yet" : dateStr(d.recovery_t)}</td><td class="r">{num(d.days_to_trough, 0)} d</td><td class="r">{num(d.length_days, 0)} d</td></tr>}
                  </For>
                </tbody>
              </table>
            </>
          )}
        </Show>

        <Show when={view() === "Charts" && result()}>
          {(r) => (
            <div class="bt-charts">
              <h3 data-tip="Strategy value against buying and holding the benchmark.">Equity vs buy & hold</h3>
              <LineChart series={series()} testid="equity-chart-big" yfmt={(v) => usd(v, 0)} />
              <h3 data-tip="How far below its previous peak the account is on each day. Deep, long valleys are what makes a strategy hard to hold.">Underwater</h3>
              <LineChart series={underwater().series} bands={underwater().bands} testid="underwater-chart" yfmt={(v) => pct(v, 0)} />
              <h3 data-tip="Sharpe ratio over the trailing 6 and 12 months. A strategy whose rolling Sharpe often drops below zero has long dry spells.">Rolling Sharpe <span class="dim"><span class="swatch" style={{ background: "var(--teal-hi)" }} /> 6 months <span class="swatch" style={{ background: "var(--gold)" }} /> 12 months</span></h3>
              <LineChart series={rolling()} testid="rolling-sharpe-chart" yfmt={(v) => num(v, 1)} />
              <h3 data-tip="Return of each calendar month in percent, with the calendar-year total at the right. Green up, red down; colour strength scales with size.">Monthly returns (%)</h3>
              <Heat testid="monthly-heat" cols={monthly().cols} rows={monthly().rows} extraLabel="Year" />
              <div class="dim small">{r().analytics.monthly.length} months</div>
            </div>
          )}
        </Show>

        <Show when={view() === "Trades" && result()}>
          {(r) => (
            <div class="bt-trades">
              <LineChart series={series()} testid="trades-chart" yfmt={(v) => usd(v, 0)} span={span()} />
              <div class="dim small">hover a trade to trace it on the equity curve, from entry (green) to exit (red)</div>
              <div class="scroll tall">
              <table class="grid" data-testid="trades-table">
                <thead><tr><th>Entry</th><th>Exit</th><th>Symbol</th><th>Type</th><th class="r" data-tip="Profit or loss over the capital the trade put at risk.">Return</th><th class="r">P/L</th></tr></thead>
                <tbody>
                  <For each={r().trades} fallback={<tr><td colSpan={6} class="empty">no trades</td></tr>}>
                    {(t) => <tr classList={{ hl: span()?.from === t.entry_t && span()?.label === t.symbol }}
                      onMouseEnter={() => setSpan({ from: t.entry_t, to: t.open ? r().t[r().t.length - 1] : t.exit_t, label: t.symbol })}
                      onMouseLeave={() => setSpan(null)}><td>{dateStr(t.entry_t)}</td><td>{t.open ? "open" : dateStr(t.exit_t)}</td><td>{t.symbol}</td><td>{t.label}</td><td class={`r ${pnlClass(t.ret)}`}>{pct(t.ret)}</td><td class={`r ${pnlClass(t.pnl)}`}>{usd(t.pnl)}</td></tr>}
                  </For>
                </tbody>
              </table>
              </div>
            </div>
          )}
        </Show>

        <Show when={view() === "Robustness"}><Robustness buildReq={buildReq} info={info} /></Show>
        <Show when={view() === "Compare"}><BacktestCompare /></Show>
      </section>
    </div>
  );
}
