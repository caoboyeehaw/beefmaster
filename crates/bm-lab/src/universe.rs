//! Universes, the high-volume candidate pool, and per-symbol cost tiers.

pub const INDEX: &[&str] = &["SPY", "QQQ", "IWM", "DIA"];
pub const TECH: &[&str] = &[
    "AAPL", "MSFT", "NVDA", "GOOGL", "AMZN", "META", "TSLA", "AMD", "AVGO", "NFLX",
];
pub const HIGHRISK: &[&str] = &[
    "COIN", "MSTR", "PLTR", "SMCI", "MARA", "RIOT", "SOFI", "RIVN", "UPST", "AFRM",
];
pub const BIOTECH: &[&str] = &[
    "XBI", "IBB", "MRNA", "VRTX", "REGN", "BIIB", "CRSP", "NVAX", "SRPT", "BNTX",
];
/// Liquid US large caps with Yahoo history from before 2005, for the cross-sectional factor
/// strategies (momentum, 52-week high, low volatility, reversal). Today's survivors: every
/// long-only result on this list is biased upward, which the null (1/N of the same names) shares.
pub const LARGECAP: &[&str] = &[
    "AAPL", "MSFT", "AMZN", "INTC", "CSCO", "ORCL", "IBM", "QCOM", "TXN", "ADBE", "NVDA", "JPM",
    "BAC", "WFC", "C", "GS", "AXP", "JNJ", "PFE", "MRK", "ABT", "AMGN", "UNH", "LLY", "XOM", "CVX",
    "COP", "PG", "KO", "PEP", "WMT", "COST", "MCD", "NKE", "HD", "LOW", "CAT", "BA", "GE", "HON",
    "MMM", "UPS", "T", "VZ", "DIS", "CMCSA", "NEE", "DUK", "SO", "TGT",
];
/// Related ETF pairs for `pairs_ratio_reversion`.
pub const PAIRS: &[(&str, &str)] = &[
    ("EWA", "EWC"),
    ("GLD", "SLV"),
    ("SPY", "IWM"),
    ("XLP", "XLU"),
    ("EFA", "EEM"),
    ("TLT", "IEF"),
];
/// Index ETFs: strategies that read the S&P 500 volatility index (`^VIX`) only make sense here.
pub const VIX_SYMBOLS: &[&str] = INDEX;

/// The ETFs the catalog's multi-asset strategies were designed for (their default symbols).
pub const ASSETS: &[&str] = &[
    "SPY", "EFA", "IEF", "VNQ", "GLD", "VTI", "DBC", "AGG", "TLT", "SHY", "XLB", "XLE", "XLF",
    "XLI", "XLK", "XLP", "XLU", "XLV", "XLY",
];

/// Candidates for the high-volume universe: liquid US stocks and ETFs. Leveraged, inverse and
/// volatility products are left out on purpose (path-decay products, not comparable). The
/// top 15 by average dollar volume over the last 60 sessions are picked at run time.
pub const HIGHVOL_POOL: &[&str] = &[
    "SPY", "QQQ", "IWM", "DIA", "VOO", "IVV", "VTI", "TLT", "HYG", "LQD", "GLD", "SLV", "XLF",
    "XLE", "XLK", "EEM", "EFA", "FXI", "KRE", "SMH", "ARKK", "IBIT", "TSLA", "NVDA", "AAPL", "AMD",
    "AMZN", "MSFT", "META", "GOOGL", "AVGO", "NFLX", "PLTR", "SOFI", "BAC", "F", "INTC", "JPM",
    "WFC", "C", "T", "PFE", "UBER", "BABA", "COIN", "MSTR", "RIVN", "NIO", "LCID", "MU", "SMCI",
    "ARM", "CCL", "AAL", "SNAP", "HOOD", "GME", "XOM", "WMT", "DIS", "PYPL", "ORCL", "CSCO",
    "MARA", "RIOT",
];

pub const HIGHVOL_N: usize = 15;

/// Liquid 3x index and sector ETFs for the 5%-a-day search (`bm-lab target`). They fall in
/// the large-cap cost tier (3 bps, 4% option half-spread): a cent wide, but they move 3x.
pub const LEVERED_INDEX: &[&str] = &[
    "TQQQ", "SOXL", "UPRO", "SPXL", "TNA", "TECL", "LABU", "FAS", "NUGT",
];
/// 2x single-stock and bitcoin ETFs: wider spreads, shorter histories.
pub const LEVERED_SINGLE: &[&str] = &["BITX", "NVDL", "TSLL", "CONL", "MSTU"];
/// (signal, leveraged ETF) pairs for `levered_trend`.
pub const LEVERED_PAIRS: &[(&str, &str)] = &[
    ("QQQ", "TQQQ"),
    ("SPY", "UPRO"),
    ("SMH", "SOXL"),
    ("IWM", "TNA"),
    ("XLK", "TECL"),
    ("XBI", "LABU"),
    ("IBIT", "BITX"),
    ("NVDA", "NVDL"),
    ("TSLA", "TSLL"),
    ("COIN", "CONL"),
    ("MSTR", "MSTU"),
];
/// Number of "movers" picked for the target search: the most volatile liquid names of
/// `HIGHVOL_POOL`, `HIGHRISK` and `BIOTECH`, ranked on data before the evaluated period.
pub const MOVERS_N: usize = 12;
/// Sessions averaged for the dollar-volume ranking.
pub const ADV_DAYS: usize = 60;

/// Realistic-ish trading costs by liquidity tier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Costs {
    /// Stock slippage per side, bps.
    pub slippage_bps: f64,
    /// Option half-spread as a fraction of mid.
    pub option_half_spread_pct: f64,
}

/// Stock commission is zero at the broker we model; 0.5 bp stands in for regulatory fees.
pub const COMMISSION_BPS: f64 = 0.5;
pub const OPTION_COMMISSION: f64 = 0.65;

const LIQUID_ETFS: &[&str] = &[
    "SPY", "QQQ", "IWM", "DIA", "XBI", "IBB", "VOO", "IVV", "VTI", "TLT", "HYG", "LQD", "GLD",
    "SLV", "XLF", "XLE", "XLK", "EEM", "EFA", "FXI", "KRE", "SMH", "ARKK", "IBIT", "AGG", "IEF",
    "SHY", "VNQ", "DBC", "XLB", "XLI", "XLP", "XLU", "XLV", "XLY",
];
const WIDE_NAMES: &[&str] = &[
    "COIN", "MSTR", "PLTR", "SMCI", "MARA", "RIOT", "SOFI", "RIVN", "UPST", "AFRM", "MRNA", "CRSP",
    "NVAX", "SRPT", "BNTX", "NIO", "LCID", "GME", "HOOD", "ARM", "SNAP", "AAL", "CCL", "BITX",
    "NVDL", "TSLL", "CONL", "MSTU",
];

/// Liquid ETFs 2 bps / 2.5% option half-spread; speculative or small-cap names 10 bps / 8%;
/// everything else (large caps) 3 bps / 4%.
pub fn costs(symbol: &str) -> Costs {
    if LIQUID_ETFS.contains(&symbol) {
        Costs {
            slippage_bps: 2.0,
            option_half_spread_pct: 0.025,
        }
    } else if WIDE_NAMES.contains(&symbol) {
        Costs {
            slippage_bps: 10.0,
            option_half_spread_pct: 0.08,
        }
    } else {
        Costs {
            slippage_bps: 3.0,
            option_half_spread_pct: 0.04,
        }
    }
}

/// Worst tier in a basket.
pub fn basket_costs(symbols: &[String]) -> Costs {
    symbols.iter().map(|s| costs(s)).fold(
        Costs {
            slippage_bps: 0.0,
            option_half_spread_pct: 0.0,
        },
        |a, c| Costs {
            slippage_bps: a.slippage_bps.max(c.slippage_bps),
            option_half_spread_pct: a.option_half_spread_pct.max(c.option_half_spread_pct),
        },
    )
}
