//! Weather (topside todo 21; authority.md "Weather": per-biome weather
//! events driven by the storyteller, distinct from the big storm). Each
//! game hour each biome's weather is rolled from its table by Randy
//! Random's rule: by chance alone, never by how anyone is doing, seeded
//! by the world, the hour and the biome, so every tick is a pure result.
//! The weather changes the air (modforge exposure), adds radiation, and
//! closes in how far one sees. Every number is Claude's, for the
//! operator to change.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Weather {
    Clear,
    Rain,
    Fog,
    HeatWave,
    ColdSnap,
    RadiationStorm,
}

impl Weather {
    /// A weather by the name a biome's table gives it (any case).
    pub fn from_name(name: &str) -> Option<Weather> {
        [
            Weather::Clear,
            Weather::Rain,
            Weather::Fog,
            Weather::HeatWave,
            Weather::ColdSnap,
            Weather::RadiationStorm,
        ]
        .into_iter()
        .find(|w| w.name().eq_ignore_ascii_case(name))
    }

    pub fn name(self) -> &'static str {
        match self {
            Weather::Clear => "Clear",
            Weather::Rain => "Rain",
            Weather::Fog => "Fog",
            Weather::HeatWave => "Heat wave",
            Weather::ColdSnap => "Cold snap",
            Weather::RadiationStorm => "Radiation storm",
        }
    }

    /// What it adds to the air, degrees C.
    pub fn air(self) -> f32 {
        match self {
            Weather::Clear | Weather::RadiationStorm => 0.0,
            Weather::Rain => -5.0,
            Weather::Fog => -2.0,
            Weather::HeatWave => 25.0,
            Weather::ColdSnap => -25.0,
        }
    }

    /// The radiation it gives in the open, a game second.
    pub fn radiation(self) -> f32 {
        if self == Weather::RadiationStorm {
            0.8
        } else {
            0.0
        }
    }

    /// How far one sees in it, metres (None: as far as the world lets).
    pub fn sight(self) -> Option<f32> {
        match self {
            Weather::Fog => Some(25.0),
            Weather::Rain => Some(80.0),
            Weather::RadiationStorm => Some(60.0),
            _ => None,
        }
    }
}

/// The weather for one game hour in one biome, from its table (each
/// weather with its weight). An empty table is always clear.
pub fn roll(table: &[(Weather, u32)], seed: u64, hour: u64, biome: &str) -> Weather {
    let total: u32 = table.iter().map(|(_, w)| *w).sum();
    if total == 0 {
        return Weather::Clear;
    }
    let mut h = seed ^ hour.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    for b in biome.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    h ^= h >> 31;
    h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^= h >> 29;
    let mut pick = (h % total as u64) as u32;
    for (weather, weight) in table {
        if pick < *weight {
            return *weather;
        }
        pick -= weight;
    }
    Weather::Clear
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AtmosphereInput {
    pub day_fraction: f32,
    pub night_enabled: bool,
    pub weather: Weather,
    pub foreshadow_amber: f32,
    pub foreshadow_darkness: f32,
    pub storm_sky_rgb: [f32; 3],
    pub viewer_y: f32,
    pub horizon_m: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AtmosphereState {
    pub sun_dir: [f32; 3],
    pub moon_dir: [f32; 3],
    pub active_light_dir: [f32; 3],
    pub sun_elev: f32,
    pub sun_color_rgb: [f32; 3],
    pub sun_illuminance: f32,
    pub ambient_color_rgb: [f32; 3],
    pub ambient_brightness: f32,
    pub sky_rgb: [f32; 3],
    pub fog_color_rgb: [f32; 3],
    pub fog_bounds: Option<(f32, f32)>,
}

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len_sq = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if len_sq > 1e-12 && len_sq.is_finite() {
        let inv = len_sq.sqrt().recip();
        [v[0] * inv, v[1] * inv, v[2] * inv]
    } else {
        [0.0, 1.0, 0.0]
    }
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn scale3(c: [f32; 3], s: f32) -> [f32; 3] {
    [
        (c[0] * s).clamp(0.0, 1.0),
        (c[1] * s).clamp(0.0, 1.0),
        (c[2] * s).clamp(0.0, 1.0),
    ]
}

impl AtmosphereState {
    pub fn compute(input: AtmosphereInput) -> Self {
        let frac = if input.night_enabled && input.day_fraction.is_finite() {
            input.day_fraction
        } else {
            0.42
        };
        let angle = (frac - 0.18) * std::f32::consts::TAU;
        let sun_dir = normalize3([angle.cos(), angle.sin(), 0.28]);
        let moon_dir = normalize3([-angle.cos(), -angle.sin(), -0.22]);
        let sun_elev = sun_dir[1];
        let active_light_dir = if sun_elev >= -0.05 { sun_dir } else { moon_dir };

        let daylight = ((sun_elev + 0.12) / 0.35).clamp(0.0, 1.0);
        let golden = (1.0 - (sun_elev / 0.28).abs()).clamp(0.0, 1.0);

        let mut sun_illuminance = 1_200.0 + daylight * 9_800.0;
        let mut ambient_brightness = 140.0 + daylight * 340.0;

        let mut sun_color_rgb = if sun_elev >= -0.05 {
            lerp3([1.0, 0.97, 0.92], [1.0, 0.76, 0.48], golden)
        } else {
            [0.62, 0.74, 0.96]
        };

        let ambient_base = lerp3([0.32, 0.42, 0.64], [0.82, 0.88, 0.96], daylight);
        let ambient_color_rgb = lerp3(ambient_base, [0.96, 0.76, 0.56], golden * 0.35);

        match input.weather {
            Weather::Rain | Weather::Fog => {
                sun_illuminance *= 0.62;
                ambient_brightness *= 0.82;
            }
            Weather::RadiationStorm => {
                sun_illuminance *= 0.45;
                ambient_brightness *= 0.72;
                sun_color_rgb = [0.72, 0.84, 0.56];
            }
            Weather::Clear | Weather::HeatWave | Weather::ColdSnap => {}
        }

        let dark = if input.foreshadow_darkness.is_finite() {
            input.foreshadow_darkness.clamp(0.0, 0.85)
        } else {
            0.0
        };
        let amber = if input.foreshadow_amber.is_finite() {
            input.foreshadow_amber.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let dim = (1.0 - dark * 0.55).clamp(0.35, 1.0);
        sun_illuminance *= dim;
        ambient_brightness *= (1.0 - dark * 0.35).clamp(0.45, 1.0);

        if input.viewer_y.is_finite() && input.viewer_y < -1.2 {
            sun_illuminance *= 0.22;
            ambient_brightness = ambient_brightness.min(210.0);
        }

        let night_sky = [0.06, 0.09, 0.18];
        let day_sky = [0.42, 0.68, 0.94];
        let mut sky_rgb = lerp3(night_sky, day_sky, daylight);
        sky_rgb = lerp3(sky_rgb, [0.86, 0.54, 0.34], golden * 0.45);
        match input.weather {
            Weather::Rain | Weather::Fog => {
                sky_rgb = lerp3(
                    sky_rgb,
                    scale3([0.48, 0.54, 0.60], 0.35 + 0.65 * daylight),
                    0.45,
                );
            }
            Weather::RadiationStorm => {
                sky_rgb = lerp3(
                    sky_rgb,
                    scale3([0.40, 0.48, 0.30], 0.35 + 0.65 * daylight),
                    0.55,
                );
            }
            Weather::HeatWave => {
                sky_rgb = lerp3(
                    sky_rgb,
                    scale3([0.92, 0.80, 0.62], 0.40 + 0.60 * daylight),
                    0.25,
                );
            }
            Weather::ColdSnap => {
                sky_rgb = lerp3(
                    sky_rgb,
                    scale3([0.72, 0.82, 0.94], 0.40 + 0.60 * daylight),
                    0.25,
                );
            }
            Weather::Clear => {}
        }
        sky_rgb = lerp3(sky_rgb, input.storm_sky_rgb, amber);
        sky_rgb = scale3(sky_rgb, 1.0 - dark * 0.35);

        let weather_fog = match input.weather {
            Weather::Clear => sky_rgb,
            Weather::Rain => scale3([0.46, 0.52, 0.58], 0.35 + 0.65 * daylight),
            Weather::Fog => scale3([0.72, 0.76, 0.80], 0.35 + 0.65 * daylight),
            Weather::HeatWave => scale3([0.92, 0.82, 0.66], 0.35 + 0.65 * daylight),
            Weather::ColdSnap => scale3([0.76, 0.84, 0.94], 0.35 + 0.65 * daylight),
            Weather::RadiationStorm => scale3([0.44, 0.54, 0.32], 0.35 + 0.65 * daylight),
        };
        let fog_color_rgb = scale3(
            lerp3(weather_fog, input.storm_sky_rgb, amber * 0.65),
            1.0 - dark * 0.35,
        );

        let horizon = if input.horizon_m.is_finite() {
            input.horizon_m.max(20.0)
        } else {
            180.0
        };
        let base_bounds = match input.weather {
            Weather::Clear => Some((horizon * 0.72, horizon * 1.18)),
            Weather::HeatWave | Weather::ColdSnap => Some((36.0, 180.0)),
            _ => input.weather.sight().map(|far| (far * 0.2, far)),
        };
        let tighten = (1.0 - dark * 0.45).clamp(0.45, 1.0);
        let fog_bounds = base_bounds.map(|(near, far)| {
            let n = near * tighten;
            let f = (far * tighten).max(n + 1.0);
            (n, f)
        });

        Self {
            sun_dir,
            moon_dir,
            active_light_dir,
            sun_elev,
            sun_color_rgb,
            sun_illuminance,
            ambient_color_rgb,
            ambient_brightness,
            sky_rgb,
            fog_color_rgb,
            fog_bounds,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_input() -> AtmosphereInput {
        AtmosphereInput {
            day_fraction: 0.42,
            night_enabled: true,
            weather: Weather::Clear,
            foreshadow_amber: 0.0,
            foreshadow_darkness: 0.0,
            storm_sky_rgb: [0.35, 0.24, 0.16],
            viewer_y: 1.5,
            horizon_m: 200.0,
        }
    }

    #[test]
    fn the_same_hour_rolls_the_same_and_the_table_is_followed() {
        let table = [(Weather::Clear, 1), (Weather::Fog, 1)];
        assert_eq!(roll(&table, 7, 3, "forest"), roll(&table, 7, 3, "forest"));
        let seen: std::collections::HashSet<Weather> =
            (0..50).map(|h| roll(&table, 7, h, "forest")).collect();
        assert_eq!(seen.len(), 2, "both weathers come in 50 hours");
        assert_eq!(roll(&[], 7, 3, "forest"), Weather::Clear);
    }

    #[test]
    fn atmosphere_compute_is_deterministic() {
        let input = sample_input();
        let a = AtmosphereState::compute(input);
        let b = AtmosphereState::compute(input);
        assert_eq!(a, b);
    }

    #[test]
    fn atmosphere_underground_dimming_attenuates_sun_and_caps_ambient() {
        let surface = AtmosphereState::compute(sample_input());
        let mut under_in = sample_input();
        under_in.viewer_y = -4.0;
        let under = AtmosphereState::compute(under_in);
        assert!(under.sun_illuminance < surface.sun_illuminance * 0.25);
        assert!(under.ambient_brightness <= 210.0);
    }

    #[test]
    fn atmosphere_weather_dimming_and_radiation_tint() {
        let clear = AtmosphereState::compute(sample_input());
        let mut rain_in = sample_input();
        rain_in.weather = Weather::Rain;
        let rain = AtmosphereState::compute(rain_in);
        assert!(rain.sun_illuminance < clear.sun_illuminance);
        assert!(rain.ambient_brightness < clear.ambient_brightness);

        let mut rad_in = sample_input();
        rad_in.weather = Weather::RadiationStorm;
        let rad = AtmosphereState::compute(rad_in);
        assert!(rad.sun_illuminance < rain.sun_illuminance);
        assert_eq!(rad.sun_color_rgb, [0.72, 0.84, 0.56]);
    }

    #[test]
    fn atmosphere_fog_bounds_match_weather_and_tighten_with_darkness() {
        let clear = AtmosphereState::compute(sample_input());
        let (cn, cf) = clear.fog_bounds.expect("clear fog bounds");
        assert!(
            (cn - 144.0).abs() < 1e-3 && (cf - 236.0).abs() < 1e-3,
            "got ({cn}, {cf})"
        );

        let mut fog_in = sample_input();
        fog_in.weather = Weather::Fog;
        let fog = AtmosphereState::compute(fog_in);
        assert_eq!(fog.fog_bounds, Some((5.0, 25.0)));

        let mut heat_in = sample_input();
        heat_in.weather = Weather::HeatWave;
        let heat = AtmosphereState::compute(heat_in);
        assert_eq!(heat.fog_bounds, Some((36.0, 180.0)));

        let mut dark_in = sample_input();
        dark_in.foreshadow_darkness = 0.8;
        let dark = AtmosphereState::compute(dark_in);
        let (cn, cf) = clear.fog_bounds.expect("clear fog bounds");
        let (dn, df) = dark.fog_bounds.expect("dark fog bounds");
        assert!(dn < cn && df < cf);
    }
}
