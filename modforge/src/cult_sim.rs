//! Emergent Cults, Sects, Rituals & Heresy (`cult_sim.rs`).
//!
//! Pure engine-agnostic belief & cult simulation: apocalyptic storm cults,
//! anti-alien resistance cells, and civic sects that recruit followers, collect
//! tithes, perform rituals, and split in ideological schisms.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// Core doctrine of a movement or cult.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoctrineKind {
    StormWorship,
    AntiAlienResistance,
    TechAscension,
    CivicHarmony,
    ChaosVeneration,
}

/// One active sect or movement.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CultMovement {
    pub name: String,
    pub founder: String,
    pub doctrine: DoctrineKind,
    pub followers: BTreeSet<String>,
    pub fervor: f32,
    pub tithe_rate: i64,
    pub treasury: i64,
}

/// Complete belief and cult network.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CultNetwork {
    pub movements: BTreeMap<String, CultMovement>,
}

impl CultNetwork {
    pub fn found_movement(
        &mut self,
        name: impl Into<String>,
        founder: impl Into<String>,
        doctrine: DoctrineKind,
        tithe_rate: i64,
    ) -> bool {
        let name_s = name.into();
        if self.movements.contains_key(&name_s) {
            return false;
        }
        let founder_s = founder.into();
        let mut followers = BTreeSet::new();
        followers.insert(founder_s.clone());
        self.movements.insert(
            name_s.clone(),
            CultMovement {
                name: name_s,
                founder: founder_s,
                doctrine,
                followers,
                fervor: 0.4,
                tithe_rate: tithe_rate.max(0),
                treasury: 0,
            },
        );
        true
    }

    pub fn recruit(&mut self, movement: &str, actor: impl Into<String>) -> bool {
        let Some(m) = self.movements.get_mut(movement) else {
            return false;
        };
        m.followers.insert(actor.into())
    }

    pub fn hold_ritual(&mut self, movement: &str, storm_active: bool) -> f32 {
        let Some(m) = self.movements.get_mut(movement) else {
            return 0.0;
        };
        let bonus = if storm_active && m.doctrine == DoctrineKind::StormWorship {
            0.35
        } else {
            0.15
        };
        m.fervor = (m.fervor + bonus).min(1.0);
        m.fervor
    }

    /// Collect daily tithes from followers and return total collected per movement.
    pub fn step_day(&mut self) -> Vec<(String, i64)> {
        let mut collected = Vec::new();
        for m in self.movements.values_mut() {
            let take = m.followers.len() as i64 * m.tithe_rate;
            if take > 0 {
                m.treasury += take;
                collected.push((m.name.clone(), take));
            }
            m.fervor = (m.fervor - 0.02).max(0.05);
        }
        collected
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cults_recruit_hold_storm_rituals_and_collect_tithes_dry() {
        let mut net = CultNetwork::default();
        assert!(net.found_movement("Children of the Front", "prophet", DoctrineKind::StormWorship, 15));
        assert!(net.recruit("Children of the Front", "townsfolk_1"));
        assert!(net.recruit("Children of the Front", "townsfolk_2"));

        let fervor = net.hold_ritual("Children of the Front", true);
        assert!(fervor >= 0.7);

        let tithes = net.step_day();
        assert_eq!(tithes, vec![("Children of the Front".to_string(), 45)]);
        assert_eq!(net.movements["Children of the Front"].treasury, 45);
    }
}
