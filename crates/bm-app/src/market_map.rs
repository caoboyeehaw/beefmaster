//! Market map: large US companies by sector and industry with today's move and market cap,
//! for the Watchlist heatmap (tile area = market cap, color = percent change).

use bm_core::Quote;
use serde::Serialize;
use ts_rs::TS;

use crate::AppService;

/// An industry name and its companies' symbols.
pub type Industry = (&'static str, &'static [&'static str]);

/// Sector -> industry -> the largest US companies in it (by market cap, roughly; GICS-like
/// groupings). Fixed on purpose: the heatmap is a market overview, not a screener.
pub const SECTORS: &[(&str, &[Industry])] = &[
    (
        "Technology",
        &[
            (
                "Semiconductors",
                &[
                    "NVDA", "AVGO", "AMD", "QCOM", "TXN", "MU", "INTC", "ADI", "MRVL", "NXPI",
                ],
            ),
            ("Chip equipment", &["AMAT", "LRCX", "KLAC", "TER"]),
            (
                "Software",
                &[
                    "MSFT", "ORCL", "CRM", "ADBE", "NOW", "INTU", "PLTR", "SNPS", "CDNS", "ADSK",
                ],
            ),
            ("Cybersecurity", &["PANW", "CRWD", "FTNT", "NET"]),
            (
                "Hardware & devices",
                &["AAPL", "CSCO", "ANET", "DELL", "APH"],
            ),
            ("IT services", &["ACN", "IBM", "CTSH"]),
        ],
    ),
    (
        "Communication",
        &[
            ("Internet & media", &["GOOGL", "META", "RDDT"]),
            ("Entertainment", &["NFLX", "DIS", "RBLX", "TTWO", "LYV"]),
            ("Telecom & cable", &["TMUS", "VZ", "T", "CMCSA", "CHTR"]),
        ],
    ),
    (
        "Consumer cyclical",
        &[
            ("E-commerce", &["AMZN", "DASH", "EBAY"]),
            ("Autos", &["TSLA", "GM", "F"]),
            ("Restaurants", &["MCD", "SBUX", "CMG", "YUM", "DRI"]),
            ("Home improvement", &["HD", "LOW"]),
            ("Specialty retail", &["TJX", "ROST", "ORLY", "AZO"]),
            ("Apparel", &["NKE", "LULU", "DECK"]),
            ("Travel & leisure", &["BKNG", "ABNB", "MAR", "HLT", "RCL"]),
            ("Homebuilders", &["DHI", "LEN", "PHM"]),
        ],
    ),
    (
        "Consumer defensive",
        &[
            ("Discount stores", &["WMT", "COST", "TGT", "DG"]),
            ("Household products", &["PG", "CL", "KMB"]),
            ("Beverages", &["KO", "PEP", "MNST", "KDP"]),
            ("Tobacco", &["PM", "MO"]),
            ("Packaged foods", &["MDLZ", "GIS", "KHC", "HSY"]),
        ],
    ),
    (
        "Financials",
        &[
            ("Banks", &["JPM", "BAC", "WFC", "C", "USB", "PNC"]),
            (
                "Payments & credit",
                &["V", "MA", "AXP", "PYPL", "COF", "FISV"],
            ),
            ("Brokers & investment banks", &["GS", "MS", "SCHW", "IBKR"]),
            ("Asset managers", &["BLK", "BX", "KKR", "APO"]),
            ("Exchanges & data", &["SPGI", "CME", "ICE", "MCO"]),
            ("Insurance", &["BRK-B", "PGR", "CB", "MRSH", "AON", "TRV"]),
        ],
    ),
    (
        "Healthcare",
        &[
            (
                "Pharma",
                &["LLY", "JNJ", "ABBV", "MRK", "PFE", "BMY", "ZTS"],
            ),
            ("Biotech", &["AMGN", "GILD", "VRTX", "REGN"]),
            (
                "Medical devices",
                &["ABT", "ISRG", "SYK", "BSX", "MDT", "BDX"],
            ),
            ("Managed care", &["UNH", "ELV", "CI", "CVS", "HUM"]),
            ("Life-science tools", &["TMO", "DHR", "A", "IQV"]),
        ],
    ),
    (
        "Industrials",
        &[
            (
                "Aerospace & defense",
                &["GE", "RTX", "BA", "LMT", "NOC", "GD", "TDG"],
            ),
            ("Machinery", &["CAT", "DE", "PH", "ITW", "CMI"]),
            ("Electrical equipment", &["ETN", "GEV", "EMR", "VRT"]),
            ("Conglomerates", &["HON", "MMM"]),
            ("Railroads", &["UNP", "CSX", "NSC"]),
            ("Logistics & mobility", &["UBER", "UPS", "FDX", "ODFL"]),
            ("Business services", &["ADP", "PAYX", "CTAS", "WM", "RSG"]),
        ],
    ),
    (
        "Energy",
        &[
            ("Integrated oil", &["XOM", "CVX"]),
            (
                "Exploration & production",
                &["COP", "EOG", "OXY", "FANG", "DVN"],
            ),
            ("Oilfield services", &["SLB", "HAL", "BKR"]),
            ("Refining", &["MPC", "PSX", "VLO"]),
            ("Pipelines", &["WMB", "KMI", "OKE"]),
        ],
    ),
    (
        "Utilities",
        &[
            (
                "Electric utilities",
                &["NEE", "SO", "DUK", "AEP", "SRE", "D"],
            ),
            ("Power producers", &["CEG", "VST", "NRG"]),
        ],
    ),
    (
        "Real estate",
        &[
            ("Industrial & data centers", &["PLD", "EQIX", "DLR"]),
            ("Towers", &["AMT", "CCI", "SBAC"]),
            ("Healthcare REITs", &["WELL", "VTR"]),
            ("Retail REITs", &["SPG", "O"]),
            ("Residential & storage", &["PSA", "EXR", "ESS", "INVH"]),
        ],
    ),
    (
        "Materials",
        &[
            ("Industrial gases", &["LIN", "APD"]),
            ("Specialty chemicals", &["SHW", "ECL", "PPG", "DD"]),
            ("Metals & mining", &["FCX", "NEM", "NUE", "STLD"]),
            ("Construction materials", &["VMC", "MLM"]),
        ],
    ),
];

/// Every (sector, industry, symbol) in table order.
pub fn universe() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    SECTORS.iter().flat_map(|(sector, industries)| {
        industries
            .iter()
            .flat_map(move |(industry, syms)| syms.iter().map(move |s| (*sector, *industry, *s)))
    })
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct MapTile {
    pub symbol: String,
    pub name: String,
    pub sector: String,
    pub industry: String,
    pub price: f64,
    pub change_pct: f64,
    pub market_cap: f64,
    pub volume: f64,
}

/// Tiles for every symbol Yahoo priced and gave a market cap.
pub fn tiles(quotes: &[Quote]) -> Vec<MapTile> {
    universe()
        .filter_map(|(sector, industry, sym)| {
            let q = quotes.iter().find(|q| q.symbol.eq_ignore_ascii_case(sym))?;
            Some(MapTile {
                symbol: q.symbol.clone(),
                name: q.name.clone(),
                sector: sector.into(),
                industry: industry.into(),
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
        let syms: Vec<&str> = universe().map(|(_, _, s)| s).collect();
        let mut quotes = Vec::new();
        // Yahoo's quote endpoint takes a comma list; keep each request to 50 symbols.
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
            (t[0].sector.as_str(), t[0].industry.as_str()),
            ("Technology", "Hardware & devices")
        );
        assert_eq!(
            (t[1].sector.as_str(), t[1].industry.as_str()),
            ("Energy", "Integrated oil")
        );
    }

    #[test]
    fn every_symbol_appears_once_and_every_industry_is_filled() {
        let mut all: Vec<&str> = universe().map(|(_, _, s)| s).collect();
        let n = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), n, "a symbol is listed twice");
        assert!((150..=250).contains(&n), "{n} symbols");
        for (sector, industries) in SECTORS {
            assert!(industries.len() >= 2, "{sector} has one industry");
            for (industry, syms) in *industries {
                assert!(
                    syms.len() >= 2,
                    "{sector} > {industry} has {} names",
                    syms.len()
                );
            }
        }
        let mut names: Vec<&str> = SECTORS
            .iter()
            .flat_map(|(_, i)| i.iter().map(|(name, _)| *name))
            .collect();
        let k = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), k, "an industry name is used twice");
    }
}
