//! Bunker Auto-Doc, Bio-Pod & Cybernetic Implant Bench (`MedBay 1`).
//!
//! RimWorld/Cyberpunk bunker medical station powered by `BaseCircuit`:
//! treats wounds, radiation, and sickness rapidly, and fabricates cybernetic
//! implants (`ReflexChip`, `SubdermalPlate`, `NightOptics`, `StormLungs`)
//! scaling stat bonuses endlessly via `implant_tier` (`1..infinity`).

use serde::{Deserialize, Serialize};

/// Cybernetic implant archetype.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ImplantKind {
    ReflexChip,
    SubdermalPlate,
    NightOptics,
    StormLungs,
}

/// One installed cybernetic implant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CyberImplant {
    pub kind: ImplantKind,
    pub implant_tier: u32,
}

impl CyberImplant {
    pub fn new(kind: ImplantKind, implant_tier: u32) -> Self {
        Self {
            kind,
            implant_tier: implant_tier.max(1),
        }
    }

    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.implant_tier = self.implant_tier.saturating_add(tiers);
    }

    /// Percentage stat bonus contributed by this implant (+12% base, +6% per tier).
    pub fn bonus_pct(&self) -> f32 {
        0.12 + (self.implant_tier.saturating_sub(1) as f32) * 0.06
    }
}

/// Powered bunker medical bay.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MedBay {
    pub bay_tier: u32,
    pub medgel_units: f32,
    pub patients_treated: u64,
}

impl Default for MedBay {
    fn default() -> Self {
        Self {
            bay_tier: 1,
            medgel_units: 20.0,
            patients_treated: 0,
        }
    }
}

impl MedBay {
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.bay_tier = self.bay_tier.saturating_add(tiers);
    }

    /// Treat a patient when powered; returns `(hp_healed, rad_cleared)`.
    pub fn treat(&mut self, grid_powered: bool, missing_hp: f32, rad_level: f32) -> (f32, f32) {
        if !grid_powered || self.medgel_units < 1.0 {
            return (0.0, 0.0);
        }
        let mult = 1.0 + (self.bay_tier.saturating_sub(1) as f32) * 0.25;
        let heal = (35.0 * mult).min(missing_hp.max(0.0));
        let rad = (25.0 * mult).min(rad_level.max(0.0));
        self.medgel_units = (self.medgel_units - 1.0).max(0.0);
        self.patients_treated = self.patients_treated.saturating_add(1);
        (heal, rad)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn medbay_treats_when_powered_and_implants_scale_endlessly() {
        let mut bay = MedBay::default();
        assert_eq!(bay.treat(false, 80.0, 40.0), (0.0, 0.0));

        let (h1, r1) = bay.treat(true, 80.0, 40.0);
        assert_eq!(h1, 35.0);
        assert_eq!(r1, 25.0);

        bay.upgrade_incremental(4);
        let (h2, _) = bay.treat(true, 80.0, 0.0);
        assert_eq!(h2, 70.0);

        let mut chip = CyberImplant::new(ImplantKind::ReflexChip, 1);
        chip.upgrade_incremental(10);
        assert!(chip.bonus_pct() > 0.70);
    }
}
