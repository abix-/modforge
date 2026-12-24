//! Invariant tests for `modforge::sim_kernels` (`Phys-N`, `Econ-N`, `Law-N`, `Social-N`, `Bio-N`).

use modforge::kernels::sim::*;

#[test]
fn phys_n_conduction_wet_arc_o2_burn_and_actor_extinguish_are_physical() {
    let mut net = RoomAtmosNetwork::new(2_000.0, 200.0);
    let kiln = net.add_room(RoomAtmos::ambient("kiln_room"));
    let hall = net.add_room(RoomAtmos::ambient("hallway"));
    net.connect_rooms(kiln, hall, 0.8);

    {
        let r = net.room_mut(kiln).unwrap();
        r.exposed_voltage_v = 240.0;
        r.wetness = 0.6;
    }
    let evs = net.step_conduction(1.0);
    assert!(
        evs.iter()
            .any(|e| e.kind == PhysEventKind::WetElectricalArc)
    );
    assert!(evs.iter().any(|e| e.kind == PhysEventKind::BreakerTripped));
    assert!(net.room(kiln).unwrap().burning);
    assert!(!net.room(kiln).unwrap().breaker_closed);

    for _ in 0..4 {
        net.step_conduction(1.0);
    }
    assert!(net.room(hall).unwrap().temp_c > 25.0);
    assert!(net.room(hall).unwrap().smoke_density > 0.01);

    let ext = net
        .apply_actor_verb(42, kiln, PhysVerb::ExtinguishWithWater { liters: 40.0 })
        .unwrap();
    assert!(ext.is_some());
    assert!(!net.room(kiln).unwrap().burning);
    assert!(net.water_tower_liters < 200.0);

    assert!(
        net.apply_actor_verb(42, kiln, PhysVerb::RepairBreakerWithScrap { scrap: 0 })
            .is_err()
    );
    net.apply_actor_verb(42, kiln, PhysVerb::RepairBreakerWithScrap { scrap: 2 })
        .unwrap();
    assert!(net.room(kiln).unwrap().breaker_closed);
}

#[test]
fn econ_n_supply_chain_conserves_money_triggers_foreclosure_and_hostile_takeover() {
    let mut mkt = ConservedMarketEngine::new(10_000);
    mkt.register_actor(1, 2_000);
    mkt.register_actor(2, 2_000);
    mkt.register_actor(3, 500);
    let initial_supply = mkt.total_money_supply();

    let mill = mkt.found_org(1, "Olive Mill", 500, 100).unwrap();
    let bakery = mkt.found_org(2, "Plaza Bakery", 600, 100).unwrap();
    mkt.hire_employee(bakery, 3, 50);

    mkt.produce_stage(mill, &[], "wheat", 10).unwrap();
    mkt.produce_stage(mill, &[("wheat", 6)], "flour", 6)
        .unwrap();
    mkt.deliver_cargo(mill, bakery, "flour", 4, 120).unwrap();
    mkt.produce_stage(bakery, &[("flour", 4)], "bread", 4)
        .unwrap();

    let paid = mkt.retail_buy(3, bakery, "bread", 3, 10).unwrap();
    assert_eq!(paid, 30);
    assert!(mkt.orgs[&bakery].price_multiplier > 1.0);

    let took_over = mkt.trade_shares(1, 2, mill, 501, 400).unwrap();
    assert!(took_over);
    assert_eq!(mkt.orgs[&mill].owner, 2);

    let failing = mkt.found_org(1, "Bad Cafe", 50, 500).unwrap();
    for _ in 0..3 {
        mkt.step_economic_day();
    }
    assert!(mkt.orgs[&failing].foreclosed);

    assert_eq!(mkt.total_money_supply(), initial_supply);
}

#[test]
fn law_n_epistemic_dvr_wipe_and_cold_case_clue_analysis() {
    let mut law = EpistemicLawEngine::default();
    law.enact_law(ScopedLaw {
        zone: "plaza".to_string(),
        prohibited_act: "burglary".to_string(),
        fine: 200,
        jail_days: 3,
        enacted_by: 7,
    });

    let dvr_id = law
        .record_dvr("plaza", 19, "burglary", 2, true, false)
        .unwrap();
    law.shed_clue(
        ClueKind::Fingerprint,
        19,
        Some("BATCH-TOOL-9".to_string()),
        "plaza",
        2,
    );

    assert!(law.wipe_dvr(19, dvr_id));

    let case_idx = law.investigate_zone(5, "plaza", "burglary").unwrap();
    assert_eq!(law.cases[case_idx].suspect, 19);
    assert_eq!(law.cases[case_idx].evidence_strength, 2);
}

#[test]
fn social_n_strict_epistemic_gossip_spin_and_elections() {
    let mut soc = EpistemicSocialEngine::default();
    soc.record_direct_experience(
        10,
        KnownFact {
            fact_id: 77,
            subject: 1,
            summary: "forced_to_sabotage_substation".to_string(),
            credibility: 1.0,
            forced_by_symbiote: true,
        },
    );
    assert!(soc.knows(10, 77));
    assert!(!soc.knows(20, 77));
    assert!(!soc.share_gossip(20, 30, 77, 0.1));

    assert!(soc.share_gossip(10, 20, 77, 0.15));
    assert!(soc.knows(20, 77));

    soc.publish_story(10, 1, -0.3, true);
    soc.publish_story(10, 2, 0.25, true);
    assert_eq!(soc.run_election(&[1, 2]), Some(2));
}

#[test]
fn bio_n_cross_species_pharmacology_and_provenance_food_web() {
    let espresso = ChemVector {
        caffeine: 0.9,
        nutrients: 0.1,
        ..Default::default()
    };
    let human = evaluate_biochemistry(SpeciesKind::Human, espresso);
    let alien = evaluate_biochemistry(SpeciesKind::AlienGrey, espresso);
    let dog = evaluate_biochemistry(SpeciesKind::Canine, espresso);

    assert!(human.energy_delta > 0.2 && !human.toxic_shock);
    assert!(alien.toxic_shock && alien.health_delta < -20.0);
    assert!(dog.toxic_shock && dog.health_delta < -10.0);

    let mut web = FoodWebState::default();
    web.step_day(0.8);
    let batch = web.harvest_crop(12, "mediterranean_terrace");
    assert!(batch.units >= 1);
    assert!(batch.purity > 0.7);
}
