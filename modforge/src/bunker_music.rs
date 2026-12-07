//! Craftable Bunker Jukebox, Scavenged Cassettes & Morale Buffs (`Music 1`).
//!
//! Find rare cassettes in town houses & monuments, load them into your powered
//! bunker jukebox, and boost resident morale & stamina regen endlessly via
//! `amp_tier` (`1..infinity`) + unique tracks collected.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// Powered bunker jukebox & cassette library.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BunkerJukebox {
    pub amp_tier: u32,
    pub playing_track: Option<String>,
    pub collected_tracks: BTreeSet<String>,
}

impl Default for BunkerJukebox {
    fn default() -> Self {
        Self {
            amp_tier: 1,
            playing_track: None,
            collected_tracks: BTreeSet::new(),
        }
    }
}

impl BunkerJukebox {
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.amp_tier = self.amp_tier.saturating_add(tiers);
    }

    pub fn add_cassette(&mut self, track: impl Into<String>) -> bool {
        self.collected_tracks.insert(track.into())
    }

    pub fn play(&mut self, track: &str) -> bool {
        if self.collected_tracks.contains(track) {
            self.playing_track = Some(track.to_string());
            true
        } else {
            false
        }
    }

    /// Morale & stamina regen bonus while powered and playing a collected track.
    pub fn morale_bonus_pct(&self, grid_powered: bool) -> f32 {
        if !grid_powered || self.playing_track.is_none() {
            return 0.0;
        }
        let collection_bonus = (self.collected_tracks.len() as f32) * 0.02;
        let tier_bonus = (self.amp_tier.saturating_sub(1) as f32) * 0.05;
        0.08 + collection_bonus + tier_bonus
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jukebox_plays_collected_cassettes_and_scales_morale_endlessly() {
        let mut jb = BunkerJukebox::default();
        assert!(!jb.play("Neon Rain"));
        assert!(jb.add_cassette("Neon Rain"));
        assert!(jb.add_cassette("Bunker Blues"));
        assert!(jb.play("Neon Rain"));
        assert_eq!(jb.morale_bonus_pct(false), 0.0);

        let m1 = jb.morale_bonus_pct(true);
        jb.upgrade_incremental(5);
        assert!(jb.morale_bonus_pct(true) > m1 + 0.20);
    }
}
