// Small deterministic simulators for the Education diagrams (seeded, so a page always draws the
// same picture). Everything here is illustrative arithmetic on made-up data: nothing is priced
// (option pricing goes through the backend: see api.ts) and nothing is market data.

export function rng(seed: number) {
  let a = seed >>> 0;
  const u = () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const n = () => Math.sqrt(-2 * Math.log(u() || 1e-12)) * Math.cos(2 * Math.PI * u());
  return { u, n };
}

export const TRADING_DAYS = 252;

/** Daily log-returns with a per-day annual vol and drift (annual). */
export function returns(seed: number, n: number, vol: (i: number) => number, drift = 0.06): number[] {
  const { n: z } = rng(seed);
  return Array.from({ length: n }, (_, i) => {
    const s = vol(i) / Math.sqrt(TRADING_DAYS);
    return drift / TRADING_DAYS - 0.5 * s * s + s * z();
  });
}

export const toPrices = (rets: number[], p0 = 100) => {
  const out = [p0];
  for (const r of rets) out.push(out[out.length - 1] * Math.exp(r));
  return out;
};

export const mean = (a: number[]) => a.reduce((s, x) => s + x, 0) / (a.length || 1);
export const stdev = (a: number[]) => {
  const m = mean(a);
  return Math.sqrt(a.reduce((s, x) => s + (x - m) ** 2, 0) / Math.max(a.length - 1, 1));
};
/** Annualized volatility of daily returns. */
export const annVol = (rets: number[]) => stdev(rets) * Math.sqrt(TRADING_DAYS);
export const sharpe = (rets: number[]) => (stdev(rets) > 0 ? (mean(rets) / stdev(rets)) * Math.sqrt(TRADING_DAYS) : 0);

/** Rolling annualized vol, `win` days; NaN until the window fills. */
export function rollingVol(rets: number[], win: number): number[] {
  return rets.map((_, i) => (i + 1 < win ? NaN : annVol(rets.slice(i + 1 - win, i + 1))));
}

export function sma(xs: number[], win: number): number[] {
  const out: number[] = [];
  let s = 0;
  xs.forEach((x, i) => {
    s += x;
    if (i >= win) s -= xs[i - win];
    out.push(i + 1 >= win ? s / win : NaN);
  });
  return out;
}

export const cumulative = (rets: number[]) => {
  const out = [1];
  for (const r of rets) out.push(out[out.length - 1] * Math.exp(r));
  return out;
};

/** Max drawdown (positive fraction) and the underwater series (<= 0). */
export function drawdown(equity: number[]): { max: number; under: number[] } {
  let peak = -Infinity;
  let max = 0;
  const under = equity.map((e) => {
    peak = Math.max(peak, e);
    const d = e / peak - 1;
    max = Math.max(max, -d);
    return d;
  });
  return { max, under };
}

/** Gain needed to get back to break-even after losing a fraction `d` of capital. */
export const recovery = (d: number) => 1 / (1 - d) - 1;
