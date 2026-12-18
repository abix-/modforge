# nomanshome-mod

No Man's Home (`radrunner`, Steam AppID `3626760`). Unity `2022.3.62f2`,
IL2CPP (unencrypted metadata v31, no anti-cheat). Loaded through
MelonLoader 0.7.3 by `Unityforge.Shim.Melon` (`-p:NoSchedule1=true`),
the same path as `contrabandpolice-mod` and `mechabellum-mod`.

Control plane on port `17188`.

## Features

- **Backpack capacity multiplier (`10x` default)**: scales vanilla `25`
  base / `30` max slots to `250` base / `300` max slots (configured via
  `settings.json` `backpack.multiplier` or live via the `backpack` HTTP
  op). Spawns extra `ItemSlot`s and wraps `itemsContainer` in a
  `500 x 600` `ScrollRect` + `RectMask2D` viewport so slots stay at
  vanilla `100 x 100` size without overflowing or overlapping the NPC
  trade panel.
- Sets `Application.runInBackground = true` at init so the control plane
  stays responsive while unfocused.

## Run

Full deploy / restart:

```sh
pwsh -NoProfile -File nomanshome-mod/scripts/restart.ps1
```

Hot-reload Rust-only changes into a running game:

```sh
pwsh -NoProfile -File nomanshome-mod/scripts/reload.ps1
```

## Docs

- [docs/research.md](docs/research.md). Engine/runtime facts, inventory/UI/scrolling internals, item condition/degradation/repair, and all 14 crafting recipes.

## Tests

```sh
k3sc cargo-lock test -p nomanshome-mod --test research_load -- --test-threads=1 --nocapture
k3sc cargo-lock test -p nomanshome-mod --test research_inventory -- --test-threads=1 --nocapture
k3sc cargo-lock test -p nomanshome-mod --test research_condition -- --test-threads=1 --nocapture
k3sc cargo-lock test -p nomanshome-mod --test research_crafting -- --test-threads=1 --nocapture
k3sc cargo-lock test -p nomanshome-mod --test research_types -- --test-threads=1 --nocapture
k3sc cargo-lock test -p nomanshome-mod --test research_members -- --test-threads=1 --nocapture
```

| Test | Question |
|---|---|
| `research_load` | Is the mod loaded, can it walk `UnityEngine.Camera`, and does it see `Assembly-CSharp`? |
| `research_inventory` | Are the multiplied `Backpack` limits, UI slots, and `ScrollRect` viewport active? |
| `research_condition` | How do item condition, degradation, jamming, and repair/cleaning items work? |
| `research_crafting` | Which of the 14 craft recipes can be crafted from the player's current inventory? |
| `research_types` | Which classes live in `Assembly-CSharp`, grouped by namespace? |
| `research_members` | Every class's parent, fields (with offsets), and method signatures in one shim call. |

Tests skip when the game is not running.
