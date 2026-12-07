//! Rust-style monument keycard, fuse & radiation puzzle loops (`monument_puzzles_v2.rs`).
//!
//! Scales from Green (tier 1) -> Blue (tier 2) -> Red (tier 3) -> Endless Tier-N
//! keycards/fuses with radiation pockets, circuit timers, and tiered loot respawns.

use serde::{Deserialize, Serialize};

/// One active monument puzzle circuit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MonumentCircuit {
    pub monument: String,
    pub tier: u32,
    pub fuse_inserted: bool,
    pub fuse_remaining_secs: f32,
    pub door_unlocked: bool,
    pub radiation_rad_per_sec: f32,
    pub loot_respawn_secs: f32,
}

impl MonumentCircuit {
    /// Generate a monument circuit for any tier (`1..infinity`).
    pub fn new(monument: impl Into<String>, tier: u32) -> Self {
        let t = tier.max(1);
        Self {
            monument: monument.into(),
            tier: t,
            fuse_inserted: false,
            fuse_remaining_secs: 0.0,
            door_unlocked: false,
            radiation_rad_per_sec: (t as f32 - 1.0) * 1.8,
            loot_respawn_secs: 0.0,
        }
    }

    /// Insert a fuse to power the card reader for `duration_secs`.
    pub fn insert_fuse(&mut self, duration_secs: f32) {
        self.fuse_inserted = true;
        self.fuse_remaining_secs = duration_secs.max(30.0);
    }

    /// Swipe a keycard of `card_tier`; succeeds when powered and `card_tier >= self.tier`.
    pub fn swipe_card(&mut self, card_tier: u32) -> bool {
        if self.fuse_inserted && self.fuse_remaining_secs > 0.0 && card_tier >= self.tier {
            self.door_unlocked = true;
            true
        } else {
            false
        }
    }

    /// Tick circuit timers and loot respawn cooldowns.
    pub fn tick(&mut self, dt_secs: f32) {
        if self.fuse_inserted {
            self.fuse_remaining_secs = (self.fuse_remaining_secs - dt_secs).max(0.0);
            if self.fuse_remaining_secs <= 0.0 {
                self.fuse_inserted = false;
            }
        }
        if self.loot_respawn_secs > 0.0 {
            self.loot_respawn_secs = (self.loot_respawn_secs - dt_secs).max(0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monument_circuit_requires_fuse_and_matching_card_tier() {
        let mut c = MonumentCircuit::new("water treatment plant", 4);
        assert!(!c.swipe_card(4));
        c.insert_fuse(120.0);
        assert!(!c.swipe_card(3));
        assert!(c.swipe_card(4));
        assert!(c.door_unlocked);
    }
}
