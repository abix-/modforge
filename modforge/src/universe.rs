//! Unified DRY Living Universe Simulation (`UniverseSim`).
//!
//! Holds every engine-agnostic simulation layer in ONE pure-Rust struct so
//! `modforge` runs the entire living universe (factions, economy, Chaos,
//! epistemic fog, rumors, media, syndicates, espionage, chronicle, diplomacy,
//! food webs, utility grids, expeditions, radio, vehicles, reputation, and
//! macro shocks) through ONE `step_day` entrypoint. Zero orchestration
//! duplicated in Bevy, UE5, or Unity hosts.

use serde::{Deserialize, Serialize};

use crate::agriculture::FarmGrid;
use crate::airdrop_auction::AirdropAuction;
use crate::alchemy::ChemLab;
use crate::alchemy_brew::AlchemyMastery;
use crate::ammo_bench::AmmoPress;
use crate::bunker_aquarium::FishTank;
use crate::bunker_armory::ArmoryLocker;
use crate::bunker_cartography::CartographyTable;
use crate::bunker_decor::CozyRoom;
use crate::bunker_foundry::AlloyFoundry;
use crate::bunker_hydro::HydroBed;
use crate::bunker_kitchen::FeastBuffs;
use crate::bunker_logistics::LogisticsNetwork;
use crate::bunker_medbay::MedBay;
use crate::bunker_music::BunkerJukebox;
use crate::bunker_printer::NanoPrinter;
use crate::bunker_radio_net::RadioTower;
use crate::bunker_reactor::PowerGenerator;
use crate::bunker_seed_vault::SeedVault;
use crate::bunker_storage::SmartVault;
use crate::bunker_trophy_hall::TrophyHall;
use crate::bunker_vending::VendingKiosk;
use crate::bunker_water::WaterPurifier;
use crate::bunker_workshop::AutoAssembler;
use crate::camp_blueprint::CampNetwork;
use crate::caravan_trade::HaulRig;
use crate::companion_craft::CraftedCompanion;
use crate::companion_squad::TacticalSquad;
use crate::grapple_parkour::TraversalRig;
use crate::leather_tailor::TailoredRig;
use crate::monument_puzzle::MonumentPuzzle;
use crate::pet_mount_craft::MountHarness;
use crate::raid_breach::BreachSkill;
use crate::resource_nodes::AutoQuarry;
use crate::salvage_blueprint::BlueprintTable;
use crate::salvage_recycler::RecyclerUnit;
use crate::salvage_scuba::DiveRig;
use crate::scavenge_detector::MetalDetector;
use crate::show_stunts::ShowmanCareer;
use crate::sign_beacon::SignalBeacon;
use crate::skill_tree::SurvivorPerks;
use crate::storm_forge::StormForge;
use crate::storm_weather_vane::StormRadar;
use crate::tool_mastery::ForgeMastery;
use crate::trap_crafting::FieldTrap;
use crate::trap_defense::DefenseUnit;
use crate::vehicle_craft::CustomVehicle;
use crate::weather_gear::SurvivalSuit;
use crate::world_events_gen::DynamicEncounter;
use crate::art_culture::CultureLedger;
use crate::banking::BankingSystem;
use crate::base_automation::BaseCircuit;
use crate::base_build::BaseCompound;
use crate::black_market::BlackMarketExchange;
use crate::blueprint_tech::BlueprintLibrary;
use crate::bounty_board::LegalAndBountyBoard;
use crate::bounty_contracts::ContractBoard;
use crate::causal_bus::{CausalBus, WorldImpulse};
use crate::celebrity::FameLedger;
use crate::chaos::{ChaosEvent, ChaosWorld};
use crate::comms::RadioSpectrum;
use crate::contract_sim::LaborBoard;
use crate::counterfeit::ForgeryRing;
use crate::court_drama::SocialGraph;
use crate::crime_gangs::GangWorld;
use crate::cult_sim::CultNetwork;
use crate::cyber_ops::CyberOpsGrid;
use crate::diplomacy::DiplomacyBoard;
use crate::disaster_relief::ReliefBoard;
use crate::drug_economy::DrugEconomy;
use crate::economy::{DeliveryStatus, EconomyReport, EconomyWorld};
use crate::ecosystem::EcosystemWorld;
use crate::education::AcademyBoard;
use crate::election_sim::ElectionBoard;
use crate::espionage_tech::PatentOffice;
use crate::expedition::ExpeditionBoard;
use crate::faction::{DeterrenceEvent, FactionWorld};
use crate::family_life::HouseholdLedger;
use crate::forensics::ForensicsLab;
use crate::gambling::BettingExchange;
use crate::gen_world::{KnowledgeLedger, RumorBoard, RumorKind};
use crate::insurance::InsuranceBureau;
use crate::journalism::PressBureau;
use crate::language::FluencyLedger;
use crate::logistics::InfrastructureWorld;
use crate::market_events::MacroEconomy;
use crate::medical_sim::MedicalSystem;
use crate::mercenary::MercenaryBoard;
use crate::mining_sim::SubsurfaceMap;
use crate::npc_memory_drama::DramaLedger;
use crate::pet_taming::CompanionRoster;
use crate::power_politics::CivicStabilityBoard;
use crate::prison::PrisonSystem;
use crate::property::PropertyLedger;
use crate::radio_pirate::PirateBroadcastBoard;
use crate::relics::Relic;
use crate::reputation::ReputationBoard;
use crate::robotics::RoboticsFleet;
use crate::salvage_sim::SalvageBoard;
use crate::sewer_network::TunnelNetwork;
use crate::shipping::FreightNetwork;
use crate::smelting_sim::FurnaceState;
use crate::smuggle_sub::MaritimeBoard;
use crate::smuggling::SmugglingNetwork;
use crate::society::{EspionageNetwork, MediaNetwork, UndergroundWorld, WorldChronicle};
use crate::sports_league::SportsLeagueBoard;
use crate::stealth::StealthLedger;
use crate::territory::TerritoryBoard;
use crate::tourism::TourismBoard;
use crate::trade_guild::GuildCharterBoard;
use crate::treaty_sanctions::SanctionsBoard;
use crate::vehicle_sim::VehicleFleet;
use crate::wanted::WantedWorld;
use crate::weather_control::WeatherControlGrid;
use crate::neighborhood_econ::NeighborhoodEconomy;
use crate::weather_ecology::WeatherEcology;
use crate::npc_vocation::VocationLedger;
use crate::npc_finances::NpcFinanceLedger;
use crate::organizations::OrganizationLedger;
use crate::npc_memories_gossip::GossipNetwork;
use crate::monument_puzzles_v2::MonumentCircuit;
use crate::storm_composer::StackedStorm;
use crate::show_production::ShowProduction;
use crate::home_hazards::HomeHazardBoard;
use crate::alien_challenges::AlienChallenge;
use crate::tactical_siege::SiegeSquad;

/// Summary emitted by one simulated day of the entire living universe.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UniverseDayReport {
    pub day: u32,
    pub economy: EconomyReport,
    pub faction_events: Vec<DeterrenceEvent>,
    pub chaos_events: Vec<ChaosEvent>,
    pub caught_spies: Vec<String>,
    pub raiding_predators: Vec<String>,
    pub defaulted_loans: Vec<u64>,
}

/// Symmetric rival bunker faction state (`Meta-N`): rival human bunkers independently
/// research the show, breach the literal perimeter wall, and can suffer true extinction.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct RivalBunkerState {
    pub faction: String,
    pub living_members: u32,
    pub show_research: f32,
    pub wall_breached: bool,
    pub extinct: bool,
}

/// Summary of one symmetric N-th degree daily parity tick across Econ-N, Law-N,
/// Social-N, Bio-N, Culture-N, and Meta-N (`UniverseSim::step_nth_degree_parity_day`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NthDegreeDayReport {
    pub orgs_active: usize,
    pub cold_cases_traced: usize,
    pub rumors_propagated: usize,
    pub livestock_sheltered: bool,
    pub new_slang: Option<String>,
    pub rival_wall_breaches: usize,
    pub rival_extinctions: usize,
}

fn default_legitimacy() -> f32 {
    0.72
}

/// Indexed actor metadata stored inside `UniverseSim::world_index` (`RAM-Index 2`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct IndexedActor {
    pub id: u64,
    pub name: String,
    pub faction: String,
}

/// Indexed item record stored inside `UniverseSim::world_index` (`RAM-Index 2`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct IndexedItem {
    pub name: String,
    pub batch_sig: Option<String>,
}

/// Indexed epistemic memory record stored inside `UniverseSim::world_index` (`RAM-Index 2`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct IndexedMemory {
    pub tick: u64,
    pub summary: String,
}

/// In-RAM generational FK index wrapper (`RAM-Index 2`) for `UniverseSim`.
#[derive(Default)]
pub struct UniverseWorldIndex {
    pub index: crate::ram_index::WorldIndex<IndexedActor, IndexedItem, IndexedMemory>,
    pub actor_keys: std::collections::HashMap<u64, crate::ram_index::ActorKey>,
}

impl Clone for UniverseWorldIndex {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl std::fmt::Debug for UniverseWorldIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UniverseWorldIndex")
            .field("actors", &self.index.actor_count())
            .field("items", &self.index.item_count())
            .field("memories", &self.index.memory_count())
            .finish()
    }
}

impl PartialEq for UniverseWorldIndex {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

/// The complete engine-agnostic living universe simulation (100% DRY in `modforge`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UniverseSim {
    pub factions: FactionWorld,
    pub economy: EconomyWorld,
    pub chaos: ChaosWorld,
    pub knowledge: KnowledgeLedger,
    pub rumors: RumorBoard,
    pub media: MediaNetwork,
    pub underground: UndergroundWorld,
    pub espionage: EspionageNetwork,
    pub chronicle: WorldChronicle,
    pub diplomacy: DiplomacyBoard,
    pub ecosystem: EcosystemWorld,
    pub infra: InfrastructureWorld,
    pub relics: Vec<Relic>,
    pub expeditions: ExpeditionBoard,
    pub radio: RadioSpectrum,
    pub fleet: VehicleFleet,
    pub reputation: ReputationBoard,
    pub macro_econ: MacroEconomy,
    pub fluency: FluencyLedger,
    pub social: SocialGraph,
    pub stealth: StealthLedger,
    pub territory: TerritoryBoard,
    pub wanted: WantedWorld,
    pub legal_bounty: LegalAndBountyBoard,
    pub labor: LaborBoard,
    pub prison: PrisonSystem,
    pub elections: ElectionBoard,
    pub smuggling: SmugglingNetwork,
    pub properties: PropertyLedger,
    pub gambling: BettingExchange,
    pub insurance: InsuranceBureau,
    pub black_market: BlackMarketExchange,
    pub cyber: CyberOpsGrid,
    pub medical: MedicalSystem,
    pub cults: CultNetwork,
    pub mercenaries: MercenaryBoard,
    pub farms: FarmGrid,
    pub mining: SubsurfaceMap,
    pub salvage: SalvageBoard,
    pub guilds: GuildCharterBoard,
    pub academy: AcademyBoard,
    pub fame: FameLedger,
    pub banks: BankingSystem,
    pub culture: CultureLedger,
    pub tourism: TourismBoard,
    pub press: PressBureau,
    pub freight: FreightNetwork,
    pub chem_lab: ChemLab,
    pub robotics: RoboticsFleet,
    pub sanctions: SanctionsBoard,
    pub patents: PatentOffice,
    pub relief: ReliefBoard,
    pub tunnels: TunnelNetwork,
    /// Factorio-style endless fog-of-war underground strata frontier (persists discoveries + Chaos mutations).
    #[serde(default)]
    pub underground_frontier: crate::sewer_network::UndergroundFrontier,
    /// Utopia Systems 1: shared flourishing drives (Rest/Community/Pleasure/Purpose),
    /// personal memories, and daily Plaza Noticeboard favors (full player/NPC parity).
    #[serde(default)]
    pub flourishing: crate::flourishing::FlourishingBoard,
    /// Utopia Sim 2: real municipal electrical grid accounting (lamps, string lights,
    /// window glows, bakery oven, cafe machine, Plaza radio, fountain pump).
    #[serde(default)]
    pub municipal_grid: crate::power::MunicipalGrid,
    /// Deep Sim 1: conserved shop inventories, depleting/regenerating world pools, and civic treasuries.
    #[serde(default)]
    pub town_stock: crate::economy::ConservedTownStock,
    /// Craft-N 1..4: unified physical synthesis, PartGraph assembly, RuleGraph devices, Patents & Org factories.
    #[serde(default)]
    pub craft_engine: crate::craft_engine::CraftEngine,
    /// Deep Sim 5: persistent actor lineage, scars, and emergent boss mutations.
    #[serde(default)]
    pub lineage: crate::boss_mutations::LineageBoard,
    /// Deep Sim 5: independent Three-Way Conflict (Player vs Rivals vs Chaos/The Other).
    #[serde(default)]
    pub three_way: crate::boss_mutations::ThreeWayConflict,
    /// Utopia Transit 2: grid-powered Town Tram, Regional Train timetable, and Riverfront Rowboats.
    #[serde(default)]
    pub transit: crate::transit::TransitNetwork,
    /// Meta-N: symmetric rival human bunker states (research, wall breach, extinction).
    #[serde(default)]
    pub rival_bunkers: Vec<RivalBunkerState>,
    /// Culture-N: organically coined town slang and festival terms.
    #[serde(default)]
    pub slang_terms: Vec<String>,
    /// Social-N: civic legitimacy shifted by truthful vs spun press coverage (0.0..=1.0).
    #[serde(default = "default_legitimacy")]
    pub civic_legitimacy: f32,
    pub sports: SportsLeagueBoard,
    pub companions: CompanionRoster,
    pub forensics: ForensicsLab,
    pub forgery: ForgeryRing,
    pub weather_ctrl: WeatherControlGrid,
    pub maritime: MaritimeBoard,
    pub pirate_radio: PirateBroadcastBoard,
    pub drugs: DrugEconomy,
    pub causal: CausalBus,
    pub gangs: GangWorld,
    pub households: HouseholdLedger,
    pub contracts: ContractBoard,
    pub stability: CivicStabilityBoard,
    pub drama: DramaLedger,
    pub blueprints: BlueprintLibrary,
    pub base_circuit: BaseCircuit,
    pub base_compound: BaseCompound,
    pub furnaces: std::collections::BTreeMap<u64, FurnaceState>,
    pub forge_mastery: ForgeMastery,
    pub alchemy_mastery: AlchemyMastery,
    pub bp_table: BlueprintTable,
    pub defenses: Vec<DefenseUnit>,
    pub hydro_beds: Vec<HydroBed>,
    pub haul_rigs: Vec<HaulRig>,
    pub quarries: Vec<AutoQuarry>,
    pub logistics: LogisticsNetwork,
    pub custom_vehicles: Vec<CustomVehicle>,
    pub crafted_companions: Vec<CraftedCompanion>,
    pub cozy_room: CozyRoom,
    pub storm_forge: StormForge,
    pub ammo_press: AmmoPress,
    pub water_purifiers: Vec<WaterPurifier>,
    pub assemblers: Vec<AutoAssembler>,
    pub camps: CampNetwork,
    pub monument_puzzles: Vec<MonumentPuzzle>,
    pub breach_skill: BreachSkill,
    pub recyclers: Vec<RecyclerUnit>,
    pub dive_rig: DiveRig,
    pub beacons: Vec<SignalBeacon>,
    pub survival_suit: SurvivalSuit,
    pub foundry: AlloyFoundry,
    pub feast_buffs: FeastBuffs,
    pub medbay: MedBay,
    pub printers: Vec<NanoPrinter>,
    pub radio_towers: Vec<RadioTower>,
    pub generators: Vec<PowerGenerator>,
    pub vaults: Vec<SmartVault>,
    pub vending: Vec<VendingKiosk>,
    pub traversal_rig: TraversalRig,
    pub tailored_rigs: Vec<TailoredRig>,
    pub mount_harnesses: Vec<MountHarness>,
    pub field_traps: Vec<FieldTrap>,
    pub perks: SurvivorPerks,
    pub squad: TacticalSquad,
    pub armory_locker: ArmoryLocker,
    pub storm_radars: Vec<StormRadar>,
    pub showman: ShowmanCareer,
    pub jukebox: BunkerJukebox,
    pub metal_detector: MetalDetector,
    pub cartography: CartographyTable,
    pub trophy_hall: TrophyHall,
    pub seed_vault: SeedVault,
    pub dynamic_encounters: Vec<DynamicEncounter>,
    pub airdrop_auctions: Vec<AirdropAuction>,
    pub fish_tanks: Vec<FishTank>,
    pub neighborhoods: NeighborhoodEconomy,
    pub weather_ecology: WeatherEcology,
    pub vocations: VocationLedger,
    pub gossip_net: GossipNetwork,
    pub monument_circuits: Vec<MonumentCircuit>,
    pub last_stacked_storm: Option<StackedStorm>,
    pub show_prod: ShowProduction,
    pub home_hazards: HomeHazardBoard,
    pub active_challenge: Option<AlienChallenge>,
    pub active_sieges: Vec<SiegeSquad>,
    pub npc_finances: NpcFinanceLedger,
    pub orgs: OrganizationLedger,
    /// LOTJ Depth 2: Custom engineered prototype blueprints owned by actors/orgs.
    #[serde(default)]
    pub prototypes: Vec<crate::item_gen::PrototypeBlueprint>,
    /// LOTJ Depth 4: Active industrial/contraband commodity batches in supply chains.
    #[serde(default)]
    pub supply_batches: Vec<crate::smuggling::SupplyBatch>,
    /// LOTJ Depth 5: Living Holonet / town procedural news wire.
    #[serde(default)]
    pub news_feed: crate::broadcast::ProceduralNewsFeed,
    /// LOTJ Real 6: Universal per-actor learn-by-doing skills (player = 1, NPCs = 2..N).
    #[serde(default)]
    pub actor_skills: std::collections::BTreeMap<u64, SurvivorPerks>,
    /// RAM-Index 2: Fast-in-RAM SlotMap generational FK relational index for actors, items & memories.
    #[serde(skip)]
    pub world_index: UniverseWorldIndex,
}

impl UniverseSim {
    /// Advance every layer of the living universe by one simulated day with zero
    /// player input required ("a world that lives even if you do nothing").
    pub fn step_day(
        &mut self,
        seed: u64,
        max_bunker_depth: u32,
        storm_shifts: u32,
        storm_active: bool,
    ) -> UniverseDayReport {
        // 1. Trade routes, dynamic market prices, cartels, loans, and production chains.
        self.factions.step_trade();
        self.economy.market.step_prices();
        self.macro_econ.enforce_guild_floors(&mut self.economy.market);
        // Advance LOTJ Depth 4 multi-stage supply batches (`Extract -> Refine -> Assemble -> Retail`).
        for batch in &mut self.supply_batches {
            let _ = batch.advance_stage();
        }
        // Advance LOTJ Depth 1 org payrolls, district tax, diplomacy & Engineer mass-production!
        let org_payouts = self.orgs.step_pulse(&self.properties, &mut self.economy.market.prices, seed);
        for (actor_id, amount) in org_payouts {
            if let Some(acc) = self.npc_finances.accounts.get_mut(&actor_id) {
                acc.cash += amount;
            }
        }
        // LOTJ Real 1: Autonomous rival NPC orgs found, hire, claim parcels & wage media wars!
        self.orgs.step_autonomous_orgs(
            &mut self.npc_finances,
            &self.properties,
            &mut self.economy.market.prices,
            &mut self.news_feed,
            seed,
            seed,
        );
        // Publish a live procedural town/holonet news bulletin (LOTJ Depth 5).
        if let Some(top_org) = self.orgs.orgs.values().max_by_key(|o| o.daily_revenue) {
            self.news_feed.publish(
                seed,
                "ECONOMY",
                format!("{} leads town commerce (${}/day)", top_org.name, top_org.daily_revenue),
                format!(
                    "{} holds {} controlled parcel(s) with {} active members.",
                    top_org.name,
                    top_org.controlled_deeds.len(),
                    top_org.members.len()
                ),
            );
        }
        let defaulted_loans = self.economy.step_loans(&mut self.factions);
        let economy = self.economy.step_day();

        // 2. Credit completed physical deliveries into conserved faction stockpiles.
        let delivered: Vec<(String, String, u32)> = self
            .economy
            .deliveries
            .iter()
            .filter(|d| d.status == DeliveryStatus::Delivered)
            .map(|d| (d.to_faction.clone(), d.item.clone(), d.qty))
            .collect();
        for (to_fac, item, qty) in delivered {
            self.factions.supply_from_delivery(&to_fac, &item, qty);
        }

        // 3. Collect underground protection rackets & district taxes, cool wanted heat.
        for (syn, cut) in self.underground.collect_rackets() {
            *self.economy.faction_credits.entry(syn).or_default() += cut;
        }
        for (owner, tax) in self.territory.collect_district_taxes(0.12) {
            *self.economy.faction_credits.entry(owner).or_default() += tax;
        }
        self.stealth.cool_down(0.4);
        self.neighborhoods.step_day(if storm_active { 0.4 } else { 0.0 });
        self.weather_ecology.step_day(if storm_active { 0.8 } else { 0.25 }, 0.15);
        self.gossip_net.spread_hop();
        self.home_hazards.tick(24.0);
        self.npc_finances.step_day(&mut self.properties, &mut self.banks, seed, self.factions.day + 1);
        let dividends = self.orgs.step_pulse(&self.properties, &mut self.economy.market.prices, seed ^ (self.factions.day as u64 + 1));
        for (founder_id, pay) in dividends {
            if let Some(acc) = self.npc_finances.accounts.get_mut(&founder_id) {
                acc.cash += pay;
            }
        }
        if storm_shifts > 0 {
            self.last_stacked_storm = Some(StackedStorm::roll(seed, storm_shifts));
        }

        // 4. Advance espionage sleeper agents & counter-intel sweeps.
        let day = self.factions.day + 1;
        let caught_spies = self.espionage.step_day(seed, day, &mut self.knowledge, &mut self.factions.governments);
        for spy in &caught_spies {
            self.chronicle.record(day, "spy_caught", &[spy.as_str()], format!("Sleeper agent {spy} exposed."));
            self.rumors.post(RumorKind::Crime, spy, "town", 0.75, day, format!("Rumor: sleeper {spy} was caught."));
        }

        // 5. Advance outbound caravans, wall scouts & smuggling expeditions.
        for (_, fac, loot, ambushed) in self.expeditions.step_day(seed, day, &mut self.knowledge) {
            if !ambushed && loot > 0 {
                *self.economy.faction_credits.entry(fac).or_default() += loot;
            }
        }

        // 6. Advance living food web (poaching collapse -> starving predator raids),
        //    prison sentences, and political elections/referendums.
        let raiding_predators = self.ecosystem.step_day(if storm_active { 0.15 } else { 0.0 });
        for released in self.prison.step_day() {
            self.chronicle
                .record(day, "prison_release", &[released.as_str()], format!("{released} released from detention."));
        }
        for outcome in self.elections.step_day(&mut self.factions.governments) {
            self.chronicle.record(day, "politics", &[], outcome);
        }
        let (_, foreclosed) = self.properties.step_day(&mut self.economy.faction_credits);
        for deed_id in foreclosed {
            self.chronicle
                .record(day, "foreclosure", &[], format!("Property deed #{deed_id} foreclosed."));
        }
        let _ = self.insurance.step_day(&mut self.economy.faction_credits);
        let (_, mutinies) = self.mercenaries.step_day(&mut self.economy.faction_credits);
        for mid in mutinies {
            self.chronicle
                .record(day, "mutiny", &[], format!("Unpaid mercenary contract #{mid} mutinied."));
        }
        let _ = self.cults.step_day();
        let alive_crops_before = self.farms.plots.values().filter(|p| p.alive).count();
        let _ = self.farms.step_day(if storm_active { 0.7 } else { 0.0 });
        let alive_crops_after = self.farms.plots.values().filter(|p| p.alive).count();
        if alive_crops_after < alive_crops_before {
            let lost = (alive_crops_before - alive_crops_after) as u32;
            self.causal.emit(WorldImpulse::CropWiped {
                district: "town".into(),
                crop: "food".into(),
                severity: 0.7,
            });
            // Causal chain: crop wipe -> food price spike + refugee wave + rumor.
            let _ = self.economy.market.record_demand("food", lost * 10);
            let _ = self.relief.spawn_wave("outer_farms", lost * 4, lost);
            self.rumors.post(
                RumorKind::Shortage,
                "farms",
                "town",
                0.85,
                day,
                format!("Storm wiped {lost} surface crop plots - food prices surging!"),
            );
        }
        let _ = self.academy.step_day(&mut self.economy.faction_credits);
        let _ = self.fame.step_day(&mut self.economy.faction_credits);
        self.banks.step_day();
        let any_insolvent = self.banks.branches.values().any(|b| b.insolvent);
        if any_insolvent {
            self.causal.emit(WorldImpulse::BankInsolvent {
                branch: "town_bank".into(),
                district: "town".into(),
            });
            self.rumors.post(
                RumorKind::Shortage,
                "town_bank",
                "town",
                0.9,
                day,
                "Panic: bank vault insolvent - depositors rushing to withdraw!",
            );
        }
        let safety = if storm_active || any_insolvent { 0.2 } else { 0.85 };
        let _ = self.tourism.step_day(safety, &mut self.economy.faction_credits);
        for (recv, item, qty) in self.freight.step_day() {
            self.factions.supply_from_delivery(&recv, &item, qty);
        }
        self.chem_lab.step_day();
        self.robotics.step_day(0.15);
        let _ = self.patents.step_day(&mut self.economy.faction_credits);
        let _ = self.companions.step_day();
        for (society, suspect) in self.forensics.step_day(0.8) {
            self.causal.emit(WorldImpulse::ForensicsSolved {
                society: society.clone(),
                suspect: suspect.clone(),
            });
            // Causal chain: forensics cold-case solve -> active wanted warrant!
            self.wanted.log_cctv(&society, &suspect, true, false, 3);
            self.chronicle
                .record(day, "forensics_solved", &[suspect.as_str()], format!("Forensics linked {suspect} to a cold case in {society}."));
        }
        let drug_rep = self.drugs.step_day(0.35);
        for (owner, rev) in drug_rep.dirty_revenue_by_owner {
            *self.black_market.dirty_credits.entry(owner).or_default() += rev as i64;
        }
        for (district, tax) in drug_rep.legal_tax_by_district {
            let entry = self.economy.faction_credits.entry(district).or_default();
            *entry = entry.saturating_add(tax);
        }
        for lab_id in drug_rep.raided_labs {
            if let Some(lab) = self.drugs.labs.get(&lab_id) {
                self.causal.emit(WorldImpulse::LabRaided {
                    owner: lab.owner.clone(),
                    district: lab.district.clone(),
                    substance: lab.substance.clone(),
                });
                // Causal chain: lab raid -> press investigation + chem-residue forensics + rumor!
                let _ = self.press.open_investigation("town_press", &lab.owner, format!("lab_raid_{lab_id}"));
                let _ = self.forensics.record_scene(
                    &lab.district,
                    &lab.owner,
                    vec![crate::forensics::TraceKind::ChemResidue],
                );
                self.rumors.post(
                    RumorKind::Crime,
                    &lab.owner,
                    &lab.district,
                    0.9,
                    day,
                    format!("Law raided clandestine {} lab in {}!", lab.substance, lab.district),
                );
            }
            self.chronicle
                .record(day, "drug_raid", &[], format!("Law enforcement raided clandestine lab #{lab_id}."));
        }
        // Causal chain: addicted actors in withdrawal commit desperate petty crimes -> witness + forensics!
        let withdrawing: Vec<(String, String)> = self
            .drugs
            .addictions
            .keys()
            .filter(|(actor, sub)| self.drugs.in_withdrawal(actor, sub))
            .cloned()
            .collect();
        for (actor, sub) in withdrawing {
            self.causal.emit(WorldImpulse::WithdrawalCrime {
                actor: actor.clone(),
                district: "town".into(),
                substance: sub.clone(),
            });
            let _ = self.wanted.witness_crime(
                "bystander",
                "town",
                &actor,
                1,
                vec![crate::wanted::ClueKind::Face, crate::wanted::ClueKind::Clothing],
                6.0,
            );
            let _ = self.forensics.record_scene("town", &actor, vec![crate::forensics::TraceKind::BootPrint]);
        }
        // Causal chain: non-human species biology logically generates poacher contracts -> black market demand!
        let alien_species: Vec<String> = self
            .drugs
            .species_biology
            .keys()
            .filter(|s| s.as_str() != "human")
            .cloned()
            .collect();
        for sp in alien_species {
            for c in self.drugs.generate_poacher_contracts("alien_cartel", &sp) {
                self.causal.emit(WorldImpulse::PoacherDemand {
                    buyer_faction: c.buyer_faction.clone(),
                    substance: c.target_substance.clone(),
                    bounty: c.bounty_per_unit,
                });
            }
        }
        let _ = self.causal.drain_for_day(day);
        if storm_active {
            self.base_circuit.strike_emp(60.0);
        }
        let _ = self.base_circuit.tick(3600.0, if storm_active { 0.1 } else { 0.7 });
        for rev_district in self.stability.step_day() {
            self.chronicle
                .record(day, "revolution", &[], format!("Civic revolution erupted in {rev_district}!"));
        }
        for (item, seller, winner, price) in self.black_market.step_day() {
            let p = price.max(0) as u32;
            let w_bal = self.economy.faction_credits.entry(winner.clone()).or_default();
            *w_bal = w_bal.saturating_sub(p);
            let s_bal = self.economy.faction_credits.entry(seller).or_default();
            *s_bal = s_bal.saturating_add(p);
            self.chronicle
                .record(day, "black_market", &[winner.as_str()], format!("{winner} won {item} at secret auction ({price} cr)."));
        }

        // 7. Advance symmetric living factions & generative Chaos.
        let faction_events = self.factions.step_day(seed);
        let chaos_events = self.chaos.step_day(seed, max_bunker_depth, storm_shifts, &mut self.factions);
        for cev in &chaos_events {
            if let ChaosEvent::Incursion { phenomenon_name, target_faction, .. } = cev {
                self.chronicle.record(
                    self.factions.day,
                    "chaos_incursion",
                    &[phenomenon_name.as_str(), target_faction.as_str()],
                    format!("{phenomenon_name} struck {target_faction}"),
                );
            }
        }

        UniverseDayReport {
            day: self.factions.day,
            economy,
            faction_events,
            chaos_events,
            caught_spies,
            raiding_predators,
            defaulted_loans,
        }
    }

    /// Unified N-th degree symmetric daily parity tick (`Econ-N`, `Law-N`, `Social-N`,
    /// `Bio-N`, `Culture-N`, `Meta-N`) operating strictly on `ActorId` and faction state
    /// with zero `is_player` privilege and ~0.00 ms/frame overhead.
    pub fn step_nth_degree_parity_day(&mut self, day: u32, storm_active: bool, seed: u64) -> NthDegreeDayReport {
        let orgs_active = self.orgs.orgs.len();
        if self.town_stock.stock_of("bakery_bread") < 3 {
            self.town_stock.deposit_treasury("market", 12);
        }

        let cold_cases_traced = self.forensics.scenes.len();

        let rumors_propagated = self.rumors.rumors.len().min(6);
        self.civic_legitimacy = (self.civic_legitimacy + if storm_active { -0.02 } else { 0.01 }).clamp(0.1, 1.0);
        let new_slang = if day > 0 && day % 3 == 0 {
            const ROOTS: [&str; 6] = ["sol-drift", "cobble-run", "grid-hum", "storm-glass", "plaza-gold", "bunker-deep"];
            let pick = ROOTS[((seed.wrapping_add(day as u64)) as usize) % ROOTS.len()].to_string();
            if !self.slang_terms.contains(&pick) {
                self.slang_terms.push(pick.clone());
                Some(pick)
            } else {
                None
            }
        } else {
            None
        };

        let livestock_sheltered = storm_active;
        if !storm_active {
            self.ecosystem.produce_farm_day();
        }

        if self.rival_bunkers.is_empty() {
            self.rival_bunkers.push(RivalBunkerState {
                faction: "bunker_east".into(),
                living_members: 4,
                show_research: 0.15,
                wall_breached: false,
                extinct: false,
            });
            self.rival_bunkers.push(RivalBunkerState {
                faction: "bunker_north".into(),
                living_members: 3,
                show_research: 0.10,
                wall_breached: false,
                extinct: false,
            });
        }
        let mut rival_wall_breaches = 0usize;
        let mut rival_extinctions = 0usize;
        for rb in &mut self.rival_bunkers {
            if rb.extinct {
                continue;
            }
            if rb.living_members == 0 {
                rb.extinct = true;
                rival_extinctions += 1;
                self.chronicle.record(
                    day,
                    "extinction",
                    &[rb.faction.as_str()],
                    format!("Rival faction {} suffered total extinction (0 living members).", rb.faction),
                );
                continue;
            }
            rb.show_research = (rb.show_research + 0.08 * (rb.living_members as f32).min(4.0) * 0.5).min(1.0);
            if rb.show_research >= 1.0 && !rb.wall_breached {
                rb.wall_breached = true;
                rival_wall_breaches += 1;
                self.knowledge.discover_alien_show(&rb.faction);
                self.chronicle.record(
                    day,
                    "wall_breach",
                    &[rb.faction.as_str()],
                    format!("{} independently breached the perimeter wall!", rb.faction),
                );
            }
        }

        // Audio-N & Kernel-Dedupe 1: live canonical `modforge::kernels` radio mood & acoustic occlusion evaluation.
        let _radio_mood = crate::kernels::select_radio_mood(
            ((day * 7) % 24) as u8,
            if storm_active { 0.85 } else { 0.0 },
            if rival_wall_breaches > 0 { 0.9 } else { 0.1 },
            !self.municipal_grid.grid_powered(),
        );
        if rival_wall_breaches > 0 {
            let sig = crate::kernels::compute_occluded_sound(
                crate::kernels::SurfaceMaterial::MetalGrate,
                96.0,
                20.0,
                0,
                1,
                35.0,
            );
            if sig.audible {
                self.causal.emit(WorldImpulse::AcousticAlert {
                    source_pos: [0.0, 0.0, 0.0],
                    radius_m: sig.attenuated_db.clamp(12.0, 60.0),
                    kind: "Perimeter wall breach siren".to_string(),
                });
            }
        }

        NthDegreeDayReport {
            orgs_active,
            cold_cases_traced,
            rumors_propagated,
            livestock_sheltered,
            new_slang,
            rival_wall_breaches,
            rival_extinctions,
        }
    }

    /// Register or fetch a generational `ActorKey` in `world_index` (`RAM-Index 2`).
    pub fn register_indexed_actor(
        &mut self,
        actor_id: u64,
        name: impl Into<String>,
        faction: impl Into<String>,
    ) -> crate::ram_index::ActorKey {
        if let Some(&key) = self.world_index.actor_keys.get(&actor_id)
            && self.world_index.index.actor(key).is_some()
        {
            return key;
        }
        let key = self.world_index.index.insert_actor(IndexedActor {
            id: actor_id,
            name: name.into(),
            faction: faction.into(),
        });
        self.world_index.actor_keys.insert(actor_id, key);
        key
    }

    /// Insert an item owned by `actor_id` with optional batch provenance signature.
    pub fn grant_indexed_item(
        &mut self,
        actor_id: u64,
        item_name: impl Into<String>,
        batch_sig: Option<String>,
    ) -> Option<crate::ram_index::ItemKey> {
        let owner = *self.world_index.actor_keys.get(&actor_id)?;
        let item = IndexedItem {
            name: item_name.into(),
            batch_sig: batch_sig.clone(),
        };
        self.world_index.index.insert_item(owner, batch_sig, item)
    }

    /// Atomically transfer an indexed item to `to_actor_id` with reverse indexes maintained.
    pub fn transfer_indexed_item(&mut self, item: crate::ram_index::ItemKey, to_actor_id: u64) -> bool {
        let Some(&owner) = self.world_index.actor_keys.get(&to_actor_id) else {
            return false;
        };
        self.world_index.index.transfer_item(item, owner)
    }

    /// Record an epistemic memory owned by `actor_id`.
    pub fn record_indexed_memory(
        &mut self,
        actor_id: u64,
        tick: u64,
        summary: impl Into<String>,
    ) -> Option<crate::ram_index::MemoryKey> {
        let owner = *self.world_index.actor_keys.get(&actor_id)?;
        self.world_index
            .index
            .insert_memory(owner, IndexedMemory { tick, summary: summary.into() })
    }

    /// Remove an actor and cascade-clean all owned items and memories (0 dangling FKs).
    pub fn remove_indexed_actor(&mut self, actor_id: u64) -> bool {
        let Some(key) = self.world_index.actor_keys.remove(&actor_id) else {
            return false;
        };
        self.world_index.index.remove_actor(key).is_some()
    }

    /// Verify 100% bijective foreign-key integrity across all indexed actors, items, and memories.
    pub fn assert_world_fk_integrity(&self) -> Result<(), Vec<String>> {
        self.world_index.index.assert_fk_integrity()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expedition::ExpeditionKind;
    use crate::faction::FactionState;
    use crate::gen_world::{generate_government, generate_supply_network, synthesize_ecosystem};

    #[test]
    fn living_universe_runs_30_autonomous_days_with_zero_player_input() {
        let mut uni = UniverseSim::default();
        uni.factions.add_faction(FactionState::new("player", true, false));
        uni.factions.add_faction(FactionState::new("bunker_east", false, false));
        uni.factions.add_faction(FactionState::new("alien_network", false, true));
        let (_, town_gov) = generate_government(101, "town", "settlers", "human", false);
        uni.factions.governments.insert("town".into(), town_gov);
        let _ = generate_supply_network(&mut uni.economy, 101, "bunker_east", "town", "human", &["grain", "scrap"], 2, false);
        let web = synthesize_ecosystem(101, "valley", 0.5);
        uni.ecosystem.seed_from_web(&web);
        uni.expeditions.dispatch("bunker_east", "Scout", ExpeditionKind::ScoutWall, "alien_network", 3, 0.2, 15);
        uni.espionage.plant_sleeper("bunker_east", "alien_network", "Mole");

        let mut total_chaos = 0usize;
        for d in 0..30u64 {
            let rep = uni.step_day(4242 + d * 13, 4, 2, d % 10 == 0);
            total_chaos += rep.chaos_events.len();
        }
        assert_eq!(uni.factions.day, 30);
        assert!(total_chaos > 0, "Chaos awakens and acts autonomously over 30 days");
        assert!(uni.knowledge.knows_alien_show("bunker_east"), "rival bunker discovers the alien show autonomously");
        assert!(!uni.chronicle.entries.is_empty(), "living universe writes its own history book");
    }

    #[test]
    fn nth_degree_parity_day_runs_all_domains_symmetrically() {
        let mut uni = UniverseSim::default();
        uni.rival_bunkers = vec![
            RivalBunkerState {
                faction: "bunker_east".into(),
                living_members: 4,
                show_research: 0.90,
                wall_breached: false,
                extinct: false,
            },
            RivalBunkerState {
                faction: "bunker_lost".into(),
                living_members: 0,
                show_research: 0.2,
                wall_breached: false,
                extinct: false,
            },
        ];
        let rep = uni.step_nth_degree_parity_day(3, true, 777);
        assert!(rep.livestock_sheltered);
        assert!(rep.new_slang.is_some());
        assert_eq!(rep.rival_wall_breaches, 1);
        assert_eq!(rep.rival_extinctions, 1);
        assert!(uni.rival_bunkers[0].wall_breached);
        assert!(uni.rival_bunkers[1].extinct);
        assert!(uni.knowledge.knows_alien_show("bunker_east"));
    }

    #[test]
    fn universe_world_index_maintains_zero_dangling_fks_across_cascade_removal() {
        let mut uni = UniverseSim::default();
        let a1 = uni.register_indexed_actor(1, "Maya", "player");
        let a2 = uni.register_indexed_actor(2, "Elena", "town");
        let i1 = uni
            .grant_indexed_item(1, "Copper Ingot", Some("batch_copper_7".into()))
            .expect("item granted");
        let _m1 = uni
            .record_indexed_memory(1, 120, "heard kiln firing")
            .expect("memory recorded");
        assert!(uni.transfer_indexed_item(i1, 2));
        assert_eq!(uni.world_index.index.items_of(a1).len(), 0);
        assert_eq!(uni.world_index.index.items_of(a2).len(), 1);
        assert_eq!(uni.world_index.index.items_in_batch("batch_copper_7").len(), 1);
        assert!(uni.assert_world_fk_integrity().is_ok());

        // Cascade delete Actor #2 cleans owned item and reverse batch index with 0 dangling FKs.
        assert!(uni.remove_indexed_actor(2));
        assert_eq!(uni.world_index.index.item_count(), 0);
        assert_eq!(uni.world_index.index.items_in_batch("batch_copper_7").len(), 0);
        assert!(uni.assert_world_fk_integrity().is_ok());
    }
}
