# Beefmaster research (B0)

Research input for the B0 phase in [ROADMAP.md](ROADMAP.md). It covers the strategy catalog, Yahoo
Finance data access, options math, backtesting method, crate and library choices, and the agent
design. Facts were checked on **2026-12-08**. The Yahoo endpoints were probed live with `curl` on
that date. Crate and npm versions come from the crates.io and npm registry APIs on that date.

**Scope change since VISION.md.** This document assumes the revised plan: a local Tauri 2 desktop
app with a simulated broker and paper money, Yahoo Finance as the only data source, and five
Claude Haiku agents driven through the local `claude` CLI. No real-money trading. The older docs
mention Cloudflare and Alpaca. Those parts are superseded and should be updated separately.

Conventions used below:
- `adj` = Yahoo `adjclose` (split- and dividend-adjusted). `close` = Yahoo `close` (split-adjusted only).
- "YD" = backtestable with free Yahoo daily OHLCV, plus index series such as `^VIX` and `^IRX`.
- "Overlay" = suits an LLM-judgment overlay (regime call, veto, parameter choice, or ticker selection).
- All parameters are defaults. The agents may propose changes only inside the ranges given.

---

## 0. Conflicts with the existing hard rules (decide before B1)

These come up repeatedly in the catalog. Each needs an explicit owner decision recorded in the risk engine config.

1. **Max position 5% of equity** (ARCHITECTURE-SKETCH). Every allocation baseline (SPY, 60/40, GTAA, dual
   momentum) holds 20-100% in one ETF. Proposal: the risk engine allows a separate allow-list of
   broad index ETFs (SPY, VTI, IEF, AGG, EFA, VNQ, DBC, BIL, SHY) with a higher cap. Single stocks keep the 5% cap.
2. **No shorting.** Pairs trading, Jegadeesh-Titman long-short and TSMOM short legs are not allowed.
   Use long/flat variants live. The full variants may run in the backtester for research only.
3. **"Options only as defined-risk spreads."** A covered call is covered by stock. A cash-secured put is
   covered by cash. Neither is a spread, and neither uses margin. Their max loss is bounded (stock to zero).
   Decide whether "defined risk" includes fully collateralized single legs. Until then, catalog them as research-only.
4. **No orders in the first or last 10 minutes.** This conflicts with strategies that trade at the close
   (Connors RSI(2), BXM roll). In the simulator, model a "close" fill as the 15:50 ET price or the next open.

---

## 1. Strategy catalog (36 strategies, plus 15 added in section G, 11 in section H and 40 in section I)

Legend for each entry: **Src** = origin and citation. **Rules** = entry, exit and sizing. **Data** = data required.
**YD** = Yahoo daily OHLCV is enough. **Pit** = known pitfalls. **LLM** = overlay suitability.

Shared definitions:
- `SMA(n)` = arithmetic mean of the last n closes. `EMA(n)`: α = 2/(n+1). Wilder smoothing: α = 1/n.
- `RSI(n)` (Wilder 1978): `U` = max(Δclose, 0) and `D` = max(−Δclose, 0), each smoothed with Wilder's α.
  RS = U/D and RSI = 100 − 100/(1+RS). Seed with the SMA of the first n values.
- `TR` = max(H−L, |H−C₋₁|, |L−C₋₁|). `ATR(n)` = Wilder-smoothed TR.
- Monthly signal = the last trading day of the month. The fill happens at the next session's open unless stated otherwise.
- Cash earns the T-bill rate: `^IRX` / 100, annualized. Accrue it daily as (1+y)^(1/252) − 1.

### A. Baselines and allocation

**S01 Buy-and-hold SPY (primary baseline)**
- Src: Sharpe, W. (1991) "The Arithmetic of Active Management", *FAJ* 47(1). VISION.md requires this baseline.
- Rules: buy 100% SPY on day 1 and hold. Reinvest dividends (use `adj`). No exits.
- Data: SPY daily `adj` from 1993-01-29. For a longer history use `^GSPC` (price only, no dividends, daily data back to 1927)
  or `VFINX` (total return, from 1984-12-31).
- YD: yes. Pit: `^GSPC` excludes dividends (about 2%/yr understated). Always compare strategies against SPY `adj`, not `close`.
- LLM: no. This is the yardstick.

**S02 Equal-weight universe (second baseline)**
- Src: DeMiguel, Garlappi & Uppal (2009) "Optimal Versus Naive Diversification: How Inefficient Is the 1/N
  Portfolio Strategy?", *RFS* 22(5).
- Rules: hold 1/N of each allow-listed ticker. Rebalance monthly, or when any weight drifts more than 25% relative.
- Data: daily `adj` for the universe. YD: yes.
- Pit: **survivorship bias**. Today's allow-list contains only the survivors. See §4.3.
- LLM: no.

**S03 60/40**
- Src: practitioner standard. Long-run evidence: Ilmanen, A. (2011) *Expected Returns*, Wiley.
- Rules: 60% SPY and 40% AGG. Rebalance monthly (default) or annually. Optional threshold band of ±5 percentage points.
- Data: AGG from 2003. For longer histories use IEF (2002) or `VBMFX` (1986) as the bond leg. YD: yes.
- Pit: 2022 showed positive stock-bond correlation. Results depend on which bond proxy you pick.
- LLM: no.

**S04 Permanent Portfolio**
- Src: Browne, H. (1987) *Why the Best-Laid Investment Plans Usually Go Wrong*.
- Rules: 25% each in SPY, TLT, GLD and BIL (or SHY). Rebalance annually, or when any sleeve goes outside 15-35%.
- Data: GLD from 2004. YD: yes. Pit: short history for the ETFs. LLM: no.

**S05 Faber GTAA (10-month SMA timing)**
- Src: Faber, M. (2007) "A Quantitative Approach to Tactical Asset Allocation", *Journal of Wealth
  Management* 9(4). Updated 2013 on SSRN 962461.
- Rules: five sleeves at 20% each: VTI (US stocks), EFA (foreign stocks), IEF (10y Treasuries), VNQ (REITs) and DBC
  (commodities). At month-end, hold a sleeve if its month-end price is above its 10-month SMA of
  month-end prices. Otherwise put that sleeve's 20% in BIL or cash. Faber's paper uses price, not total return.
- Defaults: lookback 10 months (allowed range 6-12). Monthly checks only.
- Data: monthly closes, which can be computed from daily data. Use `interval=1mo` or resample daily bars. YD: yes. DBC starts 2006, VNQ starts 2004.
- Pit: Yahoo's `1mo` bars are calendar-month bars stamped on the first of the month. Resample daily bars yourself to get
  true last-trading-day closes. Whipsaw is the main cost.
- LLM: weak. The LLM could pick the sleeve set, but the rule is the whole point.

**S06 Dual Momentum (Antonacci GEM)**
- Src: Antonacci, G. (2014) *Dual Momentum Investing*, McGraw-Hill. Also Antonacci (2012) SSRN 2042750.
- Rules: monthly. Compute 12-month total return (`adj`) for SPY, an international ETF (ACWX, or EFA for longer history) and BIL.
  Absolute filter: if SPY's 12-month return is at or below BIL's, hold AGG (bonds). Otherwise apply the relative step: hold whichever of SPY and ACWX
  has the higher 12-month return. Allocation is 100% to one ETF.
- Defaults: lookback 12 months (range 6-12). No skip month.
- Data: monthly `adj`. YD: yes (ACWX from 2008, EFA from 2001).
- Pit: the 12-month lookback is heavily data-mined, so test 6-12 months together. Trades are lumpy (100% switches). The 2020 V-shaped recovery was missed.
- LLM: no.

**S07 Risk parity (unlevered)**
- Src: Qian, E. (2005) "Risk Parity Portfolios", PanAgora. Maillard, Roncalli & Teïletche (2010) "The Properties of
  Equally Weighted Risk Contribution Portfolios", *JPM* 36(4).
- Rules: (a) naive inverse-volatility: wᵢ ∝ 1/σᵢ. (b) equal risk contribution (ERC): solve wᵢ(Σw)ᵢ = wⱼ(Σw)ⱼ for all i, j.
  Use cyclical coordinate descent: for each i, wᵢ ← [−(Σw)₋ᵢ + √((Σw)₋ᵢ² + 4Σᵢᵢ·b/N)]/(2Σᵢᵢ), then normalize.
  Here (Σw)₋ᵢ excludes the i term. Repeat until the change is under 1e-10.
- Defaults: universe SPY, TLT, IEF, GLD, DBC. σ from the 60-day stdev of daily `adj` returns. Covariance from 252 days.
  Rebalance monthly. **No leverage.** Commercial risk parity is levered, and Beefmaster is not.
- Data: daily `adj`. YD: yes.
- Pit: unlevered risk parity is mostly bonds. It is fragile when rates rise, as in 2022. Covariance estimates are noisy.
- LLM: weak.

**S08 Volatility targeting (overlay on any strategy)**
- Src: Moreira & Muir (2017) "Volatility-Managed Portfolios", *JF* 72(4). Harvey, Hoyle, Korgaonkar, Rattray, Sargaison and
  Van Hemert (2018) "The Impact of Volatility Targeting", *JPM* 45(1).
- Rules: exposure wₜ = min(1, σ_target / σ̂ₜ₋₁). σ̂ is the annualized EWMA vol: σ̂²ₜ = λσ̂²ₜ₋₁ + (1−λ)rₜ²×252, with λ = 0.94.
  You can use a 20-day realized stdev instead. Put the remainder in cash. Rebalance only when |w_new − w_old| > 0.10.
- Defaults: σ_target = 12% (range 8-15%). The cap of 1.0 is a hard rule (no leverage).
- Data: daily `adj`. YD: yes.
- Pit: the result depends on the cap. Capped at 1.0, it mainly cuts exposure in crashes. Turnover costs add up.
- LLM: no. This should be a mechanical layer under every strategy.

### B. Trend and momentum

**S09 SMA crossover (golden cross 50/200)**
- Src: Brock, Lakonishok & LeBaron (1992) "Simple Technical Trading Rules and the Stochastic Properties of Stock
  Returns", *JF* 47(5). They tested variable-length MA rules (1/50, 1/150, 5/150, 1/200, 2/200).
- Rules: long when SMA(50) > SMA(200). Flat (cash) when SMA(50) < SMA(200). A simpler variant: long when close > SMA(200).
- Data: daily `adj`. YD: yes.
- Pit: published results weaken after 1990 (Sullivan, Timmermann & White 1999 *JF*, data-snooping). Signals lag.
  Index-level tests do not transfer to single stocks.
- LLM: moderate. An LLM can veto entries around known event risk.

**S10 MACD**
- Src: Appel, G. (2005) *Technical Analysis: Power Tools for Active Investors*. The indicator dates from the late 1970s.
- Rules: MACD = EMA(12) − EMA(26) of close. Signal line = EMA(9) of MACD. Histogram = MACD − signal.
  Buy when MACD crosses above the signal line. Sell or go flat when it crosses below. Optional filter: only take longs when MACD > 0 or close > SMA(200).
- Data: daily. YD: yes.
- Pit: needs about 100 bars of warm-up for the EMAs to converge. Whipsaws a lot in ranges. Weak standalone evidence.
- LLM: moderate (as a confirmation input).

**S11 Donchian / Turtle breakout (long-only variant)**
- Src: Donchian, R. (1960s), channel rule. Turtle rules: Faith, C. (2003) "The Original Turtle Trading Rules"
  (free PDF). Faith (2007) *Way of the Turtle*, McGraw-Hill.
- Rules: N = 20-day Wilder ATR. Unit size = (1% of equity) / (N × point value). For stocks, point value = 1 per share.
  - System 1: enter on a close above the 20-day high. Skip the signal if the previous S1 breakout would have been a winner.
    Exit on a close below the 10-day low.
  - System 2: enter above the 55-day high. Exit below the 20-day low.
  - Stop at entry − 2N. Add one unit every ½N of favorable move, up to 4 units. Raise all stops to 2N below the latest add.
- Data: daily OHLC. YD: yes.
- Pit: designed for diversified futures. On single equities the edge is weak. The "skip after winner" filter is path-dependent, so implement it exactly.
  The 1% risk unit must still pass the 5% position cap.
- LLM: low.

**S12 Time-series momentum (TSMOM)**
- Src: Moskowitz, Ooi & Pedersen (2012) "Time Series Momentum", *JFE* 104(2).
- Rules: monthly. Signal = sign of the trailing 12-month excess return (asset return − T-bill return).
  Position size = 40% / σ̂ₜ₋₁, where σ̂ is the annualized ex-ante vol: σ̂²ₜ = 261 Σᵢ (1−δ)δⁱ (rₜ₋₁₋ᵢ − r̄ₜ)², with δ chosen so that the center of mass δ/(1−δ) = 60 days.
  Hold one month. Beefmaster variant: long/flat, and cap each asset at 1/N of equity instead of 40%/σ leverage.
- Universe for YD: SPY, EFA, EEM, IEF, TLT, GLD, DBC, UUP, VNQ.
- Data: daily `adj`. YD: yes (for the ETF proxies, not the futures used in the paper).
- Pit: without leverage and shorting, the "crisis alpha" mostly disappears. The 12-month lookback is chosen after the fact.
- LLM: low.

**S13 Cross-sectional momentum (Jegadeesh-Titman)**
- Src: Jegadeesh & Titman (1993) "Returns to Buying Winners and Selling Losers", *JF* 48(1). They tested J, K ∈ {3, 6, 9, 12}.
  The academic standard is "12-1": formation over t−12 to t−2, skipping the most recent month.
  Crash risk: Daniel & Moskowitz (2016) "Momentum Crashes", *JFE* 122(2).
- Rules: monthly. Rank the universe by 12-1 return. Hold the top decile (or quintile) equal-weight for K = 1 month.
  Overlapping-portfolio variant: K = 6, with 1/6 of capital replaced each month. Long-only for Beefmaster.
- Data: daily `adj` for 100+ stocks. YD: price yes, universe **no**. Yahoo has no delisted tickers and no historical index membership.
- Pit: severe survivorship bias with today's S&P 500 list (see §4.3). High turnover. Momentum crashes in rebounds (2009, 2020).
- LLM: good. The LLM can screen the top-decile names and veto those with known one-off news, such as M&A targets.

**S14 52-week-high momentum**
- Src: George & Hwang (2004) "The 52-Week High and Momentum Investing", *JF* 59(5).
- Rules: monthly. Rank by close / 252-day high. Hold the top 30% equal-weight for 6 months, using overlapping portfolios. Long-only.
- Data: daily. YD: price yes, universe has the same survivorship caveat. Pit: same as S13. LLM: good (screening).

**S15 Sector rotation momentum**
- Src: Moskowitz & Grinblatt (1999) "Do Industries Explain Momentum?", *JF* 54(4).
- Rules: monthly. Rank the 11 SPDR sector ETFs (XLB, XLC, XLE, XLF, XLI, XLK, XLP, XLRE, XLU, XLV, XLY) by 6-month or 12-month `adj` return.
  Hold the top 3 equal-weight. Absolute filter: a sector holds only if its return beats BIL. Otherwise that slot goes to cash.
- Data: daily `adj`. Most sectors start 1998. XLRE starts 2015 and XLC starts 2018. YD: yes. No survivorship issue, since ETFs persist.
- Pit: few assets, so results depend on the lookback. LLM: good (macro narrative veto).

### C. Mean reversion

**S16 Connors RSI(2)**
- Src: Connors, L. & Alvarez, C. (2008) *Short Term Trading Strategies That Work*, TradingMarkets.
- Rules: universe SPY, QQQ, IWM, DIA or liquid stocks. Filter: close > SMA(200). Entry: RSI(2) < 10 (strict variant: < 5).
  Buy at the close. Exit: close > SMA(5), sell at the close. Connors' tests found that stops hurt results, so there is no stop.
  Size: fixed fraction. The risk engine applies its own stop anyway.
- Data: daily. YD: yes.
- Pit: the "buy at the close" fill uses information from that same close (see §0.4 and §4.2). Model it as a fill at the next open, or at a price
  near 15:50. The edge has decayed since publication. Without stops there is a fat left tail.
- LLM: good. The LLM can veto a dip when the cause is fundamental (earnings miss, fraud) rather than noise.

**S17 Bollinger Band reversion**
- Src: Bollinger, J. (2001) *Bollinger on Bollinger Bands*, McGraw-Hill.
- Rules: mid = SMA(20). Bands = mid ± 2σ(20), using the population stdev of closes. %b = (C − lower)/(upper − lower).
  Buy when close < lower band and close > SMA(200). Exit when close ≥ mid, or after 10 days.
- Data: daily. YD: yes.
- Pit: in strong trends, price "walks the band", so a falling knife can keep falling. Bollinger himself sells bands as a context tool, not a signal.
- LLM: good (same veto as S16).

**S18 Short-term reversal (weekly losers)**
- Src: Lehmann, B. (1990) "Fads, Martingales, and Market Efficiency", *QJE* 105(1). Jegadeesh, N. (1990) *JF* 45(3).
- Rules: weekly. Buy the bottom decile of 5-day returns in a liquid large-cap universe. Hold 5 days, equal weight. Long-only.
- Data: daily. YD: price yes, universe has survivorship bias.
- Pit: turnover is extreme, so the result is very cost-sensitive. Include ≥ 5 bps slippage per side. Large-cap profits are close to the costs.
- LLM: good (news screen).

**S19 Pairs trading (distance method)**
- Src: Gatev, Goetzmann & Rouwenhorst (2006) "Pairs Trading: Performance of a Relative-Value Arbitrage Rule",
  *RFS* 19(3). Cointegration variant: Vidyamurthy, G. (2004) *Pairs Trading*, Wiley. Engle & Granger (1987) *Econometrica*.
- Rules: formation over 12 months. Normalize each stock to a cumulative total-return index starting at 1.
  Pair each stock with the partner that minimizes the sum of squared deviations (SSD). Trade over the next 6 months.
  Open (long the cheaper leg, short the dearer leg, dollar-neutral) when the normalized spread exceeds 2× its formation-period stdev.
  Close when the prices cross. Close any open pair at the end of the trading period.
- Data: daily `adj`. YD: yes for prices.
- Pit: **requires shorting**, so it is research-only per §0.2. A long-only half is just a mean-reversion trade.
  Profits fell sharply after 2002 (Do & Faff 2010 *FAJ*). Pairs can de-cointegrate permanently.
- LLM: moderate (sanity-checking the economic link between pair members).

### D. Calendar and seasonality

**S20 Turn-of-the-month**
- Src: Ariel, R. (1987) "A Monthly Effect in Stock Returns", *JFE* 18(1). Lakonishok & Smidt (1988) *RFS* 1(4).
- Rules: hold SPY from the close of the 4th-to-last trading day of the month through the 3rd trading day of the next month. Otherwise hold cash.
- Data: daily plus an exchange calendar. YD: yes. Pit: small edge, so costs dominate. The effect may have decayed. LLM: no.

**S21 Sell in May (Halloween indicator)**
- Src: Bouman & Jacobsen (2002) "The Halloween Indicator...", *AER* 92(5).
- Rules: hold SPY November-April. Hold BIL May-October. YD: yes. Pit: in-sample significance is fragile, and it gives up bull summers. LLM: no.

### E. Sizing and filters (modules, not standalone strategies)

**S22 Kelly sizing**
- Src: Kelly, J. L. (1956) "A New Interpretation of Information Rate", *Bell System Technical Journal* 35(4).
  Thorp, E. (2006) "The Kelly Criterion in Blackjack, Sports Betting, and the Stock Market", *Handbook of Asset and Liability Management*.
- Rules: discrete bet: f* = p − (1−p)/b, where b = average win / average loss. Continuous: f* = (μ − r)/σ².
  Multi-asset: f* = Σ⁻¹(μ − r). Use **¼ to ½ Kelly** and clamp to [0, risk-engine cap].
- Data: the strategy's own trade statistics. YD: yes.
- Pit: μ estimation error makes full Kelly ruinous. In-sample estimates are inflated. Never let Kelly raise a size beyond the risk caps.
- LLM: no. The LLM must never choose the size. Conviction can only scale the fraction *down*.

**S23 VIX regime filter**
- Src: Whaley, R. (2000) "The Investor Fear Gauge", *JPM* 26(3). Term structure as a signal: Simon & Campasano (2014)
  "The VIX Futures Basis", *J. Derivatives* 21(3). Cboe VIX white paper (methodology).
- Rules (filters applied to other strategies):
  - (a) Risk-off when `^VIX` > 30. Reduce equity exposure to 50%, or block new short-premium options trades.
  - (b) Term structure: ratio = `^VIX` / `^VIX3M`. Backwardation (ratio > 1.0) means stress, so block premium selling and halve long-equity size.
  - (c) IV rank for premium-selling entries: IVR = (VIXₜ − min₂₅₂)/(max₂₅₂ − min₂₅₂). Sell premium only when IVR > 30.
- Data: `^VIX` daily from 1990-01-02 (verified). `^VIX3M` from 2006-07, `^VIX9D` (verified), `^VIX6M` from 2008, `^VVIX` from 2007,
  `^SKEW` from 1990. YD: yes.
- Pit: VIX measures SPX implied vol. Do not use it as the vol for single stocks. Thresholds are in-sample choices.
- LLM: moderate (explaining the regime, not setting it).

**S24 Low-volatility tilt**
- Src: Baker, Bradley & Wurgler (2011) "Benchmarks as Limits to Arbitrage...", *FAJ* 67(1). Frazzini & Pedersen (2014)
  "Betting Against Beta", *JFE* 111(1).
- Rules: monthly. Hold the lowest-vol quintile (252-day stdev of daily returns) of the universe, equal-weight or inverse-vol.
- Data: daily. YD: price yes, universe has survivorship bias. ETF proxy: USMV (from 2011) or SPLV (from 2011).
- Pit: hidden rate sensitivity, since low-vol stocks behave like bond proxies. LLM: moderate.

**S25 Post-earnings-announcement drift (PEAD)**
- Src: Ball & Brown (1968) *JAR* 6(2). Bernard & Thomas (1989) "Post-Earnings-Announcement Drift", *JAR* 27.
- Rules: after an earnings release, buy if the surprise is in the top decile. Surprise = (actual − consensus) / price, or the
  3-day abnormal return around the announcement. Hold 60 trading days.
- Data: earnings dates and estimates. Yahoo `quoteSummary` modules `earningsHistory` and `calendarEvents` cover only the last
  ~4 quarters, with no point-in-time history. **YD: no**, except an approximation that uses the 3-day return around
  known dates.
- Pit: drift has shrunk sharply in large caps since the 2000s. LLM: **strong**. Reading the release and judging surprise quality is the LLM's natural job.

**S26 LLM news/sentiment overlay**
- Src: Lopez-Lira & Tang (2023) "Can ChatGPT Forecast Stock Price Movements? Return Predictability and Large Language
  Models", SSRN 4412788. Look-ahead risk: Glasserman & Lin (2023) "Assessing Look-Ahead Bias in Stock Return Predictions
  Generated by GPT Sentiment Analysis", arXiv 2309.17322.
- Rules: score each headline as −1, 0 or +1. Take or keep a position only when the base strategy signal agrees. A negative score vetoes.
- Data: headlines. Yahoo `v1/finance/search` returns recent news only. There is **no historical news archive**, so YD: no.
  It can only be evaluated forward, in paper trading.
- Pit: **LLM memorization**. Any backtest over dates inside the model's training window is contaminated, because
  the model may "know" what happened next. Only forward paper results count. LLM: this is the overlay itself.

### F. Options (all on SPY or SPX unless noted; 100 multiplier)

Options strategies share these defaults: DTE measured in calendar days. Strikes chosen by Black-Scholes delta (§3). Fills at mid ± half-spread (§4.4).
"Manage" = close at 50% of max profit, or at 21 DTE, whichever comes first. This is the practitioner convention popularized by tastytrade.
It is not academically established, so treat it as a parameter.
General references: Natenberg, S. (2015) *Option Volatility and Pricing*, 2nd ed. McMillan, L. (2012) *Options as a Strategic
Investment*, 5th ed. Hull, J. *Options, Futures, and Other Derivatives* (11th ed. 2021).
Theory for premium selling (the variance risk premium): Carr & Wu (2009) "Variance Risk Premiums", *RFS* 22(3).
Bondarenko, O. (2014) "Why Are Put Options So Expensive?", *Quarterly Journal of Finance* 4(3).

**For every options strategy, YD = "synthetic only"**: Yahoo serves only the *current* chain. Historical backtests must price
options with BSM from `^VIX`-derived or realized vol (§3.8). The calibration targets are `^PUT` (daily history from 1996, verified).
`^BXM`, `^CNDR`, `^CLL` and `^PPUT` return **only the latest bar, with no history** (verified 2026-12-08), so they cannot serve as targets.

**S27 Covered call / buy-write (BXM)**
- Src: Cboe BXM methodology (introduced 2002, backfilled to 1986). Whaley, R. (2002) "Return and Risk of CBOE Buy Write
  Monthly Index", *J. Derivatives* 10(2).
- Rules: hold 100 shares per contract. On the monthly expiration date (3rd Friday), sell a 1-month call at the strike nearest
  to and at or above the underlying (ATM). Hold to expiry. Settle, then write the next call.
  Variants: 30-delta strike (BXMD-style); 30-45 DTE with the "manage" rule.
- Data: the chain for live use. Synthetic history with σ = VIX (§3.8). Calibration: compare against Cboe's published BXM history (Cboe website, not Yahoo).
- Pit: caps upside and keeps the full downside. Early-assignment risk on ITM calls just before ex-dividend dates (§3.5).
  Synthetic pricing at VIX overstates the premium for OTM calls, because the call-side skew is lower than ATM vol.
- LLM: moderate (skip writing ahead of known catalysts).

**S28 Cash-secured put / PutWrite (PUT)**
- Src: Cboe S&P 500 PutWrite Index (PUT): sells a 1-month ATM SPX put each month, collateralized by T-bills. Yahoo `^PUT` has daily history from 1996-08-02.
- Rules: hold cash equal to K × 100 per contract. Sell the ATM (or 25-30 delta) put with 30-45 DTE. Manage, or hold to expiry.
  If assigned, either sell the shares or move to S29.
- Data: as S27. Validate the synthetic engine against `^PUT` (target: annual tracking error < 3%).
- Pit: crash exposure is the same as long stock. Short vega and short gamma. Not a "defined-risk spread" (§0.3). LLM: moderate.

**S29 The Wheel**
- Src: practitioner (forum and broker education). No academic source. It is economically S28 followed by S27.
- Rules: sell a 30-delta CSP at 30-45 DTE, managed. If assigned, sell a 30-delta covered call with strike ≥ cost basis
  (cost basis = put strike − premiums collected). Repeat until called away, then start over with puts.
- Data: as S27/S28. YD: synthetic.
- Pit: the "strike ≥ cost basis" rule can leave you holding a falling stock with almost no call premium.
  Return accounting must include the unrealized stock loss. LLM: moderate (ticker selection).

**S30 Vertical spreads (credit and debit)**
- Src: McMillan (2012) chapters on spreads. This was the 2023 Beefmaster target (bull put credit spreads).
- Rules, bull put credit spread: sell a 30-delta put and buy a put 5 (SPY) or 50 (SPX) points lower, around 10-15 delta.
  DTE 30-45. Manage at 50% of the credit, or at 21 DTE. Stop when the mark reaches 2× the credit received.
  Max loss = width − credit. Size so that max loss ≤ 1-2% of equity per trade.
  Debit spread (bull call): buy a 50-60 delta call, sell a 25-30 delta call, 30-60 DTE. Exit at +50-100% of the debit, or at −50%.
- Data: chain. YD: synthetic. Each leg needs its own skew-adjusted vol (§3.8). With flat vol, credit put spreads look too cheap.
- Pit: pin risk at expiry if the price is between the strikes. Assignment of the short leg. A 50% stop converts the payoff into a loss-capped but path-dependent one.
- LLM: good (direction, timing, avoiding earnings and event dates).

**S31 Iron condor**
- Src: McMillan (2012). Cboe CNDR index (methodology on cboe.com; no Yahoo history).
- Rules: a short put spread plus a short call spread. Short strikes at 16 delta, wings 5-10 points further out
  (around 5-8 delta). DTE 30-45. Manage at 50% / 21 DTE. Stop at 2× credit. Max loss = max(widths) − total credit.
- Data: chain. YD: synthetic with skew (§3.8).
- Pit: short gamma and tail risk. One wide move erases many wins, so the win rate is a misleading metric. LLM: moderate (event avoidance).

**S32 Long straddle / strangle (and the short versions)**
- Src: Natenberg (2015), volatility trading chapters.
- Rules, long: buy an ATM call and put (straddle), or 25-delta call and put (strangle). Use 30-60 DTE before a known catalyst.
  Exit after the event or at 50% loss. The short straddle/strangle is **naked, so it is forbidden**. The defined-risk equivalents are the
  iron butterfly (short ATM straddle plus wings) and S31.
- Data: chain plus event dates. YD: synthetic. Synthetic data misses earnings IV crush, so it fails for event trades.
- Pit: implied vol usually exceeds subsequent realized vol (the VRP), so long premium loses on average. LLM: good (event judgment).

**S33 Calendar (time) spread**
- Src: McMillan (2012). Natenberg (2015).
- Rules: sell a front-month ATM option (≈30 DTE) and buy the same strike in a back month (≈60 DTE). Close at front-month expiry minus a few days,
  or at a 25% profit or loss. Long vega, short gamma.
- Data: chain with at least 2 expiries. YD: synthetic needs a term structure. Use `^VIX9D`, `^VIX` and `^VIX3M` interpolated in total variance (§3.8).
- Pit: P&L is dominated by changes in the term structure and skew, which synthetic data models poorly. Do not trust synthetic results. LLM: low.

**S34 Protective collar**
- Src: Cboe CLL (S&P 500 95-110 Collar). Methodology: long the index, buy a 3-month put about 5% OTM quarterly, sell a 1-month call about 10% OTM
  monthly. Szado & Schneeweis (2010) "Loosening Your Collar", *Journal of Trading* 5(2).
- Rules: long 100 shares, long a 95% put (90 DTE), short a 110% call (30 DTE). Roll each leg at its expiry.
- Data: chain. YD: synthetic.
- Pit: in strong bull markets the short call caps gains. Put skew makes protection expensive. LLM: moderate (when to collar).

**S35 Protective put (PPUT)**
- Src: Cboe PPUT (long S&P 500 plus a monthly 5% OTM put).
- Rules: long 100 shares plus a 1-month 95% put, rolled monthly. Variant: buy puts only when the S23 filter is not already risk-off, which saves cost.
- YD: synthetic. Pit: persistent drag of 2-4%/yr from put cost. LLM: moderate.

**S36 0DTE notes (not a strategy to build)**
- Facts: SPX has had daily (Mon-Fri) expirations since 2022. SPY and QQQ have them too. 0DTE is now a large share of SPX volume.
- Src: Beckmeyer, Branger & Gayda (2023) "Retail Traders Love 0DTE Options... But Should They?", SSRN 4404704.
  Their finding: on average, retail 0DTE traders lose money after spreads.
- Data: needs intraday option quotes. Yahoo intraday `1m` underlying bars cover only 30 days, with ≤ 8 days per request (verified).
  There is no historical intraday option data. **YD: no. Not backtestable with free data.**
- Pit: gamma explodes near expiry, the bid-ask share of the price is large, and execution risk dominates.
  Recommend: show 0DTE chains in the UI for education, but do not offer them as an agent strategy.
- LLM: no.

### G. Added after the strategy lab (S36-S50, all in the catalog)

Sweep of 2026-12-08: academic and practitioner sources checked against bibliographic records. Candidates had to fit daily
Yahoo bars (plus `^VIX`, `^VIX3M`), long-only stock or cash, and defined-risk or cash-secured options. "Our OOS" is the walk-forward
result in [STRATEGY-LAB.md](STRATEGY-LAB.md) (out of sample, after costs, vs buy and hold for a single symbol or 1/N for a basket).
McLean & Pontiff (2016, *JF* 71(1)) found published anomaly returns 26% lower out of sample and 58% lower after publication
([link](https://econpapers.repec.org/RePEc:bla:jfinan:v:71:y:2016:i:1:p:5-32)): treat every published premium below as roughly half.
Evidence class: A = peer-reviewed; B = one paper or preprint; C = practitioner rule, no independent test. Options are † synthetic.

**S36 IBS mean reversion (`ibs_reversion`)** - evidence B
- Idea: IBS = (close - low) / (high - low). A close near the day's low is followed by a bounce in index and country ETFs.
- Evidence: Pandey & Joshi (2023), *Using Internal Bar Strength as a Key Indicator for Trading Country ETFs*, arXiv:2306.12434
  ([link](https://arxiv.org/abs/2306.12434)); 2009-2019 country ETFs, one-day effect, authors warn costs can erase it. The rule is older folklore; no peer-reviewed test found.
- Ours: buy next open when IBS < 0.2 and close > SMA200; sell when IBS > 0.8 or after 10 days. Next-open fill loses part of the close-to-close edge the paper measures.
- Our OOS: median Sharpe 0.38 vs 0.57 on 37 symbols; SPY 0.67 vs 0.53 with max drawdown 15.7% vs 55.2% (CAGR 7.2% vs 10.5%).

**S37 Connors Double 7s (`double_sevens`)** - evidence C
- Idea: buy a 7-day closing low above the 200-day SMA, sell a 7-day closing high. Source: Connors & Alvarez (2008), *Short Term Trading Strategies That Work*, TradingMarkets.
- Ours: N and trend SMA as parameters, no stop. Our OOS: 0.35 vs 0.57 (37 symbols); only META passes the robust gate. Kept as a documented rule, not a recommendation.

**S38 Keltner channel breakout (`keltner_breakout`)** - evidence C
- Idea: EMA(20) +/- 2 x ATR(10); buy a close above the upper band, exit below the EMA. Keltner (1960), *How to Make Money in Commodities*; EMA + ATR version after Raschke.
  The literature sweep found no peer-reviewed test and rated it a duplicate of the trend rules; kept because it was requested and costs nothing to test.
- Our OOS: 0.24 vs 0.57, the weakest new rule (SPY 0.04). Passes the robust gate only on MSTR.

**S39 Kaufman adaptive moving average (`kama_trend`)** - evidence C
- Idea: KAMA speeds up when the efficiency ratio (net move / path length over N days) is high and freezes in chop. Kaufman (1995), *Smarter Trading*, McGraw-Hill.
- Ours: ER window 10, fast 2, slow 30; long above KAMA by a 0.5% band, flat below. Our OOS: 0.37 vs 0.57; passes the robust gate only on TSLA.

**S40 Multi-lookback trend ensemble (`trend_ensemble`)** - evidence A
- Idea: vote long on each of the 1-, 3- and 12-month excess returns; position = share of votes, scaled down when realised vol exceeds a cap (never levered).
- Evidence: Moskowitz, Ooi & Pedersen (2012), *Time Series Momentum*, *JFE* 104(2):228-250 ([link](https://econpapers.repec.org/RePEc:eee:jfinec:v:104:y:2012:i:2:p:228-250));
  Hurst, Ooi & Pedersen (2017), *A Century of Evidence on Trend-Following Investing*, *JPM* ([link](https://www.aqr.com/Insights/Research/Journal-Article/A-Century-of-Evidence-on-Trend-Following-Investing));
  Harvey et al. (2018), *The Impact of Volatility Targeting*, *JPM* 45(1) ([link](https://people.duke.edu/~charvey/Research/Published_Papers/P135_The_impact_of.pdf)).
  All long-short across futures; a single-asset long-only version keeps the crash protection, not the short profits.
- Ours: lookbacks 21/63/252 days, 12% vol cap over 21 days, trade only on a 10-point move. Our OOS: Sharpe 0.47 vs 0.57, max drawdown 38.8% vs 66.4%, beats B&H Calmar on 21/37; default 0.45 vs tuned 0.47.

**S41 VIX term-structure timing (`vix_term_structure`)** - evidence B
- Idea: ratio of the 30-day VIX to the 3-month VIX3M above 1 (backwardation) means near-term stress; hold cash until contango returns.
- Evidence: Johnson (2017), *Risk Premia and the VIX Term Structure*, *JFQA* 52(6):2461-2490 ([link](https://ideas.repec.org/a/cup/jfinqa/v52y2017i06p2461-2490_00.html)):
  the slope prices variance risk and predicts variance-swap and VIX-futures returns. The equity-timing cash rule is a practitioner heuristic with no peer-reviewed performance test.
- Ours: 3-day average of VIX/VIX3M; sell above 1.00, buy back below 0.97 (hysteresis). Yahoo `^VIX3M` starts July 2006, so one full cycle of history. Our OOS (4 index ETFs, from 2009): 0.68 vs 0.77, drawdown 33.5% vs 35.9%: no value.

**S42 VIX spike mean reversion (`vix_spike_reversion`)** - evidence B
- Idea: a VIX far above its recent average marks forced selling; buy and hold briefly. Evidence: Giot (2005), *Relationships Between Implied Volatility Indexes and Stock Index Returns*,
  *JPM* 31(3):92-100 ([link](https://ideas.repec.org/p/cor/louvco/2002050.html)): high implied vol precedes positive short-horizon returns on the S&P 100 and Nasdaq 100. Thresholds and holds are practitioner choices.
- Ours: buy when VIX > 1.2 x its 10-day average and the close is within 10% of SMA200; sell when VIX falls back to the average or after 5 days. Our OOS (4 ETFs): 0.34 vs 0.52, drawdown 16.7% vs 54.3%; few trades.

**S43 Cross-sectional momentum 12-1 (`xs_momentum`)** - evidence A
- Idea: rank stocks on the return from 12 months ago to one month ago (skipping the reversal month); hold the winners.
- Evidence: Jegadeesh & Titman (1993), *JF* 48(1):65-91 ([link](https://ideas.repec.org/a/bla/jfinan/v48y1993i1p65-91.html)); Asness, Moskowitz & Pedersen (2013), *Value and Momentum Everywhere*, *JF* 68(3) ([link](https://econpapers.repec.org/RePEc:bla:jfinan:v:68:y:2013:i:3:p:929-985));
  Daniel & Moskowitz (2016), *Momentum Crashes*, *JFE* 122(2) ([link](https://econpapers.repec.org/RePEc:eee:jfinec:v:122:y:2016:i:2:p:221-247)). Much of the classic profit sits in the short leg, which is not available here.
- Ours: monthly, top 30% of the basket equal-weight, picks that do not beat cash go to cash. Our OOS: 50 large caps 0.66 vs 1/N 0.66 with drawdown 34.8% vs 60.5%; highvol core 1.05 vs 0.99; tech 0.91 vs 1.04; negative on highrisk, below 1/N on biotech.

**S44 52-week-high momentum (`high52_momentum`)** - evidence A
- Idea: stocks closest to their 52-week high keep outperforming (anchoring). George & Hwang (2004), *The 52-Week High and Momentum Investing*, *JF* 59(5):2145-2176 ([link](https://www.bauer.uh.edu/tgeorge/papers/gh5-paper.pdf)).
- Ours: monthly, rank close / 252-day high, hold the top 30%. Our OOS: 50 large caps 0.67 vs 0.66 (drawdown 46.8% vs 60.5%); below 1/N on tech and highvol.

**S45 Low-volatility stocks (`low_vol_stocks`)** - evidence A
- Idea: high-volatility stocks earn lower risk-adjusted returns. Ang, Hodrick, Xing & Zhang (2006), *JF* 61(1):259-299 ([link](https://econpapers.repec.org/RePEc:bla:jfinan:v:61:y:2006:i:1:p:259-299));
  Baker, Bradley & Wurgler (2011), *FAJ* 67(1):40-54 ([link](https://papers.ssrn.com/abstract=1745108)). Frazzini & Pedersen's betting-against-beta needs leverage and shorting, so only the long side is tested.
- Ours: monthly, lowest-vol 20% by 252-day stdev, equal weight. Our OOS: 50 large caps 0.57 vs 0.66 (drawdown 35.6% vs 60.5%, CAGR 9.3% vs 15.2%).

**S46 Short-term reversal (`st_reversal`)** - evidence A for the long-short spread
- Idea: last week's losers bounce. Lehmann (1990), *QJE* 105(1):1-28 ([link](https://ideas.repec.org/a/oup/qjecon/v105y1990i1p1-28..html)); Jegadeesh (1990), *JF* 45(3):881-898 ([link](https://econpapers.repec.org/RePEc:bla:jfinan:v:45:y:1990:i:3:p:881-98));
  de Groot, Huij & Zhou (2012), *J. Banking & Finance* 36(2) ([link](https://ideas.repec.org/a/eee/jbfina/v36y2012i2p371-382.html)): 30-50 bp a week net of costs in large caps, long-short.
- Ours: every 5 days buy the bottom 10% by 5-day return (optional SMA200 filter). Roughly 50 turns a year. Our OOS: 0.45 vs 0.66 on 50 large caps, drawdown 60%: costs and the missing short leg erase it (supersedes the S18 sketch above).

**S47 Pairs ratio reversion, long leg only (`pairs_ratio_reversion`)** - evidence A for the market-neutral version
- Idea: buy the cheap leg when the log price ratio is 2 z-scores below its 60-day mean, leave at the mean. Gatev, Goetzmann & Rouwenhorst (2006), *RFS* 19(3):797-827 ([link](https://econpapers.repec.org/RePEc:oup:rfinst:v:19:y:2006:i:3:p:797-827)); Chan (2013), *Algorithmic Trading*, Wiley, ch. 7.
  The edge is the long-short spread; one leg alone is reversal plus market beta, and profits fell after the paper's sample (the sweep rated it "reject"; kept because it was requested).
- Ours: six ETF pairs, stop at |z| 4. Our OOS: beats a 50/50 mix on Sharpe in 1 of 6 (GLD/SLV 0.28 vs 0.17); EWA/EWC drawdown 34% vs 63%.

**S48 The wheel (`wheel`)** - evidence C, †
- Idea: sell a cash-secured put; if assigned, own the shares and sell covered calls until they are called away; repeat. Practitioner strategy with no peer-reviewed test; economically a path-dependent mix of Cboe PUT and BXM.
  Sources for the legs: Bondarenko (2019), *Historical Performance of Put-Writing Strategies*, Cboe/SSRN ([summary](https://www.cboe.com/insights/posts/white-paper-shows-volatility-risk-premium-facilitated-higher-risk-adjusted-returns-for-put-index));
  Whaley (2002), *J. Derivatives* 10(2):35-42; Israelov & Nielsen (2015), *Covered Calls Uncovered*, *FAJ* 71(6):44-57 ([link](https://ideas.repec.org/a/taf/ufajxx/v71y2015i6p44-57.html)).
- Ours: real share delivery at the strike (`open_combo_physical`), 15-delta put, 30-delta call, 30 DTE, calls may sit below the assigned strike (default changed from the lab, see STRATEGY-LAB). Synthetic prices.
  Our OOS: median Sharpe 0.66 vs 0.54, drawdown 39.6% vs 61.8%; below plain put-writing (0.71, 29.2%).

**S49 Put-write gated by the volatility risk premium (`vrp_put_write`)** - evidence A for the signal, †
- Idea: write the cash-secured put only when implied vol exceeds recent realised vol. Bollerslev, Tauchen & Zhou (2009), *RFS* 22(11):4463-4492 ([link](https://econpapers.repec.org/RePEc:oup:rfinst:v:22:y:2009:i:11:p:4463-4492));
  Carr & Wu (2009), *RFS* 22(3) ([link](https://econpapers.repec.org/RePEc:oup:rfinst:v:22:y:2009:i:3:p:1311-1341)); trade after Bondarenko (2014), *Why Are Put Options So Expensive?*, *QJF* 4(3) ([link](https://ideas.repec.org/a/wsi/qjfxxx/v04y2014i03ns2010139214500153.html)).
- Ours: 15-delta, 30 DTE, write only if VIX minus 20-day realised vol >= 2 points (no VIX series: always write). Meaningful on index ETFs only (VIX is an S&P 500 measure).
  Our OOS (4 index ETFs): 1.18 vs plain put-writing 0.94; level with it on default parameters.

**S50 Variance-risk-premium timing (`vrp_timing`)** - evidence A
- Idea: stay invested while (VIX/100)^2 exceeds realised variance. Bollerslev, Tauchen & Zhou (2009) and Carr & Wu (2009) above. Their realised variance is high-frequency; ours is 21 daily returns, noisier.
- Ours: 5-day average of VRP, full weight if positive, else 0 (parameter). Our OOS (4 ETFs): 0.60 vs 0.52, drawdown 39.4% vs 54.3%; QQQ 0.74 vs 0.65.

**Calibration of the synthetic option model.** At the money, 30 DTE, SPY, 2000-2026, the model's put-write has CAGR 6.5%, Sharpe 0.40, max drawdown 37.7%;
the Cboe PUT index (real SPX options; Yahoo `^PUT`) has 6.8%, 0.38, 37.1% (`docs/lab/index_check.md`). Aggregate premium level is validated; skew is not.

**Considered and rejected.**

| Candidate | Why not |
|---|---|
| Overnight drift (Lou, Polk & Skouras 2019, *JFE* 134(1); Cliff, Cooper & Gulen 2008) | Needs a close-to-open round trip every day; the engine fills only at the open, and two fills a day cost about 10% a year at 2 bp. Lou et al. say costs make it far less attractive. Diagnostic only |
| Iron condor (Cboe CNDR), defined-risk calendars | P&L depends on skew between 0.15 and 0.05 delta (condor) and on the vol term structure and vol of vol (calendar); flat-vol synthetic prices would give artifacts. The condor is in the catalog (S31) and loses after costs; calendars also need legs with different expiries, which the engine does not support |
| Residual momentum (Blitz, Huij & Martens 2011, *J. Empirical Finance* 18(3)) | Needs Fama-French residuals; a one-factor approximation from OHLCV would not carry the paper's numbers |
| Quality / QMJ (Asness, Frazzini & Pedersen 2019, *RAS* 24(1)) | Needs fundamentals |
| Betting-against-beta long-short (Frazzini & Pedersen 2014, *JFE* 111(1)) | Leverage and shorting; the long-only remnant is `low_vol_stocks` |
| Faber 10-month SMA, Moreira-Muir volatility targeting, Halloween, turn of the month, RSI(2), sector momentum, dual momentum, put-write index replication (PUT = `cash_secured_put` at 0.5 delta) | Already S05, S08, S21, S20, S16, S15, S06 and S28 |
| Pre-FOMC drift (Lucca & Moench 2015) | Needs an event calendar the data source does not supply; the effect weakened after publication |

### H. Defined-risk option spreads (S51-S61, all in the catalog)

Added for the user's request to weight the lab toward option spreads. Every structure is defined-risk (a long leg caps each short leg), cash-secured or a debit, so it fits the no-margin, no-shorting risk rules. Evidence for spreads is thinner than for factors: the academic work on index options asks whether option premia exist (they do, mainly in short volatility), not whether a particular spread captures them after retail costs. Evidence classes as in section G; all results are out of sample and use synthetic option prices (†). Sources checked by search on 2026-12-09.

General evidence behind the short-premium family (S51, S53, S54, S56, S57, S60):
- Coval & Shumway (2001), *Expected Option Returns*, *J. Finance* 56(3):983-1009 ([link](https://econpapers.repec.org/RePEc:bla:jfinan:v:56:y:2001:i:3:p:983-1009)): S&P 500 index options earn returns consistent with priced risk; zero-beta at-the-money straddles lost about 3% a week, which suggests volatility risk is priced and sellers collect it.
- Broadie, Chernov & Johannes (2009), *Understanding Index Option Returns*, *RFS* 22(11):4493-4529 ([link](https://econpapers.repec.org/RePEc:oup:rfinst:v:22:y:2009:i:11:p:4493-4529)): the large average returns of writing out-of-the-money index puts are statistically insignificant against standard models because of extreme sampling uncertainty; market-neutral positions such as straddles can be explained by jump risk premia and estimation risk. Read as: do not expect to find an exploitable premium in 26 years of one index.
- Bondarenko (2019), *Historical Performance of Put-Writing Strategies*, Cboe/SSRN ([summary](https://www.cboe.com/insights/posts/white-paper-shows-volatility-risk-premium-facilitated-higher-risk-adjusted-returns-for-put-index)): PUT earned a higher Sharpe than the S&P 500 with lower drawdowns; the cash-secured structure, not a spread, is what was tested.
- Cboe (2016), study of its options-selling benchmark indexes (iron condor CNDR, iron butterfly BFLY, PUT, BXM) ([release](https://ir.cboe.com/news/news-details/2016/Study-Analyzes-Performance-of-CBOE-SP-500-SPX-Options-Selling-Indexes-02-23-2016/default.aspx)); Cboe benchmark series post ([link](https://www.cboe.com/insights/posts/benchmark-indices-series-volatility-management-with-cboes-bfly-and-cndr-indices/)): CNDR and BFLY had smaller maximum drawdowns than the S&P 500 over about 35 years (worst monthly peak-to-trough 19% for CNDR, 47.1% for BFLY, 51% for the S&P 500). Cboe is the index owner and publishes these; the indexes trade mid-priced monthly SPX options without retail costs, so net-of-cost returns for a retail account are lower.
- Textbook structures and payoffs: McMillan (2012), *Options as a Strategic Investment*, 5th ed., Penguin/Prentice Hall.

**S51 Trend-filtered put credit spread (`trend_put_spread`)** - evidence C for the filtered spread, A for the trend filter
- Idea: sell a put spread only while the underlying is above its SMA and the 20-day realised-vol rank is below a cap; the trend rule follows Faber (2007) and Moskowitz-Ooi-Pedersen (2012). Our implementation: `crates/bm-backtest/src/strategies/spreads.rs`; delta 0.25, width 3% of spot, 30 DTE, 5% max loss per trade, 50% profit target, 2x stop, 14 days to close, optional ladder of 2-4 staggered positions.
- Our OOS result: median Sharpe -0.91 vs B&H 0.54 (0/36 beat it, SPY -0.37); default parameters -2.47; in-sample fold Sharpe -0.11, out-of-sample -0.68. With no option costs on SPY the Sharpe is still -1.04: the premium is too thin.

**S52 Trend-filtered call debit spread (`call_debit_spread`)** - evidence C
- Idea: buy a 0.5-0.65 delta call, sell a 0.2-0.3 delta call, above the SMA and in a low-vol regime; a bullish, defined-risk alternative to owning the stock. Defaults: 0.6/0.3 delta, 45 DTE, 5% max loss, 75% profit target, 0.6x stop.
- Our OOS result: median Sharpe -0.30 (0/36 beat B&H; best AVGO 0.19 vs 0.96); in-sample 0.13, out-of-sample -0.50.

**S53 Filtered iron condor (`filtered_iron_condor`)** - evidence B (Cboe CNDR)
- Idea: the plain `iron_condor` loses after costs, so widen the wings to 3-8% of spot, drop the short strikes to 7-16 delta, skip high vol ranks and optionally require price near SMA50, manage at 50-75% of credit and 21 DTE.
- Our OOS result: median Sharpe -1.13 (1/36 beat B&H); SPY alone 0.67 vs 0.53 with 2.5% CAGR and a 4.8% maximum drawdown (in-sample fold 1.35, out-of-sample 0.90), the only new structure that passes the robustness gates. Gross of option costs SPY is 0.92 against 0.52 with costs.

**S54 Iron butterfly (`iron_fly`)** - evidence B (Cboe BFLY)
- Idea: sell the at-the-money straddle, buy wings 3-8% of spot away, manage at 25-50% of credit. Cboe's BFLY index methodology documents the structure ([methodology](https://cdn.cboe.com/resources/indices/governance/BFLY_Methodology.pdf)); the 47.1% worst monthly drawdown there is a reminder that a fly is short gamma.
- Our OOS result: median Sharpe -1.10, median drawdown 50.8% (B&H 61.8%); the grid search chose the narrowest vol-rank cap (0.5) most often.

**S55 Long call butterfly (`call_butterfly`)** - evidence C
- Idea: a small debit for a pinned-price payoff, body at or above spot. Coval & Shumway's negative straddle returns cut the other way for long-vega positions: buyers pay the premium.
- Our OOS result: median Sharpe -1.29, the worst of the group; the modelled smile is not convex beyond 3 standardised units, which can mark a fly slightly below zero after a large gap (see limits in STRATEGY-LAB.md).

**S56 Put broken-wing butterfly (`broken_wing_butterfly`)** - evidence C
- Idea: buy a put above the body, sell two at the body, buy one further out than the upper wing is above, often at a net credit so a rally costs nothing. Practitioner structure (McMillan).
- Our OOS result: median Sharpe -1.33 (worst), drawdown 56.0% median; the unprotected gap below the body is where the losses sit.

**S57 Jade lizard (`jade_lizard`)** - evidence C
- Idea: a cash-secured short put plus a short call spread above, so the total credit can exceed the call spread's width and a rally cannot lose. Practitioner structure; the put leg is the PutWrite exposure of Bondarenko (2019). Max loss is sized from the put's strike so the position stays fully collateralised.
- Our OOS result: median Sharpe 0.14, 3/36 beat B&H; best NVDA and AMZN 0.67; in-sample 0.80, out-of-sample 0.31. Below plain put-writing (0.59) because the call spread caps the upside the put's premium relies on.

**S58 Poor man's covered call (`pmcc`)** - evidence C
- Idea: a long 0.7-0.9 delta call 90-240 days out replaces the 100 shares; a short 0.2-0.3 delta front call collects BXM-style premium (Whaley 2002; Israelov & Nielsen 2015). Our diagonal closes at each front expiry and sells the back leg at the model bid, which pays its half-spread every cycle (the engine has per-leg expiry offsets for exactly this, but no way to keep a long call open across cycles while selling short calls against it without margin).
- Our OOS result: median Sharpe -0.17; in-sample 0.33, out-of-sample -0.20. On SPY the full-history Sharpe is 0.94 without option costs and 0.22 with them: the cost of re-buying the back leg dominates.

**S59 At-the-money call calendar (`calendar_spread`)** - evidence C
- Idea: sell the near call and buy the same strike one cycle later. Goyal & Saretto (2009), *Cross-section of option returns and volatility*, *J. Financial Economics* 94(2):310-326 ([link](https://econpapers.repec.org/RePEc:eee:jfinec:v:94:y:2009:i:2:p:310-326)), sort stocks by the gap between realised and at-the-money implied vol and find large option returns that standard factors do not explain. That is the vol-gap premium behind our vol-rank gates, not evidence about calendars themselves; the real calendar mechanism is the vol term structure, and our model has a single flat vol per date, so it measures theta and gamma only.
- Our OOS result: median Sharpe -0.65 (0/36 beat B&H); SPY gross of costs 1.09 vs 0.25 with costs. Not evidence for or against real calendars.

**S60 Volatility-regime spreads (`vol_regime_spreads`)** - evidence C
- Idea: in an uptrend, buy the call debit spread when the vol rank is low, sell the put credit spread when it is middling, hold cash when it is extreme. Rank-based sizing follows Moreira & Muir (2017), *Volatility-Managed Portfolios*, *J. Finance* 72(4):1611-1644 (as in `vol_target`).
- Our OOS result: median Sharpe -0.54; the switch inherits the weakness of both legs.

**S61 Trend-gated long call (`leaps_trend_call`)** - evidence A for the trend filter
- Idea: a deep in-the-money call 90-240 days out as a stock substitute while the close is above its SMA, leaving at the trend break. Loss capped at the premium; leverage about 2-3x.
- Our OOS result: median Sharpe 0.21, drawdown 82.6% median (B&H 61.8%): the leverage hurts more than the cap helps. AVGO 0.74 vs 0.96, VOO 0.70 vs 0.76.

**Considered and not built.** Ratio spreads and naked short strangles (undefined risk, not allowed); bear call spreads and put debit spreads as directional shorts (shorting is excluded; as hedges they match `protective_put`, which is dead weight); zero-DTE structures (daily bars cannot see them); earnings-event straddles and strangles (no event calendar in the data source); the Cboe CNDR index itself could not be fetched from Yahoo to calibrate the condor, so only PUT is used for model checks.

Summary: 36 entries in sections A-F; section G adds 15 more (S36-S50) and section H adds 11 defined-risk option spreads (S51-S61). 24 (S01-S24) are YD-backtestable. Some of those (S13, S14, S18, S24) carry the survivorship caveat.
S27-S35 (9) are synthetic-only. S25, S26 and S36 are not backtestable with free data.
The best LLM-overlay candidates are S13-S19, S25, S26 and S30-S32.

### 1.I Aggressive, risk-managed and diversifying additions, no puts (S69-S111)

Added for the user's request for the most aggressive, highest-return rules the engine can run without puts: leveraged ETFs, concentrated momentum, covered calls and small long-call overlays. Long only, no margin, short calls only against shares. None of these has been through the walk-forward lab yet (no market data where they were written): the only evidence so far is the cited work and unit tests on synthetic bars. Leveraged ETFs reset daily, so they decay in sideways markets and can lose most of their value in a crash week (Cheng & Madhavan 2009); every result on them is also survivor-biased (today's surviving 3x funds).

S79-S88 (round five) follow a holdout study in which three families kept their edge beyond what luck explains: risk-managed rules (volatility targeting, drawdown control), trend rules, and call-only option overlays. They stay inside the same limits: long only, no margin, no puts in any form (no put buying or selling, no collars, no spreads with a put leg); a short call is written only against shares or as the upper leg of a bull call spread whose long call covers it. Code: `crates/bm-backtest/src/strategies/riskmanaged.rs`. Like S69-S78, none has been run on real data yet.

S89-S98 (round six) answer a finding from the blend studies: the catalog's best blends leaned on technology and semiconductors, so a tech selloff would hit most of them at once. These rules trade the other asset classes instead (Treasury duration, gold and commodities, international and emerging markets, defensive sectors, value and dividend funds, credit and the yield curve) and none has QQQ, XLK, a semiconductor fund or a single stock among its default symbols. Same limits: long only, no margin, no puts in any form; the one option rule writes calls only against shares it holds. `credit_curve_switch` reads `^TNX` as an optional series (the backtest engine now loads it beside `^VIX`, `^VIX3M` and `^IRX`); without it the curve vote counts as on. Code: `crates/bm-backtest/src/strategies/diversifiers.rs`. None has been run on real data yet: the only evidence is the cited work and unit tests on synthetic bars. Diversifying assets earn less than equities in long bull markets, so expect lower standalone returns and judge them by what they add to a blend (correlation to the tech-heavy blends, drawdown overlap).

Optional crash guard (round eight). The synthetic crash study (`docs/lab/stress/stress.md`) found nine rules that hold 3x funds or concentrated baskets outright losing 75% or more in most crash shapes: `daily_momentum`, `daily_reversal`, `breakout_runner`, `gap_go`, `momentum_calls`, `iv_rank_covered_call`, `high52_momentum` (2008-like), and `lev_rotation`, `lev_dual_momentum` (sideways chop). Each now takes a `guard` parameter, off (0) by default, so default results and the pinned baselines are unchanged (a test pins them). With `guard` = 1, a shared wrapper (`crates/bm-backtest/src/strategies/guard.rs`) scales the stock weights the rule asks for by a multiplier in [0, 1] read from past bars only: cash when an equal-weight index of the rule's own symbols (`lev_dual_momentum`: its risk assets) closes below its `guard_sma`-bar SMA (200), when the VIX is above `guard_vix` (35) or above VIX3M (each only when the caller supplies the series; the guard adds no data needs), and a vol scale (threshold / vol) when the index's 20-bar realised vol tops the `guard_vol` quantile (0.9) of its past year. `guard` = 2 adds an equity drawdown stop (`guard_dd` 25%, then `guard_cool` 21 bars in cash, then the peak resets). A fall in the multiplier closes the rule's option positions and debit-sized call buys are scaled by it; at 0 the rule is not consulted and re-enters on its own next signal once the guard lifts. The grids search `guard` in {0, 1, 2} with the thresholds at their defaults. Why: these filters are the ones that kept the protected rules in the same study out of the crashes (trend, VIX term structure, vol targeting, drawdown control; Moreira & Muir 2017, Faber 2007, Grossman & Zhou 1993, cited above). Unit tests on synthetic bars show it cutting a 74-80% drawdown to 16-20% in a synthetic crash, never looking ahead and never raising a weight; it has not been run on real data, the thresholds are round numbers rather than fitted, and a trend or vol exit gives up part of every sharp V-shaped rebound.

Cheaper guard modes (round ten). The stress study found guard 1 giving up more than 5 points in a steady bull for six of the nine rules (`daily_momentum` +69% to +1%): it is binary, and a close below the 200-bar SMA keeps it in cash until the long average is reclaimed. Two more `guard` values, also off by default and leaving guards 0, 1 and 2 bit-for-bit unchanged (tests pin their checksums), are searched in the same grids (`guard` in {0, 1, 2, 3, 4}). `guard` = 3 (scaled) never exits on its own: the multiplier is a vol factor (`guard_tvol` = 1.5 times the median of the index's 20-bar vol over the past year, divided by the vol now, capped at 1) times a trend factor (1 at or above the `guard_sma` SMA, falling linearly to `guard_floor` = 0.25 at `guard_band` = 10% below it) times 0.5 for each VIX signal (above `guard_vix`, above VIX3M), so only extreme readings stacked together reach cash. `guard` = 4 (fast re-entry) exits exactly as guard 1 but also re-enters once the index closes above its `guard_fast` = 20-bar SMA with its 20-bar vol below the exit bar's reading and no VIX signal; while back in below the long SMA it exits again on a close under the short SMA, and it is never out on a bar where guard 1 is in. The defaults are round numbers, not fitted to the synthetic worlds. On synthetic bars, a 44% V crash with a 40-bar rebound had guard 4 invested again 22 bars after the trough against 34 for guard 1 (a guarded fixed-weight probe held shares again 10 bars sooner), and on a steady 1,500-bar rise the mean multiplier was 0.94 at guard 3 and 0.81 at guard 4 against 0.79 at guard 1; guard 4 still cut a synthetic-crash drawdown from 80% to 20% (`high52_momentum`). Guard 4 inherits guard 1's 90th-percentile vol scale, which is most of its steady-bull cost; guard 3 trades crash protection for that exposure. Neither has been through the stress study or real data yet.

Crash-aware aggressive rules (round eleven, S99-S105). The stress study's survivors among the leveraged rules (`vol_regime_leverage`, `lev_dip_buyer`, `lev_tsmom_vol`) had three things in common: a trend gate on the market, sizing by realised vol, and little time in the market when vol is high. The seven rules below are built that way from the start instead of relying on the optional guard: each holds 3x funds, high-beta names or deep calls for return, sizes the traded fund by its own realised vol, and has its own exits (a market trend gate, plus one or more of a VIX term-structure exit, an ATR stop, a stock-bond correlation switch, a breadth filter or a premium cap). Four also scale every weight by a drawdown governor, a TIPP floor on the strategy's own equity (Estep & Kritzman 1988, cited at S80): exposure (1 - floor / equity) / `dd_budget` with the floor at 1 - `dd_budget` (0.4) of the past year's peak equity, so a losing run, whether a crash or the chop that ground the round-four rules down, shrinks the book before the budget is spent. Same limits as the rest of 1.I: long only, no margin, no puts in any form; the one option rule only buys calls. Code: `crates/bm-backtest/src/strategies/crashaware.rs`. Not yet run on real data or through the stress study. Unit tests on synthetic bars only: in a synthetic world where the market falls about 60% in 150 bars at three times its calm vol and the 3x funds lose more than 85% (five seeds), every rule's default drawdown stayed under 60% (worst 48%, `lev_trend_atr`), and on an exploratory 32 seeds the governor cut the worst drawdown of the three trend rules from 56-66% to 41-49% at about the same mean log return. Those seeds were also used to pick the defaults (`dd_budget` 0.4, `target_vol` 0.5 on `lev_sector_momentum`), so the synthetic numbers flatter them.

**S69 Leveraged-ETF rotation with trend and VIX filters (`lev_rotation`)** - evidence B for the momentum and trend parts, C for the combination
- Idea: hold the strongest 3x ETF by trailing return, only while it is above its own SMA and the VIX is below a cap; a broken trend or a VIX spike sends it to cash before the next re-rank. Code: `crates/bm-backtest/src/strategies/aggressive.rs`.
- Src: Moskowitz, Ooi & Pedersen (2012), Time Series Momentum, J. Financial Economics 104(2); Whaley (2000), The Investor Fear Gauge, J. Portfolio Management 26(3); Cheng & Madhavan (2009), The Dynamics of Leveraged and Inverse Exchange-Traded Funds, J. Investment Management 7(4).
- Not yet run in the lab.

**S70 Leveraged dual momentum (`lev_dual_momentum`)** - evidence C
- Idea: Antonacci's dual momentum with 3x equity ETFs as the risk assets and 3x and plain long Treasuries as the defensive ones, each needing to beat cash (absolute momentum), else cash. The absolute test on the bonds matters: leveraged Treasuries lost about 90% from 2020 to 2023.
- Src: Antonacci (2014), Dual Momentum Investing, McGraw-Hill; Asness, Moskowitz & Pedersen (2013), Value and Momentum Everywhere, J. Finance 68(3).
- Not yet run in the lab.

**S71 52-week-high breakout with an ATR trailing stop (`high52_breakout_atr`)** - evidence B for the 52-week-high effect, C for the stop
- Idea: buy high-beta names on a new 252-day closing high, exit on a chandelier stop (a multiple of ATR below the highest close since entry).
- Src: George & Hwang (2004), The 52-Week High and Momentum Investing, J. Finance 59(5); Wilder (1978), New Concepts in Technical Trading Systems; LeBeau & Lucas (1992), Technical Traders Guide to Computer Analysis of the Futures Markets.
- Not yet run in the lab.

**S72 Leveraged-ETF dip buyer (`lev_dip_buyer`)** - evidence C
- Idea: Connors-style RSI(2) dip buying, signalled on the index and traded in its 3x ETF, only above the index's 200-day SMA; out on RSI(2) strength or after 10 bars. No stop.
- Src: Connors & Alvarez (2009), Short Term Trading Strategies That Work, TradingMarkets; Lehmann (1990), Fads, Martingales, and Market Efficiency, Quarterly J. Economics 105(1).
- Not yet run in the lab. The unlevered `rsi2` is in the lab: median OOS Sharpe 0.31 from 1.03 in-sample, so expect most of any backtest edge to shrink.

**S73 Sector and industry momentum with a crash filter (`sector_momentum_crash`)** - evidence A for industry momentum, B for the crash filter
- Idea: hold the top sector or industry ETFs by 6-month return, but only while the market is above its 200-day SMA (checked daily) and, optionally, not in a bear state (negative 24-month market return), the state in which momentum crashes.
- Src: Moskowitz & Grinblatt (1999), Do Industries Explain Momentum?, J. Finance 54(4); Daniel & Moskowitz (2016), Momentum Crashes, J. Financial Economics 122(2).
- Not yet run in the lab. The unfiltered `sector_rotation` is in the catalog for comparison.

**S74 Accelerating momentum (`accel_momentum`)** - evidence C
- Idea: rank by 12-1 momentum plus a weight times the change in 3-month momentum, holding names whose momentum beats cash and is still rising.
- Src: Jegadeesh & Titman (1993), Returns to Buying Winners and Selling Losers, J. Finance 48(1); Gettleman & Marks (2006), Acceleration Strategies, working paper (SSRN).
- Not yet run in the lab.

**S75 Turn-of-month and pre-holiday on a leveraged ETF (`lev_seasonal`)** - evidence B for the effects, C on 3x ETFs
- Idea: hold a 3x ETF only over the turn of the month and the session before US market holidays (rule-based NYSE calendar, one-off closures left out).
- Src: Ariel (1987), A Monthly Effect in Stock Returns, J. Financial Economics 18(1); Ariel (1990), High Stock Returns before Holidays, J. Finance 45(5); Lakonishok & Smidt (1988), Are Seasonal Anomalies Real? A Ninety-Year Perspective, Rev. Financial Studies 1(4).
- Not yet run in the lab. The unlevered `turn_of_month` showed no stable edge.

**S76 Covered call with delta set by IV rank (`iv_rank_covered_call`)** - evidence B for covered calls, C for the rank rule, †
- Idea: on a 3x or high-vol ETF, write the covered call nearer the money when the volatility rank is high and further out (or not at all) when it is low. The model's IV is a multiple of realised vol, so the rank is a realised-vol rank.
- Src: Israelov & Nielsen (2015), Covered Calls Uncovered, Financial Analysts J. 71(6); Whaley (2002), Return and Risk of CBOE Buy Write Monthly Index, J. Derivatives 10(2).
- Not yet run in the lab. Synthetic option prices.

**S77 Trend-held stock with calls written when momentum fades (`momentum_overwrite`)** - evidence C, †
- Idea: hold the shares above a long SMA and write covered calls only after short-term momentum fades, leaving the upside open in strong runs; a trend exit buys back the call with the shares.
- Src: Moskowitz, Ooi & Pedersen (2012), J. Financial Economics 104(2); Israelov & Nielsen (2015), Financial Analysts J. 71(6).
- Not yet run in the lab. Synthetic option prices.

**S78 Stock plus small OTM calls in strong trends (`trend_call_overlay`)** - evidence C, †
- Idea: hold about 90% in the shares and, in a strong trend (close above a rising 50/200 SMA stack with positive 20-day momentum), buy a 30-delta call with a debit of about 3% of equity, closed at a 100% gain, near expiry or on a trend break.
- Src: Coval & Shumway (2001), Expected Option Returns, J. Finance 56(3): long calls lose on average, so this is a bet on trend persistence, not on a premium.
- Not yet run in the lab. Synthetic option prices.

**S79 Volatility-targeted trend ensemble on a leveraged ETF (`lev_tsmom_vol`)** - evidence A for vol targeting and trend, C on 3x ETFs
- Hypothesis: three time-series momentum votes on the index (1, 3 and 12 months over cash) decide how much of the 3x ETF to hold, and an EWMA vol target on the ETF itself cuts exposure when the fund is most volatile, which is when daily-reset decay and crash losses are worst. Scaling by vol should raise the Sharpe ratio over the plain switch in `levered_trend`.
- Rules: weight = (share of votes up) x min(1, 0.35 / EWMA vol of the ETF over 126 bars, lambda 0.94); trade when it moves by more than 0.1, or to or from zero. Fill at the next open.
- Src: Moreira & Muir (2017), Volatility-Managed Portfolios, J. Finance 72(4); Hurst, Ooi & Pedersen (2017), A Century of Evidence on Trend-Following Investing, J. Portfolio Management 44(1).
- Not yet run on real data; unit tests on synthetic bars only.

**S80 Drawdown floor with a trend filter (`drawdown_floor_trend`)** - evidence B
- Hypothesis: a TIPP floor on the strategy's own equity (80% of the highest equity of the last year) caps the drawdown near 20% without giving up most of the trend's return; the rolling peak keeps the floor from locking the account in cash for good.
- Rules: weight in SPY = min(1, 4 x (equity - floor) / equity) while the close is above its 200-day SMA, else 0; rebalance when the weight moves by more than 0.1. A gap through the floor is not protected.
- Src: Grossman & Zhou (1993), Optimal Investment Strategies for Controlling Drawdowns, Mathematical Finance 3(3); Estep & Kritzman (1988), TIPP: Insurance without Complexity, J. Portfolio Management 14(4); Black & Perold (1992), Theory of Constant Proportion Portfolio Insurance, J. Economic Dynamics and Control 16(3).
- Not yet run on real data; unit tests on synthetic bars only.

**S81 Trend with an ATR trailing stop and re-entry (`atr_trail_reentry`)** - evidence C
- Hypothesis: a chandelier stop (3 x ATR(20) below the highest close since entry) leaves a falling market sooner than an SMA cross, and a quick re-entry rule (5 bars later, on a 20-day closing high above the 100-day SMA) avoids missing the rest of a trend after a shake-out.
- Rules: all in when the close is above the SMA and above the prior 20-bar high; all out on the stop (optionally also below the SMA); wait the cooldown, then the same entry rule. Fill at the next open.
- Src: LeBeau & Lucas (1992), Technical Traders Guide to Computer Analysis of the Futures Markets; Wilder (1978), New Concepts in Technical Trading Systems; Clenow (2013), Following the Trend, Wiley.
- Not yet run on real data; unit tests on synthetic bars only.

**S82 Multi-asset trend ensemble with inverse-vol sizing (`multi_tsmom_vol`)** - evidence A
- Hypothesis: the long-only half of managed-futures trend across stocks, bonds, gold and commodities, each asset sized to a similar risk and held in proportion to how many of four lookbacks agree, keeps most of the diversified trend premium with lower drawdowns than any one asset.
- Rules: at month end, weight = (share of 21/63/126/252-bar returns above cash) x 0.15 / (63-day realised vol) / number of assets, scaled down together if the total passes 100%; the rest in cash. Default basket SPY, EFA, TLT, GLD, DBC.
- Src: Moskowitz, Ooi & Pedersen (2012), Time Series Momentum, J. Financial Economics 104(2); Hurst, Ooi & Pedersen (2017), J. Portfolio Management 44(1); Harvey et al. (2018), The Impact of Volatility Targeting, J. Portfolio Management 45(1).
- Not yet run on real data; unit tests on synthetic bars only.

**S83 Volatility-scaled momentum with a crash brake (`vol_scaled_momentum`)** - evidence A for the scaling, B for the brake
- Hypothesis: momentum's crashes come in high-volatility rebounds, so scaling the winner basket by its own realised vol (and stepping out when its 21-day vol spikes) keeps the momentum premium while cutting the worst months, as Barroso and Santa-Clara found for the long-short factor.
- Rules: at month end hold the top 3 sector ETFs by 12-1 month return (positive only) at min(1, 0.15 / basket vol over 126 bars) split three ways; any bar on which the held basket's 21-day vol exceeds 35% sells everything until the next month end.
- Src: Barroso & Santa-Clara (2015), Momentum Has Its Moments, J. Financial Economics 116(1); Daniel & Moskowitz (2016), Momentum Crashes, J. Financial Economics 122(2).
- Not yet run on real data; unit tests on synthetic bars only. Long-only sector baskets carry far more market beta than the long-short factor the papers test.

**S84 Donchian breakout with a chandelier exit and ATR sizing (`chandelier_breakout`)** - evidence B for the breakout, C for the combination
- Hypothesis: the Turtle-style breakout on a small multi-asset list, with each position sized so a stop-out costs about 1% of equity, gives trend exposure whose risk per trade does not depend on how volatile the asset is.
- Rules: per symbol, buy on a close above the prior 55-bar high at weight min(1/N, 1% x close / (3 x ATR(22))); sell on a close below the highest high since entry minus 3 x ATR. Default list SPY, QQQ, EFA, TLT, GLD.
- Src: Donchian (1960), High Finance in Copper, Financial Analysts J. 16(6); LeBeau & Lucas (1992); Faith (2007), Way of the Turtle, McGraw-Hill.
- Not yet run on real data; unit tests on synthetic bars only.

**S85 Deep in-the-money call stock replacement (`itm_call_replacement`)** - evidence C, †
- Hypothesis: one 85-delta call about six months out, sized for 1x notional, tracks the shares while most of the account earns the T-bill rate, and the loss is capped at the premium in a crash. Whether that beats the shares depends on the financing and time value in the call, which synthetic prices can only approximate.
- Rules: hold the call; roll to a new 85-delta strike and expiry at 45 days to expiry or after a 15% move in the shares; optionally only above a trend SMA. Long calls only. Differs from `leaps_trend_call` (S61) in its sizing (notional, not a premium budget) and its delta-keeping rolls.
- Src: Black & Scholes (1973), The Pricing of Options and Corporate Liabilities, J. Political Economy 81(3); McMillan (2002), Options as a Strategic Investment; Coval & Shumway (2001), Expected Option Returns, J. Finance 56(3).
- Not yet run on real data; unit tests on synthetic bars only. Synthetic option prices.

**S86 Covered call written only when the trend is weak (`adaptive_overwrite`)** - evidence B for covered calls, C for the gate, †
- Hypothesis: covered calls lose most of what they give up in strong rallies; writing only when a 0-3 trend score (close over the 20-day SMA, 20 over 100, positive 3-month return) is at most 1, and buying the call back when the score returns to 3, should keep most of the premium and less of the capped upside.
- Rules: shares always held; one 30-delta call per 100 shares 30 days out when the score allows; closed at 80% of the credit kept, on a score of 3, or if the shares behind it are sold. Unlike `momentum_overwrite` (S77) the shares are never sold on a trend break.
- Src: Israelov & Nielsen (2015), Covered Calls Uncovered, Financial Analysts J. 71(6); Israelov & Nielsen (2014), Covered Call Strategies: One Fact and Eight Myths, Financial Analysts J. 70(6).
- Not yet run on real data; unit tests on synthetic bars only. Synthetic option prices.

**S87 Stock plus a bull call spread in uptrends (`call_spread_overlay`)** - evidence C, †
- Hypothesis: the same trend bet as `trend_call_overlay` (S78) at a lower premium: selling the upper call funds part of the long call, so less is lost to implied vol above realised, at the price of a capped payoff.
- Rules: 90% in the shares; above the 100-day SMA with a positive 20-day return, buy a 50/25-delta call spread 45 days out for at most 3% of equity; close at a 100% gain, 10 days to expiry, or below the SMA. Calls only; the short call is covered by the long one.
- Src: Coval & Shumway (2001), J. Finance 56(3); Brock, Lakonishok & LeBaron (1992), Simple Technical Trading Rules and the Stochastic Properties of Stock Returns, J. Finance 47(5).
- Not yet run on real data; unit tests on synthetic bars only. Synthetic option prices.

**S88 Volatility-regime leverage ladder (`vol_regime_leverage`)** - evidence B for the vol effect, C for the ladder
- Hypothesis: low realised vol tends to persist and comes with better risk-adjusted returns, and a 3x fund's decay grows with the square of vol, so leverage only pays in calm uptrends. Hold the 3x ETF below 12% index vol, the index from 12% to 25%, and cash above 25% or below the 200-day SMA.
- Rules: the regime must read the same on 3 straight closes before the holding changes; all-in on the chosen asset, filled at the next open. Default pair SPY and UPRO.
- Src: Moreira & Muir (2017), J. Finance 72(4); Avellaneda & Zhang (2010), Path-Dependence of Leveraged ETF Returns, SIAM J. Financial Mathematics 1(1); Cheng & Madhavan (2009), J. Investment Management 7(4).
- Not yet run on real data; unit tests on synthetic bars only.

**S89 Treasury duration rotation by momentum (`bond_trend_rotation`)** - evidence B
- Hypothesis: bond returns trend with rates, so holding the long fund while it beats cash and stepping down to intermediate or short funds when rates rise keeps most of the long-duration gain without the 2022-style loss.
- Rules: at month end score TLT, IEF and SHY by the average of their 63- and 126-bar returns over cash; hold the best one (`top_n` = 1) if it beats cash; an empty slot goes to the last (shortest) fund if it beats cash, else cash.
- Src: Asness, Moskowitz & Pedersen (2013), Value and Momentum Everywhere, J. Finance 68(3); Moskowitz, Ooi & Pedersen (2012), Time Series Momentum, J. Financial Economics 104(2); Ilmanen (2011), Expected Returns, Wiley.
- Not yet run on real data; unit tests on synthetic bars only.

**S90 Gold and commodity trend with vol sizing (`gold_commodity_trend`)** - evidence B
- Hypothesis: gold and broad commodities move apart from stocks and trend over months, but also fall for years at a time (DBC lost more than half from 2008 to 2020), so a trend and momentum gate matters more than the asset.
- Rules: at month end hold each of GLD and DBC at 1/2 x min(1, 15% / 63-bar vol) while the close is above its 200-day SMA and the 126-bar return beats cash; between month ends sell a holding that closes more than 2% below its SMA.
- Src: Erb & Harvey (2006), The Strategic and Tactical Value of Commodity Futures, Financial Analysts J. 62(2); Miffre & Rallis (2007), Momentum Strategies in Commodity Futures Markets, J. Banking & Finance 31(6); Faber (2007), J. Wealth Management 9(4).
- Not yet run on real data; unit tests on synthetic bars only. DBC holds futures and suffers roll costs in contango.

**S91 Multi-asset dual momentum without tech-heavy funds (`diversified_dual_momentum`)** - evidence A for the momentum effects, C for this universe
- Hypothesis: Antonacci's relative plus absolute momentum works across asset classes, so a universe of US value, small caps, developed and emerging markets, REITs, gold and commodities, with IEF as the safe asset, should keep the trend premium while staying out of the tech concentration.
- Rules: at month end rank VTV, IWM, EFA, EEM, VNQ, GLD and DBC by 12-month return; hold the top 2 that beat cash, half each; each empty slot goes to IEF if its 12-month return beats cash, else cash.
- Src: Antonacci (2014), Dual Momentum Investing, McGraw-Hill; Asness, Moskowitz & Pedersen (2013), J. Finance 68(3); Faber (2007), J. Wealth Management 9(4).
- Not yet run on real data; unit tests on synthetic bars only.

**S92 Defensive sector rotation by risk-adjusted momentum (`defensive_sector_rotation`)** - evidence B for industry momentum, C for the sector list
- Hypothesis: within the low-beta sectors (utilities, staples, health care) plus energy and financials, momentum measured per unit of volatility picks steady leaders and avoids the whipsaw of raw-return ranking; leaving out technology and discretionary lowers the overlap with the tech-heavy blends.
- Rules: at month end score XLU, XLP, XLV, XLE and XLF by 126-bar excess return / 126-bar vol; hold the top 2 with a positive excess return that close above their 200-day SMA, half each; else cash.
- Src: Moskowitz & Grinblatt (1999), Do Industries Explain Momentum?, J. Finance 54(4); Baker, Bradley & Wurgler (2011), Benchmarks as Limits to Arbitrage: Understanding the Low-Volatility Anomaly, Financial Analysts J. 67(1); Barroso & Santa-Clara (2015), Momentum Has Its Moments, J. Financial Economics 116(1).
- Not yet run on real data; unit tests on synthetic bars only.

**S93 International and emerging-market momentum with a vol target (`intl_em_momentum`)** - evidence B
- Hypothesis: country and regional equity indices show momentum, and scaling the chosen basket to a vol target cuts exposure in the emerging-market crashes that do most of the damage.
- Rules: at month end score EFA, EEM, VWO, EWA and EWC by 13612W momentum (12 x 1-month + 4 x 3-month + 2 x 6-month + 12-month return); hold the top 2 with a positive score, scaled by min(1, 15% / basket vol over 63 bars); each empty slot goes to IEF if its own score is positive.
- Src: Rouwenhorst (1998), International Momentum Strategies, J. Finance 53(1); Keller & Keuning (2016), Protective Asset Allocation (PAA), SSRN working paper; Moreira & Muir (2017), Volatility-Managed Portfolios, J. Finance 72(4).
- Not yet run on real data; unit tests on synthetic bars only. EEM and VWO track nearly the same market, so they often rank together.

**S94 Managed-futures-style trend across asset classes (`managed_futures_trend`)** - evidence A for trend following, C for the long-only ETF version
- Hypothesis: the CTA recipe (EMA crossover signals at three speeds, inverse-vol weights, a portfolio-level vol target that counts correlations) on asset-class ETFs keeps much of the trend premium; long only, it cannot profit from falling markets but steps aside from them.
- Rules: every 5 bars, per asset signal = share of the 8/24, 16/48 and 32/96 EMA pairs pointing up; raw weight = signal / 63-bar vol; scale the book so the portfolio's realised vol is 10%, capped at 100% invested. Default list IWM, EFA, EEM, TLT, IEF, GLD, DBC, VNQ. Differs from `multi_tsmom_vol` (S82) in its signals, its rebalance speed and its portfolio-level (not per-asset) vol target.
- Src: Hurst, Ooi & Pedersen (2013), Demystifying Managed Futures, J. Investment Management 11(3); Baz, Granger, Harvey, Le Roux & Rattray (2015), Dissecting Investment Strategies in the Cross Section and Time Series, SSRN working paper; Hurst, Ooi & Pedersen (2017), J. Portfolio Management 44(1).
- Not yet run on real data; unit tests on synthetic bars only.

**S95 Credit- and yield-curve-timed equity/bond switch (`credit_curve_switch`)** - evidence B for credit spreads and the curve as recession signals, C for the switch
- Hypothesis: high-yield bonds lagging Treasuries and an inverted yield curve both warn of a downturn; with the equity trend as a third vote, holding equities only when two of three agree avoids part of the bear markets that credit leads.
- Rules: daily votes: HYG / IEF above its 50-bar average, VTV above its 200-day SMA, ^TNX - ^IRX above 0 (counted as on without ^TNX); two or more votes hold VTV, else IEF (optionally cash when IEF is below its own SMA). HYG is a signal only. The signals match the blend engine's credit and curve signals (`bm-blend` signals.rs).
- Src: Gilchrist & Zakrajsek (2012), Credit Spreads and Business Cycle Fluctuations, American Economic Review 102(4); Estrella & Mishkin (1998), Predicting U.S. Recessions: Financial Variables as Leading Indicators, Rev. Economics and Statistics 80(1); Faber (2007), J. Wealth Management 9(4).
- Not yet run on real data; unit tests on synthetic bars only. The curve inverted in 2022 well before any equity loss of note, so the curve vote may cost more than it saves; the grid tests `need` = 3 against 2.

**S96 Value and dividend ETF trend with a hysteresis band (`value_dividend_trend`)** - evidence A for value and trend separately, C for the combination
- Hypothesis: value and dividend funds hold little technology and earn the value premium; a 200-day trend filter with a band around the SMA keeps them out of the deep bear markets with fewer whipsaws than a plain crossover.
- Rules: per fund (VTV, SCHD, DVY) every bar: buy at 1/3 (or less if the others have grown) when the close is more than 1% above its 200-day SMA, sell when more than 1% below; trim back to equal weight at month ends when a weight drifts by more than 0.1.
- Src: Fama & French (1992), The Cross-Section of Expected Stock Returns, J. Finance 47(2); Asness, Moskowitz & Pedersen (2013), J. Finance 68(3); Faber (2007), J. Wealth Management 9(4).
- Not yet run on real data; unit tests on synthetic bars only. SCHD starts in late 2011, which shortens any backtest that includes it.

**S97 Covered calls on a non-tech ETF basket (`nontech_covered_calls`)** - evidence B for buy-writes, C for this basket, †
- Hypothesis: the buy-write premium found on the S&P 500 and the Russell 2000 also exists on energy and financials, whose implied vol runs higher; an equal-weight basket of XLE, XLF and IWM writes calls on markets that move apart from tech.
- Rules: hold a third in each fund (rebalanced at month ends past a 0.1 drift, closing a fund's calls before its shares are trimmed); write one 30-delta call per 100 shares 30 days out; buy back at 70% of the credit kept, else hold to expiry. Calls only, always covered.
- Src: Whaley (2002), Return and Risk of CBOE Buy Write Monthly Index, J. Derivatives 10(2); Kapadia & Szado (2007), The Risk and Return Characteristics of the Buy-Write Strategy on the Russell 2000 Index, J. Alternative Investments 9(4); Israelov & Nielsen (2014), Covered Call Strategies: One Fact and Eight Myths, Financial Analysts J. 70(6).
- Not yet run on real data; unit tests on synthetic bars only. Synthetic option prices (model vol 1.1 x 20-day realised vol on non-SPY funds, fixed skew).

**S98 Breadth-momentum asset allocation, VAA style (`vaa_breadth`)** - evidence C (practitioner papers, out-of-sample record short)
- Hypothesis: the number of risk assets with negative momentum (breadth) is an early crash signal; moving to defence as soon as a few markets weaken avoids most bear markets at the cost of some false alarms.
- Rules: at month end score VTV, IWM, EFA, EEM, VNQ, GLD, DBC and TLT, and the defensive SHY and IEF, by 13612W; defence share = min(1, bad / 2), where bad counts risk assets with a score at or below zero; the rest goes to the top 3 risk assets with a positive score; the defence to the best defensive fund with a positive score, else cash.
- Src: Keller & Keuning (2017), Breadth Momentum and Vigilant Asset Allocation (VAA): Winning More by Losing Less, SSRN working paper; Keller & Keuning (2018), Breadth Momentum and the Canary Universe: Defensive Asset Allocation (DAA), SSRN working paper.
- Not yet run on real data; unit tests on synthetic bars only. The original VAA universe includes SPY and QQQ-like growth funds; this one leaves them out by design.

**S99 Leveraged sector momentum with vol targeting and a VIX-term exit (`lev_sector_momentum`)** - evidence A for industry momentum, B for vol scaling, C on 3x sector funds
- Hypothesis: industry momentum carries over to 3x sector funds if each holding is sized by its own vol and the book goes to cash on the signals that came before the worst leveraged losses: the market below its 200-day SMA and an inverted VIX term structure (VIX above VIX3M, which marked the acute phase of 2008, 2011, 2018 Q4, 2020 and 2022).
- Rules: symbols SPY (signal only), TECL, SOXL, FAS, CURE, DRN, UTSL, LABU. Every 5 bars rank the funds by 63-bar return per unit of 63-bar vol; hold the top 2 that gained and close above their 50-day SMA at min(1, 0.5 / 21-bar vol) / 2 each. Daily: sell a holding below its SMA; all to cash while SPY is below its 200-day SMA or VIX >= VIX3M; every weight times the drawdown governor (`dd_budget` 0.4). Needs ^VIX and ^VIX3M (cash without them unless `term` = 0).
- Src: Moskowitz & Grinblatt (1999), Do Industries Explain Momentum?, J. Finance 54(4); Moreira & Muir (2017), Volatility-Managed Portfolios, J. Finance 72(4); Simon & Campasano (2014), The VIX Futures Basis: Evidence and Trading Strategies, J. Derivatives 21(3); Cheng & Madhavan (2009), J. Investment Management 7(4).
- Not yet run on real data; unit tests on synthetic bars only. Several 3x sector funds are young (DRN, CURE, UTSL) or were reverse-split after deep losses, so real backtests are short and survivor-biased.

**S100 Leveraged-ETF trend with an ATR stop and fast re-entry (`lev_trend_atr`)** - evidence B for trend, C for the stop on a 3x fund
- Hypothesis: a chandelier stop measured on the 3x fund itself leaves a crash after one bad week rather than after the index's 150-day average turns, and re-entering on a 10-day breakout as soon as the trend resumes keeps most of the upside that a cooldown gives away.
- Rules: QQQ and TQQQ by default. Enter when QQQ is above its 150- and 20-day SMAs and its 21-day vol is under 35%, at min(1, 0.6 / TQQQ 21-bar vol). Exit on a close 3 x ATR(14) of TQQQ below its highest close since entry, QQQ below the 150-day SMA, or vol above 35%. After any exit re-enter on the same rule plus a close above the prior 10-bar high. Weights times the drawdown governor (0.4).
- Src: LeBeau & Lucas (1992), Technical Traders Guide to Computer Analysis of the Futures Markets; Wilder (1978), New Concepts in Technical Trading Systems; Moreira & Muir (2017), J. Finance 72(4); Cheng & Madhavan (2009), J. Investment Management 7(4).
- Not yet run on real data; unit tests on synthetic bars only. The weakest of the seven in synthetic chop: repeated stops at 3 x a 3x fund's ATR cost 5-20% a trade, which the governor limits but does not prevent.

**S101 Leveraged dip buyer with VIX contango and a stop (`lev_dip_contango`)** - evidence B for short-term reversal in uptrends, C for the contango gate on 3x funds
- Hypothesis: `lev_dip_buyer` (S72) survived the stress study except one V-crash seed (-79%) because it holds a falling dip at 3x until the RSI recovers. Buying dips only while the VIX curve is in contango (the market prices the stress as passing), with a 5% index stop and an exit when the curve inverts, keeps the bounce trades and cuts the ones that turn into crashes.
- Rules: SPY and UPRO by default. Buy UPRO at min(1, 0.6 / its 21-bar vol) when SPY's RSI(2) is below 10, SPY is above a 200-day SMA that is higher than 21 bars ago, and VIX < 0.95 x VIX3M. Sell after RSI(2) > 70, 10 bars, a SPY close 5% under the signal close, or VIX > VIX3M. Needs ^VIX and ^VIX3M (never buys without them unless `term` = 0).
- Src: Connors & Alvarez (2009), Short Term Trading Strategies That Work; Simon & Campasano (2014), J. Derivatives 21(3); Whaley (2000), The Investor Fear Gauge, J. Portfolio Management 26(3).
- Not yet run on real data; unit tests on synthetic bars only. ^VIX3M starts in 2006, so real tests cannot cover earlier crashes. Expect few trades a year.

**S102 Dual-speed trend on leveraged ETFs (`lev_dual_speed`)** - evidence B for trend, C for the asymmetric speeds
- Hypothesis: a slow, demanding entry (200-day SMA rising, six-month momentum above cash, three closes above the 20-day SMA) avoids whipsaw re-entries in a bear market, while a fast exit (a close 1% under the 20-day SMA) takes a 3x fund out before the slow average's lag compounds three times over.
- Rules: pairs SPY/UPRO and QQQ/TQQQ by default, half each, each fund at min(1, 0.6 / its 21-bar vol) / 2 while in, times the drawdown governor (0.4).
- Src: Faber (2007), A Quantitative Approach to Tactical Asset Allocation, J. Wealth Management 9(4); Moskowitz, Ooi & Pedersen (2012), Time Series Momentum, J. Financial Economics 104(2); Avellaneda & Zhang (2010), Path-Dependence of Leveraged ETF Returns, SIAM J. Financial Mathematics 1(1).
- Not yet run on real data; unit tests on synthetic bars only.

**S103 Leveraged risk parity with vol caps and a rates-regime switch (`lev_risk_parity`)** - evidence B for risk parity, C for the switch
- Hypothesis: the popular 3x stock / 3x Treasury mix (UPRO/TMF) relies on bonds rising when stocks fall; in 2022 both fell and the mix lost most of its value. Dropping the bond sleeve when the 63-day stock-bond correlation turns positive (or the bond fund breaks its trend), and targeting portfolio vol with a mid-month emergency resize, keeps the diversification when it exists and sidesteps it when it does not.
- Rules: UPRO, TMF, UGL by default. At month ends, sleeves above their 200-day SMA get inverse 63-day-vol weights (TMF only at correlation <= 0.3 with UPRO); scale to 25% realised portfolio vol, each sleeve <= 60%, total <= 100%. Daily: sell a sleeve below its SMA; resize the book if its 21-day vol tops 1.5 x the target.
- Src: Asness, Frazzini & Pedersen (2012), Leverage Aversion and Risk Parity, Financial Analysts J. 68(1); Qian (2005), Risk Parity Portfolios, PanAgora; Johnson, Pruitt & Stevens (2023), The Stock-Bond Correlation, Annual Review of Financial Economics 15; Moreira & Muir (2017), J. Finance 72(4).
- Not yet run on real data; unit tests on synthetic bars only. TMF and UGL start in 2009 and 2008.

**S104 High-beta momentum with per-name vol sizing and a drawdown governor (`beta_momentum_brake`)** - evidence A for momentum, B for vol scaling and the brake
- Hypothesis: concentrated momentum in high-beta large caps earns the most in bull markets and crashes the worst; sizing each name by its own vol, selling names that break their 50-day SMA, going to cash when fewer than half the names are above their 200-day SMAs, and a TIPP governor on equity keep the upside with a bounded drawdown.
- Rules: NVDA, AMD, TSLA, META, AVGO, NFLX, MU, AMZN by default. At month ends hold the top 3 by the return from 126 to 5 bars ago that beat cash and are above their 50-day SMA, each at min(1, 0.4 / 63-bar vol) / 3, times the governor (`dd_budget` 0.4).
- Src: Jegadeesh & Titman (1993), J. Finance 48(1); Barroso & Santa-Clara (2015), Momentum Has Its Moments, J. Financial Economics 116(1); Daniel & Moskowitz (2016), Momentum Crashes, J. Financial Economics 122(2); Grossman & Zhou (1993), Mathematical Finance 3(3).
- Not yet run on real data; unit tests on synthetic bars only. Today's high-beta winners chosen with hindsight: the default list is survivor-biased.

**S105 Levered deep in-the-money LEAPS calls with a trend filter (`itm_leaps_trend`)** - evidence C, †
- Hypothesis: deep in-the-money calls about ten months out give up to 2x the index's exposure with the loss capped at the premium; holding them only in a confirmed uptrend (close and 50-day SMA above the 200-day) with realised vol under 35%, and capping the premium at 40% of equity, bounds the crash loss by construction while the rest of the account earns T-bills.
- Rules: QQQ by default; one 80-delta call 300 days out sized for 1.5x notional, premium <= 40% of equity; rolled at 90 days to expiry or a 20% move; closed when the trend or vol test fails. Long calls only. Differs from `itm_call_replacement` (S85) in its leverage, premium cap and vol exit, and from `leaps_trend_call` (S61) in its notional sizing.
- Src: McMillan (2002), Options as a Strategic Investment; Faber (2007), J. Wealth Management 9(4); Moreira & Muir (2017), J. Finance 72(4); Coval & Shumway (2001), Expected Option Returns, J. Finance 56(3).
- Not yet run on real data; unit tests on synthetic bars only. Synthetic option prices; the financing cost inside a deep call's strike is the main thing synthetic prices may get wrong.

Consensus rules (round sixteen, S106-S108). The walk-forward test of the generated rules (`docs/lab/generated/walkforward.md`) found that picking rules by their recent results added nothing over holding all of them equally, while holding many trend rules with market filters did cut crash losses. These three turn "hold many rules" into one position: each day a fixed panel votes, every distinct (entry, filter) pair of the generated rules on QQQ shares (108 pairs; `panel` 1 uses the first generator's 44), chosen by rule, not by results, and the traded vote is the mean of the last 5 daily votes. Code: `crates/bm-backtest/src/strategies/consensus.rs`. Not run on real data; synthetic stress and walk-forward paths only. The VIX term-structure filter in the synthetic paths is built from the same simulated market, which flatters it.

**S106 Consensus trend (`consensus_trend`)** - evidence B for trend and ensembles, C for the vote sizing
- Rules: hold QQQ at the share of panel members that are long, cash for the rest, cash below `threshold`. Long only, no margin.
- Synthetic results (`bm-lab stress`, `bm-lab generate --walk-forward`): no blow-ups, worst drawdown 20% across the stress scenarios; on the 50 fresh 20-year chained paths CAGR median +3% / p10 +2%, Sharpe 0.17, worst drawdown 32%, against all rules equally +2% / +1%, 0.04, 25% and hold QQQ +0% / -4%, 0.03, 88%.

**S107 Consensus leverage tiers (`consensus_lev`)** - evidence C
- Rules: cash below `threshold`, then QQQ, QLD or TQQQ in three vote bands with hysteresis; at most QQQ while QQQ's 21-day realised vol is above `vol_cap`. Long only, no margin.
- Synthetic results: worst stress drawdown 69% (sideways chop); on the chained paths CAGR median +4% / p10 -3%, worst drawdown 82%, 5 of 50 paths below a 75% drawdown. The leverage adds median return but brings the chop and crash losses back; not a candidate without a stronger brake.

**S108 Consensus with covered calls (`consensus_calls`)** - evidence C, †
- Rules: hold QQQ while the vote is long; write covered calls only while the vote is under `write_below` (weak trend, where capped upside costs least). Short calls only against shares; no puts.
- Synthetic results: no blow-ups, worst stress drawdown 36%; on the chained paths CAGR median +2% / p10 -1%, Sharpe 0.02. Synthetic option prices.

Consensus rules, round seventeen (S109-S110). Two answers to round sixteen: `consensus_lev` blew up on 5 of 50 chained paths, and the generated rules lose most of their edge to costs (survivors turn over 300% to 1,500% a year; the median break-even cost is about 18 bps). Same panel and 5-day vote as S106-S108; every constant below is set from what it is for, not tuned on results. Code: `crates/bm-backtest/src/strategies/consensus.rs`.

**S109 Consensus leverage tiers with a brake (`consensus_lev_braked`)** - evidence C
- Hypothesis: the leverage of `consensus_lev` paid in calm uptrends and lost the account in chop and crashes; letting 2x and 3x run only in a calm market near its high, and cutting to 1x after a drawdown of the rule's own, keeps most of the upside and bounds the loss.
- Rules: cash below `threshold`, then QQQ, QLD or TQQQ in three vote bands with hysteresis, as S107. QLD and TQQQ also need QQQ's 21-day realised vol under 20% (a daily-reset 3x fund loses about 3 x variance a year to rebalancing: 12% at 20% vol, 19% at 25%) and QQQ within 10% of its 252-day high (the usual line of a correction). Brake: when the rule's equity is `dd_brake` (20%) under its running peak it drops at once to QQQ (cash on a weak vote) and stays at most 1x for 63 days (a quarter); then the peak restarts from that day. Long only, no margin.
- Src: Avellaneda & Zhang (2010), Path-Dependence of Leveraged ETF Returns, SIAM J. Financial Mathematics 1(1); Moreira & Muir (2017), J. Finance 72(4); Grossman & Zhou (1993), Mathematical Finance 3(3).
- Synthetic results (`bm-lab stress`, 6 scenarios x 10 seeds): no blow-ups; worst drawdown 56% (sideways chop) against 69% for `consensus_lev`, 44% in the V-shaped crash (59%), 45% in rates 2022 (48%), 45% in the tech crash (49%); median chop return -22% (-30%). Bull and slow-crash medians about the same (+33% and +29%), the V crash lower (+39% against +57%). On these paths the vol and near-high gates do most of the work and the brake rarely binds first; better, not yet safe: a 56% drawdown is still too deep for a candidate. Chained-path results come with the next `bm-lab generate --walk-forward` run (it is one of the consensus references there).

**S110 Slow consensus (`consensus_slow`)** - evidence C
- Hypothesis: the vote's information is slow (trend states that last months), so reading it once a week with wide bands keeps most of it at a fraction of the turnover.
- Rules: the vote (5-day mean, computed every day) is acted on only on the first trading day of each calendar week: from cash buy QQQ at full weight when it is above `enter` (0.6); once long, sell only when it is below `exit` (0.4). No resizing in between. Long only, no margin.
- Src: Garleanu & Pedersen (2013), Dynamic Trading with Predictable Returns and Transaction Costs, J. Finance 68(6); Hurst, Ooi & Pedersen (2017), JPM 44(1).
- Synthetic results (`bm-lab stress`, 6 scenarios x 10 seeds): no blow-ups; worst drawdown 36% (V-shaped crash), 30% sideways chop, at most 27% elsewhere; in the market 15% (slow crash) to 57% (V crash) of the time; bull median +23% against +20% for `consensus_trend`. All in or all out, so its drawdowns are deeper than the vote-share sizing of `consensus_trend` (worst 20%); what it buys is turnover: one order per band crossing, checked weekly.

Consensus rules, round twenty-one (S111). Leverage above 1x through margin is refused by `bm-risk`, and the levered survivor blends of round 19 run in the lab only. Long calls paid in full give leverage with a loss bounded by the premium and no borrowing. Code: `crates/bm-backtest/src/strategies/consensus.rs`.

**S111 Consensus with deep in-the-money calls (`consensus_itm_calls`)** - evidence C, †
- Hypothesis: the consensus vote's trend states pay for exposure above 1x, and a deep in-the-money call carries that exposure without margin or a daily-reset fund's decay, with the worst case known in advance (the premium).
- Rules: while the vote (5-day mean of the panel, as S106) is at or above `threshold` (0.25), hold long SPY calls at `delta` (0.8) about `dte` (90) days out, sized for a delta-adjusted notional of `exposure` (1.5) x equity: contracts x 100 x spot x delta = 1.5 x equity, about 20% of equity in premium at a VIX near 18. The premium is paid in full from cash, capped at half of equity; the rest earns the cash yield. Rolled at `roll_dte` (21) days to expiry or when the delta drifts more than `delta_band` (0.1) from target; closed at the next open when the vote turns off. Long calls only: no puts, no short options, no margin. `bm-risk` accepts a long call paid in full (cash after the order at or above zero, defined risk); its position and order-size limits still apply live.
- Src: McMillan (2002), Options as a Strategic Investment; Frazzini & Pedersen (2022), Embedded Leverage, Review of Asset Pricing Studies 12(1); Hurst, Ooi & Pedersen (2017), JPM 44(1).
- Synthetic results (quick sanity run, 6 `bm-lab stress` scenarios x 3 seeds): median CAGR +0.5%, worst drawdown 65% (sideways chop, -18% a year), against +4.7% and 20% for `consensus_trend`. Four to ten round trips a year at the model's option spread, and new time value at every roll, eat the leverage; not a candidate as it stands. The holdout comparison comes with the next `bm-lab generate --holdout` run (it is one of the consensus rows there). Synthetic option prices.

---

## 2. Yahoo Finance keyless access (verified live 2026-12-08)

The API is unofficial and undocumented. Yahoo closed its public API in 2017. Everything below is observed behavior and can change without notice.

### 2.1 What works right now

| Purpose | URL template | Auth | Verified status |
|---|---|---|---|
| OHLCV history | `https://query1.finance.yahoo.com/v8/finance/chart/{SYM}?period1={unix}&period2={unix}&interval={iv}&events=div,splits,capitalGains&includeAdjustedClose=true` | none (browser `User-Agent` required) | 200 |
| same, by range | `.../v8/finance/chart/{SYM}?range={rng}&interval={iv}` | none + UA | 200 |
| Symbol search and news | `https://query1.finance.yahoo.com/v1/finance/search?q={text}` | none + UA | 200 |
| Cookie bootstrap | `GET https://fc.yahoo.com/` | — | returns **404 but sets the `A3` cookie** on `.yahoo.com` |
| Crumb | `GET https://query1.finance.yahoo.com/v1/test/getcrumb` (with the A3 cookie) | cookie | 200, text body such as `oq1p7f/dLYT` |
| Option chain | `https://query2.finance.yahoo.com/v7/finance/options/{SYM}?crumb={crumb}[&date={expiryUnix}]` | cookie + crumb | 200 |
| Batch quotes | `https://query2.finance.yahoo.com/v7/finance/quote?symbols={A,B,%5EVIX}&crumb={crumb}` | cookie + crumb | 200 |
| Fundamentals and profile | `https://query2.finance.yahoo.com/v10/finance/quoteSummary/{SYM}?modules={m1,m2}&crumb={crumb}` | cookie + crumb | 200 |

Requests that fail (verified):
- Any request with no `User-Agent` (curl default): **429** `Edge: Too Many Requests`, immediately, even on the chart endpoint.
- `v7/finance/options` without a crumb: **401** `{"finance":{"error":{"code":"Unauthorized","description":"Invalid Crumb"}}}`.
- `v7/finance/quote` without a crumb: **401** `"User is unable to access this feature"`.
- `v1/test/getcrumb` without the cookie: **401** `"Invalid Cookie"`.
- `v7/finance/download/{SYM}` (the old CSV endpoint): **401**. It has been dead since 2024. Do not use it.
- Interval range violations: **422** (see below).
- Unknown symbol: `chart.error = {"code":"Not Found","description":"No data found, symbol may be delisted"}`.

The `query1` and `query2` hosts were interchangeable in every test.

### 2.2 Chart endpoint details

Parameters:
- `interval`: `1m 2m 5m 15m 30m 60m 90m 1h 1d 5d 1wk 1mo 3mo`.
- `range`: `1d 5d 1mo 3mo 6mo 1y 2y 5y 10y ytd max`. Alternatively use `period1` and `period2` in Unix seconds. Negative values (pre-1970) work.
- `includePrePost=true|false`. `events=div,splits,capitalGains`. `includeAdjustedClose=true`.

Intraday limits (verified with 422 responses):

| interval | max lookback | per-request window |
|---|---|---|
| `1m` | last **30 days** | ≤ **8 days** (error text: "Only 8 days worth of 1m granularity data are allowed to be fetched per request.") |
| `2m 5m 15m 30m 90m` | last **60 days** | full 60 days OK. 61 days returns 422. |
| `60m` / `1h` | last **730 days** | 2y OK. 3y returns 422. |
| `1d 1wk 1mo 3mo` | unlimited | SPY returns 8,523 daily bars from 1993-01-29 |

History start dates (verified): `SPY` 1993-01-29. `^VIX` 1990-01-02. `^PUT` 1996-08-02. `^GSPC` daily goes back to the 1920s,
but `^GSPC` with `interval=1mo` starts only 1985-01. Resample daily data instead. `VFINX` starts 1984-12. `VBMFX` starts 1986-11. `BIL` starts 2007-05.
`^IRX` (13-week T-bill yield, in percent) and `^TNX` (10-year yield) cover 1985 and earlier.

Response shape (field names verified):
```
chart.result[0].meta: currency, symbol, exchangeName, fullExchangeName, instrumentType, firstTradeDate,
  regularMarketTime, gmtoffset, timezone, exchangeTimezoneName, regularMarketPrice, chartPreviousClose,
  fiftyTwoWeekHigh/Low, regularMarketDayHigh/Low, regularMarketVolume, longName, shortName, priceHint,
  currentTradingPeriod{pre,regular,post}, dataGranularity, range, validRanges[]
chart.result[0].timestamp[]                       unix seconds; daily bars are stamped at the session open (09:30 ET as UTC)
chart.result[0].indicators.quote[0].{open,high,low,close,volume}[]   values may be null (missing bar)
chart.result[0].indicators.adjclose[0].adjclose[]  only for interval >= 1d
chart.result[0].events.dividends{"<ts>":{amount,date}}
chart.result[0].events.splits{"<ts>":{date,numerator,denominator,splitRatio:"4:1"}}
chart.error: null | {code, description}
```
Semantics: `close` is **split-adjusted but not dividend-adjusted**. `adjclose` is split- and dividend-adjusted, backward from
today, using CRSP-style multiplicative factors. `open`, `high` and `low` are split-adjusted only. To get adjusted OHLC, multiply them by `adjclose/close` for that bar.
Every new dividend rewrites the history of `adjclose`, so store the raw responses and recompute (see §4.5).

Map dates using `meta.exchangeTimezoneName` (America/New_York), never the local time zone. While the market is open, the
last bar is a live partial bar. Drop it, or flag it, if `timestamp` is ≥ today's session open and `meta.regularMarketTime` < the session close.

### 2.3 Options endpoint details

`GET /v7/finance/options/{SYM}?crumb=…` returns the nearest expiry. Add `&date={expirationDate}` for the others.

```
optionChain.result[0]: underlyingSymbol, expirationDates[] (unix, 00:00 UTC of the expiry date), strikes[], hasMiniOptions,
  quote{...same object as v7/quote...}, options[0]{expirationDate, hasMiniOptions, calls[], puts[]}
calls[i]/puts[i]: contractSymbol ("SPY261208C00555000" = OCC root+YYMMDD+C/P+strike*1000 8 digits), strike, currency,
  lastPrice, change, percentChange, volume, openInterest, bid, ask, contractSize ("REGULAR"), expiration,
  lastTradeDate, impliedVolatility (decimal), inTheMoney
```
On 2026-12-08, SPY had 32 expiries and 148 strikes. A single far expiry returned 234 calls and 188 puts. A full SPY chain is therefore about 33 requests.

Caveats:
- `impliedVolatility` from Yahoo is unreliable. A deep-ITM 0DTE call showed 1.82. **Compute your own IV from the mid quote** (§3.4).
- Outside market hours, `bid` and `ask` are often 0. Fall back to `lastPrice` and mark the quote stale.
- Data is delayed (`exchangeDataDelayedBy` is in the quote). Options are typically 15 minutes delayed.
- Keys can be missing on illiquid contracts. Parse every field as `Option`.

### 2.4 Quote and quoteSummary

`v7/finance/quote` fields include: `regularMarketPrice`, `regularMarketChange(Percent)`, `regularMarketTime`, `bid`, `ask`, `bidSize`,
`askSize`, `regularMarketVolume`, `averageDailyVolume3Month`, `fiftyDayAverage`, `twoHundredDayAverage`, `trailingAnnualDividendYield`,
`dividendYield`, `trailingPE`, `epsTrailingTwelveMonths`, `sharesOutstanding`, `marketState` (PRE/REGULAR/POST/CLOSED),
`exchangeDataDelayedBy`, `quoteType`, `fiftyTwoWeekLow/High`.

`v10/finance/quoteSummary` `modules` (comma-separated): `price`, `summaryDetail`, `defaultKeyStatistics`, `financialData`,
`calendarEvents` (next earnings and ex-dividend dates), `earnings`, `earningsHistory`, `earningsTrend`, `assetProfile`,
`recommendationTrend`, `upgradeDowngradeHistory`, `incomeStatementHistory(Quarterly)`, `balanceSheetHistory(Quarterly)`,
`cashflowStatementHistory(Quarterly)`, `topHoldings`/`fundProfile` (ETFs). Numbers come as `{raw, fmt}`.
Fundamentals cover only about 4 annual or 5 quarterly periods and are **not point-in-time**. They are useless for historical backtests.

### 2.5 Session bootstrap algorithm (what yfinance 1.8.0 does, simplified)

yfinance (PyPI 1.8.0, December 2026) defaults to cookie strategy **`basic`**:
1. `GET https://fc.yahoo.com` with redirects allowed. It tolerates failure: "chart API works without its cookie".
2. `GET https://query1.finance.yahoo.com/v1/test/getcrumb` and cache the crumb with the cookie jar.
3. On any ≥ 400 response, toggle to strategy **`csrf`**: `GET https://guce.yahoo.com/consent`, parse the consent form (`csrfToken`,
   `sessionId`), POST to `https://consent.yahoo.com/v2/collectConsent?sessionId=…` with `agree=['agree','agree']`, `consentUUID=default`,
   then `GET https://guce.yahoo.com/copyConsent?sessionId=…`, then `GET https://query2.finance.yahoo.com/v1/test/getcrumb`.
   This path matters for EU IP addresses, which get the GDPR consent wall.
4. A crumb body of `Too Many Requests` or an HTTP 429 raises `YFRateLimitError`. Transient errors are retried with `2^attempt` second sleeps.
5. It uses **`curl_cffi`** (≥ 0.17) to impersonate Chrome's TLS and HTTP/2 fingerprint. This implies Yahoo fingerprints clients.
   Our plain `curl` with a Chrome UA passed on 2026-12-08, but that is the main fragility risk.
6. Price repair: it fixes the 100× currency unit mix-ups (GBp vs GBP), missing split adjustments, and the duplicate live row.

Beefmaster's Rust client should do the same, minus the consent POST unless needed:
```
on start: GET fc.yahoo.com (ignore status) -> GET query1 /v1/test/getcrumb -> cache (cookie A3, crumb) in SQLite with timestamp
every request: browser UA ("Mozilla/5.0 ... Chrome/131 ..."), Accept: */*, cookie jar; append &crumb= for v7/v10
on 401: refresh cookie+crumb once, retry once
on 429: exponential backoff with jitter (2s, 4s, 8s ... cap 120s); open a circuit breaker for 15 min after 5 consecutive 429s
throttle: token bucket ~1 req/s sustained, burst 5 (limits are undocumented and appear to be per IP)
cache: daily bars immutable once T+1 has passed, except adjclose; refetch window = last stored date - 10 days
```

### 2.6 Rate limits and ToS

- Yahoo publishes no limits. Community reports (yfinance issues #2128 and #2431, 2024-2025) describe IP-based 429s after hundreds to about 1,000 rapid
  requests. The crumb endpoint itself is often the first to return 429. Design for a universe of ≤ 200 tickers, refreshed once daily for bars.
  Fetch option chains on demand only.
- Yahoo's terms allow personal, non-commercial use and forbid redistribution. yfinance's README says the API is "intended for
  personal use only". Keep Beefmaster personal. Do not ship cached data in releases. Show the attribution "Data: Yahoo Finance (unofficial,
  delayed)". Keep the data source behind a `MarketData` trait so it can be swapped (Stooq CSV, Tiingo, or a paid feed) if Yahoo blocks access.

---

## 3. Options math

Notation: S = spot, K = strike, T = years to expiry, r = continuously compounded risk-free rate, q = continuous dividend
yield, b = r − q (cost of carry), σ = volatility. N = standard normal CDF. n(x) = e^(−x²/2)/√(2π). F = S·e^{(r−q)T}.

### 3.1 Inputs
- T = (expiry timestamp − now) / (365 × 86400). Expiry = 16:00 ET on the expiry date. SPX AM-settled monthlies expire at the open,
  so use 09:30 ET for those. Use calendar time. Optionally switch to trading-time vol for DTE < 7.
- r: `^IRX` / 100 is a discount-basis yield on a 91-day bill. Convert with r = ln(1 + y_bey), where the bond-equivalent yield is
  y_bey ≈ 365·y_d / (360 − 91·y_d). For better accuracy, interpolate `^IRX` and `^FVX` by tenor. The error is small for DTE < 1 year.
- q: `summaryDetail.dividendYield` or `trailingAnnualDividendYield` from Yahoo, converted as q = ln(1 + yield).
  For single stocks with a known ex-date before expiry, the discrete-dividend method is better: S* = S − Σ PV(Dᵢ), then use q = 0.

### 3.2 Black-Scholes-Merton (Merton 1973 continuous dividend)
```
d1 = [ln(S/K) + (r − q + σ²/2)T] / (σ√T)
d2 = d1 − σ√T
C  = S e^{−qT} N(d1) − K e^{−rT} N(d2)
P  = K e^{−rT} N(−d2) − S e^{−qT} N(−d1)
Put-call parity: C − P = S e^{−qT} − K e^{−rT}
```
For N(x), use `statrs::distribution::Normal` or the erfc form 0.5·erfc(−x/√2). For the inverse, use Acklam or Wichura AS241.

### 3.3 Greeks (per unit underlying; θ per year; vega and ρ per 1.00 vol/rate)
```
Delta   call: e^{−qT} N(d1)                  put: −e^{−qT} N(−d1)
Gamma   both: e^{−qT} n(d1) / (S σ √T)
Vega    both: S e^{−qT} n(d1) √T             (divide by 100 for "per vol point")
Theta   call: −S e^{−qT} n(d1) σ/(2√T) − r K e^{−rT} N(d2) + q S e^{−qT} N(d1)
        put : −S e^{−qT} n(d1) σ/(2√T) + r K e^{−rT} N(−d2) − q S e^{−qT} N(−d1)
        (divide by 365 for per-calendar-day theta)
Rho     call: K T e^{−rT} N(d2)               put: −K T e^{−rT} N(−d2)          (÷100 per 1%)
Phi(q)  call: −T S e^{−qT} N(d1)              put: T S e^{−qT} N(−d1)
Vanna   both: −e^{−qT} n(d1) d2 / σ           (= ∂Delta/∂σ = ∂Vega/∂S)
Volga   both: Vega · d1 d2 / σ
Charm   call: q e^{−qT} N(d1) − e^{−qT} n(d1) [2(r−q)T − d2 σ√T] / (2 T σ√T)
        put : −q e^{−qT} N(−d1) − e^{−qT} n(d1) [2(r−q)T − d2 σ√T] / (2 T σ√T)
        (this is −∂Delta/∂T, i.e. delta change per year of time passing)
Speed   both: −(Gamma/S) (1 + d1/(σ√T))
Zomma   both: Gamma (d1 d2 − 1)/σ
Color   both: −e^{−qT} n(d1)/(2 S T σ√T) · [2qT + 1 + (2(r−q)T − d2 σ√T) d1/(σ√T)]
Dual delta (∂/∂K)  call: −e^{−rT} N(d2)   put: e^{−rT} N(−d2)
```
The UI shows Delta, Gamma, Theta/day, Vega/pt and Rho/1%. Position Greeks = Σ qtyᵢ · 100 · greekᵢ (shares: Delta = qty, all others 0).
Test with Hull's example: S = 42, K = 40, r = 0.10, σ = 0.20, T = 0.5, q = 0 gives C = 4.76 and P = 0.81.

### 3.4 Implied volatility solver
```
input: price P_mkt (use mid = (bid+ask)/2; reject if ask<=0 or bid>ask), S,K,T,r,q, type
1. Bounds check: intrinsic_fwd = max(0, ±(S e^{−qT} − K e^{−rT})); upper = S e^{−qT} (call) or K e^{−rT} (put).
   If P_mkt <= intrinsic_fwd + 1e-8 -> IV = NaN ("below intrinsic"); if P_mkt >= upper -> NaN.
2. Initial guess: Brenner-Subrahmanyam σ0 = √(2π/T) · P_mkt / S   (for OTM use Corrado-Miller:
   σ0 = √(2π/T)/(S'+K') · [P − (S'−K')/2 + √((P − (S'−K')/2)² − (S'−K')²/π)],  S' = S e^{−qT}, K' = K e^{−rT};
   if the radicand < 0, use 0). Clamp σ0 to [0.05, 3].
3. Newton: σ_{n+1} = σ_n − (BS(σ_n) − P_mkt)/Vega(σ_n). Stop when |BS − P| < 1e-8·max(1,P) or after 50 iterations.
   Maintain a bracket [lo, hi] = [1e-4, 5.0], updating lo or hi from the sign of BS(σ) − P each step.
4. Fallback to bisection (or Brent) inside [lo, hi] if Vega < 1e-8, the Newton step leaves the bracket, or there is no convergence in 50 steps.
   100 bisection steps on [1e-4, 5] gives 1e-30 resolution. Stop at 1e-7.
```
Use OTM options only for the vol surface: puts for K < F and calls for K ≥ F. ITM prices are noisy, and IV from them adds no information because of put-call parity.
A production-grade alternative is Jäckel (2015) "Let's Be Rational", *Wilmott*, which converges to machine precision in 2 iterations. It is optional.

### 3.5 American options
US equity and ETF options (SPY, single stocks) are American. SPX, XSP and NDX are European and cash-settled.
American calls on non-dividend payers equal European calls. Early exercise matters for puts, and for calls just before ex-dividend dates.

**Recommended: CRR binomial (Cox, Ross & Rubinstein 1979, *JFE* 7(3))** with n = 200-500 steps:
```
Δt = T/n, u = e^{σ√Δt}, d = 1/u, p = (e^{(r−q)Δt} − d)/(u − d), disc = e^{−rΔt}
terminal: V_j = payoff(S u^j d^{n−j}), j=0..n
backward: V_j = max(exercise(S u^j d^{i−j}), disc·(p V_{j+1} + (1−p) V_j))
Greeks from the tree: Delta = (V_u − V_d)/(S u − S d) at step 1; Gamma from step 2; Theta = (V_{2,mid} − V_0)/(2Δt)
```
Odd-even oscillation: average the n and n+1 results, or use BBS (replace the last step with BS values; Broadie & Detemple 1996, *RFS* 9(4)).
Discrete dividends: subtract PV(dividends) from S (escrowed model) and run the tree on S*. Cost is O(n²). With n = 300 that is about 45k nodes, which takes under 1 ms in Rust.

**Fast closed form: Bjerksund-Stensland (1993)**, in Haug's notation. It is used for the chain grid and computed per strike on each refresh.
```
Call C(S,K,T,r,b,σ); if b >= r: return European BSM call (no early exercise).
β  = (1/2 − b/σ²) + √((b/σ² − 1/2)² + 2r/σ²)
B∞ = β/(β−1) · K ;  B0 = max(K, r/(r−b) · K)
h(T) = −(bT + 2σ√T) · B0/(B∞ − B0)
I  = B0 + (B∞ − B0)(1 − e^{h(T)})          (trigger price)
α  = (I − K) I^{−β}
if S >= I: C = S − K
else C = α S^β − α φ(S,T,β,I,I) + φ(S,T,1,I,I) − φ(S,T,1,K,I) − K φ(S,T,0,I,I) + K φ(S,T,0,K,I)
φ(S,T,γ,H,I) = e^{λ} S^γ [ N(d) − (I/S)^κ N(d − 2 ln(I/S)/(σ√T)) ]
  λ = [−r + γ b + ½ γ(γ−1) σ²] T
  d = −[ln(S/H) + (b + (γ − ½) σ²) T] / (σ√T)
  κ = 2b/σ² + (2γ − 1)
American put via put-call transformation: P(S,K,T,r,b,σ) = C(K,S,T,r−b,−b,σ)
```
**Bjerksund-Stensland (2002)** is more accurate. It splits time at t₁ = ½(√5 − 1)T, uses two triggers, and needs the bivariate normal
M(a, b; ρ) (Drezner-Wesolowsky 1990 or Genz 2004). Published transcriptions of its ψ terms contain known sign typos,
so implement it only from Haug, E. (2007) *The Complete Guide to Option Pricing Formulas*, 2nd ed., §3.1.4.
Unit-test it against CRR with n = 5000 (target |error| < 0.5% of price on a grid of moneyness 0.8-1.2, T from 0.02 to 2, σ from 0.1 to 0.8, q from 0 to 0.04).
Recommendation: ship CRR plus BS1993 first. Add BS2002 only if profiling demands it.

**Early-assignment heuristic for short calls** (simulated broker, §4.4): assign the short call at the close before the ex-date if
extrinsic value (= mark − intrinsic) < dividend amount. Assign short puts when extrinsic < K·(1 − e^{−r·Δt_to_expiry}).
Also assign every ITM leg at expiry if it is ≥ $0.01 ITM (OCC auto-exercise threshold).

### 3.6 Multi-leg payoff and P&L curves (the risk profile chart)
Position = legs {type ∈ call/put/stock, side ±1, qty, K, expiry Tᵢ, entry price eᵢ, σᵢ}. Multiplier m = 100 for options and 1 for stock.
```
At expiry (per leg):  call: max(S_T − K, 0) ;  put: max(K − S_T, 0) ;  stock: S_T
Expiry P&L(S_T) = Σ side·qty·m·(payoffᵢ(S_T) − eᵢ) − fees
P&L at date t (T-line): Σ side·qty·m·(Vᵢ(S, Tᵢ − t, σᵢ + Δσ) − eᵢ), with Vᵢ = BSM (or BS1993 if American); legs with Tᵢ <= t use intrinsic.
Grid: S from S0·exp(−4σ̄√T̄) to S0·exp(+4σ̄√T̄), 301 points (log-spaced), plus every strike exactly (kinks).
Breakevens: sign changes of P&L between grid points, refined by bisection to $0.01.
Max profit / max loss: evaluate at S=0, all strikes, and S→∞ slope (Σ call qty·side + stock qty). If the slope is ≠ 0, the result is unbounded in that direction.
```
Closed forms for checking: bull put credit spread (short K₂ > long K₁, credit c): max profit = c·100,
max loss = (K₂ − K₁ − c)·100, breakeven = K₂ − c. Iron condor: max loss = (max wing width − total credit)·100. There are two breakevens:
K_put,short − c and K_call,short + c.
UI: draw the expiry line (solid), the T+0 line and 1-2 intermediate dates (dashed), plus vertical markers at spot and at ±1σ and ±2σ expected moves.
Add sliders for date, Δσ and ΔS (the Thinkorswim "Analyze" tab pattern).

### 3.7 Probability of profit and expected move
Assume a lognormal terminal price. Choose drift μ = r − q (risk-neutral, the broker convention) or μ = 0.
```
P(S_T > X) = N(d2(X)),  d2(X) = [ln(S/X) + (μ − σ²/2)T]/(σ√T)
P(S_T < X) = 1 − N(d2(X))
PoP = probability mass over the S_T intervals where expiry P&L > 0 (intervals come from the breakevens).
   bull put credit spread: PoP = P(S_T > K₂ − c)
   iron condor:            PoP = P(K_ps − c < S_T < K_cs + c) = N(d2(K_ps − c)) − N(d2(K_cs + c))
P(touch X before T) ≈ 2·P(S_T beyond X)   (reflection principle, zero drift; a useful "probability of touching" column)
Expected move (1σ): EM = S·σ_ATM·√(DTE/365)
ATM straddle ≈ S·σ√T·√(2/π) ≈ 0.798·S·σ√T  =>  1σ move ≈ 1.25 × ATM straddle price
P(|move| < EM) ≈ 68.3%.
Short-option delta ≈ P(ITM) under risk-neutral measure is only an approximation: P(ITM) = N(d2) for calls, while delta = e^{−qT}N(d1).
```
Use the IV of each short strike, which includes skew, not ATM IV, when computing PoP for spreads.

### 3.8 Synthetic historical option prices (no free historical chains)
Yahoo has no historical option chains. Free sources do not exist at useful quality. The approach:
1. **ATM vol.** For SPY/SPX use σ_ATM(T) from the Cboe indices:
   `^VIX9D` (9 days), `^VIX` (30 days), `^VIX3M` (93 days) and `^VIX6M` (183 days). Interpolate total variance w = σ²T linearly in T between pillars.
   Before 2006 only `^VIX` exists: σ(T) = VIX for all T. Note that VIX is a variance-swap level, which is above ATM IV by roughly 1-3 points
   because of skew. So use σ_ATM ≈ 0.9 × VIX/100 as a default, and calibrate the multiplier against `^PUT`.
   For single stocks use σ = k × RV₂₀ (20-day realized vol), with k ≈ 1.1-1.2 (the typical IV/RV ratio). Flag these results as low confidence.
2. **Skew.** σ(K) = σ_ATM + s·x + c·x², with x = ln(K/F)/(σ_ATM√T) (standardized moneyness).
   Default s = −0.06 (puts richer) and c = 0.01. Calibrate s and c from today's live Yahoo chain, and optionally scale s with `^SKEW`.
   Apply this per leg. Without skew, put credit spreads and iron condors are mispriced in a direction that flatters short-put strategies.
3. **Price** each leg with BSM (European SPX) or CRR (SPY) at each daily close. Use r from `^IRX` and q from the trailing 12-month dividends ÷ price.
4. **Costs.** Synthetic half-spread = max($0.025, 2.5% of mid) for SPY and liquid names, and max($0.05, 5%) for single stocks. Add commission.
5. **Strikes.** Snap to the real listed grid: SPY $1 strikes (finer near the money), SPX $5, single stocks $0.50/$1/$2.50/$5 by price band.
   Expiries: monthly 3rd Fridays before 2016, plus weeklies after. A grid that is too fine overstates fit.
6. **Validation gate.** Replicate `^PUT` (ATM monthly putwrite) from 1996 with this engine. Accept when annualized tracking error < 3%
   and the CAGR difference < 1%/yr. Use the Cboe BXM history from cboe.com for a second check.

Caveats to show in every synthetic report: no real bid/ask, no skew dynamics (sticky-moneyness assumed), no earnings IV crush, no
early-exercise frictions, daily marks only (intraday stop-outs cannot be simulated), and gap risk understated on the close-to-close path.
Results are **hypothesis-generating only**. Forward paper trading on live Yahoo chains is the real test.

---

## 4. Backtesting methodology

### 4.1 Architecture: event-driven, shared with the paper broker
- **Event-driven bar loop** in Rust is the default: for each bar t, update data, compute signals, submit orders, fill at t+1, then mark to market.
  Daily data is small: 30 years × 500 symbols ≈ 3.8M bars, which takes seconds. A single code path (the `Strategy` trait, then orders, then
  `SimBroker`) serves both backtests and live paper trading. This removes backtest/live divergence, the most common silent bug.
- **Vectorized** (column math over whole arrays) is only for fast parameter sweeps and indicator precomputation. Every sweep winner must be re-run
  in the event engine before it is reported.
- Determinism: same data hash + strategy spec + seed gives a byte-identical result. Store `{data_hash, spec_json, engine_version, git_sha}` with every run.

### 4.2 Look-ahead bias checklist (enforce in code)
- A signal computed from bar t's close can only fill at bar t+1's open (default). A `fill_at_close` mode must be opt-in and labeled.
- Indicator windows include bar t only after bar t has closed. Monthly rules use the last *completed* trading day of the month.
- Never use `adjclose` for fills or P&L of past trades as an "as-of" price (§4.5). Never use the live partial bar.
- Universes and fundamentals must be point-in-time. Yahoo cannot provide that, so it must be flagged.
- LLM agents: treat the model's training cutoff as look-ahead. Mask tickers and dates in agent prompts for historical evaluation, and
  trust only post-cutoff forward runs (Glasserman & Lin 2023).
- Test: a "future peek detector" that randomly shuffles all data after t and asserts that the decisions up to t are unchanged.

### 4.3 Survivorship and selection bias
- Yahoo returns "symbol may be delisted" for dead tickers. You cannot backtest a stock universe as of 2005 from today's S&P 500 list.
  This overstates returns by roughly 1-4%/yr in momentum and reversal studies (Elton, Gruber & Blake 1996 *RFS*, mutual funds; similar in equities).
- Mitigations, in order: (1) prefer ETFs and indices (no survivorship). (2) Fix the stock universe to names that already existed and were
  large at the backtest start, and accept some bias. (3) Use historical index membership from public change lists, such as Wikipedia's S&P 500
  changes table (rough, needs manual curation). (4) Report "survivorship-biased" on any result that uses a current stock list.

### 4.4 Execution, cost and broker simulation
- Commissions (configurable; defaults match typical US retail in 2026): stocks and ETFs $0. Options $0.65 per contract per leg.
  Exercise/assignment $0. Regulatory fees (SEC Section 31 fee on sales, FINRA TAF) as a configurable bps; default 0.3 bps on sells.
- Stock slippage: fill = next open × (1 ± s), with s = 2 bps for SPY-class ETFs, 5 bps for large caps, and 15 bps for small caps.
  Optional square-root impact: Δ = Y·σ_daily·√(Q/ADV), with Y ≈ 1 (Almgren, Thum, Hauptmann & Li 2005, "Direct Estimation of
  Equity Market Impact", *Risk*). Participation cap: Q ≤ 1% of 20-day ADV, with the rest unfilled.
- Limit orders: fill if the bar's low ≤ limit (buy) or high ≥ limit (sell), at the limit, or at the open if the bar gaps through.
  Stops: trigger at the same high/low test, fill at max(stop, open) for a gap-through sell (the worse price). Intrabar order is ambiguous:
  when both stop and target are hit in one daily bar, assume the stop hit first (conservative).
- Options: fill = mid ∓ ½·spread·f, with f = 1.0 conservative. Live Yahoo quotes use the real bid/ask, and synthetic quotes use §3.8.
  Multi-leg orders fill atomically or not at all.
- Cash: interest on idle cash at `^IRX`. No margin: buying power = cash − reserved (CSP collateral K·100, spread max loss).
  The risk engine rejects any order with buying power < 0.
- Corporate actions in the simulated broker: on a split, multiply quantity by the ratio and divide cost by it. On a dividend, credit cash
  = qty × amount on the ex-date (pay-date nuance ignored). Option contracts on splits: adjust the deliverable (OCC rules); simplified to scaling qty and strike.

### 4.5 Using adjusted vs raw prices correctly
- **Signals and research returns:** use the total-return series (`adjclose`, with O/H/L scaled by `adjclose/close`). Then return math is correct across dividends.
- **Simulated fills, P&L and position accounting:** use split-adjusted `close`/`open` (Yahoo's raw-ish series) and credit dividends as cash from `events.dividends`.
  Splits are already handled because Yahoo's `close` is back-adjusted for splits. Keep the quantity in split-adjusted shares, or replay splits from `events.splits` if you
  want historical share counts.
- Consistency test: equity curve of "buy 1 share, credit dividends, reinvest none" ÷ initial ≈ cumulative `adjclose` ratio, within about 0.5% over 20 years.
  The gap comes from the reinvestment timing difference.
- Store raw JSON responses by (symbol, fetch_date). Rebuilding the adjusted series is deterministic from `close` plus events:
  for each ex-date, factor = 1 − D/C₋₁ (C₋₁ = close the day before the ex-date), and adjusted price = price × Π(future factors).

### 4.6 Validation protocol
- Split: in-sample (IS) for development, out-of-sample (OOS) held out and touched once. Default: IS = data start to 2015, and OOS = 2016 to now.
- **Walk-forward:** rolling train window 5 years, test 1 year, step 1 year. Re-optimize on each train window and concatenate the test segments.
  Report the concatenated OOS curve only. Anchored variant: the train window grows from the start.
- For overlapping labels (holding periods longer than one bar), purge training samples whose label windows overlap the test window, and embargo
  about 1% of bars after the test window. See López de Prado (2018) *Advances in Financial Machine Learning*, Wiley, ch. 7 (and combinatorial purged CV, ch. 12).
- Regime coverage: report 2000-02, 2008-09, 2020 Q1, 2022 and the quiet years separately. VISION requires "multiple regimes".
- Parameter robustness: plot the metric over a neighborhood (±20% on each parameter). Reject strategies whose performance is a narrow spike.

### 4.7 Metrics (daily returns rₜ; N = number of daily returns; A = 252)
```
CAGR            = (E_end / E_start)^(A/N) − 1          (or 365.25 / calendar days)
Vol (ann.)      = stdev(r, ddof=1) · √A
Sharpe          = mean(r − r_f) / stdev(r − r_f) · √A     (r_f daily from ^IRX; Sharpe 1994 JPM "The Sharpe Ratio")
Sortino         = mean(r − MAR) / DD · √A,   DD = √( (1/N) Σ min(0, rₜ − MAR)² )   (Sortino & Price 1994; MAR = r_f or 0;
                  divide by N, all periods, not only the negative ones)
Max drawdown    = max_t (1 − E_t / max_{s≤t} E_s);  also report its duration (peak→recovery, in days)
Calmar          = CAGR / MaxDD  (Young 1991; conventionally over the trailing 36 months; report the full period and say which)
Win rate        = #trades with P&L > 0 / #closed trades
Profit factor   = Σ winning trade P&L / |Σ losing trade P&L|
Expectancy      = mean trade P&L (also as R-multiple: P&L / initial risk)
Exposure        = (1/N) Σ 1[gross position ≠ 0]    and   avg gross exposure = mean(Σ|pos value| / equity)
Turnover (ann.) = (A/N) · Σ_t Σ_i |Δw_{i,t}| / 2
Ulcer index     = √( mean( (100 · DD_t)² ) ),  DD_t = 1 − E_t/peak_t
Beta, alpha     = OLS of (r − r_f) on (r_SPY − r_f);  correlation to SPY
Information ratio vs SPY = mean(r − r_SPY)/stdev(r − r_SPY) · √A
```
Trade definition: a round trip from flat to flat per symbol. Options positions are counted per multi-leg position, not per leg.

### 4.8 Overfitting controls (the agents will test hundreds of variants, so these are mandatory)
- Record **N = number of variants tried** per research thread in the blackboard. Every backtest counts, including failed ones.
- **Probabilistic Sharpe Ratio** (Bailey & López de Prado 2012, *Journal of Risk* 15(2)). Use per-period (non-annualized) SR̂, skewness γ₃,
  and kurtosis γ₄ (non-excess):
  ```
  PSR(SR*) = N( (SR̂ − SR*) √(T − 1) / √(1 − γ₃ SR̂ + ((γ₄ − 1)/4) SR̂²) )
  ```
- **Deflated Sharpe Ratio** (Bailey & López de Prado 2014, "The Deflated Sharpe Ratio", *JPM* 40(5)). DSR = PSR(SR₀) with
  ```
  SR₀ = √(V[{SR̂_n}]) · [ (1 − γ) Φ⁻¹(1 − 1/N) + γ Φ⁻¹(1 − 1/(N e)) ],   γ = 0.5772156649 (Euler-Mascheroni)
  ```
  V[{SR̂_n}] is the variance of the Sharpe ratios across the N trials. Gate: **DSR ≥ 0.95 to promote a strategy to paper trading.**
- **Minimum backtest length** (Bailey, Borwein, López de Prado & Zhu 2014, "Pseudo-Mathematics and Financial Charlatanism", *Notices
  of the AMS* 61(5)): MinBTL (years) ≈ [ (1−γ)Φ⁻¹(1−1/N) + γΦ⁻¹(1−1/(Ne)) ]² / SR_annual². The paper's headline example:
  with only 5 years of data, trying more than about 45 independent configurations will likely produce an in-sample annual Sharpe of 1 even with no true skill.
- **Probability of Backtest Overfitting** (Bailey, Borwein, López de Prado & Zhu 2017, *J. Computational Finance* 20(4)) via CSCV:
  split the time series into S = 16 blocks. For every half/half combination (C(16,8) = 12,870), pick the best IS variant, find its OOS rank ω,
  and compute λ = ln(ω/(1−ω)). PBO = fraction with λ ≤ 0. Gate: PBO < 0.2.
- Multiple-testing hurdle: Harvey, Liu & Zhu (2016) "...and the Cross-Section of Expected Returns", *RFS* 29(1) argue for t-stat > 3.0
  for new factors. t ≈ SR_annual · √years.
- Publication decay: McLean & Pontiff (2016) "Does Academic Research Destroy Stock Return Predictability?", *JF* 71(1) found returns fall about 58% after
  publication. Haircut catalog strategies accordingly.

---

## 5. Rust crates and UI libraries (versions from crates.io and npm, 2026-12-08)

Principle: few dependencies, and match anthro-bit's choices where it already has them. anthro-bit currently pins `rusqlite 0.32`,
`ts-rs 10`, `thiserror 2`, `serde 1`, `tauri 2`, `solid-js ^1.9.20`, `vite ^8.4.1` and `typescript ^7.0.2`. Bumping both repos together is cheaper than diverging.

| Need | Crate | Latest | Notes |
|---|---|---|---|
| HTTP | `reqwest` | 0.13.5 | async on tokio (Tauri already runs tokio). Enable the `cookies` feature (jar for A3 and crumb), `json` and `gzip`. Check the 0.13 TLS feature names. Use rustls and avoid OpenSSL on Windows. |
| HTTP (alt) | `ureq` | 3.6.0 | blocking and smaller. Fine if fetches run on a dedicated thread. Pick one, not both. |
| Async | `tokio` | 1.54.1 | via Tauri. Use `tokio::time` for throttling. A hand-rolled token bucket (about 30 lines) beats adding `governor` 0.10.4. |
| JSON | `serde` / `serde_json` | 1.0.229 / 1.0.157 | Use `#[serde(default)]` and `Option<f64>` everywhere for Yahoo nulls. |
| SQLite | `rusqlite` (`bundled`) | 0.43.0 | sync and simple, as in anthro-bit. Run it on a blocking thread. Skip `sqlx` 0.9.1 (compile-time and macro weight). |
| Errors | `thiserror` / `anyhow` | 2.0.21 / 1.0.105 | thiserror in library crates, anyhow only in the Tauri glue. |
| TS bindings | `ts-rs` | 12.0.1 | anthro-bit uses 10. Same `#[ts(export)]` rule. |
| Dates and time zones | `jiff` | 1.1.0 | stable 1.x. Time-zone aware (America/New_York) with a bundled tzdb on Windows. Preferred over `chrono` 0.4.45 plus `chrono-tz` 0.10.4. |
| Stats | `statrs` | 0.19.1 | Normal CDF, inverse CDF and PDF. Write the bivariate normal (Genz) yourself, about 60 lines. |
| Decimal money | `rust_decimal` | 1.43.0 | optional. Use it for the cash ledger (cents exact). Use f64 for prices and analytics. |
| Parallel sweeps | `rayon` | 1.12.0 | optional. For parameter grids and CSCV. |
| Linear algebra | none | — | Risk-parity ERC and OLS beta need only `Vec<f64>`. Avoid `nalgebra` 0.35.0, `ndarray` 0.17.2 and `polars` 0.55.2 unless proven necessary. |
| Market calendar | **hand-rolled** | — | `trading_calendar` 0.2.3 and `bdays` 0.1.4 are low-adoption. Write an NYSE holiday and early-close rule table (about 150 lines: New Year, MLK, Presidents, Good Friday via the Easter computus, Memorial, Juneteenth (from 2022), Independence, Labor, Thanksgiving, Christmas; observed-day shifts; 13:00 early closes; special closures such as 2001-09-11..14, 2012-10-29..30, 2018-12-05, 2025-01-09). Cross-check against the dates of Yahoo SPY daily bars in a test. |
| Yahoo client | own module | — | `yahoo_finance_api` 5.0.0 exists, but the chart, crumb and options logic is about 400 lines and must match §2.5 exactly. Own it. |
| Indicators | own module | — | `ta` 0.5.0 (2021) and `yata` 0.7.0 (2024) are stale. SMA, EMA, Wilder, RSI, ATR, Bollinger, MACD and Donchian are about 300 lines with golden tests. |

Suggested crates layout (mirrors anthro-bit's "logic in crates, thin Tauri glue"):
`bm-core` (types, ledger, risk engine), `bm-data` (Yahoo client, cache, calendar), `bm-quant` (indicators, BSM, IV, CRR, metrics, DSR),
`bm-backtest` (event loop, SimBroker, strategy specs), `bm-agents` (claude CLI adapter, blackboard), and `apps/desktop`.

UI (SolidJS):

| Need | Library | Latest | Notes |
|---|---|---|---|
| Candles, volume, indicator panes, trade markers | `lightweight-charts` (TradingView) | 5.3.0 | Apache-2.0, about 45 KB gzip, canvas. v5 has multi-pane support (price, volume and RSI panes). The license requires a TradingView attribution link (the `attributionLogo` option is on by default). Keep it. Wrap it in a thin Solid component using `onMount`/`onCleanup`. The grid and colors can be styled flat to match anthro-bit (square, 1px hairlines). |
| Risk profile (P&L vs price), equity curve, drawdown | `uplot` | 1.6.32 | about 50 KB, the fastest canvas line plotter. Use multiple series for the T+0, T+n and expiry lines, plus a vertical-line plugin for spot and ±σ. |
| Option chain grid (TOS-style: calls | strike | puts) | plain `<table>` + `@tanstack/solid-virtual` | 3.13.59 | Virtualize the rows (about 150 strikes × 32 expiries). Use a CSS grid with sticky strike column and headers. `@tanstack/solid-table` 9.3.1 is not needed for a fixed layout. |
| Alternative candles | `klinecharts` | 10.1.1 | Built-in indicators. Heavier, with less flexible styling. Use only if lightweight-charts falls short. |
| Avoid | `echarts` 6.1.0 | — | Too heavy (about 1 MB) for the payoff. |

Note: `solid-js` 2.0.5 is now on npm. anthro-bit is on 1.9.x. Stay on 1.9 until both repos migrate. The wrappers above are framework-agnostic canvas libraries, so the risk is small.

---

## 6. Multi-agent design notes (5 Haiku agents, 50K context each)

### 6.1 Relevant published work
- TradingAgents: Xiao, Sun, Luo & Wang (2024), arXiv 2412.20138 (v7, June 2025). It models a trading firm with analysts, bull and bear
  researchers who debate, a trader, and a risk team. Takeaway: structured debate between opposed roles, and a risk role separate from signal generation.
- FinCon: Yu et al. (2024), NeurIPS 2024, arXiv 2407.06567. A manager-analyst hierarchy with "conceptual verbal reinforcement": the system turns
  episode outcomes into short textual beliefs that are fed back. Takeaway: persist *lessons* as compact text, not transcripts.
- FinMem: Yu et al. (2023), arXiv 2311.13743. A layered memory with recency, importance and relevance scoring. Takeaway: rank blackboard items by these three scores when packing context.
- Alpha-GPT: Wang et al. (2023), arXiv 2308.00016. Human-AI loop for alpha mining. LLMs propose formulaic factors, and a deterministic engine evaluates them.
  This is the closest analog to Beefmaster: **agents propose specs, code evaluates them.**
- R&D-Agent(Q): Microsoft Research (2025), arXiv 2505.15155 (verify the ID before citing). Splits research and development agents for factor and model co-optimization in quant.
- Multi-agent debate: Du, Li, Torralba, Tenenbaum & Mordatch (2023), arXiv 2305.14325. Debate improves factuality, with gains that level off after about 2-3 rounds.
- Blackboard architecture: Hayes-Roth, B. (1985) "A Blackboard Architecture for Control", *Artificial Intelligence* 26(3). Independent
  specialists read and write a shared structured store, and a controller schedules who acts.
- Look-ahead contamination: Glasserman & Lin (2023), arXiv 2309.17322 (see §4.2). Reported LLM-trading backtests inside training windows are suspect.

### 6.2 Roles (one Haiku process each, fresh context per task)
| # | Role | Reads | Writes | Never |
|---|---|---|---|---|
| 1 | **Scout** (regime and idea) | market digest (index returns, VIX level and term structure, breadth), catalog IDs | `proposal` (strategy ID + params + rationale + regime claim) | sizes, orders |
| 2 | **Quant** (spec builder) | proposal, catalog param ranges, past results for that strategy ID | `backtest_request` (strict JSON spec, from the allowed DSL only) | code; params outside ranges |
| 3 | **Skeptic** (red team) | backtest result summary, N trials, DSR, PBO, regime splits | `critique` (pass/fail per gate, attack list: look-ahead, overfit, costs, survivorship) | approve its own ideas |
| 4 | **Allocator** (combiner) | accepted strategies' OOS return stats and correlation matrix (computed by code) | `allocation` (weights within the ranges the risk engine publishes; may only shrink or omit) | exceed caps |
| 5 | **Verifier / journalist** | final package + snapshot hash | `verdict` (are the cited numbers present in the blackboard? is the logic consistent?) + `lesson` (≤ 2 sentences) | see prior agents' reasoning text (fresh-context check) |

Then the **risk engine** (deterministic Rust) sizes or rejects, and the paper broker executes. Agents never emit orders directly.
The pipeline is Scout, then Quant, then backtest (code), then Skeptic. If the Skeptic fails a proposal, it returns to the Quant at most 2 times, then is dropped. Next come the Allocator, then the Verifier, then the risk engine.

### 6.3 Structured JSON (all agent output validated with a JSON Schema; invalid output means one retry, then discard)
```json
{
  "kind": "proposal",
  "id": "prop_2026-12-08_003",
  "strategy": "S16",
  "params": {"rsi_len": 2, "entry_below": 10, "exit_sma": 5, "trend_sma": 200, "universe": ["SPY","QQQ","IWM"]},
  "regime_claim": {"text": "VIX 14, contango, above 200d", "evidence": ["bb:digest_2026-12-08#vix", "bb:digest_2026-12-08#spy_sma200"]},
  "expected": {"sharpe_range": [0.4, 0.9], "max_dd_max": 0.25},
  "confidence": 0.55,
  "parent": null
}
```
```json
{ "kind": "critique", "target": "bt_8812", "gates": {"dsr_ge_0_95": false, "pbo_lt_0_2": true, "oos_sharpe_gt_0": true,
  "beats_spy_risk_adj": false}, "attacks": ["fill_at_close used", "N=37 trials for S16 thread"], "verdict": "reject" }
```
Code computes all numbers (metrics, DSR, PBO, correlations). Agents only **cite** them by blackboard reference `bb:<table>/<id>#<field>`.
The Verifier checks each reference against the database. An unresolvable reference is an automatic fail. This is the VISION "hallucinated numbers" check.

### 6.4 Shared blackboard (SQLite tables in the app DB)
`digest(date, json)`, `proposal`, `backtest_request`, `backtest_result(metrics_json, curve_ref, data_hash, n_trials_thread)`,
`critique`, `allocation`, `verdict`, `lesson(text, strategy, score)`, `handoff(agent, run, json)`.
Each agent prompt packs, in order: role card (≤ 2K tokens), schema (≤ 1K), task item (≤ 2K), top-k related rows
ranked by relevance × recency × importance (FinMem-style, ≤ 15K), and lessons for that strategy ID (≤ 2K).
Never send equity curves or raw bars to agents. Send summary statistics only. Typical prompt: under 25K tokens, leaving half the cap for reasoning and output.

### 6.5 Context cap and hand-off (50K per agent)
- Track tokens from the `usage` fields in the stream-json `assistant` and `result` events (input + cache_read + cache_creation + output).
- At **80% (40K)**, inject: "Emit a `handoff` JSON now". Schema: `{goal, done[], decided[{what, bb_ref}], open[], next_step, refs[]}`, at most 1.5K tokens.
  Kill the process. Start a fresh process with role card + handoff + refs re-fetched from the blackboard.
- Hard stop at 50K: if no hand-off was produced, the controller synthesizes one from the last valid JSON rows (deterministic).
- One task per process is the default. Long-lived agents are the exception. Fresh context is cheaper than compaction and also removes anchoring.

### 6.6 CLI driving notes (match anthro-bit adapters)
- Non-interactive streaming: `claude -p --model haiku --output-format stream-json --verbose` (add `--input-format stream-json`
  for multi-turn on stdin). Parse each line as JSON. Unknown shapes map to `Other`, per the anthro-bit adapter rule.
- **Never pass `--bare`, and never proxy login** (anthro-bit CLAUDE.md). The user's own `claude` login is used.
- Agents need no file or shell tools. Restrict them with `--allowedTools`/`--disallowedTools`, or an empty MCP config, and confirm flag names
  against `claude --help` on the installed version. Run them in an empty scratch working directory so they cannot read the repo.
- `--model haiku` resolves to the current Haiku. Record the resolved model string from the stream's `system`/`init` event in the journal, per VISION.
- Concurrency: at most 2-3 agent processes at a time. Each backtest is CPU-bound in Rust, so serialize it through a job queue.

### 6.7 Guardrails specific to LLM research
- Agents choose only from catalog IDs and the parameter ranges in §1. A new strategy type requires a human to add it to the DSL.
- The Skeptic and Verifier must use a different prompt framing from the Scout (red-team vs proposer). Optionally use a different temperature or model.
- Conviction can only scale size *down* (multiplier in [0, 1]). The risk engine ignores any number above its cap.
- Promotion to paper trading requires all of: OOS Sharpe > 0, DSR ≥ 0.95, PBO < 0.2, max drawdown ≤ SPY's over the same window,
  survivorship flag clear (or ETF-only), and Verifier pass. Promotion out of paper trading follows VISION's success criteria.
- Evaluate the agents themselves against baselines S01/S02 and a "no-agent" control (the same catalog strategies picked by fixed rules).
  If the agents do not beat the control in forward paper trading, they are adding cost, not judgment.

---

## Appendix A. Minimal Yahoo verification script (bash, reproducible)
```bash
UA="Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36"
curl -s -A "$UA" "https://query1.finance.yahoo.com/v8/finance/chart/SPY?range=5d&interval=1d" | head -c 200
curl -s -c cj.txt -b cj.txt -A "$UA" -o /dev/null https://fc.yahoo.com/          # 404 is expected; sets A3
CRUMB=$(curl -s -c cj.txt -b cj.txt -A "$UA" https://query1.finance.yahoo.com/v1/test/getcrumb)
C=$(python -c "import urllib.parse,sys;print(urllib.parse.quote(sys.argv[1]))" "$CRUMB")
curl -s -b cj.txt -A "$UA" "https://query2.finance.yahoo.com/v7/finance/options/SPY?crumb=$C" | head -c 200
curl -s -b cj.txt -A "$UA" "https://query2.finance.yahoo.com/v7/finance/quote?symbols=SPY,%5EVIX&crumb=$C" | head -c 200
```
The crumb can contain `/` and other characters. Always URL-encode it.

## Appendix B. Golden test values (for `bm-quant` unit tests)
- BSM (Hull): S=42, K=40, r=0.10, q=0, σ=0.20, T=0.5 gives d1=0.7693, d2=0.6278, C=4.7594, P=0.8086.
- BSM with dividends (Haug): S=100, K=95, r=0.10, q=0.05, σ=0.20, T=0.5 gives put = 2.4648.
- European BSM: S=105, K=100, T=0.5, r=0.10, q=0, σ=0.36 gives call = 15.8217.
- Bjerksund-Stensland 1993 American call (Haug's example): S=42, K=40, T=0.75, r=0.04, b=−0.04 (q=0.08), σ=0.35 gives 5.2704.
  CRR with n=2000 gives 5.3096. The approximation runs about 0.7% low here. More checks, BS1993 vs CRR n=2000: (100,100,0.5,r=.05,q=.03,σ=.25) call
  7.4049 vs 7.4041, put 6.4889 vs 6.5276. Put (S=90, K=100, T=1, r=.05, q=0, σ=.3): 14.5766 vs 14.7065. The formula in §3.5 reproduced
  these values in a Python check on 2026-12-08. BS1993 underprices deep-ITM American puts by about 1%. Use CRR for P&L marks.
- IV round-trip: for σ ∈ {0.05, 0.2, 0.8, 2.0}, moneyness ∈ {0.7, 1, 1.3} and T ∈ {1/365, 0.1, 2}, price then solve. Expect |Δσ| < 1e-6 wherever vega > 1e-6.
- RSI(14) on Wilder's (1978) published example series; SMA, EMA and Bollinger against a small hand-computed fixture.
- Metrics: equity [100, 110, 99, 120]: MaxDD = 0.10 (110 to 99). Profit factor with trades [+10, −5, +5] = 15/5 = 3.0.
