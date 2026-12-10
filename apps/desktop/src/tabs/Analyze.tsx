import { For, Show, createEffect, createMemo, createResource, createSignal, on } from "solid-js";
import { RiskChart } from "../components/SvgCharts";
import { call } from "../lib/backend";
import { greeks } from "../lib/bsm";
import { dateStr, dte, num, pct, pnlClass, usd } from "../lib/fmt";
import { DIV, RATE, optionLeg, toOptLeg } from "../lib/legs";
import { legs, setLegs, setSymbol, setTab, symbol } from "../lib/store";
import type { Greeks, OptionChain, OptionQuote, PricingInput, RiskProfile } from "../lib/types";
import { MicButton } from "../components/MicButton";

export function Analyze() {
  const [input, setInput] = createSignal(symbol());
  const [expiry, setExpiry] = createSignal<number | undefined>();
  const [error, setError] = createSignal("");
  const [profile, setProfile] = createSignal<RiskProfile | null>(null);
  const [daysFwd, setDaysFwd] = createSignal(0);

  const [chain] = createResource(() => ({ s: symbol(), e: expiry() }), async ({ s, e }) => {
    try { setError(""); return await call<OptionChain>("option_chain", e ? { symbol: s, expiry: e } : { symbol: s }); }
    catch (err) { setError(err instanceof Error ? err.message : String(err)); return undefined; }
  });
  const spot = () => chain()?.spot ?? 0;
  const days = () => (chain() ? dte(chain()!.expiry) : 0);

  const rows = createMemo(() => {
    const c = chain();
    if (!c) return [];
    const strikes = [...new Set([...c.calls, ...c.puts].map((q) => q.strike))].sort((a, b) => a - b).filter((k) => Math.abs(k / c.spot - 1) < 0.25);
    return strikes.map((k) => ({ k, call: c.calls.find((q) => q.strike === k), put: c.puts.find((q) => q.strike === k) }));
  });

  const addLeg = (q: OptionQuote, qty: number) => {
    const cur = legs();
    const i = cur.findIndex((l) => l.symbol === q.symbol && Math.sign(l.qty) === Math.sign(qty));
    if (i >= 0) setLegs(cur.map((l, j) => (j === i ? { ...l, qty: l.qty + qty } : l)));
    else setLegs([...cur.filter((l) => l.symbol !== q.symbol), optionLeg(q, qty)]);
  };

  createEffect(on([legs, daysFwd, spot], async () => {
    if (!legs().length || !spot()) { setProfile(null); return; }
    try { setProfile(await call<RiskProfile>("risk_profile", { legs: legs().map(toOptLeg), spot: spot(), rate: RATE, div: DIV, days_forward: daysFwd() })); }
    catch (e) { setProfile(null); setError(e instanceof Error ? e.message : String(e)); }
  }));

  const cell = (q: OptionQuote | undefined, d: number) => {
    const g = q ? greeks(q.right, spot(), q.strike, d, q.iv, RATE, DIV) : null;
    return (
      <>
        <td class="r clk" data-testid={q ? `bid-${q.symbol}` : undefined} title="click to sell 1" onClick={() => q && addLeg(q, -1)}>{q ? num(q.bid) : ""}</td>
        <td class="r clk" data-testid={q ? `ask-${q.symbol}` : undefined} title="click to buy 1" onClick={() => q && addLeg(q, 1)}>{q ? num(q.ask) : ""}</td>
        <td class="r">{q ? pct(q.iv, 1) : ""}</td>
        <td class="r dim">{g ? num(g.delta, 3) : ""}</td><td class="r dim">{g ? num(g.gamma, 4) : ""}</td>
        <td class="r dim">{g ? num(g.theta, 3) : ""}</td><td class="r dim">{g ? num(g.vega, 3) : ""}</td>
      </>
    );
  };
  const H = () => <><th class="r">Bid</th><th class="r">Ask</th><th class="r">IV</th><th class="r">Δ</th><th class="r">Γ</th><th class="r">Θ</th><th class="r">V</th></>;

  return (
    <div class="tab analyze" data-testid="view-analyze">
      <section class="pane chain">
        <h3>Option chain</h3>
        <div class="row">
          <input data-testid="analyze-symbol" value={input()} onInput={(e) => setInput(e.currentTarget.value)} onKeyDown={(e) => { if (e.key === "Enter") { setSymbol(input().trim().toUpperCase()); setExpiry(undefined); } }} />
          <MicButton symbol testid="analyze-mic" />
          <select data-testid="chain-expiry" value={expiry() ?? chain()?.expiry} onChange={(e) => setExpiry(Number(e.currentTarget.value))}>
            <For each={chain()?.expiries ?? []}>{(x) => <option value={x} selected={x === chain()?.expiry}>{dateStr(x)} ({Math.round(dte(x))}d)</option>}</For>
          </select>
          <span class="dim">{symbol()} spot {num(spot())}</span>
        </div>
        <Show when={error()}><div class="err">{error()}</div></Show>
        <div class="scroll">
          <table class="grid chain-grid" data-testid="chain-grid">
            <thead>
              <tr><th colSpan={7} class="c">CALLS</th><th></th><th colSpan={7} class="c">PUTS</th></tr>
              <tr><H /><th class="c">Strike</th><H /></tr>
            </thead>
            <tbody>
              <For each={rows()} fallback={<tr><td colSpan={15} class="empty">{chain.loading ? "loading…" : "no chain"}</td></tr>}>
                {(r) => <tr classList={{ itm: r.k < spot() }}>{cell(r.call, days())}<td class="c strike">{r.k}</td>{cell(r.put, days())}</tr>}
              </For>
            </tbody>
          </table>
        </div>
      </section>

      <div class="side">
        <section class="pane">
          <h3>Strategy legs <span class="dim">(click bid = sell, ask = buy)</span></h3>
          <table class="grid" data-testid="legs-table">
            <thead><tr><th>Leg</th><th class="r">Qty</th><th class="r">Price</th><th></th></tr></thead>
            <tbody>
              <For each={legs()} fallback={<tr><td colSpan={4} class="empty">none</td></tr>}>
                {(l) => (
                  <tr>
                    <td>{l.kind === "stock" ? l.symbol : `${dateStr(l.expiry)} ${l.strike} ${l.right === "call" ? "C" : "P"}`}</td>
                    <td class={`r ${l.qty > 0 ? "up" : "down"}`}>{l.qty}</td><td class="r">{num(l.premium)}</td>
                    <td class="r"><button class="x" aria-label="remove leg" onClick={() => setLegs(legs().filter((x) => x !== l))}>×</button></td>
                  </tr>
                )}
              </For>
            </tbody>
          </table>
          <div class="row">
            <button class="btn" data-testid="clear-legs" onClick={() => setLegs([])}>Clear</button>
            <button class="btn" data-testid="send-to-trade" disabled={!legs().length} onClick={() => setTab("Trade")}>Open in Trade</button>
            <label class="inl">Days fwd <input type="number" min="0" value={daysFwd()} onInput={(e) => setDaysFwd(Math.max(0, Number(e.currentTarget.value) || 0))} /></label>
          </div>
        </section>

        <section class="pane">
          <h3>Risk profile</h3>
          <RiskChart profile={profile()} spot={spot()} testid="risk-chart" />
          <Show when={profile()}>
            {(p) => (
              <div class="kv big" data-testid="risk-stats">
                <span>Max profit</span><b>{p().max_profit == null ? "unlimited" : usd(p().max_profit)}</b>
                <span>Max loss</span><b>{p().max_loss == null ? "unlimited" : usd(p().max_loss)}</b>
                <span>Breakevens</span><b>{p().breakevens.map((b) => num(b)).join(", ") || "none"}</b>
                <span>POP</span><b>{pct(p().pop, 1)}</b>
                <span>Net Δ / Γ</span><b>{num(p().net_greeks.delta, 2)} / {num(p().net_greeks.gamma, 4)}</b>
                <span>Net Θ / V</span><b class={pnlClass(p().net_greeks.theta)}>{num(p().net_greeks.theta, 2)} / {num(p().net_greeks.vega, 2)}</b>
              </div>
            )}
          </Show>
        </section>

        <Calculator spot={spot()} days={days()} />
      </div>
    </div>
  );
}

function Calculator(props: { spot: number; days: number }) {
  const [f, setF] = createSignal({ spot: 100, strike: 100, days: 30, vol: 25, rate: RATE * 100, div: 0, right: "call" as "call" | "put", style: "american" as "european" | "american" });
  const [out, setOut] = createSignal<Greeks | null>(null);
  const [err, setErr] = createSignal("");
  createEffect(on(() => props.spot, (s) => { if (s) setF({ ...f(), spot: s, strike: Math.round(s), days: Math.max(1, Math.round(props.days)) }); }));
  const set = <K extends keyof ReturnType<typeof f>>(k: K, v: ReturnType<typeof f>[K]) => setF({ ...f(), [k]: v });
  const run = async () => {
    const x = f();
    const input: PricingInput = { spot: x.spot, strike: x.strike, t_years: x.days / 365, rate: x.rate / 100, div_yield: x.div / 100, vol: x.vol / 100, right: x.right, style: x.style };
    try { setErr(""); setOut(await call<Greeks>("price_option", input as unknown as Record<string, unknown>)); } catch (e) { setErr(e instanceof Error ? e.message : String(e)); }
  };
  const field = (k: "spot" | "strike" | "days" | "vol" | "rate" | "div", label: string) => (
    <label>{label}<input type="number" step="any" data-testid={`calc-${k}`} value={f()[k]} onInput={(e) => set(k, Number(e.currentTarget.value))} /></label>
  );
  return (
    <section class="pane" data-testid="calculator">
      <h3>Calculator <span class="dim">(bm-options)</span></h3>
      <div class="form">
        {field("spot", "Spot")}{field("strike", "Strike")}{field("days", "Days")}{field("vol", "Vol %")}{field("rate", "Rate %")}{field("div", "Div %")}
        <label>Right<select data-testid="calc-right" value={f().right} onChange={(e) => set("right", e.currentTarget.value as "call" | "put")}><option value="call">Call</option><option value="put">Put</option></select></label>
        <label>Style<select data-testid="calc-style" value={f().style} onChange={(e) => set("style", e.currentTarget.value as "european" | "american")}><option value="american">American</option><option value="european">European</option></select></label>
      </div>
      <button class="btn primary" data-testid="calc-run" onClick={run}>Price</button>
      <Show when={err()}><div class="err">{err()}</div></Show>
      <Show when={out()}>
        {(g) => (
          <div class="kv big" data-testid="calc-out">
            <span>Price</span><b>{num(g().price, 4)}</b><span>Delta</span><b>{num(g().delta, 4)}</b><span>Gamma</span><b>{num(g().gamma, 5)}</b>
            <span>Theta/day</span><b>{num(g().theta, 4)}</b><span>Vega/pt</span><b>{num(g().vega, 4)}</b><span>Rho/1%</span><b>{num(g().rho, 4)}</b>
          </div>
        )}
      </Show>
    </section>
  );
}
