//! Generative home interior quality & comfort engine (`home_interiors.rs`).
//!
//! Scales furniture quality, thermal insulation, appliance efficiency, and
//! sleep/morale recovery across house tiers (`1..infinity`).

use serde::{Deserialize, Serialize};

/// Computed interior quality for a residential home of any tier (`1..infinity`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct InteriorProfile {
    pub tier: u32,
    pub insulation: f32,
    pub comfort_score: f32,
    pub rest_recovery_mult: f32,
    pub appliance_efficiency: f32,
}

/// Deterministically synthesize an interior profile for a house tier `1..infinity`.
pub fn profile_for_tier(tier: u32, seed: u64) -> InteriorProfile {
    let t = tier.max(1);
    let jitter = ((seed % 11) as f32 - 5.0) * 0.01;
    let tf = (t - 1) as f32;
    InteriorProfile {
        tier: t,
        insulation: (0.45 + tf * 0.10 + jitter).clamp(0.35, 0.98),
        comfort_score: 20.0 + tf * 18.5 + jitter * 100.0,
        rest_recovery_mult: 1.0 + tf * 0.16,
        appliance_efficiency: 1.0 + tf * 0.12,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn higher_tier_homes_scale_comfort_and_rest_recovery_endlessly() {
        let low = profile_for_tier(1, 7);
        let high = profile_for_tier(8, 7);
        assert!(high.comfort_score > low.comfort_score);
        assert!(high.rest_recovery_mult > low.rest_recovery_mult);
    }
}
