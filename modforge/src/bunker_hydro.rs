//! Bunker Hydroponics & Selective-Breeding Crop Genetics (`Hydro 1`).
//!
//! Underground food & biochemical cultivation powered by `BaseCircuit` lamps:
//! grows any `ForageSpecimen` safely inside the bunker during killing/wiping
//! storms, and supports endless selective breeding (`generation: 1..infinity`)
//! so each harvest yields stronger `ChemVector` potency and higher biomass.

use serde::{Deserialize, Serialize};

use crate::drug_economy::ChemVector;

/// One underground hydroponic planter bed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HydroBed {
    pub bed_id: String,
    pub species_name: String,
    pub generation: u32,
    pub chem: ChemVector,
    pub growth: f32,
    pub water_litres: f32,
    pub fertilizer_level: u32,
    pub watts_required: f32,
}

/// Output harvested from a mature hydroponic bed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HydroHarvest {
    pub species_name: String,
    pub generation: u32,
    pub yield_units: u32,
    pub chem: ChemVector,
    pub next_gen_seed: u32,
}

impl HydroBed {
    pub fn plant(bed_id: impl Into<String>, species_name: impl Into<String>, chem: ChemVector, generation: u32) -> Self {
        Self {
            bed_id: bed_id.into(),
            species_name: species_name.into(),
            generation: generation.max(1),
            chem,
            growth: 0.0,
            water_litres: 5.0,
            fertilizer_level: 0,
            watts_required: 18.0,
        }
    }

    /// Add water and optional compost/fertilizer boost (endlessly stackable).
    pub fn tend(&mut self, water_litres: f32, fertilizer_boost: u32) {
        self.water_litres = (self.water_litres + water_litres.max(0.0)).min(25.0);
        self.fertilizer_level = self.fertilizer_level.saturating_add(fertilizer_boost);
    }

    /// Advance growth by `dt_secs` when hydro-lamps are powered and water is available.
    pub fn tick(&mut self, dt_secs: f32, lamp_powered: bool) {
        if !lamp_powered || self.water_litres <= 0.01 || self.growth >= 1.0 {
            return;
        }
        let speed_mult = 1.0 + (self.fertilizer_level as f32) * 0.12 + (self.generation.saturating_sub(1) as f32) * 0.03;
        let delta = (dt_secs / 120.0) * speed_mult;
        self.growth = (self.growth + delta).min(1.0);
        self.water_litres = (self.water_litres - dt_secs * 0.015).max(0.0);
    }

    /// Harvest a mature bed (`growth >= 1.0`), producing biomass + a selectively bred
    /// `generation + 1` seed with +6% richer active compounds and cleaner sulfur profile.
    pub fn harvest(&mut self) -> Option<HydroHarvest> {
        if self.growth < 1.0 {
            return None;
        }
        let yield_units = 2 + (self.generation / 2) + (self.fertilizer_level / 2);
        let next_gen = self.generation.saturating_add(1);
        let bred_chem = ChemVector {
            lipids: (self.chem.lipids * 1.06).min(5.0),
            alkaloids: (self.chem.alkaloids * 1.05).min(5.0),
            hormones: (self.chem.hormones * 1.05).min(5.0),
            sulfur: (self.chem.sulfur * 0.96).max(0.0),
            salts: (self.chem.salts * 1.04).min(5.0),
        };
        let harvest = HydroHarvest {
            species_name: self.species_name.clone(),
            generation: self.generation,
            yield_units,
            chem: self.chem,
            next_gen_seed: next_gen,
        };
        self.generation = next_gen;
        self.chem = bred_chem;
        self.growth = 0.0;
        Some(harvest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hydroponics_requires_power_and_selectively_breeds_endlessly() {
        let base_chem = ChemVector {
            lipids: 0.6,
            alkaloids: 0.4,
            hormones: 0.2,
            sulfur: 0.3,
            salts: 0.25,
        };
        let mut bed = HydroBed::plant("hydro-1", "Storm-Moss", base_chem, 1);

        // Unpowered lamps do not grow crops.
        bed.tick(200.0, false);
        assert_eq!(bed.growth, 0.0);

        // Powered + fertilized grows to maturity and breeds stronger generations.
        bed.tend(10.0, 4);
        bed.tick(120.0, true);
        let h1 = bed.harvest().expect("bed should be mature");
        assert_eq!(h1.generation, 1);
        assert_eq!(h1.next_gen_seed, 2);
        assert!(bed.chem.lipids > base_chem.lipids);
        assert!(bed.chem.sulfur < base_chem.sulfur);
    }
}
