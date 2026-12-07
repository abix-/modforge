//! Endless Incremental Base Defenses, Traps & Elemental Turrets (`Defense 1`).
//!
//! Combines Rust/Valheim/RimWorld base defense with Noita/BotW elemental
//! chaining (`env_hazards::Element` & `react_elements`): traps and turrets
//! draw power from `BaseCircuit`, scale endlessly via incremental upgrades
//! (`upgrade_level: 1..infinity`), and detonate elemental combo reactions
//! (e.g., Water Sprayer + Tesla Arc = Electrified Chain burst!).

use serde::{Deserialize, Serialize};

use crate::env_hazards::{ChainCombo, ElementTag, resolve_combo};

/// Archetype of a placed base defense or trap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DefenseKind {
    SpikeTrap,
    FlameTurret,
    TeslaCoil,
    CryoEmitter,
    WaterSprayer,
    AutoShotgun,
}

/// One placed base defense unit with endless incremental upgrade scaling.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DefenseUnit {
    pub id: String,
    pub kind: DefenseKind,
    pub upgrade_level: u32,
    pub base_damage: f32,
    pub range_m: f32,
    pub watts_required: f32,
    pub ammo: u32,
    pub max_hp: f32,
    pub hp: f32,
    pub kills: u64,
}

/// Outcome of a defense firing or triggering against a target.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DefenseHit {
    pub unit_id: String,
    pub damage: f32,
    pub element: Option<ElementTag>,
    pub reaction: Option<ChainCombo>,
    pub ammo_remaining: u32,
}

impl DefenseUnit {
    /// Construct a tier-1 defense unit with sensible defaults.
    pub fn new(id: impl Into<String>, kind: DefenseKind) -> Self {
        let (base_damage, range_m, watts_required, ammo, max_hp) = match kind {
            DefenseKind::SpikeTrap => (28.0, 1.5, 0.0, u32::MAX, 180.0),
            DefenseKind::FlameTurret => (22.0, 8.0, 15.0, 60, 240.0),
            DefenseKind::TeslaCoil => (30.0, 10.0, 35.0, u32::MAX, 260.0),
            DefenseKind::CryoEmitter => (16.0, 7.5, 25.0, 45, 220.0),
            DefenseKind::WaterSprayer => (4.0, 9.0, 10.0, u32::MAX, 160.0),
            DefenseKind::AutoShotgun => (42.0, 12.0, 20.0, 32, 300.0),
        };
        Self {
            id: id.into(),
            kind,
            upgrade_level: 1,
            base_damage,
            range_m,
            watts_required,
            ammo,
            max_hp,
            hp: max_hp,
            kills: 0,
        }
    }

    /// The elemental tag this defense applies, if any.
    pub fn element(&self) -> Option<ElementTag> {
        match self.kind {
            DefenseKind::FlameTurret => Some(ElementTag::Fire),
            DefenseKind::TeslaCoil => Some(ElementTag::Electricity),
            DefenseKind::CryoEmitter => Some(ElementTag::Cryo),
            DefenseKind::WaterSprayer => Some(ElementTag::Water),
            DefenseKind::SpikeTrap | DefenseKind::AutoShotgun => None,
        }
    }

    /// Endless incremental damage scaling: +18% per upgrade level.
    pub fn effective_damage(&self) -> f32 {
        self.base_damage * (1.0 + (self.upgrade_level.saturating_sub(1) as f32) * 0.18)
    }

    /// Endless incremental range scaling: +4% per level (capped at 3x base).
    pub fn effective_range(&self) -> f32 {
        let mult = (1.0 + (self.upgrade_level.saturating_sub(1) as f32) * 0.04).min(3.0);
        self.range_m * mult
    }

    /// Scrap cost for the next incremental upgrade level.
    pub fn next_upgrade_cost(&self) -> u32 {
        ((12.0 * 1.25_f32.powi(self.upgrade_level.saturating_sub(1) as i32)) as u32).max(12)
    }

    /// Upgrade this defense by one level, boosting HP and damage endlessly.
    pub fn upgrade_incremental(&mut self, levels: u32) {
        for _ in 0..levels {
            self.upgrade_level = self.upgrade_level.saturating_add(1);
            self.max_hp = (self.max_hp * 1.15).round();
            self.hp = self.max_hp;
        }
    }

    /// Fire or trigger this defense if powered, intact, and holding ammo.
    /// Automatically chains with `target_existing_element` via `env_hazards::react_elements`!
    pub fn trigger(
        &mut self,
        grid_powered: bool,
        target_distance_m: f32,
        target_existing_element: Option<ElementTag>,
    ) -> Option<DefenseHit> {
        if self.hp <= 0.0 || target_distance_m > self.effective_range() {
            return None;
        }
        if self.watts_required > 0.0 && !grid_powered {
            return None;
        }
        if self.ammo == 0 {
            return None;
        }
        if self.ammo != u32::MAX {
            self.ammo -= 1;
        }

        let elem = self.element();
        let reaction = match (elem, target_existing_element) {
            (Some(a), Some(b)) => resolve_combo(a, b),
            _ => None,
        };
        let bonus = reaction.as_ref().map_or(0.0, |r| r.damage);
        Some(DefenseHit {
            unit_id: self.id.clone(),
            damage: self.effective_damage() + bonus,
            element: elem,
            reaction,
            ammo_remaining: self.ammo,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_plus_tesla_chains_and_scales_endlessly() {
        let mut sprayer = DefenseUnit::new("spray-1", DefenseKind::WaterSprayer);
        let mut tesla = DefenseUnit::new("tesla-1", DefenseKind::TeslaCoil);

        // Unpowered Tesla will not fire.
        assert!(tesla.trigger(false, 5.0, None).is_none());

        // Sprayer wets the intruder, then Tesla arcs for a huge elemental chain!
        let wet = sprayer.trigger(true, 6.0, None).unwrap();
        assert_eq!(wet.element, Some(ElementTag::Water));

        let zap = tesla.trigger(true, 6.0, wet.element).unwrap();
        assert!(zap.reaction.is_some());
        assert!(zap.damage > tesla.effective_damage());

        // Endless incremental upgrade boosts damage & HP.
        let before = tesla.effective_damage();
        tesla.upgrade_incremental(10);
        assert_eq!(tesla.upgrade_level, 11);
        assert!(tesla.effective_damage() > before * 2.5);
    }
}
