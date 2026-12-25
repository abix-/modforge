//! The structure vocabulary: buildings as DATA. A StructureDef is
//! rooms (with openings and stairs), furniture, and lights; plain
//! glam math and rgb colors, no engine types. Hand-authoring and
//! generation produce the same shape.
//!
//! Consumers own the spawner (the binder): topside turns a def into
//! Bevy entities; a mod would call its host game's build functions.
//! The relation rules live here in [`validate`] so every consumer
//! and every generator shares one idea of a legal building.
//!
//! Coordinates are structure-local: y up, north = negative z. Each
//! room carries its own origin (center of its floor).

use glam::{Vec2, Vec3};

use crate::combat::{Health, Hit, HitResult, Protection, resolve_hit};

/// Plain linear rgb triplet; consumers convert to their engine's
/// color type.
pub type Rgb = [f32; 3];

#[derive(Clone, Copy, PartialEq, Debug, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    North,
    South,
    East,
    West,
}

impl Side {
    /// Unit vector pointing out of a room through this side.
    pub fn outward(self) -> Vec3 {
        match self {
            Side::North => Vec3::NEG_Z,
            Side::South => Vec3::Z,
            Side::East => Vec3::X,
            Side::West => Vec3::NEG_X,
        }
    }
}

/// A gap in one wall. `offset` runs along the wall from its center
/// (+x on north/south walls, +z on east/west walls). `sill` lifts
/// the gap's bottom above the room floor (a solid panel fills the
/// wall below it); 0 is a floor-level doorway. With `door`, a
/// hinged door fills the gap; without, it stays open.
///
/// Rule for connected rooms: BOTH rooms author the matching opening
/// in their facing walls.
#[derive(Clone, Debug, PartialEq)]
pub struct Opening {
    pub side: Side,
    pub offset: f32,
    pub width: f32,
    pub sill: f32,
    pub door: bool,
}

/// One rectangular room at its own origin: interior size (x width,
/// y height, z length), wall thickness, openings. `floor` and
/// `ceiling` are skipped when another room's slab already covers
/// that face (a stacked room's floor is the room-below's ceiling).
#[derive(Clone, Debug, PartialEq)]
pub struct RoomDef {
    pub origin: Vec3,
    pub interior: Vec3,
    pub wall_thickness: f32,
    pub openings: Vec<Opening>,
    pub floor: bool,
    pub ceiling: bool,
}

/// A straight solid staircase: starts at `base` (floor level,
/// center of the bottom edge), ascends toward `side`, climbing
/// `rise`, with a flat `landing` run at the top. Rule: leave flat
/// approach room in front of the base; stairs must never end at a
/// wall.
#[derive(Clone, Debug, PartialEq)]
pub struct StairDef {
    pub base: Vec3,
    pub side: Side,
    pub width: f32,
    pub rise: f32,
    pub landing: f32,
}

/// A hatch: a door lying in a floor over a way down (topside: the
/// player's room's door in the bunker you start in, lying in the surface
/// room's floor over the stairs). Its hole is whole tiles in the floor of
/// the level at `level`: `min` its first tile (structure local x, z) and
/// `size` how many tiles across x and z. It turns up on its `hinge` edge.
#[derive(Clone, Debug, PartialEq)]
pub struct Hatch {
    pub level: f32,
    pub min: (i32, i32),
    pub size: (i32, i32),
    pub hinge: Side,
}

impl Hatch {
    /// The tiles of its hole.
    pub fn tiles(&self) -> Vec<(i32, i32)> {
        let (x0, z0) = self.min;
        (z0..z0 + self.size.1)
            .flat_map(|z| (x0..x0 + self.size.0).map(move |x| (x, z)))
            .collect()
    }

    /// Its hinge edge, structure local on the ground: its two ends, and the
    /// way across the hole from it (a unit step) with how far that is.
    pub fn hinge_edge(&self) -> ([Vec2; 2], Vec2, f32) {
        let lo = Vec2::new(self.min.0 as f32, self.min.1 as f32);
        let hi = lo + Vec2::new(self.size.0 as f32, self.size.1 as f32);
        match self.hinge {
            Side::East => (
                [Vec2::new(hi.x, lo.y), Vec2::new(hi.x, hi.y)],
                Vec2::NEG_X,
                hi.x - lo.x,
            ),
            Side::West => (
                [Vec2::new(lo.x, lo.y), Vec2::new(lo.x, hi.y)],
                Vec2::X,
                hi.x - lo.x,
            ),
            Side::South => (
                [Vec2::new(lo.x, hi.y), Vec2::new(hi.x, hi.y)],
                Vec2::NEG_Y,
                hi.y - lo.y,
            ),
            Side::North => (
                [Vec2::new(lo.x, lo.y), Vec2::new(hi.x, lo.y)],
                Vec2::Y,
                hi.y - lo.y,
            ),
        }
    }
}

/// A solid block: furniture, a crate, any obstacle. Collides.
#[derive(Clone, Debug, PartialEq)]
pub struct SolidDef {
    pub center: Vec3,
    pub size: Vec3,
    pub color: Rgb,
    /// The model it is drawn as (a couch, a stove), made to its size; none
    /// is the plain block, stretched to it.
    pub model: Option<String>,
    /// Turn about the up axis (Y), radians, so a +Z front faces into the room.
    pub yaw: f32,
}

/// Compute Bevy Y-up yaw so a model whose front is +Z faces inward from the
/// nearest room wall, then rotated by `quarters` quarter-turns (each turn
/// subtracts FRAC_PI_2 to match `turned()`).
pub fn inward_wall_yaw(offset_in_room: Vec2, room_size: Vec2, quarters: u32) -> f32 {
    let dx_margin = (room_size.x * 0.5 - offset_in_room.x.abs()).max(0.0);
    let dz_margin = (room_size.y * 0.5 - offset_in_room.y.abs()).max(0.0);
    let inward = if dx_margin < dz_margin {
        if offset_in_room.x >= 0.0 {
            Vec2::new(-1.0, 0.0)
        } else {
            Vec2::new(1.0, 0.0)
        }
    } else if offset_in_room.y >= 0.0 {
        Vec2::new(0.0, -1.0)
    } else {
        Vec2::new(0.0, 1.0)
    };
    inward.x.atan2(inward.y) - (quarters % 4) as f32 * std::f32::consts::FRAC_PI_2
}

#[derive(Clone, Debug, PartialEq)]
pub struct LightDef {
    pub position: Vec3,
    pub color: Rgb,
    pub intensity: f32,
}

/// One placed part of a CAPTURED structure: an opaque host-game
/// asset plus where it sits relative to the structure origin.
///
/// Authored structures describe themselves as rooms; a structure
/// captured out of a running game cannot, because its buildings
/// are prefab meshes with no room data to read. Both are still
/// structures: one coherent thing you place in the world. The
/// consumer's spawner resolves `class` and `asset` however its
/// host game names things (a UE class name and a mesh name, a
/// prefab id, a blueprint path).
///
/// Offsets follow the structure convention: y up, north = -z.
/// Consumers on z-up engines convert in their binder.
#[derive(Clone, Debug, PartialEq)]
pub struct PartDef {
    /// What to spawn, in the host game's naming.
    pub class: String,
    /// A second identity for classes that are a shell around an
    /// asset (a static mesh actor and the mesh it carries).
    pub asset: Option<String>,
    pub offset: Vec3,
    /// Turn about the up axis, radians.
    pub yaw: f32,
    /// Tilt, radians. Roofs and ramps need it; most scenery is 0.
    pub pitch: f32,
    pub roll: f32,
    pub scale: f32,
    /// Half-size of the part's own geometry in its local axes,
    /// metres. `Vec3::ZERO` when the host could not measure it.
    /// This is what makes a part more than a name: with it, a
    /// part is a box in space and its role can be read off its
    /// proportions.
    pub extent: Vec3,
    /// The middle of that geometry, measured from the point the
    /// part is placed at, metres.
    ///
    /// A size on its own cannot say where a part's faces are: a
    /// floor tile is placed at a corner and a beam at the middle
    /// of its base, so two parts of the same size sit differently.
    /// The faces run from `pivot - extent` to `pivot + extent`,
    /// which is how two placed parts are told to be touching.
    pub pivot: Vec3,
}

/// What a part is, judged by its proportions alone. No names, no
/// per-game knowledge: a thin tall wide box is a wall whatever
/// the game calls it.
///
/// Read in the structure convention (y up), so "flat" means small
/// in y and "thin" means small in one horizontal axis.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PartShape {
    /// Flat and wide: floors, ceilings, road slabs, platforms.
    Slab,
    /// Thin in one horizontal axis, long and tall: walls, fences.
    Panel,
    /// Narrow in both horizontal axes, tall: posts, pillars, poles.
    Post,
    /// Long in one horizontal axis, small in the other two: beams,
    /// pipes, rails.
    Beam,
    /// Roughly equal in all three: crates, rocks, machinery.
    Block,
    /// Too small to be architecture: clutter and props.
    Clutter,
    /// No measurement available.
    Unknown,
}

/// Anything smaller than this in every axis is clutter, not
/// architecture. Metres (half-extent).
const CLUTTER_HALF_SIZE: f32 = 0.35;

/// Classify a part by the proportions of its box.
///
/// The thresholds are ratios, not sizes, so the same rules read a
/// garden fence and a factory wall the same way.
pub fn classify(extent: Vec3) -> PartShape {
    let (x, y, z) = (extent.x.abs(), extent.y.abs(), extent.z.abs());
    if x <= 0.0 && y <= 0.0 && z <= 0.0 {
        return PartShape::Unknown;
    }
    if x < CLUTTER_HALF_SIZE && y < CLUTTER_HALF_SIZE && z < CLUTTER_HALF_SIZE {
        return PartShape::Clutter;
    }
    let horizontal_max = x.max(z);
    let horizontal_min = x.min(z);
    // Flat: height is a small fraction of the ground span.
    if y * 4.0 < horizontal_max && horizontal_min * 3.0 > horizontal_max {
        return PartShape::Slab;
    }
    // Thin in one horizontal axis but tall and long: a panel.
    if horizontal_min * 4.0 < horizontal_max && y * 2.0 > horizontal_max {
        return PartShape::Panel;
    }
    // Narrow footprint, tall: a post.
    if y > horizontal_max * 2.0 {
        return PartShape::Post;
    }
    // Long and slender horizontally: a beam.
    if horizontal_max > horizontal_min * 4.0 && horizontal_max > y * 2.0 {
        return PartShape::Beam;
    }
    PartShape::Block
}

impl PartDef {
    /// This part's shape, from its measured extent.
    pub fn shape(&self) -> PartShape {
        classify(self.extent * self.scale.abs())
    }

    /// Where this part ends up when its whole set is placed at
    /// `origin` and turned by `turn` radians about the up axis.
    ///
    /// Returns the position and the part's own facing, both
    /// already turned. A set of parts keeps its shape because
    /// every offset turns by the same angle and every facing
    /// gains it.
    ///
    /// Offsets are stored relative to the set's middle, which is
    /// what lets a captured or authored set be put down anywhere.
    /// Doing this by hand per consumer is how one caller ends up
    /// turning the offsets but forgetting the facings, and the
    /// walls face outward.
    pub fn placed_at(&self, origin: Vec3, turn: f32) -> (Vec3, f32) {
        let (s, c) = turn.sin_cos();
        let o = self.offset;
        (
            Vec3::new(
                origin.x + o.x * c - o.z * s,
                origin.y + o.y,
                origin.z + o.x * s + o.z * c,
            ),
            self.yaw + turn,
        )
    }

    /// World-space half-extent ignoring tilt: the box a part
    /// occupies on the ground, with yaw applied.
    pub fn ground_half_size(&self) -> (f32, f32) {
        let e = self.extent * self.scale.abs();
        let (s, c) = self.yaw.sin_cos();
        (
            (e.x * c).abs() + (e.z * s).abs(),
            (e.x * s).abs() + (e.z * c).abs(),
        )
    }
}

/// Cut a loose heap of parts into groups that stand together.
///
/// A level read as parts is one flat list: a building, its
/// fence, the junk pile beside it, and a rock forty metres away,
/// all mixed. Things that belong together are near each other, so
/// grouping by distance recovers them without knowing anything
/// about the game.
///
/// `radius` is how far apart two parts can be and still count as
/// one thing, in metres on the ground plane. Height is ignored:
/// an upper floor belongs with the floor beneath it.
///
/// Groups smaller than `min` are noise and are dropped. Over
/// `max` only the seed is dropped and the rest are reconsidered,
/// so a dense area yields several smaller things rather than
/// nothing at all.
///
/// Each group comes back re-centred on its own middle, with its
/// lowest point at y = 0, so it can be placed anywhere and turned
/// about a sensible pivot.
pub fn group_nearby(parts: &[PartDef], radius: f32, min: usize, max: usize) -> Vec<Vec<PartDef>> {
    let mut taken = fixedbitset::FixedBitSet::with_capacity(parts.len());
    let mut out = Vec::new();
    for i in 0..parts.len() {
        if taken.contains(i) {
            continue;
        }
        let seed = &parts[i];
        let mut members: Vec<usize> = Vec::new();
        for (j, other) in parts.iter().enumerate() {
            if taken.contains(j) {
                continue;
            }
            let dx = other.offset.x - seed.offset.x;
            let dz = other.offset.z - seed.offset.z;
            if dx * dx + dz * dz <= radius * radius {
                members.push(j);
            }
            if members.len() > max {
                break;
            }
        }
        if members.len() < min || members.len() > max {
            // Mark only the seed: the others may still group with
            // something else.
            taken.insert(i);
            continue;
        }
        let n = members.len() as f32;
        // Their middle on the ground and their lowest point, in one pass.
        let (sx, sz, base_y) =
            members
                .iter()
                .fold((0.0f32, 0.0f32, f32::MAX), |(sx, sz, y), &j| {
                    let at = parts[j].offset;
                    (sx + at.x, sz + at.z, y.min(at.y))
                });
        let (cx, cz) = (sx / n, sz / n);
        // Each moved to the group's own frame, and taken.
        let mut group = Vec::with_capacity(members.len());
        for &j in &members {
            group.push(PartDef {
                offset: parts[j].offset - Vec3::new(cx, base_y, cz),
                ..parts[j].clone()
            });
            taken.insert(j);
        }
        out.push(group);
    }
    out
}

/// Turn a heap of loose parts into named structures.
///
/// [`group_nearby`] with the naming and colouring done, which is
/// what a caller wants when capturing a place: it has a source
/// name and a palette, not a pile of groups.
pub fn capture(
    source: &str,
    parts: &[PartDef],
    radius: f32,
    min: usize,
    max: usize,
    wall_color: Rgb,
    floor_color: Rgb,
) -> Vec<StructureDef> {
    group_nearby(parts, radius, min, max)
        .into_iter()
        .map(|group| StructureDef {
            name: source.to_string(),
            wall_color,
            floor_color,
            rooms: Vec::new(),
            stairs: Vec::new(),
            hatches: Vec::new(),
            furniture: Vec::new(),
            lights: Vec::new(),
            parts: group,
        })
        .collect()
}

/// A collection of structures to draw from.
///
/// Holds a bounded number and forgets the oldest beyond that, so
/// a long session cannot grow it without limit. Drawing is with
/// replacement: the same structure can appear twice in one draw,
/// which is what makes a row of similar buildings possible.
#[derive(Default, Clone)]
pub struct Library {
    items: Vec<StructureDef>,
    cap: usize,
}

impl Library {
    pub fn new(cap: usize) -> Self {
        Self {
            items: Vec::new(),
            cap,
        }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Add a structure, dropping the oldest if that would go over
    /// the cap.
    pub fn add(&mut self, s: StructureDef) {
        if self.cap == 0 {
            return;
        }
        self.items.push(s);
        while self.items.len() > self.cap {
            self.items.remove(0);
        }
    }

    /// What the library currently holds, oldest first. For
    /// reporting what has been collected; drawing from it is
    /// [`draw`].
    ///
    /// [`draw`]: Library::draw
    pub fn items(&self) -> &[StructureDef] {
        &self.items
    }

    /// Keep the `n` biggest of `structures` and discard the rest.
    ///
    /// Biggest by part count: a capture of one place yields both
    /// a building and the litter around it, and the building is
    /// the part worth keeping.
    pub fn add_best(&mut self, mut structures: Vec<StructureDef>, n: usize) -> usize {
        structures.sort_by_key(|s| std::cmp::Reverse(s.parts.len()));
        structures.truncate(n);
        let kept = structures.len();
        for s in structures {
            self.add(s);
        }
        kept
    }

    /// Draw somewhere between `lo` and `hi` at random.
    pub fn draw_between(&self, lo: usize, hi: usize) -> Vec<StructureDef> {
        let hi = hi.max(lo);
        self.draw(lo + fastrand::usize(0..=(hi - lo)))
    }

    /// Draw `n` at random, with replacement. Empty when the
    /// library is empty.
    pub fn draw(&self, n: usize) -> Vec<StructureDef> {
        if self.items.is_empty() {
            return Vec::new();
        }
        (0..n)
            .map(|_| self.items[fastrand::usize(0..self.items.len())].clone())
            .collect()
    }
}

/// A whole building as data. `wall_color` paints walls, ceilings,
/// and stairs; `floor_color` the floor slabs.
///
/// A structure is authored (rooms, stairs, furniture, lights) or
/// captured (`parts`, lifted from a running game), or both. The
/// generic machinery (footprints, arrangement, monuments) works
/// over either, so a game that cannot author rooms still gets
/// generated places.
#[derive(Clone, Debug, PartialEq)]
pub struct StructureDef {
    pub name: String,
    pub wall_color: Rgb,
    pub floor_color: Rgb,
    pub rooms: Vec<RoomDef>,
    pub stairs: Vec<StairDef>,
    /// Doors lying in its floors over the ways down.
    pub hatches: Vec<Hatch>,
    pub furniture: Vec<SolidDef>,
    pub lights: Vec<LightDef>,
    /// Captured parts. Empty for authored structures.
    pub parts: Vec<PartDef>,
}

/// The bare concrete every hand-authored building used before
/// colours were data.
pub const CONCRETE_WALL: Rgb = [0.45, 0.45, 0.47];
pub const CONCRETE_FLOOR: Rgb = [0.35, 0.35, 0.36];

/// Axis-aligned box, the shared geometry primitive for interiors,
/// colliders, and walkable surfaces.
#[derive(Clone, Copy, Debug)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub fn from_center_size(center: Vec3, size: Vec3) -> Self {
        Self {
            min: center - size / 2.0,
            max: center + size / 2.0,
        }
    }

    pub fn overlaps(&self, other: &Aabb) -> bool {
        self.min.x < other.max.x
            && self.max.x > other.min.x
            && self.min.y < other.max.y
            && self.max.y > other.min.y
            && self.min.z < other.max.z
            && self.max.z > other.min.z
    }
}

pub fn room_interior_aabb(room: &RoomDef) -> Aabb {
    Aabb {
        min: room.origin - Vec3::new(room.interior.x / 2.0, 0.0, room.interior.z / 2.0),
        max: room.origin
            + Vec3::new(
                room.interior.x / 2.0,
                room.interior.y,
                room.interior.z / 2.0,
            ),
    }
}

/// The relation rules that make a structure a logical place. Today:
/// room interiors must not overlap (touching wall planes are
/// legal). Reachability, matching openings, and stair clearance
/// join this check when generation starts authoring defs.
pub fn validate(def: &StructureDef) -> Result<(), String> {
    // Touching planes computed two ways (k*h + h against (k+1)*h)
    // differ by rounding; shrink each interior by a hair so touching
    // never reads as overlapping.
    const HAIR: f32 = 1e-3;
    let interior = |room: &RoomDef| {
        let a = room_interior_aabb(room);
        Aabb {
            min: a.min + Vec3::splat(HAIR),
            max: a.max - Vec3::splat(HAIR),
        }
    };
    for (i, a) in def.rooms.iter().enumerate() {
        for (j, b) in def.rooms.iter().enumerate().skip(i + 1) {
            if interior(a).overlaps(&interior(b)) {
                return Err(format!(
                    "structure '{}': room {i} and room {j} interiors overlap",
                    def.name
                ));
            }
        }
    }
    Ok(())
}

/// A structure turned `quarters` quarter turns about its origin, each
/// taking +z (south) to -x (west): its rooms and their openings, stairs,
/// hatches, furniture and lights. Captured parts are left as they are.
pub fn turned(def: &StructureDef, quarters: u32) -> StructureDef {
    let mut out = def.clone();
    for _ in 0..quarters % 4 {
        let p = |v: Vec3| Vec3::new(-v.z, v.y, v.x);
        let size = |v: Vec3| Vec3::new(v.z, v.y, v.x);
        let side = |s: Side| match s {
            Side::South => Side::West,
            Side::West => Side::North,
            Side::North => Side::East,
            Side::East => Side::South,
        };
        for room in &mut out.rooms {
            room.origin = p(room.origin);
            room.interior = size(room.interior);
            for o in &mut room.openings {
                // An offset runs +x on north and south walls and +z on east
                // and west: a turned east or west wall's runs the other way.
                if matches!(o.side, Side::East | Side::West) {
                    o.offset = -o.offset;
                }
                o.side = side(o.side);
            }
        }
        for s in &mut out.stairs {
            s.base = p(s.base);
            s.side = side(s.side);
        }
        for h in &mut out.hatches {
            h.min = (-(h.min.1 + h.size.1), h.min.0);
            h.size = (h.size.1, h.size.0);
            h.hinge = side(h.hinge);
        }
        for f in &mut out.furniture {
            f.center = p(f.center);
            f.size = size(f.size);
            f.yaw -= std::f32::consts::FRAC_PI_2;
        }
        for l in &mut out.lights {
            l.position = p(l.position);
        }
    }
    out
}

/// Floor and landing slab thickness, step depth, and the most one
/// step may rise: a comfortable climb, not a ladder (topside design.md
/// "The bunker you start in"; building codes' rise of about 0.18 m and
/// tread of at least 0.28 m). Shared by the part builder and the
/// generators.
pub const SLAB: f32 = 0.1;
pub const STEP_DEPTH: f32 = 0.28;
pub const STEP_RISE_MAX: f32 = 0.19;

pub fn stair_steps(rise: f32) -> usize {
    (rise / STEP_RISE_MAX).ceil().max(1.0) as usize
}
/// How thick a stair is under each tread: more than a step's rise, so the
/// treads overlap into one stepped slab with the space under it open.
pub const STAIR_THICK: f32 = 0.35;
/// Health of a freshly built part until grades land.
pub const PART_HEALTH: f32 = 100.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PartKind {
    Wall,
    Floor,
    Ceiling,
    Step,
    Landing,
    Furniture,
}

/// One solid box of a built structure: a wall segment, a slab, a
/// step, a part of furniture. The unit of damage and rebuild, the
/// way Rust (the game) treats building blocks. Structure-local
/// centre; the consumer bakes the whole list into one collider and
/// one mesh per colour, and rebakes when the list changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub kind: PartKind,
    pub center: Vec3,
    pub size: Vec3,
    pub color: Rgb,
    pub health: f32,
    /// Furniture's own model (`SolidDef::model`); none is the plain block.
    pub model: Option<String>,
}

impl Part {
    pub fn aabb(&self) -> Aabb {
        Aabb::from_center_size(self.center, self.size)
    }
}

/// Every solid box of a structure, from its def: wall segments
/// between openings, panels under sills, floor and ceiling slabs,
/// steps and landings, furniture. Doors are not parts; they move,
/// and the consumer spawns them from the openings.
pub fn parts_of(def: &StructureDef) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut push = |kind, center, size, color| {
        parts.push(Part {
            kind,
            center,
            size,
            color,
            health: PART_HEALTH,
            model: None,
        });
    };
    for room in &def.rooms {
        let t = room.wall_thickness;
        let height = room.interior.y;
        for side in [Side::North, Side::South, Side::East, Side::West] {
            let (axis, frame, length) = side_frame(side, room.interior, t);
            let wall_center = room.origin + frame;
            let mut cuts: Vec<(f32, f32)> = room
                .openings
                .iter()
                .filter(|o| o.side == side)
                .map(|o| (o.offset - o.width / 2.0, o.offset + o.width / 2.0))
                .collect();
            cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut cursor = -length / 2.0;
            let mut segments = Vec::new();
            for (start, end) in cuts {
                if start > cursor {
                    segments.push((cursor, start));
                }
                cursor = cursor.max(end);
            }
            if cursor < length / 2.0 {
                segments.push((cursor, length / 2.0));
            }
            for (start, end) in segments {
                let mid = (start + end) / 2.0;
                let run = end - start;
                let center = wall_center + axis * mid + Vec3::Y * (height / 2.0);
                let size = axis * run + Vec3::Y * height + (Vec3::ONE - axis - Vec3::Y) * t;
                push(PartKind::Wall, center, size, def.wall_color);
            }
            // Panels below raised sills.
            for opening in room
                .openings
                .iter()
                .filter(|o| o.side == side && o.sill > 0.0)
            {
                let center = wall_center + axis * opening.offset + Vec3::Y * (opening.sill / 2.0);
                let size = axis * opening.width
                    + Vec3::Y * opening.sill
                    + (Vec3::ONE - axis - Vec3::Y) * t;
                push(PartKind::Wall, center, size, def.wall_color);
            }
        }
        let slab_xz = Vec3::new(room.interior.x + 2.0 * t, 0.0, room.interior.z + 2.0 * t);
        if room.floor {
            push(
                PartKind::Floor,
                room.origin + Vec3::Y * (SLAB / 2.0),
                slab_xz + Vec3::Y * SLAB,
                def.floor_color,
            );
        }
        if room.ceiling {
            push(
                PartKind::Ceiling,
                room.origin + Vec3::Y * (height + SLAB),
                slab_xz + Vec3::Y * 0.2,
                def.wall_color,
            );
        }
    }
    for stair in &def.stairs {
        let dir = stair.side.outward();
        let across = Vec3::ONE - dir.abs() - Vec3::Y;
        let steps = stair_steps(stair.rise);
        let step_rise = stair.rise / steps as f32;
        for i in 0..steps {
            // A tread on the stair's slab, not a block down to the base: the
            // flight is open under it, so the flight below has headroom
            // (topside: a body walks up a switchback under the next flight).
            let top = step_rise * (i + 1) as f32;
            let bottom = (top - STAIR_THICK).max(0.0);
            push(
                PartKind::Step,
                stair.base
                    + dir * (STEP_DEPTH * (i as f32 + 0.5))
                    + Vec3::Y * ((top + bottom) / 2.0),
                dir.abs() * STEP_DEPTH + across * stair.width + Vec3::Y * (top - bottom),
                def.floor_color,
            );
        }
        if stair.landing > 0.0 {
            push(
                PartKind::Landing,
                stair.base
                    + dir * (STEP_DEPTH * steps as f32 + stair.landing / 2.0)
                    + Vec3::Y * (stair.rise - SLAB / 2.0),
                dir.abs() * stair.landing + across * stair.width + Vec3::Y * SLAB,
                def.floor_color,
            );
        }
    }
    for part in &def.furniture {
        parts.push(Part {
            kind: PartKind::Furniture,
            center: part.center,
            size: part.size,
            color: part.color,
            health: PART_HEALTH,
            model: part.model.clone(),
        });
    }
    parts
}

/// Above a floor, how high a part must reach from below to stop a body
/// walking past: a wall, a bed, or a crate does; a lintel over a
/// doorway (its bottom above this) does not.
pub const BODY_HEIGHT: f32 = 1.0;

/// One part of a floor plan seen from above: its footprint (structure
/// local x and z), its colour, and whether it stops a body.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanPart {
    pub kind: PartKind,
    pub min: Vec2,
    pub max: Vec2,
    pub color: Rgb,
    pub solid: bool,
}

/// A structure's parts as the floor plan of the floor whose base is at
/// height `base` (topside design.md "What 2D changes": one floor at a
/// time, seen from above). The slabs laid at that base, the walls and
/// furniture standing on it that reach up past its surface (solid when
/// they rise from below body height), and the steps and landings that
/// start from it. Ceilings are never in a plan, so roofs are never
/// drawn.
pub fn floor_plan(parts: &[Part], base: f32) -> Vec<PlanPart> {
    const EPS: f32 = 0.05;
    let surface = base + SLAB;
    parts
        .iter()
        .filter_map(|p| {
            let a = p.aabb();
            let solid = match p.kind {
                PartKind::Ceiling => return None,
                PartKind::Floor if (a.min.y - base).abs() < EPS => false,
                PartKind::Floor => return None,
                PartKind::Wall | PartKind::Furniture
                    if a.max.y > surface + EPS && a.min.y < base + BODY_HEIGHT =>
                {
                    true
                }
                PartKind::Step | PartKind::Landing
                    if a.min.y > base - EPS && a.min.y < base + BODY_HEIGHT =>
                {
                    false
                }
                _ => return None,
            };
            Some(PlanPart {
                kind: p.kind,
                min: Vec2::new(a.min.x, a.min.z),
                max: Vec2::new(a.max.x, a.max.z),
                color: p.color,
                solid,
            })
        })
        .collect()
}

/// Where a door stands, closed, in its opening: the box that fills the
/// doorway (structure local), and the side of the room it is on.
#[derive(Clone, Debug, PartialEq)]
pub struct DoorPlace {
    pub center: Vec3,
    pub size: Vec3,
    pub side: Side,
}

/// Every door of a structure, closed: one per opening with `door`,
/// filling the gap in the wall from the sill up to the room's height.
/// Doors are not parts (they move); the consumer spawns them here.
pub fn doors_of(def: &StructureDef) -> Vec<DoorPlace> {
    let mut out = Vec::new();
    for room in &def.rooms {
        let t = room.wall_thickness;
        for o in room.openings.iter().filter(|o| o.door) {
            let (axis, frame, _) = side_frame(o.side, room.interior, t);
            let height = room.interior.y - o.sill;
            out.push(DoorPlace {
                center: room.origin + frame + axis * o.offset + Vec3::Y * (o.sill + height / 2.0),
                size: axis * o.width + Vec3::Y * height + (Vec3::ONE - axis - Vec3::Y) * t,
                side: o.side,
            });
        }
    }
    out
}

/// What stands on one tile of a structure's ground floor, seen from
/// above (topside docs/pathing.md "One grid": a tile is 1 by 1 m and
/// buildings sit on the tiles).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TileKind {
    Floor,
    Wall,
    Door,
    Furniture,
    /// A hatch's hole: no floor, a door lying over the way down.
    Hatch,
}

impl TileKind {
    /// A body cannot stand on it (a door is opened, so it can).
    pub fn solid(self) -> bool {
        matches!(self, TileKind::Wall | TileKind::Furniture)
    }

    /// Which wins when two things land on one tile: a doorway through
    /// a wall, a wall over another room's floor, a hatch's hole over the
    /// floor it is cut in.
    fn rank(self) -> u8 {
        match self {
            TileKind::Floor => 0,
            TileKind::Furniture => 1,
            TileKind::Wall => 2,
            TileKind::Door | TileKind::Hatch => 3,
        }
    }
}

/// A run of tiles of one kind and colour along one row: tiles `from`
/// up to (not including) `to` on row `row`, structure-local tiles (tile
/// (x, z) covers x to x + 1 and z to z + 1 metres).
#[derive(Clone, Debug, PartialEq)]
pub struct TileRun {
    pub kind: TileKind,
    pub row: i32,
    pub from: i32,
    pub to: i32,
    pub color: Rgb,
}

/// A structure's ground floor on the tile grid: every room's size
/// rounded to whole tiles with a ring of wall tiles round it, every
/// doorway cut through the ring as whole tiles (at least one), a window
/// (a raised sill) left as wall, furniture on the tiles it covers. Where
/// two things land on one tile, a door beats a wall, a wall beats
/// furniture and floor. Rooms above or below the ground are not on it.
/// Runs along each row, so a consumer draws and collides runs, not
/// single tiles.
pub fn tile_plan(def: &StructureDef) -> Vec<TileRun> {
    tile_plan_at(def, 0.0)
}

/// Every level a structure has, below the ground and above it, as the
/// height of its floor, lowest first, each with how tall it stands: the
/// levels its rooms' floors are at, each as tall as the lowest room on it
/// (a stair tower spans every level and is taller).
pub fn levels(def: &StructureDef) -> Vec<(f32, f32)> {
    let mut levels: Vec<(f32, f32)> = Vec::new();
    for room in &def.rooms {
        match levels
            .iter_mut()
            .find(|(y, _)| (*y - room.origin.y).abs() < 0.5)
        {
            Some((_, height)) => *height = height.min(room.interior.y),
            None => levels.push((room.origin.y, room.interior.y)),
        }
    }
    levels.sort_by(|a, b| a.0.total_cmp(&b.0));
    levels
}

/// The ground tiles a structure leaves open to the levels below: inside
/// every room that rises through the ground from below (a stair tower
/// going down), structure-local tiles as `tile_plan` counts them, but not
/// where a slab is walked on at the ground (its landing): only over the
/// way down; and every hatch's hole in the ground floor. The consumer puts
/// no ground there, so the way down is seen and walked into, and the
/// landing joins the floor beside it.
pub fn open_to_below(def: &StructureDef) -> Vec<(i32, i32)> {
    let walked_at_ground = |x: i32, z: i32| {
        let (cx, cz) = (x as f32 + 0.5, z as f32 + 0.5);
        def.furniture.iter().any(|f| {
            let top = f.center.y + f.size.y / 2.0;
            let (lo, hi) = (f.center - f.size / 2.0, f.center + f.size / 2.0);
            top.abs() < 0.05
                && f.size.y <= 2.0 * SLAB
                && cx >= lo.x
                && cx <= hi.x
                && cz >= lo.z
                && cz <= hi.z
        })
    };
    let mut tiles = Vec::new();
    for room in def
        .rooms
        .iter()
        .filter(|r| r.origin.y < -0.5 && r.origin.y + r.interior.y > 0.5)
    {
        let (x0, z0, w, l) = room_tiles(room);
        tiles.extend(
            (z0..z0 + l)
                .flat_map(|z| (x0..x0 + w).map(move |x| (x, z)))
                .filter(|&(x, z)| !walked_at_ground(x, z)),
        );
    }
    for hatch in def.hatches.iter().filter(|h| h.level.abs() < 0.5) {
        tiles.extend(hatch.tiles());
    }
    tiles
}

/// The wall tiles an opening is cut through, along the wall from its
/// first whole tile: its width rounded to whole tiles, in the ring of wall
/// tiles round the room (`tile_plan_at`).
pub fn opening_tiles(room: &RoomDef, o: &Opening) -> Vec<(i32, i32)> {
    let (x0, z0, w, l) = room_tiles(room);
    let n = o.width.round().max(1.0) as i32;
    match o.side {
        Side::North | Side::South => {
            let row = if o.side == Side::North {
                z0 - 1
            } else {
                z0 + l
            };
            let a = (room.origin.x + o.offset - n as f32 / 2.0).round() as i32;
            (a..a + n).map(|x| (x, row)).collect()
        }
        Side::East | Side::West => {
            let col = if o.side == Side::West { x0 - 1 } else { x0 + w };
            let a = (room.origin.z + o.offset - n as f32 / 2.0).round() as i32;
            (a..a + n).map(|z| (col, z)).collect()
        }
    }
}

/// A door block (topside design.md "Built in 1 m blocks, doors as
/// blocks"; 7 Days to Die's door blocks): whole tiles of wall, as tall as
/// its level, a frame in them, and in the frame the doorway and its door.
/// The standard door block is `DOOR_BLOCK` tiles wide with a doorway
/// `DOORWAY` wide and `DOORWAY_HEIGHT` tall.
pub const DOOR_BLOCK: f32 = 2.0;
pub const DOORWAY: f32 = 1.2;
pub const DOORWAY_HEIGHT: f32 = 2.1;

/// One door block of a structure, structure local, on the ground (x, z):
/// its middle, which way its wall runs, how many tiles wide it is, the
/// height of its doorway's floor, and the side of the room it is on.
#[derive(Clone, Debug, PartialEq)]
pub struct DoorBlock {
    pub centre: Vec2,
    pub along: Vec2,
    pub width: f32,
    pub floor: f32,
    pub side: Side,
}

impl DoorBlock {
    /// The doorway in the frame: `DOORWAY`, or the whole block when it is
    /// narrower.
    pub fn doorway(&self) -> f32 {
        DOORWAY.min(self.width)
    }

    /// The hinge, at one side of the doorway, where the door turns.
    pub fn hinge(&self) -> Vec2 {
        self.centre - self.along * self.doorway() / 2.0
    }

    /// The frame's two posts either side of the doorway: each one's middle
    /// and its width along the wall (they fill the wall tile's depth).
    pub fn posts(&self) -> [(Vec2, f32); 2] {
        let post = (self.width - self.doorway()) / 2.0;
        let off = self.along * (self.doorway() / 2.0 + post / 2.0);
        [(self.centre - off, post), (self.centre + off, post)]
    }
}

/// Canonical 1:1 human-scale architectural metrics enforced across buildings
/// (Coherence-1).
pub struct ScaleMetrics;

impl ScaleMetrics {
    pub const MIN_CORRIDOR_M: f32 = 2.5;
    pub const MIN_ROOM_SPAN_M: f32 = 3.0;
    pub const MIN_CEILING_M: f32 = 2.8;
    pub const MIN_LANDING_M: f32 = 2.0;
}

/// Validate that every room in `def` meets 1:1 human-scale architectural
/// metrics (minimum ceiling height and walkable span).
pub fn validate_scale_metrics(def: &StructureDef) -> Result<(), String> {
    for (idx, room) in def.rooms.iter().enumerate() {
        if room.interior.y < ScaleMetrics::MIN_CEILING_M {
            return Err(format!(
                "structure '{}' room {idx} ceiling {:.2} m < {:.2} m minimum",
                def.name,
                room.interior.y,
                ScaleMetrics::MIN_CEILING_M
            ));
        }
        let span = room.interior.x.min(room.interior.z);
        if span < ScaleMetrics::MIN_CORRIDOR_M {
            return Err(format!(
                "structure '{}' room {idx} clear span {:.2} m < {:.2} m minimum",
                def.name,
                span,
                ScaleMetrics::MIN_CORRIDOR_M
            ));
        }
    }
    Ok(())
}

/// Every door of a structure as a door block on the tile grid: one per
/// opening with `door`, on the tiles `tile_plan_at` cuts for it.
/// Validates structural attachment against `tile_plan_at` so freestanding
/// doors in open space without flanking wall jambs are never emitted
/// (Coherence-2).
pub fn door_blocks(def: &StructureDef) -> Vec<DoorBlock> {
    use rustc_hash::FxHashMap;
    let mut level_tiles: FxHashMap<i32, FxHashMap<(i32, i32), TileKind>> = FxHashMap::default();
    let mut out = Vec::new();
    for room in &def.rooms {
        let level_key = (room.origin.y * 10.0).round() as i32;
        let map = level_tiles.entry(level_key).or_insert_with(|| {
            let mut m = FxHashMap::default();
            for run in tile_plan_at(def, room.origin.y) {
                for tx in run.from..run.to {
                    m.insert((tx, run.row), run.kind);
                }
            }
            m
        });
        for o in room.openings.iter().filter(|o| o.door) {
            let tiles = opening_tiles(room, o);
            let (Some(&first), Some(&last)) = (tiles.first(), tiles.last()) else {
                continue;
            };
            let (along, step_i) = if matches!(o.side, Side::North | Side::South) {
                (Vec2::X, (1_i32, 0_i32))
            } else {
                (Vec2::Y, (0_i32, 1_i32))
            };
            let has_door_tile = tiles.iter().any(|t| map.get(t) == Some(&TileKind::Door));
            let flank_a = (first.0 - step_i.0, first.1 - step_i.1);
            let flank_b = (last.0 + step_i.0, last.1 + step_i.1);
            let has_wall_jamb = map.get(&flank_a) == Some(&TileKind::Wall)
                || map.get(&flank_b) == Some(&TileKind::Wall);
            if !has_door_tile || !has_wall_jamb {
                continue;
            }
            let lo = Vec2::new(first.0 as f32, first.1 as f32);
            let hi = Vec2::new(last.0 as f32, last.1 as f32) + Vec2::ONE;
            out.push(DoorBlock {
                centre: (lo + hi) / 2.0,
                along,
                width: tiles.len() as f32,
                floor: room.origin.y + o.sill,
                side: o.side,
            });
        }
    }
    out
}

/// A room's interior on the tile grid: its first tile (x, z) and how many
/// tiles across and deep, its size rounded to whole tiles.
fn room_tiles(room: &RoomDef) -> (i32, i32, i32, i32) {
    let w = room.interior.x.round().max(1.0) as i32;
    let l = room.interior.z.round().max(1.0) as i32;
    let x0 = (room.origin.x - w as f32 / 2.0).round() as i32;
    let z0 = (room.origin.z - l as f32 / 2.0).round() as i32;
    (x0, z0, w, l)
}

/// One level of a structure on the tile grid (`tile_plan` for the one at
/// floor height `level`, 0 the ground): the rooms whose floor is at this
/// level, and the rooms spanning it (a stair tower: its walls only above
/// its own bottom, whose slabs are its landings, `parts_of`); the
/// doorways at this level's floor; the furniture standing on it.
pub fn tile_plan_at(def: &StructureDef, level: f32) -> Vec<TileRun> {
    use rustc_hash::FxHashMap;
    // Each tile keeps what landed on it with the highest rank. A doorway,
    // with a door or a plain gap, ranks over the wall it is cut through:
    // a gap written as floor must never be walled over again.
    type Tiles = FxHashMap<(i32, i32), (TileKind, Rgb, u8)>;
    fn put(tiles: &mut Tiles, x: i32, z: i32, kind: TileKind, color: Rgb, rank: u8) {
        let keep = tiles.get(&(x, z)).is_some_and(|(_, _, r)| *r > rank);
        if !keep {
            tiles.insert((x, z), (kind, color, rank));
        }
    }
    // Count separate doorway groups. Starting one flood at every door
    // simultaneously hides a partition whenever both halves have a door.
    // A second pass checks the full two-tile approach to framed doors:
    // a one-tile slit can vanish after navigation mesh erosion.
    type DoorwaySpan = ((i32, i32), (i32, i32));
    fn door_groups(tiles: &Tiles, doorways: &[DoorwaySpan], wide: bool) -> (usize, usize) {
        let open = |t| {
            tiles
                .get(&t)
                .is_some_and(|(k, _, _)| matches!(k, TileKind::Floor | TileKind::Door))
        };
        let fits = |(x, z)| {
            open((x, z))
                && (!wide || (open((x + 1, z)) && open((x, z + 1)) && open((x + 1, z + 1))))
        };
        let mut seen = rustc_hash::FxHashSet::default();
        let mut todo = Vec::new();
        let mut groups = 0;
        for &((x, z), (dx, dz)) in doorways {
            // A wide doorway can be approached from either side of the wall.
            for start in [(x, z), (x - dx, z - dz)]
                .into_iter()
                .take(if wide { 2 } else { 1 })
            {
                if !fits(start) || !seen.insert(start) {
                    continue;
                }
                groups += 1;
                todo.push(start);
                while let Some((x, z)) = todo.pop() {
                    for n in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
                        if !seen.contains(&n) && fits(n) {
                            seen.insert(n);
                            todo.push(n);
                        }
                    }
                }
            }
        }
        let sealed = if wide {
            0
        } else {
            tiles
                .iter()
                .filter(|(t, (k, _, _))| *k == TileKind::Floor && !seen.contains(*t))
                .count()
        };
        (groups, sealed)
    }
    let mut tiles: Tiles = FxHashMap::default();
    const DOORWAY: u8 = 3;
    // Every doorway tile and the way through it (across its wall).
    let mut doorways: Vec<((i32, i32), (i32, i32))> = Vec::new();
    let at_level = |r: &RoomDef| (r.origin.y - level).abs() < 0.5;
    let spans = |r: &RoomDef| r.origin.y < level - 0.5 && r.origin.y + r.interior.y > level + 0.5;
    for room in def.rooms.iter().filter(|r| at_level(r) || spans(r)) {
        let spanning = !at_level(room);
        let (x0, z0, w, l) = room_tiles(room);
        let (floor, wall) = (TileKind::Floor.rank(), TileKind::Wall.rank());
        // A room spanning this level has no floor here: its landings are.
        for z in z0..z0 + l {
            for x in x0..x0 + w {
                if !spanning && room.floor {
                    put(&mut tiles, x, z, TileKind::Floor, def.floor_color, floor);
                }
            }
        }
        for x in x0 - 1..=x0 + w {
            put(&mut tiles, x, z0 - 1, TileKind::Wall, def.wall_color, wall);
            put(&mut tiles, x, z0 + l, TileKind::Wall, def.wall_color, wall);
        }
        for z in z0..z0 + l {
            put(&mut tiles, x0 - 1, z, TileKind::Wall, def.wall_color, wall);
            put(&mut tiles, x0 + w, z, TileKind::Wall, def.wall_color, wall);
        }
        // The doorways at this level's floor: a room on this level's at
        // its own floor; a spanning room's where the sill is this level's
        // floor, standing on its landing slab.
        let floor_above = level - room.origin.y;
        let at_floor = |o: &&Opening| {
            let sill = o.sill - floor_above;
            if spanning {
                (-0.01..=SLAB + 0.01).contains(&sill)
            } else {
                sill <= 0.0
            }
        };
        for o in room.openings.iter().filter(at_floor) {
            let kind = if o.door {
                TileKind::Door
            } else {
                TileKind::Floor
            };
            let color = if o.door { DOOR_COLOR } else { def.floor_color };
            let through = if matches!(o.side, Side::North | Side::South) {
                (0, 1)
            } else {
                (1, 0)
            };
            for t in opening_tiles(room, o) {
                put(&mut tiles, t.0, t.1, kind, color, DOORWAY);
                doorways.push((t, through));
            }
        }
    }
    // A hatch in this level's floor: its hole, no floor.
    let mut hatch_landings: Vec<(i32, i32)> = Vec::new();
    for hatch in def.hatches.iter().filter(|h| (h.level - level).abs() < 0.5) {
        for (x, z) in hatch.tiles() {
            put(
                &mut tiles,
                x,
                z,
                TileKind::Hatch,
                DOOR_COLOR,
                TileKind::Hatch.rank(),
            );
        }
        // Keep the 1-tile landing strip on the stairwell exit side clear of
        // adjacent-room snapped walls and furniture so players always walk out.
        let (mx, mz) = hatch.min;
        let (sx, sz) = hatch.size;
        match hatch.hinge {
            Side::East => {
                for x in mx..mx + sx {
                    hatch_landings.push((x, mz - 1));
                }
            }
            Side::South => {
                for z in mz..mz + sz {
                    hatch_landings.push((mx + sx, z));
                }
            }
            Side::West => {
                for x in mx..mx + sx {
                    hatch_landings.push((x, mz + sz));
                }
            }
            Side::North => {
                for z in mz..mz + sz {
                    hatch_landings.push((mx - 1, z));
                }
            }
        }
    }
    // A doorway is usable: the tile on each side of it is kept clear, and
    // where another room's wall stands right behind it (the two rooms'
    // walls on two rows once rounded to tiles), the doorway goes through
    // that wall too; both rooms authored it.
    let mut keep_clear = rustc_hash::FxHashSet::default();
    for n in hatch_landings {
        if tiles
            .get(&n)
            .is_some_and(|(k, _, r)| *k == TileKind::Wall && *r < DOORWAY)
        {
            put(
                &mut tiles,
                n.0,
                n.1,
                TileKind::Floor,
                def.floor_color,
                DOORWAY,
            );
        }
        keep_clear.insert(n);
    }
    for (t, (dx, dz)) in &doorways {
        keep_clear.insert(*t);
        for s in [-1, 1] {
            let n = (t.0 + dx * s, t.1 + dz * s);
            if tiles
                .get(&n)
                .is_some_and(|(k, _, r)| *k == TileKind::Wall && *r < DOORWAY)
            {
                put(
                    &mut tiles,
                    n.0,
                    n.1,
                    TileKind::Floor,
                    def.floor_color,
                    DOORWAY,
                );
            }
            keep_clear.insert(n);
        }
    }
    // Furniture on the ground floor that stops a body: not a floor slab
    // (a landing is walked on), never on a doorway's clear tiles, and
    // never sealing floor off: a piece that would leave a floor tile no
    // one can walk to from the doorways is left out.
    let stands = |f: &&SolidDef| {
        let bottom = f.center.y - f.size.y / 2.0 - level;
        bottom > -0.5 && bottom < BODY_HEIGHT && f.size.y > 2.0 * SLAB
    };
    let mut access = door_groups(&tiles, &doorways, false);
    let mut wide = door_groups(&tiles, &doorways, true).0;
    for f in def.furniture.iter().filter(stands) {
        let (lo, hi) = (f.center - f.size / 2.0, f.center + f.size / 2.0);
        let mut covers = Vec::new();
        for z in lo.z.floor() as i32..=hi.z.floor() as i32 {
            for x in lo.x.floor() as i32..=hi.x.floor() as i32 {
                let (cx, cz) = (x as f32 + 0.5, z as f32 + 0.5);
                if cx >= lo.x && cx <= hi.x && cz >= lo.z && cz <= hi.z {
                    covers.push((x, z));
                }
            }
        }
        if covers.is_empty() {
            covers.push((f.center.x.floor() as i32, f.center.z.floor() as i32));
        }
        type SavedTile = ((i32, i32), Option<(TileKind, Rgb, u8)>);
        let before: Vec<SavedTile> = covers.iter().map(|t| (*t, tiles.get(t).copied())).collect();
        for t in covers.iter().filter(|t| !keep_clear.contains(t)) {
            put(
                &mut tiles,
                t.0,
                t.1,
                TileKind::Furniture,
                f.color,
                TileKind::Furniture.rank(),
            );
        }
        let next = door_groups(&tiles, &doorways, false);
        let next_wide = door_groups(&tiles, &doorways, true).0;
        if next.0 <= access.0 && next.1 <= access.1 && next_wide <= wide {
            access = next;
            wide = next_wide;
        } else {
            for (t, was) in before {
                match was {
                    Some(v) => tiles.insert(t, v),
                    None => tiles.remove(&t),
                };
            }
        }
    }
    let mut sorted: Vec<((i32, i32), (TileKind, Rgb))> = tiles
        .into_iter()
        .map(|(at, (k, c, _))| (at, (k, c)))
        .collect();
    sorted.sort_by_key(|((x, z), _)| (*z, *x));
    let mut runs: Vec<TileRun> = Vec::new();
    for ((x, z), (kind, color)) in sorted {
        match runs.last_mut() {
            Some(r) if r.row == z && r.to == x && r.kind == kind && r.color == color => r.to += 1,
            _ => runs.push(TileRun {
                kind,
                row: z,
                from: x,
                to: x + 1,
                color,
            }),
        }
    }
    runs
}

/// A door's colour on the tile plan.
pub const DOOR_COLOR: Rgb = [0.35, 0.25, 0.15];

/// The part containing a structure-local point, if any: the hit to
/// part lookup. A point on a shared face belongs to the first part
/// in list order.
pub fn part_at(parts: &[Part], point: Vec3) -> Option<usize> {
    const SKIN: f32 = 1e-3;
    parts.iter().position(|p| {
        let a = p.aabb();
        point.x >= a.min.x - SKIN
            && point.x <= a.max.x + SKIN
            && point.y >= a.min.y - SKIN
            && point.y <= a.max.y + SKIN
            && point.z >= a.min.z - SKIN
            && point.z <= a.max.z + SKIN
    })
}

/// Land `hit` on part `index` through the one damage function
/// (a part is a target with health and no armor). A part at zero
/// health is removed; `removed` tells the consumer to rebake.
pub fn damage(parts: &mut Vec<Part>, index: usize, hit: &Hit<'_>) -> Option<PartHit> {
    let part = parts.get_mut(index)?;
    let mut health = Health {
        current: part.health,
        ..Health::new(PART_HEALTH)
    };
    let result = resolve_hit(hit, &mut Protection::default(), &mut health);
    part.health = health.current;
    let removed = result.killed;
    if removed {
        parts.remove(index);
    }
    Some(PartHit { result, removed })
}

/// What a hit did to a part.
#[derive(Clone, Debug, PartialEq)]
pub struct PartHit {
    pub result: HitResult,
    pub removed: bool,
}

/// Wall run axis, outward wall-center offset from the room origin,
/// and wall run length for one side of one room. The shared frame
/// math every spawner builds walls from.
pub fn side_frame(side: Side, interior: Vec3, t: f32) -> (Vec3, Vec3, f32) {
    let (w, l) = (interior.x, interior.z);
    match side {
        Side::North => (
            Vec3::X,
            Vec3::new(0.0, 0.0, -(l / 2.0 + t / 2.0)),
            w + 2.0 * t,
        ),
        Side::South => (Vec3::X, Vec3::new(0.0, 0.0, l / 2.0 + t / 2.0), w + 2.0 * t),
        Side::East => (Vec3::Z, Vec3::new(w / 2.0 + t / 2.0, 0.0, 0.0), l + 2.0 * t),
        Side::West => (
            Vec3::Z,
            Vec3::new(-(w / 2.0 + t / 2.0), 0.0, 0.0),
            l + 2.0 * t,
        ),
    }
}

/// A member structure placed within a monument: a StructureDef at a
/// position relative to the monument origin.
#[derive(Clone, Debug, PartialEq)]
pub struct MonumentMember {
    pub structure: StructureDef,
    pub offset: Vec3,
}

/// A spot where loot spawns within the monument. Position is
/// relative to the monument origin. `danger` scales the loot table
/// (icarus difficulty: higher danger, better drops).
#[derive(Clone, Debug, PartialEq)]
pub struct LootSpot {
    pub position: Vec3,
    pub danger: u32,
}

/// A spot where an NPC spawns within the monument. Position is
/// relative to the monument origin. `danger` scales the trait pool.
#[derive(Clone, Debug, PartialEq)]
pub struct NpcSpot {
    pub position: Vec3,
    pub danger: u32,
    /// Who stands there, by actor def; none to pick by `danger`.
    pub who: Option<String>,
}

/// Boards up every window of a building: each gap in a wall with a sill
/// and no door is filled (topside-town "Tiers": "it's all boarded up and
/// it's all protected from all of the windows with boards").
pub fn board_up(structure: &mut StructureDef) {
    for room in &mut structure.rooms {
        room.openings.retain(|o| o.door || o.sill <= 0.0);
    }
}

/// A gate: a locked area requiring progression to access. The gate
/// blocks passage until the player meets the requirement.
#[derive(Clone, Debug, PartialEq)]
pub struct Gate {
    pub position: Vec3,
    pub level: u32,
}

/// A solid prop standing in a monument (a car hull, a tent, a
/// barrel): a coloured box. Minor sites are mostly props.
#[derive(Clone, Debug, PartialEq)]
pub struct Prop {
    /// Centre of the box, relative to the monument origin.
    pub position: Vec3,
    pub size: Vec3,
    pub color: Rgb,
    /// Its def's picture, if it has one.
    pub picture: Option<String>,
}

/// One monument as data: a destination worth traveling to, composed
/// of member structures with loot, NPCs, gates, and props.
/// spawn_monument is the one path; members spawn only through
/// spawn_structure. A minor site has no members: props and a loot
/// spot.
#[derive(Clone, Debug, PartialEq)]
pub struct MonumentDef {
    /// The rolled name ("Miller's Stop").
    pub name: String,
    /// The monument type it rolled from ("roadside stop"): what a
    /// person remembers it as, so the registry can say what such a
    /// place is worth.
    pub kind: String,
    pub members: Vec<MonumentMember>,
    pub loot_spots: Vec<LootSpot>,
    pub npc_spots: Vec<NpcSpot>,
    pub gates: Vec<Gate>,
    pub props: Vec<Prop>,
    /// What the place is good for to someone who knows it, from its
    /// type (life.md).
    pub good_for: crate::memory::GoodFor,
}

/// What a shell slot is for. A builder supplies one part per
/// slot from whatever kit its host game has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SlotKind {
    Floor,
    Wall,
    Ceiling,
}

/// What a wall slot must contain, if anything.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SlotOpening {
    Door,
    Window,
}

/// One part of a room's shell that a builder must supply: where
/// it goes, how big a span it must cover, and what it needs to
/// contain.
///
/// `position` is the slot's own origin in structure-local space
/// (y up): for a wall, the bottom of its starting edge; for a
/// floor or ceiling tile, its corner. `yaw` turns the slot about
/// the up axis, so a wall runs along +x before rotation.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ShellSlot {
    pub kind: SlotKind,
    pub position: Vec3,
    pub yaw: f32,
    /// Span the part must cover: width along the slot's run, and
    /// height (walls) or depth (floors and ceilings).
    pub width: f32,
    pub height: f32,
    pub opening: Option<SlotOpening>,
}

/// Greedy fill of a run using the largest modules that fit, so a
/// 7 m wall becomes 4 + 2 + 1 when the kit has those sizes.
/// `modules` must be sorted largest first. Returns each part's
/// start offset along the run and its width.
pub fn fill_run(run: f32, modules: &[f32]) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    let mut at = 0.0f32;
    // A hair of tolerance so float remainders do not spawn a
    // sliver part at the end of every wall.
    const EPS: f32 = 1e-3;
    'fill: while run - at > EPS {
        let left = run - at;
        for &m in modules {
            if m <= left + EPS {
                out.push((at, m));
                at += m;
                continue 'fill;
            }
        }
        // Nothing fits the remainder; stop rather than overhang.
        break;
    }
    out
}

/// How a modular kit names its parts.
///
/// Kits are named the same way almost everywhere: a prefix and
/// the part's size, with separate prefixes for the wall segments
/// that carry a doorway or a window. What differs per game is the
/// prefixes, the units, and a short list of parts whose names
/// break the pattern.
///
/// Sizes in the name are in the kit's own units, usually
/// centimetres, so `units_per_metre` converts.
///
/// `openings` is BOTH the exception list and the availability
/// list: a doorway or window is only used at a size listed there.
/// Anything else falls back to a solid wall, so a room is never
/// left with a hole it has no part for.
///
/// `walls` overrides plain wall names for parts whose name lies
/// about their size.
#[derive(Clone, Copy)]
pub struct KitNames {
    pub wall: &'static str,
    pub floor: &'static str,
    pub units_per_metre: f32,
    /// `(opening, width, height, exact name)`.
    pub openings: &'static [(SlotOpening, i32, i32, &'static str)],
    /// `(width, height, exact name)`.
    pub walls: &'static [(i32, i32, &'static str)],
}

impl KitNames {
    /// A metre span in the kit's naming units.
    pub fn units(&self, metres: f32) -> i32 {
        (metres * self.units_per_metre).round() as i32
    }

    /// The plain wall part at a size.
    pub fn wall_at(&self, w: i32, h: i32) -> String {
        match self.walls.iter().find(|(a, b, _)| *a == w && *b == h) {
            Some((_, _, name)) => (*name).to_string(),
            None => format!("{}_{w}x{h}", self.wall),
        }
    }

    /// The floor or ceiling tile at a size.
    ///
    /// Sorted, because a 2 by 4 tile and a 4 by 2 tile are the
    /// same part turned round, and a kit only ships one of them.
    pub fn floor_at(&self, w: i32, d: i32) -> String {
        let (a, b) = if w <= d { (w, d) } else { (d, w) };
        format!("{}_{a}x{b}", self.floor)
    }

    /// The part that fills one slot.
    pub fn mesh_for(&self, slot: &ShellSlot) -> String {
        let w = self.units(slot.width);
        let h = self.units(slot.height);
        match slot.kind {
            SlotKind::Floor | SlotKind::Ceiling => self.floor_at(w, h),
            SlotKind::Wall => match slot.opening {
                None => self.wall_at(w, h),
                Some(op) => self
                    .openings
                    .iter()
                    .find(|(o, a, b, _)| *o == op && *a == w && *b == h)
                    .map(|(_, _, _, name)| (*name).to_string())
                    // No part at that size: a solid wall beats a
                    // hole.
                    .unwrap_or_else(|| self.wall_at(w, h)),
            },
        }
    }
}

/// Build the parts for one room, given a way to name the mesh
/// for each slot.
///
/// The shell (which tiles, which wall segments, which one carries
/// the door, and how a 7 m wall breaks into 4 + 2 + 1) is worked
/// out here. `mesh_for` supplies the one thing only the host game
/// knows: what its kit calls the part that fills a slot.
///
/// `modules` are the kit's available widths, largest first.
///
/// Positions and facings come straight from the slots, so the
/// result is in this crate's space: metres, y up, radians.
pub fn room_parts(
    room: &RoomDef,
    modules: &[f32],
    class: &str,
    mesh_for: impl Fn(&ShellSlot) -> String,
) -> Vec<PartDef> {
    shell_slots(room, modules)
        .into_iter()
        .map(|slot| PartDef {
            class: class.to_string(),
            asset: Some(mesh_for(&slot)),
            offset: slot.position,
            yaw: slot.yaw,
            pitch: 0.0,
            roll: 0.0,
            scale: 1.0,
            // The builder needs no measurements; the mesh carries
            // its own geometry.
            extent: Vec3::ZERO,
            pivot: Vec3::ZERO,
        })
        .collect()
}

/// A room described over the wire: interior size in metres, wall
/// height, and whether it gets a door and windows.
///
/// A door on the south wall and a window on each other side, both
/// on by default. Missing fields take the defaults, so a caller
/// can ask for a room with no arguments at all.
///
/// Sizes are the INTERIOR: a caller asking for 8 by 8 gets 8 by 8
/// of floor, with the walls outside that.
pub fn room_from_json(args: &serde_json::Value) -> RoomDef {
    let f = |k: &str, d: f32| args.get(k).and_then(|v| v.as_f64()).unwrap_or(d as f64) as f32;
    let b = |k: &str, d: bool| args.get(k).and_then(|v| v.as_bool()).unwrap_or(d);

    let mut openings = Vec::new();
    if b("door", true) {
        openings.push(Opening {
            side: Side::South,
            offset: 0.0,
            width: f("door_width", 1.2),
            sill: 0.0,
            door: true,
        });
    }
    if b("windows", true) {
        for side in [Side::North, Side::East, Side::West] {
            openings.push(Opening {
                side,
                offset: 0.0,
                width: f("window_width", 1.0),
                sill: f("window_sill", 1.0),
                door: false,
            });
        }
    }
    RoomDef {
        origin: Vec3::ZERO,
        interior: Vec3::new(f("width", 8.0), f("height", 3.0), f("length", 8.0)),
        wall_thickness: f("wall_thickness", 0.2),
        openings,
        floor: b("floor", true),
        // Off by default: a ceiling hides what you built.
        ceiling: b("ceiling", false),
    }
}

/// Decompose a room into the shell parts a builder must supply:
/// floor tiles, wall segments on all four sides with openings
/// assigned, and ceiling tiles.
///
/// `modules` are the kit's available widths, largest first (e.g.
/// `[4.0, 2.0, 1.0]`). Walls are laid on the room's interior
/// boundary; a segment whose span overlaps an opening's span
/// carries that opening.
pub fn shell_slots(room: &RoomDef, modules: &[f32]) -> Vec<ShellSlot> {
    let mut out = Vec::new();
    let (w, h, l) = (room.interior.x, room.interior.y, room.interior.z);
    let half = Vec3::new(w / 2.0, 0.0, l / 2.0);
    let corner = room.origin - half;

    if room.floor {
        for (x, dx) in fill_run(w, modules) {
            for (z, dz) in fill_run(l, modules) {
                out.push(ShellSlot {
                    kind: SlotKind::Floor,
                    position: corner + Vec3::new(x, 0.0, z),
                    yaw: 0.0,
                    width: dx,
                    height: dz,
                    opening: None,
                });
            }
        }
    }
    if room.ceiling {
        for (x, dx) in fill_run(w, modules) {
            for (z, dz) in fill_run(l, modules) {
                out.push(ShellSlot {
                    kind: SlotKind::Ceiling,
                    position: corner + Vec3::new(x, h, z),
                    yaw: 0.0,
                    width: dx,
                    height: dz,
                    opening: None,
                });
            }
        }
    }

    // Each side: where its run starts, which way it runs, and the
    // run's length. Walls run along +x before yaw is applied.
    let sides = [
        (Side::South, corner + Vec3::new(0.0, 0.0, l), 0.0f32, w),
        (
            Side::North,
            corner + Vec3::new(w, 0.0, 0.0),
            std::f32::consts::PI,
            w,
        ),
        (Side::West, corner, -std::f32::consts::FRAC_PI_2, l),
        (
            Side::East,
            corner + Vec3::new(w, 0.0, l),
            std::f32::consts::FRAC_PI_2,
            l,
        ),
    ];

    for (side, start, yaw, run) in sides {
        let (s, c) = yaw.sin_cos();
        for (at, width) in fill_run(run, modules) {
            // A segment claims the opening whose centre falls in
            // it. Openings are usually narrower than a module (a
            // 1.2 m door in a 4 m wall), so comparing spans would
            // never match; the part that contains the doorway is
            // the one that must carry it.
            let opening = room
                .openings
                .iter()
                .filter(|o| o.side == side)
                .find(|o| {
                    let centre = run / 2.0 + o.offset;
                    centre >= at && centre < at + width
                })
                .map(|o| {
                    if o.door {
                        SlotOpening::Door
                    } else {
                        SlotOpening::Window
                    }
                });
            out.push(ShellSlot {
                kind: SlotKind::Wall,
                position: start + Vec3::new(at * c, 0.0, -at * s),
                yaw,
                width,
                height: h,
                opening,
            });
        }
    }
    out
}

/// Outcome of applying physical damage (bullet, melee, blast) to a simulated window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WindowHitOutcome {
    /// Window was already open or shattered with no boards, so the hit passed through unobstructed.
    PassedThrough,
    /// Intact glass absorbed damage without shattering yet.
    Cracked,
    /// Intact glass shattered completely, opening the aperture.
    ShatteredGlass,
    /// Wooden barricade plank absorbed damage without breaking yet.
    BoardDamaged,
    /// One wooden barricade plank broke off.
    BoardBroken,
}

/// Pure simulation state for a real cut-out building window (no facades).
/// Shared across player and NPC interactions, sightlines, combat, and weather exposure.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WindowState {
    pub open: bool,
    pub broken: bool,
    pub boards: u8,
    pub glass_hp: f32,
    pub board_hp: f32,
    pub locked: bool,
}

impl Default for WindowState {
    fn default() -> Self {
        Self::intact()
    }
}

impl WindowState {
    pub const DEFAULT_GLASS_HP: f32 = 20.0;
    pub const DEFAULT_BOARD_HP: f32 = 35.0;
    pub const MAX_BOARDS: u8 = 3;

    pub fn intact() -> Self {
        Self {
            open: false,
            broken: false,
            boards: 0,
            glass_hp: Self::DEFAULT_GLASS_HP,
            board_hp: 0.0,
            locked: false,
        }
    }

    pub fn boarded(boards: u8) -> Self {
        let clamped = boards.clamp(1, Self::MAX_BOARDS);
        Self {
            open: false,
            broken: false,
            boards: clamped,
            glass_hp: Self::DEFAULT_GLASS_HP,
            board_hp: Self::DEFAULT_BOARD_HP,
            locked: false,
        }
    }

    /// Toggle the window sash open or closed if unboarded, unbroken, and unlocked.
    pub fn toggle_open(&mut self) -> Result<bool, &'static str> {
        if self.boards > 0 {
            return Err("window is boarded up");
        }
        if self.broken {
            return Err("window glass is shattered");
        }
        if self.locked {
            return Err("window latch is locked");
        }
        self.open = !self.open;
        Ok(self.open)
    }

    /// Apply physical damage from bullets, melee strikes, or blasts.
    pub fn apply_damage(&mut self, dmg: f32) -> WindowHitOutcome {
        let dmg = dmg.max(0.0);
        if self.boards > 0 {
            self.board_hp -= dmg;
            if self.board_hp <= 0.0 {
                self.boards = self.boards.saturating_sub(1);
                self.board_hp = if self.boards > 0 {
                    Self::DEFAULT_BOARD_HP
                } else {
                    0.0
                };
                WindowHitOutcome::BoardBroken
            } else {
                WindowHitOutcome::BoardDamaged
            }
        } else if !self.broken && !self.open {
            self.glass_hp -= dmg;
            if self.glass_hp <= 0.0 {
                self.broken = true;
                self.glass_hp = 0.0;
                WindowHitOutcome::ShatteredGlass
            } else {
                WindowHitOutcome::Cracked
            }
        } else {
            WindowHitOutcome::PassedThrough
        }
    }

    pub fn damaged_board(&self) -> bool {
        self.boards > 0 && self.board_hp < Self::DEFAULT_BOARD_HP
    }

    /// Spend one plank on the exposed layer before adding another.
    /// Replacement remains possible even when all board slots are full.
    pub fn reinforce(&mut self) -> bool {
        if self.damaged_board() {
            self.board_hp = Self::DEFAULT_BOARD_HP;
            true
        } else {
            self.add_board()
        }
    }

    /// Nail a wooden barricade plank across the window (up to 3 planks).
    pub fn add_board(&mut self) -> bool {
        if self.boards >= Self::MAX_BOARDS {
            return false;
        }
        self.boards += 1;
        self.open = false;
        if self.board_hp <= 0.0 {
            self.board_hp = Self::DEFAULT_BOARD_HP;
        }
        true
    }

    /// Replace shattered glass when no boards are nailed across the frame.
    pub fn repair_glass(&mut self) -> bool {
        if !self.broken || self.boards > 0 {
            return false;
        }
        self.broken = false;
        self.open = false;
        self.glass_hp = Self::DEFAULT_GLASS_HP;
        true
    }

    /// Whether the window physically blocks movement and projectiles.
    pub fn blocks_movement(&self) -> bool {
        self.boards > 0 || (!self.open && !self.broken)
    }

    /// Intact, open, or shattered glass lets sight pass; 2+ planks block sightlines.
    pub fn blocks_sight(&self) -> bool {
        self.boards >= 2
    }

    /// Rain, wind, cold, and smoke pass freely when open or shattered with no boards.
    pub fn lets_weather_through(&self) -> bool {
        (self.open || self.broken) && self.boards == 0
    }

    /// Actors can climb or vault through when open or shattered with no boards.
    pub fn can_climb_through(&self) -> bool {
        (self.open || self.broken) && self.boards == 0
    }
}

impl crate::universe::Structural for WindowState {
    fn condition(&self) -> crate::universe::site_upgrades::PhysicalCondition {
        let glass_max = Self::DEFAULT_GLASS_HP.round() as u32;
        let glass_hp = if self.broken {
            0
        } else {
            self.glass_hp.clamp(0.0, Self::DEFAULT_GLASS_HP).round() as u32
        };
        let board_unit = Self::DEFAULT_BOARD_HP.round() as u32;
        let board_max = u32::from(self.boards) * board_unit;
        let board_hp = if self.boards > 0 {
            u32::from(self.boards - 1) * board_unit
                + self.board_hp.clamp(0.0, Self::DEFAULT_BOARD_HP).round() as u32
        } else {
            0
        };
        crate::universe::site_upgrades::PhysicalCondition {
            hp: glass_hp + board_hp,
            max_hp: glass_max + board_max,
        }
    }

    fn apply_structural_damage(&mut self, dmg: u32) -> u32 {
        let before = self.condition().hp;
        if dmg > 0 {
            self.apply_damage(dmg as f32);
        }
        before.saturating_sub(self.condition().hp)
    }

    fn repair_structural(&mut self, amount: u32) -> u32 {
        if amount == 0 {
            return 0;
        }
        let before = self.condition().hp;
        if self.damaged_board() {
            self.reinforce();
        } else if self.broken && self.boards == 0 {
            self.repair_glass();
        } else if !self.broken && self.glass_hp < Self::DEFAULT_GLASS_HP {
            self.glass_hp = (self.glass_hp + amount as f32).min(Self::DEFAULT_GLASS_HP);
        }
        self.condition().hp.saturating_sub(before)
    }
}

/// Per-building utility circuit (power breaker, lights, water pressure, and room air state).
/// Drives real interior ceiling lights, switches, breaker boxes, sinks, showers, and appliances.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BuildingCircuit {
    pub breaker_on: bool,
    pub grid_powered: bool,
    pub local_generator_kw: f32,
    pub lights_on: bool,
    pub water_pressure: f32,
    pub room_temp_c: f32,
    pub room_oxygen: f32,
    pub room_smoke: f32,
    pub room_wetness: f32,
}

impl Default for BuildingCircuit {
    fn default() -> Self {
        Self::new_residential()
    }
}

impl BuildingCircuit {
    pub fn new_residential() -> Self {
        Self {
            breaker_on: true,
            grid_powered: true,
            local_generator_kw: 0.0,
            lights_on: true,
            water_pressure: 1.0,
            room_temp_c: 20.5,
            room_oxygen: 1.0,
            room_smoke: 0.0,
            room_wetness: 0.0,
        }
    }

    pub fn has_power(&self) -> bool {
        self.breaker_on && (self.grid_powered || self.local_generator_kw > 0.1)
    }

    pub fn has_water(&self) -> bool {
        self.water_pressure > 0.15
    }

    pub fn toggle_breaker(&mut self) -> bool {
        self.breaker_on = !self.breaker_on;
        self.breaker_on
    }

    pub fn toggle_lights(&mut self) -> bool {
        self.lights_on = !self.lights_on;
        self.lights_on
    }

    pub fn ceiling_lights_lit(&self) -> bool {
        self.lights_on && self.has_power()
    }
}

#[cfg(test)]
mod shell_tests {
    use super::*;

    fn room(w: f32, h: f32, l: f32, openings: Vec<Opening>) -> RoomDef {
        RoomDef {
            origin: Vec3::ZERO,
            interior: Vec3::new(w, h, l),
            wall_thickness: 0.2,
            openings,
            floor: true,
            ceiling: true,
        }
    }

    #[test]
    fn fill_run_uses_largest_modules_first() {
        assert_eq!(
            fill_run(8.0, &[4.0, 2.0, 1.0]),
            vec![(0.0, 4.0), (4.0, 4.0)]
        );
        assert_eq!(
            fill_run(7.0, &[4.0, 2.0, 1.0]),
            vec![(0.0, 4.0), (4.0, 2.0), (6.0, 1.0)]
        );
    }

    #[test]
    fn fill_run_stops_rather_than_overhanging() {
        // 3 m of run with only 4 m modules: nothing fits.
        assert!(fill_run(3.0, &[4.0]).is_empty());
    }

    #[test]
    fn a_plain_room_has_four_walls_of_segments() {
        let r = room(8.0, 3.0, 8.0, vec![]);
        let slots = shell_slots(&r, &[4.0, 2.0, 1.0]);
        let walls: Vec<&ShellSlot> = slots.iter().filter(|s| s.kind == SlotKind::Wall).collect();
        // 8 m per side at 4 m modules = 2 segments, four sides.
        assert_eq!(walls.len(), 8, "expected 8 wall segments");
        assert!(walls.iter().all(|s| (s.height - 3.0).abs() < 1e-4));
    }

    #[test]
    fn floor_and_ceiling_tile_the_interior() {
        let r = room(8.0, 3.0, 4.0, vec![]);
        let slots = shell_slots(&r, &[4.0]);
        let floors = slots.iter().filter(|s| s.kind == SlotKind::Floor).count();
        let ceils = slots.iter().filter(|s| s.kind == SlotKind::Ceiling).count();
        // 8x4 at 4 m tiles = 2 tiles each.
        assert_eq!(floors, 2);
        assert_eq!(ceils, 2);
    }

    #[test]
    fn a_door_claims_exactly_one_segment() {
        let r = room(
            8.0,
            3.0,
            8.0,
            vec![Opening {
                side: Side::South,
                offset: -2.0,
                width: 1.2,
                sill: 0.0,
                door: true,
            }],
        );
        let slots = shell_slots(&r, &[4.0]);
        let doors: Vec<&ShellSlot> = slots
            .iter()
            .filter(|s| s.opening == Some(SlotOpening::Door))
            .collect();
        assert_eq!(doors.len(), 1, "one door segment, got {}", doors.len());
        assert_eq!(doors[0].kind, SlotKind::Wall);
    }

    #[test]
    fn a_window_is_distinct_from_a_door() {
        let r = room(
            4.0,
            3.0,
            4.0,
            vec![Opening {
                side: Side::North,
                offset: 0.0,
                width: 1.0,
                sill: 1.0,
                door: false,
            }],
        );
        let slots = shell_slots(&r, &[4.0]);
        assert_eq!(
            slots
                .iter()
                .filter(|s| s.opening == Some(SlotOpening::Window))
                .count(),
            1
        );
        assert_eq!(
            slots
                .iter()
                .filter(|s| s.opening == Some(SlotOpening::Door))
                .count(),
            0
        );
    }

    #[test]
    fn a_floorless_roofless_room_is_walls_only() {
        let mut r = room(4.0, 3.0, 4.0, vec![]);
        r.floor = false;
        r.ceiling = false;
        let slots = shell_slots(&r, &[4.0]);
        assert!(slots.iter().all(|s| s.kind == SlotKind::Wall));
        assert_eq!(slots.len(), 4);
    }

    #[test]
    fn wall_segments_start_on_the_interior_boundary() {
        let r = room(4.0, 3.0, 4.0, vec![]);
        let slots = shell_slots(&r, &[4.0]);
        for s in slots.iter().filter(|s| s.kind == SlotKind::Wall) {
            // Every wall start sits on the interior rectangle.
            let on_x = (s.position.x.abs() - 2.0).abs() < 1e-3;
            let on_z = (s.position.z.abs() - 2.0).abs() < 1e-3;
            assert!(
                on_x || on_z,
                "wall at {:?} is not on the boundary",
                s.position
            );
        }
    }
}

#[cfg(test)]
mod shape_tests {
    use super::*;

    /// Half-extents in metres, structure convention (y up).
    fn e(x: f32, y: f32, z: f32) -> Vec3 {
        Vec3::new(x, y, z)
    }

    #[test]
    fn floor_slab_is_a_slab() {
        // 8m x 8m floor, 20cm thick.
        assert_eq!(classify(e(4.0, 0.1, 4.0)), PartShape::Slab);
    }

    #[test]
    fn wall_panel_is_a_panel() {
        // 4m long, 20cm thick, 3m tall.
        assert_eq!(classify(e(2.0, 1.5, 0.1)), PartShape::Panel);
        // Same wall turned the other way.
        assert_eq!(classify(e(0.1, 1.5, 2.0)), PartShape::Panel);
    }

    #[test]
    fn pillar_is_a_post() {
        // 40cm square, 3m tall.
        assert_eq!(classify(e(0.2, 1.5, 0.2)), PartShape::Post);
    }

    #[test]
    fn pipe_is_a_beam() {
        // 6m long, 30cm through.
        assert_eq!(classify(e(3.0, 0.15, 0.15)), PartShape::Beam);
    }

    #[test]
    fn crate_is_a_block() {
        assert_eq!(classify(e(0.6, 0.6, 0.6)), PartShape::Block);
    }

    #[test]
    fn small_prop_is_clutter() {
        assert_eq!(classify(e(0.1, 0.2, 0.15)), PartShape::Clutter);
    }

    #[test]
    fn unmeasured_is_unknown() {
        assert_eq!(classify(Vec3::ZERO), PartShape::Unknown);
    }

    #[test]
    fn scale_is_applied_before_classifying() {
        // A clutter-sized box scaled up ten times is architecture.
        let p = PartDef {
            class: "x".into(),
            asset: None,
            offset: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            scale: 10.0,
            extent: e(0.2, 0.15, 0.02),
            pivot: Vec3::ZERO,
        };
        assert_eq!(p.shape(), PartShape::Panel);
    }

    const TEST_KIT: KitNames = KitNames {
        wall: "SM_Wall",
        floor: "SM_Floor",
        units_per_metre: 100.0,
        openings: &[
            (SlotOpening::Door, 400, 300, "SM_WallDoor_400x300"),
            (SlotOpening::Window, 400, 300, "SM_WallWindow_400x300"),
        ],
        walls: &[(400, 400, "SM_Wall_400x401")],
    };

    fn slot(kind: SlotKind, w: f32, h: f32, opening: Option<SlotOpening>) -> ShellSlot {
        ShellSlot {
            kind,
            position: Vec3::ZERO,
            yaw: 0.0,
            width: w,
            height: h,
            opening,
        }
    }

    #[test]
    fn a_part_is_named_by_its_size_in_the_kits_units() {
        assert_eq!(TEST_KIT.wall_at(200, 300), "SM_Wall_200x300");
        assert_eq!(TEST_KIT.units(4.0), 400);
    }

    /// Some parts lie about their size in their name.
    #[test]
    fn a_listed_wall_uses_its_exact_name() {
        assert_eq!(TEST_KIT.wall_at(400, 400), "SM_Wall_400x401");
    }

    /// A 2 by 4 tile and a 4 by 2 tile are one part turned round.
    #[test]
    fn a_floor_tile_is_named_the_same_either_way_round() {
        assert_eq!(TEST_KIT.floor_at(200, 400), TEST_KIT.floor_at(400, 200));
        assert_eq!(TEST_KIT.floor_at(400, 200), "SM_Floor_200x400");
    }

    #[test]
    fn a_slot_with_an_opening_gets_the_part_for_it() {
        let s = slot(SlotKind::Wall, 4.0, 3.0, Some(SlotOpening::Door));
        assert_eq!(TEST_KIT.mesh_for(&s), "SM_WallDoor_400x300");
        let s = slot(SlotKind::Wall, 4.0, 3.0, Some(SlotOpening::Window));
        assert_eq!(TEST_KIT.mesh_for(&s), "SM_WallWindow_400x300");
    }

    /// The kit has no doorway at this size, so a solid wall goes
    /// in. A hole would be worse than a missing door.
    #[test]
    fn an_unavailable_opening_falls_back_to_a_solid_wall() {
        let s = slot(SlotKind::Wall, 1.0, 3.0, Some(SlotOpening::Door));
        assert_eq!(TEST_KIT.mesh_for(&s), "SM_Wall_100x300");
    }

    #[test]
    fn floors_and_ceilings_use_the_floor_part() {
        for kind in [SlotKind::Floor, SlotKind::Ceiling] {
            let s = slot(kind, 4.0, 2.0, None);
            assert_eq!(TEST_KIT.mesh_for(&s), "SM_Floor_200x400");
        }
    }

    #[test]
    fn a_room_from_nothing_takes_the_defaults() {
        let r = room_from_json(&serde_json::json!({}));
        assert_eq!(r.interior, Vec3::new(8.0, 3.0, 8.0));
        assert!(r.floor);
        assert!(!r.ceiling, "a ceiling would hide what was built");
        // A door south, a window on each of the other three.
        assert_eq!(r.openings.len(), 4);
        assert_eq!(r.openings.iter().filter(|o| o.door).count(), 1);
    }

    #[test]
    fn room_json_reads_the_interior_not_the_outside() {
        let r = room_from_json(&serde_json::json!({"width": 5.0, "length": 12.0, "height": 4.0}));
        assert_eq!(r.interior, Vec3::new(5.0, 4.0, 12.0));
    }

    #[test]
    fn openings_can_be_turned_off() {
        let r = room_from_json(&serde_json::json!({"door": false, "windows": false}));
        assert!(r.openings.is_empty());
    }

    fn at(x: f32, y: f32, z: f32) -> PartDef {
        PartDef {
            class: "x".into(),
            asset: None,
            offset: Vec3::new(x, y, z),
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            scale: 1.0,
            extent: e(0.5, 0.5, 0.5),
            pivot: Vec3::ZERO,
        }
    }

    /// Two clusters ten metres apart, with a radius of three, are
    /// two things and not one.
    #[test]
    fn nearby_parts_group_and_distant_ones_do_not() {
        let mut parts = Vec::new();
        for i in 0..4 {
            parts.push(at(i as f32 * 0.5, 0.0, 0.0));
        }
        for i in 0..4 {
            parts.push(at(10.0 + i as f32 * 0.5, 0.0, 0.0));
        }
        let groups = group_nearby(&parts, 3.0, 2, 100);
        assert_eq!(groups.len(), 2, "got {} group(s)", groups.len());
        assert_eq!(groups[0].len(), 4);
        assert_eq!(groups[1].len(), 4);
    }

    #[test]
    fn a_group_below_the_minimum_is_dropped() {
        let parts: Vec<PartDef> = (0..3).map(|i| at(i as f32 * 0.1, 0.0, 0.0)).collect();
        assert!(group_nearby(&parts, 1.0, 5, 100).is_empty());
    }

    /// Over the maximum, only the seed is dropped and the rest
    /// regroup. A dense area yields smaller things rather than
    /// nothing at all.
    #[test]
    fn an_oversized_group_regroups_smaller() {
        let parts: Vec<PartDef> = (0..3).map(|i| at(i as f32 * 0.1, 0.0, 0.0)).collect();
        let groups = group_nearby(&parts, 1.0, 1, 2);
        assert!(
            !groups.is_empty(),
            "a dense area should still yield something"
        );
        assert!(
            groups.iter().all(|g| g.len() <= 2),
            "every group must respect the maximum"
        );
    }

    /// Height must not split a group, or an upper floor becomes
    /// its own building.
    #[test]
    fn height_does_not_separate_parts() {
        let parts = vec![at(0.0, 0.0, 0.0), at(0.5, 40.0, 0.0)];
        let groups = group_nearby(&parts, 3.0, 2, 100);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].len(), 2);
    }

    /// A group comes back centred on itself, sitting on y = 0, so
    /// it can be put down anywhere.
    #[test]
    fn a_group_is_recentred_on_its_own_middle() {
        let parts = vec![at(100.0, 5.0, 100.0), at(102.0, 7.0, 100.0)];
        let groups = group_nearby(&parts, 5.0, 2, 100);
        assert_eq!(groups.len(), 1);
        let g = &groups[0];
        let mid_x: f32 = g.iter().map(|p| p.offset.x).sum::<f32>() / g.len() as f32;
        let mid_z: f32 = g.iter().map(|p| p.offset.z).sum::<f32>() / g.len() as f32;
        let low_y = g.iter().map(|p| p.offset.y).fold(f32::MAX, f32::min);
        assert!(mid_x.abs() < 1e-4, "x middle was {mid_x}");
        assert!(mid_z.abs() < 1e-4, "z middle was {mid_z}");
        assert!(low_y.abs() < 1e-4, "lowest point was {low_y}");
    }

    #[test]
    fn no_part_lands_in_two_groups() {
        let parts: Vec<PartDef> = (0..12).map(|i| at(i as f32 * 0.4, 0.0, 0.0)).collect();
        let groups = group_nearby(&parts, 1.0, 2, 100);
        let total: usize = groups.iter().map(|g| g.len()).sum();
        assert!(total <= parts.len(), "{total} placed from {}", parts.len());
    }

    fn structure(name: &str) -> StructureDef {
        StructureDef {
            name: name.into(),
            wall_color: CONCRETE_WALL,
            floor_color: CONCRETE_FLOOR,
            rooms: Vec::new(),
            stairs: Vec::new(),
            hatches: Vec::new(),
            furniture: Vec::new(),
            lights: Vec::new(),
            parts: Vec::new(),
        }
    }

    #[test]
    fn a_library_forgets_the_oldest_past_its_cap() {
        let mut lib = Library::new(3);
        for i in 0..5 {
            lib.add(structure(&format!("s{i}")));
        }
        assert_eq!(lib.len(), 3);
        // The first two are gone, the last three remain.
        let drawn = lib.draw(50);
        assert!(drawn.iter().all(|s| s.name != "s0" && s.name != "s1"));
    }

    #[test]
    fn an_empty_library_draws_nothing() {
        assert!(Library::new(10).draw(5).is_empty());
        // A cap of zero holds nothing at all.
        let mut none = Library::new(0);
        none.add(structure("s"));
        assert!(none.is_empty());
    }

    #[test]
    fn add_best_keeps_the_biggest_and_drops_the_rest() {
        let mut lib = Library::new(10);
        let mut small = structure("small");
        small.parts = vec![at(0.0, 0.0, 0.0)];
        let mut big = structure("big");
        big.parts = (0..9).map(|i| at(i as f32, 0.0, 0.0)).collect();
        let mut middling = structure("middling");
        middling.parts = (0..4).map(|i| at(i as f32, 0.0, 0.0)).collect();

        let kept = lib.add_best(vec![small, big, middling], 2);
        assert_eq!(kept, 2);
        let names: Vec<&str> = lib.items().iter().map(|s| s.name.as_str()).collect();
        assert!(names.contains(&"big") && names.contains(&"middling"));
        assert!(!names.contains(&"small"), "the litter should be dropped");
    }

    #[test]
    fn add_best_with_fewer_than_asked_keeps_them_all() {
        let mut lib = Library::new(10);
        assert_eq!(lib.add_best(vec![structure("a")], 5), 1);
    }

    #[test]
    fn draw_between_stays_within_its_bounds() {
        let mut lib = Library::new(10);
        lib.add(structure("a"));
        for _ in 0..200 {
            let n = lib.draw_between(2, 5).len();
            assert!((2..=5).contains(&n), "drew {n}");
        }
        // Reversed bounds must not panic.
        assert_eq!(lib.draw_between(4, 2).len(), 4);
    }

    #[test]
    fn capture_names_and_colours_every_group() {
        let parts: Vec<PartDef> = (0..4).map(|i| at(i as f32 * 0.5, 0.0, 0.0)).collect();
        let got = capture(
            "a_square",
            &parts,
            3.0,
            2,
            100,
            CONCRETE_WALL,
            CONCRETE_FLOOR,
        );
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].name, "a_square");
        assert_eq!(got[0].wall_color, CONCRETE_WALL);
        assert_eq!(got[0].parts.len(), 4);
    }

    #[test]
    fn a_draw_returns_what_was_asked_for() {
        let mut lib = Library::new(10);
        lib.add(structure("only"));
        let drawn = lib.draw(4);
        // With replacement, so one structure can fill a draw of
        // four; that is what makes a row of similar buildings.
        assert_eq!(drawn.len(), 4);
        assert!(drawn.iter().all(|s| s.name == "only"));
    }

    #[test]
    fn ground_half_size_turns_with_yaw() {
        let p = PartDef {
            class: "x".into(),
            asset: None,
            offset: Vec3::ZERO,
            yaw: std::f32::consts::FRAC_PI_2,
            pitch: 0.0,
            roll: 0.0,
            scale: 1.0,
            extent: e(2.0, 1.5, 0.1),
            pivot: Vec3::ZERO,
        };
        let (hx, hz) = p.ground_half_size();
        // Turned 90 degrees, the long axis now runs the other way.
        assert!((hx - 0.1).abs() < 1e-4, "hx was {hx}");
        assert!((hz - 2.0).abs() < 1e-4, "hz was {hz}");
    }
}

/// Spatial placement zone for any 3D world model (`Coherence-14`).
/// One canonical classification shared by spawners, `Town::audit_placement`,
/// and live `overlap_audit` so no model spawns inside the wrong zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlacementZone {
    /// Must sit inside a building shell (or underground `y < -0.5`).
    Interior,
    /// Must sit outside all buildings and off street asphalt.
    ExteriorLot,
    /// Mounted on a building's exterior facade (stoop, awning, window boards).
    WallFacade,
    /// Wild flora or boulders: must sit outside `Town::clears_flora`.
    Wilderness,
    /// Building shell or architectural fixture (walls, floors, roofs, doors, windows).
    Structural,
    /// Dynamic actors, vehicles, dropped pickups, and flexible containers.
    Dynamic,
}

/// Canonical `PlacementZone` for a model name (`Coherence-14`).
pub fn placement_zone_for(model: &str) -> PlacementZone {
    let m = model.trim();
    if m.starts_with("wall")
        || m.starts_with("roof")
        || matches!(
            m,
            "floor"
                | "chimney"
                | "door"
                | "window"
                | "stairs"
                | "furniture"
                | "bunker hatch"
                | "ceiling light"
                | "light switch"
        )
    {
        return PlacementZone::Structural;
    }
    if matches!(m, "front stoop" | "store awning" | "window boards") {
        return PlacementZone::WallFacade;
    }
    if matches!(
        m,
        "yard fence"
            | "for sale sign"
            | "garden bed"
            | "mailbox"
            | "bike rack"
            | "park bench"
            | "trash can"
            | "dump pile"
            | "nest box"
            | "gas pump"
            | "fire hydrant"
            | "streetlight"
            | "power pole"
            | "substation"
            | "rowboat"
            | "car wreck"
            | "pond valve"
    ) {
        return PlacementZone::ExteriorLot;
    }
    if matches!(
        m,
        "bed"
            | "couch"
            | "armchair"
            | "waiting chairs"
            | "stove"
            | "fridge"
            | "freezer"
            | "pantry"
            | "kitchen cabinet"
            | "kitchen counter"
            | "dresser"
            | "closet"
            | "nightstand"
            | "safe"
            | "bathtub"
            | "toilet"
            | "toilet bowl"
            | "vanity"
            | "sink"
            | "dining table"
            | "tv stand"
            | "bookshelf"
            | "lamp"
            | "candle"
            | "smoke detector"
            | "breaker box"
            | "heater"
            | "air conditioner"
            | "fireplace"
            | "wood stove"
            | "furnace"
            | "washer"
            | "dryer"
            | "shop counter"
            | "pizza oven"
            | "baking bench"
            | "butcher block"
            | "bar counter"
            | "pool table"
            | "card table"
            | "exam table"
            | "medicine cabinet"
            | "mayor's desk"
            | "sheriff's desk"
            | "council table"
            | "office desk"
            | "work desk"
            | "library shelves"
            | "lumber rack"
            | "garage workbench"
            | "craft_n_bench"
            | "gun locker"
            | "altar"
            | "relay cabinet"
            | "extinguisher"
            | "evidence shelves"
            | "tv"
            | "phone"
            | "cash register"
    ) {
        return PlacementZone::Interior;
    }
    if m != "ornamental tree"
        && (m.contains("pine")
            || m.contains("oak")
            || m.contains("birch")
            || m.contains("bush")
            || m.contains("boulder")
            || m == "rock"
            || m == "tree")
    {
        return PlacementZone::Wilderness;
    }
    PlacementZone::Dynamic
}

/// Whether 3D AABB overlap between two models is intentional (`Coherence-14`).
/// Any overlap not listed here is reported as a placement bug.
pub fn expected_overlap(a_model: &str, b_model: &str) -> bool {
    fn is_surface(m: &str) -> bool {
        matches!(
            m,
            "office desk"
                | "work desk"
                | "dining table"
                | "cafe table"
                | "kitchen counter"
                | "shop counter"
                | "bar counter"
                | "garage workbench"
                | "craft_n_bench"
                | "butcher block"
                | "dresser"
                | "nightstand"
                | "tv stand"
                | "council table"
                | "baking bench"
                | "mayor's desk"
                | "sheriff's desk"
                | "supply crate"
        )
    }
    fn is_tabletop(m: &str) -> bool {
        matches!(
            m,
            "tv" | "radio"
                | "lamp"
                | "candle"
                | "phone"
                | "cash register"
                | "medicine cabinet"
                | "extinguisher"
                | "coffee"
                | "note"
                | "book"
                | "newspaper"
        )
    }
    fn is_facade(m: &str) -> bool {
        matches!(m, "window boards" | "store awning" | "front stoop")
    }
    fn is_shell(m: &str) -> bool {
        m.starts_with("wall") || matches!(m, "door" | "window" | "floor")
    }
    fn is_flora(m: &str) -> bool {
        matches!(
            m,
            "tree"
                | "pine tree"
                | "ornamental tree"
                | "oak"
                | "birch"
                | "bush"
                | "berry bush"
                | "rock"
                | "boulder"
        )
    }
    (is_surface(a_model) && is_tabletop(b_model))
        || (is_surface(b_model) && is_tabletop(a_model))
        || (a_model == "bunker hatch" && b_model == "floor")
        || (b_model == "bunker hatch" && a_model == "floor")
        || (is_facade(a_model) && is_shell(b_model))
        || (is_facade(b_model) && is_shell(a_model))
        || (is_flora(a_model) && is_flora(b_model))
        || (a_model == "ornamental tree" && b_model == "park bench")
        || (b_model == "ornamental tree" && a_model == "park bench")
        || (is_flora(a_model) && b_model == "streetlight")
        || (is_flora(b_model) && a_model == "streetlight")
        || (a_model == "bike rack" && b_model == "bike")
        || (b_model == "bike rack" && a_model == "bike")
}

/// Procedural NPC-authored architectural & interior style (`Living-Arch 1`).
/// Derived deterministically from the building's resident/owner NPC (occupation,
/// wealth tier, and personality axes) so every building feels handcrafted by the
/// specific person who lives or works there.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnerBuildingStyle {
    pub archetype: &'static str,
    pub wall_rgb: Rgb,
    pub floor_rgb: Rgb,
    pub roof_rgb: Rgb,
    pub trim_rgb: Rgb,
    pub yard_prop: Option<&'static str>,
    pub interior_prop: Option<&'static str>,
    pub plaque: String,
}

impl OwnerBuildingStyle {
    /// Derive a distinct lived-in exterior & interior building style from an owner NPC's
    /// seed, neighborhood tier, occupation, and personality axes (`Living-Arch 1`).
    pub fn derive(
        seed: u64,
        tier: u32,
        occupation: &str,
        courage: f32,
        diligence: f32,
        hoarding: f32,
    ) -> Self {
        let occ = occupation.to_ascii_lowercase();
        let h = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let variant = ((h >> 16) as usize) % 4;
        let (archetype, wall_rgb, floor_rgb, roof_rgb, trim_rgb, yard_prop, interior_prop) =
            if occ.contains("baker") || occ.contains("cafe") || occ.contains("diner") {
                (
                    "Baker Hearth",
                    [0.92, 0.84, 0.70],
                    [0.54, 0.38, 0.26],
                    [0.72, 0.34, 0.22],
                    [0.44, 0.28, 0.18],
                    Some("park bench"),
                    Some("baking bench"),
                )
            } else if occ.contains("mechanic") || occ.contains("hardware") || occ.contains("smith")
            {
                (
                    "Mechanic Workshop",
                    [0.64, 0.68, 0.72],
                    [0.40, 0.42, 0.44],
                    [0.32, 0.36, 0.42],
                    [0.58, 0.30, 0.20],
                    Some("bike rack"),
                    Some("garage workbench"),
                )
            } else if occ.contains("medic") || occ.contains("clinic") || occ.contains("doctor") {
                (
                    "Coastal Clinic Cottage",
                    [0.90, 0.92, 0.90],
                    [0.58, 0.56, 0.50],
                    [0.24, 0.46, 0.50],
                    [0.20, 0.52, 0.54],
                    Some("park bench"),
                    Some("medicine cabinet"),
                )
            } else if occ.contains("police") || occ.contains("sheriff") || occ.contains("guard") {
                (
                    "Civic Watch House",
                    [0.74, 0.76, 0.80],
                    [0.44, 0.40, 0.36],
                    [0.22, 0.28, 0.40],
                    [0.18, 0.24, 0.38],
                    None,
                    Some("radio"),
                )
            } else if hoarding > 0.55 || (courage < 0.25 && tier <= 2) {
                (
                    "Prepper Homestead",
                    [0.56, 0.58, 0.50],
                    [0.38, 0.34, 0.28],
                    [0.34, 0.38, 0.32],
                    [0.32, 0.30, 0.26],
                    Some("dump pile"),
                    Some("craft_n_bench"),
                )
            } else if diligence > 0.55 || variant == 0 {
                (
                    "Gardener Cottage",
                    [0.86, 0.82, 0.72],
                    [0.52, 0.40, 0.28],
                    [0.44, 0.54, 0.38],
                    [0.34, 0.46, 0.32],
                    Some("garden bed"),
                    Some("bookshelf"),
                )
            } else if tier >= 3 || variant == 1 {
                (
                    "Merchant Villa",
                    [0.94, 0.86, 0.74],
                    [0.60, 0.44, 0.30],
                    [0.74, 0.38, 0.24],
                    [0.62, 0.46, 0.32],
                    Some("park bench"),
                    Some("radio"),
                )
            } else if variant == 2 {
                (
                    "Coastal Studio",
                    [0.82, 0.88, 0.90],
                    [0.56, 0.48, 0.38],
                    [0.30, 0.42, 0.54],
                    [0.26, 0.38, 0.50],
                    Some("bike rack"),
                    Some("bookshelf"),
                )
            } else {
                (
                    "Timber Townhouse",
                    [0.78, 0.68, 0.56],
                    [0.46, 0.34, 0.24],
                    [0.48, 0.32, 0.24],
                    [0.38, 0.26, 0.18],
                    Some("garden bed"),
                    Some("craft_n_bench"),
                )
            };
        let note_mood = if hoarding > 0.5 {
            "stocked for any storm"
        } else if diligence > 0.5 {
            "kept neat and freshly painted"
        } else if courage > 0.5 {
            "built sturdy with open shutters"
        } else {
            "sun-warmed and lived in"
        };
        let plaque = format!("{archetype} ({note_mood})");
        Self {
            archetype,
            wall_rgb,
            floor_rgb,
            roof_rgb,
            trim_rgb,
            yard_prop,
            interior_prop,
            plaque,
        }
    }
}

/// Unified modular building piece kind exported from any `StructureDef` (`Build-Unify 1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModularPieceKind {
    Foundation,
    Floor,
    Wall,
    Doorway,
    Window,
    Roof,
    Stairs,
}

/// One grid-snapped modular piece emitted by `StructureDef::to_modular_pieces` (`Build-Unify 1`).
/// `edge`: `0 = North, 1 = East, 2 = South, 3 = West` (ignored for cell-filling slabs/roofs/stairs).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ModularPieceSpec {
    pub kind: ModularPieceKind,
    pub cell_x: i32,
    pub cell_z: i32,
    pub level: u32,
    pub edge: u8,
    pub grade: u8,
}

impl StructureDef {
    /// Convert this generated building (`StructureDef`) into the unified 3 m modular
    /// piece vocabulary shared with player/NPC Rust+Atlas `building::Build` (`Build-Unify 1`).
    pub fn to_modular_pieces(&self, default_grade: u8) -> Vec<ModularPieceSpec> {
        const CELL: f32 = 3.0;
        let mut out: Vec<ModularPieceSpec> = Vec::new();
        let mut seen_cells: std::collections::BTreeSet<(i32, i32, u32, u8)> =
            std::collections::BTreeSet::new();
        let mut seen_edges: std::collections::BTreeSet<(i32, i32, u32, u8)> =
            std::collections::BTreeSet::new();

        for room in &self.rooms {
            let level = (room.origin.y / 3.0).round().max(0.0) as u32;
            let min_cx = ((room.origin.x - room.interior.x * 0.5) / CELL).floor() as i32;
            let max_cx = ((room.origin.x + room.interior.x * 0.5 - 0.05) / CELL).floor() as i32;
            let min_cz = ((room.origin.z - room.interior.z * 0.5) / CELL).floor() as i32;
            let max_cz = ((room.origin.z + room.interior.z * 0.5 - 0.05) / CELL).floor() as i32;

            for cx in min_cx..=max_cx {
                for cz in min_cz..=max_cz {
                    if room.floor && seen_cells.insert((cx, cz, level, 0)) {
                        let kind = if level == 0 {
                            ModularPieceKind::Foundation
                        } else {
                            ModularPieceKind::Floor
                        };
                        out.push(ModularPieceSpec {
                            kind,
                            cell_x: cx,
                            cell_z: cz,
                            level,
                            edge: 0,
                            grade: default_grade,
                        });
                    }
                    if room.ceiling && seen_cells.insert((cx, cz, level, 1)) {
                        out.push(ModularPieceSpec {
                            kind: ModularPieceKind::Roof,
                            cell_x: cx,
                            cell_z: cz,
                            level: level + 1,
                            edge: 0,
                            grade: default_grade,
                        });
                    }
                }
            }

            let opening_kind_for = |side: Side| -> ModularPieceKind {
                if let Some(op) = room.openings.iter().find(|o| o.side == side) {
                    if op.sill > 0.2 {
                        ModularPieceKind::Window
                    } else {
                        ModularPieceKind::Doorway
                    }
                } else {
                    ModularPieceKind::Wall
                }
            };

            let mid_cx = (min_cx + max_cx) / 2;
            let mid_cz = (min_cz + max_cz) / 2;
            for cx in min_cx..=max_cx {
                // North edge (min_cz, side 0) & South edge (max_cz, side 2)
                if seen_edges.insert((cx, min_cz, level, 0)) {
                    let k = if cx == mid_cx {
                        opening_kind_for(Side::North)
                    } else {
                        ModularPieceKind::Wall
                    };
                    out.push(ModularPieceSpec {
                        kind: k,
                        cell_x: cx,
                        cell_z: min_cz,
                        level,
                        edge: 0,
                        grade: default_grade,
                    });
                }
                if seen_edges.insert((cx, max_cz, level, 2)) {
                    let k = if cx == mid_cx {
                        opening_kind_for(Side::South)
                    } else {
                        ModularPieceKind::Wall
                    };
                    out.push(ModularPieceSpec {
                        kind: k,
                        cell_x: cx,
                        cell_z: max_cz,
                        level,
                        edge: 2,
                        grade: default_grade,
                    });
                }
            }
            for cz in min_cz..=max_cz {
                // East edge (max_cx, side 1) & West edge (min_cx, side 3)
                if seen_edges.insert((max_cx, cz, level, 1)) {
                    let k = if cz == mid_cz {
                        opening_kind_for(Side::East)
                    } else {
                        ModularPieceKind::Wall
                    };
                    out.push(ModularPieceSpec {
                        kind: k,
                        cell_x: max_cx,
                        cell_z: cz,
                        level,
                        edge: 1,
                        grade: default_grade,
                    });
                }
                if seen_edges.insert((min_cx, cz, level, 3)) {
                    let k = if cz == mid_cz {
                        opening_kind_for(Side::West)
                    } else {
                        ModularPieceKind::Wall
                    };
                    out.push(ModularPieceSpec {
                        kind: k,
                        cell_x: min_cx,
                        cell_z: cz,
                        level,
                        edge: 3,
                        grade: default_grade,
                    });
                }
            }
        }

        for st in &self.stairs {
            let cx = (st.base.x / CELL).floor() as i32;
            let cz = (st.base.z / CELL).floor() as i32;
            let level = (st.base.y / 3.0).round().max(0.0) as u32;
            out.push(ModularPieceSpec {
                kind: ModularPieceKind::Stairs,
                cell_x: cx,
                cell_z: cz,
                level,
                edge: 0,
                grade: default_grade,
            });
        }
        out
    }

    /// Ground-floor building shell extents `(min_side, max_side, min_front, max_front)`
    /// projected onto `(front.perp(), front)` in structure-local XZ coordinates (`Coherence-14`).
    pub fn local_footprint(&self, front: Vec2) -> Option<(f32, f32, f32, f32)> {
        let f = front.normalize_or_zero();
        if f.length_squared() < 1e-4 {
            return None;
        }
        let s = f.perp();
        let mut min_s = f32::INFINITY;
        let mut max_s = f32::NEG_INFINITY;
        let mut min_f = f32::INFINITY;
        let mut max_f = f32::NEG_INFINITY;
        let mut any = false;
        for room in &self.rooms {
            if room.origin.y.abs() > 0.6 {
                continue;
            }
            let hx = room.interior.x * 0.5 + room.wall_thickness;
            let hz = room.interior.z * 0.5 + room.wall_thickness;
            for sx in [-1.0_f32, 1.0] {
                for sz in [-1.0_f32, 1.0] {
                    let p = Vec2::new(room.origin.x + sx * hx, room.origin.z + sz * hz);
                    let ps = p.dot(s);
                    let pf = p.dot(f);
                    min_s = min_s.min(ps);
                    max_s = max_s.max(ps);
                    min_f = min_f.min(pf);
                    max_f = max_f.max(pf);
                    any = true;
                }
            }
        }
        any.then_some((min_s, max_s, min_f, max_f))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two rooms side by side, walls 0.2 m as the building generator
    /// makes them: the west room has a door east, the east room a plain
    /// gap west (monument.rs authors connected rooms that way). On the
    /// tiles, the two floors connect: no wall seals the gap.
    #[test]
    fn furniture_cannot_partition_a_room_between_two_doors() {
        let room = RoomDef {
            origin: Vec3::ZERO,
            interior: Vec3::new(6.0, 3.0, 6.0),
            wall_thickness: 0.2,
            openings: [Side::North, Side::South]
                .map(|side| Opening {
                    side,
                    offset: 0.0,
                    width: DOOR_BLOCK,
                    sill: 0.0,
                    door: true,
                })
                .to_vec(),
            floor: true,
            ceiling: true,
        };
        for (width, accepted) in [(6.0, false), (5.0, false), (4.0, true)] {
            let def = StructureDef {
                name: "through room".into(),
                wall_color: [0.5; 3],
                floor_color: [0.3; 3],
                rooms: vec![room.clone()],
                stairs: vec![],
                hatches: vec![],
                furniture: vec![SolidDef {
                    center: Vec3::new(-3.0 + width / 2.0, 0.5, 0.5),
                    size: Vec3::new(width, 1.0, 1.0),
                    color: [0.5; 3],
                    model: None,
                    yaw: 0.0,
                }],
                lights: vec![],
                parts: vec![],
            };
            assert_eq!(
                tile_plan(&def)
                    .iter()
                    .any(|r| r.kind == TileKind::Furniture),
                accepted
            );
        }
    }

    #[test]
    fn a_doorway_between_rooms_is_open_on_the_tiles() {
        let room = |x: f32, opening: Opening| RoomDef {
            origin: Vec3::new(x, 0.0, 0.0),
            interior: Vec3::new(5.3, 3.0, 6.0),
            wall_thickness: 0.2,
            openings: vec![opening],
            floor: true,
            ceiling: true,
        };
        let gap = |side| Opening {
            side,
            offset: 0.4,
            width: 1.2,
            sill: 0.0,
            door: false,
        };
        let def = StructureDef {
            name: "two rooms".to_string(),
            wall_color: [0.5; 3],
            floor_color: [0.3; 3],
            rooms: vec![
                room(
                    0.0,
                    Opening {
                        door: true,
                        ..gap(Side::East)
                    },
                ),
                room(5.5, gap(Side::West)),
            ],
            stairs: vec![],
            hatches: vec![],
            // A crate right behind the doorway: the doorway stays usable.
            furniture: vec![SolidDef {
                center: Vec3::new(3.5, 0.5, 0.5),
                size: Vec3::ONE,
                color: [0.5, 0.4, 0.2],
                model: None,
                yaw: 0.0,
            }],
            lights: vec![],
            parts: vec![],
        };
        let mut open = std::collections::HashSet::new();
        for r in tile_plan(&def) {
            if !r.kind.solid() {
                for x in r.from..r.to {
                    open.insert((x, r.row));
                }
            }
        }
        // Walk the open tiles from the west room's middle.
        let mut seen = std::collections::HashSet::from([(0, 0)]);
        let mut todo = vec![(0, 0)];
        while let Some((x, z)) = todo.pop() {
            for n in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
                if open.contains(&n) && seen.insert(n) {
                    todo.push(n);
                }
            }
        }
        assert!(
            seen.contains(&(5, 0)),
            "the east room's floor is reached through the doorway"
        );
    }

    /// A 6 by 8 m room with a 1.2 m door north and a bed: 48 floor
    /// tiles, a ring of wall tiles, one door tile in the north ring, the
    /// bed on the tiles it covers.
    #[test]
    fn a_room_on_the_tile_grid() {
        let def = StructureDef {
            name: "room".to_string(),
            wall_color: [0.5; 3],
            floor_color: [0.3; 3],
            rooms: vec![RoomDef {
                origin: Vec3::ZERO,
                interior: Vec3::new(6.0, 3.0, 8.0),
                wall_thickness: 0.2,
                openings: vec![Opening {
                    side: Side::North,
                    offset: 0.0,
                    width: 1.2,
                    sill: 0.0,
                    door: true,
                }],
                floor: true,
                ceiling: true,
            }],
            stairs: vec![],
            hatches: vec![],
            furniture: vec![SolidDef {
                center: Vec3::new(-2.4, 0.25, 3.0),
                size: Vec3::new(1.0, 0.5, 2.0),
                color: [0.3, 0.35, 0.55],
                model: None,
                yaw: 0.0,
            }],
            lights: vec![],
            parts: vec![],
        };
        let runs = tile_plan(&def);
        let count = |kind| {
            runs.iter()
                .filter(|r| r.kind == kind)
                .map(|r| r.to - r.from)
                .sum::<i32>()
        };
        assert_eq!(count(TileKind::Door), 1, "one door tile");
        assert_eq!(count(TileKind::Furniture), 2, "the bed on two tiles");
        assert_eq!(
            count(TileKind::Floor),
            48 - 2,
            "the floor under all but the bed"
        );
        // The ring round 6 by 8 is 8 by 10 less the inside: 32 tiles, one a door.
        assert_eq!(count(TileKind::Wall), 32 - 1);
        let door = runs.iter().find(|r| r.kind == TileKind::Door).unwrap();
        assert_eq!(door.row, -5, "in the north wall");
        // Every run on whole tiles, and no two runs on one tile.
        let mut seen = rustc_hash::FxHashSet::default();
        for r in &runs {
            for x in r.from..r.to {
                assert!(seen.insert((x, r.row)), "tile ({x}, {}) twice", r.row);
            }
        }
    }

    fn room(origin: Vec3) -> RoomDef {
        RoomDef {
            origin,
            interior: Vec3::new(6.0, 3.0, 8.0),
            wall_thickness: 0.2,
            openings: vec![],
            floor: true,
            ceiling: true,
        }
    }

    fn def(rooms: Vec<RoomDef>) -> StructureDef {
        StructureDef {
            name: "test".to_string(),
            wall_color: CONCRETE_WALL,
            floor_color: CONCRETE_FLOOR,
            rooms,
            stairs: vec![],
            hatches: vec![],
            furniture: vec![],
            lights: vec![],
            parts: vec![],
        }
    }

    /// A room on the ground over a room below, a hatch in the ground
    /// floor: its tiles are the hatch's hole on the ground's plan, not
    /// floor; the ground is left open over it; the level below has its own
    /// floor; the hinge edge runs along the hatch's side.
    #[test]
    fn a_hatch_is_a_hole_in_its_floor_left_open_to_below() {
        let mut d = def(vec![room(Vec3::ZERO), room(Vec3::new(0.0, -3.0, 0.0))]);
        d.hatches.push(Hatch {
            level: 0.0,
            min: (1, -2),
            size: (2, 4),
            hinge: Side::East,
        });
        let kind_at = |plan: &[TileRun], t: (i32, i32)| {
            plan.iter()
                .find(|r| r.row == t.1 && t.0 >= r.from && t.0 < r.to)
                .map(|r| r.kind)
        };
        let ground = tile_plan_at(&d, 0.0);
        let hole = d.hatches[0].tiles();
        assert_eq!(hole.len(), 8);
        assert!(
            hole.iter()
                .all(|t| kind_at(&ground, *t) == Some(TileKind::Hatch)),
            "the hole is the hatch's on the ground"
        );
        assert_eq!(
            kind_at(&ground, (0, 0)),
            Some(TileKind::Floor),
            "the rest is floor"
        );
        let below = tile_plan_at(&d, -3.0);
        assert!(
            hole.iter()
                .all(|t| kind_at(&below, *t) == Some(TileKind::Floor)),
            "the room below keeps its floor"
        );
        let open = open_to_below(&d);
        assert!(
            hole.iter().all(|t| open.contains(t)) && open.len() == hole.len(),
            "the ground open over the hole only: {open:?}"
        );
        let ([a, b], across, width) = d.hatches[0].hinge_edge();
        assert_eq!(
            (a, b),
            (Vec2::new(3.0, -2.0), Vec2::new(3.0, 2.0)),
            "the east edge"
        );
        assert_eq!((across, width), (Vec2::NEG_X, 2.0));
    }

    #[test]
    fn overlapping_room_interiors_are_rejected() {
        assert!(validate(&def(vec![room(Vec3::ZERO), room(Vec3::new(1.0, 0.0, 0.0))])).is_err());
    }

    #[test]
    fn touching_rooms_are_legal() {
        // Stacked (shared floor/ceiling plane) and side by side
        // (shared wall plane).
        assert!(validate(&def(vec![room(Vec3::ZERO), room(Vec3::new(0.0, 3.0, 0.0))])).is_ok());
        assert!(validate(&def(vec![room(Vec3::ZERO), room(Vec3::new(6.0, 0.0, 0.0))])).is_ok());
    }

    #[test]
    fn the_ground_floor_plan_has_the_floor_and_solid_walls_and_no_roof() {
        let mut r = room(Vec3::ZERO);
        r.openings.push(Opening {
            side: Side::North,
            offset: 0.0,
            width: 1.2,
            sill: 0.0,
            door: true,
        });
        let plan = floor_plan(&parts_of(&def(vec![r.clone()])), 0.0);
        assert!(
            plan.iter().all(|p| p.kind != PartKind::Ceiling),
            "no roof in a plan"
        );
        let floors: Vec<&PlanPart> = plan.iter().filter(|p| p.kind == PartKind::Floor).collect();
        assert_eq!(floors.len(), 1);
        assert!(!floors[0].solid, "the floor is walked on");
        let walls: Vec<&PlanPart> = plan.iter().filter(|p| p.kind == PartKind::Wall).collect();
        assert_eq!(walls.len(), 5);
        assert!(walls.iter().all(|w| w.solid));
        // Nothing solid in the doorway: the plan leaves the gap open.
        let gap = Vec2::new(0.0, -4.1);
        assert!(!plan.iter().any(|p| p.solid
            && gap.x > p.min.x
            && gap.x < p.max.x
            && gap.y > p.min.y
            && gap.y < p.max.y));
        // The door fills that gap, closed.
        let doors = doors_of(&def(vec![r]));
        assert_eq!(doors.len(), 1);
        assert!(
            (doors[0].center.x - gap.x).abs() < 1e-4 && (doors[0].center.z - gap.y).abs() < 0.2
        );
        assert!((doors[0].size.x - 1.2).abs() < 1e-4);
    }

    #[test]
    fn an_upper_floor_is_not_in_the_ground_floor_plan() {
        let lower = room(Vec3::ZERO);
        let upper = room(Vec3::new(0.0, 3.0, 0.0));
        let parts = parts_of(&def(vec![lower, upper]));
        let ground = floor_plan(&parts, 0.0);
        let first = floor_plan(&parts, 3.0);
        assert_eq!(
            ground.iter().filter(|p| p.kind == PartKind::Floor).count(),
            1
        );
        assert_eq!(
            first.iter().filter(|p| p.kind == PartKind::Floor).count(),
            1
        );
        assert_eq!(
            ground.iter().filter(|p| p.kind == PartKind::Wall).count(),
            4
        );
        assert_eq!(first.iter().filter(|p| p.kind == PartKind::Wall).count(), 4);
    }

    #[test]
    fn a_room_with_a_doorway_becomes_seven_parts_and_a_hit_finds_the_wall() {
        let mut r = room(Vec3::ZERO);
        r.openings.push(Opening {
            side: Side::North,
            offset: 0.0,
            width: 1.2,
            sill: 0.0,
            door: true,
        });
        let d = def(vec![r]);
        let mut parts = parts_of(&d);
        // Three whole walls, two segments beside the doorway, floor,
        // ceiling.
        assert_eq!(parts.len(), 7);
        assert_eq!(parts.iter().filter(|p| p.kind == PartKind::Wall).count(), 5);

        // A point in the east wall band (x 3.0 to 3.2).
        let hit = part_at(&parts, Vec3::new(3.1, 1.0, 0.0)).expect("the east wall");
        assert_eq!(parts[hit].kind, PartKind::Wall);
        // The doorway gap has no part.
        assert!(part_at(&parts, Vec3::new(0.0, 1.0, -4.1)).is_none());

        // Damage short of death keeps it; death removes it. The
        // part goes through the one damage function.
        let def = crate::combat::DamageDef {
            name: "test".to_string(),
            amount: 40.0,
            kind: crate::combat::DamageType::Blunt,
            knockback: 0.0,
            ignores_armor: false,
            self_scale: 1.0,
            falloff: crate::combat::Falloff::NONE,
        };
        let swing = Hit {
            def: &def,
            self_inflicted: false,
            distance: 1.0,
            location_scale: 1.0,
        };
        let first = damage(&mut parts, hit, &swing).unwrap();
        assert!(!first.removed);
        assert_eq!(first.result.damage_dealt, 40.0);
        assert_eq!(parts.len(), 7);
        assert!(!damage(&mut parts, hit, &swing).unwrap().removed);
        assert!(
            damage(&mut parts, hit, &swing).unwrap().removed,
            "120 of 100 health"
        );
        assert_eq!(parts.len(), 6);
        assert!(part_at(&parts, Vec3::new(3.1, 1.0, 0.0)).is_none());
        assert!(damage(&mut parts, 99, &swing).is_none());
    }

    #[test]
    fn monument_def_composes_structures() {
        let warehouse = def(vec![room(Vec3::ZERO)]);
        let shack = def(vec![room(Vec3::ZERO)]);
        let monument = MonumentDef {
            name: "roadside stop".to_string(),
            kind: "roadside stop".to_string(),
            members: vec![
                MonumentMember {
                    structure: warehouse,
                    offset: Vec3::ZERO,
                },
                MonumentMember {
                    structure: shack,
                    offset: Vec3::new(15.0, 0.0, 0.0),
                },
            ],
            loot_spots: vec![
                LootSpot {
                    position: Vec3::new(0.0, 0.3, 0.0),
                    danger: 1,
                },
                LootSpot {
                    position: Vec3::new(15.0, 0.3, 0.0),
                    danger: 1,
                },
            ],
            npc_spots: vec![NpcSpot {
                position: Vec3::new(7.0, 0.0, 3.0),
                danger: 1,
                who: None,
            }],
            gates: vec![],
            props: vec![],
            good_for: Default::default(),
        };
        assert_eq!(monument.members.len(), 2);
        assert_eq!(monument.loot_spots.len(), 2);
        assert_eq!(monument.npc_spots.len(), 1);
        assert!(monument.gates.is_empty());
    }

    #[test]
    fn window_state_supports_open_shatter_boarding_sight_and_repair() {
        let mut w = WindowState::intact();
        assert!(w.blocks_movement());
        assert!(!w.blocks_sight());
        assert!(!w.can_climb_through());
        assert!(!w.lets_weather_through());

        // Open and close sash cleanly.
        assert_eq!(w.toggle_open(), Ok(true));
        assert!(!w.blocks_movement());
        assert!(w.can_climb_through());
        assert!(w.lets_weather_through());
        assert_eq!(w.apply_damage(15.0), WindowHitOutcome::PassedThrough);
        assert_eq!(w.toggle_open(), Ok(false));

        // Crack then shatter closed glass.
        assert_eq!(w.apply_damage(10.0), WindowHitOutcome::Cracked);
        assert!(!w.broken);
        assert_eq!(w.apply_damage(15.0), WindowHitOutcome::ShatteredGlass);
        assert!(w.broken);
        assert!(!w.blocks_movement());
        assert!(w.can_climb_through());
        assert!(w.toggle_open().is_err());
        assert_eq!(w.apply_damage(20.0), WindowHitOutcome::PassedThrough);

        // Repair shattered glass.
        assert!(w.repair_glass());
        assert!(!w.broken);
        assert!(w.blocks_movement());

        // Board up window: 1 plank blocks movement but still lets sight peek through; 2+ blocks sight.
        assert!(w.add_board());
        assert_eq!(w.boards, 1);
        assert!(w.blocks_movement());
        assert!(!w.blocks_sight());
        assert!(w.toggle_open().is_err());
        assert!(w.add_board());
        assert_eq!(w.boards, 2);
        assert!(w.blocks_sight());
        assert!(w.add_board());
        assert!(!w.add_board()); // max 3

        // Damage breaks boards off one by one before touching glass.
        assert_eq!(w.apply_damage(20.0), WindowHitOutcome::BoardDamaged);
        assert_eq!(w.apply_damage(20.0), WindowHitOutcome::BoardBroken);
        assert_eq!(w.boards, 2);
        assert_eq!(w.apply_damage(40.0), WindowHitOutcome::BoardBroken);
        assert_eq!(w.boards, 1);
        assert!(!w.blocks_sight());
        assert_eq!(w.apply_damage(40.0), WindowHitOutcome::BoardBroken);
        assert_eq!(w.boards, 0);
        assert!(!w.broken);
    }

    #[test]
    fn building_circuit_gates_lights_and_appliances_on_breaker_and_water() {
        let mut c = BuildingCircuit::new_residential();
        assert!(c.has_power());
        assert!(c.has_water());
        assert!(c.ceiling_lights_lit());

        assert!(!c.toggle_lights());
        assert!(!c.ceiling_lights_lit());
        assert!(c.toggle_lights());
        assert!(c.ceiling_lights_lit());

        // Tripping the building's breaker kills lights even while town grid is live.
        assert!(!c.toggle_breaker());
        assert!(!c.has_power());
        assert!(!c.ceiling_lights_lit());
        assert!(c.toggle_breaker());

        // Town blackout kills grid power unless a local generator is running.
        c.grid_powered = false;
        assert!(!c.has_power());
        c.local_generator_kw = 2.5;
        assert!(c.has_power());
        assert!(c.ceiling_lights_lit());

        // Water pump outage drops pressure below usable threshold.
        c.water_pressure = 0.0;
        assert!(!c.has_water());
    }

    #[test]
    fn placement_zones_and_expected_overlap_contract() {
        assert_eq!(placement_zone_for("yard fence"), PlacementZone::ExteriorLot);
        assert_eq!(
            placement_zone_for("for sale sign"),
            PlacementZone::ExteriorLot
        );
        assert_eq!(placement_zone_for("park bench"), PlacementZone::ExteriorLot);
        assert_eq!(
            placement_zone_for("store awning"),
            PlacementZone::WallFacade
        );
        assert_eq!(placement_zone_for("bed"), PlacementZone::Interior);
        assert_eq!(placement_zone_for("pine"), PlacementZone::Wilderness);
        assert_eq!(placement_zone_for("wall wood"), PlacementZone::Structural);

        assert!(expected_overlap("office desk", "tv"));
        assert!(expected_overlap("tv", "office desk"));
        assert!(expected_overlap("dining table", "candle"));
        assert!(expected_overlap("bunker hatch", "floor"));
        assert!(!expected_overlap("yard fence", "bed"));
        assert!(!expected_overlap("storage box", "storage box"));
        assert!(!expected_overlap("store awning", "evidence shelves"));
        assert!(!expected_overlap("fireplace", "armchair"));
        assert!(expected_overlap("tree", "pine tree"));
        assert!(!expected_overlap("tree", "bed"));
        assert!(expected_overlap("ornamental tree", "park bench"));
        assert!(expected_overlap("tree", "streetlight"));
        assert!(expected_overlap("tree", "rock"));
    }

    #[test]
    fn inward_wall_yaw_and_turned_orient_furniture_inward_in_all_rotations() {
        let room_sz = Vec2::new(6.0, 6.0);
        // Furniture against the north wall (-z) should face south (+z => yaw = 0).
        let north_yaw = inward_wall_yaw(Vec2::new(0.0, -2.5), room_sz, 0);
        assert!(
            north_yaw.abs() < 1e-4,
            "north wall should face +Z, got {north_yaw}"
        );
        // Furniture against the east wall (+x) should face west (-x => yaw = -PI/2).
        let east_yaw = inward_wall_yaw(Vec2::new(2.5, 0.0), room_sz, 0);
        assert!(
            (east_yaw + std::f32::consts::FRAC_PI_2).abs() < 1e-4,
            "east wall should face -X, got {east_yaw}"
        );

        let def = StructureDef {
            name: "yaw_test".to_string(),
            wall_color: [0.5; 3],
            floor_color: [0.3; 3],
            rooms: vec![RoomDef {
                origin: Vec3::ZERO,
                interior: Vec3::new(6.0, 3.4, 6.0),
                wall_thickness: 0.2,
                openings: vec![],
                floor: true,
                ceiling: true,
            }],
            stairs: vec![],
            hatches: vec![],
            furniture: vec![SolidDef {
                center: Vec3::new(0.0, 0.5, -2.5),
                size: Vec3::new(1.0, 1.0, 0.6),
                color: [0.5; 3],
                model: Some("fridge".to_string()),
                yaw: north_yaw,
            }],
            lights: vec![],
            parts: vec![],
        };
        for q in 0..4u32 {
            let rot = turned(&def, q);
            let f = &rot.furniture[0];
            let expected = inward_wall_yaw(Vec2::new(0.0, -2.5), room_sz, q);
            let diff = (f.yaw - expected).sin().abs();
            assert!(
                diff < 1e-4,
                "quarter {q}: yaw {} != expected {expected}",
                f.yaw
            );
        }
    }
}
