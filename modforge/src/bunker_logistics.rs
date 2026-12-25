//! Bunker Industrial Logistics, Auto-Sorters & Endless Belt Pipelines (`Logistics 1`).
//!
//! Rust Industrial / Satisfactory-lite automation inside bunkers: transfer
//! smelted ingots, harvested crops, and crafted ammo between storage vaults,
//! furnaces, and turrets with endless incremental `belt_tier` throughput scaling.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One automated transfer conduit linking a source container to a destination.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TransferPipe {
    pub id: String,
    pub from_id: String,
    pub to_id: String,
    pub filter_item: Option<String>,
    pub belt_tier: u32,
    pub enabled: bool,
    pub total_moved: u64,
}

impl TransferPipe {
    pub fn new(
        id: impl Into<String>,
        from_id: impl Into<String>,
        to_id: impl Into<String>,
        filter_item: Option<String>,
    ) -> Self {
        Self {
            id: id.into(),
            from_id: from_id.into(),
            to_id: to_id.into(),
            filter_item,
            belt_tier: 1,
            enabled: true,
            total_moved: 0,
        }
    }

    /// Endless incremental belt upgrade (+50% items/tick per tier).
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.belt_tier = self.belt_tier.saturating_add(tiers);
    }

    /// Items moved per logistics tick.
    pub fn throughput_per_tick(&self) -> u32 {
        2 + self.belt_tier.saturating_sub(1)
    }
}

/// Network of named bunker vaults/stations and automated transfer pipes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LogisticsNetwork {
    pub inventories: BTreeMap<String, BTreeMap<String, u32>>,
    pub pipes: Vec<TransferPipe>,
}

impl LogisticsNetwork {
    pub fn deposit(&mut self, node: &str, item: &str, qty: u32) {
        *self
            .inventories
            .entry(node.to_string())
            .or_default()
            .entry(item.to_string())
            .or_insert(0) += qty;
    }

    pub fn count(&self, node: &str, item: &str) -> u32 {
        self.inventories
            .get(node)
            .and_then(|inv| inv.get(item))
            .copied()
            .unwrap_or(0)
    }

    /// Execute one logistics tick across all enabled pipes when grid power is online.
    /// Returns total items transferred.
    pub fn tick(&mut self, grid_powered: bool) -> u32 {
        if !grid_powered {
            return 0;
        }
        let mut moved_total = 0;
        for pipe in &mut self.pipes {
            if !pipe.enabled {
                continue;
            }
            let cap = pipe.throughput_per_tick();
            let chosen_item = match &pipe.filter_item {
                Some(name) => Some(name.clone()),
                None => self
                    .inventories
                    .get(&pipe.from_id)
                    .and_then(|inv| inv.iter().find(|(_, q)| **q > 0).map(|(k, _)| k.clone())),
            };
            let Some(item) = chosen_item else {
                continue;
            };
            let take = {
                let Some(src) = self.inventories.get_mut(&pipe.from_id) else {
                    continue;
                };
                let Some(slot) = src.get_mut(&item) else {
                    continue;
                };
                let amt = (*slot).min(cap);
                *slot -= amt;
                amt
            };
            if take > 0 {
                *self
                    .inventories
                    .entry(pipe.to_id.clone())
                    .or_default()
                    .entry(item)
                    .or_insert(0) += take;
                pipe.total_moved = pipe.total_moved.saturating_add(u64::from(take));
                moved_total += take;
            }
        }
        moved_total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logistics_pipes_filter_move_and_scale_endlessly() {
        let mut net = LogisticsNetwork::default();
        net.deposit("furnace-1", "sulfur", 20);
        net.deposit("furnace-1", "charcoal", 10);

        let mut pipe = TransferPipe::new("p1", "furnace-1", "ammo-vault", Some("sulfur".into()));
        pipe.upgrade_incremental(4);
        net.pipes.push(pipe);

        // Unpowered grid moves nothing.
        assert_eq!(net.tick(false), 0);

        // Powered upgraded pipe moves 6 sulfur per tick, leaving charcoal untouched.
        let moved = net.tick(true);
        assert_eq!(moved, 6);
        assert_eq!(net.count("ammo-vault", "sulfur"), 6);
        assert_eq!(net.count("ammo-vault", "charcoal"), 0);
        assert_eq!(net.count("furnace-1", "sulfur"), 14);
    }
}
