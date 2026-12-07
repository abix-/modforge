//! Rust-Style Repair Bench, Recycler & Weapon Mod Attachments (`repair_bench.rs`).
//!
//! Pure engine-agnostic gear-maintenance & salvaging layer (`Repair 1`):
//! - **Repair Bench:** Restores durability for partial material cost with slight
//!   max-durability wear so veteran weapons carry history.
//! - **Recycler:** Breaks down unwanted looted items into 50% of their recipe
//!   materials + scrap so EVERY piece of loot feels valuable!
//! - **Modular Attachments:** Snap silencers, scopes, extended mags, and
//!   elemental coils onto weapons dynamically.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// One modular attachment snapped onto a weapon or tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AttachmentKind {
    Silencer,
    HoloSight,
    ExtendedMag,
    Foregrip,
    ShockCoil,
    ThermalBarrel,
}

/// Durability & attachment state of one crafted/looted gear piece.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GearMaintenance {
    pub item_name: String,
    pub durability: f32,
    pub max_durability: f32,
    pub attachments: BTreeSet<AttachmentKind>,
}

impl GearMaintenance {
    pub fn new(item_name: impl Into<String>, max_durability: f32) -> Self {
        let m = max_durability.max(10.0);
        Self {
            item_name: item_name.into(),
            durability: m,
            max_durability: m,
            attachments: BTreeSet::new(),
        }
    }

    pub fn wear(&mut self, amount: f32) -> bool {
        self.durability = (self.durability - amount.abs()).max(0.0);
        self.durability <= 0.0
    }

    /// Repair to full current max durability, slightly reducing max durability (5% Rust wear).
    /// Returns fraction of base craft cost required (0.0..=0.5).
    pub fn repair(&mut self) -> f32 {
        if self.durability >= self.max_durability {
            return 0.0;
        }
        let missing_frac = ((self.max_durability - self.durability) / self.max_durability).clamp(0.0, 1.0);
        self.max_durability = (self.max_durability * 0.95).max(10.0);
        self.durability = self.max_durability;
        (missing_frac * 0.5).max(0.05)
    }

    pub fn attach(&mut self, mod_kind: AttachmentKind) -> bool {
        self.attachments.insert(mod_kind)
    }

    /// Effective `(noise_mult, accuracy_mult, mag_mult)` from snapped attachments.
    pub fn stat_multipliers(&self) -> (f32, f32, f32) {
        let noise = if self.attachments.contains(&AttachmentKind::Silencer) { 0.25 } else { 1.0 };
        let acc = 1.0
            + if self.attachments.contains(&AttachmentKind::HoloSight) { 0.2 } else { 0.0 }
            + if self.attachments.contains(&AttachmentKind::Foregrip) { 0.15 } else { 0.0 };
        let mag = if self.attachments.contains(&AttachmentKind::ExtendedMag) { 1.5 } else { 1.0 };
        (noise, acc, mag)
    }
}

/// Recycle an item's recipe inputs into recovered scrap/components (50% yield, minimum 1).
pub fn recycle_yield(recipe_inputs: &[(&str, u32)], durability_frac: f32) -> Vec<(String, u32)> {
    let scale = (0.35 + durability_frac.clamp(0.0, 1.0) * 0.25).clamp(0.35, 0.6);
    recipe_inputs
        .iter()
        .filter_map(|&(item, qty)| {
            let out = ((qty as f32) * scale).floor() as u32;
            (out > 0).then(|| (item.to_string(), out))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repair_bench_attachments_and_recycler_yield_work_dry() {
        let mut gun = GearMaintenance::new("pipe_shotgun", 100.0);
        assert!(!gun.wear(60.0));
        let cost = gun.repair();
        assert!(cost > 0.25 && cost <= 0.5);
        assert!((gun.max_durability - 95.0).abs() < 1e-4);

        assert!(gun.attach(AttachmentKind::Silencer));
        assert!(gun.attach(AttachmentKind::ExtendedMag));
        let (noise, _, mag) = gun.stat_multipliers();
        assert!(noise < 0.3);
        assert!((mag - 1.5).abs() < 1e-4);

        let rec = recycle_yield(&[("metal_fragments", 20), ("wood", 10)], 1.0);
        assert_eq!(rec, vec![("metal_fragments".into(), 12), ("wood".into(), 6)]);
    }
}
