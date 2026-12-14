//! Generated strategies: a small grammar of building blocks composed into one rule each, for
//! screening about a thousand rules at once (`bm-lab generate`). They are not in the 94-entry
//! catalog (`catalog()` does not list them); `resolve` builds one from its id (`gen_0001`...)
//! so `crate::run` and `crate::strategy` take them like any catalog id.
//!
//! A rule is five blocks:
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
//!   and stops on what is traded.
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
//! equivalent combinations are folded together before ids are assigned. These are backtest
//! rules only: they queue orders on the engine's simulated portfolio and nothing else.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::OnceLock;

use super::riskmanaged::{above_sma, ann_vol, call, ret, MIN_CALL_SPOT};
use crate::engine::{BarContext, Bars, OpenCombo, Sizing as ComboSizing, Strategy};
use crate::indicators::{atr, highest, lowest, rsi, sma};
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
const SEP: &str = " | ";

// ------------------------------------------------------------------ blocks

macro_rules! block {
    ($(#[$m:meta])* $name:ident { $($v:ident => $label:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum $name { $($v),+ }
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
    }
);

block!(
    /// Market-wide gate on every entry (and a reason to exit).
    Filter {
        None => "no filter",
        Trend200 => "SPY above 200d SMA",
        VixTerm => "VIX below VIX3M",
        Credit => "HYG/IEF above 50d SMA",
    }
);

block!(
    /// Weight of a position (a fraction of equity, at most 1).
    Sizing {
        Equal => "equal weight",
        Vol10 => "vol target 10%",
        Vol20 => "vol target 20%",
        AtrRisk => "ATR risk 2%",
    }
);

block!(
    /// Exit on top of the signal turning off.
    Exit {
        Flip => "signal flip",
        AtrTrail => "ATR trail 3x",
        TimeStop => "time stop",
        DdFloor => "drawdown floor 25%",
    }
);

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
}

impl Entry {
    pub fn kind(self) -> EntryKind {
        match self {
            Entry::Rsi2Dip | Entry::IbsDip => EntryKind::Event,
            Entry::DualMom126 | Entry::DualMom252 => EntryKind::Dual,
            Entry::XsMom63 | Entry::XsMom126 => EntryKind::Basket,
            _ => EntryKind::State,
        }
    }
    /// Momentum lookback of the monthly rules (bars).
    fn lookback(self) -> usize {
        match self {
            Entry::DualMom126 | Entry::XsMom126 => 126,
            Entry::XsMom63 => 63,
            _ => 252,
        }
    }
    fn top_k(self) -> usize {
        if self == Entry::XsMom63 {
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
}

impl Vehicle {
    pub fn tier(self) -> Tier {
        match self {
            Vehicle::Spy | Vehicle::Qqq => Tier::Shares,
            Vehicle::Sso | Vehicle::Qld => Tier::Lev2,
            Vehicle::Upro | Vehicle::Tqqq => Tier::Lev3,
            Vehicle::SpyCc => Tier::CoveredCall,
            Vehicle::QqqItm => Tier::ItmCall,
            Vehicle::Sectors => Tier::Basket,
        }
    }
    /// The unlevered index the signal is read on ("" for the basket).
    pub fn base(self) -> &'static str {
        match self {
            Vehicle::Spy | Vehicle::Sso | Vehicle::Upro | Vehicle::SpyCc => "SPY",
            Vehicle::Qqq | Vehicle::Qld | Vehicle::Tqqq | Vehicle::QqqItm => "QQQ",
            Vehicle::Sectors => "",
        }
    }
    /// The fund bought (the option underlying for the option vehicles).
    pub fn traded(self) -> &'static str {
        match self {
            Vehicle::Sso => "SSO",
            Vehicle::Qld => "QLD",
            Vehicle::Upro => "UPRO",
            Vehicle::Tqqq => "TQQQ",
            v => v.base(),
        }
    }
}

// ------------------------------------------------------------------ specs

/// One generated rule: five blocks and its place in [`generated_specs`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GenSpec {
    /// 0-based position; the id is `gen_{index + 1:04}`.
    pub index: usize,
    pub entry: Entry,
    pub filter: Filter,
    pub sizing: Sizing,
    pub exit: Exit,
    pub vehicle: Vehicle,
}

type Blocks = (Entry, Filter, Sizing, Exit, Vehicle);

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
        )
    }
    /// `entry | filter | sizing | exit | vehicle`, each segment a block label.
    pub fn label(&self) -> String {
        [
            self.entry.label(),
            self.filter.label(),
            self.sizing.label(),
            self.exit.label(),
            self.vehicle.label(),
        ]
        .join(SEP)
    }
    /// The blocks of a label (index 0: labels carry no position).
    pub fn parse_label(s: &str) -> Option<GenSpec> {
        let p: Vec<&str> = s.split(SEP.trim()).collect();
        let [e, f, z, x, v] = p[..] else {
            return None;
        };
        Some(GenSpec {
            index: 0,
            entry: Entry::parse(e)?,
            filter: Filter::parse(f)?,
            sizing: Sizing::parse(z)?,
            exit: Exit::parse(x)?,
            vehicle: Vehicle::parse(v)?,
        })
    }
    /// 0-based index of a `gen_NNNN` id.
    pub fn index_of(id: &str) -> Option<usize> {
        let n: usize = id.strip_prefix("gen_")?.parse().ok()?;
        (n >= 1 && id.len() >= 8).then(|| n - 1)
    }

    pub fn uses_options(&self) -> bool {
        matches!(self.vehicle.tier(), Tier::CoveredCall | Tier::ItmCall)
    }
    /// The same rule in its canonical blocks: equivalent combinations map to one spec.
    /// * A dip is held only while the index is above its 200-bar SMA, so on SPY (and its 2x and
    ///   3x funds) the SPY trend filter adds nothing: it is the same rule with no filter.
    /// * ATR risk sizing does not apply to a call whose loss is its premium: on the ITM call
    ///   vehicle it is the same rule as equal weight.
    fn canonical(mut self) -> Self {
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
        let vehicle_ok = match kind {
            EntryKind::Basket => tier == Tier::Basket,
            EntryKind::State => tier != Tier::Basket,
            EntryKind::Event | EntryKind::Dual => {
                matches!(tier, Tier::Shares | Tier::Lev2 | Tier::Lev3)
            }
        };
        vehicle_ok
            && match tier {
                Tier::Lev3 => self.filter != Filter::None && self.sizing != Sizing::Equal,
                Tier::Lev2 => self.sizing != Sizing::Equal,
                _ => true,
            }
    }

    /// Symbols the rule reads or trades (its universe).
    pub fn symbols(&self) -> Vec<String> {
        let mut v: Vec<&str> = Vec::new();
        if self.entry.kind() == EntryKind::Basket {
            v.extend(SECTORS);
        } else {
            v.push(self.vehicle.base());
            v.push(self.vehicle.traded());
        }
        if self.filter == Filter::Trend200 {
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
            citation: "Generated by the strategy grammar (crates/bm-backtest/src/strategies/generated.rs): Moskowitz, Ooi & Pedersen (2012) time-series momentum; Faber (2007) trend filter; Antonacci (2014) dual momentum; Moreira & Muir (2017) volatility-managed portfolios; Connors & Alvarez (2009) short-term dips".into(),
            description: format!(
                "Generated rule: entry {}, filter {}, sizing {}, exit {} (always also on the entry signal turning off), traded as {}. Signals use bars up to the close and fill at the next open. Long only, no margin, no puts. Screened on SYNTHETIC scenarios only (bm-lab generate), not market data.",
                self.entry.label(),
                self.filter.label(),
                self.sizing.label(),
                self.exit.label(),
                self.vehicle.label()
            ),
            params: Vec::new(),
            required_symbols: symbols,
            optional_symbols: optional,
            min_symbols: n,
            max_symbols: n,
            synthetic_options: options,
        }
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
        match self.entry {
            Entry::Sma20x100 | Entry::Sma50x200 => {
                v.push(win("sma_fast", "fast SMA (bars)", k.fast));
                v.push(win("sma_slow", "slow SMA (bars)", k.slow));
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
            Exit::Flip => {}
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
            _ => (20, 100),
        };
        let (entry_win, exit_win) = match s.entry {
            Entry::High252 => (252, 63),
            _ => (55, 20),
        };
        let lookback = match s.entry {
            Entry::Tsmom63 => 63,
            Entry::Tsmom126 => 126,
            Entry::Tsmom252 => 252,
            e => e.lookback(),
        };
        Knobs {
            lookback,
            fast,
            slow,
            entry_win,
            exit_win,
            uptrend: 200,
            filter_sma: if s.filter == Filter::Credit {
                CREDIT_SMA
            } else {
                200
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

/// The (entry, vehicle) cells of the grammar, in id order.
fn cells() -> Vec<(Entry, Vehicle)> {
    let single = [
        Vehicle::Spy,
        Vehicle::Qqq,
        Vehicle::Sso,
        Vehicle::Qld,
        Vehicle::Upro,
        Vehicle::Tqqq,
    ];
    let mut v = Vec::new();
    for &e in Entry::ALL {
        let vehicles: Vec<Vehicle> = match e.kind() {
            EntryKind::State => single
                .iter()
                .copied()
                .chain([Vehicle::SpyCc, Vehicle::QqqItm])
                .collect(),
            EntryKind::Event | EntryKind::Dual => single.to_vec(),
            EntryKind::Basket => vec![Vehicle::Sectors],
        };
        v.extend(vehicles.into_iter().map(|x| (e, x)));
    }
    v
}

/// Every generated rule, ids `gen_0001`... in this order. Per (entry, vehicle) cell, the 16
/// (filter, sizing, exit) triples with filter + sizing + exit = cell number (mod 4): a Latin
/// square, so within a cell each pair of those blocks appears once, and four neighbouring
/// cells cover all 64 triples. Triples a vehicle does not allow are dropped and equivalent
/// rules folded (see `canonical`). Deterministic.
pub fn generated_specs() -> Vec<GenSpec> {
    let mut seen: BTreeSet<Blocks> = BTreeSet::new();
    let mut out = Vec::new();
    for (ci, (entry, vehicle)) in cells().into_iter().enumerate() {
        for (fi, &filter) in Filter::ALL.iter().enumerate() {
            for (zi, &sizing) in Sizing::ALL.iter().enumerate() {
                let xi = (ci + 8 - fi - zi) % 4;
                let s = GenSpec {
                    index: 0,
                    entry,
                    filter,
                    sizing,
                    exit: Exit::ALL[xi],
                    vehicle,
                }
                .canonical();
                if s.allowed() && seen.insert(s.blocks()) {
                    out.push(GenSpec {
                        index: out.len(),
                        ..s
                    });
                }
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
        _ => return None,
    })
}

impl GenStrategy {
    fn filter_ok(&self, ctx: &BarContext) -> bool {
        match self.spec.filter {
            Filter::None => true,
            Filter::Trend200 => {
                let c = ctx.bars(MARKET).close;
                let n = self.k.filter_sma;
                c.len() > n && above_sma(c, n)
            }
            Filter::VixTerm => match (ctx.aux("^VIX"), ctx.aux("^VIX3M")) {
                (Some(v), Some(v3)) => v < v3,
                _ => false,
            },
            Filter::Credit => {
                let (h, i) = (ctx.bars(CREDIT).close, ctx.bars(BOND).close);
                let n = h.len().min(i.len());
                let len = self.k.filter_sma;
                if n < len {
                    return false;
                }
                let ratio: Vec<f64> = (n - len..n).map(|k| h[k] / i[k]).collect();
                sma(&ratio, len).is_some_and(|m| ratio[len - 1] > m)
            }
        }
    }

    /// Weight of a position in `sym` before the governor and the basket split (0 without
    /// the history it needs). For the ITM call it is the multiple of the base notional.
    fn size(&self, ctx: &BarContext, sym: &str) -> f64 {
        let b = ctx.bars(sym);
        let vol = |t: f64| ann_vol(b.close, VOL_N).map_or(0.0, |v| (t / v.max(1e-9)).min(1.0));
        match self.spec.sizing {
            Sizing::Equal => 1.0,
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

    /// One position: exits first (signal, filter, governor at 0, stop, time), then entry or
    /// a resize. `k` splits the weight over a basket's holdings.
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
    ) {
        let mut leg = self.legs.get(sym).copied().unwrap_or_default();
        if !on {
            leg.armed = true;
        }
        let b = ctx.bars(sym);
        let close = b.last();
        if leg.held {
            leg.peak = leg.peak.max(close);
            let stop = self.spec.exit == Exit::AtrTrail
                && recent_atr(&b, ATR_N).is_some_and(|a| close < leg.peak - self.k.atr_trail * a);
            let timed = self.spec.exit == Exit::TimeStop && bar - leg.entry_bar >= self.hold_bars();
            if !on || !gate || stop || timed {
                self.close(ctx, sym);
                leg.held = false;
                if stop {
                    leg.cool_until = bar + COOLDOWN;
                }
                if timed && on {
                    leg.armed = false;
                }
            } else {
                let w = self.size(ctx, sym) * m / k as f64;
                self.hold(ctx, sym, w, close, &mut leg);
            }
        } else if on && gate && leg.armed && bar >= leg.cool_until {
            let w = self.size(ctx, sym) * m / k as f64;
            if w > 0.01 && self.open(ctx, sym, w, close, &mut leg) {
                leg.held = true;
                leg.entry_bar = bar;
                leg.peak = close;
            }
        }
        self.legs.insert(sym.to_string(), leg);
    }

    /// Enter `sym` at weight `w`; false when nothing could be queued.
    fn open(&self, ctx: &mut BarContext, sym: &str, w: f64, spot: f64, leg: &mut Leg) -> bool {
        match self.spec.vehicle.tier() {
            Tier::ItmCall => self.buy_call(ctx, sym, w, spot, leg),
            _ => {
                ctx.set_weight(sym, w);
                true
            }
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
                retarget(ctx, sym, w, OPTION_BAND);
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
            _ => retarget(ctx, sym, w, BAND),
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
        let e = self.spec.entry;
        match e.kind() {
            EntryKind::State | EntryKind::Event => {
                let b = ctx.bars(self.spec.vehicle.base());
                self.on = signal_with(e, &self.k, &b, rate, self.on).unwrap_or(false);
                let traded = self.spec.vehicle.traded();
                self.step_leg(ctx, traded, self.on, gate, m, 1, bar);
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
                self.step_leg(ctx, traded, self.on, gate, m, 1, bar);
                let risk_held = self.legs.get(traded).is_some_and(|l| l.held);
                let w = if self.bond_on && !risk_held && m > 0.0 {
                    self.size(ctx, BOND) * m
                } else {
                    0.0
                };
                retarget(ctx, BOND, w, BAND);
            }
            EntryKind::Basket => {
                let (l, k) = (self.k.lookback, e.top_k());
                if monthly {
                    let hurdle = rate * l as f64 / 252.0;
                    let mut scored: Vec<(&str, f64)> = SECTORS
                        .iter()
                        .filter_map(|s| {
                            let r = ret(ctx.bars(s).close, l)?;
                            (r > hurdle).then_some((*s, r))
                        })
                        .collect();
                    scored.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
                    self.picks = scored.iter().take(k).map(|x| x.0.to_string()).collect();
                }
                for s in SECTORS {
                    let on = self.picks.iter().any(|p| p == s);
                    self.step_leg(ctx, s, on, gate, m, k, bar);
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
    /// a 30% crash in the middle, plus ^VIX, ^VIX3M and ^IRX.
    fn data(n: usize) -> HashMap<String, Vec<Bar>> {
        let mut syms: Vec<String> = generated_specs().iter().flat_map(|s| s.symbols()).collect();
        syms.sort();
        syms.dedup();
        let mut out = HashMap::new();
        for (k, s) in syms.iter().enumerate() {
            let mut x = 0x9E37_79B9_7F4A_7C15u64.wrapping_mul(k as u64 + 1);
            let mut px = 100.0;
            let lev = if s.starts_with('T') || s.starts_with('U') {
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

    #[test]
    fn over_a_thousand_distinct_specs_with_unique_ids_and_labels() {
        let v = generated_specs();
        assert!(v.len() >= 1000, "{} specs", v.len());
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
    }

    #[test]
    fn deterministic_and_leverage_conventions_hold() {
        assert_eq!(generated_specs(), generated_specs());
        for s in generated_specs() {
            match s.vehicle.tier() {
                Tier::Lev3 => {
                    assert!(s.filter != Filter::None && s.sizing != Sizing::Equal)
                }
                Tier::Lev2 => assert!(s.sizing != Sizing::Equal),
                _ => {}
            }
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
            active += usize::from(r.metrics.exposure > 0.0);
        }
        assert!(traded_options > 0, "no option vehicle traded");
        assert!(active > 500, "only {active} specs ever held a position");
    }

    #[test]
    fn same_spec_same_result() {
        let d = data(420);
        let req = BacktestRequest {
            start: Some(d["SPY"][260].t),
            ..BacktestRequest::default()
        };
        for id in ["gen_0001", "gen_0500", "gen_1000"] {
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
        for id in ["gen_0028", "gen_0346", "gen_0583", "gen_0074", "gen_0027"] {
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
    }
}
