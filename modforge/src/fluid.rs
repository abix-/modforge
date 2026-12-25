//! Water is a fluid (topside design.md "Water is a fluid"; Project
//! Zomboid's fluid containers, Obenseuer's water): an amount in litres,
//! held in containers up to their size (`ItemDef::holds_litres`, the
//! litres in a stack `ItemStack::litres`). Anyone fills a container at a
//! source, pours from one container into another, and drinks from a
//! container; every one of these moves litres the one way, `transfer`.

use crate::item::{Inventory, ItemRegistry, ItemStack};

/// What a litre drunk is worth to thirst (operator, 2026-10-03).
pub const THIRST_PER_LITRE: f32 = 100.0;

/// How much one drink takes, in litres (Claude's number, for the operator
/// to change).
pub const MOUTHFUL: f32 = 0.25;

/// Moves water from `from` into `to`: as much as `from` holds, as `to` has
/// room for (`room`), and at most `most`. Answers the litres moved. The
/// one way water moves; a source that never runs dry passes
/// `f32::INFINITY` as what it holds.
pub fn transfer(from: &mut f32, to: &mut f32, room: f32, most: f32) -> f32 {
    let moved = from.min(room.max(0.0)).min(most).max(0.0);
    if moved.is_finite() {
        *from -= moved;
        *to += moved;
        moved
    } else {
        0.0
    }
}

/// The room left in a container stack: its size less what it holds; none
/// for a stack that is not a container.
pub fn room(stack: &ItemStack, items: &ItemRegistry) -> f32 {
    items
        .def(&stack.item)
        .and_then(|d| d.holds_litres)
        .map_or(0.0, |size| (size - stack.litres).max(0.0))
}

/// Fills a container at a source: up to its size, from what the source
/// holds (`from`: a store's water for a source drawn from it, or
/// `f32::INFINITY` for one that never runs dry). Answers the litres taken.
pub fn fill(to: &mut ItemStack, from: &mut f32, items: &ItemRegistry) -> f32 {
    let room = fillable(to, items);
    transfer(from, &mut to.litres, room, f32::INFINITY)
}

/// Pours one container into another, as much as the one poured into has
/// room for. Answers the litres poured.
pub fn pour(from: &mut ItemStack, to: &mut ItemStack, items: &ItemRegistry) -> f32 {
    if !drawable(from) {
        return 0.0;
    }
    let room = fillable(to, items);
    transfer(&mut from.litres, &mut to.litres, room, f32::INFINITY)
}

/// One drink from what holds water (a container's litres, a store's): a
/// mouthful, or what is left. Answers the litres drunk (the drinker's
/// thirst takes them through `SurvivalStats::drink`).
pub fn drink(from: &mut f32) -> f32 {
    let mut drunk = 0.0;
    transfer(from, &mut drunk, f32::INFINITY, MOUTHFUL)
}

/// Preview one slot use without changing the observed water level.
pub fn drink_points(mut litres: f32) -> f32 {
    drink(&mut litres) * THIRST_PER_LITRE
}

pub fn drawable(stack: &ItemStack) -> bool {
    stack.count == 1 && stack.litres > 0.0
}

/// Whether a source can deliver water right now, without drawing it.
/// Stacked bottles count towards supply totals but cannot be drained in place.
pub fn can_draw(held: &Inventory) -> bool {
    held.slots.iter().flatten().any(drawable)
}

/// Takes up to `most` litres out of what an inventory's containers hold
/// (a store's barrel and bottles: a source drawn from it, a drink from
/// it). Answers the litres taken.
pub fn take_from(held: &mut Inventory, most: f32) -> f32 {
    take_from_where(held, most, |_| true)
}

/// Personal recipes may spend only unreserved water in registered containers.
pub fn take_personal_water(held: &mut Inventory, items: &ItemRegistry, most: f32) -> f32 {
    take_from_where(held, most, |stack| {
        stack.available_for_use()
            && stack.litres.is_finite()
            && items
                .def(&stack.item)
                .and_then(|def| def.holds_litres)
                .is_some_and(|capacity| stack.litres <= capacity)
    })
}

fn take_from_where(held: &mut Inventory, most: f32, eligible: impl Fn(&ItemStack) -> bool) -> f32 {
    let mut taken = 0.0;
    for stack in held
        .slots
        .iter_mut()
        .flatten()
        .filter(|s| drawable(s) && eligible(s))
    {
        if taken >= most {
            break;
        }
        let left = most - taken;
        transfer(&mut stack.litres, &mut taken, f32::INFINITY, left);
    }
    taken
}

/// Only single containers can change their contents in place. Total
/// stock and capacity still include bottles that must first be split.
pub fn pourable_litres(held: &Inventory) -> f32 {
    held.slots
        .iter()
        .flatten()
        .filter(|s| drawable(s))
        .map(|s| s.litres)
        .sum()
}

pub fn fillable_room(held: &Inventory, items: &ItemRegistry) -> f32 {
    held.slots
        .iter()
        .flatten()
        .map(|s| fillable(s, items))
        .sum()
}

pub fn fillable(stack: &ItemStack, items: &ItemRegistry) -> f32 {
    if stack.count == 1 {
        room(stack, items)
    } else {
        0.0
    }
}

/// The same serving the next draw can supply, without changing the
/// inventory. Stop reading once enough containers cover one drink.
pub fn serving_available(tank: &Inventory) -> f32 {
    let mut litres = 0.0;
    for stack in tank.slots.iter().flatten().filter(|s| drawable(s)) {
        litres += stack.litres;
        if litres >= MOUTHFUL {
            return 1.0;
        }
    }
    litres / MOUTHFUL
}

/// Fraction of one fixture use supplied by the tank, including a
/// partial last drink. The caller applies the fixture's usual effects.
pub fn draw_serving(tank: &mut Inventory) -> f32 {
    (take_from(tank, MOUTHFUL) / MOUTHFUL).clamp(0.0, 1.0)
}

/// Pours `from` into an inventory's containers with room (a store's
/// barrel). Answers the litres poured.
pub fn pour_into(held: &mut Inventory, from: &mut f32, items: &ItemRegistry) -> f32 {
    let mut poured = 0.0;
    for stack in held.slots.iter_mut().flatten() {
        if *from <= 0.0 {
            break;
        }
        let room = fillable(stack, items);
        if room <= 0.0 {
            continue;
        }
        poured += transfer(from, &mut stack.litres, room, f32::INFINITY);
    }
    poured
}

/// Every litre an inventory's containers hold.
pub fn litres_in(held: &Inventory) -> f32 {
    held.slots
        .iter()
        .flatten()
        .map(|s| s.litres * s.count as f32)
        .sum()
}

/// The room in an inventory's containers, in litres.
pub fn room_in(held: &Inventory, items: &ItemRegistry) -> f32 {
    held.slots
        .iter()
        .flatten()
        .map(|s| room(s, items) * s.count as f32)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::{ItemDef, ItemKind};

    fn items() -> ItemRegistry {
        let mut items = ItemRegistry::default();
        let container = |name: &str, size: f32| ItemDef {
            name: name.to_string(),
            description: String::new(),
            unique: false,
            kind: ItemKind::Container,
            max_stack: 1,
            quality_siblings: 1,
            combat: None,
            food: None,
            storage: None,
            armor: None,
            good_for: Default::default(),
            picture: None,
            layer_slots: Vec::new(),
            breaks_when_struck: false,
            holds_litres: Some(size),
            carry_slots: 0,
        };
        items.register(container("5 L water bottle", 5.0)).unwrap();
        items.register(container("water barrel", 200.0)).unwrap();
        items
    }

    fn stack(item: &str, litres: f32) -> ItemStack {
        ItemStack {
            item: item.to_string(),
            count: 1,
            quality: None,
            note: None,
            layers: Vec::new(),
            litres,
            affixes: Vec::new(),
            made_day: 0.0,
            sockets: Default::default(),
            lots: Default::default(),
            assembled: None,
        }
    }

    /// Filled at a river, a bottle takes its size; at a source drawn from
    /// a store, no more than the store holds, and the store loses it.
    #[test]
    fn filling_takes_up_to_the_size_and_from_the_store() {
        let items = items();
        let mut bottle = stack("5 L water bottle", 1.0);
        let mut river = f32::INFINITY;
        assert_eq!(fill(&mut bottle, &mut river, &items), 4.0);
        assert_eq!(bottle.litres, 5.0);
        assert!(river.is_infinite(), "a river never runs dry");
        let mut empty = stack("5 L water bottle", 0.0);
        let mut store = 3.0;
        assert_eq!(
            fill(&mut empty, &mut store, &items),
            3.0,
            "the store's 3 L, not 5"
        );
        assert_eq!((empty.litres, store), (3.0, 0.0));
        assert_eq!(
            fill(&mut empty, &mut store, &items),
            0.0,
            "a dry store gives nothing"
        );
    }

    /// Poured into the barrel, a bottle empties into it, never past its
    /// size.
    #[test]
    fn pouring_moves_what_fits() {
        let items = items();
        let mut bottle = stack("5 L water bottle", 5.0);
        let mut barrel = stack("water barrel", 10.0);
        assert_eq!(pour(&mut bottle, &mut barrel, &items), 5.0);
        assert_eq!((bottle.litres, barrel.litres), (0.0, 15.0));
        let mut full = stack("water barrel", 198.0);
        let mut another = stack("5 L water bottle", 5.0);
        assert_eq!(pour(&mut another, &mut full, &items), 2.0, "room for 2 L");
        assert_eq!((another.litres, full.litres), (3.0, 200.0));
    }

    #[test]
    fn an_offer_requires_water_that_can_actually_be_drawn() {
        let mut held = Inventory::new(2);
        let mut bottles = stack("5 L water bottle", 2.0);
        bottles.count = 2;
        held.slots[0] = Some(bottles);
        assert_eq!(litres_in(&held), 4.0);
        assert!(!can_draw(&held));
        assert_eq!(take_from(&mut held, MOUTHFUL), 0.0);
        held.slots[1] = Some(stack("water barrel", 0.1));
        assert!(can_draw(&held));
        assert_eq!(take_from(&mut held, MOUTHFUL), 0.1);
        assert!(!can_draw(&held));
    }

    /// A drink is a mouthful, or what is left; litres are counted across
    /// an inventory's containers.
    #[test]
    fn drinking_takes_a_mouthful_and_litres_are_counted() {
        let items = items();
        let mut held = 0.3;
        assert_eq!(drink(&mut held), MOUTHFUL);
        assert!((drink(&mut held) - 0.05).abs() < 1e-6, "what is left");
        assert_eq!(drink(&mut held), 0.0);
        let mut inventory = Inventory::new(4);
        inventory.slots[0] = Some(stack("5 L water bottle", 2.0));
        inventory.slots[2] = Some(stack("water barrel", 10.0));
        assert_eq!(litres_in(&inventory), 12.0);
        assert_eq!(room_in(&inventory, &items), 3.0 + 190.0);
        // A store gives from its containers and takes into those with room.
        assert_eq!(take_from(&mut inventory, 11.0), 11.0);
        assert_eq!(litres_in(&inventory), 1.0);
        let mut carried = 4.0;
        assert_eq!(pour_into(&mut inventory, &mut carried, &items), 4.0);
        assert_eq!((carried, litres_in(&inventory)), (0.0, 5.0));
        assert_eq!(take_from(&mut inventory, 9.0), 5.0, "no more than it holds");
        // A mouthful drunk fills thirst at THIRST_PER_LITRE a litre.
        let mut stats = crate::survival::SurvivalStats {
            thirst: 10.0,
            ..Default::default()
        };
        stats.drink(MOUTHFUL);
        assert_eq!(stats.thirst, 10.0 + MOUTHFUL * THIRST_PER_LITRE);
    }
}
