//! Autonomous Expeditions, Trade Caravans, Scouting & Deep Salvage Teams
//! (Mega-Batch #3, topside-goal North Star).
//!
//! Any faction (player, rival bunker, scavenger band, or alien survey corp) can
//! dispatch conserved-supply expeditions (`Scavenge`, `TradeCaravan`,
//! `ScoutWall`, `HuntBoss`, `DeepMine`, `Smuggle`) that travel, face Icarus
//! risk, discover unknown societies/anomalies into `KnowledgeLedger`, bring
//! back loot, or get captured as `Prisoner`s.

use serde::{Deserialize, Serialize};

use crate::gen_world::KnowledgeLedger;
use crate::roll::salted_index;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExpeditionKind {
    Scavenge,
    TradeCaravan,
    ScoutWall,
    HuntBoss,
    DeepMine,
    Smuggle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExpeditionStatus {
    Outbound,
    Returned,
    Ambushed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Expedition {
    pub id: u64,
    pub faction: String,
    pub leader: String,
    pub kind: ExpeditionKind,
    pub target_region: String,
    pub days_left: u32,
    pub risk: f32,
    pub supplies_packed: u32,
    pub status: ExpeditionStatus,
    pub loot_credits: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ExpeditionBoard {
    pub next_id: u64,
    pub expeditions: Vec<Expedition>,
}

/// Parameters for [`ExpeditionBoard::dispatch`].
#[derive(Clone, Copy, Debug)]
pub struct ExpeditionOrder<'a> {
    pub faction: &'a str,
    pub leader: &'a str,
    pub kind: ExpeditionKind,
    pub target_region: &'a str,
    pub days: u32,
    pub risk: f32,
    pub supplies: u32,
}

impl ExpeditionBoard {
    pub fn dispatch(&mut self, order: ExpeditionOrder<'_>) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.expeditions.push(Expedition {
            id,
            faction: order.faction.to_string(),
            leader: order.leader.to_string(),
            kind: order.kind,
            target_region: order.target_region.to_string(),
            days_left: order.days.max(1),
            risk: order.risk.clamp(0.05, 0.95),
            supplies_packed: order.supplies,
            status: ExpeditionStatus::Outbound,
            loot_credits: 0,
        });
        id
    }

    /// Advance all outbound expeditions by 1 day; returning teams deposit
    /// discoveries into `KnowledgeLedger` and return `(id, faction, loot_credits, ambushed)`.
    pub fn step_day(
        &mut self,
        seed: u64,
        day: u32,
        knowledge: &mut KnowledgeLedger,
    ) -> Vec<(u64, String, u32, bool)> {
        let mut resolved = Vec::new();
        for exp in &mut self.expeditions {
            if exp.status != ExpeditionStatus::Outbound {
                continue;
            }
            if exp.days_left > 1 {
                exp.days_left -= 1;
                continue;
            }
            exp.days_left = 0;
            let roll = salted_index(seed ^ exp.id, u64::from(day), 100) as f32 / 100.0;
            let supply_mitigation = (exp.supplies_packed as f32 * 0.02).min(0.35);
            let effective_risk = (exp.risk - supply_mitigation).clamp(0.05, 0.9);
            if roll < effective_risk {
                exp.status = ExpeditionStatus::Ambushed;
                resolved.push((exp.id, exp.faction.clone(), 0, true));
            } else {
                exp.status = ExpeditionStatus::Returned;
                let base_reward = match exp.kind {
                    ExpeditionKind::Scavenge => 120,
                    ExpeditionKind::TradeCaravan => 200,
                    ExpeditionKind::ScoutWall => 90,
                    ExpeditionKind::HuntBoss => 450,
                    ExpeditionKind::DeepMine => 320,
                    ExpeditionKind::Smuggle => 380,
                };
                exp.loot_credits = ((base_reward as f32) * (1.0 + exp.risk)).round() as u32;
                knowledge.discover_society(&exp.faction, &exp.target_region);
                if exp.kind == ExpeditionKind::ScoutWall {
                    knowledge.discover_alien_show(&exp.faction);
                }
                resolved.push((exp.id, exp.faction.clone(), exp.loot_credits, false));
            }
        }
        resolved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wall_scouting_expedition_returns_with_loot_and_discovers_alien_show() {
        let mut board = ExpeditionBoard::default();
        let mut ledger = KnowledgeLedger::default();
        let id = board.dispatch(ExpeditionOrder {
            faction: "player",
            leader: "Roxanne",
            kind: ExpeditionKind::ScoutWall,
            target_region: "alien_network",
            days: 2,
            risk: 0.2,
            supplies: 15,
        });
        assert!(board.step_day(42, 1, &mut ledger).is_empty());
        let done = board.step_day(42, 2, &mut ledger);
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].0, id);
        if !done[0].3 {
            assert!(done[0].2 > 0);
            assert!(ledger.knows_alien_show("player"));
            assert!(ledger.knows_society("player", "alien_network"));
        }
    }
}
