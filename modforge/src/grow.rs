//! Unified, engine-free plant growth system for ALL flora (trees, bushes,
//! shrubs, hedges, and garden/farm crops). Every plant shares one `PlantInstance`
//! lifecycle (`Seedling -> Sapling -> Young -> Mature -> OldGrowth`), smooth
//! non-uniform scaling, deterministic wild rolling, and harvest/regrow rules.

use serde::{Deserialize, Serialize};

/// Broad category of growing flora.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlantKind {
    Tree,
    Bush,
    Crop,
    Shrub,
}

/// Lifecycle stage derived from growth progress.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PlantStage {
    Seedling,
    Sapling,
    Young,
    Mature,
    OldGrowth,
}

/// One crop: its seed, what it gives, and how long it takes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CropDef {
    pub seed: &'static str,
    pub food: &'static str,
    /// Game days from sowing to ripe.
    pub days: f32,
    /// How much food a ripe crop gives, and how many seeds back.
    pub gives: u32,
    pub seeds_back: u32,
}

/// One crop in the ground: which, and the day it was sown.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sown {
    pub crop: usize,
    pub day: f32,
}

/// One living plant in the world (tree, bush, shrub, or sown crop).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlantInstance {
    pub kind: PlantKind,
    /// Sim day when this plant sprouted (negative for pre-existing wild plants).
    pub born_day: f32,
    /// Days from sprout (`min_scale`) to full maturity (`1.0`).
    pub maturity_days: f32,
    /// Initial seedling/sapling scale factor.
    pub min_scale: f32,
    /// Mature height scale factor.
    pub max_height: f32,
    /// Mature horizontal/canopy scale factor.
    pub max_width: f32,
    /// Extra slow growth fraction allowed past maturity (`OldGrowth`).
    pub max_old_growth: f32,
    /// Growth speed multiplier (1.0 normal, >1.0 watered/fertile, <1.0 drought).
    pub vigor: f32,
}

impl PlantInstance {
    /// Create a freshly sown crop plant backed by the same growth math as wild flora.
    pub fn from_crop(def: &CropDef, sown_day: f32) -> Self {
        Self {
            kind: PlantKind::Crop,
            born_day: sown_day,
            maturity_days: def.days.max(0.25),
            min_scale: 0.25,
            max_height: 1.0,
            max_width: 1.0,
            max_old_growth: 0.08,
            vigor: 1.0,
        }
    }

    /// Deterministically roll a wild plant's age, size, orientation, and species
    /// from `(seed, tile, kind)` so no two plants in a town or forest are clones.
    pub fn roll_wild(
        seed: u64,
        tile: (i32, i32),
        kind: PlantKind,
    ) -> (Self, f32, f32, f32, &'static str) {
        let h = crate::ground::tile_hash(seed ^ 0x51A7_7EED, tile, 0x72EE);
        let u0 = ((h & 0xFFFF) as f32) / 65535.0;
        let u1 = (((h >> 16) & 0xFFFF) as f32) / 65535.0;
        let u2 = (((h >> 32) & 0xFFFF) as f32) / 65535.0;
        let u3 = (((h >> 48) & 0xFFFF) as f32) / 65535.0;

        let yaw = u0 * std::f32::consts::TAU;
        let lean_x = (u1 - 0.5) * 0.08;
        let lean_z = (u2 - 0.5) * 0.08;

        match kind {
            PlantKind::Bush | PlantKind::Shrub => {
                let maturity_days = 6.0 + u1 * 10.0;
                let born_day = -(u3 * maturity_days);
                let plant = Self {
                    kind,
                    born_day,
                    maturity_days,
                    min_scale: 0.40,
                    max_height: 0.82 + u2 * 0.52,
                    max_width: 0.82 + u0 * 0.56,
                    max_old_growth: 0.15,
                    vigor: 1.0,
                };
                (plant, yaw, lean_x, lean_z, "berry bush")
            }
            PlantKind::Crop => {
                let plant = Self {
                    kind,
                    born_day: 0.0,
                    maturity_days: 3.0,
                    min_scale: 0.25,
                    max_height: 0.95 + u2 * 0.15,
                    max_width: 0.95 + u0 * 0.15,
                    max_old_growth: 0.05,
                    vigor: 1.0,
                };
                (plant, yaw, 0.0, 0.0, "berry bush")
            }
            PlantKind::Tree => {
                // Natural suburban/forest age distribution:
                // ~18% saplings, ~27% young, ~40% mature, ~15% old-growth.
                let maturity_days = 18.0 + u1 * 28.0;
                let age_frac = if u3 < 0.18 {
                    (u3 / 0.18) * 0.25
                } else if u3 < 0.45 {
                    0.25 + ((u3 - 0.18) / 0.27) * 0.35
                } else if u3 < 0.85 {
                    0.60 + ((u3 - 0.45) / 0.40) * 0.35
                } else {
                    0.95 + ((u3 - 0.85) / 0.15) * 0.25
                };
                let born_day = -(age_frac * maturity_days);
                let species = match (h >> 5) % 5 {
                    0 | 1 => "tree",
                    2 | 3 => "pine tree",
                    _ => "ornamental tree",
                };
                let plant = Self {
                    kind,
                    born_day,
                    maturity_days,
                    min_scale: 0.34,
                    max_height: 0.82 + u2 * 0.83,
                    max_width: 0.78 + u0 * 0.62,
                    max_old_growth: 0.25,
                    vigor: 1.0,
                };
                (plant, yaw, lean_x, lean_z, species)
            }
        }
    }

    /// Effective growth ratio (`0.0` at sprout, `1.0` at full maturity, up to `1.0 + max_old_growth`).
    pub fn progress(&self, today: f32) -> f32 {
        let age = ((today - self.born_day) * self.vigor.max(0.0)).max(0.0);
        let raw = age / self.maturity_days.max(0.01);
        raw.clamp(0.0, 1.0 + self.max_old_growth)
    }

    /// Lifecycle stage on `today`.
    pub fn stage(&self, today: f32) -> PlantStage {
        let p = self.progress(today);
        if p < 0.15 {
            PlantStage::Seedling
        } else if p < 0.40 {
            PlantStage::Sapling
        } else if p < 0.85 {
            PlantStage::Young
        } else if p <= 1.02 {
            PlantStage::Mature
        } else {
            PlantStage::OldGrowth
        }
    }

    /// Smooth non-uniform `[width, height, width]` scale on `today`.
    pub fn scale_xyz(&self, today: f32) -> [f32; 3] {
        let p = self.progress(today);
        let smooth = if p <= 1.0 {
            p * p * (3.0 - 2.0 * p)
        } else {
            1.0 + (p - 1.0) * 0.4
        };
        let h = self.min_scale + (self.max_height - self.min_scale) * smooth;
        let w = self.min_scale + (self.max_width - self.min_scale) * smooth;
        [w, h, w]
    }

    /// Whether this plant has reached maturity / harvest readiness.
    pub fn is_ripe(&self, today: f32) -> bool {
        self.progress(today) >= 1.0
    }

    /// Regrow from a pruned/harvested fraction (e.g. `0.2` for a chopped stump
    /// or `0.5` for a picked berry bush) starting on `today`.
    pub fn reset_to_fraction(&mut self, today: f32, frac: f32) {
        let f = frac.clamp(0.0, 1.0);
        self.born_day = today - f * self.maturity_days / self.vigor.max(0.01);
    }
}

/// The crop sown from `seed`, of `crops`, if it is a seed.
pub fn crop_of(crops: &[CropDef], seed: &str) -> Option<usize> {
    crops.iter().position(|c| c.seed == seed)
}

/// Whether a crop sown on `sown` is ripe on `today`.
pub fn ripe(def: &CropDef, sown: f32, today: f32) -> bool {
    PlantInstance::from_crop(def, sown).is_ripe(today)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CROPS: [CropDef; 1] = [CropDef {
        seed: "carrot seed",
        food: "carrot",
        days: 3.0,
        gives: 4,
        seeds_back: 2,
    }];

    #[test]
    fn a_seed_sown_ripens_after_its_days() {
        let crop = crop_of(&CROPS, "carrot seed").unwrap();
        assert_eq!(crop_of(&CROPS, "scrap"), None);
        assert!(!ripe(&CROPS[crop], 1.0, 3.5));
        assert!(ripe(&CROPS[crop], 1.0, 4.0));
    }

    #[test]
    fn wild_plants_vary_in_size_and_grow_over_days() {
        let (p1, y1, ..) = PlantInstance::roll_wild(42, (10, 20), PlantKind::Tree);
        let (_p2, y2, ..) = PlantInstance::roll_wild(42, (11, 20), PlantKind::Tree);
        assert_ne!(y1, y2);
        let mut sapling = p1;
        sapling.reset_to_fraction(0.0, 0.05);
        assert_eq!(sapling.stage(0.0), PlantStage::Seedling);
        let s0 = sapling.scale_xyz(0.0);
        let s_mid = sapling.scale_xyz(sapling.maturity_days * 0.5);
        let s_end = sapling.scale_xyz(sapling.maturity_days * 1.2);
        assert!(s_mid[1] > s0[1]);
        assert!(s_end[1] > s_mid[1]);
        assert!(sapling.is_ripe(sapling.maturity_days));
        assert_eq!(
            sapling.stage(sapling.maturity_days * 1.2),
            PlantStage::OldGrowth
        );
    }
}
