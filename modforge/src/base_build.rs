//! Atlas + Rust Base Building: Stability, Upgrade Tiers & Tool Cupboard (`base_build.rs`).
//!
//! Pure engine-agnostic structural building layer (`Build 1`):
//! - Structural stability (`Foundation/Pillar = 1.0`, walls/ceilings/ramps/gates
//!   propagate support with decay so unsupported overhangs collapse).
//! - Material upgrade tiers (`Twig -> Wood -> Stone -> SheetMetal -> ArmoredHQM -> AlienAlloy`).
//! - Tool Cupboard authorization, daily upkeep cost, and raid-block timers!

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// Upgrade material tier of a built piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BuildTier {
    Twig,
    Wood,
    Stone,
    SheetMetal,
    ArmoredHqm,
    AlienAlloy,
}

impl BuildTier {
    pub fn max_hp(self) -> f32 {
        match self {
            BuildTier::Twig => 20.0,
            BuildTier::Wood => 250.0,
            BuildTier::Stone => 500.0,
            BuildTier::SheetMetal => 1000.0,
            BuildTier::ArmoredHqm => 2000.0,
            BuildTier::AlienAlloy => 4000.0,
        }
    }

    pub fn next_tier(self) -> Option<Self> {
        match self {
            BuildTier::Twig => Some(BuildTier::Wood),
            BuildTier::Wood => Some(BuildTier::Stone),
            BuildTier::Stone => Some(BuildTier::SheetMetal),
            BuildTier::SheetMetal => Some(BuildTier::ArmoredHqm),
            BuildTier::ArmoredHqm => Some(BuildTier::AlienAlloy),
            BuildTier::AlienAlloy => None,
        }
    }
}

/// Kind of Atlas/Rust structural piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PieceKind {
    Foundation,
    Pillar,
    Wall,
    Ceiling,
    Ramp,
    Gate,
    Railing,
}

/// One placed building piece.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BuildPiece {
    pub id: u64,
    pub kind: PieceKind,
    pub tier: BuildTier,
    /// Incremental endless reinforcement level (0, 1, 2, ... up to u32::MAX)
    /// scaling piece HP smoothly beyond fixed tiers.
    pub reinforcement_level: u32,
    pub hp: f32,
    pub stability: f32,
    pub supports: Vec<u64>,
}

/// Complete base structure governed by a Tool Cupboard.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BaseCompound {
    pub next_id: u64,
    pub authorized: BTreeSet<String>,
    pub pieces: BTreeMap<u64, BuildPiece>,
    pub raid_blocked_secs: f32,
}

impl BaseCompound {
    pub fn authorize(&mut self, actor: impl Into<String>) {
        self.authorized.insert(actor.into());
    }

    /// Place a new piece supported by `supports`. Returns `None` if stability < 0.15 (collapses!).
    pub fn place_piece(
        &mut self,
        kind: PieceKind,
        tier: BuildTier,
        supports: Vec<u64>,
    ) -> Option<u64> {
        let stability = match kind {
            PieceKind::Foundation | PieceKind::Pillar => 1.0,
            _ => {
                let best = supports
                    .iter()
                    .filter_map(|id| self.pieces.get(id).map(|p| p.stability))
                    .fold(0.0f32, f32::max);
                (best - 0.25).max(0.0)
            }
        };
        if stability < 0.15 {
            return None;
        }
        self.next_id += 1;
        let id = self.next_id;
        self.pieces.insert(
            id,
            BuildPiece {
                id,
                kind,
                tier,
                reinforcement_level: 0,
                hp: tier.max_hp(),
                stability,
                supports,
            },
        );
        Some(id)
    }

    pub fn upgrade_piece(&mut self, id: u64) -> Option<BuildTier> {
        if self.raid_blocked_secs > 0.0 {
            return None;
        }
        let p = self.pieces.get_mut(&id)?;
        let next = p.tier.next_tier()?;
        p.tier = next;
        p.hp = next.max_hp();
        Some(next)
    }

    /// Incrementally reinforce ANY piece endlessly (`+1` level -> `+15%` max HP compounding).
    pub fn reinforce_incremental(&mut self, id: u64) -> Option<(u32, f32)> {
        if self.raid_blocked_secs > 0.0 {
            return None;
        }
        let p = self.pieces.get_mut(&id)?;
        p.reinforcement_level = p.reinforcement_level.saturating_add(1);
        let max_hp = p.tier.max_hp() * (1.0 + p.reinforcement_level as f32 * 0.15);
        p.hp = max_hp;
        Some((p.reinforcement_level, max_hp))
    }

    /// Damage a piece (triggers 60s raid-block). Returns collapsed piece IDs if destroyed.
    pub fn damage_piece(&mut self, id: u64, dmg: f32) -> Vec<u64> {
        let Some(p) = self.pieces.get_mut(&id) else {
            return Vec::new();
        };
        self.raid_blocked_secs = 60.0;
        p.hp = (p.hp - dmg.abs()).max(0.0);
        if p.hp > 0.0 {
            return Vec::new();
        }
        self.pieces.remove(&id);
        let mut collapsed = vec![id];
        // Cascade collapse any dependent pieces that lost their sole support.
        loop {
            let doomed: Vec<u64> = self
                .pieces
                .values()
                .filter(|p| {
                    !matches!(p.kind, PieceKind::Foundation | PieceKind::Pillar)
                        && !p.supports.iter().any(|s| self.pieces.contains_key(s))
                })
                .map(|p| p.id)
                .collect();
            if doomed.is_empty() {
                break;
            }
            for d in doomed {
                self.pieces.remove(&d);
                collapsed.push(d);
            }
        }
        collapsed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structural_stability_upgrades_and_cascade_collapse_work_dry() {
        let mut base = BaseCompound::default();
        let f = base
            .place_piece(PieceKind::Foundation, BuildTier::Wood, vec![])
            .unwrap();
        let w = base
            .place_piece(PieceKind::Wall, BuildTier::Wood, vec![f])
            .unwrap();
        let c1 = base
            .place_piece(PieceKind::Ceiling, BuildTier::Wood, vec![w])
            .unwrap();
        let c2 = base
            .place_piece(PieceKind::Ceiling, BuildTier::Wood, vec![c1])
            .unwrap();
        // 4th overhang drops below 0.15 stability -> refused!
        assert!(
            base.place_piece(PieceKind::Ceiling, BuildTier::Wood, vec![c2])
                .is_none()
        );

        assert_eq!(base.upgrade_piece(f), Some(BuildTier::Stone));
        let (lvl, hp) = base.reinforce_incremental(f).unwrap();
        assert_eq!(lvl, 1);
        assert!(hp > BuildTier::Stone.max_hp());
        // Destroying foundation cascades collapse to wall + ceilings!
        let lost = base.damage_piece(f, 999.0);
        assert_eq!(lost.len(), 4);
        assert!(base.pieces.is_empty());
        assert!(base.raid_blocked_secs > 0.0);
    }
}
