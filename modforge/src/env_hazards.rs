//! Noita / BotW Environmental Combos & Chain Reactions (`env_hazards.rs`).
//!
//! Pure engine-agnostic sandbox chain-reaction resolver (FUN 11):
//! combines elements present in a room or street (`Fuel`, `Fire`, `Water`,
//! `Electricity`, `ToxicGas`, `Cryo`) into explosive, shocking, or freezing
//! chain combos with radius, damage, Smash launch knockback, and trauma shake!

use serde::{Deserialize, Serialize};

/// Element tag present on a prop, spill, weather front, or weapon hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ElementTag {
    Fire,
    Fuel,
    Water,
    Electricity,
    ToxicGas,
    Cryo,
}

/// Emergent chain reaction produced when two elements meet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChainCombo {
    pub name: String,
    pub radius_m: f32,
    pub damage: f32,
    pub knockback: f32,
    pub camera_trauma: f32,
    pub style_points: f32,
    pub boom_hz: f32,
}

/// Resolve an environmental chain combo between two colliding elements.
pub fn resolve_combo(a: ElementTag, b: ElementTag) -> Option<ChainCombo> {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    match (lo, hi) {
        (ElementTag::Fire, ElementTag::Fuel) => Some(ChainCombo {
            name: "FUEL BLAST!".into(),
            radius_m: 6.5,
            damage: 85.0,
            knockback: 2.6,
            camera_trauma: 0.85,
            style_points: 45.0,
            boom_hz: 62.0,
        }),
        (ElementTag::Fire, ElementTag::ToxicGas) => Some(ChainCombo {
            name: "GAS DETONATION!".into(),
            radius_m: 8.0,
            damage: 95.0,
            knockback: 3.0,
            camera_trauma: 0.95,
            style_points: 55.0,
            boom_hz: 52.0,
        }),
        (ElementTag::Water, ElementTag::Electricity) => Some(ChainCombo {
            name: "CHAIN ELECTROCUTION!".into(),
            radius_m: 5.5,
            damage: 55.0,
            knockback: 1.4,
            camera_trauma: 0.55,
            style_points: 40.0,
            boom_hz: 320.0,
        }),
        (ElementTag::Water, ElementTag::Cryo) => Some(ChainCombo {
            name: "FLASH FREEZE!".into(),
            radius_m: 4.5,
            damage: 30.0,
            knockback: 0.5,
            camera_trauma: 0.35,
            style_points: 35.0,
            boom_hz: 740.0,
        }),
        (ElementTag::Fire, ElementTag::Water) => Some(ChainCombo {
            name: "STEAM SCREEN!".into(),
            radius_m: 5.0,
            damage: 10.0,
            knockback: 0.2,
            camera_trauma: 0.15,
            style_points: 20.0,
            boom_hz: 440.0,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn environmental_element_pairs_trigger_sandbox_chain_combos_symmetrically() {
        let blast1 = resolve_combo(ElementTag::Fire, ElementTag::Fuel).unwrap();
        let blast2 = resolve_combo(ElementTag::Fuel, ElementTag::Fire).unwrap();
        assert_eq!(blast1, blast2);
        assert!(blast1.damage >= 80.0);
        assert!(blast1.camera_trauma >= 0.8);

        let shock = resolve_combo(ElementTag::Water, ElementTag::Electricity).unwrap();
        assert_eq!(shock.name, "CHAIN ELECTROCUTION!");

        assert!(resolve_combo(ElementTag::Fuel, ElementTag::Water).is_none());
    }
}
