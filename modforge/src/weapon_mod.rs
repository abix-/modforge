//! Modular Weapon & Armor Bench (`ModBench 1`).
//!
//! Tarkov/Rust/Borderlands-style modular attachment & endless overclocking
//! system: attach optics, suppressors, extended mags, elemental coils
//! (feeding `env_hazards::Element` combos!), or armor plates to ANY item,
//! and endlessly overclock its tier (`1..infinity`) with procedural naming.

use serde::{Deserialize, Serialize};

use crate::env_hazards::ElementTag;

/// Attachment slot on a weapon or armor piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ModSlot {
    Muzzle,
    Optic,
    Magazine,
    Core,
    Plating,
}

/// A single modular attachment that modifies weapon/armor behavior.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GearMod {
    pub slot: ModSlot,
    pub label: String,
    pub damage_mult: f32,
    pub noise_mult: f32,
    pub mag_bonus: u32,
    pub armor_bonus: f32,
    pub element: Option<ElementTag>,
}

/// A customized piece of gear with modular attachments and endless overclock tier.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModdedGear {
    pub base_item: String,
    pub base_damage: f32,
    pub base_mag: u32,
    pub base_armor: f32,
    pub overclock_tier: u32,
    pub mods: Vec<GearMod>,
}

impl ModdedGear {
    pub fn new(base_item: impl Into<String>, base_damage: f32, base_mag: u32, base_armor: f32) -> Self {
        Self {
            base_item: base_item.into(),
            base_damage,
            base_mag,
            base_armor,
            overclock_tier: 0,
            mods: Vec::new(),
        }
    }

    /// Install or replace the mod in its slot.
    pub fn attach(&mut self, gear_mod: GearMod) -> Option<GearMod> {
        if let Some(pos) = self.mods.iter().position(|m| m.slot == gear_mod.slot) {
            Some(std::mem::replace(&mut self.mods[pos], gear_mod))
        } else {
            self.mods.push(gear_mod);
            None
        }
    }

    /// Endless incremental overclock (+10% damage & armor per tier).
    pub fn overclock(&mut self, tiers: u32) {
        self.overclock_tier = self.overclock_tier.saturating_add(tiers);
    }

    /// Effective damage after all attachments and endless overclocking.
    pub fn effective_damage(&self) -> f32 {
        let mod_mult = self.mods.iter().fold(1.0_f32, |acc, m| acc * m.damage_mult);
        let oc_mult = 1.0 + (self.overclock_tier as f32) * 0.10;
        self.base_damage * mod_mult * oc_mult
    }

    /// Effective noise multiplier (e.g. suppressor drops noise to 0.35x for stealth!).
    pub fn effective_noise_mult(&self) -> f32 {
        self.mods.iter().fold(1.0_f32, |acc, m| acc * m.noise_mult)
    }

    /// Effective magazine size.
    pub fn effective_mag(&self) -> u32 {
        let bonus: u32 = self.mods.iter().map(|m| m.mag_bonus).sum();
        self.base_mag.saturating_add(bonus)
    }

    /// Effective armor rating.
    pub fn effective_armor(&self) -> f32 {
        let bonus: f32 = self.mods.iter().map(|m| m.armor_bonus).sum();
        let oc_mult = 1.0 + (self.overclock_tier as f32) * 0.10;
        (self.base_armor + bonus) * oc_mult
    }

    /// Active elemental infusion from a Core attachment, if any.
    pub fn element(&self) -> Option<ElementTag> {
        self.mods.iter().rev().find_map(|m| m.element)
    }

    /// Procedural display name reflecting installed mods and overclock tier.
    pub fn display_name(&self) -> String {
        let mut parts: Vec<&str> = self.mods.iter().map(|m| m.label.as_str()).collect();
        parts.push(&self.base_item);
        let core = parts.join(" ");
        if self.overclock_tier > 0 {
            format!("{core} +{}", self.overclock_tier)
        } else {
            core
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modular_attachments_and_endless_overclock_compose_cleanly() {
        let mut gun = ModdedGear::new("Pipe Shotgun", 45.0, 2, 0.0);
        gun.attach(GearMod {
            slot: ModSlot::Muzzle,
            label: "Suppressed".into(),
            damage_mult: 0.95,
            noise_mult: 0.30,
            mag_bonus: 0,
            armor_bonus: 0.0,
            element: None,
        });
        gun.attach(GearMod {
            slot: ModSlot::Core,
            label: "Arc-Coil".into(),
            damage_mult: 1.25,
            noise_mult: 1.0,
            mag_bonus: 0,
            armor_bonus: 0.0,
            element: Some(ElementTag::Electricity),
        });
        gun.attach(GearMod {
            slot: ModSlot::Magazine,
            label: "Drum".into(),
            damage_mult: 1.0,
            noise_mult: 1.0,
            mag_bonus: 6,
            armor_bonus: 0.0,
            element: None,
        });
        gun.overclock(12);

        assert_eq!(gun.effective_mag(), 8);
        assert_eq!(gun.element(), Some(ElementTag::Electricity));
        assert!(gun.effective_noise_mult() < 0.35);
        assert!(gun.effective_damage() > 110.0);
        assert_eq!(gun.display_name(), "Suppressed Arc-Coil Drum Pipe Shotgun +12");
    }
}
