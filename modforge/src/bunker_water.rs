//! Bunker Water Purifiers, Rain Catchers & Closed-Loop Recycling (`Water 1`).
//!
//! Survival hydration infrastructure feeding both bunker residents and
//! `HydroBed` irrigation: catches rain/storm runoff, purifies contaminated
//! water when powered by `BaseCircuit`, and scales throughput endlessly via
//! incremental `filter_tier` (`1..infinity`).

use serde::{Deserialize, Serialize};

/// One bunker water purification & storage unit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WaterPurifier {
    pub id: String,
    pub filter_tier: u32,
    pub dirty_litres: f32,
    pub clean_litres: f32,
    pub capacity_litres: f32,
}

impl WaterPurifier {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            filter_tier: 1,
            dirty_litres: 0.0,
            clean_litres: 10.0,
            capacity_litres: 100.0,
        }
    }

    /// Endless incremental filter upgrade (+30% purification rate & +25% tank capacity per tier).
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        for _ in 0..tiers {
            self.filter_tier = self.filter_tier.saturating_add(1);
            self.capacity_litres = (self.capacity_litres * 1.25).round();
        }
    }

    pub fn purify_litres_per_min(&self) -> f32 {
        4.0 * (1.0 + (self.filter_tier.saturating_sub(1) as f32) * 0.30)
    }

    /// Collect rain/storm runoff into the dirty tank.
    pub fn collect_runoff(&mut self, litres: f32) {
        self.dirty_litres = (self.dirty_litres + litres.max(0.0)).min(self.capacity_litres);
    }

    /// Purify dirty water into clean water when grid power is online.
    /// Returns clean litres produced.
    pub fn tick(&mut self, dt_secs: f32, grid_powered: bool) -> f32 {
        if !grid_powered || self.dirty_litres <= 0.0 {
            return 0.0;
        }
        let room = (self.capacity_litres - self.clean_litres).max(0.0);
        let rate = (self.purify_litres_per_min() / 60.0) * dt_secs;
        let moved = rate.min(self.dirty_litres).min(room);
        self.dirty_litres -= moved;
        self.clean_litres += moved;
        moved
    }

    /// Draw clean water for drinking or hydroponics irrigation.
    pub fn draw_clean(&mut self, requested: f32) -> f32 {
        let taken = requested.max(0.0).min(self.clean_litres);
        self.clean_litres -= taken;
        taken
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_purifier_cleans_runoff_when_powered_and_scales_endlessly() {
        let mut unit = WaterPurifier::new("purifier-1");
        unit.collect_runoff(30.0);

        // Unpowered does not purify.
        assert_eq!(unit.tick(60.0, false), 0.0);

        let p1 = unit.tick(60.0, true);
        assert!((p1 - 4.0).abs() < 0.01);

        unit.upgrade_incremental(5);
        let p2 = unit.tick(60.0, true);
        assert!(p2 > p1 * 2.0);
        assert!(unit.draw_clean(10.0) == 10.0);
    }
}
