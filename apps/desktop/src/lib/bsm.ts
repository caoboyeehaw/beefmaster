// Display-only European BSM Greeks for the chain grid (from the quoted IV), so the grid needs
// no per-row backend call. The calculator and every P/L number go through bm-options.
import type { OptionRight } from "./types";

const pdf = (x: number) => Math.exp(-0.5 * x * x) / Math.sqrt(2 * Math.PI);
const cdf = (x: number) => {
  const t = 1 / (1 + 0.2316419 * Math.abs(x));
  const p = pdf(x) * t * (0.31938153 + t * (-0.356563782 + t * (1.781477937 + t * (-1.821255978 + t * 1.330274429))));
  return x >= 0 ? 1 - p : p;
};

export function greeks(right: OptionRight, s: number, k: number, days: number, vol: number, r: number, q: number) {
  const t = Math.max(days, 0.01) / 365;
  if (!(vol > 0) || !(s > 0)) return null;
  const sq = vol * Math.sqrt(t);
  const d1 = (Math.log(s / k) + (r - q + 0.5 * vol * vol) * t) / sq;
  const d2 = d1 - sq;
  const eq = Math.exp(-q * t), er = Math.exp(-r * t);
  const sign = right === "call" ? 1 : -1;
  const delta = sign * eq * cdf(sign * d1);
  const gamma = (eq * pdf(d1)) / (s * sq);
  const vega = (s * eq * pdf(d1) * Math.sqrt(t)) / 100;
  const theta = (-(s * eq * pdf(d1) * vol) / (2 * Math.sqrt(t)) - sign * r * k * er * cdf(sign * d2) + sign * q * s * eq * cdf(sign * d1)) / 365;
  return { delta, gamma, theta, vega };
}
