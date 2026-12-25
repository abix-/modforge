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
    BankLedger,
    PoliceDispatch,
    ComlinkRelay,
}

/// A forensic entry recorded whenever someone slices, jams, or wipes a node.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ForensicLogEntry {
    pub tick: u64,
    pub node_id: String,
    pub actor_alias: String,
    pub action: String,
    pub traced: bool,
}

/// Encrypted comlink radio channel (LOTJ comlink / frequency scanning).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComlinkChannel {
    pub frequency_mhz: u32,
    pub owner_org: String,
    pub encryption_strength: f32,
    pub recent_transmissions: Vec<(u64, String, String)>,
}

/// Physical planted GPS/RF tracking bug placed on an NPC or vehicle (LOTJ espionage).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlantedTracker {
    pub target_actor_id: u64,
    pub planter_actor_id: u64,
    pub installed_tick: u64,
    pub battery_ticks: u64,
    pub active: bool,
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
    /// LOTJ Depth 3: Encrypted radio comlink frequencies.
    #[serde(default)]
    pub channels: BTreeMap<u32, ComlinkChannel>,
    /// LOTJ Depth 3: Forensic intrusion audit trail (wipeable by skilled slicers).
    #[serde(default)]
    pub forensic_logs: Vec<ForensicLogEntry>,
    /// Endgame LOTJ 3: Planted physical tracking bugs on NPCs and vehicles.
    #[serde(default)]
    pub trackers: Vec<PlantedTracker>,
    /// Endgame LOTJ 3: Active handheld comlink frequency per actor (MHz).
    #[serde(default)]
    pub tuned_frequency: BTreeMap<u64, u32>,
    /// Rev 8: Persistent installed netrunning backdoors (`node_id -> (hacker, tier)`).
    #[serde(default)]
    pub backdoors: BTreeMap<String, (String, u32)>,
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

    /// Attempt to compromise a node (e.g. wipe DVR, open VaultLock, slice BankLedger,
    /// spoof PoliceDispatch) and record a forensic log entry.
    pub fn attempt_hack(
        &mut self,
        node_id: &str,
        hacker: &str,
        skill: f32,
        has_exploit: bool,
    ) -> HackOutcome {
        self.attempt_hack_at(node_id, hacker, skill, has_exploit, 0)
    }

    /// Timestamped intrusion attempt that writes to `forensic_logs`.
    pub fn attempt_hack_at(
        &mut self,
        node_id: &str,
        hacker: &str,
        skill: f32,
        has_exploit: bool,
        tick: u64,
    ) -> HackOutcome {
        let Some(node) = self.nodes.get_mut(node_id) else {
            return HackOutcome::NotFound;
        };
        let bonus = if has_exploit { 0.35 } else { 0.0 };
        let jam_bonus = if node.jammed_secs > 0.0 { 0.15 } else { 0.0 };
        let power = (skill.clamp(0.0, 1.0) + bonus + jam_bonus).min(1.5);

        if power >= node.firewall {
            node.compromised_by = Some(hacker.to_string());
            self.forensic_logs.push(ForensicLogEntry {
                tick,
                node_id: node_id.to_string(),
                actor_alias: hacker.to_string(),
                action: "compromised".to_string(),
                traced: false,
            });
            HackOutcome::Compromised
        } else {
            node.trace_alert = (node.trace_alert + 0.5).min(1.0);
            self.forensic_logs.push(ForensicLogEntry {
                tick,
                node_id: node_id.to_string(),
                actor_alias: hacker.to_string(),
                action: "trace_alert".to_string(),
                traced: true,
            });
            HackOutcome::TraceAlertTriggered
        }
    }

    /// Wipe forensic intrusion logs for a compromised node (LOTJ counter-intel).
    pub fn wipe_logs(&mut self, node_id: &str, hacker: &str, skill: f32) -> bool {
        let ok = self.nodes.get(node_id).is_some_and(|n| {
            n.compromised_by.as_deref() == Some(hacker) && skill >= n.firewall * 0.8
        });
        if ok {
            self.forensic_logs.retain(|e| e.node_id != node_id);
        }
        ok
    }

    /// Open or broadcast on an encrypted comlink frequency.
    pub fn transmit_comlink(
        &mut self,
        freq_mhz: u32,
        owner_org: &str,
        encryption: f32,
        tick: u64,
        speaker: &str,
        message: &str,
    ) {
        let ch = self
            .channels
            .entry(freq_mhz)
            .or_insert_with(|| ComlinkChannel {
                frequency_mhz: freq_mhz,
                owner_org: owner_org.to_string(),
                encryption_strength: encryption.clamp(0.0, 1.0),
                recent_transmissions: Vec::new(),
            });
        ch.recent_transmissions
            .push((tick, speaker.to_string(), message.to_string()));
        if ch.recent_transmissions.len() > 24 {
            ch.recent_transmissions.remove(0);
        }
    }

    /// Scan and intercept an encrypted comlink channel if `slicing_skill >= encryption`.
    pub fn intercept_comlink(
        &self,
        freq_mhz: u32,
        slicing_skill: f32,
    ) -> Option<Vec<(u64, String, String)>> {
        let ch = self.channels.get(&freq_mhz)?;
        if slicing_skill >= ch.encryption_strength {
            Some(ch.recent_transmissions.clone())
        } else {
            None
        }
    }

    /// Endgame LOTJ 3: Plant a physical RF tracker bug on a target actor or vehicle.
    pub fn plant_tracker(
        &mut self,
        planter_actor_id: u64,
        target_actor_id: u64,
        tick: u64,
        battery_ticks: u64,
    ) {
        self.trackers.retain(|t| {
            !(t.planter_actor_id == planter_actor_id && t.target_actor_id == target_actor_id)
        });
        self.trackers.push(PlantedTracker {
            target_actor_id,
            planter_actor_id,
            installed_tick: tick,
            battery_ticks: battery_ticks.max(600),
            active: true,
        });
    }

    /// Return all active tracked target IDs planted by `planter_actor_id` at `now_tick`.
    pub fn active_trackers_for(&self, planter_actor_id: u64, now_tick: u64) -> Vec<u64> {
        self.trackers
            .iter()
            .filter(|t| {
                t.active
                    && t.planter_actor_id == planter_actor_id
                    && now_tick.saturating_sub(t.installed_tick) < t.battery_ticks
            })
            .map(|t| t.target_actor_id)
            .collect()
    }

    /// Sweep and disable any planted tracker bugs on `target_actor_id`.
    pub fn sweep_trackers(&mut self, target_actor_id: u64) -> usize {
        let mut removed = 0;
        for t in &mut self.trackers {
            if t.active && t.target_actor_id == target_actor_id {
                t.active = false;
                removed += 1;
            }
        }
        removed
    }

    /// Tune an actor's handheld comlink to a specific frequency (e.g. 462, 510, 666 MHz).
    pub fn tune_comlink(&mut self, actor_id: u64, freq_mhz: u32) {
        self.tuned_frequency.insert(actor_id, freq_mhz);
    }

    /// Rev 8: Install a persistent backdoor on a compromised node (passively siphons credits/intel!).
    pub fn install_backdoor(&mut self, node_id: &str, hacker: &str, tier: u32) -> bool {
        let ok = self
            .nodes
            .get(node_id)
            .is_some_and(|n| n.compromised_by.as_deref() == Some(hacker));
        if ok {
            self.backdoors
                .insert(node_id.to_string(), (hacker.to_string(), tier.max(1)));
        }
        ok
    }

    /// Rev 8: Passively siphon credits from all active backdoors owned by `hacker`.
    pub fn siphon_backdoors(&self, hacker: &str) -> (usize, i64) {
        let mut count = 0usize;
        let mut payout = 0i64;
        for (owner, tier) in self.backdoors.values() {
            if owner == hacker {
                count += 1;
                payout += 90 * (*tier as i64);
            }
        }
        (count, payout)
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
        grid.register_node(
            "alien_drone_1",
            "alien_network",
            CyberNodeKind::SecurityDrone,
            0.9,
        );

        assert_eq!(
            grid.attempt_hack("alien_drone_1", "player", 0.4, false),
            HackOutcome::TraceAlertTriggered
        );
        assert!(grid.nodes["alien_drone_1"].trace_alert > 0.0);

        assert!(grid.jam_node("bank_dvr", 30.0));
        assert!(grid.is_jammed("bank_dvr"));
        assert_eq!(
            grid.attempt_hack("bank_dvr", "player", 0.6, false),
            HackOutcome::Compromised
        );
        assert_eq!(
            grid.nodes["bank_dvr"].compromised_by.as_deref(),
            Some("player")
        );

        grid.tick(35.0);
        assert!(!grid.is_jammed("bank_dvr"));
    }
}
