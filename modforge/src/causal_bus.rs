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
    CropWiped {
        district: String,
        crop: String,
        severity: f32,
    },
    PriceSpike {
        commodity: String,
        ratio: f32,
    },
    WithdrawalCrime {
        actor: String,
        district: String,
        substance: String,
    },
    LabRaided {
        owner: String,
        district: String,
        substance: String,
    },
    ForensicsSolved {
        society: String,
        suspect: String,
    },
    ExposePublished {
        target_faction: String,
        topic: String,
    },
    RefugeeInflux {
        origin: String,
        headcount: u32,
    },
    PoacherDemand {
        buyer_faction: String,
        substance: String,
        bounty: u32,
    },
    BankInsolvent {
        branch: String,
        district: String,
    },
    MutinyTriggered {
        company: String,
        former_employer: String,
    },
    /// Deep Sim 7: 3D cross-system causality impulses (Weather x MatterProps x Power x Sound/Sight x Economy).
    RainConductedArc {
        district: String,
        location: String,
    },
    PowerOutage {
        district: String,
    },
    AcousticAlert {
        source_pos: [f32; 3],
        radius_m: f32,
        kind: String,
    },
    SealedRoomOxygenLow {
        room: String,
        oxygen: f32,
    },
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
        let batch = std::mem::take(&mut self.pending);
        self.record_applied(day, &batch);
        batch
    }

    pub fn record_applied(&mut self, day: u32, batch: &[WorldImpulse]) {
        // O(1) bounded ring eviction (256 cap, 0 memmove) so saves stay lean.
        for imp in batch {
            if self.history.len() >= 256 {
                self.history.pop_front();
            }
            self.history.push_back((day, imp.clone()));
        }
    }
}

/// Concise 1-line human-readable causal explanation for any `WorldImpulse` (`OP-Polish 3`).
pub fn explain_impulse(imp: &WorldImpulse) -> String {
    match imp {
        WorldImpulse::CropWiped { district, crop, .. } => {
            format!("{crop} crop wiped in {district}")
        }
        WorldImpulse::PriceSpike { commodity, ratio } => {
            format!("{commodity} prices jumped {ratio:.1}x")
        }
        WorldImpulse::WithdrawalCrime {
            actor,
            district,
            substance,
        } => {
            format!("{actor} acted desperately over {substance} in {district}")
        }
        WorldImpulse::LabRaided {
            owner, district, ..
        } => format!("{owner} site raided in {district}"),
        WorldImpulse::ForensicsSolved { society, suspect } => {
            format!("{society} forensics traced {suspect}")
        }
        WorldImpulse::ExposePublished {
            target_faction,
            topic,
        } => format!("Press exposed {target_faction} on {topic}"),
        WorldImpulse::RefugeeInflux { origin, headcount } => {
            format!("{headcount} newcomers arrived from {origin}")
        }
        WorldImpulse::PoacherDemand { substance, .. } => format!("Surging demand for {substance}"),
        WorldImpulse::BankInsolvent { branch, district } => {
            format!("{branch} insolvent in {district}")
        }
        WorldImpulse::MutinyTriggered { company, .. } => format!("Workers walked out at {company}"),
        WorldImpulse::RainConductedArc { location, .. } => format!("Rain shorted {location}"),
        WorldImpulse::PowerOutage { district } => {
            format!("Substation breaker tripped in {district}")
        }
        WorldImpulse::AcousticAlert { kind, .. } => format!("Loud {kind} startled nearby citizens"),
        WorldImpulse::SealedRoomOxygenLow { room, .. } => format!("Low oxygen in sealed {room}"),
    }
}

/// Live 1-line causal tooltip explaining why a station or shop is offline or empty (`OP-Polish 3`).
pub fn explain_station_state(
    station: &str,
    grid_powered: bool,
    stock_qty: Option<u32>,
    latest_impulse: Option<&WorldImpulse>,
) -> Option<String> {
    if !grid_powered {
        let extra = latest_impulse
            .filter(|i| {
                matches!(
                    i,
                    WorldImpulse::PowerOutage { .. } | WorldImpulse::RainConductedArc { .. }
                )
            })
            .map(explain_impulse);
        return Some(match extra {
            Some(why) => format!("{station} Offline: {why}"),
            None => format!("{station} Offline: Substation Breaker Tripped"),
        });
    }
    if stock_qty == Some(0) {
        return Some(format!(
            "{station} Empty: Waiting on Conserved Supply Delivery"
        ));
    }
    None
}

/// Category for a fair exact-cause failure recap (`OP-Polish 3`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureKind {
    Death,
    Arrest,
    PowerOutage,
}

/// Build a clear, fair causal failure recap from the immediate cause plus up to 2 recent impulses (`OP-Polish 3`).
pub fn build_failure_recap(
    kind: FailureKind,
    immediate_cause: &str,
    recent: &[(u32, WorldImpulse)],
) -> String {
    let header = match kind {
        FailureKind::Death => "Fallen",
        FailureKind::Arrest => "Detained",
        FailureKind::PowerOutage => "Grid Outage",
    };
    let tail: Vec<String> = recent
        .iter()
        .rev()
        .take(2)
        .map(|(_, imp)| explain_impulse(imp))
        .collect();
    if tail.is_empty() {
        format!("{header}: {immediate_cause}")
    } else {
        format!("{header}: {immediate_cause} (Chain: {})", tail.join(" -> "))
    }
}

/// Live 1-line causal tooltip explaining why a reacting NPC is injured, spooked, or alarmed (`OP-Polish 3`).
pub fn explain_npc_state(
    name: &str,
    health_frac: f32,
    storm_warning: bool,
    latest_impulse: Option<&WorldImpulse>,
) -> Option<String> {
    if health_frac < 0.55 {
        return Some(format!("{name} Injured: Seeking Medical Aid"));
    }
    if storm_warning {
        return Some(format!("{name} Spooked: Storm Front Approaching"));
    }
    if let Some(imp @ WorldImpulse::AcousticAlert { .. }) = latest_impulse {
        return Some(format!("{name} Alarmed: {}", explain_impulse(imp)));
    }
    None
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

    #[test]
    fn op_polish_3_causal_tooltips_and_failure_recaps_are_legible() {
        let arc = WorldImpulse::RainConductedArc {
            district: "town".into(),
            location: "Plaza Transformer".into(),
        };
        let why = explain_station_state("Bakery Oven", false, Some(4), Some(&arc))
            .expect("offline explanation");
        assert!(why.contains("Bakery Oven Offline"));
        assert!(why.contains("Plaza Transformer"));

        let empty =
            explain_station_state("Market", true, Some(0), None).expect("empty explanation");
        assert!(empty.contains("Waiting on Conserved Supply"));
        assert!(explain_station_state("Market", true, Some(5), None).is_none());

        let recap = build_failure_recap(
            FailureKind::PowerOutage,
            "Basement purifier lost watts",
            &[(1, arc)],
        );
        assert!(recap.contains("Grid Outage"));
        assert!(recap.contains("Plaza Transformer"));

        let alert = WorldImpulse::AcousticAlert {
            source_pos: [0.0, 0.0, 0.0],
            radius_m: 25.0,
            kind: "Shattered window glass".into(),
        };
        assert!(
            explain_npc_state("Mara", 1.0, false, Some(&alert))
                .is_some_and(|s| s.contains("Alarmed"))
        );
        assert!(explain_npc_state("Mara", 0.3, false, None).is_some_and(|s| s.contains("Injured")));
        assert!(explain_npc_state("Mara", 1.0, true, None).is_some_and(|s| s.contains("Spooked")));
        assert!(explain_npc_state("Mara", 1.0, false, None).is_none());
    }
}
