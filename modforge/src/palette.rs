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
    /// Foundation plinth tones (warm limestone, fieldstone, sandstone, weathered slate).
    pub foundations: [[f32; 3]; 4],
    /// Contrasting stone/timber cornice, pilaster, and doorway trim tones.
    pub trims: [[f32; 3]; 4],
    /// Mediterranean shutter tones (olive, slate blue, ochre, terracotta, cedar).
    pub shutters: [[f32; 3]; 5],
    /// Storefront awning tones (cafe burgundy, diner teal, bakery terracotta, hardware forest, clinic navy).
    pub awnings: [[f32; 3]; 5],
    /// Rich dark wood and painted fascia signboard backing tones.
    pub signboards: [[f32; 3]; 4],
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

    pub const fn foundation_for(&self, seed: u64) -> [f32; 3] {
        self.foundations[(seed as usize) % self.foundations.len()]
    }

    pub const fn trim_for(&self, seed: u64) -> [f32; 3] {
        self.trims[(seed as usize) % self.trims.len()]
    }

    pub const fn shutter_for(&self, seed: u64) -> [f32; 3] {
        self.shutters[(seed as usize) % self.shutters.len()]
    }

    pub const fn awning_for(&self, seed: u64) -> [f32; 3] {
        self.awnings[(seed as usize) % self.awnings.len()]
    }

    pub const fn signboard_for(&self, seed: u64) -> [f32; 3] {
        self.signboards[(seed as usize) % self.signboards.len()]
    }
}

/// Shared exterior architectural grammar proportions (in meters) for buildings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BuildingGrammar {
    pub foundation_h: f32,
    pub foundation_out: f32,
    pub pilaster_w: f32,
    pub pilaster_out: f32,
    pub belt_h: f32,
    pub belt_out: f32,
    pub house_eaves: f32,
    pub shop_eaves: f32,
}

impl BuildingGrammar {
    pub const DEFAULT: Self = Self {
        foundation_h: 0.42,
        foundation_out: 0.055,
        pilaster_w: 0.14,
        pilaster_out: 0.045,
        belt_h: 0.11,
        belt_out: 0.045,
        house_eaves: 0.24,
        shop_eaves: 0.12,
    };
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
    foundations: [
        [0.678, 0.643, 0.580], // warm limestone plinth (#ADA494)
        [0.561, 0.533, 0.486], // Mediterranean fieldstone (#8F887C)
        [0.694, 0.608, 0.482], // weathered sandstone (#B19B7B)
        [0.431, 0.455, 0.478], // weathered slate (#6E747A)
    ],
    trims: [
        [0.847, 0.808, 0.737], // dressed travertine (#D8CEBC)
        [0.765, 0.714, 0.624], // carved sandstone (#C3B69F)
        [0.486, 0.341, 0.235], // warm timber (#7C573C)
        [0.369, 0.263, 0.192], // aged walnut timber (#5E4331)
    ],
    shutters: [
        [0.349, 0.443, 0.329], // Mediterranean olive (#597154)
        [0.333, 0.467, 0.545], // coastal slate blue (#55778B)
        [0.776, 0.588, 0.286], // shutter ochre (#C69649)
        [0.706, 0.380, 0.267], // shutter terracotta (#B46144)
        [0.518, 0.345, 0.231], // oiled cedar (#84583B)
    ],
    awnings: [
        [0.545, 0.184, 0.224], // cafe burgundy (#8B2F39)
        [0.165, 0.471, 0.490], // diner teal (#2A787D)
        [0.749, 0.384, 0.251], // bakery terracotta (#BF6240)
        [0.184, 0.376, 0.267], // hardware forest (#2F6044)
        [0.169, 0.255, 0.396], // clinic navy (#2B4165)
    ],
    signboards: [
        [0.243, 0.169, 0.125], // dark walnut wood (#3E2B20)
        [0.161, 0.220, 0.196], // deep botanical fascia (#293832)
        [0.157, 0.200, 0.282], // painted navy fascia (#283348)
        [0.310, 0.161, 0.153], // deep wine fascia (#4F2927)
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
            .chain(MEDITERRANEAN.foundations.iter())
            .chain(MEDITERRANEAN.trims.iter())
            .chain(MEDITERRANEAN.shutters.iter())
            .chain(MEDITERRANEAN.awnings.iter())
            .chain(MEDITERRANEAN.signboards.iter())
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

    #[test]
    fn mediterranean_architectural_helpers_index_deterministically_and_wrap() {
        assert_eq!(MEDITERRANEAN.foundation_for(0), MEDITERRANEAN.foundations[0]);
        assert_eq!(MEDITERRANEAN.foundation_for(4), MEDITERRANEAN.foundations[0]);
        assert_eq!(MEDITERRANEAN.foundation_for(5), MEDITERRANEAN.foundations[1]);

        assert_eq!(MEDITERRANEAN.trim_for(0), MEDITERRANEAN.trims[0]);
        assert_eq!(MEDITERRANEAN.trim_for(4), MEDITERRANEAN.trims[0]);
        assert_eq!(MEDITERRANEAN.trim_for(7), MEDITERRANEAN.trims[3]);

        assert_eq!(MEDITERRANEAN.shutter_for(0), MEDITERRANEAN.shutters[0]);
        assert_eq!(MEDITERRANEAN.shutter_for(5), MEDITERRANEAN.shutters[0]);
        assert_eq!(MEDITERRANEAN.shutter_for(8), MEDITERRANEAN.shutters[3]);

        assert_eq!(MEDITERRANEAN.awning_for(0), MEDITERRANEAN.awnings[0]);
        assert_eq!(MEDITERRANEAN.awning_for(5), MEDITERRANEAN.awnings[0]);
        assert_eq!(MEDITERRANEAN.awning_for(9), MEDITERRANEAN.awnings[4]);

        assert_eq!(MEDITERRANEAN.signboard_for(0), MEDITERRANEAN.signboards[0]);
        assert_eq!(MEDITERRANEAN.signboard_for(4), MEDITERRANEAN.signboards[0]);
        assert_eq!(MEDITERRANEAN.signboard_for(6), MEDITERRANEAN.signboards[2]);

        let seed = 0x9E37_79B9_7F4A_7C15_u64;
        assert_eq!(
            MEDITERRANEAN.foundation_for(seed),
            MEDITERRANEAN.foundation_for(seed)
        );
        assert_eq!(MEDITERRANEAN.trim_for(seed), MEDITERRANEAN.trim_for(seed));
        assert_eq!(
            MEDITERRANEAN.shutter_for(seed),
            MEDITERRANEAN.shutter_for(seed)
        );
        assert_eq!(
            MEDITERRANEAN.awning_for(seed),
            MEDITERRANEAN.awning_for(seed)
        );
        assert_eq!(
            MEDITERRANEAN.signboard_for(seed),
            MEDITERRANEAN.signboard_for(seed)
        );
    }

    #[test]
    fn building_grammar_default_invariants() {
        let g = BuildingGrammar::DEFAULT;
        let dims = [
            g.foundation_h,
            g.foundation_out,
            g.pilaster_w,
            g.pilaster_out,
            g.belt_h,
            g.belt_out,
            g.house_eaves,
            g.shop_eaves,
        ];
        assert!(dims.iter().all(|v| v.is_finite() && *v > 0.0));
        assert!(g.foundation_out > g.pilaster_out);
        assert_eq!(g.belt_out, g.pilaster_out);
        assert!(g.house_eaves > g.shop_eaves);
        assert!(g.foundation_h > g.belt_h);
    }
}
