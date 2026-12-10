//! Agent profiles: every agent (trading crew and research crew) with its skill file,
//! specialties, context usage, track record and contributions. Read-only.

use bm_core::{OrderStatus, Side};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::AppService;

/// Context window of the research models (Claude's standard window).
const MAX_CONTRIBUTIONS: usize = 40;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProfileStat {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Contribution {
    /// Unix seconds.
    #[ts(type = "number")]
    pub at: i64,
    /// `doc` for a Library sheet, `order` for a paper order, else the blackboard post kind.
    pub kind: String,
    pub title: String,
    pub detail: String,
    /// Library document id (kind `doc`).
    pub doc_id: Option<String>,
    /// The document's current 0-100 rating (kind `doc`).
    pub rating: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AgentProfile {
    pub id: String,
    pub name: String,
    /// `trading` or `research`.
    pub team: String,
    pub role: String,
    pub model: String,
    /// Empty for the trading crew (the CLI default).
    pub effort: String,
    pub lead: bool,
    pub enabled: bool,
    pub status: String,
    /// Tags from the skill file's Specialties section.
    pub specialties: Vec<String>,
    /// The agent's skill file (its CLAUDE.md), markdown.
    pub skill: String,
    /// Context the model read on its latest turn, and the window it counts against.
    pub context_tokens: u64,
    pub context_cap: u64,
    /// What `tokens` counts: tokens today (trading) or lifetime tokens (research).
    pub tokens_label: String,
    pub tokens: u64,
    pub stats: Vec<ProfileStat>,
    /// Newest first.
    pub contributions: Vec<Contribution>,
}

fn stat(label: &str, value: impl Into<String>) -> ProfileStat {
    ProfileStat {
        label: label.into(),
        value: value.into(),
    }
}

fn clip(s: &str, n: usize) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= n {
        s
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>())
    }
}

impl AppService {
    pub fn profiles(&self) -> Vec<AgentProfile> {
        let mut out = self.trading_profiles();
        out.extend(self.research_profiles());
        out
    }

    fn trading_profiles(&self) -> Vec<AgentProfile> {
        let board = bm_agents::Blackboard::open(self.board_path.clone()).recent(2000);
        let broker = self.broker();
        self.agents()
            .into_iter()
            .map(|a| {
                let orders = broker.orders(Some(&a.id), 500);
                let filled = orders
                    .iter()
                    .filter(|o| o.status == OrderStatus::Filled)
                    .count();
                let posts: Vec<_> = board.iter().filter(|p| p.author == a.id).collect();
                let proposals = posts.iter().filter(|p| p.kind == "proposal").count();
                let mut stats = Vec::new();
                if let Some(acct) = broker.account(&a.id) {
                    let pnl = acct.equity - acct.starting_cash;
                    stats.push(stat("Paper equity", format!("${:.0}", acct.equity)));
                    stats.push(stat(
                        "P&L",
                        format!(
                            "{}${:.0} ({:+.2}%)",
                            if pnl < 0.0 { "-" } else { "+" },
                            pnl.abs(),
                            100.0 * pnl / acct.starting_cash.max(1.0)
                        ),
                    ));
                    stats.push(stat("Open positions", acct.positions.len().to_string()));
                }
                stats.push(stat(
                    "Orders filled",
                    format!("{filled} of {}", orders.len()),
                ));
                stats.push(stat("Proposals", proposals.to_string()));
                stats.push(stat("Blackboard posts", posts.len().to_string()));
                stats.push(stat("Session rotations", a.rotations.to_string()));

                let mut contributions: Vec<Contribution> = orders
                    .iter()
                    .map(|o| {
                        let legs: Vec<String> = o
                            .request
                            .legs
                            .iter()
                            .map(|l| {
                                format!(
                                    "{} {} {}",
                                    if l.side == Side::Buy { "buy" } else { "sell" },
                                    l.qty,
                                    l.instrument.symbol()
                                )
                            })
                            .collect();
                        Contribution {
                            at: o.at_ms / 1000,
                            kind: "order".into(),
                            title: format!(
                                "{} ({})",
                                legs.join(", "),
                                match o.status {
                                    OrderStatus::Filled => "filled",
                                    OrderStatus::Rejected => "rejected",
                                }
                            ),
                            detail: clip(&o.request.rationale, 240),
                            ..Default::default()
                        }
                    })
                    .collect();
                contributions.extend(posts.iter().map(|p| Contribution {
                    at: p.at_ms / 1000,
                    kind: p.kind.clone(),
                    // A post has no title of its own: its text is the contribution.
                    detail: clip(&p.text.replace("**", ""), 400),
                    ..Default::default()
                }));
                contributions.sort_by_key(|c| std::cmp::Reverse(c.at));
                contributions.truncate(MAX_CONTRIBUTIONS);

                AgentProfile {
                    specialties: bm_agents::specialties(&a.id),
                    skill: bm_agents::skill(&a.id).into(),
                    team: "trading".into(),
                    role: a.role.clone(),
                    model: a.model.clone(),
                    enabled: true,
                    status: format!("{:?}", a.status).to_lowercase(),
                    context_tokens: a.context_tokens,
                    context_cap: a.context_cap,
                    tokens_label: "Tokens today".into(),
                    tokens: a.tokens_today,
                    stats,
                    contributions,
                    id: a.id,
                    name: a.name,
                    ..Default::default()
                }
            })
            .collect()
    }

    fn research_profiles(&self) -> Vec<AgentProfile> {
        let docs = self.research.library().list();
        self.research
            .agents()
            .into_iter()
            .map(|a| {
                // The lead authors no sheets: it reviews and publishes every one of them.
                let mine: Vec<_> = docs
                    .iter()
                    .filter(|d| a.lead || d.author == a.id)
                    .collect();
                let label = if a.lead {
                    "Sheets reviewed"
                } else {
                    "Sheets published"
                };
                let mut stats = vec![stat(label, mine.len().to_string())];
                if !mine.is_empty() {
                    let avg = mine.iter().map(|d| f64::from(d.rating)).sum::<f64>()
                        / mine.len() as f64;
                    stats.push(stat("Average rating", format!("{avg:.0} / 100")));
                    if let Some(best) = mine.iter().max_by_key(|d| d.rating) {
                        stats.push(stat(
                            "Best sheet",
                            format!("{} / 100: {}", best.rating, clip(&best.title, 60)),
                        ));
                    }
                    let beat = mine.iter().filter(|d| d.cagr >= d.benchmark_cagr).count();
                    stats.push(stat(
                        "Beat buy-and-hold",
                        format!("{beat} of {}", mine.len()),
                    ));
                }
                stats.push(stat("Turns", a.turns.to_string()));
                stats.push(stat("Model", format!("{} / {}", a.model, a.effort)));
                let contributions = mine
                    .iter()
                    .take(MAX_CONTRIBUTIONS)
                    .map(|d| Contribution {
                        at: d.created_at,
                        kind: if a.lead { "review" } else { "doc" }.into(),
                        title: if a.lead {
                            format!("{} (by {})", d.title, d.author_name)
                        } else {
                            d.title.clone()
                        },
                        detail: format!(
                            "{} on {} · {} to {} · CAGR {:.1}% (B&H {:.1}%) · Sharpe {:.2} · max DD {:.1}%",
                            d.strategy_name,
                            d.symbols.join(", "),
                            d.start,
                            d.end,
                            d.cagr * 100.0,
                            d.benchmark_cagr * 100.0,
                            d.sharpe,
                            d.max_drawdown * 100.0
                        ),
                        doc_id: Some(d.id.clone()),
                        rating: Some(d.rating),
                    })
                    .collect();
                AgentProfile {
                    specialties: bm_agents::specialties(&a.id),
                    skill: bm_agents::skill(&a.id).into(),
                    team: "research".into(),
                    role: a.role.clone(),
                    model: a.model.clone(),
                    effort: a.effort.clone(),
                    lead: a.lead,
                    enabled: a.enabled,
                    status: a.status.clone(),
                    context_tokens: a.context_tokens,
                    context_cap: if a.context_cap > 0 { a.context_cap } else { bm_agents::RESEARCH_CONTEXT },
                    tokens_label: "Lifetime tokens".into(),
                    tokens: a.total_tokens,
                    stats,
                    contributions,
                    id: a.id,
                    name: a.name,
                }
            })
            .collect()
    }
}
