// Options of one ALLOCATE node (allocating blends). How the node's total (the sum of its
// shares; the rest is cash) is split among its strategies: the fixed shares, equal, inverse
// volatility, a momentum tilt, read from each strategy's own trailing equity, or equal per
// strategy family (bm-blend `family`), optionally tilted inside each family; how often that
// split is recomputed and traded back to target; and a drawdown guard that holds cash or another
// ALLOCATE once the blend falls too far below its peak; and concentration caps (most of the
// blend's money in one underlying symbol and in one sector, trimmed after the weighting, the
// excess moved pro rata to strategies with room, else cash); a no-trade band that skips a
// scheduled rebalance while every share is close to target; and a switch confirmation that
// holds the node until the tree has picked another split several closes in a row; and (round 22)
// a strategy that holds the money of strategies that hold nothing, instead of cash; and (round 23)
// a split set by the strategies' own positions: a concentrated pool (the money of strategies that
// hold nothing shared among those that hold a position, each capped) or breadth timing (the
// node held in full, at half or not at all by the share of signal strategies holding a
// position); and a Kelly cap (bm-blend `Lever::kelly`) that holds the blend and each strategy to a
// fraction of shrunk Sharpe over volatility. The backtest,
// the live check and the pool's rebalance all apply them the same way (bm-blend `alloc::simulate`).
import { For, Show } from "solid-js";
import type { Cadence } from "../../lib/bindings/Cadence";
import type { Caps } from "../../lib/bindings/Caps";
import type { Guard } from "../../lib/bindings/Guard";
import type { Lever } from "../../lib/bindings/Lever";
import type { Members } from "../../lib/bindings/Members";
import type { Node } from "../../lib/bindings/Node";
import type { SleeveSpec } from "../../lib/bindings/SleeveSpec";
import type { WeightMode } from "../../lib/bindings/WeightMode";
import type { Weighting } from "../../lib/bindings/Weighting";
import "./allocate-options.css";

type AllocNode = Extract<Node, { kind: "allocate" }>;

const MODES: [WeightMode, string, string][] = [
  ["fixed", "Fixed shares", "Each strategy keeps the share written on its row"],
  ["equal", "Equal", "The node's total split evenly across its strategies"],
  ["inverse_vol", "Inverse volatility", "More to the calmer strategies: shares in proportion to 1 / volatility of each strategy's own equity over the lookback"],
  ["momentum", "Momentum tilt", "Each share times (1 + tilt x the strategy's return over the lookback), floored at 0; all cash if every strategy is floored"],
  ["family", "Equal per family", "Each strategy family (trend, momentum, mean reversion, seasonal, risk-managed, allocation, calls) gets the same money, split evenly inside it (tilt 0) or tilted to the trailing return (tilt above 0)"],
  ["cluster", "Correlation clusters", "Strategies whose returns moved together over the lookback (average correlation 0.7 or more) form one cluster. Each cluster gets the same risk, and inverse volatility splits it inside, so ten near-copies of one rule count as one bet"],
];
const CADENCES: [Cadence, string][] = [
  ["never", "only when the tree switches"],
  ["weekly", "weekly"],
  ["monthly", "monthly"],
  ["quarterly", "quarterly"],
];
const FIXED: Weighting = { mode: "fixed", lookback: 63, rebalance: "never", tilt: 2 };
const GUARD: Guard = { max_drawdown: 0.15, recover: 0.05, cooldown_days: 20, fallback: "" };
const NO_CAPS: Caps = { max_per_symbol: 0, max_per_sector: 0 };
/** The leverage overlay off (1x, no volatility target, no brake): bm-blend `Lever::default`. */
const LEVER_OFF: Lever = { target_vol: 0, max: 1, lookback: 63, brake_dd: 0, brake_to: 1, cooldown_days: 63, borrow_spread: 0.01, band: 0.1 };
/** Half Kelly: bm-blend `DEFAULT_KELLY`. */
const KELLY = 0.5;
/** A lever that only carries a Kelly cap (everything else at its default). */
const onlyKelly = (l: Lever) => (Object.keys(LEVER_OFF) as (keyof Lever)[]).every((k) => k === "kelly" || l[k] === LEVER_OFF[k]);
/** The round-22 template's idle-money rule: SPY while above its 10-month average, checked monthly. */
const IDLE_TREND: SleeveSpec = { strategy: "faber_gtaa", symbols: ["SPY"], params: { lookback_months: 10 }, weight: 0 };

/** Round 23's concentrated pool: each strategy at most twice its own share. */
const CONCENTRATE: Members = { kind: "concentrate", cap: 2 };
type Breadth = Extract<Members, { kind: "breadth" }>;

/** Ids (and notes) of every ALLOCATE in the tree, depth first. */
function allocs(nodes: Node[], out: { id: string; note: string }[] = []): { id: string; note: string }[] {
  for (const n of nodes) {
    if (n.kind === "allocate") out.push({ id: n.id, note: n.note });
    else if (n.kind === "if") { allocs(n.then, out); allocs(n.otherwise, out); }
    else if (n.kind === "prompt") allocs(n.children, out);
  }
  return out;
}

const int = (v: string, lo: number, hi: number) => { const x = Math.round(Number(v)); return Number.isFinite(x) && x >= lo && x <= hi ? x : null; };

export function AllocateOptions(p: { node: AllocNode; nodes: Node[]; tid: string; edit: (f: (n: AllocNode) => void) => void }) {
  const w = () => p.node.weighting ?? FIXED;
  const g = () => p.node.guard ?? null;
  const others = () => allocs(p.nodes).filter((a) => a.id !== p.node.id);
  /** Fixed shares moved only on switches is the same as no weighting: store none. */
  const setW = (patch: Partial<Weighting>) => p.edit((n) => {
    const next = { ...FIXED, ...(n.weighting ?? {}), ...patch };
    n.weighting = next.mode === "fixed" && next.rebalance === "never" ? null : next;
  });
  const setG = (patch: Partial<Guard>) => p.edit((n) => { n.guard = { ...GUARD, ...(n.guard ?? {}), ...patch }; });
  const c = () => p.node.caps ?? NO_CAPS;
  /** Both caps at 0 is no caps: store none, so the blend stays as it was. */
  const setC = (patch: Partial<Caps>) => p.edit((n) => {
    const next = { ...NO_CAPS, ...(n.caps ?? {}), ...patch };
    n.caps = next.max_per_symbol > 0 || next.max_per_sector > 0 ? next : null;
  });
  const pct = (v: string) => { const x = int(v, 0, 100); return x === null ? null : x / 100; };
  const reads = () => w().mode === "inverse_vol" || w().mode === "momentum" || w().mode === "cluster" || (w().mode === "family" && w().tilt > 0);
  const kelly = () => p.node.lever?.kelly ?? null;
  /** Turn the Kelly cap on or off; a lever left with nothing else on is removed. */
  const setKelly = (k: number | null) => p.edit((n) => {
    const l: Lever = { ...LEVER_OFF, ...(n.lever ?? {}), kelly: k };
    n.lever = k === null && onlyKelly(l) ? null : l;
  });
  /** Family starts plain equal inside each family; momentum needs a tilt to do anything. */
  const setMode = (mode: WeightMode) => setW(mode === "family" ? { mode, tilt: 0 } : mode === "momentum" && w().tilt === 0 ? { mode, tilt: 2 } : { mode });

  return (
    <div class="al-opts" data-testid={`${p.tid}-opts`}>
      <div class="bl-row">
        <span class="al-tag">SPLIT</span>
        <label data-tip={MODES.find((m) => m[0] === w().mode)?.[2] ?? ""}>
          <select value={w().mode} data-testid={`${p.tid}-mode`} onChange={(e) => setMode(e.currentTarget.value as WeightMode)}>
            <For each={MODES}>{([m, label]) => <option value={m} selected={m === w().mode}>{label}</option>}</For>
          </select>
        </label>
        <Show when={reads()}>
          <label data-tip="Trailing trading days of each strategy's own equity the weights read">
            over
            <input type="number" class="bl-num" min={2} max={252} value={w().lookback} data-testid={`${p.tid}-lookback`}
              onChange={(e) => { const v = int(e.currentTarget.value, 2, 252); if (v !== null) setW({ lookback: v }); }} />
            days
          </label>
        </Show>
        <Show when={w().mode === "momentum" || w().mode === "family"}>
          <label data-tip={w().mode === "family" ? "Inside each family, how hard to lean on the trailing return: 0 splits the family's money evenly" : "How hard to lean on the trailing return: 0 keeps the fixed shares, 2 doubles a 10% return's pull"}>
            tilt
            <input type="number" class="bl-num" min={0} max={10} step={0.5} value={w().tilt} data-testid={`${p.tid}-tilt`}
              onChange={(e) => { const v = Number(e.currentTarget.value); if (Number.isFinite(v) && v >= 0 && v <= 10) setW({ tilt: v }); }} />
          </label>
        </Show>
        <label data-tip="When the split is recomputed and traded back to target, besides when the tree switches to this node; every dollar moved pays the backtest's costs">
          rebalance
          <select value={w().rebalance} data-testid={`${p.tid}-cadence`} onChange={(e) => setW({ rebalance: e.currentTarget.value as Cadence })}>
            <For each={CADENCES}>{([c, label]) => <option value={c} selected={c === w().rebalance}>{label}</option>}</For>
          </select>
        </label>
        <Show when={w().rebalance !== "never"}>
          <label data-tip="No-trade band: skip a scheduled rebalance while every strategy's share is within this many points of its target (0 = always trade back). Switches always trade">
            when off by
            <input type="number" class="bl-num" min={0} max={50} value={Math.round((w().band ?? 0) * 100)} data-testid={`${p.tid}-band`}
              onChange={(e) => { const v = int(e.currentTarget.value, 0, 50); if (v !== null) setW({ band: v > 0 ? v / 100 : null }); }} />
            pts
          </label>
        </Show>
      </div>
      <div class="bl-row">
        <span class="al-tag" classList={{ "al-off": (p.node.confirm_days ?? 0) <= 1 }}>CONFIRM</span>
        <label data-tip="Hold this node until the tree has picked a different split this many closes in a row (0 or 1 = switch at the first close). Fewer whipsaw switches, but slower to leave">
          leave after
          <input type="number" class="bl-num" min={0} max={252} value={p.node.confirm_days ?? 0} data-testid={`${p.tid}-confirm`}
            onChange={(e) => { const v = int(e.currentTarget.value, 0, 252); if (v !== null) p.edit((n) => { n.confirm_days = v > 1 ? v : null; }); }} />
          closes in a row
        </label>
      </div>
      <div class="bl-row">
        <span class="al-tag" classList={{ "al-off": !g() }}>GUARD</span>
        <label data-tip="Hold cash or another ALLOCATE after the blend falls this far below its peak while this node is held">
          <input type="checkbox" checked={!!g()} data-testid={`${p.tid}-guard`}
            onChange={(e) => { const on = e.currentTarget.checked; p.edit((n) => { n.guard = on ? { ...GUARD } : null; }); }} />
          drawdown guard
        </label>
        <Show when={g()}>
          {(gd) => (
            <>
              <label>
                at
                <input type="number" class="bl-num" min={1} max={95} value={Math.round(gd().max_drawdown * 100)} data-testid={`${p.tid}-guard-dd`}
                  onChange={(e) => { const v = int(e.currentTarget.value, 1, 95); if (v !== null) setG({ max_drawdown: v / 100 }); }} />
                % below the peak, hold
              </label>
              <select value={gd().fallback} data-testid={`${p.tid}-guard-to`} onChange={(e) => setG({ fallback: e.currentTarget.value })}>
                <option value="" selected={gd().fallback === ""}>cash</option>
                <For each={others()}>{(a) => <option value={a.id} selected={a.id === gd().fallback}>ALLOCATE {a.note ? `"${a.note}"` : a.id}</option>}</For>
              </select>
              <label data-tip="Back in once this node's strategies, followed on paper, are up this much from their low (0 = no recovery rule)">
                until up
                <input type="number" class="bl-num" min={0} max={500} value={Math.round(gd().recover * 100)} data-testid={`${p.tid}-guard-up`}
                  onChange={(e) => { const v = int(e.currentTarget.value, 0, 500); if (v !== null) setG({ recover: v / 100 }); }} />
                %
              </label>
              <label data-tip="Or back in after this many trading days (0 = no cooldown); at least one way back is needed">
                or
                <input type="number" class="bl-num" min={0} max={2520} value={gd().cooldown_days} data-testid={`${p.tid}-guard-days`}
                  onChange={(e) => { const v = int(e.currentTarget.value, 0, 2520); if (v !== null) setG({ cooldown_days: v }); }} />
                days
              </label>
            </>
          )}
        </Show>
      </div>
      <div class="bl-row">
        <span class="al-tag" classList={{ "al-off": !p.node.idle }}>IDLE</span>
        <Show when={p.node.idle} fallback={
          <Show when={others().length === 0 && !p.node.members} fallback={<span class="dim small">{p.node.members ? "not with a split set by the strategies' positions" : "only on a blend's single ALLOCATE"}</span>}>
            <span class="dim small">money a strategy leaves idle sits in cash</span>
            <button class="btn" data-testid={`${p.tid}-idle-on`} data-tip="Hold the money of strategies that hold nothing in a slow SPY trend rule (SPY while above its 10-month average, checked monthly) instead of cash; each move in or out pays the backtest's costs"
              onClick={() => p.edit((n) => { n.idle = { ...IDLE_TREND, symbols: [...IDLE_TREND.symbols], params: { ...IDLE_TREND.params } }; })}>Park in SPY trend</button>
          </Show>
        }>
          {(x) => (
            <>
              <span class="small" data-testid={`${p.tid}-idle`}>money a strategy leaves idle waits in {x().strategy}{x().symbols.length ? ` on ${x().symbols.join(", ")}` : ""}</span>
              <button class="btn" data-testid={`${p.tid}-idle-off`} onClick={() => p.edit((n) => { n.idle = null; })}>Cash instead</button>
            </>
          )}
        </Show>
      </div>
      <div class="bl-row">
        <span class="al-tag" classList={{ "al-off": !p.node.members }}>POSITIONS</span>
        <Show when={p.node.members} fallback={
          <Show when={others().length === 0 && !p.node.idle && !p.node.lever} fallback={<span class="dim small">only on a blend's single ALLOCATE, without idle money, leverage or a Kelly cap</span>}>
            <span class="dim small">the split does not follow the strategies' positions</span>
            <button class="btn" data-testid={`${p.tid}-conc-on`} data-tip="Concentrated pool: at each close the shares of strategies that hold nothing go pro rata to those that hold a position, each at most 2x its own share; cash while none is in. At most 100% invested, no margin; every dollar moved pays the backtest's costs"
              onClick={() => p.edit((n) => { n.members = { ...CONCENTRATE }; })}>Concentrate</button>
          </Show>
        }>
          {(m) => (
            <Show when={m().kind === "breadth" ? (m() as Breadth) : null} fallback={
              <>
                <label data-tip="The shares of strategies holding nothing go pro rata to those holding a position (read after each close's orders, filled at the next open), each at most this many times its own share; the rest is cash">
                  idle money to the strategies holding a position, each at most
                  <input type="number" class="bl-num" min={1} max={10} step={0.5} value={m().kind === "concentrate" ? (m() as { cap: number }).cap : 2} data-testid={`${p.tid}-conc-cap`}
                    onChange={(e) => { const v = Number(e.currentTarget.value); if (Number.isFinite(v) && v >= 1 && v <= 10) p.edit((n) => { n.members = { kind: "concentrate", cap: v }; }); }} />
                  x its share
                </label>
                <button class="btn" data-testid={`${p.tid}-members-off`} onClick={() => p.edit((n) => { n.members = null; })}>Off</button>
              </>
            }>
              {(b) => {
                const setB = (patch: Partial<Breadth>) => p.edit((n) => { if (n.members?.kind === "breadth") n.members = { ...n.members, ...patch }; });
                return (
                  <>
                    <span class="small" data-testid={`${p.tid}-breadth`}>held by the share of {b().signals.length} signal strategies holding a position:</span>
                    <label data-tip="Held in full while at least this share of the signal strategies hold a position">
                      all from
                      <input type="number" class="bl-num" min={1} max={100} value={Math.round(b().full_at * 100)} data-testid={`${p.tid}-breadth-full`}
                        onChange={(e) => { const v = int(e.currentTarget.value, 1, 100); if (v !== null && v / 100 >= b().half_at) setB({ full_at: v / 100 }); }} />
                      %
                    </label>
                    <label data-tip="Held at half while at least this share hold a position; below it, cash">
                      half from
                      <input type="number" class="bl-num" min={1} max={100} value={Math.round(b().half_at * 100)} data-testid={`${p.tid}-breadth-half`}
                        onChange={(e) => { const v = int(e.currentTarget.value, 1, 100); if (v !== null && v / 100 <= b().full_at && v / 100 > b().band) setB({ half_at: v / 100 }); }} />
                      %
                    </label>
                    <label data-tip="A level is left only once breadth is this many points under its threshold (fewer whipsaws); raised at the first close breadth reaches a higher one">
                      leave
                      <input type="number" class="bl-num" min={0} max={50} value={Math.round(b().band * 100)} data-testid={`${p.tid}-breadth-band`}
                        onChange={(e) => { const v = int(e.currentTarget.value, 0, 50); if (v !== null && v / 100 < b().half_at) setB({ band: v / 100 }); }} />
                      pts under
                    </label>
                    <button class="btn" data-testid={`${p.tid}-members-off`} onClick={() => p.edit((n) => { n.members = null; })}>Off</button>
                  </>
                );
              }}
            </Show>
          )}
        </Show>
      </div>
      <div class="bl-row">
        <span class="al-tag" classList={{ "al-off": kelly() === null }}>KELLY</span>
        <Show when={!p.node.members} fallback={<span class="dim small">not with a split set by the strategies' positions</span>}>
          <label data-tip="Never hold more than a fraction of the Kelly bet: Sharpe over the past year (shrunk toward 0) divided by recent volatility, for the blend and for each strategy. A strategy on a very volatile name, or with a weak edge, stays small; the rest waits in cash. Checked weekly">
            <input type="checkbox" checked={kelly() !== null} data-testid={`${p.tid}-kelly`}
              onChange={(e) => setKelly(e.currentTarget.checked ? KELLY : null)} />
            Kelly cap
          </label>
          <Show when={kelly() !== null}>
            <label data-tip="Share of the full Kelly bet allowed: 50% (half Kelly) keeps about three quarters of the growth with far smaller drawdowns; less is safer">
              at
              <input type="number" class="bl-num" min={5} max={100} value={Math.round((kelly() ?? KELLY) * 100)} data-testid={`${p.tid}-kelly-frac`}
                onChange={(e) => { const v = int(e.currentTarget.value, 5, 100); if (v !== null) setKelly(v / 100); }} />
              % of Kelly
            </label>
          </Show>
        </Show>
      </div>
      <div class="bl-row">
        <span class="al-tag" classList={{ "al-off": !p.node.caps }}>CAPS</span>
        <label data-tip="Most of the blend's money in strategies trading one underlying (leveraged index ETFs count as their index: TQQQ is QQQ; a strategy on several symbols counts an equal part on each). 0 = no cap">
          per symbol
          <input type="number" class="bl-num" min={0} max={100} value={Math.round(c().max_per_symbol * 100)} data-testid={`${p.tid}-cap-symbol`}
            onChange={(e) => { const v = pct(e.currentTarget.value); if (v !== null) setC({ max_per_symbol: v }); }} />
          %
        </label>
        <label data-tip="Most of the blend's money in one sector: semis, tech, broad index, bonds, commodities (unknown symbols count as broad index; unlisted names have no sector cap). 0 = no cap">
          per sector
          <input type="number" class="bl-num" min={0} max={100} value={Math.round(c().max_per_sector * 100)} data-testid={`${p.tid}-cap-sector`}
            onChange={(e) => { const v = pct(e.currentTarget.value); if (v !== null) setC({ max_per_sector: v }); }} />
          %
        </label>
      </div>
    </div>
  );
}
