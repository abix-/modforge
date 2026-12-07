//! Procedural Cartography Table, Map Sharing & Treasure-Map Crafting (`MapTable 1`).
//!
//! Chart discovered monuments, boarded Tier-6 houses, and hidden secrets onto
//! physical maps you can share with bunker allies or sell at your VendingKiosk,
//! scaling fog-of-war reveal radius and treasure-map bonus loot endlessly via
//! `atlas_tier` (`1..infinity`).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// Cartography table state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CartographyTable {
    pub atlas_tier: u32,
    pub charted_sites: BTreeSet<String>,
    pub maps_drafted: u64,
}

impl Default for CartographyTable {
    fn default() -> Self {
        Self {
            atlas_tier: 1,
            charted_sites: BTreeSet::new(),
            maps_drafted: 0,
        }
    }
}

/// A drafted physical map item that can be traded or handed to allies.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DraftedMap {
    pub title: String,
    pub sites_revealed: usize,
    pub market_value: u32,
    pub loot_find_bonus: f32,
}

impl CartographyTable {
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.atlas_tier = self.atlas_tier.saturating_add(tiers);
    }

    pub fn reveal_radius_m(&self) -> f32 {
        90.0 * (1.0 + (self.atlas_tier.saturating_sub(1) as f32) * 0.25)
    }

    pub fn chart_site(&mut self, site_name: impl Into<String>) -> bool {
        self.charted_sites.insert(site_name.into())
    }

    /// Draft a physical map containing all currently charted sites.
    pub fn draft_map(&mut self, region_title: &str) -> Option<DraftedMap> {
        if self.charted_sites.is_empty() {
            return None;
        }
        self.maps_drafted = self.maps_drafted.saturating_add(1);
        let n = self.charted_sites.len();
        let mult = 1.0 + (self.atlas_tier.saturating_sub(1) as f32) * 0.15;
        Some(DraftedMap {
            title: format!("{region_title} Atlas T{}", self.atlas_tier),
            sites_revealed: n,
            market_value: ((n as f32) * 25.0 * mult).round() as u32,
            loot_find_bonus: 0.05 * (self.atlas_tier as f32),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cartography_table_charts_sites_drafts_maps_and_scales_endlessly() {
        let mut ct = CartographyTable::default();
        assert!(ct.draft_map("Town").is_none());
        ct.chart_site("Launch Site");
        ct.chart_site("Hidden Laundry");
        ct.chart_site("Airfield");

        let m1 = ct.draft_map("North Sector").unwrap();
        assert_eq!(m1.sites_revealed, 3);

        ct.upgrade_incremental(5);
        let m2 = ct.draft_map("North Sector").unwrap();
        assert!(m2.market_value > m1.market_value);
        assert!(m2.loot_find_bonus > m1.loot_find_bonus);
        assert!(ct.reveal_radius_m() > 190.0);
    }
}
