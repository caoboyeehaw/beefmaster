import { For, Show } from "solid-js";
import { ConnectionsWeb } from "../components/ConnectionsWeb";
import { call } from "../lib/backend";
import { dateStr, instLabel, num, pnlClass, signed, timeStr, usd } from "../lib/fmt";
import { createPoll } from "../lib/poll";
import { accountId, accounts, setAccountId } from "../lib/store";
import type { JournalEntry, Order } from "../lib/types";

export function Monitor() {
  const orders = createPoll(() => call<Order[]>("orders", { account: accountId(), limit: 50 }), 4000);
  const journal = createPoll(() => call<JournalEntry[]>("journal", { limit: 100 }), 4000);
  const acct = () => accounts().find((a) => a.id === accountId());

  return (
    <div class="tab monitor" data-testid="view-monitor">
      <ConnectionsWeb />
      <section class="pane" style={{ "grid-area": "accts" }}>
        <h3>Accounts</h3>
        <div class="acct-grid" data-testid="accounts-grid">
          <For each={accounts()} fallback={<div class="empty">no accounts</div>}>
            {(a) => {
              const day = a.equity - a.day_start_equity;
              return (
                <button class="acct" classList={{ sel: a.id === accountId() }} data-testid={`account-${a.id}`} onClick={() => setAccountId(a.id)}>
                  <div class="acct-h"><b>{a.label || a.id}</b><Show when={a.halted}><span class="badge halt">HALTED</span></Show></div>
                  <div class="acct-eq">{usd(a.equity)}</div>
                  <div class={`acct-d ${pnlClass(day)}`}>{signed(day)} day</div>
                  <div class="acct-m dim">cash {usd(a.cash, 0)} · realized {usd(a.realized, 0)} · {a.positions.length} pos</div>
                </button>
              );
            }}
          </For>
        </div>
      </section>

      <section class="pane" style={{ "grid-area": "pos" }}>
        <h3>Positions <span class="dim">{acct()?.id}</span></h3>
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
        <h3>Orders <span class="dim">{accountId()}</span></h3>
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
