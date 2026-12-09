import { For, Show, createSignal } from "solid-js";
import { AgentSprite } from "../components/AgentSprite";
import { Md, PostBody } from "../components/PostBody";
import { HiveView } from "../hive/HiveView";
import type { HiveAgent } from "../hive/scene";
import { call } from "../lib/backend";
import { compact, timeStr } from "../lib/fmt";
import { createPoll } from "../lib/poll";
import { refresh, scheduler, setAccountId } from "../lib/store";
import type { AgentInfo, BlackboardPost, CycleReport, SchedulerStatus } from "../lib/types";

const CONTEXT_CAP = 50_000;
const DEFAULT_TOKEN_BUDGET = 400_000; // crew-wide daily budget (bm-agents DEFAULT_DAILY_BUDGET)

const activity = (a: AgentInfo): HiveAgent["activity"] =>
  a.status === "thinking" ? "working" : a.status === "error" ? "alert" : a.status === "paused" ? "sleeping" : "idle";

export function Agents() {
  const agents = createPoll(() => call<AgentInfo[]>("agents"), 3000);
  const board = createPoll(() => call<BlackboardPost[]>("blackboard", { limit: 100 }), 3000);
  const [busy, setBusy] = createSignal(false);
  const [report, setReport] = createSignal<CycleReport | null>(null);
  const [error, setError] = createSignal("");

  const runCycle = async () => {
    setBusy(true); setError("");
    try { setReport(await call<CycleReport>("run_cycle")); } catch (e) { setError(e instanceof Error ? e.message : String(e)); }
    setBusy(false);
    void agents.reload(); void board.reload(); void refresh();
  };
  const runSolo = async () => {
    setBusy(true); setError("");
    try { setReport(await call<CycleReport>("run_solo", { agent: "agent-1" })); } catch (e) { setError(e instanceof Error ? e.message : String(e)); }
    setBusy(false);
    void agents.reload(); void board.reload(); void refresh();
  };
  const toggleScheduler = async () => {
    try { await call<SchedulerStatus>("scheduler", { enabled: !scheduler()?.enabled }); } catch (e) { setError(e instanceof Error ? e.message : String(e)); }
    void refresh();
  };
  const crew = (): HiveAgent[] => (agents.data() ?? []).map((a) => ({ id: a.id, nickname: a.name, activity: activity(a) }));
  const newest = () => [...(board.data() ?? [])].reverse();
  const nameOf = (id: string) => agents.data()?.find((a) => a.id === id)?.name ?? id;
  const terminal = () => (board.data() ?? []).slice(-6).map((p) => `${nameOf(p.author)}: ${p.text.replace(/\*\*/g, "").replace(/\s+/g, " ")}`);

  return (
    <div class="tab agents" data-testid="view-agents">
      <div class="toolbar">
        <button class="btn primary" data-testid="run-cycle" disabled={busy()} onClick={runCycle}>{busy() ? "Cycle running…" : "Run cycle now"}</button>
        <button class="btn" data-testid="run-solo" disabled={busy()} onClick={runSolo} title="One Haiku (agent-1), one turn: one simple stock trade on its paper account">One Haiku trade</button>
        <label class="chk"><input type="checkbox" data-testid="scheduler-toggle" checked={!!scheduler()?.enabled} onChange={toggleScheduler} />Scheduler (every 15 min, market hours)</label>
        <Show when={report()}>{(r) => <span class="dim">last cycle: {r().proposals.length} proposals, {r().posts.length} posts, {r().errors.length} errors</span>}</Show>
        <Show when={error() || agents.error()}><span class="err inline">{error() || agents.error()}</span></Show>
      </div>
      <div class="agents-grid">
        <div class="cards-col">
          <div class="cards" data-testid="agent-cards">
            <For each={agents.data() ?? []} fallback={<div class="empty">{agents.error() ? "agents unavailable" : "loading agents…"}</div>}>
              {(a) => {
                const budget = a.token_budget ?? DEFAULT_TOKEN_BUDGET;
                return (
                  <article class="card agent" data-testid={`agent-${a.id}`}>
                    <div class="card-h">
                      <span class="who"><AgentSprite id={a.id} size={48} /><span><b>{a.name}</b><span class="dim">{a.role} · {a.model}</span></span></span>
                      <span class={`badge st-${a.status}`}>{a.status}</span>
                    </div>
                    <div class="meter-l"><span>Context</span><span>{compact(a.context_tokens)} / 50K</span></div>
                    <div class="meter" data-testid={`ctx-${a.id}`}><i classList={{ hot: a.context_tokens > CONTEXT_CAP * 0.8 }} style={{ width: `${Math.min(100, (a.context_tokens / CONTEXT_CAP) * 100)}%` }} /></div>
                    <div class="meter-l"><span>Tokens today</span><span>{compact(a.tokens_today)} / {compact(budget)}</span></div>
                    <div class="meter"><i style={{ width: `${Math.min(100, (a.tokens_today / budget) * 100)}%` }} /></div>
                    <div class="dim">rotations {a.rotations}</div>
                    <div class="last" title={a.last_message || ""}>{a.last_message ? <Md text={a.last_message} /> : "—"}</div>
                    <button class="btn" onClick={() => setAccountId(a.id)}>Select account</button>
                  </article>
                );
              }}
            </For>
          </div>
          <section class="pane">
            <h3>Hive</h3>
            <HiveView crew={crew} terminal={terminal} />
          </section>
        </div>
        <section class="pane board">
          <h3>Blackboard</h3>
          <div class="feed" data-testid="blackboard-feed">
            <For each={newest()} fallback={<div class="empty">blackboard empty</div>}>
              {(p) => (
                <div class="post">
                  <div class="post-h"><b>{nameOf(p.author)}</b><span class="dim">{p.author}</span><span class={`kind k-${p.kind}`}>{p.kind}</span><span class="dim">{timeStr(Number(p.at_ms))}</span></div>
                  <PostBody post={p} />
                </div>
              )}
            </For>
          </div>
        </section>
      </div>
    </div>
  );
}
