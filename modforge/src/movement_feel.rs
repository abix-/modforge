//! Fluid Movement Feel: Coyote Time, Jump Buffer & Slide Momentum (`movement_feel.rs`).
//!
//! Pure engine-agnostic movement-feel engine (FUN 5):
//! - **Easy to play:** Forgiving 6-tick coyote time after leaving a ledge and
//!   8-tick jump input buffering before landing so jumps never feel eaten.
//! - **Hard to master:** Sprint-into-slide momentum bursts (`1.55x` burst speed)
//!   and slide-jump chaining that let skilled players glide across streets,
//!   vault ledges, and escape police pursuits or incoming storms.

use serde::{Deserialize, Serialize};

/// Per-actor fluid movement state (60 Hz fixed ticks).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MovementFlow {
    /// Ticks since last grounded (coyote time allows jump while <= 6).
    pub ticks_since_grounded: u8,
    /// Buffered jump press remaining (ticks).
    pub jump_buffer_ticks: u8,
    /// Active crouch-slide duration remaining (ticks).
    pub slide_ticks_left: u8,
    /// Slide cooldown to prevent infinite zero-cost spam.
    pub slide_cooldown_ticks: u8,
    /// Current horizontal momentum multiplier (1.0 normal, up to 1.55 during slide/slide-jump).
    pub momentum_mult: f32,
}

const _: () = assert!(std::mem::size_of::<MovementFlow>() <= 8);

impl MovementFlow {
    pub const COYOTE_TICKS: u8 = 6;       // 100ms
    pub const JUMP_BUFFER_TICKS: u8 = 8;  // 133ms
    pub const SLIDE_DURATION: u8 = 28;    // ~0.47s burst
    pub const SLIDE_COOLDOWN: u8 = 36;    // ~0.6s

    pub fn press_jump(&mut self) {
        self.jump_buffer_ticks = Self::JUMP_BUFFER_TICKS;
    }

    /// Trigger a sprint-slide burst if grounded, sprinting, and off cooldown.
    pub fn try_slide(&mut self, grounded: bool, sprinting: bool) -> bool {
        if !grounded || !sprinting || self.slide_ticks_left > 0 || self.slide_cooldown_ticks > 0 {
            return false;
        }
        self.slide_ticks_left = Self::SLIDE_DURATION;
        self.slide_cooldown_ticks = Self::SLIDE_COOLDOWN;
        self.momentum_mult = 1.55;
        true
    }

    /// Advance one 60 Hz tick. Returns `(jump_fired, speed_multiplier)`.
    pub fn tick(&mut self, grounded: bool) -> (bool, f32) {
        if grounded {
            self.ticks_since_grounded = 0;
        } else {
            self.ticks_since_grounded = self.ticks_since_grounded.saturating_add(1);
        }
        if self.slide_cooldown_ticks > 0 {
            self.slide_cooldown_ticks -= 1;
        }

        let mut jumped = false;
        if self.jump_buffer_ticks > 0 {
            if self.ticks_since_grounded <= Self::COYOTE_TICKS {
                jumped = true;
                self.jump_buffer_ticks = 0;
                self.ticks_since_grounded = Self::COYOTE_TICKS + 1;
                // Slide-jump tech: jumping out of a slide preserves a 1.35x momentum boost!
                if self.slide_ticks_left > 0 {
                    self.slide_ticks_left = 0;
                    self.momentum_mult = 1.35;
                }
            } else {
                self.jump_buffer_ticks -= 1;
            }
        }

        if self.slide_ticks_left > 0 {
            self.slide_ticks_left -= 1;
            let frac = self.slide_ticks_left as f32 / Self::SLIDE_DURATION as f32;
            self.momentum_mult = 1.0 + 0.55 * frac;
        } else if grounded {
            self.momentum_mult = (self.momentum_mult - 0.04).max(1.0);
        } else {
            // Preserve air momentum cleanly for skill-based slide-jumps.
            self.momentum_mult = self.momentum_mult.max(1.0);
        }

        (jumped, self.momentum_mult.max(1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coyote_time_jump_buffer_and_slide_jump_momentum_work_dry() {
        let mut mv = MovementFlow::default();
        let _ = mv.tick(true);

        // Step off a ledge for 4 ticks, then press jump -> coyote time fires!
        for _ in 0..4 {
            let (j, _) = mv.tick(false);
            assert!(!j);
        }
        mv.press_jump();
        let (j, _) = mv.tick(false);
        assert!(j);

        // Press jump 3 ticks before landing -> jump buffer fires on touch-down!
        mv.press_jump();
        for _ in 0..3 {
            let (j_air, _) = mv.tick(false);
            assert!(!j_air);
        }
        let (j_land, _) = mv.tick(true);
        assert!(j_land);

        // Sprint-slide into slide-jump preserves 1.35x air momentum!
        assert!(mv.try_slide(true, true));
        let (_, slide_mult) = mv.tick(true);
        assert!(slide_mult > 1.4);
        mv.press_jump();
        let (sj, sj_mult) = mv.tick(true);
        assert!(sj);
        assert!((sj_mult - 1.35).abs() < 0.05);
    }
}
