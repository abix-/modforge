//! Modular Vehicle, Boat & Submarine Crafting + Endless Tuning (`VehCraft 1`).
//!
//! Atlas ship-building meets Rust modular cars: assemble any chassis from
//! swappable modules (Engine, Armor, Cargo, TurretMount, StormShield) and
//! endlessly tune its level (`tune_level: 1..infinity`) for faster monument runs
//! and deeper storm survival.

use serde::{Deserialize, Serialize};

/// Base chassis archetype.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChassisKind {
    ScrapBuggy,
    ArmoredTruck,
    HoverSkiff,
    SmugglerSub,
}

/// Swappable vehicle module installed in a chassis bay.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum VehicleModule {
    Engine {
        speed_bonus_mps: f32,
        fuel_burn_mult: f32,
    },
    Armor {
        hp_bonus: f32,
        weight_kg: f32,
    },
    CargoRack {
        capacity_kg: f32,
    },
    TurretMount {
        weapon_slots: u32,
    },
    StormShield {
        storm_mitigation: f32,
    },
}

/// A custom-built modular vehicle with endless incremental tuning.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CustomVehicle {
    pub name: String,
    pub chassis: ChassisKind,
    pub max_bays: usize,
    pub tune_level: u32,
    pub modules: Vec<VehicleModule>,
}

impl CustomVehicle {
    pub fn build(name: impl Into<String>, chassis: ChassisKind) -> Self {
        let max_bays = match chassis {
            ChassisKind::ScrapBuggy => 3,
            ChassisKind::HoverSkiff => 4,
            ChassisKind::ArmoredTruck => 6,
            ChassisKind::SmugglerSub => 5,
        };
        Self {
            name: name.into(),
            chassis,
            max_bays,
            tune_level: 0,
            modules: Vec::new(),
        }
    }

    pub fn install(&mut self, module: VehicleModule) -> bool {
        if self.modules.len() >= self.max_bays {
            return false;
        }
        self.modules.push(module);
        true
    }

    /// Endless incremental tuning (+8% speed, armor, and cargo per tune level).
    pub fn tune_incremental(&mut self, levels: u32) {
        self.tune_level = self.tune_level.saturating_add(levels);
    }

    fn tune_mult(&self) -> f32 {
        1.0 + (self.tune_level as f32) * 0.08
    }

    pub fn top_speed_mps(&self) -> f32 {
        let base = match self.chassis {
            ChassisKind::ScrapBuggy => 16.0,
            ChassisKind::HoverSkiff => 20.0,
            ChassisKind::ArmoredTruck => 12.0,
            ChassisKind::SmugglerSub => 11.0,
        };
        let bonus: f32 = self
            .modules
            .iter()
            .map(|m| match m {
                VehicleModule::Engine {
                    speed_bonus_mps, ..
                } => *speed_bonus_mps,
                VehicleModule::Armor { weight_kg, .. } => -(weight_kg * 0.005),
                _ => 0.0,
            })
            .sum();
        ((base + bonus).max(4.0)) * self.tune_mult()
    }

    pub fn cargo_capacity_kg(&self) -> f32 {
        let base = match self.chassis {
            ChassisKind::ScrapBuggy => 120.0,
            ChassisKind::HoverSkiff => 160.0,
            ChassisKind::ArmoredTruck => 450.0,
            ChassisKind::SmugglerSub => 320.0,
        };
        let bonus: f32 = self
            .modules
            .iter()
            .map(|m| match m {
                VehicleModule::CargoRack { capacity_kg } => *capacity_kg,
                _ => 0.0,
            })
            .sum();
        (base + bonus) * self.tune_mult()
    }

    pub fn storm_mitigation(&self) -> f32 {
        let raw: f32 = self
            .modules
            .iter()
            .map(|m| match m {
                VehicleModule::StormShield { storm_mitigation } => *storm_mitigation,
                _ => 0.0,
            })
            .sum();
        (raw * (1.0 + (self.tune_level as f32) * 0.03)).min(0.95)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modular_vehicle_bays_and_endless_tuning_scale_cleanly() {
        let mut truck = CustomVehicle::build("War-Rig", ChassisKind::ArmoredTruck);
        assert!(truck.install(VehicleModule::Engine {
            speed_bonus_mps: 6.0,
            fuel_burn_mult: 1.2,
        }));
        assert!(truck.install(VehicleModule::CargoRack { capacity_kg: 300.0 }));
        assert!(truck.install(VehicleModule::StormShield {
            storm_mitigation: 0.45
        }));

        let base_speed = truck.top_speed_mps();
        let base_cargo = truck.cargo_capacity_kg();
        truck.tune_incremental(10);

        assert!(truck.top_speed_mps() > base_speed * 1.7);
        assert!(truck.cargo_capacity_kg() > base_cargo * 1.7);
        assert!(truck.storm_mitigation() > 0.55);
    }
}
