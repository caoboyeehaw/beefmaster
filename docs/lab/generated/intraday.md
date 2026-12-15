# Day-trading the survivor blends (SYNTHETIC)

> **SYNTHETIC prices: generated minute bars built from generated daily paths, not market data.** Nothing here was measured on real prices; the Aggressive blend's 26.5% a year on real daily prices is a different test and is not comparable.

Command: `bm-lab generate --intraday`. 10 paths (seeds 41001 to 41010), 504 trading days each, 390 one-minute bars a day; run time 8 minutes.

## Question

If the survivor rules were day-traded (about 20 trades a day, flat every night), how would the Workhorse (equal money in the first 30 survivors) and the Aggressive (each day the 5 of the 50 survivors with the best trailing 20-day growth) do against SPY?

## Setup (every setting fixed before the first run)

- Paths: chained-regime worlds (`generated_robust::chain`), seeds 41001 and up (no earlier run used them), the first 504 trading days after each world's warm-up. **10 paths, cut from the planned 30**: a one-path timing run took 48 s on 4 cores, so 30 would have taken about 24 minutes, over the 20-minute budget (`--intraday-seeds 30` runs all of them).
- Rules: the Workhorse holds the first 30 survivors of `survivors.csv`; the Aggressive picks from the first 50 less `gen_6318` (2x QQQ with a covered call), left out of every variant: the engine prices options by calendar days and on the minute calendar a minute is a day, so its "30-day" call expired in about 21 minutes and collected a month's premium each time (a one-path smoke run before the full run showed 257 times its money in two years; an artifact, not a result).
- Minute bars: 30% of each day's variance is the overnight gap (the open is redrawn given the close); the rest is a Brownian bridge from the open to the close under a U-shaped volatility profile (first and last minutes 3.3x midday), so the last minute closes exactly on the daily close. Funds share minute shocks through their loadings on SPY and QQQ; the 2x and 3x funds are rebuilt from their index's minutes with the daily reset. `^VIX`, `^VIX3M` and the yields hold the prior close until the last minute (a path toward the day's close would leak it).
- Day trading: each minute is one bar to the backtest engine (`bm_backtest::run_strategy`), so every window, weekly check and 21-bar minimum hold counts minutes. Every position is sold at the last minute's open (flat at every close, never overnight); a sleeve makes at most 20 entries a day, later ones are ignored. Indicators keep their history across days.
- Costs: 0, 0.5, 1, 2 bps per side on traded notional (spread and slippage; commission 0). Minute sleeves are flat at every close, so the blends move cash between them for free; the daily references pay the cost on every dollar moved between sleeves.
- Faster variant (pre-declared): every window parameter of a rule divided by 5, run if the Workhorse's sleeves average fewer than 10 round trips a day at 0 bps. They averaged 5.93: it ran.
- References on the same days: SPY bought at the first open and held; SPY bought at every open and sold at the close; and both blends on the daily bars the normal way (positions held overnight), with the same blend arithmetic.

## SPY on the same days

| reference | cost per side | CAGR median | CAGR p10 | Sharpe median | worst drawdown | round trips / day | $100k after 2 years (median) |
|---|---|---|---|---|---|---|---|
| SPY bought and held | one buy | -2.1% | -25.5% | -0.10 | 68.7% | 0 | $96k |
| SPY day-traded (buy the open, sell the close) | 0 bps | -5.1% | -24.4% | -0.32 | 57.5% | 1 | $90k |
| SPY day-traded (buy the open, sell the close) | 0.5 bps | -7.4% | -26.3% | -0.47 | 59.1% | 1 | $86k |
| SPY day-traded (buy the open, sell the close) | 1 bps | -9.7% | -28.1% | -0.62 | 60.7% | 1 | $82k |
| SPY day-traded (buy the open, sell the close) | 2 bps | -14.2% | -31.6% | -0.88 | 63.6% | 1 | $74k |

## Workhorse: survivor pool, top 30, equal weight

**minute bars, day-traded**

| cost per side | CAGR median | CAGR p10 | Sharpe median | worst drawdown | round trips / sleeve / day | round trips / day, whole blend | cost drag / yr | $100k after 2 years (median) | vs SPY held |
|---|---|---|---|---|---|---|---|---|---|
| 0 bps | -1.5% | -15.2% | -0.13 | 48.8% | 5.93 | 177.87 | 0.0% | $97k | $1k |
| 0.5 bps | -16.2% | -24.8% | -1.13 | 54.1% | 5.93 | 177.87 | 14.6% | $70k | -$26k |
| 1 bps | -27.7% | -33.3% | -2.10 | 63.6% | 5.93 | 177.87 | 27.1% | $52k | -$44k |
| 2 bps | -47.4% | -51.3% | -4.02 | 78.0% | 5.93 | 177.87 | 46.7% | $28k | -$68k |

**minute bars, day-traded, windows / 5**

| cost per side | CAGR median | CAGR p10 | Sharpe median | worst drawdown | round trips / sleeve / day | round trips / day, whole blend | cost drag / yr | $100k after 2 years (median) | vs SPY held |
|---|---|---|---|---|---|---|---|---|---|
| 0 bps | -3.6% | -14.7% | -0.38 | 39.2% | 7.19 | 215.65 | 0.0% | $93k | -$3k |
| 0.5 bps | -21.3% | -26.3% | -1.94 | 50.6% | 7.19 | 215.65 | 16.4% | $62k | -$34k |
| 1 bps | -35.1% | -38.3% | -3.20 | 63.4% | 7.19 | 215.65 | 29.9% | $42k | -$54k |
| 2 bps | -53.5% | -58.2% | -5.68 | 83.0% | 7.19 | 215.65 | 50.2% | $22k | -$74k |

**daily bars, held overnight (reference)**

| cost per side | CAGR median | CAGR p10 | Sharpe median | worst drawdown | round trips / sleeve / day | round trips / day, whole blend | cost drag / yr | $100k after 2 years (median) | vs SPY held |
|---|---|---|---|---|---|---|---|---|---|
| 0 bps | 1.2% | -5.1% | 0.13 | 15.3% | 0.02 | 0.50 | 0.0% | $102k | $7k |
| 0.5 bps | 1.2% | -5.1% | 0.13 | 15.4% | 0.02 | 0.50 | 0.0% | $102k | $6k |
| 1 bps | 1.1% | -5.2% | 0.12 | 15.4% | 0.02 | 0.50 | 0.1% | $102k | $6k |
| 2 bps | 1.1% | -5.2% | 0.12 | 15.4% | 0.02 | 0.50 | 0.1% | $102k | $6k |

## Aggressive: top 5 of 49 by trailing 20-day growth

**minute bars, day-traded**

| cost per side | CAGR median | CAGR p10 | Sharpe median | worst drawdown | round trips / sleeve / day | round trips / day, whole blend | cost drag / yr | $100k after 2 years (median) | vs SPY held |
|---|---|---|---|---|---|---|---|---|---|
| 0 bps | 2.6% | -21.2% | 0.15 | 57.6% | 7.09 | 35.46 | 0.0% | $105k | $9k |
| 0.5 bps | -16.0% | -32.0% | -0.81 | 63.9% | 6.42 | 32.10 | 15.8% | $71k | -$25k |
| 1 bps | -29.1% | -38.1% | -1.56 | 69.3% | 5.97 | 29.85 | 28.7% | $50k | -$46k |
| 2 bps | -45.6% | -48.6% | -2.76 | 75.6% | 5.37 | 26.86 | 44.2% | $30k | -$66k |

**minute bars, day-traded, windows / 5**

| cost per side | CAGR median | CAGR p10 | Sharpe median | worst drawdown | round trips / sleeve / day | round trips / day, whole blend | cost drag / yr | $100k after 2 years (median) | vs SPY held |
|---|---|---|---|---|---|---|---|---|---|
| 0 bps | 0.2% | -23.2% | 0.02 | 54.1% | 9.92 | 49.58 | 0.0% | $100k | $5k |
| 0.5 bps | -20.2% | -32.1% | -1.16 | 60.1% | 7.54 | 37.71 | 18.5% | $64k | -$32k |
| 1 bps | -29.9% | -37.5% | -1.67 | 64.2% | 5.76 | 28.78 | 25.9% | $49k | -$47k |
| 2 bps | -33.5% | -38.9% | -2.32 | 70.0% | 3.34 | 16.70 | 30.2% | $44k | -$52k |

**daily bars, held overnight (reference)**

| cost per side | CAGR median | CAGR p10 | Sharpe median | worst drawdown | round trips / sleeve / day | round trips / day, whole blend | cost drag / yr | $100k after 2 years (median) | vs SPY held |
|---|---|---|---|---|---|---|---|---|---|
| 0 bps | 0.7% | -8.0% | 0.02 | 19.8% | 0.01 | 0.05 | 0.0% | $101k | $6k |
| 0.5 bps | 0.1% | -8.4% | -0.02 | 20.3% | 0.01 | 0.05 | 0.6% | $100k | $4k |
| 1 bps | -0.5% | -8.9% | -0.07 | 20.8% | 0.01 | 0.05 | 1.1% | $99k | $3k |
| 2 bps | -1.7% | -9.8% | -0.17 | 21.9% | 0.01 | 0.05 | 2.3% | $97k | $1k |

## Growth of $100k over the 2 years (median path)

The median of each day's equity over the 10 paths; the chart is `docs/lab/report/gen_intraday.svg`. SPY held ends at $96k, SPY day-traded at $90k (0 bps).

| blend | trading | 0 bps | 0.5 bps | 1 bps | 2 bps |
|---|---|---|---|---|---|
| workhorse | minute bars, day-traded | $97k | $70k | $52k | $28k |
| workhorse | minute bars, day-traded, windows / 5 | $93k | $62k | $42k | $22k |
| workhorse | daily bars, held overnight (reference) | $102k | $102k | $102k | $102k |
| aggressive | minute bars, day-traded | $105k | $71k | $50k | $30k |
| aggressive | minute bars, day-traded, windows / 5 | $100k | $64k | $49k | $44k |
| aggressive | daily bars, held overnight (reference) | $101k | $100k | $99k | $97k |

## Caveats

- SYNTHETIC: the minute paths are a bridge between generated daily closes. They have no intraday momentum, mean reversion, news jumps or volume, so a rule that reads minute bars finds no edge that the generator did not put there; real minute bars could be better or worse.
- The rules were screened on daily bars; on minute bars their windows span minutes, and the vol-target sizing reads minute volatility annualised as if each minute were a day, so it sizes at full weight almost always (3x funds included).
- Fills are at the next minute's open with no partial fills, no market impact and no borrow; costs are per side on notional. Drawdowns are measured on daily closes, not inside the day.
- The daily-bar references use the same 504 days and the same blend arithmetic (daily rebalance, 20-day ranking), not the app's monthly template or the real-data blend's yearly folds.
