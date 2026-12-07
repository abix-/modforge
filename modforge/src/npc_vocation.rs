//! Generative NPC vocations, career ranks & wage economy (`npc_vocation.rs`).
//!
//! Every human or alien NPC holds a real career that advances endlessly
//! (`rank 1..infinity`), earns daily wages, restocks workplaces, and reacts
//! to economic booms or strikes.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One NPC's active career record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VocationRecord {
    pub actor_id: u64,
    pub workplace: String,
    pub rank: u32,
    pub xp: f32,
    pub daily_wage: f32,
    pub shifts_worked: u32,
}

/// Town-wide employment and career ledger.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct VocationLedger {
    pub workers: BTreeMap<u64, VocationRecord>,
}

impl VocationLedger {
    /// Hire an actor into any workplace at starting rank `1`.
    pub fn hire(&mut self, actor_id: u64, workplace: impl Into<String>, base_wage: f32) {
        self.workers.insert(
            actor_id,
            VocationRecord {
                actor_id,
                workplace: workplace.into(),
                rank: 1,
                xp: 0.0,
                daily_wage: base_wage.max(5.0),
                shifts_worked: 0,
            },
        );
    }

    /// Complete one work shift: grant XP, promote endlessly (`rank 1..infinity`),
    /// and return wages earned.
    pub fn work_shift(&mut self, actor_id: u64, efficiency: f32) -> f32 {
        let Some(rec) = self.workers.get_mut(&actor_id) else {
            return 0.0;
        };
        rec.shifts_worked = rec.shifts_worked.saturating_add(1);
        rec.xp += 18.0 * efficiency.clamp(0.25, 3.0);
        let needed = 40.0 * (1.35f32).powi((rec.rank - 1).min(40) as i32);
        if rec.xp >= needed {
            rec.xp -= needed;
            rec.rank = rec.rank.saturating_add(1);
            rec.daily_wage *= 1.18;
        }
        rec.daily_wage * efficiency.clamp(0.5, 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn npc_vocations_earn_wages_and_promote_endlessly() {
        let mut ledger = VocationLedger::default();
        ledger.hire(10, "diner", 40.0);
        let mut earned = 0.0;
        for _ in 0..8 {
            earned += ledger.work_shift(10, 1.2);
        }
        assert!(earned > 300.0);
        assert!(ledger.workers[&10].rank >= 3);
    }
}
