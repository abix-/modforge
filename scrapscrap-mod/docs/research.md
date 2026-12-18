# SCRAPSCRAP. Engine & Modding Research

> **Authoritative for:** verified engine/runtime facts, loaded assemblies, and core gameplay class map for `scrapscrap-mod`.

## 1. Game & Runtime Facts

- **Game**: SCRAPSCRAP (`maisonbap` / `ScrapScrap`, version `1.0.120-e0c64`)
- **Steam AppID**: `5279840`
- **Install path**: `C:\Games\Steam\steamapps\common\SCRAPSCRAP`
- **Executable / Data**: `scrapscrap.exe` (process `scrapscrap`), `scrapscrap_Data/`
- **Engine**: Unity `6000.0.58f2` (Unity 6), x86_64 **IL2CPP**
  - `GameAssembly.dll` (94.75 MB), `UnityPlayer.dll` (33.65 MB)
  - `scrapscrap_Data\il2cpp_data\Metadata\global-metadata.dat`: unencrypted (`0xFAB11BAF`), metadata **v31** (18.08 MB)
- **Native plugins**: `box3d.dll`, `box3d_d.dll`, `fmodstudio.dll`, `lib_burst_generated.dll`, `resonanceaudio.dll`, `steam_api64.dll`. **no anti-cheat**.
- **Mod loader & shim**:
  - **MelonLoader `0.7.3`** (`version.dll` proxy + `MelonLoader/` copied from reference `Schedule I` install; generated `MelonLoader\Il2CppAssemblies` cleanly with `Cpp2IL 2022.1.0-pre-release.21`, `Il2CppInterop 1.5.3`, `UnityDependencies 6000.0.58`).
  - **Shim**: `unityforge/cs-shim-melonloader` (`Unityforge.Shim.Melon.dll`), built with `-p:NoSchedule1=true`.
  - **Rust cdylib**: `scrapscrap-mod` (`scrapscrap_mod.unityforge.dll`), control plane on `http://127.0.0.1:17189/op`, sets `UnityEngine.Application.set_runInBackground(true)` at init.
  - **Deploy / Hot-reload**:
    - Full deploy/restart: `pwsh -NoProfile -File scrapscrap-mod/scripts/restart.ps1`
    - Rust-only hot-reload: `pwsh -NoProfile -File scrapscrap-mod/scripts/reload.ps1`

## 2. Loaded Assemblies & Inspection Tooling

Measured live via `tests/research_load.rs` and `tests/research_types.rs`:

| Assembly | Types | Namespaces | Role |
|---|---:|---:|---|
| **`BAP.SCRAP`** | **2,134** | **9** | **100% of SCRAPSCRAP's gameplay code** (`2,014` in `BAP.SCRAP`, `57` in `BAP.SCRAP.PUZZLES`, `37` in `BAP.SCRAP.PUZZLES.Elementals`, `13` global, `6` `Pooling`, `4` `Unity.Entities.CodeGeneratedRegistry`, etc.) |
| `Assembly-CSharp` | 32 | 3 | Box3D physics benchmarks/sandboxes + `ThumbnailGenerator.ThumbnailRenderer` (no gameplay) |
| `Assembly-CSharp-firstpass` | 24 | 3 | `GAP_ParticleSystemController` + 4 generic projectile/camera helper scripts |
| `BAP.HFSM` | 28 | 2 | Hierarchical finite state machine framework (`StateMachine`, `StateBehaviour`, `FsmBootstrap`) |
| `BAP.Steam` | 8 | 2 | Steam lobbies/friends/stats (`SteamController`, `SteamManager`, `SteamStats`) |

### Tooling Note
- `Il2CppBridge.AssemblyTypeNames("BAP.SCRAP")` works live (~0.12s for all 2,134 types).
- `Il2CppBridge.AssemblyMembers("BAP.SCRAP")` currently exceeds the shim's fixed string return buffer (works on smaller assemblies such as `Assembly-CSharp`: 32 classes / 284 fields / 237 methods in 17 ms).
- Offline inspection of `C:\Games\Steam\steamapps\common\SCRAPSCRAP\MelonLoader\Dependencies\Il2CppAssemblyGenerator\Cpp2IL\cpp2il_out\BAP.SCRAP.dll` (3.55 MB) with `ilspycmd.exe` yields every class, `[FieldOffset]`, and `GameAssembly.dll` `[Address(RVA, Offset, Length)]` immediately.

## 3. Architecture Overview

SCRAPSCRAP uses a **hybrid Unity DOTS / ECS + MonoBehaviour + ScriptableObject** architecture:

- **Simulation core**: Unity DOTS (`Unity.Entities` `IComponentData` / `IBufferElementData` / `ISystem`), custom `Box3D` physics (`Box3D.Entities`, `Box3D.Runtime`), and `BAP.GFX.GPUDriven` instanced rendering.
- **Managed controllers & UI**: `MonoBehaviour` singletons/controllers (`GameController`, `SimulationController`, `SkillTreeManager`, `MenuController`, `InputManager`, `Simulation*Hud`, `StatsScreen`) and `ScriptableObject` definitions (`StatUpgradeConfig`, `Skill*`, `BakedWorldAsset`, `ActorPlayer`, `ActorScrap`, `ActorRelic`, `ActorCrane`, `ActorMagnetMachine`, `ActorRecipeMachine`).
- **Burst footprint**: Almost all gameplay systems are standard managed IL2CPP (directly inspectable and Harmony-hookable). Only `NetPoseInterpolationSystem`, `TrashDissolveSystem`, and a small set of `IJob` / `IJobChunk` structs (e.g., `GatherFloorJob`, `FollowCargoJob`, `SyncMovedPosesJob`, `TrashSupportJobs`) carry `[BurstCompile]`.

## 4. Core Gameplay Systems (`BAP.SCRAP`)

### Inventory, Carry Capacity & Scrap
- **`ActorInventory`** (`IComponentData`):
  - Capacity fields: `ScrapCapacity` (`+0x0`), `TrashCubeCapacity` (`+0x4`), `PowerCapacity` (`+0x8`), `RamCapacity` (`+0xC`), `FloppyCapacity` (`+0x10`).
  - Count fields: `ScrapCount` (`+0x14`), `TrashCubeCount` (`+0x18`), `PowerCount` (`+0x1C`), `RamCount` (`+0x20`), `FloppyCount` (`+0x24`).
  - Methods: `GetCapacity(PickupKind, in PlayerSkillStats)`, `GetCount(PickupKind)`, `TryReserveFor(EntityManager, Entity, PickupKind, in PlayerSkillStats)`, `Read(EntityManager, Entity)`, `HolderOf(EntityManager, Entity, PickupKind)`.
- **`ActorInventoryItem`** (`IBufferElementData`, `[InternalBufferCapacity(32)]`): dynamic buffer of `UnityObjectRef<ActorScrap> Asset` with `Store`, `TryWithdraw`, `TryWithdrawKind`, `CountKind`, `WithdrawAllKind`.
- **`SharedInventory`** (`IComponentData`): routes shared co-op pickups (`IsShared(PickupKind)`, `TryGetHolder`).
- **`ScrapStore`** (`static class`): `Consume`, `Recycle`, `CompleteInFlight`, `StoreCollected`, `TryApplyPowerPickupBattery`, `ParkBody`/`ResumeBody`/`RestoreBody`.
- **Trash & Loot**: `TrashHealth`, `TrashYield`, `TrashScrapCount`, `TrashBreak`, `TrashCleave`, `TrashBlastSystem`, `TrashTower*`, `ScrapCollectingSystem`, `PlayerAutoCollectSystem`.

### Upgrades, Skills & PC Progression
- **`StatUpgradeConfig`** (`ScriptableObject`): array of `Stat` upgrade lines (`Id`, `Tab` (`Stats`, `Abilities`, `Robots`, `Machines`, `Mega`), `Family`, `Requires`, `Levels: Skill[]`, `Prices`, `RamPrices`, `FloppyPrices`, `NoRebootLevel`).
- **`StatUpgrades`** (`static class`): holds live per-player (`_sLevels`) and shared (`_sShared`) upgrade levels, `_sPcLevel`, and applies `Skill` grants.
- **`SkillTreeManager`** (`MonoBehaviour`): drives the Upgrade PC UI and skill tree nodes (`SkillTreeNode`, `SkillTreeBuilder`, `StatsScreen`).
- **40+ `Skill*` ScriptableObjects**: `SkillPlayerCarryCapacity` (`deltaScrap`, `deltaTrashCubes`, `deltaPower`), `SkillPlayerCapacityLevels` (`_item`, `_perLevel[]`), `SkillPlayerDamage`, `SkillPlayerAttackSpeed`, `SkillPlayerSpeed`, `SkillPlayerCleave`, `SkillPlayerAutoCollect`, `SkillPlayerCompact*`, `SkillPlayerRocket*`, `SkillPlayerSuperJump*`, `SkillPlayerEnergyBlast`, `SkillPlayerGroundPound`, `SkillPlayerShockwaveSwing`, `SkillOxygenBar`, `SkillStaminaBar`, `SkillScanRange`, `SkillScrapPress*`, `SkillMagnet*`, `SkillAutoCrane`, `SkillScrapBot*`, `SkillHaulBot*`, `SkillPowerHaul*`, `SkillTrashCompactBot*`, `SkillRobotBattery`, `SkillRobotInfiniteBattery`, `SkillRobotWarpHome`.

### Player Stats, Movement & Survival
- **`PlayerSkillStats`** (`IComponentData`): `DamageBonus`, `DamageLevel`, `PunchDamagePerUpgrade`, `AttackSpeedLevel`, `WalkBonus`, `BoostBonus`, `JumpHeightBonus`, `ScrapCarryBonus`, `ScrapCapacityLevel`, `TrashCubeCarryBonus`, `TrashCubeCapacityLevel`, `TrashCubeCarryScale`, `PowerCarryBonus`, `OxygenBarBonus`, `StaminaBarBonus`, `AutoCollectRadius`, `AutoCollectPerUpgrade`.
- **`PlayerMotor`** (`IComponentData`): `WalkSpeed`, `BoostSpeed`, `Acceleration`, `Deceleration`, `MaxAccelForce`, `MaxDecelForce`, `AirControl`, `JumpHeight`, `CoyoteTime`, spring ride parameters.
- **`PlayerOxygen`** (`IComponentData`): `Max`, `Current`, `DrainPerSecond`, `RefillPerSecond`, `SecondsPerBar`, `GraceDuration`, `StartingBars`, `MaxBars`, `BarCount`, `Exhausted`.
- **`PlayerStamina`** (`IComponentData`): `Max`, `Current`, `DrainPerSecond`, `RefillPerSecond`, `RefillPercentPerSecond`, `StaminaPerBar`, `StartingBars`, `MaxBars`, `BarCount`, `Exhausted`.
- **`PlayerAssists`** (`static class`): built-in toggles `InfiniteOxygen`, `InfiniteStamina`, `PuzzleOxygenHold`.
- **Other player systems**: `PlayerHarm*`, `PlayerFaint*`, `PlayerFlyCam` / `PlayerFlyCamSystem`, `PlayerTowerWarp*`, `PlayerBaseWarp`.

### Robots, Machines & Cranes
- **`RobotSkillStats`** (`IComponentData`): desired counts (`ScrapBotDesired`, `HaulBotDesired`, `CompactBotDesired`, `PowerHaulBotDesired`), `BatteryBonusSeconds`, `*MoveSpeedBonus`, `HaulCarryBonus`/`Scale`, `PowerHaulCarryBonus`/`Scale`, `ScrapBotDamageBonus`/`Level`/`CleaveExtraCount`.
- **Robot systems**: `RobotBattery`, `RobotBatterySystem`, `RobotChargeSystem`, `RobotInfiniteBatterySystem`, `RobotScrapSystem`, `RobotHaul*`, `RobotPowerHaul*`, `RobotCompact*`, `RobotWarp*`.
- **`MachineSkillStats`** (`IComponentData`): `ScrapPressExtra`, `ScrapPressBatchBonus`, `ScrapPressSpeedSteps`, `ScrapPressCombined`, `MagnetUnlocked`, `MagnetCooldownReduction`, `MagnetAutoUnlocked`, `MagnetPullBonus`, `CraneAutoUnlocked`.
- **Machines & Cranes**: `MachineCookSystem`, `MachineHopper`, `MagnetPullSystem`, `MagnetAutoSystem`, `CraneAimSystem`, `CraneAutoSystem`, `CraneMagnetSystem`, `CraneCargoSystem`.

### Relics, Puzzles, Quests & Saves
- **Relics**: `RelicStore` (`Consume`, `ApplyGrant`) + 23 `ActorRelic*` types (auto-collect, carry, charge link, cleave, cooldown, damage, jump, oxygen, speed, stamina, scrap range, press batch/speed, bot carry/battery/punch, etc.).
- **Puzzles** (`BAP.SCRAP.PUZZLES` + `BAP.SCRAP.PUZZLES.Elementals`): 14 puzzle types (`CableMatchPuzzle`, `ClimbSequencePuzzle`, `ElementalsPuzzle`, `FlowConnectPuzzle`, `GaugeSyncPuzzle`, `HelixJumpPuzzle`, `IceSlidePuzzle`, `LabyrinthPuzzle`, `LoopMarkPuzzle`, `OrderSwitchPuzzle`, `SimonSaysPuzzle`, `SpinningHitPuzzle`, `StackerBridgePuzzle`, `TimingSlotsPuzzle`, `TypingPuzzle`, `WhackMolePuzzle`).
- **Quests & Modes**: `QuestLine`, `QuestSideLine`, `QuestTrackSystem`, `NoRebootUpkeep` / `NoRebootUpkeepSystem`, `NewGamePlus`, `CoopTuning`.
- **Saves**: `GameSave`, `GameSaveData`, `SaveSlots`, `LevelAutosaveSystem`.

## 5. Live Research Tests

```powershell
k3sc cargo-lock test -p scrapscrap-mod --test research_load -- --test-threads=1 --nocapture
k3sc cargo-lock test -p scrapscrap-mod --test research_types -- --test-threads=1 --nocapture
k3sc cargo-lock test -p scrapscrap-mod --test research_members -- --test-threads=1 --nocapture
```
