# Backtest accuracy review: what inflates beefmaster's results, and how to fix it

> Web and code survey from 16 December 2026, written ahead of pull requests 17 to 21. It is not a lab round: no strategy was run for it. Facts from vendor pages and papers are as those sources stated them, and prices and limits may have changed since.

Reviewed 16 December 2026 against `main` at `013b856` (the `claude/volume-fills` merge). I only read code and did web research. Nothing in the repo was changed. Square-root market impact is in the open `claude/volume-fills` PR, so I count it as covered and leave it out.

Files read: `crates/bm-backtest/src/{engine,types,metrics,walkforward,robust,stats,optmodel,risk,analytics,montecarlo}.rs`; `crates/bm-lab/src/{universe,generated,generated_holdout,generated_wf,stress,zoo,target}.rs` (headers and the statistics functions); `docs/STRATEGY-LAB.md` (Read this first, Method, Caveats, What failed).

---

## 0. Summary: ranked by how much each problem likely inflates results

| # | Problem | Handled now? | Likely inflation | Fix size |
|---|---|---|---|---|
| 1 | Multiple testing across thousands of rules, 26 rounds, and app sweeps | Partly. The lab computes a DSR (`bm-lab/src/zoo.rs::dsr`, `generated.rs::Moments::dsr`). The app does not: `robust.rs::sweep` reports the raw best cell and `walk_forward_run` reports the stitched pick with no deflation. There is no PBO, SPA or FDR, and N is counted per study rather than across rounds. | Very large for any "best of" list. With N = 5,243 rules over 20 years, a skill-less best rule shows an annual Sharpe of about **0.8 by luck alone**. | Medium: one new module plus wiring |
| 2 | Survivorship and hindsight universes (today's tickers; highvol picked by the last 60 sessions' volume) | Flagged in docs only. The engine can't represent a symbol that lists or delists mid-run: `Market::build` intersects the calendars. | Very large on single-stock universes (tech B&H 34%/yr, Sharpe 1.04, picked in hindsight). Biggest for long-only, buy-the-dip and momentum rules. Near zero on index ETFs. | Large: data source, engine calendar, universe rules |
| 3 | Regime and generator dependence of the synthetic screen (Gaussian phases, phase moves pinned, no gaps or jumps; levered funds financed at the bill rate) | Partly. Holdouts, fresh seeds and chained regimes exist, but every path comes from one family of generators. | Large for levered and trend rules: no one-day -20% index shock ever hits a 3x fund, and trends are built into each phase. | Medium |
| 4 | Option pricing model (built-in 1.1x realised-vol premium, realised vol lagging implied vol in crashes, q = 1.5% on a total-return underlying, fixed-fraction spreads) | Flagged as † "hypothesis". One validation exists (ATM put-write vs `^PUT`). | Medium to large on every † row. Most is in put-writing and short premium on non-SPY names. | Medium |
| 5 | Sharpe inference (no standard error, no test against B&H, iid bootstraps, sqrt(252) annualising under autocorrelation) | Partly. The lab has PSR and an iid bootstrap of yearly returns. The app has none. | Doesn't inflate the point estimate. It inflates confidence: "beats B&H on 24 of 37" sits mostly inside noise. | Small |
| 6 | Cash yield (`^IRX` is a discount rate; cash earns the full bill rate; a flat 2% default) | Uses `^IRX` (`optmodel.rs::Market::rate`, accrued in `engine.rs::execute`). | Small on Sharpe. On the CAGR of low-exposure rules it is about (bill rate - broker sweep) x (1 - exposure): up to about 2 to 3%/yr in 2023-24, and about 2%/yr in 2009-15 if `^IRX` is missing. | Small |
| 7 | Adjusted-price level effects (strike grid, $15 floor, grid widths from the full-history median price) | Flagged (caveat 7). `robust.rs::median_price` uses the whole history. | Small, plus a mild look-ahead in grid construction. | Small |
| 8 | Fill timing and gaps | Mostly handled: signals at close i, fills at the open of i+1 (`engine.rs::execute`, `Sim::fill`); stops test the close and fill at the next open, so a gap is paid (`risk.rs::Guard::check_stops`). | Small on real data. The synthetic opens move only 30% of the day's return (`stress.rs`), so gaps are understated there (see #3). | Small |
| 9 | Margin and short borrow | Not applicable: long-only, no margin (`Sim::rebalance` scales buys to cash; `cover_cash`). Synthetic levered funds pay fee + (k-1) x bill (`stress.rs::lever`) with no swap spread. | Small: a few tenths of a percent a year on synthetic 3x funds. | Small |
| 10 | Walk-forward details (no switching cost at fold edges, no embargo) | Documented in notes. | Small. | Small |

The **top five fixes**, in order, are in section 11 at the end.

---

## 1. Multiple testing across thousands of rules (largest problem)

### What the code does now

- **App (`bm-backtest`)**
  - `robust.rs::sweep` runs up to 400 cells and returns `best` as the raw maximum of the metric. There is no trial count in the metric and no deflation.
  - `robust.rs::walk_forward_run` picks the best of up to 600 configs per fold. That is honest out-of-sample per fold, but the result carries no PSR, DSR or PBO. The only overfitting readouts are `efficiency` (mean OOS score over mean IS score) and fold hit rates.
  - `metrics.rs::compute` and `stats.rs::stats` return a Sharpe with no standard error.
- **Lab (`bm-lab`)**
  - `zoo.rs::psr`, `zoo.rs::expected_max_sharpe` and `zoo.rs::dsr` implement Bailey and López de Prado correctly: the moments use the population sd for skew and kurtosis, and the denominator is `1 - skew*SR + (kurt-1)/4*SR^2`. `target.rs::deflated_sharpe` and `generated.rs::Moments::dsr` are the same formula.
  - `generated.rs` uses N = every generated rule (5,243) and V = the variance of per-day out-of-sample Sharpe across rules (`sr_variance`).
  - Survivors are chosen partly **on the out-of-sample half**:
    - `finalists()` takes the in-sample top n and the out-of-sample top n.
    - `survivors()` needs OOS Sharpe > 0 and above SPY.
    - So the screen's "OOS" numbers for survivors are in-sample for the selection. The code says so in `generated.md` (line ~969), and the holdouts exist to correct for it.
- **Gaps**
  - N is per study. It doesn't add up the trials across the 26 rounds and the redesigns between them (garden of forking paths).
  - There is no PBO (CSCV), no White Reality Check or Hansen SPA for "the best rule beats buy-and-hold", and no FDR control for lists of survivors.
  - The bootstraps (`zoo.rs::bootstrap_draws`, `montecarlo.rs`) resample iid. That destroys serial dependence, so the intervals come out too narrow for trend and volatility-clustered series.

### How much it matters

Expected maximum Sharpe of N skill-less strategies (Bailey and López de Prado 2014). The annual Sharpe sd across trials is set to its pure-noise level: 1/sqrt(years), so 0.22 for 20 years and 0.32 for 10 years.

| N trials | factor (1-g)Z(1-1/N) + g Z(1-1/(Ne)) | E[max SR], 20 y | E[max SR], 10 y |
|---|---|---|---|
| 37 (one strategy over the lab's symbols) | 2.16 | 0.47 | 0.69 |
| 600 (app walk-forward limit) | 3.11 | 0.68 | 0.99 |
| 5,243 (generated rules) | 3.70 | 0.81 | 1.18 |
| 121,000 (round-one lab backtests) | 4.43 | 0.98 | 1.42 |

So a "best pair" with an OOS Sharpe of 0.9 over 20 years is what luck alone delivers. The headline "best strategy/symbol pairs" tables and the 50 survivors are exactly this kind of maximum. The lab's own finding 4 (grid search adds nothing OOS; IS-to-OOS fold Sharpe drops like rsi2 1.03 to 0.31) is the symptom.

### Fixes, with formulas

All of these run on what the code already builds: a T x N matrix of daily returns. That is `walkforward::Curve.r` for the app's walk-forward and the per-rule curves in `generated*.rs`.

**(a) Probabilistic and Deflated Sharpe in the app.** Port `zoo.rs::{moments, psr, expected_max_sharpe, dsr}` into `bm-backtest/src/stats.rs`. Return the results with `Metrics` and with `WalkForwardResult` and `SweepResult`.

- Per-period estimate: SR = mean(excess) / sd(excess).
- Skew g3 and non-excess kurtosis g4 use the population sd.
- PSR(SR*) = Phi( (SR - SR*) * sqrt(T - 1) / sqrt(1 - g3*SR + (g4 - 1)/4 * SR^2) ).
- Expected maximum under the null: SR0 = sqrt(V) * [ (1 - g) Z(1 - 1/N) + g Z(1 - 1/(N e)) ], where g = 0.5772 (Euler-Mascheroni), Z is the inverse standard normal CDF and V is the variance of the trials' per-period Sharpe estimates.
- DSR = PSR(SR0). Pass at DSR >= 0.95.
- For a sweep, N = cells run. For a walk-forward, N = configs.
- Source: Bailey and López de Prado (2014), "The Deflated Sharpe Ratio", *J. Portfolio Management* 40(5) ([SSRN 2460551](https://papers.ssrn.com/abstract=2460551), [PDF](https://escholarship.org/content/qt95t7k79q/qt95t7k79q.pdf)); PSR from Bailey and López de Prado (2012).

**(b) A cumulative trial ledger.** Add a persisted ledger, for example `docs/lab/trials.csv`: one row per study with the date, family (catalog strategy or generator), number of configs or rules, and data source (real or synthetic). Feed DSR with N = the cumulative trials **of that family on that data**, not the current study's count.

- Correlated trials overstate the effective N. López de Prado (2019, "A Data Science Solution to the Multiple-Testing Crisis") clusters the trials' return correlation matrix and uses the number of clusters as N, with V taken across the cluster representatives.
- Report both: raw cumulative N, which is conservative, and the clustered effective N.

**(c) Probability of Backtest Overfitting via CSCV.** New module `bm-backtest/src/overfit.rs`, called from `walk_forward_run` and from the lab's generated studies. Steps, following Bailey, Borwein, López de Prado and Zhu:

1. Build M, a T x N matrix of daily returns (rows aligned).
2. Cut it by rows into S equal blocks. Default S = 16, which gives C(16,8) = 12,870 combinations.
3. For each combination c of S/2 blocks: the in-sample set J is those blocks and the test set J' is the rest. Score every config on J (Sharpe), and let n* be the best.
4. Let w_c = rank of n* on J' / (N + 1), and lambda_c = ln( w_c / (1 - w_c) ).
5. PBO = (number of c with lambda_c <= 0) / C(S, S/2).
6. Also report the slope of OOS Sharpe regressed on IS Sharpe across c (performance degradation) and P(OOS Sharpe of n* < 0).

Cost: precompute the per-block sum and sum of squares per config (an S x N table). Each combination then needs 8 block-adds per config. That is about 12,870 x 600 x 8 adds for the app, which is trivial.

Source: *J. Computational Finance* 20(4), 2017, doi:10.21314/jcf.2016.322 ([SSRN 2326253](https://papers.ssrn.com/abstract=2326253), [PDF](https://escholarship.org/content/qt4w1110bb/qt4w1110bb.pdf)).

**(d) White's Reality Check and Hansen's SPA** for "the best of K rules beats the benchmark". Let d_k,t be rule k's daily excess return over the benchmark (B&H or 1/N) on the same days, and d̄_k its mean over T days.

- **White (2000).** Statistic V = max_k sqrt(T) d̄_k.
  - Draw B = 2,000 stationary-bootstrap resamples (Politis and Romano 1994). Mean block length is about T^(1/3), or the Politis and White (2004) automatic choice.
  - For each resample b: V*_b = max_k sqrt(T) (d̄*_k,b - d̄_k).
  - p = #{V*_b >= V} / B.
- **Hansen (2005) SPA**, which loses less power to useless rules.
  - Studentize: T_SPA = max(0, max_k sqrt(T) d̄_k / w_k), with w_k from the bootstrap.
  - Recenter only the rules that aren't clearly bad: g_k = d̄_k * 1{ sqrt(T) d̄_k / w_k <= -sqrt(2 ln ln T) }.
  - Bootstrap statistic: T*_b = max(0, max_k sqrt(T) (d̄*_k,b - g_k) / w_k).
  - p = share of T*_b >= T_SPA.
- **Romano and Wolf (2005) StepM** turns this into the set of rules that individually beat the benchmark with familywise error control.

Where to add it: `bm-backtest/src/stats.rs` (the bootstrap) and a lab report column. It replaces the bare "beats B&H on k of 37" counts and the iid bootstraps.

Sources: White (2000), *Econometrica* 68(5); Hansen (2005), *J. Business and Economic Statistics* 23(4); Romano and Wolf (2005), *Econometrica* 73(4) ([Econometric Society](https://www.econometricsociety.org/publications/econometrica/browse/2005/07/01/stepwise-multiple-testing-formalized-data-snooping)); a teaching summary is [Sheppard's AFE notes](https://bashtage.github.io/kevinsheppard.com/files/teaching/mfe/advanced-econometrics/AFE_Week_4_handout.pdf).

**(e) False discovery rate for survivor lists.** Give each rule a one-sided p-value from its OOS Sharpe. The PSR against 0 gives p_k = 1 - PSR_k(0); the stationary bootstrap is the alternative. Then apply:

- **Benjamini-Hochberg:** sort p_(1) <= ... <= p_(m) and keep the k smallest, where k = max{ i : p_(i) <= i q / m }, with q = 0.05 or 0.10.
- **Benjamini-Yekutieli:** the rules' returns are positively dependent and the dependence isn't PRDS-provable, so use q / c(m), where c(m) = sum_{i=1..m} 1/i. For m = 5,243, c(m) is about 9.14.
- **Familywise alternatives:** Bonferroni (p <= alpha/m) or Holm.
- **Harvey, Liu and Zhu (2016):** their practical rule is t > 3.0 for a new factor. The **haircut Sharpe** (Harvey and Liu 2015, "Backtesting", *JPM*) converts the adjusted p back:
  - single-test t = SR_annual * sqrt(years);
  - p = 2(1 - Phi(t));
  - p_adj from Bonferroni, Holm or BHY;
  - t_adj = Z(1 - p_adj/2);
  - SR_haircut = t_adj / sqrt(years).

Put the survivors' haircut Sharpe in `survivors.csv`.

Sources: [Harvey, Liu and Zhu, RFS 29(1) 2016](https://ideas.repec.org/a/oup/rfinst/v29y2016i1p5-68..html); [Harvey and Liu, "Backtesting"](https://people.duke.edu/~charvey/Research/Published_Papers/P120_Backtesting.PDF).

**(f) Don't select on the reported half.** In `generated.rs::finalists`, drop the "out-of-sample top n" branch. Alternatively, split three ways: screen, select and report. Then survivors' reported numbers are never the ones they were picked on. The holdout modules (`generated_holdout.rs`, `wf_fresh.rs`) already follow this rule, so the fix is to make the headline tables read from them.

---

## 2. Survivorship and point-in-time universes

### What the code does now

- Universes are hard-coded lists of today's listed names (`bm-lab/src/universe.rs`: TECH, HIGHRISK, BIOTECH, and LARGECAP, which is documented as "Today's survivors").
- `HIGHVOL_POOL` is ranked by "mean close x volume over the last 60 sessions". That is a look-ahead into the whole backtest.
- `engine.rs::Market::build` sets the calendar to the **intersection** of every symbol's timestamps. A basket therefore starts when its youngest member listed, and no member can list or delist mid-run. The engine can't represent a point-in-time universe even when given one.
- The docs flag this (STRATEGY-LAB caveat 1), and LARGECAP's 1/N null shares the bias.

### How much it matters

- Equal-weight B&H of the 10 mega-caps shows 34%/yr at Sharpe 1.04 over 2017-2026 (lab caveat 1). The cause is selection, not strategy.
- The bias falls unevenly:
  - **Dip-buying and mean-reversion** rules (rsi2, bollinger, ibs) are flattered most. A survivor's dips always recovered.
  - **Long-only momentum and 52-week-high** rules hold the eventual winners.
  - **Trend filters' relative value is understated.** On names that died, a trend exit would have avoided the -100%, and those names are absent.
- Delisting returns matter where they're missing. Shumway (1997, *JF* 52(1)) found delisting returns for performance-related delistings are badly missing from CRSP and estimated about -30% for them ([IDEAS](https://ideas.repec.org/a/bla/jfinan/v52y1997i1p327-40.html)). Shumway and Warther (1999, *JF* 54(6)) showed the Nasdaq size effect largely disappears once these are filled in.
- Relative claims against a same-universe null (strategy vs 1/N of the same names) are less biased than absolute ones, but not unbiased, for the reasons above.

### Fixes

1. **Engine: union calendar with listing masks.** In `Market::build`, replace the intersection with the union of dates. Each `Series` gets a `listed: Vec<bool>`, with NaN prices off-listing.
   - `BarContext::bars` and `symbols()` show only symbols listed at bar i.
   - At delisting, force a sale at the last price times (1 + delisting return). Use the vendor's delisting return if present, else -30% for a performance delisting (Shumway) and 0 for a merger.
   - The benchmark and `holdings_curve` follow the same masks.
   - Size: large. It touches `Market`, `Sim::rebalance`, `cover_cash`, `hold_curve` and every basket strategy's loops.
2. **Point-in-time universe rules instead of lists.** Example: "top 50 US common stocks by trailing 60-day median dollar volume, reconstituted monthly, using data up to the reconstitution date". `HIGHVOL_N` becomes a per-date rank, not a 2026 rank.
3. **Data.** The free Yahoo path can't do this: delisted tickers are gone. Survivorship-free daily sources:
   - [Norgate Data](https://norgatedata.com/) (sold as "survivorship bias-free", with historical index constituents);
   - EODHD's delisted-companies data ([EODHD](https://eodhd.com/financial-academy/financial-faq/survivorship-bias-free-financial-analysis));
   - Sharadar via Nasdaq Data Link;
   - CRSP via WRDS (academic);
   - Siblis Research for historical index-constituent changes ([Siblis](https://siblisresearch.com/data/historical-component-changes/)).
   - These are paid. Until one is wired in, **restrict any absolute-return claim to index and sector ETFs** and label every single-stock table "survivor universe: upper bound".
4. **Cheap interim check (small change).** Add a "random-listing control": rerun single-stock rules on a random draw of the HIGHVOL_POOL names as they stood in 2005 (membership chosen by 2005 volume, from data available then). Report the gap to the hindsight universe as a measured survivorship premium.

---

## 3. Lookahead: signals, adjusted prices, dividends

### What the code does now (mostly clean)

- **Signals.** `BarContext::bars` slices `..=self.i`, so strategies can't see the future. Orders queued at close i fill at the open of i+1 (`execute` loop: `pending` from bar i is filled at i+1).
- **Vol targeting and stops.** `Guard::realised_vol` and `check_stops` use closes up to i. `impact_inputs` uses bars strictly before i. Option fills use `atm_vol(i-1)` and `rate(i-1)` with the open of i.
- **Calendar knowledge.**
  - `rebalance_due` (Weekly) reads `day[i+1]`, the next bar's date.
  - `is_month_end`, `days_left_in_month` and `last_of_month` use the full calendar.
  - This is calendar knowledge (holidays are scheduled), not price look-ahead. It is acceptable, except that a data gap can make a non-month-end bar look like one. Minor.
- **Adjusted prices.** `adjusted()` scales O/H/L by adj_close/close.
  - Back-adjustment is multiplicative, so returns are exact and no return is known early.
  - The *levels* of old bars do depend on dividends paid later. That only matters where code compares a price level with a fixed number:
    - the $15 options floor;
    - `round_strike` ($0.50 steps under $25, $1 above);
    - spread widths scaled by `robust.rs::median_price`, the **full-history** median (a genuine look-ahead, small).
  - Yahoo's `close` is split-adjusted but not dividend-adjusted, so the code already has a split-only series to work with.

### Dividends and options (an inconsistency that flatters put-writing)

- `optmodel.rs` prices every option with `DIV_YIELD = 0.015`, so the forward is S e^((r - q) t). The underlying path, though, is the **total-return** adjusted close: it never drops on ex-dividend dates. So:
  - A short put collects a premium that includes the expected dividend drops, then settles against a path that never makes them.
  - A short call is charged for a dividend drop that never comes.
- First-order size of the error per year of notional: about q x |delta|.
  - ATM 30-day put-writing (delta about 0.5) at q = 1.5%: about +0.75%/yr of notional.
  - 15-delta: about +0.2%/yr.
  - The ATM put-write's excess return over bills is only a few percent a year, so this is material. Finding 9's match to `^PUT` may partly be offsetting errors.
- The fixed 1.5% is also wrong per symbol: about 0% for TSLA or NVDA, about 3% for XLU.

### Fixes (small to medium)

- **Two series per symbol** in `engine.rs::Series`:
  - `c` (total-return adjusted) for stock P&L and signals, as now;
  - `px` (split-only `close`) for option pricing, strike selection, settlement (`settle`, `deliver`, `combo_value`), the $15 floor and strike rounding.
  - Map back and forth with the per-bar factor f_i = adj_close / close.
- **Point-in-time dividend yield:** q_i = trailing 252-bar sum of implied cash dividends / px_i. The implied dividend on an ex-date is about px_{i-1} (1 - f_{i-1}/f_i), with stray split noise filtered out. Use q_i in `skew_vol` and `input()` instead of `DIV_YIELD`.
- **Grid widths:** use the in-sample window's median, or widths as a share of spot as round three already does. In `robust.rs::walk_forward_run`, pass the first fold's in-sample window to `median_price`.

---

## 4. Regime dependence and the synthetic screen

### What the code does now

- **Real data** is one path, 2005-2026 out-of-sample (caveat 3). It contains two large bull markets, one with a 2008-style crisis, 2020 and 2022.
- **Generated rules are screened on synthetic paths only** (`generated.rs` header). Those paths are built by `stress.rs`:
  - a five-factor Gaussian model in which **each phase's total move is pinned** ("draws demeaned, then the phase's target is spread evenly"), which builds trend persistence into every phase;
  - returns that are "normal within a phase (no overnight gaps or fat-tailed days)" (`stress.rs` notes, line ~1777);
  - opens set to `prev * exp(0.3*ret + 0.2*sd*z)`, so the overnight move is 30% of the day's return;
  - levered funds built as k x the index's daily return, less 0.95% and (k-1) x bill (`stress.rs::lever`).
- Holdouts with fresh shapes and seeds exist (`generated_holdout.rs`, `wf_fresh.rs`), which is good practice. They come from the same generator family, though, so they test robustness to the seed, not to the model.

### How much it matters

- **Levered rules.** The real one-day tails that kill 3x funds never occur on these paths: 19 Oct 1987 (S&P -20.5%), 16 Mar 2020 (S&P -12%, Nasdaq-100 about -12%). The 75% blow-up threshold (`BLOWUP_DD`) is then reachable only by slow grinds that trend filters dodge by construction.
- **Trend and momentum rules** benefit from the pinned phase drift.
- **Step-aside crash tests** without overnight gaps flatter exits that act at the next open.

### Fixes

1. **Fat tails, clustering and gaps in the generator** (`stress.rs`, medium change):
   - Replace `rng.normal()` with a standardized Student-t, nu about 4 (scaled by sqrt((nu-2)/nu)).
   - Add GARCH(1,1) within phases: sigma²_t = w + a e²_{t-1} + b sigma²_{t-1}, with a about 0.08 and b about 0.9, scaled to keep the phase's target vol.
   - Add a compound Poisson jump term in the overnight part, for example intensity 2 per year with jump size N(-4%, 3%), more in crash phases.
   - Let the overnight share of variance be about 50% in stress phases instead of a fixed 0.3 of the return.
   - Keep the pinned phase total if wanted, but **also run unpinned paths**: drift only, with the realised move left free.
2. **A third data source: block bootstrap of real history.**
   - Stationary bootstrap (Politis and Romano 1994) of the joint daily return vector of the real ETFs, mean block about 20 to 60 days. This keeps cross-asset correlation, volatility clustering and real gap days.
   - Rescale drift to test regime sensitivity ("same shocks, 0% equity premium").
   - This removes the author-designed-shape problem.
3. **Real-history levered proxies.** Simulate TQQQ, QLD, UPRO and SOXL from real QQQ, SPY and SOXX **back to 1999 or 2000**. Run the survivors and the consensus rules on 2000-2002 (Nasdaq-100 -83%) and 2008. Apply the same `lever()` with a financing spread: daily cost = (fee + (k-1)(bill + s)) / 252, s about 0.3 to 1.0% (swap spread; see #9). Small change: the code exists in `stress.rs::lever`, only the input changes.
4. **Regime-conditional reporting** for every real-data row: Sharpe and CAGR by
   - VIX tercile;
   - 200-day trend up or down;
   - rate regime (`^IRX` rising or falling);
   - decade.
   A rule whose edge lives in one cell is regime-dependent, not robust.

---

## 5. Option pricing caveats

### What the code does now (`optmodel.rs`)

- **ATM vol** = 0.9 x `^VIX` for SPY, else **1.1 x 20-day realised vol**. That builds a fixed volatility risk premium into every non-SPY name. The docs say so.
- **Smile:** a quadratic smile clamped at ±3 standardised units and scaled by min(1, ATM/20%).
- **Model:** European Black-Scholes-Merton, constant q = 1.5%.
- **Spreads:** half-spread = max($0.025, pct x mid) with a fixed pct per tier (`Sim::half_spread`).
- **Settlement:**
  - cash at intrinsic, except `open_combo_physical`;
  - on the first bar on or after the Friday (`settle`), so a Good Friday expiry settles at Monday's close;
  - no early assignment, which matters for short calls before ex-dividend dates and deep ITM puts.
- **Validation:** an ATM 30-DTE put-write vs Cboe `^PUT` (finding 9) matches CAGR and Sharpe, but the model's vol is lower (13.1% vs 15.6%).

### Biases, largest first

1. **Built-in VRP on non-SPY names (1.1x RV).** Every short-premium result on 35 of 36 symbols is partly an assumption.
   - The realised VRP varies a lot by name and regime. It goes negative into crashes, when implied vol lags the realised spike only if implied vol is already high.
   - The model has no way for IV to be *below* RV.
2. **Realised vol lags implied vol at crash onset.** Twenty-day RV takes weeks to catch up to a VIX jump (Feb 2018, Mar 2020). On non-SPY names the model marks short options too cheaply exactly when a strategy would close or roll them, which understates losses. Long-vol and protective-put results are understated by the same mechanism, which is consistent with the lab finding they are "dead weight".
3. **The dividend mismatch** in section 3 flatters put-writing.
4. **Spreads widen in stress.** Real option spreads widen with VIX and with distance from the money. A fixed share of mid understates exit costs in exactly the days stop-outs happen. The lab already noted that deep-ITM closes pay more.
5. **Static skew.** The real put skew steepens after selloffs, and short-dated skew moves. The 15-delta premium is mis-stated with time-varying sign. The smile also isn't butterfly-convex beyond 3 sd, which the docs note.
6. **American exercise and assignment.** Early assignment of short calls the day before ex-dividend, and of deep ITM short puts, isn't modelled. The effect is small for the strategies here, but it is real for covered calls on high-yield names.

### Fixes

- **Per-symbol implied vol without a fixed premium** (`optmodel.rs::Market::atm_vol`, small to medium):
  - For QQQ, IWM and DIA use Cboe's `^VXN`, `^RVX` and `^VXD` when supplied (same 0.9 factor as SPY).
  - For stocks, use IV_i = VIX_i x median over the trailing 252 bars of (RV20_sym / RV20_SPY). It jumps the same day VIX does and has no built-in premium beyond VIX's own.
  - Make `RV_MULT` a request parameter. Report every † row at 0.9, 1.0, 1.1 and 1.2, so the reader sees how much the result is the assumption.
- **Spread model:** half_spread = max(floor, pct x mid x (VIX_t / 20)^0.5 x (1 + |x|/2)), where x is the standardised moneyness already computed in `skew_vol`. The exponent and slope are assumptions; calibrate them once against a small real sample.
- **Validate each structure against Cboe benchmark indices** (free daily index levels, the same idea as `index_check.md`): `^BXM` and `^BXMD` (covered call), `^PUT` and `^PUTY` (put-write), `^CNDR` (iron condor), `^BFLY` (iron butterfly), `^CLL` (collar), `^PPUT` (protective put), `^PUTR` (Russell put-write). Index list: [Cboe Strategy Benchmarks](https://www.cboe.com/us/indices/benchmark_indices/). Each catalog structure gets a model-vs-index row with CAGR, vol, Sharpe and max drawdown before any † result is quoted.
- **Real chains, eventually:**
  - [ORATS](https://orats.com/university/historical-data): near-EOD full chains, Greeks and IVs for about 6,000 symbols since 2007;
  - OptionMetrics IvyDB via WRDS (since 1996);
  - Cboe DataShop / Hanweck;
  - [Massive (formerly Polygon) options](https://massive.com/docs/rest/options/overview);
  - [Databento OPRA](https://databento.com/options).
  - Alpaca, the app's own broker, has historical option data **only since February 2024** ([Alpaca docs](https://docs.alpaca.markets/us/docs/historical-option-data)): enough to calibrate spreads and IV-to-RV ratios, not enough to backtest.
- **Expiry:** settle on the last trading day on or before the Friday, not the first bar after.

---

## 6. Sharpe annualisation and its standard error

### What the code does now

- `metrics.rs::compute` and `stats.rs::stats`: Sharpe = mean(r - rf/252) / sd_sample x sqrt(252), on per-bar returns, with rf taken from the prior bar's yield. Sortino uses the downside deviation of excess returns over all days. CAGR is over calendar days.
- This is the standard definition and it's implemented correctly. There is no standard error, no autocorrelation adjustment and no test of the difference against the benchmark.

### Formulas to add (`stats.rs`, small change)

Let SR be the per-period Sharpe, g3 the skew and g4 the non-excess kurtosis of the excess returns, with T periods.

- **Standard error.** Var(SR) is about (1 - g3·SR + (g4 - 1)/4 · SR²) / (T - 1) (Mertens 2002; Opdyke 2007). For iid normal returns this reduces to (1 + SR²/2)/T (Lo 2002). Annual SE = sqrt(252) x per-period SE.
  - Annual SR 0.5 over 20 years: **SE about 0.22**.
  - Over 10 years: about 0.32.
  - Annual SR 1.0 over 5 years: about 0.45.
  - So most of the lab's Sharpe differences (for example vol_target 0.55 vs B&H 0.57) can't be told apart.
- **Autocorrelation (Lo 2002, *FAJ* 58(4)).** SR_annual = eta(q) · SR_period, where eta(q) = q / sqrt( q + 2 · sum_{k=1}^{q-1} (q - k) rho_k ) and q = 252.
  - With rho_1 = 0.1 and the other lags 0: eta = 14.5 vs sqrt(252) = 15.9, so plain annualising **overstates the annual Sharpe by about 9%**.
  - Trend rules and smoothed option marks tend to have positive rho.
  - Report the Lo-adjusted figure beside the plain one, estimating rho_k with a Newey-West truncation of about 10 lags.
  - Source: [Lo 2002](https://ideas.repec.org/a/taf/ufajxx/v58y2002i4p36-52.html).
- **Testing a Sharpe against the benchmark** (both curves are already in every `BacktestResult`):
  - Jobson-Korkie with the Memmel (2003) correction, for iid normal returns: z = (SR_a - SR_b) / sqrt(theta / T), theta = 2 - 2 rho + ½ (SR_a² + SR_b² - 2 SR_a SR_b rho²), where rho is the return correlation.
    - Example: with rho = 0.9, the per-period SE of the difference is about sqrt(0.2/5040), about 0.1 annualised, over 20 years.
  - Better, Ledoit and Wolf (2008), *J. Empirical Finance* 15(5): a HAC or studentized circular-block bootstrap test that is valid under fat tails and serial dependence ([paper](https://uzh.ch/cmsssl/econ/dam/jcr:ffffffff-935a-b0d6-0000-00007214c2bc/jef_2008pdf.pdf)).
  - Use it in the lab's "beats B&H" columns, and use SPA when it is the best of many (section 1d).
- **Bootstraps.** Replace iid resampling in `zoo.rs::bootstrap_draws` and `montecarlo.rs` (the Daily mode) with a stationary bootstrap, geometric block lengths with mean L. Daily: L about T^(1/3), about 17 days for 20 years. Yearly: fall back to iid. The module docs already admit that iid "destroys serial dependence".

---

## 7. Cash yield, margin and short borrow

### What the code does now

- **Accrual.** Cash accrues `cash *= 1 + rate(i-1)/252` per bar (`engine.rs::execute`), with `rate` = `^IRX`/100 clamped to 0..25%, or **2% when `^IRX` is absent** (`optmodel.rs::DEFAULT_RATE`). That case gets a note.
- **Sharpe consistency.** The same rate is the Sharpe's risk-free rate, so cash itself adds zero excess return. Sharpe is consistent, CAGR is not.
- **Discount rate.** `^IRX` is the 13-week bill **discount** rate, not a yield. The bond-equivalent yield is BEY = 365 d / (360 - 91 d). At d = 5%, BEY = 5.13%, so cash and rf are understated by about 13 bp. Negligible, but easy to correct. ([TreasuryDirect](https://www.treasurydirect.gov/instit/annceresult/press/preanre/2004/ofcalc6decbill.pdf), [MathWorks tbilldisc2yield](https://www.mathworks.com/help/finance/tbilldisc2yield.html))
- **Broker sweep.** A real broker's sweep often pays far below bills. The gap times the time in cash inflates the CAGR, and the excess return versus a cash-realistic benchmark, of low-exposure rules: donchian, rsi2, the generated rules' cash legs, and the "pool's idle cash" round 23.
  - Example: bill 5%, sweep 0.5%, 60% in cash gives about +2.7%/yr of CAGR that isn't available.
  - If `^IRX` is missing over 2009-2015 (bills about 0.05%), the 2% default adds about 2%/yr of CAGR to a strategy that is mostly in cash.
- **Margin.** None (`Sim::rebalance` scales buys to cash; `cover_cash` sells shares to bring negative cash back to zero). No margin interest is charged, and none should be. This is conservative.
- **Short borrow.** Not applicable: the engine is long-only (`set_weight` clamps to 0..1). If shorting is ever added, charge a borrow fee per day of (fee_annual/360) x short notional, with general collateral about 0.25 to 0.5% and hard-to-borrow names far higher (D'Avolio 2002, *JFE* 66). The short rebate on proceeds should be bill minus fee, not the bill rate.
- **Synthetic levered funds** pay fee + (k-1) x bill (`stress.rs::lever`). Real funds finance through total-return swaps at bill plus a spread and have extra tracking drag. Add s about 0.3 to 1.0%.

### Fixes (small, `engine.rs::execute` and `optmodel.rs`)

- Add `BacktestRequest.cash_yield_haircut_bps` (default 0 to keep old results; the lab sets for example 50 to 100). Cash earns max(0, BEY - haircut).
- Keep the Sharpe benchmark at the full BEY so the Sharpe stays a true excess over bills.
- Convert `^IRX` to BEY.
- Make the lab **fail, not warn**, when `^IRX` is absent over a span with ZIRP years.

---

## 8. Fill timing and gaps

### What the code does now (good)

- Close-to-next-open fills for every order (`execute`: `fill` before `settle` on bar i, using orders from bar i-1).
- Sizing uses the open (`equity_open`).
- Stops test the close and fill at the next open, so a gap through the stop is paid at the open (`risk_notes` says so).
- Benchmarks are bought at the same first open (`hold_curve` uses `px[1].0`).

### Residual issues (small)

- **Yahoo's open** is the primary-listing opening print. Fine for ETFs, noisier for small caps, and covered in part by the impact PR.
- **Aux series timing.** VIX closes at 16:15 ET and bills print on their own clock. Both are used only at the next open, so there is no look-ahead.
- **Synthetic opens** carry only 30% of the day's return, so gaps are understated there (fix in section 4).
- **Option fills** take the mid off the prior close's vol at the next open, plus a half-spread. Real opening option spreads are wider than mid-session spreads. Fold this into the spread model in section 5.
- **No fills when the open is missing or zero** (halts). `adjusted()` drops such bars, and the intersection calendar drops the whole date for every symbol. That's harmless, but once the union calendar of section 2 exists, a halted bar must mean "no fill", not "fill at stale close".

---

## 9. Walk-forward mechanics (small)

- **Switching costs.** `walkforward.rs` charges no cost at fold edges when the chosen config changes (documented). The cost is roughly 2 x weight x (slippage + commission) per switch. With yearly folds and 8 to 12 distinct configs in 22 folds, it is about 10 to 20 bp a year for the stock rules. Fix: when `FoldRecord.chosen` changes, subtract |w_new - w_old| x cost from the first OOS return, using the two configs' end-of-IS weights. Medium-small.
- **No purge or embargo between IS and OOS.** Config state carries over continuously, so information leakage is limited to the selection itself, which is fine for rule selection. Combinatorial purged CV (López de Prado 2018, *Advances in Financial Machine Learning*, ch. 7 and 12) matters only if fitted, label-overlapping models are added.
- **Choosing the walk-forward design is itself a trial.** The IS/OOS lengths, the score (Sharpe or Calmar) and the grid were all looked at across rounds. Count them in the trial ledger (section 1b).

---

## 10. What the engine already does well

- No future bars are reachable from `on_bar`.
- Next-open fills, and gaps are paid on stops.
- No hidden margin. This was fixed in round one, with regression tests.
- Real cash yield from `^IRX`, and an excess-return Sharpe.
- Defaults are scored on the same folds as the optimiser's pick.
- Out-of-sample-only headlines, with `configs_tried` shown.
- DSR in the lab; seed-separated synthetic holdouts that are written down before the run.
- An honest caveats section.

The problems above are about extending these controls to the app, counting trials across rounds, and replacing assumptions with data where data exists.

---

## 11. Top five fixes, in priority order

1. **Multiple-testing accounting in the app and lab.**
   - New `bm-backtest/src/overfit.rs` with CSCV PBO (S = 16), plus PSR, DSR and Sharpe SE in `stats.rs` (ported from `bm-lab/src/zoo.rs`). Attach them to `Metrics`, `SweepResult` and `WalkForwardResult` (`robust.rs`).
   - Stationary-bootstrap Hansen SPA and Romano-Wolf StepM for "best rule beats B&H".
   - BY-FDR and haircut Sharpe in `survivors.csv`.
   - A cumulative trial ledger, and drop OOS-based selection from `generated.rs::finalists`.
   - Size: medium, about 500 to 800 lines with tests. No data needed.
2. **Point-in-time universes.**
   - Union calendar with listing masks and delisting returns in `engine.rs::Market::build`, `Sim::rebalance` and `hold_curve`.
   - Rule-based universes in `bm-lab/src/universe.rs` (rank by trailing volume per date).
   - A survivorship-free data source in `bm-data`.
   - Until then, label single-stock tables "survivor upper bound" and measure the premium with a 2005-membership control.
   - Size: large.
3. **Make the synthetic screen and the levered rules face real tails.**
   - Student-t, GARCH, overnight jumps and unpinned phases in `bm-lab/src/stress.rs`.
   - A stationary-bootstrap path source from real ETF returns.
   - Levered funds simulated from real QQQ, SPY and SOXX back to 1999 via `stress.rs::lever` with a financing spread.
   - Size: medium.
4. **Option model honesty.**
   - Split-only underlying and point-in-time dividend yield for options (`engine.rs::Series`, `optmodel.rs`).
   - `^VXN`, `^RVX` and `^VXD`, and VIX-scaled single-stock IV, instead of a fixed 1.1 x RV premium; report the RV_MULT sensitivity.
   - VIX-scaled spreads.
   - Validation rows against Cboe `^BXM`, `^PUT`, `^CNDR`, `^BFLY`, `^CLL` and `^PPUT`. Real chains (ORATS 2007+) later.
   - Size: medium.
5. **Inference and cash realism.**
   - Sharpe SE (Mertens), Lo-adjusted annualising and the Ledoit-Wolf Sharpe-difference test in `stats.rs` and `metrics.rs`.
   - Stationary bootstrap in `montecarlo.rs` and `zoo.rs::bootstrap_draws`.
   - `^IRX` converted to BEY, a configurable cash-yield haircut, and a hard error on a missing `^IRX` in `engine.rs::execute` and `optmodel.rs::Market::rate`.
   - Size: small, about 200 lines.

## Sources

- Bailey, Borwein, López de Prado, Zhu, "The Probability of Backtest Overfitting", *J. Computational Finance* 20(4) 2017: [SSRN](https://papers.ssrn.com/abstract=2326253), [PDF](https://escholarship.org/content/qt4w1110bb/qt4w1110bb.pdf), [Risk.net](https://www.risk.net/journal-of-computational-finance/2471206/the-probability-of-backtest-overfitting)
- Bailey, López de Prado, "The Deflated Sharpe Ratio", *JPM* 40(5) 2014: [SSRN](https://papers.ssrn.com/abstract=2460551), [PDF](https://escholarship.org/content/qt95t7k79q/qt95t7k79q.pdf)
- Harvey, Liu, Zhu, "...and the Cross-Section of Expected Returns", *RFS* 29(1) 2016: [IDEAS](https://ideas.repec.org/a/oup/rfinst/v29y2016i1p5-68..html), [NBER](https://nber.org/papers/w20592)
- Harvey, Liu, "Backtesting", *JPM* 2015: [PDF](https://people.duke.edu/~charvey/Research/Published_Papers/P120_Backtesting.PDF)
- Romano, Wolf, "Stepwise Multiple Testing as Formalized Data Snooping", *Econometrica* 73(4) 2005: [Econometric Society](https://www.econometricsociety.org/publications/econometrica/browse/2005/07/01/stepwise-multiple-testing-formalized-data-snooping)
- White (2000), *Econometrica* 68(5), and Hansen (2005), *JBES* 23(4), summarised in [Sheppard's AFE notes](https://bashtage.github.io/kevinsheppard.com/files/teaching/mfe/advanced-econometrics/AFE_Week_4_handout.pdf)
- Lo, "The Statistics of Sharpe Ratios", *FAJ* 58(4) 2002: [IDEAS](https://ideas.repec.org/a/taf/ufajxx/v58y2002i4p36-52.html)
- Ledoit, Wolf, "Robust performance hypothesis testing with the Sharpe ratio", *JEF* 15(5) 2008: [PDF](https://uzh.ch/cmsssl/econ/dam/jcr:ffffffff-935a-b0d6-0000-00007214c2bc/jef_2008pdf.pdf)
- Shumway, "The Delisting Bias in CRSP Data", *JF* 52(1) 1997: [IDEAS](https://ideas.repec.org/a/bla/jfinan/v52y1997i1p327-40.html); Shumway and Warther, *JF* 54(6) 1999: [IDEAS](https://ideas.repec.org/a/bla/jfinan/v54y1999i6p2361-2379.html)
- McLean, Pontiff, "Does Academic Research Destroy Stock Return Predictability?", *JF* 71(1) 2016: [PDF](https://Www.Gwern.net/doc/economics/2016-mclean.pdf)
- Cboe Strategy Benchmark indices: [cboe.com](https://www.cboe.com/us/indices/benchmark_indices/)
- ORATS historical data (from 2007): [orats.com](https://orats.com/university/historical-data); Alpaca historical option data (from Feb 2024): [docs](https://docs.alpaca.markets/us/docs/historical-option-data); [Massive options](https://massive.com/docs/rest/options/overview); [Databento options](https://databento.com/options)
- Survivorship-free data: [Norgate Data](https://norgatedata.com/), [EODHD](https://eodhd.com/financial-academy/financial-faq/survivorship-bias-free-financial-analysis), [Siblis Research](https://siblisresearch.com/data/historical-component-changes/)
- T-bill discount to yield: [TreasuryDirect](https://www.treasurydirect.gov/instit/annceresult/press/preanre/2004/ofcalc6decbill.pdf), [MathWorks](https://www.mathworks.com/help/finance/tbilldisc2yield.html)
- Not fetched, cited from the literature: Politis and Romano (1994), *JASA* 89; Politis and White (2004), *Econometric Reviews* 23; Mertens (2002); Opdyke (2007), *J. Asset Management* 8; Memmel (2003), *Finance Letters*; Benjamini and Hochberg (1995), *JRSS-B* 57; Benjamini and Yekutieli (2001), *Ann. Stat.* 29; D'Avolio (2002), *JFE* 66; López de Prado (2018), *Advances in Financial Machine Learning*; López de Prado (2019), "A Data Science Solution to the Multiple-Testing Crisis in Financial Research", *J. Financial Data Science*.
