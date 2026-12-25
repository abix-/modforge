//! Dynamic District Control, Turf Wars, Checkpoints & Riots
//! (Mega-Batch #4, GTA / Guild 2 / Living Universe).
//!
//! Any town, bunker network, or alien city is divided into live `District`s
//! whose controlling faction collects taxes, enforces checkpoints, and risks
//! turf wars or riots if prosperity drops or unrest spikes.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct District {
    pub id: u64,
    pub name: String,
    pub society: String,
    pub owner_faction: String,
    pub security_level: f32,
    pub prosperity: f32,
    pub unrest: f32,
    pub checkpoint_clearance: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TerritoryBoard {
    pub next_id: u64,
    pub districts: BTreeMap<u64, District>,
}

impl TerritoryBoard {
    pub fn add_district(&mut self, name: &str, society: &str, owner: &str, prosperity: f32) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.districts.insert(
            id,
            District {
                id,
                name: name.to_string(),
                society: society.to_string(),
                owner_faction: owner.to_string(),
                security_level: 0.6,
                prosperity: prosperity.clamp(0.1, 1.0),
                unrest: 0.1,
                checkpoint_clearance: 0,
            },
        );
        id
    }

    /// Contest a district in a turf war; if `attacker_strength` exceeds defense,
    /// control flips and unrest spikes.
    pub fn contest_district(
        &mut self,
        district_id: u64,
        attacker: &str,
        attacker_strength: f32,
    ) -> bool {
        let Some(d) = self.districts.get_mut(&district_id) else {
            return false;
        };
        let defense = 40.0 + d.security_level * 80.0;
        if attacker_strength > defense {
            d.owner_faction = attacker.to_string();
            d.unrest = (d.unrest + 0.35).min(1.0);
            d.security_level = (d.security_level * 0.5).max(0.1);
            true
        } else {
            d.unrest = (d.unrest + 0.15).min(1.0);
            false
        }
    }

    pub fn tax_bills(&self, tax_rate: f32) -> impl Iterator<Item = (&str, &str, u32)> {
        self.districts
            .values()
            .filter(|d| d.unrest < 0.85)
            .map(move |d| {
                let amount = (d.prosperity * 200.0 * tax_rate.clamp(0.0, 0.5)).round() as u32;
                (d.society.as_str(), d.owner_faction.as_str(), amount)
            })
    }

    /// Nominal assessments only. The daily ledger settles each payer separately.
    pub fn collect_district_taxes(&self, tax_rate: f32) -> BTreeMap<String, u32> {
        let mut out = BTreeMap::new();
        for (_, owner, amount) in self.tax_bills(tax_rate) {
            let total = out.entry(owner.to_owned()).or_insert(0u32);
            *total = total.saturating_add(amount);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turf_wars_flip_district_control_and_tax_revenue() {
        let mut tb = TerritoryBoard::default();
        let d = tb.add_district("Main Street", "town", "settlers", 0.8);
        assert_eq!(tb.collect_district_taxes(0.25)["settlers"], 40);
        assert!(!tb.contest_district(d, "raiders", 50.0));
        assert!(tb.contest_district(d, "player", 120.0));
        assert_eq!(tb.districts[&d].owner_faction, "player");
        assert!(tb.collect_district_taxes(0.25).contains_key("player"));
    }
}
