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

/// Data-driven municipal grid load definition loaded from `content/municipal_grid.yaml` (`DataDriven-1`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MunicipalGridDef {
    pub substation_output_kw: f32,
    pub loads: BTreeMap<String, f32>,
}

/// Municipal utility channels owned by `MunicipalGrid` (`Auth-2`: single source of truth).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UtilityKind {
    Power,
    Water,
    Cell,
}

fn default_true() -> bool {
    true
}

/// Real municipal power & utility accounting for Topside (`Utopia Sim 2`, `Auth-2`):
/// every Plaza streetlamp, string light, window glow, bakery oven, cafe machine,
/// radio, fountain pump, water main, and cell tower reads from this ONE authority.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MunicipalGrid {
    pub substation_output_kw: f32,
    pub breaker_closed: bool,
    #[serde(default = "default_true")]
    pub water_online: bool,
    #[serde(default = "default_true")]
    pub cell_online: bool,
    pub loads: BTreeMap<String, f32>,
    /// Rebuilt from saved switches and receiver settings before simulation.
    /// A device without a switch is a single standing load.
    #[serde(skip)]
    switched: BTreeMap<String, u32>,
    /// Derived from installed equipment, never added to the mains rating.
    #[serde(skip)]
    standby_kw: f32,
    #[serde(skip)]
    backup_announced: bool,
}

impl Default for MunicipalGrid {
    fn default() -> Self {
        let mut loads = BTreeMap::new();
        loads.insert("bakery_oven".to_string(), 14.0);
        loads.insert("basement_breaker_purifier".to_string(), 0.6);
        loads.insert("cafe_machine".to_string(), 8.0);
        loads.insert("fountain_pump".to_string(), 6.0);
        loads.insert("gas_pump".to_string(), 6.0);
        loads.insert("laundromat".to_string(), 10.0);
        loads.insert("pizza_oven".to_string(), 12.0);
        loads.insert("plaza_radio".to_string(), 2.0);
        loads.insert("cafe_speaker".to_string(), 0.1);
        loads.insert("tavern_jukebox".to_string(), 0.2);
        loads.insert("kitchen_radio".to_string(), 0.02);
        loads.insert("house_radio".to_string(), 0.02);
        loads.insert("house_tv".to_string(), 0.1);
        loads.insert("plaza_string_lights".to_string(), 12.0);
        loads.insert("smelter_foundry".to_string(), 22.0);
        loads.insert("streetlamps".to_string(), 18.0);
        loads.insert("town_tram".to_string(), 20.0);
        loads.insert("water_pump".to_string(), 8.0);
        loads.insert("window_glow".to_string(), 24.0);
        Self {
            substation_output_kw: 200.0,
            breaker_closed: true,
            water_online: true,
            cell_online: true,
            loads,
            switched: BTreeMap::new(),
            standby_kw: 0.0,
            backup_announced: false,
        }
    }
}

impl MunicipalGrid {
    /// Construct a `MunicipalGrid` from YAML-loaded `MunicipalGridDef` (`DataDriven-1`).
    pub fn from_def(def: &MunicipalGridDef) -> Self {
        Self {
            substation_output_kw: def.substation_output_kw,
            breaker_closed: true,
            water_online: true,
            cell_online: true,
            loads: def.loads.clone(),
            switched: BTreeMap::new(),
            standby_kw: 0.0,
            backup_announced: false,
        }
    }

    /// Canonical read for whether a municipal utility channel is currently online (`Auth-2`).
    pub fn is_utility_online(&self, kind: UtilityKind) -> bool {
        match kind {
            UtilityKind::Power => self.grid_powered(),
            UtilityKind::Water => self.water_online,
            UtilityKind::Cell => self.cell_online,
        }
    }

    /// Canonical write for sabotaging or restoring any municipal utility channel (`Auth-2`).
    pub fn set_utility_online(&mut self, kind: UtilityKind, online: bool) {
        match kind {
            UtilityKind::Power => {
                if online {
                    self.restore_breaker();
                } else {
                    self.trip_breaker();
                }
            }
            UtilityKind::Water => self.water_online = online,
            UtilityKind::Cell => self.cell_online = online,
        }
    }

    pub fn total_draw_kw(&self) -> f32 {
        self.loads
            .iter()
            .map(|(key, kw)| kw * self.units(key) as f32)
            .sum()
    }

    pub fn tracks_switch(&self, key: &str) -> bool {
        self.switched.contains_key(key)
    }

    pub fn units(&self, key: &str) -> u32 {
        self.switched.get(key).copied().unwrap_or(1)
    }

    pub fn set_units(&mut self, key: &str, count: u32) {
        if let Some(value) = self.switched.get_mut(key) {
            *value = count;
        } else {
            self.switched.insert(key.to_owned(), count);
        }
    }

    pub fn grid_powered(&self) -> bool {
        self.breaker_closed && self.substation_output_kw > 0.0
    }

    /// A tripped feeder stays repairable while individual loads run on reserve.
    pub fn available_kw(&self) -> f32 {
        if self.grid_powered() {
            self.substation_output_kw
        } else {
            self.standby_kw
        }
    }

    pub fn standby_kw(&self) -> f32 {
        self.standby_kw
    }

    pub(crate) fn set_standby(&mut self, kw: f32, loading: bool) {
        self.standby_kw = kw;
        if kw == 0.0 || self.grid_powered() {
            self.backup_announced = false;
        } else if loading {
            self.backup_announced = true;
        }
    }

    pub(crate) fn take_backup_start(&mut self) -> bool {
        if self.grid_powered() || self.standby_kw == 0.0 || self.backup_announced {
            return false;
        }
        self.backup_announced = true;
        true
    }

    pub fn trip_breaker(&mut self) {
        self.breaker_closed = false;
    }

    pub fn restore_breaker(&mut self) {
        self.backup_announced = false;
        self.breaker_closed = true;
    }

    /// Physical repair of a tripped/damaged breaker requiring real scrap parts (`Deep Sim 3`).
    pub fn repair_with_parts(&mut self, scrap_used: u32) -> bool {
        if scrap_used == 0 {
            return false;
        }
        self.restore_breaker();
        if self.substation_output_kw < 180.0 {
            self.substation_output_kw = 180.0;
        }
        true
    }

    /// True if `device` receives its full kW draw via conserved supply order (0 heap allocs).
    pub fn is_device_powered(&self, device: &str) -> bool {
        self.can_supply(device, self.units(device))
    }

    /// Preview a switch using the same allocation order as live consumers.
    /// A circuit with multiple appliances must support the entire group.
    pub fn can_supply(&self, device: &str, units: u32) -> bool {
        self.can_supply_from(device, units, self.available_kw())
    }

    /// Compare a prospective installation with the same loads and priority.
    pub fn can_supply_from(&self, device: &str, units: u32, mut left: f32) -> bool {
        if units == 0 || !left.is_finite() || left <= 0.0 {
            return false;
        }
        for (key, &rating) in &self.loads {
            let target = key == device;
            let count = if target { units } else { self.units(key) };
            let draw = rating * count as f32;
            let ok = draw.is_finite() && draw > 0.0 && draw <= left;
            if target {
                return ok;
            }
            if ok {
                left -= draw;
            }
        }
        false
    }

    /// True if adding `added_kw` of standby supply enables at least one real
    /// installed or queued load that would otherwise go dark during an outage.
    pub fn needs_standby<'a>(
        &self,
        added_kw: f32,
        targets: impl IntoIterator<Item = &'a str>,
    ) -> bool {
        if !added_kw.is_finite() || added_kw <= 0.0 {
            return false;
        }
        let before = self.standby_kw;
        let after = (before + added_kw).min(f32::MAX);
        targets.into_iter().any(|device| {
            let units = self.units(device);
            units > 0
                && !self.can_supply_from(device, units, before)
                && self.can_supply_from(device, units, after)
        })
    }

    /// Project this municipal grid onto the unified `kernels::FlowNetwork` graph primitive (`Cohesion-1`).
    pub fn to_flow_network(&self) -> crate::kernels::FlowNetwork {
        let mut net = crate::kernels::FlowNetwork::default();
        net.set_supply(
            "substation",
            if self.grid_powered() {
                self.substation_output_kw
            } else {
                0.0
            },
        );
        if !self.grid_powered() && self.standby_kw > 0.0 {
            net.set_supply("standby", self.standby_kw);
        }
        net.connect("substation", "main_breaker");
        net.set_switch("main_breaker", !self.breaker_closed);
        for (device, &kw) in &self.loads {
            if self.units(device) == 0 {
                continue;
            }
            net.set_demand(device.clone(), kw * self.units(device) as f32);
            net.connect("main_breaker", device.clone());
            if !self.grid_powered() && self.standby_kw > 0.0 {
                net.connect("standby", device.clone());
            }
        }
        net
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuel_burns_and_no_fuel_is_no_power() {
        let def = GeneratorDef {
            output: 10.0,
            burn_secs: 60.0,
        };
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

    #[test]
    fn municipal_grid_is_single_authority_for_power_water_and_cell() {
        let mut grid = MunicipalGrid::default();
        assert!(grid.is_utility_online(UtilityKind::Power));
        assert!(grid.is_utility_online(UtilityKind::Water));
        assert!(grid.is_utility_online(UtilityKind::Cell));

        grid.set_utility_online(UtilityKind::Power, false);
        assert!(!grid.is_utility_online(UtilityKind::Power));
        assert!(!grid.is_device_powered("bakery_oven"));
        grid.set_utility_online(UtilityKind::Water, false);
        grid.set_utility_online(UtilityKind::Cell, false);
        assert!(!grid.is_utility_online(UtilityKind::Water));
        assert!(!grid.is_utility_online(UtilityKind::Cell));

        grid.set_utility_online(UtilityKind::Power, true);
        grid.set_utility_online(UtilityKind::Water, true);
        grid.set_utility_online(UtilityKind::Cell, true);
        assert!(grid.is_device_powered("bakery_oven"));
        assert!(grid.is_utility_online(UtilityKind::Water));
        assert!(grid.is_utility_online(UtilityKind::Cell));
    }
}
