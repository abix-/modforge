//! Brokered Contracts: Sabotage, Extraction, Kidnapping & Rescue (`bounty_contracts.rs`).
//!
//! Pure engine-agnostic contract-broker board: factions, syndicates, and alien
//! fixers post escrowed missions (sabotage a rival lab, rescue a hostage,
//! extract a target) that any actor can accept and complete for payout.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Type of brokered contract.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContractKind {
    SabotageFacility,
    RescueHostage,
    ExtractTarget,
    EliminateRival,
    SmugglePackage,
}

/// One escrowed contract on the board.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BrokerContract {
    pub id: u64,
    pub client: String,
    pub kind: ContractKind,
    pub target: String,
    pub reward: u32,
    pub accepted_by: Option<String>,
    pub completed: bool,
}

/// Complete brokered contract board.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ContractBoard {
    pub next_id: u64,
    pub contracts: BTreeMap<u64, BrokerContract>,
}

impl ContractBoard {
    pub fn post(
        &mut self,
        client: impl Into<String>,
        kind: ContractKind,
        target: impl Into<String>,
        reward: u32,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.contracts.insert(
            id,
            BrokerContract {
                id,
                client: client.into(),
                kind,
                target: target.into(),
                reward: reward.max(25),
                accepted_by: None,
                completed: false,
            },
        );
        id
    }

    pub fn accept(&mut self, id: u64, contractor: impl Into<String>) -> bool {
        let Some(c) = self.contracts.get_mut(&id) else {
            return false;
        };
        if c.completed || c.accepted_by.is_some() {
            return false;
        }
        c.accepted_by = Some(contractor.into());
        true
    }

    /// Complete an accepted contract, paying its escrowed reward into `credits`.
    pub fn complete(&mut self, id: u64, credits: &mut BTreeMap<String, u32>) -> Option<(String, u32)> {
        let c = self.contracts.get_mut(&id)?;
        if c.completed {
            return None;
        }
        let contractor = c.accepted_by.clone()?;
        c.completed = true;
        let bal = credits.entry(contractor.clone()).or_default();
        *bal = bal.saturating_add(c.reward);
        Some((contractor, c.reward))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brokered_contracts_accept_and_pay_escrow_on_completion() {
        let mut board = ContractBoard::default();
        let cid = board.post("bunker_east", ContractKind::RescueHostage, "scout_7", 450);
        assert!(board.accept(cid, "player"));
        assert!(!board.accept(cid, "other_merc"));

        let mut credits = BTreeMap::new();
        let paid = board.complete(cid, &mut credits);
        assert_eq!(paid, Some(("player".into(), 450)));
        assert_eq!(credits["player"], 450);
    }
}
