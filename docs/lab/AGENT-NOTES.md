Strategy lab findings (walk-forward, out-of-sample only, 90 symbols, after costs; see docs/STRATEGY-LAB.md). Options results (†) use synthetic prices from VIX or realized vol, so treat their edge as optimistic.
- Best options income: † cash_secured_put at 15 delta, 14-30 DTE. Median OOS Sharpe 0.71 vs 0.54 buy-and-hold, max drawdown 29% vs 62%. Strongest on broad ETFs (DIA, VOO, QQQ, IWM, IBB) and large caps (MSFT, AMZN, VRTX). Lower CAGR than holding.
- Best risk overlay: vol_target. Sharpe about equal to buy-and-hold (0.55 vs 0.57) with max drawdown 30% vs 66%. Prefer it to plain holding when you want smaller drawdowns.
- donchian and rsi2 cut drawdowns hard (16% and 34%) but give up most of the return. Use as defensive filters, not return engines.
- Losers after costs, avoid: † iron_condor (Sharpe -1.12), † bull_put_spread (-0.94); † collar and † protective_put never beat buy-and-hold Sharpe.
- Tuned parameters beat defaults on only 13-21 of 37 symbols: do not chase a backtest's best params; in-sample Sharpe falls by half or more out of sample (rsi2 1.03 to 0.31).
- High-beta names (MSTR, COIN, SMCI, biotech singles) have few folds and huge drawdowns; size them at the minimum.
- Today's tickers are survivors: every backtest here is biased upward.
