//! Beefmaster app service. Owns the Yahoo client, the paper broker, the Haiku crew, the
//! Alpaca-paper parity mirror and the scheduler. The UI reaches it only through
//! [`AppService::dispatch`] (Tauri `call` command, or `bm-server` over local HTTP).
//!
//! Paper only: orders fill in the in-app `PaperBroker`; the optional mirror copies fills to
//! an Alpaca *paper* account. No code path reaches real money.

pub mod about;
pub mod blend_board;
pub mod blend_history;
pub mod blend_report;
pub mod blend_stress;
pub mod blend_track;
pub mod blend_wf;
mod blends;
pub mod chat;
pub mod clock;
pub mod connections;
pub mod feeds;
pub mod generated;
mod limits;
pub mod market;
mod market_map;
pub mod profiles;
mod research;
mod roster;
pub mod sounds;
mod speech;
pub use limits::ActionLimits;
pub mod surface;
pub mod sweep;
pub mod zoo;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bm_agents::{Crew, CrewTools, CycleReport};
use bm_alpaca::{Mirror, MirrorResult};
use bm_backtest::{BacktestRequest, BacktestResult, StrategyInfo};
use bm_broker::PaperBroker;
use bm_core::{AgentInfo, AgentStatus, Order, OrderRequest, OrderStatus};
use bm_data::Yahoo;
use serde::Deserialize;
use serde_json::{json, Value};

/// Minutes between crew cycles while the US market is open.
/// Default trading-crew interval; the feed schedule can change it.
pub const CYCLE_MINUTES: i64 = 15;

pub fn now() -> i64 {
    bm_data::now()
}

/// Where state lives: `BEEFMASTER_HOME`, else `%LOCALAPPDATA%/Beefmaster` (or `~/.beefmaster`).
pub fn default_home() -> PathBuf {
    if let Ok(h) = std::env::var("BEEFMASTER_HOME") {
        return PathBuf::from(h);
    }
    if let Ok(l) = std::env::var("LOCALAPPDATA") {
        return Path::new(&l).join("Beefmaster");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    Path::new(&home).join(".beefmaster")
}

#[derive(Default)]
struct Sched {
    on: bool,
    running: bool,
    last_cycle: Option<i64>,
    last_mark: i64,
    day: String,
    last_report: Option<Value>,
    last_error: Option<String>,
    /// Crew snapshot served while a cycle holds the crew lock.
    agents: Vec<AgentInfo>,
}

pub struct AppService {
    yahoo: Yahoo,
    broker: Mutex<PaperBroker>,
    crew: Mutex<Crew>,
    /// Research crew (Opus lead + Sonnet researchers): on demand, or on the auto-research
    /// feed (off by default, capped per day); backtest-only.
    research: bm_agents::ResearchCrew,
    board_path: PathBuf,
    mirror: Mirror,
    limits: Mutex<ActionLimits>,
    sched: Mutex<Sched>,
    home: PathBuf,
    /// `claude auth status`, cached (unix secs, facts): spawning the CLI takes a second.
    claude_auth: Mutex<Option<(i64, connections::ClaudeAuth)>>,
    /// News headlines cached per source (see `feeds`).
    news: Mutex<feeds::NewsState>,
    /// Held while news sources are fetched, so two callers never fetch the same source.
    news_fetch: Mutex<()>,
    /// Direct chats with agents (the Hive's chat windows).
    chat: chat::ChatState,
    /// Local speech to text: models in `<home>/models`, downloaded on request.
    speech: bm_speech::Speech,
}

fn arg<T: for<'de> Deserialize<'de>>(args: &Value, key: &str) -> Result<T, String> {
    serde_json::from_value(args.get(key).cloned().unwrap_or(Value::Null))
        .map_err(|e| format!("argument `{key}`: {e}"))
}

fn opt_arg<T: for<'de> Deserialize<'de>>(args: &Value, key: &str) -> Result<Option<T>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => serde_json::from_value(v.clone())
            .map(Some)
            .map_err(|e| format!("argument `{key}`: {e}")),
    }
}

/// `; skipped: stooq (no STOOQ_API_KEY set ...)` for status lines, or nothing.
fn skipped_note(skipped: &[(&'static str, String)]) -> String {
    if skipped.is_empty() {
        return String::new();
    }
    let parts: Vec<String> = skipped
        .iter()
        .map(|(id, why)| format!("{id} ({why})"))
        .collect();
    format!("; skipped: {}", parts.join(", "))
}

fn to_value<T: serde::Serialize>(v: T) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

impl AppService {
    /// Real app: state under `home`, agents through the user's own `claude` CLI.
    pub fn open(home: &Path) -> Result<Self, String> {
        let claude = std::env::var("BEEFMASTER_CLAUDE").unwrap_or_else(|_| "claude".into());
        let crew = Crew::new(home.join("agents"), claude);
        Self::with_crew(home, crew)
    }

    /// App with a given crew (tests inject a fake runner).
    pub fn with_crew(home: &Path, crew: Crew) -> Result<Self, String> {
        std::fs::create_dir_all(home).map_err(|e| e.to_string())?;
        // Drop-in folder for custom UI sounds (see `sounds`).
        let _ = std::fs::create_dir_all(sounds::dir(home));
        let broker = PaperBroker::open(&home.join("beefmaster.db")).map_err(|e| e.to_string())?;
        let limits = limits::load(home);
        let mut crew = crew;
        crew.set_daily_budget(limits.daily_token_budget);
        let agents = crew.agents();
        let board_path = crew.blackboard_path();
        let (news, news_fetch) = feeds::new_state();
        Ok(Self {
            yahoo: Yahoo::new(home.join("cache")),
            broker: Mutex::new(broker),
            crew: Mutex::new(crew),
            research: bm_agents::ResearchCrew::new(
                home.join("research"),
                std::env::var("BEEFMASTER_CLAUDE").unwrap_or_else(|_| "claude".into()),
            ),
            board_path,
            mirror: Mirror::from_env(),
            limits: Mutex::new(limits),
            sched: Mutex::new(Sched {
                on: true,
                agents,
                ..Default::default()
            }),
            home: home.to_path_buf(),
            claude_auth: Mutex::new(None),
            news,
            news_fetch,
            chat: chat::ChatState::new(home),
            speech: bm_speech::Speech::new(home.join("models")),
        })
    }

    pub fn yahoo(&self) -> &Yahoo {
        &self.yahoo
    }

    fn broker(&self) -> std::sync::MutexGuard<'_, PaperBroker> {
        self.broker.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn sched(&self) -> std::sync::MutexGuard<'_, Sched> {
        self.sched.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub(crate) fn sched_last_cycle(&self) -> Option<i64> {
        self.sched().last_cycle
    }

    /// The trading-crew interval from the feed schedule, in minutes.
    fn cycle_minutes(&self) -> i64 {
        (self.feed(feeds::CREW).1 / 60).max(1)
    }

    /// The one entry point for the UI.
    pub fn dispatch(&self, cmd: &str, args: Value) -> Result<Value, String> {
        let a = &args;
        match cmd {
            "status" => Ok(self.status()),
            "connections" => to_value(self.connections(a["refresh"].as_bool().unwrap_or(false))),
            "accounts" => to_value(self.broker().accounts()),
            "action_limits" => to_value(self.action_limits()),
            "set_action_limits" => to_value(self.set_action_limits(arg(a, "limits")?)?),
            "create_pool" => {
                to_value(self.create_pool(&arg::<String>(a, "label")?, arg(a, "cash")?)?)
            }
            "rename_pool" => {
                to_value(self.rename_pool(&arg::<String>(a, "id")?, &arg::<String>(a, "label")?)?)
            }
            "delete_pool" => self.delete_pool(&arg::<String>(a, "id")?),
            "add_agent" => to_value(self.add_agent(arg(a, "agent")?)?),
            "update_agent" => {
                to_value(self.update_agent(&arg::<String>(a, "id")?, arg(a, "patch")?)?)
            }
            "delete_agent" => {
                self.delete_agent(&arg::<String>(a, "id")?)?;
                Ok(Value::Null)
            }
            "crew_settings" => Ok(self.crew_settings()),
            "set_ensemble_pool" => self.set_ensemble_pool(&arg::<String>(a, "pool")?),
            "refresh_marks" => {
                self.mark_all();
                to_value(self.broker().accounts())
            }
            "orders" => {
                let account: Option<String> = opt_arg(a, "account")?;
                let limit: Option<usize> = opt_arg(a, "limit")?;
                to_value(
                    self.broker()
                        .orders(account.as_deref(), limit.unwrap_or(200)),
                )
            }
            "journal" => {
                let limit: Option<usize> = opt_arg(a, "limit")?;
                to_value(self.broker().journal(limit.unwrap_or(200)))
            }
            "submit_order" => {
                let mut req: OrderRequest = arg(a, "request")?;
                if req.source.trim().is_empty() {
                    req.source = "user".into();
                }
                if req.rationale.trim().is_empty() {
                    req.rationale = "manual order".into();
                }
                to_value(self.submit(req))
            }
            "kill_switch" => {
                // No `on` = read the current state.
                if let Some(on) = opt_arg::<bool>(a, "on")? {
                    self.set_kill_switch(on);
                }
                Ok(json!({ "on": self.broker().kill_switch() }))
            }
            "check_order" => {
                let req: OrderRequest = arg(a, "request")?;
                let marks =
                    market::mark_source(&self.yahoo, req.legs.iter().map(|l| &l.instrument));
                to_value(
                    self.broker()
                        .check(&req, &marks, &self.action_limits().risk),
                )
            }
            "reset" => {
                self.broker().reset();
                to_value(self.broker().accounts())
            }
            "market_map" => to_value(self.market_map()?),
            "quotes" => {
                let symbols: Vec<String> = arg(a, "symbols")?;
                let refs: Vec<&str> = symbols.iter().map(String::as_str).collect();
                to_value(self.yahoo.quotes(&refs).map_err(|e| e.to_string())?)
            }
            "history" => {
                let symbol: String = arg(a, "symbol")?;
                let interval: String = opt_arg(a, "interval")?.unwrap_or_else(|| "1d".into());
                let end: i64 = opt_arg(a, "end")?.unwrap_or_else(now);
                let start: i64 = match opt_arg(a, "start")? {
                    Some(s) => s,
                    None => end - opt_arg::<i64>(a, "days")?.unwrap_or(365) * 86_400,
                };
                let bars = self
                    .yahoo
                    .history(&symbol, start, end, &interval)
                    .map_err(|e| e.to_string())?;
                to_value(bars)
            }
            "chart_indicator_catalog" => to_value(bm_chart::catalog()),
            "chart_indicators" => {
                let bars: Vec<bm_core::Bar> = arg(a, "bars")?;
                let specs: Vec<bm_chart::IndicatorSpec> = arg(a, "specs")?;
                to_value(bm_chart::compute_all(&bars, &specs))
            }
            "chart_stats" => {
                let symbol: String = arg(a, "symbol")?;
                let visible: Vec<bm_core::Bar> = opt_arg(a, "visible")?.unwrap_or_default();
                let (end, start) = (now(), now() - 800 * 86_400);
                let daily = self
                    .yahoo
                    .history(&symbol, start, end, "1d")
                    .map_err(|e| e.to_string())?;
                // The benchmark is optional: without it beta and correlation stay empty.
                let bench = if symbol == "SPY" {
                    daily.clone()
                } else {
                    self.yahoo
                        .history("SPY", start, end, "1d")
                        .unwrap_or_default()
                };
                to_value(bm_chart::compute_stats(&daily, &bench, &visible))
            }
            "option_chain" => {
                let symbol: String = arg(a, "symbol")?;
                let expiry: Option<i64> = opt_arg(a, "expiry")?;
                to_value(self.option_chain(&symbol, expiry)?)
            }
            "price_option" => {
                // Args are the PricingInput itself, or `{ input, target_price? }`.
                let input: bm_options::PricingInput = match a.get("input") {
                    Some(_) => arg(a, "input")?,
                    None => serde_json::from_value(a.clone()).map_err(|e| e.to_string())?,
                };
                let target: Option<f64> = opt_arg(a, "target_price")?;
                let mut out = to_value(bm_options::price(&input))?;
                out["implied_vol"] = json!(target.and_then(|p| bm_options::implied_vol(p, &input)));
                Ok(out)
            }
            "risk_profile" => {
                let legs: Vec<bm_options::Leg> = arg(a, "legs")?;
                let spot: f64 = arg(a, "spot")?;
                let rate: f64 = opt_arg(a, "rate")?.unwrap_or(0.04);
                let div: f64 = opt_arg(a, "div")?.unwrap_or(0.0);
                let days: f64 = opt_arg(a, "days_forward")?.unwrap_or(0.0);
                to_value(bm_options::risk_profile(&legs, spot, rate, div, days))
            }
            "option_surface" => {
                let req: surface::SurfaceRequest = serde_json::from_value(a.clone())
                    .map_err(|e| format!("option_surface: {e}"))?;
                to_value(surface::surface(&req)?)
            }
            "catalog" => to_value(bm_backtest::catalog()),
            // Read-only code viewer: the backtester's compiled-in source.
            "source_files" => to_value(bm_backtest::source_files()),
            "strategy_source" => {
                let id = a["id"].as_str().ok_or("strategy_source: missing id")?;
                to_value(
                    bm_backtest::strategy_span(id)
                        .ok_or_else(|| format!("strategy_source: unknown strategy {id}"))?,
                )
            }
            "backtest" => {
                let req: BacktestRequest = arg(a, "request")?;
                let res = self.backtest(&req)?;
                if let Some(id) = req.strategy.strip_prefix("blend:") {
                    if let Ok(b) = self.blend(id) {
                        self.record_blend_backtest(&b, &res);
                    }
                }
                to_value(res)
            }
            "sweep" => {
                let spec: bm_backtest::SweepSpec = arg(a, "spec")?;
                let (req, data) = self.backtest_data(&spec.request)?;
                let spec = bm_backtest::SweepSpec {
                    request: req,
                    ..spec
                };
                to_value(bm_backtest::sweep(&spec, &data).map_err(|e| e.to_string())?)
            }
            "walk_forward" => {
                let spec: bm_backtest::WalkForwardSpec = arg(a, "spec")?;
                let (req, data) = self.backtest_data(&spec.request)?;
                let spec = bm_backtest::WalkForwardSpec {
                    request: req,
                    ..spec
                };
                to_value(bm_backtest::walk_forward_run(&spec, &data).map_err(|e| e.to_string())?)
            }
            "monte_carlo" => {
                let req: BacktestRequest = arg(a, "request")?;
                let spec: bm_backtest::McSpec = opt_arg(a, "spec")?.unwrap_or_default();
                let res = self.backtest(&req)?;
                to_value(bm_backtest::monte_carlo(&res, &spec).map_err(|e| e.to_string())?)
            }
            "agents" => to_value(self.agents()),
            "blends" => to_value(self.blends()),
            "save_blend" => to_value(self.save_blend(arg(a, "blend")?)?),
            "delete_blend" => self.delete_blend(&arg::<String>(a, "id")?),
            "blend_eval" => to_value(self.blend_eval(arg(a, "blend")?)?),
            "backtest_blend" => {
                let req: BacktestRequest = opt_arg(a, "request")?.unwrap_or_default();
                let mut b: bm_blend::Blend = arg(a, "blend")?;
                b.validate()?;
                let res = self.backtest_blend(b.clone(), req)?;
                self.record_blend_backtest(&b, &res);
                to_value(res)
            }
            "blend_search" => to_value(self.blend_search(arg(a, "spec")?)?),
            "blend_walk_forward" => {
                self.blend_walk_forward(arg(a, "spec")?, opt_arg(a, "wf")?.unwrap_or_default())
            }
            "blend_templates" => Ok(blends::blend_kit()),
            "blend_survivor_pool" => to_value(blends::survivor_pool_blend(arg(a, "n")?)?),
            "blend_history" => {
                let id: Option<String> = opt_arg(a, "blend_id")?;
                to_value(self.blend_history(id.as_deref().filter(|s| !s.is_empty())))
            }
            "blend_run" => to_value(self.blend_run(&arg::<String>(a, "id")?)?),
            "blend_stress" => {
                let seeds: Option<u32> = opt_arg(a, "seeds")?;
                to_value(self.blend_stress(&arg::<String>(a, "id")?, seeds)?)
            }
            "blend_stress_report" => {
                to_value(self.blend_stress_report(&arg::<String>(a, "run_id")?)?)
            }
            "blend_report" => to_value(self.blend_report(&arg::<String>(a, "id")?)?),
            "blend_report_markdown" => {
                to_value(self.blend_report_markdown(&arg::<String>(a, "id")?)?)
            }
            "blend_board" => {
                let sort: Option<blend_board::BoardSort> = opt_arg(a, "sort")?;
                let deleted: Option<bool> = opt_arg(a, "include_deleted")?;
                to_value(self.blend_board(sort.unwrap_or_default(), deleted.unwrap_or(false)))
            }
            "delete_blend_run" => self.delete_blend_run(&arg::<String>(a, "id")?),
            "delete_blend_history" => self.delete_blend_history(&arg::<String>(a, "blend_id")?),
            "blend_tracks" | "blend_track" | "set_blend_track" | "run_blend_tracks" => {
                self.track_dispatch(cmd, a)
            }
            "import_lab_blends" => {
                let dir: Option<String> = opt_arg(a, "dir")?;
                let dir = dir.filter(|d| !d.trim().is_empty()).map(PathBuf::from);
                let overwrite = a["overwrite"].as_bool().unwrap_or(false);
                to_value(self.import_lab_blends(dir, overwrite)?)
            }
            "pool_mixes" => to_value(self.pool_mixes()),
            "set_pool_mix" => {
                to_value(self.set_pool_mix(&arg::<String>(a, "pool")?, arg(a, "sleeves")?)?)
            }
            "rebalance_pool" => self.rebalance_pool(&arg::<String>(a, "pool")?),
            "agent_profiles" => to_value(self.profiles()),
            "strategy_about" => to_value(self.strategy_about()),
            "news" => to_value(self.news()),
            "agent_chat" => to_value(self.chat_thread(&arg::<String>(a, "agent")?)?),
            "agent_chat_send" => {
                let agent: String = arg(a, "agent")?;
                let message: String = arg(a, "message")?;
                let ui = a["ui"].as_str().unwrap_or_default();
                to_value(self.chat_send(&agent, &message, ui)?)
            }
            "helper_settings" => to_value(self.helper_settings()),
            "helper_visit" => to_value(self.helper_visit(&arg::<String>(a, "agent")?)?),
            "reset_agent_context" => {
                let agent: String = arg(a, "agent")?;
                let keep: Option<bool> = opt_arg(a, "keep_summary")?;
                self.reset_agent_context(&agent, keep.unwrap_or(false))?;
                Ok(serde_json::json!({ "agent": agent }))
            }
            "set_helper_settings" => to_value(self.set_helper_settings(arg(a, "settings")?)?),
            "agent_chat_clear" => to_value(self.chat_clear(&arg::<String>(a, "agent")?)?),
            "schedule" => to_value(self.schedule()),
            "set_schedule" => {
                let id: String = arg(a, "id")?;
                let enabled: Option<bool> = opt_arg(a, "enabled")?;
                let interval: Option<u64> = opt_arg(a, "interval_secs")?;
                to_value(self.set_schedule(&id, enabled, interval)?)
            }
            "open_url" => {
                let url: String = arg(a, "url")?;
                // Only the catalog's cited sources, cached news links, Library citations and
                // the https links a compiled-in Research dump report makes: never an arbitrary
                // URL from the UI.
                let news = url.starts_with("https://") && self.is_news_link(&url);
                if !news
                    && !about::known_urls().contains(&url)
                    && !(url.starts_with("https://") && self.research.library().cites(&url))
                    && !bm_lab::dump::cites(&url)
                {
                    return Err("open_url: not one of the catalog's sources".into());
                }
                research::open_with_os(std::ffi::OsStr::new(&url))?;
                Ok(serde_json::json!({ "opened": url }))
            }
            "blackboard" => {
                let limit: Option<usize> = opt_arg(a, "limit")?;
                to_value(
                    bm_agents::Blackboard::open(self.board_path.clone())
                        .recent(limit.unwrap_or(100)),
                )
            }
            // The Research dump: every research report, compiled into the app (see bm_lab::dump).
            "research_dump" => to_value(bm_lab::dump::entries()),
            // S&P 500 members on a start date vs today (point-in-time membership; prices from
            // the disk cache only). See bm_lab::survivorship.
            "survivorship" => {
                let date: Option<String> = opt_arg(a, "date")?;
                to_value(bm_lab::survivorship::summary(&self.yahoo, date.as_deref())?)
            }
            "research_dump_doc" => {
                let id: String = arg(a, "id")?;
                to_value(
                    bm_lab::dump::doc(&id).ok_or_else(|| format!("no research report '{id}'"))?,
                )
            }
            c if c.starts_with("research_")
                || matches!(c, "set_research_agent" | "run_research") =>
            {
                self.research_dispatch(c, a)
            }
            c if c.starts_with("sound") => self.sounds_dispatch(c, a),
            c if c.starts_with("speech_") => self.speech_dispatch(c, a),
            c if c.starts_with("zoo_") => zoo::dispatch(c, a, Some(&self.home)),
            c if c.starts_with("generated_") => self.generated_dispatch(c, a),
            c if c.starts_with("catalog_sweep") => self.sweep_dispatch(c, a),
            "run_cycle" => self.run_cycle(),
            "run_solo" => {
                let agent: String = match opt_arg(a, "agent")? {
                    Some(x) => x,
                    None => self
                        .agents()
                        .first()
                        .map(|x| x.id.clone())
                        .ok_or("no agents in the roster")?,
                };
                let task: Option<String> = opt_arg(a, "task")?;
                self.run_solo(&agent, task.as_deref())
            }
            "scheduler" => {
                let on = match opt_arg::<bool>(a, "on")? {
                    Some(v) => Some(v),
                    None => opt_arg::<bool>(a, "enabled")?,
                };
                if let Some(on) = on {
                    self.sched().on = on;
                    self.broker().log(
                        "system",
                        None,
                        &format!("scheduler {}", if on { "on" } else { "off" }),
                        Value::Null,
                    );
                }
                Ok(self.scheduler_status())
            }
            other => Err(format!("unknown command `{other}`")),
        }
    }

    pub fn status(&self) -> Value {
        let t = now();
        // Before the sched lock: the feed schedule reads it too.
        let cycle = self.cycle_minutes();
        let s = self.sched();
        json!({
            "now": t,
            "ny_date": clock::ny_date(t),
            "market_open": clock::market_open(t),
            "kill_switch": self.broker().kill_switch(),
            "scheduler_on": s.on,
            "cycle_running": s.running,
            "last_cycle": s.last_cycle,
            "next_cycle_minutes": cycle,
            "last_error": s.last_error,
            "last_report": s.last_report,
            "mirror": if self.mirror.enabled() { "alpaca-paper" } else { "off (no APCA keys)" },
            "data": format!(
                "Yahoo Finance (keyless, may be delayed); daily history falls back to {}{}",
                self.yahoo.source_ids().into_iter().filter(|s| *s != "yahoo").collect::<Vec<_>>().join(", "),
                skipped_note(&self.yahoo.skipped_sources())
            ),
        })
    }

    /// The Monitor tab's connection web: what is plugged in, what is missing.
    pub fn connections(&self, refresh: bool) -> Vec<connections::Link> {
        use connections::{link, LinkState::*};
        let t = now();
        let auth = {
            let cached = self
                .claude_auth
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone();
            match cached {
                Some((at, a)) if !refresh && t - at < 300 => a,
                _ => {
                    let bin =
                        std::env::var("BEEFMASTER_CLAUDE").unwrap_or_else(|_| "claude".into());
                    let a = connections::ClaudeAuth::probe(&bin);
                    *self.claude_auth.lock().unwrap_or_else(|p| p.into_inner()) =
                        Some((t, a.clone()));
                    a
                }
            }
        };
        let kill = self.broker().kill_switch();
        let n_accounts = self.broker().accounts().len();
        let db = self.home.join("beefmaster.db");
        let db_kb = std::fs::metadata(&db).map(|m| m.len() / 1024).unwrap_or(0);
        // Market data is live if Yahoo answered recently (its cache files are fresh).
        let newest_cache = std::fs::read_dir(self.home.join("cache"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.metadata().ok()?.modified().ok())
            .max()
            .and_then(|m| m.elapsed().ok())
            .map(|d| d.as_secs());
        let (sched_on, sched_err, last_cycle) = {
            let s = self.sched();
            (s.on, s.last_error.clone(), s.last_cycle)
        };
        let budget_out = self
            .crew
            .try_lock()
            .map(|c| c.budget_exhausted())
            .unwrap_or(false);

        let mut out = vec![
            link("app", "Beefmaster", "", Ok, "paper trading only", None),
            if kill {
                link(
                    "broker",
                    "Paper broker",
                    "app",
                    Warn,
                    "kill switch ON: orders refused",
                    Some("Turn the kill switch off in the top bar."),
                )
            } else {
                link(
                    "broker",
                    "Paper broker",
                    "app",
                    Ok,
                    format!("{n_accounts} paper accounts, risk checks on"),
                    None,
                )
            },
            link(
                "database",
                "Database",
                "broker",
                Ok,
                format!("SQLite ledger, {db_kb} KB"),
                None,
            ),
            if self.mirror.enabled() {
                link(
                    "alpaca",
                    "Alpaca paper",
                    "broker",
                    Ok,
                    "fills mirrored to Alpaca's paper host",
                    None,
                )
            } else {
                link(
                    "alpaca",
                    "Alpaca paper",
                    "broker",
                    Missing,
                    "no APCA paper keys",
                    Some("Optional: set APCA_API_KEY_ID and APCA_API_SECRET_KEY (paper keys) as user environment variables, then restart."),
                )
            },
            match newest_cache {
                Some(age) if age < 6 * 3600 => link(
                    "market_data",
                    "Market data",
                    "app",
                    Warn,
                    "Yahoo Finance, delayed ~15 min",
                    None,
                ),
                Some(_) => link(
                    "market_data",
                    "Market data",
                    "app",
                    Warn,
                    "Yahoo cache is stale",
                    Some("Check the internet connection; quotes refresh on the next poll."),
                ),
                None => link(
                    "market_data",
                    "Market data",
                    "app",
                    Missing,
                    "no Yahoo data yet",
                    Some("Check the internet connection."),
                ),
            },
            {
                let fallbacks: Vec<&str> = self
                    .yahoo
                    .source_ids()
                    .into_iter()
                    .filter(|s| *s != "yahoo")
                    .collect();
                let skipped = self.yahoo.skipped_sources();
                let note = skipped_note(&skipped);
                let stooq_off = skipped.iter().any(|(id, _)| *id == "stooq");
                if fallbacks.contains(&"tiingo") {
                    link(
                        "data_sources",
                        "History fallbacks",
                        "market_data",
                        Ok,
                        format!("{}; Tiingo adds delisted stocks{note}", fallbacks.join(", ")),
                        stooq_off.then_some("Optional: set STOOQ_API_KEY (Stooq has needed a key since March 2026) as a user environment variable, then restart."),
                    )
                } else {
                    link(
                        "data_sources",
                        "History fallbacks",
                        "market_data",
                        Warn,
                        format!("{} (no Tiingo key){note}", fallbacks.join(", ")),
                        Some("Optional: set TIINGO_API_KEY (a free Tiingo account's token) as a user environment variable, then restart. It adds delisted stocks, for backtests without survivor bias. STOOQ_API_KEY likewise turns Stooq back on (it has needed a key since March 2026)."),
                    )
                }
            },
            if budget_out {
                link(
                    "agents",
                    "Trading agents",
                    "app",
                    Warn,
                    "daily token budget used up",
                    Some("Waits for tomorrow's budget."),
                )
            } else {
                link(
                    "agents",
                    "Trading agents",
                    "app",
                    Ok,
                    "5 Haiku agents, proposals only",
                    None,
                )
            },
            match (sched_on, sched_err) {
                (false, _) => link(
                    "scheduler",
                    "Scheduler",
                    "agents",
                    Off,
                    "cycles off",
                    Some("Turn the scheduler on in the top bar."),
                ),
                (true, Some(e)) => link(
                    "scheduler",
                    "Scheduler",
                    "agents",
                    Warn,
                    format!("last cycle failed: {e}"),
                    None,
                ),
                (true, None) => link(
                    "scheduler",
                    "Scheduler",
                    "agents",
                    Ok,
                    match last_cycle {
                        Some(c) => format!(
                            "every {} min in market hours, last {} min ago",
                            self.cycle_minutes(),
                            (t - c) / 60
                        ),
                        None => format!("every {} min in market hours", self.cycle_minutes()),
                    },
                    None,
                ),
            },
        ];
        out.push(self.research_link());
        out.extend(auth.links());
        out
    }

    /// Shape the UI's scheduler badge reads.
    fn scheduler_status(&self) -> Value {
        let t = now();
        let cycle = self.cycle_minutes();
        let s = self.sched();
        json!({
            "enabled": s.on,
            "running": s.running,
            "market_open": clock::market_open(t),
            "last_run_ms": s.last_cycle.map(|c| c * 1000),
            "next_run_ms": s.last_cycle.map_or(t, |c| c + cycle * 60) * 1000,
            "cycle_minutes": cycle,
        })
    }

    fn agents(&self) -> Vec<AgentInfo> {
        let running = self.sched().running;
        match self.crew.try_lock() {
            Ok(c) => {
                let a = c.agents();
                self.sched().agents = a.clone();
                a
            }
            Err(_) => {
                let mut a = self.sched().agents.clone();
                if running {
                    for x in &mut a {
                        if x.status == AgentStatus::Idle {
                            x.status = AgentStatus::Thinking;
                        }
                    }
                }
                a
            }
        }
    }

    /// Price, risk-check and fill an order in the paper broker; mirror fills to Alpaca paper
    /// when configured.
    pub fn submit(&self, req: OrderRequest) -> Order {
        let marks = market::mark_source(&self.yahoo, req.legs.iter().map(|l| &l.instrument));
        let risk = self.action_limits().risk;
        let order = self.broker().submit(req, &marks, &risk);
        if order.status == OrderStatus::Filled && self.mirror.enabled() {
            let r = self.mirror.mirror(&order);
            let summary = match &r {
                MirrorResult::Sent { status, .. } => format!("mirrored to Alpaca paper ({status})"),
                MirrorResult::Failed { error, .. } => {
                    format!("Alpaca paper mirror failed: {error}")
                }
                MirrorResult::Skipped { reason } => format!("mirror skipped: {reason}"),
            };
            let data = json!({ "order_id": order.id, "mirror": r });
            self.broker()
                .log("mirror", Some(&order.request.account), &summary, data);
        }
        order
    }

    fn set_kill_switch(&self, on: bool) {
        self.broker().set_kill_switch(on);
        if on {
            if let Some(v) = self.mirror.venue() {
                let r = v.cancel_all();
                let msg = match &r {
                    Ok(()) => "kill switch: cancelled all Alpaca paper orders".to_string(),
                    Err(e) => format!("kill switch: Alpaca paper cancel_all failed: {e}"),
                };
                self.broker().log("kill_switch", None, &msg, Value::Null);
            }
        }
    }

    /// Chain for an expiry; with none given, the nearest expiry that has not finished trading
    /// (Yahoo's default is today's, which is useless after the close).
    pub fn option_chain(
        &self,
        symbol: &str,
        expiry: Option<i64>,
    ) -> Result<bm_core::OptionChain, String> {
        let chain = self
            .yahoo
            .option_chain(symbol, expiry)
            .map_err(|e| e.to_string())?;
        if expiry.is_some() {
            return Ok(chain);
        }
        // Expiry stamps are 00:00 UTC of the expiry date; trading ends 16:00 New York that day.
        let t = now();
        let live = |e: i64| e + 20 * 3600 > t + 3600;
        match chain.expiries.iter().copied().find(|e| live(*e)) {
            Some(e) if e != chain.expiry => self
                .yahoo
                .option_chain(symbol, Some(e))
                .map_err(|e| e.to_string()),
            _ => Ok(chain),
        }
    }

    /// Revalue every account from fresh quotes (also settles expired options).
    pub fn mark_all(&self) {
        let held: Vec<bm_core::Instrument> = self
            .broker()
            .accounts()
            .into_iter()
            .flat_map(|a| a.positions.into_iter().map(|p| p.instrument))
            .collect();
        let marks = market::mark_source(&self.yahoo, held.iter());
        self.broker().mark(&marks);
        self.sched().last_mark = now();
    }

    pub fn backtest(&self, req: &BacktestRequest) -> Result<BacktestResult, String> {
        // `blend:<id>`: a saved blend, run through the same engine (costs, risk controls,
        // benchmark), so every backtest view and the research crew can test blends.
        if let Some(id) = req.strategy.strip_prefix("blend:") {
            return self.backtest_blend(self.blend(id)?, req.clone());
        }
        let (req, data) = self.backtest_data(req)?;
        bm_backtest::run(&req, &data).map_err(|e| e.to_string())
    }

    /// The request with its date range filled in, and the price history it needs (plus warm-up).
    fn backtest_data(
        &self,
        req: &BacktestRequest,
    ) -> Result<(BacktestRequest, HashMap<String, Vec<bm_core::Bar>>), String> {
        if req.strategy.starts_with("blend:") {
            return Err("a blend has no parameters to sweep or refit: use the backtest, Monte Carlo or Compare".into());
        }
        // A catalog strategy or a generated rule (`gen_0001`...), as the engine resolves it.
        let (info, _): (StrategyInfo, _) = bm_backtest::strategy(&req.strategy, &HashMap::new())
            .map_err(|_| format!("unknown strategy `{}`", req.strategy))?;
        let end = req.end.unwrap_or_else(now);
        let start = req.start.unwrap_or(end - 10 * 365 * 86_400);
        // One extra year of warm-up for long lookbacks (200-day SMA, 12-month momentum).
        let from = start - 400 * 86_400;
        let mut symbols: Vec<String> = if req.symbols.is_empty() {
            info.required_symbols.clone()
        } else {
            req.symbols.clone()
        };
        let required = symbols.clone();
        symbols.extend(info.optional_symbols.iter().cloned());
        if req.realistic_option_costs && info.synthetic_options {
            // SPY's vol by tenor reads the whole VIX term structure (optional: missing ones fall
            // back to ^VIX alone, and the result says so).
            symbols.extend(bm_backtest::VIX_TERM.iter().map(|(s, _)| s.to_string()));
        }
        symbols.push(req.benchmark.clone().unwrap_or_else(|| "SPY".into()));
        let data = self.load_history(&symbols, &required, from, end)?;
        let mut req = req.clone();
        req.start = Some(start);
        req.end = Some(end);
        Ok((req, data))
    }

    fn context(&self) -> Value {
        self.mark_all();
        let accounts = self.broker().accounts();
        market::market_context(&self.yahoo, &accounts, now())
    }

    /// Submit proposals, report each outcome to the journal and the blackboard.
    fn execute(&self, report: &CycleReport, crew: &mut Crew) -> Vec<Order> {
        let mut orders = Vec::new();
        let lim = self.action_limits();
        for (n, p) in report.proposals.iter().enumerate() {
            let held = if !lim.agents_can_trade {
                Some("agent trading is off in the Action limiter".to_string())
            } else if n as u32 >= lim.max_agent_orders_per_cycle {
                Some(format!(
                    "over the Action limiter's {} agent orders per cycle",
                    lim.max_agent_orders_per_cycle
                ))
            } else {
                self.mix_hold(p)
            };
            if let Some(why) = held {
                let text = format!("HELD for {}: {} — {why}", p.account, legs_text(p));
                crew.post("system", "verdict", &text, Value::Null);
                self.broker()
                    .log("limiter", Some(&p.account), &text, Value::Null);
                continue;
            }
            let o = self.submit(p.clone());
            let text = match o.status {
                OrderStatus::Filled => format!(
                    "FILLED for {}: {} (net cash {:.2})",
                    o.request.account,
                    legs_text(&o.request),
                    o.net_cash
                ),
                OrderStatus::Rejected => format!(
                    "REJECTED for {}: {} — {}",
                    o.request.account,
                    legs_text(&o.request),
                    o.reject_reasons.join("; ")
                ),
            };
            crew.post("system", "verdict", &text, json!({ "order_id": o.id }));
            orders.push(o);
        }
        orders
    }

    fn begin(&self) -> Result<(), String> {
        let mut s = self.sched();
        if s.running {
            return Err("a crew cycle is already running".into());
        }
        s.running = true;
        Ok(())
    }

    fn finish(&self, out: &Result<Value, String>) {
        let mut s = self.sched();
        s.running = false;
        s.last_cycle = Some(now());
        match out {
            Ok(v) => {
                s.last_report = Some(json!({
                    "at": now(),
                    "proposals": v["proposals"].as_array().map_or(0, Vec::len),
                    "filled": v["orders"].as_array().map_or(0, |o| o.iter().filter(|x| x["status"] == "filled").count()),
                    "errors": v["errors"],
                }));
                s.last_error = None;
            }
            Err(e) => s.last_error = Some(e.clone()),
        }
    }

    /// Full 3-phase crew cycle (5 Haikus), then execute their proposals.
    pub fn run_cycle(&self) -> Result<Value, String> {
        self.begin()?;
        let out = (|| {
            let mut ctx = self.context();
            ctx["blends"] = self.blend_briefs();
            let mut crew = self.crew.lock().map_err(|e| e.to_string())?;
            crew.set_daily_budget(self.action_limits().daily_token_budget);
            let report = crew.run_cycle(&ctx, &Tools { app: self });
            let orders = self.execute(&report, &mut crew);
            self.sched().agents = crew.agents();
            drop(crew);
            self.log_cycle("crew cycle", &report, &orders);
            Ok(cycle_json(&report, &orders))
        })();
        self.finish(&out);
        out
    }

    /// One Haiku, one turn, its own account. The minimal end-to-end path.
    pub fn run_solo(&self, agent: &str, task: Option<&str>) -> Result<Value, String> {
        self.begin()?;
        let out = (|| {
            let mut ctx = self.context();
            ctx["blends"] = self.blend_briefs();
            let task = task.unwrap_or(
                "SOLO TRADE. Pick ONE liquid stock or ETF from the watchlist and propose exactly ONE simple \
                 stock BUY order for YOUR paper account: whole shares, total cost under 4% of your equity, \
                 with a one-sentence rationale grounded in the market context numbers. No options, no backtests.",
            );
            let mut crew = self.crew.lock().map_err(|e| e.to_string())?;
            crew.set_daily_budget(self.action_limits().daily_token_budget);
            let report = crew.run_solo(agent, task, &ctx, &Tools { app: self });
            let orders = self.execute(&report, &mut crew);
            self.sched().agents = crew.agents();
            drop(crew);
            self.log_cycle(&format!("solo turn ({agent})"), &report, &orders);
            Ok(cycle_json(&report, &orders))
        })();
        self.finish(&out);
        out
    }

    fn log_cycle(&self, what: &str, report: &CycleReport, orders: &[Order]) {
        let filled = orders
            .iter()
            .filter(|o| o.status == OrderStatus::Filled)
            .count();
        let summary = format!(
            "{what}: {} proposals, {filled} filled, {} rejected, {} errors",
            report.proposals.len(),
            orders.len() - filled,
            report.errors.len()
        );
        let data = json!({
            "errors": report.errors,
            "order_ids": orders.iter().map(|o| o.id.clone()).collect::<Vec<_>>(),
        });
        self.broker().log("agent", None, &summary, data);
    }

    /// One scheduler tick: roll the trading day, mark every minute, run a crew cycle every
    /// crew interval (feed schedule) while the US market is open.
    pub fn tick(&self) {
        let t = now();
        let day = clock::ny_date(t);
        let (marks_on, mark_every) = self.feed(feeds::QUOTES);
        let (crew_on, crew_every) = self.feed(feeds::CREW);
        let (on, roll, mark_due, cycle_due) = {
            let s = self.sched();
            let roll = s.day != day;
            let mark_due = marks_on && t - s.last_mark >= mark_every;
            let cycle_due = s.on
                && crew_on
                && !s.running
                && clock::market_open(t)
                && s.last_cycle.is_none_or(|c| t - c >= crew_every);
            (s.on, roll, mark_due, cycle_due)
        };
        if roll {
            self.broker().roll_day(t);
            self.sched().day = day;
        }
        if on && mark_due {
            self.mark_all();
            self.note_run(feeds::QUOTES, t);
        }
        // News sources refresh on their own intervals (read-only, scheduler on or off).
        let _ = self.news();
        if cycle_due {
            let _ = self.run_cycle();
        }
    }

    /// Background scheduler thread (one per process).
    pub fn start_scheduler(self: &Arc<Self>) {
        let app = Arc::clone(self);
        std::thread::spawn(move || loop {
            app.tick();
            // Auto research (the `research` feed, off by default) starts its round in a
            // thread of its own, so ticks keep marking while it runs.
            app.tick_research();
            // Forward paper tracks of saved blends (the `blend_track` feed): data only, in a
            // thread of its own, books each close once.
            app.tick_track();
            std::thread::sleep(Duration::from_secs(20));
        });
    }
}

/// A `CycleReport` plus the orders its proposals became.
fn cycle_json(report: &CycleReport, orders: &[Order]) -> Value {
    let mut v = serde_json::to_value(report).unwrap_or_else(|_| json!({}));
    v["orders"] = serde_json::to_value(orders).unwrap_or(Value::Null);
    v
}

fn legs_text(r: &OrderRequest) -> String {
    r.legs
        .iter()
        .map(|l| {
            format!(
                "{} {} {}",
                match l.side {
                    bm_core::Side::Buy => "buy",
                    bm_core::Side::Sell => "sell",
                },
                l.qty,
                l.instrument.symbol()
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// What agents can call during a cycle: backtests (metrics only, to save context) and the catalog.
struct Tools<'a> {
    app: &'a AppService,
}

impl CrewTools for Tools<'_> {
    fn backtest(&self, req: Value) -> Value {
        let date = |k: &str| {
            req.get(k)
                .and_then(Value::as_str)
                .and_then(market::parse_date)
        };
        let br = BacktestRequest {
            strategy: req["strategy"].as_str().unwrap_or_default().to_string(),
            symbols: serde_json::from_value(req["symbols"].clone()).unwrap_or_default(),
            params: serde_json::from_value(req["params"].clone()).unwrap_or_default(),
            start: date("start"),
            end: date("end"),
            ..Default::default()
        };
        match self.app.backtest(&br) {
            Ok(r) => {
                json!({ "strategy": br.strategy, "metrics": r.metrics, "benchmark_metrics": r.benchmark_metrics })
            }
            Err(e) => json!({ "error": e }),
        }
    }

    fn catalog(&self) -> Value {
        serde_json::to_value(bm_backtest::catalog()).unwrap_or(Value::Null)
    }
}
