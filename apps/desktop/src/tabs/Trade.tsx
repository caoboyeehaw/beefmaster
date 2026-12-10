import { settings } from "../lib/settings";
import { For, Show, createEffect, createMemo, createResource, createSignal, on } from "solid-js";
import { RiskChart } from "../components/SvgCharts";
import { call } from "../lib/backend";
import { dateStr, num, pct, pnlClass, signed, usd } from "../lib/fmt";
import { DIV, RATE, atmIndex, findQuote, netCash, optionLeg, stockLeg, strikesOf, toOptLeg, toOrderLegs } from "../lib/legs";
import { account, accountId, agents, legs, poolLabel, setLegs, setSymbol, symbol } from "../lib/store";
import { PoolSelect } from "../components/PoolSelect";
import type { OptionChain, Order, OrderRequest, Quote, RiskProfile, TicketLeg } from "../lib/types";
import { MicButton } from "../components/MicButton";

type Mode = "stock" | "vertical" | "condor" | "covered" | "custom";
const MODES: [Mode, string][] = [["stock", "Stock"], ["vertical", "Vertical"], ["condor", "Iron condor"], ["covered", "Covered call"], ["custom", "From Analyze"]];

export function Trade() {
  const [input, setInput] = createSignal(symbol());
  const [mode, setMode] = createSignal<Mode>("stock");
  const [side, setSide] = createSignal<"buy" | "sell">("buy");
  const [qty, setQty] = createSignal(10);
  const [expiry, setExpiry] = createSignal<number | undefined>();
  const [right, setRight] = createSignal<"call" | "put">("call");
  const [k, setK] = createSignal<number[]>([0, 0, 0, 0]); // strike slots
  const [error, setError] = createSignal("");
  const [reasons, setReasons] = createSignal<string[] | null>(null);
  const [result, setResult] = createSignal<Order | null>(null);
  const [profile, setProfile] = createSignal<RiskProfile | null>(null);
  const [busy, setBusy] = createSignal(false);

  const [quote] = createResource(symbol, async (s) => {
    try { setError(""); return (await call<Quote[]>("quotes", { symbols: [s] }))[0] ?? null; }
    catch (e) { setError(String(e instanceof Error ? e.message : e)); return null; }
  });
  const [chain] = createResource(() => ({ s: symbol(), e: expiry() }), async ({ s, e }) => {
    try { return await call<OptionChain>("option_chain", e ? { symbol: s, expiry: e } : { symbol: s }); }
    catch { return undefined; }
  });
  const strikes = createMemo(() => strikesOf(chain()));
  const spot = () => chain()?.spot ?? quote()?.price ?? 0;

  // Default strikes around the money whenever the chain changes.
  createEffect(on(chain, (c) => {
    if (!c) return;
    const ks = strikesOf(c), a = atmIndex(ks, c.spot), at = (d: number) => ks[Math.min(ks.length - 1, Math.max(0, a + d))];
    setK([at(-2), at(-1), at(1), at(2)]);
    if (!expiry()) setExpiry(c.expiry);
  }));

  const built = createMemo((): TicketLeg[] => {
    const c = chain(), n = qty(), m = mode();
    if (m === "custom") return legs();
    if (m === "stock") {
      const q = quote();
      if (!q) return [];
      const px = side() === "buy" ? (q.ask ?? q.price) : (q.bid ?? q.price);
      return [stockLeg(symbol(), side() === "buy" ? n : -n, px)];
    }
    if (!c) return [];
    const get = (r: "call" | "put", s: number, q: number) => { const oq = findQuote(c, r, s); return oq ? [optionLeg(oq, q)] : []; };
    const [a, b, cc, d] = k();
    if (m === "vertical") return [...get(right(), a, n), ...get(right(), b, -n)];
    if (m === "condor") return [...get("put", a, n), ...get("put", b, -n), ...get("call", cc, -n), ...get("call", d, n)];
    const q = quote();
    return [...(q ? [stockLeg(symbol(), 100 * n, q.ask ?? q.price)] : []), ...get("call", cc, -n)];
  });
  // Keep the shared strategy in step with the template (Analyze shows the same legs).
  createEffect(() => { if (mode() !== "custom") setLegs(built()); });

  // Risk profile + risk-engine pre-check refresh whenever the ticket changes.
  // `gen` drops responses that land after a newer ticket change (else stale legs win).
  let gen = 0;
  createEffect(on(built, async (ls) => {
    const g = ++gen;
    setResult(null);
    if (!ls.length || !spot()) { setProfile(null); setReasons(null); return; }
    const req = request();
    const profile = await call<RiskProfile>("risk_profile", { legs: ls.map(toOptLeg), spot: spot(), rate: RATE, div: DIV, days_forward: 0 }).catch(() => null);
    if (g !== gen) return;
    setProfile(profile);
    const reasons = await call<string[]>("check_order", { request: req }).catch(() => null);
    if (g === gen) setReasons(reasons);
  }));

  const request = (): OrderRequest => ({ account: accountId(), legs: toOrderLegs(built(), symbol()), source: "user", rationale: `manual ${mode()} ticket` });
  const submit = async () => {
    const net = netCash(built());
    if (settings().confirmOrders && !window.confirm(`Submit PAPER order to ${poolLabel(accountId())}? Net ${net >= 0 ? "credit" : "debit"} ${usd(Math.abs(net))}`)) return;
    setBusy(true);
    try { setResult(await call<Order>("submit_order", { request: request() })); } catch (e) { setError(e instanceof Error ? e.message : String(e)); }
    setBusy(false);
  };
  const go = () => { const s = input().trim().toUpperCase(); if (s) { setSymbol(s); setExpiry(undefined); } };
  const kSel = (i: number, label: string) => (
    <label>{label}
      <select data-testid={`strike-${i}`} value={k()[i]} onChange={(e) => setK(k().map((v, j) => (j === i ? Number(e.currentTarget.value) : v)))}>
        <For each={strikes()}>{(s) => <option value={s} selected={s === k()[i]}>{s}</option>}</For>
      </select>
    </label>
  );
  const q = () => quote();

  return (
    <div class="tab trade" data-testid="view-trade">
      <section class="pane">
        <h3>Symbol</h3>
        <div class="row">
          <input data-testid="symbol-input" value={input()} onInput={(e) => setInput(e.currentTarget.value)} onKeyDown={(e) => e.key === "Enter" && go()} placeholder="Symbol" />
          <MicButton symbol testid="symbol-mic" />
          <button class="btn" data-testid="symbol-go" onClick={go}>Quote</button>
        </div>
        <Show when={error()}><div class="err">{error()}</div></Show>
        <Show when={q()} fallback={<div class="empty">{quote.loading ? "loading…" : "no quote"}</div>}>
          {(qq) => (
            <div class="quote" data-testid="quote-box">
              <div class="quote-px">{num(qq().price)} <span class={pnlClass(qq().change_pct)}>{signed(qq().change_pct, (x) => pct(x / 100))}</span></div>
              <div class="dim">{qq().name} · {qq().market_state}</div>
              <div class="kv"><span>Bid</span><b>{num(qq().bid ?? NaN)}</b><span>Ask</span><b>{num(qq().ask ?? NaN)}</b><span>Prev</span><b>{num(qq().prev_close)}</b><span>Volume</span><b>{num(qq().volume, 0)}</b></div>
            </div>
          )}
        </Show>
      </section>

      <section class="pane ticket">
        <h3>Order ticket <span class="dim">(paper)</span></h3>
        <div class="ticket-pool">
          <PoolSelect label="Pool" testid="ticket-pool" equity />
          <Show when={account()}>{(a) => <span class="dim">cash {usd(a().cash, 0)} · {agents().filter((g) => g.pool === a().id).map((g) => g.name).join(", ") || "no agents"}</span>}</Show>
        </div>
        <div class="seg" data-testid="mode-picker">
          <For each={MODES}>{([m, label]) => <button classList={{ on: mode() === m }} data-testid={`mode-${m}`} onClick={() => setMode(m)}>{label}</button>}</For>
        </div>
        <div class="form">
          <Show when={mode() === "stock"}>
            <label>Side<select data-testid="side" value={side()} onChange={(e) => setSide(e.currentTarget.value as "buy" | "sell")}><option value="buy">Buy</option><option value="sell">Sell</option></select></label>
          </Show>
          <Show when={mode() !== "stock" && mode() !== "custom"}>
            <label>Expiry
              <select data-testid="expiry" value={expiry()} onChange={(e) => setExpiry(Number(e.currentTarget.value))}>
                <For each={chain()?.expiries ?? []}>{(x) => <option value={x} selected={x === chain()?.expiry}>{dateStr(x)}</option>}</For>
              </select>
            </label>
          </Show>
          <Show when={mode() === "vertical"}>
            <label>Right<select data-testid="right" value={right()} onChange={(e) => setRight(e.currentTarget.value as "call" | "put")}><option value="call">Call</option><option value="put">Put</option></select></label>
            {kSel(0, "Buy strike")}{kSel(1, "Sell strike")}
          </Show>
          <Show when={mode() === "condor"}>{kSel(0, "Buy put")}{kSel(1, "Sell put")}{kSel(2, "Sell call")}{kSel(3, "Buy call")}</Show>
          <Show when={mode() === "covered"}>{kSel(2, "Sell call")}</Show>
          <Show when={mode() !== "custom"}>
            <label>{mode() === "stock" ? "Shares" : mode() === "covered" ? "Contracts (100 sh each)" : "Contracts"}
              <input type="number" min="1" data-testid="qty" value={qty()} onInput={(e) => setQty(Math.max(1, Number(e.currentTarget.value) || 1))} />
            </label>
          </Show>
        </div>

        <table class="grid" data-testid="ticket-legs">
          <thead><tr><th>Leg</th><th class="r">Qty</th><th class="r">Price</th></tr></thead>
          <tbody>
            <For each={built()} fallback={<tr><td colSpan={3} class="empty">{mode() === "custom" ? "no legs: click bid/ask cells in Analyze" : "pick symbol and strikes"}</td></tr>}>
              {(l) => <tr><td>{l.kind === "stock" ? l.symbol : `${dateStr(l.expiry)} ${l.strike} ${l.right === "call" ? "C" : "P"}`}</td><td class={`r ${l.qty > 0 ? "up" : "down"}`}>{signed(l.qty, String)}</td><td class="r">{num(l.premium)}</td></tr>}
            </For>
          </tbody>
        </table>
        <div class="kv big">
          <span>Net</span><b data-testid="net-cash" class={pnlClass(netCash(built()))}>{netCash(built()) >= 0 ? "credit " : "debit "}{usd(Math.abs(netCash(built())))}</b>
          <span>Max profit</span><b>{profile() ? (profile()!.max_profit == null ? "unlimited" : usd(profile()!.max_profit)) : "—"}</b>
          <span>Max loss</span><b>{profile() ? (profile()!.max_loss == null ? "unlimited" : usd(profile()!.max_loss)) : "—"}</b>
          <span>POP</span><b>{profile() ? pct(profile()!.pop, 1) : "—"}</b>
        </div>

        <Show when={reasons()}>
          {(r) => (
            <div class="risk" classList={{ bad: r().length > 0, ok: r().length === 0 }} data-testid="risk-check">
              {r().length === 0 ? "Risk engine: would approve" : <><b>Risk engine would reject:</b><ul><For each={r()}>{(x) => <li>{x}</li>}</For></ul></>}
            </div>
          )}
        </Show>
        <button class="btn primary" data-testid="submit-order" disabled={busy() || !built().length} onClick={submit}>Submit paper order</button>
        <Show when={result()}>
          {(o) => (
            <div class="risk" classList={{ bad: o().status === "rejected", ok: o().status === "filled" }} data-testid="order-result">
              {o().status === "filled" ? `Filled · net cash ${usd(o().net_cash)} · commission ${usd(o().commission)}` : <><b>Rejected by risk engine:</b><ul><For each={o().reject_reasons}>{(x) => <li>{x}</li>}</For></ul></>}
            </div>
          )}
        </Show>
      </section>

      <section class="pane">
        <h3>Risk profile</h3>
        <RiskChart profile={profile()} spot={spot()} testid="risk-chart-trade" />
        <Show when={profile()}>{(p) => <div class="dim">Breakevens: {p().breakevens.map((b) => num(b)).join(", ") || "none"}</div>}</Show>
      </section>
    </div>
  );
}
