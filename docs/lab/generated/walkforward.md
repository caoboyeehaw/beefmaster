# Walk-forward selection of the generated rules on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths; none has been checked on real bars. Unlike `survivors.csv`, `blends.md` and `robust.md`, no pick here uses hindsight: each year's picks read only the years before it on the same path (the two years before it for the round-17 methods; five years or every past year for some round-18 methods). The static survivor rows are the exception, kept as a yardstick: their members were chosen with hindsight on other synthetic paths (`bm-lab generate`).

Command: `bm-lab generate --walk-forward` (1454 s)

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

- Reference: `hold-spy` CAGR median +0% / p10 -4%, Sharpe 0.02, worst DD -87%, 13 blow-ups.
- Reference: `hold-qqq` CAGR median +0% / p10 -4%, Sharpe 0.03, worst DD -88%, 25 blow-ups.
- Reference: `all-rules` CAGR median +2% / p10 +1%, Sharpe 0.00, worst DD -28%, 0 blow-ups.
- Reference: `static-top-10` CAGR median +5% / p10 +4%, Sharpe 0.35, worst DD -31%, 0 blow-ups.
- Reference: `static-50` CAGR median +5% / p10 +3%, Sharpe 0.33, worst DD -28%, 0 blow-ups.
- Consensus rule: `consensus_trend` CAGR median +3% / p10 +2%, Sharpe 0.17, worst DD -32%, 0 blow-ups; beat the all-rules average in 65.9% of held path-years (+1.5 pt a year).
- Consensus rule: `consensus_lev` CAGR median +4% / p10 -3%, Sharpe 0.17, worst DD -82%, 5 blow-ups; beat the all-rules average in 45.9% of held path-years (+4.6 pt a year).
- Consensus rule: `consensus_calls` CAGR median +2% / p10 -1%, Sharpe 0.02, worst DD -56%, 0 blow-ups; beat the all-rules average in 47.4% of held path-years (+0.4 pt a year).
- Consensus rule: `consensus_lev_braked` CAGR median +4% / p10 -1%, Sharpe 0.17, worst DD -75%, 0 blow-ups; beat the all-rules average in 45.9% of held path-years (+3.6 pt a year).
- Consensus rule: `consensus_slow` CAGR median +3% / p10 +0%, Sharpe 0.13, worst DD -53%, 0 blow-ups; beat the all-rules average in 57.6% of held path-years (+1.2 pt a year).
- Best walk-forward method by CAGR p10: `wf-sharpe-exp-family-5` CAGR median +3% / p10 +2%, Sharpe 0.21, worst DD -23%, 0 blow-ups.
- Best walk-forward method by median Sharpe: `wf-sharpe-exp-top-20` CAGR median +3% / p10 +2%, Sharpe 0.22, worst DD -31%, 0 blow-ups.
- Selection skill: 42 of 42 walk-forward methods beat the all-rules average in more than half of the held path-years; their skill runs from 54.2% to 65.6% (median 60.2%). A coin flip over 900 path-years lands within 50% +/- 3.3 points 95% of the time (path-years taken as independent; years on one path are not, so the true band is wider).
- Mean yearly return over the all-rules average, walk-forward methods: +0.3 pt to +1.3 pt (median +0.6 pt); the static gen-top-10, picked with hindsight: +3.5 pt. A skill above 50% with an excess near zero means the picks win slightly more years than they lose but lose more in the years they lose.
- Survivors among the picks: the walk-forward methods put 1% to 7% of their rule-years in the 50 survivors, against 0.8% if rules were drawn at random.
- Against hold SPY, of 42 walk-forward methods: 42 have a higher CAGR p10, 42 a higher median CAGR, 41 a higher median Sharpe, 42 a shallower worst drawdown.
- Against hold QQQ, of 42 walk-forward methods: 42 have a higher CAGR p10, 42 a higher median CAGR, 41 a higher median Sharpe, 42 a shallower worst drawdown.
- Against the static gen-top-10 (hindsight), of 42 walk-forward methods: 0 have a higher CAGR p10, 0 a higher median CAGR, 0 a higher median Sharpe, 21 a shallower worst drawdown.
- Against the all-rules average, of 42 walk-forward methods: 37 have a higher CAGR p10, 42 a higher median CAGR, 42 a higher median Sharpe, 13 a shallower worst drawdown.
- Round 18 (cost-aware scores, longer windows, the turnover cap): 30 of 30 round-18 methods have a higher median Sharpe than the all-rules average at the engine's costs (0.00), 30 of 30 at +10 bps per side on the rules' own trading (all rules -0.07); their skill at +10 bps runs from 56.2% to 66.6% (median 61.4%).
- At +10 bps per side on the rules' own trading: all rules Sharpe -0.07, CAGR median +2%; the static gen-top-10 (hindsight) Sharpe 0.29, CAGR median +5%; the walk-forward methods' Sharpe runs from -0.08 to 0.13 (median 0.02).

## Score families (SYNTHETIC scenarios, 50 paths, held years only)

Each walk-forward family is one score with its six picks (top 1, 5, 10, 20, `family-5`, `decor-8`); the columns give the median over the six picks and, in brackets, the lowest and highest. The reference rows are single methods. "+10 bps" charges every held rule 10 bps per side on its own trading.

| family | round | score | Sharpe | skill | excess | rule turnover / yr | Sharpe +10 bps | skill +10 bps | excess +10 bps |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| `wf-sharpe-*` | 17 | trailing Sharpe | 0.07 (0.04 to 0.11) | 58.2% (54.2% to 61.7%) | +0.5 pt (+0.4 pt to +0.7 pt) | 586% (569% to 656%) | -0.05 (-0.07 to 0.01) | 57.2% (55.4% to 61.7%) | +0.4 pt (+0.2 pt to +0.7 pt) |
| `wf-sharpe-dd-*` | 17 | trailing Sharpe - 2 x max DD | 0.07 (0.02 to 0.11) | 58.5% (54.4% to 61.8%) | +0.4 pt (+0.3 pt to +0.6 pt) | 549% (526% to 593%) | -0.03 (-0.08 to 0.00) | 58.2% (55.7% to 61.4%) | +0.4 pt (+0.2 pt to +0.6 pt) |
| `wf-net-sharpe-*` | 18 | trailing Sharpe net of 10 bps per side on the rule's own turnover | 0.07 (0.04 to 0.11) | 58.4% (54.7% to 61.0%) | +0.5 pt (+0.3 pt to +0.7 pt) | 489% (476% to 519%) | -0.01 (-0.04 to 0.04) | 58.6% (56.2% to 61.2%) | +0.5 pt (+0.3 pt to +0.8 pt) |
| `wf-sharpe-5y-*` | 18 | trailing Sharpe over 5 years | 0.15 (0.08 to 0.18) | 60.3% (56.9% to 62.2%) | +0.8 pt (+0.6 pt to +1.0 pt) | 526% (518% to 596%) | 0.06 (-0.03 to 0.10) | 60.3% (57.8% to 62.9%) | +0.8 pt (+0.6 pt to +1.0 pt) |
| `wf-sharpe-exp-*` | 18 | trailing Sharpe over all past years | 0.19 (0.13 to 0.22) | 61.7% (58.4% to 65.6%) | +1.1 pt (+0.9 pt to +1.3 pt) | 510% (487% to 566%) | 0.10 (0.06 to 0.13) | 61.3% (59.0% to 64.7%) | +1.1 pt (+0.9 pt to +1.3 pt) |
| `wf-sharpe-cap-*` | 18 | trailing Sharpe, rules under 300% turnover a year only | 0.09 (0.06 to 0.10) | 60.4% (56.7% to 61.1%) | +0.6 pt (+0.3 pt to +0.7 pt) | 309% (295% to 333%) | 0.03 (0.01 to 0.05) | 62.4% (58.3% to 63.4%) | +0.9 pt (+0.6 pt to +0.9 pt) |
| `wf-net-sharpe-5y-cap-*` | 18 | trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only | 0.15 (0.13 to 0.17) | 62.3% (61.0% to 64.2%) | +0.9 pt (+0.7 pt to +1.0 pt) | 236% (232% to 251%) | 0.11 (0.08 to 0.13) | 65.5% (63.2% to 66.6%) | +1.2 pt (+1.0 pt to +1.3 pt) |
| `static-top-10` | - | the gen-top-10 survivors, fixed (picked with hindsight on other paths) | 0.35 | 73.1% | +3.5 pt | 604% | 0.29 | 72.9% | +3.5 pt |
| `static-50` | - | all 50 survivors, fixed (picked with hindsight on other paths) | 0.33 | 75.7% | +2.6 pt | 509% | 0.27 | 75.9% | +2.6 pt |
| `all-rules` | - | every rule, equal weight | 0.00 | - | - | 542% | -0.07 | - | - |

## Methods (SYNTHETIC scenarios, 50 paths, held years only)

| method | kind | what it holds | CAGR median | CAGR p10 | Sharpe | worst DD | median DD | blow-ups | turnover / yr | skill | excess | survivor share |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wf-sharpe-top-1` | walk-forward | the best rule by trailing Sharpe, equal weight | +3% | -0% | 0.04 | -70% | -22% | 0 | 1.83 | 54.2% | +0.4 pt | 2% |
| `wf-sharpe-top-5` | walk-forward | the top 5 by trailing Sharpe, equal weight | +3% | +1% | 0.06 | -49% | -18% | 0 | 1.83 | 56.3% | +0.4 pt | 2% |
| `wf-sharpe-top-10` | walk-forward | the top 10 by trailing Sharpe, equal weight | +3% | +1% | 0.08 | -41% | -16% | 0 | 1.80 | 58.3% | +0.6 pt | 2% |
| `wf-sharpe-top-20` | walk-forward | the top 20 by trailing Sharpe, equal weight | +3% | +1% | 0.11 | -31% | -15% | 0 | 1.76 | 61.7% | +0.7 pt | 2% |
| `wf-sharpe-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe, equal weight | +3% | +1% | 0.05 | -26% | -13% | 0 | 1.83 | 58.3% | +0.4 pt | 2% |
| `wf-sharpe-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe, equal weight | +2% | +1% | 0.07 | -24% | -14% | 0 | 1.82 | 58.0% | +0.5 pt | 1% |
| `wf-sharpe-dd-top-1` | walk-forward | the best rule by trailing Sharpe - 2 x max DD, equal weight | +3% | -0% | 0.02 | -69% | -21% | 0 | 1.89 | 54.4% | +0.3 pt | 1% |
| `wf-sharpe-dd-top-5` | walk-forward | the top 5 by trailing Sharpe - 2 x max DD, equal weight | +3% | +1% | 0.05 | -42% | -16% | 0 | 1.83 | 57.4% | +0.4 pt | 2% |
| `wf-sharpe-dd-top-10` | walk-forward | the top 10 by trailing Sharpe - 2 x max DD, equal weight | +3% | +1% | 0.05 | -37% | -15% | 0 | 1.80 | 58.2% | +0.4 pt | 2% |
| `wf-sharpe-dd-top-20` | walk-forward | the top 20 by trailing Sharpe - 2 x max DD, equal weight | +3% | +1% | 0.11 | -28% | -13% | 0 | 1.75 | 61.8% | +0.6 pt | 2% |
| `wf-sharpe-dd-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe - 2 x max DD, equal weight | +3% | +1% | 0.08 | -24% | -12% | 0 | 1.86 | 58.8% | +0.3 pt | 1% |
| `wf-sharpe-dd-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe - 2 x max DD, equal weight | +3% | +1% | 0.11 | -20% | -13% | 0 | 1.83 | 61.0% | +0.5 pt | 1% |
| `wf-net-sharpe-top-1` | walk-forward | the best rule by trailing Sharpe net of 10 bps per side on the rule's own turnover, equal weight | +2% | -0% | 0.07 | -71% | -24% | 0 | 1.83 | 54.7% | +0.4 pt | 2% |
| `wf-net-sharpe-top-5` | walk-forward | the top 5 by trailing Sharpe net of 10 bps per side on the rule's own turnover, equal weight | +3% | +1% | 0.06 | -48% | -18% | 0 | 1.83 | 57.6% | +0.5 pt | 2% |
| `wf-net-sharpe-top-10` | walk-forward | the top 10 by trailing Sharpe net of 10 bps per side on the rule's own turnover, equal weight | +3% | +1% | 0.04 | -41% | -16% | 0 | 1.79 | 60.1% | +0.6 pt | 2% |
| `wf-net-sharpe-top-20` | walk-forward | the top 20 by trailing Sharpe net of 10 bps per side on the rule's own turnover, equal weight | +3% | +1% | 0.11 | -35% | -16% | 0 | 1.76 | 61.0% | +0.7 pt | 2% |
| `wf-net-sharpe-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe net of 10 bps per side on the rule's own turnover, equal weight | +3% | +1% | 0.06 | -27% | -14% | 0 | 1.83 | 57.6% | +0.3 pt | 2% |
| `wf-net-sharpe-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe net of 10 bps per side on the rule's own turnover, equal weight | +3% | +1% | 0.08 | -27% | -15% | 0 | 1.83 | 59.2% | +0.5 pt | 1% |
| `wf-sharpe-5y-top-1` | walk-forward | the best rule by trailing Sharpe over 5 years, equal weight | +3% | +1% | 0.08 | -38% | -21% | 0 | 1.61 | 56.9% | +0.7 pt | 3% |
| `wf-sharpe-5y-top-5` | walk-forward | the top 5 by trailing Sharpe over 5 years, equal weight | +3% | +1% | 0.16 | -34% | -16% | 0 | 1.48 | 60.1% | +0.9 pt | 3% |
| `wf-sharpe-5y-top-10` | walk-forward | the top 10 by trailing Sharpe over 5 years, equal weight | +3% | +1% | 0.16 | -32% | -15% | 0 | 1.39 | 60.4% | +0.9 pt | 3% |
| `wf-sharpe-5y-top-20` | walk-forward | the top 20 by trailing Sharpe over 5 years, equal weight | +3% | +2% | 0.15 | -28% | -14% | 0 | 1.31 | 61.8% | +1.0 pt | 3% |
| `wf-sharpe-5y-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe over 5 years, equal weight | +3% | +1% | 0.18 | -34% | -12% | 0 | 1.46 | 62.2% | +0.8 pt | 2% |
| `wf-sharpe-5y-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe over 5 years, equal weight | +3% | +1% | 0.09 | -24% | -13% | 0 | 1.56 | 59.6% | +0.6 pt | 2% |
| `wf-sharpe-exp-top-1` | walk-forward | the best rule by trailing Sharpe over all past years, equal weight | +3% | +1% | 0.13 | -52% | -23% | 0 | 1.06 | 58.4% | +1.1 pt | 7% |
| `wf-sharpe-exp-top-5` | walk-forward | the top 5 by trailing Sharpe over all past years, equal weight | +3% | +1% | 0.18 | -34% | -16% | 0 | 0.90 | 60.1% | +1.2 pt | 7% |
| `wf-sharpe-exp-top-10` | walk-forward | the top 10 by trailing Sharpe over all past years, equal weight | +3% | +2% | 0.20 | -27% | -15% | 0 | 0.85 | 61.7% | +1.2 pt | 6% |
| `wf-sharpe-exp-top-20` | walk-forward | the top 20 by trailing Sharpe over all past years, equal weight | +3% | +2% | 0.22 | -31% | -14% | 0 | 0.81 | 63.0% | +1.3 pt | 6% |
| `wf-sharpe-exp-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe over all past years, equal weight | +3% | +2% | 0.21 | -23% | -13% | 0 | 0.96 | 65.6% | +1.1 pt | 4% |
| `wf-sharpe-exp-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe over all past years, equal weight | +3% | +1% | 0.17 | -28% | -13% | 0 | 1.19 | 61.7% | +0.9 pt | 3% |
| `wf-sharpe-cap-top-1` | walk-forward | the best rule by trailing Sharpe, rules under 300% turnover a year only, equal weight | +3% | +0% | 0.06 | -69% | -18% | 0 | 1.94 | 56.7% | +0.6 pt | 3% |
| `wf-sharpe-cap-top-5` | walk-forward | the top 5 by trailing Sharpe, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.10 | -47% | -15% | 0 | 1.83 | 60.1% | +0.7 pt | 2% |
| `wf-sharpe-cap-top-10` | walk-forward | the top 10 by trailing Sharpe, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.10 | -42% | -14% | 0 | 1.80 | 60.6% | +0.7 pt | 2% |
| `wf-sharpe-cap-top-20` | walk-forward | the top 20 by trailing Sharpe, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.10 | -31% | -14% | 0 | 1.75 | 60.3% | +0.6 pt | 2% |
| `wf-sharpe-cap-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.08 | -22% | -13% | 0 | 1.83 | 60.9% | +0.3 pt | 2% |
| `wf-sharpe-cap-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.07 | -20% | -13% | 0 | 1.83 | 61.1% | +0.5 pt | 2% |
| `wf-net-sharpe-5y-cap-top-1` | walk-forward | the best rule by trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.15 | -33% | -19% | 0 | 1.61 | 61.0% | +1.0 pt | 5% |
| `wf-net-sharpe-5y-cap-top-5` | walk-forward | the top 5 by trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.15 | -30% | -15% | 0 | 1.42 | 61.7% | +0.9 pt | 3% |
| `wf-net-sharpe-5y-cap-top-10` | walk-forward | the top 10 by trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.15 | -30% | -13% | 0 | 1.36 | 62.6% | +0.9 pt | 3% |
| `wf-net-sharpe-5y-cap-top-20` | walk-forward | the top 20 by trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, equal weight | +3% | +2% | 0.17 | -28% | -12% | 0 | 1.28 | 62.1% | +0.9 pt | 3% |
| `wf-net-sharpe-5y-cap-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.13 | -25% | -12% | 0 | 1.44 | 63.6% | +0.7 pt | 2% |
| `wf-net-sharpe-5y-cap-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.14 | -23% | -11% | 0 | 1.53 | 64.2% | +0.7 pt | 2% |
| `hold-spy` | reference | buy and hold SPY | +0% | -4% | 0.02 | -87% | -69% | 13 | 0.06 | 56.7% | +0.5 pt | n/a |
| `hold-qqq` | reference | buy and hold QQQ | +0% | -4% | 0.03 | -88% | -74% | 25 | 0.06 | 56.9% | +1.2 pt | n/a |
| `consensus_trend` | consensus | the catalog rule `consensus_trend` (panel vote of every QQQ entry x filter pair, no picking) | +3% | +2% | 0.17 | -32% | -19% | 0 | 0.06 | 65.9% | +1.5 pt | n/a |
| `consensus_lev` | consensus | the catalog rule `consensus_lev` (panel vote of every QQQ entry x filter pair, no picking) | +4% | -3% | 0.17 | -82% | -61% | 5 | 0.06 | 45.9% | +4.6 pt | n/a |
| `consensus_calls` | consensus | the catalog rule `consensus_calls` (panel vote of every QQQ entry x filter pair, no picking) | +2% | -1% | 0.02 | -56% | -35% | 0 | 0.06 | 47.4% | +0.4 pt | n/a |
| `consensus_lev_braked` | consensus | the catalog rule `consensus_lev_braked` (panel vote of every QQQ entry x filter pair, no picking) | +4% | -1% | 0.17 | -75% | -53% | 0 | 0.06 | 45.9% | +3.6 pt | n/a |
| `consensus_slow` | consensus | the catalog rule `consensus_slow` (panel vote of every QQQ entry x filter pair, no picking) | +3% | +0% | 0.13 | -53% | -28% | 0 | 0.06 | 57.6% | +1.2 pt | n/a |
| `static-top-10` | static | the gen-top-10 survivors, fixed (picked with hindsight on other paths) | +5% | +4% | 0.35 | -31% | -20% | 0 | 0.10 | 73.1% | +3.5 pt | 100% |
| `static-50` | static | all 50 survivors, fixed (picked with hindsight on other paths) | +5% | +3% | 0.33 | -28% | -14% | 0 | 0.10 | 75.7% | +2.6 pt | 100% |
| `all-rules` | all-rules | every rule, equal weight | +2% | +1% | 0.00 | -28% | -17% | 0 | 0.11 | - | - | 1% |

## At +10 bps per side on the rules' own trading (SYNTHETIC scenarios, 50 paths, held years only)

The same methods and held years; every held asset (rules, SPY, QQQ and the consensus rules alike) also pays 10 bps per side on its own turnover each day, and skill and excess compare with the all-rules average at that cost. Rule turnover is the held rules' own trading per held year, weighted by what each held (median over paths).

| method | rule turnover / yr | CAGR median | CAGR p10 | Sharpe | worst DD | blow-ups | skill | excess |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `wf-sharpe-top-1` | 585% | +2% | -1% | -0.06 | -72% | 0 | 55.4% | +0.3 pt |
| `wf-sharpe-top-5` | 587% | +2% | +0% | -0.07 | -53% | 0 | 56.1% | +0.4 pt |
| `wf-sharpe-top-10` | 569% | +2% | +0% | -0.02 | -45% | 0 | 58.3% | +0.5 pt |
| `wf-sharpe-top-20` | 570% | +2% | +1% | 0.01 | -36% | 0 | 61.7% | +0.7 pt |
| `wf-sharpe-family-5` | 656% | +2% | +0% | -0.06 | -30% | 0 | 57.3% | +0.2 pt |
| `wf-sharpe-decor-8` | 622% | +2% | +1% | -0.05 | -26% | 0 | 57.0% | +0.4 pt |
| `wf-sharpe-dd-top-1` | 564% | +2% | -1% | -0.08 | -71% | 0 | 55.7% | +0.3 pt |
| `wf-sharpe-dd-top-5` | 533% | +2% | +0% | -0.04 | -46% | 0 | 57.2% | +0.4 pt |
| `wf-sharpe-dd-top-10` | 526% | +2% | +0% | -0.05 | -42% | 0 | 57.9% | +0.4 pt |
| `wf-sharpe-dd-top-20` | 535% | +2% | +1% | 0.00 | -32% | 0 | 61.4% | +0.6 pt |
| `wf-sharpe-dd-family-5` | 593% | +2% | +0% | -0.03 | -27% | 0 | 58.4% | +0.2 pt |
| `wf-sharpe-dd-decor-8` | 593% | +2% | +1% | -0.00 | -25% | 0 | 60.6% | +0.5 pt |
| `wf-net-sharpe-top-1` | 492% | +2% | -1% | -0.01 | -73% | 0 | 56.2% | +0.4 pt |
| `wf-net-sharpe-top-5` | 485% | +2% | +0% | -0.02 | -52% | 0 | 57.4% | +0.6 pt |
| `wf-net-sharpe-top-10` | 476% | +2% | +0% | -0.04 | -45% | 0 | 60.6% | +0.7 pt |
| `wf-net-sharpe-top-20` | 480% | +2% | +1% | 0.04 | -40% | 0 | 61.2% | +0.8 pt |
| `wf-net-sharpe-family-5` | 519% | +2% | +0% | -0.04 | -29% | 0 | 57.4% | +0.3 pt |
| `wf-net-sharpe-decor-8` | 511% | +2% | +1% | -0.01 | -29% | 0 | 59.7% | +0.5 pt |
| `wf-sharpe-5y-top-1` | 518% | +2% | +0% | 0.01 | -42% | 0 | 57.8% | +0.7 pt |
| `wf-sharpe-5y-top-5` | 525% | +3% | +1% | 0.10 | -36% | 0 | 60.0% | +0.9 pt |
| `wf-sharpe-5y-top-10` | 525% | +3% | +1% | 0.08 | -34% | 0 | 60.6% | +0.9 pt |
| `wf-sharpe-5y-top-20` | 527% | +3% | +1% | 0.05 | -31% | 0 | 62.9% | +1.0 pt |
| `wf-sharpe-5y-family-5` | 596% | +2% | +0% | 0.07 | -35% | 0 | 61.4% | +0.7 pt |
| `wf-sharpe-5y-decor-8` | 571% | +2% | +1% | -0.03 | -27% | 0 | 58.7% | +0.6 pt |
| `wf-sharpe-exp-top-1` | 487% | +2% | +0% | 0.06 | -53% | 0 | 59.0% | +1.1 pt |
| `wf-sharpe-exp-top-5` | 497% | +3% | +1% | 0.09 | -37% | 0 | 61.1% | +1.2 pt |
| `wf-sharpe-exp-top-10` | 515% | +3% | +1% | 0.10 | -31% | 0 | 61.4% | +1.2 pt |
| `wf-sharpe-exp-top-20` | 505% | +3% | +1% | 0.13 | -34% | 0 | 63.9% | +1.3 pt |
| `wf-sharpe-exp-family-5` | 566% | +3% | +1% | 0.12 | -26% | 0 | 64.7% | +1.0 pt |
| `wf-sharpe-exp-decor-8` | 565% | +3% | +1% | 0.06 | -30% | 0 | 60.7% | +0.9 pt |
| `wf-sharpe-cap-top-1` | 328% | +3% | +0% | 0.02 | -70% | 0 | 58.3% | +0.8 pt |
| `wf-sharpe-cap-top-5` | 311% | +3% | +0% | 0.04 | -50% | 0 | 62.2% | +0.9 pt |
| `wf-sharpe-cap-top-10` | 307% | +3% | +1% | 0.04 | -44% | 0 | 63.4% | +0.9 pt |
| `wf-sharpe-cap-top-20` | 295% | +3% | +1% | 0.05 | -33% | 0 | 61.7% | +0.9 pt |
| `wf-sharpe-cap-family-5` | 333% | +2% | +1% | 0.01 | -24% | 0 | 62.7% | +0.6 pt |
| `wf-sharpe-cap-decor-8` | 307% | +2% | +1% | 0.01 | -23% | 0 | 63.4% | +0.7 pt |
| `wf-net-sharpe-5y-cap-top-1` | 235% | +3% | +1% | 0.12 | -35% | 0 | 63.2% | +1.3 pt |
| `wf-net-sharpe-5y-cap-top-5` | 237% | +3% | +1% | 0.11 | -31% | 0 | 65.0% | +1.2 pt |
| `wf-net-sharpe-5y-cap-top-10` | 234% | +3% | +1% | 0.11 | -31% | 0 | 64.4% | +1.2 pt |
| `wf-net-sharpe-5y-cap-top-20` | 232% | +3% | +1% | 0.13 | -29% | 0 | 66.0% | +1.3 pt |
| `wf-net-sharpe-5y-cap-family-5` | 251% | +3% | +1% | 0.08 | -26% | 0 | 66.4% | +1.0 pt |
| `wf-net-sharpe-5y-cap-decor-8` | 238% | +3% | +1% | 0.09 | -25% | 0 | 66.6% | +1.0 pt |
| `hold-spy` | 0% | +0% | -4% | 0.02 | -87% | 13 | 58.1% | +1.1 pt |
| `hold-qqq` | 0% | +0% | -4% | 0.03 | -88% | 25 | 58.1% | +1.7 pt |
| `consensus_trend` | 272% | +3% | +2% | 0.14 | -32% | 0 | 69.0% | +1.8 pt |
| `consensus_lev` | 1789% | +2% | -4% | 0.10 | -87% | 11 | 43.4% | +3.2 pt |
| `consensus_calls` | 447% | +1% | -1% | -0.02 | -60% | 0 | 47.6% | +0.5 pt |
| `consensus_lev_braked` | 1666% | +2% | -3% | 0.09 | -80% | 5 | 43.8% | +2.3 pt |
| `consensus_slow` | 203% | +3% | -0% | 0.12 | -54% | 0 | 58.8% | +1.6 pt |
| `static-top-10` | 604% | +5% | +3% | 0.29 | -32% | 0 | 72.9% | +3.5 pt |
| `static-50` | 509% | +4% | +3% | 0.27 | -29% | 0 | 75.9% | +2.6 pt |
| `all-rules` | 542% | +2% | +0% | -0.07 | -32% | 0 | - | - |

## Most held by `wf-sharpe-top-10` (SYNTHETIC scenarios)

2808 distinct rules held over 9000 rule-years; the 10 held most often (years held over all paths; survivor: its rank in `survivors.csv`).

| id | rule | family | years held | share | survivor |
|---|---|---|---:|---:|---:|
| gen_1732 | Volatility-contraction breakout · no filter · equal weight · signal flip · SPY … | breakout | 28 | 0.3% | - |
| gen_1736 | Volatility-contraction breakout · VIX below VIX3M · equal weight · time stop · … | breakout | 27 | 0.3% | - |
| gen_1740 | Volatility-contraction breakout · SPY 20d vol below 1y median · equal weight · … | breakout | 25 | 0.3% | - |
| gen_3640 | Volatility-contraction breakout · VIX below VIX3M · equal weight · time stop · … | breakout | 22 | 0.2% | - |
| gen_1741 | Volatility-contraction breakout · SPY 20d vol below 1y median · vol target 20% … | breakout | 18 | 0.2% | - |
| gen_1737 | Volatility-contraction breakout · VIX below VIX3M · vol target 20% · profit-tak… | breakout | 17 | 0.2% | - |
| gen_1739 | Volatility-contraction breakout · HYG/IEF above 50d SMA · ATR risk 2% · signal … | breakout | 17 | 0.2% | - |
| gen_1876 | Sector breadth 6 of 9 above 200d · no filter · equal weight · time stop · QQQ +… | trend | 17 | 0.2% | - |
| gen_2027 | TSMOM 252d · SPY within 10% of 1y high · equal weight · time stop · QQQ + cover… | momentum | 17 | 0.2% | - |
| gen_2109 | SMA 50/200 cross · HYG/IEF above 50d SMA · equal weight · time stop · QQQ + cov… | trend | 17 | 0.2% | - |

## Most held by `wf-sharpe-dd-top-10` (SYNTHETIC scenarios)

2698 distinct rules held over 9000 rule-years; the 10 held most often (years held over all paths; survivor: its rank in `survivors.csv`).

| id | rule | family | years held | share | survivor |
|---|---|---|---:|---:|---:|
| gen_1732 | Volatility-contraction breakout · no filter · equal weight · signal flip · SPY … | breakout | 28 | 0.3% | - |
| gen_1736 | Volatility-contraction breakout · VIX below VIX3M · equal weight · time stop · … | breakout | 28 | 0.3% | - |
| gen_1739 | Volatility-contraction breakout · HYG/IEF above 50d SMA · ATR risk 2% · signal … | breakout | 24 | 0.3% | - |
| gen_1740 | Volatility-contraction breakout · SPY 20d vol below 1y median · equal weight · … | breakout | 24 | 0.3% | - |
| gen_1737 | Volatility-contraction breakout · VIX below VIX3M · vol target 20% · profit-tak… | breakout | 21 | 0.2% | - |
| gen_2109 | SMA 50/200 cross · HYG/IEF above 50d SMA · equal weight · time stop · QQQ + cov… | trend | 21 | 0.2% | - |
| gen_2562 | RSI(2) dip in uptrend · SPY 20d vol below 1y median · vol target 10% · drawdown… | mean reversion | 21 | 0.2% | - |
| gen_3640 | Volatility-contraction breakout · VIX below VIX3M · equal weight · time stop · … | breakout | 21 | 0.2% | - |
| gen_1741 | Volatility-contraction breakout · SPY 20d vol below 1y median · vol target 20% … | breakout | 19 | 0.2% | - |
| gen_2027 | TSMOM 252d · SPY within 10% of 1y high · equal weight · time stop · QQQ + cover… | momentum | 18 | 0.2% | - |

## Most held by `wf-net-sharpe-5y-cap-top-10` (SYNTHETIC scenarios)

1923 distinct rules held over 9000 rule-years; the 10 held most often (years held over all paths; survivor: its rank in `survivors.csv`).

| id | rule | family | years held | share | survivor |
|---|---|---|---:|---:|---:|
| gen_3637 | Volatility-contraction breakout · SPY 20d vol below 1y median · ATR risk 2% · s… | breakout | 33 | 0.4% | - |
| gen_3635 | Volatility-contraction breakout · HYG/IEF above 50d SMA · vol target 20% · prof… | breakout | 32 | 0.4% | - |
| gen_4850 | Heikin-Ashi 3-bar trend · SPY 20d vol below 1y median · vol target 10% · ATR tr… | trend | 32 | 0.4% | - |
| gen_4994 | 3/10 oscillator momentum · SPY 20d vol below 1y median · ATR risk 2% · chandeli… | momentum | 31 | 0.3% | - |
| gen_2563 | RSI(2) dip in uptrend · SPY 20d vol below 1y median · ATR risk 2% · signal flip… | mean reversion | 29 | 0.3% | - |
| gen_3616 | Volatility-contraction breakout · SPY 20d vol below 1y median · ATR risk 2% · t… | breakout | 29 | 0.3% | - |
| gen_4060 | SMA 50/200 cross · VIX below VIX3M · vol target 20% · profit-take 15% then trai… | trend | 29 | 0.3% | - |
| gen_2191 | 52-week high breakout · SPY above 200d SMA · equal weight · time stop · QQQ + c… | breakout | 28 | 0.3% | - |
| gen_2562 | RSI(2) dip in uptrend · SPY 20d vol below 1y median · vol target 10% · drawdown… | mean reversion | 28 | 0.3% | - |
| gen_4547 | Aroon(25) up over down · SPY 20d vol below 1y median · vol target 10% · profit-… | trend | 27 | 0.3% | - |

## Notes

- These are SYNTHETIC paths drawn from six regimes in random order; four of the six are crashes or shocks, so SPY's numbers here are harsher than history. Compare rows with each other on the same paths, not with real markets.
- The all-rules average is the honest no-skill baseline: a method with skill near 50% picked no better than holding everything, whatever its CAGR.
- Every round-17 setting (seeds, two-year lookback, scores, picks, 10 bps) was fixed before the first run; nothing was tuned on these paths. The round-18 constants (10 bps per side on the rules' own trading, 5-year window, 300% turnover cap) were fixed from first principles before the round-18 run; the paths are round 17's, already seen. Per-path rows are in `walkforward.csv` (`scope` = seed).
- 42 walk-forward methods were tried on the same paths, so the best of them is flattered by the choice; judge the families (six picks each), not the best row.
