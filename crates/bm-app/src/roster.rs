//! Pools (paper accounts the user creates) and the trading roster (who trades in which pool,
//! with what name and look). Edits wait for no cycle: while one runs they are refused.

use bm_agents::{Crew, RosterPatch, ROLE_PRESETS};
use bm_core::{Account, AgentInfo};
use serde_json::{json, Value};

use crate::AppService;

impl AppService {
    /// Run `f` on the crew unless a cycle holds it; refresh the agents snapshot after.
    pub(crate) fn crew_edit<T>(
        &self,
        f: impl FnOnce(&mut Crew) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut crew = self
            .crew
            .try_lock()
            .map_err(|_| "a crew cycle is running; try again when it ends".to_string())?;
        let out = f(&mut crew)?;
        self.sched().agents = crew.agents();
        Ok(out)
    }

    pub(crate) fn pool_exists(&self, id: &str) -> Result<(), String> {
        match self.broker().account(id) {
            Some(_) => Ok(()),
            None => Err(format!("no pool `{id}`")),
        }
    }

    pub fn create_pool(&self, label: &str, cash: f64) -> Result<Account, String> {
        self.broker().create_pool(label, cash)
    }

    pub fn rename_pool(&self, id: &str, label: &str) -> Result<Account, String> {
        self.broker().rename_pool(id, label)
    }

    /// Delete a pool; its agents (and the ensemble, if it pointed there) move to the first
    /// remaining pool.
    pub fn delete_pool(&self, id: &str) -> Result<Value, String> {
        let to = self
            .broker()
            .accounts()
            .into_iter()
            .map(|a| a.id)
            .find(|x| x != id)
            .ok_or("cannot delete the last pool")?;
        self.crew_edit(|crew| {
            self.broker().delete_pool(id)?;
            let moved = crew.reassign_pool(id, &to);
            self.forget_pool_mix(id);
            Ok(json!({ "deleted": id, "moved_to": to, "moved": moved }))
        })
    }

    fn blend_exists(&self, p: &RosterPatch) -> Result<(), String> {
        match &p.blend {
            Some(b) if !b.trim().is_empty() && !self.blends().iter().any(|x| x.id == b.trim()) => {
                Err(format!("no blend `{b}`"))
            }
            _ => Ok(()),
        }
    }

    pub fn add_agent(&self, p: RosterPatch) -> Result<AgentInfo, String> {
        if let Some(pool) = &p.pool {
            self.pool_exists(pool)?;
        }
        self.blend_exists(&p)?;
        self.crew_edit(|crew| crew.add_agent(p))
    }

    pub fn update_agent(&self, id: &str, p: RosterPatch) -> Result<AgentInfo, String> {
        if let Some(pool) = &p.pool {
            self.pool_exists(pool)?;
        }
        self.blend_exists(&p)?;
        self.crew_edit(|crew| crew.update_agent(id, p))
    }

    pub fn delete_agent(&self, id: &str) -> Result<(), String> {
        self.crew_edit(|crew| crew.delete_agent(id))
    }

    /// Crew-wide settings: the ensemble pool and the role presets for new agents.
    pub fn crew_settings(&self) -> Value {
        let ensemble = match self.crew.try_lock() {
            Ok(c) => c.ensemble_pool().to_string(),
            Err(_) => String::new(),
        };
        json!({
            "ensemble_pool": ensemble,
            "role_presets": ROLE_PRESETS.iter().map(|(r, f)| json!({ "role": r, "focus": f })).collect::<Vec<_>>(),
        })
    }

    pub fn set_ensemble_pool(&self, pool: &str) -> Result<Value, String> {
        self.pool_exists(pool)?;
        self.crew_edit(|crew| {
            crew.set_ensemble_pool(pool);
            Ok(())
        })?;
        Ok(self.crew_settings())
    }
}
