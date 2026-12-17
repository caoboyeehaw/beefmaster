# Making beefmaster's option backtests realistic

> Web and code survey from 16 December 2026, written ahead of pull requests 17 to 21. It is not a lab round: no strategy was run for it. Facts from vendor pages and papers are as those sources stated them, and prices and limits may have changed since.

Research date: 16 December 2026. Research only; nothing was signed up for, no keys were used and the repo was not edited.

## 0. What the engine does today (crates/bm-backtest)

- `optmodel.rs`: European Black-Scholes (`bm_options::price`, `Style::European`).
  - ATM vol: `0.9 x ^VIX` for SPY when ^VIX is supplied; for every other symbol, `1.1 x 20-day realised vol`.
  - Skew: a fixed quadratic in standardised moneyness `x = ln(K/F)/(atm*sqrt(T))`, with slope -0.06 and curve 0.01, clamped at |x| <= 3. Below 20% ATM vol it is scaled down by atm/0.2.
  - Dividend yield: a constant `DIV_YIELD = 0.015` for every symbol. Rate: ^IRX, or a 2% default.
  - Strikes: $0.50 grid below $25 and $1 above.
- `engine.rs::half_spread`: `max(option_half_spread_pct x mid, $0.025)`, with a default of 2.5% of mid. Every fill pays the full half-spread. Commission is $0.65 per contract.
- Report note: "Early exercise, real bid/ask, skew dynamics and event IV are not modelled."
- `bm-data` already fetches ^VIX, ^VIX9D, ^VIX3M, ^VIX6M, ^VVIX and ^SKEW from Cboe's free CSVs. The option model uses only ^VIX, and only for SPY.

---

## 1. Historical option chain and quote sources

"Confirmed" means I read it on the vendor's own page in this session. Prices are list prices and can change.

### Free

| Source | Coverage | Fields | Access / format | Limits and caveats |
|---|---|---|---|---|
| **DoltHub `post-no-preference/options`** https://www.dolthub.com/repositories/post-no-preference/options | About 2,321 US option symbols, 2019 to now. A third-party write-up says it was updated to 7 Aug 2026. EOD. | `option_chain` table: `date, act_symbol, expiration, strike, call_put, bid, ask, vol, delta, gamma, vega` (and probably more). `volatility_history` table: per-symbol IV/HV history. | No account or key. SQL over HTTP (`https://www.dolthub.com/api/v1alpha1/post-no-preference/options/master?q=...`), or `dolt clone` (tens of GB). The branch is `master`. | Licence not stated. **I could not confirm** the schema, the strike/expiry depth, or the latest date myself: the repo page and the API did not render for my fetch tool. Source for the details: https://davidariasfinance.com/scripts/free-options-data/ . The 2020 DoltHub announcement (data from Feb 2019, "greeks and volatility history") is at https://www.dolthub.com/blog/2020-09-30-september-dataset-spotlight . **Best free fit for beefmaster**: it covers many single stocks, has real bid/ask, and needs no key. |
| **OptionsDX** https://www.optionsdx.com/ (shop: https://www.optionsdx.com/shop/) | SPY, SPX, VIX, QQQ, TSLA, AAPL, NVDA, UVXY, SLV, and BTC on Deribit. Third-party report: 2010-2023, EOD to 1-minute. | Full chains, bid, ask, last, IV, greeks, underlying price. | Free account. Each product is priced "$0.00-$50.00" by variant, so some year/frequency combinations are free. Monthly CSVs (`.txt`, bracketed headers). | The shop page is confirmed. I could not confirm which variants are free or the year range. Licence not stated. |
| **Kaggle `dudesurfin/spy-options-eod-volatility-surface-2010-2023`** https://www.kaggle.com/datasets/dudesurfin/spy-options-eod-volatility-surface-2010-2023 | SPY EOD, 2010-2023. | Wide rows (call and put per strike), `C_IV`, `P_IV`, greeks, `UNDERLYING_LAST`, `DTE`. | Free Kaggle account and token. Parquet, one file per year, about 600 MB. | The column names match the OptionsDX layout, so this is probably redistributed OptionsDX data. Licence and provenance are not stated: use it for calibration only. |
| **historicaloptiondata.com free sample** https://historicaloptiondata.com/free-data/ | One symbol per month, Jan 2003 to now. The symbol rotates. | EOD prices, IV, greeks, in the paid format. Bid/ask is in the paid files (see ALLSPY below). | Name and email form. | Only good for format tests and spot checks. |
| **ThetaData Free tier** https://thetadata.net/docs/Articles/Getting-Started/Subscriptions.html | US options EOD from 2023-06-01; the docs also say "one year". | EOD only. | Free account, a local terminal app, 20-30 requests per minute. | Confirmed on the docs page. Too short for regime-spanning backtests. |
| **Massive (formerly Polygon) Options Basic** https://massive.com/options | 2 years. | EOD and minute **aggregates** (trade OHLCV), with **no quotes and no greeks/IV**. | Free key, 5 calls per minute, individual use. | Confirmed. Trade bars are not bid/ask, so they cannot price spreads. |
| **Alpaca historical option data** https://docs.alpaca.markets/docs/historical-option-data | Since Feb 2024. | Bars, trades, quotes, greeks, chain snapshots. The free "indicative" feed has non-OPRA quotes; real OPRA needs a subscription. | Alpaca key. beefmaster already has `bm-alpaca`. | Confirmed. Whether expired contracts are retrievable is unclear in the forum (https://forum.alpaca.markets/t/does-historical-options-data-starts-from-2024-or-my-script-is-wrong/13976). Indicative quotes are not real spreads. |
| **Hugging Face `gauss314/options-IV-SP500`** https://huggingface.co/datasets/gauss314/options-IV-SP500 | About 3.16M rows of per-symbol daily IV buckets (DITM to DOTM), HV 20-200 and VIX. | No chains: aggregated IV by moneyness bucket. | Apache-2.0, CSV. | The date range is not stated on the page. Useful for calibrating smile shape by symbol. |
| **Cboe index history** https://www.cboe.com/tradable-products/vix/vix-historical-data/ | VIX from 1990, VIX9D, VVIX, plus VXAPL, VXAZN, OVX, GVZ, VXEEM. | Index levels. | Free CSV from cdn.cboe.com. | Already used by `bm-data`. VXAPL and VXAZN would give real single-stock 30-day IV for AAPL and AMZN. |
| **Cboe put/call and volume** https://cboe.com/us/options/market_statistics/historical_data/ | Volume and put/call ratios 2006-2019, plus archives. | Volume only. | Free CSV. | Not prices. |

### Cheap paid (individual, under about $600)

| Source | Coverage | Fields | Price (confirmed where stated) | Licence / format |
|---|---|---|---|---|
| **ORATS Near-EOD** https://orats.com/near-eod-data | About 6,000 US symbols, 2007 to now, delisted names kept. Snapshot 14 minutes before the close. | NBBO bid/ask, volume, OI, smoothed IV (SMV), full greeks, rates and dividends, theoretical values. | **$599 one-time for 2007 to now (about 500 GB)**; $99 per month for daily updates. | Individual licence. AWS S3 delivery; one row per strike with call and put side by side. A free sample file is available. **Best cheap fit**: whole market, survivorship-free, and it ships IV/dividend inputs. |
| **historicaloptiondata.com ALLSPY** https://historicaloptiondata.com/product/allspy/ | SPY, Jan 2005 to Nov 2026, EOD. | Bid, ask, IVBid, IVAsk, IV, delta/gamma/theta/vega, OI, volume. | $455 (the page also mentions about $3.85 per month for shorter ranges). | Monthly CSVs in a zip. Licence not stated. Other symbols are sold the same way. |
| **Cboe DataShop Option EOD Summary** (cert mirror) https://datashopcert.livevol.com/option-eod-summary | US equity/ETF/index options, 2012 to now. | OHLC, VWAP, OI, bid/ask at 15:45 and at the close; "calcs" add IV and greeks at 15:45. | Prices effective 5 Dec 2024: $25 per symbol per month ($35 with calcs); $250 per symbol per year ($350 with calcs); whole market $300-420 per month. | Daily CSV. SPX/OEX bid/ask needs a separate Cboe index licence from $1k per month. Read from Cboe's certification mirror; the live page did not load. |
| **ThetaData Value / Standard / Pro** https://thetadata.net/docs/Articles/Getting-Started/Subscriptions.html | Value from 2020 (1-minute); Standard from 2016 (tick, with IV and greeks); Pro from 2012. | Quotes, OI, OHLC; trades, IV and greeks on Standard and up. | $40 / $80 / $160 per month (personal), per FlashAlpha's 10 Nov 2026 comparison (https://flashalpha.com/articles/options-data-pricing-comparison-flashalpha-thetadata-polygon-spotgamma-squeezemetrics). **ThetaData's own pages did not show prices.** | Individual plan: "Personal use only, no redistribution or business use" (https://thetadata.net/options-data). Needs a local Java terminal. |
| **Massive Starter / Developer / Advanced** https://massive.com/options | Flat-file day aggregates from 2 June 2014 (https://massive.com/docs/flat-files/options/day-aggregates). History per plan: 2, 4, or 5+ years / all. | Aggregates and trades. **Historical quotes and historical greeks/IV only on Advanced.** | $29 / $79 / $199 per month (individual, "non-pro"). | Individual use; business plans are separate. |
| **Databento OPRA** https://databento.com/docs/datasets/opra-pillar | All US equity options, 20 venues. Full tick data from 2023-03-28; before that, CBBO-1m, trades, OHLCV, statistics and definitions (about 10 extra years added in 2025). | Consolidated BBO, trades, OI, definitions. **No greeks or IV.** | Usage-based historical pricing still offered; the Standard live plan is $199 per month (https://databento.com/blog/introducing-new-opra-pricing-plans, 3 June 2025). I could not confirm a per-GB rate or a new-user credit. | Binary DBN/CSV. Strongest raw quote data, but you must compute IV yourself. |
| **IVolatility** https://ivolatility.com/historical-options-data | US from 2005, plus Europe/Asia. EOD and 1-60 minute snapshots. | NBBO, IV, greeks, IV surfaces. | Pay-per-use "Data Download" tool, free registration. **No prices are shown.** | Licence on request. |
| **Market Data (marketdata.app)** https://www.marketdata.app/data/options/ | EOD quotes from 2010; no intraday history. | Historical greeks and IV on every plan, including free. | No prices on the page; 30-day free demo. | I could not confirm plan prices. |
| **EODHD US options** https://eodhd.com/lp/us-stock-options-api | 6,600+ tickers, from Q4 2023 only. | Bid/ask, IV, greeks. | $29.99 per month (the page also shows $39.99 for 3 months, which is inconsistent). | Too short a history. |

Also seen but not priced: FirstRate Data (https://firstratedata.com/options-data), Intrinio (about $1,000+ per month per the dev.to comparison), and academic sets (OptionMetrics IvyDB via WRDS, https://wrds-www.wharton.upenn.edu/pages/about/data-vendors/optionmetrics; Cboe via WRDS) that need an institution.

### Recommendation

- **Free:** DoltHub `post-no-preference/options`. It has many single names from 2019, real bid/ask and greeks, and no key. Use it to (a) price trades directly where a chain exists and (b) calibrate the model's spread and smile tables per symbol for the years it doesn't cover. Verify its strike/expiry depth before trusting OTM legs. Use OptionsDX free SPY/QQQ/TSLA/NVDA years as a second check.
- **Cheap paid:** ORATS Near-EOD history, $599 one-time. It covers 2007 to now and the whole market, is survivorship-free, and has NBBO, smoothed IV, dividends and rates. That is exactly the set of inputs the model is missing. If per-symbol is enough, Cboe DataShop at $250-350 per symbol per year, or ALLSPY at $455, are alternatives.

---

## 2. Making modelled prices more honest when no chain is available

### 2.1 Term structure from the VIX family (index ETFs)

- Cboe publishes 9-day (VIX9D), 30-day (VIX), 93-day (VIX3M) and 182-day (VIX6M) constant-maturity variance-swap vols, all free and already fetched.
- Interpolate in **total variance**, linear in T between the bracketing tenors:

  `w(T) = VIX_T^2 x T`, so `sigma_VS(T) = sqrt(w(T)/T)`

  Flat-extrapolate the vol outside 9-182 days.

  This captures backwardation in crashes (VIX9D > VIX > VIX3M) and contango in calm markets. Today a 7-DTE SPY option and a 120-DTE one get the same 0.9 x VIX.

### 2.2 Converting VIX (a variance swap rate) to ATM vol

- Do this consistently with the smile, instead of a fixed 0.9.
- **Identity:** the variance-swap fair variance equals the implied variance averaged over a standard normal in normalised moneyness z (about -d2):

  `sigma_VS^2 = integral of sigma(z)^2 phi(z) dz`

  Sources: Fukasawa, "Normalization for implied volatility", eq. (1), https://arxiv.org/pdf/1008.5055 ; it attributes the result to Gatheral's *The Volatility Surface* eq. 11.5 and to Carr-Lee.
- **Applied to beefmaster's smile** `sigma(z) = s0 + a z + c z^2` with z ~ N(0,1):

  `sigma_VS^2 = s0^2 + a^2 + 3c^2 + 2 s0 c`

  This is my derivation from the identity, using E[z^2] = 1 and E[z^4] = 3. Solve this quadratic in `s0` for each day, with `sigma_VS` set to the interpolated VIX_T.
- **Sanity check:** with the current a = -0.06, c = 0.01 and s0 = 0.20, sigma_VS = 0.219, so ATM/VIX = 0.913. The hard-coded 0.9 is about right in normal markets. It drifts when the skew changes, and it ignores tenor.
- Avellaneda's note "ATM vol is not the market's expected vol; the variance-swap vol is" is at https://math.nyu.edu/inmemoriam/avellaneda/VarianceSwapVol.pdf .

### 2.3 Skew level from SKEW

- **Current definition:** `SKEW = 100 - 10 x S`, where S is the price of the 30-day standardised cubed log return (risk-neutral skewness). Source: Cboe consultation, https://cdn.cboe.com/resources/release_notes/2025/Consultation-Regarding-Proposed-Changes-to-the-Cboe-SKEW-Index.pdf . So `S = (100 - SKEW)/10`; typically S is about -1.5 to -3.5.
- **Rule of thumb:** scale the smile slope with S, e.g. `a_t = a_0 x S_t / S_median`, clamped. This makes skew dynamic, which the note says is missing.
- **Caution:** Cboe has proposed replacing SKEW's method with a 25-delta put/call strike measure, and restating history only from 22 Jan 2013 (Part 2 consultation dated 5 Oct 2026, https://cdn.cboe.com/resources/release_notes/2026/Consultation-Regarding-Proposed-Changes-to-the-Cboe-SKEW-Index-Part-2.pdf). **I could not confirm the outcome.** Treat ^SKEW history as possibly changing; re-check before relying on it, and pin the downloaded file.

### 2.4 Single stocks: flatter skew, time-varying VRP, event vol

- **Flatter skew.** Individual stocks' risk-neutral distributions are "far less negatively skewed" than the index (Bakshi, Kapadia & Madan 2003, RFS, https://ideas.repec.org/a/oup/rfinst/v16y2003i1p101-143.html). Using the SPY smile slope for TSLA overprices OTM puts and underprices OTM calls relative to the index pattern. Rule of thumb: about 1/3 to 1/2 of the index slope, with a larger positive curvature term so OTM calls have a smile. Calibrate per symbol from DoltHub, or from the gauss314 IV-bucket set.
- **VRP varies over time and is smaller for single stocks.**
  - Carr & Wu (https://econwpa.ub.uni-muenchen.de/econ-wp/fin/papers/0409/0409015.pdf): index log variance risk premia are over -50% per month for SPX, OEX and DJX. For 35 stocks they are smaller: significant for 21 of 35 in logs, but only 3 of 35 in levels. Premia rise with the stock's "variance beta" to the market.
  - So replace the constant 1.1 x RV20 with `IV_i = RV20_i x m_t x (1 + b x (beta_var_i - 1))`, where `m_t = VIX_t / RV20_SPY` (clamped about 0.8-1.6) carries the market's current fear premium. With b small (about 0.2-0.3, after Carr-Wu's slope of 0.27), single names get only part of the index VRP.
  - Where Cboe publishes a stock vol index (VXAPL, VXAZN; https://www.cboe.com/tradable-products/vix/vix-historical-data/), use it directly.
- **Earnings event vol.** Leung & Santoli (https://arxiv.org/pdf/1412.8414) model a scheduled jump of size sigma_e:

  `IV(T) = sqrt(sigma^2 + sigma_e^2/(T - t))` before the announcement, and `sigma` after it.

  Estimate `sigma_e` from the stock's past earnings-day moves; the RMS of the log move is a reasonable proxy. The model shows how the front expiry's IV spikes and then collapses. Without it, short premium across earnings looks too cheap to sell and long calls through earnings look too cheap to buy.

### 2.5 Bid-ask spreads by moneyness, tenor and underlying

Empirical anchors:

- **Christoffersen, Goyenko, Jacobs & Karoui** (RFS 2018; working paper https://repec.econ.au.dk/repec/creates/rp/13/rp13_48.pdf), Table 2. Mean **relative quoted spread (full spread / mid)**, S&P 500 constituents, 1996-2007:

  | | OTM call (\|Δ\| .125-.375) | ATM (.375-.625) | ITM (.625-.875) |
  |---|---|---|---|
  | 20-70 DTE calls | 34.0% | 13.0% | 7.9% |
  | 71-180 DTE calls | 22.7% | 9.5% | 6.1% |
  | 20-70 DTE puts | 29.2% | 11.7% | 7.5% |
  | 71-180 DTE puts | 18.1% | 8.2% | 5.5% |

  The underlying stocks' effective spread was 0.26%.
- **Since then spreads have tightened**, more for ITM than OTM. CFA Institute (20 large firms) average relative spreads in 2020: ITM calls 1.23%, OTM calls 7.06%, ITM puts 1.28%, OTM puts 8.36%. In 2000 they were 5.6%, 9.4%, 4.8% and 10.3% (https://rpc.cfainstitute.org/blogs/enterprising-investor/2022/options-markets-how-far-have-implied-transaction-costs-fallen).
- **Tick floor:**
  - Penny Interval Program classes trade in $0.01 below $3.00 and $0.05 at $3.00 and above. SPY, QQQ and IWM trade in $0.01 at all prices; non-penny classes in $0.05 (https://www.interactivebrokers.com/support/faq/content/u-s-securities-options-trade-40363769).
  - So a full spread can't be below one tick, and for cheap OTM wings it is usually several ticks. That is why percentage spreads explode for low-priced options.
- **How much of the spread you actually pay:**
  - ORATS backtests assume slippage of **75% of the bid-ask width for one leg, falling to 53% for four legs**, priced 14 minutes before the close (https://orats.com/university/backtesting-methodology).
  - Muravyev & Pearson (RFS 2020; summary https://www.cxoadvisory.com/equity-options/timing-option-trades-to-suppress-trading-frictions/) find that traders who time executions pay effective spreads of about 1.3 cents against 8.1-cent quoted spreads. Patient execution therefore beats the quote, but a daily-bar backtest cannot claim that.
  - Nasdaq NDX: 63% of volume traded within 1% of mid, with an average of 4.49% from mid; low-delta options have higher percentage costs (https://www.nasdaq.com/articles/measuring-execution-quality-on-ndx-index-options-with-effective-spreads).

**Proposed spread model** (my calibration, combining the anchors above; check it against DoltHub/OptionsDX samples before adopting):

```
rel_full(Δ, DTE, class):
  base by |Δ|:  ≥0.625 → 2.5%   0.375–0.625 → 6%   0.125–0.375 → 15%   <0.125 → 30%
  DTE factor:   ≤7 → 1.5   8–20 → 1.25   21–70 → 1.0   71–180 → 0.7   >180 → 0.6
  class factor: SPY/QQQ/IWM/SPX → 0.25   large-cap single (ADV>$1bn) → 1.0
                mid-cap → 1.6   small/illiquid → 2.5
  regime:       x clamp(VIX/18, 0.8, 2.0)      // spreads widen in stress
full_spread = max(tick(class, mid), rel_full x mid)
fill = bid + k x full_spread (buy) / ask - k x full_spread (sell)
     = mid ± (k - 0.5) x full_spread   // k = 0.75 (1 leg), ~0.65 (2), ~0.58 (3), 0.53 (4), per ORATS
```

In the fill line, k is ORATS's "slippage % of the bid-ask width", measured from the favourable side of the quote. So a single leg pays a quarter of the width past mid, and a four-leg spread only about 3% past mid (my reading of ORATS's wording that multi-leg trades cross "a smaller share of the spread past the mid-price"; the 2- and 3-leg values are my interpolation). Here `tick(class, mid)` is $0.01 for penny classes when mid < $3 and for SPY/QQQ/IWM; $0.05 otherwise; $0.10 for non-penny classes above $3.

**Comparison with today:**

- The current default of 2.5% half-spread (5% full), paid in full, is **too cheap for single-stock OTM and short-dated options**. For example, a 0.20-delta 30-DTE TSLA call has a full spread near 15%, so at k = 0.75 you'd pay about 3.75% of mid past mid, against today's 2.5%. With the tick floor, a $0.40 wing would cost more still.
- It is probably **too expensive for SPY ATM**, where real full spreads are often one or two pennies on several dollars of premium. **I could not find a citable SPY-specific number**, so calibrate from the free SPY data.

### 2.6 Early exercise, assignment and dividends (American options)

- **Calls.** It can pay to exercise just before the ex-dividend date when the dividend exceeds the call's remaining time value (deep ITM, delta about 1) (IBKR, https://www.interactivebrokers.com/support/faq/content/considerations-exercising-call-options-prior-1169365633). Engine rule for **short calls**: on the bar before ex-div, assign if `D > extrinsic(call)`, or equivalently if the same-strike put is worth less than D (by put-call parity, extrinsic ≈ put value + K(1-e^{-rT}) - PV(D)). Assignment turns the short call into short stock, which owes the dividend. In a spread, the long leg is **not** auto-exercised, so the loss can exceed the spread's width (IBKR's SPY example).
- **Puts.** Deep-ITM American puts are exercised early when interest on the strike outweighs the remaining time value. Rule: assign a short put when its extrinsic value is < `K x (1 - e^{-r x T_rem})`, or simply below one tick, and the put is ITM.
- **Frictions make early exercise more common, not less.** Jensen & Pedersen (JFE 2016, https://ideas.repec.org/a/eee/jfinec/v121y2016i2p278-299.html) document billions of dollars of early exercise driven by short-sale, transaction and funding costs. Their model explains up to 98% of market-maker early exercises. So an engine that never assigns early is optimistic for short ITM legs.
- **Dividends.** Replace the constant 1.5% yield with per-symbol discrete dividends. TSLA and NVDA have near-zero yield; high-dividend names much more. Use known ex-dates and amounts (adjusted vs raw close gives them), and price with an escrowed-dividend spot: `S* = S - PV(divs before expiry)`. A wrong yield biases put-call parity, call prices and the ex-div assignment test.
- **American pricing.** `bm_options` has a `Style` enum. If it implements an American style (binomial or Barone-Adesi-Whaley), use it for single-stock options. The early-exercise premium matters most for ITM puts and dividend payers.

### 2.7 Pin risk

- Stocks cluster near strikes with large open interest at expiration. Avellaneda & Lipkin (Quant. Finance 2003, https://ideas.repec.org/a/taf/quantf/v3y2003i6p417-425.html) model it as delta-hedging pressure. Ni, Pearson & Poteshman (JFE 2005, https://ideas.repec.org/a/eee/jfinec/v78y2005i1p49-87.html) document it empirically; I could not read the abstract, so I give no magnitude.
- For a short leg that expires within a small band of the strike, the writer doesn't know whether they'll be assigned. After-hours moves and holders' discretionary exercise decide it.
- **Engine rule:** if `|S_close - K| / S_close < max(0.25%, 0.25 x daily sigma)` at expiry, either (a) force the position to be closed at the prior bar at modelled bid/ask, or (b) settle at the worse of assigned and not assigned, and mark the next open's gap against it. Report how many trades hit this band.

### 2.8 Cash-settled vs physical, and other details

- SPX and XSP are European and cash-settled: no early assignment and no pin share delivery. SPY and single stocks are American and physically settled. If the engine prices "SPY" options with European BSM, note that the honest instrument for that model is SPX/XSP.
- Strike grids: many stocks list $2.50 or $5 strikes beyond the near-term expiries, and weeklies have finer grids. The fixed $0.50/$1 grid is optimistic for far OTM or long-dated legs.

---

## 3. Evidence: option selling and buying on volatile single stocks vs indexes, after real costs

### Index option selling: strong gross, fragile net

- Cboe PUT (cash-secured monthly ATM SPX put writing), Jul 1986 - Oct 2008: 10.32% a year at 9.91% volatility, against 8.77% and 15.39% for the S&P 500 (Ennis Knupp study via https://en.wikipedia.org/wiki/CBOE_S%26P_500_PutWrite_Index).
- Dec 1990 - Mar 2017, per Neuberger Berman (https://www.nb.com/documents/public/en-us/uncovering_the_equity_index_putwrite_strategy.pdf): PUT 9.9% a year, 9.7% volatility, max drawdown -33%, beta 0.56; S&P 500 10.1%, 14.2%, -50%. The VIX exceeded subsequent realised vol on about 86% of days, by 4.2 vol points on average. No explicit costs were deducted.
- Santa-Clara & Saretto, "Option strategies: good deals and margin calls" (JFM 2009, https://escholarship.org/content/qt0499w44p/qt0499w44p_noSplash_a53c67820225e4ebff79454eb60c5447.pdf; summary https://www.cxoadvisory.com/equity-options/good-deals-in-broad-market-index-options/): short OTM S&P strangles have a **Sharpe of 1.83 before costs and margin calls, and 0.16 after**. That is the clearest published warning that spreads and margin consume the index VRP when OTM options are traded.
- Covered calls on the index:
  - Israelov & Nielsen, "Covered calls uncovered" (FAJ 2015, https://www.aqr.com/Insights/Research/Journal-Article/Covered-Calls-Uncovered): returns are equity beta plus short vol plus an *uncompensated* reversal-like equity-timing exposure. Hedging that exposure keeps the return with less risk.
  - Israelov & Ndong, "A Devil's Bargain" (2023; summary https://alphaarchitect.com/covered-calls/): SPX call overlays targeting 6% and 12% yield lost 0.6% and 1.1% a year gross over 1999-2023, and 3.1% and 4.7% a year over 2011-2023. QYLD (6.4% a year, Sharpe 0.49) and XYLD (6.6%, 0.50) trailed QQQ (16.5%, 0.86) and VOO (12.6%, 0.77).

### Single stocks: bigger gross edges, eaten by spreads

- **The VRP is smaller and less reliable on single names.** Index options carry most of the premium (Carr & Wu, above). Driessen, Maenhout & Vilkov (JF 2009, https://ideas.repec.org/a/bla/jfinan/v64y2009i3p1377-1406.html) explain it as priced correlation risk: index options are expensive relative to their components. The dispersion trade that exploits this "cannot be captured once realistic trading frictions are included".
- **High-volatility stocks pay more gross, but frictions kill it.**
  - Cao & Han (JFE 2013, https://ideas.repec.org/a/eee/jfinec/v108y2013i1p231-249.html): delta-hedged option returns fall monotonically with the stock's idiosyncratic volatility. Selling options on volatile names earns more, but the effect is tied to dealers' arbitrage costs; limits-to-arbitrage proxies explain about 40% of it.
  - Their covered-call cross-section (summary https://www.cxoadvisory.com/equity-options/cross-sections-of-covered-call-returns/): ATM covered calls on high-vol stocks beat low-vol ones by 2.33% a month (1996-2006), but **paying the full bid-ask spread removes the statistical significance**.
- **Buying lottery-like options (OTM calls on volatile, momentum or meme names) is expensive.** Boyer & Vorkink (JF 2014, https://ideas.repec.org/a/bla/jfinan/v69y2014i4p1485-1527.html): options with high ex-ante skewness earn much lower returns, with spreads of 10-50% *per week* between skewness portfolios. That premium is paid to intermediaries, so systematic long calls on volatile names start deeply negative before spreads.
- **Option-return momentum exists but barely survives spreads.** Heston, Jones, Khorram, Li & Mo (JF 2023, summary https://alphaarchitect.com/2022/11/option-momentum/): straddle momentum over 6-36 months has a pre-cost Sharpe at least 3x stock momentum. Average returns are near zero after paying the full spread, except when restricted to below-median-spread options, decile sorts, or combined momentum and reversal signals. This is about momentum in option returns, not long calls on stock-momentum names.
- **VRP timing.**
  - A QuantConnect replication (https://www.quantconnect.com/research/21143/harvesting-the-volatility-risk-premium-with-a-dual-vix-signal/) uses eVRP = VIX minus 10-day RV and the VIX/VIX3M slope, with VIXY as the instrument. Over 2016 to Jul 2026 its Sharpe was 0.73, against 0.58 for SPY. No net-of-cost results; it uses a VIX ETP, not options.
  - The same signals (VIX - RV, VIX9D/VIX/VIX3M slope) are free in beefmaster already. Gating short premium on positive eVRP and contango is the most defensible published timing rule, but no source I found tests it net of option spreads.
- **Execution quality is the swing factor.** Muravyev & Pearson show patient traders pay a fraction of the quoted spread, and ORATS assumes fills 53-75% of the way across the quote (3-25% of the width past mid). A daily-bar backtest should assume ORATS-style partial spread crossing, not the mid and not always the full spread.

### Implications for beefmaster

1. On SPY/QQQ, short premium (put writing, covered calls) should keep a modest edge after realistic costs. Expect lower returns than the equity with lower volatility, not outperformance. Reports should show that, plus margin.
2. On volatile single stocks (TSLA, NVDA, meme names):
   - Selling options earns more gross but pays 3-10x wider spreads and faces earnings gaps and early assignment.
   - Buying OTM calls pays a well-documented lottery premium on top of wide OTM spreads.
   - A synthetic model with a 2.5% half-spread and an index-shaped skew will flatter *both* sides on these names. Selling looks too profitable because of no event vol and cheap spreads. Long calls look too cheap because the smile is index-shaped, with no call-side wing and no lottery premium.

---

## Top changes to the engine (summary)

1. **Spread model.** Replace `max(2.5% x mid, $0.025)` with a full spread from |delta|, DTE, liquidity class and VIX regime, floored at the tick ($0.01/$0.05). Fill at mid ± (k - 0.5) x full spread, with k = 0.75 for one leg down to 0.53 for four (ORATS), and calibrate the tables on DoltHub/OptionsDX samples.
2. **Vol surface.** ATM by tenor from total-variance interpolation of VIX9D/VIX/VIX3M/VIX6M, converted from variance-swap to ATM through the smile identity (`sigma_VS^2 = s0^2 + a^2 + 3c^2 + 2 s0 c`) instead of a fixed 0.9. Skew slope driven by SKEW. For single stocks: RV x market VRP multiplier with a flatter skew, plus earnings event variance `sqrt(sigma^2 + sigma_e^2/(T - t))`.
3. **American and dividend realism.** Per-symbol discrete dividends instead of 1.5% for everyone. Early assignment of short calls before ex-div when D > extrinsic, and of deep-ITM short puts when extrinsic < interest on K. A pin-risk band at expiry that closes early or settles at the worse outcome. American pricing for single names where `bm_options` supports it.

## What I could not confirm

- DoltHub's full schema, strike/expiry depth and latest date (the page and API did not render for me); its licence.
- Which OptionsDX variants are free and their year range; the Kaggle SPY set's licence and provenance.
- ThetaData prices on ThetaData's own site (the figures above come from a competitor's 10 Nov 2026 table).
- Databento per-GB historical rates or credits; IVolatility and Market Data prices.
- Whether Cboe adopted the 2026 SKEW methodology change and history restatement.
- A citable SPY-specific quoted-spread statistic (use free SPY data to calibrate).
- Alpaca: whether expired contracts' history is retrievable.
