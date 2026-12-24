//! Independent Black-Box N-th Degree & 100% NPC Parity Invariants (`nth_degree_parity_invariants.rs`).
//!
//! Enforces Law B (`docs/nth-degree-parity-spec.md`): every conserved physical,
//! economic, power, chemistry, forensics, and causal system in `modforge` treats
//! players and NPCs identically through the exact same public APIs.
//!
//! Run:
//!   cargo test --manifest-path c:\code\modforge\modforge\Cargo.toml --target-dir c:\code\modforge\target_craft --test nth_degree_parity_invariants

use modforge::causal_bus::{CausalBus, WorldImpulse};
use modforge::chemistry::{MatterProps, Reaction, Stimulus};
use modforge::drug_economy::{ChemVector, DrugEconomy, SpeciesBiology, SpeciesReaction};
use modforge::economy::ConservedTownStock;
use modforge::forensics::{ForensicsLab, TraceKind};
use modforge::power::MunicipalGrid;
use modforge::universe::UniverseSim;

#[test]
fn npc_and_player_share_identical_conserved_stock_and_treasury_rules() {
    let mut stock = ConservedTownStock::default();
    let start = stock.stock_of("bakery_bread");
    assert!(start >= 4);

    // Player buys 2, NPC buys remaining stock. Both deplete the exact same conserved shelf.
    assert!(stock.take_stock("bakery_bread", 2));
    assert!(stock.take_stock("bakery_bread", start - 2));
    assert_eq!(stock.stock_of("bakery_bread"), 0);
    assert!(!stock.take_stock("bakery_bread", 1));

    // NPC baker restocks the exact same shelf; player can buy again.
    stock.add_stock("bakery_bread", 2);
    assert!(stock.take_stock("bakery_bread", 1));
    assert_eq!(stock.stock_of("bakery_bread"), 1);

    // Treasury conservation applies identically regardless of who withdraws.
    let paid_npc = stock.transfer_from_treasury("tavern", 400);
    let paid_player = stock.transfer_from_treasury("tavern", 400);
    assert_eq!(paid_npc, 400);
    assert_eq!(
        paid_player, 200,
        "treasury must cap at remaining 200 without minting cash"
    );
}

#[test]
fn npc_substation_sabotage_and_npc_scrap_repair_affect_same_municipal_grid() {
    let mut grid = MunicipalGrid::default();
    assert!(grid.is_device_powered("bakery_oven"));
    assert!(grid.is_device_powered("streetlamps"));

    // Any actor (player or NPC saboteur) tripping the breaker shuts down the whole town grid.
    grid.trip_breaker();
    assert!(!grid.grid_powered());
    assert!(!grid.is_device_powered("bakery_oven"));
    assert!(!grid.is_device_powered("plaza_radio"));
    assert!(!grid.is_device_powered("streetlamps"));

    // An NPC technician with 0 scrap cannot magically restore the grid; with real scrap, they can.
    assert!(!grid.repair_with_parts(0));
    assert!(grid.repair_with_parts(1));
    assert!(grid.is_device_powered("bakery_oven"));
    assert!(grid.is_device_powered("plaza_radio"));
}

#[test]
fn npc_and_player_face_identical_matter_props_and_cross_species_chemistry() {
    // Physical fire/arc rules depend strictly on MatterProps, never actor privilege.
    let mut player_gear = MatterProps::electronics();
    let mut npc_gear = MatterProps::electronics();
    let r_p = player_gear.apply(Stimulus::Electricity(45.0), false);
    let r_n = npc_gear.apply(Stimulus::Electricity(45.0), false);
    assert_eq!(r_p, r_n);
    assert!(r_p.iter().any(|r| matches!(r, Reaction::SignalBlinded)));

    // Cross-species biochemistry depends strictly on SpeciesBiology x ChemVector.
    let compound = ChemVector {
        alkaloids: 0.9,
        lipids: 0.1,
        ..ChemVector::default()
    };
    let human_npc = SpeciesBiology {
        species: "human".into(),
        lipid_need: 0.1,
        alkaloid_affinity: 0.8,
        hormone_affinity: 0.2,
        sulfur_affinity: -0.2,
    };
    let alien_npc = SpeciesBiology {
        species: "vakkex".into(),
        lipid_need: 0.85,
        alkaloid_affinity: -0.9,
        hormone_affinity: 0.1,
        sulfur_affinity: 0.3,
    };
    assert_eq!(
        DrugEconomy::derive_logical_effect(&human_npc, &compound).reaction,
        SpeciesReaction::Stimulant
    );
    assert_eq!(
        DrugEconomy::derive_logical_effect(&alien_npc, &compound).reaction,
        SpeciesReaction::LethalToxin
    );
}

#[test]
fn npc_forensics_and_causal_bus_treat_every_actor_symmetrically() {
    let mut lab = ForensicsLab::default();
    let _p_scene = lab.record_scene(
        "town",
        "player_1",
        vec![TraceKind::Toolmarks, TraceKind::ChemResidue],
    );
    let _n_scene = lab.record_scene(
        "town",
        "npc_thief_19",
        vec![TraceKind::Toolmarks, TraceKind::ChemResidue],
    );

    let mut solved = Vec::new();
    for _ in 0..4 {
        solved.extend(lab.step_day(1.0));
    }
    assert!(solved.iter().any(|(_, s)| s == "player_1"));
    assert!(solved.iter().any(|(_, s)| s == "npc_thief_19"));

    let mut bus = CausalBus::default();
    bus.emit(WorldImpulse::WithdrawalCrime {
        actor: "npc_thief_19".into(),
        district: "plaza".into(),
        substance: "espresso_concentrate".into(),
    });
    let drained = bus.drain_for_day(2);
    assert_eq!(drained.len(), 1);
}

#[test]
fn npc_organizations_and_economy_run_autonomously_over_14_days_without_player() {
    let mut sim = UniverseSim::default();
    for day in 1..=14u64 {
        let _report = sim.step_day(1337 + day, 2, if day >= 8 { 1 } else { 0 }, day == 8);
    }
    assert!(sim.municipal_grid.total_draw_kw() > 0.0);
    assert!(sim.causal.history.len() <= 256);
}
