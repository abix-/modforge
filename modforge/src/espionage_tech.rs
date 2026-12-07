//! Industrial Espionage, Patents & Poisoned Blueprints (`espionage_tech.rs`).
//!
//! Pure engine-agnostic IP & tech-theft layer: factions register patents to
//! collect licensing royalties; rival spies steal blueprints or fall into
//! counter-intel honeypot traps containing sabotaged schematics.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// One registered technology patent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PatentRecord {
    pub tech_name: String,
    pub owner: String,
    pub royalty_per_day: u32,
    pub licensees: BTreeSet<String>,
    pub honeypot_sabotaged: bool,
}

/// Outcome of an industrial espionage blueprint theft attempt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TheftOutcome {
    StolenClean(String),
    TriggerHoneypotSabotage(String),
    NotFound,
}

/// Complete patent & industrial espionage ledger.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PatentOffice {
    pub patents: BTreeMap<String, PatentRecord>,
}

impl PatentOffice {
    pub fn register_patent(
        &mut self,
        tech_name: impl Into<String>,
        owner: impl Into<String>,
        royalty_per_day: u32,
        honeypot_sabotaged: bool,
    ) {
        let t = tech_name.into();
        self.patents.insert(
            t.clone(),
            PatentRecord {
                tech_name: t,
                owner: owner.into(),
                royalty_per_day,
                licensees: BTreeSet::new(),
                honeypot_sabotaged,
            },
        );
    }

    pub fn license(&mut self, tech_name: &str, licensee: impl Into<String>) -> bool {
        let Some(p) = self.patents.get_mut(tech_name) else {
            return false;
        };
        p.licensees.insert(licensee.into())
    }

    pub fn steal_blueprint(&self, tech_name: &str) -> TheftOutcome {
        let Some(p) = self.patents.get(tech_name) else {
            return TheftOutcome::NotFound;
        };
        if p.honeypot_sabotaged {
            TheftOutcome::TriggerHoneypotSabotage(p.tech_name.clone())
        } else {
            TheftOutcome::StolenClean(p.tech_name.clone())
        }
    }

    /// Collect daily patent royalties from licensees into `credits`.
    pub fn step_day(&mut self, credits: &mut BTreeMap<String, u32>) -> u32 {
        let mut total = 0u32;
        for p in self.patents.values() {
            for lic in &p.licensees {
                let bal = credits.entry(lic.clone()).or_default();
                let paid = (*bal).min(p.royalty_per_day);
                *bal -= paid;
                *credits.entry(p.owner.clone()).or_default() =
                    credits.entry(p.owner.clone()).or_default().saturating_add(paid);
                total = total.saturating_add(paid);
            }
        }
        total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patents_collect_royalties_and_honeypots_catch_blueprint_thieves() {
        let mut office = PatentOffice::default();
        office.register_patent("fusion_cell", "bunker_east", 30, false);
        office.register_patent("fake_shield", "alien_network", 0, true);
        assert!(office.license("fusion_cell", "town"));

        let mut credits = BTreeMap::new();
        credits.insert("town".into(), 100);
        assert_eq!(office.step_day(&mut credits), 30);
        assert_eq!(credits["bunker_east"], 30);

        assert_eq!(
            office.steal_blueprint("fusion_cell"),
            TheftOutcome::StolenClean("fusion_cell".into())
        );
        assert_eq!(
            office.steal_blueprint("fake_shield"),
            TheftOutcome::TriggerHoneypotSabotage("fake_shield".into())
        );
    }
}
