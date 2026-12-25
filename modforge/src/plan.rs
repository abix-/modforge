//! A town place's floor plan (topside-town "What the town has": "a real
//! building with every room it has, everything in it working"): the
//! house's way of building (house.rs: named rooms on a grid of columns
//! and rows, the ways between them, the ways out, windows on the front,
//! each room's furniture and a light), as data, so every place the town
//! has (the grocery store, the diner, the clinic) is one `PlanDef` built
//! by the one `build`. What a place holds that is used (its shelves, its
//! cash register, its stove) are its `things`, put in the world by the
//! game where `things_of` says.

use glam::{Vec2, Vec3};
use serde::Deserialize;

use crate::house::quarters_for;
use crate::monument::{Roll, WALL, door, spaced, window};
use crate::structure::{
    LightDef, Opening, Rgb, RoomDef, SLAB, Side, SolidDef, StairDef, StructureDef, inward_wall_yaw,
    turned, validate,
};

/// One place's plan, a blueprint read from the game's content (topside's
/// content/places.yaml). Columns run west to east, rows front to back
/// (the front +z, toward its street).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanDef {
    /// Its name; the content's key for it, filled in by the reader.
    #[serde(default)]
    pub name: String,
    /// What it is, for whoever reads the content.
    #[serde(default)]
    pub about: String,
    /// Whether it stands at the edge of town (else on main street).
    #[serde(default)]
    pub edge: bool,
    /// The rooms' interior sizes, metres.
    pub columns: Vec<f32>,
    pub rows: Vec<f32>,
    pub rooms: Vec<PlanRoom>,
    #[serde(default)]
    pub ways: Vec<PlanWay>,
    #[serde(default)]
    pub exits: Vec<PlanExit>,
    #[serde(default)]
    pub furniture: Vec<PlanFurniture>,
    #[serde(default)]
    pub things: Vec<PlanThing>,
    #[serde(default)]
    pub outside: Vec<PlanOutside>,
    /// The stairs, each from a room up to the room over it (topside-town
    /// "Every place different": "a tier 3 house, so that means it would
    /// be 2 stories").
    #[serde(default)]
    pub stairs: Vec<PlanStair>,
    pub walls: Vec<Rgb>,
    pub floor: Rgb,
    #[serde(rename = "furniture colour")]
    pub furniture_color: Rgb,
    pub height: f32,
}

/// A room by (column, row), named.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanRoom {
    pub at: (usize, usize),
    pub name: String,
    /// Its storey, 0 the ground floor.
    #[serde(default)]
    pub level: u32,
}

/// A switchback returning to the south doorway on the next floor.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanStair {
    pub from: (usize, usize),
    #[serde(default)]
    pub level: u32,
}

/// Clear width of each flight.
pub const PLAN_STAIR_WIDTH: f32 = 1.2;

/// A way between rooms: from a room east or north, with a door hung or
/// an open way.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanWay {
    pub from: (usize, usize),
    pub side: Side,
    #[serde(default)]
    pub door: bool,
    /// The storey it is on.
    #[serde(default)]
    pub level: u32,
    /// A hidden way: its door reads as wall and opens from a hidden
    /// switch (topside todo Secrets 1).
    #[serde(default)]
    pub hidden: bool,
}

/// Where each hidden way's door stands, on the ground, the plan turned to
/// face `front` (topside todo Secrets 1): the middle of the wall the way
/// is in.
pub fn hidden_doors(def: &PlanDef, front: Vec2) -> Vec<Vec2> {
    def.ways
        .iter()
        .filter(|w| w.hidden)
        .filter_map(|w| {
            let (c, r) = w.from;
            let other = match w.side {
                Side::East => (c + 1, r),
                Side::North => (c, r + 1),
                _ => return None,
            };
            if other.0 >= def.columns.len() || other.1 >= def.rows.len() {
                return None;
            }
            let (here, there) = (room_at(def, c, r), room_at(def, other.0, other.1));
            let wall = match w.side {
                Side::East => Vec3::new(
                    here.x + (there.x - here.x).signum() * def.columns[c] / 2.0,
                    0.0,
                    here.z,
                ),
                _ => Vec3::new(
                    here.x,
                    0.0,
                    here.z + (there.z - here.z).signum() * def.rows[r] / 2.0,
                ),
            };
            Some(turn(wall, front))
        })
        .collect()
}

/// A way out: a room, its outside wall, and the way's width.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanExit {
    pub from: (usize, usize),
    pub side: Side,
    pub width: f32,
}

/// A piece of furniture in the first room of its name: where it sits as
/// a share of the room (-0.5 to 0.5 across and along), its size, and the
/// model it is drawn as (`SolidDef::model`), none a block.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanFurniture {
    pub room: String,
    pub at: [f32; 2],
    pub size: [f32; 3],
    #[serde(default)]
    pub model: Option<String>,
}

/// A thing used in the place: its name and where it stands as a share of
/// the first room of that name.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanThing {
    pub thing: String,
    pub room: String,
    pub at: [f32; 2],
}

/// A thing standing outside the place (a farm's fields, a gas station's
/// pumps): its name and where, metres from the plan's middle, +z its
/// front.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanOutside {
    pub thing: String,
    pub at: [f32; 2],
}

/// Where a room's middle is on the ground floor, from the plan's middle,
/// unturned.
fn room_at(def: &PlanDef, c: usize, r: usize) -> Vec3 {
    let xs = spaced(&def.columns, 1.0);
    let zs = spaced(&def.rows, -1.0);
    let mid = Vec3::new(
        (xs[0] + xs[xs.len() - 1]) / 2.0,
        0.0,
        (zs[0] + zs[zs.len() - 1]) / 2.0,
    )
    .round();
    Vec3::new(xs[c], 0.0, zs[r]) - mid
}

/// How high a storey's floor is.
fn level_height(def: &PlanDef, level: u32) -> f32 {
    level as f32 * def.height
}

/// A point of the unturned plan, turned to face `front`, on the ground.
fn turn(p: Vec3, front: Vec2) -> Vec2 {
    (0..quarters_for(front)).fold(Vec2::new(p.x, p.z), |p, _| Vec2::new(-p.y, p.x))
}

/// The place `def` builds, facing `front`, varied by `seed` (its wall
/// colour and its windows).
pub fn build(def: &PlanDef, front: Vec2, seed: u64) -> StructureDef {
    let mut roll = Roll::new(seed);
    let wall_color = *roll.pick(&def.walls);
    let (last_col, last_row) = (def.columns.len() - 1, def.rows.len() - 1);
    let mut rooms = Vec::new();
    let mut furniture = Vec::new();
    let mut lights = Vec::new();
    let mut stairs = Vec::new();
    for PlanRoom {
        at: (c, r),
        name,
        level,
    } in &def.rooms
    {
        let (c, r, level) = (*c, *r, *level);
        let (w, l) = (def.columns[c], def.rows[r]);
        let origin = room_at(def, c, r) + Vec3::Y * level_height(def, level);
        // A room with one over it has that room's floor for its ceiling;
        // a room a stair comes up into is open over the flight.
        let covered = def
            .rooms
            .iter()
            .any(|o| o.at == (c, r) && o.level == level + 1);
        let stair_below = level > 0
            && def
                .stairs
                .iter()
                .any(|s| s.from == (c, r) && s.level + 1 == level);
        let climbing = def
            .stairs
            .iter()
            .any(|s| s.from == (c, r) && s.level == level);
        let west = -w * 0.5 + 1.6;
        let east = west + 2.0 * PLAN_STAIR_WIDTH;
        if climbing {
            // Both flights use exactly the tread count used by parts_of. The
            // shared north landing and south apron divide the remaining depth.
            // Match the room's snapped wall grid so the turn and doorway
            // retain their full depth, even in an odd-width room.
            let origin = Vec3::new(
                (origin.x - w * 0.5).round() + w * 0.5,
                origin.y,
                (origin.z - l * 0.5).round() + l * 0.5,
            );
            let rise = def.height * 0.5;
            let run = crate::structure::stair_steps(rise) as f32 * crate::structure::STEP_DEPTH;
            let apron = (l - run) * 0.5;
            let south = run * 0.5;
            stairs.push(StairDef {
                base: origin + Vec3::new(west + PLAN_STAIR_WIDTH * 0.5, 0.0, south),
                side: Side::North,
                width: PLAN_STAIR_WIDTH,
                rise,
                landing: 0.0,
            });
            stairs.push(StairDef {
                base: origin + Vec3::new(east - PLAN_STAIR_WIDTH * 0.5, rise, -south),
                side: Side::South,
                width: PLAN_STAIR_WIDTH,
                rise,
                landing: 0.0,
            });
            // The engine places stair solids on top of the level slab.
            let mut deck = |x0: f32, x1: f32, z0: f32, z1: f32, y: f32| {
                if x1 <= x0 || z1 <= z0 {
                    return;
                }
                furniture.push(SolidDef {
                    center: origin + Vec3::new((x0 + x1) * 0.5, y - SLAB * 0.5, (z0 + z1) * 0.5),
                    size: Vec3::new(x1 - x0, SLAB, z1 - z0),
                    color: def.floor,
                    model: None,
                    yaw: 0.0,
                });
            };
            deck(west, east, -l * 0.5, -south, rise);
            deck(-w * 0.5, w * 0.5, south, south + apron, def.height);
            deck(-w * 0.5, west, -l * 0.5, south, def.height);
            deck(east, w * 0.5, -l * 0.5, south, def.height);
        }
        let mut openings: Vec<Opening> = Vec::new();
        for &PlanWay {
            from: (wc, wr),
            side,
            door: hung,
            level: on,
            ..
        } in &def.ways
        {
            if on != level {
                continue;
            }
            let other = match side {
                Side::East => (wc + 1, wr),
                Side::North => (wc, wr + 1),
                _ => continue,
            };
            if (wc, wr) == (c, r) {
                openings.push(Opening {
                    door: hung,
                    ..door(side, 0.0)
                });
            } else if other == (c, r) {
                let back = if side == Side::East {
                    Side::West
                } else {
                    Side::South
                };
                openings.push(Opening {
                    door: false,
                    ..door(back, 0.0)
                });
            }
        }
        for &PlanExit { from, side, width } in &def.exits {
            if from == (c, r) && level == 0 {
                // An exit needs a whole door block, including both posts.
                // Rounding the clear panel width to one tile seals the route.
                let mut opening = door(side, 0.0);
                opening.width = opening.width.max(width);
                openings.push(opening);
            }
        }
        // Windows on the front's outside walls a door is not on, and by
        // chance on the sides.
        let outside = [
            (Side::South, r == 0),
            (Side::West, c == 0),
            (Side::East, c == last_col),
            (Side::North, r == last_row),
        ];
        for (side, out) in outside {
            if !out || openings.iter().any(|o| o.side == side) {
                continue;
            }
            let run = if matches!(side, Side::North | Side::South) {
                w
            } else {
                l
            };
            if side == Side::South || (side != Side::North && roll.chance(500)) {
                let s = (run / 2.0 - 1.0).max(0.0);
                openings.push(window(side, roll.measure(-s, s)));
            }
        }
        rooms.push(RoomDef {
            origin,
            interior: Vec3::new(w, def.height, l),
            wall_thickness: WALL,
            openings,
            floor: !stair_below,
            ceiling: !covered,
        });
        for f in def.furniture.iter().filter(|f| &f.room == name) {
            let ([fx, fz], [sx, sy, sz]) = (f.at, f.size);
            let size = Vec3::new(sx.min(w - 0.4), sy, sz.min(l - 0.4));
            let dx = (fx * w).clamp(
                -(w / 2.0 - size.x / 2.0 - 0.1),
                w / 2.0 - size.x / 2.0 - 0.1,
            );
            let dz = (fz * l).clamp(
                -(l / 2.0 - size.z / 2.0 - 0.1),
                l / 2.0 - size.z / 2.0 - 0.1,
            );
            // Keep rendered furniture and its solid together outside both flights.
            let (dx, size) = if climbing && dx + size.x * 0.5 > west && dx - size.x * 0.5 < east {
                let span = w * 0.5 - east - 0.3;
                let size = Vec3::new(size.x.min(span.max(0.1)), size.y, size.z);
                (east + 0.15 + size.x * 0.5, size)
            } else {
                (dx, size)
            };
            let model = f.model.clone().filter(|m| !m.is_empty());
            let yaw = inward_wall_yaw(Vec2::new(dx, dz), Vec2::new(w, l), 0);
            furniture.push(SolidDef {
                center: origin + Vec3::new(dx, size.y / 2.0, dz),
                size,
                color: def.furniture_color,
                model,
                yaw,
            });
        }
        lights.push(LightDef {
            position: origin + Vec3::new(0.0, def.height - 0.4, 0.0),
            color: [1.0, 0.95, 0.85],
            intensity: 400_000.0,
        });
    }
    let plan = StructureDef {
        name: def.name.clone(),
        wall_color,
        floor_color: def.floor,
        rooms,
        stairs,
        hatches: Vec::new(),
        furniture,
        lights,
        parts: Vec::new(),
    };
    if let Err(e) = validate(&plan) {
        debug_assert!(false, "the {} plan is legal: {e}", def.name);
    }
    turned(&plan, quarters_for(front))
}

/// Each room's name and where someone stands in it when the place is
/// made: toward its front, from the place's middle, turned to face
/// `front` (as `house::home_spots`).
pub fn room_spots(def: &PlanDef, front: Vec2) -> Vec<(&str, Vec2)> {
    def.rooms
        .iter()
        .map(|room| {
            let (c, r) = room.at;
            (
                room.name.as_str(),
                turn(
                    room_at(def, c, r) + Vec3::new(0.0, 0.0, 0.35 * def.rows[r]),
                    front,
                ),
            )
        })
        .collect()
}

/// Unturned room-local `(dx, dz, size_x, size_z)` for one furniture piece in a room.
fn room_furniture_local(
    def: &PlanDef,
    c: usize,
    r: usize,
    level: u32,
    f: &PlanFurniture,
) -> (f32, f32, f32, f32) {
    let (w, l) = (def.columns[c], def.rows[r]);
    let climbing = def
        .stairs
        .iter()
        .any(|s| s.from == (c, r) && s.level == level);
    let west = -w * 0.5 + 1.6;
    let east = west + 2.0 * PLAN_STAIR_WIDTH;
    let ([fx, fz], [sx, sy, sz]) = (f.at, f.size);
    let size = Vec3::new(sx.min(w - 0.4), sy, sz.min(l - 0.4));
    let dx = (fx * w).clamp(
        -(w / 2.0 - size.x / 2.0 - 0.1),
        w / 2.0 - size.x / 2.0 - 0.1,
    );
    let dz = (fz * l).clamp(
        -(l / 2.0 - size.z / 2.0 - 0.1),
        l / 2.0 - size.z / 2.0 - 0.1,
    );
    let (dx, size) = if climbing && dx + size.x * 0.5 > west && dx - size.x * 0.5 < east {
        let span = w * 0.5 - east - 0.3;
        let size = Vec3::new(size.x.min(span.max(0.1)), size.y, size.z);
        (east + 0.15 + size.x * 0.5, size)
    } else {
        (dx, size)
    };
    (dx, dz, size.x, size.z)
}

/// Building-local `(center_xz, half_extents_xz)` for every ground-floor furniture
/// item in `def`, turned to face `front`.
pub fn room_furniture_footprints(def: &PlanDef, front: Vec2) -> Vec<(Vec2, Vec2)> {
    let odd_turn = quarters_for(front) % 2 == 1;
    let mut out = Vec::new();
    for PlanRoom {
        at: (c, r),
        name,
        level,
    } in &def.rooms
    {
        if *level != 0 {
            continue;
        }
        let (c, r) = (*c, *r);
        let origin = room_at(def, c, r);
        for f in def.furniture.iter().filter(|f| &f.room == name) {
            let (dx, dz, sx, sz) = room_furniture_local(def, c, r, 0, f);
            let center_xz = turn(origin + Vec3::new(dx, 0.0, dz), front);
            let half = if odd_turn {
                Vec2::new(sz * 0.5, sx * 0.5)
            } else {
                Vec2::new(sx * 0.5, sz * 0.5)
            };
            out.push((center_xz, half));
        }
    }
    out
}

/// Build a room-local `WorldFootprints` pre-populated with furniture, doorway aprons,
/// and outer wall boundaries so indoor `PlanThing` placement stays inside the room
/// and clear of furniture and doorways.
fn build_room_footprints(
    def: &PlanDef,
    room: &PlanRoom,
) -> crate::universe::space::WorldFootprints {
    use crate::universe::space::{FootprintKind, FootprintRect, WorldFootprints};

    let (c, r) = room.at;
    let (w, l) = (def.columns[c], def.rows[r]);
    let mut fp = WorldFootprints::default();

    // Reserve room walls outside interior bounds so placement cannot step out of the room.
    let pad = 20.0;
    let wall_inset = 0.1;
    fp.reserve(FootprintRect {
        kind: FootprintKind::BUILDING,
        min_x: -w * 0.5 - pad,
        min_z: -l * 0.5 - pad,
        max_x: -w * 0.5 + wall_inset,
        max_z: l * 0.5 + pad,
    });
    fp.reserve(FootprintRect {
        kind: FootprintKind::BUILDING,
        min_x: w * 0.5 - wall_inset,
        min_z: -l * 0.5 - pad,
        max_x: w * 0.5 + pad,
        max_z: l * 0.5 + pad,
    });
    fp.reserve(FootprintRect {
        kind: FootprintKind::BUILDING,
        min_x: -w * 0.5 - pad,
        min_z: -l * 0.5 - pad,
        max_x: w * 0.5 + pad,
        max_z: -l * 0.5 + wall_inset,
    });
    fp.reserve(FootprintRect {
        kind: FootprintKind::BUILDING,
        min_x: -w * 0.5 - pad,
        min_z: l * 0.5 - wall_inset,
        max_x: w * 0.5 + pad,
        max_z: l * 0.5 + pad,
    });

    for f in def.furniture.iter().filter(|f| f.room == room.name) {
        let (dx, dz, sx, sz) = room_furniture_local(def, c, r, room.level, f);
        fp.reserve_center(
            FootprintKind::FURNITURE,
            Vec2::new(dx, dz),
            Vec2::new(sx * 0.5, sz * 0.5),
        );
    }

    let mut reserve_apron = |side: Side, width: f32| {
        let half_w = width.max(1.2) * 0.5 + 0.2;
        let depth = 0.6;
        match side {
            Side::South => fp.reserve_center(
                FootprintKind::DOOR_APRON,
                Vec2::new(0.0, l * 0.5 - depth),
                Vec2::new(half_w, depth),
            ),
            Side::North => fp.reserve_center(
                FootprintKind::DOOR_APRON,
                Vec2::new(0.0, -l * 0.5 + depth),
                Vec2::new(half_w, depth),
            ),
            Side::East => fp.reserve_center(
                FootprintKind::DOOR_APRON,
                Vec2::new(w * 0.5 - depth, 0.0),
                Vec2::new(depth, half_w),
            ),
            Side::West => fp.reserve_center(
                FootprintKind::DOOR_APRON,
                Vec2::new(-w * 0.5 + depth, 0.0),
                Vec2::new(depth, half_w),
            ),
        }
    };

    for &PlanWay {
        from: (wc, wr),
        side,
        level: on,
        ..
    } in &def.ways
    {
        if on != room.level {
            continue;
        }
        let other = match side {
            Side::East => (wc + 1, wr),
            Side::North => (wc, wr + 1),
            _ => continue,
        };
        if (wc, wr) == (c, r) {
            reserve_apron(side, 1.2);
        } else if other == (c, r) {
            let back = if side == Side::East {
                Side::West
            } else {
                Side::South
            };
            reserve_apron(back, 1.2);
        }
    }
    if room.level == 0 {
        for &PlanExit { from, side, width } in &def.exits {
            if from == (c, r) {
                reserve_apron(side, width);
            }
        }
    }

    fp
}

/// Where each of the place's things stands in 3D (x, height, z), from its
/// middle, turned to face `front`. Upstairs rooms carry their storey's floor
/// height (`level * (height + SLAB)`). Indoor things resolve overlaps against
/// room furniture and doorway aprons inside the room's interior bounds.
pub fn things_of(def: &PlanDef, front: Vec2) -> Vec<(&str, Vec3)> {
    use crate::universe::space::FootprintKind;

    let mut room_fps: std::collections::BTreeMap<
        (usize, usize, u32),
        crate::universe::space::WorldFootprints,
    > = std::collections::BTreeMap::new();
    let blocked = FootprintKind::FURNITURE
        | FootprintKind::DOOR_APRON
        | FootprintKind::PROP
        | FootprintKind::BUILDING;
    let thing_half = Vec2::splat(0.35);

    def.things
        .iter()
        .filter_map(|t| {
            let [fx, fz] = t.at;
            let room = def.rooms.iter().find(|room| room.name == t.room)?;
            let (c, r) = room.at;
            let (w, l) = (def.columns[c], def.rows[r]);
            let y = room.level as f32 * (def.height + SLAB);
            let lim_x = (w * 0.5 - 0.5).max(0.0);
            let lim_z = (l * 0.5 - 0.5).max(0.0);
            let pref = Vec2::new((fx * w).clamp(-lim_x, lim_x), (fz * l).clamp(-lim_z, lim_z));
            let fwd = if pref.length_squared() > 1e-4 {
                -pref.normalize()
            } else {
                Vec2::Y
            };
            let max_r = (w.max(l) * 0.75).max(3.0);
            let fp = room_fps
                .entry((c, r, room.level))
                .or_insert_with(|| build_room_footprints(def, room));
            let local = fp
                .place_and_reserve(
                    FootprintKind::PROP,
                    pref,
                    fwd,
                    thing_half,
                    0.1,
                    max_r,
                    blocked,
                )
                .map(|v| Vec2::new(v.x.clamp(-lim_x, lim_x), v.y.clamp(-lim_z, lim_z)))
                .unwrap_or_else(|| {
                    fp.reserve_center(FootprintKind::PROP, pref, thing_half);
                    pref
                });
            let p = room_at(def, c, r) + Vec3::new(local.x, 0.0, local.y);
            let p2 = turn(p, front);
            Some((t.thing.as_str(), Vec3::new(p2.x, y, p2.y)))
        })
        .chain(def.outside.iter().map(|o| {
            let p2 = turn(Vec3::new(o.at[0], 0.0, o.at[1]), front);
            (o.thing.as_str(), Vec3::new(p2.x, 0.0, p2.y))
        }))
        .collect()
}

/// Where the place's front exit door stands on the ground, from its middle,
/// turned to face `front`.
pub fn front_door(def: &PlanDef, front: Vec2) -> Option<Vec2> {
    let exit = def.exits.first()?;
    let (c, r) = exit.from;
    def.columns.get(c)?;
    def.rows.get(r)?;
    let room_index = def
        .rooms
        .iter()
        .position(|room| room.at == (c, r) && room.level == 0)?;
    let plan = build(def, front, 0);
    let room = plan.rooms.get(room_index)?;
    let outward = turn(exit.side.outward(), front);
    let opening = room
        .openings
        .iter()
        .find(|o| o.door && o.side.outward() == Vec3::new(outward.x, 0.0, outward.y))?;
    let tiles = crate::structure::opening_tiles(room, opening);
    let &(x, z) = tiles.first()?;
    let &(u, v) = tiles.last()?;
    Some(Vec2::new((x + u + 1) as f32, (z + v + 1) as f32) * 0.5)
}

/// A laid-out place's wiring and safe spots in 3D, from its middle, turned
/// to face `front`: `(breaker, rooms: Vec<(switch, ceiling_light)>, safe, living_couch)`.
#[allow(clippy::type_complexity)]
pub fn house_extras(def: &PlanDef, front: Vec2) -> (Vec3, Vec<(Vec3, Vec3)>, Vec3, Option<Vec3>) {
    let to3 = |p: Vec3, level: u32| {
        let p2 = turn(p, front);
        Vec3::new(p2.x, level as f32 * (def.height + SLAB), p2.y)
    };
    let breaker_room = def
        .rooms
        .iter()
        .find(|r| r.level == 0 && (r.name.starts_with("garage") || r.name.starts_with("hall")))
        .or_else(|| def.rooms.iter().find(|r| r.level == 0))
        .or_else(|| def.rooms.first());
    let breaker = breaker_room.map_or(Vec3::ZERO, |room| {
        let (c, r) = room.at;
        let w = def.columns.get(c).copied().unwrap_or(3.0);
        to3(
            room_at(def, c, r) + Vec3::new(-w / 2.0 + 0.35, 0.0, 0.0),
            room.level,
        )
    });
    let rooms = def
        .rooms
        .iter()
        .map(|room| {
            let (c, r) = room.at;
            let w = def.columns.get(c).copied().unwrap_or(3.0);
            let l = def.rows.get(r).copied().unwrap_or(3.0);
            let base = room_at(def, c, r);
            let switch = to3(
                base + Vec3::new(w / 2.0 - 0.35, 0.0, -l / 2.0 + 0.45),
                room.level,
            );
            // ceiling light.glb already carries its ceiling lift (2.5 m) like
            // light switch (1.2 m) and breaker box (1.2 m), so anchor it at
            // floor level for its story.
            let light = to3(base, room.level);
            (switch, light)
        })
        .collect();
    let safe_room = def
        .rooms
        .iter()
        .find(|r| {
            r.name.starts_with("bedroom")
                || r.name.starts_with("office")
                || r.name.starts_with("study")
        })
        .or_else(|| def.rooms.last());
    let safe = safe_room.map_or(Vec3::ZERO, |room| {
        let (c, r) = room.at;
        let w = def.columns.get(c).copied().unwrap_or(3.0);
        let l = def.rows.get(r).copied().unwrap_or(3.0);
        to3(
            room_at(def, c, r) + Vec3::new(w / 2.0 - 0.55, 0.0, -l / 2.0 + 0.55),
            room.level,
        )
    });
    let has_couch = def.things.iter().any(|t| t.thing == "couch");
    let couch = if has_couch {
        None
    } else {
        def.rooms
            .iter()
            .find(|r| r.level == 0 && r.name.starts_with("living"))
            .map(|room| {
                let (c, r) = room.at;
                to3(room_at(def, c, r) + Vec3::new(0.0, 0.0, 0.3), room.level)
            })
    };
    (breaker, rooms, safe, couch)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHOP: &str = r#"{
        "name": "shop",
        "columns": [8.0, 4.0],
        "rows": [6.0, 4.0],
        "rooms": [
            {"at": [0, 0], "name": "floor"}, {"at": [1, 0], "name": "office"},
            {"at": [0, 1], "name": "stockroom"}, {"at": [1, 1], "name": "restroom"}
        ],
        "ways": [
            {"from": [0, 0], "side": "east", "door": true}, {"from": [0, 0], "side": "north", "door": true},
            {"from": [0, 1], "side": "east", "door": true}
        ],
        "exits": [{"from": [0, 0], "side": "south", "width": 2.0}],
        "furniture": [{"room": "floor", "at": [0.0, 0.0], "size": [4.0, 1.5, 0.8]}],
        "things": [{"thing": "register", "room": "floor", "at": [0.3, 0.3]}],
        "outside": [{"thing": "sign", "at": [0.0, 6.0]}],
        "walls": [[0.8, 0.8, 0.7]],
        "floor": [0.5, 0.5, 0.5],
        "furniture colour": [0.4, 0.3, 0.2],
        "height": 3.0
    }"#;

    #[cfg(test)]
    #[test]
    fn framed_exits_match_the_built_threshold_on_every_front() {
        let mut shop: PlanDef = serde_json::from_str(SHOP).expect("valid shop plan json");
        for width in [1.0, 1.2, 2.0, 3.0] {
            shop.exits[0].width = width;
            for front in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
                let built = build(&shop, front, 7);
                let at = front_door(&shop, front).expect("shop front door");
                let blocks = crate::structure::door_blocks(&built);
                let exit = blocks
                    .iter()
                    .find(|block| block.centre == at)
                    .expect("built exit block");
                assert_eq!(exit.width, width.max(crate::structure::DOOR_BLOCK));
                assert_eq!(exit.doorway(), crate::structure::DOORWAY);
                assert!(at.dot(front) > 0.0);
            }
        }
    }

    #[cfg(test)]
    #[test]
    fn a_plan_builds_every_room_and_places_its_things() {
        let shop: PlanDef = serde_json::from_str(SHOP).expect("valid shop plan json");
        let built = build(&shop, Vec2::new(0.0, 1.0), 7);
        assert_eq!(built.rooms.len(), 4);
        assert!(validate(&built).is_ok());
        assert_eq!(things_of(&shop, Vec2::new(0.0, 1.0)).len(), 2);
    }

    #[test]
    fn overlapping_plan_thing_resolves_clear_of_furniture_inside_room() {
        let mut shop: PlanDef = serde_json::from_str(SHOP).expect("valid shop plan json");
        // Place the register directly on top of the floor's central [4.0 x 1.5 x 0.8] furniture block.
        shop.things[0].at = [0.0, 0.0];
        let front = Vec2::new(0.0, 1.0);
        let furniture_fps = room_furniture_footprints(&shop, front);
        assert_eq!(furniture_fps.len(), 1);
        let (furn_center, furn_half) = furniture_fps[0];

        let things = things_of(&shop, front);
        let (_, reg_pos) = things
            .iter()
            .find(|(name, _)| *name == "register")
            .expect("register placed");
        let reg_xz = Vec2::new(reg_pos.x, reg_pos.z);

        // Must be strictly clear of the furniture footprint (with 0.35m thing half-extent).
        let overlap_x = (reg_xz.x - furn_center.x).abs() < furn_half.x + 0.35 - 1e-4;
        let overlap_z = (reg_xz.y - furn_center.y).abs() < furn_half.y + 0.35 - 1e-4;
        assert!(
            !(overlap_x && overlap_z),
            "register at {reg_xz:?} still overlaps furniture at {furn_center:?} +/- {furn_half:?}"
        );

        // Must remain inside the floor room's interior bounds.
        let floor_origin = room_at(&shop, 0, 0);
        let rel = reg_xz - Vec2::new(floor_origin.x, floor_origin.z);
        assert!(rel.x.abs() <= shop.columns[0] * 0.5 - 0.5 + 1e-4);
        assert!(rel.y.abs() <= shop.rows[0] * 0.5 - 0.5 + 1e-4);
    }
}
