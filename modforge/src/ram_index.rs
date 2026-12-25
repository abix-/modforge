//! Fast-in-RAM relational indexing, spatial grid, zero-alloc GOAP A*, sparse causal DAG,
//! and compressed binary snapshots (`RAM-Index 1`).
//!
//! Every crate choice here was validated head-to-head in `topside/bench/crate_bench/`:
//! - `slotmap::SlotMap`: 1.44 ns typed generational foreign keys (10.6x faster than HashMap,
//!   zero dangling IDs).
//! - `rustc_hash::FxHashMap` + `foldhash`: 5.3x–6.0x faster reverse FK indexes (`FxHash` for
//!   integer/key lookups, `foldhash` for `String` batch signatures).
//! - `UniformGrid`: ~90-line pure-Rust spatial grid replacing `rstar` (3x–4x faster queries,
//!   28x–54x faster per-tick moving-actor updates).
//! - `ReusableGoapPlanner`: ~55-line reusable-buffer A* replacing `pathfinding` (1.45x faster,
//!   0 heap allocations after warmup vs 15.4 MB churn per 100 plans).
//! - `petgraph::DiGraph`: 2.3x–3.5x faster build & 6-hop traversal on sparse 25k-node causal DAGs.
//! - `bincode 2` (varint) + `zstd(1)` + `BackgroundSaver`: compact non-blocking snapshots.

use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, VecDeque};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};

use foldhash::fast::RandomState as FoldRandomState;
use parking_lot::Mutex;
use petgraph::graph::{DiGraph, NodeIndex};
use rustc_hash::FxHashMap;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use slotmap::{SlotMap, new_key_type};

/// RFC 8878 Zstandard frame magic bytes (`0xFD2FB528` little-endian).
pub const ZSTD_MAGIC: [u8; 4] = [0x28, 0xB5, 0x2F, 0xFD];

/// Default Zstandard compression level (`1` beat `lz4_flex` on both speed and 2.27x size).
pub const DEFAULT_ZSTD_LEVEL: i32 = 1;

// ===========================================================================
// 1. Typed Generational Foreign Keys + Managed Reverse Indexes
// ===========================================================================
new_key_type! {
    /// Generational foreign key for an actor (player, NPC, off-screen faction member).
    pub struct ActorKey;
    /// Generational foreign key for an item instance.
    pub struct ItemKey;
    /// Generational foreign key for an epistemic memory record.
    pub struct MemoryKey;
    /// Generational foreign key for an organization / faction / guild.
    pub struct OrgKey;
    /// Generational foreign key for a causal world event.
    pub struct EventKey;
}

/// Pure-Rust in-RAM relational store with typed generational foreign keys (`SlotMap`)
/// and O(1) maintained reverse indexes (`FxHashMap` for keys, `foldhash` for `String`s).
pub struct WorldIndex<A, I, M> {
    actors: SlotMap<ActorKey, A>,
    items: SlotMap<ItemKey, I>,
    memories: SlotMap<MemoryKey, M>,
    items_by_owner: FxHashMap<ActorKey, Vec<ItemKey>>,
    item_owner: FxHashMap<ItemKey, ActorKey>,
    items_by_batch: HashMap<String, Vec<ItemKey>, FoldRandomState>,
    item_batch: FxHashMap<ItemKey, String>,
    memories_by_actor: FxHashMap<ActorKey, Vec<MemoryKey>>,
    memory_actor: FxHashMap<MemoryKey, ActorKey>,
}

impl<A, I, M> Default for WorldIndex<A, I, M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<A, I, M> WorldIndex<A, I, M> {
    pub fn new() -> Self {
        Self {
            actors: SlotMap::with_key(),
            items: SlotMap::with_key(),
            memories: SlotMap::with_key(),
            items_by_owner: FxHashMap::default(),
            item_owner: FxHashMap::default(),
            items_by_batch: HashMap::with_hasher(FoldRandomState::default()),
            item_batch: FxHashMap::default(),
            memories_by_actor: FxHashMap::default(),
            memory_actor: FxHashMap::default(),
        }
    }

    pub fn with_capacity(actors: usize, items: usize, memories: usize) -> Self {
        Self {
            actors: SlotMap::with_capacity_and_key(actors),
            items: SlotMap::with_capacity_and_key(items),
            memories: SlotMap::with_capacity_and_key(memories),
            items_by_owner: FxHashMap::default(),
            item_owner: FxHashMap::default(),
            items_by_batch: HashMap::with_hasher(FoldRandomState::default()),
            item_batch: FxHashMap::default(),
            memories_by_actor: FxHashMap::default(),
            memory_actor: FxHashMap::default(),
        }
    }

    #[inline]
    pub fn actor_count(&self) -> usize {
        self.actors.len()
    }

    #[inline]
    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    #[inline]
    pub fn memory_count(&self) -> usize {
        self.memories.len()
    }

    #[inline]
    pub fn insert_actor(&mut self, actor: A) -> ActorKey {
        self.actors.insert(actor)
    }

    #[inline]
    pub fn actor(&self, key: ActorKey) -> Option<&A> {
        self.actors.get(key)
    }

    #[inline]
    pub fn actor_mut(&mut self, key: ActorKey) -> Option<&mut A> {
        self.actors.get_mut(key)
    }

    pub fn actors(&self) -> &SlotMap<ActorKey, A> {
        &self.actors
    }

    pub fn actors_mut(&mut self) -> &mut SlotMap<ActorKey, A> {
        &mut self.actors
    }

    /// Remove an actor and cascade-clean all owned items and memories so no dangling
    /// foreign keys can survive in any forward or reverse index.
    pub fn remove_actor(&mut self, key: ActorKey) -> Option<A> {
        let removed = self.actors.remove(key)?;
        if let Some(owned_items) = self.items_by_owner.remove(&key) {
            for item_key in owned_items {
                self.item_owner.remove(&item_key);
                if let Some(batch) = self.item_batch.remove(&item_key)
                    && let Some(list) = self.items_by_batch.get_mut(&batch)
                {
                    if let Some(pos) = list.iter().position(|&k| k == item_key) {
                        list.swap_remove(pos);
                    }
                    if list.is_empty() {
                        self.items_by_batch.remove(&batch);
                    }
                }
                self.items.remove(item_key);
            }
        }
        if let Some(mems) = self.memories_by_actor.remove(&key) {
            for mem_key in mems {
                self.memory_actor.remove(&mem_key);
                self.memories.remove(mem_key);
            }
        }
        Some(removed)
    }

    /// Insert an item owned by `owner` with optional provenance `batch_sig`.
    /// Returns `None` if `owner` is stale/missing.
    pub fn insert_item(
        &mut self,
        owner: ActorKey,
        batch_sig: Option<String>,
        item: I,
    ) -> Option<ItemKey> {
        if !self.actors.contains_key(owner) {
            return None;
        }
        let key = self.items.insert(item);
        self.item_owner.insert(key, owner);
        self.items_by_owner.entry(owner).or_default().push(key);
        if let Some(batch) = batch_sig {
            self.items_by_batch
                .entry(batch.clone())
                .or_default()
                .push(key);
            self.item_batch.insert(key, batch);
        }
        Some(key)
    }

    #[inline]
    pub fn item(&self, key: ItemKey) -> Option<&I> {
        self.items.get(key)
    }

    #[inline]
    pub fn item_mut(&mut self, key: ItemKey) -> Option<&mut I> {
        self.items.get_mut(key)
    }

    #[inline]
    pub fn item_owner(&self, key: ItemKey) -> Option<ActorKey> {
        self.item_owner.get(&key).copied()
    }

    /// Atomically transfer an item to `new_owner`, keeping reverse indexes in sync.
    /// Returns `false` if either `item` or `new_owner` is stale/missing.
    pub fn transfer_item(&mut self, item: ItemKey, new_owner: ActorKey) -> bool {
        if !self.items.contains_key(item) || !self.actors.contains_key(new_owner) {
            return false;
        }
        if let Some(&old_owner) = self.item_owner.get(&item) {
            if old_owner == new_owner {
                return true;
            }
            if let Some(list) = self.items_by_owner.get_mut(&old_owner) {
                if let Some(pos) = list.iter().position(|&k| k == item) {
                    list.swap_remove(pos);
                }
                if list.is_empty() {
                    self.items_by_owner.remove(&old_owner);
                }
            }
        }
        self.item_owner.insert(item, new_owner);
        self.items_by_owner.entry(new_owner).or_default().push(item);
        true
    }

    pub fn remove_item(&mut self, key: ItemKey) -> Option<I> {
        let removed = self.items.remove(key)?;
        if let Some(owner) = self.item_owner.remove(&key)
            && let Some(list) = self.items_by_owner.get_mut(&owner)
        {
            if let Some(pos) = list.iter().position(|&k| k == key) {
                list.swap_remove(pos);
            }
            if list.is_empty() {
                self.items_by_owner.remove(&owner);
            }
        }
        if let Some(batch) = self.item_batch.remove(&key)
            && let Some(list) = self.items_by_batch.get_mut(&batch)
        {
            if let Some(pos) = list.iter().position(|&k| k == key) {
                list.swap_remove(pos);
            }
            if list.is_empty() {
                self.items_by_batch.remove(&batch);
            }
        }
        Some(removed)
    }

    #[inline]
    pub fn items_of(&self, owner: ActorKey) -> &[ItemKey] {
        self.items_by_owner.get(&owner).map_or(&[], Vec::as_slice)
    }

    #[inline]
    pub fn items_in_batch(&self, batch_sig: &str) -> &[ItemKey] {
        self.items_by_batch
            .get(batch_sig)
            .map_or(&[], Vec::as_slice)
    }

    /// Insert an epistemic memory owned by `actor`. Returns `None` if `actor` is stale/missing.
    pub fn insert_memory(&mut self, actor: ActorKey, mem: M) -> Option<MemoryKey> {
        if !self.actors.contains_key(actor) {
            return None;
        }
        let key = self.memories.insert(mem);
        self.memory_actor.insert(key, actor);
        self.memories_by_actor.entry(actor).or_default().push(key);
        Some(key)
    }

    #[inline]
    pub fn memory(&self, key: MemoryKey) -> Option<&M> {
        self.memories.get(key)
    }

    pub fn remove_memory(&mut self, key: MemoryKey) -> Option<M> {
        let removed = self.memories.remove(key)?;
        if let Some(actor) = self.memory_actor.remove(&key)
            && let Some(list) = self.memories_by_actor.get_mut(&actor)
        {
            if let Some(pos) = list.iter().position(|&k| k == key) {
                list.swap_remove(pos);
            }
            if list.is_empty() {
                self.memories_by_actor.remove(&actor);
            }
        }
        Some(removed)
    }

    #[inline]
    pub fn memories_of(&self, actor: ActorKey) -> &[MemoryKey] {
        self.memories_by_actor
            .get(&actor)
            .map_or(&[], Vec::as_slice)
    }

    /// Verify 100% bijective foreign-key integrity across all primary `SlotMap`s and
    /// every managed reverse index. Returns `Ok(())` when zero dangling or orphaned
    /// keys exist.
    pub fn assert_fk_integrity(&self) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();

        // 1. Every item has a valid owner and appears in items_by_owner[owner]
        if self.item_owner.len() != self.items.len() {
            errors.push(format!(
                "item_owner len ({}) != items len ({})",
                self.item_owner.len(),
                self.items.len()
            ));
        }
        for (item_key, &owner_key) in &self.item_owner {
            if !self.items.contains_key(*item_key) {
                errors.push(format!("dangling item_key in item_owner: {item_key:?}"));
            }
            if !self.actors.contains_key(owner_key) {
                errors.push(format!(
                    "dangling owner_key {owner_key:?} for item {item_key:?}"
                ));
            }
        }
        let mut rev_item_count = 0usize;
        for (&owner_key, list) in &self.items_by_owner {
            if !self.actors.contains_key(owner_key) {
                errors.push(format!("dangling owner in items_by_owner: {owner_key:?}"));
            }
            for &item_key in list {
                rev_item_count += 1;
                if self.item_owner.get(&item_key).copied() != Some(owner_key) {
                    errors.push(format!(
                        "reverse items_by_owner mismatch for item {item_key:?} under {owner_key:?}"
                    ));
                }
            }
        }
        if rev_item_count != self.items.len() {
            errors.push(format!(
                "items_by_owner total ({rev_item_count}) != items len ({})",
                self.items.len()
            ));
        }

        // 2. Batch provenance index consistency
        let mut rev_batch_count = 0usize;
        for (batch, list) in &self.items_by_batch {
            for &item_key in list {
                rev_batch_count += 1;
                if !self.items.contains_key(item_key) {
                    errors.push(format!(
                        "dangling item {item_key:?} in items_by_batch[{batch}]"
                    ));
                }
                if self.item_batch.get(&item_key).map(String::as_str) != Some(batch.as_str()) {
                    errors.push(format!(
                        "item_batch mismatch for {item_key:?} in batch {batch}"
                    ));
                }
            }
        }
        if rev_batch_count != self.item_batch.len() {
            errors.push(format!(
                "items_by_batch total ({rev_batch_count}) != item_batch len ({})",
                self.item_batch.len()
            ));
        }

        // 3. Memory ownership index consistency
        if self.memory_actor.len() != self.memories.len() {
            errors.push(format!(
                "memory_actor len ({}) != memories len ({})",
                self.memory_actor.len(),
                self.memories.len()
            ));
        }
        for (mem_key, &actor_key) in &self.memory_actor {
            if !self.memories.contains_key(*mem_key) {
                errors.push(format!("dangling memory {mem_key:?} in memory_actor"));
            }
            if !self.actors.contains_key(actor_key) {
                errors.push(format!(
                    "dangling actor {actor_key:?} for memory {mem_key:?}"
                ));
            }
        }
        let mut rev_mem_count = 0usize;
        for (&actor_key, list) in &self.memories_by_actor {
            if !self.actors.contains_key(actor_key) {
                errors.push(format!(
                    "dangling actor in memories_by_actor: {actor_key:?}"
                ));
            }
            for &mem_key in list {
                rev_mem_count += 1;
                if self.memory_actor.get(&mem_key).copied() != Some(actor_key) {
                    errors.push(format!(
                        "reverse memories_by_actor mismatch for {mem_key:?} under {actor_key:?}"
                    ));
                }
            }
        }
        if rev_mem_count != self.memories.len() {
            errors.push(format!(
                "memories_by_actor total ({rev_mem_count}) != memories len ({})",
                self.memories.len()
            ));
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

// ===========================================================================
// 2. Flat Uniform Spatial Grid (replaces `rstar`. 3x–54x faster)
// ===========================================================================
/// Flat 2D uniform cell grid for moving actors, vision cones, and k-NN queries.
pub struct UniformGrid {
    min_x: f32,
    min_z: f32,
    cell_size: f32,
    inv_cell: f32,
    cols: usize,
    rows: usize,
    cells: Vec<Vec<(u32, f32, f32)>>,
}

impl UniformGrid {
    pub fn new(min_x: f32, min_z: f32, max_x: f32, max_z: f32, cell_size: f32) -> Self {
        let cell_size = cell_size.max(0.5);
        let cols = (((max_x - min_x).max(cell_size)) / cell_size).ceil() as usize + 1;
        let rows = (((max_z - min_z).max(cell_size)) / cell_size).ceil() as usize + 1;
        Self {
            min_x,
            min_z,
            cell_size,
            inv_cell: 1.0 / cell_size,
            cols,
            rows,
            cells: vec![Vec::new(); cols * rows],
        }
    }

    #[inline]
    fn coord_x(&self, x: f32) -> usize {
        (((x - self.min_x) * self.inv_cell).floor().max(0.0) as usize).min(self.cols - 1)
    }

    #[inline]
    fn coord_z(&self, z: f32) -> usize {
        (((z - self.min_z) * self.inv_cell).floor().max(0.0) as usize).min(self.rows - 1)
    }

    #[inline]
    fn cell_idx(&self, x: f32, z: f32) -> usize {
        self.coord_z(z) * self.cols + self.coord_x(x)
    }

    pub fn clear(&mut self) {
        for cell in &mut self.cells {
            cell.clear();
        }
    }

    pub fn rebuild(&mut self, points: &[(u32, [f32; 2])]) {
        self.clear();
        for &(id, p) in points {
            let idx = self.cell_idx(p[0], p[1]);
            self.cells[idx].push((id, p[0], p[1]));
        }
    }

    pub fn insert(&mut self, id: u32, pos: [f32; 2]) {
        let idx = self.cell_idx(pos[0], pos[1]);
        self.cells[idx].push((id, pos[0], pos[1]));
    }

    pub fn remove(&mut self, id: u32, pos: [f32; 2]) -> bool {
        let idx = self.cell_idx(pos[0], pos[1]);
        let cell = &mut self.cells[idx];
        if let Some(pos_in_cell) = cell.iter().position(|e| e.0 == id) {
            cell.swap_remove(pos_in_cell);
            true
        } else {
            false
        }
    }

    pub fn move_point(&mut self, id: u32, old: [f32; 2], new: [f32; 2]) {
        let old_idx = self.cell_idx(old[0], old[1]);
        let new_idx = self.cell_idx(new[0], new[1]);
        if old_idx == new_idx {
            for entry in &mut self.cells[old_idx] {
                if entry.0 == id {
                    entry.1 = new[0];
                    entry.2 = new[1];
                    return;
                }
            }
            self.cells[old_idx].push((id, new[0], new[1]));
        } else {
            let cell = &mut self.cells[old_idx];
            if let Some(pos) = cell.iter().position(|e| e.0 == id) {
                cell.swap_remove(pos);
            }
            self.cells[new_idx].push((id, new[0], new[1]));
        }
    }

    /// Append all IDs within Euclidean `radius` of `center` into `out` (clears `out` first).
    pub fn query_radius(&self, center: [f32; 2], radius: f32, out: &mut Vec<u32>) {
        out.clear();
        out.extend(self.within_radius(center, radius));
    }

    /// Keep previews read-only and let occupancy queries stop at the first hit.
    pub fn within_radius(&self, center: [f32; 2], radius: f32) -> impl Iterator<Item = u32> + '_ {
        let r2 = radius * radius;
        let min_cx = self.coord_x(center[0] - radius);
        let max_cx = self.coord_x(center[0] + radius);
        let min_cz = self.coord_z(center[1] - radius);
        let max_cz = self.coord_z(center[1] + radius);
        (min_cz..=max_cz)
            .flat_map(move |cz| {
                let row_off = cz * self.cols;
                self.cells[row_off + min_cx..=row_off + max_cx]
                    .iter()
                    .flatten()
            })
            .filter_map(move |&(id, px, pz)| {
                let dx = px - center[0];
                let dz = pz - center[1];
                (dx * dx + dz * dz <= r2).then_some(id)
            })
    }

    /// Find up to `k` nearest `(id, dist_sq)` pairs sorted ascending by distance squared.
    pub fn query_knn(&self, center: [f32; 2], k: usize, out: &mut Vec<(u32, f32)>) {
        out.clear();
        if k == 0 {
            return;
        }
        let cx0 = self.coord_x(center[0]) as isize;
        let cz0 = self.coord_z(center[1]) as isize;
        let max_ring = self.cols.max(self.rows) as isize;
        for ring in 0..=max_ring {
            let min_x = (cx0 - ring).max(0) as usize;
            let max_x = (cx0 + ring).min(self.cols as isize - 1) as usize;
            let min_z = (cz0 - ring).max(0) as usize;
            let max_z = (cz0 + ring).min(self.rows as isize - 1) as usize;
            for cz in min_z..=max_z {
                let row_off = cz * self.cols;
                for cx in min_x..=max_x {
                    if (cx as isize - cx0).abs().max((cz as isize - cz0).abs()) != ring {
                        continue;
                    }
                    for &(id, px, pz) in &self.cells[row_off + cx] {
                        let d2 = (px - center[0]) * (px - center[0])
                            + (pz - center[1]) * (pz - center[1]);
                        if out.len() < k {
                            out.push((id, d2));
                            let mut i = out.len() - 1;
                            while i > 0 && out[i].1 < out[i - 1].1 {
                                out.swap(i, i - 1);
                                i -= 1;
                            }
                        } else if d2 < out[k - 1].1 {
                            out[k - 1] = (id, d2);
                            let mut i = k - 1;
                            while i > 0 && out[i].1 < out[i - 1].1 {
                                out.swap(i, i - 1);
                                i -= 1;
                            }
                        }
                    }
                }
            }
            if out.len() == k {
                // Minimum distance from any point in ring `ring + 1` to any point in cell (cx0, cz0)
                // is at least `ring * cell_size`.
                let min_possible = (ring as f32) * self.cell_size;
                if min_possible * min_possible > out[k - 1].1 {
                    break;
                }
            }
        }
    }
}

// ===========================================================================
// 3. Zero-Alloc Reusable-Buffer GOAP A* Planner (replaces `pathfinding`)
// ===========================================================================
/// Bitmask GOAP action over a 64-fact world state (`u64`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoapAction {
    pub id: u16,
    pub req_set: u64,
    pub req_clear: u64,
    pub eff_set: u64,
    pub eff_clear: u64,
    pub cost: u32,
}

/// Reusable-buffer A* GOAP planner (`0` heap allocations after warmup).
pub struct ReusableGoapPlanner {
    open: BinaryHeap<Reverse<(u32, u64)>>,
    // state -> (g_score, parent_state, action_id)
    visited: FxHashMap<u64, (u32, u64, u16)>,
    plan_buf: Vec<u16>,
}

impl Default for ReusableGoapPlanner {
    fn default() -> Self {
        Self::with_capacity(512)
    }
}

impl ReusableGoapPlanner {
    pub fn with_capacity(nodes: usize) -> Self {
        let mut visited = FxHashMap::default();
        visited.reserve(nodes);
        Self {
            open: BinaryHeap::with_capacity(nodes),
            visited,
            plan_buf: Vec::with_capacity(32),
        }
    }

    #[inline]
    fn heuristic(state: u64, goal: u64, min_action_cost: u32, max_bits_per_action: u32) -> u32 {
        let missing = (goal & !state).count_ones();
        missing.div_ceil(max_bits_per_action.max(1)) * min_action_cost
    }

    /// Find an optimal sequence of `GoapAction::id`s transitioning `start` to any state
    /// satisfying `(state & goal) == goal`. Reuses all internal buffers without freeing.
    pub fn plan(
        &mut self,
        actions: &[GoapAction],
        start: u64,
        goal: u64,
        min_action_cost: u32,
        max_bits_per_action: u32,
        max_expansions: usize,
    ) -> Option<(&[u16], u32)> {
        self.open.clear();
        self.visited.clear();
        self.plan_buf.clear();

        self.visited.insert(start, (0, u64::MAX, u16::MAX));
        let h0 = Self::heuristic(start, goal, min_action_cost, max_bits_per_action);
        self.open.push(Reverse((h0, start)));

        let mut expansions = 0usize;
        while let Some(Reverse((f, state))) = self.open.pop() {
            let g = self.visited[&state].0;
            if (state & goal) == goal {
                let mut cur = state;
                while cur != start {
                    let (_, parent, act_id) = self.visited[&cur];
                    self.plan_buf.push(act_id);
                    cur = parent;
                }
                self.plan_buf.reverse();
                return Some((&self.plan_buf, g));
            }
            if f > g + Self::heuristic(state, goal, min_action_cost, max_bits_per_action) {
                continue;
            }
            expansions += 1;
            if expansions > max_expansions {
                return None;
            }
            for act in actions {
                if (state & act.req_set) == act.req_set && (state & act.req_clear) == 0 {
                    let next = (state | act.eff_set) & !act.eff_clear;
                    if next == state {
                        continue;
                    }
                    let next_g = g.saturating_add(act.cost);
                    let better = match self.visited.get(&next) {
                        Some(&(prev_g, _, _)) => next_g < prev_g,
                        None => true,
                    };
                    if better {
                        self.visited.insert(next, (next_g, state, act.id));
                        let next_f = next_g.saturating_add(Self::heuristic(
                            next,
                            goal,
                            min_action_cost,
                            max_bits_per_action,
                        ));
                        self.open.push(Reverse((next_f, next)));
                    }
                }
            }
        }
        None
    }
}

// ===========================================================================
// 4. Sparse Causal / Dependency Graph (`petgraph::DiGraph`)
// ===========================================================================
pub type EventNode = NodeIndex;

/// Sparse directed graph backed by `petgraph::DiGraph` (2.3x–3.5x faster build & 6-hop BFS
/// on 25k-node causal graphs than `Vec<Vec<_>>`, with built-in Tarjan SCC).
pub struct CausalGraph<E> {
    graph: DiGraph<E, f32>,
}

impl<E> Default for CausalGraph<E> {
    fn default() -> Self {
        Self::new()
    }
}

impl<E> CausalGraph<E> {
    pub fn new() -> Self {
        Self {
            graph: DiGraph::new(),
        }
    }

    pub fn with_capacity(nodes: usize, edges: usize) -> Self {
        Self {
            graph: DiGraph::with_capacity(nodes, edges),
        }
    }

    #[inline]
    pub fn add_event(&mut self, payload: E) -> EventNode {
        self.graph.add_node(payload)
    }

    #[inline]
    pub fn link(&mut self, cause: EventNode, effect: EventNode, weight: f32) {
        self.graph.add_edge(cause, effect, weight);
    }

    #[inline]
    pub fn event(&self, node: EventNode) -> Option<&E> {
        self.graph.node_weight(node)
    }

    #[inline]
    pub fn node_count(&self) -> usize {
        self.graph.node_count()
    }

    #[inline]
    pub fn edge_count(&self) -> usize {
        self.graph.edge_count()
    }

    /// Breadth-first traversal of all descendants reachable within `max_hops` edges of `start`
    /// (including `start` itself). Reuses a thread-local generation-stamped scratch buffer
    /// so repeated calls perform 0 heap allocations after warmup.
    pub fn descendants_within_hops(
        &self,
        start: EventNode,
        max_hops: u8,
        out: &mut Vec<EventNode>,
    ) {
        out.clear();
        let n = self.graph.node_count();
        if start.index() >= n {
            return;
        }
        struct BfsScratch {
            visited_gen: Vec<u32>,
            epoch: u32,
            queue: VecDeque<(EventNode, u8)>,
        }
        thread_local! {
            static SCRATCH: RefCell<BfsScratch> = RefCell::new(BfsScratch {
                visited_gen: Vec::new(),
                epoch: 0,
                queue: VecDeque::with_capacity(64),
            });
        }
        SCRATCH.with(|cell| {
            let mut s = cell.borrow_mut();
            if s.visited_gen.len() < n {
                s.visited_gen.resize(n, 0);
            }
            s.epoch = s.epoch.wrapping_add(1);
            if s.epoch == 0 {
                s.visited_gen.fill(0);
                s.epoch = 1;
            }
            let stamp = s.epoch;
            s.queue.clear();
            s.visited_gen[start.index()] = stamp;
            s.queue.push_back((start, 0));
            while let Some((u, depth)) = s.queue.pop_front() {
                out.push(u);
                if depth < max_hops {
                    for nb in self.graph.neighbors(u) {
                        let idx = nb.index();
                        if s.visited_gen[idx] != stamp {
                            s.visited_gen[idx] = stamp;
                            s.queue.push_back((nb, depth + 1));
                        }
                    }
                }
            }
        });
    }

    /// Strongly connected components (cycle detection / feedback loops) via iterative
    /// Tarjan's algorithm (constant call-stack depth, safe on 5,000+ node chains).
    pub fn strongly_connected_components(&self) -> Vec<Vec<EventNode>> {
        let n = self.graph.node_count();
        if n == 0 {
            return Vec::new();
        }
        let mut index_counter: u32 = 0;
        let mut indices = vec![u32::MAX; n];
        let mut lowlink = vec![0u32; n];
        let mut on_stack = fixedbitset::FixedBitSet::with_capacity(n);
        let mut tarjan_stack: Vec<usize> = Vec::with_capacity(n.min(256));
        let mut sccs: Vec<Vec<EventNode>> = Vec::new();

        // Explicit call stack: (node_index, neighbor_iterator)
        let mut work: Vec<(usize, petgraph::graph::Neighbors<'_, f32>)> = Vec::with_capacity(64);

        for start in 0..n {
            if indices[start] != u32::MAX {
                continue;
            }
            indices[start] = index_counter;
            lowlink[start] = index_counter;
            index_counter += 1;
            tarjan_stack.push(start);
            on_stack.insert(start);
            work.push((start, self.graph.neighbors(NodeIndex::new(start))));

            while let Some((v, iter)) = work.last_mut() {
                let v = *v;
                if let Some(w_node) = iter.next() {
                    let w = w_node.index();
                    if indices[w] == u32::MAX {
                        indices[w] = index_counter;
                        lowlink[w] = index_counter;
                        index_counter += 1;
                        tarjan_stack.push(w);
                        on_stack.insert(w);
                        work.push((w, self.graph.neighbors(w_node)));
                    } else if on_stack.contains(w) && indices[w] < lowlink[v] {
                        lowlink[v] = indices[w];
                    }
                } else {
                    if lowlink[v] == indices[v] {
                        let mut comp = Vec::new();
                        while let Some(w) = tarjan_stack.pop() {
                            on_stack.set(w, false);
                            comp.push(NodeIndex::new(w));
                            if w == v {
                                break;
                            }
                        }
                        sccs.push(comp);
                    }
                    work.pop();
                    if let Some((parent, _)) = work.last() {
                        let p = *parent;
                        if lowlink[v] < lowlink[p] {
                            lowlink[p] = lowlink[v];
                        }
                    }
                }
            }
        }
        sccs
    }
}

// ===========================================================================
// 5. Compressed Binary Snapshots (`bincode 2` varint + `zstd(1)`)
// ===========================================================================
/// Encode any `Serialize` value with `bincode 2` (standard varint) + `zstd`.
pub fn encode_compressed_snapshot<T: Serialize>(value: &T, level: i32) -> Result<Vec<u8>, String> {
    let raw = bincode::serde::encode_to_vec(value, bincode::config::standard())
        .map_err(|e| format!("bincode encode failed: {e}"))?;
    zstd::bulk::compress(&raw, level).map_err(|e| format!("zstd compress failed: {e}"))
}

/// Decode a `zstd`-compressed `bincode 2` (standard varint) snapshot.
pub fn decode_compressed_snapshot<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    let raw = zstd::decode_all(bytes).map_err(|e| format!("zstd decompress failed: {e}"))?;
    let (val, _): (T, usize) = bincode::serde::decode_from_slice(&raw, bincode::config::standard())
        .map_err(|e| format!("bincode decode failed: {e}"))?;
    Ok(val)
}

/// Decode an uncompressed `bincode 2` (standard varint) snapshot (`Perf-23` raw delta path).
pub fn decode_raw_snapshot<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    let (val, _): (T, usize) =
        bincode::serde::decode_from_slice(bytes, bincode::config::standard())
            .map_err(|e| format!("bincode decode failed: {e}"))?;
    Ok(val)
}

/// Zero-alloc steady-state binary serializer & `zstd` compressor (`Perf-23`).
/// Reuses `raw_buf`, `zstd_buf`, and a single `zstd::bulk::Compressor` across ticks.
pub struct ReusableSnapshotCompressor {
    raw_buf: Vec<u8>,
    zstd_buf: Vec<u8>,
    compressor: zstd::bulk::Compressor<'static>,
}

impl ReusableSnapshotCompressor {
    pub fn new(level: i32, initial_capacity: usize) -> Result<Self, String> {
        let cap = initial_capacity.max(1024);
        let compressor = zstd::bulk::Compressor::new(level)
            .map_err(|e| format!("zstd compressor init failed: {e}"))?;
        Ok(Self {
            raw_buf: vec![0u8; cap],
            zstd_buf: vec![0u8; cap],
            compressor,
        })
    }

    fn encode_raw_len<T: Serialize>(&mut self, value: &T) -> Result<usize, String> {
        for _ in 0..8 {
            match bincode::serde::encode_into_slice(
                value,
                &mut self.raw_buf[..],
                bincode::config::standard(),
            ) {
                Ok(n) => return Ok(n),
                Err(bincode::error::EncodeError::UnexpectedEnd) => {
                    let next = (self.raw_buf.len() * 2).max(2048);
                    self.raw_buf.resize(next, 0);
                }
                Err(e) => return Err(format!("bincode encode_into_slice failed: {e}")),
            }
        }
        Err("bincode encode_into_slice exceeded buffer growth limit".to_string())
    }

    /// Encode `value` into reused `raw_buf` with 0 steady-state heap allocations.
    pub fn encode_raw_into<'a, T: Serialize>(&'a mut self, value: &T) -> Result<&'a [u8], String> {
        let n = self.encode_raw_len(value)?;
        Ok(&self.raw_buf[..n])
    }

    /// Encode `value` into reused `raw_buf` and compress into reused `zstd_buf` with 0 steady-state allocs.
    pub fn encode_zstd_into<'a, T: Serialize>(&'a mut self, value: &T) -> Result<&'a [u8], String> {
        let raw_len = self.encode_raw_len(value)?;
        let bound = (raw_len + (raw_len / 8) + 256).max(1024);
        if self.zstd_buf.len() < bound {
            self.zstd_buf.resize(bound, 0);
        }
        let written = self
            .compressor
            .compress_to_buffer(&self.raw_buf[..raw_len], &mut self.zstd_buf[..])
            .map_err(|e| format!("zstd compress_to_buffer failed: {e}"))?;
        Ok(&self.zstd_buf[..written])
    }
}

struct SaveJob {
    path: PathBuf,
    header_prefix: Vec<u8>,
    raw_bincode: Vec<u8>,
    zstd_level: i32,
    precompressed: bool,
}

/// Non-blocking background snapshot writer: main thread submits serialized bytes in <0.1 ms;
/// Supervised worker health state (`Hardening-1` / `PollerHandle` pattern):
/// tracks cooperative stop flag, caught panic count, and last panic message
/// so background worker threads never die silently.
#[derive(Clone, Default)]
pub struct WorkerHealth {
    stop: Arc<AtomicBool>,
    panic_count: Arc<AtomicU64>,
    last_panic: Arc<Mutex<Option<String>>>,
}

impl WorkerHealth {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn is_stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    pub fn panic_count(&self) -> u64 {
        self.panic_count.load(Ordering::Relaxed)
    }

    pub fn last_panic(&self) -> Option<String> {
        self.last_panic.lock().clone()
    }

    /// Execute `f` inside `catch_unwind`, recording any panic into `panic_count` + `last_panic`
    /// without terminating the calling worker thread.
    pub fn run_supervised<F: FnOnce() -> Result<(), String>>(&self, f: F) -> Result<(), String> {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
            Ok(res) => res,
            Err(payload) => {
                let msg = if let Some(s) = payload.downcast_ref::<&str>() {
                    (*s).to_string()
                } else if let Some(s) = payload.downcast_ref::<String>() {
                    s.clone()
                } else {
                    "non-string worker panic".to_string()
                };
                self.panic_count.fetch_add(1, Ordering::Relaxed);
                *self.last_panic.lock() = Some(msg.clone());
                Err(format!("worker panic caught: {msg}"))
            }
        }
    }
}

/// Non-blocking supervised background save worker (`RAM-Index 2` + `Hardening-1`):
/// streams `zstd` directly into `.tmp` -> `sync_all` -> `rename` without intermediate
/// compressed buffers and isolates per-job panics via `WorkerHealth`.
pub struct BackgroundSaver {
    tx: Option<Sender<SaveJob>>,
    handle: Option<JoinHandle<Result<usize, String>>>,
    health: WorkerHealth,
}

impl BackgroundSaver {
    pub fn spawn() -> Self {
        let (tx, rx) = mpsc::channel::<SaveJob>();
        let health = WorkerHealth::new();
        let worker_health = health.clone();
        let handle = thread::Builder::new()
            .name("modforge-bg-saver".to_string())
            .spawn(move || -> Result<usize, String> {
                #[cfg(windows)]
                {
                    // Run background zstd compression and disk fsync below normal priority
                    // so autosaves never starve main sim, render, or audio threads (`Perf-39`).
                    // SAFETY: GetCurrentThread returns a valid pseudo-handle for this thread.
                    unsafe {
                        windows_sys::Win32::System::Threading::SetThreadPriority(
                            windows_sys::Win32::System::Threading::GetCurrentThread(),
                            -1,
                        );
                    }
                }
                let mut completed = 0usize;
                let mut failure = None;
                while let Ok(job) = rx.recv() {
                    if worker_health.is_stopped() {
                        return Err("background save stopped with work pending".into());
                    }
                    let step_res = worker_health.run_supervised(|| {
                        if let Some(parent) = job.path.parent() {
                            fs::create_dir_all(parent)
                                .map_err(|e| format!("bg mkdir failed: {e}"))?;
                        }
                        let tmp = job.path.with_extension(
                            job.path
                                .extension()
                                .map(|e| format!("{}.tmp", e.to_string_lossy()))
                                .unwrap_or_else(|| "tmp".to_string()),
                        );
                        {
                            let mut f = fs::File::create(&tmp)
                                .map_err(|e| format!("bg create {} failed: {e}", tmp.display()))?;
                            if !job.header_prefix.is_empty() {
                                f.write_all(&job.header_prefix).map_err(|e| {
                                    format!("bg write header {} failed: {e}", tmp.display())
                                })?;
                            }
                            if job.precompressed {
                                f.write_all(&job.raw_bincode).map_err(|e| {
                                    format!("bg write precompressed {} failed: {e}", tmp.display())
                                })?;
                                f.sync_all().map_err(|e| {
                                    format!("bg sync {} failed: {e}", tmp.display())
                                })?;
                            } else {
                                let mut enc = zstd::stream::write::Encoder::new(f, job.zstd_level)
                                    .map_err(|e| format!("bg zstd encoder init failed: {e}"))?;
                                enc.write_all(&job.raw_bincode)
                                    .map_err(|e| format!("bg zstd stream write failed: {e}"))?;
                                let f = enc
                                    .finish()
                                    .map_err(|e| format!("bg zstd stream finish failed: {e}"))?;
                                f.sync_all().map_err(|e| {
                                    format!("bg sync {} failed: {e}", tmp.display())
                                })?;
                            }
                        }
                        fs::rename(&tmp, &job.path)
                            .map_err(|e| format!("bg rename {} failed: {e}", job.path.display()))?;
                        Ok(())
                    });
                    match step_res {
                        Ok(()) => completed += 1,
                        Err(e) => {
                            // Finish independent jobs, but never acknowledge a partial batch.
                            failure.get_or_insert_with(|| format!("{}: {e}", job.path.display()));
                        }
                    }
                }
                failure.map_or(Ok(completed), Err)
            })
            .expect("spawn modforge-bg-saver thread");
        Self {
            tx: Some(tx),
            handle: Some(handle),
            health,
        }
    }

    pub fn health(&self) -> WorkerHealth {
        self.health.clone()
    }

    pub fn stop(&self) {
        self.health.stop();
    }

    pub fn panic_count(&self) -> u64 {
        self.health.panic_count()
    }

    pub fn last_panic(&self) -> Option<String> {
        self.health.last_panic()
    }

    /// Submit a pre-serialized payload for non-blocking `zstd` compression & atomic write.
    pub fn submit(
        &self,
        path: PathBuf,
        raw_bincode: Vec<u8>,
        zstd_level: i32,
    ) -> Result<(), String> {
        self.submit_with_header(path, Vec::new(), raw_bincode, zstd_level)
    }

    /// Submit a payload preceded by an uncompressed `header_prefix` (e.g. JSON line-1 header)
    /// for non-blocking `zstd` compression & atomic `.tmp -> sync_all -> rename` write.
    pub fn submit_with_header(
        &self,
        path: PathBuf,
        header_prefix: Vec<u8>,
        raw_bincode: Vec<u8>,
        zstd_level: i32,
    ) -> Result<(), String> {
        let tx = self
            .tx
            .as_ref()
            .ok_or_else(|| "BackgroundSaver already closed".to_string())?;
        tx.send(SaveJob {
            path,
            header_prefix,
            raw_bincode,
            zstd_level,
            precompressed: false,
        })
        .map_err(|e| format!("BackgroundSaver channel closed: {e}"))
    }

    /// Submit an already-compressed `zstd` payload preceded by an uncompressed `header_prefix`
    /// for atomic `.tmp -> sync_all -> rename` disk I/O without re-compressing (`Hardening-1`).
    pub fn submit_precompressed(
        &self,
        path: PathBuf,
        header_prefix: Vec<u8>,
        zstd_bytes: Vec<u8>,
    ) -> Result<(), String> {
        let tx = self
            .tx
            .as_ref()
            .ok_or_else(|| "BackgroundSaver already closed".to_string())?;
        tx.send(SaveJob {
            path,
            header_prefix,
            raw_bincode: zstd_bytes,
            zstd_level: 0,
            precompressed: true,
        })
        .map_err(|e| format!("BackgroundSaver channel closed: {e}"))
    }

    /// Close the channel, wait for all queued saves to finish atomically, and return count written.
    pub fn flush_and_join(mut self) -> Result<usize, String> {
        drop(self.tx.take());
        match self.handle.take() {
            Some(h) => h
                .join()
                .map_err(|_| "BackgroundSaver thread panicked".to_string())?,
            None => Ok(0),
        }
    }
}

// ===========================================================================
// 6. Universal Town GOAP Domain (`Brain-N` multi-step citizen planner catalog)
// ===========================================================================
pub mod town_goap {
    use super::{DefStore, GoapAction};

    /// Data-driven GOAP verb definition loaded from `content/goap_verbs.yaml` (`DataDriven-1`).
    #[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    pub struct GoapVerbDef {
        pub name: String,
        pub id: u16,
        #[serde(default)]
        pub req_set: Vec<String>,
        #[serde(default)]
        pub req_clear: Vec<String>,
        #[serde(default)]
        pub eff_set: Vec<String>,
        #[serde(default)]
        pub eff_clear: Vec<String>,
        pub cost: u32,
    }

    /// Resolve a symbolic world-state flag name into its 64-bit GOAP bitmask.
    pub fn flag_mask(name: &str) -> Option<u64> {
        Some(match name {
            "grid_on" => F_GRID_ON,
            "shop_open" => F_SHOP_OPEN,
            "has_cash" => F_HAS_CASH,
            "has_food" => F_HAS_FOOD,
            "has_scrap" => F_HAS_SCRAP,
            "healthy" => F_HEALTHY,
            "fed" => F_FED,
            "rested" => F_RESTED,
            "heat_clear" => F_HEAT_CLEAR,
            "pleasure" => F_PLEASURE,
            "bounty_done" => F_BOUNTY_DONE,
            "researched" => F_RESEARCHED,
            _ => return None,
        })
    }

    fn flags_to_bits(flags: &[String]) -> Result<u64, String> {
        let mut bits = 0u64;
        for f in flags {
            let b = flag_mask(f).ok_or_else(|| format!("unknown GOAP flag '{f}'"))?;
            bits |= b;
        }
        Ok(bits)
    }

    impl GoapVerbDef {
        pub fn to_action(&self) -> Result<GoapAction, String> {
            Ok(GoapAction {
                id: self.id,
                req_set: flags_to_bits(&self.req_set)?,
                req_clear: flags_to_bits(&self.req_clear)?,
                eff_set: flags_to_bits(&self.eff_set)?,
                eff_clear: flags_to_bits(&self.eff_clear)?,
                cost: self.cost,
            })
        }
    }

    /// O(1) `DefStore`-backed registry of YAML-loaded GOAP verb definitions (`DataDriven-1`).
    #[derive(Clone, Debug, Default)]
    pub struct GoapVerbRegistry {
        store: DefStore<GoapVerbDef>,
    }

    impl GoapVerbRegistry {
        pub fn register(&mut self, def: GoapVerbDef) -> Result<(), String> {
            let name = def.name.clone();
            self.store.insert("goap verb", name, def).map(|_| ())
        }

        pub fn def(&self, name: &str) -> Option<&GoapVerbDef> {
            self.store.get(name)
        }

        pub fn len(&self) -> usize {
            self.store.len()
        }

        pub fn is_empty(&self) -> bool {
            self.store.is_empty()
        }

        pub fn to_actions(&self) -> Result<Vec<GoapAction>, String> {
            self.store.iter().map(GoapVerbDef::to_action).collect()
        }
    }

    // World-state bitmask flags (64-bit)
    pub const F_GRID_ON: u64 = 1 << 0;
    pub const F_SHOP_OPEN: u64 = 1 << 1;
    pub const F_HAS_CASH: u64 = 1 << 2;
    pub const F_HAS_FOOD: u64 = 1 << 3;
    pub const F_HAS_SCRAP: u64 = 1 << 4;
    pub const F_HEALTHY: u64 = 1 << 5;
    pub const F_FED: u64 = 1 << 6;
    pub const F_RESTED: u64 = 1 << 7;
    pub const F_HEAT_CLEAR: u64 = 1 << 8;
    pub const F_PLEASURE: u64 = 1 << 9;
    pub const F_BOUNTY_DONE: u64 = 1 << 10;
    pub const F_RESEARCHED: u64 = 1 << 11;

    // Canonical citizen verb IDs (aligned with Topside's ParityDesire enum)
    pub const ACT_CLINIC_HEAL: u16 = 1;
    pub const ACT_BANK_INVEST: u16 = 2;
    pub const ACT_GO_FISHING: u16 = 3;
    pub const ACT_TEND_FARM: u16 = 4;
    pub const ACT_BAR_JUKEBOX: u16 = 5;
    pub const ACT_SCHOOL_RESEARCH: u16 = 6;
    pub const ACT_CHURCH_REFLECT: u16 = 7;
    pub const ACT_HARDWARE_CRAFT_BUILD: u16 = 8;
    pub const ACT_WASH_HEAT_LAUNDROMAT: u16 = 9;
    pub const ACT_SABOTAGE_UTILITY: u16 = 10;
    pub const ACT_REPAIR_UTILITY: u16 = 11;
    pub const ACT_HUNT_BOUNTY: u16 = 12;
    pub const ACT_PLAZA_CAFE_CHAT: u16 = 13;
    pub const ACT_PLAZA_BENCH_READ: u16 = 14;
    pub const ACT_GARDEN_WATERING: u16 = 15;
    pub const ACT_PLAZA_WAVE_GREETING: u16 = 16;
    pub const ACT_MORNING_MARKET_HAUL: u16 = 17;

    /// Build the canonical multi-step town GOAP action catalog.
    /// Every goal has both an optimal powered/shop path and an off-grid fallback path.
    pub fn default_town_goap_actions() -> Vec<GoapAction> {
        vec![
            // Healing: clinic needs cash + live grid power
            GoapAction {
                id: ACT_CLINIC_HEAL,
                req_set: F_HAS_CASH | F_GRID_ON,
                req_clear: 0,
                eff_set: F_HEALTHY,
                eff_clear: F_HAS_CASH,
                cost: 3,
            },
            // Off-grid self-care / rest at church/sanctuary if clinic is down
            GoapAction {
                id: ACT_CHURCH_REFLECT,
                req_set: 0,
                req_clear: 0,
                eff_set: F_HEALTHY | F_PLEASURE,
                eff_clear: 0,
                cost: 8,
            },
            // Gathering scrap & parts (works even during blackout)
            GoapAction {
                id: ACT_HARDWARE_CRAFT_BUILD,
                req_set: 0,
                req_clear: F_HAS_SCRAP,
                eff_set: F_HAS_SCRAP,
                eff_clear: 0,
                cost: 3,
            },
            // Restoring municipal grid requires scrap
            GoapAction {
                id: ACT_REPAIR_UTILITY,
                req_set: F_HAS_SCRAP,
                req_clear: F_GRID_ON,
                eff_set: F_GRID_ON,
                eff_clear: F_HAS_SCRAP,
                cost: 3,
            },
            // Earning cash + producing food (conserved work loops, work even when shops close)
            GoapAction {
                id: ACT_MORNING_MARKET_HAUL,
                req_set: 0,
                req_clear: 0,
                eff_set: F_HAS_CASH | F_HAS_FOOD,
                eff_clear: 0,
                cost: 4,
            },
            GoapAction {
                id: ACT_TEND_FARM,
                req_set: 0,
                req_clear: 0,
                eff_set: F_HAS_FOOD | F_FED,
                eff_clear: 0,
                cost: 5,
            },
            GoapAction {
                id: ACT_GO_FISHING,
                req_set: 0,
                req_clear: 0,
                eff_set: F_HAS_FOOD | F_FED | F_PLEASURE,
                eff_clear: 0,
                cost: 6,
            },
            // Cafe dining (fast + high pleasure when shop is open and citizen has cash)
            GoapAction {
                id: ACT_PLAZA_CAFE_CHAT,
                req_set: F_HAS_CASH | F_SHOP_OPEN,
                req_clear: 0,
                eff_set: F_FED | F_PLEASURE,
                eff_clear: F_HAS_CASH,
                cost: 2,
            },
            // Free Plaza rest & third-place community verbs
            GoapAction {
                id: ACT_PLAZA_BENCH_READ,
                req_set: 0,
                req_clear: 0,
                eff_set: F_RESTED | F_PLEASURE,
                eff_clear: 0,
                cost: 3,
            },
            GoapAction {
                id: ACT_GARDEN_WATERING,
                req_set: 0,
                req_clear: 0,
                eff_set: F_HAS_CASH | F_PLEASURE,
                eff_clear: 0,
                cost: 4,
            },
            GoapAction {
                id: ACT_PLAZA_WAVE_GREETING,
                req_set: 0,
                req_clear: 0,
                eff_set: F_PLEASURE,
                eff_clear: 0,
                cost: 2,
            },
            // Evening bar + jukebox (needs cash + grid)
            GoapAction {
                id: ACT_BAR_JUKEBOX,
                req_set: F_HAS_CASH | F_GRID_ON,
                req_clear: 0,
                eff_set: F_PLEASURE | F_RESTED,
                eff_clear: F_HAS_CASH,
                cost: 2,
            },
            // Laundromat heat washing (needs cash)
            GoapAction {
                id: ACT_WASH_HEAT_LAUNDROMAT,
                req_set: F_HAS_CASH,
                req_clear: 0,
                eff_set: F_HEAT_CLEAR,
                eff_clear: F_HAS_CASH,
                cost: 3,
            },
            // Bounty hunting (earns cash + clears bounty goal)
            GoapAction {
                id: ACT_HUNT_BOUNTY,
                req_set: F_HEALTHY,
                req_clear: 0,
                eff_set: F_BOUNTY_DONE | F_HAS_CASH,
                eff_clear: 0,
                cost: 4,
            },
            // Research at school (needs grid power)
            GoapAction {
                id: ACT_SCHOOL_RESEARCH,
                req_set: F_GRID_ON,
                req_clear: 0,
                eff_set: F_RESEARCHED,
                eff_clear: 0,
                cost: 3,
            },
            // Banking / investing (requires cash)
            GoapAction {
                id: ACT_BANK_INVEST,
                req_set: F_HAS_CASH | F_SHOP_OPEN,
                req_clear: 0,
                eff_set: F_HAS_CASH | F_PLEASURE,
                eff_clear: 0,
                cost: 3,
            },
            // Sabotage (deliberate chaos actor goal)
            GoapAction {
                id: ACT_SABOTAGE_UTILITY,
                req_set: F_GRID_ON,
                req_clear: 0,
                eff_set: 0,
                eff_clear: F_GRID_ON,
                cost: 5,
            },
        ]
    }
}

// ===========================================================================
// 7. Generic O(1) Content Definition Store (`DefStore<T>`)
// ===========================================================================
/// Generic O(1) content definition registry backing all modforge content catalogs
/// (items, layers, recipes, actors, biomes, damage types, factions, buildings,
/// monuments, realities, episodes).
///
/// Preserves deterministic registration order in a dense `Vec<T>` while serving
/// `get`, `get_mut`, `contains`, `index_of`, and duplicate-checked `insert` in O(1)
/// via `FxHashMap<String, usize>` so 1,000+ item catalogs never fall back to O(N)
/// linear scans or O(N^2) startup registration.
#[derive(Clone, Debug)]
pub struct DefStore<T> {
    defs: Vec<T>,
    by_name: FxHashMap<String, usize>,
}

impl<T> Default for DefStore<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> DefStore<T> {
    pub fn new() -> Self {
        Self {
            defs: Vec::new(),
            by_name: FxHashMap::default(),
        }
    }

    pub fn with_capacity(cap: usize) -> Self {
        let mut by_name = FxHashMap::default();
        by_name.reserve(cap);
        Self {
            defs: Vec::with_capacity(cap),
            by_name,
        }
    }

    /// Insert a named definition, rejecting duplicate names in O(1).
    /// Returns the dense registration index on success.
    pub fn insert(&mut self, kind_label: &str, name: String, def: T) -> Result<usize, String> {
        if self.by_name.contains_key(&name) {
            return Err(format!("duplicate {kind_label} '{}'", name));
        }
        let idx = self.defs.len();
        self.by_name.insert(name, idx);
        self.defs.push(def);
        Ok(idx)
    }

    #[inline]
    pub fn get(&self, name: &str) -> Option<&T> {
        self.by_name.get(name).and_then(|&idx| self.defs.get(idx))
    }

    #[inline]
    pub fn get_mut(&mut self, name: &str) -> Option<&mut T> {
        let idx = *self.by_name.get(name)?;
        self.defs.get_mut(idx)
    }

    #[inline]
    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.by_name.get(name).copied()
    }

    #[inline]
    pub fn by_index(&self, idx: usize) -> Option<&T> {
        self.defs.get(idx)
    }

    #[inline]
    pub fn contains(&self, name: &str) -> bool {
        self.by_name.contains_key(name)
    }

    #[inline]
    pub fn all(&self) -> &[T] {
        &self.defs
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.defs.iter()
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.defs.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }
}

/// Compact 32-bit interned symbol handle (`Perf-5`: eliminates hot-path String clones & hashes).
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub struct SymId(pub u32);

/// O(1) string interner with zero-alloc borrowed `&str` lookup and dense `Vec` resolution (`Perf-5`).
#[derive(Clone, Debug, Default)]
pub struct SymInterner {
    strings: Vec<String>,
    by_str: FxHashMap<String, SymId>,
}

impl SymInterner {
    pub fn with_capacity(cap: usize) -> Self {
        let mut by_str = FxHashMap::default();
        by_str.reserve(cap);
        Self {
            strings: Vec::with_capacity(cap),
            by_str,
        }
    }

    /// Intern `s`, returning its existing `SymId` with 0 heap allocations if already present.
    #[inline]
    pub fn intern(&mut self, s: &str) -> SymId {
        if let Some(&id) = self.by_str.get(s) {
            return id;
        }
        let id = SymId(self.strings.len() as u32);
        let owned = s.to_owned();
        self.strings.push(owned.clone());
        self.by_str.insert(owned, id);
        id
    }

    /// Zero-alloc O(1) lookup by borrowed `&str`.
    #[inline]
    pub fn lookup(&self, s: &str) -> Option<SymId> {
        self.by_str.get(s).copied()
    }

    /// O(1) direct slice resolution from `SymId` to `&str`.
    #[inline]
    pub fn resolve(&self, id: SymId) -> Option<&str> {
        self.strings.get(id.0 as usize).map(String::as_str)
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.strings.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.strings.is_empty()
    }
}

/// Cache-line-friendly flat Compressed Sparse Row graph (`Perf-6`: zero per-node Vec chasing).
#[derive(Clone, Debug, Default)]
pub struct CsrGraph<W = f32> {
    offsets: Vec<u32>,
    targets: Vec<u32>,
    weights: Vec<W>,
}

impl<W: Copy + Default> CsrGraph<W> {
    /// Build a CSR graph in O(V + E) from `(from, to, weight)` edges.
    pub fn from_edges(node_count: usize, edges: &[(u32, u32, W)]) -> Self {
        let mut counts = vec![0u32; node_count];
        for &(from, _, _) in edges {
            if let Some(c) = counts.get_mut(from as usize) {
                *c += 1;
            }
        }
        let mut offsets = Vec::with_capacity(node_count + 1);
        let mut total = 0u32;
        offsets.push(0);
        for c in &counts {
            total += *c;
            offsets.push(total);
        }
        let mut targets = vec![0u32; total as usize];
        let mut weights = vec![W::default(); total as usize];
        let mut cursor = offsets[..node_count].to_vec();
        for &(from, to, w) in edges {
            if let Some(slot) = cursor.get_mut(from as usize) {
                let idx = *slot as usize;
                targets[idx] = to;
                weights[idx] = w;
                *slot += 1;
            }
        }
        Self {
            offsets,
            targets,
            weights,
        }
    }

    #[inline]
    pub fn neighbors(&self, node: u32) -> &[u32] {
        let i = node as usize;
        if i + 1 >= self.offsets.len() {
            return &[];
        }
        let start = self.offsets[i] as usize;
        let end = self.offsets[i + 1] as usize;
        &self.targets[start..end]
    }

    #[inline]
    pub fn neighbor_weights(&self, node: u32) -> &[W] {
        let i = node as usize;
        if i + 1 >= self.offsets.len() {
            return &[];
        }
        let start = self.offsets[i] as usize;
        let end = self.offsets[i + 1] as usize;
        &self.weights[start..end]
    }

    #[inline]
    pub fn node_count(&self) -> usize {
        self.offsets.len().saturating_sub(1)
    }

    #[inline]
    pub fn edge_count(&self) -> usize {
        self.targets.len()
    }
}

/// Dense 64-bit word bitset (`Perf-6`: 64x denser than `Vec<bool>`, cache-friendly scans).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BitSet {
    words: Vec<u64>,
}

impl BitSet {
    pub fn with_len(bits: usize) -> Self {
        let words = bits.div_ceil(64);
        Self {
            words: vec![0u64; words],
        }
    }

    #[inline]
    pub fn set(&mut self, idx: usize) {
        let w = idx >> 6;
        if w >= self.words.len() {
            self.words.resize(w + 1, 0);
        }
        self.words[w] |= 1u64 << (idx & 63);
    }

    #[inline]
    pub fn clear(&mut self, idx: usize) {
        let w = idx >> 6;
        if let Some(word) = self.words.get_mut(w) {
            *word &= !(1u64 << (idx & 63));
        }
    }

    #[inline]
    pub fn contains(&self, idx: usize) -> bool {
        let w = idx >> 6;
        self.words
            .get(w)
            .is_some_and(|&word| (word & (1u64 << (idx & 63))) != 0)
    }

    #[inline]
    pub fn count_ones(&self) -> usize {
        self.words.iter().map(|w| w.count_ones() as usize).sum()
    }

    #[inline]
    pub fn clear_all(&mut self) {
        self.words.fill(0);
    }

    /// Iterate all set bit indices in ascending order using `trailing_zeros` hardware ops.
    pub fn iter_ones(&self) -> impl Iterator<Item = usize> + '_ {
        self.words.iter().enumerate().flat_map(|(w_idx, &word)| {
            let mut rem = word;
            let base = w_idx << 6;
            std::iter::from_fn(move || {
                if rem == 0 {
                    return None;
                }
                let tz = rem.trailing_zeros() as usize;
                rem &= rem - 1;
                Some(base + tz)
            })
        })
    }
}

// ---------------------------------------------------------------------------
// 7. Shared Hub Flow-Field (Perf-41: 1 hub BFS + O(1) per-actor crowd routing)
// ---------------------------------------------------------------------------

const FLOW_DIRS: [[i32; 2]; 8] = [
    [1, 0],
    [-1, 0],
    [0, 1],
    [0, -1],
    [1, 1],
    [1, -1],
    [-1, 1],
    [-1, -1],
];
const FLOW_AT_HUB: u8 = 254;
const FLOW_UNREACHABLE: u8 = 255;

/// Flat 8-direction flow field built by a single BFS from a shared town hub
/// (Plaza, Diner, Storm Shelter, Market) so 150+ NPCs walk toward the hub in
/// O(1) per step instead of running 150 independent A* searches (`Perf-41`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedHubFlowField {
    origin: [i32; 2],
    width: usize,
    height: usize,
    hub: [i32; 2],
    dirs: Vec<u8>,
}

impl SharedHubFlowField {
    /// Build a flow field over `[origin[0]..origin[0]+width, origin[1]..origin[1]+height]`
    /// pointing every reachable cell toward `hub`.
    pub fn build<F>(
        origin: [i32; 2],
        width: usize,
        height: usize,
        hub: [i32; 2],
        is_blocked: F,
    ) -> Self
    where
        F: Fn(i32, i32) -> bool,
    {
        let total = width.saturating_mul(height);
        let dirs = vec![FLOW_UNREACHABLE; total];
        let mut field = Self {
            origin,
            width,
            height,
            hub,
            dirs,
        };
        let Some(hub_idx) = field.cell_to_idx(hub) else {
            return field;
        };
        if is_blocked(hub[0], hub[1]) {
            return field;
        }
        field.dirs[hub_idx] = FLOW_AT_HUB;
        let mut queue = VecDeque::with_capacity(total.min(1024));
        queue.push_back(hub);
        while let Some(cur) = queue.pop_front() {
            for (dir_idx, [dx, dz]) in FLOW_DIRS.iter().enumerate() {
                let nx = cur[0] - dx;
                let nz = cur[1] - dz;
                let Some(nidx) = field.cell_to_idx([nx, nz]) else {
                    continue;
                };
                if field.dirs[nidx] != FLOW_UNREACHABLE || is_blocked(nx, nz) {
                    continue;
                }
                // Prevent diagonal corner cutting through blocked orthogonal walls.
                if *dx != 0 && *dz != 0 && (is_blocked(nx + dx, nz) || is_blocked(nx, nz + dz)) {
                    continue;
                }
                field.dirs[nidx] = dir_idx as u8;
                queue.push_back([nx, nz]);
            }
        }
        field
    }

    #[inline]
    fn cell_to_idx(&self, cell: [i32; 2]) -> Option<usize> {
        let lx = cell[0].checked_sub(self.origin[0])?;
        let lz = cell[1].checked_sub(self.origin[1])?;
        if lx < 0 || lz < 0 || (lx as usize) >= self.width || (lz as usize) >= self.height {
            return None;
        }
        Some((lz as usize) * self.width + (lx as usize))
    }

    pub fn hub(&self) -> [i32; 2] {
        self.hub
    }

    /// O(1) next grid cell along the shortest path toward `hub`.
    #[inline]
    pub fn next_step(&self, cell: [i32; 2]) -> Option<[i32; 2]> {
        let idx = self.cell_to_idx(cell)?;
        let code = self.dirs[idx];
        if code == FLOW_AT_HUB {
            return Some(self.hub);
        }
        let [dx, dz] = *FLOW_DIRS.get(code as usize)?;
        Some([cell[0] + dx, cell[1] + dz])
    }

    /// O(1) normalized 2D steering direction toward `hub` (`[0.0, 0.0]` at hub or unreachable).
    #[inline]
    pub fn dir_vec(&self, cell: [i32; 2]) -> [f32; 2] {
        let Some(idx) = self.cell_to_idx(cell) else {
            return [0.0, 0.0];
        };
        let Some(&[dx, dz]) = FLOW_DIRS.get(self.dirs[idx] as usize) else {
            return [0.0, 0.0];
        };
        let fx = dx as f32;
        let fz = dz as f32;
        let inv = 1.0 / (fx * fx + fz * fz).sqrt();
        [fx * inv, fz * inv]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn def_store_handles_1000_items_o1_and_rejects_duplicates() {
        let mut store: DefStore<(String, u32)> = DefStore::with_capacity(1_000);
        for i in 0..1_000u32 {
            let name = format!("item_{i:04}");
            let idx = store
                .insert("item", name.clone(), (name, i))
                .expect("unique item insert should succeed");
            assert_eq!(idx, i as usize);
        }
        assert_eq!(store.len(), 1_000);
        assert!(!store.is_empty());

        // Duplicate rejection in O(1)
        let dup = store.insert("item", "item_0500".into(), ("item_0500".into(), 999));
        assert!(dup.is_err());

        // O(1) lookup, index_of, by_index, get_mut, and dense slice order preserved
        for i in 0..1_000u32 {
            let key = format!("item_{i:04}");
            assert!(store.contains(&key));
            assert_eq!(store.index_of(&key), Some(i as usize));
            assert_eq!(store.get(&key).map(|v| v.1), Some(i));
            assert_eq!(store.by_index(i as usize).map(|v| v.1), Some(i));
        }
        if let Some(entry) = store.get_mut("item_0999") {
            entry.1 = 42_000;
        }
        assert_eq!(store.get("item_0999").map(|v| v.1), Some(42_000));
        assert_eq!(store.all().len(), 1_000);
        assert_eq!(store.all()[0].0, "item_0000");
        assert_eq!(store.all()[999].1, 42_000);
    }

    #[test]
    fn causal_graph_iterative_scc_handles_5000_deep_chain_without_stack_overflow() {
        let mut g: CausalGraph<u32> = CausalGraph::with_capacity(5_005, 5_005);
        let mut prev = g.add_event(0);
        let first = prev;
        for i in 1..5_000u32 {
            let cur = g.add_event(i);
            g.link(prev, cur, 1.0);
            prev = cur;
        }
        let sccs = g.strongly_connected_components();
        assert_eq!(sccs.len(), 5_000);

        // Closing the 5,000-node chain into a single cycle must produce 1 SCC of size 5,000.
        g.link(prev, first, 1.0);
        let cycle_sccs = g.strongly_connected_components();
        assert_eq!(cycle_sccs.len(), 1);
        assert_eq!(cycle_sccs[0].len(), 5_000);

        let mut out = Vec::with_capacity(16);
        g.descendants_within_hops(first, 4, &mut out);
        assert_eq!(out.len(), 5);
    }

    #[test]
    fn failed_save_is_reported_even_when_the_next_write_succeeds() {
        let dir = std::env::temp_dir().join(format!("modforge_save_error_{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let blocker = dir.join("file");
        std::fs::write(&blocker, b"keep").unwrap();
        let worker = BackgroundSaver::spawn();
        worker.submit(blocker.join("bad.save"), vec![1], 1).unwrap();
        let good = dir.join("good.save");
        worker.submit(good.clone(), vec![2], 1).unwrap();
        assert!(worker.flush_and_join().unwrap_err().contains("bad.save"));
        assert!(good.is_file());
        assert_eq!(std::fs::read(&blocker).unwrap(), b"keep");
        std::fs::remove_file(good).unwrap();
        std::fs::remove_file(blocker).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn worker_health_catches_panic_and_recovers() {
        let health = WorkerHealth::new();
        assert_eq!(health.panic_count(), 0);
        assert!(health.last_panic().is_none());

        let err = health.run_supervised(|| -> Result<(), String> {
            panic!("simulated save worker fault");
        });
        assert!(err.is_err());
        assert_eq!(health.panic_count(), 1);
        assert_eq!(
            health.last_panic().as_deref(),
            Some("simulated save worker fault")
        );

        let ok = health.run_supervised(|| Ok(()));
        assert!(ok.is_ok());
        assert_eq!(health.panic_count(), 1);

        health.stop();
        assert!(health.is_stopped());
    }

    #[test]
    fn sym_interner_csr_graph_and_bitset_perf_primitives() {
        let mut interner = SymInterner::with_capacity(1_000);
        for i in 0..1_000u32 {
            let s = format!("sym_{i:04}");
            let id = interner.intern(&s);
            assert_eq!(id, SymId(i));
            assert_eq!(interner.intern(&s), id);
        }
        assert_eq!(interner.len(), 1_000);
        assert_eq!(interner.lookup("sym_0500"), Some(SymId(500)));
        assert_eq!(interner.resolve(SymId(500)), Some("sym_0500"));
        assert_eq!(interner.lookup("missing"), None);

        let csr = CsrGraph::from_edges(4, &[(0, 1, 1.5f32), (0, 2, 2.5), (2, 3, 4.0)]);
        assert_eq!(csr.node_count(), 4);
        assert_eq!(csr.edge_count(), 3);
        assert_eq!(csr.neighbors(0), &[1, 2]);
        assert_eq!(csr.neighbor_weights(0), &[1.5, 2.5]);
        assert!(csr.neighbors(1).is_empty());
        assert_eq!(csr.neighbors(2), &[3]);

        let mut bits = BitSet::with_len(200);
        bits.set(0);
        bits.set(63);
        bits.set(64);
        bits.set(199);
        assert_eq!(bits.count_ones(), 4);
        assert!(bits.contains(64));
        bits.clear(63);
        assert!(!bits.contains(63));
        let ones: Vec<usize> = bits.iter_ones().collect();
        assert_eq!(ones, vec![0, 64, 199]);
        bits.clear_all();
        assert_eq!(bits.count_ones(), 0);
    }

    #[test]
    fn shared_hub_flow_field_routes_around_wall_in_o1() {
        // 11x11 grid with a vertical wall at x=5, z=0..=8 (gap at z=9,10).
        let field = SharedHubFlowField::build([0, 0], 11, 11, [9, 2], |x, z| x == 5 && z <= 8);
        let mut cur = [1, 2];
        let mut steps = 0usize;
        while cur != field.hub() && steps < 64 {
            let next = field.next_step(cur).expect("reachable cell");
            assert_ne!(next, cur);
            cur = next;
            steps += 1;
        }
        assert_eq!(cur, [9, 2]);
        assert!(steps < 30);
        assert_eq!(field.next_step([5, 4]), None);
        assert_eq!(field.dir_vec([9, 2]), [0.0, 0.0]);
    }

    #[test]
    fn reusable_snapshot_compressor_roundtrips_raw_and_zstd() {
        let mut comp = ReusableSnapshotCompressor::new(1, 2048).expect("init compressor");
        let payload: Vec<(u32, i16, i16)> = (0..256u32)
            .map(|i| (i, (i as i16) * 3, -(i as i16)))
            .collect();
        let raw = comp.encode_raw_into(&payload).expect("raw encode").to_vec();
        let dec_raw: Vec<(u32, i16, i16)> = decode_raw_snapshot(&raw).expect("raw decode");
        assert_eq!(dec_raw, payload);

        let zstd = comp
            .encode_zstd_into(&payload)
            .expect("zstd encode")
            .to_vec();
        let dec_zstd: Vec<(u32, i16, i16)> =
            decode_compressed_snapshot(&zstd).expect("zstd decode");
        assert_eq!(dec_zstd, payload);
        assert!(zstd.len() < raw.len());
    }
}
