// Blend history: every backtest of every blend, wherever it ran (the Blend tab, the blend search,
// research rounds, the strategy lab), kept by the app under <home>/blends/history. Lists each
// blend with its latest and best run, then a blend's runs, then one run: equity vs benchmark
// (log scale optional) with the in-sample / out-of-sample split, drawdown, metrics, what each
// strategy added and notes. Up to 4 runs can be overlaid in Compare.
import { For, Show, createMemo, createResource, createSignal, onMount } from "solid-js";
import { ask } from "../components/Confirm";
import { LineChart, type Mark, type Series } from "../components/SvgCharts";
import { call } from "../lib/backend";
import { dateStr, num, pct, pnlClass } from "../lib/fmt";
import { loadBlends } from "../lib/store";
import type { BlendHistory as History } from "../lib/bindings/BlendHistory";
import type { BlendRun } from "../lib/bindings/BlendRun";
import type { BlendRuns } from "../lib/bindings/BlendRuns";
import type { LabImport } from "../lib/bindings/LabImport";
import type { Metrics } from "../lib/bindings/Metrics";
import type { RunSource } from "../lib/bindings/RunSource";
import type { RunSummary } from "../lib/bindings/RunSummary";

const SOURCE: Record<RunSource, [string, string]> = {
  app: ["app", "Backtest from the Blend tab"],
  search: ["search", "A candidate of the blend search"],
  research: ["research", "A research round's test"],
  lab_daily: ["lab daily", "Strategy lab, daily bars"],
  lab_folds: ["lab folds", "Strategy lab, yearly walk-forward folds"],
};
const COLORS = ["var(--coral)", "var(--teal-hi)", "var(--gold)", "var(--link)"];
const ROWS: [keyof Metrics, string, (v: number) => string][] = [
  ["total_return", "Total return", (v) => pct(v, 1)], ["cagr", "CAGR", (v) => pct(v, 1)], ["vol", "Volatility", (v) => pct(v, 1)],
  ["sharpe", "Sharpe", (v) => num(v)], ["sortino", "Sortino", (v) => num(v)], ["max_drawdown", "Max drawdown", (v) => pct(v, 1)],
  ["calmar", "Calmar", (v) => num(v)], ["win_rate", "Win rate", (v) => pct(v, 0)], ["profit_factor", "Profit factor", (v) => num(v)],
  ["exposure", "Exposure", (v) => pct(v, 0)], ["trades", "Trades", (v) => num(v, 0)],
];
const cell = (m: Metrics | null | undefined, k: keyof Metrics, f: (v: number) => string) => {
  const v = m?.[k];
  return v == null ? "—" : f(v as number);
};
const when = (at: number) => new Date(at * 1000).toISOString().slice(0, 16).replace("T", " ");
const span = (r: RunSummary) => (r.start_t != null && r.end_t != null ? `${dateStr(r.start_t)} → ${dateStr(r.end_t)}` : "—");

/** Source, bars and test-data badges of a run. */
function Badges(p: { r: RunSummary | BlendRun }) {
  return (
    <span class="bh-badges">
      <span class={`badge bh-src ${p.r.source}`} data-tip={SOURCE[p.r.source]?.[1]}>{SOURCE[p.r.source]?.[0] ?? p.r.source}</span>
      <span class="badge" data-tip={p.r.bars === "yearly" ? "One point per year (walk-forward folds)" : "Daily bars"}>{p.r.bars || "daily"}</span>
      <Show when={p.r.synthetic_data}><span class="badge bh-test" data-tip="Ran on made-up test data, not real prices: left out of the best run">test data</span></Show>
      <Show when={p.r.synthetic_option_prices}><span class="badge" data-tip="Option legs priced with Black-Scholes (no historical chains)">model options</span></Show>
    </span>
  );
}

/** Drawdown from the running peak (negative fractions). */
const drawdown = (eq: number[]) => {
  let peak = -Infinity;
  return eq.map((v) => { peak = Math.max(peak, v); return peak > 0 ? v / peak - 1 : 0; });
};

export function BlendHistory(props: { focus: string | null; onOpenBlend: (id: string) => void; onBack: () => void }) {
  const [hist, setHist] = createSignal<History | null>(null);
  const [error, setError] = createSignal("");
  const [sel, setSel] = createSignal<string | null>(props.focus);
  const [runId, setRunId] = createSignal<string | null>(null);
  const [compare, setCompare] = createSignal<string[]>([]);
  const [log, setLog] = createSignal(false);
  const [importing, setImporting] = createSignal(false);
  const [imported, setImported] = createSignal<LabImport | null>(null);
  const cache = new Map<string, BlendRun>();
  const fetchRun = async (id: string) => {
    const hit = cache.get(id);
    if (hit) return hit;
    const r = await call<BlendRun>("blend_run", { id });
    cache.set(id, r);
    return r;
  };

  const load = async () => {
    try { setHist(await call<History>("blend_history")); setError(""); } catch (e) { setError(String(e)); }
  };
  onMount(() => void load());

  const blendRow = () => hist()?.blends.find((b) => b.blend_id === sel()) ?? null;
  const runs = createMemo(() => (hist()?.runs ?? []).filter((r) => r.blend_id === sel()));
  const [run] = createResource(runId, (id) => fetchRun(id).catch((e) => { setError(String(e)); return null; }));
  const [compared] = createResource(compare, (ids) => Promise.all(ids.map((id) => fetchRun(id).catch(() => null))).then((v) => v.filter((x): x is BlendRun => !!x)));

  const pick = (id: string) => { setSel(id); setRunId(null); };
  const toggleCompare = (id: string) => setCompare((c) => (c.includes(id) ? c.filter((x) => x !== id) : c.length >= 4 ? c : [...c, id]));
  const y = (v: number) => (log() ? Math.log10(Math.max(v, 1e-6)) : v);
  const yfmt = (v: number) => `${num(log() ? 10 ** v : v, 2)}x`;

  const removeRun = async (id: string) => {
    if (!(await ask("Delete this run?", "The run and its curves are removed from the history for good."))) return;
    try {
      await call("delete_blend_run", { id });
      cache.delete(id);
      setCompare((c) => c.filter((x) => x !== id));
      if (runId() === id) setRunId(null);
      await load();
    } catch (e) { setError(String(e)); }
  };
  const removeHistory = async (b: BlendRuns) => {
    if (!(await ask(`Delete the history of ${b.blend_name}?`, `All ${b.runs} runs are removed for good.${b.saved ? " The blend itself stays." : ""}`))) return;
    try {
      await call("delete_blend_history", { blend_id: b.blend_id });
      setRunId(null); setCompare([]); cache.clear();
      await load();
    } catch (e) { setError(String(e)); }
  };
  const importLab = async () => {
    setImporting(true); setError("");
    try {
      setImported(await call<LabImport>("import_lab_blends"));
      await loadBlends();
      await load();
    } catch (e) { setError(String(e)); setImported(null); }
    setImporting(false);
  };

  const runSeries = (r: BlendRun): Series[] => [
    { name: r.blend_name, color: "var(--coral)", xs: r.t, ys: r.equity.map(y) },
    ...(r.benchmark.length ? [{ name: `Buy & hold ${r.benchmark_symbol || "benchmark"}`, color: "var(--dim)", xs: r.t, ys: r.benchmark.map(y), dash: "4 3" }] : []),
  ];
  const splitMarks = (r: BlendRun): Mark[] => (r.split_t != null ? [{ x: r.split_t, left: "in-sample", right: "out-of-sample" }] : []);
  const ddSeries = (r: BlendRun): Series[] => [
    { name: "Drawdown", color: "var(--red)", xs: r.t, ys: drawdown(r.equity) },
    ...(r.benchmark.length ? [{ name: r.benchmark_symbol || "benchmark", color: "var(--dim)", xs: r.t, ys: drawdown(r.benchmark), dash: "4 3" }] : []),
  ];
  const compareSeries = (): Series[] =>
    (compared() ?? []).map((r, k) => ({ name: `${r.blend_name} · ${when(r.at)}`, color: COLORS[k % COLORS.length], xs: r.t, ys: r.equity.map(y) }));

  return (
    <section class="pane bl-hist" data-testid="blend-history">
      <h3>
        Backtest history
        <div class="grow" />
        <button class="btn" data-testid="history-import" disabled={importing()} data-tip="Copy the strategy lab's ready-made blends (docs/lab/zoo) and their runs in; your blends are never overwritten" onClick={() => void importLab()}>{importing() ? "Loading…" : "Load lab blends"}</button>
        <button class="btn" data-testid="history-back" onClick={props.onBack}>Back to the tree</button>
      </h3>
      <Show when={error()}><div class="err" data-testid="history-error">{error()}</div></Show>
      <Show when={imported()}>
        {(i) => (
          <div class="note" data-testid="history-imported">
            Lab blends from {i().dir}: {i().added.length} added{i().added.some((a) => a.id !== a.from_id) ? " (ids taken by your blends got a -lab suffix)" : ""}, {i().unchanged.length} already here
            {i().replaced.length ? `, ${i().replaced.length} replaced` : ""}, {i().runs} runs.
            <Show when={i().skipped.length}><div class="down">Skipped (invalid): {i().skipped.join("; ")}</div></Show>
            <Show when={i().runs_skipped.length}><div class="dim">Runs skipped: {i().runs_skipped.slice(0, 8).join("; ")}{i().runs_skipped.length > 8 ? ` +${i().runs_skipped.length - 8}` : ""}</div></Show>
          </div>
        )}
      </Show>

      <table class="grid bh-blends" data-testid="history-blends">
        <thead><tr><th>Blend</th><th class="r">Runs</th><th>Latest</th><th class="r">CAGR</th><th class="r">Sharpe</th><th class="r">Max DD</th><th>Best run</th><th class="r">CAGR</th><th class="r">Sharpe</th><th class="r">Max DD</th></tr></thead>
        <tbody>
          <For each={hist()?.blends ?? []} fallback={<tr><td colspan={10} class="dim">no blends yet</td></tr>}>
            {(b) => (
              <tr classList={{ sel: b.blend_id === sel(), dim: !b.runs }} data-testid={`history-blend-${b.blend_id}`} onClick={() => pick(b.blend_id)}>
                <td class="bh-name">
                  {b.blend_name}
                  <Show when={!b.saved}><span class="badge" data-tip={b.blend_id.startsWith("search-") ? "A blend search candidate that was not saved" : b.blend_id.startsWith("unsaved-") ? "An unsaved draft" : "This blend was deleted; its history is kept"}>{b.blend_id.startsWith("search-") ? "candidate" : b.blend_id.startsWith("unsaved-") ? "draft" : "deleted"}</span></Show>
                </td>
                <td class="r">{b.runs}</td>
                <Show when={b.latest} fallback={<><td class="dim">—</td><td /><td /><td /></>}>
                  {(l) => <><td><span class="dim small">{when(l().at)}</span> <Badges r={l()} /></td><td class={`r ${pnlClass(l().metrics.cagr)}`}>{pct(l().metrics.cagr, 1)}</td><td class="r">{num(l().metrics.sharpe)}</td><td class="r">{pct(l().metrics.max_drawdown, 1)}</td></>}
                </Show>
                <Show when={b.best} fallback={<><td /><td /><td /><td /></>}>
                  {(x) => <><td><span class="dim small">{when(x().at)}</span> <Badges r={x()} /></td><td class={`r ${pnlClass(x().metrics.cagr)}`}>{pct(x().metrics.cagr, 1)}</td><td class="r">{num(x().metrics.sharpe)}</td><td class="r">{pct(x().metrics.max_drawdown, 1)}</td></>}
                </Show>
              </tr>
            )}
          </For>
        </tbody>
      </table>

      <Show when={blendRow()}>
        {(b) => (
          <div class="bh-runs" data-testid="history-runs">
            <h3>
              {b().blend_name} <span class="dim small">· {b().runs} run{b().runs === 1 ? "" : "s"}</span>
              <div class="grow" />
              <Show when={b().saved}><button class="btn" onClick={() => props.onOpenBlend(b().blend_id)}>Open blend</button></Show>
              <Show when={b().runs}><button class="btn" data-testid="history-delete-all" onClick={() => void removeHistory(b())}>Delete history</button></Show>
            </h3>
            <Show when={runs().length} fallback={<div class="dim small">no runs yet: backtest it in the tree view, or run a search</div>}>
              <table class="grid bh-runtable">
                <thead><tr><th class="c" data-tip="Overlay up to 4 runs">Cmp</th><th>When</th><th>Source</th><th>Window</th><th class="r">CAGR</th><th class="r">Sharpe</th><th class="r">Max DD</th><th class="r">OOS Sharpe</th><th class="r">OOS CAGR</th><th /></tr></thead>
                <tbody>
                  <For each={runs()}>
                    {(r) => (
                      <tr classList={{ sel: r.id === runId() }} data-testid={`history-run-${r.id}`} onClick={() => setRunId(r.id)}>
                        <td class="c" onClick={(e) => e.stopPropagation()}>
                          <input type="checkbox" checked={compare().includes(r.id)} disabled={!compare().includes(r.id) && compare().length >= 4} data-testid={`history-cmp-${r.id}`} onChange={() => toggleCompare(r.id)} />
                        </td>
                        <td>{when(r.at)}</td>
                        <td><Badges r={r} /></td>
                        <td class="dim small">{span(r)}</td>
                        <td class={`r ${pnlClass(r.metrics.cagr)}`}>{pct(r.metrics.cagr, 1)}</td>
                        <td class="r">{num(r.metrics.sharpe)}</td>
                        <td class="r">{pct(r.metrics.max_drawdown, 1)}</td>
                        <td class={`r ${r.oos_metrics ? pnlClass(r.oos_metrics.sharpe) : ""}`}>{r.oos_metrics ? num(r.oos_metrics.sharpe) : "—"}</td>
                        <td class="r">{r.oos_metrics ? pct(r.oos_metrics.cagr, 1) : "—"}</td>
                        <td onClick={(e) => e.stopPropagation()}><button class="icon-btn" data-tip="Delete this run" onClick={() => void removeRun(r.id)}>✕</button></td>
                      </tr>
                    )}
                  </For>
                </tbody>
              </table>
            </Show>
          </div>
        )}
      </Show>

      <div class="bh-tools">
        <label class="bh-check"><input type="checkbox" checked={log()} data-testid="history-log" onChange={(e) => setLog(e.currentTarget.checked)} /> log scale</label>
        <Show when={compare().length}>
          <span class="dim small">{compare().length} of 4 runs picked for Compare</span>
          <button class="btn" onClick={() => setCompare([])}>Clear compare</button>
        </Show>
      </div>

      <Show when={compare().length >= 2 && (compared()?.length ?? 0) > 0}>
        <div class="bh-detail" data-testid="history-compare">
          <h3>Compare</h3>
          <LineChart series={compareSeries()} testid="history-compare-chart" yfmt={yfmt} />
          <table class="grid bh-metrics">
            <thead><tr><th /><For each={compared() ?? []}>{(r, k) => <th class="r"><i class="bh-key" style={{ background: COLORS[k() % COLORS.length] }} />{r.blend_name}<div class="dim small">{when(r.at)}</div></th>}</For></tr></thead>
            <tbody>
              <For each={ROWS}>{([k, label, f]) => <tr><td>{label}</td><For each={compared() ?? []}>{(r) => <td class="r">{cell(r.metrics, k, f)}</td>}</For></tr>}</For>
              <tr><td>OOS Sharpe</td><For each={compared() ?? []}>{(r) => <td class="r">{cell(r.oos_metrics, "sharpe", (v) => num(v))}</td>}</For></tr>
              <tr><td>Source</td><For each={compared() ?? []}>{(r) => <td class="r"><Badges r={r} /></td>}</For></tr>
            </tbody>
          </table>
          <div class="dim small">Each curve starts at 1; runs over different windows are drawn on their own dates.</div>
        </div>
      </Show>

      <Show when={runId() ? run() : null}>
        {(r) => {
          const maxC = () => Math.max(1e-9, ...r().sleeves.map((s) => Math.abs(s.contribution)));
          return (
            <div class="bh-detail" data-testid="history-run">
              <h3>
                {r().blend_name} <span class="dim small">· {when(r().at)}</span> <Badges r={r()} />
                <div class="grow" />
                <button class="btn" onClick={() => toggleCompare(r().id)} disabled={!compare().includes(r().id) && compare().length >= 4}>{compare().includes(r().id) ? "Remove from compare" : "Add to compare"}</button>
              </h3>
              <Show when={r().synthetic_data}><div class="note bh-test-note">Test data: this run used made-up prices, not market history. It shows the pipeline works, not how the blend would have done.</div></Show>
              <Show when={r().t.length} fallback={<div class="dim small">this run kept no curve</div>}>
                <LineChart series={runSeries(r())} marks={splitMarks(r())} testid="history-equity" yfmt={yfmt} />
                <div class="dim small">Growth of 1 vs buy-and-hold {r().benchmark_symbol}{r().split_t != null ? ` · out-of-sample from ${dateStr(r().split_t!)}` : ""}{log() ? " · log scale" : ""}</div>
                <LineChart series={ddSeries(r())} testid="history-drawdown" yfmt={(v) => pct(v, 0)} />
              </Show>
              <table class="grid bh-metrics" data-testid="history-metrics">
                <thead><tr><th /><th class="r">Full</th><th class="r">In-sample</th><th class="r">Out-of-sample</th><th class="r">{r().benchmark_symbol || "Benchmark"}</th></tr></thead>
                <tbody>
                  <For each={ROWS}>{([k, label, f]) => (
                    <tr><td>{label}</td><td class="r">{cell(r().metrics, k, f)}</td><td class="r">{cell(r().is_metrics, k, f)}</td><td class="r">{cell(r().oos_metrics, k, f)}</td><td class="r dim">{cell(r().benchmark_metrics, k, f)}</td></tr>
                  )}</For>
                </tbody>
              </table>
              <Show when={r().sleeves.length}>
                <h3>What each strategy added</h3>
                <div class="bh-sleeves" data-testid="history-sleeves">
                  <For each={r().sleeves}>
                    {(s) => (
                      <div class="bh-sleeve">
                        <span class="bh-slabel" data-tip={s.label}>{s.label}</span>
                        <span class="bh-bar"><i classList={{ up: s.contribution >= 0, down: s.contribution < 0 }} style={{ width: `${(Math.abs(s.contribution) / maxC()) * 100}%` }} /></span>
                        <span class={`r ${pnlClass(s.contribution)}`}>{pct(s.contribution, 1)}</span>
                        <span class="dim small">{s.weight > 0 ? `${pct(s.weight, 0)} avg share` : ""}{s.alone ? ` · alone ${pct(s.alone.cagr, 1)} CAGR, Sharpe ${num(s.alone.sharpe)}` : ""}</span>
                      </div>
                    )}
                  </For>
                </div>
                <div class="dim small">Profit each strategy added, as a share of starting capital.</div>
              </Show>
              <Show when={r().notes.length}><div class="note">{r().notes.join(" · ")}</div></Show>
              <div class="bh-actions">
                <button class="btn" onClick={() => void removeRun(r().id)}>Delete run</button>
              </div>
            </div>
          );
        }}
      </Show>
    </section>
  );
}
