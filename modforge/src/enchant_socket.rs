//! Diablo-2 / PoE Socketed Gems, Storm Shards & Endless Runeword Crafting (`Socket 1`).
//!
//! Socket storm crystals, alien shards, or carved runes into ANY weapon,
//! armor, or tool. Matching rune/gem combinations awaken generative Runewords
//! with elemental `ElementTag` procs, and 3 matching gems combine endlessly into
//! `grade + 1` (`1..infinity`) for uncapped progression.

use serde::{Deserialize, Serialize};

use crate::env_hazards::ElementTag;

/// Archetype of a socketable gem, crystal, or rune.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum GemKind {
    VoltShard,
    FrostCrystal,
    PyroCore,
    VenomRune,
    BastionRune,
    HasteRune,
}

/// One socketable gem/rune with endless incremental `grade` (`1..infinity`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SocketGem {
    pub kind: GemKind,
    pub grade: u32,
}

impl SocketGem {
    pub fn new(kind: GemKind, grade: u32) -> Self {
        Self {
            kind,
            grade: grade.max(1),
        }
    }

    /// Combine 3 gems of the same kind & grade into 1 gem of `grade + 1` (endless Diablo cube recipe).
    pub fn combine_three(a: &Self, b: &Self, c: &Self) -> Option<Self> {
        if a.kind == b.kind && b.kind == c.kind && a.grade == b.grade && b.grade == c.grade {
            Some(Self::new(a.kind, a.grade.saturating_add(1)))
        } else {
            None
        }
    }

    /// Flat stat power contributed by this gem (scales endlessly by +30% per grade).
    pub fn power(&self) -> f32 {
        10.0 * (1.0 + (self.grade.saturating_sub(1) as f32) * 0.30)
    }

    pub fn element(&self) -> Option<ElementTag> {
        match self.kind {
            GemKind::VoltShard => Some(ElementTag::Electricity),
            GemKind::FrostCrystal => Some(ElementTag::Cryo),
            GemKind::PyroCore => Some(ElementTag::Fire),
            GemKind::VenomRune => Some(ElementTag::ToxicGas),
            GemKind::BastionRune | GemKind::HasteRune => None,
        }
    }
}

/// Awakened Runeword bonus when a specific socket combination is formed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunewordBonus {
    pub name: String,
    pub bonus_mult: f32,
    pub proc_element: Option<ElementTag>,
}

/// Socketed gear slot array.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SocketFrame {
    pub max_sockets: usize,
    pub gems: Vec<SocketGem>,
}

impl SocketFrame {
    pub fn new(max_sockets: usize) -> Self {
        Self {
            max_sockets,
            gems: Vec::new(),
        }
    }

    pub fn insert(&mut self, gem: SocketGem) -> bool {
        if self.gems.len() >= self.max_sockets {
            return false;
        }
        self.gems.push(gem);
        true
    }

    /// Check whether the current socketed gems awaken a Runeword.
    pub fn runeword(&self) -> Option<RunewordBonus> {
        let kinds: Vec<GemKind> = self.gems.iter().map(|g| g.kind).collect();
        let avg_grade = if self.gems.is_empty() {
            1.0
        } else {
            self.gems.iter().map(|g| g.grade as f32).sum::<f32>() / (self.gems.len() as f32)
        };
        let mult = 1.25 + (avg_grade - 1.0) * 0.08;

        match kinds.as_slice() {
            [GemKind::VoltShard, GemKind::FrostCrystal] => Some(RunewordBonus {
                name: "TEMPEST SHATTER".into(),
                bonus_mult: mult,
                proc_element: Some(ElementTag::Electricity),
            }),
            [GemKind::PyroCore, GemKind::VenomRune] => Some(RunewordBonus {
                name: "PLAGUE IGNITION".into(),
                bonus_mult: mult,
                proc_element: Some(ElementTag::Fire),
            }),
            [GemKind::BastionRune, GemKind::HasteRune, GemKind::VoltShard] => Some(RunewordBonus {
                name: "AEGIS OVERDRIVE".into(),
                bonus_mult: mult + 0.15,
                proc_element: Some(ElementTag::Electricity),
            }),
            _ => None,
        }
    }

    /// Total combined socket power including any awakened Runeword multiplier.
    pub fn total_power(&self) -> f32 {
        let raw: f32 = self.gems.iter().map(SocketGem::power).sum();
        let mult = self.runeword().map_or(1.0, |rw| rw.bonus_mult);
        raw * mult
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gem_cube_upgrades_endlessly_and_runewords_awaken() {
        let g1 = SocketGem::new(GemKind::VoltShard, 1);
        let g2 = SocketGem::new(GemKind::VoltShard, 1);
        let g3 = SocketGem::new(GemKind::VoltShard, 1);
        let upgraded = SocketGem::combine_three(&g1, &g2, &g3).unwrap();
        assert_eq!(upgraded.grade, 2);
        assert!(upgraded.power() > g1.power());

        let mut frame = SocketFrame::new(2);
        assert!(frame.insert(upgraded));
        assert!(frame.insert(SocketGem::new(GemKind::FrostCrystal, 2)));
        let rw = frame.runeword().expect("Volt+Frost should awaken TEMPEST SHATTER");
        assert_eq!(rw.name, "TEMPEST SHATTER");
        assert!(frame.total_power() > 30.0);
    }
}
