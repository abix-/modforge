//! Hosts supply collision observations. Movement rules never depend on who
//! controls the body, how often it is drawn, or which actor requested a move.
use crate::statetree::Target;
use glam::{Vec2, Vec3, Vec3Swizzles};
use rustc_hash::FxHashMap;

pub const STEP: f32 = 0.35;

/// Spread arrivals around an entrance, preserving each person's offset on a move.
pub fn arrival(hub: Vec3, roll: u64) -> Vec3 {
    let hash = roll >> 24;
    let angle = ((hash & 0xFFFF) as f32 / 65535.0) * std::f32::consts::TAU;
    let radius = 1.2 + (((hash >> 16) & 0xFF) as f32 / 255.0) * 2.8;
    hub + Vec3::new(angle.cos() * radius, 0.0, angle.sin() * radius)
}

/// Only a unique match can move an assigned stop. A nearby building or
/// a custom destination is not evidence of the original assignment.
pub fn moved_arrival<const N: usize>(
    at: Vec3,
    roll: u64,
    old: &[Vec3; N],
    new: &[Vec3; N],
) -> Vec3 {
    let mut matches = old
        .iter()
        .zip(new)
        .filter(|(hub, _)| arrival(**hub, roll) == at);
    let Some((_, next)) = matches.next() else {
        return at;
    };
    if matches.any(|(_, other)| other != next) {
        return at;
    }
    arrival(*next, roll)
}

/// The host resolves saved citizen IDs to current bodies before each step.
/// Following is an independent order and can outlive a completed lead.
#[derive(Clone, Copy)]
pub enum Escort {
    Lead { to: Vec3, waiting: bool },
    Follow { destination: Option<Vec3> },
}

#[derive(Clone, Copy)]
pub enum EscortEnd {
    Together,
    Blocked,
    Interrupted,
    Missing,
    Invalid,
}

#[derive(Clone, Copy)]
pub enum EscortStep {
    End(EscortEnd),
    Wait,
    Walk(Vec3),
}

/// Keep a detour affordable without letting a blocked live partner hold
/// a queue forever. A lead needs both people closer to the destination.
/// A follower keeping pace with a moving target is still making progress.
#[derive(Default, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct EscortProgress {
    partner: u64,
    destination: Option<Vec3>,
    best: f32,
    since: u64,
    from: Vec3,
}

impl EscortProgress {
    /// Only an assigned follower shares the lead's end. An independent
    /// Follow command keeps its own lifetime even after a successful Lead.
    #[allow(clippy::too_many_arguments)]
    pub fn advance<H: Copy + Eq + std::hash::Hash>(
        &mut self,
        order: Escort,
        actor: H,
        feet: Vec3,
        who: u64,
        partner: Option<(H, Vec3)>,
        interrupted: bool,
        paired: bool,
        lead: Option<Escort>,
        now: u64,
        live: &super::space::ActorSpatialIndex<H>,
        room: super::space::StandingRoom,
        scene: &dyn super::access::Scene,
    ) -> EscortStep {
        let step = order.step(
            EscortState {
                actor,
                feet,
                partner,
                interrupted,
            },
            live,
            room,
            scene,
        );
        let Some((other, there)) = partner else {
            return step;
        };
        if !paired || matches!(step, EscortStep::End(_)) {
            return self.observe(order, step, who, feet, there, now);
        }
        let Some(trip @ Escort::Lead { .. }) = lead else {
            return EscortStep::End(EscortEnd::Interrupted);
        };
        let decision = trip.step(
            EscortState {
                actor: other,
                feet: there,
                partner: Some((actor, feet)),
                interrupted: false,
            },
            live,
            room,
            scene,
        );
        match self.observe(trip, decision, who, there, feet, now) {
            end @ EscortStep::End(_) => end,
            _ => step,
        }
    }

    fn observe(
        &mut self,
        order: Escort,
        step: EscortStep,
        partner: u64,
        feet: Vec3,
        there: Vec3,
        now: u64,
    ) -> EscortStep {
        if matches!(step, EscortStep::End(_)) {
            return step;
        }
        let (destination, remaining) = match order {
            Escort::Lead { to, .. } => (Some(to), feet.distance(to) + there.distance(to)),
            Escort::Follow { .. } => {
                if matches!(step, EscortStep::Wait) {
                    *self = Self::default();
                    return step;
                }
                (None, feet.distance(there))
            }
        };
        if self.partner != partner
            || self.destination != destination
            || now < self.since
            || remaining + 0.5 <= self.best
            || self.best == 0.0
            || (destination.is_none() && feet.distance_squared(self.from) >= 4.0)
        {
            *self = Self {
                partner,
                destination,
                best: remaining.max(f32::EPSILON),
                since: now,
                from: feet,
            };
        }
        if now.saturating_sub(self.since) >= SITE_TICKS {
            EscortStep::End(EscortEnd::Blocked)
        } else {
            step
        }
    }
}

/// Actor and partner positions passed to [`Escort::step`].
#[derive(Clone, Copy, Debug)]
pub struct EscortState<H> {
    pub actor: H,
    pub feet: Vec3,
    pub partner: Option<(H, Vec3)>,
    pub interrupted: bool,
}

impl Escort {
    pub fn step<H: Copy + Eq + std::hash::Hash>(
        self,
        state: EscortState<H>,
        live: &super::space::ActorSpatialIndex<H>,
        room: super::space::StandingRoom,
        scene: &dyn super::access::Scene,
    ) -> EscortStep {
        let EscortState {
            actor,
            feet,
            partner,
            interrupted,
        } = state;
        use super::access::Reach;
        use EscortStep::{End, Wait, Walk};
        if interrupted {
            return End(EscortEnd::Interrupted);
        }
        let Some((other, there)) = partner else {
            return End(EscortEnd::Missing);
        };
        if actor == other || !feet.is_finite() || !there.is_finite() {
            return End(EscortEnd::Invalid);
        }
        match self {
            Self::Lead { to, waiting } => {
                if !to.is_finite() {
                    return End(EscortEnd::Invalid);
                }
                let goal = Reach::meeting(to);
                if crate::brain::led_there(feet, there, to)
                    && goal.serves(feet, scene)
                    && goal.serves(there, scene)
                    && room.fits(live, actor, feet)
                    && room.fits(live, other, there)
                {
                    End(EscortEnd::Together)
                } else if crate::brain::waits_for(feet, there, waiting) {
                    Wait
                } else {
                    Walk(to)
                }
            }
            Self::Follow { destination } => {
                let goal = Reach::follow(there, destination, scene);
                if goal.serves(feet, scene) && room.fits(live, actor, feet) {
                    Wait
                } else {
                    Walk(goal.at)
                }
            }
        }
    }
}

/// Travels with the living body through save, control changes and succession.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Body {
    pub stamina: f32,
    pub bleeding: f32,
    exhausted: bool,
}

impl Default for Body {
    fn default() -> Self {
        Self {
            stamina: 100.0,
            bleeding: 0.0,
            exhausted: false,
        }
    }
}

impl Body {
    pub const DODGE_COST: f32 = 22.0;
    const STOP: f32 = 2.0;
    const RESUME: f32 = 20.0;
    const DRAIN: f32 = 16.0;

    fn regen(moving: bool, rested: bool, recovery: f32) -> f32 {
        let rate = if moving { 12.0 } else { 22.0 };
        rate * recovery * (if rested { 1.25 } else { 1.0 })
    }

    pub fn restored(stamina: f32, bleeding: f32) -> Self {
        Self {
            stamina: stamina.clamp(0.0, 100.0),
            bleeding: bleeding.clamp(0.0, 100.0),
            exhausted: stamina <= Self::STOP,
        }
    }

    pub fn can_sprint(self) -> bool {
        !self.exhausted && self.stamina > Self::STOP
    }

    pub fn needs_recovery(self) -> bool {
        self.stamina < 100.0 || self.bleeding > 0.0
    }

    pub fn spend(&mut self, amount: f32) -> bool {
        if !(0.0..=self.stamina).contains(&amount) {
            return false;
        }
        self.stamina -= amount;
        self.exhausted |= self.stamina <= Self::STOP;
        true
    }

    pub fn recover(&mut self, energy: f32, stop_bleeding: bool) {
        self.stamina = (self.stamina + energy.max(0.0)).min(100.0);
        if self.stamina >= Self::RESUME {
            self.exhausted = false;
        }
        if stop_bleeding {
            self.bleeding = 0.0;
        }
    }

    pub fn injury(&mut self, damage: f32) {
        if damage >= 8.0 {
            self.bleeding = (self.bleeding + damage * 0.65).min(100.0);
        }
    }
}

impl crate::combat::Health {
    /// One fixed simulation step, including when seated or far from the camera.
    /// Return the gait paid for this tick. Exhaustion changes the next tick.
    pub fn exert(
        &mut self,
        dt: f32,
        moving: bool,
        sprint: bool,
        rested: bool,
        recovery: f32,
    ) -> bool {
        if self.is_dead() || dt <= 0.0 {
            return false;
        }
        let running = moving && sprint && self.body.can_sprint();
        if running {
            self.body.spend((Body::DRAIN * dt).min(self.body.stamina));
        } else {
            self.body
                .recover(Body::regen(moving, rested, recovery) * dt, false);
        }
        if self.body.bleeding > 0.0 {
            let loss = self.body.bleeding * 0.045 * dt;
            self.current -= loss.min((self.current - 1.0).max(0.0));
            self.body.bleeding = (self.body.bleeding - 2.5 * dt).max(0.0);
        }
        running
    }
}

/// The host supplies nearby bodies from its spatial index, in world metres.
#[derive(Default)]
pub struct Crowd {
    correction: Vec2,
}

impl Crowd {
    pub fn observe(&mut self, id: u64, at: Vec3, other_id: u64, other: Vec3, width: f32) {
        if id == other_id || (at.y - other.y).abs() > 1.2 || width <= 0.0 {
            return;
        }
        let offset = (at - other).xz();
        if offset.length_squared() >= width * width {
            return;
        }
        let distance = offset.length();
        let direction = if distance > 1e-4 {
            offset / distance
        } else {
            // Coincident bodies must choose opposite directions for the same pair.
            let seed = id.min(other_id).wrapping_mul(2654435761) ^ id.max(other_id);
            let axis = Vec2::from_angle((seed % 360) as f32 * std::f32::consts::TAU / 360.0);
            if id < other_id { axis } else { -axis }
        };
        self.correction += direction * (2.0 * (width - distance) / width);
    }

    pub fn velocity(self) -> Vec2 {
        self.correction.clamp_length_max(1.2)
    }
}

/// Keep each tick's capped request even when the host batches collision sweeps.
/// Only the resulting sweep contributes to actual gait distance.
#[derive(Default)]
pub struct FootTravel {
    elapsed: std::time::Duration,
    displacement: Vec2,
}

impl FootTravel {
    pub fn pending(&self) -> bool {
        !self.elapsed.is_zero()
    }

    pub fn request(&mut self, input: Vec2, separation: Vec2, speed: f32, dt: std::time::Duration) {
        let target = crate::actor::LocomotionProfile::foot_target(input, separation, speed);
        self.displacement += target * dt.as_secs_f32();
        self.elapsed += dt;
    }

    pub fn take(&mut self) -> (std::time::Duration, Vec2) {
        let step = std::mem::take(self);
        let target = if step.pending() {
            step.displacement / step.elapsed.as_secs_f32()
        } else {
            Vec2::ZERO
        };
        (step.elapsed, target)
    }
}

/// Dry-equivalent distance. The route already accounts for slow terrain.
#[derive(Clone, Copy)]
pub struct TravelPace {
    pub body: Body,
    pub walk: f32,
    pub sprint: f32,
    pub rested_seconds: f32,
    pub recovery: f32,
}

impl TravelPace {
    pub fn range(self, seconds: f32) -> f32 {
        let mut left = seconds.max(0.0);
        if self.sprint <= self.walk {
            return self.walk * left;
        }
        let mut energy = self.body.stamina;
        let mut distance = 0.0;
        let charge = Body::RESUME - Body::STOP;
        let burst = charge / Body::DRAIN;
        if self.body.can_sprint() {
            let first = left.min((energy - Body::STOP) / Body::DRAIN);
            distance += first * self.sprint;
            left -= first;
            energy = Body::STOP;
        }
        // A recovery can straddle comfort expiry. Carry partial energy into
        // the next interval and skip whole walk/sprint cycles in one step.
        let mut comfort = (self.rested_seconds - (seconds - left)).max(0.0);
        while left > 0.0 {
            let rested = comfort > 0.0;
            let rate = Body::regen(true, rested, self.recovery);
            if rate <= 0.0 {
                return distance + left * self.walk;
            }
            let interval = if comfort > 0.0 {
                left.min(comfort)
            } else {
                left
            };
            let walk = ((Body::RESUME - energy) / rate).max(0.0).min(interval);
            distance += walk * self.walk;
            left -= walk;
            energy += walk * rate;
            if left <= 0.0 {
                break;
            }
            if comfort > 0.0 && walk >= comfort {
                comfort = 0.0;
                continue;
            }
            let run = burst.min(left);
            distance += run * self.sprint;
            left -= run;
            energy = Body::STOP;
            comfort = (comfort - walk - run).max(0.0);
            let cycle = charge / rate + burst;
            if !rested || comfort > 0.0 {
                let span = if comfort > 0.0 {
                    left.min(comfort)
                } else {
                    left
                };
                let cycles = (span / cycle).floor();
                distance += cycles * (self.walk * charge / rate + self.sprint * burst);
                left -= cycles * cycle;
                comfort = (comfort - cycles * cycle).max(0.0);
            }
        }
        distance
    }

    pub fn seconds(self, cost: f32) -> f32 {
        let mut fast = cost / self.sprint.max(self.walk);
        let mut slow = cost / self.walk;
        if self.sprint <= self.walk {
            return slow;
        }
        if self.body.can_sprint() && fast * Body::DRAIN <= self.body.stamina - Body::STOP {
            return fast;
        }
        for _ in 0..20 {
            let mid = (fast + slow) * 0.5;
            if self.range(mid) < cost {
                fast = mid;
            } else {
                slow = mid;
            }
        }
        slow
    }
}

const SITE_TICKS: u64 = 1800;
const OBJECT_TICKS: u64 = 3600;

/// Route failures belong to the traveller. A new town layout invalidates
/// the evidence, while a reload merely changes the host's actor handles.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct RouteMemory<H: Eq + std::hash::Hash> {
    failed: FxHashMap<(H, u64), u64>,
    points: FxHashMap<H, Vec<(Vec3, u64)>>,
    layout: Option<u32>,
}

impl<H: Eq + std::hash::Hash> Default for RouteMemory<H> {
    fn default() -> Self {
        Self {
            failed: Default::default(),
            points: Default::default(),
            layout: None,
        }
    }
}

fn active(now: u64, when: u64, duration: u64) -> bool {
    now.checked_sub(when).is_some_and(|age| age < duration)
}

impl<H: Copy + Eq + std::hash::Hash> RouteMemory<H> {
    pub fn set_layout(&mut self, layout: u32) -> bool {
        if self.layout == Some(layout) {
            return false;
        }
        self.layout = Some(layout);
        self.failed.clear();
        self.points.clear();
        true
    }

    pub fn remap(&mut self, actor: impl Fn(H) -> Option<H>) {
        self.failed = self
            .failed
            .drain()
            .filter_map(|((h, key), when)| Some(((actor(h)?, key), when)))
            .collect();
        self.points = self
            .points
            .drain()
            .filter_map(|(h, points)| Some((actor(h)?, points)))
            .collect();
    }

    pub fn forget(&mut self, actor: H) {
        self.points.remove(&actor);
        self.failed.retain(|(h, _), _| *h != actor);
    }

    pub fn expire(&mut self, now: u64) {
        self.failed
            .retain(|_, when| active(now, *when, OBJECT_TICKS));
        self.points.retain(|_, points| {
            points.retain(|(_, when)| active(now, *when, SITE_TICKS));
            !points.is_empty()
        });
    }

    pub fn block(&mut self, actor: H, key: u64, now: u64) {
        if key != 0 {
            self.failed.insert((actor, key), now);
        }
    }

    pub fn contains(&self, actor: H, key: u64, now: u64) -> bool {
        self.failed
            .get(&(actor, key))
            .is_some_and(|when| active(now, *when, OBJECT_TICKS))
    }

    /// A failed incidental stop must leave unrelated work or shelter intact.
    /// Return the deadline for reconsidering supplies, even after arrival.
    pub fn failed_supply(
        &mut self,
        actor: H,
        person: &mut crate::persona::Persona,
        key: u64,
        now: u64,
    ) -> u64 {
        self.block(actor, key, now);
        if matches!(person.doing.target, Target::Thing { key: goal, .. } if goal == key) {
            person.doing = Default::default();
        }
        now.saturating_add(1)
    }

    pub fn failed_trip(&mut self, actor: H, target: Target, now: u64) {
        if let Target::Thing { key, .. } = target {
            self.block(actor, key, now);
        }
        let (Target::Point(at)
        | Target::Standing(at)
        | Target::Thing { at, .. }
        | Target::Service { at, .. }) = target
        else {
            return;
        };
        if !at.is_finite() {
            return;
        }
        let points = self.points.entry(actor).or_default();
        points.retain(|(p, when)| active(now, *when, SITE_TICKS) && p.distance_squared(at) > 1.0);
        points.push((at, now));
    }

    pub fn avoids(&self, actor: H, at: Vec3, now: u64) -> bool {
        self.points.get(&actor).is_some_and(|points| {
            points
                .iter()
                .any(|(p, when)| active(now, *when, SITE_TICKS) && p.distance_squared(at) <= 1.0)
        })
    }

    pub fn abandon(
        &mut self,
        actor: H,
        person: &mut crate::persona::Persona,
        goal: Vec3,
        now: u64,
    ) {
        if let target @ Target::Thing { at, .. } = person.doing.target
            && at.distance_squared(goal) <= crate::brain::REACH.powi(2)
        {
            self.failed_trip(actor, target, now);
        }
        self.failed_trip(actor, Target::Point(goal), now);
        person.doing = Default::default();
    }
}

pub struct Motion {
    pub start: Vec3,
    pub velocity: Vec2,
    pub falling: f32,
    pub gravity: f32,
    pub dt: f32,
    pub travel: std::time::Duration,
}

pub struct Outcome {
    pub position: Vec3,
    pub falling: f32,
    pub impact: f32,
    pub ground_travel: Option<(f64, f64)>,
}

impl Motion {
    /// The horizontal sweep may span several scheduled ticks. Once in the
    /// air the body advances every tick, including the first unsupported step.
    pub fn resolve(
        self,
        slide: impl Fn(Vec3) -> Vec3,
        constrain: impl FnOnce(Vec3) -> Vec3,
        vertical: impl Fn(Vec3, f32) -> Option<f32>,
        floor: impl FnOnce(Vec2) -> f32,
    ) -> Outcome {
        let Self {
            start,
            velocity,
            falling,
            gravity,
            dt,
            travel,
        } = self;
        let mut at = start;
        if velocity != Vec2::ZERO {
            let flat = slide(start);
            let progress = |p: Vec3| start.xz().distance(p.xz());
            at = flat;
            if progress(flat) < velocity.length() * travel.as_secs_f32() * 0.92 {
                let rise = if falling == 0.0 { STEP } else { 0.65 };
                let raised = slide(start + Vec3::Y * rise);
                if progress(raised) > progress(flat) + 1e-4 {
                    at = raised;
                }
            }
        }
        at = constrain(at);
        if falling < 0.0 {
            let up = -falling * dt;
            let ceiling = vertical(at + Vec3::Y * 0.03, up);
            at.y += ceiling.unwrap_or(up);
            let speed = if ceiling.is_some() { 0.0 } else { falling } + gravity * dt;
            return Outcome {
                position: at,
                falling: if speed == 0.0 { f32::EPSILON } else { speed },
                impact: 0.0,
                ground_travel: None,
            };
        }
        let speed = falling + gravity * dt;
        let down = speed * dt;
        let reach = if falling > 0.0 {
            down
        } else {
            STEP + (at.y - start.y).max(0.0) + down
        };
        let support = vertical(at, -reach);
        at.y -= support.unwrap_or(down);
        let lowest = floor(at.xz());
        let landed = support.is_some() || at.y <= lowest;
        at.y = at.y.max(lowest);
        // A blocked sweep consumes time but cannot advance the feet.
        let ground_travel = (landed && falling == 0.0).then(|| {
            let distance = start.xz().distance(at.xz());
            (
                if distance.is_finite() && distance > 1e-5 {
                    f64::from(distance)
                } else {
                    0.0
                },
                travel.as_secs_f64(),
            )
        });
        Outcome {
            position: at,
            falling: if landed { 0.0 } else { speed },
            impact: if landed { falling } else { 0.0 },
            ground_travel,
        }
    }
}

impl Outcome {
    /// Only a transition from living to dead produces a death memory.
    pub fn apply_landing(&self, health: &mut crate::combat::Health) -> bool {
        if self.impact <= 10.5 || health.current <= 0.0 {
            return false;
        }
        health.current = (health.current - (self.impact - 10.5) * 9.5).max(0.0);
        health.current == 0.0
    }
}

/// A trip can charge only after its destination accepts the traveller.
/// The destination callback publishes a position only on success.
pub fn travel(
    target: Vec3,
    fare: Option<(&mut super::UniverseSim, super::service::Payment<'_>)>,
    arrive: impl FnOnce(Vec3) -> Option<Vec3>,
) -> Option<Vec3> {
    if !target.is_finite() {
        return None;
    }
    match fare {
        Some((town, fee)) => fee.settle(town, None, || arrive(target)),
        None => arrive(target),
    }
}

pub fn clear(at: Vec3, occupied: impl IntoIterator<Item = Vec3>, width: f32, height: f32) -> bool {
    at.is_finite()
        && occupied.into_iter().all(|p| {
            (at.y - p.y).abs() >= height || at.xz().distance_squared(p.xz()) >= width * width
        })
}

/// Project the requested destination onto nearby streets. The host checks
/// support and actual clearance. Rank only spaces it could claim now.
pub fn roadside(
    town: &crate::town::Town,
    destination: Vec2,
    range: f32,
    mut landing: impl FnMut(Vec2) -> Option<Vec3>,
) -> Option<Vec3> {
    use super::capacity::{best_available, position_key};
    if !destination.is_finite() || !range.is_finite() || range <= 0.0 {
        return None;
    }
    let spaces = town
        .streets
        .iter()
        .flat_map(|street| {
            let line = street.to - street.from;
            let step = line.normalize_or_zero();
            let along = (destination - street.from).dot(step);
            let edge = Vec2::new(-step.y, step.x) * (street.width * 0.5 - 2.25).max(0.0);
            (-4..=4).flat_map(move |i| {
                let p = street.from + step * (along + i as f32 * 5.0).clamp(0.0, line.length());
                [p + edge, p - edge]
            })
        })
        .filter(|p| p.distance_squared(destination) <= range * range)
        .filter_map(landing);
    best_available(spaces, |at| {
        Some((
            at.xz().distance_squared(destination),
            position_key(at.to_array()),
        ))
    })
}

/// Compute a single rung advance. The host sweeps against the ceiling
/// and reserves the new body position before accepting the climb.
pub fn climb(
    body: Vec3,
    base: Vec3,
    height: f32,
    dt: f32,
    mut accept: impl FnMut(Vec3) -> bool,
) -> Option<Vec3> {
    if !body.is_finite()
        || !base.is_finite()
        || !height.is_finite()
        || !dt.is_finite()
        || dt <= 0.0
        || height <= 0.0
        || body.y < base.y - 0.4
        || body.xz().distance_squared(base.xz()) > 1.05 * 1.05
    {
        return None;
    }
    let next = body.with_y((body.y + 2.6 * dt).min(base.y + height));
    (next.y > body.y && accept(next)).then_some(next)
}

/// A solid floor may already be in the host's collision scene or may
/// be streamed in with the traveller. Both use the same capsule sweep.
/// The streamed floor is a guaranteed empty patch centred on the anchor.
#[derive(Clone, Copy)]
pub enum Support {
    Scene,
    Patch { centre: Vec3, radius: f32 },
}

/// Target footprint parameters for [`Support::arrival`].
#[derive(Clone, Copy, Debug)]
pub struct ArrivalSearch {
    pub anchor: Vec3,
    pub offset: Vec2,
    pub width: f32,
    pub try_centre: bool,
}

impl Support {
    /// Search without publishing a position. A preview and a later commit
    /// must apply the same floor, obstruction and occupancy checks.
    pub fn arrival(
        self,
        search: ArrivalSearch,
        mut supported: impl FnMut(Self, Vec3) -> Option<Vec3>,
        mut clear: impl FnMut(Vec3) -> bool,
        mut passage: impl FnMut(Vec3) -> bool,
    ) -> Option<Vec3> {
        let ArrivalSearch {
            anchor,
            offset,
            width,
            try_centre,
        } = search;
        if !anchor.is_finite() || width <= 0.0 || !width.is_finite() {
            return None;
        }
        if try_centre && let Some(at) = supported(self, anchor).filter(|&at| clear(at)) {
            return Some(at);
        }
        beside(anchor, offset, width, |feet| {
            let at = supported(self, feet)?;
            (clear(at) && passage(at)).then_some(at)
        })
    }

    pub fn landing(
        self,
        feet: Vec3,
        half_height: f32,
        radius: f32,
        sweep: impl FnOnce(Vec3, f32) -> Option<(f32, f32)>,
    ) -> Option<Vec3> {
        if !feet.is_finite()
            || !half_height.is_finite()
            || !radius.is_finite()
            || radius <= 0.0
            || half_height < radius
        {
            return None;
        }
        let start = feet + Vec3::Y * (half_height + STEP);
        let reach = match self {
            Self::Scene => STEP * 2.0,
            Self::Patch {
                centre,
                radius: free,
            } => {
                if !centre.is_finite()
                    || !free.is_finite()
                    || feet.y != centre.y
                    || feet.xz().distance(centre.xz()) + radius > free
                {
                    return None;
                }
                STEP
            }
        };
        match sweep(start, reach) {
            Some((distance, up)) if distance > 0.0 && distance <= reach && up >= 0.7 => {
                // A different solid above the streamed floor blocks entry.
                if matches!(self, Self::Patch { .. }) && distance < STEP - 0.001 {
                    return None;
                }
                Some(start - Vec3::Y * distance)
            }
            None if matches!(self, Self::Patch { .. }) => Some(feet + Vec3::Y * half_height),
            _ => None,
        }
    }
}

/// Try the closest ring first. Candidate checks include support, headroom
/// and a clear path from the origin. Never move the body on rejection.
pub fn beside(
    anchor: Vec3,
    preferred: Vec2,
    width: f32,
    mut landing: impl FnMut(Vec3) -> Option<Vec3>,
) -> Option<Vec3> {
    let radius = preferred.length();
    let heading = preferred.to_angle();
    for ring in 0..3 {
        for i in 0..16 {
            let offset = Vec2::from_angle(heading + i as f32 * std::f32::consts::TAU / 16.0)
                * (radius + ring as f32 * width);
            if let Some(at) = landing(anchor + Vec3::new(offset.x, 0.0, offset.y)) {
                return Some(at);
            }
        }
    }
    None
}

/// The route solver reports a path, not whether the traveller can stand there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WalkEnd {
    Arrived(Vec3),
    Occupied(Vec3),
    Blocked(Vec3),
}

impl WalkEnd {
    /// Only the owner of this exact destination can settle its trip.
    pub fn goal(self) -> Vec3 {
        match self {
            Self::Arrived(at) | Self::Occupied(at) | Self::Blocked(at) => at,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Approach {
    pub feet: Vec3,
    pub goal: Vec3,
    pub precise: bool,
    pub reached_target: bool,
    pub rejected: bool,
    pub stalled: bool,
}

impl Approach {
    pub fn finish<H: Copy + Eq + std::hash::Hash>(
        self,
        actor: H,
        live: &super::space::ActorSpatialIndex<H>,
        room: super::space::StandingRoom,
    ) -> Option<WalkEnd> {
        let delta = self.goal - self.feet;
        let close = if self.precise {
            room.reached(self.feet, self.goal)
        } else {
            (self.reached_target || delta.xz().length_squared() <= 0.85 * 0.85)
                && delta.length_squared() <= crate::brain::REACH.powi(2)
        };
        if !close && !self.rejected && !self.stalled {
            return None;
        }
        // A passer-by at a distant goal must not hide a disconnected route.
        // At the endpoint check both the requested space and the actual body.
        if self.precise
            && (close || (!self.rejected && delta.length_squared() <= crate::brain::REACH.powi(2)))
            && (!room.vacant(live, actor, self.goal)
                || (close && !room.fits(live, actor, self.feet)))
        {
            return Some(WalkEnd::Occupied(self.goal));
        }
        Some(if close {
            WalkEnd::Arrived(self.goal)
        } else {
            WalkEnd::Blocked(self.goal)
        })
    }
}

impl<H: Copy + Eq + std::hash::Hash> RouteMemory<H> {
    /// A temporary occupant invalidates this approach, not the well, bed
    /// or shop. Live positions determine when that space is free again.
    pub fn conclude(
        &mut self,
        actor: H,
        task: Option<&mut crate::persona::Persona>,
        end: WalkEnd,
        now: u64,
    ) {
        match end {
            WalkEnd::Arrived(_) => {}
            WalkEnd::Occupied(_) => {
                if let Some(person) = task {
                    person.doing = Default::default();
                }
            }
            WalkEnd::Blocked(goal) => match task {
                Some(person) => self.abandon(actor, person, goal, now),
                None => self.failed_trip(actor, Target::Point(goal), now),
            },
        }
    }
}

/// Fixed passages follow their saved hinge, floor and panel. A bicycle
/// moves between racks, so its history follows the complete actor ID.
#[derive(Clone, Copy)]
pub enum AccessPoint {
    Door([i32; 5]),
    Bicycle(crate::actor::ActorId),
}

impl AccessPoint {
    fn address(self) -> (std::borrow::Cow<'static, str>, [i32; 3]) {
        match self {
            Self::Door([x, floor, z, cx, cz]) => (format!("door/{cx}/{cz}").into(), [x, floor, z]),
            Self::Bicycle(id) => ("bicycle".into(), [id.0 as i32, (id.0 >> 32) as i32, 0]),
        }
    }

    /// Record only a completed interaction. The live panel or vehicle
    /// continues to own availability, including obstruction and occupancy.
    pub fn used(self, history: &mut super::trade::SupplyHistory, citizen: u64, name: &str) {
        let (kind, site) = self.address();
        history.record(&kind, site, citizen, name, 0, 1);
    }

    pub fn previous(
        self,
        history: &super::trade::SupplyHistory,
    ) -> Option<&super::trade::SiteTotals> {
        let (kind, site) = self.address();
        history.at(&kind, site)
    }

    /// Call only for candidates that passed reach, capacity and condition.
    pub fn distance(self, history: &super::trade::SupplyHistory, citizen: u64, metres: f32) -> f32 {
        let (kind, site) = self.address();
        history.visit_distance(&kind, site, citizen, metres)
    }
}
