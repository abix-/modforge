//! A repair stages the physical change, charges one real source, then
//! publishes the state and a receipt. Entity handles never enter a save.
use crate::economy::ConservedTownStock;
use crate::item::Inventory;
use crate::storm::{GeneratedStorm, StormPenetration, StormTarget};
use crate::structure::{WindowHitOutcome, WindowState};
use crate::world_lifecycle::ResolutionPath;
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::collections::BTreeMap;

/// Oldest units leave a stack first. An empty list represents an unmarked
/// stack, including legacy saves. Sources never change stacking capacity.
#[derive(Clone, Default, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MaterialLots(Vec<(Option<ResolutionPath>, u32)>);

impl MaterialLots {
    pub fn units(&self) -> &[(Option<ResolutionPath>, u32)] {
        &self.0
    }

    pub fn totals(&self) -> [u32; 7] {
        use ResolutionPath::*;
        let mut totals = [0u32; 7];
        for &(via, qty) in self.units() {
            let index = match via {
                Some(Buy) => 0,
                Some(Craft) => 1,
                Some(Trade) => 2,
                Some(Scavenge) => 3,
                Some(Theft) => 4,
                None => 5,
                Some(Mined) => 6,
            };
            totals[index] += qty;
        }
        totals
    }

    fn push(&mut self, via: Option<ResolutionPath>, qty: u32) {
        if qty == 0 {
            return;
        }
        if let Some((last, n)) = self.0.last_mut()
            && *last == via
        {
            *n += qty;
        } else {
            self.0.push((via, qty));
        }
    }

    pub(crate) fn take(&mut self, mut qty: u32) -> Self {
        if self.0.is_empty() || qty == 0 {
            return Self::default();
        }
        if self.0.len() == 1 && self.0[0].1 == qty {
            return std::mem::take(self);
        }
        let mut taken = Self::default();
        for (via, left) in &mut self.0 {
            if qty == 0 {
                break;
            }
            let n = qty.min(*left);
            taken.push(*via, n);
            *left -= n;
            qty -= n;
        }
        self.0.retain(|(_, n)| *n > 0);
        taken
    }

    pub(crate) fn append(&mut self, previous: u32, incoming: Self, qty: u32) {
        if self.0.is_empty() && incoming.0.is_empty() {
            return;
        }
        if self.0.is_empty() {
            self.push(None, previous);
        }
        if incoming.0.is_empty() {
            self.push(None, qty);
        }
        for (via, n) in incoming.0 {
            self.push(via, n);
        }
    }

    /// Inspect exactly the prefix that Inventory::take_with will debit.
    pub fn quote(pack: &Inventory, belt: Option<&Inventory>, item: &str, qty: u32) -> Option<Self> {
        if qty == 0 {
            return None;
        }
        let mut receipt = Self::default();
        for (source, slot, n) in pack.withdrawal(belt, item, qty)?.units() {
            let bag = if source == 0 { pack } else { belt? };
            let stack = bag.slots[slot].as_ref()?;
            let mut left = n;
            for &(via, count) in stack.lots.units() {
                let used = left.min(count);
                receipt.push(via, used);
                left -= used;
                if left == 0 {
                    break;
                }
            }
            receipt.push(None, left);
        }
        Some(receipt)
    }
}

impl crate::item::ItemStack {
    pub fn acquired_by(mut self, via: ResolutionPath) -> Self {
        self.lots.0.clear();
        self.lots.push(Some(via), self.count);
        self
    }
}

impl crate::world_lifecycle::FacilityDeficitState {
    pub fn parts(&self, bag: &Inventory, belt: Option<&Inventory>) -> Option<MaterialLots> {
        if self.resolved {
            return None;
        }
        let lots = MaterialLots::quote(bag, belt, &self.def.required_item, self.def.required_qty)?;
        let allowed = &self.def.allowed_paths;
        // The original episode accepts all five routes. An unmarked legacy
        // unit cannot establish eligibility for a restricted installation.
        let eligible = |source: ResolutionPath| source.allowed_by(allowed);
        use ResolutionPath::*;
        lots.units()
            .iter()
            .all(|&(source, _)| match source {
                Some(path) => eligible(path),
                None => [Buy, Craft, Trade, Scavenge, Theft]
                    .into_iter()
                    .all(eligible),
            })
            .then_some(lots)
    }

    pub fn repair_need(&self) -> Option<RepairNeed<'_>> {
        let def = &self.def;
        (!self.resolved && ResolutionPath::Craft.allowed_by(&def.allowed_paths)).then_some(
            RepairNeed {
                item: &def.required_item,
                units: def.required_qty,
            },
        )
    }
}

#[derive(Clone, Copy)]
pub struct RepairNeed<'a> {
    pub item: &'a str,
    pub units: u32,
}

impl RepairNeed<'_> {
    pub const RELAY: RepairNeed<'static> = RepairNeed {
        item: "scrap",
        units: 1,
    };

    pub fn missing(self, pack: &Inventory, belt: Option<&Inventory>) -> u32 {
        self.units.saturating_sub(pack.count_with(belt, self.item))
    }

    /// The same shortfall drives the trip and the debit at the bench.
    /// A public repair never draws inputs from the household's storage.
    pub fn supply_recipe<'a>(
        self,
        recipes: impl Iterator<Item = &'a crate::crafting::RecipeDef>,
        pack: &Inventory,
        belt: &Inventory,
        items: &crate::item::ItemRegistry,
    ) -> Option<&'a crate::crafting::RecipeDef> {
        if self.missing(pack, Some(belt)) == 0 {
            return None;
        }
        recipes
            .filter(|r| {
                r.output.0 == self.item
                    && r.output.1 > 0
                    && !r.inputs.is_empty()
                    && !r
                        .inputs
                        .iter()
                        .any(|(input, _)| items.answers(self.item, input))
                    && crate::crafting::fits_after_crafting(r, pack, belt, items)
            })
            .min_by(|a, b| {
                let cost = |r: &crate::crafting::RecipeDef| {
                    r.inputs.iter().map(|(_, n)| u64::from(*n)).sum::<u64>()
                };
                cost(a).cmp(&cost(b)).then_with(|| a.name.cmp(&b.name))
            })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum StreetDamage {
    Window,
    Generator,
    Barricade,
}

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Work {
    pub units: u64,
    #[serde(default)]
    pub last_materials: MaterialLots,
    /// Absent for personal work and older saves with no proven crew assignment.
    #[serde(default)]
    crew: Option<BoardingReceipt>,
    pub citizen: Option<u64>,
    pub name: String,
}

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Recovery(BTreeMap<([i32; 3], StreetDamage), Work>);

impl Work {
    pub fn last_boarding(&self) -> Option<BoardingReceipt> {
        self.crew
    }
}

impl super::CitizenHistory for Recovery {
    fn relocate(&mut self, change: super::CitizenMove) {
        for id in self.0.values_mut().filter_map(|work| work.citizen.as_mut()) {
            change.remap(id);
        }
    }
}

impl Recovery {
    pub fn at(&self, site: [i32; 3], damage: StreetDamage) -> Option<&Work> {
        self.0.get(&(site, damage))
    }

    pub fn record(
        &mut self,
        site: [i32; 3],
        damage: StreetDamage,
        units: u32,
        citizen: Option<u64>,
        name: &str,
    ) -> &mut Work {
        let work = self.0.entry((site, damage)).or_default();
        work.crew = None;
        work.units = work.units.saturating_add(u64::from(units));
        work.citizen = citizen;
        name.clone_into(&mut work.name);
        work
    }
}

/// Same debit for a worker's carried parts or a machine's own container.
/// Call after validating the target and before publishing the staged state.
pub(crate) fn spend_parts(
    pack: &mut Inventory,
    belt: Option<&mut Inventory>,
    item: &str,
    qty: u32,
) -> bool {
    qty > 0 && !item.is_empty() && pack.take_with(belt, item, qty)
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct DoorCondition {
    pub hp: f32,
    pub max_hp: f32,
}

impl DoorCondition {
    pub fn broken(self) -> bool {
        self.hp <= 0.0
    }

    pub fn damage(&mut self) -> bool {
        if self.broken() {
            return false;
        }
        self.hp = (self.hp - 26.0).max(0.0);
        self.broken()
    }

    pub fn repair(&mut self, pack: &mut Inventory, belt: &mut Inventory) -> bool {
        if !self.hp.is_finite()
            || !self.max_hp.is_finite()
            || self.hp < 0.0
            || self.hp >= self.max_hp - 0.5
            || !spend_parts(belt, Some(pack), "wood", 1)
        {
            return false;
        }
        self.hp = (self.hp + 45.0).min(self.max_hp);
        true
    }
}

pub fn repair_generator(
    container: &mut Inventory,
    material: &str,
    receipt: Option<(&mut Recovery, [i32; 3])>,
) -> bool {
    let Some(parts) = MaterialLots::quote(container, None, material, 1) else {
        return false;
    };
    if !spend_parts(container, None, material, 1) {
        return false;
    }
    if let Some((history, site)) = receipt {
        history
            .record(site, StreetDamage::Generator, 1, None, "")
            .last_materials = parts;
    }
    true
}

pub fn storm_damage(state: &mut WindowState) -> Option<StreetDamage> {
    match state.apply_damage(WindowState::DEFAULT_GLASS_HP) {
        WindowHitOutcome::ShatteredGlass => Some(StreetDamage::Window),
        WindowHitOutcome::BoardBroken | WindowHitOutcome::BoardDamaged => {
            Some(StreetDamage::Barricade)
        }
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowUse {
    Open,
    Close,
    Board,
    SealWithWood,
    ReplaceBoard,
    Repair,
    Inspect,
}

impl WindowUse {
    pub fn available(state: &WindowState, held: &str) -> Self {
        if state.open && !state.locked && !state.broken && state.boards == 0 {
            Self::Close
        } else if held == "wood" && state.broken && state.boards == 0 {
            // A delayed request to seal a leak must not become an extra
            // reinforcement after somebody else has already fixed it.
            Self::SealWithWood
        } else if held == "wood" && state.damaged_board() {
            Self::ReplaceBoard
        } else if held == "wood" && state.boards < WindowState::MAX_BOARDS {
            Self::Board
        } else if held == "scrap" && state.broken && state.boards == 0 {
            Self::Repair
        } else if state.locked || state.broken || state.boards > 0 {
            Self::Inspect
        } else {
            Self::Open
        }
    }

    pub fn offer(state: &WindowState, held: &str, pack: &Inventory, belt: &Inventory) -> Self {
        let verb = Self::available(state, held);
        if verb == Self::Inspect && state.damaged_board() && pack.count_with(Some(belt), "wood") > 0
        {
            return Self::ReplaceBoard;
        }
        if state.broken && state.boards == 0 {
            let order = if held == "wood" {
                ["wood", "scrap"]
            } else {
                ["scrap", "wood"]
            };
            if let Some(material) = order
                .into_iter()
                .find(|item| pack.count_with(Some(belt), item) > 0)
            {
                return Self::available(state, material);
            }
        }
        verb
    }

    pub fn apply_carried(
        self,
        state: &mut WindowState,
        pack: &mut Inventory,
        belt: &mut Inventory,
    ) -> Result<Option<StreetDamage>, &'static str> {
        self.apply(state, |item| spend_parts(belt, Some(pack), item, 1))
    }

    /// Only commit the operation originally selected. A closed leak cannot
    /// silently turn a pending seal into another paid layer.
    pub fn apply(
        self,
        state: &mut WindowState,
        pay: impl FnOnce(&str) -> bool,
    ) -> Result<Option<StreetDamage>, &'static str> {
        let material = match self {
            Self::Repair => "scrap",
            Self::Board | Self::SealWithWood | Self::ReplaceBoard => "wood",
            Self::Open | Self::Close => "",
            Self::Inspect => return Err("No work selected."),
        };
        if Self::available(state, material) != self {
            return Err("Window changed.");
        }
        let mut staged = *state;
        let damage = if material.is_empty() {
            staged.toggle_open()?;
            None
        } else {
            let kind = match self {
                Self::Repair if staged.repair_glass() => StreetDamage::Window,
                Self::Board | Self::SealWithWood | Self::ReplaceBoard if staged.reinforce() => {
                    StreetDamage::Barricade
                }
                _ => return Err("Window changed."),
            };
            if !pay(material) {
                return Err("Missing material.");
            }
            Some(kind)
        };
        *state = staged;
        Ok(damage)
    }
}

/// A receipt is evidence of paid work, never an alternative source of
/// physical state. A later personal repair takes the site out of crew care.
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct BoardingReceipt {
    pub before: u8,
    pub strength: f32,
    pub after: u8,
}

#[derive(Clone, Copy)]
pub struct BoardingJob {
    pub state: WindowState,
    spent: u32,
    receipt: BoardingReceipt,
}

/// Resolve only the tasks made possible by prior work. A missing receipt
/// must never turn a resident's single plank into an opaque barricade.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Boarding {
    pub sealed: usize,
    pub replaced: usize,
    pub reinforced: usize,
}

impl Boarding {
    fn needs(key: [i32; 3], state: WindowState, history: Option<&Recovery>) -> Option<Self> {
        if !state.broken {
            return None;
        }
        if state.boards > 0 {
            history?.at(key, StreetDamage::Barricade)?.crew?;
            if state.blocks_sight() && !state.damaged_board() {
                return None;
            }
        }
        Some(Self {
            sealed: usize::from(state.boards == 0),
            replaced: usize::from(state.damaged_board()),
            reinforced: usize::from(!state.blocks_sight()),
        })
    }

    fn demand(
        sites: impl Iterator<Item = ([i32; 3], WindowState)>,
        history: Option<&Recovery>,
    ) -> Self {
        let mut total = Self::default();
        for task in sites.filter_map(|(key, state)| Self::needs(key, state, history)) {
            total.sealed += task.sealed;
            total.replaced += task.replaced;
            total.reinforced += task.reinforced;
        }
        total
    }

    pub fn forecast(saved: &[([i32; 3], WindowState)], history: Option<&Recovery>) -> Self {
        Self::demand(saved.iter().copied(), history)
    }

    /// First stop leaks, then protect existing seals, then add sight cover.
    pub fn plan(self, wood: u32) -> Self {
        let sealed = self.sealed.min(wood as usize);
        let replaced = self.replaced.min(wood as usize - sealed);
        let reinforced = self.reinforced.min(wood as usize - sealed - replaced);
        Self {
            sealed,
            replaced,
            reinforced,
        }
    }
}

/// Resolve the day's work by persistent address. Live observations supersede
/// saved damage. Unloaded sites retain their place in the same depot queue.
pub fn board_district(
    saved: &[([i32; 3], WindowState)],
    live: impl IntoIterator<Item = ([i32; 3], WindowState)>,
    mut history: Option<&mut Recovery>,
    crew: &str,
    stock: &mut ConservedTownStock,
    depot: &str,
) -> BTreeMap<[i32; 3], BoardingJob> {
    let mut jobs = BTreeMap::new();
    if stock.stock_of(depot) == 0 {
        return jobs;
    }
    for (key, state) in saved.iter().copied().chain(live) {
        if Boarding::needs(key, state, history.as_deref()).is_some() {
            let receipt = BoardingReceipt {
                before: state.boards,
                strength: state.board_hp,
                after: state.boards,
            };
            jobs.insert(
                key,
                BoardingJob {
                    state,
                    spent: 0,
                    receipt,
                },
            );
        } else {
            jobs.remove(&key);
        }
    }
    let demand = Boarding::demand(
        jobs.iter().map(|(&key, job)| (key, job.state)),
        history.as_deref(),
    );
    let plan = demand.plan(stock.stock_of(depot));
    for (action, mut remaining) in [
        (WindowUse::SealWithWood, plan.sealed),
        (WindowUse::ReplaceBoard, plan.replaced),
        (WindowUse::Board, plan.reinforced),
    ] {
        for job in jobs.values_mut() {
            if remaining == 0 {
                break;
            }
            if action == WindowUse::Board && job.state.blocks_sight() {
                continue;
            }
            if WindowUse::available(&job.state, "wood") != action {
                continue;
            }
            if action
                .apply(&mut job.state, |_| stock.take_stock(depot, 1))
                .is_ok()
            {
                job.spent += 1;
                job.receipt.after = job.state.boards;
                remaining -= 1;
            }
        }
    }
    jobs.retain(|&key, job| {
        if job.spent == 0 {
            return false;
        }
        if let Some(log) = history.as_deref_mut() {
            log.record(key, StreetDamage::Barricade, job.spent, None, crew)
                .crew = Some(job.receipt);
        }
        true
    });
    jobs
}

pub fn site_key(at: Vec3) -> [i32; 3] {
    at.to_array().map(|v| (v * 2.0).round() as i32)
}

/// Persistent window damage, open sash, and plank barricade records keyed by quantized site.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WindowScars(pub Vec<([i32; 3], WindowState)>);

impl WindowScars {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn quantize(pos: [f32; 3]) -> [i32; 3] {
        site_key(Vec3::from_array(pos))
    }

    pub fn lookup(&self, pos: [f32; 3]) -> Option<WindowState> {
        let key = Self::quantize(pos);
        self.0
            .binary_search_by_key(&key, |entry| entry.0)
            .ok()
            .map(|i| self.0[i].1)
    }

    pub fn record(&mut self, pos: [f32; 3], state: WindowState) {
        let key = Self::quantize(pos);
        match self.0.binary_search_by_key(&key, |entry| entry.0) {
            Ok(i) if state == WindowState::intact() => {
                self.0.remove(i);
            }
            Ok(i) => self.0[i].1 = state,
            Err(i) if state != WindowState::intact() => self.0.insert(i, (key, state)),
            Err(_) => {}
        }
    }
}

/// Persistent door durability, open state, and interaction state keyed by quantized hinge site.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DoorStates(pub BTreeMap<[i32; 5], (f32, bool, crate::hud::InteractKind)>);

impl DoorStates {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct StreetChanges {
    pub sites: Vec<([i32; 3], StreetDamage)>,
    // A portable machine keeps its identity through a move. Its address
    // is only the last known location, never proof of a replacement.
    #[serde(default)]
    pub machines: BTreeMap<u64, ([i32; 3], bool)>,
    #[serde(default)]
    pub repairs: std::collections::BTreeSet<([i32; 3], StreetDamage)>,
    // Only track boarded addresses, including the loss of the last board.
    // A missing window after a world change is not a destroyed barricade.
    #[serde(default)]
    pub boards: std::collections::BTreeMap<[i32; 3], (u8, f32)>,
}

impl StreetChanges {
    /// Return the confirmed condition and the work address. An observation
    /// made indoors can be completed outdoors after a repair, but a different
    /// machine at the same position cannot supply the receipt.
    pub fn inspection(
        &self,
        at: Vec3,
        kind: StreetDamage,
        machine: Option<u64>,
    ) -> Option<(bool, Vec3)> {
        if kind == StreetDamage::Generator {
            let &(key, fixed) = self.machines.get(&machine?)?;
            return Some((fixed, Self::address(key)));
        }
        let key = (site_key(at), kind);
        if self.repairs.contains(&key) {
            Some((true, at))
        } else {
            self.sites.binary_search(&key).ok().map(|_| (false, at))
        }
    }

    pub fn strike_machine(&mut self, id: u64, at: Vec3) {
        if id != 0 && at.is_finite() && at.y >= -0.5 {
            self.machines.insert(id, (site_key(at), false));
        }
    }

    pub fn fix_machine(&mut self, id: u64, at: Vec3) {
        if let Some(row) = self.machines.get_mut(&id) {
            *row = (site_key(at), true);
        }
    }

    /// Preserve the condition at impact even when the street is streamed
    /// out before the final census. A later strike replaces a prior repair.
    pub fn hit_window(
        &mut self,
        hits: &mut BTreeMap<([i32; 3], StreetDamage), bool>,
        at: Vec3,
        kind: StreetDamage,
        state: &WindowState,
    ) {
        if !at.is_finite() || at.y < -0.5 || kind == StreetDamage::Generator {
            return;
        }
        let key = site_key(at);
        hits.insert((key, kind), true);
        if kind == StreetDamage::Barricade {
            self.boards.insert(key, (state.boards, state.board_hp));
        }
    }

    /// Match the live physical condition to the recorded storm work.
    /// Planks stop weather but never count as a glass replacement.
    pub fn matches_window(
        &self,
        key: [i32; 3],
        kind: StreetDamage,
        fixed: bool,
        state: &WindowState,
    ) -> bool {
        match kind {
            StreetDamage::Window => state.broken != fixed,
            StreetDamage::Barricade if fixed => state.boards > 0 && !state.damaged_board(),
            StreetDamage::Barricade => self.boards_damaged(key, (state.boards, state.board_hp)),
            StreetDamage::Generator => false,
        }
    }

    pub fn confirm(&mut self, hits: &BTreeMap<([i32; 3], StreetDamage), bool>, pending: Self) {
        self.machines = pending.machines;
        self.boards.extend(pending.boards);
        self.sites.clear();
        self.repairs.clear();
        for (&site, &damaged) in hits {
            if !damaged {
                self.repairs.insert(site);
            } else {
                self.sites.push(site);
            }
        }
        self.boards
            .retain(|key, _| hits.get(&(*key, StreetDamage::Barricade)) == Some(&true));
    }

    pub fn repaired(
        &mut self,
        before: Option<&mut Self>,
        hits: &mut BTreeMap<([i32; 3], StreetDamage), bool>,
        at: Vec3,
        kind: StreetDamage,
    ) {
        let key = (site_key(at), kind);
        if self.remove_damage(key) {
            self.repairs.insert(key);
        }
        if let Some(active) = hits.get_mut(&key) {
            *active = false;
        }
        if let Some(old) = before {
            old.remove_damage(key);
        }
    }

    fn boards_damaged(&self, key: [i32; 3], now: (u8, f32)) -> bool {
        self.boards.get(&key).is_some_and(|after| now <= *after)
    }

    /// Reconcile the census once with confirmed impacts. A player's local
    /// view only covers loaded objects and must never prune the town record.
    pub fn retain_live(&mut self, live: &Self) {
        self.sites
            .retain(|site| live.sites.binary_search(site).is_ok());
        self.boards.retain(|key, _| {
            live.sites
                .binary_search(&(*key, StreetDamage::Barricade))
                .is_ok()
        });
    }

    /// Retire the repaired site immediately. The saved shift report
    /// still describes the damage observed when the storm ended.
    fn remove_damage(&mut self, key: ([i32; 3], StreetDamage)) -> bool {
        let Ok(index) = self.sites.binary_search(&key) else {
            return false;
        };
        self.sites.remove(index);
        true
    }

    pub fn address([x, y, z]: [i32; 3]) -> Vec3 {
        Vec3::new(x as f32, y as f32, z as f32) * 0.5
    }

    pub fn collect(observations: impl Iterator<Item = (Vec3, StreetDamage)>) -> Self {
        let mut sites: Vec<_> = observations
            .filter(|(at, _)| at.y >= -0.5)
            .map(|(at, kind)| (site_key(at), kind))
            .collect();
        sites.sort_unstable();
        sites.dedup();
        Self {
            sites,
            ..Self::default()
        }
    }

    pub fn since(mut self, before: &Self) -> Self {
        self.sites
            .retain(|site| before.sites.binary_search(site).is_err());
        // Compare board counts first. Losing a plank exposes a fresh one
        // with more HP, but still makes the barricade weaker overall.
        self.boards
            .retain(|key, now| before.boards.get(key).is_some_and(|old| *now < *old));
        self.sites.extend(
            self.boards
                .keys()
                .map(|&key| (key, StreetDamage::Barricade)),
        );
        self.sites.sort_unstable();
        self
    }

    pub fn contains(&self, at: Vec3, kind: StreetDamage, repaired: bool) -> bool {
        let key = (site_key(at), kind);
        if kind == StreetDamage::Generator
            && self.machines.values().any(|&m| m == (key.0, repaired))
        {
            return true;
        }
        if repaired {
            self.repairs.contains(&key)
        } else {
            self.sites.binary_search(&key).is_ok()
        }
    }

    pub fn locations(&self) -> impl Iterator<Item = (Vec3, StreetDamage)> + '_ {
        self.sites
            .iter()
            .chain(&self.repairs)
            .map(|&(key, kind)| (Self::address(key), kind))
            .chain(
                self.machines
                    .values()
                    .map(|&(key, _)| (Self::address(key), StreetDamage::Generator)),
            )
    }

    pub fn nearest(&self, here: Vec2) -> Option<(Vec2, StreetDamage)> {
        self.locations()
            .map(|(at, kind)| (at.xz() - here, kind))
            .min_by(|a, b| a.0.length_squared().total_cmp(&b.0.length_squared()))
    }
}

/// The host supplies a surface seen at interaction range or a prior indoor
/// observation followed by a street inspection. Recheck the current citizen,
/// shift and original impact before publishing any completion.
pub enum Inspection {
    Site {
        at: Vec3,
        kind: StreetDamage,
        machine: Option<u64>,
        repaired: bool,
    },
    Grid {
        interrupted: bool,
        powered: bool,
    },
}

/// Observer and report details for [`super::UniverseSim::inspect_street`].
#[derive(Clone, Copy, Debug)]
pub struct StreetInspection<'a> {
    pub observer: u64,
    pub household: u64,
    pub shift: u32,
    pub observation: Inspection,
    pub feature: &'a str,
}

impl super::UniverseSim {
    pub fn inspect_street(
        &self,
        inspection: StreetInspection<'_>,
        aftermath: &mut crate::world_lifecycle::WorldShiftAftermath,
        changes: &StreetChanges,
    ) -> bool {
        let StreetInspection {
            observer,
            household,
            shift,
            observation,
            feature,
        } = inspection;
        if feature.is_empty()
            || aftermath.inspected_outside
            || self
                .participant(observer, household)
                .is_none_or(|p| p.account != household)
        {
            return false;
        }
        let Some(report) = aftermath.report_for(shift) else {
            return false;
        };
        let confirmed = match observation {
            Inspection::Site {
                at,
                kind,
                machine,
                repaired,
            } => changes
                .inspection(at, kind, machine)
                .is_some_and(|(fixed, _)| fixed == repaired),
            Inspection::Grid {
                interrupted,
                powered,
            } => {
                interrupted
                    && report.grid_blackout_occurred
                    && self.municipal_grid.grid_powered() == powered
            }
        };
        if !confirmed {
            return false;
        }
        aftermath.mark_outside_inspection(feature);
        true
    }
}

/// A broken, unboarded pane needs one usable plank or scrap. Open doors
/// and intact windows never reserve material.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShelterStock {
    pub broken: usize,
    pub held: usize,
    // Exact item, required pack units and available pack units. Rebuilt
    // from the worker's current order, never persisted as a second claim.
    order: Option<(&'static str, u32, u32)>,
}

/// A contribution can improve a room without making it a refuge.
/// Existing walks were planned against the cost of the entire room.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ShelterWork {
    #[default]
    WholeRoom,
    OneOpening,
}

impl ShelterWork {
    /// Partial work is a last resort, never a reason to abandon a refuge.
    pub fn plan(missing: usize, has_refuge: bool) -> Option<Self> {
        if missing == 0 {
            Some(Self::WholeRoom)
        } else if has_refuge {
            None
        } else {
            Some(Self::OneOpening)
        }
    }
}

impl ShelterStock {
    pub fn permits(self, work: ShelterWork, broken_window: bool) -> bool {
        match work {
            ShelterWork::WholeRoom => self.missing() == 0,
            ShelterWork::OneOpening => !broken_window || self.held > 0,
        }
    }

    pub fn material(item: &str) -> bool {
        matches!(item, "scrap" | "wood")
    }

    pub fn carried(broken: usize, pack: &Inventory, belt: Option<&Inventory>) -> Self {
        if broken == 0 {
            return Self::default();
        }
        let held = std::iter::once(pack)
            .chain(belt)
            .map(|bag| super::trade::available_units(bag, Self::material) as usize)
            .fold(0usize, usize::saturating_add);
        Self {
            broken,
            held,
            order: None,
        }
    }

    /// These rooms are alternative refuges. The same kit can be carried
    /// to either one. A repaired pane changes the next calculation.
    pub fn for_trade(here: usize, home: usize, pack: &Inventory, belt: Option<&Inventory>) -> Self {
        Self::carried(here.max(home), pack, belt)
    }

    pub fn missing(self) -> usize {
        self.broken.saturating_sub(self.held)
    }

    pub(super) fn with_order(mut self, item: &'static str, units: u32, pack: &Inventory) -> Self {
        self.order = Some((item, units, pack.count_with(None, item)));
        self
    }

    pub fn order_input(self) -> Option<(&'static str, u32)> {
        self.order.map(|(item, units, _)| (item, units))
    }

    fn held_for_work(self) -> usize {
        self.order
            .filter(|(item, _, _)| Self::material(item))
            .map_or(0, |(_, units, stock)| units.min(stock) as usize)
    }

    pub fn loses_input(self, after: Self) -> bool {
        matches!((self.order, after.order), (Some((_, units, before)), Some((_, _, next)))
            if next < units.min(before))
    }

    /// Panes still exposed if an accepted order consumes its inputs.
    /// Shelter itself always checks the physical inventory, even if that
    /// means interrupting work.
    pub fn missing_after_work(self) -> usize {
        self.broken
            .saturating_sub(self.held.saturating_sub(self.held_for_work()))
    }

    pub(super) fn loses_supplies(self, after: Self) -> bool {
        self.loses_input(after)
            || after.missing() > self.missing()
            || after.missing_after_work() > self.missing_after_work()
    }

    pub(super) fn funded_input(self) -> Option<(&'static str, u32)> {
        self.order
            .filter(|(item, units, stock)| Self::material(item) && stock >= units)
            .map(|(item, units, _)| (item, units))
    }

    // A plank can replace scrap for a pane, never for a machine.
    pub(super) fn exchange_limit(self, item: &str, payment: &str) -> u32 {
        let mut stock = self;
        if let Some((key, _, held)) = &mut stock.order
            && *key == payment
        {
            *held = held.saturating_add(1);
        }
        if stock.broken > 0 && Self::material(payment) {
            stock.held = stock.held.saturating_add(1);
        }
        stock.allowance()(item, u32::MAX)
    }

    /// Count only the usable pack input. Belt material can cover a pane
    /// but cannot feed a machine that takes its ingredients from the pack.
    pub fn check_input(self, item: &str, carried: u32, required: u32) -> Result<(), &'static str> {
        if carried < required {
            return Err("Missing carried materials.");
        }
        if self.allowance()(item, carried) < required {
            return Err("Materials needed for shelter repairs.");
        }
        Ok(())
    }

    pub fn saleable(self, pack: &Inventory, item: &str) -> u32 {
        self.allowance()(item, pack.count_with(None, item))
    }

    fn projected_count(
        stock: u32,
        item: &str,
        give: &[crate::item::ItemStack],
        get: &[crate::item::ItemStack],
    ) -> u32 {
        let count = |goods: &[crate::item::ItemStack]| {
            goods
                .iter()
                .filter(|s| s.item == item && s.available_for_use())
                .fold(0u32, |n, s| n.saturating_add(s.count))
        };
        stock.saturating_sub(count(give)).saturating_add(count(get))
    }

    pub fn projected_saleable(
        self,
        pack: &Inventory,
        item: &str,
        give: &[crate::item::ItemStack],
        get: &[crate::item::ItemStack],
    ) -> u32 {
        let loose = Self::projected_count(pack.count_with(None, item), item, give, get);
        self.after(give, get).allowance()(item, loose)
    }

    /// One allowance across every loose stack, even across substitutes.
    pub fn allowance(self) -> impl FnMut(&str, u32) -> u32 {
        let mut spare = self.spare();
        let mut exact = self
            .order
            .map(|(item, units, stock)| (item, stock.saturating_sub(units)));
        move |item, count| {
            let pooled = Self::material(item);
            let mut units = if pooled { count.min(spare) } else { count };
            if let Some((key, left)) = exact.as_mut()
                && *key == item
            {
                units = units.min(*left);
                *left -= units;
            }
            if pooled {
                spare -= units;
            }
            units
        }
    }

    pub fn spare(self) -> u32 {
        if self.broken == 0 {
            return u32::MAX;
        }
        self.held
            .saturating_sub(self.held_for_work())
            .saturating_sub(self.broken)
            .min(u32::MAX as usize) as u32
    }

    pub fn after(
        self,
        give: &[crate::item::ItemStack],
        receive: &[crate::item::ItemStack],
    ) -> Self {
        let mut next = self;
        if let Some((item, _, stock)) = &mut next.order {
            *stock = Self::projected_count(*stock, item, give, receive);
        }
        if self.broken == 0 {
            return next;
        }
        let parts = |goods: &[crate::item::ItemStack]| {
            goods
                .iter()
                .filter(|s| s.available_for_use() && Self::material(&s.item))
                .fold(0usize, |n, s| n.saturating_add(s.count as usize))
        };
        Self {
            held: self
                .held
                .saturating_sub(parts(give))
                .saturating_add(parts(receive)),
            ..next
        }
    }
}

pub fn repair_shortfall(broken: usize, pack: &Inventory, belt: Option<&Inventory>) -> usize {
    ShelterStock::carried(broken, pack, belt).missing()
}

pub fn actor_hits(weather: &GeneratedStorm, depth: u32) -> (bool, bool) {
    match weather.target {
        StormTarget::TopsideStructuresOnly => (false, false),
        StormTarget::EveryoneOutside => (false, weather.hits(depth, false, false, false)),
        _ => (
            weather.hits(depth, true, false, false),
            weather.hits(depth, false, false, false),
        ),
    }
}

pub struct Shelter {
    pub depth: u32,
    pub roof: bool,
    pub sealed_airlock: bool,
    pub penetrates: bool,
    pub kills: bool,
}

pub struct Protection {
    pub shield: f32,
    pub protected: bool,
    pub repairable: bool,
}

impl Shelter {
    /// Query physical openings only when a seal would change the hazard.
    /// A powered filter helps against seepage, never a direct strike.
    pub fn evaluate(
        &self,
        weather: &GeneratedStorm,
        leaks: impl FnOnce() -> bool,
        filter: impl FnOnce() -> f32,
    ) -> Protection {
        let (sealed, exposed) = actor_hits(weather, self.depth);
        let locked = self.depth >= 1 && self.sealed_airlock;
        let leaking = self.roof && !locked && !sealed && exposed && leaks();
        let hit = if self.roof && !leaking {
            sealed
        } else {
            exposed
        };
        let seeps =
            leaking || (hit && matches!(weather.penetration, StormPenetration::ThermalSeep));
        let shield = if seeps && !self.penetrates {
            filter().clamp(0.0, 1.0)
        } else if hit {
            0.0
        } else {
            crate::bunker::storm_shielding(self.depth)
        };
        let protected = !self.kills || shield >= 1.0 || (self.roof && !self.penetrates && !hit);
        Protection {
            shield,
            protected,
            repairable: leaking && !protected && !self.penetrates,
        }
    }
}

/// Only resolved direct strikes count. Forecasts, calm intervals and
/// storms that cannot hit an exposed person leave no shelter evidence.
#[derive(Clone, Copy)]
pub enum Strike {
    Quiet,
    Blocked,
    Exposed(f32),
}

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct StormHistory(BTreeMap<u64, StormRecord>);

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct StormRecord {
    pub name: String,
    pub blocked: u32,
    pub injured: u32,
    pub last_refuge: Option<[f32; 3]>,
}

impl super::CitizenHistory for StormHistory {
    fn relocate(&mut self, change: super::CitizenMove) {
        if let Some(row) = self.0.remove(&change.from) {
            self.0.insert(change.to, row);
        }
    }
}

impl StormHistory {
    pub fn record(
        &mut self,
        citizen: u64,
        name: impl FnOnce() -> String,
        at: Vec3,
        strike: Strike,
        damage: f32,
    ) {
        if citizen == 0 || matches!(strike, Strike::Quiet) {
            return;
        }
        if matches!(strike, Strike::Exposed(_))
            && damage.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)
        {
            return;
        }
        let row = self.0.entry(citizen).or_insert_with(|| StormRecord {
            name: name(),
            ..Default::default()
        });
        match strike {
            Strike::Blocked => {
                row.blocked = row.blocked.saturating_add(1);
                if at.is_finite() {
                    row.last_refuge = Some(at.to_array());
                }
            }
            Strike::Exposed(_) => row.injured = row.injured.saturating_add(1),
            Strike::Quiet => {}
        }
    }

    pub fn refuge(&self, citizen: u64) -> Option<Vec3> {
        self.0
            .get(&citizen)?
            .last_refuge
            .map(Vec3::from_array)
            .filter(|p| p.is_finite())
    }

    pub fn records(&self) -> impl Iterator<Item = (u64, &StormRecord)> {
        self.0.iter().map(|(&citizen, row)| (citizen, row))
    }
}

impl Protection {
    /// The same seal attenuates a direct hit and continuous storm dose.
    /// Ambient biome weather is independent of the generated storm.
    fn transmission(&self) -> f32 {
        if self.protected {
            0.0
        } else {
            1.0 - self.shield.clamp(0.0, 1.0)
        }
    }

    pub fn radiation(&self, open_dose: f32) -> f32 {
        self.transmission() * open_dose
    }

    pub fn strike(
        &self,
        weather: &GeneratedStorm,
        elapsed: f32,
        body: Vec3,
        power_active: bool,
        wall_radius: f32,
        popularity: f32,
    ) -> Option<f32> {
        match self.direct_strike(
            weather,
            elapsed,
            body,
            power_active,
            wall_radius,
            popularity,
        ) {
            Strike::Exposed(scale) => Some(scale),
            _ => None,
        }
    }

    pub fn direct_strike(
        &self,
        weather: &GeneratedStorm,
        elapsed: f32,
        body: Vec3,
        power_active: bool,
        wall_radius: f32,
        popularity: f32,
    ) -> Strike {
        use crate::icarus::IcarusSample;
        let intensity = weather.intensity_at(elapsed, body.to_array(), power_active);
        if intensity <= 0.06 || !intensity.is_finite() {
            return Strike::Quiet;
        }
        if self.protected {
            return if actor_hits(weather, crate::bunker::depth_of_y(body.y)).1 {
                Strike::Blocked
            } else {
                Strike::Quiet
            };
        }
        let heat = IcarusSample::combine(&[
            IcarusSample::from_wall_proximity(body.xz().length(), wall_radius),
            IcarusSample::from_depth(crate::bunker::depth_of_y(body.y)),
        ]);
        Strike::Exposed(
            crate::show::storm_factor(popularity)
                * self.transmission()
                * intensity
                * heat.hazard_mult,
        )
    }
}

/// Rest is interruptible. A warning delivered after the original forecast
/// still vetoes a queued decision on the tick it would take effect.
pub struct Rest {
    pub warning: bool,
}

impl Rest {
    pub fn window(now: u64, full: u64, warning_tick: Option<u64>) -> u64 {
        warning_tick.map_or(full, |tick| tick.saturating_sub(now).min(full))
    }

    pub fn interruption(
        &self,
        person: &crate::persona::Persona,
        body: &crate::survival::Condition,
    ) -> Option<&'static str> {
        if body.threat_in_sight {
            Some("Danger nearby")
        } else if self.warning {
            Some("Storm warning")
        } else if person.needs.thirst < crate::brain::NEED_CRITICAL {
            Some("Too thirsty to sleep")
        } else if person.needs.hunger < crate::brain::NEED_CRITICAL {
            Some("Too hungry to sleep")
        } else {
            None
        }
    }

    /// Pay only for completed sleep. An injury that woke the sleeper
    /// cannot be erased by the same wake-up.
    pub fn recover(
        hp: &mut crate::combat::Health,
        start: f32,
        slept: u64,
        full: u64,
        bonus: f32,
    ) -> f32 {
        if hp.current < start || hp.current <= 0.0 || full == 0 {
            return 0.0;
        }
        let healing = (35.0 * bonus * slept.min(full) as f32 / full as f32)
            .floor()
            .clamp(0.0, (hp.max - hp.current).max(0.0));
        hp.current += healing;
        healing
    }

    pub fn begin(
        &self,
        person: &mut crate::persona::Persona,
        body: &mut crate::survival::Condition,
        now: u64,
    ) -> bool {
        if body.asleep || self.interruption(person, body).is_some() {
            return false;
        }
        body.asleep = true;
        person.memory.did(crate::memory::Did::Slept, now);
        true
    }
}

/// The death decision considers ownership. Cooldown delays a return,
/// but never converts a recoverable death into a permanent one.
pub fn can_respawn(death_sticks: bool, caught: bool, beds: &[(u64, Vec3)]) -> bool {
    !death_sticks || (!caught && !beds.is_empty())
}

/// Only the host knows which physical landing can be occupied. Failed
/// attempts must not consume a bed or bypass its deadline via the spawn.
pub struct WakePlan<'a> {
    pub beds: &'a [(u64, Vec3)],
    pub deadlines: Option<&'a BTreeMap<u64, u64>>,
    pub now: u64,
}

impl WakePlan<'_> {
    pub fn waiting_ticks(&self) -> u64 {
        self.beds
            .iter()
            .map(|&(id, _)| crate::bed::wait(id, self.deadlines, self.now))
            .min()
            .unwrap_or_default()
    }

    pub fn land(
        &self,
        ticks_per_second: u64,
        mut place: impl FnMut(Option<(u64, Vec3)>) -> Option<Vec3>,
    ) -> Option<(Vec3, Option<(u64, u64)>)> {
        if self.beds.is_empty() {
            return place(None).map(|at| (at, None));
        }
        self.beds.iter().find_map(|&(id, feet)| {
            if crate::bed::wait(id, self.deadlines, self.now) > 0 {
                return None;
            }
            let at = place(Some((id, feet)))?;
            Some((
                at,
                Some((id, crate::bed::ready_after(self.now, ticks_per_second))),
            ))
        })
    }
}

/// Household beds survive a change of representative. Keep each physical
/// bed once, using its later deadline when both records mention it.
pub fn inherit_beds(
    held: &mut Vec<u64>,
    deadlines: &mut BTreeMap<u64, u64>,
    incoming: &[u64],
    times: Option<&BTreeMap<u64, u64>>,
    now: u64,
) {
    for &id in incoming {
        if !held.contains(&id) {
            if !crate::bed::may_claim(held.len()) {
                continue;
            }
            held.push(id);
        }
        if let Some(&until) = times.and_then(|values| values.get(&id)) {
            let ready = deadlines.entry(id).or_default();
            *ready = (*ready).max(until);
        }
    }
    deadlines.retain(|id, until| *until > now && held.contains(id));
}
