//! Craftable Companion Drones, Pack-Hounds & Storm-Scouts (`Drone 1`).
//!
//! Autonomous survival-craft helpers built at the workbench: carry extra
//! monument loot, scan for hidden switches/secrets within sensor radius,
//! and scale endlessly via incremental `module_tier` upgrades (`1..infinity`).

use serde::{Deserialize, Serialize};

/// Archetype of a crafted autonomous companion.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CompanionRole {
    ScavengerDrone,
    PackHound,
    StormScout,
    ShieldBot,
}

/// One crafted companion unit with endless incremental module scaling.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CraftedCompanion {
    pub id: String,
    pub role: CompanionRole,
    pub module_tier: u32,
    pub battery_pct: f32,
    pub cargo_kg: f32,
    pub secrets_detected: u32,
}

impl CraftedCompanion {
    pub fn build(id: impl Into<String>, role: CompanionRole) -> Self {
        Self {
            id: id.into(),
            role,
            module_tier: 1,
            battery_pct: 100.0,
            cargo_kg: 0.0,
            secrets_detected: 0,
        }
    }

    /// Endless incremental module upgrade (+15% capacity, sensor radius, and shield/laser output per tier).
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.module_tier = self.module_tier.saturating_add(tiers);
    }

    fn tier_mult(&self) -> f32 {
        1.0 + (self.module_tier.saturating_sub(1) as f32) * 0.15
    }

    pub fn max_cargo_kg(&self) -> f32 {
        let base = match self.role {
            CompanionRole::PackHound => 90.0,
            CompanionRole::ScavengerDrone => 45.0,
            CompanionRole::StormScout => 20.0,
            CompanionRole::ShieldBot => 30.0,
        };
        base * self.tier_mult()
    }

    pub fn scan_radius_m(&self) -> f32 {
        let base = match self.role {
            CompanionRole::StormScout => 35.0,
            CompanionRole::ScavengerDrone => 22.0,
            CompanionRole::PackHound => 16.0,
            CompanionRole::ShieldBot => 12.0,
        };
        base * self.tier_mult()
    }

    /// Load loot into this companion's pack; returns true if accepted.
    pub fn load_loot(&mut self, weight_kg: f32) -> bool {
        if self.cargo_kg + weight_kg > self.max_cargo_kg() {
            return false;
        }
        self.cargo_kg += weight_kg;
        true
    }

    /// Perform an active scan ping for hidden switches or caches within `scan_radius_m`.
    pub fn scan_for_secret(&mut self, secret_distance_m: f32) -> bool {
        if self.battery_pct < 5.0 || secret_distance_m > self.scan_radius_m() {
            return false;
        }
        self.battery_pct = (self.battery_pct - 5.0).max(0.0);
        self.secrets_detected = self.secrets_detected.saturating_add(1);
        true
    }

    /// Recharge battery from a powered bunker circuit.
    pub fn recharge(&mut self, dt_secs: f32, grid_powered: bool) {
        if grid_powered {
            self.battery_pct = (self.battery_pct + dt_secs * 2.5).min(100.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn companion_drone_scans_secrets_hauls_loot_and_scales_endlessly() {
        let mut scout = CraftedCompanion::build("scout-1", CompanionRole::StormScout);
        assert!(!scout.scan_for_secret(50.0));

        scout.upgrade_incremental(5);
        assert!(scout.scan_radius_m() > 60.0);
        assert!(scout.scan_for_secret(50.0));
        assert_eq!(scout.secrets_detected, 1);

        let mut hound = CraftedCompanion::build("hound-1", CompanionRole::PackHound);
        hound.upgrade_incremental(4);
        assert!(hound.load_loot(130.0));
        assert!(!hound.load_loot(50.0));
    }
}
