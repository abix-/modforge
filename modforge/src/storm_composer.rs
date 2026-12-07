//! Diablo-2-style stacked storm affix composer (`storm_composer.rs`).
//!
//! Composes all 10 storm effects (`Storm effect 1-10`: Bounty, Shuffle, Rot,
//! Arrival, Static, Forgetting, Changing, Hunting, Deep, Wipe) and stacks
//! additional affixes endlessly as storm count rises (`1..infinity`).

use serde::{Deserialize, Serialize};

/// Individual storm effect affix.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StormAffix {
    Bounty,
    Shuffle,
    Rot,
    Arrival,
    Static,
    Forgetting,
    Changing,
    Hunting,
    Deep,
    Wipe,
}

const ALL_AFFIXES: [StormAffix; 10] = [
    StormAffix::Bounty,
    StormAffix::Shuffle,
    StormAffix::Rot,
    StormAffix::Arrival,
    StormAffix::Static,
    StormAffix::Forgetting,
    StormAffix::Changing,
    StormAffix::Hunting,
    StormAffix::Deep,
    StormAffix::Wipe,
];

/// A composed storm with `1..N` stacked affixes and an endless intensity multiplier.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StackedStorm {
    pub storm_number: u32,
    pub affixes: Vec<StormAffix>,
    pub intensity_mult: f32,
}

impl StackedStorm {
    /// Deterministically compose a storm for `storm_number` (`1..infinity`),
    /// stacking more affixes on later storms like Diablo 2 rare modifiers.
    pub fn roll(seed: u64, storm_number: u32) -> Self {
        let n = storm_number.max(1);
        let affix_count = (1 + (n / 3)).min(5) as usize;
        let mut affixes = Vec::with_capacity(affix_count);
        for k in 0..affix_count {
            let h = crate::ground::tile_hash(seed ^ 0x570A_A01F, (n as i32, k as i32), 0xA11F);
            let pick = ALL_AFFIXES[(h as usize) % ALL_AFFIXES.len()];
            if !affixes.contains(&pick) {
                affixes.push(pick);
            }
        }
        Self {
            storm_number: n,
            affixes,
            intensity_mult: 1.0 + (n - 1) as f32 * 0.22,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn later_storms_stack_multiple_affixes_and_scale_intensity() {
        let early = StackedStorm::roll(77, 1);
        let late = StackedStorm::roll(77, 12);
        assert_eq!(early.affixes.len(), 1);
        assert!(late.affixes.len() >= 2);
        assert!(late.intensity_mult > early.intensity_mult);
    }
}
