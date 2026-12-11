//! Autonomous NPC personal finances, bills, pleasure, loans & repossession (`npc_finances.rs`).
//!
//! Pure engine-agnostic simulation applied symmetrically to every human and
//! alien NPC: each actor earns wages/trades, incurs daily rent/mortgage, food,
//! water, utility, TV, and pleasure expenses, and exercises free will based on
//! their personality (work hard, trade, splurge on leisure, take out bank loans,
//! or stay home slacking while debt compounds until possessions are repossessed
//! and their deed is foreclosed).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::banking::BankingSystem;
use crate::property::PropertyLedger;

/// One physical possession an NPC owns that can be bought, sold, or repossessed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Possession {
    pub item: String,
    pub value: i64,
}

/// Emergent socio-economic status derived organically from an NPC's finances,
/// housing, and choices. Zero hardcoded classes; any NPC can fall or climb.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SocialStatus {
    Thriving,
    Housed,
    Indebted,
    Homeless,
    Criminal,
}

/// Autonomous daily financial decision made by one NPC.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FinanceChoice {
    WorkAndPay,
    SplurgePleasure,
    TakeBankLoan,
    StayHomeSlack,
    Repossessed,
    BegOrScavenge,
    CommitCrime,
    BoughtHome,
}

/// Full pleasure value on the canonical `0.0..=PLEASURE_FULL` scale (`Cohesion-2`).
pub const PLEASURE_FULL: f32 = 100.0;

/// Complete personal finance state for one living NPC (human or alien).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NpcFinanceAccount {
    pub actor_id: u64,
    pub bank_branch: String,
    pub deed_id: Option<u64>,
    pub cash: i64,
    pub loan_debt: i64,
    pub daily_wage: i64,
    pub daily_food_cost: i64,
    pub daily_water_cost: i64,
    pub pleasure: f32,
    /// `0.0` = chronic slacker who stays home letting debt pile up; `1.0` = diligent worker.
    pub work_ethic: f32,
    /// `0.0` = turns to crime quickly when broke/homeless; `1.0` = strictly law-abiding.
    #[serde(default = "default_law_abiding")]
    pub law_abiding: f32,
    #[serde(default = "default_status")]
    pub status: SocialStatus,
    pub delinquent_days: u32,
    pub possessions: Vec<Possession>,
    pub last_choice: FinanceChoice,
    /// When true, `step_day` skips autonomous NPC wage/bill/loan ticks (used for the player).
    #[serde(default)]
    pub player_controlled: bool,
}

impl NpcFinanceAccount {
    /// Read pleasure as a normalized `0.0..=1.0` fraction.
    pub fn pleasure_fraction(&self) -> f32 {
        (self.pleasure / PLEASURE_FULL).clamp(0.0, 1.0)
    }

    /// Read pleasure as a `0.0..=100.0` percentage.
    pub fn pleasure_pct(&self) -> f32 {
        self.pleasure.clamp(0.0, PLEASURE_FULL)
    }

    /// Add `delta_frac` (in `0.0..=1.0` fraction units) on the canonical `0.0..=100.0` scale, returning the new percentage.
    pub fn add_pleasure_fraction(&mut self, delta_frac: f32) -> f32 {
        self.pleasure = (self.pleasure + delta_frac * PLEASURE_FULL).clamp(0.0, PLEASURE_FULL);
        self.pleasure
    }
}

fn default_law_abiding() -> f32 {
    0.65
}

fn default_status() -> SocialStatus {
    SocialStatus::Housed
}

/// Summary of one simulated day across all NPC household finances.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FinanceDayReport {
    pub total_npcs: usize,
    pub total_debt: i64,
    pub loans_taken: u32,
    pub slackers: u32,
    pub splurges: u32,
    pub possessions_repossessed: u32,
    pub foreclosures: u32,
    pub homeless_count: u32,
    pub criminal_count: u32,
    pub crimes_committed: u32,
    pub housed_recoveries: u32,
    pub avg_pleasure: f32,
}

/// Town- and alien-wide personal finance ledger.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NpcFinanceLedger {
    pub accounts: BTreeMap<u64, NpcFinanceAccount>,
    pub last_report: FinanceDayReport,
}

impl NpcFinanceLedger {
    /// Enroll an NPC into the personal finance simulation with starting cash,
    /// deed link, possessions, and personality-driven work ethic.
    #[allow(clippy::too_many_arguments)]
    pub fn enroll(
        &mut self,
        actor_id: u64,
        bank_branch: impl Into<String>,
        deed_id: Option<u64>,
        starting_cash: i64,
        daily_wage: i64,
        work_ethic: f32,
        possessions: Vec<Possession>,
    ) {
        self.accounts.insert(
            actor_id,
            NpcFinanceAccount {
                actor_id,
                bank_branch: bank_branch.into(),
                deed_id,
                cash: starting_cash,
                loan_debt: 0,
                daily_wage: daily_wage.max(10),
                daily_food_cost: 12,
                daily_water_cost: 5,
                pleasure: 70.0,
                work_ethic: work_ethic.clamp(0.05, 1.0),
                law_abiding: (0.25 + work_ethic * 0.70).clamp(0.05, 0.98),
                status: if deed_id.is_some() { SocialStatus::Housed } else { SocialStatus::Homeless },
                delinquent_days: 0,
                possessions,
                last_choice: FinanceChoice::WorkAndPay,
                player_controlled: false,
            },
        );
    }

    /// Read an actor's current cash balance (`Cohesion-2`).
    pub fn cash_of(&self, actor_id: u64) -> i64 {
        self.accounts.get(&actor_id).map_or(0, |a| a.cash)
    }

    /// Atomically debit `amount` from `actor_id` if funds suffice (`Cohesion-2`).
    pub fn try_debit(&mut self, actor_id: u64, amount: i64) -> bool {
        if amount < 0 {
            return false;
        }
        let Some(acc) = self.accounts.get_mut(&actor_id) else {
            return false;
        };
        if acc.cash < amount {
            return false;
        }
        acc.cash -= amount;
        true
    }

    /// Credit `amount` to `actor_id` if enrolled (`Cohesion-2`).
    pub fn credit(&mut self, actor_id: u64, amount: i64) -> bool {
        if amount <= 0 {
            return false;
        }
        let Some(acc) = self.accounts.get_mut(&actor_id) else {
            return false;
        };
        acc.cash += amount;
        true
    }

    /// Zero-sum conserved cash transfer between two enrolled actors (`Cohesion-2` + `DRY-6`).
    pub fn transfer(&mut self, from_actor: u64, to_actor: u64, amount: i64) -> bool {
        if amount < 0 || from_actor == to_actor {
            return false;
        }
        if !self.accounts.contains_key(&to_actor) {
            return false;
        }
        if !self.try_debit(from_actor, amount) {
            return false;
        }
        if let Some(to) = self.accounts.get_mut(&to_actor) {
            to.cash += amount;
        }
        true
    }

    /// Project all enrolled actor cash balances into the canonical `kernels::TransferLedger` (`DRY-6`).
    pub fn to_transfer_ledger(&self) -> crate::kernels::TransferLedger {
        let mut ledger = crate::kernels::TransferLedger::default();
        for (&aid, acc) in &self.accounts {
            ledger.seed(format!("actor:{aid}"), acc.cash.max(0));
        }
        ledger
    }

    /// Read an actor's pleasure as a normalized `0.0..=1.0` fraction (default `0.5`).
    pub fn pleasure_fraction_of(&self, actor_id: u64) -> f32 {
        self.accounts
            .get(&actor_id)
            .map_or(0.5, NpcFinanceAccount::pleasure_fraction)
    }

    /// Add `delta_frac` (in `0.0..=1.0` fraction units) to an actor's pleasure, returning the new percentage.
    pub fn add_pleasure_fraction(&mut self, actor_id: u64, delta_frac: f32) -> f32 {
        self.accounts
            .get_mut(&actor_id)
            .map_or(50.0, |a| a.add_pleasure_fraction(delta_frac))
    }

    /// Voluntarily take a loan from the NPC's bank branch.
    pub fn take_loan(&mut self, actor_id: u64, amount: i64, banks: &mut BankingSystem) -> bool {
        let Some(acc) = self.accounts.get_mut(&actor_id) else {
            return false;
        };
        if amount <= 0 {
            return false;
        }
        if let Some(branch) = banks.branches.get_mut(&acc.bank_branch) {
            if branch.insolvent || (branch.vault_cash as i64) < amount {
                return false;
            }
            branch.vault_cash = branch.vault_cash.saturating_sub(amount as u32);
        }
        acc.cash += amount;
        acc.loan_debt += amount;
        acc.last_choice = FinanceChoice::TakeBankLoan;
        true
    }

    /// NPC Life 1: Pay real workplace shift wages when an NPC physically works at their job.
    pub fn pay_workplace_shift(&mut self, actor_id: u64, wage: i64) -> i64 {
        let Some(acc) = self.accounts.get_mut(&actor_id) else {
            return 0;
        };
        let pay = wage.max(1);
        acc.cash += pay;
        acc.last_choice = FinanceChoice::WorkAndPay;
        pay
    }

    /// NPC Life 1: Buy groceries / water in person at a shop or pay home utility resupply.
    pub fn buy_groceries_in_person(&mut self, actor_id: u64, cost: i64) -> bool {
        let Some(acc) = self.accounts.get_mut(&actor_id) else {
            return false;
        };
        let c = cost.max(0);
        if acc.cash >= c {
            acc.cash -= c;
            return true;
        }
        // Housed residents with running home water/kitchen utilities can still drink tap water.
        acc.deed_id.is_some()
    }

    /// Run one full day of autonomous NPC finances:
    /// earn wages (or stay home slacking), pay rent/mortgage/utility/TV/food/water/pleasure,
    /// take loans when short, compound interest, and repossess possessions or
    /// foreclose homes when unpaid debt piles up.
    pub fn step_day(
        &mut self,
        properties: &mut PropertyLedger,
        banks: &mut BankingSystem,
        seed: u64,
        day: u32,
    ) -> FinanceDayReport {
        let mut rep = FinanceDayReport {
            total_npcs: self.accounts.len(),
            ..Default::default()
        };
        let mut pleasure_sum = 0.0f32;
        let ids: Vec<u64> = self.accounts.keys().copied().collect();

        for id in ids {
            if self.accounts.get(&id).is_some_and(|a| a.player_controlled) {
                continue;
            }
            let h = crate::ground::tile_hash(seed ^ 0xF1A4_CE01, (id as i32, day as i32), 0xB111);
            let roll_01 = ((h & 0xFFFF) as f32) / 65535.0;

            let (bank_branch, deed_id, work_ethic, daily_wage, food_water, low_pleasure) = {
                let acc = &self.accounts[&id];
                (
                    acc.bank_branch.clone(),
                    acc.deed_id,
                    acc.work_ethic,
                    acc.daily_wage,
                    acc.daily_food_cost + acc.daily_water_cost,
                    acc.pleasure < 45.0,
                )
            };

            let housing_bills = deed_id.map_or(15, |did| properties.daily_bills_due(did).max(12));
            let total_bills = housing_bills + food_water;

            // 1. Free-will choice: diligent NPCs go to work; low work_ethic NPCs may
            //    stay home slacking and let bills/loans pile up.
            let slacked = roll_01 > work_ethic;
            if slacked {
                if let Some(acc) = self.accounts.get_mut(&id) {
                    acc.pleasure = (acc.pleasure + 10.0).min(100.0);
                    acc.last_choice = FinanceChoice::StayHomeSlack;
                }
                rep.slackers += 1;
            } else if let Some(acc) = self.accounts.get_mut(&id) {
                acc.cash += daily_wage;
                acc.pleasure = (acc.pleasure - 12.0).max(0.0);
                acc.last_choice = FinanceChoice::WorkAndPay;
            }

            // 2. Pleasure / leisure spending (diner, bar, hobby, TV).
            if low_pleasure
                && let Some(acc) = self.accounts.get_mut(&id)
                && acc.cash >= 18
            {
                acc.cash -= 18;
                acc.pleasure = (acc.pleasure + 30.0).min(100.0);
                acc.last_choice = FinanceChoice::SplurgePleasure;
                rep.splurges += 1;
            }

            // 3. Compound daily loan interest (4% daily on delinquent/revolving debt).
            if let Some(acc) = self.accounts.get_mut(&id)
                && acc.loan_debt > 0
            {
                acc.loan_debt += ((acc.loan_debt as f32) * 0.04).ceil() as i64;
            }

            // 4. Pay daily rent, utility, TV, food & water bills; if short, try taking a bank loan.
            let shortfall = {
                let acc = &self.accounts[&id];
                (total_bills - acc.cash).max(0)
            };
            if shortfall > 0 {
                let loan_amt = (shortfall + total_bills).max(60);
                if self.take_loan(id, loan_amt, banks) {
                    rep.loans_taken += 1;
                }
            }

            let Some(acc) = self.accounts.get_mut(&id) else {
                continue;
            };
            if acc.cash >= total_bills {
                acc.cash -= total_bills;
                // Pay down loan when flush with cash.
                if acc.loan_debt > 0 && acc.cash > total_bills * 2 {
                    let repay = (acc.cash - total_bills * 2).min(acc.loan_debt);
                    acc.cash -= repay;
                    acc.loan_debt -= repay;
                    if let Some(branch) = banks.branches.get_mut(&bank_branch) {
                        branch.vault_cash = branch.vault_cash.saturating_add(repay as u32);
                    }
                }
                if acc.loan_debt == 0 {
                    acc.delinquent_days = 0;
                } else {
                    acc.delinquent_days = acc.delinquent_days.saturating_add(1);
                }
            } else {
                // Missed bills -> add unpaid balance to debt and increment delinquency.
                acc.loan_debt += total_bills - acc.cash;
                acc.cash = 0;
                acc.delinquent_days = acc.delinquent_days.saturating_add(1);
            }

            // 5. Repossession & foreclosure when debt piles up past 4 delinquent days!
            if acc.delinquent_days >= 4 && acc.loan_debt > 0 {
                if let Some(seized) = acc.possessions.pop() {
                    acc.loan_debt = (acc.loan_debt - seized.value).max(0);
                    if let Some(branch) = banks.branches.get_mut(&bank_branch) {
                        branch.vault_cash = branch.vault_cash.saturating_add(seized.value as u32);
                    }
                    acc.last_choice = FinanceChoice::Repossessed;
                    rep.possessions_repossessed += 1;
                } else if let Some(did) = deed_id
                    && let Some(deed) = properties.deeds.get_mut(&did)
                {
                    // No possessions left -> bank forecloses the house and lists it for sale!
                    deed.owner = bank_branch.clone();
                    deed.for_sale = true;
                    deed.tenant = None;
                    acc.deed_id = None;
                    acc.loan_debt = 0;
                    acc.delinquent_days = 0;
                    acc.status = SocialStatus::Homeless;
                    acc.last_choice = FinanceChoice::Repossessed;
                    rep.foreclosures += 1;
                }
            }

            // 6. Emergent homelessness, desperation crime, and upward mobility!
            if acc.deed_id.is_none() {
                // Can they afford to buy back into a cheap `for_sale` property?
                let affordable_deed = properties
                    .deeds
                    .values()
                    .filter(|d| d.for_sale && acc.cash >= d.market_value / 5)
                    .min_by_key(|d| d.market_value)
                    .map(|d| (d.id, d.market_value));
                if let Some((did, val)) = affordable_deed {
                    let down = val / 5;
                    if properties.buy_with_mortgage(did, format!("resident_{id}"), bank_branch.clone(), down, 90) {
                        acc.cash -= down;
                        acc.deed_id = Some(did);
                        acc.status = SocialStatus::Housed;
                        acc.last_choice = FinanceChoice::BoughtHome;
                        rep.housed_recoveries += 1;
                    }
                } else if acc.cash < food_water {
                    // Broke and homeless: law-abiding NPCs beg/scavenge, desperate
                    // low-law-abiding NPCs organically turn to crime.
                    if roll_01 > acc.law_abiding {
                        acc.cash += 35 + ((h >> 16) % 55) as i64;
                        acc.status = SocialStatus::Criminal;
                        acc.last_choice = FinanceChoice::CommitCrime;
                        rep.crimes_committed += 1;
                    } else {
                        acc.cash += 8 + ((h >> 16) % 12) as i64;
                        acc.status = SocialStatus::Homeless;
                        acc.last_choice = FinanceChoice::BegOrScavenge;
                    }
                } else if acc.status != SocialStatus::Criminal {
                    acc.status = SocialStatus::Homeless;
                }
            } else if acc.loan_debt > 0 {
                acc.status = SocialStatus::Indebted;
            } else if acc.cash >= 500 {
                acc.status = SocialStatus::Thriving;
            } else {
                acc.status = SocialStatus::Housed;
            }

            match acc.status {
                SocialStatus::Homeless => rep.homeless_count += 1,
                SocialStatus::Criminal => rep.criminal_count += 1,
                _ => {}
            }
            rep.total_debt += acc.loan_debt;
            pleasure_sum += acc.pleasure;
        }

        if rep.total_npcs > 0 {
            rep.avg_pleasure = pleasure_sum / rep.total_npcs as f32;
        }
        self.last_report = rep.clone();
        rep
    }
}

/// What an individual NPC considers genuinely fun/pleasurable when off shift,
/// driven organically by their continuous 8-axis sliding-scale personality
/// rather than binary archetypes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PleasureActivity {
    CombatSpar,
    ReadAndResearch,
    SocialHangout,
    LeadAndOrganize,
    WatchTvRelax,
    ParkBenchStroll,
    CraftAndTinker,
    TradeAndHustle,
}

/// Score every recreation/pleasure activity against an actor's continuous
/// sliding-scale personality axes (`courage`, `diligence`, `vitality`, `power`,
/// `agility`, `precision`, `ferocity`, `fear`) plus a tiny seeded daily mood
/// jitter so every NPC feels genuinely individual and alive.
#[allow(clippy::too_many_arguments)]
pub fn choose_pleasure_activity(
    courage: f32,
    diligence: f32,
    vitality: f32,
    power: f32,
    agility: f32,
    precision: f32,
    ferocity: f32,
    fear: f32,
    seed: u64,
) -> PleasureActivity {
    let jitter = |salt: u64| -> f32 {
        let h = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(salt.wrapping_mul(0xBF58_476D_1CE4_E5B9));
        let h = (h ^ (h >> 30)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (((h >> 32) & 0xFFFF) as f32 / 65535.0 - 0.5) * 0.16
    };
    let scored = [
        (PleasureActivity::CombatSpar, ferocity * 1.1 + courage * 0.7 + power * 0.6 - fear * 0.5 + jitter(1)),
        (PleasureActivity::ReadAndResearch, precision * 1.1 + diligence * 0.8 - ferocity * 0.5 + jitter(2)),
        (PleasureActivity::SocialHangout, agility * 0.7 + courage * 0.5 + vitality * 0.4 - fear * 0.6 + jitter(3)),
        (PleasureActivity::LeadAndOrganize, courage * 0.9 + diligence * 0.9 + power * 0.5 - fear * 0.4 + jitter(4)),
        (PleasureActivity::WatchTvRelax, fear * 1.1 - diligence * 0.9 - courage * 0.5 + jitter(5)),
        (PleasureActivity::ParkBenchStroll, vitality * 0.7 + agility * 0.6 - ferocity * 0.6 + jitter(6)),
        (PleasureActivity::CraftAndTinker, diligence * 1.0 + precision * 0.9 - agility * 0.2 + jitter(7)),
        (PleasureActivity::TradeAndHustle, diligence * 0.7 + courage * 0.6 + precision * 0.5 - fear * 0.3 + jitter(8)),
    ];
    scored
        .into_iter()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(PleasureActivity::SocialHangout, |(act, _)| act)
}

/// Generative Main Street storefront kind derived deterministically from a
/// lot's world coordinates & seed (Gen DRY 1: zero hardcoded shop placements).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShopKind {
    Diner,
    Hardware,
    Pharmacy,
    PawnShop,
    AutoGarage,
}

impl ShopKind {
    pub fn for_lot(seed: u64, x: i32, z: i32) -> Self {
        let h = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (x as i64 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ (z as i64 as u64).wrapping_mul(0x94D0_49BB_1331_11EB);
        match (h >> 16) % 5 {
            0 => Self::Diner,
            1 => Self::Hardware,
            2 => Self::Pharmacy,
            3 => Self::PawnShop,
            _ => Self::AutoGarage,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Diner => "Main St. Diner",
            Self::Hardware => "Town Hardware & Timber",
            Self::Pharmacy => "Suburb Pharmacy",
            Self::PawnShop => "Civic Pawn & Trade",
            Self::AutoGarage => "Apex Auto & Fuel",
        }
    }

    /// Dynamic price derived from live `market_prices` (zero static price tables).
    pub fn service_price(self, market_prices: &BTreeMap<String, f32>) -> i64 {
        let m = |k: &str, def: f32| market_prices.get(k).copied().unwrap_or(def);
        match self {
            Self::Diner => (m("food", 12.0) * 3.0).round() as i64,
            Self::Hardware => (m("scrap", 18.0) * 4.0).round() as i64,
            Self::Pharmacy => (m("food", 12.0) * 4.5).round() as i64,
            Self::PawnShop => (m("scrap", 18.0) * 2.5).round() as i64,
            Self::AutoGarage => (m("power", 20.0) * 3.5).round() as i64,
        }
    }
}

/// One emergent town contract generated directly from live simulation state
/// (Gen DRY 3: zero scripted quests).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmergentContract {
    pub title: String,
    pub item_needed: String,
    pub qty_needed: u32,
    pub reward_cash: i64,
}

/// Generate live neighborhood contracts from actual indebted NPCs, foreclosed
/// properties, and market prices.
pub fn generate_contracts_from_world(
    finances: &NpcFinanceLedger,
    properties: &PropertyLedger,
    market_prices: &BTreeMap<String, f32>,
) -> Vec<EmergentContract> {
    let mut out = Vec::new();
    let foreclosed = properties.deeds.values().filter(|d| d.for_sale).count();
    if foreclosed > 0 {
        let scrap_p = market_prices.get("scrap").copied().unwrap_or(18.0) as i64;
        out.push(EmergentContract {
            title: format!("Refurbish Foreclosed Lot ({foreclosed} on market)"),
            item_needed: "wood".to_string(),
            qty_needed: 5,
            reward_cash: (scrap_p * 18).max(400),
        });
    }
    let struggling = finances
        .accounts
        .values()
        .filter(|a| matches!(a.status, SocialStatus::Indebted | SocialStatus::Homeless))
        .count();
    if struggling > 0 {
        out.push(EmergentContract {
            title: format!("Community Relief Supply ({struggling} struggling residents)"),
            item_needed: "stone".to_string(),
            qty_needed: 4,
            reward_cash: 450 + (struggling as i64 * 15).min(600),
        });
    }
    out.push(EmergentContract {
        title: "Main Street Scrap Salvage Order".to_string(),
        item_needed: "scrap".to_string(),
        qty_needed: 3,
        reward_cash: (market_prices.get("scrap").copied().unwrap_or(20.0) as i64 * 16).max(320),
    });
    out
}

/// NPC Life 2: Autonomous persona-driven career & ambition actions any living NPC
/// can pursue symmetrically with the player based on their 8-axis `Personality`,
/// cash reserves, and organization membership.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NpcCareerAction {
    WorkShift,
    ShopGroceries,
    FoundOrg,
    RecruitNeighbor,
    ResearchPrototype,
    SliceTerminal,
    TradeStock,
    CampaignMayor,
    HuntBounty,
    StreetCrime,
}

/// Pure DRY 8-axis persona career selector: ANY NPC can choose ANY career action
/// based on their continuous personality traits, cash, and org membership.
#[allow(clippy::too_many_arguments)]
pub fn choose_persona_career(
    courage: f32,
    diligence: f32,
    vitality: f32,
    power: f32,
    agility: f32,
    precision: f32,
    ferocity: f32,
    fear: f32,
    cash: i64,
    has_org: bool,
    seed: u64,
) -> NpcCareerAction {
    if cash < 25 && (ferocity > 0.25 || fear > 0.35) {
        return NpcCareerAction::StreetCrime;
    }
    if cash >= 600 && !has_org && (power + courage) > 0.75 {
        return NpcCareerAction::FoundOrg;
    }
    let jitter = ((seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 48) as f32 / 65535.0) * 0.22;
    let scores = [
        (NpcCareerAction::ResearchPrototype, diligence * 0.8 + precision * 0.9 + jitter),
        (
            NpcCareerAction::RecruitNeighbor,
            if has_org { power * 0.8 + courage * 0.6 + 0.35 } else { -1.0 },
        ),
        (NpcCareerAction::SliceTerminal, agility * 0.7 + precision * 0.8 + fear * 0.4),
        (
            NpcCareerAction::TradeStock,
            if cash >= 200 { diligence * 0.7 + power * 0.5 + 0.25 } else { -1.0 },
        ),
        (NpcCareerAction::CampaignMayor, power * 0.85 + courage * 0.55 - ferocity * 0.4),
        (NpcCareerAction::HuntBounty, ferocity * 0.75 + courage * 0.75 + vitality * 0.3),
        (NpcCareerAction::WorkShift, diligence * 0.65 + vitality * 0.35 + 0.15),
    ];
    scores
        .into_iter()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(NpcCareerAction::WorkShift, |(act, _)| act)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::property::{ParcelBounds, PropertyKind};

    #[test]
    fn persona_career_selection_and_shift_groceries_are_dry() {
        assert_eq!(
            choose_persona_career(0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.8, 0.6, 10, false, 1),
            NpcCareerAction::StreetCrime
        );
        assert_eq!(
            choose_persona_career(0.8, 0.2, 0.1, 0.9, 0.0, 0.0, 0.0, 0.0, 900, false, 2),
            NpcCareerAction::FoundOrg
        );
        assert_eq!(
            choose_persona_career(0.0, 0.95, 0.0, 0.0, 0.0, 0.95, -0.3, 0.0, 150, false, 3),
            NpcCareerAction::ResearchPrototype
        );
        let mut fin = NpcFinanceLedger::default();
        fin.enroll(7, "Bank", None, 20, 40, 0.8, vec![]);
        assert_eq!(fin.pay_workplace_shift(7, 15), 15);
        assert_eq!(fin.accounts[&7].cash, 35);
        assert!(fin.buy_groceries_in_person(7, 6));
        assert_eq!(fin.accounts[&7].cash, 29);
    }

    #[test]
    fn generative_shops_and_contracts_derive_from_live_world_state() {
        let mut prices = BTreeMap::new();
        prices.insert("food".to_string(), 15.0);
        prices.insert("scrap".to_string(), 25.0);
        assert_eq!(ShopKind::Diner.service_price(&prices), 45);
        assert_eq!(ShopKind::Hardware.service_price(&prices), 100);
        let mut props = PropertyLedger::default();
        props.register_parcel(
            "Foreclosed Lot",
            "d1",
            PropertyKind::House,
            "bank",
            ParcelBounds { min_x: 0.0, min_z: 0.0, max_x: 10.0, max_z: 10.0 },
            1,
            true,
        );
        let fin = NpcFinanceLedger::default();
        let contracts = generate_contracts_from_world(&fin, &props, &prices);
        assert!(contracts.len() >= 2);
        assert!(contracts[0].reward_cash >= 400);
    }

    #[test]
    fn sliding_scale_personality_drives_distinct_pleasure_activities() {
        let brawler = choose_pleasure_activity(0.9, 0.0, 0.5, 0.9, 0.2, 0.0, 1.0, 0.0, 7);
        let scholar = choose_pleasure_activity(0.0, 0.9, 0.1, -0.2, 0.0, 1.0, -0.8, 0.2, 7);
        let couch_potato = choose_pleasure_activity(-0.8, -0.9, 0.0, -0.4, -0.3, 0.0, -0.5, 1.0, 7);
        assert_eq!(brawler, PleasureActivity::CombatSpar);
        assert_eq!(scholar, PleasureActivity::ReadAndResearch);
        assert_eq!(couch_potato, PleasureActivity::WatchTvRelax);
    }

    #[test]
    fn slacker_npc_accumulates_loans_and_loses_possessions_then_home() {
        let mut props = PropertyLedger::default();
        let mut banks = BankingSystem::default();
        banks.open_branch("First Suburb Bank", "townspeople", 100_000, 0.002);
        let deed = props.register_parcel(
            "Lot #1 Residence",
            "neighborhood_t1",
            PropertyKind::House,
            "resident_1",
            ParcelBounds { min_x: 0.0, min_z: 0.0, max_x: 20.0, max_z: 30.0 },
            2,
            false,
        );
        let mut fin = NpcFinanceLedger::default();
        fin.enroll(
            1,
            "First Suburb Bank",
            Some(deed),
            10,
            50,
            0.05, // slacker who stays home
            vec![
                Possession { item: "tv".into(), value: 80 },
                Possession { item: "couch".into(), value: 60 },
            ],
        );
        let mut saw_repo = false;
        let mut saw_foreclosure = false;
        for d in 1..=14 {
            let r = fin.step_day(&mut props, &mut banks, 42, d);
            if r.possessions_repossessed > 0 {
                saw_repo = true;
            }
            if r.foreclosures > 0 {
                saw_foreclosure = true;
            }
        }
        assert!(saw_repo, "delinquent slacker should have possessions repossessed");
        assert!(saw_foreclosure, "unpaid debt after losing possessions should foreclose home");
        assert!(props.deeds[&deed].for_sale, "foreclosed home should be listed for sale");
    }

    #[test]
    fn canonical_pleasure_scale_and_zero_sum_transfer_conserve_state() {
        let mut fin = NpcFinanceLedger::default();
        fin.enroll(1, "Bank", None, 100, 50, 0.8, Vec::new());
        fin.enroll(2, "Bank", None, 40, 50, 0.8, Vec::new());

        assert!((fin.pleasure_fraction_of(1) - 0.70).abs() < 1e-5);
        let pct = fin.add_pleasure_fraction(1, 0.15);
        assert!((pct - 85.0).abs() < 1e-5, "must stay on 0..100 scale, not crush to 1.0");
        assert!((fin.pleasure_fraction_of(1) - 0.85).abs() < 1e-5);

        assert!(fin.transfer(1, 2, 30));
        assert_eq!(fin.cash_of(1), 70);
        assert_eq!(fin.cash_of(2), 70);
        assert!(!fin.transfer(1, 2, 500));
        assert_eq!(fin.cash_of(1) + fin.cash_of(2), 140);
    }
}
