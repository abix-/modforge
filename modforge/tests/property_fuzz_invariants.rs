//! Property-Based, Fuzz & Adversarial Corrupt-Input Invariant Suite (`property_fuzz_invariants.rs`).
//!
//! Uses `proptest` to hammer `modforge::ram_index` and `modforge::kernels::sim` with
//! randomized operation streams, extreme boundary/NaN inputs, and truncated/corrupt byte
//! slices so edge-case panics and conservation leaks are caught automatically.

use std::collections::{BTreeMap, BTreeSet};

use glam::Vec2;
use modforge::banking::BankingSystem;
use modforge::causal_bus::{CausalBus, WorldImpulse};
use modforge::combat::BodyArea;
use modforge::craft_engine::{
    MaterialSample, ProcessKind, ProcessParams, ToolingTier, run_process,
};
use modforge::craft_feel::{ComfortItem, GatherFlow, compute_comfort};
use modforge::dialogue_gen::{
    SpeakerTone, SpeechIntent, WorldContext as DialogueWorldContext, compose_line,
};
use modforge::drug_economy::{ChemVector as DrugChemVector, DrugEconomy, SpeciesBiology};
use modforge::economy::{FenceNetwork, MarketBoard};
use modforge::ecosystem::{EcoPopulation, EcosystemWorld};
use modforge::env_hazards::{ElementTag, resolve_combo};
use modforge::espionage_tech::{PatentOffice, TheftOutcome};
use modforge::faction::EnforcerKind;
use modforge::fire::{Fire, FireDef, put_out as fire_put_out, sounds as fire_sounds};
use modforge::flourishing::{CozyVerb, FlourishingBoard, hobby_of};
use modforge::forensics::{ForensicsLab, TraceKind};
use modforge::gen_world::EcoNiche;
use modforge::gun_feel::GunFlow;
use modforge::item::{
    Armor, BASE_INVENTORY_SLOTS, Equipment, Inventory, ItemDef, ItemKind, ItemRegistry, ItemStack,
    MAX_INVENTORY_SLOTS,
};
use modforge::loot_juice::fanfare_for_tier;
use modforge::movement_feel::MovementFlow;
use modforge::npc_finances::ShopKind;
use modforge::organizations::{
    DiplomaticStance, OrgKind, OrganizationLedger, generate_org_identity,
};
use modforge::parry_block::GuardFlow;
use modforge::power::{MunicipalGrid, share as power_share};
use modforge::prison::{InmateStatus, PrisonSystem};
use modforge::property::{ParcelBounds, PropertyKind, PropertyLedger};
use modforge::rituals::active_ritual;
use modforge::rules::{RuleGraph, Trigger};
use modforge::stealth_takedown::{DistractionLure, is_behind_target, lure_attracts_guard};
use modforge::style_meter::StyleMeter;
use modforge::wanted::{ClueKind as WantedClueKind, WantedState, WantedWorld};
use modforge::kernels::advanced::{
    FactionKind, MetaSymmetryEngine, PatentAndFactoryEngine, StructuralGraph, StructuralPiece,
    SurfaceMaterial, TransitEngine, VehicleMode, compute_occluded_sound,
};
use modforge::kernels::sim::{
    ChemVector, ClueKind, ConservedMarketEngine, EpistemicLawEngine, EpistemicSocialEngine,
    FoodWebState, RoomAtmos, RoomAtmosNetwork, ScopedLaw, SpeciesKind, evaluate_biochemistry,
};
use modforge::ram_index::town_goap::default_town_goap_actions;
use modforge::ram_index::{
    CausalGraph, DEFAULT_ZSTD_LEVEL, ReusableGoapPlanner, UniformGrid, WorldIndex,
    decode_compressed_snapshot, encode_compressed_snapshot,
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
        ops in prop::collection::vec((0u8..5, 1u64..=6, 0u32..50, 0i64..200), 1..120)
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

    #[test]
    fn prop_epistemic_law_dvr_wipe_and_cold_case_never_leak_or_panic(
        suspect in 1u64..100u64,
        detective in 101u64..200u64,
        tick in 1u32..10_000u32,
        shed_clue in any::<bool>(),
    ) {
        let mut law = EpistemicLawEngine::default();
        law.enact_law(ScopedLaw {
            zone: "plaza".into(),
            prohibited_act: "theft".into(),
            fine: 100,
            jail_days: 1,
            enacted_by: detective,
        });
        let dvr = law
            .record_dvr("plaza", suspect, "theft", tick, true, false)
            .unwrap();
        if shed_clue {
            law.shed_clue(ClueKind::ToolMarkBatch, suspect, Some("B-1".into()), "plaza", tick);
        }
        prop_assert!(law.wipe_dvr(suspect, dvr));
        let case = law.investigate_zone(detective, "plaza", "theft");
        if shed_clue {
            let cid = case.expect("clue must still convict after DVR wipe");
            prop_assert_eq!(law.cases[cid].suspect, suspect);
        } else {
            prop_assert!(case.is_none(), "wiped DVR with 0 clues must never leak omnisciently");
        }
    }

    #[test]
    fn prop_epistemic_social_gossip_spin_and_elections_never_leak_or_nan(
        stories in prop::collection::vec((1u64..=6, -1.0f32..=1.0f32, any::<bool>()), 1..40),
        unknown_rumor in 500u64..1_000u64,
    ) {
        let mut soc = EpistemicSocialEngine::default();
        // Sharing an unknown rumor ID must always be blocked.
        prop_assert!(!soc.share_gossip(1, 2, unknown_rumor, 0.2));
        for (target, delta, verified) in stories {
            soc.publish_story(1, target, delta, verified);
        }
        let candidates = [1u64, 2, 3, 4, 5, 6];
        let winner = soc.run_election(&candidates).expect("non-empty candidates must yield winner");
        prop_assert!(candidates.contains(&winner));
        prop_assert!(soc.run_election(&[]).is_none());
    }

    #[test]
    fn prop_patent_factory_and_piracy_forensics_conserve_scrap_and_royalties(
        owner in 1u64..50u64,
        royalty in 1i64..50i64,
        qty in 1u32..10u32,
        scrap_per_unit in 1u32..4u32,
    ) {
        let mut pf = PatentAndFactoryEngine::default();
        let bp = pf.register_blueprint(owner, "Widget", scrap_per_unit, 0.85);
        prop_assert!(pf.file_patent(owner, bp, royalty));
        let needed = scrap_per_unit * qty;
        pf.org_scrap_stock.insert(10, needed);
        pf.org_scrap_stock.insert(20, needed);

        let legit = pf.produce_factory_batch(10, bp, qty, true).unwrap();
        let pirated = pf.produce_factory_batch(20, bp, qty, false).unwrap();
        prop_assert_eq!(pf.patents[&bp].total_royalties_earned, royalty * (qty as i64));
        prop_assert_eq!(pf.org_scrap_stock[&10], 0);
        prop_assert_eq!(pf.org_scrap_stock[&20], 0);
        prop_assert!(pf.audit_piracy_forensics(&legit[0]).is_none());
        prop_assert_eq!(pf.audit_piracy_forensics(&pirated[0]), Some(owner));
    }

    #[test]
    fn prop_transit_fuel_conservation_blackout_stall_and_convoy_raid(
        owner in 1u64..50u64,
        raider in 51u64..100u64,
        qty in 1u32..100u32,
        dist in 0.1f32..25.0f32,
    ) {
        let mut tr = TransitEngine::default();
        let tram = tr.spawn_vehicle(VehicleMode::GridTram, None);
        prop_assert!(tr.drive_distance(tram, dist, false).is_err(), "GridTram must stall when grid is off");

        let car = tr.spawn_vehicle(VehicleMode::Car, Some(owner));
        let loaded = tr.load_cargo(owner, car, "crate", qty).is_ok();
        let _ = tr.drive_distance(car, dist, true);
        let seized = tr.intercept_convoy(raider, car).unwrap();
        let expected = if loaded { qty } else { 0 };
        prop_assert_eq!(seized.get("crate").copied().unwrap_or(0), expected);
    }

    #[test]
    fn prop_bio_chemistry_and_food_web_stay_finite_across_all_species(
        caffeine in 0.0f32..2.0f32,
        nutrients in 0.0f32..2.0f32,
        alcohol in 0.0f32..2.0f32,
        toxins in 0.0f32..2.0f32,
        actor in 1u64..50u64,
    ) {
        let chem = ChemVector {
            caffeine,
            nutrients,
            ethanol: alcohol,
            heavy_metal: toxins,
            ..Default::default()
        };
        for sp in [SpeciesKind::Human, SpeciesKind::AlienGrey] {
            let eff = evaluate_biochemistry(sp, chem);
            prop_assert!(eff.energy_delta.is_finite());
            prop_assert!(eff.health_delta.is_finite());
        }
        let mut web = FoodWebState::default();
        let harvest = web.harvest_crop(actor, "terrace");
        prop_assert!(harvest.units > 0);
    }

    #[test]
    fn prop_audio_occlusion_is_monotonic_with_walls_doors_and_distance(
        loudness in 10.0f32..130.0f32,
        dist in 1.0f32..60.0f32,
        extra_dist in 0.0f32..40.0f32,
        doors in 0u32..4u32,
        walls in 0u32..4u32,
    ) {
        let base = compute_occluded_sound(SurfaceMaterial::Glass, loudness, dist, doors, walls, 35.0);
        let more_walls = compute_occluded_sound(SurfaceMaterial::Glass, loudness, dist, doors, walls + 1, 35.0);
        let farther = compute_occluded_sound(SurfaceMaterial::Glass, loudness, dist + extra_dist, doors, walls, 35.0);

        prop_assert!(base.attenuated_db.is_finite());
        prop_assert!(more_walls.attenuated_db <= base.attenuated_db + 1e-4);
        prop_assert!(farther.attenuated_db <= base.attenuated_db + 1e-4);
    }

    #[test]
    fn prop_meta_symmetry_extinction_and_wall_breach_deterrence(
        members in prop::collection::vec(10u64..200u64, 1..8),
        breaches in 1usize..5usize,
    ) {
        let mut uniq: Vec<u64> = members;
        uniq.sort_unstable();
        uniq.dedup();
        let mut meta = MetaSymmetryEngine::default();
        meta.register_faction(2, FactionKind::RivalHumanBunker, uniq.clone());
        meta.register_faction(3, FactionKind::AlienBroadcast, vec![900]);

        for b in 0..breaches {
            let _ = meta.breach_perimeter_wall(2);
            prop_assert!(meta.factions[&3].alien_deterrence_level >= (b as u32 + 1).min(1));
        }

        for (i, &m) in uniq.iter().enumerate() {
            let next = meta.record_death_and_succeed(2, m);
            let is_last = i + 1 == uniq.len();
            prop_assert_eq!(next.is_none(), is_last);
            prop_assert_eq!(meta.factions[&2].extinct, is_last);
        }
    }

    #[test]
    fn prop_craft_engine_run_process_is_deterministic_and_finite(
        seed in any::<u64>(),
        temp_c in 20.0f32..1400.0f32,
        duration_mins in 1.0f32..180.0f32,
        kind_idx in 0usize..7usize,
        day in 1u32..365u32,
    ) {
        let kinds = [
            ProcessKind::HeatSmelt,
            ProcessKind::MixAlloy,
            ProcessKind::ShapeMachine,
            ProcessKind::JoinFasten,
            ProcessKind::FermentDistill,
            ProcessKind::WireCircuit,
            ProcessKind::ExposeImbue,
        ];
        let s1 = MaterialSample::sample_from_origin(seed, "copper", "ridge", day, 1);
        let s2 = MaterialSample::sample_from_origin(seed.wrapping_add(7), "fulgurite", "crater", day, 2);
        let params = ProcessParams {
            kind: kinds[kind_idx],
            temperature_c: temp_c,
            duration_mins,
            tooling: ToolingTier::BenchJigs,
            ventilated: true,
        };
        let r1 = run_process(&[s1.clone(), s2.clone()], params, 42, day).unwrap();
        let r2 = run_process(&[s1, s2], params, 42, day).unwrap();
        prop_assert_eq!(r1.discovered_signature, r2.discovered_signature);
        prop_assert_eq!(r1.quality, r2.quality);
        prop_assert!(r1.sample.mass_kg.is_finite() && r1.sample.mass_kg > 0.0);
        prop_assert!(r1.sample.structural.purity.is_finite());
    }

    #[test]
    fn prop_lotj_equipment_carry_slots_and_lossless_sync_capacity(
        ops in prop::collection::vec((0u8..5, 0usize..7, 1u32..10), 1..80)
    ) {
        let make_def = |name: &str, armor: Option<Armor>, carry_slots: usize| ItemDef {
            name: name.to_string(),
            description: String::new(),
            unique: false,
            kind: ItemKind::Tool,
            max_stack: 20,
            quality_siblings: 3,
            combat: None,
            food: None,
            storage: None,
            armor,
            good_for: Default::default(),
            picture: None,
            layer_slots: Vec::new(),
            breaks_when_struck: false,
            holds_litres: None,
            carry_slots,
        };
        let make_stack = |name: &str, count: u32| ItemStack {
            item: name.to_string(),
            count,
            quality: None,
            note: None,
            layers: Vec::new(),
            litres: 0.0,
            affixes: Vec::new(),
            made_day: 0.0,
            sockets: Default::default(),
            lots: Default::default(),
            assembled: None,
        };

        let plain_def = make_def("scrap", None, 0);
        let helmet_def = make_def("helmet", Some(Armor { amount: 40.0, area: BodyArea::Head }), 0);
        let bag_def = make_def("daypack", None, 6);
        let hybrid_def = make_def("cargo_vest", Some(Armor { amount: 15.0, area: BodyArea::Chest }), 8);

        prop_assert!(!plain_def.is_wearable());
        prop_assert!(helmet_def.is_wearable());
        prop_assert!(bag_def.is_wearable());
        prop_assert!(hybrid_def.is_wearable());

        let mut reg = ItemRegistry::default();
        for d in [plain_def, helmet_def, bag_def, hybrid_def] {
            reg.register(d).unwrap();
        }

        let mut eq = Equipment::default();
        let mut inv = Inventory::new(BASE_INVENTORY_SLOTS);
        let gear_names = ["helmet", "daypack", "cargo_vest"];

        for (kind, slot_idx, qty) in ops {
            match kind {
                0 => {
                    let g = gear_names[slot_idx % gear_names.len()];
                    let _ = eq.wear(make_stack(g, 1));
                }
                1 => {
                    let _ = eq.take_off(slot_idx);
                }
                2 => {
                    let _ = inv.add(make_stack(&format!("item_{slot_idx}"), qty), 20);
                }
                _ => {
                    let target = eq.effective_inventory_slots(&reg);
                    prop_assert!((BASE_INVENTORY_SLOTS..=MAX_INVENTORY_SLOTS).contains(&target));

                    let occupied_before = inv.slots.iter().filter(|s| s.is_some()).count();
                    let total_before: u64 = inv
                        .slots
                        .iter()
                        .flatten()
                        .map(|s| s.count as u64)
                        .sum();

                    let overflow = inv.sync_capacity(target);
                    let total_after: u64 = inv
                        .slots
                        .iter()
                        .flatten()
                        .map(|s| s.count as u64)
                        .sum::<u64>()
                        + overflow.iter().map(|s| s.count as u64).sum::<u64>();

                    prop_assert_eq!(inv.slots.len(), target);
                    prop_assert_eq!(total_after, total_before, "sync_capacity lost or duplicated items");
                    if occupied_before <= target {
                        prop_assert!(overflow.is_empty(), "sync_capacity overflowed despite free slots");
                    }
                }
            }
        }
    }

    #[test]
    fn prop_parry_block_guard_flow_never_nans_and_bounds_damage(
        ops in prop::collection::vec((0u8..4, 0.0f32..200.0f32), 1..80)
    ) {
        let mut g = GuardFlow::default();
        for (op, dmg) in ops {
            match op {
                0 => g.set_blocking(true),
                1 => g.set_blocking(false),
                2 => g.tick(),
                _ => {
                    let res = g.on_incoming_hit(dmg);
                    prop_assert!(res.damage_taken_mult.is_finite());
                    prop_assert!((0.0..=1.0).contains(&res.damage_taken_mult));
                }
            }
            prop_assert!(g.posture.is_finite());
        }
    }

    #[test]
    fn prop_gun_feel_active_reload_and_bloom_stay_finite_and_bounded(
        ops in prop::collection::vec((0u8..4, 0.001f32..0.5f32), 1..80)
    ) {
        let mut gun = GunFlow::default();
        for (op, val) in ops {
            match op {
                0 => gun.start_reload(),
                1 => {
                    let _ = gun.tap_active_reload();
                }
                2 => {
                    let (spread, recoil) = gun.on_shot(val);
                    prop_assert!(spread.is_finite() && spread >= 0.0);
                    prop_assert!(recoil.is_finite() && recoil >= 0.0);
                }
                _ => {
                    let _ = gun.tick(val, 1.8);
                }
            }
        }
        let (trauma, hz) = GunFlow::impact_feedback(true, true);
        prop_assert!(trauma.is_finite() && (0.0..=1.0).contains(&trauma));
        if let Some(freq) = hz {
            prop_assert!(freq.is_finite() && freq > 0.0);
        }
    }

    #[test]
    fn prop_movement_feel_coyote_buffer_and_slide_stay_finite(
        ops in prop::collection::vec((0u8..3, any::<bool>(), any::<bool>()), 1..80)
    ) {
        let mut mv = MovementFlow::default();
        for (op, grounded, sprinting) in ops {
            match op {
                0 => mv.press_jump(),
                1 => {
                    let _ = mv.try_slide(grounded, sprinting);
                }
                _ => {
                    let (_jumped, speed_mult) = mv.tick(grounded);
                    prop_assert!(speed_mult.is_finite() && speed_mult > 0.0);
                }
            }
        }
    }

    #[test]
    fn prop_style_meter_ranks_and_hype_stay_finite_and_bounded(
        ops in prop::collection::vec((any::<bool>(), 0.0f32..250.0f32, 0.0f32..3.0f32), 1..60)
    ) {
        let mut meter = StyleMeter::default();
        for (is_event, pts, dt) in ops {
            if is_event {
                let _ = meter.record_event("COMBO", pts, pts > 100.0);
            } else {
                meter.tick(dt);
            }
            let hype = meter.viewer_hype_mult();
            prop_assert!(hype.is_finite() && hype >= 1.0);
        }
    }

    #[test]
    fn prop_stealth_takedown_behind_check_and_lures_handle_degenerate_vectors(
        ax in -200.0f32..200.0f32,
        az in -200.0f32..200.0f32,
        tx in -200.0f32..200.0f32,
        tz in -200.0f32..200.0f32,
        fx in -1.0f32..1.0f32,
        fz in -1.0f32..1.0f32,
        radius in 0.0f32..50.0f32,
    ) {
        let _ = is_behind_target([ax, az], [tx, tz], [fx, fz]);
        let _ = is_behind_target([tx, tz], [tx, tz], [0.0, 0.0]);
        let lure = DistractionLure {
            at: [tx, tz],
            hear_radius_m: radius,
            duration_secs: 5.0,
        };
        let _ = lure_attracts_guard([ax, az], &lure);
    }

    #[test]
    fn prop_env_hazards_combos_are_symmetric_and_finite(
        a_idx in 0usize..6usize,
        b_idx in 0usize..6usize,
    ) {
        let all = [
            ElementTag::Fire,
            ElementTag::Fuel,
            ElementTag::Water,
            ElementTag::Electricity,
            ElementTag::ToxicGas,
            ElementTag::Cryo,
        ];
        let ab = resolve_combo(all[a_idx], all[b_idx]);
        let ba = resolve_combo(all[b_idx], all[a_idx]);
        prop_assert_eq!(&ab, &ba, "environmental combo must be commutative/symmetric");
        if let Some(combo) = ab {
            prop_assert!(combo.radius_m.is_finite() && combo.radius_m > 0.0);
            prop_assert!(combo.damage.is_finite() && combo.damage >= 0.0);
            prop_assert!(combo.knockback.is_finite());
        }
    }

    #[test]
    fn prop_loot_juice_fanfare_monotonic_height_and_ascending_chimes(
        t1 in 0u8..=10u8,
        t2 in 0u8..=10u8,
    ) {
        let (lo, hi) = if t1 <= t2 { (t1, t2) } else { (t2, t1) };
        let f_lo = fanfare_for_tier(lo);
        let f_hi = fanfare_for_tier(hi);
        prop_assert!(f_lo.beam_height_m <= f_hi.beam_height_m);
        for f in [&f_lo, &f_hi] {
            for c in f.beam_rgb {
                prop_assert!(c.is_finite() && (0.0..=1.0).contains(&c));
            }
            for w in f.chime_chord_hz.windows(2) {
                prop_assert!(w[0].is_finite() && w[1].is_finite() && w[0] < w[1]);
            }
        }
    }

    #[test]
    fn prop_craft_feel_gather_weakspot_and_valheim_comfort_monotonic(
        hits in prop::collection::vec((any::<bool>(), any::<bool>()), 1..40),
        item_mask in any::<u8>(),
    ) {
        let mut gf = GatherFlow::default();
        for (weakspot, finished) in hits {
            let s = gf.on_gather_hit(weakspot, finished);
            prop_assert!(s.yield_mult.is_finite() && s.yield_mult >= 1.0);
            prop_assert!(s.streak <= 6);
            prop_assert!(s.chime_hz.is_finite() && s.chime_hz > 0.0);
        }

        let all_items = [
            ComfortItem::ShelterRoof,
            ComfortItem::Bed,
            ComfortItem::HearthOrFurnace,
            ComfortItem::Workbench,
            ComfortItem::Rug,
            ComfortItem::TableAndChair,
            ComfortItem::ArtOrTrophy,
            ComfortItem::Television,
        ];
        let mut set = BTreeSet::new();
        for (bit, &item) in all_items.iter().enumerate() {
            if (item_mask & (1u8 << bit)) != 0 {
                set.insert(item);
            }
        }
        let base = compute_comfort(&set);
        prop_assert!(base.duration_secs.is_finite() && base.duration_secs >= 0.0);
        prop_assert!(base.stamina_regen_mult.is_finite() && base.stamina_regen_mult >= 1.0);
        prop_assert!(base.health_regen_per_min.is_finite() && base.health_regen_per_min >= 0.0);

        set.insert(ComfortItem::Bed);
        let with_bed = compute_comfort(&set);
        prop_assert!(with_bed.comfort_score >= base.comfort_score);
        prop_assert!(with_bed.duration_secs >= base.duration_secs);
    }

    #[test]
    fn prop_rule_graph_generate_mutate_combine_and_depth_bounded_fire(
        seed_a in any::<u64>(),
        seed_b in any::<u64>(),
        count in 1usize..12usize,
        trig_idx in 0usize..13usize,
        max_depth in 0usize..6usize,
    ) {
        let trig = Trigger::ALL[trig_idx];
        let g1 = RuleGraph::generate(seed_a, count);
        let g2 = RuleGraph::generate(seed_a, count);
        prop_assert_eq!(g1.fire(trig, max_depth), g2.fire(trig, max_depth));

        let other = RuleGraph::generate(seed_b, count);
        let mut combined = g1.combine(&other);
        combined.mutate(seed_a ^ seed_b);
        let _ = combined.fire(trig, max_depth);
    }

    #[test]
    fn prop_npc_finances_shop_lot_and_service_pricing_deterministic_and_positive(
        seed in any::<u64>(),
        x in -500i32..500i32,
        z in -500i32..500i32,
        bread_price in 1.0f32..100.0f32,
    ) {
        let s1 = ShopKind::for_lot(seed, x, z);
        let s2 = ShopKind::for_lot(seed, x, z);
        prop_assert_eq!(s1, s2);
        prop_assert!(!s1.label().is_empty());

        let mut prices = BTreeMap::new();
        prices.insert("bread".to_string(), bread_price);
        prices.insert("coffee".to_string(), bread_price * 0.5);
        prop_assert!(s1.service_price(&prices) >= 1);
    }

    #[test]
    fn prop_causal_bus_history_strictly_capped_at_256_and_pending_drains(
        days in 1u32..12u32,
        per_day in 1usize..60usize,
    ) {
        let mut bus = CausalBus::default();
        for d in 1..=days {
            for i in 0..per_day {
                bus.emit(WorldImpulse::PowerOutage {
                    district: format!("d_{d}_{i}"),
                });
            }
            let drained = bus.drain_for_day(d);
            prop_assert_eq!(drained.len(), per_day);
            prop_assert!(bus.pending.is_empty());
            prop_assert!(bus.history.len() <= 256);
        }
    }

    #[test]
    fn prop_forensics_lab_scrub_prevents_solve_and_unscrubbed_solves(
        trace_count in 1usize..6usize,
        lab_skill in 0.2f32..1.5f32,
        scrub in any::<bool>(),
    ) {
        let kinds = [
            TraceKind::Ballistics,
            TraceKind::BiologicalTrace,
            TraceKind::Toolmarks,
            TraceKind::BootPrint,
            TraceKind::ChemResidue,
        ];
        let traces: Vec<TraceKind> = (0..trace_count).map(|i| kinds[i % kinds.len()].clone()).collect();
        let mut lab = ForensicsLab::default();
        let id = lab.record_scene("town", "suspect", traces);

        if scrub {
            prop_assert!(lab.scrub_scene(id));
            for _ in 0..20 {
                let solved = lab.step_day(lab_skill);
                prop_assert!(solved.is_empty());
            }
            prop_assert!(!lab.scenes[&id].solved);
        } else {
            let mut solved_any = Vec::new();
            for _ in 0..25 {
                solved_any.extend(lab.step_day(lab_skill));
                if !solved_any.is_empty() {
                    break;
                }
            }
            prop_assert_eq!(solved_any, vec![("town".to_string(), "suspect".to_string())]);
            prop_assert!(lab.scenes[&id].solved);
            prop_assert!(!lab.scrub_scene(id), "already-solved scene must not be scrubbable");
        }
    }

    #[test]
    fn prop_espionage_patent_office_conserves_credits_and_honeypot_triggers(
        royalty in 0u32..100u32,
        start_cash in 0u32..250u32,
        honeypot in any::<bool>(),
        days in 1usize..8usize,
    ) {
        let mut office = PatentOffice::default();
        office.register_patent("arc_coil", "owner", royalty, honeypot);
        prop_assert!(office.license("arc_coil", "rival"));

        let theft = office.steal_blueprint("arc_coil");
        if honeypot {
            prop_assert_eq!(theft, TheftOutcome::TriggerHoneypotSabotage("arc_coil".into()));
        } else {
            prop_assert_eq!(theft, TheftOutcome::StolenClean("arc_coil".into()));
        }

        let mut credits = BTreeMap::new();
        credits.insert("owner".to_string(), 100u32);
        credits.insert("rival".to_string(), start_cash);
        let initial_sum = 100u32 + start_cash;

        for _ in 0..days {
            let _ = office.step_day(&mut credits);
            let now_sum = credits["owner"] + credits["rival"];
            prop_assert_eq!(now_sum, initial_sum, "patent royalties must conserve credits");
        }
    }

    #[test]
    fn prop_dialogue_gen_compose_line_deterministic_nonempty_and_bounded(
        seed in any::<u64>(),
        hour in 0u8..24u8,
        storm in any::<bool>(),
        tone_idx in 0usize..6usize,
        intent_idx in 0usize..6usize,
    ) {
        let tones = [
            SpeakerTone::Warm,
            SpeakerTone::Formal,
            SpeakerTone::Bold,
            SpeakerTone::Abrasive,
            SpeakerTone::Nervous,
            SpeakerTone::Weary,
        ];
        let intents = [
            SpeechIntent::SocialGreeting {
                listener_name: "Alex".into(),
                affinity: 40,
            },
            SpeechIntent::PoliceHalt {
                officer_name: "Deputy".into(),
                stars: 2,
                suspect_armed: false,
            },
            SpeechIntent::PolicePursuit {
                officer_name: "Deputy".into(),
                stars: 3,
                suspect_armed: true,
            },
            SpeechIntent::WitnessCallout {
                witness_name: "Mara".into(),
                crime_label: "theft".into(),
                stars: 1,
            },
            SpeechIntent::ShopPitch {
                shop_name: "Bakery".into(),
                item_name: "bread".into(),
                price: 12,
            },
            SpeechIntent::RumorShare {
                subject_name: "Dell".into(),
                org_name: "Mill".into(),
            },
        ];
        let ctx = DialogueWorldContext {
            sim_hour: hour,
            storm_warning: storm,
            pleasure: 0.6,
            town_unrest: 0.2,
        };
        let line1 = compose_line(&intents[intent_idx], tones[tone_idx], &ctx, seed);
        let line2 = compose_line(&intents[intent_idx], tones[tone_idx], &ctx, seed);
        prop_assert_eq!(&line1, &line2);
        prop_assert!(!line1.trim().is_empty());
        let has_brace = line1.contains('{') || line1.contains('}');
        prop_assert!(!has_brace, "composed dialogue line leaked raw template braces");
    }

    #[test]
    fn prop_market_board_prices_stay_bounded_and_fence_contraband_premium(
        steps in prop::collection::vec((0u32..500, 0u32..500), 1..25),
        base_val in 10u32..10_000u32,
        cut in 0.0f32..0.9f32,
    ) {
        let mut board = MarketBoard::default();
        for (sup, dem) in steps {
            board.record_supply("bread", sup);
            board.record_demand("bread", dem);
            board.step_prices();
            let p = board.price_of("bread");
            prop_assert!(p.is_finite() && (2.0..=500.0).contains(&p));
        }

        let mut f_legal = FenceNetwork {
            cut_fraction: cut,
            total_fenced_credits: 0,
        };
        let mut f_contra = FenceNetwork {
            cut_fraction: cut,
            total_fenced_credits: 0,
        };
        let legal_pay = f_legal.fence_goods(base_val, false);
        let contra_pay = f_contra.fence_goods(base_val, true);
        prop_assert!(contra_pay >= legal_pay);
    }

    #[test]
    fn prop_ecosystem_poach_domesticate_and_bakery_supply_never_underflow(
        init_count in 0u32..100,
        poach_qty in 0u32..150,
        dom_qty in 0u32..150,
        milk_req in 0u32..40,
        egg_req in 0u32..40,
        storm_mort in 0.0f32..1.0f32,
    ) {
        let mut eco = EcosystemWorld::default();
        eco.populations.insert(
            "deer".into(),
            EcoPopulation {
                species: "deer".into(),
                niche: EcoNiche::Grazer,
                count: init_count,
                carrying_capacity: 120,
                domesticated: 0,
                hunger_pressure: 0.1,
            },
        );
        let poached = eco.poach("deer", poach_qty);
        prop_assert!(poached <= init_count);
        let _ = eco.domesticate("deer", dom_qty);
        let _ = eco.step_day(storm_mort);
        eco.produce_farm_day();
        let _ = eco.consume_bakery_ingredients(milk_req, egg_req);
        prop_assert!(eco.populations["deer"].hunger_pressure.is_finite());
    }

    #[test]
    fn prop_flourishing_cozy_verbs_symmetric_for_player_and_npc_and_clamped(
        verbs in prop::collection::vec(0usize..6usize, 1..25),
        seed in any::<u64>(),
    ) {
        let all_verbs = [
            CozyVerb::Sit,
            CozyVerb::Coffee,
            CozyVerb::Fish,
            CozyVerb::Greet,
            CozyVerb::Gift,
            CozyVerb::PetAnimal,
        ];
        let mut board = FlourishingBoard::default();
        for (i, v_idx) in verbs.into_iter().enumerate() {
            let v = all_verbs[v_idx];
            board.apply_cozy_verb(1, v, Some(99), i as u64);
            board.apply_cozy_verb(42, v, Some(99), i as u64);
        }
        let d_player = board.drives_of(1);
        let d_npc = board.drives_of(42);
        prop_assert_eq!(d_player, d_npc, "Player #1 and NPC #42 must have identical flourishing drives");
        for val in [
            d_player.rest,
            d_player.community,
            d_player.pleasure,
            d_player.purpose,
            d_player.wellbeing(),
        ] {
            prop_assert!(val.is_finite() && (0.0..=1.0).contains(&val));
        }
        prop_assert_eq!(hobby_of(seed, 1), hobby_of(seed, 1));
    }

    #[test]
    fn prop_town_rituals_active_ritual_handles_any_hour_without_panic(
        hour in -10.0f32..40.0f32,
    ) {
        let r1 = active_ritual(hour);
        let r2 = active_ritual(hour);
        prop_assert_eq!(r1, r2);
    }

    #[test]
    fn prop_power_share_never_exceeds_supply_and_municipal_grid_trip_kills_all(
        supply in 0.0f32..200.0f32,
        draws in prop::collection::vec(0.1f32..50.0f32, 0..20),
    ) {
        let powered = power_share(supply, &draws);
        prop_assert_eq!(powered.len(), draws.len());
        let used: f32 = draws
            .iter()
            .zip(powered.iter())
            .filter_map(|(&d, &on)| if on { Some(d) } else { None })
            .sum();
        prop_assert!(used <= supply + 1e-3, "power_share drew {used} > supply {supply}");

        let mut grid = MunicipalGrid::default();
        grid.trip_breaker();
        prop_assert!(!grid.grid_powered());
        grid.restore_breaker();
        prop_assert!(grid.grid_powered());
    }

    #[test]
    fn prop_banking_system_vault_heist_and_withdrawals_never_underflow_or_create_cash(
        reserve in 0u32..500,
        dep in 1u32..500,
        rob in 0u32..1_000,
        withdraw in 0u32..1_000,
    ) {
        let mut bank = BankingSystem::default();
        bank.open_branch("Main", "town", reserve, 0.01);
        prop_assert!(bank.deposit("Main", "alice", dep));
        let stolen = bank.rob_vault("Main", rob);
        prop_assert!(stolen <= reserve + dep);
        let vault_after_rob = bank.branches["Main"].vault_cash;

        let paid = bank.withdraw("Main", "alice", withdraw);
        prop_assert!(paid <= dep);
        prop_assert!(paid <= vault_after_rob);
        if paid < withdraw.min(dep) {
            prop_assert!(bank.branches["Main"].insolvent);
        }
    }

    #[test]
    fn prop_prison_system_detain_trial_escape_and_release_stay_consistent(
        sentence in 0u32..10,
        bail in -50i64..500,
        security in -1.0f32..2.0f32,
        lawyer in 0.0f32..1.5f32,
        evidence in 0.0f32..1.5f32,
    ) {
        let mut prison = PrisonSystem::default();
        prison.register_facility("CountyJail", security);
        prison.detain("inmate", "CountyJail", "town", sentence, bail);

        let rec = &prison.inmates["inmate"];
        prop_assert!(rec.days_remaining >= 1);
        prop_assert!(rec.bail_amount >= 0);
        prop_assert_eq!(&rec.status, &InmateStatus::Detained);

        let _ = prison.hold_trial("inmate", lawyer, evidence);
        let _ = prison.attempt_escape("inmate", 0.5, false);
        for _ in 0..15 {
            let _ = prison.step_day();
        }
        let rec_end = &prison.inmates["inmate"];
        prop_assert!(rec_end.escape_progress.is_finite());
        if rec_end.status != InmateStatus::Detained {
            prop_assert!(!prison.smuggle_contraband("inmate", "lockpick"));
        }
    }

    #[test]
    fn prop_property_ledger_parcel_bounds_and_rent_step_day_conserve_credits(
        x1 in -100.0f32..100.0f32,
        z1 in -100.0f32..100.0f32,
        w in 1.0f32..50.0f32,
        h in 1.0f32..50.0f32,
        rent in 1i64..100,
        tenant_cash in 0u32..200,
    ) {
        let bounds = ParcelBounds {
            min_x: x1,
            min_z: z1,
            max_x: x1 + w,
            max_z: z1 + h,
        };
        prop_assert!(bounds.area() > 0.0);
        prop_assert!(bounds.contains(x1 + w * 0.5, z1 + h * 0.5));
        prop_assert!(!bounds.contains(x1 - 1.0, z1));

        let mut ledger = PropertyLedger::default();
        let deed_id = ledger.list_property("Shop", "plaza", PropertyKind::Storefront, "landlord", 500);
        prop_assert!(ledger.lease_to_tenant(deed_id, "tenant", rent));

        let mut credits = BTreeMap::new();
        credits.insert("landlord".to_string(), 100u32);
        credits.insert("tenant".to_string(), tenant_cash);
        let initial_sum = 100u32 + tenant_cash;

        let _ = ledger.step_day(&mut credits);
        prop_assert_eq!(
            credits["landlord"] + credits["tenant"],
            initial_sum,
            "daily rent collection must conserve credits"
        );
    }

    #[test]
    fn prop_fire_spread_burn_detector_and_extinguisher_distance_monotonic(
        spread_after in 1.0f32..30.0,
        extra_burn in 1.0f32..60.0,
        spread_reach in 0.5f32..10.0,
        smoke_reach in 1.0f32..25.0,
        dt1 in 0.1f32..15.0,
        dt2 in 0.1f32..80.0,
        fx in -40.0f32..40.0,
        fy in -40.0f32..40.0,
        ext_reach in 0.5f32..20.0,
    ) {
        let def = FireDef {
            spread_after,
            spread_reach,
            burns_for: spread_after + extra_burn,
            smoke_reach,
        };
        let mut fire = Fire::default();
        prop_assert!(!fire.catches(&def, 0.0), "brand-new fire must not spread before spread_after");
        let done1 = fire.burn(&def, dt1);
        prop_assert_eq!(done1, fire.burnt >= def.burns_for);
        if fire.burnt >= def.spread_after {
            prop_assert!(fire.catches(&def, spread_reach * 0.5));
            prop_assert!(!fire.catches(&def, spread_reach + 0.5));
        }
        let done2 = fire.burn(&def, dt2);
        if done1 {
            prop_assert!(done2, "once burned away, fire must remain burned away");
        }

        let fires = [Vec2::new(fx, fy), Vec2::new(fx + 100.0, fy + 100.0)];
        let d0 = fires[0].distance(Vec2::ZERO);
        let d1 = fires[1].distance(Vec2::ZERO);
        prop_assert_eq!(
            fire_sounds(&def, Vec2::ZERO, fires),
            d0 <= smoke_reach || d1 <= smoke_reach
        );
        let small = fire_put_out(Vec2::ZERO, ext_reach, &fires);
        let larger = fire_put_out(Vec2::ZERO, ext_reach + 10.0, &fires);
        prop_assert!(
            small.len() <= larger.len(),
            "wider extinguisher reach must put out at least as many fires"
        );
    }

    #[test]
    fn prop_wanted_world_stopped_witness_and_blackout_cctv_never_dispatch(
        severity in 0u8..12,
        delay in -5.0f32..20.0,
        tick_dt in 0.1f32..40.0,
        station_eta in -2.0f32..30.0,
        is_cloud in any::<bool>(),
    ) {
        let mut w = WantedWorld::default();
        let wid = w.witness_crime(
            "Clerk",
            "town",
            "player",
            severity,
            vec![WantedClueKind::Clothing],
            delay,
        );
        prop_assert!(w.stop_witness(wid), "stopping an active witness must succeed");
        prop_assert!(!w.stop_witness(wid), "stopping the same witness twice must return false");

        let dispatches = w.tick(tick_dt, EnforcerKind::TownPolice, station_eta);
        prop_assert!(dispatches.is_empty(), "stopped witness must trigger zero dispatches");
        let prof = w.profile("town", "player");
        prop_assert_eq!(prof.state, WantedState::Clear);
        prop_assert_eq!(prof.stars, 0);

        prop_assert!(
            !w.log_cctv("town", "player", is_cloud, true, severity),
            "camera blackout must block both local and cloud CCTV"
        );
        prop_assert_eq!(w.profile("town", "player").state, WantedState::Clear);

        // Local CCTV can always be wiped; cloud CCTV cannot be shed.
        prop_assert!(w.log_cctv("town", "player", false, false, severity));
        prop_assert!(w.profile("town", "player").stars <= 6);
        prop_assert!(w.wipe_local_cctv("town", "player"));
        prop_assert!(w.log_cctv("town", "player", true, false, severity));
        prop_assert!(!w.shed_clue("town", "player", WantedClueKind::CctvCloud));
    }

    #[test]
    fn prop_drug_economy_derive_logical_effect_stays_finite_and_non_negative(
        lipid_need in -1.0f32..2.0,
        alk_aff in -2.0f32..2.0,
        horm_aff in -2.0f32..2.0,
        sulf_aff in -2.0f32..2.0,
        lipids in 0.0f32..1.5,
        alkaloids in 0.0f32..1.5,
        hormones in 0.0f32..1.5,
        sulfur in 0.0f32..1.5,
        salts in 0.0f32..1.5,
    ) {
        let bio = SpeciesBiology {
            species: "test_species".to_string(),
            lipid_need,
            alkaloid_affinity: alk_aff,
            hormone_affinity: horm_aff,
            sulfur_affinity: sulf_aff,
        };
        let chem = DrugChemVector {
            lipids,
            alkaloids,
            hormones,
            sulfur,
            salts,
        };
        let eff = DrugEconomy::derive_logical_effect(&bio, &chem);
        let eff2 = DrugEconomy::derive_logical_effect(&bio, &chem);
        prop_assert_eq!(&eff, &eff2, "derive_logical_effect must be deterministic");
        prop_assert!(eff.potency_mult.is_finite() && eff.potency_mult >= 0.0);
        prop_assert!(eff.toxicity_mult.is_finite() && eff.toxicity_mult >= 0.0);
        prop_assert!(eff.addiction_mult.is_finite() && eff.addiction_mult >= 0.0);
    }

    #[test]
    fn prop_organization_identity_and_relations_deterministic_and_symmetric(
        seed_a in any::<u64>(),
        seed_b in any::<u64>(),
        kind_a_idx in 0usize..3,
        kind_b_idx in 0usize..3,
        stance_idx in 0usize..5,
        capital_a in 100i64..50_000,
        capital_b in 100i64..50_000,
    ) {
        let kinds = [OrgKind::Company, OrgKind::Gang, OrgKind::Civic];
        let stances = [
            DiplomaticStance::Alliance,
            DiplomaticStance::TradePact,
            DiplomaticStance::Neutral,
            DiplomaticStance::Embargo,
            DiplomaticStance::War,
        ];
        let ka = kinds[kind_a_idx];
        let kb = kinds[kind_b_idx];
        let stance = stances[stance_idx];

        let (name1, ticker1) = generate_org_identity(seed_a, ka, "Suburb");
        let (name2, ticker2) = generate_org_identity(seed_a, ka, "Suburb");
        prop_assert_eq!(name1, name2);
        prop_assert_eq!(&ticker1, &ticker2);
        prop_assert_eq!(ticker1.is_some(), ka == OrgKind::Company);
        if let Some(t) = ticker1 {
            prop_assert_eq!(t.len(), 4);
        }

        let mut ledger = OrganizationLedger::default();
        let mut prices = BTreeMap::new();
        let a = ledger.found(seed_a, ka, "Suburb", 1, None, capital_a, &mut prices);
        let b = ledger.found(seed_b, kb, "Downtown", 2, None, capital_b, &mut prices);
        prop_assert_ne!(a, b);
        prop_assert_eq!(ledger.relation(a, a), DiplomaticStance::Alliance);
        prop_assert_eq!(ledger.relation(a, b), DiplomaticStance::Neutral);
        ledger.set_relation(a, b, stance);
        prop_assert_eq!(
            ledger.relation(a, b),
            ledger.relation(b, a),
            "inter-org diplomatic stance must be strictly symmetric"
        );
        prop_assert_eq!(ledger.relation(a, b), stance);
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
fn bug_deliver_cargo_zero_qty_must_not_panic() {
    let mut mkt = ConservedMarketEngine::new(10_000);
    mkt.register_actor(1, 2_000);
    mkt.register_actor(2, 2_000);
    let o1 = mkt.found_org(1, "Alpha", 500, 100).unwrap();
    let o2 = mkt.found_org(2, "Beta", 500, 100).unwrap();
    assert!(mkt.deliver_cargo(o1, o2, "bread", 0, 0).is_err());
    assert!(mkt.retail_buy(1, o1, "bread", 0, 10).is_err());
}

#[test]
fn edge_causal_graph_5000_deep_linear_chain_scc_never_overflows_stack() {
    let mut cg: CausalGraph<u32> = CausalGraph::with_capacity(5_000, 5_001);
    let nodes: Vec<_> = (0..5_000u32).map(|i| cg.add_event(i)).collect();
    for i in 0..4_999usize {
        cg.link(nodes[i], nodes[i + 1], 1.0);
    }
    // 10-node cycle at the bottom of a 5,000-deep straight chain.
    cg.link(nodes[4_999], nodes[4_990], 1.0);
    let sccs = cg.strongly_connected_components();
    assert!(
        sccs.iter().any(|c| c.len() == 10),
        "iterative Tarjan SCC must detect 10-node cycle at depth 5,000 without stack overflow"
    );
}
