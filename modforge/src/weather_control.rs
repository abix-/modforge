//! Geo-Engineering, Storm Dampeners & Alien Weather Towers (`weather_control.rs`).
//!
//! Pure engine-agnostic atmospheric control layer: factions construct power-hungry
//! storm dampener pylons to shield a district or alien weather arrays to steer
//! storms toward rival bunkers.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Role of a weather-control structure.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeatherArrayKind {
    StormDampener,
    LightningAttractor,
    StormWeaponizer,
}

/// One deployed atmospheric control array.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WeatherArray {
    pub id: u64,
    pub owner: String,
    pub district: String,
    pub kind: WeatherArrayKind,
    pub power_output: f32,
    pub online: bool,
}

/// Complete weather-control grid.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WeatherControlGrid {
    pub next_id: u64,
    pub arrays: BTreeMap<u64, WeatherArray>,
}

impl WeatherControlGrid {
    pub fn build_array(
        &mut self,
        owner: impl Into<String>,
        district: impl Into<String>,
        kind: WeatherArrayKind,
        power_output: f32,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.arrays.insert(
            id,
            WeatherArray {
                id,
                owner: owner.into(),
                district: district.into(),
                kind,
                power_output: power_output.clamp(0.1, 1.0),
                online: true,
            },
        );
        id
    }

    pub fn set_online(&mut self, id: u64, online: bool) {
        if let Some(a) = self.arrays.get_mut(&id) {
            a.online = online;
        }
    }

    /// Compute the net storm severity multiplier for `district` (0.25..=2.0).
    pub fn district_storm_multiplier(&self, district: &str) -> f32 {
        let mut mult = 1.0f32;
        for a in self.arrays.values() {
            if !a.online || a.district != district {
                continue;
            }
            match a.kind {
                WeatherArrayKind::StormDampener => mult -= a.power_output * 0.5,
                WeatherArrayKind::StormWeaponizer => mult += a.power_output * 0.6,
                WeatherArrayKind::LightningAttractor => {}
            }
        }
        mult.clamp(0.25, 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storm_dampeners_soften_storms_and_weaponizers_amplify_them() {
        let mut grid = WeatherControlGrid::default();
        let d = grid.build_array("player", "town", WeatherArrayKind::StormDampener, 0.8);
        assert!(grid.district_storm_multiplier("town") < 0.7);

        let _w = grid.build_array("alien_network", "bunker_east", WeatherArrayKind::StormWeaponizer, 1.0);
        assert!(grid.district_storm_multiplier("bunker_east") >= 1.5);

        grid.set_online(d, false);
        assert!((grid.district_storm_multiplier("town") - 1.0).abs() < 1e-5);
    }
}
