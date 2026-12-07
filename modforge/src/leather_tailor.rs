//! Procedural Loom, Tanner & Modular Backpack / Tactical Rig Crafting (`Tailor 1`).
//!
//! Craft and endlessly upgrade modular carry rigs (`Backpack`, `TacticalVest`,
//! `StealthCloak`, `AmmoBandolier`) scaling carry capacity, extra slots, and
//! stealth footstep noise reduction endlessly via `pattern_tier` (`1..infinity`).

use serde::{Deserialize, Serialize};

/// Archetype of a tailored carry/stealth garment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RigKind {
    Backpack,
    TacticalVest,
    StealthCloak,
    AmmoBandolier,
}

/// One crafted modular carry rig.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TailoredRig {
    pub label: String,
    pub kind: RigKind,
    pub pattern_tier: u32,
}

impl TailoredRig {
    pub fn craft(label: impl Into<String>, kind: RigKind, pattern_tier: u32) -> Self {
        Self {
            label: label.into(),
            kind,
            pattern_tier: pattern_tier.max(1),
        }
    }

    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.pattern_tier = self.pattern_tier.saturating_add(tiers);
    }

    /// Extra carry capacity in kg (scales endlessly with `pattern_tier`).
    pub fn carry_bonus_kg(&self) -> f32 {
        let base = match self.kind {
            RigKind::Backpack => 30.0,
            RigKind::TacticalVest => 16.0,
            RigKind::AmmoBandolier => 12.0,
            RigKind::StealthCloak => 6.0,
        };
        base * (1.0 + (self.pattern_tier.saturating_sub(1) as f32) * 0.18)
    }

    /// Extra inventory slots unlocked.
    pub fn bonus_slots(&self) -> usize {
        let base = match self.kind {
            RigKind::Backpack => 8,
            RigKind::TacticalVest => 6,
            RigKind::AmmoBandolier => 4,
            RigKind::StealthCloak => 2,
        };
        base + (self.pattern_tier.saturating_sub(1) as usize) * 2
    }

    /// Footstep noise multiplier (StealthCloak quiets steps asymptotically down to 0.25x).
    pub fn noise_mult(&self) -> f32 {
        match self.kind {
            RigKind::StealthCloak => (1.0 - 0.75 * (1.0 - 1.0 / (1.0 + (self.pattern_tier as f32) * 0.25))).max(0.25),
            _ => 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tailored_rigs_expand_carry_slots_and_stealth_endlessly() {
        let mut pack = TailoredRig::craft("Expedition Pack", RigKind::Backpack, 1);
        let base_kg = pack.carry_bonus_kg();
        pack.upgrade_incremental(5);
        assert!(pack.carry_bonus_kg() > base_kg * 1.8);
        assert_eq!(pack.bonus_slots(), 18);

        let cloak = TailoredRig::craft("Nightweave Cloak", RigKind::StealthCloak, 8);
        assert!(cloak.noise_mult() < 0.55);
    }
}
