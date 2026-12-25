//! Portable Field Traps, Bear-Traps, Claymores & Elemental Mines (`FieldTrap 1`).
//!
//! Craftable outdoor ambush gear laid along monument approaches, town streets,
//! or boarded-house exits: triggers elemental `ElementTag` combos (`env_hazards`)
//! and scales blast damage & root duration endlessly via `trapper_tier` (`1..infinity`).

use serde::{Deserialize, Serialize};

use crate::env_hazards::{ChainCombo, ElementTag, resolve_combo};

/// Archetype of a portable field trap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FieldTrapKind {
    BearTrap,
    Claymore,
    ShockMine,
    CryoMine,
    GasCanister,
}

/// One armed field trap placed in the world.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldTrap {
    pub id: String,
    pub kind: FieldTrapKind,
    pub at: [f32; 2],
    pub trapper_tier: u32,
    pub armed: bool,
    pub sprung: bool,
}

/// Result when a target steps within trigger radius of an armed trap.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrapTrigger {
    pub damage: f32,
    pub root_secs: f32,
    pub element: Option<ElementTag>,
    pub combo: Option<ChainCombo>,
}

impl FieldTrap {
    pub fn place(
        id: impl Into<String>,
        kind: FieldTrapKind,
        at: [f32; 2],
        trapper_tier: u32,
    ) -> Self {
        let tier = trapper_tier.max(1);
        let inputs = [
            crate::craft_engine::MaterialSample::copper_ore(
                "Trap Parts",
                0.8,
                (tier as u64) * 29 + 1,
            ),
            crate::craft_engine::MaterialSample::polymer_grip(
                "Trigger Housing",
                (tier as u64) * 29 + 2,
            ),
        ];
        let params = crate::craft_engine::ProcessParams {
            kind: crate::craft_engine::ProcessKind::ShapeMachine,
            temperature_c: 110.0,
            duration_mins: 12.0,
            tooling: crate::craft_engine::ToolingTier::BenchJigs,
            ventilated: true,
        };
        let _ = crate::craft_engine::run_process(&inputs, params, 0, tier);
        Self {
            id: id.into(),
            kind,
            at,
            trapper_tier: tier,
            armed: true,
            sprung: false,
        }
    }

    pub fn element(&self) -> Option<ElementTag> {
        match self.kind {
            FieldTrapKind::BearTrap => None,
            FieldTrapKind::Claymore => Some(ElementTag::Fire),
            FieldTrapKind::ShockMine => Some(ElementTag::Electricity),
            FieldTrapKind::CryoMine => Some(ElementTag::Cryo),
            FieldTrapKind::GasCanister => Some(ElementTag::ToxicGas),
        }
    }

    /// Check if a target at `pos` springs this trap, optionally chaining with `existing_element`.
    pub fn check_trigger(
        &mut self,
        pos: [f32; 2],
        existing_element: Option<ElementTag>,
    ) -> Option<TrapTrigger> {
        if !self.armed || self.sprung {
            return None;
        }
        let dist = (self.at[0] - pos[0]).hypot(self.at[1] - pos[1]);
        if dist > 2.2 {
            return None;
        }
        self.sprung = true;
        self.armed = false;

        let (base_dmg, root_secs) = match self.kind {
            FieldTrapKind::BearTrap => (45.0, 4.0),
            FieldTrapKind::Claymore => (85.0, 0.0),
            FieldTrapKind::ShockMine => (50.0, 2.0),
            FieldTrapKind::CryoMine => (35.0, 3.5),
            FieldTrapKind::GasCanister => (40.0, 0.0),
        };
        let mult = 1.0 + (self.trapper_tier.saturating_sub(1) as f32) * 0.20;
        let elem = self.element();
        let combo = match (elem, existing_element) {
            (Some(a), Some(b)) => resolve_combo(a, b),
            _ => None,
        };
        let bonus = combo.as_ref().map_or(0.0, |c| c.damage);
        Some(TrapTrigger {
            damage: base_dmg * mult + bonus,
            root_secs: root_secs * (1.0 + (self.trapper_tier.saturating_sub(1) as f32) * 0.05),
            element: elem,
            combo,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_traps_spring_chain_elements_and_scale_endlessly() {
        let mut trap = FieldTrap::place("t1", FieldTrapKind::GasCanister, [10.0, 10.0], 5);
        assert!(trap.check_trigger([20.0, 20.0], None).is_none());

        // Triggering a GasCanister on a burning target detonates GAS DETONATION!
        let hit = trap
            .check_trigger([11.0, 10.0], Some(ElementTag::Fire))
            .unwrap();
        assert!(hit.combo.is_some());
        assert_eq!(hit.combo.unwrap().name, "GAS DETONATION!");
        assert!(hit.damage > 150.0);
        // Once sprung, cannot fire twice until re-armed.
        assert!(trap.check_trigger([10.0, 10.0], None).is_none());
    }
}
