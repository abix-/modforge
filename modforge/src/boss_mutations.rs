//! Procedural Storm-Mutated World Bosses & Diablo-2 Affix Stacks (`Boss 1`).
//!
//! Deterministically generates named elite/boss encounters with stacked
//! elemental and combat affixes scaling endlessly with `storm_shifts` and
//! `distance_m` (Icarus difficulty), rewarding guaranteed high-tier gems & loot.

use serde::{Deserialize, Serialize};

use crate::env_hazards::ElementTag;

/// Diablo-2 style boss affix.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BossAffix {
    Voltaic,
    CryoAura,
    PyroTrail,
    IronHide,
    Vampiric,
    RiftBlink,
    Frenzied,
}

/// A procedurally generated world boss.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProceduralBoss {
    pub name: String,
    pub base_species: String,
    pub boss_tier: u32,
    pub max_hp: f32,
    pub damage: f32,
    pub affixes: Vec<BossAffix>,
    pub element: Option<ElementTag>,
    pub guaranteed_loot_tier: u32,
}

impl ProceduralBoss {
    /// Generate a deterministic boss for `(seed, base_species, distance_m, storm_shifts)`.
    pub fn generate(seed: u64, base_species: &str, distance_m: f32, storm_shifts: u32) -> Self {
        let mut h = seed ^ u64::from(storm_shifts).wrapping_mul(0x9e3779b97f4a7c15);
        for b in base_species.bytes() {
            h = h.wrapping_mul(0x100000001b3) ^ u64::from(b);
        }
        let boss_tier = 1 + (distance_m / 200.0) as u32 + storm_shifts;
        let affix_count = (1 + (boss_tier / 3) as usize).min(4);
        let pool = [
            BossAffix::Voltaic,
            BossAffix::CryoAura,
            BossAffix::PyroTrail,
            BossAffix::IronHide,
            BossAffix::Vampiric,
            BossAffix::RiftBlink,
            BossAffix::Frenzied,
        ];
        let mut affixes = Vec::new();
        for i in 0..affix_count {
            let pick = pool[((h >> (i * 8)) as usize) % pool.len()];
            if !affixes.contains(&pick) {
                affixes.push(pick);
            }
        }
        let element = affixes.iter().find_map(|a| match a {
            BossAffix::Voltaic => Some(ElementTag::Electricity),
            BossAffix::CryoAura => Some(ElementTag::Cryo),
            BossAffix::PyroTrail => Some(ElementTag::Fire),
            _ => None,
        });
        let prefix = match affixes.first().copied().unwrap_or(BossAffix::IronHide) {
            BossAffix::Voltaic => "Voltaic",
            BossAffix::CryoAura => "Frostbound",
            BossAffix::PyroTrail => "Cinder",
            BossAffix::IronHide => "Iron-Hide",
            BossAffix::Vampiric => "Blood-Drinker",
            BossAffix::RiftBlink => "Rift-Stalker",
            BossAffix::Frenzied => "Frenzied",
        };
        let hp_mult = if affixes.contains(&BossAffix::IronHide) { 1.45 } else { 1.0 };
        let dmg_mult = if affixes.contains(&BossAffix::Frenzied) { 1.35 } else { 1.0 };
        let tier_scale = 1.0 + (boss_tier.saturating_sub(1) as f32) * 0.35;

        Self {
            name: format!("{prefix} {base_species} Alpha (T{boss_tier})"),
            base_species: base_species.to_string(),
            boss_tier,
            max_hp: (320.0 * tier_scale * hp_mult).round(),
            damage: (26.0 * tier_scale * dmg_mult).round(),
            affixes,
            element,
            guaranteed_loot_tier: boss_tier + 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn procedural_boss_scales_affixes_hp_and_loot_tier_endlessly() {
        let b1 = ProceduralBoss::generate(99, "Storm Hound", 50.0, 0);
        let b2 = ProceduralBoss::generate(99, "Storm Hound", 600.0, 8);
        assert!(b2.boss_tier > b1.boss_tier);
        assert!(b2.max_hp > b1.max_hp * 3.0);
        assert!(b2.affixes.len() >= 2);
        assert!(b2.guaranteed_loot_tier > b1.guaranteed_loot_tier);
    }
}
