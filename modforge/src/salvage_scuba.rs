//! Underwater Diving Gear, Sea-Lab Salvage & Endless Depth Pressure Rigs (`Dive 1`).
//!
//! Powers Rust Underwater Labs / Subnautica diving & swim-secret exploration:
//! craftable oxygen tanks, rebreathers, flippers, and pressure hulls that
//! scale safe dive depth (`max_depth_m`) and oxygen capacity endlessly via
//! `rig_tier` (`1..infinity`).

use serde::{Deserialize, Serialize};

/// Craftable diving & pressure rig.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DiveRig {
    pub rig_tier: u32,
    pub oxygen_secs: f32,
    pub max_oxygen_secs: f32,
    pub max_safe_depth_m: f32,
    pub swim_speed_mult: f32,
}

impl Default for DiveRig {
    fn default() -> Self {
        Self {
            rig_tier: 1,
            oxygen_secs: 90.0,
            max_oxygen_secs: 90.0,
            max_safe_depth_m: 35.0,
            swim_speed_mult: 1.25,
        }
    }
}

impl DiveRig {
    /// Endless incremental dive rig upgrade (+25% O2, +20m safe depth, +6% swim speed per tier).
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        for _ in 0..tiers {
            self.rig_tier = self.rig_tier.saturating_add(1);
            self.max_oxygen_secs = (self.max_oxygen_secs * 1.25).round();
            self.max_safe_depth_m += 20.0;
            self.swim_speed_mult += 0.06;
        }
        self.oxygen_secs = self.max_oxygen_secs;
    }

    /// Tick submerged state at `depth_m`. Returns pressure/suffocation HP damage taken this step.
    pub fn tick_submerged(&mut self, dt_secs: f32, depth_m: f32) -> f32 {
        if depth_m <= 0.1 {
            self.oxygen_secs = (self.oxygen_secs + dt_secs * 12.0).min(self.max_oxygen_secs);
            return 0.0;
        }
        let pressure_burn = if depth_m > self.max_safe_depth_m {
            1.0 + ((depth_m - self.max_safe_depth_m) / 15.0)
        } else {
            1.0
        };
        self.oxygen_secs = (self.oxygen_secs - dt_secs * pressure_burn).max(0.0);
        let mut dmg = 0.0;
        if depth_m > self.max_safe_depth_m {
            dmg += (depth_m - self.max_safe_depth_m) * 0.25 * dt_secs;
        }
        if self.oxygen_secs <= 0.0 {
            dmg += 8.0 * dt_secs;
        }
        dmg
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dive_rig_handles_depth_pressure_and_scales_endlessly() {
        let mut rig = DiveRig::default();
        assert_eq!(rig.tick_submerged(10.0, 20.0), 0.0);
        assert!(rig.oxygen_secs < rig.max_oxygen_secs);

        // Exceeding safe depth deals crush pressure damage.
        assert!(rig.tick_submerged(2.0, 80.0) > 0.0);

        // Endless rig upgrade makes 80m completely safe!
        rig.upgrade_incremental(4);
        assert!(rig.max_safe_depth_m >= 115.0);
        assert_eq!(rig.tick_submerged(10.0, 80.0), 0.0);
    }
}
