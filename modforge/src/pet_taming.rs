//! Companions, Guard Hounds, Tamed Wildlife & Cyber-Pets (`pet_taming.rs`).
//!
//! Pure engine-agnostic companion layer: tame wolves, scavengers, or mutant
//! beasts; train guard/track/haul skills; maintain loyalty with daily food.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Trained specialty of a companion animal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompanionPerk {
    GuardBunker,
    TrackScent,
    HaulPack,
    DetectAmbush,
}

/// One tamed companion creature.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Companion {
    pub id: u64,
    pub name: String,
    pub species: String,
    pub owner: String,
    pub loyalty: f32,
    pub perks: Vec<CompanionPerk>,
}

/// Complete companion roster across all actors.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CompanionRoster {
    pub next_id: u64,
    pub companions: BTreeMap<u64, Companion>,
}

impl CompanionRoster {
    pub fn tame(&mut self, name: impl Into<String>, species: impl Into<String>, owner: impl Into<String>) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.companions.insert(
            id,
            Companion {
                id,
                name: name.into(),
                species: species.into(),
                owner: owner.into(),
                loyalty: 0.65,
                perks: Vec::new(),
            },
        );
        id
    }

    pub fn train_perk(&mut self, id: u64, perk: CompanionPerk) -> bool {
        let Some(c) = self.companions.get_mut(&id) else {
            return false;
        };
        if c.loyalty < 0.5 || c.perks.contains(&perk) {
            return false;
        }
        c.perks.push(perk);
        true
    }

    pub fn feed(&mut self, id: u64) -> bool {
        let Some(c) = self.companions.get_mut(&id) else {
            return false;
        };
        c.loyalty = (c.loyalty + 0.2).min(1.0);
        true
    }

    /// Daily loyalty decay; companions dropping to 0.0 go feral and leave.
    pub fn step_day(&mut self) -> Vec<u64> {
        let mut gone_feral = Vec::new();
        for (&id, c) in &mut self.companions {
            c.loyalty = (c.loyalty - 0.1).max(0.0);
            if c.loyalty <= 0.0 {
                gone_feral.push(id);
            }
        }
        for id in &gone_feral {
            self.companions.remove(id);
        }
        gone_feral
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tamed_companions_learn_perks_and_stay_loyal_when_fed() {
        let mut roster = CompanionRoster::default();
        let dog = roster.tame("Rex", "wolf", "player");
        assert!(roster.train_perk(dog, CompanionPerk::DetectAmbush));
        assert!(roster.feed(dog));
        assert!(roster.step_day().is_empty());
        assert!(roster.companions[&dog].loyalty > 0.7);
    }
}
