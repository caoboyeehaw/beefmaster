// Action limiter: opened from the top bar, right of the info scheduler. What the agents may
// do (trade at all, orders per cycle, daily token budget) and the risk limits every order
// must pass. The backend validates and saves (limits.json); bm-risk enforces the limits and
// caps how loose they can go.
import { Show, createSignal, onCleanup, onMount } from "solid-js";
import { call } from "../lib/backend";
import type { ActionLimits } from "../lib/bindings/ActionLimits";

export const [actionLimits, setActionLimits] = createSignal<ActionLimits | null>(null);
export const loadActionLimits = () => call<ActionLimits>("action_limits").then(setActionLimits, () => {});

/** Percent field over a fraction (0.05 <-> 5). */
function Pct(props: { label: string; tip: string; value: number; max: number; testid: string; onChange: (v: number) => void }) {
  return (
    <label class="lim-row" data-tip={props.tip}>
      <span>{props.label}</span>
      <span class="lim-in">
        <input type="number" min="0.1" step="0.5" max={props.max * 100} value={+(props.value * 100).toFixed(2)} data-testid={props.testid}
          onChange={(e) => props.onChange(e.currentTarget.valueAsNumber / 100)} />%
      </span>
      <span class="dim">max {props.max * 100}%</span>
    </label>
  );
}

function Num(props: { label: string; tip: string; value: number; min: number; max: number; step?: number; testid: string; onChange: (v: number) => void }) {
  return (
    <label class="lim-row" data-tip={props.tip}>
      <span>{props.label}</span>
      <span class="lim-in">
        <input type="number" min={props.min} max={props.max} step={props.step ?? 1} value={props.value} data-testid={props.testid}
          onChange={(e) => props.onChange(Math.round(e.currentTarget.valueAsNumber))} />
      </span>
      <span class="dim">{props.min.toLocaleString()} to {props.max.toLocaleString()}</span>
    </label>
  );
}

export function LimiterPopup(props: { onClose: () => void }) {
  const [draft, setDraft] = createSignal<ActionLimits | null>(actionLimits());
  const [error, setError] = createSignal("");
  const [saved, setSaved] = createSignal(false);
  const set = (f: (l: ActionLimits) => ActionLimits) => { const d = draft(); if (d) { setDraft(f(d)); setSaved(false); } };
  const risk = (k: keyof ActionLimits["risk"], v: number) => set((l) => ({ ...l, risk: { ...l.risk, [k]: v } }));
  const save = async (l = draft()) => {
    if (!l) return;
    try {
      const out = await call<ActionLimits>("set_action_limits", { limits: l });
      setActionLimits(out); setDraft(out); setError(""); setSaved(true);
    } catch (e) {
      setError(String(e));
    }
  };
  onMount(() => {
    void call<ActionLimits>("action_limits").then((l) => { setActionLimits(l); setDraft(l); }, (e) => setError(String(e)));
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") props.onClose(); };
    const onDown = (e: MouseEvent) => {
      const el = e.target as Element;
      if (!el.closest(".sched-pop") && !el.closest("[data-testid=limiter-status]")) props.onClose();
    };
    window.addEventListener("keydown", onKey);
    document.addEventListener("mousedown", onDown);
    onCleanup(() => { window.removeEventListener("keydown", onKey); document.removeEventListener("mousedown", onDown); });
  });
  return (
    <div class="sched-pop lim-pop" role="dialog" aria-label="Action limiter" data-testid="limiter-popup">
      <div class="sched-pop-h">
        <b>Action limiter</b>
        <span class="dim">what the agents may do</span>
        <div class="grow" />
        <Show when={draft()}>
          {(l) => (
            <button class="btn" classList={{ on: l().agents_can_trade, off: !l().agents_can_trade }} data-testid="limiter-agents-toggle"
              data-tip="Off: agent proposals are posted as held and never submitted. Your own orders still go through."
              onClick={() => void save({ ...l(), agents_can_trade: !l().agents_can_trade })}>
              Agent trading {l().agents_can_trade ? "on" : "off"}
            </button>
          )}
        </Show>
      </div>
      <Show when={error()}><div class="err">{error()}</div></Show>
      <Show when={draft()} fallback={<div class="dim">loading…</div>}>
        {(l) => (
          <>
            <h4>Agents</h4>
            <Num label="Agent orders per cycle" testid="limit-orders-per-cycle" min={0} max={100} value={l().max_agent_orders_per_cycle}
              tip="Most agent orders submitted in one crew cycle or solo turn; the rest are held and posted to the blackboard."
              onChange={(v) => set((x) => ({ ...x, max_agent_orders_per_cycle: v }))} />
            <Num label="Daily token budget" testid="limit-token-budget" min={10_000} max={50_000_000} step={10_000} value={l().daily_token_budget}
              tip="Claude tokens the trading crew may spend per day, all agents together. At the budget the agents pause until tomorrow."
              onChange={(v) => set((x) => ({ ...x, daily_token_budget: v }))} />
            <h4>Every order (yours and the agents'), per pool</h4>
            <Pct label="Max order size" testid="limit-order-pct" max={0.5} value={l().risk.max_order_notional_pct}
              tip="One order's notional value as a share of the pool's equity." onChange={(v) => risk("max_order_notional_pct", v)} />
            <Pct label="Max position size" testid="limit-position-pct" max={0.5} value={l().risk.max_position_pct}
              tip="One position's market value as a share of the pool's equity, after the order fills." onChange={(v) => risk("max_position_pct", v)} />
            <Pct label="Daily loss halt" testid="limit-daily-loss" max={0.2} value={l().risk.max_daily_loss_pct}
              tip="A pool that loses this much since today's open is halted: no new orders until tomorrow." onChange={(v) => risk("max_daily_loss_pct", v)} />
            <Num label="Max open positions" testid="limit-open-positions" min={1} max={100} value={l().risk.max_open_positions}
              tip="Most positions one pool may hold at once." onChange={(v) => risk("max_open_positions", v)} />
            <div class="lim-foot">
              <span class="dim">The kill switch still stops everything. Limits are checked in code on every order.</span>
              <div class="grow" />
              <Show when={saved()}><span class="dim">saved</span></Show>
              <button class="btn primary" data-testid="limiter-save" onClick={() => void save()}>Save</button>
            </div>
          </>
        )}
      </Show>
    </div>
  );
}
