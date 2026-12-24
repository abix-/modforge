//! Research how item condition, degradation, jamming, and repair work in No Man's Home.
//!
//! Read-only. Inspects:
//! - `Backpack.baseItems`: all repair/applicable/cleaner items (`applicable`,
//!   `applyThreshold`, `conditionGain`, `attachmentType`, `canBeAttachedTo`)
//!   and all items with `showCondition == true`.
//! - `Backpack.craftRecipes`: checks for any repair/refurbish craft recipes.
//! - `Globals.difficulty` (`DifficultyData.equipmentDegredationFactor`).
//! - Live equipped gear (`Inventory.gasmask`, `armor`, `backpack`), carried
//!   `Backpack.playerItems`, live `WeaponBase` and `WeaponAttachment` instances.
//! - Full member layouts for `WeaponBase`, `WeaponAttachment`, `AttachmentType`,
//!   `DifficultyData`, and `CraftRecipe`.
//!
//! ```text
//! k3sc cargo-lock test -p nomanshome-mod --test research_condition -- --test-threads=1 --nocapture
//! ```
//!
//! SKIPs (prints why and passes) when the game is not running.

use crate::common;
use common::{api, count_of, find_instances, handle_of, ping_or_skip};
use serde_json::{Value, json};
use unityforge::client::{Api, assembly_members};

fn read_str_list(api: &Api<Value>, handle: i64) -> Vec<String> {
    let Some(n) = count_of(api, handle) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(n as usize);
    for i in 0..n {
        let item = api.op(
            "invoke_method",
            json!({"handle": handle, "method": "get_Item", "args": [i]}),
        );
        if let Some(s) = item.result.as_str() {
            out.push(s.to_string());
        } else if let Some(h) = handle_of(&item.result) {
            api.op("release_handle", json!({"handle": h}));
        }
    }
    out
}

fn read_field_str(api: &Api<Value>, h: i64, field: &str) -> String {
    let r = api.op("read_field", json!({"handle": h, "field": field}));
    if let Some(s) = r.result.as_str() {
        return s.to_string();
    }
    if let Some(eh) = handle_of(&r.result) {
        api.op("release_handle", json!({"handle": eh}));
    }
    String::new()
}

fn read_field_val(api: &Api<Value>, h: i64, field: &str) -> Value {
    let r = api.op("read_field", json!({"handle": h, "field": field}));
    r.result
}

#[test]
fn base_items_condition_and_repair() {
    let api = api();
    if ping_or_skip(&api).is_none() {
        return;
    }

    let bps = find_instances(&api, "Il2Cpp.Backpack", true).expect("walk Backpack");
    if bps.is_empty() {
        println!("no live Backpack instance (load a save first)");
        return;
    }
    let bp_h = handle_of(&bps[0]).expect("Backpack handle");

    let base_items_v = read_field_val(&api, bp_h, "baseItems");
    let base_h = handle_of(&base_items_v).expect("baseItems handle");
    let n = count_of(&api, base_h).expect("baseItems count");
    println!("\n=== Backpack.baseItems ({n} items) ===");

    let mut repair_items = Vec::new();
    let mut condition_items = Vec::new();

    for i in 0..n {
        let it = api.op(
            "invoke_method",
            json!({"handle": base_h, "method": "get_Item", "args": [i]}),
        );
        let Some(ih) = handle_of(&it.result) else {
            continue;
        };

        let name = read_field_str(&api, ih, "itemName");
        let desc = read_field_str(&api, ih, "description");
        let item_type = read_field_val(&api, ih, "itemType");
        let attach_type = read_field_val(&api, ih, "attachmentType");
        let applicable = read_field_val(&api, ih, "applicable")
            .as_bool()
            .unwrap_or(false);
        let apply_thresh = read_field_val(&api, ih, "applyThreshold")
            .as_f64()
            .unwrap_or(0.0);
        let cond_gain = read_field_val(&api, ih, "conditionGain")
            .as_i64()
            .unwrap_or(0);
        let default_cond = read_field_val(&api, ih, "condition")
            .as_f64()
            .unwrap_or(0.0);
        let show_cond = read_field_val(&api, ih, "showCondition")
            .as_bool()
            .unwrap_or(false);
        let price = read_field_val(&api, ih, "basePrice").as_i64().unwrap_or(0);

        let can_attach_v = read_field_val(&api, ih, "canBeAttachedTo");
        let can_attach = if let Some(ch) = handle_of(&can_attach_v) {
            let list = read_str_list(&api, ch);
            api.op("release_handle", json!({"handle": ch}));
            list
        } else {
            Vec::new()
        };

        let blob = format!("{} {}", name.to_lowercase(), desc.to_lowercase());
        let is_repair_kw = [
            "clean", "repair", "oil", "tape", "kit", "patch", "fix", "glue", "sew", "wipes",
            "polish", "solvent", "lubric", "brush",
        ]
        .iter()
        .any(|k| blob.contains(k));

        if applicable || cond_gain != 0 || is_repair_kw {
            repair_items.push(format!(
                "  {name:24} type={item_type} attachType={attach_type} applicable={applicable} thresh={apply_thresh:.1} gain={cond_gain} price={price} targets={can_attach:?}\n    desc: {}",
                desc.replace('\n', " ")
            ));
        }

        if show_cond {
            condition_items.push(format!(
                "  {name:24} type={item_type} attachType={attach_type} defaultCond={default_cond:.1} price={price}"
            ));
        }

        api.op("release_handle", json!({"handle": ih}));
    }
    api.op("release_handle", json!({"handle": base_h}));

    println!(
        "\n=== Repair / Applicable / Cleaner Items ({}) ===",
        repair_items.len()
    );
    for line in &repair_items {
        println!("{line}");
    }

    println!(
        "\n=== Items with showCondition=true ({}) ===",
        condition_items.len()
    );
    for line in &condition_items {
        println!("{line}");
    }

    // Craft recipes
    let recipes_v = read_field_val(&api, bp_h, "craftRecipes");
    if let Some(rh) = handle_of(&recipes_v) {
        let rn = count_of(&api, rh).unwrap_or(0);
        println!("\n=== Backpack.craftRecipes ({rn} recipes) ===");
        for i in 0..rn {
            let rec = api.op(
                "invoke_method",
                json!({"handle": rh, "method": "get_Item", "args": [i]}),
            );
            if let Some(rec_h) = handle_of(&rec.result) {
                let insp = api.op("inspect_object", json!({"handle": rec_h}));
                let fields = insp.result.get("fields").cloned().unwrap_or(Value::Null);
                println!("  [{i:2}] {fields}");
                api.op("release_handle", json!({"handle": rec_h}));
            }
        }
        api.op("release_handle", json!({"handle": rh}));
    }
}

#[test]
fn live_equipment_and_difficulty() {
    let api = api();
    if ping_or_skip(&api).is_none() {
        return;
    }

    // 1. Globals.difficulty (DifficultyData)
    let globals = find_instances(&api, "Il2Cpp.Globals", true).expect("walk Globals");
    if let Some(g_h) = globals.first().and_then(handle_of) {
        let diff_v = read_field_val(&api, g_h, "difficulty");
        if let Some(dh) = handle_of(&diff_v) {
            let insp = api.op("inspect_object", json!({"handle": dh}));
            println!("\n=== Globals.difficulty (DifficultyData) ===");
            if let Some(fields) = insp.result.get("fields").and_then(Value::as_object) {
                for (k, v) in fields {
                    println!("  {k}: {v}");
                }
            }
            api.op("release_handle", json!({"handle": dh}));
        }
    }

    // 2. Equipped gear on Inventory
    let invs = find_instances(&api, "Il2Cpp.Inventory", true).expect("walk Inventory");
    if let Some(inv_h) = invs.first().and_then(handle_of) {
        println!("\n=== Inventory equipped special slots ===");
        for slot in ["gasmask", "armor", "backpack"] {
            let v = read_field_val(&api, inv_h, slot);
            if let Some(sh) = handle_of(&v) {
                let nm = read_field_str(&api, sh, "itemName");
                let cond = read_field_val(&api, sh, "condition");
                let amt = read_field_val(&api, sh, "amount");
                println!("  {slot:10}: item={nm:?} condition={cond} amount={amt}");
                api.op("release_handle", json!({"handle": sh}));
            } else {
                println!("  {slot:10}: None");
            }
        }
    }

    // 3. Carried items in Backpack.playerItems
    let bps = find_instances(&api, "Il2Cpp.Backpack", true).expect("walk Backpack");
    if let Some(bp_h) = bps.first().and_then(handle_of) {
        let pi_v = read_field_val(&api, bp_h, "playerItems");
        if let Some(pih) = handle_of(&pi_v) {
            let n = count_of(&api, pih).unwrap_or(0);
            println!(
                "\n=== Backpack.playerItems ({n} carried) — items with condition or attachments ==="
            );
            for i in 0..n {
                let it = api.op(
                    "invoke_method",
                    json!({"handle": pih, "method": "get_Item", "args": [i]}),
                );
                let Some(ih) = handle_of(&it.result) else {
                    continue;
                };
                let nm = read_field_str(&api, ih, "itemName");
                let cond = read_field_val(&api, ih, "condition")
                    .as_f64()
                    .unwrap_or(0.0);
                let amt = read_field_val(&api, ih, "amount").as_i64().unwrap_or(0);
                let att_v = read_field_val(&api, ih, "attached");
                let mut att_summary = Vec::new();
                if let Some(ah) = handle_of(&att_v) {
                    let an = count_of(&api, ah).unwrap_or(0);
                    for j in 0..an {
                        let a = api.op(
                            "invoke_method",
                            json!({"handle": ah, "method": "get_Item", "args": [j]}),
                        );
                        if let Some(a_h) = handle_of(&a.result) {
                            let anm = read_field_str(&api, a_h, "itemName");
                            let acond = read_field_val(&api, a_h, "condition");
                            att_summary.push(format!("{anm}(cond={acond})"));
                            api.op("release_handle", json!({"handle": a_h}));
                        }
                    }
                    api.op("release_handle", json!({"handle": ah}));
                }
                if cond > 0.0 || !att_summary.is_empty() {
                    println!(
                        "  [{i:2}] {nm:24} cond={cond:6.2} amt={amt} attached={att_summary:?}"
                    );
                }
                api.op("release_handle", json!({"handle": ih}));
            }
            api.op("release_handle", json!({"handle": pih}));
        }
    }

    // 4. Live WeaponBase & WeaponAttachment instances
    if let Ok(weapons) = find_instances(&api, "Il2Cpp.WeaponBase", true) {
        println!("\n=== Live WeaponBase instances ({}) ===", weapons.len());
        for w in &weapons {
            let Some(wh) = handle_of(w) else { continue };
            let nm = w.get("name").and_then(Value::as_str).unwrap_or("?");
            let cond = read_field_val(&api, wh, "condition");
            let jammed = read_field_val(&api, wh, "jammed");
            println!("  {nm:30} condition={cond} jammed={jammed}");
            api.op("release_handle", json!({"handle": wh}));
        }
    }

    if let Ok(atts) = find_instances(&api, "Il2Cpp.WeaponAttachment", true) {
        println!("\n=== Live WeaponAttachment instances ({}) ===", atts.len());
        for a in atts.iter().take(20) {
            let Some(ah) = handle_of(a) else { continue };
            let nm = a.get("name").and_then(Value::as_str).unwrap_or("?");
            let cond = read_field_val(&api, ah, "condition");
            println!("  {nm:30} condition={cond}");
            api.op("release_handle", json!({"handle": ah}));
        }
    }

    // 5. Relevant Assembly-CSharp class layouts
    if let Some(text) = assembly_members(&api, "Assembly-CSharp") {
        let wanted = [
            "class AttachmentType ",
            "class CraftRecipe ",
            "class DifficultyData ",
            "class WeaponBase ",
            "class WeaponAttachment ",
        ];
        println!("\n=== Key Class Layouts ===");
        let mut printing = false;
        for line in text.lines() {
            if line.starts_with("class ") {
                printing = wanted.iter().any(|w| line.starts_with(w));
            }
            if printing {
                println!("{line}");
            }
        }
    }
}
