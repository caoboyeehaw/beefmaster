//! Action limiter: what the agents may do, set by the user from the top bar. Risk limits are
//! still enforced by `bm-risk` in `PaperBroker::submit`; this only lets the user tighten (or
//! loosen up to `bm_risk::CEILING`) them, and gates agent orders before they are submitted.

use bm_risk::RiskLimits;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::AppService;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct ActionLimits {
    /// Per-order and per-pool risk limits, applied to every order (user and agent).
    pub risk: RiskLimits,
    /// Off: agent proposals are posted as held, never submitted.
    pub agents_can_trade: bool,
    /// Most agent orders submitted per cycle (the rest are held).
    pub max_agent_orders_per_cycle: u32,
    /// Crew token budget per local day, across all trading agents.
    #[ts(type = "number")]
    pub daily_token_budget: u64,
}

impl Default for ActionLimits {
    fn default() -> Self {
        Self {
            risk: RiskLimits::default(),
            agents_can_trade: true,
            max_agent_orders_per_cycle: 10,
            daily_token_budget: bm_agents::DEFAULT_DAILY_BUDGET,
        }
    }
}

impl ActionLimits {
    pub fn validate(&self) -> Result<(), String> {
        self.risk.validate()?;
        if self.max_agent_orders_per_cycle > 100 {
            return Err("agent orders per cycle must be 0 to 100".into());
        }
        if !(10_000..=50_000_000).contains(&self.daily_token_budget) {
            return Err("daily token budget must be 10,000 to 50,000,000".into());
        }
        Ok(())
    }
}

pub(crate) fn load(home: &std::path::Path) -> ActionLimits {
    std::fs::read_to_string(home.join("limits.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<ActionLimits>(&s).ok())
        .filter(|l| l.validate().is_ok())
        .unwrap_or_default()
}

impl AppService {
    pub fn action_limits(&self) -> ActionLimits {
        self.limits.lock().map(|l| l.clone()).unwrap_or_default()
    }

    pub fn set_action_limits(&self, l: ActionLimits) -> Result<ActionLimits, String> {
        l.validate()?;
        let j = serde_json::to_string_pretty(&l).map_err(|e| e.to_string())?;
        std::fs::write(self.home.join("limits.json"), j).map_err(|e| e.to_string())?;
        *self.limits.lock().map_err(|e| e.to_string())? = l.clone();
        // A running cycle picks the budget up at its next start.
        if let Ok(mut crew) = self.crew.try_lock() {
            crew.set_daily_budget(l.daily_token_budget);
            self.sched().agents = crew.agents();
        }
        Ok(l)
    }
}
