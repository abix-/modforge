//! Vehicles (topside todo 57; authority.md "Actor": "a vehicle is an
//! actor whose queue the driver fills instead of their own body's"). A
//! vehicle's def is its kind of actor plus what makes it a vehicle: how
//! much faster than walking it goes, its tank, the fuel it burns while it
//! moves (fuel in place of hunger: it burns only driven), its seats, and
//! its breakdown risk for each game minute driven, rolled by chance
//! alone from the world seed, the vehicle and the minute (Randy
//! Random's rule). Engine-free.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct VehicleDef {
    /// Times walking speed.
    pub speed: f32,
    /// Seconds of driving a full tank holds.
    pub tank: f32,
    /// Seconds of driving one can of fuel gives.
    pub per_can: f32,
    pub seats: u32,
    /// The chance in each game minute driven that it breaks down.
    pub breakdown: f32,
}

impl VehicleDef {
    pub fn needs_fuel(&self) -> bool {
        self.per_can > 0.0
    }

    pub fn operable(&self, broken: bool, fuel: f32) -> bool {
        !broken && (!self.needs_fuel() || fuel > 0.0)
    }

    /// Pedal vehicles move only with a rider. Their old saved tank value
    /// is irrelevant, including saves written after a garage visit.
    pub fn drive_fuel(&self, fuel: f32, seconds: f32) -> f32 {
        if self.needs_fuel() {
            burn(fuel, seconds, true)
        } else {
            fuel
        }
    }

    pub fn service_fuel(&self, fuel: f32, seconds: f32) -> f32 {
        if !self.needs_fuel() {
            return fuel;
        }
        fuel.max((fuel + seconds).min(self.tank))
    }
}

/// The fuel left after `dt` seconds, burnt only while moving.
pub fn burn(fuel: f32, dt: f32, moving: bool) -> f32 {
    if moving { (fuel - dt).max(0.0) } else { fuel }
}

/// The fuel after one can is put in, never past the tank.
pub fn fill(def: &VehicleDef, fuel: f32) -> f32 {
    (fuel + def.per_can).min(def.tank)
}

/// Whether the vehicle breaks down in this game minute driven.
pub fn breaks(def: &VehicleDef, seed: u64, vehicle: u64, minute: u64) -> bool {
    let mut h = seed
        ^ vehicle.wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ minute.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^= h >> 31;
    h = h.wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^= h >> 29;
    ((h % 1_000_000) as f32) < def.breakdown * 1_000_000.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VehicleKind {
    Car,
    Truck,
    Bike,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct VehicleBody {
    pub half_extents: [f32; 3], // Bevy local space where +X is forward after Facing rotation
    pub turn_rate_rad_s: f32,
    pub accel_m_s2: f32,
}

impl VehicleKind {
    pub const fn from_index(kind: u8) -> Self {
        match kind {
            1 => Self::Truck,
            2 => Self::Bike,
            _ => Self::Car,
        }
    }

    pub const fn body(self) -> VehicleBody {
        match self {
            Self::Car => VehicleBody {
                half_extents: [1.95, 0.72, 0.88],
                turn_rate_rad_s: 3.4,
                accel_m_s2: 14.0,
            },
            Self::Truck => VehicleBody {
                half_extents: [2.25, 0.82, 0.96],
                turn_rate_rad_s: 2.6,
                accel_m_s2: 10.0,
            },
            Self::Bike => VehicleBody {
                half_extents: [0.85, 0.55, 0.30],
                turn_rate_rad_s: 5.2,
                accel_m_s2: 16.0,
            },
        }
    }
}

fn wrap_angle(a: f32) -> f32 {
    if !a.is_finite() {
        return 0.0;
    }
    let tau = std::f32::consts::TAU;
    let wrapped = (a + std::f32::consts::PI).rem_euclid(tau) - std::f32::consts::PI;
    if wrapped <= -std::f32::consts::PI {
        wrapped + tau
    } else {
        wrapped
    }
}

pub fn steer_vehicle_step(
    current_yaw: f32,
    desired_move: [f32; 2],
    max_speed: f32,
    turn_rate_rad_s: f32,
    dt: f32,
) -> (f32, [f32; 2]) {
    let yaw = if current_yaw.is_finite() {
        current_yaw
    } else {
        0.0
    };
    let len_sq = desired_move[0] * desired_move[0] + desired_move[1] * desired_move[1];
    if !len_sq.is_finite()
        || len_sq <= 1e-6
        || !max_speed.is_finite()
        || max_speed <= 0.0
        || !dt.is_finite()
        || dt <= 0.0
    {
        return (yaw, [0.0, 0.0]);
    }
    let target_yaw = desired_move[1].atan2(desired_move[0]);
    let delta = wrap_angle(target_yaw - yaw);
    let max_turn = if turn_rate_rad_s.is_finite() {
        turn_rate_rad_s.max(0.0) * dt
    } else {
        0.0
    };
    let next_yaw = wrap_angle(yaw + delta.clamp(-max_turn, max_turn));
    let (sin_y, cos_y) = next_yaw.sin_cos();
    let throttle = len_sq.sqrt().min(1.0);
    let alignment = wrap_angle(target_yaw - next_yaw).cos().max(0.25);
    let speed = max_speed * throttle * alignment;
    (next_yaw, [cos_y * speed, sin_y * speed])
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaneStepResult {
    pub next_pos: [f32; 2],
    pub next_yaw: f32,
    pub reached_end: bool,
    pub forward: [f32; 2],
}

pub fn step_lane_segment(
    cur: [f32; 2],
    seg_start: [f32; 2],
    seg_end: [f32; 2],
    current_yaw: f32,
    speed: f32,
    turn_rate_rad_s: f32,
    dt: f32,
) -> LaneStepResult {
    let yaw = if current_yaw.is_finite() {
        current_yaw
    } else {
        0.0
    };
    let to_end = [seg_end[0] - cur[0], seg_end[1] - cur[1]];
    let dist_end = (to_end[0] * to_end[0] + to_end[1] * to_end[1]).sqrt();
    let seg = [seg_end[0] - seg_start[0], seg_end[1] - seg_start[1]];
    let seg_len = (seg[0] * seg[0] + seg[1] * seg[1]).sqrt();
    if !dist_end.is_finite() || dist_end < 2.2 {
        let forward = if seg_len.is_finite() && seg_len > 1e-4 {
            [seg[0] / seg_len, seg[1] / seg_len]
        } else {
            [yaw.cos(), yaw.sin()]
        };
        return LaneStepResult {
            next_pos: cur,
            next_yaw: yaw,
            reached_end: true,
            forward,
        };
    }
    let dir = [to_end[0] / dist_end, to_end[1] / dist_end];
    let (next_yaw, vel) = steer_vehicle_step(yaw, dir, speed.max(0.0), turn_rate_rad_s, dt);
    let step_x = vel[0] * dt.max(0.0);
    let step_z = vel[1] * dt.max(0.0);
    let step_len = (step_x * step_x + step_z * step_z).sqrt();
    let scale = if step_len > dist_end && step_len > 1e-6 {
        dist_end / step_len
    } else {
        1.0
    };
    let next_pos = [cur[0] + step_x * scale, cur[1] + step_z * scale];
    let rem_x = seg_end[0] - next_pos[0];
    let rem_z = seg_end[1] - next_pos[1];
    let reached_end = (rem_x * rem_x + rem_z * rem_z) < 2.2 * 2.2;
    let forward = [next_yaw.cos(), next_yaw.sin()];
    LaneStepResult {
        next_pos,
        next_yaw,
        reached_end,
        forward,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuel_burns_only_driven_and_breakdowns_follow_the_risk() {
        let def = VehicleDef {
            speed: 3.0,
            tank: 600.0,
            per_can: 200.0,
            seats: 2,
            breakdown: 0.1,
        };
        assert_eq!(burn(10.0, 1.0, false), 10.0);
        assert_eq!(burn(10.0, 1.0, true), 9.0);
        assert_eq!(burn(0.5, 1.0, true), 0.0);
        assert_eq!(fill(&def, 500.0), 600.0);
        let broke = (0..10_000).filter(|m| breaks(&def, 7, 1, *m)).count();
        assert!((800..1200).contains(&broke), "about one in ten: {broke}");
        assert_eq!(breaks(&def, 7, 1, 3), breaks(&def, 7, 1, 3));
    }

    #[test]
    fn vehicle_kind_bodies_and_from_index() {
        assert_eq!(VehicleKind::from_index(0), VehicleKind::Car);
        assert_eq!(VehicleKind::from_index(1), VehicleKind::Truck);
        assert_eq!(VehicleKind::from_index(2), VehicleKind::Bike);
        assert_eq!(VehicleKind::from_index(99), VehicleKind::Car);
        assert!(
            VehicleKind::Truck.body().half_extents[0] > VehicleKind::Car.body().half_extents[0]
        );
        assert!(VehicleKind::Bike.body().turn_rate_rad_s > VehicleKind::Car.body().turn_rate_rad_s);
    }

    #[test]
    fn steer_vehicle_step_clamps_turn_and_stops_on_zero_input() {
        let (yaw_idle, vel_idle) = steer_vehicle_step(1.2, [0.0, 0.0], 10.0, 3.0, 0.1);
        assert_eq!(yaw_idle, 1.2);
        assert_eq!(vel_idle, [0.0, 0.0]);

        let (yaw_turn, vel_turn) = steer_vehicle_step(0.0, [0.0, 1.0], 10.0, 2.0, 0.1);
        assert!((yaw_turn - 0.2).abs() < 1e-5);
        assert!(vel_turn[0] > 0.0 && vel_turn[1] > 0.0);

        // Shortest arc across +PI / -PI boundary.
        let near_pi = std::f32::consts::PI - 0.05;
        let (yaw_wrap, _) = steer_vehicle_step(near_pi, [-1.0, -0.2], 8.0, 3.0, 0.1);
        assert!(
            yaw_wrap < 0.0,
            "expected shortest-arc wrap past +PI, got {yaw_wrap}"
        );
    }

    #[test]
    fn step_lane_segment_advances_and_detects_end() {
        let step = step_lane_segment([0.0, 0.0], [0.0, 0.0], [20.0, 0.0], 0.0, 10.0, 3.4, 0.5);
        assert!(!step.reached_end);
        assert!((step.next_pos[0] - 5.0).abs() < 1e-4);
        assert!(step.next_pos[1].abs() < 1e-4);

        let end = step_lane_segment([18.5, 0.0], [0.0, 0.0], [20.0, 0.0], 0.0, 10.0, 3.4, 0.5);
        assert!(end.reached_end);
    }
}
