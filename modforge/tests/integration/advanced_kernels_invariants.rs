//! Invariant tests for `modforge::advanced_kernels`
//! (`Transit-N`, `Arch-N`, `Audio-N`, `Culture-N`, `Craft-N 4`, `Meta-N`).

use modforge::kernels::advanced::*;

#[test]
fn transit_n_conserves_fuel_stalls_on_blackout_and_allows_convoy_raid_and_chop() {
    let mut tr = TransitEngine::default();
    let tram = tr.spawn_vehicle(VehicleMode::GridTram, None);
    let car = tr.spawn_vehicle(VehicleMode::Car, Some(10));

    assert!(tr.board_vehicle(10, car));
    tr.load_cargo(10, car, "olive_oil", 12).unwrap();
    assert!(tr.drive_distance(tram, 2.0, true).is_ok());
    assert!(tr.drive_distance(tram, 2.0, false).is_err());
    assert!(tr.vehicles[&tram].stalled);

    let seized = tr.intercept_convoy(99, car).unwrap();
    assert_eq!(seized.get("olive_oil").copied(), Some(12));
    assert_eq!(tr.vehicles[&car].cargo_used(), 0);

    let scrap = tr.chop_vehicle(99, car).unwrap();
    assert_eq!(scrap, 24);
    assert!(tr.vehicles[&car].scrapped);
}

#[test]
fn arch_n_breaching_load_bearing_pillar_cascades_collapse_and_breaks_conduit() {
    let mut sg = StructuralGraph::default();
    let found = sg.add_piece(StructuralPiece::new(
        "foundation",
        0,
        true,
        300.0,
        true,
        true,
    ));
    let pillar = sg.add_piece(StructuralPiece::new(
        "pillar_1f",
        1,
        false,
        150.0,
        true,
        true,
    ));
    let floor2 = sg.add_piece(StructuralPiece::new(
        "floor_2f", 2, false, 150.0, true, true,
    ));
    sg.add_support(found, pillar);
    sg.add_support(pillar, floor2);

    assert!(sg.has_utility_path(found, floor2, true));

    let collapsed = sg.apply_breach_damage(7, pillar, 200.0);
    assert!(collapsed.contains(&pillar));
    assert!(collapsed.contains(&floor2));
    assert!(!sg.has_utility_path(found, floor2, true));

    assert!(sg.repair_piece(7, pillar, 3));
    assert!(sg.piece(pillar).unwrap().intact);
}

#[test]
fn audio_n_occludes_walls_identically_for_player_and_npc_and_selects_radio_mood() {
    let open = compute_occluded_sound(SurfaceMaterial::Glass, 85.0, 10.0, 0, 0, 35.0);
    let occluded = compute_occluded_sound(SurfaceMaterial::Glass, 85.0, 10.0, 1, 2, 35.0);
    assert!(open.audible);
    assert!(!occluded.audible);
    assert!(open.attenuated_db > occluded.attenuated_db + 40.0);

    assert_eq!(
        select_radio_mood(10, 0.0, 0.0, false),
        RadioMood::QuietMorning
    );
    assert_eq!(
        select_radio_mood(18, 0.7, 0.1, false),
        RadioMood::StormWarning
    );
    assert_eq!(
        select_radio_mood(18, 0.1, 0.8, false),
        RadioMood::HighTension
    );
    assert_eq!(
        select_radio_mood(18, 0.0, 0.0, true),
        RadioMood::BlackoutStatic
    );
}

#[test]
fn culture_n_spreads_slang_epistemically_and_hashes_deterministically() {
    let mut c = CultureEngine::default();
    let idx = c.coin_slang(5, "sun-tax", "overpriced plaza espresso", "plaza");
    assert!(!c.spread_slang(99, 100, idx));
    assert!(c.spread_slang(5, 12, idx));
    let h1 = c.deterministic_state_hash();
    let h2 = c.deterministic_state_hash();
    assert_eq!(h1, h2);

    let fest = c.trigger_festival("Olive Harvest", &[5, 12, 18]);
    assert_eq!(fest.participants, 3);
    assert!(c.actor_community[&12] > 0.6);
}

#[test]
fn craft_n_4_patents_org_mass_production_royalties_and_piracy_forensics() {
    let mut pf = PatentAndFactoryEngine::default();
    let bp = pf.register_blueprint(1, "Insulated Arc Wrench", 3, 0.92);
    assert!(pf.file_patent(1, bp, 15));
    pf.org_scrap_stock.insert(10, 20);
    pf.org_scrap_stock.insert(20, 20);

    let legit = pf.produce_factory_batch(10, bp, 4, true).unwrap();
    assert_eq!(legit.len(), 4);
    assert_eq!(pf.patents[&bp].total_royalties_earned, 60);
    assert!(pf.audit_piracy_forensics(&legit[0]).is_none());

    let pirated = pf.produce_factory_batch(20, bp, 2, false).unwrap();
    assert_eq!(pf.audit_piracy_forensics(&pirated[0]), Some(1));
}

#[test]
fn meta_n_rival_bunker_succession_extinction_and_wall_breach_deterrence() {
    let mut meta = MetaSymmetryEngine::default();
    meta.register_faction(1, FactionKind::PlayerHuman, vec![1, 2]);
    meta.register_faction(2, FactionKind::RivalHumanBunker, vec![20, 21]);
    meta.register_faction(3, FactionKind::AlienBroadcast, vec![900]);

    // Rival bunker independently breaches the perimeter wall -> escalates alien deterrence
    assert!(meta.breach_perimeter_wall(2));
    assert!(meta.factions[&2].perimeter_wall_breached);
    assert_eq!(meta.factions[&3].alien_deterrence_level, 1);

    // Permadeath succession -> extinction at 0 living members
    assert_eq!(meta.record_death_and_succeed(2, 20), Some(21));
    assert!(!meta.factions[&2].extinct);
    assert_eq!(meta.record_death_and_succeed(2, 21), None);
    assert!(meta.factions[&2].extinct);

    meta.evolve_scarred_lineage(1, "arc_burn_storm_1");
    assert_eq!(meta.actor_scars[&1].len(), 1);
}
