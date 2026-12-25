//! Multi-Society Reputation, Fame/Infamy & Symbiote Host Nemesis Memory
//! (Mega-Batch #3, topside-goal North Star).
//!
//! Tracks per-actor/faction standing across every society (`fame`, `infamy`,
//! `honor`) AND remembers what a symbiote player forced a host NPC to do before
//! jumping to another body (Start 2: "hosts remember what you made them do even
//! after you leave them for another body". Spawning sworn allies or vengeful
//! Nemeses organically!).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::actor::ActorId;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Standing {
    pub fame: f32,
    pub infamy: f32,
    pub honor: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HostDeed {
    ForcedMurder,
    ForcedTheft,
    SavedLife,
    WonOffice,
    StarvedBody,
    BuiltHome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HostStance {
    SwornAlly,
    Neutral,
    Resentful,
    VengefulNemesis,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HostMemoryTrail {
    pub deeds_by_host: BTreeMap<ActorId, Vec<HostDeed>>,
}

impl HostMemoryTrail {
    pub fn record(&mut self, host: ActorId, deed: HostDeed) {
        self.deeds_by_host.entry(host).or_default().push(deed);
    }

    /// How a former host NPC feels about the symbiote after control leaves them.
    pub fn stance_of(&self, host: ActorId) -> HostStance {
        let Some(deeds) = self.deeds_by_host.get(&host) else {
            return HostStance::Neutral;
        };
        let mut score = 0i32;
        for d in deeds {
            score += match d {
                HostDeed::ForcedMurder => -3,
                HostDeed::ForcedTheft | HostDeed::StarvedBody => -1,
                HostDeed::SavedLife | HostDeed::WonOffice => 2,
                HostDeed::BuiltHome => 1,
            };
        }
        if score <= -3 {
            HostStance::VengefulNemesis
        } else if score < 0 {
            HostStance::Resentful
        } else if score >= 2 {
            HostStance::SwornAlly
        } else {
            HostStance::Neutral
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ReputationBoard {
    /// `(society, actor_or_faction)` -> `Standing`.
    pub standings: BTreeMap<(String, String), Standing>,
    pub host_memory: HostMemoryTrail,
}

impl ReputationBoard {
    pub fn adjust(&mut self, society: &str, subject: &str, dfame: f32, dinfamy: f32, dhonor: f32) {
        let s = self
            .standings
            .entry((society.to_string(), subject.to_string()))
            .or_default();
        s.fame = (s.fame + dfame).clamp(0.0, 100.0);
        s.infamy = (s.infamy + dinfamy).clamp(0.0, 100.0);
        s.honor = (s.honor + dhonor).clamp(-100.0, 100.0);
    }

    pub fn of(&self, society: &str, subject: &str) -> Standing {
        self.standings
            .get(&(society.to_string(), subject.to_string()))
            .copied()
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_remembers_forced_deeds_and_becomes_ally_or_nemesis_after_departure() {
        let mut rep = ReputationBoard::default();
        rep.adjust("town", "player", 10.0, 35.0, -20.0);
        assert!(rep.of("town", "player").infamy > 30.0);

        let host_a = ActorId(7);
        rep.host_memory.record(host_a, HostDeed::ForcedMurder);
        assert_eq!(
            rep.host_memory.stance_of(host_a),
            HostStance::VengefulNemesis
        );

        let host_b = ActorId(8);
        rep.host_memory.record(host_b, HostDeed::SavedLife);
        assert_eq!(rep.host_memory.stance_of(host_b), HostStance::SwornAlly);
    }
}
