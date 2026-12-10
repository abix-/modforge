//! Curated color palettes for world building and atmosphere (`Utopia Feel 1`).
//!
//! Engine-agnostic sRGB float triplets `[r, g, b]` in `0.0..=1.0`, shared by
//! terrain, architecture, foliage, water, and lighting.

/// A cohesive regional palette covering architecture, nature, water, and light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// Sunlit wall plasters (limestone, warm ochre, terracotta, sage, cream).
    pub plaster: [[f32; 3]; 5],
    /// Pitched roofs (clay tile, terracotta shingle, warm cedar, olive, coastal slate).
    pub roofs: [[f32; 3]; 5],
    /// Foliage greens (cypress, olive, sunlit meadow, sage scrub).
    pub foliage: [[f32; 3]; 4],
    /// Coastal/river water (`#4A8FA3`).
    pub coastal_water: [f32; 3],
    /// Warm European cobblestone square.
    pub cobble: [f32; 3],
    /// Terracotta brick bike lane.
    pub bike_lane: [f32; 3],
    /// Warm golden sun key tint.
    pub golden_sun: [f32; 3],
    /// Cool blue-violet shadow bounce tint.
    pub cool_shadow: [f32; 3],
}

impl Palette {
    pub const fn plaster_for(&self, hash: u64) -> [f32; 3] {
        self.plaster[(hash as usize) % self.plaster.len()]
    }

    pub const fn roof_for(&self, hash: u64) -> [f32; 3] {
        self.roofs[(hash as usize) % self.roofs.len()]
    }

    pub const fn foliage_for(&self, hash: u64) -> [f32; 3] {
        self.foliage[(hash as usize) % self.foliage.len()]
    }
}

/// Curated Ghibli / Mediterranean sunlit utopia palette (`Utopia Feel 1`).
pub const MEDITERRANEAN: Palette = Palette {
    plaster: [
        [0.937, 0.914, 0.863], // warm limestone (#EFE9DC)
        [0.890, 0.722, 0.451], // sunlit ochre (#E3B873)
        [0.839, 0.506, 0.365], // terracotta plaster (#D6815D)
        [0.663, 0.737, 0.624], // Mediterranean sage (#A9BC9F)
        [0.957, 0.925, 0.878], // warm cream (#F4ECE0)
    ],
    roofs: [
        [0.714, 0.353, 0.227], // classic clay tile (#B65A3A)
        [0.780, 0.420, 0.275], // sun-baked terracotta (#C76B46)
        [0.557, 0.373, 0.259], // warm cedar (#8E5F42)
        [0.310, 0.388, 0.322], // olive slate (#4F6352)
        [0.325, 0.380, 0.431], // coastal slate (#53616E)
    ],
    foliage: [
        [0.184, 0.369, 0.220], // deep cypress (#2F5E38)
        [0.353, 0.455, 0.259], // olive leaf (#5A7442)
        [0.286, 0.478, 0.239], // sunlit meadow (#497A3D)
        [0.420, 0.518, 0.329], // sage scrub (#6B8454)
    ],
    coastal_water: [0.290, 0.561, 0.639], // #4A8FA3
    cobble: [0.790, 0.740, 0.650],
    bike_lane: [0.745, 0.420, 0.305],
    golden_sun: [1.070, 1.020, 0.930],
    cool_shadow: [0.640, 0.690, 0.810],
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mediterranean_colors_are_valid_srgb_and_coastal_water_matches_hex() {
        for c in MEDITERRANEAN
            .plaster
            .iter()
            .chain(MEDITERRANEAN.roofs.iter())
            .chain(MEDITERRANEAN.foliage.iter())
        {
            assert!(c.iter().all(|v| (0.0..=1.0).contains(v)));
        }
        // #4A8FA3 = (74/255, 143/255, 163/255) ~= (0.290, 0.561, 0.639)
        assert!((MEDITERRANEAN.coastal_water[0] - 74.0 / 255.0).abs() < 0.005);
        assert!((MEDITERRANEAN.coastal_water[1] - 143.0 / 255.0).abs() < 0.005);
        assert!((MEDITERRANEAN.coastal_water[2] - 163.0 / 255.0).abs() < 0.005);
        assert_eq!(MEDITERRANEAN.plaster_for(0), MEDITERRANEAN.plaster[0]);
        assert_eq!(MEDITERRANEAN.roof_for(6), MEDITERRANEAN.roofs[1]);
        assert_eq!(MEDITERRANEAN.foliage_for(5), MEDITERRANEAN.foliage[1]);
    }
}
