//! The item vocabulary: items as DATA. An ItemDef is one item kind
//! (name, kind, max stack, quality siblings); the ItemRegistry holds
//! the checked-in defs; an Inventory is slots holding stacks. Slots
//! and stacks only, no weight (topside design.md, operator-locked).
//!
//! [`create`] is the ONE function that brings an item stack into
//! existence, and it rolls quality right there (the ownership rule:
//! quality is rolled at the moment an item enters existence, in one
//! place). Consumers own where created stacks go: a world pickup, a
//! crate, the edge's courier.

use std::path::{Path, PathBuf};

use parking_lot::Mutex;
use rustc_hash::{FxHashMap, FxHashSet};
use serde_json::{Value as Json, json};

use crate::quality;
use crate::ram_index::DefStore;

/// Which stored goods a transfer may select.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoodsFilter {
    Any,
    Food,
    NonFood,
}

impl GoodsFilter {
    pub fn matches(self, is_food: bool) -> bool {
        match self {
            Self::Any => true,
            Self::Food => is_food,
            Self::NonFood => !is_food,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum ItemKind {
    Food,
    Material,
    Tool,
    Weapon,
    /// Placed in the world and used there: a storage box, a crafting
    /// bench. A deployable with `storage` slots holds an inventory.
    Deployable,
    /// Holds water up to its `holds_litres` (crate::fluid): a bottle, a
    /// barrel. Drunk from, filled at a source, poured from.
    Container,
    /// Words someone left: read where it lies (`write` makes one).
    Note,
    /// Used to heal: a bandage (its `food` says how much).
    Medicine,
    /// Eaten or drunk from where it stands and never used up: a well, a
    /// river's water, a berry bush (its `food` says what it fills). It
    /// makes no item (topside authority.md: nothing is conjured).
    Source,
}

/// How a weapon fires (topside design.md "How a hit works"). Present
/// on weapons and tools that can deal damage; None on food,
/// materials, and non-combat items. What a hit does is the damage
/// def it names (`crate::combat::DamageDef`); this is the firing.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CombatStats {
    /// The damage def this weapon lands.
    pub damage: String,
    /// Seconds between shots (Quake 3's per-weapon `addTime`).
    pub delay: f32,
    /// How far a hit can land. Melee: the swing's reach. Ranged: the
    /// Rust hybrid's instant part; past it the shot is a projectile.
    pub reach: f32,
    /// Rays per shot: 1 for most, more for shotguns.
    pub pellets: u32,
    /// Spread half-angle in degrees; 0 for melee.
    pub spread_degrees: f32,
    /// Ammo item consumed per shot; None for melee.
    pub ammo: Option<String>,
}

/// What eating one of this item restores. Present on food, drink, and
/// medicine; None on everything else. `health` heals (topside todo
/// 10ca, Valheim's model: each food restores its own mix; a bandage is
/// all health).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FoodStats {
    pub hunger: f32,
    pub thirst: f32,
    pub health: f32,
}

/// One item kind as data. `name` is the id; one concept, one name.
/// `quality_siblings` is how many statistical siblings each quality
/// tier has (see [`crate::quality`]).
///
/// Read from a game's content (topside's content/items.yaml), an item
/// names only what it has: every field but `name` and `kind` may be left
/// out, and is then empty, none, false, or one for `max_stack` and
/// `quality_siblings`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemDef {
    pub name: String,
    /// One line on what it is and how it is used, shown when it is
    /// selected (Rust's item information panel).
    #[serde(default)]
    pub description: String,
    /// Only one of this item may enter a save.
    #[serde(default)]
    pub unique: bool,
    pub kind: ItemKind,
    #[serde(default = "one")]
    pub max_stack: u32,
    #[serde(default = "one_u64")]
    pub quality_siblings: u64,
    #[serde(default)]
    pub combat: Option<CombatStats>,
    #[serde(default)]
    pub food: Option<FoodStats>,
    /// Inventory slots this item holds once deployed in the world
    /// (a storage box). None for everything that holds nothing.
    #[serde(default)]
    pub storage: Option<usize>,
    /// Worn gear: the slot it is worn in and the armor it gives that
    /// slot's body area (design.md "protection per body area from
    /// worn gear"). None for everything that is not worn.
    #[serde(default)]
    pub armor: Option<Armor>,
    /// What this is good for once it stands in the world (life.md
    /// "What things are good for"): a storage box is good for hunger
    /// (whoever remembers it may come to eat from it). Empty for
    /// things nobody seeks out.
    #[serde(default)]
    pub good_for: crate::memory::GoodFor,
    /// The picture the game draws this item with, by name, the same
    /// one on the ground, in the hand, and as the hotbar icon. None
    /// until one exists; the consumer draws a square then.
    #[serde(default)]
    pub picture: Option<String>,
    /// The layers this item takes on top of itself, by slot (topside
    /// design.md "What 2D changes": the type of a thing decides its
    /// layers): a melee weapon's handle takes a "head". Empty for an
    /// item that is one layer, itself.
    #[serde(default)]
    pub layer_slots: Vec<String>,
    /// Standing in the world, it breaks, and is gone, when used with a
    /// melee weapon in hand, by anyone (topside's tap). False for
    /// everything else.
    #[serde(default)]
    pub breaks_when_struck: bool,
    /// A container's size in litres (crate::fluid): a bottle, a barrel.
    /// None for everything that holds no water.
    #[serde(default)]
    pub holds_litres: Option<f32>,
    /// Bonus inventory slots granted while worn in Equipment (LOTJ-style
    /// slot-based carry capacity: worn items may grant stats, carry slots,
    /// or both; strictly slot-based, never weight-based).
    #[serde(default)]
    pub carry_slots: usize,
}

impl ItemDef {
    /// True when this item can be equipped in an `Equipment` slot: it grants
    /// armor/stats, bonus carry slots, or both.
    pub fn is_wearable(&self) -> bool {
        self.armor.is_some() || self.carry_slots > 0
    }
}

/// One, an item's `max_stack` and `quality_siblings` when its content
/// leaves them out.
fn one() -> u32 {
    1
}

fn one_u64() -> u64 {
    1
}

#[derive(Default)]
struct ItemLedgerState {
    entered: Vec<String>,
    holders: serde_json::Map<String, Json>,
}

/// Per-save lifecycle state for unique items.
pub struct ItemLedger {
    schema_version: i64,
    state: Mutex<Option<ItemLedgerState>>,
}

impl ItemLedger {
    pub const fn new(schema_version: i64) -> Self {
        Self {
            schema_version,
            state: Mutex::new(None),
        }
    }

    pub fn entered(&self, path: Option<PathBuf>) -> Vec<String> {
        self.ensure_loaded(path.as_deref());
        self.state
            .lock()
            .as_ref()
            .map(|state| state.entered.clone())
            .unwrap_or_default()
    }

    pub fn has_entered(&self, path: Option<PathBuf>, item_name: &str) -> bool {
        self.entered(path).iter().any(|name| name == item_name)
    }

    pub fn holder(&self, item_name: &str) -> Option<String> {
        self.state
            .lock()
            .as_ref()
            .and_then(|state| state.holders.get(item_name))
            .and_then(Json::as_str)
            .map(str::to_string)
    }

    pub fn mark_entered(&self, path: Option<PathBuf>, item_name: &str) -> bool {
        self.ensure_loaded(path.as_deref());
        {
            let mut slot = self.state.lock();
            let state = slot.get_or_insert_with(ItemLedgerState::default);
            if !state.entered.iter().any(|name| name == item_name) {
                state.entered.push(item_name.to_string());
            }
        }
        self.persist(path.as_deref())
    }

    pub fn set_holder(
        &self,
        path: Option<PathBuf>,
        item_name: &str,
        holder: Option<String>,
    ) -> bool {
        self.ensure_loaded(path.as_deref());
        {
            let mut slot = self.state.lock();
            let state = slot.get_or_insert_with(ItemLedgerState::default);
            match holder {
                Some(holder) => {
                    state.holders.insert(item_name.to_string(), json!(holder));
                }
                None => {
                    state.holders.remove(item_name);
                }
            }
        }
        self.persist(path.as_deref())
    }

    fn ensure_loaded(&self, path: Option<&Path>) {
        let mut slot = self.state.lock();
        if slot.is_some() {
            return;
        }
        let store: Option<Json> = path
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| serde_json::from_str(&text).ok());
        let entered = store
            .as_ref()
            .and_then(|value| value.get("entered"))
            .and_then(Json::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let holders = store
            .as_ref()
            .and_then(|value| value.get("holders"))
            .and_then(Json::as_object)
            .cloned()
            .unwrap_or_default();
        *slot = Some(ItemLedgerState { entered, holders });
    }

    fn persist(&self, path: Option<&Path>) -> bool {
        let Some(path) = path else { return true };
        let slot = self.state.lock();
        let state = slot.as_ref();
        let text = json!({
            "schema_version": self.schema_version,
            "entered": state.map(|state| state.entered.clone()).unwrap_or_default(),
            "holders": state.map(|state| state.holders.clone()).unwrap_or_default(),
        })
        .to_string();
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, &text).is_ok() && std::fs::rename(&tmp, path).is_ok()
    }
}

/// What a worn item does: the protection it adds, on the part of the body
/// it is worn on and nowhere else (topside combat.md "How deadly": worn
/// armor protects only the part it is worn on). Any wearable goes in any
/// free equipment slot.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Armor {
    pub amount: f32,
    #[serde(default)]
    pub area: crate::combat::BodyArea,
}

/// The collection of checked-in ItemDefs. Consumers register their
/// content at startup and look defs up by name.
#[derive(Default)]
pub struct ItemRegistry {
    store: DefStore<ItemDef>,
    /// The item categories (topside Decisions 2026-11-23, "There's items
    /// and item categories"; Minecraft's item tags): O(1) category-to-items
    /// set and O(1) item-to-categories index, an item in as many as it fits.
    category_items: FxHashMap<String, FxHashSet<String>>,
    item_categories: FxHashMap<String, Vec<String>>,
}

impl ItemRegistry {
    /// Puts `items` in the category `name` (made on first use), as
    /// Minecraft's tags list their items.
    pub fn categorize(&mut self, name: &str, items: &[&str]) {
        let set = self.category_items.entry(name.to_string()).or_default();
        for &item in items {
            if set.insert(item.to_string()) {
                let cats = self.item_categories.entry(item.to_string()).or_default();
                if !cats.iter().any(|c| c == name) {
                    cats.push(name.to_string());
                }
            }
        }
    }

    /// Whether `item` answers `wanted`: it is that item, or it is in the
    /// category of that name.
    pub fn answers(&self, item: &str, wanted: &str) -> bool {
        item == wanted
            || self
                .category_items
                .get(wanted)
                .is_some_and(|items| items.contains(item))
    }

    /// The categories `item` is in.
    pub fn categories_of(&self, item: &str) -> Vec<&str> {
        self.item_categories
            .get(item)
            .map(|cats| cats.iter().map(String::as_str).collect())
            .unwrap_or_default()
    }

    /// How many of what answers `wanted` (an item or a category) `held`
    /// holds.
    pub fn count_in(&self, held: &Inventory, wanted: &str) -> u32 {
        held.slots
            .iter()
            .flatten()
            .filter(|s| self.answers(&s.item, wanted))
            .map(|s| s.count)
            .sum()
    }

    /// Every def, in the order registered.
    pub fn all(&self) -> &[ItemDef] {
        self.store.all()
    }

    pub fn register(&mut self, def: ItemDef) -> Result<(), String> {
        let name = def.name.clone();
        self.store.insert("item", name, def).map(|_| ())
    }

    pub fn def(&self, name: &str) -> Option<&ItemDef> {
        self.store.get(name)
    }

    pub fn len(&self) -> usize {
        self.store.len()
    }

    pub fn is_empty(&self) -> bool {
        self.store.is_empty()
    }
}

/// One layer an item carries on top of itself (topside design.md "What
/// 2D changes": every item is made in layers, the way Borderlands guns
/// carry their parts). The item is its own first layer; these go over
/// it, each changing both its numbers and how it looks: a melee
/// weapon's head decides the damage its hits land.
///
/// Read from a game's content (topside's content/layers.yaml), a layer
/// names only what it has: left out, it lands no damage of its own and
/// adds nothing.
#[derive(Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayerDef {
    pub name: String,
    /// The slot it goes in; an item takes it only when the item's
    /// `layer_slots` names this slot.
    pub slot: String,
    /// The damage def a hit with this layer on lands, in place of the
    /// item's own. None leaves the item's damage as it is.
    #[serde(default)]
    pub damage: Option<String>,
    /// Added to the item's reach, in metres (a gun's barrel, its sight).
    #[serde(default)]
    pub reach: f32,
    /// Added to the item's spread, in degrees (a barrel, a stock).
    #[serde(default)]
    pub spread_degrees: f32,
    /// Added to the item's seconds between shots (a grip).
    #[serde(default)]
    pub delay: f32,
    /// The picture drawn for this layer, over the item's own.
    #[serde(default)]
    pub picture: Option<String>,
}

/// The collection of checked-in LayerDefs, looked up by name.
#[derive(Default)]
pub struct LayerRegistry {
    store: DefStore<LayerDef>,
}

impl LayerRegistry {
    pub fn all(&self) -> &[LayerDef] {
        self.store.all()
    }

    pub fn register(&mut self, def: LayerDef) -> Result<(), String> {
        let name = def.name.clone();
        self.store.insert("layer", name, def).map(|_| ())
    }

    pub fn def(&self, name: &str) -> Option<&LayerDef> {
        self.store.get(name)
    }
}

/// The quality rolled onto one stack at creation: which tier (index
/// into the game's tier table, best first) and which statistical
/// sibling within it.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct ItemQuality {
    pub tier: usize,
    pub sibling: u64,
}

/// What a note says (topside design.md "The first hour": the note
/// that tells you not to go outside). Written once, read by whoever
/// finds it.
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Note {
    pub text: String,
    pub signed: String,
}

/// A stack of one item. Stacks merge only when item name, quality, AND
/// layers match; a Rare rifle never stacks on a Normal one, a pipe
/// Slot categories for modular assembled devices (Row #45: MD03-MD06).
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum AssemblySlot {
    Frame,
    Power,
    Emitter,
    Conduit,
    Housing,
}

/// Shared part definition attached to an assembled `ItemStack`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PartSpec {
    pub id: String,
    pub label: String,
    pub slot: AssemblySlot,
    pub mass_kg: f32,
    pub cost: i64,
    pub condition: f32,
    pub power_kw: f32,
    pub light_lux: f32,
    pub flow_lpm: f32,
    pub mesh_part: String,
}

impl PartSpec {
    pub fn lamp_frame() -> Self {
        Self {
            id: "lamp_frame".to_string(),
            label: "Lamp Frame".to_string(),
            slot: AssemblySlot::Frame,
            mass_kg: 1.8,
            cost: 12,
            condition: 1.0,
            power_kw: 0.0,
            light_lux: 0.0,
            flow_lpm: 0.0,
            mesh_part: "lamp_frame".to_string(),
        }
    }

    pub fn lamp_bulb() -> Self {
        Self {
            id: "lamp_bulb".to_string(),
            label: "Halogen Bulb".to_string(),
            slot: AssemblySlot::Emitter,
            mass_kg: 0.4,
            cost: 18,
            condition: 1.0,
            power_kw: -0.25,
            light_lux: 420.0,
            flow_lpm: 0.0,
            mesh_part: "lamp_bulb".to_string(),
        }
    }

    pub fn lamp_cell() -> Self {
        Self {
            id: "lamp_cell".to_string(),
            label: "Portable Battery Cell".to_string(),
            slot: AssemblySlot::Power,
            mass_kg: 1.1,
            cost: 24,
            condition: 1.0,
            power_kw: 0.50,
            light_lux: 0.0,
            flow_lpm: 0.0,
            mesh_part: "lamp_cell".to_string(),
        }
    }

    pub fn pump_frame() -> Self {
        Self {
            id: "pump_frame".to_string(),
            label: "Pump Housing".to_string(),
            slot: AssemblySlot::Frame,
            mass_kg: 4.5,
            cost: 28,
            condition: 1.0,
            power_kw: 0.0,
            light_lux: 0.0,
            flow_lpm: 0.0,
            mesh_part: "pump_frame".to_string(),
        }
    }

    pub fn pump_impeller() -> Self {
        Self {
            id: "pump_impeller".to_string(),
            label: "Bronze Impeller".to_string(),
            slot: AssemblySlot::Conduit,
            mass_kg: 2.2,
            cost: 34,
            condition: 1.0,
            power_kw: -0.60,
            light_lux: 0.0,
            flow_lpm: 45.0,
            mesh_part: "pump_impeller".to_string(),
        }
    }

    pub fn pump_cell() -> Self {
        Self {
            id: "pump_cell".to_string(),
            label: "High-Draw Drive Cell".to_string(),
            slot: AssemblySlot::Power,
            mass_kg: 3.0,
            cost: 40,
            condition: 1.0,
            power_kw: 1.00,
            light_lux: 0.0,
            flow_lpm: 0.0,
            mesh_part: "pump_cell".to_string(),
        }
    }
}

/// Failure modes for modular assembly fit checks, attach/detach, and use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssemblyError {
    IncompatibleSlot,
    SlotOccupied,
    SlotEmpty,
    BrokenPart,
    NotOperational,
    InvalidSpec,
}

/// Derived physical and functional stats for an assembled device.
#[derive(Clone, Debug, PartialEq)]
pub struct AssemblySummary {
    pub mass_kg: f32,
    pub total_cost: i64,
    pub condition: f32,
    pub power_kw: f32,
    pub light_lux: f32,
    pub flow_lpm: f32,
    pub operational: bool,
}

/// Modular assembly state carried directly on an `ItemStack`.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct AssembledState {
    pub kind: String,
    pub required_slots: Vec<AssemblySlot>,
    pub parts: Vec<PartSpec>,
    pub active: bool,
}

impl AssembledState {
    pub fn lamp_chassis() -> Self {
        Self {
            kind: "lamp".to_string(),
            required_slots: vec![
                AssemblySlot::Frame,
                AssemblySlot::Power,
                AssemblySlot::Emitter,
            ],
            parts: Vec::new(),
            active: false,
        }
    }

    pub fn pump_chassis() -> Self {
        Self {
            kind: "pump".to_string(),
            required_slots: vec![
                AssemblySlot::Frame,
                AssemblySlot::Power,
                AssemblySlot::Conduit,
            ],
            parts: Vec::new(),
            active: false,
        }
    }

    pub fn fit_check(&self, part: &PartSpec) -> Result<(), AssemblyError> {
        if part.id.is_empty()
            || part.mesh_part.is_empty()
            || !part.mass_kg.is_finite()
            || part.mass_kg <= 0.0
            || part.cost < 0
            || !part.condition.is_finite()
            || !part.power_kw.is_finite()
            || !part.light_lux.is_finite()
            || !part.flow_lpm.is_finite()
        {
            return Err(AssemblyError::InvalidSpec);
        }
        if part.condition <= 0.0 {
            return Err(AssemblyError::BrokenPart);
        }
        if !self.required_slots.contains(&part.slot) {
            return Err(AssemblyError::IncompatibleSlot);
        }
        if self.parts.iter().any(|p| p.slot == part.slot) {
            return Err(AssemblyError::SlotOccupied);
        }
        Ok(())
    }

    pub fn summary(&self) -> AssemblySummary {
        let mass_kg: f32 = self.parts.iter().map(|p| p.mass_kg).sum();
        let total_cost: i64 = self
            .parts
            .iter()
            .fold(0i64, |acc, p| acc.saturating_add(p.cost));
        let condition = if self.parts.is_empty() {
            0.0
        } else {
            self.parts
                .iter()
                .map(|p| p.condition.clamp(0.0, 1.0))
                .fold(1.0f32, f32::min)
        };
        let power_kw: f32 = self.parts.iter().map(|p| p.power_kw).sum();
        let all_required = !self.required_slots.is_empty()
            && self.required_slots.iter().all(|slot| {
                self.parts
                    .iter()
                    .any(|p| p.slot == *slot && p.condition > 0.0)
            });
        let operational = all_required && power_kw >= 0.0 && condition > 0.0;
        let light_lux = if operational {
            self.parts.iter().map(|p| p.light_lux).sum::<f32>() * condition
        } else {
            0.0
        };
        let flow_lpm = if operational {
            self.parts.iter().map(|p| p.flow_lpm).sum::<f32>() * condition
        } else {
            0.0
        };
        AssemblySummary {
            mass_kg,
            total_cost,
            condition,
            power_kw,
            light_lux,
            flow_lpm,
            operational,
        }
    }

    pub fn preview_attach(&self, part: &PartSpec) -> Result<AssemblySummary, AssemblyError> {
        self.fit_check(part)?;
        let mut next = self.clone();
        next.parts.push(part.clone());
        Ok(next.summary())
    }

    pub fn attach_part(&mut self, part: PartSpec) -> Result<AssemblySummary, AssemblyError> {
        self.fit_check(&part)?;
        self.parts.push(part);
        let summary = self.summary();
        self.active = summary.operational;
        Ok(summary)
    }

    pub fn detach_part(
        &mut self,
        slot: AssemblySlot,
    ) -> Result<(PartSpec, AssemblySummary), AssemblyError> {
        let idx = self
            .parts
            .iter()
            .position(|p| p.slot == slot)
            .ok_or(AssemblyError::SlotEmpty)?;
        let removed = self.parts.remove(idx);
        let summary = self.summary();
        self.active = summary.operational;
        Ok((removed, summary))
    }

    pub fn use_assembled(&mut self, wear: f32) -> Result<AssemblySummary, AssemblyError> {
        if !wear.is_finite() || wear < 0.0 {
            return Err(AssemblyError::InvalidSpec);
        }
        if !self.summary().operational {
            self.active = false;
            return Err(AssemblyError::NotOperational);
        }
        for part in &mut self.parts {
            part.condition = (part.condition - wear).max(0.0);
        }
        let summary = self.summary();
        self.active = summary.operational;
        Ok(summary)
    }

    pub fn mesh_parts(&self) -> Vec<&str> {
        self.parts.iter().map(|p| p.mesh_part.as_str()).collect()
    }
}

/// with nails never on a plain pipe. A `Note` item carries its words on
/// the stack.
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct ItemStack {
    pub item: String,
    pub count: u32,
    pub quality: Option<ItemQuality>,
    pub note: Option<Note>,
    /// The layers on this item, by `LayerDef` name, bottom to top, over
    /// the item itself. Set once, when it enters existence.
    pub layers: Vec<String>,
    /// The water in each container of the stack, in litres
    /// (crate::fluid); 0 for everything that holds none.
    #[serde(default)]
    pub litres: f32,
    /// Its affixes (crate::affix), rolled when it entered existence.
    #[serde(default)]
    pub affixes: Vec<crate::affix::Affix>,
    /// The game day it was made on, for spoiling (`spoiled`); a stack
    /// joining another keeps that one's day.
    #[serde(default)]
    pub made_day: f32,
    /// Its sockets and the runes in them (crate::gear), set when it is
    /// found.
    #[serde(default)]
    pub sockets: crate::gear::Sockets,
    #[serde(default)]
    pub lots: crate::universe::recovery::MaterialLots,
    /// Optional modular assembly state for multi-part devices (Row #45).
    #[serde(default)]
    pub assembled: Option<AssembledState>,
}

impl ItemStack {
    /// Contract cargo cannot satisfy a personal need or be offered in trade.
    pub fn available_for_use(&self) -> bool {
        self.count > 0 && !crate::contract_sim::PhysicalDelivery::marked(self)
    }

    pub fn split_off_front(&mut self, qty: u32) -> Self {
        let count = self.count.min(qty);
        let lots = self.lots.take(count);
        self.count -= count;
        Self {
            count,
            lots,
            ..self.clone()
        }
    }

    pub fn discard(&mut self, qty: u32) {
        let count = self.count.min(qty);
        self.lots.take(count);
        self.count -= count;
    }

    pub(crate) fn merge_from(&mut self, source: &mut Self, qty: u32) {
        let moved = qty.min(source.count).min(u32::MAX - self.count);
        if moved == 0 {
            return;
        }
        self.lots.append(self.count, source.lots.take(moved), moved);
        self.count += moved;
        source.count -= moved;
    }

    /// Whether `other` may merge into this stack: containers only when they
    /// hold the same.
    pub fn stacks_with(&self, other: &ItemStack) -> bool {
        self.item == other.item
            && self.note == other.note
            && self.quality == other.quality
            && self.layers == other.layers
            && self.litres == other.litres
            && self.affixes == other.affixes
            && self.sockets == other.sockets
            && self.assembled == other.assembled
    }

    fn can_merge(&self, other: &ItemStack, max_stack: u32) -> bool {
        self.count < max_stack && self.stacks_with(other)
    }
}

/// The one item-creation function. Every stack that enters existence
/// (edge arrival, crafting, harvest, loot spot, test setup) comes
/// from here, with quality rolled from `odds` (cumulative per-mille,
/// best tier first; empty odds means always base quality).
pub fn create(def: &ItemDef, count: u32, odds: &[u64], now: f32, salt: u64) -> ItemStack {
    let quality = quality::roll_tier(odds, now, salt).map(|tier| ItemQuality {
        tier,
        sibling: quality::roll_sibling(def.quality_siblings, now, salt),
    });
    // A container comes into existence empty; whoever makes it with water
    // in it (a store's barrel, a bottle found full) fills it after.
    ItemStack {
        item: def.name.clone(),
        count,
        quality,
        note: None,
        layers: Vec::new(),
        litres: 0.0,
        affixes: Vec::new(),
        made_day: 0.0,
        sockets: Default::default(),
        lots: Default::default(),
        assembled: None,
    }
}

/// Whether food made on `made_day` has spoiled by `today` (game days)
/// when it keeps `keeps_days` (topside design.md "Survival pressures":
/// food spoils over time, so nobody stockpiles forever; Don't Starve's
/// food left too long turns to rot).
pub fn spoiled(stack: &ItemStack, today: f32, keeps_days: f32) -> bool {
    today - stack.made_day >= keeps_days
}

/// Food kept cold ages slower (Project Zomboid's fridge and freezer;
/// topside-town "Everything works": "kept in pantries, fridges and
/// freezers"): over `days` kept, it ages only `1 - slows` of them, so a
/// fridge that slows by 0.75 keeps it four times as long and a freezer
/// that slows by 1 stops it.
pub fn keep_cold(stack: &mut ItemStack, days: f32, slows: f32) {
    stack.made_day += days * slows.clamp(0.0, 1.0);
}

/// The one way an item comes to exist with layers: through `create`,
/// then each named layer put on in order. Refuses a layer that is not
/// registered, a layer the item has no slot for, or a second layer in
/// one slot (a can takes no head, a pipe takes one).
pub fn create_layered(
    def: &ItemDef,
    names: &[String],
    registry: &LayerRegistry,
    count: u32,
    odds: &[u64],
    now: f32,
    salt: u64,
) -> Result<ItemStack, String> {
    let layers = names
        .iter()
        .map(|name| {
            registry
                .def(name)
                .ok_or_else(|| format!("no layer '{name}'"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    for (i, layer) in layers.iter().enumerate() {
        if !def.layer_slots.contains(&layer.slot) {
            return Err(format!(
                "'{}' has no {} for '{}'",
                def.name, layer.slot, layer.name
            ));
        }
        if layers[..i].iter().any(|l| l.slot == layer.slot) {
            return Err(format!("'{}' has one {} only", def.name, layer.slot));
        }
    }
    let mut stack = create(def, count, odds, now, salt);
    stack.layers = layers.iter().map(|l| l.name.clone()).collect();
    Ok(stack)
}

/// One stack's numbers, worked out from its layers: how it fights (None
/// for an item that does not) and the armor it gives worn (None for an
/// item that is not worn).
#[derive(Clone, Debug, PartialEq)]
pub struct Numbers {
    pub combat: Option<CombatStats>,
    pub armor: Option<Armor>,
}

/// The one place an item's numbers are worked out (topside authority.md
/// Layers): its item's own, changed by each of its layers bottom to top
/// (a head's damage in place of the item's own). Every hit reads a
/// weapon's numbers from here and every worn piece's armor.
pub fn numbers_of(def: &ItemDef, stack: &ItemStack, layers: &LayerRegistry) -> Numbers {
    let mut combat = def.combat.clone();
    for layer in stack.layers.iter().filter_map(|name| layers.def(name)) {
        let Some(combat) = combat.as_mut() else {
            break;
        };
        if let Some(damage) = &layer.damage {
            combat.damage = damage.clone();
        }
        combat.reach = (combat.reach + layer.reach).max(0.0);
        combat.spread_degrees = (combat.spread_degrees + layer.spread_degrees).max(0.0);
        combat.delay = (combat.delay + layer.delay).max(0.05);
    }
    // Then its affixes, over its layers.
    for affix in &stack.affixes {
        let Some(combat) = combat.as_mut() else {
            break;
        };
        combat.reach = (combat.reach + affix.reach).max(0.0);
        combat.spread_degrees = (combat.spread_degrees + affix.spread_degrees).max(0.0);
        combat.delay = (combat.delay + affix.delay).max(0.05);
    }
    // A worn piece's armor, with what its affixes add (crate::gear).
    let armor = def.armor.map(|a| Armor {
        amount: (a.amount + stack.affixes.iter().map(|x| x.armor).sum::<f32>()).max(0.0),
        ..a
    });
    Numbers { combat, armor }
}

/// The one way a note comes to exist: a single `Note` item through
/// `create`, with its words. Refuses a def that is not a note.
pub fn write(def: &ItemDef, note: Note, now: f32, salt: u64) -> Result<ItemStack, String> {
    if def.kind != ItemKind::Note {
        return Err(format!("'{}' is not a note", def.name));
    }
    let mut stack = create(def, 1, &[], now, salt);
    stack.note = Some(note);
    Ok(stack)
}

/// Slots holding stacks. The ONE inventory type: the player, NPCs,
/// crates, and stores all carry this.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Inventory {
    pub slots: Vec<Option<ItemStack>>,
}

impl Inventory {
    /// Limit withdrawals before changing either end of a transfer. A full
    /// destination must not rearrange the source or its material history.
    pub fn room_for(&self, stack: &ItemStack, max_stack: u32) -> u32 {
        self.slots.iter().fold(0u32, |total, slot| {
            total.saturating_add(match slot {
                None => max_stack,
                Some(held) if held.stacks_with(stack) => max_stack.saturating_sub(held.count),
                _ => 0,
            })
        })
    }

    pub fn new(slot_count: usize) -> Self {
        Self {
            slots: vec![None; slot_count],
        }
    }

    /// Whether adding this stack can move at least one item.
    pub fn can_accept(&self, stack: &ItemStack, max_stack: u32) -> bool {
        stack.count > 0
            && max_stack > 0
            && self.slots.iter().any(|slot| {
                slot.as_ref()
                    .is_none_or(|held| held.can_merge(stack, max_stack))
            })
    }

    /// Add a stack: top up matching stacks first, then fill empty
    /// slots, splitting at `max_stack`. Returns what did not fit.
    pub fn add(&mut self, mut stack: ItemStack, max_stack: u32) -> Option<ItemStack> {
        if stack.count == 0 {
            return None;
        }
        if max_stack == 0 {
            return Some(stack);
        }
        for slot in self.slots.iter_mut().flatten() {
            if slot.can_merge(&stack, max_stack) {
                let moved = stack.count.min(max_stack - slot.count);
                slot.merge_from(&mut stack, moved);
                if stack.count == 0 {
                    return None;
                }
            }
        }
        for slot in self.slots.iter_mut().filter(|s| s.is_none()) {
            let moved = stack.count.min(max_stack);
            *slot = Some(stack.split_off_front(moved));
            if stack.count == 0 {
                return None;
            }
        }
        Some(stack)
    }

    /// Take up to `count` out of one slot. Returns the taken stack;
    /// the slot keeps any rest.
    pub fn remove(&mut self, slot: usize, count: u32) -> Option<ItemStack> {
        if count == 0 {
            return None;
        }
        let stack = self.slots.get_mut(slot)?.as_mut()?;
        let taken = stack.split_off_front(count);
        if stack.count == 0 {
            self.slots[slot] = None;
        }
        Some(taken)
    }

    /// Take one of `item` from the first slot holding it (a round of
    /// ammo). False when there is none.
    pub fn take_one(&mut self, item: &str) -> bool {
        let Some(slot) = self
            .slots
            .iter()
            .position(|s| s.as_ref().is_some_and(|s| s.item == item))
        else {
            return false;
        };
        self.remove(slot, 1).is_some()
    }

    /// Usable material across the pack and belt. Physical totals including
    /// reserved deliveries remain available through count_of.
    pub fn count_with(&self, other: Option<&Self>, item: &str) -> u32 {
        std::iter::once(self).chain(other).fold(0u32, |sum, bag| {
            sum.saturating_add(crate::universe::trade::available_units(bag, |id| {
                id == item
            }))
        })
    }

    fn plan_cost(
        &self,
        other: Option<&Self>,
        cost: &[(impl AsRef<str>, u32)],
    ) -> Option<crate::universe::trade::Materials> {
        let mut plan = crate::universe::trade::Materials::default();
        for (item, qty) in cost {
            plan.reserve(std::iter::once(self).chain(other), *qty, |id| {
                id == item.as_ref()
            })?;
        }
        Some(plan)
    }

    pub fn affords_with(&self, other: Option<&Self>, cost: &[(impl AsRef<str>, u32)]) -> bool {
        self.plan_cost(other, cost).is_some()
    }

    pub fn pay_with(&mut self, other: Option<&mut Self>, cost: &[(impl AsRef<str>, u32)]) -> bool {
        let Some(plan) = self.plan_cost(other.as_deref(), cost) else {
            return false;
        };
        plan.spend(std::iter::once(self).chain(other));
        true
    }

    pub(crate) fn withdrawal(
        &self,
        other: Option<&Self>,
        item: &str,
        qty: u32,
    ) -> Option<crate::universe::trade::Materials> {
        self.plan_cost(other, &[(item, qty)])
    }

    pub fn take_with(&mut self, other: Option<&mut Self>, item: &str, qty: u32) -> bool {
        self.pay_with(other, &[(item, qty)])
    }

    /// Total count of one item across all slots, any quality.
    pub fn count_of(&self, item: &str) -> u32 {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.item == item)
            .map(|s| s.count)
            .sum()
    }
}

/// Base inventory slots every actor has even with no worn bags or pockets (`OP-Polish 4`).
pub const BASE_INVENTORY_SLOTS: usize = 24;
/// Maximum inventory slots an actor can reach from worn bags, vests, and rigs (`OP-Polish 4`).
pub const MAX_INVENTORY_SLOTS: usize = 48;

/// How many slots an actor's equipment has: one row of plain slots, as
/// Rust's inventory screen shows under the character (topside design.md).
pub const EQUIPMENT_SLOTS: usize = 7;

/// An actor's equipment: the third item holder next to the inventory
/// and the hotbar, each its own thing. One row of plain slots: anything
/// wearable goes in any free slot, one item a slot, no layers.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Equipment {
    slots: [Option<ItemStack>; EQUIPMENT_SLOTS],
}

impl Equipment {
    /// What is worn in slot `i`, if anything.
    pub fn get(&self, i: usize) -> Option<&ItemStack> {
        self.slots.get(i).and_then(|s| s.as_ref())
    }

    /// Every item worn.
    pub fn items(&self) -> impl Iterator<Item = &ItemStack> {
        self.slots.iter().flatten()
    }

    /// The one way an item goes on: into the first free slot. With every
    /// slot full it is handed back.
    pub fn wear(&mut self, stack: ItemStack) -> Result<(), Box<ItemStack>> {
        match self.slots.iter_mut().find(|s| s.is_none()) {
            Some(free) => {
                *free = Some(stack);
                Ok(())
            }
            None => Err(Box::new(stack)),
        }
    }

    /// Take off what is worn in slot `i`, if anything.
    pub fn take_off(&mut self, i: usize) -> Option<ItemStack> {
        self.slots.get_mut(i).and_then(|s| s.take())
    }

    /// Take everything worn, leaving every slot empty.
    pub fn drain_all(&mut self) -> Vec<ItemStack> {
        self.slots.iter_mut().filter_map(|s| s.take()).collect()
    }

    /// Swap what is worn in slot `i` with `other` (a slot of another
    /// holder, dragged on or off). The caller checks that what goes on
    /// is wearable.
    pub fn swap_with(&mut self, i: usize, other: &mut Option<ItemStack>) {
        if let Some(slot) = self.slots.get_mut(i) {
            std::mem::swap(slot, other);
        }
    }

    /// Swap two slots of the row.
    pub fn swap(&mut self, a: usize, b: usize) {
        if a < EQUIPMENT_SLOTS && b < EQUIPMENT_SLOTS {
            self.slots.swap(a, b);
        }
    }

    /// Total bonus inventory slots contributed by all worn equipment items.
    pub fn carry_slots(&self, registry: &ItemRegistry) -> usize {
        self.items()
            .filter_map(|s| registry.def(&s.item))
            .map(|d| d.carry_slots)
            .sum()
    }

    /// Effective slot-based inventory capacity for an actor wearing this gear:
    /// `BASE_INVENTORY_SLOTS + sum(worn.carry_slots)`, clamped to `MAX_INVENTORY_SLOTS`.
    pub fn effective_inventory_slots(&self, registry: &ItemRegistry) -> usize {
        BASE_INVENTORY_SLOTS
            .saturating_add(self.carry_slots(registry))
            .clamp(BASE_INVENTORY_SLOTS, MAX_INVENTORY_SLOTS)
    }
}

impl Inventory {
    /// Resize this inventory to `target_slots` cleanly without silently losing items.
    /// When shrinking, existing stacks are compacted leftward into `0..target_slots`
    /// first, and only stacks that genuinely do not fit are returned as overflow.
    pub fn sync_capacity(&mut self, target_slots: usize) -> Vec<ItemStack> {
        let target = target_slots.max(1);
        if self.slots.len() == target {
            return Vec::new();
        }
        if target > self.slots.len() {
            self.slots.resize(target, None);
            return Vec::new();
        }
        let mut overflow = Vec::new();
        for idx in target..self.slots.len() {
            if let Some(stack) = self.slots[idx].take() {
                if let Some(free) = self.slots[..target].iter_mut().find(|s| s.is_none()) {
                    *free = Some(stack);
                } else {
                    overflow.push(stack);
                }
            }
        }
        self.slots.truncate(target);
        overflow
    }

    /// Take every stack, leaving every slot empty.
    pub fn drain_all(&mut self) -> Vec<ItemStack> {
        self.slots.iter_mut().filter_map(|s| s.take()).collect()
    }

    /// Auto-merge partial stacks up to `max_stack_of` and sort occupied slots alphabetically (`OP-Polish 4`).
    pub fn compact_and_sort(&mut self, max_stack_of: impl Fn(&str) -> u32) {
        let cap = self.slots.len();
        let mut merged: Vec<ItemStack> = Vec::with_capacity(cap);
        for stack in self.drain_all() {
            let mut rem = stack;
            let max = max_stack_of(&rem.item).max(1);
            for dst in &mut merged {
                if rem.count == 0 {
                    break;
                }
                if rem.stacks_with(dst) && dst.count < max {
                    let add = rem.count.min(max - dst.count);
                    dst.merge_from(&mut rem, add);
                }
            }
            if rem.count > 0 {
                merged.push(rem);
            }
        }
        merged.sort_by(|a, b| a.item.cmp(&b.item).then_with(|| b.count.cmp(&a.count)));
        for (slot, stack) in self.slots.iter_mut().zip(merged) {
            *slot = Some(stack);
        }
    }
}

/// Return exact human-readable missing ingredient labels across pockets and optional nearby storage (`OP-Polish 4`).
pub fn missing_recipe_inputs(
    inv: &Inventory,
    nearby: Option<&Inventory>,
    inputs: &[(String, u32)],
) -> Vec<String> {
    let mut missing = Vec::new();
    for (item, need) in inputs {
        let have = inv.count_of(item) + nearby.map_or(0, |n| n.count_of(item));
        if have < *need {
            missing.push(format!("missing {}x {item}", need - have));
        }
    }
    missing
}

/// Atomically consume recipe inputs from pockets first, drawing any remainder from nearby storage (`OP-Polish 4`).
pub fn consume_from_inventory_and_nearby(
    inv: &mut Inventory,
    mut nearby: Option<&mut Inventory>,
    inputs: &[(String, u32)],
) -> bool {
    for (item, need) in inputs {
        let have = inv.count_of(item) + nearby.as_deref().map_or(0, |n| n.count_of(item));
        if have < *need {
            return false;
        }
    }
    for (item, need) in inputs {
        let mut rem = *need;
        while rem > 0 && inv.take_one(item) {
            rem -= 1;
        }
        if let Some(near) = nearby.as_deref_mut() {
            while rem > 0 && near.take_one(item) {
                rem -= 1;
            }
        }
    }
    true
}

/// Everything a dead actor leaves behind: its inventory, its hotbar,
/// and what it wore, in that order, all holders left empty. The
/// consumer puts the list in a box where the body fell.
pub fn loot_all(
    inv: &mut Inventory,
    hotbar: &mut Inventory,
    worn: &mut Equipment,
) -> Vec<ItemStack> {
    let mut loot = inv.drain_all();
    loot.extend(hotbar.drain_all());
    loot.extend(worn.drain_all());
    loot
}

/// Move the stack in `from.slots[from_slot]` onto `to.slots[to_slot]`
/// across two different inventories: merge into a matching stack up
/// to `max_stack`, swap with a different one, or fill an empty slot.
/// The two-inventory twin of [`crate::hud::move_stack`].
pub fn move_between(
    from: &mut Inventory,
    from_slot: usize,
    to: &mut Inventory,
    to_slot: usize,
    max_stack: u32,
) {
    let (Some(src), Some(dst)) = (from.slots.get_mut(from_slot), to.slots.get_mut(to_slot)) else {
        return;
    };
    match (src.as_mut(), dst.as_mut()) {
        (None, _) => {}
        (Some(_), None) => *dst = src.take(),
        (Some(s), Some(d)) if s.stacks_with(d) => {
            let moved = s.count.min(max_stack.saturating_sub(d.count));
            d.merge_from(s, moved);
            if s.count == 0 {
                *src = None;
            }
        }
        _ => std::mem::swap(src, dst),
    }
}

/// Move one slot's stack from one inventory into another; what does
/// not fit stays in the source slot.
pub fn transfer(from: &mut Inventory, to: &mut Inventory, slot: usize, max_stack: u32) {
    let Some(stack) = from.remove(slot, u32::MAX) else {
        return;
    };
    if let Some(rest) = to.add(stack, max_stack) {
        from.slots[slot] = Some(rest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(name: &str) -> ItemDef {
        ItemDef {
            name: name.to_string(),
            description: String::new(),
            unique: false,
            kind: ItemKind::Material,
            max_stack: 10,
            quality_siblings: 3,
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
        }
    }

    fn plain(name: &str, count: u32) -> ItemStack {
        ItemStack {
            item: name.to_string(),
            count,
            quality: None,
            note: None,
            layers: Vec::new(),
            litres: 0.0,
            affixes: Vec::new(),
            made_day: 0.0,
            sockets: Default::default(),
            lots: Default::default(),
            assembled: None,
        }
    }

    #[test]
    fn a_note_is_written_once_and_only_on_a_note_def() {
        let mut paper = def("note");
        paper.kind = ItemKind::Note;
        let note = Note {
            text: "do not go outside".to_string(),
            signed: "M.".to_string(),
        };
        let stack = write(&paper, note.clone(), 0.0, 1).unwrap();
        assert_eq!(stack.count, 1);
        assert_eq!(stack.note, Some(note.clone()));
        assert!(
            write(&def("scrap"), note, 0.0, 1).is_err(),
            "scrap is not a note"
        );
    }

    #[test]
    fn loot_all_empties_every_holder_in_order() {
        let mut inv = Inventory::new(3);
        inv.slots[2] = Some(plain("scrap", 4));
        let mut bar = Inventory::new(2);
        bar.slots[0] = Some(plain("pipe", 1));
        let mut worn = Equipment::default();
        worn.wear(plain("vest", 1)).unwrap();
        let loot = loot_all(&mut inv, &mut bar, &mut worn);
        let names: Vec<&str> = loot.iter().map(|s| s.item.as_str()).collect();
        assert_eq!(names, ["scrap", "pipe", "vest"]);
        assert_eq!(inv.count_of("scrap"), 0);
        assert_eq!(bar.count_of("pipe"), 0);
        assert_eq!(worn.items().count(), 0);
        assert!(
            loot_all(&mut inv, &mut bar, &mut worn).is_empty(),
            "nothing twice"
        );
    }

    #[test]
    fn registry_serves_defs_and_rejects_duplicates() {
        let mut reg = ItemRegistry::default();
        reg.register(def("scrap")).unwrap();
        assert!(reg.def("scrap").is_some());
        assert!(reg.def("gold").is_none());
        assert!(reg.register(def("scrap")).is_err());
    }

    #[test]
    fn equipment_is_a_row_of_plain_slots_any_wearable_in_any() {
        let mut gear = Equipment::default();
        assert_eq!(gear.items().count(), 0);
        // Anything goes in the first free slot, with no layers or areas.
        for i in 0..EQUIPMENT_SLOTS {
            gear.wear(plain(&format!("wearable {i}"), 1)).unwrap();
        }
        assert_eq!(gear.items().count(), EQUIPMENT_SLOTS);
        // Full: the next is handed back.
        assert_eq!(
            gear.wear(plain("one too many", 1)).unwrap_err().item,
            "one too many"
        );
        // Taking one off frees its slot for the next.
        assert_eq!(gear.take_off(2).unwrap().item, "wearable 2");
        assert!(gear.get(2).is_none());
        gear.wear(plain("hat", 1)).unwrap();
        assert_eq!(gear.get(2).unwrap().item, "hat");
    }

    #[test]
    fn adding_tops_up_matching_stacks_before_empty_slots() {
        let mut inv = Inventory::new(3);
        assert!(inv.add(plain("scrap", 7), 10).is_none());
        assert!(inv.add(plain("scrap", 7), 10).is_none());
        assert_eq!(inv.slots[0].as_ref().unwrap().count, 10);
        assert_eq!(inv.slots[1].as_ref().unwrap().count, 4);
        assert_eq!(inv.count_of("scrap"), 14);
    }

    #[test]
    fn different_quality_never_stacks() {
        let mut inv = Inventory::new(2);
        let mut rare = plain("rifle", 1);
        rare.quality = Some(ItemQuality {
            tier: 0,
            sibling: 1,
        });
        inv.add(plain("rifle", 1), 10);
        inv.add(rare, 10);
        assert!(inv.slots[0].is_some() && inv.slots[1].is_some());
    }

    #[test]
    fn full_inventory_returns_the_rest() {
        let mut inv = Inventory::new(1);
        let rest = inv.add(plain("scrap", 15), 10).unwrap();
        assert_eq!(rest.count, 5);
        assert_eq!(inv.count_of("scrap"), 10);
    }

    #[test]
    fn remove_splits_and_empties_slots() {
        let mut inv = Inventory::new(1);
        inv.add(plain("scrap", 10), 10);
        assert_eq!(inv.remove(0, 4).unwrap().count, 4);
        assert_eq!(inv.slots[0].as_ref().unwrap().count, 6);
        assert_eq!(inv.remove(0, 99).unwrap().count, 6);
        assert!(inv.slots[0].is_none());
        assert!(inv.remove(0, 1).is_none());
    }

    #[test]
    fn transfer_moves_a_stack_and_keeps_what_does_not_fit() {
        let mut crate_inv = Inventory::new(1);
        let mut player = Inventory::new(1);
        crate_inv.add(plain("scrap", 10), 10);
        player.add(plain("scrap", 7), 10);
        transfer(&mut crate_inv, &mut player, 0, 10);
        assert_eq!(player.count_of("scrap"), 10);
        assert_eq!(crate_inv.count_of("scrap"), 7);
    }

    #[test]
    fn creation_rolls_quality_once() {
        let d = def("rifle");
        // 1000 per-mille on the first tier: always that tier.
        let sure = create(&d, 1, &[1000], 1.0, 42);
        let q = sure.quality.unwrap();
        assert_eq!(q.tier, 0);
        assert!((1..=3).contains(&q.sibling));
        // Zero odds everywhere: always base quality.
        assert_eq!(create(&d, 1, &[0, 0], 1.0, 42).quality, None);
        assert_eq!(create(&d, 1, &[], 1.0, 42).quality, None);
    }

    #[test]
    fn affixes_change_the_numbers_and_keep_stacks_apart() {
        let pipe = ItemDef {
            kind: ItemKind::Weapon,
            combat: Some(CombatStats {
                damage: "pipe swing".to_string(),
                delay: 0.6,
                reach: 2.0,
                pellets: 1,
                spread_degrees: 0.0,
                ammo: None,
            }),
            ..def("pipe")
        };
        let plain = create(&pipe, 1, &[], 0.0, 1);
        let mut light = plain.clone();
        light.affixes.push(crate::affix::Affix {
            name: "lightweight".to_string(),
            reach: 0.0,
            spread_degrees: 0.0,
            delay: -0.1,
            power: 1.0,
            armor: 0.0,
            health: 0.0,
            speed: 0.0,
            needs: 0.0,
        });
        let layers = LayerRegistry::default();
        let delay = |s: &ItemStack| numbers_of(&pipe, s, &layers).combat.unwrap().delay;
        assert!((delay(&plain) - 0.6).abs() < 1e-5);
        assert!((delay(&light) - 0.5).abs() < 1e-5);
        assert!(!plain.stacks_with(&light));
    }

    #[test]
    fn layers_change_the_numbers_and_only_go_where_the_item_takes_them() {
        use crate::combat::{DamageDef, DamageRegistry, DamageType, Falloff};
        let handle = |name: &str, damage: &str, reach: f32| ItemDef {
            kind: ItemKind::Weapon,
            max_stack: 1,
            combat: Some(CombatStats {
                damage: damage.to_string(),
                delay: 0.6,
                reach,
                pellets: 1,
                spread_degrees: 0.0,
                ammo: None,
            }),
            layer_slots: vec!["head".to_string()],
            breaks_when_struck: false,
            ..def(name)
        };
        let pipe = handle("pipe", "pipe swing", 2.0);
        let wooden = handle("wooden handle", "handle swing", 1.8);
        let pole = handle("long pole", "handle swing", 2.8);
        let mut damage = DamageRegistry::default();
        for (name, amount) in [
            ("pipe swing", 20.0),
            ("handle swing", 15.0),
            ("nail hit", 30.0),
        ] {
            damage
                .register(DamageDef {
                    name: name.to_string(),
                    amount,
                    kind: DamageType::Blunt,
                    knockback: 1.0,
                    ignores_armor: false,
                    self_scale: 0.5,
                    falloff: Falloff::NONE,
                })
                .unwrap();
        }
        let mut layers = LayerRegistry::default();
        let head = |name: &str, damage: &str| LayerDef {
            name: name.to_string(),
            slot: "head".to_string(),
            damage: Some(damage.to_string()),
            reach: 0.0,
            spread_degrees: 0.0,
            delay: 0.0,
            picture: None,
        };
        layers.register(head("nails", "nail hit")).unwrap();
        assert!(layers.register(head("nails", "nail hit")).is_err());
        let nails = "nails".to_string();

        // A pipe with nails hits harder than a plain pipe, at the same reach.
        let plain_pipe = create_layered(&pipe, &[], &layers, 1, &[], 0.0, 1).unwrap();
        let nailed =
            create_layered(&pipe, std::slice::from_ref(&nails), &layers, 1, &[], 0.0, 1).unwrap();
        assert_eq!(nailed.layers, ["nails"]);
        let fights =
            |def: &ItemDef, stack: &ItemStack| numbers_of(def, stack, &layers).combat.unwrap();
        let plain_hit = fights(&pipe, &plain_pipe);
        let nail_hit = fights(&pipe, &nailed);
        let amount = |c: &CombatStats| damage.def(&c.damage).unwrap().amount;
        assert!(amount(&nail_hit) > amount(&plain_hit), "nails hit harder");
        assert_eq!(
            nail_hit.reach, plain_hit.reach,
            "the head does not change reach"
        );
        assert!(
            !nailed.stacks_with(&plain_pipe),
            "a nailed pipe is not a plain pipe"
        );

        // A long pole reaches farther than a wooden handle, the same head on each.
        let on_pole =
            create_layered(&pole, std::slice::from_ref(&nails), &layers, 1, &[], 0.0, 1).unwrap();
        let on_wooden = create_layered(
            &wooden,
            std::slice::from_ref(&nails),
            &layers,
            1,
            &[],
            0.0,
            1,
        )
        .unwrap();
        assert!(fights(&pole, &on_pole).reach > fights(&wooden, &on_wooden).reach);

        // A can is one layer, itself: it takes no head, and a pipe takes one head only.
        let can = def("canned food");
        assert!(
            create_layered(&can, std::slice::from_ref(&nails), &layers, 1, &[], 0.0, 1).is_err()
        );
        assert!(create_layered(&pipe, &[nails.clone(), nails], &layers, 1, &[], 0.0, 1).is_err());
        assert!(
            create_layered(&pipe, &["gold".to_string()], &layers, 1, &[], 0.0, 1).is_err(),
            "no such layer"
        );
        assert_eq!(
            numbers_of(&can, &create(&can, 1, &[], 0.0, 1), &layers).combat,
            None
        );
    }

    #[test]
    fn a_gun_s_parts_change_its_reach_spread_and_speed() {
        let gun = ItemDef {
            kind: ItemKind::Weapon,
            max_stack: 1,
            combat: Some(CombatStats {
                damage: "shotgun pellet".to_string(),
                delay: 1.2,
                reach: 20.0,
                pellets: 6,
                spread_degrees: 10.0,
                ammo: Some("shotgun shell".to_string()),
            }),
            layer_slots: ["barrel", "grip", "stock"].map(String::from).to_vec(),
            breaks_when_struck: false,
            ..def("pipe shotgun")
        };
        let part = |name: &str, slot: &str, reach, spread_degrees, delay| LayerDef {
            name: name.to_string(),
            slot: slot.to_string(),
            damage: None,
            reach,
            spread_degrees,
            delay,
            picture: None,
        };
        let mut layers = LayerRegistry::default();
        for p in [
            part("pipe barrel", "barrel", 20.0, -3.0, 0.0),
            part("short pipe barrel", "barrel", 5.0, 2.0, 0.0),
            part("wooden stock", "stock", 0.0, -2.0, 0.0),
            part("taped grip", "grip", 0.0, 0.0, -0.2),
        ] {
            layers.register(p).unwrap();
        }
        let with = |parts: &[&str]| {
            let names: Vec<String> = parts.iter().map(|p| p.to_string()).collect();
            let stack = create_layered(&gun, &names, &layers, 1, &[], 0.0, 1).unwrap();
            numbers_of(&gun, &stack, &layers).combat.unwrap()
        };
        let long = with(&["pipe barrel"]);
        let short = with(&["short pipe barrel"]);
        assert!(
            short.reach < long.reach && short.spread_degrees > long.spread_degrees,
            "a short barrel reaches less and spreads more"
        );
        assert!(
            with(&["pipe barrel", "wooden stock"]).spread_degrees < long.spread_degrees,
            "a stock narrows the spread"
        );
        assert!(
            with(&["pipe barrel", "taped grip"]).delay < long.delay,
            "a grip fires sooner"
        );
        assert_eq!(
            long.damage, "shotgun pellet",
            "a part without damage keeps the gun's"
        );
    }

    #[test]
    fn lotj_equipment_slot_based_carry_capacity_stats_container_or_both() {
        let mut reg = ItemRegistry::default();
        // 1. Stats-only wearable (helmet: armor, 0 carry_slots)
        let helmet = ItemDef {
            armor: Some(Armor {
                amount: 40.0,
                area: crate::combat::BodyArea::Head,
            }),
            ..def("helmet")
        };
        // 2. Container-only wearable (daypack: no armor, +6 carry_slots)
        let daypack = ItemDef {
            carry_slots: 6,
            ..def("daypack")
        };
        // 3. Hybrid wearable (tactical rig: armor + 8 carry_slots)
        let rig = ItemDef {
            armor: Some(Armor {
                amount: 25.0,
                area: crate::combat::BodyArea::Chest,
            }),
            carry_slots: 8,
            ..def("tactical rig")
        };
        assert!(helmet.is_wearable());
        assert!(daypack.is_wearable());
        assert!(rig.is_wearable());
        assert!(!def("scrap").is_wearable());
        reg.register(helmet.clone()).unwrap();
        reg.register(daypack.clone()).unwrap();
        reg.register(rig.clone()).unwrap();
        reg.register(def("scrap")).unwrap();

        let mut gear = Equipment::default();
        assert_eq!(gear.effective_inventory_slots(&reg), BASE_INVENTORY_SLOTS);

        gear.wear(create(&helmet, 1, &[], 0.0, 1)).unwrap();
        assert_eq!(gear.effective_inventory_slots(&reg), BASE_INVENTORY_SLOTS);

        gear.wear(create(&daypack, 1, &[], 0.0, 2)).unwrap();
        assert_eq!(
            gear.effective_inventory_slots(&reg),
            BASE_INVENTORY_SLOTS + 6
        );

        gear.wear(create(&rig, 1, &[], 0.0, 3)).unwrap();
        assert_eq!(
            gear.effective_inventory_slots(&reg),
            BASE_INVENTORY_SLOTS + 14
        );

        // Grow inventory dynamically, fill BASE + 4 slots, then unequip both bags and verify lossless overflow.
        let mut inv = Inventory::new(BASE_INVENTORY_SLOTS);
        assert!(
            inv.sync_capacity(gear.effective_inventory_slots(&reg))
                .is_empty()
        );
        assert_eq!(inv.slots.len(), BASE_INVENTORY_SLOTS + 14);
        let fill_n = BASE_INVENTORY_SLOTS + 4;
        for (i, slot) in inv.slots.iter_mut().enumerate().take(fill_n) {
            *slot = Some(create(&def("scrap"), 1, &[], 0.0, 100 + i as u64));
        }
        gear.take_off(1);
        gear.take_off(2);
        let overflow = inv.sync_capacity(gear.effective_inventory_slots(&reg));
        assert_eq!(inv.slots.len(), BASE_INVENTORY_SLOTS);
        assert_eq!(overflow.len(), fill_n - BASE_INVENTORY_SLOTS);
    }

    #[test]
    fn op_polish_4_compact_sort_missing_inputs_and_craft_from_nearby_storage() {
        let mut pockets = Inventory::new(6);
        pockets.slots[2] = Some(create(&def("wood"), 2, &[], 0.0, 1));
        pockets.slots[4] = Some(create(&def("scrap"), 1, &[], 0.0, 2));
        pockets.slots[5] = Some(create(&def("wood"), 3, &[], 0.0, 3));
        pockets.compact_and_sort(|_| 20);
        assert_eq!(
            pockets.slots[0]
                .as_ref()
                .map(|s| (s.item.as_str(), s.count)),
            Some(("scrap", 1))
        );
        assert_eq!(
            pockets.slots[1]
                .as_ref()
                .map(|s| (s.item.as_str(), s.count)),
            Some(("wood", 5))
        );
        assert!(pockets.slots[2].is_none());

        let mut chest = Inventory::new(6);
        chest.slots[0] = Some(create(&def("scrap"), 3, &[], 0.0, 4));
        let req = vec![("scrap".to_string(), 3), ("wood".to_string(), 4)];
        assert!(missing_recipe_inputs(&pockets, Some(&chest), &req).is_empty());
        assert_eq!(
            missing_recipe_inputs(&pockets, None, &req),
            vec!["missing 2x scrap".to_string()]
        );
        assert!(consume_from_inventory_and_nearby(
            &mut pockets,
            Some(&mut chest),
            &req
        ));
        assert_eq!(pockets.count_of("scrap"), 0);
        assert_eq!(chest.count_of("scrap"), 1);
        assert_eq!(pockets.count_of("wood"), 1);
    }

    #[test]
    fn row45_lamp_and_pump_assembly_lifecycle_and_serde_roundtrip() {
        let mut lamp_stack = create(&def("lamp"), 1, &[], 0.0, 11);
        lamp_stack.assembled = Some(AssembledState::lamp_chassis());
        let lamp = lamp_stack.assembled.as_mut().expect("lamp chassis");
        assert_eq!(
            lamp.fit_check(&PartSpec::pump_impeller()),
            Err(AssemblyError::IncompatibleSlot)
        );
        let mut broken = PartSpec::lamp_bulb();
        broken.condition = 0.0;
        assert_eq!(lamp.fit_check(&broken), Err(AssemblyError::BrokenPart));

        let s1 = lamp.attach_part(PartSpec::lamp_frame()).expect("frame");
        assert!(!s1.operational);
        assert_eq!(
            lamp.fit_check(&PartSpec::lamp_frame()),
            Err(AssemblyError::SlotOccupied)
        );
        let preview = lamp
            .preview_attach(&PartSpec::lamp_cell())
            .expect("preview cell");
        assert!(!preview.operational);
        assert!(preview.power_kw > 0.0);
        lamp.attach_part(PartSpec::lamp_cell()).expect("cell");
        let preview_full = lamp
            .preview_attach(&PartSpec::lamp_bulb())
            .expect("preview bulb");
        assert!(preview_full.operational && preview_full.light_lux > 400.0);
        let full = lamp.attach_part(PartSpec::lamp_bulb()).expect("bulb");
        assert_eq!(full, preview_full);
        assert_eq!(
            lamp.mesh_parts(),
            vec!["lamp_frame", "lamp_cell", "lamp_bulb"]
        );

        let worn = lamp.use_assembled(0.25).expect("use lamp");
        assert!(worn.operational);
        assert!(worn.light_lux < full.light_lux);
        assert!((worn.condition - 0.75).abs() < 1e-5);

        let json = serde_json::to_string(&lamp_stack).expect("serialize lamp");
        let restored: ItemStack = serde_json::from_str(&json).expect("deserialize lamp");
        assert_eq!(restored, lamp_stack);

        let lamp = lamp_stack.assembled.as_mut().expect("lamp chassis");
        let (removed, after_detach) = lamp
            .detach_part(AssemblySlot::Emitter)
            .expect("detach bulb");
        assert_eq!(removed.id, "lamp_bulb");
        assert!(!after_detach.operational);
        assert_eq!(lamp.use_assembled(0.1), Err(AssemblyError::NotOperational));

        let mut pump_stack = create(&def("pump"), 1, &[], 0.0, 22);
        pump_stack.assembled = Some(AssembledState::pump_chassis());
        let pump = pump_stack.assembled.as_mut().expect("pump chassis");
        assert_eq!(
            pump.fit_check(&PartSpec::lamp_bulb()),
            Err(AssemblyError::IncompatibleSlot)
        );
        pump.attach_part(PartSpec::pump_frame())
            .expect("pump frame");
        pump.attach_part(PartSpec::pump_cell()).expect("pump cell");
        let p_full = pump
            .attach_part(PartSpec::pump_impeller())
            .expect("impeller");
        assert!(p_full.operational && p_full.flow_lpm > 40.0 && p_full.power_kw > 0.0);
        assert_eq!(
            pump.mesh_parts(),
            vec!["pump_frame", "pump_cell", "pump_impeller"]
        );
        let p_worn = pump.use_assembled(0.5).expect("use pump");
        assert!((p_worn.flow_lpm - 22.5).abs() < 1e-4);
        let p_json = serde_json::to_string(&pump_stack).expect("serialize pump");
        let p_restored: ItemStack = serde_json::from_str(&p_json).expect("deserialize pump");
        assert_eq!(p_restored, pump_stack);
    }
}
