//! Emergent town rumor & social memory network (`npc_memories_gossip.rs`).
//!
//! Witnessed events propagate hop-by-hop between neighbors at shops, diners,
//! and bars with organic truth decay, shaping town reputation and alerts.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One piece of town gossip spreading between NPCs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TownGossip {
    pub id: u64,
    pub subject: String,
    pub summary: String,
    pub truth_clarity: f32,
    pub hops: u32,
    pub sentiment: f32,
}

/// Network tracking active rumors and per-subject town reputation.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GossipNetwork {
    pub active: Vec<TownGossip>,
    pub reputation: BTreeMap<String, f32>,
    next_id: u64,
}

impl GossipNetwork {
    /// Inject a freshly witnessed deed into the town gossip web.
    pub fn witness(&mut self, subject: impl Into<String>, summary: impl Into<String>, sentiment: f32) -> u64 {
        self.next_id += 1;
        let subj = subject.into();
        let entry = self.reputation.entry(subj.clone()).or_insert(0.0);
        *entry = (*entry + sentiment).clamp(-100.0, 100.0);
        self.active.push(TownGossip {
            id: self.next_id,
            subject: subj,
            summary: summary.into(),
            truth_clarity: 1.0,
            hops: 0,
            sentiment,
        });
        self.next_id
    }

    /// Propagate rumors one social hop (at diner/bar/grocery), decaying clarity
    /// and spreading reputation impact across town.
    pub fn spread_hop(&mut self) {
        for g in &mut self.active {
            g.hops = g.hops.saturating_add(1);
            g.truth_clarity *= 0.82;
            let entry = self.reputation.entry(g.subject.clone()).or_insert(0.0);
            *entry = (*entry + g.sentiment * g.truth_clarity * 0.25).clamp(-100.0, 100.0);
        }
        self.active.retain(|g| g.truth_clarity >= 0.15);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gossip_spreads_with_decay_and_updates_town_reputation() {
        let mut net = GossipNetwork::default();
        net.witness("player", "helped repair the substation", 12.0);
        net.spread_hop();
        assert!(net.reputation["player"] > 12.0);
        assert_eq!(net.active[0].hops, 1);
    }
}
