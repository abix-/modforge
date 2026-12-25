//! godotforge: Godot framework. Peer of ueforge and unityforge.
//!
//! Game mods compile as Rust cdylibs and depend on this crate with
//! the `godot4` feature (GDExtension through `godot-rust`).
//!
//! Engine-agnostic infrastructure (op envelope, registry, server,
//! main-thread queue) lives in modforge and is consumed natively.

pub mod mod_main;

#[cfg(feature = "godot4")]
pub mod godot4;

#[cfg(feature = "godot4")]
pub use godot;

pub use mod_main::ModDef;
