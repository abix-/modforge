//! Derelict Wrecks, Storm Ruins & Blueprint Reverse-Engineering (`salvage_sim.rs`).
//!
//! Pure engine-agnostic salvage layer: downed alien drones, crashed cargo
//! hulks, and sealed pre-storm bunkers can be stripped for raw alloy/scrap or
//! carefully reverse-engineered to unlock blueprints for that faction.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// One discoverable salvage site.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SalvageSite {
    pub id: u64,
    pub name: String,
    pub scrap_yield: u32,
    pub blueprint_tech: Option<String>,
    pub complexity: f32,
    pub stripped: bool,
}

/// Outcome of reverse-engineering a salvage site.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReverseEngineerOutcome {
    UnlockedBlueprint(String),
    FailedDestructive { salvaged_scrap: u32 },
    NothingToLearn,
}

/// Complete salvage & reverse-engineering ledger.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SalvageBoard {
    pub next_id: u64,
    pub sites: BTreeMap<u64, SalvageSite>,
    /// Faction -> unlocked blueprint names.
    pub unlocked_blueprints: BTreeMap<String, BTreeSet<String>>,
}

impl SalvageBoard {
    pub fn spawn_wreck(
        &mut self,
        name: impl Into<String>,
        scrap_yield: u32,
        blueprint_tech: Option<String>,
        complexity: f32,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.sites.insert(
            id,
            SalvageSite {
                id,
                name: name.into(),
                scrap_yield,
                blueprint_tech,
                complexity: complexity.clamp(0.1, 1.0),
                stripped: false,
            },
        );
        id
    }

    pub fn strip_for_parts(&mut self, site_id: u64) -> u32 {
        let Some(s) = self.sites.get_mut(&site_id) else {
            return 0;
        };
        if s.stripped {
            return 0;
        }
        s.stripped = true;
        s.scrap_yield
    }

    pub fn reverse_engineer(&mut self, site_id: u64, faction: &str, engineering_skill: f32) -> ReverseEngineerOutcome {
        let Some(s) = self.sites.get_mut(&site_id) else {
            return ReverseEngineerOutcome::NothingToLearn;
        };
        if s.stripped {
            return ReverseEngineerOutcome::NothingToLearn;
        }
        let Some(tech) = s.blueprint_tech.clone() else {
            return ReverseEngineerOutcome::NothingToLearn;
        };
        s.stripped = true;
        if engineering_skill.clamp(0.0, 1.0) >= s.complexity {
            self.unlocked_blueprints
                .entry(faction.to_string())
                .or_default()
                .insert(tech.clone());
            ReverseEngineerOutcome::UnlockedBlueprint(tech)
        } else {
            ReverseEngineerOutcome::FailedDestructive {
                salvaged_scrap: s.scrap_yield / 2,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn salvage_reverse_engineers_blueprints_or_falls_back_to_scrap() {
        let mut board = SalvageBoard::default();
        let drone = board.spawn_wreck("Downed Scout Drone", 40, Some("alien_cloak".into()), 0.7);
        let hulk = board.spawn_wreck("Crashed Cargo Truck", 60, Some("turbo_engine".into()), 0.8);

        assert_eq!(
            board.reverse_engineer(drone, "player", 0.85),
            ReverseEngineerOutcome::UnlockedBlueprint("alien_cloak".into())
        );
        assert!(board.unlocked_blueprints["player"].contains("alien_cloak"));

        assert_eq!(
            board.reverse_engineer(hulk, "raider", 0.3),
            ReverseEngineerOutcome::FailedDestructive { salvaged_scrap: 30 }
        );
    }
}
