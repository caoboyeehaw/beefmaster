# Do high-Sharpe strategies work better on volatile stocks?

> Filed from the wave 2 research workspace on 17 December 2026. Scripts, CSVs and caches it names were in that workspace and are not in the repo; no price data is committed. The summary of this round is `round-27`.

Wave 2 research note, 2026-12-17. Paper research only. No repo edits.

**Short answer: no.** On real Yahoo prices, no strategy family earns a higher risk-adjusted return on volatile names than on SPY once two corrections are made. The first is survivor selection. The second is sizing to the same risk.

Volatility makes the CAGR and drawdown columns bigger. It does not make the Sharpe column better. The one raw gain is trend on mega-cap tech, about +0.16 Sharpe over the same rule on SPY. That gain comes from today's winners being picked with hindsight, and it is gone after the survivor adjustment. Option results are model-priced (†), and they get worse as the name gets more volatile, even though the model hands sellers an edge that grows with volatility.

## What was measured

- **Data.** Walk-forward rows on real Yahoo daily prices: `docs/lab/{highrisk,highvol,biotech,tech,index,largecap,assets,pairs}.csv` and `*_folds.csv` at commit 40114f5. There are 1,253 single-symbol strategy × symbol rows after de-duplicating tech and highvol (their shared names agree exactly), plus 105 basket rows.
  - Rows are Sharpe-selected: 3-year in-sample, 1-year out-of-sample, rolled yearly. The fold files hold only Sharpe-selected folds, so a Calmar-selected check on folds is not possible.
- **Classes**, by name rather than by universe file:
  - index: SPY, QQQ, IWM, DIA, VOO
  - mega_tech: AAPL, MSFT, NVDA, GOOGL, AMZN, META, TSLA, AMD, AVGO, NFLX, MU, INTC. These are the highvol and tech single names, with B&H vol around 40%.
  - biotech: 8 single names, vol around 54%
  - bio_etf: XBI, IBB
  - highrisk: COIN, MSTR, PLTR, SMCI, MARA, RIOT, SOFI, RIVN, UPST, AFRM, vol around 72%
- **Families.**
  - trend: golden_cross, macd, donchian, keltner_breakout, kama_trend, trend_ensemble
  - mean reversion: rsi2, bollinger, ibs_reversion, double_sevens, vix_spike_reversion
  - vol targeting: vol_target, vix_term_structure, vrp_timing
  - calendar: turn_of_month, sell_in_may
  - option selling †: covered_call, cash_secured_put, wheel, bull_put_spread, iron_condor, iron_fly, filtered_iron_condor, jade_lizard, trend_put_spread, vol_regime_spreads, vrp_put_write
  - option buying †: long_straddle, call_debit_spread, leaps_trend_call, pmcc, momentum_calls, breakdown_puts, butterflies, calendar_spread
  - option hedge †: protective_put, collar
- **Matched dates.** Every row whose out-of-sample run is the same 22 yearly folds, 2005-01-03 to 2026-12-08: the index ETFs, 8 mega-tech names, 5 biotech names and MSTR. Younger names are compared with SPY over their own windows.
  - SPY's return on those younger windows comes from the monthly S&P 500 file in `datasets/s-and-p-500`, plus a 1.7% dividend. Checked against the exact SPY folds, it is off by 2.5% per fold at the median and 9.2% at worst. Treat it as approximate.
- **SE.** Each row has a Lo (2002) iid standard error, √((1 + SR²/2)/years). That is about ±0.22 on 22 years and ±0.6 on 3 years. The "mean ± SE" in the tables is the spread across rows. The rows share market dates, so that SE understates the true uncertainty.
- **Every table.** The full tables are in `volatile-names-tables.md`. To rebuild them, run `wave2/scripts/volatile/run.sh`, which writes only to `/tmp/wave2-vol/`.

## 1. Family by family, matched dates 2005-2026 (stock-only)

| family | class | rows | OOS Sharpe med (mean ± SE) | CAGR | max DD | Calmar | folds beat B&H | worst fold med / min |
|---|---|---|---|---|---|---|---|---|
| trend | index | 18 | 0.39 (0.37 ± 0.04) | 5.2% | 22% | 0.26 | 15% | -15% / -28% |
| trend | mega_tech | 42 | 0.50 (0.51 ± 0.04) | 10.8% | 44% | 0.24 | 31% | -25% / -51% |
| trend | biotech | 30 | 0.23 (0.21 ± 0.04) | 2.4% | 66% | 0.06 | 34% | -34% / -88% |
| trend | MSTR | 6 | 0.48 | 11.7% | 67% | 0.18 | 39% | -31% / -62% |
| mean rev | index | 15 | 0.39 (0.40 ± 0.05) | 4.6% | 18% | 0.28 | 25% | -10% / -33% |
| mean rev | mega_tech | 28 | 0.37 (0.39 ± 0.04) | 6.9% | 40% | 0.18 | 32% | -21% / -54% |
| mean rev | biotech | 20 | 0.19 | 3.5% | 43% | 0.08 | 40% | -30% / -74% |
| vol targeting | index | 6 | **0.60** (0.62 ± 0.02) | 9.6% | 28% | **0.31** | 23% | -15% / -27% |
| vol targeting | mega_tech | 7 | 0.57 (0.62 ± 0.12) | 10.8% | 34% | 0.32 | 32% | -21% / -46% |
| vol targeting | biotech | 5 | 0.38 | 7.9% | 42% | 0.15 | 38% | -23% / -42% |
| calendar | index | 6 | 0.35 | 5.9% | 41% | 0.14 | 27% | -21% / -31% |
| calendar | mega_tech | 14 | 0.39 | 8.9% | 66% | 0.14 | 35% | -42% / -68% |
| calendar | biotech | 10 | 0.25 | 3.6% | 81% | 0.06 | 43% | -46% / -84% |
| *buy-and-hold* | SPY / mega med / biotech med | | 0.53 / 0.62 / 0.41 | 10.5% / 20.2% / 7.1% | 53% / 71% / 76% | | | -33% / -56% / -42% |

The same strategy on a volatile name minus on SPY, over the same 22 folds, gives these Sharpe differences:

| family | mega_tech | biotech |
|---|---|---|
| trend | **+0.16 ± 0.04** (74% of pairs) | -0.14 ± 0.04 |
| mean rev | -0.12 ± 0.04 | -0.30 ± 0.05 |
| vol targeting | +0.04 ± 0.12 | -0.20 ± 0.11 |
| calendar | +0.04 ± 0.05 | -0.13 ± 0.05 |

Two more readings:

- **On all dates**, each row on its own history, the highrisk names show trend at Sharpe 0.34 with a row SE of ±0.58, against a B&H of 0.57. Strategy CAGR was 7.3% where SPY made 15.7% over the same windows. Mean reversion on highrisk was 0.04 and calendar was 0.26.
- **The in-sample to out-of-sample drop** of the walk-forward pick is bigger on volatile names. For trend, index fell from 0.78 to 0.42, mega_tech from 0.86 to 0.37 and highrisk from 0.74 to 0.14. For mean reversion, index fell from 1.00 to 0.56 and highrisk from 0.79 to -0.03. A Sharpe that looks high in-sample is a weaker promise on a volatile name.

## 2. Selection correction

**Point-in-time S&P 500 membership** (fja05680/sp500; META counted from its FB listing):

| fold start | highvol stocks | tech 10 | highrisk 10 | biotech 8 | largecap 50 |
|---|---|---|---|---|---|
| 2005-01-03 | 6/11 | 4/10 | 0/10 | 1/8 | 49/50 |
| 2010-01-04 | 8/11 | 6/10 | 0/10 | 1/8 | 50/50 |
| 2015-01-05 | 9/11 | 8/10 | 0/10 | 3/8 | 50/50 |
| 2020-01-06 | 10/11 | 9/10 | 0/10 | 3/8 | 50/50 |
| 2025-01-03 | 11/11 | 10/10 | 2/10 | 4/8 | 50/50 |

- **highvol.** In 2005 only AAPL, AMD, INTC, MSFT, MU and NVDA were S&P 500 members. The others joined later: AMZN in 2005-11, GOOGL in 2006, NFLX in 2010, META in 2013, AVGO in 2014 and TSLA in 2020-12.
- **highrisk.** None of the ten names was a member before SMCI (2024-03), PLTR (2024-09) and COIN (2025-05). MSTR, MARA, RIOT, SOFI, RIVN, UPST and AFRM never were.
- **largecap.** All 50 were members, so the bias there runs the other way. `bm-lab survivorship` (run with its cache seeded offline from the same CSV) shows that 272 of the 495 members on 2005-01-03 (55%) have since left the index, and 280 of today's 503 joined after 2005. The list holds the stayers and none of the leavers.
- **Price check not run.** The command's price check of departed members could not run here because Yahoo is unreachable. Its "no data 272" line is an artefact of that, not a finding.

**How much today's list adds.** On the same folds, today's mega-tech names beat SPY at buy-and-hold by **+11.7 points of CAGR a year** at the median (23.1% vs 10.5%). The 50-name largecap 1/N basket beat it by **+4.7 points** (15.2% vs 10.5%). That gap is what hindsight selection contributes.

Each strategy carries part of that gap. Its fold return was regressed on the name's B&H; the beta was 0.45 for trend, 0.18 for mean reversion, 0.37 for vol targeting and 0.37 for calendar. Then beta × (name B&H − SPY) was taken out of each fold, which is the case where the name was expected, ex ante, to do no better than SPY:

| family | class | fold CAGR raw → adjusted | inflation (arithmetic / geometric) | fold Sharpe raw → adjusted | index version, fold Sharpe |
|---|---|---|---|---|---|
| trend | mega_tech | 11.2% → 3.8% | 6.4 / 3.9 pts | 0.46 → **0.25** | 0.34 |
| trend | highrisk | 7.6% → 0.6% | 8.7 / 0.4 pts | 0.29 → **0.03** | 0.34 |
| mean rev | mega_tech | 7.6% → 2.9% | 2.9 / 1.6 pts | 0.43 → 0.16 | 0.47 |
| mean rev | highrisk | 1.9% → -4.4% | 3.9 / 0.2 pts | 0.14 → -0.09 | 0.47 |
| vol targeting | mega_tech | 11.7% → 5.5% | 7.5 / 3.4 pts | 0.57 → 0.45 | 0.72 |
| vol targeting | highrisk | 8.8% → 0.6% | 6.1 / 0.2 pts | 0.34 → -0.01 | 0.72 |
| calendar | mega_tech | 11.8% → 4.9% | 5.4 / 3.7 pts | 0.45 → 0.27 | 0.40 |

- **Arithmetic vs geometric.** "Arithmetic" assumes the name's expected yearly return equals SPY's. "Geometric" is the simpler beta × CAGR gap.
- **Why highrisk differs.** Its busts (MARA, RIOT, UPST, RIVN) pull the geometric gap down to +1.1 points. Its arithmetic gap is still large, and timing strategies capture arithmetic upside.
- **This is a floor.** High-idiosyncratic-vol stocks have earned *less* than the market (Ang et al. 2006; Bessembinder's 4% result, in `blending.md`), so the true inflation is likely larger than shown.
- **Per strategy** (fold Sharpe on mega_tech, raw to adjusted, with the index version in brackets): golden_cross 0.52 to 0.38 (0.47), trend_ensemble 0.49 to 0.34 (0.45), vol_target 0.57 to 0.45 (0.63), ibs_reversion 0.52 to 0.36 (0.55). Before adjustment, golden_cross and trend_ensemble beat their index versions. After adjustment, none does.
- **Membership filter.** Fold-years in which a mega-tech name was *not yet* an S&P member had a B&H of 41.5% a year, against 19.5% once it was a member. That is the look-ahead in plain view.
- **Biotech is the exception.** The list kept its losers (NVAX, SRPT, BIIB). Its B&H is 10.2 points a year below SPY, so biotech results are not flattered, and they are poor.

## 3. Honest sizing

Sharpe does not change with position size, so sizing cannot create an edge. It only shows what the edge is worth at SPY's risk.

How the sizes were computed:

- Position k = SPY vol / strategy vol, rebalanced daily, with the rest in T-bills. Growth is g(k) = ln(1+rf) + k·m − k²σ²/2, anchored so that k = 1 reproduces the actual CAGR.
- Kelly f* = Sharpe/vol. The capped Kelly is half of f*, taken at Sharpe minus one SE, floored at 0 and capped at 1 (no margin).

**Every row on matched dates, sized to SPY's 18.9% vol, compared with SPY's 10.5%:**

| family | index | mega_tech | biotech |
|---|---|---|---|
| trend | -2.7 pts (17% beat SPY) | -0.5 (43%) | -6.0 (7%) |
| mean rev | -2.5 (33%) | -3.1 (25%) | -6.8 (5%) |
| vol targeting | **+1.6 (100%)** | +0.8 (71%) | -3.1 (20%) |
| calendar | -3.6 (0%) | -3.0 (29%) | -5.0 (0%) |
| option selling † | -9.5 | -21.4 | -18.8 |
| option buying † | -14.2 | -17.5 | -10.2 |

**Buy-and-hold per name, before any survivor adjustment.** The table shows full size, then sized to SPY's vol, then the capped Kelly size. SPY made 10.5% over 2005-2026.

| name | full size | sized to SPY's vol | capped Kelly |
|---|---|---|---|
| NVDA | 35.0% CAGR, 85% max DD | 16.7% | 0.59 |
| AMD | 14.5%, 96% DD | 9.6% | 0.23 |
| MU | 20.2%, 91% DD | 11.4% | 0.32 |
| MSTR | 11.6%, 89% DD | 8.8% | 0.19 |
| NVAX | -9.2%, 99% DD | 7.7% | 0.09 |

On the young names, MARA's capped Kelly is 0.08. RIOT, RIVN, UPST, CRSP and BNTX get Kelly 0: their Sharpe minus one SE is below zero, so the honest size is nothing.

**The best stock strategy per name**, which is a maximum over about 20 strategies and so flattered, sized to SPY's vol:

| class | median vs SPY | capped Kelly, median |
|---|---|---|
| index | +0.8 pts | 1.0 |
| mega_tech | +4.3 pts | 1.0 |
| biotech | -1.4 pts | 0.38 |
| highrisk | +0.6 pts | 0.26 |

The mega-tech +4.3 points is smaller than the 3.4 to 7.5 point survivor inflation measured for those same families.

## 4. Options (†, model-priced, kept apart)

The model prices every non-SPY name at 1.1 × realised vol. For a 15-delta, 45-DTE cash-secured put rolled about 8 times a year, `markup_edge.py` puts the edge that this mark-up invents at:

| realised vol | invented edge (gross, per year of collateral) |
|---|---|
| 19% (SPY-like) | 1.3% |
| 40% (mega tech) | 2.9% |
| 60% | 4.7% |
| 90% (highrisk) | 7.8% |

Real single-stock options carry no such premium for large caps, and a negative one for Nasdaq 100 names (Schürhoff and Ziegler, in `blending.md`).

Even with that tailwind, the volatile names come out worse than the index:

- **Option selling.** Matched-date Sharpe is -0.03 on the index, -0.71 on mega_tech and -0.52 on biotech. The paired difference against SPY is -0.59 ± 0.11. On all dates, highrisk is -1.03. The volatile names pay the 4% and 8% half-spread tiers.
- **Option buying.** Index -0.20, mega_tech -0.40, biotech -0.02, highrisk -1.00. momentum_calls lost 28% a year on highrisk.
- **Option hedges.** Index 0.35, mega_tech 0.13.
- **The one apparent exception is an artefact.** cash_secured_put on highrisk shows a median Sharpe of 0.77 against a B&H of 0.57, at 24.4% CAGR. Its row SE is about ±0.6, and the invented edge at that vol is 5 to 8% a year. SPY is the only name priced off real VIX, and its cash_secured_put scores 0.46 against a B&H of 0.53.

## Verdict per family

- **Trend.** Raw, it does better on mega-caps than on SPY (+0.16 Sharpe). That gain disappears after the survivor adjustment (0.25 against 0.34 on the index). Sized to SPY's risk it trails SPY by 0.5 to 2.7 points. It is worse on biotech and young high-risk names. Volatility does not help.
- **Mean reversion.** It gets worse as volatility rises: index 0.39, mega 0.37, biotech 0.19, highrisk 0.04 on all dates. Avoid it on volatile names.
- **Vol targeting.** This is the best family, and its best home is the index: Sharpe 0.60, it beat B&H's Sharpe on 5 of 6 rows, and sized to SPY's risk it beat SPY by +1.6 points every time. On mega-caps it only turns a volatile stock into SPY-sized risk at a similar raw Sharpe (0.57), or a lower one after adjustment (0.45). This is the only family with a real-price case, and it is an index case.
- **Calendar.** No edge anywhere. It is worse on volatile names, with an 81% drawdown on biotech.
- **Option selling †.** Worse on volatile names despite an invented edge of 3 to 8% a year. Index puts are the only ones worth checking against a live chain.
- **Option buying †.** Negative everywhere and worst on highrisk.

**Survivor inflation.** Using today's list adds about 12 points a year to mega-tech buy-and-hold and about 5 to the 50-name large-cap basket. The volatile-name strategies inherit 3 to 9 points a year of CAGR and 0.1 to 0.3 of Sharpe from it. This is a floor.
