import { dte } from "./fmt";
import type { OptionChain, OptionQuote, OptionRight, OptLeg, OrderLeg, TicketLeg } from "./types";

export const RATE = 0.045;
export const DIV = 0;

export const mid = (q: OptionQuote) => (q.bid > 0 && q.ask > 0 ? (q.bid + q.ask) / 2 : q.ask || q.bid || q.last);

export const findQuote = (c: OptionChain | undefined, right: OptionRight, strike: number) =>
  (right === "call" ? c?.calls : c?.puts)?.find((q) => q.strike === strike);

/** Signed-qty leg from a listed option. Buying fills at the ask, selling at the bid (broker rule). */
export function optionLeg(q: OptionQuote, qty: number): TicketLeg {
  const px = qty > 0 ? q.ask : q.bid;
  return { kind: "option", right: q.right, strike: q.strike, expiry: q.expiry, qty, premium: px || mid(q), iv: q.iv, symbol: q.symbol };
}
export const stockLeg = (symbol: string, qty: number, price: number): TicketLeg => ({ kind: "stock", strike: 0, expiry: 0, qty, premium: price, iv: 0, symbol });

export const toOptLeg = (l: TicketLeg): OptLeg => ({
  right: l.kind === "stock" ? null : (l.right ?? null),
  strike: l.strike,
  expiry_days: l.kind === "stock" ? 0 : dte(l.expiry),
  qty: l.qty,
  premium: l.premium,
  vol: l.iv > 0 ? l.iv : 0.3,
});

export function toOrderLegs(legs: TicketLeg[], underlying: string): OrderLeg[] {
  return legs.map((l) => ({
    instrument:
      l.kind === "stock"
        ? { kind: "stock", symbol: l.symbol }
        : { kind: "option", symbol: l.symbol, underlying, right: l.right!, strike: l.strike, expiry: l.expiry },
    side: l.qty > 0 ? "buy" : "sell",
    qty: Math.abs(l.qty),
  }));
}

/** Net cash for opening: negative = debit paid. Option premium is per share, 100 per contract. */
export const netCash = (legs: TicketLeg[]) => legs.reduce((s, l) => s - l.qty * l.premium * (l.kind === "option" ? 100 : 1), 0);

export function strikesOf(c: OptionChain | undefined): number[] {
  if (!c) return [];
  const calls = new Set(c.calls.map((q) => q.strike));
  const both = c.puts.map((q) => q.strike).filter((s) => calls.has(s));
  return [...new Set(both.length ? both : [...calls])].sort((a, b) => a - b);
}
export const atmIndex = (strikes: number[], spot: number) =>
  strikes.reduce((best, s, i) => (Math.abs(s - spot) < Math.abs(strikes[best] - spot) ? i : best), 0);
