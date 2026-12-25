//! GTA-Style Vehicle Ownership, Hotwiring, Trunk Cargo & Chop Shops
//! (Mega-Batch #3, topside-goal North Star).
//!
//! One DRY vehicle ledger shared by human cars/trucks/bikes, bunker rigs, and
//! alien transports: any actor (player or criminal NPC) can own, lock, load
//! trunk cargo, hotwire/steal (triggering society law if alarmed/witnessed),
//! or strip a stolen vehicle at a chop shop via `FenceNetwork`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::economy::FenceNetwork;
use crate::faction::{FactionWorld, LawKind};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VehicleRecord {
    pub id: u64,
    pub model: String,
    pub society: String,
    pub owner_faction: Option<String>,
    pub lock_level: u32,
    pub alarmed: bool,
    pub fuel: f32,
    pub condition: f32,
    pub stolen: bool,
    pub value_credits: u32,
    pub trunk: BTreeMap<String, u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct VehicleFleet {
    pub next_id: u64,
    pub vehicles: BTreeMap<u64, VehicleRecord>,
}

impl VehicleFleet {
    pub fn register(
        &mut self,
        model: &str,
        society: &str,
        owner: Option<&str>,
        lock_level: u32,
        value: u32,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.vehicles.insert(
            id,
            VehicleRecord {
                id,
                model: model.to_string(),
                society: society.to_string(),
                owner_faction: owner.map(str::to_string),
                lock_level,
                alarmed: lock_level >= 2,
                fuel: 100.0,
                condition: 100.0,
                stolen: false,
                value_credits: value,
                trunk: BTreeMap::new(),
            },
        );
        id
    }

    pub fn load_trunk(&mut self, vehicle_id: u64, item: &str, qty: u32) -> bool {
        let Some(v) = self.vehicles.get_mut(&vehicle_id) else {
            return false;
        };
        *v.trunk.entry(item.to_string()).or_default() += qty;
        true
    }

    /// Hotwire / steal a vehicle; triggers `NoTheft` enforcement if alarmed or witnessed.
    pub fn hotwire(
        &mut self,
        vehicle_id: u64,
        thief_faction: &str,
        skill: u32,
        witnessed: bool,
        factions: &mut FactionWorld,
    ) -> bool {
        let Some(v) = self.vehicles.get_mut(&vehicle_id) else {
            return false;
        };
        if v.alarmed || witnessed {
            let _ = factions.enforce_law_for_victim(
                &v.society,
                thief_faction,
                "human",
                v.owner_faction.as_deref(),
                LawKind::NoTheft,
            );
        }
        if skill < v.lock_level {
            return false;
        }
        v.owner_faction = Some(thief_faction.to_string());
        v.stolen = true;
        true
    }

    /// Strip a vehicle at an underground chop shop for laundered credits + scrap.
    pub fn chop_shop(
        &mut self,
        vehicle_id: u64,
        fence: &mut FenceNetwork,
        contraband_outlawed: bool,
    ) -> Option<(u32, u32)> {
        let v = self.vehicles.remove(&vehicle_id)?;
        let payout = fence.fence_goods(v.value_credits, contraband_outlawed);
        let scrap = (v.condition / 10.0).round() as u32;
        Some((payout, scrap))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gta_hotwire_trunk_cargo_and_chop_shop_work_dry() {
        let mut fleet = VehicleFleet::default();
        let mut fw = FactionWorld::default();
        let mut fence = FenceNetwork::default();
        let car = fleet.register("mustang", "town", Some("settlers"), 2, 600);
        assert!(fleet.load_trunk(car, "ammo", 20));
        assert!(
            !fleet.hotwire(car, "player", 1, true, &mut fw),
            "skill too low"
        );
        assert!(
            fleet.hotwire(car, "player", 2, true, &mut fw),
            "hotwire succeeds"
        );
        assert!(fleet.vehicles[&car].stolen);
        assert!(
            !fw.crimes.is_empty(),
            "alarmed/witnessed car theft triggers law"
        );
        let (paid, scrap) = fleet.chop_shop(car, &mut fence, false).unwrap();
        assert!(paid > 0 && scrap == 10);
    }
}
