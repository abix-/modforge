//! Procedural Rust-Style Monument Keycard, Fuse & Switch Puzzles (`Monument 1`).
//!
//! Deterministically generates fuse-box + power-switch + keycard-tier vault
//! puzzles for any monument (`Airfield`, `Launch Site`, `Power Plant`, etc.),
//! scaling card tiers (`Green -> Blue -> Red -> Storm-Tier N`) and vault loot
//! multipliers endlessly with `monument_tier` and `storm_shifts`.

use serde::{Deserialize, Serialize};

/// Keycard clearance tier (scales endlessly via `StormTier(u32)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CardTier {
    Green,
    Blue,
    Red,
    StormTier(u32),
}

impl CardTier {
    pub fn rank(self) -> u32 {
        match self {
            Self::Green => 1,
            Self::Blue => 2,
            Self::Red => 3,
            Self::StormTier(n) => 3 + n.max(1),
        }
    }
}

/// Live state of one monument's powered vault puzzle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MonumentPuzzle {
    pub monument_name: String,
    pub monument_tier: u32,
    pub required_card: CardTier,
    pub fuses_needed: u32,
    pub fuses_inserted: u32,
    pub switches_needed: u32,
    pub switches_flipped: u32,
    pub power_timer_secs: f32,
    pub vault_unlocked: bool,
    pub clears: u32,
}

impl MonumentPuzzle {
    /// Deterministically generate a puzzle for any monument at `monument_tier` (`1..infinity`).
    pub fn generate(
        monument_name: impl Into<String>,
        monument_tier: u32,
        storm_shifts: u32,
    ) -> Self {
        let tier = monument_tier.max(1) + (storm_shifts / 3);
        let required_card = match tier {
            1..=2 => CardTier::Green,
            3..=4 => CardTier::Blue,
            5..=6 => CardTier::Red,
            n => CardTier::StormTier(n - 6),
        };
        let fuses_needed = (tier / 3).clamp(1, 3);
        let switches_needed = (tier / 2).clamp(1, 4);
        Self {
            monument_name: monument_name.into(),
            monument_tier: tier,
            required_card,
            fuses_needed,
            fuses_inserted: 0,
            switches_needed,
            switches_flipped: 0,
            power_timer_secs: 0.0,
            vault_unlocked: false,
            clears: 0,
        }
    }

    pub fn insert_fuse(&mut self) -> bool {
        if self.fuses_inserted >= self.fuses_needed {
            return false;
        }
        self.fuses_inserted += 1;
        if self.fuses_inserted == self.fuses_needed {
            self.power_timer_secs = 180.0;
        }
        true
    }

    pub fn flip_switch(&mut self) -> bool {
        if self.power_timer_secs <= 0.0 || self.switches_flipped >= self.switches_needed {
            return false;
        }
        self.switches_flipped += 1;
        true
    }

    /// Swipe a keycard at the vault reader; unlocks if fuses, switches, power, and card rank suffice.
    pub fn swipe_card(&mut self, card: CardTier) -> bool {
        if self.power_timer_secs <= 0.0
            || self.fuses_inserted < self.fuses_needed
            || self.switches_flipped < self.switches_needed
            || card.rank() < self.required_card.rank()
        {
            return false;
        }
        self.vault_unlocked = true;
        self.clears = self.clears.saturating_add(1);
        true
    }

    /// Tick fuse power countdown; when it expires, power drops and switches reset.
    pub fn tick(&mut self, dt_secs: f32) {
        if self.power_timer_secs > 0.0 {
            self.power_timer_secs = (self.power_timer_secs - dt_secs).max(0.0);
            if self.power_timer_secs == 0.0 && !self.vault_unlocked {
                self.switches_flipped = 0;
            }
        }
    }

    /// Endless loot quality multiplier for clearing this monument vault.
    pub fn vault_loot_mult(&self) -> f32 {
        1.0 + (self.monument_tier as f32) * 0.25 + (self.clears as f32) * 0.05
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monument_puzzle_requires_fuses_switches_and_card_tier_scaling_endlessly() {
        let mut p = MonumentPuzzle::generate("Launch Site", 5, 6);
        assert!(matches!(p.required_card, CardTier::StormTier(_)));
        assert!(!p.flip_switch());

        for _ in 0..p.fuses_needed {
            assert!(p.insert_fuse());
        }
        for _ in 0..p.switches_needed {
            assert!(p.flip_switch());
        }

        // Green card rejected; matching StormTier unlocks vault!
        assert!(!p.swipe_card(CardTier::Green));
        assert!(p.swipe_card(p.required_card));
        assert!(p.vault_unlocked);
        assert!(p.vault_loot_mult() > 2.5);
    }
}
