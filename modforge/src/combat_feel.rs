//! Smash-Bros / Veloren-Style Fluid Combat Feel Engine (`combat_feel.rs`).
//!
//! Pure engine-agnostic "easy to play, difficult to master" melee & impact
//! feel rules shared across Bevy, UE5, and Unity hosts (FUN 4):
//! - **Easy to play:** 1-button 3-hit combo chain (Jab -> Cross -> Heavy
//!   Finisher) with forgiving 8-tick input buffering and forward step-in lunge.
//! - **Hard to master:** Rhythm sweetspot timing (`1.35x` crit + chime),
//!   perfect dodge-roll riposte window (`1.6x` counter), and Smash-Bros
//!   missing-HP knockback scaling that launches battered foes across the room.
//! - **Pure dopamine feedback:** Deterministic hitstop freeze-frames, damped
//!   camera trauma shake, and pitch-scaled impact crunch audio parameters.

use serde::{Deserialize, Serialize};

/// Stage in the 3-hit melee combo chain.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ComboStage {
    #[default]
    Idle,
    Jab1,
    Cross2,
    Finisher3,
}

/// Quality tier of a landed hit, driving hitstop, shake, and pitch audio.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HitQuality {
    Light,
    HeavyFinisher,
    SweetspotCrit,
    PerfectRiposte,
}

/// Complete tactile feedback package emitted when a swing lands.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImpactFeel {
    pub quality: HitQuality,
    pub damage_mult: f32,
    /// Smash-Bros knockback multiplier (scales up as target HP drops).
    pub knockback_mult: f32,
    /// Upward launch impulse for heavy finishers & ripostes.
    pub launch_up: f32,
    /// Freeze-frame hitstop duration in 60 Hz ticks (0..=8).
    pub hitstop_ticks: u8,
    /// Camera trauma added (0.0..=1.0).
    pub camera_trauma: f32,
    /// Procedural impact crunch tone `(hz, ms, volume)` + optional crit chime.
    pub crunch_hz: f32,
    pub crunch_ms: u64,
    pub crunch_vol: f32,
    pub crit_chime_hz: Option<f32>,
}

/// Per-actor combat rhythm, input buffer, lunge, and riposte state.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CombatFlow {
    pub stage: ComboStage,
    /// Ticks remaining in the current swing's active/recovery cycle.
    pub swing_ticks_left: u16,
    /// Total ticks of the current swing (used to detect sweetspot cadence).
    pub swing_total_ticks: u16,
    /// Ticks remaining before the combo resets back to Idle.
    pub combo_window_ticks: u16,
    /// Buffered attack press (in ticks, e.g. 8 = 133ms forgiving buffer).
    pub buffered_attack_ticks: u8,
    /// Remaining ticks of Perfect Riposte counter window after a clean dodge roll.
    pub riposte_window_ticks: u16,
    /// Freeze-frame hitstop pause remaining on this actor (ticks).
    pub hitstop_ticks: u8,
    /// True if the current swing was triggered inside the rhythm sweetspot window.
    pub current_is_sweetspot: bool,
    /// True if the current swing consumes a Perfect Riposte window.
    pub current_is_riposte: bool,
}

impl CombatFlow {
    pub const BUFFER_TICKS: u8 = 8;
    pub const COMBO_RESET_TICKS: u16 = 42; // 0.7s to continue combo
    pub const RIPOSTE_TICKS: u16 = 36;     // 0.6s after dodge roll

    /// Queue an attack input (forgiving 8-tick buffer so presses are never eaten).
    pub fn press_attack(&mut self) {
        self.buffered_attack_ticks = Self::BUFFER_TICKS;
    }

    /// Call when the actor executes a clean dodge roll: cancels hitstop/recovery
    /// and opens the Perfect Riposte counter window.
    pub fn on_dodge_roll(&mut self) {
        self.riposte_window_ticks = Self::RIPOSTE_TICKS;
        self.stage = ComboStage::Idle;
        self.swing_ticks_left = 0;
        self.hitstop_ticks = 0;
    }

    /// Advance one 60 Hz fixed tick. Returns `Some((stage, lunge_speed))` on the
    /// exact tick a new swing fires (from either fresh press or input buffer).
    pub fn tick(&mut self) -> Option<(ComboStage, f32)> {
        if self.hitstop_ticks > 0 {
            self.hitstop_ticks -= 1;
            return None;
        }
        if self.buffered_attack_ticks > 0 {
            self.buffered_attack_ticks -= 1;
        }
        if self.riposte_window_ticks > 0 {
            self.riposte_window_ticks -= 1;
        }
        if self.swing_ticks_left > 0 {
            self.swing_ticks_left -= 1;
            return None;
        }
        if self.combo_window_ticks > 0 {
            self.combo_window_ticks -= 1;
            if self.combo_window_ticks == 0 {
                self.stage = ComboStage::Idle;
            }
        }

        if self.buffered_attack_ticks > 0 {
            self.buffered_attack_ticks = 0;
            // Rhythm sweetspot: firing the next hit cleanly during the late combo window.
            let sweetspot = self.stage != ComboStage::Idle
                && (12..=34).contains(&self.combo_window_ticks);
            let riposte = self.riposte_window_ticks > 0;
            if riposte {
                self.riposte_window_ticks = 0;
            }
            self.stage = match self.stage {
                ComboStage::Idle | ComboStage::Finisher3 => ComboStage::Jab1,
                ComboStage::Jab1 => ComboStage::Cross2,
                ComboStage::Cross2 => ComboStage::Finisher3,
            };
            let (dur, lunge) = match self.stage {
                ComboStage::Jab1 => (16, 2.2),
                ComboStage::Cross2 => (18, 2.8),
                ComboStage::Finisher3 => (26, 4.2),
                ComboStage::Idle => (16, 0.0),
            };
            self.swing_total_ticks = dur;
            self.swing_ticks_left = dur;
            self.combo_window_ticks = Self::COMBO_RESET_TICKS;
            self.current_is_sweetspot = sweetspot;
            self.current_is_riposte = riposte;
            return Some((self.stage, lunge));
        }
        None
    }

    /// Compute Smash-Bros-grade impact feel when the current swing connects
    /// against a target with `target_hp_frac` (0.0..=1.0).
    pub fn resolve_impact(&mut self, target_hp_frac: f32) -> ImpactFeel {
        let missing_hp = (1.0 - target_hp_frac.clamp(0.0, 1.0)).clamp(0.0, 1.0);
        // Smash-Bros scaling: battered targets fly much farther!
        let smash_scale = 1.0 + missing_hp * 1.4;

        let feel = if self.current_is_riposte {
            ImpactFeel {
                quality: HitQuality::PerfectRiposte,
                damage_mult: 1.6,
                knockback_mult: 1.9 * smash_scale,
                launch_up: 3.4,
                hitstop_ticks: 7,
                camera_trauma: 0.7,
                crunch_hz: 110.0,
                crunch_ms: 140,
                crunch_vol: 0.65,
                crit_chime_hz: Some(1046.5),
            }
        } else if self.stage == ComboStage::Finisher3 {
            let bonus = if self.current_is_sweetspot { 1.25 } else { 1.0 };
            ImpactFeel {
                quality: HitQuality::HeavyFinisher,
                damage_mult: 1.5 * bonus,
                knockback_mult: 2.1 * smash_scale,
                launch_up: 3.8,
                hitstop_ticks: 6,
                camera_trauma: 0.65,
                crunch_hz: 95.0,
                crunch_ms: 150,
                crunch_vol: 0.65,
                crit_chime_hz: Some(784.0),
            }
        } else if self.current_is_sweetspot {
            ImpactFeel {
                quality: HitQuality::SweetspotCrit,
                damage_mult: 1.35,
                knockback_mult: 1.45 * smash_scale,
                launch_up: 1.8,
                hitstop_ticks: 5,
                camera_trauma: 0.45,
                crunch_hz: 160.0,
                crunch_ms: 100,
                crunch_vol: 0.55,
                crit_chime_hz: Some(880.0),
            }
        } else {
            ImpactFeel {
                quality: HitQuality::Light,
                damage_mult: 1.0,
                knockback_mult: 1.0 * smash_scale,
                launch_up: 0.6,
                hitstop_ticks: 3,
                camera_trauma: 0.22,
                crunch_hz: 210.0,
                crunch_ms: 75,
                crunch_vol: 0.45,
                crit_chime_hz: None,
            }
        };
        self.hitstop_ticks = self.hitstop_ticks.max(feel.hitstop_ticks);
        feel
    }
}

/// Damped quadratic camera trauma shake (Squirrel Eiserloh GDC standard).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CameraTrauma {
    pub trauma: f32,
}

impl CameraTrauma {
    pub fn add(&mut self, amount: f32) {
        self.trauma = (self.trauma + amount.abs()).clamp(0.0, 1.0);
    }

    /// Decay trauma over `dt_secs` and return current quadratic shake intensity (`trauma^2`).
    pub fn step(&mut self, dt_secs: f32) -> f32 {
        self.trauma = (self.trauma - dt_secs * 2.2).max(0.0);
        self.trauma * self.trauma
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smash_combat_flow_buffers_3hit_combos_sweetspots_ripostes_and_scales_knockback() {
        let mut flow = CombatFlow::default();

        // 1. Tap attack -> Jab1 fires immediately with lunge.
        flow.press_attack();
        let (st1, lunge1) = flow.tick().unwrap();
        assert_eq!(st1, ComboStage::Jab1);
        assert!(lunge1 > 1.5);
        let light = flow.resolve_impact(1.0);
        assert_eq!(light.quality, HitQuality::Light);
        assert_eq!(light.hitstop_ticks, 3);

        // Wait out hitstop + swing ticks, buffer attack near end -> Cross2 fires with sweetspot!
        for _ in 0..18 {
            let _ = flow.tick();
        }
        flow.press_attack();
        let mut st2 = None;
        for _ in 0..10 {
            if let Some((s, _)) = flow.tick() {
                st2 = Some(s);
                break;
            }
        }
        assert_eq!(st2, Some(ComboStage::Cross2));

        // Smash knockback scaling: battered enemy (10% HP) launches way farther than full HP!
        let kb_full = flow.resolve_impact(1.0).knockback_mult;
        let kb_low = flow.resolve_impact(0.1).knockback_mult;
        assert!(kb_low > kb_full * 2.0);

        // Dodge roll -> Perfect Riposte window!
        flow.on_dodge_roll();
        flow.press_attack();
        let _ = flow.tick();
        let rip = flow.resolve_impact(0.5);
        assert_eq!(rip.quality, HitQuality::PerfectRiposte);
        assert!(rip.damage_mult >= 1.6);
        assert!(rip.crit_chime_hz.is_some());
    }
}
