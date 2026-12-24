//! Independent Black-Box Steam Demo Simulation Invariants (`steam_demo_sim_invariants.rs`).
//!
//! Tests ONLY `modforge`'s public API (zero edits to `modforge/src/`) to enforce
//! the conserved economy, municipal grid, universal chemistry, causal bus,
//! composable RuleGraph, cross-species biochemistry, and autonomous universe
//! guarantees required for the Free Steam Demo.
//!
//! Run:
//!   cargo test --manifest-path c:\code\modforge\modforge\Cargo.toml --target-dir c:\code\modforge\target_craft --test steam_demo_sim_invariants

use modforge::causal_bus::{CausalBus, WorldImpulse};
use modforge::chemistry::{MatterProps, Reaction, Stimulus};
use modforge::drug_economy::{ChemVector, DrugEconomy, SpeciesBiology, SpeciesReaction};
use modforge::economy::ConservedTownStock;
use modforge::power::MunicipalGrid;
use modforge::rules::{Effect, Rule, RuleGraph, Scope, Trigger};
use modforge::universe::UniverseSim;

#[test]
fn conserved_town_stock_depletes_and_refuses_thin_air_purchases() {
    let mut stock = ConservedTownStock::default();
    let initial = stock.stock_of("gun_locker");
    assert!(initial > 0, "gun_locker must seed conserved starting stock");

    assert!(stock.take_stock("gun_locker", initial));
    assert_eq!(stock.stock_of("gun_locker"), 0);
    assert!(
        !stock.take_stock("gun_locker", 1),
        "empty shop MUST refuse further purchases until restocked"
    );

    stock.add_stock("gun_locker", 3);
    assert_eq!(stock.stock_of("gun_locker"), 3);
    assert!(stock.take_stock("gun_locker", 2));
    assert_eq!(stock.stock_of("gun_locker"), 1);
}

#[test]
fn conserved_world_pools_deplete_and_regenerate_daily() {
    let mut stock = ConservedTownStock::default();
    let initial = stock.pool_of("garden_beds");
    assert!(initial > 0);

    let harvested = stock.harvest_pool("garden_beds", initial + 5);
    assert_eq!(
        harvested, initial,
        "pool cannot yield more than conserved stock"
    );
    assert_eq!(stock.pool_of("garden_beds"), 0);
    assert_eq!(stock.harvest_pool("garden_beds", 1), 0);

    stock.regen_pools_day();
    assert!(
        stock.pool_of("garden_beds") > 0,
        "daily regen must restore depleted natural pools"
    );
}

#[test]
fn conserved_treasury_never_overdraws_below_zero() {
    let mut stock = ConservedTownStock::default();
    let paid = stock.transfer_from_treasury("market", 500);
    assert_eq!(paid, 500);

    let overdraw = stock.transfer_from_treasury("market", 100_000);
    assert!(
        overdraw <= 400,
        "treasury cannot mint cash beyond its balance"
    );
    assert_eq!(
        stock.transfer_from_treasury("market", 10),
        0,
        "depleted treasury must pay 0 until funded"
    );

    stock.deposit_treasury("market", 250);
    assert_eq!(stock.transfer_from_treasury("market", 100), 100);
}

#[test]
fn municipal_grid_substation_trip_kills_all_12_loads_and_requires_scrap_repair() {
    let mut grid = MunicipalGrid::default();
    let devices = [
        "bakery_oven",
        "cafe_machine",
        "fountain_pump",
        "gas_pump",
        "laundromat",
        "pizza_oven",
        "plaza_radio",
        "plaza_string_lights",
        "smelter_foundry",
        "streetlamps",
        "water_pump",
        "window_glow",
    ];

    assert!(grid.grid_powered());
    for dev in devices {
        assert!(grid.is_device_powered(dev), "{dev} should start powered");
    }

    grid.trip_breaker();
    assert!(!grid.grid_powered());
    for dev in devices {
        assert!(
            !grid.is_device_powered(dev),
            "{dev} MUST lose power when substation breaker trips"
        );
    }

    assert!(
        !grid.repair_with_parts(0),
        "repairing substation with 0 scrap parts must fail"
    );
    assert!(!grid.grid_powered());

    assert!(grid.repair_with_parts(2));
    assert!(grid.grid_powered());
    for dev in devices {
        assert!(
            grid.is_device_powered(dev),
            "{dev} should recover after repair"
        );
    }
}

#[test]
fn municipal_grid_brownout_sheds_excess_load_cleanly() {
    let mut grid = MunicipalGrid::default();
    assert!(grid.total_draw_kw() > 100.0);
    grid.substation_output_kw = 30.0;

    let powered_count = grid
        .loads
        .keys()
        .filter(|dev| grid.is_device_powered(dev))
        .count();
    assert!(powered_count > 0 && powered_count < grid.loads.len());
}

#[test]
fn matter_props_universal_chemistry_fire_water_arc_and_oxygen() {
    let mut fuel = MatterProps::fuel();
    let r_heat = fuel.apply(Stimulus::Heat(250.0), false);
    assert!(fuel.burning);
    assert!(r_heat.iter().any(|r| matches!(r, Reaction::Ignited)));

    let mut r_ext = fuel.apply(Stimulus::Water(1.0), false);
    r_ext.extend(fuel.apply(Stimulus::Cold(250.0), false));
    assert!(!fuel.burning);
    assert!(r_ext.iter().any(|r| matches!(r, Reaction::Extinguished)));

    let mut elec = MatterProps::electronics();
    let r_arc = elec.apply(Stimulus::Electricity(40.0), false);
    assert!(r_arc.iter().any(|r| matches!(r, Reaction::ArcSurge { .. })));
    assert!(r_arc.iter().any(|r| matches!(r, Reaction::SignalBlinded)));
    assert_eq!(elec.signal_emission, 0.0);
}

#[test]
fn causal_bus_queues_drains_and_bounds_history_at_256() {
    let mut bus = CausalBus::default();
    for i in 0..300u32 {
        bus.emit(WorldImpulse::PowerOutage {
            district: format!("district_{i}"),
        });
    }
    let drained = bus.drain_for_day(1);
    assert_eq!(drained.len(), 300);
    assert!(bus.pending.is_empty());
    assert!(
        bus.history.len() <= 256,
        "CausalBus history must stay bounded <= 256 for lean saves (got {})",
        bus.history.len()
    );
}

#[test]
fn rule_graph_chains_triggers_without_infinite_loops() {
    let graph = RuleGraph {
        rules: vec![
            Rule {
                trigger: Trigger::OnDamaged,
                scope: Scope::CurrentRoom,
                effect: Effect::ApplyStimulus(Stimulus::Electricity(50.0)),
            },
            Rule {
                trigger: Trigger::OnArcSurge,
                scope: Scope::PowerGrid,
                effect: Effect::ApplyStimulus(Stimulus::Jammer(1.0)),
            },
            Rule {
                trigger: Trigger::OnSignalBlinded,
                scope: Scope::SelfEntity,
                effect: Effect::ApplyStimulus(Stimulus::Electricity(50.0)),
            },
        ],
    };
    let fired = graph.fire(Trigger::OnDamaged, 4);
    assert!(fired.len() >= 3);
    assert!(
        fired.len() <= 10,
        "depth guard must prevent infinite recursion"
    );
}

#[test]
fn cross_species_biochemistry_coffee_stimulant_for_humans_and_toxin_for_aliens() {
    let coffee = ChemVector {
        alkaloids: 0.85,
        lipids: 0.1,
        ..ChemVector::default()
    };
    let human = SpeciesBiology {
        species: "human".into(),
        lipid_need: 0.1,
        alkaloid_affinity: 0.8,
        hormone_affinity: 0.2,
        sulfur_affinity: -0.2,
    };
    let alien = SpeciesBiology {
        species: "vakkex".into(),
        lipid_need: 0.8,
        alkaloid_affinity: -0.9,
        hormone_affinity: 0.1,
        sulfur_affinity: 0.3,
    };
    assert_eq!(
        DrugEconomy::derive_logical_effect(&human, &coffee).reaction,
        SpeciesReaction::Stimulant
    );
    assert_eq!(
        DrugEconomy::derive_logical_effect(&alien, &coffee).reaction,
        SpeciesReaction::LethalToxin
    );
}

#[test]
fn autonomous_universe_runs_7_days_without_player_input() {
    let mut sim = UniverseSim::default();
    for day in 1..=7u64 {
        let _report = sim.step_day(777 + day, 1, 0, false);
    }
    assert!(sim.municipal_grid.total_draw_kw() > 0.0);
}
