//! Storm-Charged Relic Infuser & Anomaly Crafting (`StormCraft 1`).
//!
//! Risk-reward survival crafting tied directly to Topside's escalating storms:
//! harvest lightning-rod / storm-front energy during an active storm to infuse
//! any crafted item or crystal with a procedural Storm Affix whose potency scales
//! endlessly with `storm_shift` and `conduit_tier` (`1..infinity`).

use serde::{Deserialize, Serialize};

use crate::env_hazards::ElementTag;

/// Procedural storm infusion aspect derived from storm energy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StormAspect {
    Voltaic,
    CryoGale,
    PyroSquall,
    StaticEmp,
    RiftPhase,
}

/// An infused relic produced by exposing an item to a storm conduit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StormInfusion {
    pub title: String,
    pub aspect: StormAspect,
    pub element: ElementTag,
    pub bonus_damage_pct: f32,
    pub storm_shift_born: u32,
    pub conduit_tier: u32,
}

/// Storm-charging anvil / lightning-rod conduit state.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StormForge {
    pub conduit_tier: u32,
    pub stored_charge_kj: f32,
    pub infusions_completed: u64,
}

impl StormForge {
    pub fn new(conduit_tier: u32) -> Self {
        Self {
            conduit_tier: conduit_tier.max(1),
            stored_charge_kj: 0.0,
            infusions_completed: 0,
        }
    }

    /// Endless incremental conduit upgrade (+25% capture rate & infusion bonus per tier).
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.conduit_tier = self.conduit_tier.saturating_add(tiers);
    }

    /// Capture storm energy while a storm is actively raging (`severity`: 0.5..infinity).
    pub fn capture_storm(&mut self, dt_secs: f32, storm_active: bool, severity: f32) -> f32 {
        if !storm_active || severity <= 0.0 {
            return 0.0;
        }
        let rate = 15.0 * severity * (1.0 + (self.conduit_tier.saturating_sub(1) as f32) * 0.25);
        let gained = rate * dt_secs;
        self.stored_charge_kj += gained;
        gained
    }

    /// Spend 100 kJ of captured storm charge to infuse `base_item` with a procedural Storm Affix.
    pub fn infuse(&mut self, base_item: &str, seed: u64, storm_shift: u32) -> Option<StormInfusion> {
        if self.stored_charge_kj < 100.0 {
            return None;
        }
        self.stored_charge_kj -= 100.0;
        self.infusions_completed = self.infusions_completed.saturating_add(1);

        let h = seed
            ^ u64::from(storm_shift).wrapping_mul(0x9e3779b97f4a7c15)
            ^ self.infusions_completed.wrapping_mul(0xbf58476d1ce4e5b9);
        let (aspect, prefix, element) = match h % 5 {
            0 => (StormAspect::Voltaic, "Voltaic", ElementTag::Electricity),
            1 => (StormAspect::CryoGale, "Cryo-Gale", ElementTag::Cryo),
            2 => (StormAspect::PyroSquall, "Pyro-Squall", ElementTag::Fire),
            3 => (StormAspect::StaticEmp, "Static-EMP", ElementTag::Electricity),
            _ => (StormAspect::RiftPhase, "Rift-Phased", ElementTag::ToxicGas),
        };
        let bonus_damage_pct = 0.20
            + (storm_shift as f32) * 0.08
            + (self.conduit_tier.saturating_sub(1) as f32) * 0.12;
        Some(StormInfusion {
            title: format!("{prefix} {base_item} (S{storm_shift}/C{})", self.conduit_tier),
            aspect,
            element,
            bonus_damage_pct,
            storm_shift_born: storm_shift,
            conduit_tier: self.conduit_tier,
        })
    }

    /// Infuse an item through `craft_engine::run_process` (`ProcessKind::Imbue`, `Craft-N 1b`).
    pub fn infuse_via_craft_engine(
        &mut self,
        base_item: &str,
        seed: u64,
        storm_shift: u32,
        maker_id: u32,
        day: u32,
    ) -> Option<(StormInfusion, crate::craft_engine::ProcessOutcome)> {
        let input = crate::craft_engine::MaterialSample::fulgurite_crystal("Storm Conduit", 0.85, seed);
        let params = crate::craft_engine::ProcessParams {
            kind: crate::craft_engine::ProcessKind::ExposeImbue,
            temperature_c: 420.0,
            duration_mins: 15.0,
            tooling: crate::craft_engine::ToolingTier::GridLatheKiln,
            ventilated: true,
        };
        let mut inf = self.infuse(base_item, seed, storm_shift)?;
        let outcome = crate::craft_engine::run_process(&[input], params, maker_id, day)?;
        inf.bonus_damage_pct *= (0.9 + outcome.sample.structural.purity * 0.25).clamp(0.8, 1.3);
        Some((inf, outcome))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storm_forge_captures_storm_energy_and_scales_infusions_endlessly() {
        let mut forge = StormForge::new(1);
        assert_eq!(forge.capture_storm(10.0, false, 1.5), 0.0);
        assert!(forge.infuse("Katana", 77, 1).is_none());

        forge.capture_storm(10.0, true, 1.0);
        let inf1 = forge.infuse("Katana", 77, 1).unwrap();
        assert!(inf1.bonus_damage_pct >= 0.25);

        forge.upgrade_incremental(10);
        forge.capture_storm(10.0, true, 2.0);
        let inf2 = forge.infuse("Katana", 77, 15).unwrap();
        assert!(inf2.bonus_damage_pct > inf1.bonus_damage_pct * 5.0);
        assert!(inf2.title.contains("S15/C11"));
    }
}
