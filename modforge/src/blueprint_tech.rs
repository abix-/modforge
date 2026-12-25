//! Rust Blueprint Study & Endless Tier-N Scaling (`blueprint_tech.rs`).
//!
//! Pure engine-agnostic endless progression layer (`Research 1`):
//! - Study ANY looted item at the Research Table (consumes sample + scrap)
//!   to unlock its permanent crafting Blueprint for your faction.
//! - **Endless Tier-N Workbench & Gear Scaling:** Zero arbitrary level cap
//!   (tier 1 -> tier 10 -> tier 100 -> tier 5,000+ across escalating storms!).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// Endless Tier-N scaling formulas (zero hard tier ceiling!).
pub fn tier_stat_scale(tier: u32) -> f32 {
    let t = tier.max(1) as f32;
    1.0 + (t - 1.0) * 0.22 + (t.ln() * 0.15)
}

/// Scrap cost to study an item of `tier` at the Research Table.
pub fn research_scrap_cost(tier: u32) -> u32 {
    let t = tier.max(1);
    25u32
        .saturating_mul(t)
        .saturating_add(t.saturating_mul(t).saturating_mul(5))
}

/// Per-faction blueprint library & endless workbench tier tracker.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BlueprintLibrary {
    /// Faction -> unlocked item blueprint names.
    pub known_blueprints: BTreeMap<String, BTreeSet<String>>,
    /// Faction -> highest workbench tier unlocked (1..=u32::MAX, endless!).
    pub workbench_tier: BTreeMap<String, u32>,
}

impl BlueprintLibrary {
    pub fn knows(&self, faction: &str, item: &str) -> bool {
        self.known_blueprints
            .get(faction)
            .is_some_and(|set| set.contains(item))
    }

    pub fn current_tier(&self, faction: &str) -> u32 {
        self.workbench_tier.get(faction).copied().unwrap_or(1)
    }

    /// Study a sample item into a permanent Blueprint if `scrap_available >= cost`.
    /// Returns `Some(scrap_spent)` on success.
    pub fn study_sample(
        &mut self,
        faction: &str,
        item: &str,
        item_tier: u32,
        scrap_available: u32,
    ) -> Option<u32> {
        if self.knows(faction, item) {
            return None;
        }
        let cost = research_scrap_cost(item_tier);
        if scrap_available < cost {
            return None;
        }
        self.known_blueprints
            .entry(faction.to_string())
            .or_default()
            .insert(item.to_string());
        Some(cost)
    }

    /// Upgrade a faction's workbench endlessly to `current_tier + 1`.
    pub fn upgrade_workbench(&mut self, faction: &str, scrap_available: u32) -> Option<(u32, u32)> {
        let next = self.current_tier(faction).saturating_add(1);
        let cost = research_scrap_cost(next);
        if scrap_available < cost {
            return None;
        }
        self.workbench_tier.insert(faction.to_string(), next);
        Some((next, cost))
    }

    /// Endless generative recipe synthesis: deterministically rolls a Tier-N
    /// item blueprint name and stat multiplier for any `(seed, tier, category)`.
    pub fn generate_tier_blueprint(seed: u64, tier: u32, category: &str) -> (String, f32) {
        const PREFIXES: [&str; 6] = ["Reinforced", "Cryo", "Voltaic", "Aegis", "Quantum", "Void"];
        let h = seed
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(tier as u64 * 31);
        let prefix = PREFIXES[(h as usize) % PREFIXES.len()];
        let name = format!("Mk.{tier} {prefix} {category}");
        (name, tier_stat_scale(tier))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blueprint_study_and_endless_tier_n_workbench_scale_cleanly() {
        let mut lib = BlueprintLibrary::default();
        assert!(!lib.knows("player", "ak_rifle"));
        let spent = lib.study_sample("player", "ak_rifle", 3, 500).unwrap();
        assert!(spent > 0);
        assert!(lib.knows("player", "ak_rifle"));

        let (t2, _) = lib.upgrade_workbench("player", 500).unwrap();
        assert_eq!(t2, 2);
        // Endless Tier-N: tier 100 and tier 5000 scale smoothly with zero cap or overflow!
        assert!(tier_stat_scale(100) > tier_stat_scale(10));
        assert!(tier_stat_scale(5000) > tier_stat_scale(100));
        let (bp_name, bp_scale) = BlueprintLibrary::generate_tier_blueprint(42, 250, "Rifle");
        assert!(bp_name.starts_with("Mk.250 "));
        assert!(bp_scale > 50.0);
    }
}
