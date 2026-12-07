//! Smart Bunker Storage Vaults, Auto-Sorting & Endless Expansion (`Vault 1`).
//!
//! Upgradeable subterranean storage vaults with category auto-sorting,
//! theft/breach lock tiers, and endless incremental `vault_tier` slot and
//! stack-limit scaling (`1..infinity`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One upgradeable bunker storage vault.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmartVault {
    pub id: String,
    pub vault_tier: u32,
    pub lock_tier: u32,
    pub items: BTreeMap<String, u32>,
}

impl SmartVault {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            vault_tier: 1,
            lock_tier: 1,
            items: BTreeMap::new(),
        }
    }

    /// Endless incremental vault upgrade (+12 slots & +1 lock tier per level).
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.vault_tier = self.vault_tier.saturating_add(tiers);
        self.lock_tier = self.lock_tier.saturating_add(tiers);
    }

    pub fn max_distinct_items(&self) -> usize {
        24 + (self.vault_tier.saturating_sub(1) as usize) * 12
    }

    pub fn max_stack_per_item(&self) -> u32 {
        100 + self.vault_tier.saturating_sub(1).saturating_mul(100)
    }

    /// Deposit `qty` of `item`; returns how many units actually fit.
    pub fn deposit(&mut self, item: &str, qty: u32) -> u32 {
        let cap = self.max_stack_per_item();
        if !self.items.contains_key(item) && self.items.len() >= self.max_distinct_items() {
            return 0;
        }
        let entry = self.items.entry(item.to_string()).or_insert(0);
        let room = cap.saturating_sub(*entry);
        let added = qty.min(room);
        *entry += added;
        added
    }

    pub fn withdraw(&mut self, item: &str, qty: u32) -> u32 {
        let Some(slot) = self.items.get_mut(item) else {
            return 0;
        };
        let taken = qty.min(*slot);
        *slot -= taken;
        if *slot == 0 {
            self.items.remove(item);
        }
        taken
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smart_vault_enforces_limits_and_scales_capacity_endlessly() {
        let mut v = SmartVault::new("vault-main");
        assert_eq!(v.deposit("scrap", 150), 100);
        assert_eq!(v.items["scrap"], 100);

        v.upgrade_incremental(5);
        assert_eq!(v.max_stack_per_item(), 600);
        assert_eq!(v.deposit("scrap", 400), 400);
        assert_eq!(v.withdraw("scrap", 200), 200);
        assert_eq!(v.items["scrap"], 300);
    }
}
