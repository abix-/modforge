//! Cryo Seed-Bank & Cross-Breeding Genetics Splicer (`SeedVault 1`).
//!
//! Archive every biome & storm-mutated flora `ChemVector` safely inside your
//! bunker vault, and splice any two archived plants into a brand-new hybrid
//! species with boosted combined biochemistry scaling endlessly via `splice_gen`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::drug_economy::ChemVector;

/// One archived plant strain in the bunker cryo seed-bank.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeedStrain {
    pub name: String,
    pub generation: u32,
    pub chem: ChemVector,
}

/// Bunker cryo seed-bank & genetic splicer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SeedVault {
    pub strains: BTreeMap<String, SeedStrain>,
    pub splices_completed: u64,
}

impl SeedVault {
    pub fn archive(&mut self, name: impl Into<String>, generation: u32, chem: ChemVector) {
        let key = name.into();
        self.strains.insert(
            key.clone(),
            SeedStrain {
                name: key,
                generation: generation.max(1),
                chem,
            },
        );
    }

    /// Splice two archived strains into a new hybrid with +12% hybrid vigor and `max(gen_a, gen_b) + 1`.
    pub fn splice(&mut self, strain_a: &str, strain_b: &str) -> Option<SeedStrain> {
        let a = self.strains.get(strain_a)?.clone();
        let b = self.strains.get(strain_b)?.clone();
        let next_gen = a.generation.max(b.generation).saturating_add(1);
        let vigor = 1.12;
        let hybrid_chem = ChemVector {
            lipids: ((a.chem.lipids + b.chem.lipids) * 0.5 * vigor).min(5.0),
            alkaloids: ((a.chem.alkaloids + b.chem.alkaloids) * 0.5 * vigor).min(5.0),
            hormones: ((a.chem.hormones + b.chem.hormones) * 0.5 * vigor).min(5.0),
            sulfur: ((a.chem.sulfur + b.chem.sulfur) * 0.5 * vigor).min(5.0),
            salts: ((a.chem.salts + b.chem.salts) * 0.5 * vigor).min(5.0),
        };
        let hybrid_name = format!("{}x{} G{next_gen}", a.name, b.name);
        let strain = SeedStrain {
            name: hybrid_name.clone(),
            generation: next_gen,
            chem: hybrid_chem,
        };
        self.strains.insert(hybrid_name, strain.clone());
        self.splices_completed = self.splices_completed.saturating_add(1);
        Some(strain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_vault_splices_hybrids_with_vigor_endlessly() {
        let mut vault = SeedVault::default();
        vault.archive(
            "Storm-Moss",
            1,
            ChemVector {
                lipids: 0.8,
                alkaloids: 0.2,
                ..Default::default()
            },
        );
        vault.archive(
            "Ash-Bean",
            2,
            ChemVector {
                lipids: 0.2,
                alkaloids: 0.9,
                ..Default::default()
            },
        );

        let h1 = vault.splice("Storm-Moss", "Ash-Bean").unwrap();
        assert_eq!(h1.generation, 3);
        assert!(h1.chem.lipids > 0.5);
        assert!(h1.chem.alkaloids > 0.6);

        let h2 = vault.splice(&h1.name, "Ash-Bean").unwrap();
        assert_eq!(h2.generation, 4);
        assert!(h2.chem.alkaloids > h1.chem.alkaloids);
    }
}
