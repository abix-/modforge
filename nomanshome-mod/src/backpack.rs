//! Multiplier-based backpack/inventory expansion for No Man's Home.
//!
//! Vanilla limits (measured live on Unity 2022.3.62f2 IL2CPP):
//! - `Backpack.backpackLimit` = 25 (no backpack equipped, 5x5 grid)
//! - `Backpack.backpackLimitMax` = 30 (backpack equipped, 5x6 grid)
//!
//! At `10x` (default): 250 base slots, 300 max slots. Because the
//! player inventory panel has no `ScrollRect` (`500 x 600 px` grid
//! area inside a `500 x 775 px` panel on a 1080p canvas), we wrap
//! `Inventory.allItems` (`itemsContainer`) in a `500 x 600`
//! `ScrollRect` + `RectMask2D` viewport while keeping vanilla
//! `100 x 100` slot cells crisp and legible.

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::Duration;

use modforge::ops::{OP_REGISTRY, OpDef};
use serde_json::{Value as Json, json};
use unityforge::hook::{HOOK_REGISTRY, HookCtx, patch_postfix, patch_prefix, patch_prefix_ctx};
use unityforge::main_thread_queue::MAIN_QUEUE;
use unityforge::mono::{
    LogLevel, MonoObject, MonoType, invoke_static, json_handle, log, owned_object,
};

use crate::settings;

pub const DEFAULT_MULTIPLIER: i32 = 10;
const MIN_MULTIPLIER: i32 = 1;
const MAX_MULTIPLIER: i32 = 50;

const VANILLA_BASE_LIMIT: i32 = 25;
const VANILLA_MAX_LIMIT: i32 = 30;

const VIEWPORT_NAME: &str = "ModforgeScrollViewport";
const SCROLLBAR_NAME: &str = "ModforgeScrollbar";
const VIEWPORT_WIDTH: f32 = 500.0;
const VIEWPORT_HEIGHT: f32 = 600.0;
const SCROLLBAR_WIDTH: f32 = 16.0;
// InputSystemUIInputModule.m_ScrollDeltaPerTick = 6.0 -> 20.0 * 6.0 = 120 px/click (~1.2 rows).
const SCROLL_SENSITIVITY: f32 = 20.0;
const WHEEL_PIXELS_PER_NOTCH: f32 = 200.0;

struct ScrollHandles {
    viewport_go: MonoObject,
    viewport_rt: MonoObject,
    scroll_rect: MonoObject,
    content_tr: MonoObject,
}

static SCROLL_HANDLES: Mutex<Option<ScrollHandles>> = Mutex::new(None);

static MULTIPLIER: AtomicI32 = AtomicI32::new(DEFAULT_MULTIPLIER);
static INV_HANDLE: AtomicI32 = AtomicI32::new(0);
static IN_APPLY: AtomicBool = AtomicBool::new(false);
static IN_ENABLE_HIDE: AtomicBool = AtomicBool::new(false);
static IN_UI_SYNC: AtomicBool = AtomicBool::new(false);
static INITIAL_TICK_APPLIED: AtomicBool = AtomicBool::new(false);

fn current_multiplier() -> i32 {
    MULTIPLIER
        .load(Ordering::Acquire)
        .clamp(MIN_MULTIPLIER, MAX_MULTIPLIER)
}

fn find_first_instance(class: &str) -> Option<MonoObject> {
    let ty = MonoType::find(class)?;
    let list = ty.walk(true).ok()?;
    let instances = list
        .get("instances")
        .and_then(Json::as_array)
        .or_else(|| list.as_array())?;
    let mut first: Option<MonoObject> = None;
    for item in instances {
        let Some(h) = json_handle(item) else {
            continue;
        };
        let obj = owned_object(h);
        if first.is_none() {
            first = Some(obj);
        }
        // Extra instances drop immediately, releasing their handles.
    }
    first
}

fn find_inventory() -> Option<MonoObject> {
    find_first_instance("Il2Cpp.Inventory")
}

fn find_backpack() -> Option<MonoObject> {
    find_first_instance("Il2Cpp.Backpack")
}

fn is_backpack_equipped(inv: Option<&MonoObject>) -> bool {
    inv.and_then(|i| i.invoke("BackpackEquipped", &json!([])).ok())
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

fn apply_limits(multiplier: i32, inv: Option<&MonoObject>) -> Result<(i32, i32), String> {
    let mult = multiplier.clamp(MIN_MULTIPLIER, MAX_MULTIPLIER);
    let target_max = VANILLA_MAX_LIMIT * mult;
    let target_base = VANILLA_BASE_LIMIT * mult;
    let target_limit = if is_backpack_equipped(inv) {
        target_max
    } else {
        target_base
    };

    invoke_static(
        "Il2Cpp.Backpack",
        "set_backpackLimitMax",
        &json!([target_max]),
    )?;
    invoke_static(
        "Il2Cpp.Backpack",
        "set_backpackLimit",
        &json!([target_limit]),
    )?;
    Ok((target_limit, target_max))
}

fn get_il2cpp_type(assembly_qualified_name: &str) -> Result<MonoObject, String> {
    let val = invoke_static(
        "Il2CppSystem.Type",
        "GetType",
        &json!([assembly_qualified_name]),
    )?;
    let h = json_handle(&val).ok_or_else(|| {
        format!("Il2CppSystem.Type.GetType('{assembly_qualified_name}') returned {val}")
    })?;
    Ok(owned_object(h))
}

fn read_vec2_json(obj: &MonoObject, getter: &str, default: (f32, f32)) -> Json {
    let (x, y) = obj
        .invoke(getter, &json!([]))
        .ok()
        .and_then(|v| unityforge::mono::unity_xy(&v))
        .unwrap_or(default);
    json!({"x": x, "y": y})
}

fn cache_scroll_handles(vp_go: &MonoObject, scroll: &MonoObject) {
    let Ok(tr_val) = vp_go.invoke("get_transform", &json!([])) else {
        return;
    };
    let Some(tr_h) = json_handle(&tr_val) else {
        return;
    };
    let Ok(content_val) = scroll.invoke("get_content", &json!([])) else {
        return;
    };
    let Some(content_h) = json_handle(&content_val) else {
        return;
    };
    let Ok(scroll_type) = get_il2cpp_type("UnityEngine.UI.ScrollRect, UnityEngine.UI") else {
        return;
    };
    let Ok(go_val) = owned_object(tr_h).invoke("get_gameObject", &json!([])) else {
        return;
    };
    let Some(go_h) = json_handle(&go_val) else {
        return;
    };
    let vp_go_owned = owned_object(go_h);
    let Ok(tr2_val) = vp_go_owned.invoke("get_transform", &json!([])) else {
        return;
    };
    let Some(tr2_h) = json_handle(&tr2_val) else {
        return;
    };
    let Ok(sr_val) = vp_go_owned.invoke(
        "GetComponent",
        &json!([{"$handle": scroll_type.handle().0}]),
    ) else {
        return;
    };
    let Some(sr_h) = json_handle(&sr_val) else {
        return;
    };
    if let Ok(mut guard) = SCROLL_HANDLES.lock() {
        *guard = Some(ScrollHandles {
            viewport_go: vp_go_owned,
            viewport_rt: owned_object(tr2_h),
            scroll_rect: owned_object(sr_h),
            content_tr: owned_object(content_h),
        });
    }
}

pub fn shutdown() {
    if let Some(inv) = find_inventory() {
        crate::slot_remap::restore_live_slots(&inv);
    }
    if let Ok(mut guard) = SCROLL_HANDLES.lock() {
        *guard = None;
    }
}

fn ensure_scrollbar_and_sensitivity(viewport_tr: &MonoObject) -> Result<(), String> {
    let vp_go_val = viewport_tr.invoke("get_gameObject", &json!([]))?;
    let vp_go_h = json_handle(&vp_go_val).ok_or("viewport has no gameObject")?;
    let vp_go = owned_object(vp_go_h);

    let scroll_type = get_il2cpp_type("UnityEngine.UI.ScrollRect, UnityEngine.UI")?;
    let scroll_val = vp_go.invoke(
        "GetComponent",
        &json!([{"$handle": scroll_type.handle().0}]),
    )?;
    let scroll_h = json_handle(&scroll_val).ok_or("viewport has no ScrollRect")?;
    let scroll = owned_object(scroll_h);

    // UIThemeManager.Apply() resets all ScrollRects to scrollSens=0.1; keep ours snappy.
    let _ = scroll.invoke("set_scrollSensitivity", &json!([SCROLL_SENSITIVITY]));

    if let Ok(existing) = scroll.invoke("get_verticalScrollbar", &json!([]))
        && let Some(h) = json_handle(&existing)
    {
        let _ = owned_object(h);
        cache_scroll_handles(&vp_go, &scroll);
        return Ok(());
    }

    let inv_panel_val = viewport_tr.invoke("get_parent", &json!([]))?;
    let inv_panel_h = json_handle(&inv_panel_val).ok_or("viewport has no parent")?;
    let inv_panel_tr = owned_object(inv_panel_h);

    let rt_type = get_il2cpp_type("UnityEngine.RectTransform, UnityEngine.CoreModule")?;
    let img_type = get_il2cpp_type("UnityEngine.UI.Image, UnityEngine.UI")?;
    let sb_type = get_il2cpp_type("UnityEngine.UI.Scrollbar, UnityEngine.UI")?;

    // Track object (sibling of ModforgeScrollViewport, outside RectMask2D).
    let sb_go_val = invoke_static(
        "Unityforge.Shim.Il2CppBridge",
        "NewObject",
        &json!(["UnityEngine.GameObject", format!("[\"{SCROLLBAR_NAME}\"]")]),
    )?;
    let sb_go_h = json_handle(&sb_go_val)
        .ok_or_else(|| format!("NewObject({SCROLLBAR_NAME}) returned {sb_go_val}"))?;
    let sb_go = owned_object(sb_go_h);

    let sb_rt_val = sb_go.invoke("AddComponent", &json!([{"$handle": rt_type.handle().0}]))?;
    let sb_rt_h = json_handle(&sb_rt_val).ok_or("Scrollbar RectTransform failed")?;
    let sb_rt = owned_object(sb_rt_h);

    let track_img_val = sb_go.invoke("AddComponent", &json!([{"$handle": img_type.handle().0}]))?;
    if let Some(h) = json_handle(&track_img_val) {
        let track_img = owned_object(h);
        let _ = track_img.invoke(
            "set_color",
            &json!([{"r": 0.12, "g": 0.12, "b": 0.12, "a": 0.85}]),
        );
        let _ = track_img.invoke("set_raycastTarget", &json!([true]));
    }

    let sb_val = sb_go.invoke("AddComponent", &json!([{"$handle": sb_type.handle().0}]))?;
    let sb_h = json_handle(&sb_val).ok_or("AddComponent(Scrollbar) failed")?;
    let sb = owned_object(sb_h);

    sb_rt.invoke(
        "SetParent",
        &json!([{"$handle": inv_panel_tr.handle().0}, false]),
    )?;
    let top_right = json!({"x": 1.0, "y": 1.0});
    let _ = sb_rt.invoke("set_anchorMin", &json!([top_right]));
    let _ = sb_rt.invoke("set_anchorMax", &json!([top_right]));
    let _ = sb_rt.invoke("set_pivot", &json!([{"x": 0.0, "y": 1.0}]));
    let _ = sb_rt.invoke("set_anchoredPosition", &json!([{"x": 6.0, "y": 0.0}]));
    let _ = sb_rt.invoke(
        "set_sizeDelta",
        &json!([{"x": SCROLLBAR_WIDTH, "y": VIEWPORT_HEIGHT}]),
    );

    // SlidingArea child.
    let area_go_val = invoke_static(
        "Unityforge.Shim.Il2CppBridge",
        "NewObject",
        &json!(["UnityEngine.GameObject", "[\"SlidingArea\"]"]),
    )?;
    let area_go_h = json_handle(&area_go_val).ok_or("NewObject(SlidingArea) failed")?;
    let area_go = owned_object(area_go_h);
    let area_rt_val = area_go.invoke("AddComponent", &json!([{"$handle": rt_type.handle().0}]))?;
    let area_rt_h = json_handle(&area_rt_val).ok_or("SlidingArea RectTransform failed")?;
    let area_rt = owned_object(area_rt_h);
    area_rt.invoke("SetParent", &json!([{"$handle": sb_rt.handle().0}, false]))?;
    let _ = area_rt.invoke("set_anchorMin", &json!([{"x": 0.0, "y": 0.0}]));
    let _ = area_rt.invoke("set_anchorMax", &json!([{"x": 1.0, "y": 1.0}]));
    let _ = area_rt.invoke("set_pivot", &json!([{"x": 0.5, "y": 0.5}]));
    let _ = area_rt.invoke("set_sizeDelta", &json!([{"x": -4.0, "y": -4.0}]));
    let _ = area_rt.invoke("set_anchoredPosition", &json!([{"x": 0.0, "y": 0.0}]));

    // Handle child.
    let handle_go_val = invoke_static(
        "Unityforge.Shim.Il2CppBridge",
        "NewObject",
        &json!(["UnityEngine.GameObject", "[\"Handle\"]"]),
    )?;
    let handle_go_h = json_handle(&handle_go_val).ok_or("NewObject(Handle) failed")?;
    let handle_go = owned_object(handle_go_h);
    let handle_rt_val =
        handle_go.invoke("AddComponent", &json!([{"$handle": rt_type.handle().0}]))?;
    let handle_rt_h = json_handle(&handle_rt_val).ok_or("Handle RectTransform failed")?;
    let handle_rt = owned_object(handle_rt_h);
    let handle_img_val =
        handle_go.invoke("AddComponent", &json!([{"$handle": img_type.handle().0}]))?;
    let handle_img_h = json_handle(&handle_img_val).ok_or("Handle Image failed")?;
    let handle_img = owned_object(handle_img_h);
    let _ = handle_img.invoke(
        "set_color",
        &json!([{"r": 0.80, "g": 0.80, "b": 0.80, "a": 0.95}]),
    );
    let _ = handle_img.invoke("set_raycastTarget", &json!([true]));
    handle_rt.invoke(
        "SetParent",
        &json!([{"$handle": area_rt.handle().0}, false]),
    )?;
    let _ = handle_rt.invoke("set_sizeDelta", &json!([{"x": 0.0, "y": 0.0}]));
    let _ = handle_rt.invoke("set_anchoredPosition", &json!([{"x": 0.0, "y": 0.0}]));

    sb.invoke(
        "set_handleRect",
        &json!([{"$handle": handle_rt.handle().0}]),
    )?;
    sb.invoke(
        "set_targetGraphic",
        &json!([{"$handle": handle_img.handle().0}]),
    )?;
    let _ = sb.invoke("set_direction", &json!([2])); // BottomToTop (1.0 = top, 0.0 = bottom)

    scroll.invoke(
        "set_verticalScrollbar",
        &json!([{"$handle": sb.handle().0}]),
    )?;
    let _ = scroll.invoke("set_verticalScrollbarVisibility", &json!([0])); // Permanent
    let _ = scroll.invoke("set_verticalNormalizedPosition", &json!([1.0]));

    cache_scroll_handles(&vp_go, &scroll);

    log(
        LogLevel::Info,
        &format!(
            "nomanshome-mod: installed vertical Scrollbar (sensitivity={SCROLL_SENSITIVITY:.1})"
        ),
    );
    Ok(())
}

fn ensure_scroll_viewport(all_items_tr: &MonoObject) -> Result<bool, String> {
    let parent_val = all_items_tr.invoke("get_parent", &json!([]))?;
    let parent_h = json_handle(&parent_val).ok_or("itemsContainer has no parent")?;
    let parent_tr = owned_object(parent_h);
    let parent_name = parent_tr
        .invoke("get_name", &json!([]))
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default();
    if parent_name == VIEWPORT_NAME {
        if let Err(e) = ensure_scrollbar_and_sensitivity(&parent_tr) {
            log(
                LogLevel::Warn,
                &format!("nomanshome-mod: scrollbar/sensitivity setup failed: {e}"),
            );
        }
        return Ok(true);
    }

    let sib_idx = all_items_tr
        .invoke("GetSiblingIndex", &json!([]))
        .ok()
        .and_then(|v| v.as_i64())
        .unwrap_or(0) as i32;

    let anchor_min = read_vec2_json(all_items_tr, "get_anchorMin", (0.5, 1.0));
    let anchor_max = read_vec2_json(all_items_tr, "get_anchorMax", (0.5, 1.0));
    let pivot = read_vec2_json(all_items_tr, "get_pivot", (0.5, 1.0));
    let anchored_pos = read_vec2_json(all_items_tr, "get_anchoredPosition", (0.0, 0.0));

    let rt_type = get_il2cpp_type("UnityEngine.RectTransform, UnityEngine.CoreModule")?;
    let img_type = get_il2cpp_type("UnityEngine.UI.Image, UnityEngine.UI")?;
    let mask_type = get_il2cpp_type("UnityEngine.UI.RectMask2D, UnityEngine.UI")?;
    let scroll_type = get_il2cpp_type("UnityEngine.UI.ScrollRect, UnityEngine.UI")?;

    let viewport_go_val = invoke_static(
        "Unityforge.Shim.Il2CppBridge",
        "NewObject",
        &json!(["UnityEngine.GameObject", "[\"ModforgeScrollViewport\"]"]),
    )?;
    let viewport_go_h = json_handle(&viewport_go_val)
        .ok_or_else(|| format!("NewObject(GameObject) returned {viewport_go_val}"))?;
    let viewport_go = owned_object(viewport_go_h);

    let vp_rt_val =
        viewport_go.invoke("AddComponent", &json!([{"$handle": rt_type.handle().0}]))?;
    let vp_rt_h = json_handle(&vp_rt_val)
        .ok_or_else(|| format!("AddComponent(RectTransform) returned {vp_rt_val}"))?;
    let vp_rt = owned_object(vp_rt_h);

    let img_val = viewport_go.invoke("AddComponent", &json!([{"$handle": img_type.handle().0}]))?;
    if let Some(img_h) = json_handle(&img_val) {
        let img = owned_object(img_h);
        let _ = img.invoke(
            "set_color",
            &json!([{"r": 0.0, "g": 0.0, "b": 0.0, "a": 0.0}]),
        );
        let _ = img.invoke("set_raycastTarget", &json!([true]));
    }

    let _mask = viewport_go.invoke("AddComponent", &json!([{"$handle": mask_type.handle().0}]))?;

    let scroll_val = viewport_go.invoke(
        "AddComponent",
        &json!([{"$handle": scroll_type.handle().0}]),
    )?;
    let scroll_h = json_handle(&scroll_val)
        .ok_or_else(|| format!("AddComponent(ScrollRect) returned {scroll_val}"))?;
    let scroll = owned_object(scroll_h);

    // Insert viewport in itemsContainer's old slot under playerinv/inventory.
    vp_rt.invoke(
        "SetParent",
        &json!([{"$handle": parent_tr.handle().0}, false]),
    )?;
    let _ = vp_rt.invoke("SetSiblingIndex", &json!([sib_idx]));
    let _ = vp_rt.invoke("set_anchorMin", &json!([anchor_min]));
    let _ = vp_rt.invoke("set_anchorMax", &json!([anchor_max]));
    let _ = vp_rt.invoke("set_pivot", &json!([pivot]));
    let _ = vp_rt.invoke("set_anchoredPosition", &json!([anchored_pos]));
    vp_rt.invoke(
        "set_sizeDelta",
        &json!([{"x": VIEWPORT_WIDTH, "y": VIEWPORT_HEIGHT}]),
    )?;

    // Reparent itemsContainer as the ScrollRect content, pinned to top-center.
    all_items_tr.invoke("SetParent", &json!([{"$handle": vp_rt.handle().0}, false]))?;
    let top_center = json!({"x": 0.5, "y": 1.0});
    let _ = all_items_tr.invoke("set_anchorMin", &json!([top_center]));
    let _ = all_items_tr.invoke("set_anchorMax", &json!([top_center]));
    let _ = all_items_tr.invoke("set_pivot", &json!([top_center]));
    let _ = all_items_tr.invoke("set_anchoredPosition", &json!([{"x": 0.0, "y": 0.0}]));

    // Wire ScrollRect.
    scroll.invoke(
        "set_content",
        &json!([{"$handle": all_items_tr.handle().0}]),
    )?;
    scroll.invoke("set_viewport", &json!([{"$handle": vp_rt.handle().0}]))?;
    let _ = scroll.invoke("set_vertical", &json!([true]));
    let _ = scroll.invoke("set_horizontal", &json!([false]));
    let _ = scroll.invoke("set_movementType", &json!([2])); // Clamped
    let _ = scroll.invoke("set_inertia", &json!([true]));
    let _ = scroll.invoke("set_scrollSensitivity", &json!([SCROLL_SENSITIVITY]));
    let _ = scroll.invoke("set_verticalNormalizedPosition", &json!([1.0]));

    if let Err(e) = ensure_scrollbar_and_sensitivity(&vp_rt) {
        log(
            LogLevel::Warn,
            &format!("nomanshome-mod: scrollbar setup failed: {e}"),
        );
    }

    log(
        LogLevel::Info,
        &format!(
            "nomanshome-mod: installed {VIEWPORT_WIDTH:.0}x{VIEWPORT_HEIGHT:.0} ScrollRect viewport on itemsContainer"
        ),
    );
    Ok(true)
}

fn count_active_children(tr: &MonoObject, child_count: i32) -> i32 {
    let mut active = 0;
    for i in 0..child_count {
        let Ok(ch_val) = tr.invoke("GetChild", &json!([i])) else {
            continue;
        };
        let Some(ch_h) = json_handle(&ch_val) else {
            continue;
        };
        let ch = owned_object(ch_h);
        let Ok(go_val) = ch.invoke("get_gameObject", &json!([])) else {
            continue;
        };
        let Some(go_h) = json_handle(&go_val) else {
            continue;
        };
        let go = owned_object(go_h);
        if go
            .invoke("get_activeSelf", &json!([]))
            .ok()
            .and_then(|v| v.as_bool())
            == Some(true)
        {
            active += 1;
        }
    }
    active
}

fn force_active_slots(tr: &MonoObject, child_count: i32, target_limit: i32) -> i32 {
    let mut active = 0;
    for i in 0..child_count {
        let Ok(ch_val) = tr.invoke("GetChild", &json!([i])) else {
            continue;
        };
        let Some(ch_h) = json_handle(&ch_val) else {
            continue;
        };
        let ch = owned_object(ch_h);
        let Ok(go_val) = ch.invoke("get_gameObject", &json!([])) else {
            continue;
        };
        let Some(go_h) = json_handle(&go_val) else {
            continue;
        };
        let go = owned_object(go_h);
        let should_be_active = i < target_limit;
        let _ = go.invoke("SetActive", &json!([should_be_active]));
        if should_be_active {
            active += 1;
        }
    }
    active
}

fn rebuild_layout(tr: &MonoObject) {
    let _ = invoke_static(
        "UnityEngine.UI.LayoutRebuilder",
        "ForceRebuildLayoutImmediate",
        &json!([{"$handle": tr.handle().0}]),
    );
}

/// Returns `true` when `Inventory.itemSlot` is null or has already been
/// destroyed (`m_CachedPtr == 0`, so `get_name` throws). The game destroys
/// `itemSlot` at the end of `AddInventoryItemSlots()`.
fn is_item_slot_destroyed(inv: &MonoObject) -> bool {
    let Ok(val) = inv.read_field("itemSlot") else {
        return true;
    };
    let Some(h) = json_handle(&val) else {
        return true;
    };
    let obj = owned_object(h);
    obj.invoke("get_name", &json!([])).is_err()
}

fn read_slot_index(tr: &MonoObject, idx: i32, item_slot_type: &MonoObject) -> Option<i32> {
    let ch_h = json_handle(&tr.invoke("GetChild", &json!([idx])).ok()?)?;
    let ch = owned_object(ch_h);
    let go_h = json_handle(&ch.invoke("get_gameObject", &json!([])).ok()?)?;
    let go = owned_object(go_h);
    let comp_h = json_handle(
        &go.invoke(
            "GetComponent",
            &json!([{"$handle": item_slot_type.handle().0}]),
        )
        .ok()?,
    )?;
    let slot = owned_object(comp_h);
    slot.read_field("_index").ok()?.as_i64().map(|v| v as i32)
}

/// Ensures every child `ItemSlot` in `0..child_count` has `_index == sibling_index`.
/// Fast-paths if the last child and index 25 already match.
fn repair_slot_indices(all_items_tr: &MonoObject, child_count: i32) {
    if child_count <= 0 {
        return;
    }
    let Ok(item_slot_type) = get_il2cpp_type("ItemSlot, Assembly-CSharp") else {
        return;
    };
    let last_ok =
        read_slot_index(all_items_tr, child_count - 1, &item_slot_type) == Some(child_count - 1);
    let mid_ok =
        child_count <= 25 || read_slot_index(all_items_tr, 25, &item_slot_type) == Some(25);
    if last_ok && mid_ok {
        return;
    }
    for i in 0..child_count {
        let Ok(ch_val) = all_items_tr.invoke("GetChild", &json!([i])) else {
            continue;
        };
        let Some(ch_h) = json_handle(&ch_val) else {
            continue;
        };
        let ch = owned_object(ch_h);
        let Ok(go_val) = ch.invoke("get_gameObject", &json!([])) else {
            continue;
        };
        let Some(go_h) = json_handle(&go_val) else {
            continue;
        };
        let go = owned_object(go_h);
        if let Ok(comp_val) = go.invoke(
            "GetComponent",
            &json!([{"$handle": item_slot_type.handle().0}]),
        ) && let Some(comp_h) = json_handle(&comp_val)
        {
            let slot = owned_object(comp_h);
            let _ = slot.write_field("_index", &json!(i));
        }
    }
    log(
        LogLevel::Info,
        &format!("nomanshome-mod: repaired ItemSlot._index for 0..{child_count}"),
    );
}

fn ensure_slots_present(
    inv: &MonoObject,
    all_items_tr: &MonoObject,
    target_max: i32,
) -> Result<i32, String> {
    let mut child_count = all_items_tr
        .invoke("get_childCount", &json!([]))?
        .as_i64()
        .unwrap_or(0) as i32;

    // If the template itemSlot is still alive (pending end-of-frame Destroy)
    // and sitting inside allItems, subtract 1 so we don't under-spawn by 1.
    let pending_template = if !is_item_slot_destroyed(inv) && child_count > 1 {
        1
    } else {
        0
    };
    let effective_count = child_count - pending_template;

    if effective_count < target_max {
        let template = if child_count > 0 {
            let last_tr_val = all_items_tr.invoke("GetChild", &json!([child_count - 1]))?;
            let last_tr_h = json_handle(&last_tr_val).ok_or("allItems last child has no handle")?;
            let last_tr = owned_object(last_tr_h);
            let last_go_val = last_tr.invoke("get_gameObject", &json!([]))?;
            let last_go_h =
                json_handle(&last_go_val).ok_or("allItems last child gameObject has no handle")?;
            owned_object(last_go_h)
        } else {
            let prefab_val = inv.read_field("itemSlot")?;
            let prefab_h = json_handle(&prefab_val).ok_or("Inventory.itemSlot has no handle")?;
            owned_object(prefab_h)
        };
        let item_slot_type = get_il2cpp_type("ItemSlot, Assembly-CSharp").ok();
        let to_spawn = target_max - effective_count;
        for offset in 0..to_spawn {
            let spawned = invoke_static(
                "UnityEngine.Object",
                "Instantiate",
                &json!([{"$handle": template.handle().0}]),
            )?;
            if let Some(h) = json_handle(&spawned) {
                let clone = owned_object(h);
                let _ = clone.invoke("SetActive", &json!([true]));
                let tr_val = clone.invoke("get_transform", &json!([]))?;
                if let Some(clone_tr_h) = json_handle(&tr_val) {
                    let clone_tr = owned_object(clone_tr_h);
                    let _ = clone_tr.invoke("set_name", &json!(["item(Clone)"]));
                    clone_tr.invoke(
                        "SetParent",
                        &json!([{"$handle": all_items_tr.handle().0}, false]),
                    )?;
                }
                if let Some(ref ty) = item_slot_type
                    && let Ok(comp_val) =
                        clone.invoke("GetComponent", &json!([{"$handle": ty.handle().0}]))
                    && let Some(comp_h) = json_handle(&comp_val)
                {
                    let slot = owned_object(comp_h);
                    let new_idx = effective_count + offset;
                    let _ = slot.write_field("_index", &json!(new_idx));
                }
            }
        }
        child_count = all_items_tr
            .invoke("get_childCount", &json!([]))?
            .as_i64()
            .unwrap_or(child_count as i64) as i32;
        log(
            LogLevel::Info,
            &format!("nomanshome-mod: spawned {to_spawn} extra ItemSlot(s) (total={child_count})"),
        );
    }

    if pending_template == 0 {
        repair_slot_indices(all_items_tr, child_count);
    }

    Ok(child_count)
}

fn ensure_ui_slots_and_scroll(
    inv: &MonoObject,
    target_limit: i32,
    target_max: i32,
) -> Result<(i32, i32, bool), String> {
    let all_items_val = inv.read_field("allItems")?;
    let all_items_h = json_handle(&all_items_val).ok_or("Inventory.allItems has no handle")?;
    let all_items = owned_object(all_items_h);

    let tr_val = all_items.invoke("get_transform", &json!([]))?;
    let tr_h = json_handle(&tr_val).ok_or("allItems.transform has no handle")?;
    let all_items_tr = owned_object(tr_h);

    let child_count = ensure_slots_present(inv, &all_items_tr, target_max)?;

    let scroll_installed = if target_max > VANILLA_MAX_LIMIT {
        match ensure_scroll_viewport(&all_items_tr) {
            Ok(v) => v,
            Err(e) => {
                log(
                    LogLevel::Warn,
                    &format!("nomanshome-mod: scroll viewport setup failed: {e}"),
                );
                false
            }
        }
    } else {
        false
    };

    if let Err(e) = inv.invoke("EnableOrHideBackpackSlots", &json!([])) {
        log(
            LogLevel::Warn,
            &format!("nomanshome-mod: EnableOrHideBackpackSlots failed: {e}"),
        );
    }
    if find_backpack().is_some()
        && let Err(e) = inv.invoke("UpdateInventory", &json!([]))
    {
        log(
            LogLevel::Warn,
            &format!("nomanshome-mod: UpdateInventory failed: {e}"),
        );
    }

    let mut active_count = count_active_children(&all_items_tr, child_count);
    if active_count != target_limit && child_count >= target_limit {
        active_count = force_active_slots(&all_items_tr, child_count, target_limit);
    }
    rebuild_layout(&all_items_tr);

    Ok((child_count, active_count, scroll_installed))
}

fn read_status_snapshot(
    multiplier: i32,
    inv: Option<&MonoObject>,
    ui_info: Option<(i32, i32, bool)>,
) -> Json {
    let limit = invoke_static("Il2Cpp.Backpack", "GetBackpackLimit", &json!([true]))
        .ok()
        .and_then(|v| v.as_i64());
    let limit_max = invoke_static("Il2Cpp.Backpack", "GetMaxBackpackLimit", &json!([]))
        .ok()
        .and_then(|v| v.as_i64());
    let player_items = find_backpack().map(|bp| bp.field_list_len("playerItems"));
    let equipped = is_backpack_equipped(inv);

    let (ui_slot_count, ui_active_slots, scroll_installed) = match ui_info {
        Some(info) => info,
        None => inspect_ui_status(inv).unwrap_or((0, 0, false)),
    };

    json!({
        "multiplier": multiplier,
        "vanilla_base": VANILLA_BASE_LIMIT,
        "vanilla_max": VANILLA_MAX_LIMIT,
        "backpack_limit": limit,
        "backpack_limit_max": limit_max,
        "backpack_equipped": equipped,
        "player_items_count": player_items,
        "ui_slot_count": ui_slot_count,
        "ui_active_slots": ui_active_slots,
        "scroll_viewport_installed": scroll_installed,
        "special_slots_remapped": crate::slot_remap::is_active(),
    })
}

fn inspect_ui_status(inv: Option<&MonoObject>) -> Option<(i32, i32, bool)> {
    let inv = inv?;
    let all_items_h = json_handle(&inv.read_field("allItems").ok()?)?;
    let all_items = owned_object(all_items_h);
    let tr_h = json_handle(&all_items.invoke("get_transform", &json!([])).ok()?)?;
    let tr = owned_object(tr_h);
    let child_count = tr.invoke("get_childCount", &json!([])).ok()?.as_i64()? as i32;
    let active_count = count_active_children(&tr, child_count);
    let scroll_installed = tr
        .invoke("get_parent", &json!([]))
        .ok()
        .and_then(|v| json_handle(&v))
        .map(owned_object)
        .and_then(|p| p.invoke("get_name", &json!([])).ok())
        .and_then(|v| v.as_str().map(|s| s == VIEWPORT_NAME))
        .unwrap_or(false);
    Some((child_count, active_count, scroll_installed))
}

fn apply_all(multiplier: i32) -> Result<Json, String> {
    let inv = find_inventory();
    if let Some(ref inv_obj) = inv {
        crate::slot_remap::sync_live_slots(inv_obj);
    }
    let (target_limit, target_max) = apply_limits(multiplier, inv.as_ref())?;
    let ui_info = if let Some(ref inv_obj) = inv {
        let info = ensure_ui_slots_and_scroll(inv_obj, target_limit, target_max)?;
        // Re-apply in case UpdateInventory/EnableOrHideBackpackSlots reset backpackLimit.
        let _ = apply_limits(multiplier, Some(inv_obj));
        Some(info)
    } else {
        None
    };
    Ok(read_status_snapshot(multiplier, inv.as_ref(), ui_info))
}

pub fn install() {
    if let Err(e) = crate::slot_remap::install() {
        log(
            LogLevel::Warn,
            &format!("nomanshome-mod: special-slot remap failed: {e}"),
        );
    }

    let mult = settings::get()
        .get()
        .backpack
        .multiplier
        .clamp(MIN_MULTIPLIER, MAX_MULTIPLIER);
    MULTIPLIER.store(mult, Ordering::Release);

    match patch_prefix(
        "Il2Cpp.Inventory",
        "AddInventoryItemSlots",
        on_add_slots_prefix,
    ) {
        Ok(hook) => HOOK_REGISTRY.register(hook),
        Err(e) => log(
            LogLevel::Warn,
            &format!("nomanshome-mod: Inventory.AddInventoryItemSlots prefix failed: {e}"),
        ),
    }

    match patch_prefix_ctx(
        "Il2Cpp.Inventory",
        "Start",
        HookCtx::Instance,
        on_inv_start_prefix,
    ) {
        Ok(hook) => HOOK_REGISTRY.register(hook),
        Err(e) => log(
            LogLevel::Warn,
            &format!("nomanshome-mod: Inventory.Start prefix failed: {e}"),
        ),
    }

    match patch_postfix("Il2Cpp.Inventory", "Start", on_inv_start_postfix) {
        Ok(hook) => HOOK_REGISTRY.register(hook),
        Err(e) => log(
            LogLevel::Warn,
            &format!("nomanshome-mod: Inventory.Start postfix failed: {e}"),
        ),
    }

    match patch_postfix(
        "Il2Cpp.Backpack",
        "UpdateBackpackLimit",
        on_update_limit_postfix,
    ) {
        Ok(hook) => HOOK_REGISTRY.register(hook),
        Err(e) => log(
            LogLevel::Warn,
            &format!("nomanshome-mod: Backpack.UpdateBackpackLimit postfix failed: {e}"),
        ),
    }

    match patch_postfix(
        "Il2Cpp.Inventory",
        "EnableOrHideBackpackSlots",
        on_enable_or_hide_postfix,
    ) {
        Ok(hook) => HOOK_REGISTRY.register(hook),
        Err(e) => log(
            LogLevel::Warn,
            &format!("nomanshome-mod: Inventory.EnableOrHideBackpackSlots postfix failed: {e}"),
        ),
    }

    match patch_prefix_ctx(
        "Il2Cpp.Inventory",
        "UpdateInventory",
        HookCtx::Instance,
        on_update_inventory_prefix,
    ) {
        Ok(hook) => HOOK_REGISTRY.register(hook),
        Err(e) => log(
            LogLevel::Warn,
            &format!("nomanshome-mod: Inventory.UpdateInventory prefix failed: {e}"),
        ),
    }

    match patch_postfix("Il2Cpp.Inventory", "UpdateInventory", on_inv_enable_postfix) {
        Ok(hook) => HOOK_REGISTRY.register(hook),
        Err(e) => log(
            LogLevel::Warn,
            &format!("nomanshome-mod: Inventory.UpdateInventory postfix failed: {e}"),
        ),
    }

    match patch_postfix("Il2Cpp.Inventory", "OnEnable", on_inv_enable_postfix) {
        Ok(hook) => HOOK_REGISTRY.register(hook),
        Err(e) => log(
            LogLevel::Warn,
            &format!("nomanshome-mod: Inventory.OnEnable postfix failed: {e}"),
        ),
    }

    OP_REGISTRY.register(OpDef::new(
        "backpack",
        "Read or set backpack capacity multiplier (default 10x = 250 base / 300 max). Pass {} to read",
        "{multiplier?: int}",
        op_backpack,
    ));

    log(
        LogLevel::Info,
        &format!(
            "nomanshome-mod: backpack multiplier armed ({mult}x -> {} base / {} max)",
            VANILLA_BASE_LIMIT * mult,
            VANILLA_MAX_LIMIT * mult
        ),
    );
}

/// Direct mouse-wheel scroll handler for `ModforgeScrollViewport`.
/// Every `item(Clone)` slot carries an `EventTrigger`, which implements
/// `IScrollHandler` and swallows `OnScroll` before it can bubble up to
/// our `ScrollRect`. Polling the wheel only when the viewport is active
/// and hovered bypasses `EventTrigger` without modifying slot events.
fn poll_mouse_wheel() {
    let Ok(mut guard) = SCROLL_HANDLES.lock() else {
        return;
    };
    let Some(ref h) = *guard else {
        return;
    };

    match h.viewport_go.invoke("get_activeInHierarchy", &json!([])) {
        Ok(v) if v.as_bool() == Some(true) => {}
        Ok(_) => return,
        Err(_) => {
            // Scene changed and destroyed the cached viewport objects.
            *guard = None;
            return;
        }
    }

    let dy_legacy = invoke_static("UnityEngine.Input", "get_mouseScrollDelta", &json!([]))
        .ok()
        .and_then(|v| unityforge::mono::unity_xy(&v))
        .map(|(_, y)| y)
        .unwrap_or(0.0);

    let notches = if dy_legacy.abs() >= 1e-4 {
        dy_legacy
    } else {
        let dy_new = invoke_static(
            "Il2Cpp.InputManager",
            "GetVector",
            &json!(["ScrollWheel", false]),
        )
        .ok()
        .and_then(|v| unityforge::mono::unity_xy(&v))
        .map(|(_, y)| y)
        .unwrap_or(0.0);
        if dy_new.abs() < 1e-4 {
            return;
        }
        if dy_new.abs() >= 30.0 {
            dy_new / 120.0
        } else {
            dy_new
        }
    };

    let Some((mx, my)) = invoke_static("UnityEngine.Input", "get_mousePosition", &json!([]))
        .ok()
        .and_then(|v| unityforge::mono::unity_xy(&v))
    else {
        return;
    };

    let hovered = invoke_static(
        "UnityEngine.RectTransformUtility",
        "RectangleContainsScreenPoint",
        &json!([{"$handle": h.viewport_rt.handle().0}, {"x": mx, "y": my}]),
    )
    .ok()
    .and_then(|v| v.as_bool())
        == Some(true);
    if !hovered {
        return;
    }

    let content_h = h
        .content_tr
        .invoke("get_sizeDelta", &json!([]))
        .ok()
        .and_then(|v| unityforge::mono::unity_xy(&v))
        .map(|(_, y)| y)
        .unwrap_or(5000.0);
    let view_h = h
        .viewport_rt
        .invoke("get_sizeDelta", &json!([]))
        .ok()
        .and_then(|v| unityforge::mono::unity_xy(&v))
        .map(|(_, y)| y)
        .unwrap_or(VIEWPORT_HEIGHT);
    let scrollable = (content_h - view_h).max(1.0);

    let Some(cur) = h
        .scroll_rect
        .invoke("get_verticalNormalizedPosition", &json!([]))
        .ok()
        .and_then(|v| v.as_f64())
        .map(|v| v as f32)
    else {
        return;
    };

    let next = (cur + notches * (WHEEL_PIXELS_PER_NOTCH / scrollable)).clamp(0.0, 1.0);
    let _ = h
        .scroll_rect
        .invoke("set_verticalNormalizedPosition", &json!([next]));
}

/// Runs on the Unity main thread each frame. On hot-reload into an
/// already-loaded save (where `Inventory.Start` already ran), this
/// applies the multiplier and scroll viewport once as soon as
/// `Inventory` is found. Also drives mouse-wheel scrolling while the
/// inventory viewport is open and hovered.
pub fn tick() {
    if INITIAL_TICK_APPLIED.load(Ordering::Acquire) {
        poll_mouse_wheel();
        return;
    }
    if find_backpack().is_none() {
        return;
    }
    let Some(inv) = find_inventory() else {
        return;
    };
    // Wait until AddInventoryItemSlots() has finished and Unity has completed
    // Destroy(itemSlot) so we never race with the template slot on scene load.
    if !is_item_slot_destroyed(&inv) {
        return;
    }
    INITIAL_TICK_APPLIED.store(true, Ordering::Release);
    crate::slot_remap::sync_live_slots(&inv);
    let mult = current_multiplier();
    match apply_limits(mult, Some(&inv)) {
        Ok((target_limit, target_max)) => {
            if let Err(e) = ensure_ui_slots_and_scroll(&inv, target_limit, target_max) {
                log(
                    LogLevel::Warn,
                    &format!("nomanshome-mod: initial tick UI setup failed: {e}"),
                );
            } else {
                let _ = apply_limits(mult, Some(&inv));
                log(
                    LogLevel::Info,
                    &format!(
                        "nomanshome-mod: applied {mult}x backpack to loaded save ({target_limit}/{target_max})"
                    ),
                );
            }
        }
        Err(e) => log(
            LogLevel::Warn,
            &format!("nomanshome-mod: initial tick apply_limits failed: {e}"),
        ),
    }
}

extern "C" fn on_add_slots_prefix(_ctx: *const c_void) -> i32 {
    let mult = current_multiplier();
    if let Err(e) = apply_limits(mult, None) {
        log(
            LogLevel::Warn,
            &format!("nomanshome-mod: AddInventoryItemSlots prefix failed: {e}"),
        );
    }
    0
}

extern "C" fn on_inv_start_prefix(ctx: *const c_void) -> i32 {
    let h = ctx as isize as i32;
    INV_HANDLE.store(h, Ordering::Release);
    0
}

extern "C" fn on_inv_start_postfix(_ctx: *const c_void) {
    let h = INV_HANDLE.swap(0, Ordering::Acquire);
    if h == 0 {
        return;
    }
    let inv = owned_object(h);
    INITIAL_TICK_APPLIED.store(true, Ordering::Release);
    crate::slot_remap::sync_live_slots(&inv);
    let mult = current_multiplier();
    match apply_limits(mult, Some(&inv)) {
        Ok((target_limit, target_max)) => {
            if let Err(e) = ensure_ui_slots_and_scroll(&inv, target_limit, target_max) {
                log(
                    LogLevel::Warn,
                    &format!("nomanshome-mod: Inventory.Start postfix UI setup failed: {e}"),
                );
            } else {
                let _ = apply_limits(mult, Some(&inv));
            }
        }
        Err(e) => log(
            LogLevel::Warn,
            &format!("nomanshome-mod: Inventory.Start postfix apply_limits failed: {e}"),
        ),
    }
}

extern "C" fn on_update_limit_postfix(_ctx: *const c_void) {
    if IN_APPLY.swap(true, Ordering::AcqRel) {
        return;
    }
    let mult = current_multiplier();
    let inv = find_inventory();
    if let Err(e) = apply_limits(mult, inv.as_ref()) {
        log(
            LogLevel::Warn,
            &format!("nomanshome-mod: UpdateBackpackLimit postfix failed: {e}"),
        );
    }
    IN_APPLY.store(false, Ordering::Release);
}

extern "C" fn on_enable_or_hide_postfix(_ctx: *const c_void) {
    if IN_ENABLE_HIDE.swap(true, Ordering::AcqRel) {
        return;
    }
    if let Some(inv) = find_inventory() {
        crate::slot_remap::sync_live_slots(&inv);
        let mult = current_multiplier();
        if let Ok((target_limit, _target_max)) = apply_limits(mult, Some(&inv))
            && let Ok(ai_val) = inv.read_field("allItems")
            && let Some(ai_h) = json_handle(&ai_val)
        {
            let ai = owned_object(ai_h);
            if let Ok(tr_val) = ai.invoke("get_transform", &json!([]))
                && let Some(tr_h) = json_handle(&tr_val)
            {
                let tr = owned_object(tr_h);
                if let Ok(cc) = tr.invoke("get_childCount", &json!([]))
                    && let Some(child_count) = cc.as_i64()
                {
                    let _ = force_active_slots(&tr, child_count as i32, target_limit);
                    rebuild_layout(&tr);
                }
                if let Ok(par_val) = tr.invoke("get_parent", &json!([]))
                    && let Some(par_h) = json_handle(&par_val)
                {
                    let par_tr = owned_object(par_h);
                    if par_tr
                        .invoke("get_name", &json!([]))
                        .ok()
                        .and_then(|v| v.as_str().map(|s| s == VIEWPORT_NAME))
                        == Some(true)
                    {
                        let _ = ensure_scrollbar_and_sensitivity(&par_tr);
                    }
                }
            }
        }
    }
    IN_ENABLE_HIDE.store(false, Ordering::Release);
}

extern "C" fn on_update_inventory_prefix(ctx: *const c_void) -> i32 {
    let h = ctx as isize as i32;
    if h == 0 {
        return 0;
    }
    let inv = owned_object(h);
    if IN_UI_SYNC.swap(true, Ordering::AcqRel) {
        return 0;
    }
    let mult = current_multiplier();
    if let Ok((_target_limit, target_max)) = apply_limits(mult, Some(&inv))
        && let Ok(ai_val) = inv.read_field("allItems")
        && let Some(ai_h) = json_handle(&ai_val)
    {
        let ai = owned_object(ai_h);
        if let Ok(tr_val) = ai.invoke("get_transform", &json!([]))
            && let Some(tr_h) = json_handle(&tr_val)
        {
            let tr = owned_object(tr_h);
            let child_count = tr
                .invoke("get_childCount", &json!([]))
                .ok()
                .and_then(|v| v.as_i64())
                .unwrap_or(0) as i32;
            if child_count < target_max {
                let _ = ensure_slots_present(&inv, &tr, target_max);
            }
            if target_max > VANILLA_MAX_LIMIT {
                let _ = ensure_scroll_viewport(&tr);
            }
        }
    }
    IN_UI_SYNC.store(false, Ordering::Release);
    0
}

extern "C" fn on_inv_enable_postfix(_ctx: *const c_void) {
    on_enable_or_hide_postfix(std::ptr::null());
}

fn op_backpack(args: &Json) -> Result<Json, String> {
    let requested = args
        .get("multiplier")
        .and_then(Json::as_i64)
        .map(|v| v as i32);
    if let Some(m) = requested
        && !(MIN_MULTIPLIER..=MAX_MULTIPLIER).contains(&m)
    {
        return Err(format!(
            "multiplier must be in {MIN_MULTIPLIER}..={MAX_MULTIPLIER}, got {m}"
        ));
    }

    MAIN_QUEUE.run("backpack", Duration::from_secs(5), move || {
        if let Some(m) = requested {
            MULTIPLIER.store(m, Ordering::Release);
            apply_all(m)
        } else {
            let m = current_multiplier();
            let inv = find_inventory();
            Ok(read_status_snapshot(m, inv.as_ref(), None))
        }
    })?
}
