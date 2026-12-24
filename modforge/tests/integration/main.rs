#[allow(dead_code)]
mod common;

#[global_allocator]
static GLOBAL: common::CountingAlloc = common::CountingAlloc;

mod advanced_kernels_invariants;
mod cohesive_regression_suite;
mod live_journal;
mod nth_degree_kernels_invariants;
mod nth_degree_parity_invariants;
mod perf_concepts_regression;
mod player_input;
mod property_fuzz_invariants;
mod ram_index_invariants;
mod steam_demo_sim_invariants;
mod waypoint_route;
