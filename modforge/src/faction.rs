//! Factions as data (topside design.md "Factions and relationships"):
//! who exists, what kind they are, and how any two stand to each
//! other. Neutrals belong to no faction (operator-locked: "neutral
//! npcs shouldnt be part of factions"), so an actor's faction is an
//! `Option`. The one question the rest of the game asks is
//! `relation(a, b)`; what changes a relation (kills, trade, raids)
//! lands with the acts.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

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
    defs: Vec<FactionDef>,
    /// Pairs stored with the names in sorted order, so (a, b) and
    /// (b, a) are one entry.
    relations: HashMap<(String, String), Relation>,
}

impl FactionRegistry {
    /// Register a faction. Its starting relations follow from kind:
    /// hostile factions are hostile to everyone; everyone else starts
    /// neutral.
    pub fn register(&mut self, def: FactionDef) -> Result<(), String> {
        if self.defs.iter().any(|d| d.name == def.name) {
            return Err(format!("faction '{}' registered twice", def.name));
        }
        for other in &self.defs {
            let relation = if def.kind == FactionKind::Hostile || other.kind == FactionKind::Hostile
            {
                Relation::Hostile
            } else {
                Relation::Neutral
            };
            self.relations
                .insert(Self::key(&def.name, &other.name), relation);
        }
        self.defs.push(def);
        Ok(())
    }

    pub fn def(&self, name: &str) -> Option<&FactionDef> {
        self.defs.iter().find(|d| d.name == name)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.defs.iter().map(|d| d.name.as_str())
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
            goal: Some(if is_alien { FactionGoal::ServeAliens } else { FactionGoal::ExpandIndustry }),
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
    RivalBreachedWall { faction: String },
    OverwhelmingStrike { target: String, attacker_strength: f32, defender_strength: f32, wiped_out: bool },
    ResourceContested { node_id: u64, resource: String, challenger: String, holder: Option<String> },
    BunkerAssault { attacker: String, defender: String, breached: bool, looted: u32 },
    TreatySigned { a: String, b: String, kind: TreatyKind },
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
    /// Active trade routes exchanging resources between factions.
    #[serde(default)]
    pub trade_routes: Vec<TradeRoute>,
    /// Universal crime & bounty ledger across all societies (human and alien).
    #[serde(default)]
    pub crimes: Vec<CrimeRecord>,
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
        let (x, y) = if a <= b { (a.to_string(), b.to_string()) } else { (b.to_string(), a.to_string()) };
        self.treaties.retain(|t| !(t.a == x && t.b == y));
        self.treaties.push(Treaty { a: x.clone(), b: y.clone(), kind, since_day: self.day });
        Some(DeterrenceEvent::TreatySigned { a: x, b: y, kind })
    }

    pub fn treaty_between(&self, a: &str, b: &str) -> Option<TreatyKind> {
        let (x, y) = if a <= b { (a, b) } else { (b, a) };
        self.treaties.iter().find(|t| t.a == x && t.b == y).map(|t| t.kind)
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
        let base = self.factions.get(leader).filter(|f| f.alive).map_or(0.0, |f| f.strength);
        let allies: f32 = self
            .factions
            .values()
            .filter(|f| f.alive && f.name != leader && self.treaty_between(leader, &f.name) == Some(TreatyKind::Alliance))
            .map(|f| f.strength * 0.75)
            .sum();
        base + allies
    }

    /// Run daily resource exchanges across all active trade routes between living factions.
    pub fn step_trade(&mut self) {
        let routes = self.trade_routes.clone();
        for r in routes {
            let can_from = self.factions.get(&r.from).is_some_and(|f| f.alive && f.resource_count(&r.sends) >= r.qty);
            let can_to = self.factions.get(&r.to).is_some_and(|f| f.alive && f.resource_count(&r.receives) >= r.qty);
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
    pub fn aid_faction(&mut self, helper: &str, target: &str, resource: &str, qty: u32) -> Option<DeterrenceEvent> {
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
    pub fn assault_bunker(&mut self, attacker: &str, defender: &str, defender_bunker: &mut crate::bunker::BunkerComplex) -> Option<DeterrenceEvent> {
        let atk_str = self.factions.get(attacker).filter(|f| f.alive)?.effective_combat_power();
        let def_str = self.factions.get(defender).filter(|f| f.alive)?.effective_combat_power();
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
            let Some(f) = self.factions.get_mut(name) else { continue };
            if !f.alive {
                continue;
            }
            let outputs: Vec<(String, u32)> = f.businesses.iter().map(|b| (b.produces.clone(), b.rate_per_day)).collect();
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
                        events.push(DeterrenceEvent::RivalBreachedWall { faction: f.name.clone() });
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
            let pick = crate::roll::salted_index(seed ^ self.day as u64, node.id, sorted_by_strength.len().max(1) as u64) as usize;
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
    pub fn check_deterrence_with_blackout(&mut self, camera_blackout: bool) -> Vec<DeterrenceEvent> {
        if camera_blackout {
            return Vec::new();
        }
        let strike = if self.alien_strike_force > 0.0 { self.alien_strike_force } else { 250.0 };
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
        let mut world = FactionWorld { alien_strike_force: 250.0, ..Default::default() };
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
                    DeterrenceEvent::RivalBreachedWall { faction } if faction == "bunker_east" => saw_breach = true,
                    DeterrenceEvent::OverwhelmingStrike { target, wiped_out: true, .. } if target == "bunker_east" => saw_wiped = true,
                    _ => {}
                }
            }
        }
        assert!(saw_contested, "factions should contest rare resource nodes");
        assert!(saw_breach, "rival bunker can uncover the show and breach the wall");
        assert!(saw_wiped, "breaching too early draws overwhelming alien force");
        assert!(!world.factions["bunker_east"].alive);
        assert!(world.factions["alien_network"].tech_level > 5, "aliens research too");

        // Diplomacy: treaties, coalition strength, and emergency aid
        let mut west = FactionState::new("bunker_west", false, false);
        west.buildings = 6;
        west.tech_level = 3;
        west.recompute_strength();
        let mut player = FactionState::new("player", true, false);
        player.strength = 40.0;
        world.add_faction(west);
        world.add_faction(player);
        assert!(world.aid_faction("player", "bunker_west", "water", 10).is_some());
        assert_eq!(world.treaty_between("player", "bunker_west"), Some(TreatyKind::Alliance));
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
        let restored = world.factions.get_mut("cut_off").unwrap().consume_garrison_upkeep();
        assert!(restored > 0.95, "deliveries restore conserved readiness: {restored}");
    }
}
