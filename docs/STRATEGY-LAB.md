# Strategy lab

Walk-forward research over the whole `bm-backtest` catalog: every single-symbol equity and options strategy on 37 tickers, every multi-asset strategy on a basket per universe, with the parameters min-maxed in-sample and **scored only on data the optimiser never saw**. Everything here is reproducible from `docs/lab/*.csv`.

**Read this first**

- All numbers are out-of-sample (OOS) unless a column says otherwise, after costs, over the same calendar windows as buy-and-hold (B&H) of the same symbol.
- **Options results use synthetic prices** (Black-Scholes with a vol model: 0.9 x `^VIX` for SPY, 1.1 x 20-day realised vol for everything else, plus a fixed skew). There are no free historical option chains. They are marked † in every table. Treat them as hypotheses to check against the live chain, never as evidence of an edge.
- Today's tickers only: the universes are survivors and winners (NVDA, META, MSTR, MU...). B&H on them is flattered, and so is anything that stays long them.
- Paper money only. Nothing in this lab has a real-money path.

## Headline findings

Medians across all 37 single symbols (`docs/lab/summary.md` has the full table; per-universe tables follow below).

| Finding | OOS evidence |
|---|---|
| **1. `vol_target` is the only real-price strategy that keeps B&H-class risk-adjusted return while halving the drawdown.** | Median Sharpe 0.55 vs B&H 0.57; median max drawdown 30.0% vs 66.4%; median Calmar 0.30 vs 0.22; beats B&H Calmar on 24 of 37 symbols (Sharpe on 15 of 37). Cost: lower CAGR (9.7% vs 14.5%). |
| **2. `donchian` is crash insurance, not alpha.** | Median max drawdown 16.4% vs 66.4%, Calmar 0.25 vs 0.22 (beats B&H Calmar on 22 of 37), but Sharpe 0.29 vs 0.57 and CAGR 4.7% vs 14.5%. Worth it only where the drawdown matters more than the return (MSTR: DD 47.5% vs 89.3%, Sharpe 0.52 vs 0.45). |
| **3. † `cash_secured_put` (15-delta, 14-30 DTE) is the one options idea that beats B&H on risk-adjusted terms across the board, in the model.** | Median Sharpe 0.71 vs 0.54, Calmar 0.45 vs 0.22, max drawdown 29.2% vs 61.8%; beats B&H Sharpe on 24 of 36 and Calmar on 27 of 36. SPY, the only symbol priced from real VIX: Sharpe 0.77 vs 0.53, CAGR 7.7% vs 10.5%, DD 29.8% vs 55.2%. The non-SPY symbols price off 1.1 x realised vol, a built-in volatility risk premium, so they overstate it. It gives up upside (median CAGR 9.9% vs 14.5%). |
| **4. Grid-searching parameters adds almost nothing out of sample. Keep the catalog defaults.** | The walk-forward pick beat the untouched default parameters on only 19/37 (golden_cross), 21/37 (turn_of_month), 15/37 (donchian), 14/37 (rsi2), 13/37 (macd), 17/37 (vol_target) symbols. Best in-sample Sharpe to OOS fold Sharpe (median): rsi2 1.03 to 0.31, bollinger 1.00 to 0.17, golden_cross 0.77 to 0.34, donchian 0.69 to 0.17. |
| **5. Short-premium spreads lose money after costs; hedged stock (collar, protective put) is dead weight.** | † `iron_condor` median Sharpe -1.12 and † `bull_put_spread` -0.94 (0/36 beat B&H Sharpe; median CAGR -0.6% and +0.7%, no better than cash). † `collar` 0.11 and † `protective_put` 0.27 vs B&H 0.54, 0/36 beat B&H Sharpe. |

Also notable: on the speculative names trend filters do help a little (`macd` MSTR OOS CAGR 27.8% vs 11.6% B&H, Sharpe 0.74 vs 0.45, max DD 59.8% vs 89.3%), `turn_of_month` and `sell_in_may` have no stable edge, and no strategy beat B&H Sharpe on a majority of symbols except the † put-writing one.

## How to rerun

```powershell
cargo run --release -p bm-app --bin bm-lab -- --universe all
```

Single universe: `--universe tech` (also `index`, `highrisk`, `biotech`, `highvol`, `assets`; comma-separate for several). Other flags:

| Flag | Default | Meaning |
|---|---|---|
| `--out` | `docs/lab` | Output folder |
| `--from` | `2000-01-01` | First date to fetch (Yahoo returns what exists) |
| `--strategies a,b` | all | Restrict to catalog ids |
| `--symbols A,B` | all | Restrict to tickers (quick tests) |
| `--score` | `both` | `sharpe`, `calmar` or `both` (in-sample objective) |
| `--is-years` / `--oos-years` | `3` / `1` | Walk-forward windows |
| `--threads` | CPU count | Worker threads |

Data is cached in `.beefmaster/cache` (or `$BEEFMASTER_HOME/cache`). The full run took 2 min 41 s on 16 threads with a warm cache (about 28,500 backtests); the first run also downloads 90 symbols from Yahoo. Yahoo data moves every day, so a rerun changes the last digits.

## Method

**Data.** Keyless Yahoo daily bars via `bm_data::Yahoo`, `2000-01-01` to `2026-12-08`, 90 symbols (65 high-volume candidates, the four listed universes, `^VIX`, `^IRX`, `AGG` and the asset-allocation ETFs), no download failures (`docs/lab/data_gaps.csv`). OHLC are split- and dividend-adjusted by the engine. Signals are computed at the close of day t and filled at the open of t+1.

**Universes** (daily bars, longest history Yahoo has; first bar per symbol in `docs/lab/data_summary.csv`):

| Universe | Symbols |
|---|---|
| index | SPY, QQQ, IWM, DIA |
| tech (mega) | AAPL, MSFT, NVDA, GOOGL, AMZN, META, TSLA, AMD, AVGO, NFLX |
| highrisk | COIN, MSTR, PLTR, SMCI, MARA, RIOT, SOFI, RIVN, UPST, AFRM |
| biotech | XBI, IBB, MRNA, VRTX, REGN, BIIB, CRSP, NVAX, SRPT, BNTX |
| highvol | top 15 by average dollar volume (below) |
| assets | the ETFs the multi-asset strategies were designed for (SPY, EFA, IEF, VNQ, GLD, VTI, DBC, AGG, TLT, SHY, nine sector SPDRs) |

**How the high-volume 15 were picked.** A hand-made pool of 65 liquid US stocks and ETFs (`HIGHVOL_POOL` in `crates/bm-lab/src/universe.rs`; leveraged, inverse and volatility products are excluded as path-decay instruments) was ranked by mean `close x volume` over the last 60 sessions of Yahoo data. The top 15 (all ranks in `docs/lab/highvol_selection.csv`): SPY ($37.3B/day), NVDA (36.5), QQQ (31.8), MU (25.9), AMD (15.7), AAPL (14.7), TSLA (13.9), META (13.8), MSFT (12.9), AMZN (11.0), GOOGL (10.4), INTC (9.9), AVGO (8.7), IWM (7.0), VOO (6.1). The pool is my list, not an exchange-wide screen, so a name I did not think of could be missing, and ranking by recent volume selects today's most-traded names (a look-ahead into the past).

**Strategies.** Single-symbol equity: `golden_cross`, `macd`, `donchian` (trend), `rsi2`, `bollinger` (mean reversion), `vol_target`, `turn_of_month`, `sell_in_may` (seasonality). Options †: `covered_call`, `cash_secured_put`, `bull_put_spread`, `iron_condor`, `collar`, `protective_put`, `long_straddle`. Multi-asset, one basket per universe: `equal_weight`, `tsmom`, `faber_gtaa`, `risk_parity`, `sector_rotation`, and `dual_momentum` on the basket's two most-traded names plus `AGG` (not the canonical SPY/EFA/AGG, which runs in `assets`). `assets` also runs `sixty_forty` and `permanent_portfolio`. Baskets use two cuts: *core* (members with bars before 2016; highrisk core is therefore only MSTR, SMCI, MARA, and biotech core drops MRNA, CRSP, BNTX) and *all* (every member, so the common history starts when the youngest member listed; few folds, low confidence). `buy_hold` is the benchmark, not a candidate.

**Grid.** `crates/bm-lab/src/grid.rs` lists the axes per strategy (3 to 5 values each, always including the catalog default as config 0). Position-sizing knobs (`risk_pct`) stay at their defaults so a config cannot win by simply taking more risk. Orderings the strategies do not validate (fast < slow, exit < entry) are filtered. Spread widths are scaled to the symbol's median price. Configs tried per job: 10 to 145 (column `configs_tried`); 28,475 backtests in total.

**Walk-forward.** Each config is backtested once over the full history. For fold k: pick the config with the best score on a 3-year in-sample window, then keep only that config's returns for the next 1 year, roll forward 1 year, repeat. Stitching the kept windows gives one OOS return series per job, which is what every headline number measures. Histories shorter than 6.5 years get a 6-month warm-up and a 2-year in-sample window; jobs with fewer than 2 folds are skipped (`docs/lab/skipped.csv`: SMCI options, whose split-adjusted price was below the option minimum until 2023). For long histories the first OOS window starts 5 years after the first bar (2-year warm-up plus 3-year in-sample). SPY OOS runs 2005-01 to 2026-12 (22 folds).

**Scoring.** In-sample objective is Sharpe (excess over `^IRX`) or Calmar (CAGR / max(drawdown, 5%)), both after costs; the tables use Sharpe-selected rows, the Calmar-selected rows are in the CSVs and `docs/lab/tables_*.md`. The two objectives give nearly the same medians (`summary.md`). Ties go to the catalog default.

**Costs.** Stock commission 0.5 bp (regulatory-fee stand-in). Slippage per side by liquidity tier: liquid ETFs 2 bp, large caps 3 bp, speculative and small-cap names (COIN, MSTR, PLTR, SMCI, MARA, RIOT, SOFI, RIVN, UPST, AFRM, MRNA, CRSP, NVAX, SRPT, BNTX...) 10 bp; baskets pay the worst member's tier. Options: $0.65 per contract per leg, half-spread of 2.5% / 4% / 8% of mid by the same tiers (floor $0.025). Cash earns `^IRX`.

**Options specifics.** Options strategies only start trading once the (adjusted) underlying price is at least $15, because the engine lists strikes $0.50 apart below $25 and $1 apart above, which is too coarse for delta selection on a cheap stock; this is also why SMCI (price below $15 until 2023) has no options result. Spread widths are fixed dollars in the engine, so they are scaled to the symbol's median price over the traded window; on names that moved 10x (NVDA, TSLA, AMD) the width is wrong at one end of the history. Positions are sized by the strategy's own rule (`risk_pct` 2% of equity at risk per trade for spreads and straddles; fully cash-secured for puts; 100 shares per contract for covered strategies). Because of that sizing, credit-spread CAGR is small by construction: compare their Sharpe, Calmar and drawdown, not their CAGR, with B&H.

**Benchmark.** Single symbol: B&H of the same symbol over the same OOS windows. Baskets: monthly 1/N of the same symbols (`equal_weight`). The CSV also holds the default-parameter OOS result of every strategy so you can see what the optimiser added.

**Overfitting guards.** (1) Walk-forward: the winner is picked without seeing its test year. (2) Headline = OOS only, with `configs_tried` next to it. (3) `distinct_cfgs` and `modal_share` show how unstable the optimum was; a different winner almost every year means the grid is fitting noise. (4) `folds_beat_bh` and `folds_profitable` show whether a good total came from one lucky year. (5) Default parameters are scored on the same folds. (6) The "robust" gate below needs 8+ folds, 30+ OOS trades, better Sharpe and Calmar than B&H, and 60% profitable folds. The tables of best pairs are still the maximum over hundreds of tries, so read the breadth table (all symbols) before any single pair.

## Two engine bugs found and fixed first

The first full run produced absurd options numbers (a cash-secured put on SPY compounding to 10^17, covered calls with 100%+ drawdowns), so I traced them before trusting anything. Both are in `crates/bm-backtest`; the lab results below are from the fixed engine.

1. **Skew blow-up picked absurd strikes** (`optmodel.rs`). The quadratic skew was unbounded in standardised moneyness, so a strike 10+ sigma out on a short expiry got a vol of several hundred percent, delta stopped being monotonic in strike, and the delta search for a "15-delta" 14-day put on SPY returned a strike at 65% of spot (booking about 13% of risked capital per two-week trade, compounding to 10^17). The skew now clamps at +-3 standardised units (`SKEW_X_MAX`). Tests: delta is monotonic in strike across vols and expiries; low-delta strikes stay near the money.
2. **Hidden margin on covered strategies** (`engine.rs`). Short calls are cash-settled while the shares are kept, so every rally booked a cash loss and the account silently borrowed; protective puts and collars financed premiums the same way. A rally followed by a crash drove equity negative (drawdowns over 100% in dozens of results). The engine now enforces no margin: whenever option flows or settlement leave cash negative, it sells shares at that bar's open (fills) or close (settlement), which is what assignment followed by re-buying leaves. Regression test: a 3x rally then 80% collapse keeps equity positive for covered call, collar and protective put (it fails without the fix). Also, `TradeRecord.ret` for covered-share combos no longer divides by zero risk.

Everything else in the engine is untouched.

## Results

Sharpe-selected walk-forward, 3-year in-sample / 1-year out-of-sample. † = synthetic option prices. "Beats defaults" counts symbols where the walk-forward pick had a higher OOS Sharpe than the untouched catalog parameters.

### All strategies, all 37 symbols


| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Median ΔSharpe | OOS Sharpe (Calmar-selected) | Default-params Sharpe | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | cash_secured_put † | 36 | 0.71 | 0.54 | +0.10 | 0.70 | 0.63 | 29.2% | 61.8% | 24/36 | 27/36 | 22/36 |
| 2 | vol_target | 37 | 0.55 | 0.57 | -0.05 | 0.49 | 0.55 | 30.0% | 66.4% | 15/37 | 24/37 | 17/37 |
| 3 | golden_cross | 37 | 0.43 | 0.57 | -0.13 | 0.44 | 0.49 | 55.6% | 66.4% | 7/37 | 17/37 | 19/37 |
| 4 | covered_call † | 36 | 0.39 | 0.54 | -0.14 | 0.34 | 0.39 | 35.0% | 61.8% | 5/36 | 14/36 | 16/36 |
| 5 | sell_in_may | 37 | 0.37 | 0.57 | -0.26 | 0.36 | 0.40 | 66.0% | 66.4% | 3/37 | 6/37 | 16/37 |
| 6 | turn_of_month | 37 | 0.32 | 0.57 | -0.26 | 0.27 | 0.29 | 54.2% | 66.4% | 5/37 | 12/37 | 21/37 |
| 7 | macd | 37 | 0.30 | 0.57 | -0.28 | 0.31 | 0.37 | 52.0% | 66.4% | 6/37 | 9/37 | 13/37 |
| 8 | protective_put † | 36 | 0.27 | 0.54 | -0.30 | 0.29 | 0.18 | 46.2% | 61.8% | 0/36 | 6/36 | 24/36 |
| 9 | rsi2 | 37 | 0.29 | 0.57 | -0.30 | 0.28 | 0.33 | 34.2% | 66.4% | 3/37 | 13/37 | 14/37 |
| 10 | donchian | 37 | 0.29 | 0.57 | -0.31 | 0.26 | 0.31 | 16.4% | 66.4% | 2/37 | 22/37 | 15/37 |
| 11 | collar † | 36 | 0.11 | 0.54 | -0.39 | 0.09 | 0.18 | 33.4% | 61.8% | 0/36 | 6/36 | 16/36 |
| 12 | long_straddle † | 36 | 0.15 | 0.54 | -0.40 | 0.09 | 0.07 | 6.7% | 61.8% | 3/36 | 24/36 | 22/36 |
| 13 | bollinger | 37 | 0.13 | 0.57 | -0.41 | 0.13 | 0.13 | 26.9% | 66.4% | 1/37 | 11/37 | 19/37 |
| 14 | bull_put_spread † | 36 | -0.94 | 0.54 | -1.43 | -0.78 | -2.57 | 8.1% | 61.8% | 0/36 | 11/36 | 30/36 |
| 15 | iron_condor † | 36 | -1.12 | 0.54 | -1.69 | -1.15 | -2.26 | 15.1% | 61.8% | 0/36 | 7/36 | 33/36 |

## Results by universe

### index

Symbols: SPY, QQQ, IWM, DIA

#### Strategies by median out-of-sample result (selected on sharpe)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | cash_secured_put † | 4 | 0.93 | 0.52 | 0.62 | 9.7% | 10.1% | 26.4% | 54.3% | 4/4 | 4/4 | 4/4 |
| 2 | vol_target | 4 | 0.59 | 0.52 | 0.61 | 8.3% | 10.1% | 28.4% | 54.3% | 2/4 | 4/4 | 1/4 |
| 3 | golden_cross | 4 | 0.48 | 0.52 | 0.50 | 7.5% | 10.1% | 31.7% | 54.3% | 1/4 | 3/4 | 2/4 |
| 4 | rsi2 | 4 | 0.48 | 0.52 | 0.36 | 4.9% | 10.1% | 10.8% | 54.3% | 2/4 | 3/4 | 3/4 |
| 5 | turn_of_month | 4 | 0.39 | 0.52 | 0.36 | 6.0% | 10.1% | 25.9% | 54.3% | 0/4 | 3/4 | 3/4 |
| 6 | covered_call † | 4 | 0.36 | 0.52 | 0.38 | 5.5% | 10.1% | 32.2% | 54.3% | 0/4 | 1/4 | 1/4 |
| 7 | sell_in_may | 4 | 0.32 | 0.52 | 0.40 | 5.7% | 10.1% | 51.0% | 54.3% | 0/4 | 0/4 | 0/4 |
| 8 | bollinger | 4 | 0.27 | 0.52 | 0.17 | 3.5% | 10.1% | 22.9% | 54.3% | 1/4 | 2/4 | 2/4 |
| 9 | donchian | 4 | 0.25 | 0.52 | 0.37 | 3.2% | 10.1% | 13.9% | 54.3% | 0/4 | 3/4 | 1/4 |
| 10 | macd | 4 | 0.23 | 0.52 | 0.37 | 3.6% | 10.1% | 35.0% | 54.3% | 0/4 | 0/4 | 0/4 |
| 11 | long_straddle † | 4 | 0.22 | 0.52 | 0.07 | 2.5% | 10.1% | 7.6% | 54.3% | 1/4 | 3/4 | 4/4 |
| 12 | protective_put † | 4 | 0.20 | 0.52 | 0.14 | 3.4% | 10.1% | 38.6% | 54.3% | 0/4 | 0/4 | 3/4 |
| 13 | collar † | 4 | 0.20 | 0.52 | 0.30 | 3.3% | 10.1% | 29.8% | 54.3% | 0/4 | 1/4 | 1/4 |
| 14 | bull_put_spread † | 4 | -0.30 | 0.52 | -2.60 | 1.3% | 10.1% | 7.4% | 54.3% | 0/4 | 2/4 | 4/4 |
| 15 | iron_condor † | 4 | -0.46 | 0.52 | -1.95 | 0.8% | 10.1% | 9.9% | 54.3% | 0/4 | 1/4 | 4/4 |

#### Best strategy/symbol pairs (selected on sharpe, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cash_secured_put † | DIA | 22 | 21 | 1.42 | 0.51 | 10.1% | 9.7% | 23.1% | 51.9% | 0.44 | 0.19 | 45.5% | `delta=0.15;dte=14` (36.4%) |
| cash_secured_put † | QQQ | 22 | 21 | 1.10 | 0.65 | 9.7% | 14.5% | 22.2% | 53.4% | 0.44 | 0.27 | 40.9% | `delta=0.15;dte=14` (31.8%) |
| long_straddle † | DIA | 22 | 55 | 0.88 | 0.51 | 5.3% | 9.7% | 6.3% | 51.9% | 0.84 | 0.19 | 27.3% | `close_dte=14;dte=60;profit_take=0.5;stop_mult=0.5` (27.3%) |
| cash_secured_put † | SPY | 22 | 21 | 0.77 | 0.53 | 7.7% | 10.5% | 29.8% | 55.2% | 0.26 | 0.19 | 40.9% | `delta=0.15;dte=30` (40.9%) |
| cash_secured_put † | IWM | 22 | 21 | 0.75 | 0.39 | 9.7% | 8.6% | 31.8% | 58.6% | 0.31 | 0.15 | 40.9% | `delta=0.15;dte=14` (27.3%) |
| rsi2 | SPY | 22 | 49 | 0.63 | 0.53 | 5.9% | 10.5% | 10.8% | 55.2% | 0.54 | 0.19 | 27.3% | `exit_sma=5;rsi_entry=15;trend=100` (18.2%) |
| bollinger | IWM | 22 | 73 | 0.62 | 0.39 | 5.4% | 8.6% | 13.0% | 58.6% | 0.41 | 0.15 | 50.0% | `k=1.5;max_days=10;period=10;trend=100` (13.6%) |
| vol_target | DIA | 22 | 37 | 0.61 | 0.51 | 8.4% | 9.7% | 24.7% | 51.9% | 0.34 | 0.19 | 22.7% | `band=0.1;lambda=0.94;target_vol=0.1` (13.6%) |
| vol_target | QQQ | 22 | 37 | 0.59 | 0.65 | 9.3% | 14.5% | 28.9% | 53.4% | 0.32 | 0.27 | 18.2% | `band=0.1;lambda=0.9;target_vol=0.1` (22.7%) |
| vol_target | SPY | 22 | 37 | 0.58 | 0.53 | 8.3% | 10.5% | 27.9% | 55.2% | 0.30 | 0.19 | 13.6% | `band=0.1;lambda=0.9;target_vol=0.1` (13.6%) |

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| faber_gtaa | core | SPY QQQ IWM DIA | 22 | 5 | 0.61 | 0.55 | 8.9% | 11.2% | 18.7% | 54.1% | `default` |
| dual_momentum | core | SPY QQQ AGG | 18 | 4 | 0.60 | 0.79 | 10.9% | 11.9% | 34.0% | 25.3% | `lookback_months=6` |
| sector_rotation | core | SPY QQQ IWM DIA | 22 | 13 | 0.58 | 0.55 | 10.0% | 11.2% | 25.8% | 54.1% | `lookback_months=3;top_n=1` |
| risk_parity | core | SPY QQQ IWM DIA | 22 | 5 | 0.56 | 0.55 | 11.2% | 11.2% | 53.8% | 54.1% | `default` |
| equal_weight | core | SPY QQQ IWM DIA | 22 | 1 | 0.55 | 0.55 | 11.2% | 11.2% | 54.1% | 54.1% | `default` |
| tsmom | core | SPY QQQ IWM DIA | 22 | 5 | 0.44 | 0.55 | 7.0% | 11.2% | 38.4% | 54.1% | `lookback_months=3` |

### tech

Symbols: AAPL, MSFT, NVDA, GOOGL, AMZN, META, TSLA, AMD, AVGO, NFLX

#### Strategies by median out-of-sample result (selected on sharpe)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | vol_target | 10 | 0.67 | 0.75 | 0.71 | 14.0% | 27.4% | 32.1% | 69.4% | 5/10 | 6/10 | 4/10 |
| 2 | cash_secured_put † | 10 | 0.67 | 0.64 | 0.71 | 10.3% | 21.7% | 33.5% | 57.0% | 6/10 | 4/10 | 4/10 |
| 3 | golden_cross | 10 | 0.64 | 0.75 | 0.63 | 22.8% | 27.4% | 54.8% | 69.4% | 3/10 | 6/10 | 6/10 |
| 4 | covered_call † | 10 | 0.53 | 0.64 | 0.55 | 9.3% | 21.7% | 37.0% | 57.0% | 1/10 | 2/10 | 5/10 |
| 5 | sell_in_may | 10 | 0.49 | 0.75 | 0.46 | 12.5% | 27.4% | 66.3% | 69.4% | 0/10 | 1/10 | 6/10 |
| 6 | turn_of_month | 10 | 0.47 | 0.75 | 0.48 | 10.7% | 27.4% | 52.4% | 69.4% | 2/10 | 2/10 | 6/10 |
| 7 | rsi2 | 10 | 0.44 | 0.75 | 0.37 | 7.5% | 27.4% | 40.2% | 69.4% | 1/10 | 2/10 | 5/10 |
| 8 | macd | 10 | 0.43 | 0.75 | 0.46 | 11.3% | 27.4% | 48.9% | 69.4% | 2/10 | 3/10 | 3/10 |
| 9 | donchian | 10 | 0.43 | 0.75 | 0.58 | 5.3% | 27.4% | 18.4% | 69.4% | 1/10 | 3/10 | 3/10 |
| 10 | protective_put † | 10 | 0.41 | 0.64 | 0.36 | 10.3% | 21.7% | 42.9% | 57.0% | 0/10 | 1/10 | 8/10 |
| 11 | collar † | 10 | 0.32 | 0.64 | 0.28 | 7.2% | 21.7% | 32.8% | 57.0% | 0/10 | 1/10 | 5/10 |
| 12 | bollinger | 10 | 0.24 | 0.75 | 0.28 | 4.2% | 27.4% | 27.4% | 69.4% | 0/10 | 1/10 | 5/10 |
| 13 | long_straddle † | 10 | 0.21 | 0.64 | 0.29 | 3.2% | 21.7% | 6.7% | 57.0% | 0/10 | 5/10 | 3/10 |
| 14 | bull_put_spread † | 10 | -1.01 | 0.64 | -2.69 | -0.1% | 21.7% | 11.0% | 57.0% | 0/10 | 1/10 | 9/10 |
| 15 | iron_condor † | 10 | -1.46 | 0.64 | -2.63 | -1.4% | 21.7% | 20.5% | 57.0% | 0/10 | 0/10 | 9/10 |

#### Best strategy/symbol pairs (selected on sharpe, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| vol_target | AVGO | 12 | 37 | 1.19 | 1.08 | 21.6% | 44.1% | 21.7% | 48.3% | 1.00 | 0.91 | 16.7% | `band=0.25;lambda=0.94;target_vol=0.1` (50.0%) |
| vol_target | AAPL | 22 | 37 | 1.05 | 0.95 | 18.0% | 31.0% | 29.7% | 60.9% | 0.61 | 0.51 | 18.2% | `band=0.1;lambda=0.9;target_vol=0.1` (13.6%) |
| cash_secured_put † | AVGO | 7 | 21 | 1.01 | 0.96 | 22.0% | 43.3% | 44.1% | 48.3% | 0.50 | 0.90 | 28.6% | `delta=0.15;dte=30` (28.6%) |
| macd | AAPL | 22 | 55 | 0.95 | 0.95 | 19.8% | 31.0% | 27.3% | 60.9% | 0.72 | 0.51 | 22.7% | `fast=16;signal=12;slow=35;trend_filter=0` (18.2%) |
| cash_secured_put † | MSFT | 22 | 21 | 0.95 | 0.62 | 10.0% | 16.0% | 19.1% | 57.9% | 0.52 | 0.28 | 40.9% | `delta=0.15;dte=30` (50.0%) |
| vol_target | NVDA | 22 | 37 | 0.94 | 0.82 | 20.1% | 35.0% | 34.3% | 85.1% | 0.59 | 0.41 | 31.8% | `band=0.25;lambda=0.9;target_vol=0.15` (13.6%) |
| covered_call † | AVGO | 7 | 21 | 0.94 | 0.96 | 23.1% | 43.3% | 37.1% | 48.3% | 0.62 | 0.90 | 28.6% | `delta=0.7;dte=30` (42.9%) |
| cash_secured_put † | AMZN | 10 | 21 | 0.93 | 0.67 | 10.6% | 20.8% | 20.2% | 56.1% | 0.52 | 0.37 | 20.0% | `delta=0.15;dte=30` (40.0%) |
| golden_cross | AAPL | 22 | 21 | 0.93 | 0.95 | 25.4% | 31.0% | 45.4% | 60.9% | 0.56 | 0.51 | 45.5% | `fast=10;slow=150` (27.3%) |
| golden_cross | NFLX | 20 | 21 | 0.91 | 0.76 | 33.2% | 30.6% | 54.0% | 82.0% | 0.62 | 0.37 | 20.0% | `fast=20;slow=150` (30.0%) |

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| sector_rotation | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 17 | 1.12 | 1.04 | 47.9% | 34.1% | 53.5% | 46.6% | `default` |
| tsmom | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 5 | 1.07 | 1.04 | 26.8% | 34.1% | 31.8% | 46.6% | `lookback_months=6` |
| equal_weight | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 1 | 1.04 | 1.04 | 34.1% | 34.1% | 46.6% | 46.6% | `default` |
| faber_gtaa | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 5 | 1.01 | 1.04 | 25.4% | 34.1% | 30.0% | 46.6% | `lookback_months=12` |
| risk_parity | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 5 | 1.01 | 1.04 | 31.1% | 34.1% | 45.4% | 46.6% | `vol_window=20` |
| dual_momentum | core | NVDA AMD AGG | 18 | 4 | 0.98 | 0.98 | 43.0% | 31.4% | 58.9% | 51.8% | `lookback_months=9` |

### highrisk

Symbols: COIN, MSTR, PLTR, SMCI, MARA, RIOT, SOFI, RIVN, UPST, AFRM

#### Strategies by median out-of-sample result (selected on sharpe)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | cash_secured_put † | 9 | 0.77 | 0.57 | 0.55 | 24.5% | 17.9% | 28.6% | 64.3% | 6/9 | 8/9 | 6/9 |
| 2 | vol_target | 10 | 0.57 | 0.57 | 0.45 | 13.0% | 15.3% | 22.6% | 69.6% | 4/10 | 7/10 | 7/10 |
| 3 | macd | 10 | 0.44 | 0.57 | 0.54 | 11.9% | 15.3% | 55.9% | 69.6% | 2/10 | 3/10 | 4/10 |
| 4 | covered_call † | 9 | 0.40 | 0.57 | 0.36 | 8.2% | 17.9% | 34.1% | 64.3% | 1/9 | 3/9 | 3/9 |
| 5 | sell_in_may | 10 | 0.39 | 0.57 | 0.47 | 8.2% | 15.3% | 75.1% | 69.6% | 2/10 | 4/10 | 6/10 |
| 6 | golden_cross | 10 | 0.36 | 0.57 | 0.34 | 6.9% | 15.3% | 76.6% | 69.6% | 0/10 | 3/10 | 6/10 |
| 7 | protective_put † | 9 | 0.32 | 0.57 | 0.15 | 9.4% | 17.9% | 42.6% | 64.3% | 0/9 | 2/9 | 6/9 |
| 8 | donchian | 10 | 0.29 | 0.57 | 0.28 | 6.3% | 15.3% | 17.0% | 69.6% | 1/10 | 8/10 | 6/10 |
| 9 | rsi2 | 10 | 0.07 | 0.57 | 0.23 | 0.8% | 15.3% | 41.3% | 69.6% | 0/10 | 2/10 | 3/10 |
| 10 | bollinger | 10 | 0.04 | 0.57 | -0.25 | 3.1% | 15.3% | 33.7% | 69.6% | 0/10 | 3/10 | 5/10 |
| 11 | turn_of_month | 10 | 0.03 | 0.57 | 0.00 | -3.9% | 15.3% | 78.0% | 69.6% | 1/10 | 2/10 | 4/10 |
| 12 | collar † | 9 | -0.36 | 0.57 | 0.02 | 0.2% | 17.9% | 21.0% | 64.3% | 0/9 | 2/9 | 3/9 |
| 13 | long_straddle † | 9 | -0.38 | 0.57 | -0.24 | 1.7% | 17.9% | 5.1% | 64.3% | 1/9 | 6/9 | 6/9 |
| 14 | bull_put_spread † | 9 | -1.16 | 0.57 | -1.85 | 1.4% | 17.9% | 5.4% | 64.3% | 0/9 | 4/9 | 6/9 |
| 15 | iron_condor † | 9 | -1.70 | 0.57 | -2.23 | -2.0% | 17.9% | 10.7% | 64.3% | 0/9 | 3/9 | 7/9 |

#### Best strategy/symbol pairs (selected on sharpe, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| macd | MSTR | 22 | 55 | 0.74 | 0.45 | 27.8% | 11.6% | 59.8% | 89.3% | 0.46 | 0.13 | 54.5% | `fast=16;signal=12;slow=35;trend_filter=0` (22.7%) |
| turn_of_month | MARA | 10 | 21 | 0.68 | 0.57 | 31.1% | -5.3% | 80.0% | 98.5% | 0.39 | -0.05 | 80.0% | `days_after=2;days_before=6` (50.0%) |
| sell_in_may | SMCI | 15 | 10 | 0.65 | 0.57 | 24.9% | 18.9% | 74.1% | 84.8% | 0.34 | 0.22 | 46.7% | `end_month=5;start_month=11` (46.7%) |
| macd | MARA | 10 | 55 | 0.55 | 0.57 | 17.9% | -5.3% | 89.1% | 98.5% | 0.20 | -0.05 | 70.0% | `fast=16;signal=9;slow=26;trend_filter=0` (30.0%) |
| vol_target | SMCI | 15 | 37 | 0.55 | 0.57 | 11.6% | 18.9% | 38.3% | 84.8% | 0.30 | 0.22 | 60.0% | `band=0.25;lambda=0.94;target_vol=0.1` (33.3%) |
| cash_secured_put † | MSTR | 12 | 21 | 0.53 | 0.55 | 13.3% | 17.9% | 54.1% | 89.3% | 0.25 | 0.20 | 50.0% | `delta=0.4;dte=30` (25.0%) |
| donchian | MSTR | 22 | 91 | 0.52 | 0.45 | 8.7% | 11.6% | 47.5% | 89.3% | 0.18 | 0.13 | 40.9% | `atr_n=10;entry=20;exit=10;stop_atr=2` (13.6%) |
| golden_cross | MARA | 10 | 21 | 0.46 | 0.57 | 4.8% | -5.3% | 95.3% | 98.5% | 0.05 | -0.05 | 40.0% | `fast=20;slow=100` (30.0%) |
| golden_cross | MSTR | 22 | 21 | 0.45 | 0.45 | 12.5% | 11.6% | 90.8% | 89.3% | 0.14 | 0.13 | 45.5% | `fast=10;slow=100` (18.2%) |
| sell_in_may | MSTR | 22 | 10 | 0.43 | 0.45 | 11.7% | 11.6% | 85.9% | 89.3% | 0.14 | 0.13 | 40.9% | `end_month=3;start_month=9` (22.7%) |

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| dual_momentum | all | PLTR MSTR AGG | 4 | 4 | 1.12 | 1.23 | 80.8% | 61.5% | 48.5% | 45.3% | `lookback_months=6` |
| sector_rotation | core | MSTR SMCI MARA | 10 | 13 | 0.77 | 0.74 | 42.0% | 36.2% | 71.0% | 76.4% | `lookback_months=3;top_n=2` |
| faber_gtaa | core | MSTR SMCI MARA | 10 | 5 | 0.77 | 0.74 | 32.8% | 36.2% | 56.5% | 76.4% | `lookback_months=12` |
| risk_parity | core | MSTR SMCI MARA | 10 | 5 | 0.75 | 0.74 | 34.8% | 36.2% | 70.8% | 76.4% | `vol_window=20` |
| tsmom | core | MSTR SMCI MARA | 10 | 5 | 0.75 | 0.74 | 35.0% | 36.2% | 68.1% | 76.4% | `lookback_months=3` |
| equal_weight | core | MSTR SMCI MARA | 10 | 1 | 0.74 | 0.74 | 36.2% | 36.2% | 76.4% | 76.4% | `default` |
| dual_momentum | core | MSTR SMCI AGG | 15 | 4 | 0.61 | 0.64 | 22.4% | 19.6% | 75.6% | 53.1% | `lookback_months=6` |
| risk_parity | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 5 | 0.52 | 0.44 | 19.3% | 14.4% | 46.6% | 48.3% | `vol_window=126` |
| equal_weight | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 1 | 0.44 | 0.44 | 14.4% | 14.4% | 48.3% | 48.3% | `default` |
| tsmom | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 5 | 0.25 | 0.44 | 7.0% | 14.4% | 44.3% | 48.3% | `lookback_months=9` |
| faber_gtaa | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 5 | 0.23 | 0.44 | 6.7% | 14.4% | 38.0% | 48.3% | `default` |
| sector_rotation | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 17 | -0.03 | 0.44 | -17.4% | 14.4% | 73.3% | 48.3% | `default` |

### biotech

Symbols: XBI, IBB, MRNA, VRTX, REGN, BIIB, CRSP, NVAX, SRPT, BNTX

#### Strategies by median out-of-sample result (selected on sharpe)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | cash_secured_put † | 10 | 0.60 | 0.40 | 0.61 | 9.1% | 7.9% | 31.7% | 67.7% | 6/10 | 9/10 | 6/10 |
| 2 | covered_call † | 10 | 0.39 | 0.40 | 0.33 | 6.2% | 7.9% | 42.7% | 67.7% | 3/10 | 7/10 | 5/10 |
| 3 | vol_target | 10 | 0.34 | 0.40 | 0.37 | 7.5% | 7.9% | 38.5% | 67.7% | 3/10 | 6/10 | 3/10 |
| 4 | golden_cross | 10 | 0.24 | 0.40 | 0.29 | 3.8% | 7.9% | 70.9% | 67.7% | 1/10 | 3/10 | 4/10 |
| 5 | turn_of_month | 10 | 0.24 | 0.40 | 0.22 | 3.9% | 7.9% | 52.6% | 67.7% | 1/10 | 3/10 | 6/10 |
| 6 | macd | 10 | 0.23 | 0.40 | 0.20 | 2.9% | 7.9% | 62.8% | 67.7% | 2/10 | 3/10 | 6/10 |
| 7 | rsi2 | 10 | 0.13 | 0.40 | 0.30 | 2.7% | 7.9% | 29.0% | 67.7% | 0/10 | 5/10 | 2/10 |
| 8 | sell_in_may | 10 | 0.12 | 0.40 | 0.19 | -4.4% | 7.9% | 69.5% | 67.7% | 0/10 | 0/10 | 2/10 |
| 9 | protective_put † | 10 | 0.11 | 0.40 | 0.13 | 1.6% | 7.9% | 53.8% | 67.7% | 0/10 | 2/10 | 6/10 |
| 10 | donchian | 10 | 0.09 | 0.40 | 0.14 | 2.1% | 7.9% | 22.3% | 67.7% | 0/10 | 6/10 | 3/10 |
| 11 | collar † | 10 | 0.09 | 0.40 | 0.11 | 2.1% | 7.9% | 42.9% | 67.7% | 0/10 | 2/10 | 6/10 |
| 12 | bollinger | 10 | 0.08 | 0.40 | 0.04 | 2.0% | 7.9% | 24.8% | 67.7% | 0/10 | 4/10 | 6/10 |
| 13 | long_straddle † | 10 | 0.01 | 0.40 | 0.01 | 2.3% | 7.9% | 9.2% | 67.7% | 0/10 | 8/10 | 6/10 |
| 14 | bull_put_spread † | 10 | -0.77 | 0.40 | -2.72 | 0.8% | 7.9% | 8.4% | 67.7% | 0/10 | 3/10 | 9/10 |
| 15 | iron_condor † | 10 | -0.87 | 0.40 | -2.49 | 0.1% | 7.9% | 14.4% | 67.7% | 0/10 | 3/10 | 10/10 |

#### Best strategy/symbol pairs (selected on sharpe, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cash_secured_put † | IBB | 21 | 21 | 1.16 | 0.49 | 8.5% | 11.0% | 14.7% | 39.8% | 0.58 | 0.28 | 42.9% | `delta=0.15;dte=30` (33.3%) |
| cash_secured_put † | VRTX | 22 | 21 | 0.94 | 0.58 | 13.3% | 19.8% | 23.0% | 67.7% | 0.58 | 0.29 | 40.9% | `delta=0.15;dte=14` (40.9%) |
| vol_target | REGN | 22 | 37 | 0.71 | 0.67 | 14.5% | 24.3% | 30.0% | 59.7% | 0.48 | 0.41 | 27.3% | `band=0.25;lambda=0.9;target_vol=0.1` (13.6%) |
| macd | REGN | 22 | 55 | 0.65 | 0.67 | 18.0% | 24.3% | 44.9% | 59.7% | 0.40 | 0.41 | 36.4% | `fast=8;signal=9;slow=21;trend_filter=0` (13.6%) |
| cash_secured_put † | XBI | 16 | 21 | 0.64 | 0.52 | 7.6% | 13.9% | 18.6% | 63.9% | 0.41 | 0.22 | 37.5% | `delta=0.15;dte=14` (37.5%) |
| cash_secured_put † | CRSP | 5 | 21 | 0.63 | 0.02 | 12.0% | -12.2% | 14.5% | 67.7% | 0.83 | -0.18 | 60.0% | `delta=0.15;dte=45` (60.0%) |
| cash_secured_put † | REGN | 22 | 21 | 0.56 | 0.67 | 9.7% | 24.3% | 44.9% | 59.7% | 0.21 | 0.41 | 31.8% | `delta=0.15;dte=14` (22.7%) |
| cash_secured_put † | BIIB | 22 | 21 | 0.54 | 0.33 | 9.7% | 7.1% | 41.2% | 76.2% | 0.24 | 0.09 | 59.1% | `delta=0.15;dte=14` (31.8%) |
| covered_call † | VRTX | 22 | 21 | 0.51 | 0.58 | 10.9% | 19.8% | 55.1% | 67.7% | 0.20 | 0.29 | 45.5% | `delta=0.7;dte=60` (31.8%) |
| covered_call † | IBB | 21 | 21 | 0.51 | 0.49 | 7.1% | 11.0% | 25.1% | 39.8% | 0.28 | 0.28 | 47.6% | `delta=0.7;dte=30` (19.0%) |

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| risk_parity | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 5 | 0.73 | 0.71 | 19.8% | 22.2% | 42.4% | 46.5% | `default` |
| equal_weight | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 1 | 0.71 | 0.71 | 22.2% | 22.2% | 46.5% | 46.5% | `default` |
| dual_momentum | core | XBI REGN AGG | 16 | 4 | 0.60 | 0.72 | 16.8% | 15.2% | 45.6% | 31.0% | `default` |
| tsmom | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 5 | 0.55 | 0.71 | 13.0% | 22.2% | 46.9% | 46.5% | `lookback_months=6` |
| faber_gtaa | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 5 | 0.54 | 0.71 | 12.3% | 22.2% | 38.6% | 46.5% | `lookback_months=12` |
| risk_parity | all | XBI IBB MRNA VRTX REGN BIIB CRSP NVAX SRPT BNTX | 3 | 5 | 0.49 | 0.46 | 15.3% | 15.6% | 38.3% | 46.2% | `vol_window=20` |
| equal_weight | all | XBI IBB MRNA VRTX REGN BIIB CRSP NVAX SRPT BNTX | 3 | 1 | 0.46 | 0.46 | 15.6% | 15.6% | 46.2% | 46.2% | `default` |
| dual_momentum | all | MRNA XBI AGG | 4 | 4 | 0.44 | 0.43 | 20.9% | 16.2% | 66.8% | 49.3% | `default` |
| tsmom | all | XBI IBB MRNA VRTX REGN BIIB CRSP NVAX SRPT BNTX | 3 | 5 | 0.42 | 0.46 | 11.7% | 15.6% | 14.5% | 46.2% | `lookback_months=3` |
| sector_rotation | all | XBI IBB MRNA VRTX REGN BIIB CRSP NVAX SRPT BNTX | 3 | 17 | 0.37 | 0.46 | 9.0% | 15.6% | 58.5% | 46.2% | `lookback_months=3;top_n=2` |
| faber_gtaa | all | XBI IBB MRNA VRTX REGN BIIB CRSP NVAX SRPT BNTX | 3 | 5 | 0.31 | 0.46 | 9.0% | 15.6% | 19.5% | 46.2% | `lookback_months=12` |
| sector_rotation | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 17 | 0.30 | 0.71 | 0.2% | 22.2% | 94.4% | 46.5% | `lookback_months=3;top_n=1` |

### highvol

Symbols: SPY, NVDA, QQQ, MU, AMD, AAPL, TSLA, META, MSFT, AMZN, GOOGL, INTC, AVGO, IWM, VOO

#### Strategies by median out-of-sample result (selected on sharpe)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | cash_secured_put † | 15 | 0.75 | 0.62 | 0.70 | 9.9% | 17.1% | 29.8% | 56.1% | 11/15 | 9/15 | 9/15 |
| 2 | golden_cross | 15 | 0.61 | 0.65 | 0.55 | 13.3% | 17.1% | 45.4% | 60.9% | 5/15 | 9/15 | 8/15 |
| 3 | vol_target | 15 | 0.59 | 0.65 | 0.68 | 10.8% | 17.1% | 30.4% | 60.9% | 7/15 | 10/15 | 6/15 |
| 4 | rsi2 | 15 | 0.45 | 0.65 | 0.40 | 5.3% | 17.1% | 27.3% | 60.9% | 3/15 | 6/15 | 8/15 |
| 5 | donchian | 15 | 0.42 | 0.65 | 0.49 | 5.1% | 17.1% | 15.0% | 60.9% | 1/15 | 7/15 | 6/15 |
| 6 | turn_of_month | 15 | 0.42 | 0.65 | 0.43 | 8.2% | 17.1% | 48.9% | 60.9% | 2/15 | 5/15 | 9/15 |
| 7 | covered_call † | 15 | 0.39 | 0.62 | 0.48 | 7.7% | 17.1% | 35.9% | 56.1% | 1/15 | 4/15 | 7/15 |
| 8 | protective_put † | 15 | 0.39 | 0.62 | 0.36 | 7.5% | 17.1% | 42.5% | 56.1% | 0/15 | 2/15 | 10/15 |
| 9 | sell_in_may | 15 | 0.39 | 0.65 | 0.42 | 8.9% | 17.1% | 61.2% | 60.9% | 1/15 | 2/15 | 8/15 |
| 10 | macd | 15 | 0.31 | 0.65 | 0.43 | 5.5% | 17.1% | 48.1% | 60.9% | 2/15 | 3/15 | 2/15 |
| 11 | collar † | 15 | 0.29 | 0.62 | 0.29 | 5.9% | 17.1% | 32.6% | 56.1% | 0/15 | 2/15 | 7/15 |
| 12 | bollinger | 15 | 0.24 | 0.65 | 0.25 | 4.4% | 17.1% | 26.9% | 60.9% | 1/15 | 4/15 | 8/15 |
| 13 | long_straddle † | 15 | 0.19 | 0.62 | 0.23 | 2.9% | 17.1% | 8.4% | 56.1% | 1/15 | 8/15 | 8/15 |
| 14 | bull_put_spread † | 15 | -0.92 | 0.62 | -2.68 | 0.5% | 17.1% | 8.8% | 56.1% | 0/15 | 2/15 | 13/15 |
| 15 | iron_condor † | 15 | -1.29 | 0.62 | -2.37 | -1.3% | 17.1% | 21.9% | 56.1% | 0/15 | 1/15 | 14/15 |

#### Best strategy/symbol pairs (selected on sharpe, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cash_secured_put † | VOO | 11 | 21 | 1.50 | 0.76 | 10.5% | 15.1% | 19.4% | 34.0% | 0.54 | 0.44 | 27.3% | `delta=0.15;dte=30` (72.7%) |
| vol_target | AVGO | 12 | 37 | 1.19 | 1.08 | 21.6% | 44.1% | 21.7% | 48.3% | 1.00 | 0.91 | 16.7% | `band=0.25;lambda=0.94;target_vol=0.1` (50.0%) |
| cash_secured_put † | QQQ | 22 | 21 | 1.10 | 0.65 | 9.7% | 14.5% | 22.2% | 53.4% | 0.44 | 0.27 | 40.9% | `delta=0.15;dte=14` (31.8%) |
| long_straddle † | VOO | 11 | 55 | 1.09 | 0.76 | 6.0% | 15.1% | 3.0% | 34.0% | 1.98 | 0.44 | 9.1% | `close_dte=14;dte=60;profit_take=0.5;stop_mult=0.5` (27.3%) |
| vol_target | AAPL | 22 | 37 | 1.05 | 0.95 | 18.0% | 31.0% | 29.7% | 60.9% | 0.61 | 0.51 | 18.2% | `band=0.1;lambda=0.9;target_vol=0.1` (13.6%) |
| cash_secured_put † | AVGO | 7 | 21 | 1.01 | 0.96 | 22.0% | 43.3% | 44.1% | 48.3% | 0.50 | 0.90 | 28.6% | `delta=0.15;dte=30` (28.6%) |
| macd | AAPL | 22 | 55 | 0.95 | 0.95 | 19.8% | 31.0% | 27.3% | 60.9% | 0.72 | 0.51 | 22.7% | `fast=16;signal=12;slow=35;trend_filter=0` (18.2%) |
| cash_secured_put † | MSFT | 22 | 21 | 0.95 | 0.62 | 10.0% | 16.0% | 19.1% | 57.9% | 0.52 | 0.28 | 40.9% | `delta=0.15;dte=30` (50.0%) |
| vol_target | NVDA | 22 | 37 | 0.94 | 0.82 | 20.1% | 35.0% | 34.3% | 85.1% | 0.59 | 0.41 | 31.8% | `band=0.25;lambda=0.9;target_vol=0.15` (13.6%) |
| covered_call † | AVGO | 7 | 21 | 0.94 | 0.96 | 23.1% | 43.3% | 37.1% | 48.3% | 0.62 | 0.90 | 28.6% | `delta=0.7;dte=30` (42.9%) |

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| faber_gtaa | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 5 | 1.02 | 0.99 | 22.6% | 29.7% | 27.9% | 41.1% | `lookback_months=12` |
| equal_weight | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 1 | 0.99 | 0.99 | 29.7% | 29.7% | 41.1% | 41.1% | `default` |
| tsmom | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 5 | 0.96 | 0.99 | 21.9% | 29.7% | 33.2% | 41.1% | `lookback_months=6` |
| sector_rotation | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 17 | 0.93 | 0.99 | 44.8% | 29.7% | 62.8% | 41.1% | `lookback_months=3;top_n=5` |
| risk_parity | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 5 | 0.91 | 0.99 | 24.3% | 29.7% | 37.1% | 41.1% | `vol_window=20` |
| dual_momentum | core | SPY NVDA AGG | 18 | 4 | 0.79 | 1.00 | 25.7% | 22.0% | 51.4% | 37.6% | `default` |

### assets

Symbols: SPY, EFA, IEF, VNQ, GLD, VTI, DBC, AGG, TLT, SHY, XLB, XLE, XLF, XLI, XLK, XLP, XLU, XLV, XLY

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| permanent_portfolio | default | SPY TLT GLD SHY | 17 | 1 | 0.67 | 0.68 | 6.3% | 6.3% | 18.5% | 18.8% | `default` |
| sixty_forty | default | SPY TLT | 19 | 1 | 0.64 | 0.62 | 8.3% | 7.5% | 31.3% | 28.8% | `default` |
| equal_weight | default | SPY EFA IEF VNQ GLD | 17 | 1 | 0.63 | 0.63 | 8.1% | 8.1% | 22.3% | 22.3% | `default` |
| risk_parity | default | SPY TLT IEF GLD | 17 | 5 | 0.57 | 0.65 | 5.4% | 6.6% | 22.3% | 21.9% | `vol_window=20` |
| tsmom | default | SPY EFA IEF TLT GLD | 17 | 5 | 0.50 | 0.64 | 4.5% | 6.7% | 8.1% | 22.9% | `lookback_months=3` |
| dual_momentum | default | SPY EFA AGG | 18 | 4 | 0.41 | 0.54 | 6.7% | 8.0% | 37.4% | 28.8% | `default` |
| sector_rotation | default | XLB XLE XLF XLI XLK XLP XLU XLV XLY | 22 | 17 | 0.40 | 0.54 | 7.6% | 10.4% | 33.0% | 53.5% | `lookback_months=9;top_n=1` |
| faber_gtaa | default | VTI EFA IEF VNQ DBC | 16 | 5 | 0.36 | 0.47 | 4.0% | 6.6% | 14.3% | 26.5% | `lookback_months=6` |


## Robust pairs

Strategy / symbol pairs that clear every gate (8+ folds, 30+ OOS trades, OOS Sharpe and Calmar both above B&H, 60%+ profitable folds), ranked by Sharpe advantage. Output of `bm-lab`, top of `docs/lab/summary.md`. Most are † put-writing on liquid names. Among real-price equity strategies, the ones that pass are mean-reversion or trend on the index ETFs and a few high-beta names, and they give up CAGR for lower drawdown. **None of these is a recommendation**: each pair is the best of hundreds, and an equal-weight pile of survivors would have done better than most.


| Strategy | Symbol | Folds | OOS trades | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Profitable folds | Beat B&H in folds | Most-chosen config (share) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cash_secured_put † | DIA | 22 | 265 | 1.42 | 0.51 | 10.1% | 9.7% | 23.1% | 51.9% | 90.9% | 45.5% | `delta=0.15;dte=14` (36.4%) |
| cash_secured_put † | VOO | 11 | 126 | 1.50 | 0.76 | 10.5% | 15.1% | 19.4% | 34.0% | 90.9% | 27.3% | `delta=0.15;dte=30` (72.7%) |
| cash_secured_put † | IBB | 21 | 173 | 1.16 | 0.49 | 8.5% | 11.0% | 14.7% | 39.8% | 90.5% | 42.9% | `delta=0.15;dte=30` (33.3%) |
| cash_secured_put † | QQQ | 22 | 242 | 1.10 | 0.65 | 9.7% | 14.5% | 22.2% | 53.4% | 90.9% | 40.9% | `delta=0.15;dte=14` (31.8%) |
| long_straddle † | DIA | 22 | 269 | 0.88 | 0.51 | 5.3% | 9.7% | 6.3% | 51.9% | 95.5% | 27.3% | `close_dte=14;dte=60;profit_take=0.5;stop_mult=0.5` (27.3%) |
| cash_secured_put † | VRTX | 22 | 262 | 0.94 | 0.58 | 13.3% | 19.8% | 23.0% | 67.7% | 95.5% | 40.9% | `delta=0.15;dte=14` (40.9%) |
| cash_secured_put † | IWM | 22 | 227 | 0.75 | 0.39 | 9.7% | 8.6% | 31.8% | 58.6% | 86.4% | 40.9% | `delta=0.15;dte=14` (27.3%) |
| long_straddle † | VOO | 11 | 100 | 1.09 | 0.76 | 6.0% | 15.1% | 3.0% | 34.0% | 90.9% | 9.1% | `close_dte=14;dte=60;profit_take=0.5;stop_mult=0.5` (27.3%) |
| cash_secured_put † | MSFT | 22 | 226 | 0.95 | 0.62 | 10.0% | 16.0% | 19.1% | 57.9% | 90.9% | 40.9% | `delta=0.15;dte=30` (50.0%) |
| macd | MSTR | 22 | 183 | 0.74 | 0.45 | 27.8% | 11.6% | 59.8% | 89.3% | 63.6% | 54.5% | `fast=16;signal=12;slow=35;trend_filter=0` (22.7%) |
| cash_secured_put † | AMZN | 10 | 125 | 0.93 | 0.67 | 10.6% | 20.8% | 20.2% | 56.1% | 90.0% | 20.0% | `delta=0.15;dte=30` (40.0%) |
| turn_of_month | META | 10 | 115 | 0.78 | 0.53 | 22.8% | 17.1% | 56.4% | 76.7% | 80.0% | 60.0% | `days_after=3;days_before=5` (30.0%) |
| cash_secured_put † | SPY | 22 | 235 | 0.77 | 0.53 | 7.7% | 10.5% | 29.8% | 55.2% | 86.4% | 40.9% | `delta=0.15;dte=30` (40.9%) |
| bollinger | IWM | 22 | 75 | 0.62 | 0.39 | 5.4% | 8.6% | 13.0% | 58.6% | 86.4% | 50.0% | `k=1.5;max_days=10;period=10;trend=100` (13.6%) |
| cash_secured_put † | BIIB | 22 | 259 | 0.54 | 0.33 | 9.7% | 7.1% | 41.2% | 76.2% | 90.9% | 59.1% | `delta=0.15;dte=14` (31.8%) |
| cash_secured_put † | META | 10 | 102 | 0.69 | 0.53 | 13.6% | 17.1% | 43.8% | 76.7% | 90.0% | 30.0% | `delta=0.15;dte=14` (40.0%) |
| cash_secured_put † | XBI | 16 | 186 | 0.64 | 0.52 | 7.6% | 13.9% | 18.6% | 63.9% | 87.5% | 37.5% | `delta=0.15;dte=14` (37.5%) |
| rsi2 | SPY | 22 | 216 | 0.63 | 0.53 | 5.9% | 10.5% | 10.8% | 55.2% | 90.9% | 27.3% | `exit_sma=5;rsi_entry=15;trend=100` (18.2%) |
| rsi2 | IWM | 22 | 114 | 0.46 | 0.39 | 4.5% | 8.6% | 10.7% | 58.6% | 81.8% | 45.5% | `exit_sma=10;rsi_entry=5;trend=150` (18.2%) |
| donchian | MSTR | 22 | 62 | 0.52 | 0.45 | 8.7% | 11.6% | 47.5% | 89.3% | 72.7% | 40.9% | `atr_n=10;entry=20;exit=10;stop_atr=2` (13.6%) |
| turn_of_month | NFLX | 20 | 235 | 0.80 | 0.76 | 20.6% | 30.6% | 41.7% | 82.0% | 90.0% | 45.0% | `days_after=1;days_before=5` (15.0%) |
| turn_of_month | MU | 22 | 263 | 0.61 | 0.58 | 16.8% | 20.2% | 54.7% | 90.9% | 63.6% | 45.5% | `days_after=3;days_before=3` (18.2%) |
| covered_call † | MSFT | 22 | 270 | 0.64 | 0.62 | 8.7% | 16.0% | 24.7% | 57.9% | 86.4% | 27.3% | `delta=0.7;dte=30` (40.9%) |
| covered_call † | IBB | 21 | 190 | 0.51 | 0.49 | 7.1% | 11.0% | 25.1% | 39.8% | 85.7% | 47.6% | `delta=0.7;dte=30` (19.0%) |
| rsi2 | AMZN | 22 | 227 | 0.72 | 0.72 | 11.0% | 24.2% | 19.6% | 65.3% | 90.9% | 36.4% | `exit_sma=3;rsi_entry=10;trend=300` (18.2%) |
| cash_secured_put † | INTC | 22 | 243 | 0.32 | 0.32 | 5.7% | 6.7% | 51.6% | 70.8% | 77.3% | 50.0% | `delta=0.15;dte=14` (31.8%) |
| macd | AAPL | 22 | 195 | 0.95 | 0.95 | 19.8% | 31.0% | 27.3% | 60.9% | 100.0% | 22.7% | `fast=16;signal=12;slow=35;trend_filter=0` (18.2%) |

## What failed

- **Credit spreads and condors** (`iron_condor`, `bull_put_spread` †): 0/36 symbols beat B&H on Sharpe, median CAGR -0.6% and +0.7%, no better than cash (average yield about 2%). The model's per-leg half-spread, $0.65 per contract and the 2%-of-equity sizing eat the credit; the stop-loss variants help little. In-sample they also look negative, so this is a cost problem, not overfitting.
- **Defined-risk stock hedges** (`collar`, `protective_put` †): 0/36 beat B&H Sharpe; the put premium costs more than the drawdown it removes on these names.
- **Mean reversion on single stocks** (`bollinger` Sharpe 0.13, `rsi2` 0.29 vs B&H 0.57): small positive on SPY/IWM/AMZN, negative or flat on the speculative names (highrisk `rsi2` 0.07, `bollinger` 0.04).
- **Seasonality**: `sell_in_may` 3/37 and `turn_of_month` 5/37 beat B&H Sharpe; `turn_of_month` is negative on highrisk (-3.9% CAGR).
- **Trend on biotech**: `golden_cross` has a 70.9% median drawdown there (B&H 67.7%): whipsaw plus gap-downs on trial readouts. `macd` and `donchian` are no better on Sharpe.
- **Parameter tuning**: see finding 4. The optimum moves almost every year (`distinct_cfgs` is typically 8 to 12 of 22 folds) and is usually not better than the default.
- **Multi-asset tilts**: `dual_momentum`, `sector_rotation`, `tsmom` and `faber_gtaa` match or trail plain 1/N rebalancing on Sharpe almost everywhere; the exceptions cut drawdown (`faber_gtaa` index: max DD 18.7% vs 54.1%; tech: 30.0% vs 46.6%) at the cost of CAGR. In `assets` every tilt trails 1/N except 60/40 and the permanent portfolio, which tie it. `sector_rotation` with `top_n=1` on biotech: 94% drawdown.
- **Young tickers** (COIN, RIVN, AFRM, UPST, SOFI, HOOD, PLTR...) have 3 to 4 folds. Their numbers are shown but carry little weight.

## What to give the agents as defaults

Only things with real-price evidence, plus one clearly labelled hypothesis.

| Use | Strategy and parameters | Why | Limits |
|---|---|---|---|
| Default risk overlay for any long equity idea | `vol_target`, catalog defaults (target 12% vol, EWMA 0.94, 10% band) | Median max DD 30% vs 66%, Calmar 0.30 vs 0.22 on 37 symbols; tuned parameters did not beat the defaults (median Sharpe 0.55 both) | Lower CAGR than B&H; long-only, never levers up |
| Drawdown-first trend following on high-beta names | `donchian` defaults (20/10, 2 ATR stop) | DD 16% vs 66% median; wins Calmar on 22/37 | Sharpe and CAGR below B&H; best on MSTR/MARA-style names, weak on biotech |
| Index trend filter | `golden_cross` 50/200 default | Median DD 55.6% vs 66.4%, but Sharpe 0.43 vs 0.57 and the default beats the tuned pick | Marginal; only as a regime flag |
| Hypothesis to verify on the live chain | † `cash_secured_put`, 15-delta, 30 DTE, liquid large caps or index ETFs, size within the 5% position limit | Best OOS Sharpe and Calmar in the model on 24/36 and 27/36 symbols | Synthetic prices with a built-in premium; check real IV, spread and assignment before trusting it. Tail risk is the stock's gap |
| Baskets | `equal_weight` as the null; `faber_gtaa` (10 months) only as a defensive tilt | Nothing beats 1/N on Sharpe; Faber halves drawdown for lower CAGR | Do not rank agents' picks against SPY alone: use 1/N of the same names |

Do not give the agents: `iron_condor`, `bull_put_spread`, `collar`, `protective_put`, `sell_in_may`, `bollinger`, `macd`, or any "optimised" parameter set from this lab. If an agent proposes a trade from one of these, `bm-risk` still has the final say; the lab only says the idea has not paid in the model.

## Caveats

1. **Survivorship and selection bias.** All tickers are alive and large today. Equal-weight B&H of the ten mega-cap tech names returns 34% a year with a 1.04 Sharpe over the 2017-2026 OOS window because we picked the winners in hindsight. The high-volume 15 were chosen by recent volume. No delisted names (LEH, SIVB, BBBY...) are included, which flatters everything long-only, trend filters included.
2. **Options are modelled, not observed.** Black-Scholes European prices; vol is 0.9 x VIX for SPY and 1.1 x 20-day realised vol for every other symbol (a fixed premium to realised that real markets do not guarantee); a fixed skew; no early exercise; constant 1.5% dividend yield; no earnings or event IV; assumed half-spreads. Cash-settled short options. Put-writing results depend directly on the volatility-risk-premium assumption.
3. **Single path.** 2005-2026 contains two large bull markets, a financial crisis, a COVID crash and a 2022 bear. 22 annual folds is one realisation, and consecutive folds share the same macro regime.
4. **No transition costs between folds.** The chosen config's state at a fold boundary is the one it would have had running continuously; re-positioning when the optimiser switches configs is not charged.
5. **Multiple comparisons.** About 28,500 backtests over 600 jobs. The best-pair tables and the robust list are maxima; only the breadth table (medians and counts over all symbols) is reasonably safe from selection.
6. **Single-symbol, fully invested sizing.** Strategies hold 100% of equity in one symbol (as the engine defines them). Real use would be 5% positions under `bm-risk`, which changes the dollar drawdown but not the relative results.
7. **Adjusted prices.** Dividend-adjusted history lowers old prices, so early strikes and the $15 price floor are on adjusted levels.
8. **Costs are assumptions.** Tier slippage and option spreads are round numbers; the 10 bp tier probably flatters COIN/MARA/RIOT in 2021 and 2022.
9. **Yahoo.** Keyless and unofficial; a symbol that fails would be listed in `data_gaps.csv` (none did this run). Volumes for ADRs and ETFs are as reported.
10. **Short histories.** Folds for COIN, RIVN, SOFI, AFRM, UPST, PLTR, BNTX, MRNA are 3 to 5; `Folds` is in every table.

**Not tested:** real option chains or IV history; intraday behaviour; multi-leg adjustment rules; delisted symbols; shorting (the engine is long-only); leveraged ETFs; assignment risk and dividends on short calls; portfolio-level combinations of strategies; transaction taxes.

## Files

| File | Content |
|---|---|
| `docs/lab/<universe>.csv` | One row per strategy x symbol (x scorer): OOS, B&H and default-parameter statistics, configs tried, folds, modal config |
| `docs/lab/<universe>_folds.csv` | Every fold of the Sharpe-selected run: chosen config, in-sample score, OOS and B&H returns |
| `docs/lab/tables_<universe>.md`, `summary.md` | The generated tables used above (Sharpe- and Calmar-selected) |
| `docs/lab/data_summary.csv`, `data_gaps.csv`, `highvol_selection.csv`, `skipped.csv` | Data coverage, failures, high-volume ranking, skipped jobs |
| `crates/bm-lab/` | The library (grid, walk-forward, stats, reports); `crates/bm-app/src/bin/bm-lab.rs` is the thin binary |

CSV columns: `oos_*` the walk-forward result, `bh_*` the benchmark over the same windows, `default_*` the catalog defaults over the same windows; stats are `total, cagr, vol, sharpe, sortino, maxdd, calmar`.
