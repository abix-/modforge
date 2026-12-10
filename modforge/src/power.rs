//! Power (topside todo 29; authority.md "PowerGrid": generators burn
//! fuel, wiring connects consumers, no fuel means no power, a real
//! simulation, not a toggle). A grid is the generators and consumers
//! wired together. A generator with fuel gives its output and burns its
//! fuel over time; the grid's supply goes to its consumers in their
//! order, each powered only if the whole of its draw is left (Rust's
//! electricity: a consumer short of its draw does not run). Engine-free.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One generator: what it gives running, and how long one fuel lasts it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeneratorDef {
    pub output: f32,
    /// Seconds one unit of fuel runs it.
    pub burn_secs: f32,
}

/// One generator's running state: how far into its current fuel it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Burning {
    pub into: f32,
}

impl Burning {
    /// Run `dt` seconds with `fuel` units in it: how many units are used
    /// up, and whether it gave power. No fuel, no power.
    pub fn run(&mut self, def: &GeneratorDef, fuel: u32, dt: f32) -> (u32, bool) {
        if fuel == 0 {
            self.into = 0.0;
            return (0, false);
        }
        self.into += dt;
        let mut used = 0;
        while self.into >= def.burn_secs && used < fuel {
            self.into -= def.burn_secs;
            used += 1;
        }
        (used, true)
    }
}

/// Whether a light is lit (topside-town "Everything works"; Project
/// Zomboid's house power): its switch on, its house's breaker on, and the
/// breaker on a grid with power (the town's lines from the substation, or
/// a generator wired to it).
pub fn lit(grid: bool, breaker_on: bool, switch_on: bool) -> bool {
    grid && breaker_on && switch_on
}

/// Which consumers are powered: the supply given out in order, each
/// powered only if its whole draw is left.
pub fn share(supply: f32, draws: &[f32]) -> Vec<bool> {
    let mut left = supply;
    draws
        .iter()
        .map(|draw| {
            if *draw <= left {
                left -= draw;
                true
            } else {
                false
            }
        })
        .collect()
}

/// Real municipal power accounting for Topside (`Utopia Sim 2`):
/// every Plaza streetlamp, string light, window glow, bakery oven, cafe machine,
/// radio, and fountain pump draws real kW from the town substation grid.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MunicipalGrid {
    pub substation_output_kw: f32,
    pub breaker_closed: bool,
    pub loads: BTreeMap<String, f32>,
}

impl Default for MunicipalGrid {
    fn default() -> Self {
        let mut loads = BTreeMap::new();
        loads.insert("bakery_oven".to_string(), 14.0);
        loads.insert("cafe_machine".to_string(), 8.0);
        loads.insert("fountain_pump".to_string(), 6.0);
        loads.insert("gas_pump".to_string(), 6.0);
        loads.insert("laundromat".to_string(), 10.0);
        loads.insert("pizza_oven".to_string(), 12.0);
        loads.insert("plaza_radio".to_string(), 2.0);
        loads.insert("plaza_string_lights".to_string(), 12.0);
        loads.insert("smelter_foundry".to_string(), 22.0);
        loads.insert("streetlamps".to_string(), 18.0);
        loads.insert("town_tram".to_string(), 20.0);
        loads.insert("water_pump".to_string(), 8.0);
        loads.insert("window_glow".to_string(), 24.0);
        Self {
            substation_output_kw: 200.0,
            breaker_closed: true,
            loads,
        }
    }
}

impl MunicipalGrid {
    pub fn total_draw_kw(&self) -> f32 {
        self.loads.values().copied().sum()
    }

    pub fn grid_powered(&self) -> bool {
        self.breaker_closed && self.substation_output_kw > 0.0
    }

    pub fn trip_breaker(&mut self) {
        self.breaker_closed = false;
    }

    pub fn restore_breaker(&mut self) {
        self.breaker_closed = true;
    }

    /// Physical repair of a tripped/damaged breaker requiring real scrap parts (`Deep Sim 3`).
    pub fn repair_with_parts(&mut self, scrap_used: u32) -> bool {
        if scrap_used == 0 {
            return false;
        }
        self.breaker_closed = true;
        if self.substation_output_kw < 180.0 {
            self.substation_output_kw = 180.0;
        }
        true
    }

    /// True if `device` receives its full kW draw via `share()` on the active substation supply.
    pub fn is_device_powered(&self, device: &str) -> bool {
        if !self.grid_powered() {
            return false;
        }
        let keys: Vec<&String> = self.loads.keys().collect();
        let draws: Vec<f32> = self.loads.values().copied().collect();
        let states = share(self.substation_output_kw, &draws);
        keys.iter()
            .zip(states)
            .find(|(k, _)| k.as_str() == device)
            .map_or(true, |(_, on)| on)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuel_burns_and_no_fuel_is_no_power() {
        let def = GeneratorDef { output: 10.0, burn_secs: 60.0 };
        let mut burning = Burning::default();
        assert_eq!(burning.run(&def, 2, 30.0), (0, true));
        assert_eq!(burning.run(&def, 2, 30.0), (1, true));
        assert_eq!(burning.run(&def, 0, 30.0), (0, false));
        assert_eq!(share(10.0, &[4.0, 8.0, 5.0]), vec![true, false, true]);
        assert_eq!(share(0.0, &[1.0]), vec![false]);
    }

    #[test]
    fn municipal_grid_accounts_loads_and_darkens_on_breaker_trip() {
        let mut grid = MunicipalGrid::default();
        assert!(grid.grid_powered());
        assert!(grid.total_draw_kw() >= 80.0);
        assert!(grid.is_device_powered("plaza_string_lights"));
        assert!(grid.is_device_powered("streetlamps"));
        assert!(grid.is_device_powered("cafe_machine"));

        grid.trip_breaker();
        assert!(!grid.grid_powered());
        assert!(!grid.is_device_powered("plaza_string_lights"));
        assert!(!grid.is_device_powered("streetlamps"));
        assert!(!grid.is_device_powered("plaza_radio"));

        grid.restore_breaker();
        assert!(grid.is_device_powered("plaza_string_lights"));
        grid.substation_output_kw = 20.0;
        assert!(grid.is_device_powered("bakery_oven"));
        assert!(!grid.is_device_powered("window_glow"));
    }
}
