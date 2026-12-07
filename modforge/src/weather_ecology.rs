//! Living weather & seasonal flora ecology (`weather_ecology.rs`).
//!
//! Connects weather (rain, drought, cold snap, storms) to `modforge::grow`
//! soil moisture, plant vigor, seasonal foliage tint, and post-storm regrowth.

use serde::{Deserialize, Serialize};

/// Four seasons cycling smoothly across simulation days.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

/// World-level soil and seasonal flora state.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WeatherEcology {
    pub soil_moisture: f32,
    pub season: Season,
    pub day_of_year: u32,
    pub days_per_season: u32,
}

impl Default for WeatherEcology {
    fn default() -> Self {
        Self {
            soil_moisture: 0.65,
            season: Season::Spring,
            day_of_year: 0,
            days_per_season: 14,
        }
    }
}

impl WeatherEcology {
    /// Step ecology by one day given precipitation (`0.0..1.0`) and heat (`0.0..1.0`).
    pub fn step_day(&mut self, rain_intensity: f32, heat_stress: f32) {
        self.day_of_year = self.day_of_year.wrapping_add(1);
        let idx = (self.day_of_year / self.days_per_season.max(1)) % 4;
        self.season = match idx {
            0 => Season::Spring,
            1 => Season::Summer,
            2 => Season::Autumn,
            _ => Season::Winter,
        };
        self.soil_moisture = (self.soil_moisture + rain_intensity * 0.35 - 0.08 - heat_stress * 0.18).clamp(0.05, 1.0);
    }

    /// Unified growth vigor multiplier fed into `modforge::grow::PlantInstance::vigor`.
    pub fn plant_vigor(&self) -> f32 {
        let season_mult = match self.season {
            Season::Spring => 1.35,
            Season::Summer => 1.15,
            Season::Autumn => 0.75,
            Season::Winter => 0.30,
        };
        let moisture_mult = 0.45 + self.soil_moisture * 1.15;
        (season_mult * moisture_mult).clamp(0.15, 2.2)
    }

    /// Seasonal foliage RGB multiplier for trees and bushes.
    pub fn foliage_tint(&self) -> [f32; 3] {
        match self.season {
            Season::Spring => [0.92, 1.08, 0.90],
            Season::Summer => [1.00, 1.00, 0.96],
            Season::Autumn => [1.18, 0.88, 0.58],
            Season::Winter => [0.78, 0.84, 0.92],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rain_boosts_vigor_and_seasons_rotate() {
        let mut eco = WeatherEcology::default();
        let dry_v = eco.plant_vigor();
        eco.step_day(1.0, 0.0);
        assert!(eco.plant_vigor() > dry_v);
        for _ in 0..30 {
            eco.step_day(0.2, 0.2);
        }
        assert_eq!(eco.season, Season::Autumn);
    }
}
