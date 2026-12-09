// Diagrams: backtesting pitfalls and portfolio strategies. All data is seeded and made up.
import { For, Match, Show, Switch, createMemo, createSignal } from "solid-js";
import { Chart, Legend, Readout, Seg, Slider, money, pathD, pctS } from "./charts";
import { annVol, cumulative, drawdown, mean, returns, rng, rollingVol, sharpe, sma, stdev, toPrices } from "./sim";

// ================= Backtesting =================

const POOL = 500, IS_N = 756, ALL_N = 1512; // 3 years in-sample, 3 years out-of-sample
let pool: number[][] | null = null;
const getPool = () => {
  if (!pool) {
    const { n } = rng(2024);
    pool = Array.from({ length: POOL }, () => Array.from({ length: ALL_N }, () => 0.01 * n()));
  }
  return pool;
};
const COUNTS = [1, 2, 5, 10, 20, 50, 100, 200, 500];

function Overfit() {
  const [ci, setCi] = createSignal(6);
  const n = () => COUNTS[ci()];
  const best = createMemo(() => {
    const p = getPool();
    let b = 0, bs = -Infinity;
    for (let i = 0; i < n(); i++) {
      const s = sharpe(p[i].slice(0, IS_N));
      if (s > bs) { bs = s; b = i; }
    }
    const r = p[b];
    return { r, is: bs, oos: sharpe(r.slice(IS_N)), eq: cumulative(r) };
  });
  const idx = () => best().eq.map((_, i) => i);
  return (
    <div class="edu-demo">
      <Chart x={[0, ALL_N]} y={[Math.min(...best().eq) * 0.95, Math.max(...best().eq) * 1.05]} xticks={[0, 252, 504, 756, 1008, 1260, 1512]} xfmt={(v) => `yr ${v / 252}`} yfmt={(v) => v.toFixed(2)} ylabel="growth of $1" testid="overfit-chart">
        {(c) => (
          <>
            <rect class="fill tv" x={c.X(0)} y={c.Y(c.y1)} width={c.X(IS_N) - c.X(0)} height={c.Y(c.y0) - c.Y(c.y1)} />
            <text class="al" x={c.X(0) + 6} y={c.Y(c.y1) + 30}>in-sample: where the winner was picked</text>
            <text class="al" x={c.X(IS_N) + 6} y={c.Y(c.y1) + 30}>out-of-sample: the next 3 years</text>
            <path class="ln c-acc" d={pathD(idx(), best().eq, c.X, c.Y)} />
          </>
        )}
      </Chart>
      <div class="edu-ctl wide">
        <Slider label="Candidate strategies tried" value={ci()} min={0} max={COUNTS.length - 1} fmt={() => String(n())} onInput={setCi} testid="overfit-n" />
        <Readout items={[
          { k: "Sharpe of the best, in-sample", v: best().is.toFixed(2), cls: "up" },
          { k: "Same strategy, out-of-sample", v: best().oos.toFixed(2), cls: best().oos < 0.3 ? "down" : "" },
        ]} />
        <p class="dim small">Every candidate here is a coin flip: random daily returns with zero real edge. Pick the best of many and the past looks brilliant; the future does not follow. Tuning parameters is the same as trying many strategies. Guard: out-of-sample data, walk-forward, few parameters, and a reason the edge should exist.</p>
      </div>
    </div>
  );
}

function WalkForward() {
  const [train, setTrain] = createSignal(3);
  const [test, setTest] = createSignal(1);
  const TOTAL = 10;
  const folds = () => Math.max(0, Math.floor((TOTAL - train()) / test()));
  const ROW = 22;
  const X = (y: number) => 70 + (y / TOTAL) * 540;
  const fs = () => Array.from({ length: folds() }, (_, i) => i);
  return (
    <div class="edu-demo">
      <svg class="edu-svg" viewBox={`0 0 640 ${40 + (folds() + 1) * ROW + 20}`} role="img" data-testid="walk-forward">
        <For each={fs()}>
          {(i) => (
            <g>
              <text class="tk" x={62} y={26 + i * ROW} text-anchor="end">fold {i + 1}</text>
              <rect class="bseg muted" x={X(i * test())} y={14 + i * ROW} width={X(train()) - X(0)} height={ROW - 6} />
              <rect class="bseg acc" x={X(i * test() + train())} y={14 + i * ROW} width={X(test()) - X(0)} height={ROW - 6} />
            </g>
          )}
        </For>
        <g transform={`translate(0 ${folds() * ROW + 8})`}>
          <text class="tk" x={62} y={26} text-anchor="end">result</text>
          <For each={fs()}>{(i) => <rect class="bseg acc" x={X(i * test() + train())} y={14} width={X(test()) - X(0) - 1} height={ROW - 6} />}</For>
        </g>
        <text class="al" x={X(0)} y={40 + (folds() + 1) * ROW + 14}>year 0</text>
        <text class="al" x={X(TOTAL)} y={40 + (folds() + 1) * ROW + 14} text-anchor="end">year {TOTAL}</text>
      </svg>
      <Legend items={[{ cls: "bseg muted", label: "train: choose parameters here" }, { cls: "bseg acc", label: "test: trade them on data the fit never saw" }]} />
      <div class="edu-ctl wide">
        <Slider label="Training window" value={train()} min={1} max={6} step={1} fmt={(v) => `${v} yr`} onInput={setTrain} testid="wf-train" />
        <Slider label="Test window" value={test()} min={0.5} max={2} step={0.5} fmt={(v) => `${v} yr`} onInput={setTest} testid="wf-test" />
        <p class="small">{folds()} folds. Judge the strategy only on the stitched test periods (bottom row): every point in it was traded with parameters fitted on strictly earlier data.</p>
      </div>
    </div>
  );
}

function Survivor() {
  const [fail, setFail] = createSignal(25);
  const [loss, setLoss] = createSignal(80);
  const [g, setG] = createSignal(9);
  const mult = () => (1 + g() / 100) ** 10;
  const survivors = () => g() / 100;
  const everyone = () => {
    const m = (1 - fail() / 100) * mult() + (fail() / 100) * (1 - loss() / 100);
    return m ** 0.1 - 1;
  };
  const bars = () => [
    { k: "What a backtest of today's index members sees", v: survivors(), cls: "muted" },
    { k: "What an investor who held everyone from the start earned", v: everyone(), cls: "acc" },
  ];
  const top = () => Math.max(0.05, survivors()) * 1.2;
  return (
    <div class="edu-demo">
      <svg class="edu-svg" viewBox="0 0 640 150" role="img" data-testid="survivor-bars">
        <For each={bars()}>
          {(b, i) => (
            <g transform={`translate(240 ${16 + i() * 56})`}>
              <text class="tk" x={-8} y={20} text-anchor="end">{i() ? "everyone who was there" : "survivors only"}</text>
              <rect class={`bseg ${b.cls}`} x={0} y={4} width={Math.max(2, (Math.max(b.v, 0) / top()) * 360)} height={30} />
              <text class="tk" x={Math.max(2, (Math.max(b.v, 0) / top()) * 360) + 6} y={24}>{pctS(b.v, 2)} / yr</text>
            </g>
          )}
        </For>
      </svg>
      <div class="edu-ctl wide">
        <Slider label="Companies that failed or were dropped in 10 years" value={fail()} min={0} max={50} fmt={(v) => `${v}%`} onInput={setFail} testid="sv-fail" />
        <Slider label="Their average loss" value={loss()} min={30} max={100} fmt={(v) => `${v}%`} onInput={setLoss} testid="sv-loss" />
        <Slider label="Survivors' return" value={g()} min={2} max={15} fmt={(v) => `${v}%/yr`} onInput={setG} testid="sv-g" />
        <p class="dim small">Using only today's stocks quietly deletes the losers, so past returns look better than any real investor got. Fix: use point-in-time constituent lists that include delisted names. Illustrative arithmetic, not market data. (Look-ahead bias is the sibling error: using information the trader could not have had at the time.)</p>
      </div>
    </div>
  );
}

function Costs() {
  const [bps, setBps] = createSignal(10);
  const [trips, setTrips] = createSignal(60);
  const gross = createMemo(() => returns(5, 1260, () => 0.14, 0.13));
  const drag = () => (bps() / 1e4) * trips(); // annual drag as a fraction
  const net = createMemo(() => gross().map((r) => r - drag() / 252));
  const ge = createMemo(() => cumulative(gross()));
  const ne = createMemo(() => cumulative(net()));
  const idx = () => ge().map((_, i) => i);
  return (
    <div class="edu-demo">
      <Chart x={[0, 1260]} y={[Math.min(...ne(), 1) * 0.95, Math.max(...ge()) * 1.05]} xticks={[0, 252, 504, 756, 1008, 1260]} xfmt={(v) => `yr ${v / 252}`} yfmt={(v) => v.toFixed(2)} ylabel="growth of $1" testid="costs-chart">
        {(c) => (
          <>
            <path class="ln c-dim dash" d={pathD(idx(), ge(), c.X, c.Y)} />
            <path class="ln c-acc" d={pathD(idx(), ne(), c.X, c.Y)} />
          </>
        )}
      </Chart>
      <Legend items={[{ cls: "ln-dim", label: "gross: before costs" }, { cls: "ln-acc", label: "net: after costs" }]} />
      <div class="edu-ctl wide">
        <Slider label="Cost per round trip (spread + slippage + fees)" value={bps()} min={0} max={100} fmt={(v) => `${v} bps`} onInput={setBps} testid="cost-bps" />
        <Slider label="Round trips per year" value={trips()} min={1} max={250} onInput={setTrips} testid="cost-trips" />
        <Readout items={[
          { k: "Annual cost drag", v: pctS(drag(), 2), cls: "down" },
          { k: "Final, gross → net", v: `${money(ge()[1260] * 1000, 0)} → ${money(ne()[1260] * 1000, 0)} (per $1,000)` },
          { k: "Sharpe, gross → net", v: `${sharpe(gross()).toFixed(2)} → ${sharpe(net()).toFixed(2)}` },
        ]} />
        <p class="dim small">1 bp = 0.01%. A strategy that trades often must clear its costs every year. Backtests that assume fills at the mid-price, or no fees, overstate what is achievable; Beefmaster fills buys at the ask and sells at the bid.</p>
      </div>
    </div>
  );
}

export function Backtesting() {
  const [t, setT] = createSignal<"overfit" | "wf" | "survivor" | "costs">("overfit");
  return (
    <div class="edu-demo">
      <Seg value={t()} onChange={setT} testid="bt-tab" options={[{ id: "overfit", label: "Overfitting" }, { id: "wf", label: "Walk-forward" }, { id: "survivor", label: "Survivorship bias" }, { id: "costs", label: "Costs" }]} />
      <Switch>
        <Match when={t() === "overfit"}><Overfit /></Match>
        <Match when={t() === "wf"}><WalkForward /></Match>
        <Match when={t() === "survivor"}><Survivor /></Match>
        <Match when={t() === "costs"}><Costs /></Match>
      </Switch>
    </div>
  );
}

// ================= Portfolio strategies =================

function Trend() {
  const [win, setWin] = createSignal(100);
  const rets = createMemo(() => {
    const r = returns(11, 600, () => 0.16, 0);
    const drift = (i: number) => (i < 200 ? 0.0009 : i < 330 ? -0.0011 : i < 430 ? 0 : 0.0007);
    return r.map((x, i) => x + drift(i));
  });
  const px = createMemo(() => toPrices(rets()));
  const ma = createMemo(() => sma(px(), win()));
  // Hold when yesterday's close was above yesterday's average (no look-ahead).
  const pos = createMemo(() => rets().map((_, i) => (i >= 1 && px()[i] > ma()[i] ? 1 : 0)));
  const strat = createMemo(() => rets().map((r, i) => r * pos()[i]));
  const bh = createMemo(() => cumulative(rets()));
  const st = createMemo(() => cumulative(strat()));
  const idx = () => px().map((_, i) => i);
  const runs = () => {
    const out: { a: number; b: number }[] = [];
    let a = -1;
    pos().forEach((p, i) => {
      if (p && a < 0) a = i + 1;
      if ((!p || i === pos().length - 1) && a >= 0) { out.push({ a, b: i + 1 }); a = -1; }
    });
    return out;
  };
  return (
    <div class="edu-demo">
      <Chart x={[0, 600]} y={[Math.min(...px()) * 0.95, Math.max(...px()) * 1.05]} xticks={[0, 100, 200, 300, 400, 500, 600]} xfmt={(v) => `d${v}`} yfmt={(v) => v.toFixed(0)} testid="trend-chart">
        {(c) => (
          <>
            <For each={runs()}>{(r) => <rect class="fill tv" x={c.X(r.a)} y={c.Y(c.y1)} width={c.X(r.b) - c.X(r.a)} height={c.Y(c.y0) - c.Y(c.y1)} />}</For>
            <path class="ln c-dim" d={pathD(idx(), px(), c.X, c.Y)} />
            <path class="ln c-acc" d={pathD(idx(), ma(), c.X, c.Y)} />
          </>
        )}
      </Chart>
      <Legend items={[{ cls: "ln-dim", label: "price" }, { cls: "ln-acc", label: `${win()}-day average` }, { cls: "fill-tv", label: "invested (price above its average)" }]} />
      <div class="edu-ctl wide">
        <Slider label="Average length" value={win()} min={20} max={200} step={10} fmt={(v) => `${v} days`} onInput={setWin} testid="trend-win" />
        <Readout items={[
          { k: "Buy and hold: final / worst drawdown", v: `${bh()[600].toFixed(2)}× / −${(drawdown(bh()).max * 100).toFixed(0)}%` },
          { k: "Trend rule: final / worst drawdown", v: `${st()[600].toFixed(2)}× / −${(drawdown(st()).max * 100).toFixed(0)}%` },
        ]} />
        <p class="dim small">Rule: hold while price is above its moving average, otherwise sit in cash (signal read at yesterday's close). It sidesteps long declines but gets whipsawed in sideways stretches. Made-up path with an up, down, flat and up regime.</p>
      </div>
    </div>
  );
}

const ASSETS = (() => {
  const { n } = rng(77);
  return Array.from({ length: 8 }, (_, i) => ({ t: `AST${i + 1}`, r: 0.06 + 0.28 * n() })).sort((a, b) => b.r - a.r);
})();

function Momentum() {
  const [top, setTop] = createSignal(3);
  const [abs, setAbs] = createSignal<"off" | "on">("off");
  const picked = () => ASSETS.slice(0, top()).filter((a) => abs() === "off" || a.r > 0);
  const lo = Math.min(...ASSETS.map((a) => a.r), 0), hi = Math.max(...ASSETS.map((a) => a.r), 0);
  const BX = (v: number) => 120 + ((v - lo) / (hi - lo)) * 460;
  return (
    <div class="edu-demo">
      <svg class="edu-svg" viewBox="0 0 640 250" role="img" data-testid="momentum-bars">
        <line class="zero" x1={BX(0)} x2={BX(0)} y1={8} y2={236} />
        <For each={ASSETS}>
          {(a, i) => {
            const on = () => picked().includes(a);
            return (
              <g>
                <text class="tk" x={112} y={24 + i() * 28} text-anchor="end">{a.t}</text>
                <rect class={`bseg ${on() ? "acc" : "muted"}`} x={Math.min(BX(0), BX(a.r))} y={10 + i() * 28} width={Math.abs(BX(a.r) - BX(0))} height={20} />
                <text class="tk" x={a.r >= 0 ? BX(a.r) + 6 : BX(a.r) - 6} y={24 + i() * 28} text-anchor={a.r >= 0 ? "start" : "end"}>{pctS(a.r, 0)}</text>
              </g>
            );
          }}
        </For>
      </svg>
      <div class="edu-ctl wide">
        <Slider label="Hold the top" value={top()} min={1} max={6} fmt={(v) => `${v} assets`} onInput={setTop} testid="mom-top" />
        <div class="row"><span class="dim">Absolute filter (skip losers)</span><Seg value={abs()} onChange={setAbs} options={[{ id: "off", label: "Off" }, { id: "on", label: "On" }]} testid="mom-abs" /></div>
        <p class="small">Holding: <b>{picked().map((a) => a.t).join(", ") || "cash"}</b> (equal weight). Bars show each asset's trailing 12-month return, skipping the latest month in practice (the "12-1" convention) because the newest month tends to reverse.</p>
        <p class="dim small">Relative momentum ranks assets and buys the best; absolute (time-series) momentum only holds what is itself rising. Combine them for "dual momentum". Momentum crashes when leadership flips abruptly. Made-up returns.</p>
      </div>
    </div>
  );
}

function MeanRev() {
  const [k, setK] = createSignal(1.5);
  const [regime, setRegime] = createSignal<"range" | "trend">("range");
  const N = 260, W = 30;
  const px = createMemo(() => {
    const { n } = rng(regime() === "range" ? 31 : 32);
    const out = [100];
    for (let i = 1; i < N; i++) out.push(regime() === "range" ? out[i - 1] + 0.12 * (100 - out[i - 1]) + 1.2 * n() : out[i - 1] + 0.35 + 1.2 * n());
    return out;
  });
  const ma = createMemo(() => sma(px(), W));
  const sd = createMemo(() => px().map((_, i) => (i + 1 < W ? NaN : stdev(px().slice(i + 1 - W, i + 1)))));
  const trades = createMemo(() => {
    const out: { a: number; b: number; pnl: number }[] = [];
    let a = -1;
    px().forEach((p, i) => {
      if (!Number.isFinite(ma()[i])) return;
      const z = (p - ma()[i]) / sd()[i];
      if (a < 0 && z < -k()) a = i;
      else if (a >= 0 && (z >= 0 || i === N - 1)) { out.push({ a, b: i, pnl: p - px()[a] }); a = -1; }
    });
    return out;
  });
  const idx = () => px().map((_, i) => i);
  const wins = () => trades().filter((t) => t.pnl > 0).length;
  return (
    <div class="edu-demo">
      <Chart x={[0, N]} y={[Math.min(...px()) - 2, Math.max(...px()) + 2]} xticks={[0, 50, 100, 150, 200, 250]} xfmt={(v) => `d${v}`} yfmt={(v) => v.toFixed(0)} testid="meanrev-chart">
        {(c) => (
          <>
            <path class="ln dash c-acc" d={pathD(idx(), ma().map((m, i) => m - k() * sd()[i]), c.X, c.Y)} />
            <path class="ln dash c-acc" d={pathD(idx(), ma().map((m, i) => m + k() * sd()[i]), c.X, c.Y)} />
            <path class="ln c-dim" d={pathD(idx(), ma(), c.X, c.Y)} />
            <path class="ln c-teal" d={pathD(idx(), px(), c.X, c.Y)} />
            <For each={trades()}>{(t) => (<><circle class="dot c-acc" cx={c.X(t.a)} cy={c.Y(px()[t.a])} r={4} /><circle class={`dot ${t.pnl > 0 ? "c-teal" : "c-neg"}`} cx={c.X(t.b)} cy={c.Y(px()[t.b])} r={4} /></>)}</For>
          </>
        )}
      </Chart>
      <Legend items={[{ cls: "ln-teal", label: "price" }, { cls: "ln-dim", label: `${W}-day average` }, { cls: "ln-acc", label: `±${k()}σ entry bands` }]} />
      <div class="edu-ctl wide">
        <div class="row"><span class="dim">Market</span><Seg value={regime()} onChange={setRegime} options={[{ id: "range", label: "Range-bound" }, { id: "trend", label: "Trending" }]} testid="mr-regime" /></div>
        <Slider label="Buy when price is below average by" value={k()} min={0.5} max={3} step={0.25} fmt={(v) => `${v}σ`} onInput={setK} testid="mr-k" />
        <Readout items={[
          { k: "Trades (buy below band, sell at the average)", v: `${trades().length}` },
          { k: "Winners", v: `${wins()} of ${trades().length}` },
          { k: "Average P&L per share per trade", v: trades().length ? money(mean(trades().map((t) => t.pnl))) : "n/a", cls: mean(trades().map((t) => t.pnl)) >= 0 ? "up" : "down" },
        ]} />
        <p class="dim small">Mean reversion bets that stretched prices snap back to average. It pays in range-bound markets and loses in persistent trends, where each "cheap" dip is the start of a bigger fall. Switch to Trending to see it fail. Made-up data.</p>
      </div>
    </div>
  );
}

function RiskParity() {
  const [vols, setVols] = createSignal([16, 6, 15, 22]);
  const names = ["Stocks", "Bonds", "Gold", "Commodities"];
  const setV = (i: number, v: number) => setVols(vols().map((x, j) => (j === i ? v : x)));
  const eqW = () => vols().map(() => 0.25);
  const ivRaw = () => vols().map((v) => 1 / v);
  const ivW = () => ivRaw().map((x) => x / ivRaw().reduce((a, b) => a + b, 0));
  // Contribution to portfolio variance, assuming zero correlation between assets.
  const risk = (w: number[]) => {
    const c = w.map((x, i) => (x * vols()[i]) ** 2);
    const t = c.reduce((a, b) => a + b, 0);
    return c.map((x) => x / t);
  };
  const rows = () => [
    { l: "Equal capital: capital", w: eqW() },
    { l: "Equal capital: risk", w: risk(eqW()) },
    { l: "Risk parity: capital", w: ivW() },
    { l: "Risk parity: risk", w: risk(ivW()) },
  ];
  const BW = 400;
  return (
    <div class="edu-demo">
      <svg class="edu-svg" viewBox="0 0 640 200" role="img" data-testid="parity-bars">
        <For each={rows()}>
          {(r, ri) => {
            let x = 0;
            return (
              <g transform={`translate(190 ${12 + ri() * 46})`}>
                <text class="tk" x={-8} y={19} text-anchor="end">{r.l}</text>
                <For each={r.w}>
                  {(w, i) => {
                    const x0 = x;
                    x += w * BW;
                    return (
                      <g>
                        <rect class={`bseg c${i() + 1}`} x={x0} y={0} width={Math.max(0, w * BW - 1)} height={30} />
                        <Show when={w * BW > 30}><text class="tk on-bar" x={x0 + 4} y={19}>{pctS(w, 0)}</text></Show>
                      </g>
                    );
                  }}
                </For>
              </g>
            );
          }}
        </For>
      </svg>
      <Legend items={names.map((n, i) => ({ cls: `bseg c${i + 1}`, label: n }))} />
      <div class="edu-ctl wide">
        <For each={names}>{(n, i) => <Slider label={`${n} volatility`} value={vols()[i()]} min={3} max={40} fmt={(v) => `${v}%`} onInput={(v) => setV(i(), v)} testid={`parity-${i()}`} />}</For>
        <p class="dim small">With equal capital the volatile asset dominates the risk. Risk parity sizes each position by 1 ÷ volatility so each contributes about equally. This simple form assumes zero correlation between assets; full risk parity uses the covariance matrix, and usually needs leverage to reach a decent return. Volatilities are illustrative.</p>
      </div>
    </div>
  );
}

function VolTarget() {
  const [target, setTarget] = createSignal(12);
  const [cap, setCap] = createSignal(2);
  const N = 500;
  const raw = createMemo(() => returns(3, N, (i) => (i >= 180 && i < 280 ? 0.38 : 0.12), 0.07));
  const rv = createMemo(() => rollingVol(raw(), 20));
  const expo = createMemo(() => raw().map((_, i) => (i >= 20 && Number.isFinite(rv()[i - 1]) ? Math.min(cap(), target() / 100 / rv()[i - 1]) : 1)));
  const scaled = createMemo(() => raw().map((r, i) => r * expo()[i]));
  const rvS = createMemo(() => rollingVol(scaled(), 20));
  const idx = () => raw().map((_, i) => i);
  const rvTop = () => Math.max(...rv().filter(Number.isFinite), ...rvS().filter(Number.isFinite)) * 105;
  return (
    <div class="edu-demo">
      <div class="edu-two">
        <div>
          <h4>Exposure the rule chooses</h4>
          <Chart x={[0, N]} y={[0, cap() * 1.1]} xticks={[0, 100, 200, 300, 400, 500]} xfmt={(v) => `d${v}`} yfmt={(v) => `${v.toFixed(1)}×`} testid="vt-exposure">
            {(c) => <path class="ln c-acc" d={pathD(idx(), expo(), c.X, c.Y)} />}
          </Chart>
        </div>
        <div>
          <h4>Rolling 20-day volatility</h4>
          <Chart x={[0, N]} y={[0, rvTop()]} xticks={[0, 100, 200, 300, 400, 500]} xfmt={(v) => `d${v}`} yfmt={(v) => `${v.toFixed(0)}%`} testid="vt-vol">
            {(c) => (
              <>
                <path class="ln c-dim dash" d={pathD(idx(), rv().map((v) => v * 100), c.X, c.Y)} />
                <path class="ln c-acc" d={pathD(idx(), rvS().map((v) => v * 100), c.X, c.Y)} />
                <line class="ln dash c-teal thin" x1={c.X(0)} x2={c.X(N)} y1={c.Y(target())} y2={c.Y(target())} />
              </>
            )}
          </Chart>
          <Legend items={[{ cls: "ln-dim", label: "unscaled" }, { cls: "ln-acc", label: "vol-targeted" }, { cls: "ln-teal", label: "target" }]} />
        </div>
      </div>
      <div class="edu-ctl wide">
        <Slider label="Target volatility" value={target()} min={5} max={25} fmt={(v) => `${v}%`} onInput={setTarget} testid="vt-target" />
        <Slider label="Max leverage" value={cap()} min={1} max={3} step={0.5} fmt={(v) => `${v}×`} onInput={setCap} testid="vt-cap" />
        <Readout items={[
          { k: "Realized vol, unscaled → targeted", v: `${(annVol(raw()) * 100).toFixed(1)}% → ${(annVol(scaled()) * 100).toFixed(1)}%` },
          { k: "Worst drawdown, unscaled → targeted", v: `−${(drawdown(cumulative(raw())).max * 100).toFixed(0)}% → −${(drawdown(cumulative(scaled())).max * 100).toFixed(0)}%` },
        ]} />
        <p class="dim small">Exposure = target volatility ÷ recent realized volatility (yesterday's reading), capped. It shrinks the position when markets turn wild and grows it when calm. The cap in Beefmaster stays at 1× or less: no margin. Made-up data with one stress period.</p>
      </div>
    </div>
  );
}

export function Portfolio() {
  const [t, setT] = createSignal<"trend" | "mom" | "mr" | "rp" | "vt">("trend");
  return (
    <div class="edu-demo">
      <Seg value={t()} onChange={setT} testid="pf-tab" options={[{ id: "trend", label: "Trend following" }, { id: "mom", label: "Momentum" }, { id: "mr", label: "Mean reversion" }, { id: "rp", label: "Risk parity" }, { id: "vt", label: "Vol targeting" }]} />
      <Switch>
        <Match when={t() === "trend"}><Trend /></Match>
        <Match when={t() === "mom"}><Momentum /></Match>
        <Match when={t() === "mr"}><MeanRev /></Match>
        <Match when={t() === "rp"}><RiskParity /></Match>
        <Match when={t() === "vt"}><VolTarget /></Match>
      </Switch>
    </div>
  );
}
