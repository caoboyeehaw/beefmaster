// Which pool (paper account) to view or trade with. Shared by the top bar and the Trade ticket.
import { For } from "solid-js";
import { usd } from "../lib/fmt";
import { accountId, accounts, setAccountId } from "../lib/store";

export function PoolSelect(props: { label: string; testid: string; class?: string; equity?: boolean }) {
  return (
    <label class={props.class ?? "pool-sel"} data-tip="Pool of paper money: orders and the account figures use this pool">
      {props.label}
      <select data-testid={props.testid} value={accountId()} onChange={(e) => setAccountId(e.currentTarget.value)}>
        <For each={accounts().length ? accounts() : [{ id: accountId(), label: accountId(), equity: 0 }]}>
          {(a) => <option value={a.id} selected={a.id === accountId()}>{a.label || a.id}{props.equity && a.equity ? ` · ${usd(a.equity, 0)}` : ""}</option>}
        </For>
      </select>
    </label>
  );
}
