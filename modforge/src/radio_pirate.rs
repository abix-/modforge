//! Pirate Radio Stations, Propaganda & Signal Triangulation (`radio_pirate.rs`).
//!
//! Pure engine-agnostic rebel broadcasting layer: run illicit transmitters
//! that shift district morale or expose alien secrets while faction hunter
//! teams gradually triangulate your signal unless you relocate.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One active pirate radio transmitter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PirateStation {
    pub id: u64,
    pub callsign: String,
    pub operator: String,
    pub district: String,
    pub power_watts: f32,
    /// Triangulation progress (0.0..=1.0). At 1.0, enforcers pinpoint the site!
    pub triangulation: f32,
    pub raided: bool,
}

/// Complete pirate broadcast registry.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PirateBroadcastBoard {
    pub next_id: u64,
    pub stations: BTreeMap<u64, PirateStation>,
}

impl PirateBroadcastBoard {
    pub fn start_station(
        &mut self,
        callsign: impl Into<String>,
        operator: impl Into<String>,
        district: impl Into<String>,
        power_watts: f32,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.stations.insert(
            id,
            PirateStation {
                id,
                callsign: callsign.into(),
                operator: operator.into(),
                district: district.into(),
                power_watts: power_watts.clamp(10.0, 5000.0),
                triangulation: 0.0,
                raided: false,
            },
        );
        id
    }

    /// Broadcast one propaganda/truth show; returns audience reach and whether triangulated.
    pub fn broadcast(&mut self, id: u64, hunter_intensity: f32) -> (u32, bool) {
        let Some(s) = self.stations.get_mut(&id) else {
            return (0, false);
        };
        if s.raided {
            return (0, true);
        }
        let reach = (s.power_watts * 0.4).round() as u32;
        let trace_gain = (s.power_watts / 2500.0) * hunter_intensity.clamp(0.1, 2.0) * 0.35;
        s.triangulation = (s.triangulation + trace_gain).min(1.0);
        if s.triangulation >= 1.0 {
            s.raided = true;
        }
        (reach, s.raided)
    }

    /// Relocate the mobile transmitter to reset triangulation progress.
    pub fn relocate(&mut self, id: u64, new_district: impl Into<String>) -> bool {
        let Some(s) = self.stations.get_mut(&id) else {
            return false;
        };
        if s.raided {
            return false;
        }
        s.district = new_district.into();
        s.triangulation = 0.0;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pirate_radio_reaches_listeners_and_resets_triangulation_on_relocation() {
        let mut board = PirateBroadcastBoard::default();
        let st = board.start_station("FREE-99", "player", "town", 2000.0);
        let (reach, raided) = board.broadcast(st, 1.0);
        assert!(reach >= 800);
        assert!(!raided);
        assert!(board.stations[&st].triangulation > 0.0);

        assert!(board.relocate(st, "industrial"));
        assert_eq!(board.stations[&st].triangulation, 0.0);
    }
}
