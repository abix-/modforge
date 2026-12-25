//! Mod entry metadata (`ModDef`) shared by Godot mods.

/// Per-game mod description. Each game mod declares one
/// `static MOD_INFO: godotforge::ModDef = ...;`.
pub struct ModDef {
    /// Display name, surfaced in logs.
    pub name: &'static str,
    /// Version string ("0.1.0"). Empty for "unknown".
    pub version: &'static str,
    /// HTTP control port. Set 0 to disable.
    pub http_port: u16,
    /// Log file name, written beside the mod's DLL.
    pub log_file: &'static str,
    /// Fired once when the GodotForge node enters the tree, on the
    /// main thread. Register ops here.
    pub on_init: Option<fn()>,
    /// Fired every frame after the main-thread queue drain.
    pub on_tick: Option<fn(delta: f64)>,
    /// Fired when the GodotForge node leaves the tree, before the
    /// shutdown registry runs.
    pub on_shutdown: Option<fn()>,
}

/// Default per-frame job-drain budget.
pub const DEFAULT_TICK_BUDGET: usize = 32;
