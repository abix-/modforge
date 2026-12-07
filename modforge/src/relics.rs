//! Generative Relics, Artifacts, Reverse-Engineering & Cursed Tech
//! (Mega-Batch #3, topside-goal North Star).
//!
//! Ordinary gear, alien devices, and Chaos remnants accumulate real history,
//! `MatterProps`, and chained `RuleGraph` rules to become legendary Relics
//! (Caves of Qud / Dwarf Fortress principle), and any faction can reverse-
//! engineer a captured relic into a mass-producible `ChainRecipe` blueprint.

use serde::{Deserialize, Serialize};

use crate::chemistry::MatterProps;
use crate::economy::ChainRecipe;
use crate::roll::salted_index;
use crate::rules::RuleGraph;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Relic {
    pub id: u64,
    pub name: String,
    pub origin_item: String,
    pub creator: String,
    pub tier: u32,
    pub matter: MatterProps,
    pub rules: RuleGraph,
    pub history: Vec<String>,
    pub corrupted: bool,
    pub reverse_engineered_by: Vec<String>,
}

impl Relic {
    /// Elevate an ordinary item/device into a named Relic from real world deeds.
    pub fn forge_from_history(
        seed: u64,
        origin_item: &str,
        creator: &str,
        tier: u32,
        matter: MatterProps,
        deed: &str,
    ) -> Self {
        const EPITHETS: [&str; 8] = ["Sun-Scarred", "Static", "Oathbound", "Rift", "Cinder", "Gilded", "Hollow", "Void"];
        let ep = EPITHETS[salted_index(seed, 1, EPITHETS.len() as u64) as usize];
        let id = salted_index(seed, 9, 1_000_000) + 1;
        Self {
            id,
            name: format!("{ep} {origin_item}"),
            origin_item: origin_item.to_string(),
            creator: creator.to_string(),
            tier: tier.max(1),
            matter,
            rules: RuleGraph::generate(seed ^ 0x7E11, (tier.min(3)) as usize),
            history: vec![format!("Forged by {creator}: {deed}")],
            corrupted: false,
            reverse_engineered_by: Vec::new(),
        }
    }

    /// Record another historic event (kill, heist, storm survival) onto this relic.
    pub fn record_legend(&mut self, event: impl Into<String>) {
        self.history.push(event.into());
    }

    /// Chaos exposure corrupts the relic, mutating a wild new `RuleGraph` rule.
    pub fn corrupt_by_chaos(&mut self, seed: u64) {
        self.corrupted = true;
        self.rules.mutate(seed ^ self.id);
        self.history.push("Touched by The Other (Chaos-mutated)".to_string());
    }

    /// Reverse-engineer this relic into a reusable `ChainRecipe` for factories
    /// once `tech_level >= self.tier`.
    pub fn reverse_engineer(&mut self, faction: &str, tech_level: u32) -> Option<ChainRecipe> {
        if tech_level < self.tier {
            return None;
        }
        if !self.reverse_engineered_by.iter().any(|f| f == faction) {
            self.reverse_engineered_by.push(faction.to_string());
            self.history.push(format!("Reverse-engineered by {faction}"));
        }
        let input_mat = if self.matter.conductivity > 0.7 {
            "broadcast crystal"
        } else if self.matter.flammability > 0.6 {
            "sulfur"
        } else {
            "scrap"
        };
        Some(ChainRecipe {
            name: format!("manufacture {}", self.origin_item),
            inputs: vec![(input_mat.to_string(), self.tier.max(1) * 2)],
            output: (format!("replica_{}", self.origin_item), 1),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relic_accumulates_history_corrupts_and_reverse_engineers_into_factory_recipe() {
        let mut r = Relic::forge_from_history(42, "plasma_cutter", "Mina", 3, MatterProps::electronics(), "cut open alien vault");
        assert_eq!(r.rules.rules.len(), 3);
        assert!(r.reverse_engineer("player", 2).is_none(), "tech level too low");
        let recipe = r.reverse_engineer("player", 3).expect("tech level 3 unlocks blueprint");
        assert_eq!(recipe.output.0, "replica_plasma_cutter");
        r.corrupt_by_chaos(99);
        assert!(r.corrupted && r.rules.rules.len() == 4);
        assert!(r.history.len() >= 3);
    }
}
