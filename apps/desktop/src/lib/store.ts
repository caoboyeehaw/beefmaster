import { createSignal } from "solid-js";
import { call, online } from "./backend";
import type { Account, AgentInfo, Quote, SchedulerStatus, TicketLeg } from "./types";
import type { Blend } from "./bindings/Blend";
import type { GenRow } from "./bindings/GenRow";
import type { PoolMix } from "./bindings/PoolMix";

export const TABS = ["News", "Monitor", "Trade", "Analyze", "Watchlist", "Charts", "Backtest", "Research", "Blend", "Agents", "Lab", "Profiles", "Education", "System", "Code"] as const;
export type Tab = (typeof TABS)[number];

/** One-line explanation of each tab (hover bubble). */
export const TAB_TIPS: Record<Tab, string> = {
  News: "World and market headlines: a map of where events happen, and a market news feed",
  Monitor: "Paper account: positions, orders, P&L and the activity log",
  Trade: "Build and send a paper order (stock or options), checked by the risk engine",
  Analyze: "Option chain and a strategy's risk profile before you trade it",
  Watchlist: "Market heatmap (area = company size, color = today's move), sectors and your own symbols",
  Charts: "Price charts with indicators",
  Backtest: "Run any catalog strategy over history and compare it with buy-and-hold",
  Research: "The strategy catalog: what each one is, its sources, and what the lab found",
  Blend: "Behavior trees (conditions, prompts, actions) that agents follow; backtest them and give them a share of a pool",
  Agents: "The Haiku trading agents (add, customize, assign to pools), their blackboard and the Hive",
  Lab: "Research crew and the Library of rated performance sheets",
  Profiles: "Every agent's profile: skills, track record and contributions",
  Education: "Lessons on options, volatility, sizing and backtesting",
  Code: "Read the source of each strategy",
  System: "How Beefmaster is wired and what is connected: broker, database, Claude, agents, market data, Alpaca paper",
};

export const [tab, setTab] = createSignal<Tab>("Monitor");
/** The top-bar popup that is open (the helper can open these too). */
export const [popup, setPopup] = createSignal<"settings" | "scheduler" | "limiter" | null>(null);
/** Agent whose chat window is open over the Hive (module-level: survives tab switches). */
export const [chatWith, setChatWith] = createSignal<string | null>(null);
/** A note shown at the top of the centered chat (e.g. "Mo is at Desk 3: what should Mo do?"). */
export const [chatBanner, setChatBanner] = createSignal<string | null>(null);
export const openChat = (id: string, banner: string | null = null) => { setChatBanner(banner); setChatWith(id); };
export const [accounts, setAccounts] = createSignal<Account[]>([]);
export const [accountId, setAccountId] = createSignal("ensemble");
/** Trading roster (names, pools, looks); refreshed with the accounts. */
export const [agents, setAgents] = createSignal<AgentInfo[]>([]);
/** Pool label for an account id ("Pool 3"), falling back to the id. */
export const poolLabel = (id: string) => accounts().find((a) => a.id === id)?.label || id;
export const [killOn, setKillOn] = createSignal(false);
export const [scheduler, setScheduler] = createSignal<SchedulerStatus | null>(null);
export const [marketQuote, setMarketQuote] = createSignal<Quote | null>(null);

/** Symbol shared by Trade, Analyze and Charts. */
export const [symbol, setSymbol] = createSignal("SPY");
/** The multi-leg strategy being built (Analyze chain clicks, Trade templates). */
export const [legs, setLegs] = createSignal<TicketLeg[]>([]);
/** "Backtest this" hand-off (Research, Code, a Library sheet, a generated rule): the strategy
 *  and, when the source has them, its exact params, symbols and window (YYYY-MM-DD). */
export interface BacktestSeed {
  strategy: string;
  params?: Record<string, number>;
  symbols?: string[];
  start?: string;
  end?: string;
  /** A generated rule (`gen_*`): not in the catalog, so the Backtest tab lists it from here. */
  gen?: GenRow;
}
export const [backtestSeed, setBacktestSeed] = createSignal<BacktestSeed | null>(null);
/** Open the Backtest tab on this seed; it runs right away. */
export const backtestThis = (seed: BacktestSeed) => { setBacktestSeed(seed); setTab("Backtest"); };
/** "View code" hand-off: strategy id to open in the Code tab. */
export const [codeTarget, setCodeTarget] = createSignal<string | null>(null);
/** Open a strategy's source in the Code tab. */
export const viewCode = (id: string) => { setCodeTarget(id); setTab("Code"); };

/** Blends (behavior trees) and every pool's mix of blends and strategies. */
export const [blends, setBlends] = createSignal<Blend[]>([]);
export const [poolMixes, setPoolMixes] = createSignal<PoolMix[]>([]);
export async function loadBlends() {
  const [b, m] = await Promise.allSettled([call<Blend[]>("blends"), call<PoolMix[]>("pool_mixes")]);
  if (b.status === "fulfilled") setBlends(b.value);
  if (m.status === "fulfilled") setPoolMixes(m.value);
}
/** Blend hand-off: open this blend in the Blend tab. */
export const [blendTarget, setBlendTarget] = createSignal<string | null>(null);
export const openBlend = (id: string) => { setBlendTarget(id); setTab("Blend"); };
/** Draft hand-off: open this unsaved blend in the Blend tab (backtest From date optional). */
export const [blendDraft, setBlendDraft] = createSignal<{ blend: Blend; start?: string } | null>(null);
export const openBlendDraft = (blend: Blend, start?: string) => { setBlendDraft({ blend, start }); setTab("Blend"); };

export const account = () => accounts().find((a) => a.id === accountId());

export async function refresh() {
  const [acc, kill, sch, q, ag] = await Promise.allSettled([
    call<Account[]>("accounts"),
    call<{ on: boolean }>("kill_switch", {}),
    call<SchedulerStatus>("scheduler", {}),
    call<Quote[]>("quotes", { symbols: ["SPY"] }),
    call<AgentInfo[]>("agents"),
  ]);
  if (acc.status === "fulfilled") {
    setAccounts(acc.value);
    // The selected pool was deleted: fall back to the first one.
    if (acc.value.length && !acc.value.some((a) => a.id === accountId())) setAccountId(acc.value[0].id);
  }
  if (ag.status === "fulfilled") setAgents(ag.value);
  if (kill.status === "fulfilled") setKillOn(kill.value.on);
  if (sch.status === "fulfilled") setScheduler(sch.value);
  if (q.status === "fulfilled") setMarketQuote(q.value[0] ?? null);
}

export async function toggleKill() {
  const next = !killOn();
  if (next && !window.confirm("Engage KILL SWITCH? Every order is rejected until it is released.")) return;
  const r = await call<{ on: boolean }>("kill_switch", { on: next });
  setKillOn(r.on);
  void refresh();
}

let timer: number | undefined;
export function startPolling(ms = 5000) {
  void refresh();
  timer = window.setInterval(() => void refresh(), ms);
  return () => window.clearInterval(timer);
}
export { online };

export const [catalog, setCatalog] = createSignal<import("./types").StrategyInfo[]>([]);
export const [catalogError, setCatalogError] = createSignal("");
let catalogLoading = false;
/** Load the strategy catalog once (retries on the next call after a failure). */
export async function loadCatalog() {
  if (catalog().length || catalogLoading) return;
  catalogLoading = true;
  try { setCatalog(await call<import("./types").StrategyInfo[]>("catalog")); setCatalogError(""); }
  catch (e) { setCatalogError(e instanceof Error ? e.message : String(e)); }
  catalogLoading = false;
}
