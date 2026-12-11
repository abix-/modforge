//! Perfect Shield / Sekiro Timed Parry Engine (`parry_block.rs`).
//!
//! Pure engine-agnostic defensive skill-expression layer (FUN 8):
//! - **Easy to play:** Holding block reliably absorbs 65% of incoming damage.
//! - **Hard to master:** Raising guard within 10 ticks (~166ms) of an incoming
//!   strike triggers a **Perfect Parry**: 0 damage taken, attacker staggered for
//!   45 ticks, metallic clang audio (`1180 Hz`), and an instant Riposte window!

use serde::{Deserialize, Serialize};

/// Outcome of an incoming hit against a guarding actor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GuardOutcome {
    NotBlocking,
    StandardBlock,
    PerfectParry,
    GuardBroken,
}

/// Complete defensive resolution package.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GuardResult {
    pub outcome: GuardOutcome,
    pub damage_taken_mult: f32,
    pub attacker_stagger_ticks: u16,
    pub clang_hz: Option<f32>,
    pub arms_riposte: bool,
}

/// Per-actor guard timing and posture/stamina state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GuardFlow {
    pub blocking: bool,
    /// Ticks since guard was raised (<= 10 ticks = Perfect Parry window!).
    pub ticks_held: u16,
    /// Posture/guard meter (0.0..=1.0). Dropping to 0.0 causes a Guard Break.
    pub posture: f32,
}

const _: () = assert!(std::mem::size_of::<GuardFlow>() <= 8);

impl Default for GuardFlow {
    fn default() -> Self {
        Self {
            blocking: false,
            ticks_held: 0,
            posture: 1.0,
        }
    }
}

impl GuardFlow {
    pub const PARRY_WINDOW_TICKS: u16 = 10; // ~166ms generous Smash/Sekiro window

    pub fn set_blocking(&mut self, held: bool) {
        if held && !self.blocking {
            self.ticks_held = 0;
        }
        self.blocking = held;
    }

    pub fn tick(&mut self) {
        if self.blocking {
            self.ticks_held = self.ticks_held.saturating_add(1);
        } else {
            self.ticks_held = 0;
            self.posture = (self.posture + 0.008).min(1.0);
        }
    }

    /// Resolve an incoming strike of `posture_damage` (0.0..=1.0) against this guard.
    pub fn on_incoming_hit(&mut self, posture_damage: f32) -> GuardResult {
        if !self.blocking {
            return GuardResult {
                outcome: GuardOutcome::NotBlocking,
                damage_taken_mult: 1.0,
                attacker_stagger_ticks: 0,
                clang_hz: None,
                arms_riposte: false,
            };
        }
        if self.ticks_held <= Self::PARRY_WINDOW_TICKS {
            self.posture = (self.posture + 0.2).min(1.0);
            return GuardResult {
                outcome: GuardOutcome::PerfectParry,
                damage_taken_mult: 0.0,
                attacker_stagger_ticks: 45,
                clang_hz: Some(1180.0),
                arms_riposte: true,
            };
        }
        self.posture = (self.posture - posture_damage.clamp(0.05, 1.0)).max(0.0);
        if self.posture <= 0.0 {
            self.blocking = false;
            GuardResult {
                outcome: GuardOutcome::GuardBroken,
                damage_taken_mult: 0.85,
                attacker_stagger_ticks: 0,
                clang_hz: Some(180.0),
                arms_riposte: false,
            }
        } else {
            GuardResult {
                outcome: GuardOutcome::StandardBlock,
                damage_taken_mult: 0.35,
                attacker_stagger_ticks: 8,
                clang_hz: Some(420.0),
                arms_riposte: false,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timed_guard_triggers_perfect_parry_while_held_guard_blocks_until_broken() {
        let mut g = GuardFlow::default();
        g.set_blocking(true);
        for _ in 0..4 {
            g.tick();
        }
        let parry = g.on_incoming_hit(0.4);
        assert_eq!(parry.outcome, GuardOutcome::PerfectParry);
        assert_eq!(parry.damage_taken_mult, 0.0);
        assert!(parry.arms_riposte);

        for _ in 0..20 {
            g.tick();
        }
        let blk = g.on_incoming_hit(0.4);
        assert_eq!(blk.outcome, GuardOutcome::StandardBlock);

        let _ = g.on_incoming_hit(0.4);
        let brk = g.on_incoming_hit(0.4);
        assert_eq!(brk.outcome, GuardOutcome::GuardBroken);
    }
}
