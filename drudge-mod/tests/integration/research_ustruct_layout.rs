//! Does the mod read DRUDGE's own objects, and is the UE 5.7 struct
//! layout right on its UE 5.8?
//!
//! The object list and names are proven by finding the engine's `Object`
//! and `Field` classes by name. PropertiesSize is proven by reading their
//! sizes, 0x28 and 0x30, which the engine fixes.

use crate::common::{api, ping_or_skip};
use modforge::client;
use serde_json::json;
use std::collections::HashMap;

const PROPERTIES_SIZE: usize = 0x58;

fn i32_at(b: &[u8], off: usize) -> i32 {
    i32::from_le_bytes(b[off..off + 4].try_into().unwrap())
}

#[test]
fn reads_the_games_classes() {
    let api = api();
    if ping_or_skip(&api).is_none() {
        return;
    }
    let r = api.op(
        "walk_class",
        json!({"class": "Class", "max": 20000, "include_cdo": false}),
    );
    let classes: HashMap<String, u64> = r
        .result
        .get("instances")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|i| {
            let addr = i.get("addr")?.as_str()?.trim_start_matches("0x");
            Some((
                i.get("name")?.as_str()?.to_string(),
                u64::from_str_radix(addr, 16).ok()?,
            ))
        })
        .collect();
    println!("classes seen: {}", classes.len());

    let read = |name: &str| {
        let addr = *classes
            .get(name)
            .unwrap_or_else(|| panic!("no class named {name} among {}", classes.len()));
        let b = client::read_bytes(&api, addr, 0, 0x100);
        assert_eq!(b.len(), 0x100, "{name} at {addr:#x} is not readable");
        b
    };
    let (object, field) = (read("Object"), read("Field"));
    for off in (0..0x100).step_by(4) {
        if i32_at(&object, off) == 0x28 && i32_at(&field, off) == 0x30 {
            println!("PropertiesSize fits at +{off:#x}");
        }
    }
    assert_eq!(i32_at(&object, PROPERTIES_SIZE), 0x28);
    assert_eq!(i32_at(&field, PROPERTIES_SIZE), 0x30);
}
