# Real daily data for bm-lab, offline, from GitHub (wave 2)

> Filed from the wave 2 research workspace on 17 December 2026. Scripts, CSVs and caches it names were in that workspace and are not in the repo; no price data is committed. The summary of this round is `round-27`.

Date: 2026-12-17. The sandbox reaches only GitHub, so this is what can be had from there,
checked and converted into bm-data's own cache format. Nothing was changed in the repo.

## TL;DR for other helpers

```sh
# fill (or refresh) the cache: about 40 s, 41 MB
python3 -I /mnt/project-files/beefmaster-research/wave2/data/convert.py \
    --home /mnt/project-files/beefmaster-research/wave2/data/bm-home

# run any bm-lab command offline against it (use `sh`: the project folder has no exec bit)
sh /mnt/project-files/beefmaster-research/wave2/data/bm-offline.sh \
    --universe index --from 2005-01-01 --threads 4 --out /tmp/x
```

`bm-offline.sh` sets three things and runs bm-lab in a network namespace with no network
(`unshare -rn`):

| what | value | why |
|---|---|---|
| `BEEFMASTER_HOME` | `/mnt/project-files/beefmaster-research/wave2/data/bm-home` | bm-lab's cache is `$BEEFMASTER_HOME/cache` (`cli.rs::cache_dir`) |
| `LD_PRELOAD` | `.../wave2/data/asof/asof.so` | shifts the wall clock (see below) |
| `BM_ASOF_EPOCH` | from `BM_ASOF`, default `2026-08-28T21:00:00Z` | the "today" bm-lab sees |

Without the shim, the ETF and stock series are **not served**: bm-lab asks for bars up to the
real "now", and bm-data serves a Yahoo-cache series offline only if its last bar is within four
days of now (`Cached::serves_stale`). The stock data ends 2026-08-28, so the clock is set to that
evening. There is no env var or flag in bm-data or bm-lab for an as-of date or an offline mode
(checked `lib.rs`, `sources.rs`, `cache.rs`, `cli.rs`); a `BEEFMASTER_ASOF` or `--to` would make
the shim unnecessary (repo change for the main agent to consider).

Overrides: `BM_REAL_HOME` (another home), `BM_ASOF` (another instant), `BM_LAB` (another binary).

## What is covered

| series | cache file | range | source as bm-lab reports it |
|---|---|---|---|
| 115 US ETFs and stocks (below) | `cache/hist_<SYM>_1d.json` | 2019-01-02 .. 2026-08-28 (later IPOs from their first day) | `yahoo` |
| `^VIX` | `cache/cboe/hist__VIX_1d.json` | 1990-01-02 .. 2026-12-15 | `cboe` |
| `^VIX3M` | `cache/hist__VIX3M_1d.json` | 2006-07-17 .. 2026-12-16 | `yahoo` |
| `^TNX` (= FRED DGS10, bm-data's own alias) and `FRED:DGS10` | `cache/fred/` | 1962-01-02 .. 2026-12-15 | `fred` |
| `^IRX` **stand-in** (= FRED DGS3MO) and `FRED:DGS3MO` | `cache/fred/` | 1981-09-01 .. 2026-12-15 | `fred` |

Per-series ranges, URLs and row counts: `bm-home/cache/real_data_manifest.csv`.

Stocks and ETFs present (115): SPY QQQ IWM DIA AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX
COIN MSTR PLTR SMCI MARA MRNA VRTX REGN BIIB SRPT INTC CSCO ORCL IBM QCOM TXN ADBE JPM BAC WFC C GS
AXP JNJ PFE MRK ABT AMGN UNH LLY XOM CVX COP PG KO PEP WMT COST MCD NKE HD LOW CAT BA GE HON MMM UPS
T VZ DIS CMCSA NEE DUK SO TGT EWA EWC GLD SLV XLP XLU EFA EEM TLT IEF VNQ VTI DBC AGG SHY XLB XLE
XLF XLI XLK XLV XLY XLC XLRE VOO LQD FXI IBIT F UBER MU ARM CCL AAL HOOD GME PYPL BND TIP GDX USO UNG
EWJ EWZ BIL. Late starts: UBER 2019-05-10, PLTR 2020-09-30, COIN 2021-04-14, HOOD 2021-07-29,
ARM 2023-09-14, IBIT 2024-01-11.

By lab universe: `index`, `tech`, `largecap` (all 50), `assets` (all 19) and `pairs` (all 6
pairs) are complete. `highrisk` has 5 of 10 (no RIOT SOFI RIVN UPST AFRM), `biotech` 5 of 10
(no XBI IBB CRSP NVAX BNTX). Nothing for the levered universes (TQQQ, SOXL, UPRO, ... none in
the source). Also missing: IVV HYG KRE SMH ARKK BABA NIO LCID SNAP VEA VWO IEFA IEMG SGOV, and
`^PUT` (no GitHub source found; bm-lab logs it as a gap and carries on).

**The honest limit:** stock and ETF history is only 7.7 years (2019-01-02 .. 2026-08-28). On the
index run below, bm-lab's walk-forward gave trade_start 2021-01-04, OOS 2023-01-05 .. 2026-08-27
(3.64 OOS years). That window contains the 2020 crash only as in-sample warm-up and the 2022 bear
market only as in-sample; OOS is mostly a bull market. Treat OOS numbers from this cache as one
regime, not a full cycle. Large caps are today's survivors (same caveat as `LARGECAP` in the repo).

## Proof that bm-lab reads it offline

`sh bm-offline.sh --universe index --from 2005-01-01 --threads 4 --out /tmp/x`, inside
`unshare -rn` (no network interface at all):

```
loading 10 symbols from yahoo, cboe, fred (cache: .../wave2/data/bm-home/cache)
  ^PUT: yahoo: no source serves ^PUT
198 jobs on 4 threads
index: 380 rows -> /tmp/x/index.csv
```

`data_summary.csv` from that run (as-of 2026-08-28 21:00 UTC):

```
symbol,first_bar,last_bar,bars,avg_dollar_volume_60d,source
AGG,2019-01-02,2026-08-28,1925,815383312,yahoo
DIA,2019-01-02,2026-08-28,1925,2173126153,yahoo
IWM,2019-01-02,2026-08-28,1925,6708567493,yahoo
QQQ,2019-01-02,2026-08-28,1925,30308467748,yahoo
SPY,2019-01-02,2026-08-28,1925,38073048395,yahoo
^IRX,2005-01-03,2026-08-28,5419,0,fred
^TNX,2005-01-03,2026-08-28,5419,0,fred
^VIX,2005-01-03,2026-08-28,5480,0,cboe
^VIX3M,2006-07-17,2026-08-28,5062,0,yahoo
```

`--universe largecap,assets` also ran offline: 74 symbols loaded, the only gap `^PUT`, 18 jobs,
36 result rows. The runs do not write to the cache (every read is a cache hit or a stale serve).

## How bm-data's cache works (what the converter writes)

- One JSON file per symbol: `{"covered_from": i64, "bars": [{"t","open","high","low","close","adj_close","volume"}], "fetched_at": i64}`
  (`bm-data/src/cache.rs`, `bm_core::Bar`). Name: `hist_<symbol>_1d.json`, every character
  other than ASCII letters, digits, `-` and `.` becomes `_` (`^VIX` -> `hist__VIX_1d.json`).
- Yahoo's cache is `<cache>/`; each fallback source keeps its own `<cache>/<id>/` (`cboe`, `fred`, ...).
- Daily chain (default `yahoo,cboe,fred`; `tiingo`/`stooq` only with keys). For a stock, the
  Yahoo step serves a cache hit when the request's end is at or before the last bar; otherwise it
  tries the network, and once that fails it serves the cache if the last bar is within 4 days.
  For `^VIX`, Yahoo has no cache file, fails offline, and the `cboe` step serves its cache hit.
- `t` is the session date at 14:30 UTC, as `sources.rs` stamps date-only bars.
- `covered_from` is written as 0 so any `--from` is a cache hit rather than a refetch. Bars before
  the first one do not exist in this dataset (SPY did trade before 2019; the data simply starts
  there), which bm-lab's `data_summary.csv` shows as `first_bar`.
- `close` = Yahoo "Close" (split-adjusted, not dividend-adjusted), `adj_close` = Yahoo "Adj Close"
  (split and dividend adjusted), as bm-data's own Yahoo parser stores them. Index levels and
  yields get `adj_close = close`, `volume = 0` (as bm-data's Cboe and FRED parsers do). Highs and
  lows are widened to contain open and close where Yahoo had them a hair inside (47 VIX rows,
  no stock rows).

## Sources: kept and rejected

GitHub's repo API is closed in this session (403); search API and raw.githubusercontent.com work.
Licences below are from the search API and the repos' own LICENSE / datapackage files.

### Kept

1. **datasets/finance-vix** (`data/vix-daily.csv`). Datahub's "core" data package, maintained by
   the datasets org, updated by its own automation (last push 2026-12-16, last row 2026-12-15).
   Licence: ODC-PDDL-1.0 in `datapackage.json` (the README says Cboe's page has no statement and
   the facts are licensed PDDL). Produced from Cboe's own VIX history CSV, the same file bm-data's
   `cboe` source downloads. OHLC since 1990, no volume.
2. **fja05680/brownbear** (`symbol-cache/<SYM>.csv`). The symbol cache of a portfolio library by
   the author of pinkfish (309 stars). Repo licence MIT; last push 2026-10-15; data
   2019-01-02 .. 2026-08-28, ~1,500 tickers. Produced by yfinance (`bb.fetch_timeseries`), columns
   `Date,Adj Close,Close,High,Low,Open,Volume`. No separate split or dividend columns; splits are
   in Close, dividends in Adj Close (verified below).
   **Why kept although the numbers are Yahoo's** (MIT covers the code, not Yahoo's data): it is
   the same vendor and the same numbers bm-lab's own primary source (Yahoo) would give, used
   privately as a local cache and not redistributed, and it matches two independent Yahoo pulls to
   the cent. It is the only maintained, multi-symbol, OHLCV + Adj Close source found on GitHub.
3. **jacobazu/market-hub** (`fred/DGS10.csv`, `fred/DGS3MO.csv`, `prices/VIX3M.csv`). A personal
   project (MIT, 0 stars) but updated daily by automation (last push 2026-12-16). Kept only for:
   FRED H.15 Treasury yields (Federal Reserve data, public domain; DGS10 is exactly the series
   bm-data maps `^TNX` to) and Yahoo's `^VIX3M` (the only VIX3M copy found). Cross-checked below.

### Rejected (or used only as a cross-check)

- **datasets/s-and-p-500**, **datasets/bond-yields-us-10y**, **datasets/gold-prices**: monthly only.
- **Lumiwealth/lumibot** `data/*.csv` (GPL-3.0): 2019 only. Used as an independent Yahoo check.
- **quantstart/qstrader** `data/SPY.csv` (MIT): sample file, repo last pushed 2019.
- **Kaggle "Huge Stock Market Dataset" mirrors** (`spy.us.txt`, dozens of copies): ends
  2017-11-10, Stooq-derived, the CC0 claim is the uploader's, and copies are unverifiable.
- Full-history hobby repos (culolom/culolom-backtest, bk113/BK-Market-dashboard,
  nohseongmin/stonks-atlas, alm0421/alm0421, Skibidigyat69420/...): **no licence**.
- MIT hobby repos with long history but partial columns: rarejae/regime-engine and
  iqueipopg/backtest-overfitting (adj close only), jinhoOps/stock-snowball (close + dividend only;
  used for the 2007 spot check), 11bblandin/quantfiction (ends 2020).
- jacobazu/market-hub `prices/` ETFs: adjusted OHLC only, no volume and no raw close. Used as a
  cross-check.
- varnerlab/CHEME-5660 `DTB3.csv` (course repo, no licence, ends 2026-09-04): cross-check only.
- No GitHub source found for `^PUT`, `^VIX9D`, `^VIX6M`, `^VVIX`, `^SKEW`, or levered ETFs.

## Spot checks (`python3 -I crosscheck.py --home bm-home`)

Full output: `wave2/data/downloads/check-*/crosscheck.md`.

- **Known closes, all matched to the cent:** SPY 2019-01-02 250.18, 2020-02-19 338.34,
  2020-03-23 222.95, 2022-01-03 477.71, 2022-10-12 356.56; VIX 2008-11-20 80.86, 2017-11-03 9.14,
  2020-03-16 82.69, 2024-08-05 38.57.
- **Splits handled:** AAPL 124.81 -> 129.04 across the 2020-08-31 4:1 split, NVDA 120.89 -> 121.79
  across 2024-06-10 10:1, TSLA 297.10 -> 296.07 across 2022-08-25 3:1 (no jumps).
- **Dividends handled:** SPY's Adj Close / Close ratio steps on 30 days, the quarterly ex-dates
  (2019-03-15, 2019-06-21, ...), from 0.8924 in Jan 2019 to 0.9975 at the end.
- **brownbear vs Lumibot (independent Yahoo pull), 2019, raw Close:** SPY, TLT, GLD, IEF:
  252/252 days identical (max diff 0.000000).
- **brownbear Adj Close vs market-hub adjusted Close, 2019..2026, daily returns:** TLT, GLD, EEM,
  DBC: max difference 0.01 bp, 0 days above 5 bp; level ratio constant (only the adjustment base
  date differs).
- **VIX, datasets/finance-vix (Cboe) vs Yahoo ^VIX (market-hub), 6,782 common days:** 15 closes
  differ by more than 0.02, mostly half-days and settlement revisions (e.g. 2014-10-15 26.25 vs
  25.27); the largest is 2026-02-06 (Cboe file 17.76, Yahoo 20.37; Cboe's low 17.27 vs Yahoo's
  19.99, so one of them has a bad print that day; unresolved). The Cboe file also has 32 rows on
  US market holidays since mid-2022 (Cboe extended-hours sessions); bm-lab maps auxiliary series
  onto the traded calendar, so these are ignored. bm-data's own `cboe` source would serve the same rows.
- **^TNX (FRED DGS10) vs Yahoo ^TNX since 2005:** median |diff| 0.7 bp, 95th percentile 3.0 bp.
- **^IRX stand-in (DGS3MO) vs FRED DTB3, 2013-12 .. 2026-09:** DGS3MO is on average 6.3 bp
  higher (median 2.0 bp, 95% within 23 bp). Fine as a cash yield; not the exact series bm-data
  would fetch. `--no-irx-standin` leaves `^IRX` out.
- **2007-10-09:** SPY closed 156.48 (MIT long file). The S&P 500 index closed 1565.15 that day;
  1468.36 was its 2007-12-31 close. Not in this cache (stock data starts 2019).

## Files

| path | what |
|---|---|
| `wave2/data/convert.py` | downloader + converter (run with `python3 -I`) |
| `wave2/data/crosscheck.py` | the spot checks above |
| `wave2/data/asof/asof.c`, `asof.so` | LD_PRELOAD wall-clock shim (rebuild: `gcc -O2 -shared -fPIC -o asof.so asof.c -ldl`) |
| `wave2/data/bm-offline.sh` | wrapper: env + shim + `unshare -rn` + bm-lab |
| `wave2/data/bm-home/cache/` | the filled cache (41 MB) and `real_data_manifest.csv` |
| `wave2/data/downloads/run-*`, `check-*` | each run's raw downloads, one new directory per run |

Notes: the project folder is an rclone mount where `chmod +x` does not stick, so call scripts with
`sh`/`python3`. Running bm-lab against this home **without** `unshare -rn` would let it try
Yahoo over the network first (it fails here and falls back to the cache, but it is a request to
another host). Re-running `convert.py` overwrites the cache with fresh copies; brownbear updates
irregularly (its last data is three and a half months old), so the as-of date may move forward.
