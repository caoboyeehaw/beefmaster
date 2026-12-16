# Strategy lab

Walk-forward research over the whole `bm-backtest` catalog: every single-symbol equity and options strategy on 37 tickers (the volatility-index rules on the four index ETFs), every multi-asset strategy on a basket per universe (now including 50 large caps for the stock-factor strategies, and six ETF pairs), plus 11 defined-risk option-spread structures (round three), with the parameters min-maxed in-sample and **scored only on data the optimiser never saw**. Everything here is reproducible from `docs/lab/*.csv`.

**Read this first**

- All numbers are out-of-sample (OOS) unless a column says otherwise, after costs, over the same calendar windows as buy-and-hold (B&H) of the same symbol.
- **Options results use synthetic prices** (Black-Scholes with a vol model: 0.9 x `^VIX` for SPY, 1.1 x 20-day realised vol for everything else, plus a fixed skew that is scaled down below 20% ATM vol so vertical spreads cannot price above their width: see finding 11). There are no free historical option chains. They are marked † in every table. Treat them as hypotheses to check against the live chain, never as evidence of an edge.
- Today's tickers only: the universes are survivors and winners (NVDA, META, MSTR, MU...). B&H on them is flattered, and so is anything that stays long them.
- Paper money only. Nothing in this lab has a real-money path.

## Reports and progress

Research progress and reports are filed in the Research dump, `docs/research-dump/`, which the
app shows in the Lab tab (see the README). Every report is a new entry, titled
`Round <N>, <topic>`; a report is never added to an earlier entry. (Rounds 1 to 26 were first
posted as GitHub issues #3, #5, #7, #9, #11 and #13 and were moved into the dump whole.) Each
report links the files here that hold the evidence; this document and `docs/lab/` stay the
source of truth for the numbers. `bm-lab report` drafts the report in the template's shape
(`docs/lab/REPORT.md`, with `--pr` and `--next` for the Code and Next sections) from the lab's CSVs.
Charts are required in every report as proof of work: `bm-lab report` writes them to
`docs/lab/report/*.svg`, and `bm-lab dump add --body docs/lab/REPORT.md` copies them into the
dump with the report.

## Headline findings

Medians across all 37 single symbols (`docs/lab/summary.md` has the full table; per-universe tables follow below).

| Finding | OOS evidence |
|---|---|
| **1. `vol_target` is the only real-price strategy that keeps B&H-class risk-adjusted return while halving the drawdown.** | Median Sharpe 0.55 vs B&H 0.57; median max drawdown 30.0% vs 66.4%; median Calmar 0.30 vs 0.22; beats B&H Calmar on 24 of 37 symbols (Sharpe on 15 of 37). Cost: lower CAGR (9.7% vs 14.5%). |
| **2. `donchian` is crash insurance, not alpha.** | Median max drawdown 16.4% vs 66.4%, Calmar 0.25 vs 0.22 (beats B&H Calmar on 22 of 37), but Sharpe 0.29 vs 0.57 and CAGR 4.7% vs 14.5%. Worth it only where the drawdown matters more than the return (MSTR: DD 47.5% vs 89.3%, Sharpe 0.52 vs 0.45). |
| **3. † `cash_secured_put` (15-delta, 14-45 DTE) is still the best options idea, but only at buy-and-hold Sharpe with half the drawdown, in the model.** | Median Sharpe 0.59 vs 0.54, max drawdown 28.9% vs 61.8%; beats B&H Sharpe on 19 of 36 and Calmar on 25 of 36. The default parameters (15-delta, 30 DTE) score 0.71, higher than the walk-forward pick. SPY, the only symbol priced from real VIX: Sharpe 0.46 vs 0.53, CAGR 5.1% vs 10.5%, DD 29.3% vs 55.2% (the four index ETFs: 0.46 to 0.54 vs B&H 0.39 to 0.65). The non-SPY symbols price off 1.1 x realised vol, a built-in volatility risk premium, so they overstate it. It gives up upside. Before the smile fix (finding 11) this row read 0.71 and SPY 0.77. |
| **4. Grid-searching parameters adds almost nothing out of sample. Keep the catalog defaults.** | The walk-forward pick beat the untouched default parameters on only 19/37 (golden_cross), 21/37 (turn_of_month), 15/37 (donchian), 14/37 (rsi2), 13/37 (macd), 17/37 (vol_target) symbols. Best in-sample Sharpe to OOS fold Sharpe (median): rsi2 1.03 to 0.31, bollinger 1.00 to 0.17, golden_cross 0.77 to 0.34, donchian 0.69 to 0.17. |
| **5. Short-premium spreads lose money after costs; hedged stock (collar, protective put) is dead weight.** | † `iron_condor` median Sharpe -1.16 and † `bull_put_spread` -0.92 (0/36 beat B&H Sharpe). † `collar` 0.11 and † `protective_put` 0.30 vs B&H 0.54, 0/36 beat B&H Sharpe. Round three (finding 10) tests wide wings, trend and vol-rank gates, flies, calendars and diagonals: the same result. |
| **6. Round two (15 literature strategies, S36-S50): none beats buy-and-hold Sharpe across the board, the useful ones cut drawdown.** | `trend_ensemble` (1/3/12-month votes, vol-capped): median Sharpe 0.47 vs B&H 0.57, max drawdown 38.8% vs 66.4%, beats B&H Calmar on 21 of 37; default parameters 0.45, tuned 0.47. `xs_momentum` (12-1) on 50 large caps: Sharpe 0.66 = 1/N 0.66, max drawdown 34.8% vs 60.5%, CAGR 13.0% vs 15.2%, beats 1/N in 32% of folds. `vrp_timing`: Sharpe 0.60 vs 0.52 on the 4 index ETFs (3 of 4), drawdown 39.4% vs 54.3%. |
| **7. Weekly reversal, pairs, and the VIX term-structure and spike rules did not pay.** | `st_reversal` Sharpe 0.45 vs 0.66 on 50 large caps (max drawdown 60%, 49 configs searched); `pairs_ratio_reversion` beat 1/N on Sharpe in 1 of 6 ETF pairs; `vix_term_structure` 0.68 vs 0.77 and `vix_spike_reversion` 0.34 vs 0.52 (0 of 4 index ETFs each). `kama_trend` 0.37, `double_sevens` 0.35 and `keltner_breakout` 0.24 vs 0.57. |
| **8. † Neither the VRP gate nor the wheel improves on plain put-writing under the corrected model.** | `vrp_put_write` (15-delta put only when VIX minus 20-day realised vol exceeds a gate): median OOS Sharpe 0.45 vs 0.53 for plain `cash_secured_put` on the same 4 index ETFs (SPY 0.72 vs 0.46, QQQ 0.53 vs 0.53, DIA 0.37 vs 0.54, IWM -0.06 vs 0.53), so the gate helps SPY only. `wheel` median Sharpe 0.54 = B&H 0.54, max drawdown 40.4%: below plain put-writing (0.59, 28.9%) because the covered-call leg adds stock risk. |
| **9. The synthetic option model matches the real Cboe PutWrite index in aggregate.** | At the money, 30 DTE, SPY, 2000 to 2026: model CAGR 6.5%, Sharpe 0.40, max drawdown 37.4%; real `^PUT` 6.8%, 0.38, 37.1% (`docs/lab/index_check.md`). The model's volatility is lower (13.1% vs 15.6%). It validates the at-the-money premium level, not the 15-delta skew. |
| **10. Round three (11 defined-risk spread structures, S51-S61): none beats buy-and-hold, and 9 of 11 have negative out-of-sample Sharpe.** | Median Sharpe over 36 symbols: `leaps_trend_call` 0.21, `jade_lizard` 0.14, `pmcc` -0.17, `call_debit_spread` -0.30, `vol_regime_spreads` -0.54, `calendar_spread` -0.65, `trend_put_spread` -0.91, `iron_fly` -1.10, `filtered_iron_condor` -1.13, `call_butterfly` -1.29, `broken_wing_butterfly` -1.33, vs B&H 0.54. Best single result: † `filtered_iron_condor` on SPY, Sharpe 0.67 vs 0.53 at 2.5% CAGR and 4.8% max drawdown (in-sample fold Sharpe 1.35, out-of-sample 0.90). Without option costs the pmcc, calendar and filtered condor on SPY improve a lot (0.22 to 0.94, 0.25 to 1.09, 0.52 to 0.92), so costs are much of the story; the rest is a thin modelled premium. See the round-three section. |
| **11. The old skew was not arbitrage-free, and fixing it lowered every put-writing number.** | At low vol a dollar of strike moved the smile so steeply that call and put prices stopped being monotonic in strike (a call spread could mark up to 40% above its width at 6% vol). The smile is now scaled by `min(1, ATM vol / 20%)`, which removes it (test: `vertical_spreads_never_exceed_their_width`). The ATM put-write still matches `^PUT`, but 15-delta puts collect less skew premium: plain `cash_secured_put` median Sharpe fell from 0.71 to 0.59, `vrp_put_write` from 1.18 to 0.45, `wheel` from 0.66 to 0.54. Residual: the smile is still not butterfly-convex beyond about 3 standardised units, so a fly can mark slightly below zero after a large gap. |

Also notable: on the speculative names trend filters do help a little (`macd` MSTR OOS CAGR 27.8% vs 11.6% B&H, Sharpe 0.74 vs 0.45, max DD 59.8% vs 89.3%), `turn_of_month` and `sell_in_may` have no stable edge, and no strategy beat B&H Sharpe on a majority of symbols except the † put-writing one.

## How to rerun

```powershell
cargo run --release -p bm-app --bin bm-lab -- --universe all
```

5%-a-day search over the last six months (round four):

```powershell
cargo run --release -p bm-app --bin bm-lab -- target --window 126 --holdout 42 --target-daily 0.05
```

It takes about 20 seconds with a warm cache (9,614 backtests) and writes `docs/lab/target-5pct.md`, `target_configs.csv` and `target_wf.csv`.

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

Data is cached in `.beefmaster/cache` (or `$BEEFMASTER_HOME/cache`). The full run took about 13 minutes on 16 threads with a warm cache (about 121,000 backtests in 1,286 jobs); the first run also downloads about 128 symbols from Yahoo. Yahoo data moves every day, so a rerun changes the last digits.

## Method

**Data.** Keyless Yahoo daily bars via `bm_data::Yahoo`, `2000-01-01` to `2026-12-08`, about 128 series (the 65 high-volume candidates, the listed universes, 50 large caps, 12 pair ETFs, `^VIX3M`, `^PUT`, `^VIX`, `^IRX`, `AGG` and the asset-allocation ETFs), no download failures (`docs/lab/data_gaps.csv`). OHLC are split- and dividend-adjusted by the engine. Signals are computed at the close of day t and filled at the open of t+1.

**Universes** (daily bars, longest history Yahoo has; first bar per symbol in `docs/lab/data_summary.csv`):

| Universe | Symbols |
|---|---|
| index | SPY, QQQ, IWM, DIA |
| tech (mega) | AAPL, MSFT, NVDA, GOOGL, AMZN, META, TSLA, AMD, AVGO, NFLX |
| highrisk | COIN, MSTR, PLTR, SMCI, MARA, RIOT, SOFI, RIVN, UPST, AFRM |
| biotech | XBI, IBB, MRNA, VRTX, REGN, BIIB, CRSP, NVAX, SRPT, BNTX |
| highvol | top 15 by average dollar volume (below) |
| assets | the ETFs the multi-asset strategies were designed for (SPY, EFA, IEF, VNQ, GLD, VTI, DBC, AGG, TLT, SHY, nine sector SPDRs) |
| largecap | 50 liquid US large caps with history from before 2005 (`LARGECAP` in `universe.rs`): basket strategies only (the four factor strategies and the existing basket ones), no single-symbol jobs. Survivors by construction |
| pairs | EWA/EWC, GLD/SLV, SPY/IWM, XLP/XLU, EFA/EEM, TLT/IEF for `pairs_ratio_reversion` (benchmark: monthly 50/50) |
| sp500pit | S&P 500 members as of `--from` (point-in-time, `bm_data::membership`, from fja05680/sp500), not today's list: basket strategies only, like largecap. Opt-in, not part of `all`. Only members with full price history over the window can sit in a basket (the engine intersects calendars), so the rest are counted in `sp500pit_members.csv` and the tables are still an upper bound |

**How the high-volume 15 were picked.** A hand-made pool of 65 liquid US stocks and ETFs (`HIGHVOL_POOL` in `crates/bm-lab/src/universe.rs`; leveraged, inverse and volatility products are excluded as path-decay instruments) was ranked by mean `close x volume` over the last 60 sessions of Yahoo data. The top 15 (all ranks in `docs/lab/highvol_selection.csv`): SPY ($37.3B/day), NVDA (36.5), QQQ (31.8), MU (25.9), AMD (15.7), AAPL (14.7), TSLA (13.9), META (13.8), MSFT (12.9), AMZN (11.0), GOOGL (10.4), INTC (9.9), AVGO (8.7), IWM (7.0), VOO (6.1). The pool is my list, not an exchange-wide screen, so a name I did not think of could be missing, and ranking by recent volume selects today's most-traded names (a look-ahead into the past).

**Strategies.** Single-symbol equity: `golden_cross`, `macd`, `donchian` (trend), `rsi2`, `bollinger` (mean reversion), `vol_target`, `turn_of_month`, `sell_in_may` (seasonality). Options †: `covered_call`, `cash_secured_put`, `bull_put_spread`, `iron_condor`, `collar`, `protective_put`, `long_straddle`. Multi-asset, one basket per universe: `equal_weight`, `tsmom`, `faber_gtaa`, `risk_parity`, `sector_rotation`, and `dual_momentum` on the basket's two most-traded names plus `AGG` (not the canonical SPY/EFA/AGG, which runs in `assets`). `assets` also runs `sixty_forty` and `permanent_portfolio`. Baskets use two cuts: *core* (members with bars before 2016; highrisk core is therefore only MSTR, SMCI, MARA, and biotech core drops MRNA, CRSP, BNTX) and *all* (every member, so the common history starts when the youngest member listed; few folds, low confidence). `buy_hold` is the benchmark, not a candidate. **Round three** (S51-S61, defined-risk spreads, see its section): all eleven run as single-symbol strategies on every optionable symbol. **Round two** (S36-S50, see the next section): single-symbol `ibs_reversion`, `double_sevens`, `keltner_breakout`, `kama_trend`, `trend_ensemble` on all 37 symbols; `vix_term_structure`, `vix_spike_reversion`, `vrp_timing` and † `vrp_put_write` on the four index ETFs only (they read the S&P 500 volatility index); † `wheel` on every optionable symbol; baskets `xs_momentum`, `high52_momentum`, `low_vol_stocks`, `st_reversal` on every basket and on the large-cap universe; `pairs_ratio_reversion` on six pairs. `vix_term_structure` starts when `^VIX3M` does (July 2006), so its out-of-sample window starts in August 2009 (17 folds).

**Grid.** `crates/bm-lab/src/grid.rs` lists the axes per strategy (3 to 5 values each, always including the catalog default as config 0). Position-sizing knobs (`risk_pct`) stay at their defaults so a config cannot win by simply taking more risk. Orderings the strategies do not validate (fast < slow, exit < entry) are filtered. Spread widths for the older spreads are scaled to the symbol's median price; round-three structures use widths as a share of spot. Configs tried per job: 10 to 217 (column `configs_tried`); about 121,000 backtests in total.

**Walk-forward.** Each config is backtested once over the full history. For fold k: pick the config with the best score on a 3-year in-sample window, then keep only that config's returns for the next 1 year, roll forward 1 year, repeat. Stitching the kept windows gives one OOS return series per job, which is what every headline number measures. Histories shorter than 6.5 years get a 6-month warm-up and a 2-year in-sample window; jobs with fewer than 2 folds are skipped (`docs/lab/skipped.csv`: SMCI options, whose split-adjusted price was below the option minimum until 2023). For long histories the first OOS window starts 5 years after the first bar (2-year warm-up plus 3-year in-sample). SPY OOS runs 2005-01 to 2026-12 (22 folds).

**Scoring.** In-sample objective is Sharpe (excess over `^IRX`) or Calmar (CAGR / max(drawdown, 5%)), both after costs; the tables use Sharpe-selected rows, the Calmar-selected rows are in the CSVs and `docs/lab/tables_*.md`. The two objectives give nearly the same medians (`summary.md`). Ties go to the catalog default.

**Costs.** Stock commission 0.5 bp (regulatory-fee stand-in). Slippage per side by liquidity tier: liquid ETFs 2 bp, large caps 3 bp, speculative and small-cap names (COIN, MSTR, PLTR, SMCI, MARA, RIOT, SOFI, RIVN, UPST, AFRM, MRNA, CRSP, NVAX, SRPT, BNTX...) 10 bp; baskets pay the worst member's tier. Options: $0.65 per contract per leg, half-spread of 2.5% / 4% / 8% of mid by the same tiers (floor $0.025). Cash earns `^IRX`.

**Options specifics.** Options strategies only start trading once the (adjusted) underlying price is at least $15, because the engine lists strikes $0.50 apart below $25 and $1 apart above, which is too coarse for delta selection on a cheap stock; this is also why SMCI (price below $15 until 2023) has no options result. Spread widths are fixed dollars in the engine, so they are scaled to the symbol's median price over the traded window; on names that moved 10x (NVDA, TSLA, AMD) the width is wrong at one end of the history. Positions are sized by the strategy's own rule (`risk_pct` 2% of equity at risk per trade for the older spreads and straddles, 3% to 10% for round three, a long call-stock substitute 30%; fully cash-secured for puts; 100 shares per contract for covered strategies). Because of that sizing, credit-spread CAGR is small by construction: compare their Sharpe, Calmar and drawdown, not their CAGR, with B&H.

**Benchmark.** Single symbol: B&H of the same symbol over the same OOS windows. Baskets: monthly 1/N of the same symbols (`equal_weight`). The CSV also holds the default-parameter OOS result of every strategy so you can see what the optimiser added.

**Overfitting guards.** (1) Walk-forward: the winner is picked without seeing its test year. (2) Headline = OOS only, with `configs_tried` next to it. (3) `distinct_cfgs` and `modal_share` show how unstable the optimum was; a different winner almost every year means the grid is fitting noise. (4) `folds_beat_bh` and `folds_profitable` show whether a good total came from one lucky year. (5) Default parameters are scored on the same folds. (6) The "robust" gate below needs 8+ folds, 30+ OOS trades, better Sharpe and Calmar than B&H, and 60% profitable folds. The tables of best pairs are still the maximum over hundreds of tries, so read the breadth table (all symbols) before any single pair.

## Two engine bugs found and fixed first

The first full run produced absurd options numbers (a cash-secured put on SPY compounding to 10^17, covered calls with 100%+ drawdowns), so I traced them before trusting anything. Both are in `crates/bm-backtest`; the lab results below are from the fixed engine.

1. **Skew blow-up picked absurd strikes** (`optmodel.rs`). The quadratic skew was unbounded in standardised moneyness, so a strike 10+ sigma out on a short expiry got a vol of several hundred percent, delta stopped being monotonic in strike, and the delta search for a "15-delta" 14-day put on SPY returned a strike at 65% of spot (booking about 13% of risked capital per two-week trade, compounding to 10^17). The skew now clamps at +-3 standardised units (`SKEW_X_MAX`). Tests: delta is monotonic in strike across vols and expiries; low-delta strikes stay near the money.
2. **Hidden margin on covered strategies** (`engine.rs`). Short calls are cash-settled while the shares are kept, so every rally booked a cash loss and the account silently borrowed; protective puts and collars financed premiums the same way. A rally followed by a crash drove equity negative (drawdowns over 100% in dozens of results). The engine now enforces no margin: whenever option flows or settlement leave cash negative, it sells shares at that bar's open (fills) or close (settlement), which is what assignment followed by re-buying leaves. Regression test: a 3x rally then 80% collapse keeps equity positive for covered call, collar and protective put (it fails without the fix). Also, `TradeRecord.ret` for covered-share combos no longer divides by zero risk.

3. **Round three: the smile priced vertical spreads above their width** (`optmodel.rs`). Building the butterflies and spreads exposed that the quadratic smile at low ATM vol gave a call spread a value up to 40% above its width (6% vol, 60 days) and a short-dated iron fly a loss of 1.3x its sized risk with every option cost set to zero. The smile is now multiplied by `min(1, ATM vol / 20%)` (worst remaining slope excess 0.4%, below one cent per dollar of strike). This also cut the premium on 15-delta puts for low-vol names, which is why every put-writing number moved (finding 11). Not fixed: butterfly convexity. Beyond about 3 standardised units the clamp in the smile can make a fly mark slightly below zero, so the defined-risk test for round three allows 3x the sized risk with option costs off. A second, separate effect: the half-spread is a share of mid, so closing deep in-the-money legs early (a stop-out) pays much more than closing near the money, and a stopped-out spread can lose more than its nominal maximum.

Everything else in the engine is untouched (plus: legs can now carry an `extra_days` expiry offset for calendars and diagonals, and `open_combo_physical` from round two).

## Round two: 15 strategies added from the literature (S36-S50)

A literature sweep (verified citations, in `docs/RESEARCH.md` section 1.G) picked strategies with published evidence that fit daily bars, long-only stock or cash, and defined-risk or cash-secured options; each was implemented, unit-tested, given a parameter grid and run through the same walk-forward as everything above. Results are out of sample, after costs, against B&H (single symbols) or 1/N of the same names (baskets).

| Strategy | Evidence | Tested on | OOS Sharpe | Benchmark Sharpe | OOS max drawdown | Benchmark max drawdown | Verdict |
|---|---|---|---|---|---|---|---|
| `trend_ensemble` | A: Hurst-Ooi-Pedersen 2017, Moskowitz-Ooi-Pedersen 2012 | 37 symbols (median) | 0.47 | 0.57 | 38.8% | 66.4% | Defensive: Calmar beats B&H on 21 of 37; Sharpe does not |
| `ibs_reversion` | B: preprint (arXiv 2306.12434) | 37 symbols | 0.38 | 0.57 | 42.3% | 66.4% | Index ETFs only: SPY 0.67 vs 0.53 with drawdown 15.7% vs 55.2% (CAGR 7.2% vs 10.5%) |
| `double_sevens` | C: practitioner (Connors 2008) | 37 symbols | 0.35 | 0.57 | 43.5% | 66.4% | No edge |
| `kama_trend` | C: practitioner (Kaufman 1995) | 37 symbols | 0.37 | 0.57 | 57.4% | 66.4% | No edge |
| `keltner_breakout` | C: practitioner (Keltner 1960) | 37 symbols | 0.24 | 0.57 | 38.2% | 66.4% | Worst of the new ones; SPY 0.04 |
| `vix_term_structure` | B: Johnson 2017 (variance risk), cash rule is a heuristic | 4 index ETFs, from 2009 | 0.68 | 0.77 | 33.5% | 35.9% | No value: B&H was strong and the drawdown is the same |
| `vix_spike_reversion` | B: Giot 2005 | 4 index ETFs | 0.34 | 0.52 | 16.7% | 54.3% | Few trades, low return; 0 of 4 beat B&H |
| `vrp_timing` | A: Bollerslev-Tauchen-Zhou 2009, Carr-Wu 2009 | 4 index ETFs | 0.60 | 0.52 | 39.4% | 54.3% | Modest: 3 of 4 beat B&H Sharpe; QQQ 0.74 vs 0.65 |
| † `wheel` | C: practitioner; built from Cboe PUT/BXM | 36 symbols | 0.54 | 0.54 | 40.4% | 61.8% | Beats B&H on 15 of 36, below plain `cash_secured_put` (0.59, 28.9%); default parameters 0.62 |
| † `vrp_put_write` | A for the signal (BTZ 2009), PUT index for the trade | 4 index ETFs | 0.45 | 0.52 | 23.2% | 54.3% | Helps on SPY only (0.72 vs 0.46 plain); worse than plain put-writing elsewhere (median 0.45 vs 0.53) |
| `xs_momentum` | A: Jegadeesh-Titman 1993 (long leg only) | 50 large caps vs 1/N | 0.66 | 0.66 | 34.8% | 60.5% | Same Sharpe as 1/N, drawdown cut by 40%; tech 0.91 vs 1.04, highvol core 1.05 vs 0.99 |
| `high52_momentum` | A: George-Hwang 2004 | 50 large caps vs 1/N | 0.67 | 0.66 | 46.8% | 60.5% | Level with 1/N; below it on tech (0.92 vs 1.04) and highvol (0.84 vs 0.99) |
| `low_vol_stocks` | A: Ang et al. 2006, Baker-Bradley-Wurgler 2011 | 50 large caps vs 1/N | 0.57 | 0.66 | 35.6% | 60.5% | Lower drawdown, lower return; best on the young high-risk names (3 folds, low confidence) |
| `st_reversal` | A: Lehmann 1990, Jegadeesh 1990 | 50 large caps vs 1/N | 0.45 | 0.66 | 60.1% | 60.5% | Fails after costs on every basket (negative CAGR on the young-ticker highrisk and biotech baskets) |
| `pairs_ratio_reversion` | A for the short-leg version (Gatev et al. 2006); long-only is weak | 6 ETF pairs vs 50/50 | 0.15 to 0.40 | 0.17 to 0.55 | 22% to 45% | 37% to 63% | Beats 50/50 on Sharpe only for GLD/SLV (0.28 vs 0.17); cuts drawdown on EWA/EWC (34% vs 63%) |

Evidence classes: A = peer-reviewed journal; B = single paper or preprint, partial support; C = practitioner rule with no independent test. Notes:

- **What changed in the engine.** `^VIX3M` is a new auxiliary series (strategies declare it in `optional_symbols`, so the app fetches it). The `wheel` needed real delivery: a lone short put or call opened with `open_combo_physical` settles by delivering 100 shares at the strike (put) or selling them at the strike (call) instead of cash-settling; every other options strategy still cash-settles. Tests: delivery in whole lots, no negative cash through a 5-year chop, the wheel cycle (put assigned, calls written, shares called away).
- **Defaults changed (one).** `wheel`: `put_delta` 0.2 to 0.15 and `above_basis` 1 to 0. The 15-delta put won most walk-forward selections (the same finding as plain put-writing), and "never write calls below the assigned strike" lost in-sample on most picks. The default-parameter median OOS Sharpe is 0.62, above the walk-forward 0.54, so the defaults were not hurt by the smile fix; caveat: they were chosen from the modal walk-forward picks of the earlier run, so that comparison is mildly in-sample. No other default changed in rounds two or three: nothing beat the current best (`vol_target`, 15-delta `cash_secured_put`) on a broad base, and tuned parameters again rarely beat the defaults.
- **Same-symbol put-writing comparison (4 index ETFs, OOS Sharpe).** `cash_secured_put`: SPY 0.46, QQQ 0.53, IWM 0.53, DIA 0.54. `vrp_put_write`: SPY 0.72, QQQ 0.53, IWM -0.06, DIA 0.37. `wheel`: SPY 0.48, QQQ 0.51, IWM 0.60, DIA 0.62. The VRP gate helps SPY, where the VIX is the model's own vol input, and hurts IWM, and the gate threshold itself is the most unstable parameter.
- **Option model check.** `docs/lab/index_check.md` compares the model's at-the-money 30-day SPY put-write with the Cboe PUT index (real SPX option prices) over 2000 to 2026:

| Series | CAGR | Vol | Sharpe | Max drawdown | Total return |
|---|---|---|---|---|---|
| `^PUT` (real chains) | 6.8% | 15.6% | 0.38 | 37.1% | 489% |
| Model (synthetic prices, our costs) | 6.5% | 13.1% | 0.40 | 37.4% | 451% |
| SPY buy and hold | 8.1% | 19.3% | 0.40 | 55.2% | 707% |

The aggregate matches, which supports the premium level; it says nothing about 15-delta strikes (skew) or single stocks (1.1 x realised vol), where the results stay hypotheses. Yahoo has no `^BXM` bars, so the covered-call side could not be checked.
- **Rejected after research** (reasons in `docs/RESEARCH.md` 1.G): overnight drift (trades every day; the engine fills only at the open and costs eat the edge), residual momentum (needs a factor model), quality (needs fundamentals), long-short betting-against-beta (shorting, leverage), Faber 10-month SMA and Moreira-Muir volatility targeting (already `faber_gtaa`, `vol_target`), Halloween and turn-of-month (already `sell_in_may`, `turn_of_month`), RSI(2) (already `rsi2`). Iron condors, flies and calendars were first rejected here for lack of a skew and term-structure model and were then built in round three with that limit stated.

## Round three: defined-risk option spreads (S51-S61)

Scope from the user: weight the lab toward option spreads and maximise out-of-sample Sharpe, with defined-risk, cash-secured or covered positions only, no margin and no shorting. Eleven structures were added in `crates/bm-backtest/src/strategies/spreads.rs` (sources in `docs/RESEARCH.md` 1.H), each with a parameter grid of 54 to 217 configs (delta, width as a share of spot, DTE ladder 14 to 60, profit target, trend filter, a vol-rank cap), run on every optionable symbol of the five single-symbol universes through the same walk-forward as everything else. Costs are the engine's: $0.65 per contract per leg and a half-spread of 2.5%/4%/8% of mid by liquidity tier. † Every number here uses synthetic option prices.

| Id | Structure | Entry gate | Exit |
|---|---|---|---|
| `trend_put_spread` | Bull put credit spread, delta and width searched | Close above SMA(n), 20-day vol rank below a cap, optional ladder of staggered positions | Profit target, 2x stop, time exit |
| `call_debit_spread` | Buy 0.5-0.65 delta call, sell 0.2-0.3 delta call | Same gates | Profit target, stop, time exit |
| `filtered_iron_condor` | Put and call credit spreads, wings 3-8% of spot | Vol rank inside a window; optional distance to SMA50 | 50-75% of credit, 2x stop, 21 DTE |
| `iron_fly` | Short ATM straddle, wings 3-8% of spot | Vol-rank cap, optional trend | 25-50% of credit, 14 DTE |
| `call_butterfly` | Long call butterfly, body at or above spot | Optional trend | Profit target, time exit |
| `broken_wing_butterfly` | Put BWB, far wing 1.5x to 3x the near wing | Trend, vol rank | Profit target, stop, 21 DTE |
| `jade_lizard` | Cash-secured put + short call spread, fully collateralised | Optional trend, vol rank | Profit target, time exit |
| `pmcc` | Diagonal: long 0.7-0.9 delta call 90-240 days out, short 0.2-0.3 delta front call | Close above SMA | Profit target, stop, back leg sold at the model bid at front expiry |
| `calendar_spread` | ATM call: sell front, buy 14-60 days later | Vol-rank cap | Profit target, 3 DTE |
| `vol_regime_spreads` | Uptrend: call debit spread if vol rank low, put credit spread if middling, cash if high | Vol rank, trend | Same as its components |
| `leaps_trend_call` | Long 0.7-0.9 delta call 90-240 DTE (stock substitute) | Close above SMA(100-200) | Trend break or 30-60 DTE |

The vol rank is where today's 20-day realised vol sits among the last 252 days (0 to 1). It stands in for IV rank because the synthetic IV is a multiple of realised vol; for SPY with a VIX series it is a close proxy.

### Result: all 36 optionable symbols

In-sample (IS) is the 3-year selection window's Sharpe of the config the optimiser picked, averaged over folds; out-of-sample (OOS) is the following year, averaged the same way ("fold mean"), and the stitched series Sharpe is the number used everywhere else in this document. Medians over symbols.

| Structure | Symbols | In-sample Sharpe (fold mean) | Out-of-sample Sharpe (fold mean) | Out-of-sample Sharpe (stitched) | B&H Sharpe | Beats B&H | OOS Sharpe above 0.3 | OOS MaxDD | B&H MaxDD | Most common walk-forward pick |
|---|---|---|---|---|---|---|---|---|---|---|
| `leaps_trend_call` † | 36 | 0.41 | -0.14 | 0.21 | 0.54 | 2/36 | 12/36 | 82.6% | 61.8% | `close_dte=30;delta=0.7;dte=90;trend=100` |
| `jade_lizard` † | 36 | 0.80 | 0.31 | 0.14 | 0.54 | 3/36 | 12/36 | 38.3% | 61.8% | `call_delta=0.15;delta=0.35;dte=45;profit_take=0.75;trend=0;width_pct=0.02` |
| `pmcc` † | 36 | 0.33 | -0.20 | -0.17 | 0.54 | 0/36 | 2/36 | 25.7% | 61.8% | `dte=45;long_delta=0.7;long_dte=240;short_delta=0.2;trend=0` |
| `call_debit_spread` † | 36 | 0.13 | -0.50 | -0.30 | 0.54 | 0/36 | 0/36 | 30.5% | 61.8% | `dte=60;long_delta=0.65;max_vol_rank=0.6;profit_take=1;short_delta=0.2;trend=0` |
| `vol_regime_spreads` † | 36 | -0.10 | -0.50 | -0.54 | 0.54 | 0/36 | 0/36 | 29.9% | 61.8% | `delta=0.2;dte=45;hi_rank=0.7;lo_rank=0.2;trend=0;width_pct=0.06` |
| `calendar_spread` † | 36 | -0.09 | -0.68 | -0.65 | 0.54 | 0/36 | 0/36 | 23.1% | 61.8% | `back_extra=60;dte=30;max_vol_rank=0.4;profit_take=0.5;trend=0` |
| `trend_put_spread` † | 36 | -0.11 | -0.68 | -0.91 | 0.54 | 0/36 | 0/36 | 22.6% | 61.8% | `delta=0.15;dte=45;max_vol_rank=1;profit_take=0.75;trend=0;width_pct=0.06` |
| `iron_fly` † | 36 | -0.50 | -0.75 | -1.10 | 0.54 | 0/36 | 0/36 | 50.8% | 61.8% | `dte=14;max_vol_rank=0.5;profit_take=0.25;trend=100;width_pct=0.08` |
| `filtered_iron_condor` † | 36 | -0.34 | -0.67 | -1.13 | 0.54 | 1/36 | 1/36 | 18.2% | 61.8% | `delta=0.07;dte=30;max_vol_rank=1;min_vol_rank=0.3;profit_take=0.75;width_pct=0.08` |
| `call_butterfly` † | 36 | -0.78 | -1.23 | -1.29 | 0.54 | 0/36 | 0/36 | 65.3% | 61.8% | `center_pct=0.02;dte=45;profit_take=0.5;trend=100;width_pct=0.02` |
| `broken_wing_butterfly` † | 36 | -0.56 | -0.73 | -1.33 | 0.54 | 0/36 | 0/36 | 56.0% | 61.8% | `delta=0.2;dte=30;profit_take=0.5;trend=0;wide_mult=1.5;width_pct=0.02` |

Reference rows, same columns:

| Structure | Symbols | In-sample Sharpe (fold mean) | Out-of-sample Sharpe (fold mean) | Out-of-sample Sharpe (stitched) | B&H Sharpe | Beats B&H | OOS Sharpe above 0.3 | OOS MaxDD | B&H MaxDD | Most common walk-forward pick |
|---|---|---|---|---|---|---|---|---|---|---|
| `cash_secured_put` † | 36 | 1.38 | 1.21 | 0.59 | 0.54 | 19/36 | 32/36 | 28.9% | 61.8% | `delta=0.15;dte=45` |
| `wheel` † | 36 | 1.26 | 1.08 | 0.54 | 0.54 | 15/36 | 29/36 | 40.4% | 61.8% | `above_basis=0;call_delta=0.4;dte=45;put_delta=0.15` |
| `iron_condor` † | 36 | -0.71 | -1.17 | -1.16 | 0.54 | 0/36 | 0/36 | 16.2% | 61.8% | `close_dte=7;delta=0.1;dte=60;profit_take=0.75;stop_mult=0;width=1` |
| `bull_put_spread` † | 36 | -0.22 | -0.80 | -0.92 | 0.54 | 0/36 | 0/36 | 7.4% | 61.8% | `close_dte=7;delta=0.2;dte=60;profit_take=0.75;stop_mult=0;width=1` |

How to read it:

- **In-sample Sharpe is above out-of-sample Sharpe for every structure, by 0.2 to 0.6** (`trend_put_spread` 0.57, `jade_lizard` 0.49, `calendar_spread` 0.59, `pmcc` 0.53, `broken_wing_butterfly` 0.17). The in-sample ranking broadly tracks the out-of-sample one, so the search mostly finds which structure is bad, not a good setting of a bad structure.
- **Nothing beats buy-and-hold on Sharpe on a majority of symbols**; the best of the eleven is 3/36 (`jade_lizard`). Eight of them have a smaller median drawdown than B&H's 61.8% (18% to 38%); `iron_fly`, `broken_wing_butterfly` and `call_butterfly` (51% to 65%) and `leaps_trend_call` (82.6%) do not.
- **Tuning helps only because the defaults are poor.** The walk-forward pick beats the catalog default on 26 to 35 of 36 symbols for the weak structures, but the picks are still negative: `trend_put_spread` -2.47 (default) to -0.91, `calendar_spread` -1.80 to -0.65, `call_debit_spread` -0.83 to -0.30. Compare plain put-writing, where the default (0.71) beats the pick (0.59).

#### Index ETFs only (SPY, QQQ, IWM, DIA)

| Structure | In-sample Sharpe (fold mean) | OOS Sharpe (fold mean) | OOS Sharpe (stitched) | B&H Sharpe | OOS MaxDD | B&H MaxDD |
|---|---|---|---|---|---|---|
| `wheel` † | 1.78 | 1.99 | 0.56 | 0.52 | 32.6% | 54.3% |
| `cash_secured_put` † | 1.96 | 1.90 | 0.53 | 0.52 | 28.6% | 54.3% |
| `leaps_trend_call` † | 0.63 | 0.23 | 0.41 | 0.52 | 69.9% | 54.3% |
| `pmcc` † | 0.65 | 0.27 | 0.19 | 0.52 | 19.3% | 54.3% |
| `call_debit_spread` † | 0.49 | 0.02 | 0.12 | 0.52 | 22.4% | 54.3% |
| `jade_lizard` † | 1.15 | 0.43 | 0.10 | 0.52 | 34.7% | 54.3% |
| `vol_regime_spreads` † | 0.31 | -0.25 | -0.09 | 0.52 | 24.3% | 54.3% |
| `bull_put_spread` † | 0.29 | 0.04 | -0.15 | 0.52 | 5.9% | 54.3% |
| `calendar_spread` † | 0.12 | -0.25 | -0.29 | 0.52 | 24.6% | 54.3% |
| `trend_put_spread` † | 0.29 | -0.21 | -0.44 | 0.52 | 17.1% | 54.3% |
| `filtered_iron_condor` † | 0.03 | -0.39 | -0.54 | 0.52 | 12.0% | 54.3% |
| `iron_condor` † | 0.03 | -0.58 | -0.64 | 0.52 | 17.0% | 54.3% |
| `iron_fly` † | -0.03 | -0.67 | -0.87 | 0.52 | 56.3% | 54.3% |
| `call_butterfly` † | -0.09 | -0.70 | -0.97 | 0.52 | 57.8% | 54.3% |
| `broken_wing_butterfly` † | -0.44 | -0.55 | -1.18 | 0.52 | 56.5% | 54.3% |

#### Best single symbols (round-three structures only)

| Structure | Symbol | Folds | In-sample Sharpe (fold mean) | OOS Sharpe (fold mean) | OOS Sharpe (stitched) | B&H Sharpe | OOS CAGR | OOS MaxDD | B&H MaxDD | Pick |
|---|---|---|---|---|---|---|---|---|---|---|
| `leaps_trend_call` † | AVGO | 7 | 0.69 | 0.59 | 0.74 | 0.96 | 33.6% | 62.1% | 48.3% | `close_dte=30;delta=0.7;dte=90;trend=100` |
| `leaps_trend_call` † | VOO | 11 | 0.88 | 0.59 | 0.70 | 0.76 | 26.6% | 63.9% | 34.0% | `close_dte=60;delta=0.7;dte=150;trend=200` |
| `jade_lizard` † | NVDA | 3 | 0.94 | 0.84 | 0.67 | 0.58 | 21.2% | 37.1% | 47.5% | `call_delta=0.15;delta=0.35;dte=30;profit_take=0.75;trend=0;width_pct=0.02` |
| `filtered_iron_condor` † | SPY | 22 | 1.35 | 0.90 | 0.67 | 0.53 | 2.5% | 4.8% | 55.2% | `delta=0.07;dte=30;max_vol_rank=1;min_vol_rank=0;profit_take=0.75;width_pct=0.08` |
| `jade_lizard` † | AMZN | 10 | 1.19 | 0.72 | 0.67 | 0.67 | 9.0% | 16.7% | 56.1% | `call_delta=0.15;delta=0.35;dte=45;profit_take=0.75;trend=0;width_pct=0.02` |
| `jade_lizard` † | PLTR | 4 | 1.00 | 0.64 | 0.65 | 1.54 | 17.4% | 26.2% | 48.2% | `call_delta=0.15;delta=0.35;dte=45;profit_take=0.75;trend=100;width_pct=0.04` |
| `jade_lizard` † | AVGO | 7 | 1.04 | 0.79 | 0.65 | 0.96 | 13.5% | 38.9% | 48.3% | `call_delta=0.3;delta=0.25;dte=14;profit_take=0.75;trend=100;width_pct=0.02` |
| `jade_lizard` † | BNTX | 3 | 1.04 | 0.92 | 0.62 | 0.04 | 13.1% | 21.5% | 33.9% | `call_delta=0.15;delta=0.15;dte=14;profit_take=0.75;trend=0;width_pct=0.04` |

Each row is the best of about 100 configs on one symbol, so it is an upper bound. Only the SPY `filtered_iron_condor` row also passes the lab's robustness gates (8+ folds, 30+ trades, profitable folds): it makes 2.5% a year with a 4.8% maximum drawdown, i.e. it is a small cash-plus position, not a return engine.

#### Why they lose

An in-sample illustration on SPY only (2000 to 2026, one configuration per structure, the most common walk-forward pick; not out-of-sample, shown to separate costs from the premium itself):

| Structure (SPY) | Sharpe with costs | Sharpe with no option costs | CAGR with / without | Trades |
|---|---|---|---|---|
| `cash_secured_put` (15-delta, 45 DTE) | 0.51 | 0.50 | 5.9% / 5.9% | 201 |
| `bull_put_spread` | -3.18 | -0.49 | -1.3% / 1.5% | 635 / 485 |
| `trend_put_spread` | -1.81 | -1.04 | -0.6% / 0.4% | 473 / 393 |
| `iron_condor` | -0.59 | -0.42 | 1.2% / 1.4% | 185 |
| `filtered_iron_condor` | 0.52 | 0.92 | 2.4% / 2.8% | 294 |
| `iron_fly` | -0.19 | 0.17 | 1.2% / 2.5% | 415 |
| `jade_lizard` | 0.48 | 0.39 | 6.9% / 6.0% | 244 |
| `call_debit_spread` | -0.11 | 0.12 | 0.9% / 2.6% | 167 |
| `pmcc` | 0.22 | 0.94 | 3.2% / 8.1% | 233 |
| `calendar_spread` | 0.25 | 1.09 | 2.9% / 6.2% | 195 |
| `leaps_trend_call` | 0.38 | 0.70 | 9.3% / 22.4% | 219 |

1. **The modelled premium is thin.** Single-name implied vol is 1.1 x realised and SPY's is 0.9 x VIX, so the volatility risk premium is about 10%, and the smile is flat in the quiet regimes where condors and credit spreads are entered. A defined-risk credit spread sized to 5% of equity at risk therefore earns 0.4% to 2.8% a year gross on SPY.
2. **Costs take the rest.** Four legs in and out cost $5.20 of commission plus half-spreads on every leg against credits of about $40 to $110 per unit in the cases checked; the diagonal and calendar pay a spread on the back leg every cycle. Costs cut the diagonal's Sharpe from 0.94 to 0.22 and the calendar's from 1.09 to 0.25.
3. **Debit structures pay theta with no edge.** Call debit spreads, butterflies and calendars profit only if the stock moves the right amount; the synthetic model has no mispricing for them to harvest (the calendar has no term structure at all), so what is left is the cost of holding them.
4. **What earns money here is long equity exposure.** `cash_secured_put` and the wheel are partly invested long positions with premium on top, and their Sharpe lands at buy-and-hold's (0.59 and 0.54 vs 0.54). `leaps_trend_call` is the same exposure levered, with an 82.6% median drawdown. The spreads that cap both the risk and the exposure cannot earn that, and cash earns about 2%.

#### Limits to keep in mind

- All of this is the synthetic model. Real chains would differ in three ways that matter here: real VRP is larger at high vol and in the index than the 10% modelled, real skew is steeper and carries more credit on the put side, and real calendars and diagonals earn or lose on term structure and vol-of-vol, which the model does not have. A real-chain test could move any of these results. What the lab shows is that, with the premium the model has and ordinary retail costs, spread structure alone does not produce edge.
- The smile is arbitrage-free for vertical spreads (tested) but not for butterflies in 3-sigma gaps, and early exits of deep in-the-money legs pay a proportional half-spread (finding 11, engine fix 3).
- The `pmcc` closes its diagonal at each front expiry, so every cycle re-buys the back leg; a version that keeps the LEAPS and only rolls the short call would pay less friction, but the engine does not support a short call covered by a separate long-call combo without margin.
- Defined risk is by construction (the engine sizes each trade from its worst-case loss). With option costs on, a stop-out can lose more than the nominal maximum (see engine fix 3), so treat `risk_pct` as the target, not a hard cap.

#### Best configuration per structure

None of the eleven clears the bar for a catalog default change: none beats the current best (`vol_target`, 15-delta `cash_secured_put`) on a broad base, so all eleven keep their documented defaults and all are marked "do not give the agents". The most common walk-forward pick is in the last column of the table above, for anyone who wants a starting point. The only one with a defensible config:

- `filtered_iron_condor` on SPY: 7-delta short strikes, wings 8% of spot, 30 DTE, close at 75% of the credit, no vol-rank floor or cap. In-sample fold Sharpe 1.35, out-of-sample 0.90 (stitched 0.67), 2.5% CAGR, 4.8% maximum drawdown, one symbol, 22 folds. The most common pick covered only 18% of folds, so treat the exact strikes as one of several similar settings.

## Round four: the 5%-a-day target (S62-S68)

Ask from the user: find a strategy that averages more than 5% a day over the last six months, trading as often as it likes, inside the app's rules (long stock and ETFs including leveraged ones, long calls and puts, no margin, no shorting, no naked options). Run with `bm-lab target` (rerun command below); the generated scoreboard is `docs/lab/target-5pct.md`, every config is in `docs/lab/target_configs.csv`, the walk-forward picks in `docs/lab/target_wf.csv`. Window of this run: 2026-06-10 to 2026-12-08.

**Verdict: not proven, and not close.** No config chosen on search data averaged 5% a day out of sample, by arithmetic or geometric mean, on the holdout, the prior six months or walk-forward. Not one of 9,614 configs compounded at 5% a day in any period, the in-sample search included (best search-period geometric mean 2.74% a day, a 2-trade put lottery that then lost 99.97% in the prior period). The same verdict holds with a 21-day and a 63-day holdout (with 21 days, 8 put configs did compound above 5% over those 21 days; none was the search pick).

**What "5% a day" means.** Compounded over 126 trading days it is 468x the money. Arithmetic and geometric means differ by about half the daily variance, so the two are reported separately everywhere: an all-in option strategy can average 7% a day arithmetically while losing 99.9%.

**Method.** Seven new aggressive strategies in `crates/bm-backtest/src/strategies/aggressive.rs` plus two existing ones run per symbol:

| Id | Idea | Configs |
|---|---|---|
| `daily_momentum` (S62) | Hold the top 1-3 names by 1-20 day return, re-ranked daily or weekly, optional SMA filter | 432 |
| `daily_reversal` (S63) | Buy the biggest 1-5 day losers (3-20% drop), hold 1-5 days | 576 |
| `breakout_runner` (S64) | New 5-55 day closing high on a strong day, trailing-low exit | 432 |
| `gap_go` (S65) | Gap up that held, or gap down that recovered, hold 1-5 days | 144 |
| `levered_trend` (S66) | 2x/3x ETF while its index trends, vol-targeted (Moreira & Muir) | 660 (11 pairs) |
| † `momentum_calls` (S67) | Long call (0.15-0.5 delta, 7-30 DTE) on the strongest name, 10-100% of equity per trade | 5,832 |
| † `breakdown_puts` (S68) | Long put on the weakest name below its SMA, same sizing | 576 |
| † `long_straddle`, `rsi2` | Catalog strategies on each symbol | 936 |
| buy-and-hold | Each symbol, for reference | 26 |

Baskets: nine 3x index ETFs (TQQQ, SOXL, UPRO, SPXL, TNA, TECL, LABU, FAS, NUGT); twelve "movers" (the most volatile liquid names of the high-volume, high-risk and biotech pools, picked on data before the prior period: SRPT, MARA, RIOT, AMD, HOOD, INTC, UPST, RIVN, SOFI, CRSP, MSTR, COIN); and both plus five 2x single-stock ETFs (BITX, NVDL, TSLL, CONL, MSTU). Each config runs once from the start of the prior period with costs on (3x ETFs 3 bps, wide names 10 bps a side, options $0.65 a contract and a 4-8% half-spread), and its daily returns are cut into: search (first 84 days of the window, the only data selection sees), holdout (last 42 days), prior (the 126 days before the window) and walk-forward (pick on 63 days, trade the next 21, three folds). Kelly-style sizing is covered by the option `risk_pct` grid (10%, 30%, 100% of equity per trade); stock positions cannot exceed 1x without margin, so leverage comes from the ETFs and options only.

**Results** (arith / geo mean per day):

| Family | Search pick: search | holdout | prior | Walk-forward OOS |
|---|---|---|---|---|
| † `momentum_calls` | 7.15% / 1.75% | -2.82% / -3.61% | -4.60% / -5.65% | 1.16% / -6.16% (-98%) |
| † `breakdown_puts` | 3.58% / 2.74% | 5.08% / 0.50% (DD 81%) | -2.83% / -6.14% | 1.85% / -1.87% |
| `daily_momentum` | 1.17% / 1.02% | 0.04% / -0.35% | 0.70% / 0.44% | -0.21% / -0.36% |
| `breakout_runner` | 1.11% / 0.78% | -1.37% / -1.58% | 0.02% / -0.09% | -0.81% / -0.93% |
| `daily_reversal` | 1.08% / 0.69% | -0.61% / -1.30% | -0.29% / -0.50% | -1.25% / -1.60% |
| `gap_go` | 0.87% / 0.76% | -2.00% / -2.19% | -0.03% / -0.14% | -1.10% / -1.35% |
| `levered_trend` | 0.80% / 0.54% | -0.36% / -0.45% | -0.02% / -0.11% | -0.41% / -0.48% |
| buy-and-hold (best search symbol) | 0.78% / 0.24% (MSTU) | -3.83% / -4.44% | -0.55% / -1.06% | -2.87% / -3.33% |

Best honest numbers by measure:
- **Arithmetic mean, out of sample**: † `breakdown_puts` (0.5-delta 7-DTE put on the weakest mover, whole account per trade), 5.08% a day on the 42-day holdout, but 0.50% compounded, an 81% drawdown, 5 trades, a p-value of 0.49 against "true mean above 5%" and -2.83% a day (-99.97%) on the prior period. One lucky put, not an edge.
- **Geometric mean, out of sample**: the walk-forward that re-picks the best search Sharpe across all configs each fold (a breakout, then `rsi2` on FAS, then a gap-up rule, all on 3x ETFs): 0.30% a day, +20.8% over 63 days, 22% drawdown. The put strategy's own walk-forward re-pick made 0.23% a day with an 81% drawdown. On the prior period, `daily_momentum` (top 10-day 3x ETF) made 0.44% a day (+74%, 53% drawdown) but 0.04% arithmetic on the holdout.
- **Sharpe**: `rsi2` on FAS, search Sharpe 4.06 (0.13% a day), holdout -1.87, prior 2.01 (0.10% a day).
- **Deflated Sharpe** of every search pick: 0.000 (9,614 trials; the best per-day Sharpe expected from luck alone is 0.44, above every pick's 0.10-0.26).

Why the ceiling exists:
1. **Even perfect foresight barely clears it.** Holding, each day, whichever of the 26 symbols has the best next open-to-open move (after 10 bps a side) makes 8.9% a day. A real signal must pick the single best mover more than half the time to compound 5%; the best momentum rule here made 0.44% a day out of period.
2. **Vol drag.** The geometric mean is roughly the arithmetic mean minus half the daily variance. A 3x ETF with a 5% daily sd gives up 0.125% a day; an all-in short-dated option position with a 30-90% daily sd gives up 5-40 points a day, so the account is ruined long before a high arithmetic mean can compound.
3. **Costs.** Daily turnover on the wide names pays 20+ bps a round trip; a far-OTM option pays a 25%+ round-trip spread at the $0.025 minimum tick.
4. **Option pricing.** The model charges realised vol x a premium, so long options are bought rich on average (Coval & Shumway find the same in real data). Every option number is synthetic; short-dated OTM P&L is the most model-sensitive.

Two artifacts found and fixed or flagged on the way:
- **Engine fix**: closing a long option worth less than its $0.65 commission used to sell it anyway, which on thousands of cheap contracts drove equity below zero (an all-in 7-DTE call position went from $25 to -$1,190). A long leg whose bid is below the commission now lapses at zero (`all_in_far_otm_calls_never_drive_equity_negative`). The effect on earlier rounds is limited to far-OTM long legs closed near zero.
- **Flagged, not changed**: the "2,011% a day" prior-period maximum is one all-in 15-delta call config whose account was marked at $117 (a far-OTM call valued at a fraction of a cent by the model) the day before RIVN jumped, then $287,000. Real quotes have a one-cent tick, so the daily ratio is a model artifact; the config still lost 99.997% over the period. This is why the verdict requires a pick made on search data, and why geometric means are reported.

Survivorship: the leveraged-ETF list is today's; movers are picked on past volatility and volume, but from today's ticker lists. Both bias the numbers up, which makes the negative verdict stronger.

## Results

Sharpe-selected walk-forward, 3-year in-sample / 1-year out-of-sample. † = synthetic option prices. "Beats defaults" counts symbols where the walk-forward pick had a higher OOS Sharpe than the untouched catalog parameters.

### All strategies

"Symbols" is how many symbols the strategy ran on: 36 or 37 for the single-symbol strategies, 4 for the volatility-index ones (index ETFs only). Medians are across those symbols, so rows with 4 symbols are not comparable with rows with 37; compare them with the four-ETF rows of the index universe below.

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Median ΔSharpe | OOS Sharpe (Calmar-selected) | Default-params Sharpe | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | vrp_timing | 4 | 0.60 | 0.52 | +0.08 | 0.61 | 0.57 | 39.4% | 54.3% | 3/4 | 3/4 | 4/4 |
| 2 | cash_secured_put † | 36 | 0.59 | 0.54 | +0.03 | 0.59 | 0.71 | 28.9% | 61.8% | 19/36 | 25/36 | 14/36 |
| 3 | wheel † | 36 | 0.54 | 0.54 | -0.02 | 0.58 | 0.62 | 40.4% | 61.8% | 15/36 | 21/36 | 18/36 |
| 4 | vol_target | 37 | 0.55 | 0.57 | -0.05 | 0.49 | 0.55 | 30.0% | 66.4% | 15/37 | 24/37 | 17/37 |
| 5 | trend_ensemble | 37 | 0.47 | 0.57 | -0.11 | 0.50 | 0.45 | 38.8% | 66.4% | 6/37 | 21/37 | 17/37 |
| 6 | covered_call † | 36 | 0.45 | 0.54 | -0.12 | 0.35 | 0.39 | 35.0% | 61.8% | 4/36 | 14/36 | 17/36 |
| 7 | vrp_put_write † | 4 | 0.45 | 0.52 | -0.13 | 0.46 | 0.42 | 23.2% | 54.3% | 1/4 | 1/4 | 2/4 |
| 8 | golden_cross | 37 | 0.43 | 0.57 | -0.13 | 0.44 | 0.49 | 55.6% | 66.4% | 7/37 | 17/37 | 19/37 |
| 9 | vix_term_structure | 4 | 0.68 | 0.77 | -0.14 | 0.70 | 0.64 | 33.5% | 35.9% | 0/4 | 1/4 | 3/4 |
| 10 | kama_trend | 37 | 0.37 | 0.57 | -0.22 | 0.34 | 0.25 | 57.4% | 66.4% | 3/37 | 8/37 | 24/37 |
| 11 | ibs_reversion | 37 | 0.38 | 0.57 | -0.22 | 0.37 | 0.45 | 42.3% | 66.4% | 8/37 | 16/37 | 20/37 |
| 12 | vix_spike_reversion | 4 | 0.34 | 0.52 | -0.24 | 0.37 | 0.19 | 16.7% | 54.3% | 0/4 | 2/4 | 3/4 |
| 13 | double_sevens | 37 | 0.35 | 0.57 | -0.25 | 0.35 | 0.40 | 43.5% | 66.4% | 5/37 | 12/37 | 18/37 |
| 14 | sell_in_may | 37 | 0.37 | 0.57 | -0.26 | 0.36 | 0.40 | 66.0% | 66.4% | 3/37 | 6/37 | 16/37 |
| 15 | turn_of_month | 37 | 0.32 | 0.57 | -0.26 | 0.27 | 0.29 | 54.2% | 66.4% | 5/37 | 12/37 | 21/37 |
| 16 | protective_put † | 36 | 0.30 | 0.54 | -0.27 | 0.31 | 0.22 | 46.2% | 61.8% | 0/36 | 5/36 | 21/36 |
| 17 | macd | 37 | 0.30 | 0.57 | -0.28 | 0.31 | 0.37 | 52.0% | 66.4% | 6/37 | 9/37 | 13/37 |
| 18 | rsi2 | 37 | 0.29 | 0.57 | -0.30 | 0.28 | 0.33 | 34.2% | 66.4% | 3/37 | 13/37 | 14/37 |
| 19 | donchian | 37 | 0.29 | 0.57 | -0.31 | 0.26 | 0.31 | 16.4% | 66.4% | 2/37 | 22/37 | 15/37 |
| 20 | collar † | 36 | 0.11 | 0.54 | -0.36 | 0.10 | 0.19 | 33.6% | 61.8% | 0/36 | 5/36 | 15/36 |
| 21 | keltner_breakout | 37 | 0.24 | 0.57 | -0.37 | 0.24 | 0.32 | 38.2% | 66.4% | 3/37 | 8/37 | 16/37 |
| 22 | leaps_trend_call † | 36 | 0.21 | 0.54 | -0.37 | 0.15 | 0.20 | 82.6% | 61.8% | 2/36 | 3/36 | 20/36 |
| 23 | long_straddle † | 36 | 0.12 | 0.54 | -0.40 | 0.09 | 0.06 | 6.8% | 61.8% | 3/36 | 22/36 | 24/36 |
| 24 | bollinger | 37 | 0.13 | 0.57 | -0.41 | 0.13 | 0.13 | 26.9% | 66.4% | 1/37 | 11/37 | 19/37 |
| 25 | jade_lizard † | 36 | 0.14 | 0.54 | -0.43 | 0.12 | -0.15 | 38.3% | 61.8% | 3/36 | 9/36 | 29/36 |
| 26 | pmcc † | 36 | -0.17 | 0.54 | -0.73 | -0.14 | -0.36 | 25.7% | 61.8% | 0/36 | 11/36 | 26/36 |
| 27 | call_debit_spread † | 36 | -0.30 | 0.54 | -0.95 | -0.33 | -0.83 | 30.5% | 61.8% | 0/36 | 1/36 | 34/36 |
| 28 | vol_regime_spreads † | 36 | -0.54 | 0.54 | -1.03 | -0.54 | -1.20 | 29.9% | 61.8% | 0/36 | 1/36 | 32/36 |
| 29 | calendar_spread † | 36 | -0.65 | 0.54 | -1.19 | -0.67 | -1.80 | 23.1% | 61.8% | 0/36 | 7/36 | 35/36 |
| 30 | trend_put_spread † | 36 | -0.91 | 0.54 | -1.50 | -0.87 | -2.47 | 22.6% | 61.8% | 0/36 | 3/36 | 35/36 |
| 31 | bull_put_spread † | 36 | -0.92 | 0.54 | -1.50 | -0.84 | -1.94 | 7.4% | 61.8% | 0/36 | 13/36 | 30/36 |
| 32 | iron_fly † | 36 | -1.10 | 0.54 | -1.67 | -1.19 | -1.52 | 50.8% | 61.8% | 0/36 | 2/36 | 26/36 |
| 33 | filtered_iron_condor † | 36 | -1.13 | 0.54 | -1.74 | -1.27 | -1.86 | 18.2% | 61.8% | 1/36 | 5/36 | 28/36 |
| 34 | iron_condor † | 36 | -1.16 | 0.54 | -1.75 | -1.15 | -2.26 | 16.2% | 61.8% | 0/36 | 7/36 | 33/36 |
| 35 | call_butterfly † | 36 | -1.29 | 0.54 | -1.85 | -1.26 | -2.04 | 65.3% | 61.8% | 0/36 | 2/36 | 35/36 |
| 36 | broken_wing_butterfly † | 36 | -1.33 | 0.54 | -1.91 | -1.66 | -3.02 | 56.0% | 61.8% | 0/36 | 2/36 | 34/36 |

## Results by universe

### index

Symbols: SPY, QQQ, IWM, DIA

#### Strategies by median out-of-sample result (selected on sharpe)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | vix_term_structure | 4 | 0.68 | 0.77 | 0.64 | 9.3% | 13.8% | 33.5% | 35.9% | 0/4 | 1/4 | 3/4 |
| 2 | ibs_reversion | 4 | 0.61 | 0.52 | 0.45 | 7.2% | 10.1% | 20.4% | 54.3% | 2/4 | 3/4 | 4/4 |
| 3 | vrp_timing | 4 | 0.60 | 0.52 | 0.57 | 10.2% | 10.1% | 39.4% | 54.3% | 3/4 | 3/4 | 4/4 |
| 4 | vol_target | 4 | 0.59 | 0.52 | 0.61 | 8.3% | 10.1% | 28.4% | 54.3% | 2/4 | 4/4 | 1/4 |
| 5 | wheel † | 4 | 0.56 | 0.52 | 0.52 | 7.2% | 10.1% | 32.6% | 54.3% | 2/4 | 3/4 | 3/4 |
| 6 | cash_secured_put † | 4 | 0.53 | 0.52 | 0.54 | 5.8% | 10.1% | 28.6% | 54.3% | 2/4 | 3/4 | 1/4 |
| 7 | golden_cross | 4 | 0.48 | 0.52 | 0.50 | 7.5% | 10.1% | 31.7% | 54.3% | 1/4 | 3/4 | 2/4 |
| 8 | rsi2 | 4 | 0.48 | 0.52 | 0.36 | 4.9% | 10.1% | 10.8% | 54.3% | 2/4 | 3/4 | 3/4 |
| 9 | vrp_put_write † | 4 | 0.45 | 0.52 | 0.42 | 4.4% | 10.1% | 23.2% | 54.3% | 1/4 | 1/4 | 2/4 |
| 10 | trend_ensemble | 4 | 0.45 | 0.52 | 0.48 | 5.6% | 10.1% | 19.8% | 54.3% | 0/4 | 4/4 | 2/4 |
| 11 | covered_call † | 4 | 0.43 | 0.52 | 0.37 | 6.5% | 10.1% | 32.7% | 54.3% | 1/4 | 2/4 | 3/4 |
| 12 | leaps_trend_call † | 4 | 0.41 | 0.52 | 0.29 | 10.0% | 10.1% | 69.9% | 54.3% | 1/4 | 1/4 | 4/4 |
| 13 | kama_trend | 4 | 0.40 | 0.52 | 0.16 | 5.9% | 10.1% | 32.1% | 54.3% | 0/4 | 1/4 | 4/4 |
| 14 | turn_of_month | 4 | 0.39 | 0.52 | 0.36 | 6.0% | 10.1% | 25.9% | 54.3% | 0/4 | 3/4 | 3/4 |
| 15 | double_sevens | 4 | 0.35 | 0.52 | 0.42 | 5.8% | 10.1% | 37.3% | 54.3% | 1/4 | 1/4 | 1/4 |
| 16 | vix_spike_reversion | 4 | 0.34 | 0.52 | 0.19 | 4.1% | 10.1% | 16.7% | 54.3% | 0/4 | 2/4 | 3/4 |
| 17 | protective_put † | 4 | 0.32 | 0.52 | 0.34 | 5.0% | 10.1% | 40.4% | 54.3% | 0/4 | 0/4 | 1/4 |
| 18 | sell_in_may | 4 | 0.32 | 0.52 | 0.40 | 5.7% | 10.1% | 51.0% | 54.3% | 0/4 | 0/4 | 0/4 |
| 19 | collar † | 4 | 0.31 | 0.52 | 0.40 | 4.5% | 10.1% | 30.4% | 54.3% | 0/4 | 0/4 | 0/4 |
| 20 | bollinger | 4 | 0.27 | 0.52 | 0.17 | 3.5% | 10.1% | 22.9% | 54.3% | 1/4 | 2/4 | 2/4 |
| 21 | donchian | 4 | 0.25 | 0.52 | 0.37 | 3.2% | 10.1% | 13.9% | 54.3% | 0/4 | 3/4 | 1/4 |
| 22 | macd | 4 | 0.23 | 0.52 | 0.37 | 3.6% | 10.1% | 35.0% | 54.3% | 0/4 | 0/4 | 0/4 |
| 23 | pmcc † | 4 | 0.19 | 0.52 | 0.02 | 3.1% | 10.1% | 19.3% | 54.3% | 0/4 | 2/4 | 4/4 |
| 24 | keltner_breakout | 4 | 0.13 | 0.52 | 0.29 | 2.4% | 10.1% | 21.7% | 54.3% | 0/4 | 1/4 | 1/4 |
| 25 | call_debit_spread † | 4 | 0.12 | 0.52 | -0.42 | 2.5% | 10.1% | 22.4% | 54.3% | 0/4 | 0/4 | 4/4 |
| 26 | jade_lizard † | 4 | 0.10 | 0.52 | 0.10 | 2.3% | 10.1% | 34.7% | 54.3% | 0/4 | 0/4 | 2/4 |
| 27 | long_straddle † | 4 | 0.05 | 0.52 | -0.12 | 1.9% | 10.1% | 10.9% | 54.3% | 0/4 | 2/4 | 4/4 |
| 28 | vol_regime_spreads † | 4 | -0.09 | 0.52 | -0.58 | 1.1% | 10.1% | 24.3% | 54.3% | 0/4 | 0/4 | 4/4 |
| 29 | bull_put_spread † | 4 | -0.15 | 0.52 | -1.18 | 1.5% | 10.1% | 5.9% | 54.3% | 0/4 | 3/4 | 4/4 |
| 30 | calendar_spread † | 4 | -0.29 | 0.52 | -1.18 | 0.3% | 10.1% | 24.6% | 54.3% | 0/4 | 1/4 | 4/4 |
| 31 | trend_put_spread † | 4 | -0.44 | 0.52 | -1.34 | 0.6% | 10.1% | 17.1% | 54.3% | 0/4 | 0/4 | 4/4 |
| 32 | filtered_iron_condor † | 4 | -0.54 | 0.52 | -2.06 | 1.0% | 10.1% | 12.0% | 54.3% | 1/4 | 1/4 | 4/4 |
| 33 | iron_condor † | 4 | -0.64 | 0.52 | -2.14 | 0.4% | 10.1% | 17.0% | 54.3% | 0/4 | 1/4 | 4/4 |
| 34 | iron_fly † | 4 | -0.87 | 0.52 | -1.45 | -2.6% | 10.1% | 56.3% | 54.3% | 0/4 | 0/4 | 4/4 |
| 35 | call_butterfly † | 4 | -0.97 | 0.52 | -1.86 | -3.0% | 10.1% | 57.8% | 54.3% | 0/4 | 0/4 | 4/4 |
| 36 | broken_wing_butterfly † | 4 | -1.18 | 0.52 | -2.92 | -2.7% | 10.1% | 56.5% | 54.3% | 0/4 | 0/4 | 4/4 |

#### Best strategy/symbol pairs (selected on sharpe, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| vrp_timing | QQQ | 22 | 13 | 0.74 | 0.65 | 13.4% | 14.5% | 20.2% | 53.4% | 0.66 | 0.27 | 31.8% | `rv_window=10;smooth=1;w_low=0` (22.7%) |
| vrp_put_write † | SPY | 22 | 21 | 0.72 | 0.53 | 6.4% | 10.5% | 22.3% | 55.2% | 0.29 | 0.19 | 27.3% | `delta=0.15;dte=14;min_vrp=2` (22.7%) |
| vix_term_structure | SPY | 17 | 22 | 0.69 | 0.80 | 9.6% | 14.5% | 30.2% | 33.7% | 0.32 | 0.43 | 17.6% | `enter_below=0.9;exit_above=0.95;smooth=1` (35.3%) |
| vix_term_structure | QQQ | 17 | 22 | 0.68 | 0.90 | 12.0% | 19.4% | 36.8% | 35.1% | 0.33 | 0.55 | 11.8% | `enter_below=0.9;exit_above=0.95;smooth=1` (23.5%) |
| vix_term_structure | DIA | 17 | 22 | 0.68 | 0.75 | 9.0% | 13.1% | 25.3% | 36.7% | 0.36 | 0.36 | 17.6% | `enter_below=0.9;exit_above=0.95;smooth=1` (29.4%) |
| filtered_iron_condor † | SPY | 22 | 217 | 0.67 | 0.53 | 2.5% | 10.5% | 4.8% | 55.2% | 0.53 | 0.19 | 18.2% | `delta=0.07;dte=30;max_vol_rank=1;min_vol_rank=0;profit_take=0.75;width_pct=0.08` (18.2%) |
| ibs_reversion | SPY | 22 | 37 | 0.67 | 0.53 | 7.2% | 10.5% | 15.7% | 55.2% | 0.46 | 0.19 | 18.2% | `ibs_entry=0.1;ibs_exit=0.6;max_days=5;trend=100` (13.6%) |
| trend_ensemble | QQQ | 22 | 19 | 0.65 | 0.65 | 9.1% | 14.5% | 20.7% | 53.4% | 0.44 | 0.27 | 13.6% | `l1=21;l2=126;l3=252;target_vol=0.12` (18.2%) |
| ibs_reversion | QQQ | 22 | 37 | 0.65 | 0.65 | 9.6% | 14.5% | 22.8% | 53.4% | 0.42 | 0.27 | 27.3% | `ibs_entry=0.1;ibs_exit=0.8;max_days=10;trend=0` (18.2%) |
| rsi2 | SPY | 22 | 49 | 0.63 | 0.53 | 5.9% | 10.5% | 10.8% | 55.2% | 0.54 | 0.19 | 27.3% | `exit_sma=5;rsi_entry=15;trend=100` (18.2%) |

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
| 1 | wheel † | 10 | 0.72 | 0.64 | 0.74 | 12.8% | 21.7% | 41.4% | 57.0% | 4/10 | 5/10 | 5/10 |
| 2 | vol_target | 10 | 0.67 | 0.75 | 0.71 | 14.0% | 27.4% | 32.1% | 69.4% | 5/10 | 6/10 | 4/10 |
| 3 | trend_ensemble | 10 | 0.64 | 0.75 | 0.67 | 14.1% | 27.4% | 33.7% | 69.4% | 4/10 | 6/10 | 3/10 |
| 4 | cash_secured_put † | 10 | 0.64 | 0.64 | 0.84 | 10.0% | 21.7% | 33.5% | 57.0% | 5/10 | 4/10 | 5/10 |
| 5 | golden_cross | 10 | 0.64 | 0.75 | 0.63 | 22.8% | 27.4% | 54.8% | 69.4% | 3/10 | 6/10 | 6/10 |
| 6 | ibs_reversion | 10 | 0.61 | 0.75 | 0.65 | 13.2% | 27.4% | 40.6% | 69.4% | 2/10 | 5/10 | 3/10 |
| 7 | kama_trend | 10 | 0.58 | 0.75 | 0.51 | 15.2% | 27.4% | 48.0% | 69.4% | 1/10 | 4/10 | 7/10 |
| 8 | double_sevens | 10 | 0.51 | 0.75 | 0.52 | 10.1% | 27.4% | 48.4% | 69.4% | 1/10 | 3/10 | 4/10 |
| 9 | covered_call † | 10 | 0.50 | 0.64 | 0.55 | 10.4% | 21.7% | 37.0% | 57.0% | 0/10 | 2/10 | 4/10 |
| 10 | sell_in_may | 10 | 0.49 | 0.75 | 0.46 | 12.5% | 27.4% | 66.3% | 69.4% | 0/10 | 1/10 | 6/10 |
| 11 | turn_of_month | 10 | 0.47 | 0.75 | 0.48 | 10.7% | 27.4% | 52.4% | 69.4% | 2/10 | 2/10 | 6/10 |
| 12 | rsi2 | 10 | 0.44 | 0.75 | 0.37 | 7.5% | 27.4% | 40.2% | 69.4% | 1/10 | 2/10 | 5/10 |
| 13 | macd | 10 | 0.43 | 0.75 | 0.46 | 11.3% | 27.4% | 48.9% | 69.4% | 2/10 | 3/10 | 3/10 |
| 14 | donchian | 10 | 0.43 | 0.75 | 0.58 | 5.3% | 27.4% | 18.4% | 69.4% | 1/10 | 3/10 | 3/10 |
| 15 | keltner_breakout | 10 | 0.42 | 0.75 | 0.38 | 9.4% | 27.4% | 36.4% | 69.4% | 1/10 | 1/10 | 3/10 |
| 16 | protective_put † | 10 | 0.41 | 0.64 | 0.36 | 10.6% | 21.7% | 42.9% | 57.0% | 0/10 | 0/10 | 8/10 |
| 17 | collar † | 10 | 0.33 | 0.64 | 0.29 | 7.3% | 21.7% | 33.8% | 57.0% | 0/10 | 1/10 | 5/10 |
| 18 | long_straddle † | 10 | 0.29 | 0.64 | 0.32 | 3.6% | 21.7% | 6.8% | 57.0% | 0/10 | 5/10 | 4/10 |
| 19 | leaps_trend_call † | 10 | 0.29 | 0.64 | 0.38 | 4.6% | 21.7% | 71.1% | 57.0% | 1/10 | 1/10 | 4/10 |
| 20 | jade_lizard † | 10 | 0.27 | 0.64 | -0.04 | 5.5% | 21.7% | 38.0% | 57.0% | 1/10 | 3/10 | 9/10 |
| 21 | bollinger | 10 | 0.24 | 0.75 | 0.28 | 4.2% | 27.4% | 27.4% | 69.4% | 0/10 | 1/10 | 5/10 |
| 22 | pmcc † | 10 | -0.15 | 0.64 | -0.35 | 0.6% | 21.7% | 29.9% | 57.0% | 0/10 | 0/10 | 7/10 |
| 23 | vol_regime_spreads † | 10 | -0.17 | 0.64 | -1.00 | 0.7% | 21.7% | 26.3% | 57.0% | 0/10 | 1/10 | 9/10 |
| 24 | call_debit_spread † | 10 | -0.22 | 0.64 | -0.75 | -0.1% | 21.7% | 27.8% | 57.0% | 0/10 | 0/10 | 10/10 |
| 25 | calendar_spread † | 10 | -0.34 | 0.64 | -1.68 | -0.0% | 21.7% | 27.9% | 57.0% | 0/10 | 0/10 | 9/10 |
| 26 | trend_put_spread † | 10 | -0.74 | 0.64 | -2.07 | -0.1% | 21.7% | 18.7% | 57.0% | 0/10 | 0/10 | 10/10 |
| 27 | bull_put_spread † | 10 | -0.93 | 0.64 | -2.69 | 0.2% | 21.7% | 9.7% | 57.0% | 0/10 | 1/10 | 9/10 |
| 28 | filtered_iron_condor † | 10 | -1.00 | 0.64 | -1.60 | 0.2% | 21.7% | 17.0% | 57.0% | 0/10 | 0/10 | 8/10 |
| 29 | broken_wing_butterfly † | 10 | -1.35 | 0.64 | -3.20 | -6.3% | 21.7% | 54.3% | 57.0% | 0/10 | 0/10 | 9/10 |
| 30 | iron_fly † | 10 | -1.40 | 0.64 | -2.14 | -7.1% | 21.7% | 55.4% | 57.0% | 0/10 | 0/10 | 10/10 |
| 31 | iron_condor † | 10 | -1.43 | 0.64 | -2.58 | -1.5% | 21.7% | 20.0% | 57.0% | 0/10 | 0/10 | 9/10 |
| 32 | call_butterfly † | 10 | -1.63 | 0.64 | -2.05 | -9.3% | 21.7% | 75.9% | 57.0% | 0/10 | 0/10 | 10/10 |

#### Best strategy/symbol pairs (selected on sharpe, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| vol_target | AVGO | 12 | 37 | 1.19 | 1.08 | 21.6% | 44.1% | 21.7% | 48.3% | 1.00 | 0.91 | 16.7% | `band=0.25;lambda=0.94;target_vol=0.1` (50.0%) |
| vol_target | AAPL | 22 | 37 | 1.05 | 0.95 | 18.0% | 31.0% | 29.7% | 60.9% | 0.61 | 0.51 | 18.2% | `band=0.1;lambda=0.9;target_vol=0.1` (13.6%) |
| cash_secured_put † | AVGO | 7 | 21 | 1.00 | 0.96 | 21.9% | 43.3% | 44.0% | 48.3% | 0.50 | 0.90 | 28.6% | `default` (28.6%) |
| trend_ensemble | AAPL | 22 | 19 | 0.99 | 0.95 | 16.4% | 31.0% | 34.4% | 60.9% | 0.48 | 0.51 | 22.7% | `l1=21;l2=126;l3=252;target_vol=0.12` (18.2%) |
| covered_call † | AVGO | 7 | 21 | 0.96 | 0.96 | 23.6% | 43.3% | 37.0% | 48.3% | 0.64 | 0.90 | 28.6% | `delta=0.7;dte=30` (42.9%) |
| wheel † | AAPL | 12 | 55 | 0.96 | 0.82 | 15.6% | 23.9% | 23.8% | 38.5% | 0.65 | 0.62 | 33.3% | `above_basis=1;call_delta=0.3;dte=30;put_delta=0.15` (16.7%) |
| macd | AAPL | 22 | 55 | 0.95 | 0.95 | 19.8% | 31.0% | 27.3% | 60.9% | 0.72 | 0.51 | 22.7% | `fast=16;signal=12;slow=35;trend_filter=0` (18.2%) |
| vol_target | NVDA | 22 | 37 | 0.94 | 0.82 | 20.1% | 35.0% | 34.3% | 85.1% | 0.59 | 0.41 | 31.8% | `band=0.25;lambda=0.9;target_vol=0.15` (13.6%) |
| golden_cross | AAPL | 22 | 21 | 0.93 | 0.95 | 25.4% | 31.0% | 45.4% | 60.9% | 0.56 | 0.51 | 45.5% | `fast=10;slow=150` (27.3%) |
| cash_secured_put † | AMZN | 10 | 21 | 0.92 | 0.67 | 10.5% | 20.8% | 19.6% | 56.1% | 0.54 | 0.37 | 20.0% | `default` (40.0%) |

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| sector_rotation | core | AAPL MSFT NVDA GOOGL AMZN META +4 | 10 | 17 | 1.12 | 1.04 | 47.9% | 34.1% | 53.5% | 46.6% | `default` |
| tsmom | core | AAPL MSFT NVDA GOOGL AMZN META +4 | 10 | 5 | 1.07 | 1.04 | 26.8% | 34.1% | 31.8% | 46.6% | `lookback_months=6` |
| equal_weight | core | AAPL MSFT NVDA GOOGL AMZN META +4 | 10 | 1 | 1.04 | 1.04 | 34.1% | 34.1% | 46.6% | 46.6% | `default` |
| faber_gtaa | core | AAPL MSFT NVDA GOOGL AMZN META +4 | 10 | 5 | 1.01 | 1.04 | 25.4% | 34.1% | 30.0% | 46.6% | `lookback_months=12` |
| risk_parity | core | AAPL MSFT NVDA GOOGL AMZN META +4 | 10 | 5 | 1.01 | 1.04 | 31.1% | 34.1% | 45.4% | 46.6% | `vol_window=20` |
| dual_momentum | core | NVDA AMD AGG | 18 | 4 | 0.98 | 0.98 | 43.0% | 31.4% | 58.9% | 51.8% | `lookback_months=9` |
| high52_momentum | core | AAPL MSFT NVDA GOOGL AMZN META +4 | 10 | 7 | 0.92 | 1.04 | 28.3% | 34.1% | 43.0% | 46.6% | `top_frac=0.3;window=126` |
| xs_momentum | core | AAPL MSFT NVDA GOOGL AMZN META +4 | 10 | 19 | 0.91 | 1.04 | 35.2% | 34.1% | 51.1% | 46.6% | `lookback_months=6;skip_months=1;top_frac=0.2` |
| low_vol_stocks | core | AAPL MSFT NVDA GOOGL AMZN META +4 | 10 | 10 | 0.89 | 1.04 | 25.1% | 34.1% | 37.8% | 46.6% | `top_frac=0.1;window=60` |
| st_reversal | core | AAPL MSFT NVDA GOOGL AMZN META +4 | 10 | 49 | 0.51 | 1.04 | 16.1% | 34.1% | 75.5% | 46.6% | `hold=5;lookback=3;top_frac=0.1;trend_filter=0` |

### highrisk

Symbols: COIN, MSTR, PLTR, SMCI, MARA, RIOT, SOFI, RIVN, UPST, AFRM

#### Strategies by median out-of-sample result (selected on sharpe)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | cash_secured_put † | 9 | 0.77 | 0.57 | 0.77 | 24.5% | 17.9% | 28.6% | 64.3% | 6/9 | 8/9 | 4/9 |
| 2 | vol_target | 10 | 0.57 | 0.57 | 0.45 | 13.0% | 15.3% | 22.6% | 69.6% | 4/10 | 7/10 | 7/10 |
| 3 | wheel † | 9 | 0.57 | 0.57 | 0.82 | 22.7% | 17.9% | 39.2% | 64.3% | 4/9 | 6/9 | 3/9 |
| 4 | macd | 10 | 0.44 | 0.57 | 0.54 | 11.9% | 15.3% | 55.9% | 69.6% | 2/10 | 3/10 | 4/10 |
| 5 | trend_ensemble | 10 | 0.41 | 0.57 | 0.35 | 11.8% | 15.3% | 49.9% | 69.6% | 1/10 | 4/10 | 7/10 |
| 6 | covered_call † | 9 | 0.40 | 0.57 | 0.36 | 8.2% | 17.9% | 34.1% | 64.3% | 1/9 | 3/9 | 3/9 |
| 7 | sell_in_may | 10 | 0.39 | 0.57 | 0.47 | 8.2% | 15.3% | 75.1% | 69.6% | 2/10 | 4/10 | 6/10 |
| 8 | keltner_breakout | 10 | 0.37 | 0.57 | 0.37 | 9.8% | 15.3% | 43.5% | 69.6% | 1/10 | 4/10 | 6/10 |
| 9 | golden_cross | 10 | 0.36 | 0.57 | 0.34 | 6.9% | 15.3% | 76.6% | 69.6% | 0/10 | 3/10 | 6/10 |
| 10 | protective_put † | 9 | 0.32 | 0.57 | 0.15 | 9.4% | 17.9% | 42.6% | 64.3% | 0/9 | 2/9 | 6/9 |
| 11 | kama_trend | 10 | 0.32 | 0.57 | 0.26 | 1.5% | 15.3% | 64.8% | 69.6% | 1/10 | 1/10 | 3/10 |
| 12 | donchian | 10 | 0.29 | 0.57 | 0.28 | 6.3% | 15.3% | 17.0% | 69.6% | 1/10 | 8/10 | 6/10 |
| 13 | double_sevens | 10 | 0.08 | 0.57 | 0.36 | -2.3% | 15.3% | 52.0% | 69.6% | 0/10 | 1/10 | 5/10 |
| 14 | rsi2 | 10 | 0.07 | 0.57 | 0.23 | 0.8% | 15.3% | 41.3% | 69.6% | 0/10 | 2/10 | 3/10 |
| 15 | bollinger | 10 | 0.04 | 0.57 | -0.25 | 3.1% | 15.3% | 33.7% | 69.6% | 0/10 | 3/10 | 5/10 |
| 16 | turn_of_month | 10 | 0.03 | 0.57 | 0.00 | -3.9% | 15.3% | 78.0% | 69.6% | 1/10 | 2/10 | 4/10 |
| 17 | leaps_trend_call † | 9 | -0.14 | 0.57 | -0.24 | -13.9% | 17.9% | 78.0% | 64.3% | 0/9 | 0/9 | 5/9 |
| 18 | jade_lizard † | 9 | -0.23 | 0.57 | -0.40 | -4.2% | 17.9% | 30.1% | 64.3% | 0/9 | 2/9 | 8/9 |
| 19 | ibs_reversion | 10 | -0.23 | 0.57 | 0.10 | -8.8% | 15.3% | 61.2% | 69.6% | 0/10 | 2/10 | 4/10 |
| 20 | pmcc † | 9 | -0.29 | 0.57 | -1.08 | 2.4% | 17.9% | 11.1% | 64.3% | 0/9 | 4/9 | 7/9 |
| 21 | long_straddle † | 9 | -0.32 | 0.57 | -0.24 | 1.7% | 17.9% | 5.1% | 64.3% | 1/9 | 6/9 | 6/9 |
| 22 | collar † | 9 | -0.36 | 0.57 | 0.02 | 0.2% | 17.9% | 21.0% | 64.3% | 0/9 | 2/9 | 3/9 |
| 23 | call_debit_spread † | 9 | -1.01 | 0.57 | -1.51 | -5.8% | 17.9% | 26.5% | 64.3% | 0/9 | 0/9 | 8/9 |
| 24 | bull_put_spread † | 9 | -1.05 | 0.57 | -1.85 | 1.4% | 17.9% | 5.4% | 64.3% | 0/9 | 4/9 | 6/9 |
| 25 | calendar_spread † | 9 | -1.17 | 0.57 | -2.44 | -0.2% | 17.9% | 15.9% | 64.3% | 0/9 | 2/9 | 9/9 |
| 26 | vol_regime_spreads † | 9 | -1.18 | 0.57 | -3.25 | -7.1% | 17.9% | 27.1% | 64.3% | 0/9 | 0/9 | 8/9 |
| 27 | filtered_iron_condor † | 9 | -1.54 | 0.57 | -3.64 | -3.8% | 17.9% | 20.1% | 64.3% | 0/9 | 0/9 | 7/9 |
| 28 | iron_condor † | 9 | -1.70 | 0.57 | -2.23 | -2.0% | 17.9% | 10.7% | 64.3% | 0/9 | 3/9 | 7/9 |
| 29 | trend_put_spread † | 9 | -1.81 | 0.57 | -4.06 | -4.0% | 17.9% | 22.9% | 64.3% | 0/9 | 0/9 | 9/9 |
| 30 | iron_fly † | 9 | -1.97 | 0.57 | -0.76 | -16.7% | 17.9% | 47.4% | 64.3% | 0/9 | 0/9 | 1/9 |
| 31 | broken_wing_butterfly † | 9 | -2.01 | 0.57 | -3.48 | -23.6% | 17.9% | 61.4% | 64.3% | 0/9 | 0/9 | 9/9 |
| 32 | call_butterfly † | 9 | -2.09 | 0.57 | -2.60 | -25.3% | 17.9% | 62.4% | 64.3% | 0/9 | 1/9 | 8/9 |

#### Best strategy/symbol pairs (selected on sharpe, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| macd | MSTR | 22 | 55 | 0.74 | 0.45 | 27.8% | 11.6% | 59.8% | 89.3% | 0.46 | 0.13 | 54.5% | `fast=16;signal=12;slow=35;trend_filter=0` (22.7%) |
| turn_of_month | MARA | 10 | 21 | 0.68 | 0.57 | 31.1% | -5.3% | 80.0% | 98.5% | 0.39 | -0.05 | 80.0% | `days_after=2;days_before=6` (50.0%) |
| sell_in_may | SMCI | 15 | 10 | 0.65 | 0.57 | 24.9% | 18.9% | 74.1% | 84.8% | 0.34 | 0.22 | 46.7% | `end_month=5;start_month=11` (46.7%) |
| trend_ensemble | MARA | 10 | 19 | 0.64 | 0.57 | 29.3% | -5.3% | 83.0% | 98.5% | 0.35 | -0.05 | 70.0% | `l1=42;l2=63;l3=126;target_vol=0` (50.0%) |
| macd | MARA | 10 | 55 | 0.55 | 0.57 | 17.9% | -5.3% | 89.1% | 98.5% | 0.20 | -0.05 | 70.0% | `fast=16;signal=9;slow=26;trend_filter=0` (30.0%) |
| vol_target | SMCI | 15 | 37 | 0.55 | 0.57 | 11.6% | 18.9% | 38.3% | 84.8% | 0.30 | 0.22 | 60.0% | `band=0.25;lambda=0.94;target_vol=0.1` (33.3%) |
| keltner_breakout | MSTR | 22 | 19 | 0.55 | 0.45 | 14.9% | 11.6% | 73.2% | 89.3% | 0.20 | 0.13 | 31.8% | `atr_n=10;ema_n=40;mult=3` (22.7%) |
| cash_secured_put † | MSTR | 12 | 21 | 0.53 | 0.55 | 13.2% | 17.9% | 53.7% | 89.3% | 0.25 | 0.20 | 50.0% | `delta=0.4;dte=30` (25.0%) |
| donchian | MSTR | 22 | 91 | 0.52 | 0.45 | 8.7% | 11.6% | 47.5% | 89.3% | 0.18 | 0.13 | 40.9% | `atr_n=10;entry=20;exit=10;stop_atr=2` (13.6%) |
| keltner_breakout | SMCI | 15 | 19 | 0.48 | 0.57 | 12.1% | 18.9% | 60.2% | 84.8% | 0.20 | 0.22 | 46.7% | `atr_n=20;ema_n=10;mult=3` (33.3%) |

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| dual_momentum | all | PLTR MSTR AGG | 4 | 4 | 1.12 | 1.23 | 80.8% | 61.5% | 48.5% | 45.3% | `lookback_months=6` |
| low_vol_stocks | all | COIN MSTR PLTR SMCI MARA RIOT +4 | 3 | 10 | 0.88 | 0.44 | 43.4% | 14.4% | 50.5% | 48.3% | `top_frac=0.2;window=60` |
| sector_rotation | core | MSTR SMCI MARA | 10 | 13 | 0.77 | 0.74 | 42.0% | 36.2% | 71.0% | 76.4% | `lookback_months=3;top_n=2` |
| faber_gtaa | core | MSTR SMCI MARA | 10 | 5 | 0.77 | 0.74 | 32.8% | 36.2% | 56.5% | 76.4% | `lookback_months=12` |
| risk_parity | core | MSTR SMCI MARA | 10 | 5 | 0.75 | 0.74 | 34.8% | 36.2% | 70.8% | 76.4% | `vol_window=20` |
| tsmom | core | MSTR SMCI MARA | 10 | 5 | 0.75 | 0.74 | 35.0% | 36.2% | 68.1% | 76.4% | `lookback_months=3` |
| equal_weight | core | MSTR SMCI MARA | 10 | 1 | 0.74 | 0.74 | 36.2% | 36.2% | 76.4% | 76.4% | `default` |
| dual_momentum | core | MSTR SMCI AGG | 15 | 4 | 0.61 | 0.64 | 22.4% | 19.6% | 75.6% | 53.1% | `lookback_months=6` |
| high52_momentum | all | COIN MSTR PLTR SMCI MARA RIOT +4 | 3 | 7 | 0.58 | 0.44 | 23.0% | 14.4% | 47.3% | 48.3% | `top_frac=0.4;window=252` |
| risk_parity | all | COIN MSTR PLTR SMCI MARA RIOT +4 | 3 | 5 | 0.52 | 0.44 | 19.3% | 14.4% | 46.6% | 48.3% | `vol_window=126` |
| equal_weight | all | COIN MSTR PLTR SMCI MARA RIOT +4 | 3 | 1 | 0.44 | 0.44 | 14.4% | 14.4% | 48.3% | 48.3% | `default` |
| tsmom | all | COIN MSTR PLTR SMCI MARA RIOT +4 | 3 | 5 | 0.25 | 0.44 | 7.0% | 14.4% | 44.3% | 48.3% | `lookback_months=9` |
| faber_gtaa | all | COIN MSTR PLTR SMCI MARA RIOT +4 | 3 | 5 | 0.23 | 0.44 | 6.7% | 14.4% | 38.0% | 48.3% | `default` |
| st_reversal | all | COIN MSTR PLTR SMCI MARA RIOT +4 | 3 | 49 | 0.08 | 0.44 | -13.5% | 14.4% | 84.6% | 48.3% | `hold=21;lookback=5;top_frac=0.1;trend_filter=0` |
| sector_rotation | all | COIN MSTR PLTR SMCI MARA RIOT +4 | 3 | 17 | -0.03 | 0.44 | -17.4% | 14.4% | 73.3% | 48.3% | `default` |
| xs_momentum | all | COIN MSTR PLTR SMCI MARA RIOT +4 | 3 | 19 | -0.20 | 0.44 | -23.3% | 14.4% | 77.6% | 48.3% | `lookback_months=6;skip_months=0;top_frac=0.3` |

### biotech

Symbols: XBI, IBB, MRNA, VRTX, REGN, BIIB, CRSP, NVAX, SRPT, BNTX

#### Strategies by median out-of-sample result (selected on sharpe)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | cash_secured_put † | 10 | 0.60 | 0.40 | 0.77 | 8.8% | 7.9% | 31.7% | 67.7% | 6/10 | 9/10 | 3/10 |
| 2 | wheel † | 10 | 0.42 | 0.40 | 0.58 | 8.2% | 7.9% | 42.9% | 67.7% | 5/10 | 6/10 | 5/10 |
| 3 | covered_call † | 10 | 0.39 | 0.40 | 0.33 | 6.1% | 7.9% | 42.7% | 67.7% | 2/10 | 6/10 | 5/10 |
| 4 | double_sevens | 10 | 0.36 | 0.40 | 0.23 | 6.9% | 7.9% | 40.6% | 67.7% | 3/10 | 7/10 | 7/10 |
| 5 | vol_target | 10 | 0.34 | 0.40 | 0.37 | 7.5% | 7.9% | 38.5% | 67.7% | 3/10 | 6/10 | 3/10 |
| 6 | trend_ensemble | 10 | 0.27 | 0.40 | 0.33 | 4.8% | 7.9% | 40.8% | 67.7% | 1/10 | 5/10 | 4/10 |
| 7 | kama_trend | 10 | 0.25 | 0.40 | 0.14 | -0.1% | 7.9% | 70.4% | 67.7% | 1/10 | 2/10 | 8/10 |
| 8 | golden_cross | 10 | 0.24 | 0.40 | 0.29 | 3.8% | 7.9% | 70.9% | 67.7% | 1/10 | 3/10 | 4/10 |
| 9 | turn_of_month | 10 | 0.24 | 0.40 | 0.22 | 3.9% | 7.9% | 52.6% | 67.7% | 1/10 | 3/10 | 6/10 |
| 10 | macd | 10 | 0.23 | 0.40 | 0.20 | 2.9% | 7.9% | 62.8% | 67.7% | 2/10 | 3/10 | 6/10 |
| 11 | jade_lizard † | 10 | 0.20 | 0.40 | -0.00 | 3.2% | 7.9% | 42.6% | 67.7% | 2/10 | 4/10 | 7/10 |
| 12 | leaps_trend_call † | 10 | 0.18 | 0.40 | 0.14 | 1.0% | 7.9% | 90.3% | 67.7% | 0/10 | 1/10 | 5/10 |
| 13 | ibs_reversion | 10 | 0.14 | 0.40 | 0.33 | 1.5% | 7.9% | 39.7% | 67.7% | 2/10 | 4/10 | 6/10 |
| 14 | rsi2 | 10 | 0.13 | 0.40 | 0.30 | 2.7% | 7.9% | 29.0% | 67.7% | 0/10 | 5/10 | 2/10 |
| 15 | sell_in_may | 10 | 0.12 | 0.40 | 0.19 | -4.4% | 7.9% | 69.5% | 67.7% | 0/10 | 0/10 | 2/10 |
| 16 | collar † | 10 | 0.11 | 0.40 | 0.11 | 2.4% | 7.9% | 40.7% | 67.7% | 0/10 | 2/10 | 6/10 |
| 17 | protective_put † | 10 | 0.10 | 0.40 | 0.14 | 1.5% | 7.9% | 55.6% | 67.7% | 0/10 | 2/10 | 6/10 |
| 18 | donchian | 10 | 0.09 | 0.40 | 0.14 | 2.1% | 7.9% | 22.3% | 67.7% | 0/10 | 6/10 | 3/10 |
| 19 | bollinger | 10 | 0.08 | 0.40 | 0.04 | 2.0% | 7.9% | 24.8% | 67.7% | 0/10 | 4/10 | 6/10 |
| 20 | long_straddle † | 10 | 0.03 | 0.40 | 0.01 | 2.5% | 7.9% | 7.2% | 67.7% | 2/10 | 7/10 | 7/10 |
| 21 | keltner_breakout | 10 | 0.03 | 0.40 | 0.04 | 0.5% | 7.9% | 55.1% | 67.7% | 1/10 | 2/10 | 5/10 |
| 22 | pmcc † | 10 | -0.25 | 0.40 | -0.38 | -0.7% | 7.9% | 32.8% | 67.7% | 0/10 | 4/10 | 6/10 |
| 23 | call_debit_spread † | 10 | -0.57 | 0.40 | -0.82 | -3.7% | 7.9% | 53.7% | 67.7% | 0/10 | 1/10 | 9/10 |
| 24 | vol_regime_spreads † | 10 | -0.66 | 0.40 | -1.40 | -2.8% | 7.9% | 54.3% | 67.7% | 0/10 | 0/10 | 8/10 |
| 25 | bull_put_spread † | 10 | -0.69 | 0.40 | -2.72 | 0.8% | 7.9% | 9.7% | 67.7% | 0/10 | 3/10 | 9/10 |
| 26 | calendar_spread † | 10 | -0.77 | 0.40 | -1.47 | -0.3% | 7.9% | 38.7% | 67.7% | 0/10 | 4/10 | 10/10 |
| 27 | iron_condor † | 10 | -0.92 | 0.40 | -2.49 | -0.3% | 7.9% | 17.9% | 67.7% | 0/10 | 3/10 | 10/10 |
| 28 | iron_fly † | 10 | -0.93 | 0.40 | -1.51 | -1.8% | 7.9% | 40.8% | 67.7% | 0/10 | 2/10 | 8/10 |
| 29 | trend_put_spread † | 10 | -1.02 | 0.40 | -2.35 | -0.9% | 7.9% | 29.7% | 67.7% | 0/10 | 2/10 | 9/10 |
| 30 | call_butterfly † | 10 | -1.07 | 0.40 | -1.68 | -9.0% | 7.9% | 74.4% | 67.7% | 0/10 | 1/10 | 10/10 |
| 31 | broken_wing_butterfly † | 10 | -1.10 | 0.40 | -2.58 | -3.8% | 7.9% | 46.6% | 67.7% | 0/10 | 2/10 | 9/10 |
| 32 | filtered_iron_condor † | 10 | -1.15 | 0.40 | -1.89 | -0.7% | 7.9% | 21.4% | 67.7% | 0/10 | 3/10 | 8/10 |

#### Best strategy/symbol pairs (selected on sharpe, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cash_secured_put † | VRTX | 22 | 21 | 0.91 | 0.58 | 12.8% | 19.8% | 23.0% | 67.7% | 0.56 | 0.29 | 40.9% | `delta=0.15;dte=14` (36.4%) |
| cash_secured_put † | IBB | 21 | 21 | 0.83 | 0.49 | 7.4% | 11.0% | 15.7% | 39.8% | 0.47 | 0.28 | 42.9% | `delta=0.15;dte=60` (47.6%) |
| wheel † | VRTX | 22 | 55 | 0.77 | 0.58 | 17.2% | 19.8% | 60.8% | 67.7% | 0.28 | 0.29 | 50.0% | `above_basis=1;call_delta=0.4;dte=30;put_delta=0.15` (27.3%) |
| vol_target | REGN | 22 | 37 | 0.71 | 0.67 | 14.5% | 24.3% | 30.0% | 59.7% | 0.48 | 0.41 | 27.3% | `band=0.25;lambda=0.9;target_vol=0.1` (13.6%) |
| cash_secured_put † | XBI | 16 | 21 | 0.70 | 0.52 | 8.5% | 13.9% | 18.4% | 63.9% | 0.46 | 0.22 | 43.8% | `delta=0.15;dte=14` (37.5%) |
| macd | REGN | 22 | 55 | 0.65 | 0.67 | 18.0% | 24.3% | 44.9% | 59.7% | 0.40 | 0.41 | 36.4% | `fast=8;signal=9;slow=21;trend_filter=0` (13.6%) |
| cash_secured_put † | CRSP | 5 | 21 | 0.63 | 0.02 | 12.0% | -12.2% | 14.5% | 67.7% | 0.83 | -0.18 | 60.0% | `delta=0.15;dte=45` (60.0%) |
| ibs_reversion | XBI | 16 | 37 | 0.59 | 0.52 | 12.1% | 13.9% | 37.7% | 63.9% | 0.32 | 0.22 | 43.8% | `ibs_entry=0.2;ibs_exit=0.8;max_days=5;trend=0` (25.0%) |
| wheel † | IBB | 21 | 55 | 0.59 | 0.49 | 8.3% | 11.0% | 26.8% | 39.8% | 0.31 | 0.28 | 47.6% | `above_basis=0;call_delta=0.4;dte=30;put_delta=0.15` (19.0%) |
| wheel † | REGN | 22 | 55 | 0.59 | 0.67 | 13.0% | 24.3% | 40.9% | 59.7% | 0.32 | 0.41 | 36.4% | `above_basis=1;call_delta=0.2;dte=45;put_delta=0.15` (22.7%) |

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| risk_parity | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 5 | 0.73 | 0.71 | 19.8% | 22.2% | 42.4% | 46.5% | `default` |
| equal_weight | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 1 | 0.71 | 0.71 | 22.2% | 22.2% | 46.5% | 46.5% | `default` |
| low_vol_stocks | all | XBI IBB MRNA VRTX REGN BIIB +4 | 3 | 10 | 0.64 | 0.46 | 16.8% | 15.6% | 27.8% | 46.2% | `top_frac=0.1;window=126` |
| dual_momentum | core | XBI REGN AGG | 16 | 4 | 0.60 | 0.72 | 16.8% | 15.2% | 45.6% | 31.0% | `default` |
| low_vol_stocks | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 10 | 0.59 | 0.71 | 14.6% | 22.2% | 48.0% | 46.5% | `top_frac=0.2;window=60` |
| tsmom | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 5 | 0.55 | 0.71 | 13.0% | 22.2% | 46.9% | 46.5% | `lookback_months=6` |
| faber_gtaa | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 5 | 0.54 | 0.71 | 12.3% | 22.2% | 38.6% | 46.5% | `lookback_months=12` |
| xs_momentum | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 19 | 0.53 | 0.71 | 16.9% | 22.2% | 68.7% | 46.5% | `lookback_months=9;skip_months=1;top_frac=0.2` |
| high52_momentum | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 7 | 0.50 | 0.71 | 13.3% | 22.2% | 68.3% | 46.5% | `top_frac=0.2;window=126` |
| risk_parity | all | XBI IBB MRNA VRTX REGN BIIB +4 | 3 | 5 | 0.49 | 0.46 | 15.3% | 15.6% | 38.3% | 46.2% | `vol_window=20` |
| equal_weight | all | XBI IBB MRNA VRTX REGN BIIB +4 | 3 | 1 | 0.46 | 0.46 | 15.6% | 15.6% | 46.2% | 46.2% | `default` |
| dual_momentum | all | MRNA XBI AGG | 4 | 4 | 0.44 | 0.43 | 20.9% | 16.2% | 66.8% | 49.3% | `default` |
| tsmom | all | XBI IBB MRNA VRTX REGN BIIB +4 | 3 | 5 | 0.42 | 0.46 | 11.7% | 15.6% | 14.5% | 46.2% | `lookback_months=3` |
| xs_momentum | all | XBI IBB MRNA VRTX REGN BIIB +4 | 3 | 19 | 0.42 | 0.46 | 16.0% | 15.6% | 59.9% | 46.2% | `default` |
| sector_rotation | all | XBI IBB MRNA VRTX REGN BIIB +4 | 3 | 17 | 0.37 | 0.46 | 9.0% | 15.6% | 58.5% | 46.2% | `lookback_months=3;top_n=2` |
| st_reversal | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 49 | 0.31 | 0.71 | 5.2% | 22.2% | 70.7% | 46.5% | `hold=10;lookback=3;top_frac=0.2;trend_filter=0` |
| faber_gtaa | all | XBI IBB MRNA VRTX REGN BIIB +4 | 3 | 5 | 0.31 | 0.46 | 9.0% | 15.6% | 19.5% | 46.2% | `lookback_months=12` |
| sector_rotation | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 17 | 0.30 | 0.71 | 0.2% | 22.2% | 94.4% | 46.5% | `lookback_months=3;top_n=1` |
| high52_momentum | all | XBI IBB MRNA VRTX REGN BIIB +4 | 3 | 7 | 0.01 | 0.46 | 0.9% | 15.6% | 29.5% | 46.2% | `default` |
| st_reversal | all | XBI IBB MRNA VRTX REGN BIIB +4 | 3 | 49 | -0.07 | 0.46 | -20.7% | 15.6% | 88.1% | 46.2% | `hold=10;lookback=5;top_frac=0.1;trend_filter=1` |

### highvol

Symbols: SPY, NVDA, QQQ, MU, AMD, AAPL, TSLA, META, MSFT, AMZN, GOOGL, INTC, ... (15 symbols)

#### Strategies by median out-of-sample result (selected on sharpe)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | vix_term_structure | 3 | 0.68 | 0.80 | 0.68 | 9.6% | 14.5% | 36.8% | 35.1% | 0/3 | 0/3 | 2/3 |
| 2 | ibs_reversion | 15 | 0.65 | 0.65 | 0.52 | 9.6% | 17.1% | 37.7% | 60.9% | 5/15 | 8/15 | 9/15 |
| 3 | vrp_timing | 3 | 0.61 | 0.53 | 0.61 | 10.4% | 10.5% | 37.7% | 55.2% | 2/3 | 2/3 | 3/3 |
| 4 | golden_cross | 15 | 0.61 | 0.65 | 0.55 | 13.3% | 17.1% | 45.4% | 60.9% | 5/15 | 9/15 | 8/15 |
| 5 | wheel † | 15 | 0.60 | 0.62 | 0.59 | 9.1% | 17.1% | 38.8% | 56.1% | 5/15 | 8/15 | 9/15 |
| 6 | vol_target | 15 | 0.59 | 0.65 | 0.68 | 10.8% | 17.1% | 30.4% | 60.9% | 7/15 | 10/15 | 6/15 |
| 7 | trend_ensemble | 15 | 0.56 | 0.65 | 0.65 | 11.2% | 17.1% | 32.9% | 60.9% | 3/15 | 10/15 | 4/15 |
| 8 | cash_secured_put † | 15 | 0.55 | 0.62 | 0.72 | 9.2% | 17.1% | 29.3% | 56.1% | 6/15 | 7/15 | 5/15 |
| 9 | vrp_put_write † | 3 | 0.53 | 0.53 | 0.45 | 4.7% | 10.5% | 22.3% | 55.2% | 1/3 | 1/3 | 2/3 |
| 10 | covered_call † | 15 | 0.49 | 0.62 | 0.48 | 8.5% | 17.1% | 35.9% | 56.1% | 1/15 | 5/15 | 8/15 |
| 11 | kama_trend | 15 | 0.49 | 0.65 | 0.39 | 10.6% | 17.1% | 44.8% | 60.9% | 1/15 | 5/15 | 11/15 |
| 12 | double_sevens | 15 | 0.46 | 0.65 | 0.51 | 7.7% | 17.1% | 43.2% | 60.9% | 2/15 | 3/15 | 6/15 |
| 13 | rsi2 | 15 | 0.45 | 0.65 | 0.40 | 5.3% | 17.1% | 27.3% | 60.9% | 3/15 | 6/15 | 8/15 |
| 14 | donchian | 15 | 0.42 | 0.65 | 0.49 | 5.1% | 17.1% | 15.0% | 60.9% | 1/15 | 7/15 | 6/15 |
| 15 | turn_of_month | 15 | 0.42 | 0.65 | 0.43 | 8.2% | 17.1% | 48.9% | 60.9% | 2/15 | 5/15 | 9/15 |
| 16 | protective_put † | 15 | 0.41 | 0.62 | 0.37 | 9.0% | 17.1% | 42.5% | 56.1% | 0/15 | 1/15 | 8/15 |
| 17 | sell_in_may | 15 | 0.39 | 0.65 | 0.42 | 8.9% | 17.1% | 61.2% | 60.9% | 1/15 | 2/15 | 8/15 |
| 18 | vix_spike_reversion | 3 | 0.36 | 0.53 | 0.18 | 4.5% | 10.5% | 17.7% | 55.2% | 0/3 | 1/3 | 2/3 |
| 19 | keltner_breakout | 15 | 0.35 | 0.65 | 0.39 | 6.4% | 17.1% | 34.5% | 60.9% | 1/15 | 1/15 | 4/15 |
| 20 | macd | 15 | 0.31 | 0.65 | 0.43 | 5.5% | 17.1% | 48.1% | 60.9% | 2/15 | 3/15 | 2/15 |
| 21 | leaps_trend_call † | 15 | 0.30 | 0.62 | 0.38 | 4.7% | 17.1% | 71.7% | 56.1% | 1/15 | 1/15 | 9/15 |
| 22 | collar † | 15 | 0.29 | 0.62 | 0.29 | 6.1% | 17.1% | 33.2% | 56.1% | 0/15 | 1/15 | 6/15 |
| 23 | long_straddle † | 15 | 0.25 | 0.62 | 0.17 | 2.6% | 17.1% | 7.4% | 56.1% | 0/15 | 7/15 | 9/15 |
| 24 | bollinger | 15 | 0.24 | 0.65 | 0.25 | 4.4% | 17.1% | 26.9% | 60.9% | 1/15 | 4/15 | 8/15 |
| 25 | jade_lizard † | 15 | 0.17 | 0.62 | 0.05 | 3.0% | 17.1% | 37.7% | 56.1% | 1/15 | 3/15 | 12/15 |
| 26 | call_debit_spread † | 15 | -0.07 | 0.62 | -0.63 | 1.6% | 17.1% | 27.2% | 56.1% | 0/15 | 0/15 | 15/15 |
| 27 | pmcc † | 15 | -0.14 | 0.62 | -0.33 | 1.1% | 17.1% | 28.0% | 56.1% | 0/15 | 2/15 | 12/15 |
| 28 | vol_regime_spreads † | 15 | -0.16 | 0.62 | -0.83 | 0.7% | 17.1% | 30.2% | 56.1% | 0/15 | 1/15 | 14/15 |
| 29 | calendar_spread † | 15 | -0.32 | 0.62 | -1.63 | 0.3% | 17.1% | 26.3% | 56.1% | 0/15 | 1/15 | 15/15 |
| 30 | trend_put_spread † | 15 | -0.59 | 0.62 | -2.31 | 0.3% | 17.1% | 18.0% | 56.1% | 0/15 | 1/15 | 15/15 |
| 31 | bull_put_spread † | 15 | -0.88 | 0.62 | -1.95 | 0.4% | 17.1% | 7.5% | 56.1% | 0/15 | 4/15 | 13/15 |
| 32 | filtered_iron_condor † | 15 | -0.96 | 0.62 | -1.38 | 0.3% | 17.1% | 16.0% | 56.1% | 1/15 | 2/15 | 11/15 |
| 33 | iron_fly † | 15 | -1.07 | 0.62 | -2.01 | -3.6% | 17.1% | 55.8% | 56.1% | 0/15 | 0/15 | 15/15 |
| 34 | call_butterfly † | 15 | -1.19 | 0.62 | -2.04 | -7.1% | 17.1% | 66.1% | 56.1% | 0/15 | 0/15 | 15/15 |
| 35 | iron_condor † | 15 | -1.24 | 0.62 | -2.40 | -1.3% | 17.1% | 21.8% | 56.1% | 0/15 | 1/15 | 14/15 |
| 36 | broken_wing_butterfly † | 15 | -1.30 | 0.62 | -3.00 | -4.6% | 17.1% | 54.6% | 56.1% | 0/15 | 0/15 | 14/15 |

#### Best strategy/symbol pairs (selected on sharpe, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| vol_target | AVGO | 12 | 37 | 1.19 | 1.08 | 21.6% | 44.1% | 21.7% | 48.3% | 1.00 | 0.91 | 16.7% | `band=0.25;lambda=0.94;target_vol=0.1` (50.0%) |
| vol_target | AAPL | 22 | 37 | 1.05 | 0.95 | 18.0% | 31.0% | 29.7% | 60.9% | 0.61 | 0.51 | 18.2% | `band=0.1;lambda=0.9;target_vol=0.1` (13.6%) |
| cash_secured_put † | AVGO | 7 | 21 | 1.00 | 0.96 | 21.9% | 43.3% | 44.0% | 48.3% | 0.50 | 0.90 | 28.6% | `default` (28.6%) |
| trend_ensemble | AAPL | 22 | 19 | 0.99 | 0.95 | 16.4% | 31.0% | 34.4% | 60.9% | 0.48 | 0.51 | 22.7% | `l1=21;l2=126;l3=252;target_vol=0.12` (18.2%) |
| covered_call † | AVGO | 7 | 21 | 0.96 | 0.96 | 23.6% | 43.3% | 37.0% | 48.3% | 0.64 | 0.90 | 28.6% | `delta=0.7;dte=30` (42.9%) |
| wheel † | AAPL | 12 | 55 | 0.96 | 0.82 | 15.6% | 23.9% | 23.8% | 38.5% | 0.65 | 0.62 | 33.3% | `above_basis=1;call_delta=0.3;dte=30;put_delta=0.15` (16.7%) |
| macd | AAPL | 22 | 55 | 0.95 | 0.95 | 19.8% | 31.0% | 27.3% | 60.9% | 0.72 | 0.51 | 22.7% | `fast=16;signal=12;slow=35;trend_filter=0` (18.2%) |
| vol_target | NVDA | 22 | 37 | 0.94 | 0.82 | 20.1% | 35.0% | 34.3% | 85.1% | 0.59 | 0.41 | 31.8% | `band=0.25;lambda=0.9;target_vol=0.15` (13.6%) |
| golden_cross | AAPL | 22 | 21 | 0.93 | 0.95 | 25.4% | 31.0% | 45.4% | 60.9% | 0.56 | 0.51 | 45.5% | `fast=10;slow=150` (27.3%) |
| cash_secured_put † | AMZN | 10 | 21 | 0.92 | 0.67 | 10.5% | 20.8% | 19.6% | 56.1% | 0.54 | 0.37 | 20.0% | `default` (40.0%) |

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| xs_momentum | core | SPY NVDA QQQ MU AMD AAPL +9 | 10 | 19 | 1.05 | 0.99 | 44.2% | 29.7% | 46.6% | 41.1% | `lookback_months=9;skip_months=0;top_frac=0.2` |
| faber_gtaa | core | SPY NVDA QQQ MU AMD AAPL +9 | 10 | 5 | 1.02 | 0.99 | 22.6% | 29.7% | 27.9% | 41.1% | `lookback_months=12` |
| equal_weight | core | SPY NVDA QQQ MU AMD AAPL +9 | 10 | 1 | 0.99 | 0.99 | 29.7% | 29.7% | 41.1% | 41.1% | `default` |
| tsmom | core | SPY NVDA QQQ MU AMD AAPL +9 | 10 | 5 | 0.96 | 0.99 | 21.9% | 29.7% | 33.2% | 41.1% | `lookback_months=6` |
| sector_rotation | core | SPY NVDA QQQ MU AMD AAPL +9 | 10 | 17 | 0.93 | 0.99 | 44.8% | 29.7% | 62.8% | 41.1% | `lookback_months=3;top_n=5` |
| risk_parity | core | SPY NVDA QQQ MU AMD AAPL +9 | 10 | 5 | 0.91 | 0.99 | 24.3% | 29.7% | 37.1% | 41.1% | `vol_window=20` |
| high52_momentum | core | SPY NVDA QQQ MU AMD AAPL +9 | 10 | 7 | 0.84 | 0.99 | 22.9% | 29.7% | 37.3% | 41.1% | `top_frac=0.3;window=126` |
| dual_momentum | core | SPY NVDA AGG | 18 | 4 | 0.79 | 1.00 | 25.7% | 22.0% | 51.4% | 37.6% | `default` |
| low_vol_stocks | core | SPY NVDA QQQ MU AMD AAPL +9 | 10 | 10 | 0.69 | 0.99 | 15.6% | 29.7% | 33.5% | 41.1% | `top_frac=0.3;window=60` |
| st_reversal | core | SPY NVDA QQQ MU AMD AAPL +9 | 10 | 49 | 0.69 | 0.99 | 23.3% | 29.7% | 58.7% | 41.1% | `hold=5;lookback=3;top_frac=0.2;trend_filter=0` |

### assets

Symbols: SPY, EFA, IEF, VNQ, GLD, VTI, DBC, AGG, TLT, SHY, XLB, XLE, ... (19 symbols)

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| permanent_portfolio | default | SPY TLT GLD SHY | 17 | 1 | 0.67 | 0.68 | 6.3% | 6.3% | 18.5% | 18.8% | `default` |
| sixty_forty | default | SPY TLT | 19 | 1 | 0.64 | 0.62 | 8.3% | 7.5% | 31.3% | 28.8% | `default` |
| equal_weight | default | SPY EFA IEF VNQ GLD | 17 | 1 | 0.63 | 0.63 | 8.1% | 8.1% | 22.3% | 22.3% | `default` |
| risk_parity | default | SPY TLT IEF GLD | 17 | 5 | 0.57 | 0.65 | 5.4% | 6.6% | 22.3% | 21.9% | `vol_window=20` |
| tsmom | default | SPY EFA IEF TLT GLD | 17 | 5 | 0.50 | 0.64 | 4.5% | 6.7% | 8.1% | 22.9% | `lookback_months=3` |
| dual_momentum | default | SPY EFA AGG | 18 | 4 | 0.41 | 0.54 | 6.7% | 8.0% | 37.4% | 28.8% | `default` |
| sector_rotation | default | XLB XLE XLF XLI XLK XLP +3 | 22 | 17 | 0.40 | 0.54 | 7.6% | 10.4% | 33.0% | 53.5% | `lookback_months=9;top_n=1` |
| faber_gtaa | default | VTI EFA IEF VNQ DBC | 16 | 5 | 0.36 | 0.47 | 4.0% | 6.6% | 14.3% | 26.5% | `lookback_months=6` |

### largecap

Symbols: AAPL, MSFT, AMZN, INTC, CSCO, ORCL, IBM, QCOM, TXN, ADBE, NVDA, JPM, ... (50 symbols)

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| dual_momentum | core | NVDA AAPL AGG | 18 | 4 | 1.09 | 1.15 | 39.7% | 27.9% | 48.7% | 36.3% | `lookback_months=9` |
| sector_rotation | core | AAPL MSFT AMZN INTC CSCO ORCL +44 | 22 | 17 | 0.84 | 0.66 | 29.1% | 15.2% | 60.3% | 60.5% | `lookback_months=3;top_n=1` |
| faber_gtaa | core | AAPL MSFT AMZN INTC CSCO ORCL +44 | 22 | 5 | 0.75 | 0.66 | 10.5% | 15.2% | 22.6% | 60.5% | `lookback_months=12` |
| high52_momentum | core | AAPL MSFT AMZN INTC CSCO ORCL +44 | 22 | 7 | 0.67 | 0.66 | 12.2% | 15.2% | 46.8% | 60.5% | `top_frac=0.4;window=126` |
| equal_weight | core | AAPL MSFT AMZN INTC CSCO ORCL +44 | 22 | 1 | 0.66 | 0.66 | 15.2% | 15.2% | 60.5% | 60.5% | `default` |
| xs_momentum | core | AAPL MSFT AMZN INTC CSCO ORCL +44 | 22 | 19 | 0.66 | 0.66 | 13.0% | 15.2% | 34.8% | 60.5% | `lookback_months=9;skip_months=0;top_frac=0.2` |
| risk_parity | core | AAPL MSFT AMZN INTC CSCO ORCL +44 | 22 | 5 | 0.65 | 0.66 | 13.9% | 15.2% | 54.0% | 60.5% | `vol_window=20` |
| tsmom | core | AAPL MSFT AMZN INTC CSCO ORCL +44 | 22 | 5 | 0.65 | 0.66 | 9.3% | 15.2% | 24.7% | 60.5% | `lookback_months=3` |
| low_vol_stocks | core | AAPL MSFT AMZN INTC CSCO ORCL +44 | 22 | 10 | 0.57 | 0.66 | 9.3% | 15.2% | 35.6% | 60.5% | `top_frac=0.3;window=252` |
| st_reversal | core | AAPL MSFT AMZN INTC CSCO ORCL +44 | 22 | 49 | 0.45 | 0.66 | 11.0% | 15.2% | 60.1% | 60.5% | `hold=5;lookback=3;top_frac=0.1;trend_filter=0` |

### pairs

Symbols: EWA, EWC, GLD, SLV, SPY, IWM, XLP, XLU, EFA, EEM, TLT, IEF

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| pairs_ratio_reversion | pair | XLP XLU | 22 | 37 | 0.40 | 0.55 | 6.4% | 9.4% | 32.6% | 39.4% | `entry_z=2.5;exit_z=0;stop_z=0;window=60` |
| pairs_ratio_reversion | pair | SPY IWM | 22 | 37 | 0.33 | 0.47 | 6.1% | 9.8% | 42.7% | 56.7% | `entry_z=2.5;exit_z=0;stop_z=0;window=60` |
| pairs_ratio_reversion | pair | EWA EWC | 22 | 37 | 0.30 | 0.36 | 5.3% | 7.6% | 34.0% | 63.2% | `entry_z=1.5;exit_z=0;stop_z=0;window=120` |
| pairs_ratio_reversion | pair | GLD SLV | 16 | 37 | 0.28 | 0.17 | 5.3% | 2.7% | 42.5% | 58.3% | `default` |
| pairs_ratio_reversion | pair | EFA EEM | 19 | 37 | 0.20 | 0.24 | 3.5% | 4.3% | 44.9% | 59.2% | `entry_z=2.5;exit_z=0;stop_z=0;window=30` |
| pairs_ratio_reversion | pair | TLT IEF | 19 | 37 | 0.15 | 0.20 | 2.3% | 3.1% | 21.9% | 37.1% | `entry_z=1.5;exit_z=0.5;stop_z=0;window=30` |

## Robust pairs

Strategy / symbol pairs that clear every gate (8+ folds, 30+ OOS trades, OOS Sharpe and Calmar both above B&H, 60%+ profitable folds), ranked by Sharpe advantage. Output of `bm-lab`, bottom of `docs/lab/summary.md`. 40 pairs pass. 15 are † put-writing (plain 7, wheel 7, VRP-gated 1) on liquid names, and one is the SPY `filtered_iron_condor` (2.5% CAGR, 4.8% max drawdown). Among real-price strategies, the ones that pass are mean-reversion or trend on the index ETFs and a few high-beta names (new this round: `ibs_reversion` on SPY, BIIB, INTC, MU; `double_sevens` on META; `kama_trend` on TSLA; `keltner_breakout` on MSTR; `vrp_timing` on QQQ and DIA), and they give up CAGR for lower drawdown. **None of these is a recommendation**: each pair is the best of hundreds, and an equal-weight pile of survivors would have done better than most.

| Strategy | Symbol | Folds | OOS trades | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Profitable folds | Beat B&H in folds | Most-chosen config (share) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cash_secured_put † | IBB | 21 | 153 | 0.83 | 0.49 | 7.4% | 11.0% | 15.7% | 39.8% | 90.5% | 42.9% | `delta=0.15;dte=60` (47.6%) |
| double_sevens | META | 10 | 63 | 0.87 | 0.53 | 17.3% | 17.1% | 16.7% | 76.7% | 90.0% | 50.0% | `n=10;trend=100` (60.0%) |
| cash_secured_put † | VRTX | 22 | 255 | 0.91 | 0.58 | 12.8% | 19.8% | 23.0% | 67.7% | 95.5% | 40.9% | `delta=0.15;dte=14` (36.4%) |
| macd | MSTR | 22 | 183 | 0.74 | 0.45 | 27.8% | 11.6% | 59.8% | 89.3% | 63.6% | 54.5% | `fast=16;signal=12;slow=35;trend_filter=0` (22.7%) |
| cash_secured_put † | MSFT | 22 | 243 | 0.88 | 0.62 | 9.5% | 16.0% | 19.2% | 57.9% | 90.9% | 36.4% | `default` (45.5%) |
| cash_secured_put † | AMZN | 10 | 125 | 0.92 | 0.67 | 10.5% | 20.8% | 19.6% | 56.1% | 90.0% | 20.0% | `default` (40.0%) |
| turn_of_month | META | 10 | 115 | 0.78 | 0.53 | 22.8% | 17.1% | 56.4% | 76.7% | 80.0% | 60.0% | `days_after=3;days_before=5` (30.0%) |
| bollinger | IWM | 22 | 75 | 0.62 | 0.39 | 5.4% | 8.6% | 13.0% | 58.6% | 86.4% | 50.0% | `k=1.5;max_days=10;period=10;trend=100` (13.6%) |
| wheel † | IWM | 22 | 216 | 0.60 | 0.39 | 9.1% | 8.6% | 37.2% | 58.6% | 86.4% | 50.0% | `above_basis=0;call_delta=0.3;dte=45;put_delta=0.15` (18.2%) |
| ibs_reversion | BIIB | 22 | 532 | 0.53 | 0.33 | 11.4% | 7.1% | 41.8% | 76.2% | 86.4% | 45.5% | `ibs_entry=0.1;ibs_exit=0.8;max_days=5;trend=0` (22.7%) |
| vrp_put_write † | SPY | 22 | 269 | 0.72 | 0.53 | 6.4% | 10.5% | 22.3% | 55.2% | 95.5% | 27.3% | `delta=0.15;dte=14;min_vrp=2` (22.7%) |
| cash_secured_put † | XBI | 16 | 181 | 0.70 | 0.52 | 8.5% | 13.9% | 18.4% | 63.9% | 93.8% | 43.8% | `delta=0.15;dte=14` (37.5%) |
| cash_secured_put † | BIIB | 22 | 254 | 0.50 | 0.33 | 9.0% | 7.1% | 41.2% | 76.2% | 86.4% | 59.1% | `delta=0.15;dte=14` (31.8%) |
| ibs_reversion | INTC | 22 | 544 | 0.47 | 0.32 | 10.1% | 6.7% | 37.7% | 70.8% | 68.2% | 45.5% | `ibs_entry=0.1;ibs_exit=0.8;max_days=10;trend=0` (27.3%) |
| filtered_iron_condor † | SPY | 22 | 294 | 0.67 | 0.53 | 2.5% | 10.5% | 4.8% | 55.2% | 90.9% | 18.2% | `delta=0.07;dte=30;max_vol_rank=1;min_vol_rank=0;profit_take=0.75;width_pct=0.08` (18.2%) |
| wheel † | AAPL | 12 | 120 | 0.96 | 0.82 | 15.6% | 23.9% | 23.8% | 38.5% | 91.7% | 33.3% | `above_basis=1;call_delta=0.3;dte=30;put_delta=0.15` (16.7%) |
| cash_secured_put † | IWM | 22 | 214 | 0.53 | 0.39 | 7.1% | 8.6% | 29.7% | 58.6% | 81.8% | 40.9% | `delta=0.15;dte=45` (36.4%) |
| ibs_reversion | SPY | 22 | 465 | 0.67 | 0.53 | 7.2% | 10.5% | 15.7% | 55.2% | 86.4% | 18.2% | `ibs_entry=0.1;ibs_exit=0.6;max_days=5;trend=100` (13.6%) |
| wheel † | TSLA | 10 | 88 | 0.91 | 0.79 | 28.7% | 37.3% | 48.6% | 73.6% | 100.0% | 60.0% | `above_basis=1;call_delta=0.4;dte=45;put_delta=0.2` (30.0%) |
| wheel † | DIA | 22 | 246 | 0.62 | 0.51 | 7.1% | 9.7% | 29.7% | 51.9% | 90.9% | 40.9% | `above_basis=0;call_delta=0.3;dte=45;put_delta=0.15` (18.2%) |
| cash_secured_put † | META | 10 | 102 | 0.64 | 0.53 | 13.0% | 17.1% | 46.9% | 76.7% | 90.0% | 30.0% | `delta=0.15;dte=14` (40.0%) |
| ibs_reversion | MU | 22 | 483 | 0.69 | 0.58 | 16.7% | 20.2% | 49.5% | 90.9% | 68.2% | 50.0% | `ibs_entry=0.2;ibs_exit=0.8;max_days=5;trend=200` (22.7%) |
| kama_trend | TSLA | 11 | 134 | 0.85 | 0.75 | 32.1% | 33.2% | 53.8% | 73.6% | 63.6% | 45.5% | `band=0;er_n=10;fast=2;slow=60` (27.3%) |
| wheel † | GOOGL | 16 | 156 | 0.92 | 0.82 | 11.6% | 22.6% | 21.9% | 44.3% | 93.8% | 25.0% | `above_basis=1;call_delta=0.3;dte=45;put_delta=0.15` (31.2%) |
| wheel † | IBB | 21 | 210 | 0.59 | 0.49 | 8.3% | 11.0% | 26.8% | 39.8% | 81.0% | 47.6% | `above_basis=0;call_delta=0.4;dte=30;put_delta=0.15` (19.0%) |
| rsi2 | SPY | 22 | 216 | 0.63 | 0.53 | 5.9% | 10.5% | 10.8% | 55.2% | 90.9% | 27.3% | `exit_sma=5;rsi_entry=15;trend=100` (18.2%) |
| keltner_breakout | MSTR | 22 | 39 | 0.55 | 0.45 | 14.9% | 11.6% | 73.2% | 89.3% | 68.2% | 31.8% | `atr_n=10;ema_n=40;mult=3` (22.7%) |
| wheel † | BIIB | 22 | 308 | 0.42 | 0.33 | 8.0% | 7.1% | 41.6% | 76.2% | 77.3% | 59.1% | `above_basis=0;call_delta=0.4;dte=14;put_delta=0.15` (27.3%) |
| vrp_timing | QQQ | 22 | 131 | 0.74 | 0.65 | 13.4% | 14.5% | 20.2% | 53.4% | 90.9% | 31.8% | `rv_window=10;smooth=1;w_low=0` (22.7%) |
| vrp_timing | DIA | 22 | 60 | 0.59 | 0.51 | 10.0% | 9.7% | 49.5% | 51.9% | 86.4% | 40.9% | `rv_window=10;smooth=5;w_low=0` (31.8%) |
| trend_ensemble | NVDA | 22 | 79 | 0.90 | 0.82 | 23.5% | 35.0% | 35.1% | 85.1% | 72.7% | 31.8% | `l1=21;l2=63;l3=126;target_vol=0.18` (18.2%) |
| trend_ensemble | NFLX | 20 | 47 | 0.84 | 0.76 | 22.4% | 30.6% | 39.0% | 82.0% | 80.0% | 25.0% | `l1=21;l2=126;l3=252;target_vol=0` (25.0%) |
| vrp_timing | SPY | 22 | 84 | 0.61 | 0.53 | 10.4% | 10.5% | 37.7% | 55.2% | 90.9% | 31.8% | `rv_window=21;smooth=1;w_low=0` (27.3%) |
| rsi2 | IWM | 22 | 114 | 0.46 | 0.39 | 4.5% | 8.6% | 10.7% | 58.6% | 81.8% | 45.5% | `exit_sma=10;rsi_entry=5;trend=150` (18.2%) |
| ibs_reversion | DIA | 22 | 545 | 0.58 | 0.51 | 7.2% | 9.7% | 18.0% | 51.9% | 81.8% | 31.8% | `ibs_entry=0.2;ibs_exit=0.8;max_days=10;trend=0` (22.7%) |
| ibs_reversion | XBI | 16 | 504 | 0.59 | 0.52 | 12.1% | 13.9% | 37.7% | 63.9% | 68.8% | 43.8% | `ibs_entry=0.2;ibs_exit=0.8;max_days=5;trend=0` (25.0%) |
| donchian | MSTR | 22 | 62 | 0.52 | 0.45 | 8.7% | 11.6% | 47.5% | 89.3% | 72.7% | 40.9% | `atr_n=10;entry=20;exit=10;stop_atr=2` (13.6%) |
| trend_ensemble | MARA | 10 | 62 | 0.64 | 0.57 | 29.3% | -5.3% | 83.0% | 98.5% | 60.0% | 70.0% | `l1=42;l2=63;l3=126;target_vol=0` (50.0%) |
| ibs_reversion | MSFT | 22 | 631 | 0.67 | 0.62 | 12.4% | 16.0% | 26.5% | 57.9% | 77.3% | 27.3% | `ibs_entry=0.2;ibs_exit=0.8;max_days=10;trend=0` (27.3%) |
| double_sevens | SPY | 22 | 257 | 0.57 | 0.53 | 7.3% | 10.5% | 30.8% | 55.2% | 81.8% | 27.3% | `n=5;trend=100` (36.4%) |

## What failed

- **Credit spreads and condors** (`iron_condor`, `bull_put_spread` †, and in round three `trend_put_spread`, `filtered_iron_condor`, `iron_fly`, `broken_wing_butterfly`): 0 to 1 of 36 symbols beat B&H on Sharpe, median Sharpe -0.9 to -1.3, median CAGR near zero, no better than cash (average yield about 2%). The model's per-leg half-spread, $0.65 per contract and the small risk sizing eat the credit; trend filters, a vol-rank cap and wider wings did not change the sign.
- **Defined-risk stock hedges** (`collar`, `protective_put` †): 0/36 beat B&H Sharpe; the put premium costs more than the drawdown it removes on these names.
- **Mean reversion on single stocks** (`bollinger` Sharpe 0.13, `rsi2` 0.29 vs B&H 0.57): small positive on SPY/IWM/AMZN, negative or flat on the speculative names (highrisk `rsi2` 0.07, `bollinger` 0.04).
- **Seasonality**: `sell_in_may` 3/37 and `turn_of_month` 5/37 beat B&H Sharpe; `turn_of_month` is negative on highrisk (-3.9% CAGR).
- **Trend on biotech**: `golden_cross` has a 70.9% median drawdown there (B&H 67.7%): whipsaw plus gap-downs on trial readouts. `macd` and `donchian` are no better on Sharpe.
- **Parameter tuning**: see finding 4. The optimum moves almost every year (`distinct_cfgs` is typically 8 to 12 of 22 folds) and is usually not better than the default.
- **Multi-asset tilts**: `dual_momentum`, `sector_rotation`, `tsmom` and `faber_gtaa` match or trail plain 1/N rebalancing on Sharpe almost everywhere; the exceptions cut drawdown (`faber_gtaa` index: max DD 18.7% vs 54.1%; tech: 30.0% vs 46.6%) at the cost of CAGR. In `assets` every tilt trails 1/N except 60/40 and the permanent portfolio, which tie it. `sector_rotation` with `top_n=1` on biotech: 94% drawdown.
- **Round two failures**: `st_reversal` (Sharpe 0.45 vs 0.66 on 50 large caps; negative CAGR on the young-ticker highrisk and biotech baskets), `pairs_ratio_reversion` (1 of 6 pairs beat 50/50), `keltner_breakout` (SPY Sharpe 0.04), `kama_trend` and `double_sevens` (median 0.37 and 0.35 vs 0.57), `vix_term_structure` and `vix_spike_reversion` (0 of 4 index ETFs beat B&H Sharpe). `xs_momentum` on the speculative names is negative (highrisk Sharpe -0.20, 3 folds) and below 1/N on biotech. Published stock-factor premia (momentum, 52-week high, low volatility, reversal) show up here as drawdown reduction, not as extra Sharpe, in a 50-name survivor universe, which matches McLean and Pontiff's finding that anomaly returns fall by more than half after publication.
- **Round three failures** (S51-S61): `call_butterfly` (-1.29), `broken_wing_butterfly` (-1.33), `calendar_spread` (-0.65), `call_debit_spread` (-0.30), `vol_regime_spreads` (-0.54), `pmcc` (-0.17): negative median out-of-sample Sharpe on 36 symbols, 0 to 11 of 36 beat B&H Calmar. `jade_lizard` (0.14) and `leaps_trend_call` (0.21) are positive but below the plain put-write and B&H, and `leaps_trend_call` has an 82.6% median drawdown. See the round-three section for why (thin modelled premium, costs, no edge on debit structures).
- **Young tickers** (COIN, RIVN, AFRM, UPST, SOFI, HOOD, PLTR...) have 3 to 4 folds. Their numbers are shown but carry little weight.

## What to give the agents as defaults

Only things with real-price evidence, plus one clearly labelled hypothesis.

| Use | Strategy and parameters | Why | Limits |
|---|---|---|---|
| Default risk overlay for any long equity idea | `vol_target`, catalog defaults (target 12% vol, EWMA 0.94, 10% band) | Median max DD 30% vs 66%, Calmar 0.30 vs 0.22 on 37 symbols; tuned parameters did not beat the defaults (median Sharpe 0.55 both) | Lower CAGR than B&H; long-only, never levers up |
| Drawdown-first trend following on high-beta names | `donchian` defaults (20/10, 2 ATR stop) | DD 16% vs 66% median; wins Calmar on 22/37 | Sharpe and CAGR below B&H; best on MSTR/MARA-style names, weak on biotech |
| Index trend filter | `golden_cross` 50/200 default | Median DD 55.6% vs 66.4%, but Sharpe 0.43 vs 0.57 and the default beats the tuned pick | Marginal; only as a regime flag |
| Hypothesis to verify on the live chain | † `cash_secured_put`, 15-delta, 30 DTE (the default), liquid large caps or index ETFs, size within the 5% position limit | Median Sharpe 0.59 vs 0.54 and max drawdown 28.9% vs 61.8% in the model, 19/36 and 25/36 symbols beat B&H on Sharpe and Calmar; default parameters 0.71 | Synthetic prices with a built-in premium (the prior version of this row read 0.71 and 24/36 before the smile fix); check real IV, spread and assignment before trusting any of it |
| Baskets | `equal_weight` as the null; `faber_gtaa` (10 months) only as a defensive tilt | Nothing beats 1/N on Sharpe; Faber halves drawdown for lower CAGR | Do not rank agents' picks against SPY alone: use 1/N of the same names |
| Defensive trend overlay (round two) | `trend_ensemble`, defaults (1/3/12-month votes, 12% vol cap) | Median max DD 38.8% vs 66.4%, beats B&H Calmar on 21/37; default 0.45 vs tuned 0.47 Sharpe | Median Sharpe 0.47 < B&H 0.57; a drawdown tool like `vol_target`, not a return engine |
| Momentum basket with smaller drawdowns (round two) | `xs_momentum` defaults (12-1, top 30%) on a diversified list | 50 large caps: Sharpe equal to 1/N, drawdown 34.8% vs 60.5% | Negative on speculative names; no Sharpe edge; survivors |

Do not give the agents (round three): all eleven defined-risk spread structures (`trend_put_spread`, `call_debit_spread`, `filtered_iron_condor`, `iron_fly`, `call_butterfly`, `broken_wing_butterfly`, `jade_lizard`, `pmcc`, `calendar_spread`, `vol_regime_spreads`, `leaps_trend_call`): none beat B&H, and nine lose money out of sample.

Do not give the agents (round two): `st_reversal`, `pairs_ratio_reversion`, `keltner_breakout`, `kama_trend`, `double_sevens`, `vix_term_structure`, `vix_spike_reversion`. `vrp_put_write` and `wheel` carry the same synthetic-price warning as `cash_secured_put`, and neither beats it.

Do not give the agents: `iron_condor`, `bull_put_spread`, `collar`, `protective_put`, `sell_in_may`, `bollinger`, `macd`, or any "optimised" parameter set from this lab. If an agent proposes a trade from one of these, `bm-risk` still has the final say; the lab only says the idea has not paid in the model.

## Caveats

1. **Survivorship and selection bias.** All tickers are alive and large today. Equal-weight B&H of the ten mega-cap tech names returns 34% a year with a 1.04 Sharpe over the 2017-2026 OOS window because we picked the winners in hindsight. The high-volume 15 were chosen by recent volume. No delisted names (LEH, SIVB, BBBY...) are included, which flatters everything long-only, trend filters included.
   - **How big the gap is.** `bm-lab survivorship --date 2005-01-03` measures it from point-in-time S&P 500 membership (fja05680/sp500, MIT; tickers as used at the time, which a later company can reuse; the 1996-2000 lists may miss a few names). In that file, 280 of the 503 members on 2026-08-18 were not members on 2005-01-03, and 272 of the 495 members on 2005-01-03 have since left (2015-01-02: 195 joined, 191 left; 2020-01-02: 114 and 116). Ticker changes (ANTM to ELV, BBT to TFC) count as one leave plus one join, so these counts include renames and overstate true turnover somewhat; even so, a today's-list backtest from 2005 holds roughly half of its names with hindsight and misses roughly half of the real index.
   - **`--universe sp500pit`** runs the factor baskets on the start-date members instead. It fixes the picks, not the data: Yahoo has no prices for most delisted names, and the engine (`Market::build` intersects calendars) cannot hold a member that delists mid-run or lists late. Those members are counted (`partial` and `no_data` in `sp500pit_members.csv`) and left out, so the result is still an upper bound, a smaller one. Non-retryable "not found" answers are not retried, so the run does not wait on every delisted ticker.
   - **Next step (engine, not done here).** True per-date masking needs `bm-backtest` changes: a union calendar with a `listed` mask per series, `BarContext` showing only listed symbols, a forced sale at delisting (vendor delisting return, else about -30% for performance delistings after Shumway 1997, 0 for mergers), and benchmarks that follow the same masks. With that, `sp500pit` can reconstitute on every change date instead of freezing the start-date list, and members with partial history can stay in. Prices for removed names still need a source with delisted tickers (Tiingo with a key is in the chain; EODHD, Sharadar or Norgate are the paid options).
2. **Options are modelled, not observed.** Black-Scholes European prices; vol is 0.9 x VIX for SPY and 1.1 x 20-day realised vol for every other symbol (a fixed premium to realised that real markets do not guarantee); a fixed skew (scaled down below 20% ATM vol, see finding 11; arbitrage-free for verticals, not for butterflies in 3-sigma gaps); no early exercise; constant 1.5% dividend yield; no earnings or event IV; assumed half-spreads. Cash-settled short options. Put-writing results depend directly on the volatility-risk-premium assumption.
3. **Single path.** 2005-2026 contains two large bull markets, a financial crisis, a COVID crash and a 2022 bear. 22 annual folds is one realisation, and consecutive folds share the same macro regime.
4. **No transition costs between folds.** The chosen config's state at a fold boundary is the one it would have had running continuously; re-positioning when the optimiser switches configs is not charged.
5. **Multiple comparisons.** About 121,000 backtests over 1,286 jobs. The best-pair tables and the robust list are maxima; only the breadth table (medians and counts over all symbols) is reasonably safe from selection.
6. **Single-symbol, fully invested sizing.** Strategies hold 100% of equity in one symbol (as the engine defines them). Real use would be 5% positions under `bm-risk`, which changes the dollar drawdown but not the relative results.
7. **Adjusted prices.** Dividend-adjusted history lowers old prices, so early strikes and the $15 price floor are on adjusted levels.
8. **Costs are assumptions.** Tier slippage and option spreads are round numbers; the 10 bp tier probably flatters COIN/MARA/RIOT in 2021 and 2022.
9. **Yahoo.** Keyless and unofficial; a symbol that fails would be listed in `data_gaps.csv` (none did this run). Volumes for ADRs and ETFs are as reported.
10. **Short histories.** Folds for COIN, RIVN, SOFI, AFRM, UPST, PLTR, BNTX, MRNA are 3 to 5; `Folds` is in every table.

**Not tested:** real option chains or IV history; intraday behaviour; multi-leg adjustment rules; delisted symbols; shorting (the engine is long-only); leveraged ETFs beyond the six-month round-four search; assignment risk and dividends on short calls; portfolio-level combinations of strategies; transaction taxes.

## Files

| File | Content |
|---|---|
| `docs/lab/<universe>.csv` | One row per strategy x symbol (x scorer): OOS, B&H and default-parameter statistics, configs tried, folds, modal config |
| `docs/lab/<universe>_folds.csv` | Every fold of the Sharpe-selected run: chosen config, in-sample score, OOS and B&H returns |
| `docs/lab/tables_<universe>.md`, `summary.md` | The generated tables used above (Sharpe- and Calmar-selected) |
| `docs/lab/index_check.md` | Synthetic put-write vs the real Cboe PUT index |
| `docs/lab/data_summary.csv`, `data_gaps.csv`, `highvol_selection.csv`, `skipped.csv` | Data coverage, failures, high-volume ranking, skipped jobs |
| `docs/lab/target-5pct.md`, `target_configs.csv`, `target_wf.csv` | Round four: the 5%-a-day scoreboard, every config by period, walk-forward picks |
| `docs/lab/blend-proof/` | Blend-mode proof of profit: `fold-blend` output, and `daily/` from `bm-lab blend` |
| `docs/lab/zoo/` | Strategy zoo: `zoo.md`, `leaderboard.csv` (every strategy x symbol row), `blends.csv`, `equity.csv`/`.svg`, `blends/<id>.json` and `history/<id>-folds.json` / `-daily.json` for the app's lab import |
| `docs/lab/generated/walkforward.{csv,md}`, `walkforward_fresh.{csv,md}` | Walk-forward selection of the generated rules (rounds 17-25) and its fresh-path confirmation (round 25), SYNTHETIC |
| `crates/bm-lab/` | The library (grid, walk-forward, stats, reports); `crates/bm-app/src/bin/bm-lab.rs` is the thin binary |

CSV columns: `oos_*` the walk-forward result, `bh_*` the benchmark over the same windows, `default_*` the catalog defaults over the same windows; stats are `total, cagr, vol, sharpe, sortino, maxdd, calmar`.

## Research agent rounds

The in-app research crew ran four rounds on 2026-12-09 (options income, defined-risk spreads,
leveraged ETFs with filters, rotation). Results and caveats: [lab/research-rounds.md](lab/research-rounds.md).
Best: the IWM wheel (Sharpe 1.25 vs 0.28 buy-and-hold, stable in and out of sample); the lab's
SPY iron condor pick did not replicate as a fixed config.

## Wheel across 30 ETFs

The research crew's IWM wheel (Sharpe 1.25, 2020-2026) was re-run walk-forward on 30 ETFs over
their full histories with `--universe custom`. Over 2005-2026, IWM's wheel scores 0.60 against
0.39 for holding, with a 37% drawdown. Across all 30, wheel and cash-secured puts beat holding
on Sharpe in 21 and 23 funds (median 0.51 and 0.52 vs 0.42); covered calls lose. Untuned
15-delta defaults beat tuning. TLT and GLD put results are model artifacts (equity skew).
Details: [lab/wheel-etfs.md](lab/wheel-etfs.md).

## Spreads across 30 ETFs

Six defined-risk spreads (bull put spread, iron condor, filtered iron condor, jade lizard, collar,
calendar) were run walk-forward on the same 30 ETFs. None beats buy-and-hold on Sharpe in more
than 3 of 30; the median out-of-sample Sharpe ranges from 0.06 (collar) to -1.06 (filtered
condor). A bull put spread at 2%, 10% and 20% risk per trade loses more as size grows, so the
problem is the wing's cost, not small size. Cash-secured puts keep their edge only because nothing
is bought below them. Write-up: [lab/spreads-etfs.md](lab/spreads-etfs.md). The Research tab now
shows these conclusions, with each strategy's sources, on its about page.

## Blend mode: proof of profit

Can blending the accumulated strategies make money? Two commands write the evidence to
`docs/lab/blend-proof/` (`proof.md`, `equity.csv`, `equity.svg`, `picks.csv`). Backtests and
paper results do not guarantee live returns.

**From the folds already on disk (no download):**

```powershell
cargo run --release -p bm-app --bin bm-lab -- fold-blend
```

Reads every `docs/lab/*_folds.csv` (real Yahoo data, one out-of-sample year per row), and each
January picks strategy x symbol rows using only folds that ended before that year began, equal
weight, no put strategies, 10 bps per unit of weight moved. Four fixed recipes: aggressive (top
5 by trailing 5-year CAGR), balanced (top 10 by trailing Sharpe), aggressive without option
strategies, and every eligible row (the baseline). Over 2008-01-04 to 2026-12-08 the aggressive
blend compounded 13.0% a year vs SPY's 11.0% at a lower annual Sharpe (0.52 vs 0.73); the
balanced blend had the better Sharpe (1.00 vs 0.73, year-end drawdown 7% vs 33%) and the lower
return (8.8%). Survivorship bias flatters the aggressive recipes most; read
[lab/blend-proof/proof.md](lab/blend-proof/proof.md) for the caveats before the numbers.

**From daily bars (needs Yahoo or a filled cache):**

```powershell
cargo run --release -p bm-app --bin bm-lab -- blend --from 2012-01-01
```

Runs the blend search (`bm_blend::search::run`, aggressive pool, no puts, ranked on the first 70%
of the window), backtests the top 3 candidates as allocating blends and writes
`docs/lab/blend-proof/daily/`: equity vs buy-and-hold of the regime symbol, in-sample and
out-of-sample metrics, each strategy's standalone numbers and its contribution. It then replays
blend #1 through the paper broker: each close, the stock strategies' holdings times their share
of the blend become target weights, and the differences go through `PaperBroker::submit` and the
risk engine (default `--limits ceiling`, the loosest limits a user may set; `--limits default`
for the stock limits; `--no-replay` to skip) against quotes from that day's adjusted close, in a
throwaway SQLite file. Option strategies are not replayed (no historical option quotes), so
their share stays in cash. Other flags: `--to`, `--top`, `--score aggressive|sharpe|cagr`,
`--max-sleeves`, `--is-frac`, `--regime`, `--out`.

## Strategy zoo: every strategy x symbol, blended walk-forward

`bm-lab zoo` treats every strategy x symbol row the lab has ever tested as one strategy: 1,564
rows (51 strategies on 92 symbols and baskets, 22,234 out-of-sample folds) from
`docs/lab/*_folds.csv` and `docs/lab/*/*_folds.csv`. No download.

```powershell
cargo run --release -p bm-app --bin bm-lab -- zoo
```

It writes `docs/lab/zoo/`: a leaderboard of all rows by their own out-of-sample folds (put
strategies marked), and seven blend constructions plus an every-row baseline, chosen before the
first run and all reported: top 10 by trailing Sharpe; top 10 by trailing CAGR; a
correlation-aware greedy pick (skip a candidate whose trailing yearly-return correlation with a
pick is above 0.5); inverse-volatility weights; risk-parity/min-correlation weights; a tilt to
last year's winners; and a concentrated top 4 by CAGR that may hold high-beta names. Each year's
weights read only folds that ended before the year began; 10 bps per unit of weight moved; no
puts (`--allow-puts` to include them). Rows whose folds start mid-year (late listings) cannot be
blended on calendar years without interpolation, so the headline uses the 311 calendar-aligned,
runnable, put-free rows and a sensitivity table reruns every method on all rows with folds
interpolated onto calendar years (smoothed, not exported). Over 2008-01-04 to 2026-12-08 the
constructions span 8.2% to 20.6% CAGR and annual Sharpe 0.52 to 0.99 (SPY 11.0%, 0.73); the
highest-return one takes over half its profit from synthetic-priced option rows. Read
[lab/zoo/zoo.md](lab/zoo/zoo.md) for every number and the caveats.

Each construction's last-year picks are exported as an always-on allocating `bm_blend::Blend`
on SPY (`docs/lab/zoo/blends/<id>.json`, at most 12 sleeves, catalog default parameters,
validated) with its yearly history as a `BlendRun` (`docs/lab/zoo/history/<id>-folds.json`,
source `lab_folds`). The fold-blend proof recipes are exported the same way (`proof-*`). The
app's lab import reads those two folders.

**From daily bars (needs Yahoo or a filled cache):**

```powershell
cargo run --release -p bm-app --bin bm-lab -- zoo --daily --from 2012-01-01
```

Crosses each catalog strategy's parameter grid (the defaults plus two evenly spaced grid points
per strategy x symbol, `--per-cell`) with the lab's groups (index, tech, high-risk and biotech
symbols; baskets of those and the large caps; the multi-asset strategies on their ETFs): 2,126
configs with no puts. Each runs once; configs are ranked on the first 70% of the window
(`--is-frac`) and the rest is reported out of sample, with the rank correlation between the two.
The best 24 distinct strategy x symbol configs (`--candidates`, at most three per symbol set) go
to `bm_blend::search::run` (up to 3 strategies, SMA 0/200, VIX 0/30), and the top 3 blends
(`--export`) are written as `blends/zoo-daily-<n>.json` and `history/zoo-daily-<n>-daily.json`
(source `lab_daily`, in-sample and out-of-sample metrics, split date), with the report in
`docs/lab/zoo/daily/`. Other flags: `--to`, `--score`, `--max-sleeves`, `--strategies`,
`--symbols`, `--threads`, `--allow-puts`. Only tested on synthetic bars here.

## Holdout robustness (`bm-lab study`)

`bm-lab study` (report and CSVs in `docs/lab/study/`) picks methods on 2008-2020 and scores
them on 2021-2026. Its robustness section asks whether the return choice (top 5 by trailing
CAGR, lookback 3: 26.5% a year vs SPY 13.5%, Sharpe 0.74 vs 0.82) survives. Mostly it does
not:

- **Leave-out.** Rerun without MU: 18.0%; without MU and NVDA: 12.4% (below SPY); without
  the top three names: 3.2%; without every semiconductor row: 16.0%. Its Sharpe stays below
  SPY's in every cut. With one held name out it still beat SPY's return 7 of 8 times.
- **Costs** do not decide it: 26.6% at 0 bps, 26.0% at 50 bps per unit traded (about one
  unit a year). At 50 bps the 2020 CAGR rule would have chosen the high-beta top-4 method
  instead (20.7%).
- **Family-balanced** (equal money per no-put family, top rows by trailing CAGR inside each,
  now a holdout method): the 2020 rules picked top 2 per family, lookback 3: 18.4%, Sharpe
  0.87, ahead of SPY on both with a 14.8% drawdown, but 5.8% without semiconductors. Rows in a
  family get equal money (no momentum tilt, as in the app's templates; the stress report's
  stand-in sets tilt 2, see below).
- **Luck baseline.** Random 5- and 10-row sets from the same pool made a median 9.3% and 9.9%
  a year (20% and 16% beat SPY's return). The return choice is at the 99th percentile on
  return and the 58th on Sharpe: the rule concentrated money in the few survivors that rose
  most, which is the survivor bias, not a robust edge.
- **Concentration caps** (`caps.rs`; at most 1 or 2 rows per symbol, 25% of the money per
  symbol, 40% per sector from a small explicit sector map; every ranked method at every grid
  setting; `caps_*.csv`): caps changed the holdout return by -0.8% a year on average (from
  -15.3% to +16.1% for single configs, as the next row in line is close to a coin toss). They
  softened the MU/NVDA dependence (without both, 6 of 10 configs beat SPY under either cap set
  vs 3 of 10 uncapped) but not the semiconductor one (without semis: 5 and 7 of 10 vs 6
  uncapped), and beat SPY's Sharpe less often (3 and 2 of 10 vs 4). The return choice capped:
  26.6%, 14.1% without MU and NVDA (Sharpe 0.35), 20.1% without semis. The capped
  family-balanced 2020 choice: 14.2% (uncapped 18.4%), 4.9% without semis (uncapped 5.8%).
  The 2020 rules prefer capped variants (best CAGR: stock-only aggressive, capped, 25.2%,
  Sharpe 0.58). Semis held 40-80% of the return choice's money each year after 2020 and
  56-68% of the published family-balanced method's; the eligible pool itself is about 24%
  semis.

Treat trailing-CAGR ranking as a bet on a few of today's winners staying in the pool. Caps
cost return without fixing the dependence on semiconductors.

## Synthetic crash stress test (`bm-lab stress`)

**Synthetic prices, not market data.** `bm-lab stress` (`crates/bm-lab/src/stress.rs`; report
and CSV in `docs/lab/stress/`) runs all 71 no-put catalog strategies at default parameters
through six generated scenarios, 10 seeds each: steady bull, a 2008-like slow crash (credit
spread 3% to 17%, falling yields), a 2020-like V crash (-34% in 23 bars), a 2022-like stock and
bond selloff (10-year yield 1.5% to 4.2%), sideways chop and a tech-only crash (semiconductors
-60%, value -5%). The generator is a seeded five-factor model (market, tech, rates,
commodities, credit) with leveraged funds rebuilt from their index's daily return less fees and
financing. It tests reactions to crash shapes, not returns; it has no gaps or fat tails, and its
^VIX3M is a fixed function of ^VIX, which flatters VIX rules. Median results:

- **Held 3x funds are the blow-ups.** UPRO and TQQQ lose 98% in the 2008 shape and 80-85% in
  the 2020 and 2022 shapes; SOXL loses 99% in the tech crash; TMF loses 82% in the 2022 shape.
  Rules that stay in 3x funds through a crash do the same: `daily_momentum`, `daily_reversal`,
  `iv_rank_covered_call` (calls do not protect), `breakout_runner`, `gap_go` and
  `momentum_calls` blew up (75%+ drawdown) in most seeds of most crashes. `lev_rotation` (-7% to
  -43% over the crash windows) and `lev_dual_momentum` (+3% in the 2008 shape, -76% in the V
  crash) cut exposure, but whipsaw to 75%+ drawdowns in chop (9 and 10 of 10 seeds).
- **Leveraged rules that survived**: `vol_regime_leverage` (-7% to -17% over the crash windows,
  +18% in the bull vs SPY +44%), `lev_dip_buyer` (in the market 15% of the time) and
  `lev_tsmom_vol` (always cut, still -19% to -29%).
- **Protected in all four crash shapes** (loss under half of the crash asset's): the trend and
  risk-managed core (`donchian`, `tsmom`, `trend_ensemble`, `chandelier_breakout`,
  `atr_trail_reentry`, `drawdown_floor_trend`, `multi_tsmom_vol`, `vol_scaled_momentum`,
  `managed_futures_trend`, `value_dividend_trend`, `momentum_overwrite`), the diversifiers
  `bond_trend_rotation` (+41% in 2008, -6% in 2022) and `gold_commodity_trend`, and mean-reversion
  rules that are simply in cash two-thirds of the time or more. The price: the trend core made
  +10% to +32% in the steady bull and the diversifiers +1% to +3%, vs SPY +44%.
- **Shape matters.** Monthly rules are too slow for the V crash: `dual_momentum` -36%,
  `diversified_dual_momentum` -37%, `intl_em_momentum` -38%, `golden_cross` -36% (vs SPY -41%),
  against -3% to -16% in the 2008 shape. In the 2022 shape bonds are no haven:
  `credit_curve_switch` -21% and `sixty_forty` -33%.
- **Did not protect**: covered-call and call-overlay rules keep the shares (`covered_call` -41%,
  `adaptive_overwrite` -54%, `call_spread_overlay` -67%, `itm_call_replacement` -63% in the 2008
  shape), and the stock momentum baskets (`high52_momentum` -80%, `xs_momentum` -47%).
- Equal weight of every no-put rule lost 35%, 27%, 23% and 22% over the four crash windows
  (SPY -65%, -41%, -36%; QQQ -44% in the tech crash).
- **Crash guard** (round 9; the nine rules above with `guard` 1 and 2, same worlds; section at
  the top of `stress.md`, `stress_guard.csv`): blow-ups fell from 245 of 540 runs to 27 and 18,
  and the median crash-window loss from -39%..-85% to +1%..-13%. The price is the bull: six of
  nine gave up over 5 points (`daily_momentum` +69% to +1%), `iv_rank_covered_call` (chop -9% to
  -47%) and `lev_dual_momentum` pay only if a crash comes about every other run, and
  `lev_rotation` still blew up in 7 of 10 chop seeds. The synthetic VIX and the lack of gaps
  flatter the guard, so read this as an upper bound.
- **Guard 3 and 4** (round 11; scaled exposure, and guard 1's exits with a fast re-entry above
  the 20-bar SMA): cheaper in the bull (`daily_momentum` +34% and +25% vs +1% and +6% at guard
  1 and 2) but weaker in the crash: 46 and 45 blow-ups of 540 (vs 27 and 18), median
  crash-window loss -9%..-38% and -2%..-24%. Judged by one fixed rule (one crash run in four,
  the other three at the costlier calm outcome; pays if the crash gain beats 3x the calm
  cost): guard 3 for `daily_momentum` and `daily_reversal`, guard 2 for `breakout_runner` and
  `gap_go`, guard 4 for `high52_momentum` and `lev_rotation`, guard 1 for `momentum_calls`
  (several of these are ties within 0.02 log points a run), none for `iv_rank_covered_call`
  and `lev_dual_momentum` (they need a crash every 2.6 and 3.3 runs).
- **Tilt inside a family**: the stress report's two family-balanced sets use the weighting's
  default tilt of 2 inside each family; the app's templates and the study's holdout split each
  family evenly (tilt 0). Rerun at tilt 0 on the same worlds they moved by at most 4.7 points
  (median return or drawdown); the published rows are unchanged.
- **Out-of-sample check** (round 12; `bm-lab stress --unseen`, `docs/lab/stress/unseen.md` and
  `unseen.csv`, still synthetic): the same rows on fresh seeds 1001-1020 of the six shapes and
  on six perturbed shapes fixed before the run (a 2008 fall in half the bars, a slower and
  deeper V of -45% in 60 bars, a front-loaded 2022 rates shock to a 5% 10-year, chop at 30% vol,
  a tech crash that spreads to the market, a bull with a correction); SPY's median drawdown is
  deeper in five of the six. S99-S105 held: 0 blow-ups in 420 in-sample runs, 0 in 840 on fresh
  seeds, 2 in 840 unseen (`itm_leaps_trend` in the volatile chop, worst -77%), and the median of
  their 42 rule-by-shape changes in median drawdown was 0 points (largest +8); `lev_trend_atr`
  still fails to protect in the rates shock. Robust on every count (no blow-up anywhere,
  protected in all eight crash shapes, no unseen shape more than 10 points deeper): 26 of 78
  strategies, led by the trend core (`donchian`, `trend_ensemble`, `chandelier_breakout`,
  `multi_tsmom_vol`, deepest unseen drawdown about -20%), `vol_regime_leverage`, the bond and
  gold diversifiers and four of S99-S105, but only 2 of 12 templates (`guarded core and
  satellite`, deepest -37%, and `call overwriter`). What fell apart: 38 rows had a median
  drawdown over 10 points deeper in some unseen shape (`gap_go` +36 and monthly `golden_cross`
  and `dual_momentum` +16 to +24 in the faster chop, `lev_dual_momentum` +28 in the bumpy bull,
  covered-call, low-vol and seasonal rules +17 to +19 when the tech crash spread), the three
  aggressive templates that blew up in-sample did so again on fresh seeds, and the deepest
  drawdown grew for 8 of 12 templates, by 11 to 19 points for five (`risk-balanced-momentum`
  -54% to -73%; twice the seeds, so partly more draws). These are new paths from the same model
  (normal days, no gaps, a modelled VIX), so they rule out tuning to seeds and shapes, not to
  the model.

## Round 17: low-turnover templates

**SYNTHETIC.** Every number below comes from the generated paths of `bm-lab generate --costs`
(`docs/lab/generated/costs.md`, section "Turnover by source") and the generated crash worlds of
`bm-lab stress` (`docs/lab/stress/stress.md`). None of it is market data.

**Where turnover comes from.** The rows are yearly turnover on the 120 screening paths at +0 bps.
"own" is each sleeve's own trading, weighted by the capital it holds. The other columns are moves
by the allocator: trend switches (SPY vs its SMA), VIX switches, other signal switches (credit
spreads, the three-state regime), cadence rebalances, and guard trips or releases.

| template | total | own | trend | VIX | signals | rebalance | guard |
|---|---:|---:|---:|---:|---:|---:|---:|
| `levered-trend-rider` | 8323% | 6435% | 1454% | 434% | 0 | 0 | 0 |
| `family-balanced-aggressive` | 3240% | 1295% | 1919% | 0 | 0 | 25% | 0 |
| `core-and-satellite-60-40` | 4464% | 3664% | 758% | 0 | 0 | 43% | 0 |
| `credit-confirmed-trend` | 4233% | 1311% | 969% | 0 | 1944% | 0 | 10% |
| `aggressive-with-diversified-risk-off` | 8410% | 6432% | 1459% | 442% | 0 | 77% | 0 |
| `three-state-market-regime` | 8601% | 3018% | 0 | 0 | 5583% | 0 | 0 |
| `generated-survivors-core-and-satellite-60-40` | 1749% | 963% | 768% | 0 | 0 | 19% | 0 |
| `guarded-core-and-satellite-60-40` | 3583% | 2776% | 765% | 0 | 0 | 41% | 0 |
| `crash-aware-core-and-satellite-60-40` | 1871% | 1077% | 766% | 0 | 0 | 27% | 0 |
| `call-overwriter` | 1108% | 148% | 960% | 0 | 0 | 0 | 0 |
| `crash-aware-leverage` | 2815% | 818% | 1459% | 442% | 0 | 95% | 0 |
| `momentum-basket` | 3082% | 1193% | 1454% | 434% | 0 | 0 | 0 |
| `guarded-aggressive` | 6550% | 4572% | 1459% | 442% | 0 | 77% | 0 |
| `capped-family-balanced` | 2864% | 926% | 1919% | 0 | 0 | 19% | 0 |
| `crash-aware-capped` | 2894% | 900% | 1459% | 442% | 0 | 93% | 0 |
| `risk-balanced-momentum` | 3219% | 1237% | 1913% | 0 | 0 | 55% | 14% |

In 9 of the 16 templates, regime switches are the larger share. Trend switches run about 750%
to 1,900% a year, VIX switches about 440%, and credit and three-state signals 1,900% to 5,600%.
Sleeve trading dominates the leveraged templates and the 60/40 cores: in a separate one-seed
scratch run, `daily_momentum` alone turned over about 30,000% a year at its template settings. Rebalances are small (95% or less)
and guard trips are negligible. No hysteresis band around the SMA was added; confirmation
attacks the same whipsaw.

**Engine options** (`crates/bm-blend`; all default to off, and the 16 templates and every
earlier result reproduce exactly):
- `confirm_days` on an ALLOCATE node: the node is left only after the tree has picked a
  different split at that many closes in a row. It is causal (tested for no lookahead).
- `band` on a weighting: a cadence rebalance trades only when a share is more than this far
  off its target. A regime switch always trades.
- On `RegimeSpec`: `confirm_days` applies to every node, `reentry_days` to every node but the
  risk-on one (exits stay at the first close; only the way back in waits), and
  `rebalance_band`.
- The Blend tab edits `confirm_days` and `band`.
- On the exploration paths, symmetric confirmation cost Sharpe at +0 bps because exits came
  late; re-entry confirmation did not.

**Three new templates** (appended to `allocator_specs`; no puts):
- **Slow levered trend rider**: re-entry after 5 closes; slower sleeves (`levered_trend`
  SMA 50 / lookback 21, `daily_momentum` lookback 20 / hold 20, `trend_ensemble` on TQQQ
  63/126).
- **Slow family-balanced aggressive**: re-entry after 10 closes; 5-point band; slower
  `levered_trend` and default `vrp_timing`.
- **Slow generated survivors core and satellite**: re-entry after 5 closes; 5-point band.

| template | turnover | Sharpe +0 / +10 / +25 bps | break-even vs SPY (chained) | 2008 window | V crash window / max DD | chop max DD (worst) | blow-ups |
|---|---:|---|---:|---:|---:|---:|---:|
| `levered-trend-rider` | 8323% | 0.36 / 0.14 / -0.18 | 4 bps | -24% | -39% / -47% | -65% (-77%) | 2 of 60 |
| slow levered trend rider | 2027% | 0.34 / 0.29 / 0.20 | 17 bps | -23% | -41% / -52% | -65% (-67%) | 0 |
| `family-balanced-aggressive` | 3240% | 0.35 / 0.18 / -0.08 | 0 bps | -9% | -33% / -36% | -33% (-41%) | 0 |
| slow family-balanced | 1666% | 0.33 / 0.25 / 0.12 | below | -5% | -36% / -40% | -31% (-37%) | 0 |
| `generated-survivors-core-and-satellite-60-40` | 1749% | 0.24 / 0.04 / -0.26 | 3 bps | +4% | -13% / -16% | -17% (-22%) | 0 |
| slow generated core and satellite | 1301% | 0.23 / 0.07 / -0.15 | 3 bps | +5% | -14% / -16% | -17% (-22%) | 0 |

How to read the table:
- Turnover and the Sharpe columns are from the screening paths; SPY scores 0.41 there. On those
  paths all six rows are below SPY at every cost level.
- On the chained 20-year paths (SPY 0.02), the slow templates score at +0 / +10 / +25 bps:
  - slow levered trend rider: 0.11 / 0.06 / -0.02 (original 0.11 / -0.12 / -0.47)
  - slow family-balanced: 0.01 / -0.06 / -0.18 (original 0.02 / -0.14 / -0.39)
  - slow generated core and satellite: 0.06 / -0.08 / -0.29 (original 0.07 / -0.13 / -0.45)
- Slow levered trend rider is the only one of the 19 templates above SPY at +10 bps on the
  chained paths. Before this round, none of the 16 was.
- Even after the cut, own trading remains 56% to 73% of the slow templates' turnover.
- In stress, the slow levered trend rider made +49% in the steady bull (SPY +44%) and had no
  blow-ups, where the original blew up in 2 of 10 chop seeds. Its V crash is worse (-41% vs
  -39% window, -52% vs -47% max drawdown), because waiting to re-enter after the crash costs
  some of the rebound.

**Caveats:**
- The settings (5 and 10 closes, the 5-point band, the slower sleeves) were picked on
  screening seeds 1-3 and chained seeds 9001-9004 and 9101-9108. Seeds 1-3 and 9001-9004 are
  among the evaluation paths, so both tables flatter the slow templates a little.
- The chained paths are drawn from the same model.
- The cost model charges each dollar moved; it has no market impact and no tax.

## Round 18: cost-aware walk-forward

**SYNTHETIC.** Every number below comes from `bm-lab generate --walk-forward`
(`docs/lab/generated/walkforward.md`, chart `docs/lab/report/walkforward.svg`): 50 chained
20-year paths (seeds 7001-7050), 4,170 generated rules, 900 held path-years. None of it is market
data.

**Question.** Round 17 found that picking rules from the past only (trailing 2 years) did no
better than holding every rule. Does it work if the picker accounts for trading costs and reads
more history?

**New scores** (all on the plain Sharpe, each with the same six picks as round 17: top 1, 5, 10,
20, best per entry family, decorrelated 8):
- `net-sharpe`: each day's return minus 10 bps per side times the rule's own turnover that day.
- `sharpe-5y`: trailing 5 years (2 to 4 in the first held years).
- `sharpe-exp`: every past year of the path.
- `sharpe-cap`: only rules under 300% turnover a year over the trailing 2 years are eligible.
- `net-sharpe-5y-cap`: all three together.

The constants were fixed from first principles before the run and not tuned: 10 bps per side is
the switching cost the study already charges and the middle of the `costs.md` grid; 5 years is
about one business cycle; 300% a year costs about 0.36% a year at 10 + 2 bps per side. Every
round-17 row reproduces exactly (1,122 rows, every number). A new "+10 bps" view also charges
every held rule 10 bps per side on its own trading, so busy picks pay for their trades. Option
legs are not counted as turnover; the engine already charges them per contract plus half the
spread.

Family medians over the six picks (range in brackets). Skill is the share of held path-years
that beat the all-rules average at the same cost:

| family | Sharpe | Sharpe +10 bps | skill +10 bps | excess / yr +10 bps | rule turnover / yr |
|---|---:|---:|---:|---:|---:|
| `wf-sharpe` (round 17) | 0.05 (-0.01 to 0.08) | -0.07 | 53.8% | -0.1 pt | 526% |
| `wf-sharpe-dd` (round 17) | 0.06 (0.01 to 0.08) | -0.05 | 54.7% | -0.1 pt | 499% |
| `wf-net-sharpe` | 0.05 (0.01 to 0.09) | -0.03 | 55.4% | +0.1 pt | 448% |
| `wf-sharpe-5y` | 0.16 (0.07 to 0.20) | 0.07 | 57.2% | +0.5 pt | 479% |
| `wf-sharpe-exp` | 0.20 (0.15 to 0.23) | 0.10 | 59.6% | +0.7 pt | 457% |
| `wf-sharpe-cap` | 0.08 (0.01 to 0.11) | 0.02 | 58.3% | +0.3 pt | 308% |
| `wf-net-sharpe-5y-cap` | 0.14 (0.12 to 0.20) | 0.10 (0.07 to 0.15) | 60.9% | +0.8 pt | 231% |
| `all-rules` | 0.05 | -0.02 | - | - | 448% |
| `consensus_trend` | 0.17 | 0.14 | 58.7% | +1.4 pt | 272% |
| `static-top-10` (hindsight) | 0.31 | 0.25 | 72.8% | +2.1 pt | 446% |
| `static-50` (hindsight) | 0.28 | 0.21 | 70.6% | +1.8 pt | 497% |

CAGR barely moves. The median is +2.5% for all rules, +2.9% to +3.4% for the 5-year,
expanding and combined top-10/20 picks, and +4.6% for `static-top-10`. For the picks of 5 or
more rules in those three families, worst drawdowns are -20% to -31%, against -24% for all
rules. Their top-1 picks reach -36% to -46%.

**Conclusion.**
- **More history helps most.** With 5 years or every past year, picking beats holding every
  rule in Sharpe (0.16 to 0.20 vs 0.05) and in 57% to 63% of path-years, at about +0.5 to
  +0.8 pt a year.
- **Cost-awareness alone adds little.** The net score cuts the picks' turnover from about
  520% to 450% a year but leaves Sharpe at 0.05. The cap alone gives a little more.
- **The combination is the most robust after costs.** It holds the least turnover (230% a
  year). At +10 bps per side, its median Sharpe is 0.10 against -0.02 for all rules, and its
  skill is 61%.
- **The edge is small and still short of hindsight.**
  - Every walk-forward family stays well below the hindsight survivors (Sharpe 0.31, +2.1 pt
    a year).
  - None beats `consensus_trend`, a fixed panel vote with no picking (0.17, and 0.14 at
    +10 bps).
  - Skill of 60% sits outside the 50% +/- 3.3 point coin-flip band. Years on one path are not
    independent, so the true band is wider.
  - 42 walk-forward methods were tried, so the best row is flattered.
  - These are the same 50 paths round 17 already reported on.
- **Answer:** walk-forward picking can be made to beat holding everything, mainly by reading
  more history. It does not beat a simple consensus rule or the hindsight survivors, and the
  margin over all rules (under 1 pt of return a year) is too small to trust before it is seen
  on fresh seeds and real bars.

## Round 19: holdout

**SYNTHETIC.** Every number below comes from `bm-lab generate --holdout`
(`docs/lab/generated/holdout.md`, `holdout.csv`, chart `docs/lab/report/gen_holdout.svg`):
generated prices, not market data.

**Question.** The screen keeps improving round over round (best rule Sharpe 0.76, best blend
0.81), while the chained long-run numbers stay near 0.3 and 0 of 5,243 rules pass the
deflated Sharpe test. Are the 50 survivors and their blends genuinely good, or the lucky best
of 5,243 tries?

**The holdout.** Seven new market shapes, fixed from first principles before the first run and
without looking at any survivor's result on them: a sideways decade with sharp rallies, a
1970s-style stagflation grind, a melt-up then a 1929/2000-style collapse, a whipsaw high-vol
bull, a slow-bleed bear, a Japan-style long decline, and a trend that flips every year. Each
runs on 12 seeds from 13001 (84 paths, 5.9 to 11.3 years each, median 8.7). Each seed jitters
its shape (phase lengths and moves x0.8 to x1.2). No earlier step used these shapes or seeds.
**Nothing may select on them**: no rule, blend, template or setting may be picked, tuned or
dropped by its numbers here, or the test stops being a holdout.

**The control.** 50 rules drawn at random from all 5,243 (fixed seed; 2 happen to be
survivors), and every rule. The survivors, the random 50 and all rules also run as equal-weight
portfolios (traded back every 21 bars). Sharpe is over the cash yield, median over paths.

| row | Sharpe median (p10 to p90) | CAGR median | CAGR p10 | worst DD | blow-ups |
|---|---:|---:|---:|---:|---:|
| `gen-top-5` (blend) | 0.09 (-0.40 to 0.84) | +3% | -3% | 41% | 0/84 |
| `gen-family` (blend) | 0.08 (-0.43 to 0.82) | +4% | -3% | 47% | 0/84 |
| `gen-top-10` (blend) | 0.07 (-0.38 to 0.80) | +3% | -2% | 36% | 0/84 |
| survivors, equal weight | 0.07 (-0.44 to 0.79) | +4% | -2% | 29% | 0/84 |
| median survivor | 0.06 (-0.42 to 0.69) | +3% | -2% | 78% | 1 of 50 rules |
| `gen-top-20` (blend) | 0.06 (-0.39 to 0.81) | +4% | -2% | 32% | 0/84 |
| `slow-levered-trend-rider` (best template) | 0.00 (-0.64 to 0.61) | -3% | -17% | 95% | 27/84 |
| `gen-decorrelated` (blend) | -0.01 (-0.49 to 0.72) | +3% | -2% | 37% | 0/84 |
| `consensus_lev_braked` (best consensus) | -0.03 (-0.59 to 0.45) | +1% | -8% | 83% | 1/84 |
| median random rule | -0.03 (-0.55 to 0.48) | +2% | -2% | 89% | 5 of 50 rules |
| median rule (all 5,243) | -0.05 (-0.56 to 0.47) | +2% | -2% | 98% | 258 of 5,243 rules |
| `consensus_trend` | -0.08 (-0.63 to 0.48) | +3% | -2% | 34% | 0/84 |
| hold SPY | -0.10 (-0.48 to 0.41) | -3% | -10% | 85% | 20/84 |
| hold QQQ | -0.11 (-0.48 to 0.40) | -4% | -11% | 89% | 21/84 |
| random 50, equal weight | -0.16 (-0.86 to 0.47) | +2% | -2% | 27% | 0/84 |
| all rules, equal weight | -0.17 (-0.84 to 0.44) | +2% | -2% | 24% | 0/84 |
| `gen-core-satellite` (blend) | -0.20 (-0.73 to 0.22) | +1% | -2% | 32% | 0/84 |
| `gen-risk-off` (blend) | -0.23 (-0.80 to 0.38) | +1% | -3% | 38% | 0/84 |

The other 16 templates score -0.11 to -0.43, and the other consensus rules -0.03 to -0.17.
The diversified equal-weight portfolios earn +2% a year but sit mostly near cash. Bills reach
9.5% in the stagflation shape, so their Sharpe over cash is below that of a single median rule.

**Survivors vs random:**

| test | result |
|---|---|
| paired path bootstrap: survivors' mean Sharpe minus the random 50's, per path | **+0.18** (95% +0.16 to +0.20), p < 0.001 |
| the same for the equal-weight portfolios | +0.30 (95% +0.28 to +0.33), p < 0.001 |
| survivors' mean holdout Sharpe vs 10,000 random 50-rule subsets | 0.07 vs -0.13 to -0.04 (95% of subsets), p < 0.001 |
| the drawn random 50 in the same test (sanity check) | -0.08, p 0.48 |
| per shape (survivors minus random) | +0.06 (Japan) to +0.33 (whipsaw bull); positive in all 7 |
| Spearman screen vs holdout Sharpe | 0.58 all rules; 0.52 survivors + random; **-0.05 within the survivors** |
| median holdout Sharpe of the top 50 / 100 / 500 / 1,000 by screen | 0.07 / 0.06 / 0.06 / 0.04; bottom half -0.12 |
| survivors' percentile among all rules | 99 on the screen, 83 on the holdout; 19 of 50 stay in the top 10% |

**Conclusion (SYNTHETIC).**
- **The survivors are not just lucky picks.** On paths nothing was chosen on, they beat 50
  random rules by +0.18 Sharpe per path, far outside the bootstrap noise and in every one of
  the seven shapes. No random 50-rule subset in 10,000 came close. The screen carries real
  information: it ranks all rules with a Spearman of 0.58 against the holdout.
- **The edge is in the kind of rule, not in the pick.** Within the survivors the screen order
  says nothing (Spearman -0.05). The top 50, top 100 and top 500 by screen score about the same
  on the holdout. The screen's headline numbers are luck-inflated: best rule 0.76 and best
  blend 0.81 on the screen, against a median survivor of 0.06 and a best blend of 0.09 here.
  Picking harder from the top of the screen, or ranking blends by their screen Sharpe, does
  not pay. Of the 0.18 margin, most is the gap between the top of the screen and the median
  rule, not between survivors and the next 450 rules.
- **Absolute numbers are modest.** Equal-weight survivors make +4% a year (p10 -2%) with a
  worst drawdown of 29%, against SPY's -3% (p10 -10%), 85% and 20 blow-ups. Most of the win is
  losing less in the six flat or falling shapes, but they also beat SPY in the whipsaw bull
  (Sharpe 0.82 vs 0.46). All 50 survivors beat SPY's holdout Sharpe; 31 of the random 50 do
  too, because SPY has a bad time here.
- **Blends.** The plain top-k and family blends are the best rows (0.06 to 0.09). Their
  differences are small next to each row's p10-p90 spread, so their order should not be
  trusted. The core-satellite and risk-off survivor blends do worse than the median rule, and the
  levered templates blow up on a third of the paths (27 of 84).
- **Caveats.** The holdout uses the same five-factor generator as the screen, so it tests new
  shapes, not a new model. Each phase drifts at a constant rate, which favours trend rules
  everywhere. Six of the seven shapes are flat or falling, so SPY's median CAGR is -3%. Seven
  shapes is a small sample, and the bootstrap treats the 12 seeds of a shape as independent.
  None of this is market data.
- **Answer:** genuinely better than chance on new synthetic shapes, but only as a class.
  Expect the median survivor (about 0.06 here, about 0.3 on the chained paths), not the
  screen's 0.76. Use the survivors as a pool (equal weight or top-k) and stop ranking within
  it.

## Round 19: aggressive survivor blends

**SYNTHETIC.** Every number below comes from `bm-lab generate --blend`
(`docs/lab/generated/blends.md`: 120 screen paths, 12 scenarios x 10 seeds, scored on each path's
out-of-sample half) and `bm-lab generate --robust` (`docs/lab/generated/robust.md`, chart
`docs/lab/report/robust.svg`: 50 chained 20-year paths, seeds 5001-5050, scored over the whole 20
years). None of it is market data, and the survivors were picked on the screen paths.

**Question.** The survivor blends are smooth (screen OOS Sharpe about 0.8, worst drawdown 20% to
29%) but earn only +8% to +11% a year. Does leverage turn them into a high-return blend worth its
drawdown?

**Levered twins do not exist.** None of the top-10 survivors has a twin in the 5,243 rules with the
same entry, filter, sizing, exit and cadence on a 2x or 3x fund (the Latin squares rotate the
triples across vehicles). Their sizing is vol target or ATR risk on the traded fund, so a twin
would hold about the same index exposure anyway. Leverage has to come from the blend.

**New allocator option.** An ALLOCATE may carry `lever` (`bm_blend::Lever`, off by default; old
blends serialise and run exactly as before). It scales the node's split by a multiple: a constant,
or a volatility target on the unscaled split's trailing 63-day returns. The multiple is capped at
2x (`MAX_LEVER`), rounded down to 0.05, trued up weekly when gross exposure is 10 points off, and
read only from bars up to the close it trades at. An optional brake holds at most `brake_to` for a
cooldown after the blend falls `brake_dd` from its peak, then restarts the peak.

The paper broker refuses margin (`bm-risk`: cash after an order must stay at or above zero), so
`Blend::validate` refuses leverage above 1x and these blends run in the lab only. The lab models the
loan as borrowing at the cash yield plus 1% a year. That is about the cost of holding each member's
index exposure through QLD or SSO instead of shares, which needs no margin. That is why the
members are share-vehicle survivors only: each holds at most 100% of its capital in shares, so 2x
fits in a 2x fund. Real 2x funds reset daily; the lab trues the multiple up weekly.

**Rows** (members: the first 10 survivors traded as SPY or QQQ shares: gen_4957, gen_5115,
gen_5113, gen_5111, gen_5097, gen_4178, gen_3469, gen_4501, gen_4947, gen_4943; equal weight,
monthly). The settings were fixed before the run: 2x is the 2x funds' multiple; 25% and 20% are
the vol targets asked for; the 20% brake, 1x floor and 63-day cooldown are those of
`consensus_lev_braked`.
- `gen-shares`: the same members at 1x (the baseline, valid in the app).
- `gen-lev2`: a constant 2x.
- `gen-lev2-brake`: 2x, cut to 1x for 63 closes after a 20% drawdown.
- `gen-vol25-brake`: vol target 25% up to 2x, with the same brake.
- `gen-vol20`: vol target 20% up to 2x, no brake.

The 1x split runs at only about 8% to 10% volatility, so both vol targets sit at the 2x cap most of
the time. On 34 sample worlds the mean multiple was 1.92 for `gen-vol20` (at the cap 72% of days)
and 1.91 for `gen-vol25-brake`. The brakes tripped about 2.3 times per world.

| row | screen OOS Sharpe | screen OOS CAGR | screen worst DD | chained CAGR median / p10 | chained Sharpe | chained worst DD / median DD | 10%+ under water | blow-ups (screen, chained) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `hold-spy` | 0.41 | +4% | -68% | +1% / -4% | 0.03 | -93% / -68% | 80% | 0, 14/50 |
| `hold-qqq` | 0.43 | +6% | -70% | -0% / -4% | 0.04 | -94% / -70% | 85% | 0, 16/50 |
| `gen-top-10` (round 18) | 0.78 | +11% | -22% | +4.9% / +3.0% | 0.32 | -33% / -20% | 21% | 0, 0 |
| `gen-family` (round 18) | 0.81 | +11% | -29% | +5% / +3% | 0.30 | -43% / -25% | 32% | 0, 0 |
| `gen-shares` (1x) | 0.77 | +10% | -20% | +4.6% / +2.9% | 0.31 | -32% / -19% | 17% | 0, 0 |
| `gen-lev2` | 0.72 | +16% | -41% | +4.8% / +2.1% | 0.26 | -59% / -41% | 65% | 0, 0 |
| `gen-lev2-brake` | 0.68 | +16% | -42% | +5.2% / +2.2% | 0.26 | -63% / -40% | 65% | 0, 0 |
| `gen-vol25-brake` | 0.69 | +17% | -42% | +5.1% / +2.1% | 0.27 | -63% / -39% | 65% | 0, 0 |
| `gen-vol20` | 0.72 | +16% | -41% | +4.9% / +2.1% | 0.25 | -59% / -38% | 63% | 0, 0 |

"10%+ under water" is the median share of the 20 chained years spent 10% or more below the peak.
For every levered row, the longest such stretch on some path was 20.3 years: it never came back.
The seven round-18 rows reproduce exactly on both runs, every column. The exception is
`blends.csv`'s deflated Sharpe, which now deflates for 5,255 trials instead of 5,250 (it moves by
0.0003 at most).

**Verdict.**
- **On the screen paths, leverage buys return at a worse price.**
  - 2x lifts OOS CAGR from +10% to +16% or +17%.
  - It doubles the worst drawdown (-20% to about -41%) and the worst-scenario median drawdown
    (-13% to -29%, in sideways chop).
  - Sharpe falls from 0.77 to 0.68 to 0.72, because the 1% spread, the doubled trading costs and
    volatility drag take a share of each extra point.
- **On the fresh chained paths, the extra return disappears.**
  - Median CAGR is +4.8% to +5.2% against +4.6% at 1x, but the 10th percentile falls from +2.9%
    to +2.1%.
  - Sharpe falls from 0.31 to about 0.26, and the worst drawdown nearly doubles (-32% to -59% or
    -63%).
  - The levered blends spend about two thirds of the 20 years 10% or more under water.
  - At a Sharpe near 0.3, 2x at the cash yield plus 1% earns little more than its cost.
- **The brake does not help.**
  - It cuts to 1x after the loss has happened and re-levers a quarter later, often into the next
    leg down.
  - Its worst drawdowns are no shallower (screen -42% vs -41%; chained -63% vs -59%).
- **The vol target adds nothing over a constant 2x.** At these blends' volatility it sits at the
  cap, so `gen-vol20` is `gen-lev2` by another name.
- **Answer: not worth it.** These blends are aggressive in drawdown, not in risk-adjusted return.
  On the screen, about +6 points of CAGR cost about 20 points of extra worst drawdown. On paths the
  survivors were not chosen on, the extra return mostly vanishes while the drawdowns stay.
  - None blew up (75% drawdown), but none should be paper-traded as it stands, and the broker would
    refuse the margin anyway.
  - The 1x blends (`gen-top-10`, `gen-shares`) remain the better trade-off.
  - Higher returns would need a better underlying edge, not leverage on this one.
  - `--costs` reads the new rows through `chain_rows` but was not rerun this round. Its delayed
    replays (`alloc::replay`) do not charge the borrow spread.

## Round 20: balanced holdout and pool size

**SYNTHETIC.** Every number below comes from `bm-lab generate --holdout`
(`docs/lab/generated/holdout.md`, `holdout.csv`, charts `docs/lab/report/gen_holdout.svg` and
`gen_holdout_pools.svg`): generated prices, not market data. Nothing may select on these paths.

**Questions.** Round 19's holdout leaned bearish (6 of 7 shapes flat or falling) and every phase
drifted at a constant rate, which favours trend rules. Does the survivors' edge hold on rising and
mixed markets with rougher paths? And how many survivors should an equal-weight pool hold?

**Five new shapes**, written from first principles before their first run (`new_shapes` in
`crates/bm-lab/src/generated_holdout.rs`), 12 seeds each from 17001. No earlier step used that
seed range, and compile-time asserts keep it clear of the others.
- `nineties_bull`: a 1990s-style long bull (about +195%) with a flat rate-scare year and a sharp
  45-bar -20% correction, then a V recovery and a tech-led late bull.
- `low_vol_grind`: five +15% legs at 9% vol, each followed by a shallow -6% dip (about +60%).
- `recovery_bull`: a 2009-2021-style bull after a crash, with three V dips of -17% to -19%, a QE
  bull, a 25-bar -33% crash and a stimulus bull, with bills near zero (about +235%).
- `rising_rates_bull`: hikes take the 10-year yield from 3% to 6.2% and bills from 1% to 5.8%.
  Stocks still rise in three legs broken by two rate jumps (about +48%), while tech lags and long
  bonds lose.
- `rotation_led`: a tech unwind, then value and small caps lead while the tech factor keeps falling.
  The market makes about +57% and QQQ only about +14%.

**Randomness inside phases (new shapes only).** Each phase is cut into 1-4 month stretches. A
stretch's drift wanders around the phase mean (an AR(1), about one phase vol a year per unit), and
its vol switches between a calm and a stormy regime (x0.8 / x1.7, stormy stretches drift lower).
Each phase keeps its total move, average variance and end levels. Adding this to the seven
round-19 shapes would change their paths, so they run exactly as before and their numbers
reproduce round 19 (survivors minus random +0.183, Spearman within survivors -0.05). As a
separate check, the seven round-19 shapes also run with the noise on the fresh seeds ("noise
check", 84 paths, not in "all shapes").

**Shape groups**, fixed by design: rising (6: `whipsaw_bull` and the five new shapes), flat (2:
`sideways_decade`, `trend_flip_yearly`), falling (4: `stagflation_grind`, `meltup_collapse`,
`slow_bleed_bear`, `japan_decline`). All shapes: 12 shapes, 144 paths.

**Survivors vs random by path set** (Sharpe over cash, median over paths; margins are paired per
path with a 95% bootstrap interval, paths resampled within shape):

| | all shapes (144) | round-19 shapes (84) | round-20 shapes (60) | rising (72) | flat (24) | falling (48) | noise check (84) |
|---|---:|---:|---:|---:|---:|---:|---:|
| hold SPY | 0.13 | -0.10 | 0.65 | 0.58 | 0.03 | -0.39 | -0.12 |
| survivors, equal weight | 0.36 | 0.07 | 0.67 | 0.76 | 0.19 | -0.19 | -0.10 |
| median survivor | 0.29 | 0.06 | 0.57 | 0.62 | 0.14 | -0.10 | -0.05 |
| median random rule | 0.12 | -0.03 | 0.33 | 0.35 | 0.03 | -0.19 | -0.09 |
| random 50, equal weight | 0.05 | -0.16 | 0.37 | 0.42 | -0.14 | -0.47 | -0.40 |
| survivors - random 50, per path | **+0.22** (+0.21 to +0.24) | +0.18 (+0.16 to +0.20) | +0.28 (+0.26 to +0.31) | +0.29 (+0.27 to +0.31) | +0.20 (+0.16 to +0.24) | +0.14 (+0.11 to +0.17) | +0.15 (+0.12 to +0.17) |
| EW survivors - EW random 50 | +0.31 (+0.29 to +0.33) | +0.30 (+0.28 to +0.33) | +0.32 (+0.29 to +0.35) | +0.34 (+0.31 to +0.36) | +0.29 (+0.23 to +0.34) | +0.28 (+0.24 to +0.33) | +0.29 (+0.26 to +0.32) |
| Spearman screen vs holdout, all rules | 0.63 | 0.58 | 0.51 | 0.59 | 0.62 | 0.42 | 0.43 |
| Spearman, within the survivors | 0.14 | -0.05 | -0.02 | 0.09 | -0.06 | 0.06 | 0.17 |

CAGR median / p10 and worst drawdown: SPY makes +11% / +6% (worst DD 45%) in the rising shapes
and -5% / -12% (85%) in the falling ones. Equal-weight survivors make +9% / +3% (19%) and
+1% / -2% (29%). The survivors beat 50 random rules in each of the 12 shapes (+0.06 Japan to
+0.33 whipsaw and recovery bulls).

**Pool size** (all 144 paths). Equal money in k rules, traded back every 21 bars:
- top k: the first k survivors by screen score (`survivors.csv` order);
- family k: survivors round-robin across entry families;
- random survivors and random k: 200 draws each, of survivors or of all 5,243 rules. A random
  kind shows the median draw, with the draws' 10th-90th percentile in brackets.

| k | top k: Sharpe (p10) | top k: CAGR med / p10 | top k: worst DD | family k | k survivors at random | k rules at random | random k: worst DD | top k - random k (95%) | top k - random survivors (95%) |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 0.29 (-0.37) | +5% / -4% | 72% | 0.29 | 0.29 (0.18 to 0.35) | 0.09 (-0.11 to 0.26) | 36% | +0.23 (+0.20 to +0.27) | +0.02 (-0.01 to +0.05) |
| 3 | 0.28 (-0.30) | +5% / -1% | 48% | 0.28 | 0.32 (0.25 to 0.39) | 0.08 (-0.11 to 0.24) | 32% | +0.28 (+0.25 to +0.30) | +0.03 (+0.01 to +0.04) |
| 5 | 0.32 (-0.31) | +5% / -1% | 41% | 0.30 | 0.33 (0.28 to 0.39) | 0.09 (-0.10 to 0.21) | 29% | +0.28 (+0.25 to +0.30) | +0.01 (+0.00 to +0.03) |
| 10 | 0.36 (-0.32) | +6% / -1% | 36% | 0.33 | 0.34 (0.30 to 0.38) | 0.06 (-0.08 to 0.17) | 29% | +0.31 (+0.28 to +0.33) | +0.02 (+0.01 to +0.03) |
| 20 | 0.37 (-0.34) | +5% / -1% | 32% | 0.36 | 0.35 (0.32 to 0.37) | 0.06 (-0.05 to 0.15) | 26% | +0.31 (+0.29 to +0.33) | +0.02 (+0.01 to +0.03) |
| 50 | 0.36 (-0.38) | +5% / -1% | 29% | 0.36 | 0.36 | 0.06 (-0.01 to 0.12) | 25% | +0.29 (+0.27 to +0.31) | 0 (the same pool) |

By shape group, Sharpe of top k vs the median random-k draw (top k - random k, 95%):

| k | rising (72 paths) | flat (24 paths) | falling (48 paths) | round-19 shapes (84 paths) |
|---:|---:|---:|---:|---:|
| 1 | 0.77 vs 0.32 (+0.39, +0.35 to +0.44) | 0.19 vs 0.01 (+0.14, +0.05 to +0.22) | -0.18 vs -0.17 (+0.04, -0.01 to +0.09) | -0.05 vs -0.04 (+0.16, +0.12 to +0.20) |
| 3 | 0.79 vs 0.36 (+0.32) | 0.21 vs -0.04 (+0.30) | -0.15 vs -0.26 (+0.21) | 0.13 vs -0.10 (+0.29) |
| 5 | 0.77 vs 0.38 (+0.32) | 0.16 vs -0.04 (+0.28) | -0.17 vs -0.30 (+0.21) | 0.09 vs -0.11 (+0.28) |
| 10 | 0.76 vs 0.37 (+0.35) | 0.15 vs -0.07 (+0.30) | -0.16 vs -0.37 (+0.25) | 0.07 vs -0.15 (+0.30) |
| 20 | 0.79 vs 0.37 (+0.36) | 0.19 vs -0.09 (+0.29) | -0.17 vs -0.38 (+0.25) | 0.06 vs -0.16 (+0.30) |
| 50 | 0.76 vs 0.38 (+0.33) | 0.19 vs -0.10 (+0.28) | -0.19 vs -0.39 (+0.25) | 0.07 vs -0.16 (+0.29) |

For k of 3 or more, every group's interval is clear of zero (the full intervals are in
`holdout.md`).

**Conclusion (SYNTHETIC).**
- **The edge survives a balanced holdout.** With six rising shapes added, the survivors beat 50
  random rules by +0.22 Sharpe per path over all 144 paths. They do so in every group and in all
  12 shapes. The margin is largest in rising markets (+0.29) and smallest in falling ones (+0.14).
  Round 19's bearish tilt did not create the edge.
- **Constant drift flattered absolute numbers, not the margin.** With noise inside the phases,
  the round-19 shapes give a margin of +0.15 instead of +0.18, and the equal-weight margin stays
  at +0.29. Absolute Sharpe falls for everyone, though: equal-weight survivors drop from 0.07 to
  -0.10 and SPY from -0.10 to -0.12. Rougher paths hurt every rule, survivors included.
- **In bull markets the survivors trade return for drawdown.** Their equal-weight Sharpe beats
  SPY's in the rising shapes (0.76 vs 0.58), but their CAGR is lower (+9% vs +11%). They lose to
  SPY on Sharpe in `rising_rates_bull` (0.23 vs 0.29) and `rotation_led` (0.13 vs 0.26). Expect
  to lag a strong bull, with a worst drawdown of 19% against SPY's 45%.
- **Ranking within the survivors is still noise.** The Spearman within the survivors is 0.14 over
  all shapes, -0.06 to 0.09 by group and 0.17 in the noise check. Top k beats k survivors drawn
  at random by only 0.00 to 0.03 Sharpe at every k. The single best survivor by screen (k = 1)
  scores -0.05 on the round-19 shapes, no better than a random rule.
- **Pool size: at least 10, and 20 to 50 is the range to use.**
  - Sharpe rises from 0.29 (k = 1) to 0.36-0.37 at k = 10-20 and stays flat at 50. The differences
    above k = 10 sit inside the intervals.
  - The worst drawdown keeps falling as the pool grows: 72% at k = 1, 41% at 5, 32% at 20 and 29%
    at 50. The CAGR p10 improves from -4% to about -1% from k = 10.
  - Picking survivors at random is a real risk only in small pools. Their Sharpe spans 0.18 to
    0.35 at k = 1 and narrows to 0.32 to 0.37 at k = 20.
  - In falling markets a single survivor does not beat a random rule (+0.04, interval -0.01 to
    +0.09), while pools of 3 or more do (+0.21 to +0.25).
  - So pool 20 to 50 survivors, equal weight, without ranking. With all 50 survivors, the worst
    drawdown is lowest and there is no ranking step to get wrong. Family balancing adds nothing
    over top k (within 0.04 at every k).
- **Caveats.** It is still the same five-factor generator as the screen, so this tests new shapes,
  not a new market model. Twelve shapes is still a small sample. The bootstrap treats a shape's 12
  seeds as independent. Pool intervals resample paths only: each top-k pool is a single pool. The
  shape groups were fixed by design, not from results. The five new shapes and the noise settings
  were fixed before their first run, and nothing was tuned on them. None of this is market data.

## Round 21: rotation drawdowns

**SYNTHETIC.** Every number below comes from generated prices (`bm-lab` worlds), not market
data. No market data was downloaded.

**Question.** In the round-20 holdout the 954 multi-asset rotation rules (`gen_5244` to
`gen_6197`) had a median worst drawdown of 71% over the 144 holdout paths, and 326 of them blew
up (75%+ drawdown) on at least one path, 1,695 path blow-ups in all. They are long-only,
unlevered rotations among SPY, IWM, EFA, EEM, VNQ, TLT, GLD, DBC and cash or bonds, which should
rarely lose that much.

**What was ruled out.**
- *The rules and the engine.* A new test runs every ninth rotation rule on three holdout paths
  and checks that, from each close to the next, the equity grows no faster and falls no further
  than the best and worst of its funds (or cash) could make a long-only, at most fully invested
  book, less one full turnover's slippage. It holds on every bar. Allowing 1.3x gross makes it
  fail at once. The existing test that targets and holdings never exceed 100% gross also holds.
  Funds never price at zero, and every symbol has a bar on every date.
- *Each fund's level of risk.* Per shape, the mean annual vol is SPY 10-29%, EEM 15-36%,
  TLT 9-16%, IEF 4-7%, GLD 11-19% and DBC 14-23%. Daily correlation with SPY is 0.80-0.91 for EFA
  and 0.74-0.87 for EEM. Only the designed collapses (1929- and Japan-style) take equities near
  -90%, and bonds and gold never come close. `holdout_funds_stay_in_realistic_bands` now checks
  these bands (run it with `--nocapture` for the table). One simplification stays: TLT and gold
  are uncorrelated with SPY day to day (about 0.00), and they rally only through each phase's
  designed yield and commodity moves.

**Cause: each fund's own noise was pinned to zero per phase.** The generator demeaned every
fund's idiosyncratic noise inside each phase, as it does for the factors, so that the noise
summed to exactly zero over a phase. In the round-20 shapes each phase is cut into 1-4 month
stretches, and each stretch was pinned. A fund that had pulled ahead of its peers by its own
noise therefore had to give the whole lead back before the phase or stretch ended. Real markets
do not do this, and it turns relative strength into a losing bet. Across the rotation funds, the
correlation of a fund's trailing 63-day lead over the others' mean with its next 21 days
ranged from +0.03 to -0.22 by shape, and from 0.00 to -0.32 for a 126-day lead. Top-1 and top-2
momentum picks bought the fund about to lag. For funds with identical factor loadings, so that
only their own noise differs, the 63-day lead's correlation with the next 63 days was -0.44.

**Fix** (`crates/bm-lab/src/stress.rs`, `idio_walk`). A fund's own noise is now a plain random
walk across phases: the same draws, not demeaned. The factors (market, tech, commodities) and the
yield and spread levels still hit each phase's designed endpoints, so every shape keeps its
design. A fund now lands near, not exactly on, its factor-implied move. Two tests that relied on
exact landing were widened: SOXX in the tech crash is now -60% within 10 points instead of 1, and
the fast 2008 trough now comes in under 70% of the slow one's bars instead of 60%. The
twin-fund correlation is now above -0.12 (a new test, which fails on the old generator at -0.44),
and by shape the 126-day correlation now runs from +0.04 to -0.21. The leftover reversal comes
from the pinned factors acting on funds with different betas, mostly in `whipsaw_bull`.

**Before and after** (all 954 rotation rules on the 144 holdout paths, rule-level drawdowns only;
the rest of the lab was not rerun):

| | before | after |
|---|---:|---:|
| median worst drawdown (over paths) | 70.8% | 65.0% |
| median of each rule's median drawdown | 32.0% | 28.3% |
| rules with a blow-up (75%+) on any path | 326 | 126 |
| path blow-ups (rule x path) | 1,695 | 307 |
| median worst drawdown, `low_vol_grind` | 31.6% | 22.6% |
| median worst drawdown, `whipsaw_bull` | 65.9% | 57.0% |
| median worst drawdown, `rotation_led` | 35.6% | 28.9% |
| sample of 210 other rules: median worst drawdown | 36.1% | 35.7% |
| SPY worst / median drawdown | 85% / 37% | 86% / 37% |

**What is left is the shapes, not a bug.** The worst-path drawdown is the maximum over 144 paths.
These include a 1929-style collapse where every risky fund falls 63-90%, a Japan-style decade,
and a whipsaw bull at 29% SPY vol. On the same paths a static equal-weight hold of all eight
funds has a worst drawdown of about 62%, and a plain 63-day trend rule on SPY (`gen_0001`) about
68%. Concentrated top-1 rotations over eight correlated equity-heavy funds trade weekly and get
whipsawed by design.

**What changes.** Every synthetic world changes slightly, because each fund's own noise is no
longer demeaned. So the screen, the survivors and every earlier synthetic table need a rerun
before they are compared again. The survivor thresholds, the risk limits and the seeds are
unchanged.

## Round 21: survivor pool and in-the-money calls

**SYNTHETIC.** Every number below comes from generated prices (`bm-lab stress` worlds), not
market data. The lab pipeline was not rerun this round; the numbers are a quick sanity run.

**Survivor pool template** (`bm_blend::templates::survivor_pool`, the 20th allocator template,
"Survivor pool (top 30, equal weight)"). Round 20's answer as an app blend: equal money in the
first N survivors of `docs/lab/generated/survivors.csv` (the screen's order, read at compile
time, so a lab rerun that rewrites the file changes the template on the next build), always on,
traded back to equal shares monthly, the same tree as the lab's `gen-top-N` rows. N is 20 to 50,
default 30. `Blend::validate` used to cap an allocating blend at 12 strategies; it now allows up
to `MAX_POOL_SLEEVES` (50) when every strategy is a generated rule, and 12 otherwise, so the
search, the zoo and every mixed blend keep the old cap. One consequence for the lab: `gen-top-20`
now validates in the app, so its `app` column reads `yes` on the next rerun (same tree, same
numbers). The Blend tab has a "Survivor pool" size field and Open button next to the template
list (`blend_survivor_pool {n}`); the blend saves, backtests and records history like any other.

**`consensus_itm_calls` (S111).** The panel vote of `consensus_trend`; while it is at or above
0.25, long SPY calls at 0.8 delta about 90 days out, sized for a delta-adjusted notional of 1.5x
equity, rolled at 21 days to expiry or when the delta drifts 0.1 from target, closed when the vote
turns off. The premium is paid in full from cash (the engine never buys more than the cash on
hand, and the rule caps the premium at half of equity), so the most it can lose is what it paid.
Long calls only: no puts, no short options, no margin. `bm-risk` accepts such an order (cash after
the order at or above zero, defined risk; a test pins it) and refuses it for cash, not loosened,
when the premium is more than the cash; its live position and order-size limits still apply. The
holdout (`generate --holdout`) now runs it beside the other consensus rules, and `holdout.md`
gains a line comparing it with `gen-lev2-brake` and `consensus_trend`.

Sanity run (6 stress scenarios x 3 seeds, whole run, Sharpe without the cash yield; medians over
the 18 paths):

| row | CAGR | Sharpe | worst DD |
|---|---:|---:|---:|
| hold SPY | +3.3% | 0.26 | 68% |
| `consensus_trend` | +4.7% | 0.61 | 20% |
| `consensus_lev_braked` | +4.9% | 0.33 | 56% |
| `consensus_itm_calls` | +0.5% | 0.13 | 65% |
| `gen-lev2-brake` (lab only, needs margin) | +9.5% | 0.69 | 42% |
| survivor pool, top 30 | +5.7% | 0.85 | 15% |

- **The calls do not pay here.** They trade about 4 to 10 times a year (vote flips at the
  threshold, delta-drift rolls, expiry rolls), each round trip costing about 5% of the premium in
  the model's spread, and every roll buys new time value priced off 0.9 x VIX. In sideways chop
  they lose 18% a year, and even in the steady bull they make +0.3% against SPY's +15%. A
  wider delta band (0.25) lifts the median to +2.9% (Sharpe 0.24): turnover is most of the drag.
  The defaults were not tuned on these numbers.
- **The survivor pool is the best row** on these worlds, with the shallowest worst drawdown,
  consistent with round 20's holdout. These are the screen's own scenario families, so this is a
  plumbing check, not new evidence.
- The real comparison comes from the next `bm-lab generate --holdout` run.

## Round 22: new entry types

**SYNTHETIC.** The numbers below are from one sanity run of `bm-lab generate` (the screen's
own scenario families, generated prices, not market data). The lab outputs were not committed,
and the full pipeline (blends, robustness, walk-forward, holdout) was not rerun.

**What was added.** Eight long-only entry types the grammar did not have, appended after the
rotations as `gen_6198` to `gen_7228` (1,031 rules, 7,228 in all). Every earlier rule keeps its id,
label, description, parameters and trades (a new pin test over `gen_0001` to `gen_6197`, taken
before the change, holds; the round-22 block has its own pin). The candidates the grammar already
had were left out: the RSI(2) dip with its 5-day SMA exit, the Donchian 55/20 breakout, the
52-week breakout, the 21/126 dual-speed momentum and the volatility-contraction breakout.

| entry | source | kind | family | rules |
|---|---|---|---|---:|
| SuperTrend 10/3 ATR trend | Seban (2006) | state | trend | 154 |
| Parabolic SAR 0.02/0.2 trend | Wilder (1978) | state | trend | 155 |
| Vortex(14) VI+ over VI- (VI+ above 1 to enter) | Botes & Siepman (2010) | state | trend | 153 |
| NR7 narrow-range breakout (20-bar low exit) | Crabel (1990) | state | breakout | 149 |
| Bollinger squeeze: 126-bar bandwidth low in the 5 bars before a close over the upper 20/2 band | Bollinger (2001) | state | breakout | 155 |
| Within 5% of the 52-week closing high (out at 10% under it) | George & Hwang (2004) | state | momentum | 154 |
| Turn of the month above the 200-bar SMA (bought at the month's last close, held 3 days) | Ariel (1987), Lakonishok & Smidt (1988) | event | seasonal | 55 |
| Double 7s dip above the 200-bar SMA | Connors & Alvarez (2009) | event | mean reversion | 56 |

The states run on the twelve single-index vehicles in round 18's half Latin rectangle, with
the same cadence rotation: every triple on one slow cadence, and every fourth triple also
daily. The two events run on SPY, QQQ and their 2x and 3x funds, daily only, like the dips of
round 15. No new filter, sizing, exit, vehicle or cadence. The catalog's leverage rules hold
(3x funds carry a filter and vol or ATR sizing, 2x funds vol or ATR sizing). There are no puts,
no short options and no margin. The turn of the month reads the engine's calendar flags, as
the monthly rules do; every other signal reads bars up to the close. Tests show the signals
and whole-rule equity are unchanged when every bar after a cut is scrambled.

**Sanity screen** (`bm-lab generate`, 7,228 rules, 253 s):

| | rules | no blow-up | beat SPY's OOS Sharpe | survivors (of 50) | median OOS Sharpe |
|---|---:|---:|---:|---:|---:|
| `gen_0001` to `gen_6197` | 6,197 | 6,149 | 1,307 | 23 | 0.25 |
| round 22 | 1,031 | 1,030 | 286 | 27 | 0.23 |
| SuperTrend | 154 | 154 | 81 | 10 | 0.42 |
| Vortex | 153 | 153 | 78 | 7 | 0.42 |
| Parabolic SAR | 155 | 154 | 69 | 7 | 0.36 |
| NR7 breakout | 149 | 149 | 57 | 3 | 0.36 |
| Double 7s | 56 | 56 | 0 | 0 | 0.19 |
| Turn of the month | 55 | 55 | 0 | 0 | 0.20 |
| Within 5% of the high | 154 | 154 | 0 | 0 | 0.10 |
| Bollinger squeeze | 155 | 155 | 1 | 0 | 0.09 |

- **The three trend followers and the NR7 breakout took 27 of the 50 survivor places.** This is
  the screen's in-sample pick on its own scenario families. Round 20 found that ranking within the
  survivors is noise, so it is not yet evidence. The synthetic generator is factor-driven and has
  favoured trend states before. The holdout must confirm these rules before anything reads them.
- **The squeeze and the 52-week-high rules rarely trade, and do little when they do.** The
  calendar and dip events never beat SPY's OOS Sharpe: they are in the market a few days a month.
- **What the next round must rerun.** Adding rules changes the screen's survivors
  (`survivors.csv`, and so the survivor pool template at compile time), the deflated-Sharpe trial
  count (N = 7,228) and the holdout's control draw of 50 random rules, which draws from all rules.
  So every survivor and holdout table needs a rerun before it is compared with round 21.

## Round 22: keeping the upside

**SYNTHETIC.** Every number below comes from generated prices (the round-20 holdout: 12 shapes x
12 seeds = 144 paths), not market data. No market data was downloaded. Defaults were picked before
the run and not tuned on the holdout.

**Question.** The round-21 survivor pool (top 30, equal weight) has a far smaller worst drawdown
than SPY but gives up much of SPY's gain in rising markets. Why, and can a template keep more of
the upside?

**Diagnosis.** The holdout output now has `exposure`, `up_capture`, `down_capture` and `beta`
columns (CSV, `part=capture`) and a markdown section "Exposure and capture vs SPY". Exposure is
time in market weighted by each strategy's capital share (the new `Run::time_in_market`, also a
note on every allocating blend backtest). Capture uses 21-bar months, pooled over the paths of a
group: up capture is the blend's summed return in SPY's up months over SPY's, down capture the
same for down months. `bm-lab generate --holdout --pool-only` runs just SPY, QQQ, the equal-weight
survivors and the pool templates (about a minute).

| pool, top 30 | time in market | up capture | down capture | beta |
|---|---:|---:|---:|---:|
| all | 51% | 42% | 27% | 0.33 |
| rising | 56% | 50% | 33% | 0.40 |
| flat | 47% | 39% | 29% | 0.32 |
| falling | 44% | 34% | 22% | 0.27 |

The pool is out of the market about half the time, and when it is in, its rules' vol and ATR
sizing holds only about two thirds of their capital. The missing upside is low beta, not bad
timing: down capture is well below up capture in every group. Its idle cash is its crash
protection.

**Candidates** (`crates/bm-blend/src/templates.rs`, all pass `Blend::validate`, run through the
normal allocator and show in Blend mode; no margin, no puts, lever 1x):

- *Survivor pool with SPY core (40/60).* Buy-and-hold SPY at 40%, the top 30 survivors at 2%
  each, fixed weights, monthly rebalance.
- *Survivor pool, idle cash in SPY trend (top 30).* The pool, with a new ALLOCATE option `idle`:
  money a member strategy leaves in cash waits in another strategy instead, here a 10-month SPY
  trend rule (`faber_gtaa`). Only on a blend's single ALLOCATE, never a put strategy; the backtest
  charges the blend's cost on each switch. The Blend tab has a "Park in SPY trend" / "Cash
  instead" toggle on the ALLOCATE options.
- *Levered survivor pool (braked).* Equal weight over the survivors that trade 2x or 3x funds
  (26 of the 50), with a drawdown guard to cash at 25% that comes back after 10% recovery and 63
  bars.
- *Survivor pool with covered-call core (40/60).* As the SPY core, with SPY covered calls at
  delta 0.2 as the core.

A pool may now hold up to 50 sleeves when all but at most 2 are generated rules (was: all
generated), so the core fits. `--costs` refuses a blend with an idle strategy.

**Results** (median CAGR / median Sharpe over cash / worst drawdown on any path of the group):

| | rising | flat | falling | all |
|---|---|---|---|---|
| SPY | +11% / 0.60 / 45% | +1% / 0.02 / 48% | -6% / -0.39 / 86% | +3% / 0.14 / 86% |
| pool, top 30 | +9% / 0.78 / 19% | +3% / 0.15 / 22% | +2% / -0.19 / 30% | +5% / 0.31 / 30% |
| SPY core 40/60 | +10% / 0.64 / 27% | +3% / 0.10 / 28% | -1% / -0.35 / 54% | +4% / 0.20 / 54% |
| idle cash in SPY trend | +7% / 0.51 / 45% | +0% / -0.07 / 41% | -2% / -0.34 / 59% | +3% / 0.10 / 59% |
| levered pool, braked | +9% / 0.78 / 22% | +3% / 0.20 / 19% | +2% / -0.19 / 28% | +5% / 0.37 / 28% |
| covered-call core 40/60 | +8% / 0.65 / 26% | +1% / -0.03 / 28% | -1% / -0.47 / 52% | +4% / 0.15 / 52% |

Capture (time in market / up / down / beta, all paths): SPY core 70% / 65% / 56% / 0.60; idle
cash in SPY trend 76% / 63% / 56% / 0.57 (rising: 86% / 76% / 78%); levered pool 47% / 41% / 24% /
0.30; covered-call core 70% / 54% / 48% / 0.49.

**Reading.** No candidate keeps most of SPY's upside and the pool's crash protection. The SPY core
buys one point of rising-market CAGR for nearly twice the worst drawdown. Parking idle cash in a
SPY trend rule is the worst of the four: the survivors go to cash exactly when SPY's trend is
still on but turning, so the parked money takes the first leg of each fall (down capture 78% in
rising markets). The levered-fund pool has the same beta as the share pool, because the rules'
vol targeting sizes the 2x and 3x funds down, and it has the best Sharpe overall with no extra
upside. The covered-call core trails the plain SPY core. The pool stays the default. (QQQ, for
reference: +11% / 0.53 / 50% rising, +2% / 0.06 / 90% over all paths.)

## Round 23: putting the pool's idle cash to work

**SYNTHETIC.** Every number below comes from generated prices (the round-20 holdout: 12 shapes x
12 seeds = 144 paths, `bm-lab generate --holdout --pool-only`), not market data. No market data
was downloaded. Defaults were picked before the run and not tuned on the holdout. The lab
outputs were not committed and the full pipeline was not rerun.

**Question.** The survivor pool is in the market about half the time (beta 0.35). Round 22's
ways to raise that (a 40% SPY core, idle cash in a SPY trend rule) bought little upside for a
much deeper drawdown, because SPY's trend and the survivors exit together. Can the pool raise
its exposure only while its own members say the market is good, with no margin?

**What was added** (`bm_blend::Members`, a new optional ALLOCATE field `members`, absent = off and
left out of the JSON; only on a blend's single ALLOCATE, not with `idle` or `lever`):

- *Concentrated pool* (`{"kind":"concentrate","cap":2}`). At each close the shares of members
  holding nothing go pro rata to the members holding a position, each to at most `cap` times its
  own share; what none can take, and everything while no member is in, is cash. Gross exposure
  never exceeds the node's total (at most 100%). Template "Survivor pool, concentrated (top 30,
  cap 2x)": the top 30 survivors, equal shares traded back monthly, cap 2x (at most 2/30 of the
  blend in one survivor; with half the pool in, all the money is at work).
- *Breadth timing* (`{"kind":"breadth","signals":[..],"full_at":0.6,"half_at":0.3,"band":0.1}`).
  The node's strategies are held in full while at least 60% of the signal strategies hold a
  position, at half from 30%, else cash; a level is left downwards only 10 points under its
  threshold (hysteresis), raised at the first close breadth reaches a higher one, read at every
  close. The signals run for their positions only and hold no money. Template "Survivor
  breadth-timed SPY (top 30)": SPY shares timed by the top 30 survivors. SPY, not QQQ, picked up
  front: capture and beta are measured against SPY, and SPY had the smaller worst drawdown and
  the better Sharpe of the two on round 22's holdout.

Both read a member as "in" for the next bar when it holds a position after the orders it sent at
that close (filled at the next open: `alloc::positioned`, the reading round 22's idle money
makes); the money moves at that close and pays the backtest's cost on every dollar moved, both
sides. A test scrambles every bar after a cut and checks that the splits and equity up to it do
not change; others check gross at most 100%, the caps, cash with every member out, the breadth
levels and that the cost equals turnover times the bps. Backtests now note the allocator's
turnover. `bm-lab --costs` refuses a blend with a `members` rule (its replays would not follow
the positions). The Blend tab's ALLOCATE options have a POSITIONS row (Concentrate with its cap,
the breadth thresholds and band, Off).

**Results** (median CAGR / median Sharpe over cash / worst drawdown on any path of the group):

| | rising | flat | falling | all |
|---|---|---|---|---|
| SPY | +11% / 0.60 / 45% | +1% / 0.02 / 48% | -6% / -0.39 / 86% | +3% / 0.14 / 86% |
| pool, top 30 | +10% / 0.80 / 19% | +3% / 0.18 / 25% | +1% / -0.17 / 34% | +6% / 0.34 / 34% |
| pool, concentrated (cap 2x) | +11% / 0.80 / 25% | +3% / 0.15 / 36% | -0% / -0.22 / 54% | +6% / 0.31 / 54% |
| SPY timed by survivor breadth | +10% / 0.68 / 32% | +4% / 0.23 / 45% | +0% / -0.18 / 62% | +6% / 0.28 / 62% |
| SPY core 40/60 (round 22) | +10% / 0.66 / 27% | +3% / 0.10 / 30% | -1% / -0.35 / 56% | +4% / 0.20 / 56% |

Time in market / up capture / down capture / beta:

| | rising | flat | falling | all |
|---|---|---|---|---|
| pool, top 30 | 58% / 52% / 34% / 0.41 | 50% / 42% / 31% / 0.35 | 47% / 37% / 25% / 0.29 | 53% / 45% / 29% / 0.35 |
| pool, concentrated | 76% / 69% / 50% / 0.58 | 69% / 58% / 50% / 0.52 | 66% / 51% / 40% / 0.42 | 72% / 61% / 45% / 0.52 |
| SPY timed by breadth | 70% / 70% / 54% / 0.60 | 61% / 66% / 54% / 0.60 | 57% / 62% / 48% / 0.53 | 64% / 66% / 51% / 0.57 |

Turnover (one seed per shape): the concentrated pool trades about 17-22x the blend a year
(dollars bought plus sold over its value; 50-60 moves a year), about 0.4% a year at the default
2 bps; breadth timing 6-8x a year (11-15 level changes), about 0.15%; the plain pool 0.2-0.3x.

**Reading.**
- *Both raise exposure, neither beats the pool.* The concentrated pool goes from 53% to 72% in the
  market and from 45% to 61% up capture, and adds a point of rising-market CAGR at the same
  Sharpe (0.80), but down capture rises from 29% to 45% and the worst drawdown from 34% to 54%.
  When the market turns, the members still in hold twice their money through the first leg; the
  pool's idle cash was its crash protection, as round 22 found.
- *Breadth timing has a small timing edge and a deep worst drawdown.* At 64% average exposure it
  takes 66% of SPY's up months and 51% of its down months (a constant 64% would take 64% of
  both), and it has the best flat-market Sharpe (0.23), but breadth is still high at the start of
  a fast fall, so the worst path loses 62%.
- *If more exposure is wanted, concentration beats a SPY core.* Against round 22's 40/60 SPY core
  the concentrated pool has a higher CAGR (+6% vs +4%), Sharpe (0.31 vs 0.20) and a slightly
  smaller worst drawdown (54% vs 56%) with lower down capture (45% vs 57%), for a little less up
  capture (61% vs 67%).
- The plain pool stays the default. These defaults were not tuned on these numbers; a lower cap
  (say 1.5x) or a faster breadth exit would be new candidates for a fresh holdout, not this one.

## Round 23: a fresh holdout

**SYNTHETIC.** Every number below comes from `bm-lab generate --holdout --fresh`
(`docs/lab/generated/holdout_fresh.md`, `holdout_fresh.csv`, chart
`docs/lab/report/gen_holdout_fresh.svg`): generated prices, not market data. The lab outputs
were not committed.

**Why.** Rounds 19 to 22 looked at the holdout (seeds 13001 and 17001 up) again while choosing
what to build next: the pool size (20 to 50), the survivor pool template and its variants. It is
no longer untouched, and its best row, the equal-weight survivor pool (Sharpe 0.345 against
SPY's 0.138), is flattered by those choices.

**The fresh holdout** (`crates/bm-lab/src/holdout_fresh.rs`):
- *Design.* The same 12 shapes with the same treatment on seeds no earlier step used: the 7
  round-19 shapes with the per-seed jitter on seeds 23001-23012, and the 5 round-20 shapes with
  the jitter and the in-phase noise on 27001-27012. That makes 144 paths. A test asserts these
  seeds overlap no seed of the screen and full seeds, the stress runs, robust, walk-forward,
  costs or the main holdout (at any `--holdout-seeds`).
- *What runs.* Only what the comparisons read: SPY, the template, the 50 survivors, the main
  holdout's 50 random rules and the top 5/20/50 pools. That is about 100 strategies instead of
  7,228, so the run takes 42 s, not about 35 minutes.
- *A check of the shortcut.* Run on the main holdout's seeds, the same code reproduces every
  row of `holdout.csv` to four decimals.
- *Pre-registration.* The comparisons and their pass rules are constants in the code
  (`PREREGISTERED`), committed (c6a4b18) before the full run. The markdown prints them before
  any number.
- *One leak.* A 1-seed smoke run (12 of the 144 paths) was seen before the full run. Nothing in
  the pre-registration changed after it; only the quoted round-22 reference numbers were
  corrected.

| pre-registered comparison (all 144 fresh paths) | main holdout (reused) | fresh holdout | claim |
|---|---|---|---|
| (a) EW survivors - EW random 50, mean Sharpe per path (95%) | +0.32 (+0.29 to +0.34) | **+0.27 (+0.25 to +0.30)**, p < 0.001 | holds |
| (b) survivor pool (top 30) vs SPY: median Sharpe | 0.345 vs 0.138 | **0.27 vs 0.08** (+0.19; per path +0.17, +0.14 to +0.20) | holds |
| (b) worst drawdown, pool vs SPY | 34% vs 86% | **37% vs 83%** (SPY 16 blow-ups of 144, pool 0) | holds |
| (c) median Sharpe top 5 / 20 / 50 | 0.33 / 0.34 / 0.32 | **0.27 / 0.28 / 0.26** | |
| (c) worst drawdown top 5 / 20 / 50 | 45% / 35% / 31% | **49% / 39% / 37%** | |
| (c) mean Sharpe per path, top 20 - top 5 | +0.00 (-0.01 to +0.02) | **-0.01 (-0.02 to +0.01)** | |
| (c) top 50 - top 5 | -0.02 (-0.04 to -0.00) | **-0.03 (-0.04 to -0.01)** | fails |
| (c) top 50 - top 20 | -0.02 (-0.03 to -0.02) | **-0.02 (-0.03 to -0.01)** | |

(c) was registered as: top 20 and top 50 each have a lower worst drawdown than top 5, and a mean
per-path Sharpe margin over top 5 at or above zero. The reused holdout fails the same rule.

**Reading (SYNTHETIC).**
- **The survivors' edge over random rules replicates.** On fresh seeds the margin is +0.27,
  well clear of zero and about 0.05 below the reused holdout's +0.32. Some of the old number
  was luck of the seeds, but most of it survives.
- **The pool still beats SPY, with lower numbers all round.** Its median Sharpe is 0.27 against
  0.08, with a worst drawdown of 37% against 83% and no blow-ups. Both rows score lower on these
  seeds (SPY 0.08 vs 0.14), but the pool's lead over SPY (+0.19) is about the same as on the
  reused paths (+0.21).
- **Pool size: bigger pools buy a smaller drawdown at a small Sharpe cost.**
  - The worst drawdown falls from 49% (top 5) to 39% (top 20) and 37% (top 50), as round 20
    found.
  - The mean Sharpe per path falls slightly as the pool grows. The top 20 is level with the top
    5 within noise (-0.01, interval -0.02 to +0.01). The top 50 trails the top 5 by 0.03 and
    the top 20 by 0.02, both intervals below zero.
  - So the claim "20 to 50 is free" fails as registered. The trade is about 0.01 (top 20) to
    0.03 (top 50) Sharpe for 10 to 12 points of worst drawdown.
  - The top 30 template sits between the top 20 and the top 50 (0.27, 37%), which still looks
    like a fair middle. This is a reading, not a re-tuning: the template stays at 30.
- **Sealed.** Nothing may be picked or tuned on these paths. The next round that chooses
  anything by them spends this holdout too.

**Walk-forward pool (code only, not run in full).** `generated_wf` gains two methods. Each holds
an equal-weight pool of the top 30 rules by the trailing window's score at every yearly refit,
so it picks without hindsight:
- `wf-net-sharpe-pool-30`: round 18's net-of-cost Sharpe over 2 years.
- `wf-net-sharpe-5y-cap-pool-30`: round 18's most robust score after costs (net, 5 years,
  turnover under 300% a year).

They form their own round-23 families, so the round-18 family medians are unchanged. A new
`walkforward.md` section sets them against `static-50` and `static-top-10` (hindsight),
`all-rules` and SPY, at the engine's costs and at +10 bps. A test checks that each pool holds
exactly the top 30 of its score, and that scrambling every day from the refit on changes
nothing it holds. The next full `--walk-forward` run gives the numbers. A 1-path smoke run
(seed 7001) works end to end and is not evidence.

## Round 24: better pools without hindsight

**SYNTHETIC.** Results are from the `--walk-forward` rerun on 50 synthetic 20-year paths (seeds 7001 and up); the generator, the rules and every other lab output are unchanged from round 23.

**Question.** Round 23's walk-forward pool, picked from the past (`wf-net-sharpe-5y-cap-pool-30`,
median held-year Sharpe 0.19, 0.15 at +10 bps), kept little of the static survivor pool
(`static-50`, 0.34, picked with hindsight on other synthetic paths); SPY scored 0.02 and all rules
0.06. Does a better no-hindsight selection close the gap?

**Methods** (`generated_wf`, five one-method round-24 families). Each holds an equal-weight pool,
refit at the start of every held year, at round 23's costs, and only from rules under 300%
turnover a year over its window. The constants were fixed before the first run, not tuned:
- `wf-persist-5y-cap-pool-30`: in each of the trailing 5 single years, every rule is ranked by
  that year's Sharpe net of 10 bps per side. The score is the median of the five ranks (lower is
  better; ties to the lower mean rank). It favours rules that were good every year over one
  great year. The single-year rankings are cached, so each is made once per path-year.
- `wf-shrunk-5y-cap-pool-30`: the trailing 5-year net Sharpe s, shrunk toward the eligible rules'
  mean m: m + (s - m) x d / (d + 20), where d is the number of days in the window the rule traded
  on. Every window has the same length, so a shrink by window length alone could not change the
  ranking. A shrink by trading days does: it discounts a Sharpe earned on a few bets. Rules whose
  trades are not recorded as share turnover (the option-leg rules) have d = 0 and score the mean.
- `wf-net-sharpe-exp-cap-pool-30`: the net Sharpe over every past year of the path.
- `wf-net-sharpe-5y-cap-pool-60`: round 23's score with a pool of 60, to test pool size without
  hindsight.
- `wf-growth-5y-cap-pool-30`: the trailing 5-year net CAGR, among rules whose net max drawdown
  over the window is under 35%. This is the aggressive pool, for growth.

A new `walkforward.md` section, "Round 24", sets them against the round-23 pools, `static-50`,
`static-top-10`, `all-rules` and SPY. It shows the median held-year Sharpe (also at +10 bps), the
share of the round-23-to-static Sharpe gap each pool closes, CAGR, the worst drawdown, rule
turnover and the share of held rule-years in the survivors. Tests check that each new pool holds
exactly the top of its score, and that scrambling returns, cash yield and turnover from the refit
on changes nothing it holds. They also check that `persist` ranks a steady rule above one great
year, that `shrunk` discounts a rule with no trading days, and that `growth` drops a rule over
the drawdown cap. A 1-path smoke run (seed 7001, written outside `docs/lab`) works end to end
and is not evidence. The new scores add about 4 s per path to the about 40 s each path takes.

**Results** (median held-year Sharpe / at +10 bps / worst drawdown; `docs/lab/generated/walkforward.md`):

| pool | Sharpe | +10 bps | worst DD | gap closed |
|---|---:|---:|---:|---:|
| `wf-shrunk-5y-cap-pool-30` | 0.23 | 0.18 | 21% | 27% |
| `wf-net-sharpe-exp-cap-pool-30` | 0.21 | 0.17 | 22% | 11% |
| `wf-net-sharpe-5y-cap-pool-30` (round 23) | 0.19 | 0.15 | 25% | 0% |
| `wf-persist-5y-cap-pool-30` | 0.17 | 0.13 | 23% | -10% |
| `wf-net-sharpe-5y-cap-pool-60` | 0.15 | 0.11 | 23% | -25% |
| `wf-growth-5y-cap-pool-30` | 0.04 | 0.02 | 49% | -100% |
| `static-50` (hindsight) | 0.34 | 0.27 | 28% | 100% |
| `all-rules` | 0.06 | -0.02 | 24% | |
| SPY | 0.02 | 0.02 | 87% | |

**What it means.**
- Discounting a Sharpe earned on few trading days (`shrunk`) is the best no-hindsight pick so far, but it closes only about a quarter of the gap to the hindsight pool, and it is the best of five tries on the same paths, so it is flattered by the choice.
- Rank consistency (`persist`) and a bigger pool (60) do worse than round 23: without hindsight, a wider or steadier net catches more noise, not more skill.
- The aggressive growth pool fails: chasing the trailing 5-year CAGR, even with a 35% drawdown filter, scored 0.04 with a 49% worst drawdown. Past growth on these paths does not carry into the next year.
- Every no-hindsight pool holds the 50 survivors only 1% to 3% of the time: the trailing window of one path cannot find the rules that 120 paths of out-of-sample testing found. The static survivor pool's edge is mostly that wider evidence, which a live portfolio would only have from long real history.
- All the pools still beat SPY and the all-rules average on Sharpe and drawdown on these synthetic paths.

## Round 25: a fresh-path confirmation of the walk-forward pools

**SYNTHETIC.** Nothing below is a result yet: the full fresh run has not been made. The
generator, the rules and every other lab output are unchanged from round 24.

**Why.** Round 24's best no-hindsight pool (`wf-shrunk-5y-cap-pool-30`, median held-year Sharpe
0.23 against round 23's 0.19) was the best of five pools tried on the same 50 paths (seeds 7001
and up) that round 23 reported on, so it is flattered by that choice. Round 25 replays the same
walk-forward machinery on paths no earlier run used and reads only checks fixed in code before
the first run.

**Command.** `bm-lab generate --walk-forward --fresh` (`wf_fresh`): 50 chained 20-year paths from
seed 31001 (`WF_FRESH_SEED`; a test checks the range against every earlier one), the same rules,
yearly refits and costs as `walkforward.md`. To keep it short it scores only the nine pools
(round 23's two, round 24's five, round 25's two), `static-50`, `static-top-10`, `all-rules`,
`hold-spy` and `hold-qqq`; no round-17 or round-18 top-k family and no consensus rule. It writes
`docs/lab/generated/walkforward_fresh.{csv,md}` and `docs/lab/report/gen_walkforward_fresh.svg`
(the 15th chart of `bm-lab report`), and leaves `walkforward.{csv,md}` alone. Each path takes
about 34 s on 4 threads, so the run takes about 28 minutes.

**Pre-registered checks** (written into the markdown before any number; median held-year Sharpe
at the engine's costs):
- (a) `wf-shrunk-5y-cap-pool-30` beats `wf-net-sharpe-5y-cap-pool-30`: holds if its median is
  higher and the 95% paired bootstrap interval (10,000 resamples of the paths) of the mean
  per-path difference is above zero.
- (b) Every no-hindsight pool except growth (eight pools) beats both `all-rules` and `hold-spy`.
- (c) `static-50`, picked with hindsight, still beats the best of the nine no-hindsight pools.

Each pool's paired margin against round 23's pool is reported too, as description, not as a check.

**Two follow-up pools** (in both the normal and the fresh run; constants fixed before their first
run). Both were chosen **after** seeing round 24, which is why they are judged on the fresh paths;
their rows in the next full `--walk-forward` run are flattered like round 24's best.
- `wf-combo-5y-cap-pool-30`: each rule's rank under `shrunk-5y-cap` and under
  `net-sharpe-exp-cap` (round 24's two best), averaged; only rules both rank; ties to the better
  shrunk rank. Top 30.
- `wf-shrunk60-5y-cap-pool-30`: the shrunk score with d / (d + 60) instead of d / (d + 20), to
  show how sensitive the shrunk result is to the shrink strength. Top 30.

**Status.** Tests check the seed range, the subset of methods, the rank averaging, the shrunk60
score against a hand computation, that both new pools pick from the past only, and that the fresh
markdown carries the three verdicts. 1-path and 2-path smoke runs (seeds 31001-31002, written to `/tmp`,
marked "Not the pre-registered run") work end to end and are not evidence; nothing was changed
after them. The full 50-path run is the next step.

**Results** (`bm-lab generate --walk-forward --fresh`, seeds 31001 to 31050, 50 SYNTHETIC paths no earlier run used, 1692 s; `docs/lab/generated/walkforward_fresh.md`). Median held-year Sharpe / at +10 bps / worst drawdown:

| pool | Sharpe | +10 bps | worst DD |
|---|---:|---:|---:|
| `wf-shrunk-5y-cap-pool-30` (round 24) | 0.27 | 0.23 | 19% |
| `wf-combo-5y-cap-pool-30` (round 25) | 0.27 | 0.23 | 20% |
| `wf-shrunk60-5y-cap-pool-30` (round 25) | 0.26 | 0.20 | 20% |
| `wf-net-sharpe-5y-cap-pool-30` (round 23) | 0.21 | 0.17 | 26% |
| `wf-growth-5y-cap-pool-30` (round 24) | 0.05 | 0.03 | 52% |
| `static-50` (hindsight) | 0.38 | 0.31 | 28% |
| `all-rules` | 0.13 | 0.04 | 29% |
| SPY | 0.07 | 0.07 | 82% |

The three checks, written in code before the run:
- (a) the shrunk pool beats round 23's pool: **holds**, +0.061 Sharpe per path (95% interval +0.037 to +0.085). Round 24's best pick was not just luck of the choice.
- (b) every pool but growth beats all rules and SPY: **holds** (the round-23 gross pool `wf-net-sharpe-pool-30` only ties all rules at two decimals, 0.13).
- (c) the hindsight pool still beats the best no-hindsight pool: **holds**, 0.38 against 0.27.

On the 50 original walk-forward paths the two follow-ups score 0.23 (combo, worst drawdown 19%) and 0.23 (shrunk60), the same as the shrunk pool. The shrink strength barely matters, and averaging the two best ranks gives the same Sharpe with a slightly smaller drawdown. The best pool to use without hindsight is now the shrunk or combo pool: about 0.27 Sharpe on fresh paths, against SPY's 0.07, with a fifth of SPY's worst drawdown, at a lower CAGR (+3% against +0%, synthetic).

## Day-trading check (synthetic)

**SYNTHETIC.** Generated minute bars built from generated daily paths, not market data. This
answers "if you day traded this logic, about 20 trades a day, how would the two blends do against
SPY?", not "what did they do". The Aggressive blend's 26.5% a year on real daily prices is a
different test.

**Command.** `bm-lab generate --intraday` (`intraday`): chained-regime worlds from seed 41001
(41001 to 41030 reserved; a test checks the range against every earlier one), the first 504
trading days after the warm-up. Each daily bar becomes 390 one-minute bars: 30% of the day's
variance is the overnight gap, the rest a Brownian bridge from the open to the close under a
U-shaped volatility profile, so the minutes close exactly on the daily close; funds share minute
shocks through their SPY and QQQ loadings, and the 2x/3x funds keep their daily reset. Every
survivor rule runs on the minutes through the normal engine, each minute a bar (so windows, weekly
checks and minimum holds count minutes), sold at the last minute's open every day and capped at
20 entries a day. Costs 0, 0.5, 1 and 2 bps per side, commission 0. Every setting is a const fixed
before the first run. It writes `docs/lab/generated/intraday.{csv,md}` and
`docs/lab/report/gen_intraday.svg` (not part of `bm-lab report`).

**Three changes before the full run, all reported in the markdown.** (1) The run uses **10 paths,
not the planned 30**: one path took 48 s on 4 cores, so 30 would have taken about 24 minutes, over
the 20-minute budget (`--intraday-seeds 30` runs all 30). (2) `gen_6318` (2x QQQ with a covered
call, survivor 44) is left out of every variant, so the Aggressive picks from 49 rules. The engine
prices options by calendar days, and on the minute calendar a minute is a day, so its "30-day"
call expired in about 21 minutes and collected a month's premium each time. A one-path smoke run
showed it at 257 times its money and the Aggressive at +70% a year, an artifact, not a result.
(3) The same smoke run had `^VIX`/`^VIX3M` drawn in a straight line toward the day's close, which
leaks the close to the VIX-term filter. They now hold the prior close until the last minute. The
Workhorse (survivors 1 to 30) is unaffected by (2).

**Rules trade about 6 times a day, not 20.** At 0 bps the Workhorse's sleeves averaged 5.9 round
trips a day (178 for the whole 30-sleeve blend), under the pre-declared trigger of 10. So the
faster variant ran too: every window divided by 5, 7.2 a day. The Aggressive's held sleeves made
7.1 (9.9 with windows / 5). The 20 cap binds only for the busiest rules.

**Results** (10 paths, 459 s; medians over paths, worst drawdown over all paths, on daily closes):

| | cost/side | CAGR | Sharpe | worst DD | trips/sleeve/day | $100k after 2 yrs |
|---|---:|---:|---:|---:|---:|---:|
| SPY held | one buy | -2.1% | -0.10 | 69% | 0 | $96k |
| SPY day-traded | 0 / 0.5 / 1 / 2 bps | -5.1% / -7.4% / -9.7% / -14.2% | -0.32 / -0.47 / -0.62 / -0.88 | 58-64% | 1 | $90k / $86k / $82k / $74k |
| Workhorse, day-traded | 0 bps | -1.5% | -0.13 | 49% | 5.9 | $97k |
| | 0.5 bps | -16.2% | -1.13 | 54% | 5.9 | $70k |
| | 1 bps | -27.7% | -2.10 | 64% | 5.9 | $52k |
| | 2 bps | -47.4% | -4.02 | 78% | 5.9 | $28k |
| Workhorse, daily bars (reference) | 0 to 2 bps | 1.2% to 1.1% | 0.13 to 0.12 | 15% | 0.02 | $102k |
| Aggressive, day-traded | 0 bps | 2.6% | 0.15 | 58% | 7.1 | $105k |
| | 0.5 bps | -16.0% | -0.81 | 64% | 6.4 | $71k |
| | 1 bps | -29.1% | -1.56 | 69% | 6.0 | $50k |
| | 2 bps | -45.6% | -2.76 | 76% | 5.4 | $30k |
| Aggressive, daily bars (reference) | 0 / 2 bps | 0.7% / -1.7% | 0.02 / -0.17 | 20-22% | 0.01 | $101k / $97k |

The faster variant (windows / 5) did no better: Workhorse -3.6% at 0 bps and -53.5% at 2 bps, and
Aggressive 0.2% at 0 bps and -33.5% at 2 bps.

**Reading.** Before costs, day-trading either blend lands about where SPY does on these paths (the
Workhorse $97k and the Aggressive $105k against SPY held at $96k, median). Its drawdowns are three
times those of the same blends on daily bars (49-58% vs 15-20%). With costs it falls apart: half a basis point per side already costs the Workhorse 14.6 points of
CAGR a year (46.7 at 2 bps). At 1 bps both blends lose 28 to 29% a year and end near $50k. On daily
bars the same blends trade once every 50 to 100 days per sleeve,
and their cost drag is 0.1% (Workhorse) to 2.3% (Aggressive) a year even at 2 bps. The rules were
built for days-to-weeks holds. On minute bars their signals are noise, their vol-target and ATR
sizing go to full weight (minute volatility annualised as daily is under 1%), and the edge, if
any, is far smaller than the spread. Caveats: the minute paths have no intraday momentum, mean
reversion, news or volume of their own, so real minute bars could be better or worse. 10 paths of
2 years is a small sample, and SPY's own median here is negative.
