//! Craftable Grappling Hook, Zip-Line Anchors & Parkour Slide-Boost (`Parkour 1`).
//!
//! Apex / Dying Light / Smash-Bros fluid traversal for monument climbing and
//! secret-hunting (`Secrets 2`): craft and endlessly upgrade grapple hooks,
//! zip-lines, and slide-boosters via `rig_tier` (`1..infinity`).

use serde::{Deserialize, Serialize};

/// Craftable traversal rig state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TraversalRig {
    pub rig_tier: u32,
    pub grapple_cooldown_secs: f32,
    pub slide_momentum: f32,
    pub zip_lines_placed: u32,
}

impl Default for TraversalRig {
    fn default() -> Self {
        Self {
            rig_tier: 1,
            grapple_cooldown_secs: 0.0,
            slide_momentum: 0.0,
            zip_lines_placed: 0,
        }
    }
}

/// Impulse returned when firing the grapple or triggering a parkour vault/slide.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TraversalImpulse {
    pub launch_speed_mps: f32,
    pub stamina_cost: f32,
    pub style_points: f32,
}

impl TraversalRig {
    /// Endless incremental rig upgrade (+10% reach & launch speed, faster cooldown per tier).
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.rig_tier = self.rig_tier.saturating_add(tiers);
    }

    pub fn max_grapple_range_m(&self) -> f32 {
        18.0 * (1.0 + (self.rig_tier.saturating_sub(1) as f32) * 0.12)
    }

    pub fn base_cooldown_secs(&self) -> f32 {
        (6.0 / (1.0 + (self.rig_tier.saturating_sub(1) as f32) * 0.15)).max(1.2)
    }

    /// Fire grappling hook at a ledge/anchor `distance_m` away.
    pub fn fire_grapple(&mut self, distance_m: f32) -> Option<TraversalImpulse> {
        if self.grapple_cooldown_secs > 0.0 || distance_m > self.max_grapple_range_m() || distance_m < 2.0 {
            return None;
        }
        self.grapple_cooldown_secs = self.base_cooldown_secs();
        let launch_speed_mps = 14.0 * (1.0 + (self.rig_tier.saturating_sub(1) as f32) * 0.08);
        Some(TraversalImpulse {
            launch_speed_mps,
            stamina_cost: 12.0,
            style_points: 18.0,
        })
    }

    /// Trigger a crouch-slide boost while sprinting (Apex-style momentum burst).
    pub fn trigger_slide_boost(&mut self, current_speed_mps: f32) -> TraversalImpulse {
        let boost = (current_speed_mps * 1.35 + 2.5) * (1.0 + (self.rig_tier.saturating_sub(1) as f32) * 0.04);
        self.slide_momentum = boost;
        TraversalImpulse {
            launch_speed_mps: boost,
            stamina_cost: 6.0,
            style_points: 10.0,
        }
    }

    pub fn tick(&mut self, dt_secs: f32) {
        if self.grapple_cooldown_secs > 0.0 {
            self.grapple_cooldown_secs = (self.grapple_cooldown_secs - dt_secs).max(0.0);
        }
        self.slide_momentum = (self.slide_momentum - dt_secs * 6.0).max(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grapple_and_slide_boost_scale_endlessly_with_rig_tier() {
        let mut rig = TraversalRig::default();
        assert!(rig.fire_grapple(25.0).is_none());

        let g1 = rig.fire_grapple(15.0).unwrap();
        assert!(g1.launch_speed_mps >= 14.0);
        assert!(rig.fire_grapple(10.0).is_none()); // on cooldown

        rig.tick(10.0);
        rig.upgrade_incremental(5);
        assert!(rig.max_grapple_range_m() > 28.0);
        let g2 = rig.fire_grapple(25.0).unwrap();
        assert!(g2.launch_speed_mps > g1.launch_speed_mps * 1.35);

        let slide = rig.trigger_slide_boost(7.0);
        assert!(slide.launch_speed_mps > 12.0);
    }
}
