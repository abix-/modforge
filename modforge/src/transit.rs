//! Public Transit & Coastal Mobility (`Utopia Transit 2`):
//! - Grid-powered looping **Town Tram** with sheltered stops (halts cleanly when town power drops).
//! - Scheduled edge **Regional Train Station** bringing visitors, market vendors, and co-op arrivals.
//! - Rideable **Riverfront Rowboats** docked along the coastal pier (full player & NPC parity).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TramStop {
    pub name: String,
    pub pos: [f32; 2],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TownTram {
    pub stops: Vec<TramStop>,
    pub current_stop: usize,
    pub segment_t: f32,
    pub dwell_secs: f32,
    pub speed_mps: f32,
    pub powered: bool,
    pub passengers: Vec<u64>,
}

impl Default for TownTram {
    fn default() -> Self {
        Self {
            stops: vec![
                TramStop {
                    name: "North Plaza Stop".into(),
                    pos: [0.0, -34.0],
                },
                TramStop {
                    name: "Bakery Corner Stop".into(),
                    pos: [34.0, 0.0],
                },
                TramStop {
                    name: "South Market Stop".into(),
                    pos: [0.0, 34.0],
                },
                TramStop {
                    name: "Town Hall West Stop".into(),
                    pos: [-34.0, 0.0],
                },
            ],
            current_stop: 0,
            segment_t: 0.0,
            dwell_secs: 4.0,
            speed_mps: 6.5,
            powered: true,
            passengers: Vec::new(),
        }
    }
}

impl TownTram {
    pub fn pose(&self) -> ([f32; 2], f32) {
        if self.stops.is_empty() {
            return ([0.0, 0.0], 0.0);
        }
        let a = self.stops[self.current_stop % self.stops.len()].pos;
        let b = self.stops[(self.current_stop + 1) % self.stops.len()].pos;
        let t = self.segment_t.clamp(0.0, 1.0);
        let x = a[0] + (b[0] - a[0]) * t;
        let z = a[1] + (b[1] - a[1]) * t;
        let yaw = (b[0] - a[0]).atan2(b[1] - a[1]);
        ([x, z], yaw)
    }

    pub fn is_at_stop(&self) -> bool {
        self.dwell_secs > 0.0
    }

    pub fn board(&mut self, actor_id: u64) -> bool {
        if self.passengers.len() >= 12 || self.passengers.contains(&actor_id) {
            return false;
        }
        self.passengers.push(actor_id);
        true
    }

    pub fn disembark(&mut self, actor_id: u64) -> bool {
        let before = self.passengers.len();
        self.passengers.retain(|&id| id != actor_id);
        self.passengers.len() != before
    }

    /// Advance the tram by `dt` seconds. Halts immediately on the tracks if `grid_powered == false`.
    pub fn step(&mut self, dt: f32, grid_powered: bool) {
        self.powered = grid_powered;
        if !grid_powered || self.stops.len() < 2 || dt <= 0.0 {
            return;
        }
        if self.dwell_secs > 0.0 {
            self.dwell_secs = (self.dwell_secs - dt).max(0.0);
            return;
        }
        let a = self.stops[self.current_stop % self.stops.len()].pos;
        let b = self.stops[(self.current_stop + 1) % self.stops.len()].pos;
        let seg_len = ((b[0] - a[0]).hypot(b[1] - a[1])).max(1.0);
        self.segment_t += (self.speed_mps * dt) / seg_len;
        if self.segment_t >= 1.0 {
            self.segment_t = 0.0;
            self.current_stop = (self.current_stop + 1) % self.stops.len();
            self.dwell_secs = 5.0;
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RegionalTrain {
    pub station_pos: [f32; 2],
    pub arrival_hours: Vec<f32>,
    pub docked: bool,
    pub last_arrival_slot: u32,
    pub total_visitors_arrived: u32,
    pub offset_along_track: f32,
}

impl Default for RegionalTrain {
    fn default() -> Self {
        Self {
            station_pos: [-135.0, -110.0],
            arrival_hours: vec![8.0, 13.0, 18.0],
            docked: false,
            last_arrival_slot: 0,
            total_visitors_arrived: 0,
            offset_along_track: -140.0,
        }
    }
}

impl RegionalTrain {
    pub fn step(&mut self, day_index: u32, hour_of_day: f32, dt: f32) -> Option<u32> {
        let mut active_slot: Option<u32> = None;
        for (idx, &h) in self.arrival_hours.iter().enumerate() {
            if (hour_of_day - h).abs() <= 0.35 {
                active_slot = Some(day_index.saturating_mul(10) + idx as u32 + 1);
                break;
            }
        }
        let target_offset = if active_slot.is_some() { 0.0 } else { -140.0 };
        let diff = target_offset - self.offset_along_track;
        let max_step = 24.0 * dt.max(0.0);
        if diff.abs() <= max_step {
            self.offset_along_track = target_offset;
        } else {
            self.offset_along_track += diff.signum() * max_step;
        }
        self.docked = self.offset_along_track.abs() < 1.5 && active_slot.is_some();
        if self.docked
            && let Some(slot) = active_slot
            && slot != self.last_arrival_slot
        {
            self.last_arrival_slot = slot;
            let arrived = 3;
            self.total_visitors_arrived = self.total_visitors_arrived.saturating_add(arrived);
            return Some(arrived);
        }
        None
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RiverRowboat {
    pub id: u32,
    pub pos: [f32; 2],
    pub yaw: f32,
    pub rider_actor_id: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TransitNetwork {
    pub tram: TownTram,
    pub regional_train: RegionalTrain,
    pub rowboats: Vec<RiverRowboat>,
}

impl Default for TransitNetwork {
    fn default() -> Self {
        Self {
            tram: TownTram::default(),
            regional_train: RegionalTrain::default(),
            rowboats: vec![
                RiverRowboat {
                    id: 1,
                    pos: [162.0, 22.0],
                    yaw: 0.0,
                    rider_actor_id: None,
                },
                RiverRowboat {
                    id: 2,
                    pos: [162.0, 30.0],
                    yaw: 0.0,
                    rider_actor_id: None,
                },
                RiverRowboat {
                    id: 3,
                    pos: [162.0, 38.0],
                    yaw: 0.0,
                    rider_actor_id: None,
                },
            ],
        }
    }
}

impl TransitNetwork {
    pub fn step(
        &mut self,
        dt: f32,
        day_index: u32,
        hour_of_day: f32,
        tram_powered: bool,
    ) -> Option<u32> {
        self.tram.step(dt, tram_powered);
        self.regional_train.step(day_index, hour_of_day, dt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tram_loops_when_powered_and_halts_cleanly_on_blackout() {
        let mut net = TransitNetwork::default();
        net.tram.dwell_secs = 0.0;
        let before = net.tram.pose().0;
        net.step(1.0, 1, 8.0, true);
        let after_powered = net.tram.pose().0;
        assert_ne!(before, after_powered);

        net.step(2.0, 1, 8.0, false);
        assert!(!net.tram.powered);
        assert_eq!(after_powered, net.tram.pose().0);
    }

    #[test]
    fn regional_train_arrives_on_schedule_and_brings_visitors() {
        let mut train = RegionalTrain::default();
        let mut arrived = None;
        for _ in 0..20 {
            if let Some(n) = train.step(1, 8.0, 0.5) {
                arrived = Some(n);
            }
        }
        assert_eq!(arrived, Some(3));
        assert!(train.docked);
        assert_eq!(train.total_visitors_arrived, 3);
    }
}
