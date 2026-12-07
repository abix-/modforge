//! Living Ecosystem, Food Web Dynamics, Poaching Pressure & Domestication
//! (Mega-Batch #2, topside-goal North Star).
//!
//! Connects `Gen World 7` (`synthesize_ecosystem`) into a real conserved food
//! web where producers, grazers, predators, scavengers, and parasites rise,
//! fall, starve, migrate, get poached, or get domesticated. Identically in
//! human surface biomes, post-storm realities, and alien worlds.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::gen_world::EcoNiche;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EcoPopulation {
    pub species: String,
    pub niche: EcoNiche,
    pub count: u32,
    pub carrying_capacity: u32,
    pub domesticated: u32,
    /// 0.0 (docile) to 1.0 (starving/migrating into towns & bunkers).
    pub hunger_pressure: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EcosystemWorld {
    pub populations: BTreeMap<String, EcoPopulation>,
}

impl EcosystemWorld {
    pub fn seed_from_web(&mut self, web: &[(EcoNiche, crate::actor::ActorDef)]) {
        for (niche, def) in web {
            let (count, cap) = match niche {
                EcoNiche::Producer => (120, 200),
                EcoNiche::Grazer => (45, 90),
                EcoNiche::Scavenger => (20, 50),
                EcoNiche::PackPredator => (12, 30),
                EcoNiche::Parasite => (15, 40),
            };
            self.populations.insert(
                def.species.clone(),
                EcoPopulation {
                    species: def.species.clone(),
                    niche: *niche,
                    count,
                    carrying_capacity: cap,
                    domesticated: 0,
                    hunger_pressure: 0.1,
                },
            );
        }
    }

    /// Poach or hunt `qty` of `species`; crashes population and returns actual harvested count.
    pub fn poach(&mut self, species: &str, qty: u32) -> u32 {
        let Some(pop) = self.populations.get_mut(species) else {
            return 0;
        };
        let taken = pop.count.min(qty);
        pop.count -= taken;
        taken
    }

    /// Domesticate `qty` wild grazers/producers into bunker/farm livestock.
    pub fn domesticate(&mut self, species: &str, qty: u32) -> u32 {
        let Some(pop) = self.populations.get_mut(species) else {
            return 0;
        };
        if !matches!(pop.niche, EcoNiche::Grazer | EcoNiche::Producer) {
            return 0;
        }
        let taken = pop.count.min(qty);
        pop.count -= taken;
        pop.domesticated += taken;
        taken
    }

    /// Advance one ecological day: producers grow, grazers eat producers,
    /// predators hunt grazers (raising `hunger_pressure` when prey is scarce!).
    /// Returns species whose starving predators are spilling into settlements.
    pub fn step_day(&mut self, storm_mortality: f32) -> Vec<String> {
        let mort = storm_mortality.clamp(0.0, 0.9);
        if mort > 0.0 {
            for pop in self.populations.values_mut() {
                let lost = ((pop.count as f32) * mort).floor() as u32;
                pop.count = pop.count.saturating_sub(lost);
            }
        }
        let total_producers: u32 = self.populations.values().filter(|p| p.niche == EcoNiche::Producer).map(|p| p.count).sum();
        let total_grazers: u32 = self.populations.values().filter(|p| p.niche == EcoNiche::Grazer).map(|p| p.count).sum();

        let mut raiding_predators = Vec::new();
        for pop in self.populations.values_mut() {
            match pop.niche {
                EcoNiche::Producer => {
                    let growth = ((pop.carrying_capacity.saturating_sub(pop.count)) / 6).max(1);
                    pop.count = (pop.count + growth).min(pop.carrying_capacity);
                }
                EcoNiche::Grazer => {
                    if total_producers >= pop.count {
                        pop.count = (pop.count + 2).min(pop.carrying_capacity);
                        pop.hunger_pressure = (pop.hunger_pressure - 0.1).max(0.0);
                    } else {
                        pop.count = pop.count.saturating_sub(3);
                        pop.hunger_pressure = (pop.hunger_pressure + 0.25).min(1.0);
                    }
                }
                EcoNiche::PackPredator | EcoNiche::Parasite => {
                    if total_grazers >= pop.count * 2 {
                        pop.count = (pop.count + 1).min(pop.carrying_capacity);
                        pop.hunger_pressure = (pop.hunger_pressure - 0.1).max(0.0);
                    } else {
                        pop.hunger_pressure = (pop.hunger_pressure + 0.35).min(1.0);
                        if pop.hunger_pressure >= 0.7 && pop.count > 0 {
                            raiding_predators.push(pop.species.clone());
                        }
                    }
                }
                EcoNiche::Scavenger => {
                    if mort > 0.1 {
                        pop.count = (pop.count + 3).min(pop.carrying_capacity);
                    }
                }
            }
        }
        raiding_predators
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gen_world::synthesize_ecosystem;

    #[test]
    fn overpoaching_grazers_starves_predators_into_raiding_settlements() {
        let web = synthesize_ecosystem(77, "valley", 0.6);
        let mut eco = EcosystemWorld::default();
        eco.seed_from_web(&web);
        let grazer_sp = web.iter().find(|(n, _)| *n == EcoNiche::Grazer).unwrap().1.species.clone();
        assert!(eco.domesticate(&grazer_sp, 5) == 5);
        // Over-poach all remaining wild grazers!
        let remaining = eco.populations[&grazer_sp].count;
        assert_eq!(eco.poach(&grazer_sp, remaining), remaining);
        let mut raided = false;
        for _ in 0..4 {
            if !eco.step_day(0.0).is_empty() {
                raided = true;
                break;
            }
        }
        assert!(raided, "crashing prey via poaching drives starving predators into towns/bunkers");
    }
}
