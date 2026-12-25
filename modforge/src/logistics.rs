//! Conserved Infrastructure, Power/Water/Comms Grids, Transit & Sabotage
//! (Mega-Batch #3, topside-goal North Star).
//!
//! 100% DRY across human towns, rival bunkers, and alien cities:
//! - `UtilityNode` (`PowerPlant`, `Substation`, `WaterPump`, `RadioTower`,
//!   `TransitHub`, `Hospital`, `Prison`) with live `MatterProps` and graph edges.
//! - Knocking out or sabotaging an upstream node cascades offline status to
//!   dependent downstream nodes (blacking out cameras, radio, water, or prison
//!   locks) and enables real jailbreaks, heist blackouts, and supply blockades.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::chemistry::{MatterProps, Reaction, Stimulus};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UtilityKind {
    PowerPlant,
    Substation,
    WaterPump,
    RadioTower,
    TransitHub,
    Hospital,
    Prison,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UtilityNode {
    pub id: u64,
    pub name: String,
    pub society: String,
    pub kind: UtilityKind,
    pub matter: MatterProps,
    pub health: f32,
    pub powered: bool,
    pub feeds: Vec<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct InfrastructureWorld {
    pub next_id: u64,
    pub nodes: BTreeMap<u64, UtilityNode>,
}

impl InfrastructureWorld {
    pub fn add_node(
        &mut self,
        name: impl Into<String>,
        society: &str,
        kind: UtilityKind,
        feeds: Vec<u64>,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        let matter = match kind {
            UtilityKind::PowerPlant | UtilityKind::Substation | UtilityKind::RadioTower => {
                MatterProps::electronics()
            }
            UtilityKind::WaterPump => MatterProps::metal(),
            _ => MatterProps::default(),
        };
        self.nodes.insert(
            id,
            UtilityNode {
                id,
                name: name.into(),
                society: society.to_string(),
                kind,
                matter,
                health: 100.0,
                powered: true,
                feeds,
            },
        );
        id
    }

    /// Apply a physical stimulus (heat, EMP electricity, jammer) to a utility node
    /// and propagate cascading power/signal outages downstream.
    pub fn strike_node(&mut self, node_id: u64, stim: Stimulus) -> Vec<u64> {
        let mut knocked_out = Vec::new();
        let Some(node) = self.nodes.get_mut(&node_id) else {
            return knocked_out;
        };
        let reactions = node.matter.apply(stim, false);
        let severe = reactions.iter().any(|r| {
            matches!(
                r,
                Reaction::Ignited | Reaction::ArcSurge { .. } | Reaction::SignalBlinded
            )
        });
        if severe {
            node.health = (node.health - 45.0).max(0.0);
            if node.health <= 60.0 {
                node.powered = false;
                knocked_out.push(node_id);
            }
        }
        if !knocked_out.is_empty() {
            self.recompute_grid(&mut knocked_out);
        }
        knocked_out
    }

    /// Recompute downstream power: any non-generator node whose upstream feeders
    /// are all offline loses power too (cascading blackout).
    fn recompute_grid(&mut self, newly_offline: &mut Vec<u64>) {
        let active_generators: BTreeSet<u64> = self
            .nodes
            .values()
            .filter(|n| n.kind == UtilityKind::PowerPlant && n.powered)
            .map(|n| n.id)
            .collect();
        let mut reached = active_generators.clone();
        let mut frontier: Vec<u64> = active_generators.into_iter().collect();
        while let Some(cur) = frontier.pop() {
            if let Some(n) = self.nodes.get(&cur) {
                for &next in &n.feeds {
                    if self
                        .nodes
                        .get(&next)
                        .is_some_and(|dn| dn.health > 0.0 && dn.powered)
                        && reached.insert(next)
                    {
                        frontier.push(next);
                    }
                }
            }
        }
        for (id, node) in &mut self.nodes {
            if node.powered && !reached.contains(id) {
                node.powered = false;
                if !newly_offline.contains(id) {
                    newly_offline.push(*id);
                }
            }
        }
    }

    /// True if a society's `Prison` node is currently offline (enables jailbreak!).
    pub fn prison_blacked_out(&self, society: &str) -> bool {
        self.nodes
            .values()
            .any(|n| n.society == society && n.kind == UtilityKind::Prison && !n.powered)
    }

    /// Repair a damaged node back to full health and restore power.
    pub fn repair_node(&mut self, node_id: u64) -> bool {
        if let Some(n) = self.nodes.get_mut(&node_id) {
            n.health = 100.0;
            n.powered = true;
            n.matter.burning = false;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emp_strike_on_substation_cascades_blackout_to_prison_and_radio() {
        let mut infra = InfrastructureWorld::default();
        let radio = infra.add_node("Town Radio", "town", UtilityKind::RadioTower, vec![]);
        let prison = infra.add_node("County Jail", "town", UtilityKind::Prison, vec![]);
        let sub = infra.add_node(
            "Main Substation",
            "town",
            UtilityKind::Substation,
            vec![radio, prison],
        );
        let _plant = infra.add_node(
            "Valley Generator",
            "town",
            UtilityKind::PowerPlant,
            vec![sub],
        );

        assert!(!infra.prison_blacked_out("town"));
        let down = infra.strike_node(sub, Stimulus::Electricity(60.0));
        assert!(down.contains(&sub) && down.contains(&radio) && down.contains(&prison));
        assert!(
            infra.prison_blacked_out("town"),
            "blacking out the substation opens the jail"
        );
        assert!(infra.repair_node(sub));
    }
}
