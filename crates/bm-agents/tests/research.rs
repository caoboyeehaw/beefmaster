//! Offline research-crew tests with a fake runner and fake backtest tools.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use bm_agents::{
    ratings, viability, AgentPatch, DocMetrics, Limits, ResearchCrew, ResearchDoc, ResearchTools,
    Runner, TurnOutput, TurnRequest, Usage,
};
use serde_json::{json, Value};

struct Tools {
    calls: Mutex<Vec<Value>>,
}

impl ResearchTools for Tools {
    fn backtest(&self, req: &Value) -> Value {
        self.calls.lock().unwrap().push(req.clone());
        if req["strategy"] == "nope" {
            return json!({"error": "unknown strategy `nope`"});
        }
        let m = json!({"cagr":0.09,"total_return":0.3,"sharpe":0.8,"sortino":1.1,"max_drawdown":0.15,
            "calmar":0.6,"vol":0.12,"win_rate":0.55,"profit_factor":1.4,"exposure":0.7,"trades":14});
        json!({
            "strategy": req["strategy"], "name": "SMA crossover", "symbols": req["symbols"],
            "benchmark_symbol": "SPY", "start": "2021-01-04", "end": "2025-01-03",
            "params": {"fast": 20.0}, "synthetic": false,
            "metrics": m, "benchmark_metrics": {"cagr": 0.11, "sharpe": 0.7, "max_drawdown": 0.25},
            "is_metrics": m, "oos_metrics": m, "split_date": "2024-01-02",
            "t": (0..1000).map(|i| 1_609_459_200 + i * 86_400).collect::<Vec<i64>>(),
            "equity": (0..1000).map(|i| 100_000.0 + i as f64 * 40.0).collect::<Vec<f64>>(),
            "benchmark": (0..1000).map(|i| 100_000.0 + i as f64 * 50.0).collect::<Vec<f64>>(),
        })
    }
    fn catalog(&self) -> Value {
        json!([{"id":"sma_cross","name":"SMA crossover","category":"equity","params":[{"key":"fast","default":20,"min":5,"max":100}],
                "required_symbols":["SPY"],"min_symbols":1,"max_symbols":1}])
    }
}

struct Fake {
    seen: Mutex<Vec<TurnRequest>>,
    /// Make the lead's review turn fail.
    break_review: bool,
}

struct Shared(Arc<Fake>);

impl Runner for Shared {
    fn run(&self, req: &TurnRequest) -> Result<TurnOutput, String> {
        self.0.seen.lock().unwrap().push(req.clone());
        let p = &req.prompt;
        let text = if p.contains("RESEARCH ROUND - PLAN") {
            r#"```json
{"plan":"test trend","assignments":[
 {"agent":"research-2","hypothesis":"20/50 trend works"},
 {"agent":"research-3","hypothesis":"fast cross fails"},
 {"agent":"research-4","hypothesis":"disabled agent must be ignored"}]}
```"#
                .to_string()
        } else if p.contains("TEST REQUEST") {
            r#"```json
{"backtests":[
 {"strategy":"sma_cross","symbols":["SPY"],"params":{"fast":20},"start":"2021-01-04","end":"2025-01-03"},
 {"strategy":"nope","symbols":["SPY"]},
 {"strategy":"sma_cross","symbols":["QQQ"]},
 {"strategy":"sma_cross","symbols":["IWM"]},
 {"strategy":"sma_cross","symbols":["DIA"]}]}
```"#
                .to_string()
        } else if p.contains("WRITE-UP") {
            r#"```json
{"findings":[{"backtest":0,"title":"Trend on SPY","writeup":"It trails buy-and-hold slightly (9% vs 11%).","caveats":["one regime"],"sources":[{"title":"Faber (2007), A Quantitative Approach to Tactical Asset Allocation","url":"https://example.com/faber"},{"title":"Bad url","url":"javascript:alert(1)"}]},
             {"backtest":1,"title":"points at the failed run","writeup":"must be dropped"}]}
```"#
                .to_string()
        } else if self.0.break_review {
            return Ok(TurnOutput {
                is_error: true,
                error: Some("model `opus` is not available on your plan".into()),
                ..Default::default()
            });
        } else {
            r#"```json
{"summary":"ok","publish":[{"finding":"research-2/0","note":"Trust the numbers, not the story."},{"finding":"team-1/0","note":"Team paper."}]}
```"#
                .to_string()
        };
        Ok(TurnOutput {
            session_id: Some("s".into()),
            text,
            usage: Usage {
                input_tokens: 1000,
                output_tokens: 200,
                ..Default::default()
            },
            context_tokens: 1000,
            is_error: false,
            error: None,
        })
    }
}

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("bm-research-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn crew(name: &str, break_review: bool) -> (ResearchCrew, Arc<Fake>) {
    let fake = Arc::new(Fake {
        seen: Mutex::new(vec![]),
        break_review,
    });
    (
        ResearchCrew::with_runner(dir(name), Box::new(Shared(fake.clone()))),
        fake,
    )
}

fn tools() -> Tools {
    Tools {
        calls: Mutex::new(vec![]),
    }
}

#[test]
fn defaults_five_enabled_lead_opus_medium_zefa_opus_max() {
    let (c, _) = crew("defaults", false);
    let a = c.agents();
    assert_eq!(a.len(), 7);
    assert_eq!(a.iter().filter(|x| x.enabled).count(), 5);
    assert!(a[0].lead && a[0].enabled && a[0].model == "opus" && a[0].effort == "medium");
    let z = &a[6];
    assert!(z.name == "Zefa" && z.enabled && !z.lead && z.model == "opus" && z.effort == "max");
    for r in &a[1..6] {
        assert_eq!((r.model.as_str(), r.effort.as_str()), ("sonnet", "high"));
        assert!(!r.lead);
    }
    assert!(a[1].enabled && a[2].enabled && !a[3].enabled && !a[4].enabled && a[5].enabled);
    assert_eq!(a[5].name, "Strike");
    assert_eq!(a[3].status, "disabled");
}

#[test]
fn config_persists_and_validates() {
    let d = dir("persist");
    let mk = || {
        ResearchCrew::with_runner(
            d.clone(),
            Box::new(Shared(Arc::new(Fake {
                seen: Mutex::new(vec![]),
                break_review: false,
            }))),
        )
    };
    let c = mk();
    c.set_agent(
        "research-4",
        AgentPatch {
            enabled: Some(true),
            model: Some("haiku".into()),
            effort: Some("low".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(c
        .set_agent(
            "research-4",
            AgentPatch {
                model: Some("gpt".into()),
                ..Default::default()
            }
        )
        .is_err());
    assert!(c
        .set_agent(
            "research-4",
            AgentPatch {
                effort: Some("extreme".into()),
                ..Default::default()
            }
        )
        .is_err());
    assert!(c.set_agent("nobody", AgentPatch::default()).is_err());
    let c2 = mk();
    let a = &c2.agents()[3];
    assert!(a.enabled && a.model == "haiku" && a.effort == "low");
}

#[test]
fn round_publishes_a_document_with_pdf_and_uses_per_agent_model_effort() {
    let (c, fake) = crew("round", false);
    let t = tools();
    let st = c.run_round("find trend ideas", &t).unwrap();
    assert!(!st.running && st.error.is_none());
    assert_eq!(st.docs.len(), 1);

    // Disabled agents never got a turn; the three enabled ones did.
    let seen = fake.seen.lock().unwrap();
    assert!(seen
        .iter()
        .all(|r| !r.system.contains("You are Rook,") && !r.system.contains("You are Ember,")));
    let atlas: Vec<_> = seen
        .iter()
        .filter(|r| r.system.contains("You are Atlas,"))
        .collect();
    assert_eq!(atlas.len(), 2, "plan + review");
    assert!(atlas
        .iter()
        .all(|r| r.model.as_deref() == Some("opus") && r.effort.as_deref() == Some("medium")));
    let quill: Vec<_> = seen
        .iter()
        .filter(|r| r.system.contains("You are Quill,"))
        .collect();
    assert_eq!(quill.len(), 2, "test request + write-up");
    assert!(quill
        .iter()
        .all(|r| r.model.as_deref() == Some("sonnet") && r.effort.as_deref() == Some("high")));
    assert!(seen.iter().all(|r| r.resume.is_none()));
    // Every turn opens with the agent's own skill file.
    assert!(atlas
        .iter()
        .all(|r| r.prompt.starts_with("== YOUR SKILL FILE") && r.prompt.contains("# Atlas")));
    assert!(quill.iter().all(|r| r.prompt.contains("# Quill")));
    // Context size and lifetime counters are tracked per agent.
    let q = &c.agents()[1];
    assert_eq!((q.turns, q.total_tokens, q.context_tokens), (2, 2400, 1000));
    // The roster given to the lead lists only enabled researchers.
    let plan = &atlas[0].prompt;
    assert!(
        plan.contains("research-2") && plan.contains("research-3") && !plan.contains("research-4")
    );

    // Every enabled researcher works the round, even the two the lead skipped (they take the
    // goal itself). Bounded: at most 3 backtests each (4 researchers x 3).
    assert_eq!(t.calls.lock().unwrap().len(), 12);
    assert_eq!(st.steps_done, st.steps_total);
    assert_eq!(st.phase_secs.iter().filter(|p| p.took.is_some()).count(), 5);

    // The document: numbers from the backtest, words from the agent, review from the lead.
    let doc = c.library().get(&st.docs[0]).unwrap();
    assert_eq!(doc.author, "research-2");
    assert_eq!(doc.author_model, "sonnet/high");
    assert_eq!(doc.title, "Trend on SPY");
    assert_eq!(doc.strategy, "sma_cross");
    assert!((doc.metrics.cagr - 0.09).abs() < 1e-12);
    // Sources: the data per symbol and the method (derived), then the author's references.
    let kinds: Vec<&str> = doc.sources.iter().map(|s| s.kind.as_str()).collect();
    assert_eq!(kinds, ["data", "method", "reference", "reference"]);
    assert!(
        doc.sources[0].title.contains("SPY")
            && doc.sources[0]
                .url
                .as_deref()
                .unwrap()
                .contains("finance.yahoo.com")
    );
    assert!(doc.sources[2].title.starts_with("Faber (2007)"));
    assert_eq!(doc.sources[3].url, None, "only https urls are kept");
    // The app opens only urls a paper cites.
    let lib = c.library();
    assert!(lib.cites("https://finance.yahoo.com/quote/SPY/history"));
    assert!(lib.cites("https://example.com/faber"));
    assert!(!lib.cites("https://example.com/other"));
    assert!(!lib.cites("https://finance.yahoo.com/quote/a b/history"));
    // An older paper without sources gets them when opened.
    let mut old = doc.clone();
    old.id = "old-paper".into();
    old.sources.clear();
    let path = std::env::temp_dir()
        .join(format!("bm-research-round-{}", std::process::id()))
        .join("docs/old-paper.json");
    std::fs::write(&path, serde_json::to_string(&old).unwrap()).unwrap();
    let back = c.library().get("old-paper").unwrap();
    assert_eq!(back.sources.len(), 2);
    assert!(std::fs::read_to_string(&path)
        .unwrap()
        .contains("Yahoo Finance daily bars"));
    assert!((doc.benchmark_metrics.cagr - 0.11).abs() < 1e-12);
    assert!(doc.oos_metrics.is_some() && doc.split_date.as_deref() == Some("2024-01-02"));
    assert!(
        doc.t.len() <= 241 && doc.t.len() == doc.equity.len() && doc.t.len() == doc.benchmark.len()
    );
    assert_eq!(doc.t.last(), Some(&(1_609_459_200 + 999 * 86_400)));
    assert_eq!(
        doc.review.as_deref(),
        Some("Trust the numbers, not the story.")
    );
    let pdf = std::fs::read(c.library().pdf_path(&doc.id)).unwrap();
    assert!(pdf.starts_with(b"%PDF-1.4") && pdf.len() > 2000);
    let listed = c.library().list();
    assert_eq!(listed.len(), 2, "this paper and the old one");
    assert!(listed.iter().any(|d| d.id == doc.id));
    assert!(st
        .lines
        .iter()
        .any(|l| l.kind == "backtest" && l.text.contains("failed")));
    assert!(st.tokens > 0 && st.tokens < st.token_budget);
}

#[test]
fn disabled_lead_or_no_researcher_is_a_clear_error() {
    let (c, _) = crew("nolead", false);
    c.set_agent(
        "research-1",
        AgentPatch {
            enabled: Some(false),
            ..Default::default()
        },
    )
    .unwrap();
    let e = c.run_round("x", &tools()).unwrap_err();
    assert!(e.contains("lead") && e.contains("disabled"), "{e}");

    let (c, _) = crew("noteam", false);
    for id in ["research-2", "research-3", "research-6", "research-7"] {
        c.set_agent(
            id,
            AgentPatch {
                enabled: Some(false),
                ..Default::default()
            },
        )
        .unwrap();
    }
    assert!(c
        .run_round("x", &tools())
        .unwrap_err()
        .contains("at least one researcher"));
    assert!(c.run_round("  ", &tools()).is_err());
}

#[test]
fn cli_error_is_surfaced_on_the_agent_and_review_failure_falls_back() {
    let (c, _) = crew("review", true);
    let st = c.run_round("go", &tools()).unwrap();
    // Lead review failed (model unavailable): findings are published, marked unreviewed.
    assert_eq!(st.docs.len(), 4, "one finding per enabled researcher");
    for id in &st.docs {
        assert!(c
            .library()
            .get(id)
            .unwrap()
            .review
            .unwrap()
            .starts_with("Not reviewed"));
    }
    let lead = &c.agents()[0];
    assert_eq!(lead.status, "error");
    assert!(
        lead.last_error.contains("not available") && lead.last_error.contains("switch this agent")
    );
    // Switching the model clears the error.
    let a = c
        .set_agent(
            "research-1",
            AgentPatch {
                model: Some("sonnet".into()),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(a[0].last_error.is_empty());
}

#[test]
fn token_budget_stops_the_round() {
    let fake = Arc::new(Fake {
        seen: Mutex::new(vec![]),
        break_review: false,
    });
    let mut c = ResearchCrew::with_runner(dir("budget"), Box::new(Shared(fake)));
    c.set_limits(Limits {
        round_token_budget: 1000,
        ..Limits::default()
    });
    // The plan turn alone spends 1200 tokens, so the next turn must refuse.
    let e = c.run_round("go", &tools()).unwrap_err();
    assert!(
        e.contains("no usable findings") || e.contains("budget"),
        "{e}"
    );
    assert!(c.status().lines.iter().any(|l| l.text.contains("budget")));
}

#[test]
fn library_rejects_path_traversal() {
    let (c, _) = crew("trav", false);
    assert!(c.library().get("../agents").is_err());
    assert!(c.library().get("a/b").is_err());
}

fn sheet(sharpe: f64, oos: f64, bh: f64, dd: f64, trades: u32) -> ResearchDoc {
    let m = |s: f64| DocMetrics {
        sharpe: s,
        max_drawdown: dd,
        trades,
        ..Default::default()
    };
    ResearchDoc {
        metrics: m(sharpe),
        benchmark_metrics: DocMetrics {
            sharpe: bh,
            ..Default::default()
        },
        is_metrics: Some(m(sharpe)),
        oos_metrics: Some(m(oos)),
        ..Default::default()
    }
}

#[test]
fn ratings_scale_to_the_best_and_adapt() {
    let good = sheet(1.25, 1.19, 0.28, 0.13, 66);
    let ok = sheet(0.6, 0.5, 0.4, 0.37, 40);
    let few_trades = sheet(1.25, 1.19, 0.28, 0.13, 3);
    let loser = sheet(-0.4, -0.6, 0.5, 0.3, 30);
    let raw: Vec<f64> = [&good, &ok, &few_trades, &loser]
        .iter()
        .map(|d| viability(d))
        .collect();
    let r = ratings(&raw);
    assert_eq!(r[0], 100, "{r:?}");
    assert!(r[1] < r[0] && r[2] < r[0] && r[1] > 0, "{r:?}");
    assert_eq!(r[3], 0);
    // Remove the best: the next one becomes 100 (the scale adapts to the Library).
    let r2 = ratings(&raw[1..]);
    assert_eq!(r2.iter().copied().max(), Some(100));
    assert!(r2[0] > r[1]);
    assert_eq!(ratings(&[0.0, 0.0]), vec![0, 0]);
}

#[test]
fn library_list_carries_ratings() {
    let (c, _) = crew("rated", false);
    for (id, d) in [
        ("a", sheet(1.2, 1.1, 0.3, 0.1, 50)),
        ("b", sheet(0.5, 0.4, 0.3, 0.3, 50)),
    ] {
        c.library()
            .save(&ResearchDoc { id: id.into(), ..d })
            .unwrap();
    }
    let l = c.library().list();
    let get = |id: &str| l.iter().find(|d| d.id == id).unwrap().rating;
    assert_eq!(get("a"), 100);
    assert!(get("b") > 0 && get("b") < 100);
}

#[test]
fn a_team_writes_one_paper_with_roles_and_individuals_write_their_own() {
    let (c, fake) = crew("teams", false);
    let t = tools();
    // Quill (research-2) and Sage (research-3) form team 1: Sage is the lead author.
    let team = |id: &str, role: &str| {
        c.set_agent(
            id,
            AgentPatch {
                team: Some(1),
                team_role: Some(role.into()),
                ..Default::default()
            },
        )
        .unwrap();
    };
    team("research-2", "technical");
    team("research-3", "lead-author");
    assert!(c
        .set_agent(
            "research-1",
            AgentPatch {
                team: Some(1),
                ..Default::default()
            }
        )
        .is_err());
    assert!(c
        .set_agent(
            "research-2",
            AgentPatch {
                team: Some(10),
                ..Default::default()
            }
        )
        .is_err());
    assert!(c
        .set_agent(
            "research-2",
            AgentPatch {
                team_role: Some("wizard".into()),
                ..Default::default()
            }
        )
        .is_err());
    let st = c.run_round("find trend ideas", &t).unwrap();
    assert!(st.error.is_none());
    let seen = fake.seen.lock().unwrap();
    // The plan lists the team as one unit with its roles, plus the two individuals.
    let plan = seen
        .iter()
        .find(|r| r.prompt.contains("RESEARCH ROUND - PLAN"))
        .unwrap();
    assert!(
        plan.prompt.contains("\"unit\":\"team-1\"") && plan.prompt.contains("Technical analyst")
    );
    assert!(
        plan.prompt.contains("\"unit\":\"research-6\"")
            && plan.prompt.contains("\"unit\":\"research-7\"")
    );
    // Both members request tests, told their team and role; only the lead author writes.
    let asks: Vec<_> = seen
        .iter()
        .filter(|r| r.prompt.contains("TEST REQUEST"))
        .collect();
    assert_eq!(asks.len(), 4);
    let quill = asks
        .iter()
        .find(|r| r.system.contains("You are Quill,"))
        .unwrap();
    assert!(quill
        .prompt
        .contains("You are on Team 1 with Sage (Lead author)"));
    assert!(quill.prompt.contains("Your role: Technical analyst"));
    let writes: Vec<_> = seen
        .iter()
        .filter(|r| r.prompt.contains("WRITE-UP"))
        .collect();
    assert_eq!(
        writes.len(),
        3,
        "one write-up per unit: team 1 and two individuals"
    );
    let sage = writes
        .iter()
        .find(|r| r.system.contains("You are Sage,"))
        .unwrap();
    assert!(sage
        .prompt
        .contains("You write the paper for Team 1 (Quill, Sage)"));
    assert!(sage.prompt.contains("(run by Quill)") && sage.prompt.contains("(run by Sage)"));
    assert!(!writes.iter().any(|r| r.system.contains("You are Quill,")));
    drop(seen);
    // The team's paper is credited to the team, written by the lead author.
    let doc = c.library().get(&st.docs[0]).unwrap();
    assert_eq!(
        (doc.author.as_str(), doc.author_name.as_str()),
        ("research-3", "Team 1 (Quill, Sage)")
    );
    // Settings persist.
    let a = c.agents();
    assert_eq!((a[1].team, a[1].team_role.as_str()), (1, "technical"));
}
