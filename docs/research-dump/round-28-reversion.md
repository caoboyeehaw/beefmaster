# Round 28: short-term reversion (theme `reversion`)

> Filed from the round 28 research workspace on 17 December 2026. Scripts, data caches and local branches it names were in that workspace and are not in the repo; no price data is committed. The strategies it describes are added by the round 28 pull request, and the summary of this round is `round-28`. Paper money only.

Branch `claude/r28-reversion` (local only, not pushed). Paper money only. No live or broker path was added.

## Bottom line

- **Next-open fills, which the engine uses, kill most daily index-ETF reversion.** In REAL 2019-2026 data, 84% of the next-day edge after an IBS<0.2 close on SPY/QQQ/IWM/DIA comes in the overnight gap (12.8 of 15.4 bp). The figure is 65% after RSI2<10. A rule that buys at the next open gives that gap up. Under next-open fills at 10 bp, `ibs_reversion`, `ibs_rotation`, `three_day_hl` and `lev_ibs_dip` are all at or below zero Sharpe.
- **The rules that hold up are longer-holding or levered ones.**
  - `lev_dip_buyer` SPY→UPRO*, REAL-DERIVED, OOS 2022-01..2026-08, next open: 0.99 / 0.74 / 0.69 Sharpe at 0 / 5 / 10 bp, 15.5% CAGR at 10 bp, 18% DD.
  - Same rule on QQQ→TQQQ*, long closes-only study, OOS 2003-04..2026-04: 0.68 ± 0.21, 17.5% CAGR, 42% DD, DSR 0.76 at 0 bp; 0.57 and DSR 0.48 at 10 bp.
- **New `connors_rsi` is only good if orders fill at the signal close (MOC).** QQQ→TQQQ*, long study, MOC: 0.77 ± 0.20 / 21.5% CAGR / 39% DD, DSR 0.95 at 0 bp; 0.68 and DSR 0.86 at 10 bp. With next-close fills it is 0.22. Treat it as an MOC-only rule. The engine cannot fill at the close today.
- **New `residual_reversal` (Blitz et al. style, long-only, large caps) is roughly beta-1 equity with weak alpha.** On 66 volatile large caps, next-open: 0.56 / 0.58 / 0.50 at 0 / 5 / 10 bp vs SPY 0.52. Alpha is 5.3%/yr at t 0.66. On the 30-name list it is 0.32 / 0.34 / 0.12. It is not significant; DSR ≤ 0.23. It is the only new rule with positive Sharpe on all 3 synthetic seeds (0.46, 0.32, 0.06), but the synthetic generator has no reversion built in, so read that as noise plus beta.
- **Nothing here clears a deflated-Sharpe bar in the 2022-26 OOS window.** One Sharpe SE over 4.6 years is ±0.46. Only the long-history MOC results (connors_rsi TQQQ*, rsi2 SPY) and long next-close lev_dip_buyer reach DSR > 0.7.

## Ids added (crates/bm-backtest/src/strategies/reversion.rs)

| id | one line |
|---|---|
| `residual_reversal` | Buys the large caps with the worst beta-adjusted (residual) return over the last month. It skips a day and keeps names with rank bands to cut turnover. SPY is the market leg and is never held. |
| `lev_ibs_dip` | Buys a levered fund when its index closes weak (low IBS, optional down streak) above its SMA. It exits on a close above the prior high, a trend break or a time stop. A VIX cap is optional. |
| `three_day_hl` | Connors' 3-day high/low method. It buys after N sessions of lower highs and lower lows, above the SMA200 and below a short SMA, and sells above the short SMA. |
| `connors_rsi` | ConnorsRSI(3,2,100) below a threshold above the trend. It exits when ConnorsRSI rises above the exit level, or on a time stop. |
| `ibs_rotation` | Each day it puts the lowest-IBS funds from a list (default SPY, QQQ, EFA) into N equal slots. It exits on a high IBS or a time stop. |

## Method

- Engine: bm-backtest as of 729abc4. A signal at the close of bar i fills at the open of bar i+1. Commission is 0. Slippage is 0, 5 and 10 bp per side through the engine's `Costs`. There is no margin; levered exposure comes only from holding a 3x fund.
- **Data.**
  - REAL: daily OHLC from the app's history cache (hist_*_1d.json), 2019-2026, for SPY, QQQ, IWM, DIA, EFA, ^VIX and ^IRX. The large caps are the 30 names in rotation.rs (LARGE_CAPS) and a 66-name set: every cached single stock that has traded since 2019-01-02. Late IPOs are left out so the calendar holds. These names exist today, so the set is survivorship-biased.
  - Long closes: SPY from 1995, QQQ from 1999.
  - REAL-DERIVED 3x funds (marked *): k × the underlying's daily return, minus the ER, minus (k-1) × (^IRX + 0.5% swap spread). Open, high and low are k × the move from the prior close. ERs: TQQQ 0.84%, UPRO 0.91%, TNA 1.08%, TECL 0.85%.
- **Fill models.**
  - "next open (engine)" is the engine as it is.
  - "same close (MOC emulation)" sets each bar's open to the prior close, so the order fills at the signal close. This is an upper bound: it assumes MOC fills with no imbalance cost.
  - In the closes-only long study, bars are flat, so "next close" is a lower bound.
- **Walk-forward.**
  - OHLC study: start 2020-01-02, 2-year in-sample, 1-year OOS folds rolling, OOS 2022-01-03..2026-08-28. Each fold picks the best in-sample Sharpe from that strategy's grid (grid.rs axes).
  - Long study: start 2000-04-03, 3-year IS, 1-year OOS, OOS 2003-04-04..2026-04-06.
- **Trials counted for DSR.** All configs of all specs in the study: 626 (OHLC), 181 (long), 534 (synthetic). DSR uses the variance of trial Sharpes and the OOS skew and kurtosis (stats::dsr).
- CAGR @ SPY vol and @ 2x SPY vol: the OOS daily excess return is scaled to SPY's OOS vol (or twice it), plus the bill rate, then compounded.
- Beta and alpha are an OLS fit of daily returns on SPY. Alpha is annualized and t is OLS.
- E = existing catalog rule re-tested; N = new this round; B = benchmark.
- Synthetic: all bm-lab stress scenarios joined into one series, 3 seeds, 5 bp, next open. This is a null test; the generator has no short-term reversion.
- Evaluator: `scripts/reversion/` (modes ohlc, long, split, decay, synth). Raw CSVs are in `out/reversion/`.

## Overnight/intraday split (REAL 2019-2026)

| Series | Days | Close-to-close ann. | Overnight ann. | Intraday ann. | Overnight Sharpe | Intraday Sharpe |
|---|---|---|---|---|---|---|
| SPY | 1924 | 17.6% | 10.3% | 6.6% | 0.83 | 0.52 |
| QQQ | 1924 | 23.0% | 13.5% | 8.3% | 0.92 | 0.53 |
| IWM | 1924 | 12.2% | 17.8% | -4.7% | 1.10 | -0.16 |
| DIA | 1924 | 13.6% | 7.8% | 5.3% | 0.67 | 0.46 |

Next-day return after a signal at the close, split into the overnight gap (what a next-open fill gives up) and the intraday part (what it keeps). Mean per signal, bp.

| Series | Signal | Signals | Next close-to-close | Overnight part | Intraday part | Share overnight |
|---|---|---|---|---|---|---|
| SPY QQQ IWM DIA (pooled) | IBS<0.2 & >SMA200 | 951 | 15.4 | 12.8 | 2.6 | 84% |
| SPY QQQ IWM DIA (pooled) | RSI2<10 & >SMA200 | 422 | 24.4 | 15.9 | 8.6 | 65% |
| SPY QQQ IWM DIA (pooled) | all days | 6896 | 6.7 | 4.9 | 1.8 | 74% |
| 66 large caps (pooled) | IBS<0.2 & >SMA200 | 14163 | 14.9 | 9.6 | 5.4 | 65% |
| 66 large caps (pooled) | RSI2<10 & >SMA200 | 6479 | 14.4 | 5.8 | 8.9 | 40% |
| 66 large caps (pooled) | all days | 113784 | 9.4 | 6.2 | 3.2 | 66% |

## Walk-forward OOS results, all at 0 / 5 / 10 bp


#### REAL 2019-2026, fills: next open (engine)

| Strategy | Label | Configs | 0 bp: Sharpe ± SE, CAGR, DD | 5 bp: Sharpe ± SE, CAGR, DD | 10 bp: Sharpe ± SE, CAGR, DD | Calmar @5 | DSR @0/5/10 | CAGR @SPY vol / @2x (5 bp) | Beta, alpha/yr (t) @5 | Trades/yr @5 |
|---|---|---|---|---|---|---|---|---|---|---|
| N residual_reversal (SPY + 30 large caps) | REAL | 37 | 0.32 ± 0.46, 9.0%, 28.7% | 0.34 ± 0.46, 9.3%, 26.4% | 0.12 ± 0.47, 4.5%, 30.8% | 0.35 | 0.10/0.06/0.01 | 8.8% / 10.2% | 0.84, -0.5% (-0.08) | 109 |
| N residual_reversal (SPY + 66 volatile large caps) | REAL | 37 | 0.56 ± 0.46, 16.2%, 25.3% | 0.58 ± 0.46, 16.9%, 28.5% | 0.50 ± 0.46, 14.5%, 31.5% | 0.59 | 0.23/0.15/0.04 | 13.6% / 20.2% | 1.04, 5.3% (0.66) | 144 |
| N lev_ibs_dip (QQQ -> TQQQ*) | REAL-DERIVED | 55 | 0.17 ± 0.46, 5.4%, 37.5% | 0.10 ± 0.46, 3.8%, 37.8% | -0.02 ± 0.46, 1.1%, 38.0% | 0.10 | 0.05/0.02/0.00 | 4.5% / 1.6% | 0.39, -1.1% (-0.11) | 15 |
| N lev_ibs_dip (SPY -> UPRO*) | REAL-DERIVED | 55 | 0.19 ± 0.47, 6.0%, 22.8% | 0.24 ± 0.47, 6.8%, 20.0% | 0.19 ± 0.46, 5.9%, 20.0% | 0.34 | 0.06/0.04/0.01 | 7.1% / 6.7% | 0.24, 1.4% (0.21) | 12 |
| N three_day_hl (SPY) | REAL | 13 | 0.28 ± 0.46, 5.7%, 6.2% | 0.10 ± 0.46, 4.6%, 6.2% | -0.07 ± 0.47, 3.6%, 6.4% | 0.74 | 0.09/0.02/0.00 | 4.5% / 1.6% | 0.12, -0.4% (-0.17) | 10 |
| N three_day_hl (QQQ -> TQQQ*) | REAL-DERIVED | 13 | 0.11 ± 0.46, 3.9%, 25.7% | 0.06 ± 0.46, 2.9%, 25.8% | 0.02 ± 0.46, 1.8%, 25.9% | 0.11 | 0.04/0.02/0.00 | 3.8% / 0.3% | 0.41, -2.2% (-0.21) | 10 |
| N connors_rsi (SPY) | REAL | 17 | 0.36 ± 0.44, 7.1%, 8.7% | -0.17 ± 0.46, 3.3%, 7.2% | -0.29 ± 0.46, 2.8%, 7.2% | 0.46 | 0.11/0.00/0.00 | -0.4% / -7.6% | 0.06, -1.3% (-0.66) | 5 |
| N connors_rsi (QQQ -> TQQQ*) | REAL-DERIVED | 17 | 0.46 ± 0.42, 14.0%, 28.2% | 0.42 ± 0.42, 12.8%, 28.3% | 0.38 ± 0.43, 11.6%, 28.5% | 0.45 | 0.14/0.06/0.01 | 10.4% / 13.9% | 0.61, 6.0% (0.51) | 11 |
| N ibs_rotation (SPY QQQ EFA) | REAL | 37 | 0.48 ± 0.47, 6.4%, 4.2% | 0.13 ± 0.47, 4.7%, 4.7% | -0.27 ± 0.49, 1.4%, 12.5% | 1.00 | 0.18/0.02/0.00 | 4.9% / 2.4% | 0.11, -0.4% (-0.19) | 54 |
| N ibs_rotation (SPY QQQ IWM DIA) | REAL | 37 | 0.44 ± 0.46, 6.7%, 7.2% | 0.21 ± 0.44, 5.6%, 7.6% | 0.13 ± 0.45, 5.0%, 7.0% | 0.73 | 0.15/0.03/0.00 | 6.6% / 6.2% | 0.20, -0.2% (-0.06) | 49 |
| E ibs_reversion (SPY) | REAL | 37 | 0.41 ± 0.46, 6.3%, 5.1% | 0.12 ± 0.46, 4.7%, 5.3% | -0.18 ± 0.47, 3.1%, 5.6% | 0.88 | 0.14/0.02/0.00 | 4.7% / 2.1% | 0.09, -0.2% (-0.08) | 15 |
| E ibs_reversion (TQQQ*) | REAL-DERIVED | 37 | 0.28 ± 0.45, 8.5%, 43.5% | 0.23 ± 0.45, 6.7%, 45.2% | 0.17 ± 0.45, 4.9%, 46.9% | 0.15 | 0.08/0.03/0.01 | 6.8% / 6.4% | 0.83, -0.2% (-0.01) | 17 |
| E double_sevens (SPY) | REAL | 7 | 0.85 ± 0.47, 10.7%, 8.4% | 0.70 ± 0.47, 9.4%, 8.4% | 0.38 ± 0.47, 7.1%, 11.9% | 1.11 | 0.45/0.21/0.02 | 15.8% / 24.9% | 0.18, 3.6% (1.14) | 12 |
| E rsi2 (SPY) | REAL | 49 | 0.87 ± 0.46, 9.3%, 6.0% | 0.83 ± 0.46, 9.2%, 6.2% | 0.45 ± 0.46, 6.6%, 6.3% | 1.48 | 0.47/0.30/0.03 | 18.6% / 31.0% | 0.11, 3.9% (1.52) | 12 |
| E st_reversal (30 large caps) | REAL | 49 | 0.20 ± 0.46, 6.3%, 21.3% | 0.15 ± 0.46, 5.1%, 22.7% | 0.10 ± 0.46, 4.0%, 23.9% | 0.23 | 0.06/0.02/0.00 | 5.3% / 3.3% | 0.81, -4.1% (-0.55) | 47 |
| E st_reversal (66 volatile large caps) | REAL | 49 | 0.62 ± 0.46, 18.1%, 23.6% | 0.65 ± 0.46, 18.6%, 24.1% | 0.40 ± 0.46, 11.7%, 27.6% | 0.77 | 0.27/0.18/0.02 | 14.8% / 22.7% | 0.99, 7.2% (0.86) | 95 |
| E lev_dip_buyer (QQQ -> TQQQ*) | REAL-DERIVED | 37 | 0.50 ± 0.46, 15.2%, 28.3% | 0.45 ± 0.46, 13.7%, 28.7% | 0.40 ± 0.46, 12.1%, 29.7% | 0.48 | 0.19/0.09/0.02 | 11.0% / 14.6% | 0.58, 7.5% (0.61) | 13 |
| E lev_dip_buyer (SPY -> UPRO*) | REAL-DERIVED | 37 | 0.99 ± 0.45, 20.5%, 17.8% | 0.74 ± 0.46, 16.5%, 17.9% | 0.69 ± 0.46, 15.5%, 18.1% | 0.92 | 0.57/0.24/0.09 | 16.8% / 27.1% | 0.31, 9.8% (1.31) | 9 |
| E daily_reversal (TQQQ* UPRO* TNA* TECL*) | REAL-DERIVED | 6 | 0.46 ± 0.45, 15.2%, 42.0% | 0.40 ± 0.45, 12.8%, 43.4% | 0.32 ± 0.46, 9.6%, 44.7% | 0.30 | 0.16/0.07/0.01 | 10.1% / 12.9% | 0.80, 6.5% (0.45) | 21 |
| B SPY buy-and-hold | REAL | 1 | 0.52 ± 0.46, 12.3%, 24.5% | 0.52 ± 0.46, 12.3%, 24.5% | 0.52 ± 0.46, 12.3%, 24.5% | 0.50 | -/-/- | 12.3% / 17.3% | 1.00, 0.0% (nan) | 0 |
| B QQQ buy-and-hold | REAL | 1 | 0.50 ± 0.46, 13.9%, 34.8% | 0.50 ± 0.46, 13.9%, 34.8% | 0.50 ± 0.46, 13.9%, 34.8% | 0.40 | -/-/- | 11.9% / 16.7% | 1.27, 0.2% (0.07) | 0 |
| B UPRO buy-and-hold | REAL-DERIVED | 1 | 0.48 ± 0.46, 16.8%, 64.0% | 0.48 ± 0.46, 16.8%, 64.0% | 0.48 ± 0.46, 16.8%, 64.0% | 0.26 | -/-/- | 11.5% / 15.9% | 3.00, -1.9% (-864.27) | 0 |
| B TQQQ buy-and-hold | REAL-DERIVED | 1 | 0.47 ± 0.46, 13.7%, 80.8% | 0.47 ± 0.46, 13.7%, 80.8% | 0.47 ± 0.46, 13.7%, 80.8% | 0.17 | -/-/- | 11.4% / 15.7% | 3.82, -1.2% (-0.12) | 0 |

#### REAL 2019-2026, fills: same close (MOC emulation)

| Strategy | Label | Configs | 0 bp: Sharpe ± SE, CAGR, DD | 5 bp: Sharpe ± SE, CAGR, DD | 10 bp: Sharpe ± SE, CAGR, DD | Calmar @5 | DSR @0/5/10 | CAGR @SPY vol / @2x (5 bp) | Beta, alpha/yr (t) @5 | Trades/yr @5 |
|---|---|---|---|---|---|---|---|---|---|---|
| N residual_reversal (SPY + 30 large caps) | REAL | 37 | 0.42 ± 0.46, 11.2%, 21.1% | 0.28 ± 0.46, 8.2%, 25.3% | 0.21 ± 0.47, 6.6%, 22.5% | 0.32 | 0.12/0.06/0.02 | 7.8% / 8.3% | 0.86, -1.8% (-0.26) | 168 |
| N residual_reversal (SPY + 66 volatile large caps) | REAL | 37 | 0.67 ± 0.46, 18.7%, 19.8% | 0.58 ± 0.46, 16.4%, 23.2% | 0.50 ± 0.46, 14.1%, 26.5% | 0.71 | 0.27/0.18/0.08 | 13.6% / 20.2% | 1.01, 4.9% (0.65) | 150 |
| N lev_ibs_dip (QQQ -> TQQQ*) | REAL-DERIVED | 55 | 0.17 ± 0.46, 5.6%, 29.7% | 0.11 ± 0.46, 4.3%, 30.4% | 0.05 ± 0.46, 3.0%, 31.1% | 0.14 | 0.04/0.03/0.01 | 4.6% / 1.9% | 0.32, -0.5% (-0.06) | 12 |
| N lev_ibs_dip (SPY -> UPRO*) | REAL-DERIVED | 55 | 0.68 ± 0.46, 14.2%, 16.6% | 0.59 ± 0.46, 12.7%, 16.6% | 0.51 ± 0.46, 11.3%, 16.7% | 0.77 | 0.27/0.19/0.08 | 13.8% / 20.5% | 0.26, 6.8% (0.99) | 13 |
| N three_day_hl (SPY) | REAL | 13 | 0.34 ± 0.47, 6.1%, 5.5% | 0.11 ± 0.47, 4.7%, 5.8% | -0.27 ± 0.46, 2.5%, 6.2% | 0.81 | 0.09/0.03/0.00 | 4.7% / 2.0% | 0.11, -0.3% (-0.13) | 13 |
| N three_day_hl (QQQ -> TQQQ*) | REAL-DERIVED | 13 | 0.74 ± 0.46, 19.7%, 22.5% | 0.69 ± 0.46, 18.3%, 22.6% | 0.64 ± 0.46, 17.0%, 22.6% | 0.81 | 0.32/0.25/0.12 | 15.7% / 24.7% | 0.34, 12.1% (1.23) | 11 |
| N connors_rsi (SPY) | REAL | 17 | 0.32 ± 0.45, 7.2%, 16.4% | 0.20 ± 0.46, 5.8%, 17.2% | 0.13 ± 0.45, 5.0%, 18.7% | 0.34 | 0.08/0.04/0.01 | 6.3% / 5.3% | 0.36, -1.1% (-0.29) | 13 |
| N connors_rsi (QQQ -> TQQQ*) | REAL-DERIVED | 17 | 0.88 ± 0.42, 35.8%, 26.7% | 0.83 ± 0.42, 33.3%, 27.5% | 0.79 ± 0.43, 30.9%, 28.3% | 1.21 | 0.43/0.35/0.19 | 18.7% / 31.4% | 1.18, 21.0% (1.42) | 19 |
| N ibs_rotation (SPY QQQ EFA) | REAL | 37 | 1.01 ± 0.46, 14.0%, 13.7% | 0.77 ± 0.46, 11.5%, 14.5% | 0.51 ± 0.46, 8.8%, 15.4% | 0.79 | 0.55/0.31/0.08 | 17.3% / 28.2% | 0.30, 4.5% (1.25) | 58 |
| N ibs_rotation (SPY QQQ IWM DIA) | REAL | 37 | 0.88 ± 0.46, 12.3%, 11.9% | 0.59 ± 0.46, 9.4%, 12.5% | 0.52 ± 0.46, 8.7%, 13.1% | 0.75 | 0.43/0.19/0.08 | 13.7% / 20.5% | 0.26, 3.0% (0.82) | 68 |
| E ibs_reversion (SPY) | REAL | 37 | 0.98 ± 0.43, 14.7%, 9.4% | 0.82 ± 0.43, 13.0%, 10.9% | 0.60 ± 0.44, 10.4%, 11.0% | 1.20 | 0.52/0.34/0.10 | 18.4% / 30.8% | 0.37, 5.4% (1.38) | 23 |
| E ibs_reversion (TQQQ*) | REAL-DERIVED | 37 | 0.69 ± 0.45, 28.4%, 37.1% | 0.63 ± 0.45, 25.4%, 39.1% | 0.58 ± 0.45, 22.5%, 41.0% | 0.65 | 0.27/0.21/0.10 | 14.6% / 22.4% | 1.57, 14.0% (0.86) | 23 |
| E double_sevens (SPY) | REAL | 7 | 0.58 ± 0.47, 9.0%, 12.7% | 0.45 ± 0.47, 7.8%, 12.8% | 0.33 ± 0.47, 6.7%, 12.9% | 0.61 | 0.21/0.12/0.04 | 11.1% / 14.8% | 0.23, 1.7% (0.51) | 11 |
| E rsi2 (SPY) | REAL | 49 | 1.05 ± 0.44, 10.1%, 5.5% | 0.87 ± 0.45, 9.0%, 5.6% | 0.64 ± 0.45, 7.5%, 5.7% | 1.61 | 0.59/0.39/0.12 | 19.4% / 32.9% | 0.10, 3.8% (1.61) | 10 |
| E st_reversal (30 large caps) | REAL | 49 | 0.41 ± 0.46, 11.2%, 24.0% | 0.35 ± 0.46, 9.8%, 24.4% | 0.29 ± 0.46, 8.4%, 24.8% | 0.40 | 0.12/0.08/0.03 | 9.1% / 10.9% | 0.81, 0.2% (0.03) | 52 |
| E st_reversal (66 volatile large caps) | REAL | 49 | 0.66 ± 0.46, 19.5%, 24.1% | 0.62 ± 0.46, 18.2%, 24.3% | 0.58 ± 0.46, 17.0%, 24.8% | 0.75 | 0.26/0.21/0.10 | 14.3% / 21.6% | 1.02, 6.8% (0.78) | 100 |
| E lev_dip_buyer (QQQ -> TQQQ*) | REAL-DERIVED | 37 | 0.75 ± 0.46, 21.6%, 28.3% | 0.71 ± 0.46, 20.5%, 28.3% | 0.68 ± 0.46, 19.4%, 28.3% | 0.73 | 0.33/0.27/0.14 | 16.2% / 25.8% | 0.45, 13.6% (1.25) | 9 |
| E lev_dip_buyer (SPY -> UPRO*) | REAL-DERIVED | 37 | 0.78 ± 0.46, 15.0%, 18.2% | 0.74 ± 0.46, 14.3%, 18.3% | 0.70 ± 0.46, 13.7%, 18.4% | 0.78 | 0.35/0.28/0.15 | 16.6% / 26.7% | 0.21, 8.3% (1.34) | 6 |
| E daily_reversal (TQQQ* UPRO* TNA* TECL*) | REAL-DERIVED | 6 | 0.27 ± 0.46, 7.0%, 55.2% | 0.20 ± 0.46, 3.6%, 57.1% | 0.12 ± 0.46, 0.3%, 58.9% | 0.06 | 0.07/0.04/0.01 | 6.2% / 5.1% | 1.40, -4.1% (-0.25) | 32 |
| B SPY buy-and-hold | REAL | 1 | 0.52 ± 0.46, 12.3%, 24.5% | 0.52 ± 0.46, 12.3%, 24.5% | 0.52 ± 0.46, 12.3%, 24.5% | 0.50 | -/-/- | 12.3% / 17.3% | 1.00, 0.0% (nan) | 0 |
| B QQQ buy-and-hold | REAL | 1 | 0.50 ± 0.46, 13.9%, 34.8% | 0.50 ± 0.46, 13.9%, 34.8% | 0.50 ± 0.46, 13.9%, 34.8% | 0.40 | -/-/- | 11.9% / 16.7% | 1.27, 0.2% (0.07) | 0 |
| B UPRO buy-and-hold | REAL-DERIVED | 1 | 0.48 ± 0.46, 16.8%, 64.0% | 0.48 ± 0.46, 16.8%, 64.0% | 0.48 ± 0.46, 16.8%, 64.0% | 0.26 | -/-/- | 11.5% / 15.9% | 3.00, -1.9% (-864.27) | 0 |
| B TQQQ buy-and-hold | REAL-DERIVED | 1 | 0.47 ± 0.46, 13.7%, 80.8% | 0.47 ± 0.46, 13.7%, 80.8% | 0.47 ± 0.46, 13.7%, 80.8% | 0.17 | -/-/- | 11.4% / 15.7% | 3.82, -1.2% (-0.12) | 0 |


#### REAL closes 1995/1999-2026, fills: next close (flat bars)

| Strategy | Label | Configs | 0 bp: Sharpe ± SE, CAGR, DD | 5 bp: Sharpe ± SE, CAGR, DD | 10 bp: Sharpe ± SE, CAGR, DD | Calmar @5 | DSR @0/5/10 | CAGR @SPY vol / @2x (5 bp) | Beta, alpha/yr (t) @5 | Trades/yr @5 |
|---|---|---|---|---|---|---|---|---|---|---|
| N connors_rsi (SPY) | REAL | 17 | 0.31 ± 0.20, 3.8%, 21.4% | 0.20 ± 0.20, 3.0%, 22.4% | -0.01 ± 0.21, 1.4%, 27.6% | 0.13 | 0.14/0.05/0.00 | 3.9% / 2.6% | 0.14, -0.1% (-0.06) | 7 |
| N connors_rsi (QQQ -> TQQQ*) | REAL-DERIVED | 17 | 0.22 ± 0.21, 4.2%, 55.0% | 0.14 ± 0.21, 2.4%, 62.8% | 0.13 ± 0.21, 2.0%, 59.4% | 0.04 | 0.07/0.03/0.01 | 2.7% / 0.2% | 0.44, -1.3% (-0.28) | 9 |
| N connors_rsi (SPY -> UPRO*) | REAL-DERIVED | 17 | 0.30 ± 0.20, 6.2%, 57.6% | 0.25 ± 0.20, 4.9%, 58.9% | 0.21 ± 0.20, 4.0%, 60.2% | 0.08 | 0.13/0.08/0.03 | 4.7% / 4.2% | 0.45, 0.5% (0.13) | 8 |
| E rsi2 (SPY) | REAL | 49 | 0.43 ± 0.21, 5.2%, 30.0% | 0.24 ± 0.21, 3.5%, 30.4% | 0.11 ± 0.21, 2.3%, 31.0% | 0.12 | 0.32/0.08/0.01 | 4.5% / 3.3% | 0.23, -0.4% (-0.22) | 9 |
| E double_sevens (SPY) | REAL | 7 | 0.62 ± 0.22, 7.9%, 28.3% | 0.51 ± 0.21, 6.7%, 28.3% | 0.40 ± 0.21, 5.5%, 28.3% | 0.24 | 0.66/0.47/0.20 | 10.0% / 14.6% | 0.31, 2.0% (1.12) | 11 |
| E lev_dip_buyer (QQQ -> TQQQ*) | REAL-DERIVED | 37 | 0.68 ± 0.21, 17.5%, 42.2% | 0.61 ± 0.21, 15.5%, 42.9% | 0.57 ± 0.21, 14.3%, 43.5% | 0.36 | 0.76/0.64/0.48 | 11.9% / 18.8% | 0.51, 10.9% (2.07) | 10 |
| E lev_dip_buyer (SPY -> UPRO*) | REAL-DERIVED | 37 | 0.51 ± 0.22, 10.9%, 44.6% | 0.51 ± 0.22, 10.8%, 45.0% | 0.46 ± 0.21, 9.8%, 45.4% | 0.24 | 0.47/0.46/0.29 | 9.8% / 14.3% | 0.45, 6.2% (1.49) | 9 |
| B SPY buy-and-hold | REAL | 1 | 0.57 ± 0.21, 11.2%, 55.2% | 0.57 ± 0.21, 11.2%, 55.2% | 0.57 ± 0.21, 11.2%, 55.2% | 0.20 | -/-/- | 11.2% / 17.3% | 1.00, 0.0% (nan) | 0 |
| B QQQ buy-and-hold | REAL | 1 | 0.69 ± 0.21, 15.4%, 53.4% | 0.69 ± 0.21, 15.4%, 53.4% | 0.69 ± 0.21, 15.4%, 53.4% | 0.29 | -/-/- | 13.7% / 22.8% | 1.06, 3.7% (2.06) | 0 |
| B UPRO buy-and-hold | REAL-DERIVED | 1 | 0.54 ± 0.21, 17.2%, 95.6% | 0.54 ± 0.21, 17.2%, 95.6% | 0.54 ± 0.21, 17.2%, 95.6% | 0.18 | -/-/- | 10.4% / 15.8% | 3.00, -1.9% (-1670.65) | 0 |
| B TQQQ buy-and-hold | REAL-DERIVED | 1 | 0.67 ± 0.21, 26.7%, 94.6% | 0.67 ± 0.21, 26.7%, 94.6% | 0.67 ± 0.21, 26.7%, 94.6% | 0.28 | -/-/- | 13.1% / 21.5% | 3.18, 9.2% (1.71) | 0 |

#### REAL closes 1995/1999-2026, fills: same close (MOC emulation)

| Strategy | Label | Configs | 0 bp: Sharpe ± SE, CAGR, DD | 5 bp: Sharpe ± SE, CAGR, DD | 10 bp: Sharpe ± SE, CAGR, DD | Calmar @5 | DSR @0/5/10 | CAGR @SPY vol / @2x (5 bp) | Beta, alpha/yr (t) @5 | Trades/yr @5 |
|---|---|---|---|---|---|---|---|---|---|---|
| N connors_rsi (SPY) | REAL | 17 | 0.35 ± 0.21, 4.0%, 16.4% | 0.15 ± 0.21, 2.6%, 17.2% | 0.00 ± 0.21, 1.6%, 18.7% | 0.15 | 0.34/0.10/0.01 | 2.9% / 0.3% | 0.12, -0.3% (-0.25) | 8 |
| N connors_rsi (QQQ -> TQQQ*) | REAL-DERIVED | 17 | 0.77 ± 0.20, 21.5%, 38.7% | 0.72 ± 0.20, 20.0%, 38.9% | 0.68 ± 0.20, 18.6%, 39.7% | 0.51 | 0.95/0.94/0.86 | 14.4% / 24.5% | 0.64, 13.7% (2.56) | 12 |
| N connors_rsi (SPY -> UPRO*) | REAL-DERIVED | 17 | 0.34 ± 0.21, 6.8%, 44.8% | 0.22 ± 0.21, 4.1%, 45.8% | 0.16 ± 0.21, 2.9%, 46.8% | 0.09 | 0.32/0.17/0.07 | 4.1% / 2.8% | 0.40, 0.2% (0.05) | 9 |
| E rsi2 (SPY) | REAL | 49 | 0.75 ± 0.21, 6.6%, 11.2% | 0.60 ± 0.21, 5.6%, 12.3% | 0.31 ± 0.21, 4.1%, 36.4% | 0.45 | 0.93/0.81/0.24 | 11.8% / 18.7% | 0.12, 2.6% (2.07) | 10 |
| E double_sevens (SPY) | REAL | 7 | 0.63 ± 0.22, 7.7%, 30.4% | 0.52 ± 0.21, 6.6%, 30.5% | 0.41 ± 0.21, 5.5%, 30.5% | 0.22 | 0.81/0.68/0.40 | 10.1% / 14.8% | 0.29, 2.1% (1.21) | 11 |
| E lev_dip_buyer (QQQ -> TQQQ*) | REAL-DERIVED | 37 | 0.57 ± 0.21, 13.7%, 41.2% | 0.52 ± 0.21, 12.4%, 44.3% | 0.50 ± 0.21, 11.5%, 48.4% | 0.28 | 0.73/0.69/0.57 | 10.2% / 15.2% | 0.46, 8.3% (1.67) | 8 |
| E lev_dip_buyer (SPY -> UPRO*) | REAL-DERIVED | 37 | 0.64 ± 0.21, 13.5%, 38.3% | 0.54 ± 0.21, 10.8%, 42.2% | 0.49 ± 0.21, 9.9%, 43.5% | 0.26 | 0.83/0.71/0.56 | 10.4% / 15.7% | 0.37, 6.6% (1.72) | 8 |
| B SPY buy-and-hold | REAL | 1 | 0.57 ± 0.21, 11.2%, 55.2% | 0.57 ± 0.21, 11.2%, 55.2% | 0.57 ± 0.21, 11.2%, 55.2% | 0.20 | -/-/- | 11.2% / 17.3% | 1.00, 0.0% (nan) | 0 |
| B QQQ buy-and-hold | REAL | 1 | 0.69 ± 0.21, 15.4%, 53.4% | 0.69 ± 0.21, 15.4%, 53.4% | 0.69 ± 0.21, 15.4%, 53.4% | 0.29 | -/-/- | 13.7% / 22.8% | 1.06, 3.7% (2.06) | 0 |
| B UPRO buy-and-hold | REAL-DERIVED | 1 | 0.54 ± 0.21, 17.2%, 95.6% | 0.54 ± 0.21, 17.2%, 95.6% | 0.54 ± 0.21, 17.2%, 95.6% | 0.18 | -/-/- | 10.4% / 15.8% | 3.00, -1.9% (-1670.65) | 0 |
| B TQQQ buy-and-hold | REAL-DERIVED | 1 | 0.67 ± 0.21, 26.7%, 94.6% | 0.67 ± 0.21, 26.7%, 94.6% | 0.67 ± 0.21, 26.7%, 94.6% | 0.28 | -/-/- | 13.1% / 21.5% | 3.18, 9.2% (1.71) | 0 |

Long-study benchmarks are bought and held over the same OOS window. Per-fold picks are in out/reversion/ohlc.csv and long.csv.

## Decay by era (defaults, no selection; REAL SPY closes)

| Rule (defaults) | Fills | Slippage | Era | Days | Sharpe ± SE | CAGR | Max DD |
|---|---|---|---|---|---|---|---|
| rsi2 (SPY) | same close (MOC) | 0 bp | 1996-2008 (before Connors & Alvarez 2008) | 3273 | 0.98 ± 0.27 | 10.3% | 7.0% |
| rsi2 (SPY) | same close (MOC) | 0 bp | 2009-2018 | 2515 | 0.49 ± 0.33 | 3.5% | 14.7% |
| rsi2 (SPY) | same close (MOC) | 0 bp | 2019-2026 | 1938 | 1.02 ± 0.37 | 9.3% | 8.1% |
| double_sevens (SPY) | same close (MOC) | 0 bp | 1996-2008 (before Connors & Alvarez 2008) | 3273 | 0.78 ± 0.28 | 11.7% | 11.5% |
| double_sevens (SPY) | same close (MOC) | 0 bp | 2009-2018 | 2515 | 0.70 ± 0.32 | 7.2% | 15.3% |
| double_sevens (SPY) | same close (MOC) | 0 bp | 2019-2026 | 1938 | 0.62 ± 0.36 | 8.8% | 12.7% |
| connors_rsi (SPY) | same close (MOC) | 0 bp | 1996-2008 (before Connors & Alvarez 2008) | 3273 | 0.42 ± 0.27 | 5.5% | 7.5% |
| connors_rsi (SPY) | same close (MOC) | 0 bp | 2009-2018 | 2515 | 0.31 ± 0.33 | 1.6% | 14.5% |
| connors_rsi (SPY) | same close (MOC) | 0 bp | 2019-2026 | 1938 | 0.26 ± 0.37 | 4.0% | 9.0% |
| buy_hold (SPY) | same close (MOC) | 0 bp | 1996-2008 (before Connors & Alvarez 2008) | 3273 | 0.14 ± 0.28 | 4.6% | 50.8% |
| buy_hold (SPY) | same close (MOC) | 0 bp | 2009-2018 | 2515 | 0.79 ± 0.32 | 12.7% | 27.1% |
| buy_hold (SPY) | same close (MOC) | 0 bp | 2019-2026 | 1938 | 0.78 ± 0.36 | 17.3% | 33.7% |
| rsi2 (SPY) | same close (MOC) | 5 bp | 1996-2008 (before Connors & Alvarez 2008) | 3273 | 0.86 ± 0.27 | 9.5% | 7.1% |
| rsi2 (SPY) | same close (MOC) | 5 bp | 2009-2018 | 2515 | 0.37 ± 0.32 | 2.7% | 14.9% |
| rsi2 (SPY) | same close (MOC) | 5 bp | 2019-2026 | 1938 | 0.88 ± 0.36 | 8.3% | 8.2% |
| double_sevens (SPY) | same close (MOC) | 5 bp | 1996-2008 (before Connors & Alvarez 2008) | 3273 | 0.69 ± 0.28 | 10.7% | 11.5% |
| double_sevens (SPY) | same close (MOC) | 5 bp | 2009-2018 | 2515 | 0.59 ± 0.32 | 6.0% | 15.6% |
| double_sevens (SPY) | same close (MOC) | 5 bp | 2019-2026 | 1938 | 0.52 ± 0.36 | 7.7% | 12.8% |
| connors_rsi (SPY) | same close (MOC) | 5 bp | 1996-2008 (before Connors & Alvarez 2008) | 3273 | 0.37 ± 0.27 | 5.3% | 7.6% |
| connors_rsi (SPY) | same close (MOC) | 5 bp | 2009-2018 | 2515 | 0.24 ± 0.33 | 1.4% | 14.8% |
| connors_rsi (SPY) | same close (MOC) | 5 bp | 2019-2026 | 1938 | 0.20 ± 0.37 | 3.7% | 9.4% |
| buy_hold (SPY) | same close (MOC) | 5 bp | 1996-2008 (before Connors & Alvarez 2008) | 3273 | 0.14 ± 0.28 | 4.6% | 50.8% |
| buy_hold (SPY) | same close (MOC) | 5 bp | 2009-2018 | 2515 | 0.79 ± 0.32 | 12.7% | 27.1% |
| buy_hold (SPY) | same close (MOC) | 5 bp | 2019-2026 | 1938 | 0.78 ± 0.36 | 17.2% | 33.7% |
| rsi2 (SPY) | next close | 0 bp | 1996-2008 (before Connors & Alvarez 2008) | 3273 | 0.73 ± 0.28 | 8.4% | 6.3% |
| rsi2 (SPY) | next close | 0 bp | 2009-2018 | 2515 | 0.43 ± 0.32 | 3.2% | 15.0% |
| rsi2 (SPY) | next close | 0 bp | 2019-2026 | 1938 | 0.86 ± 0.37 | 8.3% | 6.9% |
| double_sevens (SPY) | next close | 0 bp | 1996-2008 (before Connors & Alvarez 2008) | 3273 | 0.99 ± 0.27 | 13.7% | 12.1% |
| double_sevens (SPY) | next close | 0 bp | 2009-2018 | 2515 | 0.72 ± 0.32 | 7.3% | 17.1% |
| double_sevens (SPY) | next close | 0 bp | 2019-2026 | 1938 | 0.55 ± 0.36 | 8.1% | 11.6% |
| connors_rsi (SPY) | next close | 0 bp | 1996-2008 (before Connors & Alvarez 2008) | 3273 | 0.26 ± 0.28 | 4.7% | 5.7% |
| connors_rsi (SPY) | next close | 0 bp | 2009-2018 | 2515 | 0.03 ± 0.32 | 0.4% | 19.3% |
| connors_rsi (SPY) | next close | 0 bp | 2019-2026 | 1938 | 0.20 ± 0.36 | 3.7% | 9.1% |
| buy_hold (SPY) | next close | 0 bp | 1996-2008 (before Connors & Alvarez 2008) | 3273 | 0.14 ± 0.28 | 4.6% | 50.8% |
| buy_hold (SPY) | next close | 0 bp | 2009-2018 | 2515 | 0.79 ± 0.32 | 12.7% | 27.1% |
| buy_hold (SPY) | next close | 0 bp | 2019-2026 | 1938 | 0.79 ± 0.36 | 17.6% | 33.7% |
| rsi2 (SPY) | next close | 5 bp | 1996-2008 (before Connors & Alvarez 2008) | 3273 | 0.61 ± 0.28 | 7.6% | 6.4% |
| rsi2 (SPY) | next close | 5 bp | 2009-2018 | 2515 | 0.32 ± 0.32 | 2.4% | 15.1% |
| rsi2 (SPY) | next close | 5 bp | 2019-2026 | 1938 | 0.72 ± 0.36 | 7.3% | 7.0% |
| double_sevens (SPY) | next close | 5 bp | 1996-2008 (before Connors & Alvarez 2008) | 3273 | 0.89 ± 0.27 | 12.6% | 12.4% |
| double_sevens (SPY) | next close | 5 bp | 2009-2018 | 2515 | 0.61 ± 0.32 | 6.1% | 17.3% |
| double_sevens (SPY) | next close | 5 bp | 2019-2026 | 1938 | 0.45 ± 0.36 | 7.1% | 11.8% |
| connors_rsi (SPY) | next close | 5 bp | 1996-2008 (before Connors & Alvarez 2008) | 3273 | 0.21 ± 0.28 | 4.5% | 5.7% |
| connors_rsi (SPY) | next close | 5 bp | 2009-2018 | 2515 | -0.03 ± 0.32 | 0.1% | 19.7% |
| connors_rsi (SPY) | next close | 5 bp | 2019-2026 | 1938 | 0.13 ± 0.36 | 3.4% | 9.7% |
| buy_hold (SPY) | next close | 5 bp | 1996-2008 (before Connors & Alvarez 2008) | 3273 | 0.14 ± 0.28 | 4.6% | 50.8% |
| buy_hold (SPY) | next close | 5 bp | 2009-2018 | 2515 | 0.79 ± 0.32 | 12.7% | 27.1% |
| buy_hold (SPY) | next close | 5 bp | 2019-2026 | 1938 | 0.79 ± 0.36 | 17.6% | 33.7% |

## Synthetic null test (SYNTHETIC, 5 bp, next open)


### Synthetic seed 1, next-open fills, slippage 5 bp, OOS 2054-03-17 .. 2066-11-18 (synthetic calendar), trials 534

| Strategy | Label | Configs | OOS Sharpe ± SE | CAGR | Vol | Max DD | Calmar | DSR (all trials) | CAGR @ SPY vol | CAGR @ 2x SPY vol | Trades/yr | Beta to SPY | Alpha/yr (t) | Default Sharpe / CAGR / DD |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| N residual_reversal (SPY + 30 large caps) | SYNTHETIC | 37 | 0.46 ± 0.28 | 12.1% | 30.7% | 41.6% | 0.29 | 0.18 | 10.8% | 13.3% | 56 | 1.00 | 14.0% (2.76) | 0.38 / 9.5% / 54.6% |
| N lev_ibs_dip (QQQ -> TQQQ*) | SYNTHETIC | 55 | -0.42 ± 0.27 | -10.9% | 23.7% | 82.2% | -0.13 | 0.00 | -11.3% | -28.4% | 10 | 0.32 | -10.0% (-1.61) | -0.22 / -9.6% / 81.5% |
| N lev_ibs_dip (SPY -> UPRO*) | SYNTHETIC | 55 | -0.11 ± 0.28 | -2.1% | 18.8% | 58.3% | -0.04 | 0.00 | -4.0% | -14.9% | 10 | 0.23 | -2.1% (-0.42) | -0.13 / -5.6% / 83.6% |
| N three_day_hl (SPY) | SYNTHETIC | 13 | -0.12 ± 0.28 | 1.0% | 5.6% | 15.4% | 0.06 | 0.00 | -4.2% | -15.3% | 6 | 0.06 | -0.7% (-0.44) | -0.09 / 1.3% / 8.2% |
| N three_day_hl (QQQ -> TQQQ*) | SYNTHETIC | 13 | -0.17 ± 0.28 | -2.1% | 15.6% | 51.6% | -0.04 | 0.00 | -5.4% | -17.5% | 4 | 0.13 | -2.7% (-0.63) | -0.27 / -5.2% / 73.4% |
| N connors_rsi (SPY) | SYNTHETIC | 17 | -0.39 ± 0.27 | -1.9% | 8.4% | 38.9% | -0.05 | 0.00 | -10.7% | -27.0% | 10 | 0.13 | -3.3% (-1.55) | 0.08 / 2.1% / 9.1% |
| N connors_rsi (QQQ -> TQQQ*) | SYNTHETIC | 17 | -0.14 ± 0.27 | -2.2% | 17.1% | 60.8% | -0.04 | 0.00 | -4.8% | -17.0% | 5 | 0.17 | -2.5% (-0.53) | -0.03 / 0.4% / 46.3% |
| N ibs_rotation (SPY QQQ EFA) | SYNTHETIC | 37 | -0.55 ± 0.28 | -5.2% | 11.4% | 53.2% | -0.10 | 0.00 | -14.0% | -31.9% | 82 | 0.29 | -6.2% (-2.50) | -0.48 / -3.1% / 38.4% |
| N ibs_rotation (SPY QQQ IWM DIA) | SYNTHETIC | 37 | -0.21 ± 0.27 | -1.9% | 13.2% | 36.4% | -0.05 | 0.00 | -6.4% | -19.5% | 78 | 0.35 | -2.8% (-1.01) | -0.41 / -3.3% / 37.1% |
| E ibs_reversion (SPY) | SYNTHETIC | 37 | -0.07 ± 0.28 | -0.4% | 14.6% | 36.9% | -0.01 | 0.00 | -3.1% | -13.3% | 25 | 0.39 | -1.1% (-0.35) | -0.17 / -0.3% / 28.9% |
| E ibs_reversion (TQQQ*) | SYNTHETIC | 37 | -0.16 ± 0.28 | -6.6% | 28.0% | 85.5% | -0.08 | 0.00 | -5.2% | -17.1% | 13 | 0.40 | -4.5% (-0.62) | -0.46 / -17.6% / 92.8% |
| E double_sevens (SPY) | SYNTHETIC | 7 | -0.37 ± 0.28 | -3.8% | 12.9% | 52.0% | -0.07 | 0.00 | -10.0% | -25.4% | 9 | 0.29 | -4.7% (-1.59) | -0.33 / -3.6% / 55.4% |
| E rsi2 (SPY) | SYNTHETIC | 49 | 0.01 ± 0.28 | 1.8% | 5.9% | 13.8% | 0.13 | 0.01 | -0.8% | -9.0% | 7 | 0.07 | 0.1% (0.05) | 0.14 / 2.5% / 13.3% |
| E st_reversal (30 large caps) | SYNTHETIC | 49 | -0.04 ± 0.28 | -4.4% | 31.1% | 67.2% | -0.07 | 0.00 | -2.3% | -12.0% | 75 | 1.03 | -1.3% (-0.27) | 0.16 / 1.5% / 63.1% |
| E lev_dip_buyer (QQQ -> TQQQ*) | SYNTHETIC | 37 | -0.27 ± 0.28 | -6.7% | 22.1% | 67.3% | -0.10 | 0.00 | -7.8% | -21.6% | 5 | 0.26 | -6.0% (-1.03) | -0.13 / -3.8% / 67.0% |
| E lev_dip_buyer (SPY -> UPRO*) | SYNTHETIC | 37 | -0.00 ± 0.28 | -0.3% | 19.9% | 53.3% | -0.01 | 0.00 | -1.4% | -10.4% | 5 | 0.23 | -0.1% (-0.02) | 0.25 / 5.0% / 49.9% |
| B SPY buy-and-hold | SYNTHETIC | 1 | 0.00 ± 0.28 | -1.3% | 24.5% | 62.6% | -0.02 | - | -1.3% | -10.2% | 0 | 1.00 | 0.0% (-) | 0.00 / -1.3% / 62.6% |
| B QQQ buy-and-hold | SYNTHETIC | 1 | 0.01 ± 0.28 | -1.4% | 25.8% | 62.4% | -0.02 | - | -1.1% | -9.8% | 0 | 1.02 | 0.2% (0.10) | 0.01 / -1.4% / 62.4% |
| B UPRO buy-and-hold | SYNTHETIC | 1 | -0.01 ± 0.28 | -24.2% | 73.5% | 98.5% | -0.25 | - | -1.6% | -10.7% | 0 | 3.00 | -0.9% (-1889.94) | -0.01 / -24.2% / 98.5% |
| B TQQQ buy-and-hold | SYNTHETIC | 1 | -0.01 ± 0.28 | -26.1% | 77.5% | 99.0% | -0.26 | - | -1.4% | -10.4% | 0 | 3.06 | -0.4% (-0.08) | -0.01 / -26.1% / 99.0% |

### Synthetic seed 2, next-open fills, slippage 5 bp, OOS 2054-03-17 .. 2066-11-18 (synthetic calendar), trials 534

| Strategy | Label | Configs | OOS Sharpe ± SE | CAGR | Vol | Max DD | Calmar | DSR (all trials) | CAGR @ SPY vol | CAGR @ 2x SPY vol | Trades/yr | Beta to SPY | Alpha/yr (t) | Default Sharpe / CAGR / DD |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| N residual_reversal (SPY + 30 large caps) | SYNTHETIC | 37 | 0.32 ± 0.28 | 7.2% | 30.2% | 61.5% | 0.12 | 0.04 | 7.0% | 5.6% | 55 | 1.02 | 10.6% (2.22) | 0.29 / 6.5% / 74.6% |
| N lev_ibs_dip (QQQ -> TQQQ*) | SYNTHETIC | 55 | -0.18 ± 0.27 | -6.1% | 25.5% | 78.0% | -0.08 | 0.00 | -5.7% | -18.1% | 14 | 0.39 | -4.2% (-0.64) | -0.25 / -9.0% / 76.6% |
| N lev_ibs_dip (SPY -> UPRO*) | SYNTHETIC | 55 | -0.57 ± 0.27 | -12.1% | 20.9% | 86.2% | -0.14 | 0.00 | -14.6% | -32.9% | 10 | 0.27 | -11.8% (-2.15) | -0.15 / -5.0% / 71.8% |
| N three_day_hl (SPY) | SYNTHETIC | 13 | -0.03 ± 0.28 | 1.4% | 6.4% | 13.3% | 0.11 | 0.00 | -2.1% | -12.4% | 5 | 0.07 | -0.1% (-0.07) | -0.06 / 1.4% / 12.3% |
| N three_day_hl (QQQ -> TQQQ*) | SYNTHETIC | 13 | 0.51 ± 0.27 | 10.6% | 19.2% | 29.8% | 0.36 | 0.13 | 12.3% | 16.4% | 5 | 0.20 | 10.0% (1.95) | 0.31 / 5.8% / 27.3% |
| N connors_rsi (SPY) | SYNTHETIC | 17 | 0.30 ± 0.27 | 2.9% | 3.7% | 7.3% | 0.40 | 0.03 | 6.6% | 4.9% | 2 | 0.03 | 1.1% (1.13) | 0.52 / 3.6% / 5.9% |
| N connors_rsi (QQQ -> TQQQ*) | SYNTHETIC | 17 | -0.54 ± 0.27 | -15.1% | 25.9% | 87.7% | -0.17 | 0.00 | -14.0% | -32.2% | 6 | 0.38 | -13.7% (-2.05) | -0.30 / -1.8% / 41.3% |
| N ibs_rotation (SPY QQQ EFA) | SYNTHETIC | 37 | -0.31 ± 0.27 | -3.1% | 12.9% | 46.8% | -0.07 | 0.00 | -8.6% | -23.4% | 44 | 0.33 | -3.6% (-1.29) | -0.78 / -5.5% / 57.1% |
| N ibs_rotation (SPY QQQ IWM DIA) | SYNTHETIC | 37 | -0.28 ± 0.27 | -3.5% | 14.6% | 48.8% | -0.07 | 0.00 | -8.0% | -22.1% | 50 | 0.38 | -3.7% (-1.18) | -0.56 / -5.0% / 54.8% |
| E ibs_reversion (SPY) | SYNTHETIC | 37 | -0.28 ± 0.28 | -1.0% | 8.4% | 34.7% | -0.03 | 0.00 | -7.9% | -21.8% | 13 | 0.13 | -2.2% (-1.02) | -0.33 / -1.7% / 35.9% |
| E ibs_reversion (TQQQ*) | SYNTHETIC | 37 | -0.29 ± 0.27 | -18.6% | 42.3% | 96.6% | -0.19 | 0.00 | -8.3% | -22.8% | 23 | 1.03 | -11.3% (-1.20) | -0.24 / -10.9% / 87.5% |
| E double_sevens (SPY) | SYNTHETIC | 7 | -0.35 ± 0.28 | -2.7% | 10.9% | 40.9% | -0.07 | 0.00 | -9.6% | -24.7% | 7 | 0.21 | -3.6% (-1.35) | -0.50 / -5.0% / 52.0% |
| E rsi2 (SPY) | SYNTHETIC | 49 | -0.23 ± 0.28 | 0.2% | 6.0% | 28.1% | 0.01 | 0.00 | -7.0% | -20.2% | 4 | 0.06 | -1.3% (-0.84) | -0.17 / 0.5% / 19.3% |
| E st_reversal (30 large caps) | SYNTHETIC | 49 | 0.23 ± 0.28 | 4.0% | 32.9% | 76.6% | 0.05 | 0.02 | 4.5% | 0.9% | 47 | 1.10 | 8.5% (1.61) | -0.06 / -5.5% / 86.6% |
| E lev_dip_buyer (QQQ -> TQQQ*) | SYNTHETIC | 37 | 0.02 ± 0.28 | -0.8% | 24.4% | 63.8% | -0.01 | 0.00 | -0.8% | -9.7% | 5 | 0.31 | 0.8% (0.13) | -0.07 / -1.4% / 55.5% |
| E lev_dip_buyer (SPY -> UPRO*) | SYNTHETIC | 37 | -0.19 ± 0.27 | -5.1% | 22.6% | 58.6% | -0.09 | 0.00 | -5.9% | -18.7% | 5 | 0.30 | -3.9% (-0.67) | 0.08 / 1.6% / 40.0% |
| B SPY buy-and-hold | SYNTHETIC | 1 | -0.04 ± 0.28 | -2.3% | 24.4% | 65.9% | -0.03 | - | -2.3% | -11.9% | 0 | 1.00 | 0.0% (-) | -0.04 / -2.3% / 65.9% |
| B QQQ buy-and-hold | SYNTHETIC | 1 | 0.02 ± 0.28 | -1.2% | 25.7% | 60.3% | -0.02 | - | -0.9% | -9.3% | 0 | 1.02 | 1.4% (0.78) | 0.02 / -1.2% / 60.3% |
| B UPRO buy-and-hold | SYNTHETIC | 1 | -0.05 ± 0.28 | -26.3% | 73.1% | 99.0% | -0.27 | - | -2.6% | -12.5% | 0 | 3.00 | -0.9% (-1884.35) | -0.05 / -26.3% / 99.0% |
| B TQQQ buy-and-hold | SYNTHETIC | 1 | 0.00 ± 0.28 | -25.4% | 77.1% | 98.8% | -0.26 | - | -1.2% | -9.9% | 0 | 3.06 | 3.2% (0.60) | 0.00 / -25.4% / 98.8% |

### Synthetic seed 3, next-open fills, slippage 5 bp, OOS 2054-03-17 .. 2066-11-18 (synthetic calendar), trials 534

| Strategy | Label | Configs | OOS Sharpe ± SE | CAGR | Vol | Max DD | Calmar | DSR (all trials) | CAGR @ SPY vol | CAGR @ 2x SPY vol | Trades/yr | Beta to SPY | Alpha/yr (t) | Default Sharpe / CAGR / DD |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| N residual_reversal (SPY + 30 large caps) | SYNTHETIC | 37 | 0.06 ± 0.28 | -1.1% | 30.0% | 76.3% | -0.01 | 0.02 | 0.2% | -7.3% | 63 | 0.98 | 1.1% (0.21) | 0.25 / 4.8% / 73.1% |
| N lev_ibs_dip (QQQ -> TQQQ*) | SYNTHETIC | 55 | -0.01 ± 0.28 | -2.1% | 26.6% | 71.9% | -0.03 | 0.01 | -1.5% | -11.3% | 16 | 0.40 | -0.4% (-0.06) | 0.08 / -0.3% / 67.7% |
| N lev_ibs_dip (SPY -> UPRO*) | SYNTHETIC | 55 | -0.28 ± 0.28 | -8.9% | 26.0% | 71.9% | -0.12 | 0.00 | -8.0% | -22.0% | 20 | 0.44 | -7.6% (-1.17) | -0.07 / -3.8% / 55.7% |
| N three_day_hl (SPY) | SYNTHETIC | 13 | -0.16 ± 0.27 | 0.2% | 7.7% | 32.3% | 0.01 | 0.00 | -5.4% | -19.3% | 6 | 0.11 | -1.3% (-0.66) | -0.33 / -0.6% / 36.8% |
| N three_day_hl (QQQ -> TQQQ*) | SYNTHETIC | 13 | -0.05 ± 0.27 | -2.6% | 24.0% | 71.5% | -0.04 | 0.01 | -2.7% | -14.1% | 8 | 0.33 | -1.5% (-0.23) | -0.21 / -4.6% / 75.4% |
| N connors_rsi (SPY) | SYNTHETIC | 17 | -0.25 ± 0.28 | -1.1% | 9.6% | 26.7% | -0.04 | 0.00 | -7.2% | -20.3% | 9 | 0.17 | -2.5% (-1.04) | -0.33 / 0.5% / 10.8% |
| N connors_rsi (QQQ -> TQQQ*) | SYNTHETIC | 17 | 0.13 ± 0.27 | 2.1% | 25.2% | 44.2% | 0.05 | 0.04 | 2.2% | -3.3% | 8 | 0.36 | 3.1% (0.47) | -0.03 / 0.8% / 27.6% |
| N ibs_rotation (SPY QQQ EFA) | SYNTHETIC | 37 | -0.26 ± 0.28 | -0.6% | 7.7% | 25.7% | -0.02 | 0.00 | -7.6% | -21.1% | 77 | 0.20 | -2.2% (-1.32) | 0.07 / 2.1% / 17.3% |
| N ibs_rotation (SPY QQQ IWM DIA) | SYNTHETIC | 37 | -0.48 ± 0.27 | -5.9% | 13.9% | 60.3% | -0.10 | 0.00 | -12.6% | -29.8% | 71 | 0.38 | -6.9% (-2.44) | -0.18 / -0.8% / 35.3% |
| E ibs_reversion (SPY) | SYNTHETIC | 37 | -0.50 ± 0.28 | -5.5% | 12.7% | 57.4% | -0.10 | 0.00 | -13.0% | -30.2% | 25 | 0.31 | -6.6% (-2.34) | -0.11 / -0.1% / 30.5% |
| E ibs_reversion (TQQQ*) | SYNTHETIC | 37 | -0.17 ± 0.28 | -13.0% | 40.2% | 95.4% | -0.14 | 0.00 | -5.5% | -17.7% | 18 | 0.91 | -7.6% (-0.82) | 0.34 / 7.9% / 65.3% |
| E double_sevens (SPY) | SYNTHETIC | 7 | -0.06 ± 0.28 | 0.4% | 11.7% | 32.3% | 0.01 | 0.01 | -2.8% | -13.2% | 9 | 0.24 | -0.9% (-0.31) | 0.07 / 1.9% / 31.8% |
| E rsi2 (SPY) | SYNTHETIC | 49 | -0.34 ± 0.26 | -1.3% | 8.0% | 38.4% | -0.03 | 0.00 | -9.6% | -26.1% | 6 | 0.11 | -2.8% (-1.36) | -0.19 / -0.1% / 31.3% |
| E st_reversal (30 large caps) | SYNTHETIC | 49 | 0.03 ± 0.28 | -2.5% | 32.4% | 79.8% | -0.03 | 0.02 | -0.5% | -8.5% | 62 | 1.08 | 0.3% (0.06) | 0.15 / 1.4% / 80.7% |
| E lev_dip_buyer (QQQ -> TQQQ*) | SYNTHETIC | 37 | -0.33 ± 0.26 | -8.6% | 23.1% | 81.2% | -0.11 | 0.00 | -9.3% | -25.7% | 6 | 0.30 | -7.8% (-1.29) | -0.13 / -4.8% / 70.9% |
| E lev_dip_buyer (SPY -> UPRO*) | SYNTHETIC | 37 | 0.01 ± 0.28 | -1.9% | 26.7% | 73.0% | -0.03 | 0.01 | -1.2% | -11.1% | 7 | 0.42 | -0.1% (-0.02) | -0.14 / -4.6% / 76.8% |
| B SPY buy-and-hold | SYNTHETIC | 1 | 0.03 ± 0.28 | -0.6% | 24.3% | 66.9% | -0.01 | - | -0.6% | -8.8% | 0 | 1.00 | 0.0% (-) | 0.03 / -0.6% / 66.9% |
| B QQQ buy-and-hold | SYNTHETIC | 1 | 0.11 ± 0.28 | 1.3% | 25.6% | 64.3% | 0.02 | - | 1.4% | -5.0% | 0 | 1.02 | 2.0% (1.16) | 0.11 / 1.3% / 64.3% |
| B UPRO buy-and-hold | SYNTHETIC | 1 | 0.01 ± 0.28 | -22.2% | 73.0% | 98.4% | -0.23 | - | -0.9% | -9.4% | 0 | 3.00 | -0.9% (-1864.21) | 0.01 / -22.2% / 98.4% |
| B TQQQ buy-and-hold | SYNTHETIC | 1 | 0.09 ± 0.28 | -19.4% | 76.7% | 97.9% | -0.20 | - | 1.1% | -5.6% | 0 | 3.05 | 5.2% (0.98) | 0.09 / -19.4% / 97.9% |

## Caveats

- **One regime.** The 2022-26 OHLC OOS window has 4.6 years and about 1 SE of Sharpe (±0.46). No difference between rules or vs SPY in that window is significant. Use the long 2003-26 study for anything that only needs closes.
- **Fill model decides the answer.** MOC emulation is an upper bound: close fills with no imbalance or auction cost. Next-close fills on flat bars are a lower bound. The engine's next-open fills sit between them for daily rules but give up the overnight gap, and the split table shows that is where most of the IBS edge lives. Making these rules work in the app needs a fill-at-close (MOC) option. That is an engine change and was not made here.
- **Levered funds are derived (REAL-DERIVED).** They track k × the index daily with fees and financing. They miss tracking error, real intraday paths and closure risk, and they are not real fund prices before each fund's launch.
- **Survivorship.** Both large-cap lists are today's names, so `residual_reversal` and `st_reversal` on them are optimistic. The 66-name set also holds more volatile, later-successful names.
- **Not the paper's portfolio.** Blitz et al. run a long-short, industry-neutral portfolio with 36-month FF3 residuals and monthly rebalancing. `residual_reversal` is long-only, uses a single market factor with a 252-day beta and has no industry adjustment, so most of its return is beta (≈1.0).
- **Decay.** Defaults with no fitting: rsi2 on SPY fell from 0.98 (1996-2008) to 0.49 (2009-18), then rose back to 1.02 (2019-26). double_sevens slid from 0.78 to 0.70 to 0.62, and connors_rsi on SPY from 0.42 to 0.31 to 0.26. This fits the published finding that these edges shrank after 2008 and 2015 but did not vanish. The revival after 2019 is one regime with large SEs.
- **Selection.** Each fold picks one config by in-sample Sharpe. DSR deflates by all trials in the study, so it is harsh on a study with many specs. Some defaults beat the walk-forward pick; for example, the 30-cap `residual_reversal` defaults give 0.67 at 0 bp vs 0.32 for the pick. That is a sign of noise in the selection.
- **Costs** are slippage per side only, with no commission, borrow or tax. Trade counts per year are in the tables: `residual_reversal` makes about 150 single-name trades a year, so 10 bp is a real cost.
- `ibs_rotation` defaults to SPY, QQQ and EFA, not DIA and IWM. That choice keeps the test market's seeds, and with them the pinned baseline tests, unchanged. The 4-fund SPY/QQQ/IWM/DIA list was tested above as a variant.

## Sources

- Blitz, Huij, Lansdorp, Verbeek, "Short-Term Residual Reversal" (2013, J. Financial Markets 16(3)): FF3 residual over 36 months, scaled by residual vol. Residual reversal earns 1.34%/month (t 11.2) vs 0.97% conventional, 1929-2008. For the 100 largest names after 1990: 0.83% gross, 0.62% net with a skip day, vs 0.31% conventional. Turnover is about 165%/month and break-even about 50 bp round trip. https://www.efmaefm.org/0EFMSYMPOSIUM/2012/papers/017_update.pdf , https://ideas.repec.org/a/eee/finmar/v16y2013i3p477-504.html , https://robeco.com/en-int/insights/2011/11/short-term-residual-reversal
- Da, Liu, Schaumburg, "A Closer Look at the Short-Term Return Reversal" (NY Fed SR 513, 2011): the residual part of reversal gives about 3× the risk-adjusted return, 1982-2009. https://www.newyorkfed.org/research/staff_reports/sr513.html
- Lou, Polk, Skouras, "A Tug of War: Overnight Versus Intraday Expected Returns" (2019): the short-term reversal alpha is overnight +0.93%/month (t 4.28) and intraday -1.05%/month, 1993-2013. https://personal.lse.ac.uk/polk/research/TugOfWar.pdf
- Alpha Architect, "Trading costs wipe out the overnight return anomaly" (2020): SPY overnight earns +717% gross but -32% net of spread. https://alphaarchitect.com/2020/06/16/trading-costs-wipe-out-the-overnight-return-anomaly/
- Kinlay on IBS (citing Pagonidis): the next day returns +0.35% after IBS<0.2 and -0.13% after IBS>0.8. SPY/EWS IBS returns turned negative in 2015-16; walk-forward efficiency is about 55%. https://jonathankinlay.com/?p=2199
- Pandey & Joshi, IBS out-of-sample study (2023): https://arxiv.org/abs/2306.12434v1
- CXO Advisory, out-of-sample tests of bullish-regime 2-day RSI signals: mixed out-of-sample; SPY 0.69%/trade, 83% wins 2007-09. https://www.cxoadvisory.com/technical-trading/out-of-sample-tests-of-bullish-regime-2-day-rsi-signals
- StockCharts, ConnorsRSI definition (RSI3, streak RSI2, 100-day percent rank): https://chartschool.stockcharts.com/table-of-contents/technical-indicators-and-overlays/technical-indicators/connorsrsi
- Connors 3-day high/low method (paywalled; rule taken from the public description): https://quantifiedstrategies.substack.com/p/larry-connors-3-day-highlow-method
- Nagel, "Evaporating Liquidity" (NBER w17653, 2012): reversal returns are pay for providing liquidity and rise with the VIX. https://www.nber.org/papers/W17653
- McLean & Pontiff, "Does Academic Research Destroy Stock Return Predictability?" (J. Finance 2016): returns fall about 32% after publication. https://econpapers.repec.org/RePEc:bla:jfinan:v:71:y:2016:i:1:p:5-32
- Dorsey Wright, leveraged fund study (2026): https://dorseywright.nasdaq.com/research/bigwire/2026/02/09/02-09-2026/leverage-fund-study-the-good-the-bad-and-the-ugly
