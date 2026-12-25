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
        let hp_mult = if affixes.contains(&BossAffix::IronHide) {
            1.45
        } else {
            1.0
        };
        let dmg_mult = if affixes.contains(&BossAffix::Frenzied) {
            1.35
        } else {
            1.0
        };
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

/// Persistent emergent lineage for any living actor (`Deep Sim 5`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ActorLineage {
    pub actor_id: u64,
    pub name: String,
    pub kills: u32,
    pub storm_exposures: u32,
    pub scars: Vec<String>,
    pub legend_title: Option<String>,
    pub mutated_boss: Option<ProceduralBoss>,
}

/// World registry of actor lineages and emergent boss evolutions (`Deep Sim 5`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LineageBoard {
    pub actors: std::collections::BTreeMap<u64, ActorLineage>,
}

impl LineageBoard {
    pub fn entry_mut(&mut self, actor_id: u64, name: &str) -> &mut ActorLineage {
        let e = self.actors.entry(actor_id).or_insert_with(|| ActorLineage {
            actor_id,
            name: name.to_string(),
            ..Default::default()
        });
        if e.name.is_empty() {
            e.name = name.to_string();
        }
        e
    }

    pub fn record_kill(&mut self, actor_id: u64, name: &str) -> u32 {
        let e = self.entry_mut(actor_id, name);
        e.kills = e.kills.saturating_add(1);
        if e.kills >= 3 && e.legend_title.is_none() {
            e.legend_title = Some(format!("{} the Veteran", e.name));
        }
        e.kills
    }

    pub fn record_scar(&mut self, actor_id: u64, name: &str, scar: impl Into<String>) {
        let e = self.entry_mut(actor_id, name);
        let s = scar.into();
        if !e.scars.contains(&s) && e.scars.len() < 8 {
            e.scars.push(s);
        }
    }

    pub fn record_storm_exposure(&mut self, actor_id: u64, name: &str) -> u32 {
        let e = self.entry_mut(actor_id, name);
        e.storm_exposures = e.storm_exposures.saturating_add(1);
        e.storm_exposures
    }

    pub fn try_evolve_boss(
        &mut self,
        seed: u64,
        actor_id: u64,
        name: &str,
        distance_m: f32,
        storm_shifts: u32,
    ) -> Option<ProceduralBoss> {
        let e = self.entry_mut(actor_id, name);
        if e.mutated_boss.is_some() {
            return e.mutated_boss.clone();
        }
        if e.kills >= 2 || e.storm_exposures >= 2 || e.scars.len() >= 2 {
            let boss =
                ProceduralBoss::generate(seed ^ actor_id, name, distance_m, storm_shifts.max(1));
            e.legend_title = Some(boss.name.clone());
            e.mutated_boss = Some(boss.clone());
            return Some(boss);
        }
        None
    }
}

/// Independent Three-Way Conflict: Player Coalition vs Rival Syndicates vs Chaos/The Other (`Deep Sim 5`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ConflictSide {
    PlayerCoalition,
    RivalSyndicates,
    ChaosTheOther,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChaosSkirmish {
    pub day: u32,
    pub attacker: ConflictSide,
    pub defender: ConflictSide,
    pub district: String,
    pub intensity: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThreeWayConflict {
    pub chaos_pressure: f32,
    pub rival_strength: f32,
    pub active_skirmishes: Vec<ChaosSkirmish>,
}

impl ThreeWayConflict {
    pub fn step_day(&mut self, seed: u64, day: u32, storm_shifts: u32) -> Option<ChaosSkirmish> {
        if storm_shifts == 0 {
            self.chaos_pressure = 0.0;
            return None;
        }
        self.chaos_pressure = (self.chaos_pressure + 0.12 * storm_shifts as f32).min(1.0);
        if self.rival_strength <= 0.01 {
            self.rival_strength = 0.65;
        }
        let h = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ u64::from(day).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let defender = if h.is_multiple_of(2) {
            ConflictSide::RivalSyndicates
        } else {
            ConflictSide::PlayerCoalition
        };
        let districts = [
            "North Plaza",
            "Substation Yard",
            "Riverfront Pier",
            "Old Quarry",
            "West Ridge",
        ];
        let district = districts[(h as usize) % districts.len()].to_string();
        let skirmish = ChaosSkirmish {
            day,
            attacker: ConflictSide::ChaosTheOther,
            defender,
            district,
            intensity: (0.35 + self.chaos_pressure * 0.65).clamp(0.2, 1.0),
        };
        if defender == ConflictSide::RivalSyndicates {
            self.rival_strength = (self.rival_strength - 0.08).max(0.15);
        }
        self.active_skirmishes.push(skirmish.clone());
        if self.active_skirmishes.len() > 12 {
            self.active_skirmishes.remove(0);
        }
        Some(skirmish)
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

    #[test]
    fn actor_lineage_evolves_boss_and_three_way_conflict_activates_post_storm() {
        let mut lb = LineageBoard::default();
        lb.record_kill(42, "Raider Vance");
        lb.record_scar(42, "Raider Vance", "lightning burn");
        assert!(
            lb.try_evolve_boss(7, 42, "Raider Vance", 180.0, 1)
                .is_none()
        );
        lb.record_storm_exposure(42, "Raider Vance");
        lb.record_storm_exposure(42, "Raider Vance");
        assert!(
            lb.try_evolve_boss(7, 42, "Raider Vance", 180.0, 1)
                .is_some()
        );

        let mut tw = ThreeWayConflict::default();
        assert!(tw.step_day(7, 1, 0).is_none());
        let sk = tw.step_day(7, 9, 1).expect("chaos skirmish post-storm");
        assert_eq!(sk.attacker, ConflictSide::ChaosTheOther);
    }
}
