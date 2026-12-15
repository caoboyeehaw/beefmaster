# Walk-forward selection of the generated rules on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths; none has been checked on real bars. Unlike `survivors.csv`, `blends.md` and `robust.md`, no pick here uses hindsight: each year's picks read only the years before it on the same path (the two years before it for the round-17 methods; five years or every past year for some round-18 methods). The static survivor rows are the exception, kept as a yardstick: their members were chosen with hindsight on other synthetic paths (`bm-lab generate`).

Command: `bm-lab generate --walk-forward` (1443 s)

## Setup (SYNTHETIC scenarios, fixed before the first run)

- **Paths**: 50 chained-regime paths, seeds 7001-7050 (`chained_regimes`, the generator of `robust.md`; 20 years of regimes after the warm-up). No earlier run used these seeds (`generate` uses 1 and up and 1001 and up, `--robust` 5001-5050).
- **Rules**: all 6197 rules of the first generator (`gen_0001` to `gen_6197`, the first 6197 of `bm_backtest::generated_specs`, the rules `bm-lab generate` screened), no reduction; each runs once over each whole path (from the first trading bar, as in `robust.md`) and its daily returns are kept in memory. A rule whose run fails on a path is never picked or averaged there (0 failed runs).
- **Years**: 252-bar years from the first trading bar, the last one running to the end of the path. The first 2 years are history only; years 3 to the end are held (18 held years per path, 900 path-years in all).
- **Scores** at each year's start, from the trailing 2 years only: `sharpe` is the Sharpe over the cash yield; `sharpe-dd` is that Sharpe minus 2 x the window's max drawdown. A rule with a flat window scores 0 (cash). Ties go to the lower rule id.
- **Round-18 scores** (cost-aware walk-forward), all on the plain Sharpe so each changes one thing: `net-sharpe` scores each day's return minus 10 bps per side times the rule's own turnover that day (buys plus sells over equity, the engine's 2 bps slippage already paid); `sharpe-5y` reads the trailing 5 years (fewer in the first held years, which have only 2 to 4 years behind them); `sharpe-exp` every past year of the path; `sharpe-cap` only rules whose turnover over the trailing 2 years is under 300% a year are eligible (a pick holds what is eligible, cash if nothing is); `net-sharpe-5y-cap` all three. The decorrelated pick reads its correlations over the score's window. The constants were fixed from first principles before the round-18 run, not tuned on these paths: 10 bps per side is the switching cost this study already charges and the middle of the `costs.md` grid; 5 years is about one business cycle; 300% a year at 10 + 2 bps per side costs about 0.36% a year, under a tenth of a stock premium. These are the same 50 paths round 17 reported on, so the new rows are a fresh test of the new scores, not of fresh paths.
- **Picks**: the top 1, 5, 10 and 20; `family-5` the best rule of each entry family (momentum, trend, breakout, mean reversion, rotation); `decor-8` greedy from the top 40: the best rule, then repeatedly the one with the lowest mean trailing daily-return correlation to those picked (`generated_blends::decorrelated`). Picks are held at equal weight for the year.
- **References**, on the same held years, paths, yearly rebalance and costs: buy-and-hold SPY and QQQ; the consensus catalog rules `consensus_trend`, `consensus_lev`, `consensus_calls`, `consensus_lev_braked`, `consensus_slow` (each one rule: QQQ exposure set by the share of a fixed panel, every distinct entry x filter pair of the generated rules on QQQ shares, that is long; chosen by rule, not by results); `static-top-10` (the gen-top-10 members, the first 10 rows of `survivors.csv`) and `static-50` (all survivors), fixed: chosen with hindsight on the paths of `bm-lab generate`, so not a fair walk-forward rival but the yardstick the walk-forward picks have to beat; `all-rules`, every rule that ran at equal weight.
- **Costs**: between rebalances each holding drifts with its own returns; at each rebalance the set trades back to equal weights at 10 bps per unit of turnover (sum of absolute weight changes: the first buy from cash is 1, a full switch 2). Rule returns already carry the backtest engine's own costs; the 10 bps charge the switching between rules. The **+10 bps** results (own table below and the `_plus10bps` CSV columns) also charge every held asset 10 bps per side on its own trading each day, the all-rules average included, so a method that picks busy rules pays for them.
- **Columns**: over the held years of each path; **CAGR** median and 10th percentile over paths; **Sharpe** over the cash yield, median; **worst DD** the deepest drawdown of any path; a **blow-up** a path with a drawdown of 75% or more; **turnover** per held year (median over paths, the first buy included); **skill** the share of held path-years whose net return beat the all-rules average's that year (50% is a coin flip); **excess** the mean over held path-years of the year's net return minus the all-rules average's, in percentage points; **survivor share** the share of held rule-years that went to one of the 50 survivors; **rule turnover** the held rules' own trading per held year, weighted by what each held (median over paths).

## Summary (SYNTHETIC scenarios)

- Reference: `hold-spy` CAGR median -0% / p10 -4%, Sharpe 0.02, worst DD -87%, 14 blow-ups.
- Reference: `hold-qqq` CAGR median -0% / p10 -4%, Sharpe 0.02, worst DD -88%, 21 blow-ups.
- Reference: `all-rules` CAGR median +3% / p10 +1%, Sharpe 0.06, worst DD -25%, 0 blow-ups.
- Reference: `static-top-10` CAGR median +5% / p10 +4%, Sharpe 0.34, worst DD -29%, 0 blow-ups.
- Reference: `static-50` CAGR median +5% / p10 +3%, Sharpe 0.33, worst DD -28%, 0 blow-ups.
- Consensus rule: `consensus_trend` CAGR median +4% / p10 +2%, Sharpe 0.16, worst DD -30%, 0 blow-ups; beat the all-rules average in 60.2% of held path-years (+1.2 pt a year).
- Consensus rule: `consensus_lev` CAGR median +4% / p10 -2%, Sharpe 0.17, worst DD -83%, 4 blow-ups; beat the all-rules average in 44.1% of held path-years (+4.5 pt a year).
- Consensus rule: `consensus_calls` CAGR median +2% / p10 -1%, Sharpe 0.04, worst DD -56%, 0 blow-ups; beat the all-rules average in 45.6% of held path-years (+0.2 pt a year).
- Consensus rule: `consensus_lev_braked` CAGR median +4% / p10 -1%, Sharpe 0.18, worst DD -77%, 1 blow-ups; beat the all-rules average in 45.1% of held path-years (+3.3 pt a year).
- Consensus rule: `consensus_slow` CAGR median +3% / p10 +0%, Sharpe 0.13, worst DD -57%, 0 blow-ups; beat the all-rules average in 55.6% of held path-years (+0.8 pt a year).
- Best walk-forward method by CAGR p10: `wf-sharpe-exp-family-5` CAGR median +3% / p10 +2%, Sharpe 0.16, worst DD -28%, 0 blow-ups.
- Best walk-forward method by median Sharpe: `wf-sharpe-exp-top-20` CAGR median +3% / p10 +2%, Sharpe 0.21, worst DD -34%, 0 blow-ups.
- Selection skill: 42 of 42 walk-forward methods beat the all-rules average in more than half of the held path-years; their skill runs from 52.9% to 60.1% (median 56.9%). A coin flip over 900 path-years lands within 50% +/- 3.3 points 95% of the time (path-years taken as independent; years on one path are not, so the true band is wider).
- Mean yearly return over the all-rules average, walk-forward methods: +0.0 pt to +0.8 pt (median +0.3 pt); the static gen-top-10, picked with hindsight: +3.0 pt. A skill above 50% with an excess near zero means the picks win slightly more years than they lose but lose more in the years they lose.
- Survivors among the picks: the walk-forward methods put 1% to 6% of their rule-years in the 50 survivors, against 0.8% if rules were drawn at random.
- Against hold SPY, of 42 walk-forward methods: 42 have a higher CAGR p10, 42 a higher median CAGR, 42 a higher median Sharpe, 42 a shallower worst drawdown.
- Against hold QQQ, of 42 walk-forward methods: 42 have a higher CAGR p10, 42 a higher median CAGR, 42 a higher median Sharpe, 42 a shallower worst drawdown.
- Against the static gen-top-10 (hindsight), of 42 walk-forward methods: 0 have a higher CAGR p10, 0 a higher median CAGR, 0 a higher median Sharpe, 14 a shallower worst drawdown.
- Against the all-rules average, of 42 walk-forward methods: 31 have a higher CAGR p10, 40 a higher median CAGR, 42 a higher median Sharpe, 5 a shallower worst drawdown.
- Round 18 (cost-aware scores, longer windows, the turnover cap): 30 of 30 round-18 methods have a higher median Sharpe than the all-rules average at the engine's costs (0.06), 30 of 30 at +10 bps per side on the rules' own trading (all rules -0.02); their skill at +10 bps runs from 53.3% to 62.1% (median 57.9%).
- At +10 bps per side on the rules' own trading: all rules Sharpe -0.02, CAGR median +2%; the static gen-top-10 (hindsight) Sharpe 0.28, CAGR median +5%; the walk-forward methods' Sharpe runs from -0.02 to 0.14 (median 0.04).

## Score families (SYNTHETIC scenarios, 50 paths, held years only)

Each walk-forward family is one score with its six picks (top 1, 5, 10, 20, `family-5`, `decor-8`); the columns give the median over the six picks and, in brackets, the lowest and highest. The reference rows are single methods. "+10 bps" charges every held rule 10 bps per side on its own trading.

| family | round | score | Sharpe | skill | excess | rule turnover / yr | Sharpe +10 bps | skill +10 bps | excess +10 bps |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| `wf-sharpe-*` | 17 | trailing Sharpe | 0.11 (0.06 to 0.12) | 56.5% (55.0% to 57.7%) | +0.3 pt (+0.0 pt to +0.5 pt) | 618% (601% to 663%) | -0.00 (-0.02 to 0.03) | 55.6% (53.2% to 57.6%) | +0.2 pt (-0.1 pt to +0.4 pt) |
| `wf-sharpe-dd-*` | 17 | trailing Sharpe - 2 x max DD | 0.11 (0.08 to 0.19) | 57.4% (55.8% to 58.0%) | +0.2 pt (+0.0 pt to +0.4 pt) | 561% (547% to 607%) | 0.01 (-0.02 to 0.08) | 56.7% (55.7% to 57.7%) | +0.2 pt (-0.0 pt to +0.3 pt) |
| `wf-net-sharpe-*` | 18 | trailing Sharpe net of 10 bps per side on the rule's own turnover | 0.11 (0.08 to 0.14) | 56.6% (55.3% to 57.6%) | +0.3 pt (+0.1 pt to +0.6 pt) | 534% (528% to 537%) | 0.03 (0.02 to 0.08) | 56.4% (55.7% to 57.7%) | +0.3 pt (+0.1 pt to +0.6 pt) |
| `wf-sharpe-5y-*` | 18 | trailing Sharpe over 5 years | 0.14 (0.12 to 0.18) | 56.6% (56.1% to 58.7%) | +0.5 pt (+0.3 pt to +0.6 pt) | 538% (503% to 620%) | 0.06 (0.03 to 0.07) | 56.5% (55.0% to 57.2%) | +0.5 pt (+0.2 pt to +0.6 pt) |
| `wf-sharpe-exp-*` | 18 | trailing Sharpe over all past years | 0.17 (0.09 to 0.21) | 57.9% (52.9% to 60.1%) | +0.7 pt (+0.4 pt to +0.8 pt) | 565% (528% to 573%) | 0.09 (0.02 to 0.12) | 57.6% (53.3% to 59.3%) | +0.6 pt (+0.4 pt to +0.8 pt) |
| `wf-sharpe-cap-*` | 18 | trailing Sharpe, rules under 300% turnover a year only | 0.13 (0.11 to 0.15) | 56.8% (56.4% to 58.1%) | +0.3 pt (+0.1 pt to +0.5 pt) | 319% (305% to 336%) | 0.07 (0.04 to 0.10) | 59.1% (58.6% to 60.7%) | +0.5 pt (+0.3 pt to +0.7 pt) |
| `wf-net-sharpe-5y-cap-*` | 18 | trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only | 0.15 (0.09 to 0.18) | 58.4% (57.2% to 59.2%) | +0.5 pt (+0.2 pt to +0.6 pt) | 237% (232% to 253%) | 0.10 (0.03 to 0.14) | 61.1% (60.2% to 62.1%) | +0.8 pt (+0.5 pt to +0.9 pt) |
| `static-top-10` | - | the gen-top-10 survivors, fixed (picked with hindsight on other paths) | 0.34 | 71.7% | +3.0 pt | 603% | 0.28 | 71.4% | +2.9 pt |
| `static-50` | - | all 50 survivors, fixed (picked with hindsight on other paths) | 0.33 | 72.9% | +2.3 pt | 525% | 0.26 | 73.0% | +2.3 pt |
| `all-rules` | - | every rule, equal weight | 0.06 | - | - | 529% | -0.02 | - | - |

## Methods (SYNTHETIC scenarios, 50 paths, held years only)

| method | kind | what it holds | CAGR median | CAGR p10 | Sharpe | worst DD | median DD | blow-ups | turnover / yr | skill | excess | survivor share |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wf-sharpe-top-1` | walk-forward | the best rule by trailing Sharpe, equal weight | +3% | +0% | 0.12 | -53% | -24% | 0 | 1.94 | 55.6% | +0.5 pt | 1% |
| `wf-sharpe-top-5` | walk-forward | the top 5 by trailing Sharpe, equal weight | +3% | +1% | 0.06 | -35% | -18% | 0 | 1.83 | 56.3% | +0.3 pt | 2% |
| `wf-sharpe-top-10` | walk-forward | the top 10 by trailing Sharpe, equal weight | +3% | +1% | 0.07 | -36% | -17% | 0 | 1.80 | 57.7% | +0.3 pt | 2% |
| `wf-sharpe-top-20` | walk-forward | the top 20 by trailing Sharpe, equal weight | +3% | +1% | 0.11 | -38% | -18% | 0 | 1.76 | 57.1% | +0.3 pt | 2% |
| `wf-sharpe-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe, equal weight | +3% | +1% | 0.11 | -26% | -14% | 0 | 1.83 | 55.0% | +0.0 pt | 1% |
| `wf-sharpe-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe, equal weight | +3% | +1% | 0.11 | -33% | -16% | 0 | 1.84 | 56.7% | +0.3 pt | 1% |
| `wf-sharpe-dd-top-1` | walk-forward | the best rule by trailing Sharpe - 2 x max DD, equal weight | +3% | +0% | 0.11 | -49% | -21% | 0 | 1.94 | 55.8% | +0.4 pt | 1% |
| `wf-sharpe-dd-top-5` | walk-forward | the top 5 by trailing Sharpe - 2 x max DD, equal weight | +3% | +1% | 0.08 | -30% | -16% | 0 | 1.83 | 57.9% | +0.2 pt | 1% |
| `wf-sharpe-dd-top-10` | walk-forward | the top 10 by trailing Sharpe - 2 x max DD, equal weight | +3% | +1% | 0.08 | -27% | -15% | 0 | 1.80 | 58.0% | +0.2 pt | 1% |
| `wf-sharpe-dd-top-20` | walk-forward | the top 20 by trailing Sharpe - 2 x max DD, equal weight | +3% | +1% | 0.12 | -27% | -14% | 0 | 1.75 | 56.6% | +0.3 pt | 2% |
| `wf-sharpe-dd-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe - 2 x max DD, equal weight | +3% | +1% | 0.13 | -26% | -12% | 0 | 1.83 | 56.9% | +0.0 pt | 1% |
| `wf-sharpe-dd-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe - 2 x max DD, equal weight | +3% | +2% | 0.19 | -31% | -12% | 0 | 1.83 | 58.0% | +0.3 pt | 1% |
| `wf-net-sharpe-top-1` | walk-forward | the best rule by trailing Sharpe net of 10 bps per side on the rule's own turnover, equal weight | +3% | +0% | 0.14 | -46% | -26% | 0 | 1.94 | 56.1% | +0.6 pt | 2% |
| `wf-net-sharpe-top-5` | walk-forward | the top 5 by trailing Sharpe net of 10 bps per side on the rule's own turnover, equal weight | +3% | +1% | 0.09 | -39% | -19% | 0 | 1.83 | 55.6% | +0.3 pt | 2% |
| `wf-net-sharpe-top-10` | walk-forward | the top 10 by trailing Sharpe net of 10 bps per side on the rule's own turnover, equal weight | +3% | +1% | 0.08 | -38% | -19% | 0 | 1.80 | 57.1% | +0.4 pt | 2% |
| `wf-net-sharpe-top-20` | walk-forward | the top 20 by trailing Sharpe net of 10 bps per side on the rule's own turnover, equal weight | +3% | +1% | 0.12 | -39% | -17% | 0 | 1.77 | 55.3% | +0.3 pt | 2% |
| `wf-net-sharpe-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe net of 10 bps per side on the rule's own turnover, equal weight | +3% | +1% | 0.11 | -29% | -14% | 0 | 1.81 | 57.0% | +0.1 pt | 1% |
| `wf-net-sharpe-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe net of 10 bps per side on the rule's own turnover, equal weight | +3% | +1% | 0.11 | -32% | -15% | 0 | 1.83 | 57.6% | +0.3 pt | 1% |
| `wf-sharpe-5y-top-1` | walk-forward | the best rule by trailing Sharpe over 5 years, equal weight | +3% | +1% | 0.12 | -54% | -22% | 0 | 1.61 | 56.7% | +0.5 pt | 3% |
| `wf-sharpe-5y-top-5` | walk-forward | the top 5 by trailing Sharpe over 5 years, equal weight | +3% | +1% | 0.12 | -48% | -16% | 0 | 1.49 | 56.6% | +0.6 pt | 3% |
| `wf-sharpe-5y-top-10` | walk-forward | the top 10 by trailing Sharpe over 5 years, equal weight | +3% | +1% | 0.16 | -45% | -16% | 0 | 1.40 | 56.6% | +0.6 pt | 3% |
| `wf-sharpe-5y-top-20` | walk-forward | the top 20 by trailing Sharpe over 5 years, equal weight | +3% | +2% | 0.15 | -33% | -15% | 0 | 1.31 | 56.1% | +0.6 pt | 3% |
| `wf-sharpe-5y-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe over 5 years, equal weight | +3% | +2% | 0.18 | -31% | -13% | 0 | 1.48 | 58.7% | +0.5 pt | 2% |
| `wf-sharpe-5y-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe over 5 years, equal weight | +3% | +2% | 0.13 | -29% | -14% | 0 | 1.59 | 56.7% | +0.3 pt | 1% |
| `wf-sharpe-exp-top-1` | walk-forward | the best rule by trailing Sharpe over all past years, equal weight | +3% | +0% | 0.09 | -66% | -26% | 0 | 1.17 | 52.9% | +0.4 pt | 5% |
| `wf-sharpe-exp-top-5` | walk-forward | the top 5 by trailing Sharpe over all past years, equal weight | +3% | +2% | 0.18 | -46% | -16% | 0 | 0.96 | 56.0% | +0.7 pt | 5% |
| `wf-sharpe-exp-top-10` | walk-forward | the top 10 by trailing Sharpe over all past years, equal weight | +3% | +2% | 0.21 | -46% | -15% | 0 | 0.90 | 58.2% | +0.8 pt | 6% |
| `wf-sharpe-exp-top-20` | walk-forward | the top 20 by trailing Sharpe over all past years, equal weight | +3% | +2% | 0.21 | -34% | -14% | 0 | 0.81 | 58.8% | +0.8 pt | 5% |
| `wf-sharpe-exp-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe over all past years, equal weight | +3% | +2% | 0.16 | -28% | -12% | 0 | 1.00 | 60.1% | +0.6 pt | 3% |
| `wf-sharpe-exp-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe over all past years, equal weight | +3% | +1% | 0.12 | -27% | -14% | 0 | 1.21 | 57.6% | +0.5 pt | 2% |
| `wf-sharpe-cap-top-1` | walk-forward | the best rule by trailing Sharpe, rules under 300% turnover a year only, equal weight | +3% | +0% | 0.15 | -50% | -21% | 0 | 1.94 | 57.6% | +0.5 pt | 2% |
| `wf-sharpe-cap-top-5` | walk-forward | the top 5 by trailing Sharpe, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.11 | -41% | -16% | 0 | 1.82 | 56.8% | +0.3 pt | 2% |
| `wf-sharpe-cap-top-10` | walk-forward | the top 10 by trailing Sharpe, rules under 300% turnover a year only, equal weight | +3% | +2% | 0.14 | -43% | -14% | 0 | 1.79 | 56.9% | +0.3 pt | 2% |
| `wf-sharpe-cap-top-20` | walk-forward | the top 20 by trailing Sharpe, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.14 | -36% | -14% | 0 | 1.76 | 58.1% | +0.4 pt | 2% |
| `wf-sharpe-cap-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.11 | -23% | -12% | 0 | 1.81 | 56.4% | +0.1 pt | 1% |
| `wf-sharpe-cap-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.11 | -30% | -13% | 0 | 1.84 | 56.6% | +0.2 pt | 2% |
| `wf-net-sharpe-5y-cap-top-1` | walk-forward | the best rule by trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.10 | -39% | -20% | 0 | 1.61 | 58.3% | +0.5 pt | 3% |
| `wf-net-sharpe-5y-cap-top-5` | walk-forward | the top 5 by trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, equal weight | +3% | +2% | 0.17 | -28% | -14% | 0 | 1.46 | 57.6% | +0.6 pt | 3% |
| `wf-net-sharpe-5y-cap-top-10` | walk-forward | the top 10 by trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, equal weight | +3% | +2% | 0.17 | -23% | -13% | 0 | 1.35 | 59.0% | +0.6 pt | 2% |
| `wf-net-sharpe-5y-cap-top-20` | walk-forward | the top 20 by trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.18 | -24% | -13% | 0 | 1.29 | 59.2% | +0.6 pt | 2% |
| `wf-net-sharpe-5y-cap-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, equal weight | +3% | +2% | 0.12 | -21% | -11% | 0 | 1.47 | 57.2% | +0.2 pt | 2% |
| `wf-net-sharpe-5y-cap-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.09 | -22% | -11% | 0 | 1.56 | 58.4% | +0.3 pt | 2% |
| `hold-spy` | reference | buy and hold SPY | -0% | -4% | 0.02 | -87% | -69% | 14 | 0.06 | 55.8% | +0.1 pt | n/a |
| `hold-qqq` | reference | buy and hold QQQ | -0% | -4% | 0.02 | -88% | -74% | 21 | 0.06 | 54.7% | +0.7 pt | n/a |
| `consensus_trend` | consensus | the catalog rule `consensus_trend` (panel vote of every QQQ entry x filter pair, no picking) | +4% | +2% | 0.16 | -30% | -19% | 0 | 0.06 | 60.2% | +1.2 pt | n/a |
| `consensus_lev` | consensus | the catalog rule `consensus_lev` (panel vote of every QQQ entry x filter pair, no picking) | +4% | -2% | 0.17 | -83% | -60% | 4 | 0.06 | 44.1% | +4.5 pt | n/a |
| `consensus_calls` | consensus | the catalog rule `consensus_calls` (panel vote of every QQQ entry x filter pair, no picking) | +2% | -1% | 0.04 | -56% | -34% | 0 | 0.06 | 45.6% | +0.2 pt | n/a |
| `consensus_lev_braked` | consensus | the catalog rule `consensus_lev_braked` (panel vote of every QQQ entry x filter pair, no picking) | +4% | -1% | 0.18 | -77% | -53% | 1 | 0.06 | 45.1% | +3.3 pt | n/a |
| `consensus_slow` | consensus | the catalog rule `consensus_slow` (panel vote of every QQQ entry x filter pair, no picking) | +3% | +0% | 0.13 | -57% | -28% | 0 | 0.06 | 55.6% | +0.8 pt | n/a |
| `static-top-10` | static | the gen-top-10 survivors, fixed (picked with hindsight on other paths) | +5% | +4% | 0.34 | -29% | -18% | 0 | 0.10 | 71.7% | +3.0 pt | 100% |
| `static-50` | static | all 50 survivors, fixed (picked with hindsight on other paths) | +5% | +3% | 0.33 | -28% | -15% | 0 | 0.10 | 72.9% | +2.3 pt | 100% |
| `all-rules` | all-rules | every rule, equal weight | +3% | +1% | 0.06 | -25% | -15% | 0 | 0.11 | - | - | 1% |

## At +10 bps per side on the rules' own trading (SYNTHETIC scenarios, 50 paths, held years only)

The same methods and held years; every held asset (rules, SPY, QQQ and the consensus rules alike) also pays 10 bps per side on its own turnover each day, and skill and excess compare with the all-rules average at that cost. Rule turnover is the held rules' own trading per held year, weighted by what each held (median over paths).

| method | rule turnover / yr | CAGR median | CAGR p10 | Sharpe | worst DD | blow-ups | skill | excess |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `wf-sharpe-top-1` | 615% | +2% | -0% | 0.03 | -57% | 0 | 55.6% | +0.4 pt |
| `wf-sharpe-top-5` | 616% | +2% | +0% | -0.02 | -37% | 0 | 55.6% | +0.2 pt |
| `wf-sharpe-top-10` | 601% | +2% | +1% | -0.01 | -38% | 0 | 57.6% | +0.3 pt |
| `wf-sharpe-top-20` | 620% | +2% | +0% | 0.01 | -42% | 0 | 56.7% | +0.2 pt |
| `wf-sharpe-family-5` | 663% | +2% | +1% | -0.00 | -30% | 0 | 53.2% | -0.1 pt |
| `wf-sharpe-decor-8` | 656% | +2% | +1% | -0.01 | -39% | 0 | 55.1% | +0.1 pt |
| `wf-sharpe-dd-top-1` | 559% | +2% | -0% | 0.03 | -54% | 0 | 55.7% | +0.3 pt |
| `wf-sharpe-dd-top-5` | 563% | +2% | +1% | -0.02 | -32% | 0 | 57.1% | +0.2 pt |
| `wf-sharpe-dd-top-10` | 547% | +2% | +1% | -0.02 | -30% | 0 | 57.7% | +0.2 pt |
| `wf-sharpe-dd-top-20` | 548% | +2% | +1% | 0.00 | -30% | 0 | 56.8% | +0.2 pt |
| `wf-sharpe-dd-family-5` | 607% | +2% | +1% | 0.01 | -30% | 0 | 55.9% | -0.0 pt |
| `wf-sharpe-dd-decor-8` | 605% | +2% | +1% | 0.08 | -36% | 0 | 56.6% | +0.2 pt |
| `wf-net-sharpe-top-1` | 528% | +2% | -0% | 0.08 | -50% | 0 | 56.0% | +0.6 pt |
| `wf-net-sharpe-top-5` | 534% | +2% | +0% | 0.03 | -42% | 0 | 55.7% | +0.3 pt |
| `wf-net-sharpe-top-10` | 528% | +2% | +1% | 0.02 | -40% | 0 | 57.7% | +0.4 pt |
| `wf-net-sharpe-top-20` | 534% | +2% | +0% | 0.04 | -41% | 0 | 55.9% | +0.3 pt |
| `wf-net-sharpe-family-5` | 535% | +2% | +1% | 0.02 | -35% | 0 | 56.8% | +0.1 pt |
| `wf-net-sharpe-decor-8` | 537% | +2% | +0% | 0.02 | -37% | 0 | 57.0% | +0.3 pt |
| `wf-sharpe-5y-top-1` | 530% | +2% | +0% | 0.06 | -55% | 0 | 56.3% | +0.4 pt |
| `wf-sharpe-5y-top-5` | 503% | +2% | +1% | 0.04 | -49% | 0 | 56.7% | +0.6 pt |
| `wf-sharpe-5y-top-10` | 534% | +2% | +1% | 0.07 | -45% | 0 | 56.9% | +0.6 pt |
| `wf-sharpe-5y-top-20` | 543% | +3% | +1% | 0.06 | -34% | 0 | 55.7% | +0.6 pt |
| `wf-sharpe-5y-family-5` | 620% | +2% | +1% | 0.07 | -34% | 0 | 57.2% | +0.4 pt |
| `wf-sharpe-5y-decor-8` | 580% | +2% | +1% | 0.03 | -35% | 0 | 55.0% | +0.2 pt |
| `wf-sharpe-exp-top-1` | 528% | +2% | -0% | 0.03 | -69% | 0 | 53.3% | +0.4 pt |
| `wf-sharpe-exp-top-5` | 544% | +3% | +1% | 0.10 | -50% | 0 | 56.4% | +0.7 pt |
| `wf-sharpe-exp-top-10` | 564% | +3% | +1% | 0.11 | -49% | 0 | 58.8% | +0.8 pt |
| `wf-sharpe-exp-top-20` | 565% | +3% | +1% | 0.12 | -38% | 0 | 58.1% | +0.7 pt |
| `wf-sharpe-exp-family-5` | 573% | +3% | +1% | 0.07 | -30% | 0 | 59.3% | +0.5 pt |
| `wf-sharpe-exp-decor-8` | 567% | +2% | +1% | 0.02 | -32% | 0 | 57.1% | +0.4 pt |
| `wf-sharpe-cap-top-1` | 336% | +3% | +0% | 0.10 | -52% | 0 | 59.0% | +0.7 pt |
| `wf-sharpe-cap-top-5` | 317% | +3% | +1% | 0.06 | -44% | 0 | 58.7% | +0.5 pt |
| `wf-sharpe-cap-top-10` | 307% | +3% | +1% | 0.08 | -45% | 0 | 59.1% | +0.6 pt |
| `wf-sharpe-cap-top-20` | 305% | +3% | +1% | 0.09 | -39% | 0 | 60.7% | +0.6 pt |
| `wf-sharpe-cap-family-5` | 329% | +2% | +1% | 0.05 | -23% | 0 | 58.6% | +0.3 pt |
| `wf-sharpe-cap-decor-8` | 322% | +2% | +1% | 0.04 | -30% | 0 | 59.7% | +0.4 pt |
| `wf-net-sharpe-5y-cap-top-1` | 232% | +3% | +0% | 0.06 | -40% | 0 | 60.2% | +0.8 pt |
| `wf-net-sharpe-5y-cap-top-5` | 247% | +3% | +1% | 0.13 | -29% | 0 | 60.9% | +0.8 pt |
| `wf-net-sharpe-5y-cap-top-10` | 235% | +3% | +1% | 0.12 | -25% | 0 | 61.7% | +0.9 pt |
| `wf-net-sharpe-5y-cap-top-20` | 235% | +3% | +1% | 0.14 | -25% | 0 | 62.1% | +0.9 pt |
| `wf-net-sharpe-5y-cap-family-5` | 253% | +2% | +1% | 0.07 | -22% | 0 | 60.2% | +0.5 pt |
| `wf-net-sharpe-5y-cap-decor-8` | 239% | +2% | +1% | 0.03 | -22% | 0 | 61.3% | +0.6 pt |
| `hold-spy` | 0% | -0% | -4% | 0.02 | -87% | 14 | 56.3% | +0.6 pt |
| `hold-qqq` | 0% | -0% | -4% | 0.02 | -88% | 21 | 56.0% | +1.3 pt |
| `consensus_trend` | 265% | +3% | +2% | 0.13 | -31% | 0 | 64.1% | +1.5 pt |
| `consensus_lev` | 1769% | +2% | -4% | 0.11 | -87% | 9 | 41.9% | +3.1 pt |
| `consensus_calls` | 425% | +2% | -1% | 0.01 | -60% | 0 | 46.9% | +0.3 pt |
| `consensus_lev_braked` | 1602% | +3% | -3% | 0.09 | -81% | 4 | 42.7% | +2.0 pt |
| `consensus_slow` | 186% | +3% | +0% | 0.11 | -59% | 0 | 57.1% | +1.2 pt |
| `static-top-10` | 603% | +5% | +3% | 0.28 | -30% | 0 | 71.4% | +2.9 pt |
| `static-50` | 525% | +4% | +3% | 0.26 | -29% | 0 | 73.0% | +2.3 pt |
| `all-rules` | 529% | +2% | +1% | -0.02 | -27% | 0 | - | - |

## Most held by `wf-sharpe-top-10` (SYNTHETIC scenarios)

2920 distinct rules held over 9000 rule-years; the 10 held most often (years held over all paths; survivor: its rank in `survivors.csv`).

| id | rule | family | years held | share | survivor |
|---|---|---|---:|---:|---:|
| gen_1732 | Volatility-contraction breakout · no filter · equal weight · signal flip · SPY … | breakout | 23 | 0.3% | - |
| gen_1736 | Volatility-contraction breakout · VIX below VIX3M · equal weight · time stop · … | breakout | 23 | 0.3% | - |
| gen_1740 | Volatility-contraction breakout · SPY 20d vol below 1y median · equal weight · … | breakout | 21 | 0.2% | - |
| gen_0499 | SMA 50/200 cross · no filter · equal weight · time stop · SPY + covered call | trend | 19 | 0.2% | - |
| gen_3356 | TSMOM 12-1 month · no filter · equal weight · time stop · QQQ + covered call · … | momentum | 19 | 0.2% | - |
| gen_1737 | Volatility-contraction breakout · VIX below VIX3M · vol target 20% · profit-tak… | breakout | 18 | 0.2% | - |
| gen_1741 | Volatility-contraction breakout · SPY 20d vol below 1y median · vol target 20% … | breakout | 18 | 0.2% | - |
| gen_3349 | TSMOM 12-1 month · SPY within 10% of 1y high · ATR risk 2% · time stop · SPY + … | momentum | 18 | 0.2% | - |
| gen_3640 | Volatility-contraction breakout · VIX below VIX3M · equal weight · time stop · … | breakout | 18 | 0.2% | - |
| gen_3814 | TSMOM 252d · SPY within 10% of 1y high · equal weight · time stop · QQQ + cover… | momentum | 18 | 0.2% | - |

## Most held by `wf-sharpe-dd-top-10` (SYNTHETIC scenarios)

2793 distinct rules held over 9000 rule-years; the 10 held most often (years held over all paths; survivor: its rank in `survivors.csv`).

| id | rule | family | years held | share | survivor |
|---|---|---|---:|---:|---:|
| gen_1732 | Volatility-contraction breakout · no filter · equal weight · signal flip · SPY … | breakout | 28 | 0.3% | - |
| gen_1736 | Volatility-contraction breakout · VIX below VIX3M · equal weight · time stop · … | breakout | 26 | 0.3% | - |
| gen_1740 | Volatility-contraction breakout · SPY 20d vol below 1y median · equal weight · … | breakout | 24 | 0.3% | - |
| gen_0499 | SMA 50/200 cross · no filter · equal weight · time stop · SPY + covered call | trend | 21 | 0.2% | - |
| gen_2104 | SMA 50/200 cross · no filter · ATR risk 2% · time stop · QQQ + covered call | trend | 21 | 0.2% | - |
| gen_0287 | TSMOM 252d · no filter · equal weight · time stop · SPY + covered call | momentum | 20 | 0.2% | - |
| gen_3349 | TSMOM 12-1 month · SPY within 10% of 1y high · ATR risk 2% · time stop · SPY + … | momentum | 20 | 0.2% | - |
| gen_3640 | Volatility-contraction breakout · VIX below VIX3M · equal weight · time stop · … | breakout | 20 | 0.2% | - |
| gen_1737 | Volatility-contraction breakout · VIX below VIX3M · vol target 20% · profit-tak… | breakout | 19 | 0.2% | - |
| gen_3356 | TSMOM 12-1 month · no filter · equal weight · time stop · QQQ + covered call · … | momentum | 19 | 0.2% | - |

## Most held by `wf-net-sharpe-5y-cap-top-10` (SYNTHETIC scenarios)

2010 distinct rules held over 9000 rule-years; the 10 held most often (years held over all paths; survivor: its rank in `survivors.csv`).

| id | rule | family | years held | share | survivor |
|---|---|---|---:|---:|---:|
| gen_4850 | Heikin-Ashi 3-bar trend · SPY 20d vol below 1y median · vol target 10% · ATR tr… | trend | 33 | 0.4% | - |
| gen_3637 | Volatility-contraction breakout · SPY 20d vol below 1y median · ATR risk 2% · s… | breakout | 32 | 0.4% | - |
| gen_3616 | Volatility-contraction breakout · SPY 20d vol below 1y median · ATR risk 2% · t… | breakout | 29 | 0.3% | - |
| gen_4994 | 3/10 oscillator momentum · SPY 20d vol below 1y median · ATR risk 2% · chandeli… | momentum | 29 | 0.3% | - |
| gen_2563 | RSI(2) dip in uptrend · SPY 20d vol below 1y median · ATR risk 2% · signal flip… | mean reversion | 28 | 0.3% | - |
| gen_4547 | Aroon(25) up over down · SPY 20d vol below 1y median · vol target 10% · profit-… | trend | 28 | 0.3% | - |
| gen_3635 | Volatility-contraction breakout · HYG/IEF above 50d SMA · vol target 20% · prof… | breakout | 27 | 0.3% | - |
| gen_3417 | TSMOM 63d accelerating · SPY 20d vol below 1y median · ATR risk 2% · signal fli… | momentum | 26 | 0.3% | - |
| gen_4060 | SMA 50/200 cross · VIX below VIX3M · vol target 20% · profit-take 15% then trai… | trend | 26 | 0.3% | - |
| gen_4519 | Aroon(25) up over down · no filter · vol target 10% · profit-take 15% then trai… | trend | 26 | 0.3% | - |

## Notes

- These are SYNTHETIC paths drawn from six regimes in random order; four of the six are crashes or shocks, so SPY's numbers here are harsher than history. Compare rows with each other on the same paths, not with real markets.
- The all-rules average is the honest no-skill baseline: a method with skill near 50% picked no better than holding everything, whatever its CAGR.
- Every round-17 setting (seeds, two-year lookback, scores, picks, 10 bps) was fixed before the first run; nothing was tuned on these paths. The round-18 constants (10 bps per side on the rules' own trading, 5-year window, 300% turnover cap) were fixed from first principles before the round-18 run; the paths are round 17's, already seen. Per-path rows are in `walkforward.csv` (`scope` = seed).
- 42 walk-forward methods were tried on the same paths, so the best of them is flattered by the choice; judge the families (six picks each), not the best row.
