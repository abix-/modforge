//! Generative Chemistry & Alchemy Synthesis (`Brew 1`).
//!
//! Combines any list of ingredients carrying a `ChemVector` (such as
//! storm-mutated flora from `biome_forage`, wild organs, or raw chemicals)
//! and deterministically synthesizes a named brew whose real effects depend
//! on the target's `SpeciesBiology` (via `DrugEconomy::derive_logical_effect`)
//! and the brewer's endless mastery level. Zero hardcoded potion lists.

use serde::{Deserialize, Serialize};

use crate::drug_economy::{ChemVector, DrugEconomy, SpeciesBiology, SpeciesEffect};

/// Archetype inferred from the dominant chemical vector.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BrewKind {
    LipidBalm,
    AlkaloidStim,
    HormoneSerum,
    SulfurCompound,
    SalineTonic,
}

/// A synthesized concoction produced from real ingredient chemistry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SynthesizedBrew {
    pub name: String,
    pub kind: BrewKind,
    pub chem: ChemVector,
    pub potency_mult: f32,
    pub duration_secs: f32,
    pub purity: f32,
    pub brewer_tier: u32,
    pub market_value: u32,
}

/// Endless incremental alchemy mastery tracker.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AlchemyMastery {
    pub brews_completed: u64,
    pub mastery_level: u32,
    pub xp: f32,
}

impl AlchemyMastery {
    /// Endless XP curve: 100 * 1.18^(level).
    pub fn xp_for_next(&self) -> f32 {
        100.0 * 1.18_f32.powi(self.mastery_level as i32)
    }

    /// Potency multiplier scales endlessly (+4% per level).
    pub fn potency_mult(&self) -> f32 {
        1.0 + (self.mastery_level as f32) * 0.04
    }

    /// Purity asymptotically approaches 1.0 (0.60 at level 0 -> 0.99+ at high levels).
    pub fn purity(&self) -> f32 {
        1.0 - 0.40 / (1.0 + (self.mastery_level as f32) * 0.15)
    }

    /// Record a completed brew and level up as many times as XP allows.
    pub fn record_brew(&mut self, complexity: u32) -> u32 {
        self.brews_completed = self.brews_completed.saturating_add(1);
        self.xp += 25.0 + (complexity as f32) * 18.0;
        let mut gained = 0;
        while self.xp >= self.xp_for_next() {
            self.xp -= self.xp_for_next();
            self.mastery_level = self.mastery_level.saturating_add(1);
            gained += 1;
        }
        gained
    }
}

/// Synthesize a brew from any non-empty slice of `(ingredient_name, ChemVector)`.
/// Returns `None` only if `ingredients` is empty.
pub fn synthesize_brew(
    ingredients: &[(&str, ChemVector)],
    mastery: &mut AlchemyMastery,
    catalyst_tier: u32,
) -> Option<SynthesizedBrew> {
    if ingredients.is_empty() {
        return None;
    }

    let n = ingredients.len() as f32;
    let mut sum = ChemVector::default();
    for (_, c) in ingredients {
        sum.lipids += c.lipids;
        sum.alkaloids += c.alkaloids;
        sum.hormones += c.hormones;
        sum.sulfur += c.sulfur;
        sum.salts += c.salts;
    }

    let purity = mastery.purity();
    let tier_mult = 1.0 + (catalyst_tier.saturating_sub(1) as f32) * 0.12;
    let potency_mult = mastery.potency_mult() * tier_mult;

    let synergy = 1.0 + ((n - 1.0) * 0.15).min(0.75);
    let scale = (synergy / n) * potency_mult;
    let chem = ChemVector {
        lipids: (sum.lipids * scale).min(5.0),
        alkaloids: (sum.alkaloids * scale).min(5.0),
        hormones: (sum.hormones * scale).min(5.0),
        sulfur: (sum.sulfur * scale).min(5.0),
        salts: (sum.salts * scale).min(5.0),
    };

    let kind = classify_brew(&chem);
    let prefix = if catalyst_tier >= 10 {
        "Hyper"
    } else if mastery.mastery_level >= 15 {
        "Master"
    } else if purity >= 0.85 {
        "Pure"
    } else {
        "Field"
    };
    let lead = ingredients[0].0;
    let suffix = match kind {
        BrewKind::LipidBalm => "Lipid Balm",
        BrewKind::AlkaloidStim => "Alkaloid Stim",
        BrewKind::HormoneSerum => "Hormone Serum",
        BrewKind::SulfurCompound => "Sulfur Compound",
        BrewKind::SalineTonic => "Saline Tonic",
    };
    let name = format!("{prefix} {lead} {suffix} Mk.{}", catalyst_tier.max(1));

    let duration_secs = (30.0 + (ingredients.len() as f32) * 15.0) * (1.0 + (mastery.mastery_level as f32) * 0.03);
    let raw_power = chem.lipids + chem.alkaloids + chem.hormones + chem.sulfur + chem.salts;
    let market_value = ((raw_power * 28.0 * purity * tier_mult) as u32).max(5);

    mastery.record_brew(ingredients.len() as u32 + catalyst_tier);

    Some(SynthesizedBrew {
        name,
        kind,
        chem,
        potency_mult,
        duration_secs,
        purity,
        brewer_tier: catalyst_tier.max(1),
        market_value,
    })
}

/// Evaluate how a synthesized brew affects a specific species using `DrugEconomy`'s
/// canonical biochemistry rules (100% DRY).
pub fn evaluate_brew_for_species(brew: &SynthesizedBrew, bio: &SpeciesBiology) -> SpeciesEffect {
    DrugEconomy::derive_logical_effect(bio, &brew.chem)
}

fn classify_brew(c: &ChemVector) -> BrewKind {
    let pairs = [
        (BrewKind::AlkaloidStim, c.alkaloids),
        (BrewKind::LipidBalm, c.lipids),
        (BrewKind::HormoneSerum, c.hormones),
        (BrewKind::SulfurCompound, c.sulfur),
        (BrewKind::SalineTonic, c.salts),
    ];
    let mut best = (BrewKind::SalineTonic, 0.0_f32);
    for (k, v) in pairs {
        if v > best.1 {
            best = (k, v);
        }
    }
    best.0
}

/// Synthesize a brew by delegating directly through the unified `craft_engine::run_process`
/// kernel (`Craft-N 1b`) so purity, thermal distillation, and chemical blending share one physical path.
pub fn synthesize_brew_via_craft_engine(
    ingredients: &[(&str, ChemVector)],
    mastery: &mut AlchemyMastery,
    catalyst_tier: u32,
    temperature_c: f32,
    maker_id: u32,
    day: u32,
) -> Option<(SynthesizedBrew, crate::craft_engine::ProcessOutcome)> {
    if ingredients.is_empty() {
        return None;
    }
    let samples: Vec<crate::craft_engine::MaterialSample> = ingredients
        .iter()
        .enumerate()
        .map(|(i, (name, chem))| {
            let mut s = crate::craft_engine::MaterialSample::sample_from_origin(
                (day as u64).wrapping_mul(31).wrapping_add(i as u64 + 1),
                name,
                "Lab Stock",
                day,
                0,
            );
            s.chem = *chem;
            s
        })
        .collect();
    let params = crate::craft_engine::ProcessParams {
        kind: crate::craft_engine::ProcessKind::FermentDistill,
        temperature_c,
        duration_mins: 15.0,
        tooling: if catalyst_tier >= 4 {
            crate::craft_engine::ToolingTier::GridLatheKiln
        } else {
            crate::craft_engine::ToolingTier::BenchJigs
        },
        ventilated: true,
    };
    let outcome = crate::craft_engine::run_process(&samples, params, maker_id, day)?;
    let mut brew = synthesize_brew(ingredients, mastery, catalyst_tier)?;
    brew.purity = ((brew.purity + outcome.sample.structural.purity) * 0.5).clamp(0.1, 0.999);
    Some((brew, outcome))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesize_scales_endlessly_and_respects_species_biochemistry() {
        let mut mastery = AlchemyMastery::default();
        let coffee_bean = ChemVector {
            lipids: 0.05,
            alkaloids: 0.9,
            hormones: 0.0,
            sulfur: 0.0,
            salts: 0.1,
        };
        let brew_t1 = synthesize_brew(&[("Ash-Bean", coffee_bean)], &mut mastery, 1).unwrap();
        assert_eq!(brew_t1.kind, BrewKind::AlkaloidStim);

        for _ in 0..20 {
            let _ = synthesize_brew(&[("Ash-Bean", coffee_bean)], &mut mastery, 5);
        }
        let brew_t50 = synthesize_brew(&[("Ash-Bean", coffee_bean)], &mut mastery, 50).unwrap();
        assert!(brew_t50.potency_mult > brew_t1.potency_mult * 4.0);
        assert!(brew_t50.market_value > brew_t1.market_value * 3);
        assert!(brew_t50.name.contains("Mk.50"));

        let human = SpeciesBiology {
            species: "human".into(),
            lipid_need: 0.1,
            alkaloid_affinity: 0.8,
            hormone_affinity: 0.2,
            sulfur_affinity: -0.6,
        };
        let xeno = SpeciesBiology {
            species: "xeno".into(),
            lipid_need: 0.9,
            alkaloid_affinity: -0.9,
            hormone_affinity: 0.4,
            sulfur_affinity: 0.7,
        };
        let h_eff = evaluate_brew_for_species(&brew_t1, &human);
        let a_eff = evaluate_brew_for_species(&brew_t1, &xeno);
        assert_ne!(h_eff.reaction, a_eff.reaction);
    }
}
