//! Survival-Craft Dopamine: Rust Weakspot Gathering & Valheim Comfort (`craft_feel.rs`).
//!
//! Pure engine-agnostic open-world survival-craft feel layer (FUN 12):
//! - **Rust Weakspot Harvest Chaining:** Hitting the glowing weakspot on an
//!   ore vein, tree, or derelict wreck doubles harvest yield and climbs an
//!   ascending musical pitch scale (`C5 -> D5 -> E5 -> G5 -> C6`) with a final
//!   node-shatter jackpot bonus!
//! - **Valheim Cozy Comfort & Rested Buff:** Furnishing your bunker or house
//!   (bed, hearth/furnace, workbench, rug, table, trophies) stacks unique
//!   comfort points that grant a long-lasting **Rested** stamina & HP-regen
//!   buff before you venture topside into the storm!

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// Result of one gathering strike on a tree, ore node, or salvage wreck.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HarvestStrike {
    pub yield_mult: f32,
    pub streak: u8,
    pub chime_hz: f32,
    pub node_shattered_bonus: bool,
}

/// Per-actor gathering weakspot streak tracker.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GatherFlow {
    pub weakspot_streak: u8,
}

impl GatherFlow {
    const SCALE_HZ: [f32; 6] = [523.25, 587.33, 659.25, 783.99, 880.0, 1046.5];

    /// Record one gathering swing (`hit_weakspot` = aimed at glowing spot; `node_finished` = final hit).
    pub fn on_gather_hit(&mut self, hit_weakspot: bool, node_finished: bool) -> HarvestStrike {
        if hit_weakspot {
            self.weakspot_streak = self.weakspot_streak.saturating_add(1).min(6);
        } else {
            self.weakspot_streak = 0;
        }
        let idx = (self.weakspot_streak as usize).saturating_sub(1).min(Self::SCALE_HZ.len() - 1);
        let chime_hz = if hit_weakspot { Self::SCALE_HZ[idx] } else { 240.0 };
        let base_mult = if hit_weakspot {
            1.5 + (self.weakspot_streak as f32 * 0.15)
        } else {
            1.0
        };
        let bonus = node_finished && self.weakspot_streak >= 3;
        HarvestStrike {
            yield_mult: if bonus { base_mult * 1.35 } else { base_mult },
            streak: self.weakspot_streak,
            chime_hz,
            node_shattered_bonus: bonus,
        }
    }
}

/// Unique home/bunker furniture categories that stack Valheim-style Comfort.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ComfortItem {
    ShelterRoof,
    Bed,
    HearthOrFurnace,
    Workbench,
    Rug,
    TableAndChair,
    ArtOrTrophy,
    Television,
}

/// Rested buff computed from a shelter's unique Comfort items.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RestedBuff {
    pub comfort_score: u32,
    pub duration_secs: f32,
    pub stamina_regen_mult: f32,
    pub health_regen_per_min: f32,
}

/// Compute the Valheim-style Rested buff from unique furniture present in a room/bunker.
pub fn compute_comfort(items: &BTreeSet<ComfortItem>) -> RestedBuff {
    let score: u32 = items
        .iter()
        .map(|i| match i {
            ComfortItem::ShelterRoof => 1,
            ComfortItem::Bed => 2,
            ComfortItem::HearthOrFurnace => 2,
            ComfortItem::Workbench => 1,
            ComfortItem::Rug => 1,
            ComfortItem::TableAndChair => 1,
            ComfortItem::ArtOrTrophy => 2,
            ComfortItem::Television => 2,
        })
        .sum();
    RestedBuff {
        comfort_score: score,
        duration_secs: 300.0 + score as f32 * 60.0,
        stamina_regen_mult: 1.0 + (score as f32 * 0.08).min(1.0),
        health_regen_per_min: score as f32 * 0.75,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_weakspot_chaining_and_valheim_comfort_buffs_work_dry() {
        let mut g = GatherFlow::default();
        let s1 = g.on_gather_hit(true, false);
        let s2 = g.on_gather_hit(true, false);
        let s3 = g.on_gather_hit(true, true);
        assert!(s2.chime_hz > s1.chime_hz);
        assert!(s3.chime_hz > s2.chime_hz);
        assert!(s3.node_shattered_bonus);
        assert!(s3.yield_mult > 2.2);

        let mut room = BTreeSet::new();
        room.insert(ComfortItem::ShelterRoof);
        room.insert(ComfortItem::Bed);
        room.insert(ComfortItem::HearthOrFurnace);
        room.insert(ComfortItem::ArtOrTrophy);
        let buff = compute_comfort(&room);
        assert_eq!(buff.comfort_score, 7);
        assert!(buff.duration_secs >= 720.0);
        assert!(buff.stamina_regen_mult > 1.5);
    }
}
