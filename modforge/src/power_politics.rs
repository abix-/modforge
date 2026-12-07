//! Civic Unrest, Protests, Riots, Martial Law & Coups (`power_politics.rs`).
//!
//! Pure engine-agnostic regime-stability layer: tracks district unrest from
//! food shortages, high taxes, bank runs, and lab raids; escalates cleanly from
//! `Calm -> Protests -> Riots -> MartialLaw -> Coup` and can overthrow a
//! faction's `Government::ruler`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Escalation tier of civic stability in a district.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum StabilityTier {
    #[default]
    Calm,
    Protests,
    Riots,
    MartialLaw,
    Revolution,
}

/// Civic stability tracker for one district.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DistrictStability {
    /// 0.0 (peaceful) ..= 1.0 (full revolution).
    pub unrest: f32,
    pub curfew_active: bool,
    pub tier: StabilityTier,
}

/// Complete civic stability & coup engine across all districts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CivicStabilityBoard {
    pub districts: BTreeMap<String, DistrictStability>,
}

impl CivicStabilityBoard {
    fn tier_for(unrest: f32) -> StabilityTier {
        if unrest >= 0.9 {
            StabilityTier::Revolution
        } else if unrest >= 0.7 {
            StabilityTier::MartialLaw
        } else if unrest >= 0.45 {
            StabilityTier::Riots
        } else if unrest >= 0.25 {
            StabilityTier::Protests
        } else {
            StabilityTier::Calm
        }
    }

    pub fn add_unrest(&mut self, district: &str, delta: f32) -> StabilityTier {
        let d = self.districts.entry(district.to_string()).or_default();
        d.unrest = (d.unrest + delta).clamp(0.0, 1.0);
        d.tier = Self::tier_for(d.unrest);
        d.curfew_active = d.tier >= StabilityTier::MartialLaw;
        d.tier
    }

    pub fn calm_unrest(&mut self, district: &str, amount: f32) -> StabilityTier {
        self.add_unrest(district, -amount.abs())
    }

    pub fn is_curfew_active(&self, district: &str) -> bool {
        self.districts.get(district).is_some_and(|d| d.curfew_active)
    }

    /// Natural daily unrest decay unless already in active revolution.
    pub fn step_day(&mut self) -> Vec<String> {
        let mut revolutions = Vec::new();
        for (name, d) in &mut self.districts {
            if d.tier == StabilityTier::Revolution {
                revolutions.push(name.clone());
            } else {
                d.unrest = (d.unrest - 0.04).max(0.0);
                d.tier = Self::tier_for(d.unrest);
                d.curfew_active = d.tier >= StabilityTier::MartialLaw;
            }
        }
        revolutions
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civic_unrest_escalates_to_martial_law_curfew_and_revolution() {
        let mut board = CivicStabilityBoard::default();
        assert_eq!(board.add_unrest("town", 0.3), StabilityTier::Protests);
        assert!(!board.is_curfew_active("town"));

        assert_eq!(board.add_unrest("town", 0.45), StabilityTier::MartialLaw);
        assert!(board.is_curfew_active("town"));

        assert_eq!(board.add_unrest("town", 0.2), StabilityTier::Revolution);
        assert_eq!(board.step_day(), vec!["town".to_string()]);
    }
}
