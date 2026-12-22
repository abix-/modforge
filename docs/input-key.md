# InputKey research

What live testing on MISERY proved about Unreal's keyboard input. The open
work is in the todos on the `modforge` and `misery-mod` pages in onelog.

## Confirmed facts

These are verified facts from live testing. Do not repeat the failed approaches listed below.

### What InputKey IS

- `APlayerController::InputKey(const FInputKeyParams&)` is a native C++ virtual function.
- It is NOT a UFunction. Tested all three classes (PlayerController, PlayerInput, EnhancedPlayerInput) via `class_functions_by_name`. Zero matches. ProcessEvent cannot reach it.
- PlayerController has 162 UFunctions. Six are InputKey-related but read-only queries: `IsInputKeyDown`, `WasInputKeyJustPressed`, `WasInputKeyJustReleased`, `GetInputKeyTimeDown`, `GetInputAnalogKeyState`, `GetInputVectorKeyState`. All take FKey (24 bytes). None of them is InputKey itself.
- InputKey is in the vtable of both the controller and EnhancedPlayerInput objects.

### What the player chain looks like

- `live_player` (+0x2C8) -> Controller (+0x408) -> PlayerInput (EnhancedPlayerInput)
- EnhancedPlayerInput vtable has 120 entries. 16 are from the EnhancedInput plugin (slots 0, 9, 49, 87-99).
- ActionInstanceData at +0x598 on EnhancedPlayerInput is OUTPUT (writing to it does not move the player). Confirmed by `inject_forward_input` test.
- KeyStateMap is NOT in the +0x5E8 region. A write watchpoint on +0x5E8 / +0x5F0 caught zero writes on a key press; the earlier before/after diff there was a net change, not a store site. The real per-key FKey->FKeyState TSet is a separate heap block reached through a header on the object (see research.md section 31; the exact object offset is not confirmed reproducible).

### FInputKeyParams struct (verified 2026-09-12 from Abiotic Factor's shipped PDB, UE 5.4, so it applies to MISERY too)

The earlier 64-byte guess was wrong: `Delta` is a 3-double vector at
offset 40, not a 2-double vector after the key. Read by
`ueforge::symbols::layout` in `abioticfactor-mod/tests/research_symbols.rs`.

```
FInputKeyParams, 72 bytes:
  +0   24  Key                 FKey (KeyName FName at +0, KeyDetails TSharedPtr at +8)
  +24   4  InputDevice         FInputDeviceId
  +28   4  Event               EInputEvent
  +32   4  NumSamples          int32
  +36   4  DeltaTime           float
  +40  24  Delta               TVector<double>
  +64   8  bIsGamepadOverride  bool, padded
```

### Failed attempts (do NOT repeat)

1. **Vtable slot guessing on EnhancedPlayerInput (slots 88, 94, 98).** Slot 94 crashed the game twice. The function at slot 94 reads `rdx+0xA8` (168 bytes into the params), which means it expects a struct much larger than FInputKeyParams (64 bytes). Slot 94 is NOT InputKey. Slots 88 and 98 were never tested because the approach was abandoned.

2. **Patternsleuth string xref for "InputKey".** Found the UTF-16 string "InputKey" at 17 locations in .rdata and the UTF-8 version at several more. Zero lea xrefs to any of them in .text. The function does not reference the string "InputKey" with a direct `lea reg, [rip+disp32]`. Also tried "APlayerController::InputKey", "IE_Pressed", "FInputKeyParams" as search strings. "APlayerController::InputKey" and "FInputKeyParams" not found in rdata at all. "IE_Pressed" found once but also zero xrefs.

3. **Prologue byte scan for controller vtable slot 130.** Found a unique match at `0x7ff6a4b0d680` for prologue `40 55 57 41 57 48 8d 6c 24 b9 48 81 ec f0 00 00 00 f6 41 58 10`. Called it on the controller with FInputKeyParams for W. Returned true, no crash, but player did not move. This function might be InputKey (it reads controller+0x1A0 which is PlayerInput, and delegates to PlayerInput vtable), but the call produced no movement. Possible cause: null TSharedPtr<FKeyDetails> in the FKey struct, or wrong FInputKeyParams layout.

4. **Calling controller vtable slot 130 directly.** Returned true but no movement. Nothing proves this function IS InputKey. The prologue scan found A function, not THE function.

### What is needed next

The address of `APlayerController::InputKey` must be found definitively, not guessed. Options that have not been tried:
- Check if MISERY ships with a PDB or has debug symbols
- Use RTTI (vtable[-1] has the MSVC Complete Object Locator with the class name) to map the controller vtable to known class hierarchies, then cross-reference with UE5.4 source for the InputKey slot index
- Hook a candidate function and verify it fires when a real physical W key press happens (requires knowing a candidate address, which we have from the prologue scan)
- Find what populates KeyStateMap (+0x5E8 on EnhancedPlayerInput) by scanning for instructions that write to offset 0x5E8, then trace the call chain backward to InputKey

### Write watchpoint: the method that works (2026-08-28)

Stop guessing addresses and calling them. Watch the memory a real
key press changes and read back which instruction wrote it. The
`watch_writes` op (`modforge::winproc::capture_write_watchpoint`)
arms a CPU debug register on the address across all threads, and
records each write's instruction plus stack call chain as
image-relative offsets. Verified live: arms 123/123 threads.

Tapping W caught 24 writes to the ForwardInput trigger byte
(ActionInstanceData entry + 0x10) from one instruction and one
call chain. The value at entry + 0x40 and the + 0x5E8 region
caught nothing, so those are not the key-press write target.
Captured writer (RVA into MISERY-Win64-Shipping.exe): instruction
+ 0x42f14d2; callers + 0xf590f8, + 0xf4dd41, + 0xf6682d,
+ 0x11af012, + 0x7bf8140, + 0x7be5918, + 0x3cb9443. This is the
Enhanced Input TRIGGER-evaluation path (it writes ForwardInput's
trigger byte), which runs AFTER raw key input, so it is NOT
InputKey. Full detail in `misery-mod/docs/research.md` section 31.
InputKey itself is still not located; see that section for the
open state.
