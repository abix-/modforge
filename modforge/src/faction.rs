//! Factions as data (topside design.md "Factions and relationships"):
//! who exists, what kind they are, and how any two stand to each
//! other. Neutrals belong to no faction (operator-locked: "neutral
//! npcs shouldnt be part of factions"), so an actor's faction is an
//! `Option`. The one question the rest of the game asks is
//! `relation(a, b)`; what changes a relation (kills, trade, raids)
//! lands with the acts.

use std::collections::BTreeMap;

use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};

use crate::ram_index::DefStore;

/// Return the first destination with capacity and an anchor within
/// reach of the arrival.
pub fn first_reachable_destination<'a>(
    arrival: (f32, f32),
    reach: f32,
    destinations: impl IntoIterator<Item = (usize, usize, &'a [(f32, f32)])>,
) -> Option<usize> {
    let reach_squared = reach * reach;
    destinations
        .into_iter()
        .find(|(_, capacity, anchors)| {
            *capacity > 0
                && anchors.iter().any(|anchor| {
                    let dx = arrival.0 - anchor.0;
                    let dy = arrival.1 - anchor.1;
                    dx * dx + dy * dy <= reach_squared
                })
        })
        .map(|(index, _, _)| index)
}

/// What a faction wants (design.md): hostile ones want your stuff,
/// builders want to grow, and the player's is yours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum FactionKind {
    Hostile,
    Builder,
    Player,
}

/// One faction, read from a game's content (topside's
/// content/factions.yaml).
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FactionDef {
    pub name: String,
    pub kind: FactionKind,
}

/// How two factions stand to each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relation {
    Hostile,
    Neutral,
    Friendly,
}

/// The registered factions and the table between them.
#[derive(Debug, Default)]
pub struct FactionRegistry {
    store: DefStore<FactionDef>,
    /// Pairs stored with the names in sorted order, so (a, b) and
    /// (b, a) are one entry.
    relations: FxHashMap<(String, String), Relation>,
}

impl FactionRegistry {
    /// Register a faction. Its starting relations follow from kind:
    /// hostile factions are hostile to everyone; everyone else starts
    /// neutral.
    pub fn register(&mut self, def: FactionDef) -> Result<(), String> {
        if self.store.contains(&def.name) {
            return Err(format!("faction '{}' registered twice", def.name));
        }
        for other in self.store.iter() {
            let relation = if def.kind == FactionKind::Hostile || other.kind == FactionKind::Hostile
            {
                Relation::Hostile
            } else {
                Relation::Neutral
            };
            self.relations
                .insert(Self::key(&def.name, &other.name), relation);
        }
        let name = def.name.clone();
        self.store.insert("faction", name, def).map(|_| ())
    }

    pub fn def(&self, name: &str) -> Option<&FactionDef> {
        self.store.get(name)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.store.iter().map(|d| d.name.as_str())
    }

    fn key(a: &str, b: &str) -> (String, String) {
        if a <= b {
            (a.to_string(), b.to_string())
        } else {
            (b.to_string(), a.to_string())
        }
    }

    /// How `a` stands to `b`. A neutral (None) is neutral to everyone
    /// and everyone to them; a faction is friendly to itself; two
    /// registered factions read the table.
    pub fn relation(&self, a: Option<&str>, b: Option<&str>) -> Relation {
        match (a, b) {
            (Some(a), Some(b)) if a == b => Relation::Friendly,
            (Some(a), Some(b)) => self
                .relations
                .get(&Self::key(a, b))
                .copied()
                .unwrap_or(Relation::Neutral),
            _ => Relation::Neutral,
        }
    }

    /// Set how two factions stand. Errors on an unregistered name.
    pub fn set_relation(&mut self, a: &str, b: &str, relation: Relation) -> Result<(), String> {
        for name in [a, b] {
            if self.def(name).is_none() {
                return Err(format!("faction '{name}' is not registered"));
            }
        }
        if a != b {
            self.relations.insert(Self::key(a, b), relation);
        }
        Ok(())
    }

    /// Whether `a` attacks `b` on sight.
    pub fn hostile(&self, a: Option<&str>, b: Option<&str>) -> bool {
        self.relation(a, b) == Relation::Hostile
    }
}

// ---------------------------------------------------------------------------
// Factions 1..2: symmetric living bunkers, businesses, rare resources,
// rival wall-breaks, and overwhelming alien deterrence
// ---------------------------------------------------------------------------

/// A business run by any faction (player bunker, rival bunker, or alien).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Business {
    pub name: String,
    pub produces: String,
    pub rate_per_day: u32,
    pub trades_for: String,
}

/// A scarce rare resource node that drives competition, trade, and conflict.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResourceNode {
    pub id: u64,
    pub resource: String,
    pub at: [f32; 2],
    pub owner: Option<String>,
    pub yield_per_day: u32,
    pub contested_by: Vec<String>,
}

/// Strategic goal pursued by a living faction (todo Factions 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FactionGoal {
    ExpandIndustry,
    DominateResources,
    UncoverShow,
    FortifyDeep,
    ConquerRivals,
    ServeAliens,
}

/// Active trade route exchanging goods between two allied or trading factions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeRoute {
    pub from: String,
    pub to: String,
    pub sends: String,
    pub receives: String,
    pub qty: u32,
}

/// Symmetric live state for every faction in the universe (player, rival
/// human bunkers, and alien factions all obey the exact same rules).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FactionState {
    pub name: String,
    pub is_player: bool,
    pub is_alien: bool,
    pub alive: bool,
    pub buildings: u32,
    pub tech_level: u32,
    pub research_progress: f32,
    /// Industrial & military strength (built up through buildings, tech, resources).
    pub strength: f32,
    /// 0.0..=1.0: how close this faction is to uncovering the alien TV show.
    pub show_awareness: f32,
    /// True once this faction has literally breached the set wall.
    pub wall_breached: bool,
    #[serde(default)]
    pub goal: Option<FactionGoal>,
    /// Living garrison fighters drawing conserved food, water, ammo, and power (Emergence 4).
    #[serde(default = "default_garrison")]
    pub garrison: u32,
    /// 0.2..=1.0 combat readiness derived from conserved supply upkeep (Emergence 4).
    #[serde(default = "default_readiness")]
    pub readiness: f32,
    pub stockpile: BTreeMap<String, u32>,
    pub businesses: Vec<Business>,
}

fn default_garrison() -> u32 {
    4
}

fn default_readiness() -> f32 {
    1.0
}

impl FactionState {
    pub fn new(name: impl Into<String>, is_player: bool, is_alien: bool) -> Self {
        let mut stockpile = BTreeMap::new();
        let garrison = if is_alien { 12 } else { 4 };
        stockpile.insert("food".to_string(), garrison * 4);
        stockpile.insert("water".to_string(), garrison * 4);
        stockpile.insert("ammo".to_string(), garrison * 3);
        Self {
            name: name.into(),
            is_player,
            is_alien,
            alive: true,
            buildings: 1,
            tech_level: if is_alien { 5 } else { 1 },
            research_progress: 0.0,
            strength: if is_alien { 100.0 } else { 10.0 },
            show_awareness: if is_alien { 1.0 } else { 0.0 },
            wall_breached: is_alien,
            goal: Some(if is_alien {
                FactionGoal::ServeAliens
            } else {
                FactionGoal::ExpandIndustry
            }),
            garrison,
            readiness: 1.0,
            stockpile,
            businesses: Vec::new(),
        }
    }

    pub fn add_resource(&mut self, name: &str, amount: u32) {
        *self.stockpile.entry(name.to_string()).or_default() += amount;
    }

    pub fn resource_count(&self, name: &str) -> u32 {
        self.stockpile.get(name).copied().unwrap_or(0)
    }

    /// Consume daily conserved supplies (`food`, `water`, `ammo`) for the living
    /// garrison (Emergence 4). Starving or out-of-ammo factions drop readiness.
    pub fn consume_garrison_upkeep(&mut self) -> f32 {
        let need = self.garrison.max(1);
        let mut met = 0.0f32;
        for good in ["food", "water", "ammo"] {
            let slot = self.stockpile.entry(good.to_string()).or_default();
            let take = (*slot).min(need);
            *slot -= take;
            met += (take as f32) / (need as f32);
        }
        self.readiness = (0.2 + (met / 3.0) * 0.8).clamp(0.2, 1.0);
        self.readiness
    }

    /// Real combat power scaled by conserved supply readiness (Emergence 4).
    pub fn effective_combat_power(&self) -> f32 {
        self.strength * self.readiness
    }

    /// Recompute strength from buildings, tech, and rare resources (same formula for everyone).
    pub fn recompute_strength(&mut self) {
        let rare: u32 = self.stockpile.values().sum();
        let base = if self.is_alien { 60.0 } else { 5.0 };
        self.strength = base
            + self.buildings as f32 * 4.0
            + self.tech_level as f32 * 12.0
            + (rare as f32).sqrt() * 2.0;
    }
}

/// Consequence of a faction growing too loud or breaching the wall too early.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum DeterrenceEvent {
    RivalBreachedWall {
        faction: String,
    },
    OverwhelmingStrike {
        target: String,
        attacker_strength: f32,
        defender_strength: f32,
        wiped_out: bool,
    },
    ResourceContested {
        node_id: u64,
        resource: String,
        challenger: String,
        holder: Option<String>,
    },
    BunkerAssault {
        attacker: String,
        defender: String,
        breached: bool,
        looted: u32,
    },
    TreatySigned {
        a: String,
        b: String,
        kind: TreatyKind,
    },
}

/// Diplomatic agreement between any two living factions (todo Factions 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TreatyKind {
    TradePact,
    Alliance,
    NonAggression,
    War,
}

/// Universal law enforceable by any society (human town, bunker, or alien world).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LawKind {
    NoTheft,
    NoRobotDamage,
    LifeSacred,
    NoWallBreach,
    PayRent,
    NoContraband,
}

/// Which real in-world force enforces a law in a given society.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnforcerKind {
    TownPolice,
    BunkerGarrison,
    DefenseDrones,
    BountyHunters,
    AlienSecurity,
    MobJustice,
    None,
}

/// Who a given law protects in a society's jurisdiction (DRY across human
/// towns, rival bunkers, and alien worlds: alien law can protect only aliens
/// while allowing human poaching, and human law can protect only humans while
/// allowing alien poaching, until amended by political power).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProtectedClass {
    AllSapients,
    Species(String),
    CitizensOnly,
}

impl Default for ProtectedClass {
    fn default() -> Self {
        Self::AllSapients
    }
}

impl ProtectedClass {
    pub fn covers(&self, victim_species: &str, victim_faction: Option<&str>, ruler: &str) -> bool {
        match self {
            ProtectedClass::AllSapients => true,
            ProtectedClass::Species(s) => s.eq_ignore_ascii_case(victim_species),
            ProtectedClass::CitizensOnly => victim_faction == Some(ruler),
        }
    }
}

/// One live, mutable law on a society's books (can be enacted, modified, or repealed).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LawEntry {
    pub law: LawKind,
    #[serde(default)]
    pub protects: ProtectedClass,
    pub bounty: u32,
    pub enforcer: EnforcerKind,
}

/// Concrete enforcement response issued when a society's live law is broken.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EnforcementOrder {
    pub society: String,
    pub offender: String,
    pub law: LawKind,
    pub bounty: u32,
    pub enforcer: EnforcerKind,
    pub response_strength: f32,
}

/// Playable public offices in ANY society (Guild 1: The Guild 2 style,
/// shared DRY across human towns, rival bunkers, and alien civilizations).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum OfficeKind {
    GuardCaptain,
    Judge,
    Treasurer,
    Mayor,
}

/// Real living actor holding a public office inside a `Government`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OfficeHolder {
    pub office: OfficeKind,
    pub holder_name: String,
    pub faction: String,
    /// Positive = biased toward acquittal/leniency via bribes; negative = harsh.
    pub bribe_bias: f32,
}

/// Evidence (real or forged) filed against an actor/faction for a trial.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Evidence {
    pub id: u64,
    pub accuser: String,
    pub accused: String,
    pub law: LawKind,
    pub strength: f32,
    pub forged: bool,
}

/// Outcome of a public trial presided over by the society's `Judge`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrialVerdict {
    Acquitted,
    Fined(u32),
    Exiled,
    Outlawed,
}

/// Mutable government & law-enforcement state of ANY society (human town,
/// rival bunker, or alien civilization). Any faction can fund/defund its
/// enforcers, change its laws, hold public offices, bribe judges, run trials,
/// or overthrow/elect a new ruler.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Government {
    pub society: String,
    pub ruler: String,
    pub laws: Vec<LawEntry>,
    /// 0.0 (defunded/collapsed) to 2.0 (martial-law funded).
    pub enforcer_funding: f32,
    /// 0.0..=1.0: low legitimacy opens the society to coups or elections.
    pub legitimacy: f32,
    /// 0.0..=0.5: society tax rate controlled by `Treasurer` / `Mayor` (Guild 1).
    #[serde(default = "default_tax_rate")]
    pub tax_rate: f32,
    /// Public offices held by living actors (Guild 1).
    #[serde(default)]
    pub offices: BTreeMap<OfficeKind, OfficeHolder>,
    /// Filed evidence awaiting trial (Guild 1).
    #[serde(default)]
    pub docket: Vec<Evidence>,
}

fn default_tax_rate() -> f32 {
    0.10
}

impl Government {
    pub fn town_default(society: impl Into<String>, ruler: impl Into<String>) -> Self {
        let ruler_s = ruler.into();
        let mut offices = BTreeMap::new();
        offices.insert(
            OfficeKind::Mayor,
            OfficeHolder {
                office: OfficeKind::Mayor,
                holder_name: "Mayor Hale".into(),
                faction: ruler_s.clone(),
                bribe_bias: 0.0,
            },
        );
        offices.insert(
            OfficeKind::Judge,
            OfficeHolder {
                office: OfficeKind::Judge,
                holder_name: "Judge Vance".into(),
                faction: ruler_s.clone(),
                bribe_bias: 0.0,
            },
        );
        offices.insert(
            OfficeKind::GuardCaptain,
            OfficeHolder {
                office: OfficeKind::GuardCaptain,
                holder_name: "Sheriff Mercer".into(),
                faction: ruler_s.clone(),
                bribe_bias: 0.0,
            },
        );
        offices.insert(
            OfficeKind::Treasurer,
            OfficeHolder {
                office: OfficeKind::Treasurer,
                holder_name: "Clerk Boone".into(),
                faction: ruler_s.clone(),
                bribe_bias: 0.0,
            },
        );
        Self {
            society: society.into(),
            ruler: ruler_s,
            laws: vec![
                LawEntry {
                    law: LawKind::LifeSacred,
                    protects: ProtectedClass::Species("human".into()),
                    bounty: 1200,
                    enforcer: EnforcerKind::TownPolice,
                },
                LawEntry {
                    law: LawKind::NoTheft,
                    protects: ProtectedClass::AllSapients,
                    bounty: 150,
                    enforcer: EnforcerKind::TownPolice,
                },
                LawEntry {
                    law: LawKind::PayRent,
                    protects: ProtectedClass::AllSapients,
                    bounty: 50,
                    enforcer: EnforcerKind::TownPolice,
                },
            ],
            enforcer_funding: 1.0,
            legitimacy: 0.8,
            tax_rate: 0.10,
            offices,
            docket: Vec::new(),
        }
    }

    pub fn alien_default(society: impl Into<String>, ruler: impl Into<String>) -> Self {
        let ruler_s = ruler.into();
        let mut offices = BTreeMap::new();
        offices.insert(
            OfficeKind::Mayor,
            OfficeHolder {
                office: OfficeKind::Mayor,
                holder_name: "Chair Vex".into(),
                faction: ruler_s.clone(),
                bribe_bias: 0.0,
            },
        );
        offices.insert(
            OfficeKind::Judge,
            OfficeHolder {
                office: OfficeKind::Judge,
                holder_name: "Arbiter Korr".into(),
                faction: ruler_s.clone(),
                bribe_bias: 0.0,
            },
        );
        offices.insert(
            OfficeKind::GuardCaptain,
            OfficeHolder {
                office: OfficeKind::GuardCaptain,
                holder_name: "Warden Zyl".into(),
                faction: ruler_s.clone(),
                bribe_bias: 0.0,
            },
        );
        offices.insert(
            OfficeKind::Treasurer,
            OfficeHolder {
                office: OfficeKind::Treasurer,
                holder_name: "Factor Orin".into(),
                faction: ruler_s.clone(),
                bribe_bias: 0.0,
            },
        );
        Self {
            society: society.into(),
            ruler: ruler_s,
            laws: vec![
                LawEntry {
                    law: LawKind::LifeSacred,
                    protects: ProtectedClass::Species("alien".into()),
                    bounty: 5000,
                    enforcer: EnforcerKind::AlienSecurity,
                },
                LawEntry {
                    law: LawKind::NoWallBreach,
                    protects: ProtectedClass::AllSapients,
                    bounty: 800,
                    enforcer: EnforcerKind::AlienSecurity,
                },
                LawEntry {
                    law: LawKind::NoRobotDamage,
                    protects: ProtectedClass::AllSapients,
                    bounty: 250,
                    enforcer: EnforcerKind::DefenseDrones,
                },
                LawEntry {
                    law: LawKind::NoTheft,
                    protects: ProtectedClass::CitizensOnly,
                    bounty: 120,
                    enforcer: EnforcerKind::DefenseDrones,
                },
            ],
            enforcer_funding: 1.4,
            legitimacy: 0.75,
            tax_rate: 0.15,
            offices,
            docket: Vec::new(),
        }
    }

    /// Run for a public office; wins if `votes > incumbent_votes`. Winning `Mayor`
    /// transfers rulership of the society symmetrically (Guild 1).
    pub fn run_for_office(
        &mut self,
        office: OfficeKind,
        candidate: &str,
        faction: &str,
        votes: u32,
        incumbent_votes: u32,
    ) -> bool {
        if votes <= incumbent_votes {
            return false;
        }
        self.offices.insert(
            office,
            OfficeHolder {
                office,
                holder_name: candidate.to_string(),
                faction: faction.to_string(),
                bribe_bias: 0.0,
            },
        );
        if office == OfficeKind::Mayor {
            self.ruler = faction.to_string();
        }
        true
    }

    /// Set society tax rate (only the `Treasurer` or `Mayor`/`ruler` may change taxes).
    pub fn set_tax_rate(&mut self, actor_faction: &str, rate: f32) -> bool {
        let allowed = self.ruler == actor_faction
            || self
                .offices
                .get(&OfficeKind::Treasurer)
                .is_some_and(|o| o.faction == actor_faction)
            || self
                .offices
                .get(&OfficeKind::Mayor)
                .is_some_and(|o| o.faction == actor_faction);
        if !allowed {
            return false;
        }
        self.tax_rate = rate.clamp(0.0, 0.5);
        true
    }

    /// Bribe an office holder to bias their decisions (e.g. Judge leniency).
    pub fn bribe_official(&mut self, office: OfficeKind, credits: u32) -> bool {
        if let Some(holder) = self.offices.get_mut(&office) {
            holder.bribe_bias = (holder.bribe_bias + (credits as f32) / 500.0).clamp(-2.0, 2.0);
            self.legitimacy = (self.legitimacy - 0.05).max(0.1);
            return true;
        }
        false
    }

    /// Blackmail an office holder using dirt/evidence, forcing strong bias or resignation.
    pub fn blackmail_official(
        &mut self,
        office: OfficeKind,
        blackmailer_faction: &str,
        force_resign: bool,
    ) -> bool {
        if let Some(holder) = self.offices.get_mut(&office) {
            if force_resign {
                holder.holder_name = format!("{blackmailer_faction} Appointee");
                holder.faction = blackmailer_faction.to_string();
                holder.bribe_bias = 1.5;
                if office == OfficeKind::Mayor {
                    self.ruler = blackmailer_faction.to_string();
                }
            } else {
                holder.bribe_bias = 1.8;
            }
            self.legitimacy = (self.legitimacy - 0.12).max(0.05);
            return true;
        }
        false
    }

    /// Spy on `target` inside this society to uncover real actionable `Evidence`.
    pub fn spy_for_evidence(
        &mut self,
        spy_faction: &str,
        target: &str,
        seed: u64,
    ) -> Option<Evidence> {
        let roll = crate::roll::salted_index(seed ^ (self.docket.len() as u64), 0x591, 3);
        if roll == 0 {
            return None;
        }
        let law = match roll {
            1 => LawKind::NoTheft,
            _ => LawKind::NoContraband,
        };
        let strength = 0.7 + (crate::roll::salted_index(seed, 0x592, 9) as f32) * 0.1;
        let id = self.file_evidence(spy_faction, target, law, strength, false);
        self.docket.iter().find(|e| e.id == id).cloned()
    }

    /// Arson sabotage against a target's physical `MatterProps` (DRY chemistry
    /// link: ignites flammable buildings/workshops and triggers `NoTheft`/`LifeSacred`
    /// enforcement if caught!).
    pub fn arson_sabotage(
        &mut self,
        saboteur: &str,
        target_matter: &mut crate::chemistry::MatterProps,
        caught: bool,
    ) -> (bool, Option<EnforcementOrder>) {
        let reactions = target_matter.apply(crate::chemistry::Stimulus::Heat(280.0), false);
        let ignited =
            reactions.contains(&crate::chemistry::Reaction::Ignited) || target_matter.burning;
        let order = if caught && self.enforcer_funding > 0.05 {
            self.laws
                .iter()
                .find(|l| l.law == LawKind::NoTheft)
                .map(|entry| EnforcementOrder {
                    society: self.society.clone(),
                    offender: saboteur.to_string(),
                    law: LawKind::NoTheft,
                    bounty: entry.bounty * 2,
                    enforcer: entry.enforcer,
                    response_strength: self.enforcer_funding,
                })
        } else {
            None
        };
        (ignited, order)
    }

    /// File real or forged evidence onto the society's trial docket.
    pub fn file_evidence(
        &mut self,
        accuser: &str,
        accused: &str,
        law: LawKind,
        strength: f32,
        forged: bool,
    ) -> u64 {
        let id = self.docket.len() as u64 + 1;
        self.docket.push(Evidence {
            id,
            accuser: accuser.to_string(),
            accused: accused.to_string(),
            law,
            strength: strength.clamp(0.1, 2.0),
            forged,
        });
        id
    }

    /// Preside over a trial for `accused` using filed evidence, Judge faction loyalty,
    /// and accumulated bribes (Guild 1).
    pub fn run_trial(&mut self, accused: &str, defender_bribe: u32) -> TrialVerdict {
        let case_strength: f32 = self
            .docket
            .iter()
            .filter(|e| e.accused == accused)
            .map(|e| e.strength)
            .sum();
        self.docket.retain(|e| e.accused != accused);
        if case_strength <= 0.0 {
            return TrialVerdict::Acquitted;
        }
        let judge_bias = self.offices.get(&OfficeKind::Judge).map_or(0.0, |j| {
            let loyalty = if j.faction == accused { 1.2 } else { 0.0 };
            j.bribe_bias + loyalty
        });
        let bribe_relief = (defender_bribe as f32) / 600.0 + judge_bias;
        let score = case_strength - bribe_relief;
        if score <= 0.3 {
            TrialVerdict::Acquitted
        } else if score <= 1.0 {
            TrialVerdict::Fined((score * 500.0).round() as u32)
        } else if score <= 1.8 {
            TrialVerdict::Exiled
        } else {
            TrialVerdict::Outlawed
        }
    }

    /// Enact or update a law (only the current ruler may legislate).
    pub fn enact_law(&mut self, actor: &str, entry: LawEntry) -> bool {
        if self.ruler != actor {
            return false;
        }
        self.laws.retain(|l| l.law != entry.law);
        self.laws.push(entry);
        true
    }

    /// Repeal a law from this society's books (only the current ruler may legislate).
    pub fn repeal_law(&mut self, actor: &str, law: LawKind) -> bool {
        if self.ruler != actor {
            return false;
        }
        let before = self.laws.len();
        self.laws.retain(|l| l.law != law);
        self.laws.len() < before
    }

    /// Amend who an existing law protects (e.g. expanding alien `LifeSacred` from
    /// `Species("alien")` to `AllSapients` to outlaw human poaching).
    pub fn amend_protected_class(
        &mut self,
        actor: &str,
        law: LawKind,
        protects: ProtectedClass,
    ) -> bool {
        if self.ruler != actor {
            return false;
        }
        if let Some(entry) = self.laws.iter_mut().find(|l| l.law == law) {
            entry.protects = protects;
            return true;
        }
        false
    }

    /// Adjust enforcer funding (defunding to 0.0 collapses enforcement).
    pub fn adjust_funding(&mut self, delta: f32) {
        self.enforcer_funding = (self.enforcer_funding + delta).clamp(0.0, 2.0);
    }

    /// Replace the governing faction via election, buyout, or overthrow.
    pub fn seize(&mut self, challenger: impl Into<String>, new_legitimacy: f32) {
        self.ruler = challenger.into();
        self.legitimacy = new_legitimacy.clamp(0.1, 1.0);
    }
}

/// Recorded violation and bounty posted by a society (human or alien).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CrimeRecord {
    pub society: String,
    pub offender: String,
    pub law: LawKind,
    pub bounty_credits: u32,
    pub day: u32,
}

/// Active diplomatic treaty between two factions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Treaty {
    pub a: String,
    pub b: String,
    pub kind: TreatyKind,
    pub since_day: u32,
}

/// Symmetric multi-faction strategic layer: rival bunkers and alien factions
/// build, research, run businesses, trade, contest rare resources, breach the
/// wall, and face overwhelming alien deterrence under the same rules as the player.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FactionWorld {
    pub day: u32,
    pub factions: BTreeMap<String, FactionState>,
    pub nodes: Vec<ResourceNode>,
    /// Active diplomatic treaties between factions (todo Factions 3).
    #[serde(default)]
    pub treaties: Vec<Treaty>,
    /// Active trade embargoes `(imposer, target)` blocking legal trade routes.
    #[serde(default)]
    pub embargoes: Vec<(String, String)>,
    /// Active trade routes exchanging resources between factions.
    #[serde(default)]
    pub trade_routes: Vec<TradeRoute>,
    /// Universal crime & bounty ledger across all societies (human and alien).
    #[serde(default)]
    pub crimes: Vec<CrimeRecord>,
    /// Live mutable governments & law codes per society (human town, bunker, alien world).
    #[serde(default)]
    pub governments: BTreeMap<String, Government>,
    /// Strength an alien security strike brings to bear against an early breach.
    pub alien_strike_force: f32,
}

impl FactionWorld {
    pub fn add_faction(&mut self, state: FactionState) {
        self.factions.insert(state.name.clone(), state);
    }

    /// Sign or update a diplomatic treaty between two living factions (todo Factions 3).
    pub fn sign_treaty(&mut self, a: &str, b: &str, kind: TreatyKind) -> Option<DeterrenceEvent> {
        if a == b || !self.factions.contains_key(a) || !self.factions.contains_key(b) {
            return None;
        }
        let (x, y) = if a <= b {
            (a.to_string(), b.to_string())
        } else {
            (b.to_string(), a.to_string())
        };
        self.treaties.retain(|t| !(t.a == x && t.b == y));
        self.treaties.push(Treaty {
            a: x.clone(),
            b: y.clone(),
            kind,
            since_day: self.day,
        });
        Some(DeterrenceEvent::TreatySigned { a: x, b: y, kind })
    }

    pub fn treaty_between(&self, a: &str, b: &str) -> Option<TreatyKind> {
        let (x, y) = if a <= b { (a, b) } else { (b, a) };
        self.treaties
            .iter()
            .find(|t| t.a == x && t.b == y)
            .map(|t| t.kind)
    }

    /// Enforce `law` in `society` against `offender` for a victim of `victim_species`
    /// and `victim_faction`, respecting that society's live `ProtectedClass` scope.
    pub fn enforce_law_for_victim(
        &mut self,
        society: &str,
        offender: &str,
        victim_species: &str,
        victim_faction: Option<&str>,
        law: LawKind,
    ) -> Option<EnforcementOrder> {
        let gov = self
            .governments
            .entry(society.to_string())
            .or_insert_with(|| {
                if society.contains("alien") {
                    Government::alien_default(society, society)
                } else {
                    Government::town_default(society, "settlers")
                }
            });
        if gov.enforcer_funding <= 0.05 {
            return None;
        }
        let entry = gov.laws.iter().find(|l| l.law == law)?.clone();
        if entry.enforcer == EnforcerKind::None
            || !entry
                .protects
                .covers(victim_species, victim_faction, &gov.ruler)
        {
            return None;
        }
        let funding = gov.enforcer_funding;
        self.crimes.push(CrimeRecord {
            society: society.to_string(),
            offender: offender.to_string(),
            law,
            bounty_credits: entry.bounty,
            day: self.day,
        });
        Some(EnforcementOrder {
            society: society.to_string(),
            offender: offender.to_string(),
            law,
            bounty: entry.bounty,
            enforcer: entry.enforcer,
            response_strength: funding,
        })
    }

    /// Simulate one day of autonomous individual NPC agency (`Thief`, `Poacher`,
    /// `Smuggler`, `Vigilante`) across human and alien societies using each
    /// society's live `Government` and `ProtectedClass` laws (zero monoliths).
    pub fn step_dispositions(
        &mut self,
        seed: u64,
        actors: &[(String, String, String, crate::actor::Disposition)],
    ) -> Vec<EnforcementOrder> {
        let mut orders = Vec::new();
        for (idx, (society, actor_name, species, disp)) in actors.iter().enumerate() {
            let roll = crate::roll::salted_index(seed ^ (self.day as u64), idx as u64 + 1, 5);
            if roll != 0 {
                continue;
            }
            match disp {
                crate::actor::Disposition::Thief => {
                    if let Some(o) = self.enforce_law_for_victim(
                        society,
                        actor_name,
                        species,
                        None,
                        LawKind::NoTheft,
                    ) {
                        orders.push(o);
                    }
                }
                crate::actor::Disposition::Poacher => {
                    let target_species = if species == "alien" { "human" } else { "alien" };
                    if let Some(o) = self.enforce_law_for_victim(
                        society,
                        actor_name,
                        target_species,
                        None,
                        LawKind::LifeSacred,
                    ) {
                        orders.push(o);
                    }
                }
                crate::actor::Disposition::Smuggler => {
                    if let Some(o) = self.enforce_law_for_victim(
                        society,
                        actor_name,
                        species,
                        None,
                        LawKind::NoContraband,
                    ) {
                        orders.push(o);
                    }
                }
                _ => {}
            }
        }
        orders
    }

    /// Convenience wrapper assuming a protected victim of the society's default species.
    pub fn enforce_law(
        &mut self,
        society: &str,
        offender: &str,
        law: LawKind,
    ) -> Option<EnforcementOrder> {
        let default_species = if society.contains("alien") {
            "alien"
        } else {
            "human"
        };
        self.enforce_law_for_victim(society, offender, default_species, None, law)
    }

    /// Record a violation in `society`, posting a bounty proportional to severity.
    pub fn report_crime(&mut self, society: &str, offender: &str, law: LawKind) -> u32 {
        let bounty = match law {
            LawKind::PayRent => 40,
            LawKind::NoTheft | LawKind::NoContraband => 120,
            LawKind::NoRobotDamage => 250,
            LawKind::NoWallBreach => 800,
            LawKind::LifeSacred => 5000,
        };
        self.crimes.push(CrimeRecord {
            society: society.to_string(),
            offender: offender.to_string(),
            law,
            bounty_credits: bounty,
            day: self.day,
        });
        bounty
    }

    /// Total active bounty on `offender` in `society`.
    pub fn bounty_on(&self, society: &str, offender: &str) -> u32 {
        self.crimes
            .iter()
            .filter(|c| c.society == society && c.offender == offender)
            .map(|c| c.bounty_credits)
            .sum()
    }

    /// Combined strength of `leader` plus all living factions with an `Alliance` treaty.
    pub fn coalition_strength(&self, leader: &str) -> f32 {
        let base = self
            .factions
            .get(leader)
            .filter(|f| f.alive)
            .map_or(0.0, |f| f.strength);
        let allies: f32 = self
            .factions
            .values()
            .filter(|f| {
                f.alive
                    && f.name != leader
                    && self.treaty_between(leader, &f.name) == Some(TreatyKind::Alliance)
            })
            .map(|f| f.strength * 0.75)
            .sum();
        base + allies
    }

    /// Impose a trade embargo blocking legal trade routes between `imposer` and `target`.
    pub fn impose_embargo(&mut self, imposer: &str, target: &str) {
        let pair = (imposer.to_string(), target.to_string());
        if !self.embargoes.contains(&pair) {
            self.embargoes.push(pair);
        }
    }

    pub fn is_embargoed(&self, a: &str, b: &str) -> bool {
        self.embargoes
            .iter()
            .any(|(x, y)| (x == a && y == b) || (x == b && y == a))
    }

    /// Run daily resource exchanges across all active trade routes between living factions.
    pub fn step_trade(&mut self) {
        let routes = self.trade_routes.clone();
        for r in routes {
            if self.is_embargoed(&r.from, &r.to) {
                continue;
            }
            let can_from = self
                .factions
                .get(&r.from)
                .is_some_and(|f| f.alive && f.resource_count(&r.sends) >= r.qty);
            let can_to = self
                .factions
                .get(&r.to)
                .is_some_and(|f| f.alive && f.resource_count(&r.receives) >= r.qty);
            if can_from && can_to {
                if let Some(a) = self.factions.get_mut(&r.from) {
                    *a.stockpile.entry(r.sends.clone()).or_default() -= r.qty;
                    a.add_resource(&r.receives, r.qty);
                }
                if let Some(b) = self.factions.get_mut(&r.to) {
                    *b.stockpile.entry(r.receives.clone()).or_default() -= r.qty;
                    b.add_resource(&r.sends, r.qty);
                }
            }
        }
    }

    /// Send emergency aid to a rival faction (e.g., after a storm hits them),
    /// boosting their stockpile and locking in an Alliance treaty (todo Factions 3).
    pub fn aid_faction(
        &mut self,
        helper: &str,
        target: &str,
        resource: &str,
        qty: u32,
    ) -> Option<DeterrenceEvent> {
        if helper == target || qty == 0 {
            return None;
        }
        let target_alive = self.factions.get(target).is_some_and(|f| f.alive);
        if !target_alive {
            return None;
        }
        if let Some(t) = self.factions.get_mut(target) {
            t.add_resource(resource, qty);
            t.recompute_strength();
        }
        self.sign_treaty(helper, target, TreatyKind::Alliance)
    }

    /// Credit a completed physical delivery into a faction's conserved stockpile (Emergence 4).
    pub fn supply_from_delivery(&mut self, faction: &str, good: &str, qty: u32) -> bool {
        if let Some(f) = self.factions.get_mut(faction) {
            if f.alive {
                f.add_resource(good, qty);
                return true;
            }
        }
        false
    }

    /// Launch a bunker assault from `attacker` against `defender` (todo Bunker 2).
    pub fn assault_bunker(
        &mut self,
        attacker: &str,
        defender: &str,
        defender_bunker: &mut crate::bunker::BunkerComplex,
    ) -> Option<DeterrenceEvent> {
        let atk_str = self
            .factions
            .get(attacker)
            .filter(|f| f.alive)?
            .effective_combat_power();
        let def_str = self
            .factions
            .get(defender)
            .filter(|f| f.alive)?
            .effective_combat_power();
        let outcome = defender_bunker.resolve_assault(attacker, atk_str, def_str);
        let mut looted = 0u32;
        if outcome.breached {
            let stolen: Vec<(String, u32)> = self
                .factions
                .get_mut(defender)
                .map(|d| {
                    d.stockpile
                        .iter_mut()
                        .map(|(k, v)| {
                            let take = ((*v as f32) * outcome.loot_share).floor() as u32;
                            *v = v.saturating_sub(take);
                            (k.clone(), take)
                        })
                        .collect()
                })
                .unwrap_or_default();
            if let Some(a) = self.factions.get_mut(attacker) {
                for (k, qty) in stolen {
                    looted += qty;
                    a.add_resource(&k, qty);
                }
            }
        }
        Some(DeterrenceEvent::BunkerAssault {
            attacker: attacker.to_string(),
            defender: defender.to_string(),
            breached: outcome.breached,
            looted,
        })
    }

    /// Advance one simulated day for every living faction (player + rivals + aliens).
    pub fn step_day(&mut self, seed: u64) -> Vec<DeterrenceEvent> {
        self.day += 1;
        let mut events = Vec::new();
        let names: Vec<String> = self.factions.keys().cloned().collect();

        // 1. Harvest owned rare resource nodes & run businesses.
        for node in &self.nodes {
            if let Some(ref owner) = node.owner
                && let Some(f) = self.factions.get_mut(owner)
                && f.alive
            {
                f.add_resource(&node.resource, node.yield_per_day);
            }
        }
        for name in &names {
            let Some(f) = self.factions.get_mut(name) else {
                continue;
            };
            if !f.alive {
                continue;
            }
            let outputs: Vec<(String, u32)> = f
                .businesses
                .iter()
                .map(|b| (b.produces.clone(), b.rate_per_day))
                .collect();
            for (item, qty) in outputs {
                f.add_resource(&item, qty);
            }
            // Autonomous growth for non-player factions (human bunkers AND aliens).
            if !f.is_player {
                f.research_progress += 0.25 + (f.buildings as f32 * 0.05);
                if f.research_progress >= 1.0 {
                    f.research_progress -= 1.0;
                    f.tech_level += 1;
                }
                if f.stockpile.values().sum::<u32>() >= 10 {
                    f.buildings += 1;
                }
                if !f.is_alien {
                    // Rival bunkers can uncover the show too (todo Factions 2).
                    f.show_awareness = (f.show_awareness + 0.04 * f.tech_level as f32).min(1.0);
                    if f.show_awareness >= 1.0 && !f.wall_breached {
                        f.wall_breached = true;
                        events.push(DeterrenceEvent::RivalBreachedWall {
                            faction: f.name.clone(),
                        });
                    }
                }
            }
            f.consume_garrison_upkeep();
            f.recompute_strength();
        }

        // 2. Rare-resource competition: strong factions claim unowned or weaker nodes.
        let mut sorted_by_strength: Vec<(String, f32)> = self
            .factions
            .values()
            .filter(|f| f.alive && !f.is_player)
            .map(|f| (f.name.clone(), f.strength))
            .collect();
        sorted_by_strength.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        for node in &mut self.nodes {
            let holder_strength = node
                .owner
                .as_ref()
                .and_then(|o| self.factions.get(o))
                .filter(|f| f.alive)
                .map_or(0.0, |f| f.strength);
            let pick = crate::roll::salted_index(
                seed ^ self.day as u64,
                node.id,
                sorted_by_strength.len().max(1) as u64,
            ) as usize;
            if let Some((challenger, c_strength)) = sorted_by_strength.get(pick)
                && node.owner.as_deref() != Some(challenger.as_str())
                && *c_strength > holder_strength * 1.15
            {
                let prev = node.owner.clone();
                if !node.contested_by.contains(challenger) {
                    node.contested_by.push(challenger.clone());
                }
                node.owner = Some(challenger.clone());
                events.push(DeterrenceEvent::ResourceContested {
                    node_id: node.id,
                    resource: node.resource.clone(),
                    challenger: challenger.clone(),
                    holder: prev,
                });
            }
        }

        // 3. Overwhelming alien deterrence against premature wall breaches or reckless noise.
        events.extend(self.check_deterrence());
        events
    }

    /// Any human faction (player or rival) that breaches the wall or draws
    /// alien security attention before matching `alien_strike_force` suffers
    /// an overwhelming strike (todo Factions 2).
    pub fn check_deterrence(&mut self) -> Vec<DeterrenceEvent> {
        self.check_deterrence_with_blackout(false)
    }

    /// Blackout-aware deterrence: during an alien camera blackout storm (Risk 1),
    /// alien security cannot see breaches or loud expansion, opening a stealth window!
    pub fn check_deterrence_with_blackout(
        &mut self,
        camera_blackout: bool,
    ) -> Vec<DeterrenceEvent> {
        if camera_blackout {
            return Vec::new();
        }
        let strike = if self.alien_strike_force > 0.0 {
            self.alien_strike_force
        } else {
            250.0
        };
        let mut events = Vec::new();
        for f in self.factions.values_mut() {
            if !f.alive || f.is_alien {
                continue;
            }
            if f.wall_breached {
                let wiped = f.strength < strike;
                if wiped {
                    f.alive = false;
                }
                events.push(DeterrenceEvent::OverwhelmingStrike {
                    target: f.name.clone(),
                    attacker_strength: strike,
                    defender_strength: f.strength,
                    wiped_out: wiped,
                });
            }
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry() -> FactionRegistry {
        let mut reg = FactionRegistry::default();
        for (name, kind) in [
            ("player", FactionKind::Player),
            ("raiders", FactionKind::Hostile),
            ("warlords", FactionKind::Hostile),
            ("settlers", FactionKind::Builder),
        ] {
            reg.register(FactionDef {
                name: name.to_string(),
                kind,
            })
            .unwrap();
        }
        reg
    }

    #[test]
    fn hostile_factions_hate_everyone_and_builders_start_neutral() {
        let reg = registry();
        assert!(reg.hostile(Some("raiders"), Some("player")));
        assert!(reg.hostile(Some("player"), Some("raiders")), "both ways");
        assert!(
            reg.hostile(Some("raiders"), Some("warlords")),
            "hostiles fight each other"
        );
        assert_eq!(
            reg.relation(Some("settlers"), Some("player")),
            Relation::Neutral
        );
        assert_eq!(
            reg.relation(Some("raiders"), Some("raiders")),
            Relation::Friendly
        );
    }

    #[test]
    fn neutrals_belong_to_no_one_and_fight_no_one() {
        let reg = registry();
        assert_eq!(reg.relation(None, Some("raiders")), Relation::Neutral);
        assert_eq!(reg.relation(Some("raiders"), None), Relation::Neutral);
        assert_eq!(reg.relation(None, None), Relation::Neutral);
        assert!(!reg.hostile(Some("raiders"), None));
    }

    #[test]
    fn relations_can_change_and_unknown_names_are_refused() {
        let mut reg = registry();
        reg.set_relation("settlers", "player", Relation::Friendly)
            .unwrap();
        assert_eq!(
            reg.relation(Some("player"), Some("settlers")),
            Relation::Friendly
        );
        reg.set_relation("settlers", "player", Relation::Hostile)
            .unwrap();
        assert!(reg.hostile(Some("settlers"), Some("player")));
        assert!(
            reg.set_relation("settlers", "nobody", Relation::Hostile)
                .is_err()
        );
        assert!(
            reg.register(FactionDef {
                name: "raiders".to_string(),
                kind: FactionKind::Hostile
            })
            .is_err()
        );
    }

    #[test]
    fn symmetric_factions_grow_compete_breach_and_face_deterrence() {
        let mut world = FactionWorld {
            alien_strike_force: 250.0,
            ..Default::default()
        };
        let mut rival = FactionState::new("bunker_east", false, false);
        rival.businesses.push(Business {
            name: "East Salvage Co".into(),
            produces: "scrap".into(),
            rate_per_day: 12,
            trades_for: "water".into(),
        });
        let alien = FactionState::new("alien_network", false, true);
        world.add_faction(rival);
        world.add_faction(alien);
        world.nodes.push(ResourceNode {
            id: 1,
            resource: "broadcast crystal".into(),
            at: [100.0, 50.0],
            owner: None,
            yield_per_day: 5,
            contested_by: vec![],
        });

        let mut saw_contested = false;
        let mut saw_breach = false;
        let mut saw_wiped = false;
        for day in 0..20 {
            for ev in world.step_day(100 + day) {
                match ev {
                    DeterrenceEvent::ResourceContested { .. } => saw_contested = true,
                    DeterrenceEvent::RivalBreachedWall { faction } if faction == "bunker_east" => {
                        saw_breach = true
                    }
                    DeterrenceEvent::OverwhelmingStrike {
                        target,
                        wiped_out: true,
                        ..
                    } if target == "bunker_east" => saw_wiped = true,
                    _ => {}
                }
            }
        }
        assert!(saw_contested, "factions should contest rare resource nodes");
        assert!(
            saw_breach,
            "rival bunker can uncover the show and breach the wall"
        );
        assert!(
            saw_wiped,
            "breaching too early draws overwhelming alien force"
        );
        assert!(!world.factions["bunker_east"].alive);
        assert!(
            world.factions["alien_network"].tech_level > 5,
            "aliens research too"
        );

        // Diplomacy: treaties, coalition strength, and emergency aid
        let mut west = FactionState::new("bunker_west", false, false);
        west.buildings = 6;
        west.tech_level = 3;
        west.recompute_strength();
        let mut player = FactionState::new("player", true, false);
        player.strength = 40.0;
        world.add_faction(west);
        world.add_faction(player);
        assert!(
            world
                .aid_faction("player", "bunker_west", "water", 10)
                .is_some()
        );
        assert_eq!(
            world.treaty_between("player", "bunker_west"),
            Some(TreatyKind::Alliance)
        );
        assert!(world.coalition_strength("player") > 70.0);

        // Universal laws & bounties: robot damage vs. sacred alien life
        let robot_b = world.report_crime("alien_network", "player", LawKind::NoRobotDamage);
        let life_b = world.report_crime("alien_network", "player", LawKind::LifeSacred);
        assert!(life_b > robot_b * 10);
        assert_eq!(world.bounty_on("alien_network", "player"), robot_b + life_b);

        // Emergence 4: conserved garrison upkeep starves unsupplied factions and drops combat power
        let mut starved = FactionState::new("cut_off", false, false);
        starved.stockpile.clear();
        let full_power = starved.effective_combat_power();
        let r = starved.consume_garrison_upkeep();
        assert!(r < 0.3, "empty stockpiles drop readiness to minimum: {r}");
        assert!(starved.effective_combat_power() < full_power * 0.5);
        world.add_faction(starved);
        assert!(world.supply_from_delivery("cut_off", "food", 20));
        assert!(world.supply_from_delivery("cut_off", "water", 20));
        assert!(world.supply_from_delivery("cut_off", "ammo", 20));
        let restored = world
            .factions
            .get_mut("cut_off")
            .unwrap()
            .consume_garrison_upkeep();
        assert!(
            restored > 0.95,
            "deliveries restore conserved readiness: {restored}"
        );

        // Mutable Government & per-society law enforcement: seize, repeal, swap enforcer, defund
        let order = world
            .enforce_law("town", "raiders", LawKind::LifeSacred)
            .expect("town enforces LifeSacred");
        assert_eq!(order.enforcer, EnforcerKind::TownPolice);
        {
            let gov = world.governments.get_mut("town").unwrap();
            assert!(
                !gov.repeal_law("player", LawKind::LifeSacred),
                "non-ruler cannot repeal"
            );
            gov.seize("player", 0.65);
            assert!(gov.enact_law(
                "player",
                LawEntry {
                    law: LawKind::LifeSacred,
                    protects: ProtectedClass::AllSapients,
                    bounty: 900,
                    enforcer: EnforcerKind::BountyHunters
                }
            ));
        }
        let order2 = world
            .enforce_law("town", "raiders", LawKind::LifeSacred)
            .unwrap();
        assert_eq!(order2.enforcer, EnforcerKind::BountyHunters);
        world
            .governments
            .get_mut("town")
            .unwrap()
            .repeal_law("player", LawKind::LifeSacred);
        assert!(
            world
                .enforce_law("town", "raiders", LawKind::LifeSacred)
                .is_none(),
            "repealed law stops firing"
        );

        // Jurisdiction-scoped ProtectedClass: alien law allows human poaching until amended!
        assert!(
            world
                .enforce_law_for_victim(
                    "alien_network",
                    "poacher",
                    "human",
                    None,
                    LawKind::LifeSacred
                )
                .is_none(),
            "alien law does not protect humans by default"
        );
        assert!(
            world
                .enforce_law_for_victim(
                    "alien_network",
                    "poacher",
                    "alien",
                    None,
                    LawKind::LifeSacred
                )
                .is_some(),
            "alien law protects aliens"
        );
        assert!(
            world
                .governments
                .get_mut("alien_network")
                .unwrap()
                .amend_protected_class(
                    "alien_network",
                    LawKind::LifeSacred,
                    ProtectedClass::AllSapients
                )
        );
        assert!(
            world
                .enforce_law_for_victim(
                    "alien_network",
                    "poacher",
                    "human",
                    None,
                    LawKind::LifeSacred
                )
                .is_some(),
            "amended alien law now outlaws human poaching"
        );

        // Guild 2 shadow politics: spying, blackmail, and chemistry-backed arson sabotage
        let gov = world.governments.get_mut("town").unwrap();
        let ev = gov
            .spy_for_evidence("player", "bunker_east", 42)
            .or_else(|| gov.spy_for_evidence("player", "bunker_east", 43));
        assert!(ev.is_some(), "spying uncovers real evidence");
        assert!(gov.blackmail_official(OfficeKind::GuardCaptain, "player", true));
        assert_eq!(gov.offices[&OfficeKind::GuardCaptain].faction, "player");
        let mut rival_shop = crate::chemistry::MatterProps::fuel();
        let (ignited, caught_order) = gov.arson_sabotage("player", &mut rival_shop, true);
        assert!(
            ignited && caught_order.is_some(),
            "arson ignites flammable shop via universal chemistry and triggers law if caught"
        );

        // Individual NPC dispositions act autonomously under live jurisdiction laws
        let sample_actors = vec![
            (
                "alien_network".to_string(),
                "Vex Poacher".to_string(),
                "alien".to_string(),
                crate::actor::Disposition::Poacher,
            ),
            (
                "town".to_string(),
                "Slippery Pete".to_string(),
                "human".to_string(),
                crate::actor::Disposition::Thief,
            ),
        ];
        let mut saw_order = false;
        for d in 0..30u32 {
            world.day = d;
            if !world
                .step_dispositions(1000 + (d as u64) * 37, &sample_actors)
                .is_empty()
            {
                saw_order = true;
                break;
            }
        }
        assert!(
            saw_order,
            "autonomous poachers/thieves trigger live jurisdiction laws"
        );

        // Guild 1: playable public offices, evidence, bribes, trials, and tax control
        let mut alien_gov = Government::alien_default("alien_network", "alien_network");
        assert!(
            !alien_gov.set_tax_rate("player", 0.05),
            "outsider cannot change alien taxes"
        );
        assert!(alien_gov.run_for_office(OfficeKind::Treasurer, "Player Rep", "player", 80, 50));
        assert!(
            alien_gov.set_tax_rate("player", 0.05),
            "Treasurer can change taxes"
        );
        alien_gov.file_evidence("alien_network", "player", LawKind::NoTheft, 1.4, false);
        assert_eq!(alien_gov.run_trial("player", 0), TrialVerdict::Exiled);
        alien_gov.file_evidence("alien_network", "player", LawKind::NoTheft, 1.4, true);
        assert!(alien_gov.bribe_official(OfficeKind::Judge, 800));
        assert_eq!(
            alien_gov.run_trial("player", 0),
            TrialVerdict::Acquitted,
            "bribed Judge acquits"
        );
    }
}
