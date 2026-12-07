//! Home & bunker interior emergencies (`home_hazards.rs`).
//!
//! Covers `Events 5` ("trouble at home"): electrical short-circuit fires,
//! contagious sickness outbreaks, bottom-floor flooding & bilge pumping, and
//! ventilation/CO2 spikes.

use serde::{Deserialize, Serialize};

/// Active domestic/bunker emergency kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HomeHazardKind {
    ShortCircuitFire,
    ContagiousSickness,
    BottomFloorFlood,
    VentilationFailure,
}

/// One live interior hazard inside a bunker or house.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HomeHazard {
    pub kind: HomeHazardKind,
    pub floor: i32,
    pub severity: f32,
    pub mitigated: bool,
}

/// Tracker for active interior hazards.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HomeHazardBoard {
    pub hazards: Vec<HomeHazard>,
}

impl HomeHazardBoard {
    pub fn trigger(&mut self, kind: HomeHazardKind, floor: i32, severity: f32) {
        self.hazards.push(HomeHazard {
            kind,
            floor,
            severity: severity.clamp(0.1, 10.0),
            mitigated: false,
        });
    }

    /// Repair / extinguish / pump out the first matching hazard.
    pub fn mitigate(&mut self, kind: HomeHazardKind, work: f32) -> bool {
        let Some(h) = self.hazards.iter_mut().find(|h| h.kind == kind && !h.mitigated) else {
            return false;
        };
        h.severity = (h.severity - work.max(0.0)).max(0.0);
        if h.severity <= 0.01 {
            h.mitigated = true;
            true
        } else {
            false
        }
    }

    /// Escalate unmitigated hazards slightly each tick and prune resolved ones.
    pub fn tick(&mut self, dt_hours: f32) {
        for h in &mut self.hazards {
            if !h.mitigated {
                h.severity = (h.severity + dt_hours * 0.15).min(10.0);
            }
        }
        self.hazards.retain(|h| !h.mitigated);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_hazards_escalate_until_mitigated() {
        let mut board = HomeHazardBoard::default();
        board.trigger(HomeHazardKind::BottomFloorFlood, -2, 1.5);
        board.tick(2.0);
        assert!(board.hazards[0].severity > 1.5);
        assert!(board.mitigate(HomeHazardKind::BottomFloorFlood, 5.0));
        board.tick(0.1);
        assert!(board.hazards.is_empty());
    }
}
