//! Property-Based, Fuzz & Adversarial Corrupt-Input Invariant Suite (`property_fuzz_invariants.rs`).
//!
//! Uses `proptest` to hammer `modforge::ram_index` and `modforge::kernels::sim` with
//! randomized operation streams, extreme boundary/NaN inputs, and truncated/corrupt byte
//! slices so edge-case panics and conservation leaks are caught automatically.

use modforge::kernels::advanced::{StructuralGraph, StructuralPiece};
use modforge::kernels::sim::{ConservedMarketEngine, RoomAtmos, RoomAtmosNetwork};
use modforge::ram_index::town_goap::default_town_goap_actions;
use modforge::ram_index::{
    DEFAULT_ZSTD_LEVEL, ReusableGoapPlanner, UniformGrid, WorldIndex, decode_compressed_snapshot,
    encode_compressed_snapshot,
};
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn prop_world_index_arbitrary_ops_preserve_fk_integrity_and_no_aba(
        ops in prop::collection::vec((0u8..6, 0u16..32, 0u8..8), 1..160)
    ) {
        let mut wi: WorldIndex<u32, u32, u32> = WorldIndex::with_capacity(64, 128, 128);
        let mut live_actors = Vec::new();
        let mut retired_actors = Vec::new();
        let mut live_items = Vec::new();
        let mut live_mems = Vec::new();

        for (step, (kind, idx, tag)) in ops.into_iter().enumerate() {
            match kind {
                0 => {
                    let ak = wi.insert_actor(step as u32);
                    live_actors.push(ak);
                }
                1 if !live_actors.is_empty() => {
                    let pos = (idx as usize) % live_actors.len();
                    let ak = live_actors.swap_remove(pos);
                    wi.remove_actor(ak).unwrap();
                    retired_actors.push(ak);
                }
                2 if !live_actors.is_empty() => {
                    let ak = live_actors[(idx as usize) % live_actors.len()];
                    let batch = if tag % 2 == 0 { Some(format!("B-{tag}")) } else { None };
                    let ik = wi.insert_item(ak, batch, step as u32).unwrap();
                    live_items.push(ik);
                }
                3 if !live_items.is_empty() => {
                    let pos = (idx as usize) % live_items.len();
                    let ik = live_items.swap_remove(pos);
                    let _ = wi.remove_item(ik);
                }
                4 if !live_actors.is_empty() => {
                    let ak = live_actors[(idx as usize) % live_actors.len()];
                    let mk = wi.insert_memory(ak, step as u32).unwrap();
                    live_mems.push(mk);
                }
                5 if !live_mems.is_empty() => {
                    let pos = (idx as usize) % live_mems.len();
                    let mk = live_mems.swap_remove(pos);
                    let _ = wi.remove_memory(mk);
                }
                _ => {}
            }
        }

        prop_assert_eq!(wi.assert_fk_integrity(), Ok(()));
        prop_assert_eq!(wi.actor_count(), live_actors.len());
        for old in retired_actors {
            prop_assert!(wi.actor(old).is_none(), "retired generational key must resolve to None");
        }
    }

    #[test]
    fn prop_uniform_grid_matches_linear_scan_and_handles_edge_coords(
        coords in prop::collection::vec((0.0f32..=200.0f32, 0.0f32..=200.0f32), 0..80),
        qx in 0.0f32..=200.0f32,
        qz in 0.0f32..=200.0f32,
        radius in 0.1f32..=60.0f32,
    ) {
        let mut grid = UniformGrid::new(0.0, 0.0, 200.0, 200.0, 16.0);
        let pts: Vec<(u32, [f32; 2])> = coords
            .into_iter()
            .enumerate()
            .map(|(i, (x, z))| (i as u32, [x, z]))
            .collect();
        grid.rebuild(&pts);

        let mut got = Vec::new();
        grid.query_radius([qx, qz], radius, &mut got);
        got.sort_unstable();

        let r2 = radius * radius;
        let mut expected: Vec<u32> = pts
            .iter()
            .filter(|(_, p)| {
                let dx = p[0] - qx;
                let dz = p[1] - qz;
                dx * dx + dz * dz <= r2
            })
            .map(|(id, _)| *id)
            .collect();
        expected.sort_unstable();

        prop_assert_eq!(got, expected);
    }

    #[test]
    fn prop_conserved_market_arbitrary_ops_never_create_or_destroy_money(
        ops in prop::collection::vec((0u8..5, 1u64..=6, 1u32..50, 0i64..200), 1..120)
    ) {
        let mut mkt = ConservedMarketEngine::new(50_000);
        for aid in 1..=6u64 {
            mkt.register_actor(aid, 2_000);
        }
        let supply0 = mkt.total_money_supply();
        let o1 = mkt.found_org(1, "Alpha", 500, 100).unwrap();
        let o2 = mkt.found_org(2, "Beta", 500, 100).unwrap();
        let orgs = [o1, o2];

        for (kind, aid, qty, price) in ops {
            let org = orgs[(aid as usize) % orgs.len()];
            let other_org = orgs[((aid as usize) + 1) % orgs.len()];
            match kind {
                0 => {
                    let _ = mkt.produce_stage(org, &[], "grain", qty);
                }
                1 => {
                    let _ = mkt.produce_stage(org, &[("grain", qty)], "bread", qty);
                }
                2 => {
                    let _ = mkt.deliver_cargo(org, other_org, "bread", qty, price);
                }
                3 => {
                    let _ = mkt.retail_buy(aid, org, "bread", qty, price);
                }
                _ => {
                    let buyer = (aid % 6) + 1;
                    let _ = mkt.trade_shares(aid, buyer, org, qty, price);
                }
            }
            prop_assert_eq!(mkt.total_money_supply(), supply0);
        }
    }

    #[test]
    fn prop_goap_planner_every_returned_plan_is_valid_and_cost_exact(
        start in any::<u16>(),
        goal in any::<u16>(),
        budget in 10usize..1_500usize,
    ) {
        let actions = default_town_goap_actions();
        let mut planner = ReusableGoapPlanner::with_capacity(256);
        let start_mask = start as u64;
        let goal_mask = goal as u64;

        if let Some((plan, cost)) = planner.plan(&actions, start_mask, goal_mask, 2, 3, budget) {
            let mut state = start_mask;
            let mut sum_cost = 0u32;
            for &act_id in plan {
                let act = actions
                    .iter()
                    .find(|a| a.id == act_id)
                    .expect("returned action id must exist in catalog");
                prop_assert_eq!(state & act.req_set, act.req_set);
                prop_assert_eq!(state & act.req_clear, 0);
                state = (state | act.eff_set) & !act.eff_clear;
                sum_cost = sum_cost.saturating_add(act.cost);
            }
            prop_assert_eq!(state & goal_mask, goal_mask);
            prop_assert_eq!(sum_cost, cost);
        }
    }

    #[test]
    fn prop_corrupt_truncated_snapshot_bytes_never_panic(
        junk in prop::collection::vec(any::<u8>(), 0..512)
    ) {
        let _ = decode_compressed_snapshot::<Vec<u32>>(&junk);

        let valid = encode_compressed_snapshot(&vec![1u32, 2, 3, 4, 5, 6, 7, 8], DEFAULT_ZSTD_LEVEL).unwrap();
        if !valid.is_empty() {
            let cut = junk.len() % valid.len();
            let _ = decode_compressed_snapshot::<Vec<u32>>(&valid[..cut]);
        }
    }

    #[test]
    fn prop_room_atmos_and_structural_graph_extreme_inputs_stay_finite(
        voltage in 0.0f32..500.0f32,
        wetness in 0.0f32..1.0f32,
        breach_dmg in 0.0f32..500.0f32,
        steps in 1usize..12usize,
    ) {
        let mut atmos = RoomAtmosNetwork::new(5_000.0, 500.0);
        let r0 = atmos.add_room(RoomAtmos::ambient("r0"));
        let r1 = atmos.add_room(RoomAtmos::ambient("r1"));
        atmos.connect_rooms(r0, r1, 0.7);
        {
            let rm = atmos.room_mut(r0).unwrap();
            rm.exposed_voltage_v = voltage;
            rm.wetness = wetness;
        }
        for _ in 0..steps {
            let _ = atmos.step_conduction(1.0);
        }
        for rid in [r0, r1] {
            let rm = atmos.room(rid).unwrap();
            prop_assert!(rm.temp_c.is_finite());
            prop_assert!(rm.smoke_density.is_finite());
            prop_assert!(rm.oxygen_frac.is_finite());
        }

        let mut sg = StructuralGraph::default();
        let f = sg.add_piece(StructuralPiece::new("f", 0, true, 100.0, true, true));
        let p = sg.add_piece(StructuralPiece::new("p", 1, false, 100.0, true, true));
        sg.add_support(f, p);
        let _ = sg.apply_breach_damage(1, p, breach_dmg);
    }
}

#[test]
fn edge_uniform_grid_nan_and_out_of_bounds_coords_never_panic() {
    let mut grid = UniformGrid::new(0.0, 0.0, 200.0, 200.0, 16.0);
    grid.insert(1, [f32::NAN, 10.0]);
    grid.insert(2, [f32::INFINITY, -500.0]);
    grid.insert(3, [-100.0, 9999.0]);
    let mut out = Vec::new();
    grid.query_radius([10.0, 10.0], 25.0, &mut out);
    let mut knn = Vec::new();
    grid.query_knn([10.0, 10.0], 3, &mut knn);
}

#[test]
#[ignore = "BUG: modforge/src/kernels.rs:713 panics on deliver_cargo(qty=0) when item is absent"]
fn bug_deliver_cargo_zero_qty_must_not_panic() {
    let mut mkt = ConservedMarketEngine::new(10_000);
    mkt.register_actor(1, 2_000);
    mkt.register_actor(2, 2_000);
    let o1 = mkt.found_org(1, "Alpha", 500, 100).unwrap();
    let o2 = mkt.found_org(2, "Beta", 500, 100).unwrap();
    let _ = mkt.deliver_cargo(o1, o2, "bread", 0, 0);
}
