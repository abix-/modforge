//! Layered Survival Insulation, Hazmat & Storm-Suit Crafting (`Suit 1`).
//!
//! Craft and endlessly upgrade modular hazard linings (Thermal, Radiation,
//! BioFilter, ShockGround, StormWeave) on any outfit, dynamically computing
//! damage mitigation against cold, heat, fallout, toxin, and storm fronts.

use serde::{Deserialize, Serialize};

/// Environmental hazard type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HazardKind {
    Cold,
    Heat,
    Radiation,
    Toxin,
    StormShock,
}

/// One crafted protective lining installed in a survival suit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SuitLayer {
    pub hazard: HazardKind,
    pub label: String,
    pub layer_tier: u32,
}

impl SuitLayer {
    /// Asymptotic mitigation from 0.25 at tier 1 up to 0.96 at high tiers (endless scaling).
    pub fn mitigation(&self) -> f32 {
        let t = self.layer_tier.max(1) as f32;
        (1.0 - 0.75 / (1.0 + (t - 1.0) * 0.22)).min(0.96)
    }

    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.layer_tier = self.layer_tier.saturating_add(tiers);
    }
}

/// Complete layered survival suit.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SurvivalSuit {
    pub name: String,
    pub layers: Vec<SuitLayer>,
}

impl SurvivalSuit {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            layers: Vec::new(),
        }
    }

    pub fn install(&mut self, layer: SuitLayer) {
        self.layers.push(layer);
    }

    /// Combined mitigation against `hazard` (multiplicative stacking, capped at 0.98).
    pub fn mitigation_for(&self, hazard: HazardKind) -> f32 {
        let pass_through = self
            .layers
            .iter()
            .filter(|l| l.hazard == hazard)
            .fold(1.0_f32, |acc, l| acc * (1.0 - l.mitigation()));
        (1.0 - pass_through).min(0.98)
    }

    /// Apply suit protection to incoming environmental damage.
    pub fn filter_damage(&self, hazard: HazardKind, raw_damage: f32) -> f32 {
        raw_damage * (1.0 - self.mitigation_for(hazard))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layered_storm_suit_mitigates_and_scales_endlessly() {
        let mut suit = SurvivalSuit::new("Vanguard Storm-Rig");
        suit.install(SuitLayer {
            hazard: HazardKind::Radiation,
            label: "Lead Weave".into(),
            layer_tier: 1,
        });
        let dmg_t1 = suit.filter_damage(HazardKind::Radiation, 100.0);
        assert!((dmg_t1 - 75.0).abs() < 1.0);

        suit.layers[0].upgrade_incremental(12);
        let dmg_t13 = suit.filter_damage(HazardKind::Radiation, 100.0);
        assert!(dmg_t13 < 25.0);

        // Uncovered hazard still deals full damage.
        assert_eq!(suit.filter_damage(HazardKind::Cold, 40.0), 40.0);
    }
}
