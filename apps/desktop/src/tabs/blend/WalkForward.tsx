// Walk-forward blend search (bm-blend `search::walk_forward`): re-pick the best blend on each
// training window, hold it through the next test window, step forward and stitch the test
// windows into one out-of-sample curve. Shows that curve (and the top K held in equal shares)
// against buy-and-hold, every window's pick with its in-sample score next to what it then did,
// and the latest pick, ready to save as a normal allocating blend. Every run is kept in the
// backtest history under one id per search, so "Open in History" shows earlier runs too.
import { For, Show, createSignal } from "solid-js";
import { LineChart } from "../../components/SvgCharts";
import { call } from "../../lib/backend";
import { dateStr, num, pct, pnlClass } from "../../lib/fmt";
import type { Blend } from "../../lib/bindings/Blend";
import type { Metrics } from "../../lib/bindings/Metrics";
import type { WfResult } from "../../lib/bindings/WfResult";
import type { WfSpec } from "../../lib/bindings/WfSpec";
import "./walk-forward.css";

type Result = WfResult & { history_id: string };

export function WalkForward(props: {
  /** The search's settings (regime, score, strategies held, puts, weightings, From, cash). */
  spec: () => Record<string, unknown>;
  /** Open a blend in the editor, unsaved. */
  onOpen: (b: Blend) => void;
  /** Save a blend; resolves once it is saved and opened. */
  onSave: (b: Blend) => Promise<void>;
  onHistory: (id: string) => void;
}) {
  const [train, setTrain] = createSignal(756);
  const [test, setTest] = createSignal(126);
  const [topK, setTopK] = createSignal(3);
  const [anchored, setAnchored] = createSignal(false);
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal("");
  const [res, setRes] = createSignal<Result | null>(null);

  const run = async () => {
    setBusy(true); setError("");
    const wf: WfSpec = { train_days: train(), test_days: test(), anchored: anchored(), top_k: topK() };
    try { setRes(await call<Result>("blend_walk_forward", { spec: props.spec(), wf })); } catch (e) { setError(String(e)); setRes(null); }
    setBusy(false);
  };
  const save = async (b: Blend) => {
    setError("");
    try { await props.onSave(b); } catch (e) { setError(String(e)); }
  };
  const int = (set: (v: number) => void, lo: number, hi: number) => (e: InputEvent & { currentTarget: HTMLInputElement }) => {
    const v = Math.round(Number(e.currentTarget.value));
    if (v >= lo && v <= hi) set(v);
  };

  return (
    <div class="wf" data-testid="wf">
      <p class="dim small">
        Walk-forward: at each step the search runs on the training window only, its best blend is held through the next test window (no look-ahead),
        then the windows move on by the test length. The stitched test windows are one out-of-sample curve, with the cost of every switch to a new pick.
      </p>
      <div class="bl-bt">
        <label>Train days <input type="number" min={60} max={2520} step={21} value={train()} data-testid="wf-train" onInput={int(setTrain, 60, 2520)} /></label>
        <label>Test days <input type="number" min={5} max={504} step={21} value={test()} data-testid="wf-test" onInput={int(setTest, 5, 504)} /></label>
        <label title="Also hold the K best blends of each window in equal shares (1 = off)">Top K <input type="number" min={1} max={10} value={topK()} data-testid="wf-topk" onInput={int(setTopK, 1, 10)} /></label>
        <label class="bl-check" title="Every training window starts at the first bar and grows, instead of rolling"><span><input type="checkbox" checked={anchored()} data-testid="wf-anchored" onChange={(e) => setAnchored(e.currentTarget.checked)} /> anchored</span></label>
        <button class="btn primary" data-testid="wf-run" disabled={busy()} onClick={() => void run()}>{busy() ? "Walking forward… (a search per window)" : "Run walk-forward"}</button>
      </div>
      <Show when={error()}><div class="err" data-testid="wf-error">{error()}</div></Show>
      <Show when={res()}>
        {(r) => {
          const row = (name: string, m: Metrics, extra: [string, string], cls = "") => (
            <tr class={cls}>
              <td>{name}</td>
              <td class={`r ${pnlClass(m.total_return)}`}>{pct(m.total_return, 1)}</td><td class="r">{pct(m.cagr, 1)}</td>
              <td class="r">{num(m.sharpe)}</td><td class="r">{pct(m.max_drawdown, 1)}</td>
              <td class="r">{extra[0]}</td><td class="r">{extra[1]}</td>
            </tr>
          );
          const n = () => r().windows.length;
          const series = () => [
            { name: "Walk-forward (best pick)", color: "var(--coral)", xs: r().t, ys: r().best.equity },
            ...(r().top ? [{ name: `Top ${r().top_k} in equal shares`, color: "var(--gold)", xs: r().t, ys: r().top!.equity }] : []),
            { name: `Buy & hold ${r().benchmark_symbol}`, color: "var(--dim)", xs: r().t, ys: r().benchmark, dash: "4 3" },
          ];
          return (
            <div class="wf-result" data-testid="wf-result">
              <div class="dim small">
                {n()} windows out of sample from {dateStr(r().oos_start)} · {r().tried} blends ranked per window · the pick changed {r().changes} times ({pct(r().change_rate, 0)}) ·
                picks scored {num(r().mean_is_score)} in-sample on average, {num(r().mean_oos_score)} out of sample
                <button class="btn mini wf-hist" data-testid="wf-history" data-tip="Every walk-forward run of this search, with its curve" onClick={() => props.onHistory(r().history_id)}>Open in History</button>
              </div>
              <LineChart series={series()} testid="wf-equity" yfmt={(v) => `${num(v, 2)}x`} />
              <table class="grid wf-stats" data-testid="wf-stats">
                <thead><tr><th>Out of sample</th><th class="r">Total</th><th class="r">CAGR</th><th class="r">Sharpe</th><th class="r">Max DD</th><th class="r">Switches</th><th class="r">Windows beat B&amp;H</th></tr></thead>
                <tbody>
                  {row("Best pick per window", r().best.metrics, [String(r().best.switches), `${r().best.windows_beat} / ${n()}`])}
                  <Show when={r().top}>{(t) => row(`Top ${r().top_k}, equal shares`, t().metrics, [String(t().switches), `${t().windows_beat} / ${n()}`])}</Show>
                  {row(`Buy & hold ${r().benchmark_symbol}`, r().benchmark_metrics, ["", ""], "dim")}
                </tbody>
              </table>
              <Show when={r().picks.length}>
                <div class="wf-picks" data-testid="wf-picks">
                  <span class="dim small">Picked most:</span>
                  <For each={r().picks.slice(0, 8)}>
                    {(p) => <span class="wf-chip" data-tip={`${p.name}: held by the best pick in ${p.picks} of ${n()} windows, in the top ${r().top_k} in ${p.in_top_k}`}>{p.label} <b>{p.picks}/{n()}</b></span>}
                  </For>
                </div>
              </Show>
              <table class="grid wf-windows" data-testid="wf-windows">
                <thead>
                  <tr><th>Test window</th><th>Pick</th><th class="r">IS score</th><th class="r">OOS score</th><th class="r">OOS return</th><Show when={r().top}><th class="r">Top {r().top_k}</th></Show><th class="r">B&amp;H</th></tr>
                </thead>
                <tbody>
                  <For each={r().windows}>
                    {(w, k) => (
                      <tr data-testid={`wf-win-${k()}`}>
                        <td class="wf-dates">{dateStr(w.test_start)} – {dateStr(w.test_end)}</td>
                        <td class="wf-pick" data-tip={`Risk on ${w.rule === "always" ? "always" : `while ${w.rule}`}; risk off: ${w.risk_off}; ${w.weighting}. Trained ${dateStr(w.train_start)} to ${dateStr(w.train_end)}; ${w.passed} blends passed the drawdown cap.${w.top.length > 1 ? ` Top ${w.top.length}: ${w.top.join(" | ")}` : ""}`}>
                          <Show when={w.changed}><span class="wf-new" data-tip="A different pick from the window before">new</span> </Show>{w.pick}
                        </td>
                        <td class="r">{num(w.is_score)}</td>
                        <td class={`r ${pnlClass(w.oos_score)}`}>{num(w.oos_score)}</td>
                        <td class={`r ${pnlClass(w.oos_return - w.benchmark_return)}`}>{pct(w.oos_return, 1)}</td>
                        <Show when={r().top}><td class="r">{pct(w.top_k_return ?? 0, 1)}</td></Show>
                        <td class="r dim">{pct(w.benchmark_return, 1)}</td>
                      </tr>
                    )}
                  </For>
                </tbody>
              </table>
              <Show when={r().latest}>
                {(b) => (
                  <div class="wf-latest" data-testid="wf-latest">
                    <div>
                      <b>Latest pick</b> <span class="dim small">trained through {dateStr(r().latest_trained_to ?? 0)} · in-sample score {num(r().latest_is_score)} · re-run around {dateStr(r().next_run ?? 0)}</span>
                    </div>
                    <div>{b().name}</div>
                    <div class="dim small">{b().description}</div>
                    <div class="bl-cand-act">
                      <button class="btn" data-tip="Open it in the editor, unsaved" onClick={() => props.onOpen(b())}>Open</button>
                      <button class="btn primary" data-testid="wf-save" onClick={() => void save(b())}>Save as blend</button>
                    </div>
                  </div>
                )}
              </Show>
              <Show when={r().notes.length}><div class="note">{r().notes.join(" · ")}</div></Show>
              <Show when={r().skipped.length}><div class="dim small">Skipped: {r().skipped.join("; ")}</div></Show>
            </div>
          );
        }}
      </Show>
    </div>
  );
}
