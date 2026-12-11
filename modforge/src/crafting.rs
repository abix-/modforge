//! The crafting vocabulary: recipes as DATA. A RecipeDef is one
//! recipe (inputs, output, station, time); the RecipeRegistry holds
//! the checked-in defs. [`craft`] is the ONE function that executes
//! a recipe: checks inputs, removes them, calls item::create for the
//! output with quality rolled at that moment.

use rustc_hash::FxHashMap;

use crate::item::{self, Inventory, ItemRegistry, ItemStack};
use crate::ram_index::DefStore;

/// Advance an existing collection of delayed craft results.
pub fn advance_pending_results<T>(
    jobs: &mut Vec<T>,
    now: f32,
    timing: impl Fn(&T) -> (f32, f32),
    mut try_resolve: impl FnMut(&T, f32) -> Result<bool, String>,
    mut on_error: impl FnMut(&T, &str),
    mut cleanup: impl FnMut(T),
) {
    let mut index = 0;
    while index < jobs.len() {
        let (ready_at, deadline) = timing(&jobs[index]);
        if now < ready_at {
            index += 1;
            continue;
        }
        let done = match try_resolve(&jobs[index], now) {
            Ok(resolved) => resolved || now >= deadline,
            Err(error) => {
                on_error(&jobs[index], &error);
                true
            }
        };
        if done {
            cleanup(jobs.remove(index));
        } else {
            index += 1;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub enum StationKind {
    CraftingBench,
    ChemistryTable,
    ElectronicsWorkbench,
    ArmoryBench,
    ResearchStation,
    /// A kitchen's stove, where food is cooked (topside-town "Everything
    /// works": "cooked on stoves").
    Stove,
    /// A furnace, where ore and metal are smelted (Rust's furnace; todo
    /// "Recipes": "smelting is on the stove for now").
    Furnace,
}

/// One recipe as data. Inputs are (item id, count) pairs consumed.
/// Output is the item id and count produced, made with `layers` on it (a
/// handle made with nails in it), none for a simple item.
///
/// Read from a game's content (topside's content/recipes.yaml), a recipe
/// names only what it has: left out, it makes no layers, takes no time,
/// and is tier 1.
///
/// Its `tier` is the least bench tier a group must have to make it
/// (Rust's workbench levels; crate::tech `TechTree::tier`, which has no
/// last tier).
#[derive(Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecipeDef {
    pub name: String,
    pub inputs: Vec<(String, u32)>,
    pub output: (String, u32),
    #[serde(default)]
    pub layers: Vec<String>,
    pub station: StationKind,
    #[serde(default)]
    pub craft_time: f32,
    #[serde(default = "first_tier")]
    pub tier: u32,
}

/// A recipe's tier when its content leaves it out.
fn first_tier() -> u32 {
    1
}

/// The collection of checked-in RecipeDefs. Consumers register their
/// content at startup and look defs up by name or by station.
#[derive(Default)]
pub struct RecipeRegistry {
    store: DefStore<RecipeDef>,
    by_station: FxHashMap<StationKind, Vec<usize>>,
}

impl RecipeRegistry {
    pub fn register(&mut self, def: RecipeDef) -> Result<(), String> {
        let station = def.station;
        let name = def.name.clone();
        let idx = self.store.insert("recipe", name, def)?;
        self.by_station.entry(station).or_default().push(idx);
        Ok(())
    }

    pub fn def(&self, name: &str) -> Option<&RecipeDef> {
        self.store.get(name)
    }

    pub fn for_station(&self, station: StationKind) -> Vec<&RecipeDef> {
        self.by_station
            .get(&station)
            .map(|indices| {
                indices
                    .iter()
                    .filter_map(|&idx| self.store.by_index(idx))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn len(&self) -> usize {
        self.store.len()
    }

    pub fn is_empty(&self) -> bool {
        self.store.is_empty()
    }
}

/// Check whether an inventory has all inputs for a recipe. An input names
/// one item or a category of them (`ItemRegistry::answers`: any fiber,
/// or one kind of it).
pub fn can_craft(recipe: &RecipeDef, inventory: &Inventory, items: &ItemRegistry) -> bool {
    recipe
        .inputs
        .iter()
        .all(|(id, count)| items.count_in(inventory, id) >= *count)
}

/// Execute a recipe: remove inputs from inventory, create the output
/// item stack with quality rolled at this moment, and return it. The
/// caller decides where the output goes (player inventory, world,
/// container). Returns None if inputs are missing.
pub fn craft(
    recipe: &RecipeDef,
    inventory: &mut Inventory,
    items: &ItemRegistry,
    layers: &item::LayerRegistry,
    quality_odds: &[u64],
    now: f32,
    salt: u64,
) -> Option<ItemStack> {
    if !can_craft(recipe, inventory, items) {
        return None;
    }
    // A recipe whose layers do not fit its item makes nothing and takes
    // nothing.
    let output_def = items.def(&recipe.output.0)?;
    let made = item::create_layered(
        output_def,
        &recipe.layers,
        layers,
        recipe.output.1,
        quality_odds,
        now,
        salt,
    )
    .ok()?;
    for (id, count) in &recipe.inputs {
        let mut remaining = *count;
        for slot in 0..inventory.slots.len() {
            if remaining == 0 {
                break;
            }
            if let Some(stack) = &inventory.slots[slot] {
                if items.answers(&stack.item, id) {
                    let take = remaining.min(stack.count);
                    inventory.remove(slot, take);
                    remaining -= take;
                }
            }
        }
    }
    // Run physical thermal/shaping evaluation through unified `craft_engine::run_process` (`Craft-N 1b`).
    let samples: Vec<crate::craft_engine::MaterialSample> = recipe
        .inputs
        .iter()
        .enumerate()
        .map(|(i, (name, _))| {
            crate::craft_engine::MaterialSample::sample_from_origin(
                salt.wrapping_add(i as u64 + 1),
                name,
                "Recipe Stock",
                recipe.tier.max(1),
                0,
            )
        })
        .collect();
    if !samples.is_empty() {
        let (kind, temperature_c) = match recipe.station {
            StationKind::Furnace => (crate::craft_engine::ProcessKind::HeatSmelt, 1100.0),
            StationKind::Stove => (crate::craft_engine::ProcessKind::HeatSmelt, 210.0),
            StationKind::ChemistryTable => (crate::craft_engine::ProcessKind::FermentDistill, 120.0),
            _ => (crate::craft_engine::ProcessKind::ShapeMachine, 80.0),
        };
        let params = crate::craft_engine::ProcessParams {
            kind,
            temperature_c,
            duration_mins: recipe.craft_time.max(5.0),
            tooling: if recipe.tier >= 3 {
                crate::craft_engine::ToolingTier::GridLatheKiln
            } else {
                crate::craft_engine::ToolingTier::BenchJigs
            },
            ventilated: true,
        };
        let _ = crate::craft_engine::run_process(&samples, params, 0, recipe.tier.max(1));
    }
    Some(made)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::{Inventory, ItemDef, ItemKind, ItemRegistry};

    fn setup() -> (ItemRegistry, RecipeRegistry, Inventory) {
        let mut items = ItemRegistry::default();
        items
            .register(ItemDef {
                name: "scrap".to_string(),
                description: String::new(),
                unique: false,
                kind: ItemKind::Material,
                max_stack: 20,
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
            })
            .unwrap();
        items
            .register(ItemDef {
                name: "knife".to_string(),
                description: String::new(),
                unique: false,
                kind: ItemKind::Weapon,
                max_stack: 1,
                quality_siblings: 3,
                combat: Some(crate::item::CombatStats {
                    damage: "knife slash".to_string(),
                    delay: 0.8,
                    reach: 1.5,
                    pellets: 1,
                    spread_degrees: 0.0,
                    ammo: None,
                }),
                food: None,
                storage: None,
                armor: None,
                good_for: Default::default(),
                picture: None,
                layer_slots: Vec::new(),
                breaks_when_struck: false,
                holds_litres: None,
                carry_slots: 0,
            })
            .unwrap();

        let mut recipes = RecipeRegistry::default();
        recipes
            .register(RecipeDef {
                name: "craft knife".to_string(),
                inputs: vec![("scrap".to_string(), 3)],
                output: ("knife".to_string(), 1),
                layers: Vec::new(),
                station: StationKind::CraftingBench,
                craft_time: 2.0,
                tier: 1,
            })
            .unwrap();

        let mut inv = Inventory::new(5);
        inv.add(
            ItemStack {
                item: "scrap".to_string(),
                count: 10,
                quality: None,
                note: None,
                layers: Vec::new(),
                litres: 0.0,
                affixes: Vec::new(),
                made_day: 0.0,
                sockets: Default::default(),
            },
            20,
        );

        (items, recipes, inv)
    }

    #[test]
    fn registry_rejects_duplicates() {
        let mut reg = RecipeRegistry::default();
        let def = RecipeDef {
            name: "test".to_string(),
            inputs: vec![],
            output: ("x".to_string(), 1),
            layers: Vec::new(),
            station: StationKind::CraftingBench,
            craft_time: 1.0,
            tier: 1,
        };
        reg.register(def.clone()).unwrap();
        assert!(reg.register(def).is_err());
    }

    #[test]
    fn can_craft_checks_inputs() {
        let (items, recipes, inv) = setup();
        let recipe = recipes.def("craft knife").unwrap();
        assert!(can_craft(recipe, &inv, &items));

        let empty = Inventory::new(5);
        assert!(!can_craft(recipe, &empty, &items));
    }

    #[test]
    fn craft_consumes_inputs_and_produces_output() {
        let (items, recipes, mut inv) = setup();
        let recipe = recipes.def("craft knife").unwrap();
        let result = craft(recipe, &mut inv, &items, &Default::default(), &[], 1.0, 42).unwrap();
        assert_eq!(result.item, "knife");
        assert_eq!(result.count, 1);
        assert_eq!(inv.count_of("scrap"), 7);
    }

    #[test]
    fn craft_fails_when_inputs_missing() {
        let (items, recipes, _) = setup();
        let recipe = recipes.def("craft knife").unwrap();
        let mut empty = Inventory::new(5);
        assert!(craft(recipe, &mut empty, &items, &Default::default(), &[], 1.0, 42).is_none());
    }

    #[test]
    fn craft_rolls_quality_on_output() {
        let (items, recipes, mut inv) = setup();
        let recipe = recipes.def("craft knife").unwrap();
        let result = craft(recipe, &mut inv, &items, &Default::default(), &[1000], 1.0, 42).unwrap();
        assert!(result.quality.is_some());
    }

    #[test]
    fn for_station_filters_correctly() {
        let (_, recipes, _) = setup();
        assert_eq!(recipes.for_station(StationKind::CraftingBench).len(), 1);
        assert_eq!(recipes.for_station(StationKind::ChemistryTable).len(), 0);
    }
}
