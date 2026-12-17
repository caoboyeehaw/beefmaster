//! Blends: branching behavior trees that trading agents follow and the backtester runs.
//!
//! A blend is a list of nodes walked top to bottom for each of its symbols:
//! * `if` tests a condition on daily bars and walks its `then` or `otherwise` branch;
//! * `prompt` carries an instruction for the agent and walks its children;
//! * `action` is the decision (buy to a target weight, sell to flat, or hold).
//!
//! The first action reached is the decision; a branch with no action falls through to the
//! next sibling. Live, the agent reads the tree, the trace of the last close and applies its
//! judgment at prompt nodes. In a backtest the engine follows prompt nodes' branches as
//! written (no model in the loop) and notes it in the result.
//!
//! **Allocating blends** (`allocate` nodes, see [`alloc`]) put whole catalog strategies in
//! buckets instead: the tree is read once per close on the blend's one regime symbol, and the
//! first `allocate` reached splits the capital across strategies (stock, covered calls, long
//! calls, spreads, ...), the rest in cash. [`search`] builds and ranks such blends.

pub mod alloc;
pub mod caps;
pub mod cluster;
pub mod history;
pub mod search;
pub mod signals;
pub mod templates;

pub use caps::Caps;
pub use signals::Aux;

use bm_backtest::indicators as ind;
use bm_backtest::{BacktestRequest, BacktestResult, BarContext, StrategyCategory, StrategyInfo};
use bm_core::Bar;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use ts_rs::TS;

pub const MAX_NODES: usize = 200;
pub const MAX_DEPTH: usize = 10;
pub const MAX_SYMBOLS: usize = 20;
pub const MAX_PERIOD: u32 = 400;
pub const MAX_PROMPT: usize = 2_000;
/// Distinct strategies one allocating blend may hold (each is a full backtest).
pub const MAX_SLEEVES: usize = 12;
/// Distinct strategies an allocating blend of generated rules (`gen_NNNN`, small
/// single-symbol rules) may hold: room for the round-21 survivor pool of 20 to 50 screen
/// survivors (`templates::survivor_pool`), with at most [`MAX_POOL_EXTRA`] catalog strategies
/// beside them (round 22: a core or an idle-money strategy). A blend with more catalog
/// strategies keeps [`MAX_SLEEVES`].
pub const MAX_POOL_SLEEVES: usize = 50;
/// Catalog strategies a pool of generated rules may hold and keep [`MAX_POOL_SLEEVES`].
pub const MAX_POOL_EXTRA: usize = 2;

/// Most strategies `sleeves` may hold in one allocating blend: [`MAX_POOL_SLEEVES`] when at
/// least one is a generated rule and at most [`MAX_POOL_EXTRA`] are not, else [`MAX_SLEEVES`].
pub fn max_sleeves(sleeves: &[SleeveSpec]) -> usize {
    let catalog = sleeves
        .iter()
        .filter(|s| bm_backtest::generated_spec(&s.strategy).is_none())
        .count();
    if catalog < sleeves.len() && catalog <= MAX_POOL_EXTRA {
        MAX_POOL_SLEEVES
    } else {
        MAX_SLEEVES
    }
}

/// Catalog strategies that buy or sell puts. The user's standing preference is to avoid
/// them, so the blend search leaves them out unless asked (`SearchSpec::allow_puts`).
pub const PUT_STRATEGIES: &[&str] = &[
    "cash_secured_put",
    "bull_put_spread",
    "iron_condor",
    "collar",
    "protective_put",
    "long_straddle",
    "wheel",
    "vrp_put_write",
    "trend_put_spread",
    "filtered_iron_condor",
    "iron_fly",
    "broken_wing_butterfly",
    "jade_lizard",
    "vol_regime_spreads",
    "breakdown_puts",
    "levered_put_write",
    "vix_risk_reversal",
    "vix_collar",
];

/// True when the catalog strategy `id` trades puts.
pub fn uses_puts(id: &str) -> bool {
    PUT_STRATEGIES.contains(&id)
}

/// Strategy family of a catalog id, by what the strategy is designed to do: the groups the
/// `family` weighting gives equal money. Same names as the lab's study families (`trend`,
/// `momentum`, `mean reversion`, `seasonal`, `risk-managed`, `allocation`, `calls`), plus the
/// round-3 no-put strategies; put strategies are `puts`, generated rules (`gen_0001`...) the
/// family of their entry block ([`generated_family`]), anything unlisted is `other`.
pub fn family(strategy: &str) -> &'static str {
    if uses_puts(strategy) {
        return "puts";
    }
    match strategy {
        "golden_cross"
        | "macd"
        | "donchian"
        | "kama_trend"
        | "keltner_breakout"
        | "trend_ensemble"
        | "tsmom"
        | "faber_gtaa"
        | "dual_momentum"
        | "levered_trend"
        | "lev_dual_momentum"
        | "breakout_runner"
        | "high52_breakout_atr"
        | "atr_trail_reentry"
        | "chandelier_breakout"
        | "multi_tsmom_vol"
        | "gold_commodity_trend"
        | "managed_futures_trend"
        | "value_dividend_trend"
        | "lev_trend_atr"
        | "lev_dual_speed"
        | "consensus_trend"
        | "consensus_lev"
        | "consensus_lev_braked"
        | "consensus_slow"
        | "consensus_itm_calls"
        | "lrr_sma_leverage"
        | "lev_century_trend"
        | "turbo_ensemble"
        | "kelly_ensemble"
        | "turbo_dip_ensemble" => "trend",
        "xs_momentum"
        | "high52_momentum"
        | "sector_rotation"
        | "daily_momentum"
        | "lev_rotation"
        | "sector_momentum_crash"
        | "accel_momentum"
        | "vol_scaled_momentum"
        | "gap_go"
        | "bond_trend_rotation"
        | "diversified_dual_momentum"
        | "defensive_sector_rotation"
        | "intl_em_momentum"
        | "lev_sector_momentum"
        | "beta_momentum_brake"
        | "residual_momentum"
        | "risk_managed_momentum"
        | "dynamic_momentum"
        | "frog_momentum" => "momentum",
        "rsi2"
        | "bollinger"
        | "ibs_reversion"
        | "double_sevens"
        | "st_reversal"
        | "pairs_ratio_reversion"
        | "vix_spike_reversion"
        | "lev_dip_buyer"
        | "daily_reversal"
        | "lev_dip_contango"
        | "residual_reversal"
        | "lev_ibs_dip"
        | "three_day_hl"
        | "connors_rsi"
        | "ibs_rotation" => "mean reversion",
        "turn_of_month" | "sell_in_may" | "lev_seasonal" => "seasonal",
        "vol_target"
        | "low_vol_stocks"
        | "risk_parity"
        | "vrp_timing"
        | "vix_term_structure"
        | "lev_tsmom_vol"
        | "drawdown_floor_trend"
        | "vol_regime_leverage"
        | "credit_curve_switch"
        | "kelly_vol_leverage"
        | "short_vol_carry"
        | "vol_curve_switch"
        | "vrp_etp_switch" => "risk-managed",
        "equal_weight"
        | "sixty_forty"
        | "permanent_portfolio"
        | "buy_hold"
        | "vaa_breadth"
        | "lev_risk_parity"
        | "lev_balanced_vol_target"
        | "adaptive_asset_allocation"
        | "treasury_carry" => "allocation",
        "covered_call"
        | "pmcc"
        | "momentum_calls"
        | "leaps_trend_call"
        | "call_debit_spread"
        | "call_butterfly"
        | "calendar_spread"
        | "iv_rank_covered_call"
        | "itm_call_replacement"
        | "adaptive_overwrite"
        | "call_spread_overlay"
        | "nontech_covered_calls"
        | "itm_leaps_trend"
        | "momentum_overwrite"
        | "trend_call_overlay"
        | "consensus_calls" => "calls",
        id => generated_family(id).unwrap_or("other"),
    }
}

/// Family of a generated rule (`gen_0001`..., see `bm_backtest::generated_specs`), from its
/// entry block: time-series momentum is `momentum`, the SMA crosses `trend`, Donchian and
/// 52-week-high breakouts `breakout`, the RSI(2) and IBS dips `mean reversion`, dual momentum
/// against bonds, sector momentum and round 20's multi-asset rotations (`gen_5244` onward)
/// `rotation`. Round 22 (`gen_6198` onward): the SuperTrend, parabolic SAR and vortex are
/// `trend`, the NR7 and Bollinger squeeze breakouts `breakout`, the 52-week-high proximity
/// `momentum`, the Double 7s dip `mean reversion` and the turn of the month `seasonal` (the
/// catalog's family for calendar rules). `None` for anything else.
pub fn generated_family(id: &str) -> Option<&'static str> {
    use bm_backtest::GenEntry as E;
    let spec = bm_backtest::generated_spec(id)?;
    if spec.entry.is_rotation() {
        return Some("rotation");
    }
    Some(match spec.entry {
        E::Tsmom63
        | E::Tsmom126
        | E::Tsmom252
        | E::DualSpeed
        | E::Mom12x1
        | E::RocAccel
        | E::Osc310
        | E::NearHigh => "momentum",
        E::Sma20x100
        | E::Sma50x200
        | E::Macd
        | E::Breadth
        | E::Adx
        | E::Aroon
        | E::Ichimoku
        | E::HeikinAshi
        | E::Kama
        | E::Supertrend
        | E::Psar
        | E::Vortex => "trend",
        E::Donch55
        | E::High252
        | E::Keltner
        | E::Squeeze
        | E::Bollinger
        | E::Nr7
        | E::BbSqueeze => "breakout",
        E::Rsi2Dip | E::IbsDip | E::Double7 => "mean reversion",
        E::TurnOfMonth => "seasonal",
        E::DualMom126 | E::DualMom252 | E::XsMom63 | E::XsMom126 | E::XsMom12x1 => "rotation",
        // Every round-22 entry returned above; anything newer is unmapped.
        _ => return None,
    })
}

/// Family-balanced shares of strategies by catalog id: 1 / (families) per family, split
/// evenly inside it. Sums to 1 (empty in, empty out).
pub fn family_shares(strategies: &[&str]) -> Vec<f64> {
    let fams: Vec<&str> = strategies.iter().map(|s| family(s)).collect();
    let mut distinct: Vec<&str> = fams.clone();
    distinct.sort_unstable();
    distinct.dedup();
    fams.iter()
        .map(|f| {
            let in_fam = fams.iter().filter(|g| *g == f).count();
            1.0 / (distinct.len() * in_fam) as f64
        })
        .collect()
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Blend {
    pub id: String,
    pub name: String,
    pub description: String,
    /// Each symbol walks the tree on its own; a buy's weight is split evenly across them.
    pub symbols: Vec<String>,
    pub nodes: Vec<Node>,
    #[ts(type = "number")]
    pub updated: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Node {
    If {
        id: String,
        cond: Cond,
        then: Vec<Node>,
        otherwise: Vec<Node>,
    },
    Prompt {
        id: String,
        text: String,
        children: Vec<Node>,
    },
    Action {
        id: String,
        act: Act,
        /// Buy: target weight 0..1 of the blend's capital (split across its symbols).
        weight: f64,
        note: String,
    },
    /// Split the capital across catalog strategies (the rest is cash). Like an action, the
    /// first one reached decides.
    Allocate {
        id: String,
        sleeves: Vec<SleeveSpec>,
        note: String,
        /// How the node's total is split among its strategies and how often it is traded back
        /// to target (absent = the fixed shares, moved only when the tree switches).
        #[serde(default)]
        #[ts(optional = nullable)]
        weighting: Option<Weighting>,
        /// Go to cash (or another ALLOCATE) after a drawdown (absent = off).
        #[serde(default)]
        #[ts(optional = nullable)]
        guard: Option<Guard>,
        /// Concentration caps per underlying symbol and per sector, applied after the
        /// weighting each time the split is set (absent = no caps).
        #[serde(default)]
        #[ts(optional = nullable)]
        caps: Option<Caps>,
        /// Leave this node only after the tree has picked a different split at this many
        /// closes in a row (0 or 1 = at the first close; absent = 0). Damps regime whipsaws.
        #[serde(default)]
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional = nullable)]
        confirm_days: Option<u32>,
        /// Leverage overlay on the split (absent = off; above 1x is lab-only, see [`Lever`]).
        #[serde(default)]
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional = nullable)]
        lever: Option<Lever>,
        /// Where the money of this node's strategies waits while one of them holds nothing
        /// (round 22; absent = in cash): it earns this strategy's return instead, as if that
        /// money were held in it, and pays the backtest's costs each time it moves in or out.
        /// Its `weight` is not used. Only a blend's single ALLOCATE may carry one.
        #[serde(default)]
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional = nullable)]
        idle: Option<Box<SleeveSpec>>,
        /// The split set by the strategies' own positions (round 23; absent = off): a
        /// concentrated pool or breadth timing ([`Members`]). Only a blend's single ALLOCATE
        /// may carry one, and not with `idle` or `lever`.
        #[serde(default)]
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional = nullable)]
        members: Option<Members>,
    },
}

/// How an ALLOCATE node splits its total (the sum of its shares; the rest stays cash) among
/// its strategies.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum WeightMode {
    /// The shares as written.
    #[default]
    Fixed,
    /// The total split evenly.
    Equal,
    /// In proportion to 1 / trailing volatility of each strategy's own equity.
    InverseVol,
    /// Each share times (1 + tilt x trailing return of the strategy's own equity), floored at 0
    /// and scaled back to the total; all cash when every strategy is floored.
    Momentum,
    /// The total split evenly across strategy families ([`family`]: trend, momentum, mean
    /// reversion, calls, ...), then within each family evenly (`tilt` 0) or tilted to the
    /// trailing return (`tilt` > 0, as `momentum` but inside the family; a family whose
    /// strategies are all floored keeps its part, split evenly). Every family always holds its
    /// equal part.
    Family,
    /// Correlation clusters: the strategies are clustered by the correlation of their own
    /// daily returns over the trailing `lookback` (average linkage on `sqrt((1 - rho) / 2)`,
    /// cut at an average correlation of [`cluster::CLUSTER_CORR`]); each cluster gets an equal
    /// risk budget (its share times the volatility of its own mix is the same for every
    /// cluster) and inverse-vol shares inside it ([`cluster::risk_budget`]). Ten near-copies of
    /// one rule then share one budget instead of taking ten shares. Read at the close it trades
    /// from closes up to it; too little history keeps the shares as written.
    Cluster,
}

/// How often an ALLOCATE's split is recomputed and traded back to target, besides when the
/// tree switches to it. A new period starts on the first close of a week, month or quarter.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Cadence {
    #[default]
    Never,
    Weekly,
    Monthly,
    Quarterly,
}

impl Cadence {
    /// Period key of a day number (days since 1970-01-01): equal keys share a period.
    pub fn period(self, day: i64) -> i64 {
        match self {
            Cadence::Never => 0,
            // 1970-01-01 was a Thursday; weeks start on Monday.
            Cadence::Weekly => (day + 3).div_euclid(7),
            Cadence::Monthly | Cadence::Quarterly => {
                let (y, m, _) = ind::civil_from_days(day);
                if self == Cadence::Monthly {
                    y * 12 + m as i64 - 1
                } else {
                    y * 4 + (m as i64 - 1) / 3
                }
            }
        }
    }
}

/// Most trailing days a weighting reads.
pub const MAX_LOOKBACK: u32 = 252;
/// Daily volatility floor for inverse-vol weights, so a strategy sitting in cash (near-zero
/// volatility) does not take the whole split.
pub const VOL_FLOOR: f64 = 0.001;
/// Widest no-trade band of a [`Weighting`] (50 points).
pub const MAX_BAND: f64 = 0.5;
/// Most closes an ALLOCATE's `confirm_days` may ask for (one year).
pub const MAX_CONFIRM_DAYS: u32 = 252;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Weighting {
    pub mode: WeightMode,
    /// Trailing trading days of each strategy's own equity read by inverse_vol and momentum.
    pub lookback: u32,
    pub rebalance: Cadence,
    /// Momentum only: how hard to lean on the trailing return (0 = the fixed shares).
    pub tilt: f64,
    /// No-trade band on the cadence's rebalances, 0..0.5: trade back to target only when some
    /// strategy's share is more than this far (as a share of the blend, 0.05 = 5 points) from
    /// its target. Absent or 0 = always trade back. Switches between nodes always trade.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub band: Option<f64>,
}

impl Default for Weighting {
    fn default() -> Self {
        Self {
            mode: WeightMode::Fixed,
            lookback: 63,
            rebalance: Cadence::Monthly,
            tilt: 2.0,
            band: None,
        }
    }
}

impl Weighting {
    pub fn check(&self) -> Result<(), String> {
        if !(2..=MAX_LOOKBACK).contains(&self.lookback) {
            return Err(format!("weighting lookbacks are 2 to {MAX_LOOKBACK} days"));
        }
        if !self.tilt.is_finite() || !(0.0..=10.0).contains(&self.tilt) {
            return Err("momentum tilt is 0 to 10".into());
        }
        if !(0.0..=MAX_BAND).contains(&self.band()) {
            return Err("a rebalance band is 0% to 50%".into());
        }
        Ok(())
    }

    /// The no-trade band (0 = none).
    pub fn band(&self) -> f64 {
        self.band.unwrap_or(0.0)
    }

    /// `inverse-vol over 63 days, rebalanced monthly`.
    pub fn text(&self) -> String {
        let how = match self.mode {
            WeightMode::Fixed => "fixed shares".to_string(),
            WeightMode::Equal => "equal shares".to_string(),
            WeightMode::InverseVol => format!("inverse-vol over {} days", self.lookback),
            WeightMode::Momentum => format!(
                "momentum tilt {} over {} days",
                fmt_num(self.tilt),
                self.lookback
            ),
            WeightMode::Family if self.tilt > 0.0 => format!(
                "equal per strategy family, momentum tilt {} over {} days within each",
                fmt_num(self.tilt),
                self.lookback
            ),
            WeightMode::Family => "equal per strategy family, equal within each".to_string(),
            WeightMode::Cluster => format!(
                "equal risk per correlation cluster (average correlation {} or more), inverse-vol within each, over {} days",
                fmt_num(cluster::CLUSTER_CORR),
                self.lookback
            ),
        };
        let when = match self.rebalance {
            Cadence::Never => "only when the tree switches",
            Cadence::Weekly => "rebalanced weekly",
            Cadence::Monthly => "rebalanced monthly",
            Cadence::Quarterly => "rebalanced quarterly",
        };
        if self.band() > 0.0 && self.rebalance != Cadence::Never {
            let pts = format!("{:.1}", self.band() * 100.0);
            format!(
                "{how}, {when} when a share is over {} points off",
                pts.trim_end_matches(".0")
            )
        } else {
            format!("{how}, {when}")
        }
    }

    /// True when the weighting does anything beyond the fixed shares moved on switches.
    pub fn is_dynamic(&self) -> bool {
        self.mode != WeightMode::Fixed || self.rebalance != Cadence::Never
    }
}

/// Drawdown guard of an ALLOCATE: while the tree holds this node, when the blend's equity falls
/// `max_drawdown` below its peak (since the node was entered or the guard last released), hold
/// `fallback` (another ALLOCATE's id; empty = cash) until the split it left, followed on paper,
/// is up `recover` from its low, or `cooldown_days` trading days have passed, whichever comes
/// first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Guard {
    /// 0..1, for example 0.15 = 15% below the peak.
    pub max_drawdown: f64,
    /// Rise of the left split (on paper) from its low since tripping, 0..5 (0 = no recovery
    /// rule).
    pub recover: f64,
    /// Trading days (0 = no cooldown).
    pub cooldown_days: u32,
    pub fallback: String,
}

impl Default for Guard {
    fn default() -> Self {
        Self {
            max_drawdown: 0.15,
            recover: 0.05,
            cooldown_days: 20,
            fallback: String::new(),
        }
    }
}

impl Guard {
    pub fn check(&self, own: &str, allocs: &[&str]) -> Result<(), String> {
        if !self.max_drawdown.is_finite() || !(0.01..=0.95).contains(&self.max_drawdown) {
            return Err("a drawdown guard trips between 1% and 95% below the peak".into());
        }
        if !self.recover.is_finite() || !(0.0..=5.0).contains(&self.recover) {
            return Err("a guard's recovery is 0% to 500%".into());
        }
        if self.cooldown_days > 2_520 {
            return Err("a guard's cooldown is at most 2520 trading days".into());
        }
        if self.recover <= 0.0 && self.cooldown_days == 0 {
            return Err(
                "a drawdown guard needs a way back: a recovery percent, a cooldown or both".into(),
            );
        }
        let f = self.fallback.trim();
        if !f.is_empty() && (f == own || !allocs.contains(&f)) {
            return Err(format!(
                "a guard's fallback is another ALLOCATE of this blend (`{f}` is not)"
            ));
        }
        Ok(())
    }

    /// `guard: below 15% drawdown hold cash until up 5% or 20 days`.
    pub fn text(&self) -> String {
        let to = if self.fallback.trim().is_empty() {
            "cash".to_string()
        } else {
            format!("ALLOCATE `{}`", self.fallback.trim())
        };
        let mut back = Vec::new();
        if self.recover > 0.0 {
            back.push(format!(
                "its strategies are up {:.0}% from their low",
                self.recover * 100.0
            ));
        }
        if self.cooldown_days > 0 {
            back.push(format!("{} trading days", self.cooldown_days));
        }
        format!(
            "guard: {:.0}% below the peak, hold {to} until {}",
            self.max_drawdown * 100.0,
            back.join(" or ")
        )
    }
}

/// Most leverage a [`Lever`] may take: the multiple of the 2x index funds (QLD, SSO). The
/// paper broker refuses margin (`bm-risk`: cash after an order must stay at or above 0), so
/// leverage above 1 is only reachable by holding a strategy's index exposure through a 2x fund
/// in place of shares; it is modelled here as borrowing at the cash yield plus
/// [`Lever::borrow_spread`]. A blend asking for more than 1 does not validate in the app.
pub const MAX_LEVER: f64 = 2.0;

/// Leverage overlay of an ALLOCATE (round 19): the node's split, as its weighting sets it, is
/// scaled by a multiple `L` in `0..=max`. With `target_vol` > 0, `L` = `target_vol` / the
/// annualised volatility of the unscaled split's daily returns over the trailing `lookback`
/// closes (the same weights applied to each strategy's own returns, the rest at the cash
/// yield), capped at `max` and rounded down to 0.05 (1 while there are under `lookback` / 2
/// returns); with `target_vol` 0, `L` = `max` throughout. The brake: when the blend's equity
/// is `brake_dd` (> 0) or more under its running peak, `L` is held at most `brake_to` for
/// `cooldown_days` closes, then the peak restarts from that close. `L` is read at a close from
/// bars up to that close and traded at it, like every split. It is recomputed whenever the
/// node sets its split, and at the first close of each week, when it trades if the blend's
/// gross exposure is more than `band` from the wanted one; a brake trip or release trades at
/// once. Money borrowed (a negative cash balance) pays the cash yield plus `borrow_spread` a
/// year. Absent = off (the old behavior).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Lever {
    /// Annualised volatility the split is scaled to (0.25 = 25%); 0 = hold `max` throughout.
    pub target_vol: f64,
    /// Highest multiple, 0..=[`MAX_LEVER`]; above 1 is lab-only (see [`MAX_LEVER`]).
    pub max: f64,
    /// Trailing closes of the volatility estimate.
    pub lookback: u32,
    /// Brake at this drawdown of the blend's equity from its peak (0 = no brake).
    pub brake_dd: f64,
    /// Most leverage while braked (1 = unlevered, 0 = cash).
    pub brake_to: f64,
    /// Closes the brake holds.
    pub cooldown_days: u32,
    /// Yearly cost over the cash yield on money borrowed (leveraged-fund fees and financing).
    pub borrow_spread: f64,
    /// Gross-exposure gap that makes a weekly check trade (0.1 = 10 points of equity).
    pub band: f64,
    /// Kelly cap (absent = off): the fraction of the Kelly exposure `S / vol` allowed, for the
    /// blend and for each strategy ([`DEFAULT_KELLY`] when turned on). `S` is the Sharpe over
    /// cash of the daily returns over the trailing [`KELLY_LOOKBACK`] closes, shrunk toward 0 by
    /// the days it traded, `S x d / (d + `[`KELLY_SHRINK_DAYS`]`)`; `vol` is their annualised
    /// volatility over the trailing `lookback`. Each strategy's share is held to at most
    /// `kelly x S / vol` of its own returns, then the multiple `L` to at most `kelly x S / vol`
    /// of the capped split's returns (rounded down to 0.05). A negative `S` caps at 0 (cash).
    /// Nothing is capped while there are under [`KELLY_MIN_DAYS`] returns. Strategies on very
    /// volatile names stay small: their volatility is in the denominator.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub kelly: Option<f64>,
}

/// Kelly fraction a [`Lever`]'s Kelly cap takes when turned on: half Kelly, about 75% of full
/// Kelly's growth with far shallower drawdowns (MacLean, Thorp and Ziemba).
pub const DEFAULT_KELLY: f64 = 0.5;
/// Trailing closes of the Sharpe a Kelly cap reads (a year; a shorter Sharpe is mostly noise).
pub const KELLY_LOOKBACK: usize = 252;
/// Shrink of a Kelly cap's Sharpe toward 0: `S x d / (d + KELLY_SHRINK_DAYS)`, `d` the days the
/// series moved off cash (the lab's rounds 24-25 shrink).
pub const KELLY_SHRINK_DAYS: f64 = 20.0;
/// Fewest trailing returns before a Kelly cap applies.
pub const KELLY_MIN_DAYS: usize = 20;

impl Default for Lever {
    fn default() -> Self {
        Self {
            target_vol: 0.0,
            max: 1.0,
            lookback: 63,
            brake_dd: 0.0,
            brake_to: 1.0,
            cooldown_days: 63,
            borrow_spread: 0.01,
            band: 0.1,
            kelly: None,
        }
    }
}

impl Lever {
    /// Ranges only; [`Blend::validate`] also refuses `max` above 1 (margin).
    pub fn check(&self) -> Result<(), String> {
        let within = |x: f64, lo: f64, hi: f64| x.is_finite() && (lo..=hi).contains(&x);
        if !within(self.target_vol, 0.0, 2.0) {
            return Err("a leverage overlay's target volatility is 0% to 200%".into());
        }
        if !within(self.max, 0.0, MAX_LEVER) {
            return Err(format!("leverage is 0 to {MAX_LEVER}"));
        }
        if !(5..=MAX_LOOKBACK).contains(&self.lookback) {
            return Err(format!(
                "a leverage overlay's lookback is 5 to {MAX_LOOKBACK} days"
            ));
        }
        if !within(self.brake_dd, 0.0, 0.95) || !within(self.brake_to, 0.0, MAX_LEVER) {
            return Err("a leverage brake trips at 0% to 95% and holds 0 to 2x".into());
        }
        if self.cooldown_days > 2_520 || (self.brake_dd > 0.0 && self.cooldown_days == 0) {
            return Err("a leverage brake holds 1 to 2520 trading days".into());
        }
        if !within(self.borrow_spread, 0.0, 0.2) || !within(self.band, 0.0, 1.0) {
            return Err("a borrow spread is 0% to 20% and a band 0 to 1".into());
        }
        if self.kelly.is_some_and(|k| !within(k, 0.05, 1.0)) {
            return Err("a Kelly cap takes 5% to 100% of the Kelly exposure".into());
        }
        Ok(())
    }

    /// `leverage: vol target 25% up to 2x, brake to 1x at 20% below the peak for 63 days`.
    pub fn text(&self) -> String {
        let fmt_num = |x: f64| {
            let s = format!("{x:.2}");
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        };
        let mut s = if self.target_vol > 0.0 {
            format!(
                "leverage: vol target {:.0}% up to {}x",
                self.target_vol * 100.0,
                fmt_num(self.max)
            )
        } else {
            format!("leverage: {}x", fmt_num(self.max))
        };
        if self.brake_dd > 0.0 {
            s.push_str(&format!(
                ", brake to {}x at {:.0}% below the peak for {} days",
                fmt_num(self.brake_to),
                self.brake_dd * 100.0,
                self.cooldown_days
            ));
        }
        if let Some(k) = self.kelly {
            s.push_str(&format!(
                ", Kelly cap at {}x of shrunk Sharpe over volatility for the blend and each strategy",
                fmt_num(k)
            ));
        }
        s
    }
}

/// Highest [`Members::Concentrate`] cap: a strategy holds at most this many times its own share.
pub const MAX_CONCENTRATE: f64 = 10.0;

/// An ALLOCATE's split set by its strategies' own positions (round 23). At each close it reads
/// which strategies hold a position for the next bar: those holding one after the orders sent
/// at that close, which the engine fills at the next open (`alloc::held` of the next bar). It
/// applies on top of the node's weighting and caps; the money moves at that close and pays the
/// backtest's cost on every dollar moved. Gross exposure never exceeds the node's total (at
/// most 100%), so no margin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Members {
    /// Concentrated pool: the shares of the node's strategies that hold nothing go pro rata
    /// (to their shares) to those that hold a position, each held to at most `cap` times its
    /// own share; what no strategy can take, and everything while none holds a position, is
    /// cash.
    Concentrate { cap: f64 },
    /// Breadth timing: the node's strategies are held at their full shares while at least
    /// `full_at` of the `signals` strategies hold a position, at half while at least
    /// `half_at` do, else not at all (cash). A level is left downwards only once breadth is
    /// `band` below that level's threshold (hysteresis against whipsaws); it is raised at the
    /// first close breadth reaches a higher threshold. The signals run for their positions
    /// only and hold no money.
    Breadth {
        signals: Vec<SleeveSpec>,
        full_at: f64,
        half_at: f64,
        band: f64,
    },
}

impl Members {
    /// Ranges; the signal strategies are checked (and normalised) by [`Blend::validate`].
    pub fn check(&self) -> Result<(), String> {
        let within = |x: f64, lo: f64, hi: f64| x.is_finite() && (lo..=hi).contains(&x);
        match self {
            Members::Concentrate { cap } => {
                if !within(*cap, 1.0, MAX_CONCENTRATE) {
                    return Err(format!(
                        "a concentrated pool holds each strategy at 1 to {MAX_CONCENTRATE} times its share"
                    ));
                }
            }
            Members::Breadth {
                signals,
                full_at,
                half_at,
                band,
            } => {
                if signals.is_empty() || signals.len() > MAX_POOL_SLEEVES {
                    return Err(format!(
                        "breadth timing reads 1 to {MAX_POOL_SLEEVES} strategies"
                    ));
                }
                if !within(*half_at, 0.01, 1.0) || !within(*full_at, *half_at, 1.0) {
                    return Err(
                        "breadth thresholds: the half one above 0%, the full one from it to 100%"
                            .into(),
                    );
                }
                if !within(*band, 0.0, 0.5) || *band >= *half_at {
                    return Err("a breadth band is 0% to 50% and below the half threshold".into());
                }
            }
        }
        Ok(())
    }

    /// The signal strategies of a breadth rule (none for a concentrated pool).
    pub fn signals(&self) -> &[SleeveSpec] {
        match self {
            Members::Breadth { signals, .. } => signals,
            Members::Concentrate { .. } => &[],
        }
    }

    /// One line for the prompt and the backtest notes.
    pub fn text(&self) -> String {
        match self {
            Members::Concentrate { cap } => format!(
                "money a strategy leaves idle goes pro rata to the strategies holding a position, each at most {cap}x its share; all cash while none holds one"
            ),
            Members::Breadth {
                signals,
                full_at,
                half_at,
                band,
            } => format!(
                "held in full while {:.0}% or more of {} strategies hold a position, at half from {:.0}%, else cash; a level is left only {:.0} points under its threshold",
                full_at * 100.0,
                signals.len(),
                half_at * 100.0,
                band * 100.0
            ),
        }
    }
}

impl Node {
    pub fn id(&self) -> &str {
        match self {
            Node::If { id, .. }
            | Node::Prompt { id, .. }
            | Node::Action { id, .. }
            | Node::Allocate { id, .. } => id,
        }
    }
}

/// One bucket of an allocating blend: a catalog strategy, its symbols and parameters, and
/// its share of the blend's capital.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct SleeveSpec {
    /// Catalog id (`covered_call`, `levered_trend`, ...).
    pub strategy: String,
    /// Empty = the strategy's default symbols.
    pub symbols: Vec<String>,
    /// Overrides of the strategy's parameter defaults.
    #[ts(type = "Record<string, number>")]
    pub params: BTreeMap<String, f64>,
    /// Share of the blend's capital, 0..1.
    pub weight: f64,
}

impl SleeveSpec {
    pub fn new(strategy: &str, symbols: &[&str], params: &[(&str, f64)], weight: f64) -> Self {
        Self {
            strategy: strategy.into(),
            symbols: symbols.iter().map(|s| s.to_string()).collect(),
            params: params.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
            weight,
        }
    }

    /// Identity of the strategy run (weight excluded): equal keys run the same backtest.
    pub fn key(&self) -> String {
        let params: Vec<String> = self
            .params
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        format!(
            "{}|{}|{}",
            self.strategy,
            self.symbols.join(","),
            params.join(";")
        )
    }

    /// `covered_call on QQQ (delta=0.3)`.
    pub fn label(&self) -> String {
        let mut s = self.strategy.clone();
        if !self.symbols.is_empty() {
            let shown: Vec<&str> = self.symbols.iter().take(4).map(String::as_str).collect();
            s.push_str(&format!(" on {}", shown.join(",")));
            if self.symbols.len() > 4 {
                s.push_str(&format!(" +{}", self.symbols.len() - 4));
            }
        }
        if !self.params.is_empty() {
            let p: Vec<String> = self
                .params
                .iter()
                .map(|(k, v)| format!("{k}={}", fmt_num(*v)))
                .collect();
            s.push_str(&format!(" ({})", p.join(", ")));
        }
        s
    }

    /// The backtest request for this sleeve, on `base`'s dates and costs.
    pub fn request(&self, base: &BacktestRequest) -> BacktestRequest {
        BacktestRequest {
            strategy: self.strategy.clone(),
            symbols: self.symbols.clone(),
            params: self.params.iter().map(|(k, v)| (k.clone(), *v)).collect(),
            ..base.clone()
        }
    }

    /// Catalog info, after checking the id, parameters and symbol count.
    pub fn check(&mut self) -> Result<StrategyInfo, String> {
        let params: HashMap<String, f64> =
            self.params.iter().map(|(k, v)| (k.clone(), *v)).collect();
        let (info, _) = bm_backtest::strategy(&self.strategy, &params)
            .map_err(|e| format!("{}: {e}", self.strategy))?;
        let mut syms: Vec<String> = Vec::new();
        for s in &self.symbols {
            let s = s.trim().to_uppercase();
            if !is_symbol(&s) {
                return Err(format!("`{s}` is not a symbol"));
            }
            if !syms.contains(&s) {
                syms.push(s);
            }
        }
        if !syms.is_empty()
            && (syms.len() < info.min_symbols as usize || syms.len() > info.max_symbols as usize)
        {
            return Err(format!(
                "{} trades {} to {} symbols",
                info.name, info.min_symbols, info.max_symbols
            ));
        }
        self.symbols = syms;
        if !self.weight.is_finite() || self.weight <= 0.0 || self.weight > 1.0 {
            return Err("each strategy's share is above 0% and at most 100%".into());
        }
        Ok(info)
    }
}

fn is_symbol(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 12
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "^.-=".contains(c))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Act {
    Buy,
    Sell,
    Hold,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Cond {
    pub left: Operand,
    pub op: Op,
    pub right: Operand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    Gt,
    Lt,
    CrossAbove,
    CrossBelow,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Operand {
    pub src: Src,
    /// Lookback in bars (ignored by price, VIX and value).
    pub period: u32,
    /// The constant for `value`.
    pub value: f64,
}

impl Default for Operand {
    fn default() -> Self {
        Self {
            src: Src::Price,
            period: 20,
            value: 0.0,
        }
    }
}

/// What an operand reads. Returns and ATR are percentages.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Src {
    #[default]
    Price,
    Sma,
    Ema,
    Rsi,
    /// Percent change over `period` bars.
    Ret,
    /// Highest close of the last `period` bars.
    High,
    /// Lowest close of the last `period` bars.
    Low,
    /// ATR(period) as a percent of the close.
    Atr,
    Vix,
    Value,
    /// `^VIX / ^VIX3M` (below 1 = calm contango).
    VixTerm,
    /// HYG / IEF against its own `period`-day average, % (above 0 = credit risk on).
    Credit,
    /// `^TNX - ^IRX`, percentage points (below 0 = inverted).
    Curve,
    /// RSP / SPY against its own `period`-day average, % (above 0 = broad participation).
    Breadth,
    /// (close - SMA(period)) / ATR(14).
    TrendAtr,
    /// Percentile (0..100) of the `period`-day realized volatility over the last 252 days.
    VolPct,
    /// Percent below the highest close of the last `period` bars.
    Drawdown,
    /// Count (0..4) of risk-on signals: price above SMA(period), VIX below VIX3M, credit and
    /// breadth above their 50-day averages.
    RiskScore,
}

/// Daily series up to (and including) the bar being decided.
#[derive(Clone, Copy, Default)]
pub struct Inputs<'a> {
    pub high: &'a [f64],
    pub low: &'a [f64],
    pub close: &'a [f64],
    /// VIX closes aligned to the same bars; may be empty.
    pub vix: &'a [f64],
    /// Extra series for market-condition operands, each aligned index for index to `close`
    /// (see [`signals::aux_for`]); `None` = none supplied.
    pub aux: Option<&'a Aux>,
}

impl Inputs<'_> {
    /// The inputs as of `back` bars ago.
    fn back(&self, back: usize) -> Option<Inputs<'_>> {
        let n = self.close.len().checked_sub(back)?;
        let v = self.vix.len().saturating_sub(back);
        (n > 0).then(|| Inputs {
            high: &self.high[..n.min(self.high.len())],
            low: &self.low[..n.min(self.low.len())],
            close: &self.close[..n],
            vix: &self.vix[..v],
            aux: self.aux,
        })
    }
}

impl Operand {
    pub fn eval(&self, x: &Inputs) -> Option<f64> {
        let n = self.period.max(1) as usize;
        let c = x.close;
        let v = match self.src {
            Src::Price => c.last().copied(),
            Src::Sma => ind::sma(c, n),
            Src::Ema => (c.len() >= n).then(|| ind::ema_series(c, n).last().copied())?,
            Src::Rsi => ind::rsi(c, n),
            Src::Ret => {
                let last = *c.last()?;
                let base = *c.get(c.len().checked_sub(n + 1)?)?;
                (base > 0.0).then(|| (last / base - 1.0) * 100.0)
            }
            Src::High => ind::highest(c, n),
            Src::Low => ind::lowest(c, n),
            Src::Atr => {
                let a = ind::atr(x.high, x.low, c, n)?;
                c.last().filter(|p| **p > 0.0).map(|p| a / p * 100.0)
            }
            Src::Vix => x.vix.last().copied(),
            Src::Value => Some(self.value),
            s => signals::eval(s, n, x),
        };
        v.filter(|v| v.is_finite())
    }

    pub fn label(&self) -> String {
        let p = self.period;
        match self.src {
            Src::Price => "price".into(),
            Src::Sma => format!("SMA({p})"),
            Src::Ema => format!("EMA({p})"),
            Src::Rsi => format!("RSI({p})"),
            Src::Ret => format!("{p}-day return %"),
            Src::High => format!("{p}-day high"),
            Src::Low => format!("{p}-day low"),
            Src::Atr => format!("ATR({p}) %"),
            Src::Vix => "VIX".into(),
            Src::Value => fmt_num(self.value),
            Src::VixTerm => "VIX / VIX3M".into(),
            Src::Credit => format!("credit HYG/IEF vs its {p}-day average %"),
            Src::Curve => "yield curve 10y - 3m (pts)".into(),
            Src::Breadth => format!("breadth RSP/SPY vs its {p}-day average %"),
            Src::TrendAtr => format!("distance from SMA({p}) in ATRs"),
            Src::VolPct => format!("{p}-day realized vol percentile"),
            Src::Drawdown => format!("drawdown from the {p}-day high %"),
            Src::RiskScore => format!("risk-on score (0-4, trend SMA({p}))"),
        }
    }
}

impl Op {
    fn label(self) -> &'static str {
        match self {
            Op::Gt => ">",
            Op::Lt => "<",
            Op::CrossAbove => "crosses above",
            Op::CrossBelow => "crosses below",
        }
    }
}

impl Cond {
    pub fn label(&self) -> String {
        format!(
            "{} {} {}",
            self.left.label(),
            self.op.label(),
            self.right.label()
        )
    }

    /// The fact line of a condition that could not be read: which symbols had no data, or not
    /// enough history.
    pub fn no_data(&self, x: &Inputs) -> String {
        let mut miss: Vec<&str> = Vec::new();
        for o in [&self.left, &self.right] {
            for s in x.missing(o.src) {
                if !miss.contains(&s) {
                    miss.push(s);
                }
            }
        }
        if miss.is_empty() {
            format!("{}: not enough history (no)", self.label())
        } else {
            format!(
                "{}: no {} data at this close, so the condition is false (no)",
                self.label(),
                miss.join(" / ")
            )
        }
    }

    /// `None` when there is not enough history (or data) to decide.
    pub fn eval(&self, x: &Inputs) -> Option<(bool, String)> {
        let (l, r) = (self.left.eval(x)?, self.right.eval(x)?);
        let now = match self.op {
            Op::Gt | Op::CrossAbove => l > r,
            Op::Lt | Op::CrossBelow => l < r,
        };
        let yes = match self.op {
            Op::Gt | Op::Lt => now,
            Op::CrossAbove | Op::CrossBelow => {
                let p = x.back(1)?;
                let (pl, pr) = (self.left.eval(&p)?, self.right.eval(&p)?);
                let before = if self.op == Op::CrossAbove {
                    pl > pr
                } else {
                    pl < pr
                };
                now && !before
            }
        };
        let side = |o: &Operand, v: f64| match o.src {
            Src::Value => fmt_num(v),
            Src::RiskScore => format!(
                "{} = {} ({})",
                o.label(),
                v,
                signals::score_detail(x, o.period.max(1) as usize)
            ),
            _ => format!("{} = {}", o.label(), fmt_num(v)),
        };
        let fact = format!(
            "{} {} {}: {}",
            side(&self.left, l),
            self.op.label(),
            side(&self.right, r),
            if yes { "yes" } else { "no" }
        );
        Some((yes, fact))
    }
}

fn fmt_num(v: f64) -> String {
    if v.abs() >= 100.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    }
}

/// Where one walk of the tree went.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Trace {
    pub symbol: String,
    /// Node ids visited, in order.
    pub path: Vec<String>,
    /// The action node reached, if any.
    pub action: Option<String>,
    pub act: Option<Act>,
    /// Target weight of this symbol (the buy weight split across the blend's symbols).
    pub target: Option<f64>,
    /// Prompt texts on the path, for the agent.
    pub prompts: Vec<String>,
    /// One line per condition tested.
    pub facts: Vec<String>,
    /// The split an `allocate` node reached sets (allocating blends).
    #[serde(default)]
    pub alloc: Option<Vec<SleeveSpec>>,
}

/// Walk `nodes` for one symbol. `split` is the number of symbols sharing the blend.
pub fn evaluate(nodes: &[Node], x: &Inputs, split: usize) -> Trace {
    let mut t = Trace::default();
    walk(nodes, x, &mut t);
    if let Some(Act::Buy) = t.act {
        let w = find(nodes, t.action.as_deref().unwrap_or_default())
            .and_then(|n| match n {
                Node::Action { weight, .. } => Some(*weight),
                _ => None,
            })
            .unwrap_or(0.0);
        t.target = Some(w.clamp(0.0, 1.0) / split.max(1) as f64);
    } else if let Some(Act::Sell) = t.act {
        t.target = Some(0.0);
    }
    t
}

/// True once an action was reached.
fn walk(nodes: &[Node], x: &Inputs, t: &mut Trace) -> bool {
    for n in nodes {
        t.path.push(n.id().to_string());
        let done = match n {
            Node::If {
                cond,
                then,
                otherwise,
                ..
            } => match cond.eval(x) {
                Some((yes, fact)) => {
                    t.facts.push(fact);
                    walk(if yes { then } else { otherwise }, x, t)
                }
                None => {
                    t.facts.push(cond.no_data(x));
                    walk(otherwise, x, t)
                }
            },
            Node::Prompt { text, children, .. } => {
                t.prompts.push(text.clone());
                walk(children, x, t)
            }
            Node::Action { id, act, .. } => {
                t.action = Some(id.clone());
                t.act = Some(*act);
                true
            }
            Node::Allocate { id, sleeves, .. } => {
                t.action = Some(id.clone());
                t.alloc = Some(sleeves.clone());
                true
            }
        };
        if done {
            return true;
        }
    }
    false
}

fn find<'a>(nodes: &'a [Node], id: &str) -> Option<&'a Node> {
    nodes.iter().find_map(|n| {
        if n.id() == id {
            return Some(n);
        }
        match n {
            Node::If {
                then, otherwise, ..
            } => find(then, id).or_else(|| find(otherwise, id)),
            Node::Prompt { children, .. } => find(children, id),
            Node::Action { .. } | Node::Allocate { .. } => None,
        }
    })
}

/// Every node, depth first.
fn each<'a>(nodes: &'a [Node], out: &mut Vec<&'a Node>) {
    for n in nodes {
        out.push(n);
        match n {
            Node::If {
                then, otherwise, ..
            } => {
                each(then, out);
                each(otherwise, out);
            }
            Node::Prompt { children, .. } => each(children, out),
            Node::Action { .. } | Node::Allocate { .. } => {}
        }
    }
}

fn uses_vix(nodes: &[Node]) -> bool {
    nodes.iter().any(|n| match n {
        Node::If {
            cond,
            then,
            otherwise,
            ..
        } => {
            cond.left.src == Src::Vix
                || cond.right.src == Src::Vix
                || uses_vix(then)
                || uses_vix(otherwise)
        }
        Node::Prompt { children, .. } => uses_vix(children),
        Node::Action { .. } | Node::Allocate { .. } => false,
    })
}

/// Every operand source the conditions read, in order of first use.
fn srcs(nodes: &[Node], out: &mut Vec<Src>) {
    for n in nodes {
        match n {
            Node::If {
                cond,
                then,
                otherwise,
                ..
            } => {
                for s in [cond.left.src, cond.right.src] {
                    if !out.contains(&s) {
                        out.push(s);
                    }
                }
                srcs(then, out);
                srcs(otherwise, out);
            }
            Node::Prompt { children, .. } => srcs(children, out),
            Node::Action { .. } | Node::Allocate { .. } => {}
        }
    }
}

fn has_prompt(nodes: &[Node]) -> bool {
    nodes.iter().any(|n| match n {
        Node::If {
            then, otherwise, ..
        } => has_prompt(then) || has_prompt(otherwise),
        Node::Prompt { .. } => true,
        Node::Action { .. } | Node::Allocate { .. } => false,
    })
}

impl Blend {
    pub fn uses_vix(&self) -> bool {
        uses_vix(&self.nodes)
    }

    /// Operand sources the conditions read.
    pub fn sources(&self) -> Vec<Src> {
        let mut v = Vec::new();
        srcs(&self.nodes, &mut v);
        v
    }

    /// Extra series the market-condition operands read (`^VIX3M`, `HYG`, ...), loaded as
    /// optional data: a missing one makes its conditions false.
    pub fn signal_symbols(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for s in self.sources() {
            for x in s.needs() {
                if !out.iter().any(|o| o == x) {
                    out.push(x.to_string());
                }
            }
        }
        out
    }

    /// One line per market-condition operand used: what it reads.
    /// `credit HYG/IEF vs its 50-day average % reads HYG, IEF`.
    pub fn signal_needs(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        let mut ops: Vec<&Operand> = Vec::new();
        for n in self.all_nodes() {
            if let Node::If { cond, .. } = n {
                ops.push(&cond.left);
                ops.push(&cond.right);
            }
        }
        for o in ops {
            let needs = o.src.needs();
            if needs.is_empty() || !seen.insert(o.label()) {
                continue;
            }
            out.push(format!("{} reads {}", o.label(), needs.join(", ")));
        }
        out
    }

    fn all_nodes(&self) -> Vec<&Node> {
        let mut v = Vec::new();
        each(&self.nodes, &mut v);
        v
    }

    /// True when the blend splits its capital across strategies (`allocate` nodes).
    pub fn is_allocator(&self) -> bool {
        self.all_nodes()
            .iter()
            .any(|n| matches!(n, Node::Allocate { .. }))
    }

    /// Distinct strategy runs across every `allocate` node (weight of the first seen).
    pub fn sleeves(&self) -> Vec<SleeveSpec> {
        let mut out: Vec<SleeveSpec> = Vec::new();
        for n in self.all_nodes() {
            if let Node::Allocate {
                sleeves,
                idle,
                members,
                ..
            } = n
            {
                let signals = members.as_ref().map_or(&[][..], Members::signals);
                for s in sleeves.iter().chain(idle.as_deref()).chain(signals) {
                    if !out.iter().any(|o| o.key() == s.key()) {
                        out.push(s.clone());
                    }
                }
            }
        }
        out
    }

    /// Symbols a backtest needs: `(required, optional)`. Required are the blend's symbols and
    /// each sleeve's traded symbols; optional are index series (`^VIX`, `^IRX`, `^VIX3M`).
    pub fn data_symbols(&self) -> (Vec<String>, Vec<String>) {
        let mut req: Vec<String> = self.symbols.clone();
        let mut opt: Vec<String> = Vec::new();
        if self.uses_vix() {
            opt.push("^VIX".into());
        }
        opt.extend(self.signal_symbols());
        for s in self.sleeves() {
            if let Ok((info, _)) = bm_backtest::strategy(
                &s.strategy,
                &s.params.iter().map(|(k, v)| (k.clone(), *v)).collect(),
            ) {
                let syms = if s.symbols.is_empty() {
                    info.required_symbols.clone()
                } else {
                    s.symbols.clone()
                };
                req.extend(syms);
                opt.extend(info.optional_symbols);
            }
        }
        let mut seen = HashSet::new();
        req.retain(|s| seen.insert(s.clone()));
        opt.retain(|s| seen.insert(s.clone()));
        (req, opt)
    }

    /// True when an ALLOCATE re-weights its strategies over time, has a drawdown guard,
    /// concentration caps, a switch confirmation or a strategy for idle money (each strategy's
    /// current position then moves money): its current split then depends on the
    /// strategies' recent equity (or the caps, or past walks), not just today's walk.
    pub fn is_dynamic(&self) -> bool {
        self.all_nodes().iter().any(|n| {
            matches!(n, Node::Allocate { weighting, guard, caps, confirm_days, lever, idle, members, .. }
                if guard.is_some()
                    || lever.is_some()
                    || idle.is_some()
                    || members.is_some()
                    || confirm_days.is_some_and(|d| d > 1)
                    || caps.is_some_and(|c| c.is_on())
                    || weighting.as_ref().is_some_and(Weighting::is_dynamic))
        })
    }

    /// The first ALLOCATE's split set by the strategies' positions (round 23), if any.
    pub fn members_rule(&self) -> Option<&Members> {
        self.all_nodes().into_iter().find_map(|n| match n {
            Node::Allocate {
                members: Some(m), ..
            } => Some(m),
            _ => None,
        })
    }

    /// True when any sleeve trades puts.
    pub fn uses_puts(&self) -> bool {
        self.sleeves().iter().any(|s| uses_puts(&s.strategy))
    }

    /// Check names, symbols, ids, sizes and numbers. Trims the name and symbols.
    pub fn validate(&mut self) -> Result<(), String> {
        self.name = self.name.trim().to_string();
        if self.name.is_empty() || self.name.chars().count() > 60 {
            return Err("a blend needs a name of 1 to 60 characters".into());
        }
        if self.description.chars().count() > 500 {
            return Err("description must be at most 500 characters".into());
        }
        let mut syms: Vec<String> = Vec::new();
        for s in &self.symbols {
            let s = s.trim().to_uppercase();
            if !is_symbol(&s) {
                return Err(format!("`{s}` is not a symbol"));
            }
            if !syms.contains(&s) {
                syms.push(s);
            }
        }
        if syms.is_empty() || syms.len() > MAX_SYMBOLS {
            return Err(format!("a blend trades 1 to {MAX_SYMBOLS} symbols"));
        }
        self.symbols = syms;
        let mut ids = HashSet::new();
        let mut count = 0;
        check(&self.nodes, 1, &mut ids, &mut count)?;
        check_sleeves(&mut self.nodes)?;
        if count == 0 {
            return Err("add at least one node".into());
        }
        if self.is_allocator() {
            if self.symbols.len() != 1 {
                return Err(
                    "an allocating blend reads its conditions on one regime symbol (for example SPY)"
                        .into(),
                );
            }
            if self
                .all_nodes()
                .iter()
                .any(|n| matches!(n, Node::Action { act: Act::Buy, .. }))
            {
                return Err("an allocating blend uses ALLOCATE, SELL (all cash) and HOLD; BUY belongs to per-symbol blends".into());
            }
            let sleeves = self.sleeves();
            if sleeves.len() > max_sleeves(&sleeves) {
                return Err(format!(
                    "an allocating blend holds at most {MAX_SLEEVES} different strategies ({MAX_POOL_SLEEVES} when all but at most {MAX_POOL_EXTRA} are generated rules)"
                ));
            }
            let idles = self
                .all_nodes()
                .iter()
                .filter(|n| matches!(n, Node::Allocate { idle: Some(_), .. }))
                .count();
            let allocs_n = self
                .all_nodes()
                .iter()
                .filter(|n| matches!(n, Node::Allocate { .. }))
                .count();
            if idles > 0 && allocs_n > 1 {
                return Err("a strategy for idle money goes on a blend's only ALLOCATE".into());
            }
            for n in self.all_nodes() {
                if let Node::Allocate {
                    members: Some(m),
                    idle,
                    lever,
                    ..
                } = n
                {
                    if allocs_n > 1 {
                        return Err(
                            "a split set by the strategies' positions goes on a blend's only ALLOCATE"
                                .into(),
                        );
                    }
                    if idle.is_some() || lever.is_some() {
                        return Err("a split set by the strategies' positions takes no idle-money strategy and no leverage".into());
                    }
                    m.check()?;
                }
            }
            let nodes = self.all_nodes();
            let allocs: Vec<&str> = nodes
                .iter()
                .filter(|n| matches!(n, Node::Allocate { .. }))
                .map(|n| n.id())
                .collect();
            for n in &nodes {
                if let Node::Allocate {
                    id,
                    weighting,
                    guard,
                    caps,
                    confirm_days,
                    lever,
                    ..
                } = n
                {
                    if let Some(l) = lever {
                        l.check()?;
                        if l.max > 1.0 || l.brake_to > 1.0 {
                            return Err("leverage above 1x needs margin, which the paper broker refuses (no margin): it runs in the lab only".into());
                        }
                    }
                    if confirm_days.is_some_and(|d| d > MAX_CONFIRM_DAYS) {
                        return Err(format!(
                            "a switch confirmation is at most {MAX_CONFIRM_DAYS} closes"
                        ));
                    }
                    if let Some(w) = weighting {
                        w.check()?;
                    }
                    if let Some(g) = guard {
                        g.check(id, &allocs)?;
                    }
                    if let Some(c) = caps {
                        c.check()?;
                    }
                }
            }
        }
        Ok(())
    }
}

fn check(
    nodes: &[Node],
    depth: usize,
    ids: &mut HashSet<String>,
    count: &mut usize,
) -> Result<(), String> {
    if depth > MAX_DEPTH && !nodes.is_empty() {
        return Err(format!("branches may nest at most {MAX_DEPTH} deep"));
    }
    for n in nodes {
        *count += 1;
        if *count > MAX_NODES {
            return Err(format!("a blend has at most {MAX_NODES} nodes"));
        }
        let id = n.id();
        if id.is_empty() || id.len() > 40 || !ids.insert(id.to_string()) {
            return Err(format!("node id `{id}` is empty, too long or repeated"));
        }
        match n {
            Node::If {
                cond,
                then,
                otherwise,
                ..
            } => {
                for o in [&cond.left, &cond.right] {
                    if o.period == 0 || o.period > MAX_PERIOD {
                        return Err(format!("lookbacks are 1 to {MAX_PERIOD} bars"));
                    }
                    if !o.value.is_finite() {
                        return Err("values must be numbers".into());
                    }
                    let min = match o.src {
                        Src::Credit | Src::Breadth | Src::VolPct | Src::Drawdown => 2,
                        Src::TrendAtr | Src::RiskScore => 2,
                        _ => 1,
                    };
                    if o.period < min && o.src.has_period() {
                        let needs = o.src.needs();
                        return Err(format!(
                            "{} needs a lookback of at least {min} bars{}",
                            o.label(),
                            if needs.is_empty() {
                                String::new()
                            } else {
                                format!(" (it reads {})", needs.join(", "))
                            }
                        ));
                    }
                }
                check(then, depth + 1, ids, count)?;
                check(otherwise, depth + 1, ids, count)?;
            }
            Node::Prompt { text, children, .. } => {
                if text.trim().is_empty() || text.chars().count() > MAX_PROMPT {
                    return Err(format!("prompts are 1 to {MAX_PROMPT} characters"));
                }
                check(children, depth + 1, ids, count)?;
            }
            Node::Action { weight, note, .. } => {
                if !weight.is_finite() || !(0.0..=1.0).contains(weight) {
                    return Err("action weights are 0% to 100%".into());
                }
                if note.chars().count() > 300 {
                    return Err("action notes are at most 300 characters".into());
                }
            }
            Node::Allocate { note, .. } => {
                if note.chars().count() > 300 {
                    return Err("action notes are at most 300 characters".into());
                }
            }
        }
    }
    Ok(())
}

/// Check (and normalise) every `allocate` node's strategies and shares.
fn check_sleeves(nodes: &mut [Node]) -> Result<(), String> {
    for n in nodes {
        match n {
            Node::If {
                then, otherwise, ..
            } => {
                check_sleeves(then)?;
                check_sleeves(otherwise)?;
            }
            Node::Prompt { children, .. } => check_sleeves(children)?,
            Node::Action { .. } => {}
            Node::Allocate {
                sleeves,
                idle,
                members,
                ..
            } => {
                for s in sleeves.iter_mut() {
                    s.check()?;
                }
                if let Some(Members::Breadth { signals, .. }) = members.as_mut() {
                    // Read for their positions only: no money, no weight of their own.
                    for x in signals.iter_mut() {
                        x.weight = 1.0;
                        let info = x.check()?;
                        x.weight = 0.0;
                        if uses_puts(&x.strategy) {
                            return Err(format!(
                                "{}: breadth timing does not read put strategies",
                                info.name
                            ));
                        }
                    }
                }
                if let Some(x) = idle.as_mut() {
                    // Its share is whatever the node's strategies leave idle: no weight of its own.
                    x.weight = 1.0;
                    let info = x.check()?;
                    x.weight = 0.0;
                    if uses_puts(&x.strategy) {
                        return Err(format!(
                            "{}: idle money may not go to a put strategy",
                            info.name
                        ));
                    }
                }
                let total: f64 = sleeves.iter().map(|s| s.weight).sum();
                if total > 1.0 + 1e-9 {
                    return Err(format!(
                        "an ALLOCATE splits at most 100% (this one is {:.0}%)",
                        total * 100.0
                    ));
                }
            }
        }
    }
    Ok(())
}

/// The tree as numbered text, for an agent's prompt.
pub fn render(b: &Blend) -> String {
    let mut out = if b.is_allocator() {
        format!(
            "ALLOCATING BLEND \"{}\", read on {}. Walk the tree once, top to bottom; the first \
             ALLOCATE reached splits the capital across the listed strategies (the rest stays in \
             cash), SELL moves everything to cash and HOLD keeps the current split. Stock \
             strategies are traded by the pool's rebalance; option strategies (covered calls, \
             long calls, spreads) are yours to place within their share, through the risk engine.\n",
            b.name,
            b.symbols.join(", ")
        )
    } else {
        format!(
            "BLEND \"{}\" on {}. Walk the tree top to bottom for each symbol; the first ACTION \
             reached is the decision; a branch without one falls through to the next line. A BUY \
             weight is the share of your capital, split evenly across the symbols.\n",
            b.name,
            b.symbols.join(", ")
        )
    };
    if b.is_dynamic() {
        out.push_str(
            "Bracketed rules on an ALLOCATE re-weight its strategies from their own recent equity \
             on a schedule, guard the blend's drawdown and cap its money per symbol and sector; \
             the split shown for TODAY already applies them.\n",
        );
    }
    if !b.description.trim().is_empty() {
        out.push_str(&format!("Purpose: {}\n", b.description.trim()));
    }
    let explained: Vec<&str> = b.sources().iter().filter_map(|s| s.explain()).collect();
    if !explained.is_empty() {
        out.push_str(
            "Market signals in this tree (read at the close; missing data reads as NO):\n",
        );
        for e in explained {
            out.push_str(&format!("- {e}\n"));
        }
        let needs = b.signal_needs();
        if !needs.is_empty() {
            out.push_str(&format!("Data: {}.\n", needs.join("; ")));
        }
    }
    lines(&b.nodes, "", 0, &mut out);
    out
}

fn lines(nodes: &[Node], prefix: &str, depth: usize, out: &mut String) {
    let pad = "  ".repeat(depth);
    for (k, n) in nodes.iter().enumerate() {
        let num = format!("{prefix}{}", k + 1);
        match n {
            Node::If {
                cond,
                then,
                otherwise,
                ..
            } => {
                out.push_str(&format!("{pad}{num}. IF {}\n", cond.label()));
                out.push_str(&format!("{pad}   YES:\n"));
                lines(then, &format!("{num}.y"), depth + 2, out);
                out.push_str(&format!("{pad}   NO:\n"));
                lines(otherwise, &format!("{num}.n"), depth + 2, out);
            }
            Node::Prompt { text, children, .. } => {
                out.push_str(&format!("{pad}{num}. PROMPT: {}\n", text.trim()));
                lines(children, &format!("{num}."), depth + 1, out);
            }
            Node::Action {
                act, weight, note, ..
            } => {
                let what = match act {
                    Act::Buy => format!("BUY to {:.0}% weight", weight * 100.0),
                    Act::Sell => "SELL to flat".into(),
                    Act::Hold => "HOLD (no change)".into(),
                };
                let note = if note.trim().is_empty() {
                    String::new()
                } else {
                    format!(" ({})", note.trim())
                };
                out.push_str(&format!("{pad}{num}. {what}{note}\n"));
            }
            Node::Allocate {
                id,
                sleeves,
                note,
                weighting,
                guard,
                caps,
                confirm_days,
                lever,
                idle,
                members,
            } => {
                out.push_str(&format!(
                    "{pad}{num}. [{id}] {}",
                    alloc_rules_text(sleeves, weighting.as_ref(), guard.as_ref(), caps.as_ref())
                ));
                if let Some(l) = lever {
                    out.push_str(&format!(" [{}]", l.text()));
                }
                if let Some(x) = idle {
                    out.push_str(&format!(
                        " [money a strategy leaves idle waits in {} instead of cash]",
                        x.label()
                    ));
                }
                if let Some(m) = members {
                    out.push_str(&format!(" [{}]", m.text()));
                }
                if let Some(d) = confirm_days.filter(|d| *d > 1) {
                    out.push_str(&format!(
                        " [held until the tree picks another split {d} closes in a row]"
                    ));
                }
                if !note.trim().is_empty() {
                    out.push_str(&format!(" ({})", note.trim()));
                }
                out.push('\n');
            }
        }
    }
}

/// `ALLOCATE 50% levered_trend on QQQ,TQQQ; 30% covered_call on QQQ (delta=0.3); 20% cash`.
pub fn alloc_text(sleeves: &[SleeveSpec]) -> String {
    let mut parts: Vec<String> = sleeves
        .iter()
        .map(|s| format!("{:.0}% {}", s.weight * 100.0, s.label()))
        .collect();
    let cash = 1.0 - sleeves.iter().map(|s| s.weight).sum::<f64>();
    if cash > 0.005 {
        parts.push(format!("{:.0}% cash", cash * 100.0));
    }
    if parts.is_empty() {
        "ALLOCATE all cash".into()
    } else {
        format!("ALLOCATE {}", parts.join("; "))
    }
}

/// [`alloc_text`] plus the node's weighting, drawdown guard and caps, when set:
/// `ALLOCATE 50% a; 50% b [inverse-vol over 63 days, rebalanced monthly] [guard: ...]
/// [caps: 25% per symbol, 40% per sector]`.
pub fn alloc_rules_text(
    sleeves: &[SleeveSpec],
    weighting: Option<&Weighting>,
    guard: Option<&Guard>,
    caps: Option<&Caps>,
) -> String {
    let mut s = alloc_text(sleeves);
    if let Some(w) = weighting.filter(|w| w.is_dynamic()) {
        s.push_str(&format!(" [{}]", w.text()));
    }
    if let Some(g) = guard {
        s.push_str(&format!(" [{}]", g.text()));
    }
    if let Some(c) = caps.filter(|c| c.is_on()) {
        s.push_str(&format!(" [{}]", c.text()));
    }
    s
}

/// One signal series being aligned bar by bar: symbol, (day, close) sorted, the next unread
/// point and the last close read.
type Feed = (String, Vec<(i64, f64)>, usize, f64);

/// The blend as a backtest strategy: each bar, walk the tree per symbol and set the weight.
pub struct BlendStrategy {
    blend: Blend,
    vix: Vec<f64>,
    prompt_bars: usize,
    /// Signal series by symbol: (day, close) sorted, the next unread point and the last read
    /// close.
    raw: Vec<Feed>,
    /// `raw` aligned to the engine's calendar so far (index = bar).
    aux: Aux,
}

impl BlendStrategy {
    pub fn new(blend: Blend) -> Self {
        Self {
            blend,
            vix: Vec::new(),
            prompt_bars: 0,
            raw: Vec::new(),
            aux: Aux::new(),
        }
    }

    /// The blend with the series its market-condition operands read.
    pub fn with_data(blend: Blend, data: &HashMap<String, Vec<Bar>>) -> Self {
        let raw = blend
            .signal_symbols()
            .into_iter()
            .filter_map(|s| data.get(&s).map(|b| (s, signals::closes(b), 0, f64::NAN)))
            .collect();
        Self {
            raw,
            ..Self::new(blend)
        }
    }

    /// Extend the aligned series to the calendar up to the current bar.
    fn sync(&mut self, t: &[i64]) {
        for (s, v, p, last) in &mut self.raw {
            let col = self.aux.entry(s.clone()).or_default();
            for x in &t[col.len().min(t.len())..] {
                let d = x.div_euclid(86_400);
                while *p < v.len() && v[*p].0 <= d {
                    *last = v[*p].1;
                    *p += 1;
                }
                col.push(*last);
            }
        }
    }
}

impl bm_backtest::Strategy for BlendStrategy {
    fn info(&self) -> StrategyInfo {
        StrategyInfo {
            id: format!("blend:{}", self.blend.id),
            name: self.blend.name.clone(),
            category: StrategyCategory::Equity,
            citation: "Beefmaster blend (user-defined behavior tree)".into(),
            description: self.blend.description.clone(),
            params: vec![],
            required_symbols: self.blend.symbols.clone(),
            optional_symbols: {
                let mut v: Vec<String> = Vec::new();
                if self.blend.uses_vix() {
                    v.push("^VIX".into());
                }
                for s in self.blend.signal_symbols() {
                    if !v.contains(&s) {
                        v.push(s);
                    }
                }
                v
            },
            min_symbols: 1,
            max_symbols: MAX_SYMBOLS as u32,
            synthetic_options: false,
        }
    }

    fn on_bar(&mut self, ctx: &mut BarContext) {
        self.vix.push(ctx.aux("^VIX").unwrap_or(f64::NAN));
        let n = ctx.symbols().len();
        if n > 0 {
            self.sync(ctx.bars(ctx.sym(0)).t);
        }
        let mut prompted = false;
        for k in 0..n {
            let sym = ctx.sym(k);
            let b = ctx.bars(sym);
            let vix: Vec<f64> = self.vix.iter().copied().filter(|v| v.is_finite()).collect();
            let x = Inputs {
                high: b.high,
                low: b.low,
                close: b.close,
                vix: &vix,
                aux: (!self.raw.is_empty()).then_some(&self.aux),
            };
            let t = evaluate(&self.blend.nodes, &x, n);
            prompted |= !t.prompts.is_empty();
            if let Some(w) = t.target {
                ctx.set_weight(sym, w);
            }
        }
        if prompted {
            self.prompt_bars += 1;
        }
    }
}

/// Backtest a blend over daily bars keyed by symbol (blend symbols, `^VIX` if used, benchmark).
pub fn backtest(
    blend: &Blend,
    req: &BacktestRequest,
    data: &HashMap<String, Vec<Bar>>,
) -> Result<BacktestResult, String> {
    if blend.is_allocator() {
        return alloc::backtest(blend, req, data);
    }
    let mut strat = BlendStrategy::with_data(blend.clone(), data);
    let mut req = req.clone();
    req.strategy = format!("blend:{}", blend.id);
    req.params.clear();
    let mut r = bm_backtest::run_strategy(&req, &mut strat, &blend.symbols, data)
        .map_err(|e| e.to_string())?;
    r.notes.extend(missing_notes(blend, data));
    if has_prompt(&blend.nodes) {
        r.notes.push(format!(
            "Prompt nodes were followed as written on {} bars; live, the agent applies judgment there, \
             so live results can differ.",
            strat.prompt_bars
        ));
    }
    Ok(r)
}

/// A note per signal series the blend reads that `data` lacks.
pub fn missing_notes(b: &Blend, data: &HashMap<String, Vec<Bar>>) -> Vec<String> {
    b.signal_symbols()
        .iter()
        .filter(|s| data.get(*s).is_none_or(Vec::is_empty))
        .map(|s| format!("{s} not supplied: conditions that read it are false (NO) on every bar."))
        .collect()
}

/// Starter blends for a new install.
pub fn templates() -> Vec<Blend> {
    let sma = |p| Operand {
        src: Src::Sma,
        period: p,
        value: 0.0,
    };
    let src = |s, p| Operand {
        src: s,
        period: p,
        value: 0.0,
    };
    let val = |v| Operand {
        src: Src::Value,
        period: 1,
        value: v,
    };
    let act = |id: &str, act, weight, note: &str| Node::Action {
        id: id.into(),
        act,
        weight,
        note: note.into(),
    };
    vec![
        Blend {
            id: "trend-guard".into(),
            name: "Trend guard".into(),
            description: "Own the index while its 50-day average is above the 200-day; ask the agent before adding when it is stretched.".into(),
            symbols: vec!["SPY".into()],
            nodes: vec![Node::If {
                id: "n1".into(),
                cond: Cond { left: sma(50), op: Op::Gt, right: sma(200) },
                then: vec![Node::If {
                    id: "n2".into(),
                    cond: Cond { left: src(Src::Rsi, 14), op: Op::Gt, right: val(75.0) },
                    then: vec![Node::Prompt {
                        id: "n3".into(),
                        text: "The trend is up but RSI is stretched. Keep what you hold; only add if today's news gives a fresh reason.".into(),
                        children: vec![act("n4", Act::Hold, 0.0, "stretched")],
                    }],
                    otherwise: vec![act("n5", Act::Buy, 1.0, "uptrend")],
                }],
                otherwise: vec![act("n6", Act::Sell, 0.0, "downtrend")],
            }],
            updated: 0,
        },
        Blend {
            id: "dip-with-judgment".into(),
            name: "Dip buyer with judgment".into(),
            description: "Buy sharp five-day drops in large tech unless the news explains them; take profit back above the 20-day average.".into(),
            symbols: vec!["QQQ".into(), "AAPL".into(), "MSFT".into()],
            nodes: vec![
                Node::If {
                    id: "d1".into(),
                    cond: Cond { left: src(Src::Ret, 5), op: Op::Lt, right: val(-4.0) },
                    then: vec![Node::Prompt {
                        id: "d2".into(),
                        text: "Check the news for this symbol. If the drop has a company-specific cause (guidance cut, fraud, lawsuit), do not buy. Otherwise buy.".into(),
                        children: vec![act("d3", Act::Buy, 0.6, "dip")],
                    }],
                    otherwise: vec![],
                },
                Node::If {
                    id: "d4".into(),
                    cond: Cond { left: src(Src::Price, 1), op: Op::CrossAbove, right: sma(20) },
                    then: vec![act("d5", Act::Sell, 0.0, "recovered")],
                    otherwise: vec![act("d6", Act::Hold, 0.0, "")],
                },
            ],
            updated: 0,
        },
        Blend {
            id: "calm-markets".into(),
            name: "Calm markets only".into(),
            description: "Hold the index when the VIX is calm, step aside when fear spikes.".into(),
            symbols: vec!["SPY".into()],
            nodes: vec![Node::If {
                id: "v1".into(),
                cond: Cond { left: src(Src::Vix, 1), op: Op::Gt, right: val(25.0) },
                then: vec![act("v2", Act::Sell, 0.0, "fear")],
                otherwise: vec![act("v3", Act::Buy, 0.9, "calm")],
            }],
            updated: 0,
        },
    ]
}

#[cfg(test)]
mod tests;
