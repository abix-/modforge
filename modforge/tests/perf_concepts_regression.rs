//! Runtime & Algorithmic Conceptual Performance Regression Suite (`perf_concepts_regression.rs`).
//!
//! Protects against the *concept* of runtime performance regressions across `modforge`:
//! - Zero-allocation hot spatial queries & incremental updates (`UniformGrid`)
//! - Sub-quadratic spatial scaling (constant-density O(1) vs O(N^2) regression)
//! - Zero-allocation GOAP planning + bounded adversarial expansion cap (`ReusableGoapPlanner`)
//! - O(1) generational foreign keys, zero tombstone/orphan leaks, zero-alloc reads (`WorldIndex`)
//! - Non-blocking off-thread autosave enqueue & >=5x zstd compression ratio (`BackgroundSaver`)
//! - Bounded graph propagation & cycle safety (`RoomAtmosNetwork`, `StructuralGraph`, `CausalGraph`)
//! - Sustained multi-tick conservation & absence of quadratic drift
//!
//! Run with `--test-threads=1` so the global `CountingAlloc` atomic counter is isolated:
//!   cargo test --manifest-path c:\code\modforge\modforge\Cargo.toml --target-dir c:\code\modforge\target_craft --test perf_concepts_regression -- --test-threads=1 --nocapture

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use modforge::kernels::advanced::*;
use modforge::kernels::sim::*;
use modforge::ram_index::town_goap::*;
use modforge::ram_index::{
    BackgroundSaver, CausalGraph, DEFAULT_ZSTD_LEVEL, ReusableGoapPlanner, UniformGrid, WorldIndex,
    ZSTD_MAGIC, decode_compressed_snapshot,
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

// ===========================================================================
// Concept 1: Zero-Allocation Hot Spatial Queries & Incremental Updates
// ===========================================================================

#[test]
fn concept_zero_alloc_spatial_queries_and_incremental_updates() {
    let mut grid = UniformGrid::new(0.0, 0.0, 200.0, 200.0, 16.0);
    let mut pts: Vec<(u32, [f32; 2])> = (0..500u32)
        .map(|i| {
            let x = ((i * 37) % 190) as f32 + 2.0;
            let z = ((i * 53) % 190) as f32 + 2.0;
            (i, [x, z])
        })
        .collect();

    // Warm up grid cell Vec capacities and reusable scratch output buffers.
    grid.rebuild(&pts);
    let mut out_rad: Vec<u32> = Vec::with_capacity(512);
    let mut out_knn: Vec<(u32, f32)> = Vec::with_capacity(16);
    grid.query_radius([100.0, 100.0], 24.0, &mut out_rad);
    grid.query_knn([100.0, 100.0], 5, &mut out_knn);

    let before = ALLOC_COUNT.load(Ordering::Relaxed);
    let mut checksum = 0usize;

    for q in 0..200u32 {
        let cx = ((q * 23) % 180) as f32 + 10.0;
        let cz = ((q * 41) % 180) as f32 + 10.0;
        grid.query_radius([cx, cz], 20.0, &mut out_rad);
        checksum += out_rad.len();
        grid.query_knn([cx, cz], 5, &mut out_knn);
        checksum += out_knn.len();
    }

    // Intra-cell micro-movements must mutate in place with zero heap allocations.
    for p in &mut pts {
        let old = p.1;
        let cell_base_x = (old[0] / 16.0).floor() * 16.0;
        let cell_base_z = (old[1] / 16.0).floor() * 16.0;
        let new = [
            (old[0] + 0.25).min(cell_base_x + 15.5),
            (old[1] + 0.25).min(cell_base_z + 15.5),
        ];
        grid.move_point(p.0, old, new);
        p.1 = new;
    }

    // Rebuilding with identical cell distribution reuses cleared cell Vec capacities.
    for _ in 0..5 {
        grid.rebuild(&pts);
    }

    let allocs = ALLOC_COUNT.load(Ordering::Relaxed) - before;
    black_box(checksum);
    assert_eq!(
        allocs, 0,
        "Concept 1 REGRESSION: hot UniformGrid queries/intra-cell moves/rebuilds allocated {allocs} times"
    );
}

// ===========================================================================
// Concept 2: Sub-Quadratic Spatial Scaling (Not O(N^2))
// ===========================================================================

#[test]
fn concept_subquadratic_spatial_scaling_not_on2() {
    fn build_points(n: u32, span: f32) -> Vec<(u32, [f32; 2])> {
        let s = span as u32;
        (0..n)
            .map(|i| {
                let x = ((i.wrapping_mul(73) ^ i.wrapping_mul(19)) % s) as f32 + 0.5;
                let z = ((i.wrapping_mul(131) ^ i.wrapping_mul(29)) % s) as f32 + 0.5;
                (i, [x.min(span - 0.5), z.min(span - 0.5)])
            })
            .collect()
    }

    // Constant density: 200 actors in 200x200 vs 2,000 actors in 632x632 (10x area, 10x actors).
    let pts_small = build_points(200, 200.0);
    let pts_large = build_points(2_000, 632.0);

    let mut grid_small = UniformGrid::new(0.0, 0.0, 200.0, 200.0, 16.0);
    let mut grid_large = UniformGrid::new(0.0, 0.0, 632.0, 632.0, 16.0);
    grid_small.rebuild(&pts_small);
    grid_large.rebuild(&pts_large);

    let mut out = Vec::with_capacity(256);

    // Verify exact agreement against linear ground truth on sample queries.
    for &(qx, qz) in &[(50.0, 50.0), (120.0, 140.0)] {
        grid_large.query_radius([qx, qz], 24.0, &mut out);
        let lin = pts_large
            .iter()
            .filter(|(_, p)| (p[0] - qx).powi(2) + (p[1] - qz).powi(2) <= 24.0 * 24.0)
            .count();
        assert_eq!(out.len(), lin, "UniformGrid radius mismatch vs linear scan");
    }

    let t0 = Instant::now();
    let mut hits_small = 0usize;
    for q in 0..500u32 {
        let cx = ((q * 29) % 180) as f32 + 10.0;
        let cz = ((q * 47) % 180) as f32 + 10.0;
        grid_small.query_radius([cx, cz], 24.0, &mut out);
        hits_small += out.len();
    }
    let small_us = t0.elapsed().as_micros();

    let t1 = Instant::now();
    let mut hits_large = 0usize;
    for q in 0..500u32 {
        let cx = ((q * 97) % 600) as f32 + 16.0;
        let cz = ((q * 113) % 600) as f32 + 16.0;
        grid_large.query_radius([cx, cz], 24.0, &mut out);
        hits_large += out.len();
    }
    let large_us = t1.elapsed().as_micros();
    black_box((hits_small, hits_large));

    // At constant density, UniformGrid query time is O(1) per query regardless of 10x total N.
    // An O(N) linear scan would scale ~10x; +2000us floor avoids Windows timer jitter flakes.
    assert!(
        (large_us + 2_000) < (small_us + 2_000) * 5,
        "Concept 2 REGRESSION: 10x constant-density spatial queries scaled super-linearly: small={small_us}us, large={large_us}us"
    );
}

// ===========================================================================
// Concept 3: Zero-Allocation GOAP & Bounded Expansion Cap
// ===========================================================================

#[test]
fn concept_zero_alloc_goap_and_bounded_expansion_cap() {
    let actions = default_town_goap_actions();
    let mut planner = ReusableGoapPlanner::with_capacity(512);

    let scenarios = [
        (0u64, F_SHOP_OPEN),
        (F_SHOP_OPEN, F_GRID_ON | F_HEALTHY),
        (F_GRID_ON, F_FED | F_RESTED),
        (F_GRID_ON | F_SHOP_OPEN, F_RESEARCHED),
    ];

    // Warm up internal heap and visited FxHashMap across all scenario shapes.
    for &(start, goal) in &scenarios {
        let _ = planner.plan(&actions, start, goal, 2, 3, 4_000);
    }

    let before = ALLOC_COUNT.load(Ordering::Relaxed);
    let mut total_cost = 0u64;
    for i in 0..100 {
        let (start, goal) = scenarios[i % scenarios.len()];
        if let Some((plan, cost)) = planner.plan(&actions, start, goal, 2, 3, 4_000) {
            total_cost += cost as u64 + plan.len() as u64;
        }
    }
    let allocs = ALLOC_COUNT.load(Ordering::Relaxed) - before;
    black_box(total_cost);
    assert_eq!(
        allocs, 0,
        "Concept 3 REGRESSION: ReusableGoapPlanner allocated {allocs} times after warmup"
    );

    // Adversarial cap test: unreachable goal bit must halt within max_expansions quickly.
    let t0 = Instant::now();
    let unreachable = planner.plan(&actions, 0, 1u64 << 63, 2, 3, 250);
    let elapsed_ms = t0.elapsed().as_millis();
    assert!(unreachable.is_none(), "unreachable bit must return None");
    assert!(
        elapsed_ms < 25,
        "Concept 3 REGRESSION: capped unreachable GOAP search took {elapsed_ms}ms (limit 25ms)"
    );
}

// ===========================================================================
// Concept 4: O(1) Generational FK, Zero Tombstone/Orphan Leak & 0-Alloc Reads
// ===========================================================================

#[test]
fn concept_o1_generational_fk_zero_leak_and_zero_alloc_reads() {
    let mut wi: WorldIndex<u32, u32, u32> = WorldIndex::with_capacity(1_000, 5_000, 10_000);
    let mut live_actors = Vec::new();
    let mut retired_actors = Vec::new();

    for wave in 0..5u32 {
        let mut wave_actors = Vec::with_capacity(200);
        for i in 0..200u32 {
            let ak = wi.insert_actor(wave * 1_000 + i);
            wave_actors.push(ak);
            for j in 0..5u32 {
                wi.insert_item(ak, Some(format!("B-{}", (i + j) % 20)), j)
                    .unwrap();
            }
            for m in 0..10u32 {
                wi.insert_memory(ak, m).unwrap();
            }
        }
        // Delete half of this wave's actors and verify cascade cleanup.
        for (idx, ak) in wave_actors.into_iter().enumerate() {
            if idx % 2 == 0 {
                wi.remove_actor(ak).unwrap();
                retired_actors.push(ak);
            } else {
                live_actors.push(ak);
            }
        }
    }

    // 5 waves * 100 surviving actors = 500 actors, 2,500 items, 5,000 memories (zero orphan leak).
    assert_eq!(wi.actor_count(), 500);
    assert_eq!(wi.item_count(), 2_500);
    assert_eq!(wi.memory_count(), 5_000);
    assert_eq!(wi.assert_fk_integrity(), Ok(()));

    // Every retired generational key must return None (zero ABA stale-FK bug).
    for &old_key in &retired_actors {
        assert!(wi.actor(old_key).is_none());
    }

    // Hot reads across live actors + reverse indexes must perform 0 heap allocations.
    let before = ALLOC_COUNT.load(Ordering::Relaxed);
    let mut acc = 0usize;
    for i in 0..5_000usize {
        let ak = live_actors[i % live_actors.len()];
        acc += *wi.actor(ak).unwrap() as usize;
        acc += wi.items_of(ak).len();
        acc += wi.memories_of(ak).len();
    }
    let allocs = ALLOC_COUNT.load(Ordering::Relaxed) - before;
    black_box(acc);
    assert_eq!(
        allocs, 0,
        "Concept 4 REGRESSION: WorldIndex hot reads allocated {allocs} times"
    );
}

// ===========================================================================
// Concept 5: Non-Blocking Off-Thread Autosave & Compression Ratio Budget
// ===========================================================================

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct SnapEntity {
    id: u32,
    zone: u16,
    hp: u16,
    mood: i16,
    flags: u64,
    tags: [u32; 8],
}

#[test]
fn concept_off_thread_autosave_nonblocking_and_compression_ratio() {
    let payload: Vec<SnapEntity> = (0..100_000u32)
        .map(|i| SnapEntity {
            id: i,
            zone: (i % 12) as u16,
            hp: 100,
            mood: 25,
            flags: 0b1010_0101,
            tags: [1, 2, 3, 4, (i % 16), 6, 7, 8],
        })
        .collect();

    let raw = bincode::serde::encode_to_vec(&payload, bincode::config::standard()).unwrap();
    assert!(raw.len() > 1_000_000, "expected multi-MB raw snapshot");

    let dir = std::env::temp_dir().join(format!("modforge_perf_concept_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("autosave_perf.save");
    let header = b"// topside save {\"tick\":12345}\n".to_vec();

    let saver = BackgroundSaver::spawn();
    let t_submit = Instant::now();
    saver
        .submit_with_header(path.clone(), header.clone(), raw.clone(), DEFAULT_ZSTD_LEVEL)
        .unwrap();
    let submit_ms = t_submit.elapsed().as_millis();

    assert!(
        submit_ms < 50,
        "Concept 5 REGRESSION: BackgroundSaver::submit_with_header blocked caller for {submit_ms}ms"
    );
    assert_eq!(saver.flush_and_join().unwrap(), 1);

    let disk = std::fs::read(&path).unwrap();
    assert!(disk.starts_with(&header));
    let body = &disk[header.len()..];
    assert!(body.starts_with(&ZSTD_MAGIC));
    assert!(
        body.len() * 5 < raw.len(),
        "Concept 5 REGRESSION: zstd compression ratio < 5x (raw={}, compressed={})",
        raw.len(),
        body.len()
    );

    let decoded: Vec<SnapEntity> = decode_compressed_snapshot(body).unwrap();
    assert_eq!(decoded.len(), payload.len());
    assert_eq!(decoded[0], payload[0]);
    assert_eq!(decoded[99_999], payload[99_999]);

    let _ = std::fs::remove_dir_all(&dir);
}

// ===========================================================================
// Concept 6: Bounded Graph Propagation & Cycle Safety
// ===========================================================================

#[test]
fn concept_bounded_graph_propagation_and_cycle_safety() {
    // 1. 12x12 cyclic RoomAtmosNetwork grid stepped 30 times without blowup.
    let mut atmos = RoomAtmosNetwork::new(50_000.0, 5_000.0);
    let mut rooms = Vec::with_capacity(144);
    for i in 0..144 {
        rooms.push(atmos.add_room(RoomAtmos::ambient(format!("r_{i}"))));
    }
    for y in 0..12 {
        for x in 0..12 {
            let idx = y * 12 + x;
            if x + 1 < 12 {
                atmos.connect_rooms(rooms[idx], rooms[idx + 1], 0.5);
            }
            if y + 1 < 12 {
                atmos.connect_rooms(rooms[idx], rooms[idx + 12], 0.5);
            }
        }
    }
    atmos.room_mut(rooms[0]).unwrap().exposed_voltage_v = 240.0;
    atmos.room_mut(rooms[0]).unwrap().wetness = 0.7;

    let t_atmos = Instant::now();
    for _ in 0..30 {
        let _ = atmos.step_conduction(1.0);
    }
    assert!(
        t_atmos.elapsed().as_millis() < 500,
        "RoomAtmosNetwork 144-room cyclic diffusion exceeded budget"
    );
    assert!(atmos.room(rooms[1]).unwrap().smoke_density.is_finite());

    // 2. 144-piece redundant StructuralGraph lattice breach terminates cleanly.
    let mut sg = StructuralGraph::default();
    let mut pieces = Vec::with_capacity(144);
    for floor in 0..12u8 {
        for col in 0..12usize {
            let grounded = floor == 0;
            let p = sg.add_piece(StructuralPiece::new(
                format!("p_{floor}_{col}"),
                floor,
                grounded,
                100.0,
                true,
                true,
            ));
            pieces.push(p);
        }
    }
    for floor in 0..11usize {
        for col in 0..12usize {
            let below = pieces[floor * 12 + col];
            let above = pieces[(floor + 1) * 12 + col];
            sg.add_support(below, above);
        }
    }
    let collapsed = sg.apply_breach_damage(1, pieces[0], 200.0);
    assert_eq!(collapsed.len(), 12, "breaching ground column must collapse its 12-story stack");

    // 3. 5,000-node CausalGraph (500 chains of depth 10 + explicit 11-node feedback cycle)
    // terminates cleanly in bounded-hop BFS and Tarjan SCC without blowup.
    let mut cg: CausalGraph<u32> = CausalGraph::with_capacity(5_000, 10_000);
    let nodes: Vec<_> = (0..5_000u32).map(|i| cg.add_event(i)).collect();
    for i in 0..4_999usize {
        if (i + 1) % 10 != 0 {
            cg.link(nodes[i], nodes[i + 1], 1.0);
        }
    }
    // Bridge a 11-node cycle on nodes 0..=10 (0->1->...->9->10->0) and another on 100..=105.
    cg.link(nodes[9], nodes[10], 1.0);
    cg.link(nodes[10], nodes[0], 1.0);
    cg.link(nodes[105], nodes[100], 1.0);

    let mut out = Vec::with_capacity(32);
    cg.descendants_within_hops(nodes[0], 6, &mut out);
    assert_eq!(out.len(), 7, "6-hop BFS on chain must visit exactly 7 nodes");

    let sccs = cg.strongly_connected_components();
    let has_cycle = sccs.iter().any(|c| c.len() == 11);
    assert!(has_cycle, "Tarjan SCC must detect injected 11-node feedback cycle");
}

// ===========================================================================
// Concept 7: Sustained Multi-Tick Conservation & No Quadratic Drift
// ===========================================================================

#[test]
fn concept_sustained_soak_conservation_and_no_quadratic_drift() {
    let mut mkt = ConservedMarketEngine::new(100_000);
    for id in 1..=20u64 {
        mkt.register_actor(id, 5_000);
    }
    let supply0 = mkt.total_money_supply();
    let mill = mkt.found_org(1, "Mill", 1_000, 100).unwrap();
    let shop = mkt.found_org(2, "Shop", 1_000, 100).unwrap();

    let mut law = EpistemicLawEngine::default();
    let mut soc = EpistemicSocialEngine::default();

    let mut run_batch = |start_tick: u64, count: u64| -> u128 {
        let t0 = Instant::now();
        for t in start_tick..(start_tick + count) {
            mkt.produce_stage(mill, &[], "grain", 2).unwrap();
            mkt.produce_stage(mill, &[("grain", 2)], "flour", 2).unwrap();
            mkt.deliver_cargo(mill, shop, "flour", 2, 5).unwrap();
            mkt.produce_stage(shop, &[("flour", 2)], "bread", 2).unwrap();
            let buyer = (t % 18) + 3;
            mkt.retail_buy(buyer, shop, "bread", 1, 12).unwrap();

            let dvr = law
                .record_dvr("plaza", buyer, "loiter", t as u32, true, false)
                .unwrap();
            if t % 5 == 0 {
                law.wipe_dvr(buyer, dvr);
            }
            soc.publish_story(1, buyer, 0.01, true);
        }
        t0.elapsed().as_micros()
    };

    let early_us = run_batch(0, 100);
    let _mid_us = run_batch(100, 200);
    let late_us = run_batch(300, 100);

    assert_eq!(
        mkt.total_money_supply(),
        supply0,
        "Concept 7 REGRESSION: money conservation drifted after 400-tick soak"
    );
    assert!(
        (late_us + 2_000) < (early_us + 2_000) * 6,
        "Concept 7 REGRESSION: late 100 ticks degraded quadratically vs early 100 ticks: early={early_us}us, late={late_us}us"
    );
}
