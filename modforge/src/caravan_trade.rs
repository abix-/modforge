//! Pack Wagons, Monument Haul Runs & Traveling Tinkerers (`caravan_trade.rs`).
//!
//! Pure engine-agnostic hauling & logistics layer (`Caravan 1`): craftable
//! pack carts and upgraded haul rigs that move bulk monument loot back to
//! bunkers, scaling cargo capacity incrementally with chassis tier.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One player or faction haul rig (handcart -> pack wagon -> armored rig).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HaulRig {
    pub id: u64,
    pub name: String,
    pub owner: String,
    pub chassis_tier: u32,
    pub cargo: BTreeMap<String, u32>,
}

impl HaulRig {
    pub fn capacity(&self) -> u32 {
        30u32.saturating_mul(self.chassis_tier.max(1))
    }

    pub fn used(&self) -> u32 {
        self.cargo.values().copied().sum()
    }

    /// Load up to remaining capacity; returns units actually loaded.
    pub fn load(&mut self, item: impl Into<String>, qty: u32) -> u32 {
        let free = self.capacity().saturating_sub(self.used());
        let take = qty.min(free);
        if take > 0 {
            *self.cargo.entry(item.into()).or_default() += take;
        }
        take
    }

    /// Incrementally upgrade chassis tier endlessly (+30 cargo per tier!).
    pub fn upgrade_chassis(&mut self) -> u32 {
        self.chassis_tier = self.chassis_tier.saturating_add(1);
        self.capacity()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn haul_rig_enforces_capacity_and_upgrades_incrementally() {
        let mut rig = HaulRig {
            id: 1,
            name: "Scrap Handcart".into(),
            owner: "player".into(),
            chassis_tier: 1,
            cargo: BTreeMap::new(),
        };
        assert_eq!(rig.load("sulfur_ore", 50), 30);
        assert_eq!(rig.used(), 30);

        let new_cap = rig.upgrade_chassis();
        assert_eq!(new_cap, 60);
        assert_eq!(rig.load("sulfur_ore", 50), 30);
        assert_eq!(rig.used(), 60);
    }
}
