//! Boss Trophy Hall, Prestige Auras & Alien-Show Merchandising (`Trophy 1`).
//!
//! Mount defeated world-boss trophies and storm relics in your bunker museum:
//! every mounted trophy grants a permanent passive prestige buff and boosts
//! alien-show merchandise revenue endlessly via `trophy_tier` (`1..infinity`).

use serde::{Deserialize, Serialize};

/// One mounted boss or milestone trophy.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MountedTrophy {
    pub boss_name: String,
    pub trophy_tier: u32,
}

/// Bunker trophy hall & show merchandising desk.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TrophyHall {
    pub trophies: Vec<MountedTrophy>,
    pub merch_revenue_total: u64,
}

impl TrophyHall {
    pub fn mount(&mut self, boss_name: impl Into<String>, trophy_tier: u32) {
        self.trophies.push(MountedTrophy {
            boss_name: boss_name.into(),
            trophy_tier: trophy_tier.max(1),
        });
    }

    /// Total prestige score across all mounted trophies (uncapped).
    pub fn prestige_score(&self) -> u32 {
        self.trophies.iter().map(|t| t.trophy_tier * 5).sum()
    }

    /// Passive combat & craft aura multiplier (+1% per 5 prestige points).
    pub fn aura_mult(&self) -> f32 {
        1.0 + (self.prestige_score() as f32) * 0.002
    }

    /// Collect daily alien-show merch sales scaled by mounted trophies & popularity.
    pub fn collect_daily_merch(&mut self, popularity: f32) -> u32 {
        let pop_mult = (1.0 + popularity.max(0.0)).max(0.2);
        let earned = ((self.prestige_score() as f32) * 4.0 * pop_mult).round() as u32;
        self.merch_revenue_total = self.merch_revenue_total.saturating_add(u64::from(earned));
        earned
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trophy_hall_scales_prestige_aura_and_alien_merch_endlessly() {
        let mut hall = TrophyHall::default();
        hall.mount("Voltaic Storm Hound Alpha (T4)", 4);
        hall.mount("Cinder Juggernaut (T12)", 12);
        assert_eq!(hall.prestige_score(), 80);
        assert!(hall.aura_mult() > 1.15);
        let rev = hall.collect_daily_merch(0.8);
        assert!(rev > 500);
    }
}
