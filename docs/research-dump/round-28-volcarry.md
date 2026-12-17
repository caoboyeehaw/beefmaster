# Round 28, theme `volcarry`: volatility-risk-premium rules on VIX futures funds

> Filed from the round 28 research workspace on 17 December 2026. Scripts, data caches and local branches it names were in that workspace and are not in the repo; no price data is committed. The strategies it describes are added by the round 28 pull request, and the summary of this round is `round-28`. Paper money only.

Branch `claude/r28-volcarry` (worktree /home/claude/wt28-volcarry), commits 328678b and 8ebd4f2 on top of 729abc4. Not pushed. Checks: fmt and clippy are clean; tests pass for bm-backtest (246), bm-blend (125) and bm-lab (171); bm-app could not be linked here (ONNX runtime skipped by ORT_SKIP_DOWNLOAD).

## What I found

- **No end-of-day rule survives 5 Feb 2018 by timing alone.** The VIX close on Friday 2 Feb was 17.3 and VIX/VIX3M was still below 1. The S&P 500 VIX Short-Term Futures Index then rose 96.1% between two settlements. My rebuild gets exactly the figure ETF.com reports: Feb future +112.6%, Mar future +86.8%, held 36/64. Every capped rule here lost about its cap on that day: −32.5% at the default cap of 0.4. Uncapped, the published rules lost 96%. The only defence is sizing, so each new rule carries a hard cap, described below.
- **The term-structure gate does not add Sharpe to short vol.** Over the OOS years 2009-12 to 2026-07:
  - `short_vol_carry` scored 0.45–0.48 ± 0.26.
  - Simply holding 40% in SVXY scored 0.59 ± 0.26.
  - Exiting when VIX/VIX3M inverts also misses the richest carry, which comes just after a spike.
  - It does cut losses in slow blow-ups. Feb–Mar 2020 cost −5% to −10%, against −24% to −41% for the holds.
- **The best new rule is `vrp_etp_switch`** (the Volatility Made Simple VRP signal with capped legs).
  - SVXY as it really was: OOS Sharpe 0.56 ± 0.27, CAGR 11.1%, max DD −41%.
  - Constant −1x fund: OOS Sharpe 0.59 ± 0.26, CAGR 13.4%, max DD −43%.
  - Over the full 2006-12 to 2026-07 period: Sharpe 0.62–0.65, against 0.43–0.45 for holding the fund at 40% and 0.55 for SPY. Its max DD was −40% to −42%, against −59% for the holds.
  - None of these beats SPY's OOS Sharpe (0.78 ± 0.25), and none is significant after deflation over the 239 trials (DSR-all 0.39–0.51).
- **The existing SPY rules, re-tested on 2006–2026 REAL data,** are better risk-adjusted than any VIX-fund rule. OOS Sharpe:
  - `vrp_timing`: 0.84 ± 0.25 (13.5% CAGR, −22.6% DD).
  - `vix_term_structure`: 0.78 ± 0.25 (10.8%, −24.5%).
  - `vix_spike_reversion`: 0.31 ± 0.25.
- **The published rules, as published, are not survivable.**
  - Volatility Made Simple's VRP rule, always 100% in XIV or VXX: OOS CAGR 17.7%, max DD −97.4%. With a one-session fill delay it drops to 7.8% CAGR and −98% DD.
  - Simon & Campasano's basis rule, unhedged at 100%: OOS Sharpe 0.43, max DD −89.5%. With a one-session delay its Sharpe is 0.30.
  - Both decayed after publication, as Alvarez Quant Trading (2023) and Quantpedia also report.

## Strategy ids added (catalog 100 → 103)

All three are in `crates/bm-backtest/src/strategies/volcarry.rs`. All three are long-only, take no margin, read bars up to the close and fill at the next open.

| id | symbols | one line |
|---|---|---|
| `short_vol_carry` | SVXY (or SVIX), aux ^VIX ^VIX3M | Holds the inverse VIX fund while the smoothed VIX/VIX3M ratio is in contango (enter below 0.95, exit above 1.0). Optional vol target on the fund's own 21-day vol. |
| `vol_curve_switch` | SVXY, VIXY (or VXX/UVXY), aux ^VIX ^VIX3M ^VIX9D | Short vol in contango. Long VIXY at `long_cap` 0.3 only when VIX/VIX3M is above 1.05 and VIX9D ≥ VIX, exiting when the ratio is under 1 or after `max_days`, then re-arms. |
| `vrp_etp_switch` | SVXY, VIXY, SPY, aux ^VIX | Short vol while the 5-day average of VIX − 100 × SPY 10-day realised vol is above 0. Otherwise cash, or VIXY at `long_w` (default 0). |

**The hard rule for a one-day 80–100% loss is shared by all three:**
- The short-vol fund is held at no more than `cap` of equity. The parameter maximum is 0.5, and the code also clamps to `SHORT_VOL_HARD_CAP` = 0.5.
- The position is trimmed back at any close where it has drifted 10% above target or above the hard cap.
- A breaker shuts the short side for `cool_off` (10) bars when the fund falls `crash_stop` (20%) in a day or the VIX rises `vix_jump` (30%) in a day.
- Each description says, in plain words, that a one-day loss of the fund costs up to about `cap` of the account. It cites the 5 Feb 2018 numbers (−96% index day, SVXY NAV $103.73 → $3.96, XIV shut down, SVXY at −0.5x only since 28 Feb 2018).

**Tests** are in the `// --- round 28: volcarry ---` block at the end of tests.rs:
- citations, the cap's bound, and the risk text;
- a synthetic 96% one-day crash costing ≤ 56% at cap 0.5, with no re-entry within `cool_off`;
- no short vol in backwardation or without ^VIX;
- the long leg's VIX9D condition and its time stop;
- the sign of the VRP signal.

Rule numbers in the file are S106–S108. Another branch may use the same S-numbers; they are comments only.

## Data (REAL-DERIVED fund bars from real VIX futures)

The offline cache has no SVXY, VXX, UVXY or VIXY, and `wave3/data/README.md` was not there when I checked. The data-scout's probe folder holds a VXX history from 2018 only. So I rebuilt the funds from Cboe CFE VX settlement archives mirrored on GitHub. Each download went into its own empty directory and was read only with `python3 -I`.

| source | content | use |
|---|---|---|
| github.com/thumbert/rascal `R/finance/vix/resources/raw/CFE_*_VX.csv` (commit a2e9314) | Cboe CFE per-contract daily files, 2006–Apr 2015 (pre-26 Mar 2007 prices are quoted ×10, rescaled) | VX settlements |
| github.com/KonomiYuzu01/HMM `data/vx_contracts/VX_*.csv` (commit 93593eb) | Cboe CFE per-contract files, Jan 2014 contract to Mar 2027 contract, data to 2026-07-21 | VX settlements |
| github.com/KonomiYuzu01/HMM `data/prices_vix_hedge.csv` | Yahoo VIXY adjusted closes, 2011–2026-08-07 | REAL check of the rebuild |
| github.com/HermanDp45/AlphaTransfer `.../cboe_vix9d.csv` | Cboe VIX9D, 2011-01-04 to 2026-09-03 | ^VIX9D |
| github.com/jwolberg/VIX-Futures-ETPs | tradingvolatility.net VXX-from-futures workbook | cross-check only. It misses the 4:15 pm settlement jump on 5 Feb 2018 (+33% instead of +96%), so I did not use it. |
| wave2 cache / iqueipopg | ^VIX (Cboe), ^VIX3M, 3-month bill (FRED DGS3MO as ^IRX), SPY adjusted closes from 1995 | signals, cash, SPY |

**The index rebuild** (`scripts/volcarry/build_index.py`) follows the S&P VIX Futures Indices methodology for SPVXSP (excess return):
- It holds the next two monthly contracts.
- The first-month weight is dr/dt over the roll period from one settlement date to the next.
- The daily return is Σw(t−1)·F(t) / Σw(t−1)·F(t−1).

The rebuild was checked against real VIXY (`validate.py`):
- Model annual returns (index + bills − 0.85%) match real VIXY within 0–2 points in every year 2011–2026. Examples: 2018 +66.5% vs +66.8%; 2021 −72.4% vs −72.4%; 2025 −42.1% vs −43.0%.
- Daily correlation is 0.95. It is not 1 because the funds price at 4:00 pm and the futures settle at 4:15 pm.
- 5 Feb 2018 comes out at +96.1%, exactly the published figure.

**Funds derived from it:** daily return = k × index + bill rate − fee/252, floored at −99.9%.

| fund | k | fee |
|---|---|---|
| SVXY (as it really was) | −1 until 2018-02-27, then −0.5 | 0.95% |
| SVXY05 | −0.5 throughout | 0.95% |
| SVIX / XIV proxy | −1 throughout | 1.35% |
| VIXY | 1 | 0.85% |
| UVXY | 2, then 1.5 | 0.95% |

All of these are labelled **REAL-DERIVED**. The model is good for the 1x fund, as the validation shows. For the inverse funds it is cruder in four ways:
- **The 4:15 pm settlement timing.** On 5 Feb 2018 the real SVXY lost 32% by 4:00 pm and the rest after hours. Here the whole −96% falls into one bar.
- **No acceleration or termination.** The real XIV was shut down. The −1x proxy here carries on at 4% of its value.
- **No premium or discount to NAV**, and no extra rebalancing slippage.
- **Bills are earned on the full NAV.**

The data runs from 2006-09-01 to 2026-07-21 (5,000 bars), and the trading start is 2006-12-01. Files: `out/volcarry/spvxsp.csv` (sha256 a781267e…) and `out/volcarry/products.csv` (sha256 894ff8e7…).

## Method

The evaluator is `scripts/volcarry` (Rust; it depends on the worktree's bm-backtest; `CARGO_TARGET_DIR=/home/claude/s28-volcarry`). It works the way the round-27 newstrats evaluator does:
- **Runs.** Every config is run once over the whole history with the engine's `run`: next-open fills, 0.5 bp commission, 5 bp slippage per side, cash at the bill rate.
- **Walk-forward.** Folds are 3 years in-sample and 1 year out-of-sample, rolling yearly: 17 folds, with OOS from 2009-12-01 to 2026-07-21. Each fold keeps the best in-sample-Sharpe config, and config 0 (the defaults) wins ties.
- **Deflated Sharpe.** It uses the variance of per-config OOS Sharpe. "DSR own" counts the rule's own configs; "DSR all" counts **all 239 configs in this run**.
- **Grids.** These are the catalog grids in grid.rs. `short_vol_carry` has 17 configs, `vol_curve_switch` 9 and `vrp_etp_switch` 9. The existing rules use their own grids (22, 37 and 13). Cap and breaker are never searched.
- **Fill modes.** I ran two:
  - **moc**: the bar open equals the previous close, so an order fills at the signal close, MOC-like.
  - **lag**: the order fills one full session later, which is conservative.
- **CAGR at a common risk level.** The OOS excess returns are re-levered to SPY's OOS vol (17.1%) and to 2× that (34.2%). This is hypothetical leverage.

## Results: walk-forward OOS 2009-12-01 to 2026-07-21 (moc fills)

| strategy | label | configs | OOS Sharpe ± SE | CAGR | max DD | Calmar | worst day | DSR own | DSR all | CAGR @ SPY vol | CAGR @ 2× SPY vol |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| N short_vol_carry (SVXY as traded) | REAL-DERIVED | 17 | 0.45 ± 0.27 | 8.7% | −42.8% | 0.20 | −32.5% | 0.90 | 0.24 | 8.0% | 10.9% |
| N short_vol_carry (−1x fund) | REAL-DERIVED | 17 | 0.47 ± 0.26 | 10.4% | −49.1% | 0.21 | −32.5% | 0.92 | 0.27 | 8.4% | 12.1% |
| N short_vol_carry (−1x, cap 0.5) | REAL-DERIVED | 17 | 0.48 ± 0.26 | 11.7% | −59.4% | 0.20 | −41.2% | 0.92 | 0.28 | 8.6% | 12.4% |
| N short_vol_carry (−0.5x throughout) | REAL-DERIVED | 17 | 0.42 ± 0.26 | 6.1% | −28.3% | 0.22 | −18.8% | 0.88 | 0.21 | 7.4% | 9.9% |
| N short_vol_carry (−1x, breaker off) | REAL-DERIVED | 17 | 0.46 ± 0.26 | 10.2% | −55.8% | 0.18 | −34.6% | 0.89 | 0.24 | 8.1% | 11.3% |
| N vol_curve_switch (SVXY/VIXY) | REAL-DERIVED | 9 | 0.35 ± 0.26 | 6.5% | −44.0% | 0.15 | −32.5% | 0.85 | 0.13 | 6.0% | 7.0% |
| N vol_curve_switch (−1x/VIXY) | REAL-DERIVED | 9 | 0.37 ± 0.26 | 7.6% | −47.5% | 0.16 | −32.5% | 0.86 | 0.15 | 6.4% | 8.0% |
| N vol_curve_switch (long_cap 0) | REAL-DERIVED | 9 | 0.39 ± 0.26 | 8.2% | −45.0% | 0.18 | −32.5% | 0.88 | 0.17 | 6.9% | 9.0% |
| **N vrp_etp_switch (SVXY as traded)** | REAL-DERIVED | 9 | **0.56 ± 0.27** | 11.1% | −41.0% | 0.27 | −32.5% | 0.95 | 0.39 | 10.0% | 15.2% |
| **N vrp_etp_switch (−1x fund)** | REAL-DERIVED | 9 | **0.59 ± 0.26** | 13.4% | −42.9% | 0.31 | −32.5% | 0.95 | 0.42 | 10.5% | 16.4% |
| N vrp_etp_switch (−1x, long_w 0.2) | REAL-DERIVED | 9 | 0.64 ± 0.26 | 15.3% | −46.3% | 0.33 | −32.5% | 0.95 | 0.51 | 11.5% | 18.7% |
| N vrp_etp_switch (−1x, long_w 0.4) | REAL-DERIVED | 9 | 0.63 ± 0.26 | 15.7% | −49.4% | 0.32 | −32.5% | 0.91 | 0.49 | 11.3% | 18.2% |
| N vrp_etp_switch (−1x, breaker off) | REAL-DERIVED | 9 | 0.63 ± 0.26 | 15.5% | −46.1% | 0.34 | −33.8% | 0.97 | 0.49 | 11.3% | 18.2% |
| E vix_term_structure (SPY) | REAL | 22 | 0.78 ± 0.25 | 10.8% | −24.5% | 0.44 | −5.8% | 0.99 | 0.71 | 14.2% | 24.7% |
| E vix_spike_reversion (SPY) | REAL | 37 | 0.31 ± 0.25 | 3.5% | −15.3% | 0.23 | −4.2% | 0.51 | 0.09 | 5.4% | 6.2% |
| E vrp_timing (SPY) | REAL | 13 | 0.84 ± 0.25 | 13.5% | −22.6% | 0.60 | −6.5% | 1.00 | 0.79 | 15.4% | 27.5% |
| R VMS VRP as published (100% −1x / VXX) | REAL-DERIVED | 1 | 0.73 ± 0.26 | 17.7% | −97.4% | 0.18 | −96.1% | n/a | 0.64 | 13.3% | 22.5% |
| R VMS VRP at 40% | REAL-DERIVED | 1 | 0.70 ± 0.26 | 19.4% | −46.6% | 0.42 | −37.5% | n/a | 0.59 | 12.6% | 21.0% |
| R Simon–Campasano basis, unhedged 100% | REAL-DERIVED | 1 | 0.43 ± 0.24 | 11.4% | −89.5% | 0.13 | −27.7% | n/a | 0.19 | 7.7% | 11.2% |
| R Simon–Campasano basis at 40% | REAL-DERIVED | 1 | 0.42 ± 0.23 | 8.8% | −50.4% | 0.17 | −11.2% | n/a | 0.17 | 7.5% | 10.7% |
| B hold SVXY as traded 100% | REAL-DERIVED | 1 | 0.60 ± 0.27 | 8.1% | −97.8% | 0.08 | −96.1% | n/a | 0.44 | 10.6% | 16.5% |
| B hold SVXY as traded 40% | REAL-DERIVED | 1 | 0.59 ± 0.26 | 13.3% | −42.5% | 0.31 | −32.8% | n/a | 0.43 | 10.6% | 16.6% |
| B hold −1x 40% | REAL-DERIVED | 1 | 0.57 ± 0.26 | 15.0% | −55.2% | 0.27 | −32.8% | n/a | 0.41 | 10.3% | 16.2% |
| B hold −0.5x 40% | REAL-DERIVED | 1 | 0.58 ± 0.26 | 9.6% | −29.9% | 0.32 | −19.7% | n/a | 0.41 | 10.4% | 16.3% |
| B hold VIXY 100% | REAL-DERIVED | 1 | −0.61 ± 0.26 | −50.5% | −100.0% | −0.50 | −26.0% | n/a | 0.00 | −9.8% | −22.0% |
| **B hold SPY 100% (benchmark)** | REAL | 1 | 0.78 ± 0.25 | 14.2% | −33.7% | 0.42 | −10.9% | n/a | 0.71 | 14.2% | 24.7% |

How to read the row prefixes:
- **N** = new catalog rule.
- **E** = existing catalog rule, re-tested.
- **R** = research-only replica of a published rule, not in the catalog.
- **B** = benchmark.

Rows other than the main N rows are parameter or fund variants. Every one of them is counted in the 239 trials. The `long_w 0.2/0.4` rows look better in moc mode, but they are worse in lag mode (below), so I left the default at 0.

### Lag fills (each order one full session later): OOS Sharpe ± SE / CAGR / max DD

| strategy | lag |
|---|---|
| short_vol_carry (SVXY as traded) | 0.44 ± 0.27 / 8.4% / −44.8% |
| short_vol_carry (−1x) | 0.38 ± 0.26 / 8.0% / −52.0% |
| vol_curve_switch (SVXY/VIXY) | 0.40 ± 0.26 / 7.7% / −46.6% |
| vrp_etp_switch (SVXY as traded) | **0.60 ± 0.27 / 11.9% / −39.9%** |
| vrp_etp_switch (−1x) | 0.56 ± 0.26 / 12.7% / −40.9% |
| vrp_etp_switch (−1x, long_w 0.2) | 0.55 ± 0.26 / 12.7% / −47.1% |
| vrp_timing (SPY) | 0.90 ± 0.25 / 14.4% / −21.7% |
| vix_term_structure (SPY) | 0.71 ± 0.25 / 10.4% / −22.6% |
| VMS VRP as published 100% | 0.61 ± 0.26 / 7.8% / −98.1% |
| Simon–Campasano 100% | 0.30 ± 0.25 / 3.9% / −95.3% |
| hold SVXY as traded 40% | 0.53 ± 0.27 / 11.9% / −52.2% |
| SPY | 0.78 ± 0.25 / 14.2% / −33.7% |

### Blow-ups: default config, full period 2006-12-01 to 2026-07-21 (moc)

| strategy | Sharpe | CAGR | max DD | worst day | 2008-09..12 | 2010 flash crash | Aug 2011 | Aug 2015 | Feb 2018 | Feb–Apr 2020 | Aug 2024 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| short_vol_carry (SVXY as traded) | 0.37 | 6.9% | −41.2% | −32.5% | −0.8% | −7.9% | −5.5% | −10.6% | −37.5% | −5.4% | −13.2% |
| short_vol_carry (−1x) | 0.38 | 7.8% | −45.0% | −32.5% | −0.9% | −7.9% | −5.5% | −10.6% | −37.5% | −9.8% | −10.7% |
| vol_curve_switch (SVXY/VIXY) | 0.30 | 5.6% | −49.6% | −32.5% | 4.8% | −17.5% | 6.1% | −7.0% | −43.9% | 12.3% | −19.5% |
| vrp_etp_switch (SVXY as traded) | 0.62 | 12.6% | −40.5% | −32.5% | 1.3% | −0.8% | −24.1% | −15.7% | −37.5% | −2.6% | −8.1% |
| vrp_etp_switch (−1x) | 0.65 | 15.0% | −42.0% | −32.5% | 1.2% | −0.8% | −24.1% | −15.7% | −37.5% | −4.9% | 0.4% |
| vrp_timing (SPY) | 0.62 | 11.1% | −30.6% | −10.9% | 19.8% | −9.6% | −16.0% | −5.2% | −4.7% | −29.1% | −1.1% |
| vix_term_structure (SPY) | 0.58 | 8.9% | −31.0% | −5.8% | 0.0% | −15.7% | −10.3% | −9.6% | −10.0% | −3.6% | −0.7% |
| VMS VRP as published 100% | 0.82 | 28.2% | −97.4% | −96.1% | 249% | 6.8% | −52.2% | −57.6% | −96.3% | 13.3% | −3.1% |
| hold SVXY as traded 100% | 0.44 | 0.3% | −97.8% | −96.1% | −73.1% | −49.3% | −72.4% | −49.7% | −95.7% | −51.4% | −9.0% |
| hold SVXY as traded 40% | 0.43 | 9.4% | −59.0% | −32.8% | −35.6% | −22.6% | −37.6% | −20.5% | −28.6% | −24.4% | −3.8% |
| SPY | 0.55 | 10.9% | −55.2% | −10.9% | −28.5% | −15.4% | −17.9% | −8.3% | −5.2% | −13.6% | 2.3% |

The full tables, with every row, are in `out/volcarry/results-moc.md` and `results-lag.md`.

**Blow-up dates any rule must survive** (index = the rebuilt SPVXSP):

| date | event | index move |
|---|---|---|
| 27 Feb 2007 | China/Shanghai sell-off | +24.5% |
| Sep–Nov 2008 | GFC | index +123% from end-2007 to end-2008 |
| 6 May 2010 | flash crash | |
| 8 Aug 2011 | US downgrade | |
| 24 Aug 2015 | | +25.4% |
| 24 Jun 2016 | Brexit vote | +32.7% |
| **5 Feb 2018** | Volmageddon | **+96.1%**; XIV terminated (acceleration event, last trading ~20 Feb); SVXY −83% on 6 Feb trading; SVXY cut to −0.5x and UVXY to 1.5x at the close on **27 Feb 2018** |
| 16 Mar 2020 | COVID: VIX record close 82.69 | +34.9%; the index more than tripled from 19 Feb to 18 Mar |
| 11 Jun 2020 | | +38.9% |
| 26 Nov 2021 | | +27.7% |
| 5 Aug 2024 | yen carry unwind | +42.4% |
| 3 Apr 2025 | tariff shock | +25.1% |

## SYNTHETIC stress: 20 seeds × 20 years, default configs

Generator (`scripts/volcarry/src/synth.rs`):
- Log VIX is mean-reverting, with upward jumps of 0.3 + Exp(0.16) in log terms, capped at 1.3.
- VIX3M and VIX9D are dampened and amplified functions of the VIX.
- The futures index moves half the VIX's percent move, plus a roll that depends on the slope.
- At 0.5 jumps a year it reproduces the real count of +25% and +50% index days. Its calm-year decay is milder than the real one (median −33%/yr for VIXY, against −44% real).
- The harsh world uses 1.5 jumps a year.
- This is a stylised world, not a forecast. In it the curve is a fixed function of the VIX, so the VIX/VIX3M gate is just a VIX-level filter.

| rule | jumps/yr | median CAGR | median Sharpe | median max DD | worst max DD | P(DD > 50%) | worst day |
|---|---:|---:|---:|---:|---:|---:|---:|
| short_vol_carry (−1x) | 0.5 | 3.1% | 0.16 | −43.3% | −66.8% | 25% | −41.2% |
| short_vol_carry (−0.5x) | 0.5 | 3.0% | 0.15 | −21.7% | −36.9% | 0% | −20.9% |
| vol_curve_switch | 0.5 | 1.1% | 0.06 | −56.0% | −74.9% | 70% | −41.2% |
| vrp_etp_switch (−1x) | 0.5 | 9.4% | 0.49 | −33.3% | −53.7% | 10% | −39.3% |
| hold −1x 40% | 0.5 | 10.0% | 0.45 | −36.3% | −51.2% | 5% | −42.0% |
| hold −1x 100% | 0.5 | 11.7% | 0.50 | −81.4% | −99.9% | 100% | −99.9% |
| VMS VRP as published 100% | 0.5 | 6.4% | 0.39 | −91.4% | −100% | 100% | −99.9% |
| SPY | 0.5 | 6.8% | 0.36 | −32.6% | −41.5% | 0% | −9.7% |
| short_vol_carry (−1x) | 1.5 | −4.5% | −0.22 | −73.0% | −94.4% | 95% | −40.3% |
| vrp_etp_switch (−1x) | 1.5 | 3.9% | 0.20 | −50.9% | −69.6% | 50% | −42.1% |
| hold −1x 40% | 1.5 | 1.0% | 0.10 | −58.3% | −81.1% | 80% | −43.0% |
| VMS VRP as published 100% | 1.5 | −4.5% | 0.27 | −97.0% | −100% | 100% | −99.9% |

The cap does its job: no capped rule had a day worse than −43% on any seed, while every uncapped short-vol rule was wiped out (−99.9%) on some seed. Of the timing rules, only the VRP signal adds anything over a fixed 40% hold.

## Caveats

- **The fund prices are modelled.** They are REAL-DERIVED from real futures settlements: the 1x fund is validated against VIXY, and the inverse funds are not validated, as described under Data. Real SVXY after-hours and next-open fills on 5–6 Feb 2018 were worse than any close-based model shows. A real −1x ETN (XIV) would have been terminated, not carried on at 4%.
- **Statistics.** The OOS period is one 16.6-year sample. SEs are about 0.26, so a Sharpe gap of 0.1–0.2 between rules is noise. DSR over all trials is ≤ 0.51 for every new rule: nothing here is significant after deflation.
- **The worst day of every capped rule is about −32% to −41%.** That is the cap working as designed, not a tail that was avoided. With `cap` at 0.5 on a −1x fund, a repeat of Feb 2018 costs about half the account in a day.
- **The long-vol legs** (VIXY at −50%/yr held, UVXY worse) add little and cost a lot when mistimed.
- **The engine's `set_weight` sizes from the signal close.** A position can therefore drift above the cap between a trim and the next fill. The 10% trim band plus the 0.5 hard ceiling keep it near the cap at every close, but not within an intraday gap.
- **In the app**, SVIX exists only from 2022-03-30 and VXX (Series B) only from 2018, so backtests on Yahoo data are short. SVXY on Yahoo carries the −1x history before 28 Feb 2018 and −0.5x after.

## Web sources

- Simon & Campasano, The VIX Futures Basis: Evidence and Trading Strategies (SSRN 2094510; J. Derivatives 21(3), 2014): https://www.cxoadvisory.com/volatility-effects/timing-and-hedging-the-roll-return-for-vix-futures/ , https://quantpedia.com/strategies/exploiting-term-structure-of-vix-futures , https://www.efmaefm.org/0EFMAMEETINGS/EFMA%20ANNUAL%20MEETINGS/2013-Reading/papers/EFMA2013_0164_fullpaper.pdf
- Volatility Made Simple, Chasing the Volatility Risk Premium: http://volatilitymadesimple.com/chasing-the-volatility-risk-premium/ ; Trading the Odds' VRP strategy: http://volatilitymadesimple.com/vix-trading-trading-the-odds-vrp-strategy/
- Alvarez Quant Trading, VIXY & SVXY strategies (post-publication decay; 2023 retest): https://alvarezquanttrading.com/blog/vxx-xiv-strategies/
- Cooper, Easy Volatility Investing (2013), summary: https://www.cxoadvisory.com/volatility-effects/volatility-trading-strategies/
- QuantConnect, dual-VIX-signal VRP harvest (2016–2026): https://www.quantconnect.com/research/21143/harvesting-the-volatility-risk-premium-with-a-dual-vix-signal/
- Cboe VPD / VPN (VIX Premium Strategy indices): https://www.cboe.com/insights/posts/cboes-vpd-vpn-and-bxn-indices-rose-more-than-19-in-the-first-half-of-2023
- 5 Feb 2018 NAVs and futures moves: https://www.etf.com/sections/news/historic-vol-spike-rattles-2-inverse-vix-etps ; XIV acceleration and liquidation: https://www.nasdaq.com/articles/volatility-spike-triggers-inverse-etf-xiv-closure-2018-02-07
- SVXY −0.5x and UVXY 1.5x from the 27 Feb 2018 close: https://www.bloombergquint.com/markets/2018/02/27/proshares-slashes-leverage-on-surviving-volatility-products
- Augustin, Cheng & Van den Bergen (2021), Volmageddon and the Failure of Short Volatility Products, FAJ: https://rpc.cfainstitute.org/research/financial-analysts-journal/2021/volmageddon-failure-short-volatility-products
- S&P VIX Futures Indices methodology: https://spglobal.com/spdji/tc/documents/methodologies/methodology-sp-vix-futures-indices.pdf

## Files

- Code: `crates/bm-backtest/src/strategies/volcarry.rs` (new).
- Small additive edits elsewhere:

| file | change |
|---|---|
| `strategies/mod.rs` | `mod volcarry`, `defs()`, a `#[cfg(test)]` accessor for the hard cap |
| `source.rs` | file list |
| `grid.rs` | three grids, and a `valid()` line for `short_vol_carry` |
| `tests.rs` | new block at the end; new ids put in seed group 5 of `market()` so the pinned baselines keep their paths; catalog count 100 → 103 |
| `crates/bm-blend/src/lib.rs` | the three ids filed under "risk-managed" in `family()`, which its test requires |

- Scripts: `wave3/scripts/volcarry/` (build_index.py, derive.py, validate.py, xlsx2csv.py, cache2csv.py, the Rust evaluator in src/).
- Outputs: `wave3/out/volcarry/` (results-moc.md, results-lag.md, synthetic.md, products.csv, spvxsp.csv, run logs).
