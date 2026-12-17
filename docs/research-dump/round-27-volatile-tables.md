# Tables: do high-Sharpe strategies work better on volatile stocks?

> Filed from the wave 2 research workspace on 17 December 2026. Scripts, CSVs and caches it names were in that workspace and are not in the repo; no price data is committed. The summary of this round is `round-27`.

Score: `sharpe`-selected walk-forward rows. Single-symbol rows de-duplicated across universes (1253 strategy x symbol rows; 0 duplicates disagreed). SPY B&H 2005-2026: Sharpe 0.53, CAGR 10.5%, vol 18.9%.

Monthly S&P approximation of SPY fold returns (used only off the 2005 calendar): median abs error 2.5%, max 9.2% per fold against the exact SPY folds.


#### All dates (each row on its own history)

| family | class | rows | Sharpe med | mean ± SE | row SE | CAGR | max DD | Calmar | B&H Sharpe | B&H CAGR | B&H DD | beat B&H Sharpe | folds beat B&H | folds beat SPY | worst fold (med / min) | B&H worst fold |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| trend | index | 30 | 0.36 | 0.33 ± 0.04 | 0.22 | 5.1% | 22.9% | 0.20 | 0.53 | 10.5% | 53.4% | 3% | 18% | 21% | -14% / -28% | -32% |
| trend | mega_tech | 72 | 0.53 | 0.52 ± 0.03 | 0.24 | 11.4% | 41.4% | 0.30 | 0.73 | 23.2% | 72.2% | 19% | 28% | 42% | -22% / -51% | -49% |
| trend | bio_etf | 12 | 0.25 | 0.26 ± 0.03 | 0.24 | 4.4% | 41.1% | 0.10 | 0.50 | 12.5% | 51.9% | 0% | 30% | 32% | -18% / -33% | -35% |
| trend | biotech | 48 | 0.13 | 0.02 ± 0.07 | 0.22 | 1.2% | 59.6% | 0.02 | 0.40 | 3.7% | 72.0% | 12% | 36% | 32% | -32% / -88% | -45% |
| trend | highrisk | 60 | 0.34 | 0.33 ± 0.06 | 0.58 | 7.3% | 50.8% | 0.19 | 0.57 | 15.3% | 69.6% | 10% | 40% | 34% | -25% / -78% | -43% |
| mean_reversion | index | 24 | 0.41 | 0.40 ± 0.04 | 0.22 | 5.2% | 20.4% | 0.28 | 0.53 | 10.5% | 53.4% | 25% | 29% | 25% | -10% / -33% | -32% |
| mean_reversion | mega_tech | 48 | 0.43 | 0.40 ± 0.04 | 0.24 | 7.6% | 39.9% | 0.20 | 0.73 | 23.2% | 72.2% | 12% | 30% | 40% | -20% / -54% | -49% |
| mean_reversion | bio_etf | 8 | 0.39 | 0.35 ± 0.06 | 0.24 | 5.7% | 22.4% | 0.25 | 0.50 | 12.5% | 51.9% | 12% | 41% | 28% | -9% / -24% | -35% |
| mean_reversion | biotech | 32 | 0.09 | 0.10 ± 0.06 | 0.22 | 1.5% | 40.6% | 0.07 | 0.40 | 3.7% | 72.0% | 12% | 42% | 32% | -20% / -74% | -45% |
| mean_reversion | highrisk | 40 | 0.04 | 0.00 ± 0.08 | 0.58 | -1.3% | 47.4% | -0.02 | 0.57 | 15.3% | 69.6% | 0% | 41% | 30% | -26% / -73% | -43% |
| vol_targeting | index | 13 | 0.61 | 0.58 ± 0.04 | 0.23 | 9.2% | 30.2% | 0.32 | 0.54 | 11.6% | 51.9% | 46% | 22% | 31% | -15% / -27% | -28% |
| vol_targeting | mega_tech | 12 | 0.59 | 0.66 ± 0.09 | 0.25 | 11.7% | 34.0% | 0.35 | 0.73 | 23.2% | 72.2% | 42% | 31% | 53% | -19% / -46% | -49% |
| vol_targeting | bio_etf | 2 | 0.37 | 0.37 ± 0.06 | 0.24 | 6.7% | 41.8% | 0.18 | 0.50 | 12.5% | 51.9% | 0% | 22% | 41% | -27% / -40% | -35% |
| vol_targeting | biotech | 8 | 0.34 | 0.25 ± 0.11 | 0.23 | 7.8% | 38.5% | 0.14 | 0.40 | 3.7% | 72.0% | 38% | 42% | 39% | -21% / -42% | -45% |
| vol_targeting | highrisk | 10 | 0.57 | 0.60 ± 0.13 | 0.61 | 13.0% | 22.6% | 0.58 | 0.57 | 15.3% | 69.6% | 40% | 53% | 39% | -6% / -39% | -43% |
| calendar | index | 10 | 0.37 | 0.39 ± 0.05 | 0.22 | 6.0% | 34.3% | 0.18 | 0.53 | 10.5% | 53.4% | 0% | 29% | 27% | -19% / -33% | -32% |
| calendar | mega_tech | 24 | 0.49 | 0.48 ± 0.04 | 0.23 | 11.9% | 61.4% | 0.18 | 0.73 | 23.2% | 72.2% | 17% | 34% | 47% | -36% / -72% | -49% |
| calendar | bio_etf | 4 | 0.28 | 0.25 ± 0.04 | 0.24 | 4.9% | 36.9% | 0.14 | 0.50 | 12.5% | 51.9% | 0% | 28% | 27% | -25% / -45% | -35% |
| calendar | biotech | 16 | 0.12 | 0.09 ± 0.07 | 0.22 | -3.9% | 69.5% | -0.05 | 0.40 | 3.7% | 72.0% | 6% | 43% | 39% | -43% / -84% | -45% |
| calendar | highrisk | 20 | 0.26 | 0.26 ± 0.10 | 0.59 | 1.2% | 76.1% | 0.02 | 0.57 | 15.3% | 69.6% | 15% | 46% | 41% | -44% / -80% | -43% |
| option_selling † | index | 54 | -0.01 | -0.05 ± 0.08 | 0.23 | 1.9% | 23.2% | 0.17 | 0.53 | 10.5% | 53.4% | 13% | 26% | 22% | -9% / -42% | -32% |
| option_selling † | mega_tech | 120 | -0.32 | -0.45 ± 0.10 | 0.33 | 0.5% | 30.4% | 0.04 | 0.60 | 20.5% | 64.4% | 9% | 30% | 23% | -12% / -65% | -39% |
| option_selling † | bio_etf | 20 | -0.30 | -0.21 ± 0.16 | 0.26 | 0.7% | 22.2% | 0.05 | 0.50 | 12.4% | 51.9% | 20% | 35% | 20% | -12% / -30% | -35% |
| option_selling † | biotech | 80 | -0.57 | -0.57 ± 0.11 | 0.27 | -0.3% | 38.0% | -0.01 | 0.40 | 3.7% | 72.0% | 14% | 41% | 24% | -18% / -82% | -45% |
| option_selling † | highrisk | 90 | -1.03 | -0.84 ± 0.13 | 0.68 | -1.5% | 26.7% | -0.07 | 0.57 | 17.9% | 64.3% | 12% | 44% | 17% | -11% / -67% | -32% |
| option_buying † | index | 45 | -0.18 | -0.22 ± 0.09 | 0.23 | -0.1% | 36.4% | -0.00 | 0.53 | 10.5% | 53.4% | 2% | 25% | 21% | -16% / -66% | -32% |
| option_buying † | mega_tech | 108 | -0.26 | -0.42 ± 0.07 | 0.32 | -1.9% | 61.7% | -0.04 | 0.60 | 20.5% | 64.4% | 1% | 28% | 20% | -28% / -73% | -39% |
| option_buying † | bio_etf | 18 | -0.49 | -0.51 ± 0.11 | 0.25 | -2.6% | 61.8% | -0.05 | 0.50 | 12.4% | 51.9% | 0% | 26% | 17% | -19% / -59% | -35% |
| option_buying † | biotech | 72 | -0.36 | -0.55 ± 0.09 | 0.24 | -4.1% | 65.0% | -0.07 | 0.40 | 3.7% | 72.0% | 4% | 36% | 22% | -34% / -90% | -45% |
| option_buying † | highrisk | 81 | -1.00 | -1.03 ± 0.09 | 0.66 | -9.8% | 57.4% | -0.22 | 0.57 | 17.9% | 64.3% | 1% | 36% | 8% | -31% / -76% | -32% |
| option_hedge † | index | 10 | 0.35 | 0.33 ± 0.05 | 0.22 | 5.2% | 33.8% | 0.15 | 0.53 | 10.5% | 53.4% | 0% | 10% | 14% | -24% / -38% | -32% |
| option_hedge † | mega_tech | 24 | 0.35 | 0.31 ± 0.05 | 0.32 | 7.8% | 40.5% | 0.18 | 0.60 | 20.5% | 64.4% | 0% | 22% | 33% | -21% / -51% | -39% |
| option_hedge † | bio_etf | 4 | 0.26 | 0.22 ± 0.04 | 0.24 | 4.5% | 49.5% | 0.09 | 0.50 | 12.4% | 51.9% | 0% | 19% | 34% | -28% / -41% | -35% |
| option_hedge † | biotech | 16 | 0.09 | -0.06 ± 0.11 | 0.22 | 1.4% | 46.9% | 0.02 | 0.40 | 3.7% | 72.0% | 0% | 33% | 30% | -24% / -67% | -45% |
| option_hedge † | highrisk | 18 | -0.17 | -0.04 ± 0.14 | 0.60 | 1.4% | 27.5% | 0.05 | 0.57 | 17.9% | 64.3% | 0% | 40% | 19% | -8% / -34% | -32% |

#### Matched dates: the 22 yearly folds 2005-01-03 to 2026-12-08 only

| family | class | rows | Sharpe med | mean ± SE | row SE | CAGR | max DD | Calmar | B&H Sharpe | B&H CAGR | B&H DD | beat B&H Sharpe | folds beat B&H | folds beat SPY | worst fold (med / min) | B&H worst fold |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| trend | index | 18 | 0.39 | 0.37 ± 0.04 | 0.22 | 5.2% | 22.2% | 0.26 | 0.53 | 10.5% | 53.4% | 6% | 15% | 23% | -15% / -28% | -33% |
| trend | mega_tech | 42 | 0.50 | 0.51 ± 0.04 | 0.23 | 10.8% | 44.4% | 0.24 | 0.62 | 20.2% | 70.8% | 26% | 31% | 42% | -25% / -51% | -56% |
| trend | biotech | 30 | 0.23 | 0.21 ± 0.04 | 0.22 | 2.4% | 66.0% | 0.06 | 0.41 | 7.1% | 76.2% | 3% | 34% | 35% | -34% / -88% | -42% |
| trend | highrisk | 6 | 0.48 | 0.50 ± 0.06 | 0.23 | 11.7% | 66.6% | 0.18 | 0.45 | 11.6% | 89.3% | 50% | 39% | 44% | -31% / -62% | -70% |
| mean_reversion | index | 15 | 0.39 | 0.40 ± 0.05 | 0.22 | 4.6% | 18.0% | 0.28 | 0.53 | 10.5% | 53.4% | 27% | 25% | 27% | -10% / -33% | -33% |
| mean_reversion | mega_tech | 28 | 0.37 | 0.39 ± 0.04 | 0.22 | 6.9% | 39.9% | 0.18 | 0.62 | 20.2% | 70.8% | 14% | 32% | 42% | -21% / -54% | -56% |
| mean_reversion | biotech | 20 | 0.19 | 0.21 ± 0.04 | 0.22 | 3.5% | 42.8% | 0.08 | 0.41 | 7.1% | 76.2% | 10% | 40% | 33% | -30% / -74% | -42% |
| mean_reversion | highrisk | 4 | 0.16 | 0.16 ± 0.02 | 0.21 | 2.2% | 50.8% | 0.05 | 0.45 | 11.6% | 89.3% | 0% | 38% | 39% | -31% / -73% | -70% |
| vol_targeting | index | 6 | 0.60 | 0.62 ± 0.02 | 0.23 | 9.6% | 28.4% | 0.31 | 0.53 | 10.5% | 53.4% | 83% | 23% | 33% | -15% / -27% | -33% |
| vol_targeting | mega_tech | 7 | 0.57 | 0.62 ± 0.12 | 0.23 | 10.8% | 34.3% | 0.32 | 0.62 | 20.2% | 70.8% | 43% | 32% | 53% | -21% / -46% | -56% |
| vol_targeting | biotech | 5 | 0.38 | 0.39 ± 0.11 | 0.22 | 7.9% | 41.9% | 0.15 | 0.41 | 7.1% | 76.2% | 40% | 38% | 41% | -23% / -42% | -42% |
| vol_targeting | highrisk | 1 | 0.23 | 0.23 ±  | 0.22 | 4.4% | 60.8% | 0.07 | 0.45 | 11.6% | 89.3% | 0% | 36% | 36% | -39% / -39% | -70% |
| calendar | index | 6 | 0.35 | 0.35 ± 0.03 | 0.22 | 5.9% | 41.4% | 0.14 | 0.53 | 10.5% | 53.4% | 0% | 27% | 27% | -21% / -31% | -33% |
| calendar | mega_tech | 14 | 0.39 | 0.40 ± 0.04 | 0.22 | 8.9% | 66.3% | 0.14 | 0.62 | 20.2% | 70.8% | 14% | 35% | 45% | -42% / -68% | -56% |
| calendar | biotech | 10 | 0.25 | 0.23 ± 0.05 | 0.22 | 3.6% | 80.7% | 0.06 | 0.41 | 7.1% | 76.2% | 0% | 43% | 41% | -46% / -84% | -42% |
| calendar | highrisk | 2 | 0.20 | 0.20 ± 0.23 | 0.22 | 2.5% | 89.2% | 0.03 | 0.45 | 11.6% | 89.3% | 0% | 41% | 41% | -58% / -59% | -70% |
| option_selling † | index | 33 | -0.03 | -0.05 ± 0.10 | 0.23 | 1.7% | 24.0% | 0.16 | 0.53 | 10.5% | 53.4% | 12% | 23% | 24% | -10% / -29% | -33% |
| option_selling † | mega_tech | 40 | -0.71 | -0.52 ± 0.12 | 0.24 | -0.2% | 41.9% | -0.01 | 0.54 | 15.3% | 80.8% | 2% | 35% | 23% | -19% / -62% | -57% |
| option_selling † | biotech | 50 | -0.52 | -0.40 ± 0.10 | 0.23 | -0.3% | 42.2% | -0.01 | 0.41 | 7.1% | 76.2% | 8% | 39% | 25% | -22% / -82% | -42% |
| option_buying † | index | 27 | -0.20 | -0.21 ± 0.10 | 0.22 | 0.3% | 36.4% | 0.02 | 0.53 | 10.5% | 53.4% | 4% | 21% | 22% | -16% / -64% | -33% |
| option_buying † | mega_tech | 36 | -0.40 | -0.42 ± 0.09 | 0.22 | -2.2% | 69.9% | -0.04 | 0.54 | 15.3% | 80.8% | 0% | 31% | 20% | -32% / -72% | -57% |
| option_buying † | biotech | 45 | -0.02 | -0.21 ± 0.07 | 0.22 | -1.2% | 81.2% | -0.03 | 0.41 | 7.1% | 76.2% | 2% | 35% | 23% | -37% / -90% | -42% |
| option_hedge † | index | 6 | 0.35 | 0.35 ± 0.02 | 0.22 | 5.2% | 35.5% | 0.15 | 0.53 | 10.5% | 53.4% | 0% | 8% | 17% | -25% / -38% | -33% |
| option_hedge † | mega_tech | 8 | 0.13 | 0.17 ± 0.06 | 0.21 | 2.5% | 54.5% | 0.06 | 0.54 | 15.3% | 80.8% | 0% | 25% | 31% | -31% / -51% | -57% |
| option_hedge † | biotech | 10 | 0.10 | 0.13 ± 0.06 | 0.21 | 1.9% | 57.4% | 0.05 | 0.41 | 7.1% | 76.2% | 0% | 31% | 33% | -26% / -67% | -42% |

#### Paired on matched dates: Sharpe of the same strategy on a volatile name minus on SPY (22 folds)

| family | class | pairs | mean dSharpe ± SE | name beats SPY-version on Sharpe | mean dCAGR |
|---|---|---|---|---|---|
| trend | mega_tech | 42 | 0.16 ± 0.04 | 74% | 6.5% |
| trend | biotech | 30 | -0.14 ± 0.04 | 23% | -2.8% |
| trend | highrisk | 6 | 0.16 ± 0.13 | 50% | 8.5% |
| mean_reversion | mega_tech | 28 | -0.12 ± 0.04 | 36% | 2.3% |
| mean_reversion | biotech | 20 | -0.30 ± 0.05 | 15% | -3.1% |
| mean_reversion | highrisk | 4 | -0.34 ± 0.10 | 0% | -3.2% |
| vol_targeting | mega_tech | 7 | 0.04 ± 0.12 | 43% | 3.7% |
| vol_targeting | biotech | 5 | -0.20 ± 0.11 | 20% | -0.0% |
| vol_targeting | highrisk | 1 | -0.35 ±  | 0% | -3.9% |
| calendar | mega_tech | 14 | 0.04 ± 0.05 | 57% | 4.1% |
| calendar | biotech | 10 | -0.13 ± 0.05 | 30% | -5.0% |
| calendar | highrisk | 2 | -0.16 ± 0.29 | 50% | -3.2% |
| option_selling † | mega_tech | 40 | -0.59 ± 0.11 | 20% | -1.5% |
| option_selling † | biotech | 50 | -0.48 ± 0.09 | 30% | -1.7% |
| option_buying † | mega_tech | 36 | -0.18 ± 0.09 | 39% | -2.7% |
| option_buying † | biotech | 45 | 0.03 ± 0.08 | 51% | -2.0% |
| option_hedge † | mega_tech | 8 | -0.14 ± 0.05 | 12% | -0.8% |
| option_hedge † | biotech | 10 | -0.18 ± 0.06 | 20% | -2.2% |

#### Buy-and-hold by class (all dates)

| class | names | B&H Sharpe med | B&H CAGR med | B&H vol med | B&H max DD med | SPY CAGR on same windows (med) |
|---|---|---|---|---|---|---|
| index | 5 | 0.53 | 10.5% | 18.9% | 53.4% | 10.5% |
| mega_tech | 12 | 0.73 | 23.2% | 40.0% | 72.2% | 10.5% |
| bio_etf | 2 | 0.50 | 12.5% | 27.8% | 51.9% | 11.9% |
| biotech | 8 | 0.40 | 3.7% | 53.6% | 72.0% | 10.5% |
| highrisk | 10 | 0.57 | 15.3% | 72.1% | 69.6% | 15.7% |

#### Basket strategies by universe (stock-only)

| family | strategy | universe | symbols | years | Sharpe ± SE | CAGR | max DD | Calmar | B&H(1/N) Sharpe | B&H CAGR | folds beat B&H | worst fold |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hold | equal_weight | highrisk | COIN+MSTR+PLTR+SMCI+MARA+RI... | 2.6 | 0.44 ± 0.65 | 14.4% | 48.3% | 0.30 | 0.44 | 14.4% | 0% | -26% |
| hold | equal_weight | highrisk | MSTR+SMCI+MARA | 9.6 | 0.74 ± 0.36 | 36.2% | 76.4% | 0.47 | 0.74 | 36.2% | 0% | -47% |
| hold | equal_weight | highvol | SPY+NVDA+QQQ+MU+AMD+AAPL+TS... | 9.6 | 0.99 ± 0.39 | 29.7% | 41.1% | 0.72 | 0.99 | 29.7% | 0% | -5% |
| hold | equal_weight | biotech | XBI+IBB+MRNA+VRTX+REGN+BIIB... | 3.0 | 0.46 ± 0.61 | 15.6% | 46.2% | 0.34 | 0.46 | 15.6% | 0% | -24% |
| hold | equal_weight | biotech | XBI+IBB+VRTX+REGN+BIIB+NVAX... | 15.8 | 0.71 ± 0.28 | 22.2% | 46.5% | 0.48 | 0.71 | 22.2% | 0% | -22% |
| hold | equal_weight | largecap | AAPL+MSFT+AMZN+INTC+CSCO+OR... | 21.9 | 0.66 ± 0.24 | 15.2% | 60.5% | 0.25 | 0.66 | 15.2% | 0% | -36% |
| hold | equal_weight | index | SPY+QQQ+IWM+DIA | 21.5 | 0.55 ± 0.23 | 11.2% | 54.1% | 0.21 | 0.55 | 11.2% | 0% | -31% |
| hold | equal_weight | assets | SPY+EFA+IEF+VNQ+GLD | 17.0 | 0.63 ± 0.27 | 8.1% | 22.3% | 0.36 | 0.63 | 8.1% | 0% | -13% |
| hold | equal_weight | tech | AAPL+MSFT+NVDA+GOOGL+AMZN+M... | 9.6 | 1.04 ± 0.40 | 34.1% | 46.6% | 0.73 | 1.04 | 34.1% | 0% | -8% |
| hold | permanent_portfolio | assets | SPY+TLT+GLD+SHY | 17.0 | 0.67 ± 0.27 | 6.3% | 18.5% | 0.34 | 0.68 | 6.3% | 47% | -13% |
| hold | sixty_forty | assets | SPY+TLT | 19.0 | 0.64 ± 0.25 | 8.3% | 31.3% | 0.27 | 0.62 | 7.5% | 68% | -10% |
| mean_reversion | pairs_ratio_reversion | pairs | EFA+EEM | 18.6 | 0.20 ± 0.23 | 3.5% | 44.9% | 0.08 | 0.24 | 4.3% | 47% | -21% |
| mean_reversion | pairs_ratio_reversion | pairs | EWA+EWC | 21.9 | 0.30 ± 0.22 | 5.3% | 34.0% | 0.16 | 0.36 | 7.6% | 27% | -12% |
| mean_reversion | pairs_ratio_reversion | pairs | GLD+SLV | 15.6 | 0.28 ± 0.26 | 5.3% | 42.5% | 0.12 | 0.17 | 2.7% | 69% | -22% |
| mean_reversion | pairs_ratio_reversion | pairs | SPY+IWM | 21.5 | 0.33 ± 0.22 | 6.1% | 42.6% | 0.14 | 0.47 | 9.8% | 27% | -11% |
| mean_reversion | pairs_ratio_reversion | pairs | TLT+IEF | 19.0 | 0.15 ± 0.23 | 2.3% | 21.9% | 0.11 | 0.20 | 3.1% | 37% | -9% |
| mean_reversion | pairs_ratio_reversion | pairs | XLP+XLU | 21.9 | 0.40 ± 0.22 | 6.4% | 32.6% | 0.20 | 0.55 | 9.4% | 27% | -17% |
| mean_reversion | st_reversal | highrisk | COIN+MSTR+PLTR+SMCI+MARA+RI... | 2.6 | 0.08 ± 0.62 | -13.5% | 84.6% | -0.16 | 0.44 | 14.4% | 33% | -73% |
| mean_reversion | st_reversal | highvol | SPY+NVDA+QQQ+MU+AMD+AAPL+TS... | 9.6 | 0.69 ± 0.36 | 23.3% | 58.7% | 0.40 | 0.99 | 29.7% | 10% | -23% |
| mean_reversion | st_reversal | biotech | XBI+IBB+MRNA+VRTX+REGN+BIIB... | 3.0 | -0.07 ± 0.58 | -20.7% | 88.1% | -0.23 | 0.46 | 15.6% | 33% | -62% |
| mean_reversion | st_reversal | biotech | XBI+IBB+VRTX+REGN+BIIB+NVAX... | 15.8 | 0.31 ± 0.26 | 5.2% | 70.7% | 0.07 | 0.71 | 22.2% | 38% | -42% |
| mean_reversion | st_reversal | largecap | AAPL+MSFT+AMZN+INTC+CSCO+OR... | 21.9 | 0.45 ± 0.22 | 11.0% | 60.1% | 0.18 | 0.66 | 15.2% | 36% | -21% |
| mean_reversion | st_reversal | tech | AAPL+MSFT+NVDA+GOOGL+AMZN+M... | 9.6 | 0.51 ± 0.34 | 16.1% | 75.5% | 0.21 | 1.04 | 34.1% | 30% | -36% |
| trend | dual_momentum | highrisk | PLTR+MSTR+AGG | 3.7 | 1.12 ± 0.66 | 80.8% | 48.5% | 1.67 | 1.23 | 61.5% | 75% | -0% |
| trend | dual_momentum | highrisk | MSTR+SMCI+AGG | 14.7 | 0.61 ± 0.28 | 22.4% | 75.6% | 0.30 | 0.64 | 19.6% | 60% | -34% |
| trend | dual_momentum | highvol | SPY+NVDA+AGG | 18.0 | 0.79 ± 0.27 | 25.7% | 51.4% | 0.50 | 1.00 | 22.0% | 50% | -35% |
| trend | dual_momentum | biotech | MRNA+XBI+AGG | 4.0 | 0.44 ± 0.52 | 20.9% | 66.8% | 0.31 | 0.43 | 16.2% | 50% | -37% |
| trend | dual_momentum | biotech | XBI+REGN+AGG | 15.8 | 0.60 ± 0.27 | 16.8% | 45.6% | 0.37 | 0.72 | 15.2% | 44% | -28% |
| trend | dual_momentum | largecap | NVDA+AAPL+AGG | 18.0 | 1.09 ± 0.30 | 39.7% | 48.7% | 0.82 | 1.15 | 28.0% | 67% | -25% |
| trend | dual_momentum | index | SPY+QQQ+AGG | 18.0 | 0.60 ± 0.26 | 10.9% | 34.0% | 0.32 | 0.79 | 11.9% | 56% | -23% |
| trend | dual_momentum | assets | SPY+EFA+AGG | 18.0 | 0.41 ± 0.25 | 6.7% | 37.4% | 0.18 | 0.54 | 8.0% | 50% | -17% |
| trend | dual_momentum | tech | NVDA+AMD+AGG | 18.0 | 0.98 ± 0.29 | 43.0% | 58.9% | 0.73 | 0.98 | 31.4% | 67% | -45% |
| trend | faber_gtaa | highrisk | COIN+MSTR+PLTR+SMCI+MARA+RI... | 2.6 | 0.23 ± 0.63 | 6.7% | 38.0% | 0.18 | 0.44 | 14.4% | 33% | -20% |
| trend | faber_gtaa | highrisk | MSTR+SMCI+MARA | 9.6 | 0.77 ± 0.37 | 32.8% | 56.5% | 0.58 | 0.74 | 36.2% | 50% | -37% |
| trend | faber_gtaa | highvol | SPY+NVDA+QQQ+MU+AMD+AAPL+TS... | 9.6 | 1.02 ± 0.40 | 22.6% | 27.9% | 0.81 | 0.99 | 29.7% | 10% | -6% |
| trend | faber_gtaa | biotech | XBI+IBB+MRNA+VRTX+REGN+BIIB... | 3.0 | 0.31 ± 0.59 | 9.0% | 19.5% | 0.46 | 0.46 | 15.6% | 33% | -3% |
| trend | faber_gtaa | biotech | XBI+IBB+VRTX+REGN+BIIB+NVAX... | 15.8 | 0.54 ± 0.27 | 12.2% | 38.6% | 0.32 | 0.71 | 22.2% | 25% | -23% |
| trend | faber_gtaa | largecap | AAPL+MSFT+AMZN+INTC+CSCO+OR... | 21.9 | 0.75 ± 0.24 | 10.5% | 22.6% | 0.46 | 0.66 | 15.2% | 27% | -16% |
| trend | faber_gtaa | index | SPY+QQQ+IWM+DIA | 21.5 | 0.61 ± 0.23 | 8.9% | 18.8% | 0.48 | 0.55 | 11.2% | 27% | -13% |
| trend | faber_gtaa | assets | VTI+EFA+IEF+VNQ+DBC | 15.8 | 0.36 ± 0.26 | 4.0% | 14.3% | 0.28 | 0.47 | 6.6% | 25% | -8% |
| trend | faber_gtaa | tech | AAPL+MSFT+NVDA+GOOGL+AMZN+M... | 9.6 | 1.01 ± 0.40 | 25.4% | 30.0% | 0.85 | 1.04 | 34.1% | 10% | -8% |
| trend | high52_momentum | highrisk | COIN+MSTR+PLTR+SMCI+MARA+RI... | 2.6 | 0.58 ± 0.67 | 23.0% | 47.3% | 0.49 | 0.44 | 14.4% | 67% | -13% |
| trend | high52_momentum | highvol | SPY+NVDA+QQQ+MU+AMD+AAPL+TS... | 9.6 | 0.84 ± 0.38 | 22.9% | 37.3% | 0.61 | 0.99 | 29.7% | 30% | -13% |
| trend | high52_momentum | biotech | XBI+IBB+MRNA+VRTX+REGN+BIIB... | 3.0 | 0.01 ± 0.58 | 0.9% | 29.4% | 0.03 | 0.46 | 15.6% | 33% | -10% |
| trend | high52_momentum | biotech | XBI+IBB+VRTX+REGN+BIIB+NVAX... | 15.8 | 0.50 ± 0.27 | 13.3% | 68.3% | 0.19 | 0.71 | 22.2% | 50% | -52% |
| trend | high52_momentum | largecap | AAPL+MSFT+AMZN+INTC+CSCO+OR... | 21.9 | 0.67 ± 0.24 | 12.2% | 46.8% | 0.26 | 0.66 | 15.2% | 36% | -25% |
| trend | high52_momentum | tech | AAPL+MSFT+NVDA+GOOGL+AMZN+M... | 9.6 | 0.92 ± 0.39 | 28.3% | 43.0% | 0.66 | 1.04 | 34.1% | 30% | -10% |
| trend | sector_rotation | highrisk | COIN+MSTR+PLTR+SMCI+MARA+RI... | 2.6 | -0.03 ± 0.62 | -17.4% | 73.3% | -0.24 | 0.44 | 14.4% | 0% | -54% |
| trend | sector_rotation | highrisk | MSTR+SMCI+MARA | 9.6 | 0.77 ± 0.37 | 42.0% | 71.0% | 0.59 | 0.74 | 36.2% | 60% | -37% |
| trend | sector_rotation | highvol | SPY+NVDA+QQQ+MU+AMD+AAPL+TS... | 9.6 | 0.93 ± 0.39 | 44.8% | 62.8% | 0.71 | 0.99 | 29.7% | 50% | -17% |
| trend | sector_rotation | biotech | XBI+IBB+MRNA+VRTX+REGN+BIIB... | 3.0 | 0.37 ± 0.60 | 9.0% | 58.5% | 0.15 | 0.46 | 15.6% | 67% | -23% |
| trend | sector_rotation | biotech | XBI+IBB+VRTX+REGN+BIIB+NVAX... | 15.8 | 0.30 ± 0.26 | 0.2% | 94.4% | 0.00 | 0.71 | 22.2% | 38% | -87% |
| trend | sector_rotation | largecap | AAPL+MSFT+AMZN+INTC+CSCO+OR... | 21.9 | 0.84 ± 0.25 | 29.1% | 60.3% | 0.48 | 0.66 | 15.2% | 64% | -38% |
| trend | sector_rotation | index | SPY+QQQ+IWM+DIA | 21.5 | 0.58 ± 0.23 | 10.0% | 25.8% | 0.39 | 0.55 | 11.2% | 32% | -17% |
| trend | sector_rotation | assets | XLB+XLE+XLF+XLI+XLK+XLP+XLU... | 21.9 | 0.40 ± 0.22 | 7.6% | 33.0% | 0.23 | 0.54 | 10.4% | 36% | -16% |
| trend | sector_rotation | tech | AAPL+MSFT+NVDA+GOOGL+AMZN+M... | 9.6 | 1.12 ± 0.41 | 47.9% | 53.5% | 0.90 | 1.04 | 34.1% | 60% | -11% |
| trend | tsmom | highrisk | COIN+MSTR+PLTR+SMCI+MARA+RI... | 2.6 | 0.25 ± 0.63 | 7.0% | 44.3% | 0.16 | 0.44 | 14.4% | 33% | -27% |
| trend | tsmom | highrisk | MSTR+SMCI+MARA | 9.6 | 0.75 ± 0.37 | 35.0% | 68.1% | 0.51 | 0.74 | 36.2% | 50% | -37% |
| trend | tsmom | highvol | SPY+NVDA+QQQ+MU+AMD+AAPL+TS... | 9.6 | 0.96 ± 0.39 | 21.9% | 33.2% | 0.66 | 0.99 | 29.7% | 20% | -6% |
| trend | tsmom | biotech | XBI+IBB+MRNA+VRTX+REGN+BIIB... | 3.0 | 0.42 ± 0.60 | 11.7% | 14.5% | 0.81 | 0.46 | 15.6% | 33% | 3% |
| trend | tsmom | biotech | XBI+IBB+VRTX+REGN+BIIB+NVAX... | 15.8 | 0.55 ± 0.27 | 13.0% | 46.9% | 0.28 | 0.71 | 22.2% | 31% | -22% |
| trend | tsmom | largecap | AAPL+MSFT+AMZN+INTC+CSCO+OR... | 21.9 | 0.65 ± 0.24 | 9.3% | 24.7% | 0.38 | 0.66 | 15.2% | 18% | -10% |
| trend | tsmom | index | SPY+QQQ+IWM+DIA | 21.5 | 0.44 ± 0.23 | 7.0% | 38.4% | 0.18 | 0.55 | 11.2% | 14% | -14% |
| trend | tsmom | assets | SPY+EFA+IEF+TLT+GLD | 17.0 | 0.50 ± 0.26 | 4.5% | 8.1% | 0.56 | 0.64 | 6.7% | 35% | -2% |
| trend | tsmom | tech | AAPL+MSFT+NVDA+GOOGL+AMZN+M... | 9.6 | 1.07 ± 0.41 | 26.8% | 31.8% | 0.84 | 1.04 | 34.1% | 20% | -5% |
| trend | xs_momentum | highrisk | COIN+MSTR+PLTR+SMCI+MARA+RI... | 2.6 | -0.20 ± 0.63 | -23.3% | 77.6% | -0.30 | 0.44 | 14.4% | 0% | -48% |
| trend | xs_momentum | highvol | SPY+NVDA+QQQ+MU+AMD+AAPL+TS... | 9.6 | 1.05 ± 0.40 | 44.2% | 46.6% | 0.95 | 0.99 | 29.7% | 60% | -17% |
| trend | xs_momentum | biotech | XBI+IBB+MRNA+VRTX+REGN+BIIB... | 3.0 | 0.42 ± 0.60 | 16.0% | 59.9% | 0.27 | 0.46 | 15.6% | 67% | -23% |
| trend | xs_momentum | biotech | XBI+IBB+VRTX+REGN+BIIB+NVAX... | 15.8 | 0.53 ± 0.27 | 16.9% | 68.7% | 0.25 | 0.71 | 22.2% | 50% | -51% |
| trend | xs_momentum | largecap | AAPL+MSFT+AMZN+INTC+CSCO+OR... | 21.9 | 0.66 ± 0.24 | 13.0% | 34.8% | 0.37 | 0.66 | 15.2% | 32% | -22% |
| trend | xs_momentum | tech | AAPL+MSFT+NVDA+GOOGL+AMZN+M... | 9.6 | 0.91 ± 0.38 | 35.2% | 51.1% | 0.69 | 1.04 | 34.1% | 50% | -13% |
| vol_targeting | low_vol_stocks | highrisk | COIN+MSTR+PLTR+SMCI+MARA+RI... | 2.6 | 0.88 ± 0.74 | 43.4% | 50.5% | 0.86 | 0.44 | 14.4% | 100% | -10% |
| vol_targeting | low_vol_stocks | highvol | SPY+NVDA+QQQ+MU+AMD+AAPL+TS... | 9.6 | 0.69 ± 0.36 | 15.6% | 33.5% | 0.47 | 0.99 | 29.7% | 20% | -1% |
| vol_targeting | low_vol_stocks | biotech | XBI+IBB+MRNA+VRTX+REGN+BIIB... | 3.0 | 0.64 ± 0.63 | 16.8% | 27.8% | 0.60 | 0.46 | 15.6% | 33% | 4% |
| vol_targeting | low_vol_stocks | biotech | XBI+IBB+VRTX+REGN+BIIB+NVAX... | 15.8 | 0.59 ± 0.27 | 14.6% | 48.0% | 0.31 | 0.71 | 22.2% | 50% | -10% |
| vol_targeting | low_vol_stocks | largecap | AAPL+MSFT+AMZN+INTC+CSCO+OR... | 21.9 | 0.57 ± 0.23 | 9.3% | 35.6% | 0.26 | 0.66 | 15.2% | 32% | -14% |
| vol_targeting | low_vol_stocks | tech | AAPL+MSFT+NVDA+GOOGL+AMZN+M... | 9.6 | 0.89 ± 0.38 | 25.1% | 37.8% | 0.66 | 1.04 | 34.1% | 30% | 2% |
| vol_targeting | risk_parity | highrisk | COIN+MSTR+PLTR+SMCI+MARA+RI... | 2.6 | 0.52 ± 0.66 | 19.3% | 46.6% | 0.41 | 0.44 | 14.4% | 100% | -24% |
| vol_targeting | risk_parity | highrisk | MSTR+SMCI+MARA | 9.6 | 0.75 ± 0.37 | 34.8% | 70.8% | 0.49 | 0.74 | 36.2% | 70% | -44% |
| vol_targeting | risk_parity | highvol | SPY+NVDA+QQQ+MU+AMD+AAPL+TS... | 9.6 | 0.91 ± 0.38 | 24.3% | 37.1% | 0.65 | 0.99 | 29.7% | 20% | -2% |
| vol_targeting | risk_parity | biotech | XBI+IBB+MRNA+VRTX+REGN+BIIB... | 3.0 | 0.49 ± 0.61 | 15.3% | 38.3% | 0.40 | 0.46 | 15.6% | 33% | -19% |
| vol_targeting | risk_parity | biotech | XBI+IBB+VRTX+REGN+BIIB+NVAX... | 15.8 | 0.73 ± 0.28 | 19.8% | 42.4% | 0.47 | 0.71 | 22.2% | 50% | -17% |
| vol_targeting | risk_parity | largecap | AAPL+MSFT+AMZN+INTC+CSCO+OR... | 21.9 | 0.65 ± 0.24 | 13.9% | 54.0% | 0.26 | 0.66 | 15.2% | 32% | -32% |
| vol_targeting | risk_parity | index | SPY+QQQ+IWM+DIA | 21.5 | 0.56 ± 0.23 | 11.2% | 53.8% | 0.21 | 0.55 | 11.2% | 55% | -31% |
| vol_targeting | risk_parity | assets | SPY+TLT+IEF+GLD | 17.0 | 0.57 ± 0.26 | 5.4% | 22.3% | 0.24 | 0.65 | 6.6% | 35% | -15% |
| vol_targeting | risk_parity | tech | AAPL+MSFT+NVDA+GOOGL+AMZN+M... | 9.6 | 1.01 ± 0.40 | 31.1% | 45.4% | 0.69 | 1.04 | 34.1% | 20% | -5% |

#### Point-in-time S&P 500 membership of the universes at fold starts

| fold start | highvol stocks (11) | tech (10) | highrisk (10) | biotech stocks (8) | largecap (50) |
|---|---|---|---|---|---|
| 2005-01-03 | 6/11 | 4/10 | 0/10 | 1/8 | 49/50 |
| 2006-01-03 | 7/11 | 5/10 | 0/10 | 1/8 | 50/50 |
| 2007-01-04 | 8/11 | 6/10 | 0/10 | 1/8 | 50/50 |
| 2008-01-04 | 8/11 | 6/10 | 0/10 | 1/8 | 50/50 |
| 2009-01-05 | 8/11 | 6/10 | 0/10 | 1/8 | 50/50 |
| 2010-01-04 | 8/11 | 6/10 | 0/10 | 1/8 | 50/50 |
| 2011-01-04 | 8/11 | 7/10 | 0/10 | 1/8 | 50/50 |
| 2012-01-04 | 8/11 | 7/10 | 0/10 | 1/8 | 50/50 |
| 2013-01-03 | 8/11 | 7/10 | 0/10 | 1/8 | 50/50 |
| 2014-01-03 | 8/11 | 7/10 | 0/10 | 3/8 | 50/50 |
| 2015-01-05 | 9/11 | 8/10 | 0/10 | 3/8 | 50/50 |
| 2016-01-04 | 9/11 | 8/10 | 0/10 | 3/8 | 50/50 |
| 2017-01-03 | 9/11 | 8/10 | 0/10 | 3/8 | 50/50 |
| 2018-01-03 | 10/11 | 9/10 | 0/10 | 3/8 | 50/50 |
| 2019-01-04 | 10/11 | 9/10 | 0/10 | 3/8 | 50/50 |
| 2020-01-06 | 10/11 | 9/10 | 0/10 | 3/8 | 50/50 |
| 2021-01-04 | 11/11 | 10/10 | 0/10 | 3/8 | 50/50 |
| 2022-01-03 | 11/11 | 10/10 | 0/10 | 4/8 | 50/50 |
| 2023-01-04 | 11/11 | 10/10 | 0/10 | 4/8 | 50/50 |
| 2024-01-04 | 11/11 | 10/10 | 0/10 | 4/8 | 50/50 |
| 2025-01-03 | 11/11 | 10/10 | 2/10 | 4/8 | 50/50 |
| 2026-01-05 | 11/11 | 10/10 | 3/10 | 4/8 | 50/50 |

Join dates (first change row listing the ticker): AAPL 1996-01-02, AFRM never, AMD 1996-01-02, AMZN 2005-11-21, AVGO 2014-05-08, BIIB 2003-11-13, BNTX never, COIN 2025-05-19, CRSP never, GOOGL 2006-04-03, INTC 1996-01-02, MARA never, META 2013-12-23, MRNA 2021-07-21, MSFT 1996-01-02, MSTR never, MU 1996-01-02, NFLX 2010-12-20, NVAX never, NVDA 2001-11-30, PLTR 2024-09-23, REGN 2013-05-01, RIOT never, RIVN never, SMCI 2024-03-18, SOFI never, SRPT never, TSLA 2020-12-21, UPST never, VRTX 2013-09-23

#### Survivor-neutral adjustment (fold returns minus beta x (name B&H - SPY) per fold)

Assumes each name's ex-ante expected return equals SPY's; the literature says high-vol names earn less, so this is a lower bound on the inflation.

| family | class | rows | name B&H minus SPY CAGR (med) | beta to name (med) | fold CAGR raw (med) | fold CAGR adjusted (med) | inflation, arithmetic-neutral (med) | inflation, geometric beta x premium (med) | fold Sharpe raw (med) | adjusted (med) |
|---|---|---|---|---|---|---|---|---|---|---|
| buy_hold | index | 5 | 0.0% | 1.00 | 10.5% | 10.5% | 0.0% | 0.0% | | |
| buy_hold | mega_tech | 12 | 11.7% | 1.00 | 23.1% | 10.5% | 11.7% | 11.7% | | |
| buy_hold | bio_etf | 2 | 0.5% | 1.00 | 12.4% | 11.9% | 0.5% | 0.5% | | |
| buy_hold | biotech | 7 | -10.2% | 1.00 | 7.1% | 10.5% | -10.2% | -10.2% | | |
| buy_hold | highrisk | 5 | 1.1% | 1.00 | 11.5% | 13.7% | 1.1% | 1.1% | | |
| trend | index | 30 | 0.0% | 0.46 | 5.0% | 4.4% | -0.0% | 0.0% | 0.34 | 0.35 |
| trend | mega_tech | 72 | 11.7% | 0.45 | 11.2% | 3.8% | 6.4% | 3.9% | 0.46 | 0.25 |
| trend | bio_etf | 12 | 0.5% | 0.47 | 4.3% | 3.5% | 0.4% | 0.2% | 0.22 | 0.22 |
| trend | biotech | 42 | -10.2% | 0.27 | 2.2% | 0.5% | 1.0% | -1.0% | 0.16 | 0.05 |
| trend | highrisk | 30 | 1.1% | 0.35 | 7.6% | 0.6% | 8.7% | 0.4% | 0.29 | 0.03 |
| mean_reversion | index | 24 | 0.0% | 0.20 | 5.1% | 4.8% | -0.0% | 0.0% | 0.47 | 0.46 |
| mean_reversion | mega_tech | 48 | 11.7% | 0.18 | 7.6% | 2.9% | 2.9% | 1.6% | 0.43 | 0.16 |
| mean_reversion | bio_etf | 8 | 0.5% | 0.17 | 5.6% | 5.3% | 0.2% | 0.1% | 0.36 | 0.41 |
| mean_reversion | biotech | 28 | -10.2% | 0.03 | 2.1% | 1.6% | 1.0% | -0.1% | 0.10 | 0.05 |
| mean_reversion | highrisk | 20 | 1.1% | 0.08 | 1.9% | -4.4% | 3.9% | 0.2% | 0.14 | -0.09 |
| vol_targeting | index | 13 | 0.0% | 0.67 | 9.2% | 9.4% | -0.0% | 0.0% | 0.72 | 0.67 |
| vol_targeting | mega_tech | 12 | 11.7% | 0.37 | 11.7% | 5.5% | 7.5% | 3.4% | 0.57 | 0.45 |
| vol_targeting | bio_etf | 2 | 0.5% | 0.53 | 6.6% | 6.0% | 0.6% | 0.2% | 0.42 | 0.53 |
| vol_targeting | biotech | 7 | -10.2% | 0.34 | 7.6% | 5.8% | 2.1% | -0.3% | 0.31 | 0.40 |
| vol_targeting | highrisk | 5 | 1.1% | 0.18 | 8.8% | 0.6% | 6.1% | 0.2% | 0.34 | -0.01 |
| calendar | index | 10 | 0.0% | 0.51 | 5.9% | 6.1% | -0.0% | 0.0% | 0.40 | 0.40 |
| calendar | mega_tech | 24 | 11.7% | 0.37 | 11.8% | 4.9% | 5.4% | 3.7% | 0.45 | 0.27 |
| calendar | bio_etf | 4 | 0.5% | 0.44 | 4.8% | 4.3% | 0.6% | 0.2% | 0.29 | 0.26 |
| calendar | biotech | 14 | -10.2% | 0.24 | -0.9% | -2.0% | 1.7% | -1.3% | 0.15 | -0.04 |
| calendar | highrisk | 10 | 1.1% | 0.33 | 5.4% | -1.6% | 9.3% | 0.3% | 0.29 | 0.11 |
| option_selling † | index | 54 | 0.0% | 0.09 | 1.9% | 1.8% | -0.0% | 0.0% | 0.06 | 0.06 |
| option_selling † | mega_tech | 110 | 5.5% | 0.05 | 0.4% | 0.2% | 0.5% | 0.2% | -0.17 | -0.29 |
| option_selling † | bio_etf | 20 | 0.4% | 0.02 | 0.7% | 0.7% | 0.0% | 0.0% | -0.32 | -0.34 |
| option_selling † | biotech | 70 | -10.2% | 0.01 | -0.5% | -0.5% | -0.0% | -0.1% | -0.34 | -0.35 |
| option_selling † | highrisk | 30 | 4.2% | 0.00 | -2.3% | -2.7% | 0.8% | -0.0% | -0.36 | -0.49 |
| option_buying † | index | 45 | 0.0% | 0.11 | -0.1% | 0.5% | 0.0% | 0.0% | -0.15 | -0.16 |
| option_buying † | mega_tech | 99 | 5.5% | 0.04 | -2.0% | -3.6% | 0.4% | 0.2% | -0.20 | -0.27 |
| option_buying † | bio_etf | 18 | 0.4% | 0.02 | -2.6% | -3.4% | 0.0% | 0.0% | -0.47 | -0.54 |
| option_buying † | biotech | 63 | -10.2% | 0.01 | -3.5% | -4.2% | 0.0% | -0.1% | -0.22 | -0.26 |
| option_buying † | highrisk | 27 | 4.2% | 0.01 | -6.8% | -7.6% | 0.9% | 0.0% | -0.50 | -0.67 |
| option_hedge † | index | 10 | 0.0% | 0.64 | 5.2% | 5.0% | -0.0% | 0.0% | 0.38 | 0.32 |
| option_hedge † | mega_tech | 22 | 5.5% | 0.43 | 7.2% | 2.6% | 4.1% | 2.4% | 0.34 | 0.13 |
| option_hedge † | bio_etf | 4 | 0.4% | 0.61 | 4.5% | 3.7% | 0.8% | 0.2% | 0.25 | 0.26 |
| option_hedge † | biotech | 14 | -10.2% | 0.23 | 1.9% | -0.2% | 1.6% | -0.5% | 0.08 | -0.12 |
| option_hedge † | highrisk | 6 | 4.2% | 0.20 | 6.2% | -4.7% | 17.4% | 1.6% | 0.18 | -0.22 |

#### Folds where the name was an S&P 500 member at fold start vs not (stock-only families)

| class | family | rows | member folds | non-member folds | strategy CAGR member / non-member | B&H CAGR member / non-member |
|---|---|---|---|---|---|---|
| mega_tech | trend | 72 | 1254 | 90 | 10.9% / 9.2% | 19.5% / 41.5% |
| mega_tech | mean_reversion | 48 | 836 | 60 | 7.2% / 2.2% | 19.5% / 41.5% |
| mega_tech | vol_targeting | 12 | 209 | 15 | 10.8% / 13.3% | 19.5% / 41.5% |
| mega_tech | calendar | 24 | 418 | 30 | 11.8% / 22.6% | 19.5% / 41.5% |
| biotech | trend | 48 | 312 | 420 | 3.7% / 0.5% | 9.9% / -1.9% |
| biotech | mean_reversion | 32 | 208 | 280 | 6.5% / -0.0% | 9.9% / -1.9% |
| biotech | vol_targeting | 8 | 52 | 70 | 7.6% / 9.0% | 9.9% / -1.9% |
| biotech | calendar | 16 | 104 | 140 | 1.8% / -3.8% | 9.9% / -1.9% |
| highrisk | trend | 60 | 36 | 396 | -15.1% / 9.9% | -40.1% / 20.8% |
| highrisk | mean_reversion | 40 | 24 | 264 | -0.6% / 0.8% | -40.1% / 20.8% |
| highrisk | vol_targeting | 10 | 6 | 66 | -5.6% / 14.7% | -40.1% / 20.8% |
| highrisk | calendar | 20 | 12 | 132 | -23.6% / 3.8% | -40.1% / 20.8% |

#### Sizing: full size vs SPY-volatility-matched vs Kelly-capped (stock-only; the best OOS-Sharpe row per name, which is itself a max over ~20 strategies and so flattered, plus B&H on the longest window of the name)

SPY vol used: 18.9% (2005-2026 B&H; also used for younger windows). Kelly f* = Sharpe / vol; capped = half of f* at Sharpe minus one SE, floored at 0, capped at 1.0 (no margin).

| name | class | strategy | years | Sharpe ± SE | full: CAGR / vol / max DD | k = SPYvol/vol | vol-matched: CAGR / max DD | SPY CAGR same window | full Kelly f* | capped Kelly | capped: CAGR / max DD |
|---|---|---|---|---|---|---|---|---|---|---|---|
| DIA | index | buy_hold | 21.9 | 0.51 ± 0.23 | 9.7% / 18% / 52% | 1.05 | 10.0% / 54% | 10.5% | 2.82 | 0.78 | 8.2% / 43% |
| DIA | index | vix_term_structure | 17.0 | 0.68 ± 0.27 | 9.0% / 12% / 25% | 1.63 | 13.2% / 38% | 14.4% | 5.86 | 1.00 | 9.0% / 25% |
| IWM | index | buy_hold | 21.5 | 0.39 ± 0.22 | 8.6% / 24% / 59% | 0.79 | 7.5% / 50% | 10.4% | 1.62 | 0.34 | 4.6% / 26% |
| IWM | index | bollinger | 21.5 | 0.62 ± 0.24 | 5.4% / 6% / 13% | 3.18 | 12.7% / 36% | 10.4% | 10.34 | 1.00 | 5.4% / 13% |
| QQQ | index | buy_hold | 21.9 | 0.65 ± 0.23 | 14.5% / 22% / 53% | 0.87 | 13.0% / 48% | 10.5% | 2.98 | 0.95 | 13.9% / 52% |
| QQQ | index | vrp_timing | 21.9 | 0.74 ± 0.24 | 13.4% / 16% / 20% | 1.15 | 15.0% / 23% | 10.5% | 4.47 | 1.00 | 13.4% / 20% |
| SPY | index | buy_hold | 21.9 | 0.53 ± 0.23 | 10.5% / 19% / 55% | 1.00 | 10.5% / 55% | 10.5% | 2.80 | 0.80 | 9.0% / 47% |
| SPY | index | vix_term_structure | 17.0 | 0.69 ± 0.27 | 9.6% / 12% / 30% | 1.53 | 13.3% / 42% | 14.4% | 5.55 | 1.00 | 9.6% / 30% |
| VOO | index | buy_hold | 11.0 | 0.76 ± 0.34 | 15.1% / 18% / 34% | 1.07 | 15.8% / 36% | 15.1% | 4.29 | 1.00 | 15.1% / 34% |
| VOO | index | vol_target | 11.0 | 0.78 ± 0.34 | 10.9% / 11% / 18% | 1.68 | 15.9% / 28% | 15.1% | 6.96 | 1.00 | 10.9% / 18% |
| AAPL | mega_tech | buy_hold | 21.9 | 0.95 ± 0.26 | 31.0% / 32% / 61% | 0.59 | 19.6% / 43% | 10.5% | 2.99 | 1.00 | 31.0% / 61% |
| AAPL | mega_tech | vol_target | 21.9 | 1.05 ± 0.27 | 18.0% / 15% / 30% | 1.24 | 21.9% / 35% | 10.5% | 6.83 | 1.00 | 18.0% / 30% |
| AMD | mega_tech | buy_hold | 21.9 | 0.49 ± 0.23 | 14.5% / 59% / 96% | 0.32 | 9.6% / 65% | 10.5% | 0.84 | 0.23 | 7.6% / 52% |
| AMD | mega_tech | golden_cross | 21.9 | 0.67 ± 0.24 | 23.7% / 43% / 72% | 0.44 | 13.3% / 43% | 10.5% | 1.54 | 0.50 | 14.7% / 47% |
| AMZN | mega_tech | buy_hold | 21.9 | 0.72 ± 0.24 | 24.2% / 38% / 65% | 0.50 | 14.4% / 41% | 10.5% | 1.90 | 0.63 | 17.3% / 49% |
| AMZN | mega_tech | vol_target | 21.9 | 0.74 ± 0.24 | 15.5% / 20% / 29% | 0.96 | 15.0% / 28% | 10.5% | 3.77 | 1.00 | 15.5% / 29% |
| AVGO | mega_tech | buy_hold | 12.0 | 1.08 ± 0.36 | 44.1% / 39% / 48% | 0.48 | 23.2% / 27% | 13.9% | 2.72 | 0.90 | 40.4% / 45% |
| AVGO | mega_tech | vol_target | 12.0 | 1.19 ± 0.38 | 21.6% / 16% / 22% | 1.18 | 25.1% / 25% | 13.9% | 7.42 | 1.00 | 21.6% / 22% |
| GOOGL | mega_tech | buy_hold | 17.0 | 0.81 ± 0.28 | 22.1% / 28% / 44% | 0.68 | 16.1% / 33% | 14.4% | 2.92 | 0.96 | 21.3% / 43% |
| GOOGL | mega_tech | vol_target | 17.0 | 0.85 ± 0.28 | 15.6% / 17% / 21% | 1.10 | 16.9% / 22% | 14.4% | 4.94 | 1.00 | 15.6% / 21% |
| INTC | mega_tech | buy_hold | 21.9 | 0.32 ± 0.22 | 6.7% / 39% / 71% | 0.49 | 6.0% / 45% | 10.5% | 0.82 | 0.13 | 3.1% / 14% |
| INTC | mega_tech | ibs_reversion | 21.9 | 0.47 ± 0.22 | 10.1% / 22% / 38% | 0.86 | 9.2% / 33% | 10.5% | 2.13 | 0.55 | 6.9% / 23% |
| META | mega_tech | buy_hold | 9.6 | 0.53 ± 0.35 | 17.1% / 41% / 77% | 0.47 | 11.5% / 49% | 13.7% | 1.31 | 0.23 | 7.4% / 28% |
| META | mega_tech | double_sevens | 9.6 | 0.87 ± 0.38 | 17.3% / 17% / 17% | 1.10 | 18.7% / 18% | 13.7% | 5.08 | 1.00 | 17.3% / 17% |
| MSFT | mega_tech | buy_hold | 21.9 | 0.62 ± 0.23 | 16.0% / 27% / 58% | 0.69 | 12.3% / 45% | 10.5% | 2.25 | 0.70 | 12.4% / 45% |
| MSFT | mega_tech | ibs_reversion | 21.9 | 0.67 ± 0.24 | 12.4% / 17% / 26% | 1.11 | 13.4% / 29% | 10.5% | 3.89 | 1.00 | 12.4% / 26% |
| MU | mega_tech | buy_hold | 21.9 | 0.58 ± 0.23 | 20.2% / 54% / 91% | 0.35 | 11.4% / 57% | 10.5% | 1.08 | 0.32 | 10.7% / 54% |
| MU | mega_tech | golden_cross | 21.9 | 0.70 ± 0.24 | 23.4% / 37% / 56% | 0.51 | 14.1% / 34% | 10.5% | 1.89 | 0.62 | 16.6% / 40% |
| NFLX | mega_tech | buy_hold | 19.5 | 0.76 ± 0.26 | 30.6% / 50% / 82% | 0.38 | 15.1% / 48% | 10.1% | 1.53 | 0.51 | 19.0% / 58% |
| NFLX | mega_tech | golden_cross | 19.5 | 0.91 ± 0.27 | 33.2% / 38% / 54% | 0.50 | 18.5% / 32% | 10.1% | 2.40 | 0.85 | 28.9% / 48% |
| NVDA | mega_tech | buy_hold | 21.9 | 0.82 ± 0.25 | 35.0% / 49% / 85% | 0.39 | 16.7% / 52% | 10.5% | 1.68 | 0.59 | 23.6% / 67% |
| NVDA | mega_tech | vol_target | 21.9 | 0.94 ± 0.26 | 20.1% / 20% / 34% | 0.96 | 19.5% / 33% | 10.5% | 4.81 | 1.00 | 20.1% / 34% |
| TSLA | mega_tech | buy_hold | 11.0 | 0.75 ± 0.34 | 33.2% / 58% / 74% | 0.33 | 16.1% / 35% | 14.2% | 1.29 | 0.35 | 17.0% / 37% |
| TSLA | mega_tech | kama_trend | 11.0 | 0.85 ± 0.35 | 32.1% / 39% / 54% | 0.48 | 18.3% / 31% | 14.2% | 2.18 | 0.64 | 22.8% / 39% |
| IBB | bio_etf | buy_hold | 20.8 | 0.49 ± 0.23 | 11.1% / 24% / 40% | 0.79 | 9.6% / 33% | 10.5% | 2.06 | 0.54 | 7.4% / 24% |
| IBB | bio_etf | vol_target | 20.8 | 0.44 ± 0.23 | 7.4% / 15% / 31% | 1.24 | 8.5% / 37% | 10.5% | 2.86 | 0.68 | 5.8% / 22% |
| XBI | bio_etf | buy_hold | 15.8 | 0.52 ± 0.27 | 13.9% / 32% / 64% | 0.59 | 10.6% / 45% | 13.3% | 1.63 | 0.39 | 8.3% / 33% |
| XBI | bio_etf | ibs_reversion | 15.8 | 0.59 ± 0.27 | 12.1% / 20% / 38% | 0.93 | 11.6% / 36% | 13.3% | 2.91 | 0.78 | 10.4% / 31% |
| BIIB | biotech | buy_hold | 21.9 | 0.33 ± 0.22 | 7.1% / 39% / 76% | 0.48 | 6.3% / 50% | 10.5% | 0.83 | 0.14 | 3.3% / 18% |
| BIIB | biotech | ibs_reversion | 21.9 | 0.53 ± 0.23 | 11.4% / 21% / 42% | 0.90 | 10.5% / 38% | 10.5% | 2.49 | 0.71 | 8.9% / 32% |
| BNTX | biotech | buy_hold | 3.0 | 0.04 ± 0.58 | -4.2% / 46% / 34% | 0.41 | 2.5% / 16% | 22.7% | 0.09 | 0.00 | 2.8% / 0% |
| BNTX | biotech | vol_target | 3.0 | 0.35 ± 0.59 | 10.2% / 22% / 14% | 0.85 | 9.4% / 12% | 22.7% | 1.57 | 0.00 | 2.8% / 0% |
| CRSP | biotech | buy_hold | 5.0 | 0.02 ± 0.45 | -12.2% / 61% / 68% | 0.31 | 1.9% / 30% | 12.1% | 0.04 | 0.00 | 2.8% / 0% |
| CRSP | biotech | double_sevens | 5.0 | 0.35 ± 0.46 | 10.1% / 27% / 41% | 0.69 | 8.7% / 30% | 12.1% | 1.27 | 0.00 | 2.8% / 0% |
| MRNA | biotech | buy_hold | 4.0 | 0.40 ± 0.52 | 8.6% / 111% / 89% | 0.17 | 13.2% / 32% | 19.2% | 0.36 | 0.00 | 2.8% / 0% |
| MRNA | biotech | double_sevens | 4.0 | 1.00 ± 0.61 | 30.0% / 25% / 28% | 0.75 | 23.4% / 22% | 19.2% | 3.97 | 0.77 | 23.8% / 22% |
| NVAX | biotech | buy_hold | 21.9 | 0.40 ± 0.22 | -9.2% / 102% / 99% | 0.19 | 7.7% / 56% | 10.5% | 0.39 | 0.09 | 4.8% / 32% |
| NVAX | biotech | trend_ensemble | 21.9 | 0.40 ± 0.22 | 10.6% / 48% / 89% | 0.40 | 8.0% / 58% | 10.5% | 0.84 | 0.18 | 5.0% / 33% |
| REGN | biotech | buy_hold | 21.9 | 0.67 ± 0.24 | 24.3% / 44% / 60% | 0.43 | 13.5% / 32% | 10.5% | 1.53 | 0.50 | 15.1% / 36% |
| REGN | biotech | vol_target | 21.9 | 0.71 ± 0.24 | 14.5% / 19% / 30% | 0.99 | 14.3% / 30% | 10.5% | 3.70 | 1.00 | 14.5% / 30% |
| SRPT | biotech | buy_hold | 21.9 | 0.41 ± 0.22 | 0.3% / 99% / 94% | 0.19 | 9.3% / 43% | 10.5% | 0.41 | 0.09 | 5.7% / 24% |
| SRPT | biotech | vol_target | 21.9 | 0.32 ± 0.22 | 7.9% / 30% / 54% | 0.62 | 6.6% / 38% | 10.5% | 1.06 | 0.17 | 3.3% / 13% |
| VRTX | biotech | buy_hold | 21.9 | 0.58 ± 0.23 | 19.8% / 45% / 68% | 0.42 | 11.6% / 38% | 10.5% | 1.29 | 0.39 | 10.9% / 35% |
| VRTX | biotech | double_sevens | 21.9 | 0.51 ± 0.23 | 12.0% / 24% / 40% | 0.77 | 10.2% / 33% | 10.5% | 2.07 | 0.57 | 8.2% / 26% |
| AFRM | highrisk | buy_hold | 3.0 | 0.99 ± 0.70 | 67.1% / 77% / 56% | 0.24 | 22.3% / 18% | 21.2% | 1.27 | 0.18 | 17.4% / 14% |
| AFRM | highrisk | kama_trend | 3.0 | 1.13 ± 0.74 | 66.3% / 54% / 34% | 0.35 | 25.9% / 13% | 21.2% | 2.10 | 0.36 | 26.5% / 14% |
| COIN | highrisk | buy_hold | 3.0 | 0.71 ± 0.65 | 34.7% / 78% / 66% | 0.24 | 16.1% / 23% | 22.2% | 0.91 | 0.04 | 5.2% / 4% |
| COIN | highrisk | vol_target | 3.0 | 0.72 ± 0.65 | 14.4% / 14% / 15% | 1.34 | 18.1% / 19% | 22.2% | 5.13 | 0.26 | 6.0% / 4% |
| MARA | highrisk | buy_hold | 9.6 | 0.57 ± 0.35 | -5.3% / 146% / 98% | 0.13 | 14.7% / 42% | 13.8% | 0.39 | 0.08 | 10.1% / 27% |
| MARA | highrisk | turn_of_month | 9.6 | 0.68 ± 0.36 | 31.1% / 87% / 80% | 0.22 | 15.6% / 30% | 13.8% | 0.78 | 0.19 | 13.8% / 26% |
| MSTR | highrisk | buy_hold | 21.9 | 0.45 ± 0.22 | 11.6% / 60% / 89% | 0.32 | 8.8% / 51% | 10.5% | 0.76 | 0.19 | 6.3% / 35% |
| MSTR | highrisk | macd | 21.9 | 0.74 ± 0.24 | 27.8% / 43% / 60% | 0.44 | 15.0% / 33% | 10.5% | 1.74 | 0.59 | 18.9% / 41% |
| PLTR | highrisk | buy_hold | 3.7 | 1.54 ± 0.77 | 131.5% / 66% / 48% | 0.29 | 35.8% / 17% | 17.6% | 2.34 | 0.58 | 74.0% / 32% |
| PLTR | highrisk | golden_cross | 3.7 | 1.52 ± 0.76 | 115.7% / 59% / 41% | 0.32 | 35.3% / 15% | 17.6% | 2.56 | 0.63 | 71.3% / 28% |
| RIOT | highrisk | buy_hold | 5.7 | 0.21 ± 0.42 | -19.1% / 95% / 94% | 0.20 | 5.3% / 44% | 11.9% | 0.22 | 0.00 | 2.8% / 0% |
| RIOT | highrisk | vol_target | 5.7 | 0.39 ± 0.44 | 9.3% / 19% / 26% | 1.01 | 9.4% / 27% | 11.9% | 2.08 | 0.00 | 2.8% / 0% |
| RIVN | highrisk | buy_hold | 2.6 | 0.31 ± 0.64 | 3.3% / 67% / 54% | 0.28 | 7.7% / 20% | 13.4% | 0.47 | 0.00 | 2.8% / 0% |
| RIVN | highrisk | vol_target | 2.6 | 0.59 ± 0.68 | 15.7% / 22% / 20% | 0.88 | 14.3% / 17% | 13.4% | 2.76 | 0.00 | 2.8% / 0% |
| SMCI | highrisk | buy_hold | 14.7 | 0.57 ± 0.28 | 18.9% / 66% / 85% | 0.29 | 12.1% / 42% | 13.7% | 0.86 | 0.22 | 10.1% / 34% |
| SMCI | highrisk | sell_in_may | 14.7 | 0.65 ± 0.29 | 24.9% / 51% / 74% | 0.37 | 13.9% / 39% | 13.7% | 1.28 | 0.36 | 13.6% / 38% |
| SOFI | highrisk | buy_hold | 3.0 | 0.67 ± 0.64 | 30.1% / 60% / 53% | 0.32 | 15.1% / 21% | 20.7% | 1.11 | 0.02 | 3.8% / 2% |
| SOFI | highrisk | vol_target | 3.0 | 0.76 ± 0.65 | 19.3% / 20% / 21% | 0.93 | 18.3% / 20% | 20.7% | 3.73 | 0.25 | 7.1% / 6% |
| UPST | highrisk | buy_hold | 3.0 | 0.39 ± 0.60 | -1.0% / 91% / 73% | 0.21 | 9.3% / 24% | 20.9% | 0.42 | 0.00 | 2.8% / 0% |
| UPST | highrisk | trend_ensemble | 3.0 | 0.37 ± 0.60 | 12.8% / 48% / 44% | 0.40 | 9.6% / 20% | 20.9% | 0.78 | 0.00 | 2.8% / 0% |

| class | names | best-stock-strategy vol-matched CAGR minus SPY (med) | B&H vol-matched minus SPY (med) | capped Kelly (med) |
|---|---|---|---|---|
| index | 5 | 0.8% | 0.0% | 1.00 |
| mega_tech | 12 | 4.3% | 1.8% | 1.00 |
| bio_etf | 2 | -1.8% | -1.8% | 0.73 |
| biotech | 8 | -1.4% | -3.5% | 0.38 |
| highrisk | 10 | 0.6% | -3.7% | 0.26 |

#### Family-level vol-matched CAGR minus SPY, matched 2005-2026 dates, every row

| family | class | rows | vol-matched CAGR minus SPY (med) | share above SPY | Sharpe med |
|---|---|---|---|---|---|
| trend | index | 18 | -2.7% | 17% | 0.39 |
| trend | mega_tech | 42 | -0.5% | 43% | 0.50 |
| trend | biotech | 30 | -6.0% | 7% | 0.23 |
| trend | highrisk | 6 | -1.0% | 33% | 0.48 |
| mean_reversion | index | 15 | -2.5% | 33% | 0.39 |
| mean_reversion | mega_tech | 28 | -3.1% | 25% | 0.37 |
| mean_reversion | biotech | 20 | -6.8% | 5% | 0.19 |
| mean_reversion | highrisk | 4 | -7.6% | 0% | 0.16 |
| vol_targeting | index | 6 | 1.6% | 100% | 0.60 |
| vol_targeting | mega_tech | 7 | 0.8% | 71% | 0.57 |
| vol_targeting | biotech | 5 | -3.1% | 20% | 0.38 |
| vol_targeting | highrisk | 1 | -6.1% | 0% | 0.23 |
| calendar | index | 6 | -3.6% | 0% | 0.35 |
| calendar | mega_tech | 14 | -3.0% | 29% | 0.39 |
| calendar | biotech | 10 | -5.0% | 0% | 0.25 |
| calendar | highrisk | 2 | -6.7% | 0% | 0.20 |
| option_selling † | index | 33 | -9.5% | 21% | -0.03 |
| option_selling † | mega_tech | 40 | -21.4% | 5% | -0.71 |
| option_selling † | biotech | 50 | -18.8% | 8% | -0.52 |
| option_buying † | index | 27 | -14.2% | 4% | -0.20 |
| option_buying † | mega_tech | 36 | -17.5% | 0% | -0.40 |
| option_buying † | biotech | 45 | -10.2% | 13% | -0.02 |
| option_hedge † | index | 6 | -3.5% | 0% | 0.35 |
| option_hedge † | mega_tech | 8 | -8.0% | 0% | 0.13 |
| option_hedge † | biotech | 10 | -8.6% | 0% | 0.10 |

#### In-sample fold score vs out-of-sample fold score of the walk-forward pick (Sharpe-selected)

| family | class | rows | IS fold Sharpe (med) | OOS fold Sharpe (med) | decay | OOS/IS |
|---|---|---|---|---|---|---|
| trend | index | 30 | 0.78 | 0.42 | 0.35 | 0.54 |
| trend | mega_tech | 72 | 0.86 | 0.37 | 0.49 | 0.43 |
| trend | bio_etf | 12 | 0.54 | 0.15 | 0.39 | 0.28 |
| trend | biotech | 48 | 0.43 | -0.10 | 0.54 | -0.24 |
| trend | highrisk | 60 | 0.74 | 0.14 | 0.60 | 0.19 |
| mean_reversion | index | 24 | 1.00 | 0.56 | 0.44 | 0.56 |
| mean_reversion | mega_tech | 48 | 1.06 | 0.46 | 0.60 | 0.44 |
| mean_reversion | bio_etf | 8 | 0.94 | 0.47 | 0.46 | 0.50 |
| mean_reversion | biotech | 32 | 0.75 | 0.15 | 0.61 | 0.19 |
| mean_reversion | highrisk | 40 | 0.79 | -0.03 | 0.82 | -0.04 |
| vol_targeting | index | 13 | 0.88 | 0.79 | 0.10 | 0.89 |
| vol_targeting | mega_tech | 12 | 0.92 | 0.65 | 0.27 | 0.71 |
| vol_targeting | bio_etf | 2 | 0.57 | 0.47 | 0.10 | 0.82 |
| vol_targeting | biotech | 8 | 0.58 | 0.19 | 0.39 | 0.32 |
| vol_targeting | highrisk | 10 | 0.85 | 0.34 | 0.51 | 0.40 |
| calendar | index | 10 | 0.83 | 0.59 | 0.23 | 0.72 |
| calendar | mega_tech | 24 | 0.79 | 0.52 | 0.27 | 0.66 |
| calendar | bio_etf | 4 | 0.74 | 0.36 | 0.38 | 0.49 |
| calendar | biotech | 16 | 0.58 | 0.11 | 0.48 | 0.19 |
| calendar | highrisk | 20 | 0.78 | 0.25 | 0.53 | 0.32 |
| option_selling † | index | 54 | 0.64 | 0.17 | 0.47 | 0.26 |
| option_selling † | mega_tech | 120 | 0.05 | -0.32 | 0.37 | -6.42 |
| option_selling † | bio_etf | 20 | 0.22 | -0.20 | 0.43 | -0.90 |
| option_selling † | biotech | 80 | 0.01 | -0.38 | 0.39 | -30.83 |
| option_selling † | highrisk | 90 | -0.56 | -0.82 | 0.26 | 1.46 |
| option_buying † | index | 45 | 0.17 | -0.25 | 0.42 | -1.46 |
| option_buying † | mega_tech | 108 | -0.03 | -0.38 | 0.35 | 12.55 |
| option_buying † | bio_etf | 18 | -0.07 | -0.48 | 0.40 | 6.69 |
| option_buying † | biotech | 72 | -0.25 | -0.68 | 0.43 | 2.68 |
| option_buying † | highrisk | 81 | -0.48 | -0.94 | 0.46 | 1.97 |
| option_hedge † | index | 10 | 0.64 | 0.51 | 0.13 | 0.80 |
| option_hedge † | mega_tech | 24 | 0.62 | 0.32 | 0.30 | 0.52 |
| option_hedge † | bio_etf | 4 | 0.41 | 0.18 | 0.23 | 0.44 |
| option_hedge † | biotech | 16 | 0.22 | -0.22 | 0.45 | -0.99 |
| option_hedge † | highrisk | 18 | 0.29 | -0.28 | 0.57 | -0.99 |
