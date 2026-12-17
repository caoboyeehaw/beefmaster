# Data sources for beefmaster backtest research

> Web and code survey from 16 December 2026, written ahead of pull requests 17 to 21. It is not a lab round: no strategy was run for it. Facts from vendor pages and papers are as those sources stated them, and prices and limits may have changed since.

Researched 16 December 2026. Facts come from the vendors' own pages where possible, with the page URL beside each claim. Where a page did not say something, the text says "not confirmed". Prices and limits change often, so check them again before building against them.

## What beefmaster has today

`crates/bm-data/src/sources.rs` runs a chain of daily sources: Yahoo first, then Cboe (VIX-family index CSVs from `cdn.cboe.com`), FRED (`fredgraph.csv`, no key), Tiingo (only when `TIINGO_API_KEY` is set) and Stooq (`stooq.com/q/d/l`, no key). All of them are daily OHLCV only. Nothing in the chain gives index membership, delisted tickers, intraday bars, fundamentals or event dates.

## Fix this first: Stooq now needs an API key

A pandas-datareader issue opened on 13 April 2026 reports that Stooq began requiring an API key for `q/d/l` CSV downloads in March 2026. Without a key, Stooq returns an HTML page explaining how to get one instead of CSV. https://github.com/pydata/pandas-datareader/issues/1012

beefmaster's `Stooq` source builds `https://stooq.com/q/d/l/?s={t}.us&i=d&d1=..&d2=..` with no key, so it is probably failing now (likely a parse error or "no rows" on the HTML). Options:
- add an optional `STOOQ_API_KEY`, like Tiingo's key, and keep the source only when it is set, or
- drop Stooq from `DEFAULT_ORDER`.

I could not confirm the parameter name for the key or Stooq's terms for it, because I did not sign up.

## Ranking for this app

The ranking weighs value for backtest research, how easy the source is to fetch from a Rust desktop app (keyless first), and licence fit for a local, non-redistributing app.

| # | Source | Fills which gap | Key? | Cost |
|---|---|---|---|---|
| 1 | GitHub point-in-time index membership (fja05680/sp500, hanshof/sp500_constituents, jmccarrell/n100tickers, unliftedq/index-constitution) | Survivorship-aware universes | No (raw GitHub) | Free, MIT |
| 2 | SEC EDGAR APIs (submissions, companyfacts, frames, bulk zips) | Point-in-time fundamentals, earnings dates (8-K Item 2.02), ticker to CIK mapping | No key, but a User-Agent header is required | Free |
| 3 | Delisted daily prices: Tiingo (already in the chain) plus its keyless `supported_tickers.zip`; EODHD as the paid upgrade | Prices for tickers that left the index or delisted | Tiingo key (exists); EODHD key | Tiingo free/$30; EODHD $19.99/mo |
| 4 | Alpaca Market Data | Minute bars since 2016; keyless crypto bars | Free key (account needed) for stocks; none for crypto | Free / $99 mo |
| 5 | Binance public data (data.binance.vision), with the Coinbase Exchange candles API as a fallback | Crypto daily and minute history | No | Free |
| 6 | FINRA short interest and Reg SHO daily short volume | Short interest, short volume | No | Free |
| 7 | ALFRED (FRED vintages) | Point-in-time macro | FRED API key (free) | Free |
| 8 | Ken French Data Library | Daily factor returns for attribution | No | Free, but redistribution is forbidden |
| 9 | CFTC Commitments of Traders | Futures positioning | No | Free |
| 10 | Paid, survivorship-free bundles: Sharadar, Norgate, FirstRate, MarketParquet, Databento, Massive | Full research-grade data | Yes | See below |

---

## 1. Point-in-time index membership

### fja05680/sp500 (best free S&P 500 source)
- URL: https://github.com/fja05680/sp500
- Coverage: S&P 500 membership from 1996. Files:
  - `S&P 500 Historical Components & Changes (Updated).csv`: one row per change date, each listing that date's symbols.
  - `sp500_ticker_start_end.csv`: each ticker's first and last date in the index. This is the easiest file to join.
  - `sp500_changes_since_2019.csv`: the change list the author maintains by hand.
  - `sp500.csv`: current members.
- Source of the data: Andreas Clenow's *Trading Evolved* file (1996 to 2019), then Wikipedia's "Selected Changes" table plus manual research.
- How current: the GitHub topic page lists the repo as updated 7 September 2026 (https://github.com/topics/sp500). The author says they update the change file "every couple of months", so expect a lag of weeks to months after an S&P announcement.
- Accuracy notes from the README:
  - Rows hold 487 to 507 symbols (about 496 on average).
  - The early 1996 to 2000 rows may be missing names.
  - Tickers are the ones used at the time and can be reused by later companies.
  - It holds membership only, with no prices.
- Licence: MIT. Format: CSV. No key; fetchable from `raw.githubusercontent.com`. The file name has spaces and `&`, so URL-encode it. I did not confirm the default branch name.

### hanshof/sp500_constituents
- URL: https://github.com/hanshof/sp500_constituents
- Coverage: S&P 500 from 2 January 1996 to the present. `sp_500_historical_components.csv` has one row per date with that date's constituent list. `sp500_constituents.csv` holds the current members, taken from Wikipedia.
- About 833 commits. The update cadence and latest commit date are not confirmed. MIT. CSV. Raw GitHub, no key.
- It appears to be the same lineage as fja05680 (Wikipedia-based). Use it as a cross-check.

### jmccarrell/n100tickers (Nasdaq-100)
- URL: https://github.com/jmccarrell/n100tickers
- Coverage: Nasdaq-100 membership from 1 February 2007, "through at least October 11, 2026". January 2007 is answered from the 1 February change.
- Format: a Python package, `nasdaq_100_ticker_history`, with `tickers_as_of(y, m, d)` and change streams with effective dates. Symbols are the ones that traded at the time (for example PCLN, not BKNG, in 2010).
- Updates: a new version follows each Nasdaq index announcement, usually days to weeks later.
- MIT. The data files sit inside the package in the repo. Their exact file format and path were not confirmed, so check them before parsing from Rust.

### unliftedq/index-constitution
- URL: https://github.com/unliftedq/index-constitution (package page: https://pypi.org/project/index-constitution/0.5.0/)
- Coverage: S&P 500, Nasdaq-100 and Dow 30 history (plus CSI 300 and CSI 500). The US data comes from Wikipedia.
- Layout: `history/*.csv`, `latest/*.csv`, and `event/us.csv` for ticker and name changes. History start dates and columns were not confirmed.
- MIT. The package has been released often (0.1.0 in April 2026 through 2.0.0 on 12 December 2026), so it is the most actively maintained of the multi-index repos.
- Useful as one source for S&P 500, Nasdaq-100 and Dow, and for its ticker-change events file.

### riazarbi/sp500-scraper
- URL: https://github.com/riazarbi/sp500-scraper. Write-up: https://riazarbi.github.io/quant/backtesting-sp500-constituent-history
- Coverage: daily snapshots, stored as CSV and Parquet, from three sources:
  - iShares IVV holdings from 31 October 2006 (with ISINs, but tickers are not standardised, for example "VISA" for V)
  - Wikipedia revisions from 7 March 2007 (CIK from 12 May 2014)
  - tidyquant from 8 November 2022
- Licence not stated on the page, so treat it as reference only until checked.

### Russell 1000/2000/3000
- No free point-in-time Russell membership file was found. FTSE Russell's official history is licensed; Harvard and Princeton list it as a library database (https://www.library.hbs.edu/databases-cases-and-more/databases/russell-us-equity-indexes).
- Free partial options:
  - FTSE Russell publishes free addition and deletion PDFs for each reconstitution, for example https://www.lseg.com/content/dam/ftse-russell/en_us/documents/other/ru3000-additions-20261211.pdf and the deletions PDFs. Russell returned to semi-annual reconstitution (June and December) in 2026: https://www.lseg.com/en/media-centre/press-releases/ftse-russell/2026/ftse-russell-begins-june-2026-semi-annual-russell-us-indexes-reconstitution. These PDFs are change lists only, would need PDF parsing, and only recent years are easy to find.
  - iShares ETF holdings files (IWM, IWB, IWV) by date can stand in for membership. riazarbi showed that iShares holdings can be pulled by date back to 2006 for IVV. I could not confirm the exact `asOfDate` URL pattern for IWM, and iShares' terms of use were not checked.
- Paid: Norgate Platinum and Diamond tiers include historical index constituents (https://norgatedata.com/prices.php). FMP Premium and Ultimate include historical S&P 500, Nasdaq and Dow constituents, but not Russell (https://site.financialmodelingprep.com/api/pricing-md).

### Caveat for every free membership file
Membership alone does not remove survivorship bias. The app also needs prices for the removed tickers, and Yahoo does not serve most delisted symbols (fja05680's README says the same). Pair these files with a delisted-price source from section 2.

---

## 2. Delisted and survivorship-free daily history; corporate actions

### Tiingo (already in the chain)
- Tiingo publishes a keyless ticker master at `https://apimedia.tiingo.com/docs/tiingo/daily/supported_tickers.zip`, with `startDate` and `endDate` per ticker (seen in riingo's source: https://rdrr.io/cran/riingo/src/R/ticker_info.R).
- An `endDate` in the past marks a ticker that stopped trading, which helps flag delisted names and choose the right symbol for a date.
- A third-party comparison reports that Tiingo EOD covers delisted tickers (https://businessquant.com/resources/eod-stock-data-apis); I did not confirm this on Tiingo's own pages.
- Plans (https://www.tiingo.com/products/iex-api):

| Plan | Price | Requests | Bandwidth |
|---|---|---|---|
| Free | $0 | 50/hour, 1,000/day | 1 GB/month |
| Power | $30/month | 10,000/hour, 100,000/day | 40 GB/month |
| Commercial | $50/month | 20,000/hour, 150,000/day | 100 GB/month |

- The Free plan is also reported to cap you at 500 unique symbols a month.
- All plans are "Internal use only"; redistribution needs a separate business licence ($250 to $500/month).
- Tiingo EOD includes split and dividend adjustments; its corporate-actions product is listed on the same page.

### EODHD (cheapest well-documented delisted source)
- URL: https://eodhd.com/financial-apis/landing-delisted/ and https://eodhd.com/pricing
- Coverage: more than 26,000 US delisted tickers, mostly from January 2000, and more than 42,000 non-US delisted tickers (about 6 to 7 years). List them with `exchange-symbol-list/US?delisted=1`, then call the normal `eod/{TICKER}.US` endpoint.

| Plan | Price | What it includes |
|---|---|---|
| Free | $0 | 20 calls/day, 1 year of history |
| Historian | $19.99/month | 30+ years EOD |
| EOD + Intraday | $29.99/month | Adds intraday bars |
| Fundamentals | $59.99/month | Fundamentals only |
| All-in-one | $99.99/month | Everything above |

- Paid plans allow 100,000 calls/day and 1,000/minute.
- Splits and dividends come with the EOD plans. The pricing table and the text disagree on whether the free plan includes them.
- API key required. Personal-use plans; commercial use is priced separately.

### Sharadar (via Nasdaq Data Link or sharadar.com)
- Datasets: SEP (equity prices), SF1 (fundamentals), SFP (fund prices), ACTIONS (corporate actions), SP500 constituents, insiders, institutional holdings and 8-K events.
- Covers active and delisted securities with no survivorship bias, for more than 20,000 US companies (https://quantrocket.com/pricing/data/sharadar).
- SF1 is dated by filing date and offers as-reported and restated views, so it works as point-in-time fundamentals.
- Personal plans run from about $9/month ($99/year) for five years of prices to $69/month ($499/year) for the full-history bundle, per https://www.findmymoat.com/tools/sharadar-nasdaq-data-link (checked December 2026). I could not see the prices on Nasdaq Data Link without signing in.
- API key required. Personal and commercial licences are separate.
- The best value research-grade bundle for daily data plus fundamentals.

### Norgate Data
- Survivorship-free US stocks: https://norgatedata.com/
- Tiers (https://norgatedata.com/prices.php):

| Tier | History | Delisted securities | Historical index constituents |
|---|---|---|---|
| Silver | 10 years | Not listed | Not listed |
| Gold | 20 years | Not listed | Not listed |
| Platinum | From 1990 | Yes | Yes |
| Diamond | From 1950 | Yes | Yes |

- Prices were not shown on the page. Subscriptions run 6 or 12 months; the 12-month term is 10% cheaper.
- Data lives in a proprietary database on Windows or a Windows VM, with a Python package. That makes it a poor fit for a cross-platform Rust app unless the user exports the data. A 3-week trial is offered.

### MarketParquet
- URL: https://marketparquet.com/llms.txt
- Coverage:
  - more than 16,000 US stocks from January 2000, including about 8,500 delisted (tagged `-DELISTED`)
  - more than 7,600 ETFs
  - about 130 continuous ratio-adjusted futures from December 2007
  - 1-minute, 5-minute, 30-minute and 1-hour intraday bars
- Price: $79 one-time for the full archive, with an optional $15/month for updates.
- Format: Parquet, one file per trading day. Prices are split-adjusted only, with no dividend adjustment.
- New vendor with no independent reliability record found, and licence terms not read. Attractive on price; validate it before relying on it.

### Corporate actions and dividends, free
- Yahoo's chart API, which beefmaster already uses, returns split and dividend events.
- SEC EDGAR 8-Ks cover some actions, but not in a structured form.
- Nasdaq's public calendar endpoints serve dividends and splits by date (wrapped by https://www.github.com/s-kerin/finance_calendars). These are unofficial endpoints with no documented history depth or terms, so they are fragile.

---

## 3. Intraday (minute) bars

### Alpaca Market Data (best free minute history)
- URL: https://docs.alpaca.markets/docs/about-market-data-api

| | Basic | Algo Trader Plus |
|---|---|---|
| Price | Free | $99/month |
| History | Since 2016 | Since 2016 |
| Historical restriction | Latest 15 minutes not served | None |
| Historical calls | 200/minute | 10,000/minute |
| Real-time feed | IEX only | All US exchanges |

- Stock endpoints need API key headers (`APCA-API-KEY-ID` and `APCA-API-SECRET-KEY`), which means an Alpaca account (a paper account is enough, though I did not check that by signing up).
- Historical crypto bars need no authentication at all.
- I did not confirm whether free historical stock bars are consolidated (SIP) or IEX-only. The docs only say the Basic plan restricts the latest 15 minutes.
- JSON, paginated. Corporate-action endpoints were not confirmed on this page.

### Tiingo IEX intraday
- Tiingo says "Intraday data from August 2017" (https://www.tiingo.com/products/iex-api).
- The bars are IEX-venue only (a small share of volume), so they are thinner than consolidated bars.
- An older R client documents a limit of the latest 2,000 bars per request (https://search.r-project.org/CRAN/refmans/riingo/html/riingo_iex_prices.html). Whether that limit still applies is not confirmed.
- Uses the same key as EOD.

### Massive (formerly Polygon.io)
- Free Basic tier: 5 requests/minute per asset class (https://massive.com/knowledge-base/article/what-is-the-request-limit-for-massives-restful-apis).
- A 2020 post describes 2 years of free minute history (https://www.massive.com/blog/free-data-apis); the current free-tier depth was not confirmed.
- Stocks Advanced is $199/month with 20+ years of history; individual plans are "Individual use only" (https://massive.com/pricing).
- Flat files (S3) exist, but their pricing was not confirmed.

### Databento
- Usage-based historical data from $0.40/GB, plus a $125 credit for new users that expires after 6 months (https://databento.com/docs/faqs/usage-pricing-and-data-credits.md, https://databento.com/stocks).
- US equities from 2018 with `ohlcv-1m` and `ohlcv-1d` schemas.
- EQUS.MINI composite from 28 March 2023, licensed for commercial use and redistribution (https://databento.com/blog/databento-us-equities-mini-now-available).
- CME Globex (GLBX.MDP3) from 6 June 2010 (https://databento.com/blog/CME-history-extended-to-2010).
- API key and signup required; payment details may be needed at signup.
- Binary DBN, CSV or JSON. The cleanest licensing of any vendor here.

### FirstRate Data
- 1-minute bars from January 2000 for more than 8,000 active and more than 7,000 delisted tickers. Split and dividend adjusted, split-only, and unadjusted (unadjusted only for 1-minute and 1-day bars). https://firstratedata.com/stock-data
- One-time CSV bundle purchases, with an API for bundles. Prices and licence were not shown on the page.

### Alpha Vantage
- Free key, 25 requests/day (https://www.alphavantage.co/support/api-key).
- `TIME_SERIES_INTRADAY` with `month=` reaches back to 2000-01, but intraday, daily adjusted data and index data are premium-only (https://alphavantage.co/documentation).
- Too limited on the free tier for bulk backtests.

### FMP
- Free plan: 250 calls/day and 5 years of history, with no intraday bars.
- Starter is $29/month for 5-minute bars and up; Premium is $69/month for 1-minute bars, delisted companies, historical index constituents and 5 years of earnings calendar. https://site.financialmodelingprep.com/api/pricing-md

---

## 4. Fundamentals, macro, short interest, borrow, earnings dates

### SEC EDGAR APIs (free, point-in-time capable)
- Docs: https://www.sec.gov/search-filings/edgar-application-programming-interfaces
- Endpoints, all on `data.sec.gov`:
  - `submissions/CIK##########.json`
  - `api/xbrl/companyfacts/CIK##########.json`
  - `companyconcept`
  - `frames/{taxonomy}/{tag}/{unit}/{period}.json`
- Bulk files: `companyfacts.zip` and `submissions.zip`, rebuilt nightly at about 3:00 a.m. ET.
- No key, but the rules require a User-Agent naming the app and a contact address, and a rate under 10 requests a second (https://www.sec.gov/os/accessing-edgar-data).
- Point-in-time use:
  - Each XBRL fact carries the filing it came from, so a backtest can use only facts filed before the trade date. I know this from the response format but did not confirm it on the doc page.
  - The submissions JSON carries `filingDate`, `acceptanceDateTime` (a UTC timestamp) and `items` for each filing. I confirmed these fields in a live response, which showed `"items":"8.01,9.01"` for one 8-K.
- Earnings dates: 8-K filings with Item 2.02 ("Results of Operations") give an earnings-release timestamp. `acceptanceDateTime` after 20:00 UTC means after the close. Item 2.02 alone can over-count, because some such 8-Ks are not releases (https://edgartools.readthedocs.io/en/latest/eightk-filings/).
- Covers 2009 onward for XBRL facts; filings go back further. No CORS (irrelevant for a desktop app).
- US government data with no stated redistribution limits.

### ALFRED (FRED vintages)
- Same endpoints as the FRED API, with `realtime_start` and `realtime_end` to get what was known on a past date (https://fred.stlouisfed.org/docs/api/fred/fred_vs_alfred.html). Vintage dates per series: https://fred.stlouisfed.org/docs/api/fred/series_vintagedates.html
- Needs a free 32-character FRED API key. The limit is 120 requests/minute per key, according to a third-party profile not verified against FRED's own pages (https://apis.io/rate-limits/fred/fred-rate-limits/).
- The keyless `fredgraph.csv` that beefmaster uses today returns only the latest vintage.
- Terms: https://fred.stlouisfed.org/docs/api/terms_of_use.html. Some series carry third-party copyright.

### FINRA short interest (free)
- Twice-monthly CSVs: `https://cdn.finra.org/equity/otcmarket/biweekly/shrtYYYYMMDD.csv`, for example `shrt20261130.csv`, with archives back to 2014 for OTC securities only (https://finra.org/finra-data/browse-catalog/equity-short-interest/files).
- Exchange-listed short interest is in FINRA's query API (`api.finra.org/data/group/otcMarket/name/EquityShortInterest`, POST, with fields such as currentShortShareNumber and daysToCoverNumber). The examples send no credentials (https://www.finra.org/sites/default/files/Equity_Short_Interest_Data_File_Download_API.pdf).
- I could not confirm when exchange-listed history begins, or whether API access stays keyless at volume.

### FINRA Reg SHO daily short volume (free)
- `https://cdn.finra.org/equity/regsho/daily/CNMSshvolYYYYMMDD.txt`: consolidated NMS short volume per symbol per day, from 1 August 2018. Per-facility files also exist. Posted by 6 p.m. ET on the trade date (https://www.finra.org/finra-data/browse-catalog/reg-sho-daily).
- Pipe-delimited text. Layout: https://www.finra.org/sites/default/files/2021-07/DailyShortSaleVolumeFileLayout.pdf
- Caveat: it covers only short trades reported to FINRA facilities (off-exchange), not total short interest.

### Borrow fees
- No free historical source was confirmed.
- Interactive Brokers publishes a current-snapshot file of shortable shares and fee rates. It is commonly cited as FTP host `ftp3.interactivebrokers.com`, user `shortstock`, file `usa.txt`. I could not load IBKR's help page to confirm this, and the file holds no history. Building history means sampling it daily.
- IBKR's public fee page: https://investors.interactivebrokers.com/en/pricing/short-sale-cost.php
- iBorrowDesk (a third-party site built on that IBKR file) has some history, but its API and terms were not confirmed.

### Earnings dates, other options
- Alpha Vantage `EARNINGS` (historical reported dates) and `EARNINGS_CALENDAR`, with a free key at 25 calls/day. I did not confirm the parameters (https://alphavantage.co/documentation).
- FMP: up to 1 month of history free, 5 years on Premium.
- Nasdaq's unofficial calendar endpoint (by date): free but fragile.
- Of these, EDGAR 8-K Item 2.02 is the most robust free point-in-time option.

### Factors and other macro
- **Ken French Data Library**: daily Fama-French 3-factor, 5-factor (2x3) and momentum returns, as CSV or TXT zips. Returns were through October 2026 when checked. https://mba.tuck.dartmouth.edu/pages/faculty/ken.french/data_library.html
  - The terms forbid redistribution "in any form, including in software that is distributed". beefmaster may fetch the files at run time for the user's own use, but must not bundle them.
- **Nasdaq daily index and breadth file**: Nasdaq Composite and Nasdaq-100 levels plus advances, declines and volume per day, keyless CSV: https://www.nasdaqtrader.com/dynamic/dailyfiles/daily2026.txt. Useful for breadth indicators. Earlier years' files and terms were not checked.

---

## 5. Crypto and futures daily history

### Binance public data (keyless crypto)
- Base: https://data.binance.vision/. Pattern for spot monthly klines: `data/spot/monthly/klines/{SYMBOL}/{interval}/{SYMBOL}-{interval}-{YYYY-MM}.zip`. Daily and futures paths follow the same scheme per the repo docs: https://github.com/binance/binance-public-data/
- Intervals from 1 second to 1 month, for spot, USD-M futures and COIN-M futures, with 12-column CSVs. Each zip has a `.CHECKSUM` (SHA-256) file beside it.
- New daily files appear the next day; monthly files on the first Monday of the month.
- Gotcha: spot timestamps from 1 January 2025 are in microseconds, not milliseconds.
- The repo is MIT; use of the data falls under a separate `TERMS_AND_CONDITIONS.md`, which I did not read.
- Start dates per pair were not listed (BTCUSDT typically from 2017).
- Binance's trading API is geo-restricted in some regions; whether `data.binance.vision` is affected was not confirmed.

### Coinbase Exchange candles (keyless crypto, US-friendly)
- `GET https://api.exchange.coinbase.com/products/{product_id}/candles`, with no auth.
- Granularity of 60, 300, 900, 3600, 21600 or 86400 seconds, and at most 300 candles per request, so page through longer ranges. https://docs.cdp.coinbase.com/api-reference/exchange-api/rest-api/products/get-product-candles.md
- Rate limit not stated on that page.

### Alpaca crypto
- Historical crypto bars are the one Alpaca market-data endpoint with no authentication (https://docs.alpaca.markets/docs/about-market-data-api).

### CoinGecko
- The keyless public API shares about 5 calls/minute per IP and requires attribution when the data is displayed (https://docs.coingecko.com/docs/keyless-public-api.md).
- History caps on the free and demo tiers were not confirmed. Weaker than Binance or Coinbase for OHLC data.

### Futures, free
- Yahoo `=F` symbols (for example ES=F and CL=F) already flow through the chain. They are front-month series with unadjusted roll gaps and no published roll rule, so treat them as approximate.
- CFTC Commitments of Traders: yearly zips (text or Excel) from 1986 for legacy futures-only data, 1995 for futures-and-options, and 2006 or 2009 for the disaggregated and financial reports. URL pattern: `https://www.cftc.gov/files/dea/history/deacot{YYYY}.zip` (https://cftc.gov/MarketReports/CommitmentsofTraders/HistoricalCompressed/index.htm). US government data. Good for positioning signals, not prices.
- pysystemtrade ships futures price CSVs in its repo (`data/futures/multiple_prices_csv` and adjusted prices). The author warns they may be stale; licence and coverage were not confirmed (https://www.github.com/willsliou/pysystemtrade/blob/master/docs/data.md).

### Futures, paid
- Databento GLBX.MDP3: CME from June 2010, usage-based with a $125 credit. Continuous symbols such as `ES.v.0` (volume roll) return unadjusted prices, so back-adjust them yourself (https://databento.com/docs/examples/symbology/continuous).
- MarketParquet: about 130 ratio-adjusted continuous futures from December 2007, inside the $79 archive.
- CME's own continuous price series needs a CME information licence (https://www.cmegroup.com/market-data/browse-data/catalog/cme-group-continuous-price-series.html).

---

## Fetchable from raw.githubusercontent.com without a key
- fja05680/sp500: S&P 500 history CSVs and `sp500_ticker_start_end.csv` (MIT)
- hanshof/sp500_constituents: `sp_500_historical_components.csv` (MIT)
- unliftedq/index-constitution: `history/`, `latest/` and `event/us.csv` for S&P 500, Nasdaq-100 and Dow (MIT)
- jmccarrell/n100tickers: Nasdaq-100 data inside the Python package (MIT; file format not confirmed)
- riazarbi/sp500-scraper: daily snapshot CSV and Parquet (licence not stated)
- pysystemtrade's futures CSVs (possibly stale; licence not confirmed)

Everything else above lives on the provider's own host. The keyless ones are SEC EDGAR (with a User-Agent header), FINRA CDN, Cboe, the CFTC, Binance's data.binance.vision, Coinbase, Ken French, Nasdaq Trader, Alpaca crypto and Tiingo's `supported_tickers.zip`.

## Suggested build order inside bm-data
1. Make the Stooq key optional or drop Stooq from `DEFAULT_ORDER` (it is probably broken now).
2. Add a membership module that loads fja05680 `sp500_ticker_start_end.csv` and n100tickers or index-constitution from raw GitHub, caches them, and answers "members on date D". Route removed tickers to Tiingo (using `supported_tickers.zip` end dates) and mark them "no price" when no source has them, so backtests can show the gap instead of silently dropping names.
3. Add an EDGAR client: a polite User-Agent, under 10 requests a second, and the bulk zips for a first load. Use it for filing-dated fundamentals and 8-K Item 2.02 earnings timestamps.
4. Add an intraday source trait. Alpaca is the first implementation (optional key); Binance and Coinbase are keyless crypto sources for both daily and minute bars.
5. Add event and overlay series: FINRA short volume and short interest, ALFRED vintages (optional FRED key), Ken French factors (fetched at run time, never bundled) and CFTC COT.
