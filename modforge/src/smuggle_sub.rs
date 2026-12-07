//! Waterways, Barges, Dive Salvage & Sea-Lab Raids (`smuggle_sub.rs`).
//!
//! Pure engine-agnostic maritime layer supporting harbors, oil rigs,
//! underwater labs, cargo ships, and smuggling vessels with fuel, hull
//! integrity, and storm sea-state risk.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Type of maritime vessel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VesselKind {
    Skiff,
    CargoBarge,
    MiniSub,
    PatrolBoat,
}

/// One registered watercraft or submersible.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vessel {
    pub id: u64,
    pub name: String,
    pub owner: String,
    pub kind: VesselKind,
    pub fuel: f32,
    pub hull: f32,
    pub cargo_capacity: u32,
    pub submerged: bool,
}

/// Complete maritime & underwater operations registry.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MaritimeBoard {
    pub next_id: u64,
    pub vessels: BTreeMap<u64, Vessel>,
}

impl MaritimeBoard {
    pub fn launch_vessel(
        &mut self,
        name: impl Into<String>,
        owner: impl Into<String>,
        kind: VesselKind,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        let cap = match kind {
            VesselKind::Skiff => 15,
            VesselKind::CargoBarge => 120,
            VesselKind::MiniSub => 25,
            VesselKind::PatrolBoat => 30,
        };
        self.vessels.insert(
            id,
            Vessel {
                id,
                name: name.into(),
                owner: owner.into(),
                kind,
                fuel: 1.0,
                hull: 1.0,
                cargo_capacity: cap,
                submerged: false,
            },
        );
        id
    }

    pub fn set_submerged(&mut self, id: u64, sub: bool) -> bool {
        let Some(v) = self.vessels.get_mut(&id) else {
            return false;
        };
        if v.kind != VesselKind::MiniSub {
            return false;
        }
        v.submerged = sub;
        true
    }

    /// Navigate `distance_km` under `sea_roughness` (0.0..=1.0). Submerged subs ignore surface roughness!
    pub fn voyage(&mut self, id: u64, distance_km: f32, sea_roughness: f32) -> bool {
        let Some(v) = self.vessels.get_mut(&id) else {
            return false;
        };
        let burn = (distance_km.max(0.0) * 0.05).min(1.0);
        if v.fuel < burn || v.hull <= 0.0 {
            return false;
        }
        v.fuel -= burn;
        if !v.submerged {
            v.hull = (v.hull - sea_roughness.clamp(0.0, 1.0) * 0.25).max(0.0);
        }
        v.hull > 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn submerged_minisubs_bypass_storm_seas_while_surface_boats_take_hull_wear() {
        let mut sea = MaritimeBoard::default();
        let sub = sea.launch_vessel("Nautilus", "player", VesselKind::MiniSub);
        let boat = sea.launch_vessel("Rust Skiff", "raider", VesselKind::Skiff);

        assert!(sea.set_submerged(sub, true));
        assert!(!sea.set_submerged(boat, true));

        assert!(sea.voyage(sub, 5.0, 1.0));
        assert!(sea.voyage(boat, 5.0, 1.0));
        assert!((sea.vessels[&sub].hull - 1.0).abs() < 1e-5);
        assert!(sea.vessels[&boat].hull < 1.0);
    }
}
