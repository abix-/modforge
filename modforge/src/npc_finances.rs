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
use crate::economy::ConservedTownStock;
use crate::property::PropertyLedger;

/// One physical possession an NPC owns that can be bought, sold, or repossessed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Possession {
    pub item: String,
    pub value: i64,
}

/// In a live town only items still carried by this borrower may be taken.
/// Standalone economies keep their possessions directly in the account.
pub struct Collateral<'a> {
    pub bags: BTreeMap<u64, &'a mut crate::item::Inventory>,
    pub values: &'a [(&'a str, i64)],
}

impl Collateral<'_> {
    fn take(&mut self, id: u64) -> Option<Possession> {
        let bag = self.bags.get_mut(&id)?;
        for &(item, value) in self.values {
            if value <= 0 {
                continue;
            }
            let Some(slot) = bag.slots.iter().position(|s| {
                s.as_ref()
                    .is_some_and(|stack| stack.item == item && stack.available_for_use())
            }) else {
                continue;
            };
            let taken = bag.remove(slot, 1)?;
            return Some(Possession {
                item: taken.item,
                value,
            });
        }
        None
    }
}

pub const MISSED_INTEREST_LIMIT: u32 = 4;

struct Recovery {
    asset: String,
    credit: i64,
    home: bool,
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
    /// Physical shift settled since the last household close.
    ShiftPaid,
    /// No further personal decisions. Retain balances and property history.
    Retired,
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
    /// Planning reserves for actual visits. Neither field is a standing bill.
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

/// Cash paid and debt rolled forward are distinct parts of the same charge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoanInterest {
    pub paid: i64,
    pub unpaid: i64,
}

/// Outstanding municipal charges follow the paying account, never the
/// occupant, deed or current household representative. Stored separately
/// from bank principal and from the positional Universe snapshot.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UtilityLedger {
    closed: Option<u32>,
    unpaid: BTreeMap<u64, i64>,
}

impl UtilityLedger {
    pub fn is_empty(&self) -> bool {
        self.closed.is_none() && self.unpaid.is_empty()
    }

    pub fn owed(&self, account: u64) -> i64 {
        self.unpaid.get(&account).copied().unwrap_or(0).max(0)
    }
}

#[derive(Default)]
pub(crate) struct HouseholdClose {
    pub utilities: Option<(i64, i64)>,
    pub notice: Option<String>,
    pub interest: LoanInterest,
}

impl NpcFinanceAccount {
    /// Personal loan rate, separate from the bank's deposit yield. Round up
    /// to whole currency units without floating point or intermediate overflow.
    pub fn interest_on(debt: i64) -> i64 {
        if debt <= 0 { 0 } else { 1 + (debt - 1) / 125 }
    }

    pub fn interest_at(debt: i64, daily_rate: f32) -> i64 {
        if debt <= 0 {
            return 0;
        }
        if (daily_rate - 0.008).abs() < 1e-6 {
            return Self::interest_on(debt);
        }
        ((debt as f64) * (daily_rate.max(0.0) as f64))
            .ceil()
            .max(1.0) as i64
    }

    /// Settle opening debt before any new advances. A rejected bank transfer
    /// is not a borrower shortfall. Validate both balances before writing.
    fn settle_interest_at(
        &mut self,
        banks: &mut BankingSystem,
        daily_rate: f32,
    ) -> Option<LoanInterest> {
        if !self.active() || self.cash < 0 || self.loan_debt < 0 {
            return None;
        }
        let due = Self::interest_at(self.loan_debt, daily_rate);
        if due == 0 {
            return Some(LoanInterest::default());
        }
        let paid = due.min(self.cash);
        let unpaid = due - paid;
        let debt = self.loan_debt.checked_add(unpaid)?;
        let branch = banks.branches.get(&self.bank_branch)?;
        if branch.vault_cash == u32::MAX {
            return None;
        }
        if paid > 0 && !self.bank_transfer(banks, -paid, false) {
            return None;
        }
        self.loan_debt = debt;
        Some(LoanInterest { paid, unpaid })
    }

    /// Only a successfully assessed, unpaid installment advances the streak.
    /// A missing branch cannot count as a missed payment or trigger a seizure.
    fn missed_interest(
        &mut self,
        payment: Option<LoanInterest>,
        properties: &mut PropertyLedger,
        collateral: Option<&mut Collateral<'_>>,
    ) -> Option<Recovery> {
        let payment = payment?;
        if payment.unpaid == 0 || self.loan_debt <= 0 {
            self.delinquent_days = 0;
            return None;
        }
        self.delinquent_days = self.delinquent_days.saturating_add(1);
        if self.delinquent_days < MISSED_INTEREST_LIMIT {
            return None;
        }

        let item = match collateral {
            Some(live) => {
                // Do not skip an unavailable body and take its home instead.
                if !live.bags.contains_key(&self.actor_id) {
                    return None;
                }
                live.take(self.actor_id)
            }
            None => self
                .possessions
                .iter()
                .rposition(|p| p.value > 0 && !p.item.is_empty())
                .map(|index| self.possessions.remove(index)),
        };
        let (asset, value, home) = if let Some(item) = item {
            (item.item, item.value, false)
        } else {
            let id = self.deed_id?;
            let deed = properties.deeds.get_mut(&id)?;
            if deed.id != id
                || deed.kind != crate::property::PropertyKind::House
                || !self.represents(&deed.owner)
                || deed.market_value <= 0
                || deed.for_sale
                || deed.tenant.is_some()
                || deed.mortgage_remaining != 0
                || deed.lender.is_some()
            {
                return None;
            }
            deed.foreclose(self.bank_branch.clone());
            self.deed_id = None;
            self.status = SocialStatus::Homeless;
            (deed.name.clone(), deed.market_value, true)
        };
        let credit = value.min(self.loan_debt);
        self.loan_debt -= credit;
        self.delinquent_days = 0;
        self.last_choice = FinanceChoice::Repossessed;
        Some(Recovery {
            asset,
            credit,
            home,
        })
    }

    pub fn collateral_at_risk(&self) -> bool {
        self.active() && self.loan_debt > 0 && self.delinquent_days >= MISSED_INTEREST_LIMIT - 1
    }

    pub fn active(&self) -> bool {
        self.last_choice != FinanceChoice::Retired
    }

    pub fn autonomous(&self) -> bool {
        self.active() && !self.player_controlled
    }

    pub(crate) fn represents(&self, owner: &str) -> bool {
        self.active()
            && if self.player_controlled {
                owner == "player"
            } else {
                crate::economy::resident_id(owner) == Some(self.actor_id)
            }
    }

    /// Walk-in wages and daily salary settle the same day of resident work.
    pub(crate) fn owes_resident_wage(&self) -> bool {
        self.autonomous() && self.last_choice != FinanceChoice::ShiftPaid
    }

    /// Positive cash goes to the customer. Negative cash goes to the branch.
    fn receive_from(&mut self, funds: &mut i64, amount: i64) -> bool {
        if amount <= 0 || *funds < amount {
            return false;
        }
        let Some(balance) = self.cash.checked_add(amount) else {
            return false;
        };
        *funds -= amount;
        self.cash = balance;
        true
    }

    /// Loan principal changes by the same signed amount as the wallet.
    pub(crate) fn bank_balances(
        &self,
        banks: &BankingSystem,
        cash: i64,
        principal: bool,
    ) -> Option<(i64, i64, u32)> {
        if !self.active() || self.cash < 0 || self.loan_debt < 0 {
            return None;
        }
        let branch = banks.branches.get(&self.bank_branch)?;
        if cash == 0 || (cash > 0 && branch.insolvent) {
            return None;
        }
        let wallet = self.cash.checked_add(cash)?;
        let debt = if principal {
            self.loan_debt.checked_add(cash)?
        } else {
            self.loan_debt
        };
        let vault = u32::try_from(i64::from(branch.vault_cash).checked_sub(cash)?).ok()?;
        (wallet >= 0 && debt >= 0).then_some((wallet, debt, vault))
    }

    pub fn can_adjust_loan(&self, banks: &BankingSystem, amount: i64) -> bool {
        self.bank_balances(banks, amount, true).is_some()
    }

    pub(crate) fn bank_transfer(
        &mut self,
        banks: &mut BankingSystem,
        cash: i64,
        principal: bool,
    ) -> bool {
        let Some((wallet, debt, vault)) = self.bank_balances(banks, cash, principal) else {
            return false;
        };
        let Some(branch) = banks.branches.get_mut(&self.bank_branch) else {
            return false;
        };
        branch.vault_cash = vault;
        self.cash = wallet;
        self.loan_debt = debt;
        true
    }

    pub fn repay(&mut self, banks: &mut BankingSystem, amount: i64) -> bool {
        if amount <= 0 || !self.bank_transfer(banks, -amount, true) {
            return false;
        }
        if self.loan_debt == 0 {
            self.delinquent_days = 0;
        }
        true
    }

    fn provisions_budget(&self) -> i64 {
        self.daily_food_cost
            .max(0)
            .saturating_add(self.daily_water_cost.max(0))
    }

    pub fn repayment_limit(&self, limit: i64, reserve: i64) -> i64 {
        self.loan_debt
            .min(limit)
            .min(self.cash.saturating_sub(reserve.max(0)))
            .max(0)
    }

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
    /// Rebuilt from physical residents. Standalone simulations have no host census.
    #[serde(skip)]
    present: Option<std::collections::BTreeSet<u64>>,
    // Derived from the controlled body, never copied into a snapshot.
    #[serde(skip)]
    control: Option<(u64, u64)>,
    // Standalone days retain balances in memory. Episode hosts supply
    // the durable ledger alongside their versioned world resources.
    #[serde(skip)]
    pub(crate) standalone_utilities: UtilityLedger,
}

#[derive(Default)]
struct HomeBill {
    due: i64,
    housing: i64,
    renting: bool,
}

impl HomeBill {
    fn add(&mut self, other: Self) {
        self.due = self.due.saturating_add(other.due);
        self.housing = self.housing.saturating_add(other.housing);
        self.renting |= other.renting;
    }
}

/// A forecast only. A bill stays on its original account until actual settlement.
#[derive(Clone, Copy, Debug)]
pub struct SpendingBudget {
    pub essentials: i64,
    pub spare: i64,
}

impl NpcFinanceLedger {
    /// Old counters counted days with principal, including days paid in full.
    /// Preserve balances and assets, but never infer missed payments from them.
    pub fn reset_legacy_misses(&mut self) {
        for account in self.accounts.values_mut() {
            account.delinquent_days = 0;
        }
    }

    pub(crate) fn observe_residents(&mut self, ids: impl IntoIterator<Item = u64>) {
        let present = self.present.get_or_insert_with(Default::default);
        present.clear();
        present.extend(ids);
    }

    pub fn bind_control(&mut self, household: u64, citizen: Option<u64>) {
        self.control = citizen.map(|id| (household, id));
    }

    pub fn controlled_citizen(&self, account: u64) -> Option<u64> {
        self.control
            .filter(|(payer, _)| *payer == account)
            .map(|(_, citizen)| citizen)
    }

    /// A displayed offer can outlive its original holder. Check the
    /// person and payer again before any personal claim is settled.
    pub fn represents_worker(&self, actor: crate::universe::trade::Representative) -> bool {
        let Some(account) = self.worker(actor.account) else {
            return false;
        };
        if account.player_controlled {
            self.controlled_citizen(actor.account).map_or_else(
                || self.present.is_none() && actor.citizen == actor.account,
                |id| id == actor.citizen && id != 0,
            )
        } else {
            actor.citizen == actor.account
        }
    }

    /// The household pays during control. Preserve the personal balance,
    /// shift receipt and employer until the body returns to the town roster.
    pub(crate) fn suspend_resident(&mut self, id: u64) {
        if let Some(present) = &mut self.present {
            present.remove(&id);
        }
    }

    /// Standing obligations and ownership survive a temporary change of control.
    /// A mismatched or retired row is never authority to move money.
    pub(crate) fn account(&self, id: u64) -> Option<&NpcFinanceAccount> {
        self.accounts
            .get(&id)
            .filter(|a| id != 0 && a.actor_id == id && a.active())
    }

    /// Validate a daily recipient before using the ID for a household benefit.
    pub(crate) fn household_id(&self, household: Option<(&str, u64)>) -> Option<u64> {
        let ("player", id) = household? else {
            return None;
        };
        self.account(id)?.player_controlled.then_some(id)
    }

    /// A conflicting payer binding authorizes neither household nor resident
    /// payments for that ID. Other residents still close their own accounts.
    pub(crate) fn daily_account(
        &self,
        id: u64,
        household: Option<(&str, u64)>,
    ) -> Option<&NpcFinanceAccount> {
        let account = self.account(id)?;
        if household.is_some_and(|(_, payer)| id == payer) {
            self.household_id(household).map(|_| account)
        } else {
            account.autonomous().then_some(account)
        }
    }

    pub(crate) fn owner(&self, name: &str, household: Option<(&str, u64)>) -> Option<u64> {
        let id = household
            .filter(|(key, _)| *key == name)
            .map(|(_, id)| id)
            .or_else(|| crate::economy::resident_id(name))?;
        let account = self.account(id)?;
        if account.player_controlled {
            // Auction collection uses a citizen-specific claim against the
            // household. No other alias can spend that wallet.
            let claim = name.strip_prefix("citizen:").is_some_and(|digits| {
                !digits.starts_with('0')
                    && digits.bytes().all(|b| b.is_ascii_digit())
                    && digits.parse::<u64>().is_ok()
            });
            return (household == Some((name, id)) && (name == "player" || claim)).then_some(id);
        }
        if household
            .is_some_and(|(key, payer)| payer == id && crate::economy::resident_id(key) != Some(id))
        {
            return None;
        }
        account.represents(name).then_some(id)
    }

    pub fn worker(&self, id: u64) -> Option<&NpcFinanceAccount> {
        self.account(id).filter(|a| {
            a.player_controlled
                || (self.control.is_none_or(|(_, citizen)| citizen != id)
                    && self.present.as_ref().is_none_or(|ids| ids.contains(&id)))
        })
    }

    pub(crate) fn worker_mut(&mut self, id: u64) -> Option<&mut NpcFinanceAccount> {
        self.worker(id)?;
        self.accounts.get_mut(&id)
    }

    pub fn available_resident(&self, id: u64) -> bool {
        self.worker(id).is_some_and(|a| a.autonomous())
    }

    pub fn retain_contracts(&self, members: &mut Vec<u64>) {
        let mut seen = std::collections::BTreeSet::new();
        members.retain(|&id| {
            self.account(id).is_some_and(NpcFinanceAccount::autonomous) && seen.insert(id)
        });
    }

    /// Temporary absence suspends pay. Only the workers owed money leave on default.
    pub fn pay_contracts(
        &mut self,
        payer: u64,
        members: &mut Vec<u64>,
        rate: i64,
    ) -> Result<i64, crate::economy::PaymentFailure> {
        use crate::economy::PaymentFailure::{InsufficientFunds, Unresolved};
        if self.worker(payer).is_none()
            || rate <= 0
            || members.iter().any(|&id| {
                id == payer
                    || self
                        .accounts
                        .get(&id)
                        .is_none_or(|a| a.actor_id != id || a.player_controlled)
            })
        {
            return Err(Unresolved);
        }
        self.retain_contracts(members);
        let working: Vec<_> = members
            .iter()
            .copied()
            .filter(|&id| self.available_resident(id))
            .collect();
        if working.is_empty() {
            return Ok(0);
        }
        let count = i64::try_from(working.len()).map_err(|_| Unresolved)?;
        let due = rate.checked_mul(count).ok_or(Unresolved)?;
        match self.settle_group(payer, &working, due) {
            Ok(()) => Ok(due),
            Err(InsufficientFunds) => {
                members.retain(|id| !working.contains(id));
                Err(InsufficientFunds)
            }
            Err(Unresolved) => Err(Unresolved),
        }
    }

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
        self.accounts
            .entry(actor_id)
            .or_insert_with(|| NpcFinanceAccount {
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
                status: if deed_id.is_some() {
                    SocialStatus::Housed
                } else {
                    SocialStatus::Homeless
                },
                delinquent_days: 0,
                possessions,
                last_choice: FinanceChoice::WorkAndPay,
                player_controlled: false,
            });
    }

    /// Read an actor's current cash balance (`Cohesion-2`).
    pub fn cash_of(&self, actor_id: u64) -> i64 {
        self.accounts.get(&actor_id).map_or(0, |a| a.cash)
    }

    /// A balance survives absence and retirement. Only a current participant
    /// may commit it or claim a free unit. Zero cost still requires identity.
    pub fn can_spend(&self, actor: u64, amount: i64) -> bool {
        amount >= 0
            && self
                .worker(actor)
                .is_some_and(|a| amount == 0 || a.cash >= amount)
    }

    fn debit_validated(&mut self, actor: u64, amount: i64) {
        self.accounts.get_mut(&actor).expect("validated payer").cash -= amount;
    }

    pub fn try_debit(&mut self, actor_id: u64, amount: i64) -> bool {
        if !self.can_spend(actor_id, amount) {
            return false;
        }
        self.debit_validated(actor_id, amount);
        true
    }

    /// Credit `amount` to `actor_id` if enrolled (`Cohesion-2`).
    pub fn credit(&mut self, actor_id: u64, amount: i64) -> bool {
        if amount <= 0 || self.account(actor_id).is_none() {
            return false;
        }
        let Some(acc) = self.accounts.get_mut(&actor_id) else {
            return false;
        };
        let Some(balance) = acc.cash.checked_add(amount) else {
            return false;
        };
        acc.cash = balance;
        true
    }

    /// Zero-sum conserved cash transfer between two enrolled actors (`Cohesion-2` + `DRY-6`).
    pub fn transfer(&mut self, from_actor: u64, to_actor: u64, amount: i64) -> bool {
        if amount < 0 || from_actor == to_actor {
            return false;
        }
        if self
            .worker(to_actor)
            .and_then(|to| to.cash.checked_add(amount))
            .is_none()
        {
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

    /// Split a fixed bill among distinct recipients or leave every wallet untouched.
    pub fn pay_group(&mut self, payer: u64, members: &[u64], total: i64) -> bool {
        self.settle_group(payer, members, total).is_ok()
    }

    fn settle_group(
        &mut self,
        payer: u64,
        members: &[u64],
        total: i64,
    ) -> Result<(), crate::economy::PaymentFailure> {
        use crate::economy::PaymentFailure::{InsufficientFunds, Unresolved};
        let count = i64::try_from(members.len()).map_err(|_| Unresolved)?;
        if count == 0 || total < count || total % count != 0 {
            return Err(Unresolved);
        }
        let share = total / count;
        let mut balances = BTreeMap::new();
        for &id in members {
            if id == payer || balances.contains_key(&id) {
                return Err(Unresolved);
            }
            let next = self
                .worker(id)
                .and_then(|a| a.cash.checked_add(share))
                .ok_or(Unresolved)?;
            balances.insert(id, next);
        }
        let cash = self.worker(payer).ok_or(Unresolved)?.cash;
        if cash < 0 {
            return Err(Unresolved);
        }
        if cash < total {
            return Err(InsufficientFunds);
        }
        self.debit_validated(payer, total);
        for (id, balance) in balances {
            self.accounts
                .get_mut(&id)
                .expect("validated recipient")
                .cash = balance;
        }
        Ok(())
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
        let Some(acc) = self.worker_mut(actor_id) else {
            return false;
        };
        if amount <= 0 || !acc.bank_transfer(banks, amount, true) {
            return false;
        }
        if acc.last_choice != FinanceChoice::ShiftPaid {
            acc.last_choice = FinanceChoice::TakeBankLoan;
        }
        true
    }

    /// A rejected payment leaves the employer's original funds available.
    pub fn pay_from(&mut self, funds: &mut i64, actor: u64, amount: i64) -> bool {
        self.account(actor).is_some()
            && self
                .accounts
                .get_mut(&actor)
                .is_some_and(|account| account.receive_from(funds, amount))
    }

    fn till_accepts(town: &ConservedTownStock, key: &str, price: i64) -> bool {
        town.shop_treasury
            .get(key)
            .is_none_or(|balance| balance.checked_add(price).is_some())
    }

    pub(crate) fn can_purchase(
        &self,
        town: &ConservedTownStock,
        actor: u64,
        price: i64,
        till: Option<&str>,
        stock: Option<(&str, u32)>,
    ) -> bool {
        self.can_spend(actor, price)
            && till.is_none_or(|key| Self::till_accepts(town, key, price))
            && stock.is_none_or(|(key, qty)| qty > 0 && town.stock_of(key) >= qty)
    }

    /// The cash, till and stock checks stay under the same exclusive borrow.
    #[cfg(test)]
    pub(crate) fn purchase(
        &mut self,
        town: &mut ConservedTownStock,
        actor: u64,
        price: i64,
        till: Option<&str>,
        stock: Option<(&str, u32)>,
    ) -> bool {
        self.purchase_if(town, actor, price, till, stock, || Some(()))
            .is_some()
    }

    pub(crate) fn purchase_if<T>(
        &mut self,
        town: &mut ConservedTownStock,
        actor: u64,
        price: i64,
        till: Option<&str>,
        stock: Option<(&str, u32)>,
        accept: impl FnOnce() -> Option<T>,
    ) -> Option<T> {
        if !self.can_purchase(town, actor, price, till, stock) {
            return None;
        }
        let accepted = accept()?;
        self.post_charge(town, actor, price, till);
        if let Some((key, qty)) = stock {
            let taken = town.take_stock(key, qty);
            debug_assert!(taken);
        }
        Some(accepted)
    }

    pub(crate) fn collect_stakes(
        &mut self,
        town: &mut ConservedTownStock,
        entrants: &[u64],
        stake: i64,
        till: &str,
    ) -> Option<i64> {
        let current = town.shop_treasury.get(till).copied().unwrap_or(0);
        let total = stake.checked_mul(i64::try_from(entrants.len()).ok()?)?;
        let pot = current.checked_add(total)?;
        let mut seen = std::collections::BTreeSet::new();
        if stake <= 0
            || current < 0
            || entrants.is_empty()
            || !entrants
                .iter()
                .all(|&id| seen.insert(id) && self.can_spend(id, stake))
        {
            return None;
        }
        for &id in entrants {
            self.post_charge(town, id, stake, Some(till));
        }
        Some(pot)
    }

    /// Cash and till capacity have been checked under the same exclusive borrow.
    fn post_charge(
        &mut self,
        town: &mut ConservedTownStock,
        actor: u64,
        price: i64,
        till: Option<&str>,
    ) {
        self.debit_validated(actor, price);
        if let Some(key) = till {
            town.deposit_treasury(key, price);
        }
    }

    /// Collect only cash actually available. Loan decisions belong to the
    /// controller. A utility shortfall is never principal owed to a bank.
    fn pay_utilities(
        &mut self,
        town: &mut ConservedTownStock,
        id: u64,
        due: i64,
        loan: Option<(&mut BankingSystem, &mut FinanceDayReport)>,
    ) -> Option<i64> {
        const TILL: &str = "town_civic";
        let cash = self.account(id)?.cash.max(0);
        if !Self::till_accepts(town, TILL, due) {
            return None;
        }
        if cash < due
            && let Some((banks, report)) = loan
            && self.take_loan(id, (due - cash).saturating_add(due).max(60), banks)
        {
            report.loans_taken += 1;
        }
        let paid = self.cash_of(id).clamp(0, due);
        self.post_charge(town, id, paid, Some(TILL));
        Some(paid)
    }

    /// Close recurring obligations. Meals, water and leisure settle at their
    /// actual sources, including on days with no visits or no stock.
    pub fn step_day(
        &mut self,
        properties: &mut PropertyLedger,
        banks: &mut BankingSystem,
        town: &mut crate::economy::ConservedTownStock,
        seed: u64,
        day: u32,
    ) -> FinanceDayReport {
        let mut utilities = std::mem::take(&mut self.standalone_utilities);
        let report = self
            .close_day(
                properties,
                banks,
                town,
                seed,
                day,
                None,
                None,
                &mut utilities,
            )
            .0;
        self.standalone_utilities = utilities;
        report
    }

    // Forecast and close must agree even when the landlord has a mortgage
    // and a different person pays rent and utilities.
    fn home_bills(
        &self,
        properties: &PropertyLedger,
        household: Option<(&str, u64)>,
        mut post: impl FnMut(u64, HomeBill),
    ) {
        let payer = |name: &str| self.owner(name, household);
        for (&key, deed) in &properties.deeds {
            if key != deed.id {
                continue;
            }
            let mortgage = deed.next_payment();
            if mortgage > 0
                && let Some(id) = payer(&deed.owner)
            {
                post(
                    id,
                    HomeBill {
                        housing: mortgage,
                        ..Default::default()
                    },
                );
            }
            let Some(id) = deed.utility_payer().and_then(&payer) else {
                continue;
            };
            let renting = deed.tenant.is_some();
            post(
                id,
                HomeBill {
                    due: deed.residential_utilities(),
                    renting,
                    housing: if renting { deed.daily_rent.max(0) } else { 0 },
                },
            );
        }
    }

    pub(crate) fn budget(
        &self,
        properties: &PropertyLedger,
        utilities: &UtilityLedger,
        id: u64,
    ) -> Option<SpendingBudget> {
        let account = self.worker(id)?;
        let mut bill = HomeBill::default();
        self.home_bills(
            properties,
            account.player_controlled.then_some(("player", id)),
            |payer, charge| {
                if payer == id {
                    bill.add(charge);
                }
            },
        );
        let essentials = account
            .provisions_budget()
            .saturating_add(NpcFinanceAccount::interest_on(account.loan_debt))
            .saturating_add(utilities.owed(id))
            .saturating_add(bill.due)
            .saturating_add(bill.housing);
        Some(SpendingBudget {
            essentials,
            spare: account.cash.saturating_sub(essentials).max(0),
        })
    }

    pub(crate) fn close_day(
        &mut self,
        properties: &mut PropertyLedger,
        banks: &mut BankingSystem,
        town: &mut ConservedTownStock,
        seed: u64,
        day: u32,
        household: Option<(&str, u64)>,
        collateral: Option<&mut Collateral<'_>>,
        utilities: &mut UtilityLedger,
    ) -> (FinanceDayReport, HouseholdClose) {
        self.close_day_with_rates(
            properties,
            banks,
            town,
            seed,
            day,
            household,
            collateral,
            utilities,
            |_| 0.008,
            1.0,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn close_day_with_rates(
        &mut self,
        properties: &mut PropertyLedger,
        banks: &mut BankingSystem,
        town: &mut ConservedTownStock,
        seed: u64,
        day: u32,
        household: Option<(&str, u64)>,
        mut collateral: Option<&mut Collateral<'_>>,
        utilities: &mut UtilityLedger,
        mut rate_for: impl FnMut(u64) -> f32,
        utility_mult: f32,
    ) -> (FinanceDayReport, HouseholdClose) {
        // Snapshot obligations before a foreclosure or sale can change the
        // occupant. A saved address is not proof of an active lease.
        if utilities.closed.is_some_and(|last| day <= last) {
            return (FinanceDayReport::default(), HouseholdClose::default());
        }
        utilities.closed = Some(day);
        let mut bills = BTreeMap::<u64, HomeBill>::new();
        self.home_bills(properties, household, |id, bill| {
            bills.entry(id).or_default().add(bill)
        });
        let mut receipt = HouseholdClose::default();
        let controlled = self.household_id(household);
        let ids: Vec<u64> = self
            .accounts
            .keys()
            .copied()
            .filter(|&id| self.daily_account(id, household).is_some())
            .collect();
        let mut rep = FinanceDayReport::default();
        let mut pleasure_sum = 0.0f32;
        // A day still closes for an absent worker. Do not block tomorrow's
        // shift or run today's spending decisions for an absent person.
        for account in self.accounts.values_mut() {
            if account.last_choice == FinanceChoice::ShiftPaid
                && self
                    .present
                    .as_ref()
                    .is_some_and(|ids| !ids.contains(&account.actor_id))
            {
                account.last_choice = FinanceChoice::WorkAndPay;
            }
        }

        for id in ids {
            // One account, one close, in account order. Only autonomous
            // decisions can request credit or make an extra repayment.
            let bill = bills.remove(&id).unwrap_or_default();
            let resident = self.available_resident(id);
            let Some(account) = self.accounts.get_mut(&id) else {
                continue;
            };
            let worked = account.last_choice == FinanceChoice::ShiftPaid;
            let interest = account.settle_interest_at(banks, rate_for(id));
            let recovery = account.missed_interest(interest, properties, collateral.as_deref_mut());
            let household_account = Some(id) == controlled;
            if household_account {
                if let Some(loss) = &recovery {
                    receipt.notice = Some(format!(
                        "Repossessed {}. Loan reduced by ${}.",
                        loss.asset, loss.credit
                    ));
                } else if interest.is_some_and(|i| i.unpaid > 0) {
                    receipt.notice = Some(format!(
                        "Missed interest: {} of {MISSED_INTEREST_LIMIT}. Collateral at risk.",
                        account.delinquent_days.min(MISSED_INTEREST_LIMIT)
                    ));
                }
                receipt.interest = interest.unwrap_or_default();
            }

            // No loan decisions for absent or controlled residents. Even a
            // closed till leaves the full obligation on the original account.
            let scaled_bill = ((bill.due as f32) * utility_mult.clamp(0.1, 2.0))
                .round()
                .max(0.0) as i64;
            let due = utilities.owed(id).saturating_add(scaled_bill);
            let mut outstanding = 0;
            if due > 0 {
                let loan = (resident && !household_account).then_some((&mut *banks, &mut rep));
                let paid = self.pay_utilities(town, id, due, loan).unwrap_or(0);
                outstanding = due - paid;
                if outstanding > 0 {
                    utilities.unpaid.insert(id, outstanding);
                } else {
                    utilities.unpaid.remove(&id);
                }
                if household_account {
                    receipt.utilities = Some((due, paid));
                }
            }
            if household_account || !resident {
                continue;
            }
            rep.total_npcs += 1;
            let h = crate::ground::tile_hash(seed ^ 0xF1A4_CE01, (id as i32, day as i32), 0xB111);
            let roll_01 = ((h & 0xFFFF) as f32) / 65535.0;

            // A cached address can outlive a sale. It is never authority to
            // charge for another owner's home or pledge it to the bank.
            if let Some(account) = self.accounts.get_mut(&id)
                && let Some(did) = account.deed_id
                && !properties
                    .deeds
                    .get(&did)
                    .is_some_and(|d| d.id == did && d.resident_home(id))
            {
                account.deed_id = None;
                account.status = SocialStatus::Homeless;
            }

            let food_water = self.accounts[&id].provisions_budget();

            // Rent and principal settle on the deed once, never as a second living expense.
            let total_bills = bill.due;
            // Attendance already paid at the counter. Never synthesize a
            // second wage or overwrite a real shift with a random absence.
            if recovery.is_none() && !worked && roll_01 > self.accounts[&id].work_ethic {
                if let Some(acc) = self.accounts.get_mut(&id) {
                    acc.pleasure = (acc.pleasure + 10.0).min(100.0);
                    acc.last_choice = FinanceChoice::StayHomeSlack;
                }
                rep.slackers += 1;
            } else if worked && let Some(acc) = self.accounts.get_mut(&id) {
                acc.last_choice = FinanceChoice::WorkAndPay;
            }

            let Some(acc) = self.accounts.get_mut(&id) else {
                continue;
            };
            if outstanding == 0 {
                let reserve = total_bills
                    .saturating_add(food_water)
                    .saturating_mul(2)
                    .saturating_add(bill.housing);
                let repay = acc.repayment_limit(i64::MAX, reserve);
                if repay > 0 {
                    acc.repay(banks, repay);
                }
            }
            if let Some(loss) = recovery {
                // A loss cannot be undone by a same-day automated purchase.
                acc.last_choice = FinanceChoice::Repossessed;
                if loss.home {
                    rep.foreclosures += 1;
                } else {
                    rep.possessions_repossessed += 1;
                }
            } else if acc.deed_id.is_none() && !bill.renting {
                // Can they afford to buy back into a cheap `for_sale` property?
                let affordable_deed = properties
                    .deeds
                    .values()
                    .filter(|d| {
                        outstanding == 0
                            && d.available_listing(banks)
                            && d.kind == crate::property::PropertyKind::House
                            && acc.cash >= d.market_value / 5
                            && banks.branches.get(&d.owner).is_some_and(|b| !b.insolvent)
                    })
                    .min_by_key(|d| d.market_value)
                    .map(|d| (d.id, d.market_value));
                if let Some((did, val)) = affordable_deed {
                    let down = val / 5;
                    if properties.buy_listing(
                        did,
                        &format!("resident_{id}"),
                        acc,
                        banks,
                        down,
                        val - down,
                    ) {
                        acc.last_choice = FinanceChoice::BoughtHome;
                        rep.housed_recoveries += 1;
                    }
                } else if acc.cash < food_water {
                    // A failed attempt leaves the resident in need and the till intact.
                    let theft = roll_01 > acc.law_abiding;
                    let (source, amount) = if theft {
                        ("market", 35 + ((h >> 16) % 55) as i64)
                    } else {
                        ("town_civic", 8 + ((h >> 16) % 12) as i64)
                    };
                    let received = town
                        .shop_treasury
                        .get_mut(source)
                        .is_some_and(|funds| acc.receive_from(funds, amount));
                    acc.status = SocialStatus::Homeless;
                    if received && theft {
                        acc.status = SocialStatus::Criminal;
                        acc.last_choice = FinanceChoice::CommitCrime;
                        rep.crimes_committed += 1;
                    } else if received {
                        acc.last_choice = FinanceChoice::BegOrScavenge;
                    }
                } else if acc.status != SocialStatus::Criminal {
                    acc.status = SocialStatus::Homeless;
                }
            } else if outstanding > 0 || acc.loan_debt > 0 {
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
            rep.total_debt = rep.total_debt.saturating_add(acc.loan_debt);
            pleasure_sum += acc.pleasure;
        }

        if rep.total_npcs > 0 {
            rep.avg_pleasure = pleasure_sum / rep.total_npcs as f32;
        }
        self.last_report = rep.clone();
        (rep, receipt)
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
        let h = seed
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(salt.wrapping_mul(0xBF58_476D_1CE4_E5B9));
        let h = (h ^ (h >> 30)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (((h >> 32) & 0xFFFF) as f32 / 65535.0 - 0.5) * 0.16
    };
    let scored = [
        (
            PleasureActivity::CombatSpar,
            ferocity * 1.1 + courage * 0.7 + power * 0.6 - fear * 0.5 + jitter(1),
        ),
        (
            PleasureActivity::ReadAndResearch,
            precision * 1.1 + diligence * 0.8 - ferocity * 0.5 + jitter(2),
        ),
        (
            PleasureActivity::SocialHangout,
            agility * 0.7 + courage * 0.5 + vitality * 0.4 - fear * 0.6 + jitter(3),
        ),
        (
            PleasureActivity::LeadAndOrganize,
            courage * 0.9 + diligence * 0.9 + power * 0.5 - fear * 0.4 + jitter(4),
        ),
        (
            PleasureActivity::WatchTvRelax,
            fear * 1.1 - diligence * 0.9 - courage * 0.5 + jitter(5),
        ),
        (
            PleasureActivity::ParkBenchStroll,
            vitality * 0.7 + agility * 0.6 - ferocity * 0.6 + jitter(6),
        ),
        (
            PleasureActivity::CraftAndTinker,
            diligence * 1.0 + precision * 0.9 - agility * 0.2 + jitter(7),
        ),
        (
            PleasureActivity::TradeAndHustle,
            diligence * 0.7 + courage * 0.6 + precision * 0.5 - fear * 0.3 + jitter(8),
        ),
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
        .filter(|a| {
            finances.available_resident(a.actor_id)
                && matches!(a.status, SocialStatus::Indebted | SocialStatus::Homeless)
        })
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
        (
            NpcCareerAction::ResearchPrototype,
            diligence * 0.8 + precision * 0.9 + jitter,
        ),
        (
            NpcCareerAction::RecruitNeighbor,
            if has_org {
                power * 0.8 + courage * 0.6 + 0.35
            } else {
                -1.0
            },
        ),
        (
            NpcCareerAction::SliceTerminal,
            agility * 0.7 + precision * 0.8 + fear * 0.4,
        ),
        (
            NpcCareerAction::TradeStock,
            if cash >= 200 {
                diligence * 0.7 + power * 0.5 + 0.25
            } else {
                -1.0
            },
        ),
        (
            NpcCareerAction::CampaignMayor,
            power * 0.85 + courage * 0.55 - ferocity * 0.4,
        ),
        (
            NpcCareerAction::HuntBounty,
            ferocity * 0.75 + courage * 0.75 + vitality * 0.3,
        ),
        (
            NpcCareerAction::WorkShift,
            diligence * 0.65 + vitality * 0.35 + 0.15,
        ),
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
        let mut funds = 15;
        assert!(fin.pay_from(&mut funds, 7, 15));
        assert_eq!(funds, 0);
        assert_eq!(fin.accounts[&7].cash, 35);
        let mut town = ConservedTownStock::default();
        town.add_stock("test_meal", 1);
        assert!(fin.purchase(
            &mut town,
            7,
            6,
            Some("test_counter"),
            Some(("test_meal", 1))
        ));
        assert_eq!(town.stock_of("test_meal"), 0);
        assert_eq!(town.shop_treasury["test_counter"], 6);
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
            ParcelBounds {
                min_x: 0.0,
                min_z: 0.0,
                max_x: 10.0,
                max_z: 10.0,
            },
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
            ParcelBounds {
                min_x: 0.0,
                min_z: 0.0,
                max_x: 20.0,
                max_z: 30.0,
            },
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
                Possession {
                    item: "tv".into(),
                    value: 80,
                },
                Possession {
                    item: "couch".into(),
                    value: 60,
                },
            ],
        );
        // Exhaust the branch through a funded advance. Remaining principal
        // alone is not delinquency: this borrower must actually miss interest.
        assert!(fin.take_loan(1, 100_000, &mut banks));
        assert!(fin.try_debit(1, 100_010));
        let mut saw_repo = false;
        let mut saw_foreclosure = false;
        let mut town = crate::economy::ConservedTownStock::default();
        for d in 1..=14 {
            let r = fin.step_day(&mut props, &mut banks, &mut town, 42, d);
            if r.possessions_repossessed > 0 {
                saw_repo = true;
            }
            if r.foreclosures > 0 {
                saw_foreclosure = true;
            }
        }
        assert!(
            saw_repo,
            "delinquent slacker should have possessions repossessed"
        );
        assert!(
            saw_foreclosure,
            "unpaid debt after losing possessions should foreclose home"
        );
        assert!(
            props.deeds[&deed].for_sale,
            "foreclosed home should be listed for sale"
        );
    }

    #[test]
    fn canonical_pleasure_scale_and_zero_sum_transfer_conserve_state() {
        let mut fin = NpcFinanceLedger::default();
        fin.enroll(1, "Bank", None, 100, 50, 0.8, Vec::new());
        fin.enroll(2, "Bank", None, 40, 50, 0.8, Vec::new());

        assert!((fin.pleasure_fraction_of(1) - 0.70).abs() < 1e-5);
        let pct = fin.add_pleasure_fraction(1, 0.15);
        assert!(
            (pct - 85.0).abs() < 1e-5,
            "must stay on 0..100 scale, not crush to 1.0"
        );
        assert!((fin.pleasure_fraction_of(1) - 0.85).abs() < 1e-5);

        assert!(fin.transfer(1, 2, 30));
        assert_eq!(fin.cash_of(1), 70);
        assert_eq!(fin.cash_of(2), 70);
        assert!(!fin.transfer(1, 2, 500));
        assert_eq!(fin.cash_of(1) + fin.cash_of(2), 140);
    }
}
