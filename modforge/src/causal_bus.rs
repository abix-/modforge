//! Cross-Layer Causal Event Bus ("Butterfly Effect" Engine, `causal_bus.rs`).
//!
//! Pure engine-agnostic causal glue connecting `UniverseSim`'s 55+ subsystems
//! so events in one layer *actually cause* concrete consequences in others:
//! - Storm crop wipe -> food market shortage & price spike -> starving/withdrawal
//!   NPC crime -> `WantedWorld` witness report -> `ForensicsLab` trace ->
//!   `LegalAndBountyBoard` bounty -> `PrisonSystem` detention.
//! - Drug lab raid -> `PressBureau` exposé -> `ElectionBoard` smear/swing ->
//!   `BallotMeasure::LegalizeItem` -> cartel revenue collapse -> `TerritoryBoard` turf war.
//! - Alien `SpeciesBiology` x `ChemVector` -> poacher contracts -> `SmugglingNetwork`
//!   contraband flow -> `BlackMarketExchange` dirty cash -> `PropertyLedger` laundering.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

/// A concrete cross-layer causal event emitted by one simulation layer and
/// consumed by downstream layers on the same tick/day.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum WorldImpulse {
    CropWiped { district: String, crop: String, severity: f32 },
    PriceSpike { commodity: String, ratio: f32 },
    WithdrawalCrime { actor: String, district: String, substance: String },
    LabRaided { owner: String, district: String, substance: String },
    ForensicsSolved { society: String, suspect: String },
    ExposePublished { target_faction: String, topic: String },
    RefugeeInflux { origin: String, headcount: u32 },
    PoacherDemand { buyer_faction: String, substance: String, bounty: u32 },
    BankInsolvent { branch: String, district: String },
    MutinyTriggered { company: String, former_employer: String },
    /// Deep Sim 7: 3D cross-system causality impulses (Weather x MatterProps x Power x Sound/Sight x Economy).
    RainConductedArc { district: String, location: String },
    PowerOutage { district: String },
    AcousticAlert { source_pos: [f32; 3], radius_m: f32, kind: String },
    SealedRoomOxygenLow { room: String, oxygen: f32 },
}

/// Bounded deterministic causal queue processed inside `UniverseSim::step_day`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CausalBus {
    pub pending: Vec<WorldImpulse>,
    pub history: VecDeque<(u32, WorldImpulse)>,
}

impl CausalBus {
    pub fn emit(&mut self, impulse: WorldImpulse) {
        self.pending.push(impulse);
    }

    pub fn latest(&self) -> Option<&(u32, WorldImpulse)> {
        self.history.back()
    }

    pub fn drain_for_day(&mut self, day: u32) -> Vec<WorldImpulse> {
        let batch: Vec<WorldImpulse> = self.pending.drain(..).collect();
        // O(1) bounded ring eviction (256 cap, 0 memmove) so saves stay lean.
        for imp in &batch {
            if self.history.len() >= 256 {
                self.history.pop_front();
            }
            self.history.push_back((day, imp.clone()));
        }
        batch
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn causal_bus_queues_drains_and_caps_history() {
        let mut bus = CausalBus::default();
        bus.emit(WorldImpulse::CropWiped {
            district: "town".into(),
            crop: "wheat".into(),
            severity: 0.9,
        });
        let drained = bus.drain_for_day(1);
        assert_eq!(drained.len(), 1);
        assert!(bus.pending.is_empty());
        assert_eq!(bus.history.len(), 1);

        for day in 2..=305u32 {
            bus.emit(WorldImpulse::PowerOutage {
                district: format!("d_{day}"),
            });
            let _ = bus.drain_for_day(day);
        }
        assert_eq!(bus.history.len(), 256);
        assert_eq!(bus.latest().map(|(d, _)| *d), Some(305));
        assert_eq!(bus.history.front().map(|(d, _)| *d), Some(50));
    }
}
