// One-page report of a blend (`blend_report {id}`): the blend, its latest backtest vs the
// benchmark with the in-sample / out-of-sample split, the best walk-forward that picked it, the
// latest crash test (synthetic scenarios, not market data), the forward paper track and what each
// strategy added, with flags and a short verdict written by fixed rules in Rust (no model calls).
// Read-only. "Markdown" shows the same report as text (`blend_report_markdown`) to select and copy.
import { For, Show, createResource, createSignal } from "solid-js";
import { LineChart, type Mark, type Series } from "../components/SvgCharts";
import { call } from "../lib/backend";
import { num, pct, pnlClass } from "../lib/fmt";
import type { BlendReport as Report } from "../lib/bindings/BlendReport";
import type { BlendRun } from "../lib/bindings/BlendRun";
import type { Metrics } from "../lib/bindings/Metrics";
import type { ReportBacktest } from "../lib/bindings/ReportBacktest";
import type { ReportCurve } from "../lib/bindings/ReportCurve";
import "./blend-report.css";

const ROWS: [keyof Metrics, string, (v: number) => string][] = [
  ["total_return", "Total return", (v) => pct(v, 1)], ["cagr", "CAGR", (v) => pct(v, 1)], ["vol", "Volatility", (v) => pct(v, 1)],
  ["sharpe", "Sharpe", (v) => num(v)], ["max_drawdown", "Max drawdown", (v) => pct(v, 1)], ["calmar", "Calmar", (v) => num(v)],
];
const cell = (m: Metrics | null | undefined, k: keyof Metrics, f: (v: number) => string) => {
  const v = m?.[k];
  return v == null ? "—" : f(v as number);
};
const yfmt = (v: number) => `${num(v, 2)}x`;

function Curve(p: { c: ReportCurve; name: string; bench: string; testid: string }) {
  const series = (): Series[] => [
    { name: p.name, color: "var(--coral)", xs: p.c.t, ys: p.c.equity },
    ...(p.c.benchmark.length ? [{ name: `Buy & hold ${p.bench}`, color: "var(--dim)", xs: p.c.t, ys: p.c.benchmark, dash: "4 3" }] : []),
  ];
  const marks = (): Mark[] => (p.c.split_t != null ? [{ x: p.c.split_t, left: "in-sample", right: "out-of-sample" }] : []);
  return <Show when={p.c.t.length > 1}><div class="rp-chart"><LineChart series={series()} marks={marks()} testid={p.testid} yfmt={yfmt} /></div></Show>;
}

function MetricsTable(p: { cols: [string, Metrics | null | undefined][]; testid: string }) {
  return (
    <table class="grid bh-metrics rp-metrics" data-testid={p.testid}>
      <thead><tr><th /><For each={p.cols}>{([h]) => <th class="r">{h}</th>}</For></tr></thead>
      <tbody>
        <For each={ROWS}>{([k, label, f]) => <tr><td>{label}</td><For each={p.cols}>{([, m]) => <td class="r">{cell(m, k, f)}</td>}</For></tr>}</For>
      </tbody>
    </table>
  );
}

function Backtest(p: { b: ReportBacktest; name: string; walk?: boolean; strategies?: number }) {
  const bench = () => p.b.benchmark_symbol || "Benchmark";
  // The effective number of bets is kept on the run itself (allocating blends, newer runs).
  const [run] = createResource(() => (p.walk ? null : p.b.run_id), (id) => call<BlendRun>("blend_run", { id }).catch(() => null));
  const bets = () => run()?.effective_bets ?? null;
  return (
    <>
      <div class="dim small">
        {p.b.start_date} → {p.b.end_date} · {p.b.years.toFixed(1)} years · run {p.b.run_id}
        {p.b.synthetic_data ? " · made-up test data" : ""}{p.b.synthetic_option_prices ? " · model option prices" : ""}
      </div>
      <Curve c={p.b.curve} name={p.name} bench={bench()} testid={p.walk ? "report-wf-chart" : "report-equity"} />
      <MetricsTable
        testid={p.walk ? "report-wf-metrics" : "report-metrics"}
        cols={p.walk ? [["Walk-forward", p.b.metrics], [bench(), p.b.benchmark_metrics]] : [["Full", p.b.metrics], ["In-sample", p.b.is_metrics], ["Out-of-sample", p.b.oos_metrics], [bench(), p.b.benchmark_metrics]]}
      />
      <Show when={bets() != null}>
        <div class="small" data-testid="report-bets" data-tip="How many independent bets the blend really held: strategies that move together count as one. Equal to the number of strategies only when they are uncorrelated and carry equal risk (Meucci's entropy measure, averaged over the days invested)">
          Effective bets <b>{num(bets() ?? 0, 1)}</b>{p.strategies ? ` of ${p.strategies} strategies` : ""}
        </div>
      </Show>
      <Show when={!p.walk && p.b.oos_metrics}>
        <div class="dim small">Out-of-sample from {p.b.split_date || "—"}{p.b.split_run_id ? ` (split from run ${p.b.split_run_id})` : ""}.</div>
      </Show>
    </>
  );
}

export function BlendReport(props: { id: string; onClose: () => void }) {
  const [error, setError] = createSignal("");
  const [report] = createResource(() => props.id, (id) => call<Report>("blend_report", { id }).catch((e) => { setError(String(e)); return null; }));
  const [showMd, setShowMd] = createSignal(false);
  const [md] = createResource(() => (showMd() ? props.id : null), (id) => call<string>("blend_report_markdown", { id }).catch((e) => { setError(String(e)); return ""; }));
  const maxC = (r: Report) => Math.max(1e-9, ...r.contributions.map((s) => Math.abs(s.contribution)));

  return (
    <div class="bh-detail rp" data-testid="blend-report">
      <h3>
        Report <Show when={report()}>{(r) => <span class="dim small">· {r().blend_name} · {r().kind}{r().saved ? "" : " · not saved"}</span>}</Show>
        <div class="grow" />
        <button class="btn" data-testid="report-markdown" classList={{ sel: showMd() }} data-tip="Show the report as Markdown text to select and copy" onClick={() => setShowMd(!showMd())}>Markdown</button>
        <button class="btn" data-testid="report-close" onClick={props.onClose}>Close</button>
      </h3>
      <Show when={error()}><div class="err">{error()}</div></Show>
      <Show when={report.loading}><div class="dim small">Reading the history…</div></Show>
      <Show when={showMd()}>
        <textarea class="rp-md" data-testid="report-md" readOnly rows={16} value={md() ?? ""} onFocus={(e) => e.currentTarget.select()} />
      </Show>
      <Show when={report()}>
        {(r) => (
          <>
            <div class="rp-headline" data-testid="report-headline">{r().headline}</div>
            <ul class="rp-verdict" data-testid="report-verdict"><For each={r().verdict}>{(v) => <li>{v}</li>}</For></ul>
            <div class="rp-flags" data-testid="report-flags">
              <For each={r().flags} fallback={<span class="dim small">No flags.</span>}>
                {(f) => <span class={`rp-flag ${f.kind}`} data-testid={`report-flag-${f.kind}`} data-tip={f.detail}>{f.label}</span>}
              </For>
            </div>

            <section class="rp-sec" data-testid="report-blend">
              <h4>Blend</h4>
              <Show when={r().description}><div class="small">{r().description}</div></Show>
              <div class="dim small">
                {r().symbols.length ? `Symbols: ${r().symbols.join(", ")} · ` : ""}{r().backtests} backtest run{r().backtests === 1 ? "" : "s"} in the history
              </div>
              <Show when={r().sleeves.length}>
                <table class="grid rp-sleeves">
                  <thead><tr><th>Strategy</th><th class="r">Share as written</th></tr></thead>
                  <tbody><For each={r().sleeves}>{(s) => <tr><td>{s.label}</td><td class="r">{pct(s.weight, 0)}</td></tr>}</For></tbody>
                </table>
              </Show>
            </section>

            <section class="rp-sec" data-testid="report-backtest">
              <h4>Backtest</h4>
              <Show when={r().backtest} fallback={<div class="dim small">No backtest yet.</div>}>{(b) => <Backtest b={b()} name={r().blend_name} strategies={r().sleeves.length} />}</Show>
            </section>

            <section class="rp-sec" data-testid="report-walk-forward">
              <h4>Walk-forward</h4>
              <Show when={r().walk_forward} fallback={<div class="dim small">No walk-forward run picked this blend.</div>}>{(w) => <Backtest b={w()} name="Walk-forward" walk />}</Show>
            </section>

            <section class="rp-sec" data-testid="report-crash">
              <h4>Crash test</h4>
              <Show when={r().crash} fallback={<div class="dim small">No crash test yet.</div>}>
                {(c) => (
                  <>
                    <div class="note bh-test-note">{c().label}: generated prices with crashes of a known shape, {c().seeds} seed{c().seeds === 1 ? "" : "s"} per scenario. It shows whether the blend survives such a shape, not how it did in history.</div>
                    <Show when={!c().table_missing} fallback={<div class="dim small">Table not stored: worst scenario's median max drawdown {pct(c().worst_dd, 1)}.</div>}>
                      <table class="grid bh-metrics">
                        <thead><tr><th>Scenario</th><th class="r">Return</th><th class="r">Median max DD</th><th class="r">Blow-ups</th><th class="r">SPY return</th><th class="r">SPY max DD</th></tr></thead>
                        <tbody>
                          <For each={c().scenarios}>
                            {(s) => (
                              <tr classList={{ sel: s.id === c().worst_scenario }}>
                                <td data-tip={s.about}>{s.title}</td>
                                <td class={`r ${pnlClass(s.median_return)}`}>{s.seeds ? pct(s.median_return, 1) : "—"}</td>
                                <td class="r">{s.seeds ? pct(s.median_dd, 1) : "—"}</td>
                                <td class={`r ${s.blowups ? "down" : ""}`}>{s.blowups} of {s.seeds}</td>
                                <td class={`r dim ${pnlClass(s.spy_return)}`}>{pct(s.spy_return, 1)}</td>
                                <td class="r dim">{pct(s.spy_dd, 1)}</td>
                              </tr>
                            )}
                          </For>
                        </tbody>
                      </table>
                    </Show>
                  </>
                )}
              </Show>
            </section>

            <section class="rp-sec" data-testid="report-forward">
              <h4>Forward paper track</h4>
              <Show when={r().forward} fallback={<div class="dim small">No forward record yet.</div>}>
                {(f) => (
                  <Show when={f().days > 0} fallback={<div class="dim small">No forward record yet: tracking since {f().start_date}, waiting for the first close.</div>}>
                    <div class="bh-track-facts small">
                      <span>{f().days} close{f().days === 1 ? "" : "s"}</span>
                      <span>Return <b class={pnlClass(f().total_return)}>{pct(f().total_return, 2)}</b></span>
                      <span>SPY <b class={pnlClass(f().benchmark_return)}>{pct(f().benchmark_return, 2)}</b></span>
                      <span class="dim">{f().first_date} → {f().last_date}{f().open ? "" : ` · ended: ${f().end_reason}`}</span>
                    </div>
                    <Curve c={f().curve} name={r().blend_name} bench="SPY" testid="report-forward-chart" />
                    <Show when={f().enough} fallback={<div class="dim small">Metrics show after {f().min_days} closes.</div>}>
                      <MetricsTable testid="report-forward-metrics" cols={[["Forward", f().metrics], ["SPY", f().benchmark_metrics]]} />
                    </Show>
                  </Show>
                )}
              </Show>
            </section>

            <section class="rp-sec" data-testid="report-sleeves">
              <h4>What each part added</h4>
              <Show when={r().contributions.length} fallback={<div class="dim small">No contribution data.</div>}>
                <div class="bh-sleeves">
                  <For each={r().contributions}>
                    {(s) => (
                      <div class="bh-sleeve">
                        <span class="bh-slabel" data-tip={s.label}>{s.label}</span>
                        <span class="bh-bar"><i classList={{ up: s.contribution >= 0, down: s.contribution < 0 }} style={{ width: `${(Math.abs(s.contribution) / maxC(r())) * 100}%` }} /></span>
                        <span class={`r ${pnlClass(s.contribution)}`}>{pct(s.contribution, 1)}</span>
                        <span class="dim small">{s.weight > 0 ? `${pct(s.weight, 0)} avg share` : ""}{s.alone ? ` · alone ${pct(s.alone.cagr, 1)} CAGR, Sharpe ${num(s.alone.sharpe)}` : ""}</span>
                      </div>
                    )}
                  </For>
                </div>
                <div class="dim small">Profit each part added, as a share of starting capital (run {r().contributions_from}).</div>
              </Show>
            </section>
          </>
        )}
      </Show>
    </div>
  );
}
