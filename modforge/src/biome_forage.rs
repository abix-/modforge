//! Generative Biome Foraging, Seasonal Flora & Storm-Mutated Nodes (`biome_forage.rs`).
//!
//! Pure engine-agnostic wild foraging generator (`Forage 1`): deterministically
//! generates biome flora with real `ChemVector` biochemistry (connecting wild
//! herbs, mushrooms, and storm-mutated crystals straight into `Cooking 1` and
//! `DrugEconomy` cross-species reactions!).

use serde::{Deserialize, Serialize};

use crate::drug_economy::ChemVector;

/// One generative wild-foraged specimen found in a biome.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ForageSpecimen {
    pub name: String,
    pub biome: String,
    pub tier: u32,
    pub nutrition: f32,
    pub chem: ChemVector,
    pub storm_mutated: bool,
}

/// Deterministically generate a wild forage specimen for `(seed, biome, storm_count)`.
pub fn generate_forage(seed: u64, biome: &str, storm_count: u32) -> ForageSpecimen {
    let mut h = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(storm_count as u64 * 97);
    for b in biome.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    const PREFIXES: [&str; 6] = ["Frost", "Ember", "Glow", "Bitter", "Honey", "Storm"];
    const FORMS: [&str; 6] = ["Moss", "Cap", "Root", "Berry", "Pod", "Spore"];
    let p = PREFIXES[(h as usize) % PREFIXES.len()];
    let f = FORMS[((h >> 8) as usize) % FORMS.len()];
    let storm_mutated = storm_count >= 2 && (h & 1) == 1;
    let tier = 1 + storm_count / 2;

    let chem = ChemVector {
        lipids: (((h >> 16) % 100) as f32) / 100.0,
        alkaloids: (((h >> 24) % 100) as f32) / 100.0,
        hormones: if storm_mutated { 0.65 } else { 0.1 },
        sulfur: if biome.contains("ash") || storm_mutated { 0.7 } else { 0.15 },
        salts: (((h >> 32) % 100) as f32) / 100.0,
    };

    ForageSpecimen {
        name: format!("{p} {f}"),
        biome: biome.to_string(),
        tier,
        nutrition: 10.0 + (tier as f32 * 4.0),
        chem,
        storm_mutated,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn biome_forage_generates_deterministic_chem_specimens_scaling_with_storms() {
        let f1 = generate_forage(42, "forest", 0);
        let f2 = generate_forage(42, "forest", 0);
        assert_eq!(f1, f2);
        let late = generate_forage(42, "ash_wastes", 10);
        assert!(late.tier > f1.tier);
        assert!(late.chem.sulfur >= 0.7);
    }
}
