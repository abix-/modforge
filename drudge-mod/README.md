# drudge-mod

DRUDGE (Steam app 1776790) runtime mod. Rust cdylib loaded by UE4SS as
a CPPMod through the ueforge shim. It changes nothing in the game yet.

- Engine: UE 5.8 (exe carries `++UE5+Release-5.8`).
- Game: `C:\Games\Steam\steamapps\common\DRUDGE`, binaries in
  `DRUDGE\Binaries\Win64`.
- UE4SS: v4.0.0, copied from `C:\Games\UE4SS-4.0.0`. Every hook off
  except EngineTick, no GUI console.
- Control plane: port 31350, endpoint `/debug`.
- Install, with the game closed: `rig install drudge-mod`.

Not run in the game yet. The UE 5.7 struct layout it starts with is
checked by `tests/integration/research_ustruct_layout.rs`, which skips
when the game is not running.
