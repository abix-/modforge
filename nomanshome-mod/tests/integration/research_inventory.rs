//! Live verification for the backpack capacity multiplier and scroll viewport.
//!
//! Read-only. Calls the `backpack` op with `{}` and checks:
//! - `backpack_limit_max == 30 * multiplier`
//! - `backpack_limit == (30 if equipped else 25) * multiplier`
//! - when in-game (`ui_slot_count > 0`): `ui_slot_count >= backpack_limit_max`,
//!   `ui_active_slots >= backpack_limit`, and `scroll_viewport_installed == true`
//!   for `multiplier > 1`.
//!
//! ```text
//! k3sc cargo-lock test -p nomanshome-mod --test research_inventory -- --test-threads=1 --nocapture
//! ```
//!
//! SKIPs (prints why and passes) when the game is not running.

use crate::common;
use common::{api, find_instances, handle_of, ping_or_skip};
use serde_json::json;

#[test]
fn backpack_multiplier_live() {
    let api = api();
    if ping_or_skip(&api).is_none() {
        return;
    }
    let r = api.op("backpack", json!({}));
    println!("backpack ok={} err={:?} result={}", r.ok, r.error, r.result);
    assert!(r.ok, "backpack op failed: {:?}", r.error);

    let res = &r.result;
    let mult = res["multiplier"].as_i64().expect("multiplier is an int");
    let equipped = res["backpack_equipped"]
        .as_bool()
        .expect("backpack_equipped is a bool");
    let expected_max = 30 * mult;
    let expected_limit = if equipped { 30 * mult } else { 25 * mult };

    let limit = res["backpack_limit"]
        .as_i64()
        .expect("backpack_limit is an int");
    let limit_max = res["backpack_limit_max"]
        .as_i64()
        .expect("backpack_limit_max is an int");

    assert_eq!(limit_max, expected_max, "backpack_limit_max mismatch");
    assert_eq!(limit, expected_limit, "backpack_limit mismatch");

    let ui_slots = res["ui_slot_count"].as_i64().unwrap_or(0);
    if ui_slots > 0 {
        let ui_active = res["ui_active_slots"].as_i64().unwrap_or(0);
        let scroll = res["scroll_viewport_installed"].as_bool().unwrap_or(false);
        assert!(
            ui_slots >= expected_max,
            "expected ui_slot_count >= {expected_max}, got {ui_slots}"
        );
        assert!(
            ui_active >= expected_limit,
            "expected ui_active_slots >= {expected_limit}, got {ui_active}"
        );
        if mult > 1 {
            assert!(scroll, "expected ScrollRect viewport to be installed");
            let srs =
                find_instances(&api, "UnityEngine.UI.ScrollRect", true).expect("walk ScrollRect");
            let vp_sr = srs
                .iter()
                .find(|v| v.get("name").and_then(|n| n.as_str()) == Some("ModforgeScrollViewport"))
                .expect("ModforgeScrollViewport ScrollRect not found");
            let sr_h = handle_of(vp_sr).expect("ScrollRect handle");
            let sens = api.op(
                "invoke_method",
                json!({"handle": sr_h, "method": "get_scrollSensitivity", "args": []}),
            );
            let sens_f = sens.result.as_f64().unwrap_or(0.0);
            println!("ModforgeScrollViewport scrollSensitivity = {sens_f}");
            assert!(
                sens_f >= 10.0,
                "expected scrollSensitivity >= 10.0, got {sens_f}"
            );
            let vsb = api.op(
                "invoke_method",
                json!({"handle": sr_h, "method": "get_verticalScrollbar", "args": []}),
            );
            println!("ModforgeScrollViewport verticalScrollbar = {}", vsb.result);
            assert!(
                handle_of(&vsb.result).is_some(),
                "expected verticalScrollbar to be wired"
            );
        }
        if ui_slots >= 101 {
            let invs = find_instances(&api, "Il2Cpp.Inventory", true).expect("walk Inventory");
            let inv_h = handle_of(&invs[0]).expect("Inventory handle");
            let ai = api.op("read_field", json!({"handle": inv_h, "field": "allItems"}));
            let ai_h = handle_of(&ai.result).expect("allItems handle");
            let tr = api.op(
                "invoke_method",
                json!({"handle": ai_h, "method": "get_transform", "args": []}),
            );
            let tr_h = handle_of(&tr.result).expect("allItems transform");
            let ch = api.op(
                "invoke_method",
                json!({"handle": tr_h, "method": "GetChild", "args": [100]}),
            );
            let ch_h = handle_of(&ch.result).expect("child[100]");
            let go = api.op(
                "invoke_method",
                json!({"handle": ch_h, "method": "get_gameObject", "args": []}),
            );
            let go_h = handle_of(&go.result).expect("child[100] go");
            let ty = api.op("invoke_static", json!({"class": "Il2CppSystem.Type", "method": "GetType", "args": ["ItemSlot, Assembly-CSharp"]}));
            let ty_h = handle_of(&ty.result).expect("ItemSlot type");
            let comp = api.op(
                "invoke_method",
                json!({"handle": go_h, "method": "GetComponent", "args": [{"$handle": ty_h}]}),
            );
            let comp_h = handle_of(&comp.result).expect("child[100] ItemSlot");
            let idx = api.op(
                "invoke_method",
                json!({"handle": comp_h, "method": "get_index", "args": []}),
            );
            println!("child[100] ItemSlot.get_index() = {}", idx.result);
            assert_eq!(
                idx.result.as_i64(),
                Some(100),
                "child[100] ItemSlot index mismatch"
            );
        }
    }
}

#[test]
fn special_slots_collision_free_live() {
    let api = api();
    if ping_or_skip(&api).is_none() {
        return;
    }

    let bp = api.op("backpack", json!({}));
    assert!(bp.ok, "backpack op failed: {:?}", bp.error);
    assert_eq!(
        bp.result["special_slots_remapped"].as_bool(),
        Some(true),
        "expected special_slots_remapped == true, got {}",
        bp.result
    );

    let invs = find_instances(&api, "Il2Cpp.Inventory", true).expect("walk Inventory");
    if invs.is_empty() {
        println!("SKIP: no live Inventory instance (main menu)");
        return;
    }
    let inv_h = handle_of(&invs[0]).expect("Inventory handle");

    // 1. All 6 special equipment slots must hold their remapped negative IDs.
    let expected_slots = [
        ("weaponSlot1", -101_i64),
        ("weaponSlot2", -100_i64),
        ("weaponSlot3", -99_i64),
        ("gasmaskSlot", -200_i64),
        ("backpackSlot", -300_i64),
        ("armorSlot", -400_i64),
    ];
    let mut weapon_slot_handles = Vec::new();
    for (field, expected_id) in expected_slots {
        let slot_res = api.op("read_field", json!({"handle": inv_h, "field": field}));
        assert!(
            slot_res.ok,
            "read_field({field}) failed: {:?}",
            slot_res.error
        );
        let slot_h = handle_of(&slot_res.result).unwrap_or_else(|| panic!("{field} has no handle"));
        let idx = api.op(
            "invoke_method",
            json!({"handle": slot_h, "method": "get_index", "args": []}),
        );
        println!("{field}.get_index() = {}", idx.result);
        assert_eq!(
            idx.result.as_i64(),
            Some(expected_id),
            "{field}.get_index() mismatch"
        );
        if field == "weaponSlot1" || field == "weaponSlot2" {
            weapon_slot_handles.push((field, slot_h, expected_id));
        }
    }

    // 2. ConvertWeaponIndex maps -101/-100/-99 -> 1/2/3 and leaves 101/102/103 untouched.
    for (input, expected) in [
        (-101_i64, 1_i64),
        (-100, 2),
        (-99, 3),
        (101, 101),
        (102, 102),
        (103, 103),
    ] {
        let res = api.op(
            "invoke_method",
            json!({"handle": inv_h, "method": "ConvertWeaponIndex", "args": [input]}),
        );
        assert!(
            res.ok,
            "ConvertWeaponIndex({input}) failed: {:?}",
            res.error
        );
        println!("ConvertWeaponIndex({input}) = {}", res.result);
        assert_eq!(
            res.result.as_i64(),
            Some(expected),
            "ConvertWeaponIndex({input}) mismatch"
        );
    }

    // 3. Backpack.ItemExists must return false for all 6 negative special slot IDs.
    for &(_, neg_id) in &expected_slots {
        let ex = api.op(
            "invoke_static",
            json!({"class": "Il2Cpp.Backpack", "method": "ItemExists", "args": [neg_id]}),
        );
        assert!(ex.ok, "ItemExists({neg_id}) failed: {:?}", ex.error);
        assert_eq!(
            ex.result.as_bool(),
            Some(false),
            "ItemExists({neg_id}) must be false"
        );
    }

    // 4. When playerItems.Count > 103, backpack slots 101..=103 resolve to real items
    //    while negative special IDs resolve to null in GetSelectedItem.
    let item_count = bp.result["player_items_count"].as_i64().unwrap_or(0);
    println!("player_items_count = {item_count}");
    if item_count > 103 {
        for idx in 101..=103_i64 {
            let ex = api.op(
                "invoke_static",
                json!({"class": "Il2Cpp.Backpack", "method": "ItemExists", "args": [idx]}),
            );
            assert_eq!(
                ex.result.as_bool(),
                Some(true),
                "ItemExists({idx}) should be true"
            );
        }
        let bp_item = api.op(
            "invoke_method",
            json!({"handle": inv_h, "method": "GetSelectedItem", "args": [101]}),
        );
        assert!(
            handle_of(&bp_item.result).is_some(),
            "GetSelectedItem(101) should return backpack item, got {}",
            bp_item.result
        );
        let wp_item = api.op(
            "invoke_method",
            json!({"handle": inv_h, "method": "GetSelectedItem", "args": [-101]}),
        );
        assert!(
            handle_of(&wp_item.result).is_none(),
            "GetSelectedItem(-101) must be null, got {}",
            wp_item.result
        );
    }

    // 5. ActivateUnequipButton on weaponSlot1/weaponSlot2 matches WeaponSlotFull(1/2)
    //    for -101/-100 and returns false for positive backpack indices 101/102.
    let pms = find_instances(&api, "Il2Cpp.PlayerManager", true).expect("walk PlayerManager");
    if let Some(pm_h) = pms.first().and_then(handle_of) {
        for (i, (field, slot_h, neg_id)) in weapon_slot_handles.iter().enumerate() {
            let slot_num = (i as i64) + 1;
            let pos_id = 100 + slot_num;
            let full = api
                .op(
                    "invoke_method",
                    json!({"handle": pm_h, "method": "WeaponSlotFull", "args": [slot_num]}),
                )
                .result
                .as_bool()
                .unwrap_or(false);
            let neg_unequip = api.op(
                "invoke_method",
                json!({"handle": slot_h, "method": "ActivateUnequipButton", "args": [*neg_id]}),
            );
            let pos_unequip = api.op(
                "invoke_method",
                json!({"handle": slot_h, "method": "ActivateUnequipButton", "args": [pos_id]}),
            );
            println!(
                "{field}: WeaponSlotFull({slot_num})={full}, ActivateUnequipButton({neg_id})={}, ActivateUnequipButton({pos_id})={}",
                neg_unequip.result, pos_unequip.result
            );
            assert_eq!(
                neg_unequip.result.as_bool(),
                Some(full),
                "ActivateUnequipButton({neg_id}) should match WeaponSlotFull({slot_num})"
            );
            assert_eq!(
                pos_unequip.result.as_bool(),
                Some(false),
                "ActivateUnequipButton({pos_id}) must be false (no backpack collision)"
            );
        }
    }
}
