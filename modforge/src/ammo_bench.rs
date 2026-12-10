//! Procedural Ammunition Reloading & Elemental Shell Crafting (`Ammo 1`).
//!
//! Combine casings, sulfur/gunpowder, and optional elemental payloads into
//! custom rounds (`Standard`, `HollowPoint`, `ArmorPiercing`, `Incendiary`,
//! `ArcSlug`, `CryoRound`, `VenomDart`) with endless incremental `press_tier`
//! scaling batch yield and armor penetration.

use serde::{Deserialize, Serialize};

use crate::env_hazards::ElementTag;

/// Ammunition payload archetype.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AmmoPayload {
    Standard,
    HollowPoint,
    ArmorPiercing,
    Incendiary,
    ArcSlug,
    CryoRound,
    VenomDart,
}

/// One crafted batch of procedural ammunition.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AmmoBatch {
    pub caliber: String,
    pub payload: AmmoPayload,
    pub rounds: u32,
    pub damage_mult: f32,
    pub armor_pen: f32,
    pub element: Option<ElementTag>,
    pub press_tier: u32,
}

/// Endless incremental reloading press.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AmmoPress {
    pub press_tier: u32,
    pub batches_pressed: u64,
}

impl Default for AmmoPress {
    fn default() -> Self {
        Self {
            press_tier: 1,
            batches_pressed: 0,
        }
    }
}

impl AmmoPress {
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.press_tier = self.press_tier.saturating_add(tiers);
    }

    /// Press a batch of custom ammo from `sulfur_used` and `brass_used`.
    pub fn press(&mut self, caliber: &str, payload: AmmoPayload, sulfur_used: u32, brass_used: u32) -> Option<AmmoBatch> {
        let base_sets = sulfur_used.min(brass_used);
        if base_sets == 0 {
            return None;
        }
        self.batches_pressed = self.batches_pressed.saturating_add(1);
        let tier_bonus = 1.0 + (self.press_tier.saturating_sub(1) as f32) * 0.15;
        let rounds = ((base_sets as f32 * 6.0 * tier_bonus).round() as u32).max(6);

        let (base_dmg, base_pen, element) = match payload {
            AmmoPayload::Standard => (1.0, 0.15, None),
            AmmoPayload::HollowPoint => (1.28, 0.05, None),
            AmmoPayload::ArmorPiercing => (1.05, 0.55, None),
            AmmoPayload::Incendiary => (1.15, 0.20, Some(ElementTag::Fire)),
            AmmoPayload::ArcSlug => (1.20, 0.35, Some(ElementTag::Electricity)),
            AmmoPayload::CryoRound => (1.10, 0.25, Some(ElementTag::Cryo)),
            AmmoPayload::VenomDart => (1.12, 0.15, Some(ElementTag::ToxicGas)),
        };

        let pen = (base_pen + (self.press_tier.saturating_sub(1) as f32) * 0.03).min(0.95);
        Some(AmmoBatch {
            caliber: caliber.to_string(),
            payload,
            rounds,
            damage_mult: base_dmg * (1.0 + (self.press_tier.saturating_sub(1) as f32) * 0.04),
            armor_pen: pen,
            element,
            press_tier: self.press_tier,
        })
    }

    /// Press custom ammunition through the unified `craft_engine::run_process` kernel (`Craft-N 1b`).
    pub fn press_via_craft_engine(
        &mut self,
        caliber: &str,
        payload: AmmoPayload,
        sulfur_used: u32,
        brass_used: u32,
        maker_id: u32,
        day: u32,
    ) -> Option<(AmmoBatch, crate::craft_engine::ProcessOutcome)> {
        if sulfur_used.min(brass_used) == 0 {
            return None;
        }
        let inputs = [
            crate::craft_engine::MaterialSample::copper_ore("Brass Casings", 0.85, (day as u64) * 19 + 1),
            crate::craft_engine::MaterialSample::sample_from_origin(
                (day as u64) * 19 + 2,
                "Sulfur Powder",
                "Ammo Press",
                day,
                0,
            ),
        ];
        let params = crate::craft_engine::ProcessParams {
            kind: crate::craft_engine::ProcessKind::ShapeMachine,
            temperature_c: 140.0,
            duration_mins: 10.0,
            tooling: crate::craft_engine::ToolingTier::BenchJigs,
            ventilated: true,
        };
        let outcome = crate::craft_engine::run_process(&inputs, params, maker_id, day)?;
        let mut batch = self.press(caliber, payload, sulfur_used, brass_used)?;
        batch.damage_mult *= (0.85 + outcome.sample.structural.purity * 0.3).clamp(0.75, 1.35);
        Some((batch, outcome))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ammo_press_crafts_elemental_rounds_and_scales_endlessly() {
        let mut press = AmmoPress::default();
        let b1 = press.press("12ga", AmmoPayload::ArcSlug, 2, 2).unwrap();
        assert_eq!(b1.element, Some(ElementTag::Electricity));
        assert_eq!(b1.rounds, 12);

        press.upgrade_incremental(10);
        let b2 = press.press("12ga", AmmoPayload::ArcSlug, 2, 2).unwrap();
        assert!(b2.rounds > b1.rounds * 2);
        assert!(b2.armor_pen > b1.armor_pen);
        assert!(b2.damage_mult > b1.damage_mult);
    }
}
