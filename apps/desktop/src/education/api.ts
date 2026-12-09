// Option pricing for the Education tab. Every number comes from `bm-options` through the
// `option_surface` dispatch command (European BSM, per share); nothing is priced in TypeScript.
import { call } from "../lib/backend";

export type Metric = "value" | "pnl" | "delta" | "gamma" | "theta" | "vega" | "rho";
/** `right: null` is the underlying (qty shares). qty is signed units per share of the strategy. */
export interface SurfaceLeg { right: "call" | "put" | null; strike?: number; qty: number }
export interface SurfaceRequest {
  legs: SurfaceLeg[];
  spot: number;
  vol: number;
  rate?: number;
  div?: number;
  metric: Metric;
  spot_span?: number;
  days_max: number;
  days_min?: number;
  nx?: number;
  nt?: number;
}
export interface Surface {
  metric: Metric;
  spots: number[];
  days: number[];
  /** z[t][x]: value at days[t] days left and spots[x]. */
  z: number[][];
  min: number;
  max: number;
  /** Net cost to open at `spot` with `days_max` days left (negative = credit). */
  entry: number;
}

export const fetchSurface = (req: SurfaceRequest) => call<Surface>("option_surface", req as unknown as Record<string, unknown>);

export const UNITS: Record<Metric, string> = {
  value: "$ per share",
  pnl: "$ per share",
  delta: "per $1 move",
  gamma: "per $1 move, delta change",
  theta: "$ per calendar day",
  vega: "$ per vol point",
  rho: "$ per 1% rate",
};

export interface StrategyDef {
  id: string;
  name: string;
  /** Strike sliders, in order. `rel` is the default as a fraction of spot. */
  strikes: { label: string; rel: number }[];
  legs: (k: number[], spot: number) => SurfaceLeg[];
}

const C = (strike: number, qty: number): SurfaceLeg => ({ right: "call", strike, qty });
const P = (strike: number, qty: number): SurfaceLeg => ({ right: "put", strike, qty });
const S = (qty: number): SurfaceLeg => ({ right: null, qty });

/** Leg templates (what to buy and sell). The prices of those legs come from Rust. */
export const STRATEGIES: StrategyDef[] = [
  { id: "long_call", name: "Long call", strikes: [{ label: "Strike", rel: 1 }], legs: (k) => [C(k[0], 1)] },
  { id: "long_put", name: "Long put", strikes: [{ label: "Strike", rel: 1 }], legs: (k) => [P(k[0], 1)] },
  {
    id: "bull_call", name: "Bull call spread",
    strikes: [{ label: "Long call", rel: 0.98 }, { label: "Short call", rel: 1.06 }],
    legs: (k) => [C(k[0], 1), C(k[1], -1)],
  },
  {
    id: "bear_put", name: "Bear put spread",
    strikes: [{ label: "Short put", rel: 0.94 }, { label: "Long put", rel: 1.02 }],
    legs: (k) => [P(k[0], -1), P(k[1], 1)],
  },
  { id: "straddle", name: "Long straddle", strikes: [{ label: "Strike", rel: 1 }], legs: (k) => [C(k[0], 1), P(k[0], 1)] },
  {
    id: "condor", name: "Iron condor",
    strikes: [{ label: "Long put", rel: 0.88 }, { label: "Short put", rel: 0.94 }, { label: "Short call", rel: 1.06 }, { label: "Long call", rel: 1.12 }],
    legs: (k) => [P(k[0], 1), P(k[1], -1), C(k[2], -1), C(k[3], 1)],
  },
  { id: "covered_call", name: "Covered call", strikes: [{ label: "Short call", rel: 1.06 }], legs: (k) => [S(1), C(k[0], -1)] },
  { id: "csp", name: "Cash-secured put", strikes: [{ label: "Short put", rel: 0.95 }], legs: (k) => [P(k[0], -1)] },
  {
    id: "collar", name: "Collar",
    strikes: [{ label: "Long put", rel: 0.94 }, { label: "Short call", rel: 1.06 }],
    legs: (k) => [S(1), P(k[0], 1), C(k[1], -1)],
  },
  { id: "protective_put", name: "Protective put", strikes: [{ label: "Long put", rel: 0.95 }], legs: (k) => [S(1), P(k[0], 1)] },
];

/** Set strike `i` to `v`, nudging neighbours so the strikes stay strictly increasing. */
export function reorderStrikes(k: number[], i: number, v: number): number[] {
  const next = k.slice();
  next[i] = v;
  for (let j = i + 1; j < next.length; j++) next[j] = Math.max(next[j], next[j - 1] + 1);
  for (let j = i - 1; j >= 0; j--) next[j] = Math.min(next[j], next[j + 1] - 1);
  return next;
}
