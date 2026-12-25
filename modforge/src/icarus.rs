//! Icarus difficulty curve (topside-goal North Star; todo Risk 2):
//! "the closer you get to the sun, the hotter it gets."
//!
//! One DRY proximity curve that scales danger, loot tier bonus, rare drop
//! probability, and alien attention continuously across every risk axis in the
//! simulation: storm cores, subterranean depth, rival vaults, and the perimeter
//! wall. Stacking multiple risks multiplies both threat and payoff.

use serde::{Deserialize, Serialize};

/// Evaluated risk-and-reward multipliers at a given Icarus heat (0.0..=1.0).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct IcarusSample {
    /// Normalized proximity to danger ("closeness to the sun"), 0.0..=1.0.
    pub heat: f32,
    /// Damage / hazard severity multiplier (1.0..=3.5).
    pub hazard_mult: f32,
    /// Bonus loot tier added to rolled drops (0..=3).
    pub loot_tier_bonus: u32,
    /// Extra chance (0.0..=0.85) for rare / storm-born / x-tier items.
    pub rare_drop_chance: f32,
    /// How fast alien security & audience attention ramps up (1.0..=4.0).
    pub alien_attention: f32,
    /// Research & intel discovery speed multiplier (1.0..=3.0).
    pub research_mult: f32,
}

impl IcarusSample {
    /// Evaluate the canonical Icarus curve at normalized `heat` (clamped 0.0..=1.0).
    pub fn at_heat(heat: f32) -> Self {
        let h = heat.clamp(0.0, 1.0);
        // Non-linear rise: gentle at the edges, scorching right next to the sun.
        let curve = h * h;
        Self {
            heat: h,
            hazard_mult: 1.0 + 2.5 * curve,
            loot_tier_bonus: if h >= 0.85 {
                3
            } else if h >= 0.55 {
                2
            } else if h >= 0.25 {
                1
            } else {
                0
            },
            rare_drop_chance: (0.05 + 0.80 * curve).clamp(0.0, 0.85),
            alien_attention: 1.0 + 3.0 * curve,
            research_mult: 1.0 + 2.0 * h,
        }
    }

    /// Proximity to an active storm core/eye (`dist_m == 0` -> heat 1.0).
    pub fn from_storm_core(dist_m: f32, radius_m: f32) -> Self {
        let r = radius_m.max(1.0);
        let heat = (1.0 - (dist_m / r)).clamp(0.0, 1.0);
        Self::at_heat(heat)
    }

    /// Subterranean bunker depth (`depth 1` -> low heat, `depth 5+` -> scorching strata).
    pub fn from_depth(depth: u32) -> Self {
        let heat = ((depth.saturating_sub(1) as f32) / 4.0).clamp(0.0, 1.0);
        Self::at_heat(heat)
    }

    /// Proximity to the Truman-Show perimeter wall (`dist_from_origin` approaching `wall_radius`).
    pub fn from_wall_proximity(dist_from_origin: f32, wall_radius: f32) -> Self {
        let r = wall_radius.max(1.0);
        // Heat starts climbing past 50% of the set radius and peaks at/beyond the wall.
        let heat = ((dist_from_origin / r - 0.5) / 0.5).clamp(0.0, 1.0);
        Self::at_heat(heat)
    }

    /// Assaulting a fortified rival bunker vault (scales with depth and fortification count).
    pub fn from_vault_raid(defender_depth: u32, fort_count: usize) -> Self {
        let heat = ((defender_depth as f32 * 0.18) + (fort_count as f32 * 0.12)).clamp(0.0, 1.0);
        Self::at_heat(heat)
    }

    /// Combine multiple simultaneous risks (e.g., sprinting to the wall during a storm).
    pub fn combine(samples: &[Self]) -> Self {
        if samples.is_empty() {
            return Self::at_heat(0.0);
        }
        // Probabilistic union of heat: 1 - prod(1 - h_i) so stacking risks escalates smoothly.
        let inv: f32 = samples
            .iter()
            .map(|s| 1.0 - s.heat.clamp(0.0, 1.0))
            .product();
        Self::at_heat(1.0 - inv)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closer_to_the_sun_means_hotter_hazard_and_richer_reward() {
        let edge = IcarusSample::from_storm_core(180.0, 200.0);
        let core = IcarusSample::from_storm_core(10.0, 200.0);
        assert!(core.heat > edge.heat);
        assert!(core.hazard_mult > edge.hazard_mult * 2.0);
        assert!(core.loot_tier_bonus > edge.loot_tier_bonus);
        assert!(core.rare_drop_chance > edge.rare_drop_chance);
        assert!(core.research_mult > edge.research_mult);

        let wall = IcarusSample::from_wall_proximity(950.0, 1000.0);
        assert!(wall.heat > 0.8);
        assert!(wall.alien_attention > 2.5);

        let stacked = IcarusSample::combine(&[
            IcarusSample::from_depth(3),
            IcarusSample::from_storm_core(80.0, 200.0),
        ]);
        assert!(stacked.heat > 0.5);
    }
}
