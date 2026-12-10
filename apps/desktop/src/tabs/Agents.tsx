import { For, Show, createSignal, onMount } from "solid-js";
import { AgentEditor, type RolePreset } from "../components/AgentEditor";
import { AgentSprite } from "../components/AgentSprite";
import { ContextMeter } from "../components/ContextMeter";
import { ask } from "../components/Confirm";
import { Md, PostBody } from "../components/PostBody";
import { HiveView } from "../hive/HiveView";
import { speciesOf } from "../lib/animals";
import type { HiveAgent } from "../hive/scene";
import { call } from "../lib/backend";
import { compact, timeStr } from "../lib/fmt";
import { createPoll } from "../lib/poll";
import { accounts, blends, chatWith, loadBlends, openBlend, openChat, poolLabel, refresh, scheduler, setAccountId } from "../lib/store";
import type { AgentInfo, BlackboardPost, CycleReport, ResearchAgent, RoundStatus, SchedulerStatus } from "../lib/types";
import type { Link } from "../lib/bindings/Link";

const CONTEXT_CAP = 50_000; // crew default (bm-agents CONTEXT_CAP)
const DEFAULT_TOKEN_BUDGET = 400_000; // crew-wide daily budget (bm-agents DEFAULT_DAILY_BUDGET)

const speciesName = (a: AgentInfo) => speciesOf(a.id, a.animal).name.toLowerCase();

/** A researcher stays at its bench for the whole round it works in, not only during its turns. */
const researchActivity = (r: ResearchAgent, round: boolean): HiveAgent["activity"] =>
  r.status === "working" || (round && r.enabled) ? "working" : r.status === "error" ? "alert" : r.status === "disabled" ? "sleeping" : "idle";

/** The Claude CLI said the plan's usage is used up (5-hour or weekly limit, out of credits). */
const USAGE_LIMIT = /hit your .{0,30}limit|usage limit|rate.?limit|limit .{0,20}resets|out of (extra )?usage|credit balance/i;

const activity = (a: AgentInfo): HiveAgent["activity"] =>
  a.status === "thinking" ? "working" : a.status === "error" ? "alert" : a.status === "paused" ? "sleeping" : "idle";

export function Agents() {
  onMount(() => void loadBlends());
  const agents = createPoll(() => call<AgentInfo[]>("agents"), 3000);
  const board = createPoll(() => call<BlackboardPost[]>("blackboard", { limit: 100 }), 3000);
  const researchers = createPoll(() => call<ResearchAgent[]>("research_agents"), 4000);
  const round = createPoll(() => call<RoundStatus>("research_status"), 4000);
  const links = createPoll(() => call<Link[]>("connections"), 30000);
  /** No Claude at all (CLI missing or logged out): everyone is unemployed. */
  const noClaude = () => (links.data() ?? []).some((l) => (l.id === "claude_cli" || l.id === "claude_account") && l.state === "missing");
  const mood = (error: boolean, text: string): HiveAgent["mood"] => (noClaude() ? "unemployed" : error && USAGE_LIMIT.test(text) ? "dementia" : undefined);
  const [busy, setBusy] = createSignal(false);
  const [report, setReport] = createSignal<CycleReport | null>(null);
  const [error, setError] = createSignal("");
  const [editing, setEditing] = createSignal<AgentInfo | "new" | null>(null);
  const [crewCfg, setCrewCfg] = createSignal<{ ensemble_pool: string; role_presets: RolePreset[] }>({ ensemble_pool: "", role_presets: [] });
  const loadCfg = () => call<{ ensemble_pool: string; role_presets: RolePreset[] }>("crew_settings").then(setCrewCfg, () => {});
  void loadCfg();
  const reloadAll = () => { void agents.reload(); void refresh(); void loadCfg(); };
  const act = async (f: () => Promise<unknown>) => {
    try { await f(); setError(""); } catch (e) { setError(e instanceof Error ? e.message : String(e)); }
    reloadAll();
  };
  const remove = async (a: AgentInfo) => {
    if (!(await ask(`Delete ${a.name}?`, `${a.name} the ${speciesName(a)} leaves the crew. Its blackboard posts stay, and its pool (${poolLabel(a.pool)}) keeps its money and positions.`))) return;
    await act(() => call("delete_agent", { id: a.id }));
  };

  const runCycle = async () => {
    setBusy(true); setError("");
    try { setReport(await call<CycleReport>("run_cycle")); } catch (e) { setError(e instanceof Error ? e.message : String(e)); }
    setBusy(false);
    void agents.reload(); void board.reload(); void refresh();
  };
  const runSolo = async () => {
    setBusy(true); setError("");
    try { setReport(await call<CycleReport>("run_solo", { agent: agents.data()?.[0]?.id })); } catch (e) { setError(e instanceof Error ? e.message : String(e)); }
    setBusy(false);
    void agents.reload(); void board.reload(); void refresh();
  };
  const toggleScheduler = async () => {
    try { await call<SchedulerStatus>("scheduler", { enabled: !scheduler()?.enabled }); } catch (e) { setError(e instanceof Error ? e.message : String(e)); }
    void refresh();
  };
  const crew = (): HiveAgent[] => [
    ...(agents.data() ?? []).map((a) => ({ id: a.id, nickname: a.name, activity: activity(a), team: "trading" as const, animal: a.animal, colors: a.colors, mood: mood(a.status === "error", a.last_message) })),
    ...(researchers.data() ?? []).map((r) => ({ id: r.id, nickname: r.name, team: "research" as const, activity: researchActivity(r, !!round.data()?.running), mood: mood(!!r.last_error, r.last_error) })),
  ];
  const anyName = (id: string) => agents.data()?.find((a) => a.id === id)?.name ?? researchers.data()?.find((r) => r.id === id)?.name ?? id;
  /** Stationed at a desk from the Hive: open the first agent's chat asking for the job. */
  const onOrder = (ids: string[], station: string) => {
    const n = anyName(ids[0]);
    const others = ids.slice(1).map(anyName);
    openChat(ids[0], `${n}${others.length ? ` (with ${others.join(", ")})` : ""} is at ${station}. What do you want ${n} to do?`);
  };
  const newest = () => [...(board.data() ?? [])].reverse();
  const nameOf = anyName;
  const terminal = () => (board.data() ?? []).slice(-6).map((p) => `${nameOf(p.author)}: ${p.text.replace(/\*\*/g, "").replace(/\s+/g, " ")}`);

  return (
    <div class="tab agents" data-testid="view-agents">
      <div class="toolbar">
        <button class="btn primary" data-testid="run-cycle" disabled={busy()} onClick={runCycle} data-tip="Every agent takes one turn now: ideas, backtests, proposals, votes">{busy() ? "Cycle running…" : "Run cycle now"}</button>
        <button class="btn" data-testid="run-solo" disabled={busy()} onClick={runSolo} title="The first agent, one turn: one simple stock trade in its pool">One Haiku trade</button>
        <button class="btn" data-testid="agent-add" onClick={() => setEditing("new")} data-tip="Add a trading agent: pick an animal, colors, role and pool">+ Add agent</button>
        <label class="chk" data-tip="Pool the chair's ensemble orders go to">Ensemble pool
          <select data-testid="ensemble-pool" value={crewCfg().ensemble_pool} onChange={(e) => { const pool = e.currentTarget.value; void act(() => call("set_ensemble_pool", { pool })); }}>
            <For each={accounts()}>{(p) => <option value={p.id} selected={p.id === crewCfg().ensemble_pool}>{p.label}</option>}</For>
          </select>
        </label>
        <label class="chk" data-tip="Run a crew cycle automatically during US market hours (interval in the top-bar scheduler)"><input type="checkbox" data-testid="scheduler-toggle" checked={!!scheduler()?.enabled} onChange={toggleScheduler} />Scheduler ({scheduler()?.cycle_minutes ?? 15} min, market hours)</label>
        <Show when={report()}>{(r) => <span class="dim">last cycle: {r().proposals.length} proposals, {r().posts.length} posts, {r().errors.length} errors</span>}</Show>
        <Show when={error() || agents.error()}><span class="err inline">{error() || agents.error()}</span></Show>
      </div>
      <div class="agents-split">
        <div class="agents-left" data-testid="agents-left">
          <div class="agent-list" data-testid="agent-cards">
            <For each={agents.data() ?? []} fallback={<div class="empty">{agents.error() ? "agents unavailable" : "loading agents…"}</div>}>
              {(a) => {
                const budget = a.token_budget ?? DEFAULT_TOKEN_BUDGET;
                return (
                  <article class="card agent" classList={{ chatting: chatWith() === a.id }} data-testid={`agent-${a.id}`}>
                    <div class="card-h">
                      <span class="who"><AgentSprite id={a.id} size={48} /><span><b>{a.name}{a.chair ? " · chair" : ""}</b><span class="dim">{speciesName(a)} · {a.role} · {a.model}</span></span></span>
                      <span class={`badge st-${a.status}`} data-tip="idle, thinking (in a turn), paused (budget used up) or error">{a.status}</span>
                    </div>
                    <ContextMeter id={a.id} name={a.name} tokens={a.context_tokens} cap={a.context_cap || CONTEXT_CAP}
                      own={a.context_cap === CONTEXT_CAP ? 0 : a.context_cap} defaultCap={CONTEXT_CAP} summary testid={`ctx-${a.id}`}
                      tip={`The trading session's context; at ${compact(a.context_cap || CONTEXT_CAP)} it is summarized and a fresh session starts`}
                      onCap={(context_cap) => call("update_agent", { id: a.id, patch: { context_cap } })} onDone={() => void agents.reload()} />
                    <div class="meter-l"><span>Tokens today</span><span>{compact(a.tokens_today)} / {compact(budget)}</span></div>
                    <div class="meter" data-tip="Share of today's crew token budget this agent used"><i style={{ width: `${Math.min(100, (a.tokens_today / budget) * 100)}%` }} /></div>
                    <div class="dim agent-blend">rotations {a.rotations}
                      <span class="grow" />
                      <select value={a.blend} data-testid={`agent-blend-${a.id}`} data-tip="Behavior tree this agent walks every turn (build them in Blend)" onChange={(e) => { const blend = e.currentTarget.value; void act(() => call("update_agent", { id: a.id, patch: { blend } })); }}>
                        <option value="">no blend</option>
                        <For each={blends()}>{(b) => <option value={b.id} selected={b.id === a.blend}>blend: {b.name}</option>}</For>
                      </select>
                      <Show when={a.blend}><button class="btn mini" data-tip="Open this blend" onClick={() => openBlend(a.blend)}>Open</button></Show>
                    </div>
                    <div class="last" title={a.last_message || ""}>{a.last_message ? <Md text={a.last_message} /> : "—"}</div>
                    <div class="row">
                      <button class="btn" onClick={() => openChat(a.id)} data-testid={`chat-${a.id}`} data-tip={`Open a chat window with ${a.name}`}>Chat</button>
                      <select class="agent-pool" value={a.pool} data-testid={`agent-pool-${a.id}`} data-tip="Pool this agent trades in" onChange={(e) => { const pool = e.currentTarget.value; void act(() => call("update_agent", { id: a.id, patch: { pool } })); }}>
                        <For each={accounts()}>{(p) => <option value={p.id} selected={p.id === a.pool}>{p.label}</option>}</For>
                      </select>
                      <button class="btn" onClick={() => setAccountId(a.pool)} data-tip="Show this agent's pool in the top bar and Monitor">View pool</button>
                      <div class="grow" />
                      <button class="btn" onClick={() => setEditing(a)} data-testid={`edit-${a.id}`} data-tip="Rename, pick another animal or colors, change role">Customize</button>
                      <button class="btn" onClick={() => void remove(a)} data-testid={`delete-${a.id}`} data-tip={`Remove ${a.name} from the crew`}>Delete</button>
                    </div>
                  </article>
                );
              }}
            </For>
          </div>
          <section class="pane research-strip" data-testid="research-strip">
            <h3>Research team <span class="dim">in the lab; backtests only, never trades</span></h3>
            <div class="research-faces">
              <For each={researchers.data() ?? []} fallback={<span class="dim">loading…</span>}>
                {(r) => (
                  <button class="research-face" classList={{ off: !r.enabled }} onClick={() => openChat(r.id)} data-testid={`research-face-${r.id}`} data-tip={`${r.name}, ${r.role} · ${r.model} · ${r.status}. Click to chat.`}>
                    <AgentSprite id={r.id} size={32} title={r.name} />
                    <span>{r.name}</span>
                    <span class={`dot st-${r.status}`} />
                  </button>
                )}
              </For>
            </div>
          </section>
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
        <Show when={editing()}>
          {(ed) => <AgentEditor agent={ed() === "new" ? undefined : (ed() as AgentInfo)} presets={crewCfg().role_presets} onClose={(saved) => { setEditing(null); if (saved) reloadAll(); }} />}
        </Show>
        <section class="pane agents-hive" data-testid="agents-hive">
          <div class="hive-h"><h3>Hive</h3><span class="dim">wheel to zoom · drag the floor to move around · click or shift-drag a box to select · drag an animal onto a desk or lab bench to give it a job · right-click sends the selection (idle on the floor 10 s, they head back) · double-click to chat · drop in the lounge to release</span></div>
          <HiveView crew={crew} terminal={terminal} onAgentClick={(id) => openChat(id)} onOrder={onOrder} />
        </section>
      </div>
    </div>
  );
}
