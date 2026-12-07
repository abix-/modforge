//! Craftable Bunker Weather Radar & Storm Forecast Dish (`Forecast 1`).
//!
//! Powered rooftop barometer/radar that extends storm warning lead-time,
//! passively decodes unknown incoming storm signatures (`Storm Gen 2`), and
//! pinpoints storm-born rare crystal/drone drops, scaling endlessly via
//! `radar_tier` (`1..infinity`).

use serde::{Deserialize, Serialize};

/// Powered bunker storm forecast radar.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StormRadar {
    pub id: String,
    pub radar_tier: u32,
    pub decode_progress: f32,
    pub storms_decoded: u32,
}

impl StormRadar {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            radar_tier: 1,
            decode_progress: 0.0,
            storms_decoded: 0,
        }
    }

    /// Endless incremental radar upgrade (+25% decode speed & +15s warning lead-time per tier).
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.radar_tier = self.radar_tier.saturating_add(tiers);
    }

    /// Extra advance warning seconds before a storm hits.
    pub fn extra_warning_secs(&self) -> f32 {
        15.0 * (self.radar_tier as f32)
    }

    /// Crystal/drone drop scan range in metres.
    pub fn drop_scan_range_m(&self) -> f32 {
        180.0 * (1.0 + (self.radar_tier.saturating_sub(1) as f32) * 0.30)
    }

    /// Advance passive storm signature decoding while powered; returns `true` when decoded!
    pub fn tick_decode(&mut self, dt_secs: f32, grid_powered: bool) -> bool {
        if !grid_powered {
            return false;
        }
        let speed = 1.0 + (self.radar_tier.saturating_sub(1) as f32) * 0.25;
        self.decode_progress += (dt_secs / 60.0) * speed;
        if self.decode_progress >= 1.0 {
            self.decode_progress = 0.0;
            self.storms_decoded = self.storms_decoded.saturating_add(1);
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storm_radar_decodes_when_powered_and_scales_warning_endlessly() {
        let mut radar = StormRadar::new("radar-1");
        assert!(!radar.tick_decode(60.0, false));
        assert!(radar.tick_decode(60.0, true));
        assert_eq!(radar.storms_decoded, 1);

        radar.upgrade_incremental(4);
        assert!(radar.extra_warning_secs() >= 75.0);
        assert!(radar.drop_scan_range_m() > 380.0);
        assert!(radar.tick_decode(30.0, true));
    }
}
