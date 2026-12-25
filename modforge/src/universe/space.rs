//! One derived index of living bodies. Save the actors and their transforms,
//! then rebuild this index from those actors on load. H is the host handle.
use crate::ram_index::UniformGrid;
use glam::{Vec2, Vec3, Vec3Swizzles};

pub struct ActorSpatialIndex<H> {
    grid: UniformGrid,
    entities: Vec<H>,
    actor_ids: Vec<u64>,
    positions: Vec<Vec3>,
    entity_to_idx: rustc_hash::FxHashMap<H, u32>,
    actor_to_idx: rustc_hash::FxHashMap<u64, u32>,
    scratch_ids: Vec<u32>,
    scratch_knn: Vec<(u32, f32)>,
}

impl<H: Copy + Eq + std::hash::Hash> Default for ActorSpatialIndex<H> {
    fn default() -> Self {
        Self::new(-600.0, -600.0, 600.0, 600.0, 16.0)
    }
}

impl<H: Copy + Eq + std::hash::Hash> ActorSpatialIndex<H> {
    pub fn new(min_x: f32, min_z: f32, max_x: f32, max_z: f32, cell_size: f32) -> Self {
        let mut entity_to_idx = rustc_hash::FxHashMap::default();
        entity_to_idx.reserve(256);
        let mut actor_to_idx = rustc_hash::FxHashMap::default();
        actor_to_idx.reserve(256);
        Self {
            grid: UniformGrid::new(min_x, min_z, max_x, max_z, cell_size),
            entities: Vec::with_capacity(256),
            actor_ids: Vec::with_capacity(256),
            positions: Vec::with_capacity(256),
            entity_to_idx,
            actor_to_idx,
            scratch_ids: Vec::with_capacity(64),
            scratch_knn: Vec::with_capacity(16),
        }
    }

    pub fn len(&self) -> usize {
        self.entities.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    /// Rebuild the uniform grid from an iterator of `(H, actor_id, world_pos)`.
    pub fn rebuild_from_iter<I>(&mut self, iter: I)
    where
        I: IntoIterator<Item = (H, u64, Vec3)>,
    {
        self.grid.clear();
        self.entities.clear();
        self.actor_ids.clear();
        self.positions.clear();
        self.entity_to_idx.clear();
        self.actor_to_idx.clear();
        for (entity, aid, pos) in iter {
            let idx = self.entities.len() as u32;
            let p2 = [pos.x, pos.z];
            self.entities.push(entity);
            self.actor_ids.push(aid);
            self.positions.push(pos);
            self.entity_to_idx.insert(entity, idx);
            self.actor_to_idx.insert(aid, idx);
            self.grid.insert(idx, p2);
        }
    }

    /// Incremental O(1) insert or move for a single living actor.
    pub fn upsert(&mut self, entity: H, actor_id: u64, pos: Vec3) {
        let new_p = [pos.x, pos.z];
        if let Some(&idx) = self.entity_to_idx.get(&entity) {
            let slot = idx as usize;
            let old_aid = self.actor_ids[slot];
            if old_aid != actor_id {
                if self.actor_to_idx.get(&old_aid) == Some(&idx) {
                    self.actor_to_idx.remove(&old_aid);
                }
                self.actor_ids[slot] = actor_id;
                self.actor_to_idx.insert(actor_id, idx);
            }
            let old_p = self.positions[slot].xz().to_array();
            if new_p != old_p {
                self.grid.move_point(idx, old_p, new_p);
            }
            self.positions[slot] = pos;
        } else {
            let idx = self.entities.len() as u32;
            self.entities.push(entity);
            self.actor_ids.push(actor_id);
            self.positions.push(pos);
            self.entity_to_idx.insert(entity, idx);
            self.actor_to_idx.insert(actor_id, idx);
            self.grid.insert(idx, new_p);
        }
    }

    /// Incremental O(1) swap-remove for a dead or despawned actor.
    pub fn remove_entity(&mut self, entity: H) -> bool {
        let Some(idx) = self.entity_to_idx.remove(&entity) else {
            return false;
        };
        let slot = idx as usize;
        let old_aid = self.actor_ids[slot];
        let old_p = self.positions[slot].xz().to_array();
        if self.actor_to_idx.get(&old_aid) == Some(&idx) {
            self.actor_to_idx.remove(&old_aid);
        }
        self.grid.remove(idx, old_p);
        let last_idx = (self.entities.len() - 1) as u32;
        self.entities.swap_remove(slot);
        self.actor_ids.swap_remove(slot);
        self.positions.swap_remove(slot);
        if idx != last_idx {
            let moved_entity = self.entities[slot];
            let moved_aid = self.actor_ids[slot];
            let moved_pos = self.positions[slot].xz().to_array();
            self.grid.remove(last_idx, moved_pos);
            self.grid.insert(idx, moved_pos);
            self.entity_to_idx.insert(moved_entity, idx);
            self.actor_to_idx.insert(moved_aid, idx);
        }
        true
    }

    /// Append all living actor entities within `radius` meters (XZ plane) of `center`.
    pub fn query_radius_entities(&self, center: Vec3, radius: f32, out: &mut Vec<H>) {
        out.clear();
        let mut raw = Vec::new();
        self.grid
            .query_radius([center.x, center.z], radius, &mut raw);
        for idx in raw {
            if let Some(&e) = self.entities.get(idx as usize) {
                out.push(e);
            }
        }
    }

    /// Append up to `k` nearest living `(H, dist_sq)` pairs sorted ascending.
    pub fn nearest_entities(&self, center: Vec3, k: usize, out: &mut Vec<(H, f32)>) {
        out.clear();
        let mut raw = Vec::new();
        self.grid.query_knn([center.x, center.z], k, &mut raw);
        for (idx, d2) in raw {
            if let Some(&e) = self.entities.get(idx as usize) {
                out.push((e, d2));
            }
        }
    }

    /// Resolve the living body again after reload or a change of controller.
    pub fn body_of(&self, actor_id: u64) -> Option<H> {
        let slot = *self.actor_to_idx.get(&actor_id)? as usize;
        self.entities.get(slot).copied()
    }

    /// O(1) XZ position lookup for a living actor by `actor_id`.
    pub fn pos_xz_of_actor(&self, actor_id: u64) -> Option<Vec2> {
        self.actor_to_idx
            .get(&actor_id)
            .and_then(|&idx| self.positions.get(idx as usize))
            .map(|p| p.xz())
    }

    /// Zero-alloc radius query returning `(H, actor_id, xz_pos)` via internal scratch buffer.
    pub fn for_each_pos_within_radius<F>(&mut self, center: Vec2, radius: f32, mut f: F)
    where
        F: FnMut(H, u64, Vec2),
    {
        self.grid
            .query_radius([center.x, center.y], radius, &mut self.scratch_ids);
        for &idx in &self.scratch_ids {
            let slot = idx as usize;
            if let (Some(&e), Some(&aid), Some(&p)) = (
                self.entities.get(slot),
                self.actor_ids.get(slot),
                self.positions.get(slot),
            ) {
                f(e, aid, p.xz());
            }
        }
    }

    /// Zero-alloc radius query returning `(H, actor_id)` via internal scratch buffer.
    pub fn for_each_within_radius<F>(&mut self, center: Vec3, radius: f32, mut f: F)
    where
        F: FnMut(H, u64),
    {
        self.grid
            .query_radius([center.x, center.z], radius, &mut self.scratch_ids);
        for &idx in &self.scratch_ids {
            if let (Some(&e), Some(&aid)) = (
                self.entities.get(idx as usize),
                self.actor_ids.get(idx as usize),
            ) {
                f(e, aid);
            }
        }
    }

    /// Zero-alloc k-NN query invoking callback for each nearest `(H, actor_id, dist_sq)`.
    pub fn for_each_nearest<F>(&mut self, center: Vec3, k: usize, mut f: F)
    where
        F: FnMut(H, u64, f32),
    {
        self.grid
            .query_knn([center.x, center.z], k, &mut self.scratch_knn);
        for &(idx, d2) in &self.scratch_knn {
            if let (Some(&e), Some(&aid)) = (
                self.entities.get(idx as usize),
                self.actor_ids.get(idx as usize),
            ) {
                f(e, aid, d2);
            }
        }
    }

    /// Horizontal distance narrows the candidates. Height distinguishes floors.
    pub fn clear(&self, actor: H, at: Vec3, width: f32, height: f32) -> bool {
        self.clear_except(actor, actor, at, width, height)
    }

    /// Two moving bodies vacate both old positions together.
    pub fn clear_except(&self, actor: H, companion: H, at: Vec3, width: f32, height: f32) -> bool {
        if !at.is_finite() {
            return false;
        }
        let others = self
            .grid
            .within_radius(at.xz().to_array(), width)
            .map(|id| id as usize)
            .filter(|&i| self.entities[i] != actor && self.entities[i] != companion)
            .map(|i| self.positions[i]);
        super::movement::clear(at, others, width, height)
    }

    /// Validate both destinations before publishing either.
    pub fn claim_pair(
        &mut self,
        a: (H, u64, Vec3),
        b: (H, u64, Vec3),
        width: f32,
        height: f32,
    ) -> bool {
        if a.0 == b.0
            || a.1 == b.1
            || !super::movement::clear(a.2, [b.2], width, height)
            || !self.clear_except(a.0, b.0, a.2, width, height)
            || !self.clear_except(b.0, a.0, b.2, width, height)
        {
            return false;
        }
        self.upsert(a.0, a.1, a.2);
        self.upsert(b.0, b.1, b.2);
        true
    }

    /// Reject before starting the activity. Publish a position only when
    /// the activity accepts it, under the same exclusive borrow.
    pub fn claim_with<T, E: From<&'static str>>(
        &mut self,
        actor: H,
        id: u64,
        at: Vec3,
        width: f32,
        height: f32,
        accept: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        if !self.clear(actor, at, width, height) {
            return Err("No room here.".into());
        }
        let result = accept()?;
        self.upsert(actor, id, at);
        Ok(result)
    }
}

/// Arriving and choosing a new destination must agree on the body's size.
/// Live positions are body centres. Route points are at the feet.
#[derive(Clone, Copy)]
pub struct StandingRoom {
    pub radius: f32,
    pub height: f32,
    pub spacing: f32,
}

impl StandingRoom {
    pub fn reached(self, feet: Vec3, goal: Vec3) -> bool {
        feet.distance_squared(goal) <= self.radius * self.radius
    }

    /// Bodies already in place need physical clearance. New reservations
    /// leave the extra planning gap used by vacant().
    pub fn fits<H: Copy + Eq + std::hash::Hash>(
        self,
        live: &ActorSpatialIndex<H>,
        actor: H,
        feet: Vec3,
    ) -> bool {
        live.clear(
            actor,
            feet + Vec3::Y * (self.height * 0.5),
            self.radius * 2.0,
            self.height,
        )
    }

    pub fn vacant<H: Copy + Eq + std::hash::Hash>(
        self,
        live: &ActorSpatialIndex<H>,
        actor: H,
        feet: Vec3,
    ) -> bool {
        live.clear(
            actor,
            feet + Vec3::Y * (self.height * 0.5),
            self.spacing,
            self.height,
        )
    }

    pub fn available<H: Copy + Eq + std::hash::Hash>(
        self,
        live: &ActorSpatialIndex<H>,
        plans: &ActorSpatialIndex<H>,
        failures: &super::movement::RouteMemory<H>,
        query: StandingQuery<H>,
    ) -> bool {
        let StandingQuery {
            actor,
            now,
            here,
            goal,
        } = query;
        !self.reached(here, goal)
            && !failures.avoids(actor, goal, now)
            && self.vacant(live, actor, goal)
            && plans.clear(actor, goal, self.spacing, self.height)
    }
}

/// Actor position and target checked against [`StandingRoom`] / [`StandingPlans`].
#[derive(Clone, Copy, Debug)]
pub struct StandingQuery<H> {
    pub actor: H,
    pub now: u64,
    pub here: Vec3,
    pub goal: Vec3,
}

/// A sidestep lasts one steering pass. It must neither displace an errand
/// reservation nor send two walkers to the same gap in a doorway.
pub struct StandingPlans<H> {
    goals: ActorSpatialIndex<H>,
    steps: ActorSpatialIndex<H>,
}

impl<H: Copy + Eq + std::hash::Hash> Default for StandingPlans<H> {
    fn default() -> Self {
        Self {
            goals: Default::default(),
            steps: Default::default(),
        }
    }
}

impl<H: Copy + Eq + std::hash::Hash> StandingPlans<H> {
    pub fn rebuild_from_iter(&mut self, goals: impl IntoIterator<Item = (H, u64, Vec3)>) {
        self.goals.rebuild_from_iter(goals);
    }

    pub fn upsert(&mut self, actor: H, id: u64, goal: Vec3) {
        self.goals.upsert(actor, id, goal);
    }

    pub fn release(&mut self, actor: H) {
        self.goals.remove_entity(actor);
        self.steps.remove_entity(actor);
    }

    pub fn begin_steering(&mut self) {
        if !self.steps.is_empty() {
            self.steps.rebuild_from_iter(std::iter::empty());
        }
    }

    pub fn free(
        &self,
        room: StandingRoom,
        live: &ActorSpatialIndex<H>,
        failures: &super::movement::RouteMemory<H>,
        query: StandingQuery<H>,
    ) -> bool {
        // Steering is rebuilt in actor order. Never let last tick's temporary
        // gap influence a new trip, including the first decision after load.
        room.available(live, &self.goals, failures, query)
    }

    /// A person already in service range need not walk away and come back.
    /// Other positions still require a free approach and a planning gap.
    pub fn can_wait(
        &self,
        room: StandingRoom,
        live: &ActorSpatialIndex<H>,
        failures: &super::movement::RouteMemory<H>,
        query: StandingQuery<H>,
    ) -> bool {
        if query.here == query.goal {
            room.fits(live, query.actor, query.here)
        } else {
            self.free(room, live, failures, query)
        }
    }

    pub fn step(
        &mut self,
        room: StandingRoom,
        live: &ActorSpatialIndex<H>,
        failures: &super::movement::RouteMemory<H>,
        id: u64,
        query: StandingQuery<H>,
    ) -> bool {
        if !self.free(room, live, failures, query)
            || !self
                .steps
                .clear(query.actor, query.goal, room.spacing, room.height)
        {
            return false;
        }
        self.steps.upsert(query.actor, id, query.goal);
        true
    }
}

/// Bitflag kinds for XZ spatial occupancy and clearance checks.
pub struct FootprintKind;

impl FootprintKind {
    pub const BUILDING: u8 = 1;
    pub const DOOR_APRON: u8 = 2;
    pub const ROAD: u8 = 4;
    pub const TRAM_CORRIDOR: u8 = 8;
    pub const STATION: u8 = 16;
    pub const VEHICLE: u8 = 32;
    pub const PROP: u8 = 64;
    pub const FURNITURE: u8 = 1 << 6;
    pub const DRIVEWAY: u8 = 1 << 7;
}

/// Axis-aligned XZ half-extents enclosing a box of `(half_x, half_z)` rotated by `yaw`.
pub fn oriented_half_extents(half_x: f32, half_z: f32, yaw: f32) -> Vec2 {
    let hx = if half_x.is_finite() {
        half_x.abs()
    } else {
        0.0
    };
    let hz = if half_z.is_finite() {
        half_z.abs()
    } else {
        0.0
    };
    let (s, c) = if yaw.is_finite() {
        yaw.sin_cos()
    } else {
        (0.0, 1.0)
    };
    let ca = c.abs();
    let sa = s.abs();
    Vec2::new(hx * ca + hz * sa, hx * sa + hz * ca)
}

/// Axis-aligned XZ occupancy rectangle tagged with a `FootprintKind` bitmask.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FootprintRect {
    pub kind: u8,
    pub min_x: f32,
    pub min_z: f32,
    pub max_x: f32,
    pub max_z: f32,
}

impl FootprintRect {
    fn overlaps_bounds(self, min_x: f32, min_z: f32, max_x: f32, max_z: f32) -> bool {
        self.min_x < max_x && self.max_x > min_x && self.min_z < max_z && self.max_z > min_z
    }

    fn overlaps(self, other: Self) -> bool {
        self.overlaps_bounds(other.min_x, other.min_z, other.max_x, other.max_z)
    }
}

/// Spatial occupancy and clearance authority for static buildings, aprons,
/// corridors, stations, vehicles, and props.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorldFootprints {
    rects: Vec<FootprintRect>,
}

impl WorldFootprints {
    pub fn clear(&mut self) {
        self.rects.clear();
    }

    pub fn len(&self) -> usize {
        self.rects.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rects.is_empty()
    }

    pub fn reserve(&mut self, rect: FootprintRect) {
        if !rect.min_x.is_finite()
            || !rect.min_z.is_finite()
            || !rect.max_x.is_finite()
            || !rect.max_z.is_finite()
        {
            return;
        }
        self.rects.push(FootprintRect {
            kind: rect.kind,
            min_x: rect.min_x.min(rect.max_x),
            min_z: rect.min_z.min(rect.max_z),
            max_x: rect.min_x.max(rect.max_x),
            max_z: rect.min_z.max(rect.max_z),
        });
    }

    pub fn reserve_center(&mut self, kind: u8, center: Vec2, half_extents: Vec2) {
        if !center.is_finite() || !half_extents.is_finite() {
            return;
        }
        let hx = half_extents.x.abs();
        let hz = half_extents.y.abs();
        self.rects.push(FootprintRect {
            kind,
            min_x: center.x - hx,
            min_z: center.y - hz,
            max_x: center.x + hx,
            max_z: center.y + hz,
        });
    }

    pub fn is_clear(
        &self,
        center: Vec2,
        half_extents: Vec2,
        margin: f32,
        blocked_mask: u8,
    ) -> bool {
        if !center.is_finite() || !half_extents.is_finite() || !margin.is_finite() {
            return false;
        }
        let pad = margin.max(0.0);
        let hx = half_extents.x.abs() + pad;
        let hz = half_extents.y.abs() + pad;
        let min_x = center.x - hx;
        let max_x = center.x + hx;
        let min_z = center.y - hz;
        let max_z = center.y + hz;
        !self
            .rects
            .iter()
            .any(|r| (r.kind & blocked_mask) != 0 && r.overlaps_bounds(min_x, min_z, max_x, max_z))
    }

    /// Deterministically find the nearest clear XZ center: tries `preferred` first,
    /// then steps along normalized `forward` in `0.75 m` increments up to `max_radius`,
    /// then searches spiral rings `r = 1.5, 3.0, ..., max_radius` at 16 fixed angles
    /// relative to `forward`.
    pub fn find_clear_spot(
        &self,
        preferred: Vec2,
        forward: Vec2,
        half_extents: Vec2,
        margin: f32,
        max_radius: f32,
        blocked_mask: u8,
    ) -> Option<Vec2> {
        if !preferred.is_finite()
            || !half_extents.is_finite()
            || !margin.is_finite()
            || !max_radius.is_finite()
            || max_radius < 0.0
        {
            return None;
        }
        if self.is_clear(preferred, half_extents, margin, blocked_mask) {
            return Some(preferred);
        }
        let fwd = if forward.is_finite() && forward.length_squared() > 1e-8 {
            forward.normalize()
        } else {
            Vec2::new(0.0, 1.0)
        };
        const FWD_STEP: f32 = 0.75;
        let mut dist = FWD_STEP;
        while dist <= max_radius + 1e-4 {
            let candidate = preferred + fwd * dist.min(max_radius);
            if self.is_clear(candidate, half_extents, margin, blocked_mask) {
                return Some(candidate);
            }
            dist += FWD_STEP;
        }
        let right = Vec2::new(-fwd.y, fwd.x);
        const RING_STEP: f32 = 1.5;
        const ANGLES_16: [i32; 16] = [0, 1, -1, 2, -2, 3, -3, 4, -4, 5, -5, 6, -6, 7, -7, 8];
        let mut r = RING_STEP;
        while r <= max_radius + 1e-4 {
            let rad = r.min(max_radius);
            for &step in &ANGLES_16 {
                let angle = (step as f32) * (std::f32::consts::TAU / 16.0);
                let (s, c) = angle.sin_cos();
                let dir = fwd * c + right * s;
                let candidate = preferred + dir * rad;
                if self.is_clear(candidate, half_extents, margin, blocked_mask) {
                    return Some(candidate);
                }
            }
            r += RING_STEP;
        }
        None
    }

    /// Find the nearest clear spot and immediately reserve it under `own_kind`.
    #[allow(clippy::too_many_arguments)]
    pub fn place_and_reserve(
        &mut self,
        own_kind: u8,
        preferred: Vec2,
        forward: Vec2,
        half_extents: Vec2,
        margin: f32,
        max_radius: f32,
        blocked_mask: u8,
    ) -> Option<Vec2> {
        let spot = self.find_clear_spot(
            preferred,
            forward,
            half_extents,
            margin,
            max_radius,
            blocked_mask,
        )?;
        self.reserve_center(own_kind, spot, half_extents);
        Some(spot)
    }

    /// Probe cardinal and diagonal offsets around `anchor` and return the first clear spot,
    /// falling back to `anchor + Vec2::new(anchor_half.x + actor_half.x + margin, 0.0)`.
    pub fn place_beside(
        &self,
        anchor: Vec2,
        anchor_half: Vec2,
        actor_half: Vec2,
        margin: f32,
        blocked_mask: u8,
    ) -> Vec2 {
        let pad = margin.max(0.0);
        let dx = anchor_half.x.abs() + actor_half.x.abs() + pad;
        let dz = anchor_half.y.abs() + actor_half.y.abs() + pad;
        let fallback = anchor + Vec2::new(dx, 0.0);
        if !anchor.is_finite()
            || !anchor_half.is_finite()
            || !actor_half.is_finite()
            || !margin.is_finite()
        {
            return fallback;
        }
        let offsets = [
            Vec2::new(dx, 0.0),
            Vec2::new(-dx, 0.0),
            Vec2::new(0.0, dz),
            Vec2::new(0.0, -dz),
            Vec2::new(dx, dz),
            Vec2::new(-dx, dz),
            Vec2::new(dx, -dz),
            Vec2::new(-dx, -dz),
        ];
        for offset in offsets {
            let candidate = anchor + offset;
            if self.is_clear(candidate, actor_half, 0.0, blocked_mask) {
                return candidate;
            }
        }
        fallback
    }

    /// Count unordered pairs of reserved footprints that overlap and match
    /// `(a_mask, b_mask)` in either order.
    pub fn overlap_count(&self, a_mask: u8, b_mask: u8) -> usize {
        if a_mask == 0 || b_mask == 0 {
            return 0;
        }
        let mut count = 0usize;
        for (i, &a) in self.rects.iter().enumerate() {
            for &b in &self.rects[(i + 1)..] {
                let matches = ((a.kind & a_mask) != 0 && (b.kind & b_mask) != 0)
                    || ((a.kind & b_mask) != 0 && (b.kind & a_mask) != 0);
                if matches && a.overlaps(b) {
                    count += 1;
                }
            }
        }
        count
    }
}

/// Physical mounting contract for world props, fixtures, and interactable devices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum MountKind {
    FloorFlat,
    FloorUpright,
    WallMounted,
    CeilingMounted,
    Attached,
}

/// Canonical physical contract for a placeable/interactable entity:
/// asset model id, mount orientation, XZ half-extents, interaction radius, and look requirement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhysicalSpec {
    pub model: &'static str,
    pub mount: MountKind,
    pub half_extents: [f32; 2],
    pub interaction_radius: f32,
    pub requires_look: bool,
}

impl PhysicalSpec {
    /// Expected X-axis pitch in radians for this mount contract.
    ///
    /// Orientation contract:
    /// - `FloorFlat`: rests horizontally on the floor (`0.0` rad pitch).
    /// - `FloorUpright`: stands vertically on the floor (`0.0` rad pitch; authored Y-up).
    /// - `WallMounted`: flush against a vertical wall (`0.0` rad pitch; wall normal set by yaw).
    /// - `CeilingMounted`: suspended from a ceiling (`0.0` rad pitch; authored hanging).
    /// - `Attached`: mounted to a parent anchor (`0.0` rad local pitch).
    pub const fn expected_pitch_rad(&self) -> f32 {
        match self.mount {
            MountKind::FloorFlat
            | MountKind::FloorUpright
            | MountKind::WallMounted
            | MountKind::CeilingMounted
            | MountKind::Attached => 0.0,
        }
    }

    /// Build the axis-aligned XZ `FootprintRect` centered at `(cx, cz)` with `FootprintKind` bitmask `kind`.
    pub fn footprint_rect(&self, cx: f32, cz: f32, kind: u8) -> FootprintRect {
        let hx = self.half_extents[0].abs();
        let hz = self.half_extents[1].abs();
        FootprintRect {
            kind,
            min_x: cx - hx,
            min_z: cz - hz,
            max_x: cx + hx,
            max_z: cz + hz,
        }
    }

    /// True when placing this spec at `(cx, cz)` does not overlap any footprint matching `kind` (`FootprintKind` mask).
    pub fn validate_placement(
        &self,
        footprints: &WorldFootprints,
        cx: f32,
        cz: f32,
        kind: u8,
    ) -> bool {
        if !cx.is_finite()
            || !cz.is_finite()
            || !self.half_extents[0].is_finite()
            || !self.half_extents[1].is_finite()
        {
            return false;
        }
        footprints.is_clear(
            Vec2::new(cx, cz),
            Vec2::new(self.half_extents[0].abs(), self.half_extents[1].abs()),
            0.0,
            kind,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_clear_spot_moves_overlapping_fire_engine_onto_front_apron() {
        let mut footprints = WorldFootprints::default();
        assert!(footprints.is_empty());

        // Fire Station building footprint spanning x in [-8, 8], z in [-6, 6].
        footprints.reserve(FootprintRect {
            kind: FootprintKind::BUILDING,
            min_x: -8.0,
            min_z: -6.0,
            max_x: 8.0,
            max_z: 6.0,
        });
        assert_eq!(footprints.len(), 1);

        // Fire Engine parked inside the front wall, facing +Z onto the apron.
        let preferred = Vec2::new(0.0, 5.0);
        let forward = Vec2::new(0.0, 1.0);
        let half_extents = Vec2::new(1.5, 3.0);
        let margin = 0.5;
        assert!(!footprints.is_clear(preferred, half_extents, margin, FootprintKind::BUILDING));

        let Some(clear_spot) = footprints.find_clear_spot(
            preferred,
            forward,
            half_extents,
            margin,
            12.0,
            FootprintKind::BUILDING,
        ) else {
            panic!("expected a clear apron spot in front of the fire station");
        };

        // Moved cleanly forward along +Z beyond the building wall + half-length + margin (6.0 + 3.0 + 0.5 = 9.5).
        assert!((clear_spot.x - preferred.x).abs() < 1e-4);
        assert!(clear_spot.y >= 9.5 - 1e-4);
        assert!(footprints.is_clear(clear_spot, half_extents, margin, FootprintKind::BUILDING));

        footprints.reserve_center(FootprintKind::VEHICLE, clear_spot, half_extents);
        assert_eq!(
            footprints.overlap_count(FootprintKind::BUILDING, FootprintKind::VEHICLE),
            0
        );
    }

    #[test]
    fn physical_spec_pitch_and_footprint_rect_are_deterministic() {
        for mount in [
            MountKind::FloorFlat,
            MountKind::FloorUpright,
            MountKind::WallMounted,
            MountKind::CeilingMounted,
            MountKind::Attached,
        ] {
            let spec = PhysicalSpec {
                model: "kiosk_terminal",
                mount,
                half_extents: [0.75, 0.5],
                interaction_radius: 2.5,
                requires_look: true,
            };
            assert_eq!(spec.expected_pitch_rad(), 0.0);
            let rect = spec.footprint_rect(10.0, -4.0, FootprintKind::PROP);
            assert_eq!(
                rect,
                FootprintRect {
                    kind: FootprintKind::PROP,
                    min_x: 9.25,
                    min_z: -4.5,
                    max_x: 10.75,
                    max_z: -3.5,
                }
            );
        }
    }

    #[test]
    fn physical_spec_validate_placement_detects_overlap_and_clears_open_space() {
        let mut footprints = WorldFootprints::default();
        footprints.reserve(FootprintRect {
            kind: FootprintKind::BUILDING,
            min_x: -4.0,
            min_z: -4.0,
            max_x: 4.0,
            max_z: 4.0,
        });

        let bench = PhysicalSpec {
            model: "plaza_bench",
            mount: MountKind::FloorUpright,
            half_extents: [1.0, 0.5],
            interaction_radius: 2.2,
            requires_look: false,
        };

        assert!(!bench.validate_placement(&footprints, 3.5, 0.0, FootprintKind::BUILDING));
        assert!(bench.validate_placement(&footprints, 3.5, 0.0, FootprintKind::PROP));
        assert!(bench.validate_placement(&footprints, 6.0, 0.0, FootprintKind::BUILDING));
        assert!(!bench.validate_placement(&footprints, f32::NAN, 0.0, FootprintKind::BUILDING));
    }

    #[test]
    fn oriented_half_extents_rotates_box_bounds() {
        let unrotated = oriented_half_extents(2.0, 1.0, 0.0);
        assert!((unrotated.x - 2.0).abs() < 1e-5 && (unrotated.y - 1.0).abs() < 1e-5);

        let quarter = oriented_half_extents(2.0, 1.0, std::f32::consts::FRAC_PI_2);
        assert!((quarter.x - 1.0).abs() < 1e-5 && (quarter.y - 2.0).abs() < 1e-5);
    }

    #[test]
    fn place_and_reserve_prevents_subsequent_overlap() {
        let mut footprints = WorldFootprints::default();
        let half = Vec2::new(1.0, 1.0);
        let first = footprints
            .place_and_reserve(
                FootprintKind::FURNITURE,
                Vec2::ZERO,
                Vec2::X,
                half,
                0.2,
                8.0,
                FootprintKind::FURNITURE,
            )
            .expect("first placement");
        assert_eq!(first, Vec2::ZERO);

        let second = footprints
            .place_and_reserve(
                FootprintKind::FURNITURE,
                Vec2::ZERO,
                Vec2::X,
                half,
                0.2,
                8.0,
                FootprintKind::FURNITURE,
            )
            .expect("second placement");
        assert!(second.distance(first) >= 2.2 - 1e-4);
        assert_eq!(
            footprints.overlap_count(FootprintKind::FURNITURE, FootprintKind::FURNITURE),
            0
        );
    }

    #[test]
    fn place_beside_avoids_anchor_and_nearby_obstacles() {
        let mut footprints = WorldFootprints::default();
        let anchor = Vec2::new(4.0, 4.0);
        let bed_half = Vec2::new(0.55, 1.05);
        let actor_half = Vec2::new(0.40, 0.40);
        footprints.reserve_center(FootprintKind::FURNITURE, anchor, bed_half);
        // Block the default +X side so place_beside chooses another cardinal side.
        footprints.reserve_center(
            FootprintKind::FURNITURE,
            anchor + Vec2::new(1.2, 0.0),
            Vec2::new(0.5, 0.5),
        );

        let spot =
            footprints.place_beside(anchor, bed_half, actor_half, 0.25, FootprintKind::FURNITURE);
        assert!(footprints.is_clear(spot, actor_half, 0.0, FootprintKind::FURNITURE));
        assert!(
            spot.x < anchor.x,
            "expected -X side when +X is blocked, got {spot:?}"
        );
    }
}
