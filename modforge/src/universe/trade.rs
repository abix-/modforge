//! Price by citizen history, settle against the paying account.
use super::UniverseSim;
use crate::item::{Inventory, ItemRegistry};
use crate::memory::{Did, Memory};

/// The citizen owns personal claims. The household pays for collected goods.
#[derive(Clone, Copy)]
pub struct Representative {
    pub account: u64,
    pub citizen: u64,
}

impl Representative {
    /// An autonomous resident must have a personal ID distinct from the household payer.
    pub fn personal_id(citizen: u64, household: u64) -> bool {
        citizen != 0 && citizen != household
    }
}

fn bid_key(citizen: u64) -> String {
    format!("citizen:{citizen}")
}

#[derive(Clone, Copy)]
pub struct AuctionOffer<'a> {
    pub cargo: (&'a str, &'a str),
    pub till: &'a str,
    pub price: i64,
}

/// A quote records physical deductions. Recompute it under exclusive
/// access before accepting an order from any caller.
pub struct FactoryCharge {
    inputs: std::collections::BTreeMap<String, u32>,
    supplier: &'static str,
    balance: i64,
    pub total: i64,
}

impl FactoryCharge {
    pub fn materials(&self) -> impl Iterator<Item = (&str, u32)> {
        self.inputs
            .iter()
            .map(|(key, &count)| (key.as_str(), count))
    }
}

/// A world can issue each site's initial goods once. Removing, moving or
/// emptying the resulting container never restores that right.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct OpeningStock {
    issued: std::collections::BTreeMap<String, std::collections::BTreeSet<u64>>,
    closed: bool,
}

impl OpeningStock {
    /// Older saves already own their containers but have no issue history.
    pub fn legacy() -> Self {
        Self {
            closed: true,
            ..Self::default()
        }
    }

    pub fn claim(&mut self, source: &str, site: u64) -> bool {
        !self.closed
            && self
                .issued
                .entry(source.to_owned())
                .or_default()
                .insert(site)
    }

    pub fn issue<'a>(
        &mut self,
        source: &str,
        site: u64,
        registry: &ItemRegistry,
        goods: impl IntoIterator<Item = &'a str>,
        destination: &mut Inventory,
        tick: u64,
    ) -> bool {
        if self.closed
            || self
                .issued
                .get(source)
                .is_some_and(|sites| sites.contains(&site))
        {
            return false;
        }
        if !Self::supply(registry, goods, destination, tick) {
            return false;
        }
        self.claim(source, site)
    }

    /// Sites already admitted by the world's saved discovery record use
    /// the same placement rules without claiming the site a second time.
    pub fn supply<'a>(
        registry: &ItemRegistry,
        goods: impl IntoIterator<Item = &'a str>,
        destination: &mut Inventory,
        tick: u64,
    ) -> bool {
        let mut staged = destination.clone();
        let mut supplied = false;
        for item in goods {
            let Some(def) = registry.def(item) else {
                return false;
            };
            let stack = crate::item::create(def, 1, &[], tick as f32, tick);
            if staged.add(stack, def.max_stack).is_some() {
                return false;
            }
            supplied = true;
        }
        if !supplied {
            return false;
        }
        *destination = staged;
        true
    }
}

/// Historical throughput, never inventory. Only the stock owner can say
/// what remains. Keep one aggregate per physical site and product.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SupplyHistory(
    std::collections::BTreeMap<String, std::collections::BTreeMap<[i32; 3], SiteTotals>>,
);

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SiteTotals {
    // Signed portions keep their first address across moves and changes of holder.
    #[serde(default)]
    pub(super) origin: Option<[i32; 3]>,
    #[serde(default)]
    pub last_taken: Option<u64>,
    pub supplied: u64,
    pub served: u64,
    pub last_citizen: u64,
    pub last_name: String,
}

impl super::CitizenHistory for SupplyHistory {
    fn relocate(&mut self, change: super::CitizenMove) {
        for row in self.0.values_mut().flat_map(|sites| sites.values_mut()) {
            change.remap(&mut row.last_citizen);
        }
    }
}

pub const FREIGHT_WAREHOUSE: &str = "freight/warehouse";

impl SupplyHistory {
    // Follow the same lot key as saved stock, even if the awning moves.
    pub fn lot(&self, shelf: crate::economy::StoreShelf) -> Option<&SiteTotals> {
        self.at(&shelf.key(), [0; 3])
    }

    pub fn warehouse_freight(&self) -> Option<(u64, &SiteTotals)> {
        let recent = self.latest_withdrawal(FREIGHT_WAREHOUSE)?;
        Some((self.withdrawals(FREIGHT_WAREHOUSE), recent))
    }

    pub fn deliveries(&self, key: &str) -> u64 {
        self.at(key, [0; 3]).map_or(0, |row| row.supplied)
    }

    pub(crate) fn delivered(&mut self, key: &str) {
        // An automated shipment has no new customer.
        let row = self
            .0
            .entry(key.to_owned())
            .or_default()
            .entry([0; 3])
            .or_default();
        row.supplied = row.supplied.saturating_add(1);
    }

    /// Among reachable alternatives a familiar seat, counter or partner
    /// is worth at most a short detour. The next visitor can change it.
    pub fn visit_distance(&self, kind: &str, site: [i32; 3], citizen: u64, metres: f32) -> f32 {
        Self::familiar_distance(
            metres,
            self.at(kind, site)
                .is_some_and(|row| row.last_citizen == citizen && row.served > 0),
        )
    }

    pub(super) fn familiar_distance(metres: f32, familiar: bool) -> f32 {
        if familiar { metres - 2.0 } else { metres }
    }

    pub fn latest_withdrawal(&self, product: &str) -> Option<&SiteTotals> {
        self.0
            .get(product)?
            .values()
            .filter(|row| row.last_taken.is_some())
            .max_by_key(|row| row.last_taken)
    }

    /// Count objects put out, including partial responses. The latest
    /// responder did not necessarily finish the whole incident.
    pub fn fire_work(&self) -> Option<(u64, &SiteTotals)> {
        let sites = self.0.get("fire response")?;
        let latest = sites.values().max_by_key(|row| row.last_taken)?;
        Some((self.withdrawals("fire response"), latest))
    }

    pub(super) fn move_preparations(&mut self, product: &str, moves: &[([i32; 3], [i32; 3])]) {
        let rows = self.0.entry(product.to_owned()).or_default();
        // Include an unused chair when it trades places with a used chair.
        // Otherwise their next portions would share the same original address.
        for &(from, _) in moves {
            rows.entry(from).or_default().origin.get_or_insert(from);
        }
        super::harvest::move_sites(rows, moves, |site| site);
    }

    pub fn relocate(&mut self, product: &str, moves: &[([i32; 3], [i32; 3])]) {
        let Some(rows) = self.0.get_mut(product) else {
            return;
        };
        super::harvest::move_sites(rows, moves, |site| site);
    }

    pub fn completed_at(&self, activity: &str, site: [i32; 3], citizen: u64, tick: u64) -> bool {
        self.at(activity, site).is_some_and(|row| {
            row.last_citizen == citizen && row.last_taken == Some(tick) && row.served > 0
        })
    }

    pub fn at(&self, shelf: &str, site: [i32; 3]) -> Option<&SiteTotals> {
        self.0.get(shelf)?.get(&site)
    }

    pub fn record(
        &mut self,
        shelf: &str,
        site: [i32; 3],
        citizen: u64,
        name: &str,
        supplied: u32,
        served: u32,
    ) -> &mut SiteTotals {
        let row = self
            .0
            .entry(shelf.to_owned())
            .or_default()
            .entry(site)
            .or_default();
        row.supplied = row.supplied.saturating_add(u64::from(supplied));
        row.served = row.served.saturating_add(u64::from(served));
        row.last_citizen = citizen;
        name.clone_into(&mut row.last_name);
        row
    }
}

pub struct Visit {
    pub shelf: crate::economy::StoreShelf,
    pub site: [i32; 3],
    pub citizen: u64,
    pub account: u64,
}

impl Visit {
    fn current(&self, town: &UniverseSim) -> bool {
        town.npc_finances.represents_worker(Representative {
            account: self.account,
            citizen: self.citizen,
        })
    }

    /// The physical shelf and customer come from this visit, never a pooled
    /// product label. Publish the service only after the whole basket commits.
    fn shop(
        &self,
        town: &mut UniverseSim,
        basket: (&str, i64, &[(&str, u32)]),
        bag: &mut Inventory,
        items: &ItemRegistry,
        tick: u64,
    ) -> Result<String, String> {
        let (till, price, goods) = basket;
        if !self.current(town) {
            return Err("Customer changed. No charge.".into());
        }
        let key = self.shelf.key();
        let sale = Sale {
            price,
            till: Some(till),
            stock: Some((&key, 1)),
            goods,
        };
        town.buy_goods(self.account, sale, bag, items, tick)?;
        Ok(key)
    }

    /// Goods and any accompanying treatment belong to the same visitor.
    /// Failed sales cannot grant treatment, skills or a purchase memory.
    pub fn buy(
        self,
        town: &mut UniverseSim,
        purchase: VisitPurchase<'_>,
        bag: &mut Inventory,
        person: &mut crate::persona::Persona,
        health: &mut crate::combat::Health,
    ) -> Result<(), String> {
        let VisitPurchase {
            till,
            price,
            goods,
            items,
            tick,
            household,
            care,
        } = purchase;
        if health.is_dead() || goods.is_empty() {
            return Err("Purchase unavailable.".into());
        }
        let (citizen, account) = (self.citizen, self.account);
        let key = self.shop(town, (till, price, goods), bag, items, tick)?;
        town.supply_history
            .record(&key, [0; 3], citizen, &person.profile.name, 0, 1)
            .last_taken = Some(tick);
        if let Some(care) = care {
            town.apply_care(
                care,
                super::service::CareRecipient {
                    citizen,
                    account,
                    household,
                    tick,
                },
                person,
                Some(health),
            );
        }
        for &(id, count) in goods {
            person
                .memory
                .did(Did::Done(format!("bought {count}x {id}")), tick);
        }
        Ok(())
    }

    fn served(self, town: &mut UniverseSim, name: &str) {
        town.supply_history
            .record(self.shelf.product, self.site, self.citizen, name, 0, 1);
    }
}

#[derive(Clone, Copy)]
pub enum Pricing {
    Fixed,
    Neighbor,
    MarketInput(&'static str, u32),
}

impl Pricing {
    pub fn quote(self, town: &UniverseSim, citizen: u64, base: i64) -> i64 {
        let cost = match self {
            Self::Fixed => return base,
            Self::Neighbor => base,
            Self::MarketInput(good, units) => {
                town.economy.market.price_with_input(base, good, units)
            }
        };
        Self::station_price(cost, town.service_count(citizen) > 0)
    }

    pub fn station_price(cost: i64, grateful: bool) -> i64 {
        if cost <= 0 {
            return 0;
        }
        if grateful {
            (cost as f32 * 0.85).round().max(1.0) as i64
        } else {
            cost
        }
    }
}

#[derive(Clone, Copy)]
pub struct StreetTerms {
    pub discounted: bool,
    pub shortage: bool,
    multiplier: f32,
}

impl StreetTerms {
    pub fn price(self, base: i64) -> i64 {
        let current = base as f32 * self.multiplier;
        let paid = if self.discounted {
            current * 0.90
        } else {
            current
        };
        paid.round().max(5.0) as i64
    }
}

pub struct Sale<'a> {
    pub price: i64,
    pub till: Option<&'a str>,
    pub stock: Option<(&'a str, u32)>,
    pub goods: &'a [(&'a str, u32)],
}

impl Sale<'_> {
    /// The same preflight serves a trip decision and the final purchase.
    pub fn stage(
        &self,
        town: &UniverseSim,
        account: u64,
        bag: &Inventory,
        items: &ItemRegistry,
        tick: u64,
    ) -> Result<Option<Inventory>, String> {
        self.check(town, account)?;
        if self.goods.is_empty() {
            return Ok(None);
        }
        use crate::world_lifecycle::ResolutionPath;
        let via = if self.price > 0 {
            ResolutionPath::Buy
        } else {
            ResolutionPath::Scavenge
        };
        crate::crafting::fill_from(bag.clone(), items, self.goods, tick, via).map(Some)
    }

    /// Planning and arrival consult the live lot, buyer, till and shelf.
    /// No stock is reserved until the buyer's full pack has been staged.
    pub fn check(&self, town: &UniverseSim, account: u64) -> Result<(), &'static str> {
        if let Some((shelf, units)) = self.stock
            && let Some(item) = town.town_stock.counter_product(shelf)
            && self.goods != [(item, units)]
        {
            return Err("Counter product changed. No charge.");
        }
        if !town.can_purchase(account, self.price, self.till, self.stock) {
            return Err("This sale is no longer available. No charge.");
        }
        Ok(())
    }
}

/// A kitchen draws one portion from the best stocked eligible shelf.
/// Planning reads the same live shelves as service. A route is not a claim.
#[derive(Clone, Copy)]
pub struct Kitchen {
    pub sources: &'static [&'static str],
    pub meal: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IngredientOffer {
    pub item: &'static str,
    pub payment: i64,
    pub batch: Option<MealBatch>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MealBatch {
    pub partner: &'static str,
    pub litres: u32,
    pub portions: u32,
}

/// The arriving item goes directly into the pot. The other ingredient
/// must still be free on the shelf when the supplier arrives.
#[derive(Clone, Copy)]
pub struct MealRecipe {
    pub pairs: &'static [(&'static str, &'static str)],
    pub litres: u32,
    pub portions: u32,
}

impl MealRecipe {
    fn batch(
        self,
        town: &UniverseSim,
        pending: &super::work::PendingInputs,
        item: &str,
    ) -> Option<MealBatch> {
        let stock = &town.town_stock;
        if self.litres == 0
            || self.portions == 0
            || !town.water_pump_online()
            || stock.pool_of(super::water::WELL) < self.litres
            || stock
                .stock_of(Kitchen::BATCH)
                .checked_add(self.portions)
                .is_none()
        {
            return None;
        }
        self.pairs.iter().find_map(|&(a, b)| {
            let partner = if item == a {
                b
            } else if item == b {
                a
            } else {
                return None;
            };
            (partner != item && pending.stock(stock, partner) > 0).then_some(MealBatch {
                partner,
                litres: self.litres,
                portions: self.portions,
            })
        })
    }
}

#[derive(Clone, Copy)]
pub struct KitchenBuyer {
    pub kitchen: Kitchen,
    pub recipe: MealRecipe,
    pub till: &'static str,
    pub prices: &'static [(&'static str, i64)],
}

impl KitchenBuyer {
    /// A public request and the arriving seller see the same kitchen, till
    /// and reservations. A request by itself never holds an ingredient.
    fn request(
        self,
        town: &UniverseSim,
        pending: &super::work::PendingInputs,
        item: &'static str,
    ) -> Option<(IngredientOffer, Intake)> {
        if !self.kitchen.sources.contains(&item) || self.kitchen.source(town, pending).is_some() {
            return None;
        }
        let &(_, payment) = self.prices.iter().find(|&&(key, _)| key == item)?;
        let order = Intake::requested(item, 1, payment)?;
        if !order.available(town, self.till) {
            return None;
        }
        let batch = self.recipe.batch(town, pending, item);
        Some((
            IngredientOffer {
                item,
                payment,
                batch,
            },
            order,
        ))
    }

    pub fn demand(
        self,
        town: &UniverseSim,
        pending: &super::work::PendingInputs,
        item: &'static str,
    ) -> Option<IngredientOffer> {
        self.request(town, pending, item).map(|(offer, _)| offer)
    }

    fn order(
        self,
        town: &UniverseSim,
        pending: &super::work::PendingInputs,
        seller: Representative,
        bag: &Inventory,
    ) -> Option<(IngredientOffer, usize, Intake)> {
        if !town.npc_finances.represents_worker(seller) {
            return None;
        }
        self.prices.iter().find_map(|&(item, _)| {
            let slot = Kitchen::loose(bag, item)?;
            let (offer, order) = self.request(town, pending, item)?;
            Some((offer, slot, order))
        })
    }

    pub fn quote(
        self,
        town: &UniverseSim,
        pending: &super::work::PendingInputs,
        seller: Representative,
        bag: &Inventory,
    ) -> Option<IngredientOffer> {
        self.order(town, pending, seller, bag)
            .map(|(offer, ..)| offer)
    }

    pub fn supply(
        self,
        town: &mut UniverseSim,
        pending: &super::work::PendingInputs,
        delivery: SupplyDelivery<'_>,
        bag: &mut Inventory,
    ) -> bool {
        let SupplyDelivery {
            seller,
            name,
            site,
            shown,
            tick,
        } = delivery;
        let Some((offer, slot, order)) = self.order(town, pending, seller, bag) else {
            return false;
        };
        if offer != shown {
            return false;
        }
        let mut remaining = bag.clone();
        if remaining.remove(slot, 1).is_none()
            || !town.pay_from_treasury(self.till, seller.account, offer.payment)
        {
            return false;
        }
        *bag = remaining;
        if let Some(batch) = offer.batch {
            // The quote above checked stock, capacity and water under this
            // exclusive borrow. Payment only touches the two cash balances.
            let stock = &mut town.town_stock;
            let market = &mut town.economy.market;
            let used = stock.take_stock(batch.partner, 1);
            let drawn = stock.harvest_pool(super::water::WELL, batch.litres);
            debug_assert!(used && drawn == batch.litres);
            market.record_supply(offer.item, 1);
            for input in [offer.item, batch.partner] {
                stock.record_use(market, input, 1);
            }
            stock.add_stock(Kitchen::BATCH, batch.portions);
            town.supply_history
                .record(
                    &Self::receipt(Kitchen::BATCH),
                    site,
                    seller.citizen,
                    name,
                    batch.portions,
                    0,
                )
                .last_taken = Some(tick);
            town.supply_history
                .record(Self::WATER, site, seller.citizen, name, 0, batch.litres)
                .last_taken = Some(tick);
        } else {
            order.receive(town);
        }
        town.supply_history
            .record(&Self::receipt(offer.item), site, seller.citizen, name, 1, 0)
            .last_taken = Some(tick);
        true
    }

    pub const WATER: &'static str = "kitchen water";

    fn receipt(item: &str) -> String {
        format!("kitchen input/{item}")
    }

    pub fn supplier<'a>(history: &'a SupplyHistory, item: &str) -> Option<&'a SiteTotals> {
        history.latest_withdrawal(&Self::receipt(item))
    }

    /// Stock is pooled. Only show a meal recorded after the latest supply.
    pub fn served_since<'a>(
        history: &'a SupplyHistory,
        item: &str,
        supply: &SiteTotals,
    ) -> Option<&'a SiteTotals> {
        history
            .latest_withdrawal(&format!("kitchen used/{item}"))
            .filter(|meal| meal.last_taken > supply.last_taken)
    }
}

impl Kitchen {
    pub const BATCH: &'static str = "shared portions";
    const SHARED: &'static str = "kitchen/shared";

    pub fn shared_meals(history: &SupplyHistory) -> Option<(u64, &SiteTotals)> {
        Some((
            history.withdrawals(Self::SHARED),
            history.latest_withdrawal(Self::SHARED)?,
        ))
    }

    fn loose(bag: &Inventory, item: &str) -> Option<usize> {
        bag.slots.iter().position(|s| {
            s.as_ref().is_some_and(|s| {
                s.item == item && s.available_for_use() && super::work::Serving::read(s).is_none()
            })
        })
    }

    /// Home cooking uses loose ingredients. Never cook a courier's parcel
    /// or turn an already prepared serving into a different meal.
    pub fn ingredient(
        self,
        belt: &Inventory,
        bag: &Inventory,
    ) -> Option<(&'static str, bool, usize)> {
        self.sources.iter().find_map(|&item| {
            [(true, belt), (false, bag)]
                .into_iter()
                .find_map(|(on_belt, inv)| {
                    let slot = Self::loose(inv, item)?;
                    Some((item, on_belt, slot))
                })
        })
    }

    pub fn cook(
        self,
        powered: bool,
        belt: &mut Inventory,
        bag: &mut Inventory,
        person: &mut crate::persona::Persona,
        hunger: f32,
        tick: u64,
    ) -> Option<f32> {
        if !powered || hunger <= 0.0 || person.needs.hunger >= crate::survival::FULL {
            return None;
        }
        let (_, on_belt, slot) = self.ingredient(belt, bag)?;
        let source = if on_belt { belt } else { bag };
        source.remove(slot, 1)?;
        let before = person.needs.hunger;
        person.needs.add_need(crate::survival::Need::Hunger, hunger);
        person.memory.did(Did::Ate(self.meal.into()), tick);
        Some(person.needs.hunger - before)
    }

    /// The selected input and total portions both exclude active orders.
    pub fn portions(
        self,
        town: &UniverseSim,
        pending: &super::work::PendingInputs,
    ) -> Option<(&'static str, u32)> {
        let mut best = 0;
        let mut total = 0_u32;
        let mut source = None;
        for &key in self.sources {
            let free = pending.stock(&town.town_stock, key);
            total = total.saturating_add(free);
            if free > 0 && free >= best {
                source = Some(key);
                best = free;
            }
        }
        source.map(|key| (key, total))
    }

    pub fn source(
        self,
        town: &UniverseSim,
        pending: &super::work::PendingInputs,
    ) -> Option<&'static str> {
        self.portions(town, pending).map(|(key, _)| key)
    }

    pub fn serve(
        self,
        town: &mut UniverseSim,
        pending: &super::work::PendingInputs,
        service: KitchenService<'_>,
        person: &mut crate::persona::Persona,
        hp: Option<&mut crate::combat::Health>,
    ) -> bool {
        let KitchenService {
            eater,
            site,
            tick,
            price,
            till,
            care,
            household,
        } = service;
        if !town.npc_finances.represents_worker(eater) {
            return false;
        }
        if price == 0 && person.needs.hunger >= crate::brain::NEED_LINE {
            return false;
        }
        let Some(key) = self.source(town, pending) else {
            return false;
        };
        if !town.purchase(eater.account, price, till, Some((key, 1))) {
            return false;
        }
        town.apply_care(
            care,
            super::service::CareRecipient {
                citizen: eater.citizen,
                account: eater.account,
                household,
                tick,
            },
            person,
            hp,
        );
        person.memory.did(Did::Ate(self.meal.into()), tick);
        town.supply_history
            .record(key, site, eater.citizen, &person.profile.name, 0, 1)
            .last_taken = Some(tick);
        if KitchenBuyer::supplier(&town.supply_history, key).is_some() {
            town.supply_history
                .record(
                    &format!("kitchen used/{key}"),
                    site,
                    eater.citizen,
                    &person.profile.name,
                    0,
                    1,
                )
                .last_taken = Some(tick);
        }
        town.supply_history
            .record(self.meal, site, eater.citizen, &person.profile.name, 0, 1)
            .last_taken = Some(tick);
        if price == 0 {
            town.supply_history
                .record(
                    Self::SHARED,
                    site,
                    eater.citizen,
                    &person.profile.name,
                    0,
                    1,
                )
                .last_taken = Some(tick);
        }
        true
    }
}

/// Compare the actual output of a purchase or harvest against the
/// outstanding need. Prefer a complete supply over a partial trip.
#[derive(Clone, Copy)]
pub struct SupplyOffer {
    pub amount: u32,
    pub price: i64,
}

impl SupplyOffer {
    pub fn for_item(goods: &[(&str, u32)], item: &str, price: i64) -> Option<Self> {
        let amount = goods
            .iter()
            .filter(|(id, _)| *id == item)
            .fold(0_u32, |sum, (_, n)| sum.saturating_add(*n));
        (amount > 0).then_some(Self { amount, price })
    }

    pub fn rank(self, missing: u32, preferred: bool) -> (u32, bool, i64) {
        (missing.saturating_sub(self.amount), !preferred, self.price)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meal {
    Purchase,
    Shoplift,
    Community,
}

/// A working tap needs neither a transaction nor a stocked shelf. A
/// community portion restores hunger only. Recompute before settlement.
#[derive(Clone, Copy)]
pub struct CounterService {
    pub tap: bool,
    pub meal: Option<Meal>,
}

impl CounterService {
    pub fn available(
        town: Option<&UniverseSim>,
        shelf: crate::economy::StoreShelf,
        tap: bool,
        authorized: Option<Meal>,
    ) -> Self {
        let meal =
            authorized.filter(|_| town.is_some_and(|t| t.town_stock.stock_of(&shelf.key()) > 0));
        Self { tap, meal }
    }

    pub fn offers(self, need: crate::survival::Need) -> bool {
        use crate::survival::Need;
        match need {
            Need::Thirst => self.tap || matches!(self.meal, Some(Meal::Purchase | Meal::Shoplift)),
            Need::Hunger => self.meal.is_some(),
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Hot,
    Plate,
    Packed,
    Community,
    Shoplift,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Menu {
    pub primary: Order,
    pub alternate: Option<Order>,
    account: u64,
    autonomous: bool,
    hot: i64,
    basic: i64,
}

impl Menu {
    pub fn price(self, order: Order) -> i64 {
        match order {
            Order::Hot => self.hot,
            Order::Plate | Order::Packed => self.basic,
            Order::Community | Order::Shoplift => 0,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Counter {
    pub cost: i64,
    pub till: &'static str,
    pub household: u64,
    pub theft_threshold: f32,
}

impl Counter {
    /// Approval to spend belongs to the controller. Product prices and
    /// outcomes are independent of who controls the citizen.
    pub fn menu(
        self,
        town: &UniverseSim,
        account: u64,
        terms: StreetTerms,
        needs: DinerNeeds,
    ) -> Option<Menu> {
        let DinerNeeds {
            hungry,
            thirsty,
            injured,
            autonomous,
        } = needs;
        let cash = town.npc_finances.cash_of(account);
        let hot = terms
            .price(crate::npc_finances::ShopKind::Diner.service_price(&town.economy.market.prices));
        let basic = self.cost;
        let choice = self.choice(town, account, autonomous)?;
        let (primary, alternate) = match choice {
            Meal::Community if hungry => (Order::Community, None),
            Meal::Community => return None,
            Meal::Shoplift => (Order::Shoplift, None),
            Meal::Purchase if cash >= hot && (injured || (hungry && thirsty)) => {
                (Order::Hot, Some(Order::Plate))
            }
            Meal::Purchase if cash >= hot && (hungry || thirsty) => {
                (Order::Plate, Some(Order::Hot))
            }
            Meal::Purchase if cash >= hot => (Order::Hot, Some(Order::Packed)),
            Meal::Purchase => (Order::Plate, Some(Order::Packed)),
        };
        Some(Menu {
            primary,
            alternate,
            hot,
            basic,
            account,
            autonomous: autonomous.is_some(),
        })
    }

    fn choice(self, town: &UniverseSim, account: u64, autonomous: Option<f32>) -> Option<Meal> {
        let payer = town.npc_finances.worker(account)?;
        if autonomous.is_some() {
            if account == self.household || !payer.autonomous() {
                return None;
            }
        } else if account != self.household {
            return None;
        }
        Some(if payer.cash >= self.cost {
            Meal::Purchase
        } else if autonomous.is_some_and(|f| f > self.theft_threshold) {
            Meal::Shoplift
        } else {
            Meal::Community
        })
    }

    pub fn decide(self, town: &UniverseSim, account: u64, ferocity: f32) -> Option<Meal> {
        self.choice(town, account, Some(ferocity))
    }

    fn paid(self, town: &mut UniverseSim, account: u64) {
        town.npc_finances.add_pleasure_fraction(account, 0.04);
    }

    pub fn pack(self, town: &mut UniverseSim, order: PackedOrder<'_>, bag: &mut Inventory) -> bool {
        let PackedOrder {
            visit,
            name,
            goods,
            items,
            tick,
        } = order;
        let autonomous = (visit.account != self.household).then_some(0.0);
        if goods.is_empty() || self.choice(town, visit.account, autonomous) != Some(Meal::Purchase)
        {
            return false;
        }
        if visit
            .shop(town, (self.till, self.cost, goods), bag, items, tick)
            .is_err()
        {
            return false;
        }
        self.paid(town, visit.account);
        visit.served(town, name);
        true
    }

    fn purchase(self, town: &mut UniverseSim, account: u64, shelf: &str) -> bool {
        if !town.purchase(account, self.cost, Some(self.till), Some((shelf, 1))) {
            return false;
        }
        self.paid(town, account);
        true
    }

    pub fn purchase_autonomous(self, town: &mut UniverseSim, account: u64, shelf: &str) -> bool {
        self.decide(town, account, 0.0) == Some(Meal::Purchase)
            && self.purchase(town, account, shelf)
    }

    /// Re-evaluate at the counter. Community food cannot answer thirst.
    pub fn serve(
        self,
        town: &mut UniverseSim,
        req: DinerOrder,
        person: &mut crate::persona::Persona,
        hp: Option<&mut crate::combat::Health>,
    ) -> Option<Order> {
        let DinerOrder {
            visit,
            tick,
            menu,
            order,
            hungry,
            thirsty,
        } = req;
        use crate::survival::Need;
        if !visit.current(town) {
            return None;
        }
        let Visit {
            citizen,
            account,
            shelf,
            ..
        } = visit;
        let key = shelf.key();
        let shelf = key.as_str();
        if account != menu.account || (menu.primary != order && menu.alternate != Some(order)) {
            return None;
        }
        let autonomous = menu
            .autonomous
            .then(|| person.personality.get(crate::actor::Axis::Ferocity));
        let required = match order {
            Order::Community if hungry => Meal::Community,
            Order::Shoplift if hungry || thirsty => Meal::Shoplift,
            Order::Hot | Order::Plate => Meal::Purchase,
            _ => return None,
        };
        if self.choice(town, account, autonomous) != Some(required) {
            return None;
        }
        if order == Order::Hot {
            if !town.purchase(account, menu.hot, Some(self.till), Some((shelf, 1))) {
                return None;
            }
            let care = super::service::Care {
                pleasure_add: 0.20,
                hunger_add: 45.0,
                thirst_add: 40.0,
                heal_hp: 25.0,
                ..Default::default()
            };
            town.apply_care(
                &care,
                super::service::CareRecipient {
                    citizen,
                    account,
                    household: self.household,
                    tick,
                },
                person,
                hp,
            );
            person.memory.did(Did::Ate("hot meal".into()), tick);
            visit.served(town, &person.profile.name);
            return Some(order);
        }
        let paid = order == Order::Plate;
        let hungry = paid || hungry;
        let thirsty = paid || (thirsty && order != Order::Community);
        if !hungry && !thirsty {
            return None;
        }
        if paid {
            if !self.purchase(town, account, shelf) {
                return None;
            }
        } else if !town.purchase(account, 0, None, Some((shelf, 1))) {
            return None;
        }
        if hungry {
            person
                .needs
                .restore_fraction(Need::Hunger, if paid { 0.35 } else { 0.25 });
            person.memory.did(
                match order {
                    Order::Shoplift => Did::Took("cafe meal".into(), 1),
                    Order::Community => Did::Ate("community meal".into()),
                    _ => Did::Ate("cafe meal".into()),
                },
                tick,
            );
        }
        if thirsty {
            person
                .needs
                .restore_fraction(Need::Thirst, if paid { 0.40 } else { 0.30 });
            person.memory.did(
                if paid {
                    Did::Done("drank water".into())
                } else {
                    Did::Took("water".into(), 1)
                },
                tick,
            );
        }
        visit.served(town, &person.profile.name);
        Some(order)
    }
}

impl UniverseSim {
    pub fn neighbor_discount(&self, citizen: u64, memory: &Memory) -> bool {
        let service = self.service_count(citizen);
        let stocked = memory
            .done
            .iter()
            .rev()
            .filter(|(_, d)| matches!(d, Did::Stocked(_, n) if *n > 0))
            .take(2)
            .count();
        let remaining = 2usize.saturating_sub(service).saturating_sub(stocked);
        remaining == 0 || self.knows_neighbors(citizen, memory, remaining)
    }

    pub fn street_terms(
        &self,
        citizen: u64,
        memory: &Memory,
        shortage: bool,
        multiplier: f32,
    ) -> StreetTerms {
        let multiplier = multiplier.clamp(0.85, 2.2);
        StreetTerms {
            discounted: self.neighbor_discount(citizen, memory),
            shortage: shortage && multiplier > 1.04,
            multiplier,
        }
    }

    /// No output is published until the complete basket fits and the
    /// account, till and shelf can all commit under one exclusive borrow.
    pub fn buy_goods(
        &mut self,
        account: u64,
        sale: Sale<'_>,
        bag: &mut Inventory,
        items: &ItemRegistry,
        tick: u64,
    ) -> Result<(), String> {
        let filled = sale.stage(self, account, bag, items, tick)?;
        if !self.purchase(account, sale.price, sale.till, sale.stock) {
            return Err("This sale is no longer available. No charge.".into());
        }
        if let Some(filled) = filled {
            *bag = filled;
        }
        Ok(())
    }

    /// Durable contacts share the existing saved reputation board.
    pub fn befriend(&mut self, citizen: u64, other: u64) {
        if citizen != other {
            self.reputation
                .standings
                .entry((format!("friends/{citizen}"), other.to_string()))
                .or_default()
                .honor = 1.0;
        }
    }

    fn knows_neighbors(&self, citizen: u64, memory: &Memory, required: usize) -> bool {
        let group = format!("friends/{citizen}");
        let contacts = self
            .reputation
            .standings
            .range((group.clone(), String::new())..)
            .take_while(|((key, _), _)| key == &group)
            .filter_map(|((_, id), _)| id.parse::<u64>().ok());
        let mut first = None;
        for other in contacts.chain(trade_partners(memory)) {
            if other == citizen {
                continue;
            }
            if required == 1 || first.is_some_and(|id| id != other) {
                return true;
            }
            first = Some(other);
        }
        false
    }

    pub(super) fn move_friendships(&mut self, from: u64, to: u64) {
        let owner = format!("friends/{from}");
        let subject = from.to_string();
        let affected: Vec<_> = self
            .reputation
            .standings
            .keys()
            .filter(|(group, id)| {
                group == &owner || (group.starts_with("friends/") && id == &subject)
            })
            .cloned()
            .collect();
        for key in affected {
            let Some(record) = self.reputation.standings.remove(&key) else {
                continue;
            };
            let group = if key.0 == owner {
                format!("friends/{to}")
            } else {
                key.0
            };
            let id = if key.1 == subject {
                to.to_string()
            } else {
                key.1
            };
            self.reputation.standings.insert((group, id), record);
        }
    }
}

use crate::actor::ActorId;
use crate::trade::{Offer, Terms, Values};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TradeReason {
    Help,
    Exchange,
    Shelter,
}

use super::recovery::ShelterStock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TradeShelter {
    pub buyer: ShelterStock,
    pub seller: ShelterStock,
}

impl TradeShelter {
    pub fn after(self, give: &[crate::item::ItemStack], get: &[crate::item::ItemStack]) -> Self {
        Self {
            buyer: self.buyer.after(give, get),
            seller: self.seller.after(get, give),
        }
    }

    pub fn seller_refuses(self, after: Self) -> bool {
        self.seller.loses_supplies(after.seller)
    }

    pub fn suggest(
        self,
        values: &Values,
        terms: Terms,
        mine: &Inventory,
        theirs: &Inventory,
        wanted: Option<&str>,
    ) -> Option<(Offer, Offer)> {
        crate::trade::suggest_with_limit(values, terms, mine, theirs, wanted, |give, get| {
            if self.buyer.exchange_limit(give, get) == 0 {
                return 0;
            }
            self.seller.exchange_limit(get, give)
        })
    }
}

fn trade_partners(memory: &Memory) -> impl Iterator<Item = u64> + '_ {
    memory
        .done
        .iter()
        .rev()
        .filter_map(|(_, event)| match event {
            Did::Traded(other, gave, got)
                if gave != "nothing" && got != "nothing" && !gave.is_empty() && !got.is_empty() =>
            {
                Some(other.0)
            }
            _ => None,
        })
}

pub fn traded_with(memory: &Memory, other: u64) -> bool {
    trade_partners(memory).any(|id| id == other)
}

pub fn barter_terms(
    standing: crate::faction::Relation,
    seller: ActorId,
    buyer: ActorId,
    memory: &Memory,
    board: Option<&crate::flourishing::FlourishingBoard>,
) -> Option<(Terms, Option<TradeReason>)> {
    use crate::faction::Relation;
    use crate::flourishing::StandingTier;
    if seller == buyer {
        return None;
    }
    let base = crate::trade::terms(standing)?;
    let tier = board.map_or(StandingTier::Neutral, |b| {
        b.standing_tier(seller.0, buyer.0)
    });
    let reason = if board.is_some_and(|b| b.remembers_help(seller.0, buyer.0)) {
        Some(TradeReason::Help)
    } else if board.is_some_and(|b| b.shelter_trade(seller.0, buyer.0).is_some()) {
        Some(TradeReason::Shelter)
    } else if traded_with(memory, buyer.0) {
        Some(TradeReason::Exchange)
    } else {
        None
    };
    if tier == StandingTier::Trusted {
        return Some((
            Terms {
                sells_at: 1.0,
                buys_at: 1.0,
            },
            reason.or(Some(TradeReason::Help)),
        ));
    }
    if !matches!(standing, Relation::Neutral) {
        return Some((base, None));
    }
    let Some(reason) = reason else {
        return Some((base, None));
    };
    Some((crate::trade::terms(Relation::Friendly)?, Some(reason)))
}

pub fn describe_goods(stacks: &[crate::item::ItemStack]) -> String {
    if stacks.is_empty() {
        return "nothing".into();
    }
    stacks
        .iter()
        .map(|s| format!("{} x{}", s.item, s.count))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn received(goods: &str, item: &str) -> bool {
    goods.split(", ").any(|stack| {
        stack
            .rsplit_once(" x")
            .is_some_and(|(name, qty)| name == item && qty.parse::<u32>().is_ok_and(|n| n > 0))
    })
}

pub struct Trader<'a> {
    pub id: ActorId,
    pub bag: &'a mut Inventory,
    pub memory: &'a mut Memory,
    pub offer: &'a Offer,
}

pub enum Refusal {
    Invalid,
    NoRoom,
}

/// Basket, pricing and optional care for [`Visit::buy`].
pub struct VisitPurchase<'a> {
    pub till: &'a str,
    pub price: i64,
    pub goods: &'a [(&'a str, u32)],
    pub items: &'a ItemRegistry,
    pub tick: u64,
    pub household: u64,
    pub care: Option<&'a super::service::Care>,
}

/// Delivery metadata for [`KitchenBuyer::supply`].
#[derive(Clone, Copy, Debug)]
pub struct SupplyDelivery<'a> {
    pub seller: Representative,
    pub name: &'a str,
    pub site: [i32; 3],
    pub shown: IngredientOffer,
    pub tick: u64,
}

/// Meal service parameters for [`Kitchen::serve`].
pub struct KitchenService<'a> {
    pub eater: Representative,
    pub site: [i32; 3],
    pub tick: u64,
    pub price: i64,
    pub till: Option<&'a str>,
    pub care: &'a super::service::Care,
    pub household: u64,
}

/// Customer state inspected by [`Diner::menu`].
#[derive(Clone, Copy, Debug)]
pub struct DinerNeeds {
    pub hungry: bool,
    pub thirsty: bool,
    pub injured: bool,
    pub autonomous: Option<f32>,
}

/// Packed takeaway parameters for [`Diner::pack`].
pub struct PackedOrder<'a> {
    pub visit: Visit,
    pub name: &'a str,
    pub goods: &'a [(&'a str, u32)],
    pub items: &'a ItemRegistry,
    pub tick: u64,
}

/// Counter order details for [`Diner::serve`].
#[derive(Clone, Copy, Debug)]
pub struct DinerOrder {
    pub visit: Visit,
    pub tick: u64,
    pub menu: Menu,
    pub order: Order,
    pub hungry: bool,
    pub thirsty: bool,
}

/// Pricing and shelter context for [`barter`].
pub struct BarterContext<'a> {
    pub terms: Terms,
    pub values: &'a Values,
    pub items: &'a ItemRegistry,
    pub tick: u64,
    pub shelter: TradeShelter,
}

/// Need and pricing context for [`buy_provision`].
pub struct ProvisionContext<'a> {
    pub need: crate::survival::Need,
    pub terms: Option<Terms>,
    pub values: &'a Values,
    pub items: &'a ItemRegistry,
    pub tick: u64,
    pub shelter: TradeShelter,
}

/// Starting finances for [`UniverseSim::occupy_home`].
#[derive(Clone, Debug)]
pub struct HomeOccupant {
    pub cash: i64,
    pub wage: i64,
    pub ethic: f32,
    pub possessions: Vec<crate::npc_finances::Possession>,
}

/// Trade terms for [`UniverseSim::exchange_salvage`].
pub struct SalvageExchange<'a> {
    pub buyer: &'a str,
    pub actor: u64,
    pub items: &'a ItemRegistry,
    pub tick: u64,
    pub required: &'a [(&'a str, u32)],
    pub products: &'a [(&'a str, u32)],
    pub amount: i64,
}

/// Shipment details for [`UniverseSim::run_cargo`].
pub struct CargoRun<'a> {
    pub buyer: super::harvest::Funding<'a>,
    pub actor: u64,
    pub input: &'a str,
    pub batch: crate::smuggling::SupplyBatch,
    pub price: f32,
}

/// Actor and timing context for [`UniverseSim::crew_sale`].
#[derive(Clone, Copy, Debug)]
pub struct CrewSaleContext {
    pub owner: u64,
    pub dealer: u64,
    pub position: [f32; 2],
    pub tick: u64,
    pub seed: u64,
}

/// Buyer and lot specification for [`UniverseSim::sell_lot`] and [`UniverseSim::sell_surplus`].
#[derive(Clone, Copy, Debug)]
pub struct LotOffer<'a, const N: usize> {
    pub buyer: &'a str,
    pub actor: u64,
    pub lines: &'a [(&'a str, &'a str, f32); N],
    pub multiplier: f32,
    pub reserve: ShelterStock,
}

/// Both people and both memories are required before either bag changes.
pub fn barter(
    buyer: Trader<'_>,
    seller: Trader<'_>,
    ctx: BarterContext<'_>,
    board: Option<&mut crate::flourishing::FlourishingBoard>,
) -> Result<(String, String), Refusal> {
    let BarterContext {
        terms,
        values,
        items,
        tick,
        shelter,
    } = ctx;
    use crate::trade::{accepts, exchange, offered};
    if buyer.id == seller.id {
        return Err(Refusal::Invalid);
    }
    let gave = offered(buyer.bag, buyer.offer).ok_or(Refusal::Invalid)?;
    let got = offered(seller.bag, seller.offer).ok_or(Refusal::Invalid)?;
    let after = shelter.after(&gave, &got);
    if shelter.seller_refuses(after) || !accepts(values, terms, &got, &gave) {
        return Err(Refusal::Invalid);
    }
    exchange(buyer.bag, seller.bag, buyer.offer, seller.offer, |item| {
        items.def(item).map_or(1, |d| d.max_stack)
    })
    .map_err(|_| Refusal::NoRoom)?;
    // A real exchange can supply either person's room. A gift, a swap
    // with no net gain, or an unrelated sale gives no shelter credit.
    if !gave.is_empty()
        && !got.is_empty()
        && let Some(board) = board
    {
        for (who, other, before, now, goods) in [
            (buyer.id, seller.id, shelter.buyer, after.buyer, &got),
            (seller.id, buyer.id, shelter.seller, after.seller, &gave),
        ] {
            let funded = now.funded_input();
            let covered = if funded.is_some() {
                before
                    .missing_after_work()
                    .saturating_sub(now.missing_after_work())
            } else {
                before.missing().saturating_sub(now.missing())
            };
            if covered == 0 {
                continue;
            }
            let wood = goods.iter().any(|s| s.item == "wood");
            let scrap = goods.iter().any(|s| s.item == "scrap");
            let parts = match (wood, scrap) {
                (true, true) => "wood and scrap",
                (true, false) => "wood",
                (false, true) => "scrap",
                _ => continue,
            };
            let mut note = format!(
                "traded for {parts} to cover {} broken pane{}",
                covered,
                if covered == 1 { "" } else { "s" }
            );
            if let Some((item, units)) = funded {
                note.push_str(&format!(" while keeping {units} {item} for work"));
            }
            board.record_memory(
                who.0,
                other.0,
                crate::flourishing::CozyVerb::ShelterTrade,
                &note,
                tick,
            );
        }
    }
    let receipt = (describe_goods(&gave), describe_goods(&got));
    buyer.memory.did(
        Did::Traded(seller.id, receipt.0.clone(), receipt.1.clone()),
        tick,
    );
    seller.memory.did(
        Did::Traded(buyer.id, receipt.1.clone(), receipt.0.clone()),
        tick,
    );
    Ok(receipt)
}

impl SupplyHistory {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// Multiple access points can draw from one stock. Count only committed
    /// withdrawals, never the remaining balance or a daily replenishment.
    pub fn withdrawals(&self, source: &str) -> u64 {
        self.0
            .get(source)
            .into_iter()
            .flat_map(|sites| sites.values())
            .fold(0u64, |count, row| count.saturating_add(row.served))
    }
}

/// Whether a stack answers `need` eaten or drunk: food that fills it, or,
/// for thirst, a container holding water (modforge fluid). The one answer
/// the brain, trading and stocking read.
pub fn answers(
    items: &crate::item::ItemRegistry,
    stack: &crate::item::ItemStack,
    need: crate::survival::Need,
) -> bool {
    use crate::survival::Need;
    if !stack.available_for_use() {
        return false;
    }
    let def = items.def(&stack.item);
    let food = def
        .and_then(|d| d.food.as_ref())
        .is_some_and(|f| match need {
            Need::Hunger => f.hunger > 0.0,
            Need::Thirst => f.thirst > 0.0,
            Need::Rest | Need::Safety => false,
        });
    food || (need == Need::Thirst
        && crate::fluid::drawable(stack)
        && def.is_some_and(|d| d.holds_litres.is_some()))
}

/// Belt order breaks ties across all carried provision decisions.
pub fn carried_slots<'a>(
    bag: Option<&'a Inventory>,
    belt: Option<&'a Inventory>,
) -> impl Iterator<Item = (crate::hud::SlotRef, &'a crate::item::ItemStack)> {
    use crate::hud::{Holder, SlotRef};
    [(Holder::Hotbar, belt), (Holder::Inventory, bag)]
        .into_iter()
        .flat_map(|(holder, slots)| {
            slots.into_iter().flat_map(move |inv| {
                inv.slots
                    .iter()
                    .enumerate()
                    .filter_map(move |(index, stack)| {
                        Some((SlotRef { holder, index }, stack.as_ref()?))
                    })
            })
        })
}

pub fn supply_slot(
    items: &ItemRegistry,
    need: crate::survival::Need,
    bag: Option<&Inventory>,
    belt: Option<&Inventory>,
) -> Option<crate::hud::SlotRef> {
    carried_slots(bag, belt).find_map(|(slot, stack)| answers(items, stack, need).then_some(slot))
}

/// Prefer a provision deliberately taken for this errand. Memory ranks
/// eligible stacks but cannot make a missing or reserved stack usable.
pub fn provision_for(
    person: &crate::persona::Persona,
    bag: &Inventory,
    belt: &Inventory,
    items: &ItemRegistry,
    need: crate::survival::Need,
) -> Option<(crate::hud::SlotRef, Option<u64>)> {
    let mut chosen = None;
    let mut latest = None;
    for (slot, stack) in carried_slots(Some(bag), Some(belt)) {
        if !answers(items, stack, need) {
            continue;
        }
        if person.needs.get(need) >= crate::brain::NEED_LINE {
            return Some((slot, None));
        }
        let taken = person
            .memory
            .done
            .iter()
            .rev()
            .take_while(|(at, _)| latest.is_none_or(|last| *at > last))
            .find_map(|(at, act)| match act {
                Did::Took(item, _) if item == &stack.item => Some(Some(*at)),
                Did::Stocked(item, _) | Did::Ate(item) if item == &stack.item => Some(None),
                _ => None,
            })
            .flatten();
        if chosen.is_none() || taken > latest {
            chosen = Some(slot);
            latest = taken;
        }
    }
    chosen.map(|slot| (slot, latest))
}

/// One possible sale per need. Selling either item must leave the seller
/// a serving of every provision they had, including mixed food and drink.
pub struct Spare {
    food: Option<usize>,
    water: Option<usize>,
}

impl Spare {
    pub fn in_bag(bag: &Inventory, items: &crate::item::ItemRegistry) -> Option<Self> {
        use crate::survival::Need;
        let (mut food, mut water, mut both) = (None, None, None);
        let (mut meals, mut drinks) = (0u32, 0u32);
        for (index, stack) in bag.slots.iter().enumerate() {
            let Some(stack) = stack.as_ref().filter(|s| s.count > 0) else {
                continue;
            };
            let feeds = answers(items, stack, Need::Hunger);
            let hydrates = answers(items, stack, Need::Thirst);
            if feeds {
                meals = meals.saturating_add(stack.count);
            }
            if hydrates {
                drinks = drinks.saturating_add(stack.count);
            }
            let slot = match (feeds, hydrates) {
                (true, true) => &mut both,
                (true, false) => &mut food,
                (false, true) => &mut water,
                _ => continue,
            };
            slot.get_or_insert(index);
        }
        let mixed = both.filter(|_| meals > 1 && drinks > 1);
        let food = food.filter(|_| meals > 1).or(mixed);
        let water = water.filter(|_| drinks > 1).or(mixed);
        (food.is_some() || water.is_some()).then_some(Self { food, water })
    }

    pub fn slot(&self, need: crate::survival::Need) -> Option<usize> {
        use crate::survival::Need;
        match need {
            Need::Hunger => self.food,
            Need::Thirst => self.water,
            _ => None,
        }
    }
}

/// Recheck both inventories on arrival. Never spend a delivery or a
/// provision to buy another provision. A refusal is remembered once.
pub fn buy_provision(
    buyer: (ActorId, &mut Inventory, &mut Memory),
    seller: (ActorId, &mut Inventory, &mut Memory),
    ctx: ProvisionContext<'_>,
    board: Option<&mut crate::flourishing::FlourishingBoard>,
) -> bool {
    let ProvisionContext {
        need,
        terms,
        values,
        items,
        tick,
        shelter,
    } = ctx;
    use crate::survival::Need;
    let (id, pack, memory) = buyer;
    let (other, stock, history) = seller;
    let made = terms
        .and_then(|price| {
            let slot = Spare::in_bag(stock, items)?.slot(need)?;
            let theirs = vec![(slot, 1)];
            let wanted = crate::trade::offered(stock, &theirs)?;
            let paid = crate::trade::pay_with_limit(
                values,
                price,
                &wanted,
                pack,
                |item| {
                    !pack
                        .slots
                        .iter()
                        .flatten()
                        .filter(|s| s.item == item)
                        .any(|s| answers(items, s, Need::Hunger) || answers(items, s, Need::Thirst))
                },
                shelter.buyer.allowance(),
            )?;
            barter(
                Trader {
                    id,
                    bag: pack,
                    memory: &mut *memory,
                    offer: &paid,
                },
                Trader {
                    id: other,
                    bag: stock,
                    memory: history,
                    offer: &theirs,
                },
                BarterContext {
                    terms: price,
                    values,
                    items,
                    tick,
                    shelter,
                },
                board,
            )
            .ok()
        })
        .is_some();
    if !made {
        memory.did(Did::TradeRefused(other), tick);
    }
    made
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoanAction {
    Borrow,
    Repay,
    Atm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoanOffer {
    account: u64,
    action: LoanAction,
    limit: i64,
    pub change: i64,
    pub balance: i64,
    pub daily_interest: i64,
}

impl UniverseSim {
    /// Existing account balances and deed terms always win over opening
    /// defaults, including after a citizen is streamed back into town.
    pub fn ensure_account(
        &mut self,
        actor: u64,
        household: u64,
        branch: &str,
        opening: i64,
    ) -> &mut crate::npc_finances::NpcFinanceAccount {
        let ledger = &mut self.npc_finances;
        if !ledger.accounts.contains_key(&actor) {
            ledger.enroll(actor, branch, None, opening, 0, 0.85, Vec::new());
        }
        let account = ledger.accounts.get_mut(&actor).expect("account enrolled");
        account.player_controlled = actor == household;
        account
    }

    /// Enrollment and presence are distinct. A missing body keeps its account.
    pub fn observe_residents(
        &mut self,
        ids: impl Iterator<Item = u64>,
        household: u64,
        branch: &str,
        opening: i64,
    ) {
        let live: Vec<_> = ids
            .filter(|&id| Representative::personal_id(id, household))
            .collect();
        for &id in &live {
            let account = self.ensure_account(id, household, branch, opening);
            // Older takeovers retired the resident even on a reversible switch.
            // Only a live resident can resume, never an absent historical row.
            if !account.active() {
                account.last_choice = crate::npc_finances::FinanceChoice::WorkAndPay;
            }
        }
        self.npc_finances.observe_residents(live);
    }

    /// Opening state only. Bind one real occupant to a bank-held home. Resolve
    /// shared addresses in actor order, independently of the host query order.
    pub fn occupy_home(
        &mut self,
        deed_id: u64,
        bank: &str,
        homes: &[(u64, f32, f32)],
        occupant: HomeOccupant,
    ) -> Option<u64> {
        let HomeOccupant {
            cash,
            wage,
            ethic,
            possessions,
        } = occupant;
        let deed = self.properties.deeds.get(&deed_id)?;
        if deed.kind != crate::property::PropertyKind::House
            || deed.for_sale
            || deed.owner != bank
            || deed.tenant.is_some()
            || deed.lender.is_some()
            || !self.banks.branches.contains_key(bank)
        {
            return None;
        }
        let actor = homes
            .iter()
            .filter_map(|&(id, x, z)| {
                if !deed.bounds.contains(x, z) {
                    return None;
                }
                if self
                    .npc_finances
                    .accounts
                    .get(&id)
                    .is_some_and(|a| !a.autonomous() || a.deed_id.is_some())
                {
                    return None;
                }
                Some(id)
            })
            .min()?;
        let down = deed.market_value / 5;
        if !self
            .properties
            .buy_with_mortgage(deed_id, format!("resident_{actor}"), bank, down, 90)
        {
            return None;
        }
        self.npc_finances
            .enroll(actor, bank, Some(deed_id), cash, wage, ethic, possessions);
        // If spawn enrolled the person first, keep their existing wallet.
        let account = self
            .npc_finances
            .accounts
            .get_mut(&actor)
            .expect("enrolled occupant");
        account.deed_id = Some(deed_id);
        account.status = crate::npc_finances::SocialStatus::Housed;
        Some(actor)
    }

    /// ATM repayments cannot turn into fresh debt when the wallet is empty.
    pub fn loan_offer(&self, actor: u64, action: LoanAction, limit: i64) -> Option<LoanOffer> {
        let account = self.npc_finances.worker(actor)?;
        if limit <= 0 {
            return None;
        }
        let change = match action {
            LoanAction::Borrow => limit,
            LoanAction::Atm if account.loan_debt == 0 => limit,
            LoanAction::Atm | LoanAction::Repay => -account.repayment_limit(limit, 0),
        };
        if !account.can_adjust_loan(&self.banks, change) {
            return None;
        }
        let balance = account.loan_debt.checked_add(change)?;
        Some(LoanOffer {
            account: actor,
            action,
            limit,
            change,
            balance,
            daily_interest: crate::npc_finances::NpcFinanceAccount::interest_on(balance),
        })
    }

    /// Signed cash remaining after the quoted change and a day's essentials.
    /// Replace the old interest charge, since today's budget already includes it.
    pub fn after_loan(&self, offer: LoanOffer) -> Option<i64> {
        if self.loan_offer(offer.account, offer.action, offer.limit) != Some(offer) {
            return None;
        }
        let account = self.npc_finances.worker(offer.account)?;
        let old = crate::npc_finances::NpcFinanceAccount::interest_on(account.loan_debt);
        let forecast = self
            .spending_budget(offer.account)?
            .essentials
            .checked_sub(old)?
            .checked_add(offer.daily_interest)?;
        account
            .cash
            .checked_add(offer.change)?
            .checked_sub(forecast)
    }

    pub fn settle_loan(&mut self, actor: u64, offer: LoanOffer) -> bool {
        if self.loan_offer(actor, offer.action, offer.limit) != Some(offer) {
            return false;
        }
        if offer.change > 0 {
            self.npc_finances
                .take_loan(actor, offer.change, &mut self.banks)
        } else {
            self.npc_finances
                .accounts
                .get_mut(&actor)
                .is_some_and(|a| a.repay(&mut self.banks, -offer.change))
        }
    }

    fn cash_owner(&self, actor: u64) -> Option<String> {
        let account = self.npc_finances.worker(actor)?;
        Some(if account.player_controlled {
            "player".into()
        } else {
            format!("actor_{actor}")
        })
    }

    pub fn fund_cash(
        &mut self,
        actor: u64,
        source: super::harvest::Funding<'_>,
        amount: i64,
    ) -> bool {
        let Some(owner) = self.cash_owner(actor) else {
            return false;
        };
        source.settle(&mut self.banks, &mut self.town_stock, amount, || {
            self.black_market.credit(&[(&owner, amount)])
        })
    }

    pub fn exchange_cash(
        &mut self,
        actor: u64,
        owner: &str,
        amount: i64,
        heat: Option<f32>,
    ) -> Option<i64> {
        if self.cash_owner(actor).as_deref() != Some(owner) {
            return None;
        }
        let ledger = &mut self.npc_finances;
        self.black_market
            .convert_cash(owner, amount, heat, |cash| ledger.credit(actor, cash))
    }

    pub fn branch_payout(&mut self, actor: u64, amount: i64) -> bool {
        amount > 0
            && self
                .npc_finances
                .worker_mut(actor)
                .is_some_and(|a| a.bank_transfer(&mut self.banks, amount, false))
    }
}

/// How someone stands toward `them`, by the one rule (modforge
/// `relationship::stands`): their own feeling (`memory`), else their
/// faction's standing (every living member's feeling, `members`), else the
/// faction table between `faction` and theirs.
pub fn stands_toward<'a>(
    (memory, faction): (&crate::memory::Memory, Option<&str>),
    members: impl Iterator<Item = &'a crate::memory::Memory>,
    (them, their_faction): (ActorId, Option<&str>),
    factions: &crate::faction::FactionRegistry,
    heard: impl Fn(&str) -> f32 + Copy,
) -> crate::faction::Relation {
    let own = crate::relationship::feeling(memory, them, heard);
    let standing = crate::relationship::standing(
        members.map(|m| crate::relationship::feeling(m, them, heard)),
    );
    crate::relationship::stands(own, standing, factions.relation(faction, their_faction))
}

/// The host supplies reachable sellers with a spare serving and distance.
/// Stay with a viable partner, then prefer the nearest, breaking ties by ID.
pub fn provision_seller<P>(
    memory: &Memory,
    tick: u64,
    cooldown: u64,
    prior: Option<ActorId>,
    candidates: impl Iterator<Item = (ActorId, P, f32)>,
) -> Option<(ActorId, P)> {
    candidates
        .filter(|(id, _, _)| {
            !memory
                .done
                .iter()
                .rev()
                .take_while(|(at, _)| tick.saturating_sub(*at) < cooldown)
                .any(|(_, event)| matches!(event, Did::TradeRefused(by) if by == id))
        })
        .min_by(|a, b| {
            (Some(b.0) == prior)
                .cmp(&(Some(a.0) == prior))
                .then_with(|| a.2.total_cmp(&b.2))
                .then_with(|| a.0.0.cmp(&b.0.0))
        })
        .map(|(id, site, _)| (id, site))
}

/// A saved portfolio per account. Both the counter and remote orders
/// trade against the account's own branch at the current town quote.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct Portfolios(std::collections::BTreeMap<u64, std::collections::BTreeMap<String, i64>>);

impl Portfolios {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn restore(&mut self, actor: u64, legacy: std::collections::BTreeMap<String, i64>) {
        if !legacy.is_empty() {
            self.0.entry(actor).or_insert(legacy);
        }
    }

    pub fn owned(&self, actor: u64, ticker: &str) -> i64 {
        self.0
            .get(&actor)
            .and_then(|p| p.get(ticker))
            .copied()
            .unwrap_or(0)
    }

    /// Signed quantity. Positive buys, negative sells. Never remove a
    /// holding until the wallet and the branch can both settle in full.
    pub fn trade(
        &mut self,
        town: &mut UniverseSim,
        actor: u64,
        ticker: &str,
        units: i64,
    ) -> Result<i64, &'static str> {
        let price = town.share_price(ticker).ok_or("No current stock quote.")?;
        let next = self
            .owned(actor, ticker)
            .checked_add(units)
            .filter(|n| *n >= 0)
            .ok_or("Insufficient shares or portfolio full.")?;
        let cash = price
            .checked_mul(units)
            .and_then(i64::checked_neg)
            .filter(|v| *v != 0)
            .ok_or("Invalid order size.")?;
        let account = town
            .npc_finances
            .worker_mut(actor)
            .ok_or("No active trading account.")?;
        if !account.bank_transfer(&mut town.banks, cash, false) {
            return Err("Insufficient cash or bank reserves. Holdings unchanged.");
        }
        let holdings = self.0.entry(actor).or_default();
        if next == 0 {
            holdings.remove(ticker);
        } else {
            holdings.insert(ticker.to_owned(), next);
        }
        Ok(cash)
    }

    /// Sell existing holdings before opening another position. Leave
    /// everyday spending money available after a discretionary purchase.
    pub fn investment(
        &self,
        town: &UniverseSim,
        actor: u64,
        reserve: i64,
    ) -> Option<(String, i64)> {
        let account = town.npc_finances.worker(actor)?;
        let listed = town.listed_shares();
        if listed.is_empty() {
            return None;
        }
        let can_post = |cash| account.bank_balances(&town.banks, cash, false).is_some();
        let mut held = false;
        for key in &listed {
            if self.owned(actor, key) <= 0 {
                continue;
            }
            held = true;
            if can_post(town.share_price(key)?) {
                return Some((key.clone(), -1));
            }
        }
        if held {
            return None;
        }
        let floor = account.cash.saturating_sub(reserve.max(0));
        let budget = town.optional_funds(actor)?.min(floor);
        let key = listed
            .iter()
            .cycle()
            .skip(actor as usize % listed.len())
            .take(listed.len())
            .find(|k| {
                town.share_price(k)
                    .is_some_and(|price| price <= budget && can_post(-price))
            })?;
        Some((key.clone(), 1))
    }

    pub fn invest(
        &mut self,
        town: &mut UniverseSim,
        actor: u64,
        reserve: i64,
    ) -> Option<(String, i64)> {
        let (ticker, units) = self.investment(town, actor, reserve)?;
        let cash = self.trade(town, actor, &ticker, units).ok()?;
        Some((ticker, cash))
    }
}

impl UniverseSim {
    pub fn trade_portfolio(
        &mut self,
        actor: u64,
        ticker: &str,
        units: i64,
    ) -> Result<i64, &'static str> {
        let price = self.share_price(ticker).ok_or("No current stock quote.")?;
        let next = self
            .portfolios
            .owned(actor, ticker)
            .checked_add(units)
            .filter(|n| *n >= 0)
            .ok_or("Insufficient shares or portfolio full.")?;
        let cash = price
            .checked_mul(units)
            .and_then(i64::checked_neg)
            .filter(|v| *v != 0)
            .ok_or("Invalid order size.")?;
        let account = self
            .npc_finances
            .worker_mut(actor)
            .ok_or("No active trading account.")?;
        if !account.bank_transfer(&mut self.banks, cash, false) {
            return Err("Insufficient cash or bank reserves. Holdings unchanged.");
        }
        let holdings = self.portfolios.0.entry(actor).or_default();
        if next == 0 {
            holdings.remove(ticker);
        } else {
            holdings.insert(ticker.to_owned(), next);
        }
        Ok(cash)
    }

    pub fn portfolio_investment(&self, actor: u64, reserve: i64) -> Option<(String, i64)> {
        self.portfolios.investment(self, actor, reserve)
    }

    pub fn invest_portfolio(&mut self, actor: u64, reserve: i64) -> Option<(String, i64)> {
        let (ticker, units) = self.portfolio_investment(actor, reserve)?;
        let cash = self.trade_portfolio(actor, &ticker, units).ok()?;
        Some((ticker, cash))
    }

    pub fn share_price(&self, ticker: &str) -> Option<i64> {
        let code = ticker
            .strip_prefix("STOCK:")
            .unwrap_or(ticker)
            .split_whitespace()
            .next()?;
        if code.len() < 3
            || !code
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        {
            return None;
        }
        let price = *self.economy.market.prices.get(ticker)?;
        (price.is_finite() && price >= 1.0 && price < i64::MAX as f32).then_some(price as i64)
    }

    pub fn listed_shares(&self) -> Vec<String> {
        self.economy
            .market
            .prices
            .keys()
            .filter(|key| self.share_price(key).is_some())
            .cloned()
            .collect()
    }

    pub fn update_share_prices(&mut self, tick: u64) {
        for (i, ticker) in self.listed_shares().iter().enumerate() {
            if let Some(entry) = self.economy.market.prices.get_mut(ticker) {
                let h = crate::ground::tile_hash(tick, (i as i32, 0x570C), 0xBADC_0FFE);
                let pct = ((h % 11) as f32 - 5.0) * 0.012;
                *entry = (*entry * (1.0 + pct)).clamp(15.0, 2500.0);
            }
        }
    }
}

/// Count only stock its owner can spend. Delivery labels reserve the
/// entire stack, even if an identical loose item sits beside it.
pub fn available_units(bag: &Inventory, accepts: impl Fn(&str) -> bool) -> u32 {
    bag.slots
        .iter()
        .flatten()
        .filter(|s| crate::trade::tradable(s) && accepts(&s.item))
        .fold(0u32, |n, stack| n.saturating_add(stack.count))
}

pub fn burn_supply(
    burner: &mut crate::power::Burning,
    def: &crate::power::GeneratorDef,
    bag: &mut Inventory,
    dt: f32,
    priority: impl Fn(&str) -> Option<usize>,
) -> bool {
    let held = available_units(bag, |item| priority(item).is_some());
    let mut next = *burner;
    let (used, on) = next.run(def, held, dt);
    for _ in 0..used {
        let Some(slot) = bag
            .slots
            .iter()
            .enumerate()
            .filter_map(|(i, slot)| {
                let stack = slot.as_ref().filter(|s| crate::trade::tradable(s))?;
                Some((priority(&stack.item)?, i))
            })
            .min()
            .map(|(_, i)| i)
        else {
            return false;
        };
        let _ = bag.remove(slot, 1);
    }
    *burner = next;
    on
}

/// One ordered allocation for recipe previews, payments, freight and repair
/// receipts. Each allocation refers to the original source and slot.
#[derive(Default)]
pub(crate) struct Materials(smallvec::SmallVec<[(usize, usize, u32); 4]>);

impl Materials {
    pub(crate) fn reserved(&self, source: usize, slot: usize) -> u32 {
        self.0
            .iter()
            .filter(|&&(s, i, _)| s == source && i == slot)
            .map(|&(_, _, n)| n)
            .sum()
    }

    pub(crate) fn reserve<'a>(
        &mut self,
        stores: impl IntoIterator<Item = &'a Inventory>,
        mut needed: u32,
        accepts: impl Fn(&str) -> bool,
    ) -> Option<()> {
        let before = self.0.len();
        if needed == 0 {
            return Some(());
        }
        for (source, bag) in stores.into_iter().enumerate() {
            for (slot, stack) in bag.slots.iter().enumerate() {
                let Some(stack) = stack else { continue };
                if !crate::trade::tradable(stack) || !accepts(&stack.item) {
                    continue;
                }
                let take = needed.min(stack.count.saturating_sub(self.reserved(source, slot)));
                if take == 0 {
                    continue;
                }
                self.0.push((source, slot, take));
                needed -= take;
                if needed == 0 {
                    return Some(());
                }
            }
        }
        self.0.truncate(before);
        None
    }

    pub(crate) fn last_source(&self) -> usize {
        self.0.iter().map(|&(source, ..)| source).max().unwrap_or(0)
    }

    pub(crate) fn units(&self) -> impl Iterator<Item = (usize, usize, u32)> + '_ {
        self.0.iter().copied()
    }

    /// Commit against the same exclusive inventory set, with no intervening
    /// mutation. Empty slots stay in place so later indices remain valid.
    pub(crate) fn spend<'a>(self, stores: impl IntoIterator<Item = &'a mut Inventory>) {
        for (source, bag) in stores.into_iter().enumerate() {
            for &(_, slot, qty) in self.0.iter().filter(|&&(s, ..)| s == source) {
                let stack = bag.slots[slot].as_mut().expect("planned material");
                stack.discard(qty);
                if stack.count == 0 {
                    bag.slots[slot] = None;
                }
            }
        }
    }
}

pub fn withdraw_units<'a>(
    stores: impl IntoIterator<Item = &'a mut Inventory>,
    item: &str,
    count: u32,
) -> bool {
    if count == 0 {
        return false;
    }
    let stores: smallvec::SmallVec<[_; 4]> = stores.into_iter().collect();
    let mut plan = Materials::default();
    if plan
        .reserve(stores.iter().map(|bag| &**bag), count, |id| id == item)
        .is_none()
    {
        return false;
    }
    plan.spend(stores);
    true
}

/// Validate the entire intake before taking stock from a seller. A
/// warehouse and a carried batch use the same buyer and supply records.
#[derive(Default)]
struct Intake {
    goods: std::collections::BTreeMap<String, u32>,
    shelves: std::collections::BTreeMap<String, String>,
    value: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaterialQuote<const N: usize> {
    pub quantities: [u32; N],
    pub value: i64,
}

impl Intake {
    fn requested(item: &str, qty: u32, value: i64) -> Option<Self> {
        if item.is_empty() || qty == 0 || value <= 0 {
            return None;
        }
        Some(Self {
            goods: [(item.to_owned(), qty)].into(),
            value,
            ..Self::default()
        })
    }

    fn materials<const N: usize>(
        town: &UniverseSim,
        bag: &Inventory,
        allowed: &[&str; N],
        reserve: ShelterStock,
    ) -> Option<(MaterialQuote<N>, Self, Offer)> {
        let (order, slots) = Self::priced(bag, reserve, |item, count| {
            if !allowed.contains(&item) {
                return Some(0);
            }
            let price = town
                .economy
                .market
                .prices
                .get(item)
                .copied()
                .unwrap_or_default();
            if !price.is_finite() || price <= 0.0 {
                return Some(0);
            }
            (price.round() as i64).max(1).checked_mul(i64::from(count))
        })?;
        let quantities = allowed.map(|item| order.goods.get(item).copied().unwrap_or(0));
        Some((
            MaterialQuote {
                quantities,
                value: order.value,
            },
            order,
            slots,
        ))
    }

    fn priced(
        bag: &Inventory,
        reserve: ShelterStock,
        price: impl Fn(&str, u32) -> Option<i64>,
    ) -> Option<(Self, Offer)> {
        let mut available = reserve.allowance();
        let mut order = Self::default();
        let mut slots = Vec::new();
        for (index, slot) in bag.slots.iter().enumerate() {
            let Some(stack) = slot else { continue };
            if !crate::trade::tradable(stack) {
                continue;
            }
            let count = available(&stack.item, stack.count);
            if count == 0 {
                continue;
            }
            let cost = price(&stack.item, count)?;
            if cost <= 0 {
                continue;
            }
            order.value = order.value.checked_add(cost)?;
            let qty = order.goods.entry(stack.item.clone()).or_default();
            *qty = qty.checked_add(count)?;
            slots.push((index, count));
        }
        (!slots.is_empty()).then_some((order, slots))
    }

    fn available(&self, town: &UniverseSim, buyer: &str) -> bool {
        town.can_pay_from_treasury(buyer, self.value) && self.fits(town)
    }

    fn fits(&self, town: &UniverseSim) -> bool {
        self.goods.iter().all(|(key, &qty)| {
            town.town_stock
                .stock_of(self.shelves.get(key).unwrap_or(key))
                .checked_add(qty)
                .is_some()
                && town
                    .economy
                    .market
                    .daily_supply
                    .get(key)
                    .copied()
                    .unwrap_or(0)
                    .checked_add(qty)
                    .is_some()
        })
    }

    fn receive(self, town: &mut UniverseSim) {
        for (key, qty) in self.goods {
            town.economy.market.record_supply(&key, qty);
            let destination = self.shelves.get(&key).cloned().unwrap_or(key);
            *town.town_stock.shop_stock.entry(destination).or_default() += qty;
        }
    }

    fn settle(
        self,
        town: &mut UniverseSim,
        buyer: &str,
        actor: u64,
        bag: &mut Inventory,
        slots: Offer,
    ) -> bool {
        let mut remaining = bag.clone();
        for (slot, count) in slots {
            if remaining.remove(slot, count).is_none() {
                return false;
            }
        }
        if !self.available(town, buyer) || !town.pay_from_treasury(buyer, actor, self.value) {
            return false;
        }
        *bag = remaining;
        self.receive(town);
        true
    }
}

/// Stage the exact order without consuming a courier's labelled items.
/// A named compound can substitute only for one matching unit.
struct Handoff {
    remaining: Inventory,
    compound: Option<usize>,
}

impl Handoff {
    fn batch(bag: &Inventory, required: &[(&str, u32)]) -> Result<Inventory, &'static str> {
        if required.is_empty() {
            return Err("No cargo requested.");
        }
        let mut staged = bag.clone();
        for &(item, qty) in required {
            staged = Self::prepare(&staged, &[], item, qty)
                .ok_or("Missing unmarked materials. Nothing taken.")?
                .remaining;
        }
        Ok(staged)
    }

    fn prepare(bag: &Inventory, compounds: &[String], item: &str, qty: u32) -> Option<Self> {
        if qty == 0 {
            return None;
        }
        let mut remaining = bag.clone();
        if withdraw_units([&mut remaining], item, qty) {
            return Some(Self {
                remaining,
                compound: None,
            });
        }
        if qty != 1 {
            return None;
        }
        let index = compounds.iter().position(|name| name == item)?;
        Some(Self {
            remaining,
            compound: Some(index),
        })
    }

    fn commit(self, bag: &mut Inventory, compounds: &mut Vec<String>) {
        if let Some(index) = self.compound {
            compounds.remove(index);
        }
        *bag = self.remaining;
    }
}

impl UniverseSim {
    pub fn first_contract(&self) -> Option<crate::npc_finances::EmergentContract> {
        crate::npc_finances::generate_contracts_from_world(
            &self.npc_finances,
            &self.properties,
            &self.economy.market.prices,
        )
        .into_iter()
        .next()
    }

    pub fn exchange_salvage(
        &mut self,
        exchange: SalvageExchange<'_>,
        bag: &mut Inventory,
    ) -> Result<(), String> {
        let SalvageExchange {
            buyer,
            actor,
            items,
            tick,
            required,
            products,
            amount,
        } = exchange;
        let remainder = Handoff::batch(bag, required)?;
        let filled = crate::crafting::fill_from(
            remainder,
            items,
            products,
            tick,
            crate::world_lifecycle::ResolutionPath::Trade,
        )?;
        if amount <= 0 || !self.pay_from_treasury(buyer, actor, amount) {
            return Err("Buyer cannot pay. You kept the salvage.".into());
        }
        *bag = filled;
        Ok(())
    }

    pub fn pack_cargo(
        bag: &mut Inventory,
        trunk: &mut Vec<String>,
        contents: &[(&str, &str)],
    ) -> Result<(), &'static str> {
        if !trunk.is_empty() {
            return Err("Cargo already loaded.");
        }
        let inputs: Vec<_> = contents.iter().map(|&(item, _)| (item, 1)).collect();
        *bag = Handoff::batch(bag, &inputs)?;
        trunk.extend(contents.iter().map(|&(_, label)| label.to_owned()));
        Ok(())
    }

    pub fn run_cargo(
        &mut self,
        run: CargoRun<'_>,
        bag: &mut Inventory,
        inspect: impl FnOnce(
            &mut crate::smuggling::SmugglingNetwork,
            &[String],
        ) -> crate::smuggling::InspectionOutcome,
    ) -> Result<Option<i64>, &'static str> {
        let CargoRun {
            buyer,
            actor,
            input,
            batch,
            price,
        } = run;
        let remaining = Handoff::batch(bag, &[(input, batch.qty)])?;
        let amount = batch.sale_value(price, true);
        let order =
            Intake::requested(&batch.item_id, batch.qty, amount).ok_or("Invalid cargo order.")?;
        if !order.fits(self) || !buyer.available(self, actor, amount) {
            return Err("Buyer unavailable. Cargo retained.");
        }
        let seized = matches!(
            inspect(&mut self.smuggling, &[batch.item_id]),
            crate::smuggling::InspectionOutcome::Confiscated { .. }
        );
        if !seized {
            buyer.pay(self, actor, amount)?;
            order.receive(self);
        }
        *bag = remaining;
        Ok((!seized).then_some(amount))
    }

    pub fn sell_cargo(
        &mut self,
        buyer: super::harvest::Funding<'_>,
        actor: u64,
        cargo: &mut Vec<String>,
        price: i64,
    ) -> Result<i64, &'static str> {
        let mut order = Intake::default();
        if price <= 0 || cargo.is_empty() {
            return Err("No priced cargo.");
        }
        for item in cargo.iter() {
            let qty = order.goods.entry(item.clone()).or_default();
            *qty = qty.checked_add(1).ok_or("Too much cargo.")?;
            order.value = order.value.checked_add(price).ok_or("Order too large.")?;
        }
        if !order.fits(self) {
            return Err("Buyer has no room. Cargo retained.");
        }
        let amount = order.value;
        buyer.pay(self, actor, amount)?;
        order.receive(self);
        cargo.clear();
        Ok(amount)
    }

    /// A delegated sale takes an unclaimed customer request and one spare
    /// batch. Accepted deals and outstanding locker orders have first call.
    pub fn crew_sale(
        &mut self,
        phone: &mut crate::phone::PhoneState,
        stock: &mut Vec<String>,
        ctx: CrewSaleContext,
        live: impl Fn(u64) -> bool,
    ) -> bool {
        let CrewSaleContext {
            owner,
            dealer,
            position,
            tick,
            seed,
        } = ctx;
        if dealer == owner
            || !live(dealer)
            || self
                .npc_finances
                .worker(dealer)
                .is_none_or(|a| a.player_controlled || a.cash < 0)
        {
            return false;
        }
        let Some(agent) = phone.dealers.iter().find(|d| d.actor_id == dealer) else {
            return false;
        };
        let Some((index, deal)) = phone.active_deals.iter().enumerate().find(|(_, d)| {
            if d.completed
                || d.accepted
                || d.qty != 1
                || d.buyer_id == owner
                || d.buyer_id == dealer
                || !live(d.buyer_id)
                || self
                    .npc_finances
                    .worker(d.buyer_id)
                    .is_none_or(|a| a.cash < d.payout)
                || agent.proceeds(d.payout).is_none()
            {
                return false;
            }
            let committed = phone
                .active_deals
                .iter()
                .filter(|a| a.accepted && !a.completed && a.item_id == d.item_id)
                .fold(0usize, |n, a| n.saturating_add(a.qty as usize));
            let lockers = phone
                .dead_drops
                .iter()
                .filter(|a| !a.completed && a.item_id == d.item_id)
                .count();
            stock.iter().filter(|s| **s == d.item_id).count() > committed.saturating_add(lockers)
        }) else {
            return false;
        };
        let Some(slot) = stock.iter().position(|s| *s == deal.item_id) else {
            return false;
        };
        let gross = deal.payout;
        let Some(net) = agent.proceeds(gross) else {
            return false;
        };
        let at_war = self
            .orgs
            .orgs
            .values()
            .filter(|org| org.founder_id == owner)
            .any(|org| {
                self.orgs.orgs.values().any(|other| {
                    org.id != other.id
                        && self.orgs.relation(org.id, other.id)
                            == crate::organizations::DiplomaticStance::War
                })
            });
        if at_war
            && crate::ground::tile_hash(seed ^ tick, (dealer as i32, index as i32), 0xDEA1)
                .is_multiple_of(5)
        {
            phone.record_dealer_sale(tick, dealer, gross, true, position);
            return true;
        }
        // The full customer payment first reaches the agent. Move the
        // owner's part into the existing saved claim under the same borrow.
        if !self.npc_finances.transfer(deal.buyer_id, dealer, gross) {
            return false;
        }
        let held = self.npc_finances.try_debit(dealer, net);
        debug_assert!(held);
        stock.remove(slot);
        let done = phone.active_deals.remove(index);
        let recorded = phone.record_dealer_sale(tick, dealer, gross, false, position);
        debug_assert_eq!(recorded, net);
        phone.record_customer_purchase(done.buyer_id, done.buyer_name, gross);
        false
    }

    pub fn collect_crew(
        &mut self,
        phone: &mut crate::phone::PhoneState,
        owner: u64,
    ) -> Result<i64, &'static str> {
        let total = phone
            .dealers
            .iter()
            .try_fold(0i64, |sum, d| {
                sum.checked_add(d.pending_payout)
                    .filter(|_| d.pending_payout >= 0)
            })
            .ok_or("Check crew balances.")?;
        if total == 0 {
            return Err("No crew earnings yet. Crew need spare batches and a customer.");
        }
        if !self.npc_finances.credit(owner, total) {
            return Err("Payment pending. Crew still hold your cash.");
        }
        Ok(phone.collect_all_dealer_payouts())
    }

    pub fn fulfill_contract(
        &mut self,
        buyer: &str,
        actor: u64,
        bag: &mut Inventory,
        shown: &crate::npc_finances::EmergentContract,
        reserve: ShelterStock,
    ) -> Result<i64, &'static str> {
        if self.first_contract().as_ref() != Some(shown) {
            return Err("Contract changed. Check the new offer.");
        }
        let order = Intake::requested(&shown.item_needed, shown.qty_needed, shown.reward_cash)
            .ok_or("Invalid order.")?;
        if reserve.saleable(bag, &shown.item_needed) < shown.qty_needed {
            return Err(
                if bag.count_with(None, &shown.item_needed) >= shown.qty_needed {
                    "Materials needed for ongoing work. Finish the order or bring more."
                } else {
                    "Bring the requested quantity of unmarked materials."
                },
            );
        }
        let handoff = Handoff::prepare(bag, &[], &shown.item_needed, shown.qty_needed)
            .ok_or("Bring the requested quantity of unmarked materials.")?;
        if !order.available(self, buyer) || !self.pay_from_treasury(buyer, actor, order.value) {
            return Err("Payment unavailable. You kept the materials.");
        }
        *bag = handoff.remaining;
        order.receive(self);
        self.npc_finances.add_pleasure_fraction(actor, 0.10);
        Ok(shown.reward_cash)
    }

    pub fn fulfill_locker(
        &mut self,
        buyer: &str,
        actor: u64,
        locker: &str,
        phone: &mut crate::phone::PhoneState,
        bag: &mut Inventory,
        compounds: &mut Vec<String>,
    ) -> Result<i64, &'static str> {
        let drop = phone
            .dead_drops
            .iter()
            .find(|d| !d.completed && d.locker_name == locker)
            .ok_or("No active order at this locker.")?;
        let id = drop.id;
        let order = Intake::requested(&drop.item_id, 1, drop.payout).ok_or("Invalid order.")?;
        let handoff = Handoff::prepare(bag, compounds, &drop.item_id, 1)
            .ok_or("Bring the requested item.")?;
        if !order.available(self, buyer) || !self.pay_from_treasury(buyer, actor, order.value) {
            return Err("Payment unavailable. The order is still open.");
        }
        handoff.commit(bag, compounds);
        order.receive(self);
        let done = phone
            .complete_dead_drop(id)
            .expect("active order under exclusive borrow");
        Ok(done.payout)
    }

    pub fn fulfill_deal(
        &mut self,
        actor: u64,
        id: u64,
        phone: &mut crate::phone::PhoneState,
        bag: &mut Inventory,
        compounds: &mut Vec<String>,
    ) -> Result<crate::phone::PhoneDeal, &'static str> {
        let deal = phone
            .active_deals
            .iter()
            .find(|d| d.id == id && d.accepted && !d.completed)
            .ok_or("Offer no longer active.")?;
        let handoff = Handoff::prepare(bag, compounds, &deal.item_id, deal.qty)
            .ok_or("Bring the requested goods. Labelled deliveries cannot be sold.")?;
        if deal.payout <= 0
            || !self
                .npc_finances
                .transfer(deal.buyer_id, actor, deal.payout)
        {
            return Err("Payment failed. You still have the goods.");
        }
        handoff.commit(bag, compounds);
        let done = phone
            .complete_deal(id)
            .expect("accepted deal under exclusive borrow");
        phone.record_customer_purchase(done.buyer_id, done.buyer_name.clone(), done.payout);
        Ok(done)
    }
}

impl UniverseSim {
    pub fn material_quote<const N: usize>(
        &self,
        buyer: &str,
        bag: &Inventory,
        allowed: &[&str; N],
        reserve: ShelterStock,
    ) -> Option<MaterialQuote<N>> {
        let (quote, order, _) = Intake::materials(self, bag, allowed, reserve)?;
        order.available(self, buyer).then_some(quote)
    }

    pub fn sell_materials<const N: usize>(
        &mut self,
        buyer: &str,
        actor: u64,
        bag: &mut Inventory,
        allowed: &[&str; N],
        reserve: ShelterStock,
        displayed: Option<MaterialQuote<N>>,
    ) -> Option<i64> {
        let (quote, order, slots) = Intake::materials(self, bag, allowed, reserve)?;
        if displayed.is_some_and(|shown| shown != quote) {
            return None;
        }
        order
            .settle(self, buyer, actor, bag, slots)
            .then_some(quote.value)
    }

    // Market prices track the actual goods even when the physical shelf
    // has a different name. Reject ambiguous mappings before quoting.
    fn quoted_lot<const N: usize>(
        &self,
        buyer: &str,
        bag: &Inventory,
        lines: &[(&str, &str, f32); N],
        multiplier: f32,
        reserve: ShelterStock,
    ) -> Result<(MaterialQuote<N>, Intake, Offer), &'static str> {
        for (i, &(item, shelf, price)) in lines.iter().enumerate() {
            if item.is_empty()
                || shelf.is_empty()
                || !price.is_finite()
                || price <= 0.0
                || lines[..i]
                    .iter()
                    .any(|line| line.0 == item || line.1 == shelf)
            {
                return Err("Invalid market offer.");
            }
        }
        let (mut order, slots) = Intake::priced(bag, reserve, |item, count| {
            let Some(line) = lines.iter().find(|line| line.0 == item) else {
                return Some(0);
            };
            let cost = (count as f32 * line.2 * multiplier).round();
            (cost.is_finite() && cost > 0.0 && cost < i64::MAX as f32).then_some(cost as i64)
        })
        .ok_or("No eligible lot to sell.")?;
        let quantities = lines.map(|(item, shelf, _)| {
            order.shelves.insert(item.to_owned(), shelf.to_owned());
            order.goods.get(item).copied().unwrap_or(0)
        });
        if !order.fits(self) {
            return Err("Market storage is full.");
        }
        if !self.can_pay_from_treasury(buyer, order.value) {
            return Err("The market cannot pay for the whole lot.");
        }
        Ok((
            MaterialQuote {
                quantities,
                value: order.value,
            },
            order,
            slots,
        ))
    }

    pub fn quote_lot<const N: usize>(
        &self,
        buyer: &str,
        bag: &Inventory,
        lines: &[(&str, &str, f32); N],
        multiplier: f32,
        reserve: ShelterStock,
    ) -> Result<MaterialQuote<N>, &'static str> {
        self.quoted_lot(buyer, bag, lines, multiplier, reserve)
            .map(|(quote, ..)| quote)
    }

    pub fn sell_lot<const N: usize>(
        &mut self,
        offer: LotOffer<'_, N>,
        bag: &mut Inventory,
        expected: MaterialQuote<N>,
    ) -> Result<(), &'static str> {
        self.sell_surplus(offer, bag, Some(expected)).map(|_| ())
    }

    pub fn sell_surplus<const N: usize>(
        &mut self,
        offer: LotOffer<'_, N>,
        bag: &mut Inventory,
        expected: Option<MaterialQuote<N>>,
    ) -> Result<MaterialQuote<N>, &'static str> {
        let LotOffer {
            buyer,
            actor,
            lines,
            multiplier,
            reserve,
        } = offer;
        let (quote, order, slots) = self.quoted_lot(buyer, bag, lines, multiplier, reserve)?;
        if expected.is_some_and(|shown| quote != shown) {
            return Err("Market offer changed.");
        }
        order
            .settle(self, buyer, actor, bag, slots)
            .then_some(quote)
            .ok_or("Market payment failed. You kept your goods.")
    }

    pub(super) fn move_bids(&mut self, change: super::CitizenMove) {
        let previous = bid_key(change.from);
        for lot in self.black_market.lots.values_mut() {
            if lot.highest_bidder.as_deref() == Some(previous.as_str()) {
                lot.highest_bidder = Some(bid_key(change.to));
            }
        }
    }

    /// Return an unpaid, reserved item once. Unidentified older sellers have
    /// no proof of payment or stock origin, so preserve those lots untouched.
    pub fn release_bids(&mut self, citizen: Option<u64>, offer: AuctionOffer<'_>) {
        let bidder = citizen.map(bid_key);
        let target = bidder.as_deref().unwrap_or("player");
        let seller = format!("till:{}", offer.till);
        let (item, key) = offer.cargo;
        let stock = &mut self.town_stock.shop_stock;
        self.black_market.lots.retain(|_, lot| {
            let Some(winner) = lot.highest_bidder.as_deref() else {
                return true;
            };
            // Old Topside bids with the plain player key predate citizen ownership.
            if winner != target {
                return true;
            }
            if lot.seller == seller && (lot.item == item || lot.item == key) {
                let qty = stock.entry(key.to_owned()).or_default();
                if let Some(next) = qty.checked_add(1) {
                    *qty = next;
                    return false;
                }
            }
            if citizen.is_some() {
                // A retry may reuse the live ID. Never give its replacement
                // an unresolved personal claim or convert it to a faction bid.
                lot.highest_bidder = Some(format!("archived:{winner}"));
            }
            true
        });
    }

    /// Personal purchases require a staged pack. Factions receive durable holdings.
    pub(super) fn settle_lot(
        &mut self,
        id: u64,
        household: Option<(&str, u64)>,
        delivery: Option<(&mut Inventory, Inventory)>,
        day: u32,
    ) -> bool {
        let Some(lot) = self.black_market.lots.get(&id) else {
            return false;
        };
        let Some(winner) = lot.highest_bidder.as_deref() else {
            return false;
        };
        if lot.days_left != 0 || lot.item.is_empty() {
            return false;
        }
        let mut accounts = crate::economy::Accounts {
            ledger: &mut self.npc_finances,
            banks: &mut self.banks,
            household,
            credits: &mut self.economy.faction_credits,
            tills: &mut self.town_stock.shop_treasury,
        };
        let holdings = &mut self.economy.raided_loot;
        let quantity = match &delivery {
            Some(_) if household.is_some_and(|(name, _)| name == winner) => None,
            None if accounts.actor(winner).is_none()
                && winner != "player"
                && !winner.starts_with("citizen:")
                && !winner.starts_with("archived:") =>
            {
                let old = holdings
                    .get(winner)
                    .and_then(|goods| goods.get(&lot.item))
                    .copied()
                    .unwrap_or(0);
                let Some(next) = old.checked_add(1) else {
                    return false;
                };
                Some(next)
            }
            _ => return false,
        };
        if !accounts.pay(winner, &lot.seller, lot.highest_bid) {
            return false;
        }
        if let Some((bag, staged)) = delivery {
            *bag = staged;
        }
        if let Some(next) = quantity {
            holdings
                .entry(winner.to_owned())
                .or_default()
                .insert(lot.item.clone(), next);
        }
        self.chronicle.record(
            day,
            "black_market",
            &[winner],
            format!(
                "{winner} won {} at secret auction ({} cr).",
                lot.item, lot.highest_bid
            ),
        );
        self.black_market.lots.remove(&id);
        true
    }

    pub fn auction(
        &mut self,
        person: Representative,
        bag: &mut Inventory,
        items: &ItemRegistry,
        tick: u64,
        offer: AuctionOffer<'_>,
    ) -> Result<String, String> {
        let AuctionOffer { cargo, till, price } = offer;
        let actor = person.account;
        if !self
            .npc_finances
            .worker(actor)
            .is_some_and(|a| a.player_controlled)
        {
            return Err("Household account unavailable.".into());
        }
        let bidder = bid_key(person.citizen);
        let name = bidder.as_str();
        let claim = self
            .black_market
            .lots
            .iter()
            .find(|(_, lot)| lot.days_left == 0 && lot.highest_bidder.as_deref() == Some(name));
        let open = self.black_market.lots.iter().find(|(_, lot)| {
            lot.days_left > 0
                && lot.seller != name
                && lot.seller != "player"
                && !lot
                    .highest_bidder
                    .as_deref()
                    .is_some_and(|v| v == "player" || v.starts_with("archived:"))
        });
        let Some((&id, lot)) = claim.or(open) else {
            let (item, key) = cargo;
            if self.town_stock.stock_of(key) == 0 {
                if self
                    .black_market
                    .lots
                    .values()
                    .any(|lot| lot.highest_bidder.as_deref() == Some("player"))
                {
                    return Err("Older bid has no payment receipt. No new charge was made.".into());
                }
                return Err("No lots available. Check back after a cargo sale.".into());
            }
            let seller = format!("till:{till}");
            let next = self
                .black_market
                .next_id
                .checked_add(1)
                .ok_or("No lot number available.")?;
            if price <= 10
                || name.is_empty()
                || name == seller
                || self.black_market.lots.contains_key(&next)
                || items.def(item).is_none()
                || !self.can_purchase(actor, price, Some(till), Some((key, 1)))
                || !self.town_stock.shop_treasury.contains_key(till)
            {
                return Err(format!(
                    "Cannot open a ${price} bid for {item}. Nothing was taken."
                ));
            }
            // Reserve one real item. The winner pays only when it can be delivered.
            if !self.town_stock.take_stock(key, 1) {
                return Err("Lot unavailable.".into());
            }
            let id = self.black_market.post_lot(item, seller, price - 1, 1, 0.75);
            let placed = self.black_market.place_bid(id, name, price);
            debug_assert!(placed);
            return Ok(format!(
                "Bid ${price} for {item}. Collect and pay tomorrow."
            ));
        };
        let item = if lot.item == cargo.1 {
            cargo.0.to_owned()
        } else {
            lot.item.clone()
        };
        let price = lot.highest_bid;
        if lot.days_left > 0 {
            if lot.highest_bidder.as_deref() == Some(name) {
                return Ok(format!(
                    "Leading at ${price} for {item}. Collect after closing."
                ));
            }
            let bid = price.checked_add(100).ok_or("Bid too high.")?;
            if bid <= 0
                || !self.npc_finances.can_spend(actor, bid)
                || !self.black_market.place_bid(id, name, bid)
            {
                return Err(format!("Cannot bid ${bid} for {item}."));
            }
            return Ok(format!("Bid ${bid} for {item}. Payment due on collection."));
        }
        let staged = crate::crafting::fill_from(
            bag.clone(),
            items,
            &[(&item, 1)],
            tick,
            crate::world_lifecycle::ResolutionPath::Buy,
        )?;
        if !self.settle_lot(
            id,
            Some((name, actor)),
            Some((bag, staged)),
            self.factions.day,
        ) {
            return Err(format!(
                "Cannot settle ${price} for {item}. Claim retained."
            ));
        }
        Ok(format!("Collected {item} for ${price}."))
    }

    pub fn license_design(
        &mut self,
        actor: u64,
        owner: &str,
        licensee: &str,
        rate: u32,
    ) -> Result<String, &'static str> {
        if owner == licensee || licensee.is_empty() || rate == 0 {
            return Err("Invalid license terms.");
        }
        let design = self
            .prototypes
            .iter()
            .rev()
            .find(|p| p.designer_actor_id == actor)
            .ok_or("Create your own prototype first.")?;
        let name = design.custom_name.clone();
        if !self.patents.register_patent(&name, owner, rate, false) {
            return Err("This design is already registered.");
        }
        let licensed = self.patents.license(&name, licensee);
        debug_assert!(licensed);
        Ok(name)
    }

    pub fn start_business(
        &mut self,
        actor: u64,
        seed: u64,
        kind: crate::organizations::OrgKind,
        capital: i64,
        district: &str,
    ) -> Option<u64> {
        self.orgs.start_business(
            &mut self.npc_finances,
            &self.properties,
            &mut self.economy.market.prices,
            crate::organizations::BusinessCharter {
                seed,
                kind,
                actor,
                capital,
                district,
            },
        )
    }

    pub fn hire_member(
        &mut self,
        id: u64,
        recruiter: u64,
        candidate: u64,
        rank: crate::organizations::OrgRank,
        salary: i64,
        signing: i64,
    ) -> bool {
        let offer = crate::organizations::SpecialistOffer {
            rank,
            salary,
            signing,
            company_pays: false,
        };
        self.orgs.hire(
            &mut self.npc_finances,
            &self.properties,
            id,
            recruiter,
            candidate,
            offer,
        )
    }

    pub fn specialist_terms(
        &self,
        founder: u64,
    ) -> Result<(u64, crate::organizations::SpecialistOffer), &'static str> {
        let org = self
            .orgs
            .orgs
            .values()
            .find(|org| org.founder_id == founder)
            .ok_or("Found an organization first.")?;
        let org = self
            .trading_org(org.id)
            .ok_or("Company unavailable or assets frozen.")?;
        if org.operating_sites(&self.properties).next().is_none() {
            return Err("Claim a parcel you own or lease before hiring.");
        }
        let account = self
            .npc_finances
            .worker(founder)
            .ok_or("Founder unavailable.")?;
        let offer = org
            .specialist_offer(account.autonomous())
            .ok_or("Company cannot fund a specialist.")?;
        Ok((org.id, offer))
    }

    pub fn hire_specialist(
        &mut self,
        founder: u64,
        candidate: u64,
        shown: (u64, crate::organizations::SpecialistOffer),
    ) -> bool {
        if self.specialist_terms(founder) != Ok(shown) {
            return false;
        }
        self.orgs.hire(
            &mut self.npc_finances,
            &self.properties,
            shown.0,
            founder,
            candidate,
            shown.1,
        )
    }

    /// An inaccessible warehouse must neither sell nor suppress a replacement
    /// order. A detached roster entry cannot confer ownership.
    fn trading_org(&self, id: u64) -> Option<&crate::organizations::Organization> {
        let org = self.orgs.orgs.get(&id)?;
        org.role(id, org.founder_id)?;
        (!self.sanctions.has_frozen_assets(&org.name)).then_some(org)
    }

    pub fn can_run_factory(&self, actor: u64, id: u64) -> bool {
        self.npc_finances.worker(actor).is_some()
            && self
                .trading_org(id)
                .and_then(|org| org.role(id, actor))
                .is_some_and(|role| role.rank.permissions().can_queue_production)
    }

    pub fn pay_supplier(&mut self, actor: u64, id: u64, supplier: &str, amount: i64) -> bool {
        let Some(org) = self.trading_org(id) else {
            return false;
        };
        if amount <= 0
            || org.treasury < amount
            || self.npc_finances.worker(actor).is_none()
            || !org
                .role(id, actor)
                .is_some_and(|r| r.rank.permissions().can_spend_treasury)
        {
            return false;
        }
        let Some(org) = self.orgs.orgs.get_mut(&id) else {
            return false;
        };
        let Some(till) = self.town_stock.shop_treasury.get_mut(supplier) else {
            return false;
        };
        let Some(next) = till.checked_add(amount) else {
            return false;
        };
        org.treasury -= amount;
        *till = next;
        true
    }

    pub fn factory_design(&self, actor: u64, id: u64) -> Option<usize> {
        self.authorized_design(actor, Some(id))
    }

    /// A site without a designated employer may only use personal work
    /// or the work of an organization this actor can operate.
    pub fn authorized_design(&self, actor: u64, factory: Option<u64>) -> Option<usize> {
        if self.npc_finances.worker(actor).is_none()
            || factory.is_some_and(|id| !self.can_run_factory(actor, id))
        {
            return None;
        }
        self.prototypes.iter().rposition(|p| match p.org_id {
            Some(owner) => {
                factory.map_or_else(|| self.can_run_factory(actor, owner), |id| id == owner)
            }
            None => p.designer_actor_id == actor,
        })
    }

    pub fn research_design(
        &mut self,
        actor: u64,
        household: u64,
        experience: f32,
        charge: Option<(u64, i64)>,
    ) -> Option<(String, u32, f32)> {
        let index = self.authorized_design(actor, charge.map(|(id, _)| id))?;
        if let Some((id, amount)) = charge
            && (!self.factory_powered() || !self.pay_supplier(actor, id, "hardware", amount))
        {
            return None;
        }
        let design = &mut self.prototypes[index];
        let multiplier = crate::item_gen::overclock_prototype(design, 1);
        let result = (design.custom_name.clone(), design.item.tier, multiplier);
        if experience > 0.0 {
            let _ = self
                .skills_for(actor, household)
                .gain_xp(crate::skill_tree::Discipline::Engineering, experience);
        }
        Some(result)
    }

    pub fn factory_order(&self, actor: u64, id: u64) -> (&str, i64, u32) {
        self.factory_design(actor, id)
            .map(|i| &self.prototypes[i])
            .map(|p| (p.id.as_str(), p.unit_production_cost, p.production_days))
            .unwrap_or((Self::FRAME, Self::FRAME_COST, 1))
    }

    pub fn factory_powered(&self) -> bool {
        self.municipal_grid
            .is_utility_online(crate::power::UtilityKind::Power)
    }

    const FRAME: &'static str = "alloy_frame";
    const FRAME_COST: i64 = 40;
    pub const FACTORY_BATCH: u32 = 5;
    pub const FOUNDRY_STOCK: &'static str = "foundry_ingots";
    pub const FOUNDRY_SCRAP: u32 = 2;

    /// A heat, its physical input and the full delivery are one transaction.
    /// Never pay into a missing vault or count the same ingots in two stores.
    pub fn run_foundry(
        &mut self,
        bag: &mut Inventory,
        reserve: ShelterStock,
    ) -> Result<crate::bunker_foundry::ForgedAlloy, &'static str> {
        use crate::bunker_foundry::MetalStock;
        if !self.municipal_grid.is_device_powered("smelter_foundry") {
            return Err("Foundry offline. Restore power.");
        }
        Self::check_foundry_input(bag, reserve)?;
        let mut next = self.foundry.clone();
        let alloy = next
            .smelt_alloy(MetalStock::Iron, MetalStock::StormCrystal, 1)
            .filter(|batch| batch.ingots > 0)
            .ok_or("Foundry could not finish this batch.")?;
        self.town_stock
            .stock_of(Self::FOUNDRY_STOCK)
            .checked_add(alloy.ingots)
            .ok_or("Foundry stock is full.")?;
        if !bag.take_with(None, "scrap", Self::FOUNDRY_SCRAP) {
            return Err("Bring more scrap to the foundry.");
        }
        self.town_stock.add_stock(Self::FOUNDRY_STOCK, alloy.ingots);
        self.foundry = next;
        Ok(alloy)
    }

    pub fn factory_charge(&self, actor: u64, id: u64) -> Result<FactoryCharge, &'static str> {
        let (item, cost, _) = self.factory_order(actor, id);
        self.plan_factory(actor, id, item, Self::FACTORY_BATCH, cost)
    }

    pub fn queue_factory_batch(
        &mut self,
        actor: u64,
        id: u64,
        household: u64,
    ) -> Result<String, &'static str> {
        let (item, cost, days) = self.factory_order(actor, id);
        let item = item.to_owned();
        let qty = Self::FACTORY_BATCH;
        self.order_factory(actor, id, &item, qty, cost, days)?;
        self.skills_for(actor, household)
            .gain_xp(crate::skill_tree::Discipline::Leadership, 50.0);
        Ok(format!(
            "Queued {qty} x {item} ({days} work days) at Org #{id}."
        ))
    }

    // Retain obsolete IDs in the save. They cannot fill a live order,
    // drain the market till or hide a later usable stack in the same store.
    fn factory_product(&self, item: &str) -> bool {
        matches!(item, "bandage" | Self::FRAME)
            || self.town_stock.production_inputs(item).is_some()
            || self.prototypes.iter().any(|design| design.id == item)
    }

    pub fn factory_pickup(&self, id: u64) -> Option<(&str, u32)> {
        self.trading_org(id)?
            .warehouse
            .iter()
            .find(|(item, qty)| **qty > 0 && self.factory_product(item))
            .map(|(item, &qty)| (item.as_str(), qty.min(5)))
    }

    pub fn collect_factory(
        &mut self,
        actor: u64,
        id: u64,
        bag: &mut Inventory,
        items: &ItemRegistry,
        tick: u64,
    ) -> Result<Option<String>, String> {
        if !self.can_run_factory(actor, id) {
            return Err("Factory access required.".into());
        }
        let Some((key, qty)) = self.factory_pickup(id) else {
            return Ok(None);
        };
        let key = key.to_owned();
        let filled = crate::crafting::fill_from(
            bag.clone(),
            items,
            &[(key.as_str(), qty)],
            tick,
            crate::world_lifecycle::ResolutionPath::Craft,
        )?;
        if !self
            .orgs
            .withdraw_warehouse(id, &[(key.clone(), qty)].into())
        {
            return Err("Warehouse stock changed. Nothing collected.".into());
        }
        *bag = filled;
        Ok(Some(format!("Collected {qty} x {key} from the warehouse.")))
    }

    fn plan_factory(
        &self,
        actor: u64,
        id: u64,
        item: &str,
        qty: u32,
        cost: i64,
    ) -> Result<FactoryCharge, &'static str> {
        if !self.can_run_factory(actor, id) {
            return Err("Factory access required.");
        }
        if !self.factory_powered() {
            return Err("Factory paused. Restore town power.");
        }
        let bill = cost
            .checked_mul(i64::from(qty))
            .filter(|n| *n > 0)
            .ok_or("Invalid order.")?;
        if self.orgs.orgs[&id].treasury < bill {
            return Err("Not enough company funds.");
        }
        let stock = &self.town_stock;
        let mut inputs = std::collections::BTreeMap::new();
        let missing = "Missing production materials. No charge.";
        let supplier = if stock
            .plan_recipe(item, qty, &mut inputs)
            .map_err(|_| missing)?
        {
            "hardware"
        } else if item == "bandage" {
            if !qty.is_multiple_of(3) {
                return Err("Clinic packs contain three bandages.");
            }
            if stock.reserve_material("med_cabinet", qty / 3, &mut inputs) != 0 {
                return Err(missing);
            }
            "town_civic"
        } else if self
            .factory_design(actor, id)
            .is_some_and(|i| self.prototypes[i].id == item)
        {
            let remaining = stock.reserve_material("scrap", qty, &mut inputs);
            if stock.reserve_material(Self::FOUNDRY_STOCK, remaining, &mut inputs) != 0 {
                return Err(missing);
            }
            "hardware"
        } else {
            return Err("No production recipe for this item.");
        };
        let balance = stock
            .shop_treasury
            .get(supplier)
            .and_then(|n| n.checked_add(bill))
            .ok_or("Supplier cannot accept payment.")?;
        Ok(FactoryCharge {
            inputs,
            supplier,
            balance,
            total: bill,
        })
    }

    fn order_factory(
        &mut self,
        actor: u64,
        id: u64,
        item: &str,
        qty: u32,
        cost: i64,
        days: u32,
    ) -> Result<(), &'static str> {
        let FactoryCharge {
            inputs,
            supplier,
            balance,
            ..
        } = self.plan_factory(actor, id, item, qty, cost)?;
        if !self.orgs.queue_production(id, item, qty, cost, days) {
            return Err("Order refused. Check company funds.");
        }
        let stock = &mut self.town_stock;
        for (key, units) in inputs {
            let spent = stock.take_stock(&key, units);
            debug_assert!(spent);
            stock.record_use(&mut self.economy.market, &key, units);
        }
        stock.shop_treasury.insert(supplier.into(), balance);
        Ok(())
    }

    /// The saved clock schedules deliveries. Both runs need electricity.
    const FREIGHT_PRICE: u32 = 1;

    /// The smaller run also uses the water network.
    pub fn deliver_freight(
        &mut self,
        pending: &super::work::PendingInputs,
        small: bool,
        large: bool,
        lines: impl IntoIterator<Item = (&'static str, u32, &'static str)>,
        routes: &crate::economy::StoreRoutes,
        suppliers: &mut [crate::economy::Supplier<'_>],
    ) {
        use crate::power::UtilityKind;
        if !self.municipal_grid.is_utility_online(UtilityKind::Power) {
            return;
        }
        let water = self.municipal_grid.is_utility_online(UtilityKind::Water);
        let units = 2 * u32::from(small && water) + 4 * u32::from(large);
        if units == 0 {
            return;
        }
        suppliers.sort_unstable_by_key(|store| store.id);
        self.town_stock.receive_freight(
            &mut self.supply_history,
            pending,
            (units, Self::FREIGHT_PRICE),
            lines,
            routes,
            suppliers,
        );
    }

    /// Unpaid warehouse goods and unfinished orders remain distinct from
    /// the loose inputs the market already owns.
    pub fn production_supply(&self, item: &str) -> (u32, u32) {
        if !self.factory_product(item) {
            return (0, 0);
        }
        let (mut ready, mut pending) = (0u32, 0u32);
        for producer in self.orgs.orgs.keys().filter_map(|&id| self.trading_org(id)) {
            ready = ready.saturating_add(producer.warehouse.get(item).copied().unwrap_or(0));
            for order in producer
                .production
                .iter()
                .filter(|order| order.item_id == item)
            {
                pending = pending.saturating_add(order.qty);
            }
        }
        (ready, pending)
    }

    fn unmet_production(&self, demand: &crate::economy::StreetDemand, item: &str) -> bool {
        let missing = demand.missing(&self.town_stock, item);
        if missing == 0 {
            return false;
        }
        let (ready, pending) = self.production_supply(item);
        ready.saturating_add(pending) < missing
    }

    /// Apply the existing outage premium once per scarce commodity, even
    /// when several empty counters want it. Never reprice securities.
    pub fn outage_shortages(&mut self) -> Vec<String> {
        use crate::power::UtilityKind;
        if self.municipal_grid.is_utility_online(UtilityKind::Water) && self.factory_powered() {
            return Vec::new();
        }
        let demand = self.town_stock.street_demand();
        let scarce: std::collections::BTreeSet<_> = demand
            .inputs
            .keys()
            .filter(|item| self.unmet_production(&demand, item))
            .map(|item| self.town_stock.commodity(item).to_owned())
            .filter(|good| self.share_price(good).is_none())
            .collect();
        let mut changed = Vec::new();
        for good in scarce {
            let Some(price) = self.economy.market.prices.get_mut(&good) else {
                continue;
            };
            if price.is_finite() && *price > 0.0 && *price < 3_000.0 {
                *price = (*price * 1.12).min(3_000.0);
                changed.push(good);
            }
        }
        changed
    }

    /// A projection of work on existing orders if the day closed now.
    /// No forecast of later attendance, new orders or warehouse sales.
    pub fn queued_shift(&self, company: u64) -> Option<(u32, u32, Option<u64>)> {
        let org = self.trading_org(company)?;
        let backlog = org.queued_work_days();
        if backlog == 0 {
            return None;
        }
        let mut assigned = self.assignments();
        self.wages.attendance(&mut assigned);
        let shift = crate::organizations::FactoryDay::staff(&self.orgs, &assigned)
            .remove(&company)
            .unwrap_or_default();
        let work = if self.factory_powered() {
            backlog.min(shift.capacity())
        } else {
            0
        };
        Some((work, backlog, shift.engineers.first().copied()))
    }

    pub(super) fn operating_factories(&self) -> std::collections::BTreeSet<u64> {
        if !self.factory_powered() {
            return Default::default();
        }
        self.orgs
            .orgs
            .keys()
            .copied()
            .filter(|&id| {
                self.trading_org(id)
                    .is_some_and(|org| !org.production.is_empty())
            })
            .collect()
    }

    fn check_foundry_input(bag: &Inventory, reserve: ShelterStock) -> Result<(), &'static str> {
        reserve.check_input("scrap", bag.count_with(None, "scrap"), Self::FOUNDRY_SCRAP)
    }

    /// Only a company that can fund a real shortage sends a worker to
    /// contribute personal scrap. A later order cancels the trip.
    pub fn foundry_needed(
        &self,
        actor: u64,
        bag: &Inventory,
        reserve: impl FnOnce() -> ShelterStock,
    ) -> bool {
        if !self.factory_powered()
            || self
                .npc_finances
                .worker(actor)
                .is_none_or(|a| a.player_controlled)
            || !self.municipal_grid.is_device_powered("smelter_foundry")
            || !self.orgs.orgs.values().any(|org| {
                org.kind == crate::organizations::OrgKind::Company
                    && org.founder_id == actor
                    && org.treasury >= Self::FRAME_COST
                    && self.can_run_factory(actor, org.id)
            })
        {
            return false;
        }
        self.town_stock
            .production_shortage(Self::FRAME, 1)
            .is_some_and(|(id, _)| id == "scrap")
            && self.unmet_production(&self.town_stock.street_demand(), Self::FRAME)
            && Self::check_foundry_input(bag, reserve()).is_ok()
    }

    /// Count unfinished batches, unsold warehouse stock and paid goods
    /// together. A second company sees the first company's order immediately.
    fn supply_shop(
        &mut self,
        company: u64,
        demand: &crate::economy::StreetDemand,
        item: &str,
        batch: u32,
        cost: i64,
    ) -> bool {
        let Some(org) = self.orgs.orgs.get(&company) else {
            return false;
        };
        let actor = org.founder_id;
        if org.kind != crate::organizations::OrgKind::Company
            || batch == 0
            || self
                .npc_finances
                .worker(actor)
                .is_none_or(|a| a.player_controlled)
            || self.sanctions.has_frozen_assets(&org.name)
            || (item == "bandage" && self.town_stock.stock_of("med_cabinet") <= 1)
        {
            return false;
        }
        self.unmet_production(demand, item)
            && self
                .order_factory(actor, company, item, batch, cost, 1)
                .is_ok()
    }

    pub fn supply_shops(&mut self, company: u64) -> Option<(String, u32)> {
        // A newly founded company can fund the base shift immediately.
        // Extra shifts are known only after attendance closes.
        let org = self.trading_org(company)?;
        if crate::organizations::FactoryDay::spare(None, org) == 0 {
            return None;
        }
        let demand = self.town_stock.street_demand();
        self.order_shortage(company, &demand)
    }

    fn order_shortage(
        &mut self,
        company: u64,
        demand: &crate::economy::StreetDemand,
    ) -> Option<(String, u32)> {
        let catalog = demand
            .inputs
            .keys()
            .filter(|id| !matches!(id.as_str(), "bandage" | "alloy_frame"))
            .map(|id| (id.as_str(), 1, 40));
        for (item, qty, cost) in [("bandage", 3, 20), (Self::FRAME, 1, Self::FRAME_COST)]
            .into_iter()
            .chain(catalog)
        {
            if item != "bandage"
                && item != "alloy_frame"
                && self.town_stock.production_inputs(item).is_none()
            {
                continue;
            }
            if self.supply_shop(company, demand, item, qty, cost) {
                return Some((item.to_owned(), qty));
            }
        }
        None
    }

    /// Sell existing inventory before today's production finishes. Rotate the
    /// first seller so the same warehouse cannot always empty a small till.
    pub(super) fn warehouse_sales(
        &mut self,
        household: Option<u64>,
        shifts: Option<&mut crate::organizations::FactoryDay<'_>>,
    ) -> std::collections::BTreeMap<u64, i64> {
        self.warehouse_sales_at(u64::from(self.factions.day), household, 0, shifts, None)
    }

    pub(super) fn warehouse_sales_at(
        &mut self,
        cycle: u64,
        household: Option<u64>,
        broadcast_bonus: u32,
        mut shifts: Option<&mut crate::organizations::FactoryDay<'_>>,
        freight_site: Option<([i32; 3], u64)>,
    ) -> std::collections::BTreeMap<u64, i64> {
        let mut receipts = std::collections::BTreeMap::new();
        let mut ids: Vec<_> = self
            .orgs
            .orgs
            .iter()
            .filter_map(|(&key, org)| (key == org.id).then_some(key))
            .collect();
        if ids.is_empty() {
            return receipts;
        }
        let first = cycle as usize % ids.len();
        ids.rotate_left(first);
        let mut extra = self
            .robotics
            .units
            .values()
            .filter(|r| {
                r.owner == "player"
                    && r.active
                    && r.battery > 0.05
                    && r.kind == crate::robotics::BotKind::HaulerBot
            })
            .count() as u32;
        let demand = self.town_stock.street_demand();
        // Give every warehouse a chance to fill shortages before ordinary
        // trade. Each seller still gets at most one shipment per day.
        for urgent in [true, false] {
            for &id in &ids {
                if receipts.contains_key(&id) {
                    continue;
                }
                let owned = Some(self.orgs.orgs[&id].founder_id) == household;
                let base_limit = 2u32.saturating_add(broadcast_bonus);
                let limit = base_limit.saturating_add(if owned { extra } else { 0 });
                if let Some((units, net)) = self.sell_warehouse(
                    id,
                    limit,
                    &demand,
                    urgent,
                    shifts.as_deref_mut().map(|day| &mut *day.history),
                ) {
                    extra = extra.saturating_sub(units.saturating_sub(base_limit));
                    if let Some((site, tick)) = freight_site {
                        let (founder, name) = self
                            .orgs
                            .orgs
                            .get(&id)
                            .map(|o| (o.founder_id, o.name.as_str()))
                            .unwrap_or((0, "Factory"));
                        self.supply_history
                            .record(FREIGHT_WAREHOUSE, site, founder, name, units, units)
                            .last_taken = Some(tick);
                    }
                    receipts.insert(id, net);
                }
            }
        }
        for id in ids {
            let Some(org) = self.trading_org(id) else {
                continue;
            };
            if Some(org.founder_id) == household || !self.factory_powered() {
                continue;
            }
            let spare = crate::organizations::FactoryDay::spare(shifts.as_deref(), org);
            // Each automatic recipe takes one day. Recheck every shortage
            // against paid orders, including those placed earlier this pulse.
            for _ in 0..spare {
                if self.order_shortage(id, &demand).is_none() {
                    break;
                }
            }
        }
        receipts
    }

    /// Advance powered factories and ship completed warehouse goods to retail
    /// on the saved intraday freight cadence, preserving daily payroll/tax close.
    #[allow(clippy::too_many_arguments)]
    pub fn step_intraday_production_and_retail(
        &mut self,
        cycle: u64,
        household: Option<u64>,
        broadcast_bonus: u32,
        site: [i32; 3],
        tick: u64,
    ) -> (u32, i64) {
        if !self.factory_powered() {
            return (0, 0);
        }
        let assigned = self.assignments();
        let operating = self.operating_factories();
        let mut factories = std::mem::take(&mut self.wages.factories);
        let produced = self
            .orgs
            .step_intraday_factories(&assigned, &operating, &mut factories);
        let mut shifts =
            crate::organizations::FactoryDay::close(&self.orgs, &assigned, &mut factories);
        let receipts = self.warehouse_sales_at(
            cycle,
            household,
            broadcast_bonus,
            Some(&mut shifts),
            Some((site, tick)),
        );
        drop(shifts);
        self.wages.factories = factories;
        let mut total_net = 0i64;
        for (&org_id, &net) in &receipts {
            if let Some(org) = self.orgs.orgs.get_mut(&org_id) {
                org.daily_revenue = org.daily_revenue.saturating_add(net);
            }
            total_net = total_net.saturating_add(net);
        }
        (produced, total_net)
    }

    fn sell_warehouse(
        &mut self,
        id: u64,
        limit: u32,
        demand: &crate::economy::StreetDemand,
        urgent: bool,
        history: Option<&mut crate::organizations::FactoryHistory>,
    ) -> Option<(u32, i64)> {
        let org = self.trading_org(id)?;
        // Leave delivery money in the till. Actual freight debits it once.
        let delivery_cost = i64::from(demand.deliveries) * i64::from(Self::FREIGHT_PRICE);
        let budget = self
            .town_stock
            .shop_treasury
            .get("market")?
            .checked_sub(delivery_cost)?;
        if budget <= 0 {
            return None;
        }
        // One truck, one bill. Give distinct missing inputs a place before
        // filling spare slots with repeats. Never use the freight reserve.
        let mut order = Intake::default();
        let mut remaining = limit;
        let sanctions = self.sanctions.import_multiplier_for(&org.name);
        for first in [true, false] {
            if remaining == 0 || order.value == budget {
                break;
            }
            for (item, &count) in &org.warehouse {
                if remaining == 0 || order.value == budget {
                    break;
                }
                if count == 0 || !self.factory_product(item) {
                    continue;
                }
                let missing = demand.missing(&self.town_stock, item);
                if urgent != (missing > 0) {
                    continue;
                }
                let default_price = if item == "bandage" { 20.0 } else { 120.0 };
                let price = self
                    .economy
                    .market
                    .prices
                    .get(item)
                    .copied()
                    .unwrap_or(default_price)
                    / sanctions;
                if !price.is_finite() || price <= 0.0 {
                    continue;
                }
                let unit = (price.round() as i64).max(1);
                let packed = order.goods.get(item).copied().unwrap_or(0);
                let available = if urgent { count.min(missing) } else { count };
                let slots = if first && urgent { 1 } else { remaining };
                let affordable = ((budget - order.value) / unit).min(i64::from(slots)) as u32;
                let units = available.saturating_sub(packed).min(affordable);
                if units == 0 {
                    continue;
                }
                order.goods.insert(item.clone(), packed + units);
                order.value += unit * i64::from(units);
                remaining -= units;
            }
            if !urgent {
                break;
            }
        }
        if order.goods.is_empty() || !order.available(self, "market") {
            return None;
        }
        let value = order.value;
        let tax = if org.controlled_deeds.is_empty() {
            0
        } else {
            (value as f64 * f64::from(org.tax_rate.clamp(0.0, 0.25))).round() as i64
        };
        let net = value - tax;
        let next = org.treasury.checked_add(net)?;
        let tills = &mut self.town_stock.shop_treasury;
        let civic = tills
            .get("town_civic")
            .copied()
            .unwrap_or(0)
            .checked_add(tax)?;
        if !self.orgs.withdraw_warehouse(id, &order.goods) {
            return None;
        }
        self.orgs
            .orgs
            .get_mut(&id)
            .expect("validated seller")
            .treasury = next;
        *tills.get_mut("market").expect("validated market") -= value;
        if tax > 0 {
            tills.insert("town_civic".into(), civic);
        }
        if let Some(history) = history {
            for (item, &qty) in &order.goods {
                history.sold(id, item, qty);
            }
        }
        order.receive(self);
        Some((limit - remaining, net))
    }
}
