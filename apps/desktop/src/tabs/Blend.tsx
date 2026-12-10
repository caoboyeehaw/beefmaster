// Blend: node graphs agents follow. Sources (price, VIX, calendar, the blend's own position)
// feed indicators, math, comparisons and logic/timing nodes; Prompt nodes carry instructions
// the agent weighs with judgment; action nodes emit signals and the one Output node decides
// per symbol. The canvas shows today's value on every port. A blend can be checked on
// today's bars, backtested, followed by agents and given a share of a pool.
import { For, Show, createEffect, createMemo, createSignal, on, onCleanup, onMount } from "solid-js";
import { createStore, produce, reconcile } from "solid-js/store";
import { GraphCanvas } from "../blend/Canvas";
import { loadCatalog } from "../blend/model";
import { AgentSprite } from "../components/AgentSprite";
import { ask } from "../components/Confirm";
import { LineChart } from "../components/SvgCharts";
import { call } from "../lib/backend";
import { dateStr, dayTs, num, pct, pnlClass, usd } from "../lib/fmt";
import { agents, blendTarget, blends, loadBlends, poolLabel, poolMixes, refresh, setBlendTarget, setTab } from "../lib/store";
import type { Blend } from "../lib/bindings/Blend";
import type { BlendCheck } from "../lib/bindings/BlendCheck";
import type { BlendGraph } from "../lib/bindings/BlendGraph";
import type { BlendIssue } from "../lib/bindings/BlendIssue";
import type { Trace } from "../lib/bindings/Trace";
import type { BacktestResult, Metrics } from "../lib/types";

const METRICS: [keyof Metrics, string, (v: number) => string][] = [
  ["total_return", "Total return", (v) => pct(v)], ["cagr", "CAGR", (v) => pct(v)], ["sharpe", "Sharpe", (v) => num(v)],
  ["max_drawdown", "Max drawdown", (v) => pct(v)], ["exposure", "Exposure", (v) => pct(v)], ["trades", "Trades", (v) => num(v, 0)],
];

/** A new blend: price over its 50-day average buys, under it sells. */
const starter = (): BlendGraph => ({
  nodes: [
    { id: "price1", kind: "price", title: "", params: {}, x: 40, y: 60 },
    { id: "sma1", kind: "sma", title: "", params: { period: 50 }, x: 300, y: 180 },
    { id: "gt1", kind: "gt", title: "", params: {}, x: 560, y: 60 },
    { id: "not1", kind: "not", title: "", params: {}, x: 820, y: 220 },
    { id: "buy1", kind: "buy", title: "", params: { weight: 1 }, x: 820, y: 40 },
    { id: "sell1", kind: "sell", title: "", params: {}, x: 1080, y: 220 },
    { id: "first1", kind: "priority", title: "", params: { n: 2 }, x: 1080, y: 40 },
    { id: "out1", kind: "output", title: "", params: {}, x: 1340, y: 60 },
  ],
  wires: [
    { from: "price1", out: "close", to: "gt1", inp: "a" },
    { from: "price1", out: "close", to: "sma1", inp: "in" },
    { from: "sma1", out: "out", to: "gt1", inp: "b" },
    { from: "gt1", out: "out", to: "buy1", inp: "when" },
    { from: "gt1", out: "out", to: "not1", inp: "in" },
    { from: "not1", out: "out", to: "sell1", inp: "when" },
    { from: "buy1", out: "signal", to: "first1", inp: "in1" },
    { from: "sell1", out: "signal", to: "first1", inp: "in2" },
    { from: "first1", out: "signal", to: "out1", inp: "signal" },
  ],
  frames: [],
});
const blank = (): Blend => ({ id: "", name: "New blend", description: "", symbols: ["SPY"], graph: starter(), updated: 0 });
const plain = <T,>(x: T): T => JSON.parse(JSON.stringify(x));

export function BlendTab() {
  const [draft, setDraft] = createStore<Blend>(blank());
  const [savedJson, setSavedJson] = createSignal("");
  const [openKey, setOpenKey] = createSignal("new");
  const [error, setError] = createSignal("");
  const [traces, setTraces] = createSignal<Trace[]>([]);
  const [issues, setIssues] = createSignal<BlendIssue[]>([]);
  const [traceSym, setTraceSym] = createSignal("");
  const [checking, setChecking] = createSignal(false);
  const [result, setResult] = createSignal<BacktestResult | null>(null);
  const [btBusy, setBtBusy] = createSignal(false);
  const [btStart, setBtStart] = createSignal(dateStr(Date.now() / 1000 - 5 * 365 * 86400));
  const [btCash, setBtCash] = createSignal(100000);
  const [symText, setSymText] = createSignal("SPY");
  const [catalogReady, setCatalogReady] = createSignal(false);

  const dirty = () => JSON.stringify(plain(draft)) !== savedJson();
  const edit = (f: (b: Blend) => void) => setDraft(produce(f));

  let seq = 0;
  const open = (b: Blend | null) => {
    const next = b ? plain(b) : blank();
    setDraft(reconcile(next));
    setSymText(next.symbols.join(", "));
    setSavedJson(b ? JSON.stringify(plain(draft)) : "");
    setError(""); setResult(null); setTraces([]); setIssues([]);
    setTraceSym(next.symbols[0] ?? "");
    setOpenKey(`${next.id || "new"}:${seq++}`);
    void check();
  };
  onMount(async () => {
    try { await loadCatalog(); setCatalogReady(true); } catch (e) { setError(`node catalog: ${e}`); }
    await loadBlends();
    const want = blendTarget();
    setBlendTarget(null);
    open(blends().find((b) => b.id === want) ?? blends()[0] ?? null);
  });
  createEffect(on(blendTarget, (id) => { if (id) { setBlendTarget(null); const b = blends().find((x) => x.id === id); if (b) open(b); } }, { defer: true }));

  const setSymbols = (v: string) => { setSymText(v); edit((b) => { b.symbols = v.split(/[\s,]+/).map((s) => s.trim().toUpperCase()).filter(Boolean); }); };

  const save = async () => {
    setError("");
    try {
      const b = await call<Blend>("save_blend", { blend: plain(draft) });
      await loadBlends();
      open(b);
    } catch (e) { setError(String(e)); }
  };
  const remove = async () => {
    if (!draft.id) { open(blends()[0] ?? null); return; }
    if (!(await ask(`Delete ${draft.name}?`, "The blend is removed for good. Agents must stop following it and pools must drop it first."))) return;
    try {
      await call("delete_blend", { id: draft.id });
      await loadBlends();
      open(blends()[0] ?? null);
    } catch (e) { setError(String(e)); }
  };
  let checkSeq = 0;
  let checked = "";
  const checkKey = () => JSON.stringify(draft.graph) + draft.symbols.join(",");
  const check = async () => {
    const mine = ++checkSeq;
    checked = checkKey();
    setChecking(true);
    try {
      const r = await call<BlendCheck>("blend_eval", { blend: plain(draft), symbol: traceSym() || null });
      if (mine !== checkSeq) return;
      setTraces(r.traces); setIssues(r.issues);
      if (!r.traces.some((x) => x.symbol === traceSym())) setTraceSym(r.traces[0]?.symbol ?? draft.symbols[0] ?? "");
      setError("");
    } catch (e) { if (mine === checkSeq) { setError(String(e)); setTraces([]); } }
    if (mine === checkSeq) setChecking(false);
  };
  // Live values: re-check shortly after the graph or symbols change.
  let timer: number | undefined;
  createEffect(on(checkKey, (k) => {
    if (k === checked) return;
    clearTimeout(timer);
    timer = window.setTimeout(() => void check(), 700);
  }, { defer: true }));
  onCleanup(() => clearTimeout(timer));
  const pickSym = (s: string) => { setTraceSym(s); void check(); };

  const backtest = async () => {
    setBtBusy(true); setError("");
    try {
      setResult(await call<BacktestResult>("backtest_blend", { blend: plain(draft), request: { start: dayTs(btStart()), initial_cash: btCash() } }));
    } catch (e) { setError(String(e)); setResult(null); }
    setBtBusy(false);
  };

  const trace = () => traces().find((t) => t.symbol === traceSym());
  const values = createMemo(() => trace()?.values ?? {});
  const sparks = createMemo(() => trace()?.sparks ?? {});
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
  const decision = (t: Trace) => (t.act === "buy" ? `BUY ${pct(t.target ?? 0, 1)}` : t.act === "sell" ? "SELL" : t.act === "hold" ? "HOLD" : "no signal");

  return (
    <div class="tab blend" data-testid="view-blend">
      <section class="pane bl-side">
        <h3>Blends <div class="grow" /><button class="btn" data-testid="blend-new" onClick={() => open(null)}>+ New</button></h3>
        <div class="bl-items" data-testid="blend-list">
          <For each={blends()}>
            {(b) => {
              const n = () => agents().filter((a) => a.blend === b.id).length;
              return (
                <button class="bl-item" classList={{ sel: b.id === draft.id }} data-testid={`blend-${b.id}`} onClick={() => open(b)}>
                  <b>{b.name}</b>
                  <span class="dim small">{b.symbols.join(", ")} · {b.graph.nodes.length} nodes{n() ? ` · ${n()} agent${n() > 1 ? "s" : ""}` : ""}</span>
                </button>
              );
            }}
          </For>
          <Show when={!draft.id}><div class="bl-item sel"><b>{draft.name}</b><span class="dim small">unsaved</span></div></Show>
        </div>
        <p class="dim small bl-help">
          A blend is a graph run on every daily bar for each symbol. <b>Sources</b> feed <b>indicators</b>, <b>math</b>,{" "}
          <b>comparisons</b> and <b>logic</b>; <b>Prompt</b> nodes ask the agent for judgment; <b>actions</b> emit signals and
          the one <b>Output</b> decides. Wire an output to an input of the same color; drop a wire on empty space to add a
          node that fits. Values on the ports are today's, for the symbol picked on the right.
        </p>
      </section>

      <section class="pane bl-main">
        <div class="bl-head">
          <input class="bl-name" value={draft.name} maxLength={60} data-testid="blend-name" onInput={(e) => edit((b) => { b.name = e.currentTarget.value; })} />
          <label class="bl-syms">Symbols <input value={symText()} data-testid="blend-symbols" onInput={(e) => setSymbols(e.currentTarget.value)} /></label>
          <div class="grow" />
          <Show when={dirty()}><span class="dim small" data-testid="blend-dirty">unsaved changes</span></Show>
          <button class="btn primary" data-testid="blend-save" disabled={(!dirty() && !!draft.id) || issues().length > 0} data-tip={issues().length ? "Fix the problems marked on the graph first" : undefined} onClick={() => void save()}>Save</button>
          <button class="btn" data-testid="blend-delete" onClick={() => void remove()}>{draft.id ? "Delete" : "Discard"}</button>
        </div>
        <textarea class="bl-desc" rows={1} maxLength={500} placeholder="What is this blend for? (agents read this)" value={draft.description} onInput={(e) => edit((b) => { b.description = e.currentTarget.value; })} />
        <Show when={error()}><div class="err" data-testid="blend-error">{error()}</div></Show>
        <Show when={catalogReady()} fallback={<div class="empty">loading the node catalog…</div>}>
          <GraphCanvas key={openKey()} graph={draft.graph} edit={(f) => setDraft(produce((b) => f(b.graph)))} replace={(g) => setDraft("graph", reconcile(g))}
            values={values()} sparks={sparks()} issues={issues()} path={trace()?.path ?? []} />
        </Show>
      </section>

      <section class="pane bl-right">
        <h3>Today <div class="grow" /><button class="btn" data-testid="blend-check" disabled={checking()} onClick={() => void check()}>{checking() ? "Checking…" : "Check now"}</button></h3>
        <Show when={issues().length}>
          <div class="bl-issues" data-testid="blend-issues">
            <For each={issues().slice(0, 8)}>{(i) => <div class="bl-issue">{i.msg}</div>}</For>
            <Show when={issues().length > 8}><div class="dim small">and {issues().length - 8} more</div></Show>
          </div>
        </Show>
        <div class="bl-traces" data-testid="blend-traces">
          <For each={traces()} fallback={<div class="empty">{issues().length ? "fix the graph to run it" : "run the graph on the latest daily bars"}</div>}>
            {(t) => (
              <button class="bl-trace" classList={{ sel: t.symbol === traceSym() }} data-testid={`trace-${t.symbol}`} data-tip="Show this symbol's values on the graph" onClick={() => pickSym(t.symbol)}>
                <b>{t.symbol}</b>
                <span class={`bl-dec ${t.act ?? "none"}`}>{decision(t)}</span>
                <span class="dim small">{t.prompts.length ? `${t.prompts.length} prompt${t.prompts.length > 1 ? "s" : ""} open` : t.action ? `from ${t.action}` : `${t.bars} bars`}</span>
              </button>
            )}
          </For>
        </div>
        <Show when={trace()}>{(t) => (
          <div class="bl-facts" data-testid="blend-facts">
            <For each={t().facts.slice(0, 10)}>{(f) => <div class="bl-fact">{f}</div>}</For>
            <For each={t().prompts}>{(p) => <div class="bl-prompt-open">PROMPT: {p}</div>}</For>
          </div>
        )}</Show>

        <h3>Backtest</h3>
        <div class="bl-bt">
          <label>From <input type="date" value={btStart()} data-testid="blend-bt-start" onInput={(e) => setBtStart(e.currentTarget.value)} /></label>
          <label>Cash <input type="number" value={btCash()} onInput={(e) => setBtCash(Number(e.currentTarget.value) || 100000)} /></label>
          <button class="btn primary" data-testid="blend-backtest" disabled={btBusy() || issues().length > 0} onClick={() => void backtest()}>{btBusy() ? "Running…" : "Run"}</button>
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
