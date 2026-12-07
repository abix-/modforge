//! Sekiro / Smash-Bros Posture-Break, Guard-Crush & Execution Finishers (`Finisher 1`).
//!
//! Tracks enemy posture/stagger buildup from melee combos, Perfect Parries,
//! and heavy hits. Breaking posture opens a vulnerable execution window with
//! massive Smash-Bros launch knockback, Style Meter bonus, and guaranteed
//! bonus loot scaling endlessly with `weapon_tier`.

use serde::{Deserialize, Serialize};

/// Per-target posture/stagger state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PostureState {
    pub current: f32,
    pub max: f32,
    pub staggered_secs: f32,
}

impl PostureState {
    pub fn new(max: f32) -> Self {
        Self {
            current: 0.0,
            max: max.max(10.0),
            staggered_secs: 0.0,
        }
    }

    pub fn is_staggered(&self) -> bool {
        self.staggered_secs > 0.0
    }

    /// Apply posture pressure (e.g. from a Perfect Parry or heavy combo hit).
    /// Returns `true` if this hit just triggered a posture break!
    pub fn apply_pressure(&mut self, amount: f32) -> bool {
        if self.is_staggered() {
            return false;
        }
        self.current = (self.current + amount.max(0.0)).min(self.max);
        if self.current >= self.max {
            self.current = 0.0;
            self.staggered_secs = 2.0;
            true
        } else {
            false
        }
    }

    /// Decay posture slowly while not staggered, or tick down stagger window.
    pub fn tick(&mut self, dt_secs: f32) {
        if self.staggered_secs > 0.0 {
            self.staggered_secs = (self.staggered_secs - dt_secs).max(0.0);
        } else {
            self.current = (self.current - dt_secs * 8.0).max(0.0);
        }
    }
}

/// Resolution of executing a staggered target.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FinisherResult {
    pub damage: f32,
    pub smash_launch: f32,
    pub style_points: f32,
    pub camera_trauma: f32,
}

/// Execute a staggered target with a weapon of `base_damage` and endless `weapon_tier`.
pub fn execute_finisher(posture: &mut PostureState, base_damage: f32, weapon_tier: u32) -> Option<FinisherResult> {
    if !posture.is_staggered() {
        return None;
    }
    posture.staggered_secs = 0.0;
    let tier_mult = 1.0 + (weapon_tier.saturating_sub(1) as f32) * 0.15;
    Some(FinisherResult {
        damage: base_damage * 2.8 * tier_mult,
        smash_launch: 3.4 * (1.0 + (weapon_tier.saturating_sub(1) as f32) * 0.05),
        style_points: 65.0,
        camera_trauma: 0.78,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn posture_break_opens_sekiro_finisher_and_scales_endlessly() {
        let mut p = PostureState::new(100.0);
        assert!(!p.apply_pressure(60.0));
        assert!(execute_finisher(&mut p, 30.0, 1).is_none());

        assert!(p.apply_pressure(45.0));
        assert!(p.is_staggered());

        let fin = execute_finisher(&mut p, 30.0, 5).expect("staggered target should be executable");
        assert!(fin.damage > 130.0);
        assert!(fin.smash_launch > 3.5);
        assert!(!p.is_staggered());
    }
}
