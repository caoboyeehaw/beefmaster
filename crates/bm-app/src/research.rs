//! App side of the research crew: dispatch commands, the backtest tool the researchers call,
//! and PDF delivery. Research is backtest-only: nothing here touches the broker.

use std::collections::BTreeMap;

use bm_agents::{AgentPatch, ResearchCrew, ResearchTools};
use bm_backtest::BacktestRequest;
use serde_json::{json, Value};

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
                    "{enabled} of {} enabled, lead {} {}, on demand only",
                    agents.len(),
                    lead.model,
                    lead.effort
                ),
                None,
            )
        }
    }
}

/// The tool the researchers' structured actions run: catalog backtests with a 70/30
/// in-sample / out-of-sample split (same parameters on both halves, not a refit).
struct ResearchApp<'a> {
    app: &'a AppService,
}

impl ResearchApp<'_> {
    fn run(&self, req: &Value) -> Result<Value, String> {
        let t_now = now();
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
        let strategy = req["strategy"].as_str().unwrap_or_default().to_string();
        let info = bm_backtest::catalog()
            .into_iter()
            .find(|s| s.id == strategy)
            .ok_or_else(|| format!("unknown strategy `{strategy}`: use an id from the catalog"))?;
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
        let split = start + (end - start) * 7 / 10;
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
        let (first, last) = (
            full.t.first().copied().unwrap_or(start),
            full.t.last().copied().unwrap_or(end),
        );
        let mut out = json!({
            "strategy": full.strategy, "name": full.name, "symbols": full.symbols,
            "benchmark_symbol": full.benchmark_symbol,
            "start": clock::ny_date(first), "end": clock::ny_date(last),
            "params": params, "synthetic": full.synthetic_option_prices,
            "metrics": full.metrics, "benchmark_metrics": full.benchmark_metrics,
            "t": full.t, "equity": full.equity, "benchmark": full.benchmark,
        });
        if let (Some(a), Some(b)) = (is_m, oos_m) {
            out["is_metrics"] = json!(a);
            out["oos_metrics"] = json!(b);
            out["split_date"] = json!(clock::ny_date(split));
        }
        Ok(out)
    }
}

impl ResearchTools for ResearchApp<'_> {
    fn backtest(&self, req: &Value) -> Value {
        match self.run(req) {
            Ok(v) => v,
            Err(e) => json!({ "error": e }),
        }
    }

    fn catalog(&self) -> Value {
        serde_json::to_value(bm_backtest::catalog()).unwrap_or(Value::Null)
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
    use super::base64;

    #[test]
    fn base64_matches_rfc4648() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }
}
