//! Hydroponics, Crop Genetics, Soil Fertility & Famine (`agriculture.rs`).
//!
//! Pure engine-agnostic farming layer: surface plots (vulnerable to storms/rot)
//! vs subterranean bunker hydroponics (powered & shielded), selective seed
//! breeding for storm/radiation resistance, and soil fertility rotation.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Growing environment for a crop plot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlotKind {
    SurfaceField,
    Greenhouse,
    BunkerHydroponics,
}

/// One active crop plot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CropPlot {
    pub id: u64,
    pub owner: String,
    pub crop: String,
    pub kind: PlotKind,
    pub growth: f32,
    pub fertility: f32,
    /// Genetic resilience to storms/radiation (0.0..=1.0).
    pub resilience: f32,
    pub powered: bool,
    pub alive: bool,
}

/// Complete agricultural grid across all factions.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FarmGrid {
    pub next_id: u64,
    pub plots: BTreeMap<u64, CropPlot>,
}

impl FarmGrid {
    pub fn plant(
        &mut self,
        owner: impl Into<String>,
        crop: impl Into<String>,
        kind: PlotKind,
        resilience: f32,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.plots.insert(
            id,
            CropPlot {
                id,
                owner: owner.into(),
                crop: crop.into(),
                kind,
                growth: 0.0,
                fertility: 1.0,
                resilience: resilience.clamp(0.0, 1.0),
                powered: true,
                alive: true,
            },
        );
        id
    }

    /// Breed a hardier seed strain from two parent resilience scores.
    pub fn breed_strain(parent_a: f32, parent_b: f32) -> f32 {
        ((parent_a + parent_b) * 0.5 + 0.08).clamp(0.0, 1.0)
    }

    /// Advance all plots by one day; returns harvested `(owner, crop, qty)`.
    pub fn step_day(&mut self, storm_severity: f32) -> Vec<(String, String, u32)> {
        let mut harvests = Vec::new();
        for p in self.plots.values_mut() {
            if !p.alive {
                continue;
            }
            if p.kind == PlotKind::BunkerHydroponics && !p.powered {
                p.growth = (p.growth - 0.1).max(0.0);
                continue;
            }
            if p.kind == PlotKind::SurfaceField && storm_severity > p.resilience + 0.25 {
                p.alive = false;
                continue;
            }
            let rate = match p.kind {
                PlotKind::SurfaceField => 0.35 * p.fertility,
                PlotKind::Greenhouse => 0.45 * p.fertility,
                PlotKind::BunkerHydroponics => 0.55,
            };
            p.growth += rate;
            if p.growth >= 1.0 {
                let qty = (4.0 + p.fertility * 6.0).round() as u32;
                harvests.push((p.owner.clone(), p.crop.clone(), qty));
                p.growth = 0.0;
                if p.kind != PlotKind::BunkerHydroponics {
                    p.fertility = (p.fertility - 0.15).max(0.2);
                }
            }
        }
        harvests
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bunker_hydroponics_survives_storm_that_wipes_surface_crops() {
        let mut farms = FarmGrid::default();
        let surf = farms.plant("town", "wheat", PlotKind::SurfaceField, 0.2);
        let hydro = farms.plant("player", "algae_grain", PlotKind::BunkerHydroponics, 0.2);

        let _ = farms.step_day(0.8);
        assert!(!farms.plots[&surf].alive);
        assert!(farms.plots[&hydro].alive);

        let harvests = farms.step_day(0.0);
        assert_eq!(harvests.len(), 1);
        assert_eq!(harvests[0].0, "player");
        assert!(FarmGrid::breed_strain(0.4, 0.6) > 0.5);
    }
}
