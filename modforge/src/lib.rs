//! modforge: the engine-agnostic core shared by ueforge (UE5) and
//! unityforge (Unity Mono).
//!
//! Anything that does not touch UObject or Mono lives here once.
//! Both per-framework crates depend on `modforge = { path =
//! "../modforge" }` and call into it natively. There is no FFI:
//! both consumers are Rust.

pub mod args;
#[cfg(feature = "native-mod")]
pub mod client;
#[cfg(feature = "native-mod")]
pub mod code_patch;
pub mod counters;
pub mod debug;
pub mod envelope;
pub mod handoff;
#[cfg(feature = "native-mod")]
pub mod harness;
#[cfg(feature = "native-mod")]
pub mod hook;
#[cfg(feature = "native-mod")]
pub mod hot_reload;
#[cfg(feature = "native-mod")]
pub mod inject;
pub mod input;
#[cfg(feature = "keen")]
pub mod keen;
pub mod log;
pub mod main_thread_queue;
pub mod mcp;
#[cfg(feature = "native-mod")]
pub mod memory_research;
pub mod mods;
#[cfg(feature = "native-mod")]
pub mod msvc_std;
pub mod ops;
#[cfg(all(windows, feature = "native-mod"))]
pub mod overlay;
#[cfg(feature = "native-mod")]
pub mod patterns;
#[cfg(feature = "native-mod")]
pub mod process_memory;
#[cfg(feature = "native-mod")]
pub mod process_ops;
#[cfg(feature = "native-mod")]
pub mod read_once;
#[cfg(feature = "native-mod")]
pub mod research;
pub mod ring;
pub mod route;
pub mod rpg;
#[cfg(feature = "native-mod")]
pub mod scanner;
#[cfg(feature = "native-mod")]
pub mod seh;
pub mod server;
pub mod settings;
pub mod shutdown;
pub mod snapshots;
pub mod test_queue;
#[cfg(feature = "native-mod")]
pub mod testkit;
#[cfg(feature = "native-mod")]
pub mod ui;
#[cfg(feature = "native-mod")]
pub mod upgrade;
#[cfg(feature = "native-mod")]
pub mod vanilla;
#[cfg(feature = "native-mod")]
pub mod winproc;
pub mod worker;

// Pure engine-agnostic simulation crates re-exported from the pane workspace.
pub use pane_ai::*;
pub use pane_econ::*;
pub use pane_universe::*;
pub use pane_worldgen::*;
