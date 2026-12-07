//! One DRY NPC and economy simulation shared by human bunkers and the alien
//! civilization (topside-goal North Star; todo Economy 1..2, Alien Econ 1..2).
//!
//! There is no separate "human economy" vs "alien economy":
//! - Every enterprise (bunker workshop, scrap shop, alien snack factory, ad
//!   agency, or broadcast studio) runs the same production chains (`inputs ->
//!   output`), employs NPCs with real jobs and wages, sells to consumers, and
//!   ships goods via physical deliveries.
//! - Any faction (player, rival bunker, raider, or alien) can build enterprises,
//!   trade, or intercept and steal in-transit deliveries, starving downstream
//!   production chains and driving real worker unrest.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Job held by a simulated NPC (human bunker resident or alien citizen).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobRole {
    Worker,
    Crafter,
    Courier,
    Merchant,
    AdMaker,
    ShowCrew,
    Security,
    EliteOwner,
}

/// One employed NPC inside the shared economy.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NpcWorker {
    pub id: u64,
    pub name: String,
    pub role: JobRole,
    pub wage_per_day: u32,
    pub savings: u32,
    /// 0.0 (loyal/content) to 1.0 (ready to strike or defect).
    pub unrest: f32,
    pub wants_good: String,
}

/// One DRY production chain step: consumes `inputs` from stockpile to produce `output`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainRecipe {
    pub name: String,
    pub inputs: Vec<(String, u32)>,
    pub output: (String, u32),
}

/// Any business, factory, workshop, ad agency, or studio in the universe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Enterprise {
    pub id: u64,
    pub name: String,
    pub owner_faction: String,
    pub is_alien: bool,
    pub recipes: Vec<ChainRecipe>,
    pub stockpile: BTreeMap<String, u32>,
    pub treasury: u32,
    pub workers: Vec<NpcWorker>,
    /// Daily ad spend paid to the alien TV network (funds the show and drops).
    pub ad_spend_per_day: u32,
    pub unit_price: u32,
    pub active: bool,
}

impl Enterprise {
    pub fn add_stock(&mut self, item: &str, qty: u32) {
        *self.stockpile.entry(item.to_string()).or_default() += qty;
    }

    pub fn stock_of(&self, item: &str) -> u32 {
        self.stockpile.get(item).copied().unwrap_or(0)
    }

    /// Run one cycle of every recipe whose inputs are currently in stock.
    pub fn run_production(&mut self) -> u32 {
        if !self.active || self.workers.is_empty() {
            return 0;
        }
        let mut produced_total = 0u32;
        let recipes = self.recipes.clone();
        for r in recipes {
            let can = r.inputs.iter().all(|(k, n)| self.stock_of(k) >= *n);
            if can {
                for (k, n) in &r.inputs {
                    if let Some(slot) = self.stockpile.get_mut(k) {
                        *slot = slot.saturating_sub(*n);
                    }
                }
                self.add_stock(&r.output.0, r.output.1);
                produced_total += r.output.1;
            }
        }
        produced_total
    }
}

/// State of an in-transit goods shipment between two enterprises or bunkers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeliveryStatus {
    InTransit,
    Delivered,
    Stolen { by: String },
}

/// Physical shipment moving along a supply line (can be protected or stolen).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Delivery {
    pub id: u64,
    pub from_enterprise: u64,
    pub to_enterprise: u64,
    pub from_faction: String,
    pub to_faction: String,
    pub item: String,
    pub qty: u32,
    pub escort_strength: f32,
    pub days_left: u32,
    pub status: DeliveryStatus,
}

/// Summary of one simulated economic day across human and alien enterprises.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EconomyReport {
    pub day: u32,
    pub units_produced: u32,
    pub units_consumed: u32,
    pub ad_revenue_to_network: u32,
    pub deliveries_completed: u32,
    pub avg_alien_unrest: f32,
    pub avg_human_unrest: f32,
}

/// The unified DRY economy world running human bunkers and alien society alike.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EconomyWorld {
    pub day: u32,
    pub next_id: u64,
    pub enterprises: BTreeMap<u64, Enterprise>,
    pub deliveries: Vec<Delivery>,
    /// Total ad revenue collected by the alien TV company from alien businesses.
    pub network_ad_treasury: u32,
    /// Stolen goods held by raiding factions awaiting transfer.
    pub raided_loot: BTreeMap<String, BTreeMap<String, u32>>,
}

impl EconomyWorld {
    fn alloc_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    pub fn add_enterprise(&mut self, mut ent: Enterprise) -> u64 {
        let id = self.alloc_id();
        ent.id = id;
        self.enterprises.insert(id, ent);
        id
    }

    /// Dispatch a real shipment from `from_id` to `to_id`, removing stock at origin.
    pub fn dispatch_delivery(
        &mut self,
        from_id: u64,
        to_id: u64,
        item: &str,
        qty: u32,
        escort_strength: f32,
        days: u32,
    ) -> Result<u64, String> {
        let from_faction = {
            let from = self.enterprises.get_mut(&from_id).ok_or_else(|| "origin enterprise missing".to_string())?;
            if from.stock_of(item) < qty {
                return Err(format!("insufficient stock of {item}"));
            }
            if let Some(s) = from.stockpile.get_mut(item) {
                *s -= qty;
            }
            from.owner_faction.clone()
        };
        let to_faction = self
            .enterprises
            .get(&to_id)
            .ok_or_else(|| "destination enterprise missing".to_string())?
            .owner_faction
            .clone();
        let id = self.alloc_id();
        self.deliveries.push(Delivery {
            id,
            from_enterprise: from_id,
            to_enterprise: to_id,
            from_faction,
            to_faction,
            item: item.to_string(),
            qty,
            escort_strength,
            days_left: days.max(1),
            status: DeliveryStatus::InTransit,
        });
        Ok(id)
    }

    /// Intercept and attempt to steal an in-transit delivery (Economy 2).
    pub fn intercept_delivery(&mut self, delivery_id: u64, raider: &str, raider_strength: f32) -> Result<bool, String> {
        let Some(d) = self.deliveries.iter_mut().find(|d| d.id == delivery_id) else {
            return Err("delivery not found".to_string());
        };
        if d.status != DeliveryStatus::InTransit {
            return Err("delivery is no longer in transit".to_string());
        }
        if raider_strength > d.escort_strength {
            d.status = DeliveryStatus::Stolen { by: raider.to_string() };
            *self
                .raided_loot
                .entry(raider.to_string())
                .or_default()
                .entry(d.item.clone())
                .or_default() += d.qty;
            Ok(true)
        } else {
            d.escort_strength = (d.escort_strength - raider_strength * 0.4).max(1.0);
            Ok(false)
        }
    }

    /// Sabotage an alien sponsor business (e.g., cutting its ad spend and active status).
    pub fn disrupt_enterprise(&mut self, enterprise_id: u64) -> bool {
        let Some(e) = self.enterprises.get_mut(&enterprise_id) else {
            return false;
        };
        e.active = false;
        e.ad_spend_per_day = 0;
        for w in &mut e.workers {
            w.unrest = (w.unrest + 0.35).min(1.0);
        }
        true
    }

    /// Advance one economic day across all human and alien enterprises, jobs,
    /// consumer demand, paid commercials, and in-transit deliveries.
    pub fn step_day(&mut self) -> EconomyReport {
        self.day += 1;
        let mut rep = EconomyReport { day: self.day, ..Default::default() };

        // 1. Advance in-transit deliveries into destination stockpiles.
        for d in &mut self.deliveries {
            if d.status != DeliveryStatus::InTransit {
                continue;
            }
            d.days_left = d.days_left.saturating_sub(1);
            if d.days_left == 0 {
                d.status = DeliveryStatus::Delivered;
                if let Some(dest) = self.enterprises.get_mut(&d.to_enterprise) {
                    dest.add_stock(&d.item, d.qty);
                }
                rep.deliveries_completed += 1;
            }
        }

        // 2. Run production chains, pay wages, and collect alien TV commercial ad spend.
        let mut demand: Vec<(String, u32)> = Vec::new();
        for ent in self.enterprises.values_mut() {
            rep.units_produced += ent.run_production();
            if ent.active && ent.ad_spend_per_day > 0 && ent.treasury >= ent.ad_spend_per_day {
                ent.treasury -= ent.ad_spend_per_day;
                self.network_ad_treasury += ent.ad_spend_per_day;
                rep.ad_revenue_to_network += ent.ad_spend_per_day;
            }
            for w in &mut ent.workers {
                if ent.active && ent.treasury >= w.wage_per_day {
                    ent.treasury -= w.wage_per_day;
                    w.savings += w.wage_per_day;
                    w.unrest = (w.unrest - 0.05).max(0.0);
                } else {
                    w.unrest = (w.unrest + 0.2).min(1.0);
                }
                if w.savings >= 5 {
                    demand.push((w.wants_good.clone(), 1));
                }
            }
        }

        // 3. Consumer demand: NPCs buy goods from matching active enterprises.
        for (wanted, qty) in demand {
            if let Some(seller) = self.enterprises.values_mut().find(|e| e.active && e.stock_of(&wanted) >= qty) {
                if let Some(slot) = seller.stockpile.get_mut(&wanted) {
                    *slot -= qty;
                }
                seller.treasury += seller.unit_price * qty;
                rep.units_consumed += qty;
            }
        }

        // 4. Measure average worker unrest in alien vs. human enterprises.
        let (mut a_sum, mut a_cnt, mut h_sum, mut h_cnt) = (0.0f32, 0usize, 0.0f32, 0usize);
        for ent in self.enterprises.values() {
            for w in &ent.workers {
                if ent.is_alien {
                    a_sum += w.unrest;
                    a_cnt += 1;
                } else {
                    h_sum += w.unrest;
                    h_cnt += 1;
                }
            }
        }
        rep.avg_alien_unrest = if a_cnt > 0 { a_sum / a_cnt as f32 } else { 0.0 };
        rep.avg_human_unrest = if h_cnt > 0 { h_sum / h_cnt as f32 } else { 0.0 };
        rep
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_dry_engine_runs_human_bunkers_alien_commercials_and_delivery_theft() {
        let mut econ = EconomyWorld::default();

        // Human bunker forge producing ammo from sulfur
        let forge_id = econ.add_enterprise(Enterprise {
            id: 0,
            name: "East Bunker Forge".into(),
            owner_faction: "bunker_east".into(),
            is_alien: false,
            recipes: vec![ChainRecipe {
                name: "press ammo".into(),
                inputs: vec![("sulfur".into(), 2)],
                output: ("ammo".into(), 4),
            }],
            stockpile: [("sulfur".into(), 6)].into_iter().collect(),
            treasury: 100,
            workers: vec![NpcWorker {
                id: 1,
                name: "Mina".into(),
                role: JobRole::Crafter,
                wage_per_day: 10,
                savings: 20,
                unrest: 0.0,
                wants_good: "ammo".into(),
            }],
            ad_spend_per_day: 0,
            unit_price: 8,
            active: true,
        });

        // Alien sponsor factory producing neural snacks & buying TV commercials
        let alien_corp = econ.add_enterprise(Enterprise {
            id: 0,
            name: "Vorkex Neural Snacks".into(),
            owner_faction: "alien_network".into(),
            is_alien: true,
            recipes: vec![ChainRecipe {
                name: "synth snacks".into(),
                inputs: vec![("broadcast crystal".into(), 1)],
                output: ("neural snacks".into(), 3),
            }],
            stockpile: [("broadcast crystal".into(), 5)].into_iter().collect(),
            treasury: 500,
            workers: vec![
                NpcWorker {
                    id: 2,
                    name: "Zor_ad".into(),
                    role: JobRole::AdMaker,
                    wage_per_day: 25,
                    savings: 50,
                    unrest: 0.0,
                    wants_good: "neural snacks".into(),
                },
                NpcWorker {
                    id: 3,
                    name: "Krix_exec".into(),
                    role: JobRole::EliteOwner,
                    wage_per_day: 60,
                    savings: 400,
                    unrest: 0.0,
                    wants_good: "neural snacks".into(),
                },
            ],
            ad_spend_per_day: 40,
            unit_price: 15,
            active: true,
        });

        let day1 = econ.step_day();
        assert!(day1.units_produced >= 7, "both human and alien chains produced");
        assert!(day1.units_consumed >= 2, "NPC workers bought goods");
        assert_eq!(day1.ad_revenue_to_network, 40, "alien business funded TV network");

        // Dispatch a shipment from alien_corp to forge_id, then steal it mid-route!
        let del_id = econ.dispatch_delivery(alien_corp, forge_id, "neural snacks", 1, 20.0, 2).unwrap();
        assert!(econ.intercept_delivery(del_id, "player", 50.0).unwrap());
        assert_eq!(econ.raided_loot["player"]["neural snacks"], 1);

        // Disrupting the alien sponsor crashes ad revenue and raises alien worker unrest
        assert!(econ.disrupt_enterprise(alien_corp));
        let day2 = econ.step_day();
        assert_eq!(day2.ad_revenue_to_network, 0);
        assert!(day2.avg_alien_unrest > 0.3);
    }
}
