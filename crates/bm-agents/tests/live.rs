//! Live test: one real Haiku turn through the user's own logged-in `claude`.
//! `cargo test -p bm-agents --test live -- --ignored --nocapture`

use bm_agents::{CliRunner, Runner, TurnRequest};

#[test]
#[ignore = "calls the real claude CLI (needs `claude` logged in)"]
fn one_real_haiku_turn() {
    let work = std::env::temp_dir().join("bm-agents-live");
    let runner = CliRunner::new("claude", work);
    let t = runner
        .run(&TurnRequest {
            prompt: "Reply with exactly one word: pong".into(),
            system: "You are a terse test agent. Answer in plain text.".into(),
            ..Default::default()
        })
        .expect("spawn claude");
    println!("{t:#?}");
    assert!(!t.is_error, "claude reported an error: {:?}", t.error);
    assert!(t.text.to_lowercase().contains("pong"), "reply: {}", t.text);
    assert!(t.session_id.is_some());
    assert!(t.usage.output_tokens > 0, "usage: {:?}", t.usage);
    assert!(t.context_tokens > 0);
}
