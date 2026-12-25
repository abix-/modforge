//! Disguises, Forged Clearances, Checkpoint Scans & GTA Wanted Heat
//! (Mega-Batch #4, topside-goal North Star).
//!
//! 100% DRY across human checkpoints, rival bunkers, and alien studio security:
//! any actor (player or NPC spy/thief) can wear a disguise, forge security
//! credentials, pass or fail scanner checks, and accumulate/shed wanted heat
//! per society.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::roll::salted_index;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Disguise {
    pub apparent_faction: String,
    pub apparent_species: String,
    /// 0.0 (sloppy) to 1.0 (flawless).
    pub quality: f32,
    pub clearance_level: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StealthLedger {
    /// GTA-style wanted heat per `(society, actor_or_faction)` in `0.0..=5.0`.
    pub heat: BTreeMap<(String, String), f32>,
}

impl StealthLedger {
    pub fn heat_of(&self, society: &str, subject: &str) -> f32 {
        self.heat
            .get(&(society.to_string(), subject.to_string()))
            .copied()
            .unwrap_or(0.0)
    }

    pub fn add_heat(&mut self, society: &str, subject: &str, delta: f32) -> f32 {
        let slot = self
            .heat
            .entry((society.to_string(), subject.to_string()))
            .or_insert(0.0);
        *slot = (*slot + delta.max(0.0)).clamp(0.0, 5.0);
        *slot
    }

    /// Decay wanted heat while out of sight / in dark-mode.
    pub fn cool_down(&mut self, rate: f32) {
        let r = rate.max(0.0);
        for v in self.heat.values_mut() {
            *v = (*v - r).max(0.0);
        }
    }

    /// Check whether `disguise` passes a checkpoint requiring `min_clearance`
    /// with `scanner_strength` (0.0..=1.0).
    pub fn pass_checkpoint(
        &self,
        society: &str,
        subject: &str,
        disguise: Option<&Disguise>,
        min_clearance: u32,
        scanner_strength: f32,
        seed: u64,
    ) -> bool {
        let Some(d) = disguise else {
            return min_clearance == 0 && self.heat_of(society, subject) < 1.0;
        };
        if d.clearance_level < min_clearance {
            return false;
        }
        let heat_penalty = self.heat_of(society, subject) * 0.12;
        let pass_chance = (d.quality - scanner_strength * 0.5 - heat_penalty).clamp(0.05, 0.98);
        let roll = (salted_index(seed, 19, 100) as f32) / 100.0;
        roll < pass_chance
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_quality_disguise_passes_checkpoints_and_wanted_heat_cools_down() {
        let mut st = StealthLedger::default();
        let d = Disguise {
            apparent_faction: "alien_network".into(),
            apparent_species: "alien".into(),
            quality: 0.95,
            clearance_level: 3,
        };
        assert!(st.pass_checkpoint("alien_network", "player", Some(&d), 2, 0.2, 42));
        assert!(
            !st.pass_checkpoint("alien_network", "player", Some(&d), 4, 0.2, 42),
            "clearance too low"
        );
        st.add_heat("town", "player", 3.0);
        assert_eq!(st.heat_of("town", "player"), 3.0);
        st.cool_down(1.5);
        assert_eq!(st.heat_of("town", "player"), 1.5);
    }
}
