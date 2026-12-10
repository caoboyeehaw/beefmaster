// Education copy: one entry per concept card. Keep claims checkable: numbers here are definitions
// or published conventions, and every option number on screen comes from bm-options.
import type { Component } from "solid-js";
import { Backtesting, Portfolio } from "./d-quant";
import { EtfLoop, IndexWeights, OrderBook, VolCone } from "./d-market";
import { Greeks, IvRv, OptionBasics, Strategies } from "./d-options";
import { DefinedRisk, Drawdown, Margin, Sizing } from "./d-risk";
import { Surface3D } from "./Surface3D";

export type Group = "Markets" | "Options" | "Risk" | "Testing" | "Strategy" | "Visual";

export interface Demo { title: string; Comp: Component }
export interface Concept {
  id: string;
  title: string;
  group: Group;
  /** The 2-3 sentence card text. */
  summary: string;
  /** Fuller explanation on the page. */
  body: string[];
  /** Key points shown beside the diagrams. */
  points: string[];
  demos: Demo[];
  /** Where Beefmaster touches this idea. */
  inApp?: string;
}

export const CONCEPTS: Concept[] = [
  {
    id: "orders",
    title: "Stocks and orders",
    group: "Markets",
    summary:
      "A stock quote has two prices: the bid (best price a buyer will pay) and the ask (lowest a seller will accept). The gap is the spread, and you cross it when you trade. A market order fills now at what is available; a limit order fills only at your price or better.",
    body: [
      "Shares trade on an order book: buyers queue at bids, sellers at asks, each with a size. A market buy takes the lowest asks first and, if it is bigger than the best level, keeps going to worse prices. That extra cost versus the mid-price ((bid + ask) / 2) is slippage.",
      "A limit order caps what you pay or sets what you receive. It cannot slip past your price, but it may not fill at all, or only partly. Wide spreads and thin books (small stocks, options, after-hours) make market orders expensive; tight spreads (SPY) make them nearly free.",
      "A stock's price is just the last trade; the real cost of trading is the spread plus slippage, paid every time you enter and exit.",
    ],
    points: [
      "Buy at the ask, sell at the bid: round-trip cost ≈ the spread.",
      "Slippage grows with order size relative to book depth.",
      "Limit orders trade certainty of price for uncertainty of fill.",
    ],
    demos: [{ title: "Order book: walk the book", Comp: OrderBook }],
    inApp: "The paper broker fills buys at the ask and sells at the bid, never at the mid-price.",
  },
  {
    id: "indexes",
    title: "Indexes and ETFs",
    group: "Markets",
    summary:
      "An index is a rule-based basket used as a scoreboard (S&P 500, Nasdaq-100, Dow); you cannot buy it directly. An ETF is a fund that holds the basket and trades like a stock, so one ticker gives you the whole index. How the index weights its members decides what moves it.",
    body: [
      "The S&P 500 weights its roughly 500 large US companies by float-adjusted market value, so the largest firms dominate. The Dow Jones Industrial Average has 30 stocks weighted by share price, an old convention where a high price means more influence regardless of company size. An equal-weight index gives every member the same share.",
      "An ETF stays close to the value of its holdings (its net asset value, NAV) through creation and redemption: large institutions called authorized participants swap a basket of stocks for ETF shares or the reverse whenever the price drifts, which erases the gap. ETFs charge a small annual expense ratio and pay out the dividends of what they hold.",
      "Index funds are the baseline any active strategy has to beat after costs. SPY (S&P 500), QQQ (Nasdaq-100) and IWM (Russell 2000) are common benchmarks.",
    ],
    points: [
      "Index = scoreboard; ETF = tradable wrapper that tracks it.",
      "Weighting scheme decides which stocks drive the index.",
      "Arbitrage by authorized participants keeps ETF price near NAV.",
    ],
    demos: [
      { title: "Same move, three weighting rules", Comp: IndexWeights },
      { title: "Why an ETF tracks its basket", Comp: EtfLoop },
    ],
    inApp: "Backtest results draw a buy-and-hold benchmark curve next to the strategy.",
  },
  {
    id: "volatility",
    title: "Volatility and the VIX",
    group: "Markets",
    summary:
      "Volatility measures how much a price moves: the standard deviation of its returns, usually annualized. A stock at 20% volatility typically moves about 1.3% a day. The VIX is the market's forecast: the S&P 500's expected annualized volatility over the next 30 days, read from index option prices.",
    body: [
      "To annualize, multiply daily volatility by √252 (trading days in a year); to go the other way, divide. Volatility is not direction: it says how far prices tend to travel, not which way. About two-thirds of outcomes fall within one standard deviation if returns were normal, though real markets have fatter tails.",
      "The VIX is quoted in volatility points and is computed by Cboe from out-of-the-money S&P 500 option prices. It usually sits around 12 to 20 in calm markets, long-run average near 19 to 20, and spikes when stocks fall; it closed above 80 only in late 2008 and March 2020. It tends to rise when stocks drop and to revert to its average afterwards.",
      "You cannot buy the VIX itself; products track VIX futures, which carry a roll cost that makes them poor long-term holds.",
    ],
    points: [
      "Annual vol ÷ √252 ≈ typical daily move.",
      "VIX = implied 30-day volatility of the S&P 500, in % per year.",
      "Volatility clusters: calm follows calm, turbulence follows turbulence.",
    ],
    demos: [{ title: "What a volatility number means for price", Comp: VolCone }],
  },
  {
    id: "options",
    title: "Options basics",
    group: "Options",
    summary:
      "An option is a contract giving the right, not the obligation, to trade 100 shares at a fixed strike price by an expiry date. A call is the right to buy; a put is the right to sell. Its price (premium) is intrinsic value, the part that is already in the money, plus time value.",
    body: [
      "A call is in the money (ITM) when the stock is above the strike, a put when the stock is below it; at the money (ATM) means near the strike, out of the money (OTM) the other side. Intrinsic value is max(stock − strike, 0) for a call and max(strike − stock, 0) for a put. Everything else in the premium is time value: the price of what might still happen.",
      "Time value is largest at the money, grows with volatility and time left, and melts to zero at expiry. The buyer's breakeven at expiry is strike + premium for a call and strike − premium for a put. Quotes are per share; one contract covers 100 shares, so a $2.50 premium costs $250.",
      "US stock options are American style (exercisable any time before expiry); index options like SPX are European. For teaching, the numbers here use the European Black-Scholes-Merton formula from bm-options; American values differ slightly, mainly for puts and dividend payers.",
    ],
    points: [
      "Premium = intrinsic value + time value.",
      "Long options: max loss is the premium; breakeven is strike ± premium.",
      "1 contract = 100 shares; premium is quoted per share.",
    ],
    demos: [{ title: "Call or put: value today vs at expiry", Comp: OptionBasics }],
    inApp: "Trade and Analyze price every option leg with bm-options; the chain shows bid/ask and implied volatility.",
  },
  {
    id: "greeks",
    title: "The Greeks",
    group: "Options",
    summary:
      "The Greeks measure how an option's price responds: delta to the stock price, gamma to delta itself, theta to time, vega to volatility and rho to interest rates. They tell you what a position is really betting on and what will hurt it.",
    body: [
      "Delta is the price change per $1 move in the stock: 0 to +1 for calls, −1 to 0 for puts, about ±0.5 at the money. Gamma is how fast delta changes; it peaks at the money near expiry, which is why short-dated at-the-money options swing so hard. Theta is the value lost per day to time; it is negative for option buyers and positive for sellers, and speeds up as expiry nears.",
      "Vega is the change in price per one point of implied volatility and is positive for every long option; rho is the change per 1% in interest rates, positive for calls and negative for puts and small for short-dated options. Option buyers pay theta to own gamma and vega; sellers collect theta and carry the opposite risk.",
      "Units in Beefmaster (bm-options): per share; theta per calendar day, vega per 1 volatility point, rho per 1% rate. Multiply by 100 for one contract.",
    ],
    points: [
      "Long options: positive gamma and vega, negative theta.",
      "Short options flip every sign: you earn theta and are short gamma and vega.",
      "ATM short-dated options have the highest gamma and the fastest decay.",
    ],
    demos: [{ title: "Explore each Greek", Comp: Greeks }],
    inApp: "Analyze shows the position's net Greeks, and its calculator returns all five for any option.",
  },
  {
    id: "iv-rv",
    title: "Implied vs realized volatility",
    group: "Options",
    summary:
      "Implied volatility (IV) is the volatility an option's price implies; realized volatility (RV) is what the stock actually did. Options are cheap or expensive relative to the move that follows. On average IV sits above RV, which is the premium option sellers are paid for taking on tail risk.",
    body: [
      "IV is backed out from the market price with a pricing model, so higher option prices mean higher IV. RV is the annualized standard deviation of actual daily returns over a window. If you buy an option at 30% IV and the stock then realizes 20%, time decay outweighed the movement; if it realizes 40%, you came out ahead.",
      "The gap tends to be positive for index options (the volatility risk premium) because investors pay for protection. It is not free money: the premium is compensation for rare, large losses, and it varies by stock. IV also jumps before known events such as earnings and collapses afterwards ('IV crush'), so owning options through the event can lose even when the stock moves in your direction.",
    ],
    points: [
      "IV = what the market charges; RV = what actually happened.",
      "Edge for buyers: expected RV > IV. For sellers: expected RV < IV.",
      "IV crush after earnings can erase an option's value despite a big move.",
    ],
    demos: [{ title: "Priced-in vs delivered volatility", Comp: IvRv }],
    inApp: "The Analyze chain shows each contract's implied volatility and its Greeks.",
  },
  {
    id: "strategies",
    title: "Option strategies",
    group: "Options",
    summary:
      "Combining options with each other or with shares shapes the payoff: capped gains for lower cost (spreads), income (covered call, cash-secured put, iron condor), insurance (protective put, collar) or a bet on a big move (straddle). Each trades away some upside or probability to define its risk.",
    body: [
      "A vertical spread buys one option and sells another of the same type at a different strike, which caps both the profit and the loss. A covered call sells a call against 100 shares you own; a cash-secured put sells a put with cash set aside to buy the shares. An iron condor sells a put spread and a call spread to earn a credit while the stock stays between the short strikes.",
      "A protective put adds a floor under shares; a collar pays for that floor by selling a call, capping the upside. A long straddle buys a call and put at the same strike and needs a move bigger than the combined premium to profit.",
      "Every strategy here has a known worst case at expiry. Beefmaster allows only these covered or defined-risk structures: it rejects naked short options.",
    ],
    points: [
      "Max profit, max loss and breakevens can be read straight off the expiry curve.",
      "Selling premium wins often in small amounts; the loss when wrong is larger.",
      "A credit received is not profit until the option expires or is closed.",
    ],
    demos: [{ title: "Payoff of ten classic structures", Comp: Strategies }],
    inApp: "Trade has ticket modes for stock, vertical, iron condor and covered call, each with a risk graph.",
  },
  {
    id: "sizing",
    title: "Position sizing and drawdown",
    group: "Risk",
    summary:
      "Size each position by what you will lose if you are wrong: risk a small fixed fraction of the account per trade, set by the stop distance. Drawdown is the drop from a peak, and because losses compound, a 50% loss needs a 100% gain to recover.",
    body: [
      "A simple rule: shares = (account × risk %) ÷ (entry price × stop distance). Risking 1% with a 5% stop means a position of 20% of the account; a concentration cap then limits it further. Small, consistent risk makes a string of losses survivable.",
      "Maximum drawdown, the worst peak-to-trough decline, is the number that tells you whether you can live with a strategy. The recovery arithmetic is brutal: after a loss of d you need 1 ÷ (1 − d) − 1 to get back, which is 11% after −10%, 25% after −20%, 100% after −50% and 900% after −90%.",
    ],
    points: [
      "Decide the loss first; the position size follows.",
      "Drawdown is the honest measure of pain; returns alone hide it.",
      "Recovery needs grow faster than the loss.",
    ],
    demos: [
      { title: "How many shares?", Comp: Sizing },
      { title: "Drawdown and recovery", Comp: Drawdown },
    ],
    inApp: "bm-risk caps a position at 5% of equity, 10 open positions, 10% per order and a 2% daily loss, in code, not in prompts.",
  },
  {
    id: "defined-risk",
    title: "Defined vs undefined risk, and margin",
    group: "Risk",
    summary:
      "Defined-risk trades have a worst case known in advance (long options, spreads, condors). Undefined-risk trades do not: a naked short call can lose without limit and short stock can too. Margin, borrowing from your broker, magnifies every result and can force a sale at the worst time. Beefmaster forbids margin, short stock and naked options.",
    body: [
      "Selling a call you do not cover caps your gain at the premium but leaves your loss unlimited if the stock surges; a short put's loss is large but bounded at the strike. Buying options, or pairing a short option with a long one, replaces open-ended risk with a fixed worst case.",
      "Margin lets you hold more than your cash. Under US rules (Regulation T) you can borrow up to half the purchase price, and brokers require a maintenance minimum (at least 25% equity under FINRA rules, often higher). If equity falls below it you get a margin call and your positions are sold to repay the loan. With leverage L a stock move of −1/L wipes you out, and you can end up owing more than you deposited.",
      "Beefmaster refuses all of it by design: an order must be payable in cash, short stock is rejected, and every short option must be covered by a long option or by shares.",
    ],
    points: [
      "Prefer a risk you can name before you trade.",
      "Leverage L multiplies gains and losses by L and wipes out at −1/L.",
      "No margin means you cannot lose more than you put in.",
    ],
    demos: [
      { title: "Defined vs unlimited loss", Comp: DefinedRisk },
      { title: "What leverage does", Comp: Margin },
    ],
    inApp: "Enforced in bm-risk: cash after an order ≥ 0 and ≥ the spread's max-loss collateral; no naked shorts.",
  },
  {
    id: "backtesting",
    title: "Backtesting and its traps",
    group: "Testing",
    summary:
      "A backtest replays a strategy on past data. It is easy to make it lie: tune until it fits (overfitting), test only stocks that survived (survivorship bias), peek at information not yet known (look-ahead), or ignore trading costs. Out-of-sample and walk-forward tests are the defence.",
    body: [
      "Try enough strategies or parameter settings and some will look great by luck; the more you tried, the less the winner's record means. Hold data back, pick a simple rule with a reason to exist, and judge it only on data it never saw.",
      "Walk-forward testing fits parameters on a training window, trades the next window unseen, then rolls forward and repeats; the stitched test windows are the honest record. Backtests must also include costs (spread, slippage, fees) and use point-in-time data that contains the companies that later failed.",
    ],
    points: [
      "Many tries + one great result = probably luck.",
      "Judge on data the fit never saw; walk-forward is the standard recipe.",
      "Costs and delisted stocks belong in the test.",
    ],
    demos: [{ title: "Four ways a backtest misleads", Comp: Backtesting }],
    inApp: "Backtest runs the strategy catalog with slippage and commission settings; Research lists each strategy's source.",
  },
  {
    id: "portfolio",
    title: "Portfolio strategies",
    group: "Strategy",
    summary:
      "Five widely studied approaches: trend following (hold what is above its moving average), momentum (buy recent winners), mean reversion (fade stretched prices), risk parity (equalize risk, not dollars) and volatility targeting (scale exposure to keep risk steady). Each wins in one kind of market and lags in another.",
    body: [
      "Trend following and momentum bet that what has risen keeps rising for a while; they cut big drawdowns but give back money in choppy sideways markets. Mean reversion bets the opposite, and pays in ranges while a trending market punishes it.",
      "Risk parity sizes positions inversely to volatility so a calm asset like bonds is not drowned out by stocks; vol targeting applies the same idea over time, holding less when markets are turbulent. Neither predicts returns; they manage risk. Diversifying across strategies that fail at different times is the usual goal.",
    ],
    points: [
      "No strategy works in every regime; know when yours fails.",
      "Trend and mean reversion are opposites: they lose in opposite markets.",
      "Risk parity and vol targeting manage risk; they do not forecast returns.",
    ],
    demos: [{ title: "Five strategy ideas, interactive", Comp: Portfolio }],
    inApp: "Research and Backtest include golden cross (trend), dual momentum and options strategies.",
  },
  {
    id: "surface3d",
    title: "Options visualizer (3D and 2D)",
    group: "Visual",
    summary:
      "Rotate a 3D surface of a strategy's profit, value or any Greek across stock price and days to expiry. Switch to 2D for the same numbers as price curves at a few dates and a heat map. Move the strikes, volatility and rate and watch the shape change. Every point is priced by the Rust options engine.",
    body: [
      "The surface shows what the 2D payoff diagram hides: how the whole position evolves as time passes. The far edge is today, the near edge is expiry (the familiar hockey stick). Pick a Greek and the surface becomes that sensitivity: for example theta of a short iron condor is a ridge near the short strikes that steepens toward expiry.",
    ],
    points: [
      "Drag to rotate, scroll to zoom, hover any point for its exact value.",
      "P&L is measured from the cost of opening at $100 with the longest expiry shown.",
    ],
    demos: [{ title: "Surface", Comp: Surface3D }],
    inApp: "Grid from the option_surface command (bm-options).",
  },
];

export const byId = (id: string) => CONCEPTS.find((c) => c.id === id);
