//! Rust-Style Base Electricity, Batteries, Switches & Automated Defenses (`base_automation.rs`).
//!
//! Pure engine-agnostic base-automation grid (`BaseAuto 1`):
//! - Solar panels, wind turbines, and fuel generators feed **Battery Banks**.
//! - Wired switches, pressure plates, and laser tripwires toggle **Auto-Turrets**,
//!   **Electric Blast Doors**, **Hydroponics Lamps**, and **Raid Sirens**.
//! - EMP storms or cut wires drain or trip unshielded circuits!

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Type of electrical device wired into a bunker/base circuit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceKind {
    SolarPanel,
    FuelGenerator,
    BatteryBank,
    AutoTurret,
    ElectricDoor,
    HydroLamp,
    RaidSiren,
}

/// One wired electrical device in a base circuit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CircuitDevice {
    pub id: u64,
    pub kind: DeviceKind,
    /// Watts generated (>0) or consumed (<0).
    pub watts: f32,
    pub switch_on: bool,
    pub emp_shielded: bool,
    pub emp_disabled_secs: f32,
}

/// Complete electrical automation grid for one bunker or compound.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BaseCircuit {
    pub next_id: u64,
    pub devices: BTreeMap<u64, CircuitDevice>,
    pub battery_wh: f32,
    pub battery_capacity_wh: f32,
}

impl BaseCircuit {
    pub fn add_device(&mut self, kind: DeviceKind, watts: f32, emp_shielded: bool) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        if kind == DeviceKind::BatteryBank {
            self.battery_capacity_wh += watts.abs().max(100.0);
        }
        self.devices.insert(
            id,
            CircuitDevice {
                id,
                kind,
                watts,
                switch_on: true,
                emp_shielded,
                emp_disabled_secs: 0.0,
            },
        );
        id
    }

    pub fn set_switch(&mut self, id: u64, on: bool) -> bool {
        let Some(d) = self.devices.get_mut(&id) else {
            return false;
        };
        d.switch_on = on;
        true
    }

    pub fn strike_emp(&mut self, duration_secs: f32) {
        for d in self.devices.values_mut() {
            if !d.emp_shielded {
                d.emp_disabled_secs = d.emp_disabled_secs.max(duration_secs.max(0.0));
            }
        }
    }

    /// Step circuit by `dt_secs` (`sunlight`: 0.0 night .. 1.0 noon).
    /// Returns `(grid_powered, active_turrets)`.
    pub fn tick(&mut self, dt_secs: f32, sunlight: f32) -> (bool, usize) {
        let dt = dt_secs.max(0.0);
        let mut gen_w = 0.0f32;
        let mut draw_w = 0.0f32;
        let mut active_turrets = 0usize;

        for d in self.devices.values_mut() {
            if d.emp_disabled_secs > 0.0 {
                d.emp_disabled_secs = (d.emp_disabled_secs - dt).max(0.0);
                continue;
            }
            if !d.switch_on || d.kind == DeviceKind::BatteryBank {
                continue;
            }
            if d.watts > 0.0 {
                let eff = if d.kind == DeviceKind::SolarPanel {
                    sunlight.clamp(0.0, 1.0)
                } else {
                    1.0
                };
                gen_w += d.watts * eff;
            } else {
                draw_w += -d.watts;
                if d.kind == DeviceKind::AutoTurret {
                    active_turrets += 1;
                }
            }
        }

        let net_wh = (gen_w - draw_w) * (dt / 3600.0);
        if net_wh >= 0.0 {
            self.battery_wh = (self.battery_wh + net_wh).min(self.battery_capacity_wh);
            (true, active_turrets)
        } else if self.battery_wh + net_wh >= 0.0 {
            self.battery_wh += net_wh;
            (true, active_turrets)
        } else {
            self.battery_wh = 0.0;
            (false, 0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solar_charges_battery_for_night_turrets_and_emp_trips_unshielded_circuits() {
        let mut grid = BaseCircuit::default();
        let _solar = grid.add_device(DeviceKind::SolarPanel, 120.0, false);
        let _batt = grid.add_device(DeviceKind::BatteryBank, 500.0, true);
        let _turret = grid.add_device(DeviceKind::AutoTurret, -40.0, false);

        // Daytime charges battery while running turret.
        let (ok_day, t_day) = grid.tick(1800.0, 1.0);
        assert!(ok_day);
        assert_eq!(t_day, 1);
        assert!(grid.battery_wh > 35.0);

        // Nighttime runs turret off stored battery!
        let (ok_night, t_night) = grid.tick(600.0, 0.0);
        assert!(ok_night);
        assert_eq!(t_night, 1);

        // EMP knocks out unshielded turret!
        grid.strike_emp(30.0);
        let (_, t_emp) = grid.tick(1.0, 1.0);
        assert_eq!(t_emp, 0);
    }
}
