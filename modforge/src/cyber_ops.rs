//! Hacking, Radio Jamming, Drone Hijacking & Surveillance Spoofing (`cyber_ops.rs`).
//!
//! Pure engine-agnostic electronic warfare & intrusion layer: hack local CCTV
//! DVRs, jam cloud surveillance uplinks, hijack autonomous security drones, or
//! inject spoofed feeds into human or alien broadcast networks.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Type of networked target node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CyberNodeKind {
    CctvDvr,
    CloudRelay,
    SecurityDrone,
    BroadcastUplink,
    VaultLock,
}

/// One hackable electronic node in the world.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CyberNode {
    pub id: String,
    pub owner_faction: String,
    pub kind: CyberNodeKind,
    /// Security rating (0.1..=1.0).
    pub firewall: f32,
    pub jammed_secs: f32,
    pub compromised_by: Option<String>,
    pub trace_alert: f32,
}

/// Outcome of an intrusion attempt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HackOutcome {
    Compromised,
    TraceAlertTriggered,
    NotFound,
}

/// Complete electronic warfare & cyber-ops grid.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CyberOpsGrid {
    pub nodes: BTreeMap<String, CyberNode>,
}

impl CyberOpsGrid {
    pub fn register_node(
        &mut self,
        id: impl Into<String>,
        owner_faction: impl Into<String>,
        kind: CyberNodeKind,
        firewall: f32,
    ) {
        let id_s = id.into();
        self.nodes.insert(
            id_s.clone(),
            CyberNode {
                id: id_s,
                owner_faction: owner_faction.into(),
                kind,
                firewall: firewall.clamp(0.1, 1.0),
                jammed_secs: 0.0,
                compromised_by: None,
                trace_alert: 0.0,
            },
        );
    }

    pub fn jam_node(&mut self, node_id: &str, duration_secs: f32) -> bool {
        let Some(node) = self.nodes.get_mut(node_id) else {
            return false;
        };
        node.jammed_secs = node.jammed_secs.max(duration_secs.max(0.0));
        true
    }

    pub fn is_jammed(&self, node_id: &str) -> bool {
        self.nodes.get(node_id).is_some_and(|n| n.jammed_secs > 0.0)
    }

    /// Attempt to compromise a node (e.g. wipe DVR, open VaultLock, hijack SecurityDrone).
    pub fn attempt_hack(&mut self, node_id: &str, hacker: &str, skill: f32, has_exploit: bool) -> HackOutcome {
        let Some(node) = self.nodes.get_mut(node_id) else {
            return HackOutcome::NotFound;
        };
        let bonus = if has_exploit { 0.35 } else { 0.0 };
        let jam_bonus = if node.jammed_secs > 0.0 { 0.15 } else { 0.0 };
        let power = (skill.clamp(0.0, 1.0) + bonus + jam_bonus).min(1.5);

        if power >= node.firewall {
            node.compromised_by = Some(hacker.to_string());
            HackOutcome::Compromised
        } else {
            node.trace_alert = (node.trace_alert + 0.5).min(1.0);
            HackOutcome::TraceAlertTriggered
        }
    }

    /// Advance active jammers by `dt_secs`.
    pub fn tick(&mut self, dt_secs: f32) {
        for node in self.nodes.values_mut() {
            if node.jammed_secs > 0.0 {
                node.jammed_secs = (node.jammed_secs - dt_secs.max(0.0)).max(0.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cyber_ops_jamming_hacking_and_trace_alerts_work_dry() {
        let mut grid = CyberOpsGrid::default();
        grid.register_node("bank_dvr", "town", CyberNodeKind::CctvDvr, 0.7);
        grid.register_node("alien_drone_1", "alien_network", CyberNodeKind::SecurityDrone, 0.9);

        assert_eq!(grid.attempt_hack("alien_drone_1", "player", 0.4, false), HackOutcome::TraceAlertTriggered);
        assert!(grid.nodes["alien_drone_1"].trace_alert > 0.0);

        assert!(grid.jam_node("bank_dvr", 30.0));
        assert!(grid.is_jammed("bank_dvr"));
        assert_eq!(grid.attempt_hack("bank_dvr", "player", 0.6, false), HackOutcome::Compromised);
        assert_eq!(grid.nodes["bank_dvr"].compromised_by.as_deref(), Some("player"));

        grid.tick(35.0);
        assert!(!grid.is_jammed("bank_dvr"));
    }
}
