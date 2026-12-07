//! Reverse-Engineering & Endless Blueprint Quality Table (`SalvageBP 1`).
//!
//! Rust Research Table meets endless incremental progression: dismantle ANY
//! looted item (from scrap tools to Tier-5000 alien artifacts) to gain
//! research familiarity toward unlocking its craftable blueprint, and feed
//! duplicate items endlessly to raise that blueprint's mastery quality
//! (`+2.5%` stat/efficiency scaling per duplicate, uncapped).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Research progress and endless quality level for one item blueprint.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BlueprintProgress {
    pub item_id: String,
    pub familiarity: f32,
    pub unlocked: bool,
    pub quality_level: u32,
    pub dismantled_count: u64,
}

/// Outcome of dismantling one item on the Reverse-Engineering Table.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DismantleResult {
    pub item_id: String,
    pub scrap_yielded: u32,
    pub newly_unlocked: bool,
    pub quality_level: u32,
    pub stat_mult: f32,
}

/// Per-bunker or per-player blueprint knowledge table.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BlueprintTable {
    pub entries: BTreeMap<String, BlueprintProgress>,
}

impl BlueprintTable {
    /// Stat multiplier for crafting `item_id` (1.0 until unlocked, then +2.5% per quality level).
    pub fn stat_mult(&self, item_id: &str) -> f32 {
        match self.entries.get(item_id) {
            Some(e) if e.unlocked => 1.0 + (e.quality_level as f32) * 0.025,
            _ => 1.0,
        }
    }

    /// Dismantle an item of `item_tier` (1..infinity) with optional `scrap_cost_boost`.
    /// First copies build familiarity to 1.0 (unlocking the blueprint); every copy after
    /// raises `quality_level` endlessly!
    pub fn dismantle(&mut self, item_id: &str, item_tier: u32, table_tier: u32) -> DismantleResult {
        let entry = self
            .entries
            .entry(item_id.to_string())
            .or_insert_with(|| BlueprintProgress {
                item_id: item_id.to_string(),
                ..Default::default()
            });
        entry.dismantled_count = entry.dismantled_count.saturating_add(1);

        // Higher table tier learns faster against high-tier items.
        let tier_ratio = (table_tier.max(1) as f32 / item_tier.max(1) as f32).clamp(0.25, 2.0);
        let gain = 0.50 * tier_ratio;
        let was_unlocked = entry.unlocked;

        if !entry.unlocked {
            entry.familiarity = (entry.familiarity + gain).min(1.0);
            if entry.familiarity >= 1.0 {
                entry.unlocked = true;
            }
        } else {
            entry.quality_level = entry.quality_level.saturating_add(1);
        }

        let scrap_yielded = (4 * item_tier.max(1)).saturating_add(table_tier.min(item_tier));
        let newly_unlocked = !was_unlocked && entry.unlocked;
        let quality_level = entry.quality_level;
        let stat_mult = 1.0 + (quality_level as f32) * 0.025;

        DismantleResult {
            item_id: item_id.to_string(),
            scrap_yielded,
            newly_unlocked,
            quality_level,
            stat_mult,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reverse_engineer_unlocks_then_scales_quality_endlessly() {
        let mut table = BlueprintTable::default();
        let r1 = table.dismantle("alien_pulse_carbine", 10, 5);
        assert!(!r1.newly_unlocked);
        assert!(r1.scrap_yielded >= 40);

        // Continue dismantling until unlocked.
        let mut unlocked = false;
        for _ in 0..5 {
            let r = table.dismantle("alien_pulse_carbine", 10, 5);
            if r.newly_unlocked {
                unlocked = true;
                break;
            }
        }
        assert!(unlocked);

        // Subsequent dismantles raise quality_level endlessly.
        let mut last = table.dismantle("alien_pulse_carbine", 10, 5);
        for _ in 0..19 {
            last = table.dismantle("alien_pulse_carbine", 10, 5);
        }
        assert_eq!(last.quality_level, 20);
        assert!((last.stat_mult - 1.50).abs() < 0.01);
    }
}
