//! Autonomous Drones, Defense Turrets & Factory Bots (`robotics.rs`).
//!
//! Pure engine-agnostic robotics layer: deployable scout drones, bunker
//! turrets, and hauling bots with battery charge, firmware tier, EMP
//! disablement, and maintenance wear.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Role of an autonomous robotic unit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BotKind {
    ScoutDrone,
    BunkerTurret,
    HaulerBot,
    MedicDrone,
}

/// One deployed robotic unit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RobotUnit {
    pub id: u64,
    pub owner: String,
    pub kind: BotKind,
    pub firmware_tier: u8,
    pub battery: f32,
    pub emp_disabled_secs: f32,
    pub active: bool,
}

/// Complete robotics fleet across all bunkers and alien security.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RoboticsFleet {
    pub next_id: u64,
    pub units: BTreeMap<u64, RobotUnit>,
}

impl RoboticsFleet {
    pub fn deploy(&mut self, owner: impl Into<String>, kind: BotKind, firmware_tier: u8) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.units.insert(
            id,
            RobotUnit {
                id,
                owner: owner.into(),
                kind,
                firmware_tier: firmware_tier.max(1),
                battery: 1.0,
                emp_disabled_secs: 0.0,
                active: true,
            },
        );
        id
    }

    pub fn apply_emp(&mut self, duration_secs: f32, shielded_owner: Option<&str>) {
        for u in self.units.values_mut() {
            if shielded_owner.is_some_and(|s| s == u.owner) {
                continue;
            }
            u.emp_disabled_secs = u.emp_disabled_secs.max(duration_secs.max(0.0));
        }
    }

    pub fn recharge(&mut self, unit_id: u64, amount: f32) -> bool {
        let Some(u) = self.units.get_mut(&unit_id) else {
            return false;
        };
        u.battery = (u.battery + amount.abs()).min(1.0);
        true
    }

    pub fn operational_count(&self, owner: &str) -> usize {
        self.units
            .values()
            .filter(|u| u.owner == owner && u.active && u.battery > 0.05 && u.emp_disabled_secs <= 0.0)
            .count()
    }

    pub fn step_day(&mut self, drain: f32) {
        for u in self.units.values_mut() {
            if !u.active {
                continue;
            }
            u.emp_disabled_secs = (u.emp_disabled_secs - 60.0).max(0.0);
            if u.emp_disabled_secs <= 0.0 {
                u.battery = (u.battery - drain.clamp(0.0, 1.0)).max(0.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn robotics_fleet_handles_emp_shielding_and_battery_drain() {
        let mut fleet = RoboticsFleet::default();
        let u1 = fleet.deploy("player", BotKind::BunkerTurret, 2);
        let _u2 = fleet.deploy("raiders", BotKind::ScoutDrone, 1);

        fleet.apply_emp(30.0, Some("player"));
        assert_eq!(fleet.operational_count("player"), 1);
        assert_eq!(fleet.operational_count("raiders"), 0);

        fleet.step_day(0.2);
        assert!(fleet.units[&u1].battery < 1.0);
        assert!(fleet.recharge(u1, 0.5));
        assert_eq!(fleet.units[&u1].battery, 1.0);
    }
}
