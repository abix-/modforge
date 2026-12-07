//! Automated Bunker Factory Assembler & Endless Overclock Queue (`Factory 1`).
//!
//! Factorio/Satisfactory-lite automated fabrication powered by `BaseCircuit`
//! and fed by `LogisticsNetwork`: pull raw inputs from a bunker vault,
//! assemble any target item on a timer, and scale speed endlessly via
//! `assembler_tier` (`1..infinity`).

use serde::{Deserialize, Serialize};

use crate::bunker_logistics::LogisticsNetwork;

/// One automated fabrication recipe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AutoRecipe {
    pub input_item: String,
    pub input_qty: u32,
    pub output_item: String,
    pub output_qty: u32,
    pub craft_secs: f32,
}

/// One powered bunker auto-assembler.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AutoAssembler {
    pub id: String,
    pub source_vault: String,
    pub target_vault: String,
    pub assembler_tier: u32,
    pub progress_secs: f32,
    pub total_crafted: u64,
    pub recipe: AutoRecipe,
}

impl AutoAssembler {
    pub fn new(
        id: impl Into<String>,
        source_vault: impl Into<String>,
        target_vault: impl Into<String>,
        recipe: AutoRecipe,
    ) -> Self {
        Self {
            id: id.into(),
            source_vault: source_vault.into(),
            target_vault: target_vault.into(),
            assembler_tier: 1,
            progress_secs: 0.0,
            total_crafted: 0,
            recipe,
        }
    }

    /// Endless incremental speed upgrade (+30% craft speed per tier).
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.assembler_tier = self.assembler_tier.saturating_add(tiers);
    }

    pub fn speed_mult(&self) -> f32 {
        1.0 + (self.assembler_tier.saturating_sub(1) as f32) * 0.30
    }

    /// Advance fabrication by `dt_secs` if grid-powered and `source_vault` holds enough inputs.
    /// Returns number of output items deposited into `target_vault`.
    pub fn tick(&mut self, dt_secs: f32, grid_powered: bool, net: &mut LogisticsNetwork) -> u32 {
        if !grid_powered {
            return 0;
        }
        let avail = net.count(&self.source_vault, &self.recipe.input_item);
        if avail < self.recipe.input_qty {
            return 0;
        }
        self.progress_secs += dt_secs * self.speed_mult();
        let mut produced = 0;
        while self.progress_secs >= self.recipe.craft_secs {
            let cur = net.count(&self.source_vault, &self.recipe.input_item);
            if cur < self.recipe.input_qty {
                break;
            }
            if let Some(inv) = net.inventories.get_mut(&self.source_vault)
                && let Some(slot) = inv.get_mut(&self.recipe.input_item)
            {
                *slot -= self.recipe.input_qty;
            }
            net.deposit(&self.target_vault, &self.recipe.output_item, self.recipe.output_qty);
            self.progress_secs -= self.recipe.craft_secs;
            self.total_crafted = self.total_crafted.saturating_add(u64::from(self.recipe.output_qty));
            produced += self.recipe.output_qty;
        }
        produced
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_assembler_pulls_from_logistics_and_scales_endlessly() {
        let mut net = LogisticsNetwork::default();
        net.deposit("ammo-vault", "sulfur", 20);

        let mut fab = AutoAssembler::new(
            "fab-1",
            "ammo-vault",
            "armory",
            AutoRecipe {
                input_item: "sulfur".into(),
                input_qty: 2,
                output_item: "shotgun_shell".into(),
                output_qty: 6,
                craft_secs: 10.0,
            },
        );

        assert_eq!(fab.tick(10.0, false, &mut net), 0);
        assert_eq!(fab.tick(10.0, true, &mut net), 6);
        assert_eq!(net.count("armory", "shotgun_shell"), 6);

        fab.upgrade_incremental(10);
        let fast = fab.tick(10.0, true, &mut net);
        assert!(fast >= 24);
    }
}
