//! Rust-Style Monument & Bunker Recycler with Endless Yield Efficiency (`Recycle 1`).
//!
//! Feeds any scavenged junk, broken gear, or alien salvage into a powered
//! recycler to recover scrap, metal fragments, HQM, cloth, and tech components,
//! scaling recovery efficiency endlessly via `recycler_tier` (`1..infinity`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One recyclable item's base yield breakdown.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SalvageYield {
    pub scrap: u32,
    pub metal_frags: u32,
    pub hqm: u32,
    pub tech_trash: u32,
}

/// Powered bunker or monument recycler.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecyclerUnit {
    pub id: String,
    pub recycler_tier: u32,
    pub total_items_recycled: u64,
    pub output_tray: BTreeMap<String, u32>,
}

impl RecyclerUnit {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            recycler_tier: 1,
            total_items_recycled: 0,
            output_tray: BTreeMap::new(),
        }
    }

    /// Endless incremental efficiency upgrade (+12% material recovery per tier).
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.recycler_tier = self.recycler_tier.saturating_add(tiers);
    }

    pub fn efficiency_mult(&self) -> f32 {
        1.0 + (self.recycler_tier.saturating_sub(1) as f32) * 0.12
    }

    /// Recycle `qty` units of an item with `base` yield when grid-powered.
    pub fn recycle(&mut self, grid_powered: bool, qty: u32, base: &SalvageYield) -> Option<SalvageYield> {
        if !grid_powered || qty == 0 {
            return None;
        }
        let mult = self.efficiency_mult() * (qty as f32);
        let out = SalvageYield {
            scrap: (base.scrap as f32 * mult).round() as u32,
            metal_frags: (base.metal_frags as f32 * mult).round() as u32,
            hqm: (base.hqm as f32 * mult).round() as u32,
            tech_trash: (base.tech_trash as f32 * mult).round() as u32,
        };
        if out.scrap > 0 {
            *self.output_tray.entry("scrap".into()).or_insert(0) += out.scrap;
        }
        if out.metal_frags > 0 {
            *self.output_tray.entry("metal_frags".into()).or_insert(0) += out.metal_frags;
        }
        if out.hqm > 0 {
            *self.output_tray.entry("hqm".into()).or_insert(0) += out.hqm;
        }
        if out.tech_trash > 0 {
            *self.output_tray.entry("tech_trash".into()).or_insert(0) += out.tech_trash;
        }
        self.total_items_recycled = self.total_items_recycled.saturating_add(u64::from(qty));
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recycler_requires_power_and_scales_material_recovery_endlessly() {
        let mut rec = RecyclerUnit::new("rec-1");
        let base = SalvageYield {
            scrap: 10,
            metal_frags: 25,
            hqm: 2,
            tech_trash: 1,
        };
        assert!(rec.recycle(false, 1, &base).is_none());

        let r1 = rec.recycle(true, 2, &base).unwrap();
        assert_eq!(r1.scrap, 20);
        assert_eq!(r1.hqm, 4);

        rec.upgrade_incremental(10);
        let r2 = rec.recycle(true, 2, &base).unwrap();
        assert!(r2.scrap > r1.scrap * 2);
        assert!(rec.output_tray["scrap"] >= r1.scrap + r2.scrap);
    }
}
