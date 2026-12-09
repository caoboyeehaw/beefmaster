// A pool's mix: shares owned by blends and catalog stock strategies. The rest is the agents'
// share, which the backend enforces on agent orders. "Rebalance now" trades each share to its
// targets through the paper broker (risk checks apply).
import { For, Show, createSignal, onCleanup, onMount } from "solid-js";
import { call } from "../lib/backend";
import { num } from "../lib/fmt";
import { blends, catalog, loadBlends, loadCatalog, poolLabel, poolMixes, refresh } from "../lib/store";
import type { Sleeve } from "../lib/bindings/Sleeve";
import type { SleeveKind } from "../lib/bindings/SleeveKind";
import type { Order } from "../lib/types";

interface Row { kind: SleeveKind; id: string; pct: number; held: Record<string, number> }

export function MixEditor(props: { pool: string; onClose: () => void }) {
  const current = () => poolMixes().find((m) => m.pool === props.pool)?.sleeves ?? [];
  const [rows, setRows] = createSignal<Row[]>(current().map((s) => ({ ...s })));
  const [error, setError] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  const [report, setReport] = createSignal<{ orders: Order[]; notes: string[] } | null>(null);
  const stocks = () => catalog().filter((s) => s.category === "equity");
  const total = () => rows().reduce((k, r) => k + (Number(r.pct) || 0), 0);
  const agentsPct = () => Math.max(0, 100 - total());
  const name = (r: Row) => (r.kind === "blend" ? blends().find((b) => b.id === r.id)?.name : stocks().find((s) => s.id === r.id)?.name) ?? r.id;
  const set = (i: number, patch: Partial<Row>) => setRows(rows().map((r, k) => (k === i ? { ...r, ...patch } : r)));
  const add = (kind: SleeveKind) => {
    const id = kind === "blend" ? blends()[0]?.id : stocks()[0]?.id;
    if (id) setRows([...rows(), { kind, id, pct: Math.min(20, agentsPct()) || 10, held: {} }]);
  };

  onMount(() => {
    void loadBlends();
    if (!catalog().length) void loadCatalog();
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") props.onClose(); };
    window.addEventListener("keydown", onKey);
    onCleanup(() => window.removeEventListener("keydown", onKey));
  });

  const save = async () => {
    setError("");
    try {
      const sleeves: Sleeve[] = rows().map((r) => ({ kind: r.kind, id: r.id, pct: Number(r.pct), held: {} }));
      await call("set_pool_mix", { pool: props.pool, sleeves });
      await loadBlends();
      return true;
    } catch (e) { setError(String(e)); return false; }
  };
  const rebalance = async () => {
    setBusy(true); setReport(null);
    if (await save()) {
      try {
        setReport(await call<{ orders: Order[]; notes: string[] }>("rebalance_pool", { pool: props.pool }));
        await Promise.all([loadBlends(), refresh()]);
      } catch (e) { setError(String(e)); }
    }
    setBusy(false);
  };

  return (
    <div class="chat-modal-bg" data-testid="mix-editor" onMouseDown={(e) => { if (e.target === e.currentTarget) props.onClose(); }}>
      <div class="agent-ed mix-ed" role="dialog" aria-label={`Mix of ${poolLabel(props.pool)}`}>
        <b>Mix of {poolLabel(props.pool)}</b>
        <p class="dim small">
          Give blends and stock strategies a share of this pool. Each trades only its share; the pool's agents
          keep the rest and their orders are held past it.
        </p>
        <Show when={error()}><div class="err" data-testid="mix-error">{error()}</div></Show>
        <table class="grid mix-rows">
          <thead><tr><th>Type</th><th>Blend or strategy</th><th class="r">Share</th><th>Holds</th><th></th></tr></thead>
          <tbody>
            <For each={rows()}>
              {(r, i) => (
                <tr data-testid={`mix-row-${i()}`}>
                  <td>
                    <select value={r.kind} onChange={(e) => { const kind = e.currentTarget.value as SleeveKind; set(i(), { kind, id: (kind === "blend" ? blends()[0]?.id : stocks()[0]?.id) ?? "", held: {} }); }}>
                      <option value="blend" selected={r.kind === "blend"}>Blend</option>
                      <option value="strategy" selected={r.kind === "strategy"}>Strategy</option>
                    </select>
                  </td>
                  <td>
                    <select value={r.id} data-testid={`mix-id-${i()}`} onChange={(e) => set(i(), { id: e.currentTarget.value, held: {} })}>
                      <For each={r.kind === "blend" ? blends().map((b) => [b.id, b.name]) : stocks().map((s) => [s.id, s.name])}>
                        {([id, n]) => <option value={id} selected={id === r.id}>{n}</option>}
                      </For>
                    </select>
                  </td>
                  <td class="r"><input type="number" min={1} max={100} class="bl-num" value={r.pct} data-testid={`mix-pct-${i()}`} onInput={(e) => set(i(), { pct: Number(e.currentTarget.value) })} />%</td>
                  <td class="dim small">{Object.entries(r.held).map(([s, q]) => `${num(q, 0)} ${s}`).join(", ") || "—"}</td>
                  <td><button class="icon-btn" data-tip={`Remove ${name(r)}; shares it holds stay in the pool as the agents'`} onClick={() => setRows(rows().filter((_, k) => k !== i()))}>✕</button></td>
                </tr>
              )}
            </For>
            <tr class="mix-agents"><td colSpan={2}>Agents in this pool</td><td class="r" data-testid="mix-agents-pct"><b>{num(agentsPct(), 0)}%</b></td><td colSpan={2} class="dim small">{total() > 100 ? "over 100%: lower a share" : "the rest"}</td></tr>
          </tbody>
        </table>
        <div class="confirm-btns mix-btns">
          <button class="btn" data-testid="mix-add-blend" disabled={!blends().length} onClick={() => add("blend")}>+ Blend</button>
          <button class="btn" data-testid="mix-add-strategy" onClick={() => add("strategy")}>+ Strategy</button>
          <div class="grow" />
          <button class="btn" onClick={props.onClose}>Close</button>
          <button class="btn" data-testid="mix-rebalance" disabled={busy() || !rows().length} data-tip="Save, then trade each share to its targets now" onClick={() => void rebalance()}>{busy() ? "Rebalancing…" : "Rebalance now"}</button>
          <button class="btn primary" data-testid="mix-save" onClick={async () => { if (await save()) props.onClose(); }}>Save</button>
        </div>
        <Show when={report()}>
          {(r) => (
            <div class="mix-report" data-testid="mix-report">
              <b>{r().orders.filter((o) => o.status === "filled").length} filled, {r().orders.filter((o) => o.status === "rejected").length} rejected</b>
              <For each={r().orders}>{(o) => <div class={o.status === "filled" ? "up" : "down"}>{o.status.toUpperCase()} {o.request.legs.map((l) => `${l.side} ${l.qty} ${l.instrument.symbol}`).join(", ")}{o.reject_reasons.length ? ` (${o.reject_reasons.join("; ")})` : ""}</div>}</For>
              <For each={r().notes}>{(n) => <div class="dim small">{n}</div>}</For>
            </div>
          )}
        </Show>
      </div>
    </div>
  );
}
