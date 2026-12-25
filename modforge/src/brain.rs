//! The brain's rules (topside life.md "The brain"): what a person may do,
//! as the enter conditions and tasks of a StateTree (docs/statetree.md).
//! No engine, no entities: a `Perception` in, actions and one `Do` out.
//! What a person is doing between thinks is the tree's `Record`; which
//! states there are, in what order, is the game's tree. Every random
//! choice comes from a `Roll` the consumer seeds by tick and ActorId, so
//! a replay decides the same.
//!
//! Prior art: Endless's decision system, The Sims' needs (the worst need
//! drives the pick; what is known, not what exists, is considered),
//! Halo 2's lesson that the brain never reads the world directly.

use glam::Vec3;

use crate::actions::Action;
use crate::actor::{ActorId, Behaviour, Personality};
use crate::learn::{Band, Choice, Situation};
use crate::memory::{Known, Memory};
use crate::monument::Roll;
use crate::statetree::{
    Context, Enter, Holds, ROOT, Select, StateDef, StateId, Status, Target, Task, Transition, When,
};
use crate::survival::{Need, SurvivalStats};

/// What the consumer saw this think. Positions are world metres; y
/// is up and the ground is x and z. The brain steers with `Aim` at a
/// ground point and `Move` along the ground's x and z.
#[derive(Clone)]
pub struct Perception<'a> {
    pub now: u64,
    pub position: Vec3,
    pub yaw: f32,
    pub health_fraction: f32,
    pub needs: SurvivalStats,
    pub home: Option<Vec3>,
    pub behaviour: Behaviour,
    pub at_home: bool,
    pub asleep: bool,
    /// The nearest hostile in sight, if any.
    pub hostile: Option<(ActorId, Vec3)>,
    /// What this game tells the brain beyond what every game senses (its
    /// storm, its bunker, the water carried); `&()` for none.
    pub game: &'a dyn GameFacts,
    /// It is night (the consumer's day clock): people with a home go
    /// home and sleep until morning (`sleeps_tonight`).
    pub night: bool,
    /// Something in their own bags answers hunger, and thirst: they
    /// eat and drink what they carry before going for more.
    pub carries_food: bool,
    pub carries_drink: bool,
    /// Their bags hold no more.
    pub bags_full: bool,
    pub memory: &'a Memory,
    pub personality: &'a Personality,
    /// The registry's answer for a remembered thing: how much its
    /// kind is worth for a need (RimWorld: the def says, memory only
    /// remembers the kind). The consumer builds it from its
    /// registries; the brain never reads the world.
    pub worth: &'a dyn Fn(&Known, Need) -> f32,
    /// Whether this person can reach a standing spot from here, taking
    /// temporary route failures into account.
    pub standable: &'a dyn Fn(Vec3) -> bool,
    /// Where a stroll can go from here, every spot reachable without a
    /// search (topside life.md "Wander": the walk grid's chunk and its
    /// doorways). Asked only when they stroll.
    pub reachable: &'a dyn Fn() -> Vec<Vec3>,
    /// Whether a spot is off the map this person carries: never seen.
    pub unknown: &'a dyn Fn(Vec3) -> bool,
    /// A place they were asked to go to and wait at (an episode's errand:
    /// topside episodes.md), weighed like any other choice.
    pub asked: Option<Vec3>,
    /// Someone in sight, not hostile, carrying more than they need of what
    /// answers one of this person's needs (crate::trade): who, where, and
    /// the need. The consumer finds them from what people carry.
    pub trader: Option<(ActorId, Vec3, Need)>,
}

/// What a game tells the brain that not every game has: topside's storm,
/// its bunker's store and the water its people carry (topside design.md
/// "The storm", "Taking loot"). The game's own type answers; a game with
/// none of these gives `()`, and every answer is none.
pub trait GameFacts {
    /// Some worlds require actual shelter before sleep, even if a bed
    /// marker is within reach through a wall.
    fn requires_shelter(&self) -> bool {
        false
    }

    /// In worlds where hunger and thirst kill but exhaustion does not,
    /// finish a critical supply trip before resting.
    fn supplies_before_sleep(&self) -> bool {
        false
    }

    /// A reachable venue that currently offers a service for this person.
    /// Report the person's current position when already in service range.
    /// The host applies the effect, which can happen on a later tick.
    fn service(&self) -> Option<(Need, Vec3)> {
        None
    }

    /// For a reserved order the host supplies the actual standing position,
    /// reporting current feet once the activity can be performed here.
    fn standing_order(&self) -> bool {
        false
    }

    /// Reuse the same shelter trip for exposure without inventing a storm.
    fn needs_cover(&self) -> bool {
        self.storm_coming()
    }

    /// A forecast offers cover as an instinct. Only confirmed danger
    /// requires the walker to take and keep a reachable refuge.
    fn cover_required(&self) -> bool {
        false
    }
    /// The storm is coming or here: hide or die.
    fn storm_coming(&self) -> bool {
        false
    }
    /// Their bunker's store, if they have one: its key and where.
    fn store(&self) -> Option<(u64, Vec3)> {
        None
    }
    /// What their bunker is short of, by what they remember of its store
    /// and what they carry: the needs that send them out for more, the
    /// shortest first.
    fn bunker_short(&self) -> &[Need] {
        &[]
    }
    /// They carry food that belongs in the store.
    fn carries_for_bunker(&self) -> bool {
        false
    }
    /// The water in the containers they carry, in litres (crate::fluid):
    /// what they pour into their bunker's water.
    fn carried_litres(&self) -> f32 {
        0.0
    }
    /// The room left in the containers they carry, in litres: what they
    /// can still fill at a source.
    fn water_room(&self) -> f32 {
        0.0
    }
    /// The tier of the place standing at a point (topside-town "Tiers"),
    /// 1 where there is none: a higher tier's boxes draw people from
    /// farther, so they meet and fight over the scarce high tier places
    /// (topside todo Tier 5).
    fn tier_at(&self, _at: Vec3) -> u32 {
        1
    }
}

impl GameFacts for () {}

/// How many metres farther a box is worth walking for each tier its place
/// stands above tier 1 (topside todo Tier 5; Claude's).
pub const TIER_PULL: f32 = 60.0;

impl std::fmt::Debug for Perception<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Perception")
            .field("now", &self.now)
            .field("position", &self.position)
            .field("needs", &self.needs)
            .field("hostile", &self.hostile)
            .finish_non_exhaustive()
    }
}

/// The one thing the consumer must carry out this tick with its own
/// data, because the brain cannot touch the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    /// Eat or drink from the known thing `key`, for `need`.
    Eat {
        key: u64,
        need: Need,
    },
    Sleep,
    Wake,
    /// Look inside the known thing `key` and note what it held.
    Check {
        key: u64,
    },
    /// Eat or drink something they carry that answers `need`.
    EatCarried {
        need: Need,
    },
    /// At the known box `key`: take everything in it that they or their
    /// bunker need, as much as they can carry.
    Take {
        key: u64,
    },
    /// At their bunker's store `key`: put in the food they carry.
    Stock {
        key: u64,
    },
    /// At the known source `key` (crate::fluid): fill the containers they
    /// carry.
    Fill {
        key: u64,
    },
    /// At their bunker's store `key`: pour the water they carry into its
    /// water (crate::fluid).
    Pour {
        key: u64,
    },
    /// At `with`: trade for one thing that answers `need`, paying with
    /// what they can spare, if `with` takes it (crate::trade).
    Trade {
        with: ActorId,
        need: Need,
    },
}

/// One think of one person: what they perceive, their roll, and what
/// they will do this tick, written by the tasks.
pub struct Think<'a> {
    pub p: &'a Perception<'a>,
    pub roll: &'a mut Roll,
    pub actions: Vec<Action>,
    pub do_now: Option<Do>,
    // Route checks are valid for one immutable perception only.
    destination: std::cell::OnceCell<Option<Target>>,
}

impl<'a> Think<'a> {
    pub fn new(p: &'a Perception<'a>, roll: &'a mut Roll) -> Self {
        Self {
            p,
            roll,
            actions: Vec::new(),
            do_now: None,
            destination: std::cell::OnceCell::new(),
        }
    }

    fn destination(&self) -> Option<Target> {
        *self.destination.get_or_init(|| need_target(self.p))
    }

    /// A trip can use one provision from the pack without giving up its
    /// destination. The consumer still spends the item through a slot action.
    fn travel(&mut self, actions: Vec<Action>) {
        let supply = if self.p.asleep {
            Some(Do::Wake)
        } else {
            carried_need(self.p).map(|need| Do::EatCarried { need })
        };
        self.act(actions, supply);
    }

    /// What they do this tick.
    fn act(&mut self, actions: Vec<Action>, do_now: Option<Do>) {
        self.actions = actions;
        self.do_now = do_now;
    }
}

/// The brain's tree is a tree of `Think`s.
pub struct Brain;

impl Context for Brain {
    type Of<'a> = Think<'a>;
}

/// How far a person chases before breaking off back home.
pub const LEASH: f32 = 60.0;
/// A need below this sends a person to something it knows.
pub const NEED_LINE: f32 = 50.0;
/// A need at or above this is met: eating or drinking for it stops.
pub const FED: f32 = 90.0;
/// Rest at or above this is rested: sleep ends.
pub const RESTED: f32 = 95.0;
/// A need below this, with nothing known to answer it, sends a person
/// looking.
pub const LOOK_LINE: f32 = 30.0;
/// A need below this is critical: it outranks what they were asked to do
/// (an episode's errand), and once it is met they go back to it
/// (RimWorld's ThinkTree: critical needs above assigned jobs). Claude's
/// number (topside orchestrator, 2026-10-03), for the operator to change.
pub const NEED_CRITICAL: f32 = 15.0;
/// Within this of a target counts as there.
pub const REACH: f32 = 1.5;
/// Metres of walking that cost one point of satisfaction.
const METRES_PER_POINT: f32 = 4.0;
/// How far someone with no home runs from a threat, metres.
pub const FLEE_FAR: f32 = 20.0;
/// How long a threat out of sight still drives a fight, in ticks (5 s).
pub const THREAT_RECENT: u64 = 300;
/// How far a person heads out to look when nothing they know answers a
/// need: something worth stopping for stands within this of almost
/// anywhere (topside design.md "The world", Bethesda's rule).
pub const LOOK_FAR: f32 = 150.0;
/// How many spots are rolled looking for one a person can stand on.
const SPOT_TRIES: usize = 8;

/// The moment as the learning sees it, kept small so like moments match.
pub fn situation(p: &Perception) -> Situation {
    let need = |v: f32| Band::of(v, LOOK_LINE, NEED_LINE);
    let knows = |n: Need| p.memory.good_for(n, p.worth).next().is_some();
    Situation {
        hunger: need(p.needs.hunger),
        thirst: need(p.needs.thirst),
        rest: need(p.needs.rest),
        health: Band::of(p.health_fraction, 0.3, 0.7),
        has_home: p.home.is_some(),
        at_home: p.at_home,
        hostile_in_sight: p.hostile.is_some(),
        carries_food: p.carries_food || p.carries_drink,
        knows_food: knows(Need::Hunger) || knows(Need::Thirst),
        storm_coming: p.game.storm_coming(),
        bunker_short: !p.game.bunker_short().is_empty(),
    }
}

/// What they learned picks among the day's life (topside life.md
/// "Learning to stay alive"). Asked to be somewhere (an episode's errand,
/// held to talk, holding a place), what was asked outranks their own
/// errands after it in the tree (supplying, looking, wandering), whatever
/// they learned; what comes before it (danger, their own needs) still
/// weighs against it (topside orchestrator, 2026-10-03: Roxanne left the
/// talk to look in a box).
///
/// A critical need they can answer (`critical_need`) outranks what was
/// asked: then the choices are only those before it (eating what they
/// carry, going to a need, trading for it); met, the next choice offers
/// what was asked again, and they go back to it.
pub fn learned(t: &mut Think, offered: &[Choice]) -> usize {
    // A learned preference must not send someone back to the state
    // that just yielded to a reachable shelter or a critical supply trip.
    if t.p.game.cover_required()
        && let Some(index) = offered.iter().position(|c| *c == Choice::Hide)
    {
        return index;
    }
    if threat(t.p).is_none()
        && let Some((_, choice)) = urgent_supply_choice(t)
        && let Some(index) = offered.iter().position(|c| *c == choice)
    {
        return index;
    }
    // A scheduled rest must win over the same optional errands it
    // interrupts. Finish a snack or drink in hand before settling down.
    if scheduled_rest(t, &Target::None)
        && let Some(index) = offered
            .iter()
            .position(|c| matches!(c, Choice::EatCarried | Choice::GoToNeed))
    {
        return index;
    }
    let critical = critical_need(t, &Target::None);
    // Keep danger and all actual solutions, regardless of whether there
    // was a work assignment. A learned preference for wandering cannot
    // displace a drink, a reachable source, or an available trade.
    if critical
        && let Some(last) = offered.iter().rposition(|choice| {
            matches!(
                choice,
                Choice::EatCarried | Choice::GoToNeed | Choice::Trade
            )
        })
    {
        return t.p.memory.learned.pick(&situation(t.p), &offered[..=last]);
    }
    let up_to = match offered.iter().position(|c| *c == Choice::Asked) {
        Some(asked) if critical && asked > 0 => asked,
        Some(asked) => asked + 1,
        None => offered.len(),
    };
    t.p.memory.learned.pick(&situation(t.p), &offered[..up_to])
}

// The storm.

/// Only interrupt a trip for cover the person knows how to reach.
fn cover_target(p: &Perception) -> Option<Vec3> {
    p.home.filter(|_| p.game.needs_cover())
}

fn seek_cover(t: &mut Think, _: &Target) -> bool {
    cover_target(t.p).is_some()
}

pub fn enter_hide(t: &mut Think, _: &Target) -> Option<Target> {
    cover_target(t.p).map(Target::Point)
}

/// Home, then stay put.
pub fn hide(t: &mut Think, target: &Target) -> Status {
    let Target::Point(home) = *target else {
        return Status::Failed;
    };
    if t.p.at_home {
        // Under cover a tap or open box can answer a worse need.
        t.act(vec![], supply_at_hand(t.p));
    } else {
        // Interaction reach can still leave someone outside the roof.
        t.travel(walk_to(home));
    }
    Status::Running
}

/// A remembered source that can be used without taking a step. Check
/// range before looking up stock or tracing the approach through walls.
pub fn nearby_supply(
    memory: &Memory,
    here: Vec3,
    need: Need,
    worth: &dyn Fn(&Known, Need) -> f32,
    standable: &dyn Fn(Vec3) -> bool,
) -> Option<u64> {
    let mut best = None;
    let mut distance = REACH * REACH;
    for known in &memory.known {
        let d = here.distance_squared(known.position);
        if d > distance
            || !known.believed_to_hold()
            || worth(known, need) <= 0.0
            || !standable(known.position)
        {
            continue;
        }
        best = Some(known.key);
        distance = d;
    }
    best
}

fn supply_at_hand(p: &Perception) -> Option<Do> {
    if p.needs.hunger.min(p.needs.thirst) >= NEED_LINE {
        return None;
    }
    for need in supply_needs(&p.needs) {
        if carries(p, need) {
            return Some(Do::EatCarried { need });
        }
        if let Some(key) = nearby_supply(p.memory, p.position, need, p.worth, p.standable) {
            return Some(Do::Eat { key, need });
        }
    }
    // A familiar room may contain a box they have never opened. Learn
    // its contents through the normal check before deciding what to use.
    nearest_unchecked(p, REACH).map(|known| Do::Check { key: known.key })
}

pub fn storm_over(t: &mut Think, _: &Target) -> bool {
    cover_target(t.p).is_none()
}

// Fighting.

/// The threat they face: the nearest hostile in sight, or one
/// remembered in the last few seconds (topside life.md "Perception with
/// belief": belief, not truth, so the spot is where it was), and where
/// it is.
fn threat(p: &Perception) -> Option<(ActorId, Vec3)> {
    if let Some(seen) = p.hostile {
        return Some(seen);
    }
    let (who, at, when) = p.memory.last_threat?;
    (p.now.saturating_sub(when) <= THREAT_RECENT).then_some((who, at))
}

/// A threat in sight or just remembered: something to fight, flee, or
/// break off from. The fight began where they stood, or where it began
/// before.
pub fn enter_combat(t: &mut Think, about: &Target) -> Option<Target> {
    let (who, _) = threat(t.p)?;
    let began_at = match about {
        Target::Threat { began_at, .. } => *began_at,
        _ => t.p.position,
    };
    Some(Target::Threat { who, began_at })
}

/// Hurt past their flee line (courage moves it).
pub fn hurt(t: &mut Think, _: &Target) -> bool {
    t.p.health_fraction < t.p.personality.flee_line()
}

/// A threat, and hurt past the flee line.
pub fn enter_flee(t: &mut Think, about: &Target) -> Option<Target> {
    let threat = enter_combat(t, about)?;
    hurt(t, &threat).then_some(threat)
}

/// Run home; with no home, away from the threat (a person with no home
/// is never going home: that never ends). Safe again, it is over.
pub fn flee(t: &mut Think, _: &Target) -> Status {
    let p = t.p;
    let Some((_, from)) = threat(p) else {
        t.act(vec![], None);
        return Status::Succeeded;
    };
    let to = p.home.unwrap_or_else(|| {
        p.position + (p.position - from).with_y(0.0).normalize_or_zero() * FLEE_FAR
    });
    t.act(walk_toward(p.position, to), None);
    Status::Running
}

/// Chased farther than the leash from where the fight began.
pub fn past_leash(t: &mut Think, target: &Target) -> bool {
    matches!(target, Target::Threat { began_at, .. } if t.p.position.distance(*began_at) > LEASH)
}

/// A threat, and chased past the leash.
pub fn enter_break_off(t: &mut Think, about: &Target) -> Option<Target> {
    let threat = enter_combat(t, about)?;
    past_leash(t, &threat).then_some(threat)
}

/// Home, or with no home back to where the fight began.
pub fn break_off(t: &mut Think, target: &Target) -> Status {
    let p = t.p;
    let Target::Threat { began_at, .. } = *target else {
        return Status::Failed;
    };
    let there = match p.home {
        Some(_) => p.at_home,
        None => p.position.distance(began_at) <= REACH,
    };
    if there {
        t.act(vec![], None);
        return Status::Succeeded;
    }
    t.act(walk_toward(p.position, p.home.unwrap_or(began_at)), None);
    Status::Running
}

/// Face the threat, close on it (hunters), hit it in reach; a threat
/// only remembered, a hunter goes to where it was and a guard turns to
/// face it. Nothing in sight or remembered: the fight is over.
pub fn fight(t: &mut Think, _: &Target) -> Status {
    let p = t.p;
    let wake = p.asleep.then_some(Do::Wake);
    if let Some((_, at)) = p.hostile {
        let mut actions = turn_toward(p.position, at);
        if p.position.distance(at) <= reach_of(p) {
            actions.push(Action::Attack);
        } else if p.behaviour == Behaviour::Hunter {
            actions.extend(walk_toward(p.position, at));
        }
        t.act(actions, wake);
        return Status::Running;
    }
    let Some((_, at)) = threat(p) else {
        t.act(vec![], None);
        return Status::Succeeded;
    };
    let actions = if p.behaviour == Behaviour::Hunter {
        walk_toward(p.position, at)
    } else {
        turn_toward(p.position, at)
    };
    t.act(actions, wake);
    Status::Running
}

// The day's life.

/// The storm or a threat takes a person out of whatever they are doing.
pub fn danger(t: &mut Think, _: &Target) -> bool {
    cover_target(t.p).is_some() || threat(t.p).is_some()
}

/// Asked to be somewhere takes a person out of their own errands
/// (supplying, looking, wandering), which `learned` ranks below it.
pub fn asked_now(t: &mut Think, _: &Target) -> bool {
    t.p.asked.is_some()
}

/// Hungry or thirsty with the answer in their own bags: eat or drink it
/// where they stand, the way the player does.
pub fn enter_eat_carried(t: &mut Think, _: &Target) -> Option<Target> {
    carried_need(t.p).map(Target::Need)
}

/// Shops, travel and shelter all follow the survival system's need order.
pub fn supply_needs(needs: &SurvivalStats) -> impl Iterator<Item = Need> + use<> {
    needs
        .needs_worst_first()
        .into_iter()
        .filter_map(|(need, level)| {
            (matches!(need, Need::Hunger | Need::Thirst) && level < NEED_LINE).then_some(need)
        })
}

fn carries(p: &Perception, need: Need) -> bool {
    match need {
        Need::Hunger => p.carries_food,
        Need::Thirst => p.carries_drink,
        Need::Rest | Need::Safety => false,
    }
}

fn carried_need(p: &Perception) -> Option<Need> {
    supply_needs(&p.needs).find(|&need| carries(p, need))
}

pub fn eat_carried(t: &mut Think, target: &Target) -> Status {
    let Target::Need(need) = *target else {
        return Status::Failed;
    };
    t.act(vec![], Some(Do::EatCarried { need }));
    Status::Succeeded
}

/// The needs that press, worst first: the first that something known
/// answers picks the best known thing for it, what it gives minus the
/// walk, the walk costing a Lazy person more. A need nothing known answers
/// does not hide the next: worn out with nowhere to sleep, a person still
/// goes to the well they know.
/// Night sends people home to sleep and morning sends them out (topside
/// todo 11e4; RimWorld's pawns sleep on a schedule): at night someone with
/// a home, not a guard (guards hold their posts through the night) and
/// not asked to be somewhere, wants their rest as if spent, and sleeps on
/// until the night ends.
pub fn sleeps_tonight(p: &Perception) -> bool {
    p.night && p.home.is_some() && p.behaviour != Behaviour::Guard && p.asked.is_none()
}

/// Only interrupt optional work for a reachable sleeping spot. Use the
/// same cached destination as selection, including critical supply rules.
pub fn scheduled_rest(t: &mut Think, _: &Target) -> bool {
    sleeps_tonight(t.p)
        && threat(t.p).is_none()
        && !t.p.game.needs_cover()
        && matches!(
            t.destination(),
            Some(Target::Thing {
                need: Some(Need::Rest),
                ..
            })
        )
}

/// Every decision and interruption must agree on the priority of sleep.
/// Otherwise exhaustion repeatedly cancels a trip for critical water.
fn needs_now(p: &Perception) -> Vec<(Need, f32)> {
    let mut needs = p.needs.needs_worst_first().to_vec();
    if p.game.supplies_before_sleep() && p.needs.hunger.min(p.needs.thirst) < NEED_CRITICAL {
        needs.retain(|(need, _)| *need != Need::Rest);
        // Low safety after taking damage must not hide a critical drink
        // or meal. Active threats and cover have their own transitions.
        needs.sort_by_key(|(need, value)| {
            !(matches!(need, Need::Hunger | Need::Thirst) && *value < NEED_CRITICAL)
        });
    } else if sleeps_tonight(p) {
        for (need, value) in &mut needs {
            if *need == Need::Rest {
                *value = 0.0;
            }
        }
        needs.sort_by(|a, b| a.1.total_cmp(&b.1));
    }
    needs
}

/// Check routes only for choices that can improve on a reachable one.
/// Preserve the caller's tie rule and leave the observation intact.
fn best_reachable<'a, T>(
    p: &Perception,
    choices: impl Iterator<Item = (&'a Known, T, f32)>,
    prefer_last: bool,
) -> Option<(&'a Known, T)> {
    let mut best = None;
    let mut score = f32::NEG_INFINITY;
    for (known, value, rank) in choices {
        if (rank > score || (prefer_last && rank == score)) && (p.standable)(known.position) {
            best = Some((known, value));
            score = rank;
        }
    }
    best
}

fn need_target(p: &Perception) -> Option<Target> {
    let diligence = p.personality.get(crate::actor::Axis::Diligence);
    let walk_cost = 1.0 - 0.25 * diligence;
    needs_now(p)
        .into_iter()
        .take_while(|(_, value)| *value < NEED_LINE)
        .find_map(|(need, level)| {
            let urgent = level < NEED_CRITICAL && matches!(need, Need::Hunger | Need::Thirst);
            // A venue is another way to meet the same need. Don't walk
            // across town past a known, usable tap to get a drink.
            let service = p
                .game
                .service()
                .filter(|&(offered, at)| offered == need && (at == p.position || (p.standable)(at)))
                .map(|(_, at)| at);
            // Anyone who has a home sleeps at their OWN home instead of dogpiling
            // a single public Rest monument across town. If their memory has a
            // restable place near `home`, use its key; otherwise head directly to `home`.
            if need == Need::Rest
                && let Some(home) = p.home
                && (p.at_home || (p.standable)(home))
            {
                let home_key = p
                    .memory
                    .good_for(need, p.worth)
                    .filter(|(k, _)| k.position.distance(home) <= 12.0)
                    .map(|(k, _)| k.key)
                    .next()
                    .unwrap_or(0);
                return Some(Target::Thing {
                    key: home_key,
                    at: home,
                    need: Some(Need::Rest),
                });
            }
            if need == Need::Rest && p.game.requires_shelter() {
                return None;
            }
            let choices = p
                .memory
                .good_for(need, p.worth)
                .map(|(known, gives)| {
                    (
                        known,
                        (),
                        gives - known.position.distance(p.position) / METRES_PER_POINT * walk_cost,
                    )
                })
                // A long walk is still an option when the alternative is
                // starvation. Keep distance in the ranking and check the route.
                .filter(|(_, _, score)| urgent || *score > 0.0);
            let source = best_reachable(p, choices, true);
            if let Some(at) = service
                && source.is_none_or(|(known, _)| {
                    p.position.distance_squared(at) <= p.position.distance_squared(known.position)
                })
            {
                return Some(Target::Service {
                    at,
                    need,
                    before: p.needs.get(need),
                });
            }
            let (known, ()) = source?;
            Some(Target::Thing {
                key: known.key,
                at: known.position,
                need: Some(need),
            })
        })
}

pub fn enter_need(t: &mut Think, _: &Target) -> Option<Target> {
    t.destination()
}

/// Seeing to one need while another goes critical (below `NEED_CRITICAL`,
/// the one line that takes anyone off what they are doing, asked or not)
/// and below it: that one comes first (seen in the running game, topside
/// tests/thirst.rs: people slept at their camp until they died of thirst,
/// knowing the water). Hungrier than thirsty but not critical, they keep
/// drinking.
pub fn worse_need(t: &mut Think, target: &Target) -> bool {
    let serving = match *target {
        Target::Thing {
            need: Some(need), ..
        }
        | Target::Service { need, .. }
        | Target::Trader { need, .. } => need,
        _ => return false,
    };
    if t.p.game.supplies_before_sleep() && t.p.needs.hunger.min(t.p.needs.thirst) < NEED_CRITICAL {
        // Stay on a useful trip even if a more urgent supply is unavailable.
        // Use carried provisions immediately if they became available en route.
        return urgent_supply_choice(t)
            .is_some_and(|(need, choice)| need != serving || choice == Choice::EatCarried);
    }
    let needs = needs_now(t.p);
    let (worst, lowest) = needs[0];
    if worst == serving
        || lowest >= NEED_CRITICAL
        || needs
            .iter()
            .any(|&(n, value)| n == serving && value <= lowest)
    {
        return false;
    }
    // A dry town must not interrupt every step toward food, or vice
    // versa. Change supply trips only when the other need has an answer.
    if matches!(
        (serving, worst),
        (Need::Thirst, Need::Hunger) | (Need::Hunger, Need::Thirst)
    ) {
        let p = t.p;
        return (worst == Need::Thirst && p.carries_drink)
            || (worst == Need::Hunger && p.carries_food)
            || p.trader.is_some_and(|(_, _, need)| need == worst)
            || matches!(t.destination(),
                Some(Target::Thing { need: Some(need), .. } | Target::Service { need, .. }) if need == worst);
    }
    true
}

// Only interrupt an errand for an actual answer to the critical need.
// Check both supplies so an unavailable one cannot hide the other.
fn urgent_supply_choice(t: &Think) -> Option<(Need, Choice)> {
    let p = t.p;
    if !p.game.supplies_before_sleep() || p.needs.hunger.min(p.needs.thirst) >= NEED_CRITICAL {
        return None;
    }
    for need in supply_needs(&p.needs) {
        if p.needs.get(need) >= NEED_CRITICAL {
            break;
        }
        if carries(p, need) {
            return Some((need, Choice::EatCarried));
        }
        if matches!(t.destination(),
            Some(Target::Thing { need: Some(n), .. } | Target::Service { need: n, .. }) if n == need)
        {
            return Some((need, Choice::GoToNeed));
        }
        if p.trader.is_some_and(|(_, _, offered)| offered == need) {
            return Some((need, Choice::Trade));
        }
    }
    None
}

pub fn critical_supply(t: &mut Think, _: &Target) -> bool {
    urgent_supply_choice(t).is_some()
}

/// A need below `NEED_CRITICAL` that they can do something about (what
/// they carry, a thing they know, someone to trade with): it outranks what
/// they were asked to do (`learned`; the asked state's way back to the
/// root). One they can do nothing about leaves them where they were asked.
pub fn critical_need(t: &mut Think, target: &Target) -> bool {
    t.p.needs.worst_need().1 < NEED_CRITICAL
        && (enter_eat_carried(t, target).is_some()
            || t.destination().is_some()
            || enter_trade(t, target).is_some())
}

// Trade.

/// Near enough to someone to trade with them, in metres: talking distance
/// (topside's is 3), short of it.
pub const TRADE_REACH: f32 = 2.5;

/// A need under the need line and someone in sight carrying more than
/// they need of what answers it: to them, to trade (topside design.md
/// "Trading": people trade with each other when one has extra of what the
/// other needs; operator, 2026-10-02).
pub fn enter_trade(t: &mut Think, _: &Target) -> Option<Target> {
    let (who, at, need) = t.p.trader?;
    (t.p.needs.get(need) < NEED_LINE).then_some(Target::Trader { who, at, need })
}

/// The saved point is where the seller was first seen. A buyer can only
/// follow a current offer from that same person for that same need.
fn seller_position(t: &mut Think, target: &Target) -> Option<Vec3> {
    let Target::Trader { who, need, .. } = *target else {
        return None;
    };
    let Target::Trader {
        who: seen,
        at,
        need: offered,
    } = enter_trade(t, target)?
    else {
        return None;
    };
    (seen == who && offered == need).then_some(at)
}

/// At the one they trade with: the trade (`Do::Trade`), once; done.
pub fn trade_with(t: &mut Think, target: &Target) -> Status {
    let Target::Trader { who, need, .. } = *target else {
        return Status::Failed;
    };
    if seller_position(t, target).is_none() {
        t.act(vec![], None);
        return Status::Failed;
    }
    t.act(vec![], Some(Do::Trade { with: who, need }));
    Status::Succeeded
}

/// Walk to what the state is about, awake; there, it succeeds. Rest is
/// had at home, anywhere in it.
pub fn going(t: &mut Think, target: &Target) -> Status {
    let (at, need) = match *target {
        Target::Thing { key, at, need } => {
            // An outage or a lost key can invalidate a remembered source
            // before arrival. Keep the memory, but stop walking to it.
            if let Some(supply @ (Need::Hunger | Need::Thirst)) = need
                && !holds_for(t.p, key, supply)
            {
                t.act(vec![], None);
                return Status::Failed;
            }
            (at, need)
        }
        Target::Trader { need, .. } => {
            let Some(at) = seller_position(t, target) else {
                t.act(vec![], None);
                return Status::Failed;
            };
            (at, Some(need))
        }
        Target::Service { at, need, before } => {
            // Service can happen before reaching the centre of a venue.
            // Drop an invalidated stop immediately, even halfway there.
            if t.p.needs.get(need) > before {
                t.act(vec![], None);
                return Status::Succeeded;
            }
            let service = t.p.game.service();
            if service == Some((need, t.p.position)) {
                t.act(vec![], t.p.asleep.then_some(Do::Wake));
                return Status::Succeeded;
            }
            if service != Some((need, at)) {
                t.act(vec![], None);
                return Status::Failed;
            }
            // The point is a place to stand. Arm's reach can be outside
            // the venue or on the other side of a counter.
            t.travel(walk_to(at));
            return Status::Running;
        }
        Target::Standing(at) => {
            if t.p.position == at {
                t.act(vec![], None);
                return Status::Succeeded;
            }
            t.travel(walk_to(at));
            return Status::Running;
        }
        Target::Point(at) => (at, None),
        _ => return Status::Failed,
    };
    let p = t.p;
    if need == Some(Need::Rest) && p.game.requires_shelter() && p.home.is_some() && !p.at_home {
        t.travel(walk_to(at));
        return Status::Running;
    }
    // There as walking there counts it (`walk_toward`, in 3D: right above or
    // below is not there); to someone to trade with, near enough to talk
    // (their own body keeps others about that far).
    let arrived = match *target {
        Target::Trader { .. } => (at - p.position).length() <= TRADE_REACH,
        _ => walk_toward(p.position, at).is_empty() || (need == Some(Need::Rest) && p.at_home),
    };
    if arrived {
        t.act(vec![], None);
        return Status::Succeeded;
    }
    t.travel(walk_toward(p.position, at));
    Status::Running
}

/// A trip started with a positive offer. Recheck it before each use.
/// Sources have no item list, but a tap can still have run dry.
fn holds_for(p: &Perception, key: u64, need: Need) -> bool {
    p.memory
        .known
        .iter()
        .any(|k| k.key == key && k.believed_to_hold() && (p.worth)(k, need) > 0.0)
}

/// At the thing, for the need that sent them, until that need is met
/// (everything is for a need): eat or drink until fed or it holds nothing
/// for it, sleep until rested, a place for safety is one look.
pub fn use_it(t: &mut Think, target: &Target) -> Status {
    if let Target::Service { need, before, .. } = *target {
        let p = t.p;
        t.act(vec![], p.asleep.then_some(Do::Wake));
        return if p.needs.get(need) > before {
            Status::Succeeded
        } else if p.game.service() != Some((need, p.position)) {
            Status::Failed
        } else {
            Status::Running
        };
    }
    let Target::Thing {
        key,
        need: Some(need),
        ..
    } = *target
    else {
        return Status::Failed;
    };
    let p = t.p;
    match need {
        Need::Hunger | Need::Thirst => {
            let now = if need == Need::Hunger {
                p.needs.hunger
            } else {
                p.needs.thirst
            };
            if now >= FED || !holds_for(p, key, need) {
                t.act(vec![], None);
                return if now >= FED {
                    Status::Succeeded
                } else {
                    Status::Failed
                };
            }
            t.act(vec![], Some(Do::Eat { key, need }));
            Status::Running
        }
        Need::Rest => {
            if p.game.requires_shelter() && p.home.is_some() && !p.at_home {
                t.act(vec![], p.asleep.then_some(Do::Wake));
                return Status::Failed;
            }
            if p.needs.rest >= RESTED && !sleeps_tonight(p) {
                t.act(vec![], Some(Do::Wake));
                return Status::Succeeded;
            }
            t.act(vec![], (!p.asleep).then_some(Do::Sleep));
            Status::Running
        }
        Need::Safety => {
            t.act(vec![], None);
            Status::Succeeded
        }
    }
}

/// Look inside the thing once.
pub fn check(t: &mut Think, target: &Target) -> Status {
    let Target::Thing { key, .. } = *target else {
        return Status::Failed;
    };
    t.act(vec![], Some(Do::Check { key }));
    Status::Succeeded
}

/// Take what they and their bunker need, as much as they can carry:
/// until the bags are full or nothing in the box answers the need. Water
/// is filled at a source (crate::fluid) until their containers are full
/// or it gives no more.
pub fn take(t: &mut Think, target: &Target) -> Status {
    let Target::Thing {
        key,
        need: Some(need),
        ..
    } = *target
    else {
        return Status::Failed;
    };
    let p = t.p;
    let (full, act) = match need {
        Need::Thirst => (p.game.water_room() <= 0.0, Do::Fill { key }),
        _ => (p.bags_full, Do::Take { key }),
    };
    if full || !p.game.bunker_short().contains(&need) || !holds_for(p, key, need) {
        t.act(vec![], None);
        return Status::Succeeded;
    }
    t.act(vec![], Some(act));
    Status::Running
}

/// Put what they carried home into the store, until nothing is carried:
/// the water poured into its water first, then the food put in.
pub fn stock(t: &mut Think, target: &Target) -> Status {
    let Target::Thing { key, .. } = *target else {
        return Status::Failed;
    };
    if t.p.game.store().is_none_or(|(store, _)| store != key) {
        t.act(vec![], None);
        return Status::Failed;
    }
    let act = if t.p.game.carried_litres() > 0.0 {
        Do::Pour { key }
    } else if t.p.game.carries_for_bunker() {
        Do::Stock { key }
    } else {
        t.act(vec![], None);
        return Status::Succeeded;
    };
    t.act(vec![], Some(act));
    Status::Running
}

// The bunker's needs (topside design.md "Taking loot").

/// Their bunker's store, if they have one.
pub fn enter_supply(t: &mut Think, _: &Target) -> Option<Target> {
    t.p.game.store().map(|_| Target::None)
}

/// The best known place for any need the bunker is short of: for water, a
/// source where they fill the containers they carry (crate::fluid), while
/// those have room; for food, a box seen holding something, since only
/// what is inside can be carried home.
fn supply_best(p: &Perception) -> Option<Target> {
    let (store, _) = p.game.store()?;
    let choices = p
        .game
        .bunker_short()
        .iter()
        .filter(|&&need| {
            if need == Need::Thirst {
                p.game.water_room() > 0.0
            } else {
                !p.bags_full
            }
        })
        .flat_map(|&need| {
            p.memory
                .good_for(need, p.worth)
                .filter(move |(k, _)| {
                    k.key != store && (k.held.is_some() != (need == Need::Thirst))
                })
                .map(move |(k, gives)| {
                    (
                        k,
                        need,
                        gives - k.position.distance(p.position) / METRES_PER_POINT,
                    )
                })
        });
    best_reachable(p, choices, true).map(|(k, need)| Target::Thing {
        key: k.key,
        at: k.position,
        need: Some(need),
    })
}

/// The nearest known box not yet looked inside, other than their store, a
/// box in a higher tier place counting as `TIER_PULL` metres nearer for
/// each tier above the first (topside todo Tier 5).
fn unopened<'a>(p: &Perception<'a>) -> Option<&'a Known> {
    let store = p.game.store().map(|(key, _)| key);
    let far = |k: &Known| {
        k.position.distance(p.position)
            - p.game.tier_at(k.position).saturating_sub(1) as f32 * TIER_PULL
    };
    let choices = p
        .memory
        .known
        .iter()
        .filter(|k| k.checked_at.is_none() && Some(k.key) != store)
        .map(|k| (k, (), -far(k)));
    best_reachable(p, choices, false).map(|(k, ())| k)
}

/// Carrying food or water home: when the bunker is no longer short, the
/// bags (or, for water, the containers) are full, or there is nowhere
/// left to look.
pub fn enter_haul(t: &mut Think, _: &Target) -> Option<Target> {
    let p = t.p;
    let (store, at) = p.game.store()?;
    let short = !p.game.bunker_short().is_empty();
    let nowhere_to_look = supply_best(p).is_none() && unopened(p).is_none();
    let food = p.game.carries_for_bunker() && (!short || p.bags_full || nowhere_to_look);
    let water = p.game.carried_litres() > 0.0
        && (!p.game.bunker_short().contains(&Need::Thirst)
            || p.game.water_room() <= 0.0
            || nowhere_to_look);
    (food || water).then_some(Target::Thing {
        key: store,
        at,
        need: None,
    })
}

/// While the bunker is short: to the best box they know holds what it
/// needs.
pub fn enter_fetch(t: &mut Think, _: &Target) -> Option<Target> {
    supply_best(t.p)
}

/// Short with no box known to hold it: look inside one not yet opened.
pub fn enter_look_in(t: &mut Think, _: &Target) -> Option<Target> {
    let p = t.p;
    if p.bags_full || p.game.bunker_short().is_empty() {
        return None;
    }
    unopened(p).map(|k| Target::Thing {
        key: k.key,
        at: k.position,
        need: None,
    })
}

/// Short with nothing known and nothing to open: head out to find out.
pub fn enter_head_out_short(t: &mut Think, _: &Target) -> Option<Target> {
    if t.p.bags_full || t.p.game.bunker_short().is_empty() {
        return None;
    }
    head_out_spot(t)
}

// Looking.

/// A need pressing hard with nothing known to answer it.
pub fn enter_look(t: &mut Think, _: &Target) -> Option<Target> {
    (t.p.needs.worst_need().1 < LOOK_LINE).then_some(Target::None)
}

fn nearest_unchecked<'a>(p: &Perception<'a>, reach: f32) -> Option<&'a Known> {
    let choices = p
        .memory
        .known
        .iter()
        .filter(|k| k.checked_at.is_none())
        .filter_map(|k| {
            let d = k.position.distance_squared(p.position);
            (d <= reach * reach).then_some((k, (), -d))
        });
    best_reachable(p, choices, false).map(|(known, ())| known)
}

/// The nearest known thing never checked.
pub fn enter_unchecked(t: &mut Think, _: &Target) -> Option<Target> {
    nearest_unchecked(t.p, f32::INFINITY).map(|k| Target::Thing {
        key: k.key,
        at: k.position,
        need: None,
    })
}

/// Food and water are out there to be found; rest and safety are not
/// found by walking off.
pub fn enter_head_out_need(t: &mut Think, _: &Target) -> Option<Target> {
    if t.p.needs.hunger.min(t.p.needs.thirst) >= LOOK_LINE {
        return None;
    }
    head_out_spot(t)
}

/// `LOOK_FAR` from home (or from here, with no home) a rolled way, a spot
/// someone can stand on. Falls back to shorter exploration hops from here
/// if every long-range candidate lands off the reachable navigation mesh.
/// What is seen on the way goes into memory, and the rules that use memory
/// take over.
fn head_out_spot(t: &mut Think) -> Option<Target> {
    let centre = t.p.home.unwrap_or(t.p.position);
    standable_spot(t.p, t.roll, |roll| {
        let angle = roll.measure(0.0, std::f32::consts::TAU);
        centre + Vec3::new(angle.cos() * LOOK_FAR, 0.0, angle.sin() * LOOK_FAR)
    })
    .or_else(|| {
        [60.0f32, 30.0f32].into_iter().find_map(|radius| {
            standable_spot(t.p, t.roll, |roll| {
                let angle = roll.measure(0.0, std::f32::consts::TAU);
                t.p.position + Vec3::new(angle.cos() * radius, 0.0, angle.sin() * radius)
            })
        })
    })
    .map(Target::Point)
}

/// Out looking, something known now answers: choose again.
pub fn knows_better(t: &mut Think, _: &Target) -> bool {
    let p = t.p;
    t.destination().is_some()
        || carried_need(p).is_some()
        || enter_trade(t, &Target::None).is_some()
        || supply_best(p).is_some()
        || (!p.game.bunker_short().is_empty() && unopened(p).is_some())
        || (p.needs.hunger.min(p.needs.thirst) < LOOK_LINE
            && nearest_unchecked(p, f32::INFINITY).is_some())
}

// Wandering.

/// Nothing presses: most thinks they stand; one in ten they stroll to a
/// spot that is random, reachable, and unknown (topside life.md "Wander"):
/// one of the spots they can reach without a search, within the home
/// radius, off their map when any such spot is.
pub fn enter_wander(t: &mut Think, _: &Target) -> Option<Target> {
    // Active daytime town life: stroll, visit neighbors/shops, and patrol
    // ~88% of idle thinks (brief 12% natural pauses instead of standing frozen).
    let chance = if t.p.night { 120 } else { 880 };
    if !t.roll.chance(chance) {
        return Some(Target::None);
    }
    let centre = t.p.home.unwrap_or(t.p.position);
    let radius = t.p.behaviour.home_radius();
    let spots: Vec<Vec3> = (t.p.reachable)()
        .into_iter()
        .filter(|s| s.distance(centre) <= radius && s.distance(t.p.position) > REACH)
        .collect();
    let unknown: Vec<Vec3> = spots
        .iter()
        .copied()
        .filter(|s| (t.p.unknown)(*s))
        .collect();
    let pool = if unknown.is_empty() { spots } else { unknown };
    if pool.is_empty() {
        return Some(Target::None);
    }
    Some(Target::Point(*t.roll.pick(&pool)))
}

// Asked.

/// Asked to go somewhere: there.
pub fn enter_asked(t: &mut Think, _: &Target) -> Option<Target> {
    t.p.asked.map(|at| {
        if t.p.game.standing_order() {
            Target::Standing(at)
        } else {
            Target::Point(at)
        }
    })
}

/// Where they were asked to be: wait there, as long as they are asked.
pub fn wait(t: &mut Think, target: &Target) -> Status {
    if let Target::Standing(at) = *target
        && at != t.p.position
    {
        return going(t, target);
    }
    t.act(vec![], None);
    Status::Running
}

/// No longer asked to be where they are headed: choose again.
pub fn not_asked(t: &mut Think, target: &Target) -> bool {
    match (t.p.asked, target) {
        (Some(asked), Target::Standing(at)) => !t.p.game.standing_order() || asked != *at,
        (Some(asked), Target::Point(at)) => {
            t.p.game.standing_order() || asked.distance(*at) > REACH
        }
        _ => true,
    }
}

/// Leading someone somewhere (topside life.md "Going with someone"; the
/// escort in Skyrim's AI packages): the leader waits for them once they
/// fall further behind than this, in metres (operator, 2026-10-02)...
pub const LEAD_WAIT: f32 = 8.0;
/// ...and goes on once they are this near again.
pub const LEAD_NEAR: f32 = 5.0;
/// A lead is done once both are this near the spot, in metres (operator,
/// 2026-10-02); the leader there, the one led comes to the spot itself, not
/// to the leader.
pub const LEAD_DONE: f32 = 2.0;

/// Whether a leader at `leader` has brought the one they lead at
/// `follower` to `to`.
pub fn led_there(leader: Vec3, follower: Vec3, to: Vec3) -> bool {
    leader.distance(to) <= LEAD_DONE && follower.distance(to) <= LEAD_DONE
}

/// Following someone (World of Warcraft's auto-follow): the follower
/// closes in while further off than this, in metres, and stands once this
/// near.
pub const FOLLOW_NEAR: f32 = 2.5;

/// Whether a follower at `follower` walks on after the one they follow at
/// `leader`.
pub fn follows(follower: Vec3, leader: Vec3) -> bool {
    follower.distance(leader) > FOLLOW_NEAR
}

/// Whether a leader at `leader` waits for the one they lead at
/// `follower`, `waiting` already or not.
pub fn waits_for(leader: Vec3, follower: Vec3, waiting: bool) -> bool {
    let apart = leader.distance(follower);
    if waiting {
        apart > LEAD_NEAR
    } else {
        apart > LEAD_WAIT
    }
}

/// Stand this think, or stroll to the spot.
pub fn wander(t: &mut Think, target: &Target) -> Status {
    match target {
        Target::Point(_) => going(t, target),
        _ => {
            // Standing is the selected activity for this reaction interval.
            // Keep it visible to memory until the next decision.
            t.act(vec![], None);
            Status::Running
        }
    }
}

/// A need or their bunker presses: a stroll gives way to it.
pub fn pressing(t: &mut Think, _: &Target) -> bool {
    let p = t.p;
    p.needs.worst_need().1 < NEED_LINE
        || (p.game.store().is_some()
            && (!p.game.bunker_short().is_empty()
                || p.game.carries_for_bunker()
                || p.game.carried_litres() > 0.0))
}

// Reaction.

/// How quickly a person reacts, by what they are doing (topside life.md
/// "How often a person thinks"), in seconds.
/// NPC Cognition 1: Calm baseline humans think fluidly every ~3.5s (never
/// frantic 1s jitter), snap to 0.6s when alert (threats/crimes/storms),
/// 0.25s in active combat, and 12s while asleep.
pub const COMBAT_REACTION: f32 = 0.25;
pub const ALERT_REACTION: f32 = 0.60;
pub const AWAKE_REACTION: f32 = 3.5;
pub const ASLEEP_REACTION: f32 = 12.0;
/// The most tiredness slows a person: half as slow again with no rest.
pub const TIRED_SLOWEST: f32 = 1.5;

/// Ticks (at `ticks_per_sec`) until this person next decides, scaling by
/// biological alertness (`asleep`/`fighting`/`alert`/`calm`) AND cybernetic or
/// robotic reflex multiplier (`1.0` baseline human, `2.0..=5.0` upgraded robots
/// or cybernetically enhanced actors).
pub fn reaction_ticks_scaled(
    asleep: bool,
    fighting: bool,
    alert: bool,
    rest: f32,
    personality: &Personality,
    reflex_mult: f32,
    ticks_per_sec: f32,
) -> u64 {
    let base = if asleep {
        ASLEEP_REACTION
    } else if fighting {
        COMBAT_REACTION
    } else if alert {
        ALERT_REACTION
    } else {
        AWAKE_REACTION
    };
    let tired = 1.0 + (TIRED_SLOWEST - 1.0) * (1.0 - rest / crate::survival::FULL).clamp(0.0, 1.0);
    let quickness = personality.swing_delay(1.0);
    let mult = reflex_mult.clamp(0.5, 5.0);
    ((base * tired * quickness / mult * ticks_per_sec).round() as u64).max(1)
}

/// Ticks (at `ticks_per_sec`) until this person next decides (baseline human `reflex_mult = 1.0`).
pub fn reaction_ticks(
    asleep: bool,
    fighting: bool,
    rest: f32,
    personality: &Personality,
    ticks_per_sec: f32,
) -> u64 {
    reaction_ticks_scaled(
        asleep,
        fighting,
        false,
        rest,
        personality,
        1.0,
        ticks_per_sec,
    )
}

// Steering.

/// The first rolled spot a person can stand on, within `SPOT_TRIES`.
fn standable_spot(
    p: &Perception,
    roll: &mut Roll,
    mut spot: impl FnMut(&mut Roll) -> Vec3,
) -> Option<Vec3> {
    (0..SPOT_TRIES)
        .map(|_| spot(roll))
        .find(|to| (p.standable)(*to))
}

/// How near a person comes to hit, before their personality's range.
pub const MELEE_REACH: f32 = 1.8;

fn reach_of(p: &Perception) -> f32 {
    MELEE_REACH * p.personality.range_mult()
}

/// Face a point from `from`: aim at it on the ground (topside combat.md: a
/// person faces what they aim at, seen from above).
pub fn turn_toward(from: Vec3, to: Vec3) -> Vec<Action> {
    if (to - from).with_y(0.0).length() < 1e-4 {
        return vec![];
    }
    vec![Action::Aim { x: to.x, y: to.z }]
}

/// Go to a point from `from` by the way there, unless already there: in
/// reach of it, its height included (topside: everything is 3D; the
/// consumer's navigation mesh finds and walks the way).
pub fn walk_toward(from: Vec3, to: Vec3) -> Vec<Action> {
    if (to - from).length() <= REACH {
        return vec![];
    }
    walk_to(to)
}

fn walk_to(to: Vec3) -> Vec<Action> {
    vec![Action::Go {
        x: to.x,
        y: to.y,
        z: to.z,
    }]
}

// The states every game shares. A game's tree is these, pushed in the
// order it wants, plus its own (topside: the storm and the bunker); each
// pushes its states at the end of the tree's list and leaves the root's
// choices to the game.

/// A state of the brain's tree, entered by `enter`, doing `task`.
pub fn state(
    name: &'static str,
    parent: Option<StateId>,
    enter: Option<Enter<Brain>>,
    task: Option<Task<Brain>>,
) -> StateDef<Brain> {
    StateDef {
        name,
        parent,
        choice: None,
        enter,
        select: Select::InOrder,
        task,
        transitions: Vec::new(),
    }
}

/// Perception changes interrupt the previous decision before it acts.
pub fn when(holds: Holds<Brain>, to: StateId) -> Transition<Brain> {
    Transition {
        when: When::<Brain>::Interrupt(holds),
        to,
    }
}

/// Go on to `to` when the task succeeds.
pub fn then(to: StateId) -> Transition<Brain> {
    Transition {
        when: When::Succeeded,
        to,
    }
}

/// A choice at the root: what it means to the learning.
pub fn choice(mut state: StateDef<Brain>, choice: Choice) -> StateDef<Brain> {
    state.choice = Some(choice);
    state
}

/// The root: it picks by what the person learned (`learned`).
pub fn root() -> StateDef<Brain> {
    let mut root = state("root", None, None, None);
    root.select = Select::<Brain>::Learned(learned);
    root
}

/// An errand: a parent entered by `enter`, going there, then `doing`;
/// returns the parent's id.
pub fn errand(
    states: &mut Vec<StateDef<Brain>>,
    name: &'static str,
    parent: StateId,
    enter: Enter<Brain>,
    doing_name: &'static str,
    doing: Task<Brain>,
) -> StateId {
    let at = states.len();
    states.push(state(name, Some(parent), Some(enter), None));
    let mut going = state("going", Some(at), None, Some(going));
    going.transitions.push(then(at + 2));
    states.push(going);
    states.push(state(doing_name, Some(at), None, Some(doing)));
    at
}

/// Flee, break off, fight: a threat in sight or just remembered.
pub fn fighting_states(s: &mut Vec<StateDef<Brain>>) {
    let first = s.len();
    s.push(choice(
        state("flee", Some(ROOT), Some(enter_flee), Some(flee)),
        Choice::Flee,
    ));
    s.push(choice(
        state(
            "break off",
            Some(ROOT),
            Some(enter_break_off),
            Some(break_off),
        ),
        Choice::BreakOff,
    ));
    let mut fight = choice(
        state("fight", Some(ROOT), Some(enter_combat), Some(fight)),
        Choice::Fight,
    );
    fight.transitions.push(when(hurt, ROOT));
    fight.transitions.push(when(past_leash, ROOT));
    s.push(fight);
    // A warning can arrive mid-chase, or a refuge can become reachable
    // later. Reconsider the normal choices on that same decision. Using
    // danger here would restart these states on every sighting.
    for active in &mut s[first..] {
        active.transitions.push(when(seek_cover, ROOT));
    }
}

/// Eat or drink what they carry.
pub fn eat_carried_state(s: &mut Vec<StateDef<Brain>>) {
    s.push(choice(
        state(
            "eat what they carry",
            Some(ROOT),
            Some(enter_eat_carried),
            Some(eat_carried),
        ),
        Choice::EatCarried,
    ));
}

// Incidental service can satisfy a need before reaching a source or
// seller. Only stop the approach. Once at a source, use_it owns satiety.
// Bunker hauling uses a separate errand and must continue even when fed.
fn supplied_on_way(t: &mut Think, target: &Target) -> bool {
    let need = match *target {
        Target::Thing {
            need: Some(need), ..
        }
        | Target::Trader { need, .. } => need,
        _ => return false,
    };
    matches!(need, Need::Hunger | Need::Thirst) && t.p.needs.get(need) >= NEED_LINE
}

/// Go to a known thing that answers a need, then use it.
pub fn need_states(s: &mut Vec<StateDef<Brain>>) {
    let need = errand(s, "go to a need", ROOT, enter_need, "using it", use_it);
    s[need].choice = Some(Choice::GoToNeed);
    s[need + 1].transitions.push(when(supplied_on_way, ROOT));
    s[need].transitions.push(when(danger, ROOT));
    s[need].transitions.push(when(worse_need, ROOT));
}

/// Trade for a need with someone carrying extra of it.
pub fn trade_states(s: &mut Vec<StateDef<Brain>>) {
    let trade = errand(
        s,
        "trade for a need",
        ROOT,
        enter_trade,
        "trading",
        trade_with,
    );
    s[trade].choice = Some(Choice::Trade);
    s[trade + 1].transitions.push(when(supplied_on_way, ROOT));
    s[trade].transitions.push(when(danger, ROOT));
    s[trade].transitions.push(when(worse_need, ROOT));
}

/// Do what they were asked: go there and wait. A critical need they can
/// answer takes them off it (`NEED_CRITICAL`); met, they choose what was
/// asked again.
pub fn asked_states(s: &mut Vec<StateDef<Brain>>) {
    let asked = errand(s, "do what was asked", ROOT, enter_asked, "waiting", wait);
    s[asked].choice = Some(Choice::Asked);
    s[asked].transitions.push(when(danger, ROOT));
    s[asked].transitions.push(when(worse_need, ROOT));
    s[asked].transitions.push(when(critical_need, ROOT));
    s[asked].transitions.push(when(not_asked, ROOT));
}

/// A need pressing hard with nothing known to answer it: look at the
/// nearest unchecked thing, else head out.
pub fn look_states(s: &mut Vec<StateDef<Brain>>) {
    let look = s.len();
    let mut parent = choice(
        state("look", Some(ROOT), Some(enter_look), None),
        Choice::Look,
    );
    parent.transitions.push(when(danger, ROOT));
    parent.transitions.push(when(asked_now, ROOT));
    parent.transitions.push(when(critical_supply, ROOT));
    parent.transitions.push(when(scheduled_rest, ROOT));
    s.push(parent);
    errand(s, "look at", look, enter_unchecked, "checking", check);
    let mut head_out = state(
        "head out",
        Some(look),
        Some(enter_head_out_need),
        Some(going),
    );
    head_out.transitions.push(when(knows_better, ROOT));
    s.push(head_out);
}

/// Nothing presses: stand, or stroll.
pub fn wander_state(s: &mut Vec<StateDef<Brain>>) {
    let mut wander = choice(
        state("wander", Some(ROOT), Some(enter_wander), Some(wander)),
        Choice::Wander,
    );
    wander
        .transitions
        .push(when(|_, target| matches!(target, Target::None), ROOT));
    wander.transitions.push(when(danger, ROOT));
    wander.transitions.push(when(pressing, ROOT));
    wander.transitions.push(when(scheduled_rest, ROOT));
    wander.transitions.push(when(asked_now, ROOT));
    s.push(wander);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actor::Axis;

    /// A game with a bunker and water carried, for the tests.
    #[derive(Default)]
    struct Bunker {
        store: Option<(u64, Vec3)>,
        short: Vec<Need>,
        carried_litres: f32,
        water_room: f32,
    }

    impl GameFacts for Bunker {
        fn store(&self) -> Option<(u64, Vec3)> {
            self.store
        }
        fn bunker_short(&self) -> &[Need] {
            &self.short
        }
        fn carried_litres(&self) -> f32 {
            self.carried_litres
        }
        fn water_room(&self) -> f32 {
            self.water_room
        }
    }

    fn perception<'a>(memory: &'a Memory, personality: &'a Personality) -> Perception<'a> {
        Perception {
            now: 100,
            position: Vec3::ZERO,
            yaw: 0.0,
            health_fraction: 1.0,
            needs: SurvivalStats::default(),
            home: Some(Vec3::ZERO),
            behaviour: Behaviour::Hunter,
            at_home: true,
            asleep: false,
            hostile: None,
            game: &(),
            night: false,
            carries_food: false,
            carries_drink: false,
            bags_full: false,
            memory,
            personality,
            worth: &|_, _| 0.0,
            standable: &|_| true,
            reachable: &Vec::new,
            unknown: &|_| true,
            asked: None,
            trader: None,
        }
    }

    /// Night sends people home to sleep, rested or not, and they sleep on
    /// until morning; a guard holds its post, and someone asked to be
    /// somewhere stays asked.
    #[test]
    fn night_sends_people_home_to_sleep_and_guards_hold_their_posts() {
        let mut memory = Memory::default();
        memory.see(1, "home", Vec3::ZERO, 1);
        let personality = Personality::default();
        let worth = |k: &crate::memory::Known, n: Need| {
            if k.kind == "home" && n == Need::Rest {
                100.0
            } else {
                0.0
            }
        };
        let mut p = perception(&memory, &personality);
        p.worth = &worth;
        p.night = true;
        assert!(sleeps_tonight(&p));
        assert!(
            matches!(
                need_target(&p),
                Some(Target::Thing {
                    key: 1,
                    need: Some(Need::Rest),
                    ..
                })
            ),
            "rested, still home to sleep"
        );
        p.behaviour = Behaviour::Guard;
        assert!(!sleeps_tonight(&p), "a guard holds its post");
        p.behaviour = Behaviour::Hunter;
        p.asked = Some(Vec3::ONE);
        assert!(!sleeps_tonight(&p), "asked somewhere");
        p.asked = None;
        p.night = false;
        assert!(
            need_target(&p).is_none(),
            "morning: rested, nothing sends them home"
        );
    }

    #[test]
    fn short_of_a_need_with_a_trader_in_sight_they_go_and_trade() {
        let memory = Memory::default();
        let personality = Personality::default();
        let mut p = perception(&memory, &personality);
        let trader = (ActorId(7), Vec3::new(4.0, 0.0, 0.0), Need::Thirst);
        p.trader = Some(trader);
        let mut roll = Roll::new(1);
        let mut t = Think::new(&p, &mut roll);
        assert_eq!(
            enter_trade(&mut t, &Target::None),
            None,
            "not thirsty enough: no trade"
        );
        p.needs.thirst = NEED_LINE - 1.0;
        let mut t = Think::new(&p, &mut roll);
        let target = enter_trade(&mut t, &Target::None).expect("thirsty, a trader in sight");
        assert_eq!(
            target,
            Target::Trader {
                who: ActorId(7),
                at: trader.1,
                need: Need::Thirst
            }
        );
        assert_eq!(
            going(&mut t, &target),
            Status::Running,
            "4 m off: walking there"
        );
        assert_eq!(trade_with(&mut t, &target), Status::Succeeded);
        assert_eq!(
            t.do_now,
            Some(Do::Trade {
                with: ActorId(7),
                need: Need::Thirst
            })
        );
    }

    /// Asked to be somewhere: they head there; asked somewhere else, or no
    /// longer asked, they choose again.
    #[test]
    fn asked_to_a_place_they_go_there_until_no_longer_asked() {
        let memory = Memory::default();
        let personality = Personality::default();
        let mut p = perception(&memory, &personality);
        let tap = Vec3::new(40.0, 0.0, 10.0);
        let mut roll = Roll::new(1);
        assert_eq!(
            enter_asked(&mut Think::new(&p, &mut roll), &Target::None),
            None,
            "not asked"
        );
        p.asked = Some(tap);
        let target = enter_asked(&mut Think::new(&p, &mut roll), &Target::None).expect("asked");
        assert_eq!(target, Target::Point(tap));
        let mut t = Think::new(&p, &mut roll);
        assert_eq!(going(&mut t, &target), Status::Running);
        assert!(
            t.actions.contains(&Action::Go {
                x: 40.0,
                y: 0.0,
                z: 10.0
            }),
            "going there: {:?}",
            t.actions
        );
        assert!(!not_asked(&mut Think::new(&p, &mut roll), &target));
        p.asked = Some(Vec3::new(-40.0, 0.0, 0.0));
        assert!(
            not_asked(&mut Think::new(&p, &mut roll), &target),
            "asked elsewhere"
        );
        p.asked = None;
        assert!(
            not_asked(&mut Think::new(&p, &mut roll), &target),
            "no longer asked"
        );
    }

    /// A need below NEED_CRITICAL that they can answer outranks being asked
    /// (topside: Mara waited at the tap and did not drink at thirst 0); one
    /// they can do nothing about, or one not yet critical, does not.
    #[test]
    fn a_critical_need_they_can_answer_outranks_being_asked() {
        let memory = Memory::default();
        let personality = Personality::default();
        let mut p = perception(&memory, &personality);
        let mut roll = Roll::new(1);
        p.asked = Some(Vec3::new(40.0, 0.0, 10.0));
        p.needs.thirst = NEED_CRITICAL - 10.0;
        p.carries_drink = true;
        assert!(
            critical_need(&mut Think::new(&p, &mut roll), &Target::None),
            "thirst {} carrying drink",
            p.needs.thirst
        );
        // Offered eating what they carry and what was asked: what was asked
        // is not offered while the need is critical.
        let offered = [Choice::EatCarried, Choice::Asked];
        assert_eq!(
            learned(&mut Think::new(&p, &mut roll), &offered),
            0,
            "critical: the need first"
        );
        p.carries_drink = false;
        assert!(
            !critical_need(&mut Think::new(&p, &mut roll), &Target::None),
            "nothing to answer it with: they stay asked"
        );
        p.carries_drink = true;
        p.needs.thirst = NEED_CRITICAL + 10.0;
        assert!(
            !critical_need(&mut Think::new(&p, &mut roll), &Target::None),
            "not critical yet"
        );
    }

    #[test]
    fn critical_thirst_without_an_assignment_beats_a_learned_stroll() {
        let mut memory = Memory::default();
        let personality = Personality::default();
        let context = |memory| {
            let mut p = perception(memory, &personality);
            p.needs.thirst = 2.0;
            p.carries_drink = true;
            situation(&p)
        };
        let situation = context(&memory);
        memory.learned.score(0, 1.0);
        memory.learned.chose(situation, Choice::Wander);
        memory.learned.score(60, 10000.0);
        let choices = [Choice::EatCarried, Choice::Wander];
        assert_eq!(memory.learned.pick(&situation, &choices), 1);
        let mut p = perception(&memory, &personality);
        p.needs.thirst = 2.0;
        p.carries_drink = true;
        let mut roll = Roll::new(1);
        assert_eq!(learned(&mut Think::new(&p, &mut roll), &choices), 0);
    }

    /// A stroll and a trip out only pick a spot someone can stand on;
    /// with none standable, the person stays.
    #[test]
    fn going_somewhere_right_above_is_not_being_there() {
        let memory = Memory::default();
        let personality = Personality::default();
        let mut p = perception(&memory, &personality);
        p.position = Vec3::new(0.0, -6.0, 0.0);
        let mut roll = Roll::new(1);
        let mut t = Think::new(&p, &mut roll);
        let up = Target::Point(Vec3::new(0.5, 0.0, 0.5));
        assert_eq!(
            going(&mut t, &up),
            Status::Running,
            "two levels up: still going"
        );
        assert_eq!(
            going(&mut t, &Target::Point(Vec3::new(0.5, -6.0, 0.5))),
            Status::Succeeded,
            "on their level, near: there"
        );
    }

    #[test]
    fn a_lead_waits_past_8_m_and_is_done_once_both_are_at_the_spot() {
        let spot = Vec3::new(0.0, 0.0, 20.0);
        assert!(
            !waits_for(Vec3::ZERO, Vec3::new(0.0, 0.0, -7.9), false),
            "7.9 m behind: walk on"
        );
        assert!(
            waits_for(Vec3::ZERO, Vec3::new(0.0, 0.0, -8.1), false),
            "8.1 m behind: wait"
        );
        assert!(
            !led_there(Vec3::new(0.0, 0.0, 19.0), Vec3::new(0.0, 0.0, 16.5), spot),
            "the leader there, the one led not yet"
        );
        assert!(
            led_there(Vec3::new(0.0, 0.0, 19.0), Vec3::new(1.0, 0.0, 19.0), spot),
            "both within 2 m: done"
        );
        assert!(
            !led_there(Vec3::new(0.0, -3.0, 20.0), Vec3::new(0.0, -3.0, 20.0), spot),
            "a level below: not there"
        );
    }

    #[test]
    fn strolls_and_trips_out_only_pick_standable_spots() {
        let memory = Memory::default();
        let personality = Personality::default();
        let mut p = perception(&memory, &personality);
        let east = |at: Vec3| at.x > 0.0;
        p.standable = &east;
        let short = Bunker {
            short: vec![Need::Hunger],
            ..Bunker::default()
        };
        p.game = &short;
        let mut picked = 0;
        for seed in 0..40 {
            let mut roll = Roll::new(seed);
            let mut t = Think::new(&p, &mut roll);
            for target in [
                enter_head_out_short(&mut t, &Target::None),
                enter_wander(&mut t, &Target::None),
            ] {
                if let Some(Target::Point(to)) = target {
                    picked += 1;
                    assert!(
                        to.x > 0.0,
                        "seed {seed}: headed for {to}, nobody can stand there"
                    );
                }
            }
        }
        assert!(picked > 0, "some spots were picked");
        let nowhere = |_: Vec3| false;
        p.standable = &nowhere;
        for seed in 0..40 {
            let mut roll = Roll::new(seed);
            let mut t = Think::new(&p, &mut roll);
            assert_eq!(
                enter_head_out_short(&mut t, &Target::None),
                None,
                "nowhere standable: no trip out"
            );
            assert!(
                !matches!(enter_wander(&mut t, &Target::None), Some(Target::Point(_))),
                "nor a stroll"
            );
        }
    }

    /// A stroll goes only to a spot they can reach, within the home radius,
    /// and off their map when one is (topside todo 11ag); with every spot
    /// on their map, any reachable one; with none, they stand.
    #[test]
    fn a_stroll_goes_somewhere_reachable_and_unknown() {
        let memory = Memory::default();
        let personality = Personality::default();
        let mut p = perception(&memory, &personality);
        let radius = p.behaviour.home_radius();
        let spots = move || {
            vec![
                Vec3::new(5.0, 0.0, 0.0),
                Vec3::new(-5.0, 0.0, 0.0),
                Vec3::new(0.0, 0.0, 6.0),
                Vec3::new(radius + 10.0, 0.0, 0.0),
            ]
        };
        p.reachable = &spots;
        let west = |at: Vec3| at.x < 0.0;
        p.unknown = &west;
        let mut strolled = 0;
        for seed in 0..200 {
            let mut roll = Roll::new(seed);
            let mut t = Think::new(&p, &mut roll);
            if let Some(Target::Point(to)) = enter_wander(&mut t, &Target::None) {
                strolled += 1;
                assert_eq!(
                    to,
                    Vec3::new(-5.0, 0.0, 0.0),
                    "seed {seed}: the one reachable spot off their map"
                );
            }
        }
        assert!(strolled > 0, "some thinks stroll");
        // Everything reachable already seen: any reachable spot in reach.
        p.unknown = &|_| false;
        for seed in 0..200 {
            let mut roll = Roll::new(seed);
            let mut t = Think::new(&p, &mut roll);
            if let Some(Target::Point(to)) = enter_wander(&mut t, &Target::None) {
                assert!(
                    to.distance(Vec3::ZERO) <= radius,
                    "seed {seed}: {to} past the home radius"
                );
            }
        }
    }

    /// Asleep at camp with thirst falling below their rest (seen in the
    /// running game, topside tests/thirst.rs: they slept until they died
    /// of thirst): they sleep on until it goes critical, then the thirst
    /// comes first.
    #[test]
    fn a_worse_need_takes_them_off_the_one_they_serve() {
        let memory = Memory::default();
        let personality = Personality::default();
        let mut p = perception(&memory, &personality);
        let sleeping = Target::Thing {
            key: 1,
            at: Vec3::ZERO,
            need: Some(Need::Rest),
        };
        p.asleep = true;
        p.needs.rest = 40.0;
        let mut roll = Roll::new(1);
        for thirst in [35.0, 25.0, NEED_CRITICAL + 1.0] {
            p.needs.thirst = thirst;
            let mut t = Think::new(&p, &mut roll);
            assert!(
                !worse_need(&mut t, &sleeping),
                "thirst {thirst} under rest 40, not critical: asleep still"
            );
        }
        p.needs.thirst = NEED_CRITICAL - 1.0;
        let mut t = Think::new(&p, &mut roll);
        assert!(
            worse_need(&mut t, &sleeping),
            "thirst {} critical: drink first",
            p.needs.thirst
        );
        p.asleep = false;
        p.needs.thirst = 10.0;
        p.needs.rest = 5.0;
        let mut t = Think::new(&p, &mut roll);
        assert!(!worse_need(&mut t, &sleeping), "rest is still the worst");
        // Walking there, a sleeper wakes.
        p.asleep = true;
        let mut t = Think::new(&p, &mut roll);
        going(&mut t, &Target::Point(Vec3::new(10.0, 0.0, 0.0)));
        assert_eq!(t.do_now, Some(Do::Wake));
    }

    /// A bunker short of water: with room in the containers they carry,
    /// to the well they know to fill them (never to a box), filling until
    /// full; then home, pouring into the store's water until none is
    /// carried.
    #[test]
    fn short_of_water_they_fill_at_a_source_and_pour_it_home() {
        let mut memory = Memory::default();
        memory.see(7, "well", Vec3::new(10.0, 0.0, 0.0), 0);
        let personality = Personality::default();
        let mut p = perception(&memory, &personality);
        let well = |k: &crate::memory::Known, n: Need| {
            if k.kind == "well" && n == Need::Thirst {
                50.0
            } else {
                0.0
            }
        };
        p.worth = &well;
        let empty = Bunker {
            store: Some((99, Vec3::new(0.0, 0.0, -5.0))),
            short: vec![Need::Thirst],
            water_room: 10.0,
            ..Bunker::default()
        };
        p.game = &empty;
        let mut roll = Roll::new(1);
        let fetch =
            enter_fetch(&mut Think::new(&p, &mut roll), &Target::None).expect("to the well");
        assert_eq!(
            fetch,
            Target::Thing {
                key: 7,
                at: Vec3::new(10.0, 0.0, 0.0),
                need: Some(Need::Thirst)
            }
        );
        let mut t = Think::new(&p, &mut roll);
        assert_eq!(take(&mut t, &fetch), Status::Running);
        assert_eq!(t.do_now, Some(Do::Fill { key: 7 }), "filling");
        let full = Bunker {
            store: empty.store,
            short: empty.short.clone(),
            carried_litres: 10.0,
            water_room: 0.0,
        };
        p.game = &full;
        let mut t = Think::new(&p, &mut roll);
        assert_eq!(take(&mut t, &fetch), Status::Succeeded, "full");
        assert!(
            enter_fetch(&mut Think::new(&p, &mut roll), &Target::None).is_none(),
            "no room: not to the well"
        );
        let home =
            enter_haul(&mut Think::new(&p, &mut roll), &Target::None).expect("home with the water");
        let mut t = Think::new(&p, &mut roll);
        assert_eq!(stock(&mut t, &home), Status::Running);
        assert_eq!(t.do_now, Some(Do::Pour { key: 99 }), "pouring");
        let poured = Bunker {
            store: full.store,
            short: full.short.clone(),
            ..Bunker::default()
        };
        p.game = &poured;
        let mut t = Think::new(&p, &mut roll);
        assert_eq!(stock(&mut t, &home), Status::Succeeded, "poured");
    }

    /// Seen in the running game (topside tests/thirst.rs): people worn out
    /// with no home, thirst at 11, walking past the wells they knew. Rest
    /// was their worst need and nothing answered it; the thirst below it
    /// must still send them to the well.
    #[test]
    fn unreachable_sources_are_skipped_and_empty_sources_do_not_satisfy_thirst() {
        let mut memory = Memory::default();
        memory.see(1, "well", Vec3::X * 4.0, 0);
        memory.see(2, "well", Vec3::X * 8.0, 0);
        let personality = Personality::default();
        let mut p = perception(&memory, &personality);
        p.needs.thirst = 10.0;
        p.worth = &|_, n| if n == Need::Thirst { 50.0 } else { 0.0 };
        p.standable = &|at| at.x > 5.0;
        assert!(matches!(
            need_target(&p),
            Some(Target::Thing { key: 2, .. })
        ));
        assert_eq!(unopened(&p).unwrap().key, 2);
        let mut search = Roll::new(1);
        assert!(matches!(
            enter_unchecked(&mut Think::new(&p, &mut search), &Target::None),
            Some(Target::Thing { key: 2, .. })
        ));
        p.standable = &|_| false;
        assert_eq!(need_target(&p), None);
        assert!(unopened(&p).is_none());
        assert!(enter_unchecked(&mut Think::new(&p, &mut search), &Target::None).is_none());
        let target = Target::Thing {
            key: 3,
            at: Vec3::ZERO,
            need: Some(Need::Thirst),
        };
        let mut roll = Roll::new(1);
        assert_eq!(
            use_it(&mut Think::new(&p, &mut roll), &target),
            Status::Failed
        );
        p.needs.thirst = FED;
        assert_eq!(
            use_it(&mut Think::new(&p, &mut roll), &target),
            Status::Succeeded
        );
    }

    #[test]
    fn a_need_nothing_answers_does_not_hide_the_next() {
        let mut memory = Memory::default();
        memory.see(7, "well", Vec3::new(10.0, 0.0, 0.0), 0);
        let personality = Personality::default();
        let mut p = perception(&memory, &personality);
        let well = |k: &crate::memory::Known, n: Need| {
            if k.kind == "well" && n == Need::Thirst {
                50.0
            } else {
                0.0
            }
        };
        p.worth = &well;
        p.home = None;
        p.at_home = false;
        p.needs.rest = 5.0;
        p.needs.thirst = 11.0;
        let mut roll = Roll::new(1);
        let mut t = Think::new(&p, &mut roll);
        assert_eq!(
            enter_need(&mut t, &Target::None),
            Some(Target::Thing {
                key: 7,
                at: Vec3::new(10.0, 0.0, 0.0),
                need: Some(Need::Thirst)
            }),
            "worn out with nowhere to sleep, they still go to the well"
        );
        // Nothing known for either: nothing to go to.
        p.worth = &|_, _| 0.0;
        let mut t = Think::new(&p, &mut roll);
        assert_eq!(enter_need(&mut t, &Target::None), None);
    }

    #[test]
    fn reaction_time_follows_what_a_person_is_doing_and_how_tired() {
        let calm = Personality::default();
        let full = crate::survival::FULL;
        assert_eq!(
            reaction_ticks(false, true, full, &calm, 60.0),
            15,
            "combat, 250 ms"
        );
        assert_eq!(
            reaction_ticks_scaled(false, false, true, full, &calm, 1.0, 60.0),
            36,
            "alert, 600 ms"
        );
        assert_eq!(
            reaction_ticks(false, false, full, &calm, 60.0),
            210,
            "calm awake human, 3.5 s"
        );
        assert_eq!(
            reaction_ticks(true, false, full, &calm, 60.0),
            720,
            "asleep, 12 s"
        );
        assert_eq!(
            reaction_ticks(false, false, 0.0, &calm, 60.0),
            315,
            "exhausted, half as slow again"
        );
        assert_eq!(
            reaction_ticks_scaled(false, false, false, full, &calm, 3.0, 60.0),
            70,
            "cybernetic/robot 3x reflex mult is 3x faster"
        );
        let mut quick = calm;
        quick.axes[Axis::Agility as usize] = 1.0;
        assert!(
            reaction_ticks(false, false, full, &quick, 60.0) < 210,
            "an agile person is quicker"
        );
    }

    #[test]
    fn a_leader_waits_when_left_behind_and_goes_on_when_caught_up() {
        let dell = Vec3::ZERO;
        let at = |m: f32| Vec3::new(m, 0.0, 0.0);
        assert!(!waits_for(dell, at(8.0), false), "close enough: go on");
        assert!(waits_for(dell, at(13.0), false), "left behind: wait");
        assert!(
            waits_for(dell, at(8.0), true),
            "waiting, not near enough yet"
        );
        assert!(!waits_for(dell, at(4.0), true), "caught up: go on");
    }

    #[test]
    fn a_follower_closes_in_and_stands_when_near() {
        let dell = Vec3::ZERO;
        assert!(follows(Vec3::new(6.0, 0.0, 0.0), dell));
        assert!(!follows(Vec3::new(2.0, 0.0, 0.0), dell));
    }
}
