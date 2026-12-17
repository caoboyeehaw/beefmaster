# Round 28 data scout: findings

> Filed from the round 28 research workspace on 17 December 2026. Scripts, data caches and local branches it names were in that workspace and are not in the repo; no price data is committed. The strategies it describes are added by the round 28 pull request, and the summary of this round is `round-28`. Paper money only.

2026-12-17. Shell reached only GitHub (search API, raw.githubusercontent.com, blobless git clones).
No repo code changed. Every download went into its own new directory under
`wave3/data/downloads/` and was read only by `python3 -I` scripts kept elsewhere.

**Use it:** `sh wave3/data/bm-offline.sh --universe custom --symbols ... --threads 2 --out DIR`.
Per-symbol table, labels, ranges and caveats: `wave3/data/README.md`. Rebuild:
`python3 -I wave3/data/convert3.py --home wave3/data/bm-home` (pinned commits, 391 files, ~80 s).
Cache: `wave3/data/bm-home/cache` (163 MB), a superset of wave 2's; manifest
`real_data_manifest_wave3.csv` (128 series written in wave 3: 115 REAL, 13 REAL-DERIVED), checks
`splice_checks_wave3.csv`.

## What is now usable (headline)

| need (priority) | now available | label |
|---|---|---|
| 1 levered ETFs | TQQQ 2010-02-11+, UPRO 2009-06-25+, SSO 2006-06-21+, QLD 2006-06-21+ (all to 2026-09-11, served to the 2026-08-28 as-of); SPXL 2008-11-05..2025-12-15 and TMF 2009-04-16..2022-02-11 (real, but end before the as-of, so bm-lab won't serve them by default) | REAL |
| 1 levered, long | UPRO-RD, SPXL-RD, SSO-RD (from SPY, 1993+), TQQQ-RD, QLD-RD (QQQ, 1999+), TMF-RD (TLT, 2002+), TECL-RD (XLK, 1998+), all to 2026-08-28 | REAL-DERIVED |
| 1 not found | SOXL (no semis index history either), real TECL | — |
| 2 VIX ETPs | VXX (2018-01-29+), VIXM (2011-01-04+) real; VXX-RD, VIXY-RD, SVXY-RD, UVXY-RD from 2005-12-20 | REAL / REAL-DERIVED |
| 2 VIX futures | ^VX1, ^VX2 front/second-month settlement continuations 2004-03-26+ (gap 2013-01..05) | REAL-DERIVED |
| 2 Cboe vol indexes | ^VIX9D 2011+, ^VIX6M 2008+, ^VVIX 2006+, ^LONGVOL/^SHORTVOL 2005-12+, ^VIX1D, ^GVZ, ^OVX, ^VXTLT; ^VIX3M kept from wave 2 (Yahoo, 2006-07+) | REAL |
| 3 stocks | 64 of wave 2's 66 stocks extended back to their first Yahoo bar (AAPL 1980, MSFT 1986; later IPOs such as META 2012 from listing); GE, MMM still 2019+ | REAL |
| 3 ETFs | SPY 1993+; QQQ 1999, IWM 2000, DIA 1998, 11 sector SPDRs 1998-12 (XLRE 2015), TLT/IEF/SHY/LQD 2002, AGG 2003, GLD/VNQ 2004, DBC 2006, TIP/BIL/BND 2007, EWJ 1996 | REAL (volume 0 before 2019) |
| 4 Cboe PUT, BXM | ^PUT 1996-08-02+, ^BXM 1988-06-01+, to 2026-10-19 (Yahoo copy before 2017, Cboe's own file after) | REAL |
| 5 rates | ^IRX real (Yahoo 13-wk bill) replaces wave 2's DGS3MO stand-in; FRED DFF, DGS2, T10Y3M, T10Y2Y, BAMLH0A0HYM2 added | REAL |

## Sources accepted

| repo @ commit | licence | last push | produced by | taken |
|---|---|---|---|---|
| pickdani/sp500-historical @ b7a0edb | MIT | 2024-04-25 | yfinance OHLCV+Adj Close of the S&P 500 list of April 2024 | stock histories before 2019 |
| vivek-v-rao/vix_futures_strategies @ 28e559f | MIT | 2026-09-23 | vixutil (Cboe CFE settlement archive, Cboe index CSVs) and yfinance | 273 VX monthly contract files, Cboe vol indexes, SPY, ^IRX, VXX, VIXM |
| spv3/l-etf @ fd46975 | MIT | 2026-09-12 | Tiingo adjusted close | TQQQ, UPRO, QLD, SSO closes (authoritative) |
| ketchupbbang/investment-time-machine @ d4a679b | MIT | 2026-02-16 | yfinance | TQQQ, QLD, SSO, SPXL O/H/L shape and volume |
| fbertram/TuringTrader @ 0a7dc60 | AGPL-3.0 (COPYING.txt) | 2026-05-19 (542 stars) | the author's ETF data CSVs to 2022-02-11, vendor unstated; rows before each fund's launch ("Available since") are synthetic backfill and were NOT used | ETFs before 2019; UPRO, TMF O/H/L/volume |
| jacobazu/market-hub @ df7ad82 | MIT | 2026-12-16 | FRED API dumps | FRED series |
| ol1ak5/drawdown-guard @ 078c969 | Apache-2.0 | 2026-11-05 | yfinance ^PUT/^BXM | PUT, BXM before 2017 |
| navnoorthapar/vol-system-dashboard @ 20ba518 | MIT | 2026-12-17 | Cboe's own PUT/BXM history CSVs | PUT, BXM 2017+ |

The repo licences cover the repos; the numbers belong to Yahoo, Tiingo, Cboe and FRED. This is a private
research cache, as in wave 2.

## Spot checks (all reproducible from splice_checks_wave3.csv)

- **Stocks**: pickdani vs wave 2 (brownbear) over 1,337 common days, 2019-01..2024-04: adjusted-close ratio
  constant to <0.01 bp and no daily return off by >1 bp for 64 names. GE (p95 0.24%) and MMM (2.1%)
  drift because the 2023-24 spin-offs re-based Yahoo's adjusted history between the two pulls:
  rejected, left at 2019+.
- **SPY**: vfs vs brownbear, 1,925 days to 2026-08-28: identical returns. TuringTrader vs Yahoo SPY,
  1997-07..2018-12 (5,410 days): TE 1.34%/yr, CAGR 6.83% vs 6.82%; 8 days off by >1%, all stale-print
  pairs that reverse the next day (e.g. 2000-04-04/05). Accepted as REAL with that note.
- **TT ETFs** vs brownbear, 786 days 2019-01..2022-02: adjusted ratio p95 deviation <= 0.15% (QQQ the
  worst at 0.145%), the rest far smaller. 25 kept.
- **Levered, real**: TQQQ Tiingo vs Yahoo (kb) 3,985 days TE 0.09%/yr, max gap 0.05%; UPRO Tiingo vs TT
  3,181 days TE 0.06%/yr; TMF TT vs an unlicensed Yahoo copy TE 0.10%/yr; SPXL vs UPRO CAGR 32.26% vs
  32.42%. QLD and SSO in kb differ from Tiingo by up to 6% on single days (2006-12-20, 2007-12-20)
  because Yahoo's "Adj Close" there misses big capital-gains distributions; hence Tiingo's adjusted
  close is used for every levered close and kb/TT only for the bar's shape and volume.
- **Levered, derived** (`k * r_underlying - ER/252 - (k-1)(^IRX+0.6%)/252`; spread fitted on TQQQ+UPRO):
  2010-03..2026-08 CAGR derived vs real: UPRO 30.32/30.24, SPXL 29.51/29.12, SSO 23.44/23.51,
  TQQQ 41.68/41.71, QLD 32.18/32.41, TMF 9.03/9.95 (to 2022-02). Daily TE 1.6-3.1%/yr (close timing
  and swap resets). Good for multi-year studies; not for day-level fill questions.
- **VIX short-term futures index** (S&P SPVXSP method: daily roll from the 1st to the 2nd month between
  settlement dates, weights at the previous close) vs Cboe LONGVOL year by year 2006-2026: within ~1-2
  points a year; daily TE ~5%/yr since 2021. Roll-timing variants moved the result about ±1%/yr per day
  of shift; the official definition was kept. VXX-RD vs real VXX 2018-03..2026-08: CAGR -46.7% vs
  -45.2%, daily corr 0.969, weekly 0.986. VIXY/SVXY/UVXY-RD vs unlicensed Kaggle copies (2011-2020,
  by regime, with the 2018-02-28 leverage cuts): CAGR within ~0.2-5 points, weekly corr 0.98-0.996.
  2018-02-05/06: SVXY-RD -95% vs real -88%.
- **2013 hole**: the CFE archive has no futures data 2013-01-01..2013-05-17. The -RD ETPs bridge that step
  with LONGVOL's return (-42.0%); ^VX1/^VX2 keep the gap.
- **Cboe indexes**: vfs VIX matches datasets/finance-vix exactly; VIX3M (Cboe) vs Yahoo TE 1.9%/yr.
  ^PUT Yahoo vs Cboe 2017+: p95 5 bp but bad prints up to 19% in Yahoo's copy, so Cboe from 2017.
  ^BXM keeps two reversed bad prints in its pre-2017 Yahoo part (2004-06-28/29: -7.6%/+8.6%;
  2010-01-11/12: -9.0%/+9.9%).
- **Offline proof**: bm-lab under `unshare -rn` read SPY, QQQ, XLK, AAPL from 2005-01-03, TQQQ from
  2010-02-11, UPRO from 2009-06-25, SVXY-RD from 2005-12-20, plus ^VIX (cboe), ^TNX (fred), ^IRX and
  ^PUT (cache), all to 2026-08-28. 370 jobs, 708 rows, 8 min on 2 threads.

## Rejected, and why

- vivek-v-rao/vix_utils contract files: 2007-03-26 prices divided by 10 (1.338 for 13.38). The fork
  vix_futures_strategies has the fix and was used.
- Morwane/vix-vol-carry: repo MIT, but its VIX9D/VX data come from LSEG/Refinitiv, which is licensed data.
- dotchev/top-stox: weekly bars only.
- Kaggle "Huge Stock Market" mirrors (e.g. rockett-m/TradingAlgos, no licence) and Uwater1/csv (AGPL,
  VXX only): no clear provenance or licence for redistribution. Used only to cross-check SVXY, UVXY,
  VIXY, TMF, SOXL, TECL; nothing from them is in the cache.
- jmaslek/etf_scraper: holdings, not prices.
- TuringTrader's synthetic backfills (rows before each ETF's launch): modelled by the author, not
  documented well enough to vouch for; dropped.
- No licensed GitHub source for real SOXL, TECL, SVXY, UVXY or VIXY history, nor for a semiconductor
  index to derive SOXL from. ^VIX9D before 2011 and ^VIX3M before 2006 do not exist.

## Caveats that matter for strategy work

- Zero volume before 2019 for spliced ETFs and in the close-only levered tails: no market-impact cost,
  and dollar-volume rankings read 0. Add a cost haircut for pre-2019 ETF and levered tests.
- Pre-2019 stocks are today's S&P 500 members: survivor bias.
- VIX -RD funds are close-only and model 4:15 pm futures marks; treat daily paths as approximate and
  check results on weekly or longer horizons.
- bm-lab labels every derived series' source "yahoo" (its cache slot); trust the `-RD` suffix and the
  manifest instead.
- SPXL and TMF real series end early; use the -RD versions or an earlier BM_ASOF for them.
