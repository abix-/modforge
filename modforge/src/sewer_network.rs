//! Subterranean Sewers, Utility Tunnels & Hidden Passages (`sewer_network.rs`).
//!
//! Pure engine-agnostic underground graph connecting town manholes, bank
//! vaults, bunker annexes, and perimeter wall drains so actors can bypass
//! surface storms, police roadblocks, and CCTV cameras.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

/// One subterranean junction or access hatch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TunnelNode {
    pub id: String,
    pub district: String,
    pub flooded: bool,
    pub sealed: bool,
    pub neighbors: BTreeSet<String>,
}

/// Complete subterranean tunnel network.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TunnelNetwork {
    pub nodes: BTreeMap<String, TunnelNode>,
}

impl TunnelNetwork {
    pub fn add_node(&mut self, id: impl Into<String>, district: impl Into<String>) {
        let id_s = id.into();
        self.nodes.entry(id_s.clone()).or_insert_with(|| TunnelNode {
            id: id_s,
            district: district.into(),
            flooded: false,
            sealed: false,
            neighbors: BTreeSet::new(),
        });
    }

    pub fn connect(&mut self, a: &str, b: &str) -> bool {
        if !self.nodes.contains_key(a) || !self.nodes.contains_key(b) {
            return false;
        }
        self.nodes.get_mut(a).unwrap().neighbors.insert(b.to_string());
        self.nodes.get_mut(b).unwrap().neighbors.insert(a.to_string());
        true
    }

    pub fn set_sealed(&mut self, id: &str, sealed: bool) {
        if let Some(n) = self.nodes.get_mut(id) {
            n.sealed = sealed;
        }
    }

    pub fn set_flooded(&mut self, id: &str, flooded: bool) {
        if let Some(n) = self.nodes.get_mut(id) {
            n.flooded = flooded;
        }
    }

    /// Check if an actor can travel underground from `start` to `goal` without
    /// crossing sealed nodes (or flooded nodes unless `can_swim` is true).
    pub fn can_reach(&self, start: &str, goal: &str, can_swim: bool) -> bool {
        if !self.nodes.contains_key(start) || !self.nodes.contains_key(goal) {
            return false;
        }
        let mut visited = BTreeSet::new();
        let mut q = VecDeque::new();
        q.push_back(start.to_string());
        visited.insert(start.to_string());

        while let Some(cur) = q.pop_front() {
            if cur == goal {
                return true;
            }
            let Some(node) = self.nodes.get(&cur) else {
                continue;
            };
            if node.sealed || (node.flooded && !can_swim) {
                continue;
            }
            for nxt in &node.neighbors {
                if !visited.contains(nxt) {
                    visited.insert(nxt.clone());
                    q.push_back(nxt.clone());
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subterranean_tunnels_connect_bunker_to_bank_unless_sealed_or_flooded() {
        let mut net = TunnelNetwork::default();
        net.add_node("player_bunker", "suburb");
        net.add_node("storm_drain", "town");
        net.add_node("bank_vault", "town");
        assert!(net.connect("player_bunker", "storm_drain"));
        assert!(net.connect("storm_drain", "bank_vault"));

        assert!(net.can_reach("player_bunker", "bank_vault", false));
        net.set_flooded("storm_drain", true);
        assert!(!net.can_reach("player_bunker", "bank_vault", false));
        assert!(net.can_reach("player_bunker", "bank_vault", true));

        net.set_sealed("storm_drain", true);
        assert!(!net.can_reach("player_bunker", "bank_vault", true));
    }
}
