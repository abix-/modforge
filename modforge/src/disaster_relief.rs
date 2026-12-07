//! Post-Storm Refugees, Shelters, Rationing & Humanitarian Aid (`disaster_relief.rs`).
//!
//! Pure engine-agnostic crisis relief layer: wiping/killing storms displace
//! survivors who seek shelter at bunkers and towns; admitting them grows
//! population and public goodwill at the cost of daily rations.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One displaced refugee group seeking shelter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RefugeeWave {
    pub id: u64,
    pub origin: String,
    pub headcount: u32,
    pub skilled_workers: u32,
    pub settled_in: Option<String>,
}

/// Complete disaster-relief & shelter ledger.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ReliefBoard {
    pub next_id: u64,
    pub waves: BTreeMap<u64, RefugeeWave>,
    /// Faction -> cumulative humanitarian goodwill score.
    pub goodwill: BTreeMap<String, f32>,
}

impl ReliefBoard {
    pub fn spawn_wave(&mut self, origin: impl Into<String>, headcount: u32, skilled_workers: u32) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.waves.insert(
            id,
            RefugeeWave {
                id,
                origin: origin.into(),
                headcount: headcount.max(1),
                skilled_workers: skilled_workers.min(headcount.max(1)),
                settled_in: None,
            },
        );
        id
    }

    /// Admit a refugee wave into `host_faction`, returning `(admitted_people, daily_ration_cost)`.
    pub fn admit_wave(&mut self, wave_id: u64, host_faction: &str) -> Option<(u32, u32)> {
        let w = self.waves.get_mut(&wave_id)?;
        if w.settled_in.is_some() {
            return None;
        }
        w.settled_in = Some(host_faction.to_string());
        let gw = self.goodwill.entry(host_faction.to_string()).or_insert(0.0);
        *gw += w.headcount as f32 * 0.5;
        Some((w.headcount, w.headcount * 2))
    }

    /// Turn away a refugee wave, hurting humanitarian goodwill.
    pub fn turn_away(&mut self, wave_id: u64, refuser_faction: &str) -> bool {
        let Some(w) = self.waves.get(&wave_id) else {
            return false;
        };
        if w.settled_in.is_some() {
            return false;
        }
        let gw = self.goodwill.entry(refuser_faction.to_string()).or_insert(0.0);
        *gw -= w.headcount as f32 * 0.4;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refugee_waves_boost_goodwill_when_admitted_and_penalize_refusal() {
        let mut relief = ReliefBoard::default();
        let w1 = relief.spawn_wave("outer_suburb", 10, 4);
        assert!(relief.turn_away(w1, "raider_clan"));
        assert!(relief.goodwill["raider_clan"] < 0.0);

        let (count, rations) = relief.admit_wave(w1, "player").unwrap();
        assert_eq!(count, 10);
        assert_eq!(rations, 20);
        assert!(relief.goodwill["player"] > 0.0);
    }
}
