//! Multi-Style Breaching, Lockpicking, Crowbar & Explosives Engine (`Breach 1`).
//!
//! Powers Tier-4 boarded-up houses, monument vaults, and rival bunker raids:
//! choose between quiet lockpicking (low noise, high skill), crowbar prying,
//! satchel/C4 explosives (loud, fast, high armor penetration), or plasma
//! cutters. Scaling endlessly against `armor_tier` (`1..infinity`).

use serde::{Deserialize, Serialize};

/// Method used to force open a locked door, boarded window, or vault wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BreachMethod {
    Lockpick,
    Crowbar,
    Sledgehammer,
    SatchelCharge,
    C4Explosive,
    PlasmaCutter,
}

/// Resolution of one breach attempt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BreachOutcome {
    pub breached: bool,
    pub damage_dealt: f32,
    pub noise_radius_m: f32,
    pub time_secs: f32,
    pub silent: bool,
}

/// Endless incremental breaching mastery tracker.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BreachSkill {
    pub breaches_completed: u64,
    pub skill_level: u32,
}

impl BreachSkill {
    pub fn power_mult(&self) -> f32 {
        1.0 + (self.skill_level as f32) * 0.08
    }

    pub fn record_breach(&mut self, barrier_tier: u32) {
        self.breaches_completed = self.breaches_completed.saturating_add(1);
        if self.breaches_completed % 2 == 0 || barrier_tier >= self.skill_level + 2 {
            self.skill_level = self.skill_level.saturating_add(1);
        }
    }
}

/// Resolve a breach attempt against a barrier with `barrier_hp` and `barrier_tier` (`1..infinity`).
pub fn attempt_breach(
    method: BreachMethod,
    tool_tier: u32,
    barrier_hp: &mut f32,
    barrier_tier: u32,
    skill: &mut BreachSkill,
) -> BreachOutcome {
    let (base_dmg, noise_radius_m, time_secs, silent) = match method {
        BreachMethod::Lockpick => (45.0, 2.5, 6.0, true),
        BreachMethod::Crowbar => (55.0, 12.0, 4.5, false),
        BreachMethod::Sledgehammer => (75.0, 22.0, 3.0, false),
        BreachMethod::SatchelCharge => (180.0, 70.0, 5.0, false),
        BreachMethod::C4Explosive => (340.0, 110.0, 4.0, false),
        BreachMethod::PlasmaCutter => (220.0, 18.0, 5.5, false),
    };
    let tool_mult = 1.0 + (tool_tier.saturating_sub(1) as f32) * 0.25;
    let armor_div = 1.0 + (barrier_tier.saturating_sub(1) as f32) * 0.20;
    let damage_dealt = (base_dmg * tool_mult * skill.power_mult()) / armor_div;

    *barrier_hp = (*barrier_hp - damage_dealt).max(0.0);
    let breached = *barrier_hp <= 0.0;
    if breached {
        skill.record_breach(barrier_tier);
    }
    BreachOutcome {
        breached,
        damage_dealt,
        noise_radius_m,
        time_secs,
        silent,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stealth_lockpick_vs_loud_c4_and_endless_breach_skill_work() {
        let mut skill = BreachSkill::default();
        let mut door_hp = 40.0;
        let pick = attempt_breach(BreachMethod::Lockpick, 1, &mut door_hp, 1, &mut skill);
        assert!(pick.breached);
        assert!(pick.silent);
        assert!(pick.noise_radius_m < 5.0);

        let mut vault_hp = 500.0;
        let c4 = attempt_breach(BreachMethod::C4Explosive, 5, &mut vault_hp, 6, &mut skill);
        assert!(c4.damage_dealt > 250.0);
        assert!(!c4.silent);
        assert!(c4.noise_radius_m >= 100.0);
    }
}
