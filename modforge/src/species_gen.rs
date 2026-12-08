//! Procedural Factions, Subcultures & Post-Storm Mutated Wildlife (Gen Content 5).
//!
//! Generates unique town factions, rival syndicates, and storm-mutated species
//! directly from `(seed, storm_shifts)` with physical `MatterProps` and
//! behavioral tendencies instead of fixed `factions.yaml` / `actors.yaml` lists.

use serde::{Deserialize, Serialize};

use crate::chemistry::MatterProps;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FactionEthos {
    CivicTrade,
    MutualAid,
    Syndicate,
    ScavengerGuild,
    TechEnclave,
    StormCult,
}

impl FactionEthos {
    pub const ALL: &'static [Self] = &[
        Self::CivicTrade,
        Self::MutualAid,
        Self::Syndicate,
        Self::ScavengerGuild,
        Self::TechEnclave,
        Self::StormCult,
    ];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeneratedFaction {
    pub id: String,
    pub name: String,
    pub ethos: FactionEthos,
    pub aggression: f32,
    pub trade_bias: f32,
    pub banner_rgb: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MutationTrait {
    ArmoredHide,
    VoltaicArc,
    ToxicSpore,
    ThermalCore,
    PackHunter,
    PhaseStalker,
}

impl MutationTrait {
    pub const ALL: &'static [Self] = &[
        Self::ArmoredHide,
        Self::VoltaicArc,
        Self::ToxicSpore,
        Self::ThermalCore,
        Self::PackHunter,
        Self::PhaseStalker,
    ];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeneratedSpecies {
    pub id: String,
    pub name: String,
    pub storm_tier: u32,
    pub max_health: f32,
    pub speed: f32,
    pub damage: f32,
    pub pack_size: u32,
    pub traits: Vec<MutationTrait>,
    pub matter: MatterProps,
    pub tint_rgb: [f32; 3],
}

#[inline]
fn mix(seed: u64, salt: u64) -> u64 {
    let mut z = seed ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[inline]
fn unit(seed: u64, salt: u64) -> f32 {
    ((mix(seed, salt) >> 40) as f32) / ((1u64 << 24) as f32)
}

/// Generate a unique procedural town faction/subculture from seed.
pub fn generate_faction(seed: u64, index: usize) -> GeneratedFaction {
    let s = mix(seed, 500 + index as u64);
    let ethos = FactionEthos::ALL[(mix(s, 1) as usize) % FactionEthos::ALL.len()];
    let adjectives = ["Iron", "Silver", "Red", "Hollow", "Beacon", "Ridge", "Ashen", "Cinder", "Copper", "North"];
    let nouns = match ethos {
        FactionEthos::CivicTrade => &["Merchants", "Exchange", "Charter", "Guild"][..],
        FactionEthos::MutualAid => &["Commons", "Co-op", "Neighbors", "Wardens"],
        FactionEthos::Syndicate => &["Syndicate", "Cartel", "Kings", "Outfit"],
        FactionEthos::ScavengerGuild => &["Scrappers", "Pickers", "Drifters", "Salvagers"],
        FactionEthos::TechEnclave => &["Circuit", "Foundry", "Lab", "Signal"],
        FactionEthos::StormCult => &["Watchers", "Choir", "Tide", "Vigil"],
    };
    let adj = adjectives[(mix(s, 2) as usize) % adjectives.len()];
    let noun = nouns[(mix(s, 3) as usize) % nouns.len()];
    let name = format!("The {adj} {noun}");
    let id = format!("fac_{}_{}", adj.to_ascii_lowercase(), index);

    let (aggression, trade_bias) = match ethos {
        FactionEthos::CivicTrade => (0.15, 0.90),
        FactionEthos::MutualAid => (0.10, 0.75),
        FactionEthos::Syndicate => (0.78, 0.55),
        FactionEthos::ScavengerGuild => (0.45, 0.65),
        FactionEthos::TechEnclave => (0.30, 0.80),
        FactionEthos::StormCult => (0.65, 0.25),
    };

    let banner_rgb = [
        0.22 + unit(s, 4) * 0.65,
        0.22 + unit(s, 5) * 0.65,
        0.22 + unit(s, 6) * 0.65,
    ];

    GeneratedFaction {
        id,
        name,
        ethos,
        aggression,
        trade_bias,
        banner_rgb,
    }
}

/// Generate a post-storm mutated wildlife species scaled by `storm_shifts`.
pub fn generate_species(seed: u64, storm_shifts: u32, index: usize) -> GeneratedSpecies {
    let s = mix(seed, 900 + index as u64 ^ (storm_shifts as u64).wrapping_mul(37));
    let bases = ["Hound", "Stag", "Coyote", "Boar", "Stalker", "Crawler"];
    let prefixes = if storm_shifts == 0 {
        &["Wild", "Timber", "Ridge", "Stray"][..]
    } else {
        &["Storm-Touched", "Fulgurite", "Ash-Hide", "Voltaic", "Blight", "Phase"]
    };
    let pre = prefixes[(mix(s, 1) as usize) % prefixes.len()];
    let base = bases[(mix(s, 2) as usize) % bases.len()];
    let name = format!("{pre} {base}");
    let id = format!("sp_{}_{}_{}", base.to_ascii_lowercase(), storm_shifts, index);

    let mut traits = Vec::new();
    let trait_count = (storm_shifts.min(3)) as usize;
    for t in 0..trait_count {
        let tr = MutationTrait::ALL[(mix(s, 10 + t as u64) as usize) % MutationTrait::ALL.len()];
        if !traits.contains(&tr) {
            traits.push(tr);
        }
    }

    let mut matter = MatterProps::default();
    let mut max_health = 65.0 + (storm_shifts as f32) * 24.0;
    let mut speed = 3.8 + unit(s, 20) * 1.6;
    let mut damage = 12.0 + (storm_shifts as f32) * 6.0;
    let mut pack_size = 1 + (mix(s, 21) % 3) as u32;

    for tr in &traits {
        match tr {
            MutationTrait::ArmoredHide => max_health *= 1.35,
            MutationTrait::VoltaicArc => {
                matter.conductivity = 0.95;
                damage *= 1.2;
            }
            MutationTrait::ToxicSpore => matter.toxicity = 0.80,
            MutationTrait::ThermalCore => matter.temperature_c = 120.0,
            MutationTrait::PackHunter => pack_size += 2,
            MutationTrait::PhaseStalker => speed *= 1.25,
        }
    }

    let tint_rgb = [
        0.28 + unit(s, 30) * 0.52,
        0.26 + unit(s, 31) * 0.52,
        0.24 + unit(s, 32) * 0.52,
    ];

    GeneratedSpecies {
        id,
        name,
        storm_tier: storm_shifts,
        max_health,
        speed,
        damage,
        pack_size,
        traits,
        matter,
        tint_rgb,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn species_and_factions_scale_procedurally_with_storm_shifts() {
        let f1 = generate_faction(1234, 0);
        let f2 = generate_faction(1234, 1);
        assert_ne!(f1.id, f2.id);
        assert!(!f1.name.is_empty());

        let calm = generate_species(1234, 0, 0);
        let mutated = generate_species(1234, 3, 0);
        assert!(calm.traits.is_empty());
        assert!(!mutated.traits.is_empty());
        assert!(mutated.max_health > calm.max_health);
    }
}
