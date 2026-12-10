// Diagrams: option basics, the Greeks, implied vs realized volatility, strategies.
// Option values and Greeks come from Rust (`option_surface`); this file only draws them.
// Every option diagram has a 2D view (its charts) and a 3D view (the same position as a
// surface over stock price x days to expiry); the sliders drive both.
import { For, Show, createMemo, createResource, createSignal } from "solid-js";
import { STRATEGIES, UNITS, fetchSurface, reorderStrikes, type Metric, type Surface } from "./api";
import { Chart, Legend, Offline, Readout, Seg, Slider, money, pathD } from "./charts";
import { annVol, returns, rollingVol, toPrices, mean } from "./sim";
import { SurfaceCanvas, ViewSwitch, grid3d, type View } from "./SurfaceView";

const SPOT = 100;
const nearest = (xs: number[], v: number) => xs.reduce((b, x, i) => (Math.abs(x - v) < Math.abs(xs[b] - v) ? i : b), 0);
const ATM = 30; // index of spot 100 on the 61-point, ±30% grid

// ---------- Calls, puts, strike, moneyness, intrinsic vs time value ----------

export function OptionBasics() {
  const [right, setRight] = createSignal<"call" | "put">("call");
  const [K, setK] = createSignal(100);
  const [D, setD] = createSignal(30);
  const [vol, setVol] = createSignal(25);
  const [view, setView] = createSignal<View>("2d");
  const [res] = createResource(
    () => ({ legs: [{ right: right(), strike: K(), qty: 1 }], spot: SPOT, vol: vol() / 100, days_max: D(), days_min: 0, nt: 2, nx: 61, metric: "value" as const }),
    fetchSurface,
  );
  const [g3] = createResource(() => grid3d(view() === "3d", [{ right: right(), strike: K(), qty: 1 }], vol() / 100, "value", D()), fetchSurface);
  const s = () => res.latest;
  const price = () => s()?.z[1][ATM] ?? NaN;
  const intr = () => s()?.z[0][ATM] ?? NaN;
  const money_ = () => {
    const itm = right() === "call" ? SPOT > K() : SPOT < K();
    return Math.abs(SPOT - K()) < 0.5 ? "at the money (ATM)" : itm ? "in the money (ITM)" : "out of the money (OTM)";
  };
  const be = () => (right() === "call" ? K() + price() : K() - price());
  return (
    <div class="edu-demo">
      <div class="row"><ViewSwitch value={view()} onChange={setView} testid="basics-view" /></div>
      <Show when={res.error}><Offline err={res.error} /></Show>
      <Show when={view() === "2d"} fallback={<SurfaceCanvas sf={g3.latest} strikes={[K()]} loading={g3.loading} height={420} />}>
      <Chart x={[70, 130]} y={[0, Math.max(5, price() * 4)]} xfmt={(v) => v.toFixed(0)} yfmt={(v) => `$${v.toFixed(0)}`} xlabel="underlying price at expiry →" ylabel="option value per share" testid="basics-chart">
        {(c) => (
          <Show when={s()}>
            {(sf) => (
              <>
                <path class="fill tv" d={`${pathD(sf().spots, sf().z[1], c.X, c.Y)}${pathD([...sf().spots].reverse(), [...sf().z[0]].reverse(), c.X, c.Y).replace("M", "L")}Z`} />
                <path class="ln c-dim" d={pathD(sf().spots, sf().z[0], c.X, c.Y)} />
                <path class="ln c-acc" d={pathD(sf().spots, sf().z[1], c.X, c.Y)} />
                <line class="ln dash c-teal" x1={c.X(K())} x2={c.X(K())} y1={c.Y(0)} y2={c.Y(c.y1)} />
                <text class="al on-teal" x={c.X(K()) - 4} y={c.Y(c.y1) + 12} text-anchor="end">strike {K()}</text>
                <line class="ln dash c-dim" x1={c.X(SPOT)} x2={c.X(SPOT)} y1={c.Y(0)} y2={c.Y(c.y1)} />
                <text class="al" x={c.X(SPOT) + 4} y={c.Y(c.y1) + 12}>spot {SPOT}</text>
                <circle class="dot c-acc" cx={c.X(SPOT)} cy={c.Y(price())} r={4} />
              </>
            )}
          </Show>
        )}
      </Chart>
      <Legend items={[{ cls: "ln-dim", label: "intrinsic value (what exercising is worth now / at expiry)" }, { cls: "ln-acc", label: `option value with ${D()} days left` }, { cls: "fill-tv", label: "time value = the gap" }]} />
      </Show>
      <div class="edu-ctl wide">
        <div class="row"><Seg value={right()} onChange={setRight} options={[{ id: "call", label: "Call" }, { id: "put", label: "Put" }]} testid="basics-right" /></div>
        <Slider label="Strike" value={K()} min={80} max={120} onInput={setK} fmt={(v) => `$${v}`} testid="basics-strike" />
        <Slider label="Days to expiry" value={D()} min={3} max={180} onInput={setD} testid="basics-days" />
        <Slider label="Volatility" value={vol()} min={8} max={90} onInput={setVol} fmt={(v) => `${v}%`} testid="basics-vol" />
        <Readout items={[
          { k: `At spot ${SPOT}`, v: money_() },
          { k: "Premium (per share → per contract)", v: `${money(price())} → ${money(price() * 100)}` },
          { k: "Intrinsic value", v: money(intr()) },
          { k: "Time value", v: money(price() - intr()) },
          { k: "Breakeven at expiry", v: money(be()) },
        ]} />
      </div>
    </div>
  );
}

// ---------- The Greeks ----------

const GREEKS: { id: Metric; name: string; sym: string; what: string; sign: string }[] = [
  { id: "delta", name: "Delta", sym: "Δ", what: "Change in option price for a $1 move in the stock. Also a rough hedge ratio: delta 0.50 behaves like 50 shares per 100-share contract.", sign: "Call 0 to +1, put −1 to 0 (put delta = call delta − 1 with no dividends). Long calls and short puts are bullish." },
  { id: "gamma", name: "Gamma", sym: "Γ", what: "How fast delta changes per $1 move. The curvature of the option's value.", sign: "Always ≥ 0 for a long option, same for calls and puts. Largest at the money close to expiry; short options are short gamma." },
  { id: "theta", name: "Theta", sym: "Θ", what: "Value an option loses each calendar day if nothing else changes (time decay).", sign: "Negative for long options, positive for short ones. At the money it accelerates into expiry." },
  { id: "vega", name: "Vega", sym: "ν", what: "Change in option price for a 1 percentage-point rise in implied volatility.", sign: "Positive for long options (calls and puts alike); biggest at the money and for longer expiries." },
  { id: "rho", name: "Rho", sym: "ρ", what: "Change in option price for a 1 percentage-point rise in interest rates.", sign: "Calls positive, puts negative. Small except for long-dated options." },
];

export function Greeks() {
  const [g, setG] = createSignal<Metric>("delta");
  const [right, setRight] = createSignal<"call" | "put">("call");
  const [K, setK] = createSignal(100);
  const [D, setD] = createSignal(60);
  const [vol, setVol] = createSignal(25);
  const [view, setView] = createSignal<View>("2d");
  const [res] = createResource(
    () => ({ legs: [{ right: right(), strike: K(), qty: 1 }], spot: SPOT, vol: vol() / 100, days_max: D(), days_min: 1, nt: 61, nx: 61, metric: g() }),
    fetchSurface,
  );
  const [g3] = createResource(() => grid3d(view() === "3d", [{ right: right(), strike: K(), qty: 1 }], vol() / 100, g(), D()), fetchSurface);
  const s = (): Surface | undefined => (res.latest?.metric === g() ? res.latest : undefined);
  const info = () => GREEKS.find((x) => x.id === g())!;
  const rows = () => {
    const sf = s();
    if (!sf) return [];
    return [D(), D() / 3, Math.max(2, D() / 9)].map((d) => nearest(sf.days, d));
  };
  const yr = (): [number, number] => {
    const sf = s();
    if (!sf) return [0, 1];
    const lo = Math.min(0, sf.min), hi = Math.max(0, sf.max);
    const pad = (hi - lo) * 0.08 || 0.1;
    return [lo - (lo < 0 ? pad : 0), hi + pad];
  };
  const fmtY = (v: number) => (Math.abs(v) < 0.1 && v !== 0 ? v.toFixed(3) : v.toFixed(2));
  const cols = [ATM - 5, ATM, ATM + 5];
  const styles = ["c-dim dash", "c-teal", "c-acc"];
  return (
    <div class="edu-demo">
      <div class="row">
        <Seg value={g()} onChange={setG} options={GREEKS.map((x) => ({ id: x.id, label: x.name }))} testid="greek-pick" />
        <Seg value={right()} onChange={setRight} options={[{ id: "call", label: "Call" }, { id: "put", label: "Put" }]} testid="greek-right" />
        <ViewSwitch value={view()} onChange={setView} testid="greek-view" />
      </div>
      <Show when={res.error}><Offline err={res.error} /></Show>
      <Show when={view() === "2d"} fallback={<SurfaceCanvas sf={g3.latest?.metric === g() ? g3.latest : undefined} strikes={[K()]} loading={g3.loading} height={420} />}>
      <div class="edu-two">
        <div>
          <h4>{info().name} vs the stock price</h4>
          <Chart x={[70, 130]} y={yr()} xfmt={(v) => v.toFixed(0)} yfmt={fmtY} xlabel="stock price →" ylabel={`${info().name} (${UNITS[g()]})`} testid="greek-vs-spot">
            {(c) => (
              <Show when={s()}>
                {(sf) => (
                  <>
                    <line class="ln dash c-dim" x1={c.X(K())} x2={c.X(K())} y1={c.Y(c.y0)} y2={c.Y(c.y1)} />
                    <For each={rows()}>{(ri, i) => <path class={`ln ${["c-acc", "c-teal", "c-dim dash"][i()]}`} d={pathD(sf().spots, sf().z[ri], c.X, c.Y)} />}</For>
                  </>
                )}
              </Show>
            )}
          </Chart>
          <Legend items={rows().map((ri, i) => ({ cls: ["ln-acc", "ln-teal", "ln-dim"][i], label: `${Math.round(s()?.days[ri] ?? 0)} days left` }))} />
        </div>
        <div>
          <h4>{info().name} as time passes</h4>
          <Chart x={[D(), 1]} y={yr()} xticks={[D(), D() * 0.75, D() * 0.5, D() * 0.25, 1].map((v) => Math.round(v))} xfmt={(v) => `${v}d`} yfmt={fmtY} xlabel="days to expiry → (time passes right)" testid="greek-vs-time">
            {(c) => (
              <Show when={s()}>
                {(sf) => <For each={cols}>{(ci, i) => <path class={`ln ${styles[i()]}`} d={pathD(sf().days, sf().z.map((r) => r[ci]), c.X, c.Y)} />}</For>}
              </Show>
            )}
          </Chart>
          <Legend items={[{ cls: "ln-dim", label: "stock 5 below" }, { cls: "ln-teal", label: "stock at 100" }, { cls: "ln-acc", label: "stock 5 above" }]} />
        </div>
      </div>
      </Show>
      <div class="edu-ctl wide">
        <Slider label="Strike" value={K()} min={90} max={110} onInput={setK} fmt={(v) => `$${v}`} testid="greek-strike" />
        <Slider label="Days to expiry" value={D()} min={10} max={180} onInput={setD} testid="greek-days" />
        <Slider label="Volatility" value={vol()} min={8} max={90} onInput={setVol} fmt={(v) => `${v}%`} testid="greek-vol" />
        <div class="edu-note"><b>{info().sym} {info().name}</b> · {info().what}<br /><span class="dim">{info().sign}</span><br /><span class="dim small">Per share, long one option. Units: {UNITS[g()]}. ×100 for one contract. Computed by bm-options (European Black-Scholes-Merton, rate 4%).</span></div>
      </div>
    </div>
  );
}

// ---------- Implied vs realized volatility ----------

const N_IV = 160;
const SHOCK = [70, 100] as const;

export function IvRv() {
  const [base, setBase] = createSignal(18);
  const [iv, setIv] = createSignal(24);
  const rets = createMemo(() => returns(7, N_IV, (i) => (i >= SHOCK[0] && i < SHOCK[1] ? base() * 2 : base()) / 100, 0.05));
  const px = createMemo(() => toPrices(rets()));
  const rv = createMemo(() => rollingVol(rets(), 20));
  const idx = Array.from({ length: N_IV }, (_, i) => i + 1);
  const avgRv = () => mean(rv().filter(Number.isFinite)) * 100;
  const pxHi = () => Math.max(...px()) * 1.02, pxLo = () => Math.min(...px()) * 0.98;
  const rvTop = () => Math.max(40, ...rv().filter(Number.isFinite).map((v) => v * 100), iv()) * 1.1;
  return (
    <div class="edu-demo">
      <div class="edu-two">
        <div>
          <h4>A made-up price path</h4>
          <Chart x={[0, N_IV]} y={[pxLo(), pxHi()]} xticks={[0, 40, 80, 120, 160]} xlabel="trading day →" yfmt={(v) => v.toFixed(0)} testid="ivrv-price">
            {(c) => (
              <>
                <rect class="fill tv" x={c.X(SHOCK[0])} y={c.Y(c.y1)} width={c.X(SHOCK[1]) - c.X(SHOCK[0])} height={c.Y(c.y0) - c.Y(c.y1)} />
                <text class="al" x={c.X(SHOCK[0]) + 4} y={c.Y(c.y1) + 12}>vol shock</text>
                <path class="ln c-dim" d={pathD([0, ...idx], px(), c.X, c.Y)} />
              </>
            )}
          </Chart>
        </div>
        <div>
          <h4>Implied (what the market charged) vs realized (what happened)</h4>
          <Chart x={[0, N_IV]} y={[0, rvTop()]} xticks={[0, 40, 80, 120, 160]} xlabel="trading day →" yfmt={(v) => `${v.toFixed(0)}%`} testid="ivrv-vol">
            {(c) => (
              <>
                <path class="ln dash c-acc" d={pathD([0, N_IV], [iv(), iv()], c.X, c.Y)} />
                <path class="ln c-teal" d={pathD(idx, rv().map((v) => v * 100), c.X, c.Y)} />
              </>
            )}
          </Chart>
          <Legend items={[{ cls: "ln-acc", label: "implied vol (flat, you set it)" }, { cls: "ln-teal", label: "realized vol (20-day, annualized)" }]} />
        </div>
      </div>
      <div class="edu-ctl wide">
        <Slider label="True volatility of the stock" value={base()} min={8} max={45} onInput={setBase} fmt={(v) => `${v}%`} testid="ivrv-base" />
        <Slider label="Implied volatility priced in" value={iv()} min={8} max={60} onInput={setIv} fmt={(v) => `${v}%`} testid="ivrv-iv" />
        <Readout items={[
          { k: "Average realized vol", v: `${avgRv().toFixed(1)}%` },
          { k: "Implied vol", v: `${iv()}%` },
          { k: "Implied minus realized", v: `${(iv() - avgRv()).toFixed(1)} pts`, cls: iv() - avgRv() > 0 ? "up" : "down" },
          { k: "Full-sample realized", v: `${(annVol(rets()) * 100).toFixed(1)}%` },
        ]} />
        <p class="dim small">Implied &gt; realized favors option sellers; implied &lt; realized favors buyers. On average index options trade rich (the volatility risk premium), but the occasional shock like the shaded one costs sellers more than many quiet weeks earned. Illustrative data, not market data.</p>
      </div>
    </div>
  );
}

// ---------- Strategies ----------

const INFO: Record<string, { text: string; risk: string }> = {
  long_call: { text: "Pay a premium for the right to buy at the strike. Bullish; you profit if the stock rises beyond strike + premium.", risk: "Defined risk: lose the premium at most." },
  long_put: { text: "Pay a premium for the right to sell at the strike. Bearish; profits as the stock falls below strike − premium.", risk: "Defined risk: lose the premium at most." },
  bull_call: { text: "Buy a lower-strike call, sell a higher-strike call. Cheaper than the lone call, with profit capped at the upper strike.", risk: "Defined risk: net debit; max profit = width − debit." },
  bear_put: { text: "Buy a higher-strike put, sell a lower-strike put. A cheaper bearish bet with profit capped at the lower strike.", risk: "Defined risk: net debit; max profit = width − debit." },
  straddle: { text: "Buy a call and a put at the same strike. You win on a big move either way and lose if the stock stays put.", risk: "Defined risk: total premium; you need a move larger than that premium." },
  condor: { text: "Sell a put spread and a call spread around the price. You collect a credit and profit if the stock stays between the short strikes.", risk: "Defined risk: max profit = credit; max loss = wing width − credit." },
  covered_call: { text: "Own 100 shares and sell a call against them. You earn the premium, but give up gains above the strike.", risk: "Covered: the shares back the short call. Still loses if the stock falls." },
  csp: { text: "Sell a put and keep enough cash to buy the shares at the strike. You earn the premium and may end up buying the stock at a discount.", risk: "Cash-secured: max loss = strike − premium if the stock goes to zero." },
  collar: { text: "Own shares, buy a protective put and sell a call to pay for it. Locks a range: a floor below, a cap above.", risk: "Bounded both ways: worst and best case are known up front." },
  protective_put: { text: "Own shares and buy a put: insurance with a deductible. You keep the upside; the put sets a floor.", risk: "Floor at the strike, minus the cost of the put." },
};

export function Strategies() {
  const [id, setId] = createSignal("condor");
  const def = () => STRATEGIES.find((s) => s.id === id())!;
  // Strikes are keyed by strategy id: switching strategy falls back to its default strikes.
  const [st, setSt] = createSignal<{ id: string; v: number[] }>({ id: "", v: [] });
  const ks = () => (st().id === id() ? st().v : def().strikes.map((s) => Math.round(s.rel * SPOT)));
  const [D, setD] = createSignal(45);
  const [vol, setVol] = createSignal(25);
  const [view, setView] = createSignal<View>("2d");
  const [res] = createResource(
    () => ({ legs: def().legs(ks(), SPOT), spot: SPOT, vol: vol() / 100, days_max: D(), days_min: 0, nt: 3, nx: 61, metric: "pnl" as const }),
    fetchSurface,
  );
  const [g3] = createResource(() => grid3d(view() === "3d", def().legs(ks(), SPOT), vol() / 100, "pnl", D()), fetchSurface);
  const s = (): Surface | undefined => res.latest;
  const setK = (i: number, v: number) => setSt({ id: id(), v: reorderStrikes(ks(), i, v) });
  const facts = createMemo(() => {
    const sf = s();
    if (!sf) return null;
    const e = sf.entry, k = ks(), x = id();
    const widths = x === "condor" ? Math.max(k[1] - k[0], k[3] - k[2]) : k[1] - k[0];
    let best: number | null, worst: number;
    switch (x) {
      case "long_call": best = null; worst = -e; break;
      case "long_put": best = k[0] - e; worst = -e; break;
      case "bull_call": case "bear_put": best = widths - e; worst = -e; break;
      case "straddle": best = null; worst = -e; break;
      case "condor": best = -e; worst = -(widths + e); break;
      case "covered_call": best = k[0] - e; worst = -e; break;
      case "csp": best = -e; worst = -(k[0] + e); break;
      case "collar": best = k[1] - e; worst = k[0] - e; break;
      default: best = null; worst = k[0] - e; // protective put
    }
    const row = sf.z[0];
    const be: number[] = [];
    row.forEach((y, i) => {
      if (i && Math.sign(y) !== Math.sign(row[i - 1]) && row[i - 1] !== 0) be.push(sf.spots[i - 1] + ((sf.spots[i] - sf.spots[i - 1]) * (0 - row[i - 1])) / (y - row[i - 1]));
    });
    return { e, best, worst, be };
  });
  const yr = (): [number, number] => {
    const sf = s();
    if (!sf) return [-100, 100];
    const lo = Math.min(...sf.z.flat()) * 100, hi = Math.max(...sf.z.flat()) * 100;
    const pad = (hi - lo) * 0.1 || 10;
    return [lo - pad, hi + pad];
  };
  const dollars = (v: number | null, per = 100) => (v === null ? "unbounded" : money(v * per, 0));
  return (
    <div class="edu-demo">
      <div class="row wrap"><Seg value={id()} onChange={setId} options={STRATEGIES.map((x) => ({ id: x.id, label: x.name }))} testid="strat-pick" /></div>
      <p class="small"><b>{def().name}.</b> {INFO[id()].text} <span class="dim">{INFO[id()].risk}</span></p>
      <div class="row"><ViewSwitch value={view()} onChange={setView} testid="strat-view" /></div>
      <Show when={res.error}><Offline err={res.error} /></Show>
      <Show when={view() === "2d"} fallback={<SurfaceCanvas sf={g3.latest} strikes={ks()} loading={g3.loading} height={420} />}>
      <Chart x={[70, 130]} y={yr()} xfmt={(v) => v.toFixed(0)} yfmt={(v) => `${v < 0 ? "-" : ""}$${Math.abs(v).toFixed(0)}`} xlabel="stock price →" ylabel="P&L per contract (×100 shares)" testid="strat-chart">
        {(c) => (
          <Show when={s()}>
            {(sf) => (
              <>
                <For each={ks()}>{(k) => <line class="ln dash c-dim thin" x1={c.X(k)} x2={c.X(k)} y1={c.Y(c.y0)} y2={c.Y(c.y1)} />}</For>
                <path class="ln c-dim dash" d={pathD(sf().spots, sf().z[2].map((v) => v * 100), c.X, c.Y)} />
                <path class="ln c-teal" d={pathD(sf().spots, sf().z[1].map((v) => v * 100), c.X, c.Y)} />
                <path class="ln c-acc strong" d={pathD(sf().spots, sf().z[0].map((v) => v * 100), c.X, c.Y)} />
                <For each={facts()?.be ?? []}>{(b) => <circle class="dot c-acc" cx={c.X(b)} cy={c.Y(0)} r={4} />}</For>
              </>
            )}
          </Show>
        )}
      </Chart>
      <Legend items={[{ cls: "ln-acc", label: "at expiry" }, { cls: "ln-teal", label: `halfway (${Math.round(D() / 2)} days left)` }, { cls: "ln-dim", label: "today (if the stock jumped now)" }]} />
      </Show>
      <div class="edu-ctl wide">
        <For each={def().strikes}>{(st, i) => <Slider label={st.label} value={ks()[i()]} min={70} max={130} onInput={(v) => setK(i(), v)} fmt={(v) => `$${v}`} testid={`strat-k${i()}`} />}</For>
        <Slider label="Days to expiry" value={D()} min={7} max={120} onInput={setD} testid="strat-days" />
        <Slider label="Volatility" value={vol()} min={8} max={90} onInput={setVol} fmt={(v) => `${v}%`} testid="strat-vol" />
        <Show when={facts()}>
          {(f) => (
            <Readout items={[
              { k: f().e >= 0 ? "Net cost to open" : "Net credit received", v: `${money(Math.abs(f().e) * 100, 0)} per contract` },
              { k: "Best case at expiry", v: dollars(f().best), cls: "up" },
              { k: "Worst case at expiry", v: dollars(f().worst), cls: f().worst < 0 ? "down" : "up" },
              { k: "Breakeven(s)", v: f().be.length ? f().be.map((b) => money(b)).join(" and ") : "none in range" },
            ]} />
          )}
        </Show>
        <p class="dim small">Spot is fixed at $100. Premiums are bm-options Black-Scholes-Merton values at your volatility (rate 4%). Real quotes differ: you pay the ask and receive the bid.</p>
      </div>
    </div>
  );
}
