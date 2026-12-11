//! Unified DRY Cross-System Regression Suite (`cohesive_regression_suite.rs`).
//!
//! Tests cross-system domino chains, zero-alloc hot paths, strict currency/matter
//! conservation, and parameterized ActorId symmetry (Player #1 == NPC #42 == Rival #901)
//! across every canonical `modforge::kernels` & `modforge::ram_index` subsystem.

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering};

use modforge::kernels::advanced::*;
use modforge::kernels::sim::*;
use modforge::ram_index::town_goap::*;
use modforge::ram_index::{
    BackgroundSaver, DEFAULT_ZSTD_LEVEL, ReusableGoapPlanner, UniformGrid, WorldIndex, ZSTD_MAGIC,
    decode_compressed_snapshot, encode_compressed_snapshot,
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
fn domino_phys_arch_audio_window_breach_wet_arc_conduction_and_repair() {
    // 1. Arch-N: breaching a load-bearing pillar collapses upper floor & severs conduit
    let mut sg = StructuralGraph::default();
    let fnd = sg.add_piece(StructuralPiece::new("foundation", 0, true, 300.0, true, true));
    let pil = sg.add_piece(StructuralPiece::new("pillar_1f", 1, false, 120.0, true, true));
    let fl2 = sg.add_piece(StructuralPiece::new("floor_2f", 2, false, 120.0, true, true));
    sg.add_support(fnd, pil);
    sg.add_support(pil, fl2);
    assert!(sg.has_utility_path(fnd, fl2, true));

    let collapsed = sg.apply_breach_damage(42, pil, 150.0);
    assert!(collapsed.contains(&pil) && collapsed.contains(&fl2));
    assert!(!sg.has_utility_path(fnd, fl2, true));

    // 2. Phys-N: wet 240V room arcs physically -> ignites -> heat/smoke diffuse into hall
    let mut atmos = RoomAtmosNetwork::new(2_000.0, 150.0);
    let kiln = atmos.add_room(RoomAtmos::ambient("kiln"));
    let hall = atmos.add_room(RoomAtmos::ambient("hall"));
    atmos.connect_rooms(kiln, hall, 0.85);
    {
        let r = atmos.room_mut(kiln).unwrap();
        r.exposed_voltage_v = 240.0;
        r.wetness = 0.65;
    }
    let evs = atmos.step_conduction(1.0);
    assert!(evs.iter().any(|e| e.kind == PhysEventKind::WetElectricalArc));
    assert!(atmos.room(kiln).unwrap().burning);
    for _ in 0..3 {
        atmos.step_conduction(1.0);
    }
    assert!(atmos.room(hall).unwrap().smoke_density > 0.01);

    // 3. Audio-N: broken window (0 walls/doors) vs sealed wall (2 walls + 1 door)
    let broken = compute_occluded_sound(SurfaceMaterial::Glass, 85.0, 12.0, 0, 0, 35.0);
    let sealed = compute_occluded_sound(SurfaceMaterial::Glass, 85.0, 12.0, 1, 2, 35.0);
    assert!(broken.audible && !sealed.audible);

    // 4. Conserved repair & extinguish by NPC #42 (refuses 0 scrap)
    assert!(
        atmos
            .apply_actor_verb(42, kiln, PhysVerb::RepairBreakerWithScrap { scrap: 0 })
            .is_err()
    );
    atmos
        .apply_actor_verb(42, kiln, PhysVerb::ExtinguishWithWater { liters: 45.0 })
        .unwrap();
    assert!(!atmos.room(kiln).unwrap().burning);
    assert!(atmos.water_tower_liters < 150.0);
}

#[test]
fn domino_econ_craft4_law_social_patent_piracy_dvr_wipe_cold_case_and_election() {
    // 1. Econ-N: strict conservation across founding, delivery, retail, takeover, foreclosure
    let mut mkt = ConservedMarketEngine::new(10_000);
    for (aid, cash) in [(1, 2_000), (2, 2_000), (3, 500)] {
        mkt.register_actor(aid, cash);
    }
    let supply0 = mkt.total_money_supply();
    let mill = mkt.found_org(1, "Mill", 500, 100).unwrap();
    let shop = mkt.found_org(2, "Shop", 600, 100).unwrap();
    mkt.produce_stage(mill, &[], "grain", 10).unwrap();
    mkt.produce_stage(mill, &[("grain", 6)], "flour", 6).unwrap();
    mkt.deliver_cargo(mill, shop, "flour", 4, 100).unwrap();
    mkt.produce_stage(shop, &[("flour", 4)], "bread", 4).unwrap();
    mkt.retail_buy(3, shop, "bread", 3, 12).unwrap();
    assert!(mkt.trade_shares(1, 2, mill, 501, 300).unwrap());
    assert_eq!(mkt.total_money_supply(), supply0);

    // 2. Craft-N 4: patent, royalties, and piracy forensics trace
    let mut pf = PatentAndFactoryEngine::default();
    let bp = pf.register_blueprint(1, "Arc Wrench", 2, 0.9);
    assert!(pf.file_patent(1, bp, 10));
    pf.org_scrap_stock.insert(10, 10);
    pf.org_scrap_stock.insert(20, 10);
    let legit = pf.produce_factory_batch(10, bp, 3, true).unwrap();
    let pirated = pf.produce_factory_batch(20, bp, 2, false).unwrap();
    assert_eq!(pf.patents[&bp].total_royalties_earned, 30);
    assert!(pf.audit_piracy_forensics(&legit[0]).is_none());
    assert_eq!(pf.audit_piracy_forensics(&pirated[0]), Some(1));

    // 3. Law-N + Social-N: DVR wiped -> cold-case clue still builds case -> expose swings election
    let mut law = EpistemicLawEngine::default();
    law.enact_law(ScopedLaw {
        zone: "plaza".into(),
        prohibited_act: "piracy".into(),
        fine: 250,
        jail_days: 2,
        enacted_by: 7,
    });
    let dvr = law
        .record_dvr("plaza", 20, "piracy", 4, true, false)
        .unwrap();
    law.shed_clue(
        ClueKind::ToolMarkBatch,
        20,
        Some(pirated[0].batch_sig.clone()),
        "plaza",
        4,
    );
    assert!(law.wipe_dvr(20, dvr));
    let case_id = law.investigate_zone(5, "plaza", "piracy").unwrap();
    assert_eq!(law.cases[case_id].suspect, 20);

    let mut soc = EpistemicSocialEngine::default();
    soc.publish_story(5, 20, -0.35, true);
    soc.publish_story(5, 1, 0.2, true);
    assert_eq!(soc.run_election(&[1, 20]), Some(1));
}

#[test]
fn domino_ram_index_goap_spatial_bio_transit_and_meta_symmetry() {
    // 1. WorldIndex generational FK stress + 0 dangling IDs
    let mut wi: WorldIndex<u32, u32, u32> = WorldIndex::with_capacity(500, 2_000, 5_000);
    let actors: Vec<_> = (0..500).map(|i| wi.insert_actor(i)).collect();
    for i in 0..2_000 {
        wi.insert_item(actors[i % 500], Some(format!("B-{}", i % 25)), i as u32)
            .unwrap();
    }
    for i in 0..5_000 {
        wi.insert_memory(actors[i % 500], i as u32).unwrap();
    }
    for i in (0..500).step_by(5) {
        wi.remove_actor(actors[i]).unwrap();
    }
    assert_eq!(wi.assert_fk_integrity(), Ok(()));

    // 2. ReusableGoapPlanner 0-alloc invariant on blackout recovery
    let actions = default_town_goap_actions();
    let mut planner = ReusableGoapPlanner::with_capacity(512);
    let _ = planner.plan(&actions, F_SHOP_OPEN, F_GRID_ON | F_HEALTHY, 2, 3, 4_000);
    let before = ALLOC_COUNT.load(Ordering::Relaxed);
    let mut cost_sum = 0u64;
    for _ in 0..50 {
        let (_, c) = planner
            .plan(&actions, F_SHOP_OPEN, F_GRID_ON | F_HEALTHY, 2, 3, 4_000)
            .unwrap();
        cost_sum += c as u64;
    }
    let after = ALLOC_COUNT.load(Ordering::Relaxed);
    black_box(cost_sum);
    assert_eq!(after - before, 0, "GOAP planner allocated after warmup");

    // 3. UniformGrid exact agreement with linear scan after point moves
    let mut grid = UniformGrid::new(0.0, 0.0, 200.0, 200.0, 16.0);
    let mut pts: Vec<(u32, [f32; 2])> = (0..120u32)
        .map(|i| (i, [(i * 17 % 190) as f32, (i * 29 % 190) as f32]))
        .collect();
    grid.rebuild(&pts);
    for p in &mut pts {
        let old = p.1;
        let new = [(old[0] + 9.0).min(199.0), (old[1] + 7.0).min(199.0)];
        grid.move_point(p.0, old, new);
        p.1 = new;
    }
    let mut out = Vec::new();
    grid.query_radius([95.0, 95.0], 25.0, &mut out);
    let lin = pts
        .iter()
        .filter(|(_, p)| (p[0] - 95.0).powi(2) + (p[1] - 95.0).powi(2) <= 625.0)
        .count();
    assert_eq!(out.len(), lin);

    // 4. Bio-N + Transit-N + Meta-N
    let espresso = ChemVector {
        caffeine: 0.9,
        nutrients: 0.1,
        ..Default::default()
    };
    assert!(!evaluate_biochemistry(SpeciesKind::Human, espresso).toxic_shock);
    assert!(evaluate_biochemistry(SpeciesKind::AlienGrey, espresso).toxic_shock);

    let mut tr = TransitEngine::default();
    let tram = tr.spawn_vehicle(VehicleMode::GridTram, None);
    assert!(tr.drive_distance(tram, 1.0, false).is_err());

    let mut meta = MetaSymmetryEngine::default();
    meta.register_faction(2, FactionKind::RivalHumanBunker, vec![20]);
    meta.register_faction(3, FactionKind::AlienBroadcast, vec![900]);
    assert!(meta.breach_perimeter_wall(2));
    assert_eq!(meta.factions[&3].alien_deterrence_level, 1);
    assert_eq!(meta.record_death_and_succeed(2, 20), None);
    assert!(meta.factions[&2].extinct);
}

#[derive(Debug, PartialEq)]
struct ActorSymmetryOutcome {
    money_conserved: bool,
    extinguished: bool,
    dvr_wiped: bool,
    gossip_blocked_when_unknown: bool,
    crop_units: u32,
    convoy_seized: u32,
    collapsed_count: usize,
}

fn run_actor_lifecycle(actor_id: ActorId) -> ActorSymmetryOutcome {
    let other_id = actor_id + 10_000;

    let mut mkt = ConservedMarketEngine::new(1_000);
    mkt.register_actor(actor_id, 500);
    mkt.register_actor(other_id, 500);
    let s0 = mkt.total_money_supply();
    let oid = mkt.found_org(actor_id, "Org", 200, 10).unwrap();
    mkt.produce_stage(oid, &[], "bread", 2).unwrap();
    mkt.retail_buy(other_id, oid, "bread", 1, 15).unwrap();
    let money_conserved = mkt.total_money_supply() == s0;

    let mut atmos = RoomAtmosNetwork::new(1_000.0, 100.0);
    let r = atmos.add_room(RoomAtmos::ambient("r"));
    atmos.room_mut(r).unwrap().burning = true;
    atmos
        .apply_actor_verb(actor_id, r, PhysVerb::ExtinguishWithWater { liters: 30.0 })
        .unwrap();
    let extinguished = !atmos.room(r).unwrap().burning;

    let mut law = EpistemicLawEngine::default();
    let dvr = law
        .record_dvr("z", actor_id, "theft", 1, true, false)
        .unwrap();
    let dvr_wiped = law.wipe_dvr(actor_id, dvr);

    let mut soc = EpistemicSocialEngine::default();
    let gossip_blocked_when_unknown = !soc.share_gossip(actor_id, other_id, 999, 0.1);

    let mut web = FoodWebState::default();
    let crop_units = web.harvest_crop(actor_id, "terrace").units;

    let mut tr = TransitEngine::default();
    let car = tr.spawn_vehicle(VehicleMode::Car, Some(other_id));
    tr.load_cargo(other_id, car, "crate", 5).unwrap();
    let seized = tr.intercept_convoy(actor_id, car).unwrap();
    let convoy_seized = seized.get("crate").copied().unwrap_or(0);

    let mut sg = StructuralGraph::default();
    let f = sg.add_piece(StructuralPiece::new("f", 0, true, 100.0, true, true));
    let p = sg.add_piece(StructuralPiece::new("p", 1, false, 50.0, true, true));
    sg.add_support(f, p);
    let collapsed_count = sg.apply_breach_damage(actor_id, p, 100.0).len();

    ActorSymmetryOutcome {
        money_conserved,
        extinguished,
        dvr_wiped,
        gossip_blocked_when_unknown,
        crop_units,
        convoy_seized,
        collapsed_count,
    }
}

#[test]
fn dry_actor_id_symmetry_matrix_across_all_domains() {
    let player_res = run_actor_lifecycle(1);
    let npc_res = run_actor_lifecycle(42);
    let rival_res = run_actor_lifecycle(901);

    assert_eq!(player_res, npc_res, "NPC #42 must behave identically to Player #1");
    assert_eq!(player_res, rival_res, "Rival #901 must behave identically to Player #1");
    assert!(player_res.money_conserved);
    assert!(player_res.extinguished);
    assert!(player_res.dvr_wiped);
    assert!(player_res.gossip_blocked_when_unknown);
    assert_eq!(player_res.convoy_seized, 5);
    assert_eq!(player_res.collapsed_count, 1);
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct SnapCheck {
    tick: u64,
    items: Vec<u32>,
}

#[test]
fn dry_compressed_snapshot_roundtrip_and_background_saver_integrity() {
    let snap = SnapCheck {
        tick: 99_001,
        items: (0..2_000).map(|i| i % 32).collect(),
    };
    let enc = encode_compressed_snapshot(&snap, DEFAULT_ZSTD_LEVEL).unwrap();
    assert!(enc.starts_with(&ZSTD_MAGIC));
    let dec: SnapCheck = decode_compressed_snapshot(&enc).unwrap();
    assert_eq!(dec, snap);

    let dir = std::env::temp_dir().join(format!("modforge_cohesive_reg_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("test_bg.save");
    let raw = bincode::serde::encode_to_vec(&snap, bincode::config::standard()).unwrap();
    let header = b"// topside save {\"seed\":1}\n".to_vec();

    let saver = BackgroundSaver::spawn();
    saver
        .submit_with_header(path.clone(), header.clone(), raw, DEFAULT_ZSTD_LEVEL)
        .unwrap();
    assert_eq!(saver.flush_and_join().unwrap(), 1);

    let disk = std::fs::read(&path).unwrap();
    assert!(disk.starts_with(&header));
    let body = &disk[header.len()..];
    assert!(body.starts_with(&ZSTD_MAGIC));
    let rt: SnapCheck = decode_compressed_snapshot(body).unwrap();
    assert_eq!(rt, snap);

    let _ = std::fs::remove_dir_all(&dir);
}
