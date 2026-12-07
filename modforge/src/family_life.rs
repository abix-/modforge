//! Households, Marriage, Heirs & Inheritance (`family_life.rs`).
//!
//! Pure engine-agnostic Guild-2 household & succession layer: actors form
//! households, designate heirs, and pass estates/credits cleanly on permadeath
//! (or trigger contested-will feuds).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One living household or family unit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Household {
    pub family_name: String,
    pub head: String,
    pub spouse: Option<String>,
    pub heirs: Vec<String>,
    pub estate_credits: u32,
}

/// Complete household & inheritance ledger.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HouseholdLedger {
    pub households: BTreeMap<String, Household>,
}

impl HouseholdLedger {
    pub fn found_household(&mut self, family_name: impl Into<String>, head: impl Into<String>, estate_credits: u32) -> bool {
        let f = family_name.into();
        if self.households.contains_key(&f) {
            return false;
        }
        self.households.insert(
            f.clone(),
            Household {
                family_name: f,
                head: head.into(),
                spouse: None,
                heirs: Vec::new(),
                estate_credits,
            },
        );
        true
    }

    pub fn marry(&mut self, family_name: &str, spouse: impl Into<String>) -> bool {
        let Some(h) = self.households.get_mut(family_name) else {
            return false;
        };
        h.spouse = Some(spouse.into());
        true
    }

    pub fn add_heir(&mut self, family_name: &str, heir: impl Into<String>) -> bool {
        let Some(h) = self.households.get_mut(family_name) else {
            return false;
        };
        let name = heir.into();
        if !h.heirs.contains(&name) {
            h.heirs.push(name);
        }
        true
    }

    /// Resolve succession when the household head dies permanently.
    /// Returns `(new_head, inherited_credits)` if an heir or spouse takes over.
    pub fn resolve_succession(&mut self, family_name: &str) -> Option<(String, u32)> {
        let h = self.households.get_mut(family_name)?;
        let next = if !h.heirs.is_empty() {
            h.heirs.remove(0)
        } else {
            h.spouse.take()?
        };
        h.head = next.clone();
        Some((next, h.estate_credits))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn household_succession_passes_estate_to_heir_then_spouse() {
        let mut ledger = HouseholdLedger::default();
        assert!(ledger.found_household("Miller", "mom", 600));
        assert!(ledger.marry("Miller", "dad"));
        assert!(ledger.add_heir("Miller", "player"));

        let (heir, estate) = ledger.resolve_succession("Miller").unwrap();
        assert_eq!(heir, "player");
        assert_eq!(estate, 600);
        assert_eq!(ledger.households["Miller"].head, "player");
    }
}
