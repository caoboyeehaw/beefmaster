# Option strategies re-tested with realistic option costs (wave 2)

> Filed from the wave 2 research workspace on 17 December 2026. Scripts, CSVs and caches it names were in that workspace and are not in the repo; no price data is committed. The summary of this round is `round-27`.

Date: 2026-12-17. Code: worktree `/home/claude/wt-opts`, branch `claude/option-costs`, at 184cf9f. I only read it. All scripts and outputs are under `wave2/scripts/options/`.

Every number below carries one of three labels:

- **[synthetic]**: generated prices.
- **[real]**: real daily prices from the offline cache described in `wave2/real-data.md`. Options are still priced by the model, because no real option chains are available.
- **[estimate]**: arithmetic on the lab's published rows, not a backtest.

## TL;DR

1. **The new cost model makes option results better, not worse.** Compared with the lab's flat costs, the realistic model is cheaper for almost every strategy on almost every underlying:
   - Short-premium strategies with one option leg move by about +0.05 Sharpe or less. Examples: cash-secured put (CSP), wheel, put-write, covered call.
   - Multi-leg spreads gain +0.5 to +3 Sharpe. Examples: condors, butterflies, calendars, vertical spreads, PMCC.
   - With the new costs alone, nothing that was worth trading stops being worth it [synthetic, real].
2. **Costs were not the problem the research notes worried about. The vol model is, and the PR does not touch it.**
   - Single names are still priced at 1.1 × 20-day realised vol, with an index-shaped skew.
   - Setting that multiplier to 1.0 (no seller's premium) removes 1.3 to 2.1 CAGR points from each single-name short-premium winner.
   - It also pushes the single-name wheel and CSP to about buy-and-hold [synthetic, real, estimate].
3. **SPY short premium survives everything tried here:**
   - realistic costs;
   - full-spread fills;
   - an implied vol equal to realised vol in the synthetic VIX.

   Real-price default `cash_secured_put` on SPY: Sharpe 1.45, against 0.52 for buy-and-hold. Default `vrp_put_write` on SPY: 1.50. Out of sample 2022-01 to 2026-08 [real].
4. **Spread verdicts depend on the fill assumption, not on the strategy.**
   - With ORATS fills (about 3% of the width past mid for 4 legs), the condors and calendars sit near zero.
   - With fills at the far side of every quote they fall to Sharpe −1 to −5 [synthetic].
   - Don't promote any spread strategy on these numbers.
5. **Three problems with the PR are worth fixing.** Details in §6.
   - A risk-free-rate mismatch inflates walk-forward Sharpe when the option is on. All-cash runs show Sharpe ≈ 39.
   - There is no wide or illiquid liquidity class, so MSTR-like names get cheaper option costs than the lab charged.
   - bm-lab has no flag to turn the option on.

## 1. What the new option changes

Source: `optcost.rs`, `optmodel.rs`, `engine.rs::leg_quote`.

| | Off (lab today) | On (`realistic_option_costs`) |
|---|---|---|
| Fill cost per leg | `max(pct × mid, $0.025)` per share, paid in full. The lab sets pct by tier: 2.5% liquid ETFs, 4% large caps, 8% wide names (`bm-lab/universe.rs`). | `(k − 0.5) × full spread`. The full spread is `delta_base(abs delta) × dte_factor × class × clamp(VIX/18, 0.8, 2)` × mid, never below one tick. `k` comes from ORATS: 0.75 for one leg, 0.65, 0.58, then 0.53 for four or more legs. |
| Liquidity class | (tier above) | SPY, QQQ, IWM, DIA, SPX, XSP: 0.25. **Everything else: 1.0**, including XBI, IBB and MSTR. |
| SPY ATM vol | 0.9 × ^VIX | 0.9 × the VIX term structure (VIX9D/VIX/VIX3M/VIX6M) interpolated by tenor in total variance |
| Single-name ATM vol | 1.1 × RV20 plus a fixed skew | **unchanged** |
| Cash yield | ^IRX as a discount rate | ^IRX converted to a bond-equivalent yield (+0.11%/yr at 2022-26 rates) |

Worked examples of the cost per leg:

- **Single leg, 30 DTE, VIX 18.** One 15-delta single-name leg costs 0.25 × 15% = 3.75% of mid past mid, against the lab's 4%. On SPY it costs 0.94%, against the lab's 2.5%.
- **Cheap wings.** On a $0.30 SPY wing the old $0.025 floor is 8.3% of mid. The new cost is about $0.0025.
- **Four-leg combos.** These pay 3% of the spread width past mid.
- **Where the new model is dearer than the lab.** Short-dated (≤ 20 DTE), very out-of-the-money (abs delta < 0.125) or high-VIX single-name legs.

## 2. Synthetic test design

Generator: `optrecheck/src/main.rs::world`.

**The price paths (10 years, after 300 bars of warm-up).**

- **SPY.** A GJR-GARCH(1,1) with persistence 0.99, plus crash jumps (one a year, mean −3%) that partly feed back into vol. Expected return 9% a year.
- **QQQ.** 1.15 beta to SPY plus 8% idiosyncratic vol.
- **IWM.** 1.15 beta plus 10% idiosyncratic vol.
- **LCAP**, a liquid large cap. Beta 1, 20% idiosyncratic vol, quarterly earnings gaps with sd 4.5%. Realised vol 24-33%.
- **WIDE**, a volatile name. Beta 1.6, 45% idiosyncratic vol, earnings gaps with sd 12%. Realised vol 55-65%.

**The vol indices.** The VIX family is `ivrv / 0.9 ×` the model's own expected vol over 9, 30, 93 and 182 days. It sits in backwardation after shocks and in contango when calm. ^IRX is about 2%.

**VIX regimes.** Calm, normal and stressed, with long-run vol 12%, 17% and 27%. Realised SPY vol was 11%, 17% and 25%; mean VIX was 13, 19 and 29 at ivrv 1.1.

**Implied-vol premium for SPY (ivrv).** Three settings: 1.0, 1.1 and 1.2. Because realised vol has fat tails, these come out as ATM IV / realised ≈ 0.94, 1.03 and 1.13. Real SPY 2005-2026 is about 0.9 × 19.5 / 15.5 ≈ 1.13, so **ivrv 1.2 is the realistic setting**.

**Seeds and cost modes.** Five seeds per cell. The cost modes are:

| Mode | What it is |
|---|---|
| `flat` | The lab's tiered flat costs |
| `real` | The new model, ORATS `k` |
| `mid` | The new model at k = 0.5, i.e. no spread |
| `real_vix` | `real` with only ^VIX loaded, so no term structure |
| `k75`, `k100` | k = 0.75 or 1.0 on every leg |
| `flat25`, `flat40` | The flat model at a 2.5% or 4% half-spread |
| `rv100` | `real`, run in a scratch copy of bm-backtest where `BM_RV_MULT=1.0`, so single-name IV = 1.0 × RV20 |

`optrecheck check` confirms the scratch copy gives results identical to the original at the default of 1.1.

**What was run.**

- All 29 single-symbol option strategies, plus `vrp_timing` as a no-option control, at default parameters.
- Plus the lab's most-chosen configs for its † winners.
- In total: 13,680 + 6,840 + 5,700 + 1,140 synthetic runs.

**The bm-lab stress scenarios** (`bm_lab::stress::generate`): 6 crash shapes × 4 seeds, on SPY, QQQ, IWM, AAPL and TSLA, plus the multi-symbol option strategies. 10,440 runs, flat, real and mid.

Costs match the lab: 0.5 bp commission, slippage by tier, $0.65 per contract.

## 3. Results: realistic costs off vs on

### 3.1 Headline [synthetic]

- Default parameters, ivrv 1.1 worlds: 3 regimes × 5 seeds.
- Medians over the symbols in each class.
- The `rv100` column for the index class is QQQ and IWM only, because SPY is priced off the VIX.
- Full table: `out/headline_synth.csv`. Per symbol: `synth_by_symbol.csv`. By regime: `synth_by_regime.csv`.

| Strategy | Class | Sharpe flat | Sharpe real | Sharpe k100 | Sharpe rv100 | B&H | CAGR flat → real |
|---|---|---|---|---|---|---|---|
| cash_secured_put | index | 1.62 | 1.68 | 1.66 | 1.13 | 0.47 | 6.7 → 7.0% |
| cash_secured_put | large cap | 1.05 | 1.04 | 0.96 | 0.74 | 0.41 | 8.8 → 8.9% |
| cash_secured_put | volatile | −0.04 | 0.13 | 0.08 | −0.18 | −0.02 | −1.4 → 3.0% |
| wheel | index | 0.79 | 0.76 | 0.78 | 0.68 | 0.47 | 6.5 → 7.0% |
| wheel | large cap | 0.40 | 0.39 | 0.39 | 0.32 | 0.41 | 6.6 → 6.3% |
| wheel | volatile | −0.12 | −0.10 | −0.16 | −0.28 | −0.02 | −5.9 → −5.2% |
| vrp_put_write | index | 0.49 | 0.51 | 0.50 | 0.25 | 0.47 | 3.4 → 3.5% |
| vrp_put_write | large cap | 0.36 | 0.33 | 0.28 | 0.22 | 0.41 | 2.7 → 2.7% |
| covered_call | index | 0.28 | 0.32 | 0.31 | 0.09 | 0.47 | 4.9 → 5.9% |
| covered_call | large cap | 0.13 | 0.17 | 0.14 | 0.00 | 0.41 | 3.0 → 3.7% |
| jade_lizard | index | −0.01 | 0.50 | 0.28 | 0.04 | 0.47 | 2.0 → 4.2% |
| jade_lizard | large cap | 0.03 | 0.59 | −0.18 | 0.18 | 0.41 | 2.1 → 6.8% |
| pmcc | index | −0.50 | 0.27 | 0.19 | 0.13 | 0.47 | −1.2 → 3.7% |
| calendar_spread | index | −1.29 | 0.20 | −0.20 | −0.01 | 0.47 | −4.1 → 3.0% |
| leaps_trend_call | index | 0.08 | 0.41 | 0.39 | 0.40 | 0.47 | 0.2 → 10.1% |
| long_straddle | index | 0.03 | 0.27 | 0.24 | 0.61 | 0.47 | 2.1 → 3.1% |
| bull_put_spread | index | −1.24 | −0.39 | −0.94 | −0.63 | 0.47 | 0.5 → 1.6% |
| iron_condor | index | −2.22 | −1.03 | −1.88 | −1.49 | 0.47 | −1.9 → 0.5% |
| iron_condor | large cap | −2.09 | −0.87 | −5.41 | −1.30 | 0.41 | −2.4 → 0.3% |
| filtered_iron_condor | index | −2.56 | −1.41 | −1.96 | −1.59 | 0.47 | −5.1 → −2.4% |
| collar / protective_put | index | 0.31 / 0.26 | 0.32 / 0.27 | 0.32 / 0.27 | 0.32 / 0.25 | 0.47 | ≈ unchanged |
| vrp_timing (no options) | index | 0.20 | 0.20 | 0.20 | n/a | 0.47 | control: only the cash yield moves |

Treat the absolute synthetic Sharpe levels as model-driven. The model's skew adds about 6-7 vol points to a 15-delta put on paths whose idiosyncratic moves are Gaussian. **Only the differences between columns tell you something.**

### 3.2 By VIX regime [synthetic]

Spreads widen with the VIX in the new model, so the advantage of the realistic costs shrinks as the VIX rises. Median ΔSharpe (real − flat), calm / normal / stressed:

- **CSP** (`delta=0.15; dte=14`, the lab's VRTX/BIIB/XBI/META config):
  - SPY +0.06 / +0.04 / 0.00
  - LCAP −0.01 / 0.00 / **−0.08**
  - LCAP CAGR +0.04 / −0.11 / **−0.71 pts**
- **CSP at its default of 30 DTE:**
  - LCAP +0.02 / +0.01 / −0.03
  - SPY +0.08 / +0.05 / +0.04
- **Short-dated single-name puts in a high-VIX regime are the only case where the new model is clearly dearer than the lab.** The cost is small: under 0.1 Sharpe.
- **Spreads** gain at every level. iron_condor on SPY: +1.15 / +1.40 / +1.63.

### 3.3 SPY by implied-vol premium [synthetic] (`out/synth_spy_ivrv.csv`)

Costs move SPY results by about 0.05 Sharpe. The vol premium moves them by about 0.4 per step:

| SPY, default params | Sharpe real at ATM/RV 0.94 / 1.03 / 1.13 | ΔSharpe from costs (real − flat) |
|---|---|---|
| cash_secured_put | 1.32 / 1.72 / 1.93 | +0.05 / +0.05 / +0.04 |
| vrp_put_write | 1.08 / 1.58 / 1.94 | +0.05 |
| wheel | 0.68 / 0.76 / 0.92 | +0.03 |
| covered_call | 0.30 / 0.48 / 0.63 (B&H 0.57) | +0.04 |
| iron_condor | −0.96 / −0.59 / −0.15 | +1.4 |
| filtered_iron_condor (lab config) | 0.31 / 0.71 / 1.17 | +0.7 |

The term structure (`real` vs `real_vix`) shifts SPY results by under ±0.1 Sharpe for single-leg strategies. Calendars move more: +0.3 to +0.8 Sharpe with the curve loaded.

### 3.4 Fill-fraction sensitivity [synthetic] (`out/synth_fill_sensitivity.csv`)

Paying the far side of every quote (k = 1) instead of the ORATS share:

- **Single-leg short premium loses little:** 0.01 to 0.1 Sharpe.
  - CSP: SPY 1.72 → 1.69, LCAP 1.04 → 0.96.
  - Wheel: LCAP 0.39 → 0.39.
- **Multi-leg trades collapse.** On LCAP:
  - iron_condor −0.87 → −5.41
  - bull_put_spread −1.36 → −5.81
  - filtered_iron_condor −1.73 → −5.29
  - jade_lizard 0.59 → −0.18

  The four-leg ORATS share of 0.53 means fills at about 3% of the width past mid. That is the most generous assumption in the PR, and the spread verdicts depend on it.

### 3.5 Stress scenarios [synthetic] (`out/stress_by_symbol.csv`)

The six bm-lab crash shapes × 4 seeds, about 3 years each, defaults. Median real − flat per scenario, across all option rows:

| Scenario | ΔCAGR (pts) | ΔSharpe |
|---|---|---|
| rates 2022 | +1.2 | +0.14 |
| chop | +1.3 | +0.18 |
| 2008 slow crash | +1.3 | +0.19 |
| tech crash | +1.5 | +0.19 |
| steady bull | +1.7 | +0.25 |
| 2020 V crash | +2.0 | +0.17 |

**Single-leg strategies.**

| Strategy, real − flat | SPY | QQQ | IWM | AAPL | TSLA |
|---|---|---|---|---|---|
| CSP | +0.09 | +0.03 | +0.03 | −0.02 | −0.02 |
| wheel | +0.03 | +0.02 | +0.02 | −0.01 | −0.01 |

**The lab's leveraged-ETF option rules** (TQQQ, SOXL and the rest) stay deeply negative either way:

- `momentum_calls`: CAGR −35% → −23%.
- `breakdown_puts`: −37% → −32%.
- At mid fills these two are still −5% and −19%.

They don't become worth trading.

## 4. Real prices [real]

**Data.** The offline cache from `wave2/real-data.md`: SPY, QQQ and IWM plus 10 single names, 2019-01-02 to 2026-08-28. ^VIX and ^VIX3M are real; ^VIX9D and ^VIX6M are missing. ^IRX is the FRED DGS3MO stand-in. Options are still model-priced.

**Walk-forward.** `bm_backtest::walk_forward_run`:

- 2 years in sample, 1 year out of sample, selected on Sharpe, using the standard grid.
- Trading starts 2020-01-02, so the out-of-sample period is **2022-01 to 2026-08: 4.65 years, one path**. It includes the 2022 bear market, then mostly a bull market.

**Correction applied.** The realistic-mode Sharpe is corrected for the risk-free-rate bias in §6.1: 0.00107 / vol is subtracted, an upper bound. Tables: `out/real_summary.csv`, `real_index.csv`, `real_singles*.csv`.

### 4.1 Default parameters over the out-of-sample windows (cleanest view of costs)

The walk-forward re-selects configs, which adds noise.

| Default params | SPY flat → real | QQQ flat → real | IWM flat → real |
|---|---|---|---|
| cash_secured_put | 1.37 → 1.45 | 1.26 → 1.31 | 1.74 → 1.80 |
| vrp_put_write | 1.40 → 1.50 | 1.96 → 2.09 | 0.82 → 0.88 |
| wheel | 1.59 → 1.70 | 1.53 → 1.57 | 1.33 → 1.37 |
| covered_call | 0.39 → 0.43 | 0.38 → 0.45 | 0.27 → 0.31 |
| jade_lizard | 0.28 → 0.97 | 0.76 → 0.83 | 0.91 → 1.15 |
| iron_condor | −2.40 → −0.33 | −2.86 → −0.49 | −1.78 → −0.16 |
| bull_put_spread | −2.84 → −0.31 | −3.65 → −0.74 | −1.57 → −0.61 |
| calendar_spread | −0.39 → −0.13 | −0.73 → 0.77 | −1.06 → 0.65 |
| long_straddle | 0.09 → −0.20 | 0.34 → 0.24 | −0.32 → −0.56 |
| B&H | 0.52 | 0.50 | 0.24 |

Default-parameter Sharpe over the 10 single names (AAPL MSFT AMZN GOOGL META TSLA NVDA VRTX BIIB MSTR), median:

- **cash_secured_put:** 0.87 → 0.88.
- **wheel:** 0.65 → 0.65.
- **Per name, these move by −0.01 to +0.05,** except MSFT CSP at +0.18. MSTR gains +0.05 on both, because the lab charged it 8%.

The default-parameter real-mode figures in this subsection are not corrected for §6.1. That bias is about 0.00107 / vol, roughly +0.015 Sharpe for SPY CSP at 7% vol, so small next to the differences shown.

### 4.2 Walk-forward, single names, with the IV/RV sensitivity

Median over the 10 names. Columns are Sharpe, with CAGR for the first three rows.

| Strategy | flat | real | k100 | rv100 (real costs, IV = 1.0 × RV) | B&H median 0.42 |
|---|---|---|---|---|---|
| cash_secured_put | 0.52 (10.5%) | 0.52 (10.3%) | 0.46 | **0.44 (9.1%)** | beats B&H: 5 / 5 / 3 / 4 of 10 |
| wheel | 0.61 (13.6%) | 0.54 (13.0%) | 0.45 | **0.39 (8.9%)** | 6 / 6 / 6 / 6 |
| jade_lizard | 0.26 (6.5%) | 0.70 (10.2%) | 0.00 | 0.22 (6.1%) | 2 / 6 / 2 / 3 |
| covered_call | 0.05 | 0.13 | 0.11 | 0.05 | 0 / 1 / 0 / 0 |
| vrp_put_write | −0.02 | −0.08 | −0.12 | −0.27 | 2 / 2 / 2 / 2 |
| pmcc | −0.27 | 0.78 | 0.45 | 0.17 | 0 / 7 / 4 / 4 |
| iron_condor | −1.20 | −0.30 | −1.56 | −0.60 | 0 / 1 / 0 / 0 |
| long_straddle | 0.41 | 0.73 | 0.57 | 1.09 | (long vol gains when IV is cut) |

On real prices, cutting the model's single-name IV by a tenth costs the wheel about 4.7 CAGR points (13.6% → 8.9%). It costs the CSP about 1.4 points (10.5% → 9.1%). Both end at or below buy-and-hold on Sharpe. The cost model by itself moved both by less than 0.1.

## 5. What this means for the lab's real-price † winners [estimate]

**Method** (`estimate.py`, `out/estimate_dagger_winners.csv`):

- **Coefficients.** For each lab row, a per-trade coefficient comes from the matching synthetic proxy: same strategy, same config, a symbol class and flat tier the lab charged.
  - IBB and XBI: LCAP at 2.5%.
  - The large caps: LCAP at 4%.
  - TSLA: WIDE at 4%.
  - IWM and DIA: IWM.
  - SPY: SPY.
- **Cost change:** ΔCAGR = median(real − flat) / median(trades per year) × the lab row's out-of-sample trades per year. ΔSharpe = ΔCAGR / the lab row's out-of-sample vol.
- **IV change:** the same calculation with rv100 − real. It is zero for SPY, which is priced off the VIX.

This is a linear scaling from synthetic markets. It is not a rerun of the lab.

| Lab row (OOS Sharpe, B&H) | Trades/yr | ΔSharpe, realistic spreads | ΔCAGR, IV 1.1→1.0 × RV | Est. Sharpe, both | Still beats B&H? |
|---|---|---|---|---|---|
| CSP IBB (0.84, 0.49) | 7.4 | −0.01 | −1.7 pts | 0.57 | yes |
| CSP VRTX (0.91, 0.58) | 11.6 | −0.01 | −1.5 | 0.78 | yes |
| CSP MSFT (0.88, 0.62) | 11.1 | +0.01 | −1.8 | 0.69 | yes |
| CSP AMZN (0.92, 0.67) | 12.5 | +0.01 | −2.0 | 0.70 | yes |
| CSP XBI (0.70, 0.52) | 11.4 | −0.01 | −1.5 | 0.54 | yes, barely |
| CSP BIIB (0.50, 0.33) | 11.6 | 0.00 | −1.5 | 0.41 | yes, barely |
| CSP IWM (0.53, 0.39) | 9.9 | +0.02 | −1.7 | 0.39 | tie |
| CSP META (0.64, 0.53) | 10.7 | 0.00 | −1.4 | 0.56 | yes, barely |
| wheel IWM (0.60, 0.39) | 10.0 | +0.02 | −1.3 | 0.52 | yes |
| wheel AAPL (0.96, 0.82) | 10.2 | 0.00 | −1.7 | 0.83 | barely |
| wheel TSLA (0.91, 0.79) | 9.0 | 0.00 | −2.1 | 0.84 | barely |
| wheel DIA (0.62, 0.51) | 11.2 | +0.03 | −1.5 | 0.48 | **no** |
| wheel GOOGL (0.92, 0.82) | 9.8 | 0.00 | −1.3 | 0.81 | **no** |
| wheel IBB (0.59, 0.49) | 10.1 | −0.01 | −1.7 | 0.43 | **no** |
| wheel BIIB (0.42, 0.33) | 14.0 | 0.00 | −2.1 | 0.31 | **no** |
| vrp_put_write SPY (0.72, 0.53) | 12.3 | +0.02 | 0 (VIX-priced) | 0.73 | yes |
| filtered_iron_condor SPY (0.78, 0.53) | 13.6 | +0.69 (+0.7 pts CAGR on 1% vol) | 0 | 1.47 | yes, but fill-sensitive (§3.4) |
| jade_lizard AMZN (0.73, 0.67) | 15.6 | +0.59 | −4.9 | 0.84 | uncertain: k100 erases it |

Across the 18 rows:

- **Spread change:** median +0.00 Sharpe, range −0.01 to +0.69.
- **IV change:** median −1.6 CAGR points and −0.12 Sharpe.
- **Four of the 18 rows drop below buy-and-hold on Sharpe.** Most others keep a margin of 0.05 to 0.2.

**Even this is an optimistic bound.** The research notes cite single-stock variance risk premia of about zero for S&P 100 names and *negative for sellers* for Nasdaq 100 names (Schürhoff and Ziegler). They also cite single-stock skew at 1/3 to 1/2 of the index's (Bakshi, Kapadia and Madan). The model still gives every single name the index skew, which adds about 6-7 vol points to a 15-delta put. A fair single-name model would cut more than the 1.1 → 1.0 step tested here.

## 6. Issues with the PR found along the way

### 6.1 Risk-free-rate mismatch in walk-forward and sweeps (bug)

- With `realistic_option_costs` on, the engine credits cash at the bond-equivalent yield (`Market::rate`).
- `stats::rf_series`, used by `walk_forward_run` (`robust.rs:236, 436`) and by sweeps, still uses the raw ^IRX discount rate.
- So every walk-forward or sweep statistic with the option on gains (BEY − d) of excess return: about +0.11%/yr at 2022-26 rates.
  - For a fully cash-funded, low-vol curve such as a filtered condor at 1-2% vol, that is +0.05 to +0.1 Sharpe.
  - An all-cash curve shows Sharpe ≈ 39.3. I saw this for `vrp_put_write` and `vrp_timing` on TSLA, NVDA and MSTR, which never trade.
- Single runs (`bm_backtest::run` metrics) are consistent and unaffected; `optrecheck cashcheck` confirms this.
- **Fix:** have `rf_series` take the same flag, or pass the engine's per-bar rate.

### 6.2 No wide or illiquid class

- `optcost.rs` has two classes: index ETFs at 0.25 and everything else at 1.0.
- The research proposal had mid-cap 1.6 and small or illiquid 2.5. They are not in the code.
- So MSTR, COIN, MARA and the rest get liquid-large-cap spreads, cheaper than the lab's flat 8%.
- In the synthetic data, WIDE's CSP goes from Sharpe −0.04 to 0.13 and its CAGR from −1.4% to +3.0% purely from this change.
- **This flatters exactly the names the notes call artifacts.** Add the classes, or keep the lab's 8% for those names, before trusting any volatile-name option row with the option on.
- IBB and XBI move the other way (lab ETF tier at 2.5% → single-name width), but only by −0.01 Sharpe.

### 6.3 Multi-leg fills are generous

- k = 0.53 for four legs means fills about 3% of the width past mid.
- All spread conclusions flip sign between that and the full spread (§3.4).
- Consider reporting spreads at two fill levels, or defaulting combos to k ≥ 0.65 until DoltHub or OptionsDX quotes calibrate it.

### 6.4 bm-lab can't turn the option on

- `crates/bm-lab` never sets `realistic_option_costs`, and there is no CLI flag for it.
- So the docs/lab tables can't be regenerated with the new costs without a small change, such as a `--realistic-options` flag passed through `lab.rs::base_request`.
- §4 used my own walk-forward through `bm_backtest::walk_forward_run` instead.

### 6.5 The single-name vol model is the real artifact, and the PR leaves it alone

- The note in `optmodel.rs` is accurate: with the option on, only SPY's vol changes.
- The research-note proposal for single names, which the PR does not implement:
  - `IV = RV20 × m_t × (1 + b(beta_var − 1))`, with `m_t` carrying the market's fear premium;
  - a flatter single-name skew;
  - earnings event variance.
- **That, not spreads, is what decides whether the single-name wheel and CSP rows are real.**

## 7. Verdict by strategy

| Strategy | Index ETFs | Single names |
|---|---|---|
| cash_secured_put | **Keeps its edge.** Costs +0.05 Sharpe; survives full-spread fills. Real SPY default 1.45 vs B&H 0.52. | Keeps an edge only while the model's 1.1 × RV premium and index skew are in. At IV = RV, real-price median Sharpe 0.44 vs B&H 0.42. **Model-dependent.** |
| wheel | **Keeps its edge.** Real SPY 1.70, IWM 1.37 default. | **Loses it at IV = RV.** Real median 0.39 vs B&H 0.42; 4 of 7 single-name or ETF † rows fall to about B&H [estimate]. |
| vrp_put_write | **Keeps its edge on SPY.** Real 1.50 default, 0.91 walk-forward median; unaffected by single-name IV. | Seldom trades on single names. No edge (real median −0.08). |
| covered_call | Below B&H before and after (synthetic 0.32 vs 0.47; real 0.43 vs 0.52 SPY). Not worth it. | Near zero; zero at IV = RV. Not worth it. |
| jade_lizard | Flips from about 0 to 0.3-1.0 Sharpe with the new costs, but full-spread fills take most of it back. **Unproven.** | Same: 0.70 real, 0.00 at k100, 0.22 at IV = RV. **Unproven.** |
| filtered_iron_condor, iron_condor, bull_put_spread, butterflies | Improve by 0.5 to 2.5 Sharpe but stay ≤ 0 by default, except the lab's tuned filtered condor on SPY. **Fill-assumption-driven; don't promote.** | Same, and worse at k100. |
| calendar_spread, pmcc, leaps_trend_call | Large gains from the removed $0.025 floor and cheaper legs. Some go positive on real prices (QQQ and IWM calendars about 0.7). Untested against real quotes. **Treat as unknown.** | Same. |
| long_straddle | Sharpe about 0.3 on indexes. | Rises when IV is cut (the mirror of the sellers). Not an edge claim. |
| collar, protective_put | Unchanged, below B&H. | Unchanged, below B&H. |
| vrp_timing (no options) | Unchanged; control. | Unchanged. |

## 8. Reproduce

All runs use 4 threads or fewer.

```sh
# build (scratch crate depends on wt-opts by path; the target dir is outside the repo)
cd /mnt/project-files/beefmaster-research/wave2/scripts/options/optrecheck
CARGO_TARGET_DIR=/home/claude/scratch-opts-target cargo build --release -j 4
cd .. && sh run_all.sh        # about 35 min on this box (effectively one core)
python3 analyze.py synth; python3 analyze.py regime; python3 analyze.py ivrv
python3 analyze.py rv; python3 analyze.py stress; python3 analyze.py k
python3 headline.py; python3 real_report.py; python3 estimate.py
```

| Path (under `wave2/scripts/options/`) | What it is |
|---|---|
| `optrecheck/src/main.rs` | Generator, job runner and the `synth`, `stress`, `real`, `check` and `cashcheck` modes |
| `bm-backtest-patched/` | Copy of the PR's bm-backtest. Its one change is that `BM_RV_MULT` overrides the 1.1 single-name IV/RV multiplier. |
| `out/*.csv` | Raw rows and summaries named above |
| `/home/claude/bin/bm-lab-opts` | The PR's bm-lab binary, built as asked. Not used for the numbers here, because bm-lab can't set the option (§6.4). |

## Caveats

- **Synthetic markets have no real smile dynamics.** Single-name idiosyncratic moves are Gaussian apart from earnings gaps. Absolute Sharpe levels are inflated by the model's skew premium. Use the deltas.
- **Real prices cover 7.7 years, with one 4.65-year out-of-sample path**, mostly a bull market after 2022. The large caps are today's survivors. The options are still model-priced.
- **No early assignment, dividends per symbol, pin risk or earnings event vol** in the option model, as the research notes list.
- **The estimates in §5 scale linearly with trade count** from proxies whose vol and price differ from the real names.
