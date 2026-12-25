//! Procedural Alloy Foundry & Composite Metallurgy (`Alloy 1`).
//!
//! Combine any two base metals or storm/alien minerals in a high-heat foundry
//! to forge procedural named alloys (`Storm-Steel`, `Xeno-Titanium`,
//! `Sulfur-Bronze`, etc.) with computed hardness, weight, and conductivity
//! scaling endlessly via `foundry_tier` (`1..infinity`).

use serde::{Deserialize, Serialize};

/// Base metallurgical feedstock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MetalStock {
    Iron,
    Copper,
    HighQualityMetal,
    StormCrystal,
    XenoAlloy,
}

/// A forged procedural alloy ingot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ForgedAlloy {
    pub name: String,
    pub hardness: f32,
    pub conductivity: f32,
    pub weight_mult: f32,
    pub ingots: u32,
    pub foundry_tier: u32,
}

/// Endless incremental metallurgical foundry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AlloyFoundry {
    pub foundry_tier: u32,
    pub heats_completed: u64,
}

impl Default for AlloyFoundry {
    fn default() -> Self {
        Self {
            foundry_tier: 1,
            heats_completed: 0,
        }
    }
}

impl AlloyFoundry {
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.foundry_tier = self.foundry_tier.saturating_add(tiers);
    }

    fn props(m: MetalStock) -> (&'static str, f32, f32, f32) {
        match m {
            MetalStock::Iron => ("Steel", 1.2, 0.4, 1.0),
            MetalStock::Copper => ("Bronze", 0.9, 1.5, 0.95),
            MetalStock::HighQualityMetal => ("Titanium", 1.8, 0.7, 0.75),
            MetalStock::StormCrystal => ("Storm", 1.5, 2.2, 0.65),
            MetalStock::XenoAlloy => ("Xeno", 2.4, 1.8, 0.55),
        }
    }

    /// Smelt `a` + `b` together into a procedural alloy scaling endlessly with `foundry_tier`,
    /// delegated through `craft_engine::run_process` (`Craft-N 1b`).
    pub fn smelt_alloy(
        &mut self,
        a: MetalStock,
        b: MetalStock,
        batch_size: u32,
    ) -> Option<ForgedAlloy> {
        if batch_size == 0 {
            return None;
        }
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        let (na, ha, ca, wa) = Self::props(lo);
        let (nb, hb, cb, wb) = Self::props(hi);
        let mult = 1.0 + (self.foundry_tier.saturating_sub(1) as f32) * 0.14;
        self.heats_completed = self.heats_completed.saturating_add(1);

        let sample_for = |m: MetalStock, idx: u64| match m {
            MetalStock::Copper => {
                crate::craft_engine::MaterialSample::copper_ore("Foundry Stock", 0.85, idx)
            }
            MetalStock::HighQualityMetal | MetalStock::XenoAlloy => {
                crate::craft_engine::MaterialSample::titanium_ingot("Foundry Stock", 1.5, idx)
            }
            MetalStock::StormCrystal => {
                crate::craft_engine::MaterialSample::fulgurite_crystal("Foundry Stock", 0.8, idx)
            }
            MetalStock::Iron => crate::craft_engine::MaterialSample::sample_from_origin(
                idx,
                "Iron Ore",
                "Foundry Stock",
                self.foundry_tier.max(1),
                0,
            ),
        };
        let inputs = [
            sample_for(lo, self.heats_completed * 17 + 1),
            sample_for(hi, self.heats_completed * 17 + 2),
        ];
        let params = crate::craft_engine::ProcessParams {
            kind: crate::craft_engine::ProcessKind::MixAlloy,
            temperature_c: 1120.0,
            duration_mins: 25.0,
            tooling: if self.foundry_tier >= 3 {
                crate::craft_engine::ToolingTier::GridLatheKiln
            } else {
                crate::craft_engine::ToolingTier::BenchJigs
            },
            ventilated: true,
        };
        let (h_scale, c_scale) =
            crate::craft_engine::run_process(&inputs, params, 0, self.foundry_tier.max(1)).map_or(
                (1.0, 1.0),
                |out| {
                    (
                        (0.95 + out.sample.structural.hardness * 0.1).clamp(0.92, 1.1),
                        (0.95 + out.sample.matter.conductivity * 0.1).clamp(0.92, 1.1),
                    )
                },
            );

        let name = if lo == hi {
            format!("Refined {na} T{}", self.foundry_tier)
        } else {
            format!("{nb}-{na} Alloy T{}", self.foundry_tier)
        };
        Some(ForgedAlloy {
            name,
            hardness: ((ha + hb) * 0.55) * mult * h_scale,
            conductivity: ((ca + cb) * 0.55) * mult * c_scale,
            weight_mult: ((wa + wb) * 0.5).max(0.25),
            ingots: batch_size.saturating_mul(2),
            foundry_tier: self.foundry_tier,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alloy_foundry_combines_metals_symmetrically_and_scales_endlessly() {
        let mut f = AlloyFoundry::default();
        let a1 = f
            .smelt_alloy(MetalStock::Iron, MetalStock::StormCrystal, 2)
            .unwrap();
        let a2 = f
            .smelt_alloy(MetalStock::StormCrystal, MetalStock::Iron, 2)
            .unwrap();
        assert_eq!(a1.name, a2.name);
        assert_eq!(a1.ingots, 4);

        f.upgrade_incremental(10);
        let a3 = f
            .smelt_alloy(MetalStock::HighQualityMetal, MetalStock::XenoAlloy, 2)
            .unwrap();
        assert!(a3.hardness > a1.hardness * 2.5);
        assert!(a3.name.contains("T11"));
    }
}
