//! Deep Strata, Ore Veins, Tunnel Collapse & Gas Pockets (`mining_sim.rs`).
//!
//! Pure engine-agnostic subsurface geology layer: digging deeper bunker levels
//! encounters harder rock strata, richer ore/alien-crystal veins, toxic gas
//! pockets, and tunnel collapse risk unless shored with supports.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Geological stratum at a given bunker depth.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StratumKind {
    Topsoil,
    Limestone,
    SulfurShale,
    DeepBasalt,
    AlienCrystalMantle,
}

/// One excavated mining shaft / vein node.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MineShaft {
    pub id: u64,
    pub owner: String,
    pub depth: u32,
    pub stratum: StratumKind,
    pub ore_remaining: u32,
    pub shoring: f32,
    pub gas_hazard: f32,
    pub collapsed: bool,
}

/// Outcome of one mining shift.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MineOutcome {
    Extracted { resource: String, qty: u32 },
    GasPocketHit,
    Collapsed,
    Depleted,
}

/// Complete subsurface mining registry.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SubsurfaceMap {
    pub next_id: u64,
    pub shafts: BTreeMap<u64, MineShaft>,
}

impl SubsurfaceMap {
    pub fn stratum_for_depth(depth: u32) -> StratumKind {
        match depth {
            0..=1 => StratumKind::Topsoil,
            2..=3 => StratumKind::Limestone,
            4..=6 => StratumKind::SulfurShale,
            7..=10 => StratumKind::DeepBasalt,
            _ => StratumKind::AlienCrystalMantle,
        }
    }

    pub fn resource_for_stratum(s: &StratumKind) -> &'static str {
        match s {
            StratumKind::Topsoil => "clay",
            StratumKind::Limestone => "stone",
            StratumKind::SulfurShale => "sulfur_ore",
            StratumKind::DeepBasalt => "high_quality_ore",
            StratumKind::AlienCrystalMantle => "broadcast_crystal",
        }
    }

    pub fn open_shaft(&mut self, owner: impl Into<String>, depth: u32, shoring: f32) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        let stratum = Self::stratum_for_depth(depth);
        self.shafts.insert(
            id,
            MineShaft {
                id,
                owner: owner.into(),
                depth,
                stratum,
                ore_remaining: 40 + depth * 15,
                shoring: shoring.clamp(0.0, 1.0),
                gas_hazard: (depth as f32 * 0.08).clamp(0.0, 0.9),
                collapsed: false,
            },
        );
        id
    }

    pub fn reinforce_shoring(&mut self, shaft_id: u64, amount: f32) -> bool {
        let Some(s) = self.shafts.get_mut(&shaft_id) else {
            return false;
        };
        if s.collapsed {
            return false;
        }
        s.shoring = (s.shoring + amount.abs()).min(1.0);
        true
    }

    pub fn extract(&mut self, shaft_id: u64, has_ventilation: bool) -> MineOutcome {
        let Some(s) = self.shafts.get_mut(&shaft_id) else {
            return MineOutcome::Depleted;
        };
        if s.collapsed {
            return MineOutcome::Collapsed;
        }
        if s.ore_remaining == 0 {
            return MineOutcome::Depleted;
        }
        let collapse_risk = (s.depth as f32 * 0.1).min(0.9);
        if s.shoring < collapse_risk * 0.5 {
            s.collapsed = true;
            return MineOutcome::Collapsed;
        }
        if !has_ventilation && s.gas_hazard >= 0.5 {
            return MineOutcome::GasPocketHit;
        }
        let qty = (5 + s.depth).min(s.ore_remaining);
        s.ore_remaining -= qty;
        s.shoring = (s.shoring - 0.05).max(0.0);
        MineOutcome::Extracted {
            resource: Self::resource_for_stratum(&s.stratum).to_string(),
            qty,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deep_mining_requires_shoring_and_ventilation_for_crystal_strata() {
        let mut map = SubsurfaceMap::default();
        let unsafe_shaft = map.open_shaft("raider", 12, 0.1);
        assert_eq!(map.extract(unsafe_shaft, true), MineOutcome::Collapsed);

        let deep_shaft = map.open_shaft("player", 12, 0.9);
        assert_eq!(map.extract(deep_shaft, false), MineOutcome::GasPocketHit);
        assert_eq!(
            map.extract(deep_shaft, true),
            MineOutcome::Extracted {
                resource: "broadcast_crystal".to_string(),
                qty: 17
            }
        );
    }
}
