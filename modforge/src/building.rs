//! Building the way Rust builds (todo 9f; prior art: Facepunch's Rust).
//! Pieces snap to a grid of square cells: a foundation, a floor, stairs
//! or a roof fills a cell; a wall, doorway or window stands on one of a
//! cell's edges. Every piece has a grade (twig, wood, stone, metal,
//! armored), each grade its health and what it costs to reach. A piece
//! stands only while it is held up: a foundation always is, a wall by
//! the slab under it, a slab by a wall under one of its edges or by a
//! slab next to it, losing strength the farther it reaches; a piece held
//! up by too little falls, and what it held falls with it. A tool
//! cupboard gives its group the right to build within its reach, and
//! nobody else; it takes upkeep for every piece in reach, and pieces it
//! cannot pay for decay. A wall has a soft side, the side it was built
//! from, and a hit from there does more. Every number here is Claude's,
//! for the operator to change.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One cell's size, metres (Rust's foundation is 3 m).
pub const CELL: f32 = 3.0;
/// The height of one level, metres (a wall's height).
pub const LEVEL: f32 = 3.0;
/// What a slab keeps of the strength of the slab beside it that holds it.
pub const REACH_KEEPS: f32 = 0.5;
/// Under this strength a piece falls.
pub const FALLS_UNDER: f32 = 0.1;
/// How far a tool cupboard's right to build reaches, in cells.
pub const CUPBOARD_REACH: i32 = 8;
/// How much more a hit on a wall's soft side does.
pub const SOFT_SIDE: f32 = 2.0;
/// A piece not paid for loses this share of its full health each upkeep.
pub const DECAY_SHARE: f32 = 0.1;

/// What a piece is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Kind {
    Foundation,
    Floor,
    Stairs,
    Roof,
    Wall,
    Doorway,
    Window,
    /// Atlas's railing: a waist-high wall on an edge, for a porch or a
    /// balcony; it holds nothing up (todo "Recipes": Atlas's building).
    Railing,
    /// Atlas's pillar: a post filling its cell, on the ground or on a
    /// pillar below, holding up the slab over it, so a floor stands on
    /// stilts with no walls under it.
    Pillar,
    /// Atlas's ceiling: a flat slab capping a level, held by walls,
    /// pillars, or adjacent slabs (todo "Recipes": Atlas's building).
    Ceiling,
    /// Atlas's ramp: a sloped climb across one cell, standing on a slab
    /// or held like stairs.
    Ramp,
    /// Atlas's gate: a wide doorway on an edge for groups and carts,
    /// holding up the slab over it.
    Gate,
    /// Atlas's half-wall: waist-to-chest structural edge piece for split-level floors and parapets.
    HalfWall,
    /// Atlas's sloped wall left: triangular gable infill under a sloped roof.
    SlopedWallLeft,
    /// Atlas's sloped wall right: mirrored triangular gable infill under a sloped roof.
    SlopedWallRight,
    /// Atlas's triangle foundation: corner/bay foundation cell.
    TriangleFoundation,
    /// Atlas's triangle ceiling: corner/bay upper slab.
    TriangleCeiling,
    /// Atlas's hatchframe: ceiling with a climbable trapdoor opening.
    Hatchframe,
    /// Atlas's sloped roof: pitched roof tile capping a level.
    SlopedRoof,
    /// Atlas's ladder: vertical climbable edge piece for hatchframes and towers.
    Ladder,
}

/// Atlas piece family for quick in-family variant cycling (`[T]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PieceFamily {
    Foundation,
    Wall,
    Floor,
    Roof,
    Climb,
}

impl Kind {
    /// Every kind, in the order the building plan offers them (Atlas 20-piece modular kit).
    pub const ALL: [Kind; 20] = [
        Kind::Foundation,
        Kind::TriangleFoundation,
        Kind::Wall,
        Kind::HalfWall,
        Kind::Doorway,
        Kind::Gate,
        Kind::Window,
        Kind::Railing,
        Kind::SlopedWallLeft,
        Kind::SlopedWallRight,
        Kind::Pillar,
        Kind::Floor,
        Kind::Ceiling,
        Kind::TriangleCeiling,
        Kind::Hatchframe,
        Kind::Stairs,
        Kind::Ramp,
        Kind::Ladder,
        Kind::Roof,
        Kind::SlopedRoof,
    ];

    /// Atlas family grouping for `[T]` variant cycling.
    pub fn family(self) -> PieceFamily {
        match self {
            Kind::Foundation | Kind::TriangleFoundation => PieceFamily::Foundation,
            Kind::Wall
            | Kind::HalfWall
            | Kind::Doorway
            | Kind::Window
            | Kind::Gate
            | Kind::Railing
            | Kind::SlopedWallLeft
            | Kind::SlopedWallRight
            | Kind::Pillar => PieceFamily::Wall,
            Kind::Floor | Kind::Ceiling | Kind::TriangleCeiling | Kind::Hatchframe => {
                PieceFamily::Floor
            }
            Kind::Roof | Kind::SlopedRoof => PieceFamily::Roof,
            Kind::Stairs | Kind::Ramp | Kind::Ladder => PieceFamily::Climb,
        }
    }

    /// Cycle to the next Atlas variant within the same piece family (`[T]`).
    pub fn next_in_family(self) -> Kind {
        let fam = self.family();
        let members: Vec<Kind> = Self::ALL
            .iter()
            .copied()
            .filter(|k| k.family() == fam)
            .collect();
        let idx = members.iter().position(|k| *k == self).unwrap_or(0);
        members[(idx + 1) % members.len()]
    }

    /// Whether it stands on a cell's edge (a wall) or fills the cell.
    pub fn on_edge(self) -> bool {
        matches!(
            self,
            Kind::Wall
                | Kind::HalfWall
                | Kind::Doorway
                | Kind::Gate
                | Kind::Window
                | Kind::Railing
                | Kind::SlopedWallLeft
                | Kind::SlopedWallRight
                | Kind::Ladder
        )
    }

    /// Whether it holds up the slab over it from the level below.
    pub fn holds_up(self) -> bool {
        matches!(
            self,
            Kind::Wall
                | Kind::HalfWall
                | Kind::Doorway
                | Kind::Gate
                | Kind::Window
                | Kind::SlopedWallLeft
                | Kind::SlopedWallRight
                | Kind::Pillar
        )
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Foundation => "foundation",
            Kind::TriangleFoundation => "triangle foundation",
            Kind::Floor => "floor",
            Kind::Ceiling => "ceiling",
            Kind::TriangleCeiling => "triangle ceiling",
            Kind::Hatchframe => "hatchframe",
            Kind::Stairs => "stairs",
            Kind::Ramp => "ramp",
            Kind::Ladder => "ladder",
            Kind::Roof => "roof",
            Kind::SlopedRoof => "sloped roof",
            Kind::Wall => "wall",
            Kind::HalfWall => "half wall",
            Kind::Doorway => "doorway",
            Kind::Gate => "gate",
            Kind::Window => "window",
            Kind::Railing => "railing",
            Kind::SlopedWallLeft => "sloped wall left",
            Kind::SlopedWallRight => "sloped wall right",
            Kind::Pillar => "pillar",
        }
    }

    /// The next kind the building plan offers.
    pub fn next(self) -> Kind {
        let at = Kind::ALL.iter().position(|k| *k == self).unwrap_or(0);
        Kind::ALL[(at + 1) % Kind::ALL.len()]
    }

    /// Base real-estate appraisal value contributed by one modular piece at Wood grade (`Real-Estate 1`).
    pub fn base_appraisal_value(self) -> i64 {
        match self {
            Kind::Foundation | Kind::TriangleFoundation => 90,
            Kind::Floor | Kind::Ceiling | Kind::TriangleCeiling | Kind::Hatchframe => 75,
            Kind::Wall | Kind::SlopedWallLeft | Kind::SlopedWallRight => 85,
            Kind::Doorway => 110,
            Kind::Window => 120,
            Kind::Roof | Kind::SlopedRoof => 95,
            Kind::Stairs | Kind::Ramp | Kind::Ladder => 140,
            Kind::Gate => 180,
            Kind::Pillar => 60,
            Kind::Railing | Kind::HalfWall => 45,
        }
    }
}

/// A piece's grade, weakest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Grade {
    Twig,
    Wood,
    Stone,
    Metal,
    Armored,
}

impl Grade {
    /// Map a numeric tier (0..=4+) onto a `Grade` (`Build-Unify 1`).
    pub fn from_tier(tier: u32) -> Grade {
        match tier {
            0 => Grade::Twig,
            1 => Grade::Wood,
            2 => Grade::Stone,
            3 => Grade::Metal,
            _ => Grade::Armored,
        }
    }

    /// Property appraisal multiplier for this structural grade (`Real-Estate 1`).
    pub fn value_multiplier(self) -> f32 {
        match self {
            Grade::Twig => 0.4,
            Grade::Wood => 1.0,
            Grade::Stone => 1.85,
            Grade::Metal => 2.8,
            Grade::Armored => 4.2,
        }
    }

    /// Full health at this grade (Rust's foundation numbers).
    pub fn health(self) -> f32 {
        match self {
            Grade::Twig => 10.0,
            Grade::Wood => 250.0,
            Grade::Stone => 500.0,
            Grade::Metal => 1000.0,
            Grade::Armored => 2000.0,
        }
    }

    /// How much of the grade's material it takes to build a piece at it
    /// (the consumer names the material).
    pub fn cost(self) -> u32 {
        match self {
            Grade::Twig => 5,
            Grade::Wood => 20,
            Grade::Stone => 30,
            Grade::Metal => 20,
            Grade::Armored => 25,
        }
    }

    /// The grade a hammer upgrades it to.
    pub fn next(self) -> Option<Grade> {
        match self {
            Grade::Twig => Some(Grade::Wood),
            Grade::Wood => Some(Grade::Stone),
            Grade::Stone => Some(Grade::Metal),
            Grade::Metal => Some(Grade::Armored),
            Grade::Armored => None,
        }
    }

    /// The upkeep each piece at this grade takes, a share of its cost.
    pub fn upkeep(self) -> u32 {
        (self.cost() / 10).max(1)
    }

    /// Physical material properties of this grade (fire flammability and conductivity).
    pub fn matter_props(self) -> crate::chemistry::MatterProps {
        match self {
            Grade::Twig => crate::chemistry::MatterProps {
                flammability: 0.90,
                conductivity: 0.05,
                ..Default::default()
            },
            Grade::Wood => crate::chemistry::MatterProps {
                flammability: 0.65,
                conductivity: 0.08,
                ..Default::default()
            },
            Grade::Stone => crate::chemistry::MatterProps {
                flammability: 0.0,
                conductivity: 0.12,
                ..Default::default()
            },
            Grade::Metal | Grade::Armored => crate::chemistry::MatterProps {
                flammability: 0.0,
                conductivity: 0.85,
                ..Default::default()
            },
        }
    }
}

fn one_f32() -> f32 {
    1.0
}

/// Data-driven per-piece HP/cost multipliers loaded from `content/atlas_pieces.yaml` (`DataDriven-1`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PieceDef {
    pub kind: Kind,
    #[serde(default = "one_f32")]
    pub hp_mult: f32,
    #[serde(default = "one_f32")]
    pub cost_mult: f32,
}

/// Data-driven per-grade health, build cost, and physical properties (`DataDriven-1`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GradeDef {
    pub grade: Grade,
    pub health: f32,
    pub cost: u32,
    #[serde(default)]
    pub flammability: f32,
    #[serde(default)]
    pub conductivity: f32,
}

/// Top-level YAML catalog for Atlas 20-piece modular building (`content/atlas_pieces.yaml`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AtlasPiecesDef {
    pub grades: Vec<GradeDef>,
    pub pieces: Vec<PieceDef>,
}

/// O(1) lookup catalog for data-driven Atlas piece costs, HP, and grade physics (`DataDriven-1`).
#[derive(Clone, Debug)]
pub struct BuildingCatalog {
    by_grade: rustc_hash::FxHashMap<Grade, GradeDef>,
    by_kind: rustc_hash::FxHashMap<Kind, PieceDef>,
}

impl Default for BuildingCatalog {
    fn default() -> Self {
        let mut by_grade = rustc_hash::FxHashMap::default();
        for grade in [
            Grade::Twig,
            Grade::Wood,
            Grade::Stone,
            Grade::Metal,
            Grade::Armored,
        ] {
            let props = grade.matter_props();
            by_grade.insert(
                grade,
                GradeDef {
                    grade,
                    health: grade.health(),
                    cost: grade.cost(),
                    flammability: props.flammability,
                    conductivity: props.conductivity,
                },
            );
        }
        let mut by_kind = rustc_hash::FxHashMap::default();
        for kind in Kind::ALL {
            by_kind.insert(
                kind,
                PieceDef {
                    kind,
                    hp_mult: 1.0,
                    cost_mult: 1.0,
                },
            );
        }
        Self { by_grade, by_kind }
    }
}

impl BuildingCatalog {
    pub fn from_def(def: &AtlasPiecesDef) -> Self {
        let mut cat = Self::default();
        for &g in &def.grades {
            cat.by_grade.insert(g.grade, g);
        }
        for &p in &def.pieces {
            cat.by_kind.insert(p.kind, p);
        }
        cat
    }

    pub fn piece_health(&self, kind: Kind, grade: Grade) -> f32 {
        let base = self
            .by_grade
            .get(&grade)
            .map_or_else(|| grade.health(), |g| g.health);
        let mult = self.by_kind.get(&kind).map_or(1.0, |p| p.hp_mult);
        (base * mult).max(1.0)
    }

    pub fn piece_cost(&self, kind: Kind, grade: Grade) -> u32 {
        let base = self
            .by_grade
            .get(&grade)
            .map_or_else(|| grade.cost(), |g| g.cost) as f32;
        let mult = self.by_kind.get(&kind).map_or(1.0, |p| p.cost_mult);
        (base * mult).round().max(1.0) as u32
    }

    pub fn grade_matter(&self, grade: Grade) -> crate::chemistry::MatterProps {
        if let Some(g) = self.by_grade.get(&grade) {
            crate::chemistry::MatterProps {
                flammability: g.flammability,
                conductivity: g.conductivity,
                ..Default::default()
            }
        } else {
            grade.matter_props()
        }
    }

    pub fn piece_count(&self) -> usize {
        self.by_kind.len()
    }

    pub fn grade_count(&self) -> usize {
        self.by_grade.len()
    }
}

/// The edge of a cell a wall stands on. West and south are kept as the
/// east and north of the cell beside, so one edge has one name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Side {
    North,
    East,
    South,
    West,
}

/// Where a piece stands: a cell (x, z, level), and the edge for a wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Slot {
    pub x: i32,
    pub z: i32,
    pub level: i32,
    pub side: Option<Side>,
}

impl Slot {
    pub fn cell(x: i32, z: i32, level: i32) -> Slot {
        Slot {
            x,
            z,
            level,
            side: None,
        }
    }

    /// An edge, by its one name.
    pub fn edge(x: i32, z: i32, level: i32, side: Side) -> Slot {
        match side {
            Side::South => Slot {
                x,
                z: z - 1,
                level,
                side: Some(Side::North),
            },
            Side::West => Slot {
                x: x - 1,
                z,
                level,
                side: Some(Side::East),
            },
            _ => Slot {
                x,
                z,
                level,
                side: Some(side),
            },
        }
    }

    /// The two cells an edge lies between, or the cell itself.
    pub fn cells(self) -> Vec<(i32, i32)> {
        match self.side {
            Some(Side::North) => vec![(self.x, self.z), (self.x, self.z + 1)],
            Some(Side::East) => vec![(self.x, self.z), (self.x + 1, self.z)],
            _ => vec![(self.x, self.z)],
        }
    }

    /// The four edges of a cell.
    pub fn edges(x: i32, z: i32, level: i32) -> [Slot; 4] {
        [Side::North, Side::East, Side::South, Side::West].map(|s| Slot::edge(x, z, level, s))
    }

    /// Its middle on the ground, metres: (x, height, z).
    pub fn centre(self) -> [f32; 3] {
        let (x, z) = (
            self.x as f32 * CELL + CELL / 2.0,
            self.z as f32 * CELL + CELL / 2.0,
        );
        let y = self.level as f32 * LEVEL;
        match self.side {
            Some(Side::North) => [x, y, z + CELL / 2.0],
            Some(Side::East) => [x + CELL / 2.0, y, z],
            _ => [x, y, z],
        }
    }

    /// The slot of a kind nearest a point (x, height, z), metres: the
    /// cell it is over, and for a wall the edge of it nearest.
    pub fn at(kind: Kind, point: [f32; 3]) -> Slot {
        let (fx, fz) = (point[0] / CELL, point[2] / CELL);
        let (x, z) = (fx.floor() as i32, fz.floor() as i32);
        let level = (point[1] / LEVEL).round() as i32;
        if !kind.on_edge() {
            return Slot::cell(x, z, level);
        }
        let (dx, dz) = (fx - fx.floor() - 0.5, fz - fz.floor() - 0.5);
        let side = if dx.abs() > dz.abs() {
            if dx > 0.0 { Side::East } else { Side::West }
        } else if dz > 0.0 {
            Side::North
        } else {
            Side::South
        };
        Slot::edge(x, z, level, side)
    }
}

/// One piece built.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    pub kind: Kind,
    pub grade: Grade,
    pub health: f32,
    /// A wall's soft side: the cell it was built from (`Slot::cells`).
    pub soft: (i32, i32),
}

impl crate::universe::Structural for Piece {
    fn condition(&self) -> crate::universe::site_upgrades::PhysicalCondition {
        let max_hp = self.grade.health().round().max(1.0) as u32;
        let hp = self.health.clamp(0.0, self.grade.health()).round() as u32;
        crate::universe::site_upgrades::PhysicalCondition { hp, max_hp }
    }

    fn apply_structural_damage(&mut self, dmg: u32) -> u32 {
        let before = self.condition().hp;
        self.health = (self.health - dmg as f32).max(0.0);
        before.saturating_sub(self.condition().hp)
    }

    fn repair_structural(&mut self, amount: u32) -> u32 {
        let before = self.condition().hp;
        self.health = (self.health + amount as f32).min(self.grade.health());
        self.condition().hp.saturating_sub(before)
    }
}

/// A tool cupboard: whose, and the cell it stands in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cupboard {
    pub owner: String,
    pub at: Slot,
}

/// Everything built in the world.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Build {
    pub pieces: BTreeMap<Slot, Piece>,
    pub cupboards: Vec<Cupboard>,
}

/// Why a piece cannot go where it was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Taken,
    NotHeld,
    NotYours,
    NoFoundationHere,
}

impl Build {
    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty() && self.cupboards.is_empty()
    }

    /// Apply storm damage to exposed modular construction pieces, then collapse
    /// any unsupported pieces. Returns `(slot, collapsed)` for every affected slot.
    pub fn storm_damage_exposed(
        &mut self,
        mut exposed: impl FnMut([f32; 3]) -> bool,
        dmg: f32,
    ) -> Vec<(Slot, bool)> {
        if !dmg.is_finite() || dmg <= 0.0 || self.pieces.is_empty() {
            return Vec::new();
        }
        let mut hit_slots: Vec<Slot> = self
            .pieces
            .keys()
            .copied()
            .filter(|slot| exposed(slot.centre()))
            .collect();
        let mut collapsed = std::collections::BTreeSet::new();
        for &slot in &hit_slots {
            if self.damage_at(slot, dmg, false) {
                collapsed.insert(slot);
            }
        }
        for (slot, _) in self.collapse() {
            if !hit_slots.contains(&slot) {
                hit_slots.push(slot);
            }
            collapsed.insert(slot);
        }
        hit_slots
            .into_iter()
            .map(|s| (s, collapsed.contains(&s)))
            .collect()
    }

    /// Import any generated `StructureDef` into this unified `Build` piece graph (`Build-Unify 1`).
    /// Converts every room slab, wall, doorway, window, stair, and roof into the exact same
    /// `Slot`/`Piece` records that players and NPCs place, upgrade, damage, and salvage.
    pub fn import_structure(
        &mut self,
        def: &crate::structure::StructureDef,
        origin_x: f32,
        origin_z: f32,
        grade: Grade,
    ) -> usize {
        use crate::structure::ModularPieceKind as MK;
        let ox = (origin_x / CELL).round() as i32;
        let oz = (origin_z / CELL).round() as i32;
        let grade_u8 = match grade {
            Grade::Twig => 0,
            Grade::Wood => 1,
            Grade::Stone => 2,
            Grade::Metal => 3,
            Grade::Armored => 4,
        };
        let specs = def.to_modular_pieces(grade_u8);
        let mut added = 0usize;
        for spec in specs {
            let kind = match spec.kind {
                MK::Foundation => Kind::Foundation,
                MK::Floor => Kind::Floor,
                MK::Wall => Kind::Wall,
                MK::Doorway => Kind::Doorway,
                MK::Window => Kind::Window,
                MK::Roof => Kind::Roof,
                MK::Stairs => Kind::Stairs,
            };
            let cx = ox + spec.cell_x;
            let cz = oz + spec.cell_z;
            let lvl = spec.level as i32;
            let slot = if kind.on_edge() {
                // structure.rs North is min_cz (-z, building::Side::South) and South is max_cz (+z, building::Side::North).
                let side = match spec.edge {
                    0 => Side::South,
                    1 => Side::East,
                    2 => Side::North,
                    _ => Side::West,
                };
                Slot::edge(cx, cz, lvl, side)
            } else {
                Slot::cell(cx, cz, lvl)
            };
            self.pieces.entry(slot).or_insert_with(|| {
                added += 1;
                Piece {
                    kind,
                    grade,
                    health: grade.health(),
                    soft: (cx, cz),
                }
            });
        }
        added
    }

    /// How strongly each piece is held up, 0 to 1.
    pub fn strength(&self) -> BTreeMap<Slot, f32> {
        let mut strength: BTreeMap<Slot, f32> = self.pieces.keys().map(|s| (*s, 0.0)).collect();
        // Held up through the strongest way to the ground; a few passes
        // settle it (each pass reaches one piece farther).
        for _ in 0..=self.pieces.len() {
            let mut changed = false;
            for (slot, piece) in &self.pieces {
                let held = self.held_by(*slot, piece.kind, &strength);
                if held > strength[slot] + f32::EPSILON {
                    strength.insert(*slot, held);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        strength
    }

    fn held_by(&self, slot: Slot, kind: Kind, strength: &BTreeMap<Slot, f32>) -> f32 {
        let of = |s: Slot| strength.get(&s).copied().unwrap_or(0.0);
        match kind {
            Kind::Foundation | Kind::TriangleFoundation => 1.0,
            // A wall or ladder stands on the slab of either cell it lies between.
            Kind::Wall
            | Kind::HalfWall
            | Kind::Doorway
            | Kind::Gate
            | Kind::Window
            | Kind::Railing
            | Kind::SlopedWallLeft
            | Kind::SlopedWallRight
            | Kind::Ladder => slot
                .cells()
                .into_iter()
                .map(|(x, z)| of(Slot::cell(x, z, slot.level)))
                .fold(0.0, f32::max),
            // A pillar stands on the ground, or on the pillar under it.
            Kind::Pillar if slot.level == 0 => 1.0,
            Kind::Pillar => {
                let under = Slot::cell(slot.x, slot.z, slot.level - 1);
                if self
                    .pieces
                    .get(&under)
                    .is_some_and(|p| p.kind == Kind::Pillar)
                {
                    of(under)
                } else {
                    0.0
                }
            }
            // Stairs and ramps stand on the slab of their own cell.
            Kind::Stairs | Kind::Ramp => {
                of(Slot::cell(slot.x, slot.z, slot.level)).max(self.slab_held(slot, strength))
            }
            Kind::Floor
            | Kind::Ceiling
            | Kind::TriangleCeiling
            | Kind::Hatchframe
            | Kind::Roof
            | Kind::SlopedRoof => self.slab_held(slot, strength),
        }
    }

    /// A slab at level L is held by a wall on its edge at L - 1 or a pillar
    /// under it, or by a slab beside it, keeping `REACH_KEEPS` of that
    /// one's strength.
    fn slab_held(&self, slot: Slot, strength: &BTreeMap<Slot, f32>) -> f32 {
        let of = |s: Slot| {
            if self.pieces.get(&s).is_some_and(|p| {
                !p.kind.on_edge() && !matches!(p.kind, Kind::Stairs | Kind::Ramp | Kind::Pillar)
            }) {
                strength.get(&s).copied().unwrap_or(0.0)
            } else {
                0.0
            }
        };
        let holding = |s: Slot| {
            if self.pieces.get(&s).is_some_and(|p| p.kind.holds_up()) {
                strength.get(&s).copied().unwrap_or(0.0)
            } else {
                0.0
            }
        };
        let below = Slot::edges(slot.x, slot.z, slot.level - 1)
            .into_iter()
            .chain([Slot::cell(slot.x, slot.z, slot.level - 1)])
            .map(holding)
            .fold(0.0, f32::max);
        let beside = [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .map(|(dx, dz)| of(Slot::cell(slot.x + dx, slot.z + dz, slot.level)) * REACH_KEEPS)
            .fold(0.0, f32::max);
        below.max(beside)
    }

    /// Whose cupboard's reach a slot is in, if any.
    pub fn privilege(&self, slot: Slot) -> Option<&str> {
        self.cupboards
            .iter()
            .find(|c| {
                (c.at.x - slot.x).abs() <= CUPBOARD_REACH
                    && (c.at.z - slot.z).abs() <= CUPBOARD_REACH
            })
            .map(|c| c.owner.as_str())
    }

    /// Whether `group` may build at a slot: nobody else's cupboard reaches it.
    pub fn may_build(&self, group: &str, slot: Slot) -> bool {
        self.privilege(slot).is_none_or(|owner| owner == group)
    }

    /// Place a twig piece, built from the cell `from` (its soft side).
    /// A foundation goes only on the ground level; anything else only
    /// where it would be held up.
    pub fn place(
        &mut self,
        group: &str,
        kind: Kind,
        slot: Slot,
        from: (i32, i32),
    ) -> Result<(), Refused> {
        if self.pieces.contains_key(&slot) {
            return Err(Refused::Taken);
        }
        if !self.may_build(group, slot) {
            return Err(Refused::NotYours);
        }
        if matches!(kind, Kind::Foundation | Kind::TriangleFoundation) && slot.level != 0 {
            return Err(Refused::NoFoundationHere);
        }
        let grade = Grade::Twig;
        self.pieces.insert(
            slot,
            Piece {
                kind,
                grade,
                health: grade.health(),
                soft: from,
            },
        );
        if self.strength()[&slot] < FALLS_UNDER {
            self.pieces.remove(&slot);
            return Err(Refused::NotHeld);
        }
        Ok(())
    }

    /// Upgrade a piece to its next grade: the grade it went to, for the
    /// caller to take its cost. Full health at the new grade.
    pub fn upgrade(&mut self, group: &str, slot: Slot) -> Option<Grade> {
        if !self.may_build(group, slot) {
            return None;
        }
        let piece = self.pieces.get_mut(&slot)?;
        let next = piece.grade.next()?;
        piece.grade = next;
        piece.health = next.health();
        Some(next)
    }

    /// Demolish a piece if `group` has build privilege at `slot`, returning the
    /// removed piece so the caller can refund salvage and run `collapse()`.
    pub fn demolish(&mut self, group: &str, slot: Slot) -> Option<Piece> {
        if !self.may_build(group, slot) {
            return None;
        }
        self.pieces.remove(&slot)
    }

    /// Every piece no longer held up falls: taken out, and returned.
    pub fn collapse(&mut self) -> Vec<(Slot, Piece)> {
        let strength = self.strength();
        let falling: Vec<Slot> = strength
            .iter()
            .filter(|(_, s)| **s < FALLS_UNDER)
            .map(|(slot, _)| *slot)
            .collect();
        falling
            .into_iter()
            .filter_map(|slot| self.pieces.remove(&slot).map(|p| (slot, p)))
            .collect()
    }

    /// A hit on a piece from the cell `from`: harder on a wall's soft
    /// side. Its health left; at none it is gone, and what it held falls
    /// (`collapse`).
    pub fn hit(&mut self, slot: Slot, amount: f32, from: (i32, i32)) -> Option<f32> {
        let piece = self.pieces.get_mut(&slot)?;
        let soft = piece.kind.on_edge() && piece.soft == from;
        piece.health -= if soft { amount * SOFT_SIDE } else { amount };
        let left = piece.health;
        if left <= 0.0 {
            self.pieces.remove(&slot);
        }
        Some(left)
    }

    /// Repair a damaged piece up to its grade's maximum health. Returns true if any HP was restored.
    pub fn repair(&mut self, slot: Slot, amount: f32) -> bool {
        let Some(piece) = self.pieces.get_mut(&slot) else {
            return false;
        };
        let max_hp = piece.grade.health();
        if piece.health >= max_hp - 0.01 {
            return false;
        }
        piece.health = (piece.health + amount.max(0.0)).min(max_hp);
        true
    }

    /// Apply direct environmental or breach damage (fire, explosions, melee) to a piece.
    /// Returns true if the piece was destroyed.
    pub fn damage_at(&mut self, slot: Slot, amount: f32, soft_side: bool) -> bool {
        let Some(piece) = self.pieces.get_mut(&slot) else {
            return false;
        };
        let mult = if soft_side && piece.kind.on_edge() {
            SOFT_SIDE
        } else {
            1.0
        };
        piece.health -= amount.max(0.0) * mult;
        if piece.health <= 0.0 {
            self.pieces.remove(&slot);
            true
        } else {
            false
        }
    }

    /// Stamp a town `StructureDef` onto the unified Atlas 3 m modular piece grid (`Arch-Real 3`).
    /// Converts rooms, floors, perimeter walls, doorways, windows, and roof slabs into real Atlas
    /// `Piece`s at `grade` so town buildings and player/NPC buildings share ONE structural base.
    pub fn stamp_structure_def(
        &mut self,
        def: &crate::structure::StructureDef,
        origin_cell: (i32, i32),
        grade: Grade,
        owner: &str,
    ) -> usize {
        let mut placed = 0usize;
        let cell_span = |len: f32| ((len / CELL).round() as i32).max(1);
        for room in &def.rooms {
            let lvl = (room.origin.y / LEVEL).round().max(0.0) as i32;
            let cx0 = origin_cell.0 + (room.origin.x / CELL).floor() as i32;
            let cz0 = origin_cell.1 + (room.origin.z / CELL).floor() as i32;
            let nx = cell_span(room.interior.x);
            let nz = cell_span(room.interior.z);
            let hp = grade.health();
            let soft = (cx0, cz0);

            let slab_kind = if lvl == 0 {
                Kind::Foundation
            } else {
                Kind::Floor
            };
            for dx in 0..nx {
                for dz in 0..nz {
                    let s = Slot::cell(cx0 + dx, cz0 + dz, lvl);
                    self.pieces.entry(s).or_insert_with(|| {
                        placed += 1;
                        Piece {
                            kind: slab_kind,
                            grade,
                            health: hp,
                            soft,
                        }
                    });
                }
            }

            let has_door = |side: crate::structure::Side| {
                room.openings.iter().any(|o| o.side == side && o.door)
            };
            let has_win = |side: crate::structure::Side| {
                room.openings.iter().any(|o| o.side == side && !o.door)
            };

            for dx in 0..nx {
                let mid = dx == nx / 2;
                let s_n = Slot::edge(cx0 + dx, cz0 + nz - 1, lvl, Side::North);
                let k_n = if mid && has_door(crate::structure::Side::North) {
                    Kind::Doorway
                } else if mid && has_win(crate::structure::Side::North) {
                    Kind::Window
                } else {
                    Kind::Wall
                };
                self.pieces.entry(s_n).or_insert_with(|| {
                    placed += 1;
                    Piece {
                        kind: k_n,
                        grade,
                        health: hp,
                        soft,
                    }
                });

                let s_s = Slot::edge(cx0 + dx, cz0, lvl, Side::South);
                let k_s = if mid && has_door(crate::structure::Side::South) {
                    Kind::Doorway
                } else if mid && has_win(crate::structure::Side::South) {
                    Kind::Window
                } else {
                    Kind::Wall
                };
                self.pieces.entry(s_s).or_insert_with(|| {
                    placed += 1;
                    Piece {
                        kind: k_s,
                        grade,
                        health: hp,
                        soft,
                    }
                });
            }
            for dz in 0..nz {
                let mid = dz == nz / 2;
                let s_e = Slot::edge(cx0 + nx - 1, cz0 + dz, lvl, Side::East);
                let k_e = if mid && has_door(crate::structure::Side::East) {
                    Kind::Doorway
                } else if mid && has_win(crate::structure::Side::East) {
                    Kind::Window
                } else {
                    Kind::Wall
                };
                self.pieces.entry(s_e).or_insert_with(|| {
                    placed += 1;
                    Piece {
                        kind: k_e,
                        grade,
                        health: hp,
                        soft,
                    }
                });

                let s_w = Slot::edge(cx0, cz0 + dz, lvl, Side::West);
                let k_w = if mid && has_door(crate::structure::Side::West) {
                    Kind::Doorway
                } else if mid && has_win(crate::structure::Side::West) {
                    Kind::Window
                } else {
                    Kind::Wall
                };
                self.pieces.entry(s_w).or_insert_with(|| {
                    placed += 1;
                    Piece {
                        kind: k_w,
                        grade,
                        health: hp,
                        soft,
                    }
                });
            }

            if room.ceiling {
                for dx in 0..nx {
                    for dz in 0..nz {
                        let s = Slot::cell(cx0 + dx, cz0 + dz, lvl + 1);
                        self.pieces.entry(s).or_insert_with(|| {
                            placed += 1;
                            Piece {
                                kind: Kind::Roof,
                                grade,
                                health: hp,
                                soft,
                            }
                        });
                    }
                }
            }
        }
        if !owner.is_empty()
            && !self
                .cupboards
                .iter()
                .any(|c| c.at == Slot::cell(origin_cell.0, origin_cell.1, 0))
        {
            self.cupboards.push(Cupboard {
                owner: owner.to_string(),
                at: Slot::cell(origin_cell.0, origin_cell.1, 0),
            });
        }
        placed
    }

    /// What a cupboard's upkeep is, per grade: every piece in its reach.
    pub fn upkeep(&self, cupboard: &Cupboard) -> BTreeMap<Grade, u32> {
        let mut cost = BTreeMap::new();
        for (slot, piece) in &self.pieces {
            if (cupboard.at.x - slot.x).abs() <= CUPBOARD_REACH
                && (cupboard.at.z - slot.z).abs() <= CUPBOARD_REACH
            {
                *cost.entry(piece.grade).or_insert(0) += piece.grade.upkeep();
            }
        }
        cost
    }

    /// Decay every piece of a grade not paid for, in reach of no paid
    /// cupboard (`paid`: the grades a cupboard paid this upkeep); the
    /// pieces gone.
    pub fn decay(&mut self, paid: &dyn Fn(Slot, Grade) -> bool) -> Vec<Slot> {
        let mut gone = Vec::new();
        for (slot, piece) in self.pieces.iter_mut() {
            if !paid(*slot, piece.grade) {
                piece.health -= piece.grade.health() * DECAY_SHARE;
                if piece.health <= 0.0 {
                    gone.push(*slot);
                }
            }
        }
        for slot in &gone {
            self.pieces.remove(slot);
        }
        gone
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_twig_wall_snaps_upgrades_and_an_unheld_floor_falls() {
        let mut b = Build::default();
        assert_eq!(
            b.place("us", Kind::Foundation, Slot::cell(0, 0, 0), (0, 0)),
            Ok(())
        );
        // A wall snaps to the foundation's nearest edge.
        let wall = Slot::at(Kind::Wall, [2.9, 0.0, 1.5]);
        assert_eq!(wall, Slot::edge(0, 0, 0, Side::East));
        assert_eq!(b.place("us", Kind::Wall, wall, (0, 0)), Ok(()));
        assert_eq!(b.pieces[&wall].grade, Grade::Twig);
        assert_eq!(b.upgrade("us", wall), Some(Grade::Wood));
        assert_eq!(b.pieces[&wall].health, 250.0);
        // A floor on the wall, and one beside it held by the first.
        let up = Slot::cell(0, 0, 1);
        assert_eq!(b.place("us", Kind::Floor, up, (0, 0)), Ok(()));
        assert_eq!(
            b.place("us", Kind::Floor, Slot::cell(0, 1, 1), (0, 0)),
            Ok(())
        );
        // A wall with no slab under it is refused.
        assert_eq!(
            b.place("us", Kind::Wall, Slot::edge(5, 5, 0, Side::North), (5, 5)),
            Err(Refused::NotHeld)
        );
        // The wall gone: both floors fall.
        b.hit(wall, 1000.0, (1, 0));
        let fell: Vec<Slot> = b.collapse().into_iter().map(|(s, _)| s).collect();
        assert_eq!(fell, vec![up, Slot::cell(0, 1, 1)]);
    }

    #[test]
    fn a_cupboard_keeps_others_out_and_upkeep_decays_the_unpaid() {
        let mut b = Build::default();
        b.cupboards.push(Cupboard {
            owner: "us".into(),
            at: Slot::cell(0, 0, 0),
        });
        assert_eq!(
            b.place("them", Kind::Foundation, Slot::cell(1, 1, 0), (1, 1)),
            Err(Refused::NotYours)
        );
        assert_eq!(
            b.place("us", Kind::Foundation, Slot::cell(1, 1, 0), (1, 1)),
            Ok(())
        );
        assert_eq!(
            b.upkeep(&b.cupboards[0].clone()).get(&Grade::Twig),
            Some(&1)
        );
        // Twig at 10 health loses 1 an upkeep unpaid: gone by the eleventh.
        let gone: Vec<Slot> = (0..11).flat_map(|_| b.decay(&|_, _| false)).collect();
        assert_eq!(gone, vec![Slot::cell(1, 1, 0)]);
    }

    #[test]
    fn the_soft_side_takes_more() {
        let mut b = Build::default();
        b.place("us", Kind::Foundation, Slot::cell(0, 0, 0), (0, 0))
            .unwrap();
        let wall = Slot::edge(0, 0, 0, Side::North);
        b.place("us", Kind::Wall, wall, (0, 0)).unwrap();
        b.upgrade("us", wall);
        assert_eq!(b.hit(wall, 10.0, (0, 1)), Some(240.0));
        assert_eq!(b.hit(wall, 10.0, (0, 0)), Some(220.0));
    }

    #[test]
    fn atlas_piece_families_matter_props_and_repair_work() {
        assert_eq!(Kind::Wall.next_in_family(), Kind::HalfWall);
        assert_eq!(Kind::Foundation.next_in_family(), Kind::TriangleFoundation);
        assert_eq!(Kind::Roof.next_in_family(), Kind::SlopedRoof);
        assert_eq!(Kind::Stairs.next_in_family(), Kind::Ramp);
        assert_eq!(Kind::Ramp.next_in_family(), Kind::Ladder);
        assert!(Grade::Wood.matter_props().flammability > 0.5);
        assert_eq!(Grade::Stone.matter_props().flammability, 0.0);
        assert!(Grade::Metal.matter_props().conductivity > 0.7);

        let mut b = Build::default();
        assert_eq!(
            b.place("us", Kind::TriangleFoundation, Slot::cell(0, 0, 0), (0, 0)),
            Ok(())
        );
        let hw = Slot::edge(0, 0, 0, Side::North);
        assert_eq!(b.place("us", Kind::HalfWall, hw, (0, 0)), Ok(()));
        b.upgrade("us", hw);
        assert!(!b.damage_at(hw, 50.0, false));
        assert_eq!(b.pieces[&hw].health, 200.0);
        assert!(b.repair(hw, 30.0));
        assert_eq!(b.pieces[&hw].health, 230.0);
        assert!(b.damage_at(hw, 300.0, false));
        assert!(!b.pieces.contains_key(&hw));
    }

    #[test]
    fn stamp_structure_def_converts_town_building_into_atlas_pieces() {
        use crate::structure::{Opening, RoomDef, Side as StructSide, StructureDef};
        let def = StructureDef {
            name: "cottage".into(),
            rooms: vec![RoomDef {
                origin: glam::Vec3::ZERO,
                interior: glam::Vec3::new(6.0, 3.0, 6.0),
                wall_thickness: 0.2,
                openings: vec![
                    Opening {
                        side: StructSide::South,
                        offset: 0.0,
                        width: 1.2,
                        sill: 0.0,
                        door: true,
                    },
                    Opening {
                        side: StructSide::North,
                        offset: 0.0,
                        width: 1.0,
                        sill: 1.0,
                        door: false,
                    },
                ],
                floor: true,
                ceiling: true,
            }],
            stairs: vec![],
            hatches: vec![],
            furniture: vec![],
            lights: vec![],
            parts: vec![],
            wall_color: [0.8, 0.8, 0.8],
            floor_color: [0.5, 0.4, 0.3],
        };
        let mut b = Build::default();
        let count = b.stamp_structure_def(&def, (0, 0), Grade::Wood, "town");
        assert!(count >= 12);
        assert!(b.pieces.values().any(|p| p.kind == Kind::Foundation));
        assert!(b.pieces.values().any(|p| p.kind == Kind::Doorway));
        assert!(b.pieces.values().any(|p| p.kind == Kind::Window));
        assert!(b.pieces.values().any(|p| p.kind == Kind::Roof));
        assert!(
            b.collapse().is_empty(),
            "stamped Atlas building must be structurally sound"
        );

        let mut unified = Build::default();
        let imported = unified.import_structure(&def, 0.0, 0.0, Grade::Stone);
        assert!(
            imported >= 8,
            "import_structure must populate unified Build pieces"
        );
        assert!(
            unified
                .pieces
                .values()
                .any(|p| p.kind == Kind::Foundation && p.grade == Grade::Stone)
        );
        assert!(unified.pieces.values().any(|p| p.kind == Kind::Doorway));
        assert!(unified.pieces.values().any(|p| p.kind == Kind::Window));
        assert!(unified.pieces.values().any(|p| p.kind == Kind::Roof));
    }

    #[test]
    fn demolish_respects_privilege_and_returns_piece() {
        let mut b = Build::default();
        let f = Slot::cell(0, 0, 0);
        let w = Slot::edge(0, 0, 0, Side::North);
        assert_eq!(b.place("us", Kind::Foundation, f, (0, 0)), Ok(()));
        assert_eq!(b.place("us", Kind::Wall, w, (0, 0)), Ok(()));
        b.upgrade("us", w);
        b.cupboards.push(Cupboard {
            owner: "us".into(),
            at: f,
        });

        assert!(b.demolish("them", w).is_none());
        assert!(b.pieces.contains_key(&w));

        let removed = b.demolish("us", w).expect("owner may demolish piece");
        assert_eq!(removed.kind, Kind::Wall);
        assert_eq!(removed.grade, Grade::Wood);
        assert!(!b.pieces.contains_key(&w));
    }
}
