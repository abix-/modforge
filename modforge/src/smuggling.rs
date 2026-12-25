//! Smuggling, Checkpoints & Contraband Inspection (`smuggling.rs`).
//!
//! Pure engine-agnostic border & checkpoint system: faction checkpoints
//! scan passing cargo (human or alien) for banned items; smugglers use
//! hidden compartments, forged manifests, or bribed inspectors to slip
//! contraband past checkpoints. Caught smugglers trigger `WantedWorld`
//! crime reports and confiscations.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// A border or district checkpoint run by a faction.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Checkpoint {
    pub id: String,
    pub faction: String,
    /// Inspection thoroughness (0.1..=1.0).
    pub scrutiny: f32,
    /// Inspector corruptibility (0.0..=1.0).
    pub corruptibility: f32,
    /// Items banned through this checkpoint.
    pub banned_items: BTreeSet<String>,
}

/// Outcome of passing a checkpoint with cargo.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InspectionOutcome {
    Cleared,
    ClearedByBribe { paid: i64 },
    Confiscated { seized: Vec<String> },
}

/// Complete smuggling and checkpoint network.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SmugglingNetwork {
    pub checkpoints: BTreeMap<String, Checkpoint>,
    pub forged_manifests: BTreeSet<String>,
}

impl SmugglingNetwork {
    pub fn add_checkpoint(
        &mut self,
        id: impl Into<String>,
        faction: impl Into<String>,
        scrutiny: f32,
        corruptibility: f32,
        banned: &[&str],
    ) {
        let id_s = id.into();
        self.checkpoints.insert(
            id_s.clone(),
            Checkpoint {
                id: id_s,
                faction: faction.into(),
                scrutiny: scrutiny.clamp(0.1, 1.0),
                corruptibility: corruptibility.clamp(0.0, 1.0),
                banned_items: banned.iter().map(|s| s.to_string()).collect(),
            },
        );
    }

    pub fn issue_forged_manifest(&mut self, actor: impl Into<String>) {
        self.forged_manifests.insert(actor.into());
    }

    /// Pass cargo through a checkpoint.
    /// `concealment` (0.0..=1.0) comes from vehicle hidden compartments or disguises.
    pub fn inspect_cargo(
        &mut self,
        checkpoint_id: &str,
        actor: &str,
        cargo: &[String],
        concealment: f32,
        bribe_offer: i64,
    ) -> InspectionOutcome {
        let Some(cp) = self.checkpoints.get(checkpoint_id) else {
            return InspectionOutcome::Cleared;
        };
        let contraband: Vec<String> = cargo
            .iter()
            .filter(|item| cp.banned_items.contains(*item))
            .cloned()
            .collect();
        if contraband.is_empty() {
            return InspectionOutcome::Cleared;
        }

        let manifest_bonus = if self.forged_manifests.contains(actor) {
            0.35
        } else {
            0.0
        };
        let effective_conceal = (concealment.clamp(0.0, 1.0) + manifest_bonus).min(1.0);
        if effective_conceal >= cp.scrutiny {
            return InspectionOutcome::Cleared;
        }

        let bribe_threshold = ((1.0 - cp.corruptibility) * 500.0) as i64;
        if cp.corruptibility > 0.15 && bribe_offer >= bribe_threshold.max(50) {
            return InspectionOutcome::ClearedByBribe { paid: bribe_offer };
        }

        InspectionOutcome::Confiscated { seized: contraband }
    }
}

/// LOTJ Depth 4: Multi-stage supply chain stage (`Extract -> Refine -> Assemble -> Retail`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SupplyStage {
    Extract,
    Refine,
    Assemble,
    Retail,
}

impl SupplyStage {
    pub fn next(self) -> Option<Self> {
        match self {
            Self::Extract => Some(Self::Refine),
            Self::Refine => Some(Self::Assemble),
            Self::Assemble => Some(Self::Retail),
            Self::Retail => None,
        }
    }

    pub fn value_multiplier(self) -> f32 {
        match self {
            Self::Extract => 1.0,
            Self::Refine => 1.65,
            Self::Assemble => 2.55,
            Self::Retail => 3.40,
        }
    }
}

/// A live commodity batch moving through a multi-stage supply chain.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SupplyBatch {
    pub id: u64,
    pub item_id: String,
    pub qty: u32,
    pub stage: SupplyStage,
    pub contraband: bool,
    pub owner_org_id: Option<u64>,
}

impl SupplyBatch {
    /// Advance this batch to the next industrial stage (e.g. raw ore -> refined alloy -> weapon -> retail).
    pub fn advance_stage(&mut self) -> bool {
        if let Some(next) = self.stage.next() {
            self.stage = next;
            true
        } else {
            false
        }
    }

    /// Compute live sale value at legal retail vs black-market fence.
    pub fn sale_value(&self, base_market_price: f32, at_black_market: bool) -> i64 {
        let stage_mult = self.stage.value_multiplier();
        let fence_mult = match (self.contraband, at_black_market) {
            (true, true) => 1.85,
            (true, false) => 0.0,
            (false, true) => 0.72,
            (false, false) => 1.0,
        };
        ((base_market_price * stage_mult * fence_mult).round() as i64 * self.qty as i64).max(0)
    }
}

/// Endgame LOTJ 4: Active interactive 3D police checkpoint stop awaiting driver choice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CheckpointStop {
    pub driver_id: u64,
    pub officer_name: String,
    pub checkpoint_id: String,
    pub cargo: Vec<String>,
    pub bribe_demand: i64,
    pub conceal_rating: f32,
}

/// Driver's interactive choice at a live 3D police checkpoint stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StopAction {
    SubmitInspection,
    OfferBribe(i64),
    PresentForgedManifest,
    FleeCheckpoint,
}

impl SmugglingNetwork {
    /// Endgame LOTJ 4: Resolve an interactive checkpoint stop based on driver choice.
    pub fn resolve_stop(&mut self, stop: &CheckpointStop, action: StopAction) -> InspectionOutcome {
        let actor_key = if stop.driver_id == 1 {
            "player".to_string()
        } else {
            format!("actor_{}", stop.driver_id)
        };
        match action {
            StopAction::SubmitInspection => self.inspect_cargo(
                &stop.checkpoint_id,
                &actor_key,
                &stop.cargo,
                stop.conceal_rating,
                0,
            ),
            StopAction::OfferBribe(amount) => self.inspect_cargo(
                &stop.checkpoint_id,
                &actor_key,
                &stop.cargo,
                stop.conceal_rating,
                amount,
            ),
            StopAction::PresentForgedManifest => {
                self.issue_forged_manifest(&actor_key);
                self.inspect_cargo(
                    &stop.checkpoint_id,
                    &actor_key,
                    &stop.cargo,
                    stop.conceal_rating,
                    0,
                )
            }
            StopAction::FleeCheckpoint => InspectionOutcome::Confiscated { seized: Vec::new() },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkpoints_detect_contraband_unless_concealed_forged_or_bribed() {
        let mut net = SmugglingNetwork::default();
        net.add_checkpoint("north_gate", "town", 0.7, 0.6, &["alien_core", "moonshine"]);

        let cargo = vec!["scrap".to_string(), "alien_core".to_string()];
        assert_eq!(
            net.inspect_cargo("north_gate", "smuggler", &cargo, 0.2, 0),
            InspectionOutcome::Confiscated {
                seized: vec!["alien_core".to_string()]
            }
        );

        assert_eq!(
            net.inspect_cargo("north_gate", "smuggler", &cargo, 0.2, 250),
            InspectionOutcome::ClearedByBribe { paid: 250 }
        );

        net.issue_forged_manifest("smuggler");
        assert_eq!(
            net.inspect_cargo("north_gate", "smuggler", &cargo, 0.4, 0),
            InspectionOutcome::Cleared
        );
    }
}
