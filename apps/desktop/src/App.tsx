import { For, Match, Show, Switch, createEffect, on, onCleanup, onMount } from "solid-js";
import { Settings } from "./components/Settings";
import { SchedulerPopup } from "./components/SchedulerPopup";
import { PoolSelect } from "./components/PoolSelect";
import { ConfirmHost } from "./components/Confirm";
import { LimiterPopup, actionLimits, loadActionLimits } from "./components/LimiterPopup";
import { Tooltips } from "./components/Tooltips";
import { Helper, HelperSprite } from "./components/Helper";
import { ChatWindow } from "./components/ChatWindow";
import { DictationHud } from "./components/MicButton";
import { WindowControls } from "./components/WindowControls";
import { backendKind, inTauri, online } from "./lib/backend";
import { settings } from "./lib/settings";
import { installSpeech } from "./lib/speech";
import { pnlClass, signed, timeStr, usd } from "./lib/fmt";
import { TABS, TAB_TIPS, type Tab, account, killOn, marketQuote, chatBanner, chatWith, popup, setChatBanner, scheduler, setAccountId, setChatWith, setPopup, setTab, startPolling, tab, toggleKill } from "./lib/store";
import { Agents } from "./tabs/Agents";
import { Analyze } from "./tabs/Analyze";
import { Backtest } from "./tabs/Backtest";
import { System } from "./tabs/System";
import { BlendTab } from "./tabs/Blend";
import { Watchlist } from "./tabs/Watchlist";
import { Charts } from "./tabs/Charts";
import { Code } from "./tabs/Code";
import { Education } from "./tabs/Education";
import { Lab } from "./tabs/Lab";
import { Profiles } from "./tabs/Profiles";
import { Monitor } from "./tabs/Monitor";
import { News } from "./tabs/News";
import { Research } from "./tabs/Research";
import { Trade } from "./tabs/Trade";

export function App() {
  const framed = inTauri();
  onMount(() => {
    void loadActionLimits();
    installSpeech();
    const s = settings();
    setAccountId(s.defaultAccount);
    if ((TABS as readonly string[]).includes(s.startTab)) setTab(s.startTab as Tab);
    const onKey = (e: KeyboardEvent) => { if (e.ctrlKey && e.key === ",") { e.preventDefault(); setPopup(popup() === "settings" ? null : "settings"); } };
    window.addEventListener("keydown", onKey);
    onCleanup(() => window.removeEventListener("keydown", onKey));
  });
  // Restart polling when the refresh interval changes.
  createEffect(on(() => settings().refreshSecs, (secs) => onCleanup(startPolling(secs * 1000))));
  const day = () => { const a = account(); return a ? a.equity - a.day_start_equity : 0; };
  const sched = () => {
    const s = scheduler();
    if (!s) return "info scheduler: —";
    return s.running ? "info scheduler: cycle running" : s.enabled ? "info scheduler: on" : "info scheduler: off";
  };

  return (
    <div class="app">
      <header class="topbar" classList={{ framed }} data-testid="topbar" data-tauri-drag-region>
        <div class="logo" data-tauri-drag-region data-testid="logo"><span class="logo-mark"><HelperSprite size={22} /></span>Beefmaster <span class="paper" data-tauri-drag-region>PAPER</span></div>
        <PoolSelect class="acct-sel" label="Pool" testid="account-select" />
        <div class="stat" data-tauri-drag-region data-tip="Paper account value: cash plus positions at the latest marks"><span data-tauri-drag-region>Equity</span><b data-testid="equity">{account() ? usd(account()!.equity) : "—"}</b></div>
        <div class="stat" data-tauri-drag-region data-tip="Change in equity since today's open"><span data-tauri-drag-region>Day P&L</span><b data-testid="day-pnl" class={pnlClass(day())}>{account() ? signed(day()) : "—"}</b></div>
        <div class="stat" data-tauri-drag-region data-tip="Paper cash not tied up in positions or collateral"><span data-tauri-drag-region>Cash</span><b>{account() ? usd(account()!.cash, 0) : "—"}</b></div>
        <div class="grow" data-tauri-drag-region />
        <button class="sched" data-testid="scheduler-status" classList={{ on: !!scheduler()?.enabled, open: popup() === "scheduler" }} data-tip="Info scheduler: how often news, quotes and agent cycles come in" onClick={() => setPopup(popup() === "scheduler" ? null : "scheduler")}>{sched()} ▾</button>
        <Show when={popup() === "scheduler"}><SchedulerPopup onClose={() => setPopup(null)} /></Show>
        <button class="sched" data-testid="limiter-status" classList={{ on: actionLimits()?.agents_can_trade === true, off: actionLimits()?.agents_can_trade === false, open: popup() === "limiter" }} data-tip="Action limiter: risk limits and what the agents may do" onClick={() => setPopup(popup() === "limiter" ? null : "limiter")}>
          {actionLimits() ? `action limiter: agents ${actionLimits()!.agents_can_trade ? "on" : "off"}` : "action limiter"} ▾
        </button>
        <Show when={popup() === "limiter"}><LimiterPopup onClose={() => setPopup(null)} /></Show>
        <button class="kill" data-tip="Halts all new paper orders until released" classList={{ engaged: killOn() }} data-testid="kill-switch" disabled={online() === false} onClick={() => void toggleKill()}>
          {killOn() ? "KILL SWITCH ENGAGED: RELEASE" : "KILL SWITCH"}
        </button>
        <div class="topbar-end">
          <button class="winctl gear" classList={{ open: popup() === "settings" }} data-tip="Settings (Ctrl+,)" data-testid="open-settings" onClick={() => setPopup(popup() === "settings" ? null : "settings")}>
            <svg viewBox="0 0 16 16"><path d="M12.78 6.52 L14.90 6.82 L14.90 9.18 L12.78 9.48 L12.42 10.33 L13.72 12.04 L12.04 13.72 L10.33 12.42 L9.48 12.78 L9.18 14.90 L6.82 14.90 L6.52 12.78 L5.67 12.42 L3.96 13.72 L2.28 12.04 L3.58 10.33 L3.22 9.48 L1.10 9.18 L1.10 6.82 L3.22 6.52 L3.58 5.67 L2.28 3.96 L3.96 2.28 L5.67 3.58 L6.52 3.22 L6.82 1.10 L9.18 1.10 L9.48 3.22 L10.33 3.58 L12.04 2.28 L13.72 3.96 L12.42 5.67Z" /><circle cx="8" cy="8" r="2.2" /></svg>
          </button>
          <Show when={framed}><WindowControls /></Show>
        </div>
      </header>
      <nav class="tabs" data-testid="tabs">
        <For each={TABS}>{(t) => <button class="tab" classList={{ active: tab() === t }} data-testid={`tab-${t.toLowerCase()}`} data-tip={TAB_TIPS[t]} onClick={() => setTab(t)}>{t}</button>}</For>
      </nav>
      <main class="main">
        <Show when={online() === false}>
          <div class="offline" data-testid="backend-offline">
            <b>Backend offline.</b> Start it with <code>pnpm server</code> (bm-server on 127.0.0.1:1421) or launch the Tauri app. Retrying every 5 s.
          </div>
        </Show>
        <Switch>
          <Match when={tab() === "News"}><News /></Match>
          <Match when={tab() === "Monitor"}><Monitor /></Match>
          <Match when={tab() === "Trade"}><Trade /></Match>
          <Match when={tab() === "Analyze"}><Analyze /></Match>
          <Match when={tab() === "Watchlist"}><Watchlist /></Match>
          <Match when={tab() === "Charts"}><Charts /></Match>
          <Match when={tab() === "Backtest"}><Backtest /></Match>
          <Match when={tab() === "Research"}><Research /></Match>
          <Match when={tab() === "Agents"}><Agents /></Match>
          <Match when={tab() === "Lab"}><Lab /></Match>
          <Match when={tab() === "Profiles"}><Profiles /></Match>
          <Match when={tab() === "Education"}><Education /></Match>
          <Match when={tab() === "Code"}><Code /></Match>
          <Match when={tab() === "Blend"}><BlendTab /></Match>
          <Match when={tab() === "System"}><System /></Match>
        </Switch>
      </main>
      <footer class="statusbar" data-testid="statusbar">
        <span data-testid="backend-kind">backend: {backendKind()} · {online() === null ? "connecting" : online() ? "online" : "offline"}</span>
        <span data-testid="market-state">market: {marketQuote()?.market_state ?? "—"}</span>
        <span class="warn">Paper trading only · market data is delayed (Yahoo, ~15 min)</span>
        <span class="grow" />
        <span>{timeStr(Date.now())}</span>
      </footer>
      <Show when={popup() === "settings"}><Settings onClose={() => setPopup(null)} /></Show>
      <Show when={chatWith()}>{(id) => <ChatWindow agent={id()} banner={chatBanner() ?? undefined} onClose={() => { setChatWith(null); setChatBanner(null); }} />}</Show>
      <Show when={settings().helper}><Helper /></Show>
      <ConfirmHost />
      <Tooltips />
      <DictationHud />
    </div>
  );
}
