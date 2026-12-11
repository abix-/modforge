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
    /// Alien stock market fields (todo Alien Power 1): share price & ownership map (faction -> shares out of 1000).
    #[serde(default = "default_share_price")]
    pub share_price: f32,
    #[serde(default)]
    pub shares_held: BTreeMap<String, u32>,
    /// Guild-2-style workshop/enterprise tier (1..=5), scaling production output.
    #[serde(default = "default_enterprise_level")]
    pub level: u32,
}

fn default_enterprise_level() -> u32 {
    1
}

fn default_share_price() -> f32 {
    10.0
}

impl Enterprise {
    pub fn add_stock(&mut self, item: &str, qty: u32) {
        *self.stockpile.entry(item.to_string()).or_default() += qty;
    }

    pub fn stock_of(&self, item: &str) -> u32 {
        self.stockpile.get(item).copied().unwrap_or(0)
    }

    /// Hire a new named worker/apprentice into this enterprise (Guild 2 style).
    pub fn hire_worker(&mut self, name: impl Into<String>, role: JobRole, wage_per_day: u32) -> u64 {
        let id = self.workers.len() as u64 + 1;
        self.workers.push(NpcWorker {
            id,
            name: name.into(),
            role,
            wage_per_day,
            savings: 20,
            unrest: 0.0,
            wants_good: "food".to_string(),
        });
        id
    }

    /// Upgrade this workshop/enterprise level (1..=5) from its treasury.
    pub fn upgrade_level(&mut self) -> bool {
        let cost = self.level.max(1) * 150;
        if self.level >= 5 || self.treasury < cost {
            return false;
        }
        self.treasury -= cost;
        self.level = self.level.max(1) + 1;
        true
    }

    /// Run one cycle of every recipe whose inputs are currently in stock.
    pub fn run_production(&mut self) -> u32 {
        if !self.active || self.workers.is_empty() {
            return 0;
        }
        let mult = self.level.max(1);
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
                let out_qty = r.output.1 * mult;
                self.add_stock(&r.output.0, out_qty);
                produced_total += out_qty;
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

/// Kind of rob-able target in the living MUD / GTA sandbox (GTA 1):
/// one DRY structure covers ATMs, shop registers, bunker/bank vaults, alien
/// credit terminals, and mugging any living person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RobKind {
    Atm,
    ShopRegister,
    BunkerVault,
    AlienTerminal,
    Person,
}

/// Dynamic supply-and-demand price tracker for any good in the shared economy.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MarketBoard {
    pub prices: BTreeMap<String, f32>,
    pub daily_supply: BTreeMap<String, u32>,
    pub daily_demand: BTreeMap<String, u32>,
}

impl MarketBoard {
    pub fn price_of(&self, good: &str) -> f32 {
        self.prices.get(good).copied().unwrap_or(10.0)
    }

    pub fn record_supply(&mut self, good: &str, qty: u32) {
        *self.daily_supply.entry(good.to_string()).or_default() += qty;
    }

    pub fn record_demand(&mut self, good: &str, qty: u32) {
        *self.daily_demand.entry(good.to_string()).or_default() += qty;
    }

    /// Recompute market prices from supply vs demand (shortages spike prices).
    pub fn step_prices(&mut self) {
        let mut keys = std::collections::BTreeSet::new();
        keys.extend(self.daily_supply.keys().cloned());
        keys.extend(self.daily_demand.keys().cloned());
        for k in keys {
            let sup = self.daily_supply.remove(&k).unwrap_or(0) as f32;
            let dem = self.daily_demand.remove(&k).unwrap_or(0) as f32;
            let cur = self.price_of(&k);
            let ratio = ((dem + 1.0) / (sup + 1.0)).clamp(0.5, 2.0);
            let next = (cur * (0.75 + 0.25 * ratio)).clamp(2.0, 500.0);
            self.prices.insert(k, next);
        }
    }
}

/// Underground fence network for selling stolen/contraband goods (GTA / Guild 2).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FenceNetwork {
    pub cut_fraction: f32,
    pub total_fenced_credits: u32,
}

impl FenceNetwork {
    /// Fence stolen goods; pays a contraband premium if `contraband_outlawed` is true.
    pub fn fence_goods(&mut self, base_value: u32, contraband_outlawed: bool) -> u32 {
        let cut = if self.cut_fraction <= 0.0 { 0.3 } else { self.cut_fraction.clamp(0.05, 0.7) };
        let mult = if contraband_outlawed { 1.45 } else { 1.0 };
        let payout = ((base_value as f32) * (1.0 - cut) * mult).round() as u32;
        self.total_fenced_credits += payout;
        payout
    }
}

/// Active credit loan between two factions/banks (default triggers foreclosure/bounty).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Loan {
    pub id: u64,
    pub lender: String,
    pub borrower: String,
    pub balance: u32,
    pub daily_interest: f32,
    pub days_remaining: u32,
    pub defaulted: bool,
}

/// Universal rob-able target (ATM, register, vault, alien terminal, or actor pocket)
/// obeying ONE DRY lock/tool/alarm/evidence path for both players and NPCs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RobTarget {
    pub id: u64,
    pub name: String,
    pub kind: RobKind,
    pub society: String,
    pub owner_faction: Option<String>,
    pub victim_species: String,
    /// 0 = unlocked, 1 = pocket/register, 2 = ATM/safe, 3 = bank/alien vault.
    pub lock_level: u32,
    pub credits: u32,
    pub alarmed: bool,
}

/// Outcome of attempting to crack/rob a `RobTarget`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RobOutcome {
    pub succeeded: bool,
    pub stolen_credits: u32,
    pub alarm_triggered: bool,
    pub evidence_filed: bool,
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

/// Any ownable house, apartment, or building in the human or alien world (Economy 3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Property {
    pub id: u64,
    pub name: String,
    pub is_alien_world: bool,
    pub owner_faction: String,
    pub tenant_name: Option<String>,
    pub sale_price: u32,
    pub rent_per_day: u32,
}

/// Kind of open contract any faction (human or alien) can post or accept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContractKind {
    EscortDelivery,
    SabotageEnterprise,
    RaidBunker,
    DeliverGoods,
    ElectionCampaign,
}

/// A live contract posted on the shared human/alien market.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contract {
    pub id: u64,
    pub issuer: String,
    pub target: String,
    pub kind: ContractKind,
    pub reward_credits: u32,
    pub claimed_by: Option<String>,
    pub completed: bool,
}

/// The unified DRY economy world running human bunkers and alien society alike.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EconomyWorld {
    pub day: u32,
    pub next_id: u64,
    pub enterprises: BTreeMap<u64, Enterprise>,
    pub deliveries: Vec<Delivery>,
    /// Ownable properties (human houses, alien residences, apartments) with rent & eviction.
    #[serde(default)]
    pub properties: BTreeMap<u64, Property>,
    /// Open contracts posted by human bunkers, rival alien networks, or elites.
    #[serde(default)]
    pub contracts: Vec<Contract>,
    /// Total ad revenue collected by the alien TV company from alien businesses.
    pub network_ad_treasury: u32,
    /// Stolen goods held by raiding factions awaiting transfer.
    pub raided_loot: BTreeMap<String, BTreeMap<String, u32>>,
    /// Liquid credits held by each faction for stock market & property trading.
    #[serde(default)]
    pub faction_credits: BTreeMap<String, u32>,
    /// Universal rob-able targets (ATMs, registers, vaults, alien terminals, people; GTA 1).
    #[serde(default)]
    pub rob_targets: Vec<RobTarget>,
    /// Dynamic supply/demand prices across all goods (Block B).
    #[serde(default)]
    pub market: MarketBoard,
    /// Underground fence network for stolen & contraband goods (Block B).
    #[serde(default)]
    pub fence: FenceNetwork,
    /// Active faction/bank loans & debts (Block B).
    #[serde(default)]
    pub loans: Vec<Loan>,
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

    pub fn add_property(&mut self, mut prop: Property) -> u64 {
        let id = self.alloc_id();
        prop.id = id;
        self.properties.insert(id, prop);
        id
    }

    /// Universal DRY robbery / ATM / vault cracking / mugging verb (GTA 1):
    /// works identically for players AND criminal NPCs against any human or alien target.
    pub fn attempt_robbery(
        &mut self,
        target_id: u64,
        robber_faction: &str,
        skill_or_tool_level: u32,
        witnessed: bool,
        factions: &mut crate::faction::FactionWorld,
    ) -> Option<RobOutcome> {
        let idx = self.rob_targets.iter().position(|t| t.id == target_id)?;
        let (lock_level, credits, alarmed, society, owner, species) = {
            let t = &self.rob_targets[idx];
            (
                t.lock_level,
                t.credits,
                t.alarmed,
                t.society.clone(),
                t.owner_faction.clone(),
                t.victim_species.clone(),
            )
        };
        let succeeded = skill_or_tool_level >= lock_level && credits > 0;
        let stolen = if succeeded {
            let take = credits;
            self.rob_targets[idx].credits = 0;
            *self.faction_credits.entry(robber_faction.to_string()).or_default() += take;
            take
        } else {
            0
        };
        let alarm_triggered = alarmed || witnessed;
        let mut evidence_filed = false;
        if alarm_triggered {
            let _ = factions.enforce_law_for_victim(
                &society,
                robber_faction,
                &species,
                owner.as_deref(),
                crate::faction::LawKind::NoTheft,
            );
            if witnessed
                && let Some(gov) = factions.governments.get_mut(&society)
            {
                gov.file_evidence(
                    owner.as_deref().unwrap_or(&society),
                    robber_faction,
                    crate::faction::LawKind::NoTheft,
                    if succeeded { 1.1 } else { 0.5 },
                    false,
                );
                evidence_filed = true;
            }
        }
        Some(RobOutcome {
            succeeded,
            stolen_credits: stolen,
            alarm_triggered,
            evidence_filed,
        })
    }

    /// Issue a loan from `lender` to `borrower` at `daily_interest` over `days`.
    pub fn issue_loan(&mut self, lender: &str, borrower: &str, principal: u32, daily_interest: f32, days: u32) -> Option<u64> {
        let lender_bal = self.faction_credits.entry(lender.to_string()).or_default();
        if *lender_bal < principal {
            return None;
        }
        *lender_bal -= principal;
        *self.faction_credits.entry(borrower.to_string()).or_default() += principal;
        let id = self.alloc_id();
        self.loans.push(Loan {
            id,
            lender: lender.to_string(),
            borrower: borrower.to_string(),
            balance: principal,
            daily_interest: daily_interest.clamp(0.0, 0.5),
            days_remaining: days.max(1),
            defaulted: false,
        });
        Some(id)
    }

    /// Accrue interest on active loans; overdue loans default and trigger enforcement.
    pub fn step_loans(&mut self, factions: &mut crate::faction::FactionWorld) -> Vec<u64> {
        let mut defaulted_ids = Vec::new();
        for loan in &mut self.loans {
            if loan.balance == 0 || loan.defaulted {
                continue;
            }
            loan.balance = ((loan.balance as f32) * (1.0 + loan.daily_interest)).ceil() as u32;
            if loan.days_remaining > 0 {
                loan.days_remaining -= 1;
            }
            if loan.days_remaining == 0 && loan.balance > 0 {
                loan.defaulted = true;
                defaulted_ids.push(loan.id);
                let _ = factions.enforce_law(&loan.lender, &loan.borrower, crate::faction::LawKind::PayRent);
            }
        }
        defaulted_ids
    }

    /// Post a new contract (escort, sabotage, raid, delivery, campaign) on the market.
    pub fn post_contract(&mut self, issuer: &str, target: &str, kind: ContractKind, reward_credits: u32) -> u64 {
        let id = self.alloc_id();
        self.contracts.push(Contract {
            id,
            issuer: issuer.to_string(),
            target: target.to_string(),
            kind,
            reward_credits,
            claimed_by: None,
            completed: false,
        });
        id
    }

    /// Claim and complete a contract, paying `reward_credits` into `contractor`'s balance.
    pub fn complete_contract(&mut self, contract_id: u64, contractor: &str) -> Result<u32, String> {
        let Some(c) = self.contracts.iter_mut().find(|c| c.id == contract_id) else {
            return Err("contract not found".to_string());
        };
        if c.completed {
            return Err("contract already completed".to_string());
        }
        c.claimed_by = Some(contractor.to_string());
        c.completed = true;
        let reward = c.reward_credits;
        *self.faction_credits.entry(contractor.to_string()).or_default() += reward;
        Ok(reward)
    }

    /// Buy any human or alien property at `sale_price` (Economy 3).
    pub fn buy_property(&mut self, buyer: &str, property_id: u64) -> Result<(), String> {
        let price = self
            .properties
            .get(&property_id)
            .ok_or_else(|| "property not found".to_string())?
            .sale_price;
        let bal = self.faction_credits.entry(buyer.to_string()).or_default();
        if *bal < price {
            return Err(format!("need {price} credits, have {bal}"));
        }
        *bal -= price;
        if let Some(p) = self.properties.get_mut(&property_id) {
            p.owner_faction = buyer.to_string();
        }
        Ok(())
    }

    /// Set daily rent on a property owned by `owner`.
    pub fn set_rent(&mut self, owner: &str, property_id: u64, rent: u32) -> Result<(), String> {
        let Some(p) = self.properties.get_mut(&property_id) else {
            return Err("property not found".to_string());
        };
        if p.owner_faction != owner {
            return Err("not the owner".to_string());
        }
        p.rent_per_day = rent;
        Ok(())
    }

    /// Evict the current tenant from a property owned by `owner` (or move someone else in).
    pub fn evict_tenant(&mut self, owner: &str, property_id: u64, replacement: Option<String>) -> Result<Option<String>, String> {
        let Some(p) = self.properties.get_mut(&property_id) else {
            return Err("property not found".to_string());
        };
        if p.owner_faction != owner {
            return Err("not the owner".to_string());
        }
        Ok(std::mem::replace(&mut p.tenant_name, replacement))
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
        // Sabotage crashes share price (enabling cheap hostile takeover!).
        e.share_price = (e.share_price * 0.45).max(1.0);
        for w in &mut e.workers {
            w.unrest = (w.unrest + 0.35).min(1.0);
        }
        true
    }

    /// Buy `shares` (out of 1000 total) in `enterprise_id` on the alien stock market.
    /// Exceeding 500 shares (>50%) triggers a hostile takeover transferring `owner_faction`!
    pub fn buy_shares(&mut self, buyer: &str, enterprise_id: u64, shares: u32) -> Result<bool, String> {
        if shares == 0 {
            return Err("must buy at least 1 share".to_string());
        }
        let price = self
            .enterprises
            .get(&enterprise_id)
            .ok_or_else(|| "enterprise not found".to_string())?
            .share_price;
        let cost = (price * shares as f32).ceil() as u32;
        let bal = self.faction_credits.entry(buyer.to_string()).or_default();
        if *bal < cost {
            return Err(format!("need {cost} credits, have {bal}"));
        }
        *bal -= cost;
        let ent = self
            .enterprises
            .get_mut(&enterprise_id)
            .ok_or_else(|| "enterprise not found".to_string())?;
        let held = ent.shares_held.entry(buyer.to_string()).or_default();
        *held = (*held + shares).min(1000);
        // Buying pressure nudges share price up.
        ent.share_price *= 1.0 + (shares as f32 / 2000.0);
        if *held > 500 && ent.owner_faction != buyer {
            ent.owner_faction = buyer.to_string();
            return Ok(true); // Hostile takeover!
        }
        Ok(false)
    }

    /// Sell `shares` back to the market at current `share_price`.
    pub fn sell_shares(&mut self, seller: &str, enterprise_id: u64, shares: u32) -> Result<u32, String> {
        let ent = self.enterprises.get_mut(&enterprise_id).ok_or_else(|| "enterprise not found".to_string())?;
        let held = ent.shares_held.entry(seller.to_string()).or_default();
        if *held < shares {
            return Err("not enough shares held".to_string());
        }
        *held -= shares;
        let proceeds = (ent.share_price * shares as f32).floor() as u32;
        ent.share_price = (ent.share_price * (1.0 - shares as f32 / 2500.0)).max(1.0);
        *self.faction_credits.entry(seller.to_string()).or_default() += proceeds;
        Ok(proceeds)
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

        // 3.5. Collect daily rent on all occupied properties into their owners' credits.
        for prop in self.properties.values() {
            if prop.tenant_name.is_some() && prop.rent_per_day > 0 {
                *self.faction_credits.entry(prop.owner_faction.clone()).or_default() += prop.rent_per_day;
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
            share_price: 10.0,
            shares_held: BTreeMap::new(),
            level: 1,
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
            share_price: 20.0,
            shares_held: BTreeMap::new(),
            level: 1,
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

        // Sabotage crashed share_price -> player buys >50% equity for a hostile takeover!
        econ.faction_credits.insert("player".into(), 20_000);
        let takeover = econ.buy_shares("player", alien_corp, 501).unwrap();
        assert!(takeover, "owning >50% shares transfers corporate control");
        assert_eq!(econ.enterprises[&alien_corp].owner_faction, "player");

        // Property ownership, rent collection, and eviction (Economy 3)
        let prop_id = econ.add_property(Property {
            id: 0,
            name: "Spire Penthouse #4".into(),
            is_alien_world: true,
            owner_faction: "alien_network".into(),
            tenant_name: Some("Zor_ad".into()),
            sale_price: 500,
            rent_per_day: 25,
        });
        econ.buy_property("player", prop_id).unwrap();
        econ.set_rent("player", prop_id, 60).unwrap();
        let before = econ.faction_credits["player"];
        econ.step_day();
        assert_eq!(econ.faction_credits["player"], before + 60);
        let evicted = econ.evict_tenant("player", prop_id, Some("Mina (Bunker Utopia)".into())).unwrap();
        assert_eq!(evicted.as_deref(), Some("Zor_ad"));

        // Shared contract market (e.g., rival alien network hiring player to sabotage)
        let cid = econ.post_contract("FringeFeed", "Alien Sponsor Snacks", ContractKind::SabotageEnterprise, 750);
        let paid = econ.complete_contract(cid, "player").unwrap();
        assert_eq!(paid, 750);

        // Guild 2 workshop hiring & upgrading
        let ent = econ.enterprises.get_mut(&forge_id).unwrap();
        let wid = ent.hire_worker("Apprentice Hal", JobRole::Crafter, 12);
        assert!(wid >= 2);
        ent.treasury = 400;
        assert!(ent.upgrade_level());
        assert_eq!(ent.level, 2);

        // GTA 1: one DRY robbery path for ATMs, alien terminals, and mugging
        econ.rob_targets.push(RobTarget {
            id: 1,
            name: "Main Street ATM".into(),
            kind: RobKind::Atm,
            society: "town".into(),
            owner_faction: Some("settlers".into()),
            victim_species: "human".into(),
            lock_level: 2,
            credits: 400,
            alarmed: true,
        });
        let mut fw = crate::faction::FactionWorld::default();
        let fail = econ.attempt_robbery(1, "player", 1, false, &mut fw).unwrap();
        assert!(!fail.succeeded && fail.alarm_triggered);
        let ok = econ.attempt_robbery(1, "player", 2, true, &mut fw).unwrap();
        assert!(ok.succeeded && ok.stolen_credits == 400 && ok.evidence_filed);
        assert!(!fw.governments["town"].docket.is_empty(), "witnessed robbery files trial evidence");
    }

    #[test]
    fn conserved_town_stock_depletes_regenerates_and_never_mints_cash() {
        let mut stock = ConservedTownStock::default();
        assert!(stock.take_stock("gun_locker", 2));
        assert_eq!(stock.stock_of("gun_locker"), 4);
        assert!(!stock.take_stock("gun_locker", 99));
        stock.add_stock("gun_locker", 3);
        assert_eq!(stock.stock_of("gun_locker"), 7);

        let got = stock.harvest_pool("river_fish", 5);
        assert_eq!(got, 5);
        let pool_after = stock.pool_of("river_fish");
        stock.regen_pools_day();
        assert!(stock.pool_of("river_fish") >= pool_after);

        let paid = stock.transfer_from_treasury("post_office", 250);
        assert_eq!(paid, 250);
        let drained = stock.transfer_from_treasury("post_office", 99_999);
        assert_eq!(drained, 550);
        assert_eq!(stock.transfer_from_treasury("post_office", 10), 0);
    }
}

/// Conserved town shop inventories, depleting/regenerating resource pools, and
/// civic treasuries (`Deep Sim 1`. Zero magic-item/free-money ATMs).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConservedTownStock {
    pub shop_stock: BTreeMap<String, u32>,
    pub node_pools: BTreeMap<String, (u32, u32)>,
    pub shop_treasury: BTreeMap<String, i64>,
}

impl Default for ConservedTownStock {
    fn default() -> Self {
        let mut shop_stock = BTreeMap::new();
        for (k, v) in [
            ("gun_locker", 6u32),
            ("med_cabinet", 10),
            ("lumber_rack", 18),
            ("gas_pump_liters", 160),
            ("flea_market", 12),
            ("bakery_bread", 8),
            ("pizza_pies", 6),
            ("butcher_cuts", 8),
            ("foundry_ingots", 6),
        ] {
            shop_stock.insert(k.to_string(), v);
        }
        let mut node_pools = BTreeMap::new();
        for (k, cur, max) in [
            ("garden_beds", 10u32, 12u32),
            ("river_fish", 16, 20),
            ("salvage_yard", 14, 16),
            ("car_wrecks", 6, 8),
            ("town_well_liters", 240, 300),
            ("fire_engine_liters", 180, 200),
        ] {
            node_pools.insert(k.to_string(), (cur, max));
        }
        let mut shop_treasury = BTreeMap::new();
        for (k, v) in [
            ("town_civic", 4000i64),
            ("tavern", 600),
            ("market", 900),
            ("post_office", 800),
            ("hardware", 1200),
        ] {
            shop_treasury.insert(k.to_string(), v);
        }
        Self {
            shop_stock,
            node_pools,
            shop_treasury,
        }
    }
}

impl ConservedTownStock {
    pub fn stock_of(&self, shop: &str) -> u32 {
        self.shop_stock.get(shop).copied().unwrap_or(0)
    }

    pub fn take_stock(&mut self, shop: &str, qty: u32) -> bool {
        let Some(cur) = self.shop_stock.get_mut(shop) else {
            return false;
        };
        if *cur < qty {
            return false;
        }
        *cur -= qty;
        true
    }

    pub fn add_stock(&mut self, shop: &str, qty: u32) {
        *self.shop_stock.entry(shop.to_string()).or_default() += qty;
    }

    pub fn pool_of(&self, pool: &str) -> u32 {
        self.node_pools.get(pool).map_or(0, |(c, _)| *c)
    }

    pub fn harvest_pool(&mut self, pool: &str, qty: u32) -> u32 {
        let Some((cur, _)) = self.node_pools.get_mut(pool) else {
            return 0;
        };
        let taken = (*cur).min(qty);
        *cur -= taken;
        taken
    }

    pub fn regen_pools_day(&mut self) {
        for (cur, max) in self.node_pools.values_mut() {
            let step = (*max / 4).max(1);
            *cur = (*cur + step).min(*max);
        }
    }

    /// Conserved treasury payout: never mints cash above what the treasury actually holds.
    pub fn transfer_from_treasury(&mut self, treasury: &str, amount: i64) -> i64 {
        if amount <= 0 {
            return 0;
        }
        let Some(bal) = self.shop_treasury.get_mut(treasury) else {
            return 0;
        };
        let paid = (*bal).max(0).min(amount);
        *bal -= paid;
        paid
    }

    pub fn deposit_treasury(&mut self, treasury: &str, amount: i64) {
        if amount > 0 {
            *self.shop_treasury.entry(treasury.to_string()).or_default() += amount;
        }
    }
}
