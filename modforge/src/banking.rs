//! Banks, Vault Reserves, Interest, Bank Runs & Vault Heists (`banking.rs`).
//!
//! Pure engine-agnostic banking layer: town and alien banks hold actor
//! deposits, earn interest, maintain physical vault cash (stealable by
//! `HeistPlan`), and can suffer insolvency during a panic bank run.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One regional bank branch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BankBranch {
    pub name: String,
    pub faction: String,
    pub vault_cash: u32,
    pub daily_interest_rate: f32,
    pub deposits: BTreeMap<String, u32>,
    pub insolvent: bool,
}

/// Complete banking network.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BankingSystem {
    pub branches: BTreeMap<String, BankBranch>,
}

impl BankingSystem {
    pub fn open_branch(&mut self, name: impl Into<String>, faction: impl Into<String>, initial_reserve: u32, daily_interest_rate: f32) {
        let n = name.into();
        self.branches.insert(
            n.clone(),
            BankBranch {
                name: n,
                faction: faction.into(),
                vault_cash: initial_reserve,
                daily_interest_rate: daily_interest_rate.clamp(0.0, 0.05),
                deposits: BTreeMap::new(),
                insolvent: false,
            },
        );
    }

    pub fn deposit(&mut self, branch: &str, actor: &str, amount: u32) -> bool {
        let Some(b) = self.branches.get_mut(branch) else {
            return false;
        };
        if b.insolvent || amount == 0 {
            return false;
        }
        *b.deposits.entry(actor.to_string()).or_default() += amount;
        b.vault_cash = b.vault_cash.saturating_add(amount);
        true
    }

    pub fn withdraw(&mut self, branch: &str, actor: &str, amount: u32) -> u32 {
        let Some(b) = self.branches.get_mut(branch) else {
            return 0;
        };
        let bal = b.deposits.entry(actor.to_string()).or_default();
        let wanted = amount.min(*bal);
        let paid = wanted.min(b.vault_cash);
        *bal -= paid;
        b.vault_cash -= paid;
        if paid < wanted {
            b.insolvent = true;
        }
        paid
    }

    /// Rob physical cash directly from the bank vault (e.g., after a `HeistPlan`).
    pub fn rob_vault(&mut self, branch: &str, max_take: u32) -> u32 {
        let Some(b) = self.branches.get_mut(branch) else {
            return 0;
        };
        let stolen = max_take.min(b.vault_cash);
        b.vault_cash -= stolen;
        stolen
    }

    /// Accrue daily deposit interest across solvent branches.
    pub fn step_day(&mut self) {
        for b in self.branches.values_mut() {
            if b.insolvent {
                continue;
            }
            for bal in b.deposits.values_mut() {
                let interest = (*bal as f32 * b.daily_interest_rate).floor() as u32;
                *bal = bal.saturating_add(interest);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bank_deposits_interest_vault_heist_and_bank_run_insolvency_work() {
        let mut banks = BankingSystem::default();
        banks.open_branch("First Valley Bank", "town", 200, 0.02);
        assert!(banks.deposit("First Valley Bank", "player", 500));
        banks.step_day();
        assert_eq!(banks.branches["First Valley Bank"].deposits["player"], 510);

        let stolen = banks.rob_vault("First Valley Bank", 600);
        assert_eq!(stolen, 600);
        // Only 100 cash remains in vault, so withdrawing 510 causes a bank run insolvency.
        let got = banks.withdraw("First Valley Bank", "player", 510);
        assert_eq!(got, 100);
        assert!(banks.branches["First Valley Bank"].insolvent);
    }
}
