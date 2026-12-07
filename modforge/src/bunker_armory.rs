//! One-Click Bunker Armory Loadout Lockers & Auto-Restock (`Armory 1`).
//!
//! Store named full-kit presets ("Storm-Raid", "Stealth-Heist", "Monument-Breach")
//! on bunker mannequins, swap loadouts instantaneously, and auto-restock
//! consumables from `LogisticsNetwork` with endless `armory_tier` scaling.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::bunker_logistics::LogisticsNetwork;

/// One saved gear & consumable loadout preset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LoadoutPreset {
    pub name: String,
    pub weapon: String,
    pub armor: String,
    pub desired_consumables: BTreeMap<String, u32>,
}

/// Bunker armory locker station.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArmoryLocker {
    pub armory_tier: u32,
    pub presets: Vec<LoadoutPreset>,
    pub swaps_completed: u64,
}

impl Default for ArmoryLocker {
    fn default() -> Self {
        Self {
            armory_tier: 1,
            presets: Vec::new(),
            swaps_completed: 0,
        }
    }
}

impl ArmoryLocker {
    /// Endless incremental armory upgrade (+2 preset slots & faster auto-repair per tier).
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.armory_tier = self.armory_tier.saturating_add(tiers);
    }

    pub fn max_presets(&self) -> usize {
        3 + (self.armory_tier.saturating_sub(1) as usize) * 2
    }

    pub fn save_preset(&mut self, preset: LoadoutPreset) -> bool {
        if self.presets.len() >= self.max_presets() {
            return false;
        }
        self.presets.push(preset);
        true
    }

    /// Equip preset `name` and auto-restock its consumables from `source_vault` in `LogisticsNetwork`.
    /// Returns map of restocked item quantities.
    pub fn equip_and_restock(
        &mut self,
        name: &str,
        source_vault: &str,
        net: &mut LogisticsNetwork,
    ) -> Option<BTreeMap<String, u32>> {
        let preset = self.presets.iter().find(|p| p.name == name)?.clone();
        self.swaps_completed = self.swaps_completed.saturating_add(1);
        let mut restocked = BTreeMap::new();
        for (item, &want) in &preset.desired_consumables {
            let avail = net.count(source_vault, item);
            let take = want.min(avail);
            if take > 0 {
                if let Some(inv) = net.inventories.get_mut(source_vault)
                    && let Some(slot) = inv.get_mut(item)
                {
                    *slot -= take;
                }
                restocked.insert(item.clone(), take);
            }
        }
        Some(restocked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn armory_locker_auto_restocks_from_logistics_and_scales_slots() {
        let mut net = LogisticsNetwork::default();
        net.deposit("armory", "shotgun_shell", 30);
        net.deposit("armory", "bandage", 10);

        let mut locker = ArmoryLocker::default();
        let mut want = BTreeMap::new();
        want.insert("shotgun_shell".into(), 12);
        want.insert("bandage".into(), 4);
        assert!(locker.save_preset(LoadoutPreset {
            name: "Storm-Raid".into(),
            weapon: "Pipe Shotgun".into(),
            armor: "Road Sign Vest".into(),
            desired_consumables: want,
        }));

        let kit = locker.equip_and_restock("Storm-Raid", "armory", &mut net).unwrap();
        assert_eq!(kit["shotgun_shell"], 12);
        assert_eq!(kit["bandage"], 4);
        assert_eq!(net.count("armory", "shotgun_shell"), 18);

        locker.upgrade_incremental(5);
        assert_eq!(locker.max_presets(), 13);
    }
}
