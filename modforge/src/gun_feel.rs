//! Crisp Gunplay Feel: Active Reload, Spread Bloom & Headshot Feedback (`gun_feel.rs`).
//!
//! Pure engine-agnostic gunplay-feel layer (FUN 6):
//! - **Easy to play:** Automatic reload completes reliably; first shots are accurate.
//! - **Hard to master:** Active Reload sweetspot (`0.55..=0.78`) instantly finishes
//!   reloading and loads `+25%` hot rounds; tap-firing keeps spread tight while
//!   full-auto blooms; headshots emit crisp dopamine chimes and camera kick.

use serde::{Deserialize, Serialize};

/// Outcome of tapping reload during an active reload cycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActiveReloadResult {
    PerfectHotRounds,
    JammedDelay,
    NotReloading,
}

/// Per-weapon gunplay feel state.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GunFlow {
    /// Current spread bloom (0.0 = laser accurate, 1.0 = max spray bloom).
    pub bloom: f32,
    /// Reload progress (0.0..=1.0). `None` when not reloading.
    pub reload_progress: Option<f32>,
    /// True if the current mag was loaded via Perfect Active Reload (`1.25x` damage!).
    pub hot_rounds_active: bool,
    /// Brief jam penalty remaining (seconds) if active reload missed.
    pub jam_secs: f32,
}

const _: () = assert!(std::mem::size_of::<GunFlow>() <= 20);

impl GunFlow {
    pub fn start_reload(&mut self) {
        if self.reload_progress.is_none() {
            self.reload_progress = Some(0.0);
            self.hot_rounds_active = false;
        }
    }

    /// Tap reload mid-cycle to attempt a Gears-style Active Reload.
    pub fn tap_active_reload(&mut self) -> ActiveReloadResult {
        let Some(p) = self.reload_progress else {
            return ActiveReloadResult::NotReloading;
        };
        if (0.55..=0.78).contains(&p) {
            self.reload_progress = None;
            self.hot_rounds_active = true;
            ActiveReloadResult::PerfectHotRounds
        } else {
            self.jam_secs = 0.65;
            ActiveReloadResult::JammedDelay
        }
    }

    /// Record a fired shot: returns `(damage_mult, current_bloom)` and adds recoil bloom.
    pub fn on_shot(&mut self, bloom_per_shot: f32) -> (f32, f32) {
        let dmg_mult = if self.hot_rounds_active { 1.25 } else { 1.0 };
        let current = self.bloom;
        self.bloom = (self.bloom + bloom_per_shot.clamp(0.02, 0.5)).min(1.0);
        (dmg_mult, current)
    }

    /// Advance bloom recovery and reload progress by `dt_secs`. Returns `true` when reload completes.
    pub fn tick(&mut self, dt_secs: f32, reload_duration_secs: f32) -> bool {
        let dt = dt_secs.max(0.0);
        self.bloom = (self.bloom - dt * 1.8).max(0.0);
        if self.jam_secs > 0.0 {
            self.jam_secs = (self.jam_secs - dt).max(0.0);
            return false;
        }
        if let Some(p) = self.reload_progress.as_mut() {
            *p += dt / reload_duration_secs.max(0.2);
            if *p >= 1.0 {
                self.reload_progress = None;
                return true;
            }
        }
        false
    }

    /// Headshot / kill dopamine feedback `(trauma, chime_hz)`.
    pub fn impact_feedback(is_headshot: bool, killed: bool) -> (f32, Option<f32>) {
        match (is_headshot, killed) {
            (true, true) => (0.55, Some(1318.5)),  // High E6 headshot kill ding!
            (true, false) => (0.35, Some(1046.5)), // Crisp C6 headshot dink!
            (false, true) => (0.30, Some(659.25)), // Clean kill confirm tone
            (false, false) => (0.12, None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_reload_hot_rounds_and_tap_fire_bloom_work_dry() {
        let mut gun = GunFlow::default();
        gun.start_reload();
        assert!(!gun.tick(0.65, 1.0));
        assert_eq!(gun.tap_active_reload(), ActiveReloadResult::PerfectHotRounds);
        assert!(gun.hot_rounds_active);

        let (mult, b1) = gun.on_shot(0.25);
        assert!((mult - 1.25).abs() < 1e-5);
        assert_eq!(b1, 0.0);
        let (_, b2) = gun.on_shot(0.25);
        assert!(b2 > 0.2);

        // Waiting recovers bloom back to laser accuracy.
        let _ = gun.tick(0.5, 1.0);
        assert!(gun.bloom < 0.01);

        let (trauma, chime) = GunFlow::impact_feedback(true, true);
        assert!(trauma >= 0.5);
        assert!(chime.is_some());
    }
}
