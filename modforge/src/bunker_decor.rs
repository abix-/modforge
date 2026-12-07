//! Valheim/Atlas Bunker Comfort, Furniture & Trophy Synergy (`Cozy 1`).
//!
//! Computes a room's dynamic Comfort Score from unique crafted furniture
//! categories + endless `craftsmanship_tier` scaling, directly feeding
//! `craft_feel::rested_buff` for longer Rested duration, faster stamina regen,
//! and higher crafting XP!

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Furniture & decor category (only the highest-tier piece per category counts,
/// encouraging building a genuinely cozy home like Valheim).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DecorKind {
    Bed,
    Hearth,
    Rug,
    Table,
    Chair,
    Bookshelf,
    Jukebox,
    TrophyMount,
    StormLamp,
}

/// One placed piece of crafted bunker furniture.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DecorItem {
    pub kind: DecorKind,
    pub label: String,
    pub craftsmanship_tier: u32,
}

impl DecorItem {
    /// Comfort contributed by this item: base category score + endless craftsmanship scaling.
    pub fn comfort_value(&self) -> u32 {
        let base = match self.kind {
            DecorKind::Bed | DecorKind::Hearth => 2,
            DecorKind::TrophyMount | DecorKind::StormLamp => 2,
            DecorKind::Rug | DecorKind::Table | DecorKind::Chair | DecorKind::Bookshelf | DecorKind::Jukebox => 1,
        };
        base + self.craftsmanship_tier.saturating_sub(1)
    }
}

/// Cozy room state tracking placed decor and computed Comfort Score.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CozyRoom {
    pub items: Vec<DecorItem>,
}

impl CozyRoom {
    pub fn place(&mut self, item: DecorItem) {
        self.items.push(item);
    }

    /// Compute total Valheim-style Comfort Score (best piece per unique category,
    /// plus +1 base for being sheltered).
    pub fn comfort_score(&self) -> u32 {
        let mut best_by_kind: BTreeMap<DecorKind, u32> = BTreeMap::new();
        for item in &self.items {
            let v = item.comfort_value();
            let entry = best_by_kind.entry(item.kind).or_insert(0);
            if v > *entry {
                *entry = v;
            }
        }
        1 + best_by_kind.values().sum::<u32>()
    }

    /// Bonus crafting XP multiplier earned while working in this room.
    pub fn xp_bonus_mult(&self) -> f32 {
        1.0 + (self.comfort_score() as f32) * 0.04
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cozy_room_deduplicates_categories_and_scales_with_craftsmanship() {
        let mut room = CozyRoom::default();
        room.place(DecorItem {
            kind: DecorKind::Rug,
            label: "Wolf Rug".into(),
            craftsmanship_tier: 1,
        });
        room.place(DecorItem {
            kind: DecorKind::Rug,
            label: "Second Rug".into(),
            craftsmanship_tier: 1,
        });
        // Duplicate tier-1 rugs do not cheese comfort.
        assert_eq!(room.comfort_score(), 2);

        // Diverse furniture + high craftsmanship tier scales comfort & XP bonus endlessly.
        room.place(DecorItem {
            kind: DecorKind::Hearth,
            label: "Masterwork Hearth".into(),
            craftsmanship_tier: 5,
        });
        room.place(DecorItem {
            kind: DecorKind::TrophyMount,
            label: "Storm Hunter Skull".into(),
            craftsmanship_tier: 8,
        });
        assert_eq!(room.comfort_score(), 1 + 1 + 6 + 9);
        assert!(room.xp_bonus_mult() > 1.65);
    }
}
