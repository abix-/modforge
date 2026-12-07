//! Craftable Mount Saddles, Barding Armor & Pack Harnesses (`MountGear 1`).
//!
//! Equip tamed wolves, pack-beasts, or mutated storm-mounts (`pet_taming`)
//! with craftable saddles, armored barding, and cargo panniers scaling mount
//! speed, armor, and carry weight endlessly via `harness_tier` (`1..infinity`).

use serde::{Deserialize, Serialize};

/// Craftable mount gear configuration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MountHarness {
    pub mount_name: String,
    pub harness_tier: u32,
    pub has_saddle: bool,
    pub has_barding: bool,
    pub has_panniers: bool,
}

impl MountHarness {
    pub fn new(mount_name: impl Into<String>) -> Self {
        Self {
            mount_name: mount_name.into(),
            harness_tier: 1,
            has_saddle: true,
            has_barding: false,
            has_panniers: false,
        }
    }

    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.harness_tier = self.harness_tier.saturating_add(tiers);
    }

    fn tier_mult(&self) -> f32 {
        1.0 + (self.harness_tier.saturating_sub(1) as f32) * 0.15
    }

    pub fn speed_bonus_mps(&self) -> f32 {
        if self.has_saddle {
            4.5 * self.tier_mult()
        } else {
            0.0
        }
    }

    pub fn armor_bonus(&self) -> f32 {
        if self.has_barding {
            35.0 * self.tier_mult()
        } else {
            0.0
        }
    }

    pub fn carry_bonus_kg(&self) -> f32 {
        if self.has_panniers {
            65.0 * self.tier_mult()
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mount_harness_scales_speed_armor_and_cargo_endlessly() {
        let mut h = MountHarness::new("Storm-Wolf");
        h.has_barding = true;
        h.has_panniers = true;
        let base_armor = h.armor_bonus();
        let base_cargo = h.carry_bonus_kg();

        h.upgrade_incremental(6);
        assert!(h.armor_bonus() > base_armor * 1.85);
        assert!(h.carry_bonus_kg() > base_cargo * 1.85);
        assert!(h.speed_bonus_mps() > 8.0);
    }
}
