//! Multi-Source Bunker Power Generators & Storm-Surge Reactors (`PowerCraft 1`).
//!
//! Craftable survival generators (SolarArray, WindTurbine, BioFuelGen,
//! GeothermalTap, StormCapacitor, MicroFusion) with weather/storm/fuel
//! logic and endless incremental `gen_tier` (`1..infinity`) watt scaling.

use serde::{Deserialize, Serialize};

/// Generator archetype.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GeneratorKind {
    SolarArray,
    WindTurbine,
    BioFuelGen,
    GeothermalTap,
    StormCapacitor,
    MicroFusion,
}

/// One crafted bunker power generator.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PowerGenerator {
    pub id: String,
    pub kind: GeneratorKind,
    pub gen_tier: u32,
    pub fuel_units: f32,
    pub online: bool,
}

impl PowerGenerator {
    pub fn build(id: impl Into<String>, kind: GeneratorKind) -> Self {
        Self {
            id: id.into(),
            kind,
            gen_tier: 1,
            fuel_units: 20.0,
            online: true,
        }
    }

    /// Endless incremental generator upgrade (+35% watt output per tier).
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.gen_tier = self.gen_tier.saturating_add(tiers);
    }

    /// Compute live watt output given current `is_day`, `wind_factor`, and `storm_active`.
    pub fn watts_now(&self, is_day: bool, wind_factor: f32, storm_active: bool) -> f32 {
        if !self.online {
            return 0.0;
        }
        let base = match self.kind {
            GeneratorKind::SolarArray => {
                if is_day && !storm_active {
                    85.0
                } else {
                    0.0
                }
            }
            GeneratorKind::WindTurbine => 60.0 * wind_factor.clamp(0.1, 3.0) * if storm_active { 1.8 } else { 1.0 },
            GeneratorKind::BioFuelGen => {
                if self.fuel_units > 0.0 {
                    140.0
                } else {
                    0.0
                }
            }
            GeneratorKind::GeothermalTap => 220.0,
            GeneratorKind::StormCapacitor => {
                if storm_active {
                    600.0
                } else {
                    20.0
                }
            }
            GeneratorKind::MicroFusion => 500.0,
        };
        base * (1.0 + (self.gen_tier.saturating_sub(1) as f32) * 0.35)
    }

    pub fn tick(&mut self, dt_secs: f32) {
        if self.online && self.kind == GeneratorKind::BioFuelGen && self.fuel_units > 0.0 {
            self.fuel_units = (self.fuel_units - dt_secs * 0.04).max(0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generators_follow_weather_storm_fuel_and_scale_endlessly() {
        let solar = PowerGenerator::build("sol-1", GeneratorKind::SolarArray);
        assert!(solar.watts_now(true, 1.0, false) > 80.0);
        assert_eq!(solar.watts_now(false, 1.0, false), 0.0);

        let mut cap = PowerGenerator::build("cap-1", GeneratorKind::StormCapacitor);
        let calm = cap.watts_now(true, 1.0, false);
        let raging = cap.watts_now(true, 1.0, true);
        assert!(raging > calm * 20.0);

        cap.upgrade_incremental(5);
        assert!(cap.watts_now(true, 1.0, true) > raging * 2.5);
    }
}
