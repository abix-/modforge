//! Generative Illicit & Legal Substance Economy (`drug_economy.rs`).
//!
//! Pure engine-agnostic drug-economy simulation (Schedule 1 / GTA 6 / RimWorld
//! style) wired into `UniverseSim`:
//! - Generative substance synthesis & mixing (base precursor + additives ->
//!   purity, potency, addiction hook, toxicity, and street price; works for
//!   both human and alien compounds with zero hardcoded shortlists).
//! - Clandestine labs (grow rooms, chem kitchens, alien synth vats) with
//!   fume/signature heat that can attract raids or leave `ChemResidue`.
//! - Street dealer networks assigned to districts, selling to addicted demand,
//!   paying dealer cuts, and generating dirty credits for laundering.
//! - Customer addiction & tolerance curves driving repeat demand and withdrawal.
//! - Legal status per district (`Prohibited`, `Decriminalized`, `LegalTaxed`)
//!   that dynamically shifts street prices, tax revenue, and law-enforcement heat.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Regulatory status of a substance inside a specific society/district.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LegalStatus {
    #[default]
    Prohibited,
    PrescriptionOnly,
    Decriminalized,
    LegalTaxed,
}

/// Physiological / behavioral reaction a specific species experiences from a substance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpeciesReaction {
    Inert,
    Stimulant,
    Sedative,
    Euphoric,
    Hallucinogen,
    MedicalHeal,
    LuxuryLotion,
    Berserk,
    LethalToxin,
}

/// Real chemical composition vector of any organic, biological, or synthetic substance
/// (e.g., human earwax = high lipids; coffee = high alkaloids; adrenaline = high hormones;
/// storm fungus = high sulfur + alkaloids). Generative WITH physical/biochemical logic!
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ChemVector {
    pub lipids: f32,
    pub alkaloids: f32,
    pub hormones: f32,
    pub sulfur: f32,
    pub salts: f32,
}

/// Logical biochemistry profile of a species (human, wolf, alien caste, mutant).
/// Explains *why* a given substance heals, intoxicates, soothes, or poisons them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpeciesBiology {
    pub species: String,
    /// Needs lipids for skin/membrane repair (e.g. arid/silicon-dermis aliens -> earwax/tallow = lotion/healing!).
    pub lipid_need: f32,
    /// Alkaloid receptor response: >0 = stimulant/euphoric, <0 = neurotoxin (e.g. caffeine on dogs/insects).
    pub alkaloid_affinity: f32,
    /// Hormone receptor response: >0 = euphoric/berserk drug, <0 = sedative.
    pub hormone_affinity: f32,
    /// Sulfur metabolism: >0 = healing/nutritive, <0 = toxic.
    pub sulfur_affinity: f32,
}

/// Emergent poacher or biotech demand contract derived logically from `SpeciesBiology` x `ChemVector`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PoacherContract {
    pub buyer_species: String,
    pub buyer_faction: String,
    pub target_substance: String,
    pub intended_use: SpeciesReaction,
    pub bounty_per_unit: u32,
    pub reason: String,
}

/// Species-specific pharmacological profile for a substance.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpeciesEffect {
    pub reaction: SpeciesReaction,
    pub potency_mult: f32,
    pub toxicity_mult: f32,
    pub addiction_mult: f32,
}

/// A generative or mixed recreational/performance substance.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SubstanceDef {
    pub name: String,
    pub precursor: String,
    pub additives: Vec<String>,
    /// Purity (0.1..=1.0). Cutting with cheap fillers lowers purity & raises volume.
    pub purity: f32,
    /// Psychoactive/performance potency (0.1..=1.0).
    pub potency: f32,
    /// Addiction hook per dose (0.0..=1.0).
    pub addictiveness: f32,
    /// Overdose toxicity per dose (0.0..=1.0).
    pub toxicity: f32,
    pub base_price: u32,
    pub is_alien: bool,
    pub chem: ChemVector,
}

/// An active production lab (grow room, chem kitchen, bunker vat).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProductionLab {
    pub id: u64,
    pub owner: String,
    pub district: String,
    pub substance: String,
    pub daily_output: u32,
    /// Signature/fume heat (0.0..=1.0). High heat attracts police/DEA raids.
    pub heat: f32,
    pub raided: bool,
}

/// A street or wholesale dealer moving product in a district.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DealerNode {
    pub id: u64,
    pub name: String,
    pub employer: String,
    pub district: String,
    pub substance: String,
    pub inventory: u32,
    /// Fraction of sales kept by the dealer (0.05..=0.5).
    pub cut_rate: f32,
    pub loyalty: f32,
    pub arrested: bool,
}

/// Addiction & tolerance profile for one customer (or district consumer pool).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AddictionState {
    /// 0.0..=1.0 dependence level.
    pub dependence: f32,
    /// 0.0..=1.0 tolerance (reduces felt potency, drives higher dose count).
    pub tolerance: f32,
    pub days_since_dose: u32,
}

/// Daily summary emitted by `DrugEconomy::step_day`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DrugDayReport {
    pub units_produced: u32,
    pub units_sold: u32,
    pub dirty_revenue_by_owner: BTreeMap<String, u32>,
    pub legal_tax_by_district: BTreeMap<String, u32>,
    pub raided_labs: Vec<u64>,
}

/// Complete generative drug economy across all human and alien districts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DrugEconomy {
    pub next_id: u64,
    pub substances: BTreeMap<String, SubstanceDef>,
    pub labs: BTreeMap<u64, ProductionLab>,
    pub dealers: BTreeMap<u64, DealerNode>,
    /// `(district, substance) -> LegalStatus`.
    pub legality: BTreeMap<(String, String), LegalStatus>,
    /// `(actor_or_pool, substance) -> AddictionState`.
    pub addictions: BTreeMap<(String, String), AddictionState>,
    /// `(district, substance) -> baseline daily unit demand`.
    pub district_demand: BTreeMap<(String, String), u32>,
    /// Explicit `(substance, species) -> SpeciesEffect` overrides; any unmapped
    /// pair resolves deterministically from `SpeciesBiology` x `ChemVector` logic.
    pub species_effects: BTreeMap<(String, String), SpeciesEffect>,
    /// Registered logical biochemistry profiles per species.
    pub species_biology: BTreeMap<String, SpeciesBiology>,
}

impl DrugEconomy {
    /// Deterministically synthesize a new substance from a base precursor and additives.
    #[allow(clippy::too_many_arguments)]
    pub fn synthesize_compound(
        &mut self,
        name: impl Into<String>,
        precursor: impl Into<String>,
        additives: &[&str],
        purity: f32,
        potency: f32,
        addictiveness: f32,
        toxicity: f32,
        base_price: u32,
        is_alien: bool,
    ) {
        let name_s = name.into();
        let additive_boost = (additives.len() as f32 * 0.08).min(0.4);
        let eff_potency = (potency.clamp(0.1, 1.0) + additive_boost).min(1.0);
        let eff_addict = (addictiveness.clamp(0.0, 1.0) + additive_boost * 0.6).min(1.0);
        let eff_price = ((base_price.max(5) as f32)
            * (0.6 + eff_potency * 0.8 + purity.clamp(0.1, 1.0) * 0.4))
            .round() as u32;
        self.substances.insert(
            name_s.clone(),
            SubstanceDef {
                name: name_s,
                precursor: precursor.into(),
                additives: additives.iter().map(|s| s.to_string()).collect(),
                purity: purity.clamp(0.1, 1.0),
                potency: eff_potency,
                addictiveness: eff_addict,
                toxicity: toxicity.clamp(0.0, 1.0),
                base_price: eff_price,
                is_alien,
                chem: ChemVector::default(),
            },
        );
    }

    /// Register a species' real biochemistry profile so substance reactions and
    /// alien poacher/biotech demand follow consistent, discoverable logic.
    pub fn register_biology(&mut self, bio: SpeciesBiology) {
        self.species_biology.insert(bio.species.clone(), bio);
    }

    /// Attach a real `ChemVector` to any substance (e.g., human earwax, coffee, adrenaline).
    pub fn set_chem_vector(&mut self, substance: &str, chem: ChemVector) -> bool {
        let Some(def) = self.substances.get_mut(substance) else {
            return false;
        };
        def.chem = chem;
        true
    }

    /// Derive the logical pharmacological effect of `chem` on `bio` (zero random nonsense).
    pub fn derive_logical_effect(bio: &SpeciesBiology, chem: &ChemVector) -> SpeciesEffect {
        let lipid_heal = bio.lipid_need * chem.lipids;
        let alk = bio.alkaloid_affinity * chem.alkaloids;
        let horm = bio.hormone_affinity * chem.hormones;
        let sulf = bio.sulfur_affinity * chem.sulfur;

        // Check lethal toxicity first (strong negative biochemical clash).
        if alk <= -0.55 || sulf <= -0.55 {
            return SpeciesEffect {
                reaction: SpeciesReaction::LethalToxin,
                potency_mult: 1.5,
                toxicity_mult: 2.8,
                addiction_mult: 0.0,
            };
        }
        // Check strong lipid-emollient / healing match (e.g. arid alien + human earwax -> LuxuryLotion / MedicalHeal).
        if lipid_heal >= 0.55 {
            let reaction = if lipid_heal >= 0.8 {
                SpeciesReaction::MedicalHeal
            } else {
                SpeciesReaction::LuxuryLotion
            };
            return SpeciesEffect {
                reaction,
                potency_mult: (0.8 + lipid_heal).min(2.0),
                toxicity_mult: 0.1,
                addiction_mult: 0.15,
            };
        }
        if sulf >= 0.5 {
            return SpeciesEffect {
                reaction: SpeciesReaction::MedicalHeal,
                potency_mult: (0.7 + sulf).min(1.8),
                toxicity_mult: 0.15,
                addiction_mult: 0.1,
            };
        }
        if horm >= 0.5 {
            return SpeciesEffect {
                reaction: if horm >= 0.75 {
                    SpeciesReaction::Berserk
                } else {
                    SpeciesReaction::Euphoric
                },
                potency_mult: (0.8 + horm).min(2.0),
                toxicity_mult: 0.6,
                addiction_mult: 1.4,
            };
        }
        if horm <= -0.45 {
            return SpeciesEffect {
                reaction: SpeciesReaction::Sedative,
                potency_mult: (0.7 + horm.abs()).min(1.6),
                toxicity_mult: 0.3,
                addiction_mult: 0.8,
            };
        }
        if alk >= 0.45 {
            return SpeciesEffect {
                reaction: SpeciesReaction::Stimulant,
                potency_mult: (0.7 + alk).min(1.8),
                toxicity_mult: 0.35,
                addiction_mult: 1.0,
            };
        }
        SpeciesEffect {
            reaction: SpeciesReaction::Inert,
            potency_mult: 0.2,
            toxicity_mult: 0.1,
            addiction_mult: 0.0,
        }
    }

    /// Generate emergent alien/faction poacher or biotech demand contracts from
    /// real biological needs (e.g. arid aliens paying poachers for human earwax
    /// because its high lipid vector logically heals their dry silicon skin!).
    pub fn generate_poacher_contracts(
        &self,
        buyer_faction: &str,
        buyer_species: &str,
    ) -> Vec<PoacherContract> {
        let Some(bio) = self.species_biology.get(buyer_species) else {
            return Vec::new();
        };
        let mut contracts = Vec::new();
        for def in self.substances.values() {
            let eff = Self::derive_logical_effect(bio, &def.chem);
            if matches!(
                eff.reaction,
                SpeciesReaction::MedicalHeal
                    | SpeciesReaction::LuxuryLotion
                    | SpeciesReaction::Euphoric
                    | SpeciesReaction::Stimulant
            ) {
                let bounty = ((def.base_price as f32) * (1.2 + eff.potency_mult)).round() as u32;
                let reason = format!(
                    "{buyer_species} biology reacts to {} as {:?} (potency {:.2}x)",
                    def.name, eff.reaction, eff.potency_mult
                );
                contracts.push(PoacherContract {
                    buyer_species: buyer_species.to_string(),
                    buyer_faction: buyer_faction.to_string(),
                    target_substance: def.name.clone(),
                    intended_use: eff.reaction,
                    bounty_per_unit: bounty.max(15),
                    reason,
                });
            }
        }
        contracts
    }

    /// Cut a compound with filler: lowers purity, increases batch yield multiplier.
    pub fn cut_compound(&mut self, name: &str, filler_ratio: f32) -> Option<f32> {
        let s = self.substances.get_mut(name)?;
        let r = filler_ratio.clamp(0.05, 0.75);
        s.purity = (s.purity * (1.0 - r)).max(0.1);
        s.potency = (s.potency * (1.0 - r * 0.7)).max(0.1);
        s.toxicity = (s.toxicity + r * 0.25).min(1.0);
        Some(1.0 + r)
    }

    pub fn set_legality(
        &mut self,
        district: impl Into<String>,
        substance: impl Into<String>,
        status: LegalStatus,
    ) {
        self.legality
            .insert((district.into(), substance.into()), status);
    }

    pub fn legal_status(&self, district: &str, substance: &str) -> LegalStatus {
        self.legality
            .get(&(district.to_string(), substance.to_string()))
            .copied()
            .unwrap_or(LegalStatus::Prohibited)
    }

    /// Street price dynamically reacts to prohibition (risk premium), purity, and local addiction.
    pub fn street_price(&self, district: &str, substance: &str) -> u32 {
        let Some(def) = self.substances.get(substance) else {
            return 0;
        };
        let legal_mult = match self.legal_status(district, substance) {
            LegalStatus::Prohibited => 1.85,
            LegalStatus::PrescriptionOnly => 1.45,
            LegalStatus::Decriminalized => 1.25,
            LegalStatus::LegalTaxed => 0.85,
        };
        let purity_mult = 0.65 + def.purity * 0.55;
        ((def.base_price as f32) * legal_mult * purity_mult)
            .round()
            .max(1.0) as u32
    }

    pub fn open_lab(
        &mut self,
        owner: impl Into<String>,
        district: impl Into<String>,
        substance: impl Into<String>,
        daily_output: u32,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.labs.insert(
            id,
            ProductionLab {
                id,
                owner: owner.into(),
                district: district.into(),
                substance: substance.into(),
                daily_output: daily_output.max(1),
                heat: 0.1,
                raided: false,
            },
        );
        id
    }

    pub fn assign_dealer(
        &mut self,
        name: impl Into<String>,
        employer: impl Into<String>,
        district: impl Into<String>,
        substance: impl Into<String>,
        cut_rate: f32,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.dealers.insert(
            id,
            DealerNode {
                id,
                name: name.into(),
                employer: employer.into(),
                district: district.into(),
                substance: substance.into(),
                inventory: 0,
                cut_rate: cut_rate.clamp(0.05, 0.5),
                loyalty: 0.8,
                arrested: false,
            },
        );
        id
    }

    pub fn set_district_demand(
        &mut self,
        district: impl Into<String>,
        substance: impl Into<String>,
        daily_units: u32,
    ) {
        self.district_demand
            .insert((district.into(), substance.into()), daily_units);
    }

    /// Register an explicit species-specific pharmacological reaction (e.g.,
    /// caffeine = Stimulant for human, LethalToxin for burrower; alien spore =
    /// MedicalHeal for alien, Hallucinogen for human).
    pub fn set_species_effect(
        &mut self,
        substance: impl Into<String>,
        species: impl Into<String>,
        effect: SpeciesEffect,
    ) {
        self.species_effects
            .insert((substance.into(), species.into()), effect);
    }

    /// Resolve how `species` reacts to `substance`:
    /// 1. Explicit override if registered.
    /// 2. Logical biochemistry derivation from `SpeciesBiology` x `ChemVector`.
    /// 3. Deterministic hash fallback for unmapped pairs.
    pub fn effect_for_species(&self, substance: &str, species: &str) -> SpeciesEffect {
        if let Some(eff) = self
            .species_effects
            .get(&(substance.to_string(), species.to_string()))
        {
            return eff.clone();
        }
        if let (Some(bio), Some(def)) = (
            self.species_biology.get(species),
            self.substances.get(substance),
        ) {
            return Self::derive_logical_effect(bio, &def.chem);
        }
        let mut h: u64 = 0xcbf29ce484222325;
        for b in substance
            .bytes()
            .chain(std::iter::once(b':'))
            .chain(species.bytes())
        {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        let reaction = match h % 8 {
            0 => SpeciesReaction::Inert,
            1 => SpeciesReaction::Stimulant,
            2 => SpeciesReaction::Sedative,
            3 => SpeciesReaction::Euphoric,
            4 => SpeciesReaction::Hallucinogen,
            5 => SpeciesReaction::MedicalHeal,
            6 => SpeciesReaction::Berserk,
            _ => SpeciesReaction::LethalToxin,
        };
        let potency_mult = 0.6 + ((h >> 8) % 100) as f32 / 100.0;
        let toxicity_mult = if reaction == SpeciesReaction::LethalToxin {
            2.5
        } else {
            0.5 + ((h >> 16) % 100) as f32 / 100.0
        };
        let addiction_mult = if matches!(
            reaction,
            SpeciesReaction::Inert | SpeciesReaction::LethalToxin
        ) {
            0.0
        } else {
            0.5 + ((h >> 24) % 100) as f32 / 100.0
        };
        SpeciesEffect {
            reaction,
            potency_mult,
            toxicity_mult,
            addiction_mult,
        }
    }

    /// Record a dose taken by an actor of `species`, applying species-specific
    /// biochemistry (reaction, addiction multiplier, and overdose/toxin check).
    /// Returns `(AddictionState, SpeciesReaction, lethal_or_overdose)`.
    pub fn consume_dose_as_species(
        &mut self,
        actor: &str,
        species: &str,
        substance: &str,
    ) -> Option<(AddictionState, SpeciesReaction, bool)> {
        let def = self.substances.get(substance)?.clone();
        let eff = self.effect_for_species(substance, species);
        let st = self
            .addictions
            .entry((actor.to_string(), substance.to_string()))
            .or_default();
        st.dependence = (st.dependence + def.addictiveness * 0.35 * eff.addiction_mult).min(1.0);
        st.tolerance = (st.tolerance + 0.15).min(1.0);
        st.days_since_dose = 0;
        let lethal = eff.reaction == SpeciesReaction::LethalToxin
            || (def.toxicity * eff.toxicity_mult >= 0.95);
        Some((st.clone(), eff.reaction, lethal))
    }

    /// Record a dose taken by an actor (human default), advancing dependence and tolerance.
    pub fn consume_dose(&mut self, actor: &str, substance: &str) -> Option<AddictionState> {
        self.consume_dose_as_species(actor, "human", substance)
            .map(|(st, _, _)| st)
    }

    /// Returns true if the actor is actively suffering withdrawal symptoms.
    pub fn in_withdrawal(&self, actor: &str, substance: &str) -> bool {
        self.addictions
            .get(&(actor.to_string(), substance.to_string()))
            .is_some_and(|st| st.dependence >= 0.4 && st.days_since_dose >= 2)
    }

    /// Advance labs, dealer distribution, addiction decay, and raid checks by one day.
    /// `enforcement_pressure` (0.0..=1.0) controls how fast prohibited labs accumulate heat.
    pub fn step_day(&mut self, enforcement_pressure: f32) -> DrugDayReport {
        self.step_day_with_sales(enforcement_pressure, |_, _, _, _| true)
    }

    pub fn step_day_with_sales(
        &mut self,
        enforcement_pressure: f32,
        mut settle: impl FnMut(&DealerNode, u32, u32, u32) -> bool,
    ) -> DrugDayReport {
        let mut report = DrugDayReport::default();
        let pressure = enforcement_pressure.clamp(0.0, 1.0);

        // 1. Produce batches at active labs and deliver them to matching dealers.
        let mut produced_batches: Vec<(String, String, String, u32)> = Vec::new();
        let lab_ids: Vec<u64> = self.labs.keys().copied().collect();
        for id in lab_ids {
            let (district, substance, owner, output, raided) = {
                let lab = &self.labs[&id];
                (
                    lab.district.clone(),
                    lab.substance.clone(),
                    lab.owner.clone(),
                    lab.daily_output,
                    lab.raided,
                )
            };
            if raided {
                continue;
            }
            let status = self.legal_status(&district, &substance);
            let Some(lab) = self.labs.get_mut(&id) else {
                continue;
            };
            if status == LegalStatus::Prohibited {
                lab.heat = (lab.heat + 0.08 + pressure * 0.25).min(1.0);
                if lab.heat >= 1.0 {
                    lab.raided = true;
                    report.raided_labs.push(id);
                    continue;
                }
            } else {
                lab.heat = (lab.heat - 0.15).max(0.0);
            }
            report.units_produced = report.units_produced.saturating_add(output);
            produced_batches.push((owner, district, substance, output));
        }

        for (owner, district, substance, qty) in produced_batches {
            if let Some(dealer) = self.dealers.values_mut().find(|d| {
                !d.arrested
                    && d.employer == owner
                    && d.district == district
                    && d.substance == substance
            }) {
                dealer.inventory = dealer.inventory.saturating_add(qty);
            }
        }

        // 2. Dealers sell up to district demand; prohibited sales emit dirty cash,
        //    legal taxed sales emit tax revenue to the district.
        let dealer_ids: Vec<u64> = self.dealers.keys().copied().collect();
        for id in dealer_ids {
            let (district, substance, employer, inv, cut_rate, arrested) = {
                let d = &self.dealers[&id];
                (
                    d.district.clone(),
                    d.substance.clone(),
                    d.employer.clone(),
                    d.inventory,
                    d.cut_rate,
                    d.arrested,
                )
            };
            if arrested || inv == 0 {
                continue;
            }
            let demand = self
                .district_demand
                .get(&(district.clone(), substance.clone()))
                .copied()
                .unwrap_or(5);
            let sold = inv.min(demand);
            if sold == 0 {
                continue;
            }
            let price = self.street_price(&district, &substance);
            let Some(gross) = sold.checked_mul(price) else {
                continue;
            };
            let status = self.legal_status(&district, &substance);
            let tax = if status == LegalStatus::LegalTaxed {
                (gross as f32 * 0.2).round() as u32
            } else {
                0
            };
            let after_tax = gross.saturating_sub(tax);
            let owner_net = (after_tax as f32 * (1.0 - cut_rate)).round() as u32;
            if gross == 0 || owner_net > after_tax {
                continue;
            }
            let Some(net_total) = report
                .dirty_revenue_by_owner
                .get(&employer)
                .copied()
                .unwrap_or(0)
                .checked_add(owner_net)
            else {
                continue;
            };
            let Some(tax_total) = report
                .legal_tax_by_district
                .get(&district)
                .copied()
                .unwrap_or(0)
                .checked_add(tax)
            else {
                continue;
            };
            if !settle(&self.dealers[&id], gross, owner_net, tax) {
                continue;
            }

            if let Some(d) = self.dealers.get_mut(&id) {
                d.inventory -= sold;
            }
            report.units_sold = report.units_sold.saturating_add(sold);
            report.dirty_revenue_by_owner.insert(employer, net_total);
            if tax > 0 {
                report.legal_tax_by_district.insert(district, tax_total);
            }
        }

        // 3. Advance addiction withdrawal timers.
        for st in self.addictions.values_mut() {
            st.days_since_dose = st.days_since_dose.saturating_add(1);
            if st.days_since_dose >= 5 {
                st.dependence = (st.dependence - 0.1).max(0.0);
                st.tolerance = (st.tolerance - 0.1).max(0.0);
            }
        }

        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generative_drug_economy_mixing_dealers_legality_addiction_and_raids_work_dry() {
        let mut econ = DrugEconomy::default();
        econ.synthesize_compound(
            "StarDust",
            "alien_spore",
            &["electrolyte", "caffeine"],
            0.9,
            0.8,
            0.75,
            0.2,
            40,
            true,
        );

        let prohibited_price = econ.street_price("town", "StarDust");
        econ.set_legality("town", "StarDust", LegalStatus::LegalTaxed);
        let legal_price = econ.street_price("town", "StarDust");
        assert!(prohibited_price > legal_price);

        // Switch back to prohibited to test clandestine lab, dealer sales, and DEA raid heat.
        econ.set_legality("town", "StarDust", LegalStatus::Prohibited);
        let lab = econ.open_lab("player", "town", "StarDust", 10);
        let _dealer = econ.assign_dealer("benji_npc", "player", "town", "StarDust", 0.2);
        econ.set_district_demand("town", "StarDust", 8);

        let r1 = econ.step_day(0.5);
        assert_eq!(r1.units_produced, 10);
        assert_eq!(r1.units_sold, 8);
        assert!(*r1.dirty_revenue_by_owner.get("player").unwrap_or(&0) > 0);
        assert!(r1.raided_labs.is_empty());

        // Addiction & withdrawal cycle.
        let st = econ.consume_dose("townsfolk_1", "StarDust").unwrap();
        assert!(st.dependence > 0.0);
        let _ = econ.consume_dose("townsfolk_1", "StarDust");
        let _ = econ.step_day(0.9);
        let _ = econ.step_day(0.9);
        assert!(econ.in_withdrawal("townsfolk_1", "StarDust"));
        let r4 = econ.step_day(0.9);
        // High enforcement pressure raids the hot prohibited lab!
        let raided = econ.labs[&lab].raided || !r4.raided_labs.is_empty();
        assert!(raided);

        // Cutting lowers purity and boosts batch multiplier.
        let mult = econ.cut_compound("StarDust", 0.5).unwrap();
        assert!(mult > 1.4);
        assert!(econ.substances["StarDust"].purity < 0.5);

        // Species-specific pharmacology: legal & illegal drugs react differently on different creatures!
        econ.set_legality("town", "StarDust", LegalStatus::PrescriptionOnly);
        econ.set_species_effect(
            "StarDust",
            "alien",
            SpeciesEffect {
                reaction: SpeciesReaction::MedicalHeal,
                potency_mult: 1.2,
                toxicity_mult: 0.1,
                addiction_mult: 0.2,
            },
        );
        econ.set_species_effect(
            "StarDust",
            "wolf",
            SpeciesEffect {
                reaction: SpeciesReaction::LethalToxin,
                potency_mult: 1.0,
                toxicity_mult: 3.0,
                addiction_mult: 0.0,
            },
        );
        let (_, alien_rx, alien_lethal) = econ
            .consume_dose_as_species("alien_1", "alien", "StarDust")
            .unwrap();
        let (_, wolf_rx, wolf_lethal) = econ
            .consume_dose_as_species("wolf_1", "wolf", "StarDust")
            .unwrap();
        assert_eq!(alien_rx, SpeciesReaction::MedicalHeal);
        assert!(!alien_lethal);
        assert_eq!(wolf_rx, SpeciesReaction::LethalToxin);
        assert!(wolf_lethal);

        // Generative WITH logic: arid silicon-dermis aliens need lipids -> human earwax
        // logically derives as LuxuryLotion/MedicalHeal and spawns alien poacher contracts!
        econ.register_biology(SpeciesBiology {
            species: "silicon_alien".into(),
            lipid_need: 0.95,
            alkaloid_affinity: -0.8,
            hormone_affinity: 0.1,
            sulfur_affinity: 0.2,
        });
        econ.register_biology(SpeciesBiology {
            species: "human".into(),
            lipid_need: 0.05,
            alkaloid_affinity: 0.7,
            hormone_affinity: 0.6,
            sulfur_affinity: -0.9,
        });
        econ.synthesize_compound(
            "human_earwax",
            "human_cerumen",
            &[],
            0.9,
            0.2,
            0.0,
            0.0,
            10,
            false,
        );
        econ.set_chem_vector(
            "human_earwax",
            ChemVector {
                lipids: 0.9,
                ..Default::default()
            },
        );
        econ.synthesize_compound(
            "coffee",
            "roasted_bean",
            &[],
            0.9,
            0.5,
            0.3,
            0.05,
            12,
            false,
        );
        econ.set_chem_vector(
            "coffee",
            ChemVector {
                alkaloids: 0.85,
                ..Default::default()
            },
        );

        assert_eq!(
            econ.effect_for_species("human_earwax", "human").reaction,
            SpeciesReaction::Inert
        );
        assert_eq!(
            econ.effect_for_species("human_earwax", "silicon_alien")
                .reaction,
            SpeciesReaction::MedicalHeal
        );
        assert_eq!(
            econ.effect_for_species("coffee", "human").reaction,
            SpeciesReaction::Stimulant
        );
        assert_eq!(
            econ.effect_for_species("coffee", "silicon_alien").reaction,
            SpeciesReaction::LethalToxin
        );

        let contracts = econ.generate_poacher_contracts("alien_cartel", "silicon_alien");
        assert!(
            contracts
                .iter()
                .any(|c| c.target_substance == "human_earwax"
                    && c.intended_use == SpeciesReaction::MedicalHeal)
        );
    }
}
