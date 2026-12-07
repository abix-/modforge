//! Waypoint Beacons, Supply-Drop Flares & Perimeter Tripwire Alarms (`Beacon 1`).
//!
//! Craftable survival signaling gear: drop named map beacons for boarded-house
//! or monument runs, toss colored smoke flares to summon supply drops or
//! alien-show Whale Sponsors, and wire tripwire alarms that ping your HUD
//! with endless incremental `signal_tier` range scaling (`1..infinity`).

use serde::{Deserialize, Serialize};

/// Archetype of a deployed survival beacon or signal device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BeaconKind {
    MapWaypoint,
    SupplyFlare,
    PerimeterAlarm,
    DistressTransponder,
}

/// One placed beacon or triggered signal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SignalBeacon {
    pub id: String,
    pub kind: BeaconKind,
    pub label: String,
    pub at: [f32; 2],
    pub signal_tier: u32,
    pub active: bool,
    pub alerts_triggered: u32,
}

impl SignalBeacon {
    pub fn deploy(id: impl Into<String>, kind: BeaconKind, label: impl Into<String>, at: [f32; 2]) -> Self {
        Self {
            id: id.into(),
            kind,
            label: label.into(),
            at,
            signal_tier: 1,
            active: true,
            alerts_triggered: 0,
        }
    }

    /// Endless incremental broadcast range upgrade (+35% range per tier).
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.signal_tier = self.signal_tier.saturating_add(tiers);
    }

    /// Broadcast / detection radius in metres.
    pub fn range_m(&self) -> f32 {
        let base = match self.kind {
            BeaconKind::PerimeterAlarm => 25.0,
            BeaconKind::MapWaypoint => 250.0,
            BeaconKind::SupplyFlare => 400.0,
            BeaconKind::DistressTransponder => 600.0,
        };
        base * (1.0 + (self.signal_tier.saturating_sub(1) as f32) * 0.35)
    }

    /// Check if an intruder at `pos` trips this perimeter alarm.
    pub fn check_intruder(&mut self, pos: [f32; 2]) -> bool {
        if !self.active || self.kind != BeaconKind::PerimeterAlarm {
            return false;
        }
        let dist = (self.at[0] - pos[0]).hypot(self.at[1] - pos[1]);
        if dist <= self.range_m() {
            self.alerts_triggered = self.alerts_triggered.saturating_add(1);
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perimeter_alarm_and_signal_beacon_scale_range_endlessly() {
        let mut alarm = SignalBeacon::deploy("a1", BeaconKind::PerimeterAlarm, "North Hatch", [0.0, 0.0]);
        assert!(!alarm.check_intruder([40.0, 0.0]));

        alarm.upgrade_incremental(4);
        assert!(alarm.range_m() > 55.0);
        assert!(alarm.check_intruder([40.0, 0.0]));
        assert_eq!(alarm.alerts_triggered, 1);
    }
}
