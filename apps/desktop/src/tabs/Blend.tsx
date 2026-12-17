// Blend: behavior trees agents follow. IF nodes branch on daily-bar conditions, PROMPT nodes
// carry instructions the agent applies with judgment, ACTION nodes decide (buy to a weight,
// sell, hold). The first action reached wins; a branch without one falls through. A blend can
// be checked on today's bars, backtested, followed by agents and given a share of a pool.
// ALLOCATE nodes make an "allocating blend": read once on one regime symbol, the first ALLOCATE
// reached splits the capital across whole catalog strategies (the rest is cash). The Search
// view builds and ranks such blends, in-sample vs out-of-sample.
import { For, Show, createEffect, createMemo, createSignal, on, onMount } from "solid-js";
import { createStore, produce, reconcile } from "solid-js/store";
import { AgentSprite } from "../components/AgentSprite";
import { ask, choose } from "../components/Confirm";
import { LineChart } from "../components/SvgCharts";
import { BlendBoard } from "./BlendBoard";
import { BlendHistory } from "./BlendHistory";
import { BlendZoo } from "./BlendZoo";
import { AllocateOptions } from "./blend/AllocateOptions";
import { GuardToggle } from "./blend/GuardToggle";
import "./blend/crash.css";
import { WalkForward } from "./blend/WalkForward";
import { call } from "../lib/backend";
import { dateStr, dayTs, num, pct, pnlClass, usd } from "../lib/fmt";
import { agents, blendDraft, blendTarget, blends, catalog, loadBlends, loadCatalog, poolLabel, poolMixes, refresh, setBlendDraft, setBlendTarget, setTab } from "../lib/store";
import type { Act } from "../lib/bindings/Act";
import type { Blend } from "../lib/bindings/Blend";
import type { BlendHistory as History } from "../lib/bindings/BlendHistory";
import type { Candidate } from "../lib/bindings/Candidate";
import type { Metrics as SMetrics } from "../lib/bindings/Metrics";
import type { Score } from "../lib/bindings/Score";
import type { SearchResult } from "../lib/bindings/SearchResult";
import type { SleeveSpec } from "../lib/bindings/SleeveSpec";
import type { Node } from "../lib/bindings/Node";
import type { Op } from "../lib/bindings/Op";
import type { Operand } from "../lib/bindings/Operand";
import type { Src } from "../lib/bindings/Src";
import type { Trace } from "../lib/bindings/Trace";
import type { TrackSummary } from "../lib/bindings/TrackSummary";
import type { BacktestResult, Metrics } from "../lib/types";

type IfNode = Extract<Node, { kind: "if" }>;
type PromptNode = Extract<Node, { kind: "prompt" }>;
type ActionNode = Extract<Node, { kind: "action" }>;
type AllocNode = Extract<Node, { kind: "allocate" }>;
type Kind = Node["kind"];
type At = (b: Blend) => Node[];
/** Size range of the survivor pool template (`blend_templates`). */
type PoolRange = { min: number; max: number; default: number };

const SRC: [Src, string, boolean][] = [
  ["price", "Price", false], ["sma", "SMA", true], ["ema", "EMA", true], ["rsi", "RSI", true],
  ["ret", "Return %", true], ["high", "N-day high", true], ["low", "N-day low", true],
  ["atr", "ATR %", true], ["vix", "VIX", false], ["value", "Value", false],
];
/** Market-condition operands: label, has a lookback, help, lookback set when picked. Series
 *  they read load as optional data; a missing one makes the condition NO (the trace says so). */
const SIGNALS: [Src, string, boolean, string, number][] = [
  ["vix_term", "VIX / VIX3M", false, "Spot VIX over 3-month VIX (reads ^VIX, ^VIX3M). Below 1 = calm contango, above 1 = acute fear.", 1],
  ["credit", "Credit HYG/IEF %", true, "High-yield over Treasuries vs its own N-day average, % (reads HYG, IEF). Above 0 = credit taking risk.", 50],
  ["breadth", "Breadth RSP/SPY %", true, "Equal-weight over cap-weight S&P 500 vs its own N-day average, % (reads RSP, SPY). Above 0 = broad rally.", 50],
  ["curve", "Yield curve 10y-3m", false, "10-year minus 13-week T-bill yield, percentage points (reads ^TNX, ^IRX). Below 0 = inverted.", 1],
  ["trend_atr", "Trend in ATRs", true, "Price minus its N-day SMA, in 14-day ATRs. Above 1 = firm uptrend, below -1 = firm downtrend.", 50],
  ["vol_pct", "Vol percentile", true, "Today's N-day realized volatility ranked against the last 252 days, 0-100. Above 80 = turbulent.", 20],
  ["drawdown", "Drawdown %", true, "Percent below the highest close of the last N days. 0 = new high, 20 = bear market.", 252],
  ["risk_score", "Risk-on score 0-4", true, "Counts: price above its N-day SMA, VIX below VIX3M, credit and breadth above their 50-day averages (reads ^VIX, ^VIX3M, HYG, IEF, RSP, SPY).", 200],
];
const signal = (src: Src) => SIGNALS.find((x) => x[0] === src);
const OPS: [Op, string][] = [["gt", ">"], ["lt", "<"], ["cross_above", "crosses above"], ["cross_below", "crosses below"]];
const ACTS: [Act, string][] = [["buy", "BUY"], ["sell", "SELL"], ["hold", "HOLD"]];
const METRICS: [keyof Metrics, string, (v: number) => string][] = [
  ["total_return", "Total return", (v) => pct(v)], ["cagr", "CAGR", (v) => pct(v)], ["sharpe", "Sharpe", (v) => num(v)],
  ["max_drawdown", "Max drawdown", (v) => pct(v)], ["exposure", "Exposure", (v) => pct(v)], ["trades", "Trades", (v) => num(v, 0)],
];

let seq = 0;
const newId = () => `n${Date.now().toString(36)}${(seq++).toString(36)}`;
function fresh(kind: Kind): Node {
  if (kind === "if") return { kind, id: newId(), cond: { left: { src: "price", period: 20, value: 0 }, op: "gt", right: { src: "sma", period: 50, value: 0 } }, then: [], otherwise: [] };
  if (kind === "prompt") return { kind, id: newId(), text: "Check today's news before acting.", children: [] };
  if (kind === "allocate") return { kind, id: newId(), sleeves: [{ strategy: "buy_hold", symbols: ["QQQ"], params: {}, weight: 0.5 }], note: "" };
  return { kind, id: newId(), act: "hold", weight: 0.5, note: "" };
}
const blank = (): Blend => ({ id: "", name: "New blend", description: "", symbols: ["SPY"], nodes: [fresh("if")], updated: 0 });
const plain = <T,>(x: T): T => JSON.parse(JSON.stringify(x));
const fmtNum = (v: number) => (Math.abs(v) >= 100 ? v.toFixed(1) : v.toFixed(2));
/** `covered_call on QQQ (delta=0.30)`, as the backend labels a sleeve. */
function sleeveLabel(s: SleeveSpec): string {
  let out = s.strategy;
  if (s.symbols.length) out += ` on ${s.symbols.slice(0, 4).join(",")}${s.symbols.length > 4 ? ` +${s.symbols.length - 4}` : ""}`;
  const p = Object.entries(s.params);
  if (p.length) out += ` (${p.map(([k, v]) => `${k}=${fmtNum(v)}`).join(", ")})`;
  return out;
}
/** `ALLOCATE 60% x; 40% cash`. */
function allocText(list: SleeveSpec[]): string {
  const parts = list.map((s) => `${(s.weight * 100).toFixed(0)}% ${sleeveLabel(s)}`);
  const cash = 1 - list.reduce((a, s) => a + s.weight, 0);
  if (cash > 0.005) parts.push(`${(cash * 100).toFixed(0)}% cash`);
  return parts.length ? `ALLOCATE ${parts.join("; ")}` : "ALLOCATE all cash";
}
const paramText = (p: Record<string, number>) => Object.entries(p).map(([k, v]) => `${k}=${v}`).join(", ");
function parseParams(t: string): Record<string, number> | null {
  const out: Record<string, number> = {};
  for (const part of t.split(/[,;\s]+/).filter(Boolean)) {
    const [k, v] = part.split("=");
    const n = Number(v);
    if (!k || v == null || v === "" || !Number.isFinite(n)) return null;
    out[k.trim()] = n;
  }
  return out;
}
const isAllocator = (list: Node[]): boolean =>
  list.some((n) => n.kind === "allocate" || (n.kind === "if" ? isAllocator(n.then) || isAllocator(n.otherwise) : n.kind === "prompt" ? isAllocator(n.children) : false));
const SCORES: [Score, string][] = [["aggressive", "Aggressive (Sharpe + CAGR)"], ["sharpe", "Sharpe"], ["cagr", "CAGR"]];

/** Distinct strategies (catalog id, symbols and parameters) the tree's ALLOCATE nodes hold. */
function strategyCount(list: Node[], seen: Set<string> = new Set()): number {
  for (const n of list) {
    if (n.kind === "allocate") for (const x of n.sleeves) seen.add(JSON.stringify([x.strategy, x.symbols, Object.entries(x.params).sort()]));
    else if (n.kind === "if") { strategyCount(n.then, seen); strategyCount(n.otherwise, seen); }
    else if (n.kind === "prompt") strategyCount(n.children, seen);
  }
  return seen.size;
}

function find(list: Node[], id: string): Node | undefined {
  for (const n of list) {
    if (n.id === id) return n;
    const sub = n.kind === "if" ? find(n.then, id) ?? find(n.otherwise, id) : n.kind === "prompt" ? find(n.children, id) : undefined;
    if (sub) return sub;
  }
  return undefined;
}
const count = (list: Node[]): number =>
  list.reduce((k, n) => k + 1 + (n.kind === "if" ? count(n.then) + count(n.otherwise) : n.kind === "prompt" ? count(n.children) : 0), 0);

export function BlendTab() {
  const [draft, setDraft] = createStore<Blend>(blank());
  const [savedJson, setSavedJson] = createSignal("");
  const [error, setError] = createSignal("");
  const [traces, setTraces] = createSignal<Trace[]>([]);
  const [traceSym, setTraceSym] = createSignal("");
  const [checking, setChecking] = createSignal(false);
  const [result, setResult] = createSignal<BacktestResult | null>(null);
  /** Distinct strategies the backtested draft held (for "N effective bets of M"). */
  const [btSleeves, setBtSleeves] = createSignal(0);
  const [btBusy, setBtBusy] = createSignal(false);
  const [btStart, setBtStart] = createSignal(dateStr(Date.now() / 1000 - 5 * 365 * 86400));
  const [btCash, setBtCash] = createSignal(100000);
  const [symText, setSymText] = createSignal("SPY");
  // Allocating blends: templates, put-strategy tags and the blend search.
  const [templates, setTemplates] = createSignal<Blend[]>([]);
  const [puts, setPuts] = createSignal<string[]>([]);
  // Survivor pool template: size range from `blend_templates`, built by `blend_survivor_pool`.
  const [poolRange, setPoolRange] = createSignal<PoolRange | null>(null);
  const [poolN, setPoolN] = createSignal(30);
  const [view, setView] = createSignal<"tree" | "search" | "history" | "zoo" | "board">("tree");
  // Backtest history: runs per blend id, and the blend the History view opens on.
  const [runCount, setRunCount] = createSignal<Record<string, number>>({});
  const [histFocus, setHistFocus] = createSignal<string | null>(null);
  const loadRunCounts = () =>
    call<History>("blend_history").then((h) => setRunCount(Object.fromEntries(h.blends.map((b) => [b.blend_id, b.runs])))).catch(() => {});
  const openHistory = (id: string | null) => { setHistFocus(id); setView("history"); };
  const [srScore, setSrScore] = createSignal<Score>("aggressive");
  const [srMax, setSrMax] = createSignal(3);
  const [srPuts, setSrPuts] = createSignal(false);
  const [srWeights, setSrWeights] = createSignal(false);
  const [srFamily, setSrFamily] = createSignal(false);
  const [srRegime, setSrRegime] = createSignal("SPY");
  const [srWf, setSrWf] = createSignal(false);
  const [srSignals, setSrSignals] = createSignal(false);
  const [srCaps, setSrCaps] = createSignal(false);
  const [srDefensive, setSrDefensive] = createSignal(1);
  const [srCore, setSrCore] = createSignal(false);
  const [srDedup, setSrDedup] = createSignal(false);
  /** Crash filter: drop top candidates whose worst synthetic scenario's median drawdown is deeper (percent; 0 = off). */
  const [srStressDd, setSrStressDd] = createSignal(0);
  const [srBusy, setSrBusy] = createSignal(false);
  const [srError, setSrError] = createSignal("");
  const [found, setFound] = createSignal<SearchResult | null>(null);
  const isPut = (id: string) => puts().includes(id);
  const allocator = () => isAllocator(draft.nodes);

  const dirty = () => JSON.stringify(plain(draft)) !== savedJson();
  const edit = (f: (b: Blend) => void) => setDraft(produce(f));
  const editNode = (id: string, f: (n: Node) => void) => edit((b) => { const n = find(b.nodes, id); if (n) f(n); });
  const editList = (at: At, f: (l: Node[]) => void) => edit((b) => f(at(b)));

  /** Open a saved blend, or (`saved` false) an unsaved draft such as a template or a search result. */
  const open = (b: Blend | null, saved = true) => {
    const next = b ? plain(b) : blank();
    if (!saved) next.id = "";
    setDraft(reconcile(next));
    setSymText(next.symbols.join(", "));
    setSavedJson(b && saved ? JSON.stringify(plain(draft)) : "");
    setError(""); setResult(null); setTraces([]); setView("tree");
    if (b) void check();
  };
  onMount(async () => {
    void loadCatalog();
    void call<{ templates: Blend[]; puts: string[]; survivor_pool?: PoolRange }>("blend_templates").then((k) => {
      setTemplates(k.templates); setPuts(k.puts);
      if (k.survivor_pool) { setPoolRange(k.survivor_pool); setPoolN(k.survivor_pool.default); }
    }).catch(() => {});
    await loadBlends();
    void loadRunCounts();
    const want = blendTarget();
    setBlendTarget(null);
    if (blendDraft()) openDraft();
    else open(blends().find((b) => b.id === want) ?? blends()[0] ?? null);
  });
  createEffect(on(blendTarget, (id) => { if (id) { setBlendTarget(null); const b = blends().find((x) => x.id === id); if (b) open(b); } }, { defer: true }));
  /** A draft handed over from another tab (a Library sheet): open it unsaved. */
  const openDraft = () => {
    const d = blendDraft();
    if (!d) return;
    setBlendDraft(null);
    open(d.blend, false);
    if (d.start) setBtStart(d.start);
  };
  createEffect(on(blendDraft, (d) => { if (d) openDraft(); }, { defer: true }));

  const setSymbols = (v: string) => { setSymText(v); edit((b) => { b.symbols = v.split(/[\s,]+/).map((s) => s.trim().toUpperCase()).filter(Boolean); }); };

  /** Open the survivor pool template at the chosen size as an unsaved draft. */
  const openPool = async () => {
    setError("");
    try { open(await call<Blend>("blend_survivor_pool", { n: poolN() }), false); } catch (e) { setError(String(e)); }
  };

  /** Symbols or tree differ from the saved blend: saving ends its forward track (a rename keeps it). */
  const endsTrack = () => {
    if (!draft.id || !savedJson()) return false;
    const was = JSON.parse(savedJson()) as Blend, now = plain(draft);
    return JSON.stringify([was.symbols, was.nodes]) !== JSON.stringify([now.symbols, now.nodes]);
  };
  const save = async () => {
    setError("");
    let blend = plain(draft);
    if (endsTrack()) {
      const t = await call<TrackSummary[]>("blend_tracks").then((l) => l.find((x) => x.blend_id === draft.id && x.open) ?? null).catch(() => null);
      if (t && t.days > 0) {
        const a = await choose(`Save ${draft.name}?`, `Saving this edit ends its forward paper track: ${t.days} close${t.days === 1 ? "" : "s"} since ${t.start_date}. A new track starts from zero. The old one stays in History. A copy keeps the track and saves the edit as a new blend.`, "End track and save", "Save as a copy");
        if (a === null) return;
        if (a === "alt") blend = { ...blend, id: "", name: `${blend.name} (copy)`.slice(0, 60) };
      }
    }
    try {
      const b = await call<Blend>("save_blend", { blend });
      await loadBlends();
      void loadRunCounts();
      open(b);
    } catch (e) { setError(String(e)); }
  };
  const remove = async () => {
    if (!draft.id) { open(blends()[0] ?? null); return; }
    if (!(await ask(`Delete ${draft.name}?`, "The blend is removed for good. Agents must stop following it and pools must drop it first. Its forward paper track ends. Its backtest history and the track's closes are kept (see History)."))) return;
    try {
      await call("delete_blend", { id: draft.id });
      await loadBlends();
      open(blends()[0] ?? null);
    } catch (e) { setError(String(e)); }
  };
  const check = async () => {
    setChecking(true); setError("");
    try {
      const t = await call<Trace[]>("blend_eval", { blend: plain(draft) });
      setTraces(t);
      if (!t.some((x) => x.symbol === traceSym())) setTraceSym(t[0]?.symbol ?? "");
    } catch (e) { setError(String(e)); setTraces([]); }
    setChecking(false);
  };
  /** The search panel's settings, shared by the plain search and the walk-forward. */
  const searchSpec = () => ({
    request: { start: dayTs(btStart()), initial_cash: btCash() }, regime: srRegime().trim().toUpperCase() || "SPY", max_sleeves: srMax(), score: srScore(), allow_puts: srPuts(), weightings: [...(srWeights() ? ["equal", "inverse_vol", "momentum"] : ["equal"]), ...(srFamily() ? ["family"] : [])],
    ...(srSignals() ? { filter_sets: [[], ["credit"], ["vix_term", "credit", "breadth"]], three_state: true } : {}),
    ...(srCaps() ? { caps: { max_per_symbol: 0.25, max_per_sector: 0.4 } } : {}),
    max_defensive: srDefensive(),
    ...(srCore() ? { core_shares: [0.5, 0.6, 0.7] } : {}),
    ...(srStressDd() > 0 ? { max_stress_dd: srStressDd() / 100 } : {}),
    ...(srDedup() ? { dedup_corr: 0.7 } : {}),
  });
  const search = async () => {
    setSrBusy(true); setSrError("");
    try {
      setFound(await call<SearchResult>("blend_search", { spec: searchSpec() }));
    } catch (e) { setSrError(String(e)); setFound(null); }
    setSrBusy(false);
  };
  /** Save a found blend and open it (throws on failure). */
  const saveFound = async (found: Blend) => {
    const b = await call<Blend>("save_blend", { blend: plain(found) });
    await loadBlends();
    void loadRunCounts();
    open(b);
  };
  const saveCandidate = async (c: Candidate) => {
    setSrError("");
    try { await saveFound(c.blend); } catch (e) { setSrError(String(e)); }
  };
  const backtest = async () => {
    setBtBusy(true); setError("");
    try {
      const b = plain(draft);
      const r = await call<BacktestResult>("backtest_blend", { blend: b, request: { start: dayTs(btStart()), initial_cash: btCash() } });
      setBtSleeves(strategyCount(b.nodes));
      setResult(r);
      void loadRunCounts();
    } catch (e) { setError(String(e)); setResult(null); }
    setBtBusy(false);
  };

  const trace = () => traces().find((t) => t.symbol === traceSym());
  // IF ids on the path, in order, line up with the trace's facts.
  const facts = createMemo(() => {
    const t = trace(); const m = new Map<string, string>();
    if (!t) return m;
    let k = 0;
    for (const id of t.path) if (find(draft.nodes, id)?.kind === "if") m.set(id, t.facts[k++] ?? "");
    return m;
  });
  const followers = () => agents().filter((a) => draft.id && a.blend === draft.id);
  const others = () => agents().filter((a) => !draft.id || a.blend !== draft.id);
  const mixes = () => poolMixes().flatMap((m) => m.sleeves.filter((s) => s.kind === "blend" && s.id === draft.id).map((s) => ({ pool: m.pool, pct: s.pct })));
  const follow = async (agent: string, blend: string) => {
    try { await call("update_agent", { id: agent, patch: { blend } }); await refresh(); } catch (e) { setError(String(e)); }
  };
  const series = () => {
    const r = result(); if (!r) return [];
    return [
      { name: draft.name, color: "var(--coral)", xs: r.t, ys: r.equity },
      { name: `Buy & hold ${r.benchmark_symbol}`, color: "var(--dim)", xs: r.t, ys: r.benchmark, dash: "4 3" },
    ];
  };

  // ------------------------------------------------------------------ tree views
  const OperandEd = (p: { o: Operand; set: (f: (o: Operand) => void) => void; tid: string }) => {
    const hasPeriod = () => (SRC.find((s) => s[0] === p.o.src) ?? signal(p.o.src))?.[2];
    return (
      <span class="bl-operand">
        <select value={p.o.src} data-testid={`${p.tid}-src`} data-tip={signal(p.o.src)?.[3]}
          onChange={(e) => { const v = e.currentTarget.value as Src; const sig = signal(v); p.set((o) => { o.src = v; if (sig) o.period = sig[4]; }); }}>
          <For each={SRC}>{([v, l]) => <option value={v} selected={v === p.o.src}>{l}</option>}</For>
          <optgroup label="Market signals">
            <For each={SIGNALS}>{([v, l, , help]) => <option value={v} selected={v === p.o.src} title={help}>{l}</option>}</For>
          </optgroup>
        </select>
        <Show when={hasPeriod()}>
          <input type="number" min={1} max={400} class="bl-num" value={p.o.period} data-tip="Lookback in daily bars" data-testid={`${p.tid}-period`}
            onInput={(e) => { const v = Math.round(Number(e.currentTarget.value)); if (v > 0) p.set((o) => { o.period = v; }); }} />
        </Show>
        <Show when={p.o.src === "value"}>
          <input type="number" step="any" class="bl-num" value={p.o.value} data-testid={`${p.tid}-value`}
            onInput={(e) => { const v = Number(e.currentTarget.value); if (Number.isFinite(v)) p.set((o) => { o.value = v; }); }} />
        </Show>
      </span>
    );
  };

  const Tools = (p: { at: At; i: number; len: number; id: string }) => (
    <span class="bl-tools">
      <button class="icon-btn" disabled={p.i === 0} data-tip="Move up" onClick={() => editList(p.at, (l) => { [l[p.i - 1], l[p.i]] = [l[p.i], l[p.i - 1]]; })}>↑</button>
      <button class="icon-btn" disabled={p.i === p.len - 1} data-tip="Move down" onClick={() => editList(p.at, (l) => { [l[p.i + 1], l[p.i]] = [l[p.i], l[p.i + 1]]; })}>↓</button>
      <button class="icon-btn" data-tip="Delete this node and its branches" data-testid={`bl-del-${p.id}`} onClick={() => editList(p.at, (l) => { l.splice(p.i, 1); })}>✕</button>
    </span>
  );

  const AddBar = (p: { at: At; tid: string }) => (
    <div class="bl-add" data-testid={p.tid}>
      <button class="btn" data-tip="Branch on a condition" onClick={() => editList(p.at, (l) => { l.push(fresh("if")); })}>+ If</button>
      <button class="btn" data-tip="An instruction the agent applies with judgment" onClick={() => editList(p.at, (l) => { l.push(fresh("prompt")); })}>+ Prompt</button>
      <button class="btn" data-tip="The decision: buy to a weight, sell or hold" onClick={() => editList(p.at, (l) => { l.push(fresh("action")); })}>+ Action</button>
      <button class="btn" data-tip="Split the capital across whole catalog strategies (the rest is cash); the blend then reads its conditions on one regime symbol" data-testid={`${p.tid}-alloc`} onClick={() => editList(p.at, (l) => { l.push(fresh("allocate")); })}>+ Allocate</button>
    </div>
  );

  const List = (p: { list: Node[]; at: At; tid: string }) => (
    <div class="bl-list">
      <For each={p.list}>{(n, i) => <NodeView n={n} at={p.at} i={i()} len={p.list.length} />}</For>
      <AddBar at={p.at} tid={p.tid} />
    </div>
  );

  /** One strategy of an ALLOCATE node: catalog id, symbols, parameter overrides, share. */
  const SleeveRow = (p: { s: SleeveSpec; k: number; nid: string }) => {
    const set = (f: (s: SleeveSpec) => void) => editNode(p.nid, (x) => { const s = (x as AllocNode).sleeves[p.k]; if (s) f(s); });
    const [bad, setBad] = createSignal(false);
    const info = () => catalog().find((c) => c.id === p.s.strategy);
    const tid = `bl-${p.nid}-s${p.k}`;
    return (
      <div class="bl-row bl-sleeve" data-testid={tid}>
        <select value={p.s.strategy} data-testid={`${tid}-strategy`} onChange={(e) => set((s) => { s.strategy = e.currentTarget.value; s.symbols = []; s.params = {}; })}>
          <Show when={!info()}><option value={p.s.strategy} selected>{p.s.strategy}</option></Show>
          <For each={catalog()}>{(c) => <option value={c.id} selected={c.id === p.s.strategy}>{c.name}{isPut(c.id) ? " [puts]" : ""}</option>}</For>
        </select>
        <Show when={isPut(p.s.strategy)}><span class="bl-puts" data-tip="This strategy buys or sells puts">puts</span></Show>
        <input class="bl-ssyms" placeholder={info()?.required_symbols.join(", ") ?? "symbols"} value={p.s.symbols.join(", ")} data-tip="Symbols it trades (empty = the strategy's defaults)" data-testid={`${tid}-symbols`}
          onChange={(e) => { const v = e.currentTarget.value.split(/[\s,]+/).map((x) => x.trim().toUpperCase()).filter(Boolean); set((s) => { s.symbols = v; }); }} />
        <input class="bl-sparams" placeholder="params key=value" value={paramText(p.s.params)} classList={{ bad: bad() }} data-tip={`Parameter overrides, key=value${info()?.params.length ? ` (${info()!.params.map((x) => x.key).join(", ")})` : ""}`} data-testid={`${tid}-params`}
          onChange={(e) => { const v = parseParams(e.currentTarget.value); setBad(!v); if (v) set((s) => { s.params = v; }); }} />
        <GuardToggle strategy={p.s.strategy} params={p.s.params} tid={tid} set={(v) => { setBad(false); set((s) => { s.params = v; }); }} />
        <input type="number" min={1} max={100} step={5} class="bl-num" value={Math.round(p.s.weight * 100)} data-tip="Share of the blend's capital" data-testid={`${tid}-weight`}
          onInput={(e) => { const v = Number(e.currentTarget.value); if (v > 0 && v <= 100) set((s) => { s.weight = v / 100; }); }} />
        <span class="dim">%</span>
        <button class="icon-btn" data-tip="Remove this strategy" onClick={() => editNode(p.nid, (x) => { (x as AllocNode).sleeves.splice(p.k, 1); })}>✕</button>
      </div>
    );
  };

  const NodeView = (p: { n: Node; at: At; i: number; len: number }) => {
    const id = p.n.id;
    const cls = () => ({ "on-path": !!trace()?.path.includes(id), decided: trace()?.action === id });
    const sub = (f: (n: IfNode) => Node[]): At => (b) => f(find(b.nodes, id) as IfNode);
    const kids: At = (b) => (find(b.nodes, id) as PromptNode).children;
    return (
      <div class={`bl-node bl-${p.n.kind}`} classList={cls()} data-testid={`bl-node-${id}`}>
        <Show when={p.n.kind === "if" ? (p.n as IfNode) : null}>
          {(n) => (
            <>
              <div class="bl-row">
                <span class="bl-kind">IF</span>
                <OperandEd o={n().cond.left} tid={`bl-${id}-l`} set={(f) => editNode(id, (x) => f((x as IfNode).cond.left))} />
                <select value={n().cond.op} data-testid={`bl-${id}-op`} onChange={(e) => editNode(id, (x) => { (x as IfNode).cond.op = e.currentTarget.value as Op; })}>
                  <For each={OPS}>{([v, l]) => <option value={v} selected={v === n().cond.op}>{l}</option>}</For>
                </select>
                <OperandEd o={n().cond.right} tid={`bl-${id}-r`} set={(f) => editNode(id, (x) => f((x as IfNode).cond.right))} />
                <Tools at={p.at} i={p.i} len={p.len} id={id} />
              </div>
              <Show when={facts().get(id)}><div class="bl-fact" data-testid={`bl-fact-${id}`}>{facts().get(id)}</div></Show>
              <div class="bl-branch"><span class="bl-blabel yes">YES</span><List list={n().then} at={sub((x) => x.then)} tid={`bl-add-${id}-yes`} /></div>
              <div class="bl-branch"><span class="bl-blabel no">NO</span><List list={n().otherwise} at={sub((x) => x.otherwise)} tid={`bl-add-${id}-no`} /></div>
            </>
          )}
        </Show>
        <Show when={p.n.kind === "prompt" ? (p.n as PromptNode) : null}>
          {(n) => (
            <>
              <div class="bl-row">
                <span class="bl-kind">PROMPT</span>
                <span class="dim small grow">the agent applies this with judgment; backtests follow the branch below as written</span>
                <Tools at={p.at} i={p.i} len={p.len} id={id} />
              </div>
              <textarea rows={2} maxLength={2000} value={n().text} data-testid={`bl-${id}-text`} onInput={(e) => editNode(id, (x) => { (x as PromptNode).text = e.currentTarget.value; })} />
              <div class="bl-branch"><span class="bl-blabel">THEN</span><List list={n().children} at={kids} tid={`bl-add-${id}-then`} /></div>
            </>
          )}
        </Show>
        <Show when={p.n.kind === "action" ? (p.n as ActionNode) : null}>
          {(n) => (
            <div class="bl-row">
              <select class={`bl-act ${n().act}`} value={n().act} data-testid={`bl-${id}-act`} onChange={(e) => editNode(id, (x) => { (x as ActionNode).act = e.currentTarget.value as Act; })}>
                <For each={ACTS}>{([v, l]) => <option value={v} selected={v === n().act}>{l}</option>}</For>
              </select>
              <Show when={n().act === "buy"}>
                <span class="dim">to</span>
                <input type="number" min={0} max={100} step={5} class="bl-num" value={Math.round(n().weight * 100)} data-testid={`bl-${id}-weight`}
                  onInput={(e) => { const v = Number(e.currentTarget.value); if (v >= 0 && v <= 100) editNode(id, (x) => { (x as ActionNode).weight = v / 100; }); }} />
                <span class="dim">% weight</span>
              </Show>
              <Show when={n().act === "sell"}><span class="dim">to flat</span></Show>
              <Show when={n().act === "hold"}><span class="dim">keep the position</span></Show>
              <input class="bl-note grow" placeholder="note (why)" maxLength={300} value={n().note} onInput={(e) => editNode(id, (x) => { (x as ActionNode).note = e.currentTarget.value; })} />
              <Show when={trace()?.action === id}><span class="bl-here">today</span></Show>
              <Tools at={p.at} i={p.i} len={p.len} id={id} />
            </div>
          )}
        </Show>
        <Show when={p.n.kind === "allocate" ? (p.n as AllocNode) : null}>
          {(n) => {
            const total = () => n().sleeves.reduce((a, s) => a + s.weight, 0);
            return (
              <>
                <div class="bl-row">
                  <span class="bl-kind bl-alloc-kind">ALLOCATE</span>
                  <span class="dim small" classList={{ down: total() > 1.0000001 }} data-testid={`bl-${id}-total`}>{pct(total(), 0)} to strategies · {pct(Math.max(0, 1 - total()), 0)} cash</span>
                  <input class="bl-note grow" placeholder="note (why)" maxLength={300} value={n().note} onInput={(e) => editNode(id, (x) => { (x as AllocNode).note = e.currentTarget.value; })} />
                  <Show when={trace()?.action === id}><span class="bl-here">today</span></Show>
                  <Tools at={p.at} i={p.i} len={p.len} id={id} />
                </div>
                <For each={n().sleeves}>{(s, k) => <SleeveRow s={s} k={k()} nid={id} />}</For>
                <div class="bl-add">
                  <button class="btn" data-testid={`bl-${id}-add-sleeve`} disabled={n().sleeves.length >= (n().sleeves.every((x) => /^gen_\d+$/.test(x.strategy)) ? (poolRange()?.max ?? 12) : 12)} onClick={() => editNode(id, (x) => { (x as AllocNode).sleeves.push({ strategy: "buy_hold", symbols: [], params: {}, weight: Math.max(0.05, Math.min(0.5, 1 - total())) }); })}>+ Strategy</button>
                </div>
                <AllocateOptions node={n()} nodes={draft.nodes} tid={`bl-${id}`} edit={(f) => editNode(id, (x) => f(x as AllocNode))} />
              </>
            );
          }}
        </Show>
      </div>
    );
  };

  return (
    <div class="tab blend" data-testid="view-blend">
      <section class="pane bl-side">
        <h3>Blends <div class="grow" /><button class="btn" data-testid="blend-new" onClick={() => open(null)}>+ New</button></h3>
        <div class="bl-side-tools">
          <select data-testid="blend-template" onChange={(e) => { const k = Number(e.currentTarget.value); e.currentTarget.value = ""; const t = templates()[k]; if (t) open(t, false); }}>
            <option value="">+ From an allocator template…</option>
            <For each={templates()}>{(t, k) => <option value={k()}>{t.name}</option>}</For>
          </select>
          <button class="btn" classList={{ sel: view() === "search" }} data-testid="blend-search-open" data-tip="Build and rank allocating blends out of catalog strategies" onClick={() => setView(view() === "search" ? "tree" : "search")}>Search</button>
          <button class="btn" classList={{ sel: view() === "history" }} data-testid="blend-history-open" data-tip="Every backtest of every blend, deleted ones included" onClick={() => (view() === "history" ? setView("tree") : openHistory(draft.id || null))}>History</button>
          <button class="btn" classList={{ sel: view() === "zoo" }} data-testid="blend-zoo-open" data-tip="The lab's leaderboard of every strategy it tested: pick rows and build a blend" onClick={() => setView(view() === "zoo" ? "tree" : "zoo")}>Zoo</button>
          <button class="btn" classList={{ sel: view() === "board" }} data-testid="blend-board-open" data-tip="Every saved blend side by side: backtest, out-of-sample Sharpe, crash test, forward track, flags and verdict" onClick={() => setView(view() === "board" ? "tree" : "board")}>Leaderboard</button>
        </div>
        <Show when={poolRange()}>
          {(r) => (
            <div class="bl-side-tools bl-pool" data-tip="Equal money in the top N survivors of the lab's synthetic screen, always on, rebalanced monthly. Synthetic results only.">
              <span class="dim small">Survivor pool</span>
              <input type="number" data-testid="blend-pool-n" min={r().min} max={r().max} step={1} value={poolN()}
                onChange={(e) => { const v = Math.round(Number(e.currentTarget.value)); const n = Number.isFinite(v) ? Math.min(r().max, Math.max(r().min, v)) : poolN(); setPoolN(n); e.currentTarget.value = String(n); }} />
              <span class="dim small">of {r().min}-{r().max}</span>
              <button class="btn" data-testid="blend-pool-open" onClick={() => void openPool()}>Open</button>
            </div>
          )}
        </Show>
        <div class="bl-items" data-testid="blend-list">
          <For each={blends()}>
            {(b) => {
              const n = () => agents().filter((a) => a.blend === b.id).length;
              return (
                <button class="bl-item" classList={{ sel: b.id === draft.id }} data-testid={`blend-${b.id}`} onClick={() => open(b)}>
                  <b>{b.name}</b>
                  <span class="dim small">{b.symbols.join(", ")} · {count(b.nodes)} nodes{n() ? ` · ${n()} agent${n() > 1 ? "s" : ""}` : ""}</span>
                </button>
              );
            }}
          </For>
          <Show when={!draft.id}><div class="bl-item sel"><b>{draft.name}</b><span class="dim small">unsaved</span></div></Show>
        </div>
        <p class="dim small bl-help">
          Walk top to bottom for each symbol. <b>IF</b> branches on daily bars, <b>PROMPT</b> tells the agent what to weigh,
          <b> ACTION</b> decides. The first action reached wins; a branch without one falls through to the next node.
          <b> ALLOCATE</b> splits the capital across whole strategies instead: such a blend reads its conditions once, on one regime symbol.
        </p>
      </section>

      <Show when={view() === "search"}>
        <section class="pane bl-main bl-search" data-testid="blend-search">
          <h3>Search allocating blends <div class="grow" /><button class="btn" onClick={() => setView("tree")}>Back to the tree</button></h3>
          <p class="dim small">
            Runs each catalog strategy once, then tries regime switches on the regime symbol (trend filter, VIX ceiling) holding up to N strategies in equal shares while risk is on,
            cash or diversifying strategies (dual momentum, bond and gold trend, managed futures, credit timing, risk parity) while it is off. With market signals it also tries credit, VIX term structure and breadth filters, and bull / neutral / bear rules on a 0-4 risk-on score.
            Ranked on the first 70% of the window (in-sample); the out-of-sample columns are the last 30%, which the ranking never saw.
            Uses the backtest's From date and cash.
          </p>
          <div class="bl-bt">
            <label>Score <select value={srScore()} data-testid="search-score" onChange={(e) => setSrScore(e.currentTarget.value as Score)}>
              <For each={SCORES}>{([v, l]) => <option value={v} selected={v === srScore()}>{l}</option>}</For>
            </select></label>
            <label>Max strategies <input type="number" min={1} max={4} value={srMax()} data-testid="search-max" onInput={(e) => { const v = Math.round(Number(e.currentTarget.value)); if (v >= 1 && v <= 4) setSrMax(v); }} /></label>
            <label>Regime <input class="bl-regime" value={srRegime()} data-testid="search-regime" onInput={(e) => setSrRegime(e.currentTarget.value)} /></label>
            <label>From <input type="date" value={btStart()} onInput={(e) => setBtStart(e.currentTarget.value)} /></label>
            <label class="bl-check"><span><input type="checkbox" checked={srPuts()} data-testid="search-puts" onChange={(e) => setSrPuts(e.currentTarget.checked)} /> allow put strategies</span></label>
            <label class="bl-check" title="Also try inverse volatility and momentum weights (three times slower)"><span><input type="checkbox" checked={srWeights()} data-testid="search-weightings" onChange={(e) => setSrWeights(e.currentTarget.checked)} /> try weighting modes</span></label>
            <label class="bl-check" title="Also try family-balanced weights: each strategy family (trend, momentum, mean reversion, seasonal, risk-managed, calls) gets the same money, split evenly inside it. Only for blends that hold two or more families with two strategies in one"><span><input type="checkbox" checked={srFamily()} data-testid="search-family" onChange={(e) => setSrFamily(e.currentTarget.checked)} /> try family weights</span></label>
            <label class="bl-check" title="Also try credit (HYG/IEF), VIX term structure and breadth (RSP/SPY) filters, and three-state bull / neutral / bear rules on the risk-on score (about three times slower)"><span><input type="checkbox" checked={srSignals()} data-testid="search-signals" onChange={(e) => setSrSignals(e.currentTarget.checked)} /> try market signals</span></label>
            <label class="bl-check" title="Also try every blend with concentration caps on its risk-on strategies: at most 25% in one underlying (QQQ and TQQQ count as one) and 40% in one sector (semis, tech, broad index, bonds, commodities); the excess goes to strategies with room, else cash (twice as slow)"><span><input type="checkbox" checked={srCaps()} data-testid="search-caps" onChange={(e) => setSrCaps(e.currentTarget.checked)} /> try concentration caps</span></label>
            <label class="bl-check" title="Before searching, group strategies whose returns moved together before the split (average correlation 0.7 or more) and keep only the best of each group by in-sample Sharpe. Fewer near-copies means fewer chances to fit noise, and a faster search"><span><input type="checkbox" checked={srDedup()} data-testid="search-dedup" onChange={(e) => setSrDedup(e.currentTarget.checked)} /> drop near-duplicates</span></label>
            <label title="What risk off may hold besides cash: one diversifying strategy, or sets of up to two or three of them in equal and inverse-volatility shares (more sides; the pairs of risk-on sets and risk-off sides are capped, so the search costs about the same)">Risk off <select value={srDefensive()} data-testid="search-defensive" onChange={(e) => setSrDefensive(Number(e.currentTarget.value))}>
              <For each={[[1, "1 diversifier"], [2, "up to 2"], [3, "up to 3"]] as const}>{([v, l]) => <option value={v} selected={v === srDefensive()}>{l}</option>}</For>
            </select></label>
            <label class="bl-check" title="Also try core plus satellite: 50%, 60% or 70% in a diversifying core (up to eight defensive strategies, equal money per family) held in every state, the rest in the risk-on strategies; risk off moves the rest to cash or into the core; traded back monthly (adds up to six blends per strategy set and rule)"><span><input type="checkbox" checked={srCore()} data-testid="search-core" onChange={(e) => setSrCore(e.currentTarget.checked)} /> try core and satellite</span></label>
            <label title="Crash filter: run the top 20 candidates through six synthetic stress scenarios (generated prices, not market data; 3 seeds each) and drop those whose worst scenario's median max drawdown is deeper than this. Empty or 0 = off. Plain search only">Crash filter max DD % <input type="number" min={0} max={100} step={5} value={srStressDd() || ""} placeholder="off (try 50)" data-testid="search-stress-dd" onInput={(e) => { const v = Number(e.currentTarget.value); if (Number.isFinite(v) && v >= 0 && v <= 100) setSrStressDd(v); }} /></label>
            <button class="btn bl-preset" classList={{ sel: srStressDd() === 50 }} aria-pressed={srStressDd() === 50} data-testid="search-stress-preset" data-tip="Crash filter preset: drop top candidates that lose more than half (median) in their worst synthetic crash scenario. The pool's guarded strategies (guard=1) usually pass more often. Press again to turn it off" onClick={() => setSrStressDd(srStressDd() === 50 ? 0 : 50)}>Crash-safe 50%</button>
            <label class="bl-check" title="Re-pick the blend on rolling training windows and stitch the test windows into one out-of-sample curve"><span><input type="checkbox" checked={srWf()} data-testid="search-wf" onChange={(e) => setSrWf(e.currentTarget.checked)} /> walk-forward</span></label>
            <Show when={!srWf()}>
              <button class="btn primary" data-testid="search-run" disabled={srBusy()} onClick={() => void search()}>{srBusy() ? "Searching… (every strategy runs; can take a minute)" : "Run search"}</button>
            </Show>
          </div>
          <Show when={srError()}><div class="err" data-testid="search-error">{srError()}</div></Show>
          <Show when={srWf()}>
            <WalkForward spec={searchSpec} onOpen={(b) => open(b, false)} onSave={saveFound} onHistory={(id) => openHistory(id)} />
          </Show>
          <Show when={!srWf() && found()}>
            {(r) => {
              const cells = (m: SMetrics) => [num(m.sharpe), pct(m.cagr, 1), pct(m.max_drawdown, 1)];
              return (
                <div data-testid="search-result">
                  <div class="dim small">{r().tried} blends tried · split at {dateStr(Number(r().split_date))} · {r().candidates.length} shown{r().skipped.length ? ` · ${r().skipped.length} strategies skipped` : ""}</div>
                  <table class="grid bl-cands">
                    <thead>
                      <tr><th>#</th><th>Blend</th><th class="r">IS Sharpe</th><th class="r">OOS Sharpe</th><th class="r">IS CAGR</th><th class="r">OOS CAGR</th><th class="r">IS max DD</th><th class="r">OOS max DD</th><th class="c">Held up</th><th></th></tr>
                    </thead>
                    <tbody>
                      <tr class="dim">
                        <td></td><td>Buy &amp; hold {srRegime().toUpperCase() || "SPY"}</td>
                        <td class="r">{num(r().benchmark_is.sharpe)}</td><td class="r">{num(r().benchmark_oos.sharpe)}</td>
                        <td class="r">{pct(r().benchmark_is.cagr, 1)}</td><td class="r">{pct(r().benchmark_oos.cagr, 1)}</td>
                        <td class="r">{pct(r().benchmark_is.max_drawdown, 1)}</td><td class="r">{pct(r().benchmark_oos.max_drawdown, 1)}</td><td></td><td></td>
                      </tr>
                      <For each={r().candidates}>
                        {(c) => {
                          const [is, oos] = [cells(c.is), cells(c.oos)];
                          return (
                            <tr data-testid={`cand-${c.rank}`}>
                              <td>{c.rank}</td>
                              <td class="bl-cand" data-tip={c.blend.description}>{c.blend.name.replace(/^Search #\d+: /, "")}<span class="dim small"> · {c.switches} switches</span></td>
                              <td class="r">{is[0]}</td><td class={`r ${pnlClass(c.oos.sharpe)}`}>{oos[0]}</td>
                              <td class="r">{is[1]}</td><td class={`r ${pnlClass(c.oos.cagr)}`}>{oos[1]}</td>
                              <td class="r">{is[2]}</td><td class="r">{oos[2]}</td>
                              <td class="c">{c.held_up ? <span class="up" data-tip="Kept at least half its in-sample score and beat buy-and-hold's Sharpe out of sample">✓</span> : <span class="dim">✗</span>}</td>
                              <td class="bl-cand-act">
                                <button class="btn" data-tip="Open it in the editor, unsaved" onClick={() => open(c.blend, false)}>Open</button>
                                <button class="btn primary" data-testid={`cand-save-${c.rank}`} onClick={() => void saveCandidate(c)}>Save</button>
                              </td>
                            </tr>
                          );
                        }}
                      </For>
                    </tbody>
                  </table>
                  <Show when={r().notes.length}><div class="note">{r().notes.join(" · ")}</div></Show>
                  <Show when={r().skipped.length}><div class="dim small">Skipped: {r().skipped.join("; ")}</div></Show>
                </div>
              );
            }}
          </Show>
        </section>
      </Show>
      <Show when={view() === "board"}><BlendBoard onBack={() => setView("tree")} /></Show>
      <Show when={view() === "zoo"}><BlendZoo onBack={() => setView("tree")} onOpen={(b) => open(b, false)} /></Show>
      <Show when={view() === "history"}>
        <BlendHistory focus={histFocus()} onBack={() => { setView("tree"); void loadRunCounts(); }}
          onOpenBlend={(id) => { const b = blends().find((x) => x.id === id); if (b) open(b); }}
          onOpenDraft={(b) => open(b, false)} onSaveDraft={saveFound} />
      </Show>
      <section class="pane bl-main" classList={{ hidden: view() !== "tree" }}>
        <div class="bl-head">
          <input class="bl-name" value={draft.name} maxLength={60} data-testid="blend-name" onInput={(e) => edit((b) => { b.name = e.currentTarget.value; })} />
          <label class="bl-syms">{allocator() ? "Regime symbol" : "Symbols"} <input value={symText()} data-testid="blend-symbols" onInput={(e) => setSymbols(e.currentTarget.value)} /></label>
          <div class="grow" />
          <Show when={dirty()}><span class="dim small" data-testid="blend-dirty">unsaved changes</span></Show>
          <button class="btn primary" data-testid="blend-save" disabled={!dirty() && !!draft.id} onClick={() => void save()}>Save</button>
          <button class="btn" data-testid="blend-delete" onClick={() => void remove()}>{draft.id ? "Delete" : "Discard"}</button>
          <Show when={draft.id}><button class="btn" data-testid="blend-history" data-tip="Every backtest of this blend" onClick={() => openHistory(draft.id)}>History ({runCount()[draft.id] ?? 0} runs)</button></Show>
        </div>
        <textarea class="bl-desc" rows={2} maxLength={500} placeholder="What is this blend for? (agents read this)" value={draft.description} onInput={(e) => edit((b) => { b.description = e.currentTarget.value; })} />
        <Show when={error()}><div class="err" data-testid="blend-error">{error()}</div></Show>
        <Show when={allocator()}>
          <div class="dim small" data-testid="blend-alloc-hint">
            Allocating blend: conditions read on {draft.symbols[0] ?? "the regime symbol"}; each strategy runs as its own sub-account. In a pool mix, stock strategies are traded by the rebalance and option strategies are left to the pool's agents within their share.
          </div>
        </Show>
        <div class="bl-tree" data-testid="blend-tree">
          <List list={draft.nodes} at={(b) => b.nodes} tid="bl-add-root" />
        </div>
      </section>

      <section class="pane bl-right" classList={{ hidden: view() === "history" || view() === "zoo" || view() === "board" }}>
        <h3>Today <div class="grow" /><button class="btn" data-testid="blend-check" disabled={checking()} onClick={() => void check()}>{checking() ? "Checking…" : "Check now"}</button></h3>
        <div class="bl-traces" data-testid="blend-traces">
          <For each={traces()} fallback={<div class="empty">walk the tree on the latest daily bars</div>}>
            {(t) => (
              <button class="bl-trace" classList={{ sel: t.symbol === traceSym() }} data-testid={`trace-${t.symbol}`} onClick={() => setTraceSym(t.symbol)}>
                <b>{t.symbol}</b>
                <span class={`bl-dec ${t.alloc ? "alloc" : t.act ?? "none"}`}>{t.alloc ? "ALLOCATE" : t.act === "buy" ? `BUY ${pct(t.target ?? 0, 1)}` : t.act === "sell" ? "SELL" : t.act === "hold" ? "HOLD" : "no action"}</span>
                <span class="dim small">{t.prompts.length ? `${t.prompts.length} prompt${t.prompts.length > 1 ? "s" : ""} on the path` : `${t.path.length} nodes walked`}</span>
                <Show when={t.alloc}>
                  {(a) => (
                    <span class="bl-split" data-tip={allocText(a())} data-testid={`trace-alloc-${t.symbol}`}>
                      <For each={a()}>{(s) => <span>{pct(s.weight, 0)} {sleeveLabel(s)}{isPut(s.strategy) ? " [puts]" : ""}</span>}</For>
                      <Show when={1 - a().reduce((x, s) => x + s.weight, 0) > 0.005}><span class="dim">{pct(1 - a().reduce((x, s) => x + s.weight, 0), 0)} cash</span></Show>
                    </span>
                  )}
                </Show>
              </button>
            )}
          </For>
        </div>

        <h3>Backtest</h3>
        <div class="bl-bt">
          <label>From <input type="date" value={btStart()} data-testid="blend-bt-start" onInput={(e) => setBtStart(e.currentTarget.value)} /></label>
          <label>Cash <input type="number" value={btCash()} onInput={(e) => setBtCash(Number(e.currentTarget.value) || 100000)} /></label>
          <button class="btn primary" data-testid="blend-backtest" disabled={btBusy()} onClick={() => void backtest()}>{btBusy() ? "Running…" : "Run"}</button>
        </div>
        <Show when={result()}>
          {(r) => (
            <div data-testid="blend-bt-result">
              <LineChart series={series()} testid="blend-equity" yfmt={(v) => usd(v, 0)} />
              <table class="grid bl-metrics">
                <thead><tr><th></th><th class="r">Blend</th><th class="r">{r().benchmark_symbol}</th></tr></thead>
                <tbody>
                  <For each={METRICS}>{([k, label, f]) => {
                    const cell = (m: Metrics) => (m[k] == null ? "—" : f(m[k] as number));
                    return <tr><td>{label}</td><td class={`r ${k === "total_return" ? pnlClass(r().metrics.total_return) : ""}`}>{cell(r().metrics)}</td><td class="r dim">{cell(r().benchmark_metrics)}</td></tr>;
                  }}</For>
                </tbody>
              </table>
              <Show when={r().effective_bets != null}>
                <div class="small" data-testid="blend-bt-bets" data-tip="How many independent bets the blend really held: strategies that move together count as one. Equal to the number of strategies only when they are uncorrelated and carry equal risk (Meucci's entropy measure, averaged over the days invested)">
                  Effective bets <b>{num(r().effective_bets ?? 0, 1)}</b>{btSleeves() ? ` of ${btSleeves()} strategies` : ""}
                </div>
              </Show>
              <Show when={r().notes.length}><div class="note">{r().notes.join(" · ")}</div></Show>
            </div>
          )}
        </Show>

        <h3>Followed by</h3>
        <Show when={draft.id} fallback={<div class="dim small">save the blend to give it to agents</div>}>
          <div class="bl-follow" data-testid="blend-followers">
            <For each={followers()} fallback={<span class="dim small">no agent follows it yet</span>}>
              {(a) => (
                <span class="pool-agent">
                  <AgentSprite id={a.id} size={22} title={a.name} animal={a.animal} colors={a.colors} />{a.name}
                  <button class="icon-btn" data-tip={`${a.name} stops following this blend`} onClick={() => void follow(a.id, "")}>✕</button>
                </span>
              )}
            </For>
          </div>
          <select data-testid="blend-assign" onChange={(e) => { const v = e.currentTarget.value; e.currentTarget.value = ""; if (v) void follow(v, draft.id); }}>
            <option value="">assign an agent…</option>
            <For each={others()}>{(a) => <option value={a.id}>{a.name}{a.blend ? " (switch blend)" : ""}</option>}</For>
          </select>
          <h3>Pool shares</h3>
          <div class="bl-pools" data-testid="blend-pools">
            <For each={mixes()} fallback={<span class="dim small">no pool gives it a share</span>}>
              {(m) => <span class="bl-pool">{poolLabel(m.pool)} <b>{num(m.pct, 0)}%</b></span>}
            </For>
            <button class="btn" data-tip="Pools are mixed in Monitor: each pool card has a Mix button" onClick={() => setTab("Monitor")}>Mix pools in Monitor</button>
          </div>
        </Show>
      </section>
    </div>
  );
}
