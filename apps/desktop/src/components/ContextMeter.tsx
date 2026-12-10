// Context meter with a per-agent limit and reset, shared by trading agents (Agents) and
// researchers (Lab). Resetting never touches the agent's skill file: the next turn re-reads it.
import { Show, createSignal } from "solid-js";
import { call } from "../lib/backend";
import { compact } from "../lib/fmt";
import { ask } from "./Confirm";

const MIN_K = 10;
const MAX_K = 1000;

export function ContextMeter(props: {
  id: string;
  name: string;
  tokens: number;
  /** Effective limit (the agent's own, or the default). */
  cap: number;
  /** The agent's own limit; 0 = default. */
  own: number;
  defaultCap: number;
  /** Trading agents can carry a summary into the fresh session; researchers start clean. */
  summary: boolean;
  tip: string;
  /** Save a new limit (tokens; 0 = default). */
  onCap: (tokens: number) => Promise<unknown>;
  onDone: () => void;
  testid: string;
}) {
  const [editing, setEditing] = createSignal(false);
  const [err, setErr] = createSignal("");
  const run = async (f: () => Promise<unknown>) => {
    setErr("");
    try { await f(); } catch (e) { setErr(e instanceof Error ? e.message : String(e)); }
    props.onDone();
  };
  const reset = (keep: boolean) => run(() => call("reset_agent_context", { agent: props.id, keep_summary: keep }));
  const clear = async () => {
    if (await ask(`Clear ${props.name}'s context?`, `${props.name} starts a fresh session with no memory of its earlier turns or chat. Its skill file stays.`, "Clear")) void reset(false);
  };
  const save = (v: string) => {
    setEditing(false);
    const k = Number(v.trim() || "0");
    if (!Number.isFinite(k)) return;
    const tokens = k <= 0 ? 0 : Math.round(k) * 1000;
    if (tokens !== props.own) void run(() => props.onCap(tokens));
  };
  return (
    <>
      <div class="meter-l">
        <span>Context</span>
        <span class="ctx-ctl">
          {compact(props.tokens)} /{" "}
          <Show when={editing()} fallback={
            <button class="linkish" data-testid={`${props.testid}-cap`} data-tip={`Context limit${props.own ? "" : " (default)"}: click to set this agent's own, ${MIN_K}K to ${MAX_K}K; empty or 0 = default ${compact(props.defaultCap)}`} onClick={() => setEditing(true)}>
              {compact(props.cap)}{props.own ? "" : "*"}
            </button>
          }>
            <input class="cap-in" type="number" min={0} max={MAX_K} step={5} autofocus data-testid={`${props.testid}-cap-input`}
              value={props.own ? props.own / 1000 : ""} placeholder={String(props.defaultCap / 1000)}
              onBlur={(e) => save(e.currentTarget.value)}
              onKeyDown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); if (e.key === "Escape") setEditing(false); }} />K
          </Show>
        </span>
      </div>
      <div class="meter" data-testid={props.testid} data-tip={props.tip}>
        <i classList={{ hot: props.tokens > props.cap * 0.8 }} style={{ width: `${Math.min(100, (props.tokens / (props.cap || 1)) * 100)}%` }} />
      </div>
      <div class="row ctx-row">
        <Show when={props.summary}>
          <button class="btn mini" data-testid={`${props.testid}-refresh`} data-tip="Summarize the session and continue in a fresh one: tokens drop, the gist and the skill file stay" onClick={() => void reset(true)}>Refresh context</button>
        </Show>
        <button class="btn mini" data-testid={`${props.testid}-clear`} data-tip="Start a fresh session with no memory of earlier turns; the skill file stays" onClick={() => void clear()}>{props.summary ? "Clear" : "Reset context"}</button>
        <Show when={err()}><span class="err">{err()}</span></Show>
      </div>
    </>
  );
}
