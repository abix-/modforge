//! Dynamic Open-World Encounter, Downed Drone & Convoy Generator (`EventGen 1`).
//!
//! Deterministically spawns emergent open-world events (Downed Alien Drone,
//! Armed Supply Convoy, Ghost-Ship Drift, Mutant Ambush, High-Tier Airdrop)
//! scaling risk, defenders, and loot tier endlessly with `storm_shifts` & distance.

use serde::{Deserialize, Serialize};

/// Open-world dynamic event archetype.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DynamicEventKind {
    DownedAlienDrone,
    RivalSupplyConvoy,
    HighTierAirdrop,
    GhostShipWreck,
    RaiderAmbush,
}

/// One spawned dynamic world encounter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DynamicEncounter {
    pub id: u64,
    pub kind: DynamicEventKind,
    pub title: String,
    pub at: [f32; 2],
    pub event_tier: u32,
    pub defender_count: u32,
    pub loot_boxes: u32,
    pub time_limit_secs: f32,
    pub claimed: bool,
}

impl DynamicEncounter {
    /// Generate a deterministic encounter for `(id, seed, at, storm_shifts)`.
    pub fn generate(id: u64, seed: u64, at: [f32; 2], storm_shifts: u32) -> Self {
        let h = seed ^ id.wrapping_mul(0x9e3779b97f4a7c15) ^ u64::from(storm_shifts).wrapping_mul(0xbf58476d1ce4e5b9);
        let dist = at[0].hypot(at[1]);
        let event_tier = 1 + (dist / 220.0) as u32 + storm_shifts;
        let (kind, title) = match h % 5 {
            0 => (DynamicEventKind::DownedAlienDrone, "Downed Vakkex Spy-Drone"),
            1 => (DynamicEventKind::RivalSupplyConvoy, "Rival Bunker Supply Convoy"),
            2 => (DynamicEventKind::HighTierAirdrop, "Sponsored Whale Airdrop"),
            3 => (DynamicEventKind::GhostShipWreck, "Storm-Washed Ghost Wreck"),
            _ => (DynamicEventKind::RaiderAmbush, "Highway Raider Checkpoint"),
        };
        Self {
            id,
            kind,
            title: format!("{title} (T{event_tier})"),
            at,
            event_tier,
            defender_count: 2 + (event_tier / 2).min(12),
            loot_boxes: 1 + (event_tier / 3).min(6),
            time_limit_secs: 300.0,
            claimed: false,
        }
    }

    pub fn tick(&mut self, dt_secs: f32) -> bool {
        self.time_limit_secs = (self.time_limit_secs - dt_secs).max(0.0);
        self.time_limit_secs > 0.0 && !self.claimed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamic_encounters_scale_tier_defenders_and_loot_endlessly() {
        let e1 = DynamicEncounter::generate(1, 42, [80.0, 20.0], 0);
        let mut e2 = DynamicEncounter::generate(2, 42, [500.0, 400.0], 6);
        assert!(e2.event_tier > e1.event_tier);
        assert!(e2.defender_count >= e1.defender_count);
        assert!(e2.loot_boxes >= e1.loot_boxes);
        assert!(e2.tick(100.0));
        assert!(!e2.tick(250.0));
    }
}
