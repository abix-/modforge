//! Generative socio-economic neighborhood engine (`neighborhood_econ.rs`).
//!
//! Pure engine-agnostic simulation of town districts across endless income
//! tiers (`1..infinity`): property values, storm damage vs gentrification,
//! local taxes, policing coverage, and organic lot tier evolution.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Socio-economic district profile generated for a town neighborhood.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Neighborhood {
    pub id: String,
    pub wealth_tier: u32,
    pub property_value: f32,
    pub upkeep_health: f32,
    pub tax_rate: f32,
    pub police_coverage: f32,
    pub lot_count: u32,
}

/// Complete town neighborhood economy ledger.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NeighborhoodEconomy {
    pub districts: BTreeMap<String, Neighborhood>,
    pub total_tax_collected: f64,
}

impl NeighborhoodEconomy {
    /// Register or seed a neighborhood at any income tier (`1..infinity`).
    pub fn seed_district(&mut self, id: impl Into<String>, wealth_tier: u32, lot_count: u32) {
        let key = id.into();
        let t = wealth_tier.max(1);
        self.districts.insert(
            key.clone(),
            Neighborhood {
                id: key,
                wealth_tier: t,
                property_value: 25_000.0 * (1.65f32).powi((t - 1) as i32),
                upkeep_health: 1.0,
                tax_rate: (0.04 + 0.015 * (t as f32)).min(0.35),
                police_coverage: (0.25 + 0.14 * (t as f32)).min(1.0),
                lot_count: lot_count.max(1),
            },
        );
    }

    /// Advance one sim day: collect property taxes, gently gentrify thriving
    /// districts, or decay neglected ones.
    pub fn step_day(&mut self, storm_damage: f32) -> f64 {
        let mut collected = 0.0;
        for d in self.districts.values_mut() {
            d.upkeep_health = (d.upkeep_health - storm_damage * 0.25 + 0.04 * d.police_coverage).clamp(0.1, 1.0);
            let growth = if d.upkeep_health > 0.85 { 1.012 } else if d.upkeep_health < 0.45 { 0.985 } else { 1.0 };
            d.property_value = (d.property_value * growth).max(5_000.0);
            let next_threshold = 25_000.0 * (1.65f32).powi(d.wealth_tier as i32);
            if d.property_value >= next_threshold {
                d.wealth_tier = d.wealth_tier.saturating_add(1);
            }
            let day_tax = (d.property_value * d.tax_rate * d.lot_count as f32 / 30.0) as f64;
            collected += day_tax;
        }
        self.total_tax_collected += collected;
        collected
    }

    /// Invest capital into a district to upgrade its wealth tier endlessly.
    pub fn invest(&mut self, id: &str, credits: f32) -> Option<u32> {
        let d = self.districts.get_mut(id)?;
        d.property_value += credits.max(0.0);
        d.upkeep_health = (d.upkeep_health + 0.15).min(1.0);
        while d.property_value >= 25_000.0 * (1.65f32).powi(d.wealth_tier as i32) {
            d.wealth_tier = d.wealth_tier.saturating_add(1);
        }
        Some(d.wealth_tier)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighborhoods_collect_taxes_and_scale_tiers_endlessly() {
        let mut econ = NeighborhoodEconomy::default();
        econ.seed_district("west_cottages", 1, 12);
        econ.seed_district("east_estates", 5, 6);
        let tax = econ.step_day(0.0);
        assert!(tax > 0.0);
        let upgraded = econ.invest("west_cottages", 250_000.0).unwrap();
        assert!(upgraded >= 4);
    }
}
