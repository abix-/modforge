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
        Some(self.apply_formula(actor, self.formulas.get(formula_name)?.clone()))
    }

    pub fn citizen_key(id: u64) -> String {
        format!("citizen:{id}")
    }

    pub fn move_history(&mut self, from: &str, citizen: u64) {
        let to = Self::citizen_key(citizen);
        if from == to {
            return;
        }
        if let Some(value) = self.toxicity.remove(from) {
            self.toxicity.entry(to.clone()).or_insert(value);
        }
        let keys: Vec<_> = self
            .tolerance
            .keys()
            .filter(|(who, _)| who == from)
            .cloned()
            .collect();
        for key in keys {
            if let Some(value) = self.tolerance.remove(&key) {
                self.tolerance.entry((to.clone(), key.1)).or_insert(value);
            }
        }
    }

    pub(crate) fn apply_formula(&mut self, actor: &str, f: ChemFormula) -> DoseResult {
        let formula_name = f.name.as_str();
        let tol = self
            .tolerance
            .entry((actor.to_string(), formula_name.to_string()))
            .or_insert(0.0);
        let eff = f.potency * (1.0 - *tol * 0.6);
        *tol = (*tol + 0.2).min(1.0);

        let tox = self.toxicity.entry(actor.to_string()).or_insert(0.0);
        if f.kind == FormulaKind::Antidote {
            *tox = (*tox - eff).max(0.0);
            return DoseResult {
                effective_potency: eff,
                overdose_triggered: false,
            };
        }
        *tox += f.toxicity;
        DoseResult {
            effective_potency: eff,
            overdose_triggered: *tox >= 1.0,
        }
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

    /// Rev 8: Procedurally discover a new Tier-N custom bio-alchemy compound,
    /// routed directly through `craft_engine::run_process` (`Craft-N 1b`).
    pub fn discover_compound(&mut self, seed: u64, tier: u32, kind: FormulaKind) -> String {
        const PREFIXES: [&str; 6] = ["Cryo", "Voltaic", "Neuro", "Aegis", "Hyper", "Void"];
        let t = tier.max(1);
        let prefix = PREFIXES[((seed ^ (t as u64 * 17)) as usize) % PREFIXES.len()];
        let suffix = match kind {
            FormulaKind::Stimulant => "Adrenaline",
            FormulaKind::Poison => "Venom",
            FormulaKind::Antidote => "Purge",
            FormulaKind::RadBlocker => "RadShield",
        };
        let name = format!("Mk.{t} {prefix}-{suffix}");
        let input = crate::craft_engine::MaterialSample::sample_from_origin(
            seed.wrapping_add(t as u64),
            &name,
            "Chem Lab",
            t,
            0,
        );
        let params = crate::craft_engine::ProcessParams {
            kind: crate::craft_engine::ProcessKind::FermentDistill,
            temperature_c: 92.0,
            duration_mins: 15.0,
            tooling: if t >= 3 {
                crate::craft_engine::ToolingTier::GridLatheKiln
            } else {
                crate::craft_engine::ToolingTier::BenchJigs
            },
            ventilated: true,
        };
        let purity_boost = crate::craft_engine::run_process(&[input], params, 0, t)
            .map_or(0.0, |out| (out.sample.structural.purity - 0.5) * 0.08);
        let potency = (0.45 + (t as f32) * 0.08 + purity_boost).clamp(0.05, 1.0);
        let toxicity = if kind == FormulaKind::Antidote || kind == FormulaKind::RadBlocker {
            0.0
        } else {
            (0.42 - (t as f32) * 0.02).clamp(0.12, 0.45)
        };
        self.register_formula(name.clone(), kind, potency, toxicity);
        name
    }

    /// Rev 8: Live stimulant buff multiplier (`1.0..=1.45`) based on safe non-overdosed active chemistry.
    pub fn active_buff_mult(&self, actor: &str) -> f32 {
        let tox = self.toxicity.get(actor).copied().unwrap_or(0.0);
        if tox <= 0.01 || tox >= 1.0 {
            1.0
        } else {
            (1.0 + tox * 0.45).min(1.45)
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
