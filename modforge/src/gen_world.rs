//! Generative World Engine (Gen World 1..7, topside-goal North Star).
//!
//! Hardcoded lists become known and boring; exploring the unknown requires
//! compositional generation across every layer of the universe using the same
//! DRY primitives (`MatterProps`, `RuleGraph`, `ActorDef`, `Enterprise`,
//! `Government`, `RobTarget`, `MindProfile`):
//! - Gen World 1: Materials, items, and property-driven gear (`SynthesizedItem`).
//! - Gen World 2: Multi-tier enterprises, supply-chain DAGs & heist targets (`generate_supply_network`).
//! - Gen World 3: Buildings, security layers & alternate entries (`generate_heist_site`).
//! - Gen World 4: Regimes, cultures & jurisdiction-scoped governments (`generate_government`).
//! - Gen World 5: Living MUD quests/contracts from live world imbalances (`generate_missions_from_world`).
//! - Gen World 6: Infinite post-Episode-1 realities (`synthesize_reality`).
//! - Gen World 7: Post-storm & alien wildlife food webs (`synthesize_ecosystem`).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::actor::{ActorDef, Behaviour, Lineage, Mutation, Rarity, Sentience};
use crate::chemistry::MatterProps;
use crate::combat::Protection;
use crate::economy::{
    ChainRecipe, EconomyWorld, Enterprise, JobRole, NpcWorker, RobKind, RobTarget,
};
use crate::faction::{EnforcerKind, FactionWorld, Government, LawEntry, LawKind, ProtectedClass};
use crate::roll::salted_index;
use crate::rules::RuleGraph;
use crate::show::MindProfile;

// ---------------------------------------------------------------------------
// Gen World 1: Generative Materials, Items & Property-Driven Crafting
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemForm {
    Blade,
    Barrel,
    Frame,
    Circuit,
    Vial,
    Garment,
    Core,
}

impl ItemForm {
    pub const ALL: [ItemForm; 7] = [
        ItemForm::Blade,
        ItemForm::Barrel,
        ItemForm::Frame,
        ItemForm::Circuit,
        ItemForm::Vial,
        ItemForm::Garment,
        ItemForm::Core,
    ];
}

/// Compositional item synthesized from `MatterProps x ItemForm x RuleGraph`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SynthesizedItem {
    pub name: String,
    pub material_name: String,
    pub form: ItemForm,
    pub tier: u32,
    pub matter: MatterProps,
    pub rules: RuleGraph,
    pub damage: f32,
    pub armor: f32,
    pub fuel_value: f32,
}

/// Synthesize a unique item from `seed`, `tier`, and a material's `MatterProps`.
pub fn synthesize_item(
    seed: u64,
    tier: u32,
    material_name: &str,
    matter: MatterProps,
) -> SynthesizedItem {
    let form = ItemForm::ALL[salted_index(seed, 1, ItemForm::ALL.len() as u64) as usize];
    let t = tier.max(1) as f32;
    let damage = match form {
        ItemForm::Blade | ItemForm::Barrel | ItemForm::Core => {
            (12.0 + t * 7.0) * (1.0 + matter.conductivity * 0.4)
        }
        ItemForm::Vial => (8.0 + t * 5.0) * (1.0 + matter.toxicity + matter.flammability * 0.5),
        _ => 4.0 + t * 2.0,
    };
    let armor = match form {
        ItemForm::Frame | ItemForm::Garment => (6.0 + t * 4.5) * (1.5 - matter.flammability * 0.5),
        _ => 0.0,
    };
    let fuel_value = if matter.flammability >= 0.3 {
        matter.flammability * 100.0 * t
    } else {
        0.0
    };
    let rule_count = if tier >= 3 { 2 } else { usize::from(tier >= 2) };
    SynthesizedItem {
        name: format!("{material_name} {form:?} T{tier}"),
        material_name: material_name.to_string(),
        form,
        tier,
        matter,
        rules: RuleGraph::generate(seed ^ 0x17E3, rule_count),
        damage,
        armor,
        fuel_value,
    }
}

// ---------------------------------------------------------------------------
// Gen World 2: Generative Enterprises, Goods & Supply-Chain DAGs
// ---------------------------------------------------------------------------

/// Parameters for [`generate_supply_network`].
#[derive(Clone, Copy, Debug)]
pub struct SupplyNetworkSpec<'a> {
    pub seed: u64,
    pub owner_faction: &'a str,
    pub society: &'a str,
    pub species: &'a str,
    pub raw_resources: &'a [&'a str],
    pub tech_tier: u32,
    pub is_alien: bool,
}

/// Generate a multi-tier supply-chain DAG (extractors -> refiners -> consumer
/// workshops) plus matching `RobTarget`s straight into `econ`.
pub fn generate_supply_network(econ: &mut EconomyWorld, spec: SupplyNetworkSpec<'_>) -> Vec<u64> {
    let SupplyNetworkSpec {
        seed,
        owner_faction,
        society,
        species,
        raw_resources,
        tech_tier,
        is_alien,
    } = spec;
    const PREFIXES: [&str; 6] = ["Apex", "Valley", "Strata", "Orbit", "Cinder", "Prime"];
    const SUFFIXES: [&str; 6] = ["Foundry", "Works", "Synth", "Exchange", "Guild", "Co"];
    let mut created = Vec::new();
    let raws: Vec<&str> = if raw_resources.is_empty() {
        vec!["scrap", "grain", "crystal"]
    } else {
        raw_resources.to_vec()
    };

    for (i, raw) in raws.iter().enumerate() {
        let s = seed ^ ((i as u64 + 1) * 0x9E37_79B9);
        let pre = PREFIXES[salted_index(s, 1, PREFIXES.len() as u64) as usize];
        let suf = SUFFIXES[salted_index(s, 2, SUFFIXES.len() as u64) as usize];
        let refined = format!("refined_{raw}");
        let product = format!("{pre}_{raw}_goods").to_lowercase();
        let mut stock = BTreeMap::new();
        stock.insert((*raw).to_string(), 12 + tech_tier * 4);
        stock.insert(refined.clone(), 4);
        let ent_id = econ.add_enterprise(Enterprise {
            id: 0,
            name: format!("{pre} {raw} {suf}"),
            owner_faction: owner_faction.to_string(),
            is_alien,
            recipes: vec![
                ChainRecipe {
                    name: format!("refine {raw}"),
                    inputs: vec![((*raw).to_string(), 2)],
                    output: (refined.clone(), 2),
                },
                ChainRecipe {
                    name: format!("craft {product}"),
                    inputs: vec![(refined.clone(), 1)],
                    output: (product.clone(), 2),
                },
            ],
            stockpile: stock,
            treasury: 180 + tech_tier * 90,
            workers: vec![NpcWorker {
                id: 1,
                name: format!("{species}_worker_{i}"),
                role: JobRole::Crafter,
                wage_per_day: 12 + tech_tier * 4,
                savings: 30,
                unrest: 0.0,
                wants_good: product.clone(),
            }],
            ad_spend_per_day: if is_alien { 20 + tech_tier * 8 } else { 0 },
            unit_price: 10 + tech_tier * 5,
            active: true,
            share_price: 10.0 + tech_tier as f32 * 4.0,
            shares_held: BTreeMap::new(),
            level: 1,
        });
        created.push(ent_id);
        let target_id = econ.rob_targets.len() as u64 + 1;
        econ.rob_targets.push(RobTarget {
            id: target_id,
            name: format!("{pre} {raw} Vault"),
            kind: if is_alien {
                RobKind::AlienTerminal
            } else {
                RobKind::ShopRegister
            },
            society: society.to_string(),
            owner_faction: Some(owner_faction.to_string()),
            victim_species: species.to_string(),
            lock_level: (1 + tech_tier / 2).min(3),
            credits: 150 + tech_tier * 120,
            alarmed: tech_tier >= 2 || is_alien,
        });
    }
    created
}

// ---------------------------------------------------------------------------
// Gen World 3: Generative Buildings, Interiors & Heist Sites
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SitePurpose {
    Shop,
    Bank,
    Courthouse,
    PoliceStation,
    Apartment,
    Factory,
    BroadcastHub,
    Vault,
}

impl SitePurpose {
    pub const ALL: [SitePurpose; 8] = [
        SitePurpose::Shop,
        SitePurpose::Bank,
        SitePurpose::Courthouse,
        SitePurpose::PoliceStation,
        SitePurpose::Apartment,
        SitePurpose::Factory,
        SitePurpose::BroadcastHub,
        SitePurpose::Vault,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntryRoute {
    FrontDoor,
    RoofSkylight,
    BasementTunnel,
    VentShaft,
    PowerJunction,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeistSite {
    pub name: String,
    pub purpose: SitePurpose,
    pub tier: u32,
    pub lock_level: u32,
    pub entries: Vec<EntryRoute>,
    pub has_cameras: bool,
    pub rob_target: RobTarget,
}

impl HeistSite {
    /// Cut/jam site cameras (eliminates automatic camera alarm on the vault).
    pub fn disable_cameras(&mut self) {
        self.has_cameras = false;
        self.rob_target.alarmed = false;
    }

    /// Use an alternate entry route (`RoofSkylight`, `BasementTunnel`, `VentShaft`,
    /// `PowerJunction`) to bypass security and reduce effective lock difficulty.
    pub fn bypass_entry(&mut self, route: EntryRoute) -> bool {
        if !self.entries.contains(&route) || route == EntryRoute::FrontDoor {
            return false;
        }
        self.lock_level = self.lock_level.saturating_sub(1);
        self.rob_target.lock_level = self.rob_target.lock_level.saturating_sub(1);
        if route == EntryRoute::PowerJunction {
            self.disable_cameras();
        }
        true
    }
}

/// Generative cultural profile per society (taboos, hospitality, corruption tolerance).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CultureProfile {
    pub species: String,
    pub hospitality: f32,
    pub corruption_tolerance: f32,
    pub revered_good: String,
    pub primary_taboo: LawKind,
}

impl CultureProfile {
    pub fn generate(seed: u64, species: &str) -> Self {
        const REVERED: [&str; 6] = [
            "water",
            "broadcast crystal",
            "bread",
            "fuel",
            "relic",
            "medicine",
        ];
        const TABOOS: [LawKind; 4] = [
            LawKind::LifeSacred,
            LawKind::NoTheft,
            LawKind::NoWallBreach,
            LawKind::NoContraband,
        ];
        Self {
            species: species.to_string(),
            hospitality: 0.2 + (salted_index(seed, 1, 75) as f32) / 100.0,
            corruption_tolerance: 0.1 + (salted_index(seed, 2, 80) as f32) / 100.0,
            revered_good: REVERED[salted_index(seed, 3, REVERED.len() as u64) as usize].to_string(),
            primary_taboo: TABOOS[salted_index(seed, 4, TABOOS.len() as u64) as usize],
        }
    }
}

/// Compositionally generate a building/heist site with alternate entry routes.
pub fn generate_heist_site(
    seed: u64,
    society: &str,
    owner: &str,
    species: &str,
    tier: u32,
) -> HeistSite {
    let purpose = SitePurpose::ALL[salted_index(seed, 1, SitePurpose::ALL.len() as u64) as usize];
    let mut entries = vec![EntryRoute::FrontDoor];
    let alt_pool = [
        EntryRoute::RoofSkylight,
        EntryRoute::BasementTunnel,
        EntryRoute::VentShaft,
        EntryRoute::PowerJunction,
    ];
    let alt1 = alt_pool[salted_index(seed, 2, alt_pool.len() as u64) as usize];
    let alt2 = alt_pool[salted_index(seed, 3, alt_pool.len() as u64) as usize];
    entries.push(alt1);
    if alt2 != alt1 {
        entries.push(alt2);
    }
    let lock_level = match purpose {
        SitePurpose::Bank | SitePurpose::Vault | SitePurpose::BroadcastHub => (2 + tier / 2).min(4),
        SitePurpose::PoliceStation | SitePurpose::Courthouse => 2,
        _ => 1 + u32::from(tier >= 3),
    };
    let kind = match purpose {
        SitePurpose::Bank | SitePurpose::Vault => RobKind::BunkerVault,
        SitePurpose::BroadcastHub => RobKind::AlienTerminal,
        SitePurpose::Shop => RobKind::ShopRegister,
        _ => RobKind::Atm,
    };
    let name = format!("{society} {purpose:?} #{}", salted_index(seed, 4, 99) + 1);
    HeistSite {
        name: name.clone(),
        purpose,
        tier,
        lock_level,
        entries,
        has_cameras: tier >= 2 || matches!(purpose, SitePurpose::Bank | SitePurpose::BroadcastHub),
        rob_target: RobTarget {
            id: salted_index(seed, 5, 100_000) + 1,
            name: format!("{name} Safe"),
            kind,
            society: society.to_string(),
            owner_faction: Some(owner.to_string()),
            victim_species: species.to_string(),
            lock_level,
            credits: 120 + tier * 180 + lock_level * 90,
            alarmed: lock_level >= 2,
        },
    }
}

// ---------------------------------------------------------------------------
// Gen World 4: Generative Governments, Cultures & Law Codes
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegimeKind {
    Republic,
    CorporateOligarchy,
    MilitaryJunta,
    GuildCouncil,
    Commune,
    Theocracy,
}

impl RegimeKind {
    pub const ALL: [RegimeKind; 6] = [
        RegimeKind::Republic,
        RegimeKind::CorporateOligarchy,
        RegimeKind::MilitaryJunta,
        RegimeKind::GuildCouncil,
        RegimeKind::Commune,
        RegimeKind::Theocracy,
    ];
}

/// Generate a distinct society `Government` (regime, `LawCode`, `ProtectedClass`,
/// `EnforcerKind`, taxes, and funding) from `seed` and `species`.
pub fn generate_government(
    seed: u64,
    society: &str,
    ruler: &str,
    species: &str,
    is_alien: bool,
) -> (RegimeKind, Government) {
    let regime = RegimeKind::ALL[salted_index(seed, 1, RegimeKind::ALL.len() as u64) as usize];
    let mut gov = if is_alien {
        Government::alien_default(society, ruler)
    } else {
        Government::town_default(society, ruler)
    };
    let (enforcer, protects, funding, tax) = match regime {
        RegimeKind::Republic => (
            EnforcerKind::TownPolice,
            ProtectedClass::AllSapients,
            1.0,
            0.12,
        ),
        RegimeKind::CorporateOligarchy => (
            EnforcerKind::DefenseDrones,
            ProtectedClass::CitizensOnly,
            1.5,
            0.20,
        ),
        RegimeKind::MilitaryJunta => (
            EnforcerKind::BunkerGarrison,
            ProtectedClass::Species(species.to_string()),
            1.7,
            0.25,
        ),
        RegimeKind::GuildCouncil => (
            EnforcerKind::BountyHunters,
            ProtectedClass::CitizensOnly,
            1.1,
            0.15,
        ),
        RegimeKind::Commune => (
            EnforcerKind::MobJustice,
            ProtectedClass::AllSapients,
            0.7,
            0.05,
        ),
        RegimeKind::Theocracy => (
            EnforcerKind::AlienSecurity,
            ProtectedClass::Species(species.to_string()),
            1.4,
            0.18,
        ),
    };
    gov.enforcer_funding = funding;
    gov.tax_rate = tax;
    gov.laws = vec![
        LawEntry {
            law: LawKind::LifeSacred,
            protects: protects.clone(),
            bounty: if is_alien { 4500 } else { 1100 },
            enforcer,
        },
        LawEntry {
            law: LawKind::NoTheft,
            protects,
            bounty: 180,
            enforcer,
        },
    ];
    if matches!(
        regime,
        RegimeKind::CorporateOligarchy | RegimeKind::GuildCouncil
    ) {
        gov.laws.push(LawEntry {
            law: LawKind::PayRent,
            protects: ProtectedClass::AllSapients,
            bounty: 90,
            enforcer,
        });
    }
    if matches!(regime, RegimeKind::MilitaryJunta | RegimeKind::Theocracy) {
        gov.laws.push(LawEntry {
            law: LawKind::NoContraband,
            protects: ProtectedClass::AllSapients,
            bounty: 350,
            enforcer,
        });
    }
    (regime, gov)
}

// ---------------------------------------------------------------------------
// Gen World 5: Living MUD Missions / Quests from Live World Imbalances
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldMission {
    pub title: String,
    pub issuer: String,
    pub reward_credits: u32,
    pub reason: String,
}

/// Synthesize organic chores, supply runs, bounties, and heist tips directly
/// from live `FactionWorld` and `EconomyWorld` state (ZERO scripted quests).
pub fn generate_missions_from_world(
    factions: &FactionWorld,
    econ: &EconomyWorld,
) -> Vec<WorldMission> {
    let mut out = Vec::new();
    // 1. Starving/low-readiness factions post urgent supply runs.
    for f in factions.factions.values() {
        if f.alive && f.readiness < 0.75 {
            out.push(WorldMission {
                title: format!("Supply {} garrison", f.name),
                issuer: f.name.clone(),
                reward_credits: 220,
                reason: format!("readiness dropped to {:.0}%", f.readiness * 100.0),
            });
        }
    }
    // 2. Active bounties generate hunter contracts.
    for c in factions.crimes.iter().take(4) {
        out.push(WorldMission {
            title: format!("Bounty on {} ({:?})", c.offender, c.law),
            issuer: c.society.clone(),
            reward_credits: c.bounty_credits,
            reason: format!("wanted in {} for {:?}", c.society, c.law),
        });
    }
    // 3. Rich rob targets generate underground heist tips.
    for t in econ.rob_targets.iter().filter(|t| t.credits >= 250).take(3) {
        out.push(WorldMission {
            title: format!("Crack {}", t.name),
            issuer: "Underground Tip".to_string(),
            reward_credits: t.credits,
            reason: format!("lock L{}, {} cr inside", t.lock_level, t.credits),
        });
    }
    out
}

// ---------------------------------------------------------------------------
// Gen World 6: Infinite Post-Episode-1 Realities & Episodes
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GlobalMutator {
    HighConductivity,
    LowOxygen,
    ThermalSurge,
    ToxicFog,
    SignalStatic,
    CalmDeception,
}

impl GlobalMutator {
    pub const ALL: [GlobalMutator; 6] = [
        GlobalMutator::HighConductivity,
        GlobalMutator::LowOxygen,
        GlobalMutator::ThermalSurge,
        GlobalMutator::ToxicFog,
        GlobalMutator::SignalStatic,
        GlobalMutator::CalmDeception,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SocialCrisis {
    ResourceShortage,
    PriceWar,
    CoupAttempt,
    PoacherWave,
    ChaosBreach,
    LawCollapse,
}

impl SocialCrisis {
    pub const ALL: [SocialCrisis; 6] = [
        SocialCrisis::ResourceShortage,
        SocialCrisis::PriceWar,
        SocialCrisis::CoupAttempt,
        SocialCrisis::PoacherWave,
        SocialCrisis::ChaosBreach,
        SocialCrisis::LawCollapse,
    ];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeneratedReality {
    pub title: String,
    pub mutator: GlobalMutator,
    pub crisis: SocialCrisis,
    pub mirror_habit: String,
    pub ambient_matter: MatterProps,
}

/// Synthesize a unique post-Episode-1 reality from `seed`, `shift`, and `MindProfile`.
pub fn synthesize_reality(seed: u64, shift: u32, mind: &MindProfile) -> GeneratedReality {
    let s = seed ^ (u64::from(shift).wrapping_mul(0x517C_C1B7));
    let mutator = GlobalMutator::ALL[salted_index(s, 1, GlobalMutator::ALL.len() as u64) as usize];
    let crisis = SocialCrisis::ALL[salted_index(s, 2, SocialCrisis::ALL.len() as u64) as usize];
    let mut ambient = MatterProps::default();
    match mutator {
        GlobalMutator::HighConductivity => ambient.conductivity = 0.9,
        GlobalMutator::LowOxygen => ambient.oxygen = 0.45,
        GlobalMutator::ThermalSurge => ambient.temperature_c = 65.0,
        GlobalMutator::ToxicFog => ambient.toxicity = 0.4,
        GlobalMutator::SignalStatic => ambient.signal_emission = 0.0,
        GlobalMutator::CalmDeception => {}
    }
    let habit = mind.dominant_habit().to_string();
    GeneratedReality {
        title: format!("{mutator:?} / {crisis:?} (Echo: {habit})"),
        mutator,
        crisis,
        mirror_habit: habit,
        ambient_matter: ambient,
    }
}

// ---------------------------------------------------------------------------
// Gen World 7: Generative Wildlife, Flora & Food Webs
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EcoNiche {
    Producer,
    Grazer,
    PackPredator,
    Scavenger,
    Parasite,
}

impl EcoNiche {
    pub const ALL: [EcoNiche; 5] = [
        EcoNiche::Producer,
        EcoNiche::Grazer,
        EcoNiche::PackPredator,
        EcoNiche::Scavenger,
        EcoNiche::Parasite,
    ];
}

/// Synthesize a complete food web of real `ActorDef` species for any biome or
/// alien world from `EcoNiche x MatterProps x Mutations x RuleGraph`.
pub fn synthesize_ecosystem(seed: u64, biome_tag: &str, heat: f32) -> Vec<(EcoNiche, ActorDef)> {
    const ROOTS: [&str; 6] = ["Ash", "Spore", "Glass", "Static", "Mire", "Rift"];
    let mut web = Vec::with_capacity(EcoNiche::ALL.len());
    for (i, &niche) in EcoNiche::ALL.iter().enumerate() {
        let s = seed ^ ((i as u64 + 1) * 0xA24B_AED4);
        let root = ROOTS[salted_index(s, 1, ROOTS.len() as u64) as usize];
        let (sentience, behaviour, hp) = match niche {
            EcoNiche::Producer | EcoNiche::Grazer => {
                (Sentience::Beast, Behaviour::Guard, 45.0 + heat * 30.0)
            }
            EcoNiche::Scavenger => (Sentience::Beast, Behaviour::Hunter, 55.0 + heat * 40.0),
            EcoNiche::PackPredator | EcoNiche::Parasite => {
                (Sentience::Apex, Behaviour::Hunter, 85.0 + heat * 90.0)
            }
        };
        let m = Mutation::ALL[salted_index(s, 2, Mutation::ALL.len() as u64) as usize];
        let def = ActorDef {
            name: format!("{root} {biome_tag} {niche:?}"),
            species: format!("{root}_{niche:?}").to_lowercase(),
            skin_colour: Some([
                0.2 + (salted_index(s, 3, 70) as f32) / 100.0,
                0.2 + (salted_index(s, 4, 70) as f32) / 100.0,
                0.2 + (salted_index(s, 5, 70) as f32) / 100.0,
            ]),
            sentience,
            intelligence: if sentience == Sentience::Apex {
                0.45
            } else {
                0.15
            },
            faction: None,
            behaviour,
            max_health: hp,
            protection: Protection::default(),
            weapon: None,
            weapon_layers: Vec::new(),
            sight: 22.0 + heat * 10.0,
            reach: 1.6,
            carries: Vec::new(),
            mutations: if heat >= 0.4 { vec![m] } else { Vec::new() },
            rarity: if heat >= 0.8 && niche == EcoNiche::PackPredator {
                Rarity::Unique
            } else {
                Rarity::Normal
            },
            creature_goal: None,
            rules: RuleGraph::generate(s ^ 0xEC0, usize::from(heat >= 0.5)),
            lineage: Lineage::default(),
        };
        web.push((niche, def));
    }
    web
}

// ---------------------------------------------------------------------------
// Fog 1: Per-Faction Epistemic KnowledgeLedger & Rumor Network (Changes 1..20)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RumorKind {
    Shortage,
    Crime,
    HeistWeakPoint,
    StormTell,
    ChaosSighting,
    AlienSignal,
}

/// One piece of imperfect, travelling intel in the living MUD rumor network.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rumor {
    pub id: u64,
    pub kind: RumorKind,
    pub subject: String,
    pub source_faction: String,
    pub reliability: f32,
    pub day_heard: u32,
    pub text: String,
}

/// Decentralized rumor board where intel spreads between allied/trading factions.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RumorBoard {
    pub next_id: u64,
    pub rumors: Vec<Rumor>,
}

impl RumorBoard {
    pub fn post(
        &mut self,
        kind: RumorKind,
        subject: &str,
        source: &str,
        reliability: f32,
        day: u32,
        text: impl Into<String>,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.rumors.push(Rumor {
            id,
            kind,
            subject: subject.to_string(),
            source_faction: source.to_string(),
            reliability: reliability.clamp(0.1, 1.0),
            day_heard: day,
            text: text.into(),
        });
        id
    }

    /// Spread a rumor to `listener`, degrading reliability slightly with each hop.
    pub fn spread(&mut self, rumor_id: u64, listener: &str, day: u32) -> Option<u64> {
        let orig = self.rumors.iter().find(|r| r.id == rumor_id)?.clone();
        if orig.reliability <= 0.2 {
            return None;
        }
        Some(self.post(
            orig.kind,
            &orig.subject,
            listener,
            (orig.reliability - 0.15).max(0.1),
            day,
            orig.text,
        ))
    }
}

/// What ONE faction has actually discovered through exploration, spying,
/// signal interception, survival, or research (symmetric for player, rivals,
/// and aliens - zero omniscient UI).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactionKnowledge {
    pub known_storms: BTreeSet<u64>,
    pub known_societies: BTreeSet<String>,
    pub known_chaos_ids: BTreeSet<u64>,
    pub known_heist_sites: BTreeSet<u64>,
    pub known_species: BTreeSet<String>,
    pub known_businesses: BTreeSet<u64>,
    pub known_tunnels: BTreeSet<String>,
    pub knows_alien_show: bool,
}

/// Universe-wide symmetric fog-of-war ledger keyed by faction name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeLedger {
    pub by_faction: BTreeMap<String, FactionKnowledge>,
}

impl KnowledgeLedger {
    pub fn of_mut(&mut self, faction: &str) -> &mut FactionKnowledge {
        self.by_faction.entry(faction.to_string()).or_default()
    }

    pub fn of(&self, faction: &str) -> Option<&FactionKnowledge> {
        self.by_faction.get(faction)
    }

    pub fn discover_storm(&mut self, faction: &str, sig: u64) {
        self.of_mut(faction).known_storms.insert(sig);
    }

    pub fn discover_species(&mut self, faction: &str, species: &str) {
        self.of_mut(faction)
            .known_species
            .insert(species.to_string());
    }

    pub fn discover_business(&mut self, faction: &str, ent_id: u64) {
        self.of_mut(faction).known_businesses.insert(ent_id);
    }

    pub fn discover_tunnel(&mut self, faction: &str, label: &str) {
        self.of_mut(faction).known_tunnels.insert(label.to_string());
    }

    pub fn discover_society(&mut self, faction: &str, society: &str) {
        self.of_mut(faction)
            .known_societies
            .insert(society.to_string());
    }

    pub fn discover_chaos(&mut self, faction: &str, chaos_id: u64) {
        self.of_mut(faction).known_chaos_ids.insert(chaos_id);
    }

    pub fn discover_heist_site(&mut self, faction: &str, site_id: u64) {
        self.of_mut(faction).known_heist_sites.insert(site_id);
    }

    pub fn discover_alien_show(&mut self, faction: &str) {
        self.of_mut(faction).knows_alien_show = true;
    }

    /// Allied factions share all discovered intelligence symmetrically.
    pub fn share_knowledge(&mut self, from: &str, to: &str) {
        let Some(src) = self.by_faction.get(from).cloned() else {
            return;
        };
        let dst = self.of_mut(to);
        dst.known_storms.extend(src.known_storms);
        dst.known_societies.extend(src.known_societies);
        dst.known_chaos_ids.extend(src.known_chaos_ids);
        dst.known_heist_sites.extend(src.known_heist_sites);
        dst.known_species.extend(src.known_species);
        dst.known_businesses.extend(src.known_businesses);
        dst.known_tunnels.extend(src.known_tunnels);
        dst.knows_alien_show |= src.knows_alien_show;
    }

    pub fn knows_society(&self, faction: &str, society: &str) -> bool {
        self.of(faction)
            .is_some_and(|k| k.known_societies.contains(society))
    }

    pub fn knows_chaos(&self, faction: &str, chaos_id: u64) -> bool {
        self.of(faction)
            .is_some_and(|k| k.known_chaos_ids.contains(&chaos_id))
    }

    pub fn knows_alien_show(&self, faction: &str) -> bool {
        self.of(faction).is_some_and(|k| k.knows_alien_show)
    }

    /// Return a society's `Government` ONLY if `faction` has discovered it.
    pub fn visible_government<'a>(
        &self,
        faction: &str,
        gov: &'a Government,
    ) -> Option<&'a Government> {
        self.knows_society(faction, &gov.society).then_some(gov)
    }

    /// Return only the `ChaosPhenomenon` entries that `faction` has witnessed/researched.
    pub fn visible_chaos<'a>(
        &self,
        faction: &str,
        all: &'a [crate::chaos::ChaosPhenomenon],
    ) -> Vec<&'a crate::chaos::ChaosPhenomenon> {
        all.iter()
            .filter(|p| self.knows_chaos(faction, p.id))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::faction::FactionState;

    #[test]
    fn gen_world_synthesizes_all_seven_pillars_without_hardcoded_shortlists() {
        // 1. Materials & Items
        let item = synthesize_item(42, 3, "Vakkex Crystal", MatterProps::crystal());
        assert!(item.damage > 0.0 && item.rules.rules.len() == 2);

        // 2. Supply-chain DAGs & RobTargets
        let mut econ = EconomyWorld::default();
        let ents = generate_supply_network(
            &mut econ,
            SupplyNetworkSpec {
                seed: 99,
                owner_faction: "bunker_east",
                society: "town",
                species: "human",
                raw_resources: &["sulfur", "grain"],
                tech_tier: 2,
                is_alien: false,
            },
        );
        assert_eq!(ents.len(), 2);
        assert_eq!(econ.rob_targets.len(), 2);

        // 3. Heist sites with alternate entries
        let site = generate_heist_site(77, "town", "settlers", "human", 3);
        assert!(site.entries.len() >= 2 && site.rob_target.credits > 0);

        // 4. Generative Governments & Regimes
        let (reg1, gov1) = generate_government(11, "town_a", "settlers", "human", false);
        let (reg2, gov2) = generate_government(22, "spire_b", "vakkex", "vakkex", true);
        assert!(!gov1.laws.is_empty() && !gov2.laws.is_empty());
        assert!(reg1 != reg2 || gov1.tax_rate != gov2.tax_rate);

        // 5. Living MUD missions from world imbalances
        let mut fw = FactionWorld::default();
        let mut starved = FactionState::new("bunker_east", false, false);
        starved.readiness = 0.4;
        fw.add_faction(starved);
        fw.report_crime("town", "raiders", LawKind::NoTheft);
        let missions = generate_missions_from_world(&fw, &econ);
        assert!(
            missions.len() >= 3,
            "synthesizes supply, bounty, and heist missions from live state"
        );

        // 6. Infinite post-Episode-1 realities
        let mind = MindProfile::default();
        let r1 = synthesize_reality(55, 1, &mind);
        let r2 = synthesize_reality(55, 2, &mind);
        assert_ne!(r1.title, r2.title);

        // 7. Ecosystem food web
        let eco = synthesize_ecosystem(88, "wasteland", 0.85);
        assert_eq!(eco.len(), 5);
        assert!(eco.iter().any(|(_, d)| !d.rules.rules.is_empty()));

        // Fog 1: symmetric per-faction epistemic fog of war
        let mut ledger = KnowledgeLedger::default();
        assert!(!ledger.knows_alien_show("player"));
        assert!(!ledger.knows_chaos("player", 42));
        assert!(!ledger.knows_society("player", "alien_network"));
        ledger.discover_society("player", "town");
        ledger.discover_chaos("player", 42);
        assert!(ledger.knows_society("player", "town"));
        assert!(
            !ledger.knows_society("bunker_east", "town"),
            "each faction tracks its own discoveries"
        );
        assert!(ledger.knows_chaos("player", 42));
        ledger.discover_alien_show("bunker_east");
        assert!(ledger.knows_alien_show("bunker_east") && !ledger.knows_alien_show("player"));
    }
}
