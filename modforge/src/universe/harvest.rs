//! One inventory commit for finite sources. Borrow the existing owner so
//! saved pools, spent sites and physical crops need no mirrored ledger.
use std::collections::{BTreeMap, BTreeSet};

use crate::economy::ConservedTownStock;
use crate::grow::{self, CropDef, Sown};
use crate::item::{Inventory, ItemRegistry};
use crate::world_lifecycle::ResolutionPath;

impl super::UniverseSim {
    /// Both planting kinds use the same weather footprint. Each occupied
    /// address contributes once to shortages, even with overlapping beds.
    pub fn storm_crop_losses<E>(
        &mut self,
        beds: impl IntoIterator<Item = (E, [i32; 3])>,
        exposed: impl Fn([i32; 3]) -> bool,
        mut ruin_bed: impl FnMut(E),
    ) -> BTreeSet<[i32; 3]> {
        let mut losses = BTreeSet::new();
        self.town_stock.damage_plots(|site| {
            if !exposed(site) {
                return false;
            }
            losses.insert(site);
            true
        });
        for (bed, site) in beds {
            if exposed(site) {
                ruin_bed(bed);
                losses.insert(site);
            }
        }
        self.record_crop_loss(self.factions.day, losses.len() as u32);
        losses
    }

    /// Optional paid work must preserve the prior site condition on failure.
    pub(super) fn water_plot(
        &mut self,
        site: [i32; 3],
        source: &str,
        litres: u32,
        stages: u32,
        payment: Option<(&str, u64, i64)>,
    ) -> Result<(), &'static str> {
        let key = ConservedTownStock::plot_key(site);
        let previous = self.town_stock.node_pools.get(&key).copied();
        if !self.town_stock.irrigate(source, litres, &key, stages) {
            return Err("No water or no empty bed.");
        }
        if let Some((treasury, actor, amount)) = payment
            && !self.pay_from_treasury(treasury, actor, amount)
        {
            let pools = &mut self.town_stock.node_pools;
            if let Some(old) = previous {
                pools.insert(key, old);
            } else {
                pools.remove(&key);
            }
            pools
                .get_mut(source)
                .expect("irrigation debited this source")
                .0 += litres;
            return Err("Payment unavailable. The request is still open.");
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub enum Pool<'a> {
    Stock(&'a str, u32),
    Plot,
}

/// Read the entire old layout first, including empty sites. Never let
/// a destination overwrite a source that has yet to move.
pub(super) fn move_sites<K: Ord, V>(
    rows: &mut BTreeMap<K, V>,
    moves: &[([i32; 3], [i32; 3])],
    key: impl Fn([i32; 3]) -> K,
) {
    let pending: Vec<_> = moves
        .iter()
        .map(|&(from, to)| (key(to), rows.remove(&key(from))))
        .collect();
    for (to, row) in pending {
        if let Some(row) = row {
            rows.insert(to, row);
        } else {
            rows.remove(&to);
        }
    }
}

impl Pool<'_> {
    pub fn ready(
        self,
        history: &super::trade::SupplyHistory,
        site: [i32; 3],
        tick: u64,
        delay: u64,
    ) -> bool {
        let Self::Stock(key, _) = self else {
            return true;
        };
        delay == 0
            || history
                .at(key, site)
                .and_then(|row| row.last_taken)
                .is_none_or(|last| tick.saturating_sub(last) >= delay)
    }

    /// Keep each site's work with its place as the town moves. Remove all
    /// sources before writing destinations so two plots can exchange lots.
    /// The river and scrap balances are town-wide and never move or refill.
    pub fn relocate(
        self,
        stock: &mut ConservedTownStock,
        history: &mut super::trade::SupplyHistory,
        moves: &[([i32; 3], [i32; 3])],
    ) {
        match self {
            Self::Stock(key, _) => history.relocate(key, moves),
            Self::Plot => {
                move_sites(&mut stock.node_pools, moves, ConservedTownStock::plot_key);
                for product in ["irrigation", "harvest"] {
                    history.relocate(product, moves);
                }
            }
        }
    }

    /// A site offer binds the visible balance as well as the amount the
    /// actor can take. A withdrawal elsewhere may change only the former.
    pub fn quote(self, stock: &ConservedTownStock, site: Option<[i32; 3]>) -> Option<HarvestQuote> {
        Some(match self {
            Self::Stock(key, limit) => {
                let remaining = stock.pool_of(key);
                HarvestQuote::Stock {
                    remaining,
                    units: remaining.min(limit),
                }
            }
            Self::Plot => HarvestQuote::Plot(stock.plot_state(site?)),
        })
    }

    /// Planning may ask whether any bed is ready. Settlement always names one.
    pub fn available(self, stock: &ConservedTownStock, site: Option<[i32; 3]>) -> u32 {
        match self.quote(stock, site) {
            Some(HarvestQuote::Stock { units, .. }) => units,
            Some(HarvestQuote::Plot(state)) => u32::from(state == crate::economy::PlotState::Ripe),
            None => u32::from(stock.ripe_plot(None)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HarvestQuote {
    Stock { remaining: u32, units: u32 },
    Plot(crate::economy::PlotState),
}

pub struct Harvest<'a> {
    pub bag: &'a mut Inventory,
    pub items: &'a ItemRegistry,
    pub tick: u64,
}

impl Harvest<'_> {
    fn seed(&self, belt: &Inventory, crops: &[CropDef]) -> Option<usize> {
        crops
            .iter()
            .position(|c| self.bag.count_of(c.seed) > 0 || belt.count_of(c.seed) > 0)
    }

    /// Workers prefer a ripe crop, then replant using their own remaining seed.
    /// Selection never reserves goods. The final claim still checks the bag.
    pub fn field_priority(
        &self,
        belt: &Inventory,
        crops: &[CropDef],
        sown: Option<Sown>,
        today: f32,
    ) -> Option<u8> {
        match sown {
            Some(s) => grow::ripe(crops.get(s.crop)?, s.day, today).then_some(1),
            None => self.seed(belt, crops).map(|_| 0),
        }
    }

    /// A successful sowing and a successful harvest exclude any other
    /// change to this bed until the host publishes its new crop.
    pub fn sow<K: Ord>(
        self,
        touched: &mut BTreeSet<K>,
        site: K,
        belt: &mut Inventory,
        crops: &[CropDef],
        today: f32,
    ) -> Result<Sown, String> {
        if touched.contains(&site) {
            return Err("Bed already tended.".into());
        }
        let crop = self.seed(belt, crops).ok_or("No seed carried.")?;
        let seed = crops[crop].seed;
        if !self.bag.take_one(seed) && !belt.take_one(seed) {
            return Err("No seed carried.".into());
        }
        touched.insert(site);
        Ok(Sown { crop, day: today })
    }

    // All fallible inventory work precedes the source change. Only the
    // owner can claim a source, and failed claims never publish the bag.
    fn commit(self, goods: &[(&str, u32)], claim: impl FnOnce() -> bool) -> Result<(), String> {
        self.commit_from(goods, ResolutionPath::Scavenge, claim)
    }

    fn commit_from(
        self,
        goods: &[(&str, u32)],
        via: ResolutionPath,
        claim: impl FnOnce() -> bool,
    ) -> Result<(), String> {
        if goods.is_empty() || goods.iter().any(|(_, qty)| *qty == 0) {
            return Err("Nothing to gather.".into());
        }
        let filled =
            crate::crafting::fill_from(self.bag.clone(), self.items, goods, self.tick, via)?;
        if !claim() {
            return Err("Already gathered.".into());
        }
        *self.bag = filled;
        Ok(())
    }

    pub fn mine(
        self,
        spent: &mut BTreeSet<(i32, i32, u32)>,
        cell: (i32, i32, u32),
        goods: &[(&str, u32)],
    ) -> Result<(), String> {
        self.commit_from(goods, ResolutionPath::Mined, || spent.insert(cell))
    }

    pub fn once<K: Ord>(
        self,
        spent: &mut BTreeSet<K>,
        site: K,
        goods: &[(&str, u32)],
    ) -> Result<(), String> {
        self.commit(goods, || spent.insert(site))
    }

    pub fn crop<'c, K: Ord>(
        self,
        touched: &mut BTreeSet<K>,
        site: K,
        crops: &'c [CropDef],
        sown: Sown,
        today: f32,
    ) -> Result<&'c CropDef, String> {
        let crop = crops.get(sown.crop).ok_or("Unknown crop.")?;
        if !grow::ripe(crop, sown.day, today) {
            return Err("Not ripe yet.".into());
        }
        let goods = [(crop.food, crop.gives), (crop.seed, crop.seeds_back)];
        let count = if crop.seeds_back == 0 { 1 } else { 2 };
        self.once(touched, site, &goods[..count])?;
        Ok(crop)
    }

    pub fn counted<K: Ord>(
        self,
        spent: &mut BTreeMap<K, u8>,
        site: K,
        limit: u8,
        expected: u8,
        goods: &[(&str, u32)],
    ) -> Result<(), String> {
        self.commit(goods, || {
            if expected >= limit || spent.get(&site).copied().unwrap_or(0) != expected {
                return false;
            }
            spent.insert(site, expected + 1);
            true
        })
    }

    pub fn pool(
        self,
        stock: &mut ConservedTownStock,
        source: Pool<'_>,
        harvest: PoolHarvest<'_>,
        history: &mut super::trade::SupplyHistory,
    ) -> Result<(), String> {
        let PoolHarvest {
            site,
            expected,
            goods,
            citizen,
            name,
            delay,
        } = harvest;
        let tick = self.tick;
        if !source.ready(history, site, tick, delay) {
            return Err("This site was just harvested.".into());
        }
        if expected == 0 || source.available(stock, Some(site)) != expected {
            return Err("The available supply changed.".into());
        }
        self.commit(goods, || {
            match source {
                Pool::Plot => {
                    stock.harvest_pool(&ConservedTownStock::plot_key(site), u32::MAX);
                    let units = goods
                        .iter()
                        .fold(0u32, |total, (_, n)| total.saturating_add(*n));
                    history.record("harvest", site, citizen, name, units, 0);
                }
                Pool::Stock(key, _) => {
                    let taken = stock.harvest_pool(key, expected);
                    history
                        .record(key, site, citizen, name, 0, taken)
                        .last_taken = Some(tick);
                }
            }
            true
        })
    }
}

/// Site and actor details for [`SupplyPickup::pool`].
#[derive(Clone, Copy, Debug)]
pub struct PoolHarvest<'a> {
    pub site: [i32; 3],
    pub expected: u32,
    pub goods: &'a [(&'a str, u32)],
    pub citizen: u64,
    pub name: &'a str,
    pub delay: u64,
}

/// A rebuilt prop must consult the original site's receipt. A noncash
/// alternative consumes the same opportunity as the paid outcome.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct SiteAwards(BTreeMap<String, BTreeMap<String, SiteReceipt>>);

impl SiteAwards {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl super::CitizenHistory for SiteAwards {
    fn relocate(&mut self, change: super::CitizenMove) {
        for receipt in self.0.values_mut().flat_map(|sites| sites.values_mut()) {
            change.remap(&mut receipt.citizen);
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SiteReceipt {
    pub citizen: u64,
    pub name: String,
    pub tick: u64,
    pub amount: i64,
}

#[derive(Clone, Copy)]
pub enum Funding<'a> {
    Branch(&'a str),
    Treasury(&'a str),
}

impl Funding<'_> {
    pub fn available(self, town: &super::UniverseSim, account: u64, amount: i64) -> bool {
        amount >= 0
            && town
                .npc_finances
                .accounts
                .get(&account)
                .is_some_and(|a| a.cash.checked_add(amount).is_some())
            && (amount == 0
                || match self {
                    Self::Branch(name) => town
                        .banks
                        .branches
                        .get(name)
                        .is_some_and(|b| !b.insolvent && i64::from(b.vault_cash) >= amount),
                    Self::Treasury(key) => town.can_pay_from_treasury(key, amount),
                })
    }

    pub fn pay(
        self,
        town: &mut super::UniverseSim,
        account: u64,
        amount: i64,
    ) -> Result<(), &'static str> {
        if amount == 0 && self.available(town, account, amount) {
            return Ok(());
        }
        self.settle(&mut town.banks, &mut town.town_stock, amount, || {
            town.npc_finances.credit(account, amount)
        })
        .then_some(())
        .ok_or("Payment unavailable. Try again later.")
    }

    /// Reserve the full debit before accepting a receipt. A refused receipt costs nothing.
    pub(super) fn settle(
        self,
        banks: &mut crate::banking::BankingSystem,
        stock: &mut crate::economy::ConservedTownStock,
        amount: i64,
        receive: impl FnOnce() -> bool,
    ) -> bool {
        if amount <= 0 {
            return false;
        }
        match self {
            Self::Branch(name) => {
                let Some(bank) = banks.branches.get_mut(name) else {
                    return false;
                };
                if bank.insolvent || i64::from(bank.vault_cash) < amount || !receive() {
                    return false;
                }
                bank.vault_cash -= amount as u32;
            }
            Self::Treasury(key) => {
                let Some(funds) = stock.shop_treasury.get_mut(key) else {
                    return false;
                };
                if *funds < amount || !receive() {
                    return false;
                }
                *funds -= amount;
            }
        }
        true
    }
}

#[derive(Clone, Copy)]
pub struct SiteAward<'a> {
    pub source: &'a str,
    pub site: [i32; 3],
    pub funding: Funding<'a>,
    pub amount: i64,
}

impl SiteAward<'_> {
    fn address(&self) -> String {
        let [x, y, z] = self.site;
        format!("{x},{y},{z}")
    }

    pub fn receipt<'a>(&self, history: &'a SiteAwards) -> Option<&'a SiteReceipt> {
        history.0.get(self.source)?.get(&self.address())
    }

    pub fn available(&self, town: &super::UniverseSim, account: u64) -> bool {
        self.funding.available(town, account, self.amount)
    }

    pub fn claim(
        self,
        town: &mut super::UniverseSim,
        account: u64,
        citizen: u64,
        name: &str,
        tick: u64,
    ) -> Result<(), &'static str> {
        if self.receipt(&town.site_awards).is_some() {
            return Err("Already claimed here.");
        }
        if !town
            .npc_finances
            .represents_worker(super::trade::Representative { account, citizen })
        {
            return Err("The claimant changed. Nothing collected.");
        }
        self.funding.pay(town, account, self.amount)?;
        town.site_awards
            .0
            .entry(self.source.to_owned())
            .or_default()
            .insert(
                self.address(),
                SiteReceipt {
                    citizen,
                    name: name.to_owned(),
                    tick,
                    amount: self.amount,
                },
            );
        Ok(())
    }
}
