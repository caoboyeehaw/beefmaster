// Blend history: every backtest of every blend, wherever it ran (the Blend tab, the blend search,
// research rounds, the strategy lab), kept by the app under <home>/blends/history. Lists each
// blend with its latest run and its top-Sharpe run (the best of all its runs, so it flatters),
// then a blend's runs, then one run: equity vs benchmark (log scale optional) with the
// in-sample / out-of-sample split, drawdown, metrics, what each strategy added and notes. Up to
// 4 runs can be overlaid in Compare. Each saved blend's forward paper track (an append-only
// ledger booked close by close since it was saved, never a backtest) is shown first with its
// curve vs SPY over the same days, and can be turned off per blend. An unsaved blend (search
// candidate, draft, deleted) opens or saves from its newest run's JSON.
// Crash test runs a saved blend through bm-lab's synthetic stress scenarios (generated prices,
// not market data) and keeps a per-scenario table as a `stress` run. Report opens a one-page
// summary of every piece of evidence about the blend (BlendReport.tsx).
import { For, Show, createMemo, createResource, createSignal, onMount } from "solid-js";
import { ask } from "../components/Confirm";
import { LineChart, type Mark, type Series } from "../components/SvgCharts";
import { BlendReport } from "./BlendReport";
import { call } from "../lib/backend";
import { dateStr, num, pct, pnlClass } from "../lib/fmt";
import { loadBlends } from "../lib/store";
import type { Blend } from "../lib/bindings/Blend";
import type { BlendHistory as History } from "../lib/bindings/BlendHistory";
import type { BlendRun } from "../lib/bindings/BlendRun";
import type { BlendRuns } from "../lib/bindings/BlendRuns";
import type { BlendStressReport } from "../lib/bindings/BlendStressReport";
import type { LabImport } from "../lib/bindings/LabImport";
import type { Metrics } from "../lib/bindings/Metrics";
import type { RunSource } from "../lib/bindings/RunSource";
import type { RunSummary } from "../lib/bindings/RunSummary";
import type { TrackLedger } from "../lib/bindings/TrackLedger";
import type { TrackSummary } from "../lib/bindings/TrackSummary";

const SOURCE: Record<RunSource, [string, string]> = {
  app: ["app", "Backtest from the Blend tab"],
  search: ["search", "A candidate of the blend search"],
  research: ["research", "A research round's test"],
  lab_daily: ["lab daily", "Strategy lab, daily bars"],
  lab_folds: ["lab folds", "Strategy lab, yearly walk-forward folds"],
  paper: ["forward", "Forward paper track: each close decided from data up to it and booked at the next close, since the blend was saved. Not a backtest."],
  stress: ["crash test", "Crash test on synthetic scenarios (generated prices, not market data): metrics are the worst scenario's median return and drawdown"],
};
/** Closes a forward track needs before its metrics mean anything (the backend's MIN_DAYS). */
const MIN_DAYS = 20;
const isPaper = (r: { source: RunSource }) => r.source === "paper";
const isStress = (r: { source: RunSource }) => r.source === "stress";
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
      <Show when={p.r.synthetic_data && !isStress(p.r)}><span class="badge bh-test" data-tip="Ran on made-up test data, not real prices: left out of the top Sharpe">test data</span></Show>
      <Show when={p.r.synthetic_option_prices}><span class="badge" data-tip="Option legs priced with Black-Scholes (no historical chains)">model options</span></Show>
    </span>
  );
}

/** A crash test's per-scenario table. Synthetic scenarios, not market data. */
function StressTable(p: { r: BlendStressReport }) {
  return (
    <div class="bh-stress" data-testid="history-stress">
      <div class="note bh-test-note" data-testid="history-stress-label">{p.r.label || "Synthetic scenarios, not market data"}: generated prices with crashes of a known shape, {p.r.seeds} seed{p.r.seeds === 1 ? "" : "s"} per scenario. It shows whether the blend survives such a shape, not how it did in history.</div>
      <table class="grid bh-metrics">
        <thead><tr><th>Scenario</th><th class="r" data-tip="Median over the seeds, first trading bar to last">Return</th><th class="r">Median max DD</th><th class="r" data-tip="Deepest max drawdown of any seed">Worst seed DD</th><th class="r" data-tip={`Seeds with a drawdown of ${pct(p.r.blowup_dd, 0)} or more`}>Blow-ups</th><th class="r">SPY return</th><th class="r">SPY max DD</th></tr></thead>
        <tbody>
          <For each={p.r.scenarios}>
            {(s) => (
              <tr classList={{ sel: s.id === p.r.worst_scenario }} data-testid={`history-stress-${s.id}`}>
                <td data-tip={s.about}>{s.title}<Show when={s.errors.length}><span class="dim small" data-tip={s.errors.join("; ")}> · {s.errors.length} error{s.errors.length === 1 ? "" : "s"}</span></Show></td>
                <td class={`r ${pnlClass(s.median_return)}`}>{s.seeds ? pct(s.median_return, 1) : "—"}</td>
                <td class="r">{s.seeds ? pct(s.median_dd, 1) : "—"}</td>
                <td class="r">{s.seeds ? pct(s.worst_dd, 1) : "—"}</td>
                <td class={`r ${s.blowups ? "down" : ""}`}>{s.blowups} of {s.seeds}</td>
                <td class={`r dim ${pnlClass(s.spy_return)}`}>{pct(s.spy_return, 1)}</td>
                <td class="r dim">{pct(s.spy_dd, 1)}</td>
              </tr>
            )}
          </For>
        </tbody>
      </table>
      <div class="dim small">Worst scenario (highlighted): {p.r.scenarios.find((s) => s.id === p.r.worst_scenario)?.title ?? "—"}, median max drawdown {pct(p.r.worst_dd, 1)} · {p.r.blowups} blow-up{p.r.blowups === 1 ? "" : "s"} in all.</div>
    </div>
  );
}

/** Drawdown from the running peak (negative fractions). */
const drawdown = (eq: number[]) => {
  let peak = -Infinity;
  return eq.map((v) => { peak = Math.max(peak, v); return peak > 0 ? v / peak - 1 : 0; });
};

export function BlendHistory(props: {
  focus: string | null; onOpenBlend: (id: string) => void; onBack: () => void;
  /** An unsaved blend (candidate, draft, deleted) as it ran: open it in the editor, or save it. */
  onOpenDraft: (b: Blend) => void; onSaveDraft: (b: Blend) => Promise<void>;
}) {
  const [hist, setHist] = createSignal<History | null>(null);
  const [error, setError] = createSignal("");
  const [sel, setSel] = createSignal<string | null>(props.focus);
  const [runId, setRunId] = createSignal<string | null>(null);
  const [compare, setCompare] = createSignal<string[]>([]);
  const [log, setLog] = createSignal(false);
  const [importing, setImporting] = createSignal(false);
  const [imported, setImported] = createSignal<LabImport | null>(null);
  const [tracks, setTracks] = createSignal<TrackSummary[]>([]);
  const [stressing, setStressing] = createSignal(false);
  const [stressed, setStressed] = createSignal<BlendStressReport | null>(null);
  const [report, setReport] = createSignal<string | null>(null);
  const cache = new Map<string, BlendRun>();
  const fetchRun = async (id: string) => {
    const hit = cache.get(id);
    if (hit) return hit;
    const r = await call<BlendRun>("blend_run", { id });
    cache.set(id, r);
    return r;
  };

  const load = async () => {
    try {
      const [h, t] = await Promise.all([call<History>("blend_history"), call<TrackSummary[]>("blend_tracks")]);
      setHist(h); setTracks(t); setError("");
      // A track's curve grows every close: drop cached paper runs so they are read again.
      for (const id of [...cache.keys()]) if (id.startsWith("paper:")) cache.delete(id);
    } catch (e) { setError(String(e)); }
  };
  onMount(() => void load());

  const blendRow = () => hist()?.blends.find((b) => b.blend_id === sel()) ?? null;
  /** The blend's current track: the open one, else its newest. */
  const trackOf = (id: string) => tracks().filter((t) => t.blend_id === id).sort((a, b) => Number(b.open) - Number(a.open) || b.started_at - a.started_at)[0] ?? null;
  const trackByRun = (id: string) => tracks().find((t) => t.run_id === id) ?? null;
  /** Too few closes for a paper run's metrics to mean anything. */
  const young = (r: { id: string; source: RunSource }) => isPaper(r) && (trackByRun(r.id)?.days ?? 0) < MIN_DAYS;
  const liveTrack = createMemo(() => (sel() ? trackOf(sel()!) : null));
  const [liveRun] = createResource(() => { const t = liveTrack(); return t && t.days > 0 ? `${t.run_id}#${t.days}` : null; }, (key) => fetchRun(key.split("#")[0]).catch(() => null));
  const [toggling, setToggling] = createSignal(false);
  const setTracking = async (blend_id: string, on: boolean) => {
    setToggling(true);
    try { await call<TrackLedger>("set_blend_track", { blend_id, on }); await load(); } catch (e) { setError(String(e)); }
    setToggling(false);
  };
  const runs = createMemo(() => (hist()?.runs ?? []).filter((r) => r.blend_id === sel()));
  const [run] = createResource(runId, (id) => fetchRun(id).catch((e) => { setError(String(e)); return null; }));
  const [runStress] = createResource(() => { const r = run(); return r && isStress(r) ? r.id : null; }, (run_id) => call<BlendStressReport>("blend_stress_report", { run_id }).catch(() => null));
  const [compared] = createResource(compare, (ids) => Promise.all(ids.map((id) => fetchRun(id).catch(() => null))).then((v) => v.filter((x): x is BlendRun => !!x)));

  const pick = (id: string) => { setSel(id); setRunId(null); setStressed(null); setReport(null); };
  const crashTest = async (blend_id: string) => {
    setStressing(true); setError(""); setStressed(null);
    try {
      const r = await call<BlendStressReport>("blend_stress", { id: blend_id });
      setStressed(r);
      await load();
    } catch (e) { setError(String(e)); }
    setStressing(false);
  };
  /** The blend as its newest backtest ran it (each run keeps its JSON). */
  const draftOf = async (blend_id: string): Promise<Blend> => {
    const list = (hist()?.runs ?? []).filter((r) => r.blend_id === blend_id && !isPaper(r)).sort((a, b) => b.at - a.at);
    for (const r of list) {
      const full = await fetchRun(r.id);
      if (full.blend_json.trim()) return { ...(JSON.parse(full.blend_json) as Blend), id: "" };
    }
    throw new Error("no run of this blend kept its tree");
  };
  const [drafting, setDrafting] = createSignal(false);
  const openDraft = async (blend_id: string) => {
    setError("");
    try { props.onOpenDraft(await draftOf(blend_id)); } catch (e) { setError(String(e)); }
  };
  const saveDraft = async (blend_id: string) => {
    setDrafting(true); setError("");
    try { await props.onSaveDraft(await draftOf(blend_id)); } catch (e) { setError(String(e)); }
    setDrafting(false);
  };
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
    const n = (hist()?.runs ?? []).filter((r) => r.blend_id === b.blend_id && !isPaper(r)).length;
    if (!(await ask(`Delete the history of ${b.blend_name}?`, `All ${n} backtest runs are removed for good. The forward paper track is append-only and stays.${b.saved ? " The blend itself stays." : ""}`))) return;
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
        <thead><tr><th>Blend</th><th class="r" data-tip="Backtest runs kept (the forward track is listed apart)">Runs</th><th data-tip="Forward paper track since the blend was saved: closes booked, return vs SPY over the same days">Forward</th><th>Latest</th><th class="r">CAGR</th><th class="r">Sharpe</th><th class="r">Max DD</th><th data-tip="The run with the highest full-period Sharpe, over any window and source. The best of many runs flatters a blend: read it with the latest run and the OOS Sharpe">Top Sharpe of all runs</th><th class="r">CAGR</th><th class="r">Sharpe</th><th class="r">Max DD</th></tr></thead>
        <tbody>
          <For each={hist()?.blends ?? []} fallback={<tr><td colspan={11} class="dim">no blends yet</td></tr>}>
            {(b) => (
              <tr classList={{ sel: b.blend_id === sel(), dim: !b.runs && !trackOf(b.blend_id) }} data-testid={`history-blend-${b.blend_id}`} onClick={() => pick(b.blend_id)}>
                <td class="bh-name">
                  {b.blend_name}
                  <Show when={!b.saved}><span class="badge" data-tip={b.blend_id.startsWith("search-") ? "A blend search candidate that was not saved" : b.blend_id.startsWith("unsaved-") ? "An unsaved draft" : "This blend was deleted; its history is kept"}>{b.blend_id.startsWith("search-") ? "candidate" : b.blend_id.startsWith("unsaved-") ? "draft" : "deleted"}</span></Show>
                </td>
                <td class="r">{b.runs}</td>
                <td data-testid={`history-forward-${b.blend_id}`}>
                  <Show when={trackOf(b.blend_id)} fallback={<span class="dim small">{b.saved ? "—" : ""}</span>}>
                    {(t) => (
                      <span class="bh-fwd">
                        <span class={`badge bh-src paper${t().open ? "" : " ended"}`} data-tip={t().open ? SOURCE.paper[1] : `Ended: ${t().end_reason}`}>{t().open ? "forward" : "ended"}</span>
                        <span class="small">{t().days}d</span>
                        <Show when={t().days > 1}><span class={`small ${pnlClass(t().total_return)}`}>{pct(t().total_return, 1)}</span><span class="dim small">SPY {pct(t().benchmark_return, 1)}</span></Show>
                      </span>
                    )}
                  </Show>
                </td>
                <Show when={b.latest} fallback={<><td class="dim">—</td><td /><td /><td /></>}>
                  {(l) => <><td><span class="dim small">{when(l().at)}</span> <Badges r={l()} /></td><td class={`r ${pnlClass(l().metrics.cagr)}`}>{pct(l().metrics.cagr, 1)}</td><td class="r">{num(l().metrics.sharpe)}</td><td class="r">{pct(l().metrics.max_drawdown, 1)}</td></>}
                </Show>
                <Show when={b.best} fallback={<><td /><td /><td /><td /></>}>
                  {(x) => <><td><span class="dim small">{when(x().at)} · best of {b.runs}</span> <Badges r={x()} /></td><td class={`r ${pnlClass(x().metrics.cagr)}`}>{pct(x().metrics.cagr, 1)}</td><td class="r">{num(x().metrics.sharpe)}</td><td class="r">{pct(x().metrics.max_drawdown, 1)}</td></>}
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
              {b().blend_name} <span class="dim small">· {b().runs} backtest run{b().runs === 1 ? "" : "s"}</span>
              <div class="grow" />
              <button class="btn" data-testid="history-report" classList={{ sel: report() === b().blend_id }} data-tip="One page with all of this blend's evidence: latest backtest vs the benchmark, walk-forward, crash test, forward track, flags and a verdict" onClick={() => setReport(report() === b().blend_id ? null : b().blend_id)}>Report</button>
              <Show when={b().saved}>
                <button class="btn" data-testid="history-crash-test" disabled={stressing()} data-tip="Run this blend through six synthetic stress scenarios (generated prices, not market data), 5 seeds each, and keep the table in its history" onClick={() => void crashTest(b().blend_id)}>{stressing() ? "Crash testing…" : "Crash test"}</button>
                <button class="btn" onClick={() => props.onOpenBlend(b().blend_id)}>Open blend</button>
              </Show>
              <Show when={!b().saved && b().runs}>
                <button class="btn" data-testid="history-open-draft" data-tip="Open it in the editor as an unsaved draft, as its newest run had it" onClick={() => void openDraft(b().blend_id)}>Open</button>
                <button class="btn primary" data-testid="history-save-draft" disabled={drafting()} data-tip="Save it as a blend, as its newest run had it: its runs follow it and its forward track starts" onClick={() => void saveDraft(b().blend_id)}>Save</button>
              </Show>
              <Show when={b().runs}><button class="btn" data-testid="history-delete-all" onClick={() => void removeHistory(b())}>Delete history</button></Show>
            </h3>
            <Show when={report() === b().blend_id}>
              <BlendReport id={b().blend_id} onClose={() => setReport(null)} />
            </Show>
            <Show when={stressed()?.blend_id === b().blend_id ? stressed() : null}>
              {(r) => (
                <div class="bh-detail" data-testid="history-crash">
                  <h3>Crash test <span class="dim small">· {when(r().at)}</span><div class="grow" /><button class="btn" onClick={() => setStressed(null)}>Close</button></h3>
                  <StressTable r={r()} />
                </div>
              )}
            </Show>
            <div class="bh-track" data-testid="history-track">
              <div class="bh-track-h">
                <span class="badge bh-src paper">forward</span>
                <b>Forward paper track</b>
                <Show when={liveTrack()} fallback={<span class="dim small">{b().saved ? "not tracked" : "only saved blends are tracked"}</span>}>
                  {(t) => (
                    <span class="dim small" data-testid="history-track-days">
                      {t().open ? "since" : "ran from"} {t().start_date} · {t().days} close{t().days === 1 ? "" : "s"} booked
                      {t().open ? "" : ` · ended: ${t().end_reason}`}
                    </span>
                  )}
                </Show>
                <div class="grow" />
                <Show when={b().saved}>
                  <label class="bh-check" data-tip="Book this blend's decision after every US close in an append-only ledger (data only, no orders). Off ends the track; on starts a new one.">
                    <input type="checkbox" data-testid="history-track-on" disabled={toggling()} checked={liveTrack()?.open ?? false} onChange={(e) => void setTracking(b().blend_id, e.currentTarget.checked)} /> track forward
                  </label>
                </Show>
              </div>
              <Show when={liveTrack()}>
                {(t) => (
                  <>
                    <Show when={t().days > 0} fallback={<div class="dim small">Waiting for the first US close after {t().start_date}: the track books each close 30 minutes after 16:00 New York.</div>}>
                      <div class="bh-track-facts small">
                        <span>Return <b class={pnlClass(t().total_return)}>{pct(t().total_return, 2)}</b></span>
                        <span>SPY <b class={pnlClass(t().benchmark_return)}>{pct(t().benchmark_return, 2)}</b></span>
                        <span class="dim">{t().first_date} → {t().last_date}</span>
                        <span class="dim" data-tip="What the blend decided at the last close booked">last close: {t().last_decision || "—"}</span>
                      </div>
                      <Show when={liveRun()}>
                        {(r) => <LineChart series={runSeries(r())} testid="history-track-chart" yfmt={yfmt} />}
                      </Show>
                      <div class="dim small">Growth of 1 vs buy-and-hold SPY over the same closes. Out-of-sample by construction: nothing here was known when the blend was saved.{t().days < MIN_DAYS ? ` Metrics show after ${MIN_DAYS} closes.` : ""}</div>
                    </Show>
                  </>
                )}
              </Show>
            </div>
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
                        <td class="dim small">{isPaper(r) ? `${span(r)} · ${trackByRun(r.id)?.days ?? 0} closes` : span(r)}</td>
                        <Show when={!young(r) && !isStress(r)} fallback={isStress(r) ? <><td colspan={2} class="dim small c" data-tip={SOURCE.stress[1]}>synthetic scenarios</td><td class="r" data-tip="Median max drawdown in the worst scenario">{pct(r.metrics.max_drawdown, 1)}</td></> : <td colspan={3} class="dim small c" data-tip={`Metrics show after ${MIN_DAYS} closes`}>{trackByRun(r.id)?.days ?? 0} of {MIN_DAYS} closes</td>}>
                          <td class={`r ${pnlClass(r.metrics.cagr)}`}>{pct(r.metrics.cagr, 1)}</td>
                          <td class="r">{num(r.metrics.sharpe)}</td>
                          <td class="r">{pct(r.metrics.max_drawdown, 1)}</td>
                        </Show>
                        <td class={`r ${r.oos_metrics ? pnlClass(r.oos_metrics.sharpe) : ""}`}>{r.oos_metrics ? num(r.oos_metrics.sharpe) : "—"}</td>
                        <td class="r">{r.oos_metrics ? pct(r.oos_metrics.cagr, 1) : "—"}</td>
                        <td onClick={(e) => e.stopPropagation()}><Show when={!isPaper(r)}><button class="icon-btn" data-tip="Delete this run" onClick={() => void removeRun(r.id)}>✕</button></Show></td>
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
              <Show when={isStress(r())}>
                <Show when={runStress()} fallback={<div class="note bh-test-note">Synthetic scenarios, not market data. {r().notes.slice(1).join(" · ")}</div>}>
                  {(x) => <StressTable r={x()} />}
                </Show>
              </Show>
              <Show when={r().synthetic_data && !isStress(r())}><div class="note bh-test-note">Test data: this run used made-up prices, not market history. It shows the pipeline works, not how the blend would have done.</div></Show>
              <Show when={r().t.length} fallback={<Show when={!isStress(r())}><div class="dim small">this run kept no curve</div></Show>}>
                <LineChart series={runSeries(r())} marks={splitMarks(r())} testid="history-equity" yfmt={yfmt} />
                <div class="dim small">Growth of 1 vs buy-and-hold {r().benchmark_symbol}{r().split_t != null ? ` · out-of-sample from ${dateStr(r().split_t!)}` : ""}{log() ? " · log scale" : ""}</div>
                <LineChart series={ddSeries(r())} testid="history-drawdown" yfmt={(v) => pct(v, 0)} />
              </Show>
              <Show when={!isStress(r())}>
                <table class="grid bh-metrics" data-testid="history-metrics">
                <thead><tr><th /><th class="r">Full</th><th class="r">In-sample</th><th class="r">Out-of-sample</th><th class="r">{r().benchmark_symbol || "Benchmark"}</th></tr></thead>
                <tbody>
                  <For each={ROWS}>{([k, label, f]) => (
                    <tr><td>{label}</td><td class="r">{cell(r().metrics, k, f)}</td><td class="r">{cell(r().is_metrics, k, f)}</td><td class="r">{cell(r().oos_metrics, k, f)}</td><td class="r dim">{cell(r().benchmark_metrics, k, f)}</td></tr>
                  )}</For>
                </tbody>
                </table>
              </Show>
              <Show when={r().effective_bets != null}>
                <div class="small" data-testid="history-bets" data-tip="How many independent bets the blend really held: strategies that move together count as one. Equal to the number of strategies only when they are uncorrelated and carry equal risk (Meucci's entropy measure, averaged over the days invested)">
                  Effective bets <b>{num(r().effective_bets ?? 0, 1)}</b>{r().sleeves.length ? ` of ${r().sleeves.length} strategies traded` : ""}
                </div>
              </Show>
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
              <Show when={!isPaper(r())}>
                <div class="bh-actions">
                  <button class="btn" onClick={() => void removeRun(r().id)}>Delete run</button>
                </div>
              </Show>
            </div>
          );
        }}
      </Show>
    </section>
  );
}
