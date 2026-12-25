//! Whole litres stay in the saved town pool. The open litre and usage
//! counters travel with the slot, without changing the binary town layout.
use super::UniverseSim;
use crate::economy::ConservedTownStock;
use crate::flourishing::{FavorKind, NoticeboardFavor};
use crate::fluid;
use crate::hud::{Holder, SlotRef};
use crate::item::{Inventory, ItemRegistry, ItemStack};
use crate::persona::Persona;

pub const WELL: &str = "town_well_liters";

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Well {
    remainder: f32,
    pub drinking: f64,
    pub animals: f64,
    pub irrigation: u64,
    pub engines: u64,
    pub hydrants: u64,
}

impl Well {
    pub fn is_empty(&self) -> bool {
        self.remainder == 0.0
            && self.drinking == 0.0
            && self.animals == 0.0
            && self.irrigation == 0
            && self.engines == 0
            && self.hydrants == 0
    }

    pub fn restore(&mut self, stock: &mut ConservedTownStock, legacy: f32) {
        if legacy.is_finite() && legacy > 0.0 {
            self.remainder += legacy;
        }
        self.normalize(stock);
    }

    pub(super) fn normalize(&mut self, stock: &mut ConservedTownStock) {
        if let Some((level, cap)) = stock.node_pools.get_mut(WELL) {
            let whole = self.remainder.floor() as u32;
            *level = level.saturating_add(whole).min(*cap);
            self.remainder = if *level == *cap {
                0.0
            } else {
                self.remainder - whole as f32
            };
        }
    }

    pub fn litres(&self, stock: &ConservedTownStock) -> f32 {
        stock.pool_of(WELL) as f32 + self.remainder
    }

    fn draw(&mut self, stock: &mut ConservedTownStock, requested: f32) -> f32 {
        if !requested.is_finite() || requested <= 0.0 {
            return 0.0;
        }
        let required = (requested - self.remainder).max(0.0).ceil() as u32;
        self.remainder += stock.harvest_pool(WELL, required) as f32;
        let mut taken = 0.0;
        fluid::transfer(&mut self.remainder, &mut taken, requested, requested);
        taken
    }

    pub fn animal_drink(&mut self, stock: &mut ConservedTownStock, serving: f32) -> f32 {
        let taken = self.draw(stock, serving);
        self.animals += f64::from(taken);
        taken
    }

    pub fn serve(
        &mut self,
        stock: &mut ConservedTownStock,
        person: Option<&mut Persona>,
        bottle: Option<&mut ItemStack>,
        items: &ItemRegistry,
        tick: u64,
    ) -> (f32, f32) {
        let thirst = person.as_ref().map_or(0.0, |p| {
            (crate::survival::FULL - p.needs.thirst).max(0.0) / fluid::THIRST_PER_LITRE
        });
        let room = bottle
            .as_ref()
            .map_or(0.0, |stack| fluid::fillable(stack, items));
        let mut water = self.draw(stock, thirst + room);
        let mut drank = 0.0;
        if let Some(p) = person {
            fluid::transfer(&mut water, &mut drank, thirst, thirst);
            if drank > 0.0 {
                p.needs.drink(drank);
                p.memory.did(
                    crate::memory::Did::Done(format!("drank {drank:.2} L at the well")),
                    tick,
                );
            }
        }
        let packed = bottle.map_or(0.0, |stack| fluid::fill(stack, &mut water, items));
        self.remainder += water;
        self.normalize(stock);
        self.drinking += f64::from(drank) + f64::from(packed);
        (drank, packed)
    }

    pub fn refill(&mut self, stock: &mut ConservedTownStock, tank: &str) -> u32 {
        self.transfer(stock, tank, u32::MAX)
    }

    pub(super) fn transfer(
        &mut self,
        stock: &mut ConservedTownStock,
        tank: &str,
        limit: u32,
    ) -> u32 {
        let got = stock.refill(WELL, tank, limit);
        self.engines = self.engines.saturating_add(u64::from(got));
        got
    }
}

impl UniverseSim {
    /// Pressurized consumers share supply. Direct well draws need no pump.
    pub fn water_pump_online(&self) -> bool {
        self.municipal_grid
            .is_utility_online(crate::power::UtilityKind::Water)
            && self.municipal_grid.is_device_powered("water_pump")
    }

    pub fn regenerate_supplies(&mut self) {
        self.town_stock.regen_pools_day();
        self.well.normalize(&mut self.town_stock);
    }

    pub fn well_litres(&self) -> f32 {
        self.well.litres(&self.town_stock)
    }

    pub fn restore_well(&mut self, legacy: f32) {
        self.well.restore(&mut self.town_stock, legacy);
    }

    pub fn serve_well(
        &mut self,
        person: Option<&mut Persona>,
        bottle: Option<&mut ItemStack>,
        items: &ItemRegistry,
        tick: u64,
    ) -> (f32, f32) {
        self.well
            .serve(&mut self.town_stock, person, bottle, items, tick)
    }
}

/// Plot order is the order of the physical beds in the town layout.
/// A posting keeps its plot even if another bed dries out or a worker arrives first.
#[derive(Default, Clone)]
pub struct Garden(pub Vec<[i32; 3]>);

impl Garden {
    pub fn number(&self, id: u64) -> Option<usize> {
        let count = self.0.len() as u64;
        (count > 0).then(|| ((id.saturating_sub(1) % count) + 1) as usize)
    }

    pub fn site(&self, id: u64) -> Option<[i32; 3]> {
        self.0.get(self.number(id)? - 1).copied()
    }

    pub fn plot_number(&self, site: [i32; 3]) -> Option<usize> {
        self.0
            .iter()
            .position(|&at| at == site)
            .map(|index| index + 1)
    }
}

pub struct Irrigation<'a> {
    pub garden: &'a Garden,
    pub treasury: &'a str,
    pub litres: u32,
    pub stages: u32,
    pub household: u64,
    pub xp: f32,
}

impl Irrigation<'_> {
    pub fn request<'a>(
        &self,
        town: &'a UniverseSim,
        citizen: u64,
        site: Option<[i32; 3]>,
    ) -> Option<&'a NoticeboardFavor> {
        town.flourishing
            .requests_for(citizen, FavorKind::WaterGarden)
            .find(|f| {
                self.garden.site(f.id).is_some_and(|at| {
                    site.is_none_or(|pos| at == pos) && self.available(town, Some(at)).is_ok()
                }) && town.can_pay_from_treasury(self.treasury, f.reward_cash)
            })
    }

    pub fn available(
        &self,
        town: &UniverseSim,
        site: Option<[i32; 3]>,
    ) -> Result<(), &'static str> {
        if site.is_some_and(|at| town.town_stock.pool_of(&ConservedTownStock::plot_key(at)) != 0) {
            return Err("This plot is already watered.");
        }
        if !town
            .municipal_grid
            .is_utility_online(crate::power::UtilityKind::Water)
        {
            return Err("Restore town water before watering the garden.");
        }
        if town.town_stock.pool_of(WELL) < self.litres {
            return Err("The well is too low.");
        }
        Ok(())
    }

    pub fn water(
        &self,
        town: &mut UniverseSim,
        site: [i32; 3],
        account: u64,
        citizen: u64,
        person: &mut Persona,
        tick: u64,
    ) -> Result<Option<i64>, &'static str> {
        self.available(town, Some(site))?;
        let job = self
            .request(town, citizen, Some(site))
            .map(|f| (f.id, f.reward_cash));
        town.water_plot(
            site,
            WELL,
            self.litres,
            self.stages,
            job.map(|(_, reward)| (self.treasury, account, reward)),
        )?;
        town.well.irrigation = town.well.irrigation.saturating_add(u64::from(self.litres));
        town.supply_history.record(
            "irrigation",
            site,
            citizen,
            &person.profile.name,
            self.litres,
            0,
        );
        person.memory.did(
            crate::memory::Did::Done("watered the community garden".into()),
            tick,
        );
        if let Some((id, _)) = job {
            let _ = town.flourishing.complete_favor(id, citizen, tick);
            town.credit_service(citizen);
            town.npc_finances.add_pleasure_fraction(account, 0.12);
            let _ = town
                .skills_for(account, self.household)
                .gain_xp(crate::skill_tree::Discipline::Foraging, self.xp);
        }
        Ok(job.map(|(_, reward)| reward))
    }
}

/// A missing supply never turns a plumbed fixture into an open source.
#[derive(Clone, Copy)]
pub enum Outlet {
    Open,
    Tank,
    Offline,
}

impl Outlet {
    pub fn connected(online: bool) -> Self {
        if online { Self::Tank } else { Self::Offline }
    }

    pub fn serving(self, tank: Option<&crate::item::Inventory>) -> f32 {
        match self {
            Self::Open => 1.0,
            Self::Tank => tank.map_or(0.0, fluid::serving_available),
            Self::Offline => 0.0,
        }
    }

    /// Validate the source before draining anything. Drinking and washing
    /// share the same draw, including the last fraction in a tank.
    pub fn consume(
        self,
        tank: Option<&mut Inventory>,
        items: &ItemRegistry,
        source: &str,
        person: &mut Persona,
    ) -> Option<(f32, f32)> {
        let def = items.def(source)?;
        def.food?;
        let portion = self.draw(tank);
        if !portion.is_finite() || portion <= 0.0 {
            return None;
        }
        let health = person.needs.eat_portion(def, portion).ok()?;
        Some((portion, health))
    }

    pub fn draw(self, tank: Option<&mut crate::item::Inventory>) -> f32 {
        match self {
            Self::Open => 1.0,
            Self::Tank => tank.map_or(0.0, fluid::draw_serving),
            Self::Offline => 0.0,
        }
    }

    pub fn fill(
        self,
        tank: Option<&mut crate::item::Inventory>,
        to: &mut ItemStack,
        items: &ItemRegistry,
        limit: f32,
    ) -> f32 {
        let room = fluid::fillable(to, items).min(limit.max(0.0));
        let drawn = match self {
            Self::Open => room,
            Self::Tank => tank.map_or(0.0, |source| fluid::take_from(source, room)),
            Self::Offline => 0.0,
        };
        to.litres += drawn;
        drawn
    }
}

/// One selected vessel pours into the opposite inventory. Storage fills
/// the pack before the belt. Never detach water from its source slot.
pub struct Pour<'a> {
    pub slot: SlotRef,
    pub items: &'a ItemRegistry,
}

impl Pour<'_> {
    pub fn available(&self, pack: &Inventory, belt: &Inventory, store: &Inventory) -> bool {
        let space = |inv: &Inventory| {
            inv.slots
                .iter()
                .flatten()
                .any(|stack| fluid::fillable(stack, self.items) > 0.0)
        };
        let source = match self.slot.holder {
            Holder::Inventory => pack,
            Holder::Hotbar => belt,
            Holder::Container => store,
            _ => return false,
        };
        source
            .slots
            .get(self.slot.index)
            .and_then(Option::as_ref)
            .is_some_and(fluid::drawable)
            && if self.slot.holder == Holder::Container {
                space(pack) || space(belt)
            } else {
                space(store)
            }
    }

    pub fn apply(&self, pack: &mut Inventory, belt: &mut Inventory, store: &mut Inventory) -> f32 {
        if !self.available(pack, belt, store) {
            return 0.0;
        }
        let (source, first, next) = match self.slot.holder {
            Holder::Inventory => (pack, store, None),
            Holder::Hotbar => (belt, store, None),
            Holder::Container => (store, pack, Some(belt)),
            _ => return 0.0,
        };
        let Some(from) = source.slots[self.slot.index].as_mut() else {
            return 0.0;
        };
        let moved = fluid::pour_into(first, &mut from.litres, self.items);
        moved
            + next.map_or(0.0, |inv| {
                fluid::pour_into(inv, &mut from.litres, self.items)
            })
    }
}

/// A slot alone cannot distinguish an empty bottle from a partly full
/// replacement. Keep the original water and free capacity in the offer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Bottle {
    pub slot: SlotRef,
    contents: u32,
    room: u32,
}

impl Bottle {
    pub fn select(
        pack: &Inventory,
        belt: Option<&crate::hud::Hotbar>,
        items: &ItemRegistry,
        accepts: impl Fn(&ItemStack) -> bool,
    ) -> Option<Self> {
        let at = |inv: &Inventory, holder, index: usize| {
            let stack = inv.slots.get(index)?.as_ref()?;
            let room = fluid::fillable(stack, items);
            (room > 0.0 && accepts(stack)).then_some(Self {
                slot: SlotRef { holder, index },
                contents: stack.litres.to_bits(),
                room: room.to_bits(),
            })
        };
        if let Some(bar) = belt {
            let bottle = |i| at(&bar.slots, Holder::Hotbar, i);
            if let Some(selected) = bar
                .held
                .and_then(bottle)
                .or_else(|| (0..bar.slots.slots.len()).find_map(bottle))
            {
                return Some(selected);
            }
        }
        (0..pack.slots.len()).find_map(|i| at(pack, Holder::Inventory, i))
    }
}
