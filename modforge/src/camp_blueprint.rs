//! Portable Field Camps, Spread-Out Bedroll Network & Hidden Stashes (`Camp 1`).
//!
//! Supports spreading respawn beds across the map ("protect your bed at all
//! costs, or spread your bed around"), burying stealth loot stashes with
//! concealment checks, and endlessly upgrading camp comfort/cooldowns via
//! incremental `camp_tier` (`1..infinity`).

use serde::{Deserialize, Serialize};

/// One deployed field bedroll or forward camp.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldBed {
    pub id: String,
    pub label: String,
    pub at: [f32; 2],
    pub camp_tier: u32,
    pub cooldown_secs: f32,
    pub concealed: f32,
    pub intact: bool,
}

impl FieldBed {
    pub fn deploy(id: impl Into<String>, label: impl Into<String>, at: [f32; 2], concealed: f32) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            at,
            camp_tier: 1,
            cooldown_secs: 0.0,
            concealed: concealed.clamp(0.0, 1.0),
            intact: true,
        }
    }

    /// Endless incremental camp upgrade (reduces respawn cooldown & boosts concealment).
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.camp_tier = self.camp_tier.saturating_add(tiers);
        self.concealed = (self.concealed + (tiers as f32) * 0.04).min(0.98);
    }

    /// Base respawn cooldown shrinks asymptotically with `camp_tier`.
    pub fn respawn_cooldown_secs(&self) -> f32 {
        (180.0 / (1.0 + (self.camp_tier.saturating_sub(1) as f32) * 0.15)).max(15.0)
    }

    /// Use this bed for respawn; returns true if intact and off cooldown.
    pub fn respawn_here(&mut self) -> bool {
        if !self.intact || self.cooldown_secs > 0.0 {
            return false;
        }
        self.cooldown_secs = self.respawn_cooldown_secs();
        true
    }

    pub fn tick(&mut self, dt_secs: f32) {
        if self.cooldown_secs > 0.0 {
            self.cooldown_secs = (self.cooldown_secs - dt_secs).max(0.0);
        }
    }
}

/// Network of spread-out beds and buried stashes owned by one survivor/faction.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CampNetwork {
    pub beds: Vec<FieldBed>,
}

impl CampNetwork {
    /// Pick the nearest intact, off-cooldown bed to `death_pos`.
    pub fn nearest_ready_bed(&mut self, death_pos: [f32; 2]) -> Option<&mut FieldBed> {
        let idx = self
            .beds
            .iter()
            .enumerate()
            .filter(|(_, b)| b.intact && b.cooldown_secs <= 0.0)
            .min_by(|(_, a), (_, b)| {
                let da = (a.at[0] - death_pos[0]).hypot(a.at[1] - death_pos[1]);
                let db = (b.at[0] - death_pos[0]).hypot(b.at[1] - death_pos[1]);
                da.total_cmp(&db)
            })?
            .0;
        Some(&mut self.beds[idx])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spread_bed_network_selects_nearest_ready_and_scales_cooldown() {
        let mut net = CampNetwork::default();
        let mut b1 = FieldBed::deploy("b1", "Ridge Bag", [100.0, 0.0], 0.4);
        b1.upgrade_incremental(5);
        let b2 = FieldBed::deploy("b2", "Bunker Cot", [0.0, 0.0], 0.9);
        net.beds.push(b1);
        net.beds.push(b2);

        let chosen = net.nearest_ready_bed([85.0, 10.0]).unwrap();
        assert_eq!(chosen.id, "b1");
        assert!(chosen.respawn_cooldown_secs() < 120.0);
        assert!(chosen.respawn_here());

        // While b1 is on cooldown, fallback automatically picks b2.
        let fallback = net.nearest_ready_bed([85.0, 10.0]).unwrap();
        assert_eq!(fallback.id, "b2");
    }
}
