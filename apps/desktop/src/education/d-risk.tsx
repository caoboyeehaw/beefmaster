// Diagrams: position sizing and drawdown; defined vs undefined risk and margin.
import { Show, createMemo, createSignal } from "solid-js";
import { Chart, Legend, Readout, Slider, money, pathD, pctS } from "./charts";
import { cumulative, drawdown, recovery, returns } from "./sim";

const EQUITY = 100_000;
const MAX_POSITION_PCT = 0.05; // bm-risk RiskLimits::default().max_position_pct

export function Sizing() {
  const [px, setPx] = createSignal(50);
  const [stop, setStop] = createSignal(5);
  const [risk, setRisk] = createSignal(1);
  const bySize = () => Math.floor((EQUITY * (risk() / 100)) / (px() * (stop() / 100)));
  const byCap = () => Math.floor((EQUITY * MAX_POSITION_PCT) / px());
  const shares = () => Math.min(bySize(), byCap());
  const value = () => shares() * px();
  const atRisk = () => value() * (stop() / 100);
  const BW = 440;
  const bar = (v: number) => Math.min(1, v / EQUITY) * BW;
  return (
    <div class="edu-demo">
      <svg class="edu-svg" viewBox="0 0 640 150" role="img" data-testid="sizing-bars">
        <g transform="translate(150 12)">
          <text class="tk" x={-8} y={16} text-anchor="end">Account</text>
          <rect class="bseg muted" x={0} y={0} width={BW} height={22} /><text class="tk" x={6} y={15}>{money(EQUITY, 0)}</text>
          <text class="tk" x={-8} y={50} text-anchor="end">5% position cap</text>
          <rect class="bseg tl" x={0} y={34} width={bar(EQUITY * MAX_POSITION_PCT)} height={22} /><text class="tk" x={bar(EQUITY * MAX_POSITION_PCT) + 6} y={49}>{money(EQUITY * MAX_POSITION_PCT, 0)}</text>
          <text class="tk" x={-8} y={84} text-anchor="end">Your position</text>
          <rect class="bseg acc" x={0} y={68} width={bar(value())} height={22} /><text class="tk" x={bar(value()) + 6} y={83}>{money(value(), 0)} · {shares()} sh</text>
          <text class="tk" x={-8} y={118} text-anchor="end">Lost if stopped</text>
          <rect class="bseg neg" x={0} y={102} width={Math.max(1, bar(atRisk()))} height={22} /><text class="tk" x={Math.max(1, bar(atRisk())) + 6} y={117}>{money(atRisk(), 0)} ({pctS(atRisk() / EQUITY, 2)} of account)</text>
        </g>
      </svg>
      <div class="edu-ctl wide">
        <Slider label="Share price" value={px()} min={10} max={500} step={5} fmt={(v) => `$${v}`} onInput={setPx} testid="size-px" />
        <Slider label="Stop distance below entry" value={stop()} min={1} max={25} fmt={(v) => `${v}%`} onInput={setStop} testid="size-stop" />
        <Slider label="Risk per trade (of account)" value={risk()} min={0.25} max={3} step={0.25} fmt={(v) => `${v}%`} onInput={setRisk} testid="size-risk" />
        <Readout items={[
          { k: "Shares by risk rule", v: `${bySize()}` },
          { k: "Shares allowed by 5% cap", v: `${byCap()}` },
          { k: "Shares to buy", v: `${shares()} (${bySize() > byCap() ? "cap binds" : "risk rule binds"})` },
        ]} />
        <p class="dim small">Position size = (account × risk %) ÷ (price × stop distance). Fixing the loss you accept <i>before</i> entering is what keeps one bad trade small. Beefmaster adds hard caps in code (bm-risk): 5% of equity per position, 10 open positions, 10% per order, 2% daily loss.</p>
      </div>
    </div>
  );
}

export function Drawdown() {
  const [dd, setDd] = createSignal(20);
  const eq = createMemo(() => cumulative(returns(21, 504, (i) => (i > 200 && i < 260 ? 0.34 : 0.15), 0.1)));
  const d = createMemo(() => drawdown(eq()));
  const idx = () => eq().map((_, i) => i);
  const curve = Array.from({ length: 91 }, (_, i) => i);
  return (
    <div class="edu-demo">
      <div class="edu-two">
        <div>
          <h4>Equity curve and its drawdown</h4>
          <Chart x={[0, 504]} y={[Math.min(...eq()) * 0.95, Math.max(...eq()) * 1.05]} xticks={[0, 126, 252, 378, 504]} xfmt={(v) => `day ${v}`} yfmt={(v) => v.toFixed(2)} testid="dd-equity" h={170}>
            {(c) => <path class="ln c-acc" d={pathD(idx(), eq(), c.X, c.Y)} />}
          </Chart>
          <Chart x={[0, 504]} y={[Math.min(-0.05, ...d().under) * 1.1, 0]} xticks={[0, 126, 252, 378, 504]} xfmt={(v) => `day ${v}`} yfmt={(v) => `${(v * 100).toFixed(0)}%`} ylabel="drawdown from peak" testid="dd-under" h={150}>
            {(c) => <path class="fill neg" d={`${pathD(idx(), d().under, c.X, c.Y)}L${c.X(504)},${c.Y(0)}L${c.X(0)},${c.Y(0)}Z`} />}
          </Chart>
          <p class="small">Max drawdown in this made-up run: <b class="down">−{(d().max * 100).toFixed(1)}%</b></p>
        </div>
        <div>
          <h4>The gain needed to get back to even</h4>
          <Chart x={[0, 90]} y={[0, 900]} xticks={[0, 10, 20, 30, 40, 50, 60, 70, 80, 90]} xfmt={(v) => `${v}%`} yticks={[0, 100, 300, 500, 700, 900]} yfmt={(v) => `+${v}%`} xlabel="loss from peak →" testid="dd-recovery">
            {(c) => (
              <>
                <path class="ln c-acc" d={pathD(curve, curve.map((x) => recovery(x / 100) * 100), c.X, c.Y)} />
                <line class="ln dash c-dim" x1={c.X(dd())} x2={c.X(dd())} y1={c.Y(0)} y2={c.Y(recovery(dd() / 100) * 100)} />
                <circle class="dot c-acc" cx={c.X(dd())} cy={c.Y(recovery(dd() / 100) * 100)} r={4} />
              </>
            )}
          </Chart>
          <Slider label="Loss from peak" value={dd()} min={1} max={90} fmt={(v) => `${v}%`} onInput={setDd} testid="dd-slider" />
          <Readout items={[{ k: `After −${dd()}%`, v: `needs +${(recovery(dd() / 100) * 100).toFixed(1)}% to recover`, cls: "down" }]} />
          <p class="dim small">Losses compound against you: required gain = 1 ÷ (1 − loss) − 1. A 50% loss needs +100%. That asymmetry is why risk limits focus on drawdown, not just returns.</p>
        </div>
      </div>
    </div>
  );
}

// ---------- Defined vs undefined risk, margin and leverage ----------

const PX = Array.from({ length: 81 }, (_, i) => 70 + i); // 70..150

export function DefinedRisk() {
  const longCall = PX.map((s) => Math.max(s - 100, 0) - 3);
  const bull = PX.map((s) => Math.max(s - 100, 0) - Math.max(s - 110, 0) - 4);
  const nakedShort = PX.map((s) => 3 - Math.max(s - 100, 0));
  return (
    <div class="edu-demo">
      <Chart x={[70, 150]} y={[-50, 15]} yticks={[-50, -40, -30, -20, -10, 0, 10]} xfmt={(v) => v.toFixed(0)} yfmt={(v) => `${v < 0 ? "-" : ""}$${Math.abs(v)}`} xlabel="stock price at expiry →" ylabel="P&L per share" testid="defined-chart">
        {(c) => (
          <>
            <path class="ln c-teal" d={pathD(PX, longCall, c.X, c.Y)} />
            <path class="ln c-dim" d={pathD(PX, bull, c.X, c.Y)} />
            <path class="ln c-acc strong" d={pathD(PX, nakedShort, c.X, c.Y)} />
            <text class="al on-acc" x={c.X(112)} y={c.Y(-40)}>no floor: it keeps falling (chart cut off)</text>
          </>
        )}
      </Chart>
      <Legend items={[{ cls: "ln-teal", label: "long 100 call, paid $3: loss ≤ $3" }, { cls: "ln-dim", label: "100/110 call spread, paid $4: loss ≤ $4, gain ≤ $6" }, { cls: "ln-acc", label: "short naked 100 call, got $3: loss unbounded" }]} />
      <p class="dim small">Premiums are illustrative. A short call has a fixed best case (the credit) and no worst case: if the stock doubles, you owe the difference. Beefmaster rejects it unless the short leg is covered by shares or a long option.</p>
    </div>
  );
}

export function Margin() {
  const [lev, setLev] = createSignal(2);
  const moves = Array.from({ length: 81 }, (_, i) => -40 + i);
  const wipe = () => -100 / lev();
  const call = () => (lev() > 1 ? ((lev() - 1) / (0.75 * lev()) - 1) * 100 : NaN);
  const y = (l: number) => moves.map((m) => Math.max(l * m, -150));
  return (
    <div class="edu-demo">
      <Chart x={[-40, 40]} y={[-150, 150]} xticks={[-40, -20, 0, 20, 40]} yticks={[-150, -100, -50, 0, 50, 100, 150]} xfmt={(v) => `${v}%`} yfmt={(v) => `${v}%`} xlabel="stock move →" ylabel="change in your equity" testid="margin-chart">
        {(c) => (
          <>
            <path class="ln c-dim dash" d={pathD(moves, y(1), c.X, c.Y)} />
            <path class="ln c-acc strong" d={pathD(moves, y(lev()), c.X, c.Y)} />
            <Show when={wipe() >= -40}><line class="ln dash c-acc" x1={c.X(wipe())} x2={c.X(wipe())} y1={c.Y(-100)} y2={c.Y(0)} /><text class="al" x={c.X(wipe()) + 4} y={c.Y(-100) - 4}>wiped out</text></Show>
            <Show when={Number.isFinite(call()) && call() >= -40}><line class="ln dash c-teal" x1={c.X(call())} x2={c.X(call())} y1={c.Y(-150)} y2={c.Y(0)} /><text class="al on-teal" x={c.X(call()) + 4} y={c.Y(-135)}>margin call</text></Show>
          </>
        )}
      </Chart>
      <Legend items={[{ cls: "ln-dim", label: "no leverage (1×)" }, { cls: "ln-acc", label: `${lev()}× leverage (borrowed money)` }]} />
      <div class="edu-ctl wide">
        <Slider label="Leverage" value={lev()} min={1} max={5} step={0.5} fmt={(v) => `${v}×`} onInput={setLev} testid="margin-lev" />
        <Readout items={[
          { k: "Your equity is wiped out at", v: `${wipe().toFixed(0)}% stock move`, cls: "down" },
          { k: "Margin call (25% maintenance) near", v: Number.isFinite(call()) ? `${call().toFixed(1)}% stock move` : "never: nothing borrowed" },
          { k: "Below that line", v: "you owe the broker" },
        ]} />
        <p class="dim small">Leverage multiplies gains and losses by the same factor, and a margin call forces you to sell near the low. Beefmaster has no margin: orders need enough cash, no short stock, no naked short options.</p>
      </div>
    </div>
  );
}
