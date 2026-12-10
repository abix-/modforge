//! Invariant & performance tests for `modforge::ram_index` (`RAM-Index 1`).
//!
//! Run in release mode to verify hot-path budgets and 0-alloc GOAP planning:
//! `cargo test --manifest-path c:\code\modforge\modforge\Cargo.toml --target-dir c:\code\modforge\target_craft --test ram_index_invariants --release`

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use modforge::ram_index::{
    BackgroundSaver, CausalGraph, DEFAULT_ZSTD_LEVEL, GoapAction, ReusableGoapPlanner,
    UniformGrid, WorldIndex, ZSTD_MAGIC, decode_compressed_snapshot, encode_compressed_snapshot,
};
use serde::{Deserialize, Serialize};

struct CountingAlloc;

static ALLOC_COUNT: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        // SAFETY: delegates directly to std::alloc::System with identical layout invariants.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: delegates directly to std::alloc::System with identical pointer/layout invariants.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        // SAFETY: delegates directly to std::alloc::System with identical pointer/layout invariants.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

#[test]
fn generational_fks_and_reverse_indexes_survive_churn_with_zero_dangling_ids() {
    let mut world: WorldIndex<String, u32, String> = WorldIndex::with_capacity(64, 256, 256);

    let mut actors = Vec::new();
    for i in 0..50 {
        actors.push(world.insert_actor(format!("npc_{i}")));
    }

    let mut items = Vec::new();
    for i in 0..200 {
        let owner = actors[i % actors.len()];
        let batch = Some(format!("BATCH-{:02}", i % 10));
        let k = world
            .insert_item(owner, batch, i as u32)
            .expect("live actor accepts item");
        items.push(k);
    }

    for i in 0..300 {
        let actor = actors[i % actors.len()];
        world
            .insert_memory(actor, format!("saw_event_{i}"))
            .expect("live actor accepts memory");
    }

    assert_eq!(world.assert_fk_integrity(), Ok(()));

    // Transfer 50 items to different owners
    for (idx, &item) in items.iter().take(50).enumerate() {
        let new_owner = actors[(idx + 7) % actors.len()];
        assert!(world.transfer_item(item, new_owner));
    }
    assert_eq!(world.assert_fk_integrity(), Ok(()));

    // Remove 15 actors (must cascade items + memories and invalidate stale ActorKeys)
    let mut removed_actors = Vec::new();
    for i in (0..50).step_by(3) {
        let k = actors[i];
        assert!(world.remove_actor(k).is_some());
        removed_actors.push(k);
    }

    // Re-insert 15 new actors to trigger slot reuse & generation bump
    for i in 0..15 {
        let _ = world.insert_actor(format!("new_npc_{i}"));
    }

    // Every stale ActorKey must be rejected by lookup, insert_item, transfer_item, insert_memory
    for stale in removed_actors {
        assert!(world.actor(stale).is_none());
        assert!(world.items_of(stale).is_empty());
        assert!(world.memories_of(stale).is_empty());
        assert!(world.insert_item(stale, None, 999).is_none());
        assert!(world.insert_memory(stale, "ghost".to_string()).is_none());
    }

    assert_eq!(world.assert_fk_integrity(), Ok(()));
}

#[test]
fn five_hundred_thousand_memory_goap_lookup_is_sub_millisecond() {
    const ACTORS: usize = 10_200;
    const MEMORIES: usize = 500_000;

    let mut world: WorldIndex<u32, u8, u32> = WorldIndex::with_capacity(ACTORS, 0, MEMORIES);
    let mut actor_keys = Vec::with_capacity(ACTORS);
    for i in 0..ACTORS {
        actor_keys.push(world.insert_actor(i as u32));
    }
    for m in 0..MEMORIES {
        let ak = actor_keys[(m * 37) % ACTORS];
        world.insert_memory(ak, m as u32).unwrap();
    }

    let targets: Vec<_> = (0..100).map(|i| actor_keys[(i * 97) % ACTORS]).collect();

    // Warmup
    let mut warm_hits = 0usize;
    for &ak in &targets {
        warm_hits += world.memories_of(ak).len();
    }
    assert!(warm_hits > 4_000);

    let t0 = Instant::now();
    let mut hits = 0usize;
    for &ak in &targets {
        for &mk in world.memories_of(ak) {
            if let Some(&val) = world.memory(mk)
                && (val & 7) == 0
            {
                hits += 1;
            }
        }
    }
    black_box(hits);
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert!(hits > 500, "expected >500 matching memories, got {hits}");

    // Strict release-mode budget check (<0.5 ms for 100-NPC GOAP memory scan over 500k memories)
    if !cfg!(debug_assertions) {
        assert!(
            elapsed_ms < 0.5,
            "100-NPC GOAP memory lookup over 500k memories took {elapsed_ms:.4} ms (budget <0.5 ms)"
        );
    }
    assert_eq!(world.assert_fk_integrity(), Ok(()));
}

#[test]
fn uniform_grid_matches_linear_scan_before_and_after_moving_actors() {
    let mut grid = UniformGrid::new(-200.0, -200.0, 200.0, 200.0, 16.0);
    let mut pts: Vec<(u32, [f32; 2])> = Vec::with_capacity(500);
    let mut seed = 0x1234_5678_9abc_def0u64;
    let mut next_f32 = || -> f32 {
        seed ^= seed >> 12;
        seed ^= seed << 25;
        seed ^= seed >> 27;
        let x = seed.wrapping_mul(0x2545_F491_4F6C_DD1D);
        let u = ((x >> 40) as f32) / ((1u64 << 24) as f32);
        -195.0 + u * 390.0
    };

    for i in 0..500u32 {
        pts.push((i, [next_f32(), next_f32()]));
    }
    grid.rebuild(&pts);

    let check_queries = |grid: &UniformGrid, pts: &[(u32, [f32; 2])]| {
        let mut grid_rad = Vec::new();
        let mut grid_knn = Vec::new();
        let radius = 25.0f32;
        let r2 = radius * radius;

        for &(_, center) in pts.iter().take(40) {
            grid.query_radius(center, radius, &mut grid_rad);
            grid_rad.sort_unstable();

            let mut lin_rad: Vec<u32> = pts
                .iter()
                .filter_map(|&(id, p)| {
                    let dx = p[0] - center[0];
                    let dz = p[1] - center[1];
                    (dx * dx + dz * dz <= r2).then_some(id)
                })
                .collect();
            lin_rad.sort_unstable();
            assert_eq!(grid_rad, lin_rad, "radius query mismatch at {center:?}");

            grid.query_knn(center, 5, &mut grid_knn);
            let mut lin_knn: Vec<(u32, f32)> = pts
                .iter()
                .map(|&(id, p)| {
                    let dx = p[0] - center[0];
                    let dz = p[1] - center[1];
                    (id, dx * dx + dz * dz)
                })
                .collect();
            lin_knn.sort_by(|a, b| a.1.total_cmp(&b.1));
            lin_knn.truncate(5);
            assert_eq!(grid_knn.len(), 5);
            for i in 0..5 {
                assert!(
                    (grid_knn[i].1 - lin_knn[i].1).abs() < 1e-4,
                    "kNN dist mismatch at rank {i}: {:?} vs {:?}",
                    grid_knn[i],
                    lin_knn[i]
                );
            }
        }
    };

    check_queries(&grid, &pts);

    // Move all 500 actors across cell boundaries
    for i in 0..pts.len() {
        let (id, old) = pts[i];
        let new = [
            (old[0] + 19.5).clamp(-199.0, 199.0),
            (old[1] - 17.25).clamp(-199.0, 199.0),
        ];
        grid.move_point(id, old, new);
        pts[i].1 = new;
    }

    check_queries(&grid, &pts);
}

#[test]
fn reusable_goap_planner_is_optimal_and_zero_alloc_after_warmup() {
    const B_AT_HOME: u64 = 1 << 0;
    const B_AT_WILD: u64 = 1 << 1;
    const B_AT_MARKET: u64 = 1 << 2;
    const B_SHOP_OPEN: u64 = 1 << 3;
    const B_GRID_ON: u64 = 1 << 4;
    const B_WOOD: u64 = 1 << 5;
    const B_RAW_FOOD: u64 = 1 << 6;
    const B_MEAL: u64 = 1 << 7;
    const B_FED: u64 = 1 << 8;
    const B_CASH: u64 = 1 << 9;
    const LOC: u64 = B_AT_HOME | B_AT_WILD | B_AT_MARKET;

    let actions = vec![
        GoapAction { id: 1, req_set: 0, req_clear: B_AT_HOME, eff_set: B_AT_HOME, eff_clear: LOC & !B_AT_HOME, cost: 2 },
        GoapAction { id: 2, req_set: 0, req_clear: B_AT_WILD, eff_set: B_AT_WILD, eff_clear: LOC & !B_AT_WILD, cost: 3 },
        GoapAction { id: 3, req_set: 0, req_clear: B_AT_MARKET, eff_set: B_AT_MARKET, eff_clear: LOC & !B_AT_MARKET, cost: 2 },
        GoapAction { id: 4, req_set: B_AT_MARKET | B_CASH | B_SHOP_OPEN, req_clear: 0, eff_set: B_MEAL, eff_clear: B_CASH, cost: 3 },
        GoapAction { id: 5, req_set: B_AT_WILD, req_clear: 0, eff_set: B_WOOD, eff_clear: 0, cost: 3 },
        GoapAction { id: 6, req_set: B_AT_WILD, req_clear: 0, eff_set: B_RAW_FOOD, eff_clear: 0, cost: 4 },
        GoapAction { id: 7, req_set: B_AT_HOME | B_RAW_FOOD | B_GRID_ON, req_clear: 0, eff_set: B_MEAL, eff_clear: B_RAW_FOOD, cost: 2 },
        GoapAction { id: 8, req_set: B_AT_HOME | B_RAW_FOOD | B_WOOD, req_clear: 0, eff_set: B_MEAL, eff_clear: B_RAW_FOOD | B_WOOD, cost: 4 },
        GoapAction { id: 9, req_set: B_MEAL, req_clear: 0, eff_set: B_FED, eff_clear: B_MEAL, cost: 1 },
    ];

    let mut planner = ReusableGoapPlanner::with_capacity(256);

    // Scenario A (shop open + has cash): go market (2) -> buy meal (3) -> eat (1) = cost 6
    let (plan_a, cost_a) = planner
        .plan(&actions, B_AT_HOME | B_CASH | B_SHOP_OPEN, B_FED, 1, 1, 2_000)
        .expect("should find market plan");
    assert_eq!(cost_a, 6);
    assert_eq!(plan_a, &[3, 4, 9]);

    // Scenario B (shop closed, grid down, broke): fallback -> wild (3) -> wood (3) + food (4) -> home (2) -> wood-cook (4) -> eat (1) = cost 17
    let (plan_b, cost_b) = planner
        .plan(&actions, B_AT_HOME, B_FED, 1, 1, 2_000)
        .expect("should find off-grid fallback plan");
    assert_eq!(cost_b, 17);
    assert_eq!(plan_b.len(), 6);

    // Zero-allocation invariant: run 100 consecutive plans after warmup with 0 heap allocs!
    let before = ALLOC_COUNT.load(Ordering::Relaxed);
    let mut cost_sum = 0u64;
    for i in 0..100 {
        let start = if i % 2 == 0 {
            B_AT_HOME | B_CASH | B_SHOP_OPEN
        } else {
            B_AT_HOME
        };
        let (_, cost) = planner.plan(&actions, start, B_FED, 1, 1, 2_000).unwrap();
        cost_sum += cost as u64;
    }
    let after = ALLOC_COUNT.load(Ordering::Relaxed);
    black_box(cost_sum);
    assert_eq!(
        after - before,
        0,
        "ReusableGoapPlanner must perform 0 heap allocations after warmup, got {}",
        after - before
    );
}

#[test]
fn causal_graph_traverses_six_hops_and_detects_cycles() {
    let mut cg: CausalGraph<u32> = CausalGraph::with_capacity(16, 16);
    let nodes: Vec<_> = (0..10).map(|i| cg.add_event(i)).collect();
    // 7-hop chain: 0 -> 1 -> 2 -> 3 -> 4 -> 5 -> 6 -> 7
    for i in 0..7 {
        cg.link(nodes[i], nodes[i + 1], 1.0);
    }
    // 3-node cycle: 7 -> 8 -> 9 -> 7
    cg.link(nodes[7], nodes[8], 1.0);
    cg.link(nodes[8], nodes[9], 1.0);
    cg.link(nodes[9], nodes[7], 1.0);

    let mut out = Vec::new();
    cg.descendants_within_hops(nodes[0], 6, &mut out);
    // Nodes 0..=6 = 7 nodes; node 7 is at hop 7 so excluded
    assert_eq!(out.len(), 7);
    assert!(!out.contains(&nodes[7]));

    let sccs = cg.strongly_connected_components();
    assert!(
        sccs.iter().any(|c| c.len() == 3),
        "must detect 3-node feedback cycle via tarjan_scc"
    );
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct MiniSnap {
    tick: u64,
    values: Vec<u32>,
}

#[test]
fn bincode2_zstd_snapshot_and_background_saver_roundtrip_atomically() {
    let snap = MiniSnap {
        tick: 123_456,
        values: (0..10_000).map(|i| i % 64).collect(),
    };
    let compressed = encode_compressed_snapshot(&snap, DEFAULT_ZSTD_LEVEL).unwrap();
    assert!(compressed.starts_with(&ZSTD_MAGIC));
    let decoded: MiniSnap = decode_compressed_snapshot(&compressed).unwrap();
    assert_eq!(decoded, snap);

    let dir = std::env::temp_dir().join(format!("modforge_ram_index_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("autosave.bin.zst");

    let raw = bincode::serde::encode_to_vec(&snap, bincode::config::standard()).unwrap();
    let saver = BackgroundSaver::spawn();
    let t0 = Instant::now();
    saver.submit(path.clone(), raw, DEFAULT_ZSTD_LEVEL).unwrap();
    let submit_ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert!(submit_ms < 5.0, "background submit stalled {submit_ms:.3} ms");

    let count = saver.flush_and_join().unwrap();
    assert_eq!(count, 1);
    assert!(path.exists());
    assert!(!path.with_extension("zst.tmp").exists());

    let disk_bytes = std::fs::read(&path).unwrap();
    let from_disk: MiniSnap = decode_compressed_snapshot(&disk_bytes).unwrap();
    assert_eq!(from_disk, snap);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn town_goap_domain_plans_multi_step_blackout_recovery_with_zero_allocs() {
    use modforge::ram_index::town_goap::*;

    let actions = default_town_goap_actions();
    let mut planner = ReusableGoapPlanner::with_capacity(512);

    // Injured, broke, blackout, no scrap, wants F_GRID_ON | F_HEALTHY:
    // Must chain: gather scrap -> repair utility -> earn cash -> clinic heal (or sanctuary).
    let start = F_SHOP_OPEN;
    let goal = F_GRID_ON | F_HEALTHY;
    let (plan, cost) = planner
        .plan(&actions, start, goal, 2, 3, 4_000)
        .expect("TownGoapDomain must synthesize multi-step blackout recovery plan");
    assert!(plan.len() >= 3, "expected multi-step plan (>=3 steps), got {plan:?}");
    assert!(plan.contains(&ACT_HARDWARE_CRAFT_BUILD));
    assert!(plan.contains(&ACT_REPAIR_UTILITY));
    assert!(cost > 0);

    // Zero heap allocations across 50 consecutive TownGoapDomain plans after warmup
    let before = ALLOC_COUNT.load(Ordering::Relaxed);
    let mut sum = 0u64;
    for i in 0..50 {
        let g = if i % 2 == 0 {
            F_GRID_ON | F_HEALTHY
        } else {
            F_FED | F_PLEASURE
        };
        let (_, c) = planner.plan(&actions, start, g, 2, 3, 4_000).unwrap();
        sum += c as u64;
    }
    let after = ALLOC_COUNT.load(Ordering::Relaxed);
    black_box(sum);
    assert_eq!(
        after - before,
        0,
        "TownGoapDomain must allocate 0 times after warmup, got {}",
        after - before
    );
}
