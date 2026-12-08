import { For, Match, Show, Switch, onCleanup, onMount } from "solid-js";
import { backendKind, online } from "./lib/backend";
import { pnlClass, signed, timeStr, usd } from "./lib/fmt";
import { TABS, account, accountId, accounts, killOn, marketQuote, scheduler, setAccountId, setTab, startPolling, tab, toggleKill } from "./lib/store";
import { Agents } from "./tabs/Agents";
import { Analyze } from "./tabs/Analyze";
import { Backtest } from "./tabs/Backtest";
import { Charts } from "./tabs/Charts";
import { Monitor } from "./tabs/Monitor";
import { Research } from "./tabs/Research";
import { Trade } from "./tabs/Trade";

export function App() {
  onMount(() => onCleanup(startPolling()));
  const day = () => { const a = account(); return a ? a.equity - a.day_start_equity : 0; };
  const sched = () => {
    const s = scheduler();
    if (!s) return "scheduler: —";
    return s.running ? "scheduler: cycle running" : s.enabled ? "scheduler: on" : "scheduler: off";
  };

  return (
    <div class="app">
      <header class="topbar" data-testid="topbar">
        <div class="logo">Beefmaster <span class="paper">PAPER</span></div>
        <label class="acct-sel">Account
          <select data-testid="account-select" value={accountId()} onChange={(e) => setAccountId(e.currentTarget.value)}>
            <For each={accounts().length ? accounts().map((a) => a.id) : [accountId()]}>{(id) => <option value={id} selected={id === accountId()}>{id}</option>}</For>
          </select>
        </label>
        <div class="stat"><span>Equity</span><b data-testid="equity">{account() ? usd(account()!.equity) : "—"}</b></div>
        <div class="stat"><span>Day P&L</span><b data-testid="day-pnl" class={pnlClass(day())}>{account() ? signed(day()) : "—"}</b></div>
        <div class="stat"><span>Cash</span><b>{account() ? usd(account()!.cash, 0) : "—"}</b></div>
        <div class="grow" />
        <div class="sched" data-testid="scheduler-status" classList={{ on: !!scheduler()?.enabled }}>{sched()}</div>
        <button class="kill" classList={{ engaged: killOn() }} data-testid="kill-switch" disabled={online() === false} onClick={() => void toggleKill()}>
          {killOn() ? "KILL SWITCH ENGAGED: RELEASE" : "KILL SWITCH"}
        </button>
      </header>
      <nav class="tabs" data-testid="tabs">
        <For each={TABS}>{(t) => <button class="tab" classList={{ active: tab() === t }} data-testid={`tab-${t.toLowerCase()}`} onClick={() => setTab(t)}>{t}</button>}</For>
      </nav>
      <main class="main">
        <Show when={online() === false}>
          <div class="offline" data-testid="backend-offline">
            <b>Backend offline.</b> Start it with <code>pnpm server</code> (bm-server on 127.0.0.1:1421) or launch the Tauri app. Retrying every 5 s.
          </div>
        </Show>
        <Switch>
          <Match when={tab() === "Monitor"}><Monitor /></Match>
          <Match when={tab() === "Trade"}><Trade /></Match>
          <Match when={tab() === "Analyze"}><Analyze /></Match>
          <Match when={tab() === "Charts"}><Charts /></Match>
          <Match when={tab() === "Backtest"}><Backtest /></Match>
          <Match when={tab() === "Research"}><Research /></Match>
          <Match when={tab() === "Agents"}><Agents /></Match>
        </Switch>
      </main>
      <footer class="statusbar" data-testid="statusbar">
        <span data-testid="backend-kind">backend: {backendKind()} · {online() === null ? "connecting" : online() ? "online" : "offline"}</span>
        <span data-testid="market-state">market: {marketQuote()?.market_state ?? "—"}</span>
        <span class="warn">Paper trading only · market data is delayed (Yahoo, ~15 min)</span>
        <span class="grow" />
        <span>{timeStr(Date.now())}</span>
      </footer>
    </div>
  );
}
