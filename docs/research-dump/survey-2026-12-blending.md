# Blending many strategies without fooling yourself

> Web and code survey from 16 December 2026, written ahead of pull requests 17 to 21. It is not a lab round: no strategy was run for it. Facts from vendor pages and papers are as those sources stated them, and prices and limits may have changed since.

Research note for beefmaster (`crates/bm-blend`), December 2026. Research and code reading only; nothing in the repo was changed.

Evidence strength is marked on each claim:
- **[strong]**: peer-reviewed and replicated, or large samples.
- **[moderate]**: one good study, or a consistent practitioner record.
- **[weak]**: a blog post, a toy test, a vendor paper or a single short sample.
- **[lab]**: beefmaster's own results, from `docs/STRATEGY-LAB.md` and `docs/lab/`. Many of these are synthetic; this note says which.

---

## 0. The short answer to the owner's question

> "How much better do high-Sharpe strategies work on aggressive, volatile stocks, especially with options and different kinds of strategies?"

**They don't work better. On risk-adjusted terms they usually work worse, and the lab's own data already shows it.**

1. **Sharpe does not grow with volatility; drawdowns do.** A strategy that keeps a Sharpe of S on an asset with volatility σ has a compound excess growth of about `S·σ − σ²/2`. Its drawdowns grow roughly in proportion to σ. Growth is highest at σ = S: for a Sharpe-0.6 strategy that is about 60% volatility at full Kelly, and about 30% at the half-Kelly that the evidence recommends (section 2.6). Most "aggressive" names (COIN, MSTR, MARA, 3x ETFs) run at 70 to 120% volatility. That is already past the growth-maximising point for any Sharpe you can realistically count on, so the extra volatility reduces long-run wealth and deepens drawdowns. A volatile name is just leverage you can't turn down.
2. **The Sharpe does not survive the move.** In the lab's walk-forward tables (real prices, after costs), median out-of-sample Sharpe on the 4 index ETFs vs the 10 high-risk names was:
   - `rsi2`: 0.48 on the index ETFs, 0.07 on the high-risk names.
   - `ibs_reversion`: 0.61 vs −0.23.
   - `bollinger`: 0.27 vs 0.04.
   - `turn_of_month`: 0.39 vs 0.03.
   - Defined-risk spreads: −0.1 to −1.2 vs −0.3 to −2.1.

   Only `vol_target` (0.59 vs 0.57) and the trend rules held up, and the trend rules held up because they cut drawdown, not because they added return. **[lab, real prices]**
3. **The literature agrees.**
   - High-idiosyncratic-volatility stocks have "abysmally low" average returns (Ang, Hodrick, Xing and Zhang). **[strong]**
   - High-beta assets earn less per unit of risk (Frazzini and Pedersen, *Betting Against Beta*). **[strong]**
   - Only about 4% of listed US stocks account for all of the market's net wealth creation since 1926; the median stock trails T-bills (Bessembinder 2018). **[strong]** A strategy on one volatile stock is a bet on the skewed tail, and today's ticker list contains the winners by construction (survivorship).
4. **Options make it worse, not better, on single volatile names.**
   - The volatility risk premium that put-writing harvests is a feature of index options. Single-stock options carry a total variance premium of "about zero" for S&P 100 stocks, and a *positive* one (options cheap, so sellers lose) for Nasdaq 100 stocks (Schürhoff and Ziegler). **[moderate-strong]**
   - The lab's synthetic option model prices every non-SPY name at 1.1 × realised vol. That builds in a seller's premium that the real market does not pay on single stocks.
   - So the lab's best high-risk result, † `cash_secured_put` at Sharpe 0.77 vs 0.57 for buy-and-hold, should be treated as a model artifact until it is checked against real chains.
   - Bid-ask costs on single-name options are large. Retail traders lose about 5-9% per trade around earnings, 10-14% when expected volatility is high, and the spread alone is about 9-10% of the position (de Silva, Smith and So). **[strong]**
   - None of 17 gross-profitable delta-hedged option anomalies survived trading costs (SSRN 4806038). **[moderate]**
   - Margin calls turn short-strangle Sharpe from +0.47 to −0.31 (Santa-Clara and Saretto). **[strong]**
5. **Leveraged ETFs are not "volatile stocks with an edge".** Daily reset helps in trends and hurts in chop (arXiv 2504.20116). **[moderate]** Their deep drawdowns are what end strategies:
   - The worst six months of the S&P 500 index would have cost a 3x fund 90%. **[moderate, Nasdaq Dorsey Wright 2026]**
   - The lab's crash stress shows the same: held 3x funds lose 80-99% in every synthetic crash shape. **[lab, synthetic]**
   - Trend-filtered leverage (2x above the 200-day SMA, T-bills below) did raise Sharpe from 0.30 to 0.51 over 1928-2015, simulated and before switching costs (Gayed and Bilello). **[moderate]**
   - So leverage is safest applied to an index *through a risk overlay*. Picking volatile single names does not get you there.

**Practical rule for the app:** treat volatility as something to budget, not something to seek.
- Run high-Sharpe strategies on liquid indexes and diversified baskets.
- Lever up with the existing `Lever` overlay only to a fractional-Kelly cap computed from a *deflated* Sharpe.
- Let volatile single names in only as small, capped, risk-weighted sleeves.

---

## 1. What bm-blend does today (code read)

- **Weightings** (`lib.rs` `WeightMode`, computed in `alloc.rs` `weighted`): `Fixed`, `Equal`, `InverseVol` (trailing stdev of each sleeve's own equity), `Momentum` (tilt by trailing return) and `Family` (equal per strategy family, then equal or momentum within). None of them uses correlations: there is no covariance, minimum-variance, ERC, HRP or Kelly weighting.
- **Overlays**:
  - `Guard`: drawdown stop to cash or another node.
  - `Lever`: volatility target, drawdown brake and borrow spread. `MAX_LEVER = 2`, above 1 is lab-only.
  - `Caps` (`caps.rs`): per-underlying and per-sector caps, with leveraged ETFs mapped to their index.
  - `Members`: concentrate or breadth.
  - Rebalance cadence plus a no-trade `band`.
- **Search** (`search.rs`, `search_wf.rs`):
  - Enumerates every 1..`max_sleeves` subset of candidates, up to `MAX_SETS = 4,096`, times regime filters and risk-off sides. In-sample/out-of-sample split by `is_frac`.
  - A walk-forward variant re-picks on a rolling or anchored window and can hold the top K picks.
  - The default score is `Aggressive = sharpe + cagr/0.20`, which rewards raw CAGR and so favours volatile sleeves.
  - **No multiple-testing correction is applied to the ranking.** A deflated Sharpe exists, but in `bm-lab` (`crates/bm-lab/src/target.rs::deflated_sharpe`, used by the zoo), not in bm-blend.
- **Templates** (`templates.rs`): regime switches on SPY over pools of "survivor" strategies, core plus satellite, a levered pool, and an idle-cash trend sleeve.

### What the lab already found (most relevant results)

| Finding | Source | Strength |
|---|---|---|
| Zoo, 2008-2026, yearly walk-forward over 311 put-free real-price rows: equal-weight top 10 by trailing Sharpe had Sharpe **0.99**. Inverse-vol had 0.92, risk-parity/min-corr 0.90, correlation-greedy 0.84, all eligible rows equal weight 0.90, SPY 0.73. Fancier weights did **not** beat equal weight. | `docs/lab/zoo/zoo.md` | lab, real prices, 18 yearly points (wide intervals: 0.52-1.37) |
| Ranking by trailing CAGR gave 20.6% CAGR but drew 57% of its profit from synthetic option rows. In the holdout it collapsed without MU/NVDA (26.5% to 12.4%) and was at the 99th percentile of random sets on return but the 58th on Sharpe: survivor bias. | zoo, `bm-lab study` | lab, real prices |
| Of 1,564 rows, 3 pass the deflated Sharpe test (all synthetic-priced puts). The best of 1,564 no-skill rows is expected to show annual Sharpe of about 1.84. | zoo | lab |
| In-sample to out-of-sample Sharpe decay from grid search: `rsi2` 1.03 to 0.31, `bollinger` 1.00 to 0.17, `donchian` 0.69 to 0.17. Walk-forward picks beat the catalog defaults on only 13-21 of 37 symbols. | Headline finding 4 | lab, real prices |
| Pool size: Sharpe rises from k=1 to k=10-20, then is flat to 50; worst drawdown keeps falling (72%, 41%, 32%, 29%). Ranking *within* survivors is noise (Spearman about 0.1). | Round 20 | lab, **synthetic** |
| The best no-hindsight pick is a Sharpe shrunk toward the mean by trading days, `m + (s−m)·d/(d+20)`. It beat the plain trailing Sharpe on fresh paths (+0.06, CI +0.04 to +0.09). Chasing trailing 5-year CAGR failed (0.05 Sharpe, 52% DD). | Rounds 24-25 | lab, **synthetic**, pre-registered |
| Day-trading the blends: half a basis point per side costs about 15 points of CAGR a year. | Day-trading check | lab, synthetic |

The lab has independently rediscovered the main results of the academic literature below: 1/N is hard to beat, selection bias dominates, and shrinkage helps. The gaps are covariance-aware de-duplication, multiple-testing gates inside the blend search, and Kelly-consistent sizing.

---

## 2. Allocation methods: what holds up out of sample

### 2.1 Equal weight (1/N)
- **Evidence**: DeMiguel, Garlappi and Uppal (2009) tested 14 optimisers on 7 datasets. None consistently beat 1/N on Sharpe, certainty-equivalent return or turnover. Mean-variance needs about **3,000 months of data for 25 assets, and 6,000 for 50**, to beat 1/N. **[strong]** https://ideas.repec.org/a/oup/rfinst/v22y2009i5p1915-1953.html
- **Counterpoint**: Kritzman, Page and Turkington (2010) argue that the failure comes from rolling-mean return estimates. Optimising the *covariance* alone, or with any sensible prior on returns, beats 1/N. **[moderate]** https://rpc.cfainstitute.org/research/financial-analysts-journal/2010/in-defense-of-optimization-the-fallacy-of-1n
- **Forecast-combination analogue**: the "forecast combination puzzle". Simple averages beat estimated optimal weights because the weights are estimated with error (Smith and Wallis 2009; Claeskens et al.). **[strong]** https://econpapers.repec.org/RePEc:bla:obuest:v:71:y:2009:i:3:p:331-355 , https://arxiv.org/pdf/1505.00475
- **Verdict**: the default. Its weakness is redundancy. Ten near-copies of one QQQ trend rule get 10/N of the money. That matters greatly when AI researchers generate thousands of variants.

### 2.2 Inverse volatility
- Uses only variances, which are far easier to estimate than means. Errors in means matter roughly 20 times as much as errors in variances (Ziemba's 20:2:1 ratio for means : variances : covariances; MacLean, Thorp and Ziemba). **[moderate]** https://www.stat.berkeley.edu/~aldous/157/Papers/Good_Bad_Kelly.pdf
- Volatility targeting raises Sharpe for risk assets (equities, credit) and cuts the left tail. It does little for bonds, FX and commodities. The mechanism is the leverage effect (Harvey et al., Man AHL). **[strong]** https://www.man.com/maninstitute/the-impact-of-volatility-targeting
- **Caveat**: the "volatility-managed portfolio" alpha of Moreira and Muir mostly disappears in real time across 103 strategies, except momentum, ROE and BAB (Cederburg et al. 2020). **[strong]** https://alphaarchitect.com/does-portfolio-timing-based-on-volatility-signals-outperform-buy-and-hold/
- In the lab, inverse-vol scored 0.92 vs 0.99 for equal weight: no better. **[lab]**
- **Verdict**: keep it. It matters more when sleeve volatilities differ by 3x or more, which is the case once volatile single names sit next to index strategies. It still ignores correlation.

### 2.3 Risk parity / equal risk contribution (ERC)
- ERC equalises each sleeve's contribution to portfolio variance. Unlike inverse-vol, it uses correlations, so correlated sleeves share one risk budget.
- In Lopez de Prado's own Monte Carlo setup with ERC added, ERC had the lowest out-of-sample variance (0.060), then HRP (0.068), then inverse-variance (0.094). **[weak: blog replication]** https://symbolmanipulation.substack.com/p/essay-6-a-better-benchmark-for-hierarchical
- Risk-parity portfolios suffer when correlations flip, for example a positive stock-bond correlation in an inflation shock (T. Rowe Price, citing Page and Panariello). **[moderate]** https://www.troweprice.com/content/dam/ide/articles/pdfs/2018/q4/when-diversification-fails.pdf
- **Verdict**: the best "next step" after inverse-vol, *provided the covariance is shrunk* (2.5). It needs a solver, but a simple fixed-point iteration is enough for ≤ 50 sleeves.

### 2.4 Hierarchical risk parity (HRP)
- Lopez de Prado (2016): cluster by correlation distance, order (quasi-diagonalise), then split risk by recursive bisection. It needs no matrix inversion. In Monte Carlo it had lower out-of-sample variance than the critical line algorithm (CLA) and inverse-variance. **[moderate: author's own simulation]** https://papers.ssrn.com/abstract=2708678
- Independent tests are mixed, and many are theses or short samples:
  - ERC beat HRP in the replication above.
  - A 2025 Latin-American equity study showed HRP ≈ 1/N on Sharpe (−0.278 vs −0.274), with slightly lower volatility and drawdown. **[weak]** https://www.arxiv.org/pdf/2509.03712
- **Why it still matters here**: HRP's *clustering step* is the useful idea for a pool of thousands of AI-generated, often near-duplicate strategies. Grouping strategies so each cluster gets one risk budget is what keeps 40 QQQ-trend variants from swamping the blend. Rob Carver's "handcrafting" does the same with a hand-built hierarchy. He finds that for trend rules, *speed* separates rules more than rule type does. **[moderate, practitioner]** https://qoppac.blogspot.com/2023/05/clustering-trading-rule-p.html
- **Verdict**: implement the clustering and use simple weights inside it: equal across clusters, inverse-vol within. Don't expect HRP's recursive bisection to beat ERC.

### 2.5 Minimum variance, and mean-variance with shrinkage
- The sample covariance of N sleeves over T days is noisy once N is a sizeable fraction of T. With 252-day lookbacks and 50 sleeves it is badly conditioned. Ledoit-Wolf shrinkage toward a constant-correlation target cuts tracking error and raises the realised information ratio. **[strong]** https://econ-papers.upf.edu/en/onepaper.php?id=691
- Long-only constraints act as a form of shrinkage (Jagannathan and Ma 2003). That is why constrained minimum-variance is usually sane. **[strong, known result; not fetched]**
- **Mean-variance with estimated means**: don't. Use expected returns only as a shrunk prior, for example equal Sharpe for all sleeves, which turns the problem into something close to risk parity. The lab's "tilted to last year's winners" (0.83) and "top by CAGR" methods are exactly the return-estimation step that DeMiguel et al. say fails. **[strong + lab]**
- **Verdict**: minimum-variance with a shrunk covariance is a reasonable *defensive* mode. It tends to load on low-vol defensive sleeves, which is consistent with the low-risk anomaly. Full mean-variance is not worth adding.

### 2.6 Kelly and fractional Kelly
- Kelly maximises long-run growth. For a strategy with excess return μ and volatility σ, the optimal exposure is `f* = μ/σ² = S/σ`, and growth at f* is `r + S²/2`.
- **Overbetting is asymmetric.** At 2× Kelly growth falls to the risk-free rate; beyond that it turns negative. In a blackjack example, full Kelly has a one-in-three chance of halving before doubling; half Kelly an 11% chance, for 75% of the growth (MacLean, Thorp and Ziemba). **[strong]** https://www.stat.berkeley.edu/~aldous/157/Papers/Good_Bad_Kelly.pdf
- **Parameter uncertainty argues for shrinking the bet** in proportion to the uncertainty (Baker and McHale 2013). **[strong]** https://ideas.repec.org/a/inm/ordeca/v10y2013i3p189-199.html
- **What this means for volatile stocks**: with a *true* Sharpe of 0.5, Kelly exposure on an 80%-vol stock is 0.625×; half Kelly is 0.31×. Holding it at 1× is roughly 3× half-Kelly, which is overbetting. And the true Sharpe after deflation is usually well below the backtested one.
- **Verdict**: use Kelly as a **ceiling on gross exposure, not a weighting rule**. Set `max_gross ≤ κ · S_deflated / σ_blend` with κ ≤ 0.5. This would sit naturally inside `Lever`.

### 2.7 Online / regret-based ensembles (exponentiated gradient, Hedge, universal portfolios)
- These come with worst-case guarantees: they track the best constant-rebalanced mix in hindsight. In practice they are fragile:
  - The guarantees ignore transaction costs. Li and Hoi's survey calls costs "the most important and unavoidable issue" and assumes them away. **[strong, survey]** https://arxiv.org/pdf/1212.2129
  - The famous mean-reversion online strategies (PAMR, OLMAR) look good mostly because of the benchmark datasets, and "may fail even in favorable market conditions" with costs (arXiv 1909.04327). **[moderate]** https://www.arxiv.org/abs/1909.04327
- The positive academic case for tilting toward recent winners among strategies is **factor momentum**: 65 factors, time-series factor momentum Sharpe 0.84, robust to costs (Gupta and Kelly 2019). **[strong, but for economically motivated factors]** https://alphaarchitect.com/2019/06/03/is-factor-momentum-really-everywhere/
- Factor momentum relies on factors being real premia. For backtest-mined strategies, the lab found that trailing-return ranking mostly concentrates in lucky survivors (rounds 24-25: the growth pool scored 0.05). **[lab, synthetic + real]**
- **Verdict**: if added, use a slow, heavily regularised multiplicative-weights update (learning rate small enough that weights move a few percent a month), with a floor at equal weight and turnover charged. Expect it to roughly match equal weight. Treat it as an experiment arm, not a default.

### 2.8 Meta-labelling
- A secondary classifier decides whether to take a primary signal, and how big. On E-mini futures (2011-2019, real tick data), a random-forest meta-model raised the out-of-sample precision of a Bollinger and an SMA-cross rule, from 0.17 to 0.20 and from 0.48 to 0.54 (Hudson and Thames / Joubert). **[moderate, one dataset, vendor]** https://hudsonthames.org/does-meta-labeling-add-to-signal-efficacy/
- Practitioner toy tests found meta-labelling *lowered* average Sharpe and widened dispersion when the primary was itself an ML model trained on the same features. **[weak]** https://www.quantconnect.com/forum/discussion/14706/why-meta-labeling-is-not-a-silver-bullet/
- **Verdict**: plausible for the catalog's rule-based primaries (rsi2, donchian), with regime features. It adds a model with its own overfitting surface and needs purged cross-validation. Low priority for bm-blend. If tried, run it as a sleeve-level "take/skip" filter tested through the same walk-forward and deflation gates.

### 2.9 Mixing vs integrating
- Combining *signals* into one portfolio beats combining separate *portfolios*: about 1% a year more excess return and a 40% higher information ratio in long-only multi-factor tests (AQR, Fitzgibbons et al.). It also nets opposing trades. **[moderate, vendor]** https://www.ai-cio.com/news/factor-investing-allocation-vs-integration/
- bm-blend runs each sleeve as its own sub-account, so a buy in one sleeve and a sell in another both pay costs. Netting at the blend level, as the paper-broker replay already does by diffing targets, should be counted in backtests too.

---

## 3. Selection bias: the main way a strategy farm fools itself

With hundreds or thousands of AI-generated strategies, **selection bias outweighs every allocation choice above.**

- **Deflated Sharpe ratio** (Bailey and Lopez de Prado 2014): compare the best Sharpe against the expected maximum of N no-skill trials, adjusting for skew, kurtosis and length. The lab already uses it in the zoo: 3 of 1,564 rows survive. **[strong]** https://papers.ssrn.com/abstract=2460551
- **Probability of backtest overfitting via CSCV** (Bailey, Borwein, Lopez de Prado and Zhu): split the history into S blocks. For every half/half combination, find the in-sample best configuration and record where it ranks out of sample. PBO is the share of combinations in which it lands below the median. **[strong]** https://papers.ssrn.com/abstract=2326253
- **Harvey-Liu haircut**: adjust the t-stat for the number of tests. Marginal Sharpe ratios get haircut heavily; very high ones only mildly. A flat 50% haircut is a rough rule of thumb, too harsh on top ratios. **[strong]** https://www.man.com/maninstitute/backtesting
- **Real-world decay**: anomaly returns fall 26% out of sample and 58% after publication (McLean and Pontiff, 97 predictors). **[strong]** https://rpc.cfainstitute.org/research/cfa-digest/2016/06/does-academic-research-destroy-stock-return-predictability-digest-summary
- **Protocol**: pre-register, count every trial, and keep a holdout nothing selects on (Arnott, Harvey and Markowitz 2019). **[strong]** https://people.duke.edu/~charvey/Research/Published_Papers/P138_A_backtesting_protocol.pdf

**Where bm-blend is exposed.** `search::run` ranks up to 4,096 sets × regime rules × risk-off sides on the in-sample window. The reported best is the maximum of thousands of correlated tries, and nothing in `search.rs` or `search_wf.rs` reports the trial count or deflates the score. The out-of-sample column helps, but if users pick by eye from the top of the OOS column too, the OOS window becomes part of the selection.

---

## 4. Highly correlated strategies, and when adding more stops helping

- **The arithmetic**: for N strategies with equal Sharpe S, equal vol and average pairwise correlation ρ, the equal-risk blend has

  `S_p = S · sqrt( N / (1 + (N−1)ρ) )`, which tends to `S / sqrt(ρ)` as N grows.

  - At ρ = 0.5 the ceiling is 1.41·S, and N = 10 already gets 1.35·S.
  - At ρ = 0.2 the ceiling is 2.2·S, and N = 20 gets about 1.9·S.
  - Beyond the point where `(N−1)ρ ≫ 1`, more strategies add almost nothing; only *uncorrelated* ones do.
- **Effective number of bets**: Carver measures it directly. Long-only instrument portfolios deliver about 4 independent bets however many instruments; trend following across about 100 instruments delivers about 9. Adding rule *variants* adds only about 2 independent bets in total. **[moderate, practitioner]** https://qoppac.blogspot.com/2023/03
- **Fund-of-funds evidence**: a small number of funds captures most of the diversification benefit; adding more can worsen skew and kurtosis ("diworsification"; Lhabitant and Vicin, 6,000+ hedge funds). **[moderate]** https://ideas.repec.org/a/ris/jofitr/1342.html
- **The lab agrees** (synthetic): Sharpe is flat from k = 10-20 to 50, while drawdown keeps falling a little. **[lab]**
- **Correlations are not stable in a crisis**:
  - US vs non-US equity correlation is about +0.87 in the worst 1% of months and about −0.17 in the best 1%.
  - Hedge fund correlations jump by about 33 points in crises (T. Rowe Price summary). **[moderate]**
  - August 2007: crowded, similar quant portfolios unwound together (Khandani and Lo). **[strong]** https://www.nber.org/papers/w14465
  - Strategies an AI farm builds from the same catalog on the same symbols will be crowded *with each other*.
- **Practical handling**:
  1. Cluster by trailing return correlation, preferably on **downside** returns or crisis-window returns, not full-sample ones.
  2. Give each cluster one risk budget.
  3. Inside a cluster keep at most a few members, chosen by shrunk Sharpe, not raw.
  4. Report the blend's effective N, for example `(Σw)² / Σw²` on cluster risk weights, or the participation ratio of the correlation eigenvalues. Warn the user when "30 sleeves" are really 3 bets.
  5. Cap per underlying (already in `caps.rs`). Leveraged ETFs already map to their index, which is right.

---

## 5. Capacity and turnover

- Most equity anomalies under about **50% one-sided monthly turnover** survive costs when built to mitigate them; few above it do. A buy/hold band is the best simple fix (Novy-Marx and Velikov 2016). **[strong]** https://www.nber.org/papers/w20721
- Bm-blend already has the band (`Weighting.band`, `Lever.band`).
- Trade partially toward the target ("aim in front of the target"; Garleanu and Pedersen 2013) rather than all the way. **[strong]** https://www.nber.org/papers/w15205
- **The lab's numbers point the same way**:
  - Capping rules at 300% turnover a year and scoring net of 10 bps per side was the most robust walk-forward pick (round 18).
  - Half a basis point per side destroyed the day-traded blends.
  - Costs explained much of the spread structures' losses: without option costs the pmcc, calendar and filtered condor on SPY improve from 0.22 to 0.94, 0.25 to 1.09 and 0.52 to 0.92.
- **Capacity** is not modelled: fills are at the next open, with fixed basis points by tier. For a paper app that is fine, but volatile small names (tier 10 bps) and their options (8% half-spread) are where capacity bites first. A real account trading MARA weeklies would see wider effective spreads than any fixed number.
- **Option spreads**: effective spreads can be well below quoted ones if trades are timed. Muravyev and Pearson find a quoted spread of 8.1 cents but an effective 1.3 cents for timed trades, on liquid names. **[moderate]** https://www.cxoadvisory.com/equity-options/timing-option-trades-to-suppress-trading-frictions/ That applies to liquid underlyings and professional execution, not to retail market orders on illiquid strikes.

---

## 6. Regime switching

- **Evidence is mixed and cost-sensitive.**
  - A three-state Markov-switching model gave the best out-of-sample certainty-equivalent return on US stocks/bonds/bills (8.7% vs 7.5% for the no-predictability benchmark at 60 months). **With high transaction costs, the no-predictability benchmark won** (8.3% vs 6.6%) (Guidolin and Hyde, 1953-2009). **[moderate]** https://igier.unibocconi.eu/sites/default/files/media/publication/414.pdf
  - A 2-state statistical jump model with a switching penalty beat both buy-and-hold and an HMM on the S&P 500, DAX and Nikkei. For the S&P 500, 1990-2023 out of sample at 10 bps: Sharpe 0.68 vs 0.48, max drawdown 27% vs 55%. The penalty keeps turnover at 44% a year, vs 141% for the HMM (arXiv 2402.05272). **[moderate, one paper; tuned on a validation window]** https://arxiv.org/html/2402.05272v2
  - Momentum crashes are partly forecastable: they come in "panic states", after declines, at high volatility and in rebounds. Dynamic scaling roughly doubles momentum's Sharpe (Daniel and Moskowitz). **[strong]** https://www.nber.org/papers/w20439
- **Bm-blend's regime layer** (SMA/VIX filters, `confirmed` switch confirmation, three-state, guard) is in line with what works:
  - Use slow signals, require confirmation (the jump-penalty idea), and apply them to the index rather than to each stock.
  - The lab's stress tests show monthly rules are too slow for V-shaped crashes, and in chop the leveraged rotation rules whipsawed to drawdowns over 75%. **[lab, synthetic]**
- **Recommendation**: add a switch penalty and count switches as trials. Each extra regime rule multiplies the search space (section 3). Prefer one robust regime signal, such as trend plus VIX with confirmation, over a search across many.

---

## 7. Volatile single stocks, leveraged ETFs and options overlays: the detail

### 7.1 Does a high Sharpe carry over to volatile names?
- **Scale argument**: Sharpe is invariant to leverage, so in principle a Sharpe-1 strategy on SPY at 3x looks the same as one on a 3x-vol stock. Three things break that equivalence, all against the volatile name:
  1. **Idiosyncratic risk is uncompensated.** In the cross-section, high-volatility, high-beta and lottery stocks earn *less* per unit of risk (Ang et al.; Frazzini and Pedersen). **[strong]** https://www.nber.org/papers/w10852 , https://www.nber.org/papers/w16601
  2. **Jumps.** Earnings gaps and news jumps break the assumptions of mean-reversion and stop-based rules. The lab's mean-reversion collapse on the high-risk names (rsi2 0.48 to 0.07, ibs 0.61 to −0.23) is the pattern to expect. **[lab, real prices]**
  3. **Costs per trade are higher** (10 bps vs 2 bps in the lab, and option half-spreads of 8% vs 2.5%).
- **Skew and survivorship.** The lab universe is today's tickers. Bessembinder's 4% result means the realised B&H Sharpe of 0.57 on COIN/MSTR/PLTR et al. is flattered by selection. Any long-biased strategy on them inherits that. **[strong + lab caveat]**
- **Compounding.** CAGR ≈ Sσ − σ²/2. At σ = 80%, a Sharpe of 0.4 gives about 0% excess compound growth, while the same Sharpe at 20% vol gives +6%. A strategy that "keeps its Sharpe" on a volatile stock can still make less money and draw down far more.

### 7.2 Leveraged ETFs
- In theory, daily-reset ETFs have *positive* expected compounding under independent returns, more with trends and negative in mean-reverting, choppy regimes. Fees and costs take about 0.8-1.0 points a year (arXiv 2504.20116). **[moderate]** https://arxiv.org/pdf/2504.20116
- Historically:
  - A 3x S&P fund would have lost 71% in the week of Black Monday 1987 and 90% in the worst six months.
  - TQQQ-like exposure was still 62% below its 2000 peak while QQQ was up 416% (simulated, Nasdaq Dorsey Wright, Feb 2026). **[moderate]** https://dorseywright.nasdaq.com/research/bigwire/2026/02/09/02-09-2026/leverage-fund-study-the-good-the-bad-and-the-ugly
- A trend filter on leveraged index exposure improves Sharpe (0.30 to 0.51, simulated, before switching costs; Gayed and Bilello). **[moderate]** https://www.cxoadvisory.com/volatility-effects/leveraging-the-u-s-stock-market-based-on-sma-rules/
- In the lab, only the leveraged rules that cut exposure hard survived the crash shapes (`vol_regime_leverage`, `lev_dip_buyer`, `lev_tsmom_vol`), and they gave up most of the bull. **[lab, synthetic]**
- **Verdict**: index leverage behind a trend/volatility overlay is defensible. Volatile single stocks held through, or 3x single-stock ETFs, are not.

### 7.3 Options overlays
- **Index put-writing / covered calls** earn the equity premium plus a volatility risk premium.
  - Cboe's PUT and BXM have higher long-run Sharpe ratios than the S&P 500. **[moderate, exchange marketing]** https://www.cboe.com/insights/posts/key-cboe-benchmark-indexes-using-spx-options-offer-strong-risk-adjusted-returns/
  - The lab's model reproduces `^PUT` closely: 6.5% vs 6.8% CAGR, Sharpe 0.40 vs 0.38. **[lab, validated at the money]**
  - Covered calls also carry an *uncompensated* short-reversal exposure from convexity that adds risk without return (Israelov and Nielsen, AQR). **[strong]** https://www.aqr.com/insights/research/journal-article/covered-calls-uncovered
  - The lab agrees: covered-call sleeves did not protect in crashes.
- **Single-stock options**: the premium sellers count on is about zero for large caps, and *negative for sellers* for Nasdaq 100 stocks. Systematic variance has a negative price, but idiosyncratic variance has a large positive one (Schürhoff and Ziegler: S&P 100 index VRP −15%/month vs constituents +3.7%, insignificant; Nasdaq 100 constituents +9.6%, significant). **[moderate-strong]** https://repec.cepr.org/repec/cpr/ceprdp/DP8268.pdf
  - The lab's "1.1 × realised vol" pricing therefore *invents* a seller's edge on every non-SPY name, largest on the most volatile ones.
  - Results such as † `cash_secured_put` on the high-risk names (Sharpe 0.77, beating B&H on 6 of 9) should be labelled model-dependent until checked on real chains.
- **Costs and margin**:
  - Margin calls can flip short-option Sharpe negative (a near-maturity strangle went from 0.47 to −0.31). Bid-ask spreads take 4-7% a month off short puts (Santa-Clara and Saretto). **[strong]** https://escholarship.org/content/qt0499w44p/qt0499w44p_noSplash_a53c67820225e4ebff79454eb60c5447.pdf
  - None of 17 gross-profitable delta-hedged option anomalies stays profitable after costs; cost-aware design rescues 7. **[moderate]** https://papers.ssrn.com/abstract=4806038
  - Retail option buyers on volatile names around earnings lose 10-14% (de Silva, Smith and So). **[strong]** https://mitsloan.mit.edu/ideas-made-to-matter/retail-investors-lose-big-options-markets-research-shows
- **Verdict**: options overlays belong on **indexes and broad ETFs**. On volatile single names they add cost and model risk, not Sharpe. The lab's defined-risk spreads were negative almost everywhere after costs, and worst on the high-risk names (−1 to −2 Sharpe).

---

## 8. Recommendations for bm-blend

Ordered by expected value for an AI strategy farm.

1. **Selection-bias gate on every search result** (`search.rs`, `search_wf.rs`).
   - Count the trials: candidate sets × regime rules × risk-off sides × weightings × caps.
   - Report the deflated Sharpe of each ranked blend. Move `deflated_sharpe` from `bm-lab/src/target.rs` into bm-blend.
   - Add a CSCV PBO estimate over the candidate matrix: per-blend daily returns already exist after one run of each strategy. Split into, for example, 16 blocks and report PBO.
   - Replace the default `Aggressive` score with the lab's shrunk Sharpe `m + (s−m)·d/(d+20)`, which won its pre-registered fresh-path test.
   - This is the single biggest protection when "hundreds or thousands" of strategies are blended.
2. **Correlation-cluster weighting and de-duplication** (`lib.rs` `WeightMode::Cluster`, computed in `alloc.rs` `weighted` from the same trailing `ratios` windows the other modes read).
   - Cluster sleeves by correlation distance: single or average linkage, a fixed threshold such as ρ > 0.7, or a fixed number of clusters.
   - Give each cluster an equal risk budget, inverse-vol within it.
   - Report the effective number of bets.
   - Use the same clustering in `search.rs` to keep at most one or two members per cluster in the candidate pool before enumeration. That also shrinks the 4,096-set search.
   - Optional second mode: ERC on a Ledoit-Wolf-shrunk covariance. Skip HRP's bisection; the evidence doesn't favour it over ERC.
3. **Kelly-consistent gross exposure cap** (`lib.rs` `Lever`, applied in `alloc.rs` where the vol target scales the split).
   - Add `kelly_frac` (default 0.5 or less) so that gross ≤ `kelly_frac · S_shrunk / σ_trailing`, where S is the blend's *deflated or shrunk* Sharpe, not the backtest Sharpe.
   - Apply the same rule per sleeve, so a sleeve on an 80%-vol name is automatically small.
   - This puts a number on "volatile stocks are already leverage" and stops over-betting.

Also worth doing (lower priority):
- **Downside or crisis-window correlations** for clustering, plus a check that reports the blend's correlation in the worst 5% of SPY days.
- **A volatility-bucket report**: for every catalog strategy, out-of-sample Sharpe, Calmar and cost drag by underlying-volatility bucket. That answers the owner's question in-app, with the lab's own data.
- **Real-chain validation flag**: for non-index option sleeves, show "model premium, no single-stock volatility risk premium in real data" next to every † number.
- **Netting across sleeves**: charge costs on the blend's net trade, not on each sleeve's gross trade, in `combine` and `replay`. This matters as the sleeve count grows.
- **Online-learning arm** (multiplicative weights with a floor at 1/N), run only as a pre-registered experiment against equal weight.
- **Meta-labelling**: last. It brings its own overfitting surface.

---

## Sources

Papers and articles (fetched or found in search, December 2026):
- DeMiguel, Garlappi, Uppal (2009), *Optimal versus naive diversification*: https://ideas.repec.org/a/oup/rfinst/v22y2009i5p1915-1953.html
- Kritzman, Page, Turkington (2010), *In defense of optimization*: https://rpc.cfainstitute.org/research/financial-analysts-journal/2010/in-defense-of-optimization-the-fallacy-of-1n ; summary: https://reasonabledeviations.com/notes/papers/defense_optimisation
- Smith and Wallis (2009), forecast combination puzzle: https://econpapers.repec.org/RePEc:bla:obuest:v:71:y:2009:i:3:p:331-355 ; Claeskens et al.: https://arxiv.org/pdf/1505.00475
- Lopez de Prado (2016), HRP: https://papers.ssrn.com/abstract=2708678
- HRP vs ERC replication (blog): https://symbolmanipulation.substack.com/p/essay-6-a-better-benchmark-for-hierarchical
- HRP on Latin-American equities (2025): https://www.arxiv.org/pdf/2509.03712
- Ledoit and Wolf, *Honey, I shrunk the sample covariance matrix*: https://econ-papers.upf.edu/en/onepaper.php?id=691
- MacLean, Thorp, Ziemba, *Good and bad properties of the Kelly criterion*: https://www.stat.berkeley.edu/~aldous/157/Papers/Good_Bad_Kelly.pdf
- Baker and McHale (2013), Kelly under parameter uncertainty: https://ideas.repec.org/a/inm/ordeca/v10y2013i3p189-199.html
- Li and Hoi, *Online portfolio selection: a survey*: https://arxiv.org/pdf/1212.2129
- Mean-reversion online portfolio strategies, empirical: https://www.arxiv.org/abs/1909.04327
- Gupta and Kelly, *Factor momentum everywhere*: https://alphaarchitect.com/2019/06/03/is-factor-momentum-really-everywhere/
- Meta-labelling evidence: https://hudsonthames.org/does-meta-labeling-add-to-signal-efficacy/ ; critique: https://www.quantconnect.com/forum/discussion/14706/why-meta-labeling-is-not-a-silver-bullet/
- AQR, integrate vs mix: https://www.ai-cio.com/news/factor-investing-allocation-vs-integration/
- Bailey and Lopez de Prado, *Deflated Sharpe ratio*: https://papers.ssrn.com/abstract=2460551
- Bailey et al., *Probability of backtest overfitting*: https://papers.ssrn.com/abstract=2326253
- Harvey and Liu, *Backtesting* (haircut): https://www.man.com/maninstitute/backtesting
- McLean and Pontiff (2016): https://rpc.cfainstitute.org/research/cfa-digest/2016/06/does-academic-research-destroy-stock-return-predictability-digest-summary
- Arnott, Harvey, Markowitz, backtesting protocol: https://people.duke.edu/~charvey/Research/Published_Papers/P138_A_backtesting_protocol.pdf
- Carver, instrument diversification: https://qoppac.blogspot.com/2023/03 ; clustering trading rules: https://qoppac.blogspot.com/2023/05/clustering-trading-rule-p.html
- Lhabitant and Vicin, hedge fund diversification: https://ideas.repec.org/a/ris/jofitr/1342.html
- T. Rowe Price, *When diversification fails*: https://www.troweprice.com/content/dam/ide/articles/pdfs/2018/q4/when-diversification-fails.pdf
- Khandani and Lo, August 2007: https://www.nber.org/papers/w14465
- Novy-Marx and Velikov (2016), anomalies and trading costs: https://www.nber.org/papers/w20721
- Garleanu and Pedersen (2013), dynamic trading: https://www.nber.org/papers/w15205
- Muravyev and Pearson, option trading costs: https://www.cxoadvisory.com/equity-options/timing-option-trades-to-suppress-trading-frictions/
- Harvey et al., *The impact of volatility targeting*: https://www.man.com/maninstitute/the-impact-of-volatility-targeting
- Cederburg et al. (2020), volatility-managed portfolios: https://alphaarchitect.com/does-portfolio-timing-based-on-volatility-signals-outperform-buy-and-hold/
- Guidolin and Hyde, Markov switching vs VAR: https://igier.unibocconi.eu/sites/default/files/media/publication/414.pdf
- Statistical jump model regime signals: https://arxiv.org/html/2402.05272v2
- Daniel and Moskowitz, *Momentum crashes*: https://www.nber.org/papers/w20439
- Ang, Hodrick, Xing, Zhang, idiosyncratic volatility: https://www.nber.org/papers/w10852
- Frazzini and Pedersen, *Betting against beta*: https://www.nber.org/papers/w16601
- Bessembinder (2018), *Do stocks outperform Treasury bills?*: https://econpapers.repec.org/RePEc:eee:jfinec:v:129:y:2018:i:3:p:440-457
- Leveraged ETF compounding: https://arxiv.org/pdf/2504.20116
- Nasdaq Dorsey Wright, leverage fund study (2026): https://dorseywright.nasdaq.com/research/bigwire/2026/02/09/02-09-2026/leverage-fund-study-the-good-the-bad-and-the-ugly
- Gayed and Bilello, SMA leverage: https://www.cxoadvisory.com/volatility-effects/leveraging-the-u-s-stock-market-based-on-sma-rules/
- Israelov and Nielsen, *Covered calls uncovered*: https://www.aqr.com/insights/research/journal-article/covered-calls-uncovered
- Cboe benchmark indexes: https://www.cboe.com/insights/posts/key-cboe-benchmark-indexes-using-spx-options-offer-strong-risk-adjusted-returns/
- Schürhoff and Ziegler, variance risk in index vs stock options: https://repec.cepr.org/repec/cpr/ceprdp/DP8268.pdf
- Santa-Clara and Saretto, *Option strategies: good deals and margin calls*: https://escholarship.org/content/qt0499w44p/qt0499w44p_noSplash_a53c67820225e4ebff79454eb60c5447.pdf
- Option anomalies after transaction costs: https://papers.ssrn.com/abstract=4806038
- de Silva, Smith, So, retail options around earnings: https://mitsloan.mit.edu/ideas-made-to-matter/retail-investors-lose-big-options-markets-research-shows

Not fetched and cited from general knowledge (verify before quoting): Jagannathan and Ma (2003), constraints as shrinkage.

Repo files read: `crates/bm-blend/src/{lib.rs, alloc.rs, caps.rs, search.rs, search_wf.rs, templates.rs}`, `crates/bm-lab/src/target.rs` (deflated Sharpe), `docs/STRATEGY-LAB.md`, `docs/lab/zoo/zoo.md`.
