//! The ONE player-facing information layer, made of panels.
//! Engine-agnostic data and decisions: what to show, when, which
//! panel is open, moving stacks between slots. The consumer
//! writes HudState fields directly and reads them to paint.

use crate::item::{Equipment, Inventory, ItemKind, ItemRegistry, ItemStack, Note, move_between};
use crate::survival::{SurvivalError, SurvivalStats};

/// What kind of thing can be interacted with.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum InteractKind {
    Door {
        open: bool,
    },
    /// A locked door into a gated room (Rust's card rooms); opens
    /// only at `level` of progression, which nothing grants yet.
    Gate {
        level: u32,
    },
    Pickup,
    Container,
    /// A note lying where someone left it: E reads it where it is.
    Read,
    /// A crafting station: E opens its recipes.
    Station(crate::crafting::StationKind),
    /// A source (a well, a river's water, a berry bush): E eats or drinks
    /// from it where it stands.
    Source,
    /// A switch (a light switch, a breaker box): E turns it on or off
    /// (topside-town "Everything works": "breaker boxes, outlets,
    /// switches").
    Switch {
        on: bool,
    },
    /// A locked door (`door`) or a locked box, a safe (topside-town
    /// "Everything works": "locks, keys, deadbolts, safes"; Project
    /// Zomboid's house keys): E with its key carried (`key_for(lock)`)
    /// unlocks it, for good; without, it stays shut.
    Locked {
        lock: u32,
        door: bool,
    },
    /// A hidden door (topside todo Secrets 1, topside-town "Lots of
    /// secrets": "hidden rooms. hidden switches"): it reads as wall, says
    /// nothing, and opens only from its switch.
    Hidden {
        lock: u32,
    },
    /// The hidden switch to the hidden doors of `lock`: E opens them.
    HiddenSwitch {
        lock: u32,
    },
}

/// The name of the key that opens lock `lock`.
pub fn key_for(lock: u32) -> String {
    format!("key {lock}")
}

/// Planning and using a lock both look for its key in the same inventory.
pub fn has_key(inventory: &Inventory, lock: u32) -> bool {
    inventory.count_of(&key_for(lock)) > 0
}

/// What a lock is once its key has opened it: a closed door, or a box.
pub fn unlocked(door: bool) -> InteractKind {
    if door {
        InteractKind::Door { open: false }
    } else {
        InteractKind::Container
    }
}

/// A locked door used with a tool that breaks doors in hand is broken in:
/// it is a closed door from then on, as if its key had opened it (topside
/// todo Tier 4, operator 2026-11-24: "breaking something in"). A box or
/// anything else stays locked. None when nothing breaks.
pub fn broken_in(kind: InteractKind, breaks_doors: bool) -> Option<InteractKind> {
    match kind {
        InteractKind::Locked { door: true, .. } if breaks_doors => Some(unlocked(true)),
        _ => None,
    }
}

/// What the player is looking at right now.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Prompt {
    pub text: String,
    pub can_interact: bool,
}

/// Build the prompt text for an interactable. The consumer feeds the
/// kind; modforge decides what the player reads.
pub fn prompt_for(kind: InteractKind, item_name: Option<&str>, item_count: Option<u32>) -> Prompt {
    let text = match kind {
        InteractKind::Door { open } => if open {
            "[E] close door"
        } else {
            "[E] open door"
        }
        .to_string(),
        InteractKind::Gate { level } => format!("locked (level {level})"),
        InteractKind::Locked { .. } => "[E] locked".to_string(),
        // A hidden door is a wall: nothing to read, nothing to do.
        InteractKind::Hidden { .. } => {
            return Prompt {
                text: String::new(),
                can_interact: false,
            };
        }
        InteractKind::HiddenSwitch { .. } => "[E] push".to_string(),
        InteractKind::Pickup => match (item_name, item_count) {
            (Some(name), Some(count)) if count > 1 => format!("[E] pick up {name} x{count}"),
            (Some(name), _) => format!("[E] pick up {name}"),
            _ => "[E] pick up".to_string(),
        },
        InteractKind::Container => "[E] open".to_string(),
        InteractKind::Read => "[E] read".to_string(),
        InteractKind::Station(_) => "[E] craft".to_string(),
        InteractKind::Source => match item_name {
            Some(name) => format!("[E] use the {name}"),
            None => "[E] use".to_string(),
        },
        InteractKind::Switch { on } => match (item_name, on) {
            (Some(name), true) => format!("[E] turn the {name} off"),
            (Some(name), false) => format!("[E] turn the {name} on"),
            (None, true) => "[E] turn off".to_string(),
            (None, false) => "[E] turn on".to_string(),
        },
    };
    Prompt {
        text,
        can_interact: true,
    }
}

/// The result of interacting with something. The consumer reads this
/// and executes the engine side (toggle transform, despawn entity,
/// open panel).
#[derive(Debug, PartialEq)]
pub enum InteractResult {
    ToggleDoor,
    /// A gate at `level` stays shut.
    Locked(u32),
    PickedUp,
    InventoryFull,
    OpenContainer,
    /// The note panel toggled; its words are in `HudState.reading`.
    Read,
    /// The station panel toggled; the consumer shows that station's
    /// recipes while it is open.
    OpenStation,
    /// Eat or drink from the source where it stands: the consumer feeds
    /// its `food` to the user's survival (`SurvivalStats::eat`).
    UseSource,
    /// A switch flips: the consumer turns it to `!on`.
    ToggleSwitch,
    /// The key was carried: the lock is now this.
    Unlock(InteractKind),
    /// No key to lock `lock`: it stays shut.
    NeedsKey(u32),
    /// A hidden door: nothing happens.
    Nothing,
    /// A hidden switch pushed: the hidden doors of this lock open.
    OpenHidden(u32),
}

/// Execute an interaction. modforge decides what happens; the
/// consumer carries out the engine side based on the result.
pub fn interact(
    kind: InteractKind,
    player_inv: &mut Inventory,
    pickup_stack: Option<ItemStack>,
    max_stack: u32,
    state: &mut HudState,
) -> InteractResult {
    match kind {
        InteractKind::Door { .. } => InteractResult::ToggleDoor,
        InteractKind::Gate { level } => InteractResult::Locked(level),
        InteractKind::Hidden { .. } => InteractResult::Nothing,
        InteractKind::HiddenSwitch { lock } => InteractResult::OpenHidden(lock),
        InteractKind::Locked { lock, door } => {
            if has_key(player_inv, lock) {
                InteractResult::Unlock(unlocked(door))
            } else {
                InteractResult::NeedsKey(lock)
            }
        }
        InteractKind::Pickup => {
            if let Some(stack) = pickup_stack {
                if player_inv.room_for(&stack, max_stack) < stack.count {
                    InteractResult::InventoryFull
                } else {
                    let _ = player_inv.add(stack, max_stack);
                    InteractResult::PickedUp
                }
            } else {
                InteractResult::PickedUp
            }
        }
        InteractKind::Container => {
            toggle_panel(state, OpenPanel::Inventory);
            InteractResult::OpenContainer
        }
        InteractKind::Read => {
            // The words stay on the stack; the panel shows them while
            // open and forgets them when it closes.
            toggle_panel(state, OpenPanel::Note);
            state.reading = if state.open_panel == OpenPanel::Note {
                pickup_stack.and_then(|s| s.note)
            } else {
                None
            };
            InteractResult::Read
        }
        InteractKind::Station(_) => {
            toggle_panel(state, OpenPanel::Station);
            InteractResult::OpenStation
        }
        InteractKind::Source => InteractResult::UseSource,
        InteractKind::Switch { .. } => InteractResult::ToggleSwitch,
    }
}

/// Which panel is open. Only one panel open at a time (or none).
#[derive(Clone, Copy, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum OpenPanel {
    #[default]
    None,
    Inventory,
    /// A note being read.
    Note,
    /// A crafting station's recipes.
    Station,
    /// Trading with someone: the player's things and theirs side by side,
    /// and what each puts on the table (`HudState::trading`).
    Trade,
}

/// A trade being made (crate::trade): with whom, and what each side puts
/// on the table, by slot of their own inventory; and whether the last deal
/// put to them was refused (not worth it to them), or could not be made
/// (no room for what one side would get).
#[derive(Clone, Debug, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Trading {
    pub with: u64,
    pub name: String,
    pub mine: crate::trade::Offer,
    pub theirs: crate::trade::Offer,
    #[serde(skip)]
    pub terms: Option<crate::trade::Terms>,
    #[serde(skip)]
    pub trade_reason: Option<crate::universe::trade::TradeReason>,
    #[serde(skip)]
    pub shelter: crate::universe::trade::TradeShelter,
    pub refused: bool,
    pub no_room: bool,
    /// What changed hands in the last confirmed deal, from the player's side.
    #[serde(default)]
    pub receipt: Option<(String, String)>,
    #[serde(skip)]
    pub no_match: bool,
    /// Slots can be reused while a table is open. A quote is valid only
    /// for the exact goods the two people offered, including their condition.
    #[serde(skip)]
    pub quoted: Option<(Vec<crate::item::ItemStack>, Vec<crate::item::ItemStack>)>,
}

impl Trading {
    pub fn quote_goods(&mut self, mine: &crate::item::Inventory, theirs: &crate::item::Inventory) {
        self.quoted = crate::trade::offered(mine, &self.mine)
            .zip(crate::trade::offered(theirs, &self.theirs));
    }

    pub fn matches_quote(
        &self,
        give: &[crate::item::ItemStack],
        get: &[crate::item::ItemStack],
    ) -> bool {
        self.quoted
            .as_ref()
            .is_some_and(|(a, b)| a.as_slice() == give && b.as_slice() == get)
    }

    /// A click on a slot while trading (`Action::OfferSlot`): the whole
    /// stack (`count`) onto the table, or off it if it is on it. The
    /// player's own inventory is their side; `Holder::Theirs` is the
    /// other's.
    pub fn toggle(&mut self, slot: SlotRef, count: u32) {
        self.change_offer(slot, count, false);
    }

    /// A partial offer never takes more than the slot currently holds.
    /// Left-click still withdraws any offer, including a partial one.
    pub fn offer_one(&mut self, slot: SlotRef, count: u32) {
        self.change_offer(slot, count, true);
    }

    fn change_offer(&mut self, slot: SlotRef, count: u32, single: bool) {
        let side = match slot.holder {
            Holder::Inventory => &mut self.mine,
            Holder::Theirs => &mut self.theirs,
            _ => return,
        };
        match side.iter().position(|&(s, _)| s == slot.index) {
            Some(i) if single && count > 0 => {
                side[i].1 = side[i].1.saturating_add(1).min(count);
            }
            Some(i) => {
                side.remove(i);
            }
            None if count > 0 => side.push((slot.index, if single { 1 } else { count })),
            None => {}
        }
        self.refused = false;
        self.no_room = false;
        self.receipt = None;
        self.no_match = false;
        self.quoted = None;
    }
}

/// The prompt while the player looks at a person in talking distance
/// (topside episodes.md "Conversations": look at a person and press E).
pub fn talk_prompt(name: &str) -> Prompt {
    Prompt {
        text: format!("[E] Talk to {name}"),
        can_interact: true,
    }
}

/// The player's conversation as the HUD shows it (topside episodes.md
/// "How a conversation looks"): Fallout: New Vegas's box, the world going
/// on. The last line said, with who said it; the player's choices under
/// it, numbered, each said by its number key (`choice_for_key`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Talking {
    /// Who the player talks to (their ActorId) and their name.
    pub with: u64,
    pub name: String,
    /// The last line of the conversation: who said it ("You" or their
    /// name) and its words.
    pub line: Option<(String, String)>,
    /// What the player can say now: each line, its words, and whether it
    /// is a threat (shown <Threaten>). Empty while it is not their turn.
    pub choices: Vec<Choice>,
}

/// One of the player's choices as the box shows it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Choice {
    pub said: crate::actions::Said,
    pub words: String,
    pub threat: bool,
}

/// The basic controls, shown once each until done (topside design.md
/// "The bunker you start in": shown in the player's room, all ignorable;
/// Fallout: New Vegas's walk-past tutorial).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Hint {
    Move,
    Look,
    Use,
    Inventory,
    Hotbar,
}

impl Hint {
    /// Every hint, in the order shown.
    pub const ALL: [Hint; 5] = [
        Hint::Move,
        Hint::Look,
        Hint::Use,
        Hint::Inventory,
        Hint::Hotbar,
    ];

    /// The key and what it does.
    pub fn text(self) -> &'static str {
        match self {
            Hint::Move => "WASD  move",
            Hint::Look => "Mouse  look",
            Hint::Use => "E  use",
            Hint::Inventory => "I  inventory",
            Hint::Hotbar => "1-6  hotbar",
        }
    }

    /// The hint an action does: a move, a look, a use, the inventory, a
    /// hotbar key. A move standing still does none.
    pub fn of(action: &crate::actions::Action) -> Option<Hint> {
        use crate::actions::Action;
        match action {
            Action::Move { x, y } if *x != 0.0 || *y != 0.0 => Some(Hint::Move),
            Action::Look { yaw, pitch } if *yaw != 0.0 || *pitch != 0.0 => Some(Hint::Look),
            Action::Use => Some(Hint::Use),
            Action::Inventory => Some(Hint::Inventory),
            Action::Hotbar { .. } => Some(Hint::Hotbar),
            _ => None,
        }
    }
}

/// The choice a number key says: the hotbar key's slot `index` (1 is 0)
/// is the choice of that number, while choices show.
pub fn choice_for_key(talking: &Talking, index: usize) -> Option<crate::actions::Said> {
    talking.choices.get(index).map(|c| c.said)
}

/// The vital bars the HUD always shows.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Vitals {
    pub health: f32,
    pub health_max: f32,
    pub food: f32,
    pub food_max: f32,
}

/// The whole HUD state. The consumer writes fields directly from
/// its game systems and reads them to paint. No binder trait.
/// Inventories are not here: they belong to the actor or container
/// that owns them, and the HUD reads those when it paints.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct HudState {
    pub vitals: Vitals,
    pub prompt: Prompt,
    pub open_panel: OpenPanel,
    /// The slot a drag started on, until it is dropped (drag and
    /// drop, as in Atlas).
    pub dragging: Option<SlotRef>,
    /// The actor under the crosshair: its name, health, max health.
    /// The consumer writes it from its own world each frame.
    pub target: Option<(String, f32, f32)>,
    /// The note open in the note panel, while it is open.
    pub reading: Option<Note>,
    /// The slot clicked last: its item is shown in the item information
    /// panel (Rust's) while the inventory is open.
    pub selected: Option<SlotRef>,
    /// The amount set on the splitting bar for the selected stack: a drag
    /// from the selected slot moves only this many. None moves it whole.
    pub split: Option<u32>,
    /// The player's conversation, while they are in one.
    pub talking: Option<Talking>,
    /// The trade being made, while the trade panel is open.
    pub trading: Option<Trading>,
    /// The episode's ending, shown as a text screen before the storm
    /// (topside the-tap.md "The endings"; todo 11ae).
    pub ending: Option<Ending>,
}

/// An ending as the screen shows it: its name and what it says happened.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Ending {
    pub name: String,
    pub words: String,
}

impl HudState {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Which slot-indexed holder a slot belongs to: the actor's own
/// inventory, hotbar, or equipment row, or the container open in front
/// of them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Holder {
    Inventory,
    Hotbar,
    Container,
    Equipment,
    /// The one traded with: their inventory, shown while trading.
    Theirs,
}

/// One slot of one holder.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct SlotRef {
    pub holder: Holder,
    pub index: usize,
}

/// The slot-indexed holders on screen, borrowed together for a
/// move. `container` is the open crate, if any.
pub struct Holders<'a> {
    pub inventory: &'a mut Inventory,
    pub hotbar: &'a mut Inventory,
    pub container: Option<&'a mut Inventory>,
    pub equipment: &'a mut Equipment,
}

impl Holders<'_> {
    /// The holder as an inventory; the equipment row is not one, nor the
    /// inventory of the one traded with (things change hands there only
    /// by a deal).
    pub fn get(&self, holder: Holder) -> Option<&Inventory> {
        match holder {
            Holder::Inventory => Some(self.inventory),
            Holder::Hotbar => Some(self.hotbar),
            Holder::Container => self.container.as_deref(),
            Holder::Equipment | Holder::Theirs => None,
        }
    }

    fn get_mut(&mut self, holder: Holder) -> Option<&mut Inventory> {
        match holder {
            Holder::Inventory => Some(self.inventory),
            Holder::Hotbar => Some(self.hotbar),
            Holder::Container => self.container.as_deref_mut(),
            Holder::Equipment | Holder::Theirs => None,
        }
    }

    /// What is in `slot`, in any holder.
    pub fn stack(&self, slot: SlotRef) -> Option<&ItemStack> {
        match slot.holder {
            Holder::Equipment => self.equipment.get(slot.index),
            holder => self
                .get(holder)
                .and_then(|inv| inv.slots.get(slot.index))
                .and_then(|s| s.as_ref()),
        }
    }

    /// Swap equipment slot `worn` with `other`, a slot of another
    /// holder, when what would go on is wearable (has armor) or nothing:
    /// dragging gear on or off. Anything else changes nothing.
    fn swap_worn(&mut self, worn: usize, other: SlotRef, registry: &ItemRegistry) {
        let Some(inv) = self.get_mut(other.holder) else {
            return;
        };
        let Some(slot) = inv.slots.get_mut(other.index) else {
            return;
        };
        if slot.as_ref().is_none_or(|s| {
            registry
                .def(&s.item)
                .is_some_and(crate::item::ItemDef::is_wearable)
        }) {
            // Two borrows of self: the slot above, then the equipment.
            let mut taken = slot.take();
            self.equipment.swap_with(worn, &mut taken);
            if let Some(slot) = self
                .get_mut(other.holder)
                .and_then(|inv| inv.slots.get_mut(other.index))
            {
                *slot = taken;
            }
        }
    }

    /// Two different holders borrowed at once.
    fn pair_mut(&mut self, a: Holder, b: Holder) -> Option<(&mut Inventory, &mut Inventory)> {
        let Holders {
            inventory,
            hotbar,
            container,
            ..
        } = self;
        let container = container.as_deref_mut();
        match (a, b) {
            (Holder::Inventory, Holder::Hotbar) => Some((inventory, hotbar)),
            (Holder::Hotbar, Holder::Inventory) => Some((hotbar, inventory)),
            (Holder::Inventory, Holder::Container) => container.map(|c| (&mut **inventory, c)),
            (Holder::Container, Holder::Inventory) => container.map(|c| (c, &mut **inventory)),
            (Holder::Hotbar, Holder::Container) => container.map(|c| (&mut **hotbar, c)),
            (Holder::Container, Holder::Hotbar) => container.map(|c| (c, &mut **hotbar)),
            _ => None,
        }
    }

    fn max_stack_of(&self, slot: SlotRef, registry: &ItemRegistry) -> u32 {
        self.stack(slot)
            .and_then(|s| registry.def(&s.item))
            .map(|d| d.max_stack)
            .unwrap_or(1)
    }
}

/// A drag starts on `slot`. Empty slots start nothing.
pub fn start_drag(state: &mut HudState, holders: &Holders<'_>, slot: SlotRef) {
    if holders.stack(slot).is_some() {
        state.dragging = Some(slot);
    }
}

/// A click on `slot` selects it for the item information panel (Rust's);
/// an empty slot selects nothing. The splitting bar starts over.
pub fn select_slot(state: &mut HudState, holders: &Holders<'_>, slot: SlotRef) {
    state.selected = holders.stack(slot).is_some().then_some(slot);
    state.split = None;
}

/// The splitting bar set to `amount` of the selected stack, kept between
/// one and the whole stack; nothing selected sets nothing.
pub fn set_split(state: &mut HudState, holders: &Holders<'_>, amount: u32) {
    state.split = state
        .selected
        .and_then(|slot| holders.stack(slot))
        .map(|s| amount.clamp(1, s.count.max(1)));
}

/// `n` of the stack in `from` onto `to`: into an empty slot, or onto the
/// same item with room for all `n`. Anywhere else nothing moves.
fn move_some(holders: &mut Holders<'_>, from: SlotRef, to: SlotRef, n: u32, max_stack: u32) {
    if from == to || n == 0 || n > max_stack {
        return;
    }
    let Some(moving) = holders.stack(from).cloned() else {
        return;
    };
    let fits = match holders.stack(to) {
        None => holders
            .get(to.holder)
            .is_some_and(|inv| to.index < inv.slots.len()),
        Some(there) => there.stacks_with(&moving) && there.count <= max_stack - n,
    };
    if !fits {
        return;
    }
    let Some(mut taken) = holders
        .get_mut(from.holder)
        .and_then(|inv| inv.remove(from.index, n))
    else {
        return;
    };
    if let Some(slot) = holders
        .get_mut(to.holder)
        .and_then(|inv| inv.slots.get_mut(to.index))
    {
        match slot {
            Some(there) => there.merge_from(&mut taken, n),
            None => *slot = Some(taken),
        }
    }
}

/// The Drop action (Rust's item information panel, or O over a slot):
/// the whole stack in `slot` comes out, worn gear taken off, for the
/// consumer to put on the ground at the feet.
pub fn drop_from(holders: &mut Holders<'_>, slot: SlotRef) -> Option<ItemStack> {
    match slot.holder {
        Holder::Equipment => holders.equipment.take_off(slot.index),
        holder => drop_slot(holders.get_mut(holder)?, slot.index),
    }
}

/// A drag ends on `slot`: the dragged stack moves there, within one
/// holder ([`move_stack`]) or across two ([`move_between`]), merging
/// or swapping. Onto or off the equipment row it swaps only when what
/// would go on is wearable. Dropping back on its own slot, or with no
/// drag in progress, changes nothing.
pub fn end_drag(
    state: &mut HudState,
    holders: &mut Holders<'_>,
    slot: SlotRef,
    registry: &ItemRegistry,
) {
    let Some(from) = state.dragging.take() else {
        return;
    };
    if from == slot {
        return;
    }
    let max_stack = holders.max_stack_of(from, registry);
    let count = holders.stack(from).map_or(0, |s| s.count);
    let split = state
        .split
        .filter(|n| state.selected == Some(from) && *n < count);
    if let Some(n) = split
        && from.holder != Holder::Equipment
        && slot.holder != Holder::Equipment
    {
        move_some(holders, from, slot, n, max_stack);
    } else if from.holder == Holder::Equipment && slot.holder == Holder::Equipment {
        holders.equipment.swap(from.index, slot.index);
    } else if slot.holder == Holder::Equipment {
        holders.swap_worn(slot.index, from, registry);
    } else if from.holder == Holder::Equipment {
        holders.swap_worn(from.index, slot, registry);
    } else if from.holder == slot.holder {
        if let Some(inv) = holders.get_mut(from.holder) {
            move_stack(inv, from.index, slot.index, max_stack);
        }
    } else if let Some((src, dst)) = holders.pair_mut(from.holder, slot.holder) {
        move_between(src, from.index, dst, slot.index, max_stack);
    }
}

/// A drag of a socketable (a rune, a module: crate::gear) ends on a piece
/// of gear with sockets it fits: one leaves its stack and goes in the next
/// socket; with every socket full, the last one put in comes out into the
/// inventory, swapped. Gear worn is taken off first. True when it went
/// in, the drag then over; false changes nothing, for `end_drag` to move
/// the stack as any.
pub fn socket_drop(
    state: &mut HudState,
    holders: &mut Holders<'_>,
    slot: SlotRef,
    registry: &ItemRegistry,
    gear: &crate::gear::GearDefs,
) -> bool {
    let Some(from) = state.dragging else {
        return false;
    };
    if from == slot || slot.holder == Holder::Equipment || from.holder == Holder::Equipment {
        return false;
    }
    let Some(piece) = holders.stack(from).map(|s| s.item.clone()) else {
        return false;
    };
    let Some(target) = holders.stack(slot) else {
        return false;
    };
    let Some(def) = registry.def(&target.item) else {
        return false;
    };
    let seed = (slot.index as u64) << 8 ^ target.sockets.filled.len() as u64;
    // Into the socket first: refused, nothing moves.
    let Some(Some(target)) = holders
        .get_mut(slot.holder)
        .and_then(|inv| inv.slots.get_mut(slot.index))
    else {
        return false;
    };
    let Some(out) = crate::gear::socket(gear, def, target, &piece, seed) else {
        return false;
    };
    // Then one out of its stack.
    if let Some(src) = holders
        .get_mut(from.holder)
        .and_then(|inv| inv.slots.get_mut(from.index))
        && let Some(s) = src.as_mut()
    {
        s.discard(1);
        if s.count == 0 {
            *src = None;
        }
    }
    // The one swapped out back into the inventory.
    if let Some(out) = out
        && let Some(out_def) = registry.def(&out)
    {
        let stack = crate::item::create(out_def, 1, &[], 0.0, seed);
        let _ = holders.inventory.add(stack, out_def.max_stack);
    }
    state.dragging = None;
    true
}

/// Hover plus T (Atlas): the stack under the cursor goes to the
/// other side, container to inventory or inventory/hotbar to
/// container, whatever fits; `half` is Shift+T. Without an open
/// container nothing moves.
pub fn transfer_slot(
    holders: &mut Holders<'_>,
    slot: SlotRef,
    half: bool,
    registry: &ItemRegistry,
) {
    let other = match slot.holder {
        Holder::Container => Holder::Inventory,
        Holder::Inventory | Holder::Hotbar => Holder::Container,
        Holder::Equipment | Holder::Theirs => return,
    };
    let max_stack = holders.max_stack_of(slot, registry);
    let Some((src, dst)) = holders.pair_mut(slot.holder, other) else {
        return;
    };
    let Some(stack) = src.slots.get(slot.index).and_then(|s| s.as_ref()) else {
        return;
    };
    let requested = if half {
        stack.count.div_ceil(2)
    } else {
        stack.count
    };
    let count = requested.min(dst.room_for(stack, max_stack));
    if count == 0 {
        return;
    }
    let Some(taken) = src.remove(slot.index, count) else {
        return;
    };
    let _ = dst.add(taken, max_stack);
}

/// Slots in the hotbar: its own small [`Inventory`] on the actor,
/// separate from the main inventory and the equipment, always on
/// screen (Atlas: items live in the bar, it is not a list of
/// shortcuts). Six, Rust's belt.
pub const HOTBAR_SLOTS: usize = 6;

/// The hotbar slot a digit key uses: 1 to 6 are slots 0 to 5 (Rust's
/// belt keys). Other digits are nothing.
pub fn hotbar_slot(digit: u8) -> Option<usize> {
    match digit {
        1..=6 => Some(digit as usize - 1),
        _ => None,
    }
}

/// Hover plus O: take the whole stack out of `slot` to drop it in
/// the world. The consumer spawns the returned stack at the feet.
pub fn drop_slot(inv: &mut Inventory, slot: usize) -> Option<ItemStack> {
    inv.remove(slot, u32::MAX)
}

/// The hotbar with the slot in the hands (Rust: the item stays in
/// the belt, the selected slot is what you hold). Every actor has
/// one; the fire system reads the weapon from `held`.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Hotbar {
    pub slots: Inventory,
    /// The selected slot, if any. Selecting an empty slot is allowed
    /// (Rust: empty hands).
    pub held: Option<usize>,
}

impl Default for Hotbar {
    fn default() -> Self {
        Self {
            slots: Inventory::new(HOTBAR_SLOTS),
            held: None,
        }
    }
}

impl Hotbar {
    /// What is in the hands right now.
    pub fn held_stack(&self) -> Option<&ItemStack> {
        self.held
            .and_then(|i| self.slots.slots.get(i))
            .and_then(|s| s.as_ref())
    }
}

/// Double click: use what is in `slot` of any holder. Food is eaten
/// through [`SurvivalStats::eat_from_slot`]; worn gear goes into its
/// own equipment slot and whatever was there takes its place. A
/// weapon or tool is not used from here: it is held from the bar
/// (`hotbar_key`). Other kinds have no use yet. Returns the health
/// the use gives (food and medicine), for the caller to heal with.
pub fn use_slot(
    stats: &mut SurvivalStats,
    inv: &mut Inventory,
    slot: usize,
    registry: &ItemRegistry,
    equipment: &mut Equipment,
) -> Result<f32, SurvivalError> {
    let Some(stack) = inv.slots.get(slot).and_then(|s| s.as_ref()) else {
        return Err(SurvivalError::EmptySlot(slot));
    };
    if !stack.available_for_use() {
        return Err(SurvivalError::NotFood(stack.item.clone()));
    }
    let Some(def) = registry.def(&stack.item) else {
        return Err(SurvivalError::Unregistered(stack.item.clone()));
    };
    if def.is_wearable() {
        // On, into a free equipment slot; with every slot full it stays
        // where it was.
        let Some(worn) = inv.slots[slot].take() else {
            return Err(SurvivalError::EmptySlot(slot));
        };
        if let Err(back) = equipment.wear(worn) {
            inv.slots[slot] = Some(*back);
        }
        return Ok(0.0);
    }
    match def.kind {
        ItemKind::Weapon | ItemKind::Tool => Ok(0.0),
        // A container is drunk from, a mouthful (crate::fluid::drink).
        ItemKind::Container => {
            let Some(held) = inv.slots[slot].as_mut() else {
                return Err(SurvivalError::EmptySlot(slot));
            };
            if held.count != 1 {
                return Err(SurvivalError::StackedContainer(slot));
            }
            let drunk = crate::fluid::drink(&mut held.litres);
            if drunk <= 0.0 {
                return Err(SurvivalError::Empty(held.item.clone()));
            }
            stats.drink(drunk);
            Ok(0.0)
        }
        _ => stats.eat_from_slot(inv, slot, registry),
    }
}

/// The hotbar key: a weapon or tool in `slot` is selected into the
/// hands and stays in the bar (Rust); the same key again puts it
/// away. Anything else is used as by double click. Returns the health
/// the use gives.
pub fn hotbar_key(
    stats: &mut SurvivalStats,
    hotbar: &mut Hotbar,
    slot: usize,
    registry: &ItemRegistry,
    equipment: &mut Equipment,
) -> Result<f32, SurvivalError> {
    let kind = hotbar
        .slots
        .slots
        .get(slot)
        .and_then(|s| s.as_ref())
        .and_then(|s| registry.def(&s.item))
        .filter(|d| d.armor.is_none())
        .map(|d| d.kind);
    match kind {
        Some(ItemKind::Weapon | ItemKind::Tool) => {
            hotbar.held = if hotbar.held == Some(slot) {
                None
            } else {
                Some(slot)
            };
            Ok(0.0)
        }
        _ => use_slot(stats, &mut hotbar.slots, slot, registry, equipment),
    }
}

/// The text one inventory slot shows. Empty slots show nothing.
pub fn slot_label(stack: Option<&ItemStack>) -> String {
    match stack {
        None => String::new(),
        Some(s) if s.count > 1 => format!("{} x{}", s.item, s.count),
        Some(s) => s.item.clone(),
    }
}

/// Toggle a panel open or closed.
pub fn toggle_panel(state: &mut HudState, panel: OpenPanel) {
    if state.open_panel == panel {
        state.open_panel = OpenPanel::None;
    } else {
        state.open_panel = panel;
    }
}

/// Move a stack from one inventory slot to another. If the target
/// slot has a matching stack, they merge up to max_stack; if it has
/// a different item, the slots swap.
pub fn move_stack(inv: &mut Inventory, from: usize, to: usize, max_stack: u32) {
    if from == to || from >= inv.slots.len() || to >= inv.slots.len() {
        return;
    }
    let (src, dst) = if from < to {
        let (a, b) = inv.slots.split_at_mut(to);
        (&mut a[from], &mut b[0])
    } else {
        let (a, b) = inv.slots.split_at_mut(from);
        (&mut b[0], &mut a[to])
    };
    match (src.as_mut(), dst.as_mut()) {
        (None, _) => {}
        (Some(_), None) => {
            *dst = src.take();
        }
        (Some(s), Some(d)) if s.stacks_with(d) => {
            let moved = s.count.min(max_stack.saturating_sub(d.count));
            d.merge_from(s, moved);
            if s.count == 0 {
                *src = None;
            }
        }
        _ => {
            std::mem::swap(src, dst);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::ItemStack;

    #[test]
    fn partial_offers_are_bounded_and_can_be_withdrawn_on_either_side() {
        let mut t = Trading::default();
        for holder in [Holder::Inventory, Holder::Theirs] {
            let slot = SlotRef { holder, index: 3 };
            t.offer_one(slot, 2);
            let side = |t: &Trading| {
                if holder == Holder::Inventory {
                    t.mine.clone()
                } else {
                    t.theirs.clone()
                }
            };
            assert_eq!(side(&t), [(3, 1)]);
            t.offer_one(slot, 2);
            t.offer_one(slot, 2);
            assert_eq!(side(&t), [(3, 2)]);
            t.toggle(slot, 2);
            assert!(side(&t).is_empty());
        }
    }

    #[test]
    fn a_click_puts_a_stack_on_the_table_and_a_second_takes_it_off() {
        let mut t = Trading {
            with: 3,
            name: "Roxanne".to_string(),
            ..Default::default()
        };
        t.toggle(
            SlotRef {
                holder: Holder::Inventory,
                index: 2,
            },
            5,
        );
        t.toggle(
            SlotRef {
                holder: Holder::Theirs,
                index: 0,
            },
            1,
        );
        assert_eq!(
            (t.mine.clone(), t.theirs.clone()),
            (vec![(2, 5)], vec![(0, 1)])
        );
        t.refused = true;
        t.toggle(
            SlotRef {
                holder: Holder::Inventory,
                index: 2,
            },
            5,
        );
        assert!(t.mine.is_empty(), "clicked again: off the table");
        assert!(!t.refused, "a changed offer is a new offer");
        t.toggle(
            SlotRef {
                holder: Holder::Hotbar,
                index: 0,
            },
            1,
        );
        assert!(t.mine.is_empty(), "the hotbar is not traded from");
        t.toggle(
            SlotRef {
                holder: Holder::Inventory,
                index: 4,
            },
            0,
        );
        assert!(t.mine.is_empty(), "an empty slot puts nothing on the table");
    }

    #[test]
    fn a_number_key_says_the_choice_of_that_number() {
        use crate::actions::Said;
        let talking = Talking {
            choices: (0..3)
                .map(|i| Choice {
                    said: Said::Line { line: i, key: 0 },
                    words: format!("choice {i}"),
                    threat: false,
                })
                .collect(),
            ..Talking::default()
        };
        assert_eq!(
            choice_for_key(&talking, 0),
            Some(Said::Line { line: 0, key: 0 }),
            "1 says the first"
        );
        assert_eq!(
            choice_for_key(&talking, 2),
            Some(Said::Line { line: 2, key: 0 }),
            "3 says the third"
        );
        assert_eq!(
            choice_for_key(&talking, 3),
            None,
            "a number past the last says nothing"
        );
        assert_eq!(
            choice_for_key(&Talking::default(), 0),
            None,
            "no choices, nothing"
        );
    }

    #[test]
    fn each_control_done_is_its_hint() {
        use crate::actions::Action;
        assert_eq!(Hint::of(&Action::Move { x: 0.0, y: 1.0 }), Some(Hint::Move));
        assert_eq!(
            Hint::of(&Action::Move { x: 0.0, y: 0.0 }),
            None,
            "standing still moves nothing"
        );
        assert_eq!(
            Hint::of(&Action::Look {
                yaw: 0.1,
                pitch: 0.0
            }),
            Some(Hint::Look)
        );
        assert_eq!(Hint::of(&Action::Use), Some(Hint::Use));
        assert_eq!(Hint::of(&Action::Inventory), Some(Hint::Inventory));
        assert_eq!(Hint::of(&Action::Hotbar { index: 2 }), Some(Hint::Hotbar));
        assert_eq!(Hint::of(&Action::Attack), None);
        assert!(Hint::ALL.iter().all(|h| !h.text().is_empty()));
    }

    #[test]
    fn the_talk_prompt_names_the_person() {
        assert_eq!(talk_prompt("Hank").text, "[E] Talk to Hank");
    }

    fn stack(name: &str, count: u32) -> ItemStack {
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
    fn toggle_panel_opens_and_closes() {
        let mut state = HudState::new();
        assert_eq!(state.open_panel, OpenPanel::None);
        toggle_panel(&mut state, OpenPanel::Inventory);
        assert_eq!(state.open_panel, OpenPanel::Inventory);
        toggle_panel(&mut state, OpenPanel::Inventory);
        assert_eq!(state.open_panel, OpenPanel::None);
    }

    #[test]
    fn move_stack_to_empty_slot() {
        let mut inv = Inventory::new(3);
        inv.slots[0] = Some(stack("scrap", 5));
        move_stack(&mut inv, 0, 2, 20);
        assert!(inv.slots[0].is_none());
        assert_eq!(inv.slots[2].as_ref().unwrap().count, 5);
    }

    #[test]
    fn move_stack_merges_matching() {
        let mut inv = Inventory::new(2);
        inv.slots[0] = Some(stack("scrap", 8));
        inv.slots[1] = Some(stack("scrap", 6));
        move_stack(&mut inv, 0, 1, 10);
        assert_eq!(inv.slots[0].as_ref().unwrap().count, 4);
        assert_eq!(inv.slots[1].as_ref().unwrap().count, 10);
    }

    #[test]
    fn prompt_for_door() {
        let p = prompt_for(InteractKind::Door { open: false }, None, None);
        assert_eq!(p.text, "[E] open door");
        let p = prompt_for(InteractKind::Door { open: true }, None, None);
        assert_eq!(p.text, "[E] close door");
    }

    #[test]
    fn prompt_for_pickup_with_count() {
        let p = prompt_for(InteractKind::Pickup, Some("scrap"), Some(5));
        assert_eq!(p.text, "[E] pick up scrap x5");
        let p = prompt_for(InteractKind::Pickup, Some("hatchet"), Some(1));
        assert_eq!(p.text, "[E] pick up hatchet");
    }

    #[test]
    fn interact_door_returns_toggle() {
        let mut inv = Inventory::new(5);
        let mut state = HudState::new();
        let r = interact(
            InteractKind::Door { open: false },
            &mut inv,
            None,
            10,
            &mut state,
        );
        assert_eq!(r, InteractResult::ToggleDoor);
    }

    #[test]
    fn a_lock_opens_only_with_its_key() {
        let mut inv = Inventory::new(5);
        let mut state = HudState::new();
        let safe = InteractKind::Locked {
            lock: 7,
            door: false,
        };
        assert_eq!(
            interact(safe, &mut inv, None, 10, &mut state),
            InteractResult::NeedsKey(7)
        );
        inv.slots[0] = Some(stack(&key_for(7), 1));
        assert_eq!(
            interact(safe, &mut inv, None, 10, &mut state),
            InteractResult::Unlock(InteractKind::Container)
        );
        // A locked door breaks in to a tool that breaks doors; a box never.
        let door = InteractKind::Locked {
            lock: 3,
            door: true,
        };
        assert_eq!(
            broken_in(door, true),
            Some(InteractKind::Door { open: false })
        );
        assert_eq!(broken_in(door, false), None);
        assert_eq!(broken_in(safe, true), None);
    }

    #[test]
    fn interact_pickup_adds_to_inventory() {
        let mut inv = Inventory::new(5);
        let mut state = HudState::new();
        let s = stack("scrap", 3);
        let r = interact(InteractKind::Pickup, &mut inv, Some(s), 20, &mut state);
        assert_eq!(r, InteractResult::PickedUp);
        assert_eq!(inv.count_of("scrap"), 3);
    }

    #[test]
    fn interact_pickup_full_inventory() {
        let mut inv = Inventory::new(1);
        inv.slots[0] = Some(stack("cloth", 20));
        let mut state = HudState::new();
        let s = stack("scrap", 5);
        let r = interact(InteractKind::Pickup, &mut inv, Some(s), 20, &mut state);
        assert_eq!(r, InteractResult::InventoryFull);
    }

    #[test]
    fn interact_container_opens_inventory_panel() {
        let mut inv = Inventory::new(5);
        let mut state = HudState::new();
        let r = interact(InteractKind::Container, &mut inv, None, 10, &mut state);
        assert_eq!(r, InteractResult::OpenContainer);
        assert_eq!(state.open_panel, OpenPanel::Inventory);
    }

    #[test]
    fn reading_a_note_opens_its_words_and_reading_again_closes_them() {
        let mut inv = Inventory::new(5);
        let mut state = HudState::new();
        let mut note = stack("note", 1);
        note.note = Some(Note {
            text: "do not go outside".to_string(),
            signed: "M.".to_string(),
        });
        assert_eq!(
            prompt_for(InteractKind::Read, Some("note"), Some(1)).text,
            "[E] read"
        );
        let r = interact(
            InteractKind::Read,
            &mut inv,
            Some(note.clone()),
            1,
            &mut state,
        );
        assert_eq!(r, InteractResult::Read);
        assert_eq!(state.open_panel, OpenPanel::Note);
        assert_eq!(
            state.reading.as_ref().map(|n| n.text.as_str()),
            Some("do not go outside")
        );
        assert!(
            inv.slots.iter().all(|s| s.is_none()),
            "the note stays where it lies"
        );
        interact(InteractKind::Read, &mut inv, Some(note), 1, &mut state);
        assert_eq!(state.open_panel, OpenPanel::None);
        assert_eq!(state.reading, None);
    }

    fn registry() -> ItemRegistry {
        let mut reg = ItemRegistry::default();
        for (name, max_stack) in [("scrap", 20), ("cloth", 20)] {
            reg.register(crate::item::ItemDef {
                name: name.to_string(),
                description: String::new(),
                unique: false,
                kind: crate::item::ItemKind::Material,
                max_stack,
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
        }
        reg
    }

    fn at(holder: Holder, index: usize) -> SlotRef {
        SlotRef { holder, index }
    }

    #[test]
    fn drag_and_drop_moves_stacks_within_and_across_holders() {
        let reg = registry();
        let mut state = HudState::new();
        let mut inv = Inventory::new(3);
        let mut bar = Inventory::new(2);
        inv.slots[0] = Some(stack("scrap", 5));
        inv.slots[1] = Some(stack("cloth", 2));
        bar.slots[1] = Some(stack("scrap", 18));
        let mut worn = Equipment::default();
        let mut holders = Holders {
            inventory: &mut inv,
            hotbar: &mut bar,
            container: None,
            equipment: &mut worn,
        };
        let inv_ = |i| at(Holder::Inventory, i);
        let bar_ = |i| at(Holder::Hotbar, i);

        // No container open: a drag onto a container slot is lost
        // nowhere, the stack stays put.
        start_drag(&mut state, &holders, inv_(0));
        end_drag(&mut state, &mut holders, at(Holder::Container, 0), &reg);
        assert_eq!(holders.inventory.slots[0].as_ref().unwrap().item, "scrap");

        start_drag(&mut state, &holders, inv_(2));
        assert_eq!(state.dragging, None, "empty slot starts no drag");
        end_drag(&mut state, &mut holders, inv_(0), &reg);
        assert_eq!(
            holders.inventory.slots[0].as_ref().unwrap().item,
            "scrap",
            "no drag, no move"
        );

        start_drag(&mut state, &holders, inv_(0));
        assert_eq!(state.dragging, Some(inv_(0)));
        end_drag(&mut state, &mut holders, inv_(0), &reg);
        assert_eq!(state.dragging, None, "dropping on itself ends the drag");

        start_drag(&mut state, &holders, inv_(0));
        end_drag(&mut state, &mut holders, inv_(1), &reg);
        assert_eq!(
            holders.inventory.slots[0].as_ref().unwrap().item,
            "cloth",
            "swapped"
        );
        assert_eq!(holders.inventory.slots[1].as_ref().unwrap().item, "scrap");

        // Inventory to hotbar: the scrap merges up to the max stack
        // of 20, the rest stays behind.
        start_drag(&mut state, &holders, inv_(1));
        end_drag(&mut state, &mut holders, bar_(1), &reg);
        assert_eq!(holders.hotbar.slots[1].as_ref().unwrap().count, 20);
        assert_eq!(holders.inventory.slots[1].as_ref().unwrap().count, 3);

        // Hotbar to an empty inventory slot: moves whole.
        start_drag(&mut state, &holders, bar_(1));
        end_drag(&mut state, &mut holders, inv_(2), &reg);
        assert!(holders.hotbar.slots[1].is_none());
        assert_eq!(holders.inventory.slots[2].as_ref().unwrap().count, 20);
    }

    #[test]
    fn dragging_gear_on_and_off_the_equipment_row() {
        let mut reg = registry();
        reg.register(crate::item::ItemDef {
            name: "vest".to_string(),
            description: String::new(),
            unique: false,
            kind: crate::item::ItemKind::Material,
            max_stack: 1,
            quality_siblings: 1,
            combat: None,
            food: None,
            storage: None,
            armor: Some(crate::item::Armor {
                amount: 40.0,
                area: crate::combat::BodyArea::Chest,
            }),
            good_for: Default::default(),
            picture: None,
            layer_slots: Vec::new(),
            breaks_when_struck: false,
            holds_litres: None,
            carry_slots: 0,
        })
        .unwrap();
        let mut state = HudState::new();
        let mut inv = Inventory::new(3);
        let mut bar = Inventory::new(1);
        let mut worn = Equipment::default();
        inv.slots[0] = Some(stack("vest", 1));
        inv.slots[1] = Some(stack("scrap", 5));
        let mut holders = Holders {
            inventory: &mut inv,
            hotbar: &mut bar,
            container: None,
            equipment: &mut worn,
        };
        let worn_ = |i| at(Holder::Equipment, i);

        // The vest dragged onto slot 3 of the row is worn there.
        start_drag(&mut state, &holders, at(Holder::Inventory, 0));
        end_drag(&mut state, &mut holders, worn_(3), &reg);
        assert_eq!(
            holders.equipment.get(3).map(|s| s.item.as_str()),
            Some("vest")
        );
        assert!(holders.inventory.slots[0].is_none());

        // Scrap is not wearable: dragged on, nothing moves.
        start_drag(&mut state, &holders, at(Holder::Inventory, 1));
        end_drag(&mut state, &mut holders, worn_(0), &reg);
        assert!(holders.equipment.get(0).is_none());
        assert_eq!(holders.inventory.slots[1].as_ref().unwrap().item, "scrap");

        // Along the row: slot 3 to slot 6.
        start_drag(&mut state, &holders, worn_(3));
        assert_eq!(state.dragging, Some(worn_(3)), "a worn slot starts a drag");
        end_drag(&mut state, &mut holders, worn_(6), &reg);
        assert!(holders.equipment.get(3).is_none());
        assert_eq!(
            holders.equipment.get(6).map(|s| s.item.as_str()),
            Some("vest")
        );

        // Onto the scrap: the scrap would go on, so nothing moves.
        start_drag(&mut state, &holders, worn_(6));
        end_drag(&mut state, &mut holders, at(Holder::Inventory, 1), &reg);
        assert_eq!(
            holders.equipment.get(6).map(|s| s.item.as_str()),
            Some("vest")
        );

        // Off, onto an empty hotbar slot: taken off.
        start_drag(&mut state, &holders, worn_(6));
        end_drag(&mut state, &mut holders, at(Holder::Hotbar, 0), &reg);
        assert_eq!(holders.equipment.items().count(), 0);
        assert_eq!(holders.hotbar.slots[0].as_ref().unwrap().item, "vest");
    }

    #[test]
    fn a_click_selects_and_the_splitting_bar_moves_only_its_amount() {
        let reg = registry();
        let mut state = HudState::new();
        let mut inv = Inventory::new(3);
        let mut bar = Inventory::new(1);
        let mut worn = Equipment::default();
        inv.slots[0] = Some(stack("scrap", 10));
        inv.slots[1] = Some(stack("scrap", 18));
        let mut holders = Holders {
            inventory: &mut inv,
            hotbar: &mut bar,
            container: None,
            equipment: &mut worn,
        };
        let inv_ = |i| at(Holder::Inventory, i);

        select_slot(&mut state, &holders, inv_(2));
        assert_eq!(state.selected, None, "an empty slot selects nothing");
        select_slot(&mut state, &holders, inv_(0));
        assert_eq!(state.selected, Some(inv_(0)));

        // The bar is kept between one and the whole stack.
        set_split(&mut state, &holders, 50);
        assert_eq!(state.split, Some(10));
        set_split(&mut state, &holders, 3);
        assert_eq!(state.split, Some(3));

        // 3 dragged to an empty slot: 7 stay.
        start_drag(&mut state, &holders, inv_(0));
        end_drag(&mut state, &mut holders, inv_(2), &reg);
        assert_eq!(holders.inventory.slots[0].as_ref().unwrap().count, 7);
        assert_eq!(holders.inventory.slots[2].as_ref().unwrap().count, 3);

        // 3 more onto 18 of 20 do not fit: nothing moves.
        start_drag(&mut state, &holders, inv_(0));
        end_drag(&mut state, &mut holders, inv_(1), &reg);
        assert_eq!(holders.inventory.slots[0].as_ref().unwrap().count, 7);
        assert_eq!(holders.inventory.slots[1].as_ref().unwrap().count, 18);

        // 2 fit: they join.
        set_split(&mut state, &holders, 2);
        start_drag(&mut state, &holders, inv_(0));
        end_drag(&mut state, &mut holders, inv_(1), &reg);
        assert_eq!(holders.inventory.slots[0].as_ref().unwrap().count, 5);
        assert_eq!(holders.inventory.slots[1].as_ref().unwrap().count, 20);

        // Drop hands the whole stack back.
        let dropped = drop_from(&mut holders, inv_(0)).unwrap();
        assert_eq!((dropped.item.as_str(), dropped.count), ("scrap", 5));
        assert!(holders.inventory.slots[0].is_none());
        assert!(
            drop_from(&mut holders, inv_(0)).is_none(),
            "an empty slot drops nothing"
        );
    }

    #[test]
    fn t_transfers_to_the_other_side_and_shift_t_half() {
        let reg = registry();
        let mut inv = Inventory::new(2);
        let mut bar = Inventory::new(1);
        let mut crate_ = Inventory::new(2);
        inv.slots[0] = Some(stack("scrap", 6));
        crate_.slots[0] = Some(stack("cloth", 4));
        crate_.slots[1] = Some(stack("scrap", 19));
        let mut worn = Equipment::default();
        let mut holders = Holders {
            inventory: &mut inv,
            hotbar: &mut bar,
            container: Some(&mut crate_),
            equipment: &mut worn,
        };

        // Container to inventory, whole stack.
        transfer_slot(&mut holders, at(Holder::Container, 0), false, &reg);
        assert!(holders.container.as_ref().unwrap().slots[0].is_none());
        assert_eq!(holders.inventory.count_of("cloth"), 4);

        // Inventory to container, half of 6 is 3: it tops up the 19
        // to 20, the other 2 take the slot the cloth left.
        transfer_slot(&mut holders, at(Holder::Inventory, 0), true, &reg);
        assert_eq!(
            holders.container.as_ref().unwrap().slots[1]
                .as_ref()
                .unwrap()
                .count,
            20
        );
        assert_eq!(
            holders.container.as_ref().unwrap().slots[0]
                .as_ref()
                .unwrap()
                .count,
            2
        );
        assert_eq!(holders.inventory.count_of("scrap"), 3);

        // Whole stack: the last 3 join the 2.
        transfer_slot(&mut holders, at(Holder::Inventory, 0), false, &reg);
        assert_eq!(
            holders.container.as_ref().unwrap().slots[0]
                .as_ref()
                .unwrap()
                .count,
            5
        );
        assert_eq!(holders.inventory.count_of("scrap"), 0);

        // Container to a full inventory: the stack comes back.
        holders.inventory.slots[0] = Some(stack("cloth", 20));
        holders.inventory.slots[1] = Some(stack("cloth", 20));
        transfer_slot(&mut holders, at(Holder::Container, 0), false, &reg);
        assert_eq!(
            holders.container.as_ref().unwrap().slots[0]
                .as_ref()
                .unwrap()
                .count,
            5
        );

        // Empty slot: nothing happens.
        transfer_slot(&mut holders, at(Holder::Hotbar, 0), false, &reg);
        assert_eq!(holders.container.as_ref().unwrap().count_of("scrap"), 25);

        // No container open: nothing moves.
        let mut closed = Holders {
            inventory: &mut inv,
            hotbar: &mut bar,
            container: None,
            equipment: &mut worn,
        };
        transfer_slot(&mut closed, at(Holder::Inventory, 0), false, &reg);
        assert_eq!(closed.inventory.count_of("cloth"), 40);
    }

    #[test]
    fn using_a_weapon_slot_puts_it_in_the_hands_and_swaps_the_held_one() {
        let mut reg = registry();
        reg.register(crate::item::ItemDef {
            name: "pipe".to_string(),
            description: String::new(),
            unique: false,
            kind: crate::item::ItemKind::Weapon,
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
            holds_litres: None,
            carry_slots: 0,
        })
        .unwrap();
        reg.register(crate::item::ItemDef {
            name: "hatchet".to_string(),
            description: String::new(),
            unique: false,
            kind: crate::item::ItemKind::Tool,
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
            holds_litres: None,
            carry_slots: 0,
        })
        .unwrap();
        let mut stats = crate::survival::SurvivalStats::default();
        let mut gear = Equipment::default();
        let mut bar = Hotbar::default();
        bar.slots.slots[0] = Some(stack("pipe", 1));
        bar.slots.slots[1] = Some(stack("hatchet", 1));

        // The key holds the pipe; it stays in the bar (Rust).
        hotbar_key(&mut stats, &mut bar, 0, &reg, &mut gear).unwrap();
        assert_eq!(bar.held, Some(0));
        assert_eq!(bar.held_stack().unwrap().item, "pipe");
        assert!(bar.slots.slots[0].is_some(), "the pipe stays in the bar");
        assert_eq!(
            gear.items().count(),
            0,
            "the hands hold a bar slot, not a copy"
        );

        // Another key switches; the same key again puts it away.
        hotbar_key(&mut stats, &mut bar, 1, &reg, &mut gear).unwrap();
        assert_eq!(bar.held_stack().unwrap().item, "hatchet");
        hotbar_key(&mut stats, &mut bar, 1, &reg, &mut gear).unwrap();
        assert_eq!(bar.held, None, "put away");

        // Double click on a weapon in any holder does nothing; on an
        // empty slot it is an error.
        use_slot(&mut stats, &mut bar.slots, 0, &reg, &mut gear).unwrap();
        assert!(bar.slots.slots[0].is_some());
        assert_eq!(
            hotbar_key(&mut stats, &mut bar, 5, &reg, &mut gear),
            Err(SurvivalError::EmptySlot(5))
        );
    }

    #[test]
    fn drop_slot_takes_the_whole_stack() {
        let mut inv = Inventory::new(2);
        inv.slots[0] = Some(stack("scrap", 5));
        let dropped = drop_slot(&mut inv, 0).unwrap();
        assert_eq!(dropped.count, 5);
        assert!(inv.slots[0].is_none());
        assert!(drop_slot(&mut inv, 1).is_none(), "empty slot drops nothing");
    }

    #[test]
    fn hotbar_keys_are_rusts_belt_keys() {
        assert_eq!(hotbar_slot(1), Some(0));
        assert_eq!(hotbar_slot(6), Some(5));
        assert_eq!(hotbar_slot(7), None);
        assert_eq!(hotbar_slot(0), None);
        const { assert!(HOTBAR_SLOTS == 6) };
    }

    #[test]
    fn slot_labels() {
        assert_eq!(slot_label(None), "");
        assert_eq!(slot_label(Some(&stack("hatchet", 1))), "hatchet");
        assert_eq!(slot_label(Some(&stack("scrap", 6))), "scrap x6");
    }

    #[test]
    fn move_stack_swaps_different_items() {
        let mut inv = Inventory::new(2);
        inv.slots[0] = Some(stack("scrap", 5));
        inv.slots[1] = Some(stack("cloth", 3));
        move_stack(&mut inv, 0, 1, 20);
        assert_eq!(inv.slots[0].as_ref().unwrap().item, "cloth");
        assert_eq!(inv.slots[1].as_ref().unwrap().item, "scrap");
    }
}
