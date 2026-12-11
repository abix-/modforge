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

mod common;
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
            let srs = find_instances(&api, "UnityEngine.UI.ScrollRect", true)
                .expect("walk ScrollRect");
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
            let tr = api.op("invoke_method", json!({"handle": ai_h, "method": "get_transform", "args": []}));
            let tr_h = handle_of(&tr.result).expect("allItems transform");
            let ch = api.op("invoke_method", json!({"handle": tr_h, "method": "GetChild", "args": [100]}));
            let ch_h = handle_of(&ch.result).expect("child[100]");
            let go = api.op("invoke_method", json!({"handle": ch_h, "method": "get_gameObject", "args": []}));
            let go_h = handle_of(&go.result).expect("child[100] go");
            let ty = api.op("invoke_static", json!({"class": "Il2CppSystem.Type", "method": "GetType", "args": ["ItemSlot, Assembly-CSharp"]}));
            let ty_h = handle_of(&ty.result).expect("ItemSlot type");
            let comp = api.op("invoke_method", json!({"handle": go_h, "method": "GetComponent", "args": [{"$handle": ty_h}]}));
            let comp_h = handle_of(&comp.result).expect("child[100] ItemSlot");
            let idx = api.op("invoke_method", json!({"handle": comp_h, "method": "get_index", "args": []}));
            println!("child[100] ItemSlot.get_index() = {}", idx.result);
            assert_eq!(idx.result.as_i64(), Some(100), "child[100] ItemSlot index mismatch");
        }
    }
}
