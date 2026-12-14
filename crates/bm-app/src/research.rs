//! App side of the research crew: dispatch commands, the backtest tool the researchers call,
//! and PDF delivery. Research is backtest-only: nothing here touches the broker.
//!
//! Besides backtests, blends and blend searches the crew may ask for a crash test (`stress`:
//! a proposed or saved blend through `bm-lab`'s synthetic scenarios, saved in the blend's
//! history like `blend_stress`) and a small catalog sweep (`sweep`: a few named strategies
//! through [`crate::sweep`], saved like `catalog_sweep`). The crew caps both per round.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use bm_agents::{AgentPatch, ResearchCrew, ResearchTools};
use bm_backtest::{BacktestRequest, BacktestResult};
use bm_blend::alloc::{RegimeFilter, RegimeSpec};
use bm_blend::search::{SearchSpec, WfResult, WfSpec};
use bm_blend::{Blend, Node};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

use crate::{arg, clock, market, now, opt_arg, to_value, AppService};

/// Longest window a researcher may ask for.
const MAX_YEARS: i64 = 15;

impl AppService {
    /// Swap the research crew (tests inject a fake runner).
    pub fn with_research(mut self, crew: ResearchCrew) -> Self {
        self.research = crew;
        self
    }

    /// `research_*` commands. `run_research` blocks until the round ends; the UI polls
    /// `research_status` for the live log.
    pub(crate) fn research_dispatch(&self, cmd: &str, a: &Value) -> Result<Value, String> {
        match cmd {
            "research_agents" => to_value(self.research.agents()),
            "research_team_roles" => Ok(serde_json::Value::Array(
                bm_agents::TEAM_ROLES
                    .iter()
                    .map(|(id, label, job)| serde_json::json!({ "id": id, "label": label, "job": job }))
                    .collect(),
            )),
            "set_research_agent" => {
                let id: String = arg(a, "id")?;
                let patch = AgentPatch {
                    enabled: opt_arg(a, "enabled")?,
                    model: opt_arg(a, "model")?,
                    effort: opt_arg(a, "effort")?,
                    context_cap: opt_arg(a, "context_cap")?,
                    team: opt_arg(a, "team")?,
                    team_role: opt_arg(a, "team_role")?,
                };
                to_value(self.research.set_agent(&id, patch)?)
            }
            "run_research" => {
                let goal: String = arg(a, "goal")?;
                to_value(self.research.run_round(&goal, &ResearchApp { app: self })?)
            }
            "research_status" => to_value(self.research.status()),
            "research_docs" => to_value(self.research.library().list()),
            "research_doc" => {
                let id: String = arg(a, "id")?;
                to_value(self.research.library().get(&id)?)
            }
            "research_pdf" => {
                let id: String = arg(a, "id")?;
                let doc = self.research.library().get(&id)?;
                let bytes = std::fs::read(self.research.library().pdf_path(&id))
                    .map_err(|e| format!("pdf for `{id}`: {e}"))?;
                Ok(
                    json!({ "name": format!("{id}.pdf"), "title": doc.title, "base64": base64(&bytes) }),
                )
            }
            "research_open_pdf" => {
                let id: String = arg(a, "id")?;
                let path = self.research.library().pdf_path(&id);
                self.research.library().get(&id)?; // validates the id
                open_with_os(path.as_os_str())?;
                Ok(json!({ "path": path.to_string_lossy() }))
            }
            other => Err(format!("unknown command `{other}`")),
        }
    }

    /// Connection-web node for the research crew.
    pub(crate) fn research_link(&self) -> crate::connections::Link {
        use crate::connections::{link, LinkState::*};
        let agents = self.research.agents();
        let enabled = agents.iter().filter(|a| a.enabled).count();
        let lead = &agents[0];
        let err = agents
            .iter()
            .find(|a| a.enabled && !a.last_error.is_empty());
        if !lead.enabled {
            link(
                "research_agents",
                "Research agents",
                "agents",
                Warn,
                format!("{enabled} of {} enabled, lead is disabled", agents.len()),
                Some("Enable the lead researcher on the Lab tab."),
            )
        } else if let Some(e) = err {
            link(
                "research_agents",
                "Research agents",
                "agents",
                Warn,
                format!("{}: {}", e.name, e.last_error),
                Some("Switch that agent's model on the Lab tab."),
            )
        } else {
            link(
                "research_agents",
                "Research agents",
                "agents",
                Ok,
                format!(
                    "{enabled} of {} enabled, lead {} {}, {}",
                    agents.len(),
                    lead.model,
                    lead.effort,
                    if self.feed(crate::feeds::RESEARCH).0 {
                        let n = self.auto_state().rounds_on(&clock::ny_date(now()));
                        format!("auto research on ({n} of {AUTO_ROUNDS_PER_DAY} rounds today)")
                    } else {
                        "on demand only".to_string()
                    }
                ),
                None,
            )
        }
    }
}

/// Most auto-research rounds a day (New York date): each round is a dozen or more Claude
/// turns on the user's own plan, so the scheduler may never run up usage unattended.
pub const AUTO_ROUNDS_PER_DAY: u32 = 6;

/// What `<home>/research/auto.json` keeps for the scheduler's auto research.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct AutoState {
    /// New York date that `rounds_today` counts.
    pub day: String,
    pub rounds_today: u32,
    /// Next goal in the rotation ([`bm_agents::auto_goal`]).
    pub next_goal: usize,
    pub last_start: Option<i64>,
    pub last_goal: String,
    pub last_error: Option<String>,
}

impl AutoState {
    /// Rounds started on `day` so far.
    pub fn rounds_on(&self, day: &str) -> u32 {
        if self.day == day {
            self.rounds_today
        } else {
            0
        }
    }

    /// Whether an auto round may start now: the goal index, or why not.
    pub fn due(
        &self,
        day: &str,
        t: i64,
        enabled: bool,
        every_secs: i64,
        scheduler_on: bool,
        round_running: bool,
    ) -> Result<usize, &'static str> {
        if !enabled {
            return Err("auto research is off");
        }
        if !scheduler_on {
            return Err("the scheduler is off");
        }
        if round_running {
            return Err("a research round is running");
        }
        if self.rounds_on(day) >= AUTO_ROUNDS_PER_DAY {
            return Err("today's auto research rounds are used up");
        }
        if self.last_start.is_some_and(|s| t - s < every_secs) {
            return Err("not due yet");
        }
        Ok(self.next_goal % bm_agents::AUTO_GOALS.len())
    }

    /// Record that a round started: count it, move the rotation on.
    pub fn claim(&mut self, day: &str, t: i64) -> usize {
        let goal = self.next_goal % bm_agents::AUTO_GOALS.len();
        self.rounds_today = self.rounds_on(day) + 1;
        self.day = day.to_string();
        self.next_goal = (goal + 1) % bm_agents::AUTO_GOALS.len();
        self.last_start = Some(t);
        self.last_goal = bm_agents::auto_goal(goal).to_string();
        self.last_error = None;
        goal
    }
}

/// Serialises read-modify-write of `auto.json` (scheduler thread vs. finished rounds).
static AUTO_LOCK: Mutex<()> = Mutex::new(());

impl AppService {
    fn auto_path(&self) -> std::path::PathBuf {
        self.home.join("research").join("auto.json")
    }

    pub(crate) fn auto_state(&self) -> AutoState {
        std::fs::read_to_string(self.auto_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn save_auto(&self, st: &AutoState) {
        if let Ok(j) = serde_json::to_string_pretty(st) {
            let _ = std::fs::create_dir_all(self.home.join("research"));
            let _ = std::fs::write(self.auto_path(), j);
        }
    }

    /// Claim the next auto-research round if one is due (feed on, scheduler on, no round
    /// running, under the daily cap, interval passed): the goal to run.
    pub(crate) fn claim_auto_research(&self, t: i64) -> Option<String> {
        let (enabled, every) = self.feed(crate::feeds::RESEARCH);
        let scheduler_on = self.sched().on;
        let running = self.research.status().running;
        let day = clock::ny_date(t);
        let _g = AUTO_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let mut st = self.auto_state();
        st.due(&day, t, enabled, every, scheduler_on, running)
            .ok()?;
        let goal = st.claim(&day, t);
        self.save_auto(&st);
        Some(format!(
            "{} (auto research round {} of at most {AUTO_ROUNDS_PER_DAY} today)",
            bm_agents::auto_goal(goal),
            st.rounds_today
        ))
    }

    /// Scheduler hook: start a due auto-research round in its own thread. Off by default
    /// (the `research` feed); backtest-only like every research round.
    pub fn tick_research(self: &Arc<Self>) {
        let t = now();
        let Some(goal) = self.claim_auto_research(t) else {
            return;
        };
        self.broker().log(
            "research",
            None,
            &format!("auto research round started: {goal}"),
            Value::Null,
        );
        let app = Arc::clone(self);
        std::thread::spawn(move || {
            let out = app
                .research
                .run_round(&goal, &ResearchApp { app: &app })
                .map(|st| st.error)
                .unwrap_or_else(Some);
            let _g = AUTO_LOCK.lock().unwrap_or_else(|p| p.into_inner());
            let mut st = app.auto_state();
            st.last_error = out;
            app.save_auto(&st);
        });
    }
}

/// The tool the researchers' structured actions run: catalog backtests, allocating blends and
/// blend searches, each with a 70/30 in-sample / out-of-sample split (same parameters on both
/// halves, not a refit).
pub(crate) struct ResearchApp<'a> {
    pub(crate) app: &'a AppService,
}

/// The request's window: `[start, end]`, end capped at now, 1 to `MAX_YEARS` years.
fn window(req: &Value, t_now: i64) -> Result<(i64, i64), String> {
    let date = |k: &str| {
        req.get(k)
            .and_then(Value::as_str)
            .and_then(market::parse_date)
    };
    let end = date("end").unwrap_or(t_now).min(t_now);
    let start = date("start").unwrap_or(end - 5 * 365 * 86_400);
    if start >= end {
        return Err("start must be before end".into());
    }
    if end - start > MAX_YEARS * 366 * 86_400 {
        return Err(format!("window longer than {MAX_YEARS} years"));
    }
    if end - start < 365 * 86_400 {
        return Err("window shorter than one year".into());
    }
    Ok((start, end))
}

/// Where the 70/30 split falls.
fn split_at(start: i64, end: i64) -> i64 {
    start + (end - start) * 7 / 10
}

/// Most candidates, trend filters and VIX ceilings one researcher's search may try.
const MAX_SEARCH_CANDIDATES: usize = 24;
const MAX_SEARCH_RULES: usize = 4;
const MAX_SEARCH_TOP: u32 = 5;

/// The requested blend: a RegimeSpec, with equal shares when every weight is left at 0.
pub(crate) fn parse_regime(v: &Value) -> Result<RegimeSpec, String> {
    if !v.is_object() {
        return Err("a blend request needs a `blend` object (RegimeSpec)".into());
    }
    let mut spec: RegimeSpec =
        serde_json::from_value(v.clone()).map_err(|e| format!("blend: {e}"))?;
    let mut sides = vec![&mut spec.risk_on, &mut spec.risk_off];
    if let Some(ts) = spec.three_state.as_mut() {
        sides.push(&mut ts.neutral);
    }
    for side in sides {
        if !side.is_empty() && side.iter().all(|s| s.weight == 0.0) {
            let w = 1.0 / side.len() as f64;
            side.iter_mut().for_each(|s| s.weight = w);
        }
    }
    if spec.risk_on.is_empty() {
        return Err("a blend needs at least one risk_on strategy".into());
    }
    if spec.name.trim().is_empty() {
        spec.name = "Research blend".into();
    }
    Ok(spec)
}

/// The requested search: a partial SearchSpec on the request's window, bounded.
pub(crate) fn parse_search(v: &Value, start: i64, end: i64) -> Result<SearchSpec, String> {
    let v = if v.is_null() { json!({}) } else { v.clone() };
    let mut spec: SearchSpec = serde_json::from_value(v).map_err(|e| format!("search: {e}"))?;
    if spec.candidates.len() > MAX_SEARCH_CANDIDATES {
        return Err(format!(
            "a research search tries at most {MAX_SEARCH_CANDIDATES} candidates"
        ));
    }
    spec.request = BacktestRequest {
        start: Some(start),
        end: Some(end),
        ..Default::default()
    };
    // Same split as every other research backtest.
    spec.is_frac = 0.7;
    spec.max_sleeves = spec.max_sleeves.clamp(1, 3);
    spec.smas.truncate(MAX_SEARCH_RULES);
    spec.vix_max.truncate(MAX_SEARCH_RULES);
    spec.weightings.truncate(3);
    spec.filter_sets.truncate(MAX_SEARCH_RULES);
    spec.top = spec.top.clamp(1, MAX_SEARCH_TOP);
    Ok(spec)
}

/// Most candidates, trend filters / VIX ceilings and top K of a research walk-forward: it
/// ranks every candidate blend once per window, so the pool stays small.
const MAX_WF_CANDIDATES: usize = 8;
const MAX_WF_RULES: usize = 3;
const MAX_WF_TOP_K: u32 = 3;

/// The requested walk-forward: a small search (see [`parse_search`]; empty candidates = the
/// first [`MAX_WF_CANDIDATES`] of the aggressive pool, at most 2 strategies held, one
/// weighting) and its windows in trading days (training 126..=1260, default 504; test
/// 21..=252).
pub(crate) fn parse_walk_forward(
    search: &Value,
    wf: &Value,
    start: i64,
    end: i64,
) -> Result<(SearchSpec, WfSpec), String> {
    let mut spec = parse_search(search, start, end)?;
    if spec.candidates.len() > MAX_WF_CANDIDATES {
        return Err(format!(
            "a research walk-forward tries at most {MAX_WF_CANDIDATES} candidates"
        ));
    }
    if spec.candidates.is_empty() {
        spec.candidates = bm_blend::search::aggressive_pool()
            .into_iter()
            .take(MAX_WF_CANDIDATES)
            .collect();
    }
    spec.max_sleeves = spec.max_sleeves.clamp(1, 2);
    spec.smas.truncate(MAX_WF_RULES);
    spec.vix_max.truncate(MAX_WF_RULES);
    spec.filter_sets.truncate(2);
    spec.weightings.truncate(1);
    let v = if wf.is_object() {
        wf.clone()
    } else {
        json!({})
    };
    let mut w: WfSpec = serde_json::from_value(v).map_err(|e| format!("wf: {e}"))?;
    if wf.get("train_days").is_none_or(Value::is_null) {
        w.train_days = 504;
    }
    w.train_days = w.train_days.clamp(126, 1260);
    w.test_days = w.test_days.clamp(21, 252);
    w.top_k = w.top_k.clamp(1, MAX_WF_TOP_K);
    Ok((spec, w))
}

/// Read a regime blend back into its plain fields (the blend search builds them with
/// `regime_nodes`: an IF `trend` on the SMA, an IF `vix`, IFs `f-<filter>`, ALLOCATE `on` and
/// `off`; three-state ones IFs `bull` and `bear` on the risk-on score and ALLOCATE `neutral`).
pub(crate) fn regime_spec_of(b: &Blend) -> RegimeSpec {
    fn walk(nodes: &[Node], s: &mut RegimeSpec) {
        for n in nodes {
            match n {
                Node::If {
                    id,
                    cond,
                    then,
                    otherwise,
                } => {
                    let three = cond.left.src == bm_blend::Src::RiskScore;
                    if id == "trend" {
                        s.sma = cond.right.period;
                    } else if id == "vix" {
                        s.vix_max = cond.right.value;
                    } else if let Some(f) = id
                        .strip_prefix("f-")
                        .and_then(|k| RegimeFilter::ALL.into_iter().find(|f| f.key() == k))
                    {
                        s.filters.push(f);
                    } else if three && (id == "bull" || id == "bear") {
                        s.sma = cond.left.period;
                        let ts = s.three_state.get_or_insert_with(Default::default);
                        let v = cond.right.value;
                        if id == "bull" {
                            ts.bull_at = (v + 0.5).round().clamp(1.0, 4.0) as u32;
                        } else {
                            ts.bear_at = (v - 0.5).round().clamp(0.0, 3.0) as u32;
                        }
                    }
                    walk(then, s);
                    walk(otherwise, s);
                }
                Node::Allocate {
                    id,
                    sleeves,
                    weighting,
                    guard,
                    ..
                } => {
                    if id == "on" {
                        s.risk_on = sleeves.clone();
                        s.weighting = weighting.clone();
                        s.guard = guard.clone();
                    } else if id == "neutral" {
                        s.three_state.get_or_insert_with(Default::default).neutral =
                            sleeves.clone();
                    } else if s.risk_off.is_empty() {
                        s.risk_off = sleeves.clone();
                    }
                }
                Node::Prompt { children, .. } => walk(children, s),
                Node::Action { .. } => {}
            }
        }
    }
    let mut s = RegimeSpec {
        name: b.name.clone(),
        description: b.description.clone(),
        regime: b.symbols.first().cloned().unwrap_or_else(|| "SPY".into()),
        ..Default::default()
    };
    walk(&b.nodes, &mut s);
    s
}

/// Whether a research request would trade puts.
pub(crate) fn request_trades_puts(req: &Value) -> bool {
    let any = |v: &Value| {
        v.as_array()
            .into_iter()
            .flatten()
            .any(|s| s["strategy"].as_str().is_some_and(bm_blend::uses_puts))
    };
    match req["strategy"].as_str().unwrap_or_default().trim() {
        bm_agents::SWEEP => req["strategies"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|s| s.as_str().is_some_and(|x| bm_blend::uses_puts(x.trim()))),
        bm_agents::BLEND | bm_agents::STRESS => {
            any(&req["blend"]["risk_on"])
                || any(&req["blend"]["risk_off"])
                || any(&req["blend"]["three_state"]["neutral"])
        }
        bm_agents::BLEND_SEARCH | bm_agents::BLEND_WALK_FORWARD => {
            req["search"]["allow_puts"] == true
                && (any(&req["search"]["candidates"]) || any(&req["search"]["defensive"]))
        }
        id => bm_blend::uses_puts(id),
    }
}

impl ResearchApp<'_> {
    fn run(&self, req: &Value) -> Result<Value, String> {
        match req["strategy"].as_str().unwrap_or_default().trim() {
            bm_agents::STRESS => return self.run_stress(req),
            bm_agents::SWEEP => {
                let load = |s: &[String], r: &[String], from: i64, end: i64| {
                    self.app.load_history(s, r, from, end)
                };
                return sweep_request(&self.app.home, req, &load, now());
            }
            _ => {}
        }
        let (start, end) = window(req, now())?;
        match req["strategy"].as_str().unwrap_or_default().trim() {
            bm_agents::BLEND => {
                let spec = parse_regime(&req["blend"])?;
                self.run_blend(&spec, start, end)
            }
            bm_agents::BLEND_SEARCH => self.run_search(&req["search"], start, end),
            bm_agents::BLEND_WALK_FORWARD => {
                let (spec, wf) = parse_walk_forward(&req["search"], &req["wf"], start, end)?;
                let (required, optional) = bm_blend::search::data_symbols(&spec);
                let data = self.blend_data(required, optional, start, end)?;
                walk_forward_result(&spec, &wf, &data)
            }
            _ => self.run_catalog(req, start, end),
        }
    }

    /// A crash test of a saved blend (`blend_id`, as `blend_stress`) or of a proposed one
    /// (`blend`, a RegimeSpec; see [`stress_proposed`]).
    fn run_stress(&self, req: &Value) -> Result<Value, String> {
        let seeds = stress_seeds(req);
        match req["blend_id"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(id) => {
                let b = self.app.blend(id)?;
                let rep = self.app.blend_stress(id, Some(seeds))?;
                let spec = if b.is_allocator() {
                    json!(regime_spec_of(&b))
                } else {
                    Value::Null
                };
                Ok(stress_json(&rep, spec, id))
            }
            None => stress_proposed(&self.app.home, &parse_regime(&req["blend"])?, seeds, now()),
        }
    }

    fn run_catalog(&self, req: &Value, start: i64, end: i64) -> Result<Value, String> {
        let strategy = req["strategy"].as_str().unwrap_or_default().to_string();
        let info = bm_backtest::catalog()
            .into_iter()
            .find(|s| s.id == strategy)
            .ok_or_else(|| format!("unknown strategy `{strategy}`: use an id from the catalog, `blend`, `blend_search`, `blend_walk_forward`, `stress` or `sweep`"))?;
        let symbols: Vec<String> =
            serde_json::from_value(req["symbols"].clone()).unwrap_or_default();
        let base = BacktestRequest {
            strategy: strategy.clone(),
            // Compare with buy-and-hold of what the strategy trades, not always SPY.
            benchmark: symbols.first().cloned(),
            symbols,
            params: serde_json::from_value(req["params"].clone()).unwrap_or_default(),
            start: Some(start),
            end: Some(end),
            ..Default::default()
        };
        let full = self.app.backtest(&base)?;
        let split = split_at(start, end);
        let part = |s: i64, e: i64| {
            let mut r = base.clone();
            r.start = Some(s);
            r.end = Some(e);
            self.app.backtest(&r).ok().map(|r| r.metrics)
        };
        let (is_m, oos_m) = (part(start, split), part(split, end));
        // Resolved parameters: catalog defaults plus the requested overrides.
        let mut params: BTreeMap<String, f64> = info
            .params
            .iter()
            .map(|p| (p.key.clone(), p.default))
            .collect();
        params.extend(base.params.iter().map(|(k, v)| (k.clone(), *v)));
        let mut out = result_json(&full, start, end, json!(params));
        if let (Some(a), Some(b)) = (is_m, oos_m) {
            out["is_metrics"] = json!(a);
            out["oos_metrics"] = json!(b);
            out["split_date"] = json!(clock::ny_date(split));
        }
        Ok(out)
    }

    /// History for an allocating blend: its regime symbol, every sleeve's symbols, the VIX
    /// and the cash yield, from a year before `start` (warm-up).
    fn blend_data(
        &self,
        required: Vec<String>,
        optional: Vec<String>,
        start: i64,
        end: i64,
    ) -> Result<HashMap<String, Vec<bm_core::Bar>>, String> {
        let mut syms = required.clone();
        syms.extend(optional);
        for x in ["^VIX", "^IRX"] {
            syms.push(x.into());
        }
        self.app
            .load_history(&syms, &required, start - 400 * 86_400, end)
    }

    fn run_blend(&self, spec: &RegimeSpec, start: i64, end: i64) -> Result<Value, String> {
        let mut b = spec.blend()?;
        b.id = "research".into();
        let (required, optional) = b.data_symbols();
        let data = self.blend_data(required, optional, start, end)?;
        self.blend_result(&b, spec, &data, start, end)
    }

    /// Full-window run plus separate in-sample and out-of-sample runs of one blend.
    fn blend_result(
        &self,
        b: &Blend,
        spec: &RegimeSpec,
        data: &HashMap<String, Vec<bm_core::Bar>>,
        start: i64,
        end: i64,
    ) -> Result<Value, String> {
        let base = BacktestRequest {
            strategy: format!("blend:{}", b.id),
            symbols: b.symbols.clone(),
            benchmark: b.symbols.first().cloned(),
            start: Some(start),
            end: Some(end),
            ..Default::default()
        };
        let full = bm_blend::backtest(b, &base, data)?;
        let split = split_at(start, end);
        let part = |s: i64, e: i64| {
            let mut r = base.clone();
            r.start = Some(s);
            r.end = Some(e);
            bm_blend::backtest(b, &r, data).ok().map(|r| r.metrics)
        };
        let mut out = result_json(&full, start, end, json!({}));
        out["strategy"] = json!(bm_agents::BLEND);
        out["blend"] = json!(spec);
        out["uses_puts"] = json!(b.uses_puts());
        out["notes"] = json!(full.notes.iter().take(8).collect::<Vec<_>>());
        if let (Some(a), Some(c)) = (part(start, split), part(split, end)) {
            out["is_metrics"] = json!(a);
            out["oos_metrics"] = json!(c);
            out["split_date"] = json!(clock::ny_date(split));
        }
        Ok(out)
    }

    /// Search regime blends, then run the in-sample winner (rank 1) in full. Its in-sample
    /// and out-of-sample numbers are the search's own (one run, sliced at the split).
    fn run_search(&self, v: &Value, start: i64, end: i64) -> Result<Value, String> {
        let spec = parse_search(v, start, end)?;
        let (required, optional) = bm_blend::search::data_symbols(&spec);
        let data = self.blend_data(required, optional, start, end)?;
        self.search_result(&spec, &data, start, end)
    }

    fn search_result(
        &self,
        spec: &SearchSpec,
        data: &HashMap<String, Vec<bm_core::Bar>>,
        start: i64,
        end: i64,
    ) -> Result<Value, String> {
        let res = bm_blend::search::run(spec, data)?;
        let best = res
            .candidates
            .first()
            .ok_or("no blend passed the search's drawdown cap")?;
        let mut b = best.blend.clone();
        b.id = "research-search".into();
        b.validate()?;
        let regime = regime_spec_of(&b);
        let mut out = self.blend_result(&b, &regime, data, start, end)?;
        out["strategy"] = json!(bm_agents::BLEND_SEARCH);
        out["is_metrics"] = json!(best.is);
        out["oos_metrics"] = json!(best.oos);
        if let Ok(t) = res.split_date.parse::<i64>() {
            out["split_date"] = json!(clock::ny_date(t));
        }
        out["search"] = json!({
            "tried": res.tried,
            "picked": "rank 1 on the in-sample score; out-of-sample never chose it",
            "score": spec.score,
            "benchmark_is": res.benchmark_is,
            "benchmark_oos": res.benchmark_oos,
            "skipped": res.skipped.iter().take(5).collect::<Vec<_>>(),
            "notes": res.notes,
            "candidates": res.candidates.iter().map(|c| json!({
                "rank": c.rank,
                "name": c.blend.name,
                "is": c.is,
                "oos": c.oos,
                "held_up": c.held_up,
                "switches": c.switches,
                "blend": regime_spec_of(&c.blend),
            })).collect::<Vec<_>>(),
        });
        Ok(out)
    }
}

/// A walk-forward as a research result: the stitched out-of-sample curve is the curve and the
/// out-of-sample numbers; the in-sample numbers are the picks' own on their training windows,
/// averaged over the windows; `blend` is the latest pick, to request again as a plain blend.
fn walk_forward_result(
    spec: &SearchSpec,
    wf: &WfSpec,
    data: &HashMap<String, Vec<bm_core::Bar>>,
) -> Result<Value, String> {
    let r: WfResult = bm_blend::search::walk_forward(spec, wf, data)?;
    let picked: Vec<&bm_blend::search::WfWindow> =
        r.windows.iter().filter(|w| !w.sleeves.is_empty()).collect();
    let avg = |f: fn(&bm_backtest::Metrics) -> f64| {
        picked.iter().map(|w| f(&w.is)).sum::<f64>() / picked.len().max(1) as f64
    };
    let is_m = bm_backtest::Metrics {
        sharpe: avg(|m| m.sharpe),
        cagr: avg(|m| m.cagr),
        max_drawdown: avg(|m| m.max_drawdown),
        total_return: avg(|m| m.total_return),
        ..Default::default()
    };
    let synthetic = r.best.sleeves.iter().any(|s| {
        r.sleeves
            .iter()
            .any(|x| x.sleeve.label() == s.label && x.synthetic_options)
    });
    let regime = spec.regime.trim().to_uppercase();
    let mut out = json!({
        "strategy": bm_agents::BLEND_WALK_FORWARD,
        "name": format!("Walk-forward blend search, {} windows", r.windows.len()),
        "symbols": [if regime.is_empty() { "SPY".to_string() } else { regime }],
        "benchmark_symbol": r.benchmark_symbol,
        "start": clock::ny_date(r.t.first().copied().unwrap_or_default()),
        "end": clock::ny_date(r.t.last().copied().unwrap_or_default()),
        "params": {}, "synthetic": synthetic,
        "metrics": r.best.metrics, "benchmark_metrics": r.benchmark_metrics,
        "is_metrics": is_m, "oos_metrics": r.best.metrics,
        "split_date": clock::ny_date(r.oos_start),
        "t": r.t, "equity": r.best.equity, "benchmark": r.benchmark,
        "notes": r.notes.iter().take(8).collect::<Vec<_>>(),
        "walk_forward": {
            "train_days": r.train_days, "test_days": r.test_days, "anchored": r.anchored,
            "picked": "each window holds the best blend of the training bars before it; the curve is every test window stitched, all out of sample",
            "is_metrics": "the picks' own numbers on their training windows, averaged",
            "changes": r.changes, "change_rate": r.change_rate,
            "mean_is_score": r.mean_is_score, "mean_oos_score": r.mean_oos_score,
            "windows_beat_buy_hold": r.best.windows_beat,
            "top_k": r.top.as_ref().map(|t| json!({ "k": r.top_k, "metrics": t.metrics })),
            "picked_most": r.picks.iter().take(5).map(|p| json!({
                "strategy": p.label, "picks": p.picks, "in_top_k": p.in_top_k,
            })).collect::<Vec<_>>(),
            "windows": r.windows.iter().take(30).map(|w| json!({
                "test": format!("{} to {}", clock::ny_date(w.test_start), clock::ny_date(w.test_end)),
                "pick": w.pick, "is_score": w.is_score, "oos_return": w.oos_return,
                "buy_hold_return": w.benchmark_return, "changed": w.changed,
            })).collect::<Vec<_>>(),
        },
    });
    if let Some(b) = &r.latest {
        out["blend"] = json!(regime_spec_of(b));
    }
    Ok(out)
}

/// Seeds per scenario of a research crash test: 3 by default, at most
/// [`bm_agents::MAX_STRESS_SEEDS`].
pub(crate) fn stress_seeds(req: &Value) -> u32 {
    req["seeds"]
        .as_u64()
        .unwrap_or(3)
        .clamp(1, bm_agents::MAX_STRESS_SEEDS) as u32
}

/// Crash-test a blend the crew proposed (not saved): it runs every synthetic scenario and is
/// recorded in the backtest history under its content key (`search-<name>-<hash>`, so saving
/// the blend later keeps the run), with its per-scenario table beside it as `blend_stress` keeps
/// one (`blend_stress_report {run_id}`).
pub(crate) fn stress_proposed(
    home: &Path,
    spec: &RegimeSpec,
    seeds: u32,
    at: i64,
) -> Result<Value, String> {
    use crate::blend_history::{record, safe, search_key};
    let mut b = spec.blend()?;
    b.id = search_key(&b);
    let mut rep = crate::blend_stress::stress_blend(&b, seeds)?;
    rep.at = at;
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    rep.run_id = format!("{}-stress-{ms}", b.id);
    let mut run = crate::blend_stress::as_run(&b, &rep);
    run.notes.push(
        "Crash-tested by the research crew: an unsaved blend, kept under its content until saved."
            .into(),
    );
    record(home, &run)?;
    let dir = home.join("blends").join("stress").join(safe(&b.id));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}.json", safe(&rep.run_id)));
    let j = serde_json::to_string_pretty(&rep).map_err(|e| e.to_string())?;
    std::fs::write(&path, j).map_err(|e| format!("write {}: {e}", path.display()))?;
    Ok(stress_json(&rep, json!(spec), ""))
}

/// A crash test as the crew reads it. `blend` is the tested RegimeSpec (the crew matches it to
/// the blend's backtest); `blend_id` is the saved blend's id, empty for a proposed one.
fn stress_json(
    rep: &crate::blend_stress::BlendStressReport,
    blend: Value,
    blend_id: &str,
) -> Value {
    json!({
        "strategy": bm_agents::STRESS,
        "name": rep.blend_name,
        "blend": blend,
        "blend_id": blend_id,
        "history_blend_id": rep.blend_id,
        "run_id": rep.run_id,
        "seeds": rep.seeds,
        "label": rep.label,
        "blowups": rep.blowups,
        "blowup_dd": rep.blowup_dd,
        "worst_dd": rep.worst_dd,
        "worst_scenario": rep.worst_scenario,
        "scenarios": rep.scenarios.iter().map(|s| json!({
            "id": s.id, "title": s.title, "seeds": s.seeds,
            "median_return": s.median_return, "median_dd": s.median_dd,
            "worst_dd": s.worst_dd, "blowups": s.blowups,
            "spy_return": s.spy_return, "spy_dd": s.spy_dd,
        })).collect::<Vec<_>>(),
        "notes": rep.notes.iter().take(2).collect::<Vec<_>>(),
    })
}

/// The requested sweep: 1 to [`bm_agents::MAX_SWEEP_STRATEGIES`] named catalog strategies (no
/// put strategy unless `allow_puts`), up to [`bm_agents::MAX_SWEEP_CONFIGS`] grid points each
/// (6 by default), from `from` (default 2012-01-01).
pub(crate) fn parse_sweep(req: &Value) -> Result<crate::sweep::CatalogSweepSpec, String> {
    let mut ids: Vec<String> = Vec::new();
    for v in req["strategies"].as_array().into_iter().flatten() {
        let id = v
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or("sweep: `strategies` holds catalog ids")?;
        if !ids.iter().any(|x| x == id) {
            ids.push(id.to_string());
        }
    }
    let max = bm_agents::MAX_SWEEP_STRATEGIES;
    if ids.is_empty() || ids.len() > max {
        return Err(format!(
            "a research sweep names 1 to {max} catalog strategies"
        ));
    }
    let cat = bm_backtest::catalog();
    if let Some(id) = ids.iter().find(|id| !cat.iter().any(|s| &s.id == *id)) {
        return Err(format!("sweep: unknown strategy `{id}`"));
    }
    if req["allow_puts"] != true {
        if let Some(id) = ids.iter().find(|id| bm_blend::uses_puts(id)) {
            return Err(format!(
                "sweep: `{id}` trades puts, which this round does not allow"
            ));
        }
    }
    let from = req["from"]
        .as_str()
        .or(req["start"].as_str())
        .unwrap_or_default()
        .trim()
        .to_string();
    Ok(crate::sweep::CatalogSweepSpec {
        from,
        strategies: ids,
        max_configs: req["max_configs"]
            .as_u64()
            .unwrap_or(bm_agents::MAX_SWEEP_CONFIGS)
            .clamp(1, bm_agents::MAX_SWEEP_CONFIGS) as u32,
    })
}

/// Run a research sweep over `load`'s data and save it like `catalog_sweep` (one sweep per home
/// at a time; the Zoo leaderboard shows its rows). A strategy without data is skipped with the
/// reason.
pub(crate) fn sweep_request(
    home: &Path,
    req: &Value,
    load: &crate::blend_track::Loader,
    t_now: i64,
) -> Result<Value, String> {
    let spec = parse_sweep(req)?;
    let s = crate::sweep::run_tracked(home, &spec, load, t_now)?;
    Ok(json!({
        "strategy": bm_agents::SWEEP,
        "name": format!("Catalog sweep of {} strateg{}", spec.strategies.len(), if spec.strategies.len() == 1 { "y" } else { "ies" }),
        "id": s.id,
        "source": s.source,
        "from": s.spec.from,
        "max_configs": s.spec.max_configs,
        "backtests": s.backtests,
        "rows": s.rows.iter().map(|r| json!({
            "strategy": r.strategy, "symbols": r.symbols, "ranked": r.ranked,
            "sharpe": r.sharpe, "cagr": r.cagr, "max_dd": r.max_dd, "bh_cagr": r.bh_cagr,
            "hit_rate": r.hit_rate, "full_folds": r.full_folds, "dsr": r.dsr,
            "survives": r.survives, "puts": r.puts, "cfg": r.last_cfg,
        })).collect::<Vec<_>>(),
        "skipped": s.skipped,
        "notes": s.notes.iter().take(2).collect::<Vec<_>>(),
    }))
}

/// The fields every research result shares.
fn result_json(r: &BacktestResult, start: i64, end: i64, params: Value) -> Value {
    let (first, last) = (
        r.t.first().copied().unwrap_or(start),
        r.t.last().copied().unwrap_or(end),
    );
    json!({
        "strategy": r.strategy, "name": r.name, "symbols": r.symbols,
        "benchmark_symbol": r.benchmark_symbol,
        "start": clock::ny_date(first), "end": clock::ny_date(last),
        "params": params, "synthetic": r.synthetic_option_prices,
        "metrics": r.metrics, "benchmark_metrics": r.benchmark_metrics,
        "t": r.t, "equity": r.equity, "benchmark": r.benchmark,
    })
}

impl ResearchTools for ResearchApp<'_> {
    fn backtest(&self, req: &Value) -> Value {
        match self.run(req) {
            Ok(v) => v,
            Err(e) => json!({ "error": e }),
        }
    }

    /// The catalog, with put strategies marked (`"puts": true`) so researchers can avoid them.
    fn catalog(&self) -> Value {
        let mut v = serde_json::to_value(bm_backtest::catalog()).unwrap_or(Value::Null);
        for s in v.as_array_mut().into_iter().flatten() {
            let puts = s["id"].as_str().is_some_and(bm_blend::uses_puts);
            s["puts"] = json!(puts);
        }
        v
    }

    fn trades_puts(&self, req: &Value) -> bool {
        if req["strategy"] == bm_agents::STRESS {
            if let Some(id) = req["blend_id"].as_str().filter(|s| !s.trim().is_empty()) {
                return self.app.blend(id.trim()).is_ok_and(|b| b.uses_puts());
            }
        }
        request_trades_puts(req)
    }
}

/// Standard base64 (RFC 4648) so the UI can save the PDF without another dependency.
pub(crate) fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        s.push(T[(n >> 18) as usize & 63] as char);
        s.push(T[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        s.push(if c.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    s
}

/// Open a file with the OS default app (the PDF viewer). Both the Tauri app and `bm-server`
/// run on the user's machine, so this is the same in both.
/// Open a file or an `https://` URL with the OS default handler. On Windows this goes through
/// `rundll32 url.dll,FileProtocolHandler`, which takes the target as one argument (no shell
/// parsing, so `&` or `^` in a URL cannot run anything).
pub(crate) fn open_with_os(target: &std::ffi::OsStr) -> Result<(), String> {
    let is_url = target
        .to_str()
        .is_some_and(|s| s.starts_with("https://") || s.starts_with("http://"));
    let path = std::path::Path::new(target);
    if !is_url && !path.is_file() && !path.is_dir() {
        return Err(format!("{} does not exist", target.to_string_lossy()));
    }
    let mut cmd;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd = std::process::Command::new("rundll32");
        cmd.arg("url.dll,FileProtocolHandler")
            .arg(target)
            .creation_flags(0x0800_0000);
    }
    #[cfg(target_os = "macos")]
    {
        cmd = std::process::Command::new("open");
        cmd.arg(target);
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        cmd = std::process::Command::new("xdg-open");
        cmd.arg(target);
    }
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("cannot open {}: {e}", target.to_string_lossy()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str) -> AppService {
        let d = std::env::temp_dir().join(format!("bm-app-auto-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        AppService::open(&d).unwrap()
    }

    const T0: i64 = 1_600_000_000;

    fn bars(c: &[f64]) -> Vec<bm_core::Bar> {
        c.iter()
            .enumerate()
            .map(|(k, &p)| bm_core::Bar {
                t: T0 + k as i64 * 86_400,
                open: p,
                high: p * 1.005,
                low: p * 0.995,
                close: p,
                adj_close: p,
                volume: 1e6,
            })
            .collect()
    }

    /// Rise, crash, recover, with a wiggle: both regimes and an SMA200.
    fn wave(n: usize, m: f64) -> Vec<f64> {
        let ramp = |a: f64, b: f64, k: usize| -> Vec<f64> {
            (0..k)
                .map(|i| a + (b - a) * i as f64 / (k - 1) as f64)
                .collect()
        };
        let mut c = ramp(100.0, 220.0, n / 2);
        c.extend(ramp(220.0, 120.0, n / 4));
        c.extend(ramp(120.0, 260.0, n - n / 2 - n / 4));
        c.iter()
            .enumerate()
            .map(|(k, p)| m * p * (1.0 + 0.01 * ((k as f64) * 0.7).sin()))
            .collect()
    }

    fn data(n: usize) -> HashMap<String, Vec<bm_core::Bar>> {
        let mut d = HashMap::new();
        for (s, m) in [("SPY", 1.0), ("QQQ", 1.3), ("TQQQ", 2.0)] {
            d.insert(s.to_string(), bars(&wave(n, m)));
        }
        d
    }

    #[test]
    fn base64_matches_rfc4648() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn blend_requests_parse_validate_and_fill_equal_weights() {
        let spec = parse_regime(&json!({
            "regime": "qqq", "sma": 200, "vix_max": 30,
            "risk_on": [{"strategy": "levered_trend"}, {"strategy": "covered_call", "symbols": ["NVDA"], "params": {"delta": 0.3}}],
        }))
        .unwrap();
        assert_eq!(spec.name, "Research blend");
        assert!(spec.risk_on.iter().all(|s| (s.weight - 0.5).abs() < 1e-12));
        let b = spec.blend().unwrap();
        assert_eq!(b.symbols, ["QQQ"]);
        assert!(b.is_allocator() && !b.uses_puts());
        // Plain fields survive the round trip through the tree.
        let back = regime_spec_of(&b);
        assert_eq!(
            (back.sma, back.vix_max, back.regime.as_str()),
            (200, 30.0, "QQQ")
        );
        assert_eq!(back.risk_on, b.sleeves());
        assert!(back.risk_off.is_empty());

        assert!(parse_regime(&Value::Null).is_err());
        assert!(parse_regime(&json!({"risk_on": []})).is_err());
        assert!(parse_regime(&json!({"risk_on": "levered_trend"})).is_err());
        // Validation happens in RegimeSpec::blend: unknown ids and shares over 100% fail.
        let bad = parse_regime(&json!({"risk_on": [{"strategy": "nope"}]})).unwrap();
        assert!(bad.blend().is_err());
        let over = parse_regime(&json!({"risk_on": [
            {"strategy": "levered_trend", "weight": 0.7}, {"strategy": "rsi2", "weight": 0.7}]}))
        .unwrap();
        assert!(over.blend().is_err());
    }

    #[test]
    fn three_state_and_filter_requests_round_trip_through_the_tree() {
        let spec = parse_regime(&json!({
            "sma": 150,
            "risk_on": [{"strategy": "levered_trend"}],
            "risk_off": [{"strategy": "dual_momentum"}],
            "three_state": {"bull_at": 3, "bear_at": 1,
                "neutral": [{"strategy": "covered_call", "symbols": ["QQQ"]}, {"strategy": "xs_momentum"}]},
        }))
        .unwrap();
        let ts = spec.three_state.clone().unwrap();
        assert!(ts.neutral.iter().all(|s| (s.weight - 0.5).abs() < 1e-12));
        let b = spec.blend().unwrap();
        let back = regime_spec_of(&b);
        assert_eq!(back.sma, 150);
        assert_eq!(
            back.three_state.as_ref().map(|t| (t.bull_at, t.bear_at)),
            Some((3, 1))
        );
        assert_eq!(back.three_state.unwrap().neutral.len(), 2);
        assert_eq!(back.risk_off[0].strategy, "dual_momentum");
        // Two-state filters come back as filters.
        let two = parse_regime(&json!({
            "sma": 200, "filters": ["credit", "breadth"],
            "risk_on": [{"strategy": "levered_trend"}],
        }))
        .unwrap();
        let back = regime_spec_of(&two.blend().unwrap());
        assert_eq!(back.filters, [RegimeFilter::Credit, RegimeFilter::Breadth]);
        // A put strategy in the neutral bucket counts as trading puts.
        assert!(request_trades_puts(&json!({"strategy": bm_agents::BLEND,
            "blend": {"three_state": {"neutral": [{"strategy": "cash_secured_put"}]}}})));
        // Searches keep their market-signal options, bounded.
        let s = parse_search(
            &json!({"three_state": true, "filter_sets": [[], ["credit"], ["vix_term"], ["breadth"], ["curve"], ["credit", "breadth"]]}),
            T0,
            T0 + 1,
        )
        .unwrap();
        assert!(s.three_state);
        assert_eq!(s.filter_sets.len(), MAX_SEARCH_RULES);
    }

    #[test]
    fn search_requests_are_bounded_and_use_the_research_split() {
        let s = parse_search(
            &json!({"max_sleeves": 9, "top": 50, "is_frac": 0.5, "smas": [0, 50, 100, 150, 200, 250]}),
            T0,
            T0 + 900 * 86_400,
        )
        .unwrap();
        assert_eq!((s.max_sleeves, s.top, s.is_frac), (3, 5, 0.7));
        assert_eq!(s.smas.len(), MAX_SEARCH_RULES);
        assert_eq!(s.request.start, Some(T0));
        assert!(
            !s.allow_puts,
            "puts stay out unless the crew says otherwise"
        );
        let defaults = parse_search(&Value::Null, T0, T0 + 1).unwrap();
        assert!(defaults.candidates.is_empty(), "empty = aggressive pool");
        let many: Vec<Value> = (0..30).map(|_| json!({"strategy": "rsi2"})).collect();
        assert!(parse_search(&json!({ "candidates": many }), T0, T0 + 1).is_err());
        assert!(parse_search(&json!({"score": "luck"}), T0, T0 + 1).is_err());
    }

    #[test]
    fn walk_forward_requests_are_small_and_bounded() {
        let (s, w) = parse_walk_forward(
            &json!({"max_sleeves": 4, "smas": [0, 50, 100, 150, 200], "weightings": ["equal", "momentum"]}),
            &json!({"train_days": 5000, "test_days": 1, "top_k": 9, "anchored": true}),
            T0,
            T0 + 900 * 86_400,
        )
        .unwrap();
        assert_eq!(
            s.candidates.len(),
            MAX_WF_CANDIDATES,
            "empty = a slice of the pool"
        );
        assert!(s
            .candidates
            .iter()
            .all(|c| !bm_blend::uses_puts(&c.strategy)));
        assert_eq!((s.max_sleeves, s.smas.len(), s.weightings.len()), (2, 3, 1));
        assert_eq!(
            (w.train_days, w.test_days, w.top_k, w.anchored),
            (1260, 21, 3, true)
        );
        assert_eq!(s.request.start, Some(T0));
        let (_, w) = parse_walk_forward(&Value::Null, &Value::Null, T0, T0 + 1).unwrap();
        assert_eq!((w.train_days, w.test_days), (504, 126));
        let many: Vec<Value> = (0..9).map(|_| json!({"strategy": "rsi2"})).collect();
        assert!(
            parse_walk_forward(&json!({ "candidates": many }), &Value::Null, T0, T0 + 1).is_err()
        );
        assert!(parse_walk_forward(&Value::Null, &json!({"test_days": "x"}), T0, T0 + 1).is_err());
        let wf = |allow: bool| {
            json!({"strategy": "blend_walk_forward", "search": {
                "allow_puts": allow, "candidates": [{"strategy": "bull_put_spread"}]}})
        };
        assert!(request_trades_puts(&wf(true)));
        assert!(!request_trades_puts(&wf(false)));
    }

    #[test]
    fn walk_forward_results_are_out_of_sample_and_carry_the_latest_pick() {
        let d = data(900);
        let (start, end) = (T0 + 100 * 86_400, T0 + 899 * 86_400);
        let (s, w) = parse_walk_forward(
            &json!({"candidates": [
                {"strategy": "buy_hold", "symbols": ["QQQ"]},
                {"strategy": "buy_hold", "symbols": ["TQQQ"]}],
                "defensive": [{"strategy": "buy_hold", "symbols": ["SPY"]}],
                "smas": [0, 50], "vix_max": [0], "max_drawdown": 1.0}),
            &json!({"train_days": 200, "test_days": 100, "top_k": 2}),
            start,
            end,
        )
        .unwrap();
        let r = walk_forward_result(&s, &w, &d).unwrap();
        assert_eq!(r["strategy"], "blend_walk_forward");
        assert_eq!(r["oos_metrics"], r["metrics"]);
        assert!(r["is_metrics"]["sharpe"].as_f64().unwrap().is_finite());
        let wf = &r["walk_forward"];
        assert!(!wf["windows"].as_array().unwrap().is_empty());
        assert!(wf["top_k"]["metrics"].is_object());
        assert_eq!(
            r["t"].as_array().unwrap().len(),
            r["equity"].as_array().unwrap().len()
        );
        // The latest pick comes back as a plain blend request.
        parse_regime(&r["blend"]).unwrap().blend().unwrap();
    }

    #[test]
    fn put_requests_are_recognised() {
        assert!(request_trades_puts(
            &json!({"strategy": "cash_secured_put"})
        ));
        assert!(request_trades_puts(&json!({"strategy": "wheel"})));
        assert!(!request_trades_puts(&json!({"strategy": "covered_call"})));
        assert!(!request_trades_puts(&json!({"strategy": "levered_trend"})));
        let blend = |off: &str| {
            json!({"strategy": "blend", "blend": {
                "risk_on": [{"strategy": "levered_trend"}], "risk_off": [{"strategy": off}]}})
        };
        assert!(request_trades_puts(&blend("collar")));
        assert!(!request_trades_puts(&blend("dual_momentum")));
        let search = |allow: bool| {
            json!({"strategy": "blend_search", "search": {
                "allow_puts": allow, "candidates": [{"strategy": "bull_put_spread"}, {"strategy": "rsi2"}]}})
        };
        assert!(request_trades_puts(&search(true)));
        assert!(
            !request_trades_puts(&search(false)),
            "the search drops them itself"
        );
        // The catalog shown to researchers marks put strategies.
        let a = app("catalog");
        let cat = ResearchApp { app: &a }.catalog();
        let put = |id: &str| {
            cat.as_array()
                .unwrap()
                .iter()
                .find(|s| s["id"] == id)
                .map(|s| s["puts"].clone())
        };
        assert_eq!(put("cash_secured_put"), Some(json!(true)));
        assert_eq!(put("covered_call"), Some(json!(false)));
    }

    #[test]
    fn blend_and_search_results_carry_in_and_out_of_sample_numbers() {
        let a = app("blendrun");
        let tools = ResearchApp { app: &a };
        let d = data(900);
        let (start, end) = (T0 + 300 * 86_400, T0 + 899 * 86_400);
        let spec = parse_regime(&json!({
            "name": "QQQ trend", "regime": "SPY", "sma": 100,
            "risk_on": [{"strategy": "buy_hold", "symbols": ["TQQQ"], "weight": 0.5},
                        {"strategy": "buy_hold", "symbols": ["QQQ"], "weight": 0.5}],
        }))
        .unwrap();
        let mut b = spec.blend().unwrap();
        b.id = "research".into();
        let r = tools.blend_result(&b, &spec, &d, start, end).unwrap();
        assert_eq!(r["strategy"], "blend");
        assert_eq!(r["name"], "QQQ trend");
        assert_eq!(r["blend"]["sma"], 100);
        assert_eq!(r["uses_puts"], false);
        assert!(
            r["is_metrics"].is_object() && r["oos_metrics"].is_object(),
            "{r}"
        );
        assert_eq!(r["split_date"], json!(clock::ny_date(split_at(start, end))));
        assert!(r["equity"].as_array().unwrap().len() > 100);
        assert!(r["metrics"]["sharpe"].as_f64().unwrap().is_finite());

        let s = parse_search(
            &json!({"candidates": [
                {"strategy": "buy_hold", "symbols": ["QQQ"]},
                {"strategy": "buy_hold", "symbols": ["TQQQ"]},
                {"strategy": "cash_secured_put", "symbols": ["QQQ"]}],
                "defensive": [{"strategy": "buy_hold", "symbols": ["SPY"]}],
                "smas": [0, 100], "vix_max": [0], "max_sleeves": 2, "max_drawdown": 1.0}),
            start,
            end,
        )
        .unwrap();
        let r = tools.search_result(&s, &d, start, end).unwrap();
        assert_eq!(r["strategy"], "blend_search");
        let cands = r["search"]["candidates"].as_array().unwrap();
        assert!(!cands.is_empty() && cands.len() <= 5);
        assert!(r["search"]["tried"].as_u64().unwrap() > 0);
        // The published curve is the in-sample winner's; its numbers are the search's own.
        assert_eq!(r["is_metrics"], cands[0]["is"]);
        assert_eq!(r["oos_metrics"], cands[0]["oos"]);
        assert!(r["blend"]["risk_on"]
            .as_array()
            .is_some_and(|v| !v.is_empty()));
        let text = r.to_string();
        assert!(!text.contains("cash_secured_put"), "puts were left out");
        // The picked blend can be requested again as a plain blend.
        let again = parse_regime(&r["blend"]).unwrap();
        again.blend().unwrap();
    }

    #[test]
    fn auto_research_feed_is_off_by_default_and_bounded() {
        let a = app("feed");
        let f = a
            .schedule()
            .into_iter()
            .find(|f| f.id == crate::feeds::RESEARCH)
            .unwrap();
        assert!(
            !f.enabled,
            "never runs up Claude usage unless the user turns it on"
        );
        assert_eq!(
            (f.interval_secs, f.min_secs, f.max_secs),
            (10_800, 1_800, 86_400)
        );
        assert_eq!(f.kind, "research");
        assert!(f.detail.contains(&AUTO_ROUNDS_PER_DAY.to_string()));
        // Other feeds still default to on.
        assert!(a
            .schedule()
            .iter()
            .filter(|f| f.kind != "research")
            .all(|f| f.enabled));
        let f = a
            .set_schedule(crate::feeds::RESEARCH, None, Some(60))
            .unwrap();
        let f = f.iter().find(|f| f.id == crate::feeds::RESEARCH).unwrap();
        assert_eq!(f.interval_secs, 1_800, "clamped to the 30-minute minimum");
        assert!(!f.enabled, "changing the interval does not turn it on");
        let f = a
            .set_schedule(crate::feeds::RESEARCH, Some(true), Some(10 * 86_400))
            .unwrap();
        let f = f.iter().find(|f| f.id == crate::feeds::RESEARCH).unwrap();
        assert!(f.enabled);
        assert_eq!(f.interval_secs, 86_400, "clamped to one day");
    }

    #[test]
    fn auto_rounds_rotate_goals_and_stop_at_the_daily_cap() {
        let mut st = AutoState::default();
        let (day, every) = ("2026-12-14", 1_800);
        let mut t = 1_000_000;
        assert_eq!(
            st.due(day, t, false, every, true, false),
            Err("auto research is off")
        );
        assert_eq!(
            st.due(day, t, true, every, false, false),
            Err("the scheduler is off")
        );
        assert_eq!(
            st.due(day, t, true, every, true, true),
            Err("a research round is running")
        );
        let mut goals = Vec::new();
        for _ in 0..AUTO_ROUNDS_PER_DAY {
            let g = st.due(day, t, true, every, true, false).unwrap();
            assert_eq!(st.claim(day, t), g);
            goals.push(g);
            if st.rounds_today < AUTO_ROUNDS_PER_DAY {
                assert_eq!(
                    st.due(day, t + 60, true, every, true, false),
                    Err("not due yet")
                );
            }
            t += every;
        }
        assert_eq!(goals, (0..AUTO_ROUNDS_PER_DAY as usize).collect::<Vec<_>>());
        assert_eq!(st.last_goal, bm_agents::auto_goal(5));
        assert_eq!(
            st.due(day, t, true, every, true, false),
            Err("today's auto research rounds are used up")
        );
        // A new day resets the count; the rotation carries on and wraps.
        assert_eq!(st.due("2026-12-15", t, true, every, true, false), Ok(0));
        st.claim("2026-12-15", t);
        assert_eq!((st.rounds_today, st.next_goal), (1, 1));
        // Every rotated goal is aggressive and asks for no puts.
        for g in bm_agents::AUTO_GOALS {
            assert!(!bm_agents::goal_allows_puts(g), "{g}");
            assert!(
                g.contains("out of sample") || g.contains("out-of-sample"),
                "{g}"
            );
        }
    }

    #[test]
    fn claiming_an_auto_round_needs_the_feed_on_and_respects_the_interval() {
        let a = app("claim");
        let t = now();
        assert_eq!(a.claim_auto_research(t), None, "off by default");
        a.set_schedule(crate::feeds::RESEARCH, Some(true), Some(1_800))
            .unwrap();
        let goal = a.claim_auto_research(t).expect("due");
        assert!(goal.starts_with(bm_agents::auto_goal(0)), "{goal}");
        assert!(goal.contains("round 1 of at most 6"), "{goal}");
        assert_eq!(a.claim_auto_research(t + 60), None, "interval not passed");
        let f = a
            .schedule()
            .into_iter()
            .find(|f| f.id == crate::feeds::RESEARCH)
            .unwrap();
        assert_eq!((f.last_run, f.items), (Some(t), 1));
        a.sched().on = false;
        assert_eq!(a.claim_auto_research(t + 1_800), None, "scheduler off");
        a.sched().on = true;
        let goal = a.claim_auto_research(t + 1_800).expect("due again");
        assert!(goal.starts_with(bm_agents::auto_goal(1)), "{goal}");
    }

    /// Weekday bars from 2011-01-03 to `last` (days since epoch): a drifting wave per symbol;
    /// `^VIX` near 18, `^IRX` at 2%.
    fn series(sym: &str, last: i64) -> Vec<bm_core::Bar> {
        let seed = sym.bytes().map(u64::from).sum::<u64>() % 97;
        let first = clock::days_from_civil(2011, 1, 3);
        (first..=last)
            .filter(|d| (1..=5).contains(&(d + 4).rem_euclid(7)))
            .enumerate()
            .map(|(k, d)| {
                let x = k as f64;
                let p = match sym {
                    "^VIX" => 18.0 + 5.0 * (x * 0.03 + seed as f64).sin(),
                    "^IRX" => 2.0,
                    _ => {
                        (50.0 + seed as f64)
                            * (1.0 + 0.0003 * x)
                            * (1.0 + 0.08 * (x * 0.021 + seed as f64).sin())
                    }
                };
                bm_core::Bar {
                    t: d * 86_400 + 14 * 3600 + 30 * 60,
                    open: p,
                    high: p * 1.01,
                    low: p * 0.99,
                    close: p,
                    adj_close: p,
                    volume: 1e6,
                }
            })
            .collect()
    }

    #[test]
    fn research_sweeps_are_small_skip_missing_data_and_are_saved() {
        let sweep = |v: Value| parse_sweep(&v);
        assert!(sweep(json!({})).unwrap_err().contains("1 to 6"));
        assert!(
            sweep(json!({"strategies": ["a", "b", "c", "d", "e", "f", "g"]}))
                .unwrap_err()
                .contains("1 to 6")
        );
        assert!(sweep(json!({"strategies": ["nope"]}))
            .unwrap_err()
            .contains("unknown strategy"));
        assert!(sweep(json!({"strategies": ["cash_secured_put"]}))
            .unwrap_err()
            .contains("puts"));
        assert!(sweep(json!({"strategies": ["cash_secured_put"], "allow_puts": true})).is_ok());
        let s = sweep(json!({"strategies": ["golden_cross", " golden_cross"], "max_configs": 50}))
            .unwrap();
        assert_eq!(
            (s.strategies.len(), s.max_configs, s.from.as_str()),
            (1, 6, "")
        );
        assert!(request_trades_puts(
            &json!({"strategy": "sweep", "strategies": ["rsi2", "wheel"]})
        ));
        assert!(!request_trades_puts(
            &json!({"strategy": "sweep", "strategies": ["rsi2"]})
        ));

        // A strategy whose default symbols this machine has no data for is skipped with why.
        let cat = bm_backtest::catalog();
        let stock = cat.iter().find(|i| i.id == "golden_cross").unwrap();
        let used: Vec<String> = stock
            .required_symbols
            .iter()
            .cloned()
            .chain(["SPY".into(), "^IRX".into(), "^VIX".into()])
            .collect();
        let gone = cat
            .iter()
            .find(|i| {
                !bm_blend::uses_puts(&i.id)
                    && !i.required_symbols.is_empty()
                    && i.required_symbols.iter().all(|s| !used.contains(s))
            })
            .expect("a strategy on other symbols");
        let missing = gone.required_symbols[0].clone();
        let last = clock::days_from_civil(2024, 6, 28);
        let load = |syms: &[String], required: &[String], _: i64, _: i64| {
            let mut out = HashMap::new();
            for s in syms {
                if *s == missing {
                    if required.contains(s) {
                        return Err(format!("no history for {s}"));
                    }
                    continue;
                }
                out.insert(s.clone(), series(s, last));
            }
            Ok(out)
        };
        let a = app("sweep");
        let req = json!({"strategy": "sweep", "strategies": [stock.id, gone.id],
                         "max_configs": 2, "from": "2012-01-03", "allow_puts": false});
        let r = sweep_request(&a.home, &req, &load, last * 86_400 + 22 * 3600).unwrap();
        assert_eq!(r["strategy"], bm_agents::SWEEP);
        assert_eq!(r["max_configs"], 2);
        let rows = r["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 1, "{r}");
        assert_eq!(rows[0]["strategy"], "golden_cross");
        assert!(rows[0]["sharpe"].as_f64().unwrap().is_finite());
        assert!(rows[0]["cagr"].as_f64().unwrap().is_finite());
        assert_eq!(rows[0]["puts"], false);
        assert_eq!(r["skipped"][0]["strategy"], gone.id.as_str());
        assert!(r["skipped"][0]["reason"]
            .as_str()
            .unwrap()
            .contains(&missing));
        // Saved like a catalog sweep: the Zoo view's newest sweep.
        assert_eq!(crate::sweep::latest(&a.home).unwrap().id, r["id"]);
        // Too many strategies never reach the sweep.
        let big = json!({"strategy": "sweep", "strategies": ["golden_cross", "rsi2", "macd", "sma_cross", "buy_hold", "dual_momentum", "vol_target"]});
        assert!(sweep_request(&a.home, &big, &load, last * 86_400)
            .unwrap_err()
            .contains("1 to 6"));
    }

    #[test]
    fn research_crash_tests_record_a_proposed_blend_and_read_a_saved_one() {
        assert_eq!(stress_seeds(&json!({})), 3);
        assert_eq!(stress_seeds(&json!({"seeds": 40})), 5);
        assert_eq!(stress_seeds(&json!({"seeds": 0})), 1);
        let wheel = json!({"strategy": "stress", "blend": {"risk_on": [{"strategy": "wheel"}]}});
        assert!(request_trades_puts(&wheel));

        let a = app("stress");
        let tools = ResearchApp { app: &a };
        // The crew sends back the blend its backtest returned: parsing it again changes nothing,
        // so the crash test's blend matches the backtest's.
        let once = json!(parse_regime(&json!({"name": "All in UPRO",
            "risk_on": [{"strategy": "buy_hold", "symbols": ["UPRO"]}]}))
        .unwrap());
        assert_eq!(json!(parse_regime(&once).unwrap()), once);
        let r = tools.backtest(&json!({"strategy": "stress", "seeds": 1, "blend": once}));
        assert!(r.get("error").is_none(), "{r}");
        assert_eq!(r["strategy"], bm_agents::STRESS);
        assert_eq!(r["blend"], once);
        assert_eq!(
            (r["seeds"].as_u64(), r["blend_id"].as_str()),
            (Some(1), Some(""))
        );
        assert_eq!(
            r["scenarios"].as_array().unwrap().len(),
            bm_lab::stress::scenarios().len()
        );
        assert!(
            r["blowups"].as_u64().unwrap() > 0,
            "a 3x fund blows up: {r}"
        );
        assert!(r["label"].as_str().unwrap().contains("not market data"));
        // Recorded in the history under the blend's content key, with its table.
        let hid = r["history_blend_id"].as_str().unwrap();
        assert!(hid.starts_with("search-"), "{hid}");
        let run_id = r["run_id"].as_str().unwrap();
        let hist = a.blend_history(Some(hid));
        let run = hist.runs.iter().find(|x| x.id == run_id).expect("a run");
        assert_eq!(run.source, bm_blend::history::RunSource::Stress);
        let table = a.blend_stress_report(run_id).unwrap();
        assert_eq!(table.blowups as u64, r["blowups"].as_u64().unwrap());

        // A saved blend by id, recorded under its own id.
        let spec = parse_regime(&json!({"name": "Hold SPY",
            "risk_on": [{"strategy": "buy_hold", "symbols": ["SPY"]}]}))
        .unwrap();
        let saved = a.save_blend(spec.blend().unwrap()).unwrap();
        let req = json!({"strategy": "stress", "blend_id": saved.id, "seeds": 1});
        assert!(!tools.trades_puts(&req));
        let r = tools.backtest(&req);
        assert!(r.get("error").is_none(), "{r}");
        assert_eq!(r["blend_id"], saved.id.as_str());
        assert_eq!(r["blend"]["name"], "Hold SPY");
        assert!(a
            .blend_history(Some(&saved.id))
            .runs
            .iter()
            .any(|x| x.id == r["run_id"]));
        let none = tools.backtest(&json!({"strategy": "stress", "blend_id": "nope"}));
        assert!(none["error"].is_string());
        let empty = tools.backtest(&json!({"strategy": "stress"}));
        assert!(empty["error"].is_string());
    }
}
