//! Chems, Poisons, Antidotes, Stims & Tolerance (`alchemy.rs`).
//!
//! Pure engine-agnostic pharmacology & chemistry compounding layer: compound
//! stims, antidotes, rad-blockers, or poisons; track actor tolerance and
//! overdose risk.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Category of compounded chemical formula.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FormulaKind {
    Stimulant,
    Antidote,
    RadBlocker,
    Poison,
}

/// One compounded chemical batch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChemFormula {
    pub name: String,
    pub kind: FormulaKind,
    pub potency: f32,
    pub toxicity: f32,
}

/// Result of administering a chemical formula to an actor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DoseResult {
    pub effective_potency: f32,
    pub overdose_triggered: bool,
}

/// Complete pharmacology & tolerance tracker.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ChemLab {
    pub formulas: BTreeMap<String, ChemFormula>,
    /// `(actor, formula_name) -> tolerance (0.0..=1.0)`.
    pub tolerance: BTreeMap<(String, String), f32>,
    /// `actor -> cumulative toxicity (0.0..=1.0+)`.
    pub toxicity: BTreeMap<String, f32>,
}

impl ChemLab {
    pub fn register_formula(
        &mut self,
        name: impl Into<String>,
        kind: FormulaKind,
        potency: f32,
        toxicity: f32,
    ) {
        let n = name.into();
        self.formulas.insert(
            n.clone(),
            ChemFormula {
                name: n,
                kind,
                potency: potency.clamp(0.05, 1.0),
                toxicity: toxicity.clamp(0.0, 1.0),
            },
        );
    }

    pub fn administer(&mut self, actor: &str, formula_name: &str) -> Option<DoseResult> {
        let f = self.formulas.get(formula_name)?.clone();
        let tol = self
            .tolerance
            .entry((actor.to_string(), formula_name.to_string()))
            .or_insert(0.0);
        let eff = f.potency * (1.0 - *tol * 0.6);
        *tol = (*tol + 0.2).min(1.0);

        let tox = self.toxicity.entry(actor.to_string()).or_insert(0.0);
        if f.kind == FormulaKind::Antidote {
            *tox = (*tox - eff).max(0.0);
            return Some(DoseResult {
                effective_potency: eff,
                overdose_triggered: false,
            });
        }
        *tox += f.toxicity;
        Some(DoseResult {
            effective_potency: eff,
            overdose_triggered: *tox >= 1.0,
        })
    }

    /// Decay toxicity and tolerance naturally each day.
    pub fn step_day(&mut self) {
        for tox in self.toxicity.values_mut() {
            *tox = (*tox - 0.25).max(0.0);
        }
        for tol in self.tolerance.values_mut() {
            *tol = (*tol - 0.1).max(0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chem_compounding_tolerance_overdose_and_antidote_clearance_work() {
        let mut lab = ChemLab::default();
        lab.register_formula("reflex_stim", FormulaKind::Stimulant, 0.8, 0.6);
        lab.register_formula("charcoal_flush", FormulaKind::Antidote, 0.9, 0.0);

        let d1 = lab.administer("player", "reflex_stim").unwrap();
        assert!(!d1.overdose_triggered);
        let d2 = lab.administer("player", "reflex_stim").unwrap();
        assert!(d2.effective_potency < d1.effective_potency);
        assert!(d2.overdose_triggered);

        let cure = lab.administer("player", "charcoal_flush").unwrap();
        assert!(!cure.overdose_triggered);
        assert!(lab.toxicity["player"] < 1.0);
    }
}
