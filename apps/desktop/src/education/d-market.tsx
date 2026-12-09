// Diagrams: stocks and orders, indexes and ETFs, volatility and the VIX.
import { For, Show, createMemo, createSignal } from "solid-js";
import { Chart, Legend, Readout, Seg, Slider, pathD, money, pctS } from "./charts";
import { rng } from "./sim";

// ---------- Order book, spread, market vs limit, slippage ----------

const ASK_SIZES = [300, 500, 800, 1200, 1500]; // best ask first
const BID_SIZES = [400, 600, 700, 1000, 1400]; // best bid first
const TICK = 0.01;

export function OrderBook() {
  const [spreadC, setSpreadC] = createSignal(4); // cents
  const [side, setSide] = createSignal<"buy" | "sell">("buy");
  const [type, setType] = createSignal<"market" | "limit">("market");
  const [qty, setQty] = createSignal(1500);
  const [limOff, setLimOff] = createSignal(0); // cents from mid
  const mid = 100;
  const book = createMemo(() => {
    const half = spreadC() / 200;
    const asks = ASK_SIZES.map((size, i) => ({ px: +(mid + half + i * TICK).toFixed(2), size }));
    const bids = BID_SIZES.map((size, i) => ({ px: +(mid - half - i * TICK).toFixed(2), size }));
    return { asks, bids };
  });
  const limitPx = () => +(mid + limOff() / 100).toFixed(2);
  const fill = createMemo(() => {
    const levels = side() === "buy" ? book().asks : book().bids;
    let left = qty();
    let cost = 0;
    const taken: number[] = [];
    for (const lv of levels) {
      const ok = type() === "market" || (side() === "buy" ? lv.px <= limitPx() + 1e-9 : lv.px >= limitPx() - 1e-9);
      const take = ok ? Math.min(left, lv.size) : 0;
      taken.push(take);
      cost += take * lv.px;
      left -= take;
    }
    const filled = qty() - left;
    const avg = filled ? cost / filled : NaN;
    const slip = filled ? (side() === "buy" ? avg - mid : mid - avg) : NaN;
    return { taken, filled, left, avg, slip, bps: slip / mid * 1e4 };
  });
  const bestBid = () => book().bids[0].px;
  const bestAsk = () => book().asks[0].px;
  const maxSize = Math.max(...ASK_SIZES, ...BID_SIZES);
  const RH = 22;
  const rows = () => [...book().asks.map((l, i) => ({ ...l, kind: "ask" as const, i })).reverse(), ...book().bids.map((l, i) => ({ ...l, kind: "bid" as const, i }))];
  const GAP = 26;
  const rowY = (idx: number) => 22 + idx * RH + (idx >= 5 ? GAP : 0);
  return (
    <div class="edu-demo">
      <div class="edu-split">
        <svg class="edu-svg book" viewBox="0 0 330 316" role="img" data-testid="order-book">
          <For each={rows()}>
            {(r, idx) => {
              const hit = () => (r.kind === (side() === "buy" ? "ask" : "bid") ? fill().taken[r.i] : 0);
              return (
                <g>
                  <rect class={`bar ${r.kind}`} x={110} y={rowY(idx())} width={(r.size / maxSize) * 190} height={RH - 4} />
                  <Show when={hit() > 0}><rect class="bar hit" x={110} y={rowY(idx())} width={(hit() / maxSize) * 190} height={RH - 4} /></Show>
                  <text class="tk mono" x={102} y={rowY(idx()) + 13} text-anchor="end">{r.px.toFixed(2)}</text>
                  <text class="tk mono" x={116} y={rowY(idx()) + 13}>{r.size}</text>
                </g>
              );
            }}
          </For>
          <line class="gl" x1={8} x2={320} y1={rowY(5) - GAP / 2 - 2} y2={rowY(5) - GAP / 2 - 2} />
          <text class="al" x={8} y={rowY(5) - GAP / 2 + 3}>spread {money(bestAsk() - bestBid())} · mid {money(mid)}</text>
          <text class="al" x={8} y={13}>ASKS (sellers)</text>
          <text class="al" x={8} y={310}>BIDS (buyers)</text>
          <Show when={type() === "limit"}>
            <text class="al" x={320} y={310} text-anchor="end">your limit {money(limitPx())}</text>
          </Show>
        </svg>
        <div class="edu-ctl">
          <Slider label="Spread" value={spreadC()} min={1} max={20} fmt={(v) => `${v}¢`} onInput={setSpreadC} testid="ob-spread" />
          <div class="row"><Seg value={side()} onChange={setSide} options={[{ id: "buy", label: "Buy" }, { id: "sell", label: "Sell" }]} testid="ob-side" />
            <Seg value={type()} onChange={setType} options={[{ id: "market", label: "Market" }, { id: "limit", label: "Limit" }]} testid="ob-type" /></div>
          <Slider label="Shares" value={qty()} min={100} max={4000} step={100} onInput={setQty} testid="ob-qty" />
          <Show when={type() === "limit"}>
            <Slider label="Limit vs mid" value={limOff()} min={-12} max={12} fmt={(v) => `${v >= 0 ? "+" : ""}${v}¢ → ${money(100 + v / 100)}`} onInput={setLimOff} testid="ob-limit" />
          </Show>
          <Readout items={[
            { k: "Filled", v: `${fill().filled} of ${qty()} shares` },
            { k: "Average price", v: Number.isFinite(fill().avg) ? money(fill().avg, 4) : "no fill" },
            { k: "Slippage vs mid", v: Number.isFinite(fill().slip) ? `${(fill().slip * 100).toFixed(2)}¢ / ${fill().bps.toFixed(1)} bps` : "n/a", cls: fill().slip > 0 ? "down" : "" },
            { k: "Left unfilled", v: fill().left ? `${fill().left} ${type() === "limit" ? "(rests on the book at your limit)" : "(book too thin)"}` : "0" },
          ]} />
        </div>
      </div>
      <Legend items={[{ cls: "ask", label: "asks: lowest price a seller accepts" }, { cls: "bid", label: "bids: highest price a buyer pays" }, { cls: "hit", label: "liquidity your order takes" }]} />
    </div>
  );
}

// ---------- Index weighting and the ETF creation/redemption loop ----------

const COMPANIES = [
  { t: "ALFA", price: 400, shares: 5 },
  { t: "BRVO", price: 250, shares: 6 },
  { t: "CHAR", price: 120, shares: 8 },
  { t: "DELT", price: 60, shares: 10 },
  { t: "ECHO", price: 30, shares: 12 },
  { t: "FOXT", price: 15, shares: 12 },
];

export function IndexWeights() {
  const [who, setWho] = createSignal(0);
  const [move, setMove] = createSignal(-10);
  const caps = COMPANIES.map((c) => c.price * c.shares);
  const sch = [
    { id: "cap", name: "Market-cap weighted (S&P 500 style)", w: caps.map((c) => c / caps.reduce((a, b) => a + b, 0)) },
    { id: "price", name: "Price weighted (Dow style)", w: COMPANIES.map((c) => c.price / COMPANIES.reduce((a, b) => a + b.price, 0)) },
    { id: "equal", name: "Equal weighted", w: COMPANIES.map(() => 1 / COMPANIES.length) },
  ];
  const BW = 440;
  const shade = ["c1", "c2", "c3", "c4", "c5", "c6"];
  return (
    <div class="edu-demo">
      <svg class="edu-svg" viewBox="0 0 640 190" role="img" data-testid="index-weights">
        <For each={sch}>
          {(s, r) => {
            let x = 0;
            return (
              <g transform={`translate(150 ${14 + r() * 56})`}>
                <text class="tk" x={-8} y={19} text-anchor="end">{["cap", "price", "equal"][r()]}</text>
                <For each={s.w}>
                  {(w, i) => {
                    const x0 = x;
                    x += w * BW;
                    return (
                      <g>
                        <rect class={`bseg ${shade[i()]}`} classList={{ sel: i() === who() }} x={x0} y={0} width={w * BW - 1} height={36} />
                        <Show when={w * BW > 34}><text class="tk on-bar" x={x0 + 4} y={14}>{COMPANIES[i()].t}</text><text class="tk on-bar" x={x0 + 4} y={28}>{pctS(w, 0)}</text></Show>
                      </g>
                    );
                  }}
                </For>
              </g>
            );
          }}
        </For>
      </svg>
      <div class="edu-ctl wide">
        <div class="row"><span class="dim">Company that moves</span>
          <Seg value={String(who())} onChange={(v) => setWho(Number(v))} options={COMPANIES.map((c, i) => ({ id: String(i), label: c.t }))} testid="idx-who" /></div>
        <Slider label="Its move" value={move()} min={-30} max={30} fmt={(v) => `${v > 0 ? "+" : ""}${v}%`} onInput={setMove} testid="idx-move" />
        <Readout items={sch.map((s) => ({ k: `Index change, ${s.id === "cap" ? "cap-weighted" : s.id === "price" ? "price-weighted" : "equal-weighted"}`, v: `${(s.w[who()] * move()).toFixed(2)}%`, cls: s.w[who()] * move() < 0 ? "down" : "up" }))} />
        <p class="dim small">Same stock, same move: the index reacts by weight × move. In a cap-weighted index the biggest companies drive the result; in a price-weighted index a high share price (not a high company value) does.</p>
      </div>
    </div>
  );
}

export function EtfLoop() {
  const [prem, setPrem] = createSignal(0.4); // % vs NAV
  const above = () => prem() > 0.05, below = () => prem() < -0.05;
  const msg = () => above()
    ? "ETF trades ABOVE its basket value: an authorized participant buys the stocks, delivers the basket to the fund, receives new ETF shares and sells them. More supply pushes the ETF price back down."
    : below()
      ? "ETF trades BELOW its basket value: an authorized participant buys cheap ETF shares, hands them to the fund, receives the stocks and sells them. Less ETF supply pulls the price back up."
      : "ETF price ≈ NAV (net asset value per share): nothing to arbitrage.";
  return (
    <div class="edu-demo">
      <svg class="edu-svg" viewBox="0 0 640 170" role="img" data-testid="etf-loop">
        <defs><marker id="edu-arr" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="7" markerHeight="7" orient="auto"><path d="M0,0 L8,4 L0,8 z" class="arrow-head" /></marker></defs>
        <rect class="box" x={10} y={50} width={150} height={60} /><text class="lbl" x={85} y={78} text-anchor="middle">Basket of</text><text class="lbl" x={85} y={96} text-anchor="middle">stocks (the index)</text>
        <rect class="box acc" x={245} y={50} width={150} height={60} /><text class="lbl" x={320} y={78} text-anchor="middle">ETF fund</text><text class="lbl" x={320} y={96} text-anchor="middle">holds the basket</text>
        <rect class="box" x={480} y={50} width={150} height={60} /><text class="lbl" x={555} y={78} text-anchor="middle">Investors trade</text><text class="lbl" x={555} y={96} text-anchor="middle">ETF on the exchange</text>
        <path class="arrow" d="M160,70 L245,70" marker-end="url(#edu-arr)" /><path class="arrow" d="M245,92 L160,92" marker-end="url(#edu-arr)" />
        <text class="al" x={202} y={62} text-anchor="middle">create</text><text class="al" x={202} y={108} text-anchor="middle">redeem</text>
        <path class="arrow" d="M395,70 L480,70" marker-end="url(#edu-arr)" /><path class="arrow" d="M480,92 L395,92" marker-end="url(#edu-arr)" />
        <text class="al" x={437} y={62} text-anchor="middle">buy</text><text class="al" x={437} y={108} text-anchor="middle">sell</text>
        <text class="al" x={202} y={140} text-anchor="middle">authorized participants</text>
        <text class="al" x={437} y={140} text-anchor="middle">any broker account</text>
      </svg>
      <div class="edu-ctl wide">
        <Slider label="ETF price vs NAV" value={prem()} min={-1} max={1} step={0.05} fmt={(v) => `${v > 0 ? "+" : ""}${v.toFixed(2)}%`} onInput={setPrem} testid="etf-prem" />
        <p class="small" data-testid="etf-msg">{msg()}</p>
      </div>
    </div>
  );
}

// ---------- Volatility and the VIX ----------

const ZPATHS = Array.from({ length: 10 }, (_, k) => {
  const { n } = rng(100 + k);
  return Array.from({ length: 21 }, () => n());
});

export function VolCone() {
  const [vol, setVol] = createSignal(20);
  const sig = () => vol() / 100;
  const days = Array.from({ length: 22 }, (_, i) => i);
  const band = (k: number) => days.map((t) => 100 * Math.exp(k * sig() * Math.sqrt(t / 252)));
  const paths = createMemo(() =>
    ZPATHS.map((z) => {
      const out = [100];
      z.forEach((e) => out.push(out[out.length - 1] * Math.exp(-0.5 * (sig() ** 2) / 252 + (sig() / Math.sqrt(252)) * e)));
      return out;
    }),
  );
  const top = () => Math.max(110, ...band(2)) + 1;
  const dn = () => 100 * Math.exp(-2 * sig() * Math.sqrt(21 / 252));
  const lo = () => Math.min(90, dn()) - 1;
  return (
    <div class="edu-demo">
      <Chart x={[0, 21]} y={[lo(), top()]} xticks={[0, 5, 10, 15, 21]} xfmt={(v) => `${v}d`} yfmt={(v) => v.toFixed(0)} xlabel="trading days" ylabel="price (start 100)" testid="vol-cone">
        {(s) => (
          <>
            <For each={[2, -2]}>{(k) => <path class="ln dash faint" d={pathD(days, band(k), s.X, s.Y)} />}</For>
            <For each={[1, -1]}>{(k) => <path class="ln dash c-acc" d={pathD(days, band(k), s.X, s.Y)} />}</For>
            <For each={paths()}>{(p) => <path class="ln thin c-dim" d={pathD(days, p, s.X, s.Y)} />}</For>
          </>
        )}
      </Chart>
      <Legend items={[{ cls: "ln-acc", label: "±1σ (about 68% of outcomes)" }, { cls: "ln-faint", label: "±2σ (about 95%)" }, { cls: "ln-dim", label: "10 sample paths at this volatility" }]} />
      <div class="edu-ctl wide">
        <Slider label="Annualized volatility (like the VIX)" value={vol()} min={8} max={80} fmt={(v) => `${v}%`} onInput={setVol} testid="vol-slider" />
        <Readout items={[
          { k: "Typical daily move (1σ)", v: `±${(vol() / Math.sqrt(252)).toFixed(2)}%` },
          { k: "30-day move (1σ)", v: `±${(vol() * Math.sqrt(30 / 365)).toFixed(1)}%` },
          { k: "Yearly move (1σ)", v: `±${vol().toFixed(0)}%` },
        ]} />
        <p class="dim small">Rule of thumb: annual vol ÷ √252 ≈ daily vol (252 trading days). The VIX is exactly this idea read from option prices: the S&P 500's expected annualized volatility over the next 30 days. A VIX of 20 implies roughly ±1.3% on a typical day.</p>
      </div>
    </div>
  );
}
