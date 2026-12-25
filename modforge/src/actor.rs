//! Actors as data, and the AI that drives one. An `ActorDef` says what
//! kind of person this is: health, protection, what they hold, which
//! faction, and how they behave. The consumer's one spawn path reads
//! a def and builds the actor with exactly the parts the player has
//! (inventory, hotbar, equipment, survival, health, protection, an
//! action queue). `decide` is the AI: given what the actor can see
//! this tick, it returns the actions to push. An NPC and the player
//! are then the same thing with a different hand on the queue.

use crate::chemistry::MatterProps;
use crate::combat::{Health, Protection};
use crate::rules::{Rule, RuleGraph};
use crate::structure::Rgb;

/// How far from home an actor ranges when left alone (the brain's
/// wander and leash radius): a guard holds its post, a hunter roams.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum Behaviour {
    /// Stays within a few metres of its post; turns and fights what
    /// comes, never chases. With speed zero this is the turret.
    Guard,
    /// Ranges tens of metres from home and chases what it sees.
    Hunter,
}

impl Behaviour {
    /// How far from home this kind wanders.
    pub fn home_radius(self) -> f32 {
        match self {
            Behaviour::Guard => 5.0,
            Behaviour::Hunter => 40.0,
        }
    }
}

/// Sentience tier of any living actor (todo Creatures 1): cows, wildlife,
/// boss creatures, humans, and aliens all share one DRY ActorDef and Needs loop,
/// differentiated only by appearance, starting point, sentience, and intelligence.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum Sentience {
    /// Prey and livestock (cows, deer): eat, drink, sleep, herd, flee danger.
    Beast,
    /// Predators and boss creatures (wolves, apex monsters): hunt, guard lairs,
    /// coordinate packs, and at high intelligence open doors or hoard loot.
    Apex,
    /// Full sapient beings (humans, aliens, uplifted species): craft, build,
    /// hold jobs, trade, research, vote, and wage war.
    #[default]
    Sapient,
}

/// Individual moral/behavioral inclination rolled per actor (human OR alien):
/// no species or faction is a monolith - every society has law-abiding citizens,
/// petty thieves, poachers, smugglers, vigilantes, and opportunists.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Disposition {
    #[default]
    LawAbiding,
    Thief,
    Poacher,
    Smuggler,
    Vigilante,
    Opportunist,
}

impl Disposition {
    /// Deterministically roll an actor's disposition from their `ActorId`, world
    /// `seed`, and `Personality` axes (same DRY rule for humans and aliens).
    pub fn roll(id: ActorId, seed: u64, p: &Personality) -> Self {
        let s = seed ^ id.0.wrapping_mul(0x517C_C1B7_2722_0A95);
        let roll = crate::roll::salted_index(s, 41, 100);
        let fierce = p.get(Axis::Ferocity);
        let brave = p.get(Axis::Courage);
        if fierce > 0.6 && roll < 35 {
            Self::Poacher
        } else if brave > 0.6 && roll < 25 {
            Self::Vigilante
        } else if roll < 55 {
            Self::LawAbiding
        } else if roll < 70 {
            Self::Opportunist
        } else if roll < 85 {
            Self::Thief
        } else {
            Self::Smuggler
        }
    }
}

/// Guild-2-style family/faction dynasty tracking living heirs, prestige,
/// shared treasury, and blood feuds across permadeath succession (Permadeath 1
/// + Guild 1: shared DRY by player, rival bunkers, and alien elite houses).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Dynasty {
    pub name: String,
    pub members: Vec<ActorId>,
    pub head: Option<ActorId>,
    pub prestige: f32,
    pub treasury: u32,
    pub blood_feuds: Vec<String>,
}

impl Dynasty {
    pub fn new(name: impl Into<String>, founder: ActorId) -> Self {
        Self {
            name: name.into(),
            members: vec![founder],
            head: Some(founder),
            prestige: 10.0,
            treasury: 100,
            blood_feuds: Vec::new(),
        }
    }

    pub fn add_member(&mut self, id: ActorId) {
        if !self.members.contains(&id) {
            self.members.push(id);
            if self.head.is_none() {
                self.head = Some(id);
            }
        }
    }

    /// Record permanent death of `id`, automatically promoting the next living
    /// heir as dynasty head. Returns `None` only when the last member dies (Game Over).
    pub fn record_permadeath(&mut self, id: ActorId) -> Option<ActorId> {
        self.members.retain(|&m| m != id);
        if self.head == Some(id) {
            self.head = self.members.first().copied();
        }
        self.head
    }

    pub fn declare_feud(&mut self, rival: impl Into<String>) {
        let r = rival.into();
        if !self.blood_feuds.contains(&r) {
            self.blood_feuds.push(r);
        }
    }

    pub fn is_extinct(&self) -> bool {
        self.members.is_empty()
    }
}

/// Emergent role derived directly from live simulation entities (ZERO hardcoded
/// profession enums or cast shortlists. Dwarf Fortress / Guild 2 principle):
/// a baker exists because an `Enterprise` produces bread; a judge exists because
/// a `Government` has a `Judge` office; a poacher exists because a `LawCode`
/// leaves a species unprotected and an actor's `Disposition` exploits that gap.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum WorldRoleSource {
    EnterpriseWorker {
        enterprise_name: String,
        output_good: String,
        wage: u32,
    },
    GovernmentOfficial {
        society: String,
        office_title: String,
    },
    LawEnforcer {
        society: String,
        enforcer_label: String,
        funding: f32,
    },
    PropertyResident {
        property_name: String,
        is_owner: bool,
    },
    FreeAgent {
        disposition: Disposition,
    },
}

/// Sharp action-driving traits rolled per actor (2-3 non-contradictory traits, never beige
/// averaged sliders; `NPC-Individuality 1`). Identical rules for every citizen, rival, and alien.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum SharpTrait {
    EarlyRiser,
    NightOwl,
    Gossip,
    Hoarder,
    Protector,
    Daredevil,
    Perfectionist,
    Skeptic,
    Generous,
    Frugal,
    HotHeaded,
    CalmUnderFire,
}

impl SharpTrait {
    pub const ALL: [Self; 12] = [
        Self::EarlyRiser,
        Self::NightOwl,
        Self::Gossip,
        Self::Hoarder,
        Self::Protector,
        Self::Daredevil,
        Self::Perfectionist,
        Self::Skeptic,
        Self::Generous,
        Self::Frugal,
        Self::HotHeaded,
        Self::CalmUnderFire,
    ];

    pub const fn contradicts(self, other: Self) -> bool {
        matches!(
            (self, other),
            (Self::EarlyRiser, Self::NightOwl)
                | (Self::NightOwl, Self::EarlyRiser)
                | (Self::Generous, Self::Frugal)
                | (Self::Frugal, Self::Generous)
                | (Self::HotHeaded, Self::CalmUnderFire)
                | (Self::CalmUnderFire, Self::HotHeaded)
                | (Self::Hoarder, Self::Generous)
                | (Self::Generous, Self::Hoarder)
        )
    }
}

/// Action-driving crisis response shaping how an actor reacts to storms, fires, and raids (`NPC-Individuality 1`).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum CrisisReaction {
    #[default]
    FleeToShelter,
    SpreadGossip,
    StandAndFight,
    LootAndScavenge,
    HoardSupplies,
    HelpNeighbors,
}

/// Long-term personal ambition coloring an actor's routine and dialogue (`NPC-Individuality 1`).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Ambition {
    #[default]
    LiveQuietly,
    MasterCraft,
    OpenShop,
    KeepThePeace,
    MapTheTown,
    BuildFortress,
    CollectStories,
    GetRich,
}

/// Everyday carried prop differentiating actor silhouettes at 15m (`NPC-Individuality 1`).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum CarryProp {
    #[default]
    None,
    ToolPouch,
    MarketBasket,
    CoffeeThermos,
    SurveyClipboard,
    WrenchBelt,
    Lantern,
    Satchel,
}

/// Universal silhouette and lived-in wear spec derived for every actor (`NPC-Individuality 1`).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SilhouetteSpec {
    pub height_scale: f32,
    pub shoulder_scale: f32,
    pub posture_lean_rad: f32,
    pub headwear_tint: [f32; 3],
    pub wear_factor: f32,
    pub prop: CarryProp,
}

/// Complete universal individuality profile for any living actor (zero VIP tiers, zero heap allocs; `NPC-Individuality 1`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IndividualityProfile {
    pub traits: [SharpTrait; 3],
    pub trait_count: u8,
    pub quirk: &'static str,
    pub ambition: Ambition,
    pub crisis: CrisisReaction,
    pub silhouette: SilhouetteSpec,
}

impl IndividualityProfile {
    const QUIRKS: [&'static str; 10] = [
        "taps pocket watch twice before answering",
        "always checks the roofline for wind",
        "counts change out loud to the cent",
        "hums half a bar of morning radio",
        "keeps one bootlace knotted twice",
        "squints down Main Street before crossing",
        "pats tools at the belt when thinking",
        "remembers everyone's favorite coffee order",
        "folds receipts into neat squares",
        "tilts chin toward every distant siren",
    ];

    const HEADWEAR_TINTS: [[f32; 3]; 6] = [
        [0.82, 0.72, 0.52],
        [0.26, 0.34, 0.46],
        [0.64, 0.34, 0.24],
        [0.34, 0.48, 0.36],
        [0.44, 0.36, 0.30],
        [0.74, 0.62, 0.30],
    ];

    /// Deterministically derive a sharp, recognizable individuality profile for any actor.
    pub fn derive(id: ActorId, seed: u64, p: &Personality) -> Self {
        let mix = seed
            ^ id.0.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ ((p.get(Axis::Courage).to_bits() as u64) << 7);

        let trait_count: u8 = if (mix & 1) == 0 { 2 } else { 3 };
        let mut traits = [SharpTrait::EarlyRiser; 3];
        let mut filled = 0usize;
        let mut cursor = crate::roll::salted_index(mix, 71, SharpTrait::ALL.len() as u64) as usize;
        let mut guard = 0usize;
        while filled < usize::from(trait_count) && guard < 24 {
            let cand = SharpTrait::ALL[cursor % SharpTrait::ALL.len()];
            let conflict = traits[..filled]
                .iter()
                .any(|&existing| existing == cand || existing.contradicts(cand));
            if !conflict {
                traits[filled] = cand;
                filled += 1;
            }
            cursor = cursor.wrapping_add(3 + ((mix >> (guard % 24)) as usize & 3));
            guard += 1;
        }

        let quirk =
            Self::QUIRKS[crate::roll::salted_index(mix, 73, Self::QUIRKS.len() as u64) as usize];
        let ambition = match crate::roll::salted_index(mix, 79, 8) {
            0 => Ambition::MasterCraft,
            1 => Ambition::OpenShop,
            2 => Ambition::KeepThePeace,
            3 => Ambition::MapTheTown,
            4 => Ambition::BuildFortress,
            5 => Ambition::CollectStories,
            6 => Ambition::GetRich,
            _ => Ambition::LiveQuietly,
        };

        let active = &traits[..filled];
        let has = |t: SharpTrait| active.contains(&t);
        let crisis = if has(SharpTrait::Protector) {
            CrisisReaction::HelpNeighbors
        } else if has(SharpTrait::Gossip) {
            CrisisReaction::SpreadGossip
        } else if has(SharpTrait::Hoarder) {
            CrisisReaction::HoardSupplies
        } else if has(SharpTrait::HotHeaded)
            || has(SharpTrait::Daredevil)
            || p.get(Axis::Courage) > 0.72
        {
            CrisisReaction::StandAndFight
        } else if p.get(Axis::Ferocity) > 0.62 {
            CrisisReaction::LootAndScavenge
        } else {
            CrisisReaction::FleeToShelter
        };

        let h_u8 = ((mix >> 12) & 0xFF) as f32 / 255.0;
        let w_u8 = ((mix >> 20) & 0xFF) as f32 / 255.0;
        let lean_u8 = ((mix >> 28) & 0xFF) as f32 / 255.0;
        let wear_u8 = ((mix >> 36) & 0xFF) as f32 / 255.0;
        let prop = match crate::roll::salted_index(mix, 83, 8) {
            0 => CarryProp::ToolPouch,
            1 => CarryProp::MarketBasket,
            2 => CarryProp::CoffeeThermos,
            3 => CarryProp::SurveyClipboard,
            4 => CarryProp::WrenchBelt,
            5 => CarryProp::Lantern,
            6 => CarryProp::Satchel,
            _ => CarryProp::None,
        };
        let silhouette = SilhouetteSpec {
            height_scale: 0.90 + h_u8 * 0.20,
            shoulder_scale: 0.89 + w_u8 * 0.22,
            posture_lean_rad: (lean_u8 - 0.5) * 0.08,
            headwear_tint: Self::HEADWEAR_TINTS
                [crate::roll::salted_index(mix, 89, Self::HEADWEAR_TINTS.len() as u64) as usize],
            wear_factor: wear_u8 * 0.22,
            prop,
        };

        Self {
            traits,
            trait_count: filled as u8,
            quirk,
            ambition,
            crisis,
            silhouette,
        }
    }

    pub fn active_traits(&self) -> &[SharpTrait] {
        &self.traits[..usize::from(self.trait_count).min(3)]
    }

    pub fn has_trait(&self, t: SharpTrait) -> bool {
        self.active_traits().contains(&t)
    }
}

/// Canonical uniform palette and accessory flags for occupational/role NPCs
/// (police, firefighter, medic, baker/cafe, raider/criminal). Everyday citizens
/// return `None` and use the sunny Mediterranean civilian palette.
/// Bone-parented headwear silhouette category (`NPC-Individuality 1`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HeadwearStyle {
    #[default]
    None,
    PoliceCap,
    BakerToque,
    StrawHat,
    WorkCap,
    Beanie,
}

/// Bone-parented chest accessory category (`NPC-Individuality 1`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChestGearStyle {
    #[default]
    None,
    GoldBadge,
    MedicCross,
    Scarf,
}

/// Bone-parented waist accessory category (`NPC-Individuality 1`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WaistGearStyle {
    #[default]
    None,
    DutyBelt,
    Apron,
    ToolBelt,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoleWardrobe {
    pub shirt: [f32; 3],
    pub trousers: [f32; 3],
    pub boots: [f32; 3],
    pub has_police_cap: bool,
    pub has_badge: bool,
    pub has_duty_belt: bool,
    pub headwear: HeadwearStyle,
    pub chest_gear: ChestGearStyle,
    pub waist_gear: WaistGearStyle,
}

/// Resolve a canonical `RoleWardrobe` from an actor's def name and optional occupation.
pub fn role_wardrobe(def_name: &str, occupation: Option<&str>) -> Option<RoleWardrobe> {
    let d = def_name.to_ascii_lowercase();
    let occ = occupation.unwrap_or("").to_ascii_lowercase();
    if d == "police" || occ.contains("police") || occ.contains("sheriff") || occ.contains("officer")
    {
        return Some(RoleWardrobe {
            shirt: [0.15, 0.22, 0.38],
            trousers: [0.11, 0.16, 0.28],
            boots: [0.12, 0.12, 0.14],
            has_police_cap: true,
            has_badge: true,
            has_duty_belt: true,
            headwear: HeadwearStyle::PoliceCap,
            chest_gear: ChestGearStyle::GoldBadge,
            waist_gear: WaistGearStyle::DutyBelt,
        });
    }
    if d.contains("fire") || occ.contains("firefighter") || occ.contains("firehouse") {
        return Some(RoleWardrobe {
            shirt: [0.68, 0.16, 0.14],
            trousers: [0.14, 0.16, 0.22],
            boots: [0.14, 0.14, 0.15],
            has_police_cap: false,
            has_badge: true,
            has_duty_belt: true,
            headwear: HeadwearStyle::WorkCap,
            chest_gear: ChestGearStyle::GoldBadge,
            waist_gear: WaistGearStyle::DutyBelt,
        });
    }
    if d.contains("medic")
        || occ.contains("medic")
        || occ.contains("doctor")
        || occ.contains("clinic")
        || occ.contains("nurse")
    {
        return Some(RoleWardrobe {
            shirt: [0.92, 0.94, 0.96],
            trousers: [0.18, 0.48, 0.52],
            boots: [0.22, 0.24, 0.26],
            has_police_cap: false,
            has_badge: false,
            has_duty_belt: false,
            headwear: HeadwearStyle::None,
            chest_gear: ChestGearStyle::MedicCross,
            waist_gear: WaistGearStyle::None,
        });
    }
    if occ.contains("baker")
        || occ.contains("cafe")
        || occ.contains("barista")
        || occ.contains("chef")
    {
        return Some(RoleWardrobe {
            shirt: [0.94, 0.90, 0.80],
            trousers: [0.26, 0.28, 0.34],
            boots: [0.26, 0.20, 0.16],
            has_police_cap: false,
            has_badge: false,
            has_duty_belt: false,
            headwear: HeadwearStyle::BakerToque,
            chest_gear: ChestGearStyle::None,
            waist_gear: WaistGearStyle::Apron,
        });
    }
    if occ.contains("farmer") || occ.contains("garden") || occ.contains("rancher") {
        return Some(RoleWardrobe {
            shirt: [0.42, 0.50, 0.28],
            trousers: [0.22, 0.30, 0.44],
            boots: [0.30, 0.22, 0.14],
            has_police_cap: false,
            has_badge: false,
            has_duty_belt: false,
            headwear: HeadwearStyle::StrawHat,
            chest_gear: ChestGearStyle::None,
            waist_gear: WaistGearStyle::ToolBelt,
        });
    }
    if occ.contains("mechanic")
        || occ.contains("engineer")
        || occ.contains("hardware")
        || occ.contains("builder")
    {
        return Some(RoleWardrobe {
            shirt: [0.28, 0.38, 0.50],
            trousers: [0.20, 0.22, 0.25],
            boots: [0.18, 0.16, 0.14],
            has_police_cap: false,
            has_badge: false,
            has_duty_belt: false,
            headwear: HeadwearStyle::WorkCap,
            chest_gear: ChestGearStyle::None,
            waist_gear: WaistGearStyle::ToolBelt,
        });
    }
    if matches!(
        d.as_str(),
        "raider" | "criminal" | "holdout" | "besieger" | "lookout"
    ) {
        return Some(RoleWardrobe {
            shirt: [0.24, 0.22, 0.21],
            trousers: [0.18, 0.17, 0.18],
            boots: [0.16, 0.14, 0.13],
            has_police_cap: false,
            has_badge: false,
            has_duty_belt: true,
            headwear: HeadwearStyle::Beanie,
            chest_gear: ChestGearStyle::None,
            waist_gear: WaistGearStyle::DutyBelt,
        });
    }
    None
}

/// Deterministic casual silhouette accessories for everyday townsfolk without a role uniform
/// (`NPC-Individuality 1`), giving roughly 40% of civilians a distinct hat or scarf.
pub fn civilian_accessories(
    id: ActorId,
    seed: u64,
) -> (HeadwearStyle, ChestGearStyle, WaistGearStyle) {
    let mut h = id.0.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed.rotate_left(13);
    h ^= h >> 30;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 27;
    let bucket = (h % 100) as u32;
    let headwear = if bucket < 20 {
        HeadwearStyle::Beanie
    } else if bucket < 32 {
        HeadwearStyle::StrawHat
    } else {
        HeadwearStyle::None
    };
    let chest = if ((h >> 8) % 100) < 15 {
        ChestGearStyle::Scarf
    } else {
        ChestGearStyle::None
    };
    (headwear, chest, WaistGearStyle::None)
}

/// Capabilities gated purely by `Sentience` and `intelligence` (0.0..=1.0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capability {
    GrazeAndFlee,
    HuntAndTerritory,
    OpenDoors,
    UseToolsAndCraft,
    TradeAndJobs,
    BuildBunkers,
    ResearchTech,
    VoteAndMarkets,
}

fn default_intelligence() -> f32 {
    0.7
}

fn default_species() -> String {
    "human".to_string()
}

/// Diablo-2-style rarity tier applicable to ANY living actor (cow, wolf, raider,
/// alien drone, or emergent boss): more stacked traits = higher difficulty AND
/// higher rewards.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum Rarity {
    #[default]
    Normal,
    Champion,
    Unique,
    Apex,
}

impl Rarity {
    pub fn trait_count(self, icarus_heat: f32) -> usize {
        let extra = usize::from(icarus_heat >= 0.75);
        match self {
            Rarity::Normal => 0,
            Rarity::Champion => 1,
            Rarity::Unique => 2 + extra,
            Rarity::Apex => 3 + extra,
        }
    }

    pub fn hp_mult(self) -> f32 {
        match self {
            Rarity::Normal => 1.0,
            Rarity::Champion => 1.6,
            Rarity::Unique => 2.5,
            Rarity::Apex => 4.0,
        }
    }
}

/// Autonomous goal pursued by a Unique/Apex creature (never just standing idle).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CreatureGoal {
    GuardLair,
    HuntPrey,
    RaidStockpile,
    SeekPower,
    LeadPack,
    RoamTheWall,
}

impl CreatureGoal {
    pub const ALL: [CreatureGoal; 6] = [
        CreatureGoal::GuardLair,
        CreatureGoal::HuntPrey,
        CreatureGoal::RaidStockpile,
        CreatureGoal::SeekPower,
        CreatureGoal::LeadPack,
        CreatureGoal::RoamTheWall,
    ];
}

/// Compositional mutation/ability primitives rolled onto emergent creatures and
/// bosses (todo Creatures 2): none of these are scripted boss fights; they
/// interact with universal physics, power, doors, fire, and AI rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Mutation {
    FireAura,
    EmpPulse,
    Burrower,
    DoorBreaker,
    PackCaller,
    Regenerating,
    LootHoarder,
    RadioJammer,
    Venomous,
    ArmoredHide,
    ExtraFast,
    Teleporter,
    StormBorn,
}

impl Mutation {
    pub const ALL: [Mutation; 13] = [
        Mutation::FireAura,
        Mutation::EmpPulse,
        Mutation::Burrower,
        Mutation::DoorBreaker,
        Mutation::PackCaller,
        Mutation::Regenerating,
        Mutation::LootHoarder,
        Mutation::RadioJammer,
        Mutation::Venomous,
        Mutation::ArmoredHide,
        Mutation::ExtraFast,
        Mutation::Teleporter,
        Mutation::StormBorn,
    ];

    /// Difficulty weight of this trait (scales reward tier & rare drop odds).
    pub fn difficulty_rating(self) -> f32 {
        match self {
            Mutation::ExtraFast | Mutation::Venomous | Mutation::ArmoredHide => 1.0,
            Mutation::FireAura
            | Mutation::PackCaller
            | Mutation::Regenerating
            | Mutation::LootHoarder => 1.4,
            Mutation::EmpPulse
            | Mutation::Burrower
            | Mutation::DoorBreaker
            | Mutation::RadioJammer
            | Mutation::StormBorn => 1.8,
            Mutation::Teleporter => 2.0,
        }
    }
}

/// Organic history and evolution carried by any living actor across episodes
/// (Emergence 3): ordinary actors accumulate kills, storm survivals, scars,
/// stolen gear, and evolved `RuleGraph` rules, organically becoming named
/// threats through real simulation history.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Lineage {
    pub kills: u32,
    pub storm_exposures: u32,
    pub scars: Vec<String>,
    pub stolen_items: Vec<String>,
    pub evolved_rules: RuleGraph,
    #[serde(default = "MatterProps::flesh")]
    pub matter: MatterProps,
}

impl Lineage {
    /// Record a kill; every 3rd kill scars the actor and organically evolves a new rule.
    pub fn record_kill(&mut self, victim: &str, seed: u64) -> Option<Rule> {
        self.kills += 1;
        if self.kills.is_multiple_of(3) {
            self.scars.push(format!("slayer_of_{victim}"));
            let next = RuleGraph::generate(seed ^ (self.kills as u64 * 0x517C), 1)
                .rules
                .pop()?;
            self.evolved_rules.rules.push(next.clone());
            return Some(next);
        }
        None
    }

    /// Record surviving a storm; every 2nd exposure hardens conductivity/flammability and evolves a rule.
    pub fn record_storm_survival(&mut self, seed: u64) -> Option<Rule> {
        self.storm_exposures += 1;
        self.matter.flammability = (self.matter.flammability - 0.08).max(0.0);
        if self.storm_exposures.is_multiple_of(2) {
            self.scars
                .push(format!("storm_marked_{}", self.storm_exposures));
            let next = RuleGraph::generate(seed ^ (self.storm_exposures as u64 * 0x9E37), 1)
                .rules
                .pop()?;
            self.evolved_rules.rules.push(next.clone());
            return Some(next);
        }
        None
    }

    /// Record gear stolen from another faction or corpse.
    pub fn record_theft(&mut self, item: &str) {
        self.stolen_items.push(item.to_string());
    }

    /// True once real world history has elevated this actor into a legendary figure.
    pub fn is_legendary(&self) -> bool {
        self.kills >= 3 || self.storm_exposures >= 2 || !self.evolved_rules.rules.is_empty()
    }
}

/// Risk-and-reward summary derived from an actor's rarity and stacked traits.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TraitReward {
    pub difficulty_score: f32,
    pub loot_tier_bonus: u32,
    pub guaranteed_socketables: u32,
    pub x_tier_bonus_odds: f32,
}

/// One kind of actor, as data. Read from a game's content (topside's
/// content/actors.yaml), a def names only what it has: left out, it
/// belongs to no faction, has no protection, and starts with nothing in
/// hand.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActorDef {
    pub name: String,
    /// Species name ("human", "cow", "wolf", "vakkex", ...).
    #[serde(default = "default_species")]
    pub species: String,
    /// Optional explicit skin/coat colour tint (else rolled from seed).
    #[serde(default)]
    pub skin_colour: Option<Rgb>,
    /// Sentience tier gating what actions the brain may pick.
    #[serde(default)]
    pub sentience: Sentience,
    /// Normalized intelligence (0.0..=1.0) fine-tuning capability gates.
    #[serde(default = "default_intelligence")]
    pub intelligence: f32,
    /// A registered faction, or None for a neutral who belongs to no
    /// side (design.md).
    #[serde(default)]
    pub faction: Option<String>,
    pub behaviour: Behaviour,
    pub max_health: f32,
    #[serde(default)]
    pub protection: Protection,
    /// Item in the weapon slot at spawn, if any.
    #[serde(default)]
    pub weapon: Option<String>,
    /// The layers on that weapon, by `LayerDef` name (a raider's wooden
    /// handle carries an axe head).
    #[serde(default)]
    pub weapon_layers: Vec<String>,
    /// How far the actor notices a target.
    pub sight: f32,
    /// How close the actor wants to be before attacking.
    pub reach: f32,
    /// What it carries at spawn besides its weapon: each item and how
    /// many (a gunman's shells).
    #[serde(default)]
    pub carries: Vec<(String, u32)>,
    /// Compositional mutations rolled from storms, deep strata, or evolution (Creatures 2).
    #[serde(default)]
    pub mutations: Vec<Mutation>,
    /// Diablo-2-style rarity tier (Normal, Champion, Unique, Apex).
    #[serde(default)]
    pub rarity: Rarity,
    /// Autonomous goal this creature pursues in the world.
    #[serde(default)]
    pub creature_goal: Option<CreatureGoal>,
    /// Composable `Trigger -> Scope -> Effect` rules carried by this actor (Emergence 2).
    #[serde(default)]
    pub rules: RuleGraph,
    /// Persistent history & organic evolution across episodes (Emergence 3).
    #[serde(default)]
    pub lineage: Lineage,
}

impl ActorDef {
    pub fn health(&self) -> Health {
        Health::new(self.max_health)
    }

    /// DRY capability gate: returns whether this living creature's sentience
    /// and intelligence allow `cap` (no per-species hardcoding).
    pub fn can(&self, cap: Capability) -> bool {
        let iq = self.intelligence.clamp(0.0, 1.0);
        match cap {
            Capability::GrazeAndFlee => true,
            Capability::HuntAndTerritory => self.sentience >= Sentience::Apex || iq >= 0.4,
            Capability::OpenDoors => {
                self.sentience >= Sentience::Sapient
                    || (self.sentience == Sentience::Apex && iq >= 0.55)
                    || self.mutations.contains(&Mutation::DoorBreaker)
            }
            Capability::UseToolsAndCraft => self.sentience >= Sentience::Sapient && iq >= 0.35,
            Capability::TradeAndJobs => self.sentience >= Sentience::Sapient && iq >= 0.45,
            Capability::BuildBunkers => self.sentience >= Sentience::Sapient && iq >= 0.50,
            Capability::ResearchTech => self.sentience >= Sentience::Sapient && iq >= 0.60,
            Capability::VoteAndMarkets => self.sentience >= Sentience::Sapient && iq >= 0.55,
        }
    }

    /// Compositionally generate a unique emergent boss creature from `seed` and
    /// `icarus_heat` (0.0..=1.0) without any hardcoded boss scripts (Creatures 2).
    pub fn generate_boss(seed: u64, icarus_heat: f32) -> Self {
        use crate::roll::salted_index;
        const EPITHETS: [&str; 8] = [
            "Ash", "Static", "Deep", "Hollow", "Iron", "Cinder", "Pale", "Rift",
        ];
        const FORMS: [&str; 6] = [
            "Stalker",
            "Hound",
            "Bull",
            "Burrower",
            "Warden",
            "Leviathan",
        ];
        let h = icarus_heat.clamp(0.0, 1.0);
        let ep = EPITHETS[salted_index(seed, 1, EPITHETS.len() as u64) as usize];
        let form = FORMS[salted_index(seed, 2, FORMS.len() as u64) as usize];
        let mut_count = 1 + ((h * 3.0).round() as usize).min(3);
        let mut mutations = Vec::with_capacity(mut_count);
        for i in 0..mut_count {
            let m = Mutation::ALL
                [salted_index(seed, 10 + i as u64, Mutation::ALL.len() as u64) as usize];
            if !mutations.contains(&m) {
                mutations.push(m);
            }
        }
        let iq = (0.35 + h * 0.45).clamp(0.2, 0.9);
        let hp = 180.0 + h * 420.0 + (salted_index(seed, 3, 120) as f32);
        Self {
            name: format!("{ep} {form}"),
            species: form.to_lowercase(),
            skin_colour: Some([
                0.15 + (salted_index(seed, 4, 75) as f32) / 100.0,
                0.15 + (salted_index(seed, 5, 75) as f32) / 100.0,
                0.15 + (salted_index(seed, 6, 75) as f32) / 100.0,
            ]),
            sentience: Sentience::Apex,
            intelligence: iq,
            faction: None,
            behaviour: Behaviour::Hunter,
            max_health: hp,
            protection: Protection::default(),
            weapon: None,
            weapon_layers: Vec::new(),
            sight: 26.0 + h * 18.0,
            reach: 2.2,
            carries: Vec::new(),
            mutations,
            rarity: Rarity::Apex,
            creature_goal: Some(
                CreatureGoal::ALL[salted_index(seed, 7, CreatureGoal::ALL.len() as u64) as usize],
            ),
            rules: RuleGraph::generate(seed ^ 0xB055, 2),
            lineage: Lineage::default(),
        }
    }

    /// Promote ANY existing `ActorDef` (cow, wolf, raider, alien drone, etc.) into
    /// a Diablo-2-style Champion/Unique/Apex variant with stacked traits and an
    /// autonomous `CreatureGoal`. More traits = harder fight AND richer rewards.
    pub fn roll_unique(&self, rarity: Rarity, seed: u64, icarus_heat: f32) -> Self {
        use crate::roll::salted_index;
        let mut out = self.clone();
        out.rarity = rarity;
        let count = rarity.trait_count(icarus_heat);
        for i in 0..count {
            let m = Mutation::ALL
                [salted_index(seed, 50 + i as u64, Mutation::ALL.len() as u64) as usize];
            if !out.mutations.contains(&m) {
                out.mutations.push(m);
            }
        }
        let trait_hp_bonus = 1.0 + (out.mutations.len() as f32) * 0.25;
        out.max_health = (self.max_health * rarity.hp_mult() * trait_hp_bonus).round();
        if rarity != Rarity::Normal {
            out.name = format!("{:?} {}", rarity, self.name);
            out.rules = RuleGraph::generate(seed ^ 0xA11E, count.clamp(1, 3));
            out.creature_goal = Some(
                if out.mutations.contains(&Mutation::EmpPulse)
                    || out.mutations.contains(&Mutation::StormBorn)
                {
                    CreatureGoal::SeekPower
                } else if out.mutations.contains(&Mutation::LootHoarder)
                    || out.mutations.contains(&Mutation::DoorBreaker)
                {
                    CreatureGoal::RaidStockpile
                } else if out.mutations.contains(&Mutation::PackCaller) {
                    CreatureGoal::LeadPack
                } else {
                    CreatureGoal::ALL
                        [salted_index(seed, 77, CreatureGoal::ALL.len() as u64) as usize]
                },
            );
        }
        out
    }

    /// Compute difficulty score and scaled loot rewards from rarity and stacked traits.
    pub fn trait_rewards(&self) -> TraitReward {
        let mut score: f32 = self.mutations.iter().map(|m| m.difficulty_rating()).sum();
        if self.rarity == Rarity::Apex {
            score += 2.0;
        }
        let hoarder = u32::from(self.mutations.contains(&Mutation::LootHoarder));
        TraitReward {
            difficulty_score: score,
            loot_tier_bonus: ((score / 1.5).floor() as u32).min(4) + hoarder,
            guaranteed_socketables: (self.mutations.len() as u32 / 2) + hoarder,
            x_tier_bonus_odds: (score * 0.08).clamp(0.0, 0.75),
        }
    }

    /// Synthesize ANY living actor directly from live world state (`species`,
    /// `WorldRoleSource`, `faction`, `tech_tier`, `seed`) with ZERO hardcoded
    /// cast or profession lists (Cast Gen 1).
    pub fn from_world_role(
        species: &str,
        role: &WorldRoleSource,
        faction: Option<String>,
        tech_tier: u32,
        seed: u64,
    ) -> Self {
        use crate::roll::salted_index;
        let tier = tech_tier.max(1) as f32;
        let (title, behaviour, hp_base, sight, reach, weapon) = match role {
            WorldRoleSource::EnterpriseWorker {
                enterprise_name,
                output_good,
                ..
            } => (
                format!("{enterprise_name} ({output_good})"),
                Behaviour::Guard,
                80.0 + tier * 5.0,
                22.0,
                1.6,
                None,
            ),
            WorldRoleSource::GovernmentOfficial {
                society,
                office_title,
            } => (
                format!("{society} {office_title}"),
                Behaviour::Guard,
                85.0 + tier * 6.0,
                24.0,
                1.6,
                None,
            ),
            WorldRoleSource::LawEnforcer {
                society,
                enforcer_label,
                funding,
            } => (
                format!("{society} {enforcer_label}"),
                Behaviour::Guard,
                100.0 + funding * 35.0 + tier * 8.0,
                32.0,
                2.0,
                Some("pipe".to_string()),
            ),
            WorldRoleSource::PropertyResident {
                property_name,
                is_owner,
            } => (
                format!(
                    "{} of {property_name}",
                    if *is_owner { "Owner" } else { "Tenant" }
                ),
                Behaviour::Guard,
                75.0 + tier * 4.0,
                22.0,
                1.5,
                None,
            ),
            WorldRoleSource::FreeAgent { disposition } => {
                let aggressive = matches!(
                    disposition,
                    Disposition::Poacher | Disposition::Thief | Disposition::Vigilante
                );
                (
                    format!("{species} {disposition:?}"),
                    if aggressive {
                        Behaviour::Hunter
                    } else {
                        Behaviour::Guard
                    },
                    75.0 + tier * 6.0,
                    24.0 + if aggressive { 6.0 } else { 0.0 },
                    1.8,
                    if aggressive {
                        Some("pipe".to_string())
                    } else {
                        None
                    },
                )
            }
        };
        let skin_colour = if species.eq_ignore_ascii_case("human") {
            None
        } else {
            Some([
                0.20 + (salted_index(seed, 11, 65) as f32) / 100.0,
                0.30 + (salted_index(seed, 12, 65) as f32) / 100.0,
                0.25 + (salted_index(seed, 13, 65) as f32) / 100.0,
            ])
        };
        Self {
            name: title,
            species: species.to_string(),
            skin_colour,
            sentience: Sentience::Sapient,
            intelligence: (0.45 + (salted_index(seed, 14, 50) as f32) / 100.0).clamp(0.4, 0.98),
            faction,
            behaviour,
            max_health: hp_base,
            protection: Protection::default(),
            weapon,
            weapon_layers: Vec::new(),
            sight,
            reach,
            carries: Vec::new(),
            mutations: Vec::new(),
            rarity: Rarity::Normal,
            creature_goal: None,
            rules: RuleGraph::default(),
            lineage: Lineage::default(),
        }
    }
}

#[derive(Debug, Default)]
pub struct ActorRegistry {
    store: crate::ram_index::DefStore<ActorDef>,
}

impl ActorRegistry {
    pub fn register(&mut self, def: ActorDef) -> Result<(), String> {
        let name = def.name.clone();
        self.store.insert("actor", name, def).map(|_| ())
    }

    pub fn def(&self, name: &str) -> Option<&ActorDef> {
        self.store.get(name)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.store.iter().map(|d| d.name.as_str())
    }
}

/// The one persistent identity of an actor: issued once by the
/// `ActorMap`, never reused, kept across save and load. The host's
/// runtime handle and the GPU row are bookkeeping; this is the name.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct ActorId(pub u64);

/// A record of one live actor: its host handle and its GPU row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ActorRecord<H> {
    pub handle: H,
    pub row: usize,
}

/// The one actor registry (Endless's EntityMap and GpuSlotPool folded
/// together). Issues ids and rows at spawn, frees rows at removal,
/// answers lookups by id, by handle, and by row. Generic over the
/// host's runtime handle so any game can use it. Two counts, two
/// methods: `row_count` is the high-water mark for sizing buffers,
/// `live_count` is how many actors exist now. Never one number. Saved
/// whole, so ids are kept and never reused across a load; the host's
/// handles change on a load and are swapped by `map_handles`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(bound(
    serialize = "H: serde::Serialize + Eq + std::hash::Hash",
    deserialize = "H: serde::Deserialize<'de> + Eq + std::hash::Hash"
))]
pub struct ActorMap<H> {
    next_id: u64,
    free_rows: Vec<usize>,
    next_row: usize,
    max_rows: usize,
    by_id: rustc_hash::FxHashMap<ActorId, ActorRecord<H>>,
    by_handle: rustc_hash::FxHashMap<H, ActorId>,
    by_row: Vec<Option<ActorId>>,
}

impl<H: Copy + Eq + std::hash::Hash> ActorMap<H> {
    /// `max_rows` bounds every row-indexed buffer.
    pub fn new(max_rows: usize) -> Self {
        Self {
            next_id: 1,
            free_rows: Vec::new(),
            next_row: 0,
            max_rows,
            by_id: Default::default(),
            by_handle: Default::default(),
            by_row: Vec::new(),
        }
    }

    /// Reserve an identity for historical references without creating a
    /// living actor or consuming a simulation row. Future spawns skip it.
    pub fn reserve_id(&mut self) -> ActorId {
        let id = ActorId(self.next_id);
        self.next_id += 1;
        id
    }

    /// The body, reverse lookup and simulation row must describe one person.
    pub fn owns_body(&self, id: ActorId, handle: H) -> bool {
        self.by_id.get(&id).is_some_and(|record| {
            id.0 != 0
                && id.0 < self.next_id
                && record.handle == handle
                && self.id_of(handle) == Some(id)
                && record.row < self.next_row
                && self.id_at_row(record.row) == Some(id)
        })
    }

    /// Validate before a saved world replaces its predecessor. Departed
    /// people retain their IDs for history but no longer require a live row.
    pub fn check_bodies(
        &self,
        bodies: impl IntoIterator<Item = (ActorId, H, bool, bool)>,
    ) -> Result<(), String> {
        let mut seen = rustc_hash::FxHashSet::default();
        let mut controlled = None;
        for (id, handle, gone, player) in bodies {
            if player && controlled.replace(id).is_some() {
                return Err("Multiple citizens claim the household controls.".into());
            }
            if id.0 == 0 || id.0 >= self.next_id || !seen.insert(id) {
                return Err(format!("Invalid or duplicate citizen #{}.", id.0));
            }
            if !gone && !self.owns_body(id, handle) {
                return Err(format!(
                    "Citizen #{} does not match the saved actor map.",
                    id.0
                ));
            }
        }
        Ok(())
    }

    /// Transfer exactly one living identity to an unoccupied body.
    pub fn transfer_body(&mut self, id: ActorId, from: H, to: H) -> bool {
        if !self.owns_body(id, from) || self.by_handle.contains_key(&to) {
            return false;
        }
        self.by_id.get_mut(&id).expect("validated actor").handle = to;
        self.by_handle.remove(&from);
        self.by_handle.insert(to, id);
        true
    }

    /// Assign a fresh ID to a body without reallocating its simulation
    /// row. Check every reverse lookup before changing any index.
    pub fn replace_id(&mut self, reserved: ActorId, handle: H) -> Option<ActorId> {
        let row = self.row_of(reserved)?;
        let fresh = ActorId(self.next_id);
        if !self.owns_body(reserved, handle)
            || self.by_id.contains_key(&fresh)
            || fresh.0 == 0
            || fresh.0 > u64::from(u32::MAX)
        {
            return None;
        }
        let record = self.by_id.remove(&reserved)?;
        let fresh = self.reserve_id();
        self.by_row[row] = Some(fresh);
        self.by_handle.insert(handle, fresh);
        self.by_id.insert(fresh, record);
        Some(fresh)
    }

    /// Register a new actor: a fresh id and a row (a freed row first,
    /// LIFO). None when every row is taken.
    pub fn spawn(&mut self, handle: H) -> Option<(ActorId, usize)> {
        if self.by_handle.contains_key(&handle)
            || self.next_id == 0
            || self.next_id == u64::MAX
            || self.by_id.contains_key(&ActorId(self.next_id))
        {
            return None;
        }
        let row = match self.free_rows.pop() {
            Some(row) => row,
            None if self.next_row < self.max_rows => {
                self.next_row += 1;
                self.next_row - 1
            }
            None => return None,
        };
        let id = self.reserve_id();
        self.by_id.insert(id, ActorRecord { handle, row });
        self.by_handle.insert(handle, id);
        if self.by_row.len() <= row {
            self.by_row.resize(row + 1, None);
        }
        self.by_row[row] = Some(id);
        Some((id, row))
    }

    /// Forget an actor and free its row. Returns its record, or None
    /// if it was not live (a second remove is a no-op).
    pub fn remove(&mut self, id: ActorId) -> Option<ActorRecord<H>> {
        let record = self.by_id.remove(&id)?;
        self.by_handle.remove(&record.handle);
        self.by_row[record.row] = None;
        self.free_rows.push(record.row);
        Some(record)
    }

    /// After a load, each actor's host handle swapped for its new one
    /// (`new_of`), ids and rows kept; an actor whose handle has no new one
    /// is forgotten and its row freed.
    pub fn map_handles(&mut self, new_of: impl Fn(H) -> Option<H>) {
        let gone: Vec<ActorId> = self
            .by_id
            .iter()
            .filter(|(_, r)| new_of(r.handle).is_none())
            .map(|(id, _)| *id)
            .collect();
        for id in gone {
            self.remove(id);
        }
        self.by_handle.clear();
        for (id, record) in self.by_id.iter_mut() {
            record.handle = new_of(record.handle).expect("kept above");
            self.by_handle.insert(record.handle, *id);
        }
    }

    pub fn handle_of(&self, id: ActorId) -> Option<H> {
        self.by_id.get(&id).map(|r| r.handle)
    }

    pub fn row_of(&self, id: ActorId) -> Option<usize> {
        self.by_id.get(&id).map(|r| r.row)
    }

    pub fn id_of(&self, handle: H) -> Option<ActorId> {
        self.by_handle.get(&handle).copied()
    }

    pub fn id_at_row(&self, row: usize) -> Option<ActorId> {
        self.by_row.get(row).copied().flatten()
    }

    /// High-water row count: the bound for buffer sizing and dispatch.
    /// Includes freed rows.
    pub fn row_count(&self) -> usize {
        self.next_row
    }

    /// How many actors exist right now.
    pub fn live_count(&self) -> usize {
        self.by_id.len()
    }

    pub fn ids(&self) -> impl Iterator<Item = ActorId> + '_ {
        self.by_id.keys().copied()
    }
}

/// The seven signed axes of a person (Endless behavior.md; topside
/// design.md's Diablo 2 enemy traits through the genome). Each is a
/// value in -1.5..=1.5: the sign is the pole (Brave or Coward), the
/// magnitude how strongly. Zero is unremarkable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Brave (+) never flees; Coward (-) flees early.
    Courage,
    /// Efficient (+) works more; Lazy (-) wanders more.
    Diligence,
    /// Hardy (+) has more health; Frail (-) less.
    Vitality,
    /// Strong (+) hits harder; Weak (-) softer.
    Power,
    /// Swift (+) walks faster; Slow (-) slower.
    Agility,
    /// Sharpshot (+) reaches farther; Myopic (-) shorter.
    Precision,
    /// Berserker (+) hits harder when hurt; Timid (-) flees more.
    Ferocity,
    /// Fear of not having enough, 0 to 1 (topside todo 11ag): the most
    /// fearful stock up to twice what is needed; zero stops at what is
    /// needed. Rolled on its own, after the seven above.
    Fear,
}

/// How many of the axes are the signed seven rolled together.
const SIGNED_AXES: usize = 7;

impl Axis {
    pub const ALL: [Axis; 8] = [
        Axis::Courage,
        Axis::Diligence,
        Axis::Vitality,
        Axis::Power,
        Axis::Agility,
        Axis::Precision,
        Axis::Ferocity,
        Axis::Fear,
    ];

    pub const NAMES: [&'static str; 8] = [
        "courage",
        "diligence",
        "vitality",
        "power",
        "agility",
        "precision",
        "ferocity",
        "fear of not having enough",
    ];
}

/// The genome pool every person's axes live in, so they can learn
/// and persist the way factions do (crate::genome).
pub static PEOPLE: crate::genome::Pool = crate::genome::Pool::new(crate::genome::PoolConfig {
    traits: &Axis::NAMES,
    learn_rate: 0.05,
    min: -1.5,
    max: 1.5,
});

/// One person's personality: the axes, by `Axis`.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Personality {
    pub axes: [f32; 8],
}

impl Default for Personality {
    fn default() -> Self {
        Self { axes: [0.0; 8] }
    }
}

impl Personality {
    /// Seed a person from the genome by id and world seed: up to two
    /// axes get a signed magnitude of 0.5 to 1.5 (Endless: "0-2
    /// spectrum traits"), the rest stay zero. The same id and seed
    /// give the same person; the pool remembers it after.
    pub fn seed(id: ActorId, world_seed: u64) -> Personality {
        let key = (id.0 as i64) ^ (world_seed as i64).rotate_left(17);
        let values = PEOPLE.get_or_seed(key, || {
            let mut axes = vec![0.0f64; Axis::ALL.len()];
            // How many axes: 0, 1, or 2, weighted toward 1.
            let count = match (crate::genome::jitter(key, 1, 1.0) + 1.0) * 1.5 {
                x if x < 0.6 => 0,
                x if x < 2.1 => 1,
                _ => 2,
            };
            let mut picked = Vec::new();
            let mut salt = 10;
            while picked.len() < count {
                let axis = (((crate::genome::jitter(key, salt, 1.0) + 1.0) / 2.0)
                    * SIGNED_AXES as f64) as usize;
                let axis = axis.min(SIGNED_AXES - 1);
                salt += 1;
                if picked.contains(&axis) {
                    continue;
                }
                picked.push(axis);
                let magnitude = 0.5 + ((crate::genome::jitter(key, salt, 1.0) + 1.0) / 2.0);
                let sign = if crate::genome::jitter(key, salt + 100, 1.0) < 0.0 {
                    -1.0
                } else {
                    1.0
                };
                axes[axis] = sign * magnitude;
                salt += 1;
            }
            // Fear of not having enough, on its own: one in six afraid,
            // from a little (0.3) to wholly (1.0); the rest not at all.
            if (crate::genome::jitter(key, 1000, 1.0) + 1.0) / 2.0 < 1.0 / 6.0 {
                axes[Axis::Fear as usize] =
                    0.3 + 0.7 * ((crate::genome::jitter(key, 1001, 1.0) + 1.0) / 2.0);
            }
            axes
        });
        let mut axes = [0.0f32; 8];
        for (i, v) in values.iter().enumerate().take(Axis::ALL.len()) {
            axes[i] = *v as f32;
        }
        Personality { axes }
    }

    pub fn get(&self, axis: Axis) -> f32 {
        self.axes[axis as usize]
    }

    /// Stat multipliers (Endless: plus or minus 25 percent per unit).
    pub fn health_mult(&self) -> f32 {
        1.0 + 0.25 * self.get(Axis::Vitality)
    }

    /// Damage dealt; a Berserker hits half again as hard under half
    /// health, a Timid one less.
    pub fn damage_mult(&self, health_fraction: f32) -> f32 {
        let base = 1.0 + 0.25 * self.get(Axis::Power);
        let hurt = if health_fraction < 0.5 {
            1.0 + 0.5 * self.get(Axis::Ferocity)
        } else {
            1.0
        };
        base * hurt
    }

    pub fn speed_mult(&self) -> f32 {
        1.0 + 0.25 * self.get(Axis::Agility)
    }

    pub fn range_mult(&self) -> f32 {
        1.0 + 0.25 * self.get(Axis::Precision)
    }

    /// Gothic shows training in the swing, not a number: a clumsy
    /// person (agility under zero) swings slow and cannot chain a
    /// combo on the beat.
    pub fn can_chain(&self) -> bool {
        self.get(Axis::Agility) >= 0.0
    }

    /// How long this person's swing takes, from the weapon's delay:
    /// a clumsy person is slower, a nimble one faster.
    pub fn swing_delay(&self, delay: f32) -> f32 {
        delay / self.speed_mult()
    }

    /// The health fraction below which this person flees: a base of
    /// 0.3, pushed up 20 percent per unit of cowardice, and a Brave
    /// person never flees.
    pub fn flee_line(&self) -> f32 {
        let courage = self.get(Axis::Courage);
        if courage > 0.0 {
            return 0.0;
        }
        let timid = (-self.get(Axis::Ferocity)).max(0.0);
        (0.3 + 0.2 * (-courage) + 0.1 * timid).min(0.9)
    }
}

/// Canonical 1:1 human locomotion speed contract (metres per second) shared
/// by player and every NPC (Coherence-5). Eliminates 20x fast/slow speed
/// outliers and 89 mph bicycles.
pub struct LocomotionProfile;

impl LocomotionProfile {
    pub const STROLL: f32 = 1.5;
    pub const STROLL_MIN: f32 = 1.2;
    pub const STROLL_MAX: f32 = 1.8;
    pub const BRISK: f32 = 3.6;
    pub const SPRINT: f32 = 5.6;
    pub const BIKE: f32 = 8.5;
    pub const TRUCK: f32 = 11.5;
    pub const CAR: f32 = 14.0;

    /// Resolve crowd avoidance before choosing a bearing. Voluntary travel
    /// and the correction share one speed budget, including on stairs.
    pub fn foot_target(request: glam::Vec2, separation: glam::Vec2, speed: f32) -> glam::Vec2 {
        (request + separation).clamp_length_max(speed.max(0.0))
    }

    /// A walking body brakes into a turn and cannot carry its previous
    /// momentum sideways through a doorway. Manual strafing is separate.
    pub fn foot_velocity(
        previous: glam::Vec2,
        target: glam::Vec2,
        facing: Option<glam::Vec2>,
        dt: f32,
    ) -> glam::Vec2 {
        let alignment = facing.map_or(1.0, |axis| {
            axis.dot(target.normalize_or_zero()).clamp(0.0, 1.0)
        });
        let change = target * alignment - previous;
        let rate = if previous.dot(change) < 0.0 { 9.0 } else { 5.0 };
        let velocity = previous + change.clamp_length_max(rate * dt);
        if velocity.length_squared() < 1e-8 {
            return glam::Vec2::ZERO;
        }
        let Some(axis) = facing else { return velocity };
        let forward = velocity.dot(axis).max(0.0);
        let side = velocity
            .dot(axis.perp())
            .clamp(-forward * 0.5, forward * 0.5);
        axis * forward + axis.perp() * side
    }

    /// Tight natural per-person gait variance (+-10% around base speed).
    pub fn individual_speed_mult(agility: f32) -> f32 {
        (1.0 + 0.10 * agility).clamp(0.90, 1.10)
    }
}

/// Turn rate cap per tick, radians, so an NPC turns like a body and
/// not a teleport. The brain (crate::brain) turns by this.
pub const TURN_RATE: f32 = 0.15;

/// One body a person can have, and the slots of pieces it can wear:
/// each slot is the names that fit it (a hairstyle, a beard), `None`
/// among them for going without.
#[derive(Clone, Debug)]
pub struct BodyLook {
    pub name: String,
    pub slots: Vec<Vec<Option<String>>>,
}

/// Everything a person's look is rolled from (topside design.md "What 2D
/// changes": people are built from pieces and differ): the bodies, and
/// the skin tones and hair colours the pieces are tinted.
#[derive(Clone, Debug)]
pub struct LookDef {
    pub bodies: Vec<BodyLook>,
    pub skins: Vec<Rgb>,
    pub hair: Vec<Rgb>,
}

/// One person's look: their body, the piece worn in each of its slots,
/// and their skin and hair tints.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Look {
    pub body: String,
    pub pieces: Vec<String>,
    pub skin: Rgb,
    pub hair: Rgb,
}

impl Look {
    /// Roll a person's look from their id and the world seed, as
    /// `Personality::seed` rolls who they are: the same id and seed give
    /// the same look.
    pub fn roll(id: ActorId, world_seed: u64, def: &LookDef) -> Look {
        let key = (id.0 as i64) ^ (world_seed as i64).rotate_left(29);
        let pick = |salt: i64, n: usize| -> usize {
            let unit = (crate::genome::jitter(key, salt, 1.0) + 1.0) / 2.0;
            ((unit * n as f64) as usize).min(n.saturating_sub(1))
        };
        let body = &def.bodies[pick(1, def.bodies.len())];
        let pieces = body
            .slots
            .iter()
            .enumerate()
            .filter_map(|(i, slot)| slot[pick(10 + i as i64, slot.len())].clone())
            .collect();
        Look {
            body: body.name.clone(),
            pieces,
            skin: def.skins[pick(2, def.skins.len())],
            hair: def.hair[pick(3, def.hair.len())],
        }
    }
}

/// A person's name (everybody has one; topside, operator 2026-09-27),
/// rolled from the consumer's list of names by their ActorId and the
/// world seed: the same person always gets the same name.
pub fn roll_name(names: &[&str], id: ActorId, world_seed: u64) -> String {
    let at = crate::roll::salted_index(id.0, world_seed, names.len() as u64) as usize;
    names.get(at).map_or_else(String::new, |n| n.to_string())
}

/// A hostile's rolled traits beyond its genome's axes (topside design
/// "Enemy randomization", Diablo 2's monster modifiers): armored, it wears
/// armor; a pack leader, it brings friends. Fast, tough, aggressive and
/// cautious are the axes (`Personality`). Rolled from who they are, as
/// `Personality::seed` is: the same id and seed give the same traits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HostileTraits {
    pub armored: bool,
    pub pack_leader: bool,
}

impl HostileTraits {
    /// Each trait comes to one hostile in this many. Claude's, for the
    /// operator to change.
    pub const ONE_IN: f64 = 5.0;

    pub fn roll(id: ActorId, world_seed: u64) -> HostileTraits {
        let key = (id.0 as i64) ^ (world_seed as i64).rotate_left(41);
        let hit = |salt| (crate::genome::jitter(key, salt, 1.0) + 1.0) / 2.0 < 1.0 / Self::ONE_IN;
        HostileTraits {
            armored: hit(1),
            pack_leader: hit(2),
        }
    }

    /// The traits' names, as a player would read them.
    pub fn names(&self) -> Vec<&'static str> {
        [(self.armored, "armored"), (self.pack_leader, "pack leader")]
            .into_iter()
            .filter_map(|(on, name)| on.then_some(name))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hostile_traits_roll_the_same_for_the_same_one_and_come_to_some() {
        let rolls: Vec<_> = (0..1000)
            .map(|id| HostileTraits::roll(ActorId(id), 9))
            .collect();
        assert!((0..1000).all(|id| HostileTraits::roll(ActorId(id), 9) == rolls[id as usize]));
        let armored = rolls.iter().filter(|t| t.armored).count();
        let leaders = rolls.iter().filter(|t| t.pack_leader).count();
        assert!((130..270).contains(&armored), "armored {armored}");
        assert!((130..270).contains(&leaders), "leaders {leaders}");
    }

    const NAMES: [&str; 6] = ["Ada", "Bo", "Cy", "Di", "Ed", "Flo"];

    #[test]
    fn the_same_person_always_gets_the_same_name() {
        for id in 0..50 {
            assert_eq!(
                roll_name(&NAMES, ActorId(id), 7),
                roll_name(&NAMES, ActorId(id), 7)
            );
        }
    }

    #[test]
    fn people_get_different_names_from_the_list() {
        let rolled: std::collections::HashSet<String> = (0..50)
            .map(|id| roll_name(&NAMES, ActorId(id), 7))
            .collect();
        assert!(rolled.len() > 3, "{rolled:?}");
        assert!(rolled.iter().all(|n| NAMES.contains(&n.as_str())));
    }

    fn looks() -> LookDef {
        let slot = |names: &[Option<&str>]| names.iter().map(|n| n.map(str::to_string)).collect();
        LookDef {
            bodies: vec![
                BodyLook {
                    name: "a".to_string(),
                    slots: vec![
                        slot(&[Some("short"), Some("long"), None]),
                        slot(&[Some("beard"), None]),
                    ],
                },
                BodyLook {
                    name: "b".to_string(),
                    slots: vec![slot(&[Some("buns"), None])],
                },
            ],
            skins: vec![[0.9, 0.7, 0.6], [0.5, 0.35, 0.25], [0.3, 0.2, 0.15]],
            hair: vec![[0.1, 0.08, 0.06], [0.6, 0.45, 0.2]],
        }
    }

    /// The same id and seed give the same look; over many people every
    /// body, piece, skin and hair shows up, so people differ.
    #[test]
    fn a_look_is_the_same_for_the_same_person_and_people_differ() {
        let def = looks();
        assert_eq!(
            Look::roll(ActorId(7), 3, &def),
            Look::roll(ActorId(7), 3, &def)
        );
        let all: Vec<Look> = (0..400).map(|i| Look::roll(ActorId(i), 3, &def)).collect();
        for body in ["a", "b"] {
            assert!(all.iter().any(|l| l.body == body), "no body {body}");
        }
        for piece in ["short", "long", "beard", "buns"] {
            assert!(
                all.iter().any(|l| l.pieces.iter().any(|p| p == piece)),
                "no {piece}"
            );
        }
        assert!(
            all.iter().any(|l| l.pieces.is_empty()),
            "nobody goes without"
        );
        assert!(
            all.iter()
                .all(|l| l.body == "a" || !l.pieces.iter().any(|p| p == "beard")),
            "a piece only on the body it fits"
        );
        for skin in &def.skins {
            assert!(all.iter().any(|l| l.skin == *skin), "no skin {skin:?}");
        }
        for hair in &def.hair {
            assert!(all.iter().any(|l| l.hair == *hair), "no hair {hair:?}");
        }
    }

    fn raider() -> ActorDef {
        ActorDef {
            name: "raider".into(),
            species: "human".into(),
            skin_colour: None,
            sentience: Sentience::Sapient,
            intelligence: 0.7,
            faction: Some("raiders".into()),
            behaviour: Behaviour::Hunter,
            max_health: 80.0,
            protection: Protection::default(),
            weapon: Some("pipe".into()),
            weapon_layers: Vec::new(),
            sight: 20.0,
            reach: 1.5,
            carries: Vec::new(),
            mutations: Vec::new(),
            rarity: Rarity::Normal,
            creature_goal: None,
            rules: RuleGraph::default(),
            lineage: Lineage::default(),
        }
    }

    #[test]
    fn sentience_intelligence_and_generative_bosses_share_one_actor_model() {
        let cow = ActorDef {
            name: "cow".into(),
            species: "cow".into(),
            sentience: Sentience::Beast,
            intelligence: 0.15,
            ..raider()
        };
        assert!(cow.can(Capability::GrazeAndFlee));
        assert!(!cow.can(Capability::OpenDoors));
        assert!(!cow.can(Capability::TradeAndJobs));

        let human = raider();
        assert!(human.can(Capability::BuildBunkers));
        assert!(human.can(Capability::VoteAndMarkets));

        let boss_a = ActorDef::generate_boss(42, 0.85);
        let boss_b = ActorDef::generate_boss(999, 0.85);
        assert_ne!(boss_a.name, boss_b.name);
        assert!(!boss_a.mutations.is_empty());
        assert!(boss_a.can(Capability::HuntAndTerritory));
        assert!(
            boss_a.can(Capability::OpenDoors),
            "high-heat apex boss can open doors"
        );
        assert!(!boss_a.can(Capability::VoteAndMarkets));

        // Diablo-2-style generic rarity rolling on ANY actor: more traits = harder & richer
        let champ = cow.roll_unique(Rarity::Champion, 10, 0.2);
        let apex = cow.roll_unique(Rarity::Apex, 10, 0.9);
        assert!(apex.mutations.len() > champ.mutations.len());
        assert!(apex.max_health > champ.max_health);
        assert!(apex.trait_rewards().loot_tier_bonus >= champ.trait_rewards().loot_tier_bonus);
        assert!(apex.trait_rewards().difficulty_score > champ.trait_rewards().difficulty_score);
        assert!(apex.creature_goal.is_some());
    }

    #[test]
    fn registry_rejects_a_duplicate_and_finds_by_name() {
        let mut registry = ActorRegistry::default();
        registry.register(raider()).unwrap();
        assert!(registry.register(raider()).is_err());
        assert_eq!(registry.def("raider").unwrap().max_health, 80.0);
        assert_eq!(registry.def("raider").unwrap().health().current, 80.0);
        assert!(registry.def("nobody").is_none());
    }

    #[test]
    fn ids_are_never_reused_and_rows_are() {
        let mut map: ActorMap<u32> = ActorMap::new(8);
        let (a, ra) = map.spawn(10).unwrap();
        let (b, rb) = map.spawn(11).unwrap();
        assert_ne!(a, b);
        assert_ne!(ra, rb);
        assert!(map.remove(a).is_some());
        assert!(map.remove(a).is_none(), "a second remove is a no-op");
        let (c, rc) = map.spawn(12).unwrap();
        assert!(c != a && c != b, "ids never come back");
        assert_eq!(rc, ra, "the freed row does");
        assert_eq!(map.live_count(), 2);
        assert_eq!(map.row_count(), 2, "high-water, not live");
    }

    #[test]
    fn every_lookup_resolves_and_stale_ones_do_not() {
        let mut map: ActorMap<u32> = ActorMap::new(8);
        let (a, ra) = map.spawn(10).unwrap();
        assert_eq!(map.handle_of(a), Some(10));
        assert_eq!(map.id_of(10), Some(a));
        assert_eq!(map.row_of(a), Some(ra));
        assert_eq!(map.id_at_row(ra), Some(a));
        map.remove(a);
        assert_eq!(map.handle_of(a), None);
        assert_eq!(map.id_of(10), None);
        assert_eq!(map.id_at_row(ra), None);
        // The row is reused by someone else: the old id still resolves
        // to nothing, the row to the new actor.
        let (b, rb) = map.spawn(20).unwrap();
        assert_eq!(rb, ra);
        assert_eq!(map.id_at_row(ra), Some(b));
        assert_eq!(map.row_of(a), None);
    }

    #[test]
    fn rows_run_out_at_the_bound() {
        let mut map: ActorMap<u32> = ActorMap::new(2);
        assert!(map.spawn(1).is_some());
        assert!(map.spawn(2).is_some());
        assert!(map.spawn(3).is_none());
        assert_eq!(map.live_count(), 2);
    }

    /// A load: the map comes back as saved, every handle swapped for its
    /// new one, ids and rows as they were, the next id still past every id
    /// ever given; an actor not loaded is forgotten.
    #[test]
    fn a_loaded_map_keeps_its_ids_with_new_handles() {
        let mut map: ActorMap<u32> = ActorMap::new(8);
        let (a, ra) = map.spawn(10).unwrap();
        let (b, _) = map.spawn(11).unwrap();
        let (gone, _) = map.spawn(12).unwrap();
        let saved = serde_json::to_string(&map).unwrap();
        let mut loaded: ActorMap<u32> = serde_json::from_str(&saved).unwrap();
        loaded.map_handles(|h| (h != 12).then_some(h + 100));
        assert_eq!(loaded.handle_of(a), Some(110));
        assert_eq!(loaded.id_of(111), Some(b));
        assert_eq!(loaded.row_of(a), Some(ra));
        assert_eq!(loaded.id_of(10), None, "the old handle is no one");
        assert_eq!(loaded.handle_of(gone), None);
        let (next, _) = loaded.spawn(13).unwrap();
        assert!(next.0 > gone.0, "ids never come back after a load");
    }

    #[test]
    fn personality_seeds_the_same_person_twice_and_people_differ() {
        let a = Personality::seed(ActorId(5), 42);
        let b = Personality::seed(ActorId(5), 42);
        assert_eq!(a, b);
        // Across a hundred people: at most two axes each, magnitudes
        // in 0.5..=1.5, and not everyone the same.
        let mut distinct = std::collections::HashSet::new();
        let mut with_traits = 0;
        for id in 1..=100u64 {
            let p = Personality::seed(ActorId(id), 42);
            let set: Vec<f32> = p.axes[..SIGNED_AXES]
                .iter()
                .copied()
                .filter(|v| *v != 0.0)
                .collect();
            assert!(set.len() <= 2, "{id}: {:?}", p.axes);
            for v in &set {
                assert!((0.5..=1.5).contains(&v.abs()), "{id}: {v}");
            }
            // Fear of not having enough, on its own: none, or 0.3 to 1.
            let fear = p.get(Axis::Fear);
            assert!(
                fear == 0.0 || (0.3..=1.0).contains(&fear),
                "{id}: fear {fear}"
            );
            if !set.is_empty() {
                with_traits += 1;
            }
            distinct.insert(p.axes.map(|v| v.to_bits()));
        }
        assert!(with_traits > 50, "most people have a trait: {with_traits}");
        assert!(distinct.len() > 20, "people differ: {}", distinct.len());
        // Another world seed, another person.
        assert_ne!(Personality::seed(ActorId(5), 43).axes, a.axes);
    }

    #[test]
    fn axes_move_the_stats_the_endless_way() {
        let mut p = Personality::default();
        assert_eq!(p.health_mult(), 1.0);
        assert_eq!(p.flee_line(), 0.3);
        p.axes[Axis::Vitality as usize] = 1.0;
        assert_eq!(p.health_mult(), 1.25);
        p.axes[Axis::Power as usize] = -1.0;
        assert_eq!(p.damage_mult(1.0), 0.75);
        p.axes[Axis::Ferocity as usize] = 1.0;
        assert_eq!(
            p.damage_mult(0.4),
            0.75 * 1.5,
            "berserker under half health"
        );
        p.axes[Axis::Courage as usize] = -1.0;
        assert!((p.flee_line() - 0.5).abs() < 1e-6, "a coward flees at half");
        p.axes[Axis::Courage as usize] = 1.0;
        assert_eq!(p.flee_line(), 0.0, "the brave never flee");
    }

    #[test]
    fn guards_keep_close_and_hunters_range() {
        assert!(Behaviour::Guard.home_radius() < Behaviour::Hunter.home_radius());
        assert_eq!(raider().behaviour, Behaviour::Hunter);
    }

    #[test]
    fn lineage_organically_evolves_rules_and_scars_from_survival_history() {
        let mut lin = Lineage::default();
        assert!(!lin.is_legendary());
        assert!(lin.record_kill("raider", 11).is_none());
        assert!(lin.record_kill("wolf", 11).is_none());
        let evolved = lin.record_kill("warden", 11);
        assert!(
            evolved.is_some(),
            "3rd kill organically evolves a composable rule"
        );
        assert!(lin.is_legendary());
        assert!(lin.scars.iter().any(|s| s == "slayer_of_warden"));

        let base_flam = lin.matter.flammability;
        assert!(lin.record_storm_survival(22).is_none());
        assert!(
            lin.record_storm_survival(22).is_some(),
            "2nd storm survival evolves another rule"
        );
        assert!(lin.matter.flammability < base_flam);
        assert_eq!(lin.evolved_rules.rules.len(), 2);
        lin.record_theft("plasma_cell");
        assert_eq!(lin.stolen_items.len(), 1);

        // Individual NPC dispositions vary across actors (no species monolith)
        let mut seen = std::collections::HashSet::new();
        for id in 1..=60u64 {
            let p = Personality::seed(ActorId(id), 777);
            seen.insert(Disposition::roll(ActorId(id), 777, &p));
        }
        assert!(
            seen.len() >= 4,
            "population includes law-abiding, thieves, poachers, smugglers, etc."
        );

        // Dynasty succession & permadeath extinction
        let mut dyn_house = Dynasty::new("House Mercer", ActorId(1));
        dyn_house.add_member(ActorId(2));
        dyn_house.declare_feud("House Vakkex");
        assert_eq!(dyn_house.record_permadeath(ActorId(1)), Some(ActorId(2)));
        assert!(!dyn_house.is_extinct());
        assert_eq!(dyn_house.record_permadeath(ActorId(2)), None);
        assert!(dyn_house.is_extinct(), "last member dying ends the dynasty");

        // Cast Gen 1: zero hardcoded profession lists - actors derive directly from world state
        let baker = ActorDef::from_world_role(
            "human",
            &WorldRoleSource::EnterpriseWorker {
                enterprise_name: "Corner Bakery".into(),
                output_good: "bread".into(),
                wage: 14,
            },
            Some("settlers".into()),
            1,
            101,
        );
        let alien_judge = ActorDef::from_world_role(
            "vakkex",
            &WorldRoleSource::GovernmentOfficial {
                society: "alien_network".into(),
                office_title: "Judge".into(),
            },
            Some("alien_network".into()),
            5,
            202,
        );
        assert_eq!(baker.species, "human");
        assert!(baker.name.contains("bread"));
        assert_eq!(alien_judge.species, "vakkex");
        assert!(alien_judge.skin_colour.is_some());
        assert!(alien_judge.max_health > baker.max_health);
    }

    #[test]
    fn npc_individuality_profile_derives_diverse_non_contradictory_citizens_with_zero_vip_tiers() {
        let mut heights = std::collections::BTreeSet::new();
        let mut crises = std::collections::BTreeSet::new();
        let mut props = std::collections::BTreeSet::new();
        for id in 1..=64u64 {
            let pers = Personality::seed(ActorId(id), 4242);
            let prof = IndividualityProfile::derive(ActorId(id), 4242, &pers);
            let active = prof.active_traits();
            assert!(
                (2..=3).contains(&active.len()),
                "each citizen must have 2-3 sharp traits"
            );
            for (i, &a) in active.iter().enumerate() {
                for &b in &active[i + 1..] {
                    assert_ne!(a, b, "duplicate trait on actor {id}");
                    assert!(
                        !a.contradicts(b),
                        "contradictory traits {a:?} & {b:?} on actor {id}"
                    );
                }
            }
            heights.insert((prof.silhouette.height_scale * 100.0) as i32);
            crises.insert(prof.crisis as u8);
            props.insert(prof.silhouette.prop as u8);
        }
        assert!(
            heights.len() >= 10,
            "expected diverse heights across 64 citizens"
        );
        assert!(
            crises.len() >= 4,
            "expected diverse crisis reactions across 64 citizens"
        );
        assert!(
            props.len() >= 5,
            "expected diverse carried props across 64 citizens"
        );
    }

    #[test]
    fn role_wardrobe_distinguishes_police_medic_raider_and_citizens() {
        let cop = role_wardrobe("police", None).expect("police must have uniform");
        assert!(cop.has_police_cap && cop.has_badge && cop.has_duty_belt);
        assert_eq!(cop.headwear, HeadwearStyle::PoliceCap);
        assert!(
            cop.shirt[2] > cop.shirt[0],
            "police shirt must be navy blue"
        );
        let med = role_wardrobe("citizen", Some("Clinic Medic")).expect("medic must have coat");
        assert!(!med.has_police_cap);
        assert_eq!(med.chest_gear, ChestGearStyle::MedicCross);
        assert!(med.shirt[0] > 0.85);
        let baker = role_wardrobe("citizen", Some("Town Baker")).expect("baker must have wardrobe");
        assert_eq!(baker.headwear, HeadwearStyle::BakerToque);
        assert_eq!(baker.waist_gear, WaistGearStyle::Apron);
        let farmer =
            role_wardrobe("citizen", Some("River Farmer")).expect("farmer must have wardrobe");
        assert_eq!(farmer.headwear, HeadwearStyle::StrawHat);
        let mech =
            role_wardrobe("citizen", Some("Garage Mechanic")).expect("mechanic must have wardrobe");
        assert_eq!(mech.headwear, HeadwearStyle::WorkCap);
        assert_eq!(mech.waist_gear, WaistGearStyle::ToolBelt);
        assert!(role_wardrobe("raider", None).is_some());
        assert!(role_wardrobe("citizen", None).is_none());

        let mut acc_hits = 0usize;
        for id in 1..=64u64 {
            let (h, c, _) = civilian_accessories(ActorId(id), 4242);
            if h != HeadwearStyle::None || c != ChestGearStyle::None {
                acc_hits += 1;
            }
        }
        assert!(
            (15..=48).contains(&acc_hits),
            "expected natural civilian accessory spread, got {acc_hits}/64"
        );
    }
}
