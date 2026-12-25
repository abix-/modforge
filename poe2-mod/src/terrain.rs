//! The zone's terrain: ground height and walkable cells per grid cell,
//! read the way GameHelper2 does (GameOffsets/Objects/States/InGameState
//! AreaInstanceOffsets.cs TerrainStruct and TileStructure; RemoteObjects
//! States/InGameStateObjects AreaInstance.cs GetTerrainHeight,
//! GetSubTerrainHeight, TryGetTerrainDimensions; Plugins/Radar
//! MapEdgeDetector.cs for the walkable nibbles).
//!
//! The zone is a grid of tiles, each 23 by 23 grid cells. A cell's
//! height is its tile's height times the zone's multiplier plus the
//! cell's own small height, with the tile's rotation applied, times
//! -7.8125. The two small rotation tables come from the game's code
//! (the Terrain Rotation Selector and Terrain Rotator Helper statics).

use anyhow::{Context, Result, ensure};
use modforge::msvc_std::{Vector, read_vector};
use modforge::process_memory::ProcessMemory;
use std::collections::HashMap;

/// AreaInstanceOffsets.TerrainMetadata. GameHelper2 has 0x8D0; on the
/// build of 2026-11-06 it moved 0x28 on (research_offsets).
pub const AREA_TERRAIN: u64 = 0x8F8;
/// TerrainStruct.
pub mod meta {
    pub const TOTAL_TILES: u64 = 0x18;
    pub const TILES: u64 = 0x28;
    pub const WALKABLE: u64 = 0xD0;
    /// GameHelper2 GridLandscapeData; ExileCore2 reads it as its terrain
    /// targeting data (IngameData ctor b__19_6 copies the struct and
    /// takes the vector 0x60 from its 0x148-byte end, b__19_5 the
    /// pathfinding one 0x78 from it, which is WALKABLE), unpacked as
    /// walkable is (GetTerrainLayerData for both).
    pub const TARGETING: u64 = 0xE8;
    pub const BYTES_PER_ROW: u64 = 0x130;
    pub const HEIGHT_MULTIPLIER: u64 = 0x134;
}
/// TileStructure.TileToGridConversion and TileToWorldConversion.
pub const TILE_CELLS: usize = 0x17;
pub const TILE_WORLD: f32 = 250.0;
/// TerrainStruct.TileHeightFinalMultiplier.
pub const HEIGHT_FINAL: f32 = 7.8125;
/// AreaInstance.MaxTerrainGridCells.
const MAX_CELLS: u64 = 100_000_000;
/// Core.RotationSelector and Core.RotatorHelper sizes.
pub const ROTATION_SELECTOR_LEN: usize = 9;
pub const ROTATOR_HELPER_LEN: usize = 25;

/// World units per grid cell (AreaInstance.WorldToGridConvertor).
pub fn world_per_cell() -> f32 {
    TILE_WORLD / TILE_CELLS as f32
}

/// TileStructure, 0x38 bytes.
#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub struct Tile {
    pub sub_tiles: u64,
    pub tgt_file: u64,
    _pad: [u8; 0x20],
    pub height: i16,
    _pad2: [u8; 2],
    pub id_x: u8,
    pub id_y: u8,
    pub rotation: u8,
    _pad3: u8,
}

/// One zone's terrain, read once per zone.
#[derive(Debug, Default)]
pub struct Terrain {
    pub tiles_x: usize,
    pub tiles_y: usize,
    pub height_multiplier: i16,
    pub bytes_per_row: usize,
    tiles: Vec<Tile>,
    sub_heights: HashMap<u64, Vec<i8>>,
    walkable: Vec<u8>,
    rotation_selector: Vec<u8>,
    rotator_helper: Vec<u8>,
}

impl Terrain {
    pub fn cells(&self) -> (usize, usize) {
        (self.tiles_x * TILE_CELLS, self.tiles_y * TILE_CELLS)
    }

    /// GameHelper2 GetTerrainHeight for one cell, in world units. None
    /// outside the zone or when the tile's small heights were not read.
    pub fn height(&self, x: usize, y: usize) -> Option<f32> {
        let (cx, cy) = self.cells();
        if x >= cx || y >= cy {
            return None;
        }
        let tile = self
            .tiles
            .get((y / TILE_CELLS) * self.tiles_x + x / TILE_CELLS)?;
        let sub = self.sub_heights.get(&tile.sub_tiles)?;
        let (rx, ry) = (x % TILE_CELLS, y % TILE_CELLS);
        let selected = match self.rotation_selector.get(usize::from(tile.rotation)) {
            Some(r) => (usize::from(*r) * 3).min(24),
            None => 24,
        };
        let helper = |i: usize| usize::from(self.rotator_helper.get(i).copied().unwrap_or(0));
        let rotator = [TILE_CELLS - rx - 1, rx, TILE_CELLS - ry - 1, ry];
        let (x0, x1, y0) = (helper(selected), helper(selected + 1), helper(selected + 2));
        let y1 = if x0 == 0 { 2 } else { 0 };
        let fx = rotator.get(x0 * 2 + x1).copied().unwrap_or(0);
        let fy = rotator.get(y0 + y1).copied().unwrap_or(0);
        let small = sub_height(sub, fy, fx);
        let h = f32::from(tile.height) * f32::from(self.height_multiplier) + small as f32;
        Some(-(h * HEIGHT_FINAL))
    }

    /// GameHelper2 MapEdgeDetector: two cells per byte, the even one in
    /// the low four bits. 0 is not walkable; 1 to 5 are walkable for
    /// entities up to that size.
    pub fn walkable(&self, x: usize, y: usize) -> u8 {
        nibble(&self.walkable, self.bytes_per_row, x, y)
    }

    /// A flat terrain of only walkable data, for tests.
    #[cfg(test)]
    pub fn with_walkable(bytes_per_row: usize, walkable: Vec<u8>) -> Self {
        Self {
            bytes_per_row,
            walkable,
            ..Self::default()
        }
    }

    /// MapEdgeDetector.TotalRows: rows of walkable data.
    pub fn rows(&self) -> usize {
        self.walkable
            .len()
            .checked_div(self.bytes_per_row)
            .unwrap_or(0)
    }

    /// The tiles, row by row.
    pub fn tiles(&self) -> &[Tile] {
        &self.tiles
    }

    /// The cell can be walked on (LineWalker.IsWalkable without doors).
    pub fn open(&self, c: (i32, i32)) -> bool {
        match (usize::try_from(c.0), usize::try_from(c.1)) {
            (Ok(x), Ok(y)) => self.walkable(x, y) != 0,
            _ => false,
        }
    }

    /// The grid cell of a world position.
    pub fn cell_of(x: f32, y: f32) -> (usize, usize) {
        let w = world_per_cell();
        ((x / w).max(0.0) as usize, (y / w).max(0.0) as usize)
    }
}

/// One cell of a packed grid: two cells per byte, the even one in the
/// low four bits; 0 outside it.
fn nibble(data: &[u8], bytes_per_row: usize, x: usize, y: usize) -> u8 {
    if x / 2 >= bytes_per_row {
        return 0;
    }
    let shift = if x.is_multiple_of(2) { 0 } else { 4 };
    data.get(y * bytes_per_row + x / 2)
        .map_or(0, |b| (b >> shift) & 0xF)
}

/// The terrain targeting grid alone, light enough to read each zone
/// for line of sight.
#[derive(Debug, Default)]
pub struct Targeting {
    bytes_per_row: usize,
    data: Vec<u8>,
}

impl Targeting {
    #[cfg(test)]
    pub fn with(bytes_per_row: usize, data: Vec<u8>) -> Self {
        Self {
            bytes_per_row,
            data,
        }
    }

    pub fn value(&self, x: i32, y: i32) -> u8 {
        match (usize::try_from(x), usize::try_from(y)) {
            (Ok(x), Ok(y)) => nibble(&self.data, self.bytes_per_row, x, y),
            _ => 0,
        }
    }

    /// Every cell on the straight line from `from` to `to` (Bresenham)
    /// has a targeting value above 0, the end cells left out: they hold
    /// the bodies.
    pub fn clear(&self, from: (i32, i32), to: (i32, i32)) -> bool {
        let (mut x, mut y) = from;
        let (dx, dy) = ((to.0 - x).abs(), -(to.1 - y).abs());
        let (sx, sy) = (if x < to.0 { 1 } else { -1 }, if y < to.1 { 1 } else { -1 });
        let mut err = dx + dy;
        loop {
            if (x, y) == to {
                return true;
            }
            if (x, y) != from && self.value(x, y) == 0 {
                return false;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }
}

/// The zone's terrain targeting grid.
pub fn read_targeting(mem: &ProcessMemory, area: u64) -> Result<Targeting> {
    let at = area + AREA_TERRAIN;
    let bytes_per_row: i32 = mem.read_value(at + meta::BYTES_PER_ROW)?;
    Ok(Targeting {
        bytes_per_row: usize::try_from(bytes_per_row).unwrap_or(0),
        data: read_vector(mem, at + meta::TARGETING).context("read targeting grid")?,
    })
}

/// GameHelper2 GetSubTerrainHeight: the small heights are packed by
/// how many distinct values the tile has.
pub fn sub_height(sub: &[i8], y: usize, x: usize) -> i32 {
    if x >= TILE_CELLS || y >= TILE_CELLS || sub.is_empty() {
        return 0;
    }
    let index = y * TILE_CELLS + x;
    let at = |i: usize| sub.get(i).copied().map_or(0, i32::from);
    let packed = |i: usize| sub.get(i).copied().map_or(0, |b| b as u8);
    match sub.len() {
        0x01 => at(0),
        0x45 => at(usize::from(
            (packed((index >> 3) + 2) >> (index & 7)) & 0x01,
        )),
        0x89 => at(usize::from(
            (packed((index >> 2) + 4) >> ((index & 3) << 1)) & 0x03,
        )),
        0x119 => at(usize::from(
            (packed((index >> 1) + 16) >> ((index & 1) << 2)) & 0x0F,
        )),
        _ => at(index),
    }
}

/// GameHelper2 TryGetTerrainDimensions: the tile counts, when they fit
/// the cell limit and the tile vector holds exactly that many tiles.
pub fn dimensions(total: [i64; 2], tiles: &Vector) -> Option<(usize, usize)> {
    let [tx, ty] = total;
    if tx <= 0 || ty <= 0 {
        return None;
    }
    let (tx, ty) = (tx as u64, ty as u64);
    let cells = tx
        .checked_mul(TILE_CELLS as u64)?
        .checked_mul(ty.checked_mul(TILE_CELLS as u64)?)?;
    if cells > MAX_CELLS || tiles.first == 0 || tiles.last < tiles.first || tiles.end < tiles.last {
        return None;
    }
    if tiles.last - tiles.first != tx * ty * size_of::<Tile>() as u64 {
        return None;
    }
    Some((tx as usize, ty as usize))
}

/// The terrain of the area instance at `area`, with the two rotation
/// tables read from the game's statics.
pub fn read(
    mem: &ProcessMemory,
    area: u64,
    rotation_selector: Vec<u8>,
    rotator_helper: Vec<u8>,
) -> Result<Terrain> {
    let at = area + AREA_TERRAIN;
    let total: [i64; 2] = mem
        .read_value(at + meta::TOTAL_TILES)
        .context("read tile counts")?;
    let header: Vector = mem
        .read_value(at + meta::TILES)
        .context("read tile vector")?;
    let (tiles_x, tiles_y) =
        dimensions(total, &header).with_context(|| format!("terrain does not fit: {total:?}"))?;
    let tiles: Vec<Tile> = read_vector(mem, at + meta::TILES).context("read tiles")?;
    ensure!(
        tiles.len() == tiles_x * tiles_y,
        "tile count changed while reading"
    );
    let mut sub_heights = HashMap::new();
    for t in &tiles {
        if t.sub_tiles == 0 || sub_heights.contains_key(&t.sub_tiles) {
            continue;
        }
        if let Ok(h) = read_vector::<i8>(mem, t.sub_tiles) {
            sub_heights.insert(t.sub_tiles, h);
        }
    }
    let bytes_per_row: i32 = mem.read_value(at + meta::BYTES_PER_ROW)?;
    Ok(Terrain {
        tiles_x,
        tiles_y,
        height_multiplier: mem.read_value(at + meta::HEIGHT_MULTIPLIER)?,
        bytes_per_row: usize::try_from(bytes_per_row).unwrap_or(0),
        tiles,
        sub_heights,
        walkable: read_vector(mem, at + meta::WALKABLE).unwrap_or_default(),
        rotation_selector,
        rotator_helper,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::tests::put;

    fn vector_of<T>(items: &[T]) -> Vector {
        let first = items.as_ptr() as u64;
        let last = first + size_of_val(items) as u64;
        Vector {
            first,
            last,
            end: last,
        }
    }

    #[test]
    fn tile_is_gamehelper2_size() {
        assert_eq!(size_of::<Tile>(), 0x38);
    }

    #[test]
    fn small_heights_unpack_like_gamehelper2() {
        assert_eq!(sub_height(&[-3], 5, 5), -3);
        // 0x45 bytes: two values, then one bit per cell from byte 2.
        let mut two = vec![10i8, 20];
        two.resize(0x45, 0);
        two[2] = 0b10;
        assert_eq!(sub_height(&two, 0, 0), 10);
        assert_eq!(sub_height(&two, 0, 1), 20);
        // Full array: one value per cell.
        let full: Vec<i8> = (0..(TILE_CELLS * TILE_CELLS))
            .map(|i| (i % 100) as i8)
            .collect();
        assert_eq!(sub_height(&full, 1, 2), (TILE_CELLS + 2) as i32);
        assert_eq!(sub_height(&full, TILE_CELLS, 0), 0);
    }

    #[test]
    fn dimensions_need_a_matching_tile_vector() {
        let tiles = [Tile::default(); 6];
        let v = vector_of(&tiles);
        assert_eq!(dimensions([3, 2], &v), Some((3, 2)));
        assert_eq!(dimensions([2, 2], &v), None);
        assert_eq!(dimensions([0, 2], &v), None);
        assert_eq!(dimensions([100_000, 100_000], &v), None);
    }

    #[test]
    fn walkable_nibbles() {
        let t = Terrain {
            bytes_per_row: 2,
            walkable: vec![0x21, 0x00, 0x50, 0x03],
            ..Terrain::default()
        };
        assert_eq!(t.walkable(0, 0), 1);
        assert_eq!(t.walkable(1, 0), 2);
        assert_eq!(t.walkable(1, 1), 5);
        assert_eq!(t.walkable(2, 1), 3);
        assert_eq!(t.walkable(4, 0), 0);
    }

    #[test]
    fn reads_terrain_and_heights() {
        let mem = ProcessMemory::open(std::process::id()).expect("open own pid read-only");
        let small = [4i8];
        let sub = vector_of(&small);
        let mut tiles = [Tile::default(); 2];
        tiles[0].sub_tiles = &sub as *const _ as u64;
        tiles[0].height = 2;
        tiles[1].sub_tiles = &sub as *const _ as u64;
        tiles[1].height = -1;
        let walk = [0x11u8; 24];
        let t0 = AREA_TERRAIN as usize;
        let mut area = vec![0u8; t0 + 0x140];
        put(&mut area[..], t0 + 0x18, [2i64, 1]);
        put(&mut area[..], t0 + 0x28, vector_of(&tiles));
        put(&mut area[..], t0 + 0xD0, vector_of(&walk));
        put(&mut area[..], t0 + 0x130, 12i32);
        put(&mut area[..], t0 + 0x134, 3i16);

        let t = read(&mem, area.as_ptr() as u64, vec![0; 9], vec![0; 25]).unwrap();
        assert_eq!((t.tiles_x, t.tiles_y), (2, 1));
        assert_eq!(t.cells(), (46, 23));
        // (2 * 3 + 4) * -7.8125 and (-1 * 3 + 4) * -7.8125.
        assert_eq!(t.height(0, 0), Some(-78.125));
        assert_eq!(t.height(30, 10), Some(-7.8125));
        assert_eq!(t.height(46, 0), None);
        assert_eq!(t.walkable(3, 1), 1);
    }

    #[test]
    fn a_wall_between_blocks_the_line() {
        // 8 cells wide (4 bytes a row), 3 rows, all 1, then a wall of
        // 0 at x 4 in the middle row.
        let mut data = vec![0x11u8; 12];
        data[4 + 2] = 0x10; // row 1, x 4 is the low nibble
        let t = Targeting::with(4, data);
        assert_eq!(t.value(4, 1), 0);
        assert_eq!(t.value(5, 1), 1);
        assert!(!t.clear((0, 1), (7, 1)));
        assert!(t.clear((0, 0), (7, 0)));
        // The end cells do not count.
        assert!(t.clear((4, 1), (7, 1)));
        assert!(t.clear((2, 1), (2, 1)));
    }
}
