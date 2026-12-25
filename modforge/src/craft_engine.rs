//! Unified N-th Degree Crafting Engine (`craft_engine.rs`, `docs/craft-n-spec.md`).
//!
//! Pure engine-agnostic, deterministic crafting core unifying physical processes,
//! SWG-style resource provenance, `PartGraph` socket assemblies with emergent
//! failure physics, `proc_mesh.rs` YAML export, craftable `RuleGraph` devices,
//! Patents (`PatentOffice`), Org NPC factory lines, and `ForensicsLab` batch tracing.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::causal_bus::{CausalBus, WorldImpulse};
use crate::chemistry::{MatterProps, Stimulus};
use crate::drug_economy::{ChemVector, DrugEconomy, SpeciesBiology, SpeciesEffect};
use crate::espionage_tech::PatentOffice;
use crate::forensics::{ForensicsLab, TraceKind};
use crate::rules::{Effect, FiredEffect, Rule, RuleGraph, Scope, Trigger};

// ---------------------------------------------------------------------------
// Degree 1: Resource Provenance, Continuous Physical/Chemical Matter & Processes
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Provenance {
    pub origin_region: String,
    pub harvest_day: u32,
    /// Cumulative storm/ambient energy exposure (0.0..=1.0).
    pub storm_exposure: f32,
    pub batch_id: u64,
}

impl Default for Provenance {
    fn default() -> Self {
        Self {
            origin_region: "local".into(),
            harvest_day: 1,
            storm_exposure: 0.0,
            batch_id: 1,
        }
    }
}

impl Provenance {
    pub fn forensics_signature(&self) -> String {
        format!(
            "BATCH-{:06X}-{}",
            self.batch_id & 0xFF_FFFF,
            self.origin_region
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StructuralProps {
    pub density: f32,
    pub hardness: f32,
    pub elasticity: f32,
    pub melting_c: f32,
    pub purity: f32,
    pub stability: f32,
}

impl Default for StructuralProps {
    fn default() -> Self {
        Self {
            density: 1.0,
            hardness: 0.5,
            elasticity: 0.4,
            melting_c: 600.0,
            purity: 0.75,
            stability: 0.9,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MaterialKind {
    Metal,
    Mineral,
    Wood,
    Polymer,
    OrganicFood,
    Fermentable,
    Chemical,
    Energetic,
    Crystal,
    AlienMatter,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialSample {
    pub id: String,
    pub name: String,
    pub kind: MaterialKind,
    pub mass_kg: f32,
    pub matter: MatterProps,
    pub structural: StructuralProps,
    pub chem: ChemVector,
    pub provenance: Provenance,
    pub age_days: f32,
    pub freshness: f32,
    pub base_value: f32,
    pub color_rgb: [f32; 3],
}

impl MaterialSample {
    /// Deterministic SWG-style material sample rolled from world seed, origin region, and storm history.
    pub fn sample_from_origin(
        seed: u64,
        name: &str,
        origin: &str,
        day: u32,
        storm_shifts: u32,
    ) -> Self {
        let mut h = seed ^ 0x9e37_79b9_7f4a_7c15;
        for b in name.as_bytes().iter().chain(origin.as_bytes().iter()) {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        let frac = ((h & 0xFFFF) as f32) / 65535.0;
        let purity = (0.55 + 0.42 * frac).clamp(0.1, 1.0);
        let storm_exposure = ((storm_shifts as f32 * 0.25) + 0.35 * frac).clamp(0.0, 1.0);
        let lower = name.to_ascii_lowercase();
        let mut s = if lower.contains("fulgurite") || lower.contains("crystal") {
            Self::fulgurite_crystal(origin, storm_exposure, h)
        } else if lower.contains("titanium") {
            Self::titanium_ingot(origin, 1.6, h)
        } else if lower.contains("wood") || lower.contains("olive") {
            Self::hardwood(origin, 0.45 + 0.35 * frac, h)
        } else if lower.contains("polymer") {
            Self::polymer_grip(origin, h)
        } else if lower.contains("dough") || lower.contains("wheat") {
            Self::wheat_dough(origin, purity, h)
        } else if lower.contains("coffee") || lower.contains("espresso") {
            Self::coffee_beans(origin, h)
        } else {
            Self::copper_ore(origin, purity, h)
        };
        s.name = name.to_string();
        s.provenance.harvest_day = day;
        s
    }

    pub fn copper_ore(origin: &str, purity: f32, batch_id: u64) -> Self {
        let p = purity.clamp(0.1, 1.0);
        Self {
            id: format!("copper_{batch_id}"),
            name: "Copper".into(),
            kind: MaterialKind::Metal,
            mass_kg: 1.5,
            matter: MatterProps {
                conductivity: (0.75 + 0.24 * p).min(1.0),
                flammability: 0.0,
                ..MatterProps::default()
            },
            structural: StructuralProps {
                density: 8.96,
                hardness: 0.55 + 0.15 * p,
                elasticity: 0.35,
                melting_c: 1085.0,
                purity: p,
                stability: 0.98,
            },
            chem: ChemVector::default(),
            provenance: Provenance {
                origin_region: origin.into(),
                harvest_day: 1,
                storm_exposure: 0.0,
                batch_id,
            },
            age_days: 0.0,
            freshness: 1.0,
            base_value: 14.0 + 18.0 * p,
            color_rgb: [0.78, 0.45, 0.28],
        }
    }

    pub fn fulgurite_crystal(origin: &str, storm_exposure: f32, batch_id: u64) -> Self {
        let s = storm_exposure.clamp(0.0, 1.0);
        Self {
            id: format!("fulgurite_{batch_id}"),
            name: "Fulgurite".into(),
            kind: MaterialKind::Crystal,
            mass_kg: 0.8,
            matter: MatterProps {
                conductivity: (0.82 + 0.18 * s).min(1.0),
                flammability: 0.0,
                signal_emission: 0.35 + 0.45 * s,
                ..MatterProps::default()
            },
            structural: StructuralProps {
                density: 2.6,
                hardness: 0.72,
                elasticity: 0.15,
                melting_c: 1200.0,
                purity: 0.85 + 0.15 * s,
                stability: 0.85,
            },
            chem: ChemVector {
                salts: 0.2,
                ..ChemVector::default()
            },
            provenance: Provenance {
                origin_region: origin.into(),
                harvest_day: 4,
                storm_exposure: s,
                batch_id,
            },
            age_days: 0.0,
            freshness: 1.0,
            base_value: 45.0 + 40.0 * s,
            color_rgb: [0.42, 0.78, 0.92],
        }
    }

    pub fn hardwood(origin: &str, hardness: f32, batch_id: u64) -> Self {
        Self {
            id: format!("wood_{batch_id}"),
            name: "Wood".into(),
            kind: MaterialKind::Wood,
            mass_kg: 1.0,
            matter: MatterProps {
                conductivity: 0.05,
                flammability: 0.82,
                ..MatterProps::default()
            },
            structural: StructuralProps {
                density: 0.7,
                hardness: hardness.clamp(0.1, 0.9),
                elasticity: 0.55,
                melting_c: 260.0,
                purity: 0.8,
                stability: 0.9,
            },
            chem: ChemVector::default(),
            provenance: Provenance {
                origin_region: origin.into(),
                harvest_day: 1,
                storm_exposure: 0.0,
                batch_id,
            },
            age_days: 0.0,
            freshness: 1.0,
            base_value: 6.0,
            color_rgb: [0.55, 0.36, 0.20],
        }
    }

    pub fn polymer_grip(origin: &str, batch_id: u64) -> Self {
        Self {
            id: format!("polymer_{batch_id}"),
            name: "Polymer".into(),
            kind: MaterialKind::Polymer,
            mass_kg: 0.4,
            matter: MatterProps {
                conductivity: 0.02,
                flammability: 0.55,
                ..MatterProps::default()
            },
            structural: StructuralProps {
                density: 1.15,
                hardness: 0.65,
                elasticity: 0.75,
                melting_c: 240.0,
                purity: 0.9,
                stability: 0.95,
            },
            chem: ChemVector::default(),
            provenance: Provenance {
                origin_region: origin.into(),
                harvest_day: 1,
                storm_exposure: 0.0,
                batch_id,
            },
            age_days: 0.0,
            freshness: 1.0,
            base_value: 12.0,
            color_rgb: [0.18, 0.20, 0.24],
        }
    }

    pub fn titanium_ingot(origin: &str, mass_kg: f32, batch_id: u64) -> Self {
        Self {
            id: format!("titanium_{batch_id}"),
            name: "Titanium".into(),
            kind: MaterialKind::Metal,
            mass_kg: mass_kg.max(0.2),
            matter: MatterProps {
                conductivity: 0.65,
                flammability: 0.0,
                ..MatterProps::default()
            },
            structural: StructuralProps {
                density: 4.5,
                hardness: 0.92,
                elasticity: 0.45,
                melting_c: 1668.0,
                purity: 0.94,
                stability: 0.99,
            },
            chem: ChemVector::default(),
            provenance: Provenance {
                origin_region: origin.into(),
                harvest_day: 2,
                storm_exposure: 0.0,
                batch_id,
            },
            age_days: 0.0,
            freshness: 1.0,
            base_value: 42.0,
            color_rgb: [0.68, 0.72, 0.76],
        }
    }

    pub fn wheat_dough(origin: &str, purity: f32, batch_id: u64) -> Self {
        Self {
            id: format!("dough_{batch_id}"),
            name: "Wheat Dough".into(),
            kind: MaterialKind::OrganicFood,
            mass_kg: 0.6,
            matter: MatterProps {
                conductivity: 0.1,
                flammability: 0.35,
                wetness: 0.45,
                ..MatterProps::default()
            },
            structural: StructuralProps {
                density: 0.9,
                hardness: 0.1,
                elasticity: 0.7,
                melting_c: 210.0,
                purity: purity.clamp(0.2, 1.0),
                stability: 0.75,
            },
            chem: ChemVector {
                lipids: 0.25,
                salts: 0.15,
                ..ChemVector::default()
            },
            provenance: Provenance {
                origin_region: origin.into(),
                harvest_day: 1,
                storm_exposure: 0.0,
                batch_id,
            },
            age_days: 0.0,
            freshness: 1.0,
            base_value: 8.0,
            color_rgb: [0.90, 0.82, 0.64],
        }
    }

    pub fn coffee_beans(origin: &str, batch_id: u64) -> Self {
        Self {
            id: format!("coffee_{batch_id}"),
            name: "Roasted Espresso".into(),
            kind: MaterialKind::Fermentable,
            mass_kg: 0.25,
            matter: MatterProps {
                conductivity: 0.1,
                flammability: 0.4,
                ..MatterProps::default()
            },
            structural: StructuralProps {
                density: 0.75,
                hardness: 0.25,
                elasticity: 0.1,
                melting_c: 220.0,
                purity: 0.9,
                stability: 0.85,
            },
            chem: ChemVector {
                alkaloids: 0.85,
                lipids: 0.12,
                ..ChemVector::default()
            },
            provenance: Provenance {
                origin_region: origin.into(),
                harvest_day: 1,
                storm_exposure: 0.0,
                batch_id,
            },
            age_days: 0.0,
            freshness: 1.0,
            base_value: 14.0,
            color_rgb: [0.28, 0.17, 0.10],
        }
    }

    pub fn raw_cheese(origin: &str, batch_id: u64) -> Self {
        Self {
            id: format!("cheese_{batch_id}"),
            name: "Farmstead Cheese".into(),
            kind: MaterialKind::Fermentable,
            mass_kg: 0.8,
            matter: MatterProps {
                conductivity: 0.08,
                flammability: 0.2,
                wetness: 0.3,
                ..MatterProps::default()
            },
            structural: StructuralProps {
                density: 1.05,
                hardness: 0.2,
                elasticity: 0.3,
                melting_c: 70.0,
                purity: 0.85,
                stability: 0.8,
            },
            chem: ChemVector {
                lipids: 0.45,
                salts: 0.25,
                ..ChemVector::default()
            },
            provenance: Provenance {
                origin_region: origin.into(),
                harvest_day: 1,
                storm_exposure: 0.0,
                batch_id,
            },
            age_days: 0.0,
            freshness: 1.0,
            base_value: 12.0,
            color_rgb: [0.95, 0.84, 0.48],
        }
    }

    pub fn nitro_compound(origin: &str, stability: f32, batch_id: u64) -> Self {
        Self {
            id: format!("nitro_{batch_id}"),
            name: "Energetic Paste".into(),
            kind: MaterialKind::Energetic,
            mass_kg: 0.5,
            matter: MatterProps {
                conductivity: 0.1,
                flammability: 0.96,
                toxicity: 0.3,
                ..MatterProps::default()
            },
            structural: StructuralProps {
                density: 1.6,
                hardness: 0.15,
                elasticity: 0.2,
                melting_c: 180.0,
                purity: 0.88,
                stability: stability.clamp(0.05, 1.0),
            },
            chem: ChemVector {
                sulfur: 0.6,
                salts: 0.35,
                ..ChemVector::default()
            },
            provenance: Provenance {
                origin_region: origin.into(),
                harvest_day: 1,
                storm_exposure: 0.0,
                batch_id,
            },
            age_days: 0.0,
            freshness: 1.0,
            base_value: 30.0,
            color_rgb: [0.85, 0.58, 0.22],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProcessKind {
    HeatSmelt,
    MixAlloy,
    ShapeMachine,
    JoinFasten,
    FermentDistill,
    WireCircuit,
    ExposeImbue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ToolingTier {
    BareHands,
    HandTools,
    BenchJigs,
    GridLatheKiln,
    AutomatedLine,
    AlienFabricator,
}

impl ToolingTier {
    pub fn tolerance(self) -> f32 {
        match self {
            Self::BareHands => 0.35,
            Self::HandTools => 0.20,
            Self::BenchJigs => 0.12,
            Self::GridLatheKiln => 0.05,
            Self::AutomatedLine => 0.02,
            Self::AlienFabricator => 0.005,
        }
    }

    pub fn yield_ratio(self) -> f32 {
        match self {
            Self::BareHands => 0.72,
            Self::HandTools => 0.82,
            Self::BenchJigs => 0.88,
            Self::GridLatheKiln => 0.94,
            Self::AutomatedLine => 0.97,
            Self::AlienFabricator => 0.99,
        }
    }

    pub fn jam_probability(self) -> f32 {
        (self.tolerance() * 0.65).clamp(0.0, 0.45)
    }

    pub fn purity_bonus(self) -> f32 {
        match self {
            Self::BareHands => -0.05,
            Self::HandTools => 0.0,
            Self::BenchJigs => 0.03,
            Self::GridLatheKiln => 0.07,
            Self::AutomatedLine => 0.10,
            Self::AlienFabricator => 0.16,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProcessParams {
    pub kind: ProcessKind,
    pub temperature_c: f32,
    pub duration_mins: f32,
    pub tooling: ToolingTier,
    pub ventilated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProcessQuality {
    Undercooked,
    Crude,
    Standard,
    Artisan,
    Masterwork,
    CharredCarbon,
    Degraded,
}

impl ProcessQuality {
    pub fn label(self) -> &'static str {
        match self {
            Self::Undercooked => "Undercooked",
            Self::Crude => "Crude",
            Self::Standard => "Standard",
            Self::Artisan => "Artisan",
            Self::Masterwork => "Masterwork",
            Self::CharredCarbon => "Charred Carbon",
            Self::Degraded => "Degraded",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorkstationEmissions {
    pub watts_used: f32,
    pub heat_radiated_c: f32,
    pub oxygen_burn: f32,
    pub smoke_level: f32,
    pub noise_radius_m: f32,
    pub forensics_batch_tag: String,
    pub trace_kind: TraceKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProcessOutcome {
    pub sample: MaterialSample,
    pub quality: ProcessQuality,
    pub quality_grade: String,
    pub emissions: WorkstationEmissions,
    pub discovered_signature: String,
}

fn mix_batch_hash(
    inputs: &[MaterialSample],
    params: ProcessParams,
    maker_id: u32,
    day: u32,
) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for inp in inputs {
        h ^= inp.provenance.batch_id;
        h = h.wrapping_mul(0x100_0000_01b3);
        for b in inp.name.as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100_0000_01b3);
        }
    }
    h ^= (params.kind as u64) << 8;
    h ^= (maker_id as u64) << 16;
    h ^= day as u64;
    h.wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

/// Execute one universal physical process on arbitrary conserved `MaterialSample` inputs.
pub fn run_process(
    inputs: &[MaterialSample],
    params: ProcessParams,
    maker_id: u32,
    day: u32,
) -> Option<ProcessOutcome> {
    if inputs.is_empty() {
        return None;
    }

    let total_mass: f32 = inputs.iter().map(|s| s.mass_kg.max(0.01)).sum();
    let mut matter = MatterProps {
        temperature_c: 0.0,
        conductivity: 0.0,
        flammability: 0.0,
        toxicity: 0.0,
        oxygen: 0.0,
        signal_emission: 0.0,
        wetness: 0.0,
        burning: false,
    };
    let mut structural = StructuralProps {
        density: 0.0,
        hardness: 0.0,
        elasticity: 0.0,
        melting_c: 0.0,
        purity: 0.0,
        stability: 0.0,
    };
    let mut chem = ChemVector::default();
    let mut color = [0.0_f32; 3];
    let mut base_value = 0.0_f32;
    let mut max_storm = 0.0_f32;
    let mut regions: Vec<&str> = Vec::new();

    for inp in inputs {
        let w = inp.mass_kg.max(0.01) / total_mass;
        matter.temperature_c += inp.matter.temperature_c * w;
        matter.conductivity += inp.matter.conductivity * w;
        matter.flammability += inp.matter.flammability * w;
        matter.toxicity += inp.matter.toxicity * w;
        matter.oxygen += inp.matter.oxygen * w;
        matter.signal_emission += inp.matter.signal_emission * w;
        matter.wetness += inp.matter.wetness * w;

        structural.density += inp.structural.density * w;
        structural.hardness += inp.structural.hardness * w;
        structural.elasticity += inp.structural.elasticity * w;
        structural.melting_c += inp.structural.melting_c * w;
        structural.purity += inp.structural.purity * w;
        structural.stability += inp.structural.stability * w;

        chem.lipids += inp.chem.lipids * w;
        chem.alkaloids += inp.chem.alkaloids * w;
        chem.hormones += inp.chem.hormones * w;
        chem.sulfur += inp.chem.sulfur * w;
        chem.salts += inp.chem.salts * w;

        for c in 0..3 {
            color[c] += inp.color_rgb[c] * w;
        }
        base_value += inp.base_value;
        max_storm = max_storm.max(inp.provenance.storm_exposure);
        if !regions.contains(&inp.provenance.origin_region.as_str()) {
            regions.push(inp.provenance.origin_region.as_str());
        }
    }

    let primary_kind = inputs[0].kind;
    let mut out_kind = primary_kind;
    let mut out_name = if inputs.len() == 1 {
        format!("Processed {}", inputs[0].name)
    } else {
        format!("{}-{} Blend", inputs[0].name, inputs[1].name)
    };
    let mut freshness = inputs.iter().map(|s| s.freshness).fold(1.0_f32, f32::min);

    let quality = match params.kind {
        ProcessKind::HeatSmelt
            if matches!(
                primary_kind,
                MaterialKind::OrganicFood | MaterialKind::Fermentable
            ) && structural.melting_c < 260.0 =>
        {
            if params.temperature_c >= 290.0 {
                out_kind = MaterialKind::Chemical;
                out_name = format!("Charred {} Carbon", inputs[0].name);
                matter.flammability = 0.85;
                matter.wetness = 0.0;
                chem = ChemVector::default();
                freshness = 1.0;
                base_value = 4.0;
                color = [0.12, 0.11, 0.10];
                ProcessQuality::CharredCarbon
            } else if params.temperature_c < 150.0 || params.duration_mins < 8.0 {
                out_name = format!("Undercooked {}", inputs[0].name);
                base_value *= 0.45;
                ProcessQuality::Undercooked
            } else if (160.0..=240.0).contains(&params.temperature_c)
                && (10.0..=35.0).contains(&params.duration_mins)
            {
                let purity_factor =
                    (structural.purity + params.tooling.purity_bonus()).clamp(0.2, 1.0);
                matter.wetness = (matter.wetness * 0.35).clamp(0.0, 1.0);
                out_name = format!("Artisan {}", inputs[0].name);
                base_value *= 1.85 + 0.65 * purity_factor;
                color = [0.82, 0.60, 0.32];
                if purity_factor >= 0.92 {
                    ProcessQuality::Masterwork
                } else {
                    ProcessQuality::Artisan
                }
            } else {
                base_value *= 1.15;
                ProcessQuality::Standard
            }
        }
        ProcessKind::HeatSmelt | ProcessKind::MixAlloy => {
            if params.temperature_c < structural.melting_c * 0.85 {
                structural.hardness *= 0.7;
                base_value *= 0.75;
                ProcessQuality::Crude
            } else {
                structural.purity =
                    (structural.purity + params.tooling.purity_bonus()).clamp(0.1, 1.0);
                let synergy = 0.08 * max_storm + 0.12 * structural.purity;
                matter.conductivity = (matter.conductivity
                    + (1.0 - matter.conductivity) * synergy.clamp(0.0, 0.85))
                .clamp(0.0, 1.0);
                structural.hardness = (structural.hardness
                    + (1.0 - structural.hardness) * (0.08 * structural.purity))
                    .clamp(0.1, 1.0);
                base_value *= 1.25 + 0.75 * structural.purity + 0.4 * max_storm;
                if inputs.len() > 1 {
                    out_name = format!("{}-{} Alloy", inputs[0].name, inputs[1].name);
                }
                if structural.purity >= 0.92 && max_storm >= 0.4 {
                    ProcessQuality::Masterwork
                } else if structural.purity >= 0.82 {
                    ProcessQuality::Artisan
                } else {
                    ProcessQuality::Standard
                }
            }
        }
        ProcessKind::FermentDistill => {
            let dur_factor = (params.duration_mins / 30.0).clamp(0.3, 2.0);
            chem.alkaloids = (chem.alkaloids * (1.0 + 0.35 * dur_factor)).clamp(0.0, 1.0);
            chem.lipids = (chem.lipids * (1.0 + 0.20 * dur_factor)).clamp(0.0, 1.0);
            structural.purity =
                (structural.purity + params.tooling.purity_bonus() + 0.05).clamp(0.1, 1.0);
            base_value *= 1.35 + 0.5 * structural.purity;
            out_name = format!("Distilled {}", inputs[0].name);
            if structural.purity >= 0.9 {
                ProcessQuality::Artisan
            } else {
                ProcessQuality::Standard
            }
        }
        ProcessKind::ExposeImbue => {
            max_storm = (max_storm + 0.35).clamp(0.0, 1.0);
            matter.signal_emission = (matter.signal_emission + 0.3).clamp(0.0, 1.0);
            matter.conductivity = (matter.conductivity + 0.15).clamp(0.0, 1.0);
            base_value *= 1.45;
            out_name = format!("Imbued {}", inputs[0].name);
            ProcessQuality::Artisan
        }
        ProcessKind::ShapeMachine | ProcessKind::JoinFasten | ProcessKind::WireCircuit => {
            structural.purity = (structural.purity + params.tooling.purity_bonus()).clamp(0.1, 1.0);
            base_value *= 1.1 + 0.35 * params.tooling.yield_ratio();
            if params.tooling >= ToolingTier::GridLatheKiln {
                ProcessQuality::Artisan
            } else if params.tooling == ToolingTier::BareHands {
                ProcessQuality::Crude
            } else {
                ProcessQuality::Standard
            }
        }
    };

    matter.temperature_c = params.temperature_c.max(20.0);

    let batch_id = mix_batch_hash(inputs, params, maker_id, day);
    let origin_region = regions.join("+");
    let provenance = Provenance {
        origin_region,
        harvest_day: day,
        storm_exposure: max_storm,
        batch_id,
    };
    let forensics_batch_tag = provenance.forensics_signature();

    let thermal_load = (params.temperature_c / 400.0).clamp(0.0, 3.0);
    let watts_used = match params.kind {
        ProcessKind::HeatSmelt | ProcessKind::MixAlloy => 450.0 * thermal_load,
        ProcessKind::ShapeMachine | ProcessKind::WireCircuit => 320.0,
        ProcessKind::ExposeImbue => 650.0,
        _ => 120.0,
    };
    let oxygen_burn = if matches!(params.kind, ProcessKind::HeatSmelt | ProcessKind::MixAlloy) {
        (0.18 * thermal_load * (params.duration_mins / 20.0).clamp(0.5, 2.5)).clamp(0.0, 0.9)
    } else if params.kind == ProcessKind::FermentDistill {
        0.10
    } else {
        0.02
    };
    let noise_radius_m = match params.kind {
        ProcessKind::ShapeMachine | ProcessKind::JoinFasten => 24.0,
        ProcessKind::HeatSmelt | ProcessKind::MixAlloy => 18.0,
        ProcessKind::ExposeImbue => 28.0,
        _ => 6.0,
    };
    let smoke_level =
        if params.kind == ProcessKind::HeatSmelt || quality == ProcessQuality::CharredCarbon {
            (0.25 * thermal_load).clamp(0.0, 1.0)
        } else {
            0.05
        };
    let trace_kind = match params.kind {
        ProcessKind::FermentDistill | ProcessKind::ExposeImbue => TraceKind::ChemResidue,
        _ => TraceKind::Toolmarks,
    };

    let emissions = WorkstationEmissions {
        watts_used,
        heat_radiated_c: (params.temperature_c * 0.12).clamp(0.0, 160.0),
        oxygen_burn,
        smoke_level,
        noise_radius_m,
        forensics_batch_tag: forensics_batch_tag.clone(),
        trace_kind,
    };

    let discovered_signature = format!(
        "{:?}:{}@{:.0}C",
        params.kind, forensics_batch_tag, params.temperature_c
    );

    let sample = MaterialSample {
        id: format!("crafted_{:08x}", batch_id & 0xFFFF_FFFF),
        name: out_name,
        kind: out_kind,
        mass_kg: (total_mass * params.tooling.yield_ratio()).max(0.05),
        matter,
        structural,
        chem,
        provenance,
        age_days: 0.0,
        freshness,
        base_value,
        color_rgb: color,
    };

    Some(ProcessOutcome {
        sample,
        quality,
        quality_grade: quality.label().to_string(),
        emissions,
        discovered_signature,
    })
}

/// Convenience helper that runs `run_process` and emits O2/noise impulses straight onto `CausalBus`.
pub fn run_process_with_bus(
    inputs: &[MaterialSample],
    params: ProcessParams,
    maker_id: u32,
    day: u32,
    room_name: &str,
    location: [f32; 3],
    bus: &mut CausalBus,
) -> Option<ProcessOutcome> {
    let out = run_process(inputs, params, maker_id, day)?;
    if !params.ventilated && out.emissions.oxygen_burn >= 0.25 {
        bus.emit(WorldImpulse::SealedRoomOxygenLow {
            room: room_name.to_string(),
            oxygen: (1.0 - out.emissions.oxygen_burn).clamp(0.05, 1.0),
        });
    }
    if out.emissions.noise_radius_m >= 18.0 {
        bus.emit(WorldImpulse::AcousticAlert {
            source_pos: location,
            radius_m: out.emissions.noise_radius_m,
            kind: format!("workstation_{:?}", params.kind).to_lowercase(),
        });
    }
    Some(out)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SampleEvent {
    Spoiled,
    AgedPeak { value_mult: f32 },
    SweatingUnstable,
    SpontaneousIgnition,
}

pub fn step_sample_day(sample: &mut MaterialSample, ambient_temp_c: f32) -> Option<SampleEvent> {
    sample.age_days += 1.0;
    sample.matter.temperature_c = ambient_temp_c;
    match sample.kind {
        MaterialKind::OrganicFood => {
            let temp_mult = if ambient_temp_c > 25.0 {
                1.0 + (ambient_temp_c - 25.0) * 0.08
            } else if ambient_temp_c <= 6.0 {
                0.25
            } else {
                1.0
            };
            sample.freshness = (sample.freshness - 0.18 * temp_mult).clamp(0.0, 1.0);
            if sample.freshness <= 0.0 {
                sample.base_value = 0.0;
                return Some(SampleEvent::Spoiled);
            }
            None
        }
        MaterialKind::Fermentable => {
            if sample.age_days <= 30.0 {
                let mult = 1.0 + (sample.age_days / 30.0) * 0.6;
                sample.base_value *= 1.02;
                if (sample.age_days - 30.0).abs() < 0.5 {
                    return Some(SampleEvent::AgedPeak { value_mult: mult });
                }
            }
            None
        }
        MaterialKind::Energetic => {
            if ambient_temp_c >= 40.0 {
                let decay = 0.12 + (ambient_temp_c - 40.0) * 0.015;
                sample.structural.stability = (sample.structural.stability - decay).clamp(0.0, 1.0);
                if sample.structural.stability < 0.15 {
                    sample.matter.burning = true;
                    return Some(SampleEvent::SpontaneousIgnition);
                }
                if sample.structural.stability < 0.35 {
                    return Some(SampleEvent::SweatingUnstable);
                }
            }
            None
        }
        _ => None,
    }
}

pub fn evaluate_species_reaction(sample: &MaterialSample, bio: &SpeciesBiology) -> SpeciesEffect {
    DrugEconomy::derive_logical_effect(bio, &sample.chem)
}

// ---------------------------------------------------------------------------
// Degree 2 & 3: PartGraph Assembly, Failure Physics, proc_mesh YAML & RuleGraph
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PartSocket {
    Frame,
    Grip,
    PowerCell,
    Conduit,
    ActuatorPayload,
    EdgeBarrel,
    CasingInsulation,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartNode {
    pub socket: PartSocket,
    pub sample: MaterialSample,
    pub dims_m: [f32; 3],
    pub offset_m: [f32; 3],
    pub integrity: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ItemLineage {
    pub maker_id: String,
    pub craft_day: u32,
    pub batch_signatures: Vec<String>,
    pub repair_count: u32,
    pub deeds: Vec<String>,
}

impl ItemLineage {
    pub fn record_deed(&mut self, deed: impl Into<String>) {
        self.deeds.push(deed.into());
    }

    pub fn record_repair(&mut self) {
        self.repair_count += 1;
    }

    pub fn legend_value_mult(&self) -> f32 {
        (1.0 + self.deeds.len() as f32 * 0.15 + self.repair_count as f32 * 0.03).min(4.0)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StressContext {
    pub ambient_wetness: f32,
    pub ambient_temp_c: f32,
    pub load_watts: f32,
    pub impact_force: f32,
    pub district: String,
    pub location: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum FailureEvent {
    WielderArcShock { volts: f32 },
    PartSnapped { socket: PartSocket },
    ThermalOverload { socket: PartSocket, temp_c: f32 },
    MechanismJam { jam_prob: f32 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StressReport {
    pub failures: Vec<FailureEvent>,
    pub total_mass_kg: f32,
    pub jam_probability: f32,
    pub functional: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartGraph {
    pub id: String,
    pub name: String,
    pub parts: Vec<PartNode>,
    pub rules: RuleGraph,
    pub tolerance: f32,
    pub lineage: ItemLineage,
}

impl PartGraph {
    pub fn assemble(
        id: impl Into<String>,
        name: impl Into<String>,
        parts: Vec<PartNode>,
        tooling: ToolingTier,
        maker_id: impl Into<String>,
        day: u32,
    ) -> Result<Self, String> {
        if parts.is_empty() {
            return Err("PartGraph::assemble requires at least one PartNode".into());
        }
        let mut batch_signatures = Vec::new();
        for p in &parts {
            let sig = p.sample.provenance.forensics_signature();
            if !batch_signatures.contains(&sig) {
                batch_signatures.push(sig);
            }
        }
        Ok(Self {
            id: id.into(),
            name: name.into(),
            parts,
            rules: RuleGraph::default(),
            tolerance: tooling.tolerance(),
            lineage: ItemLineage {
                maker_id: maker_id.into(),
                craft_day: day,
                batch_signatures,
                repair_count: 0,
                deeds: Vec::new(),
            },
        })
    }

    pub fn wire_rule(&mut self, trigger: Trigger, scope: Scope, effect: Effect) {
        self.rules.rules.push(Rule {
            trigger,
            scope,
            effect,
        });
    }

    pub fn trigger_device(&self, trigger: Trigger, max_depth: usize) -> Vec<FiredEffect> {
        self.rules.fire(trigger, max_depth)
    }

    pub fn total_mass_kg(&self) -> f32 {
        self.parts.iter().map(|p| p.sample.mass_kg).sum()
    }

    pub fn evaluate_stress(&mut self, ctx: &StressContext, bus: &mut CausalBus) -> StressReport {
        let mut failures = Vec::new();

        let has_power = self.parts.iter().any(|p| p.socket == PartSocket::PowerCell);
        let max_conductive = self
            .parts
            .iter()
            .filter(|p| {
                matches!(
                    p.socket,
                    PartSocket::Frame | PartSocket::Conduit | PartSocket::EdgeBarrel
                )
            })
            .map(|p| p.sample.matter.conductivity)
            .fold(0.0_f32, f32::max);
        let insulators: Vec<&PartNode> = self
            .parts
            .iter()
            .filter(|p| matches!(p.socket, PartSocket::Grip | PartSocket::CasingInsulation))
            .collect();
        let insulation_ok = !insulators.is_empty()
            && insulators
                .iter()
                .all(|p| p.sample.matter.conductivity <= 0.25 && p.integrity > 0.1);
        let max_wetness = self
            .parts
            .iter()
            .map(|p| p.sample.matter.wetness)
            .fold(ctx.ambient_wetness, f32::max);

        if has_power && max_conductive >= 0.5 && !insulation_ok && max_wetness >= 0.2 {
            let volts = (ctx.load_watts.max(120.0) * 0.25 * max_conductive * (0.5 + max_wetness))
                .min(600.0);
            failures.push(FailureEvent::WielderArcShock { volts });
            bus.emit(WorldImpulse::RainConductedArc {
                district: ctx.district.clone(),
                location: ctx.location.clone(),
            });
        }

        let head_mass: f32 = self
            .parts
            .iter()
            .filter(|p| {
                matches!(
                    p.socket,
                    PartSocket::EdgeBarrel | PartSocket::ActuatorPayload
                )
            })
            .map(|p| p.sample.mass_kg)
            .sum();
        if head_mass >= 2.5 && ctx.impact_force >= 60.0 {
            for p in &mut self.parts {
                if matches!(p.socket, PartSocket::Grip | PartSocket::Frame)
                    && p.sample.structural.hardness < 0.45
                {
                    let damage = (ctx.impact_force / 80.0)
                        * (head_mass / 2.5)
                        * (1.0 - p.sample.structural.hardness);
                    p.integrity = (p.integrity - damage).clamp(0.0, 1.0);
                    if p.integrity <= 0.0 {
                        failures.push(FailureEvent::PartSnapped { socket: p.socket });
                    }
                }
            }
        }

        if ctx.load_watts > 0.0 {
            for p in &mut self.parts {
                if p.socket == PartSocket::Conduit {
                    let capacity =
                        (p.sample.matter.conductivity * p.sample.structural.purity * 1000.0)
                            .max(50.0);
                    if ctx.load_watts > capacity {
                        let excess_ratio = (ctx.load_watts - capacity) / capacity;
                        p.sample.matter.temperature_c =
                            ctx.ambient_temp_c.max(p.sample.matter.temperature_c)
                                + 180.0 * excess_ratio;
                        let temp = p.sample.matter.temperature_c;
                        if temp >= p.sample.structural.melting_c * 0.7
                            || (p.sample.matter.flammability >= 0.4 && temp >= 220.0)
                        {
                            p.sample.matter.burning = true;
                            p.integrity = (p.integrity - 0.5).clamp(0.0, 1.0);
                            failures.push(FailureEvent::ThermalOverload {
                                socket: p.socket,
                                temp_c: temp,
                            });
                        }
                    }
                }
            }
        }

        let jam_probability = (self.tolerance * 0.65).clamp(0.0, 0.45);
        if self.tolerance >= 0.25 && ctx.impact_force > 0.0 {
            failures.push(FailureEvent::MechanismJam {
                jam_prob: jam_probability,
            });
        }

        let functional = !failures.iter().any(|f| {
            matches!(
                f,
                FailureEvent::PartSnapped { .. } | FailureEvent::ThermalOverload { .. }
            )
        });

        StressReport {
            failures,
            total_mass_kg: self.total_mass_kg(),
            jam_probability,
            functional,
        }
    }

    /// Export this assembled `PartGraph` as a `ProcModelRegistry`-compatible YAML recipe (`src/proc_mesh.rs`).
    pub fn to_proc_mesh_yaml(&self, model_name: &str) -> String {
        let model_key: String = model_name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect();
        let mut out = String::from("colours:\n");
        for (i, p) in self.parts.iter().enumerate() {
            let [r, g, b] = p.sample.color_rgb;
            out.push_str(&format!("  part_{i}: [{r:.3}, {g:.3}, {b:.3}]\n"));
        }
        out.push_str("models:\n");
        out.push_str(&format!("  {model_key}:\n"));
        out.push_str(&format!("    about: \"{}\"\n", self.name.replace('"', "'")));
        out.push_str("    parts:\n");
        for (i, p) in self.parts.iter().enumerate() {
            let [sx, sy, sz] = p.dims_m;
            let [ox, oy, oz] = p.offset_m;
            out.push_str(&format!("      - box: [{sx:.3}, {sy:.3}, {sz:.3}]\n"));
            out.push_str(&format!("        at: [{ox:.3}, {oy:.3}, {oz:.3}]\n"));
            out.push_str(&format!("        colour: part_{i}\n"));
        }
        out
    }

    pub fn disassemble(&self, logic: &RuleGraph) -> (Vec<MaterialSample>, CraftBlueprint) {
        self.disassemble_with_precision(logic, ToolingTier::GridLatheKiln)
    }

    pub fn disassemble_with_precision(
        &self,
        logic: &RuleGraph,
        precision: ToolingTier,
    ) -> (Vec<MaterialSample>, CraftBlueprint) {
        let mut recovered_parts = Vec::with_capacity(self.parts.len());
        let mut required_sockets = Vec::with_capacity(self.parts.len());
        for p in &self.parts {
            let mut sample = p.sample.clone();
            sample.mass_kg =
                (sample.mass_kg * precision.yield_ratio() * p.integrity.max(0.1)).max(0.02);
            recovered_parts.push(sample);
            required_sockets.push((p.socket, p.sample.kind));
        }
        let rules = if logic.rules.is_empty() {
            self.rules.clone()
        } else {
            logic.clone()
        };
        let blueprint = CraftBlueprint {
            id: format!("bp_{}", self.id),
            name: format!("{} Blueprint", self.name),
            author_id: self.lineage.maker_id.clone(),
            required_sockets,
            rules,
            patent_filed: false,
            patented_by: None,
            royalty_rate: 0.0,
        };
        (recovered_parts, blueprint)
    }
}

/// Placed physical 3D device combining a `PartGraph` assembly and live `RuleGraph` logic.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CraftedDevice {
    pub id: u32,
    pub pos: [f32; 3],
    pub maker_id: u32,
    pub assembly: PartGraph,
    pub logic: RuleGraph,
}

impl CraftedDevice {
    pub fn bakery_blackout_backup(id: u32, pos: [f32; 3], maker_id: u32) -> Self {
        let parts = vec![
            PartNode {
                socket: PartSocket::Frame,
                sample: MaterialSample::copper_ore("south_hill", 0.9, id as u64 * 11),
                dims_m: [0.36, 0.28, 0.26],
                offset_m: [0.0, 0.14, 0.0],
                integrity: 1.0,
            },
            PartNode {
                socket: PartSocket::PowerCell,
                sample: MaterialSample::fulgurite_crystal("storm_crater", 0.75, id as u64 * 13),
                dims_m: [0.16, 0.18, 0.16],
                offset_m: [0.0, 0.34, 0.0],
                integrity: 1.0,
            },
            PartNode {
                socket: PartSocket::CasingInsulation,
                sample: MaterialSample::polymer_grip("workshop", id as u64 * 17),
                dims_m: [0.40, 0.06, 0.30],
                offset_m: [0.0, 0.03, 0.0],
                integrity: 1.0,
            },
        ];
        let mut logic = RuleGraph::default();
        logic.rules.push(Rule {
            trigger: Trigger::OnPowerActive,
            scope: Scope::CurrentRoom,
            effect: Effect::ApplyStimulus(Stimulus::Electricity(35.0)),
        });
        let mut assembly = PartGraph::assemble(
            format!("bakery_backup_{id}"),
            "Bakery Blackout Backup",
            parts,
            ToolingTier::GridLatheKiln,
            format!("actor_{maker_id}"),
            1,
        )
        .unwrap_or_else(|_| PartGraph {
            id: format!("bakery_backup_{id}"),
            name: "Bakery Blackout Backup".into(),
            parts: Vec::new(),
            rules: RuleGraph::default(),
            tolerance: 0.05,
            lineage: ItemLineage::default(),
        });
        assembly.rules = logic.clone();
        Self {
            id,
            pos,
            maker_id,
            assembly,
            logic,
        }
    }

    pub fn vault_cryo_jammer(id: u32, pos: [f32; 3], maker_id: u32) -> Self {
        let parts = vec![
            PartNode {
                socket: PartSocket::Frame,
                sample: MaterialSample::titanium_ingot("vault_ore", 1.8, id as u64 * 19),
                dims_m: [0.30, 0.32, 0.30],
                offset_m: [0.0, 0.16, 0.0],
                integrity: 1.0,
            },
            PartNode {
                socket: PartSocket::PowerCell,
                sample: MaterialSample::fulgurite_crystal("storm_crater", 0.9, id as u64 * 23),
                dims_m: [0.14, 0.22, 0.14],
                offset_m: [0.0, 0.38, 0.0],
                integrity: 1.0,
            },
            PartNode {
                socket: PartSocket::Grip,
                sample: MaterialSample::polymer_grip("workshop", id as u64 * 29),
                dims_m: [0.08, 0.14, 0.08],
                offset_m: [0.18, 0.20, 0.0],
                integrity: 1.0,
            },
        ];
        let mut logic = RuleGraph::default();
        logic.rules.push(Rule {
            trigger: Trigger::OnDoorOpen,
            scope: Scope::CurrentRoom,
            effect: Effect::ApplyStimulus(Stimulus::Jammer(0.95)),
        });
        logic.rules.push(Rule {
            trigger: Trigger::OnSignalBlinded,
            scope: Scope::CurrentRoom,
            effect: Effect::ApplyStimulus(Stimulus::Cold(110.0)),
        });
        let mut assembly = PartGraph::assemble(
            format!("vault_cryo_jammer_{id}"),
            "Vault Cryo Jammer",
            parts,
            ToolingTier::GridLatheKiln,
            format!("actor_{maker_id}"),
            1,
        )
        .unwrap_or_else(|_| PartGraph {
            id: format!("vault_cryo_jammer_{id}"),
            name: "Vault Cryo Jammer".into(),
            parts: Vec::new(),
            rules: RuleGraph::default(),
            tolerance: 0.05,
            lineage: ItemLineage::default(),
        });
        assembly.rules = logic.clone();
        Self {
            id,
            pos,
            maker_id,
            assembly,
            logic,
        }
    }

    pub fn trigger_device(&self, trigger: Trigger) -> Vec<FiredEffect> {
        self.logic.fire(trigger, 4)
    }
}

// ---------------------------------------------------------------------------
// Degree 4: Blueprints, Patents, Org Factory Lines & Forensics Traceability
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CraftBlueprint {
    pub id: String,
    pub name: String,
    pub author_id: String,
    pub required_sockets: Vec<(PartSocket, MaterialKind)>,
    pub rules: RuleGraph,
    pub patent_filed: bool,
    pub patented_by: Option<String>,
    pub royalty_rate: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum LicensingOutcome {
    Owned,
    Licensed {
        patent_holder: String,
        royalty_due: f32,
    },
    Pirated {
        patent_holder: String,
    },
    PublicDomain,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OrgBatchReport {
    pub produced: Vec<PartGraph>,
    pub licensing: LicensingOutcome,
    pub total_royalty_due: f32,
    pub batch_signatures: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OrgFactoryLine {
    pub org_name: String,
    pub blueprint_id: String,
    pub workers: u32,
    pub daily_target: u32,
    pub units_produced: u32,
}

/// Unified crafting ledger held on `UniverseSim::craft_engine`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CraftEngine {
    pub blueprints: BTreeMap<String, CraftBlueprint>,
    pub devices: Vec<CraftedDevice>,
    pub batch_registry: BTreeMap<String, (u32, String)>,
    pub factory_lines: Vec<OrgFactoryLine>,
    pub maker_reputation: BTreeMap<String, f32>,
}

impl CraftEngine {
    pub fn discover_blueprint(&mut self, bp: CraftBlueprint) {
        self.blueprints.entry(bp.id.clone()).or_insert(bp);
    }

    pub fn file_patent(
        &mut self,
        blueprint_id: &str,
        owner_org: &str,
        royalty_per_day: u32,
        patents: &mut PatentOffice,
    ) -> bool {
        let Some(bp) = self.blueprints.get_mut(blueprint_id) else {
            return false;
        };
        if bp.patent_filed || !patents.register_patent(&bp.name, owner_org, royalty_per_day, false)
        {
            return false;
        }
        bp.patent_filed = true;
        bp.patented_by = Some(owner_org.to_string());
        bp.royalty_rate = ((royalty_per_day as f32) / 200.0).clamp(0.05, 0.5);
        true
    }

    pub fn start_org_factory_line(
        &mut self,
        org_name: &str,
        blueprint_id: &str,
        workers: u32,
        daily_target: u32,
    ) {
        self.factory_lines.push(OrgFactoryLine {
            org_name: org_name.to_string(),
            blueprint_id: blueprint_id.to_string(),
            workers: workers.max(1),
            daily_target: daily_target.max(1),
            units_produced: 0,
        });
    }

    pub fn step_factory_day(&mut self, day: u32, forensics: &mut ForensicsLab) -> u32 {
        let mut total_made = 0u32;
        for line in &mut self.factory_lines {
            let made = line.daily_target.min(line.workers * 3);
            line.units_produced += made;
            total_made += made;
            let tag = format!("BATCH-FAC-{:04X}-{}", day, line.org_name);
            self.batch_registry
                .insert(tag.clone(), (line.workers, line.org_name.clone()));
            let _ = forensics.record_scene(
                "town",
                format!("{} [{}]", line.org_name, tag),
                vec![TraceKind::Toolmarks],
            );
            *self
                .maker_reputation
                .entry(line.org_name.clone())
                .or_insert(0.0) += made as f32 * 0.5;
        }
        total_made
    }

    pub fn check_licensing(
        &self,
        blueprint_id: &str,
        producer_org: &str,
        paid_license: bool,
        batch_value: f32,
    ) -> LicensingOutcome {
        let Some(bp) = self.blueprints.get(blueprint_id) else {
            return LicensingOutcome::PublicDomain;
        };
        let Some(holder) = &bp.patented_by else {
            return LicensingOutcome::PublicDomain;
        };
        if holder == producer_org {
            LicensingOutcome::Owned
        } else if paid_license {
            LicensingOutcome::Licensed {
                patent_holder: holder.clone(),
                royalty_due: (batch_value * bp.royalty_rate).max(0.0),
            }
        } else {
            LicensingOutcome::Pirated {
                patent_holder: holder.clone(),
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn run_org_production_batch(
        &mut self,
        blueprint_id: &str,
        producer_org: &str,
        paid_license: bool,
        stock: &mut Vec<MaterialSample>,
        units: u32,
        tooling: ToolingTier,
        day: u32,
    ) -> Result<OrgBatchReport, String> {
        let bp = self
            .blueprints
            .get(blueprint_id)
            .cloned()
            .ok_or_else(|| format!("unknown blueprint '{blueprint_id}'"))?;
        if units == 0 {
            return Err("units must be >= 1".into());
        }

        let mut produced = Vec::new();
        let mut batch_signatures = Vec::new();
        let mut batch_value = 0.0_f32;

        for unit_idx in 0..units {
            let mut chosen_indices = Vec::with_capacity(bp.required_sockets.len());
            for &(_, req_kind) in &bp.required_sockets {
                let pos = stock
                    .iter()
                    .enumerate()
                    .find(|(idx, s)| s.kind == req_kind && !chosen_indices.contains(idx))
                    .map(|(idx, _)| idx);
                match pos {
                    Some(idx) => chosen_indices.push(idx),
                    None => break,
                }
            }
            if chosen_indices.len() < bp.required_sockets.len() {
                break;
            }

            let mut consumed_pairs: Vec<(usize, MaterialSample)> =
                Vec::with_capacity(chosen_indices.len());
            let mut sorted_desc = chosen_indices.clone();
            sorted_desc.sort_unstable_by(|a, b| b.cmp(a));
            for idx in sorted_desc {
                consumed_pairs.push((idx, stock.remove(idx)));
            }

            let mut nodes = Vec::with_capacity(bp.required_sockets.len());
            for (slot_i, &(socket, _)) in bp.required_sockets.iter().enumerate() {
                let target_orig_idx = chosen_indices[slot_i];
                if let Some(pos) = consumed_pairs
                    .iter()
                    .position(|(i, _)| *i == target_orig_idx)
                {
                    let (_, sample) = consumed_pairs.remove(pos);
                    batch_value += sample.base_value;
                    nodes.push(PartNode {
                        socket,
                        sample,
                        dims_m: [0.18, 0.12, 0.12],
                        offset_m: [0.0, slot_i as f32 * 0.14, 0.0],
                        integrity: 1.0,
                    });
                }
            }

            let mut item = PartGraph::assemble(
                format!("{}_{}_{}", bp.id, producer_org, unit_idx + 1),
                bp.name.replace(" Blueprint", ""),
                nodes,
                tooling,
                producer_org,
                day,
            )?;
            item.rules = bp.rules.clone();
            for sig in &item.lineage.batch_signatures {
                if !batch_signatures.contains(sig) {
                    batch_signatures.push(sig.clone());
                }
            }
            produced.push(item);
        }

        if produced.is_empty() {
            return Err("insufficient conserved stock for even 1 unit".into());
        }

        let licensing = self.check_licensing(blueprint_id, producer_org, paid_license, batch_value);
        let total_royalty_due = match &licensing {
            LicensingOutcome::Licensed { royalty_due, .. } => *royalty_due,
            _ => 0.0,
        };
        let rep = self
            .maker_reputation
            .entry(producer_org.to_string())
            .or_insert(0.0);
        *rep += produced.len() as f32 * (1.0 - tooling.tolerance());

        Ok(OrgBatchReport {
            produced,
            licensing,
            total_royalty_due,
            batch_signatures,
        })
    }

    pub fn record_crafted_forensics(
        item: &PartGraph,
        society: &str,
        lab: &mut ForensicsLab,
    ) -> u64 {
        let mut traces = vec![TraceKind::Toolmarks];
        if item.parts.iter().any(|p| {
            matches!(
                p.sample.kind,
                MaterialKind::Chemical | MaterialKind::Energetic
            )
        }) {
            traces.push(TraceKind::ChemResidue);
        }
        let suspect = format!(
            "{} [{}]",
            item.lineage.maker_id,
            item.lineage.batch_signatures.join(",")
        );
        lab.record_scene(society, suspect, traces)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drug_economy::SpeciesReaction;

    fn base_params(
        kind: ProcessKind,
        temp_c: f32,
        dur: f32,
        tooling: ToolingTier,
    ) -> ProcessParams {
        ProcessParams {
            kind,
            temperature_c: temp_c,
            duration_mins: dur,
            tooling,
            ventilated: true,
        }
    }

    #[test]
    fn swg_provenance_changes_alloy_conductivity_and_preserves_signature() {
        let low_copper = MaterialSample::copper_ore("north_quarry", 0.35, 101);
        let high_copper = MaterialSample::copper_ore("south_hill", 0.98, 202);
        let storm_crystal = MaterialSample::fulgurite_crystal("storm_crater_4", 0.95, 303);

        let params = base_params(
            ProcessKind::MixAlloy,
            1250.0,
            25.0,
            ToolingTier::GridLatheKiln,
        );
        let low_out = run_process(&[low_copper, storm_crystal.clone()], params, 1, 5).unwrap();
        let high_out = run_process(&[high_copper, storm_crystal], params, 1, 5).unwrap();

        assert!(high_out.sample.matter.conductivity > low_out.sample.matter.conductivity);
        assert!(high_out.sample.base_value > low_out.sample.base_value);
        assert!(
            high_out
                .sample
                .provenance
                .origin_region
                .contains("south_hill")
        );
        assert!(
            high_out
                .sample
                .provenance
                .origin_region
                .contains("storm_crater_4")
        );
        assert!(high_out.discovered_signature.contains("BATCH-"));
    }

    #[test]
    fn continuous_culinary_curve_produces_undercooked_artisan_and_charred_carbon() {
        let dough = MaterialSample::wheat_dough("sunlit_farm", 0.90, 44);

        let under = run_process(
            std::slice::from_ref(&dough),
            base_params(ProcessKind::HeatSmelt, 110.0, 15.0, ToolingTier::HandTools),
            1,
            5,
        )
        .unwrap();
        let artisan = run_process(
            std::slice::from_ref(&dough),
            base_params(ProcessKind::HeatSmelt, 210.0, 20.0, ToolingTier::BenchJigs),
            1,
            5,
        )
        .unwrap();
        let charred = run_process(
            &[dough],
            base_params(ProcessKind::HeatSmelt, 340.0, 25.0, ToolingTier::HandTools),
            1,
            5,
        )
        .unwrap();

        assert_eq!(under.quality, ProcessQuality::Undercooked);
        assert!(matches!(
            artisan.quality,
            ProcessQuality::Artisan | ProcessQuality::Masterwork
        ));
        assert!(artisan.sample.base_value > under.sample.base_value * 3.0);
        assert_eq!(charred.quality, ProcessQuality::CharredCarbon);
        assert_eq!(charred.sample.kind, MaterialKind::Chemical);
        assert!(charred.sample.matter.flammability >= 0.8);
    }

    #[test]
    fn aging_spoilage_and_hot_energetic_instability_work_over_game_days() {
        let mut bread = MaterialSample::wheat_dough("plaza_bakery", 0.8, 1);
        let mut spoiled = false;
        for _ in 0..6 {
            if matches!(
                step_sample_day(&mut bread, 34.0),
                Some(SampleEvent::Spoiled)
            ) {
                spoiled = true;
                break;
            }
        }
        assert!(spoiled);

        let mut cheese = MaterialSample::raw_cheese("hill_dairy", 2);
        let initial_val = cheese.base_value;
        let mut hit_peak = false;
        for _ in 0..30 {
            if matches!(
                step_sample_day(&mut cheese, 14.0),
                Some(SampleEvent::AgedPeak { .. })
            ) {
                hit_peak = true;
            }
        }
        assert!(hit_peak);
        assert!(cheese.base_value > initial_val * 1.5);

        let mut nitro = MaterialSample::nitro_compound("bunker_lab", 0.42, 3);
        let e1 = step_sample_day(&mut nitro, 48.0);
        let e2 = step_sample_day(&mut nitro, 52.0);
        assert!(matches!(e1, Some(SampleEvent::SweatingUnstable)));
        assert!(matches!(e2, Some(SampleEvent::SpontaneousIgnition)));
        assert!(nitro.matter.burning);
    }

    #[test]
    fn cross_species_biochemistry_makes_espresso_stimulant_for_humans_and_toxin_for_aliens() {
        let beans = MaterialSample::coffee_beans("plaza_cafe", 77);
        let brewed = run_process(
            &[beans],
            base_params(
                ProcessKind::FermentDistill,
                94.0,
                20.0,
                ToolingTier::BenchJigs,
            ),
            1,
            5,
        )
        .unwrap();

        let human = SpeciesBiology {
            species: "human".into(),
            lipid_need: 0.1,
            alkaloid_affinity: 0.8,
            hormone_affinity: 0.2,
            sulfur_affinity: -0.2,
        };
        let alien_elite = SpeciesBiology {
            species: "vakkex_elite".into(),
            lipid_need: 0.85,
            alkaloid_affinity: -0.9,
            hormone_affinity: 0.1,
            sulfur_affinity: 0.4,
        };

        assert_eq!(
            evaluate_species_reaction(&brewed.sample, &human).reaction,
            SpeciesReaction::Stimulant
        );
        assert_eq!(
            evaluate_species_reaction(&brewed.sample, &alien_elite).reaction,
            SpeciesReaction::LethalToxin
        );
    }

    #[test]
    fn unventilated_kiln_and_loud_workstation_emit_causal_bus_impulses() {
        let mut bus = CausalBus::default();
        let copper = MaterialSample::copper_ore("mine_1", 0.8, 10);
        let mut params = base_params(
            ProcessKind::HeatSmelt,
            1150.0,
            30.0,
            ToolingTier::GridLatheKiln,
        );
        params.ventilated = false;

        let _ = run_process_with_bus(
            &[copper],
            params,
            1,
            5,
            "basement_foundry",
            [4.0, 0.0, -2.0],
            &mut bus,
        )
        .unwrap();
        let drained = bus.drain_for_day(5);
        assert!(drained
            .iter()
            .any(|i| matches!(i, WorldImpulse::SealedRoomOxygenLow { room, .. } if room == "basement_foundry")));
        assert!(drained.iter().any(
            |i| matches!(i, WorldImpulse::AcousticAlert { radius_m, .. } if *radius_m >= 18.0)
        ));
    }

    #[test]
    fn part_graph_rain_arc_back_shocks_uninsulated_wielder_and_polymer_grip_fixes_it() {
        let mut bus = CausalBus::default();
        let copper_frame = PartNode {
            socket: PartSocket::Frame,
            sample: MaterialSample::copper_ore("south_hill", 0.95, 1),
            dims_m: [0.1, 0.5, 0.1],
            offset_m: [0.0, 0.25, 0.0],
            integrity: 1.0,
        };
        let power_cell = PartNode {
            socket: PartSocket::PowerCell,
            sample: MaterialSample::fulgurite_crystal("storm_4", 0.9, 2),
            dims_m: [0.08, 0.12, 0.08],
            offset_m: [0.0, 0.15, 0.08],
            integrity: 1.0,
        };

        let mut bare = PartGraph::assemble(
            "arc_prod_bare",
            "Uninsulated Arc Prod",
            vec![copper_frame.clone(), power_cell.clone()],
            ToolingTier::BenchJigs,
            "player_1",
            3,
        )
        .unwrap();

        let rain_ctx = StressContext {
            ambient_wetness: 0.85,
            ambient_temp_c: 18.0,
            load_watts: 450.0,
            impact_force: 20.0,
            district: "plaza".into(),
            location: "fountain_steps".into(),
        };

        let report_bare = bare.evaluate_stress(&rain_ctx, &mut bus);
        assert!(
            report_bare
                .failures
                .iter()
                .any(|f| matches!(f, FailureEvent::WielderArcShock { .. }))
        );
        assert!(
            bus.drain_for_day(3)
                .iter()
                .any(|i| matches!(i, WorldImpulse::RainConductedArc { .. }))
        );

        let mut safe = PartGraph::assemble(
            "arc_prod_safe",
            "Insulated Arc Prod",
            vec![
                copper_frame,
                power_cell,
                PartNode {
                    socket: PartSocket::Grip,
                    sample: MaterialSample::polymer_grip("workshop", 3),
                    dims_m: [0.06, 0.18, 0.06],
                    offset_m: [0.0, 0.0, 0.0],
                    integrity: 1.0,
                },
            ],
            ToolingTier::BenchJigs,
            "player_1",
            3,
        )
        .unwrap();
        let report_safe = safe.evaluate_stress(&rain_ctx, &mut bus);
        assert!(
            !report_safe
                .failures
                .iter()
                .any(|f| matches!(f, FailureEvent::WielderArcShock { .. }))
        );
    }

    #[test]
    fn heavy_titanium_head_snaps_softwood_grip_while_hard_grip_survives() {
        let mut bus = CausalBus::default();
        let heavy_head = PartNode {
            socket: PartSocket::EdgeBarrel,
            sample: MaterialSample::titanium_ingot("vault_ore", 4.5, 11),
            dims_m: [0.22, 0.14, 0.12],
            offset_m: [0.0, 0.75, 0.0],
            integrity: 1.0,
        };
        let soft_grip = PartNode {
            socket: PartSocket::Grip,
            sample: MaterialSample::hardwood("pine_grove", 0.25, 12),
            dims_m: [0.04, 0.70, 0.04],
            offset_m: [0.0, 0.35, 0.0],
            integrity: 1.0,
        };

        let mut sledge = PartGraph::assemble(
            "heavy_sledge",
            "Heavy Titanium Sledge",
            vec![heavy_head.clone(), soft_grip],
            ToolingTier::HandTools,
            "player_1",
            4,
        )
        .unwrap();
        let hit_ctx = StressContext {
            ambient_wetness: 0.0,
            ambient_temp_c: 22.0,
            load_watts: 0.0,
            impact_force: 95.0,
            district: "plaza".into(),
            location: "ring".into(),
        };

        let rep = sledge.evaluate_stress(&hit_ctx, &mut bus);
        assert!(!rep.functional);
        assert!(rep.failures.iter().any(|f| matches!(
            f,
            FailureEvent::PartSnapped {
                socket: PartSocket::Grip
            }
        )));

        let mut reinforced = PartGraph::assemble(
            "reinforced_sledge",
            "Reinforced Titanium Sledge",
            vec![
                heavy_head,
                PartNode {
                    socket: PartSocket::Grip,
                    sample: MaterialSample::polymer_grip("foundry", 13),
                    dims_m: [0.05, 0.70, 0.05],
                    offset_m: [0.0, 0.35, 0.0],
                    integrity: 1.0,
                },
            ],
            ToolingTier::GridLatheKiln,
            "player_1",
            4,
        )
        .unwrap();
        assert!(reinforced.evaluate_stress(&hit_ctx, &mut bus).functional);
    }

    #[test]
    fn thermal_conduit_overload_ignites_under_gauged_conduit() {
        let mut bus = CausalBus::default();
        let mut cheap_wire = MaterialSample::polymer_grip("scrap_bin", 21);
        cheap_wire.matter.conductivity = 0.2;
        cheap_wire.structural.purity = 0.5;
        let mut device = PartGraph::assemble(
            "bike_motor",
            "Overdriven Cargo Motor",
            vec![PartNode {
                socket: PartSocket::Conduit,
                sample: cheap_wire,
                dims_m: [0.03, 0.30, 0.03],
                offset_m: [0.0, 0.15, 0.0],
                integrity: 1.0,
            }],
            ToolingTier::HandTools,
            "player_1",
            5,
        )
        .unwrap();

        let overload_ctx = StressContext {
            ambient_wetness: 0.0,
            ambient_temp_c: 28.0,
            load_watts: 900.0,
            impact_force: 0.0,
            district: "main_st".into(),
            location: "bike_lane".into(),
        };
        let rep = device.evaluate_stress(&overload_ctx, &mut bus);
        assert!(!rep.functional);
        assert!(rep.failures.iter().any(|f| matches!(
            f,
            FailureEvent::ThermalOverload {
                socket: PartSocket::Conduit,
                ..
            }
        )));
    }

    #[test]
    fn precision_ladder_governs_jam_rate_and_yield_without_hard_locks() {
        assert!(
            ToolingTier::BareHands.jam_probability() > ToolingTier::GridLatheKiln.jam_probability()
        );
        assert!(ToolingTier::AlienFabricator.yield_ratio() > ToolingTier::BareHands.yield_ratio());
        assert!(ToolingTier::BareHands.tolerance() > 0.30);
        assert!(ToolingTier::AlienFabricator.tolerance() < 0.01);
    }

    #[test]
    fn proc_mesh_yaml_export_matches_proc_model_registry_schema() {
        let dev = CraftedDevice::bakery_blackout_backup(1, [0.0, 0.0, 0.0], 1);
        let yaml = dev.assembly.to_proc_mesh_yaml("craft_n_device_1");
        assert!(yaml.contains("colours:"));
        assert!(yaml.contains("part_0:"));
        assert!(yaml.contains("models:"));
        assert!(yaml.contains("craft_n_device_1:"));
        assert!(yaml.contains("- box:"));
    }

    #[test]
    fn bench_disassembly_recovers_parts_and_extracts_rulegraph_blueprint() {
        let dev = CraftedDevice::vault_cryo_jammer(2, [1.0, 0.0, 2.0], 7);
        let (parts, bp) = dev.assembly.disassemble(&dev.logic);
        assert_eq!(parts.len(), 3);
        assert_eq!(bp.required_sockets.len(), 3);
        assert_eq!(bp.rules.rules.len(), 2);
        assert!(!bp.patent_filed);
    }

    #[test]
    fn craftable_rulegraph_device_chains_sensors_and_actuators_with_depth_guard() {
        let dev = CraftedDevice::vault_cryo_jammer(3, [0.0, 0.0, 0.0], 1);
        let fired = dev.trigger_device(Trigger::OnDoorOpen);
        assert_eq!(fired.len(), 2);
        assert!(matches!(
            fired[0].effect,
            Effect::ApplyStimulus(Stimulus::Jammer(_))
        ));
        assert!(matches!(
            fired[1].effect,
            Effect::ApplyStimulus(Stimulus::Cold(_))
        ));
    }

    #[test]
    fn patent_and_org_mass_production_consumes_conserved_stock_and_flags_piracy() {
        let mut engine = CraftEngine::default();
        let mut patents = PatentOffice::default();
        let bp = CraftBlueprint {
            id: "bp_arc_bike".into(),
            name: "Rain-Safe Arc Bike Blueprint".into(),
            author_id: "octile_works".into(),
            required_sockets: vec![
                (PartSocket::Frame, MaterialKind::Metal),
                (PartSocket::Grip, MaterialKind::Polymer),
            ],
            rules: RuleGraph::default(),
            patent_filed: false,
            patented_by: None,
            royalty_rate: 0.0,
        };
        engine.discover_blueprint(bp);
        assert!(engine.file_patent("bp_arc_bike", "octile_works", 30, &mut patents));
        assert!(patents.patents.contains_key("Rain-Safe Arc Bike Blueprint"));

        let mut stock = vec![
            MaterialSample::copper_ore("south_hill", 0.92, 81),
            MaterialSample::polymer_grip("plaza", 82),
            MaterialSample::copper_ore("south_hill", 0.90, 83),
            MaterialSample::polymer_grip("plaza", 84),
        ];

        let report = engine
            .run_org_production_batch(
                "bp_arc_bike",
                "med_builders",
                true,
                &mut stock,
                2,
                ToolingTier::AutomatedLine,
                10,
            )
            .unwrap();
        assert_eq!(report.produced.len(), 2);
        assert!(stock.is_empty());
        assert!(matches!(
            report.licensing,
            LicensingOutcome::Licensed { .. }
        ));
        assert!(report.total_royalty_due > 0.0);

        let piracy = engine.check_licensing("bp_arc_bike", "black_syndicate", false, 200.0);
        assert!(matches!(
            piracy,
            LicensingOutcome::Pirated { ref patent_holder } if patent_holder == "octile_works"
        ));
    }

    #[test]
    fn item_lineage_and_forensics_trace_crafted_batches_back_to_maker() {
        let mut item = PartGraph::assemble(
            "custom_shell",
            "Custom Fulgurite Shell",
            vec![PartNode {
                socket: PartSocket::ActuatorPayload,
                sample: MaterialSample::nitro_compound("hidden_foundry", 0.8, 99),
                dims_m: [0.05, 0.12, 0.05],
                offset_m: [0.0, 0.0, 0.0],
                integrity: 1.0,
            }],
            ToolingTier::GridLatheKiln,
            "smith_marco",
            12,
        )
        .unwrap();

        let base_mult = item.lineage.legend_value_mult();
        item.lineage.record_deed("Survived Storm 1");
        item.lineage.record_deed("Defended Plaza Bakery");
        item.lineage.record_repair();
        assert!(item.lineage.legend_value_mult() > base_mult);

        let mut lab = ForensicsLab::default();
        let scene_id = CraftEngine::record_crafted_forensics(&item, "town", &mut lab);
        assert!(lab.scenes.contains_key(&scene_id));
        let mut solved = Vec::new();
        for _ in 0..4 {
            solved.extend(lab.step_day(1.0));
        }
        assert!(solved.iter().any(|(soc, suspect)| soc == "town"
            && suspect.contains("smith_marco")
            && suspect.contains("BATCH-")));
    }
}
