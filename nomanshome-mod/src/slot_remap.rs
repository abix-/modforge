//! Collision-free special equipment slot index remapping for No Man's Home.
//!
//! Vanilla assigns positive magic indices to the 6 special equipment `ItemSlot`s:
//! - `weaponSlot1` = `101` (`0x65`)
//! - `weaponSlot2` = `102` (`0x66`)
//! - `weaponSlot3` = `103` (`0x67`)
//! - `gasmaskSlot` = `200` (`0xC8`)
//! - `backpackSlot` = `300` (`0x12C`)
//! - `armorSlot` = `400` (`0x190`)
//!
//! When `Backpack.playerItems.Count > 101` (at `5x+` / `10x` capacity),
//! `Backpack.ItemExists(101..=103)` returns `true` for real backpack items,
//! causing clicks/right-clicks on equipped weapons to collide with backpack
//! slots `101..=103` and `Inventory.ConvertWeaponIndex(101..=103)` to misroute
//! backpack items `101..=103` as weapon slots `1..=3`.
//!
//! Fix: atomically remap all 6 special-slot IDs into negative space
//! (`-101, -100, -99, -200, -300, -400`) across all 32 verified instructions
//! in `GameAssembly.dll` (10 methods across `ItemSlot`, `Inventory`, and
//! `AttachmentSlot`) and migrate live `ItemSlot._index` fields.
//!
//! Why negative IDs are collision-free for any backpack size up to `i32::MAX`:
//! - `Backpack.ItemExists(idx)` and `Backpack.GetItem(idx)` return `false`/`null`
//!   immediately when `idx < 0`.
//! - Every "nothing selected" check in `Inventory`/`ItemSlot`/`AttachmentSlot`/
//!   `DropItemOnClick` compares against `-1`, never `< 0`.
//! - `PlayerManager.WeaponSlotFull` / `GetWeaponSlot` only match `1`, `2`, `3`.
//! - Every `ConvertWeaponIndex` site (and its 7 inlined copies) uses
//!   `lea reg, [src - 0x65]` (`disp8 = 0x9B`); flipping `0x9B -> 0x65` produces
//!   `lea reg, [src + 0x65]`, mapping `-101/-100/-99 -> 1/2/3` while leaving all
//!   `>= 0` backpack indices untouched.
//! - `ItemSlot.Down` special-slot right-click gate `cmp eax, 0x64; jle` patches
//!   in-place (5 bytes) to `cmp eax, -2; jge` (only `<= -3` enters).

use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::json;
use unityforge::mono::{LogLevel, MonoObject, json_handle, log, owned_object};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleA;

pub const WEAPON_SLOT_1_ID: i32 = -101;
pub const WEAPON_SLOT_2_ID: i32 = -100;
pub const WEAPON_SLOT_3_ID: i32 = -99;
pub const GASMASK_SLOT_ID: i32 = -200;
pub const BACKPACK_SLOT_ID: i32 = -300;
pub const ARMOR_SLOT_ID: i32 = -400;

const REMAPPED_SLOTS: [(&str, i32); 6] = [
    ("weaponSlot1", WEAPON_SLOT_1_ID),
    ("weaponSlot2", WEAPON_SLOT_2_ID),
    ("weaponSlot3", WEAPON_SLOT_3_ID),
    ("gasmaskSlot", GASMASK_SLOT_ID),
    ("backpackSlot", BACKPACK_SLOT_ID),
    ("armorSlot", ARMOR_SLOT_ID),
];

const VANILLA_SLOTS: [(&str, i32); 6] = [
    ("weaponSlot1", 101),
    ("weaponSlot2", 102),
    ("weaponSlot3", 103),
    ("gasmaskSlot", 200),
    ("backpackSlot", 300),
    ("armorSlot", 400),
];

struct PatchSite {
    name: &'static str,
    rva: usize,
    expected: &'static [u8],
    replacement: &'static [u8],
}

const PATCHES: &[PatchSite] = &[
    // 1. ItemSlot.Start (4 sites)
    PatchSite {
        name: "ItemSlot.Start weapon +101->-101",
        rva: 0x597B46,
        expected: &[0x83, 0xC0, 0x65],
        replacement: &[0x83, 0xC0, 0x9B],
    },
    PatchSite {
        name: "ItemSlot.Start gasmask 200->-200",
        rva: 0x597B52,
        expected: &[0xC7, 0x43, 0x50, 0xC8, 0x00, 0x00, 0x00],
        replacement: &[0xC7, 0x43, 0x50, 0x38, 0xFF, 0xFF, 0xFF],
    },
    PatchSite {
        name: "ItemSlot.Start backpack 300->-300",
        rva: 0x597B5F,
        expected: &[0xC7, 0x43, 0x50, 0x2C, 0x01, 0x00, 0x00],
        replacement: &[0xC7, 0x43, 0x50, 0xD4, 0xFE, 0xFF, 0xFF],
    },
    PatchSite {
        name: "ItemSlot.Start armor 400->-400",
        rva: 0x597B6C,
        expected: &[0xC7, 0x43, 0x50, 0x90, 0x01, 0x00, 0x00],
        replacement: &[0xC7, 0x43, 0x50, 0x70, 0xFE, 0xFF, 0xFF],
    },
    // 2. ItemSlot.Down (7 sites)
    PatchSite {
        name: "ItemSlot.Down selected==200->-200",
        rva: 0x594969,
        expected: &[0x81, 0xB8, 0xE8, 0x00, 0x00, 0x00, 0xC8, 0x00, 0x00, 0x00],
        replacement: &[0x81, 0xB8, 0xE8, 0x00, 0x00, 0x00, 0x38, 0xFF, 0xFF, 0xFF],
    },
    PatchSite {
        name: "ItemSlot.Down selected==300->-300",
        rva: 0x5949A9,
        expected: &[0x81, 0xB8, 0xE8, 0x00, 0x00, 0x00, 0x2C, 0x01, 0x00, 0x00],
        replacement: &[0x81, 0xB8, 0xE8, 0x00, 0x00, 0x00, 0xD4, 0xFE, 0xFF, 0xFF],
    },
    PatchSite {
        name: "ItemSlot.Down selected==400->-400",
        rva: 0x5949E9,
        expected: &[0x81, 0xB8, 0xE8, 0x00, 0x00, 0x00, 0x90, 0x01, 0x00, 0x00],
        replacement: &[0x81, 0xB8, 0xE8, 0x00, 0x00, 0x00, 0x70, 0xFE, 0xFF, 0xFF],
    },
    PatchSite {
        name: "ItemSlot.Down idx<=100 -> idx>=-2",
        rva: 0x595522,
        expected: &[0x83, 0xF8, 0x64, 0x0F, 0x8E],
        replacement: &[0x83, 0xF8, 0xFE, 0x0F, 0x8D],
    },
    PatchSite {
        name: "ItemSlot.Down edi==200->-200",
        rva: 0x5955F8,
        expected: &[0x81, 0xFF, 0xC8, 0x00, 0x00, 0x00],
        replacement: &[0x81, 0xFF, 0x38, 0xFF, 0xFF, 0xFF],
    },
    PatchSite {
        name: "ItemSlot.Down edi==300->-300",
        rva: 0x595616,
        expected: &[0x81, 0xFF, 0x2C, 0x01, 0x00, 0x00],
        replacement: &[0x81, 0xFF, 0xD4, 0xFE, 0xFF, 0xFF],
    },
    PatchSite {
        name: "ItemSlot.Down edi==400->-400",
        rva: 0x595634,
        expected: &[0x81, 0xFF, 0x90, 0x01, 0x00, 0x00],
        replacement: &[0x81, 0xFF, 0x70, 0xFE, 0xFF, 0xFF],
    },
    // 3. ItemSlot.ActivateUnequipButton (3 sites)
    PatchSite {
        name: "ItemSlot.ActivateUnequip 200->-200",
        rva: 0x592230,
        expected: &[0x81, 0xFF, 0xC8, 0x00, 0x00, 0x00],
        replacement: &[0x81, 0xFF, 0x38, 0xFF, 0xFF, 0xFF],
    },
    PatchSite {
        name: "ItemSlot.ActivateUnequip 300->-300",
        rva: 0x592258,
        expected: &[0x81, 0xFF, 0x2C, 0x01, 0x00, 0x00],
        replacement: &[0x81, 0xFF, 0xD4, 0xFE, 0xFF, 0xFF],
    },
    PatchSite {
        name: "ItemSlot.ActivateUnequip 400->-400",
        rva: 0x59227F,
        expected: &[0x81, 0xFF, 0x90, 0x01, 0x00, 0x00],
        replacement: &[0x81, 0xFF, 0x70, 0xFE, 0xFF, 0xFF],
    },
    // 4. AttachmentSlot.WeaponSlot (4 inlined ConvertWeaponIndex sites)
    PatchSite {
        name: "AttachmentSlot.WeaponSlot #1",
        rva: 0x3CEDB1,
        expected: &[0x8D, 0x48, 0x9B],
        replacement: &[0x8D, 0x48, 0x65],
    },
    PatchSite {
        name: "AttachmentSlot.WeaponSlot #2",
        rva: 0x3CEE17,
        expected: &[0x8D, 0x48, 0x9B],
        replacement: &[0x8D, 0x48, 0x65],
    },
    PatchSite {
        name: "AttachmentSlot.WeaponSlot #3",
        rva: 0x3CEF7B,
        expected: &[0x8D, 0x48, 0x9B],
        replacement: &[0x8D, 0x48, 0x65],
    },
    PatchSite {
        name: "AttachmentSlot.WeaponSlot #4",
        rva: 0x3CF007,
        expected: &[0x8D, 0x48, 0x9B],
        replacement: &[0x8D, 0x48, 0x65],
    },
    // 5. Inventory.SelectWeapon (1 inlined ConvertWeaponIndex site)
    PatchSite {
        name: "Inventory.SelectWeapon",
        rva: 0x3DFF8B,
        expected: &[0x44, 0x8D, 0x46, 0x9B],
        replacement: &[0x44, 0x8D, 0x46, 0x65],
    },
    // 6. Inventory.UnequipWeaponContext (3 sites)
    PatchSite {
        name: "Inventory.UnequipCtx 200->-200",
        rva: 0x3E172A,
        expected: &[0x81, 0xB9, 0x18, 0x01, 0x00, 0x00, 0xC8, 0x00, 0x00, 0x00],
        replacement: &[0x81, 0xB9, 0x18, 0x01, 0x00, 0x00, 0x38, 0xFF, 0xFF, 0xFF],
    },
    PatchSite {
        name: "Inventory.UnequipCtx 300->-300",
        rva: 0x3E173D,
        expected: &[0x81, 0xB9, 0x18, 0x01, 0x00, 0x00, 0x2C, 0x01, 0x00, 0x00],
        replacement: &[0x81, 0xB9, 0x18, 0x01, 0x00, 0x00, 0xD4, 0xFE, 0xFF, 0xFF],
    },
    PatchSite {
        name: "Inventory.UnequipCtx 400->-400",
        rva: 0x3E174D,
        expected: &[0x81, 0xB9, 0x18, 0x01, 0x00, 0x00, 0x90, 0x01, 0x00, 0x00],
        replacement: &[0x81, 0xB9, 0x18, 0x01, 0x00, 0x00, 0x70, 0xFE, 0xFF, 0xFF],
    },
    // 7. Inventory.EquipWeapon (4 inlined ConvertWeaponIndex + 2 pistol-slot 103->-99 sites)
    PatchSite {
        name: "Inventory.EquipWeapon #1",
        rva: 0x3DDF13,
        expected: &[0x41, 0x8D, 0x4E, 0x9B],
        replacement: &[0x41, 0x8D, 0x4E, 0x65],
    },
    PatchSite {
        name: "Inventory.EquipWeapon #2",
        rva: 0x3DDF68,
        expected: &[0x41, 0x8D, 0x4E, 0x9B],
        replacement: &[0x41, 0x8D, 0x4E, 0x65],
    },
    PatchSite {
        name: "Inventory.EquipWeapon pistol #1",
        rva: 0x3DE00B,
        expected: &[0x41, 0x83, 0xFE, 0x67],
        replacement: &[0x41, 0x83, 0xFE, 0x9D],
    },
    PatchSite {
        name: "Inventory.EquipWeapon pistol #2",
        rva: 0x3DE04D,
        expected: &[0x41, 0x83, 0xFE, 0x67],
        replacement: &[0x41, 0x83, 0xFE, 0x9D],
    },
    PatchSite {
        name: "Inventory.EquipWeapon #3",
        rva: 0x3DE0B1,
        expected: &[0x41, 0x8D, 0x4E, 0x9B],
        replacement: &[0x41, 0x8D, 0x4E, 0x65],
    },
    PatchSite {
        name: "Inventory.EquipWeapon #4",
        rva: 0x3DE11A,
        expected: &[0x41, 0x8D, 0x4E, 0x9B],
        replacement: &[0x41, 0x8D, 0x4E, 0x65],
    },
    // 8. Inventory.UnequipWeapon (1 inlined ConvertWeaponIndex site)
    PatchSite {
        name: "Inventory.UnequipWeapon",
        rva: 0x3E1B94,
        expected: &[0x8D, 0x4F, 0x9B],
        replacement: &[0x8D, 0x4F, 0x65],
    },
    // 9. Inventory.ConvertWeaponIndex (1 site)
    PatchSite {
        name: "Inventory.ConvertWeaponIndex",
        rva: 0x3DD310,
        expected: &[0x8D, 0x4A, 0x9B],
        replacement: &[0x8D, 0x4A, 0x65],
    },
    // 10. Inventory.SelectedSpecialSlot (2 sites)
    PatchSite {
        name: "Inventory.SelectedSpecial 200->-200",
        rva: 0x3E0120,
        expected: &[0x81, 0xB9, 0xE8, 0x00, 0x00, 0x00, 0xC8, 0x00, 0x00, 0x00],
        replacement: &[0x81, 0xB9, 0xE8, 0x00, 0x00, 0x00, 0x38, 0xFF, 0xFF, 0xFF],
    },
    PatchSite {
        name: "Inventory.SelectedSpecial 300->-300",
        rva: 0x3E0131,
        expected: &[0x81, 0xB9, 0xE8, 0x00, 0x00, 0x00, 0x2C, 0x01, 0x00, 0x00],
        replacement: &[0x81, 0xB9, 0xE8, 0x00, 0x00, 0x00, 0xD4, 0xFE, 0xFF, 0xFF],
    },
];

static PATCHED: AtomicBool = AtomicBool::new(false);

pub fn is_active() -> bool {
    PATCHED.load(Ordering::Acquire)
}

fn game_assembly_base() -> Result<usize, String> {
    // SAFETY: NUL-terminated static C string passed to Win32 GetModuleHandleA
    // in our own process; returns the module base pointer or null on failure.
    let h = unsafe { GetModuleHandleA(c"GameAssembly.dll".as_ptr().cast()) };
    if h.is_null() {
        return Err("GetModuleHandleA(GameAssembly.dll) returned null".to_string());
    }
    Ok(h as usize)
}

/// Atomically verify all 32 vanilla instruction sites in `GameAssembly.dll`
/// and apply the negative-ID remapping patches. If any site mismatches, zero
/// bytes are written.
pub fn install() -> Result<(), String> {
    let base = game_assembly_base()?;

    // Phase 1: atomic byte validation before any write.
    for site in PATCHES {
        let addr = base + site.rva;
        // SAFETY: `base` is the loaded `GameAssembly.dll` image in our process
        // and every `site.rva` lies inside its executable `il2cpp` section.
        let current = unsafe { std::slice::from_raw_parts(addr as *const u8, site.expected.len()) };
        if current != site.expected {
            return Err(format!(
                "byte mismatch at {} (RVA 0x{:X}): expected {:02X?}, got {:02X?}",
                site.name, site.rva, site.expected, current
            ));
        }
    }

    // Phase 2: apply all 32 patches via modforge::code_patch (auto-reverts on shutdown).
    for site in PATCHES {
        let addr = base + site.rva;
        if let Err(e) = modforge::code_patch::patch_bytes(site.name, addr, site.replacement) {
            modforge::code_patch::revert_all();
            return Err(format!(
                "patch_bytes failed at {} (RVA 0x{:X}): {e}",
                site.name, site.rva
            ));
        }
    }

    PATCHED.store(true, Ordering::Release);
    log(
        LogLevel::Info,
        &format!(
            "nomanshome-mod: remapped 6 special equipment slot IDs to negative space (-101..-99, -200, -300, -400) across {} sites (collision-free >100 slots)",
            PATCHES.len()
        ),
    );
    Ok(())
}

fn write_special_slots(inv: &MonoObject, mapping: &[(&str, i32); 6]) -> bool {
    let mut changed = false;
    for &(field, target_id) in mapping {
        let Ok(val) = inv.read_field(field) else {
            continue;
        };
        let Some(h) = json_handle(&val) else {
            continue;
        };
        let slot = owned_object(h);
        let cur = slot.read_field("_index").ok().and_then(|v| v.as_i64());
        if cur != Some(target_id as i64) && slot.write_field("_index", &json!(target_id)).is_ok() {
            changed = true;
        }
    }
    if changed {
        let _ = inv.invoke("ClearSelection", &json!([]));
        let _ = inv.invoke("CloseContextMenu", &json!([]));
    }
    changed
}

/// Migrate already-live special `ItemSlot._index` fields to negative IDs.
/// Idempotent; safe to call on `tick()`, `Inventory.Start`, and `OnEnable`.
pub fn sync_live_slots(inv: &MonoObject) {
    if !is_active() {
        return;
    }
    if write_special_slots(inv, &REMAPPED_SLOTS) {
        log(
            LogLevel::Info,
            "nomanshome-mod: migrated live special ItemSlot._index values to collision-free negative IDs",
        );
    }
}

/// Restore live special `ItemSlot._index` fields back to vanilla positive IDs
/// right before `SHUTDOWN_REGISTRY` reverts the 32 code patches on unload.
pub fn restore_live_slots(inv: &MonoObject) {
    if !is_active() {
        return;
    }
    let _ = write_special_slots(inv, &VANILLA_SLOTS);
    PATCHED.store(false, Ordering::Release);
}
