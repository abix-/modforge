//! Generative streetscape & civic infrastructure engine (`streetscape_gen.rs`).
//!
//! Pure engine-agnostic generator for town street furniture, sidewalks,
//! crosswalks, utility poles, park benches, and municipal water/power mains
//! scaled by neighborhood tier (`1..infinity`).

use serde::{Deserialize, Serialize};

/// Kind of streetscape prop placed along a town block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StreetPropKind {
    SidewalkSlab,
    CrosswalkStripe,
    ParkBench,
    YardFence,
    StoreAwning,
    BusStop,
    StreetSign,
}

/// One placed streetscape feature in 2D ground coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StreetProp {
    pub kind: StreetPropKind,
    pub x: f32,
    pub z: f32,
    pub yaw: f32,
    pub tier: u32,
}

/// Generate curb-aligned streetscape props along a street segment for a given
/// neighborhood tier (`1..infinity`).
pub fn generate_block_props(
    from: [f32; 2],
    to: [f32; 2],
    width: f32,
    commercial: bool,
    tier: u32,
) -> Vec<StreetProp> {
    let dx = to[0] - from[0];
    let dz = to[1] - from[1];
    let len = (dx * dx + dz * dz).sqrt();
    if len < 4.0 {
        return Vec::new();
    }
    let ax = dx / len;
    let az = dz / len;
    let ox = -az;
    let oz = ax;
    let yaw = (-oz).atan2(ox);
    let mut out = Vec::new();
    let step = if commercial { 12.0 } else { 18.0 };
    let count = (len / step) as u32;
    for k in 1..count {
        let d = k as f32 * step;
        let curb = width * 0.5 + 1.15;
        let x = from[0] + ax * d + ox * curb;
        let z = from[1] + az * d + oz * curb;
        let kind = if commercial {
            if k % 2 == 0 { StreetPropKind::StoreAwning } else { StreetPropKind::ParkBench }
        } else if k % 3 == 0 {
            StreetPropKind::StreetSign
        } else {
            StreetPropKind::YardFence
        };
        out.push(StreetProp { kind, x, z, yaw, tier: tier.max(1) });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_commercial_and_residential_streetscape_props() {
        let com = generate_block_props([0.0, 0.0], [60.0, 0.0], 8.0, true, 3);
        let res = generate_block_props([0.0, 0.0], [60.0, 0.0], 6.0, false, 1);
        assert!(!com.is_empty());
        assert!(!res.is_empty());
        assert!(com.iter().any(|p| p.kind == StreetPropKind::StoreAwning));
        assert!(res.iter().any(|p| p.kind == StreetPropKind::YardFence));
    }
}
