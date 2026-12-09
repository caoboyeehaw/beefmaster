// Blend: behavior trees agents follow. IF nodes branch on daily-bar conditions, PROMPT nodes
// carry instructions the agent applies with judgment, ACTION nodes decide (buy to a weight,
// sell, hold). The first action reached wins; a branch without one falls through. A blend can
// be checked on today's bars, backtested, followed by agents and given a share of a pool.
import { For, Show, createEffect, createMemo, createSignal, on, onMount } from "solid-js";
import { createStore, produce, reconcile } from "solid-js/store";
import { AgentSprite } from "../components/AgentSprite";
import { ask } from "../components/Confirm";
import { LineChart } from "../components/SvgCharts";
import { call } from "../lib/backend";
import { dateStr, dayTs, num, pct, pnlClass, usd } from "../lib/fmt";
import { agents, blendTarget, blends, loadBlends, poolLabel, poolMixes, refresh, setBlendTarget, setTab } from "../lib/store";
import type { Act } from "../lib/bindings/Act";
import type { Blend } from "../lib/bindings/Blend";
import type { Node } from "../lib/bindings/Node";
import type { Op } from "../lib/bindings/Op";
import type { Operand } from "../lib/bindings/Operand";
import type { Src } from "../lib/bindings/Src";
import type { Trace } from "../lib/bindings/Trace";
import type { BacktestResult, Metrics } from "../lib/types";

type IfNode = Extract<Node, { kind: "if" }>;
type PromptNode = Extract<Node, { kind: "prompt" }>;
type ActionNode = Extract<Node, { kind: "action" }>;
type Kind = Node["kind"];
type At = (b: Blend) => Node[];

const SRC: [Src, string, boolean][] = [
  ["price", "Price", false], ["sma", "SMA", true], ["ema", "EMA", true], ["rsi", "RSI", true],
  ["ret", "Return %", true], ["high", "N-day high", true], ["low", "N-day low", true],
  ["atr", "ATR %", true], ["vix", "VIX", false], ["value", "Value", false],
];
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
  return { kind, id: newId(), act: "hold", weight: 0.5, note: "" };
}
const blank = (): Blend => ({ id: "", name: "New blend", description: "", symbols: ["SPY"], nodes: [fresh("if")], updated: 0 });
const plain = <T,>(x: T): T => JSON.parse(JSON.stringify(x));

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
  const [btBusy, setBtBusy] = createSignal(false);
  const [btStart, setBtStart] = createSignal(dateStr(Date.now() / 1000 - 5 * 365 * 86400));
  const [btCash, setBtCash] = createSignal(100000);
  const [symText, setSymText] = createSignal("SPY");

  const dirty = () => JSON.stringify(plain(draft)) !== savedJson();
  const edit = (f: (b: Blend) => void) => setDraft(produce(f));
  const editNode = (id: string, f: (n: Node) => void) => edit((b) => { const n = find(b.nodes, id); if (n) f(n); });
  const editList = (at: At, f: (l: Node[]) => void) => edit((b) => f(at(b)));

  const open = (b: Blend | null) => {
    const next = b ? plain(b) : blank();
    setDraft(reconcile(next));
    setSymText(next.symbols.join(", "));
    setSavedJson(b ? JSON.stringify(plain(draft)) : "");
    setError(""); setResult(null); setTraces([]);
    if (b) void check();
  };
  onMount(async () => {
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
  const check = async () => {
    setChecking(true); setError("");
    try {
      const t = await call<Trace[]>("blend_eval", { blend: plain(draft) });
      setTraces(t);
      if (!t.some((x) => x.symbol === traceSym())) setTraceSym(t[0]?.symbol ?? "");
    } catch (e) { setError(String(e)); setTraces([]); }
    setChecking(false);
  };
  const backtest = async () => {
    setBtBusy(true); setError("");
    try {
      setResult(await call<BacktestResult>("backtest_blend", { blend: plain(draft), request: { start: dayTs(btStart()), initial_cash: btCash() } }));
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
    const hasPeriod = () => SRC.find((s) => s[0] === p.o.src)?.[2];
    return (
      <span class="bl-operand">
        <select value={p.o.src} data-testid={`${p.tid}-src`} onChange={(e) => p.set((o) => { o.src = e.currentTarget.value as Src; })}>
          <For each={SRC}>{([v, l]) => <option value={v} selected={v === p.o.src}>{l}</option>}</For>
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
    </div>
  );

  const List = (p: { list: Node[]; at: At; tid: string }) => (
    <div class="bl-list">
      <For each={p.list}>{(n, i) => <NodeView n={n} at={p.at} i={i()} len={p.list.length} />}</For>
      <AddBar at={p.at} tid={p.tid} />
    </div>
  );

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
      </div>
    );
  };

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
        </p>
      </section>

      <section class="pane bl-main">
        <div class="bl-head">
          <input class="bl-name" value={draft.name} maxLength={60} data-testid="blend-name" onInput={(e) => edit((b) => { b.name = e.currentTarget.value; })} />
          <label class="bl-syms">Symbols <input value={symText()} data-testid="blend-symbols" onInput={(e) => setSymbols(e.currentTarget.value)} /></label>
          <div class="grow" />
          <Show when={dirty()}><span class="dim small" data-testid="blend-dirty">unsaved changes</span></Show>
          <button class="btn primary" data-testid="blend-save" disabled={!dirty() && !!draft.id} onClick={() => void save()}>Save</button>
          <button class="btn" data-testid="blend-delete" onClick={() => void remove()}>{draft.id ? "Delete" : "Discard"}</button>
        </div>
        <textarea class="bl-desc" rows={2} maxLength={500} placeholder="What is this blend for? (agents read this)" value={draft.description} onInput={(e) => edit((b) => { b.description = e.currentTarget.value; })} />
        <Show when={error()}><div class="err" data-testid="blend-error">{error()}</div></Show>
        <div class="bl-tree" data-testid="blend-tree">
          <List list={draft.nodes} at={(b) => b.nodes} tid="bl-add-root" />
        </div>
      </section>

      <section class="pane bl-right">
        <h3>Today <div class="grow" /><button class="btn" data-testid="blend-check" disabled={checking()} onClick={() => void check()}>{checking() ? "Checking…" : "Check now"}</button></h3>
        <div class="bl-traces" data-testid="blend-traces">
          <For each={traces()} fallback={<div class="empty">walk the tree on the latest daily bars</div>}>
            {(t) => (
              <button class="bl-trace" classList={{ sel: t.symbol === traceSym() }} data-testid={`trace-${t.symbol}`} onClick={() => setTraceSym(t.symbol)}>
                <b>{t.symbol}</b>
                <span class={`bl-dec ${t.act ?? "none"}`}>{t.act === "buy" ? `BUY ${pct(t.target ?? 0, 1)}` : t.act === "sell" ? "SELL" : t.act === "hold" ? "HOLD" : "no action"}</span>
                <span class="dim small">{t.prompts.length ? `${t.prompts.length} prompt${t.prompts.length > 1 ? "s" : ""} on the path` : `${t.path.length} nodes walked`}</span>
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
