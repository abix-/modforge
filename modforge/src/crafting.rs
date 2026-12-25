//! The crafting vocabulary: recipes as DATA. A RecipeDef is one
//! recipe (inputs, output, station, time); the RecipeRegistry holds
//! the checked-in defs. [`craft`] is the ONE function that executes
//! a recipe: checks inputs, removes them, calls item::create for the
//! output with quality rolled at that moment.

use rustc_hash::FxHashMap;

use crate::item::{self, Inventory, ItemRegistry, ItemStack};
use crate::ram_index::DefStore;

/// A station consumes one kind of input, from its actual owner.
#[derive(Clone, Copy, Debug)]
pub enum BatchInput {
    None,
    Farm {
        milk: u32,
        eggs: u32,
    },
    Stock(&'static str, u32),
    Carried(&'static str, u32),
    Brew {
        ingredient: &'static str,
        litres: u32,
        profile: crate::drug_economy::ChemVector,
    },
}

impl BatchInput {
    pub fn farm_order(self) -> Option<crate::ecosystem::FarmSupply> {
        let Self::Farm { milk, eggs } = self else {
            return None;
        };
        Some(crate::ecosystem::FarmSupply {
            milk,
            eggs,
            wool: 0,
            river_fish: 0,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ActivitySpec {
    /// Prepared goods stay distinct from plain stacks and unrelated orders.
    pub serving: Option<&'static str>,
    pub device: Option<&'static str>,
    /// Maximum distance in metres for an attended activity. Machines can run unattended.
    pub radius: Option<f32>,
    pub ticks: u64,
    pub input: BatchInput,
    pub goods: &'static [(&'static str, u32)],
    pub shelf: Option<(&'static str, u32)>,
    pub fee: i64,
    pub treasury: &'static str,
}

/// Persist the citizen separately from the account. Succession can move a
/// household account to another body while an order is running.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Activity<K> {
    #[serde(default)]
    pub served_at: Option<u64>,
    /// The payment stamped on the food never changes when billing moves.
    #[serde(default)]
    pub served_payer: Option<u64>,
    pub recipe: K,
    pub citizen: u64,
    pub account: u64,
    pub site: [i32; 3],
    pub price: i64,
    pub due: u64,
    last_tick: u64,
}

impl<K> Activity<K> {
    pub fn busy(jobs: &[Self], citizen: u64, site: [i32; 3]) -> bool {
        jobs.iter()
            .any(|job| job.citizen == citizen || job.site == site)
    }

    pub fn start(
        recipe: K,
        citizen: u64,
        account: u64,
        site: [i32; 3],
        price: i64,
        now: u64,
        ticks: u64,
    ) -> Self {
        Self {
            recipe,
            citizen,
            account,
            site,
            price,
            due: now.saturating_add(ticks),
            last_tick: now,
            served_at: None,
            served_payer: None,
        }
    }

    pub(crate) fn bill_to(&mut self, account: u64) {
        if self.account == account {
            return;
        }
        if self.served_at.is_some() {
            self.served_payer.get_or_insert(self.account);
        }
        self.account = account;
    }

    /// Called by the simulation clock, never by the render loop.
    pub fn advance(&mut self, now: u64, powered: bool) {
        if !powered {
            self.due = self.due.saturating_add(now.saturating_sub(self.last_tick));
        }
        self.last_tick = now;
    }
}

/// Stage all stacks together. A rejected order leaves the caller's bag intact.
pub fn fill_order(
    staged: Inventory,
    items: &ItemRegistry,
    goods: &[(&str, u32)],
    tick: u64,
) -> Result<Inventory, String> {
    fill_from(
        staged,
        items,
        goods,
        tick,
        crate::world_lifecycle::ResolutionPath::Scavenge,
    )
}

pub fn fill_from(
    staged: Inventory,
    items: &ItemRegistry,
    goods: &[(&str, u32)],
    tick: u64,
    via: crate::world_lifecycle::ResolutionPath,
) -> Result<Inventory, String> {
    fill_labelled(staged, items, goods, tick, via, None)
}

fn fill_labelled(
    mut staged: Inventory,
    items: &ItemRegistry,
    goods: &[(&str, u32)],
    tick: u64,
    via: crate::world_lifecycle::ResolutionPath,
    label: Option<item::Note>,
) -> Result<Inventory, String> {
    for &(id, qty) in goods {
        let def = items
            .def(id)
            .ok_or_else(|| format!("Missing item definition for {id}."))?;
        let mut stack = item::create(def, qty, &[], tick as f32, tick).acquired_by(via);
        stack.note = label.clone();
        if staged.add(stack, def.max_stack).is_some() {
            return Err(format!(
                "Make room for {id} in [Tab], then try again. Nothing was taken."
            ));
        }
    }
    Ok(staged)
}

/// Actor state inspected by [`ActivitySpec::wants_portion`].
#[derive(Clone, Copy)]
pub struct BatchActor<'a> {
    pub account: u64,
    pub hp: &'a crate::combat::Health,
    pub needs: &'a crate::survival::SurvivalStats,
    pub bag: &'a Inventory,
    pub belt: Option<&'a Inventory>,
}

/// Billing and timing context for [`ActivitySpec::prepare`].
#[derive(Clone, Copy, Debug)]
pub struct BatchContext {
    pub account: u64,
    pub price: i64,
    pub tick: u64,
    pub site: [i32; 3],
}

impl ActivitySpec {
    pub const fn service(ticks: u64, fee: i64, treasury: &'static str) -> Self {
        Self {
            serving: None,
            device: None,
            radius: None,
            ticks,
            input: BatchInput::None,
            goods: &[],
            shelf: None,
            fee,
            treasury,
        }
    }

    pub fn powered(&self, town: &crate::universe::UniverseSim) -> bool {
        self.device
            .is_none_or(|device| town.municipal_grid.is_device_powered(device))
    }

    /// Leaving an attended activity cancels it, even if the actor returns before the deadline.
    pub fn advance<K>(
        &self,
        job: &mut Activity<K>,
        now: u64,
        town: &crate::universe::UniverseSim,
        distance_squared: Option<f32>,
    ) -> bool {
        if let Some(radius) = self.radius
            && !distance_squared.is_some_and(|d| d <= radius * radius)
        {
            return false;
        }
        job.advance(now, self.powered(town));
        true
    }

    /// Optional self-service runs only for a useful portion that fits now.
    /// Urgent needs, medical emergencies and assigned work take precedence.
    pub fn wants_portion(
        &self,
        town: &crate::universe::UniverseSim,
        actor: BatchActor<'_>,
        items: &ItemRegistry,
        tick: u64,
        site: [i32; 3],
    ) -> bool {
        let BatchActor {
            account,
            hp,
            needs,
            bag,
            belt,
        } = actor;
        if self.serving.is_none()
            || hp.is_dead()
            || hp.body.bleeding > 0.0
            || self
                .goods
                .iter()
                .any(|(id, _)| bag.count_with(belt, id) > 0)
        {
            return false;
        }
        let useful = match self.input {
            BatchInput::Brew { ingredient, .. } => {
                hp.fraction() < 0.75 && bag.count_with(None, ingredient) > 0
            }
            BatchInput::Farm { .. } => {
                needs.fraction(crate::survival::Need::Hunger) < 0.60
                    && !std::iter::once(bag).chain(belt).any(|pack| {
                        pack.slots.iter().flatten().any(|s| {
                            crate::universe::trade::answers(items, s, crate::survival::Need::Hunger)
                        })
                    })
            }
            _ => false,
        };
        useful
            && self
                .prepare(
                    town,
                    BatchContext {
                        account,
                        price: self.fee,
                        tick,
                        site,
                    },
                    bag,
                    items,
                )
                .is_ok()
    }

    /// Preview and completion use identical checks. Do not hold a cloned bag
    /// across ticks: it would erase anything picked up while the station ran.
    pub fn prepare(
        &self,
        town: &crate::universe::UniverseSim,
        ctx: BatchContext,
        bag: &Inventory,
        items: &ItemRegistry,
    ) -> Result<Inventory, String> {
        self.stage(town, ctx, bag, items)
            .map(|(inventory, _)| inventory)
    }

    fn stage(
        &self,
        town: &crate::universe::UniverseSim,
        ctx: BatchContext,
        bag: &Inventory,
        items: &ItemRegistry,
    ) -> Result<(Inventory, Option<crate::alchemy_brew::AlchemyMastery>), String> {
        let BatchContext {
            account,
            price,
            tick,
            site,
        } = ctx;
        if !self.powered(town) {
            return Err("No power at this station.".into());
        }
        if let Some((key, qty)) = self.shelf
            && town.town_stock.stock_of(key).checked_add(qty).is_none()
        {
            return Err("No room on the shelf.".into());
        }
        if !town.can_purchase(account, price, Some(self.treasury), None) {
            return Err(format!("You need ${price}."));
        }
        let mut staged = bag.clone();
        if let Some(order) = self.input.farm_order()
            && !town.ecosystem.farm_supply.can_supply(&order)
        {
            return Err(format!(
                "Farm supply needs {} milk and {} eggs.",
                order.milk, order.eggs
            ));
        }
        match self.input {
            BatchInput::Stock(key, qty) if town.town_stock.stock_of(key) < qty => {
                return Err("Out of stock. Wait for a delivery.".into());
            }
            BatchInput::Brew {
                ingredient, litres, ..
            } => {
                if !staged.take_with(None, ingredient, 1) {
                    return Err(format!("Bring 1 {ingredient}."));
                }
                if litres == 0
                    || crate::fluid::take_personal_water(&mut staged, items, litres as f32)
                        < litres as f32
                {
                    return Err(format!("Bring {litres} L of water. You keep the bottle."));
                }
            }
            BatchInput::Carried(id, qty) if !staged.take_with(None, id, qty) => {
                return Err(format!("Bring {qty}x {id}."));
            }
            _ => {}
        }
        let (mastery, brew) = if let BatchInput::Brew {
            ingredient,
            profile,
            ..
        } = self.input
        {
            let mut next = town.alchemy_mastery.clone();
            let batch =
                crate::alchemy_brew::synthesize_brew(&[(ingredient, profile)], &mut next, 1)
                    .ok_or("Could not finish the brew.")?;
            (Some(next), Some(batch))
        } else {
            (None, None)
        };
        let label = self.serving.map(|kind| {
            crate::universe::work::Serving::label(kind, account, tick, site, brew.as_ref())
        });
        let filled = fill_labelled(
            staged,
            items,
            self.goods,
            tick,
            crate::world_lifecycle::ResolutionPath::Craft,
            label,
        )?;
        Ok((filled, mastery))
    }

    /// Settle inputs, payment and all outputs together at the powered deadline.
    /// A missing item, changed balance or full pack cancels without a debit.
    pub fn settle<K>(
        &self,
        job: &Activity<K>,
        now: u64,
        town: &mut crate::universe::UniverseSim,
        bag: &mut Inventory,
        items: &ItemRegistry,
        name: &str,
    ) -> Result<(), String> {
        if now < job.due {
            return Err("Still processing.".into());
        }
        let origin = self.serving.map_or(job.site, |kind| {
            crate::universe::work::Serving::origin(&town.supply_history, kind, job.site)
        });
        let (filled, mastery) = self.stage(
            town,
            BatchContext {
                account: job.account,
                price: job.price,
                tick: now,
                site: origin,
            },
            bag,
            items,
        )?;
        let stock = match self.input {
            BatchInput::Stock(key, qty) => Some((key, qty)),
            _ => None,
        };
        // Preparation checked price, till and supplies under this exclusive borrow.
        let pay = |town: &mut crate::universe::UniverseSim| {
            town.purchase(job.account, job.price, Some(self.treasury), stock)
        };
        if let Some(order) = self.input.farm_order() {
            crate::universe::farm::FarmUse {
                site: job.site,
                citizen: job.citizen,
                name,
            }
            .commit(town, &order, now, pay)?;
        } else if !pay(town) {
            return Err("Payment or stock unavailable.".into());
        }
        *bag = filled;
        if let Some(next) = mastery {
            town.alchemy_mastery = next;
        }
        if let Some(kind) = self.serving {
            let portions = self
                .goods
                .iter()
                .fold(0u32, |n, (_, qty)| n.saturating_add(*qty));
            crate::universe::work::Serving::prepared(
                &mut town.supply_history,
                kind,
                job,
                name,
                portions,
            );
        }
        if let Some((key, qty)) = self.shelf {
            town.town_stock.add_stock(key, qty);
        }
        Ok(())
    }
}

/// Advance an existing collection of delayed craft results.
pub fn advance_pending_results<T, Clock: Copy + PartialOrd>(
    jobs: &mut Vec<T>,
    now: Clock,
    timing: impl Fn(&T) -> (Clock, Clock),
    mut try_resolve: impl FnMut(&T, Clock) -> Result<bool, String>,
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
    input_plan(recipe, std::iter::once(inventory), items).is_some()
}

/// Highest inventory index needed, in the order supplied. Zero means the
/// first inventory suffices. Missing materials yield None.
pub fn required_source(
    recipe: &RecipeDef,
    sources: &[&Inventory],
    items: &ItemRegistry,
) -> Option<usize> {
    input_plan(recipe, sources.iter().copied(), items).map(|plan| plan.last_source())
}

/// A worker without permission to drop output needs guaranteed pack space.
/// Count slots freed by the same recipe and never assume a quality merge.
pub(crate) fn fits_after_crafting(
    recipe: &RecipeDef,
    pack: &Inventory,
    belt: &Inventory,
    items: &ItemRegistry,
) -> bool {
    let Some(output) = items.def(&recipe.output.0) else {
        return false;
    };
    if output.max_stack == 0 || recipe.output.1 == 0 {
        return false;
    }
    let Some(plan) = input_plan(recipe, [pack, belt].into_iter(), items) else {
        return false;
    };
    let needed = recipe.output.1.div_ceil(output.max_stack) as usize;
    pack.slots
        .iter()
        .enumerate()
        .filter(|(slot, stack)| {
            stack
                .as_ref()
                .is_none_or(|s| plan.reserved(0, *slot) == s.count)
        })
        .take(needed)
        .count()
        == needed
}

// Exact inputs take precedence over categories. The shared allocation
// accounts for overlapping ingredients across every accessible store.
fn input_plan<'a>(
    recipe: &RecipeDef,
    sources: impl Iterator<Item = &'a Inventory> + Clone,
    items: &ItemRegistry,
) -> Option<crate::universe::trade::Materials> {
    let mut plan = crate::universe::trade::Materials::default();
    for exact in [true, false] {
        for (id, count) in &recipe.inputs {
            if items.def(id).is_some() == exact {
                plan.reserve(sources.clone(), *count, |item| items.answers(item, id))?;
            }
        }
    }
    Some(plan)
}

pub struct Crafted {
    pub overflow: Option<ItemStack>,
    /// Zero for pack only, one for the first extra source, and so on.
    pub last_source: usize,
}

/// Consume from pockets first, then the caller's ordered, accessible storage.
/// On failure no slot changes. Output always goes to pockets or back to the
/// caller for placement in the world.
#[allow(clippy::too_many_arguments)]
pub fn craft_into(
    recipe: &RecipeDef,
    pack: &mut Inventory,
    storage: &mut [&mut Inventory],
    items: &ItemRegistry,
    layers: &item::LayerRegistry,
    quality_odds: &[u64],
    day: f32,
    tick: u64,
) -> Option<Crafted> {
    let limit = items.def(&recipe.output.0)?.max_stack;
    let sources = std::iter::once(&*pack).chain(storage.iter().map(|source| &**source));
    let plan = input_plan(recipe, sources, items)?;
    let last_source = plan.last_source();
    let mut made = prepare_output(recipe, items, layers, quality_odds, tick as f32, tick)?;
    made.made_day = day;
    plan.spend(std::iter::once(&mut *pack).chain(storage.iter_mut().map(|bag| &mut **bag)));
    Some(Crafted {
        overflow: pack.add(made, limit),
        last_source,
    })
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
    let plan = input_plan(recipe, std::iter::once(&*inventory), items)?;
    let made = prepare_output(recipe, items, layers, quality_odds, now, salt)?;
    plan.spend([inventory]);
    Some(made)
}

fn prepare_output(
    recipe: &RecipeDef,
    items: &ItemRegistry,
    layers: &item::LayerRegistry,
    quality_odds: &[u64],
    now: f32,
    salt: u64,
) -> Option<ItemStack> {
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
            StationKind::ChemistryTable => {
                (crate::craft_engine::ProcessKind::FermentDistill, 120.0)
            }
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
    Some(made.acquired_by(crate::world_lifecycle::ResolutionPath::Craft))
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
                lots: Default::default(),
                assembled: None,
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
    fn storage_craft_delivers_output_and_preserves_slot_boundaries() {
        let (items, recipes, mut storage) = setup();
        let recipe = recipes.def("craft knife").unwrap();
        let mut pack = Inventory::new(1);
        pack.slots[0] = storage.remove(0, 2);
        let result = craft_into(
            recipe,
            &mut pack,
            &mut [&mut storage],
            &items,
            &Default::default(),
            &[],
            7.0,
            42,
        )
        .unwrap();
        assert!(result.overflow.is_none());
        assert_eq!(pack.count_of("knife"), 1);
        assert_eq!(pack.slots[0].as_ref().unwrap().made_day, 7.0);
        assert_eq!(storage.count_of("scrap"), 7);
        let full = craft_into(
            recipe,
            &mut pack,
            &mut [&mut storage],
            &items,
            &Default::default(),
            &[],
            7.0,
            43,
        )
        .unwrap();
        assert_eq!(full.overflow.unwrap().item, "knife");
        assert_eq!(storage.count_of("scrap"), 4);
        assert_eq!((pack.slots.len(), storage.slots.len()), (1, 5));
    }

    #[test]
    fn repeated_input_cannot_spend_the_same_units_twice() {
        let (items, recipes, mut pack) = setup();
        let mut recipe = recipes.def("craft knife").unwrap().clone();
        recipe.inputs.push(("scrap".into(), 8));
        assert!(!can_craft(&recipe, &pack, &items));
        assert!(
            craft(
                &recipe,
                &mut pack,
                &items,
                &Default::default(),
                &[],
                0.0,
                42
            )
            .is_none()
        );
        assert_eq!(pack.count_of("scrap"), 10);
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
        assert!(
            craft(
                recipe,
                &mut empty,
                &items,
                &Default::default(),
                &[],
                1.0,
                42
            )
            .is_none()
        );
    }

    #[test]
    fn craft_rolls_quality_on_output() {
        let (items, recipes, mut inv) = setup();
        let recipe = recipes.def("craft knife").unwrap();
        let result = craft(
            recipe,
            &mut inv,
            &items,
            &Default::default(),
            &[1000],
            1.0,
            42,
        )
        .unwrap();
        assert!(result.quality.is_some());
    }

    #[test]
    fn for_station_filters_correctly() {
        let (_, recipes, _) = setup();
        assert_eq!(recipes.for_station(StationKind::CraftingBench).len(), 1);
        assert_eq!(recipes.for_station(StationKind::ChemistryTable).len(), 0);
    }
}
