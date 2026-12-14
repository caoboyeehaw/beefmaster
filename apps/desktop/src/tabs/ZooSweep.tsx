// "Run every strategy": the app's own catalog sweep (crates/bm-app/src/sweep.rs). Every catalog
// strategy runs on its default symbols over this machine's daily data (a few grid points,
// rolling 3-year in-sample / 1-year out-of-sample folds), and the rows join the lab's
// leaderboard labelled "app sweep, <date>". The command blocks until the sweep ends, so the bar
// polls `catalog_sweep_status` for progress meanwhile; Cancel stops it after the running backtest.
import { For, Show, createSignal, onCleanup, onMount } from "solid-js";
import { call } from "../lib/backend";
import type { SweepStatus } from "../lib/bindings/SweepStatus";
import type { SweepSummary } from "../lib/bindings/SweepSummary";

const POLL_MS = 1500;

export function ZooSweep(props: { onDone: () => void }) {
  const [st, setSt] = createSignal<SweepStatus | null>(null);
  const [error, setError] = createSignal("");
  const [starting, setStarting] = createSignal(false);
  const [showSkips, setShowSkips] = createSignal(false);
  let timer: number | undefined;

  const read = async () => {
    try { setSt(await call<SweepStatus>("catalog_sweep_status")); } catch (e) { setError(String(e)); }
  };
  const poll = () => {
    window.clearInterval(timer);
    timer = window.setInterval(() => {
      void read().then(() => { if (!st()?.running) window.clearInterval(timer); });
    }, POLL_MS);
  };
  onMount(() => void read().then(() => { if (st()?.running) poll(); }));
  onCleanup(() => window.clearInterval(timer));

  const runAll = async () => {
    setStarting(true); setError("");
    poll();
    try { await call<SweepSummary>("catalog_sweep"); } catch (e) { setError(String(e)); }
    setStarting(false);
    window.clearInterval(timer);
    await read();
    props.onDone();
  };
  const cancel = async () => { try { await call("catalog_sweep_cancel"); await read(); } catch (e) { setError(String(e)); } };

  const running = () => starting() || !!st()?.running;
  const share = () => { const s = st(); return s && s.total ? Math.round((100 * s.done) / s.total) : 0; };

  return (
    <div class="bz-build" data-testid="zoo-sweep">
      <button class="btn primary" data-testid="zoo-sweep-run" disabled={running()} data-tip="Backtest every catalog strategy on its default symbols with this machine's daily data; rows join the leaderboard as an app sweep" onClick={() => void runAll()}>
        {running() ? "Running every strategy…" : "Run every strategy"}
      </button>
      <Show when={running()}>
        <span class="small" data-testid="zoo-sweep-progress">
          {st()?.done ?? 0} of {st()?.total ?? "…"} strategies ({share()}%)
          <Show when={st()?.current}> · {st()?.current}</Show>
          <Show when={st()?.cancelling}> · stopping…</Show>
        </span>
        <span style={{ display: "inline-block", width: "120px", height: "6px", background: "var(--line)" }}>
          <span style={{ display: "block", width: `${share()}%`, height: "6px", background: "var(--coral)" }} />
        </span>
        <button class="btn" data-testid="zoo-sweep-cancel" disabled={!!st()?.cancelling} onClick={() => void cancel()}>Cancel</button>
      </Show>
      <Show when={!running() && st()?.last}>
        {(l) => (
          <span class="dim small" data-testid="zoo-sweep-last">
            Last sweep {l().date}: {l().rows} rows from {l().backtests} backtests{l().cancelled ? " (cancelled early)" : ""}
            <Show when={l().skipped.length}>
              {" · "}<button class="btn bz-more" data-testid="zoo-sweep-skips" onClick={() => setShowSkips(!showSkips())}>{l().skipped.length} skipped</button>
            </Show>
          </span>
        )}
      </Show>
      <span class="dim small">App sweep rows are backtests on this machine's data, not the lab's folds; backtests do not guarantee live returns.</span>
      <Show when={error() || st()?.error}><div class="err" data-testid="zoo-sweep-error">{error() || st()?.error}</div></Show>
      <Show when={showSkips() && st()?.last?.skipped.length}>
        <div class="dim small bz-picks" data-testid="zoo-sweep-skip-list">
          <For each={st()?.last?.skipped ?? []}>{(k) => <div>{k.strategy} on {k.symbols.join("+")}: {k.reason}</div>}</For>
        </div>
      </Show>
    </div>
  );
}
