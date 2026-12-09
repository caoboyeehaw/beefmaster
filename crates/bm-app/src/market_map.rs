//! Market map: large US companies by sector with today's move and market cap, for the
//! Watchlist heatmap (tile area = market cap, color = percent change).

use bm_core::Quote;
use serde::Serialize;
use ts_rs::TS;

use crate::AppService;

/// Sector -> the largest companies in it (by market cap, roughly). Fixed on purpose: the
/// heatmap is a market overview, not a screener.
pub const SECTORS: &[(&str, &[&str])] = &[
    (
        "Technology",
        &[
            "AAPL", "MSFT", "NVDA", "AVGO", "ORCL", "CRM", "AMD", "ADBE", "CSCO", "ACN", "IBM",
            "INTU", "QCOM", "TXN", "NOW", "AMAT", "MU", "PLTR",
        ],
    ),
    (
        "Communication",
        &["GOOGL", "META", "NFLX", "TMUS", "DIS", "VZ", "T", "CMCSA"],
    ),
    (
        "Consumer cyclical",
        &[
            "AMZN", "TSLA", "HD", "MCD", "BKNG", "LOW", "TJX", "NKE", "SBUX",
        ],
    ),
    (
        "Consumer defensive",
        &["WMT", "COST", "PG", "KO", "PEP", "PM", "MDLZ", "CL"],
    ),
    (
        "Financials",
        &[
            "BRK-B", "JPM", "V", "MA", "BAC", "WFC", "GS", "MS", "AXP", "BLK", "C", "SCHW",
        ],
    ),
    (
        "Healthcare",
        &[
            "LLY", "UNH", "JNJ", "ABBV", "MRK", "TMO", "ABT", "ISRG", "AMGN", "PFE", "DHR",
        ],
    ),
    (
        "Industrials",
        &[
            "GE", "CAT", "RTX", "HON", "UBER", "UNP", "BA", "LMT", "DE", "UPS",
        ],
    ),
    ("Energy", &["XOM", "CVX", "COP", "EOG", "SLB"]),
    ("Utilities", &["NEE", "SO", "DUK", "CEG"]),
    ("Real estate", &["PLD", "AMT", "EQIX", "WELL"]),
    ("Materials", &["LIN", "SHW", "APD", "FCX"]),
];

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct MapTile {
    pub symbol: String,
    pub name: String,
    pub sector: String,
    pub price: f64,
    pub change_pct: f64,
    pub market_cap: f64,
    pub volume: f64,
}

/// Tiles for every symbol Yahoo priced and gave a market cap.
pub fn tiles(quotes: &[Quote]) -> Vec<MapTile> {
    SECTORS
        .iter()
        .flat_map(|(sector, syms)| syms.iter().map(move |s| (*sector, *s)))
        .filter_map(|(sector, sym)| {
            let q = quotes.iter().find(|q| q.symbol.eq_ignore_ascii_case(sym))?;
            Some(MapTile {
                symbol: q.symbol.clone(),
                name: q.name.clone(),
                sector: sector.into(),
                price: q.price,
                change_pct: q.change_pct,
                market_cap: q.market_cap.filter(|c| *c > 0.0)?,
                volume: q.volume,
            })
        })
        .collect()
}

impl AppService {
    pub fn market_map(&self) -> Result<Vec<MapTile>, String> {
        let syms: Vec<&str> = SECTORS
            .iter()
            .flat_map(|(_, s)| s.iter().copied())
            .collect();
        let mut quotes = Vec::new();
        for chunk in syms.chunks(50) {
            quotes.extend(self.yahoo.quotes(chunk).map_err(|e| e.to_string())?);
        }
        Ok(tiles(&quotes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(sym: &str, chg: f64, cap: Option<f64>) -> Quote {
        Quote {
            symbol: sym.into(),
            name: sym.into(),
            price: 100.0,
            bid: None,
            ask: None,
            prev_close: 100.0,
            change_pct: chg,
            volume: 1.0,
            t: 0,
            market_state: "REGULAR".into(),
            market_cap: cap,
        }
    }

    #[test]
    fn tiles_keep_sector_order_and_skip_quotes_without_a_cap() {
        let quotes = [
            q("XOM", -1.0, Some(4e11)),
            q("AAPL", 2.0, Some(3e12)),
            q("MSFT", 0.5, None),
        ];
        let t = tiles(&quotes);
        assert_eq!(
            t.iter().map(|x| x.symbol.as_str()).collect::<Vec<_>>(),
            ["AAPL", "XOM"]
        );
        assert_eq!(
            (t[0].sector.as_str(), t[1].sector.as_str()),
            ("Technology", "Energy")
        );
    }

    #[test]
    fn universe_has_no_duplicates() {
        let mut all: Vec<&str> = SECTORS
            .iter()
            .flat_map(|(_, s)| s.iter().copied())
            .collect();
        let n = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), n);
        assert!(n >= 90, "{n}");
    }
}
