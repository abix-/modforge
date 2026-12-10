//! Rust-Style Furnace Fuel-Burning, Smelting Queues & Charcoal Byproduct (`smelting_sim.rs`).
//!
//! Pure engine-agnostic smelting engine (`Smelt 1`):
//! - Load wood, coal, or alien fuel into a furnace alongside raw ores (metal,
//!   sulfur, high-quality ore, alien crystal).
//! - Burning wood produces **charcoal** byproduct (essential for gunpowder!).
//! - Higher-tier ores require higher furnace temperatures (wood < coal < plasma).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Fuel tier and heat output for a furnace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FuelKind {
    Wood,
    Coal,
    BioFuel,
    AlienPlasmaCell,
}

impl FuelKind {
    pub fn heat_tier(self) -> u8 {
        match self {
            FuelKind::Wood => 1,
            FuelKind::BioFuel => 2,
            FuelKind::Coal => 2,
            FuelKind::AlienPlasmaCell => 3,
        }
    }

    pub fn burn_secs(self) -> f32 {
        match self {
            FuelKind::Wood => 12.0,
            FuelKind::BioFuel => 20.0,
            FuelKind::Coal => 30.0,
            FuelKind::AlienPlasmaCell => 60.0,
        }
    }
}

/// One smelting recipe (ore -> refined output, required heat tier, smelt time).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmeltRecipe {
    pub input_ore: String,
    pub output_item: String,
    pub output_qty: u32,
    pub min_heat_tier: u8,
    pub smelt_secs: f32,
}

/// Live state of a placed furnace or blast kiln.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FurnaceState {
    pub lit: bool,
    pub fuel_counts: BTreeMap<String, u32>,
    pub active_fuel: Option<FuelKind>,
    pub active_fuel_secs_left: f32,
    pub ore_counts: BTreeMap<String, u32>,
    pub smelt_progress_secs: f32,
    pub outputs: BTreeMap<String, u32>,
}

impl FurnaceState {
    pub fn load_fuel(&mut self, fuel: FuelKind, qty: u32) {
        let key = format!("{fuel:?}");
        *self.fuel_counts.entry(key).or_default() += qty;
    }

    pub fn load_ore(&mut self, ore: impl Into<String>, qty: u32) {
        *self.ore_counts.entry(ore.into()).or_default() += qty;
    }

    pub fn ignite(&mut self) -> bool {
        if self.active_fuel_secs_left > 0.0 || self.consume_next_fuel() {
            self.lit = true;
            true
        } else {
            false
        }
    }

    fn consume_next_fuel(&mut self) -> bool {
        for kind in [
            FuelKind::AlienPlasmaCell,
            FuelKind::Coal,
            FuelKind::BioFuel,
            FuelKind::Wood,
        ] {
            let key = format!("{kind:?}");
            if let Some(c) = self.fuel_counts.get_mut(&key)
                && *c > 0
            {
                *c -= 1;
                self.active_fuel = Some(kind);
                self.active_fuel_secs_left = kind.burn_secs();
                return true;
            }
        }
        self.active_fuel = None;
        false
    }

    /// Advance furnace burning and smelting by `dt_secs`. Returns items produced this tick.
    pub fn tick(&mut self, dt_secs: f32, recipes: &[SmeltRecipe]) -> Vec<(String, u32)> {
        let mut produced = Vec::new();
        if !self.lit {
            return produced;
        }
        let mut remaining = dt_secs.max(0.0);
        while remaining > 0.0 && self.lit {
            if self.active_fuel_secs_left <= 0.0 {
                // Wood produces 1 charcoal byproduct when finished burning!
                if self.active_fuel == Some(FuelKind::Wood) {
                    *self.outputs.entry("charcoal".into()).or_default() += 1;
                    produced.push(("charcoal".into(), 1));
                }
                if !self.consume_next_fuel() {
                    self.lit = false;
                    break;
                }
            }
            let step = remaining.min(self.active_fuel_secs_left);
            self.active_fuel_secs_left -= step;
            remaining -= step;

            let heat = self.active_fuel.map_or(0, |f| f.heat_tier());
            // Find first loaded ore that matches a recipe at or below current heat tier.
            if let Some(rec) = recipes.iter().find(|r| {
                r.min_heat_tier <= heat
                    && self.ore_counts.get(&r.input_ore).copied().unwrap_or(0) > 0
            }) {
                self.smelt_progress_secs += step;
                while self.smelt_progress_secs >= rec.smelt_secs
                    && self.ore_counts.get(&rec.input_ore).copied().unwrap_or(0) > 0
                {
                    self.smelt_progress_secs -= rec.smelt_secs;
                    if let Some(c) = self.ore_counts.get_mut(&rec.input_ore) {
                        *c = c.saturating_sub(1);
                    }
                    *self.outputs.entry(rec.output_item.clone()).or_default() += rec.output_qty;
                    produced.push((rec.output_item.clone(), rec.output_qty));
                }
            }
        }
        // Check if wood just finished burning on exact boundary.
        if self.active_fuel_secs_left <= 0.0 && self.active_fuel == Some(FuelKind::Wood) {
            *self.outputs.entry("charcoal".into()).or_default() += 1;
            produced.push(("charcoal".into(), 1));
            self.active_fuel = None;
        }
        produced
    }

    /// Smelt one ore batch through the unified `craft_engine::run_process` thermal kernel (`Craft-N 1b`).
    pub fn smelt_via_craft_engine(
        &mut self,
        ore_name: &str,
        maker_id: u32,
        day: u32,
    ) -> Option<crate::craft_engine::ProcessOutcome> {
        let have = self.ore_counts.get_mut(ore_name)?;
        if *have == 0 {
            return None;
        }
        *have -= 1;
        let temp_c = match self.active_fuel.map_or(1, |f| f.heat_tier()) {
            3 => 1450.0,
            2 => 1120.0,
            _ => 780.0,
        };
        let input = crate::craft_engine::MaterialSample::sample_from_origin(
            (day as u64) * 23 + maker_id as u64,
            ore_name,
            "Furnace Hopper",
            day,
            0,
        );
        let params = crate::craft_engine::ProcessParams {
            kind: crate::craft_engine::ProcessKind::HeatSmelt,
            temperature_c: temp_c,
            duration_mins: 20.0,
            tooling: crate::craft_engine::ToolingTier::GridLatheKiln,
            ventilated: true,
        };
        let outcome = crate::craft_engine::run_process(&[input], params, maker_id, day)?;
        *self.outputs.entry(outcome.sample.name.clone()).or_default() += 1;
        Some(outcome)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn furnace_burns_wood_for_charcoal_and_requires_coal_for_hqm_ore() {
        let recipes = vec![
            SmeltRecipe {
                input_ore: "sulfur_ore".into(),
                output_item: "sulfur".into(),
                output_qty: 1,
                min_heat_tier: 1,
                smelt_secs: 5.0,
            },
            SmeltRecipe {
                input_ore: "hqm_ore".into(),
                output_item: "high_quality_metal".into(),
                output_qty: 1,
                min_heat_tier: 2,
                smelt_secs: 10.0,
            },
        ];

        let mut f = FurnaceState::default();
        f.load_fuel(FuelKind::Wood, 1);
        f.load_ore("sulfur_ore", 2);
        f.load_ore("hqm_ore", 1);
        assert!(f.ignite());

        // Burn 12s of wood -> smelts 2 sulfur + yields 1 charcoal, but HQM ore stays unsmelted (needs heat tier 2)!
        let _ = f.tick(12.0, &recipes);
        assert_eq!(f.outputs.get("sulfur").copied().unwrap_or(0), 2);
        assert_eq!(f.outputs.get("charcoal").copied().unwrap_or(0), 1);
        assert_eq!(f.outputs.get("high_quality_metal").copied().unwrap_or(0), 0);

        // Load Coal (heat tier 2) -> melts HQM ore!
        f.load_fuel(FuelKind::Coal, 1);
        assert!(f.ignite());
        let _ = f.tick(12.0, &recipes);
        assert_eq!(f.outputs.get("high_quality_metal").copied().unwrap_or(0), 1);
    }
}
