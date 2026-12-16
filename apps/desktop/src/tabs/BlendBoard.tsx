// Blend leaderboard (`blend_board {sort, include_deleted}`): every saved blend on one table, with
// its latest backtest vs the benchmark, out-of-sample Sharpe, latest crash test (synthetic
// scenarios, not market data), forward paper track, the report's flags and one-line verdict.
// Read-only and cheap: Rust reads the stored runs, nothing is re-run. Sorting happens in Rust;
// a header click picks the sort. A row click opens that blend's report below the table.
// Missing evidence shows as "—", never as zero.
import { For, Show, createResource, createSignal } from "solid-js";
import { call } from "../lib/backend";
import { num, pct, pnlClass } from "../lib/fmt";
import type { BlendBoard as Board } from "../lib/bindings/BlendBoard";
import type { BoardRow } from "../lib/bindings/BoardRow";
import type { BoardSort } from "../lib/bindings/BoardSort";
import { BlendReport } from "./BlendReport";
import "./blend-report.css";
import "./blend-board.css";

const vs = (a: number | null | undefined, b: number | null | undefined, f: (v: number | null | undefined) => string) =>
  a == null ? "—" : `${f(a)}${b == null ? "" : ` / ${f(b)}`}`;
const cls = (v: number | null | undefined) => (v == null ? "dim" : pnlClass(v));

export function BlendBoard(props: { onBack: () => void }) {
  const [sort, setSort] = createSignal<BoardSort>("sharpe");
  const [deleted, setDeleted] = createSignal(false);
  const [error, setError] = createSignal("");
  const [report, setReport] = createSignal<string | null>(null);
  const [board] = createResource(
    () => ({ sort: sort(), include_deleted: deleted() }),
    (args) => call<Board>("blend_board", args).then((b) => { setError(""); return b; }).catch((e) => { setError(String(e)); return null; }),
  );

  const Th = (p: { s: BoardSort; label: string; tip: string }) => (
    <th class="r bz-sort" classList={{ sel: sort() === p.s }} data-tip={p.tip} data-testid={`board-sort-${p.s}`} onClick={() => setSort(p.s)}>
      {p.label}{sort() === p.s ? " ↓" : ""}
    </th>
  );
  const what = (r: BoardRow) =>
    r.kind === "allocating" ? `${r.sleeves} strateg${r.sleeves === 1 ? "y" : "ies"}` : `tree on ${r.symbols.join(", ") || "no symbols"}`;

  return (
    <section class="pane bl-hist bl-board" data-testid="blend-board">
      <h3>
        Leaderboard <span class="dim small">· every saved blend's evidence side by side</span>
        <div class="grow" />
        <label class="bl-check" data-tip="Blends you deleted whose backtests, crash tests or tracks are still stored">
          <span><input type="checkbox" checked={deleted()} data-testid="board-deleted" onChange={(e) => setDeleted(e.currentTarget.checked)} /> include deleted</span>
        </label>
        <button class="btn" data-testid="board-back" onClick={() => props.onBack()}>Back to the tree</button>
      </h3>
      <p class="note bb-warn" data-testid="board-warning">
        Backtests and synthetic crash tests do not guarantee live returns. Backtests are fitted to the past; crash tests run on generated prices, not market data.
        Only the forward paper track was recorded after the blend was made, and it is short.
      </p>
      <Show when={error()}><div class="err" data-testid="board-error">{error()}</div></Show>
      <Show when={board.loading && !board()}><div class="dim small">Reading the history…</div></Show>
      <Show when={board()}>
        {(b) => (
          <>
            <div class="dim small" data-testid="board-summary">
              {b().rows.length} blend{b().rows.length === 1 ? "" : "s"}
              {!b().include_deleted && b().deleted ? ` · ${b().deleted} deleted not shown` : ""}
              {b().skipped.length ? ` · skipped: ${b().skipped.join("; ")}` : ""}
              {" · CAGR, Sharpe and drawdown read blend / benchmark."}
            </div>
            <div class="bb-wrap">
              <table class="grid bb-table" data-testid="board-table">
                <thead>
                  <tr>
                    <th>Blend</th>
                    <th data-tip="Years and end date of the latest backtest. Rows over different windows are not a like-for-like race">Window</th>
                    <Th s="cagr" label="CAGR" tip="Latest backtest's CAGR (market data before test data) / the benchmark's" />
                    <Th s="sharpe" label="Sharpe" tip="Latest backtest's Sharpe / the benchmark's" />
                    <th class="r" data-tip="Latest backtest's max drawdown / the benchmark's">Max DD</th>
                    <Th s="oos_sharpe" label="OOS Sharpe" tip="Sharpe after the in-sample / out-of-sample split, from the newest run that has one" />
                    <Th s="crash_safety" label="Crash test" tip="Synthetic scenarios, not market data: worst scenario's median max drawdown, and seeds that blew up. Fewest blow-ups first" />
                    <Th s="forward_return" label="Forward" tip="Forward paper track: closes booked, return, and return minus SPY over the same closes" />
                    <th>Flags</th>
                    <th>Verdict</th>
                  </tr>
                </thead>
                <tbody>
                  <For each={b().rows} fallback={<tr><td colSpan={10} class="dim">No saved blends.</td></tr>}>
                    {(r) => {
                      const bt = () => r.backtest;
                      return (
                        <tr classList={{ sel: report() === r.blend_id }} data-testid={`board-row-${r.blend_id}`} onClick={() => setReport(report() === r.blend_id ? null : r.blend_id)}>
                          <td class="bb-name">
                            <b>{r.blend_name}</b>
                            <Show when={!r.saved}><span class="badge" data-testid="board-deleted-badge">deleted</span></Show>
                            <div class="dim small">{what(r)} · {r.backtests} backtest{r.backtests === 1 ? "" : "s"}{bt()?.synthetic_data ? " · test data" : ""}</div>
                          </td>
                          <td class="small" data-testid="board-window">{bt() ? <>{num(bt()!.years, 1)} y<div class="dim">to {bt()!.end_date}</div></> : "—"}</td>
                          <td class={`r ${cls(bt()?.cagr)}`} data-testid="board-cagr" data-tip={bt() ? `blend / buy-and-hold ${bt()!.benchmark_symbol}` : undefined}>{vs(bt()?.cagr, bt()?.benchmark_cagr, (v) => pct(v, 1))}</td>
                          <td class="r" data-testid="board-sharpe" data-tip={bt() ? `blend / buy-and-hold ${bt()!.benchmark_symbol}` : undefined}>{vs(bt()?.sharpe, bt()?.benchmark_sharpe, (v) => num(v))}</td>
                          <td class="r">{vs(bt()?.max_drawdown, bt()?.benchmark_max_drawdown, (v) => pct(v, 1))}</td>
                          <td class="r" data-testid="board-oos">{num(r.oos_sharpe)}</td>
                          <td class="r" data-testid="board-crash">
                            <Show when={r.crash} fallback="—">
                              {(c) => (
                                <span data-tip={`${c().label}. Worst: ${c().worst_scenario}. A seed losing ${pct(c().blowup_dd, 0)} or more is a blow-up.`}>
                                  {pct(c().worst_dd, 1)} <span classList={{ down: c().blowups > 0, dim: c().blowups === 0 }}>· {c().blowups} blow-up{c().blowups === 1 ? "" : "s"}</span>
                                  <div class="dim small">synthetic</div>
                                </span>
                              )}
                            </Show>
                          </td>
                          <td class="r" data-testid="board-forward">
                            <Show when={r.forward?.total_return != null ? r.forward : null} fallback={<span class="dim">{r.forward ? `since ${r.forward.start_date}` : "—"}</span>}>
                              {(f) => (
                                <span data-tip={`SPY ${pct(f().benchmark_return, 2)} over the same closes${f().enough ? "" : "; too few closes to judge"}`}>
                                  <b class={cls(f().total_return)}>{pct(f().total_return, 2)}</b>
                                  <div class="small"><span class={cls(f().vs_benchmark)}>{f().vs_benchmark != null && f().vs_benchmark! > 0 ? "+" : ""}{pct(f().vs_benchmark, 2)} vs SPY</span> <span class="dim">· {f().days}d</span></div>
                                </span>
                              )}
                            </Show>
                          </td>
                          <td class="bb-flags">
                            <For each={r.flags} fallback={<span class="dim small">none</span>}>
                              {(f) => <span class={`rp-flag ${f.kind}`} data-tip={f.detail}>{f.label}</span>}
                            </For>
                          </td>
                          <td class="bb-verdict small" data-testid="board-verdict">{r.headline}</td>
                        </tr>
                      );
                    }}
                  </For>
                </tbody>
              </table>
            </div>
          </>
        )}
      </Show>
      <Show when={report()}>{(id) => <BlendReport id={id()} onClose={() => setReport(null)} />}</Show>
    </section>
  );
}
