# No Man's Home: engine, inventory, condition/repair, and crafting research

> **Authoritative on:** engine/runtime facts, inventory/UI internals,
> condition/degradation/repair mechanics, and crafting recipes for
> `nomanshome-mod`. Measured live on `ea_0.2.9` (2026-12-10).

## Engine & runtime

- **Game**: No Man's Home (`radrunner`), Steam AppID `3626760`
- **Steam path**: `C:\Games\Steam\steamapps\common\No Man's Home`
- **Engine**: Unity `2022.3.62f2 (7670c08855a9)`, x86_64, **IL2CPP**
  - `NoMansHome.exe` (667 KB), `GameAssembly.dll` (51.3 MB), `UnityPlayer.dll` (31.0 MB)
  - `NoMansHome_Data/il2cpp_data/Metadata/global-metadata.dat` (11.8 MB, standard unencrypted magic `0xFAB11BAF`, metadata version `31`)
  - No anti-cheat (`Plugins/x86_64` has only `steam_api64.dll` and `lib_burst_generated.dll`)
  - `Assembly-CSharp.dll`: ~966 non-compiler types (`(global)` 544, `BehaviourTree` 76, `NMH.AI` 7, plus vendored `UniGLTF`/`UniJSON`)
- **Mod loader & control plane**:
  - MelonLoader `0.7.3` + `Unityforge.Shim.Melon` (`-p:NoSchedule1=true`, copied from Schedule 1 reference install by `scripts/restart.ps1`)
  - Control plane HTTP `/op` on port `17188`, `Application.runInBackground = true`
  - Hot reload supported via `scripts/reload.ps1`

## Inventory, UI, and scrolling

- **Capacity (`Il2Cpp.Backpack`, singleton on `Player`)**:
  - Static `Int32` fields (with Il2CppInterop `get_*` / `set_*` static methods):
    - `backpackLimit` = `25` (base, no backpack equipped; 5×5 grid)
    - `backpackLimitMax` = `30` (with backpack equipped; 5×6 grid)
    - `backpackLimitNpc` = `25` (NPC/loot container limit; leave at `25` to match `npcinv/itemsContainer`)
  - Methods: `GetBackpackLimit(bool isPlayer)`, `GetMaxBackpackLimit()`, `UpdateBackpackLimit()`, `IsFull()`, `AddItemToBackpack(...)`.
- **UI hierarchy (`Il2Cpp.Inventory` on `UIManager/inventory`)**:
  - `UIManager / inventory / playerinv / inventory` (`500 × 775.07 px` on a `1920 × 1080` `CanvasScaler`, right-aligned at `x = 636.90`; `npcinv` sits on the left at `x = -459`).
  - `Inventory.allItems` = `itemsContainer`: `GridLayoutGroup` (`FixedColumnCount = 5`, `cellSize = (100, 100)`, `spacing = (0, 0)`) + `ContentSizeFitter` (`PreferredSize` on X and Y). No vanilla `ScrollRect`.
  - Inner `ItemSlot` visuals (`Image`, `aNc`, `attachments`) are fixed `95 × 95 px` (not stretch-anchored), and `Inventory.selected` is a fixed `95 × 95 px` highlight. Keep slots at `100 × 100 px` and scroll inside a `500 × 600 px` viewport (`ModforgeScrollViewport`) rather than shrinking cell size.
- **Measured UI traps (verified live 2026-12-10)**:
  1. `Inventory.itemSlot` is destroyed (`m_CachedPtr == 0`) at the end of `AddInventoryItemSlots()`. Never run `tick()` slot spawning before `Backpack.instance` exists and `itemSlot` is destroyed, or `Destroy(itemSlot)` at end-of-frame drops `childCount` by 1 (`299` vs `300`) and shifts `ItemSlot._index` by +1.
  2. `Inventory.BuildInventory()` loops `0..GetMaxBackpackLimit()`; if `itemsContainer.childCount < backpackLimitMax`, it throws `UnityException: Transform child out of bounds` inside `OnEnable()` / `UpdateInventory()` and aborts before activating `npcinv` (enemy loot UI).
  3. `Inventory.UpdateInventory()` and `Inventory.EnableOrHideBackpackSlots()` reset slot visibility back to vanilla `25` unless postfixed.
  4. `UIThemeManager.Apply()` overwrites every `ScrollRect.scrollSensitivity` to `0.1`. With `InputSystemUIInputModule.m_ScrollDeltaPerTick = 6.0`, `0.1 × 6.0 = 0.6 px` per notch (~167 clicks per row). Re-apply `scrollSensitivity = 20.0` on enable/update.
  5. Every `item(Clone)` carries a `UnityEngine.EventSystems.EventTrigger`, which implements `IScrollHandler` and swallows `OnScroll` before it can bubble to `ModforgeScrollViewport`'s `ScrollRect`. `backpack::poll_mouse_wheel()` handles wheel scrolling directly in `tick()` when the viewport is `activeInHierarchy` and hovered (`RectTransformUtility.RectangleContainsScreenPoint`).
  6. **Special equipment slot index collision (`> 100` slots, fixed in `src/slot_remap.rs`)**: Vanilla assigns positive magic indices to the 6 special equipment `ItemSlot`s (`weaponSlot1 = 101`, `weaponSlot2 = 102`, `weaponSlot3 = 103`, `gasmaskSlot = 200`, `backpackSlot = 300`, `armorSlot = 400`). Once `Backpack.playerItems.Count > 101`, `Backpack.ItemExists(101..=103)` returns `true`, so clicking/right-clicking equipped weapons hits the backpack-item branch (`Drop` drops `playerItems[101..=103]` instead of showing `Unequip`), and `ConvertWeaponIndex(101..=103)` collides with backpack slots `101..=103`. `slot_remap::install()` atomically verifies and patches all 32 instruction sites across 10 methods in `GameAssembly.dll` (`ItemSlot.Start`, `ItemSlot.Down`, `ItemSlot.ActivateUnequipButton`, `AttachmentSlot.WeaponSlot`, `Inventory.SelectWeapon`, `Inventory.UnequipWeaponContext`, `Inventory.EquipWeapon`, `Inventory.UnequipWeapon`, `Inventory.ConvertWeaponIndex`, `Inventory.SelectedSpecialSlot`) to remap the 6 special slots into negative space (`-101, -100, -99, -200, -300, -400`, with `ItemSlot.Down`'s `cmp eax, 0x64; jle` gate patched in-place to `cmp eax, -2; jge`) and migrates live `ItemSlot._index` fields (auto-reverted cleanly on hot-reload/shutdown). Because `Backpack.ItemExists` / `GetItem` immediately reject `< 0` and all "nothing selected" checks test `== -1`, this is collision-free for any backpack size up to `i32::MAX`.

## Item condition, degradation, jamming, and repair

Measured live via `tests/research_condition.rs` (2026-12-10):

### Condition model (`0.0` – `100.0` float)

34 of the 97 `Backpack.baseItems` have `showCondition = true`:

- **Weapons (13)**: `M16 Rifle`, `AK47`, `AKs74u`, `Remington 870`, `Mosin-Nagant`, `MP5`, `Colt 11`, `STG 44`, `AS Val`, `Luger`, `G3`, `Sawed Off`, `PPSh 41`.
  - Stored in `ItemSimple.condition`, `WeaponBase.condition`, and `PlayerData.wp1/2/3Condition`.
  - Low condition triggers `WeaponBase.ConditionEffects()` and jams (`WeaponBase.jammed`, `Jam()`, `JamFailureToFeed()`, `JamType`: `NORMAL`, `FAILURETOEJECT`, `FAILURETOFEED`).
  - Looted/NPC weapon condition is capped by `EquipmentManager.GetRankMaxWeaponCondition()`.
- **Attachments (14)**: `Varska Scope`, `USP-1 Scope`, `PSO Scope`, `Hensdolt Z1`, `AK Red Dot`, `Red Dot Sight`, `Z4 Scope`, `PU Scope`, `G3 Scope`, `Makeshift Silencer`, `9mm Silencer`, `AK Silencer`, `M16 Silencer`, `G3 Silencer`.
  - Stored in `AttachmentData.condition` (inside `ItemSimple.attached`) and `WeaponAttachment.condition` (scopes visually degrade via `SetScopeMaterialCondition()`).
- **Armor (4)**: `Vest`, `Soft Armor Plate`, `Ceramic Armor Plate`, `Steel Armor Plate`.
  - Plates attach into a `Vest` via `ItemSimple.attached`; `Player.Armor(origin)` degrades armor on hit.
- **Gasmasks (2)**: `Gasmask V1`, `Gasmask V2`.
  - Stored on `Inventory.gasmask`; degrades via `PlayerManager.GasmaskCracks()` / `PlayGasmaskCrackSfx()` / `UIManager.gasmaskBroken`.
- **Pouches (1)**: `Pouch` (default `53.0`); degrades via `ItemSimple.PouchDepraveCondition()` / `PouchUnusable()`.
- **Global degradation rate**: `DifficultyData.equipmentDegredationFactor` *(game's spelling)* on `Globals.difficulty`.

### Repair & cleaning items

Repair uses the item-apply system (`Item.applicable = true`, `Item.applyThreshold`, `Item.conditionGain`, `Item.canBeAttachedTo`, checked by `ItemSlot.Applicable()`). There is no separate repair bench.

| Item | `attachmentType` | Min target condition (`applyThreshold`) | Gain (`conditionGain`) | Base price | Targets | Craft recipe |
|---|---|---:|---:|---:|---|---|
| **PH40** | `GUNCLEANER` (5) | `>= 80` | `+10` | 400 | All 13 weapons | `Chemicals` + `Spraycan` |
| **Gun Care Spraycan** | `GUNCLEANER` (5) | `>= 50` | `+30` | 1000 | All 13 weapons | `Chemicals` + `PH40` |
| **Weapon Cleaning Kit** | `GUNCLEANER` (5) | `>= 0` (any) | `+50` | 3500 | All 13 weapons | `Generic Tools` + `Gun Care Spraycan` |
| **Attachment Cleaner** | `ATTACHMENTCLEANER` (6) | `>= 10` | `+50` | 350 | All 14 scopes & silencers | `Multi Cleaner` + `Gun Care Spraycan` |

### Vanilla repair gaps

- **No repair item exists for `Gasmask V1`/`V2`, `Vest`, Armor Plates, or `Pouch`** (not in any cleaner's `canBeAttachedTo`, no repair craft recipes; fresh armor plates can be swapped into a `Vest`).
- **Thresholds lock out cheap cleaners on beat-up loot**: guns below `50%` require the `3500`-cost `Weapon Cleaning Kit`, and attachments below `10%` cannot be cleaned at all.

## Crafting & recipes

Measured live via `tests/research_crafting.rs` (2026-12-10):

- **How it works**:
  - `Backpack.craftRecipes` holds all **14** `CraftRecipe` entries (`recipe1`, `recipe2`, `result`).
  - Putting two valid ingredients into `Inventory.recipe1` and `Inventory.recipe2` resolves via `Backpack.GetRecipeResult(recipe1, recipe2)` (order-independent) into `Inventory.result`.
  - `Recipes.discoveredRecipes` (saved in `PlayerData.discoveredRecipes`) controls which recipes appear in the in-game Recipes panel (`Recipes.ToggleRecipes()` -> `BuildRecipes()`). Discovery is **not** required to craft. Crafting an unknown pair succeeds and adds it to `discoveredRecipes`.

### All 14 recipes

| # | Ingredient 1 | Ingredient 2 | Result |
|---:|---|---|---|
| 0 | `Household Supplies` | `Pile of Pills` | `Antibiotics` |
| 1 | `Iodine` | `Pile of Pills` | `Antirad` |
| 2 | `Alcohol` | `Fabric` | `Bandage` |
| 3 | `Pile of Pills` | `Alcohol` | `Morphine` |
| 4 | `Chemicals` | `Plastic` | `Flare` |
| 5 | `Alcohol` | `Matches` | `Molotov` |
| 6 | `Duct Tape` | `Spraycan` | `Makeshift Silencer` |
| 7 | `Chemicals` | `PH40` | `Gun Care Spraycan` |
| 8 | `Chemicals` | `Spraycan` | `PH40` |
| 9 | `Generic Tools` | `Gun Care Spraycan` | `Weapon Cleaning Kit` |
| 10 | `Chemicals` | `Alcohol` | `Iodine` |
| 11 | `Multi Cleaner` | `Gun Care Spraycan` | `Attachment Cleaner` |
| 12 | `Electronics` | `Old Phone` | `Jammer` |
| 13 | `RPG Warhead` | `Old Phone` | `IED` |

### Multi-step crafting chains

- **Weapon / attachment maintenance**: `Chemicals` + `Spraycan` -> `PH40` -> (+ `Chemicals`) `Gun Care Spraycan` -> (+ `Generic Tools`) `Weapon Cleaning Kit` or (+ `Multi Cleaner`) `Attachment Cleaner`.
- **Antirad**: `Chemicals` + `Alcohol` -> `Iodine` -> (+ `Pile of Pills`) `Antirad`.
