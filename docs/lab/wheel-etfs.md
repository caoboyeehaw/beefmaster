# Does the IWM wheel hold beyond IWM? (2026-12-09)

The research crew's best sheet was an IWM wheel: Sharpe 1.25 vs 0.28 for holding IWM,
2020-12 to 2026-12, with fixed settings (15-delta put, 30-delta call, 30 days, calls allowed
below basis). This run checks it walk-forward on 30 ETFs, over each fund's full history
(back to 2002 where data exists), next to plain cash-secured puts and covered calls.

```bash
cargo run --release -p bm-app --bin bm-lab -- --universe custom \
  --symbols IWM,IJR,VB,IWN,IWO,SCHA,MDY,IJH,DIA,SPY,QQQ,XLU,XLP,XLV,XLF,XLE,XLI,XLB,XLK,KRE,XRT,XBI,EEM,EFA,FXI,EWZ,GLD,SLV,TLT,HYG \
  --strategies wheel,cash_secured_put,covered_call --out docs/lab/wheel
```

`--universe custom` (new) tests exactly the `--symbols` list. Method as the main lab: tune on
3 years, trade the next year, roll forward; score only the traded years. Tables:
[wheel/tables_custom.md](wheel/tables_custom.md), raw rows [wheel/custom.csv](wheel/custom.csv).

## Results (selected on Sharpe, median across symbols)

| Group | Strategy | Median OOS Sharpe | Beats B&H Sharpe | Median max DD (B&H) |
|---|---|---|---|---|
| Small/mid caps (8) | wheel | 0.50 | 6/8 | 37% (58%) |
| Small/mid caps (8) | cash-secured put | 0.53 | 6/8 | 30% (58%) |
| Small/mid caps (8) | covered call | 0.39 | 3/8 | 38% (58%) |
| Sectors, intl, bonds, metals (18) | wheel | 0.54 | 15/18 | 33% (55%) |
| Sectors, intl, bonds, metals (18) | cash-secured put | 0.52 | 16/18 | 28% (55%) |
| Sectors, intl, bonds, metals (18) | covered call | 0.33 | 5/18 | 33% (55%) |

All 30: wheel 0.51 and cash-secured put 0.52 vs 0.42 buy-and-hold; covered call 0.36 loses.

### The small caps, wheel walk-forward

| ETF | OOS from | OOS Sharpe | B&H Sharpe | Fixed IWM settings | CAGR (B&H) | Max DD (B&H) |
|---|---|---|---|---|---|---|
| IWM | 2005 | 0.60 | 0.39 | 0.44 | 9.1% (8.6%) | 37% (59%) |
| IWO | 2005 | 0.73 | 0.40 | 0.63 | 10.1% (9.0%) | 37% (58%) |
| IJH | 2014 | 0.66 | 0.48 | 0.64 | 9.9% (10.1%) | 36% (42%) |
| IJR | 2006 | 0.46 | 0.43 | 0.50 | 6.6% (9.5%) | 43% (58%) |
| IWN | 2005 | 0.43 | 0.36 | 0.65 | 6.9% (7.8%) | 44% (62%) |
| MDY | 2005 | 0.45 | 0.44 | 0.54 | 7.2% (9.4%) | 36% (55%) |
| VB | 2009 | 0.50 | 0.63 | 0.76 | 6.8% (13.5%) | 39% (42%) |
| SCHA | 2020 | 0.33 | 0.52 | 0.62 | 6.4% (12.8%) | 25% (31%) |

"Fixed IWM settings" is the research sheet's config (also the catalog default) run over the
same years with no tuning.

## What it says

- **The 1.25 was the 2020-2026 window, not the wheel.** Over 2005-2026 the same fixed settings
  on IWM give Sharpe 0.44, and the walk-forward pick 0.60, against 0.39 for holding. The
  drawdown was 37% (2008 and 2020), not 13%.
- **The edge is real but modest and generic.** Selling 15-delta puts beats holding on Sharpe in
  about 3 of 4 ETFs, mostly by cutting drawdown, while giving up CAGR. Nothing about small
  caps stands out: sectors and international funds do as well.
- **Puts alone are as good as the wheel.** Cash-secured puts matched the wheel's Sharpe with
  smaller drawdowns. Covered calls lose to holding on most funds.
- **Tuning does not help.** The untuned defaults beat the walk-forward pick on 20 of 30 for
  the wheel and 21 of 30 for puts. The put delta that wins almost every fold is the lowest
  on the grid (0.15), so pick that and stop tuning.
- **Do not trust TLT (2.81) and GLD (2.20).** The model gives every underlying the same
  equity-style put skew, so 15-delta puts on bonds and gold are priced richer than their real
  markets usually price them. Treat these two as model artifacts.

## Check on the option-price model

Non-SPY options are priced from 1.1 x trailing 20-day realised vol. Compared with real CBOE
implied-vol indexes on the same days (0.9 x index, as the model uses for SPY), the model's
at-the-money vol ratio has a median of 0.94 for SPY (VIX), 0.99 for QQQ (VXN), 0.92 for DIA
(VXD), 1.02 for GLD (GVZ) and 1.01 for USO (OVX). So the at-the-money level is close to real,
and if anything slightly cheap (conservative for sellers) on equity indexes. Yahoo has no
Russell 2000 vol index (^RVX), so IWM could not be checked directly. The skew remains the
unverified part, which is why TLT and GLD are flagged.

## Cash-secured puts by period (why five-year sheets look so good)

The research crew tests 2021-12 to 2026-12 by default. Over that window a 15-delta, 30-day
cash-secured put shows Sharpe 1.6 to 2.4 with drawdowns of 3% to 7%. The same rule over other
windows (each benchmarked against its own ETF):

| ETF | 2006-2026 | 2006-2012 | 2013-2019 | 2020-2021 | 2021-2026 |
|---|---|---|---|---|---|
| SPY | 0.71 (DD 23%) | 0.42 (23%) | 1.44 (5%) | 0.27 (17%) | 1.62 (3%) |
| XLV | 0.75 (20%) | 0.16 (20%) | 2.22 (4%) | 0.78 (9%) | 2.41 (3%) |
| EFA | 0.51 (26%) | 0.22 (26%) | 1.22 (5%) | 0.03 (22%) | 1.67 (5%) |
| XRT | 0.79 (24%) | 0.44 (24%) | 1.50 (6%) | 0.32 (22%) | 1.82 (7%) |

Put selling earns steadily in calm markets and gives a large share back in a crash (2008, 2020).
The last five years held no crash, so every five-year put sheet overstates the edge. Plan on
Sharpe 0.5 to 0.8 and a 20% to 26% drawdown over a full cycle, not 2.
