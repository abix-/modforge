//! Multi-role NPC tactical siege & raid coordination (`tactical_siege.rs`).
//!
//! Covers `Events 4`: coordinated siege campers watching exits, sappers digging
//! or breaching walls, and power-cutters sabotaging lights/generators.

use serde::{Deserialize, Serialize};

/// Tactical role assigned to an attacking NPC during an event raid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RaidRole {
    SiegeCamper,
    Sapper,
    PowerSaboteur,
    AssaultFlanker,
}

/// One coordinated raid squad targeting a bunker or compound.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SiegeSquad {
    pub target_bunker: String,
    pub tier: u32,
    pub roles: Vec<(u64, RaidRole)>,
    pub wall_breach_pct: f32,
    pub power_cut: bool,
}

impl SiegeSquad {
    /// Assemble a balanced raid squad for `tier` (`1..infinity`).
    pub fn form(target_bunker: impl Into<String>, tier: u32, member_ids: &[u64]) -> Self {
        let cycle = [
            RaidRole::SiegeCamper,
            RaidRole::Sapper,
            RaidRole::PowerSaboteur,
            RaidRole::AssaultFlanker,
        ];
        let roles = member_ids
            .iter()
            .enumerate()
            .map(|(i, &id)| (id, cycle[i % cycle.len()]))
            .collect();
        Self {
            target_bunker: target_bunker.into(),
            tier: tier.max(1),
            roles,
            wall_breach_pct: 0.0,
            power_cut: false,
        }
    }

    /// Tick siege operations: sappers advance breach progress, saboteurs cut power.
    pub fn tick(&mut self, dt_secs: f32) -> bool {
        let sappers = self.roles.iter().filter(|(_, r)| *r == RaidRole::Sapper).count() as f32;
        if sappers > 0.0 {
            self.wall_breach_pct = (self.wall_breach_pct + sappers * dt_secs * 0.04 * (1.0 + self.tier as f32 * 0.1)).min(1.0);
        }
        if self.roles.iter().any(|(_, r)| *r == RaidRole::PowerSaboteur) && self.wall_breach_pct >= 0.4 {
            self.power_cut = true;
        }
        self.wall_breach_pct >= 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn siege_squad_coordinates_sappers_and_power_sabotage() {
        let mut sq = SiegeSquad::form("player", 3, &[10, 11, 12, 13]);
        assert!(!sq.tick(5.0));
        assert!(sq.tick(25.0));
        assert!(sq.power_cut);
    }
}
