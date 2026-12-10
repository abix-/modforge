//! Unified N-th Degree Simulation Kernels (`Phys-N`, `Econ-N`, `Law-N`, `Social-N`, `Bio-N`).
//!
//! 100% engine-agnostic pure Rust built on the benchmarked `modforge::ram_index` winners
//! (`FxHashMap`, `foldhash`, `petgraph::DiGraph`). Every single public verb accepts `ActorId`
//! symmetrically with zero `is_player` privilege checks (`Parity-N`).

use std::collections::HashMap;

use foldhash::fast::RandomState as FoldRandomState;
use petgraph::graph::{DiGraph, NodeIndex};
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};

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
    ExtinguishWithWater { liters: f32 },
    RepairBreakerWithScrap { scrap: u32 },
    CutBreaker,
    SetVentConductance { neighbor: NodeIndex, conductance: f32 },
    WireBackupGenerator { watts: f32, fuel_liters: f32 },
}

/// Directed/undirected room-to-room atmospheric & utility conduction network.
pub struct RoomAtmosNetwork {
    graph: DiGraph<RoomAtmos, f32>,
    pub grid_supply_watts: f32,
    pub water_tower_liters: f32,
}

impl RoomAtmosNetwork {
    pub fn new(grid_supply_watts: f32, water_tower_liters: f32) -> Self {
        Self {
            graph: DiGraph::new(),
            grid_supply_watts,
            water_tower_liters,
        }
    }

    pub fn add_room(&mut self, room: RoomAtmos) -> NodeIndex {
        self.graph.add_node(room)
    }

    /// Connect two rooms via a door/window/vent with `conductance` in `0.0..=1.0`.
    pub fn connect_rooms(&mut self, a: NodeIndex, b: NodeIndex, conductance: f32) {
        let c = conductance.clamp(0.0, 1.0);
        self.graph.update_edge(a, b, c);
        self.graph.update_edge(b, a, c);
    }

    pub fn room(&self, idx: NodeIndex) -> Option<&RoomAtmos> {
        self.graph.node_weight(idx)
    }

    pub fn room_mut(&mut self, idx: NodeIndex) -> Option<&mut RoomAtmos> {
        self.graph.node_weight_mut(idx)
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
                    .graph
                    .node_weight_mut(room_idx)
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
                    .graph
                    .node_weight_mut(room_idx)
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
                    .graph
                    .node_weight_mut(room_idx)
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
                    .graph
                    .node_weight_mut(room_idx)
                    .ok_or_else(|| "invalid room".to_string())?;
                room.backup_watts += watts.max(0.0);
                room.fuel_liters += fuel_liters.max(0.0);
                Ok(None)
            }
        }
    }

    /// Step room-to-room heat/O2/smoke/toxicity conduction, wet electrical arcs,
    /// combustion O2 drain, and conserved electrical load allocation.
    pub fn step_conduction(&mut self, dt_secs: f32) -> Vec<PhysEvent> {
        let dt = dt_secs.clamp(0.0, 5.0);
        let n = self.graph.node_count();
        let mut events = Vec::new();

        // 1. Conserved electrical supply distribution (main grid + local fueled backups)
        let mut remaining_grid = self.grid_supply_watts.max(0.0);
        for i in 0..n {
            let idx = NodeIndex::new(i);
            let r = &mut self.graph[idx];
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
                events.push(PhysEvent {
                    room: i,
                    kind: PhysEventKind::WetElectricalArc,
                    actor: None,
                });
                events.push(PhysEvent {
                    room: i,
                    kind: PhysEventKind::BreakerTripped,
                    actor: None,
                });
            }

            // Combustion, ignition, and O2/smoke coupling
            if !r.burning && r.temp_c >= 260.0 && r.oxygen_frac > 0.12 && r.flammable_fuel > 0.0 {
                r.burning = true;
                events.push(PhysEvent {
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
                    events.push(PhysEvent {
                        room: i,
                        kind: PhysEventKind::FireExtinguished,
                        actor: None,
                    });
                }
            }
            if r.is_hazardous() {
                events.push(PhysEvent {
                    room: i,
                    kind: PhysEventKind::HypoxiaWarning,
                    actor: None,
                });
            }
        }

        // 2. Pairwise room-to-room diffusion along open/vented edges (conserved exchange)
        let mut d_temp = vec![0.0f32; n];
        let mut d_o2 = vec![0.0f32; n];
        let mut d_smoke = vec![0.0f32; n];
        let mut d_tox = vec![0.0f32; n];

        for i in 0..n {
            let u = NodeIndex::new(i);
            let ru = &self.graph[u];
            for edge in self.graph.edges(u) {
                let v = petgraph::visit::EdgeRef::target(&edge);
                let j = v.index();
                if j <= i {
                    continue;
                }
                let cond = (*edge.weight() * dt * 0.25).clamp(0.0, 0.45);
                if cond <= 0.0 {
                    continue;
                }
                let rv = &self.graph[v];
                let ft = (rv.temp_c - ru.temp_c) * cond;
                let fo = (rv.oxygen_frac - ru.oxygen_frac) * cond;
                let fs = (rv.smoke_density - ru.smoke_density) * cond;
                let fx = (rv.toxicity - ru.toxicity) * cond;
                d_temp[i] += ft;
                d_temp[j] -= ft;
                d_o2[i] += fo;
                d_o2[j] -= fo;
                d_smoke[i] += fs;
                d_smoke[j] -= fs;
                d_tox[i] += fx;
                d_tox[j] -= fx;
            }
        }

        for i in 0..n {
            let r = &mut self.graph[NodeIndex::new(i)];
            r.temp_c += d_temp[i];
            r.oxygen_frac = (r.oxygen_frac + d_o2[i]).clamp(0.0, 0.30);
            r.smoke_density = (r.smoke_density + d_smoke[i]).clamp(0.0, 1.0);
            r.toxicity = (r.toxicity + d_tox[i]).clamp(0.0, 1.0);
        }

        events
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
        if from_org == to_org || payment < 0 {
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
            *src.stock.get_mut(item).unwrap() -= qty;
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
        let org = self.orgs.get_mut(&org_id).unwrap();
        org.treasury += total;
        let rem = org.stock.get_mut(item).unwrap();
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
        *self.actor_cash.entry(buyer).or_insert(0) -= total_price;
        *self.actor_cash.entry(seller).or_insert(0) += total_price;
        let org = self.orgs.get_mut(&org_id).unwrap();
        *org.shares.get_mut(&seller).unwrap() -= share_count;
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
    pub fn investigate_zone(&mut self, _investigator: ActorId, zone: &str, act: &str) -> Option<usize> {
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

/// Cross-species pharmacology (`SpeciesKind x ChemVector`): identical chemistry produces
/// radically different biology across humans, pets, and alien species.
pub fn evaluate_biochemistry(species: SpeciesKind, chem: ChemVector) -> BioResponse {
    match species {
        SpeciesKind::Human => {
            let tox = chem.heavy_metal * 40.0;
            BioResponse {
                energy_delta: chem.caffeine * 0.35 + chem.nutrients * 0.25 - chem.ethanol * 0.15,
                health_delta: chem.nutrients * 10.0 - tox,
                toxic_shock: tox >= 20.0,
            }
        }
        SpeciesKind::Canine | SpeciesKind::Feline => {
            let tox = chem.caffeine * 35.0 + chem.ethanol * 30.0 + chem.heavy_metal * 45.0;
            BioResponse {
                energy_delta: chem.nutrients * 0.30 - tox * 0.01,
                health_delta: chem.nutrients * 12.0 - tox,
                toxic_shock: tox >= 15.0,
            }
        }
        SpeciesKind::AlienGrey => {
            let tox = chem.caffeine * 65.0 + chem.heavy_metal * 20.0;
            BioResponse {
                energy_delta: chem.capsaicin * 0.45 + chem.nutrients * 0.20 - chem.caffeine * 0.80,
                health_delta: chem.nutrients * 8.0 - tox,
                toxic_shock: tox >= 25.0,
            }
        }
        SpeciesKind::AlienSymbiote => {
            let tox = chem.ethanol * 50.0;
            BioResponse {
                energy_delta: chem.heavy_metal * 0.40 + chem.nutrients * 0.30,
                health_delta: chem.heavy_metal * 5.0 - tox,
                toxic_shock: tox >= 20.0,
            }
        }
    }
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
