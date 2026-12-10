// Charts workstation: ranges and intervals, chart types, indicators (computed in Rust), drawing
// tools, compare overlay and a statistics panel. The canvas itself lives in ../charts.
import { For, Show, createEffect, createMemo, createResource, createSignal, onCleanup, untrack } from "solid-js";
import { ChartView } from "../charts/ChartView";
import { StatsPanel } from "../charts/StatsPanel";
import { CHART_TYPES, DRAW_TOOLS, uid, type Bar, type ChartType, type DrawKind, type IndicatorResult } from "../charts/model";
import { clearDrawings, deleteSelected, drawings, loadFor, selected, setTool, tool } from "../charts/state";
import { call } from "../lib/backend";
import type { ChartStats } from "../lib/bindings/ChartStats";
import type { IndicatorInfo } from "../lib/bindings/IndicatorInfo";
import type { IndicatorSpec } from "../lib/bindings/IndicatorSpec";
import { setSymbol, symbol } from "../lib/store";
import { MicButton } from "../components/MicButton";

const DAY = 86400;
/** label, default interval, calendar days back (0 = special: YTD / max). */
const RANGES: [string, string, number][] = [["1D", "5m", 1], ["5D", "15m", 5], ["1M", "1h", 30], ["3M", "1d", 91], ["6M", "1d", 182], ["YTD", "1d", 0], ["1Y", "1d", 365], ["5Y", "1wk", 1826], ["Max", "1mo", 0]];
const INTERVALS = ["1m", "5m", "15m", "1h", "1d", "1wk", "1mo"];
/** Yahoo's history depth per intraday interval, in days. */
const DEPTH: Record<string, number> = { "1m": 7, "5m": 59, "15m": 59, "30m": 59, "1h": 729 };

const ICONS: Record<string, string> = {
  cursor: '<path d="M3 2v11l3-3 2.5 4 1.5-1-2.5-4H11z" fill="currentColor" stroke="none"/>',
  trend: '<path d="M2 13L14 3"/><rect x="1" y="12" width="3" height="3" fill="currentColor"/><rect x="12" y="1" width="3" height="3" fill="currentColor"/>',
  ray: '<path d="M2 12L15 4"/><path d="M12 3l3 1-1 3"/><rect x="1" y="11" width="3" height="3" fill="currentColor"/>',
  hline: '<path d="M1 8h14"/>',
  vline: '<path d="M8 1v14"/>',
  rect: '<rect x="3" y="4" width="10" height="8"/>',
  channel: '<path d="M2 11L13 4M2 15L13 8"/>',
  fib: '<path d="M2 3h12M2 6.5h12M2 10h12M2 13.5h12M3 13L13 3" />',
  fibext: '<path d="M2 3h12M2 6h12M2 12h12M3 14L8 4l3 6" />',
  text: '<path d="M3 3h10M8 3v10M6 13h4"/>',
  measure: '<path d="M2 11l9-9 3 3-9 9z"/><path d="M5 8l1.5 1.5M7 6l1.5 1.5M9 4l1.5 1.5"/>',
};
const Icon = (p: { kind: string }) => <svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.3" innerHTML={ICONS[p.kind]} />;

const PREFS = "beefmaster.chart.prefs.v1";
interface Prefs { range: string; interval: string | null; type: ChartType; log: boolean; stats: boolean; specs: IndicatorSpec[] }
const DEFAULT_PREFS: Prefs = {
  range: "6M", interval: null, type: "candle", log: false, stats: true,
  specs: [{ id: "vol", kind: "volume", params: [20] }, { id: "sma20", kind: "sma", params: [20] }, { id: "sma50", kind: "sma", params: [50] }],
};
const loadPrefs = (): Prefs => {
  try { return { ...DEFAULT_PREFS, ...(JSON.parse(localStorage.getItem(PREFS) ?? "{}") as Partial<Prefs>) }; } catch { return DEFAULT_PREFS; }
};

async function loadBars(sym: string, range: string, interval: string): Promise<Bar[]> {
  const r = RANGES.find((x) => x[0] === range) ?? RANGES[4];
  const end = Math.floor(Date.now() / 1000);
  let days = r[2];
  if (range === "YTD") days = Math.ceil((end - Date.UTC(new Date().getUTCFullYear(), 0, 1) / 1000) / DAY) + 1;
  if (range === "Max") days = 20000;
  // 1D and 5D show whole sessions: fetch a few extra calendar days, then keep the last N sessions.
  const sessions = range === "1D" ? 1 : range === "5D" ? 5 : 0;
  if (sessions) days = sessions === 1 ? 5 : 9;
  days = Math.min(days, DEPTH[interval] ?? 99999);
  const raw = await call<Bar[]>("history", { symbol: sym, start: end - days * DAY, end, interval });
  // Yahoo repeats the live quote as an extra bar inside the current period: keep the later one.
  const gap = interval === "1d" ? 20 * 3600 : interval === "1wk" ? 4 * DAY : interval === "1mo" ? 20 * DAY : 0;
  let bars: Bar[] = [];
  for (const b of raw.sort((a, b) => a.t - b.t)) {
    const last = bars[bars.length - 1];
    if (last && (b.t === last.t || b.t - last.t < gap)) bars[bars.length - 1] = b; else bars.push(b);
  }
  if (sessions && interval !== "1d" && interval !== "1wk" && interval !== "1mo") {
    const keys = [...new Set(bars.map((b) => Math.floor(b.t / DAY)))].slice(-sessions);
    bars = bars.filter((b) => keys.includes(Math.floor(b.t / DAY)));
  }
  return bars;
}

export function Charts() {
  const init = loadPrefs();
  const [input, setInput] = createSignal(symbol());
  const [range, setRange] = createSignal(init.range);
  const [intervalSel, setIntervalSel] = createSignal<string | null>(init.interval);
  const [type, setType] = createSignal<ChartType>(init.type);
  const [log, setLog] = createSignal(init.log);
  const [showStats, setShowStats] = createSignal(init.stats);
  const [specs, setSpecs] = createSignal<IndicatorSpec[]>(init.specs);
  const [error, setError] = createSignal("");
  const [fitTick, setFitTick] = createSignal(0);
  const [menu, setMenu] = createSignal(false);
  const [search, setSearch] = createSignal("");
  const [editing, setEditing] = createSignal<string | null>(null);
  const [cmpInput, setCmpInput] = createSignal("");
  const [cmpSym, setCmpSym] = createSignal("");
  const [results, setResults] = createSignal<IndicatorResult[]>([]);
  const [visible, setVisible] = createSignal<Bar[]>([]);

  const interval = () => intervalSel() ?? RANGES.find((r) => r[0] === range())![1];
  const pickRange = (r: string) => { setRange(r); setIntervalSel(null); };
  const depthNote = () => { const i = interval(), d = DEPTH[i]; return d && (RANGES.find((r) => r[0] === range())![2] > d || range() === "Max" || range() === "5Y") ? `${i} history is limited to ${d} days` : ""; };

  createEffect(() => { try { localStorage.setItem(PREFS, JSON.stringify({ range: range(), interval: intervalSel(), type: type(), log: log(), stats: showStats(), specs: specs() })); } catch { /* storage blocked */ } });
  createEffect(() => loadFor(symbol()));
  createEffect(() => setInput(symbol()));

  const [catalog] = createResource(() => call<IndicatorInfo[]>("chart_indicator_catalog"));
  const info = (kind: string) => catalog()?.find((c) => c.kind === kind);

  const [bars, { refetch }] = createResource(() => ({ s: symbol(), r: range(), i: interval() }), async ({ s, r, i }) => {
    try { setError(""); return await loadBars(s, r, i); }
    catch (e) { setError(e instanceof Error ? e.message : String(e)); return [] as Bar[]; }
  });
  const timer = window.setInterval(() => { if (interval() !== "1d" && interval() !== "1wk" && interval() !== "1mo") void refetch(); }, 60000);
  onCleanup(() => window.clearInterval(timer));
  const data = (): Bar[] => bars.latest ?? [];

  const [cmpBars] = createResource(() => (cmpSym() ? { s: cmpSym(), r: range(), i: interval() } : null), async (k) => {
    try { return await loadBars(k.s, k.r, k.i); } catch (e) { setError(`compare ${k.s}: ${e instanceof Error ? e.message : String(e)}`); return [] as Bar[]; }
  });

  // Indicators are computed in Rust; a sequence number drops stale answers.
  let seq = 0;
  createEffect(() => {
    const b = data(), sp = specs();
    const n = ++seq;
    if (!b.length || !sp.length) { setResults([]); return; }
    call<IndicatorResult[]>("chart_indicators", { bars: b, specs: sp })
      .then((r) => { if (n === seq) setResults(r); })
      .catch((e) => setError(e instanceof Error ? e.message : String(e)));
  });
  const aligned = createMemo(() => results().filter((r) => specs().some((s) => s.id === r.id) && r.series.every((s) => s.values.length === data().length)));

  // Statistics follow the symbol and (debounced) the visible bars.
  const [visKey, setVisKey] = createSignal<Bar[]>([]);
  let vt: number | undefined;
  const onVisible = (b: Bar[]) => { setVisible(b); window.clearTimeout(vt); vt = window.setTimeout(() => setVisKey(untrack(visible)), 400); };
  onCleanup(() => window.clearTimeout(vt));
  const [stats] = createResource(() => (showStats() && visKey().length ? { s: symbol(), v: visKey() } : null), async ({ s, v }) => {
    try { return await call<ChartStats>("chart_stats", { symbol: s, visible: v }); } catch { return null; }
  });

  const addIndicator = (kind: string) => {
    const d = info(kind);
    if (!d) return;
    const id = uid();
    setSpecs([...specs(), { id, kind, params: d.params.map((p) => p.default) }]);
    setMenu(false);
    setSearch("");
  };
  const patchSpec = (id: string, k: number, v: number) => setSpecs(specs().map((s) => (s.id === id ? { ...s, params: Object.assign([...s.params], { [k]: v }) } : s)));
  const remove = (id: string) => { setSpecs(specs().filter((s) => s.id !== id)); if (editing() === id) setEditing(null); };
  const editSpec = () => specs().find((s) => s.id === editing());
  const editResult = () => results().find((r) => r.id === editing());

  const groups = () => {
    const q = search().trim().toLowerCase();
    const list = (catalog() ?? []).filter((c) => !q || c.name.toLowerCase().includes(q) || c.kind.includes(q));
    return ["Trend", "Momentum", "Volatility", "Volume"].map((g) => [g, list.filter((c) => c.group === g)] as const).filter(([, l]) => l.length);
  };

  return (
    <div class="tab charts" data-testid="view-charts">
      <div class="toolbar">
        <input data-testid="chart-symbol" value={input()} onInput={(e) => setInput(e.currentTarget.value)} onKeyDown={(e) => e.key === "Enter" && setSymbol(input().trim().toUpperCase())} />
        <MicButton symbol testid="chart-symbol-mic" />
        <div class="seg" data-testid="range-picker">
          <For each={RANGES}>{([r]) => <button classList={{ on: range() === r }} data-testid={`range-${r}`} data-tip={`Show ${r === "Max" ? "all available history" : r === "YTD" ? "the year to date" : `the last ${r}`}`} onClick={() => pickRange(r)}>{r}</button>}</For>
        </div>
        <div class="seg" data-testid="interval-picker">
          <For each={INTERVALS}>{(i) => <button classList={{ on: interval() === i }} data-testid={`interval-${i}`} data-tip={`Bar size: ${i}`} onClick={() => setIntervalSel(i)}>{i}</button>}</For>
        </div>
        <select data-testid="chart-type" value={type()} onChange={(e) => setType(e.currentTarget.value as ChartType)} data-tip="Chart style">
          <For each={CHART_TYPES}>{([k, label]) => <option value={k}>{label}</option>}</For>
        </select>
        <label class="chk" data-tip="Log scale: equal percent moves take equal height"><input type="checkbox" data-testid="log-toggle" checked={log()} onChange={(e) => setLog(e.currentTarget.checked)} />Log</label>
        <form class="cmp" onSubmit={(e) => { e.preventDefault(); setCmpSym(cmpInput().trim().toUpperCase()); }}>
          <input data-testid="compare-input" placeholder="Compare symbol" value={cmpInput()} onInput={(e) => setCmpInput(e.currentTarget.value)} data-tip="Overlay a second symbol, scaled to start at the same price so the gap shows relative performance in percent (Enter to add)" />
          <Show when={cmpSym()}><button type="button" class="btn" data-testid="compare-clear" onClick={() => { setCmpSym(""); setCmpInput(""); }}>Clear {cmpSym()}</button></Show>
        </form>
        <div class="ind-anchor">
          <button class="btn" data-testid="indicators-btn" onClick={() => setMenu(!menu())} data-tip="Add indicators: moving averages, bands, oscillators, volume studies">Indicators ({specs().length})</button>
          <Show when={menu()}>
            <div class="ind-menu" data-testid="indicator-menu">
              <div class="mic-row"><input data-testid="indicator-search" placeholder="Search indicators" value={search()} onInput={(e) => setSearch(e.currentTarget.value)} /><MicButton testid="indicator-mic" /></div>
              <For each={groups()}>
                {([g, list]) => (
                  <>
                    <h3>{g}</h3>
                    <For each={list}>{(c) => <button class="ind-item" data-testid={`add-${c.kind}`} data-tip={c.about} onClick={() => addIndicator(c.kind)}>{c.name}<span class="dim">{c.overlay ? "on price" : "own pane"}</span></button>}</For>
                  </>
                )}
              </For>
            </div>
          </Show>
        </div>
        <button class="btn" onClick={() => setFitTick(fitTick() + 1)} data-tip="Fit all bars on screen (double-click the chart does the same)">Fit</button>
        <button class="btn" classList={{ on: showStats() }} data-testid="stats-toggle" onClick={() => setShowStats(!showStats())} data-tip="Show or hide the statistics panel">Stats</button>
        <span class="grow" />
        <span class="dim small">{depthNote()}</span>
      </div>
      <Show when={error()}><div class="err">{error()}</div></Show>
      <div class="chart-body">
        <div class="draw-rail" data-testid="draw-tools">
          <For each={DRAW_TOOLS}>{(t) => <button classList={{ on: tool() === t.kind }} data-testid={`tool-${t.kind}`} data-tip={t.tip} aria-label={t.label} onClick={() => setTool(t.kind as DrawKind | "cursor")}><Icon kind={t.kind} /></button>}</For>
          <div class="rail-sep" />
          <button data-testid="draw-delete" disabled={!selected()} data-tip="Delete the selected drawing (or press Delete)" onClick={deleteSelected}>×</button>
          <button data-testid="draw-clear" disabled={!drawings().length} data-tip="Remove every drawing on this symbol" onClick={() => { if (window.confirm(`Remove all ${drawings().length} drawings on ${symbol()}?`)) clearDrawings(); }}>C</button>
          <span class="rail-count dim" data-testid="drawing-count" data-tip="Drawings saved for this symbol">{drawings().length}</span>
        </div>
        <div class="chart-wrap">
          <ChartView symbol={symbol()} bars={data()} fitKey={`${symbol()}|${range()}|${interval()}|${fitTick()}`} type={type()} log={log()} results={aligned()}
            compare={cmpSym() && cmpBars.latest?.length ? { symbol: cmpSym(), bars: cmpBars.latest } : null}
            onVisible={onVisible} onEdit={setEditing} onRemove={remove} />
          <Show when={bars.loading && !data().length}><div class="overlay">loading…</div></Show>
          <Show when={editSpec() && info(editSpec()!.kind)}>
            {(d) => (
              <div class="ind-edit" data-testid="indicator-edit">
                <h3>{d().name}</h3>
                <p class="dim small">{d().about}</p>
                <Show when={editResult()?.error}><div class="err">{editResult()!.error}</div></Show>
                <For each={d().params}>
                  {(p, k) => (
                    <label class="ind-param">{p.name}
                      <input type="number" data-testid={`param-${k()}`} min={p.min} max={p.max} step={p.default < 1 ? 0.01 : 1} value={editSpec()!.params[k()] ?? p.default}
                        onChange={(e) => { const v = Number(e.currentTarget.value); if (Number.isFinite(v)) patchSpec(editing()!, k(), v); }} />
                    </label>
                  )}
                </For>
                <div class="ind-edit-btns">
                  <button class="btn" onClick={() => remove(editing()!)}>Remove</button>
                  <button class="btn primary" data-testid="indicator-edit-close" onClick={() => setEditing(null)}>Done</button>
                </div>
              </div>
            )}
          </Show>
        </div>
        <Show when={showStats()}>
          <StatsPanel symbol={symbol()} stats={stats.latest ?? null} loading={stats.loading} error="" />
        </Show>
      </div>
    </div>
  );
}
