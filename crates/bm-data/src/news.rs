//! Keyless news: public RSS feeds (BBC, Al Jazeera, CNBC, MarketWatch) and Yahoo Finance's
//! symbol news, merged newest first. Each headline is tagged with the countries it names
//! (ISO 3166-1 numeric, the ids of the world map's country shapes). Read-only context: nothing
//! here can place an order.

use std::collections::HashSet;

use bm_core::NewsItem;
use serde_json::Value;

use crate::Yahoo;

/// (source, URL, kind). Kind "world" feeds the map; "markets" feeds the news list.
pub const FEEDS: [(&str, &str, &str); 6] = [
    (
        "BBC World",
        "https://feeds.bbci.co.uk/news/world/rss.xml",
        "world",
    ),
    (
        "Al Jazeera",
        "https://www.aljazeera.com/xml/rss/all.xml",
        "world",
    ),
    (
        "BBC Business",
        "https://feeds.bbci.co.uk/news/business/rss.xml",
        "markets",
    ),
    (
        "CNBC",
        "https://www.cnbc.com/id/100003114/device/rss/rss.html",
        "markets",
    ),
    (
        "MarketWatch",
        "https://feeds.content.dowjones.io/public/rss/mw_topstories",
        "markets",
    ),
    (
        "CNBC World",
        "https://www.cnbc.com/id/100727362/device/rss/rss.html",
        "world",
    ),
];

/// Most recent items kept per feed.
const PER_FEED: usize = 40;

/// Source name of Yahoo Finance's per-symbol news (not an RSS feed).
pub const YAHOO_SOURCE: &str = "Yahoo symbols";

impl Yahoo {
    /// One RSS feed, newest `PER_FEED` items.
    pub fn fetch_rss(&self, source: &str, url: &str, kind: &str) -> Result<Vec<NewsItem>, String> {
        let xml = self
            .agent
            .get(url)
            .set("Accept", "application/rss+xml, application/xml, text/xml")
            .call()
            .map_err(|e| e.to_string())?
            .into_string()
            .map_err(|e| e.to_string())?;
        let mut v = parse_rss(&xml, source, kind);
        v.sort_by_key(|x| std::cmp::Reverse(x.published));
        v.truncate(PER_FEED);
        Ok(v)
    }

    /// Yahoo Finance news for each symbol (8 apiece, with related tickers), in parallel.
    /// Fails only when every symbol fails.
    pub fn fetch_symbol_news(&self, symbols: &[String]) -> Result<Vec<NewsItem>, String> {
        let results: Vec<Result<Vec<NewsItem>, String>> = std::thread::scope(|s| {
            let handles: Vec<_> = symbols
                .iter()
                .map(|sym| {
                    s.spawn(move || {
                        self.get(
                            "https://query1.finance.yahoo.com",
                            "/v1/finance/search",
                            &[("q", sym), ("newsCount", "8"), ("quotesCount", "0")],
                            false,
                        )
                        .map(|v| parse_yahoo_news(&v))
                        .map_err(|e| format!("{sym}: {e}"))
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().unwrap_or_else(|_| Err("thread panicked".into())))
                .collect()
        });
        let mut items = Vec::new();
        let mut last_err = None;
        for r in results {
            match r {
                Ok(v) => items.extend(v),
                Err(e) => last_err = Some(e),
            }
        }
        match (items.is_empty(), last_err) {
            (true, Some(e)) => Err(e),
            _ => Ok(merge(items)),
        }
    }
}

/// Dedupe by link and by title (the same story in two feeds), newest first.
pub fn merge(mut items: Vec<NewsItem>) -> Vec<NewsItem> {
    items.sort_by_key(|x| std::cmp::Reverse(x.published));
    let mut links = HashSet::new();
    let mut titles = HashSet::new();
    let mut out: Vec<NewsItem> = Vec::new();
    for it in items {
        let key = it.title.to_lowercase();
        if links.contains(&it.link) || titles.contains(&key) {
            // Keep the tickers of a Yahoo duplicate on the item already listed.
            if let Some(o) = out
                .iter_mut()
                .find(|o| o.link == it.link || o.title.to_lowercase() == key)
            {
                for t in it.tickers {
                    if !o.tickers.contains(&t) {
                        o.tickers.push(t);
                    }
                }
            }
            continue;
        }
        links.insert(it.link.clone());
        titles.insert(key);
        out.push(it);
    }
    coverage_boost(&mut out);
    out
}

fn item(
    title: String,
    summary: String,
    link: String,
    source: &str,
    published: i64,
    kind: &str,
    tickers: Vec<String>,
) -> NewsItem {
    let countries = tag_countries(&format!("{title}. {summary}"));
    NewsItem {
        id: format!("{:016x}", fnv(&link)),
        title,
        summary,
        link,
        source: source.into(),
        published,
        kind: kind.into(),
        tickers,
        countries,
        severity: 0,
    }
    .scored()
}

trait Scored {
    fn scored(self) -> Self;
}
impl Scored for NewsItem {
    fn scored(mut self) -> Self {
        self.severity = severity(&self.title, &self.summary);
        self
    }
}

/// Keywords and their weight, matched case-insensitively as whole words; a trailing `*`
/// matches any word starting with the stem ("invad*" covers invade, invaded, invading).
const SEVERE: &[(&str, u8)] = &[
    // 6: mass harm, war, systemic shock
    ("nuclear", 6),
    ("invasion", 6),
    ("invad*", 6),
    ("genocide", 6),
    ("massacre", 6),
    ("tsunami", 6),
    ("earthquake*", 5),
    ("coup", 6),
    ("martial law", 6),
    ("declares war", 6),
    ("pandemic", 6),
    ("market crash", 6),
    ("bank run", 6),
    ("sovereign default", 6),
    ("assassinat*", 6),
    // 5: lethal violence and disasters
    ("killed", 5),
    ("killing*", 5),
    ("dead", 5),
    ("death*", 5),
    ("death toll", 5),
    ("airstrike*", 5),
    ("air strike", 5),
    ("missile*", 5),
    ("bombing*", 5),
    ("terror*", 5),
    ("hostage*", 5),
    ("war", 5),
    ("hurricane*", 5),
    ("cyclone*", 5),
    ("typhoon*", 5),
    ("wildfire*", 4),
    ("flood*", 4),
    ("explosion*", 4),
    // 4: escalation and acute financial stress
    ("attack*", 4),
    ("strike*", 4),
    ("troop*", 4),
    ("sanction*", 4),
    ("emergenc*", 4),
    ("evacuat*", 4),
    ("collapse*", 4),
    ("plunge*", 4),
    ("crash*", 4),
    ("default*", 4),
    ("bankrupt*", 4),
    ("recession*", 4),
    ("shutdown", 4),
    ("ceasefire*", 3),
    ("clash*", 4),
    ("outbreak*", 4),
    ("blockade*", 4),
    // 3: tension and policy shocks
    ("crisis", 3),
    ("conflict", 3),
    ("tariff*", 3),
    ("rate hike", 3),
    ("rate cut", 3),
    ("downgrade*", 3),
    ("sell-off", 3),
    ("selloff", 3),
    ("tumble*", 3),
    ("soar*", 2),
    ("surge*", 2),
    ("protest*", 3),
    ("arrest*", 3),
    ("inflation", 3),
    ("layoff*", 3),
    ("tension", 3),
    ("warns", 2),
    ("probe", 2),
    ("investigat*", 2),
    ("lawsuit", 2),
    ("election*", 2),
    ("fed ", 2),
    ("central bank", 2),
    // 1: ordinary market moves
    ("fall*", 1),
    ("drop*", 1),
    ("slide*", 1),
    ("rise*", 1),
    ("jump*", 1),
    ("volatil*", 1),
    ("uncertain*", 1),
];
/// Advice, opinion and lifestyle pieces are rarely urgent.
const CALM: &[&str] = &[
    "retire",
    "should i",
    "how to",
    "tips",
    "best ",
    "review",
    "opinion",
    "explained",
    "what to know",
    "here's",
    "could be",
    "personal finance",
    "my ",
    "i'm ",
    "podcast",
    "quiz",
    "recipe",
    "watch:",
];

/// Severity 0..=10 from the headline and summary alone (rules, no model): the strongest
/// keyword sets the base, more distinct alarming keywords add to it, a large casualty count
/// or a big percentage move adds more, and advice or opinion wording pulls it down.
pub fn severity(title: &str, summary: &str) -> u8 {
    let title_l = format!(" {} ", title.to_lowercase());
    let text = format!("{title_l} {} ", summary.to_lowercase());
    let at_word = |t: &str, k: &str| {
        let (stem, prefix) = match k.strip_suffix('*') {
            Some(s) => (s, true),
            None => (k, false),
        };
        let b = t.as_bytes();
        t.match_indices(stem).any(|(i, _)| {
            let end = i + stem.len();
            (i == 0 || !b[i - 1].is_ascii_alphanumeric())
                && (prefix || end >= b.len() || !b[end].is_ascii_alphanumeric())
        })
    };
    let mut weights: Vec<f64> = SEVERE
        .iter()
        .filter(|(k, _)| at_word(&text, k))
        .map(|(k, w)| f64::from(*w) + if at_word(&title_l, k) { 0.5 } else { 0.0 })
        .collect();
    weights.sort_by(|a, b| b.total_cmp(a));
    let mut score = weights.first().copied().unwrap_or(0.0)
        + weights
            .iter()
            .skip(1)
            .take(3)
            .map(|w| w * 0.35)
            .sum::<f64>();
    // "dozens killed", "120 dead": numbers near casualty words.
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    for (i, w) in words.iter().enumerate() {
        let near = &words[i.saturating_sub(3)..(i + 4).min(words.len())];
        let casualty = near
            .iter()
            .any(|x| ["killed", "dead", "deaths", "injured", "wounded", "missing"].contains(x));
        if casualty {
            if let Ok(n) = w.parse::<u32>() {
                score += if n >= 100 {
                    2.0
                } else if n >= 10 {
                    1.0
                } else {
                    0.0
                };
            } else if ["dozens", "hundreds", "thousands", "scores"].contains(w) {
                score += 1.5;
            }
        }
    }
    // Large market moves: "down 7%", "plunges 12%".
    let big_move = text
        .split('%')
        .filter_map(|s| s.rsplit(|c: char| !(c.is_ascii_digit() || c == '.')).next())
        .filter_map(|n| n.parse::<f64>().ok())
        .fold(0.0_f64, f64::max);
    if big_move >= 10.0 && score >= 1.0 {
        score += 1.5;
    } else if big_move >= 5.0 && score >= 1.0 {
        score += 0.75;
    }
    if CALM.iter().any(|k| title_l.contains(k)) || title.trim_end().ends_with('?') {
        score -= 2.0;
    }
    score.round().clamp(0.0, 10.0) as u8
}

/// Stories many sources carry matter more: +1 for 2 or 3 other sources with a near-identical
/// headline (3+ shared significant words), +2 for 4 or more.
fn coverage_boost(items: &mut [NewsItem]) {
    let sig: Vec<HashSet<String>> = items
        .iter()
        .map(|it| {
            it.title
                .to_lowercase()
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| w.len() > 4)
                .map(str::to_string)
                .collect()
        })
        .collect();
    let boosts: Vec<u8> = (0..items.len())
        .map(|i| {
            let others: HashSet<&str> = (0..items.len())
                .filter(|&j| j != i && sig[i].intersection(&sig[j]).count() >= 3)
                .map(|j| items[j].source.as_str())
                .filter(|s| *s != items[i].source)
                .collect();
            match others.len() {
                0 => 0,
                1..=3 => 1,
                _ => 2,
            }
        })
        .collect();
    for (it, b) in items.iter_mut().zip(boosts) {
        it.severity = (it.severity + b).min(10);
    }
}

fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    })
}

/// Yahoo `/v1/finance/search` news: title, publisher, link, providerPublishTime, relatedTickers.
pub fn parse_yahoo_news(v: &Value) -> Vec<NewsItem> {
    v["news"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|n| {
                    let title = n["title"].as_str()?.trim().to_string();
                    let link = n["link"].as_str()?.to_string();
                    let tickers = n["relatedTickers"]
                        .as_array()
                        .map(|t| {
                            t.iter()
                                .filter_map(|x| x.as_str().map(String::from))
                                .collect()
                        })
                        .unwrap_or_default();
                    let publisher = n["publisher"].as_str().unwrap_or("Yahoo Finance");
                    let mut it = item(
                        title,
                        String::new(),
                        link,
                        publisher,
                        n["providerPublishTime"].as_i64().unwrap_or(0),
                        "markets",
                        tickers,
                    );
                    it.source = format!("{publisher} (Yahoo)");
                    Some(it)
                })
                .collect()
        })
        .unwrap_or_default()
}

/// RSS 2.0 `<item>`s: title, link, description, pubDate. Tolerant of CDATA and entities.
pub fn parse_rss(xml: &str, source: &str, kind: &str) -> Vec<NewsItem> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find("<item") {
        let body = &rest[i..];
        let end = body.find("</item>").unwrap_or(body.len());
        let it = &body[..end];
        rest = &body[end..];
        let title = text(tag(it, "title"));
        let link = text(tag(it, "link"));
        if title.is_empty() || !link.starts_with("http") {
            continue;
        }
        let summary = clip(&strip_html(&text(tag(it, "description"))), 400);
        let published = tag(it, "pubDate")
            .map(|d| rfc2822(&text(Some(d))))
            .unwrap_or(0);
        out.push(item(
            title,
            summary,
            link,
            source,
            published,
            kind,
            Vec::new(),
        ));
        if rest.is_empty() {
            break;
        }
    }
    out
}

fn tag<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}");
    let i = s.find(&open)?;
    let after = &s[i + open.len()..];
    // `<link>` but not `<linkage>`; skip attributes.
    if !after.starts_with('>') && !after.starts_with(' ') {
        return None;
    }
    let gt = after.find('>')?;
    if after[..gt].ends_with('/') {
        return Some("");
    }
    let inner = &after[gt + 1..];
    let close = inner.find(&format!("</{name}>"))?;
    Some(&inner[..close])
}

fn text(s: Option<&str>) -> String {
    let s = s.unwrap_or("").trim();
    let s = s
        .strip_prefix("<![CDATA[")
        .and_then(|x| x.strip_suffix("]]>"))
        .unwrap_or(s);
    decode_entities(s).trim().to_string()
}

fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let Some(semi) = tail[..tail.len().min(10)].find(';') else {
            out.push('&');
            rest = &tail[1..];
            continue;
        };
        let ent = &tail[1..semi];
        let ch = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => ent
                .strip_prefix("#x")
                .or_else(|| ent.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| ent.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &tail[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn strip_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_string();
    }
    let cut: String = s.chars().take(n).collect();
    format!("{}…", cut.rsplit_once(' ').map_or(cut.as_str(), |x| x.0))
}

/// "Wed, 09 Dec 2026 12:02:11 +0000" (or GMT, EST, -0500) to Unix seconds; 0 if unreadable.
pub fn rfc2822(s: &str) -> i64 {
    let parts: Vec<&str> = s.split_whitespace().collect();
    let p = if parts.first().is_some_and(|d| d.ends_with(',')) {
        &parts[1..]
    } else {
        &parts[..]
    };
    if p.len() < 4 {
        return 0;
    }
    let day: i64 = p[0].parse().unwrap_or(0);
    let month = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ]
    .iter()
    .position(|m| p[1].starts_with(m))
    .map_or(0, |m| m as i64 + 1);
    let year: i64 = p[2].parse().unwrap_or(0);
    let hms: Vec<i64> = p[3].split(':').map(|x| x.parse().unwrap_or(0)).collect();
    if day == 0 || month == 0 || year < 1970 || hms.len() < 2 {
        return 0;
    }
    let offset_min = match p.get(4).copied().unwrap_or("GMT") {
        "GMT" | "UT" | "UTC" | "Z" => 0,
        "EST" => -300,
        "EDT" => -240,
        "CST" => -360,
        "CDT" => -300,
        "PST" => -480,
        "PDT" => -420,
        z if z.len() == 5 && (z.starts_with('+') || z.starts_with('-')) => {
            let h: i64 = z[1..3].parse().unwrap_or(0);
            let m: i64 = z[3..5].parse().unwrap_or(0);
            (h * 60 + m) * if z.starts_with('-') { -1 } else { 1 }
        }
        _ => 0,
    };
    days_from_civil(year, month, day) * 86_400
        + hms[0] * 3600
        + hms[1] * 60
        + hms.get(2).copied().unwrap_or(0)
        - offset_min * 60
}

/// Days since 1970-01-01 (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// (ISO 3166-1 numeric, names). Case-sensitive whole-word matches; longer names win, so
/// "South Sudan" is not also "Sudan". An empty code masks a phrase ("Latin America").
const COUNTRIES: &[(&str, &[&str])] = &[
    (
        "",
        &[
            "Latin America",
            "Latin American",
            "South America",
            "South American",
            "Central America",
            "North America",
            "North American",
            "Bank of America",
            "American Express",
            "American Airlines",
            "Native American",
            "Indian Ocean",
            "New Mexico",
            "New England Patriots",
            "Michael Jordan",
            "Washington Post",
        ],
    ),
    ("004", &["Afghanistan", "Afghan", "Kabul", "Taliban"]),
    ("008", &["Albania", "Albanian", "Tirana"]),
    ("012", &["Algeria", "Algerian", "Algiers"]),
    ("024", &["Angola", "Angolan", "Luanda"]),
    (
        "032",
        &[
            "Argentina",
            "Argentine",
            "Argentinian",
            "Buenos Aires",
            "Milei",
        ],
    ),
    ("051", &["Armenia", "Armenian", "Yerevan"]),
    (
        "036",
        &[
            "Australia",
            "Australian",
            "Canberra",
            "Sydney",
            "Melbourne",
            "RBA",
        ],
    ),
    ("040", &["Austria", "Austrian", "Vienna"]),
    ("031", &["Azerbaijan", "Azerbaijani", "Baku"]),
    ("048", &["Bahrain", "Bahraini", "Manama"]),
    ("050", &["Bangladesh", "Bangladeshi", "Dhaka"]),
    ("112", &["Belarus", "Belarusian", "Minsk", "Lukashenko"]),
    ("056", &["Belgium", "Belgian", "Brussels"]),
    ("068", &["Bolivia", "Bolivian", "La Paz"]),
    ("070", &["Bosnia", "Bosnian", "Sarajevo"]),
    (
        "076",
        &[
            "Brazil",
            "Brazilian",
            "Brasilia",
            "Sao Paulo",
            "São Paulo",
            "Rio de Janeiro",
            "Lula",
        ],
    ),
    ("100", &["Bulgaria", "Bulgarian", "Sofia"]),
    (
        "104",
        &["Myanmar", "Burma", "Burmese", "Yangon", "Naypyidaw"],
    ),
    ("116", &["Cambodia", "Cambodian", "Phnom Penh"]),
    ("120", &["Cameroon", "Cameroonian", "Yaounde"]),
    (
        "124",
        &["Canada", "Canadian", "Ottawa", "Toronto", "Bank of Canada"],
    ),
    ("148", &["Chad", "Chadian", "N'Djamena"]),
    ("152", &["Chile", "Chilean", "Santiago"]),
    (
        "156",
        &[
            "China",
            "Chinese",
            "Beijing",
            "Shanghai",
            "Shenzhen",
            "Xi Jinping",
            "PBOC",
        ],
    ),
    ("170", &["Colombia", "Colombian", "Bogota", "Bogotá"]),
    (
        "178",
        &["Republic of Congo", "Congo-Brazzaville", "Brazzaville"],
    ),
    (
        "180",
        &[
            "Democratic Republic of Congo",
            "Democratic Republic of the Congo",
            "DR Congo",
            "DRC",
            "Kinshasa",
            "Congo",
            "Congolese",
            "Goma",
        ],
    ),
    ("188", &["Costa Rica", "Costa Rican"]),
    ("191", &["Croatia", "Croatian", "Zagreb"]),
    ("192", &["Cuba", "Cuban", "Havana"]),
    ("196", &["Cyprus", "Cypriot", "Nicosia"]),
    ("203", &["Czech Republic", "Czechia", "Czech", "Prague"]),
    ("208", &["Denmark", "Danish", "Copenhagen"]),
    ("214", &["Dominican Republic", "Santo Domingo"]),
    ("218", &["Ecuador", "Ecuadorian", "Quito"]),
    ("818", &["Egypt", "Egyptian", "Cairo", "Suez"]),
    ("222", &["El Salvador", "Salvadoran", "Bukele"]),
    ("226", &["Equatorial Guinea"]),
    ("232", &["Eritrea", "Eritrean", "Asmara"]),
    ("233", &["Estonia", "Estonian", "Tallinn"]),
    ("231", &["Ethiopia", "Ethiopian", "Addis Ababa"]),
    ("246", &["Finland", "Finnish", "Helsinki"]),
    (
        "250",
        &["France", "French", "Paris", "Macron", "Elysee", "Élysée"],
    ),
    ("266", &["Gabon", "Gabonese", "Libreville"]),
    ("268", &["Tbilisi"]),
    (
        "276",
        &[
            "Germany",
            "German",
            "Berlin",
            "Frankfurt",
            "Bundesbank",
            "Bundestag",
        ],
    ),
    ("288", &["Ghana", "Ghanaian", "Accra"]),
    ("300", &["Greece", "Greek", "Athens"]),
    ("304", &["Greenland", "Greenlandic", "Nuuk"]),
    ("320", &["Guatemala", "Guatemalan"]),
    ("324", &["Guinea", "Guinean", "Conakry"]),
    ("624", &["Guinea-Bissau"]),
    ("332", &["Haiti", "Haitian", "Port-au-Prince"]),
    ("340", &["Honduras", "Honduran", "Tegucigalpa"]),
    ("344", &["Hong Kong", "Hang Seng"]),
    (
        "348",
        &["Hungary", "Hungarian", "Budapest", "Orban", "Orbán"],
    ),
    ("352", &["Iceland", "Icelandic", "Reykjavik"]),
    (
        "356",
        &[
            "India",
            "Indian",
            "New Delhi",
            "Delhi",
            "Mumbai",
            "Modi",
            "Sensex",
            "Nifty",
        ],
    ),
    ("360", &["Indonesia", "Indonesian", "Jakarta"]),
    ("364", &["Iran", "Iranian", "Tehran"]),
    ("368", &["Iraq", "Iraqi", "Baghdad"]),
    ("372", &["Ireland", "Irish", "Dublin"]),
    (
        "376",
        &[
            "Israel",
            "Israeli",
            "Jerusalem",
            "Tel Aviv",
            "Netanyahu",
            "IDF",
        ],
    ),
    ("380", &["Italy", "Italian", "Rome", "Milan", "Meloni"]),
    (
        "384",
        &["Ivory Coast", "Côte d'Ivoire", "Ivorian", "Abidjan"],
    ),
    ("388", &["Jamaica", "Jamaican", "Kingston"]),
    (
        "392",
        &[
            "Japan",
            "Japanese",
            "Tokyo",
            "Nikkei",
            "Bank of Japan",
            "BOJ",
        ],
    ),
    ("400", &["Jordan", "Jordanian", "Amman"]),
    ("398", &["Kazakhstan", "Kazakh", "Astana", "Almaty"]),
    ("404", &["Kenya", "Kenyan", "Nairobi"]),
    (
        "408",
        &["North Korea", "North Korean", "Pyongyang", "Kim Jong Un"],
    ),
    (
        "410",
        &[
            "South Korea",
            "South Korean",
            "Seoul",
            "Korea",
            "Korean",
            "Kospi",
        ],
    ),
    ("414", &["Kuwait", "Kuwaiti"]),
    ("417", &["Kyrgyzstan", "Kyrgyz", "Bishkek"]),
    ("418", &["Laos", "Lao", "Vientiane"]),
    ("428", &["Latvia", "Latvian", "Riga"]),
    ("422", &["Lebanon", "Lebanese", "Beirut", "Hezbollah"]),
    ("430", &["Liberia", "Liberian", "Monrovia"]),
    ("434", &["Libya", "Libyan", "Tripoli", "Benghazi"]),
    ("440", &["Lithuania", "Lithuanian", "Vilnius"]),
    ("442", &["Luxembourg"]),
    ("450", &["Madagascar", "Malagasy", "Antananarivo"]),
    ("454", &["Malawi", "Malawian", "Lilongwe"]),
    ("458", &["Malaysia", "Malaysian", "Kuala Lumpur"]),
    ("466", &["Mali", "Malian", "Bamako"]),
    (
        "484",
        &["Mexico", "Mexican", "Mexico City", "Sheinbaum", "Banxico"],
    ),
    ("498", &["Moldova", "Moldovan", "Chisinau"]),
    ("496", &["Mongolia", "Mongolian", "Ulaanbaatar"]),
    ("499", &["Montenegro", "Montenegrin", "Podgorica"]),
    ("504", &["Morocco", "Moroccan", "Rabat", "Casablanca"]),
    ("508", &["Mozambique", "Mozambican", "Maputo"]),
    ("516", &["Namibia", "Namibian", "Windhoek"]),
    ("524", &["Nepal", "Nepali", "Nepalese", "Kathmandu"]),
    ("528", &["Netherlands", "Dutch", "Amsterdam", "The Hague"]),
    ("554", &["New Zealand", "Wellington", "Auckland", "RBNZ"]),
    ("558", &["Nicaragua", "Nicaraguan", "Managua"]),
    ("562", &["Niger", "Niamey"]),
    (
        "566",
        &["Nigeria", "Nigerian", "Abuja", "Lagos", "Niger Delta"],
    ),
    ("578", &["Norway", "Norwegian", "Oslo"]),
    ("512", &["Oman", "Omani", "Muscat"]),
    (
        "586",
        &["Pakistan", "Pakistani", "Islamabad", "Karachi", "Lahore"],
    ),
    (
        "275",
        &[
            "Palestine",
            "Palestinian",
            "Palestinians",
            "Gaza",
            "West Bank",
            "Hamas",
            "Ramallah",
        ],
    ),
    ("591", &["Panama", "Panamanian"]),
    ("598", &["Papua New Guinea", "Port Moresby"]),
    ("600", &["Paraguay", "Paraguayan", "Asuncion"]),
    ("604", &["Peru", "Peruvian", "Lima"]),
    (
        "608",
        &["Philippines", "Philippine", "Filipino", "Manila", "Marcos"],
    ),
    ("616", &["Poland", "Polish", "Warsaw"]),
    ("620", &["Portugal", "Portuguese", "Lisbon"]),
    ("634", &["Qatar", "Qatari", "Doha"]),
    ("642", &["Romania", "Romanian", "Bucharest"]),
    (
        "643",
        &[
            "Russia", "Russian", "Russians", "Moscow", "Kremlin", "Putin",
        ],
    ),
    ("646", &["Rwanda", "Rwandan", "Kigali"]),
    (
        "682",
        &["Saudi Arabia", "Saudi", "Saudis", "Riyadh", "Aramco"],
    ),
    ("686", &["Senegal", "Senegalese", "Dakar"]),
    ("688", &["Serbia", "Serbian", "Belgrade"]),
    ("694", &["Sierra Leone", "Freetown"]),
    ("702", &["Singapore", "Singaporean"]),
    ("703", &["Slovakia", "Slovak", "Bratislava"]),
    ("705", &["Slovenia", "Slovenian", "Ljubljana"]),
    ("706", &["Somalia", "Somali", "Mogadishu", "Al-Shabaab"]),
    (
        "710",
        &[
            "South Africa",
            "South African",
            "Pretoria",
            "Johannesburg",
            "Cape Town",
        ],
    ),
    ("728", &["South Sudan", "South Sudanese", "Juba"]),
    ("724", &["Spain", "Spanish", "Madrid", "Barcelona"]),
    ("144", &["Sri Lanka", "Sri Lankan", "Colombo"]),
    ("729", &["Sudan", "Sudanese", "Khartoum", "Darfur", "RSF"]),
    ("752", &["Sweden", "Swedish", "Stockholm"]),
    (
        "756",
        &["Switzerland", "Swiss", "Bern", "Zurich", "Geneva", "SNB"],
    ),
    ("760", &["Syria", "Syrian", "Damascus", "Aleppo"]),
    ("158", &["Taiwan", "Taiwanese", "Taipei"]),
    ("762", &["Tajikistan", "Tajik", "Dushanbe"]),
    ("834", &["Tanzania", "Tanzanian", "Dodoma", "Dar es Salaam"]),
    ("764", &["Thailand", "Thai", "Bangkok"]),
    ("788", &["Tunisia", "Tunisian", "Tunis"]),
    (
        "792",
        &[
            "Turkey", "Türkiye", "Turkish", "Ankara", "Istanbul", "Erdogan", "Erdoğan",
        ],
    ),
    ("795", &["Turkmenistan", "Turkmen", "Ashgabat"]),
    ("800", &["Uganda", "Ugandan", "Kampala"]),
    (
        "804",
        &[
            "Ukraine",
            "Ukrainian",
            "Ukrainians",
            "Kyiv",
            "Kiev",
            "Kharkiv",
            "Odesa",
            "Zelensky",
            "Zelenskyy",
        ],
    ),
    (
        "784",
        &[
            "United Arab Emirates",
            "UAE",
            "Emirati",
            "Dubai",
            "Abu Dhabi",
        ],
    ),
    (
        "826",
        &[
            "United Kingdom",
            "UK",
            "U.K.",
            "Britain",
            "British",
            "London",
            "England",
            "Scotland",
            "Scottish",
            "Wales",
            "Welsh",
            "Northern Ireland",
            "Downing Street",
            "Bank of England",
            "FTSE",
        ],
    ),
    (
        "840",
        &[
            "United States",
            "US",
            "U.S.",
            "USA",
            "America",
            "American",
            "Americans",
            "Washington",
            "White House",
            "Pentagon",
            "Congress",
            "Federal Reserve",
            "Fed",
            "Trump",
        ],
    ),
    ("858", &["Uruguay", "Uruguayan", "Montevideo"]),
    ("860", &["Uzbekistan", "Uzbek", "Tashkent"]),
    ("862", &["Venezuela", "Venezuelan", "Caracas", "Maduro"]),
    (
        "704",
        &["Vietnam", "Vietnamese", "Hanoi", "Ho Chi Minh City"],
    ),
    ("887", &["Yemen", "Yemeni", "Sanaa", "Houthi", "Houthis"]),
    ("894", &["Zambia", "Zambian", "Lusaka"]),
    ("716", &["Zimbabwe", "Zimbabwean", "Harare"]),
];

/// ISO numeric codes of every country `text` names, in order of first appearance.
pub fn tag_countries(text: &str) -> Vec<String> {
    let mut names: Vec<(&str, &str)> = COUNTRIES
        .iter()
        .flat_map(|(code, names)| names.iter().map(move |n| (*n, *code)))
        .collect();
    names.sort_by_key(|(n, _)| std::cmp::Reverse(n.len()));
    let mut work: Vec<char> = text.chars().collect();
    let mut found: Vec<(usize, &str)> = Vec::new();
    for (name, code) in names {
        let pat: Vec<char> = name.chars().collect();
        let mut i = 0;
        while i + pat.len() <= work.len() {
            let boundary_before = i == 0 || !work[i - 1].is_alphanumeric();
            let boundary_after = work.get(i + pat.len()).is_none_or(|c| !c.is_alphanumeric());
            if boundary_before && boundary_after && work[i..i + pat.len()] == pat[..] {
                if !code.is_empty() {
                    found.push((i, code));
                }
                for c in &mut work[i..i + pat.len()] {
                    *c = ' ';
                }
                i += pat.len();
            } else {
                i += 1;
            }
        }
    }
    found.sort_by_key(|(i, _)| *i);
    let mut out: Vec<String> = Vec::new();
    for (_, code) in found {
        if !out.iter().any(|c| c == code) {
            out.push(code.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_countries_by_whole_word_and_longest_name() {
        assert_eq!(
            tag_countries("South Sudan and Sudan sign deal"),
            vec!["728", "729"]
        );
        assert_eq!(
            tag_countries("North Korea fires missile toward Japan"),
            vec!["408", "392"]
        );
        assert_eq!(
            tag_countries("Latin American stocks rally; Brazil leads"),
            vec!["076"]
        );
        assert_eq!(
            tag_countries("US-China talks resume in Geneva"),
            vec!["840", "156", "756"]
        );
        assert!(
            tag_countries("thus the fed us").is_empty(),
            "case-sensitive, whole words"
        );
        assert_eq!(tag_countries("Nigeria's oil output"), vec!["566"]);
        assert_eq!(
            tag_countries("Kyiv says Russian drones hit Odesa"),
            vec!["804", "643"]
        );
    }

    #[test]
    fn parses_rss_items_with_cdata_entities_and_dates() {
        let xml = r#"<rss><channel><title>Feed</title>
          <item><title><![CDATA[Iran &amp; Israel trade strikes]]></title>
            <description><![CDATA[<p>Oil jumps 4%.</p>]]></description>
            <link>https://example.org/a</link><pubDate>Wed, 09 Dec 2026 12:02:11 +0000</pubDate></item>
          <item><title>Fed holds rates</title><link>https://example.org/b</link>
            <pubDate>Tue, 8 Dec 2026 15:00:00 EST</pubDate></item>
        </channel></rss>"#;
        let v = parse_rss(xml, "Test", "world");
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].title, "Iran & Israel trade strikes");
        assert_eq!(v[0].summary, "Oil jumps 4%.");
        assert_eq!(v[0].countries, vec!["364", "376"]);
        assert_eq!(v[0].published, 1_796_817_731);
        assert_eq!(v[1].published, rfc2822("Tue, 08 Dec 2026 20:00:00 GMT"));
        assert_eq!(v[1].countries, vec!["840"]);
        assert_eq!(v[0].id.len(), 16);
    }

    #[test]
    fn severity_ranks_war_and_disasters_above_routine_and_advice() {
        let war = severity("Missile strikes kill 120 as troops invade border city", "");
        let quake = severity(
            "Earthquake leaves dozens dead",
            "Rescue teams search the rubble.",
        );
        let fed = severity("Fed signals rate hike as inflation persists", "");
        let routine = severity("Apple shares rise after product event", "");
        let advice = severity("I'm 68 and retired. Should I buy bonds?", "");
        let plain = severity("Company opens new office", "");
        assert!(war >= 9, "war {war}");
        assert!(quake >= 7, "quake {quake}");
        assert!((3..=6).contains(&fed), "fed {fed}");
        assert!(routine <= 2, "routine {routine}");
        assert_eq!((advice, plain), (0, 0));
        assert!(war > quake && quake > fed && fed > routine);
        // Word starts only: "warm" is not "war", "deadline" is not "dead".
        assert_eq!(severity("Warm weather and a deadline", ""), 0);
        // A big move adds to an alarming headline.
        assert!(
            severity("Stocks plunge 12% in market rout", "")
                > severity("Stocks plunge in market rout", "")
        );
    }

    #[test]
    fn stories_carried_by_several_sources_score_higher() {
        let a = |t: &str, src: &str, l: &str| {
            item(t.into(), String::new(), l.into(), src, 1, "world", vec![])
        };
        let m = merge(vec![
            a(
                "Protesters clash with police outside parliament building",
                "BBC World",
                "https://b/1",
            ),
            a(
                "Police clash with protesters outside parliament building again",
                "Al Jazeera",
                "https://a/1",
            ),
            a(
                "Farmers gather near a regional office",
                "CNBC",
                "https://c/1",
            ),
        ]);
        let solo = severity("Farmers gather near a regional office", "");
        let bbc = m.iter().find(|x| x.source == "BBC World").unwrap();
        assert_eq!(bbc.severity, severity(&bbc.title, "") + 1);
        assert_eq!(
            m.iter().find(|x| x.source == "CNBC").unwrap().severity,
            solo
        );
    }

    #[test]
    fn merge_dedupes_and_sorts_newest_first() {
        let a = |t: &str, l: &str, p: i64, tk: &[&str]| NewsItem {
            title: t.into(),
            link: l.into(),
            published: p,
            tickers: tk.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        let m = merge(vec![
            a("Old", "https://x/1", 1, &[]),
            a("New", "https://x/2", 3, &["SPY"]),
            a("new", "https://x/3", 2, &["QQQ"]),
            a("Old again", "https://x/1", 0, &[]),
        ]);
        assert_eq!(
            m.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(),
            ["New", "Old"]
        );
        assert_eq!(m[0].tickers, ["SPY", "QQQ"]);
    }
}
