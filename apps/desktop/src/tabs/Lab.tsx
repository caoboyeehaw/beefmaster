// Lab: the research crew (Opus lead + Sonnet researchers), the Library of the strategy
// performance sheets they publish, the Research dump (every long research report, with its
// tables and charts, compiled into the app), and the Survivorship check (S&P 500 members on a
// start date vs today, from point-in-time membership). Research runs only when you press Run (it spends your
// Claude subscription usage); it is backtest-only and never touches the broker.
import { For, Match, Show, Switch, createMemo, createResource, createSignal, onCleanup } from "solid-js";
import { AgentSprite } from "../components/AgentSprite";
import { ContextMeter } from "../components/ContextMeter";
import { Md } from "../components/PostBody";
import { LineChart } from "../components/SvgCharts";
import { call } from "../lib/backend";
import { compact, dateStr, num, pct, timeStr, usd } from "../lib/fmt";
import { createPoll } from "../lib/poll";
import { backtestThis, openBlend, openBlendDraft, setChatWith, setTab } from "../lib/store";
import type { Blend } from "../lib/bindings/Blend";
import type { DocMetrics, DocSummary, ResearchAgent, ResearchDoc, RoundStatus, TeamRole } from "../lib/types";
import { MicButton } from "../components/MicButton";
import { MdDoc } from "../components/MdDoc";
import type { ResearchDumpDoc } from "../lib/bindings/ResearchDumpDoc";
import type { ResearchDumpEntry } from "../lib/bindings/ResearchDumpEntry";
import type { SurvivorshipSummary } from "../lib/bindings/SurvivorshipSummary";

const MODELS = ["opus", "sonnet", "haiku"];
const EFFORTS = ["low", "medium", "high", "xhigh", "max"];
const msg = (e: unknown) => (e instanceof Error ? e.message : String(e));

type View = "crew" | "library" | "dump" | "survivorship";
// Module-level so the open document survives switching tabs.
const [view, setView] = createSignal<View>("crew");
const [openDoc, setOpenDoc] = createSignal<string | null>(null);
const [openDump, setOpenDump] = createSignal<string | null>(null);
const showDoc = (id: string) => { setOpenDoc(id); setView("library"); };
/** Open a Library sheet from another tab (Profiles). */
export const openLabDoc = (id: string) => { showDoc(id); setTab("Lab"); };
/** Context window of the research models; the meter shows the latest turn against it. */
const RESEARCH_CONTEXT = 200_000;
const TEAMS = [1, 2, 3, 4, 5, 6, 7, 8, 9];
const PHASE_LABEL: Record<string, string> = { plan: "lead plans", research: "researchers request tests", backtest: "running backtests", write: "writing papers", review: "lead reviews" };

/** Progress and time left for a running round, from expected seconds per phase (learned from
 *  past rounds) and how long the current phase has run. */
export function roundEstimate(st: RoundStatus, nowSec: number): { frac: number; left: number } {
  const ph = st.phase_secs ?? [];
  const cur = ph.findIndex((p) => p.phase === st.phase);
  if (!st.running || cur < 0) return { frac: st.running ? 0 : 1, left: 0 };
  const done = ph.slice(0, cur).reduce((s, p) => s + (p.took ?? p.secs), 0);
  const inPhase = Math.max(0, nowSec - (st.phase_started_at ?? nowSec));
  // A phase running long is assumed to be nearly done, never finished, until it moves on.
  const curLeft = Math.max(ph[cur].secs - inPhase, Math.min(ph[cur].secs, 10) * 0.5);
  const left = curLeft + ph.slice(cur + 1).reduce((s, p) => s + p.secs, 0);
  const total = done + inPhase + left;
  return { frac: total > 0 ? (done + inPhase) / total : 0, left };
}

const mmss = (s: number) => { const m = Math.floor(s / 60); return m ? `${m}m ${String(Math.round(s % 60)).padStart(2, "0")}s` : `${Math.round(s)}s`; };

function EstimateBar(props: { st: RoundStatus }) {
  const [now, setNow] = createSignal(Date.now() / 1000);
  const t = window.setInterval(() => setNow(Date.now() / 1000), 1000);
  onCleanup(() => window.clearInterval(t));
  const est = () => roundEstimate(props.st, now());
  return (
    <div class="estimate" data-testid="round-estimate">
      <div class="meter-l">
        <span>{PHASE_LABEL[props.st.phase] ?? props.st.phase} · step {Math.min(props.st.steps_done + 1, props.st.steps_total)} of {props.st.steps_total} · {mmss(now() - (props.st.started_at ?? now()))} elapsed</span>
        <span data-tip="Estimate from how long each phase took in past rounds">about {mmss(est().left)} left · {Math.round(est().frac * 100)}%</span>
      </div>
      <div class="meter est-bar"><i style={{ width: `${est().frac * 100}%` }} /></div>
      <div class="est-phases">
        <For each={props.st.phase_secs}>{(p) => (
          <span classList={{ on: p.phase === props.st.phase, done: p.took != null }} style={{ flex: `${Math.max(1, p.took ?? p.secs)} 1 0` }}>{p.phase}</span>
        )}</For>
      </div>
    </div>
  );
}

export function Lab() {
  const agents = createPoll(() => call<ResearchAgent[]>("research_agents"), 3000);
  const status = createPoll(() => call<RoundStatus>("research_status"), 1500);
  const docs = createPoll(() => call<DocSummary[]>("research_docs"), 4000);
  const nameOf = (id: string) => agents.data()?.find((a) => a.id === id)?.name ?? id;
  return (
    <div class="tab lab" data-testid="view-lab">
      <div class="toolbar" data-testid="lab-subnav">
        <div class="seg">
          <button classList={{ on: view() === "crew" }} data-testid="lab-view-crew" onClick={() => setView("crew")}>Research agents</button>
          <button classList={{ on: view() === "library" }} data-testid="lab-view-library" onClick={() => setView("library")}>Library ({docs.data()?.length ?? 0})</button>
          <button classList={{ on: view() === "dump" }} data-testid="lab-view-dump" onClick={() => setView("dump")}>Research dump</button>
          <button classList={{ on: view() === "survivorship" }} data-testid="lab-view-survivorship" onClick={() => setView("survivorship")}>Survivorship</button>
        </div>
        <Show when={status.data()?.running}><span class="badge st-working">round running: {status.data()?.phase}</span></Show>
      </div>
      <Switch>
        <Match when={view() === "crew"}><Crew agents={agents} status={status} docs={docs} nameOf={nameOf} /></Match>
        <Match when={view() === "library"}><Library docs={docs.data() ?? []} error={docs.error()} nameOf={nameOf} /></Match>
        <Match when={view() === "dump"}><ResearchDump /></Match>
        <Match when={view() === "survivorship"}><Survivorship /></Match>
      </Switch>
    </div>
  );
}

function Crew(props: {
  agents: ReturnType<typeof createPoll<ResearchAgent[]>>;
  status: ReturnType<typeof createPoll<RoundStatus>>;
  docs: ReturnType<typeof createPoll<DocSummary[]>>;
  nameOf: (id: string) => string;
}) {
  const [goal, setGoal] = createSignal("Find robust trend or mean-reversion strategies on liquid US ETFs and document how they compare with buy-and-hold.");
  const [error, setError] = createSignal("");
  const [starting, setStarting] = createSignal(false);
  const st = () => props.status.data();
  const running = () => starting() || !!st()?.running;
  const lead = () => props.agents.data()?.find((a) => a.lead);
  const [roles, setRoles] = createSignal<TeamRole[]>([]);
  void call<TeamRole[]>("research_team_roles").then(setRoles).catch(() => {});
  /** Who writes papers this round: each researcher alone, plus one per team. */
  const papers = () => {
    const on = (props.agents.data() ?? []).filter((a) => a.enabled && !a.lead);
    return on.filter((a) => !a.team).length + new Set(on.filter((a) => a.team).map((a) => a.team)).size;
  };

  const run = async () => {
    if (!goal().trim()) return;
    setError(""); setStarting(true);
    try { await call<RoundStatus>("run_research", { goal: goal() }); } catch (e) { setError(msg(e)); }
    setStarting(false);
    void props.agents.reload(); void props.status.reload(); void props.docs.reload();
  };
  const patch = async (id: string, p: { enabled?: boolean; model?: string; effort?: string; team?: number; team_role?: string; context_cap?: number }) => {
    setError("");
    try { await call<ResearchAgent[]>("set_research_agent", { id, ...p }); } catch (e) { setError(msg(e)); }
    void props.agents.reload();
  };
  const log = () => [...(st()?.lines ?? [])].reverse();

  return (
    <>
      <div class="lab-run">
        <input data-testid="research-goal" placeholder="Research goal" value={goal()} onInput={(e) => setGoal(e.currentTarget.value)} onKeyDown={(e) => { if (e.key === "Enter" && !running()) void run(); }} /><MicButton testid="research-goal-mic" />
        <button class="btn primary" data-testid="run-research" disabled={running() || !goal().trim() || lead()?.enabled === false} onClick={() => void run()}>{running() ? "Round running…" : "Run research"}</button>
      </div>
      <div class="lab-note" data-testid="round-plan-note">Run research puts every enabled researcher on the goal: {papers()} paper{papers() === 1 ? "" : "s"} this round ({(props.agents.data() ?? []).filter((a) => a.enabled && !a.lead && !a.team).length} alone, {new Set((props.agents.data() ?? []).filter((a) => a.enabled && !a.lead && a.team).map((a) => a.team)).size} team{new Set((props.agents.data() ?? []).filter((a) => a.enabled && !a.lead && a.team).map((a) => a.team)).size === 1 ? "" : "s"}), reviewed by the lead.</div>
      <div class="lab-note">On demand only: a round spends your Claude subscription usage (about {compact(st()?.token_budget || 400_000)} tokens at most). Backtests only: these agents never trade and never see credentials.</div>
      <Show when={error() || props.agents.error()}><div class="err">{error() || props.agents.error()}</div></Show>
      <div class="cards" data-testid="research-agents">
        <For each={props.agents.data() ?? []} fallback={<div class="empty">{props.agents.error() ? "research agents unavailable" : "loading research agents…"}</div>}>
          {(a) => (
            <article class="card ragent" classList={{ off: !a.enabled }} data-testid={`ragent-${a.id}`}>
              <div class="card-h">
                <span class="who"><AgentSprite id={a.id} size={48} /><span><b>{a.name} <Show when={a.lead}><span class="badge lead">lead</span></Show><Show when={a.team}><span class="badge team" data-testid={`ragent-teambadge-${a.id}`}>team {a.team}</span></Show></b><span class="dim">{a.role}{a.team ? ` · ${roles().find((r) => r.id === a.team_role)?.label ?? "Generalist"}` : ""}</span></span></span>
                <span class={`badge st-${a.status}`}>{a.status}</span>
              </div>
              <div class="ctl">
                <label class="chk"><input type="checkbox" data-testid={`ragent-enabled-${a.id}`} checked={a.enabled} onChange={(e) => void patch(a.id, { enabled: e.currentTarget.checked })} />enabled</label>
                <label>model
                  <select data-testid={`ragent-model-${a.id}`} value={a.model} onChange={(e) => void patch(a.id, { model: e.currentTarget.value })}>
                    <For each={MODELS}>{(m) => <option value={m} selected={m === a.model}>{m}</option>}</For>
                  </select>
                </label>
                <label>effort
                  <select data-testid={`ragent-effort-${a.id}`} value={a.effort} onChange={(e) => void patch(a.id, { effort: e.currentTarget.value })}>
                    <For each={EFFORTS}>{(m) => <option value={m} selected={m === a.effort}>{m}</option>}</For>
                  </select>
                </label>
              </div>
              <Show when={!a.lead}>
                <div class="ctl">
                  <label data-tip="Alone: writes its own paper each round. Same team number: the team writes one paper together, each member in a role">works
                    <select data-testid={`ragent-team-${a.id}`} value={a.team} onChange={(e) => void patch(a.id, { team: Number(e.currentTarget.value) })}>
                      <option value={0} selected={!a.team}>alone</option>
                      <For each={TEAMS}>{(n) => <option value={n} selected={n === a.team}>on team {n}</option>}</For>
                    </select>
                  </label>
                  <Show when={a.team}>
                    <label data-tip={roles().find((r) => r.id === a.team_role)?.job ?? ""}>role
                      <select data-testid={`ragent-role-${a.id}`} value={a.team_role} onChange={(e) => void patch(a.id, { team_role: e.currentTarget.value })}>
                        <For each={roles()}>{(r) => <option value={r.id} selected={r.id === a.team_role} title={r.job}>{r.label}</option>}</For>
                      </select>
                    </label>
                  </Show>
                </div>
              </Show>
              <Show when={a.last_error}><div class="errbox" data-testid={`ragent-error-${a.id}`}>{a.last_error}</div></Show>
              <button class="btn" onClick={() => setChatWith(a.id)} data-testid={`chat-${a.id}`} data-tip={`Open a chat window with ${a.name}`}>Chat</button>
              <div class="last" title={a.last_message}>{a.last_message ? <Md text={a.last_message} /> : <span class="dim">no turns yet</span>}</div>
              <ContextMeter id={a.id} name={a.name} tokens={a.context_tokens} cap={a.context_cap || RESEARCH_CONTEXT} own={a.context_cap}
                defaultCap={RESEARCH_CONTEXT} summary={false} testid={`rctx-${a.id}`}
                tip="Context the model read on its latest turn. Round turns start fresh; the limit also bounds its chat session"
                onCap={(context_cap) => patch(a.id, { context_cap })} onDone={() => void props.agents.reload()} />
              <div class="meter-l"><span>Tokens last round</span><span>{compact(a.round_tokens)} / {compact(props.status.data()?.token_budget || 400_000)}</span></div>
              <div class="meter"><i style={{ width: `${Math.min(100, (a.round_tokens / (props.status.data()?.token_budget || 400_000)) * 100)}%` }} /></div>
              <div class="dim">{a.last_run_at ? `last turn ${timeStr(a.last_run_at * 1000)}` : "never ran"} · {a.turns} turns · {compact(a.total_tokens)} tokens lifetime</div>
            </article>
          )}
        </For>
      </div>

      <section class="pane lab-round" data-testid="research-round">
        <h3>Round</h3>
        <Show when={st()?.goal} fallback={<div class="empty">no round yet: set a goal and press Run research</div>}>
          <div class="dim">{st()!.goal}</div>
          <div class="meta" data-testid="round-date">{st()!.started_at ? `started ${new Date(st()!.started_at! * 1000).toISOString().slice(0, 16).replace("T", " ")} UTC` : ""}{st()!.finished_at ? ` · finished after ${mmss(st()!.finished_at! - (st()!.started_at ?? st()!.finished_at!))}` : ""}</div>
          <Show when={st()!.running && st()!.phase_secs?.length}><EstimateBar st={st()!} /></Show>
          <div class="meter-l"><span>{st()!.running ? `phase: ${st()!.phase}` : st()!.error ? "ended with an error" : "finished"}</span><span>{compact(st()!.tokens)} / {compact(st()!.token_budget)} tokens</span></div>
          <div class="meter"><i classList={{ hot: st()!.tokens > st()!.token_budget * 0.8 }} style={{ width: `${Math.min(100, (st()!.tokens / (st()!.token_budget || 1)) * 100)}%` }} /></div>
          <Show when={st()!.error}><div class="err" data-testid="round-error">{st()!.error}</div></Show>
          <Show when={st()!.docs.length}>
            <div class="row">
              <span class="dim">published:</span>
              <For each={st()!.docs}>{(id) => <button class="doc-link" data-testid={`round-doc-${id}`} onClick={() => showDoc(id)}>{props.docs.data()?.find((d) => d.id === id)?.title ?? id}</button>}</For>
            </div>
          </Show>
          <div class="feed" data-testid="research-log">
            <For each={log()}>
              {(l) => (
                <div class="rl-row">
                  <span class="dim">{timeStr(l.at * 1000)}</span>
                  <b>{props.nameOf(l.agent)}</b>
                  <span class={`kind k-${l.kind}`}>{l.kind}</span>
                  <span class="txt">{l.text}</span>
                </div>
              )}
            </For>
          </div>
        </Show>
      </section>
    </>
  );
}

type SortKey = "date" | "rating" | "sharpe" | "cagr";

function Library(props: { docs: DocSummary[]; error: string; nameOf: (id: string) => string }) {
  const [agent, setAgent] = createSignal("all");
  const [strategy, setStrategy] = createSignal("all");
  const [sort, setSort] = createSignal<SortKey>("date");
  const authors = createMemo(() => [...new Set(props.docs.map((d) => d.author))].sort());
  const strategies = createMemo(() => [...new Map(props.docs.map((d) => [d.strategy, d.strategy_name])).entries()].sort((a, b) => a[1].localeCompare(b[1])));
  const rows = createMemo(() => {
    const k = sort();
    return props.docs
      .filter((d) => (agent() === "all" || d.author === agent()) && (strategy() === "all" || d.strategy === strategy()))
      .sort((a, b) => (k === "date" ? b.created_at - a.created_at : k === "rating" ? b.rating - a.rating : k === "sharpe" ? b.sharpe - a.sharpe : b.cagr - a.cagr));
  });
  return (
    <Show when={openDoc()} fallback={
      <>
        <div class="lab-filters">
          <label>Agent
            <select data-testid="lib-agent" value={agent()} onChange={(e) => setAgent(e.currentTarget.value)}>
              <option value="all">all</option>
              <For each={authors()}>{(a) => <option value={a}>{props.nameOf(a)}</option>}</For>
            </select>
          </label>
          <label>Strategy
            <select data-testid="lib-strategy" value={strategy()} onChange={(e) => setStrategy(e.currentTarget.value)}>
              <option value="all">all</option>
              <For each={strategies()}>{([id, name]) => <option value={id}>{name}</option>}</For>
            </select>
          </label>
          <label>Sort by
            <select data-testid="lib-sort" value={sort()} onChange={(e) => setSort(e.currentTarget.value as SortKey)}>
              <option value="date">newest</option>
              <option value="rating">rating</option>
              <option value="sharpe">Sharpe</option>
              <option value="cagr">CAGR</option>
            </select>
          </label>
          <span class="dim">{rows().length} of {props.docs.length} documents · ratings are relative to the best sheet and update as the Library grows</span>
        </div>
        <Show when={props.error}><div class="err">{props.error}</div></Show>
        <section class="pane">
          <table class="grid" data-testid="library-list">
            <thead><tr><th>Document</th><th>Author</th><th>Strategy</th><th>Symbols</th><th>Period</th><th class="r" title="Viability as a trading strategy, 0-100, relative to the best sheet in the Library">Rating</th><th class="r">CAGR</th><th class="r">B&amp;H CAGR</th><th class="r">Sharpe</th><th class="r">Max DD</th><th class="r">Trades</th><th>Date</th></tr></thead>
            <tbody>
              <For each={rows()} fallback={<tr><td colSpan={12} class="empty">no documents yet: run a research round on the Research agents view</td></tr>}>
                {(d) => (
                  <tr data-testid={`doc-row-${d.id}`}>
                    <td><button class="doc-link" onClick={() => setOpenDoc(d.id)}>{d.title}</button></td>
                    <td>{d.author_name}</td>
                    <td>{d.strategy_name}</td>
                    <td>{d.symbols.join(", ")}</td>
                    <td>{d.start} to {d.end}</td>
                    <td class="r"><Rating value={d.rating} /></td>
                    <td class="r" classList={{ up: d.cagr >= d.benchmark_cagr, down: d.cagr < d.benchmark_cagr }}>{pct(d.cagr, 1)}</td>
                    <td class="r">{pct(d.benchmark_cagr, 1)}</td>
                    <td class="r">{num(d.sharpe)}</td>
                    <td class="r">-{pct(d.max_drawdown, 1)}</td>
                    <td class="r">{d.trades}</td>
                    <td>{dateStr(d.created_at)}</td>
                  </tr>
                )}
              </For>
            </tbody>
          </table>
        </section>
      </>
    }>
      <Sheet id={openDoc()!} rating={props.docs.find((d) => d.id === openDoc())?.rating} onBack={() => setOpenDoc(null)} />
    </Show>
  );
}

const METRIC_ROWS: [string, (m: DocMetrics) => string][] = [
  ["CAGR", (m) => pct(m.cagr, 1)],
  ["Total return", (m) => pct(m.total_return, 1)],
  ["Sharpe", (m) => num(m.sharpe)],
  ["Sortino", (m) => num(m.sortino)],
  ["Max drawdown", (m) => `-${pct(m.max_drawdown, 1)}`],
  ["Calmar", (m) => num(m.calmar)],
  ["Volatility", (m) => pct(m.vol, 1)],
  ["Trades", (m) => String(m.trades)],
  ["Win rate", (m) => (m.win_rate == null ? "n/a" : pct(m.win_rate, 1))],
];

/** Save the PDF through a Blob download: works under the Tauri CSP (no inline viewer needed). */
async function savePdf(id: string) {
  const r = await call<{ name: string; base64: string }>("research_pdf", { id });
  const bytes = Uint8Array.from(atob(r.base64), (c) => c.charCodeAt(0));
  const url = URL.createObjectURL(new Blob([bytes], { type: "application/pdf" }));
  const a = document.createElement("a");
  a.href = url; a.download = r.name;
  document.body.append(a); a.click(); a.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 10_000);
}

/** 0-100 viability score with a small bar; the best sheet in the Library is 100. */
export function Rating(props: { value: number | null | undefined }) {
  const v = () => props.value ?? 0;
  return (
    <span class="rating" classList={{ hi: v() >= 70, mid: v() >= 40 && v() < 70 }} data-testid="rating" title="Viability as a trading strategy, relative to the best sheet in the Library (= 100)">
      <b>{v()}</b><i><u style={{ width: `${v()}%` }} /></i>
    </span>
  );
}

/** The sheet as an unsaved allocating blend: one ALLOCATE of its strategy, symbols and params,
 *  always invested, conditions read on its benchmark. */
const sheetBlend = (d: ResearchDoc): Blend => ({
  id: "", name: `Sheet: ${d.strategy_name}`.slice(0, 60),
  description: `From the Library sheet "${d.title}": ${d.strategy} on ${d.symbols.join(", ")} with the sheet's parameters, always invested.`.slice(0, 500),
  symbols: [d.benchmark_symbol || "SPY"],
  // A generated rule trades its own symbols and has no parameters.
  nodes: [{ kind: "allocate", id: "sheet", sleeves: [d.strategy.startsWith("gen_") ? { strategy: d.strategy, symbols: [], params: {}, weight: 1 } : { strategy: d.strategy, symbols: d.symbols, params: d.params, weight: 1 }], note: "" }],
  updated: 0,
});
/** Open the sheet in Blend: a saved blend it tested opens as it is, anything else as a draft. */
const sheetToBlend = (d: ResearchDoc) =>
  d.strategy.startsWith("blend:") ? openBlend(d.strategy.slice(6)) : openBlendDraft(sheetBlend(d), d.start);

function Sheet(props: { id: string; rating?: number; onBack: () => void }) {
  const doc = createPoll(() => call<ResearchDoc>("research_doc", { id: props.id }), 600_000);
  const [info, setInfo] = createSignal("");
  const act = async (f: () => Promise<unknown>, ok: string) => {
    setInfo("");
    try { await f(); setInfo(ok); } catch (e) { setInfo(msg(e)); }
  };
  return (
    <>
      <div class="doc-bar">
        <button class="btn" data-testid="doc-back" onClick={props.onBack}>Back to Library</button>
        <button class="btn" data-testid="doc-open-pdf" onClick={() => void act(() => call("research_open_pdf", { id: props.id }), "opened in your PDF viewer")}>Open PDF</button>
        <button class="btn" data-testid="doc-save-pdf" onClick={() => void act(() => savePdf(props.id), "PDF saved to your downloads")}>Save PDF</button>
        <button class="btn" data-testid="doc-backtest" disabled={!doc.data()} data-tip="Open the Backtest tab with this sheet's strategy, parameters, symbols and period, then robustness and Compare"
          onClick={() => { const d = doc.data(); if (d) backtestThis({ strategy: d.strategy, params: d.params, symbols: d.symbols, start: d.start, end: d.end }); }}>Backtest these settings</button>
        <button class="btn" data-testid="doc-blend" disabled={!doc.data()} data-tip="Open it in Blend as an unsaved draft: one ALLOCATE holding this strategy with these settings"
          onClick={() => { const d = doc.data(); if (d) sheetToBlend(d); }}>Open in Blend</button>
        <span class="pdf-msg" data-testid="pdf-msg">{info()}</span>
      </div>
      <Show when={doc.data()} fallback={<div class="empty">{doc.error() || "loading document…"}</div>}>
        {(d) => {
          const edge = () => d().metrics.cagr - d().benchmark_metrics.cagr;
          const cols = () => {
            const c: [string, DocMetrics][] = [["Strategy", d().metrics], [`Buy & hold ${d().benchmark_symbol}`, d().benchmark_metrics]];
            if (d().is_metrics && d().oos_metrics) c.push(["In-sample", d().is_metrics!], ["Out-of-sample", d().oos_metrics!]);
            return c;
          };
          const caveats = () => [...d().caveats, ...(d().synthetic_options ? ["Option legs are priced with a model (no free historical option chains), not historical quotes."] : [])];
          return (
            <article class="pane sheet" data-testid="doc-sheet">
              <h2>{d().title} <Show when={props.rating != null}><Rating value={props.rating} /></Show></h2>
              <div class="meta" data-testid="doc-date">Researched {new Date(d().created_at * 1000).toISOString().slice(0, 16).replace("T", " ")} UTC · {d().author_name} ({d().author_model}){d().review ? " · reviewed by the lead" : ""}</div>
              <Show when={d().goal}><div class="meta">Round goal: {d().goal}</div></Show>
              <h4>Setup</h4>
              <div class="setup">
                <span>Strategy</span><div>{d().strategy_name} ({d().strategy})</div>
                <span>Symbols</span><div>{d().symbols.join(", ")}</div>
                <span>Period</span><div>{d().start} to {d().end}</div>
                <span>Parameters</span><div>{Object.entries(d().params).map(([k, v]) => `${k}=${v}`).join(", ") || "strategy defaults"}</div>
              </div>
              <h4>Performance vs buy-and-hold</h4>
              <table class="grid" data-testid="doc-metrics">
                <thead><tr><th>Metric</th><For each={cols()}>{(c) => <th class="r">{c[0]}</th>}</For></tr></thead>
                <tbody>
                  <For each={METRIC_ROWS}>{([label, f]) => <tr><td class="dim">{label}</td><For each={cols()}>{(c) => <td class="r">{f(c[1])}</td>}</For></tr>}</For>
                </tbody>
              </table>
              <div class="edge-line" classList={{ up: edge() >= 0, down: edge() < 0 }}><b>{edge() >= 0 ? "Beats" : "Trails"} buy-and-hold by {Math.abs(edge() * 100).toFixed(1)} CAGR points</b></div>
              <Show when={d().split_date}><div class="meta">In-sample / out-of-sample split at {d().split_date}: same parameters on both halves, not a refit walk-forward.</div></Show>
              <h4>Equity curve</h4>
              <LineChart testid="doc-chart" yfmt={(v) => usd(v, 0)} series={[
                { name: "Strategy", color: "var(--coral)", xs: d().t, ys: d().equity },
                ...(d().benchmark.length ? [{ name: "Buy & hold", color: "var(--dim)", dash: "4 3", xs: d().t, ys: d().benchmark }] : []),
              ]} />
              <div class="meta"><span style={{ color: "var(--coral)" }}>solid</span> strategy · <span>dashed</span> buy-and-hold {d().benchmark_symbol}</div>
              <h4>Write-up</h4>
              <div class="writeup"><Md text={d().writeup} /></div>
              <Show when={d().review}><h4>Lead review</h4><div class="writeup"><Md text={d().review!} /></div></Show>
              <Show when={caveats().length}><h4>Caveats</h4><ul><For each={caveats()}>{(c) => <li>{c}</li>}</For></ul></Show>
              <Show when={d().sources?.length}>
                <h4>Sources</h4>
                <ol class="doc-sources" data-testid="doc-sources">
                  <For each={d().sources}>{(s) => (
                    <li>
                      <span class={`badge src-${s.kind}`}>{s.kind === "reference" ? "cited" : s.kind}</span>{" "}
                      <Show when={s.url} fallback={<b>{s.title}</b>}><button class="linkish" data-tip={s.url!} onClick={() => void call("open_url", { url: s.url }).catch((e) => setInfo(msg(e)))}><b>{s.title}</b></button></Show>
                      <Show when={s.detail}><span class="dim"> {s.detail}</span></Show>
                      <Show when={s.kind === "reference"}><span class="dim"> (cited by the author from memory, not verified)</span></Show>
                    </li>
                  )}</For>
                </ol>
              </Show>
            </article>
          );
        }}
      </Show>
    </>
  );
}

/** Where a report first appeared. The GitHub issues the reports came from are closed (the
 *  reports moved here), so they read as the original issue. */
const fromLabel = (source: string) => source.replace(/^(comment on )?GitHub issue (#\d+)$/, (_, c: string | undefined, n: string) => `${c ? "comment on " : ""}original issue ${n} (closed)`);

/** Every long research report (the lab rounds), newest first; one opens in full with its charts. */
function ResearchDump() {
  const [list] = createResource(() => call<ResearchDumpEntry[]>("research_dump"));
  const [q, setQ] = createSignal("");
  const rows = createMemo(() => {
    const needle = q().trim().toLowerCase();
    return [...(list() ?? [])].reverse().filter((e) => !needle || `${e.title} ${e.rounds}`.toLowerCase().includes(needle));
  });
  return (
    <Show when={openDump()} fallback={
      <>
        <div class="lab-filters">
          <label>Find
            <input data-testid="dump-find" type="search" placeholder="title or round" value={q()} onInput={(e) => setQ(e.currentTarget.value)} />
          </label>
          <span class="dim">{rows().length} of {list()?.length ?? 0} reports · the lab's research rounds in full, with their tables and charts</span>
        </div>
        <Show when={list.error}><div class="err">{msg(list.error)}</div></Show>
        <div class="pane">
          <table class="grid" data-testid="dump-list">
            <thead><tr><th>Report</th><th>Rounds</th><th>Date</th><th data-tip="Where the report was first posted. Those GitHub issues are closed: the report lives here now">From</th></tr></thead>
            <tbody>
              <For each={rows()}>{(e) => (
                <tr>
                  <td><button class="doc-link" data-testid="dump-open" onClick={() => setOpenDump(e.id)}>{e.title}</button></td>
                  <td>{e.rounds}</td>
                  <td>{e.date}</td>
                  <td class="dim">{fromLabel(e.source)}</td>
                </tr>
              )}</For>
            </tbody>
          </table>
        </div>
      </>
    }>
      {(id) => <DumpReport id={id()} onBack={() => setOpenDump(null)} />}
    </Show>
  );
}

function DumpReport(props: { id: string; onBack: () => void }) {
  const [doc] = createResource(() => props.id, (id) => call<ResearchDumpDoc>("research_dump_doc", { id }));
  const [info, setInfo] = createSignal("");
  const images = createMemo(() => new Map((doc()?.images ?? []).map((i) => [i.path, `data:image/svg+xml;charset=utf-8,${encodeURIComponent(i.svg)}`])));
  // Only plain https links open (in the system browser), and the app opens only those a
  // compiled-in report makes; anything else is a path in the repository.
  const open = (url: string) => {
    if (/^https:\/\/[^\s]+$/.test(url)) void call("open_url", { url }).then(() => setInfo(`opened ${url} in your browser`)).catch((e) => setInfo(msg(e)));
    else setInfo(`${url} is a path in the repository`);
  };
  return (
    <>
      <div class="doc-bar">
        <button class="btn" data-testid="dump-back" onClick={props.onBack}>Back to Research dump</button>
        <span class="pdf-msg">{info()}</span>
      </div>
      <Show when={doc()} fallback={<div class="empty">{doc.error ? msg(doc.error) : "loading report…"}</div>}>
        {(d) => (
          <article class="pane sheet dump" data-testid="dump-report">
            <h2>{d().entry.title}</h2>
            <div class="meta">Rounds {d().entry.rounds} · {d().entry.date} · {fromLabel(d().entry.source)}</div>
            <MdDoc text={d().markdown} image={(src) => images().get(src) ?? null} onLink={open} />
          </article>
        )}
      </Show>
    </>
  );
}

/** How much a backtest on today's S&P 500 list flatters itself: the members on a start date
 *  against the latest list, and how many start-date members the price cache can serve. */
function Survivorship() {
  const [date, setDate] = createSignal("2005-01-03");
  const [asked, setAsked] = createSignal("2005-01-03");
  const [r] = createResource(asked, (d) => call<SurvivorshipSummary>("survivorship", { date: d }));
  const share = (n: number, d: number) => (d > 0 ? `${Math.round((100 * n) / d)}%` : "");
  return (
    <>
      <div class="lab-filters">
        <label>Start date
          <input data-testid="surv-date" type="date" value={date()} onInput={(e) => setDate(e.currentTarget.value)} />
        </label>
        <button class="btn" data-testid="surv-check" onClick={() => setAsked(date())}>Check</button>
        <span class="dim">S&P 500 members on the start date vs the latest list: what a backtest on today's list flatters</span>
      </div>
      <Show when={r.error}><div class="err">{msg(r.error)}</div></Show>
      <Show when={r()} fallback={<Show when={r.loading}><div class="empty">loading membership…</div></Show>}>
        {(s) => (
          <div class="pane" data-testid="surv-result">
            <table class="grid">
              <thead><tr><th></th><th>names</th><th>share</th></tr></thead>
              <tbody>
                <tr><td>Members on {s().date}</td><td>{s().start_count}</td><td></td></tr>
                <tr><td>Members on {s().file_last} (latest in the file)</td><td>{s().today_count}</td><td></td></tr>
                <tr><td>Today's members that were not members on {s().date}</td><td>{s().joined_since.length}</td><td>{share(s().joined_since.length, s().today_count)} of today's list</td></tr>
                <tr><td>{s().date} members that have since left</td><td>{s().left_since.length}</td><td>{share(s().left_since.length, s().start_count)} of the {s().date} list</td></tr>
              </tbody>
            </table>
            <table class="grid">
              <thead><tr><th>Prices for the {s().date} members</th><th>members</th></tr></thead>
              <tbody>
                <tr><td>full history in the cache</td><td>{s().prices_full}</td></tr>
                <tr><td>partial (starts late or stops early)</td><td>{s().prices_partial}</td></tr>
                <tr><td>no data</td><td>{s().prices_no_data}</td></tr>
                <tr><td>not checked</td><td>{s().prices_unchecked}</td></tr>
              </tbody>
            </table>
            <p class="dim">Prices: {s().prices_checked}. A backtest on today's list holds the names that joined since {s().date} from day one, picked with hindsight, and never holds the ones that left, which include the failures: its results are an upper bound. Run <code>bm-lab --universe sp500pit --from {s().date}</code> to backtest the factor baskets on the {s().date} members instead.</p>
            <details><summary>Left since {s().date} ({s().left_since.length})</summary><p class="dim">{s().left_since.join(", ")}</p></details>
            <details><summary>Joined since {s().date} ({s().joined_since.length})</summary><p class="dim">{s().joined_since.join(", ")}</p></details>
            <p class="dim">{s().attribution} · file {s().file_first} to {s().file_last} · membership from {s().origin}</p>
          </div>
        )}
      </Show>
    </>
  );
}
