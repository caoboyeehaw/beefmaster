# Walk-forward selection of the generated rules on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths; none has been checked on real bars. Unlike `survivors.csv`, `blends.md` and `robust.md`, no pick here uses hindsight: each year's picks read only the years before it on the same path (the two years before it for the round-17 methods; five years or every past year for some round-18 methods). The static survivor rows are the exception, kept as a yardstick: their members were chosen with hindsight on other synthetic paths (`bm-lab generate`).

Command: `bm-lab generate --walk-forward` (1911 s)

## Setup (SYNTHETIC scenarios, fixed before the first run)

- **Paths**: 50 chained-regime paths, seeds 7001-7050 (`chained_regimes`, the generator of `robust.md`; 20 years of regimes after the warm-up). No earlier run used these seeds (`generate` uses 1 and up and 1001 and up, `--robust` 5001-5050).
- **Rules**: all 7228 rules of the first generator (`gen_0001` to `gen_7228`, the first 7228 of `bm_backtest::generated_specs`, the rules `bm-lab generate` screened), no reduction; each runs once over each whole path (from the first trading bar, as in `robust.md`) and its daily returns are kept in memory. A rule whose run fails on a path is never picked or averaged there (0 failed runs).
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
- Reference: `all-rules` CAGR median +3% / p10 +1%, Sharpe 0.06, worst DD -24%, 0 blow-ups.
- Reference: `static-top-10` CAGR median +6% / p10 +4%, Sharpe 0.36, worst DD -30%, 0 blow-ups.
- Reference: `static-50` CAGR median +5% / p10 +4%, Sharpe 0.34, worst DD -28%, 0 blow-ups.
- Consensus rule: `consensus_trend` CAGR median +4% / p10 +2%, Sharpe 0.16, worst DD -30%, 0 blow-ups; beat the all-rules average in 59.4% of held path-years (+1.2 pt a year).
- Consensus rule: `consensus_lev` CAGR median +4% / p10 -2%, Sharpe 0.17, worst DD -83%, 4 blow-ups; beat the all-rules average in 44.4% of held path-years (+4.5 pt a year).
- Consensus rule: `consensus_calls` CAGR median +2% / p10 -1%, Sharpe 0.04, worst DD -56%, 0 blow-ups; beat the all-rules average in 45.9% of held path-years (+0.2 pt a year).
- Consensus rule: `consensus_lev_braked` CAGR median +4% / p10 -1%, Sharpe 0.18, worst DD -77%, 1 blow-ups; beat the all-rules average in 44.9% of held path-years (+3.3 pt a year).
- Consensus rule: `consensus_slow` CAGR median +3% / p10 +0%, Sharpe 0.13, worst DD -57%, 0 blow-ups; beat the all-rules average in 55.8% of held path-years (+0.8 pt a year).
- Best walk-forward method by CAGR p10: `wf-shrunk60-5y-cap-pool-30` CAGR median +4% / p10 +2%, Sharpe 0.23, worst DD -23%, 0 blow-ups.
- Best walk-forward method by median Sharpe: `wf-combo-5y-cap-pool-30` CAGR median +4% / p10 +2%, Sharpe 0.23, worst DD -19%, 0 blow-ups.
- Selection skill: 50 of 51 walk-forward methods beat the all-rules average in more than half of the held path-years; their skill runs from 44.6% to 66.1% (median 57.4%). A coin flip over 900 path-years lands within 50% +/- 3.3 points 95% of the time (path-years taken as independent; years on one path are not, so the true band is wider).
- Mean yearly return over the all-rules average, walk-forward methods: -0.1 pt to +1.0 pt (median +0.4 pt); the static gen-top-10, picked with hindsight: +3.5 pt. A skill above 50% with an excess near zero means the picks win slightly more years than they lose but lose more in the years they lose.
- Survivors among the picks: the walk-forward methods put 0% to 4% of their rule-years in the 50 survivors, against 0.7% if rules were drawn at random.
- Against hold SPY, of 51 walk-forward methods: 51 have a higher CAGR p10, 51 a higher median CAGR, 51 a higher median Sharpe, 51 a shallower worst drawdown.
- Against hold QQQ, of 51 walk-forward methods: 51 have a higher CAGR p10, 51 a higher median CAGR, 51 a higher median Sharpe, 51 a shallower worst drawdown.
- Against the static gen-top-10 (hindsight), of 51 walk-forward methods: 0 have a higher CAGR p10, 0 a higher median CAGR, 0 a higher median Sharpe, 23 a shallower worst drawdown.
- Against the all-rules average, of 51 walk-forward methods: 40 have a higher CAGR p10, 44 a higher median CAGR, 50 a higher median Sharpe, 10 a shallower worst drawdown.
- Round 18 (cost-aware scores, longer windows, the turnover cap): 30 of 30 round-18 methods have a higher median Sharpe than the all-rules average at the engine's costs (0.06), 30 of 30 at +10 bps per side on the rules' own trading (all rules -0.02); their skill at +10 bps runs from 55.2% to 62.3% (median 58.1%).
- At +10 bps per side on the rules' own trading: all rules Sharpe -0.02, CAGR median +2%; the static gen-top-10 (hindsight) Sharpe 0.30, CAGR median +5%; the walk-forward methods' Sharpe runs from -0.02 to 0.19 (median 0.06).

## Score families (SYNTHETIC scenarios, 50 paths, held years only)

Each walk-forward family is one score with its six picks (top 1, 5, 10, 20, `family-5`, `decor-8`); the columns give the median over the six picks and, in brackets, the lowest and highest. The round-23, round-24 and round-25 pools and the reference rows are single methods. "+10 bps" charges every held rule 10 bps per side on its own trading.

| family | round | score | Sharpe | skill | excess | rule turnover / yr | Sharpe +10 bps | skill +10 bps | excess +10 bps |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| `wf-sharpe-*` | 17 | trailing Sharpe | 0.11 (0.08 to 0.14) | 55.8% (54.8% to 57.8%) | +0.3 pt (+0.1 pt to +0.6 pt) | 596% (579% to 651%) | 0.02 (-0.02 to 0.07) | 55.6% (52.7% to 57.0%) | +0.2 pt (-0.1 pt to +0.5 pt) |
| `wf-sharpe-dd-*` | 17 | trailing Sharpe - 2 x max DD | 0.12 (0.11 to 0.13) | 56.6% (56.3% to 57.6%) | +0.2 pt (+0.1 pt to +0.4 pt) | 549% (535% to 600%) | 0.02 (-0.01 to 0.04) | 56.2% (55.1% to 56.9%) | +0.2 pt (+0.0 pt to +0.3 pt) |
| `wf-net-sharpe-*` | 18 | trailing Sharpe net of 10 bps per side on the rule's own turnover | 0.14 (0.10 to 0.15) | 56.4% (55.7% to 57.8%) | +0.4 pt (+0.2 pt to +0.7 pt) | 510% (487% to 528%) | 0.05 (0.01 to 0.08) | 56.4% (55.9% to 58.2%) | +0.4 pt (+0.1 pt to +0.7 pt) |
| `wf-sharpe-5y-*` | 18 | trailing Sharpe over 5 years | 0.12 (0.10 to 0.16) | 57.0% (56.1% to 57.9%) | +0.5 pt (+0.2 pt to +0.5 pt) | 526% (500% to 617%) | 0.02 (0.00 to 0.07) | 56.6% (55.2% to 57.1%) | +0.4 pt (+0.2 pt to +0.5 pt) |
| `wf-sharpe-exp-*` | 18 | trailing Sharpe over all past years | 0.18 (0.14 to 0.21) | 58.5% (55.8% to 61.7%) | +0.8 pt (+0.4 pt to +1.0 pt) | 538% (476% to 604%) | 0.09 (0.05 to 0.12) | 57.9% (55.3% to 60.9%) | +0.7 pt (+0.4 pt to +1.0 pt) |
| `wf-sharpe-cap-*` | 18 | trailing Sharpe, rules under 300% turnover a year only | 0.12 (0.10 to 0.16) | 57.4% (55.8% to 58.7%) | +0.3 pt (+0.1 pt to +0.5 pt) | 304% (293% to 321%) | 0.06 (0.04 to 0.11) | 59.4% (58.0% to 60.9%) | +0.5 pt (+0.3 pt to +0.7 pt) |
| `wf-net-sharpe-5y-cap-*` | 18 | trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only | 0.13 (0.10 to 0.18) | 58.5% (57.8% to 59.4%) | +0.4 pt (+0.1 pt to +0.5 pt) | 228% (219% to 250%) | 0.09 (0.06 to 0.13) | 61.4% (59.6% to 62.3%) | +0.7 pt (+0.4 pt to +0.8 pt) |
| `wf-net-sharpe-pool-30` | 23 | trailing Sharpe net of 10 bps per side on the rule's own turnover, a pool of the top 30 | 0.13 | 56.4% | +0.3 pt | 519% | 0.06 | 57.4% | +0.3 pt |
| `wf-net-sharpe-5y-cap-pool-30` | 23 | trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, a pool of the top 30 | 0.19 | 58.8% | +0.5 pt | 211% | 0.15 | 61.3% | +0.8 pt |
| `wf-persist-5y-cap-pool-30` | 24 | median rank by each single year's Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only (lower is better), a pool of the top 30 | 0.17 | 59.7% | +0.5 pt | 226% | 0.13 | 62.8% | +0.8 pt |
| `wf-shrunk-5y-cap-pool-30` | 24 | trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, shrunk toward the eligible rules' mean by d / (d + 20), d the days the rule traded on, a pool of the top 30 | 0.23 | 65.4% | +0.9 pt | 264% | 0.18 | 68.8% | +1.1 pt |
| `wf-net-sharpe-exp-cap-pool-30` | 24 | trailing Sharpe net of 10 bps per side on the rule's own turnover over all past years, rules under 300% turnover a year only, a pool of the top 30 | 0.21 | 61.3% | +0.7 pt | 196% | 0.17 | 65.0% | +1.0 pt |
| `wf-net-sharpe-5y-cap-pool-60` | 24 | trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, a pool of the top 60 | 0.15 | 60.6% | +0.4 pt | 209% | 0.11 | 63.6% | +0.8 pt |
| `wf-growth-5y-cap-pool-30` | 24 | trailing CAGR net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, and a max drawdown under 35% over the window, a pool of the top 30 | 0.04 | 44.6% | -0.1 pt | 162% | 0.02 | 48.8% | +0.3 pt |
| `wf-combo-5y-cap-pool-30` | 25 | the mean of its ranks by `shrunk-5y-cap` and `net-sharpe-exp-cap` (each net of 10 bps per side on the rule's own turnover, rules under 300% turnover a year over each window only; lower is better), a pool of the top 30 | 0.23 | 66.1% | +0.9 pt | 219% | 0.19 | 69.2% | +1.2 pt |
| `wf-shrunk60-5y-cap-pool-30` | 25 | trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, shrunk toward the eligible rules' mean by d / (d + 60), d the days the rule traded on, a pool of the top 30 | 0.23 | 66.1% | +1.0 pt | 274% | 0.18 | 69.4% | +1.2 pt |
| `static-top-10` | - | the gen-top-10 survivors, fixed (picked with hindsight on other paths) | 0.36 | 71.3% | +3.5 pt | 542% | 0.30 | 71.3% | +3.4 pt |
| `static-50` | - | all 50 survivors, fixed (picked with hindsight on other paths) | 0.34 | 73.0% | +2.6 pt | 565% | 0.27 | 72.6% | +2.5 pt |
| `all-rules` | - | every rule, equal weight | 0.06 | - | - | 508% | -0.02 | - | - |

## Round 23: the pool without hindsight (SYNTHETIC scenarios, 50 paths, held years only)

Does the survivor pool idea survive when the pool is picked from the past only? Each year from the third, the top 30 rules by a cost-aware trailing score are held at equal weight for the year, against the static survivors (picked with hindsight on other synthetic paths), every rule, and SPY. "+10 bps" charges every held rule 10 bps per side on its own trading.

| method | Sharpe | CAGR median / p10 | worst DD | skill | excess / yr | rule turnover / yr | survivors held | Sharpe +10 bps | CAGR +10 bps | skill +10 bps |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wf-net-sharpe-pool-30` | 0.13 | +3% / +1% | -38% | 56.4% | +0.3 pt | 519% | 1% | 0.06 | +2% | 57.4% |
| `wf-net-sharpe-5y-cap-pool-30` | 0.19 | +3% / +2% | -25% | 58.8% | +0.5 pt | 211% | 2% | 0.15 | +3% | 61.3% |
| `static-50` | 0.34 | +5% / +4% | -28% | 73.0% | +2.6 pt | 565% | 100% | 0.27 | +5% | 72.6% |
| `static-top-10` | 0.36 | +6% / +4% | -30% | 71.3% | +3.5 pt | 542% | 100% | 0.30 | +5% | 71.3% |
| `all-rules` | 0.06 | +3% / +1% | -24% | - | - | 508% | 1% | -0.02 | +2% | - |
| `hold-spy` | 0.02 | -0% / -4% | -87% | 55.4% | +0.1 pt | 0% | n/a | 0.02 | -0% | 56.3% |

Skill and excess are against the all-rules average at the same cost. "Survivors held" is the share of held rule-years in the 50 survivors. The static rows hold rules picked with hindsight; the pools do not.

## Round 24: better pools without hindsight (SYNTHETIC scenarios, 50 paths, held years only)

Round 23's pool picked from the past (`wf-net-sharpe-5y-cap-pool-30`) kept little of the static survivor pool's Sharpe. Does a better no-hindsight selection close the gap? Five pools, declared before the first run (the constants were fixed from first principles, not tuned), each held at equal weight, refit at the start of every held year, at the same costs as the round-23 pools, and each only from rules under 300% turnover a year over its window:

- `persist`: each of the trailing 5 single years, every rule is ranked by that year's Sharpe net of 10 bps per side; the score is a rule's median rank (lower is better; ties to the lower mean rank). It favours rules that were good every year over one great year. Top 30.
- `shrunk`: the trailing 5-year net Sharpe s, moved toward the mean m of the eligible rules: m + (s - m) x d / (d + 20), d the days in the window the rule traded on. Every window has the same length, so a shrink by window length alone could not change the ranking; by trading days it discounts a Sharpe earned on a few bets. Top 30. (A rule whose trades the engine does not record as share turnover, such as the option-leg rules, has d = 0 and scores the mean.)
- `net-sharpe-exp-cap`: the net Sharpe over every past year of the path. Top 30.
- `net-sharpe-5y-cap-pool-60`: round 23's score with a pool of 60, to test pool size without hindsight.
- `growth`: the trailing 5-year net CAGR, among rules whose net max drawdown over the window is under 35%. Top 30, for growth.

| method | Sharpe | Sharpe +10 bps | gap closed | CAGR median / p10 | CAGR +10 bps | worst DD | worst DD +10 bps | rule turnover / yr | survivors held |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wf-persist-5y-cap-pool-30` | 0.17 | 0.13 | -10% | +3% / +2% | +3% | -23% | -23% | 226% | 2% |
| `wf-shrunk-5y-cap-pool-30` | 0.23 | 0.18 | 27% | +3% / +2% | +3% | -21% | -22% | 264% | 3% |
| `wf-net-sharpe-exp-cap-pool-30` | 0.21 | 0.17 | 11% | +3% / +1% | +3% | -22% | -22% | 196% | 3% |
| `wf-net-sharpe-5y-cap-pool-60` | 0.15 | 0.11 | -25% | +3% / +2% | +3% | -23% | -24% | 209% | 2% |
| `wf-growth-5y-cap-pool-30` | 0.04 | 0.02 | -100% | +2% / +0% | +2% | -49% | -51% | 162% | 1% |
| `wf-net-sharpe-pool-30` | 0.13 | 0.06 | - | +3% / +1% | +2% | -38% | -39% | 519% | 1% |
| `wf-net-sharpe-5y-cap-pool-30` | 0.19 | 0.15 | - | +3% / +2% | +3% | -25% | -26% | 211% | 2% |
| `static-50` | 0.34 | 0.27 | - | +5% / +4% | +5% | -28% | -30% | 565% | 100% |
| `static-top-10` | 0.36 | 0.30 | - | +6% / +4% | +5% | -30% | -31% | 542% | 100% |
| `all-rules` | 0.06 | -0.02 | - | +3% / +1% | +2% | -24% | -26% | 508% | 1% |
| `hold-spy` | 0.02 | 0.02 | - | -0% / -4% | -0% | -87% | -87% | 0% | n/a |

Sharpe is the median over paths of the held years' Sharpe over cash; "+10 bps" charges every held rule 10 bps per side on its own trading. "Gap closed" is (pool - `wf-net-sharpe-5y-cap-pool-30`) / (`static-50` - `wf-net-sharpe-5y-cap-pool-30`) in median Sharpe at the engine's costs: 0% is no better than round 23, 100% matches the static survivors picked with hindsight. "Survivors held" is the share of held rule-years in the 50 survivors. Five pools were tried on the same paths, so the best of them is flattered by the choice.

## Round 25: follow-up pools (SYNTHETIC scenarios, 50 paths, held years only)

Two pools chosen **after** seeing round 24 on these same paths, so their rows here are flattered by that choice; the honest test is the fresh run (`bm-lab generate --walk-forward --fresh`, `walkforward_fresh.md`). Both are pools of the top 30, net of 10 bps per side, under 300% turnover a year, refit yearly; the constants were fixed before the first run:

- `combo-5y-cap`: each rule's rank (0 = best) under `shrunk-5y-cap` and under `net-sharpe-exp-cap`, averaged; only rules ranked by both; ties to the better `shrunk-5y-cap` rank.
- `shrunk60-5y-cap`: `shrunk` with d / (d + 60) instead of d / (d + 20), to show how sensitive round 24's best pool is to the shrink strength.

| method | Sharpe | Sharpe +10 bps | CAGR median / p10 | CAGR +10 bps | worst DD | worst DD +10 bps | rule turnover / yr | survivors held |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `wf-combo-5y-cap-pool-30` | 0.23 | 0.19 | +4% / +2% | +3% | -19% | -20% | 219% | 4% |
| `wf-shrunk60-5y-cap-pool-30` | 0.23 | 0.18 | +4% / +2% | +3% | -23% | -24% | 274% | 4% |
| `wf-shrunk-5y-cap-pool-30` | 0.23 | 0.18 | +3% / +2% | +3% | -21% | -22% | 264% | 3% |
| `wf-net-sharpe-exp-cap-pool-30` | 0.21 | 0.17 | +3% / +1% | +3% | -22% | -22% | 196% | 3% |
| `wf-net-sharpe-5y-cap-pool-30` | 0.19 | 0.15 | +3% / +2% | +3% | -25% | -26% | 211% | 2% |
| `static-50` | 0.34 | 0.27 | +5% / +4% | +5% | -28% | -30% | 565% | 100% |
| `all-rules` | 0.06 | -0.02 | +3% / +1% | +2% | -24% | -26% | 508% | 1% |
| `hold-spy` | 0.02 | 0.02 | -0% / -4% | -0% | -87% | -87% | 0% | n/a |

Sharpe is the median over paths of the held years' Sharpe over cash; "+10 bps" charges every held rule 10 bps per side on its own trading.

## Methods (SYNTHETIC scenarios, 50 paths, held years only)

| method | kind | what it holds | CAGR median | CAGR p10 | Sharpe | worst DD | median DD | blow-ups | turnover / yr | skill | excess | survivor share |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wf-sharpe-top-1` | walk-forward | the best rule by trailing Sharpe, equal weight | +3% | +1% | 0.13 | -44% | -24% | 0 | 1.94 | 55.6% | +0.6 pt | 1% |
| `wf-sharpe-top-5` | walk-forward | the top 5 by trailing Sharpe, equal weight | +3% | +1% | 0.10 | -33% | -18% | 0 | 1.81 | 56.1% | +0.4 pt | 1% |
| `wf-sharpe-top-10` | walk-forward | the top 10 by trailing Sharpe, equal weight | +3% | +1% | 0.14 | -31% | -17% | 0 | 1.80 | 57.8% | +0.4 pt | 1% |
| `wf-sharpe-top-20` | walk-forward | the top 20 by trailing Sharpe, equal weight | +3% | +1% | 0.12 | -33% | -18% | 0 | 1.76 | 57.1% | +0.3 pt | 1% |
| `wf-sharpe-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe, equal weight | +3% | +1% | 0.08 | -27% | -13% | 0 | 1.84 | 55.4% | +0.1 pt | 1% |
| `wf-sharpe-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe, equal weight | +3% | +1% | 0.10 | -32% | -16% | 0 | 1.83 | 54.8% | +0.1 pt | 0% |
| `wf-sharpe-dd-top-1` | walk-forward | the best rule by trailing Sharpe - 2 x max DD, equal weight | +3% | +0% | 0.11 | -51% | -22% | 0 | 1.89 | 56.3% | +0.4 pt | 1% |
| `wf-sharpe-dd-top-5` | walk-forward | the top 5 by trailing Sharpe - 2 x max DD, equal weight | +3% | +1% | 0.11 | -29% | -16% | 0 | 1.81 | 57.0% | +0.2 pt | 1% |
| `wf-sharpe-dd-top-10` | walk-forward | the top 10 by trailing Sharpe - 2 x max DD, equal weight | +3% | +1% | 0.13 | -29% | -14% | 0 | 1.79 | 56.4% | +0.2 pt | 1% |
| `wf-sharpe-dd-top-20` | walk-forward | the top 20 by trailing Sharpe - 2 x max DD, equal weight | +3% | +1% | 0.12 | -25% | -13% | 0 | 1.76 | 56.7% | +0.2 pt | 1% |
| `wf-sharpe-dd-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe - 2 x max DD, equal weight | +3% | +1% | 0.13 | -32% | -12% | 0 | 1.83 | 56.3% | +0.1 pt | 1% |
| `wf-sharpe-dd-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe - 2 x max DD, equal weight | +3% | +1% | 0.11 | -27% | -13% | 0 | 1.83 | 57.6% | +0.2 pt | 0% |
| `wf-net-sharpe-top-1` | walk-forward | the best rule by trailing Sharpe net of 10 bps per side on the rule's own turnover, equal weight | +3% | +1% | 0.15 | -44% | -26% | 0 | 1.89 | 55.7% | +0.7 pt | 1% |
| `wf-net-sharpe-top-5` | walk-forward | the top 5 by trailing Sharpe net of 10 bps per side on the rule's own turnover, equal weight | +3% | +1% | 0.15 | -34% | -20% | 0 | 1.81 | 56.1% | +0.4 pt | 1% |
| `wf-net-sharpe-top-10` | walk-forward | the top 10 by trailing Sharpe net of 10 bps per side on the rule's own turnover, equal weight | +3% | +1% | 0.15 | -34% | -18% | 0 | 1.80 | 57.8% | +0.4 pt | 1% |
| `wf-net-sharpe-top-20` | walk-forward | the top 20 by trailing Sharpe net of 10 bps per side on the rule's own turnover, equal weight | +3% | +1% | 0.13 | -32% | -17% | 0 | 1.76 | 55.9% | +0.3 pt | 1% |
| `wf-net-sharpe-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe net of 10 bps per side on the rule's own turnover, equal weight | +3% | +1% | 0.10 | -31% | -13% | 0 | 1.83 | 57.2% | +0.2 pt | 1% |
| `wf-net-sharpe-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe net of 10 bps per side on the rule's own turnover, equal weight | +3% | +1% | 0.12 | -33% | -16% | 0 | 1.83 | 56.8% | +0.2 pt | 1% |
| `wf-sharpe-5y-top-1` | walk-forward | the best rule by trailing Sharpe over 5 years, equal weight | +3% | +1% | 0.12 | -54% | -21% | 0 | 1.61 | 56.1% | +0.4 pt | 2% |
| `wf-sharpe-5y-top-5` | walk-forward | the top 5 by trailing Sharpe over 5 years, equal weight | +3% | +1% | 0.10 | -50% | -16% | 0 | 1.46 | 57.4% | +0.5 pt | 2% |
| `wf-sharpe-5y-top-10` | walk-forward | the top 10 by trailing Sharpe over 5 years, equal weight | +3% | +2% | 0.11 | -45% | -15% | 0 | 1.40 | 56.4% | +0.5 pt | 2% |
| `wf-sharpe-5y-top-20` | walk-forward | the top 20 by trailing Sharpe over 5 years, equal weight | +3% | +2% | 0.16 | -33% | -14% | 0 | 1.32 | 57.9% | +0.5 pt | 2% |
| `wf-sharpe-5y-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe over 5 years, equal weight | +3% | +2% | 0.12 | -32% | -13% | 0 | 1.51 | 57.9% | +0.3 pt | 1% |
| `wf-sharpe-5y-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe over 5 years, equal weight | +3% | +2% | 0.12 | -21% | -13% | 0 | 1.58 | 56.6% | +0.2 pt | 1% |
| `wf-sharpe-exp-top-1` | walk-forward | the best rule by trailing Sharpe over all past years, equal weight | +3% | +1% | 0.14 | -44% | -24% | 0 | 1.06 | 55.8% | +1.0 pt | 4% |
| `wf-sharpe-exp-top-5` | walk-forward | the top 5 by trailing Sharpe over all past years, equal weight | +3% | +2% | 0.20 | -36% | -17% | 0 | 0.96 | 57.0% | +0.8 pt | 4% |
| `wf-sharpe-exp-top-10` | walk-forward | the top 10 by trailing Sharpe over all past years, equal weight | +3% | +1% | 0.19 | -30% | -15% | 0 | 0.88 | 57.8% | +0.8 pt | 4% |
| `wf-sharpe-exp-top-20` | walk-forward | the top 20 by trailing Sharpe over all past years, equal weight | +3% | +2% | 0.21 | -27% | -14% | 0 | 0.83 | 59.4% | +0.8 pt | 4% |
| `wf-sharpe-exp-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe over all past years, equal weight | +3% | +2% | 0.14 | -28% | -13% | 0 | 1.00 | 61.7% | +0.6 pt | 3% |
| `wf-sharpe-exp-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe over all past years, equal weight | +3% | +1% | 0.17 | -26% | -13% | 0 | 1.21 | 59.2% | +0.4 pt | 2% |
| `wf-sharpe-cap-top-1` | walk-forward | the best rule by trailing Sharpe, rules under 300% turnover a year only, equal weight | +3% | +0% | 0.16 | -39% | -22% | 0 | 1.94 | 58.2% | +0.5 pt | 1% |
| `wf-sharpe-cap-top-5` | walk-forward | the top 5 by trailing Sharpe, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.11 | -31% | -16% | 0 | 1.81 | 58.7% | +0.3 pt | 1% |
| `wf-sharpe-cap-top-10` | walk-forward | the top 10 by trailing Sharpe, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.14 | -35% | -14% | 0 | 1.79 | 55.8% | +0.3 pt | 1% |
| `wf-sharpe-cap-top-20` | walk-forward | the top 20 by trailing Sharpe, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.15 | -34% | -13% | 0 | 1.76 | 56.7% | +0.3 pt | 1% |
| `wf-sharpe-cap-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.10 | -23% | -12% | 0 | 1.83 | 56.0% | +0.1 pt | 1% |
| `wf-sharpe-cap-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.11 | -27% | -13% | 0 | 1.83 | 58.6% | +0.2 pt | 1% |
| `wf-net-sharpe-5y-cap-top-1` | walk-forward | the best rule by trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.10 | -38% | -20% | 0 | 1.61 | 57.8% | +0.4 pt | 2% |
| `wf-net-sharpe-5y-cap-top-5` | walk-forward | the top 5 by trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.15 | -33% | -12% | 0 | 1.44 | 59.2% | +0.5 pt | 2% |
| `wf-net-sharpe-5y-cap-top-10` | walk-forward | the top 10 by trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.15 | -25% | -12% | 0 | 1.37 | 58.9% | +0.5 pt | 2% |
| `wf-net-sharpe-5y-cap-top-20` | walk-forward | the top 20 by trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.18 | -25% | -12% | 0 | 1.29 | 59.4% | +0.5 pt | 2% |
| `wf-net-sharpe-5y-cap-family-5` | walk-forward | the best of each entry family (at most 5) by trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.11 | -24% | -11% | 0 | 1.49 | 58.1% | +0.1 pt | 1% |
| `wf-net-sharpe-5y-cap-decor-8` | walk-forward | decorrelated 8 from the top 40 by trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, equal weight | +3% | +2% | 0.11 | -23% | -11% | 0 | 1.56 | 57.9% | +0.2 pt | 1% |
| `wf-net-sharpe-pool-30` | walk-forward | a pool of the top 30 by trailing Sharpe net of 10 bps per side on the rule's own turnover, equal weight | +3% | +1% | 0.13 | -38% | -18% | 0 | 1.75 | 56.4% | +0.3 pt | 1% |
| `wf-net-sharpe-5y-cap-pool-30` | walk-forward | a pool of the top 30 by trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, equal weight | +3% | +2% | 0.19 | -25% | -12% | 0 | 1.25 | 58.8% | +0.5 pt | 2% |
| `wf-persist-5y-cap-pool-30` | walk-forward | a pool of the top 30 by median rank by each single year's Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only (lower is better), equal weight | +3% | +2% | 0.17 | -23% | -14% | 0 | 1.20 | 59.7% | +0.5 pt | 2% |
| `wf-shrunk-5y-cap-pool-30` | walk-forward | a pool of the top 30 by trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, shrunk toward the eligible rules' mean by d / (d + 20), d the days the rule traded on, equal weight | +3% | +2% | 0.23 | -21% | -10% | 0 | 1.18 | 65.4% | +0.9 pt | 3% |
| `wf-net-sharpe-exp-cap-pool-30` | walk-forward | a pool of the top 30 by trailing Sharpe net of 10 bps per side on the rule's own turnover over all past years, rules under 300% turnover a year only, equal weight | +3% | +1% | 0.21 | -22% | -11% | 0 | 0.74 | 61.3% | +0.7 pt | 3% |
| `wf-net-sharpe-5y-cap-pool-60` | walk-forward | a pool of the top 60 by trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, equal weight | +3% | +2% | 0.15 | -23% | -12% | 0 | 1.15 | 60.6% | +0.4 pt | 2% |
| `wf-growth-5y-cap-pool-30` | walk-forward | a pool of the top 30 by trailing CAGR net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, and a max drawdown under 35% over the window, equal weight | +2% | +0% | 0.04 | -49% | -27% | 0 | 1.17 | 44.6% | -0.1 pt | 1% |
| `wf-combo-5y-cap-pool-30` | walk-forward | a pool of the top 30 by the mean of its ranks by `shrunk-5y-cap` and `net-sharpe-exp-cap` (each net of 10 bps per side on the rule's own turnover, rules under 300% turnover a year over each window only; lower is better), equal weight | +4% | +2% | 0.23 | -19% | -11% | 0 | 0.97 | 66.1% | +0.9 pt | 4% |
| `wf-shrunk60-5y-cap-pool-30` | walk-forward | a pool of the top 30 by trailing Sharpe net of 10 bps per side on the rule's own turnover over 5 years, rules under 300% turnover a year only, shrunk toward the eligible rules' mean by d / (d + 60), d the days the rule traded on, equal weight | +4% | +2% | 0.23 | -23% | -10% | 0 | 1.16 | 66.1% | +1.0 pt | 4% |
| `hold-spy` | reference | buy and hold SPY | -0% | -4% | 0.02 | -87% | -69% | 14 | 0.06 | 55.4% | +0.1 pt | n/a |
| `hold-qqq` | reference | buy and hold QQQ | -0% | -4% | 0.02 | -88% | -74% | 21 | 0.06 | 54.4% | +0.7 pt | n/a |
| `consensus_trend` | consensus | the catalog rule `consensus_trend` (panel vote of every QQQ entry x filter pair, no picking) | +4% | +2% | 0.16 | -30% | -19% | 0 | 0.06 | 59.4% | +1.2 pt | n/a |
| `consensus_lev` | consensus | the catalog rule `consensus_lev` (panel vote of every QQQ entry x filter pair, no picking) | +4% | -2% | 0.17 | -83% | -60% | 4 | 0.06 | 44.4% | +4.5 pt | n/a |
| `consensus_calls` | consensus | the catalog rule `consensus_calls` (panel vote of every QQQ entry x filter pair, no picking) | +2% | -1% | 0.04 | -56% | -34% | 0 | 0.06 | 45.9% | +0.2 pt | n/a |
| `consensus_lev_braked` | consensus | the catalog rule `consensus_lev_braked` (panel vote of every QQQ entry x filter pair, no picking) | +4% | -1% | 0.18 | -77% | -53% | 1 | 0.06 | 44.9% | +3.3 pt | n/a |
| `consensus_slow` | consensus | the catalog rule `consensus_slow` (panel vote of every QQQ entry x filter pair, no picking) | +3% | +0% | 0.13 | -57% | -28% | 0 | 0.06 | 55.8% | +0.8 pt | n/a |
| `static-top-10` | static | the gen-top-10 survivors, fixed (picked with hindsight on other paths) | +6% | +4% | 0.36 | -30% | -21% | 0 | 0.10 | 71.3% | +3.5 pt | 100% |
| `static-50` | static | all 50 survivors, fixed (picked with hindsight on other paths) | +5% | +4% | 0.34 | -28% | -16% | 0 | 0.10 | 73.0% | +2.6 pt | 100% |
| `all-rules` | all-rules | every rule, equal weight | +3% | +1% | 0.06 | -24% | -14% | 0 | 0.11 | - | - | 1% |

## At +10 bps per side on the rules' own trading (SYNTHETIC scenarios, 50 paths, held years only)

The same methods and held years; every held asset (rules, SPY, QQQ and the consensus rules alike) also pays 10 bps per side on its own turnover each day, and skill and excess compare with the all-rules average at that cost. Rule turnover is the held rules' own trading per held year, weighted by what each held (median over paths).

| method | rule turnover / yr | CAGR median | CAGR p10 | Sharpe | worst DD | blow-ups | skill | excess |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `wf-sharpe-top-1` | 595% | +2% | -0% | 0.07 | -49% | 0 | 55.3% | +0.5 pt |
| `wf-sharpe-top-5` | 593% | +2% | +1% | 0.02 | -36% | 0 | 55.8% | +0.3 pt |
| `wf-sharpe-top-10` | 579% | +2% | +1% | 0.06 | -33% | 0 | 57.0% | +0.3 pt |
| `wf-sharpe-top-20` | 597% | +2% | +1% | 0.03 | -36% | 0 | 56.6% | +0.2 pt |
| `wf-sharpe-family-5` | 651% | +2% | +1% | -0.02 | -33% | 0 | 53.9% | -0.1 pt |
| `wf-sharpe-decor-8` | 619% | +2% | +0% | 0.00 | -38% | 0 | 52.7% | -0.0 pt |
| `wf-sharpe-dd-top-1` | 552% | +2% | -0% | 0.04 | -55% | 0 | 55.9% | +0.3 pt |
| `wf-sharpe-dd-top-5` | 537% | +3% | +1% | 0.01 | -32% | 0 | 56.9% | +0.2 pt |
| `wf-sharpe-dd-top-10` | 535% | +2% | +1% | 0.03 | -31% | 0 | 56.4% | +0.1 pt |
| `wf-sharpe-dd-top-20` | 546% | +2% | +1% | 0.02 | -27% | 0 | 56.2% | +0.2 pt |
| `wf-sharpe-dd-family-5` | 600% | +2% | +1% | 0.01 | -35% | 0 | 55.1% | +0.0 pt |
| `wf-sharpe-dd-decor-8` | 557% | +2% | +1% | -0.01 | -32% | 0 | 56.1% | +0.2 pt |
| `wf-net-sharpe-top-1` | 487% | +2% | +0% | 0.08 | -49% | 0 | 55.9% | +0.7 pt |
| `wf-net-sharpe-top-5` | 513% | +2% | +0% | 0.07 | -36% | 0 | 56.3% | +0.4 pt |
| `wf-net-sharpe-top-10` | 505% | +2% | +1% | 0.06 | -35% | 0 | 58.2% | +0.5 pt |
| `wf-net-sharpe-top-20` | 514% | +2% | +1% | 0.04 | -34% | 0 | 56.2% | +0.3 pt |
| `wf-net-sharpe-family-5` | 528% | +2% | +1% | 0.01 | -36% | 0 | 57.2% | +0.2 pt |
| `wf-net-sharpe-decor-8` | 507% | +2% | +1% | 0.02 | -38% | 0 | 56.4% | +0.1 pt |
| `wf-sharpe-5y-top-1` | 546% | +2% | +0% | 0.05 | -55% | 0 | 55.2% | +0.4 pt |
| `wf-sharpe-5y-top-5` | 500% | +2% | +1% | 0.01 | -51% | 0 | 56.8% | +0.5 pt |
| `wf-sharpe-5y-top-10` | 517% | +3% | +1% | 0.03 | -46% | 0 | 57.1% | +0.5 pt |
| `wf-sharpe-5y-top-20` | 514% | +3% | +1% | 0.07 | -33% | 0 | 57.1% | +0.5 pt |
| `wf-sharpe-5y-family-5` | 617% | +2% | +1% | 0.01 | -35% | 0 | 56.3% | +0.2 pt |
| `wf-sharpe-5y-decor-8` | 534% | +2% | +1% | 0.00 | -23% | 0 | 56.0% | +0.2 pt |
| `wf-sharpe-exp-top-1` | 476% | +3% | +1% | 0.08 | -50% | 0 | 55.3% | +1.0 pt |
| `wf-sharpe-exp-top-5` | 509% | +3% | +1% | 0.12 | -41% | 0 | 57.3% | +0.7 pt |
| `wf-sharpe-exp-top-10` | 541% | +3% | +1% | 0.10 | -33% | 0 | 56.8% | +0.8 pt |
| `wf-sharpe-exp-top-20` | 543% | +3% | +1% | 0.12 | -28% | 0 | 58.4% | +0.7 pt |
| `wf-sharpe-exp-family-5` | 604% | +3% | +1% | 0.05 | -30% | 0 | 60.9% | +0.5 pt |
| `wf-sharpe-exp-decor-8` | 535% | +3% | +1% | 0.07 | -27% | 0 | 58.4% | +0.4 pt |
| `wf-sharpe-cap-top-1` | 313% | +3% | +0% | 0.11 | -40% | 0 | 59.9% | +0.7 pt |
| `wf-sharpe-cap-top-5` | 302% | +3% | +1% | 0.05 | -34% | 0 | 59.8% | +0.5 pt |
| `wf-sharpe-cap-top-10` | 300% | +3% | +1% | 0.08 | -38% | 0 | 58.7% | +0.5 pt |
| `wf-sharpe-cap-top-20` | 293% | +3% | +1% | 0.11 | -37% | 0 | 59.1% | +0.6 pt |
| `wf-sharpe-cap-family-5` | 321% | +2% | +1% | 0.04 | -25% | 0 | 58.0% | +0.3 pt |
| `wf-sharpe-cap-decor-8` | 305% | +2% | +1% | 0.04 | -28% | 0 | 60.9% | +0.4 pt |
| `wf-net-sharpe-5y-cap-top-1` | 231% | +3% | +1% | 0.07 | -39% | 0 | 59.6% | +0.7 pt |
| `wf-net-sharpe-5y-cap-top-5` | 230% | +3% | +1% | 0.11 | -34% | 0 | 61.4% | +0.8 pt |
| `wf-net-sharpe-5y-cap-top-10` | 222% | +3% | +1% | 0.11 | -27% | 0 | 62.3% | +0.8 pt |
| `wf-net-sharpe-5y-cap-top-20` | 219% | +3% | +1% | 0.13 | -26% | 0 | 61.8% | +0.8 pt |
| `wf-net-sharpe-5y-cap-family-5` | 250% | +2% | +1% | 0.06 | -25% | 0 | 61.4% | +0.4 pt |
| `wf-net-sharpe-5y-cap-decor-8` | 226% | +2% | +1% | 0.07 | -23% | 0 | 60.9% | +0.5 pt |
| `wf-net-sharpe-pool-30` | 519% | +2% | +1% | 0.06 | -39% | 0 | 57.4% | +0.3 pt |
| `wf-net-sharpe-5y-cap-pool-30` | 211% | +3% | +1% | 0.15 | -26% | 0 | 61.3% | +0.8 pt |
| `wf-persist-5y-cap-pool-30` | 226% | +3% | +2% | 0.13 | -23% | 0 | 62.8% | +0.8 pt |
| `wf-shrunk-5y-cap-pool-30` | 264% | +3% | +2% | 0.18 | -22% | 0 | 68.8% | +1.1 pt |
| `wf-net-sharpe-exp-cap-pool-30` | 196% | +3% | +1% | 0.17 | -22% | 0 | 65.0% | +1.0 pt |
| `wf-net-sharpe-5y-cap-pool-60` | 209% | +3% | +1% | 0.11 | -24% | 0 | 63.6% | +0.8 pt |
| `wf-growth-5y-cap-pool-30` | 162% | +2% | +0% | 0.02 | -51% | 0 | 48.8% | +0.3 pt |
| `wf-combo-5y-cap-pool-30` | 219% | +3% | +2% | 0.19 | -20% | 0 | 69.2% | +1.2 pt |
| `wf-shrunk60-5y-cap-pool-30` | 274% | +3% | +2% | 0.18 | -24% | 0 | 69.4% | +1.2 pt |
| `hold-spy` | 0% | -0% | -4% | 0.02 | -87% | 14 | 56.3% | +0.6 pt |
| `hold-qqq` | 0% | -0% | -4% | 0.02 | -88% | 21 | 55.8% | +1.3 pt |
| `consensus_trend` | 265% | +3% | +2% | 0.13 | -31% | 0 | 62.3% | +1.5 pt |
| `consensus_lev` | 1769% | +2% | -4% | 0.11 | -87% | 9 | 42.7% | +3.0 pt |
| `consensus_calls` | 425% | +2% | -1% | 0.01 | -60% | 0 | 46.2% | +0.3 pt |
| `consensus_lev_braked` | 1602% | +3% | -3% | 0.09 | -81% | 4 | 42.9% | +2.0 pt |
| `consensus_slow` | 186% | +3% | +0% | 0.11 | -59% | 0 | 56.7% | +1.2 pt |
| `static-top-10` | 542% | +5% | +3% | 0.30 | -31% | 0 | 71.3% | +3.4 pt |
| `static-50` | 565% | +5% | +3% | 0.27 | -30% | 0 | 72.6% | +2.5 pt |
| `all-rules` | 508% | +2% | +1% | -0.02 | -26% | 0 | - | - |

## Most held by `wf-sharpe-top-10` (SYNTHETIC scenarios)

3151 distinct rules held over 9000 rule-years; the 10 held most often (years held over all paths; survivor: its rank in `survivors.csv`).

| id | rule | family | years held | share | survivor |
|---|---|---|---:|---:|---:|
| gen_1732 | Volatility-contraction breakout · no filter · equal weight · signal flip · SPY … | breakout | 21 | 0.2% | - |
| gen_1736 | Volatility-contraction breakout · VIX below VIX3M · equal weight · time stop · … | breakout | 19 | 0.2% | - |
| gen_1740 | Volatility-contraction breakout · SPY 20d vol below 1y median · equal weight · … | breakout | 19 | 0.2% | - |
| gen_0499 | SMA 50/200 cross · no filter · equal weight · time stop · SPY + covered call | trend | 18 | 0.2% | - |
| gen_0287 | TSMOM 252d · no filter · equal weight · time stop · SPY + covered call | momentum | 17 | 0.2% | - |
| gen_2104 | SMA 50/200 cross · no filter · ATR risk 2% · time stop · QQQ + covered call | trend | 17 | 0.2% | - |
| gen_3814 | TSMOM 252d · SPY within 10% of 1y high · equal weight · time stop · QQQ + cover… | momentum | 17 | 0.2% | - |
| gen_1741 | Volatility-contraction breakout · SPY 20d vol below 1y median · vol target 20% … | breakout | 16 | 0.2% | - |
| gen_3349 | TSMOM 12-1 month · SPY within 10% of 1y high · ATR risk 2% · time stop · SPY + … | momentum | 16 | 0.2% | - |
| gen_3356 | TSMOM 12-1 month · no filter · equal weight · time stop · QQQ + covered call · … | momentum | 16 | 0.2% | - |

## Most held by `wf-sharpe-dd-top-10` (SYNTHETIC scenarios)

3023 distinct rules held over 9000 rule-years; the 10 held most often (years held over all paths; survivor: its rank in `survivors.csv`).

| id | rule | family | years held | share | survivor |
|---|---|---|---:|---:|---:|
| gen_1732 | Volatility-contraction breakout · no filter · equal weight · signal flip · SPY … | breakout | 26 | 0.3% | - |
| gen_7046 | Bollinger squeeze 126d low breakout · SPY 20d vol below 1y median · ATR risk 2%… | breakout | 22 | 0.2% | - |
| gen_1736 | Volatility-contraction breakout · VIX below VIX3M · equal weight · time stop · … | breakout | 21 | 0.2% | - |
| gen_1740 | Volatility-contraction breakout · SPY 20d vol below 1y median · equal weight · … | breakout | 20 | 0.2% | - |
| gen_0499 | SMA 50/200 cross · no filter · equal weight · time stop · SPY + covered call | trend | 19 | 0.2% | - |
| gen_3349 | TSMOM 12-1 month · SPY within 10% of 1y high · ATR risk 2% · time stop · SPY + … | momentum | 19 | 0.2% | - |
| gen_2104 | SMA 50/200 cross · no filter · ATR risk 2% · time stop · QQQ + covered call | trend | 18 | 0.2% | - |
| gen_3640 | Volatility-contraction breakout · VIX below VIX3M · equal weight · time stop · … | breakout | 18 | 0.2% | - |
| gen_0287 | TSMOM 252d · no filter · equal weight · time stop · SPY + covered call | momentum | 17 | 0.2% | - |
| gen_3814 | TSMOM 252d · SPY within 10% of 1y high · equal weight · time stop · QQQ + cover… | momentum | 17 | 0.2% | - |

## Most held by `wf-net-sharpe-5y-cap-top-10` (SYNTHETIC scenarios)

2189 distinct rules held over 9000 rule-years; the 10 held most often (years held over all paths; survivor: its rank in `survivors.csv`).

| id | rule | family | years held | share | survivor |
|---|---|---|---:|---:|---:|
| gen_7043 | Bollinger squeeze 126d low breakout · HYG/IEF above 50d SMA · equal weight · ti… | breakout | 30 | 0.3% | - |
| gen_3637 | Volatility-contraction breakout · SPY 20d vol below 1y median · ATR risk 2% · s… | breakout | 27 | 0.3% | - |
| gen_4850 | Heikin-Ashi 3-bar trend · SPY 20d vol below 1y median · vol target 10% · ATR tr… | trend | 25 | 0.3% | - |
| gen_2562 | RSI(2) dip in uptrend · SPY 20d vol below 1y median · vol target 10% · drawdown… | mean reversion | 24 | 0.3% | - |
| gen_2563 | RSI(2) dip in uptrend · SPY 20d vol below 1y median · ATR risk 2% · signal flip… | mean reversion | 24 | 0.3% | - |
| gen_3616 | Volatility-contraction breakout · SPY 20d vol below 1y median · ATR risk 2% · t… | breakout | 24 | 0.3% | - |
| gen_4994 | 3/10 oscillator momentum · SPY 20d vol below 1y median · ATR risk 2% · chandeli… | momentum | 24 | 0.3% | - |
| gen_3661 | Volatility-contraction breakout · HYG/IEF above 50d SMA · vol target 20% · draw… | breakout | 22 | 0.2% | - |
| gen_4060 | SMA 50/200 cross · VIX below VIX3M · vol target 20% · profit-take 15% then trai… | trend | 22 | 0.2% | - |
| gen_7044 | Bollinger squeeze 126d low breakout · HYG/IEF above 50d SMA · vol target 20% · … | breakout | 22 | 0.2% | - |

## Notes

- These are SYNTHETIC paths drawn from six regimes in random order; four of the six are crashes or shocks, so SPY's numbers here are harsher than history. Compare rows with each other on the same paths, not with real markets.
- The all-rules average is the honest no-skill baseline: a method with skill near 50% picked no better than holding everything, whatever its CAGR.
- Every round-17 setting (seeds, two-year lookback, scores, picks, 10 bps) was fixed before the first run; nothing was tuned on these paths. The round-18 constants (10 bps per side on the rules' own trading, 5-year window, 300% turnover cap) were fixed from first principles before the round-18 run; the paths are round 17's, already seen. The round-24 constants (5 single years for `persist`, k = 20 trading days for `shrunk`, a 35% drawdown cap for `growth`, a pool of 60) were fixed the same way before the round-24 run, and the round-25 ones (the `combo` rank average, k = 60 for `shrunk60`) before the round-25 run, though both round-25 pools were chosen after seeing round 24 on these paths (`walkforward_fresh.md` judges them on fresh ones). Per-path rows are in `walkforward.csv` (`scope` = seed).
- 51 walk-forward methods were tried on the same paths, so the best of them is flattered by the choice; judge the families (six picks each), not the best row.
