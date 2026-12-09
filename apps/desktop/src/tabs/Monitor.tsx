import { For, Show, createSignal, onMount } from "solid-js";
import { AgentSprite } from "../components/AgentSprite";
import { ask } from "../components/Confirm";
import { MixEditor } from "../components/MixEditor";
import { call } from "../lib/backend";
import { dateStr, instLabel, num, pnlClass, signed, timeStr, usd } from "../lib/fmt";
import { createPoll } from "../lib/poll";
import { accountId, accounts, agents, blends, catalog, loadBlends, loadCatalog, openBlend, poolLabel, poolMixes, refresh, setAccountId } from "../lib/store";
import type { Account, JournalEntry, Order } from "../lib/types";

export function Monitor() {
  const orders = createPoll(() => call<Order[]>("orders", { account: accountId(), limit: 50 }), 4000);
  const journal = createPoll(() => call<JournalEntry[]>("journal", { limit: 100 }), 4000);
  const acct = () => accounts().find((a) => a.id === accountId());

  return (
    <div class="tab monitor" data-testid="view-monitor">
      <Pools />

      <section class="pane" style={{ "grid-area": "pos" }}>
        <h3>Positions <span class="dim">{acct()?.label ?? accountId()}</span></h3>
        <table class="grid" data-testid="positions-table">
          <thead><tr><th>Instrument</th><th class="r">Qty</th><th class="r">Avg</th><th class="r">Mark</th><th class="r">Value</th><th class="r">Unrealized</th></tr></thead>
          <tbody>
            <For each={acct()?.positions ?? []} fallback={<tr><td colSpan={6} class="empty">flat</td></tr>}>
              {(p) => (
                <tr>
                  <td>{instLabel(p.instrument)}</td><td class="r">{p.qty}</td><td class="r">{num(p.avg_price)}</td><td class="r">{num(p.mark)}</td>
                  <td class="r">{usd(p.market_value)}</td><td class={`r ${pnlClass(p.unrealized)}`}>{signed(p.unrealized)}</td>
                </tr>
              )}
            </For>
          </tbody>
        </table>
      </section>

      <section class="pane" style={{ "grid-area": "ord" }}>
        <h3>Orders <span class="dim">{poolLabel(accountId())}</span></h3>
        <Show when={orders.error()}><div class="err">{orders.error()}</div></Show>
        <table class="grid" data-testid="orders-table">
          <thead><tr><th>Time</th><th>Source</th><th>Legs</th><th>Status</th><th class="r">Cash</th></tr></thead>
          <tbody>
            <For each={orders.data() ?? []} fallback={<tr><td colSpan={5} class="empty">no orders</td></tr>}>
              {(o) => (
                <tr title={o.reject_reasons.join("; ")}>
                  <td>{timeStr(o.at_ms)}</td><td>{o.request.source}</td>
                  <td>{o.request.legs.map((l) => `${l.side[0].toUpperCase()}${l.qty} ${instLabel(l.instrument)}`).join(" / ")}</td>
                  <td class={o.status === "filled" ? "up" : "down"}>{o.status}{o.reject_reasons.length ? `: ${o.reject_reasons[0]}` : ""}</td>
                  <td class="r">{usd(o.net_cash)}</td>
                </tr>
              )}
            </For>
          </tbody>
        </table>
      </section>

      <section class="pane" style={{ "grid-area": "jrn" }}>
        <h3>Journal</h3>
        <div class="feed" data-testid="journal-feed">
          <For each={journal.data() ?? []} fallback={<div class="empty">journal empty</div>}>
            {(j) => (
              <div class="feed-row">
                <span class="dim">{dateStr(j.at_ms / 1000).slice(5)} {timeStr(j.at_ms)}</span>
                <span class={`kind k-${j.kind}`}>{j.kind}</span>
                <span class="dim">{j.account ?? ""}</span>
                <span>{j.summary}</span>
              </div>
            )}
          </For>
        </div>
      </section>
    </div>
  );
}

/** Pools of paper money side by side; each card lists the agents trading in it. */
function Pools() {
  const [adding, setAdding] = createSignal(false);
  const [mixing, setMixing] = createSignal<string | null>(null);
  onMount(() => { void loadBlends(); if (!catalog().length) void loadCatalog(); });
  const [error, setError] = createSignal("");
  const run = async (f: () => Promise<unknown>) => {
    try { await f(); setError(""); await refresh(); } catch (e) { setError(String(e)); }
  };
  const remove = async (a: Account) => {
    const crew = agents().filter((g) => g.pool === a.id).map((g) => g.name);
    const rest = accounts().find((x) => x.id !== a.id);
    const moved = crew.length && rest ? ` ${crew.join(", ")} will move to ${rest.label}.` : "";
    if (!(await ask(`Delete ${a.label}?`, `Its ${usd(a.equity, 0)} of paper money and ${a.positions.length} open positions are removed; its orders stay in the history.${moved}`))) return;
    await run(() => call("delete_pool", { id: a.id }));
  };
  return (
    <section class="pane" style={{ "grid-area": "accts" }}>
      <h3 class="pool-h">
        Pools <span class="dim">paper money the agents trade; click a pool to see its positions and orders</span>
        <div class="grow" />
        <button class="btn" data-testid="pool-add" onClick={() => setAdding(!adding())}>+ New pool</button>
      </h3>
      <Show when={error()}><div class="err">{error()}</div></Show>
      <Show when={adding()}><NewPool onDone={(f) => { setAdding(false); if (f) void run(f); }} /></Show>
      <Show when={mixing()}>{(p) => <MixEditor pool={p()} onClose={() => setMixing(null)} />}</Show>
      <div class="pool-row" data-testid="accounts-grid">
        <For each={accounts()} fallback={<div class="empty">no pools</div>}>
          {(a) => <PoolCard a={a} onMix={() => setMixing(a.id)} onDelete={() => void remove(a)} onRename={(label) => void run(() => call("rename_pool", { id: a.id, label }))} />}
        </For>
      </div>
    </section>
  );
}

function NewPool(props: { onDone: (create?: () => Promise<unknown>) => void }) {
  const [label, setLabel] = createSignal(`Pool ${accounts().length + 1}`);
  const [cash, setCash] = createSignal(100_000);
  return (
    <form class="pool-new" data-testid="pool-new" onSubmit={(e) => { e.preventDefault(); props.onDone(() => call("create_pool", { label: label(), cash: cash() })); }}>
      <label>Name <input value={label()} maxLength={40} onInput={(e) => setLabel(e.currentTarget.value)} data-testid="pool-name" /></label>
      <label data-tip="Paper money only: $1,000 to $10,000,000">Starting cash $ <input type="number" min="1000" max="10000000" step="1000" value={cash()} onInput={(e) => setCash(e.currentTarget.valueAsNumber)} data-testid="pool-cash" /></label>
      <button class="btn primary" type="submit" data-testid="pool-create">Create</button>
      <button class="btn" type="button" onClick={() => props.onDone()}>Cancel</button>
    </form>
  );
}

function PoolCard(props: { a: Account; onMix: () => void; onDelete: () => void; onRename: (label: string) => void }) {
  const [editing, setEditing] = createSignal(false);
  const a = () => props.a;
  const day = () => a().equity - a().day_start_equity;
  const total = () => a().equity - a().starting_cash;
  const crew = () => agents().filter((g) => g.pool === a().id);
  const mix = () => poolMixes().find((m) => m.pool === a().id);
  const sleeveName = (kind: string, id: string) =>
    (kind === "blend" ? blends().find((b) => b.id === id)?.name : catalog().find((s) => s.id === id)?.name) ?? id;
  const commit = (v: string) => { setEditing(false); if (v.trim() && v.trim() !== a().label) props.onRename(v.trim()); };
  return (
    <div class="acct pool" classList={{ sel: a().id === accountId() }} data-testid={`account-${a().id}`} onClick={() => setAccountId(a().id)}>
      <div class="acct-h">
        <Show when={editing()} fallback={<b onDblClick={() => setEditing(true)} data-tip="Double-click to rename">{a().label || a().id}</b>}>
          <input class="pool-rename" value={a().label} maxLength={40} ref={(el) => queueMicrotask(() => el.select())}
            onClick={(e) => e.stopPropagation()} onBlur={(e) => commit(e.currentTarget.value)}
            onKeyDown={(e) => { if (e.key === "Enter") commit(e.currentTarget.value); if (e.key === "Escape") setEditing(false); }} />
        </Show>
        <Show when={a().halted}><span class="badge halt">HALTED</span></Show>
        <div class="grow" />
        <button class="icon-btn pool-del" data-tip="Delete this pool" data-testid={`pool-del-${a().id}`} onClick={(e) => { e.stopPropagation(); props.onDelete(); }}>
          <svg viewBox="0 0 14 14"><path d="M3 3l8 8M11 3l-8 8" /></svg>
        </button>
      </div>
      <div class="acct-eq">{usd(a().equity)}</div>
      <div class="acct-d"><span class={pnlClass(day())}>{signed(day())} day</span> <span class={`dim ${pnlClass(total())}`}>{signed(total())} total</span></div>
      <div class="acct-m dim">cash {usd(a().cash, 0)} · started {usd(a().starting_cash, 0)} · {a().positions.length} pos</div>
      <div class="pool-mix" data-testid={`pool-mix-line-${a().id}`}>
        <For each={mix()?.sleeves ?? []}>
          {(s) => (
            <span class="mix-chip" data-tip={`${s.kind === "blend" ? "Blend" : "Strategy"}: owns ${s.pct}% of this pool`}
              onClick={(e) => { if (s.kind === "blend") { e.stopPropagation(); openBlend(s.id); } }}>
              {sleeveName(s.kind, s.id)} <span class="mix-pct">{num(s.pct, 0)}%</span>
            </span>
          )}
        </For>
        <span class="mix-chip agents" data-tip="Share the pool's agents may trade">agents <span class="mix-pct">{num(mix()?.agents_pct ?? 100, 0)}%</span></span>
        <div class="grow" />
        <button class="btn mini" data-testid={`pool-mix-${a().id}`} data-tip="Give blends and strategies a share of this pool" onClick={(e) => { e.stopPropagation(); props.onMix(); }}>Mix</button>
      </div>
      <div class="pool-crew">
        <For each={crew()} fallback={<span class="dim">no agents: assign some in Agents</span>}>
          {(g) => <span class="pool-agent" data-tip={`${g.name}, ${g.role}${g.chair ? " (chair: runs the ensemble vote)" : ""}`}><AgentSprite id={g.id} size={22} title={g.name} />{g.name}</span>}
        </For>
      </div>
    </div>
  );
}
