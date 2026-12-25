//! Procedural Resource Nodes, Weakspot Mining & Endless Auto-Quarries (`Gather 1`).
//!
//! Combines Rust weakspot node harvesting, storm-driven Tier-N mineral mutation,
//! and endless incrementally upgradeable automated quarry rigs (`quarry_tier: 1..infinity`).

use serde::{Deserialize, Serialize};

/// Mineral archetype of a surface or subterranean deposit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MineralKind {
    Stone,
    MetalOre,
    SulfurOre,
    HighQualityMetal,
    StormCrystal,
    XenoAlloy,
}

/// A harvestable ore vein or boulder in the world.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResourceNode {
    pub id: u64,
    pub mineral: MineralKind,
    pub tier: u32,
    pub remaining_units: u32,
    pub max_units: u32,
    pub weakspot_streak: u32,
}

/// Outcome of one pickaxe/jackhammer strike on a node.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MineHit {
    pub mineral: MineralKind,
    pub yielded: u32,
    pub weakspot_bonus: bool,
    pub node_depleted: bool,
    pub finish_bonus: u32,
}

impl ResourceNode {
    /// Deterministically generate a mineral node for a given seed, distance from center, and storm count.
    pub fn generate(id: u64, seed: u64, dist_m: f32, storm_shifts: u32) -> Self {
        let mut h = seed ^ id.wrapping_mul(0x9e3779b97f4a7c15);
        h = (h ^ (h >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        let roll = h % 100;
        let mineral = if storm_shifts >= 2 && roll >= 90 {
            MineralKind::XenoAlloy
        } else if storm_shifts >= 1 && roll >= 76 {
            MineralKind::StormCrystal
        } else if dist_m >= 250.0 && roll >= 60 {
            MineralKind::HighQualityMetal
        } else if roll >= 40 {
            MineralKind::SulfurOre
        } else if roll >= 20 {
            MineralKind::MetalOre
        } else {
            MineralKind::Stone
        };
        let tier = 1 + (dist_m / 180.0) as u32 + (storm_shifts / 2);
        let max_units = 20 + tier * 8;
        Self {
            id,
            mineral,
            tier,
            remaining_units: max_units,
            max_units,
            weakspot_streak: 0,
        }
    }

    /// Strike this node with a tool of `tool_tier` (`1..infinity`), optionally hitting the Rust-style weakspot!
    pub fn strike(&mut self, tool_tier: u32, hit_weakspot: bool) -> Option<MineHit> {
        if self.remaining_units == 0 {
            return None;
        }
        if hit_weakspot {
            self.weakspot_streak = self.weakspot_streak.saturating_add(1);
        } else {
            self.weakspot_streak = 0;
        }
        let streak_mult = 1.0 + (self.weakspot_streak.min(10) as f32) * 0.15;
        let tier_mult = 1.0 + (tool_tier.saturating_sub(1) as f32) * 0.25;
        let raw = ((4.0 * streak_mult * tier_mult).round() as u32).max(1);
        let yielded = raw.min(self.remaining_units);
        self.remaining_units -= yielded;
        let node_depleted = self.remaining_units == 0;
        // Rust-style juicy finish burst when you break the node completely!
        let finish_bonus = if node_depleted {
            (self.tier * 3).max(3)
        } else {
            0
        };
        Some(MineHit {
            mineral: self.mineral,
            yielded: yielded + finish_bonus,
            weakspot_bonus: hit_weakspot,
            node_depleted,
            finish_bonus,
        })
    }
}

/// An endless incrementally upgradeable automated mining quarry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AutoQuarry {
    pub id: String,
    pub mineral: MineralKind,
    pub quarry_tier: u32,
    pub fuel_units: f32,
    pub extracted_buffer: u32,
}

impl AutoQuarry {
    pub fn new(id: impl Into<String>, mineral: MineralKind) -> Self {
        Self {
            id: id.into(),
            mineral,
            quarry_tier: 1,
            fuel_units: 0.0,
            extracted_buffer: 0,
        }
    }

    /// Endless incremental quarry upgrade (+35% yield/sec per tier).
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.quarry_tier = self.quarry_tier.saturating_add(tiers);
    }

    pub fn units_per_min(&self) -> f32 {
        6.0 * (1.0 + (self.quarry_tier.saturating_sub(1) as f32) * 0.35)
    }

    /// Tick extraction for `dt_secs` if fueled or grid-powered.
    pub fn tick(&mut self, dt_secs: f32, grid_powered: bool) -> u32 {
        if !grid_powered && self.fuel_units <= 0.0 {
            return 0;
        }
        if !grid_powered {
            self.fuel_units = (self.fuel_units - dt_secs * 0.05).max(0.0);
        }
        let gained = ((self.units_per_min() / 60.0) * dt_secs).floor() as u32;
        self.extracted_buffer = self.extracted_buffer.saturating_add(gained);
        gained
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weakspot_mining_finish_bonus_and_endless_quarry_work() {
        let mut node = ResourceNode::generate(7, 42, 400.0, 3);
        let first = node.strike(1, false).unwrap();
        let weak = node.strike(1, true).unwrap();
        assert!(weak.yielded >= first.yielded);

        let mut depleted = false;
        let mut finish_bonus = 0;
        while let Some(hit) = node.strike(5, true) {
            if hit.node_depleted {
                depleted = true;
                finish_bonus = hit.finish_bonus;
                break;
            }
        }
        assert!(depleted);
        assert!(finish_bonus >= 3);

        let mut quarry = AutoQuarry::new("q-1", MineralKind::SulfurOre);
        let base_rate = quarry.units_per_min();
        quarry.upgrade_incremental(10);
        assert!(quarry.units_per_min() > base_rate * 4.0);
        let gained = quarry.tick(60.0, true);
        assert!(gained >= 25);
    }
}
