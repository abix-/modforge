//! What a person knows (topside life.md "What a person knows"):
//! things seen, who hurt them, the last seen threat. The brain only
//! considers what is in here; perception writes it; nothing is
//! broadcast (operator: no advertising, "things describe what they
//! are good for and people remember what they saw"). Engine-free:
//! glam positions and plain ids.

use glam::Vec3;

use crate::actor::ActorId;
use crate::survival::Need;

/// What a kind of thing is good for: the needs it can satisfy and
/// by how much, as a field on its def (an item's `good_for`, a
/// monument type's, the bunker's). A box of food is good for hunger;
/// a camp for rest and safety.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GoodFor {
    pub needs: Vec<(Need, f32)>,
}

impl GoodFor {
    pub fn new(needs: &[(Need, f32)]) -> Self {
        Self {
            needs: needs.to_vec(),
        }
    }

    /// How much this satisfies `need`, zero if it does not.
    pub fn satisfies(&self, need: Need) -> f32 {
        self.needs
            .iter()
            .find(|(n, _)| *n == need)
            .map_or(0.0, |(_, v)| *v)
    }
}

/// A thing the person knows of: what kind, where, when, and what
/// was seen inside it. `key` is the consumer's handle for it (an
/// entity index, a site index), so the brain can hand it back;
/// `kind` names the def, and the registry says what that kind does.
/// No copy of the def's numbers lives here (life.md "What things are
/// good for": memory stores only what it saw).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Known {
    pub key: u64,
    pub kind: String,
    pub position: Vec3,
    /// Tick last seen.
    pub seen_at: u64,
    /// Tick last checked up close (looted, opened), if ever.
    pub checked_at: Option<u64>,
    /// What was seen inside it when last checked, each kind with how
    /// many; None until looked (believed to hold something), empty
    /// when it was found bare.
    pub held: Option<Vec<(String, u32)>>,
    /// The water its containers held when last checked, in litres
    /// (crate::fluid).
    #[serde(default)]
    pub litres: f32,
    /// Who told them of it, if they know it by being told and have not
    /// seen it since (topside life.md "What a person knows": told).
    pub told_by: Option<ActorId>,
}

impl Known {
    /// Never looked inside, or found holding something.
    pub fn believed_to_hold(&self) -> bool {
        self.held.as_ref().is_none_or(|h| !h.is_empty())
    }

    /// Seen holding this kind of stack.
    pub fn held_kind(&self, kind: &str) -> bool {
        self.held_count(kind) > 0
    }

    /// How many of this kind were seen inside when last checked.
    pub fn held_count(&self, kind: &str) -> u32 {
        self.held.as_ref().map_or(0, |h| {
            h.iter().filter(|(k, _)| k == kind).map(|(_, n)| n).sum()
        })
    }
}

/// What a remembered thing is worth for hunger or thirst, the RimWorld
/// way (topside life.md "What things are good for"): a box does not
/// feed anyone, the food seen inside it does. The best `food` number
/// among the kinds seen inside, including a drink of stored water.
/// A source has its own food value. The game checks whether it is dry.
pub fn food_worth(known: &Known, need: Need, items: &crate::item::ItemRegistry) -> f32 {
    let fills = |food: crate::item::FoodStats| match need {
        Need::Hunger => food.hunger,
        Need::Thirst => food.thirst,
        Need::Rest | Need::Safety => 0.0,
    };
    if let Some(def) = items.def(&known.kind)
        && def.kind == crate::item::ItemKind::Source
    {
        return def.food.map_or(0.0, fills);
    }
    let Some(held) = &known.held else {
        return 0.0;
    };
    // Compare one drink with one serving of food. Score a copy of the
    // last observation, leaving the actual water for the slot action.
    let water = if need == Need::Thirst && known.litres > 0.0 {
        crate::fluid::drink_points(known.litres)
    } else {
        0.0
    };
    held.iter()
        .filter_map(|(kind, _)| items.def(kind).and_then(|d| d.food))
        .map(fills)
        .fold(water, f32::max)
}

/// One inventory's food and water, in the same points as survival needs.
pub(crate) fn supply_points<'a>(
    supplies: impl IntoIterator<Item = (&'a str, u32)>,
    litres: f32,
    items: &crate::item::ItemRegistry,
) -> (f32, f32) {
    let (mut hunger, mut thirst) = (0.0, litres * crate::fluid::THIRST_PER_LITRE);
    for (kind, count) in supplies {
        if let Some(food) = items.def(kind).and_then(|d| d.food) {
            hunger += food.hunger * count as f32;
            thirst += food.thirst * count as f32;
        }
    }
    (hunger, thirst)
}

/// How many days the food in `supplies` (each kind with how many) and
/// the water in `litres` (crate::fluid, what its containers hold) last
/// `people`, `per_day` being one person's hunger and thirst points a day:
/// (food, water). Infinite when nobody eats or drinks.
pub fn days_of<'a>(
    supplies: impl IntoIterator<Item = (&'a str, u32)>,
    litres: f32,
    people: u32,
    per_day: (f32, f32),
    items: &crate::item::ItemRegistry,
) -> (f32, f32) {
    let (hunger, thirst) = supply_points(supplies, litres, items);
    let days = |have: f32, per: f32| {
        if per * people as f32 > 0.0 {
            have / (per * people as f32)
        } else {
            f32::INFINITY
        }
    };
    (days(hunger, per_day.0), days(thirst, per_day.1))
}

/// What a bunker is short of (topside design.md "Taking loot"): the food
/// in `supplies` and the water in `litres` against what `people` eat and
/// drink in `days` (food days, water days; `days_of`). Every need that
/// falls short, the shortest first; empty when the store covers them all.
pub fn short_of<'a>(
    supplies: impl IntoIterator<Item = (&'a str, u32)>,
    litres: f32,
    people: u32,
    days: (f32, f32),
    per_day: (f32, f32),
    items: &crate::item::ItemRegistry,
) -> Vec<Need> {
    let (food, water) = days_of(supplies, litres, people, per_day, items);
    let mut short: Vec<(Need, f32)> = [
        (Need::Hunger, food / days.0),
        (Need::Thirst, water / days.1),
    ]
    .into_iter()
    .filter(|(_, c)| *c < 1.0)
    .collect();
    short.sort_by(|a, b| a.1.total_cmp(&b.1));
    short.into_iter().map(|(n, _)| n).collect()
}

/// One thing said: which line it was (its rule's name, storyteller
/// `LineDef::name`; for telling, asking, offering and threatening the
/// kind: "told", "asked", "offered", "threatened") and its words as said.
/// Replies, pivot points, and feelings go by the name, never the words.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Line {
    pub name: String,
    pub words: String,
}

/// Something a person did, or had done to them (topside life.md "What a
/// person did").
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Did {
    /// Ate or drank this item (a can, a water bottle).
    Ate(String),
    /// Read this item (a note).
    Read(String),
    Slept,
    /// Took this many of an item from a box.
    Took(String, u32),
    /// Put this many of an item into a box (a bunker person's store).
    Stocked(String, u32),
    /// Hit this person for this much.
    Hit(ActorId, f32),
    /// Was hit by this person (None: not a person, as the storm) for this
    /// much.
    WasHit(Option<ActorId>, f32),
    /// Killed this person.
    Killed(ActorId),
    /// Died, killed by this person (None: not a person), of this: the
    /// damage's name, or hunger, thirst, the storm.
    Died(Option<ActorId>, String),
    Respawned,
    /// Went through a doorway.
    Doorway,
    /// Knocked on a closed door.
    Knocked,
    /// Heard this person knock on a closed door.
    HeardKnocking(ActorId),
    /// Traded with this person (crate::trade): gave the first, got the
    /// second, each "item xN" joined.
    Traded(ActorId, String, String),
    /// Asked this person to trade and was refused (not worth it to them,
    /// or nothing to pay with).
    TradeRefused(ActorId),
    /// Said this line to this person (crate::talk).
    Talked(ActorId, Line),
    /// Was said this line by this person.
    Heard(ActorId, Line),
    /// Was told by this person what was done to them, and when (tick):
    /// word of it spreading (crate::talk::share).
    WasTold(ActorId, u64, Box<Did>),
    /// Saw this person (`Memory::saw`).
    Saw(ActorId),
    /// The conversation with this person ended, closed by either of them.
    TalkEnded(ActorId),
    /// Did this, in words ("opened a door", "moved to 3, 0, 5"): an act
    /// whose result has no kind of its own above.
    Done(String),
    /// Tried this, in words, and it failed for the second's reason
    /// ("use", "nothing in reach"; RimWorld's job fail reasons).
    Failed(String, String),
}

impl Did {
    fn remap_person(&mut self, from: ActorId, to: ActorId) {
        let who = match self {
            Self::Hit(id, _)
            | Self::Killed(id)
            | Self::HeardKnocking(id)
            | Self::Traded(id, ..)
            | Self::TradeRefused(id)
            | Self::Talked(id, _)
            | Self::Heard(id, _)
            | Self::Saw(id)
            | Self::TalkEnded(id)
            | Self::WasHit(Some(id), _)
            | Self::Died(Some(id), _) => id,
            Self::WasTold(id, _, event) => {
                event.remap_person(from, to);
                id
            }
            Self::Ate(_)
            | Self::Read(_)
            | Self::Slept
            | Self::Took(..)
            | Self::Stocked(..)
            | Self::WasHit(None, _)
            | Self::Died(None, _)
            | Self::Respawned
            | Self::Doorway
            | Self::Knocked
            | Self::Done(_)
            | Self::Failed(..) => return,
        };
        if *who == from {
            *who = to;
        }
    }

    /// What kind of thing it was, for counting: "ate", "slept", "took",
    /// "put in", "hit", "was hit", "killed", "died", "respawned",
    /// "doorway".
    pub fn kind(&self) -> &'static str {
        match self {
            Did::Ate(_) => "ate",
            Did::Read(_) => "read",
            Did::Slept => "slept",
            Did::Took(..) => "took",
            Did::Stocked(..) => "put in",
            Did::Hit(..) => "hit",
            Did::WasHit(..) => "was hit",
            Did::Killed(_) => "killed",
            Did::Died(..) => "died",
            Did::Respawned => "respawned",
            Did::Doorway => "doorway",
            Did::Knocked => "knocked",
            Did::HeardKnocking(_) => "heard knocking",
            Did::Traded(..) => "traded",
            Did::TradeRefused(_) => "refused a trade",
            Did::Talked(..) => "talked",
            Did::Heard(..) => "heard",
            Did::WasTold(..) => "was told",
            Did::Saw(_) => "saw",
            Did::TalkEnded(_) => "talk ended",
            Did::Done(_) => "done",
            Did::Failed(..) => "failed",
        }
    }

    /// In plain words, people by their id: "ate canned food", "was hit by
    /// 12 for 8", "died of hatchet, killed by 12".
    pub fn words(&self) -> String {
        let who = |by: &Option<ActorId>| by.map_or("nobody".to_string(), |a| a.0.to_string());
        match self {
            Did::Ate(item) => format!("ate {item}"),
            Did::Read(item) => format!("read {item}"),
            Did::Slept => "slept".to_string(),
            Did::Took(item, n) => format!("took {n} {item}"),
            Did::Stocked(item, n) => format!("put in {n} {item}"),
            Did::Hit(whom, amount) => format!("hit {} for {amount:.0}", whom.0),
            Did::WasHit(by, amount) => format!("was hit by {} for {amount:.0}", who(by)),
            Did::Killed(whom) => format!("killed {}", whom.0),
            Did::Died(by, of) => format!("died of {of}, killed by {}", who(by)),
            Did::Respawned => "respawned".to_string(),
            Did::Doorway => "went through a doorway".to_string(),
            Did::Knocked => "knocked on a door".to_string(),
            Did::HeardKnocking(by) => format!("heard {} knock", by.0),
            Did::Traded(with, gave, got) => {
                format!("traded with {}: gave {gave}, got {got}", with.0)
            }
            Did::TradeRefused(by) => format!("was refused a trade by {}", by.0),
            Did::Talked(whom, said) => format!("said to {}: {}", whom.0, said.words),
            Did::Heard(by, said) => format!("heard from {}: {}", by.0, said.words),
            Did::WasTold(by, _, what) => format!("was told by {}: {}", by.0, what.words()),
            Did::Saw(whom) => format!("saw {}", whom.0),
            Did::TalkEnded(with) => format!("ended a talk with {}", with.0),
            Did::Done(what) => what.clone(),
            Did::Failed(what, why) => format!("could not {what}: {why}"),
        }
    }
}

/// A person's memory: things seen, grudges, the last threat, and what
/// they did.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Memory {
    pub known: Vec<Known>,
    /// Who hurt me, and how much, most recent last.
    pub hurt_by: Vec<(ActorId, f32)>,
    /// The last hostile seen: who, where, when.
    pub last_threat: Option<(ActorId, Vec3, u64)>,
    /// Everything they did, and when (tick), oldest first; the oldest go
    /// past `DONE_KEPT`.
    pub done: Vec<(u64, Did)>,
    /// What they learned about staying alive (topside life.md "Learning
    /// to stay alive").
    pub learned: crate::learn::Learned,
    /// The things (by key) they keep quiet: never passed on
    /// (crate::talk::share).
    pub quiet: Vec<u64>,
}

/// How many things done a person remembers.
pub const DONE_KEPT: usize = 1024;

/// Memories older than this are forgotten (ticks at 60 a second: a
/// game day of 1200 s is 72000 ticks; a thing is remembered for
/// three days).
pub const FORGET_AFTER: u64 = 3 * 72_000;

impl Memory {
    pub(crate) fn retire_person(&mut self, live: ActorId) {
        if self.last_threat.is_some_and(|(who, ..)| who == live) {
            self.last_threat = None;
        }
    }

    pub(crate) fn move_person(&mut self, live: ActorId, retired: ActorId) {
        for (_, event) in &mut self.done {
            event.remap_person(live, retired);
        }
        for known in &mut self.known {
            if known.told_by == Some(live) {
                known.told_by = Some(retired);
            }
        }
        for (who, _) in &mut self.hurt_by {
            if *who == live {
                *who = retired;
            }
        }
        if let Some((who, ..)) = &mut self.last_threat
            && *who == live
        {
            *who = retired;
        }
    }

    /// Note a thing seen now. An already known thing is refreshed
    /// (its seen tick and position), never duplicated.
    pub fn see(&mut self, key: u64, kind: &str, position: Vec3, now: u64) {
        match self.known.iter_mut().find(|k| k.key == key) {
            Some(k) => {
                k.seen_at = now;
                k.position = position;
                k.told_by = None;
            }
            None => self.known.push(Known {
                key,
                kind: kind.to_string(),
                position,
                seen_at: now,
                checked_at: None,
                held: None,
                litres: 0.0,
                told_by: None,
            }),
        }
    }

    /// Told of a thing by someone: known as they know it (where it was,
    /// what they saw in it, however stale), told by them. A thing already
    /// known is kept as it is: what was seen beats what was said.
    pub fn told(&mut self, thing: &Known, by: ActorId, now: u64) {
        if self.known.iter().any(|k| k.key == thing.key) {
            return;
        }
        self.known.push(Known {
            seen_at: now,
            told_by: Some(by),
            ..thing.clone()
        });
    }

    /// Note a thing checked up close now: what was found inside it,
    /// each kind with how many (empty when bare), and the water its
    /// containers held (crate::fluid).
    pub fn checked(&mut self, key: u64, held: Vec<(String, u32)>, litres: f32, now: u64) {
        if let Some(k) = self.known.iter_mut().find(|k| k.key == key) {
            k.checked_at = Some(now);
            k.seen_at = now;
            k.held = Some(held);
            k.litres = litres;
        }
    }

    /// A place (not a box) visited up close now: it counts as checked,
    /// and what it was believed to offer stays as it was.
    pub fn visited(&mut self, key: u64, now: u64) {
        if let Some(k) = self.known.iter_mut().find(|k| k.key == key) {
            k.checked_at = Some(now);
            k.seen_at = now;
        }
    }

    /// Keep a thing quiet: asked to, or wanting to.
    pub fn keep_quiet(&mut self, key: u64) {
        if !self.quiet.contains(&key) {
            self.quiet.push(key);
        }
    }

    /// A thing is gone (despawned): forget it.
    pub fn gone(&mut self, key: u64) {
        self.known.retain(|k| k.key != key);
    }

    /// Saw this person now: noted, unless they were noted seen within
    /// `again` ticks (someone in view every think is one sighting, not one
    /// a think, so the deeds kept are not all sightings).
    pub fn saw(&mut self, who: ActorId, now: u64, again: u64) {
        let recent = self
            .done
            .iter()
            .rev()
            .take_while(|(t, _)| now.saturating_sub(*t) <= again)
            .any(|(_, d)| *d == Did::Saw(who));
        if !recent {
            self.did(Did::Saw(who), now);
        }
    }

    /// Note something done now.
    pub fn did(&mut self, what: Did, now: u64) {
        self.done.push((now, what));
        if self.done.len() > DONE_KEPT {
            self.done.remove(0);
        }
    }

    /// Who killed them last, and of what: None if they never died.
    pub fn killed_by(&self) -> Option<(Option<ActorId>, &str)> {
        self.done.iter().rev().find_map(|(_, d)| match d {
            Did::Died(by, of) => Some((*by, of.as_str())),
            _ => None,
        })
    }

    pub fn hurt(&mut self, by: ActorId, amount: f32) {
        self.hurt_by.push((by, amount));
        if self.hurt_by.len() > 16 {
            self.hurt_by.remove(0);
        }
    }

    pub fn threat(&mut self, who: ActorId, at: Vec3, now: u64) {
        self.last_threat = Some((who, at, now));
    }

    /// Drop what is too old to trust.
    pub fn forget_old(&mut self, now: u64) {
        self.expire(now, None);
    }

    /// Seeing the outside of a box refreshes its location, never its
    /// contents. Once the observation expires, look inside again before
    /// relying on a remembered meal or assuming the box is still empty.
    pub fn forget_stale(&mut self, now: u64, contents_age: u64) {
        self.expire(now, Some(contents_age));
    }

    fn expire(&mut self, now: u64, contents_age: Option<u64>) {
        self.known.retain_mut(|k| {
            if now.saturating_sub(k.seen_at) >= FORGET_AFTER {
                return false;
            }
            if k.held.is_some()
                && let Some(age) = contents_age
                && k.checked_at
                    .is_some_and(|when| now.saturating_sub(when) >= age)
            {
                k.checked_at = None;
                k.held = None;
                k.litres = 0.0;
            }
            true
        });
        if let Some((_, _, when)) = self.last_threat
            && now.saturating_sub(when) >= FORGET_AFTER
        {
            self.last_threat = None;
        }
    }

    /// Known things worth something for `need` and believed to still
    /// hold something, with what they give. `worth` is the registry's
    /// answer for a remembered thing (the brain never reads the
    /// world, and memory never copies a def).
    pub fn good_for<'a>(
        &'a self,
        need: Need,
        worth: &'a dyn Fn(&Known, Need) -> f32,
    ) -> impl Iterator<Item = (&'a Known, f32)> + 'a {
        self.known
            .iter()
            .filter(|k| k.believed_to_hold())
            .filter_map(move |k| {
                let v = worth(k, need);
                (v > 0.0).then_some((k, v))
            })
    }

    /// Known things never checked up close, nearest to `from` first:
    /// where to go looking.
    pub fn unchecked_nearest(&self, from: Vec3) -> Option<&Known> {
        self.known
            .iter()
            .filter(|k| k.checked_at.is_none())
            .min_by(|a, b| {
                a.position
                    .distance(from)
                    .total_cmp(&b.position.distance(from))
            })
    }

    pub fn knows(&self, key: u64) -> bool {
        self.known.iter().any(|k| k.key == key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a person did is kept in order, the oldest going past the
    /// limit, and the last death says who killed them.
    #[test]
    fn a_person_remembers_what_they_did_and_who_killed_them() {
        let mut m = Memory::default();
        assert_eq!(m.killed_by(), None);
        m.did(Did::Ate("canned food".to_string()), 5);
        m.did(Did::Died(Some(ActorId(7)), "hatchet".to_string()), 9);
        m.did(Did::Respawned, 10);
        m.did(Did::Died(None, "hunger".to_string()), 20);
        assert_eq!(m.killed_by(), Some((None, "hunger")));
        assert_eq!(m.done[0], (5, Did::Ate("canned food".to_string())));
        for t in 0..DONE_KEPT as u64 {
            m.did(Did::Slept, 100 + t);
        }
        assert_eq!(m.done.len(), DONE_KEPT);
        assert_eq!(m.done[0].1, Did::Slept, "the oldest went");
    }

    /// An act's result is remembered either way: done, or failed and why.
    #[test]
    fn an_act_is_remembered_done_or_failed_and_why() {
        let mut m = Memory::default();
        m.did(Did::Done("opened a door".to_string()), 3);
        m.did(
            Did::Failed("use".to_string(), "nothing in reach".to_string()),
            4,
        );
        let words: Vec<String> = m.done.iter().map(|(_, d)| d.words()).collect();
        assert_eq!(words, ["opened a door", "could not use: nothing in reach"]);
        assert_eq!(m.done[1].1.kind(), "failed");
    }

    #[test]
    fn a_box_is_worth_the_food_seen_inside_it() {
        use crate::item::{FoodStats, ItemDef, ItemKind, ItemRegistry};
        let mut items = ItemRegistry::default();
        items
            .register(ItemDef {
                name: "canned food".to_string(),
                description: String::new(),
                unique: false,
                kind: ItemKind::Food,
                max_stack: 10,
                quality_siblings: 1,
                combat: None,
                food: Some(FoodStats {
                    hunger: 50.0,
                    thirst: 0.0,
                    health: 5.0,
                }),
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
        let mut memory = Memory::default();
        memory.see(1, "storage box", Vec3::ZERO, 0);
        assert_eq!(
            food_worth(&memory.known[0], Need::Hunger, &items),
            0.0,
            "never looked inside"
        );
        memory.checked(
            1,
            vec![("scrap".to_string(), 2), ("canned food".to_string(), 1)],
            0.0,
            5,
        );
        assert_eq!(
            food_worth(&memory.known[0], Need::Hunger, &items),
            50.0,
            "the cans inside"
        );
        assert_eq!(food_worth(&memory.known[0], Need::Thirst, &items), 0.0);
    }

    /// A well is worth its own water, seen or not, and never runs out.
    #[test]
    fn a_source_is_worth_what_it_fills() {
        use crate::item::{FoodStats, ItemDef, ItemKind, ItemRegistry};
        let mut items = ItemRegistry::default();
        items
            .register(ItemDef {
                name: "well".to_string(),
                description: String::new(),
                unique: false,
                kind: ItemKind::Source,
                max_stack: 1,
                quality_siblings: 1,
                combat: None,
                food: Some(FoodStats {
                    hunger: 0.0,
                    thirst: 100.0,
                    health: 0.0,
                }),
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
        let mut memory = Memory::default();
        memory.see(1, "well", Vec3::ZERO, 0);
        assert_eq!(
            food_worth(&memory.known[0], Need::Thirst, &items),
            100.0,
            "the well's water"
        );
        assert_eq!(food_worth(&memory.known[0], Need::Hunger, &items), 0.0);
        assert!(
            memory.known[0].believed_to_hold(),
            "a source is never empty"
        );
    }

    /// The registry's answer in these tests: a storage box is worth
    /// 50 for hunger, nothing else is worth anything.
    fn worth(known: &Known, need: Need) -> f32 {
        if known.kind == "storage box" && need == Need::Hunger {
            50.0
        } else {
            0.0
        }
    }

    /// One of each kind named.
    fn kinds(kinds: &[&str]) -> Vec<(String, u32)> {
        kinds.iter().map(|k| (k.to_string(), 1)).collect()
    }

    #[test]
    fn a_bunker_is_short_of_what_does_not_cover_everyone_for_the_days() {
        use crate::item::{FoodStats, ItemDef, ItemKind, ItemRegistry};
        let mut items = ItemRegistry::default();
        items
            .register(ItemDef {
                name: "canned food".to_string(),
                description: String::new(),
                unique: false,
                kind: ItemKind::Food,
                max_stack: 10,
                quality_siblings: 1,
                combat: None,
                food: Some(FoodStats {
                    hunger: 50.0,
                    thirst: 0.0,
                    health: 0.0,
                }),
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
        // Two people, one day, 100 hunger and 200 thirst each a day: four
        // cans and 4 litres (100 thirst a litre) cover it.
        let per_day = (100.0, 200.0);
        assert!(short_of([("canned food", 4)], 4.0, 2, (1.0, 1.0), per_day, &items).is_empty());
        assert_eq!(
            short_of([("canned food", 4)], 1.0, 2, (1.0, 1.0), per_day, &items),
            [Need::Thirst]
        );
        assert_eq!(
            short_of([("canned food", 1)], 4.0, 2, (1.0, 1.0), per_day, &items),
            [Need::Hunger]
        );
        assert_eq!(
            short_of([("canned food", 2)], 0.5, 2, (1.0, 1.0), per_day, &items),
            [Need::Thirst, Need::Hunger],
            "short of both, the shortest first"
        );
        assert_eq!(
            days_of([], 80.0, 2, per_day, &items).1,
            20.0,
            "80 L is 20 days for two"
        );
    }

    #[test]
    fn seeing_twice_refreshes_and_never_duplicates() {
        let mut m = Memory::default();
        m.see(7, "storage box", Vec3::new(1.0, 0.0, 0.0), 10);
        m.see(7, "storage box", Vec3::new(2.0, 0.0, 0.0), 20);
        assert_eq!(m.known.len(), 1);
        assert_eq!(m.known[0].seen_at, 20);
        assert_eq!(m.known[0].position.x, 2.0);
        assert!(m.knows(7) && !m.knows(8));
    }

    #[test]
    fn a_checked_box_is_remembered_by_what_it_held() {
        let mut m = Memory::default();
        m.see(7, "storage box", Vec3::ZERO, 10);
        assert!(m.known[0].believed_to_hold(), "never looked: believed full");
        assert!(!m.known[0].held_kind("canned food"), "not seen yet");
        m.checked(
            7,
            vec![
                ("canned food".to_string(), 7),
                ("canned food".to_string(), 3),
                ("pipe".to_string(), 1),
            ],
            0.0,
            30,
        );
        let box_ = &m.known[0];
        assert_eq!(box_.checked_at, Some(30));
        assert!(box_.held_kind("canned food") && box_.held_kind("pipe"));
        assert_eq!(box_.held_count("canned food"), 10, "every stack counted");
        assert!(!box_.held_kind("cloth"));
        assert!(box_.believed_to_hold());
    }

    #[test]
    fn checked_empty_things_are_not_good_for_anything_until_seen_full_again() {
        let mut m = Memory::default();
        m.see(7, "storage box", Vec3::ZERO, 10);
        assert_eq!(m.good_for(Need::Hunger, &worth).count(), 1);
        assert_eq!(
            m.good_for(Need::Rest, &worth).count(),
            0,
            "a box is not a bed"
        );
        m.checked(7, vec![], 0.0, 30);
        assert_eq!(m.good_for(Need::Hunger, &worth).count(), 0, "known empty");
        assert!(
            m.unchecked_nearest(Vec3::ZERO).is_none(),
            "checked, so not a place to look"
        );
        m.checked(7, kinds(&["canned food"]), 0.0, 40);
        assert_eq!(m.good_for(Need::Hunger, &worth).count(), 1);
    }

    #[test]
    fn looking_goes_to_the_nearest_unchecked_thing() {
        let mut m = Memory::default();
        m.see(1, "wreck", Vec3::new(50.0, 0.0, 0.0), 1);
        m.see(2, "wreck", Vec3::new(10.0, 0.0, 0.0), 1);
        m.see(3, "wreck", Vec3::new(5.0, 0.0, 0.0), 1);
        m.checked(3, vec![], 0.0, 2);
        assert_eq!(m.unchecked_nearest(Vec3::ZERO).unwrap().key, 2);
    }

    #[test]
    fn old_things_and_threats_are_forgotten_and_grudges_are_kept_short() {
        let mut m = Memory::default();
        m.see(1, "wreck", Vec3::ZERO, 0);
        m.threat(ActorId(9), Vec3::ZERO, 0);
        m.forget_old(FORGET_AFTER - 1);
        assert_eq!(m.known.len(), 1);
        assert!(m.last_threat.is_some());
        m.forget_old(FORGET_AFTER);
        assert!(m.known.is_empty());
        assert!(m.last_threat.is_none());
        for i in 0..20 {
            m.hurt(ActorId(i), 1.0);
        }
        assert_eq!(m.hurt_by.len(), 16);
        assert_eq!(m.hurt_by.last().unwrap().0, ActorId(19));
        m.gone(1);
    }
}
