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
