// Generated rules (Zoo view, "Generated" section): every rule of the strategy grammar
// (crates/bm-backtest/src/strategies/generated.rs), each five blocks `entry | filter | sizing |
// exit | vehicle`, with the lab's screen on SYNTHETIC scenarios (docs/lab/generated, written by
// `bm-lab generate`). Pick a row to see its blocks and screen; "Run backtest" runs it on this
// machine's daily data like any catalog strategy (`generated_run`): equity, drawdown, yearly
// returns, trades; "Open in Backtest" hands it to the Backtest tab. Picked rows become an
// unsaved allocating blend in the editor (`generated_blend`). Backtests only.
import { For, Show, createEffect, createSignal, on, onCleanup } from "solid-js";
import { LineChart, type Series } from "../components/SvgCharts";
import { call } from "../lib/backend";
import { dateStr, dayTs, num, pct, usd } from "../lib/fmt";
import { backtestThis } from "../lib/store";
import type { BacktestResult } from "../lib/bindings/BacktestResult";
import type { Blend } from "../lib/bindings/Blend";
import type { GenFilter } from "../lib/bindings/GenFilter";
import type { GenList } from "../lib/bindings/GenList";
import type { GenRow } from "../lib/bindings/GenRow";
import type { GenSort } from "../lib/bindings/GenSort";

const LIMIT = 300;
const MAX_PICKS = 12;
type BlockKey = "entry" | "filter" | "sizing" | "exit" | "vehicle";
const BLOCKS: [BlockKey, string][] = [["entry", "Entry"], ["filter", "Filter"], ["sizing", "Sizing"], ["exit", "Exit"], ["vehicle", "Vehicle"]];
const SYNTH = "SYNTHETIC scenarios, not market data";

export function ZooGenerated(props: { onOpen: (b: Blend) => void }) {
  const [list, setList] = createSignal<GenList | null>(null);
  const [error, setError] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  const [text, setText] = createSignal("");
  const [query, setQuery] = createSignal("");
  const [blocks, setBlocks] = createSignal<Record<BlockKey, string>>({ entry: "", filter: "", sizing: "", exit: "", vehicle: "" });
  const [survivors, setSurvivors] = createSignal(false);
  const [sort, setSort] = createSignal<GenSort>("id");
  const [reverse, setReverse] = createSignal(false);
  const [all, setAll] = createSignal(false);
  const [sel, setSel] = createSignal<GenRow | null>(null);
  const [picks, setPicks] = createSignal<string[]>([]);
  const [building, setBuilding] = createSignal(false);
  const [buildError, setBuildError] = createSignal("");

  let timer: ReturnType<typeof setTimeout> | undefined;
  const typed = (v: string) => { setText(v); clearTimeout(timer); timer = setTimeout(() => setQuery(v), 250); };
  onCleanup(() => clearTimeout(timer));

  const load = async () => {
    setBusy(true);
    const filter: GenFilter = { text: query(), ...blocks(), only_survivors: survivors(), sort: sort(), reverse: reverse(), limit: all() ? 0 : LIMIT };
    try {
      const l = await call<GenList>("generated_list", { filter });
      setList(l); setError("");
      if (!sel() && l.rows.length) setSel(l.rows[0]);
    } catch (e) { setError(String(e)); setList(null); }
    setBusy(false);
  };
  createEffect(on([query, blocks, survivors, sort, reverse, all], () => void load()));

  const sortBy = (s: GenSort) => { if (sort() === s) setReverse(!reverse()); else { setSort(s); setReverse(false); } };
  const arrow = (s: GenSort) => (sort() === s ? (reverse() ? " ↑" : " ↓") : "");
  const setBlock = (k: BlockKey, v: string) => setBlocks({ ...blocks(), [k]: v });
  const picked = (id: string) => picks().includes(id);
  const toggle = (id: string) => setPicks(picked(id) ? picks().filter((p) => p !== id) : picks().length < MAX_PICKS ? [...picks(), id] : picks());

  const build = async () => {
    setBuilding(true); setBuildError("");
    try { props.onOpen(await call<Blend>("generated_blend", { ids: picks() })); } catch (e) { setBuildError(String(e)); }
    setBuilding(false);
  };

  const Th = (p: { s: GenSort; label: string; tip: string; r?: boolean }) => (
    <th class="bz-sort" classList={{ sel: sort() === p.s, r: !!p.r }} data-tip={p.tip} data-testid={`gen-sort-${p.s}`} onClick={() => sortBy(p.s)}>{p.label}{arrow(p.s)}</th>
  );

  return (
    <div class="gz" data-testid="zoo-generated">
      <p class="dim small">
        Every rule the strategy grammar composes from five blocks: entry, market filter, sizing, exit and vehicle. The lab screened them on{" "}
        <b class="gz-synth">{SYNTH}</b>; the screen ranks ideas, it is not a track record. Pick a row and run its backtest on this machine's daily data.
      </p>
      <div class="bl-bt bz-filters">
        <label>Search <input class="bz-text" placeholder="id, block or symbol" value={text()} data-testid="gen-text" onInput={(e) => typed(e.currentTarget.value)} /></label>
        <For each={BLOCKS}>
          {([k, label]) => (
            <label>{label} <select value={blocks()[k]} data-testid={`gen-block-${k}`} onChange={(e) => setBlock(k, e.currentTarget.value)}>
              <option value="">Any</option>
              <For each={list()?.blocks[k] ?? []}>{(b) => <option value={b} selected={b === blocks()[k]}>{b}</option>}</For>
            </select></label>
          )}
        </For>
        <label class="bl-check"><span><input type="checkbox" checked={survivors()} data-testid="gen-survivors" onChange={(e) => setSurvivors(e.currentTarget.checked)} /> only survivors</span></label>
      </div>
      <Show when={error()}><div class="err" data-testid="gen-error">{error()}</div></Show>
      <Show when={list()}>
        {(l) => (
          <div class="dim small" data-testid="gen-summary">
            {l().total} generated rules · {l().survivors} survived the lab's finals · {l().matched} match{l().matched > l().rows.length ? `, first ${l().rows.length} shown` : ""}{busy() ? " · loading…" : ""}
            <Show when={l().matched > l().rows.length}> <button class="btn bz-more" data-testid="gen-show-all" onClick={() => setAll(true)}>Show all</button></Show>
            <Show when={l().lab_error}><span class="note"> Lab screen not loaded, metrics are blank: {l().lab_error}</span></Show>
          </div>
        )}
      </Show>
      <div class="bz-build">
        <b>{picks().length}</b><span class="dim">of {MAX_PICKS} picked</span>
        <button class="btn primary" data-testid="gen-build" disabled={!picks().length || building()} data-tip="One sleeve per picked rule, equal shares rebalanced monthly; opens unsaved in the editor" onClick={() => void build()}>{building() ? "Building…" : "Build blend"}</button>
        <Show when={picks().length}><button class="btn" onClick={() => setPicks([])}>Clear</button><span class="dim small bz-picks">{picks().join(" · ")}</span></Show>
        <Show when={buildError()}><span class="err inline">{buildError()}</span></Show>
      </div>

      <div class="gz-body">
        <div class="bz-table">
          <table class="grid gz-table" data-testid="gen-table">
            <thead>
              <tr>
                <th class="c">Pick</th>
                <Th s="id" label="Id" tip="gen_0001 onward, in the grammar's order" />
                <Th s="label" label="Rule" tip="entry | filter | sizing | exit | vehicle" />
                <Th s="entry" label="Entry" tip="What turns the rule on" />
                <Th s="filter" label="Filter" tip="Market-wide gate on every entry, and a reason to exit" />
                <Th s="sizing" label="Sizing" tip="Weight of a position, never above full weight" />
                <Th s="exit" label="Exit" tip="Exit on top of the entry signal turning off" />
                <Th s="vehicle" label="Vehicle" tip="What is traded" />
                <Th s="oos_sharpe" r label="OOS Sharpe" tip={`Out-of-sample Sharpe (second half of each path). ${SYNTH}`} />
                <Th s="oos_cagr" r label="OOS CAGR" tip={`Out-of-sample growth per year. ${SYNTH}`} />
                <Th s="worst_dd" r label="Worst DD" tip={`Worst drawdown over every path. ${SYNTH}`} />
                <Th s="blowups" r label="Blow-ups" tip={`Paths where the rule lost (nearly) everything. ${SYNTH}`} />
                <Th s="dsr" r label="DSR" tip={`Deflated Sharpe against every rule tried. ${SYNTH}`} />
                <th>Flags</th>
              </tr>
            </thead>
            <tbody>
              <For each={list()?.rows ?? []} fallback={<tr><td colspan={14} class="dim">{busy() ? "loading…" : "no rules match"}</td></tr>}>
                {(r) => (
                  <tr classList={{ sel: sel()?.id === r.id }} data-testid={`gen-row-${r.id}`} onClick={() => setSel(r)}>
                    <td class="c" onClick={(e) => e.stopPropagation()}>
                      <input type="checkbox" checked={picked(r.id)} disabled={!picked(r.id) && picks().length >= MAX_PICKS} data-testid={`gen-pick-${r.id}`} onChange={() => toggle(r.id)} />
                    </td>
                    <td class="dim">{r.id}</td>
                    <td class="gz-label" data-tip={r.label}>{r.label}</td>
                    <td>{r.entry}</td><td>{r.filter}</td><td>{r.sizing}</td><td>{r.exit}</td><td>{r.vehicle}</td>
                    <td class="r">{r.lab ? num(r.lab.oos_sharpe) : "—"}</td>
                    <td class="r">{r.lab ? pct(r.lab.oos_cagr, 1) : "—"}</td>
                    <td class="r">{r.lab ? pct(r.lab.worst_dd, 1) : "—"}</td>
                    <td class="r" classList={{ down: !!r.lab && r.lab.blowups > 0 }}>{r.lab ? r.lab.blowups : "—"}</td>
                    <td class="r">{r.lab?.dsr == null ? "—" : pct(r.lab.dsr, 0)}</td>
                    <td class="bz-flags">
                      <Show when={r.lab?.survivor}><span class="badge bz-pass" data-tip={`Survived the lab's finals. ${SYNTH}`}>survivor</span></Show>
                      <Show when={!r.lab?.survivor && r.lab?.finalist}><span class="badge" data-tip="Made the finals (full seeds) but did not survive">finalist</span></Show>
                      <Show when={r.levered}><span class="badge" data-tip="Trades a 2x or 3x fund">levered</span></Show>
                      <Show when={r.options}><span class="badge" data-tip="Option legs priced with Black-Scholes (no historical chains)">model options</span></Show>
                    </td>
                  </tr>
                )}
              </For>
            </tbody>
          </table>
        </div>
        <Show when={sel()} fallback={<div class="gz-detail dim">Pick a rule to see it.</div>}>
          {(r) => <GenDetail row={r()} />}
        </Show>
      </div>
    </div>
  );
}

/** Results of this session's runs, by rule id: coming back to a rule shows its last run. */
const runs = new Map<string, BacktestResult>();

function GenDetail(props: { row: GenRow }) {
  const [start, setStart] = createSignal(dateStr(Date.now() / 1000 - 10 * 365 * 86400));
  const [res, setRes] = createSignal<BacktestResult | null>(null);
  const [err, setErr] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  createEffect(on(() => props.row.id, (id) => { setRes(runs.get(id) ?? null); setErr(""); }));

  const run = async () => {
    const id = props.row.id;
    setBusy(true); setErr("");
    try {
      const r = await call<BacktestResult>("generated_run", { id, request: { start: dayTs(start()), end: Math.floor(Date.now() / 1000) } });
      runs.set(id, r);
      if (props.row.id === id) setRes(r);
    } catch (e) { if (props.row.id === id) { setErr(String(e)); setRes(null); } }
    setBusy(false);
  };

  const equity = (r: BacktestResult): Series[] => [
    { name: r.strategy, color: "var(--coral)", xs: r.t, ys: r.equity },
    { name: `Buy & hold ${r.benchmark_symbol}`, color: "var(--dim)", xs: r.t, ys: r.benchmark, dash: "4 3" },
  ];
  const dd = (r: BacktestResult): Series[] => [{ name: "Drawdown", color: "var(--red)", xs: r.t, ys: r.drawdown.map((d) => -d) }];
  const lab = () => props.row.lab;

  return (
    <div class="gz-detail" data-testid="gen-detail">
      <h4>{props.row.id} <span class="dim small">{props.row.symbols.join(", ")}</span></h4>
      <table class="grid gz-blocks">
        <tbody>
          <For each={BLOCKS}>{([k, label]) => <tr><td class="dim">{label}</td><td>{props.row[k]}</td></tr>}</For>
        </tbody>
      </table>
      <div class="gz-sec">Lab screen <span class="gz-synth">{SYNTH}</span></div>
      <Show when={lab()} fallback={<div class="dim small">No lab metrics for this rule.</div>}>
        {(l) => (
          <table class="grid gz-blocks" data-testid="gen-lab">
            <tbody>
              <tr><td class="dim">In-sample Sharpe, CAGR</td><td class="r">{num(l().is_sharpe)}</td><td class="r">{pct(l().is_cagr, 1)}</td></tr>
              <tr><td class="dim">Out-of-sample Sharpe, CAGR</td><td class="r">{num(l().oos_sharpe)}</td><td class="r">{pct(l().oos_cagr, 1)}</td></tr>
              <tr><td class="dim">Worst DD (OOS, all)</td><td class="r">{pct(l().oos_worst_dd, 1)}</td><td class="r">{pct(l().worst_dd, 1)}</td></tr>
              <tr><td class="dim">Blow-ups, paths</td><td class="r">{l().blowups}</td><td class="r">{l().screen_paths}</td></tr>
              <Show when={l().full_oos_sharpe != null}>
                <tr><td class="dim">Finals: OOS Sharpe, CAGR</td><td class="r">{num(l().full_oos_sharpe)}</td><td class="r">{pct(l().full_oos_cagr, 1)}</td></tr>
              </Show>
              <tr><td class="dim">Status</td><td colspan={2} class="r">{l().survivor ? "survivor" : l().finalist ? "finalist" : l().screen_survivor ? "passed the screen" : "screened out"}</td></tr>
            </tbody>
          </table>
        )}
      </Show>
      <div class="gz-sec">Backtest on this machine's daily data</div>
      <div class="bl-bt">
        <label>From <input type="date" value={start()} data-testid="gen-start" onChange={(e) => setStart(e.currentTarget.value)} /></label>
        <button class="btn primary" data-testid="gen-run" disabled={busy()} onClick={() => void run()}>{busy() ? "Running…" : "Run backtest"}</button>
        <button class="btn" data-testid="gen-open-backtest" data-tip="Open it in the Backtest tab, from this date: risk controls, sweep, walk-forward, Monte Carlo and Compare" onClick={() => backtestThis({ strategy: props.row.id, gen: props.row, start: start() })}>Open in Backtest</button>
      </div>
      <Show when={err()}><div class="err" data-testid="gen-run-error">{err()}</div></Show>
      <Show when={res()}>
        {(r) => (
          <div data-testid="gen-result">
            <div class="gz-kpis">
              <span>CAGR <b>{pct(r().metrics.cagr, 1)}</b></span>
              <span>Sharpe <b>{num(r().metrics.sharpe)}</b></span>
              <span>Max DD <b>{pct(r().metrics.max_drawdown, 1)}</b></span>
              <span>Trades <b>{r().metrics.trades}</b></span>
              <span class="dim">{r().benchmark_symbol} CAGR {pct(r().benchmark_metrics.cagr, 1)}</span>
            </div>
            <div class="gz-chart"><LineChart series={equity(r())} testid="gen-equity" yfmt={(v) => usd(v, 0)} /></div>
            <div class="gz-chart"><LineChart series={dd(r())} testid="gen-drawdown" yfmt={(v) => pct(v, 0)} /></div>
            <table class="grid gz-years" data-testid="gen-yearly">
              <thead><tr><th>Year</th><th class="r">Return</th></tr></thead>
              <tbody>
                <For each={r().analytics.yearly}>{(y) => <tr><td>{y.year}</td><td class="r" classList={{ up: y.ret > 0, down: y.ret < 0 }}>{pct(y.ret, 1)}</td></tr>}</For>
              </tbody>
            </table>
            <For each={r().notes}>{(n) => <div class="dim small">{n}</div>}</For>
          </div>
        )}
      </Show>
    </div>
  );
}
