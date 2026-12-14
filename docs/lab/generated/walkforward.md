# Walk-forward selection of the generated rules on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths; none has been checked on real bars. Unlike `survivors.csv`, `blends.md` and `robust.md`, no pick here uses hindsight: each year's picks read only the two years before it on the same path. The static survivor rows are the exception, kept as a yardstick: their members were chosen with hindsight on other synthetic paths (`bm-lab generate`).

Command: `bm-lab generate --walk-forward` (620 s)

## Setup (SYNTHETIC scenarios, fixed before the first run)

- **Paths**: 50 chained-regime paths, seeds 7001-7050 (`chained_regimes`, the generator of `robust.md`; 20 years of regimes after the warm-up). No earlier run used these seeds (`generate` uses 1 and up and 1001 and up, `--robust` 5001-5050).
- **Rules**: all 2682 rules of the first generator (`gen_0001` to `gen_2682`, the first 2682 of `bm_backtest::generated_specs`, the rules `bm-lab generate` screened), no reduction; each runs once over each whole path (from the first trading bar, as in `robust.md`) and its daily returns are kept in memory. A rule whose run fails on a path is never picked or averaged there (0 failed runs).
- **Years**: 252-bar years from the first trading bar, the last one running to the end of the path. The first 2 years are history only; years 3 to the end are held (18 held years per path, 900 path-years in all).
- **Scores** at each year's start, from the trailing 2 years only: `sharpe` is the Sharpe over the cash yield; `sharpe-dd` is that Sharpe minus 2 x the window's max drawdown. A rule with a flat window scores 0 (cash). Ties go to the lower rule id.
- **Picks**: the top 1, 5, 10 and 20; `family-5` the best rule of each entry family (momentum, trend, breakout, mean reversion, rotation); `decor-8` greedy from the top 40: the best rule, then repeatedly the one with the lowest mean trailing daily-return correlation to those picked (`generated_blends::decorrelated`). Picks are held at equal weight for the year.
- **References**, on the same held years, paths, yearly rebalance and costs: buy-and-hold SPY and QQQ; the consensus catalog rules `consensus_trend`, `consensus_lev`, `consensus_calls` (each one rule: QQQ exposure set daily by the share of a fixed panel, every distinct entry x filter pair of the generated rules on QQQ shares, that is long; chosen by rule, not by results); `static-top-10` (the gen-top-10 members, the first 10 rows of `survivors.csv`) and `static-50` (all survivors), fixed: chosen with hindsight on the paths of `bm-lab generate`, so not a fair walk-forward rival but the yardstick the walk-forward picks have to beat; `all-rules`, every rule that ran at equal weight.
- **Costs**: between rebalances each holding drifts with its own returns; at each rebalance the set trades back to equal weights at 10 bps per unit of turnover (sum of absolute weight changes: the first buy from cash is 1, a full switch 2). Rule returns already carry the backtest engine's own costs; the 10 bps charge the switching between rules.
- **Columns**: over the held years of each path; **CAGR** median and 10th percentile over paths; **Sharpe** over the cash yield, median; **worst DD** the deepest drawdown of any path; a **blow-up** a path with a drawdown of 75% or more; **turnover** per held year (median over paths, the first buy included); **skill** the share of held path-years whose net return beat the all-rules average's that year (50% is a coin flip); **excess** the mean over held path-years of the year's net return minus the all-rules average's, in percentage points; **survivor share** the share of held rule-years that went to one of the 50 survivors.

## Summary (SYNTHETIC scenarios)

- Reference: `hold-spy` CAGR median +0% / p10 -4%, Sharpe 0.02, worst DD -87%, 13 blow-ups.
- Reference: `hold-qqq` CAGR median +0% / p10 -4%, Sharpe 0.03, worst DD -88%, 25 blow-ups.
- Reference: `all-rules` CAGR median +2% / p10 +1%, Sharpe 0.04, worst DD -25%, 0 blow-ups.
- Reference: `static-top-10` CAGR median +5% / p10 +3%, Sharpe 0.34, worst DD -34%, 0 blow-ups.
- Reference: `static-50` CAGR median +5% / p10 +3%, Sharpe 0.30, worst DD -28%, 0 blow-ups.
- Consensus rule: `consensus_trend` CAGR median +3% / p10 +2%, Sharpe 0.17, worst DD -32%, 0 blow-ups; beat the all-rules average in 56.3% of held path-years (+1.3 pt a year).
- Consensus rule: `consensus_lev` CAGR median +4% / p10 -3%, Sharpe 0.17, worst DD -82%, 5 blow-ups; beat the all-rules average in 45.4% of held path-years (+4.3 pt a year).
- Consensus rule: `consensus_calls` CAGR median +2% / p10 -1%, Sharpe 0.02, worst DD -56%, 0 blow-ups; beat the all-rules average in 45.8% of held path-years (+0.1 pt a year).
- Best walk-forward method by CAGR p10: `wf-sharpe-dd-decor-8` CAGR median +2% / p10 +1%, Sharpe 0.08, worst DD -25%, 0 blow-ups.
- Best walk-forward method by median Sharpe: `wf-sharpe-top-20` CAGR median +3% / p10 +1%, Sharpe 0.13, worst DD -31%, 0 blow-ups.
- Selection skill: 12 of 12 walk-forward methods beat the all-rules average in more than half of the held path-years; their skill runs from 51.4% to 57.9% (median 55.4%). A coin flip over 900 path-years lands within 50% +/- 3.3 points 95% of the time (path-years taken as independent; years on one path are not, so the true band is wider).
- Mean yearly return over the all-rules average, walk-forward methods: -0.2 pt to +0.4 pt (median +0.1 pt); the static gen-top-10, picked with hindsight: +2.9 pt. A skill above 50% with an excess near zero means the picks win slightly more years than they lose but lose more in the years they lose.
- Survivors among the picks: the walk-forward methods put 2% to 3% of their rule-years in the 50 survivors, against 1.9% if rules were drawn at random.
- Against hold SPY, of 12 walk-forward methods: 12 have a higher CAGR p10, 12 a higher median CAGR, 9 a higher median Sharpe, 12 a shallower worst drawdown.
- Against hold QQQ, of 12 walk-forward methods: 12 have a higher CAGR p10, 12 a higher median CAGR, 9 a higher median Sharpe, 12 a shallower worst drawdown.
- Against the static gen-top-10 (hindsight), of 12 walk-forward methods: 0 have a higher CAGR p10, 0 a higher median CAGR, 0 a higher median Sharpe, 8 a shallower worst drawdown.
- Against the all-rules average, of 12 walk-forward methods: 6 have a higher CAGR p10, 5 a higher median CAGR, 8 a higher median Sharpe, 3 a shallower worst drawdown.

## Methods (SYNTHETIC scenarios, 50 paths, held years only)

| method | kind | what it holds | CAGR median | CAGR p10 | Sharpe | worst DD | median DD | blow-ups | turnover / yr | skill | excess | survivor share |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wf-sharpe-top-1` | walk-forward | the best rule by trailing Sharpe, equal weight | +2% | -0% | 0.04 | -42% | -20% | 0 | 1.83 | 51.9% | -0.1 pt | 2% |
| `wf-sharpe-top-5` | walk-forward | the top 5 by trailing Sharpe, equal weight | +2% | +1% | 0.02 | -36% | -16% | 0 | 1.81 | 53.3% | +0.0 pt | 2% |
| `wf-sharpe-top-10` | walk-forward | the top 10 by trailing Sharpe, equal weight | +3% | +1% | 0.08 | -33% | -15% | 0 | 1.77 | 54.2% | +0.2 pt | 2% |
| `wf-sharpe-top-20` | walk-forward | the top 20 by trailing Sharpe, equal weight | +3% | +1% | 0.13 | -31% | -13% | 0 | 1.71 | 57.6% | +0.4 pt | 3% |
| `wf-sharpe-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe, equal weight | +3% | +1% | 0.11 | -24% | -12% | 0 | 1.81 | 57.4% | +0.3 pt | 3% |
| `wf-sharpe-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe, equal weight | +3% | +1% | 0.09 | -26% | -12% | 0 | 1.82 | 57.1% | +0.2 pt | 2% |
| `wf-sharpe-dd-top-1` | walk-forward | the best rule by trailing Sharpe - 2 x max DD, equal weight | +2% | +0% | 0.02 | -44% | -18% | 0 | 1.83 | 51.4% | -0.2 pt | 2% |
| `wf-sharpe-dd-top-5` | walk-forward | the top 5 by trailing Sharpe - 2 x max DD, equal weight | +2% | +1% | 0.00 | -35% | -14% | 0 | 1.80 | 54.1% | -0.1 pt | 2% |
| `wf-sharpe-dd-top-10` | walk-forward | the top 10 by trailing Sharpe - 2 x max DD, equal weight | +2% | +1% | 0.08 | -32% | -13% | 0 | 1.77 | 54.8% | +0.1 pt | 2% |
| `wf-sharpe-dd-top-20` | walk-forward | the top 20 by trailing Sharpe - 2 x max DD, equal weight | +2% | +1% | 0.12 | -28% | -12% | 0 | 1.71 | 56.3% | +0.3 pt | 2% |
| `wf-sharpe-dd-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe - 2 x max DD, equal weight | +3% | +1% | 0.09 | -24% | -10% | 0 | 1.81 | 57.9% | +0.1 pt | 2% |
| `wf-sharpe-dd-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe - 2 x max DD, equal weight | +2% | +1% | 0.08 | -25% | -11% | 0 | 1.82 | 56.0% | +0.1 pt | 2% |
| `hold-spy` | reference | buy and hold SPY | +0% | -4% | 0.02 | -87% | -69% | 13 | 0.06 | 55.0% | +0.3 pt | n/a |
| `hold-qqq` | reference | buy and hold QQQ | +0% | -4% | 0.03 | -88% | -74% | 25 | 0.06 | 55.3% | +0.9 pt | n/a |
| `consensus_trend` | consensus | the catalog rule `consensus_trend` (panel vote of every QQQ entry x filter pair, no picking) | +3% | +2% | 0.17 | -32% | -19% | 0 | 0.06 | 56.3% | +1.3 pt | n/a |
| `consensus_lev` | consensus | the catalog rule `consensus_lev` (panel vote of every QQQ entry x filter pair, no picking) | +4% | -3% | 0.17 | -82% | -61% | 5 | 0.06 | 45.4% | +4.3 pt | n/a |
| `consensus_calls` | consensus | the catalog rule `consensus_calls` (panel vote of every QQQ entry x filter pair, no picking) | +2% | -1% | 0.02 | -56% | -35% | 0 | 0.06 | 45.8% | +0.1 pt | n/a |
| `static-top-10` | static | the gen-top-10 survivors, fixed (picked with hindsight on other paths) | +5% | +3% | 0.34 | -34% | -19% | 0 | 0.08 | 69.4% | +2.9 pt | 100% |
| `static-50` | static | all 50 survivors, fixed (picked with hindsight on other paths) | +5% | +3% | 0.30 | -28% | -16% | 0 | 0.09 | 70.4% | +2.2 pt | 100% |
| `all-rules` | all-rules | every rule, equal weight | +2% | +1% | 0.04 | -25% | -14% | 0 | 0.10 | - | - | 2% |

## Most held by `wf-sharpe-top-10` (SYNTHETIC scenarios)

1700 distinct rules held over 9000 rule-years; the 10 held most often (years held over all paths; survivor: its rank in `survivors.csv`).

| id | rule | family | years held | share | survivor |
|---|---|---|---:|---:|---:|
| gen_1732 | Volatility-contraction breakout · no filter · equal weight · signal flip · SPY … | breakout | 48 | 0.5% | - |
| gen_1740 | Volatility-contraction breakout · SPY 20d vol below 1y median · equal weight · … | breakout | 41 | 0.5% | - |
| gen_1736 | Volatility-contraction breakout · VIX below VIX3M · equal weight · time stop · … | breakout | 39 | 0.4% | - |
| gen_1739 | Volatility-contraction breakout · HYG/IEF above 50d SMA · ATR risk 2% · signal … | breakout | 34 | 0.4% | - |
| gen_1737 | Volatility-contraction breakout · VIX below VIX3M · vol target 20% · profit-tak… | breakout | 30 | 0.3% | - |
| gen_1733 | Volatility-contraction breakout · no filter · vol target 20% · drawdown floor 2… | breakout | 29 | 0.3% | - |
| gen_1741 | Volatility-contraction breakout · SPY 20d vol below 1y median · vol target 20% … | breakout | 28 | 0.3% | - |
| gen_2109 | SMA 50/200 cross · HYG/IEF above 50d SMA · equal weight · time stop · QQQ + cov… | trend | 28 | 0.3% | - |
| gen_0986 | Dual momentum 252d vs IEF · VIX below VIX3M · ATR risk 2% · time stop · QQQ sha… | rotation | 26 | 0.3% | - |
| gen_2104 | SMA 50/200 cross · no filter · ATR risk 2% · time stop · QQQ + covered call | trend | 26 | 0.3% | - |

## Most held by `wf-sharpe-dd-top-10` (SYNTHETIC scenarios)

1636 distinct rules held over 9000 rule-years; the 10 held most often (years held over all paths; survivor: its rank in `survivors.csv`).

| id | rule | family | years held | share | survivor |
|---|---|---|---:|---:|---:|
| gen_1732 | Volatility-contraction breakout · no filter · equal weight · signal flip · SPY … | breakout | 48 | 0.5% | - |
| gen_1740 | Volatility-contraction breakout · SPY 20d vol below 1y median · equal weight · … | breakout | 42 | 0.5% | - |
| gen_1736 | Volatility-contraction breakout · VIX below VIX3M · equal weight · time stop · … | breakout | 40 | 0.4% | - |
| gen_1739 | Volatility-contraction breakout · HYG/IEF above 50d SMA · ATR risk 2% · signal … | breakout | 38 | 0.4% | - |
| gen_1737 | Volatility-contraction breakout · VIX below VIX3M · vol target 20% · profit-tak… | breakout | 32 | 0.4% | - |
| gen_1733 | Volatility-contraction breakout · no filter · vol target 20% · drawdown floor 2… | breakout | 30 | 0.3% | - |
| gen_1741 | Volatility-contraction breakout · SPY 20d vol below 1y median · vol target 20% … | breakout | 28 | 0.3% | - |
| gen_2104 | SMA 50/200 cross · no filter · ATR risk 2% · time stop · QQQ + covered call | trend | 28 | 0.3% | - |
| gen_1738 | Volatility-contraction breakout · HYG/IEF above 50d SMA · vol target 10% · draw… | breakout | 27 | 0.3% | - |
| gen_2109 | SMA 50/200 cross · HYG/IEF above 50d SMA · equal weight · time stop · QQQ + cov… | trend | 27 | 0.3% | - |

## Notes

- These are SYNTHETIC paths drawn from six regimes in random order; four of the six are crashes or shocks, so SPY's numbers here are harsher than history. Compare rows with each other on the same paths, not with real markets.
- The all-rules average is the honest no-skill baseline: a method with skill near 50% picked no better than holding everything, whatever its CAGR.
- Every setting (seeds, two-year lookback, scores, picks, 10 bps) was fixed before the first run; nothing was tuned on these paths. Per-path rows are in `walkforward.csv` (`scope` = seed).
