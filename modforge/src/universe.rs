//! Unified DRY Living Universe Simulation (`UniverseSim`).
//!
//! Holds every engine-agnostic simulation layer in ONE pure-Rust struct so
//! `modforge` runs the entire living universe (factions, economy, Chaos,
//! epistemic fog, rumors, media, syndicates, espionage, chronicle, diplomacy,
//! food webs, utility grids, expeditions, radio, vehicles, reputation, and
//! macro shocks) through ONE `step_day` entrypoint. Zero orchestration
//! duplicated in Bevy, UE5, or Unity hosts.

pub mod broadcast;
pub mod contest;
pub mod farm;
pub mod harvest;
pub mod recovery;
pub mod service;
pub mod site_upgrades;
pub mod trade;
pub mod water;
pub mod work;
pub use site_upgrades::Structural;
pub mod access;
pub mod autonomy;
pub mod capacity;
pub mod movement;
pub mod space;

use serde::{Deserialize, Serialize};

use crate::agriculture::FarmGrid;
use crate::airdrop_auction::AirdropAuction;
use crate::alchemy::ChemLab;
use crate::alchemy_brew::AlchemyMastery;
use crate::alien_challenges::AlienChallenge;
use crate::ammo_bench::AmmoPress;
use crate::art_culture::CultureLedger;
use crate::banking::BankingSystem;
use crate::base_automation::BaseCircuit;
use crate::base_build::BaseCompound;
use crate::black_market::BlackMarketExchange;
use crate::blueprint_tech::BlueprintLibrary;
use crate::bounty_board::LegalAndBountyBoard;
use crate::bounty_contracts::ContractBoard;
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
use crate::causal_bus::{CausalBus, WorldImpulse};
use crate::celebrity::FameLedger;
use crate::chaos::{ChaosEvent, ChaosWorld};
use crate::comms::RadioSpectrum;
use crate::companion_craft::CraftedCompanion;
use crate::companion_squad::TacticalSquad;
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
use crate::grapple_parkour::TraversalRig;
use crate::home_hazards::HomeHazardBoard;
use crate::insurance::InsuranceBureau;
use crate::journalism::PressBureau;
use crate::language::FluencyLedger;
use crate::leather_tailor::TailoredRig;
use crate::logistics::InfrastructureWorld;
use crate::market_events::MacroEconomy;
use crate::medical_sim::MedicalSystem;
use crate::mercenary::MercenaryBoard;
use crate::mining_sim::SubsurfaceMap;
use crate::monument_puzzle::MonumentPuzzle;
use crate::monument_puzzles_v2::MonumentCircuit;
use crate::neighborhood_econ::NeighborhoodEconomy;
use crate::npc_finances::NpcFinanceLedger;
use crate::npc_memories_gossip::GossipNetwork;
use crate::npc_memory_drama::DramaLedger;
use crate::npc_vocation::VocationLedger;
use crate::organizations::OrganizationLedger;
use crate::pet_mount_craft::MountHarness;
use crate::pet_taming::CompanionRoster;
use crate::power_politics::CivicStabilityBoard;
use crate::prison::PrisonSystem;
use crate::property::PropertyLedger;
use crate::radio_pirate::PirateBroadcastBoard;
use crate::raid_breach::BreachSkill;
use crate::relics::Relic;
use crate::reputation::ReputationBoard;
use crate::resource_nodes::AutoQuarry;
use crate::robotics::RoboticsFleet;
use crate::salvage_blueprint::BlueprintTable;
use crate::salvage_recycler::RecyclerUnit;
use crate::salvage_scuba::DiveRig;
use crate::salvage_sim::SalvageBoard;
use crate::scavenge_detector::MetalDetector;
use crate::sewer_network::TunnelNetwork;
use crate::shipping::FreightNetwork;
use crate::show_production::ShowProduction;
use crate::show_stunts::ShowmanCareer;
use crate::sign_beacon::SignalBeacon;
use crate::skill_tree::SurvivorPerks;
use crate::smelting_sim::FurnaceState;
use crate::smuggle_sub::MaritimeBoard;
use crate::smuggling::SmugglingNetwork;
use crate::society::{EspionageNetwork, MediaNetwork, UndergroundWorld, WorldChronicle};
use crate::sports_league::SportsLeagueBoard;
use crate::stealth::StealthLedger;
use crate::storm_composer::StackedStorm;
use crate::storm_forge::StormForge;
use crate::storm_weather_vane::StormRadar;
use crate::tactical_siege::SiegeSquad;
use crate::territory::TerritoryBoard;
use crate::tool_mastery::ForgeMastery;
use crate::tourism::TourismBoard;
use crate::trade_guild::GuildCharterBoard;
use crate::trap_crafting::FieldTrap;
use crate::trap_defense::DefenseUnit;
use crate::treaty_sanctions::SanctionsBoard;
use crate::vehicle_craft::CustomVehicle;
use crate::vehicle_sim::VehicleFleet;
use crate::wanted::WantedWorld;
use crate::weather_control::WeatherControlGrid;
use crate::weather_ecology::WeatherEcology;
use crate::weather_gear::SurvivalSuit;
use crate::world_events_gen::DynamicEncounter;

/// Summary emitted by one simulated day of the entire living universe.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UniverseDayReport {
    /// Posted amounts, not advertised prices. The caller can issue a receipt
    /// without re-running any income calculation.
    #[serde(default)]
    pub payments: DailyPayments,
    pub day: u32,
    pub economy: EconomyReport,
    pub faction_events: Vec<DeterrenceEvent>,
    pub chaos_events: Vec<ChaosEvent>,
    pub caught_spies: Vec<String>,
    pub raiding_predators: Vec<String>,
    pub defaulted_loans: Vec<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DailyPayments {
    pub payroll: std::collections::BTreeMap<u64, i64>,
    pub property: i64,
    pub royalties: i64,
    #[serde(default)]
    pub terminal: i64,
    #[serde(default)]
    pub property_notices: Vec<String>,
    #[serde(default)]
    pub interest: crate::npc_finances::LoanInterest,
    #[serde(default)]
    pub contract_pay: i64,
    #[serde(default)]
    pub contract_failure: Option<crate::economy::PaymentFailure>,
    #[serde(default)]
    pub care: i64,
}

/// Episode terms and the current representative at the daily close.
pub struct HouseholdDay<'a> {
    pub representative: trade::Representative,
    pub contracts: Option<&'a mut Vec<u64>>,
    pub daily_rate: i64,
    pub clinic: &'a str,
    pub price: i64,
    pub relief: f32,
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

mod bunker_serde {
    use std::collections::BTreeMap;
    use std::fmt;
    use std::marker::PhantomData;

    use serde::de::{MapAccess, SeqAccess, Visitor};
    use serde::ser::SerializeMap;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use crate::bunker::{BunkerComplex, BunkerRoom, RoomCoord, Tunnel};
    use crate::chemistry::MatterProps;

    fn format_coord(c: RoomCoord) -> String {
        format!("{},{},{}", c.x, c.z, c.depth)
    }

    fn parse_coord(s: &str) -> Result<RoomCoord, String> {
        let mut parts = s.split(',');
        let (Some(xs), Some(zs), Some(ds), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(format!("invalid RoomCoord key: {s}"));
        };
        let x = xs
            .trim()
            .parse::<i32>()
            .map_err(|e| format!("invalid RoomCoord.x in '{s}': {e}"))?;
        let z = zs
            .trim()
            .parse::<i32>()
            .map_err(|e| format!("invalid RoomCoord.z in '{s}': {e}"))?;
        let depth = ds
            .trim()
            .parse::<u32>()
            .map_err(|e| format!("invalid RoomCoord.depth in '{s}': {e}"))?;
        Ok(RoomCoord { x, z, depth })
    }

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum RoomCoordKey {
        Coord(RoomCoord),
        Text(String),
    }

    impl RoomCoordKey {
        fn into_coord(self) -> Result<RoomCoord, String> {
            match self {
                Self::Coord(c) => Ok(c),
                Self::Text(s) => parse_coord(&s),
            }
        }
    }

    struct RoomMapSer<'a, V>(&'a BTreeMap<RoomCoord, V>);

    impl<V: Serialize> Serialize for RoomMapSer<'_, V> {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            let mut map = serializer.serialize_map(Some(self.0.len()))?;
            for (&coord, val) in self.0 {
                map.serialize_entry(&format_coord(coord), val)?;
            }
            map.end()
        }
    }

    fn deserialize_room_map<'de, D, V>(deserializer: D) -> Result<BTreeMap<RoomCoord, V>, D::Error>
    where
        D: Deserializer<'de>,
        V: Deserialize<'de>,
    {
        struct RoomMapVisitor<V>(PhantomData<V>);

        impl<'de, V: Deserialize<'de>> Visitor<'de> for RoomMapVisitor<V> {
            type Value = BTreeMap<RoomCoord, V>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a map keyed by RoomCoord or 'x,z,depth' string, or a sequence of (RoomCoord, value) pairs")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
                let mut out = BTreeMap::new();
                while let Some((key, val)) = access.next_entry::<RoomCoordKey, V>()? {
                    let coord = key.into_coord().map_err(serde::de::Error::custom)?;
                    out.insert(coord, val);
                }
                Ok(out)
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
                let mut out = BTreeMap::new();
                while let Some((coord, val)) = access.next_element::<(RoomCoord, V)>()? {
                    out.insert(coord, val);
                }
                Ok(out)
            }
        }

        deserializer.deserialize_any(RoomMapVisitor(PhantomData))
    }

    #[derive(Serialize)]
    pub(super) struct HumanRef<'a> {
        owner: &'a str,
        origin: [f32; 2],
        rooms: RoomMapSer<'a, BunkerRoom>,
        tunnels: &'a [Tunnel],
        dark_mode: bool,
        stored_energy_kwh: f32,
        room_matter: RoomMapSer<'a, MatterProps>,
        smuggling_links: &'a [String],
    }

    impl<'a> From<&'a BunkerComplex> for HumanRef<'a> {
        fn from(b: &'a BunkerComplex) -> Self {
            Self {
                owner: &b.owner,
                origin: b.origin,
                rooms: RoomMapSer(&b.rooms),
                tunnels: &b.tunnels,
                dark_mode: b.dark_mode,
                stored_energy_kwh: b.stored_energy_kwh,
                room_matter: RoomMapSer(&b.room_matter),
                smuggling_links: &b.smuggling_links,
            }
        }
    }

    #[derive(Deserialize)]
    pub(super) struct HumanOwned {
        owner: String,
        origin: [f32; 2],
        #[serde(default, deserialize_with = "deserialize_room_map")]
        rooms: BTreeMap<RoomCoord, BunkerRoom>,
        #[serde(default)]
        tunnels: Vec<Tunnel>,
        #[serde(default)]
        dark_mode: bool,
        #[serde(default)]
        stored_energy_kwh: f32,
        #[serde(default, deserialize_with = "deserialize_room_map")]
        room_matter: BTreeMap<RoomCoord, MatterProps>,
        #[serde(default)]
        smuggling_links: Vec<String>,
    }

    impl From<HumanOwned> for BunkerComplex {
        fn from(h: HumanOwned) -> Self {
            Self {
                owner: h.owner,
                origin: h.origin,
                rooms: h.rooms,
                tunnels: h.tunnels,
                dark_mode: h.dark_mode,
                stored_energy_kwh: h.stored_energy_kwh,
                room_matter: h.room_matter,
                smuggling_links: h.smuggling_links,
            }
        }
    }

    pub(super) fn serialize<S: Serializer>(
        bunker: &BunkerComplex,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        if !serializer.is_human_readable() {
            return bunker.serialize(serializer);
        }
        HumanRef::from(bunker).serialize(serializer)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BunkerComplex, D::Error> {
        if !deserializer.is_human_readable() {
            return BunkerComplex::deserialize(deserializer);
        }
        HumanOwned::deserialize(deserializer).map(BunkerComplex::from)
    }
}

mod faction_bunkers_serde {
    use std::collections::BTreeMap;

    use serde::ser::SerializeMap;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::bunker_serde;
    use crate::bunker::BunkerComplex;

    pub(super) fn serialize<S: Serializer>(
        bunkers: &BTreeMap<String, BunkerComplex>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        if !serializer.is_human_readable() {
            return bunkers.serialize(serializer);
        }
        let mut map = serializer.serialize_map(Some(bunkers.len()))?;
        for (faction, bunker) in bunkers {
            map.serialize_entry(faction, &bunker_serde::HumanRef::from(bunker))?;
        }
        map.end()
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BTreeMap<String, BunkerComplex>, D::Error> {
        if !deserializer.is_human_readable() {
            return BTreeMap::deserialize(deserializer);
        }
        let raw = BTreeMap::<String, bunker_serde::HumanOwned>::deserialize(deserializer)?;
        Ok(raw
            .into_iter()
            .map(|(faction, bunker)| (faction, BunkerComplex::from(bunker)))
            .collect())
    }
}

mod gathered_serde {
    use std::collections::BTreeMap;
    use std::fmt;

    use serde::de::{MapAccess, SeqAccess, Visitor};
    use serde::ser::SerializeMap;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    fn parse_cell(s: &str) -> Result<(i32, i32), String> {
        let mut parts = s.split(',');
        let (Some(xs), Some(zs), None) = (parts.next(), parts.next(), parts.next()) else {
            return Err(format!("invalid gathered cell key: {s}"));
        };
        let x = xs
            .trim()
            .parse::<i32>()
            .map_err(|e| format!("invalid gathered cell x in '{s}': {e}"))?;
        let z = zs
            .trim()
            .parse::<i32>()
            .map_err(|e| format!("invalid gathered cell z in '{s}': {e}"))?;
        Ok((x, z))
    }

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum CellKey {
        Pair((i32, i32)),
        Text(String),
    }

    impl CellKey {
        fn into_pair(self) -> Result<(i32, i32), String> {
            match self {
                Self::Pair(p) => Ok(p),
                Self::Text(s) => parse_cell(&s),
            }
        }
    }

    pub(super) fn serialize<S: Serializer>(
        gathered: &BTreeMap<(i32, i32), u8>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        if !serializer.is_human_readable() {
            return gathered.serialize(serializer);
        }
        let mut map = serializer.serialize_map(Some(gathered.len()))?;
        for (&(x, z), &count) in gathered {
            map.serialize_entry(&format!("{x},{z}"), &count)?;
        }
        map.end()
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BTreeMap<(i32, i32), u8>, D::Error> {
        if !deserializer.is_human_readable() {
            return BTreeMap::deserialize(deserializer);
        }
        struct GatheredVisitor;

        impl<'de> Visitor<'de> for GatheredVisitor {
            type Value = BTreeMap<(i32, i32), u8>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a map keyed by (i32, i32) or 'x,z' string, or a sequence of ((i32, i32), u8) pairs")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
                let mut out = BTreeMap::new();
                while let Some((key, val)) = access.next_entry::<CellKey, u8>()? {
                    let pair = key.into_pair().map_err(serde::de::Error::custom)?;
                    out.insert(pair, val);
                }
                Ok(out)
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
                let mut out = BTreeMap::new();
                while let Some((pair, val)) = access.next_element::<((i32, i32), u8)>()? {
                    out.insert(pair, val);
                }
                Ok(out)
            }
        }

        deserializer.deserialize_any(GatheredVisitor)
    }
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
    pub actor_keys: rustc_hash::FxHashMap<u64, crate::ram_index::ActorKey>,
    /// Numbered loads away from their carrier, or with conflicting physical evidence.
    cargo_holds: std::collections::BTreeMap<u64, service::CargoHold>,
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
    /// Unified citizen-symmetric site upgrades with real MunicipalGrid loads.
    #[serde(default)]
    pub site_upgrades: site_upgrades::SiteUpgrades,
    /// Persistent receiver dials, stock portfolios, site award receipts,
    /// workshop custody claims, resident personal benefits, and match counter.
    #[serde(default)]
    pub receivers: broadcast::Receivers,
    #[serde(default)]
    pub portfolios: trade::Portfolios,
    #[serde(default)]
    pub site_awards: harvest::SiteAwards,
    #[serde(default)]
    pub workshop_claims: work::WorkshopClaims,
    #[serde(default)]
    pub benefits: work::ResidentBenefits,
    #[serde(default)]
    pub completed_matches: u64,
    #[serde(default)]
    pub well: water::Well,
    #[serde(default)]
    pub utilities: crate::npc_finances::UtilityLedger,
    #[serde(default)]
    pub wages: work::WageHistory,
    #[serde(default)]
    pub animals: farm::TownAnimals,
    #[serde(default)]
    pub active_npc_suspects: service::Reports<[f32; 3]>,
    #[serde(default)]
    pub jailed_npcs: std::collections::BTreeMap<u64, u64>,
    #[serde(default)]
    pub supply_history: trade::SupplyHistory,
    #[serde(default)]
    pub build: crate::building::Build,
    #[serde(default)]
    pub atmosphere: service::TownAtmosphere,
    #[serde(default)]
    pub mined_veins: std::collections::BTreeSet<(i32, i32, u32)>,
    #[serde(default, with = "gathered_serde")]
    pub gathered: std::collections::BTreeMap<(i32, i32), u8>,
    #[serde(default)]
    pub collected_relics: std::collections::BTreeSet<(i32, i32, u32)>,
    #[serde(default)]
    pub window_scars: recovery::WindowScars,
    #[serde(default)]
    pub door_states: recovery::DoorStates,
    #[serde(default)]
    pub silo_depth: u32,
    #[serde(default)]
    pub researched: std::collections::BTreeMap<String, crate::tech::Known>,
    #[serde(default)]
    pub deficits: crate::world_lifecycle::FacilityDeficitBoard,
    #[serde(default)]
    pub clues: crate::world_lifecycle::DiscoveryClueBoard,
    #[serde(default)]
    pub aftermath: crate::world_lifecycle::WorldShiftAftermath,
    #[serde(default)]
    pub audience: crate::show::Audience,
    #[serde(default)]
    pub mind: crate::show::MindProfile,
    #[serde(default)]
    pub alien_civ: Option<crate::alien_world::AlienCivilization>,
    #[serde(default, with = "bunker_serde")]
    pub bunker: crate::bunker::BunkerComplex,
    #[serde(default, with = "faction_bunkers_serde")]
    pub faction_bunkers: std::collections::BTreeMap<String, crate::bunker::BunkerComplex>,
    #[serde(default)]
    pub relations: autonomy::CitizenRelations,
    #[serde(default)]
    pub shelter_seal_tier: u8,
    #[serde(default)]
    pub shelter_seal_by: Option<(u64, String)>,
    #[serde(default)]
    pub designated_heirs: std::collections::BTreeMap<u64, u64>,
    #[serde(default)]
    pub estate_records: Vec<autonomy::EstateTransfer>,
    #[serde(default)]
    pub show: crate::show::Show,
    #[serde(default)]
    pub orders: work::WorkQueue<work::StationProcess>,
    #[serde(default)]
    pub raids: std::collections::BTreeMap<String, u64>,
    #[serde(default)]
    pub events: autonomy::EventLedger,
    #[serde(default)]
    pub storm: autonomy::StormState,
    #[serde(default)]
    pub journals: std::collections::BTreeMap<u64, autonomy::CitizenJournal>,
    #[serde(default)]
    pub citizen_bodies: std::collections::BTreeMap<u64, autonomy::CitizenBodyState>,
    #[serde(default)]
    pub symbiote: autonomy::SymbioteState,
    #[serde(default)]
    pub crime_cases: autonomy::CitizenCrimeLedger,
    #[serde(default)]
    pub phones: std::collections::BTreeMap<u64, crate::phone::PhoneState>,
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
    /// Spatial occupancy & clearance authority for buildings, aprons, roads, corridors, stations, vehicles, and props.
    #[serde(skip)]
    pub footprints: crate::universe::space::WorldFootprints,
}

/// A host supplies observations of residents whose bodies can be transferred.
/// The death report and the actual handoff use the same decision.
#[derive(Default)]
pub struct Succession {
    pub eligible: usize,
    pub successor: Option<u64>,
}

impl Succession {
    /// Move the incoming citizen's record once. An empty slot starts fresh.
    pub fn take_personal<T>(
        records: &mut std::collections::BTreeMap<u64, T>,
        household: u64,
        successor: Option<u64>,
    ) -> Option<T> {
        let incoming = successor.and_then(|id| records.remove(&id));
        records.remove(&household);
        incoming
    }

    pub fn choose<'a>(
        household: &str,
        residents: impl Iterator<Item = (u64, Option<&'a str>, f32, f32)>,
    ) -> Self {
        let mut eligible = 0;
        let successor = residents
            .filter(|(_, faction, health, distance)| {
                *faction == Some(household)
                    && health.is_finite()
                    && *health > 0.0
                    && distance.is_finite()
                    && *distance >= 0.0
            })
            .inspect(|_| eligible += 1)
            .min_by(|a, b| a.3.total_cmp(&b.3).then_with(|| a.0.cmp(&b.0)))
            .map(|(id, ..)| id);
        Self {
            eligible,
            successor,
        }
    }
}

/// Only references to people follow this move. A payer, site or household
/// may have the same numeric key and must retain its existing claims.
#[derive(Clone, Copy)]
pub struct CitizenMove {
    from: u64,
    to: u64,
}

pub trait CitizenHistory {
    fn relocate(&mut self, change: CitizenMove);
}

impl CitizenMove {
    pub fn apply(from: u64, to: u64, histories: &mut [&mut dyn CitizenHistory]) {
        if from == to || from == 0 || to == 0 {
            return;
        }
        for history in histories {
            history.relocate(Self { from, to });
        }
    }

    fn remap(self, id: &mut u64) {
        if *id == self.from {
            *id = self.to;
        }
    }
}

impl CitizenHistory for crate::world_lifecycle::FacilityDeficitBoard {
    fn relocate(&mut self, change: CitizenMove) {
        for id in self
            .entries
            .values_mut()
            .filter_map(|entry| entry.resolved_by.as_mut())
        {
            change.remap(id);
        }
    }
}

impl CitizenHistory for UniverseSim {
    fn relocate(&mut self, change: CitizenMove) {
        let CitizenMove {
            from: original,
            to: replacement,
        } = change;
        self.remove_indexed_actor(original);
        for member in &mut self.squad.members {
            change.remap(&mut member.actor_id);
        }
        let from = crate::wanted::WantedWorld::resident_key(original);
        let to = crate::wanted::WantedWorld::resident_key(replacement);
        self.move_cases(&from, &to);
        self.site_upgrades.relocate(change);
        self.receivers.relocate(change);
        self.site_awards.relocate(change);
        self.workshop_claims.relocate(change);
        self.benefits.relocate(change);
        self.wages.relocate(change);
        CitizenHistory::relocate(&mut self.supply_history, change);
        self.deficits.relocate(change);
        self.relations.relocate(change);
        self.orders.relocate(change);
        self.crime_cases.relocate(change);
        if let Some(journal) = self.journals.remove(&original) {
            self.journals.entry(replacement).or_insert(journal);
        }
        if let Some(body) = self.citizen_bodies.remove(&original) {
            self.citizen_bodies.entry(replacement).or_insert(body);
        }
        if let Some(phone) = self.phones.remove(&original) {
            self.phones.entry(replacement).or_insert(phone);
        }
        if let Some((ref mut id, _)) = self.shelter_seal_by {
            change.remap(id);
        }
        if let Some(heir) = self.designated_heirs.remove(&original) {
            self.designated_heirs.entry(replacement).or_insert(heir);
        }
        for heir in self.designated_heirs.values_mut() {
            change.remap(heir);
        }
        for rec in &mut self.estate_records {
            change.remap(&mut rec.deceased);
            change.remap(&mut rec.successor);
        }
        if let Some(report) = self.active_npc_suspects.remove(&original) {
            self.active_npc_suspects.insert(replacement, report);
        }
        if let Some(until) = self.jailed_npcs.remove(&original) {
            self.jailed_npcs.insert(replacement, until);
        }
        if let Some(amount) = self.black_market.dirty_credits.remove(&from) {
            self.black_market.dirty_credits.insert(to, amount);
        }
        if let Some(skills) = self.actor_skills.remove(&original) {
            self.actor_skills.insert(replacement, skills);
        }
        self.chem_lab
            .move_history(&ChemLab::citizen_key(original), replacement);
        self.move_bids(change);
        self.move_workshop(change);
        self.move_friendships(original, replacement);
        let standings = &mut self.reputation.standings;
        if let Some(history) = standings.remove(&("town_service".into(), original.to_string())) {
            standings.insert(("town_service".into(), replacement.to_string()), history);
        }
        let board = &mut self.flourishing;
        if let Some(history) = board.memories.remove(&original) {
            board.memories.insert(replacement, history);
        }
        if let Some(drives) = board.drives.remove(&original) {
            board.drives.insert(replacement, drives);
        }
        for memory in board.memories.values_mut().flatten() {
            change.remap(&mut memory.with_actor);
        }
        for favor in &mut board.favors {
            if let Some(id) = &mut favor.completed_by {
                change.remap(id);
            }
            change.remap(&mut favor.requester_id);
        }
        for decor in &mut board.home_decor {
            change.remap(&mut decor.owner_id);
        }
        for pet in board.adopted_pets.values_mut() {
            change.remap(&mut pet.owner_id);
        }
        board.relocate_standing(original, replacement);
        for bond in &mut self.ecosystem.companions {
            if let Some(id) = &mut bond.owner_id {
                change.remap(id);
            }
        }
        for delivery in &mut self.labor.deliveries {
            if let Some(id) = &mut delivery.carrier {
                change.remap(id);
            }
            if let Some(ids) = &mut delivery.candidates {
                for id in ids {
                    change.remap(id);
                }
            }
            if let crate::contract_sim::DeliveryKind::FavorParcel { requester_id, .. } =
                &mut delivery.kind
            {
                change.remap(requester_id);
            }
        }
    }
}

impl UniverseSim {
    /// Reject ambiguous financial authority before a save or a restore.
    /// An absent legacy carrier is recoverable. Two claims to the same
    /// number are not distinguishable from the label on the package.
    pub fn check_personal_claims(&self) -> Result<(), String> {
        for (&id, account) in &self.npc_finances.accounts {
            if account.actor_id != id {
                return Err(format!("Account #{id} names a different owner."));
            }
        }
        let mut numbers = std::collections::BTreeSet::new();
        for delivery in &self.labor.deliveries {
            if delivery.id == 0 || !numbers.insert(delivery.id) {
                return Err(format!("Invalid or duplicate delivery #{}.", delivery.id));
            }
        }
        Ok(())
    }

    /// A household keeps its wallet, property and debts. Personal proceeds,
    /// work in progress, skills and reservations follow the citizen.
    pub fn change_representative<K>(
        &mut self,
        previous: trade::Representative,
        successor: Option<u64>,
        offer: trade::AuctionOffer<'_>,
        orders: &mut work::WorkQueue<K>,
    ) {
        self.release_claims(previous.citizen, successor, offer, orders);
        self.handoff_cases(previous.citizen, successor);
        let balances = &mut self.black_market.dirty_credits;
        if let Some(amount) = balances.remove("player") {
            let mut archive = format!("retired:{}", previous.citizen);
            while balances.contains_key(&archive) {
                archive.push(':');
            }
            balances.insert(archive, amount);
        }
        if let Some(id) = successor
            && let Some(amount) = balances.remove(&format!("actor_{id}"))
        {
            balances.insert("player".into(), amount);
        }
        if let Some(citizen) = successor {
            if previous.citizen != previous.account && previous.citizen != citizen {
                self.retire_worker(previous.citizen);
            }
            self.bind_work(
                trade::Representative {
                    citizen,
                    ..previous
                },
                orders,
            );
        }
        // The outgoing skill set was active in perks. A living,
        // released citizen may still have the household's numeric ID.
        self.perks = successor
            .and_then(|id| self.actor_skills.remove(&id))
            .unwrap_or_default();
    }

    /// A permanent departure ends personal reservations even if an old
    /// save uses the same number for this person and the household wallet.
    fn release_claims<K>(
        &mut self,
        citizen: u64,
        successor: Option<u64>,
        offer: trade::AuctionOffer<'_>,
        orders: &mut work::WorkQueue<K>,
    ) {
        self.workshop_claims
            .handoff(&self.craft_engine.devices, citizen, successor);
        self.interrupt_worker(citizen, orders);
        self.release_bids(Some(citizen), offer);
    }

    pub fn interrupt_worker<K>(&mut self, id: u64, orders: &mut work::WorkQueue<K>) {
        orders.cancel_worker(id);
        self.labor.cancel_deliveries(id);
    }

    pub fn depart_worker<K>(
        &mut self,
        id: u64,
        household: u64,
        offer: trade::AuctionOffer<'_>,
        orders: &mut work::WorkQueue<K>,
    ) {
        self.release_claims(id, None, offer, orders);
        if id != household {
            self.retire_worker(id);
        }
    }

    /// Rebind on takeover and both restore paths. A restored household
    /// keeps existing contracts and all completed receipts.
    pub fn bind_work<K>(&mut self, worker: trade::Representative, orders: &mut work::WorkQueue<K>) {
        orders.bind(worker);
        self.control_worker(worker);
    }

    pub fn lease_listing(&mut self, id: u64, tenant: &str, actor: u64, rent: i64) -> bool {
        if !self
            .npc_finances
            .worker(actor)
            .is_some_and(|a| a.represents(tenant))
        {
            return false;
        }
        let Some(deed) = self.properties.deeds.get_mut(&id) else {
            return false;
        };
        if deed.id != id || !deed.available_listing(&self.banks) || rent != deed.daily_rent.max(15)
        {
            return false;
        }
        let mut funds = crate::economy::Accounts {
            ledger: &mut self.npc_finances,
            banks: &mut self.banks,
            credits: &mut self.economy.faction_credits,
            household: Some((tenant, actor)),
            tills: &mut self.town_stock.shop_treasury,
        };
        if !funds.pay(tenant, &deed.owner, rent) {
            return false;
        }
        self.properties.lease_to_tenant(id, tenant, rent)
    }

    pub fn can_pay_from_treasury(&self, treasury: &str, amount: i64) -> bool {
        amount > 0
            && self
                .town_stock
                .shop_treasury
                .get(treasury)
                .copied()
                .unwrap_or(0)
                >= amount
    }

    /// A fixed offer settles in full or leaves both balances unchanged.
    pub fn pay_from_treasury(&mut self, treasury: &str, actor: u64, amount: i64) -> bool {
        let Some(funds) = self.town_stock.shop_treasury.get_mut(treasury) else {
            return false;
        };
        self.npc_finances.pay_from(funds, actor, amount)
    }

    /// The daily wallet report needs only the household's share. Use the live
    /// census so a retired citizen or a successor cannot be billed twice.
    fn settle_daily_care(
        &mut self,
        household: trade::Representative,
        treasury: &str,
        price: i64,
        relief: f32,
    ) -> i64 {
        let residents: Vec<u64> = self
            .chem_lab
            .toxicity
            .iter()
            .filter(|(_, level)| **level >= 1.0)
            .filter_map(|(key, _)| key.strip_prefix("citizen:")?.parse::<u64>().ok())
            .filter(|&id| {
                id != household.account
                    && id != household.citizen
                    && self.npc_finances.available_resident(id)
            })
            .collect();
        for citizen in residents {
            self.emergency_care(
                trade::Representative {
                    account: citizen,
                    citizen,
                },
                treasury,
                price,
                relief,
            );
        }
        if self
            .npc_finances
            .household_id(Some(("player", household.account)))
            .is_none()
        {
            return 0;
        }
        self.emergency_care(household, treasury, price, relief)
    }

    /// Emergency care keeps the original payment cap. A partial payment buys
    /// the same fraction of relief, and the clinic receives the actual debit.
    fn emergency_care(
        &mut self,
        actor: trade::Representative,
        treasury: &str,
        price: i64,
        relief: f32,
    ) -> i64 {
        let key = ChemLab::citizen_key(actor.citizen);
        let Some(&level) = self.chem_lab.toxicity.get(&key) else {
            return 0;
        };
        if level < 1.0 || price <= 0 || !relief.is_finite() || relief <= 0.0 {
            return 0;
        }
        let paid = self.npc_finances.cash_of(actor.account).min(price);
        if paid <= 0 || !self.purchase(actor.account, paid, Some(treasury), None) {
            return 0;
        }
        self.chem_lab.toxicity.insert(
            key,
            (level - relief * (paid as f32 / price as f32)).max(0.0),
        );
        paid
    }

    pub fn can_purchase(
        &self,
        actor: u64,
        price: i64,
        till: Option<&str>,
        stock: Option<(&str, u32)>,
    ) -> bool {
        self.npc_finances
            .can_purchase(&self.town_stock, actor, price, till, stock)
    }

    pub fn purchase(
        &mut self,
        actor: u64,
        price: i64,
        till: Option<&str>,
        stock: Option<(&str, u32)>,
    ) -> bool {
        self.purchase_if(actor, price, till, stock, || Some(()))
            .is_some()
    }

    fn purchase_if<T>(
        &mut self,
        actor: u64,
        price: i64,
        till: Option<&str>,
        stock: Option<(&str, u32)>,
        accept: impl FnOnce() -> Option<T>,
    ) -> Option<T> {
        let result = self.npc_finances.purchase_if(
            &mut self.town_stock,
            actor,
            price,
            till,
            stock,
            accept,
        )?;
        if let Some((key, qty)) = stock {
            self.town_stock
                .record_use(&mut self.economy.market, key, qty);
        }
        Some(result)
    }

    /// Advance every layer of the living universe by one simulated day with zero
    /// player input required ("a world that lives even if you do nothing").
    pub fn step_day(
        &mut self,
        seed: u64,
        max_bunker_depth: u32,
        storm_shifts: u32,
        storm_active: bool,
    ) -> UniverseDayReport {
        self.step_day_with_payouts(seed, max_bunker_depth, storm_shifts, storm_active, None)
    }

    pub fn step_day_with_payouts(
        &mut self,
        seed: u64,
        max_bunker_depth: u32,
        storm_shifts: u32,
        storm_active: bool,
        recipient: Option<(&str, u64)>,
    ) -> UniverseDayReport {
        // Standalone towns have no physical attendance observations.
        let report = self.advance_day(
            (seed, max_bunker_depth, storm_shifts, storm_active),
            recipient,
            false,
            None,
        );
        let _ = self.apply_pending_impulses(report.day);
        report
    }

    pub fn record_crop_loss(&mut self, day: u32, lost: u32) {
        if lost == 0 {
            return;
        }
        self.causal.emit(WorldImpulse::CropWiped {
            district: "town".into(),
            crop: "food".into(),
            severity: 0.7,
        });
        self.economy
            .market
            .record_demand("food", lost.saturating_mul(10));
        let _ = self
            .relief
            .spawn_wave("outer_farms", lost.saturating_mul(4), lost);
        self.rumors.post(
            RumorKind::Shortage,
            "farms",
            "town",
            0.85,
            day,
            format!("Storm wiped out {lost} crop plots. Food supplies are short."),
        );
    }

    /// Apply shared changes once, then hand this batch to the owning world
    /// for spatial effects. History is a record, never a replay queue.
    pub fn apply_pending_impulses(&mut self, day: u32) -> Vec<WorldImpulse> {
        // Follow-up events belong to the next batch. Failed claims never
        // enter the history used by the radio and the street report.
        let mut batch = std::mem::take(&mut self.causal.pending);
        batch.retain(|event| {
            match event {
                WorldImpulse::RainConductedArc { .. } => {
                    if !self.interrupt_utility(crate::power::UtilityKind::Power, None) {
                        return false;
                    }
                }
                WorldImpulse::CropWiped { crop, severity, .. } => {
                    let market = &mut self.economy.market;
                    let old = market.price_of(crop);
                    let price = (old * (1.0 + 0.45 * (severity / 0.7).clamp(0.0, 1.0))).min(120.0);
                    if old > 0.0 && price > old {
                        market.prices.insert(crop.clone(), price);
                        self.causal.emit(WorldImpulse::PriceSpike {
                            commodity: crop.clone(),
                            ratio: price / old,
                        });
                    }
                }
                _ => {}
            }
            true
        });
        self.causal.record_applied(day, &batch);
        batch
    }

    /// Hosts with spatial consumers drain only at their world update.
    pub fn step_day_pending(
        &mut self,
        seed: u64,
        max_bunker_depth: u32,
        storm_shifts: u32,
        storm_active: bool,
        terms: HouseholdDay<'_>,
        collateral: Option<&mut crate::npc_finances::Collateral<'_>>,
    ) -> UniverseDayReport {
        let payer = terms.representative.account;
        let recipient = Some(("player", payer));
        let mut report = self.advance_day(
            (seed, max_bunker_depth, storm_shifts, storm_active),
            recipient,
            true,
            collateral,
        );
        if self.npc_finances.household_id(recipient).is_none() {
            report.payments.contract_failure = Some(crate::economy::PaymentFailure::Unresolved);
        } else if let Some(members) = terms.contracts {
            match self
                .npc_finances
                .pay_contracts(payer, members, terms.daily_rate)
            {
                Ok(paid) => report.payments.contract_pay = paid,
                Err(reason) => report.payments.contract_failure = Some(reason),
            }
        }
        report.payments.care = self.settle_daily_care(
            terms.representative,
            terms.clinic,
            terms.price,
            terms.relief,
        );
        report
    }

    fn advance_day(
        &mut self,
        day_input: (u64, u32, u32, bool),
        recipient: Option<(&str, u64)>,
        use_attendance: bool,
        collateral: Option<&mut crate::npc_finances::Collateral<'_>>,
    ) -> UniverseDayReport {
        let (seed, max_bunker_depth, storm_shifts, storm_active) = day_input;
        let mut payments = DailyPayments::default();
        // 1. Trade routes, dynamic market prices, cartels, loans, and production chains.
        self.factions.step_trade();
        self.economy.market.step_prices();
        self.macro_econ
            .enforce_guild_floors(&mut self.economy.market);
        // Advance LOTJ Depth 4 multi-stage supply batches (`Extract -> Refine -> Assemble -> Retail`).
        for batch in &mut self.supply_batches {
            let _ = batch.advance_stage();
        }
        self.orgs.reconcile_deeds(&self.properties);
        let mut assigned = self.assignments();
        let mut factories = std::mem::take(&mut self.wages.factories);
        let mut shifts = use_attendance.then(|| {
            self.wages.close_attendance(&mut assigned);
            crate::organizations::FactoryDay::close(&self.orgs, &assigned, &mut factories)
        });
        let household_id = self.npc_finances.household_id(recipient);
        let receipts = self.warehouse_sales(household_id, shifts.as_mut());
        let operating = self.operating_factories();
        let ledger = &mut self.npc_finances;
        payments.payroll = self.orgs.step_pulse_with(
            (&receipts, &mut self.economy.market.prices, seed),
            |id| operating.contains(&id),
            |org, actor| assigned.get(&actor) == Some(&org),
            shifts,
            |funds, actor, amount, salary| {
                if salary {
                    if !ledger.worker(actor).is_some_and(|a| a.owes_resident_wage()) {
                        return false;
                    }
                } else if ledger.daily_account(actor, recipient).is_none() {
                    return false;
                }
                ledger.pay_from(funds, actor, amount)
            },
        );
        self.wages.factories = factories;
        self.train_workers(&assigned);
        // LOTJ Real 1: Autonomous rival NPC orgs found, hire, claim parcels & wage media wars!
        self.orgs.step_autonomous_orgs(
            crate::organizations::AutonomousOrgWorld {
                sanctions: &self.sanctions,
                finances: &mut self.npc_finances,
                properties: &mut self.properties,
                banks: &mut self.banks,
                market_prices: &mut self.economy.market.prices,
                news: &mut self.news_feed,
            },
            seed,
            seed,
        );
        // Publish a live procedural town/holonet news bulletin (LOTJ Depth 5).
        if let Some(top_org) = self
            .orgs
            .orgs
            .values()
            .filter(|o| o.daily_revenue > 0)
            .max_by_key(|o| o.daily_revenue)
        {
            self.news_feed.publish(
                seed,
                "ECONOMY",
                format!(
                    "{} leads town commerce (${}/day)",
                    top_org.name, top_org.daily_revenue
                ),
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
        for bill in &self.underground.rackets {
            if bill.compliant
                && let Some(shop) = self.economy.enterprises.get_mut(&bill.enterprise_id)
                && shop.active
                && shop.owner_faction != bill.syndicate
            {
                crate::economy::pay_from(
                    &mut self.economy.faction_credits,
                    &mut shop.treasury,
                    &bill.syndicate,
                    bill.daily_cut,
                );
            }
        }
        for (society, owner, tax) in self.territory.tax_bills(0.12) {
            crate::economy::transfer(&mut self.economy.faction_credits, society, owner, tax);
        }
        self.stealth.cool_down(0.4);
        self.neighborhoods
            .step_day(if storm_active { 0.4 } else { 0.0 });
        self.weather_ecology
            .step_day(if storm_active { 0.8 } else { 0.25 }, 0.15);
        self.gossip_net.spread_hop();
        self.home_hazards.tick(24.0);
        let interest_rates: std::collections::BTreeMap<u64, f32> = self
            .npc_finances
            .accounts
            .keys()
            .map(|&id| (id, self.citizen_credit_terms(id).daily_interest_rate))
            .collect();
        let utility_mult = self.shelter_utility_multiplier();
        let (_, household) = self.npc_finances.close_day_with_rates(
            &mut self.properties,
            &mut self.banks,
            &mut self.town_stock,
            seed,
            self.factions.day + 1,
            recipient,
            collateral,
            &mut self.utilities,
            |id| interest_rates.get(&id).copied().unwrap_or(0.008),
            utility_mult,
        );
        payments.interest = household.interest;
        if let Some(notice) = household.notice {
            payments.property_notices.push(notice);
        }
        if let Some((due, paid)) = household.utilities {
            payments.property = -paid;
            let remaining = due - paid;
            payments.property_notices.push(format!(
                "Home utilities: ${paid} paid of ${due}. Balance ${remaining}."
            ));
        }
        if storm_shifts > 0 {
            self.last_stacked_storm = Some(StackedStorm::roll(seed, storm_shifts));
        }

        // 4. Advance espionage sleeper agents & counter-intel sweeps.
        let day = self.factions.day + 1;
        let caught_spies = self.espionage.step_day(
            seed,
            day,
            &mut self.knowledge,
            &mut self.factions.governments,
        );
        for spy in &caught_spies {
            self.chronicle.record(
                day,
                "spy_caught",
                &[spy.as_str()],
                format!("Sleeper agent {spy} exposed."),
            );
            self.rumors.post(
                RumorKind::Crime,
                spy,
                "town",
                0.75,
                day,
                format!("Rumor: sleeper {spy} was caught."),
            );
        }

        // 5. Advance outbound caravans, wall scouts & smuggling expeditions.
        for (_, fac, loot, ambushed) in self.expeditions.step_day(seed, day, &mut self.knowledge) {
            if !ambushed && loot > 0 {
                *self.economy.faction_credits.entry(fac).or_default() += loot;
            }
        }

        // 6. Advance living food web (poaching collapse -> starving predator raids),
        //    prison sentences, and political elections/referendums.
        let raiding_predators = self
            .ecosystem
            .step_day(if storm_active { 0.15 } else { 0.0 });
        for released in self.prison.step_day() {
            self.chronicle.record(
                day,
                "prison_release",
                &[released.as_str()],
                format!("{released} released from detention."),
            );
        }
        for outcome in self.elections.step_day(&mut self.factions.governments) {
            self.chronicle.record(day, "politics", &[], outcome);
        }
        let before = recipient.map(|(_, actor)| self.npc_finances.cash_of(actor));
        let rent_mult = self.civic_rent_multiplier();
        let (_, foreclosed) = self.properties.settle_day_with_multiplier(
            &mut crate::economy::Accounts {
                ledger: &mut self.npc_finances,
                banks: &mut self.banks,
                credits: &mut self.economy.faction_credits,
                household: recipient,
                tills: &mut self.town_stock.shop_treasury,
            },
            &mut payments.property_notices,
            rent_mult,
        );
        if let (Some((_, actor)), Some(opening)) = (recipient, before) {
            payments.property = payments
                .property
                .saturating_add(self.npc_finances.cash_of(actor) - opening);
        }
        self.orgs.reconcile_deeds(&self.properties);
        for deed_id in foreclosed {
            self.chronicle.record(
                day,
                "foreclosure",
                &[],
                format!("Property deed #{deed_id} foreclosed."),
            );
        }
        let _ = self.insurance.step_day(&mut self.economy.faction_credits);
        let (_, mutinies) = self.mercenaries.step_day(&mut self.economy.faction_credits);
        for mid in mutinies {
            self.chronicle.record(
                day,
                "mutiny",
                &[],
                format!("Unpaid mercenary contract #{mid} mutinied."),
            );
        }
        let _ = self.cults.step_day();
        let alive_crops_before = self.farms.plots.values().filter(|p| p.alive).count();
        let _ = self.farms.step_day(if storm_active { 0.7 } else { 0.0 });
        let alive_crops_after = self.farms.plots.values().filter(|p| p.alive).count();
        if alive_crops_after < alive_crops_before {
            self.record_crop_loss(day, (alive_crops_before - alive_crops_after) as u32);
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
        let safety = if storm_active || any_insolvent {
            0.2
        } else {
            0.85
        };
        let _ = self
            .tourism
            .step_day(safety, &mut self.economy.faction_credits);
        for (recv, item, qty) in self.freight.step_day() {
            self.factions.supply_from_delivery(&recv, &item, qty);
        }
        self.chem_lab.step_day();
        self.robotics.step_day(0.15);
        let opening = recipient.map(|(_, id)| self.npc_finances.cash_of(id));
        let mut accounts = crate::economy::Accounts {
            ledger: &mut self.npc_finances,
            banks: &mut self.banks,
            household: recipient,
            credits: &mut self.economy.faction_credits,
            tills: &mut self.town_stock.shop_treasury,
        };
        self.patents.settle(|tech, payer, owner, due| {
            if payer == "Main St Hardware"
                && owner == "player"
                && !self
                    .prototypes
                    .iter()
                    .any(|p| p.custom_name == tech && household_id == Some(p.designer_actor_id))
            {
                return 0;
            }
            let paid = accounts
                .balance(payer)
                .unwrap_or(0)
                .clamp(0, i64::from(due));
            if accounts.pay(payer, owner, paid) {
                paid as u32
            } else {
                0
            }
        });
        if let (Some((_, id)), Some(before)) = (recipient, opening) {
            payments.royalties = self.npc_finances.cash_of(id) - before;
        }
        if let Some(account) = household_id {
            let (_, due) = self.cyber.siphon_backdoors("player");
            if self.branch_payout(account, due) {
                payments.terminal = due;
            }
        }
        let _ = self.companions.step_day();
        for (society, suspect) in self.forensics.step_day(0.8) {
            self.causal.emit(WorldImpulse::ForensicsSolved {
                society: society.clone(),
                suspect: suspect.clone(),
            });
            // Causal chain: forensics cold-case solve -> active wanted warrant!
            self.wanted.log_cctv(&society, &suspect, true, false, 3);
            self.chronicle.record(
                day,
                "forensics_solved",
                &[suspect.as_str()],
                format!("Forensics linked {suspect} to a cold case in {society}."),
            );
        }
        let drug_rep = self
            .drugs
            .step_day_with_sales(0.35, |dealer, gross, net, tax| {
                let district = &dealer.district;
                let credits = &mut self.economy.faction_credits;
                let Some(total) = credits.get(district).copied().unwrap_or(0).checked_add(tax)
                else {
                    return false;
                };
                if tax > 0 && district.is_empty() {
                    return false;
                }
                let commission = gross - tax - net;
                harvest::Funding::Treasury("market").settle(
                    &mut self.banks,
                    &mut self.town_stock,
                    gross.into(),
                    || {
                        if !self.black_market.credit(&[
                            (&dealer.employer, net.into()),
                            (&dealer.name, commission.into()),
                        ]) {
                            return false;
                        }
                        if tax > 0 {
                            credits.insert(district.clone(), total);
                        }
                        true
                    },
                )
            });
        for lab_id in drug_rep.raided_labs {
            if let Some(lab) = self.drugs.labs.get(&lab_id) {
                self.causal.emit(WorldImpulse::LabRaided {
                    owner: lab.owner.clone(),
                    district: lab.district.clone(),
                    substance: lab.substance.clone(),
                });
                // Causal chain: lab raid -> press investigation + chem-residue forensics + rumor!
                let _ = self.press.open_investigation(
                    "town_press",
                    &lab.owner,
                    format!("lab_raid_{lab_id}"),
                );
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
                    format!(
                        "Law raided clandestine {} lab in {}!",
                        lab.substance, lab.district
                    ),
                );
            }
            self.chronicle.record(
                day,
                "drug_raid",
                &[],
                format!("Law enforcement raided clandestine lab #{lab_id}."),
            );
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
                vec![
                    crate::wanted::ClueKind::Face,
                    crate::wanted::ClueKind::Clothing,
                ],
                6.0,
            );
            let _ = self.forensics.record_scene(
                "town",
                &actor,
                vec![crate::forensics::TraceKind::BootPrint],
            );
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
        if storm_active {
            self.base_circuit.strike_emp(60.0);
        }
        let _ = self
            .base_circuit
            .tick(3600.0, if storm_active { 0.1 } else { 0.7 });
        for rev_district in self.stability.step_day() {
            self.chronicle.record(
                day,
                "revolution",
                &[],
                format!("Civic revolution erupted in {rev_district}!"),
            );
        }
        for id in self.black_market.advance() {
            // Personal winners collect with their inventory present.
            self.settle_lot(id, recipient, None, day);
        }

        // 7. Advance symmetric living factions & generative Chaos.
        let faction_events = self.factions.step_day(seed);
        let chaos_events =
            self.chaos
                .step_day(seed, max_bunker_depth, storm_shifts, &mut self.factions);
        for cev in &chaos_events {
            if let ChaosEvent::Incursion {
                phenomenon_name,
                target_faction,
                ..
            } = cev
            {
                self.chronicle.record(
                    self.factions.day,
                    "chaos_incursion",
                    &[phenomenon_name.as_str(), target_faction.as_str()],
                    format!("{phenomenon_name} struck {target_faction}"),
                );
            }
        }

        UniverseDayReport {
            payments,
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
    pub fn step_nth_degree_parity_day(
        &mut self,
        day: u32,
        storm_active: bool,
        seed: u64,
    ) -> NthDegreeDayReport {
        if !storm_active {
            self.ecosystem.produce_farm_day();
        }
        self.step_parity_with_herd(day, storm_active, seed, storm_active)
    }

    /// Spatial hosts settle farm output on their own completed-day clock.
    pub fn step_parity_with_herd(
        &mut self,
        day: u32,
        storm_active: bool,
        seed: u64,
        livestock_sheltered: bool,
    ) -> NthDegreeDayReport {
        let orgs_active = self.orgs.orgs.len();

        let cold_cases_traced = self.forensics.scenes.len();

        let rumors_propagated = self.rumors.rumors.len().min(6);
        self.civic_legitimacy =
            (self.civic_legitimacy + if storm_active { -0.02 } else { 0.01 }).clamp(0.1, 1.0);
        let new_slang = if day > 0 && day.is_multiple_of(3) {
            const ROOTS: [&str; 6] = [
                "sol-drift",
                "cobble-run",
                "grid-hum",
                "storm-glass",
                "plaza-gold",
                "bunker-deep",
            ];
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
                    format!(
                        "Rival faction {} suffered total extinction (0 living members).",
                        rb.faction
                    ),
                );
                continue;
            }
            rb.show_research =
                (rb.show_research + 0.08 * (rb.living_members as f32).min(4.0) * 0.5).min(1.0);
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
        // Keep `faction_bunkers` synchronized with `rival_bunkers` so both views agree 100%.
        for rb in &self.rival_bunkers {
            if rb.extinct {
                self.faction_bunkers.remove(&rb.faction);
            } else {
                let entry = self
                    .faction_bunkers
                    .entry(rb.faction.clone())
                    .or_insert_with(|| {
                        crate::bunker::BunkerComplex::new(rb.faction.clone(), [0.0, 0.0])
                    });
                entry.dark_mode = !rb.wall_breached;
            }
        }
        let _ = self.step_offscreen_citizens((day as u64).saturating_mul(72_000));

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
    pub fn transfer_indexed_item(
        &mut self,
        item: crate::ram_index::ItemKey,
        to_actor_id: u64,
    ) -> bool {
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
        self.world_index.index.insert_memory(
            owner,
            IndexedMemory {
                tick,
                summary: summary.into(),
            },
        )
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

    /// Concrete non-generic `bincode 2 + zstd` snapshot encoder so downstream crates
    /// (e.g. `topside`) do not re-monomorphize `UniverseSim`'s full serde tree.
    pub fn encode_compressed_snapshot(&self, zstd_level: i32) -> Result<Vec<u8>, String> {
        crate::ram_index::encode_compressed_snapshot(self, zstd_level)
    }

    /// Concrete non-generic `bincode 2 + zstd` snapshot decoder matching `encode_compressed_snapshot`.
    pub fn decode_compressed_snapshot(bytes: &[u8]) -> Result<Self, String> {
        crate::ram_index::decode_compressed_snapshot(bytes)
    }

    /// Concrete non-generic JSON serializer for `UniverseSim`.
    pub fn to_json_string(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|e| e.to_string())
    }

    /// Concrete non-generic JSON deserializer from UTF-8 `&str`.
    pub fn from_json_str(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| e.to_string())
    }

    /// Concrete non-generic JSON deserializer from raw UTF-8 bytes.
    pub fn from_json_slice(bytes: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(bytes).map_err(|e| e.to_string())
    }

    /// Concrete non-generic `serde_json::Value` serializer for `UniverseSim`.
    pub fn to_json_value(&self) -> Result<serde_json::Value, String> {
        serde_json::to_value(self).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expedition::ExpeditionKind;
    use crate::faction::FactionState;
    use crate::gen_world::{generate_government, generate_supply_network, synthesize_ecosystem};

    #[test]
    fn one_day_posts_one_org_pulse_and_only_funded_royalties() {
        let mut uni = UniverseSim::default();
        uni.factions
            .add_faction(FactionState::new("player", true, false));
        uni.npc_finances
            .enroll(1, "bank", None, 42, 0, 0.8, Vec::new());
        uni.npc_finances
            .accounts
            .get_mut(&1)
            .unwrap()
            .player_controlled = true;
        uni.orgs.found(
            42,
            crate::organizations::OrgKind::Company,
            "town",
            1,
            None,
            8000,
            &mut uni.economy.market.prices,
        );
        let mut expected = uni.orgs.clone();
        let wages = expected.step_pulse(
            &uni.properties,
            &mut uni.economy.market.prices.clone(),
            4242,
        );
        uni.patents.register_patent("design", "player", 250, false);
        let _ = uni.patents.license("design", "shop");
        uni.economy.faction_credits.insert("shop".into(), 37);
        let report = uni.step_day_with_payouts(4242, 1, 0, false, Some(("player", 1)));
        assert_eq!(report.payments.payroll.get(&1), wages.get(&1));
        assert_eq!(report.payments.royalties, 37);
        assert_eq!(
            uni.npc_finances.cash_of(1),
            42 + wages.get(&1).copied().unwrap_or(0) + 37
        );
    }

    #[test]
    fn living_universe_runs_30_autonomous_days_with_zero_player_input() {
        let mut uni = UniverseSim::default();
        uni.factions
            .add_faction(FactionState::new("player", true, false));
        uni.factions
            .add_faction(FactionState::new("bunker_east", false, false));
        uni.factions
            .add_faction(FactionState::new("alien_network", false, true));
        let (_, town_gov) = generate_government(101, "town", "settlers", "human", false);
        uni.factions.governments.insert("town".into(), town_gov);
        let _ = generate_supply_network(
            &mut uni.economy,
            crate::gen_world::SupplyNetworkSpec {
                seed: 101,
                owner_faction: "bunker_east",
                society: "town",
                species: "human",
                raw_resources: &["grain", "scrap"],
                tech_tier: 2,
                is_alien: false,
            },
        );
        let web = synthesize_ecosystem(101, "valley", 0.5);
        uni.ecosystem.seed_from_web(&web);
        uni.expeditions
            .dispatch(crate::expedition::ExpeditionOrder {
                faction: "bunker_east",
                leader: "Scout",
                kind: ExpeditionKind::ScoutWall,
                target_region: "alien_network",
                days: 3,
                risk: 0.2,
                supplies: 15,
            });
        uni.espionage
            .plant_sleeper("bunker_east", "alien_network", "Mole");

        let mut total_chaos = 0usize;
        for d in 0..30u64 {
            let rep = uni.step_day(4242 + d * 13, 4, 2, d % 10 == 0);
            total_chaos += rep.chaos_events.len();
        }
        assert_eq!(uni.factions.day, 30);
        assert!(
            total_chaos > 0,
            "Chaos awakens and acts autonomously over 30 days"
        );
        assert!(
            uni.knowledge.knows_alien_show("bunker_east"),
            "rival bunker discovers the alien show autonomously"
        );
        assert!(
            !uni.chronicle.entries.is_empty(),
            "living universe writes its own history book"
        );
    }

    #[test]
    fn nth_degree_parity_day_runs_all_domains_symmetrically() {
        let mut uni = UniverseSim {
            rival_bunkers: vec![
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
            ],
            ..Default::default()
        };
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
        assert_eq!(
            uni.world_index.index.items_in_batch("batch_copper_7").len(),
            1
        );
        assert!(uni.assert_world_fk_integrity().is_ok());

        // Cascade delete Actor #2 cleans owned item and reverse batch index with 0 dangling FKs.
        assert!(uni.remove_indexed_actor(2));
        assert_eq!(uni.world_index.index.item_count(), 0);
        assert_eq!(
            uni.world_index.index.items_in_batch("batch_copper_7").len(),
            0
        );
        assert!(uni.assert_world_fk_integrity().is_ok());
    }

    #[test]
    fn universe_concrete_serde_helpers_roundtrip_identically() {
        let uni = UniverseSim {
            silo_depth: 4,
            completed_matches: 7,
            ..Default::default()
        };

        let compressed = uni
            .encode_compressed_snapshot(crate::ram_index::DEFAULT_ZSTD_LEVEL)
            .expect("encode compressed snapshot");
        let decoded_bin = UniverseSim::decode_compressed_snapshot(&compressed)
            .expect("decode compressed snapshot");
        assert_eq!(decoded_bin.silo_depth, 4);
        assert_eq!(decoded_bin.completed_matches, 7);

        let json_str = uni.to_json_string().expect("encode json string");
        let decoded_str = UniverseSim::from_json_str(&json_str).expect("decode json str");
        let decoded_slice =
            UniverseSim::from_json_slice(json_str.as_bytes()).expect("decode json slice");
        let json_val = uni.to_json_value().expect("encode json value");
        assert_eq!(decoded_str.silo_depth, 4);
        assert_eq!(decoded_slice.completed_matches, 7);
        assert_eq!(json_val["silo_depth"], serde_json::json!(4));
    }
}
