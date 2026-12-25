//! The spatial simulation settles actual animals and landed stock once per day.
use super::UniverseSim;
use crate::wildlife::{CreatureKind, CreatureState};

pub const RIVER: &str = "river_fish";
pub const PASTURE: &str = "barn_pasture";
pub const TEND: &str = "farm/tend";
pub const TEND_WATER: f32 = 1.0;
const MILK: &str = "farm/milk";
const EGGS: &str = "farm/eggs";
const FISH: &str = "farm/fish";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TendOutcome {
    pub animal_id: u64,
    pub fed: bool,
    pub watered: bool,
    pub sheltered: bool,
}

impl super::trade::SupplyHistory {
    pub fn farm_usage(&self) -> Option<(u64, u64, u64, &super::trade::SiteTotals)> {
        let recent = self.latest_withdrawal(MILK)?;
        Some((
            self.withdrawals(MILK),
            self.withdrawals(EGGS),
            self.withdrawals(FISH),
            recent,
        ))
    }

    pub fn farm_tending(&self) -> Option<(u64, &super::trade::SiteTotals)> {
        let recent = self.latest_withdrawal(TEND)?;
        Some((self.withdrawals(TEND), recent))
    }
}

/// A completed withdrawal belongs to a citizen at a physical site. Reuse
/// saved throughput records, never a second copy of the farm balance.
pub struct FarmUse<'a> {
    pub site: [i32; 3],
    pub citizen: u64,
    pub name: &'a str,
}

pub(super) fn ingredients(order: &crate::ecosystem::FarmSupply) -> [(&'static str, u32); 4] {
    [
        (MILK, order.milk),
        (EGGS, order.eggs),
        (FISH, order.river_fish),
        ("farm/wool", order.wool),
    ]
}

impl FarmUse<'_> {
    pub(crate) fn commit(
        self,
        town: &mut UniverseSim,
        order: &crate::ecosystem::FarmSupply,
        tick: u64,
        pay: impl FnOnce(&mut UniverseSim) -> bool,
    ) -> Result<(), String> {
        let mut remaining = town.ecosystem.farm_supply.clone();
        if !remaining.withdraw(order) {
            return Err("Farm supplies no longer available.".into());
        }
        if !pay(town) {
            return Err("Payment unavailable.".into());
        }
        town.ecosystem.farm_supply = remaining;
        for (key, qty) in ingredients(order) {
            if qty > 0 {
                town.supply_history
                    .record(key, self.site, self.citizen, self.name, 0, qty)
                    .last_taken = Some(tick);
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FarmTotals {
    pub milk: u64,
    pub eggs: u64,
    pub fish: u64,
    pub hungry: u64,
    pub thirsty: u64,
    pub exposed: u64,
}

type ByAnimal<T> = std::collections::BTreeMap<u64, T>;

#[derive(Default, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TownAnimals {
    live: ByAnimal<CreatureState>,
    covered: std::collections::BTreeSet<u64>,
    last_meal: ByAnimal<(u64, String)>,
    last_drink: ByAnimal<(u64, String)>,
    settled: Option<u64>,
    // Actual milk and eggs deposited, after storage limits.
    output: ByAnimal<(u32, u32)>,
    #[serde(default)]
    pub totals: FarmTotals,
    #[serde(default)]
    pub last: FarmTotals,
    // Transient sync flag so ECS wildlife pulls external tending before stepping.
    #[serde(skip)]
    tended_sync: std::collections::BTreeSet<u64>,
}

impl TownAnimals {
    pub fn is_empty(&self) -> bool {
        self.live.is_empty() && self.settled.is_none() && self.totals == FarmTotals::default()
    }

    pub fn restore(&mut self, initial: CreatureState) -> CreatureState {
        let saved = self
            .live
            .entry(initial.id)
            .or_insert_with(|| initial.clone());
        if saved.home != initial.home {
            saved.home = initial.home;
            saved.pos = initial.home;
            saved.target = initial.home;
            saved.vel = [0.0; 3];
            saved.decision_timer = 0.0;
            self.covered.remove(&initial.id);
        }
        saved.clone()
    }

    fn livestock(c: &&CreatureState) -> bool {
        c.health > 0.0 && matches!(c.kind, CreatureKind::DairyCow | CreatureKind::LayingHen)
    }

    pub fn herd_under_cover(&self) -> bool {
        let mut herd = self.live.values().filter(Self::livestock).peekable();
        herd.peek().is_some() && herd.all(|c| self.covered.contains(&c.id))
    }

    pub fn retain(&mut self, keep: impl Fn(u64) -> bool) {
        self.live.retain(|&id, _| keep(id));
        self.covered.retain(|id| self.live.contains_key(id));
        self.last_drink.retain(|id, _| self.live.contains_key(id));
        self.last_meal.retain(|id, _| self.live.contains_key(id));
        self.output.retain(|id, _| self.live.contains_key(id));
        self.tended_sync.retain(|id| self.live.contains_key(id));
    }

    pub fn herd_counts(&self) -> (usize, usize, usize) {
        let mut total = 0usize;
        let mut needing = 0usize;
        let mut covered = 0usize;
        for c in self.live.values().filter(Self::livestock) {
            total += 1;
            if c.hunger < 0.75 || c.hydration < 0.75 {
                needing += 1;
            }
            if self.covered.contains(&c.id) {
                covered += 1;
            }
        }
        (total, needing, covered)
    }

    pub fn needs_tending(&self, threshold: f32) -> bool {
        self.live
            .values()
            .filter(Self::livestock)
            .any(|c| c.hunger < threshold || c.hydration < threshold)
    }

    pub fn sync_creature(&mut self, animal: &mut CreatureState) {
        if self.tended_sync.remove(&animal.id)
            && let Some(saved) = self.live.get(&animal.id)
        {
            animal.hunger = saved.hunger;
            animal.hydration = saved.hydration;
            animal.rest = saved.rest;
        }
    }

    /// Citizen-symmetric livestock tending. Draws conserved pasture feed and well
    /// water, restores hunger/hydration above the 0.25 yield floor, and records
    /// persistent carer attribution in SupplyHistory without shadow ledgers.
    #[allow(clippy::too_many_arguments)]
    pub fn tend_livestock(
        &mut self,
        town: &mut UniverseSim,
        well: &mut super::water::Well,
        history: &mut super::trade::SupplyHistory,
        actor: super::trade::Representative,
        household: u64,
        carer_name: &str,
        site: [i32; 3],
        tick: u64,
        pool: &str,
        target_id: Option<u64>,
    ) -> Result<TendOutcome, &'static str> {
        if !town.npc_finances.represents_worker(actor) {
            return Err("Carer unavailable.");
        }
        let id = match target_id {
            Some(id) => {
                let c = self
                    .live
                    .get(&id)
                    .filter(|c| Self::livestock(c))
                    .ok_or("No living livestock to tend.")?;
                if c.hunger >= 0.85 && c.hydration >= 0.85 {
                    return Err("This animal is already fed and watered.");
                }
                id
            }
            None => self
                .live
                .values()
                .filter(Self::livestock)
                .filter(|c| c.hunger < 0.85 || c.hydration < 0.85)
                .min_by(|a, b| {
                    a.hunger
                        .min(a.hydration)
                        .total_cmp(&b.hunger.min(b.hydration))
                        .then_with(|| a.id.cmp(&b.id))
                })
                .map(|c| c.id)
                .ok_or("Herd is already fed and watered.")?,
        };
        let (need_food, need_water) = {
            let c = &self.live[&id];
            (c.hunger < 0.85, c.hydration < 0.85)
        };
        let mut fed = false;
        let mut watered = false;
        if need_food && town.town_stock.harvest_pool(pool, 1) > 0 {
            fed = true;
            self.last_meal.insert(id, (tick, pool.into()));
        }
        if need_water && well.animal_drink(&mut town.town_stock, TEND_WATER) > 0.0 {
            watered = true;
            self.last_drink.insert(id, (tick, "well".into()));
        }
        if !fed && !watered {
            return Err("Barn pasture feed and well water are empty.");
        }
        let c = self.live.get_mut(&id).expect("validated livestock");
        if fed {
            c.hunger = (c.hunger + 0.45).clamp(0.35, 1.0);
        }
        if watered {
            c.hydration = (c.hydration + 0.45).clamp(0.35, 1.0);
        }
        if c.rest < 0.6 {
            c.rest = (c.rest + 0.25).min(1.0);
        }
        self.tended_sync.insert(id);
        let trough_tier = town.site_upgrades.effective_max_tier(
            super::site_upgrades::SiteKind::BarnTrough,
            &town.municipal_grid,
        );
        let sheltered = trough_tier >= 2 || self.covered.contains(&id);
        let mut supplied = u32::from(fed) + u32::from(watered);
        let mut served = 1u32;
        if target_id.is_none()
            && trough_tier >= 1
            && let Some(second_id) = self
                .live
                .values()
                .filter(Self::livestock)
                .filter(|c| c.id != id && (c.hunger < 0.85 || c.hydration < 0.85))
                .min_by(|a, b| {
                    a.hunger
                        .min(a.hydration)
                        .total_cmp(&b.hunger.min(b.hydration))
                        .then_with(|| a.id.cmp(&b.id))
                })
                .map(|c| c.id)
        {
            let (need_f2, need_w2) = {
                let c2 = &self.live[&second_id];
                (c2.hunger < 0.85, c2.hydration < 0.85)
            };
            let mut fed2 = false;
            let mut watered2 = false;
            if need_f2 && town.town_stock.harvest_pool(pool, 1) > 0 {
                fed2 = true;
                self.last_meal.insert(second_id, (tick, pool.into()));
            }
            if need_w2 && well.animal_drink(&mut town.town_stock, TEND_WATER) > 0.0 {
                watered2 = true;
                self.last_drink.insert(second_id, (tick, "well".into()));
            }
            if fed2 || watered2 {
                let c2 = self
                    .live
                    .get_mut(&second_id)
                    .expect("validated second livestock");
                if fed2 {
                    c2.hunger = (c2.hunger + 0.45).clamp(0.35, 1.0);
                }
                if watered2 {
                    c2.hydration = (c2.hydration + 0.45).clamp(0.35, 1.0);
                }
                if c2.rest < 0.6 {
                    c2.rest = (c2.rest + 0.25).min(1.0);
                }
                self.tended_sync.insert(second_id);
                supplied += u32::from(fed2) + u32::from(watered2);
                served += 1;
            }
        }
        history
            .record(TEND, site, actor.citizen, carer_name, supplied, served)
            .last_taken = Some(tick);
        town.credit_service(actor.citizen);
        let _ = town
            .skills_for(actor.account, household)
            .gain_xp(crate::skill_tree::Discipline::Foraging, 15.0);
        Ok(TendOutcome {
            animal_id: id,
            fed,
            watered,
            sheltered,
        })
    }

    pub fn contains(&self, id: u64) -> bool {
        self.live.contains_key(&id)
    }

    fn companion_key(animal: &CreatureState) -> Option<(&'static str, String)> {
        let species = match animal.kind {
            CreatureKind::TownDog => "Town Dog",
            CreatureKind::TownCat => "Town Cat",
            _ => return None,
        };
        Some((species, format!("{species} #{}", animal.id)))
    }

    pub fn restore_named<'a>(
        &mut self,
        town: &mut UniverseSim,
        mut animal: CreatureState,
        name: &'a str,
    ) -> (CreatureState, &'a str) {
        let Some((species, key)) = Self::companion_key(&animal) else {
            return (self.restore(animal), name);
        };
        {
            let id = animal.id;
            let trained = town
                .flourishing
                .adopted_pets
                .get(&key)
                .map(|pet| pet.owner_id);
            let companions = &mut town.ecosystem.companions;
            if let Some(saved) = companions.iter_mut().find(|bond| bond.animal_id == id) {
                // Old slots assigned every pet to actor 2. Only training proved ownership.
                if !self.contains(id) && (saved.owner_id == Some(2) || trained.is_some()) {
                    saved.owner_id = trained;
                }
                animal.affection = saved.affection;
                animal.hunger = saved.hunger;
                animal.rest = saved.rest;
            } else {
                companions.push(crate::ecosystem::CompanionBond {
                    animal_id: id,
                    name: name.into(),
                    species: species.into(),
                    owner_id: trained,
                    hunger: animal.hunger,
                    rest: animal.rest,
                    affection: animal.affection,
                });
            }
        }
        (self.restore(animal), species)
    }

    fn living(&self, id: u64) -> bool {
        self.live.get(&id).is_some_and(|animal| animal.health > 0.0)
    }

    pub fn owner(&self, town: &UniverseSim, id: u64) -> Option<u64> {
        if !self.living(id) {
            return None;
        }
        town.ecosystem
            .companions
            .iter()
            .find(|bond| bond.animal_id == id)?
            .owner_id
    }

    pub fn pet(
        &mut self,
        town: &mut UniverseSim,
        animal: &mut CreatureState,
        citizen: u64,
        tick: u64,
    ) -> bool {
        if citizen == 0 || !self.living(animal.id) {
            return false;
        }
        let Some(bond) = town
            .ecosystem
            .companions
            .iter_mut()
            .find(|bond| bond.animal_id == animal.id)
        else {
            return false;
        };
        let previous = animal.affection;
        if !crate::wildlife::pet_creature(animal) {
            return false;
        }
        // Visitors can calm a pet without changing whom it follows.
        if *bond.owner_id.get_or_insert(citizen) != citizen {
            animal.affection = previous;
        }
        self.remember(town, animal);
        town.flourishing.apply_cozy_verb(
            citizen,
            crate::flourishing::CozyVerb::PetAnimal,
            None,
            tick,
        );
        true
    }

    pub fn train(
        &mut self,
        town: &mut UniverseSim,
        animal: &mut CreatureState,
        citizen: u64,
    ) -> Option<(crate::flourishing::PetTrick, f32, usize)> {
        use crate::flourishing::PetTrick;
        if self.owner(town, animal.id) != Some(citizen)
            || !crate::wildlife::accepts_attention(animal)
        {
            return None;
        }
        let (_, key) = Self::companion_key(animal)?;
        let known = town
            .flourishing
            .adopted_pets
            .get(&key)
            .map_or(0, |p| p.tricks_learned.len());
        let trick = PetTrick::ALL[known % PetTrick::ALL.len()];
        let (bond, learned) = town.flourishing.perform_pet_trick(citizen, &key, trick);
        if trick == PetTrick::SunNap {
            animal.intent = crate::wildlife::CreatureIntent::SunNap;
        }
        self.remember(town, animal);
        Some((trick, bond, learned))
    }

    pub fn shelter(&mut self, id: u64, covered: bool) {
        if covered && self.living(id) {
            self.covered.insert(id);
        } else {
            self.covered.remove(&id);
        }
    }

    pub fn remember(&mut self, town: &mut UniverseSim, animal: &CreatureState) {
        if let Some(bond) = town
            .ecosystem
            .companions
            .iter_mut()
            .find(|b| b.animal_id == animal.id)
        {
            bond.rest = animal.rest;
            bond.hunger = animal.hunger;
            bond.affection = animal.affection;
        }
        self.live.insert(animal.id, animal.clone());
    }

    pub fn feed(&mut self, town: &mut UniverseSim, id: u64, tick: u64, pool: &str) -> f32 {
        if !self.living(id) || self.last_meal.get(&id).is_some_and(|(at, _)| *at == tick) {
            return 0.0;
        }
        let taken = town.town_stock.harvest_pool(pool, 1);
        if taken > 0 {
            self.last_meal.insert(id, (tick, pool.into()));
        }
        taken as f32
    }

    pub fn drink(&mut self, id: u64, tick: u64, source: &str, draw: impl FnOnce() -> f32) -> f32 {
        if !self.living(id) || self.last_drink.get(&id).is_some_and(|(at, _)| *at == tick) {
            return 0.0;
        }
        let portion = draw();
        if portion > 0.0 {
            self.last_drink.insert(id, (tick, source.into()));
        }
        portion
    }

    pub fn settled_day(&self) -> Option<u64> {
        self.settled
    }

    pub fn settle(
        &mut self,
        town: &mut UniverseSim,
        day: u64,
        storm: bool,
        order: &crate::ecosystem::FarmSupply,
        well: &mut super::water::Well,
    ) {
        if self.settled.is_some_and(|last| last >= day) {
            return;
        }
        self.settled = Some(day);
        self.output.clear();
        let mut today = FarmTotals::default();
        let trough_tier = town.site_upgrades.effective_max_tier(
            super::site_upgrades::SiteKind::BarnTrough,
            &town.municipal_grid,
        );
        for c in self.live.values().filter(Self::livestock) {
            let sheltered = trough_tier >= 2 || self.covered.contains(&c.id);
            let yield_today = if c.hunger < 0.25 {
                today.hungry += 1;
                (0, 0)
            } else if c.hydration < 0.25 {
                today.thirsty += 1;
                (0, 0)
            } else if storm && !sheltered {
                today.exposed += 1;
                (0, 0)
            } else {
                let base = match c.kind {
                    CreatureKind::DairyCow => town.ecosystem.add_farm_yield(1, 0, 0),
                    CreatureKind::LayingHen => town.ecosystem.add_farm_yield(0, 1, 0),
                    _ => (0, 0),
                };
                if trough_tier >= 1 && sheltered && c.hunger >= 0.65 && c.hydration >= 0.65 {
                    let bonus = match c.kind {
                        CreatureKind::DairyCow => town.ecosystem.add_farm_yield(1, 0, 0),
                        CreatureKind::LayingHen => town.ecosystem.add_farm_yield(0, 1, 0),
                        _ => (0, 0),
                    };
                    (
                        base.0.saturating_add(bonus.0),
                        base.1.saturating_add(bonus.1),
                    )
                } else {
                    base
                }
            };
            today.milk += u64::from(yield_today.0);
            today.eggs += u64::from(yield_today.1);
            self.output.insert(c.id, yield_today);
        }
        // Only land the shortfall for one shipment. Already stored fish
        // were caught earlier and must not be charged against the river again.
        if !storm {
            let shortage = order
                .river_fish
                .saturating_sub(town.ecosystem.farm_supply.river_fish);
            let limit = shortage.min(town.ecosystem.river_yield());
            let landed = town.town_stock.harvest_pool(RIVER, limit);
            town.ecosystem.farm_supply.river_fish += landed;
            today.fish = u64::from(landed);
        }
        for (total, amount) in [
            (&mut self.totals.milk, today.milk),
            (&mut self.totals.eggs, today.eggs),
            (&mut self.totals.fish, today.fish),
            (&mut self.totals.hungry, today.hungry),
            (&mut self.totals.thirsty, today.thirsty),
            (&mut self.totals.exposed, today.exposed),
        ] {
            *total = total.saturating_add(amount);
        }
        self.last = today;
        // Settle against the day's actual remaining stock before replenishing
        // for tomorrow. The same saved day guard protects both operations.
        town.town_stock.regen_pools_day();
        well.normalize(&mut town.town_stock);
    }
}

impl UniverseSim {
    #[allow(clippy::too_many_arguments)]
    pub fn tend_livestock(
        &mut self,
        actor: super::trade::Representative,
        household: u64,
        carer_name: &str,
        site: [i32; 3],
        tick: u64,
        pool: &str,
        target_id: Option<u64>,
    ) -> Result<TendOutcome, &'static str> {
        if !self.npc_finances.represents_worker(actor) {
            return Err("Carer unavailable.");
        }
        let id = match target_id {
            Some(id) => {
                let c = self
                    .animals
                    .live
                    .get(&id)
                    .filter(|c| TownAnimals::livestock(c))
                    .ok_or("No living livestock to tend.")?;
                if c.hunger >= 0.85 && c.hydration >= 0.85 {
                    return Err("This animal is already fed and watered.");
                }
                id
            }
            None => self
                .animals
                .live
                .values()
                .filter(TownAnimals::livestock)
                .filter(|c| c.hunger < 0.85 || c.hydration < 0.85)
                .min_by(|a, b| {
                    a.hunger
                        .min(a.hydration)
                        .total_cmp(&b.hunger.min(b.hydration))
                        .then_with(|| a.id.cmp(&b.id))
                })
                .map(|c| c.id)
                .ok_or("Herd is already fed and watered.")?,
        };
        let (need_food, need_water) = {
            let c = &self.animals.live[&id];
            (c.hunger < 0.85, c.hydration < 0.85)
        };
        let mut fed = false;
        let mut watered = false;
        if need_food && self.town_stock.harvest_pool(pool, 1) > 0 {
            fed = true;
            self.animals.last_meal.insert(id, (tick, pool.into()));
        }
        if need_water && self.well.animal_drink(&mut self.town_stock, TEND_WATER) > 0.0 {
            watered = true;
            self.animals.last_drink.insert(id, (tick, "well".into()));
        }
        if !fed && !watered {
            return Err("Barn pasture feed and well water are empty.");
        }
        let c = self.animals.live.get_mut(&id).expect("validated livestock");
        if fed {
            c.hunger = (c.hunger + 0.45).clamp(0.35, 1.0);
        }
        if watered {
            c.hydration = (c.hydration + 0.45).clamp(0.35, 1.0);
        }
        if c.rest < 0.6 {
            c.rest = (c.rest + 0.25).min(1.0);
        }
        self.animals.tended_sync.insert(id);
        let trough_tier = self.site_upgrades.effective_max_tier(
            super::site_upgrades::SiteKind::BarnTrough,
            &self.municipal_grid,
        );
        let sheltered = trough_tier >= 2 || self.animals.covered.contains(&id);
        let mut supplied = u32::from(fed) + u32::from(watered);
        let mut served = 1u32;
        if target_id.is_none()
            && trough_tier >= 1
            && let Some(second_id) = self
                .animals
                .live
                .values()
                .filter(TownAnimals::livestock)
                .filter(|c| c.id != id && (c.hunger < 0.85 || c.hydration < 0.85))
                .min_by(|a, b| {
                    a.hunger
                        .min(a.hydration)
                        .total_cmp(&b.hunger.min(b.hydration))
                        .then_with(|| a.id.cmp(&b.id))
                })
                .map(|c| c.id)
        {
            let (need_f2, need_w2) = {
                let c2 = &self.animals.live[&second_id];
                (c2.hunger < 0.85, c2.hydration < 0.85)
            };
            let mut fed2 = false;
            let mut watered2 = false;
            if need_f2 && self.town_stock.harvest_pool(pool, 1) > 0 {
                fed2 = true;
                self.animals
                    .last_meal
                    .insert(second_id, (tick, pool.into()));
            }
            if need_w2 && self.well.animal_drink(&mut self.town_stock, TEND_WATER) > 0.0 {
                watered2 = true;
                self.animals
                    .last_drink
                    .insert(second_id, (tick, "well".into()));
            }
            if fed2 || watered2 {
                let c2 = self
                    .animals
                    .live
                    .get_mut(&second_id)
                    .expect("validated second livestock");
                if fed2 {
                    c2.hunger = (c2.hunger + 0.45).clamp(0.35, 1.0);
                }
                if watered2 {
                    c2.hydration = (c2.hydration + 0.45).clamp(0.35, 1.0);
                }
                if c2.rest < 0.6 {
                    c2.rest = (c2.rest + 0.25).min(1.0);
                }
                self.animals.tended_sync.insert(second_id);
                supplied += u32::from(fed2) + u32::from(watered2);
                served += 1;
            }
        }
        self.supply_history
            .record(TEND, site, actor.citizen, carer_name, supplied, served)
            .last_taken = Some(tick);
        self.credit_service(actor.citizen);
        let _ = self
            .skills_for(actor.account, household)
            .gain_xp(crate::skill_tree::Discipline::Foraging, 15.0);
        Ok(TendOutcome {
            animal_id: id,
            fed,
            watered,
            sheltered,
        })
    }

    pub fn restore_named_animal<'a>(
        &mut self,
        mut animal: CreatureState,
        name: &'a str,
    ) -> (CreatureState, &'a str) {
        let Some((species, key)) = TownAnimals::companion_key(&animal) else {
            return (self.animals.restore(animal), name);
        };
        let id = animal.id;
        let trained = self
            .flourishing
            .adopted_pets
            .get(&key)
            .map(|pet| pet.owner_id);
        let known = self.animals.contains(id);
        let companions = &mut self.ecosystem.companions;
        if let Some(saved) = companions.iter_mut().find(|bond| bond.animal_id == id) {
            if !known && (saved.owner_id == Some(2) || trained.is_some()) {
                saved.owner_id = trained;
            }
            animal.affection = saved.affection;
            animal.hunger = saved.hunger;
            animal.rest = saved.rest;
        } else {
            companions.push(crate::ecosystem::CompanionBond {
                animal_id: id,
                name: name.into(),
                species: species.into(),
                owner_id: trained,
                hunger: animal.hunger,
                rest: animal.rest,
                affection: animal.affection,
            });
        }
        (self.animals.restore(animal), species)
    }

    pub fn animal_owner(&self, id: u64) -> Option<u64> {
        self.animals.owner(self, id)
    }

    pub fn remember_animal(&mut self, animal: &CreatureState) {
        if let Some(bond) = self
            .ecosystem
            .companions
            .iter_mut()
            .find(|b| b.animal_id == animal.id)
        {
            bond.rest = animal.rest;
            bond.hunger = animal.hunger;
            bond.affection = animal.affection;
        }
        self.animals.live.insert(animal.id, animal.clone());
    }

    pub fn pet_animal(&mut self, animal: &mut CreatureState, citizen: u64, tick: u64) -> bool {
        if citizen == 0 || !self.animals.living(animal.id) {
            return false;
        }
        let Some(bond) = self
            .ecosystem
            .companions
            .iter_mut()
            .find(|bond| bond.animal_id == animal.id)
        else {
            return false;
        };
        let previous = animal.affection;
        if !crate::wildlife::pet_creature(animal) {
            return false;
        }
        if *bond.owner_id.get_or_insert(citizen) != citizen {
            animal.affection = previous;
        }
        self.remember_animal(animal);
        self.flourishing.apply_cozy_verb(
            citizen,
            crate::flourishing::CozyVerb::PetAnimal,
            None,
            tick,
        );
        true
    }

    pub fn train_animal(
        &mut self,
        animal: &mut CreatureState,
        citizen: u64,
    ) -> Option<(crate::flourishing::PetTrick, f32, usize)> {
        use crate::flourishing::PetTrick;
        if self.animal_owner(animal.id) != Some(citizen)
            || !crate::wildlife::accepts_attention(animal)
        {
            return None;
        }
        let (_, key) = TownAnimals::companion_key(animal)?;
        let known = self
            .flourishing
            .adopted_pets
            .get(&key)
            .map_or(0, |p| p.tricks_learned.len());
        let trick = PetTrick::ALL[known % PetTrick::ALL.len()];
        let (bond, learned) = self.flourishing.perform_pet_trick(citizen, &key, trick);
        if trick == PetTrick::SunNap {
            animal.intent = crate::wildlife::CreatureIntent::SunNap;
        }
        self.remember_animal(animal);
        Some((trick, bond, learned))
    }

    pub fn feed_animal(&mut self, id: u64, tick: u64, pool: &str) -> f32 {
        if !self.animals.living(id)
            || self
                .animals
                .last_meal
                .get(&id)
                .is_some_and(|(at, _)| *at == tick)
        {
            return 0.0;
        }
        let taken = self.town_stock.harvest_pool(pool, 1);
        if taken > 0 {
            self.animals.last_meal.insert(id, (tick, pool.into()));
        }
        taken as f32
    }

    pub fn drink_animal(&mut self, id: u64, tick: u64, source: &str, serving: f32) -> f32 {
        let Self {
            animals,
            well,
            town_stock,
            ..
        } = self;
        animals.drink(id, tick, source, || {
            if source == "well" {
                well.animal_drink(town_stock, serving) / serving
            } else {
                1.0
            }
        })
    }

    pub fn settle_animals(&mut self, day: u64, storm: bool, order: &crate::ecosystem::FarmSupply) {
        if self.animals.settled.is_some_and(|last| last >= day) {
            return;
        }
        self.animals.settled = Some(day);
        self.animals.output.clear();
        let mut today = FarmTotals::default();
        let trough_tier = self.site_upgrades.effective_max_tier(
            super::site_upgrades::SiteKind::BarnTrough,
            &self.municipal_grid,
        );
        let barn_sponsor = self
            .site_upgrades
            .latest_of(super::site_upgrades::SiteKind::BarnTrough)
            .map(|e| (e.owner, e.owner_name.clone(), e.site));
        let mut surplus_milk = 0u32;
        let mut surplus_eggs = 0u32;
        let Self {
            animals,
            ecosystem,
            town_stock,
            ..
        } = self;
        for c in animals.live.values().filter(TownAnimals::livestock) {
            let sheltered = trough_tier >= 2 || animals.covered.contains(&c.id);
            let yield_today = if c.hunger < 0.25 {
                today.hungry += 1;
                (0, 0)
            } else if c.hydration < 0.25 {
                today.thirsty += 1;
                (0, 0)
            } else if storm && !sheltered {
                today.exposed += 1;
                (0, 0)
            } else {
                let base = match c.kind {
                    CreatureKind::DairyCow => ecosystem.add_farm_yield(1, 0, 0),
                    CreatureKind::LayingHen => ecosystem.add_farm_yield(0, 1, 0),
                    _ => (0, 0),
                };
                if trough_tier >= 1 && sheltered && c.hunger >= 0.65 && c.hydration >= 0.65 {
                    let bonus = match c.kind {
                        CreatureKind::DairyCow => ecosystem.add_farm_yield(1, 0, 0),
                        CreatureKind::LayingHen => ecosystem.add_farm_yield(0, 1, 0),
                        _ => (0, 0),
                    };
                    surplus_milk = surplus_milk.saturating_add(bonus.0);
                    surplus_eggs = surplus_eggs.saturating_add(bonus.1);
                    (
                        base.0.saturating_add(bonus.0),
                        base.1.saturating_add(bonus.1),
                    )
                } else {
                    base
                }
            };
            today.milk += u64::from(yield_today.0);
            today.eggs += u64::from(yield_today.1);
            animals.output.insert(c.id, yield_today);
        }
        if surplus_milk > 0 {
            town_stock.add_stock("milk", surplus_milk);
        }
        if surplus_eggs > 0 {
            town_stock.add_stock("egg", surplus_eggs);
        }
        if !storm {
            let shortage = order
                .river_fish
                .saturating_sub(ecosystem.farm_supply.river_fish);
            let limit = shortage.min(ecosystem.river_yield());
            let landed = town_stock.harvest_pool(RIVER, limit);
            ecosystem.farm_supply.river_fish += landed;
            today.fish = u64::from(landed);
        }
        for (total, amount) in [
            (&mut animals.totals.milk, today.milk),
            (&mut animals.totals.eggs, today.eggs),
            (&mut animals.totals.fish, today.fish),
            (&mut animals.totals.hungry, today.hungry),
            (&mut animals.totals.thirsty, today.thirsty),
            (&mut animals.totals.exposed, today.exposed),
        ] {
            *total = total.saturating_add(amount);
        }
        animals.last = today;
        let surplus_units = surplus_milk.saturating_add(surplus_eggs);
        if trough_tier >= 1
            && surplus_units > 0
            && let Some((sponsor, sponsor_name, site)) = barn_sponsor
        {
            let dividend = i64::from(surplus_units) * 4;
            let _ = self.pay_from_treasury("market", sponsor, dividend);
            self.supply_history.record(
                "farm/surplus",
                site,
                sponsor,
                &sponsor_name,
                surplus_units,
                1,
            );
        }
        self.regenerate_supplies();
    }
}
