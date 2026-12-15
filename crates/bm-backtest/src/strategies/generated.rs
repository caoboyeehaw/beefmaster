//! Generated strategies: a small grammar of building blocks composed into one rule each, for
//! screening a few thousand rules at once (`bm-lab generate`). They are not in the 99-entry
//! catalog (`catalog()` does not list them); `resolve` builds one from its id (`gen_0001`...)
//! so `crate::run` and `crate::strategy` take them like any catalog id.
//!
//! A rule is five blocks, and from round 17 a sixth, the check cadence:
//!
//! * **entry**: time-series momentum (63, 126, 252 bars, over the cash yield), a moving-average
//!   cross (20/100, 50/200), a Donchian 55/20 or 52-week (252/63) breakout, an RSI(2) or IBS
//!   dip bought in an uptrend (above the 200-bar SMA), dual momentum against intermediate
//!   Treasuries (IEF, monthly), or cross-sectional momentum on nine sector ETFs (monthly);
//! * **filter** (a gate on every entry and a reason to exit): none, SPY above its 200-bar SMA,
//!   the VIX term structure in contango (`^VIX` < `^VIX3M`; with the series missing the rule
//!   stays in cash, like the catalog), or credit (HYG / IEF above its 50-bar SMA);
//! * **sizing**: equal (full weight, split over the holdings of a basket), a vol target of 10%
//!   or 20% on the traded fund's own 21-bar vol, or ATR risk (2% of equity over a 2-ATR stop
//!   distance); never above full weight, so no margin;
//! * **exit**, always on top of the entry signal turning off: nothing more, an ATR trailing stop
//!   (3 x ATR(14) under the highest close since entry, then 10 bars out), a time stop (63 bars,
//!   5 for dips; re-entry waits for a fresh signal), or a drawdown floor (a TIPP governor that
//!   scales exposure to 0 as the rule's own equity falls 25% from its past-year peak);
//! * **vehicle**: SPY or QQQ shares, the 2x (SSO, QLD) and 3x (UPRO, TQQQ) funds the catalog
//!   already trades, SPY with a covered call (0.30 delta, 30 days, one per 100 shares) or a deep
//!   in-the-money QQQ call (0.80 delta, 180 days, notional 1.5 x the sizing weight, premium at
//!   most 40% of equity), or the sector ETFs. Signals are read on the unlevered index; sizing
//!   and stops on what is traded;
//! * **cadence** (round 17, `gen_2683` onward): how often the rule acts on its signal. Every
//!   earlier rule checks daily (its label has no sixth segment). The low-turnover rules check
//!   only on the first bar of each calendar week, or of every second week, or weekly with a
//!   21-bar minimum hold; entries, signal and filter exits and resizes wait for a check bar,
//!   resizes inside a wider 10% band. The signals themselves (and their on/off state) are still
//!   computed every bar, and the exit block's stops (ATR trail, chandelier, time stop, the
//!   drawdown floor at zero) still act on any bar.
//!
//! Round 18 (`gen_4171` onward) adds seven long-only trend and momentum entries, each a state
//! read on the unlevered index: a Bollinger 20/2 band breakout held above the middle band
//! (Bollinger 2001), ADX(14) above 25 with +DI over -DI (Wilder 1978), Aroon(25) up over down
//! (Chande 1995), price above the Ichimoku 9/26/52 cloud (Hosoda 1969), a 3-bar Heikin-Ashi
//! trend (Valcu 2004), the 3/10 oscillator above zero and its signal line (Raschke & Connors
//! 1995) and price above a rising Kaufman adaptive moving average (Kaufman 1995). They come
//! mostly with the slow cadences, which round 17 found cut turnover: 1,073 rules, four in five
//! checking weekly or less often.
//!
//! Every number above is a default: [`GenSpec::param_specs`] lists the ones a rule's blocks read
//! and [`GenSpec::build_with`] builds the rule with some of them overridden (the parameter
//! neighbourhood of `bm-lab generate --robust`). The ids and `build` always use the defaults.
//!
//! No puts anywhere and no short stock: the only short option is the covered call. Leverage
//! follows the catalog: only through the 2x and 3x funds (and the call's notional), 3x funds
//! always carry a filter and vol or ATR sizing, 2x funds vol or ATR sizing. The set is a 4 x 4
//! Latin square of filter x sizing x exit for every (entry, vehicle) cell, rotated across cells,
//! so each pair of those blocks appears equally often and every triple appears across cells;
//! equivalent combinations are folded together before ids are assigned. Round 17 gives three
//! of every five earlier rules (dips excepted) a low-turnover twin: the same five blocks with
//! a weekly, two-weekly or held-weekly cadence, rotated within each (entry, vehicle) cell.
//! Round 18 puts its entries in round 15's half Latin rectangle, each triple on one rotated
//! slow cadence and every fourth also daily (see [`generated_specs`]); 5,243 rules to there.
//!
//! Round 20 (`gen_5244` onward) adds multi-asset rotation, a new entry kind whose blocks read:
//!
//! * **entry**: a method, a momentum lookback (excess return over cash over 63, 126 or 252
//!   bars, or the mean of the 1, 3, 6 and 12 month ones, after Keller & Keuning 2017) and the
//!   number held (top 1, 2 or 3). The methods: global equities momentum (Antonacci 2014: SPY's
//!   absolute momentum gates the book, the best `k` equity funds by relative momentum are
//!   held);
//!   relative strength with an absolute-momentum filter per fund (Faber 2010, Antonacci 2013);
//!   GTAA (Faber 2007 and its 2013 update: the best `k`, each above its 10-month SMA); the
//!   VWO/AGG canaries of defensive asset allocation (Keller & Keuning 2018: risky share 1, 1/2
//!   or 0); asset-class trend over every fund (Moskowitz, Ooi & Pedersen 2012, Faber's 2007
//!   timing model); and every fund always (risk parity with inverse vol, Maillard, Roncalli &
//!   Teiletche 2010);
//! * **filter**: none (each method carries its own);
//! * **sizing**: equal across the slots, or inverse 63-bar vol across the candidates;
//! * **exit**: the safe asset a slot falls back to: cash, IEF or TLT;
//! * **vehicle**: the universe: 4 funds (SPY, EFA, TLT, GLD), 6 (adds IWM and DBC) or 8 (SPY,
//!   IWM, EFA, EEM, VNQ, TLT, GLD, DBC), every one generated in every synthetic scenario;
//! * **cadence**: weekly, every 2 weeks or monthly (the last bar of each month, new here).
//!
//! Long only, unlevered, no options, at most 100% gross (targets sum to at most 1 and the
//! engine cuts buys to the cash). One Latin square per (entry, universe) cell: the six (safe
//! asset, sizing) pairs, each on one rotated cadence (see [`generated_specs`]); 954 rules,
//! 6,197 in all.
//!
//! Round 22 (`gen_6198` onward) adds eight long-only entry types on the blocks of rounds 15
//! to 18, appended after the rotations so no earlier id or rule moves: six states read on the
//! unlevered index (the SuperTrend 10/3, Seban 2006; Wilder's 1978 parabolic SAR; the vortex
//! indicator, Botes & Siepman 2010; an NR7 narrow-range breakout, Crabel 1990; a close within
//! 5% of the 52-week high, George & Hwang 2004; Bollinger's 2001 bandwidth squeeze breakout) on
//! the twelve single-index vehicles, mostly on the slow cadences as in round 18; and two daily
//! events on SPY, QQQ and their 2x and 3x funds (the turn of the month above the 200-bar SMA,
//! Ariel 1987 and Lakonishok & Smidt 1988; Connors & Alvarez's 2009 Double 7s dip). 1,031 rules,
//! 7,228 in all. These are backtest rules only: they queue orders on the engine's simulated
//! portfolio and nothing else.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::OnceLock;

use super::riskmanaged::{above_sma, ann_vol, call, ret, MIN_CALL_SPOT};
use crate::engine::{BarContext, Bars, OpenCombo, Sizing as ComboSizing, Strategy};
use crate::indicators::{
    adx, aroon, atr, bollinger, ema_series, heikin_ashi, highest, ichimoku, kama, lowest,
    narrowest_range, oscillator, psar, rsi, sma, squeeze_low, supertrend, vortex,
};
use crate::types::{ParamSpec, StrategyCategory, StrategyInfo};
use bm_core::OptionRight::Call;

/// The market every trend filter reads.
const MARKET: &str = "SPY";
/// Bonds of dual momentum and the denominator of the credit filter.
const BOND: &str = "IEF";
const CREDIT: &str = "HYG";
/// The basket of cross-sectional momentum.
pub(crate) const SECTORS: [&str; 9] = [
    "XLK", "XLF", "XLE", "XLV", "XLY", "XLP", "XLU", "XLI", "XLB",
];
const ATR_N: usize = 14;
const ATR_TRAIL: f64 = 3.0;
const ATR_RISK: f64 = 0.02;
const ATR_RISK_STOP: f64 = 2.0;
const VOL_N: usize = 21;
/// Bars out after an ATR stop before the signal may re-enter.
const COOLDOWN: usize = 10;
const DD_BUDGET: f64 = 0.25;
const PEAK_WINDOW: usize = 252;
const STATE_HOLD: usize = 63;
const EVENT_HOLD: usize = 5;
const CREDIT_SMA: usize = 50;
/// Weight changes smaller than this are not traded (shares, then option vehicles).
const BAND: f64 = 0.05;
const OPTION_BAND: f64 = 0.10;
const CC_DELTA: f64 = 0.30;
const CC_DTE: u32 = 30;
const ITM_DELTA: f64 = 0.80;
const ITM_DTE: u32 = 180;
const ITM_ROLL_DTE: f64 = 60.0;
const ITM_ROLL_MOVE: f64 = 0.20;
const ITM_NOTIONAL: f64 = 1.5;
const ITM_MAX_PREMIUM: f64 = 0.40;
const CC_TAG: &str = "gen_cc";
const ITM_TAG: &str = "gen_itm";
// Round 15 blocks.
/// Keltner channel: EMA and ATR window, band width in ATRs.
const KELTNER_N: usize = 20;
const KELTNER_K: f64 = 2.0;
const MACD_SIGNAL: usize = 9;
/// The skipped last month of 12-1 momentum and the gap of the acceleration test (bars).
const SKIP_MONTH: usize = 21;
const ACCEL_GAP: usize = 21;
/// Volatility contraction: the breakout window's vol under this share of the 126-bar vol.
const SQUEEZE_LONG: usize = 126;
const SQUEEZE_RATIO: f64 = 0.8;
/// Sector breadth: on at 6 of 9 sectors above their SMA, off below 5.
const BREADTH_ON: usize = 6;
const BREADTH_OFF: usize = 5;
/// Drawdown regime: SPY within this fraction of its high over the filter window.
const DD_REGIME: f64 = 0.10;
const CHANDELIER_N: usize = 22;
/// Profit-take: at this gain over the entry close half the position is sold, then the rest
/// trails at `atr_trail` x ATR(14) under the highest close since.
const PROFIT_TAKE: f64 = 0.15;
const PROFIT_KEEP: f64 = 0.5;
/// Call spread overlay: shares at 0.9 x the sizing weight, plus a 0.50 / 0.25 delta bull call
/// spread 45 days out whose debit is at most 3% x the weight of equity, rolled at 10 days.
const CS_STOCK: f64 = 0.9;
const CS_LONG_DELTA: f64 = 0.50;
const CS_SHORT_DELTA: f64 = 0.25;
const CS_DTE: u32 = 45;
const CS_ROLL_DTE: f64 = 10.0;
const CS_RISK: f64 = 0.03;
const CS_TAG: &str = "gen_cs";
// Round 17 blocks.
/// Rebalance band of the low-turnover cadences (a resize smaller than this waits).
const HOLD_BAND: f64 = 0.10;
/// Bars a position of the held-weekly cadence is kept before a signal or filter exit.
const MIN_HOLD: usize = 21;
// Round 18 blocks.
const BB_N: usize = 20;
const BB_K: f64 = 2.0;
const ADX_N: usize = 14;
/// ADX at or below this is no trend (Wilder's threshold of a trending market).
const ADX_ON: f64 = 25.0;
const AROON_N: usize = 25;
/// Aroon up at least this (a new high within the last 30% of the window) to enter.
const AROON_ON: f64 = 70.0;
const ICHI_TENKAN: usize = 9;
const ICHI_KIJUN: usize = 26;
/// Heikin-Ashi: bullish candles in a row to enter, bearish in a row to exit, and the tail the
/// candles are rebuilt from each bar (the seed's weight halves every bar).
const HA_IN: usize = 3;
const HA_OUT: usize = 2;
const HA_TAIL: usize = 64;
const OSC_SIGNAL: usize = 16;
const KAMA_N: usize = 10;
const KAMA_FAST: usize = 2;
const KAMA_SLOW: usize = 30;
/// Bars KAMA is rebuilt from each bar (bounded work; the seed's weight is at most
/// (1 - (2/31)^2)^400, about 19%, and far less once the market trends).
const KAMA_TAIL: usize = 400;
/// ADX is rebuilt each bar from this many of its windows (140 bars: the seeds' weight in the
/// ADX is at most (13/14)^112, under 0.1%).
const ADX_TAIL: usize = 10;
// Round 22 entries (defaults from their sources).
const ST_N: usize = 10;
const ST_MULT: f64 = 3.0;
/// Bars the SuperTrend and the parabolic SAR are rebuilt from each bar (bounded work; the ATR
/// seed's weight is (9/10)^240, nil, and both reset their bands or stop on every reversal).
const TREND_TAIL: usize = 250;
const SAR_STEP: f64 = 0.02;
const SAR_MAX: f64 = 0.2;
const VORTEX_N: usize = 14;
/// VI+ must be above this to enter (held while VI+ stays over VI-).
const VORTEX_ON: f64 = 1.0;
const NR_N: usize = 7;
const NR_EXIT: usize = 20;
/// In within 5% of the 52-week closing high, out more than 10% under it.
const NEAR_IN: f64 = 0.05;
const NEAR_OUT: f64 = 0.10;
/// The squeeze: the bandwidth's 126-bar (6-month) low within the 5 bars before the breakout.
const SQZ_LOOK: usize = 126;
const SQZ_RECENT: usize = 5;
/// Turn of the month: held through the close of this trading day of the new month.
const TOM_DAYS: usize = 3;
const D7_N: usize = 7;
// Round 20 blocks.
/// The rotation universes (every symbol is in every synthetic scenario of `bm-lab`, the
/// stress, unseen and holdout shapes alike; a bm-lab test checks it).
pub(crate) const ROT4: [&str; 4] = ["SPY", "EFA", "TLT", "GLD"];
pub(crate) const ROT6: [&str; 6] = ["SPY", "EFA", "IWM", "TLT", "GLD", "DBC"];
pub(crate) const ROT8: [&str; 8] = ["SPY", "IWM", "EFA", "EEM", "VNQ", "TLT", "GLD", "DBC"];
/// The canaries of the DAA rules: emerging equities and the aggregate bond index.
pub(crate) const CANARY: [&str; 2] = ["VWO", "AGG"];
/// The equity index whose absolute momentum gates global equities momentum.
const GEM_GATE: &str = "SPY";
/// The equity funds of the universes: global equities momentum ranks only these (Antonacci
/// compares US with non-US stocks and keeps bonds for the risk-off side).
pub(crate) const EQUITIES: [&str; 5] = ["SPY", "IWM", "EFA", "EEM", "VNQ"];
/// Faber's 10-month SMA in bars.
const GTAA_SMA: usize = 210;
/// Window of the inverse-vol weights (bars).
const ROT_VOL_N: usize = 63;
/// A rotation target under this weight is not held.
const ROT_MIN_W: f64 = 0.01;
const SEP: &str = " | ";

// ------------------------------------------------------------------ blocks

macro_rules! block {
    ($(#[$m:meta])* $name:ident { $($(#[$vm:meta])* $v:ident => $label:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum $name { $($(#[$vm])* $v),+ }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$v),+];
            /// The block's segment of a spec label.
            pub fn label(self) -> &'static str {
                match self { $($name::$v => $label),+ }
            }
            pub fn parse(s: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|b| b.label() == s.trim())
            }
        }
    };
}

block!(
    /// What turns a rule on.
    Entry {
        Tsmom63 => "TSMOM 63d",
        Tsmom126 => "TSMOM 126d",
        Tsmom252 => "TSMOM 252d",
        Sma20x100 => "SMA 20/100 cross",
        Sma50x200 => "SMA 50/200 cross",
        Donch55 => "Donchian 55/20 breakout",
        High252 => "52-week high breakout",
        Rsi2Dip => "RSI(2) dip in uptrend",
        IbsDip => "IBS dip in uptrend",
        DualMom126 => "Dual momentum 126d vs IEF",
        DualMom252 => "Dual momentum 252d vs IEF",
        XsMom63 => "Sector momentum 63d top 3",
        XsMom126 => "Sector momentum 126d top 2",
        // Round 15 (gen_1065 onward): appended, so the first 1,064 ids keep their blocks.
        DualSpeed => "TSMOM 21/126 agreement",
        Mom12x1 => "TSMOM 12-1 month",
        RocAccel => "TSMOM 63d accelerating",
        Macd => "MACD 12/26/9 trend",
        Keltner => "Keltner 20/2 ATR breakout",
        Squeeze => "Volatility-contraction breakout",
        Breadth => "Sector breadth 6 of 9 above 200d",
        XsMom12x1 => "Sector momentum 12-1 top 3",
        // Round 18 (gen_4171 onward): long-only trend and momentum states, appended.
        /// Bollinger (2001), *Bollinger on Bollinger Bands*: in on a close above the upper band
        /// (20-bar SMA + 2 population sd), held while the close stays above the middle band.
        Bollinger => "Bollinger 20/2 breakout",
        /// Wilder (1978), *New Concepts in Technical Trading Systems*: in when ADX(14) is above
        /// 25 with +DI over -DI, held while +DI stays over -DI.
        Adx => "ADX(14) above 25 with +DI over -DI",
        /// Chande (1995), Aroon, *Technical Analysis of Stocks & Commodities*: in when Aroon(25)
        /// up is at least 70 and over Aroon down, held while up stays over down.
        Aroon => "Aroon(25) up over down",
        /// Hosoda (1969), Ichimoku Kinko Hyo: in on a close above the cloud (the leading spans
        /// computed 26 bars before) with the 9-bar conversion line over the 26-bar base line,
        /// held while the close stays above the cloud.
        Ichimoku => "Ichimoku 9/26/52 above cloud",
        /// Valcu (2004), "Using the Heikin-Ashi technique", *Technical Analysis of Stocks &
        /// Commodities*: in after 3 bullish Heikin-Ashi candles in a row, out after 2 bearish.
        HeikinAshi => "Heikin-Ashi 3-bar trend",
        /// Raschke and Connors (1995), *Street Smarts*: the 3/10 oscillator (SMA(3) - SMA(10))
        /// above zero and above its 16-bar signal line.
        Osc310 => "3/10 oscillator momentum",
        /// Kaufman (1995), *Smarter Trading*: in on a close above a rising Kaufman adaptive
        /// moving average (efficiency ratio over 10 bars, constants of the 2- and 30-bar EMAs),
        /// held while the close stays above it.
        Kama => "Kaufman AMA 10/2/30 trend",
        // Round 20 (gen_5244 onward): multi-asset rotation, appended. Each entry is a method, a
        // momentum lookback (63, 126 or 252 bars over the cash yield, or the 1-3-6-12 month blend)
        // and how many assets it holds; the universe is the vehicle, the safe asset the exit.
        /// Antonacci (2014), *Dual Momentum Investing* (global equities momentum): the whole book is
        /// risk-on only while SPY's excess return over cash for the lookback is positive (absolute
        /// momentum); then the `k` best equity funds of the universe (SPY, IWM, EFA, EEM, VNQ) by
        /// that momentum are held (relative momentum), otherwise everything goes to the safe
        /// asset. A slot with no equity fund left for it (top 3 of the 4-fund universe's two)
        /// goes to the safe asset too.
        GemL63Top1 => "Global equities momentum 63d top 1",
        GemL63Top2 => "Global equities momentum 63d top 2",
        GemL63Top3 => "Global equities momentum 63d top 3",
        GemL126Top1 => "Global equities momentum 126d top 1",
        GemL126Top2 => "Global equities momentum 126d top 2",
        GemL126Top3 => "Global equities momentum 126d top 3",
        GemL252Top1 => "Global equities momentum 252d top 1",
        GemL252Top2 => "Global equities momentum 252d top 2",
        GemL252Top3 => "Global equities momentum 252d top 3",
        GemBlendTop1 => "Global equities momentum 1-3-6-12 blend top 1",
        GemBlendTop2 => "Global equities momentum 1-3-6-12 blend top 2",
        GemBlendTop3 => "Global equities momentum 1-3-6-12 blend top 3",
        /// Faber (2010), "Relative Strength Strategies for Investing" (Cambria working paper): the `k`
        /// best assets of the universe by momentum; each is held only while its own excess return
        /// over cash is positive (Antonacci 2013, "Absolute Momentum"), else its slot goes to the
        /// safe asset.
        RsL63Top1 => "Relative strength 63d top 1 + absolute momentum",
        RsL63Top2 => "Relative strength 63d top 2 + absolute momentum",
        RsL63Top3 => "Relative strength 63d top 3 + absolute momentum",
        RsL126Top1 => "Relative strength 126d top 1 + absolute momentum",
        RsL126Top2 => "Relative strength 126d top 2 + absolute momentum",
        RsL126Top3 => "Relative strength 126d top 3 + absolute momentum",
        RsL252Top1 => "Relative strength 252d top 1 + absolute momentum",
        RsL252Top2 => "Relative strength 252d top 2 + absolute momentum",
        RsL252Top3 => "Relative strength 252d top 3 + absolute momentum",
        RsBlendTop1 => "Relative strength 1-3-6-12 blend top 1 + absolute momentum",
        RsBlendTop2 => "Relative strength 1-3-6-12 blend top 2 + absolute momentum",
        RsBlendTop3 => "Relative strength 1-3-6-12 blend top 3 + absolute momentum",
        /// Faber (2007), "A Quantitative Approach to Tactical Asset Allocation" (*Journal of Wealth
        /// Management*, ranked version of the 2013 update and Faber & Richardson 2009, *The Ivy
        /// Portfolio*): the `k` best assets by momentum, each held only while it closes above its
        /// 10-month (210-bar) SMA, else its slot goes to the safe asset.
        GtaaL63Top1 => "GTAA 63d top 1 above 10-month SMA",
        GtaaL63Top2 => "GTAA 63d top 2 above 10-month SMA",
        GtaaL63Top3 => "GTAA 63d top 3 above 10-month SMA",
        GtaaL126Top1 => "GTAA 126d top 1 above 10-month SMA",
        GtaaL126Top2 => "GTAA 126d top 2 above 10-month SMA",
        GtaaL126Top3 => "GTAA 126d top 3 above 10-month SMA",
        GtaaL252Top1 => "GTAA 252d top 1 above 10-month SMA",
        GtaaL252Top2 => "GTAA 252d top 2 above 10-month SMA",
        GtaaL252Top3 => "GTAA 252d top 3 above 10-month SMA",
        GtaaBlendTop1 => "GTAA 1-3-6-12 blend top 1 above 10-month SMA",
        GtaaBlendTop2 => "GTAA 1-3-6-12 blend top 2 above 10-month SMA",
        GtaaBlendTop3 => "GTAA 1-3-6-12 blend top 3 above 10-month SMA",
        /// Keller & Keuning (2018), "Breadth Momentum and the Canary Universe: Defensive Asset
        /// Allocation" (SSRN): the `k` best assets by momentum, with a risky share of 1, 1/2 or 0
        /// as both, one or none of the canaries (VWO and AGG, AGG standing in for the paper's BND)
        /// have positive momentum; the rest goes to the safe asset.
        CanaryL63Top1 => "VWO/AGG canary 63d top 1",
        CanaryL63Top2 => "VWO/AGG canary 63d top 2",
        CanaryL63Top3 => "VWO/AGG canary 63d top 3",
        CanaryL126Top1 => "VWO/AGG canary 126d top 1",
        CanaryL126Top2 => "VWO/AGG canary 126d top 2",
        CanaryL126Top3 => "VWO/AGG canary 126d top 3",
        CanaryL252Top1 => "VWO/AGG canary 252d top 1",
        CanaryL252Top2 => "VWO/AGG canary 252d top 2",
        CanaryL252Top3 => "VWO/AGG canary 252d top 3",
        CanaryBlendTop1 => "VWO/AGG canary 1-3-6-12 blend top 1",
        CanaryBlendTop2 => "VWO/AGG canary 1-3-6-12 blend top 2",
        CanaryBlendTop3 => "VWO/AGG canary 1-3-6-12 blend top 3",
        /// Moskowitz, Ooi & Pedersen (2012), "Time series momentum" (*Journal of Financial
        /// Economics*), across asset classes, and Faber's (2007) equal-weight timing model: every asset
        /// of the universe is held while its own momentum is positive; a failing asset's share goes to
        /// the safe asset. With inverse-vol sizing it is trend-filtered risk parity.
        AssetTrendL63 => "Asset-class trend 63d all assets",
        AssetTrendL126 => "Asset-class trend 126d all assets",
        AssetTrendL252 => "Asset-class trend 252d all assets",
        AssetTrendBlend => "Asset-class trend 1-3-6-12 blend all assets",
        /// Maillard, Roncalli & Teiletche (2010), "The properties of equally weighted risk
        /// contribution portfolios" (*Journal of Portfolio Management*): every asset of the universe,
        /// always; with inverse-vol sizing a naive risk parity (the uncorrelated case of equal risk
        /// contribution), with equal weight the rebalanced equal-weight baseline. No timing, so the
        /// safe asset never takes a share (folded to cash).
        HoldAll => "All assets held (no timing)",
        // Round 22 (gen_6198 onward): long-only entry types the grammar did not have, appended
        // after the rotations, so every earlier entry keeps its place.
        /// Seban (2006), *Tout le monde merite d'etre riche*: the SuperTrend, an ATR(10) band 3
        /// ATRs either side of the bar's midpoint that only tightens; in while the trend is up
        /// (a close above the upper band turns it up, a close below the lower band down).
        Supertrend => "SuperTrend 10/3 ATR trend",
        /// Wilder (1978), *New Concepts in Technical Trading Systems*: the parabolic stop and
        /// reverse (step 0.02, maximum 0.2); in while it trails under the price.
        Psar => "Parabolic SAR 0.02/0.2 trend",
        /// Botes and Siepman (2010), "The Vortex Indicator", *Technical Analysis of Stocks &
        /// Commodities*: in when VI+(14) is over VI-(14) and above 1, held while it stays over.
        Vortex => "Vortex(14) VI+ over VI-",
        /// Crabel (1990), *Day Trading with Short Term Price Patterns and Opening Range
        /// Breakout*: in on a close above the high of an NR7 bar (the day before, the narrowest
        /// high-low range of the last 7), held while the close stays at or above its 20-bar low.
        Nr7 => "NR7 narrow-range breakout",
        /// George and Hwang (2004), "The 52-Week High and Momentum Investing", *Journal of
        /// Finance*: in on a close within 5% of the 252-bar closing high, held until it is more
        /// than 10% below it.
        NearHigh => "Within 5% of 52-week high",
        /// Bollinger (2001), *Bollinger on Bollinger Bands*, "the squeeze": in on a close above
        /// the upper 20/2 band when the bandwidth made its 126-bar low in the 5 bars before,
        /// held while the close stays above the middle band.
        BbSqueeze => "Bollinger squeeze 126d low breakout",
        /// Ariel (1987), "A monthly effect in stock returns", and Lakonishok and Smidt (1988),
        /// *Review of Financial Studies*: bought at the close of the month's last trading day,
        /// sold after the close of the third trading day of the next, only above the 200-bar SMA.
        TurnOfMonth => "Turn of the month in uptrend",
        /// Connors and Alvarez (2009), *Short Term Trading Strategies That Work* ("Double 7s"):
        /// above the 200-bar SMA, in on a close at a 7-bar closing low, out on a close at a 7-bar
        /// closing high (or when the uptrend breaks).
        Double7 => "Double 7s dip in uptrend",
    }
);

block!(
    /// Market-wide gate on every entry (and a reason to exit).
    Filter {
        None => "no filter",
        Trend200 => "SPY above 200d SMA",
        VixTerm => "VIX below VIX3M",
        Credit => "HYG/IEF above 50d SMA",
        VolRegime => "SPY 20d vol below 1y median",
        DdRegime => "SPY within 10% of 1y high",
    }
);

block!(
    /// Weight of a position (a fraction of equity, at most 1).
    Sizing {
        Equal => "equal weight",
        Vol10 => "vol target 10%",
        Vol20 => "vol target 20%",
        AtrRisk => "ATR risk 2%",
        /// Round 20, rotation only: weights over the held candidates in proportion to 1 / their
        /// 63-bar vol (naive risk parity, Maillard, Roncalli & Teiletche 2010).
        InvVol => "inverse vol 63d",
    }
);

block!(
    /// Exit on top of the signal turning off.
    Exit {
        Flip => "signal flip",
        AtrTrail => "ATR trail 3x",
        TimeStop => "time stop",
        DdFloor => "drawdown floor 25%",
        Chandelier => "chandelier 3x ATR(22)",
        ProfitTrail => "profit-take 15% then trail",
        /// Round 20, rotation only: where the share of a slot whose asset is not held goes.
        SafeCash => "safe asset cash",
        SafeIef => "safe asset IEF",
        SafeTlt => "safe asset TLT",
    }
);

impl Exit {
    /// The safe asset of a round-20 rotation exit: `Some("")` for cash, `None` for the other
    /// exits.
    pub fn safe_symbol(self) -> Option<&'static str> {
        Some(match self {
            Exit::SafeCash => "",
            Exit::SafeIef => BOND,
            Exit::SafeTlt => "TLT",
            _ => return None,
        })
    }
}

block!(
    /// How often a rule acts on its signal (round 17). `Daily` is every rule before
    /// `gen_2683` and is left out of the label.
    Cadence {
        Daily => "daily check",
        Weekly => "weekly check",
        Biweekly => "check every 2 weeks",
        HeldWeekly => "weekly check + 21d min hold",
        /// Round 20, rotation only: the last bar of each calendar month (and the first bar).
        Monthly => "monthly check",
    }
);

impl Cadence {
    /// Whether the rule acts on this bar: every bar, or the first bar of a calendar week (of an
    /// even-numbered week for `Biweekly`) and the first traded bar. `prev_week` is the
    /// calendar week of the bar before (bars up to this one only). `Monthly` (round 20) acts on
    /// the last bar of each calendar month (`month_end`, calendar knowledge only, as the
    /// monthly rules read it) and the first traded bar.
    fn due(self, first: bool, month_end: bool, week: i64, prev_week: Option<i64>) -> bool {
        let new_week = prev_week != Some(week);
        match self {
            Cadence::Daily => true,
            Cadence::Weekly | Cadence::HeldWeekly => first || new_week,
            Cadence::Biweekly => first || (new_week && week.rem_euclid(2) == 0),
            Cadence::Monthly => first || month_end,
        }
    }
}

/// Calendar week (Monday to Sunday) of a bar time, as the engine's weekly rebalance counts it.
pub(crate) fn week_of(t: i64) -> i64 {
    (t.div_euclid(86_400) + 3).div_euclid(7)
}

block!(
    /// What is traded.
    Vehicle {
        Spy => "SPY shares",
        Qqq => "QQQ shares",
        Sso => "2x SPY (SSO)",
        Qld => "2x QQQ (QLD)",
        Upro => "3x SPY (UPRO)",
        Tqqq => "3x QQQ (TQQQ)",
        SpyCc => "SPY + covered call",
        QqqItm => "QQQ deep ITM call",
        Sectors => "sector ETFs",
        QqqCc => "QQQ + covered call",
        QldCc => "2x QQQ (QLD) + covered call",
        SpyItm => "SPY deep ITM call",
        QqqSpread => "QQQ + call spread overlay",
        /// Round 20: the universes of the rotation rules (symbols in the label, no commas: the
        /// lab's CSV is comma separated).
        Rot4 => "4-asset rotation (SPY/EFA/TLT/GLD)",
        Rot6 => "6-asset rotation (SPY/EFA/IWM/TLT/GLD/DBC)",
        Rot8 => "8-asset rotation (SPY/IWM/EFA/EEM/VNQ/TLT/GLD/DBC)",
    }
);

/// How an entry produces its signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// A trend state on one index.
    State,
    /// A dip bought in an uptrend, held until it reverts.
    Event,
    /// The index or bonds, by relative momentum, monthly.
    Dual,
    /// The best sectors by momentum, monthly.
    Basket,
    /// Round 20: weights across a multi-asset universe and a safe asset, set on check bars.
    Rotation,
}

/// How a rotation entry picks (round 20).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Method {
    /// Antonacci's global equities momentum: SPY's absolute momentum gates the whole book.
    Gem,
    /// Top `k` by momentum, each with its own absolute-momentum filter.
    RelStrength,
    /// Top `k` by momentum, each above its 10-month SMA (Faber's GTAA).
    Gtaa,
    /// Top `k` by momentum, the risky share set by the VWO/AGG canaries (Keller's DAA).
    Canary,
    /// Every asset while its own momentum is positive.
    AssetTrend,
    /// Every asset, always.
    HoldAll,
}

/// Momentum of a rotation entry: excess return over cash for one window, or the mean of the
/// 1, 3, 6 and 12 month (21, 63, 126, 252-bar) excess returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Look {
    Bars(usize),
    Blend,
}

/// The parts of a rotation entry, decoded from its place in [`Entry::ALL`] (see
/// [`Entry::rotation`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rot {
    pub method: Method,
    /// `None` for every asset held (no momentum is read).
    pub look: Option<Look>,
    /// Assets held: the `k` best by momentum, or `None` for every asset of the universe.
    pub k: Option<usize>,
}

/// The lookbacks of round 20, in the entry order.
const LOOKS: [Look; 4] = [
    Look::Bars(63),
    Look::Bars(126),
    Look::Bars(252),
    Look::Blend,
];
/// The windows of the 1-3-6-12 month blend (bars).
const BLEND: [usize; 4] = [21, 63, 126, 252];
/// The ranked methods, in the entry order (each 4 lookbacks x top 1, 2, 3).
const RANKED: [Method; 4] = [
    Method::Gem,
    Method::RelStrength,
    Method::Gtaa,
    Method::Canary,
];
const TOP_KS: usize = 3;

impl Entry {
    pub fn kind(self) -> EntryKind {
        if self.is_rotation() {
            return EntryKind::Rotation;
        }
        match self {
            Entry::Rsi2Dip | Entry::IbsDip | Entry::TurnOfMonth | Entry::Double7 => {
                EntryKind::Event
            }
            Entry::DualMom126 | Entry::DualMom252 => EntryKind::Dual,
            Entry::XsMom63 | Entry::XsMom126 | Entry::XsMom12x1 => EntryKind::Basket,
            _ => EntryKind::State,
        }
    }
    /// Whether this is a round-20 rotation entry.
    pub fn is_rotation(self) -> bool {
        (V4_ENTRIES..V5_ENTRIES).contains(&(self as usize))
    }
    /// Method, lookback and holdings of a round-20 rotation entry (`None` before round 20).
    /// The entries come in a fixed order: the four ranked methods, each over the four
    /// lookbacks, each with top 1, 2 and 3; then the asset-class trend over the four lookbacks;
    /// then every asset held. A test checks every label against its decoded parts.
    pub fn rotation(self) -> Option<Rot> {
        if !self.is_rotation() {
            return None;
        }
        let i = self as usize - V4_ENTRIES;
        let per = LOOKS.len() * TOP_KS;
        let ranked = RANKED.len() * per;
        Some(if i < ranked {
            Rot {
                method: RANKED[i / per],
                look: Some(LOOKS[i % per / TOP_KS]),
                k: Some(i % TOP_KS + 1),
            }
        } else if i < ranked + LOOKS.len() {
            Rot {
                method: Method::AssetTrend,
                look: Some(LOOKS[i - ranked]),
                k: None,
            }
        } else {
            Rot {
                method: Method::HoldAll,
                look: None,
                k: None,
            }
        })
    }
    /// Momentum lookback of the monthly rules (bars); a rotation entry's window (252, unread,
    /// for the blend, which reads its own four windows, and for every asset held).
    fn lookback(self) -> usize {
        match self.rotation() {
            Some(Rot {
                look: Some(Look::Bars(l)),
                ..
            }) => return l,
            Some(_) => return 252,
            None => {}
        }
        match self {
            Entry::DualMom126 | Entry::XsMom126 => 126,
            Entry::XsMom63 => 63,
            _ => 252,
        }
    }
    /// The source of a round-18 or later entry, appended to the rule's citation (`None`
    /// before).
    pub fn citation(self) -> Option<&'static str> {
        Some(match self {
            Entry::Supertrend => "Seban (2006) SuperTrend",
            Entry::Psar => "Wilder (1978) parabolic stop and reverse",
            Entry::Vortex => "Botes & Siepman (2010) vortex indicator",
            Entry::Nr7 => "Crabel (1990) NR7 narrow-range breakout",
            Entry::NearHigh => "George & Hwang (2004) 52-week high momentum",
            Entry::BbSqueeze => "Bollinger (2001) bandwidth squeeze",
            Entry::TurnOfMonth => {
                "Ariel (1987), Lakonishok & Smidt (1988) turn-of-the-month effect"
            }
            Entry::Double7 => "Connors & Alvarez (2009) Double 7s",
            Entry::Bollinger => "Bollinger (2001) Bollinger bands",
            Entry::Adx => "Wilder (1978) ADX and directional movement",
            Entry::Aroon => "Chande (1995) Aroon",
            Entry::Ichimoku => "Hosoda (1969) Ichimoku cloud",
            Entry::HeikinAshi => "Valcu (2004) Heikin-Ashi",
            Entry::Osc310 => "Raschke & Connors (1995) 3/10 oscillator",
            Entry::Kama => "Kaufman (1995) adaptive moving average",
            e => match e.rotation()?.method {
                Method::Gem => "Antonacci (2014) global equities momentum",
                Method::RelStrength => {
                    "Faber (2010) relative strength across asset classes; Antonacci (2013) absolute momentum"
                }
                Method::Gtaa => {
                    "Faber (2007, 2013) tactical asset allocation, top k above the 10-month SMA"
                }
                Method::Canary => "Keller & Keuning (2018) defensive asset allocation canaries",
                Method::AssetTrend => {
                    "Moskowitz, Ooi & Pedersen (2012) time-series momentum across asset classes; Faber (2007) timing model"
                }
                Method::HoldAll => {
                    "Maillard, Roncalli & Teiletche (2010) risk parity (inverse vol, no timing)"
                }
            },
        })
    }
    fn top_k(self) -> usize {
        if matches!(self, Entry::XsMom63 | Entry::XsMom12x1) {
            3
        } else {
            2
        }
    }
}

/// Leverage and option tier of a vehicle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    Shares,
    Lev2,
    Lev3,
    CoveredCall,
    ItmCall,
    Basket,
    /// Shares plus a bull call debit spread.
    CallSpread,
    /// A round-20 rotation universe (shares of several funds, at most 100% in all).
    Rotation,
}

impl Vehicle {
    pub fn tier(self) -> Tier {
        match self {
            Vehicle::Spy | Vehicle::Qqq => Tier::Shares,
            Vehicle::Sso | Vehicle::Qld => Tier::Lev2,
            Vehicle::Upro | Vehicle::Tqqq => Tier::Lev3,
            Vehicle::SpyCc | Vehicle::QqqCc | Vehicle::QldCc => Tier::CoveredCall,
            Vehicle::QqqItm | Vehicle::SpyItm => Tier::ItmCall,
            Vehicle::Sectors => Tier::Basket,
            Vehicle::QqqSpread => Tier::CallSpread,
            Vehicle::Rot4 | Vehicle::Rot6 | Vehicle::Rot8 => Tier::Rotation,
        }
    }
    /// Daily multiple of the fund traded (the ITM call counts as 1, as in the catalog).
    pub fn leverage(self) -> u8 {
        match self {
            Vehicle::Sso | Vehicle::Qld | Vehicle::QldCc => 2,
            Vehicle::Upro | Vehicle::Tqqq => 3,
            _ => 1,
        }
    }
    /// The funds a rotation universe ranks and holds (empty for every other vehicle).
    pub fn universe(self) -> &'static [&'static str] {
        match self {
            Vehicle::Rot4 => &ROT4,
            Vehicle::Rot6 => &ROT6,
            Vehicle::Rot8 => &ROT8,
            _ => &[],
        }
    }
    /// The unlevered index the signal is read on ("" for the basket and the rotations).
    pub fn base(self) -> &'static str {
        match self {
            Vehicle::Spy | Vehicle::Sso | Vehicle::Upro | Vehicle::SpyCc | Vehicle::SpyItm => "SPY",
            Vehicle::Qqq
            | Vehicle::Qld
            | Vehicle::Tqqq
            | Vehicle::QqqItm
            | Vehicle::QqqCc
            | Vehicle::QldCc
            | Vehicle::QqqSpread => "QQQ",
            Vehicle::Sectors | Vehicle::Rot4 | Vehicle::Rot6 | Vehicle::Rot8 => "",
        }
    }
    /// The fund bought (the option underlying for the option vehicles).
    pub fn traded(self) -> &'static str {
        match self {
            Vehicle::Sso => "SSO",
            Vehicle::Qld | Vehicle::QldCc => "QLD",
            Vehicle::Upro => "UPRO",
            Vehicle::Tqqq => "TQQQ",
            v => v.base(),
        }
    }
}

// ------------------------------------------------------------------ specs

/// One generated rule: five blocks, its check cadence and its place in [`generated_specs`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GenSpec {
    /// 0-based position; the id is `gen_{index + 1:04}`.
    pub index: usize,
    pub entry: Entry,
    pub filter: Filter,
    pub sizing: Sizing,
    pub exit: Exit,
    pub vehicle: Vehicle,
    pub cadence: Cadence,
}

type Blocks = (Entry, Filter, Sizing, Exit, Vehicle, Cadence);

impl GenSpec {
    pub fn id(&self) -> String {
        format!("gen_{:04}", self.index + 1)
    }
    fn blocks(&self) -> Blocks {
        (
            self.entry,
            self.filter,
            self.sizing,
            self.exit,
            self.vehicle,
            self.cadence,
        )
    }
    /// `entry | filter | sizing | exit | vehicle`, each segment a block label, then
    /// ` | cadence` for a rule that does not check daily (round 17), so every earlier label
    /// stays as it was.
    pub fn label(&self) -> String {
        let mut v = vec![
            self.entry.label(),
            self.filter.label(),
            self.sizing.label(),
            self.exit.label(),
            self.vehicle.label(),
        ];
        if self.cadence != Cadence::Daily {
            v.push(self.cadence.label());
        }
        v.join(SEP)
    }
    /// The blocks of a label (index 0: labels carry no position). Five segments are a daily
    /// rule; a sixth names the cadence.
    pub fn parse_label(s: &str) -> Option<GenSpec> {
        let p: Vec<&str> = s.split(SEP.trim()).collect();
        let (e, f, z, x, v, c) = match p[..] {
            [e, f, z, x, v] => (e, f, z, x, v, Cadence::Daily),
            [e, f, z, x, v, c] => (e, f, z, x, v, Cadence::parse(c)?),
            _ => return None,
        };
        Some(GenSpec {
            index: 0,
            entry: Entry::parse(e)?,
            filter: Filter::parse(f)?,
            sizing: Sizing::parse(z)?,
            exit: Exit::parse(x)?,
            vehicle: Vehicle::parse(v)?,
            cadence: c,
        })
    }
    /// 0-based index of a `gen_NNNN` id.
    pub fn index_of(id: &str) -> Option<usize> {
        let n: usize = id.strip_prefix("gen_")?.parse().ok()?;
        (n >= 1 && id.len() >= 8).then(|| n - 1)
    }

    pub fn uses_options(&self) -> bool {
        matches!(
            self.vehicle.tier(),
            Tier::CoveredCall | Tier::ItmCall | Tier::CallSpread
        )
    }
    /// The same rule in its canonical blocks: equivalent combinations map to one spec.
    /// * A dip is held only while the index is above its 200-bar SMA, so on SPY (and its 2x and
    ///   3x funds) the SPY trend filter adds nothing: it is the same rule with no filter.
    /// * ATR risk sizing does not apply to a call whose loss is its premium: on the ITM call
    ///   vehicle it is the same rule as equal weight.
    /// * A rotation holding one asset weights it the same whether equal or by inverse vol, and
    ///   one holding every asset always never uses its safe asset (cash).
    fn canonical(mut self) -> Self {
        if let Some(r) = self.entry.rotation() {
            if r.k == Some(1) && self.sizing == Sizing::InvVol {
                self.sizing = Sizing::Equal;
            }
            if r.method == Method::HoldAll {
                self.exit = Exit::SafeCash;
            }
        }
        if self.entry.kind() == EntryKind::Event
            && self.vehicle.base() == MARKET
            && self.filter == Filter::Trend200
        {
            self.filter = Filter::None;
        }
        if self.vehicle.tier() == Tier::ItmCall && self.sizing == Sizing::AtrRisk {
            self.sizing = Sizing::Equal;
        }
        self
    }

    /// The leverage conventions of the catalog: 3x funds carry a market filter and vol or ATR
    /// sizing, 2x funds vol or ATR sizing; options only on trend states; the basket in shares.
    fn allowed(&self) -> bool {
        let tier = self.vehicle.tier();
        let kind = self.entry.kind();
        // Round 20: rotation entries only on the universes, with no filter, equal or inverse-vol
        // weights, a safe asset and a slow cadence; those blocks on nothing else.
        let rotation = kind == EntryKind::Rotation;
        let rotation_blocks = [
            tier == Tier::Rotation,
            self.exit.safe_symbol().is_some(),
            self.sizing == Sizing::InvVol,
            self.cadence == Cadence::Monthly,
        ];
        if rotation {
            return rotation_blocks[0]
                && rotation_blocks[1]
                && matches!(self.sizing, Sizing::Equal | Sizing::InvVol)
                && self.filter == Filter::None
                && ROT_CADENCES.contains(&self.cadence);
        }
        if rotation_blocks.iter().any(|x| *x) {
            return false;
        }
        let vehicle_ok = match kind {
            EntryKind::Rotation => false,
            EntryKind::Basket => tier == Tier::Basket,
            EntryKind::State => tier != Tier::Basket,
            EntryKind::Event | EntryKind::Dual => {
                matches!(tier, Tier::Shares | Tier::Lev2 | Tier::Lev3)
            }
        };
        // The profit-take halves a position: not done to the ITM call (one contract).
        let exit_ok = !(self.exit == Exit::ProfitTrail && tier == Tier::ItmCall);
        // A dip is bought and sold within days: checking it weekly is another rule.
        let cadence_ok = self.cadence == Cadence::Daily || kind != EntryKind::Event;
        vehicle_ok
            && exit_ok
            && cadence_ok
            && match self.vehicle.leverage() {
                3 => self.filter != Filter::None && self.sizing != Sizing::Equal,
                2 => self.sizing != Sizing::Equal,
                _ => true,
            }
    }

    /// Symbols the rule reads or trades (its universe).
    pub fn symbols(&self) -> Vec<String> {
        let mut v: Vec<&str> = Vec::new();
        if let Some(r) = self.entry.rotation() {
            // The universe, the canaries, then the safe asset (when not cash).
            v.extend(self.vehicle.universe());
            if r.method == Method::Canary {
                v.extend(CANARY);
            }
            v.extend(self.exit.safe_symbol().filter(|s| !s.is_empty()));
        } else if self.entry.kind() == EntryKind::Basket {
            v.extend(SECTORS);
        } else {
            v.push(self.vehicle.base());
            v.push(self.vehicle.traded());
        }
        if self.entry == Entry::Breadth {
            v.extend(SECTORS);
        }
        if matches!(
            self.filter,
            Filter::Trend200 | Filter::VolRegime | Filter::DdRegime
        ) {
            v.push(MARKET);
        }
        if self.entry.kind() == EntryKind::Dual || self.filter == Filter::Credit {
            v.push(BOND);
        }
        if self.filter == Filter::Credit {
            v.push(CREDIT);
        }
        let mut out: Vec<String> = Vec::new();
        for s in v {
            if !out.iter().any(|x| x == s) {
                out.push(s.to_string());
            }
        }
        out
    }

    pub fn info(&self) -> StrategyInfo {
        let options = self.uses_options();
        let mut optional = vec!["^IRX".to_string()];
        if self.filter == Filter::VixTerm || options {
            optional.push("^VIX".into());
        }
        if self.filter == Filter::VixTerm {
            optional.push("^VIX3M".into());
        }
        let symbols = self.symbols();
        let n = symbols.len() as u32;
        StrategyInfo {
            id: self.id(),
            name: self.label(),
            category: if options {
                StrategyCategory::Options
            } else {
                StrategyCategory::Equity
            },
            citation: {
                let mut c = "Generated by the strategy grammar (crates/bm-backtest/src/strategies/generated.rs): Moskowitz, Ooi & Pedersen (2012) time-series momentum; Faber (2007) trend filter; Antonacci (2014) dual momentum; Moreira & Muir (2017) volatility-managed portfolios; Connors & Alvarez (2009) short-term dips".to_string();
                if let Some(x) = self.entry.citation() {
                    c.push_str("; ");
                    c.push_str(x);
                }
                if let Some(r) = self.entry.rotation() {
                    if r.look == Some(Look::Blend) {
                        c.push_str("; 1-3-6-12 month momentum blend after Keller & Keuning (2017) vigilant asset allocation (equal weights here)");
                    }
                    if self.sizing == Sizing::InvVol && r.method != Method::HoldAll {
                        c.push_str("; inverse-vol weights as naive risk parity (Maillard, Roncalli & Teiletche 2010)");
                    }
                }
                c
            },
            description: if self.entry.is_rotation() {
                self.rotation_description()
            } else {
                format!(
                "Generated rule: entry {}, filter {}, sizing {}, exit {} (always also on the entry signal turning off), traded as {}.{} Signals use bars up to the close and fill at the next open. Long only, no margin, no puts. Screened on SYNTHETIC scenarios only (bm-lab generate), not market data.",
                self.entry.label(),
                self.filter.label(),
                self.sizing.label(),
                self.exit.label(),
                self.vehicle.label(),
                match self.cadence {
                    Cadence::Daily => String::new(),
                    c => format!(" Cadence {}: entries, signal and filter exits and resizes (10% band) only on check bars; stops on any bar.", c.label()),
                }
            )
            },
            params: Vec::new(),
            required_symbols: symbols,
            optional_symbols: optional,
            min_symbols: n,
            max_symbols: n,
            synthetic_options: options,
        }
    }

    /// The description of a round-20 rotation rule.
    fn rotation_description(&self) -> String {
        let safe = match self.exit.safe_symbol() {
            Some("") | None => "cash".to_string(),
            Some(s) => s.to_string(),
        };
        format!(
            "Generated rotation rule: {} over the {}; a share not held goes to the safe asset ({safe}); {} across the holdings; {}: the ranking, the filters and the weights are recomputed only on check bars and a resize smaller than 10% waits (no stops in between). Signals use bars up to the close and fill at the next open. Long only, at most 100% gross, no leverage, no options. Screened on SYNTHETIC scenarios only (bm-lab generate), not market data.",
            self.entry.label(),
            self.vehicle.label(),
            self.sizing.label(),
            self.cadence.label(),
        )
    }

    pub fn build(&self) -> GenStrategy {
        GenStrategy::new(*self, Knobs::of(self))
    }

    /// The numeric parameters this rule's blocks read, each at its default (the value `build`
    /// uses): entry windows, the filter's SMA, the sizing's target, the exit's setting. Windows
    /// are in bars; `vol_target`, `atr_risk` and `dd_floor` are fractions. The VIX filter, equal
    /// weight and the signal-flip exit have none.
    pub fn param_specs(&self) -> Vec<ParamSpec> {
        let k = Knobs::of(self);
        let win = |key: &str, label: &str, v: usize| ParamSpec {
            key: key.into(),
            label: label.into(),
            default: v as f64,
            min: 2.0,
            max: 1_000.0,
        };
        let mut v = Vec::new();
        if let Some(r) = self.entry.rotation() {
            // Only a single momentum window is a number of the rule; the blend, the 10-month SMA,
            // the vol window and the canaries are fixed by their sources.
            if let Some(Look::Bars(_)) = r.look {
                v.push(win("lookback", "momentum lookback (bars)", k.lookback));
            }
            return v;
        }
        match self.entry {
            Entry::Sma20x100 | Entry::Sma50x200 => {
                v.push(win("sma_fast", "fast SMA (bars)", k.fast));
                v.push(win("sma_slow", "slow SMA (bars)", k.slow));
            }
            Entry::DualSpeed => {
                v.push(win("sma_fast", "fast momentum lookback (bars)", k.fast));
                v.push(win("sma_slow", "slow momentum lookback (bars)", k.slow));
            }
            Entry::Macd => {
                v.push(win("sma_fast", "fast EMA (bars)", k.fast));
                v.push(win("sma_slow", "slow EMA (bars)", k.slow));
            }
            Entry::Keltner => {
                v.push(win(
                    "entry_window",
                    "Keltner EMA and ATR window (bars)",
                    k.entry_win,
                ));
            }
            Entry::Squeeze => {
                v.push(win("entry_window", "breakout window (bars)", k.entry_win));
                v.push(win("exit_window", "exit low window (bars)", k.exit_win));
            }
            Entry::Breadth => {
                v.push(win("uptrend_sma", "sector SMA (bars)", k.uptrend));
            }
            Entry::Bollinger => {
                v.push(win(
                    "entry_window",
                    "Bollinger SMA and band window (bars)",
                    k.entry_win,
                ));
            }
            Entry::Adx => {
                v.push(win("entry_window", "ADX and DI window (bars)", k.entry_win));
            }
            Entry::Aroon => {
                v.push(win("entry_window", "Aroon window (bars)", k.entry_win));
            }
            Entry::Ichimoku => {
                v.push(win("sma_fast", "Ichimoku conversion line (bars)", k.fast));
                v.push(win(
                    "sma_slow",
                    "Ichimoku base line and displacement (bars)",
                    k.slow,
                ));
            }
            Entry::HeikinAshi => {
                v.push(win(
                    "entry_window",
                    "bullish Heikin-Ashi candles to enter",
                    k.entry_win,
                ));
                v.push(win(
                    "exit_window",
                    "bearish Heikin-Ashi candles to exit",
                    k.exit_win,
                ));
            }
            Entry::Osc310 => {
                v.push(win("sma_fast", "oscillator fast SMA (bars)", k.fast));
                v.push(win("sma_slow", "oscillator slow SMA (bars)", k.slow));
            }
            Entry::Kama => {
                v.push(win(
                    "lookback",
                    "KAMA efficiency-ratio window (bars)",
                    k.lookback,
                ));
            }
            Entry::Supertrend => {
                v.push(win(
                    "entry_window",
                    "SuperTrend ATR window (bars)",
                    k.entry_win,
                ));
            }
            // Wilder's step and maximum are fractions fixed by the source: no window.
            Entry::Psar => {}
            Entry::Vortex => {
                v.push(win("entry_window", "vortex window (bars)", k.entry_win));
            }
            Entry::Nr7 => {
                v.push(win(
                    "entry_window",
                    "narrow-range window (bars)",
                    k.entry_win,
                ));
                v.push(win("exit_window", "exit low window (bars)", k.exit_win));
            }
            Entry::NearHigh => {
                v.push(win(
                    "entry_window",
                    "closing-high window (bars)",
                    k.entry_win,
                ));
            }
            Entry::BbSqueeze => {
                v.push(win(
                    "entry_window",
                    "Bollinger SMA and band window (bars)",
                    k.entry_win,
                ));
                v.push(win("lookback", "bandwidth low window (bars)", k.lookback));
            }
            Entry::TurnOfMonth => {
                v.push(win("uptrend_sma", "uptrend SMA (bars)", k.uptrend));
            }
            Entry::Double7 => {
                v.push(win(
                    "entry_window",
                    "closing low and high window (bars)",
                    k.entry_win,
                ));
                v.push(win("uptrend_sma", "uptrend SMA (bars)", k.uptrend));
            }
            Entry::Donch55 | Entry::High252 => {
                v.push(win("entry_window", "breakout window (bars)", k.entry_win));
                v.push(win("exit_window", "exit low window (bars)", k.exit_win));
            }
            Entry::Rsi2Dip | Entry::IbsDip => {
                v.push(win("uptrend_sma", "uptrend SMA (bars)", k.uptrend));
            }
            _ => v.push(win("lookback", "momentum lookback (bars)", k.lookback)),
        }
        match self.filter {
            Filter::Trend200 | Filter::Credit => {
                v.push(win("filter_sma", "filter SMA (bars)", k.filter_sma))
            }
            Filter::VolRegime | Filter::DdRegime => {
                v.push(win("filter_sma", "filter window (bars)", k.filter_sma))
            }
            Filter::None | Filter::VixTerm => {}
        }
        let frac = |key: &str, label: &str, d: f64, min: f64, max: f64| ParamSpec {
            key: key.into(),
            label: label.into(),
            default: d,
            min,
            max,
        };
        match self.sizing {
            Sizing::Vol10 | Sizing::Vol20 => {
                v.push(frac("vol_target", "vol target", k.vol_target, 0.01, 1.0))
            }
            Sizing::AtrRisk if self.vehicle.tier() != Tier::ItmCall => v.push(frac(
                "atr_risk",
                "ATR risk per trade",
                k.atr_risk,
                0.001,
                0.2,
            )),
            _ => {}
        }
        match self.exit {
            Exit::AtrTrail => v.push(frac(
                "atr_trail",
                "ATR trail multiple",
                k.atr_trail,
                0.5,
                10.0,
            )),
            Exit::TimeStop => v.push(win("time_stop", "time stop (bars)", k.hold)),
            Exit::DdFloor => v.push(frac("dd_floor", "drawdown floor", k.dd_budget, 0.05, 0.9)),
            Exit::Chandelier => v.push(frac(
                "atr_trail",
                "chandelier ATR multiple",
                k.atr_trail,
                0.5,
                10.0,
            )),
            Exit::ProfitTrail => v.push(frac(
                "atr_trail",
                "ATR trail multiple after the profit-take",
                k.atr_trail,
                0.5,
                10.0,
            )),
            Exit::Flip | Exit::SafeCash | Exit::SafeIef | Exit::SafeTlt => {}
        }
        v
    }

    /// The rule with some of [`param_specs`](Self::param_specs) overridden (windows round to
    /// whole bars). An unknown key or a value outside its range is an error. With no
    /// overrides it is the same strategy as [`build`](Self::build).
    pub fn build_with(&self, overrides: &HashMap<String, f64>) -> Result<GenStrategy, String> {
        let specs = self.param_specs();
        let mut k = Knobs::of(self);
        for (key, &x) in overrides {
            let p = specs
                .iter()
                .find(|p| &p.key == key)
                .ok_or_else(|| format!("{}: no parameter '{key}'", self.id()))?;
            if !x.is_finite() || x < p.min || x > p.max {
                return Err(format!(
                    "{}: {key} = {x} is outside {}..={}",
                    self.id(),
                    p.min,
                    p.max
                ));
            }
            let bars = x.round() as usize;
            match key.as_str() {
                "lookback" => k.lookback = bars,
                "sma_fast" => k.fast = bars,
                "sma_slow" => k.slow = bars,
                "entry_window" => k.entry_win = bars,
                "exit_window" => k.exit_win = bars,
                "uptrend_sma" => k.uptrend = bars,
                "filter_sma" => k.filter_sma = bars,
                "time_stop" => k.hold = bars,
                "vol_target" => k.vol_target = x,
                "atr_risk" => k.atr_risk = x,
                "atr_trail" => k.atr_trail = x,
                "dd_floor" => k.dd_budget = x,
                _ => return Err(format!("{}: no parameter '{key}'", self.id())),
            }
        }
        Ok(GenStrategy::new(*self, k))
    }
}

/// The numbers a rule runs with: the block constants by default, overridable through
/// [`GenSpec::build_with`].
#[derive(Debug, Clone, Copy, PartialEq)]
struct Knobs {
    /// Momentum lookback (TSMOM, dual and sector momentum).
    lookback: usize,
    fast: usize,
    slow: usize,
    /// Breakout window and the exit low's window (Donchian, 52-week).
    entry_win: usize,
    exit_win: usize,
    /// The dips' uptrend SMA.
    uptrend: usize,
    /// The trend or credit filter's SMA.
    filter_sma: usize,
    vol_target: f64,
    atr_risk: f64,
    atr_trail: f64,
    /// Time-stop length.
    hold: usize,
    dd_budget: f64,
}

impl Knobs {
    /// The defaults of `s`'s blocks.
    fn of(s: &GenSpec) -> Knobs {
        let (fast, slow) = match s.entry {
            Entry::Sma50x200 => (50, 200),
            Entry::DualSpeed => (21, 126),
            Entry::Macd => (12, 26),
            Entry::Ichimoku => (ICHI_TENKAN, ICHI_KIJUN),
            Entry::Osc310 => (3, 10),
            _ => (20, 100),
        };
        let (entry_win, exit_win) = match s.entry {
            Entry::High252 => (252, 63),
            Entry::Keltner => (KELTNER_N, KELTNER_N),
            Entry::Squeeze => (20, 10),
            Entry::Bollinger => (BB_N, BB_N),
            Entry::Adx => (ADX_N, ADX_N),
            Entry::Aroon => (AROON_N, AROON_N),
            Entry::HeikinAshi => (HA_IN, HA_OUT),
            Entry::Supertrend => (ST_N, ST_N),
            Entry::Vortex => (VORTEX_N, VORTEX_N),
            Entry::Nr7 => (NR_N, NR_EXIT),
            Entry::NearHigh => (PEAK_WINDOW, PEAK_WINDOW),
            Entry::BbSqueeze => (BB_N, BB_N),
            Entry::Double7 => (D7_N, D7_N),
            _ => (55, 20),
        };
        let lookback = match s.entry {
            Entry::Tsmom63 | Entry::RocAccel => 63,
            Entry::Tsmom126 => 126,
            Entry::Tsmom252 => 252,
            Entry::Kama => KAMA_N,
            Entry::BbSqueeze => SQZ_LOOK,
            e => e.lookback(),
        };
        Knobs {
            lookback,
            fast,
            slow,
            entry_win,
            exit_win,
            uptrend: 200,
            filter_sma: match s.filter {
                Filter::Credit => CREDIT_SMA,
                Filter::VolRegime | Filter::DdRegime => PEAK_WINDOW,
                _ => 200,
            },
            vol_target: if s.sizing == Sizing::Vol10 {
                0.10
            } else {
                0.20
            },
            atr_risk: ATR_RISK,
            atr_trail: ATR_TRAIL,
            hold: if s.entry.kind() == EntryKind::Event {
                EVENT_HOLD
            } else {
                STATE_HOLD
            },
            dd_budget: DD_BUDGET,
        }
    }
}

/// The first generator's blocks (rounds 12 to 14): the 1,064 rules `gen_0001`..`gen_1064` are
/// built from these alone, so blocks appended later never move an old id.
const V1_ENTRIES: usize = 13;
const V1_FILTERS: usize = 4;
const V1_EXITS: usize = 4;
/// The 1,064 rules of the first generator.
pub(crate) const V1_RULES: usize = 1_064;
/// The rules of the first two generators (rounds 12 to 16, `gen_0001`..`gen_2682`): all
/// check daily, and round 17 appends after them.
pub(crate) const V2_RULES: usize = 2_682;
/// The rules of rounds 12 to 17 (`gen_0001`..`gen_4170`); round 18 appends after them.
pub(crate) const V3_RULES: usize = 4_170;
/// Entries before round 18 (round 18 appends its entries after them).
const V3_ENTRIES: usize = 21;
/// Round 18: a cell's `j`-th triple also gets a daily rule when `(j + cell) % 4 == 0`.
const DAILY_CYCLE: usize = 4;
/// The low-turnover cadences of round 17, in the order a cell rotates through them.
const SLOW: [Cadence; 3] = [Cadence::Weekly, Cadence::Biweekly, Cadence::HeldWeekly];
/// A cell's `j`-th earlier rule gets the twin `SLOW[(j + cell) % 5]` when that is below 3.
const SLOW_CYCLE: usize = 5;
/// The rules of rounds 12 to 18 (`gen_0001`..`gen_5243`); round 20 appends after them.
pub(crate) const V4_RULES: usize = 5_243;
/// The rules of rounds 12 to 20 (`gen_0001`..`gen_6197`); round 22 appends after them.
pub(crate) const V5_RULES: usize = 6_197;
/// Entries before round 22: the 28 single-index, dual and sector entries, then round 20's 53
/// rotations (round 22 appends its entries after them).
const V5_ENTRIES: usize = 81;
/// Entries, sizings and exits before round 20 (round 20 appends its own after them).
const V4_ENTRIES: usize = 28;
const V3_SIZINGS: usize = 4;
const V3_EXITS: usize = 6;
/// Round 20's blocks: the universes, the safe assets, the weightings and the cadences, each in
/// the order a cell rotates through them.
const UNIVERSES: [Vehicle; 3] = [Vehicle::Rot4, Vehicle::Rot6, Vehicle::Rot8];
const SAFE: [Exit; 3] = [Exit::SafeCash, Exit::SafeIef, Exit::SafeTlt];
const ROT_SIZINGS: [Sizing; 2] = [Sizing::Equal, Sizing::InvVol];
const ROT_CADENCES: [Cadence; 3] = [Cadence::Weekly, Cadence::Biweekly, Cadence::Monthly];

/// Single-index vehicles of the first generator, and the call-only vehicles of round 15.
const SINGLE: [Vehicle; 6] = [
    Vehicle::Spy,
    Vehicle::Qqq,
    Vehicle::Sso,
    Vehicle::Qld,
    Vehicle::Upro,
    Vehicle::Tqqq,
];
const V1_OPTION: [Vehicle; 2] = [Vehicle::SpyCc, Vehicle::QqqItm];
const NEW_VEHICLES: [Vehicle; 4] = [
    Vehicle::QqqCc,
    Vehicle::QldCc,
    Vehicle::SpyItm,
    Vehicle::QqqSpread,
];

/// The vehicles of an entry in the first generator.
fn v1_vehicles(e: Entry) -> Vec<Vehicle> {
    match e.kind() {
        EntryKind::State => SINGLE.iter().chain(&V1_OPTION).copied().collect(),
        EntryKind::Event | EntryKind::Dual => SINGLE.to_vec(),
        EntryKind::Basket => vec![Vehicle::Sectors],
        EntryKind::Rotation => UNIVERSES.to_vec(),
    }
}

/// The (entry, vehicle) cells of the first generator, in id order.
fn cells() -> Vec<(Entry, Vehicle)> {
    let mut v = Vec::new();
    for &e in &Entry::ALL[..V1_ENTRIES] {
        v.extend(v1_vehicles(e).into_iter().map(|x| (e, x)));
    }
    v
}

/// The cells of round 15, in id order (`gen_1065` onward), and whether a cell takes only the
/// triples with a round-15 filter or exit:
/// 1. every new entry on every vehicle (the trend states on the twelve single-index vehicles,
///    12-1 sector momentum on the sector ETFs), all triples;
/// 2. the first generator's trend states on the four new vehicles, all triples;
/// 3. the first generator's cells again, only triples with a new filter or a new exit (the
///    rest are the first 1,064 rules).
fn cells_v2() -> Vec<(Entry, Vehicle, bool)> {
    let mut v = Vec::new();
    for &e in &Entry::ALL[V1_ENTRIES..V3_ENTRIES] {
        let vehicles: Vec<Vehicle> = match e.kind() {
            EntryKind::Basket => vec![Vehicle::Sectors],
            _ => v1_vehicles(e).into_iter().chain(NEW_VEHICLES).collect(),
        };
        v.extend(vehicles.into_iter().map(|x| (e, x, false)));
    }
    for &e in &Entry::ALL[..V1_ENTRIES] {
        if e.kind() == EntryKind::State {
            v.extend(NEW_VEHICLES.iter().map(|x| (e, *x, false)));
        }
    }
    v.extend(cells().into_iter().map(|(e, x)| (e, x, true)));
    v
}

/// The cells of round 18, in id order (`gen_4171` onward): every round-18 entry (all trend
/// states) on the twelve single-index vehicles, in the vehicle order of round 15, each with
/// its cell number for the rotations: the position plus the entry's index in round 18. Twelve
/// vehicles is a multiple of every rotation's period (2, 3, 4, 6), so without the extra shift a
/// vehicle would get the same triples and cadences under every entry; with it, a vehicle's
/// cells move by one from entry to entry.
fn cells_v3() -> Vec<(usize, Entry, Vehicle)> {
    let mut v = Vec::new();
    for (ei, &e) in Entry::ALL[V3_ENTRIES..V4_ENTRIES].iter().enumerate() {
        let vehicles = v1_vehicles(e).into_iter().chain(NEW_VEHICLES);
        v.extend(vehicles.map(|x| (e, x)).map(|(e, x)| (ei, e, x)));
    }
    v.into_iter()
        .enumerate()
        .map(|(k, (ei, e, x))| (k + ei, e, x))
        .collect()
}

/// The cells of round 20, in id order (`gen_5244` onward): every rotation entry on the three
/// universes, each with its cell number for the rotation of the cadences: the position plus
/// the entry's index in round 20. Three universes are a multiple of the cadences' period (3),
/// so without the shift a universe would get the same (safe asset, sizing, cadence) triples
/// under every entry; with it, they move by one from entry to entry.
fn cells_v4() -> Vec<(usize, Entry, Vehicle)> {
    let mut v = Vec::new();
    for (ei, &e) in Entry::ALL[V4_ENTRIES..V5_ENTRIES].iter().enumerate() {
        v.extend(UNIVERSES.iter().map(|x| (ei, e, *x)));
    }
    v.into_iter()
        .enumerate()
        .map(|(k, (ei, e, x))| (k + ei, e, x))
        .collect()
}

/// The cells of round 22, in id order (`gen_6198` onward): every round-22 entry on the vehicles
/// its kind takes in round 15 (the trend states and breakouts on the twelve single-index
/// vehicles, the two calendar and dip entries on the six share and leveraged funds), each with
/// its cell number shifted by the entry's index in round 22, as in [`cells_v3`].
fn cells_v5() -> Vec<(usize, Entry, Vehicle)> {
    let mut v = Vec::new();
    for (ei, &e) in Entry::ALL[V5_ENTRIES..].iter().enumerate() {
        let vehicles: Vec<Vehicle> = match e.kind() {
            EntryKind::State => v1_vehicles(e).into_iter().chain(NEW_VEHICLES).collect(),
            _ => v1_vehicles(e),
        };
        v.extend(vehicles.into_iter().map(|x| (ei, e, x)));
    }
    v.into_iter()
        .enumerate()
        .map(|(k, (ei, e, x))| (k + ei, e, x))
        .collect()
}

/// Push `s` (canonical) when the vehicle allows it and no equivalent rule came before.
fn push(out: &mut Vec<GenSpec>, seen: &mut BTreeSet<Blocks>, s: GenSpec) {
    let s = s.canonical();
    if s.allowed() && seen.insert(s.blocks()) {
        out.push(GenSpec {
            index: out.len(),
            ..s
        });
    }
}

/// Every generated rule, ids `gen_0001`... in this order. Deterministic.
///
/// The first 1,064 (`V1_RULES`): per (entry, vehicle) cell of the first generator, the 16
/// (filter, sizing, exit) triples of its four filters, four sizings and four exits with
/// filter + sizing + exit = cell number (mod 4): a Latin square, so within a cell each pair of
/// those blocks appears once, and four neighbouring cells cover all 64 triples.
///
/// Round 15 appends [`cells_v2`] with all six filters, four sizings and six exits in a half
/// Latin rectangle: per cell the 12 (filter, sizing) pairs with filter + sizing + cell even,
/// exit = filter + 3 x (sizing / 2) + cell (mod 6). Within a cell every exit appears twice,
/// every filter with two exits three apart, every sizing with three distinct exits; two
/// neighbouring cells cover all 24 (filter, sizing) pairs.
///
/// Triples a vehicle does not allow are dropped and equivalent rules folded (see
/// `canonical`), across both parts.
///
/// Round 17 appends low-turnover twins (`gen_2683` onward, after the `V2_RULES` daily rules):
/// the earlier rules are grouped by (entry, vehicle) cell, cells numbered in order of first
/// appearance; the `j`-th rule of cell `c` (in id order) gets a twin with cadence
/// `SLOW[(j + c) % 5]` when that index is below 3, and none otherwise. So three in five rules
/// of every cell get one, each cadence takes every fifth rule rotated across cells (five is
/// prime to the period-4 and period-6 orders of the Latin squares, so each cadence meets every
/// filter, sizing and exit), and every new rule has a daily twin with the same five blocks.
/// Dips are left out (their entries and exits are days apart). Twins are appended in the id
/// order of their daily rules.
///
/// Round 18 appends seven new trend and momentum entries (`gen_4171` onward, after the
/// `V3_RULES` earlier rules) on the twelve single-index vehicles ([`cells_v3`], which also
/// numbers the cells) in round 15's half Latin rectangle: per cell the 12 (filter, sizing)
/// pairs with filter + sizing + cell even, exit = filter + 3 x (sizing / 2) + cell (mod 6).
/// They come mostly on slow cadences: the `j`-th triple of cell `c` (counted before the vehicle
/// rules drop any) gets the cadence `SLOW[(j + c) % 3]`, and when `(j + c) % 4 == 0` also a
/// daily rule with the same blocks, pushed just before it. So four in five new rules check
/// weekly, every two weeks or weekly with a 21-bar hold, the three in near-equal shares, every
/// fourth triple keeps a daily baseline, and as the cell number moves each cadence meets every
/// entry, filter, sizing, exit and vehicle. No dips in this block.
///
/// Round 20 appends the rotation entries (`gen_5244` onward, after the `V4_RULES` earlier
/// rules) on the three universes ([`cells_v4`], which also numbers the cells), with no filter:
/// per cell each of the six (safe asset, sizing) pairs once, on the cadence
/// `ROT_CADENCES[(safe + sizing + cell) % 3]`. Within a cell each cadence takes two pairs, every
/// safe asset meets all three cadences and every sizing two; the three cells of an entry cover
/// all 18 triples. Holding one fund folds inverse vol into equal weight, and holding every fund
/// always folds the safe asset into cash.
///
/// Round 22 appends eight new entry types (`gen_6198` onward, after the `V5_RULES` earlier
/// rules) on the cells of [`cells_v5`], in round 18's half Latin rectangle with the same cell
/// numbering: the six states (twelve vehicles each) on the rotated slow cadence with every
/// fourth triple also daily, exactly as round 18; the two events (the turn of the month and
/// Double 7s, on the six share and leveraged funds) daily only, as round 15's dips. No new
/// filter, sizing, exit, vehicle or cadence.
pub fn generated_specs() -> Vec<GenSpec> {
    let mut seen: BTreeSet<Blocks> = BTreeSet::new();
    let mut out = Vec::new();
    for (ci, (entry, vehicle)) in cells().into_iter().enumerate() {
        for (fi, &filter) in Filter::ALL[..V1_FILTERS].iter().enumerate() {
            for (zi, &sizing) in Sizing::ALL[..V3_SIZINGS].iter().enumerate() {
                let xi = (ci + 8 - fi - zi) % 4;
                let s = GenSpec {
                    index: 0,
                    entry,
                    filter,
                    sizing,
                    exit: Exit::ALL[..V1_EXITS][xi],
                    vehicle,
                    cadence: Cadence::Daily,
                };
                push(&mut out, &mut seen, s);
            }
        }
    }
    let nx = V3_EXITS;
    for (ci, (entry, vehicle, only_new)) in cells_v2().into_iter().enumerate() {
        for (fi, &filter) in Filter::ALL.iter().enumerate() {
            for (zi, &sizing) in Sizing::ALL[..V3_SIZINGS].iter().enumerate() {
                if (fi + zi + ci) % 2 != 0 {
                    continue;
                }
                let xi = (fi + 3 * (zi / 2) + ci) % nx;
                if only_new && fi < V1_FILTERS && xi < V1_EXITS {
                    continue;
                }
                let s = GenSpec {
                    index: 0,
                    entry,
                    filter,
                    sizing,
                    exit: Exit::ALL[xi],
                    vehicle,
                    cadence: Cadence::Daily,
                };
                push(&mut out, &mut seen, s);
            }
        }
    }
    debug_assert_eq!(out.len(), V2_RULES, "the daily rules moved");
    let daily = out.clone();
    let mut cell_of: Vec<(Entry, Vehicle)> = Vec::new();
    let mut seen_in_cell: Vec<usize> = Vec::new();
    for s in daily {
        let key = (s.entry, s.vehicle);
        let c = cell_of.iter().position(|x| *x == key).unwrap_or_else(|| {
            cell_of.push(key);
            seen_in_cell.push(0);
            cell_of.len() - 1
        });
        let j = seen_in_cell[c];
        seen_in_cell[c] += 1;
        if s.entry.kind() == EntryKind::Event {
            continue;
        }
        if let Some(&cadence) = SLOW.get((j + c) % SLOW_CYCLE) {
            push(&mut out, &mut seen, GenSpec { cadence, ..s });
        }
    }
    debug_assert_eq!(out.len(), V3_RULES, "the rules of rounds 12 to 17 moved");
    for (ci, entry, vehicle) in cells_v3() {
        let mut j = 0;
        for (fi, &filter) in Filter::ALL.iter().enumerate() {
            for (zi, &sizing) in Sizing::ALL[..V3_SIZINGS].iter().enumerate() {
                if (fi + zi + ci) % 2 != 0 {
                    continue;
                }
                let s = GenSpec {
                    index: 0,
                    entry,
                    filter,
                    sizing,
                    exit: Exit::ALL[(fi + 3 * (zi / 2) + ci) % nx],
                    vehicle,
                    cadence: Cadence::Daily,
                };
                if (j + ci) % DAILY_CYCLE == 0 {
                    push(&mut out, &mut seen, s);
                }
                let cadence = SLOW[(j + ci) % SLOW.len()];
                push(&mut out, &mut seen, GenSpec { cadence, ..s });
                j += 1;
            }
        }
    }
    debug_assert_eq!(out.len(), V4_RULES, "the rules of rounds 12 to 18 moved");
    for (ci, entry, vehicle) in cells_v4() {
        for (si, &exit) in SAFE.iter().enumerate() {
            for (zi, &sizing) in ROT_SIZINGS.iter().enumerate() {
                let s = GenSpec {
                    index: 0,
                    entry,
                    filter: Filter::None,
                    sizing,
                    exit,
                    vehicle,
                    cadence: ROT_CADENCES[(si + zi + ci) % ROT_CADENCES.len()],
                };
                push(&mut out, &mut seen, s);
            }
        }
    }
    debug_assert_eq!(out.len(), V5_RULES, "the rules of rounds 12 to 20 moved");
    for (ci, entry, vehicle) in cells_v5() {
        let mut j = 0;
        for (fi, &filter) in Filter::ALL.iter().enumerate() {
            for (zi, &sizing) in Sizing::ALL[..V3_SIZINGS].iter().enumerate() {
                if (fi + zi + ci) % 2 != 0 {
                    continue;
                }
                let s = GenSpec {
                    index: 0,
                    entry,
                    filter,
                    sizing,
                    exit: Exit::ALL[(fi + 3 * (zi / 2) + ci) % nx],
                    vehicle,
                    cadence: Cadence::Daily,
                };
                // The calendar window and the dip last days: daily only, like round 15's dips.
                if entry.kind() == EntryKind::Event {
                    push(&mut out, &mut seen, s);
                    continue;
                }
                if (j + ci) % DAILY_CYCLE == 0 {
                    push(&mut out, &mut seen, s);
                }
                let cadence = SLOW[(j + ci) % SLOW.len()];
                push(&mut out, &mut seen, GenSpec { cadence, ..s });
                j += 1;
            }
        }
    }
    out
}

fn all_specs() -> &'static [GenSpec] {
    static SPECS: OnceLock<Vec<GenSpec>> = OnceLock::new();
    SPECS.get_or_init(generated_specs)
}

/// The generated rule with this id (`gen_0001`...) or label, if any.
pub fn spec_by_id(id: &str) -> Option<GenSpec> {
    if let Some(k) = GenSpec::index_of(id) {
        return all_specs().get(k).copied().filter(|s| s.id() == id);
    }
    let p = GenSpec::parse_label(id)?;
    all_specs()
        .iter()
        .find(|s| s.blocks() == p.blocks())
        .copied()
}

// ------------------------------------------------------------------ the strategy

/// Drawdown governor (a TIPP floor) on the rule's own close equity, as in the round-eleven
/// rules: exposure (1 - floor / equity) / budget, floor (1 - budget) x the past year's peak,
/// clamped to [0, 1] and rounded to a tenth.
#[derive(Default)]
struct Governor {
    eq: Vec<f64>,
}

impl Governor {
    fn step(&mut self, equity: f64, budget: f64) -> f64 {
        if budget <= 0.0 || !equity.is_finite() || equity <= 0.0 {
            return 1.0;
        }
        self.eq.push(equity);
        if self.eq.len() > 2 * PEAK_WINDOW {
            self.eq.drain(..PEAK_WINDOW);
        }
        let from = self.eq.len().saturating_sub(PEAK_WINDOW);
        let peak = self.eq[from..].iter().copied().fold(equity, f64::max);
        let floor = (1.0 - budget) * peak;
        let m = ((1.0 - floor / equity) / budget).clamp(0.0, 1.0);
        (m * 10.0).round() / 10.0
    }
}

/// One position's exit state.
#[derive(Debug, Clone, Copy)]
struct Leg {
    held: bool,
    entry_bar: usize,
    /// Highest close of the traded symbol since entry.
    peak: f64,
    /// No entry before this bar (after an ATR stop).
    cool_until: usize,
    /// False after a time stop until the signal has been off once.
    armed: bool,
    /// Underlying spot when the ITM call was bought (its roll test).
    ref_spot: f64,
    /// Close of the traded symbol at entry and whether the profit-take has run.
    entry_px: f64,
    trimmed: bool,
}

impl Default for Leg {
    fn default() -> Self {
        Leg {
            held: false,
            entry_bar: 0,
            peak: 0.0,
            cool_until: 0,
            armed: true,
            ref_spot: 0.0,
            entry_px: 0.0,
            trimmed: false,
        }
    }
}

/// A generated rule run by the engine like any catalog strategy.
pub struct GenStrategy {
    spec: GenSpec,
    k: Knobs,
    bar: usize,
    gov: Governor,
    legs: BTreeMap<String, Leg>,
    /// Hysteresis of the single-index signal (breakouts and dips) and the monthly choices.
    on: bool,
    bond_on: bool,
    picks: Vec<String>,
    /// Calendar week of the bar before (the check cadence).
    last_week: Option<i64>,
}

impl GenStrategy {
    fn new(spec: GenSpec, k: Knobs) -> Self {
        Self {
            spec,
            k,
            bar: 0,
            gov: Governor::default(),
            legs: BTreeMap::new(),
            on: false,
            bond_on: false,
            picks: Vec::new(),
            last_week: None,
        }
    }
}

/// Wilder ATR over the last `4 n` bars (bounded work per bar).
fn recent_atr(b: &Bars, n: usize) -> Option<f64> {
    let from = b.len().saturating_sub(4 * n + 1);
    atr(&b.high[from..], &b.low[from..], &b.close[from..], n)
}

/// The entry signal of a single-index rule after this close, given the state before it.
/// `None` without the history (read as off).
#[cfg(test)]
fn signal(e: Entry, b: &Bars, rate: f64, on: bool) -> Option<bool> {
    let s = GenSpec {
        index: 0,
        entry: e,
        filter: Filter::None,
        sizing: Sizing::Equal,
        exit: Exit::Flip,
        vehicle: Vehicle::Spy,
        cadence: Cadence::Daily,
    };
    signal_with(e, &Knobs::of(&s), b, rate, on)
}

/// [`signal`] with the rule's windows.
fn signal_with(e: Entry, k: &Knobs, b: &Bars, rate: f64, on: bool) -> Option<bool> {
    let c = b.close;
    let n = c.len();
    if n < 2 {
        return None;
    }
    let last = c[n - 1];
    let prev = &c[..n - 1];
    let tsmom = |l: usize| ret(c, l).map(|r| r > rate * l as f64 / 252.0);
    let cross = |f: usize, s: usize| Some(sma(c, f)? > sma(c, s)?);
    let uptrend = n > k.uptrend && above_sma(c, k.uptrend);
    Some(match e {
        Entry::Tsmom63 | Entry::Tsmom126 | Entry::Tsmom252 => tsmom(k.lookback)?,
        Entry::Sma20x100 | Entry::Sma50x200 => cross(k.fast, k.slow)?,
        Entry::Donch55 | Entry::High252 if on => last >= lowest(prev, k.exit_win)?,
        Entry::Donch55 | Entry::High252 => last > highest(prev, k.entry_win)?,
        Entry::Rsi2Dip => {
            let tail = &c[n.saturating_sub(30)..];
            if on {
                uptrend && last <= sma(c, 5)?
            } else {
                uptrend && rsi(tail, 2)? < 10.0
            }
        }
        Entry::IbsDip => {
            if on {
                uptrend && last <= b.high[n - 2]
            } else {
                let (h, l) = (b.high[n - 1], b.low[n - 1]);
                let ibs = if h > l { (last - l) / (h - l) } else { 0.5 };
                uptrend && ibs < 0.2
            }
        }
        Entry::DualSpeed => tsmom(k.fast)? && tsmom(k.slow)?,
        Entry::Mom12x1 => {
            if n <= k.lookback {
                return None;
            }
            let skip = SKIP_MONTH.min(k.lookback / 2);
            let r = ret(&c[..n - skip], k.lookback - skip)?;
            r > rate * (k.lookback - skip) as f64 / 252.0
        }
        Entry::RocAccel => {
            let now = ret(c, k.lookback)?;
            let before = ret(&c[..n.saturating_sub(ACCEL_GAP)], k.lookback)?;
            now > rate * k.lookback as f64 / 252.0 && now > before
        }
        Entry::Macd => {
            if n < k.slow + MACD_SIGNAL {
                return None;
            }
            // EMAs over a bounded tail (they forget their seed long before it ends).
            let tail = &c[n.saturating_sub(8 * k.slow.max(k.fast) + 4 * MACD_SIGNAL)..];
            let (f, s) = (ema_series(tail, k.fast), ema_series(tail, k.slow));
            let line: Vec<f64> = f.iter().zip(&s).map(|(a, b)| a - b).collect();
            let sig = ema_series(&line, MACD_SIGNAL);
            let (m, g) = (line[line.len() - 1], sig[sig.len() - 1]);
            m > 0.0 && m > g
        }
        Entry::Keltner => {
            let w = k.entry_win;
            if n <= w {
                return None;
            }
            let tail = &c[n.saturating_sub(8 * w)..];
            let mid = *ema_series(tail, w).last()?;
            if on {
                last > mid
            } else {
                last > mid + KELTNER_K * recent_atr(b, w)?
            }
        }
        Entry::Bollinger => {
            let (mid, upper) = bollinger(c, k.entry_win, BB_K)?;
            if on {
                last > mid
            } else {
                last > upper
            }
        }
        Entry::Adx => {
            let from = n.saturating_sub(ADX_TAIL * k.entry_win);
            let (a, p, m) = adx(&b.high[from..], &b.low[from..], &c[from..], k.entry_win)?;
            p > m && (on || a > ADX_ON)
        }
        Entry::Aroon => {
            let (up, down) = aroon(b.high, b.low, k.entry_win)?;
            up > down && (on || up >= AROON_ON)
        }
        Entry::Ichimoku => {
            let (conv, base, top) = ichimoku(b.high, b.low, k.fast, k.slow)?;
            last > top && (on || conv > base)
        }
        Entry::HeikinAshi => {
            let w = k.entry_win.max(k.exit_win);
            if n < HA_TAIL.max(w) {
                return None;
            }
            let from = n - HA_TAIL.max(w);
            let ha = heikin_ashi(&b.open[from..], &b.high[from..], &b.low[from..], &c[from..]);
            let run = |len: usize, up: bool| {
                ha[ha.len() - len..]
                    .iter()
                    .all(|(o, x)| if up { x > o } else { x < o })
            };
            if on {
                !run(k.exit_win, false)
            } else {
                run(k.entry_win, true)
            }
        }
        Entry::Osc310 => {
            let (line, sig) = oscillator(c, k.fast, k.slow, OSC_SIGNAL)?;
            line > 0.0 && line > sig
        }
        Entry::Kama => {
            let from = n.saturating_sub(KAMA_TAIL);
            let (before, now) = kama(&c[from..], k.lookback, KAMA_FAST, KAMA_SLOW)?;
            last > now && (on || now > before)
        }
        Entry::Supertrend => {
            let from = n.saturating_sub(TREND_TAIL.max(4 * k.entry_win));
            let (h, l) = (&b.high[from..], &b.low[from..]);
            supertrend(h, l, &c[from..], k.entry_win, ST_MULT)?.0
        }
        Entry::Psar => {
            let from = n.saturating_sub(TREND_TAIL);
            let (h, l) = (&b.high[from..], &b.low[from..]);
            psar(h, l, &c[from..], SAR_STEP, SAR_MAX)?.0
        }
        Entry::Vortex => {
            let (p, m) = vortex(b.high, b.low, c, k.entry_win)?;
            p > m && (on || p > VORTEX_ON)
        }
        Entry::Nr7 if on => last >= lowest(prev, k.exit_win)?,
        Entry::Nr7 => {
            let (h, l) = (&b.high[..n - 1], &b.low[..n - 1]);
            narrowest_range(h, l, k.entry_win)? && last > h[h.len() - 1]
        }
        Entry::NearHigh => {
            let hi = highest(c, k.entry_win)?;
            last >= (1.0 - if on { NEAR_OUT } else { NEAR_IN }) * hi
        }
        Entry::BbSqueeze => {
            let (mid, upper) = bollinger(c, k.entry_win, BB_K)?;
            if on {
                last > mid
            } else {
                let look = k.lookback.max(SQZ_RECENT);
                let from = n.saturating_sub(look + k.entry_win);
                let quiet = squeeze_low(
                    &prev[from.min(prev.len())..],
                    k.entry_win,
                    BB_K,
                    look,
                    SQZ_RECENT,
                )?;
                quiet && last > upper
            }
        }
        Entry::Double7 => {
            // A close at an n-bar closing low or high: against the n - 1 closes before it.
            let w = k.entry_win.saturating_sub(1).max(1);
            let (lo, hi) = (lowest(prev, w)?, highest(prev, w)?);
            uptrend && if on { last < hi } else { last <= lo }
        }
        Entry::Squeeze if on => last >= lowest(prev, k.exit_win)?,
        Entry::Squeeze => {
            let quiet = ann_vol(prev, k.entry_win)? < SQUEEZE_RATIO * ann_vol(prev, SQUEEZE_LONG)?;
            quiet && last > highest(prev, k.entry_win)?
        }
        _ => return None,
    })
}

/// The turn-of-the-month window after this close: on at the close of the month's last trading
/// day and of the first `TOM_DAYS - 1` trading days of the next, so the rule holds the first
/// `TOM_DAYS` trading days (filled at the next open), and only while the close is above its
/// `uptrend`-bar SMA. `month_end` and `day` are the engine's calendar flags, which the monthly
/// rules read too (`BarContext::is_month_end`, `BarContext::day_of_month`); the SMA reads bars
/// up to the close only.
fn turn_of_month(c: &[f64], uptrend: usize, month_end: bool, day: usize) -> bool {
    let up = c.len() > uptrend && above_sma(c, uptrend);
    up && (month_end || day < TOM_DAYS)
}

/// Sector breadth after this close: on at `BREADTH_ON` of the sectors above their `n`-bar SMA,
/// held down to `BREADTH_OFF`. Off without the history.
fn breadth(ctx: &BarContext, n: usize, on: bool) -> bool {
    let up = SECTORS
        .iter()
        .filter(|s| {
            let c = ctx.bars(s).close;
            c.len() > n && above_sma(c, n)
        })
        .count();
    up >= if on { BREADTH_OFF } else { BREADTH_ON }
}

/// SPY's `n`-bar vol below its median over the last `window` bars (each the vol of the `n`
/// returns up to that bar). `None` without the history.
fn vol_below_median(c: &[f64], n: usize, window: usize) -> Option<bool> {
    if n < 2 || window == 0 || c.len() < n + window + 1 {
        return None;
    }
    let r: Vec<f64> = c[c.len() - n - window..]
        .windows(2)
        .map(|w| (w[1] / w[0]).ln())
        .collect();
    // Rolling sums of the returns and their squares: vol (up to a constant) at each end bar.
    let (mut s1, mut s2) = (0.0, 0.0);
    let mut vols = Vec::with_capacity(window);
    for (i, x) in r.iter().enumerate() {
        s1 += x;
        s2 += x * x;
        if i >= n {
            let y = r[i - n];
            s1 -= y;
            s2 -= y * y;
        }
        if i + 1 >= n {
            let m = s1 / n as f64;
            vols.push((s2 / n as f64 - m * m).max(0.0));
        }
    }
    let now = *vols.last()?;
    vols.sort_by(f64::total_cmp);
    Some(now < vols[vols.len() / 2])
}

/// Filter `f` with window `len` after this close (bars up to the close only).
fn filter_on(f: Filter, len: usize, ctx: &BarContext) -> bool {
    match f {
        Filter::None => true,
        Filter::Trend200 => {
            let c = ctx.bars(MARKET).close;
            c.len() > len && above_sma(c, len)
        }
        Filter::VixTerm => match (ctx.aux("^VIX"), ctx.aux("^VIX3M")) {
            (Some(v), Some(v3)) => v < v3,
            _ => false,
        },
        Filter::Credit => {
            let (h, i) = (ctx.bars(CREDIT).close, ctx.bars(BOND).close);
            let n = h.len().min(i.len());
            if n < len {
                return false;
            }
            let ratio: Vec<f64> = (n - len..n).map(|k| h[k] / i[k]).collect();
            sma(&ratio, len).is_some_and(|m| ratio[len - 1] > m)
        }
        Filter::VolRegime => vol_below_median(ctx.bars(MARKET).close, VOL_N, len).unwrap_or(false),
        Filter::DdRegime => {
            let c = ctx.bars(MARKET).close;
            highest(c, len).is_some_and(|h| c[c.len() - 1] >= (1.0 - DD_REGIME) * h)
        }
    }
}

/// One block of a rule as a voter of a consensus panel (`consensus.rs`): an entry's signal or
/// a filter's gate, each with its default windows, read exactly as the rule reads it (bars up
/// to the close; the entry's own on/off state carried from bar to bar). Exits, sizing and the
/// vehicle play no part.
pub(crate) struct EntryVoter {
    entry: Entry,
    k: Knobs,
    on: bool,
}

impl EntryVoter {
    /// A voter for a single-index entry (a trend state, a dip or dual momentum); `None` for the
    /// sector baskets and the rotations, which hold other funds rather than the index.
    pub(crate) fn new(entry: Entry) -> Option<Self> {
        if matches!(entry.kind(), EntryKind::Basket | EntryKind::Rotation) {
            return None;
        }
        let s = GenSpec {
            index: 0,
            entry,
            filter: Filter::None,
            sizing: Sizing::Equal,
            exit: Exit::Flip,
            vehicle: Vehicle::Qqq,
            cadence: Cadence::Daily,
        };
        Some(Self {
            entry,
            k: Knobs::of(&s),
            on: false,
        })
    }
    /// The entry signal on `base` after this close, as `GenStrategy::on_bar` sets it: trend
    /// states and dips every bar, dual momentum on the first bar and at month ends.
    pub(crate) fn step(&mut self, ctx: &BarContext, base: &str) -> bool {
        let e = self.entry;
        self.on = match e.kind() {
            EntryKind::Dual => {
                if ctx.first || ctx.is_month_end() {
                    let l = self.k.lookback;
                    let hurdle = ctx.rate() * l as f64 / 252.0;
                    let ra = ret(ctx.bars(base).close, l);
                    let rb = ret(ctx.bars(BOND).close, l);
                    matches!((ra, rb), (Some(a), Some(b)) if a > b && a > hurdle)
                } else {
                    self.on
                }
            }
            _ if e == Entry::Breadth => breadth(ctx, self.k.uptrend, self.on),
            _ if e == Entry::TurnOfMonth => {
                let c = ctx.bars(base).close;
                turn_of_month(c, self.k.uptrend, ctx.is_month_end(), ctx.day_of_month())
            }
            _ => signal_with(e, &self.k, &ctx.bars(base), ctx.rate(), self.on).unwrap_or(false),
        };
        self.on
    }
}

/// A filter's gate with its default window (see [`EntryVoter`]).
pub(crate) fn filter_vote(f: Filter, ctx: &BarContext) -> bool {
    let s = GenSpec {
        index: 0,
        entry: Entry::Tsmom63,
        filter: f,
        sizing: Sizing::Equal,
        exit: Exit::Flip,
        vehicle: Vehicle::Qqq,
        cadence: Cadence::Daily,
    };
    filter_on(f, Knobs::of(&s).filter_sma, ctx)
}

impl GenStrategy {
    fn filter_ok(&self, ctx: &BarContext) -> bool {
        filter_on(self.spec.filter, self.k.filter_sma, ctx)
    }

    /// Weight of a position in `sym` before the governor and the basket split (0 without
    /// the history it needs). For the ITM call it is the multiple of the base notional.
    fn size(&self, ctx: &BarContext, sym: &str) -> f64 {
        let b = ctx.bars(sym);
        let vol = |t: f64| ann_vol(b.close, VOL_N).map_or(0.0, |v| (t / v.max(1e-9)).min(1.0));
        match self.spec.sizing {
            // Inverse vol is a rotation's weighting across funds (`rotation_weights`).
            Sizing::Equal | Sizing::InvVol => 1.0,
            Sizing::Vol10 | Sizing::Vol20 => vol(self.k.vol_target),
            Sizing::AtrRisk if self.spec.vehicle.tier() == Tier::ItmCall => 1.0,
            Sizing::AtrRisk => recent_atr(&b, ATR_N).map_or(0.0, |a| {
                let dist = ATR_RISK_STOP * a / b.last();
                if dist > 1e-9 {
                    (self.k.atr_risk / dist).min(1.0)
                } else {
                    1.0
                }
            }),
        }
    }

    fn hold_bars(&self) -> usize {
        self.k.hold
    }

    /// The rebalance band of a vehicle's `band`: as is when the rule checks daily, at least
    /// `HOLD_BAND` otherwise.
    fn band(&self, band: f64) -> f64 {
        if self.spec.cadence == Cadence::Daily {
            band
        } else {
            band.max(HOLD_BAND)
        }
    }

    /// One position: exits first (signal, filter, governor at 0, stop, time), then entry or
    /// a resize. `k` splits the weight over a basket's holdings. Off a check bar (`check`
    /// false, never for a daily rule) only the stops, the time stop and the governor at zero
    /// act; inside the held-weekly cadence's minimum hold the signal and filter exits wait.
    #[allow(clippy::too_many_arguments)]
    fn step_leg(
        &mut self,
        ctx: &mut BarContext,
        sym: &str,
        on: bool,
        gate: bool,
        m: f64,
        k: usize,
        bar: usize,
        check: bool,
    ) {
        let mut leg = self.legs.get(sym).copied().unwrap_or_default();
        if !on {
            leg.armed = true;
        }
        let b = ctx.bars(sym);
        let close = b.last();
        if leg.held {
            leg.peak = leg.peak.max(close);
            let mut just_trimmed = false;
            if self.spec.exit == Exit::ProfitTrail
                && !leg.trimmed
                && close >= leg.entry_px * (1.0 + PROFIT_TAKE)
            {
                leg.trimmed = true;
                leg.peak = close;
                just_trimmed = true;
            }
            let stop = match self.spec.exit {
                Exit::AtrTrail => {
                    recent_atr(&b, ATR_N).is_some_and(|a| close < leg.peak - self.k.atr_trail * a)
                }
                Exit::ProfitTrail if leg.trimmed => {
                    recent_atr(&b, ATR_N).is_some_and(|a| close < leg.peak - self.k.atr_trail * a)
                }
                Exit::Chandelier => {
                    // Highest high since entry (at most 22 bars back) less 3 ATR(22).
                    let w = (bar - leg.entry_bar + 1).min(CHANDELIER_N);
                    let hi = highest(b.high, w).unwrap_or(close);
                    recent_atr(&b, CHANDELIER_N).is_some_and(|a| close < hi - self.k.atr_trail * a)
                }
                _ => false,
            };
            let timed = self.spec.exit == Exit::TimeStop && bar - leg.entry_bar >= self.hold_bars();
            let min_hold =
                self.spec.cadence == Cadence::HeldWeekly && bar - leg.entry_bar < MIN_HOLD;
            // Daily: `check` is always true and `min_hold` false, so this is
            // `!on || !gate || stop || timed` (the governor at zero closes the gate).
            let signal_exit = check && !min_hold && (!on || !gate);
            if signal_exit || m <= 0.0 || stop || timed {
                self.close(ctx, sym);
                leg.held = false;
                if stop {
                    leg.cool_until = bar + COOLDOWN;
                }
                if timed && on {
                    leg.armed = false;
                }
            } else if check || just_trimmed {
                let mut w = self.size(ctx, sym) * m / k as f64;
                if leg.trimmed {
                    w *= PROFIT_KEEP;
                }
                self.hold(ctx, sym, w, close, &mut leg);
            }
        } else if check && on && gate && leg.armed && bar >= leg.cool_until {
            let w = self.size(ctx, sym) * m / k as f64;
            if w > 0.01 && self.open(ctx, sym, w, close, &mut leg) {
                leg.held = true;
                leg.entry_bar = bar;
                leg.peak = close;
                leg.entry_px = close;
                leg.trimmed = false;
            }
        }
        self.legs.insert(sym.to_string(), leg);
    }

    /// Enter `sym` at weight `w`; false when nothing could be queued.
    fn open(&self, ctx: &mut BarContext, sym: &str, w: f64, spot: f64, leg: &mut Leg) -> bool {
        match self.spec.vehicle.tier() {
            Tier::ItmCall => self.buy_call(ctx, sym, w, spot, leg),
            Tier::CallSpread => {
                ctx.set_weight(sym, CS_STOCK * w);
                self.buy_spread(ctx, sym, w, spot);
                true
            }
            _ => {
                ctx.set_weight(sym, w);
                true
            }
        }
    }

    /// Buy one bull call debit spread on `sym` (none below the minimum spot).
    fn buy_spread(&self, ctx: &mut BarContext, sym: &str, w: f64, spot: f64) {
        if spot < MIN_CALL_SPOT || w <= 0.0 {
            return;
        }
        let lo = ctx.strike_for_delta(sym, Call, CS_LONG_DELTA, CS_DTE);
        let hi = ctx.strike_for_delta(sym, Call, CS_SHORT_DELTA, CS_DTE);
        if lo < hi {
            ctx.open_combo(OpenCombo {
                tag: CS_TAG.into(),
                underlying: sym.into(),
                legs: vec![call(lo, 1.0), call(hi, -1.0)],
                dte: CS_DTE,
                sizing: ComboSizing::MaxLossPct((CS_RISK * w).clamp(0.001, CS_RISK)),
            });
        }
    }

    /// Keep `sym` near weight `w` while held (and the option overlay in shape).
    fn hold(&self, ctx: &mut BarContext, sym: &str, w: f64, spot: f64, leg: &mut Leg) {
        match self.spec.vehicle.tier() {
            Tier::ItmCall => {
                let mut open = false;
                for cb in ctx.combos().into_iter().filter(|c| c.tag == ITM_TAG) {
                    let moved =
                        leg.ref_spot > 0.0 && (spot / leg.ref_spot - 1.0).abs() > ITM_ROLL_MOVE;
                    if moved || cb.days_to_expiry <= ITM_ROLL_DTE {
                        ctx.close_combo(cb.id);
                    } else {
                        open = true;
                    }
                }
                if !open {
                    self.buy_call(ctx, sym, w, spot, leg);
                }
            }
            Tier::CoveredCall => {
                retarget(ctx, sym, w, self.band(OPTION_BAND));
                // Stay covered: close calls the shares no longer cover, write one per 100.
                let held = ctx.shares(sym);
                let mut open = false;
                for cb in ctx.combos().into_iter().filter(|c| c.tag == CC_TAG) {
                    if cb.units * 100.0 > held + 1e-6 {
                        ctx.close_combo(cb.id);
                    } else {
                        open = true;
                    }
                }
                if !open && held >= 100.0 && spot >= MIN_CALL_SPOT {
                    let k = ctx.strike_for_delta(sym, Call, CC_DELTA, CC_DTE);
                    ctx.open_combo(OpenCombo {
                        tag: CC_TAG.into(),
                        underlying: sym.into(),
                        legs: vec![call(k, -1.0)],
                        dte: CC_DTE,
                        sizing: ComboSizing::CoveredShares,
                    });
                }
            }
            Tier::CallSpread => {
                retarget(ctx, sym, CS_STOCK * w, self.band(BAND));
                let mut open = false;
                for cb in ctx.combos().into_iter().filter(|c| c.tag == CS_TAG) {
                    if cb.days_to_expiry <= CS_ROLL_DTE {
                        ctx.close_combo(cb.id);
                    } else {
                        open = true;
                    }
                }
                if !open {
                    self.buy_spread(ctx, sym, w, spot);
                }
            }
            _ => retarget(ctx, sym, w, self.band(BAND)),
        }
    }

    /// Buy one deep ITM call sized for a notional of `ITM_NOTIONAL` x `w` x equity.
    fn buy_call(&self, ctx: &mut BarContext, sym: &str, w: f64, spot: f64, leg: &mut Leg) -> bool {
        if spot < MIN_CALL_SPOT || w <= 0.0 {
            return false;
        }
        let k = ctx.strike_for_delta(sym, Call, ITM_DELTA, ITM_DTE);
        let mid = ctx.option_mid(sym, Call, k, ITM_DTE);
        if !(mid.is_finite() && mid > 0.0) {
            return false;
        }
        let frac = (ITM_NOTIONAL * w * mid * 1.03 / spot).clamp(0.001, ITM_MAX_PREMIUM);
        leg.ref_spot = spot;
        ctx.open_combo(OpenCombo {
            tag: ITM_TAG.into(),
            underlying: sym.into(),
            legs: vec![call(k, 1.0)],
            dte: ITM_DTE,
            sizing: ComboSizing::MaxLossPct(frac),
        });
        true
    }

    /// Leave `sym`: close its option combos, sell its shares.
    fn close(&self, ctx: &mut BarContext, sym: &str) {
        for cb in ctx.combos().into_iter().filter(|c| c.underlying == sym) {
            ctx.close_combo(cb.id);
        }
        if ctx.shares(sym) > 0.0 || self.spec.vehicle.tier() != Tier::ItmCall {
            ctx.set_weight(sym, 0.0);
        }
    }
}

/// Excess momentum of a close series after its last bar: the return over `look` (with the
/// window `lookback`) less the cash yield over it, or the mean of that over the blend's four
/// windows. `None` without the history.
fn excess_mom(c: &[f64], look: Look, lookback: usize, rate: f64) -> Option<f64> {
    let ex = |l: usize| ret(c, l).map(|r| r - rate * l as f64 / 252.0);
    match look {
        Look::Bars(_) => ex(lookback),
        Look::Blend => {
            let mut sum = 0.0;
            for l in BLEND {
                sum += ex(l)?;
            }
            Some(sum / BLEND.len() as f64)
        }
    }
}

/// Target weights of a rotation rule after this close: one entry for each of the universe's
/// funds and the safe asset (when not cash; its weight adds to its own pick when it is one),
/// in that order, each in [0, 1] and summing to at most 1 (the rest is cash). `close` gives a
/// symbol's closes up to this bar only.
///
/// The candidates are the `k` best funds by excess momentum (ties by symbol; a fund without
/// the history is not ranked; global equities momentum ranks only the [`EQUITIES`]) or, with
/// `k` = `None`, every fund. Each candidate has a base
/// weight: 1 / slots with equal sizing (slots = `k`, or the universe's size), or with inverse
/// vol `(count / slots) x (1 / vol) / sum(1 / vol)` over the candidates with a 63-bar vol. A
/// candidate keeps its base weight times the risky share while its own filter holds, and the
/// rest goes to the safe asset:
///
/// * global equities momentum: risky share 1 while SPY's excess momentum is positive, else 0
///   (the safe asset then takes everything, even with another equity fund rising);
/// * relative strength and asset-class trend: a candidate held while its excess momentum is
///   positive;
/// * GTAA: a candidate held while it closes above its 210-bar SMA;
/// * canary: risky share 1, 1/2 or 0 as two, one or none of VWO and AGG have positive excess
///   momentum (a canary without the history counts as failing);
/// * every asset held: no filter, risky share 1.
#[allow(clippy::too_many_arguments)]
fn rotation_weights<'a>(
    rot: Rot,
    lookback: usize,
    universe: &[&'static str],
    safe: &'static str,
    inv_vol: bool,
    rate: f64,
    close: &dyn Fn(&str) -> &'a [f64],
) -> Vec<(&'static str, f64)> {
    let mom = |s: &str| {
        rot.look
            .and_then(|look| excess_mom(close(s), look, lookback, rate))
    };
    let (cands, slots): (Vec<&'static str>, usize) = match rot.k {
        Some(k) => {
            let mut scored: Vec<(&'static str, f64)> = universe
                .iter()
                .filter(|s| rot.method != Method::Gem || EQUITIES.contains(s))
                .filter_map(|s| mom(s).map(|m| (*s, m)))
                .collect();
            scored.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
            (scored.iter().take(k).map(|x| x.0).collect(), k)
        }
        None => (universe.to_vec(), universe.len()),
    };
    let base: Vec<f64> = if inv_vol {
        let inv: Vec<f64> = cands
            .iter()
            .map(|s| ann_vol(close(s), ROT_VOL_N).map_or(0.0, |v| 1.0 / v.max(1e-9)))
            .collect();
        let with = inv.iter().filter(|x| **x > 0.0).count();
        let total: f64 = inv.iter().sum();
        if total > 0.0 {
            let budget = with as f64 / slots as f64;
            inv.iter().map(|x| budget * x / total).collect()
        } else {
            vec![0.0; cands.len()]
        }
    } else {
        vec![1.0 / slots as f64; cands.len()]
    };
    let positive = |s: &str| mom(s).is_some_and(|m| m > 0.0);
    let risky = match rot.method {
        Method::Gem => f64::from(u8::from(positive(GEM_GATE))),
        Method::Canary => CANARY.iter().filter(|s| positive(s)).count() as f64 / 2.0,
        _ => 1.0,
    };
    let held = |s: &str| match rot.method {
        Method::RelStrength | Method::AssetTrend => positive(s),
        Method::Gtaa => {
            let c = close(s);
            c.len() > GTAA_SMA && above_sma(c, GTAA_SMA)
        }
        Method::Gem | Method::Canary | Method::HoldAll => true,
    };
    let mut out: Vec<(&'static str, f64)> = universe.iter().map(|s| (*s, 0.0)).collect();
    for (s, b) in cands.iter().zip(&base) {
        if held(s) {
            let w = b * risky;
            if let Some(x) = out.iter_mut().find(|x| x.0 == *s) {
                x.1 += w;
            }
        }
    }
    let risk: f64 = out.iter().map(|x| x.1).sum();
    if !safe.is_empty() {
        let rest = (1.0 - risk).max(0.0);
        match out.iter_mut().find(|x| x.0 == safe) {
            Some(x) => x.1 += rest,
            None => out.push((safe, rest)),
        }
    }
    // Never more than full weight (floating error aside), and no dust positions.
    let total: f64 = out.iter().map(|x| x.1).sum();
    let scale = if total > 1.0 { 1.0 / total } else { 1.0 };
    for x in &mut out {
        x.1 = (x.1 * scale).clamp(0.0, 1.0);
        if x.1 < ROT_MIN_W {
            x.1 = 0.0;
        }
    }
    out
}

impl GenStrategy {
    /// A rotation rule's check bar: every fund of the universe and the safe asset to its
    /// target weight ([`rotation_weights`]), each inside the slow cadences' 10% band (a move to
    /// or from zero always trades). Sells fill before buys and buys are cut to the cash, so the
    /// book never holds more than 100% gross.
    fn rotate(&mut self, ctx: &mut BarContext) {
        let Some(rot) = self.spec.entry.rotation() else {
            return;
        };
        let safe = self.spec.exit.safe_symbol().unwrap_or("");
        let inv_vol = self.spec.sizing == Sizing::InvVol;
        let rate = ctx.rate();
        let view: &BarContext = ctx;
        let close = |s: &str| view.bars(s).close;
        let targets = rotation_weights(
            rot,
            self.k.lookback,
            self.spec.vehicle.universe(),
            safe,
            inv_vol,
            rate,
            &close,
        );
        let band = self.band(BAND);
        for (s, w) in targets {
            retarget(ctx, s, w, band);
        }
    }
}

/// Move `sym` to `w` when it is far enough from the current weight (always on a move to or
/// from zero).
fn retarget(ctx: &mut BarContext, sym: &str, w: f64, band: f64) {
    let held = ctx.shares(sym) > 0.0;
    if (w <= 0.0 && held) || (w > 0.0 && (!held || (w - ctx.weight(sym)).abs() > band)) {
        ctx.set_weight(sym, w);
    }
}

impl Strategy for GenStrategy {
    fn info(&self) -> StrategyInfo {
        self.spec.info()
    }

    fn on_bar(&mut self, ctx: &mut BarContext) {
        let bar = self.bar;
        self.bar += 1;
        let m = if self.spec.exit == Exit::DdFloor {
            self.gov.step(ctx.equity(), self.k.dd_budget)
        } else {
            1.0
        };
        let gate = m > 0.0 && self.filter_ok(ctx);
        let rate = ctx.rate();
        let monthly = ctx.first || ctx.is_month_end();
        let week = week_of(ctx.t);
        let check = self
            .spec
            .cadence
            .due(ctx.first, ctx.is_month_end(), week, self.last_week);
        self.last_week = Some(week);
        let e = self.spec.entry;
        match e.kind() {
            EntryKind::Rotation => {
                if check {
                    self.rotate(ctx);
                }
            }
            EntryKind::State | EntryKind::Event => {
                self.on = if e == Entry::Breadth {
                    breadth(ctx, self.k.uptrend, self.on)
                } else if e == Entry::TurnOfMonth {
                    let c = ctx.bars(self.spec.vehicle.base()).close;
                    turn_of_month(c, self.k.uptrend, ctx.is_month_end(), ctx.day_of_month())
                } else {
                    let b = ctx.bars(self.spec.vehicle.base());
                    signal_with(e, &self.k, &b, rate, self.on).unwrap_or(false)
                };
                let traded = self.spec.vehicle.traded();
                self.step_leg(ctx, traded, self.on, gate, m, 1, bar, check);
            }
            EntryKind::Dual => {
                let l = self.k.lookback;
                if monthly {
                    let hurdle = rate * l as f64 / 252.0;
                    let ra = ret(ctx.bars(self.spec.vehicle.base()).close, l);
                    let rb = ret(ctx.bars(BOND).close, l);
                    self.on = matches!((ra, rb), (Some(a), Some(b)) if a > b && a > hurdle);
                    self.bond_on = rb.is_some_and(|b| b > hurdle);
                }
                let traded = self.spec.vehicle.traded();
                self.step_leg(ctx, traded, self.on, gate, m, 1, bar, check);
                let risk_held = self.legs.get(traded).is_some_and(|l| l.held);
                let w = if self.bond_on && !risk_held && m > 0.0 {
                    self.size(ctx, BOND) * m
                } else {
                    0.0
                };
                // Off a check bar the bonds only leave on the governor at zero.
                if check || m <= 0.0 {
                    retarget(ctx, BOND, w, self.band(BAND));
                }
            }
            EntryKind::Basket => {
                let (l, k) = (self.k.lookback, e.top_k());
                if monthly {
                    // 12-1 momentum skips the last month.
                    let skip = if e == Entry::XsMom12x1 {
                        SKIP_MONTH.min(l / 2)
                    } else {
                        0
                    };
                    let hurdle = rate * (l - skip) as f64 / 252.0;
                    let mut scored: Vec<(&str, f64)> = SECTORS
                        .iter()
                        .filter_map(|s| {
                            let c = ctx.bars(s).close;
                            let r = if skip == 0 {
                                ret(c, l)?
                            } else {
                                ret(&c[..c.len().checked_sub(skip)?], l - skip)?
                            };
                            (r > hurdle).then_some((*s, r))
                        })
                        .collect();
                    scored.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
                    self.picks = scored.iter().take(k).map(|x| x.0.to_string()).collect();
                }
                for s in SECTORS {
                    let on = self.picks.iter().any(|p| p == s);
                    self.step_leg(ctx, s, on, gate, m, k, bar, check);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Order;
    use crate::types::BacktestRequest;
    use bm_core::{Bar, OptionRight};
    use std::collections::{HashMap, HashSet};

    /// Bars for every symbol any spec reads: a random walk per symbol (deterministic), with
    /// a 30% crash in the middle, plus ^VIX, ^VIX3M and ^IRX. The symbols of the rules before
    /// round 20 come first, sorted, so their walks (and the pinned equity curves) stay as they
    /// were; round 20's new funds follow, sorted.
    fn data(n: usize) -> HashMap<String, Vec<Bar>> {
        let specs = generated_specs();
        let old: BTreeSet<String> = specs[..V4_RULES].iter().flat_map(|s| s.symbols()).collect();
        let new: BTreeSet<String> = specs[V4_RULES..]
            .iter()
            .flat_map(|s| s.symbols())
            .filter(|s| !old.contains(s))
            .collect();
        let syms: Vec<String> = old.into_iter().chain(new).collect();
        let mut out = HashMap::new();
        for (k, s) in syms.iter().enumerate() {
            let mut x = 0x9E37_79B9_7F4A_7C15u64.wrapping_mul(k as u64 + 1);
            let mut px = 100.0;
            // The 3x funds (TLT, new in round 20, is not one).
            let lev = if matches!(s.as_str(), "TQQQ" | "UPRO") {
                3.0
            } else {
                1.0
            };
            let bars = (0..n)
                .map(|i| {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    let u = (x >> 11) as f64 / (1u64 << 53) as f64 - 0.5;
                    let drift = if (n / 2..n / 2 + 40).contains(&i) {
                        -0.009
                    } else {
                        0.0006
                    };
                    let r = lev * (drift + 0.02 * u);
                    let open = px;
                    px *= 1.0 + r;
                    Bar {
                        t: 1_600_000_000 + i as i64 * 86_400,
                        open,
                        high: open.max(px) * 1.004,
                        low: open.min(px) * 0.996,
                        close: px,
                        adj_close: px,
                        volume: 1e6,
                    }
                })
                .collect();
            out.insert(s.clone(), bars);
        }
        for (name, f) in [("^VIX", 18.0), ("^VIX3M", 19.0), ("^IRX", 2.0)] {
            let b: Vec<Bar> = (0..n)
                .map(|i| {
                    let v = if name == "^VIX" && (n / 2..n / 2 + 40).contains(&i) {
                        35.0
                    } else {
                        f
                    };
                    Bar {
                        t: 1_600_000_000 + i as i64 * 86_400,
                        open: v,
                        high: v,
                        low: v,
                        close: v,
                        adj_close: v,
                        volume: 0.0,
                    }
                })
                .collect();
            out.insert(name.into(), b);
        }
        out
    }

    fn fnv(h: &mut u64, bytes: &[u8]) {
        for b in bytes {
            *h ^= u64::from(*b);
            *h = h.wrapping_mul(0x100_0000_01b3);
        }
    }

    /// The first 1,064 rules are the app's, the blends' and the 60/40 template's: appending
    /// blocks must not move one id or change one label. FNV-1a of "id label\n" per rule.
    #[test]
    fn the_first_1064_rules_keep_their_ids_and_labels() {
        let v = generated_specs();
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for s in &v[..V1_RULES] {
            fnv(&mut h, s.id().as_bytes());
            fnv(&mut h, b" ");
            fnv(&mut h, s.label().as_bytes());
            fnv(&mut h, b"\n");
        }
        assert_eq!(h, 0xd423_b394_39ba_1f38, "the first 1,064 labels changed");
        assert_eq!(v[V1_RULES - 1].id(), "gen_1064");
        // The first part uses only the first generator's blocks, the rest at least one new one.
        let new_block = |s: &GenSpec| {
            Entry::ALL[V1_ENTRIES..].contains(&s.entry)
                || Filter::ALL[V1_FILTERS..].contains(&s.filter)
                || Exit::ALL[V1_EXITS..].contains(&s.exit)
                || NEW_VEHICLES.contains(&s.vehicle)
                || s.cadence != Cadence::Daily
        };
        assert!(v[..V1_RULES].iter().all(|s| !new_block(s)));
        assert!(v[V1_RULES..].iter().all(new_block));
        // A few pinned old rules (the template's satellite and the robustness examples).
        for (id, label) in [
            (
                "gen_0029",
                "TSMOM 63d | HYG/IEF above 50d SMA | equal weight | time stop | QQQ shares",
            ),
            (
                "gen_0346",
                "SMA 20/100 cross | VIX below VIX3M | ATR risk 2% | signal flip | QQQ shares",
            ),
        ] {
            assert_eq!(spec_by_id(id).unwrap().label(), label, "{id}");
        }
    }

    /// Round 17 appends: the first 2,682 rules (rounds 12 to 16) keep their ids, labels and
    /// behaviour. FNV-1a of "id label\n" per rule, and of the equity curves of every 23rd of
    /// them on the test series (pinned before the cadence block existed).
    #[test]
    fn the_first_2682_rules_keep_their_ids_labels_and_behaviour() {
        let v = generated_specs();
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for s in &v[..V2_RULES] {
            fnv(&mut h, s.id().as_bytes());
            fnv(&mut h, b" ");
            fnv(&mut h, s.label().as_bytes());
            fnv(&mut h, b"\n");
        }
        assert_eq!(h, 0x821a_cb52_b8bb_c7ea, "the first 2,682 labels changed");
        assert_eq!(v[V2_RULES - 1].id(), "gen_2682");
        assert!(v[..V2_RULES].iter().all(|s| s.cadence == Cadence::Daily));
        assert!(v[V2_RULES..V3_RULES]
            .iter()
            .all(|s| s.cadence != Cadence::Daily));
        let d = data(420);
        let req = BacktestRequest {
            start: Some(d["SPY"][260].t),
            ..BacktestRequest::default()
        };
        let mut e = 0xcbf2_9ce4_8422_2325u64;
        for s in v[..V2_RULES].iter().step_by(23) {
            let r = crate::run(
                &BacktestRequest {
                    strategy: s.id(),
                    ..req.clone()
                },
                &d,
            )
            .unwrap();
            for x in &r.equity {
                fnv(&mut e, &x.to_bits().to_le_bytes());
            }
        }
        assert_eq!(e, 0xcbe8_001f_9f24_7fe6, "an old rule trades differently");
    }

    /// Round 18 appends: the first 4,170 rules (rounds 12 to 17) keep their ids, labels and
    /// behaviour. FNV-1a of "id label\n" per rule, and of the equity curves of every 23rd of
    /// them on the test series (pinned before the round-18 entries existed).
    #[test]
    fn the_first_4170_rules_keep_their_ids_labels_and_behaviour() {
        let v = generated_specs();
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for s in &v[..V3_RULES] {
            fnv(&mut h, s.id().as_bytes());
            fnv(&mut h, b" ");
            fnv(&mut h, s.label().as_bytes());
            fnv(&mut h, b"\n");
        }
        assert_eq!(v[V3_RULES - 1].id(), "gen_4170");
        let d = data(420);
        let req = BacktestRequest {
            start: Some(d["SPY"][260].t),
            ..BacktestRequest::default()
        };
        let mut e = 0xcbf2_9ce4_8422_2325u64;
        for s in v[..V3_RULES].iter().step_by(23) {
            let r = crate::run(
                &BacktestRequest {
                    strategy: s.id(),
                    ..req.clone()
                },
                &d,
            )
            .unwrap();
            for x in &r.equity {
                fnv(&mut e, &x.to_bits().to_le_bytes());
            }
        }
        assert_eq!(h, 0x2509_38a2_cde4_b651, "the first 4,170 labels changed");
        assert_eq!(e, 0x6a19_50cb_8aba_aac7, "an old rule trades differently");
    }

    /// Round 20 appends: the first 5,243 rules (rounds 12 to 18) keep their ids, labels,
    /// descriptions, parameters and behaviour. FNV-1a of "id label\n" per rule, of the equity
    /// curves of every 23rd of them on the test series, and of each rule's `info()` and
    /// `param_specs()` (all three pinned before the rotation block existed).
    #[test]
    fn the_first_5243_rules_keep_their_ids_labels_and_behaviour() {
        let v = generated_specs();
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for s in &v[..V4_RULES] {
            fnv(&mut h, s.id().as_bytes());
            fnv(&mut h, b" ");
            fnv(&mut h, s.label().as_bytes());
            fnv(&mut h, b"\n");
        }
        assert_eq!(v[V4_RULES - 1].id(), "gen_5243");
        assert!(v[..V4_RULES].iter().all(|s| !s.entry.is_rotation()));
        let mut f = 0xcbf2_9ce4_8422_2325u64;
        for s in &v[..V4_RULES] {
            fnv(
                &mut f,
                format!("{:?} {:?}", s.info(), s.param_specs()).as_bytes(),
            );
        }
        let d = data(420);
        let req = BacktestRequest {
            start: Some(d["SPY"][260].t),
            ..BacktestRequest::default()
        };
        let mut e = 0xcbf2_9ce4_8422_2325u64;
        for s in v[..V4_RULES].iter().step_by(23) {
            let r = crate::run(
                &BacktestRequest {
                    strategy: s.id(),
                    ..req.clone()
                },
                &d,
            )
            .unwrap();
            for x in &r.equity {
                fnv(&mut e, &x.to_bits().to_le_bytes());
            }
        }
        assert_eq!(h, 0x63e0_69b5_a31f_1b36, "the first 5,243 labels changed");
        assert_eq!(
            f, 0x5c0f_9220_dbdd_96a1,
            "an old rule's info or parameters changed"
        );
        assert_eq!(e, 0x9781_26ef_6710_ca1a, "an old rule trades differently");
    }

    /// Round 22 appends: the first 6,197 rules (rounds 12 to 20) keep their ids, labels,
    /// descriptions, parameters and behaviour. FNV-1a of "id label\n" per rule, of each rule's
    /// `info()` and `param_specs()`, and of the equity curves of every 23rd of them on the test
    /// series (all three pinned before the round-22 entries existed).
    #[test]
    fn the_first_6197_rules_keep_their_ids_labels_and_behaviour() {
        let v = generated_specs();
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut f = 0xcbf2_9ce4_8422_2325u64;
        for s in &v[..V5_RULES] {
            fnv(&mut h, s.id().as_bytes());
            fnv(&mut h, b" ");
            fnv(&mut h, s.label().as_bytes());
            fnv(&mut h, b"\n");
            fnv(
                &mut f,
                format!("{:?} {:?}", s.info(), s.param_specs()).as_bytes(),
            );
        }
        assert_eq!(v[V5_RULES - 1].id(), "gen_6197");
        let d = data(420);
        let req = BacktestRequest {
            start: Some(d["SPY"][260].t),
            ..BacktestRequest::default()
        };
        let mut e = 0xcbf2_9ce4_8422_2325u64;
        for s in v[..V5_RULES].iter().step_by(23) {
            let r = crate::run(
                &BacktestRequest {
                    strategy: s.id(),
                    ..req.clone()
                },
                &d,
            )
            .unwrap();
            for x in &r.equity {
                fnv(&mut e, &x.to_bits().to_le_bytes());
            }
        }
        assert_eq!(h, 0x7b90_7805_53e3_f52d, "the first 6,197 labels changed");
        assert_eq!(
            f, 0x30b0_42b6_3ffe_9dd6,
            "an old rule's info or parameters changed"
        );
        assert_eq!(e, 0x2f8e_d2b8_04aa_5477, "an old rule trades differently");
    }

    /// The round-22 block (`gen_6198` onward) as first generated: ids, labels, descriptions,
    /// parameters and behaviour, so a later round that appends must leave it as it is. FNV-1a as
    /// above, the equity curves of every 23rd new rule.
    #[test]
    fn the_round_22_rules_keep_their_ids_labels_and_behaviour() {
        let v = generated_specs();
        let new = &v[V5_RULES..V5_RULES + 1_031];
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut f = 0xcbf2_9ce4_8422_2325u64;
        for s in new {
            fnv(&mut h, s.id().as_bytes());
            fnv(&mut h, b" ");
            fnv(&mut h, s.label().as_bytes());
            fnv(&mut h, b"\n");
            fnv(
                &mut f,
                format!("{:?} {:?}", s.info(), s.param_specs()).as_bytes(),
            );
        }
        assert_eq!(new[new.len() - 1].id(), "gen_7228");
        let d = data(420);
        let req = BacktestRequest {
            start: Some(d["SPY"][260].t),
            ..BacktestRequest::default()
        };
        let mut e = 0xcbf2_9ce4_8422_2325u64;
        for s in new.iter().step_by(23) {
            let r = crate::run(
                &BacktestRequest {
                    strategy: s.id(),
                    ..req.clone()
                },
                &d,
            )
            .unwrap();
            for x in &r.equity {
                fnv(&mut e, &x.to_bits().to_le_bytes());
            }
        }
        assert_eq!(h, 0xde73_ec2a_5478_5960, "a round-22 label changed");
        assert_eq!(
            f, 0x789f_45a6_062a_92b2,
            "a round-22 rule's info or parameters changed"
        );
        assert_eq!(
            e, 0x3792_9bef_724e_6bb9,
            "a round-22 rule trades differently"
        );
    }

    /// The round-18 entries in test order.
    fn round18() -> &'static [Entry] {
        &Entry::ALL[V3_ENTRIES..V4_ENTRIES]
    }

    #[test]
    fn round_18_adds_seven_entries_mostly_on_slow_cadences() {
        let v = generated_specs();
        let new = &v[V3_RULES..V4_RULES];
        assert!(
            (1000..=1500).contains(&new.len()),
            "{} new rules",
            new.len()
        );
        assert_eq!(v[V3_RULES].id(), "gen_4171");
        assert_eq!(round18().len(), 7);
        assert!(new.iter().all(|s| round18().contains(&s.entry)));
        assert!(v[..V3_RULES].iter().all(|s| !round18().contains(&s.entry)));
        // Trend and momentum states only: no dips, no baskets.
        assert!(round18().iter().all(|e| e.kind() == EntryKind::State));
        assert!(round18().iter().all(|e| e.citation().is_some()));
        assert!(Entry::ALL[..V3_ENTRIES]
            .iter()
            .all(|e| e.citation().is_none()));
        assert!(v[V4_RULES..].iter().all(|s| !round18().contains(&s.entry)));
        // Each entry gets about the same number of rules (the vehicle rules drop a few more
        // or fewer as the cells shift), on all twelve single-index vehicles.
        let per_entry: Vec<usize> = round18()
            .iter()
            .map(|e| new.iter().filter(|s| s.entry == *e).count())
            .collect();
        let (lo, hi) = (per_entry.iter().min(), per_entry.iter().max());
        assert!(hi.unwrap() - lo.unwrap() <= 10, "{per_entry:?}");
        for e in round18() {
            let vs: BTreeSet<Vehicle> = new
                .iter()
                .filter(|s| s.entry == *e)
                .map(|s| s.vehicle)
                .collect();
            assert_eq!(vs.len(), 12, "{e:?}");
            assert!(!vs.contains(&Vehicle::Sectors));
        }
        // About four in five check slowly, the three slow cadences in near-equal shares.
        let mut per: BTreeMap<Cadence, usize> = BTreeMap::new();
        for s in new {
            *per.entry(s.cadence).or_default() += 1;
        }
        let share = |c: Cadence| per[&c] as f64 / new.len() as f64;
        assert!(
            (0.75..0.85).contains(&(1.0 - share(Cadence::Daily))),
            "{per:?}"
        );
        for c in SLOW {
            assert!((0.24..0.29).contains(&share(c)), "{c:?} {per:?}");
        }
        // Every cadence (the daily baseline too) meets every value of every other block (of
        // the blocks before round 20).
        for c in [Cadence::Daily].iter().chain(&SLOW) {
            let of = |f: &dyn Fn(&GenSpec) -> bool| new.iter().any(|s| s.cadence == *c && f(s));
            assert!(round18().iter().all(|b| of(&|s| s.entry == *b)), "{c:?}");
            assert!(Filter::ALL.iter().all(|b| of(&|s| s.filter == *b)), "{c:?}");
            let sizings = &Sizing::ALL[..V3_SIZINGS];
            assert!(sizings.iter().all(|b| of(&|s| s.sizing == *b)), "{c:?}");
            let exits = &Exit::ALL[..V3_EXITS];
            assert!(exits.iter().all(|b| of(&|s| s.exit == *b)), "{c:?}");
            let vehicles = Vehicle::ALL
                .iter()
                .filter(|x| !matches!(x.tier(), Tier::Basket | Tier::Rotation));
            assert!(vehicles.clone().all(|b| of(&|s| s.vehicle == *b)), "{c:?}");
        }
        // A daily rule always comes just before its slow twin with the same five blocks.
        for (k, s) in new.iter().enumerate() {
            if s.cadence == Cadence::Daily {
                let t = new[k + 1];
                assert_ne!(t.cadence, Cadence::Daily);
                assert_eq!(
                    GenSpec {
                        cadence: s.cadence,
                        ..t
                    }
                    .blocks(),
                    s.blocks()
                );
            }
        }
        // Leveraged funds carry vol or ATR sizing, 3x funds a filter too (also checked for
        // every rule in `deterministic_and_leverage_conventions_hold`).
        for s in new.iter().filter(|s| s.vehicle.leverage() > 1) {
            assert_ne!(s.sizing, Sizing::Equal, "{}", s.label());
            if s.vehicle.leverage() == 3 {
                assert_ne!(s.filter, Filter::None, "{}", s.label());
            }
        }
        // Labels keep the six-segment style and parse back.
        let l = new
            .iter()
            .find(|s| s.cadence == Cadence::Weekly)
            .unwrap()
            .label();
        assert_eq!(l.split(SEP).count(), 6, "{l}");
        assert_eq!(
            GenSpec::parse_label(&l).map(|p| p.entry),
            Some(new[0].entry)
        );
    }

    #[test]
    fn round_18_signals_on_simple_series() {
        let t: Vec<i64> = (0..300).collect();
        let mk = |c: &[f64]| -> (Vec<f64>, Vec<f64>) {
            (
                c.iter().map(|x| x + 1.0).collect(),
                c.iter().map(|x| x - 1.0).collect(),
            )
        };
        // A steady climb (open = close, so the Heikin-Ashi open lags the close).
        let up: Vec<f64> = (0..300).map(|k| 100.0 + k as f64).collect();
        let (uh, ul) = mk(&up);
        let climb = Bars {
            t: &t,
            open: &up,
            high: &uh,
            low: &ul,
            close: &up,
        };
        for e in [
            Entry::Adx,
            Entry::Aroon,
            Entry::Ichimoku,
            Entry::HeikinAshi,
            Entry::Kama,
        ] {
            assert_eq!(signal(e, &climb, 0.0, false), Some(true), "{e:?}");
            assert_eq!(signal(e, &climb, 0.0, true), Some(true), "{e:?}");
        }
        // A straight line never closes above its upper Bollinger band (the band is 2 steps
        // over the last close), but stays above the middle band once in. Its 3/10 line is
        // constant, so never above its own signal line.
        assert_eq!(signal(Entry::Bollinger, &climb, 0.0, false), Some(false));
        assert_eq!(signal(Entry::Bollinger, &climb, 0.0, true), Some(true));
        assert_eq!(signal(Entry::Osc310, &climb, 0.0, false), Some(false));
        // Accelerating: a jump through the band, the oscillator rising over its signal.
        let acc: Vec<f64> = (0..300).map(|k| 100.0 + (k * k) as f64 / 100.0).collect();
        let (ah, al) = mk(&acc);
        let rising = Bars {
            t: &t,
            open: &acc,
            high: &ah,
            low: &al,
            close: &acc,
        };
        assert_eq!(signal(Entry::Osc310, &rising, 0.0, false), Some(true));
        let mut jump = up.clone();
        jump[299] += 30.0;
        let (jh, jl) = mk(&jump);
        let breakout = Bars {
            t: &t,
            open: &jump,
            high: &jh,
            low: &jl,
            close: &jump,
        };
        assert_eq!(signal(Entry::Bollinger, &breakout, 0.0, false), Some(true));
        // A steady fall is off for every one, held or not.
        let down: Vec<f64> = (0..300).map(|k| 400.0 - k as f64).collect();
        let (dh, dl) = mk(&down);
        let fall = Bars {
            t: &t,
            open: &down,
            high: &dh,
            low: &dl,
            close: &down,
        };
        for e in round18() {
            assert_eq!(signal(*e, &fall, 0.0, false), Some(false), "{e:?}");
            assert_eq!(signal(*e, &fall, 0.0, true), Some(false), "{e:?}");
        }
        // Too little history reads as no signal.
        let short = Bars {
            t: &t[..9],
            open: &up[..9],
            high: &uh[..9],
            low: &ul[..9],
            close: &up[..9],
        };
        for e in round18() {
            assert_eq!(signal(*e, &short, 0.0, false), None, "{e:?}");
        }
        // Defaults and their parameters.
        let s = GenSpec {
            index: 0,
            entry: Entry::Ichimoku,
            filter: Filter::None,
            sizing: Sizing::Equal,
            exit: Exit::Flip,
            vehicle: Vehicle::Qqq,
            cadence: Cadence::Weekly,
        };
        let keys = |e: Entry| -> Vec<(String, f64)> {
            GenSpec { entry: e, ..s }
                .param_specs()
                .into_iter()
                .map(|p| (p.key, p.default))
                .collect()
        };
        assert_eq!(
            keys(Entry::Ichimoku),
            [("sma_fast".into(), 9.0), ("sma_slow".into(), 26.0)]
        );
        assert_eq!(
            keys(Entry::Osc310),
            [("sma_fast".into(), 3.0), ("sma_slow".into(), 10.0)]
        );
        assert_eq!(keys(Entry::Bollinger), [("entry_window".into(), 20.0)]);
        assert_eq!(keys(Entry::Adx), [("entry_window".into(), 14.0)]);
        assert_eq!(keys(Entry::Aroon), [("entry_window".into(), 25.0)]);
        assert_eq!(
            keys(Entry::HeikinAshi),
            [("entry_window".into(), 3.0), ("exit_window".into(), 2.0)]
        );
        assert_eq!(keys(Entry::Kama), [("lookback".into(), 10.0)]);
    }

    #[test]
    fn round_18_entries_do_not_look_ahead() {
        let d = data(520);
        let cut = 450;
        let mut poisoned = d.clone();
        for bars in poisoned.values_mut() {
            for (k, b) in bars[cut..].iter_mut().enumerate() {
                let f = if k % 3 == 0 { 0.5 } else { 1.8 };
                b.open *= f;
                b.high *= f * 1.1;
                b.low *= f * 0.9;
                b.close *= f;
                b.adj_close *= f;
            }
        }
        // The signal itself, bar by bar with its on/off state: the same up to the cut.
        let cols = |bars: &[Bar]| -> [Vec<f64>; 4] {
            [
                bars.iter().map(|b| b.open).collect(),
                bars.iter().map(|b| b.high).collect(),
                bars.iter().map(|b| b.low).collect(),
                bars.iter().map(|b| b.close).collect(),
            ]
        };
        let t: Vec<i64> = d["QQQ"].iter().map(|b| b.t).collect();
        let path = |e: Entry, bars: &[Bar]| -> Vec<bool> {
            let [o, h, l, c] = cols(bars);
            let mut on = false;
            (1..=bars.len())
                .map(|n| {
                    let b = Bars {
                        t: &t[..n],
                        open: &o[..n],
                        high: &h[..n],
                        low: &l[..n],
                        close: &c[..n],
                    };
                    on = signal(e, &b, 0.02, on).unwrap_or(false);
                    on
                })
                .collect()
        };
        for e in round18() {
            let a = path(*e, &d["QQQ"]);
            let b = path(*e, &poisoned["QQQ"]);
            assert_eq!(a[..cut], b[..cut], "{e:?}");
            let flips = a.windows(2).filter(|w| w[0] != w[1]).count();
            assert!(a.iter().any(|x| *x) && flips >= 2, "{e:?} never trades");
        }
        // Whole rules: equity up to the cut is the same, and every entry is in the market.
        let req = BacktestRequest {
            start: Some(d["SPY"][300].t),
            ..BacktestRequest::default()
        };
        let run = |id: &str, d: &HashMap<String, Vec<Bar>>| {
            crate::run(
                &BacktestRequest {
                    strategy: id.into(),
                    ..req.clone()
                },
                d,
            )
            .unwrap()
        };
        for e in round18() {
            let mut active = 0;
            for s in generated_specs()[V3_RULES..V4_RULES]
                .iter()
                .filter(|s| s.entry == *e)
                .step_by(7)
            {
                let a = run(&s.id(), &d);
                let b = run(&s.id(), &poisoned);
                let n = cut - 300;
                assert_eq!(a.equity[..n], b.equity[..n], "{}", s.label());
                active += usize::from(a.metrics.exposure > 0.0);
            }
            assert!(active >= 10, "{e:?}: {active} rules held a position");
        }
    }

    /// The round-22 entries in test order.
    fn round22() -> &'static [Entry] {
        &Entry::ALL[V5_ENTRIES..]
    }

    #[test]
    fn round_22_adds_eight_entry_types_on_the_old_blocks() {
        let v = generated_specs();
        let new = &v[V5_RULES..];
        assert_eq!(new.len(), 1_031, "the round-22 block's size moved");
        assert_eq!(new[0].id(), "gen_6198");
        assert_eq!(round22().len(), 8);
        assert!(new.iter().all(|s| round22().contains(&s.entry)));
        assert!(v[..V5_RULES].iter().all(|s| !round22().contains(&s.entry)));
        assert!(round22()
            .iter()
            .all(|e| e.citation().is_some() && !e.is_rotation() && e.rotation().is_none()));
        // Six states on the twelve single-index vehicles, two daily events on the six funds.
        let events = [Entry::TurnOfMonth, Entry::Double7];
        for e in round22() {
            let of: Vec<&GenSpec> = new.iter().filter(|s| s.entry == *e).collect();
            let vs: BTreeSet<Vehicle> = of.iter().map(|s| s.vehicle).collect();
            if events.contains(e) {
                assert_eq!(e.kind(), EntryKind::Event, "{e:?}");
                assert_eq!(vs.len(), 6, "{e:?}");
                assert!(vs.iter().all(|x| SINGLE.contains(x)), "{e:?}");
                assert!(of.iter().all(|s| s.cadence == Cadence::Daily), "{e:?}");
                assert!((40..=90).contains(&of.len()), "{e:?} {}", of.len());
            } else {
                assert_eq!(e.kind(), EntryKind::State, "{e:?}");
                assert_eq!(vs.len(), 12, "{e:?}");
                assert!((130..=180).contains(&of.len()), "{e:?} {}", of.len());
            }
            assert!(vs
                .iter()
                .all(|x| !matches!(x.tier(), Tier::Basket | Tier::Rotation)));
        }
        // Only the blocks of rounds 15 to 18: no rotation filter, sizing, exit or cadence.
        for s in new {
            assert!(s.exit.safe_symbol().is_none() && s.sizing != Sizing::InvVol);
            assert!(s.cadence != Cadence::Monthly, "{}", s.label());
            if s.vehicle.leverage() > 1 {
                assert_ne!(s.sizing, Sizing::Equal, "{}", s.label());
            }
            if s.vehicle.leverage() == 3 {
                assert_ne!(s.filter, Filter::None, "{}", s.label());
            }
            let info = s.info();
            assert!(info.citation.contains(s.entry.citation().unwrap()));
            assert!(!s.label().contains(','), "{}", s.label());
        }
        // The states come mostly on the slow cadences, each daily rule just before its twin.
        let states: Vec<&GenSpec> = new
            .iter()
            .filter(|s| s.entry.kind() == EntryKind::State)
            .collect();
        let daily = states
            .iter()
            .filter(|s| s.cadence == Cadence::Daily)
            .count();
        let share = daily as f64 / states.len() as f64;
        assert!((0.15..0.25).contains(&share), "{share}");
        for c in [Cadence::Daily].iter().chain(&SLOW) {
            let of = |f: &dyn Fn(&GenSpec) -> bool| states.iter().any(|s| s.cadence == *c && f(s));
            assert!(Filter::ALL.iter().all(|b| of(&|s| s.filter == *b)), "{c:?}");
            let sizings = &Sizing::ALL[..V3_SIZINGS];
            assert!(sizings.iter().all(|b| of(&|s| s.sizing == *b)), "{c:?}");
            let exits = &Exit::ALL[..V3_EXITS];
            assert!(exits.iter().all(|b| of(&|s| s.exit == *b)), "{c:?}");
        }
        for (k, s) in new.iter().enumerate() {
            if s.cadence == Cadence::Daily && s.entry.kind() == EntryKind::State {
                let t = new[k + 1];
                assert_ne!(t.cadence, Cadence::Daily);
                assert_eq!(
                    GenSpec {
                        cadence: s.cadence,
                        ..t
                    }
                    .blocks(),
                    s.blocks()
                );
            }
        }
        // Single-index voters (the consensus panels still read only rules up to gen_4170).
        assert!(round22().iter().all(|e| EntryVoter::new(*e).is_some()));
        // Defaults and their parameters.
        let keys = |e: Entry| -> Vec<(String, f64)> {
            GenSpec {
                index: 0,
                entry: e,
                filter: Filter::None,
                sizing: Sizing::Equal,
                exit: Exit::Flip,
                vehicle: Vehicle::Qqq,
                cadence: Cadence::Daily,
            }
            .param_specs()
            .into_iter()
            .map(|p| (p.key, p.default))
            .collect()
        };
        let p = |x: &[(&str, f64)]| -> Vec<(String, f64)> {
            x.iter().map(|(k, d)| (k.to_string(), *d)).collect()
        };
        assert_eq!(keys(Entry::Supertrend), p(&[("entry_window", 10.0)]));
        assert!(keys(Entry::Psar).is_empty());
        assert_eq!(keys(Entry::Vortex), p(&[("entry_window", 14.0)]));
        assert_eq!(
            keys(Entry::Nr7),
            p(&[("entry_window", 7.0), ("exit_window", 20.0)])
        );
        assert_eq!(keys(Entry::NearHigh), p(&[("entry_window", 252.0)]));
        assert_eq!(
            keys(Entry::BbSqueeze),
            p(&[("entry_window", 20.0), ("lookback", 126.0)])
        );
        assert_eq!(keys(Entry::TurnOfMonth), p(&[("uptrend_sma", 200.0)]));
        assert_eq!(
            keys(Entry::Double7),
            p(&[("entry_window", 7.0), ("uptrend_sma", 200.0)])
        );
    }

    #[test]
    fn round_22_signals_on_simple_series() {
        let t: Vec<i64> = (0..300).collect();
        let mk = |c: &[f64]| -> (Vec<f64>, Vec<f64>) {
            (
                c.iter().map(|x| x + 1.0).collect(),
                c.iter().map(|x| x - 1.0).collect(),
            )
        };
        // A steady climb: the trend followers and the 52-week high are on, held or not.
        let up: Vec<f64> = (0..300).map(|k| 100.0 + k as f64).collect();
        let (uh, ul) = mk(&up);
        let climb = Bars {
            t: &t,
            open: &up,
            high: &uh,
            low: &ul,
            close: &up,
        };
        for e in [
            Entry::Supertrend,
            Entry::Psar,
            Entry::Vortex,
            Entry::NearHigh,
        ] {
            assert_eq!(signal(e, &climb, 0.0, false), Some(true), "{e:?}");
            assert_eq!(signal(e, &climb, 0.0, true), Some(true), "{e:?}");
        }
        // Every bar has the same range, so each is an NR7 (a tie counts), but each close only
        // equals the high before it: no breakout until a jump. Held, the close stays above its
        // 20-bar low.
        assert_eq!(signal(Entry::Nr7, &climb, 0.0, false), Some(false));
        assert_eq!(signal(Entry::Nr7, &climb, 0.0, true), Some(true));
        let mut jump = up.clone();
        jump[299] += 5.0;
        let (mut jh, mut jl) = mk(&jump);
        // The bar before is the narrowest of its 7.
        jh[298] -= 0.5;
        jl[298] += 0.5;
        let breakout = Bars {
            t: &t,
            open: &jump,
            high: &jh,
            low: &jl,
            close: &jump,
        };
        assert_eq!(signal(Entry::Nr7, &breakout, 0.0, false), Some(true));
        // A straight line never closes above its upper band; a quiet stretch and a jump does.
        assert_eq!(signal(Entry::BbSqueeze, &climb, 0.0, false), Some(false));
        let mut sq: Vec<f64> = (0..300)
            .map(|k| 100.0 + if k % 2 == 0 { 3.0 } else { -3.0 })
            .collect();
        for x in &mut sq[290..299] {
            *x = 100.0;
        }
        sq[299] = 108.0;
        let (sh, sl) = mk(&sq);
        let squeeze = Bars {
            t: &t,
            open: &sq,
            high: &sh,
            low: &sl,
            close: &sq,
        };
        assert_eq!(signal(Entry::BbSqueeze, &squeeze, 0.0, false), Some(true));
        // The same jump after a wide stretch is a Bollinger breakout but no squeeze.
        let mut wide = sq.clone();
        for (k, x) in wide[290..299].iter_mut().enumerate() {
            *x = if k % 2 == 0 { 92.0 } else { 108.0 };
        }
        wide[299] = 115.0;
        let (wh, wl) = mk(&wide);
        let loud = Bars {
            t: &t,
            open: &wide,
            high: &wh,
            low: &wl,
            close: &wide,
        };
        assert_eq!(signal(Entry::Bollinger, &loud, 0.0, false), Some(true));
        assert_eq!(signal(Entry::BbSqueeze, &loud, 0.0, false), Some(false));
        // Double 7s: in an uptrend, a close at a 7-bar low buys; a 7-bar high sells.
        let mut dip = up.clone();
        dip[299] = dip[292] - 0.5;
        let (dh, dl) = mk(&dip);
        let d7 = Bars {
            t: &t,
            open: &dip,
            high: &dh,
            low: &dl,
            close: &dip,
        };
        assert_eq!(signal(Entry::Double7, &d7, 0.0, false), Some(true));
        assert_eq!(signal(Entry::Double7, &d7, 0.0, true), Some(true));
        assert_eq!(signal(Entry::Double7, &climb, 0.0, false), Some(false));
        assert_eq!(signal(Entry::Double7, &climb, 0.0, true), Some(false));
        // A steady fall is off for every one, held or not (the turn of the month is read from
        // the calendar, below).
        let down: Vec<f64> = (0..300).map(|k| 400.0 - k as f64).collect();
        let (dh, dl) = mk(&down);
        let fall = Bars {
            t: &t,
            open: &down,
            high: &dh,
            low: &dl,
            close: &down,
        };
        for e in round22().iter().filter(|e| **e != Entry::TurnOfMonth) {
            assert_eq!(signal(*e, &fall, 0.0, false), Some(false), "{e:?}");
            assert_eq!(signal(*e, &fall, 0.0, true), Some(false), "{e:?}");
        }
        // Too little history reads as no signal.
        let short = Bars {
            t: &t[..2],
            open: &up[..2],
            high: &uh[..2],
            low: &ul[..2],
            close: &up[..2],
        };
        for e in round22() {
            assert_eq!(signal(*e, &short, 0.0, false), None, "{e:?}");
        }
        // The turn of the month: the month's last close and the next two, in an uptrend only.
        assert!(turn_of_month(&up, 200, true, 21));
        assert!(turn_of_month(&up, 200, false, 1));
        assert!(turn_of_month(&up, 200, false, 2));
        assert!(!turn_of_month(&up, 200, false, 3));
        assert!(!turn_of_month(&up, 200, false, 12));
        assert!(!turn_of_month(&down, 200, true, 21));
        assert!(!turn_of_month(&up[..150], 200, true, 21));
    }

    #[test]
    fn round_22_entries_do_not_look_ahead() {
        let d = data(520);
        let cut = 450;
        let mut poisoned = d.clone();
        for bars in poisoned.values_mut() {
            for (k, b) in bars[cut..].iter_mut().enumerate() {
                let f = if k % 3 == 0 { 0.5 } else { 1.8 };
                b.open *= f;
                b.high *= f * 1.1;
                b.low *= f * 0.9;
                b.close *= f;
                b.adj_close *= f;
            }
        }
        // The signal itself, bar by bar with its on/off state: the same up to the cut (the
        // turn of the month reads the calendar, which the whole-rule runs below cover).
        let cols = |bars: &[Bar]| -> [Vec<f64>; 4] {
            [
                bars.iter().map(|b| b.open).collect(),
                bars.iter().map(|b| b.high).collect(),
                bars.iter().map(|b| b.low).collect(),
                bars.iter().map(|b| b.close).collect(),
            ]
        };
        let t: Vec<i64> = d["QQQ"].iter().map(|b| b.t).collect();
        let path = |e: Entry, bars: &[Bar]| -> Vec<bool> {
            let [o, h, l, c] = cols(bars);
            let mut on = false;
            (1..=bars.len())
                .map(|n| {
                    let b = Bars {
                        t: &t[..n],
                        open: &o[..n],
                        high: &h[..n],
                        low: &l[..n],
                        close: &c[..n],
                    };
                    on = signal(e, &b, 0.02, on).unwrap_or(false);
                    on
                })
                .collect()
        };
        for e in round22().iter().filter(|e| **e != Entry::TurnOfMonth) {
            let a = path(*e, &d["QQQ"]);
            let b = path(*e, &poisoned["QQQ"]);
            assert_eq!(a[..cut], b[..cut], "{e:?}");
            let flips = a.windows(2).filter(|w| w[0] != w[1]).count();
            assert!(a.iter().any(|x| *x) && flips >= 2, "{e:?} never trades");
        }
        // Whole rules: equity up to the cut is the same, and every entry is in the market.
        let req = BacktestRequest {
            start: Some(d["SPY"][300].t),
            ..BacktestRequest::default()
        };
        for e in round22() {
            // The series' 30% crash (bars 260 to 300) keeps it more than 5% under its 52-week
            // high to the end, so the 52-week-high rules start just before it.
            let from = if *e == Entry::NearHigh { 255 } else { 300 };
            let req = BacktestRequest {
                start: Some(d["SPY"][from].t),
                ..req.clone()
            };
            let run = |id: &str, d: &HashMap<String, Vec<Bar>>| {
                crate::run(
                    &BacktestRequest {
                        strategy: id.into(),
                        ..req.clone()
                    },
                    d,
                )
                .unwrap()
            };
            let mut active = 0;
            let mut n_runs = 0;
            for s in generated_specs()[V5_RULES..]
                .iter()
                .filter(|s| s.entry == *e)
                .step_by(5)
            {
                let a = run(&s.id(), &d);
                let b = run(&s.id(), &poisoned);
                let n = cut - from;
                assert_eq!(a.equity[..n], b.equity[..n], "{}", s.label());
                active += usize::from(a.metrics.exposure > 0.0);
                n_runs += 1;
            }
            assert!(
                active * 2 >= n_runs,
                "{e:?}: {active} of {n_runs} rules held a position"
            );
        }
    }

    /// The round-20 rotation entries in test order.
    fn round20() -> &'static [Entry] {
        &Entry::ALL[V4_ENTRIES..V5_ENTRIES]
    }

    #[test]
    fn round_20_adds_a_rotation_block_on_slow_cadences() {
        let v = generated_specs();
        let new = &v[V4_RULES..V5_RULES];
        assert_eq!(new.len(), 954, "the rotation block's size moved");
        assert!((800..=1200).contains(&new.len()));
        assert_eq!(new[0].id(), "gen_5244");
        assert_eq!(round20().len(), 53);
        assert!(round20()
            .iter()
            .all(|e| e.kind() == EntryKind::Rotation && e.citation().is_some()));
        assert!(Entry::ALL[..V4_ENTRIES].iter().all(|e| !e.is_rotation()));
        // The new blocks only here, and only these blocks here: no filter, equal or inverse-vol
        // weights, a safe asset, a universe, a slow cadence; long only, unlevered, no options.
        for s in &v[..V4_RULES] {
            assert!(s.vehicle.tier() != Tier::Rotation && s.exit.safe_symbol().is_none());
            assert!(s.sizing != Sizing::InvVol && s.cadence != Cadence::Monthly);
        }
        let funds: BTreeSet<&str> = ROT8
            .iter()
            .chain(&ROT6)
            .chain(&ROT4)
            .chain(&CANARY)
            .copied()
            .chain(["IEF", "TLT"])
            .collect();
        for s in new {
            assert!(s.entry.is_rotation(), "{}", s.label());
            assert_eq!(s.vehicle.tier(), Tier::Rotation);
            assert_eq!(s.filter, Filter::None);
            assert!(ROT_SIZINGS.contains(&s.sizing) && SAFE.contains(&s.exit));
            assert!(ROT_CADENCES.contains(&s.cadence));
            assert_eq!(s.vehicle.leverage(), 1);
            assert!(!s.uses_options());
            assert!(s.symbols().iter().all(|x| funds.contains(x.as_str())));
            let info = s.info();
            assert_eq!(info.category, StrategyCategory::Equity);
            assert!(info.citation.contains(s.entry.citation().unwrap()));
            assert!(info.description.contains("at most 100% gross"));
            // Labels keep the six-segment style, carry no comma (the lab's CSV) and parse back.
            let l = s.label();
            assert_eq!(l.split(SEP).count(), 6, "{l}");
            assert!(!l.contains(','), "{l}");
            assert!(s.vehicle.label().contains("-asset rotation ("), "{l}");
        }
        // Every entry on all three universes, 6 rules a cell: each (safe asset, sizing) pair
        // once with the cadence rotated, so three cells cover all 18 triples. One holding
        // weights the same either way (equal only), and every asset held never uses its safe
        // asset (cash only).
        for e in round20() {
            let r = e.rotation().unwrap();
            let of: Vec<&GenSpec> = new.iter().filter(|s| s.entry == *e).collect();
            assert_eq!(of.len(), 18, "{e:?}");
            for u in UNIVERSES {
                assert_eq!(of.iter().filter(|s| s.vehicle == u).count(), 6, "{e:?}");
            }
            let triples: BTreeSet<(Exit, Sizing, Cadence)> =
                of.iter().map(|s| (s.exit, s.sizing, s.cadence)).collect();
            match (r.method, r.k) {
                (Method::HoldAll, _) => {
                    assert!(of.iter().all(|s| s.exit == Exit::SafeCash));
                    assert_eq!(triples.len(), 6, "{e:?}");
                }
                (_, Some(1)) => {
                    assert!(of.iter().all(|s| s.sizing == Sizing::Equal));
                    assert_eq!(triples.len(), 9, "{e:?}");
                }
                _ => assert_eq!(triples.len(), 18, "{e:?}"),
            }
        }
        // The three cadences in equal shares; each meets every entry, universe, safe asset and
        // sizing.
        for c in ROT_CADENCES {
            let n = new.iter().filter(|s| s.cadence == c).count();
            assert_eq!(n * 3, new.len(), "{c:?}");
            let of = |f: &dyn Fn(&GenSpec) -> bool| new.iter().any(|s| s.cadence == c && f(s));
            assert!(round20().iter().all(|b| of(&|s| s.entry == *b)), "{c:?}");
            assert!(UNIVERSES.iter().all(|b| of(&|s| s.vehicle == *b)), "{c:?}");
            assert!(SAFE.iter().all(|b| of(&|s| s.exit == *b)), "{c:?}");
            assert!(ROT_SIZINGS.iter().all(|b| of(&|s| s.sizing == *b)), "{c:?}");
        }
        // Not consensus voters, and never on the QQQ vehicle the consensus panel reads.
        assert!(round20().iter().all(|e| EntryVoter::new(*e).is_none()));
        assert!(new.iter().all(|s| s.vehicle != Vehicle::Qqq));
    }

    #[test]
    fn rotation_entries_decode_to_their_labels_and_parameters() {
        let mut parts = BTreeSet::new();
        for e in round20() {
            let r = e.rotation().unwrap();
            let l = e.label();
            let prefix = match r.method {
                Method::Gem => "Global equities momentum ",
                Method::RelStrength => "Relative strength ",
                Method::Gtaa => "GTAA ",
                Method::Canary => "VWO/AGG canary ",
                Method::AssetTrend => "Asset-class trend ",
                Method::HoldAll => "All assets held",
            };
            assert!(l.starts_with(prefix), "{l}");
            match r.look {
                Some(Look::Bars(n)) => assert!(l.contains(&format!(" {n}d ")), "{l}"),
                Some(Look::Blend) => assert!(l.contains(" 1-3-6-12 blend "), "{l}"),
                None => assert!(!l.contains('d') || l.contains("held"), "{l}"),
            }
            match r.k {
                Some(k) => assert!(l.contains(&format!(" top {k}")), "{l}"),
                None => assert!(!l.contains(" top "), "{l}"),
            }
            assert!(parts.insert((r.method, r.look, r.k)), "{l}");
            let s = GenSpec {
                index: 0,
                entry: *e,
                filter: Filter::None,
                sizing: Sizing::Equal,
                exit: Exit::SafeIef,
                vehicle: Vehicle::Rot6,
                cadence: Cadence::Monthly,
            };
            assert!(s.allowed(), "{l}");
            let keys: Vec<(String, f64)> = s
                .param_specs()
                .into_iter()
                .map(|p| (p.key, p.default))
                .collect();
            match r.look {
                Some(Look::Bars(n)) => assert_eq!(keys, [("lookback".to_string(), n as f64)]),
                _ => assert!(keys.is_empty(), "{l}"),
            }
            // A rotation entry takes none of the other blocks, and no other entry these.
            for bad in [
                GenSpec {
                    filter: Filter::Trend200,
                    ..s
                },
                GenSpec {
                    sizing: Sizing::Vol10,
                    ..s
                },
                GenSpec {
                    exit: Exit::Flip,
                    ..s
                },
                GenSpec {
                    vehicle: Vehicle::Spy,
                    ..s
                },
                GenSpec {
                    cadence: Cadence::Daily,
                    ..s
                },
            ] {
                assert!(!bad.allowed(), "{}", bad.label());
            }
        }
        let tsmom = GenSpec {
            index: 0,
            entry: Entry::Tsmom126,
            filter: Filter::None,
            sizing: Sizing::Equal,
            exit: Exit::Flip,
            vehicle: Vehicle::Spy,
            cadence: Cadence::Weekly,
        };
        assert!(tsmom.allowed());
        for bad in [
            GenSpec {
                sizing: Sizing::InvVol,
                ..tsmom
            },
            GenSpec {
                exit: Exit::SafeTlt,
                ..tsmom
            },
            GenSpec {
                vehicle: Vehicle::Rot4,
                ..tsmom
            },
            GenSpec {
                cadence: Cadence::Monthly,
                ..tsmom
            },
        ] {
            assert!(!bad.allowed(), "{}", bad.label());
        }
        // Symbols: the universe, the canaries, then the safe asset unless it is cash.
        let canary = GenSpec {
            entry: Entry::CanaryL126Top2,
            exit: Exit::SafeTlt,
            vehicle: Vehicle::Rot4,
            ..tsmom
        };
        assert_eq!(canary.symbols(), ["SPY", "EFA", "TLT", "GLD", "VWO", "AGG"]);
        let rs = GenSpec {
            entry: Entry::RsL252Top3,
            exit: Exit::SafeIef,
            vehicle: Vehicle::Rot8,
            ..canary
        };
        assert_eq!(rs.symbols().len(), 9);
        assert_eq!(
            GenSpec {
                exit: Exit::SafeCash,
                ..rs
            }
            .symbols()
            .len(),
            8
        );
    }

    #[test]
    fn rotation_weights_on_simple_series() {
        // Geometric trends (daily rates), 300 bars, and swings of a fixed log size.
        let trend = |r: f64| -> Vec<f64> { (0..300).map(|i| 100.0 * (1.0 + r).powi(i)).collect() };
        let swing = |a: f64| -> Vec<f64> {
            (0..300)
                .map(|i| 100.0 * (if i % 2 == 0 { 0.0 } else { a }).exp())
                .collect()
        };
        let mut m: HashMap<&str, Vec<f64>> = HashMap::new();
        for (s, r) in [
            ("SPY", 0.002),
            ("EFA", 0.001),
            ("IWM", 0.0015),
            ("TLT", -0.001),
            ("GLD", -0.0005),
            ("DBC", -0.002),
            ("EEM", 0.0005),
            ("VNQ", 0.0001),
            ("VWO", 0.001),
            ("AGG", -0.0002),
            ("IEF", 0.0),
        ] {
            m.insert(s, trend(r));
        }
        let rot = |e: Entry| e.rotation().unwrap();
        let w = |m: &HashMap<&str, Vec<f64>>, e: Entry, u: &[&'static str], safe, inv| {
            let close = |s: &str| m[s].as_slice();
            let k = Knobs::of(&GenSpec {
                index: 0,
                entry: e,
                filter: Filter::None,
                sizing: Sizing::Equal,
                exit: Exit::SafeCash,
                vehicle: Vehicle::Rot4,
                cadence: Cadence::Weekly,
            });
            let v = rotation_weights(rot(e), k.lookback, u, safe, inv, 0.0, &close);
            let total: f64 = v.iter().map(|x| x.1).sum();
            assert!(
                total <= 1.0 + 1e-12 && v.iter().all(|x| x.1 >= 0.0),
                "{v:?}"
            );
            v
        };
        let near = |v: &[(&str, f64)], want: &[(&str, f64)]| {
            assert_eq!(v.len(), want.len(), "{v:?}");
            for ((a, x), (b, y)) in v.iter().zip(want) {
                assert_eq!(a, b);
                assert!((x - y).abs() < 1e-9, "{v:?} vs {want:?}");
            }
        };
        let third = 1.0 / 3.0;
        // Relative strength: the two best, both above cash.
        near(
            &w(&m, Entry::RsL126Top2, &ROT4, "IEF", false),
            &[
                ("SPY", 0.5),
                ("EFA", 0.5),
                ("TLT", 0.0),
                ("GLD", 0.0),
                ("IEF", 0.0),
            ],
        );
        // The third best (GLD) is falling: its slot goes to IEF, or stays cash.
        near(
            &w(&m, Entry::RsL126Top3, &ROT4, "IEF", false),
            &[
                ("SPY", third),
                ("EFA", third),
                ("TLT", 0.0),
                ("GLD", 0.0),
                ("IEF", third),
            ],
        );
        let cash = w(&m, Entry::RsL126Top3, &ROT4, "", false);
        near(
            &cash,
            &[("SPY", third), ("EFA", third), ("TLT", 0.0), ("GLD", 0.0)],
        );
        // Asset-class trend with TLT as the safe asset: the falling half goes to TLT, which
        // is in the universe itself (one entry, the weights added).
        near(
            &w(&m, Entry::AssetTrendL252, &ROT4, "TLT", false),
            &[("SPY", 0.25), ("EFA", 0.25), ("TLT", 0.5), ("GLD", 0.0)],
        );
        // GTAA: the rising funds are above their 10-month SMA, the falling ones below.
        near(
            &w(&m, Entry::GtaaL63Top2, &ROT6, "", false),
            &[
                ("SPY", 0.5),
                ("EFA", 0.0),
                ("IWM", 0.5),
                ("TLT", 0.0),
                ("GLD", 0.0),
                ("DBC", 0.0),
            ],
        );
        // Canary: VWO up, AGG down, half risky; both up, all risky.
        near(
            &w(&m, Entry::CanaryBlendTop2, &ROT4, "IEF", false),
            &[
                ("SPY", 0.25),
                ("EFA", 0.25),
                ("TLT", 0.0),
                ("GLD", 0.0),
                ("IEF", 0.5),
            ],
        );
        let mut both = m.clone();
        both.insert("AGG", trend(0.0003));
        near(
            &w(&both, Entry::CanaryBlendTop2, &ROT4, "IEF", false),
            &[
                ("SPY", 0.5),
                ("EFA", 0.5),
                ("TLT", 0.0),
                ("GLD", 0.0),
                ("IEF", 0.0),
            ],
        );
        // Global equities momentum: SPY above cash, the best two; SPY falling, all in bonds
        // (even though EFA still rises).
        near(
            &w(&m, Entry::GemL252Top2, &ROT4, "IEF", false),
            &[
                ("SPY", 0.5),
                ("EFA", 0.5),
                ("TLT", 0.0),
                ("GLD", 0.0),
                ("IEF", 0.0),
            ],
        );
        let mut bear = m.clone();
        bear.insert("SPY", trend(-0.001));
        near(
            &w(&bear, Entry::GemL252Top2, &ROT4, "IEF", false),
            &[
                ("SPY", 0.0),
                ("EFA", 0.0),
                ("TLT", 0.0),
                ("GLD", 0.0),
                ("IEF", 1.0),
            ],
        );
        // It ranks only the equity funds: with gold the best asset it still holds SPY, and its
        // top 3 of the 4-fund universe (two equity funds) leaves a third in the safe asset.
        let mut gold = m.clone();
        gold.insert("GLD", trend(0.004));
        near(
            &w(&gold, Entry::GemL126Top1, &ROT4, "", false),
            &[("SPY", 1.0), ("EFA", 0.0), ("TLT", 0.0), ("GLD", 0.0)],
        );
        near(
            &w(&gold, Entry::GemL126Top3, &ROT4, "TLT", false),
            &[("SPY", third), ("EFA", third), ("TLT", third), ("GLD", 0.0)],
        );
        // Relative strength there holds gold first.
        near(
            &w(&gold, Entry::RsL126Top1, &ROT4, "", false),
            &[("SPY", 0.0), ("EFA", 0.0), ("TLT", 0.0), ("GLD", 1.0)],
        );
        // Relative strength with SPY falling holds the best rising fund instead.
        near(
            &w(&bear, Entry::RsL252Top1, &ROT4, "", false),
            &[("SPY", 0.0), ("EFA", 1.0), ("TLT", 0.0), ("GLD", 0.0)],
        );
        // Inverse vol: weights in proportion to 1 / vol (swings of 1%, 2%, 0.5%, 1%).
        let mut vol = m.clone();
        for (s, a) in [("SPY", 0.01), ("EFA", 0.02), ("TLT", 0.005), ("GLD", 0.01)] {
            vol.insert(s, swing(a));
        }
        let rp = w(&vol, Entry::HoldAll, &ROT4, "", true);
        let want = [100.0, 50.0, 200.0, 100.0].map(|x| x / 450.0);
        near(
            &rp,
            &[
                ("SPY", want[0]),
                ("EFA", want[1]),
                ("TLT", want[2]),
                ("GLD", want[3]),
            ],
        );
        near(
            &w(&vol, Entry::HoldAll, &ROT4, "", false),
            &[("SPY", 0.25), ("EFA", 0.25), ("TLT", 0.25), ("GLD", 0.25)],
        );
        // Inverse vol over the top two keeps the slots' total and splits it by vol.
        let mut two = m.clone();
        two.insert(
            "SPY",
            trend(0.002)
                .iter()
                .zip(swing(0.01))
                .map(|(a, b)| a * b / 100.0)
                .collect(),
        );
        two.insert(
            "EFA",
            trend(0.001)
                .iter()
                .zip(swing(0.03))
                .map(|(a, b)| a * b / 100.0)
                .collect(),
        );
        let iv = w(&two, Entry::RsL126Top2, &ROT4, "IEF", true);
        assert!((iv[0].1 + iv[1].1 - 1.0).abs() < 1e-9, "{iv:?}");
        assert!(iv[0].1 > 2.5 * iv[1].1, "{iv:?}");
        // Without the history nothing is ranked or held: all to the safe asset.
        let short: HashMap<&str, Vec<f64>> =
            m.iter().map(|(k, v)| (*k, v[..60].to_vec())).collect();
        for e in [
            Entry::RsL126Top2,
            Entry::GtaaL63Top1,
            Entry::AssetTrendBlend,
        ] {
            let v = w(&short, e, &ROT4, "IEF", false);
            assert_eq!(v.last(), Some(&("IEF", 1.0)), "{e:?}");
        }
        // The blend is the mean of four excess returns and needs a year of bars.
        let c = trend(0.001);
        let blend = excess_mom(&c, Look::Blend, 252, 0.0).unwrap();
        let want: f64 = BLEND
            .iter()
            .map(|l| 1.001f64.powi(*l as i32) - 1.0)
            .sum::<f64>()
            / 4.0;
        assert!((blend - want).abs() < 1e-12);
        assert!(excess_mom(&c[..252], Look::Blend, 252, 0.0).is_none());
        assert!(
            excess_mom(&c, Look::Bars(63), 63, 0.5).unwrap() < 0.0,
            "under a 50% cash yield"
        );
    }

    /// Records the largest gross weight a rule ever held at a close, the largest target set
    /// it computed, and the bars it queued orders on.
    struct Gross {
        inner: GenStrategy,
        syms: Vec<String>,
        held: f64,
        target: f64,
        at: Vec<(i64, bool, bool)>,
    }
    impl Strategy for Gross {
        fn info(&self) -> StrategyInfo {
            self.inner.info()
        }
        fn on_bar(&mut self, ctx: &mut BarContext) {
            let g: f64 = self.syms.iter().map(|s| ctx.weight(s)).sum();
            self.held = self.held.max(g);
            let spec = self.inner.spec;
            let view: &BarContext = ctx;
            let close = |s: &str| view.bars(s).close;
            let t: f64 = rotation_weights(
                spec.entry.rotation().unwrap(),
                self.inner.k.lookback,
                spec.vehicle.universe(),
                spec.exit.safe_symbol().unwrap(),
                spec.sizing == Sizing::InvVol,
                view.rate(),
                &close,
            )
            .iter()
            .map(|x| x.1)
            .sum();
            self.target = self.target.max(t);
            self.inner.on_bar(ctx);
            if !ctx.queued().is_empty() {
                self.at.push((ctx.t, ctx.first, ctx.is_month_end()));
            }
        }
    }

    #[test]
    fn rotation_rules_hold_at_most_full_weight_trade_on_check_bars_and_do_not_look_ahead() {
        let d = data(520);
        let req = BacktestRequest {
            start: Some(d["SPY"][300].t),
            ..BacktestRequest::default()
        };
        let new = &generated_specs()[V4_RULES..V5_RULES];
        let mut active = 0;
        let mut active_methods = BTreeSet::new();
        let mut orders = 0;
        for s in new {
            let mut g = Gross {
                inner: s.build(),
                syms: s.symbols(),
                held: 0.0,
                target: 0.0,
                at: Vec::new(),
            };
            let r = crate::run_strategy(&req, &mut g, &s.symbols(), &d).unwrap();
            assert!(r.equity.iter().all(|x| x.is_finite() && *x > 0.0));
            assert!(
                g.target <= 1.0 + 1e-12,
                "{} targets {}",
                s.label(),
                g.target
            );
            assert!(g.held <= 1.0 + 1e-9, "{} held {}", s.label(), g.held);
            if r.metrics.exposure > 0.0 {
                active += 1;
                active_methods.insert(s.entry.rotation().unwrap().method);
            }
            // Orders only on the cadence's check bars (the series has a bar every day).
            for (bt, first, month_end) in &g.at {
                let wk = week_of(*bt);
                let monday = week_of(bt - 86_400) != wk;
                let ok = *first
                    || match s.cadence {
                        Cadence::Weekly => monday,
                        Cadence::Biweekly => monday && wk % 2 == 0,
                        Cadence::Monthly => *month_end,
                        c => panic!("{c:?}"),
                    };
                assert!(ok, "{} traded off its check bars", s.label());
                orders += 1;
            }
        }
        // Some cash-safe rules sit out the short test window (their gate or canaries off).
        assert!(
            active * 5 >= new.len() * 4,
            "{active} of {} held a position",
            new.len()
        );
        assert_eq!(active_methods.len(), 6, "{active_methods:?}");
        assert!(orders > 2 * new.len(), "{orders} order bars");
        // Prices after a bar change nothing up to it; the same run twice is the same.
        let cut = 450;
        let mut poisoned = d.clone();
        for bars in poisoned.values_mut() {
            for (k, b) in bars[cut..].iter_mut().enumerate() {
                let f = if k % 3 == 0 { 0.5 } else { 1.8 };
                b.open *= f;
                b.high *= f * 1.1;
                b.low *= f * 0.9;
                b.close *= f;
                b.adj_close *= f;
            }
        }
        let run = |id: &str, d: &HashMap<String, Vec<Bar>>| {
            crate::run(
                &BacktestRequest {
                    strategy: id.into(),
                    ..req.clone()
                },
                d,
            )
            .unwrap()
        };
        let mut methods = BTreeSet::new();
        for s in new.iter().step_by(5) {
            let a = run(&s.id(), &d);
            let b = run(&s.id(), &poisoned);
            let n = cut - 300;
            assert_eq!(a.equity[..n], b.equity[..n], "{}", s.label());
            assert_ne!(a.equity, b.equity, "{} ignores its prices", s.label());
            assert_eq!(run(&s.id(), &d).equity, a.equity, "{}", s.label());
            methods.insert((s.entry.rotation().unwrap().method, s.sizing, s.cadence));
        }
        // The sample covers every method with both weightings and every cadence.
        assert!(methods.len() >= 30, "{methods:?}");
    }

    #[test]
    fn low_turnover_twins_rotate_through_every_cell() {
        let v = generated_specs();
        let slow = &v[V2_RULES..V3_RULES];
        assert!(slow.len() >= 1000, "{} new rules", slow.len());
        let mut per: BTreeMap<Cadence, usize> = BTreeMap::new();
        for s in slow {
            *per.entry(s.cadence).or_default() += 1;
            assert_ne!(s.entry.kind(), EntryKind::Event, "{}", s.label());
            // Every new rule has its daily twin among the first 2,682, before it.
            let twin = spec_by_id(
                &GenSpec {
                    cadence: Cadence::Daily,
                    ..*s
                }
                .label(),
            )
            .unwrap_or_else(|| panic!("{} has no daily twin", s.label()));
            assert!(twin.index < V2_RULES);
            assert!(s.label().starts_with(&format!("{} | ", twin.label())));
            assert!(s.label().ends_with(s.cadence.label()));
        }
        // The three cadences in near-equal shares; every block value meets every cadence.
        for c in SLOW {
            let n = per[&c] as f64 / slow.len() as f64;
            assert!((0.3..0.37).contains(&n), "{c:?} {n}");
            let of = |f: &dyn Fn(&GenSpec) -> bool| slow.iter().any(|s| s.cadence == c && f(s));
            assert!(Filter::ALL.iter().all(|b| of(&|s| s.filter == *b)), "{c:?}");
            let sizings = &Sizing::ALL[..V3_SIZINGS];
            assert!(sizings.iter().all(|b| of(&|s| s.sizing == *b)), "{c:?}");
            let exits = &Exit::ALL[..V3_EXITS];
            assert!(exits.iter().all(|b| of(&|s| s.exit == *b)), "{c:?}");
            let mut vehicles = Vehicle::ALL.iter().filter(|x| x.tier() != Tier::Rotation);
            assert!(vehicles.all(|b| of(&|s| s.vehicle == *b)), "{c:?}");
        }
        // Dips stay daily.
        let dip = GenSpec {
            index: 0,
            entry: Entry::Rsi2Dip,
            filter: Filter::None,
            sizing: Sizing::Equal,
            exit: Exit::Flip,
            vehicle: Vehicle::Spy,
            cadence: Cadence::Weekly,
        };
        assert!(!dip.allowed());
        assert!(GenSpec {
            cadence: Cadence::Daily,
            ..dip
        }
        .allowed());
        assert_eq!(
            GenSpec::parse_label(
                "TSMOM 63d | no filter | equal weight | signal flip | QQQ shares | weekly check"
            )
            .map(|s| s.cadence),
            Some(Cadence::Weekly)
        );
    }

    #[test]
    fn check_cadences_act_only_on_their_check_bars() {
        // Mondays (the test series has a bar every calendar day), even weeks for two-weekly.
        let t = |d: i64| d * 86_400;
        let monday = 4; // 1970-01-05
        assert_eq!(week_of(t(monday)), week_of(t(monday + 6)));
        assert_ne!(week_of(t(monday - 1)), week_of(t(monday)));
        let w = week_of(t(monday));
        assert!(Cadence::Daily.due(false, false, w, Some(w)));
        assert!(!Cadence::Weekly.due(false, false, w, Some(w)));
        assert!(Cadence::Weekly.due(false, false, w, Some(w - 1)));
        assert!(Cadence::Weekly.due(true, false, w, Some(w)));
        assert_eq!(
            Cadence::Biweekly.due(false, false, w, Some(w - 1)),
            w % 2 == 0
        );
        assert_eq!(
            Cadence::Biweekly.due(false, false, w + 1, Some(w)),
            (w + 1) % 2 == 0
        );

        // Rules with no stop and no governor queue orders only on check bars.
        let d = data(520);
        let req = BacktestRequest {
            start: Some(d["SPY"][300].t),
            ..BacktestRequest::default()
        };
        struct Orders {
            inner: GenStrategy,
            at: Vec<(i64, bool)>,
        }
        impl Strategy for Orders {
            fn info(&self) -> StrategyInfo {
                self.inner.info()
            }
            fn on_bar(&mut self, ctx: &mut BarContext) {
                self.inner.on_bar(ctx);
                if !ctx.queued().is_empty() {
                    self.at.push((ctx.t, ctx.first));
                }
            }
        }
        let mut checked = 0;
        for s in generated_specs()[V2_RULES..]
            .iter()
            .filter(|s| s.cadence != Cadence::Daily)
            .filter(|s| matches!(s.exit, Exit::Flip) && !s.uses_options())
            .step_by(5)
        {
            let mut b = Orders {
                inner: s.build(),
                at: Vec::new(),
            };
            crate::run_strategy(&req, &mut b, &s.symbols(), &d).unwrap();
            for (bt, first) in &b.at {
                let wk = week_of(*bt);
                let monday = week_of(bt - 86_400) != wk;
                let ok = *first
                    || match s.cadence {
                        Cadence::Biweekly => monday && wk % 2 == 0,
                        _ => monday,
                    };
                assert!(ok, "{} traded off its check bars", s.label());
                checked += 1;
            }
        }
        assert!(checked > 50, "{checked} order bars checked");
    }

    #[test]
    fn low_turnover_twins_trade_less_and_do_not_look_ahead() {
        let d = data(520);
        let req = BacktestRequest {
            start: Some(d["SPY"][300].t),
            ..BacktestRequest::default()
        };
        let run = |id: &str, d: &HashMap<String, Vec<Bar>>| {
            crate::run(
                &BacktestRequest {
                    strategy: id.into(),
                    ..req.clone()
                },
                d,
            )
            .unwrap()
        };
        let (mut daily, mut slow) = (0, 0);
        let sample: Vec<GenSpec> = generated_specs()[V2_RULES..V3_RULES]
            .iter()
            .copied()
            .step_by(11)
            .collect();
        for s in &sample {
            let twin = spec_by_id(
                &GenSpec {
                    cadence: Cadence::Daily,
                    ..*s
                }
                .label(),
            )
            .unwrap();
            daily += run(&twin.id(), &d).metrics.trades;
            slow += run(&s.id(), &d).metrics.trades;
        }
        assert!(
            (slow as f64) < 0.75 * daily as f64,
            "{slow} trades against {daily} daily"
        );
        // Prices after a bar change nothing up to it.
        let cut = 450;
        let mut poisoned = d.clone();
        for bars in poisoned.values_mut() {
            for (k, b) in bars[cut..].iter_mut().enumerate() {
                let f = if k % 3 == 0 { 0.5 } else { 1.8 };
                b.open *= f;
                b.high *= f * 1.1;
                b.low *= f * 0.9;
                b.close *= f;
                b.adj_close *= f;
            }
        }
        for s in sample.iter().step_by(4) {
            let a = run(&s.id(), &d);
            let b = run(&s.id(), &poisoned);
            let n = cut - 300;
            assert_eq!(a.equity[..n], b.equity[..n], "{}", s.label());
            assert_eq!(run(&s.id(), &d).equity, a.equity, "{}", s.label());
        }
    }

    #[test]
    fn several_thousand_distinct_specs_with_unique_ids_and_labels() {
        let v = generated_specs();
        assert!((7000..=7400).contains(&v.len()), "{} specs", v.len());
        let ids: HashSet<String> = v.iter().map(GenSpec::id).collect();
        let labels: HashSet<String> = v.iter().map(GenSpec::label).collect();
        assert_eq!(ids.len(), v.len());
        assert_eq!(labels.len(), v.len());
        assert_eq!(v[0].id(), "gen_0001");
        for (k, s) in v.iter().enumerate() {
            assert_eq!(s.index, k);
            assert!(s.allowed(), "{}", s.label());
            assert_eq!(s.canonical(), *s, "{} is not canonical", s.label());
        }
        // Every value of every block is used.
        let has = |f: &dyn Fn(&GenSpec) -> bool| v.iter().any(f);
        assert!(Entry::ALL.iter().all(|b| has(&|s| s.entry == *b)));
        assert!(Filter::ALL.iter().all(|b| has(&|s| s.filter == *b)));
        assert!(Sizing::ALL.iter().all(|b| has(&|s| s.sizing == *b)));
        assert!(Exit::ALL.iter().all(|b| has(&|s| s.exit == *b)));
        assert!(Vehicle::ALL.iter().all(|b| has(&|s| s.vehicle == *b)));
        assert!(Cadence::ALL.iter().all(|b| has(&|s| s.cadence == *b)));
    }

    #[test]
    fn deterministic_and_leverage_conventions_hold() {
        assert_eq!(generated_specs(), generated_specs());
        for s in generated_specs() {
            match s.vehicle.leverage() {
                3 => assert!(s.filter != Filter::None && s.sizing != Sizing::Equal),
                2 => assert!(s.sizing != Sizing::Equal, "{}", s.label()),
                _ => {}
            }
            if s.vehicle.tier() == Tier::Lev3 {
                assert_eq!(s.vehicle.leverage(), 3);
            }
            assert!(!s.label().to_lowercase().contains("put"), "{}", s.label());
        }
    }

    #[test]
    fn equivalent_blocks_fold_together() {
        let base = GenSpec {
            index: 0,
            entry: Entry::Rsi2Dip,
            filter: Filter::Trend200,
            sizing: Sizing::Vol20,
            exit: Exit::Flip,
            vehicle: Vehicle::Upro,
            cadence: Cadence::Daily,
        };
        assert_eq!(base.canonical().filter, Filter::None);
        let qqq = GenSpec {
            vehicle: Vehicle::Tqqq,
            ..base
        };
        assert_eq!(qqq.canonical().filter, Filter::Trend200);
        let itm = GenSpec {
            entry: Entry::Tsmom126,
            sizing: Sizing::AtrRisk,
            vehicle: Vehicle::QqqItm,
            ..base
        };
        assert_eq!(itm.canonical().sizing, Sizing::Equal);
    }

    #[test]
    fn blocks_parse_back_from_ids_and_labels() {
        for s in generated_specs() {
            let p = GenSpec::parse_label(&s.label()).expect("label parses");
            assert_eq!(
                GenSpec {
                    index: s.index,
                    ..p
                },
                s
            );
            assert_eq!(GenSpec::index_of(&s.id()), Some(s.index));
            assert_eq!(spec_by_id(&s.id()), Some(s));
            assert_eq!(spec_by_id(&s.label()), Some(s));
            let (info, _) = super::super::resolve(&s.id(), &HashMap::new()).unwrap();
            assert_eq!(info.name, s.label());
        }
        assert_eq!(GenSpec::parse_label("TSMOM 63d | nope"), None);
        assert_eq!(spec_by_id("gen_99999"), None);
        assert_eq!(spec_by_id("gen_1"), None);
        let mut o = HashMap::new();
        o.insert("x".to_string(), 1.0);
        assert!(super::super::resolve("gen_0001", &o).is_err());
        // Not in the catalog.
        assert!(crate::catalog().iter().all(|i| !i.id.starts_with("gen_")));
    }

    /// Records every option leg a strategy asks for.
    struct Watch {
        inner: GenStrategy,
        rights: Vec<OptionRight>,
    }
    impl Strategy for Watch {
        fn info(&self) -> StrategyInfo {
            self.inner.info()
        }
        fn on_bar(&mut self, ctx: &mut BarContext) {
            self.inner.on_bar(ctx);
            for o in ctx.take_orders() {
                if let Order::Open(c, _) = &o {
                    self.rights.extend(c.legs.iter().map(|l| l.right));
                }
                ctx.push_order(o);
            }
        }
    }

    #[test]
    fn every_spec_runs_on_a_short_series_without_puts() {
        let d = data(520);
        let req = BacktestRequest {
            start: Some(d["SPY"][300].t),
            ..BacktestRequest::default()
        };
        let mut traded_options = 0;
        let mut option_vehicles: BTreeSet<Vehicle> = BTreeSet::new();
        let mut active = 0;
        for s in generated_specs() {
            let mut w = Watch {
                inner: s.build(),
                rights: Vec::new(),
            };
            let r = crate::run_strategy(&req, &mut w, &s.symbols(), &d)
                .unwrap_or_else(|e| panic!("{}: {e}", s.label()));
            assert!(r.equity.iter().all(|x| x.is_finite() && *x > 0.0));
            assert!(
                w.rights.iter().all(|r| *r == OptionRight::Call),
                "{} asked for a put",
                s.label()
            );
            traded_options += usize::from(!w.rights.is_empty());
            if !w.rights.is_empty() {
                option_vehicles.insert(s.vehicle);
            }
            active += usize::from(r.metrics.exposure > 0.0);
        }
        assert!(traded_options > 0, "no option vehicle traded");
        for v in [
            Vehicle::SpyCc,
            Vehicle::QqqItm,
            Vehicle::QqqCc,
            Vehicle::QldCc,
            Vehicle::SpyItm,
            Vehicle::QqqSpread,
        ] {
            assert!(option_vehicles.contains(&v), "{v:?} never traded an option");
        }
        assert!(active > 1500, "only {active} specs ever held a position");
    }

    #[test]
    fn same_spec_same_result() {
        let d = data(420);
        let req = BacktestRequest {
            start: Some(d["SPY"][260].t),
            ..BacktestRequest::default()
        };
        let last = generated_specs().last().unwrap().id();
        for id in [
            "gen_0001", "gen_0500", "gen_1000", "gen_1065", "gen_2000", &last,
        ] {
            let a = crate::run(
                &BacktestRequest {
                    strategy: id.into(),
                    ..req.clone()
                },
                &d,
            )
            .unwrap();
            let b = crate::run(
                &BacktestRequest {
                    strategy: id.into(),
                    ..req.clone()
                },
                &d,
            )
            .unwrap();
            assert_eq!(a.equity, b.equity, "{id}");
        }
    }

    #[test]
    fn overrides_default_to_the_same_rule_and_change_it_when_set() {
        let d = data(420);
        let req = BacktestRequest {
            start: Some(d["SPY"][260].t),
            ..BacktestRequest::default()
        };
        let none = HashMap::new();
        let mut keys: BTreeSet<String> = BTreeSet::new();
        for s in generated_specs() {
            let specs = s.param_specs();
            for p in &specs {
                assert!(
                    p.min <= p.default && p.default <= p.max,
                    "{} {}",
                    s.id(),
                    p.key
                );
                keys.insert(p.key.clone());
            }
            // Every default passed back in is the default rule.
            let all: HashMap<String, f64> =
                specs.iter().map(|p| (p.key.clone(), p.default)).collect();
            assert_eq!(s.build_with(&all).unwrap().k, s.build().k, "{}", s.id());
        }
        assert_eq!(keys.len(), 12, "{keys:?}");
        // Old rules, then new ones: MACD, 12-1 sector momentum, breadth, a chandelier exit.
        let new_ids: Vec<String> = [
            Entry::Macd,
            Entry::XsMom12x1,
            Entry::Breadth,
            Entry::Squeeze,
        ]
        .iter()
        .filter_map(|e| generated_specs().into_iter().find(|s| s.entry == *e))
        .chain(
            generated_specs()
                .into_iter()
                .find(|s| s.exit == Exit::Chandelier && s.filter == Filter::VolRegime),
        )
        .map(|s| s.id())
        .collect();
        assert_eq!(new_ids.len(), 5);
        let old = ["gen_0028", "gen_0346", "gen_0583", "gen_0074", "gen_0027"];
        for id in old
            .iter()
            .copied()
            .chain(new_ids.iter().map(String::as_str))
        {
            let s = spec_by_id(id).unwrap();
            let syms = s.symbols();
            let base = crate::run(
                &BacktestRequest {
                    strategy: id.into(),
                    ..req.clone()
                },
                &d,
            )
            .unwrap();
            let mut same = s.build_with(&none).unwrap();
            let r = crate::run_strategy(&req, &mut same, &syms, &d).unwrap();
            assert_eq!(r.equity, base.equity, "{id}: no overrides, same equity");
            let p = &s.param_specs()[0];
            let mut o = HashMap::new();
            o.insert(p.key.clone(), (p.default * 0.6).round());
            let mut moved = s.build_with(&o).unwrap();
            assert_ne!(moved.k, s.build().k);
            let r2 = crate::run_strategy(&req, &mut moved, &syms, &d).unwrap();
            assert!(r2.equity.iter().all(|x| x.is_finite() && *x > 0.0));
        }
        let s = spec_by_id("gen_0028").unwrap();
        let mut bad = HashMap::new();
        bad.insert("nope".to_string(), 1.0);
        assert!(s.build_with(&bad).is_err());
        bad.clear();
        bad.insert("lookback".to_string(), 0.0);
        assert!(s.build_with(&bad).is_err());
        // VIX filter, ATR risk, signal flip: only the lookback and the risk.
        let keys: Vec<String> = s.param_specs().into_iter().map(|p| p.key).collect();
        assert_eq!(keys, ["lookback", "atr_risk"]);
    }

    #[test]
    fn governor_and_signals() {
        let mut g = Governor::default();
        assert_eq!(g.step(100.0, 0.25), 1.0);
        assert_eq!(g.step(87.5, 0.25), 0.6);
        assert_eq!(g.step(75.0, 0.25), 0.0);
        let c: Vec<f64> = (0..300).map(|k| 100.0 + k as f64).collect();
        let h: Vec<f64> = c.iter().map(|x| x + 1.0).collect();
        let l: Vec<f64> = c.iter().map(|x| x - 1.0).collect();
        let t: Vec<i64> = (0..300).collect();
        let b = Bars {
            t: &t,
            open: &c,
            high: &h,
            low: &l,
            close: &c,
        };
        for e in [
            Entry::Tsmom63,
            Entry::Tsmom252,
            Entry::Sma50x200,
            Entry::Donch55,
            Entry::High252,
        ] {
            assert_eq!(signal(e, &b, 0.0, false), Some(true), "{e:?}");
        }
        // A steady climb is no dip.
        assert_eq!(signal(Entry::Rsi2Dip, &b, 0.0, false), Some(false));
        let short = Bars {
            t: &t[..50],
            open: &c[..50],
            high: &h[..50],
            low: &l[..50],
            close: &c[..50],
        };
        assert_eq!(signal(Entry::Tsmom63, &short, 0.0, false), None);
        // Round 15: a steady climb is in every trend state, but it decelerates in percent.
        for e in [
            Entry::DualSpeed,
            Entry::Mom12x1,
            Entry::Macd,
            Entry::Keltner,
        ] {
            assert_eq!(signal(e, &b, 0.0, false), Some(true), "{e:?}");
        }
        assert_eq!(signal(Entry::RocAccel, &b, 0.0, false), Some(false));
        assert_eq!(signal(Entry::Macd, &short, 0.0, false), Some(true));
        assert_eq!(signal(Entry::Mom12x1, &short, 0.0, false), None);
        // Swings that calm down (vol regime on) and swings that grow (off).
        let swings = |amp: &dyn Fn(usize) -> f64| {
            let mut px = 100.0;
            (0..400)
                .map(|k| {
                    px *= 1.0 + if k % 2 == 0 { amp(k) } else { -0.9 * amp(k) };
                    px
                })
                .collect::<Vec<f64>>()
        };
        let calming = swings(&|k| 0.03 - 0.00007 * k as f64);
        let growing = swings(&|k| 0.002 + 0.00007 * k as f64);
        assert_eq!(vol_below_median(&calming, 21, 252), Some(true));
        assert_eq!(vol_below_median(&growing, 21, 252), Some(false));
        assert_eq!(vol_below_median(&calming[..100], 21, 252), None);
    }

    #[test]
    fn new_blocks_fold_and_obey_the_vehicle_rules() {
        let s = GenSpec {
            index: 0,
            entry: Entry::Macd,
            filter: Filter::DdRegime,
            sizing: Sizing::AtrRisk,
            exit: Exit::Chandelier,
            vehicle: Vehicle::SpyItm,
            cadence: Cadence::Daily,
        };
        assert_eq!(s.canonical().sizing, Sizing::Equal);
        assert!(!GenSpec {
            exit: Exit::ProfitTrail,
            ..s
        }
        .allowed());
        let qld_cc = GenSpec {
            sizing: Sizing::Equal,
            vehicle: Vehicle::QldCc,
            ..s
        };
        assert!(!qld_cc.allowed(), "2x covered calls need vol or ATR sizing");
        assert_eq!(qld_cc.symbols(), ["QQQ", "QLD", "SPY"]);
        let breadth = GenSpec {
            entry: Entry::Breadth,
            vehicle: Vehicle::Qqq,
            filter: Filter::None,
            ..s
        };
        assert_eq!(breadth.symbols().len(), 1 + SECTORS.len());
        assert!(GenSpec {
            vehicle: Vehicle::QqqSpread,
            ..s
        }
        .uses_options());
    }
}
