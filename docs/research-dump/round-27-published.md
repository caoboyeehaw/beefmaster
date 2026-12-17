# Published, out-of-sample evidence on systematic strategies, mapped to beefmaster

> Filed from the wave 2 research workspace on 17 December 2026. Scripts, CSVs and caches it names were in that workspace and are not in the repo; no price data is committed. The summary of this round is `round-27`.

Researched 17 December 2026. Research and code reading only: no repo edits. Every number has its source URL beside it. **[weak]** marks evidence that is thin, practitioner-only, in-sample only, or contradicted. **[unverified]** marks a figure I recall from the paper but could not read on the fetched page.

Code read: `crates/bm-backtest/src/strategies/*.rs` (100 catalog ids plus the `gen_*` rules), `crates/bm-lab/src/universe.rs`, `crates/bm-data/src/sources.rs`, and `docs/lab/zoo/leaderboard.csv`, the lab's own walk-forward results.

---

## 0. The short answer

1. **Expect about half the published edge.** Across 97 anomalies, McLean & Pontiff find returns 26% lower out of sample and 58% lower after publication. Jensen, Kelly & Pedersen find about a one-third decline in their own data. Hou, Xue & Zhang find that 64% of 447 anomalies are insignificant at t > 1.96 once microcaps are tamed, and 85% at t > 3. So a published Sharpe ratio of 0.8 should be planned as 0.3 to 0.5.
2. **Five ideas have the strongest post-publication evidence after costs:**
   - slow multi-asset trend
   - cross-sectional momentum, best in its residual or industry form
   - low risk (low volatility or low beta)
   - profitability and quality
   - the index variance risk premium, through put-writing or buy-writes

   Even for these, a realistic Sharpe ratio is 0.3 to 0.6, with long dry spells. The variance risk premium is real, but since 2007 the PUT index has had a lower Sharpe than the S&P 500 (0.50 against 0.59).
3. **Several ideas are dead or nearly dead after costs.** Turn-of-month, pre-FOMC drift, the overnight-return trade, simple pairs trading, PEAD outside microcaps, raw short-term reversal in large caps, and short-term trend in futures all fall in this group.
4. **Volatile single names are where anomalies are biggest on paper and worst after costs.** High-volatility, lottery-like stocks have low future returns, and lottery-like options have very negative returns. Options on single names are too expensive to trade: 0 of 24 option anomalies survive costs. Index-level and liquid-ETF versions are the ones that survive.
5. **The app already has most of the families.** The best buildable additions are residual momentum, residual short-term reversal and a Treasury carry (curve) rotation. Section 3 has the ranked list.

---

## 1. Meta-evidence: how much decays

| Study | Finding | URL |
|---|---|---|
| McLean & Pontiff (2016), JF | 97 predictors: returns 26% lower out of sample, 58% lower after publication (so 32 more points after publication). | https://rpc.cfainstitute.org/research/cfa-digest/2016/06/does-academic-research-destroy-stock-return-predictability-digest-summary |
| Hou, Xue & Zhang (2020), RFS, "Replicating Anomalies" | 286 of 447 (64%) insignificant at 5% with NYSE breakpoints and value weights, and 380 (85%) at t > 3. 95 of 102 liquidity/trading-friction variables fail. Classic 12-1 momentum, industry momentum, residual momentum and the classic value ratios survive. 52-week-high momentum is called "bogus". | https://alphaarchitect.com/2017/10/replicating-anomalies/ |
| Harvey, Liu & Zhu (2016), RFS | With hundreds of factors tested, a new factor needs t > 3.0, not 2.0. | https://www.nber.org/papers/w20592 |
| Jensen, Kelly & Pedersen (2023), JF, "Is There a Replication Crisis in Finance?" | About 82 to 85% of factors replicate under a Bayesian view. Out-of-sample alpha is 0.31%/month against 0.45% in sample (about a third lower). 10 of 13 themes replicate at 75% or more. Seasonality, leverage and size do not. | https://alphaarchitect.com/2021/03/is-there-a-replication-crisis-in-finance/ ; https://nber.org/system/files/working_papers/w28432/w28432.pdf |
| Novy-Marx & Velikov (2016), RFS, "A Taxonomy of Anomalies and Their Trading Costs" | Low-turnover anomalies (value, profitability, low risk) survive costs. High-turnover ones (short-term reversal, industry-relative reversal, IVOL-style signals) mostly do not, without cost-mitigating rules. | https://www.nber.org/papers/w20721 |
| Frazzini, Israel & Moskowitz (2018), "Trading Costs" (AQR live execution) | Real costs are about 10x smaller than academic estimates. Momentum nets about 4.3%/yr at a $3.7bn fund, with a break-even size of about $52bn. | https://alphaarchitect.com/surprise-the-size-value-and-momentum-anomalies-survive-after-trading-costs/ |
| Blitz (2020), "Factor Performance 2010-2019: A Lost Decade?" | The four Fama-French factors (excluding the market) averaged -0.28%/yr in the US in 2010-19, against 3.95% in 1963-2009. Momentum (3.45%), low risk (beta 10.4%) and short-term reversal (3.5%) held up. Value was -2.6%/yr. | https://robeco.com/files/docm/docu-robeco-factor-performance-2010-2019-a-lost-decade.pdf |

**Implication for a small account.** Costs for a $10k to $1M account at a zero-commission broker are mostly the bid-ask spread. The app models 2 bps per side for liquid ETFs, 3 bps for large caps and 10 bps for speculative names, plus 2.5% to 8% of mid as an option half-spread. Capacity is never the constraint at this size; turnover times spread is. A strategy with 50 round trips a year in a 10 bps name loses about 10%/yr to slippage alone.

---

## 2. Strategy by strategy

Each entry gives the best source, the post-publication or out-of-sample Sharpe ratio, its decay, costs and capacity, whether it works on volatile single names, and the app mapping. The lab note is the app's own walk-forward row count and the median Sharpe minus the buy-and-hold Sharpe, from `docs/lab/zoo/leaderboard.csv`.

### 2.1 Time-series momentum and trend following (ETFs, futures proxies)

- **Best sources.**
  - Hurst, Ooi & Pedersen (2017), "A Century of Evidence on Trend-Following Investing": 1880-2013, **11.2%/yr net of 2/20 fees at 9.7% vol, Sharpe 0.77 net**, positive in every decade. https://www.TrendFollowing.com/whitepaper/Century_Evidence_Trend_Following.pdf ; https://www.aqr.com/insights/research/journal-article/a-century-of-evidence-on-trend-following-investing
  - Moskowitz, Ooi & Pedersen (2012), JFE.
- **Post-publication.**
  - A 2026 arXiv study ("Is Trend Still Your Friend?") finds a break around 2008/09. Equal-weight futures trend Sharpe fell from 0.70 (1995-2009) to **0.40 (2009-2025) for long-term signals**, and from about 0.8 to **0.1 to 0.3 for short-term signals**, with no recovery since 2018. https://arxiv.org/pdf/2607.01550
  - The post-2007 "CTA winter" of index-level drawdowns, the 2022 win and the 2023 dispersion are in Man's deep dive. https://www.man.com/insights/deep-dive-trend-following
- **Counter-evidence.** Huang, Li, Wang & Zhou (2020, JFE): asset by asset, 47 of 55 assets show no significant own-return predictability. TSMOM profits look like those of a strategy that just holds assets with high historical mean returns. https://alphaarchitect.com/2020/03/an-empirical-challenge-for-trend-following/
- **Realistic Sharpe for this app (long/flat ETF baskets, no futures, no shorts): 0.3 to 0.5.** The main value is crisis convexity and a cut in drawdowns, not a higher Sharpe than equities.
- **Costs and capacity.** A monthly or weekly check on liquid ETFs costs well under 0.5%/yr. Faster signals lose more to costs and have lost their edge (above).
- **Volatile single names.** Long/flat trend on a single stock mostly cuts drawdowns. Lim, Wang & Yao (2018, JBF) report TSMOM in individual stocks over nearly 100 years, but single-stock trend is noisier, and gaps jump stops. https://econpapers.repec.org/RePEc:eee:jbfina:v:97:y:2018:i:c:p:283-296 **[weak for volatile names]**
- **App mapping: already in the app.**
  - `tsmom`, `trend_ensemble`, `faber_gtaa`, `golden_cross`, `donchian`, `kama_trend`, `keltner_breakout`, `multi_tsmom_vol`, `managed_futures_trend` (ETF proxies), `gold_commodity_trend`, `bond_trend_rotation`, `atr_trail_reentry`, `chandelier_breakout`, the levered trend family and the generated rules.
  - True futures trend needs futures data the app lacks. The ETF proxies (DBC, GLD, TLT, IEF, EFA, EEM, UUP-type) are the practical substitute.
  - Lab: `tsmom` +0.03 and `trend_ensemble` -0.06 median Sharpe against buy-and-hold, which fits "drawdown tool, not alpha".

### 2.2 Cross-sectional momentum (stocks, sectors, countries)

- **Best sources.**
  - Jegadeesh & Titman (1993).
  - Post-publication evidence: HXZ keep 12-1 momentum, industry and residual momentum.
  - Frazzini-Israel-Moskowitz find momentum net-positive at institutional size.
  - Blitz (2020): US WML 3.45%/yr in 2010-19 (against 13.5% in the 1990s), and ex-US 8.74%.
  - URLs: https://alphaarchitect.com/2017/10/replicating-anomalies/ ; https://robeco.com/files/docm/docu-robeco-factor-performance-2010-2019-a-lost-decade.pdf
- **Post-publication Sharpe.** Long/short is about **0.3 to 0.5** in the US, with crashes (2009). Volatility scaling (Barroso & Santa-Clara 2015; Daniel & Moskowitz 2016) roughly doubles it in sample, to about 1.2 against 0.68. https://alphaarchitect.com/2022/10/momentum-factor-investing-30-years-of-out-of-sample-data/
- **Residual momentum** (Blitz, Huij & Martens 2011): ranks on 12-1 residuals from a factor regression. Large-cap Sharpe is 0.60 against 0.36 for raw momentum. Quantpedia reports the advantage holding after publication and globally (Huij & Lansdorp). https://quantpedia.com/strategies/residual-momentum-factor
- **Realistic for this app.** Long-only top-N of 50 survivor large caps adds little over 1/N. Gains come only from the long leg, and the list is survivorship-biased. Long-only momentum tilts add about **0 to +0.2 Sharpe** over the universe. Sector and country ETF momentum is cheaper and similar. **[weak for the long-only small-universe version]**
- **Costs.** Monthly rebalance and about 100 to 200%/yr turnover make this cheap at 3 bps.
- **Volatile names.** Momentum is stronger in high-IVOL names on paper, but crash risk and spreads are worse. Use vol scaling per name.
- **App mapping: already in the app.**
  - `xs_momentum`, `sector_rotation`, `sector_momentum_crash`, `accel_momentum`, `vol_scaled_momentum`, `beta_momentum_brake`, `intl_em_momentum`, `defensive_sector_rotation`.
  - `high52_momentum` and `high52_breakout_atr` rest on 52-week-high momentum, which HXZ do not replicate. **[weak]**
  - Lab: `xs_momentum` -0.31 median Sharpe against buy-and-hold.
  - **Missing but buildable: residual momentum** (section 3).

### 2.3 Dual momentum (GEM and variants)

- **Best source.** Antonacci (2014). The independent robustness test is Newfound's GEM study. Lookbacks of 6 to 12 months give very different results: over the same backtest, the 9-month lookback returned 43% and the 10-month 146%. Newfound calls these differences "random, but very permanent, return artifacts". Blending lookbacks raises the Sharpe ratio. https://blog.thinknewfound.com/tag/gem/
- **Post-publication (2014 to now).**
  - Public discussions describe whipsaws in 2015-16, 2018 and March 2020 (in bonds at the bottom), and a defensive win in 2022. https://freefloat.substack.com/p/global-equities-momentum ; https://api.advisorperspectives.com/articles/2019/05/06/global-equity-momentum-a-craftsmans-perspective
  - I found no independent audited post-2014 Sharpe. **[weak]**
- **Realistic Sharpe: 0.4 to 0.6**, about a 60/40 portfolio's, with lower crash drawdowns. The main risk is specification luck.
- **Costs.** Negligible: monthly, two or three ETFs.
- **Volatile names.** Not designed for them. Absolute momentum as a filter on a volatile name equals trend (2.1).
- **App mapping: already in the app.**
  - `dual_momentum`, `diversified_dual_momentum`, `lev_dual_momentum`, `vaa_breadth`.
  - Lab: `dual_momentum` -0.31 median Sharpe against buy-and-hold.
  - Cheap improvement: average several lookbacks, as `trend_ensemble` already does for trend.

### 2.4 Low volatility and betting against beta

- **Best sources.**
  - Blitz & van Vliet (2007), and "The Volatility Effect Revisited" (2019). https://alphaarchitect.com/2019/09/24/the-volatility-effect-revisited/
  - Frazzini & Pedersen (2014) for BAB.
- **Post-publication.**
  - Blitz (2020): low-beta long/short earned **10.4%/yr in 2010-19**, one of its best decades; low variance earned 8.3%. https://robeco.com/files/docm/docu-robeco-factor-performance-2010-2019-a-lost-decade.pdf
  - Live ETF from 20 Oct 2011 to 4 Mar 2025: USMV CAGR 12.5% with Sharpe 0.83 and max drawdown 33%; SPLV CAGR 11.1% with Sharpe 0.70. That is roughly the same Sharpe as the S&P 500 over the window, with a lower return (the article gives no S&P figure). https://www.etfcentral.com/news/etf-comparison-invesco-sp-500-low-volatility-splv-versus-ishares-usmv
- **Critique.**
  - Novy-Marx & Velikov (2022, JFE), "Betting Against Betting Against Beta": BAB's construction overweights tiny stocks and its costs are high. The value-weighted version earns 0.56%/month with Sharpe 0.49 before costs, with no significant net alpha against FF5. https://alphaarchitect.com/betting-against-beta-new-insights/
  - Bali, Brown, Murray & Tang: lottery demand (MAX) explains much of the beta anomaly. https://alphaarchitect.com/2016/11/30/is-the-low-volatility-anomaly-driven-by-lottery-demand/
- **Realistic.** Long-only low vol: **Sharpe about equal to the market's, up to +0.2, with 20 to 30% smaller drawdowns and lower CAGR.** Long/short: 0.4 to 0.7, but the app cannot short.
- **Costs.** Low: annual turnover of 30% or less is recommended.
- **Volatile names.** The evidence says *avoid* the most volatile and lottery-like names: the anomaly is that they underperform. This matters for the owner's preference.
- **App mapping: already in the app.**
  - `low_vol_stocks`, `defensive_sector_rotation`.
  - BAB proper needs leverage on the low-beta leg and shorts: not buildable long-only beyond what `low_vol_stocks` does.
  - Lab: `low_vol_stocks` is the #2 non-put row (Sharpe 2.33 against 1.62 on TECH), but its DSR is 0.83, below the 0.95 bar.

### 2.5 Volatility targeting

- **Best sources.**
  - Moreira & Muir (2017).
  - Harvey et al. (2018), "The Impact of Volatility Targeting": US equities Sharpe 0.40 rises to 0.48 to 0.51, and vol of vol falls from 4.6% to 1.8%. There is no Sharpe gain for commodities or bonds, but fewer extreme returns. https://alphaarchitect.com/2019/05/22/volatility-targeting-improves-risk-adjusted-returns/
- **Out-of-sample critique.** Cederburg, O'Doherty, Wang & Yan (2020, JFE): across 103 strategies, real-time volatility management *generally lowers* certainty-equivalent returns and Sharpe ratios. Only about 8 strategies gain consistently, mostly momentum, profitability and BAB. https://alphaarchitect.com/2021/06/17/the-performance-of-volatility-managed-portfolios/
- **Realistic.** **+0.05 to +0.1 Sharpe on equity indexes and momentum, through left-tail reduction. Little or nothing elsewhere.**
- **Costs.** Small with a resize band; daily resizing without a band wastes spread.
- **Volatile names.** Useful as *sizing* (equalise risk across names), which `beta_momentum_brake` already does.
- **App mapping: already in the app.**
  - `vol_target`, `lev_tsmom_vol`, `vol_regime_leverage`, `levered_trend`, the sizing blocks of the generated rules, and `bm-blend`.
  - Lab: `vol_target` +0.04 median Sharpe against buy-and-hold, consistent with the literature.

### 2.6 The index variance risk premium (put-writing, BXM and PUT)

- **Best sources.**
  - Bondarenko (2019), "Historical Performance of Put-Writing Strategies" (Cboe white paper): **June 1986 to December 2018**, PUT volatility 9.95% against the S&P 500's 14.93%, a cumulative 1835% (about 9.5%/yr), and a higher Sharpe than the S&P 500 (in-sample, pre-launch). https://www.cboe.com/insights/posts/white-paper-shows-volatility-risk-premium-facilitated-higher-risk-adjusted-returns-for-put-index
  - Whaley (2002) for BXM.
- **Post-publication: the key number.** Cboe's own PUT factsheet (30 Nov 2026), from 2007:
  - **PUT 7.0%/yr, vol 10.7%, Sharpe 0.50, max drawdown -32.7%.**
  - **S&P 500 TR 10.6%/yr, Sharpe 0.59, max drawdown -50.9%.**
  - Last 10 years: PUT 8.0%/yr.

  The premium is real (lower beta, positive alpha against beta-matched equity), but the **Sharpe advantage did not survive publication**. https://cdn.cboe.com/resources/indices/factsheet/CboeGlobalIndices_PUT-Index.pdf

  CXO Advisory: from February 2006 to December 2015, PUT 6.6%/yr against the S&P 500 TR's 7.1%. https://www.cxoadvisory.com/equity-options/performance-of-cboe-putwrite-indexes
- **Costs and margin.**
  - Santa-Clara & Saretto (2009): bid-ask spreads and margin calls eat much of the apparent premium of OTM index puts. https://papers.ssrn.com/abstract=681643
  - At-the-money SPY/SPX monthly options cost a few percent of premium per side. The app's 2.5% half-spread for SPY is reasonable.
  - Capacity is no issue.
- **Volatile single names.** The evidence is against them.
  - The index VRP is largely a correlation-risk premium. Individual-stock options carry little or no variance risk premium (Driessen, Maenhout & Vilkov 2009, JF). https://ideas.repec.org/a/bla/jfinan/v64y2009i3p1377-1406.html
  - Lottery-like (high-skew) stock options have very negative average returns: a gap of 10% to 50% a week between skew-sorted portfolios. So *buying* calls on volatile names is costly, and writing them earns a premium that wide spreads largely absorb (Boyer & Vorkink 2014). https://ideas.repec.org/a/bla/jfinan/v69y2014i4p1485-1527.html
  - **0 of 24 delta-hedged equity-option anomaly portfolios stay profitable after trading costs**; 7 recover only with cost-mitigating rules. https://papers.ssrn.com/abstract=4806038
- **Realistic.** **Index put-write or buy-write: Sharpe 0.4 to 0.6 net, about the index's, with lower beta and a shallower drawdown. Single-name put-write: assume about 0 excess Sharpe after real spreads.**
- **App mapping: already in the app.**
  - `cash_secured_put`, `covered_call`, `wheel`, `vrp_put_write`, `bull_put_spread`, `trend_put_spread`, `iron_condor`, `filtered_iron_condor`, `iron_fly`, `jade_lizard`, `adaptive_overwrite`, `nontech_covered_calls`, `consensus_calls`, among others.
  - **Warning.** The lab's only deflated-Sharpe passes are `wheel` on XLV (Sharpe 3.40), and `cash_secured_put` on TLT (2.66) and GLD (2.71), all with **synthetic option prices**. Real put-writing indexes have Sharpe ratios of about 0.5. Those lab rows should be treated as a pricing-model artefact until checked against real chains or the Cboe PUT/BXM history. The Cboe index levels are a free daily benchmark the app could fetch to calibrate its synthetic pricer.

### 2.7 VIX term-structure timing

- **Best sources.**
  - Johnson (2017, JFQA): the VIX term-structure slope predicts variance-swap and VIX-futures returns.
  - Simon & Campasano (2014): the VIX futures basis predicts futures returns, so shorting in contango pays until a spike.
- **Out-of-sample and after costs.** Aragon, Mehra & Wahal (NBER w24575): VIX-futures momentum looks like +2.18%/month. Adjusted for the volatility premium it falls to about -0.39%/month, and after bid-ask costs to about -0.88%/month. https://www.nber.org/papers/w24575.pdf
- **Equity timing (hold SPY while VIX < VIX3M).** A practitioner heuristic with no peer-reviewed out-of-sample test that I found. **[weak]** The nearest public OOS test, a VIX-level regime switch for ETF momentum (August 2017 to June 2026), shows Sharpe 1.03 against 0.81 but is not significant (paired t-test p = 0.17). https://alphaarchitect.com/vix-trend-following-out-of-sample/
- **Realistic.** As an equity filter: Sharpe change of about 0, with cut drawdowns at the cost of missed rebounds. As a short-volatility trade: high Sharpe until a blow-up (February 2018).
- **Volatile names.** Index only.
- **App mapping: already in the app.**
  - `vix_term_structure`, `vix_spike_reversion`, `vrp_timing`, `lev_dip_contango`, `lev_sector_momentum` (VIX-term exit), and the generated rules' contango filter.
  - Lab: `vix_term_structure` -0.39 median Sharpe against buy-and-hold.
  - Trading VIX futures or ETPs (SVXY, VXX) **needs futures data the app lacks**: Cboe's VX settlement files are a possible free source but are not in the chain. The app also excludes volatility products on purpose.

### 2.8 Short-term reversal, IBS and RSI(2)

- **Academic short-term reversal.**
  - Blitz, Huij, Lansdorp & Verbeek, "Short-Term Residual Reversal" (1990-2008). **Raw reversal nets -0.26%/month** for stocks above the NYSE median, and an insignificant 0.15 to 0.29%/month for the 500 and 100 largest. **Residual reversal nets 0.67%/month (top 500, t = 2.77) and 0.81%/month (top 100, t = 3.03)**, with a break-even of about 50 bps a round trip. https://www.efmaefm.org/0EFMSYMPOSIUM/2012/papers/017_update.pdf
  - US reversal still earned 3.5%/yr gross in 2010-19 (Blitz 2020).
  - Blitz et al. (2023, JFE), on composite short-term signals: about 6% gross alpha per signal falls to about -2% at 25 bps a trip. A composite with low-turnover rules nets more than 6%, with **18 to 40% decay after publication**. https://alphaarchitect.com/2023/09/alpha-from-short-term-signals-may-survive-market-frictions/
- **Index-ETF dip rules (RSI(2), IBS, Double 7s).**
  - Practitioner rules. CXO's post-publication test of RSI(2) (2007-2009, SPY and XLK) was "mixed". https://www.cxoadvisory.com/technical-trading/out-of-sample-tests-of-bullish-regime-2-day-rsi-signals
  - IBS evidence is an arXiv preprint. https://arxiv.org/abs/2306.12434
  - **[weak]** Lab: `rsi2` -0.21, `ibs_reversion` -0.12 and `double_sevens` -0.11 median Sharpe against buy-and-hold. Their best rows have DSR near 0.
- **Realistic.**
  - Residual reversal in the 100 largest names: **Sharpe 0.3 to 0.6 long/short, gross of the post-2008 decay. Assume half for long-only.**
  - RSI(2)/IBS on SPY or QQQ: **0.3 to 0.6 standalone, with only about 20 to 30% time in market.** The value is as a low-correlation sleeve, not a stand-alone winner.
- **Costs.** Decisive. Twenty round trips a year at 2 to 3 bps is fine; daily reversal in 10 bps names is not.
- **Volatile names.** No. Reversal is strongest in illiquid names, but costs exceed it. The lab's `daily_reversal` blew up in 41 of 60 synthetic seeds.
- **App mapping: already in the app.**
  - `st_reversal` (raw, weekly), `daily_reversal`, `rsi2`, `ibs_reversion`, `double_sevens`, `bollinger`, `lev_dip_buyer`, `lev_dip_contango`, and the generated dip entries.
  - **Missing but buildable: residual reversal** (section 3).

### 2.9 Turn-of-month and other calendar effects

- **Turn-of-month.** Han, Han & Tian (2025, FRL), "The Disappearing Turn-of-Month Effect": it **"disappears entirely after 2001"**, likely because transaction costs fell. https://ideas.repec.org/a/eee/finlet/v71y2025ics1544612324014909.html Earlier persistence claims (McConnell & Xu 2008) predate this.
- **Pre-FOMC drift.** Essentially vanished after 2015 (Kurov, Wolfe & Gilbert 2021, FRL). https://ideas.repec.org/a/eee/finlet/v40y2021ics1544612320315956.html
- **Overnight versus intraday.** On SPY (1993-2020), buying the close and selling the open returned 717% gross but **-32% net** of the spread and a 1-cent commission. https://alphaarchitect.com/2020/06/trading-costs-wipe-out-the-overnight-return-anomaly/
- **Seasonality as a factor theme** fails Jensen-Kelly-Pedersen's replication.
- **Sell in May.** Its out-of-sample record is disputed. **[weak]**
- **Realistic.** **Incremental Sharpe of about 0.** Calendar rules only cut exposure, which mostly lowers return.
- **App mapping: already in the app.**
  - `turn_of_month`, `sell_in_may`, `lev_seasonal`; `gap_go` is the overnight idea.
  - Lab: `turn_of_month` -0.18 and `sell_in_may` -0.24 median Sharpe against buy-and-hold.
  - Recommendation: keep them as baselines only, and add no more calendar rules.

### 2.10 Quality and profitability

- **Best sources.**
  - Novy-Marx (2013), gross profitability. https://www.nber.org/papers/w15940
  - Asness, Frazzini & Pedersen, "Quality Minus Junk". AQR publishes the daily and monthly QMJ series. https://www.aqr.com/insights/datasets/quality-minus-junk-factors-monthly
- **Post-publication.**
  - Blitz (2020): US RMW 1.67%/yr in 2010-19, about half its pre-2010 level; the HXZ ROE factor 3.16%; ex-US profitability 4.28%, with no decay.
  - JKP: the quality theme replicates.
  - Novy-Marx & Velikov: low turnover, so costs are small.
- **Realistic.** **Long/short Sharpe 0.3 to 0.5 after publication. As a long-only tilt, +0 to 0.15 Sharpe, plus a good hedge for momentum and low volatility.**
- **Volatile names.** It helps there as an exclusion screen (drop the junk), but it needs fundamentals.
- **App mapping: needs data the app lacks** (point-in-time fundamentals). SEC EDGAR companyfacts is free and keyless with a User-Agent header, per `data-sources.md`. An ETF proxy (QUAL, since 2013) is buildable today but is not a test of the factor.

### 2.11 Value

- **Best sources.**
  - Fama & French (1992).
  - Post-publication: Hasler and Swedroe. The US value premium averaged 4.5%/yr in 1992-2016 against 5.1% before. 2017 to March 2020 was value's worst drawdown on record. Original HML may be biased upward by about 0.08%/month. https://alphaarchitect.com/2021/09/09/is-the-value-premium-smaller-than-we-thought/
  - Arnott et al. (2021, FAJ), "Reports of Value's Death". https://people.duke.edu/~charvey/Research/Published_Papers/P149_Reports_of_values.pdf
- **2010-19.** US HML -2.6%/yr.
- **Realistic.** **Post-publication Sharpe 0.1 to 0.3 long/short**, with decade-long droughts. It is best as a diversifier to momentum.
- **Volatile names.** Little relevance.
- **App mapping: needs data the app lacks** (fundamentals) for a true factor. `value_dividend_trend` (VTV, SCHD, DVY with a trend filter) is an ETF proxy already in the app.

### 2.12 Carry

- **Best source.** Koijen, Moskowitz, Pedersen & Vrugt (2018, JFE), "Carry": carry predicts returns in equities, bonds, currencies, commodities, Treasuries, credit and index options, but all carry strategies lose together in global recessions. https://www.nber.org/papers/w19325 A diversified multi-asset carry Sharpe of about 1.2 gross is reported in the paper. **[unverified: not on the fetched abstract page]**
- **Post-publication.** Currency carry was poor through the 2010s, and bond carry was hit in 2022. **[weak: I found no clean post-2013 replication]**
- **Realistic.** **0.2 to 0.5 for a single-asset-class carry sleeve.**
- **Volatile names.** Not applicable.
- **App mapping.**
  - Futures and FX carry: **needs futures and forward data the app lacks.**
  - **Treasury carry and curve rolldown: missing but buildable** from FRED `DGS2/DGS5/DGS10/DGS30` with `^IRX`, all already fetched (section 3).
  - `credit_curve_switch` reads the curve but times equities against bonds; it is not a carry rule.

### 2.13 Risk parity

- **Best sources.**
  - Qian (2005), Asness, Frazzini & Pedersen (2012).
  - Live: in the 10 years to September 2022, a risk-parity index returned 6.0% at 10.8% vol against a 60/40's 6.3% at 10.1%. The trailing year was -11.3% against -17.5%. https://www.advisorperspectives.com/articles/2022/09/27/risk-parity-funds-have-failed-to-work-as-advertised
- **Realistic.** **Sharpe 0.4 to 0.6, about a 60/40's after publication.** The unlevered inverse-vol version is just a bond-heavy portfolio, and 2022 showed the stock-bond correlation risk.
- **Costs.** Trivial.
- **Volatile names.** Inverse-vol weighting *of* volatile names is just a sizing method (fine).
- **App mapping: already in the app.** `risk_parity`, `lev_risk_parity`, `permanent_portfolio`, `sixty_forty`, `equal_weight`, and the `bm-blend` methods. Lab: `risk_parity` +0.03 median Sharpe against buy-and-hold.

### 2.14 Post-earnings-announcement drift

- **Best sources.**
  - Martineau (2022, Critical Finance Review), "Rest in Peace Post-Earnings Announcement Drift": the drift was gone from non-microcaps by 2006. https://cfr.ivo-welch.info/published/papers/martineau2021rest.pdf
  - Subrahmanyam's 2025 replication (2001-2024): t = 2.18 for all stocks, **t = 1.43 excluding microcaps**. https://anderson-review.ucla.edu/is-post-earnings-announcement-drift-a-thing-again
- **Realistic.** **About 0 in the liquid names a small account can trade**; any positive drift lives in microcaps with wide spreads.
- **App mapping: needs data the app lacks** (earnings dates: EDGAR 8-K Item 2.02, or a vendor calendar). Low expected value even with the data.

### 2.15 Pairs trading

- **Best sources.**
  - Gatev, Goetzmann & Rouwenhorst (2006).
  - Do & Faff (2010, FAJ), "Does Simple Pairs Trading Still Work?": a continuing downward trend in profitability. https://rpc.cfainstitute.org/research/financial-analysts-journal/2010/does-simple-pairs-trading-still-work
  - Do & Faff (2012): after commissions, impact and short fees, about 30 bps/month for refined-industry pairs and 24 bps for the top 30% by size, but **"largely unprofitable after 2002"**. https://strathprints.strath.ac.uk/41722/
- **Realistic.** **Sharpe 0 to 0.3 long/short; the app's long-only leg is weaker still.** **[weak]**
- **App mapping: already in the app.** `pairs_ratio_reversion` (long-only leg on ETF pairs). Lab: +0.09 median Sharpe against buy-and-hold, best row DSR 0.0002. Proper pairs need short selling, which the engine does not model.

### 2.16 Extras found along the way

- **Lottery or MAX stocks** (Bali, Cakici & Whitelaw 2011): the stocks with the largest recent daily gains underperform, and this drives much of the low-beta effect. Some of this is in the trading-frictions group that fails HXZ value-weighted tests. **[weak as a stand-alone; useful as a screen]** https://econpapers.repec.org/RePEc:eee:jfinec:v:99:y:2011:i:2:p:427-446 **Buildable from daily bars** as an exclusion filter for the HIGHRISK, BIOTECH and HIGHVOL pools.
- **Factor momentum on factor ETFs** (MTUM, QUAL, USMV, VLUE, SIZE; histories only since 2013): buildable. I did not verify its post-publication evidence. **[weak]**
- **Short-term trend in futures**: dead since about 2009 (2.1).

---

## 3. Mapping to the catalog, and the ranked list of additions

### 3.1 Status table

| Strategy family | Status | Catalog ids |
|---|---|---|
| Time-series momentum / trend (ETF) | **In app** | `tsmom`, `trend_ensemble`, `faber_gtaa`, `multi_tsmom_vol`, `managed_futures_trend`, `golden_cross`, `donchian`, `kama_trend`, `keltner_breakout`, `chandelier_breakout`, `atr_trail_reentry`, `gold_commodity_trend`, `bond_trend_rotation`, `gen_*` |
| Trend on true futures | Needs data (futures) | none |
| Cross-sectional momentum | **In app** | `xs_momentum`, `sector_rotation`, `sector_momentum_crash`, `accel_momentum`, `vol_scaled_momentum`, `beta_momentum_brake`, `intl_em_momentum`, `high52_momentum` **[weak]** |
| Residual momentum | **Missing, buildable** | none |
| Dual momentum | **In app** | `dual_momentum`, `diversified_dual_momentum`, `lev_dual_momentum`, `vaa_breadth` |
| Low volatility | **In app** | `low_vol_stocks`, `defensive_sector_rotation` |
| BAB (levered low-beta minus high-beta) | Not buildable as designed (needs shorts and margin) | `low_vol_stocks` is the long-only stand-in |
| Volatility targeting | **In app** | `vol_target`, `lev_tsmom_vol`, `vol_regime_leverage`, `gen_*` sizing |
| Index VRP (PUT/BXM) | **In app** (synthetic option prices) | `cash_secured_put`, `covered_call`, `wheel`, `vrp_put_write`, `collar`, spreads |
| VIX term-structure timing | **In app** | `vix_term_structure`, `vrp_timing`, `vix_spike_reversion`, `lev_dip_contango` |
| VIX futures carry (short-vol ETPs) | Needs data (VX futures), and excluded by design | none |
| Short-term reversal / IBS / RSI(2) | **In app** | `st_reversal`, `daily_reversal`, `rsi2`, `ibs_reversion`, `double_sevens`, `bollinger`, `lev_dip_buyer` |
| Residual short-term reversal | **Missing, buildable** | none |
| Calendar effects | **In app** | `turn_of_month`, `sell_in_may`, `lev_seasonal`, `gap_go` (overnight) |
| Quality / profitability | Needs data (fundamentals; EDGAR) | none |
| Value | Needs data (fundamentals) | ETF proxy `value_dividend_trend` |
| Carry: Treasuries | **Missing, buildable** (FRED curve) | none |
| Carry: FX, commodities, equity index | Needs data (forwards, futures curves, dividend yields) | none |
| Risk parity | **In app** | `risk_parity`, `lev_risk_parity` |
| PEAD | Needs data (earnings dates) | none |
| Pairs trading | **In app** (long-only leg) | `pairs_ratio_reversion` |
| Lottery / MAX screen | **Missing, buildable** | none |
| Factor-ETF momentum | **Missing, buildable** (short history) | none |

### 3.2 Missing but buildable, ranked by expected value

Expected value here means post-publication evidence strength times how much it adds to what the app already has (low correlation to the trend and momentum families), less the cost drag at the app's cost tiers.

1. **Residual momentum (stocks).**
   - **Evidence.** HXZ keep it, and Blitz-Huij-Martens find about twice raw momentum's risk-adjusted return (large-cap Sharpe 0.60 against 0.36), with smaller crashes.
   - **Build.** In `rotation.rs`, beside `xs_momentum`, on `LARGECAP` (and optionally `TECH` or `HIGHVOL`):
     1. At each month end, regress each name's last 36 months of monthly returns (or 756 daily bars) on SPY, optionally adding its sector SPDR as a second regressor; both are already in `ASSETS`.
     2. Score = sum of residuals from t-12 to t-2, divided by the residuals' standard deviation.
     3. Hold the top N equal-weight or inverse-vol, long-only.
   - Daily Yahoo bars suffice. Cost is low: monthly turnover at 3 bps.
2. **Residual short-term reversal (stocks).**
   - **Evidence.** Raw reversal fails after costs in large caps; the residual version nets 0.67 to 0.81%/month in the 100 to 500 largest (1990-2008). Expect 18 to 40% decay after publication.
   - **Build.** A variant of `st_reversal` on `LARGECAP` only, never the wide-spread pools:
     1. Each month (or every 2 to 4 weeks), compute the last 21-bar return net of beta times the SPY return (plus the sector-ETF term).
     2. Buy the bottom decile long-only, skipping one day before entry to avoid bid-ask bounce.
     3. Hold until the next rebalance, with a rank-hysteresis rule (buy rank 10 or better, sell when the rank falls past 25) to cut turnover, as the 2023 JFE paper did.
   - It is negatively correlated with momentum, so it is valuable in a blend.
3. **Treasury carry and rolldown rotation.**
   - **Evidence.** Koijen et al.: carry predicts bond returns, which gives a diversifier to the equity-heavy catalog. **[evidence moderate, and weak after 2013]**
   - **Build.** In `diversifiers.rs`, monthly:
     1. Compute carry for SHY, IEF and TLT, using the 2y, 5-7y and 20y+ points of the curve: yield minus `^IRX`, plus rolldown approximated from the curve slope (DGS2, DGS5, DGS10 and DGS30 are already FRED symbols in `sources.rs` and `fetch.rs`).
     2. Hold the highest carry-per-duration fund, or the T-bill when every carry is negative (an inverted curve).
     3. Optionally gate it with `bond_trend_rotation`'s momentum, since carry plus trend beats either alone in the literature.
4. **Lottery (MAX) exclusion screen for volatile names.**
   - **Evidence.** Weak as a factor, but it directly addresses the owner's preference for volatile stocks.
   - **Build.** Drop names whose maximum daily return over the last 21 bars is in the top quintile of the pool (`HIGHRISK`, `BIOTECH`, `HIGHVOL_POOL`) from the momentum or breakout strategies' candidate lists, as a guard option like the existing `guard.rs`.
5. **Factor-ETF momentum.**
   - **Evidence.** Weak and short.
   - **Build.** Hold the top 1 or 2 of MTUM, QUAL, USMV, VLUE, SIZE and SPY by 6 to 12 month return, monthly. This needs those symbols added to the fetch list; histories start around 2013.

The rest are not worth building now:
- Turn-of-month and FOMC variants (dead).
- Overnight variants (dead after costs).
- Single-name option-selling variants (no edge after real spreads).
- PEAD and quality, until EDGAR data is wired in. Quality would then be the top data-gated addition, ahead of value.

### 3.3 Tie-in to the lab's own results

The lab's walk-forward median Sharpe changes against buy-and-hold match the literature closely:
- trend, risk parity and vol targeting are about 0;
- calendar, RSI(2), IBS and dual momentum are slightly negative;
- low volatility is mildly positive.

The one place the lab disagrees with the published evidence is option selling. The synthetic-price rows have Sharpe ratios of 2.7 to 3.4, against real PUT-index Sharpe of 0.50 since 2007. That gap should be closed, by calibrating `bm-options` to Cboe's PUT and BXM daily index history, before any put-writing row is trusted or blended.
