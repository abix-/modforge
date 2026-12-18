# scrapscrap-mod

SCRAPSCRAP (`maisonbap`, Steam AppID `5279840`). Unity `6000.0.58f2`,
IL2CPP (unencrypted metadata v31, no anti-cheat). Loaded through
MelonLoader 0.7.3 by `Unityforge.Shim.Melon` (`-p:NoSchedule1=true`),
the same path as `wanderburg-mod` and `nomanshome-mod`.

Control plane on port `17189`.

## Features

- Generic `unityforge` HTTP control plane (`POST http://127.0.0.1:17189/op`)
  for live inspection, reflection, and Harmony hooks.
- Sets `Application.runInBackground = true` at init so the control plane
  stays responsive while unfocused.

## Run

Full deploy / restart:

```sh
pwsh -NoProfile -File scrapscrap-mod/scripts/restart.ps1
```

Hot-reload Rust-only changes into a running game:

```sh
pwsh -NoProfile -File scrapscrap-mod/scripts/reload.ps1
```

## Docs

- [docs/research.md](docs/research.md). Engine/runtime facts, loaded assemblies, and gameplay class map.

## Tests

```sh
k3sc cargo-lock test -p scrapscrap-mod --test research_load -- --test-threads=1 --nocapture
k3sc cargo-lock test -p scrapscrap-mod --test research_types -- --test-threads=1 --nocapture
k3sc cargo-lock test -p scrapscrap-mod --test research_members -- --test-threads=1 --nocapture
```

| Test | Question |
|---|---|
| `research_load` | Is the mod loaded, can it walk `UnityEngine.Camera`, and does it see `BAP.SCRAP` and `Assembly-CSharp`? |
| `research_types` | Which classes live in `BAP.SCRAP`, `Assembly-CSharp`, `BAP.HFSM`, and `BAP.Steam`, grouped by namespace? |
| `research_members` | Every class's parent, fields (with offsets), and method signatures in `BAP.SCRAP` and `Assembly-CSharp` (supports `SCRAP_FILTER`). |

Tests skip when the game is not running.
