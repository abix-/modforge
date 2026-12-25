//! Reusable citizen autonomy, per-actor personal relations, and unified
//! modular-building maintenance/upgrade rules shared by players and NPCs.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::building::{Grade, Slot};
use crate::power::UtilityKind;

use super::recovery::site_key;
use super::site_upgrades::{SCRAP_STOCK, SITE_REPAIR_COST, SiteKind, Structural, WOOD_STOCK};
use super::trade::Representative;
use super::{CitizenHistory, CitizenMove, UniverseSim};

pub const BUILD_REPAIR_KEY: &str = "build/repair";
pub const BUILD_UPGRADE_KEY: &str = "build/upgrade";
pub const BUILD_NEW: &str = "build/new";
pub const SHELTER_SEAL_KEY: &str = "shelter/seal";
pub const ESTATE_WILL_KEY: &str = "estate/will";
pub const BUILD_REPAIR_COST: i64 = 15;
pub const BUILD_NEW_COST: i64 = 20;
pub const BUILD_UPGRADE_MIN_CASH: i64 = 30;
pub const SHELTER_TIER1_COST: i64 = 30;
pub const SHELTER_TIER2_COST: i64 = 55;
pub const ESTATE_WILL_FEE: i64 = 25;

/// Unified cash account address across all four conserved ledgers in `UniverseSim`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountKind<'a> {
    Citizen(u64),
    Treasury(&'a str),
    Org(u64),
    BankBranch(&'a str),
}

/// Canonical off-screen citizen body record owned by `UniverseSim::citizen_bodies`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CitizenBodyState {
    pub health: f32,
    pub max_health: f32,
    pub hunger: f32,
    pub thirst: f32,
    pub stamina: f32,
    pub rest: f32,
    pub pos: [f32; 3],
    pub alive: bool,
    pub food_units: u32,
    pub water_units: u32,
}

/// Recorded estate settlement upon succession or citizen transition.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EstateTransfer {
    pub deceased: u64,
    pub successor: u64,
    pub had_will: bool,
    pub cash_transferred: i64,
    pub deeds_transferred: u32,
    pub probate_tax: i64,
    pub tick: u64,
}

/// Civic-standing credit terms governing daily loan interest and mortgage down payment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CreditTerms {
    pub tier: u8,
    pub daily_interest_rate: f32,
    pub down_payment_ratio: f32,
    pub label: &'static str,
}

/// Persistent alien-director event schedule, ratings state, and active lasting effects.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EventLedger {
    pub at: Option<f32>,
    pub n: u32,
    pub episode: u32,
    pub director: crate::event::Director,
    pub coming: Option<(crate::event::Event, f32)>,
    pub last_trouble: f32,
    pub lasting: Vec<(crate::event::Lasting, f32)>,
}

impl EventLedger {
    pub fn is_empty(&self) -> bool {
        self.at.is_none()
            && self.n == 0
            && self.episode == 0
            && self.coming.is_none()
            && self.last_trouble == 0.0
            && self.lasting.is_empty()
    }

    pub fn lasts(&self, what: crate::event::Lasting, secs: f32) -> bool {
        self.lasting
            .iter()
            .any(|(w, until)| *w == what && secs < *until)
    }

    pub fn weather(&self, secs: f32) -> Option<crate::weather::Weather> {
        self.lasting.iter().rev().find_map(|(w, until)| match w {
            crate::event::Lasting::Weather(weather) if secs < *until => Some(*weather),
            _ => None,
        })
    }

    pub fn foretold(&self) -> Option<String> {
        self.coming.as_ref().and_then(|(event, _)| event.foretold())
    }

    pub fn foretold_by_sky(&self) -> bool {
        self.coming
            .as_ref()
            .is_some_and(|(event, _)| event.warning == crate::event::Warning::Sky)
    }
}

/// Persistent storm clock, world shift counters, and per-faction storm signature memory.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StormState {
    pub shifts: u32,
    pub at: Option<f32>,
    pub reality: Option<String>,
    pub shuffles: u32,
    pub wipes: u32,
    pub intel: crate::storm::StormIntel,
    #[serde(skip)]
    forecast: std::sync::OnceLock<(u64, u32, std::sync::Arc<crate::storm::GeneratedStorm>)>,
}

impl Clone for StormState {
    fn clone(&self) -> Self {
        Self {
            shifts: self.shifts,
            at: self.at,
            reality: self.reality.clone(),
            shuffles: self.shuffles,
            wipes: self.wipes,
            intel: self.intel.clone(),
            forecast: std::sync::OnceLock::new(),
        }
    }
}

impl PartialEq for StormState {
    fn eq(&self, other: &Self) -> bool {
        self.shifts == other.shifts
            && self.at == other.at
            && self.reality == other.reality
            && self.shuffles == other.shuffles
            && self.wipes == other.wipes
            && self.intel == other.intel
    }
}

impl StormState {
    pub fn is_default(&self) -> bool {
        self.shifts == 0
            && self.at.is_none()
            && self.reality.is_none()
            && self.shuffles == 0
            && self.wipes == 0
            && self.intel.known_signatures.is_empty()
    }

    pub fn seconds_until_start(&self, secs: f32) -> f32 {
        self.at.map_or(0.0, |start| (start - secs).max(0.0))
    }

    pub fn forecast(&self, seed: u64) -> std::sync::Arc<crate::storm::GeneratedStorm> {
        let generate =
            || std::sync::Arc::new(crate::storm::GeneratedStorm::roll(seed, self.shifts));
        let (world, shift, forecast) = self
            .forecast
            .get_or_init(|| (seed, self.shifts, generate()));
        if *world == seed && *shift == self.shifts {
            forecast.clone()
        } else {
            generate()
        }
    }
}

/// Per-citizen personal journal persisted on `UniverseSim::journals`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CitizenJournal {
    pub clues: std::collections::BTreeSet<String>,
    pub inspected_purifier: bool,
    pub part_sources: BTreeMap<String, crate::world_lifecycle::ResolutionPath>,
    pub repairs: Vec<String>,
    pub first_trade: Option<String>,
    pub first_meal: Option<String>,
    pub first_craft: Option<String>,
}

/// Persistent symbiote host control, starting role, and succession state on `UniverseSim`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SymbioteState {
    pub autonomous_host: bool,
    pub destination: Option<[f32; 3]>,
    pub map_layout: Option<crate::town::TownLayout>,
    pub start_role: String,
    pub successions: u32,
    pub game_over: bool,
}

impl SymbioteState {
    pub fn is_default(&self) -> bool {
        !self.autonomous_host
            && self.destination.is_none()
            && self.map_layout.is_none()
            && (self.start_role.is_empty() || self.start_role == "citizen")
            && self.successions == 0
            && !self.game_over
    }
}

/// Per-citizen crime report, bounty tracking, escort, and checkpoint state on `UniverseSim`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CitizenCrimeLedger {
    pub last_reported_crime: BTreeMap<u64, ([f32; 3], u64)>,
    pub tracked_bounties: BTreeMap<u64, u64>,
    pub escorting_bounties: BTreeMap<u64, (u64, String)>,
    pub checkpoints: BTreeMap<u64, crate::smuggling::CheckpointStop>,
}

impl CitizenCrimeLedger {
    pub fn is_empty(&self) -> bool {
        self.last_reported_crime.is_empty()
            && self.tracked_bounties.is_empty()
            && self.escorting_bounties.is_empty()
            && self.checkpoints.is_empty()
    }

    pub fn last_crime_of(&self, actor: u64) -> Option<([f32; 3], u64)> {
        self.last_reported_crime.get(&actor).copied()
    }

    pub fn set_last_crime(&mut self, actor: u64, val: Option<([f32; 3], u64)>) {
        match val {
            Some(entry) => {
                self.last_reported_crime.insert(actor, entry);
            }
            None => {
                self.last_reported_crime.remove(&actor);
            }
        }
    }

    pub fn tracked_bounty_of(&self, actor: u64) -> Option<u64> {
        self.tracked_bounties.get(&actor).copied()
    }

    pub fn set_tracked_bounty(&mut self, actor: u64, val: Option<u64>) {
        match val {
            Some(id) => {
                self.tracked_bounties.insert(actor, id);
            }
            None => {
                self.tracked_bounties.remove(&actor);
            }
        }
    }

    pub fn escorting_of(&self, actor: u64) -> Option<&(u64, String)> {
        self.escorting_bounties.get(&actor)
    }

    pub fn set_escorting(&mut self, actor: u64, val: Option<(u64, String)>) {
        match val {
            Some(pair) => {
                self.escorting_bounties.insert(actor, pair);
            }
            None => {
                self.escorting_bounties.remove(&actor);
            }
        }
    }

    pub fn checkpoint_of(&self, actor: u64) -> Option<&crate::smuggling::CheckpointStop> {
        self.checkpoints.get(&actor)
    }

    pub fn checkpoint_of_mut(
        &mut self,
        actor: u64,
    ) -> Option<&mut crate::smuggling::CheckpointStop> {
        self.checkpoints.get_mut(&actor)
    }

    pub fn set_checkpoint(&mut self, actor: u64, val: Option<crate::smuggling::CheckpointStop>) {
        match val {
            Some(stop) => {
                self.checkpoints.insert(actor, stop);
            }
            None => {
                self.checkpoints.remove(&actor);
            }
        }
    }

    pub fn clear_actor(&mut self, actor: u64) {
        self.last_reported_crime.remove(&actor);
        self.tracked_bounties.remove(&actor);
        self.escorting_bounties.remove(&actor);
        self.checkpoints.remove(&actor);
    }
}

impl CitizenHistory for CitizenCrimeLedger {
    fn relocate(&mut self, change: CitizenMove) {
        if let Some(val) = self.last_reported_crime.remove(&change.from) {
            self.last_reported_crime.entry(change.to).or_insert(val);
        }
        if let Some(val) = self.tracked_bounties.remove(&change.from) {
            self.tracked_bounties.entry(change.to).or_insert(val);
        }
        for target in self.tracked_bounties.values_mut() {
            change.remap(target);
        }
        if let Some(val) = self.escorting_bounties.remove(&change.from) {
            self.escorting_bounties.entry(change.to).or_insert(val);
        }
        for (target, _) in self.escorting_bounties.values_mut() {
            change.remap(target);
        }
        if let Some(mut stop) = self.checkpoints.remove(&change.from) {
            change.remap(&mut stop.driver_id);
            self.checkpoints.entry(change.to).or_insert(stop);
        }
        for stop in self.checkpoints.values_mut() {
            change.remap(&mut stop.driver_id);
        }
    }
}

/// Per-actor social relations, companion bindings, hired mercenary squads,
/// and brewed compounds stored on `UniverseSim` (player/NPC symmetric).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CitizenRelations {
    pub friends: BTreeMap<u64, BTreeMap<u64, (String, u32)>>,
    pub companions: BTreeMap<u64, (u64, String)>,
    pub hired_squads: BTreeMap<u64, Vec<u64>>,
    pub brewed_compounds: BTreeMap<u64, Vec<String>>,
}

impl CitizenRelations {
    pub fn is_empty(&self) -> bool {
        self.friends.is_empty()
            && self.companions.is_empty()
            && self.hired_squads.is_empty()
            && self.brewed_compounds.is_empty()
    }

    pub fn friends_of(&self, actor: u64) -> Option<&BTreeMap<u64, (String, u32)>> {
        self.friends.get(&actor)
    }

    pub fn friends_of_mut(&mut self, actor: u64) -> &mut BTreeMap<u64, (String, u32)> {
        self.friends.entry(actor).or_default()
    }

    pub fn companion_of(&self, actor: u64) -> Option<&(u64, String)> {
        self.companions.get(&actor)
    }

    pub fn set_companion(&mut self, actor: u64, comp: Option<(u64, String)>) {
        match comp {
            Some(pair) => {
                self.companions.insert(actor, pair);
            }
            None => {
                self.companions.remove(&actor);
            }
        }
    }

    pub fn squad_of(&self, actor: u64) -> &[u64] {
        self.hired_squads.get(&actor).map_or(&[], Vec::as_slice)
    }

    pub fn squad_of_mut(&mut self, actor: u64) -> &mut Vec<u64> {
        self.hired_squads.entry(actor).or_default()
    }

    pub fn compounds_of(&self, actor: u64) -> &[String] {
        self.brewed_compounds.get(&actor).map_or(&[], Vec::as_slice)
    }

    pub fn compounds_of_mut(&mut self, actor: u64) -> &mut Vec<String> {
        self.brewed_compounds.entry(actor).or_default()
    }

    pub fn clear_actor(&mut self, actor: u64) {
        self.friends.remove(&actor);
        self.companions.remove(&actor);
        self.hired_squads.remove(&actor);
        self.brewed_compounds.remove(&actor);
    }
}

impl CitizenHistory for CitizenRelations {
    fn relocate(&mut self, change: CitizenMove) {
        if let Some(moved) = self.friends.remove(&change.from) {
            let target = self.friends.entry(change.to).or_default();
            for (friend_id, (name, trust)) in moved {
                target
                    .entry(friend_id)
                    .and_modify(|(_, existing)| *existing = (*existing).max(trust))
                    .or_insert((name, trust));
            }
        }
        for roster in self.friends.values_mut() {
            if let Some((name, trust)) = roster.remove(&change.from) {
                roster
                    .entry(change.to)
                    .and_modify(|(_, existing)| *existing = (*existing).max(trust))
                    .or_insert((name, trust));
            }
        }

        if let Some(moved) = self.companions.remove(&change.from) {
            self.companions.entry(change.to).or_insert(moved);
        }
        for (comp_id, _) in self.companions.values_mut() {
            change.remap(comp_id);
        }

        if let Some(moved) = self.hired_squads.remove(&change.from) {
            let target = self.hired_squads.entry(change.to).or_default();
            for id in moved {
                if !target.contains(&id) {
                    target.push(id);
                }
            }
        }
        for squad in self.hired_squads.values_mut() {
            let mut deduped = Vec::with_capacity(squad.len());
            for mut id in squad.drain(..) {
                change.remap(&mut id);
                if !deduped.contains(&id) {
                    deduped.push(id);
                }
            }
            *squad = deduped;
        }

        if let Some(moved) = self.brewed_compounds.remove(&change.from) {
            self.brewed_compounds
                .entry(change.to)
                .or_default()
                .extend(moved);
        }
    }
}

/// High-level autonomous maintenance, prospecting, and upgrade goal chosen by
/// `UniverseSim::choose_citizen_goal`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CitizenGoal {
    RepairBuildPiece(Slot),
    UpgradeBuildPiece(Slot),
    BuildNewPiece(Slot, crate::building::Kind),
    RepairSite(SiteKind, [i32; 3]),
    UpgradeSite(SiteKind),
    ProspectUnderground,
    ReinforceShelter,
    DesignateHeir,
}

/// Inputs to `UniverseSim::choose_citizen_goal`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CitizenDecisionInput {
    pub actor: u64,
    pub cash: i64,
    pub engineering_level: u32,
    pub has_unmined_vein: bool,
}

fn build_upgrade_cash_cost(next: Grade) -> i64 {
    ((next.cost() as i64) * 2).max(BUILD_UPGRADE_MIN_CASH)
}

fn build_stock_keys(grade: Grade) -> &'static [&'static str] {
    match grade {
        Grade::Twig | Grade::Wood => WOOD_STOCK,
        Grade::Stone | Grade::Metal | Grade::Armored => SCRAP_STOCK,
    }
}

impl UniverseSim {
    /// Deterministic autonomous goal selector shared across citizen AI layers.
    /// Prioritizes damaged modular buildings and damaged town site upgrades,
    /// then underground prospecting, modular building upgrades, and site upgrades.
    pub fn choose_citizen_goal(&self, input: CitizenDecisionInput) -> Option<CitizenGoal> {
        let _ = input.actor;
        if input.cash >= BUILD_REPAIR_COST
            && let Some((&slot, _)) = self
                .build
                .pieces
                .iter()
                .filter(|(_, piece)| piece.is_damaged())
                .min_by(|(_, a), (_, b)| a.integrity_ratio().total_cmp(&b.integrity_ratio()))
        {
            return Some(CitizenGoal::RepairBuildPiece(slot));
        }

        if input.cash >= SITE_REPAIR_COST
            && let Some((&(kind, site), _)) = self
                .site_upgrades
                .entries
                .iter()
                .filter(|(_, entry)| entry.condition.is_damaged())
                .min_by(|(_, a), (_, b)| a.condition.ratio().total_cmp(&b.condition.ratio()))
        {
            return Some(CitizenGoal::RepairSite(kind, site));
        }

        if input.has_unmined_vein && input.engineering_level >= 1 {
            return Some(CitizenGoal::ProspectUnderground);
        }

        if input.cash >= BUILD_UPGRADE_MIN_CASH
            && let Some((&slot, _)) = self
                .build
                .pieces
                .iter()
                .filter(|(_, piece)| {
                    !piece.is_damaged()
                        && piece
                            .grade
                            .next()
                            .is_some_and(|next| input.cash >= build_upgrade_cash_cost(next))
                })
                .min_by_key(|(_, piece)| piece.grade)
        {
            return Some(CitizenGoal::UpgradeBuildPiece(slot));
        }

        for kind in SiteKind::ALL {
            let spec = kind.spec();
            if spec.needs_power && !self.municipal_grid.is_utility_online(UtilityKind::Power) {
                continue;
            }
            if spec.needs_cell && !self.municipal_grid.is_utility_online(UtilityKind::Cell) {
                continue;
            }
            let current = self.site_upgrades.max_tier(kind);
            if current >= 2 {
                continue;
            }
            let cost = if current == 0 {
                spec.tier1_cash
            } else {
                spec.tier2_cash
            };
            if input.cash >= cost {
                return Some(CitizenGoal::UpgradeSite(kind));
            }
        }

        let shelter_cost = if self.shelter_seal_tier == 0 {
            SHELTER_TIER1_COST
        } else {
            SHELTER_TIER2_COST
        };
        if self.shelter_seal_tier < 2 && input.cash >= shelter_cost {
            return Some(CitizenGoal::ReinforceShelter);
        }

        if input.actor != 0
            && !self.designated_heirs.contains_key(&input.actor)
            && input.cash >= ESTATE_WILL_FEE
            && (self
                .relations
                .companion_of(input.actor)
                .is_some_and(|(id, _)| self.effective_standing(input.actor, *id) >= 0.0)
                || self.relations.friends_of(input.actor).is_some_and(|m| {
                    m.keys()
                        .any(|&id| self.effective_standing(input.actor, id) >= 0.0)
                }))
        {
            return Some(CitizenGoal::DesignateHeir);
        }

        None
    }

    pub fn shelter_storm_damage_multiplier(&self) -> f32 {
        match self.shelter_seal_tier {
            0 => 1.0,
            1 => 0.70,
            _ => 0.40,
        }
    }

    pub fn shelter_utility_multiplier(&self) -> f32 {
        match self.shelter_seal_tier {
            0 => 1.0,
            1 => 0.85,
            _ => 0.70,
        }
    }

    /// Citizen-symmetric home shelter weatherproofing & storm shutter reinforcement.
    /// Tier 1: $30 + 1 conserved wood. Tier 2: $55 + 1 conserved scrap. Payee: `"town_civic"`.
    pub fn reinforce_home_shelter(
        &mut self,
        actor: Representative,
        name: &str,
        site: [i32; 3],
        tick: u64,
    ) -> Result<u8, &'static str> {
        if !self.npc_finances.represents_worker(actor) {
            return Err("Builder unavailable.");
        }
        if self.shelter_seal_tier >= 2 {
            return Err("Home shelter is already reinforced to Tier 2.");
        }
        let (next_tier, cost, materials) = if self.shelter_seal_tier == 0 {
            (1u8, SHELTER_TIER1_COST, WOOD_STOCK)
        } else {
            (2u8, SHELTER_TIER2_COST, SCRAP_STOCK)
        };
        if !self.can_purchase(actor.account, cost, Some("town_civic"), None) {
            return Err("Insufficient funds to reinforce home shelter.");
        }
        let stock_key = materials
            .iter()
            .copied()
            .find(|k| self.town_stock.stock_of(k) > 0)
            .ok_or("Required conserved reinforcement material is out of stock.")?;
        if !self.charge_with_stock(actor.account, cost, "town_civic", Some((stock_key, 1))) {
            return Err("Reinforcement unavailable. No charge.");
        }
        self.shelter_seal_tier = next_tier;
        self.shelter_seal_by = Some((actor.citizen, name.to_owned()));
        let units = u32::try_from(cost.max(0)).unwrap_or(u32::MAX);
        self.supply_history
            .record(SHELTER_SEAL_KEY, site, actor.citizen, name, units, 1)
            .last_taken = Some(tick);
        self.credit_service(actor.citizen);
        let is_player = self
            .npc_finances
            .worker(actor.account)
            .is_some_and(|a| a.player_controlled);
        let skills = if is_player {
            &mut self.perks
        } else {
            self.actor_skills.entry(actor.account).or_default()
        };
        let _ = skills.gain_xp(crate::skill_tree::Discipline::Engineering, 25.0);
        Ok(next_tier)
    }

    /// Unified standing rule combining flourishing deeds/tiers, personal friend/companion
    /// trust, town reputation, and wanted penalties into a single score in `-100.0..=100.0`.
    pub fn effective_standing(&self, actor_a: u64, actor_b: u64) -> f32 {
        let tier_bonus = match self.flourishing.standing_tier(actor_a, actor_b) {
            crate::flourishing::StandingTier::Neutral => 0.0,
            crate::flourishing::StandingTier::Friendly => 20.0,
            crate::flourishing::StandingTier::Trusted => 45.0,
        };
        let deeds = self
            .flourishing
            .standing_deed_count(actor_a, actor_b)
            .min(10) as f32;
        let friend_trust = self
            .relations
            .friends_of(actor_a)
            .and_then(|m| m.get(&actor_b))
            .map_or(0.0, |(_, trust)| (*trust as f32) * 5.0);
        let companion_bonus = if self
            .relations
            .companion_of(actor_a)
            .is_some_and(|(id, _)| *id == actor_b)
        {
            15.0
        } else {
            0.0
        };
        let is_player = self
            .npc_finances
            .worker(actor_b)
            .is_some_and(|a| a.player_controlled);
        let citizen_b = self
            .npc_finances
            .controlled_citizen(actor_b)
            .unwrap_or(actor_b);
        let resident_key = crate::wanted::WantedWorld::resident_key(citizen_b);
        let rep = self.reputation.of("town", &resident_key);
        let rep_score = rep.honor * 0.35 + rep.fame * 0.15 - rep.infamy * 0.50;
        let stars = self
            .wanted
            .stars_of("town", &resident_key)
            .max(if is_player {
                self.wanted.stars_of("town", "player")
            } else {
                0
            });
        let wanted_penalty = (stars as f32) * 25.0;
        (tier_bonus + deeds * 2.5 + friend_trust + companion_bonus + rep_score - wanted_penalty)
            .clamp(-100.0, 100.0)
    }

    /// Civic-standing credit tier derived from wanted status, unified standing, and town service deeds.
    pub fn citizen_credit_terms(&self, actor: u64) -> CreditTerms {
        let is_player = self
            .npc_finances
            .worker(actor)
            .is_some_and(|a| a.player_controlled);
        let citizen = self.npc_finances.controlled_citizen(actor).unwrap_or(actor);
        let resident_key = crate::wanted::WantedWorld::resident_key(citizen);
        let wanted = self.wanted.stars_of("town", &resident_key) > 0
            || (is_player && self.wanted.stars_of("town", "player") > 0);
        let standing = self.effective_standing(citizen, citizen);
        if wanted || standing < -10.0 {
            return CreditTerms {
                tier: 0,
                daily_interest_rate: 0.008,
                down_payment_ratio: 0.20,
                label: "Standard",
            };
        }
        let deeds = self.service_count(citizen).max(self.service_count(actor));
        if deeds >= 4 || standing >= 40.0 {
            CreditTerms {
                tier: 2,
                daily_interest_rate: 0.003,
                down_payment_ratio: 0.10,
                label: "Prime Civic",
            }
        } else if deeds >= 2 || standing >= 15.0 {
            CreditTerms {
                tier: 1,
                daily_interest_rate: 0.005,
                down_payment_ratio: 0.15,
                label: "Preferred",
            }
        } else {
            CreditTerms {
                tier: 0,
                daily_interest_rate: 0.008,
                down_payment_ratio: 0.20,
                label: "Standard",
            }
        }
    }

    /// DRY atomic debit: validates conserved stock before transferring cash via `transfer_funds`.
    fn charge_with_stock(
        &mut self,
        account: u64,
        amount: i64,
        till: &str,
        stock: Option<(&str, u32)>,
    ) -> bool {
        if let Some((key, qty)) = stock
            && self.town_stock.stock_of(key) < qty
        {
            return false;
        }
        self.town_stock
            .shop_treasury
            .entry(till.to_owned())
            .or_insert(0);
        if !self.transfer_funds(
            AccountKind::Citizen(account),
            AccountKind::Treasury(till),
            amount,
        ) {
            return false;
        }
        if let Some((key, qty)) = stock {
            let _ = self.town_stock.take_stock(key, qty);
        }
        true
    }

    /// File a binding estate will naming `heir` for a $25 civic recording fee into `"town_civic"`.
    pub fn designate_heir(
        &mut self,
        owner: Representative,
        heir: u64,
        owner_name: &str,
        tick: u64,
    ) -> Result<(), &'static str> {
        if !self.npc_finances.represents_worker(owner) {
            return Err("Citizen unavailable.");
        }
        if heir == 0 || owner.citizen == heir {
            return Err("Cannot designate yourself as heir.");
        }
        if !self.can_purchase(owner.account, ESTATE_WILL_FEE, Some("town_civic"), None) {
            return Err("Need $25 to file an estate will.");
        }
        if !self.charge_with_stock(owner.account, ESTATE_WILL_FEE, "town_civic", None) {
            return Err("Estate filing unavailable. No charge.");
        }
        self.designated_heirs.insert(owner.citizen, heir);
        self.supply_history
            .record(
                ESTATE_WILL_KEY,
                [0, 0, 0],
                owner.citizen,
                owner_name,
                ESTATE_WILL_FEE as u32,
                1,
            )
            .last_taken = Some(tick);
        self.credit_service(owner.citizen);
        Ok(())
    }

    /// Settle a deceased citizen's estate.
    /// With a matching will (`designated_heirs[deceased] == successor`): transfers 100% of deeds,
    /// `SiteUpgrades` ownership, and 85% of positive cash (15% probate fee into `"town_civic"`).
    /// Intestate (no matching will): deeds revert to bank (`for_sale = true`), 50% probate tax
    /// to `"town_civic"`, and 50% of positive cash to `successor`.
    pub fn settle_estate(&mut self, deceased: u64, successor: u64, tick: u64) -> EstateTransfer {
        let had_will = self.designated_heirs.remove(&deceased) == Some(successor);
        let deceased_is_player = self
            .npc_finances
            .worker(deceased)
            .is_some_and(|a| a.player_controlled);
        let deceased_deed = self
            .npc_finances
            .accounts
            .get(&deceased)
            .and_then(|a| a.deed_id);
        let bank_name = self
            .npc_finances
            .accounts
            .get(&deceased)
            .map(|a| a.bank_branch.clone())
            .filter(|b| !b.is_empty())
            .or_else(|| self.banks.branches.keys().next().cloned())
            .unwrap_or_else(|| "bank".to_owned());

        let cash = self
            .npc_finances
            .accounts
            .get(&deceased)
            .map_or(0, |a| a.cash.max(0));
        let (probate_tax, cash_transferred) = if cash > 0 {
            let tax = if had_will {
                (cash * 15) / 100
            } else {
                cash / 2
            };
            let net = cash.saturating_sub(tax);
            if !had_will && let Some(acc) = self.npc_finances.accounts.get_mut(&deceased) {
                acc.deed_id = None;
            }
            self.town_stock
                .shop_treasury
                .entry("town_civic".to_owned())
                .or_insert(0);
            if tax > 0 {
                let _ = self.transfer_funds(
                    AccountKind::Citizen(deceased),
                    AccountKind::Treasury("town_civic"),
                    tax,
                );
            }
            if net > 0
                && self.transfer_funds(
                    AccountKind::Citizen(deceased),
                    AccountKind::Citizen(successor),
                    net,
                )
            {
                (tax, net)
            } else {
                if net > 0 {
                    let _ = self.transfer_funds(
                        AccountKind::Citizen(deceased),
                        AccountKind::Treasury("town_civic"),
                        net,
                    );
                }
                (tax, 0)
            }
        } else {
            (0, 0)
        };

        let deceased_key = crate::wanted::WantedWorld::resident_key(deceased);
        let deceased_npc_key = format!("npc_{deceased}");
        let successor_key = if self
            .npc_finances
            .worker(successor)
            .is_some_and(|a| a.player_controlled)
        {
            "player".to_owned()
        } else {
            crate::wanted::WantedWorld::resident_key(successor)
        };

        let mut deeds_transferred = 0u32;
        let mut first_transferred_deed = None;
        for deed in self.properties.deeds.values_mut() {
            let owns = deed.owner == deceased_key
                || deed.owner == deceased_npc_key
                || (deceased_is_player && deed.owner == "player")
                || deceased_deed == Some(deed.id);
            if !owns {
                continue;
            }
            if had_will {
                deed.owner = successor_key.clone();
                deed.for_sale = false;
                deeds_transferred += 1;
                if first_transferred_deed.is_none() {
                    first_transferred_deed = Some(deed.id);
                }
            } else {
                deed.owner = bank_name.clone();
                deed.for_sale = true;
                deed.tenant = None;
            }
        }

        if had_will {
            if let Some(deed_id) = first_transferred_deed
                && let Some(succ_acc) = self.npc_finances.accounts.get_mut(&successor)
                && succ_acc.deed_id.is_none()
            {
                succ_acc.deed_id = Some(deed_id);
            }
            for entry in self.site_upgrades.entries.values_mut() {
                if entry.owner == deceased {
                    entry.owner = successor;
                }
            }
        }

        let record = EstateTransfer {
            deceased,
            successor,
            had_will,
            cash_transferred,
            deeds_transferred,
            probate_tax,
            tick,
        };
        self.estate_records.push(record.clone());
        record
    }

    /// Retire personal transient state for a "Try Another Citizen" retry while
    /// preserving historical receipts/attributions on `outgoing_citizen` and
    /// keeping shared town/household state intact.
    pub fn retire_personal_state_for_retry(
        &mut self,
        outgoing_citizen: u64,
        household_account: u64,
        incoming_citizen: u64,
    ) {
        self.relations.clear_actor(household_account);
        if outgoing_citizen != household_account {
            self.relations.clear_actor(outgoing_citizen);
        }
        self.crime_cases.clear_actor(household_account);
        if outgoing_citizen != household_account {
            self.crime_cases.clear_actor(outgoing_citizen);
        }
        self.set_citizen_jailed(household_account, None);
        if outgoing_citizen != household_account {
            self.set_citizen_jailed(outgoing_citizen, None);
        }
        self.phones.remove(&household_account);
        self.phones.remove(&incoming_citizen);
        self.journals.remove(&household_account);
        self.journals.remove(&incoming_citizen);
        if outgoing_citizen != incoming_citizen {
            self.citizen_bodies.remove(&outgoing_citizen);
        }
        if self.orders.iter().any(|j| {
            j.citizen == outgoing_citizen
                || j.account == household_account
                || j.citizen == incoming_citizen
        }) {
            if self.orders.iter().all(|j| {
                j.citizen == outgoing_citizen
                    || j.account == household_account
                    || j.citizen == incoming_citizen
            }) {
                self.orders = Default::default();
            } else if let Ok(mut list) = serde_json::to_value(&self.orders)
                && let Some(arr) = list.as_array_mut()
            {
                arr.retain(|entry| {
                    let c = entry.get("citizen").and_then(|v| v.as_u64());
                    let a = entry.get("account").and_then(|v| v.as_u64());
                    c != Some(outgoing_citizen)
                        && c != Some(incoming_citizen)
                        && a != Some(household_account)
                });
                if let Ok(filtered) = serde_json::from_value(list) {
                    self.orders = filtered;
                }
            }
        }
    }

    pub fn phone_of(&self, actor: u64) -> Option<&crate::phone::PhoneState> {
        self.phones.get(&actor)
    }

    pub fn phone_of_mut(&mut self, actor: u64) -> &mut crate::phone::PhoneState {
        self.phones
            .entry(actor)
            .or_insert_with(crate::phone::PhoneState::new_starter)
    }

    pub fn wanted_stars_of(&self, actor: u64) -> u8 {
        let is_player = self
            .npc_finances
            .worker(actor)
            .is_some_and(|a| a.player_controlled);
        let citizen = self.npc_finances.controlled_citizen(actor).unwrap_or(actor);
        let resident_key = crate::wanted::WantedWorld::resident_key(citizen);
        let mut stars = self.wanted.stars_of("town", &resident_key);
        if is_player {
            stars = stars.max(self.wanted.stars_of("town", "player"));
        }
        stars
    }

    pub fn is_citizen_jailed(&self, actor: u64, tick: u64) -> bool {
        self.jailed_npcs
            .get(&actor)
            .is_some_and(|&until| tick < until)
    }

    pub fn set_citizen_jailed(&mut self, actor: u64, until_tick: Option<u64>) {
        match until_tick {
            Some(until) => {
                self.jailed_npcs.insert(actor, until);
            }
            None => {
                self.jailed_npcs.remove(&actor);
            }
        }
    }

    /// Unified read of conserved cash across citizen, shop treasury, org, and bank branch accounts.
    pub fn balance_of(&self, account: AccountKind<'_>) -> i64 {
        match account {
            AccountKind::Citizen(id) => self.npc_finances.accounts.get(&id).map_or(0, |a| a.cash),
            AccountKind::Treasury(name) => self
                .town_stock
                .shop_treasury
                .get(name)
                .copied()
                .unwrap_or(0),
            AccountKind::Org(id) => self.orgs.orgs.get(&id).map_or(0, |o| o.treasury),
            AccountKind::BankBranch(name) => self
                .banks
                .branches
                .get(name)
                .map_or(0, |b| b.vault_cash as i64),
        }
    }

    /// Unified zero-sum cash transfer across citizen, shop treasury, org, and bank branch ledgers.
    /// Pre-validates both endpoints before mutating either balance.
    pub fn transfer_funds(
        &mut self,
        from: AccountKind<'_>,
        to: AccountKind<'_>,
        amount: i64,
    ) -> bool {
        if amount <= 0 {
            return false;
        }
        let from_ok = match from {
            AccountKind::Citizen(id) => self
                .npc_finances
                .accounts
                .get(&id)
                .and_then(|a| a.cash.checked_sub(amount))
                .is_some_and(|rem| rem >= 0),
            AccountKind::Treasury(name) => self
                .town_stock
                .shop_treasury
                .get(name)
                .and_then(|v| v.checked_sub(amount))
                .is_some_and(|rem| rem >= 0),
            AccountKind::Org(id) => self
                .orgs
                .orgs
                .get(&id)
                .and_then(|o| o.treasury.checked_sub(amount))
                .is_some_and(|rem| rem >= 0),
            AccountKind::BankBranch(name) => u32::try_from(amount).ok().is_some_and(|amt| {
                self.banks
                    .branches
                    .get(name)
                    .and_then(|b| b.vault_cash.checked_sub(amt))
                    .is_some()
            }),
        };
        if !from_ok {
            return false;
        }
        if from == to {
            return true;
        }
        let to_ok = match to {
            AccountKind::Citizen(id) => self
                .npc_finances
                .accounts
                .get(&id)
                .and_then(|a| a.cash.checked_add(amount))
                .is_some(),
            AccountKind::Treasury(name) => self
                .town_stock
                .shop_treasury
                .get(name)
                .and_then(|v| v.checked_add(amount))
                .is_some(),
            AccountKind::Org(id) => self
                .orgs
                .orgs
                .get(&id)
                .and_then(|o| o.treasury.checked_add(amount))
                .is_some(),
            AccountKind::BankBranch(name) => u32::try_from(amount).ok().is_some_and(|amt| {
                self.banks
                    .branches
                    .get(name)
                    .and_then(|b| b.vault_cash.checked_add(amt))
                    .is_some()
            }),
        };
        if !to_ok {
            return false;
        }
        match from {
            AccountKind::Citizen(id) => {
                if let Some(a) = self.npc_finances.accounts.get_mut(&id) {
                    a.cash -= amount;
                }
            }
            AccountKind::Treasury(name) => {
                if let Some(v) = self.town_stock.shop_treasury.get_mut(name) {
                    *v -= amount;
                }
            }
            AccountKind::Org(id) => {
                if let Some(o) = self.orgs.orgs.get_mut(&id) {
                    o.treasury -= amount;
                }
            }
            AccountKind::BankBranch(name) => {
                if let Ok(amt) = u32::try_from(amount)
                    && let Some(b) = self.banks.branches.get_mut(name)
                {
                    b.vault_cash -= amt;
                }
            }
        }
        match to {
            AccountKind::Citizen(id) => {
                if let Some(a) = self.npc_finances.accounts.get_mut(&id) {
                    a.cash += amount;
                }
            }
            AccountKind::Treasury(name) => {
                if let Some(v) = self.town_stock.shop_treasury.get_mut(name) {
                    *v += amount;
                }
            }
            AccountKind::Org(id) => {
                if let Some(o) = self.orgs.orgs.get_mut(&id) {
                    o.treasury += amount;
                }
            }
            AccountKind::BankBranch(name) => {
                if let Ok(amt) = u32::try_from(amount)
                    && let Some(b) = self.banks.branches.get_mut(name)
                {
                    b.vault_cash += amt;
                }
            }
        }
        true
    }

    /// Advance off-screen citizen vitals, consuming carried rations or buying
    /// a conserved meal through `purchase` + `town_stock`. Returns meals consumed.
    pub fn step_offscreen_citizens(&mut self, tick: u64) -> u32 {
        let _ = tick;
        let ids: Vec<u64> = self
            .citizen_bodies
            .iter()
            .filter_map(|(&id, b)| b.alive.then_some(id))
            .collect();
        let mut meals = 0u32;
        for id in ids {
            let mut needs_meal = false;
            if let Some(body) = self.citizen_bodies.get_mut(&id) {
                body.hunger = (body.hunger - 0.025).clamp(0.0, 1.0);
                body.thirst = (body.thirst - 0.035).clamp(0.0, 1.0);
                body.rest = (body.rest - 0.015).clamp(0.0, 1.0);
                if body.thirst < 0.45 && body.water_units > 0 {
                    body.water_units -= 1;
                    body.thirst = (body.thirst + 0.50).min(1.0);
                }
                if body.hunger < 0.45 {
                    if body.food_units > 0 {
                        body.food_units -= 1;
                        body.hunger = (body.hunger + 0.45).min(1.0);
                        meals += 1;
                    } else {
                        needs_meal = true;
                    }
                }
            }
            if needs_meal {
                let stock_key = ["market_food", "bakery_bread", "food"]
                    .into_iter()
                    .find(|k| self.town_stock.stock_of(k) > 0);
                if let Some(key) = stock_key
                    && self.purchase(id, 10, Some("market"), Some((key, 1)))
                {
                    if let Some(body) = self.citizen_bodies.get_mut(&id) {
                        body.hunger = (body.hunger + 0.45).min(1.0);
                    }
                    meals += 1;
                }
            }
        }
        meals
    }

    /// Citizen-symmetric autonomous placement of a new modular `Build` piece.
    /// Validates conserved wood + `$20` fee into `"town_civic"`, places the piece,
    /// applies positive property appraisal delta, records `BUILD_NEW`, and awards Engineering XP.
    pub fn autonomous_place_build_piece(
        &mut self,
        group: &str,
        kind: crate::building::Kind,
        slot: Slot,
        actor: Representative,
        name: &str,
        tick: u64,
    ) -> Result<i64, &'static str> {
        if !self.npc_finances.represents_worker(actor) {
            return Err("Builder unavailable.");
        }
        if !self.build.may_build(group, slot) {
            return Err("No build privilege at this slot.");
        }
        if self.build.pieces.contains_key(&slot) {
            return Err("Building slot is already occupied.");
        }
        let stock_key = WOOD_STOCK
            .iter()
            .copied()
            .find(|k| self.town_stock.stock_of(k) > 0)
            .ok_or("Required conserved wood is out of stock.")?;
        if !self.can_purchase(
            actor.account,
            BUILD_NEW_COST,
            Some("town_civic"),
            Some((stock_key, 1)),
        ) {
            return Err("Need $20 and conserved wood to build.");
        }
        self.build
            .place(group, kind, slot, (slot.x, slot.z))
            .map_err(|_| "Building piece placement refused.")?;
        if !self.charge_with_stock(
            actor.account,
            BUILD_NEW_COST,
            "town_civic",
            Some((stock_key, 1)),
        ) {
            self.build.pieces.remove(&slot);
            return Err("Build purchase rejected. No charge.");
        }
        let centre = slot.centre();
        let value_delta = kind.base_appraisal_value().max(15);
        let _ = self
            .properties
            .apply_component_delta(centre[0], centre[2], value_delta);
        let site = site_key(glam::Vec3::from_array(centre));
        self.supply_history
            .record(BUILD_NEW, site, actor.citizen, name, 1, 1)
            .last_taken = Some(tick);
        self.credit_service(actor.citizen);
        let is_player = self
            .npc_finances
            .worker(actor.account)
            .is_some_and(|a| a.player_controlled);
        let skills = if is_player {
            &mut self.perks
        } else {
            self.actor_skills.entry(actor.account).or_default()
        };
        let _ = skills.gain_xp(crate::skill_tree::Discipline::Engineering, 20.0);
        Ok(value_delta)
    }

    /// Atomic part purchase + assembly attach (Row #45: MD03-MD06).
    /// Validates representative, chassis, fit check, conserved cash, and optional
    /// conserved shop stock BEFORE mutating any money, stock, or `ItemStack`.
    pub fn transact_assembly_part(
        &mut self,
        stack: &mut crate::item::ItemStack,
        part: crate::item::PartSpec,
        actor: super::trade::Representative,
        till: &str,
        stock_key: Option<&str>,
        tick: u64,
    ) -> Result<crate::item::AssemblySummary, &'static str> {
        if !self.npc_finances.represents_worker(actor) {
            return Err("Buyer unavailable.");
        }
        let Some(assembled) = stack.assembled.as_ref() else {
            return Err("Item is not an assembly chassis.");
        };
        assembled.fit_check(&part).map_err(|err| match err {
            crate::item::AssemblyError::IncompatibleSlot => "Part does not fit this chassis.",
            crate::item::AssemblyError::SlotOccupied => "Assembly slot already occupied.",
            crate::item::AssemblyError::BrokenPart => "Part is broken.",
            crate::item::AssemblyError::InvalidSpec => "Invalid part specification.",
            crate::item::AssemblyError::SlotEmpty => "Assembly slot empty.",
            crate::item::AssemblyError::NotOperational => "Assembly not operational.",
        })?;
        let cost = part.cost.max(0);
        let stock_req = stock_key.map(|key| (key, 1u32));
        if !self.can_purchase(actor.account, cost, Some(till), stock_req) {
            return Err(
                if stock_key.is_some_and(|k| self.town_stock.stock_of(k) == 0) {
                    "Out of conserved part stock."
                } else {
                    "Insufficient funds for part."
                },
            );
        }
        if !self.purchase(actor.account, cost, Some(till), stock_req) {
            return Err("Transaction rejected.");
        }
        let Some(assembled_mut) = stack.assembled.as_mut() else {
            return Err("Item is not an assembly chassis.");
        };
        let summary = assembled_mut
            .attach_part(part)
            .map_err(|_| "Assembly attach failed.")?;
        let _ = tick;
        Ok(summary)
    }

    /// Citizen-symmetric repair for a damaged modular `Build` piece.
    /// Settles conserved cash + conserved stock, restores full piece health,
    /// compounds property value on any enclosing parcel deed, records supply
    /// attribution, credits town service, and awards Engineering XP.
    pub fn repair_build_piece(
        &mut self,
        slot: Slot,
        actor: Representative,
        name: &str,
        tick: u64,
    ) -> Result<f32, &'static str> {
        if !self.npc_finances.represents_worker(actor) {
            return Err("Repairer unavailable.");
        }
        let (grade, kind, missing) = {
            let piece = self
                .build
                .pieces
                .get(&slot)
                .ok_or("No building piece at this slot.")?;
            if !piece.is_damaged() {
                return Err("Building piece is already intact.");
            }
            let missing = (piece.grade.health() - piece.health).max(0.0);
            (piece.grade, piece.kind, missing)
        };
        if !self.can_purchase(actor.account, BUILD_REPAIR_COST, Some("market"), None) {
            return Err("Need $15 to repair this building piece.");
        }
        let stock_key = build_stock_keys(grade)
            .iter()
            .copied()
            .find(|k| self.town_stock.stock_of(k) > 0)
            .ok_or("Required conserved repair material is out of stock.")?;
        if !self.charge_with_stock(
            actor.account,
            BUILD_REPAIR_COST,
            "market",
            Some((stock_key, 1)),
        ) {
            return Err("Repair unavailable. No charge.");
        }
        if !self.build.repair(slot, missing + 1.0) {
            return Err("Building piece could not be repaired.");
        }
        let centre = slot.centre();
        let value_delta = ((kind.base_appraisal_value() as f32) * 0.15)
            .round()
            .max(10.0) as i64;
        let _ = self
            .properties
            .apply_component_delta(centre[0], centre[2], value_delta);
        let site = site_key(glam::Vec3::from_array(centre));
        let units = missing.round().max(1.0) as u32;
        self.supply_history
            .record(BUILD_REPAIR_KEY, site, actor.citizen, name, units, 1)
            .last_taken = Some(tick);
        self.credit_service(actor.citizen);
        let is_player = self
            .npc_finances
            .worker(actor.account)
            .is_some_and(|a| a.player_controlled);
        let skills = if is_player {
            &mut self.perks
        } else {
            self.actor_skills.entry(actor.account).or_default()
        };
        let _ = skills.gain_xp(crate::skill_tree::Discipline::Engineering, 18.0);
        Ok(missing)
    }

    /// Citizen-symmetric grade upgrade for an intact modular `Build` piece.
    /// Verifies cupboard build privilege, settles conserved cash + stock,
    /// upgrades the piece grade, compounds enclosing parcel property value,
    /// records supply attribution, credits town service, and awards Engineering XP.
    pub fn upgrade_build_piece(
        &mut self,
        group: &str,
        slot: Slot,
        actor: Representative,
        name: &str,
        tick: u64,
    ) -> Result<Grade, &'static str> {
        if !self.npc_finances.represents_worker(actor) {
            return Err("Builder unavailable.");
        }
        if !self.build.may_build(group, slot) {
            return Err("No build privilege at this slot.");
        }
        let (kind, old_grade, next_grade) = {
            let piece = self
                .build
                .pieces
                .get(&slot)
                .ok_or("No building piece at this slot.")?;
            if piece.is_damaged() {
                return Err("Repair damaged piece before upgrading.");
            }
            let next = piece
                .grade
                .next()
                .ok_or("Building piece is already at maximum grade.")?;
            (piece.kind, piece.grade, next)
        };
        let cash_cost = build_upgrade_cash_cost(next_grade);
        if !self.can_purchase(actor.account, cash_cost, Some("market"), None) {
            return Err("Insufficient funds to upgrade this building piece.");
        }
        let stock_key = build_stock_keys(next_grade)
            .iter()
            .copied()
            .find(|k| self.town_stock.stock_of(k) > 0)
            .ok_or("Required conserved upgrade material is out of stock.")?;
        if !self.charge_with_stock(actor.account, cash_cost, "market", Some((stock_key, 1))) {
            return Err("Upgrade unavailable. No charge.");
        }
        let upgraded = self
            .build
            .upgrade(group, slot)
            .ok_or("Building piece upgrade refused.")?;
        let centre = slot.centre();
        let mult_delta = (upgraded.value_multiplier() - old_grade.value_multiplier()).max(0.25);
        let value_delta = ((kind.base_appraisal_value() as f32) * mult_delta)
            .round()
            .max(15.0) as i64;
        let _ = self
            .properties
            .apply_component_delta(centre[0], centre[2], value_delta);
        let site = site_key(glam::Vec3::from_array(centre));
        let units = u32::try_from(cash_cost.max(0)).unwrap_or(u32::MAX);
        self.supply_history
            .record(BUILD_UPGRADE_KEY, site, actor.citizen, name, units, 1)
            .last_taken = Some(tick);
        self.credit_service(actor.citizen);
        let is_player = self
            .npc_finances
            .worker(actor.account)
            .is_some_and(|a| a.player_controlled);
        let skills = if is_player {
            &mut self.perks
        } else {
            self.actor_skills.entry(actor.account).or_default()
        };
        let _ = skills.gain_xp(crate::skill_tree::Discipline::Engineering, 25.0);
        Ok(upgraded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::Kind;
    use crate::property::{ParcelBounds, PropertyKind};
    use crate::universe::site_upgrades::{PhysicalCondition, SiteImprovement, TIER1_MAX_HP};

    #[test]
    fn citizen_relations_relocate_remaps_keys_and_values() {
        let mut rel = CitizenRelations::default();
        rel.friends_of_mut(10).insert(20, ("Bob".into(), 2));
        rel.friends_of_mut(30).insert(10, ("Alice".into(), 3));
        rel.set_companion(10, Some((20, "Bob".into())));
        rel.set_companion(30, Some((10, "Alice".into())));
        rel.squad_of_mut(10).extend([20, 30]);
        rel.squad_of_mut(30).extend([10, 40]);
        rel.compounds_of_mut(10).push("tonic".into());

        rel.relocate(CitizenMove { from: 10, to: 99 });

        assert!(rel.friends_of(10).is_none());
        assert_eq!(
            rel.friends_of(99).and_then(|m| m.get(&20)).map(|(_, t)| *t),
            Some(2)
        );
        assert_eq!(
            rel.friends_of(30).and_then(|m| m.get(&99)).map(|(_, t)| *t),
            Some(3)
        );
        assert!(rel.friends_of(30).and_then(|m| m.get(&10)).is_none());
        assert_eq!(rel.companion_of(99), Some(&(20, "Bob".into())));
        assert_eq!(rel.companion_of(30), Some(&(99, "Alice".into())));
        assert_eq!(rel.squad_of(99), &[20, 30]);
        assert_eq!(rel.squad_of(30), &[99, 40]);
        assert_eq!(rel.compounds_of(99), &["tonic".to_string()]);
    }

    #[test]
    fn choose_citizen_goal_prioritizes_damaged_build_and_site() {
        let mut u = UniverseSim::default();
        let slot = Slot::cell(2, 3, 0);
        u.build
            .place("player", Kind::Foundation, slot, (2, 3))
            .unwrap();
        u.build.damage_at(slot, 4.0, false);

        let site = [10, 0, 20];
        let mut cond = PhysicalCondition::intact(TIER1_MAX_HP);
        cond.apply_damage(20);
        u.site_upgrades.entries.insert(
            (SiteKind::Workplace, site),
            SiteImprovement {
                kind: SiteKind::Workplace,
                site,
                tier: 1,
                owner: 1,
                owner_name: "Alice".into(),
                invested: 40,
                tick: 1,
                condition: cond,
            },
        );

        let input = CitizenDecisionInput {
            actor: 1,
            cash: 100,
            engineering_level: 2,
            has_unmined_vein: true,
        };
        assert_eq!(
            u.choose_citizen_goal(input),
            Some(CitizenGoal::RepairBuildPiece(slot))
        );

        u.build.repair(slot, 100.0);
        assert_eq!(
            u.choose_citizen_goal(input),
            Some(CitizenGoal::RepairSite(SiteKind::Workplace, site))
        );

        u.site_upgrades
            .entries
            .get_mut(&(SiteKind::Workplace, site))
            .unwrap()
            .condition
            .repair(20);
        assert_eq!(
            u.choose_citizen_goal(input),
            Some(CitizenGoal::ProspectUnderground)
        );
    }

    #[test]
    fn repair_and_upgrade_build_piece_compound_property_value() {
        let mut u = UniverseSim::default();
        u.ensure_account(1, 1, "bank", 500);
        u.npc_finances.bind_control(1, Some(1));
        u.town_stock.add_stock("wood", 5);
        u.town_stock.add_stock("scrap", 5);

        let slot = Slot::cell(1, 1, 0);
        let centre = slot.centre();
        let deed_id = u.properties.register_parcel(
            "Workshop Lot",
            "Plaza",
            PropertyKind::Warehouse,
            "player",
            ParcelBounds {
                min_x: centre[0] - 10.0,
                max_x: centre[0] + 10.0,
                min_z: centre[2] - 10.0,
                max_z: centre[2] + 10.0,
            },
            1,
            false,
        );
        let initial_value = u.properties.deeds[&deed_id].market_value;
        u.build
            .place("player", Kind::Foundation, slot, (1, 1))
            .unwrap();
        u.build.damage_at(slot, 4.0, false);

        let actor = Representative {
            account: 1,
            citizen: 1,
        };
        let repaired = u.repair_build_piece(slot, actor, "Alice", 10).unwrap();
        assert!(repaired > 0.0);
        let val_after_repair = u.properties.deeds[&deed_id].market_value;
        assert!(val_after_repair > initial_value);

        let next_grade = u
            .upgrade_build_piece("player", slot, actor, "Alice", 11)
            .unwrap();
        assert_eq!(next_grade, Grade::Wood);
        let val_after_upgrade = u.properties.deeds[&deed_id].market_value;
        assert!(val_after_upgrade > val_after_repair);
    }

    #[test]
    fn reinforce_home_shelter_compounds_storm_and_utility_multipliers() {
        let mut u = UniverseSim::default();
        u.ensure_account(1, 1, "bank", 500);
        u.npc_finances.bind_control(1, Some(1));
        u.town_stock.add_stock("wood", 5);
        u.town_stock.add_stock("scrap", 5);
        let actor = Representative {
            account: 1,
            citizen: 1,
        };

        assert!((u.shelter_storm_damage_multiplier() - 1.0).abs() < 1e-5);
        assert!((u.shelter_utility_multiplier() - 1.0).abs() < 1e-5);

        assert_eq!(
            u.reinforce_home_shelter(actor, "Alice", [0, 0, 0], 10),
            Ok(1)
        );
        assert!((u.shelter_storm_damage_multiplier() - 0.70).abs() < 1e-5);
        assert!((u.shelter_utility_multiplier() - 0.85).abs() < 1e-5);

        assert_eq!(
            u.reinforce_home_shelter(actor, "Alice", [0, 0, 0], 11),
            Ok(2)
        );
        assert!((u.shelter_storm_damage_multiplier() - 0.40).abs() < 1e-5);
        assert!((u.shelter_utility_multiplier() - 0.70).abs() < 1e-5);
        assert_eq!(u.shelter_seal_by, Some((1, "Alice".to_string())));
    }

    #[test]
    fn citizen_credit_terms_reward_service_and_penalize_wanted_status() {
        let mut u = UniverseSim::default();
        u.ensure_account(1, 1, "bank", 500);
        u.npc_finances.bind_control(1, Some(1));

        let t0 = u.citizen_credit_terms(1);
        assert_eq!(t0.tier, 0);
        assert!((t0.daily_interest_rate - 0.008).abs() < 1e-5);
        assert!((t0.down_payment_ratio - 0.20).abs() < 1e-5);

        u.credit_service(1);
        u.credit_service(1);
        let t1 = u.citizen_credit_terms(1);
        assert_eq!(t1.tier, 1);
        assert!((t1.daily_interest_rate - 0.005).abs() < 1e-5);
        assert!((t1.down_payment_ratio - 0.15).abs() < 1e-5);

        u.credit_service(1);
        u.credit_service(1);
        let t2 = u.citizen_credit_terms(1);
        assert_eq!(t2.tier, 2);
        assert!((t2.daily_interest_rate - 0.003).abs() < 1e-5);
        assert!((t2.down_payment_ratio - 0.10).abs() < 1e-5);

        u.wanted.log_cctv("town", "player", false, false, 1);
        let penalized = u.citizen_credit_terms(1);
        assert_eq!(penalized.tier, 0);
        assert!((penalized.daily_interest_rate - 0.008).abs() < 1e-5);
    }

    #[test]
    fn estate_will_vs_intestate_settlement_compounds_succession() {
        let mut u = UniverseSim::default();
        u.banks.open_branch("bank", "town", 50_000, 0.002);
        u.ensure_account(10, 1, "bank", 200);
        u.ensure_account(20, 1, "bank", 100);
        u.ensure_account(30, 1, "bank", 200);
        u.ensure_account(40, 1, "bank", 100);

        let deed_a = u.properties.register_parcel(
            "Will House",
            "Plaza",
            PropertyKind::House,
            crate::wanted::WantedWorld::resident_key(10),
            ParcelBounds {
                min_x: 0.0,
                max_x: 10.0,
                min_z: 0.0,
                max_z: 10.0,
            },
            1,
            false,
        );
        let deed_b = u.properties.register_parcel(
            "Intestate House",
            "Plaza",
            PropertyKind::House,
            crate::wanted::WantedWorld::resident_key(30),
            ParcelBounds {
                min_x: 20.0,
                max_x: 30.0,
                min_z: 0.0,
                max_z: 10.0,
            },
            1,
            false,
        );

        let owner = Representative {
            account: 10,
            citizen: 10,
        };
        assert!(u.designate_heir(owner, 10, "Alice", 1).is_err());
        assert_eq!(u.designate_heir(owner, 20, "Alice", 2), Ok(()));
        // Cash left on 10 is 200 - 25 = 175
        let with_will = u.settle_estate(10, 20, 10);
        assert!(with_will.had_will);
        assert_eq!(with_will.deeds_transferred, 1);
        assert_eq!(with_will.probate_tax, (175 * 15) / 100);
        assert_eq!(with_will.cash_transferred, 175 - with_will.probate_tax);
        assert!(!u.properties.deeds[&deed_a].for_sale);
        assert_eq!(
            u.properties.deeds[&deed_a].owner,
            crate::wanted::WantedWorld::resident_key(20)
        );

        let intestate = u.settle_estate(30, 40, 11);
        assert!(!intestate.had_will);
        assert_eq!(intestate.deeds_transferred, 0);
        assert_eq!(intestate.probate_tax, 100);
        assert_eq!(intestate.cash_transferred, 100);
        assert!(u.properties.deeds[&deed_b].for_sale);
        assert_eq!(u.estate_records.len(), 2);
    }

    #[test]
    fn crime_ledger_and_phone_relocate_cleanly() {
        let mut u = UniverseSim::default();
        u.crime_cases
            .set_last_crime(10, Some(([1.0, 2.0, 3.0], 42)));
        u.crime_cases.set_tracked_bounty(10, Some(20));
        u.crime_cases.set_escorting(30, Some((10, "Alice".into())));
        u.phone_of_mut(10).hustle_earned = 777;

        u.relocate(CitizenMove { from: 10, to: 99 });

        assert_eq!(u.crime_cases.last_crime_of(10), None);
        assert_eq!(u.crime_cases.last_crime_of(99), Some(([1.0, 2.0, 3.0], 42)));
        assert_eq!(u.crime_cases.tracked_bounty_of(99), Some(20));
        assert_eq!(u.crime_cases.escorting_of(30), Some(&(99, "Alice".into())));
        assert!(u.phone_of(10).is_none());
        assert_eq!(u.phone_of(99).map(|p| p.hustle_earned), Some(777));
    }

    #[test]
    fn storm_state_forecast_caches_and_eq_ignores_cache() {
        let a = StormState {
            shifts: 2,
            at: Some(500.0),
            ..Default::default()
        };
        let b = a.clone();
        assert_eq!(a, b);
        let f1 = a.forecast(12345);
        let f2 = a.forecast(12345);
        assert!(std::sync::Arc::ptr_eq(&f1, &f2));
        assert_eq!(a, b);
        assert!((a.seconds_until_start(420.0) - 80.0).abs() < 1e-4);
    }

    #[test]
    fn event_ledger_lasts_and_weather_work() {
        let mut ledger = EventLedger::default();
        assert!(ledger.is_empty());
        ledger.lasting.push((
            crate::event::Lasting::Weather(crate::weather::Weather::Rain),
            200.0,
        ));
        assert!(!ledger.is_empty());
        assert!(ledger.lasts(
            crate::event::Lasting::Weather(crate::weather::Weather::Rain),
            150.0
        ));
        assert!(!ledger.lasts(
            crate::event::Lasting::Weather(crate::weather::Weather::Rain),
            250.0
        ));
        assert_eq!(ledger.weather(150.0), Some(crate::weather::Weather::Rain));
        assert_eq!(ledger.weather(250.0), None);
    }

    #[test]
    fn row45_atomic_lamp_and_pump_transactions_preserve_conservation_on_reject() {
        use crate::item::{
            AssembledState, AssemblySlot, ItemDef, ItemKind, ItemStack, PartSpec, create,
        };

        let mut u = UniverseSim::default();
        let buyer = Representative {
            account: 10,
            citizen: 10,
        };
        u.ensure_account(10, 10, "bank", 200);
        u.town_stock
            .shop_treasury
            .insert("hardware".to_string(), 100);
        u.town_stock.add_stock("hardware_parts", 6);

        let make_stack = |name: &str, chassis: AssembledState| {
            let def = ItemDef {
                name: name.to_string(),
                description: String::new(),
                unique: false,
                kind: ItemKind::Deployable,
                max_stack: 1,
                quality_siblings: 1,
                combat: None,
                food: None,
                storage: None,
                armor: None,
                good_for: Default::default(),
                picture: None,
                layer_slots: Vec::new(),
                breaks_when_struck: false,
                holds_litres: None,
                carry_slots: 0,
            };
            let mut st = create(&def, 1, &[], 0.0, 1);
            st.assembled = Some(chassis);
            st
        };

        let mut lamp = make_stack("lamp", AssembledState::lamp_chassis());
        // Rejected incompatible part must leave cash, till, stock, and stack untouched.
        let before_cash = u.npc_finances.cash_of(10);
        let before_till = u.town_stock.shop_treasury["hardware"];
        let before_stock = u.town_stock.stock_of("hardware_parts");
        let before_lamp = lamp.clone();
        assert!(
            u.transact_assembly_part(
                &mut lamp,
                PartSpec::pump_impeller(),
                buyer,
                "hardware",
                Some("hardware_parts"),
                1
            )
            .is_err()
        );
        assert_eq!(u.npc_finances.cash_of(10), before_cash);
        assert_eq!(u.town_stock.shop_treasury["hardware"], before_till);
        assert_eq!(u.town_stock.stock_of("hardware_parts"), before_stock);
        assert_eq!(lamp, before_lamp);

        // Build complete lamp atomically (cost 12 + 24 + 18 = 54, 3 stock).
        u.transact_assembly_part(
            &mut lamp,
            PartSpec::lamp_frame(),
            buyer,
            "hardware",
            Some("hardware_parts"),
            2,
        )
        .expect("lamp frame");
        u.transact_assembly_part(
            &mut lamp,
            PartSpec::lamp_cell(),
            buyer,
            "hardware",
            Some("hardware_parts"),
            3,
        )
        .expect("lamp cell");
        let lamp_sum = u
            .transact_assembly_part(
                &mut lamp,
                PartSpec::lamp_bulb(),
                buyer,
                "hardware",
                Some("hardware_parts"),
                4,
            )
            .expect("lamp bulb");
        assert!(lamp_sum.operational && lamp_sum.light_lux > 400.0 && lamp_sum.power_kw > 0.0);
        assert_eq!(u.npc_finances.cash_of(10), 200 - 54);
        assert_eq!(u.town_stock.shop_treasury["hardware"], 100 + 54);
        assert_eq!(u.town_stock.stock_of("hardware_parts"), 3);

        // Use + wear + detach + reload roundtrip on lamp.
        let worn_lamp = lamp
            .assembled
            .as_mut()
            .expect("lamp")
            .use_assembled(0.2)
            .expect("wear");
        assert!(worn_lamp.light_lux < lamp_sum.light_lux);
        let lamp_rt: ItemStack =
            serde_json::from_str(&serde_json::to_string(&lamp).expect("ser")).expect("de");
        assert_eq!(lamp_rt, lamp);
        let (_, detached) = lamp
            .assembled
            .as_mut()
            .expect("lamp")
            .detach_part(AssemblySlot::Power)
            .expect("detach");
        assert!(!detached.operational);

        // Build complete pump atomically (cost 28 + 40 + 34 = 102, 3 stock).
        let mut pump = make_stack("pump", AssembledState::pump_chassis());
        u.transact_assembly_part(
            &mut pump,
            PartSpec::pump_frame(),
            buyer,
            "hardware",
            Some("hardware_parts"),
            5,
        )
        .expect("pump frame");
        u.transact_assembly_part(
            &mut pump,
            PartSpec::pump_cell(),
            buyer,
            "hardware",
            Some("hardware_parts"),
            6,
        )
        .expect("pump cell");
        let pump_sum = u
            .transact_assembly_part(
                &mut pump,
                PartSpec::pump_impeller(),
                buyer,
                "hardware",
                Some("hardware_parts"),
                7,
            )
            .expect("pump impeller");
        assert!(pump_sum.operational && pump_sum.flow_lpm > 40.0 && pump_sum.power_kw > 0.0);
        assert_eq!(u.npc_finances.cash_of(10), 200 - 54 - 102);
        assert_eq!(u.town_stock.shop_treasury["hardware"], 100 + 54 + 102);
        assert_eq!(u.town_stock.stock_of("hardware_parts"), 0);

        // Out-of-stock rejection preserves cash, till, stock, and stack.
        let mut pump2 = make_stack("pump", AssembledState::pump_chassis());
        let snap_cash = u.npc_finances.cash_of(10);
        let snap_till = u.town_stock.shop_treasury["hardware"];
        assert!(
            u.transact_assembly_part(
                &mut pump2,
                PartSpec::pump_frame(),
                buyer,
                "hardware",
                Some("hardware_parts"),
                8
            )
            .is_err()
        );
        assert_eq!(u.npc_finances.cash_of(10), snap_cash);
        assert_eq!(u.town_stock.shop_treasury["hardware"], snap_till);
        assert!(pump2.assembled.as_ref().expect("pump2").parts.is_empty());
    }

    #[test]
    fn transfer_funds_conserves_cash_across_all_four_account_kinds() {
        let mut u = UniverseSim::default();
        u.ensure_account(10, 10, "Alice", 100);
        u.town_stock.shop_treasury.insert("market".to_string(), 80);
        let org_id = u.orgs.found(
            7,
            crate::organizations::OrgKind::Civic,
            "Plaza",
            10,
            None,
            60,
            &mut u.economy.market.prices,
        );
        u.banks.open_branch("Central", "Town", 40, 0.02);

        let total = |u: &UniverseSim| {
            u.balance_of(AccountKind::Citizen(10))
                + u.balance_of(AccountKind::Treasury("market"))
                + u.balance_of(AccountKind::Org(org_id))
                + u.balance_of(AccountKind::BankBranch("Central"))
        };
        assert_eq!(total(&u), 280);

        assert!(u.transfer_funds(
            AccountKind::Citizen(10),
            AccountKind::Treasury("market"),
            25
        ));
        assert!(u.transfer_funds(
            AccountKind::Treasury("market"),
            AccountKind::Org(org_id),
            30
        ));
        assert!(u.transfer_funds(
            AccountKind::Org(org_id),
            AccountKind::BankBranch("Central"),
            15
        ));
        assert!(u.transfer_funds(
            AccountKind::BankBranch("Central"),
            AccountKind::Citizen(10),
            10
        ));
        assert_eq!(total(&u), 280);
        assert_eq!(u.balance_of(AccountKind::Citizen(10)), 85);
        assert_eq!(u.balance_of(AccountKind::Treasury("market")), 75);
        assert_eq!(u.balance_of(AccountKind::Org(org_id)), 75);
        assert_eq!(u.balance_of(AccountKind::BankBranch("Central")), 45);

        // Overdraft rejection must preserve every balance exactly.
        assert!(!u.transfer_funds(
            AccountKind::BankBranch("Central"),
            AccountKind::Citizen(10),
            999
        ));
        assert_eq!(total(&u), 280);
    }

    #[test]
    fn offscreen_citizens_consume_and_buy_conserved_meals() {
        let mut u = UniverseSim::default();
        u.ensure_account(20, 20, "Bob", 50);
        u.town_stock.shop_treasury.insert("market".to_string(), 10);
        u.town_stock.add_stock("market_food", 3);
        u.citizen_bodies.insert(
            20,
            CitizenBodyState {
                health: 100.0,
                max_health: 100.0,
                hunger: 0.40,
                thirst: 0.40,
                stamina: 1.0,
                rest: 0.9,
                pos: [1.0, 0.0, 2.0],
                alive: true,
                food_units: 1,
                water_units: 1,
            },
        );

        // First step eats carried food_units (1 -> 0) and drinks carried water_units (1 -> 0).
        let eaten1 = u.step_offscreen_citizens(100);
        assert_eq!(eaten1, 1);
        let b1 = &u.citizen_bodies[&20];
        assert_eq!(b1.food_units, 0);
        assert_eq!(b1.water_units, 0);
        assert_eq!(u.npc_finances.cash_of(20), 50);

        // Drop hunger below threshold with 0 carried food -> buys conserved meal ($10 -> market).
        u.citizen_bodies.get_mut(&20).expect("body").hunger = 0.30;
        let eaten2 = u.step_offscreen_citizens(200);
        assert_eq!(eaten2, 1);
        assert_eq!(u.npc_finances.cash_of(20), 40);
        assert_eq!(u.town_stock.shop_treasury["market"], 20);
        assert_eq!(u.town_stock.stock_of("market_food"), 2);
    }

    #[test]
    fn autonomous_place_build_piece_expands_property_value() {
        let mut u = UniverseSim::default();
        u.ensure_account(30, 30, "Cara", 100);
        u.town_stock
            .shop_treasury
            .insert("town_civic".to_string(), 50);
        u.town_stock.add_stock("market_wood", 4);
        let slot = Slot::cell(2, 3, 0);
        let centre = slot.centre();
        let deed_id = u.properties.register_parcel(
            "East Lot",
            "Plaza",
            PropertyKind::Warehouse,
            "player",
            ParcelBounds {
                min_x: centre[0] - 10.0,
                max_x: centre[0] + 10.0,
                min_z: centre[2] - 10.0,
                max_z: centre[2] + 10.0,
            },
            1,
            false,
        );
        let before_val = u.properties.deeds[&deed_id].market_value;

        let actor = Representative {
            citizen: 30,
            account: 30,
        };
        let delta = u
            .autonomous_place_build_piece(
                "town",
                crate::building::Kind::Foundation,
                slot,
                actor,
                "Cara",
                500,
            )
            .expect("autonomous build placement");
        assert!(delta > 0);
        assert!(u.build.pieces.contains_key(&slot));
        assert_eq!(u.npc_finances.cash_of(30), 80);
        assert_eq!(u.town_stock.shop_treasury["town_civic"], 70);
        assert_eq!(u.town_stock.stock_of("market_wood"), 3);
        assert!(u.properties.deeds[&deed_id].market_value > before_val);
        assert_eq!(u.supply_history.withdrawals(BUILD_NEW), 1);
    }

    #[test]
    fn effective_standing_unifies_friends_deeds_and_wanted_penalty() {
        let mut u = UniverseSim::default();
        u.ensure_account(40, 40, "Dora", 100);
        u.ensure_account(41, 41, "Eli", 100);
        let base = u.effective_standing(40, 41);
        assert_eq!(base, 0.0);

        u.relations
            .friends_of_mut(40)
            .insert(41, ("Eli".to_string(), 3));
        u.flourishing.standing_deeds.insert((40, 41), 4);
        let resident_key = crate::wanted::WantedWorld::resident_key(41);
        u.reputation.adjust("town", &resident_key, 20.0, 0.0, 20.0);
        let boosted = u.effective_standing(40, 41);
        assert!(boosted > base + 30.0);

        // Wanted stars penalize unified standing and clamp credit tier to Standard.
        u.wanted.log_cctv("town", &resident_key, true, false, 3);
        let penalized = u.effective_standing(40, 41);
        assert!(penalized < boosted);
        assert_eq!(u.citizen_credit_terms(41).tier, 0);
    }

    #[test]
    fn rival_bunkers_sync_into_faction_bunkers() {
        let mut u = UniverseSim {
            rival_bunkers: vec![
                crate::universe::RivalBunkerState {
                    faction: "bunker_alpha".to_string(),
                    living_members: 4,
                    show_research: 0.95,
                    wall_breached: false,
                    extinct: false,
                },
                crate::universe::RivalBunkerState {
                    faction: "bunker_gone".to_string(),
                    living_members: 0,
                    show_research: 0.2,
                    wall_breached: false,
                    extinct: false,
                },
            ],
            ..Default::default()
        };
        u.faction_bunkers.insert(
            "bunker_gone".to_string(),
            crate::bunker::BunkerComplex::new("bunker_gone", [0.0, 0.0]),
        );

        let _ = u.step_nth_degree_parity_day(1, false, 42);
        assert!(u.rival_bunkers[0].wall_breached);
        assert!(u.rival_bunkers[1].extinct);
        assert!(u.faction_bunkers.contains_key("bunker_alpha"));
        assert!(!u.faction_bunkers["bunker_alpha"].dark_mode);
        assert!(!u.faction_bunkers.contains_key("bunker_gone"));
    }

    #[test]
    fn advance_day_steps_offscreen_citizens_with_conserved_meals() {
        let mut u = UniverseSim::default();
        u.ensure_account(50, 50, "Finn", 80);
        u.town_stock.shop_treasury.insert("market".to_string(), 20);
        u.town_stock.add_stock("market_food", 4);
        u.citizen_bodies.insert(
            50,
            CitizenBodyState {
                health: 100.0,
                max_health: 100.0,
                hunger: 0.30,
                thirst: 0.80,
                stamina: 1.0,
                rest: 0.90,
                pos: [4.0, 0.0, 6.0],
                alive: true,
                food_units: 0,
                water_units: 0,
            },
        );

        let before_food = u.town_stock.stock_of("market_food");
        let _ = u.step_nth_degree_parity_day(1, false, 99);
        assert!(u.town_stock.stock_of("market_food") < before_food);
        assert!(u.citizen_bodies[&50].hunger > 0.50);
    }

    #[test]
    fn retire_personal_state_for_retry_isolates_citizen_and_preserves_history() {
        let mut u = UniverseSim::default();
        u.ensure_account(1, 1, "Household", 250);
        u.town_stock.shop_treasury.insert("market".to_string(), 100);
        // Historical receipt attributed to outgoing citizen #10 must survive retry.
        u.supply_history
            .record("bakery/bread", [1, 0, 2], 10, "Old Host", 2, 1);
        u.relations.set_companion(1, Some((77, "Buddy".into())));
        u.relations.squad_of_mut(1).push(78);
        u.crime_cases.set_tracked_bounty(1, Some(88));
        u.crime_cases.set_escorting(1, Some((89, "Suspect".into())));
        u.set_citizen_jailed(1, Some(9999));
        u.phone_of_mut(1)
            .push_message(10, "Old Host", "old private text");
        u.journals.insert(1, CitizenJournal::default());
        u.citizen_bodies.insert(
            10,
            CitizenBodyState {
                alive: true,
                ..Default::default()
            },
        );

        u.retire_personal_state_for_retry(10, 1, 20);

        // Personal transient state cleared cleanly.
        assert!(u.relations.companion_of(1).is_none());
        assert!(u.relations.squad_of(1).is_empty());
        assert!(u.crime_cases.tracked_bounty_of(1).is_none());
        assert!(u.crime_cases.escorting_of(1).is_none());
        assert!(!u.is_citizen_jailed(1, 500));
        assert!(u.phone_of(1).is_none());
        assert!(!u.journals.contains_key(&1));
        assert!(!u.citizen_bodies.contains_key(&10));
        // Historical receipt and household cash preserved.
        assert_eq!(u.supply_history.withdrawals("bakery/bread"), 1);
        assert_eq!(u.npc_finances.cash_of(1), 250);
    }
}
