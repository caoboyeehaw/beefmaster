// Strategy zoo: the lab's leaderboard of every strategy x symbol row it tested (docs/lab/zoo,
// written by `bm-lab zoo`), with bootstrap intervals and the deflated Sharpe ratio, which asks
// whether a row's record stands out from the luckiest of all the rows tried. Pick up to 12 rows
// and build an allocating blend of them; it opens unsaved in the editor. "Run every strategy"
// (ZooSweep) adds this machine's own catalog sweep, filterable by source.
import { For, Show, createEffect, createSignal, on, onCleanup } from "solid-js";
import { call } from "../lib/backend";
import { num, pct } from "../lib/fmt";
import type { Blend } from "../lib/bindings/Blend";
import type { WeightMode } from "../lib/bindings/WeightMode";
import type { ZooFilter } from "../lib/bindings/ZooFilter";
import type { ZooLeaderboard } from "../lib/bindings/ZooLeaderboard";
import type { ZooRow } from "../lib/bindings/ZooRow";
import type { ZooSort } from "../lib/bindings/ZooSort";
import type { ZooSource } from "../lib/bindings/ZooSource";
import { ZooGenerated } from "./ZooGenerated";
import { ZooSweep } from "./ZooSweep";

const MAX_PICKS = 12;
const LIMIT = 300;
const WEIGHTS: [WeightMode, string][] = [
  ["equal", "Equal, rebalanced monthly"], ["inverse_vol", "Inverse volatility"], ["momentum", "Momentum tilt"], ["fixed", "Fixed equal shares"],
];
const keyOf = (r: ZooRow) => `${r.source}|${r.strategy}|${r.symbols.join("+")}`;
const isSweep = (r: ZooRow) => r.source !== "lab folds";
const syms = (r: ZooRow) => (r.symbols.length > 4 ? `${r.symbols.slice(0, 4).join("+")} +${r.symbols.length - 4}` : r.symbols.join("+"));
const ci = (lo: number | null, hi: number | null, f: (v: number) => string) => (lo == null || hi == null ? "—" : `${f(lo)} to ${f(hi)}`);

export function BlendZoo(props: { onOpen: (b: Blend) => void; onBack: () => void }) {
  const [lb, setLb] = createSignal<ZooLeaderboard | null>(null);
  const [error, setError] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  const [text, setText] = createSignal("");
  const [query, setQuery] = createSignal("");
  const [hidePuts, setHidePuts] = createSignal(true);
  const [hideOptions, setHideOptions] = createSignal(false);
  const [hideHighBeta, setHideHighBeta] = createSignal(false);
  const [onlySurvivors, setOnlySurvivors] = createSignal(false);
  const [onlyRunnable, setOnlyRunnable] = createSignal(true);
  const [source, setSource] = createSignal<ZooSource>("all");
  const [sort, setSort] = createSignal<ZooSort>("rank");
  const [reverse, setReverse] = createSignal(false);
  const [all, setAll] = createSignal(false);
  const [picks, setPicks] = createSignal<ZooRow[]>([]);
  const [weighting, setWeighting] = createSignal<WeightMode>("equal");
  const [sma, setSma] = createSignal(0);
  const [vix, setVix] = createSignal(0);
  const [allowPuts, setAllowPuts] = createSignal(false);
  const [building, setBuilding] = createSignal(false);
  const [buildError, setBuildError] = createSignal("");
  const [section, setSection] = createSignal<"board" | "generated">("board");

  // Typing waits a moment before it asks the backend.
  let timer: ReturnType<typeof setTimeout> | undefined;
  const typed = (v: string) => { setText(v); clearTimeout(timer); timer = setTimeout(() => setQuery(v), 250); };
  onCleanup(() => clearTimeout(timer));

  const load = async () => {
    setBusy(true);
    const filter: ZooFilter = {
      text: query(), hide_puts: hidePuts(), hide_options: hideOptions(), hide_high_beta: hideHighBeta(),
      only_survivors: onlySurvivors(), only_runnable: onlyRunnable(), sort: sort(), reverse: reverse(), limit: all() ? 0 : LIMIT,
      source: source(),
    };
    try { setLb(await call<ZooLeaderboard>("zoo_leaderboard", { filter })); setError(""); } catch (e) { setError(String(e)); setLb(null); }
    setBusy(false);
  };
  createEffect(on([query, hidePuts, hideOptions, hideHighBeta, onlySurvivors, onlyRunnable, sort, reverse, all, source], () => void load()));

  const sortBy = (s: ZooSort) => { if (sort() === s) setReverse(!reverse()); else { setSort(s); setReverse(false); } };
  const arrow = (s: ZooSort) => (sort() === s ? (reverse() ? " ↑" : " ↓") : "");
  const picked = (r: ZooRow) => picks().some((p) => keyOf(p) === keyOf(r));
  const toggle = (r: ZooRow) => setPicks(picked(r) ? picks().filter((p) => keyOf(p) !== keyOf(r)) : picks().length < MAX_PICKS ? [...picks(), r] : picks());
  const putPicks = () => picks().filter((p) => p.puts).length;

  const build = async () => {
    setBuilding(true); setBuildError("");
    try {
      const b = await call<Blend>("zoo_blend", {
        rows: picks().map((p) => ({ strategy: p.strategy, symbols: p.symbols })),
        weighting: weighting(), regime_sma: sma(), vix_max: vix(), allow_puts: allowPuts(),
      });
      props.onOpen(b);
    } catch (e) { setBuildError(String(e)); }
    setBuilding(false);
  };

  const Th = (p: { s: ZooSort; label: string; tip: string }) => (
    <th class="r bz-sort" classList={{ sel: sort() === p.s }} data-tip={p.tip} data-testid={`zoo-sort-${p.s}`} onClick={() => sortBy(p.s)}>{p.label}{arrow(p.s)}</th>
  );

  return (
    <section class="pane bl-hist bl-zoo" data-testid="blend-zoo">
      <h3>
        Strategy zoo <span class="dim small">· {section() === "board" ? "the lab's leaderboard of every strategy x symbol it tested" : "the 1,064 rules of the strategy generator"}</span>
        <div class="seg bz-seg">
          <button classList={{ on: section() === "board" }} data-testid="zoo-section-board" onClick={() => setSection("board")}>Leaderboard</button>
          <button classList={{ on: section() === "generated" }} data-testid="zoo-section-generated" data-tip="Every generated rule (entry, filter, sizing, exit, vehicle) with the lab's synthetic screen and a backtest on your data" onClick={() => setSection("generated")}>Generated</button>
        </div>
        <div class="grow" />
        <button class="btn" onClick={() => props.onBack()}>Back to the tree</button>
      </h3>
      <Show when={section() === "board"} fallback={<ZooGenerated onOpen={props.onOpen} />}>
      <p class="dim small">
        Yearly walk-forward folds on real daily data, ranked by annual Sharpe. So many rows were tried that the best look good partly by luck: the 90% intervals
        come from resampling each row's years, PSR is the chance its Sharpe is above zero on its own, and DSR (deflated Sharpe) asks the same against the
        luckiest of all the rows tried. Rows below a DSR of 0.95 carry a <span class="badge bz-luck">luck?</span> badge. Backtests do not guarantee live returns.
      </p>
      <ZooSweep onDone={() => void load()} />
      <div class="bl-bt bz-filters">
        <label>Search <input class="bz-text" placeholder="strategy, symbol or group" value={text()} data-testid="zoo-text" onInput={(e) => typed(e.currentTarget.value)} /></label>
        <label>Source <select value={source()} data-testid="zoo-source" onChange={(e) => setSource(e.currentTarget.value as ZooSource)}>
          <option value="all">Lab and app sweep</option><option value="lab">Lab folds only</option><option value="sweep">App sweep only</option>
        </select></label>
        <label>Sort <select value={sort()} data-testid="zoo-sort" onChange={(e) => { setSort(e.currentTarget.value as ZooSort); setReverse(false); }}>
          <option value="rank">Lab rank</option><option value="sharpe">Sharpe</option><option value="cagr">CAGR</option><option value="dsr">Deflated Sharpe</option><option value="psr">PSR</option><option value="max_dd">Smallest drawdown</option>
        </select></label>
        <label class="bl-check"><span><input type="checkbox" checked={hidePuts()} data-testid="zoo-hide-puts" onChange={(e) => setHidePuts(e.currentTarget.checked)} /> hide put strategies</span></label>
        <label class="bl-check"><span><input type="checkbox" checked={hideOptions()} data-testid="zoo-hide-options" onChange={(e) => setHideOptions(e.currentTarget.checked)} /> hide option strategies</span></label>
        <label class="bl-check"><span><input type="checkbox" checked={hideHighBeta()} data-testid="zoo-hide-high-beta" onChange={(e) => setHideHighBeta(e.currentTarget.checked)} /> hide high-beta names</span></label>
        <label class="bl-check"><span><input type="checkbox" checked={onlySurvivors()} data-testid="zoo-survivors" onChange={(e) => setOnlySurvivors(e.currentTarget.checked)} /> only rows that pass DSR</span></label>
        <label class="bl-check" data-tip="Rows today's catalog can run as a blend strategy"><span><input type="checkbox" checked={onlyRunnable()} data-testid="zoo-runnable" onChange={(e) => setOnlyRunnable(e.currentTarget.checked)} /> only runnable</span></label>
      </div>
      <Show when={error()}><div class="err" data-testid="zoo-error">{error()}</div></Show>
      <Show when={lb()}>
        {(l) => (
          <div class="dim small" data-testid="zoo-summary">
            {l().total} rows tested ({l().lab_rows} lab, {l().sweep_rows} app sweep) · {l().survivors} pass the deflated Sharpe test · {l().matched} match{l().matched > l().rows.length ? `, first ${l().rows.length} shown` : ""}{busy() ? " · loading…" : ""}
            <Show when={l().matched > l().rows.length}> <button class="btn bz-more" onClick={() => setAll(true)}>Show all</button></Show>
            <Show when={l().lab_error}><span class="note"> Lab leaderboard not found, showing the app sweep only: {l().lab_error}</span></Show>
            <Show when={!l().has_luck}><span class="note"> This leaderboard predates the luck columns: rerun `bm-lab zoo`.</span></Show>
          </div>
        )}
      </Show>

      <div class="bz-build" data-testid="zoo-build-bar">
        <b>{picks().length}</b><span class="dim">of {MAX_PICKS} picked</span>
        <label>Weights <select value={weighting()} data-testid="zoo-weighting" onChange={(e) => setWeighting(e.currentTarget.value as WeightMode)}>
          <For each={WEIGHTS}>{([v, t]) => <option value={v} selected={v === weighting()}>{t}</option>}</For>
        </select></label>
        <label data-tip="Hold the picks only while SPY closes above its N-day average; cash otherwise (0 = always)">Trend SMA <input type="number" min={0} max={400} class="bl-num" value={sma()} data-testid="zoo-sma" onInput={(e) => { const v = Math.round(Number(e.currentTarget.value)); if (v >= 0 && v <= 400) setSma(v); }} /></label>
        <label data-tip="Hold the picks only while VIX is below this; cash otherwise (0 = off)">VIX below <input type="number" min={0} max={200} class="bl-num" value={vix()} data-testid="zoo-vix" onInput={(e) => { const v = Number(e.currentTarget.value); if (v >= 0 && v <= 200) setVix(v); }} /></label>
        <Show when={putPicks()}><label class="bl-check"><span><input type="checkbox" checked={allowPuts()} data-testid="zoo-allow-puts" onChange={(e) => setAllowPuts(e.currentTarget.checked)} /> allow the {putPicks()} put strateg{putPicks() > 1 ? "ies" : "y"}</span></label></Show>
        <button class="btn primary" data-testid="zoo-build" disabled={!picks().length || building()} data-tip="Equal shares, catalog default parameters; opens unsaved in the editor" onClick={() => void build()}>{building() ? "Building…" : "Build blend"}</button>
        <Show when={picks().length}><button class="btn" data-testid="zoo-clear" onClick={() => setPicks([])}>Clear</button></Show>
        <Show when={picks().length}><span class="dim small bz-picks">{picks().map((p) => `${p.strategy} on ${syms(p)}`).join(" · ")}</span></Show>
      </div>
      <Show when={buildError()}><div class="err" data-testid="zoo-build-error">{buildError()}</div></Show>

      <div class="bz-table">
        <table class="grid" data-testid="zoo-table">
          <thead>
            <tr>
              <th class="c">Pick</th>
              <th class="r bz-sort" classList={{ sel: sort() === "rank" }} data-testid="zoo-sort-rank" onClick={() => sortBy("rank")}>#{arrow("rank")}</th>
              <th>Strategy</th><th>Symbols</th><th>Group</th>
              <th class="r" data-tip="Full yearly folds (all folds)">Folds</th>
              <Th s="cagr" label="CAGR" tip="Compound growth over the row's whole span" />
              <th class="r" data-tip="90% bootstrap interval of the growth per year">CAGR 90%</th>
              <Th s="sharpe" label="Sharpe" tip="Mean over stdev of the full yearly folds" />
              <th class="r" data-tip="90% bootstrap interval of the Sharpe">Sharpe 90%</th>
              <Th s="psr" label="PSR" tip="Chance the true Sharpe is above 0, as if this were the only strategy tried" />
              <Th s="dsr" label="DSR" tip="Deflated Sharpe: the same chance against the luckiest of every row tested" />
              <Th s="max_dd" label="Max DD" tip="Drawdown at fold ends (understates drawdowns inside a year)" />
              <th class="r" data-tip="Buy-and-hold CAGR of the same symbols over the same folds">B&amp;H CAGR</th>
              <th class="r" data-tip="Share of folds that beat buy-and-hold">Beat B&amp;H</th>
              <th>Flags</th>
            </tr>
          </thead>
          <tbody>
            <For each={lb()?.rows ?? []} fallback={<tr><td colspan={16} class="dim">{busy() ? "loading…" : "no rows match"}</td></tr>}>
              {(r) => (
                <tr classList={{ sel: picked(r) }} data-testid={`zoo-row-${r.rank}`} onClick={() => toggle(r)}>
                  <td class="c" onClick={(e) => e.stopPropagation()}>
                    <input type="checkbox" checked={picked(r)} disabled={!picked(r) && (picks().length >= MAX_PICKS || !r.runnable)} data-testid={`zoo-pick-${r.rank}`} onChange={() => toggle(r)} />
                  </td>
                  <td class="r dim">{r.rank}</td>
                  <td>{r.strategy}</td>
                  <td class="bz-syms" data-tip={r.symbols.join(", ")}>{syms(r)}</td>
                  <td class="dim">{r.group}</td>
                  <td class="r">{r.full_folds} <span class="dim">({r.folds})</span></td>
                  <td class={`r ${r.cagr > r.bh_cagr ? "up" : ""}`}>{pct(r.cagr, 1)}</td>
                  <td class="r dim">{ci(r.cagr_lo, r.cagr_hi, (v) => pct(v, 1))}</td>
                  <td class="r">{num(r.sharpe)}</td>
                  <td class="r dim">{ci(r.sharpe_lo, r.sharpe_hi, (v) => num(v))}</td>
                  <td class="r">{r.psr == null ? "—" : pct(r.psr, 0)}</td>
                  <td class="r" classList={{ up: r.survives }}>{r.dsr == null ? "—" : pct(r.dsr, 0)}</td>
                  <td class="r">{pct(r.max_dd, 1)}</td>
                  <td class="r dim">{pct(r.bh_cagr, 1)}</td>
                  <td class="r">{pct(r.hit_rate, 0)}</td>
                  <td class="bz-flags">
                    <Show when={!r.survives}><span class="badge bz-luck" data-tip={r.dsr == null ? "Too few full folds to test" : "Deflated Sharpe below 0.95: the record does not stand out from the luckiest of the rows tried"}>luck?</span></Show>
                    <Show when={r.survives}><span class="badge bz-pass" data-tip="Deflated Sharpe at least 0.95">passes DSR</span></Show>
                    <Show when={isSweep(r)}><span class="badge" data-tip={`${r.source}: a backtest on this machine's daily data (catalog default symbols, ${r.last_cfg} last)`}>app sweep</span></Show>
                    <Show when={r.puts}><span class="badge bl-puts" data-tip="Trades puts: kept out of blends unless allowed">puts</span></Show>
                    <Show when={r.options}><span class="badge" data-tip="Option legs priced with Black-Scholes (no historical chains)">model options</span></Show>
                    <Show when={r.high_beta}><span class="badge" data-tip="Speculative or small-cap names">high-beta</span></Show>
                    <Show when={!r.runnable}><span class="badge" data-tip="More symbols than the strategy takes in today's catalog: cannot be a blend strategy">not runnable</span></Show>
                  </td>
                </tr>
              )}
            </For>
          </tbody>
        </table>
      </div>
      </Show>
    </section>
  );
}
