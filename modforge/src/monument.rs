//! Monuments as topside design.md "Monuments" describes them: a
//! monument TYPE rolls which building types it includes from its
//! list, each building generates from parameters (room count,
//! floors, footprint, doors, windows, palette), the buildings sit
//! by an arrangement rule, loot spots, NPC spots, and gates come
//! with it, and even the name is random. Never the same twice.
//!
//! Like [`crate::item`] and [`crate::biome`]: modforge owns the
//! shapes ([`BuildingTypeDef`], [`MonumentTypeDef`]) and the
//! registries; the consumer registers which building and monument
//! types exist in its game. Engine-agnostic and deterministic: the
//! same seed rolls the same monument. The output is a
//! [`MonumentDef`] of plain [`StructureDef`]s; the consumer's
//! spawner places them.
//!
//! Prior art: Rust's monuments and its card rooms (the gates).

use glam::{Vec2, Vec3};

use crate::structure::{
    Aabb, Gate, LightDef, LootSpot, MonumentDef, MonumentMember, NpcSpot, Opening, PartDef, Rgb,
    RoomDef, SLAB, STEP_DEPTH, STEP_RISE_MAX, Side, SolidDef, StairDef, StructureDef,
    room_interior_aabb, validate,
};
use crate::unknown::rng;

pub(crate) const WALL: f32 = 0.2;
/// Every doorway a standard door block wide (topside design.md "Built in 1
/// m blocks, doors as blocks").
const DOOR_WIDTH: f32 = crate::structure::DOOR_BLOCK;
const WINDOW_WIDTH: f32 = 1.0;
const WINDOW_SILL: f32 = 1.0;
/// Most floors a building goes up, and most it goes down.
pub const MAX_LEVELS: u32 = 10;
/// The stairwell, a room of its own on every level (topside design.md
/// "The bunker you start in", sized from Obenseuer's tenement): two
/// flights per level side by side (a switchback), each STAIR_WIDTH wide
/// so two people walk side by side, nothing between them; a half landing
/// at the far end, the full width; and at the near end the landing every
/// level's doorway opens onto, deep enough for a future elevator's spot
/// beside the stairs and a stair width of clear floor in front of it.
const STAIR_WIDTH: f32 = 1.8;
const STAIRWELL_WIDTH: f32 = 2.0 * STAIR_WIDTH;
const HALF_LANDING: f32 = STAIR_WIDTH;
/// The future elevator's spot, square, in the near landing's corner
/// beside the up flight; empty floor for now.
pub const ELEVATOR: f32 = 2.0;
const DOOR_LANDING: f32 = ELEVATOR + STAIR_WIDTH;

/// A seeded roll stream: every draw advances the salt, so one seed
/// yields one reproducible sequence. Built on the one random
/// function, [`rng`].
pub struct Roll {
    seed: u64,
    draws: u64,
}

impl Roll {
    pub fn new(seed: u64) -> Self {
        Self { seed, draws: 0 }
    }

    /// A value in [0, n).
    pub fn next(&mut self, n: u64) -> u64 {
        self.draws += 1;
        let now = f32::from_bits((self.seed as u32) | 0x3F80_0000);
        rng(
            now,
            self.draws ^ (self.seed >> 32).wrapping_mul(0x9E37_79B9),
            n,
        )
    }

    /// An integer in [lo, hi].
    pub fn between(&mut self, lo: u32, hi: u32) -> u32 {
        lo + self.next((hi.max(lo) - lo) as u64 + 1) as u32
    }

    /// A float in [lo, hi), in steps of 0.1.
    pub fn measure(&mut self, lo: f32, hi: f32) -> f32 {
        let steps = ((hi - lo) * 10.0).max(1.0) as u64;
        lo + self.next(steps) as f32 / 10.0
    }

    pub fn chance(&mut self, per_mille: u64) -> bool {
        self.next(1000) < per_mille
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.next(items.len() as u64) as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Deserialize)]
pub enum BuildingSize {
    Small,
    Medium,
    Large,
}

/// One building type as data (design.md "Building types"): what
/// varies on every roll (operator-locked: "the buildings should
/// have parameters that change"). Rooms per floor fill a grid of
/// `columns` by `rows`; floors stack. `name` is the id. Read from a
/// game's content (topside's content/buildings.yaml).
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildingTypeDef {
    pub name: String,
    pub size: BuildingSize,
    /// Rooms across (east-west) per floor.
    pub columns: (u32, u32),
    /// Rooms deep (north-south) per floor.
    pub rows: (u32, u32),
    /// Floors from the ground up, at least 1, at most MAX_LEVELS.
    pub floors: (u32, u32),
    /// Floors below ground (a bunker goes down), at most MAX_LEVELS.
    pub basements: (u32, u32),
    /// Interior width of one column of rooms.
    pub width: (f32, f32),
    /// Interior length of one row of rooms.
    pub length: (f32, f32),
    /// Floor height, rolled once per building.
    pub height: (f32, f32),
    /// Chance per exterior wall of a window, per mille.
    pub windows: u64,
    /// Chance per room of a part of furniture, per mille.
    pub clutter: u64,
    /// Chance per room of a light, per mille. The first room of a
    /// building is always lit.
    pub lights: u64,
    /// Condition (design.md): chance per exterior wall of a breach
    /// and per top room of a missing roof, per mille. 0 is intact.
    pub damage: u64,
    /// Chance per far-corner room of being carved away, per mille,
    /// so footprints come out as L and step shapes, not boxes.
    pub carve: u64,
    /// Wall and floor colours are drawn from here per building;
    /// furniture per part.
    pub palette: Vec<Rgb>,
}

impl BuildingTypeDef {
    /// Fewest and most rooms per floor this type can roll.
    pub fn rooms_per_floor(&self) -> (u32, u32) {
        (self.columns.0 * self.rows.0, self.columns.1 * self.rows.1)
    }
}

/// The checked-in building types. The consumer registers its
/// content at startup and looks types up by name.
#[derive(Default)]
pub struct BuildingRegistry {
    store: crate::ram_index::DefStore<BuildingTypeDef>,
}

impl BuildingRegistry {
    pub fn register(&mut self, def: BuildingTypeDef) -> Result<(), String> {
        if self.store.contains(&def.name) {
            return Err(format!("building type '{}' registered twice", def.name));
        }
        if def.palette.is_empty() {
            return Err(format!("building type '{}' has an empty palette", def.name));
        }
        if def.floors.0 < 1 || def.floors.1 > MAX_LEVELS || def.basements.1 > MAX_LEVELS {
            return Err(format!(
                "building type '{}': 1 to {MAX_LEVELS} floors up and 0 to {MAX_LEVELS} down",
                def.name
            ));
        }
        let name = def.name.clone();
        self.store.insert("building type", name, def).map(|_| ())
    }

    pub fn def(&self, name: &str) -> Option<&BuildingTypeDef> {
        self.store.get(name)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.store.iter().map(|d| d.name.as_str())
    }

    pub fn len(&self) -> usize {
        self.store.len()
    }

    pub fn is_empty(&self) -> bool {
        self.store.is_empty()
    }
}

/// Roll one building of type `def`: a grid of rooms per floor
/// (columns east-west, rows running north), doorways between every
/// pair of neighbours, one door out the south of the front room,
/// windows on exterior walls by chance, a full-height stairwell
/// east of the front row when there is a second floor, furniture
/// and lights by chance. Every result passes [`validate`].
/// A hand-made room (topside design.md "Monument composition", third
/// layer; ToME's vaults): what stands in it, each piece placed by where
/// it sits as a share of the room's width and length from its middle
/// (-0.5 to 0.5) and its size; whether it is barred (no window and no
/// breach: its doors are the only ways in); and the chance in a
/// thousand, per building type, that a room
/// of that type is swapped for it.
pub struct AuthoredRoom {
    pub name: &'static str,
    pub furniture: &'static [([f32; 2], [f32; 3], Rgb)],
    pub barred: bool,
    pub chances: &'static [(&'static str, u64)],
}

impl AuthoredRoom {
    /// Its chance in a thousand in a building of `kind`; None when it is
    /// never found there.
    pub fn chance(&self, kind: &str) -> Option<u64> {
        self.chances
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, c)| *c)
    }
}

/// The library of hand-made rooms. A building takes at most one. The
/// chances are Claude's, for the operator to change.
pub static AUTHORED_ROOMS: &[AuthoredRoom] = &[
    // A barred storeroom: shelves along three walls, crates in the
    // middle, every way in a shut door, no windows (todo 10j1).
    AuthoredRoom {
        name: "barred storeroom",
        furniture: &[
            ([-0.42, 0.0], [0.5, 1.8, 2.4], [0.35, 0.3, 0.25]),
            ([0.42, 0.0], [0.5, 1.8, 2.4], [0.35, 0.3, 0.25]),
            ([0.0, -0.42], [2.4, 1.8, 0.5], [0.35, 0.3, 0.25]),
            ([0.1, 0.1], [0.8, 0.8, 0.8], [0.45, 0.35, 0.2]),
            ([-0.1, 0.15], [0.6, 0.6, 0.6], [0.45, 0.35, 0.2]),
        ],
        barred: true,
        chances: &[
            ("warehouse", 150),
            ("supermarket", 150),
            ("workshop", 150),
            ("barracks", 100),
            ("industrial plant", 80),
            ("bunker complex", 100),
        ],
    },
    // A collapsed stairwell with a body (todo 10j2): a fallen flight
    // lying corner to corner, rubble heaped against it, and a body lying
    // at its foot.
    AuthoredRoom {
        name: "collapsed stairwell",
        furniture: &[
            ([0.1, -0.1], [1.2, 0.9, 3.0], [0.5, 0.48, 0.45]),
            ([-0.3, 0.3], [1.4, 1.1, 1.2], [0.45, 0.43, 0.4]),
            ([0.32, -0.35], [0.9, 0.6, 0.9], [0.45, 0.43, 0.4]),
            ([-0.2, -0.3], [0.5, 0.25, 1.75], [0.35, 0.3, 0.28]),
        ],
        barred: false,
        chances: &[
            ("office building", 150),
            ("apartment block", 100),
            ("hospital", 100),
            ("lab", 120),
            ("barracks", 80),
        ],
    },
    // A radio room (todo 10j3): a long desk against one wall with the
    // set on it, a mast cabinet in the corner, a chair before the desk.
    AuthoredRoom {
        name: "radio room",
        furniture: &[
            ([0.0, -0.4], [2.4, 0.8, 0.7], [0.4, 0.3, 0.2]),
            ([-0.15, -0.42], [0.7, 0.4, 0.45], [0.25, 0.27, 0.25]),
            ([0.2, -0.42], [0.5, 0.3, 0.4], [0.2, 0.22, 0.2]),
            ([0.42, 0.4], [0.6, 2.0, 0.6], [0.35, 0.37, 0.35]),
            ([0.0, -0.18], [0.5, 0.5, 0.5], [0.3, 0.2, 0.15]),
        ],
        barred: false,
        chances: &[
            ("office building", 100),
            ("barracks", 120),
            ("lab", 100),
            ("lighthouse", 300),
            ("bunker complex", 120),
            ("dock building", 100),
        ],
    },
    // A workshop with the tools still out (todo 10j4): a workbench along
    // one wall with tools lying on it, a vice at its end, a tool rack on
    // the wall beside it, a half-built thing on the floor.
    AuthoredRoom {
        name: "workshop with the tools out",
        furniture: &[
            ([0.0, -0.4], [2.6, 0.9, 0.8], [0.45, 0.33, 0.2]),
            ([-0.2, -0.4], [0.4, 0.08, 0.15], [0.55, 0.56, 0.58]),
            ([0.1, -0.38], [0.3, 0.06, 0.25], [0.6, 0.2, 0.15]),
            ([0.4, -0.4], [0.25, 0.35, 0.25], [0.3, 0.32, 0.35]),
            ([-0.45, 0.0], [0.15, 1.4, 1.6], [0.35, 0.3, 0.25]),
            ([0.15, 0.2], [1.0, 0.5, 0.7], [0.4, 0.4, 0.42]),
        ],
        barred: false,
        chances: &[
            ("workshop", 250),
            ("warehouse", 100),
            ("industrial plant", 120),
            ("hangar", 100),
            ("dock building", 100),
        ],
    },
];

pub fn generate_building(def: &BuildingTypeDef, roll: &mut Roll) -> StructureDef {
    let p = def;
    // Whether this building has taken its one hand-made room yet.
    let mut swapped = false;
    let columns = roll.between(p.columns.0, p.columns.1) as usize;
    let rows = roll.between(p.rows.0, p.rows.1) as usize;
    let floors = roll.between(p.floors.0, p.floors.1) as i32;
    let basements = roll.between(p.basements.0, p.basements.1) as i32;
    let levels = floors + basements;
    let height = roll.measure(p.height.0, p.height.1);
    let widths: Vec<f32> = (0..columns)
        .map(|_| roll.measure(p.width.0, p.width.1))
        .collect();
    let lengths: Vec<f32> = (0..rows)
        .map(|_| roll.measure(p.length.0, p.length.1))
        .collect();
    let wall_color = *roll.pick(&p.palette);
    let floor_color = {
        let c = *roll.pick(&p.palette);
        [c[0] * 0.7, c[1] * 0.7, c[2] * 0.7]
    };

    // Room origins: neighbours are 2 wall thicknesses apart (each
    // room builds its own wall on the shared plane). Columns run
    // east (+x), rows run north (-z) from the front row at z 0.
    let xs = spaced(&widths, 1.0);
    let zs = spaced(&lengths, -1.0);
    let last_col = columns - 1;
    let last_row = rows - 1;
    let stairwell_x = xs[last_col] + widths[last_col] / 2.0 + 2.0 * WALL + STAIRWELL_WIDTH / 2.0;

    // Carve rooms off the far corner inward so the footprint is an
    // L or a step shape, never a bare box. A room goes only when
    // everything east of it and north of it is already gone, so
    // what remains still reaches the front door along the grid; the
    // front room and the stairwell's room never go.
    let mut present = vec![vec![true; columns]; rows];
    for r in (0..rows).rev() {
        for c in (0..columns).rev() {
            let keep = (c == 0 && r == 0) || (c == last_col && r == 0 && levels > 1);
            let corner =
                (c == last_col || !present[r][c + 1]) && (r == last_row || !present[r + 1][c]);
            if !keep && corner && roll.chance(p.carve) {
                present[r][c] = false;
            }
        }
    }
    let has = |r: isize, c: isize| -> bool {
        r >= 0
            && c >= 0
            && (r as usize) < rows
            && (c as usize) < columns
            && present[r as usize][c as usize]
    };

    // Shared doorway offsets, rolled once per wall so both rooms
    // author the same gap: east walls keyed by (r, c), north walls
    // keyed by (r, c).
    let slack = |run: f32| (run / 2.0 - DOOR_WIDTH / 2.0 - 0.4).max(0.0);
    let east_offsets: Vec<Vec<f32>> = (0..rows)
        .map(|r| {
            (0..columns)
                .map(|_| roll.measure(-slack(lengths[r]), slack(lengths[r])))
                .collect()
        })
        .collect();
    let north_offsets: Vec<Vec<f32>> = (0..rows)
        .map(|_| {
            (0..columns)
                .map(|c| roll.measure(-slack(widths[c]), slack(widths[c])))
                .collect()
        })
        .collect();

    let mut rooms = Vec::new();
    let mut furniture = Vec::new();
    let mut lights = Vec::new();
    // Levels run from the deepest basement (negative) to the top
    // floor; 0 is the ground. Basements are below ground but not
    // underground: their rooms sit beneath the ground rooms, and
    // the consumer's terrain is expected to be flat at y 0.
    for floor in -basements..floors {
        let y = floor as f32 * height;
        let top = floor + 1 == floors;
        let exterior_level = floor >= 0;
        for (r, (&z, &l)) in zs.iter().zip(&lengths).enumerate() {
            for (c, (&x, &w)) in xs.iter().zip(&widths).enumerate() {
                if !present[r][c] {
                    continue;
                }
                let (ri, ci) = (r as isize, c as isize);
                let front = c == 0 && r == 0;
                let mut openings = Vec::new();
                // The door out: south of the front room, ground floor.
                if front && floor == 0 {
                    openings.push(door(Side::South, 0.0));
                }
                // Doorways to neighbours: the west and south rooms own
                // the hinge, the east and north rooms author the gap.
                let west = has(ri, ci - 1);
                let east = has(ri, ci + 1);
                let south = has(ri - 1, ci);
                let north = has(ri + 1, ci);
                if west {
                    openings.push(Opening {
                        door: false,
                        ..door(Side::West, east_offsets[r][c - 1])
                    });
                }
                if east {
                    openings.push(door(Side::East, east_offsets[r][c]));
                }
                if south {
                    openings.push(Opening {
                        door: false,
                        ..door(Side::South, north_offsets[r - 1][c])
                    });
                }
                if north {
                    openings.push(door(Side::North, north_offsets[r][c]));
                }
                // Into the stair tower, east of the front row, at
                // every level.
                let stair_door = c == last_col && r == 0 && levels > 1;
                if stair_door {
                    openings.push(Opening {
                        door: false,
                        ..door(Side::East, 0.0)
                    });
                }
                // A hand-made room in place of a rolled one, by its
                // chance for this building type: never the front room or
                // the stair tower's, at most one a building.
                let authored = if front || stair_door || swapped {
                    None
                } else {
                    AUTHORED_ROOMS
                        .iter()
                        .find(|a| a.chance(&p.name).is_some_and(|c| roll.chance(c)))
                };
                // Every doorway between rooms already has its one door
                // (hung from one side); a barred room has no window and
                // no breach, so the doors are the only ways in.
                swapped |= authored.is_some();
                let barred = authored.is_some_and(|a| a.barred);
                // Exterior walls above ground: windows by chance,
                // breaches by damage. A window sits off-centre; a
                // breach is a ragged gap down near the floor.
                let exterior = [
                    (Side::North, !north, w),
                    (Side::South, !south && !(front && floor == 0), w),
                    (Side::West, !west, l),
                    (Side::East, !east && !stair_door, l),
                ];
                for (side, free, run) in exterior {
                    if !free || !exterior_level || barred {
                        continue;
                    }
                    if run >= 2.0 * WINDOW_WIDTH + 1.0 && roll.chance(p.windows) {
                        let s = (run / 2.0 - WINDOW_WIDTH / 2.0 - 0.4).max(0.0);
                        openings.push(window(side, roll.measure(-s, s)));
                    } else if run >= 4.0 && roll.chance(p.damage) {
                        let width = roll.measure(1.5, (run - 1.0).min(3.5));
                        let s = (run / 2.0 - width / 2.0 - 0.3).max(0.0);
                        openings.push(Opening {
                            side,
                            offset: roll.measure(-s, s),
                            width,
                            sill: roll.measure(0.0, 0.6),
                            door: false,
                        });
                    }
                }
                let origin = Vec3::new(x, y, z);
                rooms.push(RoomDef {
                    origin,
                    interior: Vec3::new(w, height, l),
                    wall_thickness: WALL,
                    openings,
                    floor: true,
                    // Only the top floor roofs itself, and roofs go
                    // missing with damage.
                    ceiling: top && !roll.chance(p.damage),
                });
                if let Some(a) = authored {
                    for &([fx, fz], [sx, sy, sz], color) in a.furniture {
                        let size = Vec3::new(sx.min(w - 0.4), sy, sz.min(l - 0.4));
                        let dx = (fx * w).clamp(
                            -(w / 2.0 - size.x / 2.0 - 0.1),
                            w / 2.0 - size.x / 2.0 - 0.1,
                        );
                        let dz = (fz * l).clamp(
                            -(l / 2.0 - size.z / 2.0 - 0.1),
                            l / 2.0 - size.z / 2.0 - 0.1,
                        );
                        furniture.push(SolidDef {
                            center: origin + Vec3::new(dx, size.y / 2.0, dz),
                            size,
                            color,
                            model: None,
                            yaw: crate::structure::inward_wall_yaw(
                                Vec2::new(dx, dz),
                                Vec2::new(w, l),
                                0,
                            ),
                        });
                    }
                }
                let parts = if authored.is_some() {
                    0
                } else {
                    roll.between(0, 2) as usize + usize::from(roll.chance(p.clutter))
                };
                for _ in 0..parts.min(3) {
                    let size = Vec3::new(
                        roll.measure(0.5, 1.6),
                        roll.measure(0.3, 1.2),
                        roll.measure(0.5, 1.4),
                    );
                    // Anywhere a doorway is not: the doorways are at
                    // the wall centres, furniture keeps to the corners.
                    let sx = (w / 2.0 - size.x / 2.0 - 0.2).max(0.0);
                    let sz = (l / 2.0 - size.z / 2.0 - 0.2).max(0.0);
                    let dx =
                        sx * if roll.chance(500) { 1.0 } else { -1.0 } * roll.measure(0.6, 1.0);
                    let dz =
                        sz * if roll.chance(500) { 1.0 } else { -1.0 } * roll.measure(0.6, 1.0);
                    furniture.push(SolidDef {
                        center: origin + Vec3::new(dx, size.y / 2.0, dz),
                        size,
                        color: *roll.pick(&p.palette),
                        model: None,
                        yaw: crate::structure::inward_wall_yaw(
                            Vec2::new(dx, dz),
                            Vec2::new(w, l),
                            0,
                        ),
                    });
                }
                if (front && floor == 0) || roll.chance(p.lights) {
                    lights.push(LightDef {
                        position: origin + Vec3::new(0.0, height - 0.4, 0.0),
                        color: [1.0, 0.9, 0.7],
                        intensity: 400_000.0,
                    });
                }
            }
        }
    }

    // The stair tower: one room spanning every level east of the
    // front row. Each level climbs by a switchback: the up flight
    // in the east lane from the door landing to a half landing at
    // the north end, the return flight in the west lane back to the
    // next level's door landing at the south end. Every level's
    // doorway opens onto its door landing at z 0, west of the
    // elevator's spot in the landing's south-east corner.
    let mut stairs = Vec::new();
    if levels > 1 {
        let half_steps = ((height / 2.0) / STEP_RISE_MAX).ceil().max(1.0);
        let run = half_steps * STEP_DEPTH;
        // South to north: door landing, flights, half landing.
        let slab_depth = DOOR_LANDING;
        let length = slab_depth + run + HALF_LANDING;
        // The tower's z origin puts the door landing's centre at z 0.
        let south_wall = length / 2.0;
        let slab_centre_local = south_wall - slab_depth / 2.0;
        let tower_z = -slab_centre_local;
        let bottom = -(basements as f32) * height;
        let total = levels as f32 * height;
        let east_lane = stairwell_x + STAIR_WIDTH / 2.0;
        let west_lane = stairwell_x - STAIR_WIDTH / 2.0;

        // One doorway a level, on the front room's into the tower at z 0:
        // an offset runs along z from the tower's own centre.
        let mut openings = Vec::new();
        for level in -basements..floors {
            openings.push(Opening {
                side: Side::West,
                offset: -tower_z,
                width: DOOR_WIDTH,
                sill: (level as f32 * height - bottom)
                    + if level > -basements { SLAB } else { 0.0 },
                door: false,
            });
        }
        rooms.push(RoomDef {
            origin: Vec3::new(stairwell_x, bottom, tower_z),
            interior: Vec3::new(STAIRWELL_WIDTH, total, length),
            wall_thickness: WALL,
            openings,
            floor: true,
            ceiling: true,
        });
        for level in -basements..floors {
            let y = level as f32 * height;
            // The landing slab every level stands on at its doorway
            // (the bottom level has the tower's own floor).
            if level > -basements {
                furniture.push(SolidDef {
                    center: Vec3::new(stairwell_x, y - SLAB / 2.0, tower_z + slab_centre_local),
                    size: Vec3::new(STAIRWELL_WIDTH, SLAB, slab_depth),
                    color: floor_color,
                    model: None,
                    yaw: 0.0,
                });
            }
            if level + 1 < floors {
                // Up flight: east lane, from the slab's north edge to
                // the half landing.
                let up_base_z = tower_z + south_wall - slab_depth;
                stairs.push(StairDef {
                    base: Vec3::new(east_lane, y, up_base_z),
                    side: Side::North,
                    width: STAIR_WIDTH,
                    rise: height / 2.0,
                    landing: 0.1,
                });
                // The half landing spans both lanes so the turn is
                // walkable.
                let half_top = up_base_z - run;
                furniture.push(SolidDef {
                    center: Vec3::new(
                        stairwell_x,
                        y + height / 2.0 - SLAB / 2.0,
                        half_top - HALF_LANDING / 2.0,
                    ),
                    size: Vec3::new(STAIRWELL_WIDTH, SLAB, HALF_LANDING),
                    color: floor_color,
                    model: None,
                    yaw: 0.0,
                });
                // Return flight: west lane, from the half landing's
                // south edge back south to the next level's slab.
                stairs.push(StairDef {
                    base: Vec3::new(west_lane, y + height / 2.0, half_top),
                    side: Side::South,
                    width: STAIR_WIDTH,
                    rise: height / 2.0,
                    landing: 0.1,
                });
            }
            lights.push(LightDef {
                position: Vec3::new(stairwell_x, y + height - 0.4, tower_z),
                color: [1.0, 0.9, 0.7],
                intensity: 300_000.0,
            });
        }
    }

    let out = StructureDef {
        name: def.name.clone(),
        wall_color,
        floor_color,
        rooms,
        stairs,
        hatches: Vec::new(),
        furniture,
        lights,
        parts: Vec::new(),
    };
    if let Err(e) = validate(&out) {
        debug_assert!(false, "generated buildings are legal: {e}");
    }
    out
}

/// Centre coordinates of rooms laid side by side with the given
/// interior extents, two wall thicknesses apart, starting at 0 and
/// advancing in `direction` (+1 east, -1 north).
pub(crate) fn spaced(extents: &[f32], direction: f32) -> Vec<f32> {
    let mut out = Vec::with_capacity(extents.len());
    let mut cursor = 0.0;
    for (i, e) in extents.iter().enumerate() {
        if i > 0 {
            cursor += direction * (extents[i - 1] / 2.0 + 2.0 * WALL + e / 2.0);
        }
        out.push(cursor);
    }
    out
}

pub(crate) fn door(side: Side, offset: f32) -> Opening {
    Opening {
        side,
        offset,
        width: DOOR_WIDTH,
        sill: 0.0,
        door: true,
    }
}

pub(crate) fn window(side: Side, offset: f32) -> Opening {
    Opening {
        side,
        offset,
        width: WINDOW_WIDTH,
        sill: WINDOW_SILL,
        door: false,
    }
}

/// The ground footprint of a structure: every room interior plus
/// its walls, and every captured part, flattened to the ground.
/// A captured structure has no rooms to measure, so its parts
/// carry the extent instead.
pub fn footprint(def: &StructureDef) -> Aabb {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for room in &def.rooms {
        let a = room_interior_aabb(room);
        let t = Vec3::new(room.wall_thickness, 0.0, room.wall_thickness);
        min = min.min(a.min - t);
        max = max.max(a.max + t);
    }
    for part in &def.parts {
        min = min.min(part.offset);
        max = max.max(part.offset);
    }
    if def.rooms.is_empty() && def.parts.is_empty() {
        return Aabb {
            min: Vec3::ZERO,
            max: Vec3::ZERO,
        };
    }
    Aabb { min, max }
}

fn shifted(a: &Aabb, by: Vec3) -> Aabb {
    Aabb {
        min: a.min + by,
        max: a.max + by,
    }
}

/// How a monument's buildings sit relative to each other (design.md
/// "Arrangement rules").
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Deserialize)]
pub enum Arrangement {
    Clustered,
    AlongRoad,
    AroundYard,
}

/// One pick from a monument type's building list: `min` to `max`
/// buildings drawn from `choices` (building type names).
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildingSlot {
    pub choices: Vec<String>,
    pub min: u32,
    pub max: u32,
}

/// A prop a monument type scatters around its origin on every roll:
/// size, colour, how many of them, how far out they stand, and the
/// picture the game draws it with (none draws it as a box in its colour).
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PropDef {
    pub size: Vec3,
    #[serde(rename = "colour")]
    pub color: Rgb,
    pub count: (u32, u32),
    #[serde(default)]
    pub radius: f32,
    #[serde(default)]
    pub picture: Option<String>,
    /// Stands on the site's middle instead (a ridge, topside design.md
    /// "The triangle rule"), and a site with no buildings keeps its loot
    /// just past its far (+z) side: behind it.
    #[serde(default)]
    pub centred: bool,
}

/// One monument type as data (design.md "Monument types"). `name`
/// is the id; `suffix` ends every rolled monument's name. A minor
/// site (design.md: "something worth stopping for every 30 seconds")
/// has no building slots, only props and a loot spot, and a small
/// `spacing`. Read from a game's content (topside's
/// content/monuments.yaml), a type names only what it has: left out, it
/// has no buildings, no props, no gated room, and is good for nothing.
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MonumentTypeDef {
    pub name: String,
    #[serde(default)]
    pub slots: Vec<BuildingSlot>,
    pub arrangement: Arrangement,
    /// Base danger of its loot and NPC spots (design.md "Danger").
    pub danger: u32,
    /// Whether its last building hides a gated back room.
    #[serde(default)]
    pub gated: bool,
    pub suffix: String,
    /// Least distance from another site of any type when worldgen
    /// places it; and how much ground is pressed flat under it.
    pub spacing: f32,
    #[serde(default)]
    pub props: Vec<PropDef>,
    /// What the site is good for to a person who knows it (life.md):
    /// a camp for rest and safety. Its boxes are good for food on
    /// their own.
    #[serde(default, rename = "good for")]
    pub good_for: crate::memory::GoodFor,
    /// The tallest thing that stands there, in metres above its
    /// ground: what can be seen from far away (topside design.md "The
    /// triangle rule"). The tallest type in a world def is its
    /// landmark.
    pub height: f32,
}

/// The checked-in monument types plus the word pools rolled names
/// are built from. Registering a type checks that every building it
/// names exists in the building registry.
#[derive(Default)]
pub struct MonumentRegistry {
    store: crate::ram_index::DefStore<MonumentTypeDef>,
    name_first: Vec<String>,
    name_second: Vec<String>,
}

impl MonumentRegistry {
    pub fn register(
        &mut self,
        def: MonumentTypeDef,
        buildings: &BuildingRegistry,
    ) -> Result<(), String> {
        if self.store.contains(&def.name) {
            return Err(format!("monument type '{}' registered twice", def.name));
        }
        if def.slots.is_empty() && def.props.is_empty() {
            return Err(format!(
                "monument type '{}' has no building slots and no props",
                def.name
            ));
        }
        if def.spacing <= 0.0 {
            return Err(format!("monument type '{}' needs a spacing", def.name));
        }
        for slot in &def.slots {
            if slot.choices.is_empty() || slot.min > slot.max {
                return Err(format!("monument type '{}': bad building slot", def.name));
            }
            for choice in &slot.choices {
                if buildings.def(choice).is_none() {
                    return Err(format!(
                        "monument type '{}' names unknown building type '{choice}'",
                        def.name
                    ));
                }
            }
        }
        let name = def.name.clone();
        self.store.insert("monument type", name, def).map(|_| ())
    }

    /// The two word pools a rolled name joins ("Ash" + "fall").
    pub fn set_name_words(&mut self, first: Vec<String>, second: Vec<String>) {
        self.name_first = first;
        self.name_second = second;
    }

    pub fn def(&self, name: &str) -> Option<&MonumentTypeDef> {
        self.store.get(name)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.store.iter().map(|d| d.name.as_str())
    }

    pub fn len(&self) -> usize {
        self.store.len()
    }

    pub fn is_empty(&self) -> bool {
        self.store.is_empty()
    }

    /// A rolled monument name: two joined words and the type's
    /// suffix ("Ashfall Stop"). Random every time (design.md: "even
    /// the monument NAME is random"). Without word pools, the
    /// suffix alone.
    pub fn roll_name(&self, def: &MonumentTypeDef, roll: &mut Roll) -> String {
        if self.name_first.is_empty() || self.name_second.is_empty() {
            return def.suffix.clone();
        }
        format!(
            "{}{} {}",
            roll.pick(&self.name_first),
            roll.pick(&self.name_second),
            def.suffix
        )
    }

    /// Roll one monument of type `name` from `seed`: pick building
    /// types per the slots, generate each building, arrange them,
    /// then place loot spots (one per building, in its back room),
    /// NPC spots (one outside each front door), and the gate (the
    /// last building's back room, when gated).
    pub fn roll(
        &self,
        name: &str,
        buildings: &BuildingRegistry,
        seed: u64,
    ) -> Result<MonumentDef, String> {
        let def = self
            .def(name)
            .ok_or_else(|| format!("monument type '{name}' is not registered"))?;
        let mut roll = Roll::new(seed);
        let rolled_name = self.roll_name(def, &mut roll);

        let mut generated = Vec::new();
        for slot in &def.slots {
            let count = roll.between(slot.min, slot.max);
            for _ in 0..count {
                let kind = roll.pick(&slot.choices);
                let building = buildings
                    .def(kind)
                    .ok_or_else(|| format!("building type '{kind}' is not registered"))?;
                generated.push(generate_building(building, &mut roll));
            }
        }

        let members = arrange(generated, def.arrangement, &mut roll);

        let mut loot_spots = Vec::new();
        let mut npc_spots = Vec::new();
        let mut gates = Vec::new();
        let count = members.len();
        for (i, member) in members.iter().enumerate() {
            let first = &member.structure.rooms[0];
            let back = back_room(&member.structure);
            let gate_wall = gate_wall(back);
            let gated_here = def.gated && i + 1 == count && gate_wall.is_some();
            let danger = def.danger + u32::from(gated_here);
            loot_spots.push(LootSpot {
                position: member.offset + back.origin + Vec3::new(0.0, 0.35, 0.0),
                danger,
            });
            npc_spots.push(NpcSpot {
                position: member.offset
                    + first.origin
                    + Vec3::new(0.0, 0.0, first.interior.z / 2.0 + 2.0),
                danger: def.danger,
                who: None,
            });
            if let (true, Some(wall)) = (gated_here, gate_wall) {
                gates.push(Gate {
                    position: member.offset + wall,
                    level: def.danger,
                });
            }
        }

        // A site with no buildings keeps its loot at the origin, or just
        // behind a prop standing there.
        if members.is_empty() {
            let behind = def
                .props
                .iter()
                .filter(|p| p.centred)
                .map(|p| p.size.z / 2.0 + 1.5)
                .fold(0.0, f32::max);
            loot_spots.push(LootSpot {
                position: Vec3::new(0.0, 0.35, behind),
                danger: def.danger,
            });
        }
        // Props in a ring around the origin, each at a rolled angle
        // and distance, never on the loot spot: the prop's corner at any
        // angle stays clear of the spot's tile and the tiles round it.
        let mut props = Vec::new();
        for spec in &def.props {
            let count = roll.between(spec.count.0, spec.count.1);
            let clear =
                Vec2::new(spec.size.x, spec.size.z).length() / 2.0 + 1.5 * std::f32::consts::SQRT_2;
            for _ in 0..count {
                if spec.centred {
                    props.push(crate::structure::Prop {
                        position: Vec3::new(0.0, spec.size.y / 2.0, 0.0),
                        size: spec.size,
                        color: spec.color,
                        picture: spec.picture.clone(),
                    });
                    continue;
                }
                let angle = roll.measure(0.0, std::f32::consts::TAU);
                let distance =
                    roll.measure(clear.max(spec.radius * 0.4 + 1.0), spec.radius.max(clear));
                props.push(crate::structure::Prop {
                    position: Vec3::new(
                        angle.cos() * distance,
                        spec.size.y / 2.0,
                        angle.sin() * distance,
                    ),
                    size: spec.size,
                    color: spec.color,
                    picture: spec.picture.clone(),
                });
            }
        }

        Ok(MonumentDef {
            name: rolled_name,
            kind: def.name.clone(),
            members,
            loot_spots,
            npc_spots,
            gates,
            props,
            good_for: def.good_for.clone(),
        })
    }
}

/// The back room of a building: the last ground-floor room of its
/// grid (the far corner from the front door), never the stairwell.
pub fn back_room(structure: &StructureDef) -> &RoomDef {
    let height = structure.rooms[0].interior.y;
    structure
        .rooms
        .iter()
        .filter(|r| r.origin.y == 0.0 && r.interior.y <= height)
        .next_back()
        .unwrap_or(&structure.rooms[0])
}

/// Where the back room's gate goes: the centre of its west wall if
/// a neighbour's door is there, else its south wall's, else none
/// (a one-room building has no back room to gate).
fn gate_wall(back: &RoomDef) -> Option<Vec3> {
    let t = back.wall_thickness;
    let doorway = |side| {
        back.openings
            .iter()
            .find(|o| o.side == side && o.sill == 0.0)
            .map(|o| o.offset)
    };
    if let Some(offset) = doorway(Side::West) {
        Some(back.origin + Vec3::new(-(back.interior.x / 2.0 + t), 0.0, offset))
    } else {
        doorway(Side::South)
            .map(|offset| back.origin + Vec3::new(offset, 0.0, back.interior.z / 2.0 + t))
    }
}

/// A laid-out monument: which rule was used, and every part of
/// every building already shifted to where it belongs.
///
/// One flat list, because a consumer places parts, not
/// buildings. Offsets are relative to the monument's own middle,
/// so the whole thing can be put down anywhere.
#[derive(Clone, Debug)]
pub struct BuiltMonument {
    pub arrangement: Arrangement,
    pub parts: Vec<PartDef>,
}

/// Lay out buildings into one part list, choosing the
/// arrangement from where the monument stands.
///
/// The same spot always produces the same layout and a different
/// spot a different one, because the roll is seeded from the
/// position. That matters for a world that streams: a place has
/// to look the same when you come back to it, and nothing is
/// stored to make that true.
///
/// `x` and `z` are the monument's position on the ground plane,
/// in whatever units the caller thinks in; they are only used to
/// seed the roll.
pub fn build_at(buildings: Vec<StructureDef>, x: f64, z: f64) -> BuiltMonument {
    let mut roll = Roll::new(seed_from_position(x, z));
    let arrangement = *roll.pick(&[
        Arrangement::Clustered,
        Arrangement::AroundYard,
        Arrangement::AlongRoad,
    ]);
    let members = arrange(buildings, arrangement, &mut roll);

    // Flatten: every building's parts shifted by where the
    // arrangement put that building.
    let mut parts = Vec::new();
    for m in &members {
        for p in &m.structure.parts {
            parts.push(PartDef {
                offset: p.offset + m.offset,
                ..p.clone()
            });
        }
    }
    BuiltMonument { arrangement, parts }
}

/// A seed from a place, so the same place rolls the same layout.
///
/// Positions are signed and often large, so the halves are mixed
/// rather than added: `(1000, 2000)` and `(2000, 1000)` must not
/// seed the same world.
pub fn seed_from_position(x: f64, z: f64) -> u64 {
    let a = (x.abs() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let b = (z.abs() as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    a ^ b.rotate_left(32)
}

/// Place buildings by the rule on city-block cells sized to the
/// largest footprint plus a gap, so no two can overlap at any count.
/// Clustered: a compact grid of blocks around the origin. Around a
/// yard: the same grid with the middle cell left open. Along a
/// road: pairs of buildings face each other across streets that
/// run east, a new street every few pairs. Each building is jittered
/// inside the slack of its cell.
pub fn arrange(
    buildings: Vec<StructureDef>,
    arrangement: Arrangement,
    roll: &mut Roll,
) -> Vec<MonumentMember> {
    const GAP: f32 = 4.0;
    const ROAD: f32 = 8.0;
    let feet: Vec<Aabb> = buildings.iter().map(footprint).collect();
    let cell_x = feet.iter().map(|f| f.max.x - f.min.x).fold(0.0, f32::max) + GAP;
    let cell_z = feet.iter().map(|f| f.max.z - f.min.z).fold(0.0, f32::max) + GAP;
    let n = buildings.len();

    // Cell centres, one per building, by rule.
    let cells: Vec<Vec3> = match arrangement {
        Arrangement::Clustered | Arrangement::AroundYard => {
            let yard = arrangement == Arrangement::AroundYard;
            let slots = n + usize::from(yard);
            let columns = (slots as f32).sqrt().ceil().max(1.0) as usize;
            let rows = slots.div_ceil(columns);
            let middle = (rows / 2) * columns + columns / 2;
            (0..slots)
                .filter(|i| !(yard && *i == middle))
                .map(|i| {
                    let (c, r) = (i % columns, i / columns);
                    Vec3::new(
                        (c as f32 - (columns as f32 - 1.0) / 2.0) * cell_x,
                        0.0,
                        (r as f32 - (rows as f32 - 1.0) / 2.0) * cell_z,
                    )
                })
                .collect()
        }
        Arrangement::AlongRoad => {
            let per_street = ((n as f32 / 2.0).sqrt().ceil() as usize).clamp(1, 6);
            (0..n)
                .map(|i| {
                    let street = i / (2 * per_street);
                    let along = (i % (2 * per_street)) / 2;
                    let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                    Vec3::new(
                        along as f32 * cell_x,
                        0.0,
                        street as f32 * (2.0 * cell_z + ROAD) + side * (ROAD + cell_z) / 2.0,
                    )
                })
                .collect()
        }
    };

    buildings
        .into_iter()
        .zip(feet)
        .zip(cells)
        .map(|((structure, foot), cell)| {
            let size = foot.max - foot.min;
            let centre = (foot.min + foot.max) / 2.0;
            let slack_x = (cell_x - GAP - size.x).max(0.0);
            let slack_z = (cell_z - GAP - size.z).max(0.0);
            let jitter = Vec3::new(
                roll.measure(-slack_x / 2.0, slack_x / 2.0),
                0.0,
                roll.measure(-slack_z / 2.0, slack_z / 2.0),
            );
            // Whole metres, so the building stands on whole tiles
            // (pathing.md "One grid") with its spots inside it.
            let offset = (cell + jitter - centre.with_y(0.0)).round();
            MonumentMember { structure, offset }
        })
        .collect()
}

/// The relation rules of a monument: every member is a legal
/// structure and no two footprints overlap.
pub fn validate_monument(def: &MonumentDef) -> Result<(), String> {
    let mut feet = Vec::new();
    for member in &def.members {
        validate(&member.structure).map_err(|e| format!("monument '{}': {e}", def.name))?;
        feet.push(shifted(&footprint(&member.structure), member.offset));
    }
    for (i, a) in feet.iter().enumerate() {
        for (j, b) in feet.iter().enumerate().skip(i + 1) {
            if a.overlaps(b) {
                return Err(format!(
                    "monument '{}': member {i} and member {j} footprints overlap",
                    def.name
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A structure made only of loose parts, as a captured one
    /// is: no rooms, no stairs, just parts at offsets.
    fn partd(name: &str, n: usize) -> StructureDef {
        StructureDef {
            name: name.into(),
            wall_color: [0.5, 0.5, 0.5],
            floor_color: [0.3, 0.3, 0.3],
            rooms: Vec::new(),
            stairs: Vec::new(),
            hatches: Vec::new(),
            furniture: Vec::new(),
            lights: Vec::new(),
            parts: (0..n)
                .map(|i| PartDef {
                    class: "part".into(),
                    asset: None,
                    offset: Vec3::new(i as f32, 0.0, 0.0),
                    yaw: 0.0,
                    pitch: 0.0,
                    roll: 0.0,
                    scale: 1.0,
                    extent: Vec3::new(0.5, 1.0, 0.5),
                    pivot: Vec3::ZERO,
                })
                .collect(),
        }
    }

    /// A place must look the same when you come back to it, and
    /// nothing is stored to make that true.
    #[test]
    fn the_same_spot_builds_the_same_monument() {
        let a = build_at(vec![partd("a", 3), partd("b", 4)], 1200.0, -800.0);
        let b = build_at(vec![partd("a", 3), partd("b", 4)], 1200.0, -800.0);
        assert_eq!(a.arrangement, b.arrangement);
        assert_eq!(a.parts.len(), b.parts.len());
        for (p, q) in a.parts.iter().zip(b.parts.iter()) {
            assert_eq!(p.offset, q.offset);
        }
    }

    #[test]
    fn a_different_spot_builds_a_different_monument() {
        let a = build_at(vec![partd("a", 3), partd("b", 4)], 1200.0, -800.0);
        let b = build_at(vec![partd("a", 3), partd("b", 4)], 9000.0, 4000.0);
        let same = a.arrangement == b.arrangement
            && a.parts
                .iter()
                .zip(b.parts.iter())
                .all(|(p, q)| p.offset == q.offset);
        assert!(!same, "two distant places produced the same layout");
    }

    /// Mirrored coordinates must not seed the same world, which a
    /// naive add or xor of the halves would do.
    #[test]
    fn swapped_coordinates_seed_differently() {
        assert_ne!(
            seed_from_position(1000.0, 2000.0),
            seed_from_position(2000.0, 1000.0)
        );
    }

    #[test]
    fn every_part_of_every_building_comes_out() {
        let built = build_at(vec![partd("a", 3), partd("b", 4), partd("c", 5)], 0.0, 0.0);
        assert_eq!(built.parts.len(), 12);
    }

    /// Buildings are moved apart by the arrangement, so they
    /// cannot all still sit on top of each other.
    ///
    /// Across the whole ground plane, not one axis: `AlongRoad`
    /// separates pairs across a street running east, so two
    /// buildings under that rule differ in z and not in x.
    #[test]
    fn buildings_are_spread_not_stacked() {
        let built = build_at(vec![partd("a", 2), partd("b", 2)], 0.0, 0.0);
        let span = |f: fn(&PartDef) -> f32| {
            let v: Vec<f32> = built.parts.iter().map(f).collect();
            v.iter().cloned().fold(f32::MIN, f32::max) - v.iter().cloned().fold(f32::MAX, f32::min)
        };
        let ground = span(|p| p.offset.x).max(span(|p| p.offset.z));
        assert!(
            ground > 1.0,
            "{:?} spread the parts only {ground} across the ground",
            built.arrangement
        );
    }

    #[test]
    fn nothing_in_builds_nothing_out() {
        let built = build_at(Vec::new(), 0.0, 0.0);
        assert!(built.parts.is_empty());
    }

    fn building(
        name: &str,
        columns: (u32, u32),
        rows: (u32, u32),
        floors: (u32, u32),
        basements: (u32, u32),
    ) -> BuildingTypeDef {
        BuildingTypeDef {
            name: name.to_string(),
            size: BuildingSize::Small,
            columns,
            rows,
            floors,
            basements,
            width: (4.0, 8.0),
            length: (5.0, 9.0),
            height: (2.8, 3.4),
            windows: 500,
            clutter: 600,
            lights: 300,
            damage: 200,
            carve: 400,
            palette: vec![[0.5, 0.4, 0.3], [0.3, 0.3, 0.35]],
        }
    }

    #[test]
    fn every_door_is_a_two_tile_block_with_a_doorway_in_its_frame() {
        use crate::structure::{DOORWAY, TileKind, door_blocks, tile_plan};
        let def = generate_building(
            &building("bunker", (1, 1), (1, 1), (1, 1), (2, 2)),
            &mut Roll::new(1),
        );
        let blocks = door_blocks(&def);
        assert!(!blocks.is_empty(), "the front door at least");
        for b in &blocks {
            assert!((b.width - 2.0).abs() < 1e-3, "a 2 tile block: {b:?}");
            assert!((b.doorway() - DOORWAY).abs() < 1e-3);
            let [l, r] = b.posts();
            assert!(
                (l.1 - 0.4).abs() < 1e-3 && (r.1 - 0.4).abs() < 1e-3,
                "two 0.4 m posts"
            );
            assert!(
                (b.hinge() - (b.centre - b.along * 0.6)).length() < 1e-3,
                "the hinge at the doorway's edge"
            );
        }
        // The front door's block on the ground plan's door tiles.
        let front = blocks
            .iter()
            .find(|b| b.floor.abs() < 0.01)
            .expect("the front door on the ground");
        let doors: Vec<(i32, i32)> = tile_plan(&def)
            .iter()
            .filter(|r| r.kind == TileKind::Door)
            .flat_map(|r| (r.from..r.to).map(move |x| (x, r.row)))
            .collect();
        for t in &doors {
            let centre = Vec2::new(t.0 as f32 + 0.5, t.1 as f32 + 0.5);
            assert!(
                (centre - front.centre).length() < 1.0,
                "door tile {t:?} in the block at {:?}",
                front.centre
            );
        }
        assert_eq!(doors.len(), 2, "the ground's door is 2 tiles");
    }

    #[test]
    fn every_step_has_headroom_under_the_flight_above() {
        use crate::structure::{DOORWAY_HEIGHT, PartKind, parts_of};
        let def = generate_building(
            &building("bunker", (1, 1), (1, 1), (1, 1), (2, 2)),
            &mut Roll::new(1),
        );
        let parts = parts_of(&def);
        let solid: Vec<_> = parts
            .iter()
            .filter(|p| {
                matches!(
                    p.kind,
                    PartKind::Step | PartKind::Landing | PartKind::Furniture
                )
            })
            .collect();
        for step in parts.iter().filter(|p| p.kind == PartKind::Step) {
            let top = step.center.y + step.size.y / 2.0;
            let (lo, hi) = (step.center - step.size / 2.0, step.center + step.size / 2.0);
            for above in &solid {
                let (alo, ahi) = (
                    above.center - above.size / 2.0,
                    above.center + above.size / 2.0,
                );
                let overlaps = alo.x < hi.x - 1e-3
                    && ahi.x > lo.x + 1e-3
                    && alo.z < hi.z - 1e-3
                    && ahi.z > lo.z + 1e-3;
                if overlaps && alo.y > top + 1e-3 {
                    assert!(
                        alo.y - top >= DOORWAY_HEIGHT,
                        "only {:.2} m over a step at {:.2} up to a part at {:.2}",
                        alo.y - top,
                        top,
                        alo.y
                    );
                }
            }
        }
    }

    #[test]
    fn the_stairwell_fits_two_side_by_side_and_an_elevator() {
        use crate::structure::{STEP_DEPTH, STEP_RISE_MAX};
        let def = generate_building(
            &building("bunker", (1, 1), (1, 1), (1, 1), (2, 2)),
            &mut Roll::new(1),
        );
        let tower = def
            .rooms
            .iter()
            .find(|r| r.interior.y > 6.0)
            .expect("a stair tower spanning the levels");
        assert!(
            (tower.interior.x - 2.0 * 1.8).abs() < 1e-3,
            "two 1.8 m flights side by side: {}",
            tower.interior.x
        );
        assert!(
            def.stairs.iter().all(|s| (s.width - 1.8).abs() < 1e-3),
            "every flight 1.8 m wide"
        );
        const {
            assert!(
                STEP_RISE_MAX <= 0.19 && STEP_DEPTH >= 0.28,
                "a comfortable climb"
            );
        }
        // Door landing, flights, half landing: the elevator's 2 m and a
        // stair width in front of it, then the flights, then a stair width.
        let run = ((def.stairs[0].rise / STEP_RISE_MAX).ceil()) * STEP_DEPTH;
        assert!(
            (tower.interior.z - (ELEVATOR + 1.8 + run + 1.8)).abs() < 1e-3,
            "length {}",
            tower.interior.z
        );
        // One doorway a level: the tower's in line with the room's at z 0.
        let room = def
            .rooms
            .iter()
            .find(|r| r.origin.y.abs() < 0.5 && r.interior.y < 6.0)
            .expect("the ground room");
        let into_tower = room
            .openings
            .iter()
            .find(|o| o.side == Side::East)
            .expect("the room's doorway into the tower");
        for o in &tower.openings {
            assert!(
                (tower.origin.z + o.offset - (room.origin.z + into_tower.offset)).abs() < 1e-3,
                "the tower's doorway at z {} beside the room's at {}",
                tower.origin.z + o.offset,
                room.origin.z + into_tower.offset
            );
        }
        assert_eq!(
            tower.openings.len(),
            3,
            "one doorway on each of the three levels"
        );
    }

    #[test]
    fn every_level_has_its_own_tile_plan_and_the_way_down_is_open() {
        use crate::structure::{TileKind, levels, open_to_below, tile_plan, tile_plan_at};
        let bunker = building("bunker", (1, 1), (1, 1), (1, 1), (2, 2));
        for seed in 0..20 {
            let def = generate_building(&bunker, &mut Roll::new(seed));
            let all = levels(&def);
            assert_eq!(
                all.len(),
                3,
                "seed {seed}: the ground and two below, {all:?}"
            );
            assert!(
                all[0].0 < all[1].0 && all[1].0 < 0.0 && all[2].0.abs() < 1e-3,
                "seed {seed}: lowest first, the ground last, {all:?}"
            );
            for (y, _) in &all[..2] {
                let below = tile_plan_at(&def, *y);
                assert!(
                    below.iter().any(|r| r.kind == TileKind::Floor)
                        && below.iter().any(|r| r.kind == TileKind::Wall),
                    "seed {seed}: the level at {y} has floor and walls"
                );
            }
            assert!(
                !open_to_below(&def).is_empty(),
                "seed {seed}: the stair tower leaves the ground open over the way down"
            );
        }
        let shack = generate_building(
            &building("shack", (1, 1), (1, 1), (1, 1), (0, 0)),
            &mut Roll::new(1),
        );
        assert!(
            open_to_below(&shack).is_empty(),
            "nothing below: the ground is whole"
        );
        let office = building("office", (2, 4), (1, 2), (2, 2), (0, 0));
        for seed in 0..20 {
            let def = generate_building(&office, &mut Roll::new(seed));
            let levels = levels(&def);
            assert_eq!(levels.len(), 2, "seed {seed}: two floors, {levels:?}");
            let (up, height) = levels[1];
            assert!(
                (2.8..=3.4).contains(&up) && (up - height).abs() < 1e-3,
                "seed {seed}: the second floor at the first's height, {levels:?}"
            );
            assert_eq!(
                tile_plan_at(&def, 0.0),
                tile_plan(&def),
                "seed {seed}: the ground is the ground plan"
            );
            let upper = tile_plan_at(&def, up);
            let has = |kind| upper.iter().any(|r| r.kind == kind);
            assert!(
                has(TileKind::Floor) && has(TileKind::Wall),
                "seed {seed}: the upper level has floor and walls"
            );
        }
    }

    fn registries() -> (BuildingRegistry, MonumentRegistry) {
        let mut b = BuildingRegistry::default();
        b.register(building("shack", (1, 1), (1, 1), (1, 1), (0, 0)))
            .unwrap();
        b.register(building("office", (2, 4), (1, 2), (2, 2), (0, 0)))
            .unwrap();
        b.register(building("warehouse", (2, 3), (1, 1), (1, 1), (0, 0)))
            .unwrap();
        b.register(building("tower block", (4, 5), (4, 5), (2, 10), (0, 0)))
            .unwrap();
        b.register(building("bunker", (2, 3), (2, 3), (1, 1), (3, 10)))
            .unwrap();
        b.register(building("spire", (2, 2), (2, 2), (6, 10), (2, 10)))
            .unwrap();
        let mut m = MonumentRegistry::default();
        m.set_name_words(
            vec!["Ash".into(), "Rust".into(), "Grey".into()],
            vec!["fall".into(), "ridge".into(), "well".into()],
        );
        m.register(
            MonumentTypeDef {
                name: "roadside stop".into(),
                slots: vec![BuildingSlot {
                    choices: vec!["shack".into(), "warehouse".into()],
                    min: 1,
                    max: 2,
                }],
                arrangement: Arrangement::AlongRoad,
                danger: 1,
                gated: false,
                suffix: "Stop".into(),
                spacing: 120.0,
                props: vec![],
                good_for: Default::default(),
                height: 6.0,
            },
            &b,
        )
        .unwrap();
        m.register(
            MonumentTypeDef {
                name: "launch site".into(),
                slots: vec![
                    BuildingSlot {
                        choices: vec!["office".into()],
                        min: 1,
                        max: 1,
                    },
                    BuildingSlot {
                        choices: vec!["warehouse".into(), "shack".into()],
                        min: 1,
                        max: 2,
                    },
                ],
                arrangement: Arrangement::AroundYard,
                danger: 5,
                gated: true,
                suffix: "Site".into(),
                spacing: 200.0,
                props: vec![],
                good_for: Default::default(),
                height: 6.0,
            },
            &b,
        )
        .unwrap();
        m.register(
            MonumentTypeDef {
                name: "city".into(),
                slots: vec![BuildingSlot {
                    choices: vec!["tower block".into(), "office".into()],
                    min: 50,
                    max: 50,
                }],
                arrangement: Arrangement::Clustered,
                danger: 3,
                gated: true,
                suffix: "City".into(),
                spacing: 300.0,
                props: vec![],
                good_for: Default::default(),
                height: 6.0,
            },
            &b,
        )
        .unwrap();
        (b, m)
    }

    #[test]
    fn registries_reject_unknown_buildings_and_duplicates() {
        let (mut b, mut m) = registries();
        assert!(
            b.register(building("shack", (1, 1), (1, 1), (1, 1), (0, 0)))
                .is_err()
        );
        assert!(
            b.register(building("too tall", (1, 1), (1, 1), (1, 11), (0, 0)))
                .is_err(),
            "ten floors is the most"
        );
        assert!(b.def("shack").is_some() && b.def("tower").is_none());
        let bad = MonumentTypeDef {
            name: "bad".into(),
            slots: vec![BuildingSlot {
                choices: vec!["tower".into()],
                min: 1,
                max: 1,
            }],
            arrangement: Arrangement::Clustered,
            danger: 1,
            gated: false,
            suffix: "Bad".into(),
            spacing: 50.0,
            props: vec![],
            good_for: Default::default(),
            height: 6.0,
        };
        assert!(m.register(bad, &b).is_err());
        assert!(m.roll("nowhere", &b, 1).is_err());
        // No buildings and no props is nothing; no spacing is refused.
        let empty = MonumentTypeDef {
            name: "nothing".into(),
            slots: vec![],
            arrangement: Arrangement::Clustered,
            danger: 0,
            gated: false,
            suffix: "Nothing".into(),
            spacing: 50.0,
            props: vec![],
            good_for: Default::default(),
            height: 6.0,
        };
        assert!(m.register(empty, &b).is_err());
    }

    #[test]
    fn a_minor_site_rolls_props_and_a_loot_spot_with_no_buildings() {
        let (b, mut m) = registries();
        m.register(
            MonumentTypeDef {
                name: "wreck".into(),
                slots: vec![],
                arrangement: Arrangement::Clustered,
                danger: 0,
                gated: false,
                suffix: "Wreck".into(),
                spacing: 60.0,
                props: vec![PropDef {
                    size: Vec3::new(4.0, 1.4, 1.8),
                    color: [0.4, 0.2, 0.15],
                    count: (1, 3),
                    radius: 5.0,
                    picture: Some("car wreck".into()),
                    centred: false,
                }],
                good_for: Default::default(),
                height: 2.0,
            },
            &b,
        )
        .unwrap();
        for seed in 0..5u64 {
            let site = m.roll("wreck", &b, seed).unwrap();
            assert!(
                site.props
                    .iter()
                    .all(|p| p.picture.as_deref() == Some("car wreck")),
                "every prop carries its def's picture"
            );
            assert!(site.members.is_empty());
            assert_eq!(site.loot_spots.len(), 1, "one box at the origin");
            assert!(site.npc_spots.is_empty());
            assert!(
                (1..=3).contains(&site.props.len()),
                "{} props",
                site.props.len()
            );
            for prop in &site.props {
                let flat = prop.position.with_y(0.0).length();
                assert!((1.0..=5.0).contains(&flat), "prop at {flat}");
                assert_eq!(prop.position.y, 0.7, "stands on the ground");
            }
            validate_monument(&site).unwrap();
        }
    }

    #[test]
    fn a_seed_rolls_the_same_building_twice_and_another_seed_differs() {
        let def = building("office", (2, 4), (1, 2), (2, 2), (0, 0));
        let a = generate_building(&def, &mut Roll::new(7));
        let b = generate_building(&def, &mut Roll::new(7));
        assert_eq!(a.rooms.len(), b.rooms.len());
        assert_eq!(a.rooms[0].interior, b.rooms[0].interior);
        let differs = (0..20u64).any(|seed| {
            let c = generate_building(&def, &mut Roll::new(seed));
            c.rooms.len() != a.rooms.len() || c.rooms[0].interior != a.rooms[0].interior
        });
        assert!(differs, "parameters must change between rolls");
    }

    #[test]
    fn generated_buildings_are_legal_and_within_their_ranges() {
        let (b, _) = registries();
        for name in [
            "shack",
            "office",
            "warehouse",
            "tower block",
            "bunker",
            "spire",
        ] {
            let p = b.def(name).unwrap();
            for seed in 0..25u64 {
                let def = generate_building(p, &mut Roll::new(seed));
                validate(&def).unwrap();
                // Every room shares the floor height; the tower is
                // the one room taller than that.
                let height = def.rooms[0].interior.y;
                assert!(
                    height >= p.height.0 && height < p.height.1 + 0.11,
                    "{name} height"
                );
                let levels: std::collections::BTreeSet<i32> = def
                    .rooms
                    .iter()
                    .filter(|r| r.interior.y <= height)
                    .map(|r| (r.origin.y / height).round() as i32)
                    .collect();
                let up = levels.iter().filter(|l| **l >= 0).count() as u32;
                let down = levels.iter().filter(|l| **l < 0).count() as u32;
                assert!(up >= p.floors.0 && up <= p.floors.1, "{name} floors {up}");
                assert!(
                    down >= p.basements.0 && down <= p.basements.1,
                    "{name} basements {down}"
                );
                let total = up + down;
                let towers = def.rooms.iter().filter(|r| r.interior.y > height).count();
                assert_eq!(towers, usize::from(total > 1), "{name} stair tower");
                // Two flights per climb between neighbouring levels.
                assert_eq!(def.stairs.len(), 2 * (total as usize - 1), "{name} flights");
                if total > 1 {
                    let tower = def.rooms.iter().find(|r| r.interior.y > height).unwrap();
                    assert!((tower.interior.y - total as f32 * height).abs() < 1e-3);
                    assert!(
                        tower.origin.y <= 0.0,
                        "the tower starts at the deepest level"
                    );
                    // One doorway per level on its west wall.
                    assert_eq!(
                        tower.openings.len(),
                        total as usize,
                        "{name} tower doorways"
                    );
                }
                let ground: Vec<_> = def
                    .rooms
                    .iter()
                    .filter(|r| r.origin.y == 0.0 && r.interior.y <= height)
                    .collect();
                let n = ground.len() as u32;
                let (lo, hi) = p.rooms_per_floor();
                assert!(n >= 1 && n <= hi, "{name} rooms {n}");
                let _ = lo; // carving may take rooms below the grid minimum
                assert!(
                    ground[0]
                        .openings
                        .iter()
                        .any(|o| o.side == Side::South && o.door),
                    "{name} has a front door"
                );
                // Every room reaches every neighbour: a doorway east
                // to the room beside it, north to the room behind it,
                // each authored on both sides.
                let touching = |a: &RoomDef, b: &RoomDef, side: Side| {
                    let d = b.origin - a.origin;
                    match side {
                        Side::East => {
                            d.z.abs() < 1e-3 && d.x > 0.0 && d.x < a.interior.x + b.interior.x
                        }
                        Side::North => {
                            d.x.abs() < 1e-3 && d.z < 0.0 && -d.z < a.interior.z + b.interior.z
                        }
                        _ => false,
                    }
                };
                for a in &ground {
                    for b in &ground {
                        if touching(a, b, Side::East) {
                            assert!(a.openings.iter().any(|o| o.side == Side::East && o.door));
                            assert!(b.openings.iter().any(|o| o.side == Side::West));
                        }
                        if touching(a, b, Side::North) {
                            assert!(a.openings.iter().any(|o| o.side == Side::North && o.door));
                            assert!(b.openings.iter().any(|o| o.side == Side::South));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_city_of_fifty_big_buildings_rolls_legal_and_large() {
        let (b, m) = registries();
        let city = m.roll("city", &b, 11).unwrap();
        validate_monument(&city).unwrap();
        assert_eq!(city.members.len(), 50);
        let rooms: usize = city.members.iter().map(|x| x.structure.rooms.len()).sum();
        assert!(
            rooms >= 50 * 16,
            "a city is thousands of rooms, got {rooms}"
        );
        let blocks = city
            .members
            .iter()
            .filter(|x| x.structure.name == "tower block")
            .map(|x| x.structure.rooms.len())
            .min()
            .unwrap();
        assert!(
            blocks >= 12,
            "a tower block stays big after carving, got {blocks}"
        );
    }

    #[test]
    fn rolled_monuments_are_legal_and_follow_their_type() {
        let (b, m) = registries();
        for name in ["roadside stop", "launch site", "city"] {
            let def = m.def(name).unwrap();
            for seed in 0..15u64 {
                let rolled = m.roll(name, &b, seed).unwrap();
                validate_monument(&rolled).unwrap();
                let min: u32 = def.slots.iter().map(|s| s.min).sum();
                let max: u32 = def.slots.iter().map(|s| s.max).sum();
                let n = rolled.members.len() as u32;
                assert!(n >= min && n <= max, "{name} rolled {n} buildings");
                assert_eq!(rolled.loot_spots.len(), rolled.members.len());
                assert_eq!(rolled.npc_spots.len(), rolled.members.len());
                assert!(rolled.name.ends_with(&def.suffix), "{}", rolled.name);
                if !def.gated {
                    assert!(rolled.gates.is_empty());
                }
                for member in &rolled.members {
                    assert!(
                        def.slots
                            .iter()
                            .any(|s| s.choices.contains(&member.structure.name)),
                        "{name} rolled a building outside its list"
                    );
                }
            }
        }
    }

    #[test]
    fn names_are_rolled_not_fixed() {
        let (b, m) = registries();
        let names: std::collections::HashSet<String> = (0..30u64)
            .map(|seed| m.roll("roadside stop", &b, seed).unwrap().name)
            .collect();
        assert!(names.len() > 3, "{names:?}");
        assert!(names.iter().all(|n| n.ends_with(" Stop")));
    }

    #[test]
    fn gated_monuments_gate_the_back_room_of_the_last_building() {
        let (b, m) = registries();
        let gated = (0..30u64)
            .map(|seed| m.roll("launch site", &b, seed).unwrap())
            .find(|r| !r.gates.is_empty())
            .expect("a launch site with a multi-room last building");
        let last = gated.members.last().unwrap();
        let back = back_room(&last.structure);
        assert!(back.origin.y == 0.0, "the back room is on the ground floor");
        assert!(
            back.interior.y <= last.structure.rooms[0].interior.y,
            "the back room is never the stairwell"
        );
        let gate = &gated.gates[0];
        let west = back
            .openings
            .iter()
            .find(|o| o.side == Side::West && o.sill == 0.0);
        let south = back
            .openings
            .iter()
            .find(|o| o.side == Side::South && o.sill == 0.0);
        let on_west = west.is_some_and(|o| {
            (gate.position.x
                - (last.offset.x + back.origin.x - back.interior.x / 2.0 - back.wall_thickness))
                .abs()
                < 1e-4
                && (gate.position.z - (last.offset.z + back.origin.z + o.offset)).abs() < 1e-4
        });
        let on_south = south.is_some_and(|o| {
            (gate.position.z
                - (last.offset.z + back.origin.z + back.interior.z / 2.0 + back.wall_thickness))
                .abs()
                < 1e-4
                && (gate.position.x - (last.offset.x + back.origin.x + o.offset)).abs() < 1e-4
        });
        assert!(on_west || on_south, "the gate sits on a back room doorway");
        assert_eq!(gate.level, 5);
        assert_eq!(gated.loot_spots.last().unwrap().danger, 6);
    }
}
