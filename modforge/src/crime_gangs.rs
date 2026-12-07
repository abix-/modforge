//! Street Gangs, Turf Wars, Informants & RICO Crackdowns (`crime_gangs.rs`).
//!
//! Pure engine-agnostic organized-crime layer: rival street/bunker gangs claim
//! blocks, collect drug/protection cuts, fight turf wars, flip informants
//! under police pressure, and face multi-target RICO indictments.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// One organized crime crew or cartel.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GangCrew {
    pub name: String,
    pub leader: String,
    pub members: BTreeSet<String>,
    pub turf_blocks: BTreeSet<String>,
    pub strength: f32,
    /// Accumulated federal/town RICO evidence (0.0..=1.0). At 1.0 -> RICO sweep!
    pub rico_evidence: f32,
    pub informants: u32,
}

/// Complete gang & turf-war registry.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GangWorld {
    pub crews: BTreeMap<String, GangCrew>,
}

impl GangWorld {
    pub fn form_crew(&mut self, name: impl Into<String>, leader: impl Into<String>, starting_turf: impl Into<String>) -> bool {
        let n = name.into();
        if self.crews.contains_key(&n) {
            return false;
        }
        let l = leader.into();
        let mut members = BTreeSet::new();
        members.insert(l.clone());
        let mut turf_blocks = BTreeSet::new();
        turf_blocks.insert(starting_turf.into());
        self.crews.insert(
            n.clone(),
            GangCrew {
                name: n,
                leader: l,
                members,
                turf_blocks,
                strength: 30.0,
                rico_evidence: 0.0,
                informants: 0,
            },
        );
        true
    }

    pub fn flip_informant(&mut self, crew: &str) -> bool {
        let Some(c) = self.crews.get_mut(crew) else {
            return false;
        };
        c.informants += 1;
        c.rico_evidence = (c.rico_evidence + 0.35).min(1.0);
        true
    }

    /// Contest a turf block between two crews; stronger crew takes the block.
    pub fn contest_turf(&mut self, attacker: &str, defender: &str, block: &str) -> bool {
        let Some(atk_str) = self.crews.get(attacker).map(|c| c.strength) else {
            return false;
        };
        let Some(def_str) = self.crews.get(defender).map(|c| c.strength) else {
            return false;
        };
        if atk_str > def_str {
            if let Some(d) = self.crews.get_mut(defender) {
                d.turf_blocks.remove(block);
                d.strength = (d.strength * 0.8).max(5.0);
            }
            if let Some(a) = self.crews.get_mut(attacker) {
                a.turf_blocks.insert(block.to_string());
                a.rico_evidence = (a.rico_evidence + 0.15).min(1.0);
            }
            true
        } else {
            false
        }
    }

    /// Return all crews currently eligible for a RICO crackdown (`rico_evidence >= 1.0`).
    pub fn rico_targets(&self) -> Vec<String> {
        self.crews
            .values()
            .filter(|c| c.rico_evidence >= 1.0)
            .map(|c| c.name.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gangs_contest_turf_and_informants_build_rico_cases() {
        let mut gw = GangWorld::default();
        assert!(gw.form_crew("Red Vipers", "boss_a", "east_block"));
        assert!(gw.form_crew("Alley Kings", "boss_b", "west_block"));
        gw.crews.get_mut("Red Vipers").unwrap().strength = 50.0;

        assert!(gw.contest_turf("Red Vipers", "Alley Kings", "west_block"));
        assert!(gw.crews["Red Vipers"].turf_blocks.contains("west_block"));

        assert!(gw.flip_informant("Red Vipers"));
        assert!(gw.flip_informant("Red Vipers"));
        assert!(gw.flip_informant("Red Vipers"));
        assert_eq!(gw.rico_targets(), vec!["Red Vipers".to_string()]);
    }
}
