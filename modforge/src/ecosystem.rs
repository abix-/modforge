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

/// Real agricultural & river outputs produced by living livestock and river fish (`Utopia Sim 2`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FarmSupply {
    pub milk: u32,
    pub eggs: u32,
    pub wool: u32,
    pub river_fish: u32,
}

impl FarmSupply {
    /// Whole orders supported by current ingredients, before funding or labor.
    pub fn batches(&self, order: &Self) -> u32 {
        [
            (self.milk, order.milk),
            (self.eggs, order.eggs),
            (self.wool, order.wool),
            (self.river_fish, order.river_fish),
        ]
        .into_iter()
        .filter_map(|(held, required)| held.checked_div(required))
        .min()
        .unwrap_or(0)
    }

    pub fn can_supply(&self, order: &Self) -> bool {
        self.milk >= order.milk
            && self.eggs >= order.eggs
            && self.wool >= order.wool
            && self.river_fish >= order.river_fish
    }

    pub fn withdraw(&mut self, order: &Self) -> bool {
        if !self.can_supply(order) {
            return false;
        }
        self.milk -= order.milk;
        self.eggs -= order.eggs;
        self.wool -= order.wool;
        self.river_fish -= order.river_fish;
        true
    }
}

impl Default for FarmSupply {
    fn default() -> Self {
        Self {
            milk: 18,
            eggs: 24,
            wool: 10,
            river_fish: 16,
        }
    }
}

/// Companion town dog or cat with real needs and owner/neighbor bonds (`Utopia Sim 2`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompanionBond {
    pub animal_id: u64,
    pub name: String,
    pub species: String,
    pub owner_id: Option<u64>,
    pub hunger: f32,
    pub rest: f32,
    pub affection: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EcosystemWorld {
    pub populations: BTreeMap<String, EcoPopulation>,
    pub farm_supply: FarmSupply,
    pub companions: Vec<CompanionBond>,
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
        let total_producers: u32 = self
            .populations
            .values()
            .filter(|p| p.niche == EcoNiche::Producer)
            .map(|p| p.count)
            .sum();
        let total_grazers: u32 = self
            .populations
            .values()
            .filter(|p| p.niche == EcoNiche::Grazer)
            .map(|p| p.count)
            .sum();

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

    /// Produce daily milk, eggs, wool, and river fish from living farm livestock and river schools (`Utopia Sim 2`).
    pub fn produce_farm_day(&mut self) {
        let count = |name: &str| self.populations.get(name).map_or(0, |p| p.domesticated);
        self.add_farm_yield(count("Dairy Cattle"), count("Laying Hen"), count("Sheep"));
        self.add_river_yield();
    }

    /// Counts of productive animals, shared by aggregate and individual settlements.
    pub fn add_farm_yield(&mut self, cows: u32, hens: u32, sheep: u32) -> (u32, u32) {
        let stock = &mut self.farm_supply;
        let milk = cows.saturating_mul(2);
        let eggs = hens;
        let before = (stock.milk, stock.eggs);
        stock.milk += milk.min(120u32.saturating_sub(stock.milk));
        stock.eggs += eggs.min(180u32.saturating_sub(stock.eggs));
        stock.wool += sheep.min(80u32.saturating_sub(stock.wool));
        (stock.milk - before.0, stock.eggs - before.1)
    }

    pub fn river_yield(&self) -> u32 {
        self.populations
            .get("River Fish")
            .map_or(0, |p| p.count.min(40) / 4)
            .min(100u32.saturating_sub(self.farm_supply.river_fish))
    }

    fn add_river_yield(&mut self) {
        self.farm_supply.river_fish += self.river_yield();
    }

    /// Consume real farm milk & eggs when Bakery / Cafe / Market bakes pastries or serves lattes.
    pub fn consume_bakery_ingredients(&mut self, milk: u32, eggs: u32) -> bool {
        self.farm_supply.withdraw(&FarmSupply {
            milk,
            eggs,
            wool: 0,
            river_fish: 0,
        })
    }

    /// Register or pet a town companion dog/cat, boosting affection and restoring rest.
    pub fn pet_companion(&mut self, animal_id: u64) -> bool {
        let Some(c) = self
            .companions
            .iter_mut()
            .find(|c| c.animal_id == animal_id)
        else {
            return false;
        };
        c.affection = (c.affection + 0.14).min(1.0);
        c.rest = (c.rest + 0.08).min(1.0);
        true
    }

    /// Whether wild songbirds are actively singing outdoors (false when sheltering from storms or extinct).
    pub fn songbirds_singing(&self, storm_danger: bool) -> bool {
        if storm_danger {
            return false;
        }
        self.populations
            .get("Songbird")
            .map_or(true, |p| p.count > 0)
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
        let grazer_sp = web
            .iter()
            .find(|(n, _)| *n == EcoNiche::Grazer)
            .unwrap()
            .1
            .species
            .clone();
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
        assert!(
            raided,
            "crashing prey via poaching drives starving predators into towns/bunkers"
        );
    }

    #[test]
    fn utopia_sim_livestock_companions_and_storm_birdsong_work() {
        let mut eco = EcosystemWorld::default();
        eco.populations.insert(
            "Songbird".to_string(),
            EcoPopulation {
                species: "Songbird".to_string(),
                niche: EcoNiche::Grazer,
                count: 18,
                carrying_capacity: 40,
                domesticated: 0,
                hunger_pressure: 0.1,
            },
        );
        assert!(eco.songbirds_singing(false));
        assert!(!eco.songbirds_singing(true));

        let milk_before = eco.farm_supply.milk;
        eco.produce_farm_day();
        assert_eq!(eco.farm_supply.milk, milk_before);
        eco.populations.insert(
            "Dairy Cattle".into(),
            EcoPopulation {
                species: "Dairy Cattle".into(),
                niche: EcoNiche::Grazer,
                count: 0,
                domesticated: 1,
                carrying_capacity: 8,
                hunger_pressure: 0.0,
            },
        );
        eco.produce_farm_day();
        assert_eq!(eco.farm_supply.milk, milk_before + 2);
        assert!(eco.consume_bakery_ingredients(2, 2));

        eco.companions.push(CompanionBond {
            animal_id: 2001,
            name: "Biscuit".to_string(),
            species: "Town Dog".to_string(),
            owner_id: Some(2),
            hunger: 0.8,
            rest: 0.7,
            affection: 0.6,
        });
        assert!(eco.pet_companion(2001));
        assert!(eco.companions[0].affection > 0.7);
    }
}
