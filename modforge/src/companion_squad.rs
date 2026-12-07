//! Recruitable NPC Squad Tactics, Stances & Endless Leadership (`Squad 1`).
//!
//! Command bunker allies, rescued wanderers, or hired mercs during monument
//! raids and boarded-house assaults with instant stances (`Aggressive`,
//! `StealthFollow`, `Flank`, `HoldPosition`, `LootSweep`) and endless
//! incremental `leadership_tier` scaling squad capacity and synergy buffs.

use serde::{Deserialize, Serialize};

/// Tactical stance for an active squadmate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SquadStance {
    Aggressive,
    StealthFollow,
    Flank,
    HoldPosition,
    LootSweep,
}

/// One recruited squad member.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SquadMember {
    pub actor_id: u64,
    pub name: String,
    pub stance: SquadStance,
    pub morale: f32,
    pub kills: u32,
}

/// Player or faction tactical squad roster.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TacticalSquad {
    pub leadership_tier: u32,
    pub members: Vec<SquadMember>,
}

impl Default for TacticalSquad {
    fn default() -> Self {
        Self {
            leadership_tier: 1,
            members: Vec::new(),
        }
    }
}

impl TacticalSquad {
    /// Endless incremental leadership upgrade (+1 max squad slot every 2 tiers & +5% damage synergy per tier).
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.leadership_tier = self.leadership_tier.saturating_add(tiers);
    }

    pub fn max_members(&self) -> usize {
        2 + (self.leadership_tier / 2) as usize
    }

    pub fn synergy_damage_mult(&self) -> f32 {
        let count_bonus = (self.members.len() as f32) * 0.06;
        let tier_bonus = (self.leadership_tier.saturating_sub(1) as f32) * 0.05;
        1.0 + count_bonus + tier_bonus
    }

    pub fn recruit(&mut self, actor_id: u64, name: impl Into<String>) -> bool {
        if self.members.len() >= self.max_members() || self.members.iter().any(|m| m.actor_id == actor_id) {
            return false;
        }
        self.members.push(SquadMember {
            actor_id,
            name: name.into(),
            stance: SquadStance::StealthFollow,
            morale: 0.85,
            kills: 0,
        });
        true
    }

    /// Issue one stance command to the entire squad.
    pub fn order_all(&mut self, stance: SquadStance) {
        for m in &mut self.members {
            m.stance = stance;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tactical_squad_recruits_orders_and_scales_leadership_endlessly() {
        let mut sq = TacticalSquad::default();
        assert!(sq.recruit(10, "Roxanne"));
        assert!(sq.recruit(11, "Cole"));
        assert!(!sq.recruit(12, "Pearl")); // cap 2 at tier 1

        sq.upgrade_incremental(4);
        assert!(sq.recruit(12, "Pearl"));
        sq.order_all(SquadStance::Flank);
        assert!(sq.members.iter().all(|m| m.stance == SquadStance::Flank));
        assert!(sq.synergy_damage_mult() > 1.35);
    }
}
