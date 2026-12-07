//! Craftable Metal Detector, Buried Stash Pinpointer & Relic Scanner (`Detector 1`).
//!
//! Sweeps surface soil and ruins for buried pre-storm caches, hidden switches
//! (`Secrets 1`), and rare storm relics, emitting proximity ping frequency
//! (`ping_hz`) and scaling detection depth & radius endlessly via `coil_tier`.

use serde::{Deserialize, Serialize};

/// Craftable handheld metal/relic detector.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MetalDetector {
    pub coil_tier: u32,
    pub caches_unearthed: u64,
}

impl Default for MetalDetector {
    fn default() -> Self {
        Self {
            coil_tier: 1,
            caches_unearthed: 0,
        }
    }
}

/// Ping output for audio/HUD feedback (`ping_hz` rises as you get closer!).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DetectorPing {
    pub strength: f32,
    pub ping_hz: f32,
    pub diggable_now: bool,
}

impl MetalDetector {
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.coil_tier = self.coil_tier.saturating_add(tiers);
    }

    pub fn scan_radius_m(&self) -> f32 {
        14.0 * (1.0 + (self.coil_tier.saturating_sub(1) as f32) * 0.22)
    }

    /// Sweep against a buried cache `distance_m` away.
    pub fn sweep(&self, distance_m: f32) -> Option<DetectorPing> {
        let max_r = self.scan_radius_m();
        if distance_m > max_r {
            return None;
        }
        let strength = (1.0 - (distance_m / max_r)).clamp(0.05, 1.0);
        let ping_hz = 380.0 + strength * 760.0;
        Some(DetectorPing {
            strength,
            ping_hz,
            diggable_now: distance_m <= 1.8,
        })
    }

    pub fn record_dig(&mut self) {
        self.caches_unearthed = self.caches_unearthed.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metal_detector_raises_pitch_near_caches_and_scales_radius_endlessly() {
        let mut det = MetalDetector::default();
        assert!(det.sweep(22.0).is_none());

        let far = det.sweep(10.0).unwrap();
        let near = det.sweep(1.2).unwrap();
        assert!(near.ping_hz > far.ping_hz + 300.0);
        assert!(near.diggable_now);
        assert!(!far.diggable_now);

        det.upgrade_incremental(5);
        assert!(det.sweep(22.0).is_some());
    }
}
