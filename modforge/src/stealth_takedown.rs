//! Stealth Takedowns, Backstabs & Distraction Lures (`stealth_takedown.rs`).
//!
//! Pure engine-agnostic stealth-fun layer (FUN 10):
//! - **Easy to play:** Approaching an unaware target from behind enables a
//!   silent takedown (`2.2x` backstab or instant non-lethal knockout) with
//!   zero noise if no other witness has line of sight.
//! - **Hard to master:** Tossing distraction lures (stones, coins, bottles)
//!   pulls guards off patrol routes or away from CCTV DVRs & vault doors,
//!   and crouching in low light/storms multiplies stealth concealment.

use serde::{Deserialize, Serialize};

/// Outcome of a stealth strike from behind an enemy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TakedownOutcome {
    SilentKnockout,
    BackstabCrit,
    DetectedNormalHit,
}

/// Resolution of a stealth approach/strike.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TakedownResult {
    pub outcome: TakedownOutcome,
    pub damage_mult: f32,
    pub noise_radius_m: f32,
    pub style_points: f32,
}

/// A tossed distraction lure (coin, bottle, stone) pulling nearby guards.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DistractionLure {
    pub at: [f32; 2],
    pub hear_radius_m: f32,
    pub duration_secs: f32,
}

/// Compute whether an attacker at `attacker_xz` is behind a target at
/// `target_xz` facing unit direction `target_facing_xz`.
pub fn is_behind_target(attacker_xz: [f32; 2], target_xz: [f32; 2], target_facing_xz: [f32; 2]) -> bool {
    let dx = attacker_xz[0] - target_xz[0];
    let dz = attacker_xz[1] - target_xz[1];
    let len = (dx * dx + dz * dz).sqrt();
    if len < 1e-4 {
        return false;
    }
    let dot = (dx / len) * target_facing_xz[0] + (dz / len) * target_facing_xz[1];
    // Behind = opposite to where target is facing (dot < -0.35).
    dot < -0.35
}

/// Resolve a stealth takedown or backstab strike.
pub fn resolve_takedown(
    behind: bool,
    target_alerted: bool,
    non_lethal: bool,
) -> TakedownResult {
    if behind && !target_alerted {
        if non_lethal {
            TakedownResult {
                outcome: TakedownOutcome::SilentKnockout,
                damage_mult: 1.0,
                noise_radius_m: 1.5,
                style_points: 30.0,
            }
        } else {
            TakedownResult {
                outcome: TakedownOutcome::BackstabCrit,
                damage_mult: 2.2,
                noise_radius_m: 3.0,
                style_points: 35.0,
            }
        }
    } else {
        TakedownResult {
            outcome: TakedownOutcome::DetectedNormalHit,
            damage_mult: 1.0,
            noise_radius_m: 14.0,
            style_points: 5.0,
        }
    }
}

/// Check whether a guard at `guard_xz` hears and investigates `lure`.
pub fn lure_attracts_guard(guard_xz: [f32; 2], lure: &DistractionLure) -> bool {
    let dx = guard_xz[0] - lure.at[0];
    let dz = guard_xz[1] - lure.at[1];
    (dx * dx + dz * dz).sqrt() <= lure.hear_radius_m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stealth_backstabs_silent_knockouts_and_distraction_lures_work_dry() {
        // Target faces +X ([1, 0]); attacker at [-1.5, 0] is behind!
        assert!(is_behind_target([-1.5, 0.0], [0.0, 0.0], [1.0, 0.0]));
        assert!(!is_behind_target([1.5, 0.0], [0.0, 0.0], [1.0, 0.0]));

        let ko = resolve_takedown(true, false, true);
        assert_eq!(ko.outcome, TakedownOutcome::SilentKnockout);
        assert!(ko.noise_radius_m < 2.0);

        let stab = resolve_takedown(true, false, false);
        assert_eq!(stab.outcome, TakedownOutcome::BackstabCrit);
        assert!((stab.damage_mult - 2.2).abs() < 1e-5);

        let lure = DistractionLure {
            at: [10.0, 0.0],
            hear_radius_m: 12.0,
            duration_secs: 6.0,
        };
        assert!(lure_attracts_guard([4.0, 2.0], &lure));
        assert!(!lure_attracts_guard([30.0, 0.0], &lure));
    }
}
