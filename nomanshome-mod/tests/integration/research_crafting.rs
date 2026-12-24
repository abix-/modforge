//! Live crafting recipe check against the player's current inventory.
//!
//! Read-only. Reads `Backpack.craftRecipes`, `Recipes.discoveredRecipes`,
//! and `Backpack.playerItems` (summing item amounts by `itemName`), then
//! prints every recipe with current ingredient counts, max craftable
//! count, and discovered status.
//!
//! ```text
//! k3sc cargo-lock test -p nomanshome-mod --test research_crafting -- --test-threads=1 --nocapture
//! ```
//!
//! SKIPs (prints why and passes) when the game is not running.

use crate::common;
use common::{api, count_of, find_instances, handle_of, ping_or_skip};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use unityforge::client::Api;

fn read_str(api: &Api<Value>, h: i64, field: &str) -> String {
    let r = api.op("read_field", json!({"handle": h, "field": field}));
    if let Some(s) = r.result.as_str() {
        return s.to_string();
    }
    if let Some(eh) = handle_of(&r.result) {
        api.op("release_handle", json!({"handle": eh}));
    }
    String::new()
}

#[test]
fn craftable_from_current_inventory() {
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

    // 1. All recipes
    let cr_v = api.op(
        "read_field",
        json!({"handle": bp_h, "field": "craftRecipes"}),
    );
    let cr_h = handle_of(&cr_v.result).expect("craftRecipes handle");
    let cr_n = count_of(&api, cr_h).expect("craftRecipes count");
    let mut recipes = Vec::with_capacity(cr_n as usize);
    for i in 0..cr_n {
        let it = api.op(
            "invoke_method",
            json!({"handle": cr_h, "method": "get_Item", "args": [i]}),
        );
        if let Some(rh) = handle_of(&it.result) {
            let r1 = read_str(&api, rh, "recipe1");
            let r2 = read_str(&api, rh, "recipe2");
            let res = read_str(&api, rh, "result");
            recipes.push((r1, r2, res));
            api.op("release_handle", json!({"handle": rh}));
        }
    }
    api.op("release_handle", json!({"handle": cr_h}));

    // 2. Carried item counts
    let pi_v = api.op(
        "read_field",
        json!({"handle": bp_h, "field": "playerItems"}),
    );
    let pi_h = handle_of(&pi_v.result).expect("playerItems handle");
    let pi_n = count_of(&api, pi_h).expect("playerItems count");
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    for i in 0..pi_n {
        let it = api.op(
            "invoke_method",
            json!({"handle": pi_h, "method": "get_Item", "args": [i]}),
        );
        if let Some(ih) = handle_of(&it.result) {
            let nm = read_str(&api, ih, "itemName");
            let amt = api
                .op("read_field", json!({"handle": ih, "field": "amount"}))
                .result
                .as_i64()
                .unwrap_or(1)
                .max(1);
            *counts.entry(nm).or_insert(0) += amt;
            api.op("release_handle", json!({"handle": ih}));
        }
    }
    api.op("release_handle", json!({"handle": pi_h}));

    // 3. Discovered recipes
    let mut discovered = BTreeSet::new();
    if let Ok(recs) = find_instances(&api, "Il2Cpp.Recipes", true)
        && let Some(rec_h) = recs.first().and_then(handle_of)
    {
        let dr_v = api.op(
            "read_field",
            json!({"handle": rec_h, "field": "discoveredRecipes"}),
        );
        if let Some(dr_h) = handle_of(&dr_v.result) {
            let dr_n = count_of(&api, dr_h).unwrap_or(0);
            for i in 0..dr_n {
                let it = api.op(
                    "invoke_method",
                    json!({"handle": dr_h, "method": "get_Item", "args": [i]}),
                );
                if let Some(s) = it.result.as_str() {
                    discovered.insert(s.to_string());
                }
            }
            api.op("release_handle", json!({"handle": dr_h}));
        }
    }

    println!(
        "\n=== Inventory: {pi_n} slots ({} unique types) | Discovered recipes: {} / {} ===",
        counts.len(),
        discovered.len(),
        recipes.len()
    );
    for (idx, (r1, r2, res)) in recipes.iter().enumerate() {
        let c1 = *counts.get(r1).unwrap_or(&0);
        let c2 = *counts.get(r2).unwrap_or(&0);
        let can = if r1 == r2 { c1 / 2 } else { c1.min(c2) };
        let status = if can > 0 {
            format!("CRAFTABLE x{can}")
        } else {
            "missing".to_string()
        };
        let disc = if discovered.contains(res) {
            "discovered"
        } else {
            "undiscovered"
        };
        println!("  [{idx:2}] {r1} ({c1}) + {r2} ({c2}) => {res:20} | {status:14} | {disc}");
    }

    assert!(!recipes.is_empty(), "expected at least one craft recipe");
}
