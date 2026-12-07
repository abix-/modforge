//! Craftable Radio Relay Towers, Camera Jammers & Airdrop Transponders (`RadioCraft 1`).
//!
//! Build and endlessly upgrade bunker signal towers (`tower_tier: 1..infinity`)
//! to expand trade broadcast range, intercept rival convoy routes, call custom
//! supply drops, and jam alien show cameras within your jamming radius.

use serde::{Deserialize, Serialize};

/// Craftable bunker radio relay tower.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RadioTower {
    pub id: String,
    pub tower_tier: u32,
    pub jammer_active: bool,
    pub broadcasts_sent: u64,
    pub convoys_intercepted: u32,
}

impl RadioTower {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            tower_tier: 1,
            jammer_active: false,
            broadcasts_sent: 0,
            convoys_intercepted: 0,
        }
    }

    /// Endless incremental tower upgrade (+40% broadcast & jam radius per tier).
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.tower_tier = self.tower_tier.saturating_add(tiers);
    }

    pub fn broadcast_range_m(&self) -> f32 {
        350.0 * (1.0 + (self.tower_tier.saturating_sub(1) as f32) * 0.40)
    }

    pub fn jam_radius_m(&self) -> f32 {
        if !self.jammer_active {
            return 0.0;
        }
        60.0 * (1.0 + (self.tower_tier.saturating_sub(1) as f32) * 0.30)
    }

    /// Scan for a rival convoy or drop at `distance_m` when powered.
    pub fn intercept_signal(&mut self, grid_powered: bool, distance_m: f32) -> bool {
        if !grid_powered || distance_m > self.broadcast_range_m() {
            return false;
        }
        self.broadcasts_sent = self.broadcasts_sent.saturating_add(1);
        self.convoys_intercepted = self.convoys_intercepted.saturating_add(1);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radio_tower_intercepts_jams_and_scales_endlessly() {
        let mut tower = RadioTower::new("relay-1");
        assert!(!tower.intercept_signal(false, 100.0));
        assert!(!tower.intercept_signal(true, 600.0));

        tower.upgrade_incremental(4);
        tower.jammer_active = true;
        assert!(tower.broadcast_range_m() > 900.0);
        assert!(tower.jam_radius_m() > 130.0);
        assert!(tower.intercept_signal(true, 600.0));
        assert_eq!(tower.convoys_intercepted, 1);
    }
}
