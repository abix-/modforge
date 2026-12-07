//! Diablo-2 / Borderlands Loot Drop Excitement (`loot_juice.rs`).
//!
//! Pure engine-agnostic loot-drop feedback layer (FUN 9): maps item rarity
//! tiers to unmistakable visual beam colors, beacon heights, and ascending
//! dopamine fanfare chords so cracking a tier-6 boarded house or secret room
//! feels unforgettable.

use serde::{Deserialize, Serialize};

/// Visual + audio dopamine package for a dropped/discovered loot item.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LootFanfare {
    pub tier: u8,
    pub label: String,
    /// RGB beam/glow tint (0.0..=1.0).
    pub beam_rgb: [f32; 3],
    pub beam_height_m: f32,
    /// Ascending arpeggio frequencies (Hz) for procedural Bevy Pitch fanfare.
    pub chime_chord_hz: Vec<f32>,
}

/// Resolve the unmistakable visual & audio fanfare for a loot tier (`0..=6+`).
pub fn fanfare_for_tier(tier: u8) -> LootFanfare {
    match tier {
        0..=1 => LootFanfare {
            tier,
            label: "Common".into(),
            beam_rgb: [0.85, 0.85, 0.85],
            beam_height_m: 0.0,
            chime_chord_hz: vec![],
        },
        2 => LootFanfare {
            tier,
            label: "Uncommon".into(),
            beam_rgb: [0.25, 0.9, 0.35],
            beam_height_m: 1.5,
            chime_chord_hz: vec![523.25],
        },
        3 => LootFanfare {
            tier,
            label: "Rare".into(),
            beam_rgb: [0.25, 0.6, 1.0],
            beam_height_m: 2.5,
            chime_chord_hz: vec![523.25, 659.25],
        },
        4 => LootFanfare {
            tier,
            label: "Epic".into(),
            beam_rgb: [0.75, 0.3, 1.0],
            beam_height_m: 3.5,
            chime_chord_hz: vec![523.25, 659.25, 783.99],
        },
        5 => LootFanfare {
            tier,
            label: "Legendary".into(),
            beam_rgb: [1.0, 0.65, 0.1],
            beam_height_m: 5.0,
            chime_chord_hz: vec![523.25, 659.25, 783.99, 1046.5],
        },
        _ => LootFanfare {
            tier,
            label: "Mythic / Alien".into(),
            beam_rgb: [0.1, 1.0, 0.9],
            beam_height_m: 7.0,
            chime_chord_hz: vec![587.33, 739.99, 880.0, 1174.66],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn higher_loot_tiers_escalate_beam_height_and_fanfare_chord() {
        let common = fanfare_for_tier(1);
        let legend = fanfare_for_tier(5);
        let mythic = fanfare_for_tier(7);
        assert_eq!(common.beam_height_m, 0.0);
        assert!(legend.beam_height_m >= 5.0);
        assert_eq!(legend.chime_chord_hz.len(), 4);
        assert!(mythic.beam_height_m > legend.beam_height_m);
    }
}
