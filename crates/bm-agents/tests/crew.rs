//! Deterministic crew tests with an injected fake runner (no real `claude`).

use std::path::PathBuf;
use std::sync::Mutex;

use bm_agents::{Crew, CrewTools, RosterPatch, Runner, TurnOutput, TurnRequest, Usage};
use bm_core::AgentStatus;
use serde_json::{json, Value};

struct Tools;
impl CrewTools for Tools {
    fn backtest(&self, req: Value) -> Value {
        json!({"total_return": 0.12, "echo": req["strategy"]})
    }
    fn catalog(&self) -> Value {
        json!([{"id":"sma_cross","name":"SMA cross","description":"trend","secret_internal":1}])
    }
}

type Handler = Box<dyn Fn(&TurnRequest) -> String + Send + Sync>;

struct Fake {
    reply: Handler,
    ctx_tokens: u64,
    spend: u64,
    seen: Mutex<Vec<TurnRequest>>,
}

impl Fake {
    fn new(reply: impl Fn(&TurnRequest) -> String + Send + Sync + 'static) -> Self {
        Fake {
            reply: Box::new(reply),
            ctx_tokens: 5_000,
            spend: 100,
            seen: Mutex::new(vec![]),
        }
    }
}

struct Shared(std::sync::Arc<Fake>);

impl Runner for Shared {
    fn run(&self, req: &TurnRequest) -> Result<TurnOutput, String> {
        let f = &self.0;
        f.seen.lock().unwrap().push(req.clone());
        let n = f.seen.lock().unwrap().len();
        Ok(TurnOutput {
            session_id: Some(format!("sess-{n}")),
            text: (self.0.reply)(req),
            usage: Usage {
                input_tokens: self.0.spend,
                ..Default::default()
            },
            context_tokens: self.0.ctx_tokens,
            is_error: false,
            error: None,
        })
    }
}

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("bm-crew-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn agent_from_system(req: &TurnRequest) -> &'static str {
    ["Mo", "Rev", "Vega", "Maya", "Chair"]
        .into_iter()
        .find(|n| req.system.contains(&format!("You are {n},")))
        .unwrap()
}

fn good_reply(req: &TurnRequest) -> String {
    let who = agent_from_system(req);
    if req.prompt.contains("PHASE 1") {
        format!(
            r#"ok ```json
{{"posts":[{{"kind":"idea","text":"{who} idea"}}],"backtests":[{{"strategy":"sma_cross","symbols":["SPY"],"params":{{}},"start":"2020-01-01","end":"2024-01-01"}}],"orders":[]}}
```"#
        )
    } else {
        format!(
            r#"```json
{{"posts":[{{"kind":"note","text":"{who} note"}}],"orders":[{{"legs":[{{"instrument":{{"kind":"stock","symbol":"SPY"}},"side":"buy","qty":5}}],"rationale":"{who} thesis"}}]}}
```"#
        )
    }
}

#[test]
fn full_cycle_with_fake_cli() {
    let d = dir("full");
    let fake = std::sync::Arc::new(Fake::new(good_reply));
    let mut crew = Crew::with_runner(d.clone(), Box::new(Shared(fake.clone())));
    let ctx = json!({"time":"2026-01-02","spy":{"price":600},
        "accounts":[{"id":"agent-3","cash":99000},{"id":"agent-1","cash":1}]});
    let rep = crew.run_cycle(&ctx, &Tools);

    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    // 5 agent proposals + 1 ensemble.
    assert_eq!(rep.proposals.len(), 6);
    for (i, p) in rep.proposals.iter().take(5).enumerate() {
        assert_eq!(p.account, format!("agent-{}", i + 1));
        assert_eq!(p.source, p.account);
    }
    // The chair's ensemble order goes to the ensemble pool; the chair is its source.
    assert_eq!(rep.proposals[5].account, "ensemble");
    assert_eq!(rep.proposals[5].source, "agent-5");
    // 4 backtests ran and were posted with results.
    let bts: Vec<_> = rep.posts.iter().filter(|p| p.kind == "backtest").collect();
    assert_eq!(bts.len(), 4);
    assert_eq!(bts[0].data["result"]["echo"], "sma_cross");
    assert_eq!(crew.blackboard(500).len(), rep.posts.len());

    // Prompt contents: market ctx, slim catalog, own account only, last-posts, contract.
    let seen = fake.seen.lock().unwrap();
    let vega = seen
        .iter()
        .find(|r| r.prompt.contains("PHASE 2") && r.system.contains("You are Vega,"))
        .unwrap();
    assert!(vega.prompt.contains("\"price\":600"));
    assert!(vega.prompt.contains("SMA cross") && !vega.prompt.contains("secret_internal"));
    assert!(vega.prompt.contains("agent-3: {") && vega.prompt.contains("99000"));
    assert!(!vega.prompt.contains("\"cash\":1}"));
    assert!(vega.prompt.contains("== BLACKBOARD") && vega.prompt.contains("Mo idea"));
    assert!(vega.prompt.contains("OUTPUT CONTRACT"));
    assert!(!vega.system.contains('"') && !vega.system.contains('\n'));
    drop(seen);

    // Sessions + counters persisted: a restarted crew resumes them.
    let tokens: u64 = crew.agents().iter().map(|a| a.tokens_today).sum();
    assert!(tokens > 0);
    let crew2 = Crew::with_runner(d.clone(), Box::new(Shared(fake.clone())));
    assert_eq!(
        crew2.agents().iter().map(|a| a.tokens_today).sum::<u64>(),
        tokens
    );
    assert_eq!(crew2.blackboard(500).len(), rep.posts.len());
    let mut crew2 = crew2;
    let before = fake.seen.lock().unwrap().len();
    crew2.run_cycle(&json!({}), &Tools);
    let seen = fake.seen.lock().unwrap();
    assert!(
        seen[before..].iter().all(|r| r.resume.is_some()),
        "restart must --resume"
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn malformed_output_becomes_error_post() {
    let d = dir("bad");
    let fake = std::sync::Arc::new(Fake::new(|req| {
        if agent_from_system(req) == "Rev" {
            "I refuse to use json".into()
        } else {
            good_reply(req)
        }
    }));
    let mut crew = Crew::with_runner(d.clone(), Box::new(Shared(fake)));
    let rep = crew.run_cycle(&json!({}), &Tools);
    assert!(rep.errors.iter().any(|e| e.starts_with("agent-2:")));
    assert!(rep
        .posts
        .iter()
        .any(|p| p.author == "system" && p.text.starts_with("error: agent-2")));
    assert!(rep.proposals.iter().all(|p| p.account != "agent-2"));
    assert_eq!(rep.proposals.len(), 5); // 4 agents + ensemble
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn rotation_at_cap_summarizes_and_reseeds() {
    let d = dir("rot");
    let mut f = Fake::new(|req| {
        if req.prompt.contains("at most 300 words") {
            "SUMMARY-TEXT-XYZ".into()
        } else {
            "```json\n{}\n```".into()
        }
    });
    f.ctx_tokens = 50_000;
    let fake = std::sync::Arc::new(f);
    let mut crew = Crew::with_runner(d.clone(), Box::new(Shared(fake.clone())));
    crew.run_cycle(&json!({}), &Tools);
    let agents = crew.agents();
    // Mo: phase 1 + phase 2 turns, each hit the cap -> 2 rotations.
    assert_eq!(agents[0].rotations, 2);
    assert_eq!(agents[0].context_tokens, 0);
    let seen = fake.seen.lock().unwrap();
    // Summary request resumed the session that overflowed.
    assert!(seen
        .iter()
        .any(|r| r.prompt.contains("at most 300 words") && r.resume.is_some()));
    // After rotation the next turn is a fresh session seeded with the summary.
    let seeded = seen
        .iter()
        .find(|r| r.prompt.contains("PHASE 2") && r.system.contains("You are Mo,"))
        .unwrap();
    assert!(seeded.resume.is_none());
    assert!(seeded.prompt.contains("SUMMARY-TEXT-XYZ"));
    drop(seen);
    let _ = std::fs::remove_dir_all(&d);
}

fn day_a() -> String {
    "2026-01-01".into()
}
fn day_b() -> String {
    "2026-01-02".into()
}

#[test]
fn budget_pauses_then_resets_at_midnight() {
    let d = dir("budget");
    let mut f = Fake::new(|_| "```json\n{}\n```".into());
    f.spend = 300;
    let fake = std::sync::Arc::new(f);
    let mut crew = Crew::with_runner(d.clone(), Box::new(Shared(fake.clone())));
    crew.set_day_fn(day_a);
    crew.set_daily_budget(1_000);
    let rep = crew.run_cycle(&json!({}), &Tools);
    // Phase 1: 4 x 300 = 1200 >= 1000 -> phases 2 and 3 paused.
    assert_eq!(fake.seen.lock().unwrap().len(), 4);
    assert!(rep.errors.iter().any(|e| e.contains("budget")));
    assert!(crew
        .agents()
        .iter()
        .all(|a| a.status == AgentStatus::Paused));

    // New local day: counters reset, agents run again.
    crew.set_day_fn(day_b);
    assert!(crew
        .agents()
        .iter()
        .all(|a| a.status != AgentStatus::Paused && a.tokens_today == 0));
    crew.run_cycle(&json!({}), &Tools);
    assert!(fake.seen.lock().unwrap().len() > 4);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn stale_session_retries_fresh() {
    struct Stale(Mutex<u32>);
    impl Runner for Stale {
        fn run(&self, req: &TurnRequest) -> Result<TurnOutput, String> {
            *self.0.lock().unwrap() += 1;
            if req.resume.is_some() {
                return Ok(TurnOutput {
                    is_error: true,
                    error: Some("No conversation found".into()),
                    ..Default::default()
                });
            }
            Ok(TurnOutput {
                session_id: Some("fresh".into()),
                text: "```json\n{}\n```".into(),
                ..Default::default()
            })
        }
    }
    let d = dir("stale");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(
        d.join("agents.json"),
        r#"{"agent-1":{"session_id":"gone"}}"#,
    )
    .unwrap();
    let mut crew = Crew::with_runner(d.clone(), Box::new(Stale(Mutex::new(0))));
    let rep = crew.run_cycle(&json!({}), &Tools);
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn solo_turn_proposes_for_own_account_only() {
    let fake = std::sync::Arc::new(Fake::new(|_| {
        r#"buy a little ```json
{"posts":[{"kind":"note","text":"solo"}],"backtests":[],"orders":[{"legs":[{"instrument":{"kind":"stock","symbol":"SPY"},"side":"buy","qty":1}],"rationale":"test buy"}]}
```"#
            .to_string()
    }));
    let mut crew = Crew::with_runner(dir("solo"), Box::new(Shared(fake.clone())));
    let rep = crew.run_solo("agent-1", "Buy one share of SPY.", &json!({}), &Tools);
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert_eq!(rep.proposals.len(), 1);
    assert_eq!(rep.proposals[0].account, "agent-1");
    assert_eq!(rep.proposals[0].source, "agent-1");
    assert_eq!(fake.seen.lock().unwrap().len(), 1, "exactly one Haiku turn");
    assert!(crew.run_solo("agent-9", "x", &json!({}), &Tools).errors[0].contains("unknown"));
}

#[test]
fn backtest_post_is_a_readable_summary() {
    use bm_agents::backtest_summary;
    use serde_json::json;
    let req = json!({"strategy": "golden_cross", "symbols": ["SPY"]});
    let res = json!({
        "metrics": {"cagr": 0.0848, "sharpe": 0.53, "max_drawdown": 0.337, "calmar": 0.25, "trades": 9, "win_rate": 0.667},
        "benchmark_metrics": {"cagr": 0.136, "sharpe": 0.75, "max_drawdown": 0.337, "calmar": 0.40}
    });
    let t = backtest_summary(&req, &res);
    assert_eq!(
        t,
        "Backtest golden_cross [SPY]: CAGR 8.5% (B&H 13.6%), Sharpe 0.53 (0.75), max DD 33.7% (33.7%), Calmar 0.25 (0.40), 9 trades, win 66.7%"
    );
    assert!(!t.contains('{'));
    let err = backtest_summary(&req, &json!({"error": "no data"}));
    assert_eq!(err, "Backtest golden_cross [SPY] failed: no data");
}

#[test]
fn an_agent_that_follows_a_blend_gets_it_in_its_prompt_and_others_do_not() {
    let fake = std::sync::Arc::new(Fake::new(|_| {
        r#"```json
{"posts":[],"backtests":[],"orders":[]}
```"#
            .to_string()
    }));
    let mut crew = Crew::with_runner(dir("blend"), Box::new(Shared(fake.clone())));
    let ctx = json!({"spy": 1, "blends": {"agent-1": "BLEND \"Trend guard\" on SPY.\n1. IF SMA(50) > SMA(200)"}});
    crew.run_solo("agent-1", "Trade.", &ctx, &Tools);
    crew.run_solo("agent-2", "Trade.", &ctx, &Tools);
    let seen = fake.seen.lock().unwrap();
    assert!(seen[0].prompt.contains("== YOUR BLEND =="));
    assert!(seen[0].prompt.contains("1. IF SMA(50) > SMA(200)"));
    assert!(!seen[1].prompt.contains("YOUR BLEND"));
    assert!(
        !seen[1].prompt.contains("Trend guard"),
        "briefs leave the market context"
    );
}

#[test]
fn each_agent_has_its_own_context_limit_and_a_reset_that_keeps_its_skill_file() {
    let d = dir("ctxcap");
    let mut f = Fake::new(|req| {
        if req.prompt.contains("at most 300 words") {
            "NOTES-TO-SELF".into()
        } else {
            "```json\n{}\n```".into()
        }
    });
    f.ctx_tokens = 30_000;
    let fake = std::sync::Arc::new(f);
    let mut crew = Crew::with_runner(d.clone(), Box::new(Shared(fake.clone())));
    // Mo's limit is 20K: 30K of context rotates him; Rev keeps the 50K default and does not.
    let mo = crew
        .update_agent(
            "agent-1",
            RosterPatch {
                context_cap: Some(20_000),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(mo.context_cap, 20_000);
    assert!(crew
        .update_agent(
            "agent-1",
            RosterPatch {
                context_cap: Some(5),
                ..Default::default()
            }
        )
        .is_err());
    crew.run_solo("agent-1", "go", &json!({}), &Tools);
    crew.run_solo("agent-2", "go", &json!({}), &Tools);
    let a = crew.agents();
    assert_eq!((a[0].rotations, a[0].context_tokens), (1, 0));
    assert_eq!(
        (a[1].rotations, a[1].context_tokens, a[1].context_cap),
        (0, 30_000, 50_000)
    );

    // Clear: Rev's session goes; his next turn is fresh and opens with his skill file again.
    let rev = crew.reset_context("agent-2", false).unwrap();
    assert_eq!(rev.context_tokens, 0);
    crew.run_solo("agent-2", "go", &json!({}), &Tools);
    {
        let seen = fake.seen.lock().unwrap();
        let last = seen
            .iter()
            .rev()
            .find(|r| r.system.contains("You are Rev,"))
            .unwrap();
        assert!(last.resume.is_none() && last.prompt.starts_with("== YOUR SKILL FILE"));
        assert!(!last.prompt.contains("NOTES-TO-SELF"));
    }
    // Refresh with a summary: one summary turn, then the next session is seeded with it.
    let before = fake.seen.lock().unwrap().len();
    let rev = crew.reset_context("agent-2", true).unwrap();
    assert_eq!((rev.context_tokens, rev.rotations), (0, 1));
    assert_eq!(fake.seen.lock().unwrap().len(), before + 1);
    crew.run_solo("agent-2", "go", &json!({}), &Tools);
    let seen = fake.seen.lock().unwrap();
    let last = seen
        .iter()
        .rev()
        .find(|r| r.system.contains("You are Rev,"))
        .unwrap();
    assert!(last.prompt.starts_with("== YOUR SKILL FILE") && last.prompt.contains("NOTES-TO-SELF"));
    drop(seen);
    assert!(crew.reset_context("nobody", false).is_err());
    let _ = std::fs::remove_dir_all(&d);
}
