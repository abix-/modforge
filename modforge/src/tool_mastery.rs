//! Incremental Forging, Tempering & Legendary Heirloom Naming (`tool_mastery.rs`).
//!
//! Pure engine-agnostic endless crafting mastery layer (`Craft 1`):
//! - Every craft of a tool/weapon increments the smith's endless mastery level
//!   (`1..=u32::MAX`), smoothly boosting crafted damage/yield and durability.
//! - Tempering at a forge rolls deterministic masterwork prefixes and heirloom
//!   names so veteran crafted gear feels personal and irreplaceable.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One tempered masterwork item produced at a forge/workbench.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ForgedItem {
    pub display_name: String,
    pub base_item: String,
    pub smith: String,
    pub mastery_level: u32,
    pub stat_mult: f32,
    pub durability_mult: f32,
}

/// Endless incremental crafting mastery ledger per `(actor, item_name)`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ForgeMastery {
    pub levels: BTreeMap<(String, String), u32>,
}

impl ForgeMastery {
    pub fn level_of(&self, smith: &str, base_item: &str) -> u32 {
        self.levels
            .get(&(smith.to_string(), base_item.to_string()))
            .copied()
            .unwrap_or(0)
    }

    /// Craft & temper an item, incrementing the smith's endless mastery on that item.
    pub fn forge_item(&mut self, smith: &str, base_item: &str, seed: u64) -> ForgedItem {
        let lvl = self
            .levels
            .entry((smith.to_string(), base_item.to_string()))
            .or_default();
        *lvl = lvl.saturating_add(1);
        let cur = *lvl;
        let stat_mult = 1.0 + (cur as f32).ln_1p() * 0.18 + (cur as f32 * 0.015);
        let durability_mult = 1.0 + (cur as f32 * 0.05).min(5.0);

        let display_name = if cur >= 10 {
            const TITLES: [&str; 5] = ["Masterwork", "Tempered", "Relic", "Apex", "Mythic"];
            let idx = (seed.wrapping_add(cur as u64) as usize) % TITLES.len();
            format!("{} {} +{cur}", TITLES[idx], base_item)
        } else if cur >= 3 {
            format!("Fine {} +{cur}", base_item)
        } else {
            base_item.to_string()
        };

        ForgedItem {
            display_name,
            base_item: base_item.to_string(),
            smith: smith.to_string(),
            mastery_level: cur,
            stat_mult,
            durability_mult,
        }
    }

    /// Forge & temper an item through the unified `craft_engine::run_process` kernel (`Craft-N 1b`).
    pub fn forge_item_via_craft_engine(
        &mut self,
        smith: &str,
        base_item: &str,
        seed: u64,
        maker_id: u32,
        day: u32,
    ) -> Option<(ForgedItem, crate::craft_engine::ProcessOutcome)> {
        let input = crate::craft_engine::MaterialSample::titanium_ingot("Forge Anvil", 1.2, seed);
        let params = crate::craft_engine::ProcessParams {
            kind: crate::craft_engine::ProcessKind::HeatSmelt,
            temperature_c: 1180.0,
            duration_mins: 22.0,
            tooling: crate::craft_engine::ToolingTier::GridLatheKiln,
            ventilated: true,
        };
        let outcome = crate::craft_engine::run_process(&[input], params, maker_id, day)?;
        let mut forged = self.forge_item(smith, base_item, seed);
        forged.stat_mult *= (0.88 + outcome.sample.structural.hardness * 0.24).clamp(0.8, 1.35);
        Some((forged, outcome))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incremental_forging_scales_endlessly_and_unlocks_masterwork_names() {
        let mut fm = ForgeMastery::default();
        let first = fm.forge_item("player", "hatchet", 7);
        assert_eq!(first.mastery_level, 1);
        assert_eq!(first.display_name, "hatchet");

        let mut last = first.clone();
        for i in 0..12 {
            last = fm.forge_item("player", "hatchet", 7 + i);
        }
        assert_eq!(last.mastery_level, 13);
        assert!(last.stat_mult > first.stat_mult);
        assert!(last.display_name.contains("+13"));
    }
}
