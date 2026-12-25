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

/// Resolve personal wallets before faction balances. A missing resident
/// account must never fall back to a second balance with the same name.
pub(crate) struct Accounts<'a> {
    pub ledger: &'a mut crate::npc_finances::NpcFinanceLedger,
    pub banks: &'a mut crate::banking::BankingSystem,
    pub credits: &'a mut BTreeMap<String, u32>,
    pub household: Option<(&'a str, u64)>,
    pub tills: &'a mut BTreeMap<String, i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaymentFailure {
    InsufficientFunds,
    Unresolved,
}

pub(crate) fn resident_id(name: &str) -> Option<u64> {
    let digits = name.strip_prefix("resident_")?;
    if digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

impl Accounts<'_> {
    pub(crate) fn actor(&self, name: &str) -> Option<u64> {
        self.ledger.owner(name, self.household)
    }

    fn till(name: &str) -> Option<&str> {
        if name == "Main St Hardware" {
            Some("hardware")
        } else {
            name.strip_prefix("till:")
        }
    }

    pub(crate) fn balance(&self, name: &str) -> Option<i64> {
        if let Some(id) = self.actor(name) {
            return Some(self.ledger.account(id)?.cash);
        }
        // A missing payee must not silently become a new faction. Standalone
        // faction economies may use "player" when no personal ledger exists.
        if name.starts_with("resident_")
            || name.starts_with("citizen:")
            || name.starts_with("archived:")
            || self.household.is_some_and(|(key, _)| key == name)
            || (name == "player"
                && (self.household.is_some()
                    || self.ledger.accounts.values().any(|a| a.player_controlled)))
        {
            return None;
        }
        if let Some(key) = Self::till(name) {
            return self.tills.get(key).copied();
        }
        Some(i64::from(
            self.banks
                .branches
                .get(name)
                .map(|b| b.vault_cash)
                .or_else(|| self.credits.get(name).copied())
                .unwrap_or(0),
        ))
    }

    fn set(&mut self, name: &str, balance: i64) {
        if let Some(id) = self.actor(name) {
            self.ledger
                .accounts
                .get_mut(&id)
                .expect("checked account")
                .cash = balance;
        } else if let Some(key) = Self::till(name) {
            self.tills.insert(key.into(), balance);
        } else if let Some(bank) = self.banks.branches.get_mut(name) {
            bank.vault_cash = balance as u32;
        } else {
            self.credits.insert(name.to_owned(), balance as u32);
        }
    }

    pub(crate) fn pay(&mut self, from: &str, to: &str, amount: i64) -> bool {
        self.settle(from, to, amount).is_ok()
    }

    /// A missing account or a full destination is not a missed payment.
    pub(crate) fn settle(
        &mut self,
        from: &str,
        to: &str,
        amount: i64,
    ) -> Result<(), PaymentFailure> {
        use PaymentFailure::{InsufficientFunds, Unresolved};
        if from.is_empty()
            || to.is_empty()
            || amount <= 0
            || from == to
            || Self::till(from).is_some_and(|key| Self::till(to) == Some(key))
            || self
                .actor(from)
                .is_some_and(|id| self.actor(to) == Some(id))
        {
            return Err(Unresolved);
        }
        let debit = self
            .balance(from)
            .and_then(|v| v.checked_sub(amount))
            .ok_or(Unresolved)?;
        let credit = self
            .balance(to)
            .and_then(|v| v.checked_add(amount))
            .ok_or(Unresolved)?;
        if Self::till(to).is_none() && self.actor(to).is_none() && u32::try_from(credit).is_err() {
            return Err(Unresolved);
        }
        if debit < 0 {
            return Err(InsufficientFunds);
        }
        self.set(from, debit);
        self.set(to, credit);
        Ok(())
    }
}

/// Stage both sides before changing a balance or releasing any goods.
fn balances(from: u32, to: u32, amount: u32) -> Option<(u32, u32)> {
    Some((from.checked_sub(amount)?, to.checked_add(amount)?))
}

pub(crate) fn transfer(
    credits: &mut BTreeMap<String, u32>,
    from: &str,
    to: &str,
    amount: u32,
) -> bool {
    if from == to || from.is_empty() || to.is_empty() || amount == 0 {
        return false;
    }
    let Some(mut cash) = credits.get(from).copied() else {
        return false;
    };
    if !pay_from(credits, &mut cash, to, amount) {
        return false;
    }
    *credits.get_mut(from).expect("validated payer") = cash;
    true
}

pub(crate) fn pay_from(
    credits: &mut BTreeMap<String, u32>,
    from: &mut u32,
    to: &str,
    amount: u32,
) -> bool {
    if amount == 0 || to.is_empty() {
        return false;
    }
    let Some((left, next)) = balances(*from, credits.get(to).copied().unwrap_or(0), amount) else {
        return false;
    };
    credits.insert(to.to_owned(), next);
    *from = left;
    true
}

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
    pub fn hire_worker(
        &mut self,
        name: impl Into<String>,
        role: JobRole,
        wage_per_day: u32,
    ) -> u64 {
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
        self.prices.get(good).copied().unwrap_or(Self::BASE_PRICE)
    }

    const BASE_PRICE: f32 = 10.0;

    /// Adjust only the commodity portion of the bill. Leave labor and
    /// other ingredients at the posted rate.
    pub fn price_with_input(&self, base: i64, good: &str, units: u32) -> i64 {
        let delta = (self.price_of(good) - Self::BASE_PRICE) * units as f32;
        base.saturating_add(delta.round() as i64).max(1)
    }

    pub fn record_supply(&mut self, good: &str, qty: u32) {
        *self.daily_supply.entry(good.to_string()).or_default() += qty;
    }

    pub fn record_demand(&mut self, good: &str, qty: u32) {
        let demand = self.daily_demand.entry(good.to_string()).or_default();
        *demand = demand.saturating_add(qty);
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
        let cut = if self.cut_fraction <= 0.0 {
            0.3
        } else {
            self.cut_fraction.clamp(0.05, 0.7)
        };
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
            *self
                .faction_credits
                .entry(robber_faction.to_string())
                .or_default() += take;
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
            if witnessed && let Some(gov) = factions.governments.get_mut(&society) {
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
    pub fn issue_loan(
        &mut self,
        lender: &str,
        borrower: &str,
        principal: u32,
        daily_interest: f32,
        days: u32,
    ) -> Option<u64> {
        if !transfer(&mut self.faction_credits, lender, borrower, principal) {
            return None;
        }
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
                let _ = factions.enforce_law(
                    &loan.lender,
                    &loan.borrower,
                    crate::faction::LawKind::PayRent,
                );
            }
        }
        defaulted_ids
    }

    /// Post a new contract (escort, sabotage, raid, delivery, campaign) on the market.
    pub fn post_contract(
        &mut self,
        issuer: &str,
        target: &str,
        kind: ContractKind,
        reward_credits: u32,
    ) -> u64 {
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
        if c.claimed_by
            .as_deref()
            .is_some_and(|name| name != contractor)
            || !transfer(
                &mut self.faction_credits,
                &c.issuer,
                contractor,
                c.reward_credits,
            )
        {
            return Err("contract unavailable or issuer cannot pay".into());
        }
        c.claimed_by = Some(contractor.to_string());
        c.completed = true;
        let reward = c.reward_credits;
        Ok(reward)
    }

    /// Buy any human or alien property at `sale_price` (Economy 3).
    pub fn buy_property(&mut self, buyer: &str, property_id: u64) -> Result<(), String> {
        let price = self
            .properties
            .get(&property_id)
            .ok_or_else(|| "property not found".to_string())?
            .sale_price;
        let p = self
            .properties
            .get_mut(&property_id)
            .expect("checked property");
        if !transfer(&mut self.faction_credits, buyer, &p.owner_faction, price) {
            return Err(format!(
                "cannot settle property purchase for {price} credits"
            ));
        }
        p.owner_faction = buyer.to_string();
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
    pub fn evict_tenant(
        &mut self,
        owner: &str,
        property_id: u64,
        replacement: Option<String>,
    ) -> Result<Option<String>, String> {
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
            let from = self
                .enterprises
                .get_mut(&from_id)
                .ok_or_else(|| "origin enterprise missing".to_string())?;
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
    pub fn intercept_delivery(
        &mut self,
        delivery_id: u64,
        raider: &str,
        raider_strength: f32,
    ) -> Result<bool, String> {
        let Some(d) = self.deliveries.iter_mut().find(|d| d.id == delivery_id) else {
            return Err("delivery not found".to_string());
        };
        if d.status != DeliveryStatus::InTransit {
            return Err("delivery is no longer in transit".to_string());
        }
        if raider_strength > d.escort_strength {
            d.status = DeliveryStatus::Stolen {
                by: raider.to_string(),
            };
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
    pub fn buy_shares(
        &mut self,
        buyer: &str,
        enterprise_id: u64,
        shares: u32,
    ) -> Result<bool, String> {
        if shares == 0 {
            return Err("must buy at least 1 share".to_string());
        }
        let ent = self
            .enterprises
            .get_mut(&enterprise_id)
            .ok_or_else(|| "enterprise not found".to_string())?;
        let issued = ent
            .shares_held
            .values()
            .try_fold(0u32, |n, &v| n.checked_add(v));
        if issued
            .and_then(|n| n.checked_add(shares))
            .is_none_or(|total| total > 1000)
        {
            return Err("not enough shares available".into());
        }
        let cost = (ent.share_price * shares as f32).ceil();
        if !cost.is_finite() || cost <= 0.0 || f64::from(cost) > f64::from(u32::MAX) {
            return Err("invalid share price".into());
        }
        let cash = self
            .faction_credits
            .get_mut(buyer)
            .ok_or("buyer account unavailable")?;
        let (left, treasury) =
            balances(*cash, ent.treasury, cost as u32).ok_or("cannot settle share purchase")?;
        *cash = left;
        ent.treasury = treasury;
        let held = ent.shares_held.entry(buyer.to_owned()).or_default();
        *held += shares;
        // Buying pressure nudges share price up.
        ent.share_price *= 1.0 + (shares as f32 / 2000.0);
        if *held > 500 && ent.owner_faction != buyer {
            ent.owner_faction = buyer.to_string();
            return Ok(true); // Hostile takeover!
        }
        Ok(false)
    }

    /// Sell `shares` back to the market at current `share_price`.
    pub fn sell_shares(
        &mut self,
        seller: &str,
        enterprise_id: u64,
        shares: u32,
    ) -> Result<u32, String> {
        let ent = self
            .enterprises
            .get_mut(&enterprise_id)
            .ok_or_else(|| "enterprise not found".to_string())?;
        let held = ent.shares_held.get_mut(seller).ok_or("no shares held")?;
        if shares == 0 || *held < shares {
            return Err("not enough shares held".into());
        }
        let price = (ent.share_price * shares as f32).floor();
        if !price.is_finite() || price <= 0.0 || f64::from(price) > f64::from(u32::MAX) {
            return Err("invalid share price".into());
        }
        let proceeds = price as u32;
        if !pay_from(
            &mut self.faction_credits,
            &mut ent.treasury,
            seller,
            proceeds,
        ) {
            return Err("enterprise cannot settle buyback".into());
        }
        *held -= shares;
        ent.share_price = (ent.share_price * (1.0 - shares as f32 / 2500.0)).max(1.0);
        Ok(proceeds)
    }

    /// Advance one economic day across all human and alien enterprises, jobs,
    /// consumer demand, paid commercials, and in-transit deliveries.
    pub fn step_day(&mut self) -> EconomyReport {
        self.day += 1;
        let mut rep = EconomyReport {
            day: self.day,
            ..Default::default()
        };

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
        let mut demand = Vec::new();
        for (&employer, ent) in &mut self.enterprises {
            rep.units_produced += ent.run_production();
            if ent.active
                && ent.ad_spend_per_day > 0
                && let Some((left, network)) =
                    balances(ent.treasury, self.network_ad_treasury, ent.ad_spend_per_day)
            {
                ent.treasury = left;
                self.network_ad_treasury = network;
                rep.ad_revenue_to_network += ent.ad_spend_per_day;
            }
            for (index, w) in ent.workers.iter_mut().enumerate() {
                if ent.active
                    && let Some((left, savings)) = balances(ent.treasury, w.savings, w.wage_per_day)
                {
                    ent.treasury = left;
                    w.savings = savings;
                    w.unrest = (w.unrest - 0.05).max(0.0);
                } else {
                    w.unrest = (w.unrest + 0.2).min(1.0);
                }
                if w.savings > 0 {
                    demand.push((employer, index));
                }
            }
        }

        // 3. Consumer demand: NPCs buy goods from matching active enterprises.
        for (employer, index) in demand {
            let worker = &self.enterprises[&employer].workers[index];
            let Some((seller, left, receipts)) = self.enterprises.iter().find_map(|(&id, e)| {
                if !e.active || e.unit_price == 0 || e.stock_of(&worker.wants_good) == 0 {
                    return None;
                }
                let (left, receipts) = balances(worker.savings, e.treasury, e.unit_price)?;
                Some((id, left, receipts))
            }) else {
                continue;
            };
            let item = worker.wants_good.clone();
            self.enterprises
                .get_mut(&employer)
                .expect("worker employer")
                .workers[index]
                .savings = left;
            let shop = self.enterprises.get_mut(&seller).expect("checked seller");
            *shop.stockpile.get_mut(&item).expect("checked shelf") -= 1;
            shop.treasury = receipts;
            rep.units_consumed += 1;
        }

        // 3.5. Collect daily rent on all occupied properties into their owners' credits.
        for prop in self.properties.values() {
            let Some(tenant) = prop.tenant_name.as_deref() else {
                continue;
            };
            if tenant == prop.owner_faction || prop.rent_per_day == 0 {
                continue;
            }
            if let Some(worker) = self
                .enterprises
                .values_mut()
                .flat_map(|e| &mut e.workers)
                .find(|w| w.name == tenant)
            {
                pay_from(
                    &mut self.faction_credits,
                    &mut worker.savings,
                    &prop.owner_faction,
                    prop.rent_per_day,
                );
            } else {
                transfer(
                    &mut self.faction_credits,
                    tenant,
                    &prop.owner_faction,
                    prop.rent_per_day,
                );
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
                    savings: 100,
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
        assert!(
            day1.units_produced >= 7,
            "both human and alien chains produced"
        );
        assert!(day1.units_consumed >= 2, "NPC workers bought goods");
        assert_eq!(
            day1.ad_revenue_to_network, 40,
            "alien business funded TV network"
        );

        // Dispatch a shipment from alien_corp to forge_id, then steal it mid-route!
        let del_id = econ
            .dispatch_delivery(alien_corp, forge_id, "neural snacks", 1, 20.0, 2)
            .unwrap();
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
        let evicted = econ
            .evict_tenant("player", prop_id, Some("Mina (Bunker Utopia)".into()))
            .unwrap();
        assert_eq!(evicted.as_deref(), Some("Zor_ad"));

        // Shared contract market (e.g., rival alien network hiring player to sabotage)
        let cid = econ.post_contract(
            "FringeFeed",
            "Alien Sponsor Snacks",
            ContractKind::SabotageEnterprise,
            750,
        );
        econ.faction_credits.insert("FringeFeed".into(), 750);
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
        let fail = econ
            .attempt_robbery(1, "player", 1, false, &mut fw)
            .unwrap();
        assert!(!fail.succeeded && fail.alarm_triggered);
        let ok = econ.attempt_robbery(1, "player", 2, true, &mut fw).unwrap();
        assert!(ok.succeeded && ok.stolen_credits == 400 && ok.evidence_filed);
        assert!(
            !fw.governments["town"].docket.is_empty(),
            "witnessed robbery files trial evidence"
        );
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
    // Episode content is rebound on new game and restore. Never change the
    // binary stock layout or let a snapshot overwrite the current recipes.
    #[serde(skip)]
    freight_inputs: BTreeMap<String, FreightInput>,
    #[serde(skip)]
    active_stores: StoreRoutes,
    #[serde(skip)]
    workshop_inputs: BTreeMap<&'static str, BTreeMap<String, u32>>,
    #[serde(skip)]
    processed_inputs: BTreeMap<&'static str, &'static str>,
    #[serde(skip)]
    material_shelves: BTreeMap<&'static str, &'static str>,
    #[serde(skip)]
    commodities: BTreeMap<&'static str, &'static str>,
    // Bundle keys are quotes over existing stock, never separate balances.
    #[serde(skip)]
    bundles: BTreeMap<&'static str, BTreeMap<&'static str, u32>>,
}

/// Once the sealed reserve runs out, only buy enough inputs to make the
/// next sale possible. The remainder stays available to other consumers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FreightInput {
    pub item: &'static str,
    pub count: u32,
    pub reorder_below: u32,
    pub yield_units: u32,
}

/// Derived from the same recipes and balances as the freight run.
#[derive(Default)]
pub(crate) struct StreetDemand {
    pub deliveries: u32,
    pub(crate) inputs: BTreeMap<String, u32>,
}

impl StreetDemand {
    pub fn missing(&self, stock: &ConservedTownStock, item: &str) -> u32 {
        self.inputs
            .get(item)
            .copied()
            .unwrap_or(0)
            .saturating_sub(stock.stock_of(item))
    }
}

/// Borrow the owner's live inventory for a single delivery run.
pub struct Supplier<'a> {
    pub id: u64,
    pub item: &'static str,
    pub inventory: &'a mut crate::item::Inventory,
}

/// A depot supplies a product to multiple lots. Save quantities only in
/// shop_stock. Rebuild the routing table from the current town layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct StoreShelf {
    pub product: &'static str,
    pub lot: usize,
}

impl StoreShelf {
    pub fn key(self) -> String {
        format!("street/{}/{}", self.product, self.lot)
    }
    pub fn is_local(key: &str) -> bool {
        key.starts_with("street/")
    }
}

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct StoreRoutes {
    lots: BTreeMap<&'static str, Vec<String>>,
    products: BTreeMap<String, CounterProduct>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct CounterProduct {
    item: String,
    storage: String,
    inputs: BTreeMap<String, u32>,
}

impl StoreRoutes {
    /// A catalog lot sells one specific finished good. Keep that identity
    /// in the saved stock key even if the next town layout moves the lot.
    pub fn assign_product(&mut self, shelf: StoreShelf, recipe: &crate::item_gen::GeneratedRecipe) {
        let key = shelf.key();
        let item = &recipe.output_id;
        if !self
            .lots
            .get(shelf.product)
            .is_some_and(|sites| sites.contains(&key))
            || item.is_empty()
            || item.contains('/')
            || recipe.ingredients.is_empty()
        {
            return;
        }
        let mut inputs = BTreeMap::<String, u32>::new();
        for (material, count) in &recipe.ingredients {
            if *count == 0 || material.is_empty() || material == item {
                return;
            }
            let qty = inputs.entry(material.clone()).or_default();
            let Some(total) = qty.checked_add(*count) else {
                return;
            };
            *qty = total;
        }
        self.products.insert(
            key.clone(),
            CounterProduct {
                item: item.clone(),
                storage: format!("{key}/{item}"),
                inputs,
            },
        );
    }

    fn storage<'a>(&'a self, key: &'a str) -> &'a str {
        self.products.get(key).map_or(key, |p| p.storage.as_str())
    }

    fn lines<'a>(
        &'a self,
        extra: impl IntoIterator<Item = (&'static str, u32, &'static str)> + 'a,
    ) -> impl Iterator<Item = (&'static str, u32, &'static str, Option<&'a [String]>)> + 'a {
        extra
            .into_iter()
            .filter_map(move |(product, limit, buyer)| {
                Some((
                    product,
                    limit,
                    buyer,
                    Some(self.lots.get(product)?.as_slice()),
                ))
            })
            .chain(FREIGHT_SHELVES.map(|(key, limit, buyer)| (key, limit, buyer, None)))
    }

    pub fn new(shelves: impl IntoIterator<Item = StoreShelf>) -> Self {
        let mut routes = Self::default();
        for shelf in shelves
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>()
        {
            routes
                .lots
                .entry(shelf.product)
                .or_default()
                .push(shelf.key());
        }
        routes
    }
}

// Shelf limits shared by initial stocking and utility-dependent freight.
const FREIGHT_SHELVES: [(&str, u32, &str); 5] = [
    ("gun_locker", 6, "hardware"),
    ("med_cabinet", 10, "town_civic"),
    ("lumber_rack", 18, "hardware"),
    ("gas_pump_liters", 160, "market"),
    ("flea_market", 12, "market"),
];

/// In the existing save format a managed bed always has a positive
/// capacity. Storm loss removes both crop and capacity until replanted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlotState {
    Empty,
    Growing(u32, u32),
    Ripe,
    Ruined,
}

impl Default for ConservedTownStock {
    fn default() -> Self {
        let mut shop_stock = BTreeMap::new();
        for (k, v) in FREIGHT_SHELVES
            .into_iter()
            .map(|(key, limit, _)| (key, limit))
            .chain([
                ("bakery_bread", 8),
                ("pizza_pies", 6),
                ("butcher_cuts", 8),
                ("foundry_ingots", 6),
            ])
        {
            shop_stock.insert(k.to_string(), v);
        }
        let mut node_pools = BTreeMap::new();
        for (k, cur, max) in [
            // Plots are registered by their stable world position on irrigation.
            (crate::universe::farm::RIVER, 16, 20),
            ("salvage_yard", 14, 16),
            ("car_wrecks", 6, 8),
            (crate::universe::water::WELL, 240, 300),
            (crate::universe::service::ENGINE, 180, 200),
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
            freight_inputs: BTreeMap::new(),
            active_stores: StoreRoutes::default(),
            workshop_inputs: BTreeMap::new(),
            processed_inputs: BTreeMap::new(),
            material_shelves: BTreeMap::new(),
            commodities: BTreeMap::new(),
            bundles: BTreeMap::new(),
        }
    }
}

impl ConservedTownStock {
    /// Use the same counters and limits as delivery. A litre, a pack and a
    /// loose input are not interchangeable. Each physical counter counts once.
    pub fn shelf_fill(
        &self,
        routes: &StoreRoutes,
        extra: impl IntoIterator<Item = (&'static str, u32, &'static str)>,
    ) -> f32 {
        let mut total = 0.0;
        let mut counters = 0usize;
        for (product, limit, _, sites) in routes.lines(extra) {
            if limit == 0 {
                continue;
            }
            let mut add = |key: &str| {
                total += self.stock_of(key).min(limit) as f32 / limit as f32;
                counters += 1;
            };
            match sites {
                Some(lots) => lots.iter().for_each(|key| add(key)),
                None => add(product),
            }
        }
        total / counters.max(1) as f32
    }

    /// A bundle draws from physical shelves only. Combine repeated costs
    /// before checking availability so a shared unit cannot be sold twice.
    pub fn bind_bundle(
        &mut self,
        key: &'static str,
        inputs: impl IntoIterator<Item = (&'static str, u32)>,
    ) {
        let mut costs = BTreeMap::<&'static str, u32>::new();
        for (item, count) in inputs {
            assert!(item != key && count > 0 && !self.bundles.contains_key(item));
            let units = costs.entry(item).or_default();
            *units = units.checked_add(count).expect("bundle cost overflow");
        }
        assert!(!costs.is_empty() && !self.bundles.values().any(|recipe| recipe.contains_key(key)));
        self.bundles.insert(key, costs);
    }

    pub fn counter_product(&self, key: &str) -> Option<&str> {
        self.active_stores
            .products
            .get(key)
            .map(|p| p.item.as_str())
    }

    /// Reuse a powered station's material bill for automated production.
    /// A multi-output batch cannot be scaled as a single finished item.
    pub fn bind_workshop_recipe(
        &mut self,
        recipe: crate::crafting::ActivitySpec,
        processed: &'static str,
    ) {
        let crate::crafting::BatchInput::Carried(material, count) = recipe.input else {
            return;
        };
        let &[(product, 1)] = recipe.goods else {
            return;
        };
        if count == 0 || product == material || recipe.shelf.is_some() || recipe.device.is_none() {
            return;
        }
        self.processed_inputs.insert(product, processed);
        self.workshop_inputs
            .insert(product, BTreeMap::from([(material.to_owned(), count)]));
    }

    pub(crate) fn production_inputs(&self, item: &str) -> Option<&BTreeMap<String, u32>> {
        self.workshop_inputs.get(item).or_else(|| {
            self.active_stores
                .products
                .values()
                .find(|p| p.item == item)
                .map(|p| &p.inputs)
        })
    }

    /// Use the same reservation order to explain a shortage and fund a batch.
    /// The caller discards the local plan on any shortfall.
    pub(crate) fn plan_recipe(
        &self,
        item: &str,
        qty: u32,
        costs: &mut BTreeMap<String, u32>,
    ) -> Result<bool, (&str, u64)> {
        let Some(recipe) = self.production_inputs(item) else {
            return Ok(false);
        };
        for (material, per_unit) in recipe {
            let required = u64::from(*per_unit) * u64::from(qty);
            let count = u32::try_from(required).map_err(|_| (material.as_str(), required))?;
            // Powered workshops can take preprocessed stock first. Catalog
            // recipes still require the exact raw inputs on the workbench.
            let raw = match self.processed_inputs.get(item) {
                Some(prepared) => self.reserve_material(prepared, count, costs),
                None => count,
            };
            let short = self.reserve_material(material, raw, costs);
            if short > 0 {
                return Err((material.as_str(), u64::from(short)));
            }
        }
        Ok(true)
    }

    pub fn production_shortage(&self, item: &str, qty: u32) -> Option<(&str, u64)> {
        self.plan_recipe(item, qty, &mut BTreeMap::new()).err()
    }

    /// Market sales leave goods on their physical shelves. Rebind these
    /// names from the same offer on load without moving or copying stock.
    pub fn bind_material_shelves(&mut self, lines: &[(&'static str, &'static str, f32)]) {
        self.material_shelves.clear();
        for &(item, shelf, _) in lines {
            if item != shelf {
                self.material_shelves.insert(item, shelf);
            }
        }
    }

    /// Episode goods may share a market quote without sharing physical stock.
    pub fn bind_commodities(&mut self, names: &[(&'static str, &'static str)]) {
        self.commodities = names.iter().copied().collect();
    }

    pub(crate) fn commodity<'a>(&'a self, key: &'a str) -> &'a str {
        self.commodities
            .get(key)
            .copied()
            .or_else(|| {
                self.material_shelves
                    .iter()
                    .find_map(|(&item, &shelf)| (key == shelf).then_some(item))
            })
            .unwrap_or(key)
    }

    /// Only the final withdrawal counts. Packing or moving goods between
    /// depots and lots cannot create another customer.
    pub(crate) fn record_use(&self, market: &mut MarketBoard, key: &str, units: u32) {
        if units == 0 {
            return;
        }
        if let Some(recipe) = self.bundles.get(key) {
            for (&component, &count) in recipe {
                self.record_use(market, component, count.saturating_mul(units));
            }
        } else if let Some(item) = self.counter_product(key) {
            market.record_demand(self.commodity(item), units);
        } else {
            let product = key
                .strip_prefix("street/")
                .and_then(|s| s.rsplit_once('/'))
                .map_or(key, |(name, _)| name);
            // A sealed unit replaces one recipe. Bulk tanks are measured
            // in litres, so do not treat each litre as a full container.
            if let Some(recipe) = self.freight_inputs.get(&format!("freight/{product}"))
                && recipe.yield_units == 1
            {
                market.record_demand(
                    self.commodity(recipe.item),
                    recipe.count.saturating_mul(units),
                );
                return;
            }
            let item = self.commodity(key);
            if item != key
                || market.prices.contains_key(item)
                || self.production_inputs(item).is_some()
            {
                market.record_demand(item, units);
            }
        }
    }

    /// Plan against real balances, using loose stock before retail stock.
    /// Multiple inputs sharing a source cannot reserve its last unit twice.
    pub(crate) fn reserve_material(
        &self,
        item: &str,
        mut qty: u32,
        costs: &mut BTreeMap<String, u32>,
    ) -> u32 {
        for key in std::iter::once(item).chain(self.material_shelves.get(item).copied()) {
            if qty == 0 {
                break;
            }
            let key = self.active_stores.storage(key);
            let reserved = costs.get(key).copied().unwrap_or(0);
            let available = self
                .shop_stock
                .get(key)
                .copied()
                .unwrap_or(0)
                .saturating_sub(reserved);
            let take = available.min(qty);
            if take > 0 {
                costs.insert(key.to_owned(), reserved + take);
                qty -= take;
            }
        }
        qty
    }

    fn loose(&self, key: &str) -> u32 {
        self.shop_stock
            .get(self.active_stores.storage(key))
            .copied()
            .unwrap_or(0)
    }

    pub fn missing_component(&self, key: &str) -> Option<(&'static str, u32)> {
        self.bundles.get(key)?.iter().find_map(|(&item, &count)| {
            let missing = count.saturating_sub(self.loose(item));
            (missing > 0).then_some((item, missing))
        })
    }

    pub fn stock_of(&self, shop: &str) -> u32 {
        if let Some(costs) = self.bundles.get(shop) {
            return costs
                .iter()
                .map(|(&item, &count)| self.loose(item) / count)
                .min()
                .unwrap_or(0);
        }
        self.loose(shop)
    }

    pub fn take_stock(&mut self, shop: &str, qty: u32) -> bool {
        if let Some(costs) = self.bundles.get(shop) {
            if qty == 0 || self.stock_of(shop) < qty {
                return false;
            }
            for (&item, &count) in costs {
                *self
                    .shop_stock
                    .get_mut(item)
                    .expect("validated bundle input") -= count * qty;
            }
            return true;
        }
        let Some(cur) = self.shop_stock.get_mut(self.active_stores.storage(shop)) else {
            return false;
        };
        if *cur < qty {
            return false;
        }
        *cur -= qty;
        true
    }

    /// Provision each local depot once, including on migration from a slot
    /// that predates freight. An exhausted depot stays empty across reloads.
    pub fn register_freight(
        &mut self,
        extra: impl IntoIterator<Item = (&'static str, u32, &'static str)>,
        inputs: impl IntoIterator<Item = (&'static str, &'static str, u32, u32)>,
    ) {
        let inputs: Vec<_> = inputs.into_iter().collect();
        self.freight_inputs = inputs
            .iter()
            .map(|&(key, item, count, _)| {
                (
                    format!("freight/{key}"),
                    FreightInput {
                        item,
                        count,
                        reorder_below: 1,
                        yield_units: 1,
                    },
                )
            })
            .collect();
        for (key, limit, _) in extra.into_iter().chain(FREIGHT_SHELVES) {
            let reserve = limit.saturating_mul(4);
            let depot = format!("freight/{key}");
            let initial = inputs
                .iter()
                .find(|line| line.0 == key)
                .map_or(reserve, |line| line.3.min(reserve));
            self.node_pools.entry(depot).or_insert((initial, reserve));
        }
    }

    pub fn freight_input(&self, product: &str) -> Option<(&str, u32)> {
        self.freight_inputs
            .get(&format!("freight/{product}"))
            .map(|r| (r.item, r.count))
    }

    pub fn bind_freight_input(&mut self, product: &str, recipe: FreightInput) {
        self.freight_inputs
            .insert(format!("freight/{product}"), recipe);
    }

    /// Total inputs to restore one service at every short physical counter.
    /// Subtract sealed stock once per product, then pool shared ingredients.
    /// Retired lots and legacy totals have no customer until routes bind.
    pub(crate) fn street_demand(&self) -> StreetDemand {
        let mut demand = StreetDemand::default();
        for (&product, sites) in &self.active_stores.lots {
            if sites
                .iter()
                .any(|key| self.active_stores.products.contains_key(key))
            {
                for key in sites {
                    let Some(line) = self.active_stores.products.get(key) else {
                        continue;
                    };
                    if self.stock_of(key) > 0 {
                        continue;
                    }
                    demand.deliveries = demand.deliveries.saturating_add(1);
                    let needed = demand.inputs.entry(line.item.clone()).or_default();
                    *needed = needed.saturating_add(1);
                }
                continue;
            }
            let depot = format!("freight/{product}");
            let Some(&(held, cap)) = self.node_pools.get(&depot) else {
                continue;
            };
            let Some(recipe) = self.freight_inputs.get(&depot) else {
                continue;
            };
            if recipe.count == 0 || recipe.yield_units == 0 || recipe.yield_units > cap {
                continue;
            }
            let units = sites
                .iter()
                .filter_map(|key| self.shop_stock.get(key))
                .fold(0u32, |n, &qty| {
                    n.saturating_add(recipe.reorder_below.saturating_sub(qty))
                });
            demand.deliveries = demand.deliveries.saturating_add(units);
            let batches = units.saturating_sub(held).div_ceil(recipe.yield_units);
            if batches == 0 {
                continue;
            }
            let needed = demand.inputs.entry(recipe.item.to_owned()).or_default();
            *needed = needed.saturating_add(batches.saturating_mul(recipe.count));
        }
        // One ready bundle at each counter. A component already supplied
        // by a fixed freight line is replenished by that line alone.
        if !self.active_stores.lots.is_empty() {
            for recipe in self.bundles.values() {
                for (&item, &count) in recipe {
                    if FREIGHT_SHELVES.iter().any(|line| line.0 == item) {
                        continue;
                    }
                    let needed = demand.inputs.entry(item.to_owned()).or_default();
                    *needed = needed.saturating_add(count);
                }
            }
        }
        demand
    }

    /// A saved per-lot balance, including zero, supersedes an older unsplit
    /// total. Keep a missing aggregate at zero instead of seeding it again.
    pub fn seed_counter(&mut self, product: &str, opening: u32) {
        if self.shop_stock.contains_key(product) {
            return;
        }
        let prefix = format!("street/{product}/");
        let split = self
            .shop_stock
            .range(prefix.clone()..)
            .next()
            .is_some_and(|(key, _)| key.starts_with(&prefix));
        self.shop_stock
            .insert(product.to_owned(), if split { 0 } else { opening });
    }

    /// Split the original product balance once, including an explicit zero.
    /// Keep the zero at the old key so new-game seeding cannot mint a refill.
    /// A changed layout keeps each surviving lot's balance. Only supplies
    /// from retired lots are redistributed, never copied.
    pub fn bind_stores(&mut self, routes: &StoreRoutes) {
        // Stage the layout change. No partially migrated quantities or
        // new bindings if even one destination cannot accept its balance.
        let mut stock = self.shop_stock.clone();
        // Inspect the saved keys first. Even if the last shop of a kind
        // disappears, return its finished goods under their original IDs.
        let displaced: Vec<_> = stock
            .keys()
            .filter_map(|key| {
                let (_, lot_item) = key.strip_prefix("street/")?.split_once('/')?;
                let (lot, item) = lot_item.split_once('/')?;
                if lot.parse::<usize>().is_err() || item.is_empty() || item.contains('/') {
                    return None;
                }
                let (site, _) = key.rsplit_once('/')?;
                (routes.storage(site) != key.as_str()).then(|| (key.clone(), item.to_owned()))
            })
            .collect();
        for (key, item) in displaced {
            let qty = stock.remove(&key).unwrap_or(0);
            let balance = stock.entry(item).or_default();
            let Some(next) = balance.checked_add(qty) else {
                return;
            };
            *balance = next;
        }
        let mut opened = Vec::new();
        for (&product, sites) in &routes.lots {
            if sites.is_empty() {
                continue;
            }
            let prefix = format!("street/{product}/");
            let mut loose = u64::from(stock.remove(product).unwrap_or(0));
            let old: Vec<_> = stock
                .range(prefix.clone()..)
                .take_while(|(key, _)| key.starts_with(&prefix))
                .map(|(k, _)| k.clone())
                .collect();
            for key in old {
                if !key[prefix.len()..].contains('/') && !sites.contains(&key) {
                    loose += u64::from(stock.remove(&key).unwrap_or(0));
                }
            }
            let count = sites.len() as u64;
            let depot = format!("freight/{product}");
            let reserve = self.pool_of(&depot) as u64;
            let specific = sites.iter().all(|key| routes.products.contains_key(key));
            for (i, key) in sites.iter().enumerate() {
                let share = |n: u64| n / count + u64::from((i as u64) < n % count);
                let existing = stock.remove(key).unwrap_or(0);
                let balance = stock.entry(routes.storage(key).to_owned()).or_default();
                let Ok(next) =
                    u32::try_from(u64::from(*balance) + u64::from(existing) + share(loose))
                else {
                    return;
                };
                *balance = next;
                if specific && reserve > 0 {
                    // Unpack the finite opening depot once. Later deliveries
                    // and resales must source this exact item, not a substitute.
                    let goods = stock.entry(routes.products[key].item.clone()).or_default();
                    let Some(next) = goods.checked_add(share(reserve) as u32) else {
                        return;
                    };
                    *goods = next;
                }
            }
            if specific && reserve > 0 {
                opened.push(depot);
            }
            stock.insert(product.to_owned(), 0);
        }
        for depot in opened {
            if let Some(pool) = self.node_pools.get_mut(&depot) {
                pool.0 = 0;
            }
        }
        self.shop_stock = stock;
        self.active_stores.clone_from(routes);
    }

    pub fn depot_payments(&self, key: &str) -> i64 {
        self.shop_treasury
            .get(&format!("freight/{key}"))
            .copied()
            .unwrap_or(0)
    }

    pub fn total_freight_paid(&self) -> i64 {
        self.shop_treasury
            .iter()
            .filter(|(key, _)| key.starts_with("freight/"))
            .fold(0i64, |total, (_, paid)| total.saturating_add(*paid))
    }

    /// Delivery is limited by the order, shelf space, depot and the buyer's
    /// cash. The supplier receives exactly what each destination spends.
    pub(crate) fn receive_freight(
        &mut self,
        history: &mut crate::universe::trade::SupplyHistory,
        pending: &crate::universe::work::PendingInputs,
        terms: (u32, u32),
        extra: impl IntoIterator<Item = (&'static str, u32, &'static str)>,
        routes: &StoreRoutes,
        suppliers: &mut [Supplier<'_>],
    ) {
        let (units, unit_cost) = terms;
        if unit_cost == 0 || units == 0 {
            return;
        }
        if &self.active_stores != routes {
            self.bind_stores(routes);
            if &self.active_stores != routes {
                return;
            }
        }
        let mut lines: Vec<_> = routes
            .lines(extra)
            .map(|(product, limit, buyer, sites)| {
                let minimum = self
                    .freight_inputs
                    .get(&format!("freight/{product}"))
                    .map_or(1, |recipe| recipe.reorder_below);
                (product, limit, buyer, sites, minimum, units)
            })
            .collect();
        fn destination<'a>(
            stock: &ConservedTownStock,
            history: &crate::universe::trade::SupplyHistory,
            pending: &crate::universe::work::PendingInputs,
            product: &'static str,
            sites: Option<&'a [String]>,
        ) -> &'a str {
            sites
                .and_then(|lots| {
                    lots.iter().min_by_key(|key| {
                        let blocked = stock.counter_product(key).is_some_and(|item| {
                            stock.stock_of(key) > 0 || pending.stock(stock, item) == 0
                        });
                        (blocked, stock.stock_of(key), history.deliveries(key))
                    })
                })
                .map_or(product, String::as_str)
        }
        // Give every short counter a chance before topping up. Preserve
        // the shipment limit per product across both passes. A blocked route
        // must not hold the last dollar when another delivery can run.
        for urgent in [true, false] {
            for _ in 0..units {
                lines.sort_by_key(|&(product, _, _, sites, _, _)| {
                    let key = destination(self, history, pending, product, sites);
                    (
                        self.stock_of(key),
                        self.depot_payments(product),
                        history.deliveries(key),
                    )
                });
                let mut moved = false;
                for (product, limit, buyer, sites, minimum, remaining) in &mut lines {
                    if *remaining == 0 {
                        continue;
                    }
                    let key = destination(self, history, pending, product, *sites);
                    if urgent != (self.stock_of(key) < *minimum) {
                        continue;
                    }
                    if self.ship((product, key, *limit, buyer, unit_cost), suppliers, pending) {
                        if sites.is_some() {
                            history.delivered(key);
                        }
                        *remaining -= 1;
                        moved = true;
                    }
                }
                if !moved {
                    break;
                }
            }
        }
    }

    fn ship(
        &mut self,
        order: (&str, &str, u32, &str, u32),
        suppliers: &mut [Supplier<'_>],
        pending: &crate::universe::work::PendingInputs,
    ) -> bool {
        let (depot, key, limit, buyer, unit_cost) = order;
        let price = i64::from(unit_cost);
        if self.stock_of(key) >= limit {
            return false;
        }
        let source = format!("freight/{depot}");
        if buyer == source
            || self.shop_treasury.get(buyer).copied().unwrap_or(0) < price
            || self.depot_payments(depot).checked_add(price).is_none()
        {
            return false;
        }
        // Spend a sealed reserve first. Only pack loose inputs for an actual,
        // funded shortage. Never move them to a depot on spec.
        let Some(&(held, capacity)) = self.node_pools.get(&source) else {
            return false;
        };
        if let Some(line) = self.active_stores.products.get(key) {
            if self.stock_of(key) > 0 {
                return false;
            }
            let item = line.item.clone();
            if pending.stock(self, &item) == 0 || !self.take_stock(&item, 1) {
                return false;
            }
        } else if held > 0 {
            self.harvest_pool(&source, 1);
        } else {
            let Some(&FreightInput {
                item,
                count,
                reorder_below,
                yield_units,
            }) = self.freight_inputs.get(&source)
            else {
                return false;
            };
            if self.stock_of(key) >= reorder_below
                || yield_units == 0
                || yield_units > capacity
                || count == 0
                || item == key
            {
                return false;
            }
            let loose = pending.stock(self, item).min(count);
            if loose < count {
                let stores = suppliers
                    .iter_mut()
                    .filter(|s| s.item == item)
                    .map(|s| &mut *s.inventory);
                if !crate::universe::trade::withdraw_units(stores, item, count - loose) {
                    return false;
                }
            }
            if loose > 0 {
                self.take_stock(item, loose);
            }
            // Ship one unit now. Store the rest of this opened batch in
            // the saved depot, never in a second copy of the source bag.
            self.node_pools
                .insert(source.clone(), (yield_units - 1, capacity));
        }
        self.transfer_from_treasury(buyer, price);
        self.deposit_treasury(&source, price);
        self.add_stock(key, 1);
        true
    }

    pub fn add_stock(&mut self, shop: &str, qty: u32) {
        *self
            .shop_stock
            .entry(self.active_stores.storage(shop).to_owned())
            .or_default() += qty;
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

    /// Convert one finite input into produce without losing a partial batch.
    pub fn can_grow(&self, source: &str, cost: u32, crop: &str, yield_qty: u32) -> bool {
        source != crop
            && cost > 0
            && yield_qty > 0
            && self.pool_of(source) >= cost
            && self
                .node_pools
                .get(crop)
                .is_some_and(|(ready, cap)| cap.saturating_sub(*ready) >= yield_qty)
    }

    pub fn grow(&mut self, source: &str, cost: u32, crop: &str, yield_qty: u32) -> bool {
        if !self.can_grow(source, cost, crop, yield_qty) {
            return false;
        }
        self.harvest_pool(source, cost);
        self.node_pools.get_mut(crop).expect("checked crop pool").0 += yield_qty;
        true
    }

    /// Use the existing saved pool map so plots survive both binary and text saves.
    pub fn plot_key(site: [i32; 3]) -> String {
        let [x, y, z] = site;
        format!("plot/{x}/{y}/{z}")
    }

    /// Harvested and dry beds have no crop to lose. Use the same saved
    /// site and growth as irrigation and harvest, including after reload.
    pub fn damage_plots(&mut self, mut exposed: impl FnMut([i32; 3]) -> bool) -> u32 {
        let mut lost = 0;
        for (key, (growth, capacity)) in &mut self.node_pools {
            if *growth == 0 {
                continue;
            }
            let Some(site) = key.strip_prefix("plot/") else {
                continue;
            };
            let mut parts = site.split('/').map(str::parse::<i32>);
            if let (Some(Ok(x)), Some(Ok(y)), Some(Ok(z)), None) =
                (parts.next(), parts.next(), parts.next(), parts.next())
                && exposed([x, y, z])
            {
                *growth = 0;
                *capacity = 0;
                lost += 1;
            }
        }
        lost
    }

    pub fn irrigate(&mut self, source: &str, litres: u32, plot: &str, stages: u32) -> bool {
        if !plot.starts_with("plot/")
            || stages == 0
            || self.pool_of(plot) != 0
            || litres == 0
            || self.pool_of(source) < litres
            || source == plot
        {
            return false;
        }
        self.node_pools.insert(plot.to_owned(), (0, stages));
        self.grow(source, litres, plot, 1)
    }

    pub fn plot_state(&self, site: [i32; 3]) -> PlotState {
        match self.node_pools.get(&Self::plot_key(site)).copied() {
            Some((0, 0)) => PlotState::Ruined,
            None | Some((0, _)) => PlotState::Empty,
            Some((stage, max)) if stage == max => PlotState::Ripe,
            Some((stage, max)) => PlotState::Growing(stage, max),
        }
    }

    pub fn ripe_plot(&self, site: Option<[i32; 3]>) -> bool {
        match site {
            Some(at) => self.plot_state(at) == PlotState::Ripe,
            None => self
                .node_pools
                .iter()
                .any(|(key, (stage, max))| key.starts_with("plot/") && *max > 0 && stage == max),
        }
    }

    /// Zero means dry. Water starts growth, full maturity allows one harvest.
    pub fn advance_plots(&mut self) {
        for (key, (growth, max)) in &mut self.node_pools {
            if !key.starts_with("plot/") {
                continue;
            }
            if *growth > 0 && *growth < *max {
                *growth += 1;
            }
        }
    }

    pub fn refill_available(&self, source: &str, tank: &str) -> u32 {
        if source == tank {
            return 0;
        }
        let room = self
            .node_pools
            .get(tank)
            .map_or(0, |(level, cap)| cap.saturating_sub(*level));
        room.min(self.pool_of(source))
    }

    pub fn refill(&mut self, source: &str, tank: &str, limit: u32) -> u32 {
        let amount = limit.min(self.refill_available(source, tank));
        if self.grow(source, amount, tank, amount) {
            amount
        } else {
            0
        }
    }

    pub fn regen_pools_day(&mut self) {
        for (key, (cur, max)) in &mut self.node_pools {
            if key.starts_with("freight/") {
                continue;
            }
            // Managed beds grow only when someone irrigates them.
            if key == "garden_beds"
                || key.starts_with("plot/")
                || key == crate::universe::service::ENGINE
            {
                continue;
            }
            let step = (*max / 4).max(1);
            *cur = cur.saturating_add(step).min(*max);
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
