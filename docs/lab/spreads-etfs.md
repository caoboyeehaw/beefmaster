# Defined-risk spreads across 30 ETFs (2026-12-09)

The wheel run ([wheel-etfs.md](wheel-etfs.md)) showed that cash-secured puts beat buy-and-hold on
Sharpe in 23 of 30 ETFs. This run asks whether capping the loss with a spread keeps that
edge. It tests six spread strategies walk-forward over the same 30 ETFs and full histories:
tune on 3 years, trade the next year, roll forward.

```bash
cargo run --release -p bm-app --bin bm-lab -- --universe custom \
  --symbols IWM,IJR,VB,IWN,IWO,SCHA,MDY,IJH,DIA,SPY,QQQ,XLU,XLP,XLV,XLF,XLE,XLI,XLB,XLK,KRE,XRT,XBI,EEM,EFA,FXI,EWZ,GLD,SLV,TLT,HYG \
  --strategies bull_put_spread,iron_condor,filtered_iron_condor,jade_lizard,collar,calendar_spread \
  --out docs/lab/spreads
```

Tables: [spreads/tables_custom.md](spreads/tables_custom.md).

## Walk-forward, median across the 30 ETFs (selected on Sharpe)

| Strategy | OOS Sharpe | Defaults Sharpe | OOS CAGR | OOS max DD | Beats B&H Sharpe |
|---|---|---|---|---|---|
| cash-secured put (for reference) | 0.52 | 0.69 | 6.5% | 28% | 23/30 |
| collar | 0.06 | 0.13 | 2.0% | 37% | 0/30 |
| jade lizard | 0.01 | -0.20 | 1.4% | 37% | 3/30 |
| bull put spread | -0.52 | -0.80 | 0.7% | 7% | 0/30 |
| calendar spread | -0.64 | -1.80 | -0.9% | 36% | 0/30 |
| iron condor | -0.83 | -1.98 | -0.1% | 17% | 0/30 |
| filtered iron condor | -1.06 | -2.07 | 0.0% | 18% | 1/30 |

Buy-and-hold median: Sharpe 0.42, CAGR 9.2%, max drawdown 55%.

## Is it just small size?

Spreads risk 2% of equity per trade by default, so most of the account sits in cash. To test
whether size is the problem, I ran a 15-delta bull put spread at 2%, 10% and 20% risk per trade
on five ETFs, 2006 to 2026. The cash-secured put is shown as the reference.

| ETF | Cash-secured put | Spread at 2% risk | Spread at 10% risk | Spread at 20% risk |
|---|---|---|---|---|
| SPY | 6.1% CAGR, Sharpe 0.71, DD 23% | -0.4%, -1.31, 15% | -9.5%, -1.26, 88% | -16.7%, -1.07, 98% |
| QQQ | 6.6%, 0.82, 22% | -1.2%, -1.99, 29% | -12.5%, -1.89, 94% | -16.8%, -1.35, 98% |
| IWM | 7.8%, 0.80, 24% | 0.5%, -0.79, 9% | -4.8%, -0.79, 68% | -11.5%, -0.78, 93% |
| XLV | 5.3%, 0.75, 20% | 1.1%, -0.61, 3% | -1.7%, -0.63, 40% | -5.2%, -0.62, 73% |
| EFA | 5.0%, 0.52, 26% | 0.9%, -0.84, 6% | -2.6%, -0.83, 50% | -7.0%, -0.82, 81% |

The losses scale with size, so the problem is not size. Each spread loses money on average.

## What it says

- **Capping the loss removes the edge.** The same short put that earns Sharpe 0.7 on its own
  loses money once a cheaper put is bought below it. In the model the further out-of-the-money
  put carries a higher implied vol (the skew), so the wing costs more than it saves. Four
  commissions and two bid/ask spreads per round trip make it worse.
- **Condors and calendars lose almost everywhere.** No condor beat buy-and-hold on Sharpe in
  any fund but one, and the walk-forward pick was still negative.
- **Tuning helps spreads but not enough.** Unlike the puts, tuned picks beat the defaults on most
  funds (the defaults are worse), but the tuned result is still below zero.
- **For the options sleeve, keep the plain cash-secured put.** Size it with cash, not margin,
  and treat its 20-28% drawdowns as the cost.

## Caveats

Option prices are modelled (Black-Scholes with a fixed equity-style skew), not historical
quotes. Real skew varies over time and by underlying, so the size of the wing's cost is a model
assumption. The direction, though, matches the model check in [wheel-etfs.md](wheel-etfs.md):
at-the-money vol in the model sits within about 5% of the CBOE vol indexes.
