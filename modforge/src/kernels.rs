//! The 7 Universal `modforge` Kernels (`Kernel-Consolidation 1-7`, `docs/nth-degree-parity-spec.md`).
//!
//! Provides ONE canonical, engine-agnostic, zero-Bevy facade over the 7 mathematical
//! primitives that every Topside domain composes on:
//! 1. Conserved Matter & Pool Kernel (`ConservedPool`, `MaterialSample`, `MatterProps`, `craft_engine`)
//! 2. Flow & Structural Graph Kernel (`FlowNetwork`, `Build`, `WindowState`, `BuildingCircuit`, `PartGraph`, `MunicipalGrid`)
//! 3. Reactive Rule & Causal Kernel (`RuleGraph`, `CausalBus`, `step_room_airflow`, `AcousticBarrier`)
//! 4. Conserved Ledger, Contract & Org Kernel (`TransferLedger`, `NpcFinanceLedger`, `OrganizationLedger`, `LaborBoard`, `ConservedTownStock`)
//! 5. Epistemic Belief, Law & Influence Kernel (`KnowledgeLedger`, `ForensicsLab`, `ElectionBoard`, `SocialGraph`)
//! 6. Mastery, Lineage & Biology Kernel (`LineageBoard`, `SpeciesBiology`, `EcosystemWorld`, `ThreeWayConflict`)
//! 7. Universal GOAP / Utility Agency Kernel (`TownGoapDomain`, `ReusableGoapPlanner`, `WorldStateIndex`)

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

// --- Kernel 1: Conserved Matter & Pool Kernel ---
pub use crate::chemistry::{MatterProps, Reaction, Stimulus};
pub use crate::craft_engine::{
    CraftEngine, CraftedDevice, MaterialSample, PartGraph, PartNode, PartSocket, ProcessKind,
    ProcessParams, ToolingTier, run_process, run_process_with_bus,
};
pub use crate::drug_economy::ChemVector;

/// Generic conserved physical resource pool (never creates matter from thin air).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ConservedPool {
    pub stocks: BTreeMap<String, f32>,
    pub caps: BTreeMap<String, f32>,
}

impl ConservedPool {
    pub fn seed(&mut self, resource: impl Into<String>, initial: f32, cap: f32) {
        let key = resource.into();
        let cap = cap.max(0.0);
        self.caps.insert(key.clone(), cap);
        self.stocks.insert(key, initial.clamp(0.0, cap));
    }

    pub fn balance(&self, resource: &str) -> f32 {
        self.stocks.get(resource).copied().unwrap_or(0.0)
    }

    pub fn deposit(&mut self, resource: &str, amount: f32) -> f32 {
        let cap = self.caps.get(resource).copied().unwrap_or(f32::INFINITY);
        let cur = self.stocks.entry(resource.to_string()).or_insert(0.0);
        let before = *cur;
        *cur = (*cur + amount.max(0.0)).min(cap);
        *cur - before
    }

    pub fn withdraw(&mut self, resource: &str, amount: f32) -> f32 {
        let Some(cur) = self.stocks.get_mut(resource) else {
            return 0.0;
        };
        let take = amount.max(0.0).min(*cur);
        *cur -= take;
        take
    }

    pub fn regenerate_daily(&mut self, rate_fraction: f32) {
        let frac = rate_fraction.clamp(0.0, 1.0);
        for (k, v) in &mut self.stocks {
            if let Some(&cap) = self.caps.get(k) {
                *v = (*v + cap * frac).min(cap);
            }
        }
    }
}

// --- Kernel 2: Flow & Structural Graph Kernel ---
pub use crate::building::{Build, Grade, Kind, Piece, PieceFamily, Slot};
pub use crate::power::MunicipalGrid;
pub use crate::structure::{BuildingCircuit, WindowHitOutcome, WindowState};

/// Generic directed flow network for electricity, water pressure, fuel pipes, and logistics.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FlowNetwork {
    pub supply: BTreeMap<String, f32>,
    pub demand: BTreeMap<String, f32>,
    pub edges: BTreeMap<String, Vec<String>>,
    pub closed_switches: BTreeSet<String>,
}

impl FlowNetwork {
    pub fn set_supply(&mut self, node: impl Into<String>, amount: f32) {
        self.supply.insert(node.into(), amount.max(0.0));
    }

    pub fn set_demand(&mut self, node: impl Into<String>, amount: f32) {
        self.demand.insert(node.into(), amount.max(0.0));
    }

    pub fn connect(&mut self, from: impl Into<String>, to: impl Into<String>) {
        self.edges.entry(from.into()).or_default().push(to.into());
    }

    pub fn set_switch(&mut self, node: &str, open: bool) {
        if open {
            self.closed_switches.insert(node.to_string());
        } else {
            self.closed_switches.remove(node);
        }
    }

    /// Propagate flow from all supply roots through active switches; returns powered/pressurized nodes.
    pub fn powered_nodes(&self) -> BTreeSet<String> {
        let mut reachable = BTreeSet::new();
        let mut queue = VecDeque::new();
        for (node, &sup) in &self.supply {
            if sup > 0.0 && !self.closed_switches.contains(node) {
                reachable.insert(node.clone());
                queue.push_back(node.clone());
            }
        }
        while let Some(cur) = queue.pop_front() {
            if let Some(nexts) = self.edges.get(&cur) {
                for nxt in nexts {
                    if !self.closed_switches.contains(nxt) && reachable.insert(nxt.clone()) {
                        queue.push_back(nxt.clone());
                    }
                }
            }
        }
        reachable
    }

    /// Project a `MunicipalGrid` onto this shared `FlowNetwork` primitive (`Cohesion-1`).
    pub fn from_municipal_grid(grid: &MunicipalGrid) -> Self {
        grid.to_flow_network()
    }

    /// Propagate conserved supply across reachable nodes in deterministic key order,
    /// allocating each node its full demand when sufficient supply remains (else `0.0`).
    pub fn propagate_conserved_flow(&self) -> rustc_hash::FxHashMap<String, f32> {
        let reachable = self.powered_nodes();
        let mut left: f32 = reachable
            .iter()
            .filter_map(|n| self.supply.get(n))
            .copied()
            .sum();
        let mut supplied = rustc_hash::FxHashMap::default();
        supplied.reserve(reachable.len());
        for node in reachable {
            let req = self.demand.get(&node).copied().unwrap_or(0.0);
            if req <= left {
                left -= req;
                supplied.insert(node, req);
            } else {
                supplied.insert(node, 0.0);
            }
        }
        supplied
    }

    /// True if `node` is reachable through closed switches and receives its full demand.
    pub fn is_node_supplied(&self, node: &str) -> bool {
        let alloc = self.propagate_conserved_flow();
        let Some(&got) = alloc.get(node) else {
            return false;
        };
        let req = self.demand.get(node).copied().unwrap_or(0.0);
        req <= 0.0 || got + 1e-4 >= req
    }
}

// --- Kernel 3: Reactive Rule & Causal Kernel ---
pub use crate::causal_bus::{CausalBus, WorldImpulse};
pub use crate::chemistry::{
    AcousticBarrier, RoomAirflowResult, attenuate_sound, step_room_airflow,
};
pub use crate::rules::{Effect, RuleGraph, Scope, Trigger};

// --- Kernel 4: Conserved Ledger, Contract & Org Kernel ---
pub use crate::contract_sim::{DeliveryKind, LaborBoard};
pub use crate::economy::ConservedTownStock;
pub use crate::npc_finances::NpcFinanceLedger;
pub use crate::organizations::OrganizationLedger;

/// Zero-sum conserved currency ledger across arbitrary account IDs (never overdraws or mints).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TransferLedger {
    pub balances: BTreeMap<String, i64>,
}

impl TransferLedger {
    pub fn seed(&mut self, account: impl Into<String>, amount: i64) {
        self.balances.insert(account.into(), amount.max(0));
    }

    pub fn balance(&self, account: &str) -> i64 {
        self.balances.get(account).copied().unwrap_or(0)
    }

    pub fn total_supply(&self) -> i64 {
        self.balances.values().sum()
    }

    pub fn transfer(&mut self, from: &str, to: &str, amount: i64) -> bool {
        if amount <= 0 {
            return false;
        }
        let avail = self.balance(from);
        if avail < amount {
            return false;
        }
        *self.balances.entry(from.to_string()).or_insert(0) -= amount;
        *self.balances.entry(to.to_string()).or_insert(0) += amount;
        true
    }
}

// --- Kernel 5: Epistemic Belief, Law & Influence Kernel ---
pub use crate::court_drama::SocialGraph;
pub use crate::election_sim::ElectionBoard;
pub use crate::forensics::ForensicsLab;
pub use crate::gen_world::{KnowledgeLedger, RumorBoard};

// --- Kernel 6: Mastery, Lineage & Biology Kernel ---
pub use crate::boss_mutations::{ActorLineage, LineageBoard, ThreeWayConflict};
pub use crate::drug_economy::SpeciesBiology;
pub use crate::ecosystem::EcosystemWorld;

// --- Kernel 7: Universal GOAP / Utility Agency Kernel ---
pub use crate::ram_index::{ActorKey, ReusableGoapPlanner, WorldIndex, town_goap};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seven_universal_kernels_enforce_conservation_and_flow() {
        // K1: ConservedPool never yields more than deposited.
        let mut pool = ConservedPool::default();
        pool.seed("copper_ore", 10.0, 20.0);
        assert_eq!(pool.withdraw("copper_ore", 7.0), 7.0);
        assert_eq!(pool.withdraw("copper_ore", 10.0), 3.0);
        assert_eq!(pool.balance("copper_ore"), 0.0);
        pool.regenerate_daily(0.25);
        assert!((pool.balance("copper_ore") - 5.0).abs() < 1e-4);

        // K2: FlowNetwork cuts downstream nodes when a building breaker trips.
        let mut grid = FlowNetwork::default();
        grid.set_supply("substation", 200.0);
        grid.connect("substation", "house_breaker");
        grid.connect("house_breaker", "ceiling_light");
        assert!(grid.powered_nodes().contains("ceiling_light"));
        grid.set_switch("house_breaker", true);
        assert!(!grid.powered_nodes().contains("ceiling_light"));

        // K4: TransferLedger is strictly zero-sum and refuses overdrafts.
        let mut ledger = TransferLedger::default();
        ledger.seed("actor_1", 42);
        ledger.seed("bakery", 100);
        assert!(!ledger.transfer("actor_1", "bakery", 50));
        assert!(ledger.transfer("actor_1", "bakery", 12));
        assert_eq!(ledger.balance("actor_1"), 30);
        assert_eq!(ledger.balance("bakery"), 112);
        assert_eq!(ledger.total_supply(), 142);
    }

    #[test]
    fn flow_network_unifies_municipal_grid_and_room_atmos_conduction() {
        let mut grid = MunicipalGrid::default();
        let flow = FlowNetwork::from_municipal_grid(&grid);
        assert!(flow.is_node_supplied("bakery_oven"));
        assert!(flow.is_node_supplied("window_glow"));

        // Brownout at 20 kW matches MunicipalGrid::is_device_powered exactly.
        grid.substation_output_kw = 20.0;
        let brownout = FlowNetwork::from_municipal_grid(&grid);
        assert_eq!(
            brownout.is_node_supplied("bakery_oven"),
            grid.is_device_powered("bakery_oven")
        );
        assert_eq!(
            brownout.is_node_supplied("window_glow"),
            grid.is_device_powered("window_glow")
        );

        // Breaker trip cuts all downstream nodes.
        grid.trip_breaker();
        let dark = FlowNetwork::from_municipal_grid(&grid);
        assert!(!dark.is_node_supplied("bakery_oven"));

        // RoomAtmosNetwork applies FlowNetwork & steps conduction with reusable scratch buffers.
        let mut atmos = RoomAtmosNetwork::new(2000.0, 500.0);
        let r0 = atmos.add_room(RoomAtmos::ambient("bakery_oven"));
        let r1 = atmos.add_room(RoomAtmos::ambient("hallway"));
        let cond = RoomAtmosNetwork::aperture_conductance(1, 1);
        assert!(cond > 0.5 && cond <= 1.0);
        atmos.connect_rooms(r0, r1, cond);
        if let Some(rm) = atmos.room_mut(r0) {
            rm.temp_c = 120.0;
            rm.smoke_density = 0.8;
        }
        atmos.apply_flow_network(&dark);
        assert!(!atmos.room(r0).expect("r0").breaker_closed);
        let _ = atmos.step_conduction(1.0);
        let _ = atmos.step_conduction(1.0);
        assert!(atmos.room(r1).expect("r1").smoke_density > 0.0);

        // LawAuditEntry hush (scope, action, match) evidence log.
        let mut law_eng = EpistemicLawEngine::default();
        law_eng.enact_law(ScopedLaw {
            zone: "plaza".to_string(),
            prohibited_act: "theft".to_string(),
            fine: 150,
            jail_days: 2,
            enacted_by: 1,
        });
        let hit = law_eng
            .evaluate_act_audited("plaza", "theft", 900)
            .expect("plaza theft should match");
        assert_eq!(hit.scope_zone, "plaza");
        assert_eq!(hit.matched_prohibition, "theft");
        assert_eq!(hit.fine, 150);
        assert!(hit.evidence.contains("plaza"));
        assert!(
            law_eng
                .evaluate_act_audited("woods", "theft", 900)
                .is_none()
        );
    }

    #[test]
    fn room_atmos_flat_network_updates_edges_and_conserves_heat_and_o2() {
        let mut net = RoomAtmosNetwork::with_capacity(4, 4, 10_000.0, 500.0);
        let a = net.add_room(RoomAtmos::ambient("a"));
        let b = net.add_room(RoomAtmos::ambient("b"));
        let c = net.add_room(RoomAtmos::ambient("c"));
        net.connect_rooms(a, b, 0.2);
        // Updating the same undirected pair in reverse order must overwrite conductance cleanly.
        net.connect_rooms(b, a, 0.8);
        net.connect_rooms(b, c, 0.6);

        net.room_mut(a).expect("room a").temp_c = 120.0;
        net.room_mut(a).expect("room a").oxygen_frac = 0.25;
        net.room_mut(c).expect("room c").oxygen_frac = 0.17;

        let init_temp = net.room(a).expect("a").temp_c
            + net.room(b).expect("b").temp_c
            + net.room(c).expect("c").temp_c;
        let init_o2 = net.room(a).expect("a").oxygen_frac
            + net.room(b).expect("b").oxygen_frac
            + net.room(c).expect("c").oxygen_frac;

        for _ in 0..10 {
            let _ = net.step_conduction(1.0);
        }

        let end_temp = net.room(a).expect("a").temp_c
            + net.room(b).expect("b").temp_c
            + net.room(c).expect("c").temp_c;
        let end_o2 = net.room(a).expect("a").oxygen_frac
            + net.room(b).expect("b").oxygen_frac
            + net.room(c).expect("c").oxygen_frac;

        assert!((end_temp - init_temp).abs() < 1e-3);
        assert!((end_o2 - init_o2).abs() < 1e-4);
        assert!(net.room(b).expect("b").temp_c > 25.0);
    }
}

// --- Folded N-th Degree Simulation & Advanced Kernel Primitives (Kernel-Dedupe 1) ---
pub use self::advanced::{
    AcousticSignal, Blueprint, CultureEngine, FactionKind, FactionMetaState, FestivalResult,
    MetaSymmetryEngine, PatentAndFactoryEngine, PatentRecord, ProducedUnit, RadioMood,
    RadioMoodConfig, SlangTerm, StructuralGraph, StructuralPiece, SurfaceMaterial, TransitEngine,
    TransitVehicle, VehicleMode, compute_occluded_sound, select_radio_mood, select_radio_mood_with,
};
pub use self::sim::{
    ActorId, BioResponse, BiochemistryDef, BiochemistryTable, CaseFile, ClueKind,
    ConservedMarketEngine, CropBatch, DvrRecording, EpistemicLawEngine, EpistemicSocialEngine,
    FoodWebState, KnownFact, LawAuditEntry, Organization, PhysEvent, PhysEventKind, PhysVerb,
    RoomAtmos, RoomAtmosNetwork, ScopedLaw, ShedClue, SpeciesChemProfile, SpeciesKind,
    evaluate_biochemistry, evaluate_biochemistry_with,
};
pub use petgraph::graph::NodeIndex;

pub mod sim {

    use std::collections::HashMap;

    use foldhash::fast::RandomState as FoldRandomState;
    use petgraph::graph::NodeIndex;
    use rustc_hash::FxHashMap;
    use serde::{Deserialize, Serialize};
    use smallvec::SmallVec;

    /// Universal actor identifier shared identically by player, NPCs, rival factions, and aliens.
    pub type ActorId = u64;

    // ===========================================================================
    // 1. Phys-N: Room-to-Room MatterProps Conduction & Conserved Multi-Utility Grid
    // ===========================================================================
    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct RoomAtmos {
        pub name: String,
        pub temp_c: f32,
        pub oxygen_frac: f32,
        pub smoke_density: f32,
        pub toxicity: f32,
        pub wetness: f32,
        pub exposed_voltage_v: f32,
        pub burning: bool,
        pub flammable_fuel: f32,
        pub watts_demand: f32,
        pub watts_supplied: f32,
        pub water_liters: f32,
        pub fuel_liters: f32,
        pub breaker_closed: bool,
        pub backup_watts: f32,
    }

    impl RoomAtmos {
        pub fn ambient(name: impl Into<String>) -> Self {
            Self {
                name: name.into(),
                temp_c: 21.0,
                oxygen_frac: 0.21,
                smoke_density: 0.0,
                toxicity: 0.0,
                wetness: 0.0,
                exposed_voltage_v: 0.0,
                burning: false,
                flammable_fuel: 20.0,
                watts_demand: 500.0,
                watts_supplied: 500.0,
                water_liters: 100.0,
                fuel_liters: 0.0,
                breaker_closed: true,
                backup_watts: 0.0,
            }
        }

        /// True if room atmosphere causes hypoxia (<14% O2) or severe smoke/toxicity.
        pub fn is_hazardous(&self) -> bool {
            self.oxygen_frac < 0.14 || self.smoke_density > 0.45 || self.toxicity > 0.35
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum PhysEventKind {
        WetElectricalArc,
        ThermalIgnition,
        FireExtinguished,
        HypoxiaWarning,
        BreakerTripped,
        BreakerRepaired,
    }

    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct PhysEvent {
        pub room: usize,
        pub kind: PhysEventKind,
        pub actor: Option<ActorId>,
    }

    #[derive(Clone, Copy, Debug)]
    pub enum PhysVerb {
        ExtinguishWithWater {
            liters: f32,
        },
        RepairBreakerWithScrap {
            scrap: u32,
        },
        CutBreaker,
        SetVentConductance {
            neighbor: NodeIndex,
            conductance: f32,
        },
        WireBackupGenerator {
            watts: f32,
            fuel_liters: f32,
        },
    }

    /// Directed/undirected room-to-room atmospheric & utility conduction network.
    #[derive(Clone)]
    pub struct RoomAtmosNetwork {
        rooms: Vec<RoomAtmos>,
        /// Canonical undirected edges `(lo, hi, conductance)` with `lo < hi`.
        edges: Vec<(u32, u32, f32)>,
        /// Per-room outgoing edge indices where `lo == room_idx` (inline up to 4 for grid/building layouts).
        adj: Vec<SmallVec<[u32; 4]>>,
        pub grid_supply_watts: f32,
        pub water_tower_liters: f32,
        /// Single contiguous `[d_temp, d_o2, d_smoke, d_tox]` scratch buffer per room (0 allocs after warmup).
        deltas: Vec<[f32; 4]>,
        events_buf: Vec<PhysEvent>,
    }

    impl RoomAtmosNetwork {
        pub fn new(grid_supply_watts: f32, water_tower_liters: f32) -> Self {
            Self {
                rooms: Vec::new(),
                edges: Vec::new(),
                adj: Vec::new(),
                grid_supply_watts,
                water_tower_liters,
                deltas: Vec::new(),
                events_buf: Vec::new(),
            }
        }

        pub fn with_capacity(
            room_cap: usize,
            edge_cap: usize,
            grid_supply_watts: f32,
            water_tower_liters: f32,
        ) -> Self {
            Self {
                rooms: Vec::with_capacity(room_cap),
                edges: Vec::with_capacity(edge_cap),
                adj: Vec::with_capacity(room_cap),
                grid_supply_watts,
                water_tower_liters,
                deltas: Vec::with_capacity(room_cap),
                events_buf: Vec::with_capacity(room_cap.min(64)),
            }
        }

        /// Unified aperture conductance coupling open/broken windows and open doors (`Cohesion-1`).
        pub fn aperture_conductance(open_windows: u32, open_doors: u32) -> f32 {
            ((open_windows as f32) * 0.35 + (open_doors as f32) * 0.55).clamp(0.0, 1.0)
        }

        /// Apply a shared `FlowNetwork`'s breaker/supply state onto matching rooms (`Cohesion-1`).
        pub fn apply_flow_network(&mut self, flow: &super::FlowNetwork) {
            let alloc = flow.propagate_conserved_flow();
            for room in &mut self.rooms {
                if let Some(&watts) = alloc.get(&room.name) {
                    let req = flow.demand.get(&room.name).copied().unwrap_or(0.0);
                    let ok = req <= 0.0 || watts + 1e-4 >= req;
                    room.breaker_closed = ok;
                    if !ok {
                        room.watts_supplied = 0.0;
                    }
                } else if flow.demand.contains_key(&room.name) {
                    room.breaker_closed = false;
                    room.watts_supplied = 0.0;
                }
            }
        }

        pub fn add_room(&mut self, room: RoomAtmos) -> NodeIndex {
            let idx = self.rooms.len();
            self.rooms.push(room);
            self.adj.push(SmallVec::new());
            NodeIndex::new(idx)
        }

        /// Connect two rooms via a door/window/vent with `conductance` in `0.0..=1.0`.
        pub fn connect_rooms(&mut self, a: NodeIndex, b: NodeIndex, conductance: f32) {
            let (ia, ib) = (a.index(), b.index());
            if ia == ib || ia >= self.rooms.len() || ib >= self.rooms.len() {
                return;
            }
            let (lo, hi) = if ia < ib {
                (ia as u32, ib as u32)
            } else {
                (ib as u32, ia as u32)
            };
            let c = conductance.clamp(0.0, 1.0);
            for &edge_idx in &self.adj[lo as usize] {
                let e = &mut self.edges[edge_idx as usize];
                if e.1 == hi {
                    e.2 = c;
                    return;
                }
            }
            let edge_idx = self.edges.len() as u32;
            self.edges.push((lo, hi, c));
            self.adj[lo as usize].push(edge_idx);
        }

        pub fn room(&self, idx: NodeIndex) -> Option<&RoomAtmos> {
            self.rooms.get(idx.index())
        }

        pub fn room_mut(&mut self, idx: NodeIndex) -> Option<&mut RoomAtmos> {
            self.rooms.get_mut(idx.index())
        }

        /// 100% ActorId-symmetric physical manipulation of rooms, fires, vents, and utilities.
        pub fn apply_actor_verb(
            &mut self,
            actor: ActorId,
            room_idx: NodeIndex,
            verb: PhysVerb,
        ) -> Result<Option<PhysEvent>, String> {
            match verb {
                PhysVerb::ExtinguishWithWater { liters } => {
                    let take = liters.max(0.0);
                    let available = self.water_tower_liters.min(take);
                    if available <= 0.0 {
                        return Err("no conserved water available".to_string());
                    }
                    self.water_tower_liters -= available;
                    let room = self
                        .rooms
                        .get_mut(room_idx.index())
                        .ok_or_else(|| "invalid room".to_string())?;
                    room.wetness = (room.wetness + available * 0.05).min(1.0);
                    room.temp_c = (room.temp_c - available * 12.0).max(20.0);
                    if room.burning && (room.wetness >= 0.40 || room.temp_c < 180.0) {
                        room.burning = false;
                        return Ok(Some(PhysEvent {
                            room: room_idx.index(),
                            kind: PhysEventKind::FireExtinguished,
                            actor: Some(actor),
                        }));
                    }
                    Ok(None)
                }
                PhysVerb::RepairBreakerWithScrap { scrap } => {
                    if scrap == 0 {
                        return Err("repair requires real scrap parts".to_string());
                    }
                    let room = self
                        .rooms
                        .get_mut(room_idx.index())
                        .ok_or_else(|| "invalid room".to_string())?;
                    room.breaker_closed = true;
                    room.exposed_voltage_v = 0.0;
                    Ok(Some(PhysEvent {
                        room: room_idx.index(),
                        kind: PhysEventKind::BreakerRepaired,
                        actor: Some(actor),
                    }))
                }
                PhysVerb::CutBreaker => {
                    let room = self
                        .rooms
                        .get_mut(room_idx.index())
                        .ok_or_else(|| "invalid room".to_string())?;
                    room.breaker_closed = false;
                    room.watts_supplied = 0.0;
                    Ok(Some(PhysEvent {
                        room: room_idx.index(),
                        kind: PhysEventKind::BreakerTripped,
                        actor: Some(actor),
                    }))
                }
                PhysVerb::SetVentConductance {
                    neighbor,
                    conductance,
                } => {
                    self.connect_rooms(room_idx, neighbor, conductance);
                    Ok(None)
                }
                PhysVerb::WireBackupGenerator { watts, fuel_liters } => {
                    let room = self
                        .rooms
                        .get_mut(room_idx.index())
                        .ok_or_else(|| "invalid room".to_string())?;
                    room.backup_watts += watts.max(0.0);
                    room.fuel_liters += fuel_liters.max(0.0);
                    Ok(None)
                }
            }
        }

        /// Step room-to-room heat/O2/smoke/toxicity conduction, wet electrical arcs,
        /// combustion O2 drain, and conserved electrical load allocation (0 heap allocs after warmup).
        pub fn step_conduction(&mut self, dt_secs: f32) -> &[PhysEvent] {
            let dt = dt_secs.clamp(0.0, 5.0);
            let Self {
                rooms,
                edges,
                grid_supply_watts,
                deltas,
                events_buf,
                ..
            } = self;
            let n = rooms.len();
            events_buf.clear();

            // 1. Conserved electrical supply distribution (main grid + local fueled backups)
            let mut remaining_grid = grid_supply_watts.max(0.0);
            for (i, r) in rooms.iter_mut().enumerate() {
                let local_backup = if r.backup_watts > 0.0 && r.fuel_liters > 0.0 {
                    let burn = (dt * 0.02).min(r.fuel_liters);
                    r.fuel_liters -= burn;
                    r.backup_watts
                } else {
                    0.0
                };
                if r.breaker_closed {
                    let from_grid = remaining_grid.min((r.watts_demand - local_backup).max(0.0));
                    remaining_grid -= from_grid;
                    r.watts_supplied = local_backup + from_grid;
                } else {
                    r.watts_supplied = local_backup;
                }

                // Real physical wet electrical arc (zero scripted tick-modulo timers!)
                if r.watts_supplied > 10.0 && r.exposed_voltage_v > 50.0 && r.wetness > 0.35 {
                    r.temp_c += 260.0;
                    r.breaker_closed = false;
                    r.watts_supplied = 0.0;
                    events_buf.push(PhysEvent {
                        room: i,
                        kind: PhysEventKind::WetElectricalArc,
                        actor: None,
                    });
                    events_buf.push(PhysEvent {
                        room: i,
                        kind: PhysEventKind::BreakerTripped,
                        actor: None,
                    });
                }

                // Combustion, ignition, and O2/smoke coupling
                if !r.burning && r.temp_c >= 260.0 && r.oxygen_frac > 0.12 && r.flammable_fuel > 0.0
                {
                    r.burning = true;
                    events_buf.push(PhysEvent {
                        room: i,
                        kind: PhysEventKind::ThermalIgnition,
                        actor: None,
                    });
                }
                if r.burning {
                    let burn = (dt * 0.5).min(r.flammable_fuel);
                    r.flammable_fuel -= burn;
                    r.temp_c = (r.temp_c + dt * 45.0).min(900.0);
                    r.oxygen_frac = (r.oxygen_frac - dt * 0.025).max(0.0);
                    r.smoke_density = (r.smoke_density + dt * 0.12).min(1.0);
                    if r.oxygen_frac <= 0.10 || r.flammable_fuel <= 0.0 {
                        r.burning = false;
                        events_buf.push(PhysEvent {
                            room: i,
                            kind: PhysEventKind::FireExtinguished,
                            actor: None,
                        });
                    }
                }
                if r.is_hazardous() {
                    events_buf.push(PhysEvent {
                        room: i,
                        kind: PhysEventKind::HypoxiaWarning,
                        actor: None,
                    });
                }
            }

            // 2. Pairwise room-to-room diffusion along flat undirected edges (conserved exchange, 0 heap allocs after warmup)
            if deltas.len() < n {
                deltas.resize(n, [0.0; 4]);
            }
            let delta_s = &mut deltas[..n];
            delta_s.fill([0.0; 4]);

            for &(u_idx, v_idx, weight) in edges.iter() {
                let cond = (weight * dt * 0.25).clamp(0.0, 0.45);
                if cond <= 0.0 {
                    continue;
                }
                let (i, j) = (u_idx as usize, v_idx as usize);
                let ru = &rooms[i];
                let rv = &rooms[j];
                let ft = (rv.temp_c - ru.temp_c) * cond;
                let fo = (rv.oxygen_frac - ru.oxygen_frac) * cond;
                let fs = (rv.smoke_density - ru.smoke_density) * cond;
                let fx = (rv.toxicity - ru.toxicity) * cond;
                let du = &mut delta_s[i];
                du[0] += ft;
                du[1] += fo;
                du[2] += fs;
                du[3] += fx;
                let dv = &mut delta_s[j];
                dv[0] -= ft;
                dv[1] -= fo;
                dv[2] -= fs;
                dv[3] -= fx;
            }

            for (r, d) in rooms.iter_mut().zip(delta_s.iter()) {
                r.temp_c += d[0];
                r.oxygen_frac = (r.oxygen_frac + d[1]).clamp(0.0, 0.30);
                r.smoke_density = (r.smoke_density + d[2]).clamp(0.0, 1.0);
                r.toxicity = (r.toxicity + d[3]).clamp(0.0, 1.0);
            }

            events_buf.as_slice()
        }
    }

    // ===========================================================================
    // 2. Econ-N: End-to-End Conserved Supply Chains, Orgs, Foreclosure & Takeovers
    // ===========================================================================
    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct Organization {
        pub id: u64,
        pub name: String,
        pub owner: ActorId,
        pub treasury: i64,
        pub debt: i64,
        pub daily_rent: i64,
        pub insolvent_days: u32,
        pub foreclosed: bool,
        pub price_multiplier: f32,
        pub shares: FxHashMap<ActorId, u32>,
        pub employees: FxHashMap<ActorId, i64>,
        pub stock: HashMap<String, u32, FoldRandomState>,
    }

    /// Strictly conserved currency & goods engine across actors and organizations.
    pub struct ConservedMarketEngine {
        pub actor_cash: FxHashMap<ActorId, i64>,
        pub orgs: FxHashMap<u64, Organization>,
        pub bank_treasury: i64,
        next_org_id: u64,
    }

    impl ConservedMarketEngine {
        pub fn new(bank_treasury: i64) -> Self {
            Self {
                actor_cash: FxHashMap::default(),
                orgs: FxHashMap::default(),
                bank_treasury,
                next_org_id: 1,
            }
        }

        pub fn register_actor(&mut self, actor: ActorId, starting_cash: i64) {
            self.actor_cash.insert(actor, starting_cash.max(0));
        }

        pub fn total_money_supply(&self) -> i64 {
            let a: i64 = self.actor_cash.values().sum();
            let o: i64 = self.orgs.values().map(|org| org.treasury).sum();
            a + o + self.bank_treasury
        }

        pub fn found_org(
            &mut self,
            founder: ActorId,
            name: impl Into<String>,
            seed_capital: i64,
            daily_rent: i64,
        ) -> Result<u64, String> {
            let cash = self
                .actor_cash
                .get_mut(&founder)
                .ok_or_else(|| "unknown founder actor".to_string())?;
            if seed_capital < 0 || *cash < seed_capital {
                return Err("insufficient founder capital".to_string());
            }
            *cash -= seed_capital;
            let id = self.next_org_id;
            self.next_org_id += 1;
            let mut shares = FxHashMap::default();
            shares.insert(founder, 1_000);
            self.orgs.insert(
                id,
                Organization {
                    id,
                    name: name.into(),
                    owner: founder,
                    treasury: seed_capital,
                    debt: 0,
                    daily_rent: daily_rent.max(0),
                    insolvent_days: 0,
                    foreclosed: false,
                    price_multiplier: 1.0,
                    shares,
                    employees: FxHashMap::default(),
                    stock: HashMap::with_hasher(FoldRandomState::default()),
                },
            );
            Ok(id)
        }

        pub fn hire_employee(&mut self, org_id: u64, employee: ActorId, daily_wage: i64) -> bool {
            if let Some(org) = self.orgs.get_mut(&org_id)
                && !org.foreclosed
            {
                org.employees.insert(employee, daily_wage.max(0));
                return true;
            }
            false
        }

        /// Stage 1-3: Extract -> Refine -> Assemble conserved transformation inside an Org.
        pub fn produce_stage(
            &mut self,
            org_id: u64,
            inputs: &[(&str, u32)],
            output_item: &str,
            output_qty: u32,
        ) -> Result<(), String> {
            let org = self
                .orgs
                .get_mut(&org_id)
                .ok_or_else(|| "unknown org".to_string())?;
            if org.foreclosed {
                return Err("org is foreclosed".to_string());
            }
            for &(item, need) in inputs {
                let have = org.stock.get(item).copied().unwrap_or(0);
                if have < need {
                    return Err(format!("missing input {item}: need {need}, have {have}"));
                }
            }
            for &(item, need) in inputs {
                if let Some(slot) = org.stock.get_mut(item) {
                    *slot -= need;
                }
            }
            *org.stock.entry(output_item.to_string()).or_insert(0) += output_qty;
            Ok(())
        }

        /// Stage 4: Physical conserved cargo delivery between two organizations.
        pub fn deliver_cargo(
            &mut self,
            from_org: u64,
            to_org: u64,
            item: &str,
            qty: u32,
            payment: i64,
        ) -> Result<(), String> {
            if from_org == to_org || payment < 0 || qty == 0 {
                return Err("invalid delivery parameters".to_string());
            }
            let have_stock = self
                .orgs
                .get(&from_org)
                .and_then(|o| o.stock.get(item).copied())
                .unwrap_or(0);
            if have_stock < qty {
                return Err("source org lacks cargo stock".to_string());
            }
            let buyer_cash = self.orgs.get(&to_org).map_or(0, |o| o.treasury);
            if buyer_cash < payment {
                return Err("destination org lacks treasury funds".to_string());
            }
            if let Some(src) = self.orgs.get_mut(&from_org) {
                if let Some(slot) = src.stock.get_mut(item) {
                    *slot -= qty;
                }
                src.treasury += payment;
            }
            if let Some(dst) = self.orgs.get_mut(&to_org) {
                dst.treasury -= payment;
                *dst.stock.entry(item.to_string()).or_insert(0) += qty;
            }
            Ok(())
        }

        /// Stage 5: Retail purchase with shortage/surplus dynamic pricing (100% conserved).
        pub fn retail_buy(
            &mut self,
            buyer: ActorId,
            org_id: u64,
            item: &str,
            qty: u32,
            base_unit_price: i64,
        ) -> Result<i64, String> {
            if qty == 0 {
                return Err("purchase quantity must be positive".to_string());
            }
            let org = self
                .orgs
                .get(&org_id)
                .ok_or_else(|| "unknown org".to_string())?;
            if org.foreclosed {
                return Err("org is foreclosed".to_string());
            }
            let have = org.stock.get(item).copied().unwrap_or(0);
            if have < qty {
                return Err("out of stock".to_string());
            }
            let total = ((base_unit_price as f32 * org.price_multiplier).round() as i64).max(1)
                * qty as i64;
            let cash = self
                .actor_cash
                .get_mut(&buyer)
                .ok_or_else(|| "unknown buyer".to_string())?;
            if *cash < total {
                return Err("insufficient cash".to_string());
            }
            *cash -= total;
            let org = self
                .orgs
                .get_mut(&org_id)
                .ok_or_else(|| "unknown org".to_string())?;
            org.treasury += total;
            let rem = org
                .stock
                .get_mut(item)
                .ok_or_else(|| "out of stock".to_string())?;
            *rem -= qty;
            if *rem <= 2 {
                org.price_multiplier = (org.price_multiplier * 1.15).min(3.0);
            } else if *rem >= 10 {
                org.price_multiplier = (org.price_multiplier * 0.95).max(0.6);
            }
            Ok(total)
        }

        /// Share trade & automatic hostile takeover when any actor exceeds 500/1000 shares.
        pub fn trade_shares(
            &mut self,
            seller: ActorId,
            buyer: ActorId,
            org_id: u64,
            share_count: u32,
            total_price: i64,
        ) -> Result<bool, String> {
            if total_price < 0 || share_count == 0 {
                return Err("invalid share trade".to_string());
            }
            let buyer_cash = self.actor_cash.get(&buyer).copied().unwrap_or(0);
            if buyer_cash < total_price {
                return Err("buyer lacks cash for shares".to_string());
            }
            let seller_shares = self
                .orgs
                .get(&org_id)
                .and_then(|o| o.shares.get(&seller).copied())
                .unwrap_or(0);
            if seller_shares < share_count {
                return Err("seller lacks shares".to_string());
            }
            let Some(org) = self.orgs.get_mut(&org_id) else {
                return Err("org not found".to_string());
            };
            let Some(seller_holding) = org.shares.get_mut(&seller) else {
                return Err("seller lacks shares".to_string());
            };
            *self.actor_cash.entry(buyer).or_insert(0) -= total_price;
            *self.actor_cash.entry(seller).or_insert(0) += total_price;
            *seller_holding -= share_count;
            let buyer_total = org.shares.entry(buyer).or_insert(0);
            *buyer_total += share_count;
            let took_over = *buyer_total > 500 && org.owner != buyer;
            if took_over {
                org.owner = buyer;
            }
            Ok(took_over)
        }

        /// Daily wages, rent, insolvency counter, and foreclosure (strictly conserved).
        pub fn step_economic_day(&mut self) -> Vec<u64> {
            let mut newly_foreclosed = Vec::new();
            let org_ids: Vec<u64> = self.orgs.keys().copied().collect();
            for oid in org_ids {
                let mut wage_transfers: Vec<(ActorId, i64)> = Vec::new();
                let mut rent_paid = 0i64;
                if let Some(org) = self.orgs.get_mut(&oid) {
                    if org.foreclosed {
                        continue;
                    }
                    let mut shortfall = false;
                    for (&emp, &wage) in &org.employees {
                        if org.treasury >= wage {
                            org.treasury -= wage;
                            wage_transfers.push((emp, wage));
                        } else {
                            shortfall = true;
                        }
                    }
                    if org.treasury >= org.daily_rent {
                        org.treasury -= org.daily_rent;
                        rent_paid = org.daily_rent;
                    } else {
                        org.debt += org.daily_rent - org.treasury;
                        rent_paid = org.treasury;
                        org.treasury = 0;
                        shortfall = true;
                    }
                    if shortfall {
                        org.insolvent_days += 1;
                        if org.insolvent_days >= 3 {
                            org.foreclosed = true;
                            newly_foreclosed.push(oid);
                        }
                    } else {
                        org.insolvent_days = 0;
                    }
                }
                self.bank_treasury += rent_paid;
                for (emp, wage) in wage_transfers {
                    *self.actor_cash.entry(emp).or_insert(0) += wage;
                }
            }
            newly_foreclosed
        }
    }

    // ===========================================================================
    // 3. Law-N: Epistemic Witnesses, DVRs, 6 Sheddable Clues & Scoped Laws
    // ===========================================================================
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
    pub enum ClueKind {
        Fingerprint,
        DnaFluid,
        FiberCloth,
        FootprintTread,
        ToolMarkBatch,
        BallisticCasing,
    }

    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct ShedClue {
        pub id: u64,
        pub kind: ClueKind,
        pub perpetrator: ActorId,
        pub batch_sig: Option<String>,
        pub zone: String,
        pub day: u32,
        pub analyzed: bool,
    }

    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct DvrRecording {
        pub id: u64,
        pub zone: String,
        pub suspect: ActorId,
        pub act: String,
        pub day: u32,
        pub wiped: bool,
    }

    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct ScopedLaw {
        pub zone: String,
        pub prohibited_act: String,
        pub fine: i64,
        pub jail_days: u32,
        pub enacted_by: ActorId,
    }

    /// Evidence-carrying `(scope, action, match)` audit entry for `ScopedLaw` enforcement (`DataDriven-2`).
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct LawAuditEntry {
        pub tick: u64,
        pub scope_zone: String,
        pub action: String,
        pub matched_prohibition: String,
        pub fine: i64,
        pub jail_days: u32,
        pub evidence: String,
    }

    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct CaseFile {
        pub suspect: ActorId,
        pub act: String,
        pub zone: String,
        pub evidence_strength: u32,
        pub prosecuted: bool,
    }

    /// Strictly epistemic justice system: zero omniscient police alerts.
    #[derive(Default)]
    pub struct EpistemicLawEngine {
        pub laws: Vec<ScopedLaw>,
        pub clues: Vec<ShedClue>,
        pub dvrs: Vec<DvrRecording>,
        pub cases: Vec<CaseFile>,
        next_id: u64,
    }

    impl EpistemicLawEngine {
        pub fn enact_law(&mut self, law: ScopedLaw) {
            self.laws.push(law);
        }

        pub fn is_act_illegal(&self, zone: &str, act: &str) -> bool {
            self.laws
                .iter()
                .any(|l| (l.zone == "*" || l.zone == zone) && l.prohibited_act == act)
        }

        /// Evaluate whether `act` violates any active `ScopedLaw` in `zone`, returning
        /// an evidence-carrying `(scope, action, match)` `LawAuditEntry` (`DataDriven-2`).
        pub fn evaluate_act_audited(
            &self,
            zone: &str,
            act: &str,
            tick: u64,
        ) -> Option<LawAuditEntry> {
            let law = self
                .laws
                .iter()
                .find(|l| (l.zone == "*" || l.zone == zone) && l.prohibited_act == act)?;
            Some(LawAuditEntry {
                tick,
                scope_zone: law.zone.clone(),
                action: act.to_string(),
                matched_prohibition: law.prohibited_act.clone(),
                fine: law.fine,
                jail_days: law.jail_days,
                evidence: format!(
                    "tick={tick} scope_zone={} act={} fine={} jail_days={} enacted_by={}",
                    law.zone, act, law.fine, law.jail_days, law.enacted_by
                ),
            })
        }

        /// Record a shed clue at a crime scene (remains unknown to police until lab analysis).
        pub fn shed_clue(
            &mut self,
            kind: ClueKind,
            perpetrator: ActorId,
            batch_sig: Option<String>,
            zone: impl Into<String>,
            day: u32,
        ) -> u64 {
            self.next_id += 1;
            let id = self.next_id;
            self.clues.push(ShedClue {
                id,
                kind,
                perpetrator,
                batch_sig,
                zone: zone.into(),
                day,
                analyzed: false,
            });
            id
        }

        /// Powered DVR captures an act if `dvr_powered` and suspect is unmasked.
        pub fn record_dvr(
            &mut self,
            zone: impl Into<String>,
            suspect: ActorId,
            act: impl Into<String>,
            day: u32,
            dvr_powered: bool,
            suspect_masked: bool,
        ) -> Option<u64> {
            if !dvr_powered || suspect_masked {
                return None;
            }
            self.next_id += 1;
            let id = self.next_id;
            self.dvrs.push(DvrRecording {
                id,
                zone: zone.into(),
                suspect,
                act: act.into(),
                day,
                wiped: false,
            });
            Some(id)
        }

        /// Any actor (player or NPC criminal) can wipe an unuploaded DVR before investigators read it.
        pub fn wipe_dvr(&mut self, _actor: ActorId, dvr_id: u64) -> bool {
            if let Some(rec) = self.dvrs.iter_mut().find(|r| r.id == dvr_id && !r.wiped) {
                rec.wiped = true;
                return true;
            }
            false
        }

        /// Investigator (any `ActorId`) inspects intact DVRs & analyzes clues to build a prosecutable CaseFile.
        pub fn investigate_zone(
            &mut self,
            _investigator: ActorId,
            zone: &str,
            act: &str,
        ) -> Option<usize> {
            if !self.is_act_illegal(zone, act) {
                return None;
            }
            let mut strength_by_suspect: FxHashMap<ActorId, u32> = FxHashMap::default();
            for dvr in &self.dvrs {
                if !dvr.wiped && dvr.zone == zone && dvr.act == act {
                    *strength_by_suspect.entry(dvr.suspect).or_insert(0) += 3;
                }
            }
            for clue in &mut self.clues {
                if clue.zone == zone && !clue.analyzed {
                    clue.analyzed = true;
                    *strength_by_suspect.entry(clue.perpetrator).or_insert(0) += 2;
                }
            }
            let (&suspect, &strength) = strength_by_suspect.iter().max_by_key(|&(_, &s)| s)?;
            self.cases.push(CaseFile {
                suspect,
                act: act.to_string(),
                zone: zone.to_string(),
                evidence_strength: strength,
                prosecuted: false,
            });
            Some(self.cases.len() - 1)
        }
    }

    // ===========================================================================
    // 4. Social-N: Strict Epistemic KnowledgeLedger, Spin & Elections
    // ===========================================================================
    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct KnownFact {
        pub fact_id: u64,
        pub subject: ActorId,
        pub summary: String,
        pub credibility: f32,
        pub forced_by_symbiote: bool,
    }

    #[derive(Default)]
    pub struct EpistemicSocialEngine {
        pub knowledge: FxHashMap<ActorId, Vec<KnownFact>>,
        pub legitimacy: FxHashMap<ActorId, f32>,
    }

    impl EpistemicSocialEngine {
        pub fn record_direct_experience(&mut self, observer: ActorId, fact: KnownFact) {
            let list = self.knowledge.entry(observer).or_default();
            if !list.iter().any(|f| f.fact_id == fact.fact_id) {
                list.push(fact);
            }
        }

        pub fn knows(&self, actor: ActorId, fact_id: u64) -> bool {
            self.knowledge
                .get(&actor)
                .is_some_and(|list| list.iter().any(|f| f.fact_id == fact_id))
        }

        /// Epistemic gossip: listener learns `fact_id` ONLY if `speaker` actually knows it.
        pub fn share_gossip(
            &mut self,
            speaker: ActorId,
            listener: ActorId,
            fact_id: u64,
            credibility_decay: f32,
        ) -> bool {
            let Some(fact) = self
                .knowledge
                .get(&speaker)
                .and_then(|list| list.iter().find(|f| f.fact_id == fact_id))
                .cloned()
            else {
                return false;
            };
            let mut heard = fact;
            heard.credibility = (heard.credibility - credibility_decay.max(0.0)).clamp(0.05, 1.0);
            self.record_direct_experience(listener, heard);
            true
        }

        /// Media spin or verified expose shifts a candidate/faction's public legitimacy.
        pub fn publish_story(
            &mut self,
            _publisher: ActorId,
            target: ActorId,
            delta: f32,
            verified_evidence: bool,
        ) -> f32 {
            let mult = if verified_evidence { 1.5 } else { 0.7 };
            let entry = self.legitimacy.entry(target).or_insert(0.5);
            *entry = (*entry + delta * mult).clamp(0.0, 1.0);
            *entry
        }

        /// Run a symmetric election over any candidate list (Mayor or Alien Board Chair).
        pub fn run_election(&self, candidates: &[ActorId]) -> Option<ActorId> {
            candidates.iter().copied().max_by(|a, b| {
                let la = self.legitimacy.get(a).copied().unwrap_or(0.5);
                let lb = self.legitimacy.get(b).copied().unwrap_or(0.5);
                la.total_cmp(&lb)
            })
        }
    }

    // ===========================================================================
    // 5. Bio-N: Accounted Food Web, Crop Provenance & Cross-Species Pharmacology
    // ===========================================================================
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
    pub enum SpeciesKind {
        Human,
        Canine,
        Feline,
        AlienGrey,
        AlienSymbiote,
    }

    #[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
    pub struct ChemVector {
        pub caffeine: f32,
        pub capsaicin: f32,
        pub ethanol: f32,
        pub nutrients: f32,
        pub heavy_metal: f32,
    }

    #[derive(Clone, Copy, Debug, Serialize, Deserialize)]
    pub struct BioResponse {
        pub energy_delta: f32,
        pub health_delta: f32,
        pub toxic_shock: bool,
    }

    /// Data-driven cross-species chemical multiplier profile loaded from `content/biochemistry.yaml` (`DataDriven-1`).
    #[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
    pub struct SpeciesChemProfile {
        pub species: SpeciesKind,
        #[serde(default)]
        pub caffeine_energy: f32,
        #[serde(default)]
        pub capsaicin_energy: f32,
        #[serde(default)]
        pub ethanol_energy: f32,
        #[serde(default)]
        pub nutrients_energy: f32,
        #[serde(default)]
        pub heavy_metal_energy: f32,
        #[serde(default)]
        pub tox_energy_penalty: f32,
        #[serde(default)]
        pub nutrients_health: f32,
        #[serde(default)]
        pub heavy_metal_health: f32,
        #[serde(default)]
        pub caffeine_tox: f32,
        #[serde(default)]
        pub ethanol_tox: f32,
        #[serde(default)]
        pub heavy_metal_tox: f32,
        pub toxic_shock_threshold: f32,
    }

    impl SpeciesChemProfile {
        pub fn evaluate(&self, chem: ChemVector) -> BioResponse {
            let tox = chem.caffeine * self.caffeine_tox
                + chem.ethanol * self.ethanol_tox
                + chem.heavy_metal * self.heavy_metal_tox;
            BioResponse {
                energy_delta: chem.caffeine * self.caffeine_energy
                    + chem.capsaicin * self.capsaicin_energy
                    + chem.ethanol * self.ethanol_energy
                    + chem.nutrients * self.nutrients_energy
                    + chem.heavy_metal * self.heavy_metal_energy
                    - tox * self.tox_energy_penalty,
                health_delta: chem.nutrients * self.nutrients_health
                    + chem.heavy_metal * self.heavy_metal_health
                    - tox,
                toxic_shock: tox >= self.toxic_shock_threshold,
            }
        }

        pub fn default_for(species: SpeciesKind) -> Self {
            match species {
                SpeciesKind::Human => Self {
                    species,
                    caffeine_energy: 0.35,
                    capsaicin_energy: 0.0,
                    ethanol_energy: -0.15,
                    nutrients_energy: 0.25,
                    heavy_metal_energy: 0.0,
                    tox_energy_penalty: 0.0,
                    nutrients_health: 10.0,
                    heavy_metal_health: 0.0,
                    caffeine_tox: 0.0,
                    ethanol_tox: 0.0,
                    heavy_metal_tox: 40.0,
                    toxic_shock_threshold: 20.0,
                },
                SpeciesKind::Canine | SpeciesKind::Feline => Self {
                    species,
                    caffeine_energy: 0.0,
                    capsaicin_energy: 0.0,
                    ethanol_energy: 0.0,
                    nutrients_energy: 0.30,
                    heavy_metal_energy: 0.0,
                    tox_energy_penalty: 0.01,
                    nutrients_health: 12.0,
                    heavy_metal_health: 0.0,
                    caffeine_tox: 35.0,
                    ethanol_tox: 30.0,
                    heavy_metal_tox: 45.0,
                    toxic_shock_threshold: 15.0,
                },
                SpeciesKind::AlienGrey => Self {
                    species,
                    caffeine_energy: -0.80,
                    capsaicin_energy: 0.45,
                    ethanol_energy: 0.0,
                    nutrients_energy: 0.20,
                    heavy_metal_energy: 0.0,
                    tox_energy_penalty: 0.0,
                    nutrients_health: 8.0,
                    heavy_metal_health: 0.0,
                    caffeine_tox: 65.0,
                    ethanol_tox: 0.0,
                    heavy_metal_tox: 20.0,
                    toxic_shock_threshold: 25.0,
                },
                SpeciesKind::AlienSymbiote => Self {
                    species,
                    caffeine_energy: 0.0,
                    capsaicin_energy: 0.0,
                    ethanol_energy: 0.0,
                    nutrients_energy: 0.30,
                    heavy_metal_energy: 0.40,
                    tox_energy_penalty: 0.0,
                    nutrients_health: 0.0,
                    heavy_metal_health: 5.0,
                    caffeine_tox: 0.0,
                    ethanol_tox: 50.0,
                    heavy_metal_tox: 0.0,
                    toxic_shock_threshold: 20.0,
                },
            }
        }
    }

    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct BiochemistryDef {
        pub profiles: Vec<SpeciesChemProfile>,
    }

    /// O(1) lookup table for data-driven cross-species biochemistry (`DataDriven-1`).
    #[derive(Clone, Debug)]
    pub struct BiochemistryTable {
        by_species: FxHashMap<SpeciesKind, SpeciesChemProfile>,
    }

    impl Default for BiochemistryTable {
        fn default() -> Self {
            let mut by_species = FxHashMap::default();
            for sp in [
                SpeciesKind::Human,
                SpeciesKind::Canine,
                SpeciesKind::Feline,
                SpeciesKind::AlienGrey,
                SpeciesKind::AlienSymbiote,
            ] {
                by_species.insert(sp, SpeciesChemProfile::default_for(sp));
            }
            Self { by_species }
        }
    }

    impl BiochemistryTable {
        pub fn from_def(def: &BiochemistryDef) -> Self {
            let mut table = Self::default();
            for &p in &def.profiles {
                table.by_species.insert(p.species, p);
            }
            table
        }

        pub fn profile(&self, species: SpeciesKind) -> SpeciesChemProfile {
            self.by_species
                .get(&species)
                .copied()
                .unwrap_or_else(|| SpeciesChemProfile::default_for(species))
        }

        pub fn len(&self) -> usize {
            self.by_species.len()
        }

        pub fn is_empty(&self) -> bool {
            self.by_species.is_empty()
        }
    }

    /// Data-driven cross-species pharmacology (`SpeciesKind x ChemVector`, `DataDriven-1`).
    pub fn evaluate_biochemistry_with(
        table: &BiochemistryTable,
        species: SpeciesKind,
        chem: ChemVector,
    ) -> BioResponse {
        table.profile(species).evaluate(chem)
    }

    /// Cross-species pharmacology (`SpeciesKind x ChemVector`): identical chemistry produces
    /// radically different biology across humans, pets, and alien species.
    pub fn evaluate_biochemistry(species: SpeciesKind, chem: ChemVector) -> BioResponse {
        SpeciesChemProfile::default_for(species).evaluate(chem)
    }

    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct CropBatch {
        pub origin_zone: String,
        pub purity: f32,
        pub potency: f32,
        pub units: u32,
    }

    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct FoodWebState {
        pub forage_biomass: f32,
        pub herbivores: u32,
        pub predators: u32,
        pub domesticated_sheltered: u32,
        pub soil_fertility: f32,
        pub soil_moisture: f32,
    }

    impl Default for FoodWebState {
        fn default() -> Self {
            Self {
                forage_biomass: 500.0,
                herbivores: 40,
                predators: 6,
                domesticated_sheltered: 12,
                soil_fertility: 0.75,
                soil_moisture: 0.60,
            }
        }
    }

    impl FoodWebState {
        /// Advance trophic biomass transfer and storm effects conservatively.
        pub fn step_day(&mut self, storm_intensity: f32) {
            let regrow = 40.0 * self.soil_fertility * (0.5 + self.soil_moisture);
            self.forage_biomass = (self.forage_biomass + regrow).min(1_000.0);
            let herb_need = self.herbivores as f32 * 2.0;
            if self.forage_biomass >= herb_need {
                self.forage_biomass -= herb_need;
                if self.forage_biomass > 300.0 {
                    self.herbivores += 2;
                }
            } else {
                self.forage_biomass = 0.0;
                self.herbivores = self.herbivores.saturating_sub(3);
            }
            let pred_kills = (self.predators / 2).min(self.herbivores);
            self.herbivores -= pred_kills;
            if pred_kills == 0 && self.predators > 1 {
                self.predators -= 1;
            }
            if storm_intensity > 0.2 {
                self.soil_moisture = (self.soil_moisture + storm_intensity * 0.25).min(1.0);
                self.soil_fertility = (self.soil_fertility + storm_intensity * 0.05).min(1.0);
            }
        }

        /// Harvest a provenance-stamped crop batch for any `ActorId` (player or NPC farmer).
        pub fn harvest_crop(&mut self, _harvester: ActorId, zone: &str) -> CropBatch {
            let units = ((self.soil_fertility * self.soil_moisture * 20.0).round() as u32).max(1);
            let purity = (0.5 + self.soil_fertility * 0.5).clamp(0.1, 1.0);
            let potency = (0.4 + self.soil_moisture * 0.6).clamp(0.1, 1.0);
            self.soil_fertility = (self.soil_fertility - 0.04).max(0.15);
            CropBatch {
                origin_zone: zone.to_string(),
                purity,
                potency,
                units,
            }
        }
    }
}

pub mod advanced {

    use std::collections::{HashMap, VecDeque};

    use foldhash::fast::RandomState as FoldRandomState;
    use petgraph::graph::{DiGraph, NodeIndex};
    use rustc_hash::FxHashMap;
    use serde::{Deserialize, Serialize};

    use super::sim::ActorId;

    // ===========================================================================
    // 1. Transit-N: Multi-Modal Conserved Transit, Cargo Hauling & Convoy Raids
    // ===========================================================================
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
    pub enum VehicleMode {
        Bike,
        CargoBike,
        Car,
        GridTram,
        RegionalTrain,
        Rowboat,
    }

    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct TransitVehicle {
        pub id: u64,
        pub mode: VehicleMode,
        pub owner: Option<ActorId>,
        pub driver: Option<ActorId>,
        pub fuel_liters: f32,
        pub fuel_per_km: f32,
        pub requires_grid_power: bool,
        pub cargo_capacity: u32,
        pub cargo: HashMap<String, u32, FoldRandomState>,
        pub odometer_km: f32,
        pub stalled: bool,
        pub scrapped: bool,
    }

    impl TransitVehicle {
        pub fn new(id: u64, mode: VehicleMode, owner: Option<ActorId>) -> Self {
            let (fuel_liters, fuel_per_km, requires_grid_power, cargo_capacity) = match mode {
                VehicleMode::Bike => (0.0, 0.0, false, 4),
                VehicleMode::CargoBike => (0.0, 0.0, false, 20),
                VehicleMode::Car => (40.0, 0.08, false, 35),
                VehicleMode::GridTram => (0.0, 0.0, true, 60),
                VehicleMode::RegionalTrain => (200.0, 0.5, false, 400),
                VehicleMode::Rowboat => (0.0, 0.0, false, 24),
            };
            Self {
                id,
                mode,
                owner,
                driver: None,
                fuel_liters,
                fuel_per_km,
                requires_grid_power,
                cargo_capacity,
                cargo: HashMap::with_hasher(FoldRandomState::default()),
                odometer_km: 0.0,
                stalled: false,
                scrapped: false,
            }
        }

        pub fn cargo_used(&self) -> u32 {
            self.cargo.values().sum()
        }
    }

    #[derive(Default)]
    pub struct TransitEngine {
        pub vehicles: FxHashMap<u64, TransitVehicle>,
        next_id: u64,
    }

    impl TransitEngine {
        pub fn spawn_vehicle(&mut self, mode: VehicleMode, owner: Option<ActorId>) -> u64 {
            self.next_id += 1;
            let id = self.next_id;
            self.vehicles
                .insert(id, TransitVehicle::new(id, mode, owner));
            id
        }

        pub fn board_vehicle(&mut self, actor: ActorId, vehicle_id: u64) -> bool {
            if let Some(v) = self.vehicles.get_mut(&vehicle_id)
                && !v.scrapped
            {
                v.driver = Some(actor);
                return true;
            }
            false
        }

        pub fn load_cargo(
            &mut self,
            _actor: ActorId,
            vehicle_id: u64,
            item: &str,
            qty: u32,
        ) -> Result<(), String> {
            let v = self
                .vehicles
                .get_mut(&vehicle_id)
                .ok_or_else(|| "unknown vehicle".to_string())?;
            if v.scrapped {
                return Err("vehicle is scrapped".to_string());
            }
            if v.cargo_used() + qty > v.cargo_capacity {
                return Err("cargo capacity exceeded".to_string());
            }
            *v.cargo.entry(item.to_string()).or_insert(0) += qty;
            Ok(())
        }

        /// Move vehicle by `km`, consuming real fuel or requiring live municipal grid power.
        pub fn drive_distance(
            &mut self,
            vehicle_id: u64,
            km: f32,
            grid_powered: bool,
        ) -> Result<f32, String> {
            let v = self
                .vehicles
                .get_mut(&vehicle_id)
                .ok_or_else(|| "unknown vehicle".to_string())?;
            if v.scrapped {
                return Err("vehicle is scrapped".to_string());
            }
            if v.requires_grid_power && !grid_powered {
                v.stalled = true;
                return Err("grid power offline: tram stalled".to_string());
            }
            let dist = km.max(0.0);
            if v.fuel_per_km > 0.0 {
                let need = dist * v.fuel_per_km;
                if v.fuel_liters < need {
                    let traveled = v.fuel_liters / v.fuel_per_km;
                    v.odometer_km += traveled;
                    v.fuel_liters = 0.0;
                    v.stalled = true;
                    return Err("out of fuel: vehicle stalled".to_string());
                }
                v.fuel_liters -= need;
            }
            v.stalled = false;
            v.odometer_km += dist;
            Ok(dist)
        }

        /// Any actor (player or NPC raider) can intercept a convoy and seize its physical cargo.
        pub fn intercept_convoy(
            &mut self,
            _raider: ActorId,
            vehicle_id: u64,
        ) -> Result<HashMap<String, u32, FoldRandomState>, String> {
            let v = self
                .vehicles
                .get_mut(&vehicle_id)
                .ok_or_else(|| "unknown vehicle".to_string())?;
            if v.scrapped {
                return Err("vehicle already scrapped".to_string());
            }
            let seized = std::mem::replace(
                &mut v.cargo,
                HashMap::with_hasher(FoldRandomState::default()),
            );
            v.stalled = true;
            Ok(seized)
        }

        /// Chop-shop dismantle: destroys vehicle and returns conserved scrap parts.
        pub fn chop_vehicle(&mut self, _actor: ActorId, vehicle_id: u64) -> Result<u32, String> {
            let v = self
                .vehicles
                .get_mut(&vehicle_id)
                .ok_or_else(|| "unknown vehicle".to_string())?;
            if v.scrapped {
                return Err("already scrapped".to_string());
            }
            v.scrapped = true;
            v.driver = None;
            let scrap = match v.mode {
                VehicleMode::Bike => 4,
                VehicleMode::CargoBike | VehicleMode::Rowboat => 8,
                VehicleMode::Car => 24,
                VehicleMode::GridTram => 45,
                VehicleMode::RegionalTrain => 120,
            };
            Ok(scrap)
        }
    }

    // ===========================================================================
    // 2. Arch-N: Load-Bearing Structural Graph, Breaching, Collapse & Conduits
    // ===========================================================================
    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct StructuralPiece {
        pub label: String,
        pub floor_level: u8,
        pub is_foundation: bool,
        pub hp: f32,
        pub max_hp: f32,
        pub has_conduit: bool,
        pub has_vent: bool,
        pub intact: bool,
    }

    impl StructuralPiece {
        pub fn new(
            label: impl Into<String>,
            floor_level: u8,
            is_foundation: bool,
            max_hp: f32,
            has_conduit: bool,
            has_vent: bool,
        ) -> Self {
            Self {
                label: label.into(),
                floor_level,
                is_foundation,
                hp: max_hp,
                max_hp,
                has_conduit,
                has_vent,
                intact: true,
            }
        }
    }

    /// Directed support & utility graph for multi-story buildings and bunkers.
    /// Edge `a -> b` means piece `a` physically supports piece `b` (and shares conduit/vent adjacency).
    #[derive(Default)]
    pub struct StructuralGraph {
        graph: DiGraph<StructuralPiece, ()>,
    }

    impl StructuralGraph {
        pub fn add_piece(&mut self, piece: StructuralPiece) -> NodeIndex {
            self.graph.add_node(piece)
        }

        pub fn add_support(&mut self, support: NodeIndex, supported: NodeIndex) {
            self.graph.update_edge(support, supported, ());
        }

        pub fn piece(&self, idx: NodeIndex) -> Option<&StructuralPiece> {
            self.graph.node_weight(idx)
        }

        /// Apply breach damage from any `ActorId`. Destroying a load-bearing piece cascades
        /// collapse to every upper piece that loses all paths to an intact foundation.
        pub fn apply_breach_damage(
            &mut self,
            _actor: ActorId,
            target: NodeIndex,
            damage: f32,
        ) -> Vec<NodeIndex> {
            let mut collapsed = Vec::new();
            if let Some(p) = self.graph.node_weight_mut(target) {
                if !p.intact {
                    return collapsed;
                }
                p.hp = (p.hp - damage.max(0.0)).max(0.0);
                if p.hp <= 0.0 {
                    p.intact = false;
                    collapsed.push(target);
                } else {
                    return collapsed;
                }
            } else {
                return collapsed;
            }

            // BFS from all intact foundations to find every piece still structurally supported
            let n = self.graph.node_count();
            let mut supported = fixedbitset::FixedBitSet::with_capacity(n);
            let mut queue = VecDeque::new();
            for i in 0..n {
                let idx = NodeIndex::new(i);
                let p = &self.graph[idx];
                if p.intact && p.is_foundation {
                    supported.insert(i);
                    queue.push_back(idx);
                }
            }
            while let Some(u) = queue.pop_front() {
                for nb in self.graph.neighbors(u) {
                    let j = nb.index();
                    if !supported.contains(j) && self.graph[nb].intact {
                        supported.insert(j);
                        queue.push_back(nb);
                    }
                }
            }

            for i in 0..n {
                let idx = NodeIndex::new(i);
                if self.graph[idx].intact && !supported.contains(i) {
                    self.graph[idx].intact = false;
                    self.graph[idx].hp = 0.0;
                    collapsed.push(idx);
                }
            }
            collapsed
        }

        pub fn repair_piece(
            &mut self,
            _actor: ActorId,
            target: NodeIndex,
            scrap_used: u32,
        ) -> bool {
            if scrap_used == 0 {
                return false;
            }
            if let Some(p) = self.graph.node_weight_mut(target) {
                p.intact = true;
                p.hp = (p.hp + scrap_used as f32 * 50.0).min(p.max_hp);
                return true;
            }
            false
        }

        /// Check whether an intact conduit or ventilation path exists between `start` and `goal`.
        pub fn has_utility_path(
            &self,
            start: NodeIndex,
            goal: NodeIndex,
            conduit_not_vent: bool,
        ) -> bool {
            let n = self.graph.node_count();
            if start.index() >= n || goal.index() >= n {
                return false;
            }
            let check = |p: &StructuralPiece| {
                p.intact
                    && if conduit_not_vent {
                        p.has_conduit
                    } else {
                        p.has_vent
                    }
            };
            if !check(&self.graph[start]) || !check(&self.graph[goal]) {
                return false;
            }
            let mut visited = fixedbitset::FixedBitSet::with_capacity(n);
            let mut queue = VecDeque::new();
            visited.insert(start.index());
            queue.push_back(start);
            while let Some(u) = queue.pop_front() {
                if u == goal {
                    return true;
                }
                for nb in self.graph.neighbors_undirected(u) {
                    let j = nb.index();
                    if !visited.contains(j) && check(&self.graph[nb]) {
                        visited.insert(j);
                        queue.push_back(nb);
                    }
                }
            }
            false
        }
    }

    // ===========================================================================
    // 3. Audio-N: MatterProps Foley, Acoustic Occlusion & Live World-State Radio
    // ===========================================================================
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum SurfaceMaterial {
        Cobblestone,
        WoodFloor,
        MetalGrate,
        Glass,
        GrassDirt,
        WaterPuddle,
    }

    impl SurfaceMaterial {
        /// Zero-hash compile-time match jump table mapping surface/material tags (`Perf-44`).
        #[inline]
        pub fn from_name(name: &str) -> Self {
            match name {
                "glass" | "window" | "pane" => Self::Glass,
                "metal" | "steel" | "grate" | "iron" | "alloy" => Self::MetalGrate,
                "wood" | "plank" | "floor" | "porch" => Self::WoodFloor,
                "water" | "puddle" | "rain" | "sewer" => Self::WaterPuddle,
                "grass" | "dirt" | "soil" | "mud" | "earth" => Self::GrassDirt,
                _ => Self::Cobblestone,
            }
        }
    }

    #[derive(Clone, Copy, Debug, Serialize, Deserialize)]
    pub struct AcousticSignal {
        pub raw_db: f32,
        pub attenuated_db: f32,
        pub audible: bool,
        pub material: SurfaceMaterial,
    }

    const _: () = assert!(std::mem::size_of::<crate::drug_economy::ChemVector>() <= 20);
    const _: () = assert!(std::mem::size_of::<super::sim::RoomAtmos>() <= 80);
    const _: () = assert!(std::mem::size_of::<AcousticSignal>() <= 16);

    /// Shared Player & NPC acoustic propagation model: distance falloff + wall/door occlusion.
    pub fn compute_occluded_sound(
        material: SurfaceMaterial,
        base_db: f32,
        distance_m: f32,
        closed_doors: u32,
        solid_walls: u32,
        hearing_threshold_db: f32,
    ) -> AcousticSignal {
        let mat_boost = match material {
            SurfaceMaterial::Glass => 12.0,
            SurfaceMaterial::MetalGrate => 6.0,
            SurfaceMaterial::Cobblestone => 2.0,
            SurfaceMaterial::WoodFloor => 0.0,
            SurfaceMaterial::WaterPuddle => -1.0,
            SurfaceMaterial::GrassDirt => -6.0,
        };
        let raw_db = (base_db + mat_boost).max(0.0);
        let dist_loss = 20.0 * distance_m.max(1.0).log10();
        let occlusion_loss = (closed_doors as f32 * 10.0) + (solid_walls as f32 * 18.0);
        let attenuated_db = (raw_db - dist_loss - occlusion_loss).max(0.0);
        AcousticSignal {
            raw_db,
            attenuated_db,
            audible: attenuated_db >= hearing_threshold_db,
            material,
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum RadioMood {
        GoldenPlaza,
        QuietMorning,
        StormWarning,
        HighTension,
        BlackoutStatic,
    }

    /// Data-driven thresholds for `WorldContext -> LB1..LB7` radio mood selection (`DataDriven-1`).
    #[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
    pub struct RadioMoodConfig {
        pub combat_tension_min: f32,
        pub storm_intensity_min: f32,
        pub morning_start_hour: u8,
        pub morning_end_hour: u8,
    }

    impl Default for RadioMoodConfig {
        fn default() -> Self {
            Self {
                combat_tension_min: 0.65,
                storm_intensity_min: 0.45,
                morning_start_hour: 6,
                morning_end_hour: 11,
            }
        }
    }

    /// Data-driven `WorldContext -> LB1..LB7` music mood selector (`DataDriven-1`).
    pub fn select_radio_mood_with(
        cfg: &RadioMoodConfig,
        hour: u8,
        storm_intensity: f32,
        combat_tension: f32,
        grid_down: bool,
    ) -> RadioMood {
        if grid_down {
            RadioMood::BlackoutStatic
        } else if combat_tension >= cfg.combat_tension_min {
            RadioMood::HighTension
        } else if storm_intensity >= cfg.storm_intensity_min {
            RadioMood::StormWarning
        } else if hour >= cfg.morning_start_hour && hour <= cfg.morning_end_hour {
            RadioMood::QuietMorning
        } else {
            RadioMood::GoldenPlaza
        }
    }

    /// Deterministic `WorldContext -> LB1..LB7` music mood selector.
    pub fn select_radio_mood(
        hour: u8,
        storm_intensity: f32,
        combat_tension: f32,
        grid_down: bool,
    ) -> RadioMood {
        select_radio_mood_with(
            &RadioMoodConfig::default(),
            hour,
            storm_intensity,
            combat_tension,
            grid_down,
        )
    }

    // ===========================================================================
    // 4. Culture-N: Generative Dialects, Festivals & Deterministic Replay Hash
    // ===========================================================================
    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct SlangTerm {
        pub term: String,
        pub meaning: String,
        pub origin_zone: String,
        pub speakers: Vec<ActorId>,
    }

    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct FestivalResult {
        pub name: String,
        pub participants: usize,
        pub community_gain: f32,
        pub pleasure_gain: f32,
    }

    #[derive(Default)]
    pub struct CultureEngine {
        pub slang: Vec<SlangTerm>,
        pub actor_community: FxHashMap<ActorId, f32>,
        pub actor_pleasure: FxHashMap<ActorId, f32>,
    }

    impl CultureEngine {
        pub fn coin_slang(
            &mut self,
            origin_actor: ActorId,
            term: impl Into<String>,
            meaning: impl Into<String>,
            zone: impl Into<String>,
        ) -> usize {
            self.slang.push(SlangTerm {
                term: term.into(),
                meaning: meaning.into(),
                origin_zone: zone.into(),
                speakers: vec![origin_actor],
            });
            self.slang.len() - 1
        }

        pub fn spread_slang(
            &mut self,
            speaker: ActorId,
            listener: ActorId,
            term_idx: usize,
        ) -> bool {
            if let Some(entry) = self.slang.get_mut(term_idx)
                && entry.speakers.contains(&speaker)
            {
                if !entry.speakers.contains(&listener) {
                    entry.speakers.push(listener);
                }
                return true;
            }
            false
        }

        pub fn trigger_festival(
            &mut self,
            name: impl Into<String>,
            attendees: &[ActorId],
        ) -> FestivalResult {
            let community_gain = 0.15;
            let pleasure_gain = 0.18;
            for &aid in attendees {
                let c = self.actor_community.entry(aid).or_insert(0.5);
                *c = (*c + community_gain).min(1.0);
                let p = self.actor_pleasure.entry(aid).or_insert(0.5);
                *p = (*p + pleasure_gain).min(1.0);
            }
            FestivalResult {
                name: name.into(),
                participants: attendees.len(),
                community_gain,
                pleasure_gain,
            }
        }

        /// Deterministic FNV-1a state hash for engine-agnostic multiplayer/replay verification.
        pub fn deterministic_state_hash(&self) -> u64 {
            let mut h = 0xcbf2_9ce4_8422_2325u64;
            for s in &self.slang {
                for &b in s.term.as_bytes() {
                    h ^= u64::from(b);
                    h = h.wrapping_mul(0x0000_0100_0000_01b3);
                }
                h ^= s.speakers.len() as u64;
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
            h
        }
    }

    // ===========================================================================
    // 5. Craft-N 4: Prototype -> Blueprint -> Patent -> Org Factory -> Piracy Audit
    // ===========================================================================
    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct Blueprint {
        pub id: u64,
        pub name: String,
        pub inventor: ActorId,
        pub required_scrap: u32,
        pub quality_score: f32,
    }

    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct PatentRecord {
        pub blueprint_id: u64,
        pub holder: ActorId,
        pub royalty_per_unit: i64,
        pub total_royalties_earned: i64,
    }

    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct ProducedUnit {
        pub blueprint_id: u64,
        pub maker_org: u64,
        pub batch_sig: String,
        pub licensed: bool,
        pub quality_score: f32,
    }

    #[derive(Default)]
    pub struct PatentAndFactoryEngine {
        pub blueprints: FxHashMap<u64, Blueprint>,
        pub patents: FxHashMap<u64, PatentRecord>,
        pub org_scrap_stock: FxHashMap<u64, u32>,
        pub brand_reputation: FxHashMap<u64, f32>,
        next_bp_id: u64,
        next_batch_seq: u64,
    }

    impl PatentAndFactoryEngine {
        pub fn register_blueprint(
            &mut self,
            inventor: ActorId,
            name: impl Into<String>,
            required_scrap: u32,
            quality_score: f32,
        ) -> u64 {
            self.next_bp_id += 1;
            let id = self.next_bp_id;
            self.blueprints.insert(
                id,
                Blueprint {
                    id,
                    name: name.into(),
                    inventor,
                    required_scrap: required_scrap.max(1),
                    quality_score: quality_score.clamp(0.1, 1.0),
                },
            );
            id
        }

        pub fn file_patent(
            &mut self,
            holder: ActorId,
            blueprint_id: u64,
            royalty_per_unit: i64,
        ) -> bool {
            if !self.blueprints.contains_key(&blueprint_id)
                || self.patents.contains_key(&blueprint_id)
            {
                return false;
            }
            self.patents.insert(
                blueprint_id,
                PatentRecord {
                    blueprint_id,
                    holder,
                    royalty_per_unit: royalty_per_unit.max(0),
                    total_royalties_earned: 0,
                },
            );
            true
        }

        /// Org mass-production consuming real delivered scrap, paying royalties, and stamping
        /// every unit with Maker's Mark & traceable forensics `batch_sig`.
        pub fn produce_factory_batch(
            &mut self,
            org_id: u64,
            blueprint_id: u64,
            qty: u32,
            licensed: bool,
        ) -> Result<Vec<ProducedUnit>, String> {
            let bp = self
                .blueprints
                .get(&blueprint_id)
                .ok_or_else(|| "unknown blueprint".to_string())?
                .clone();
            let need_scrap = bp.required_scrap.saturating_mul(qty);
            let stock = self.org_scrap_stock.entry(org_id).or_insert(0);
            if *stock < need_scrap {
                return Err(format!(
                    "insufficient org scrap: need {need_scrap}, have {}",
                    *stock
                ));
            }
            *stock -= need_scrap;
            self.next_batch_seq += 1;
            let batch_sig = format!("ORG{org_id}-BP{blueprint_id}-B{:04}", self.next_batch_seq);

            if licensed && let Some(pat) = self.patents.get_mut(&blueprint_id) {
                pat.total_royalties_earned += pat.royalty_per_unit * qty as i64;
            }
            let rep = self.brand_reputation.entry(org_id).or_insert(0.5);
            *rep = (*rep + bp.quality_score * 0.05).min(1.0);

            Ok((0..qty)
                .map(|_| ProducedUnit {
                    blueprint_id,
                    maker_org: org_id,
                    batch_sig: batch_sig.clone(),
                    licensed,
                    quality_score: bp.quality_score,
                })
                .collect())
        }

        /// Forensics piracy check: returns `Some(patent_holder)` if `unit` infringes an active patent.
        pub fn audit_piracy_forensics(&self, unit: &ProducedUnit) -> Option<ActorId> {
            if unit.licensed {
                return None;
            }
            self.patents.get(&unit.blueprint_id).map(|p| p.holder)
        }
    }

    // ===========================================================================
    // 6. Meta-N: Symmetric Faction Succession, Wall Breach & Scarred Lineages
    // ===========================================================================
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum FactionKind {
        PlayerHuman,
        RivalHumanBunker,
        AlienBroadcast,
    }

    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct FactionMetaState {
        pub id: u64,
        pub kind: FactionKind,
        pub active_lead: Option<ActorId>,
        pub living_members: Vec<ActorId>,
        pub show_awareness: f32,
        pub perimeter_wall_breached: bool,
        pub alien_deterrence_level: u32,
        pub extinct: bool,
    }

    #[derive(Default)]
    pub struct MetaSymmetryEngine {
        pub factions: FxHashMap<u64, FactionMetaState>,
        pub actor_scars: FxHashMap<ActorId, Vec<String>>,
    }

    impl MetaSymmetryEngine {
        pub fn register_faction(&mut self, id: u64, kind: FactionKind, members: Vec<ActorId>) {
            let active_lead = members.first().copied();
            let extinct = members.is_empty();
            self.factions.insert(
                id,
                FactionMetaState {
                    id,
                    kind,
                    active_lead,
                    living_members: members,
                    show_awareness: 0.0,
                    perimeter_wall_breached: false,
                    alien_deterrence_level: 0,
                    extinct,
                },
            );
        }

        /// Permadeath & succession applied identically to player, rival bunkers, and alien factions.
        pub fn record_death_and_succeed(
            &mut self,
            faction_id: u64,
            dead_actor: ActorId,
        ) -> Option<ActorId> {
            let f = self.factions.get_mut(&faction_id)?;
            f.living_members.retain(|&m| m != dead_actor);
            if f.active_lead == Some(dead_actor) {
                f.active_lead = f.living_members.first().copied();
            }
            if f.living_members.is_empty() {
                f.extinct = true;
                f.active_lead = None;
            }
            f.active_lead
        }

        /// Any human faction (player OR rival bunker) can uncover the show and breach the literal perimeter wall.
        pub fn breach_perimeter_wall(&mut self, faction_id: u64) -> bool {
            let Some(f) = self.factions.get_mut(&faction_id) else {
                return false;
            };
            if f.extinct {
                return false;
            }
            f.show_awareness = 1.0;
            f.perimeter_wall_breached = true;
            // Escalate alien deterrence across all alien factions symmetrically
            for other in self.factions.values_mut() {
                if other.kind == FactionKind::AlienBroadcast && !other.extinct {
                    other.alien_deterrence_level += 1;
                }
            }
            true
        }

        pub fn evolve_scarred_lineage(&mut self, actor: ActorId, scar: impl Into<String>) {
            self.actor_scars.entry(actor).or_default().push(scar.into());
        }
    }
}
