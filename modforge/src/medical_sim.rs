//! Trauma, Cybernetics, Mutations & Black-Market Clinics (`medical_sim.rs`).
//!
//! Pure engine-agnostic medical & augmentation layer: localized injuries
//! (bleeding, fracture, radiation burn), field triage vs clinic surgery,
//! cybernetic/alien implants, and storm-induced mutations.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A localized injury or condition on an actor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TraumaKind {
    Bleeding,
    Fracture,
    RadiationBurn,
    Concussion,
    Infection,
}

/// Installed cybernetic or alien biological augmentation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Augment {
    pub name: String,
    pub speed_bonus: f32,
    pub armor_bonus: f32,
    pub stealth_bonus: f32,
    pub rejection_risk: f32,
}

/// Complete medical chart for one living actor.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MedicalChart {
    pub traumas: Vec<TraumaKind>,
    pub augments: Vec<Augment>,
    pub mutations: Vec<String>,
    pub stability: f32,
}

/// Complete medical & augmentation ledger across all actors.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MedicalSystem {
    pub charts: BTreeMap<String, MedicalChart>,
}

impl MedicalSystem {
    fn chart_mut(&mut self, actor: &str) -> &mut MedicalChart {
        self.charts
            .entry(actor.to_string())
            .or_insert_with(|| MedicalChart {
                stability: 1.0,
                ..Default::default()
            })
    }

    pub fn inflict_trauma(&mut self, actor: &str, trauma: TraumaKind) {
        let c = self.chart_mut(actor);
        if !c.traumas.contains(&trauma) {
            c.traumas.push(trauma);
        }
        c.stability = (c.stability - 0.15).max(0.0);
    }

    pub fn treat_trauma(&mut self, actor: &str, trauma: &TraumaKind) -> bool {
        let Some(c) = self.charts.get_mut(actor) else {
            return false;
        };
        let before = c.traumas.len();
        c.traumas.retain(|t| t != trauma);
        if c.traumas.len() < before {
            c.stability = (c.stability + 0.15).min(1.0);
            true
        } else {
            false
        }
    }

    pub fn install_augment(&mut self, actor: &str, augment: Augment) -> bool {
        let c = self.chart_mut(actor);
        if c.augments.iter().any(|a| a.name == augment.name) {
            return false;
        }
        c.stability = (c.stability - augment.rejection_risk.clamp(0.0, 0.5)).max(0.1);
        c.augments.push(augment);
        true
    }

    pub fn record_mutation(&mut self, actor: &str, mutation: impl Into<String>) {
        let m = mutation.into();
        let c = self.chart_mut(actor);
        if !c.mutations.contains(&m) {
            c.mutations.push(m);
        }
    }

    pub fn total_bonuses(&self, actor: &str) -> (f32, f32, f32) {
        let Some(c) = self.charts.get(actor) else {
            return (0.0, 0.0, 0.0);
        };
        c.augments.iter().fold((0.0, 0.0, 0.0), |(sp, ar, st), a| {
            (sp + a.speed_bonus, ar + a.armor_bonus, st + a.stealth_bonus)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trauma_triage_cybernetics_and_storm_mutations_work_dry() {
        let mut med = MedicalSystem::default();
        med.inflict_trauma("player", TraumaKind::Bleeding);
        med.inflict_trauma("player", TraumaKind::Fracture);
        assert!(med.treat_trauma("player", &TraumaKind::Bleeding));
        assert_eq!(med.charts["player"].traumas, vec![TraumaKind::Fracture]);

        assert!(med.install_augment(
            "player",
            Augment {
                name: "subdermal_weave".into(),
                speed_bonus: 0.1,
                armor_bonus: 15.0,
                stealth_bonus: 0.05,
                rejection_risk: 0.1,
            }
        ));
        med.record_mutation("player", "rad_resistant_skin");
        let (sp, ar, st) = med.total_bonuses("player");
        assert!((sp - 0.1).abs() < 1e-5);
        assert!((ar - 15.0).abs() < 1e-5);
        assert!((st - 0.05).abs() < 1e-5);
        assert_eq!(med.charts["player"].mutations, vec!["rad_resistant_skin".to_string()]);
    }
}
