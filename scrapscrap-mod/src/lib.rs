//! SCRAPSCRAP mod.
//!
//! SCRAPSCRAP (`maisonbap`, Steam AppID `5279840`) is Unity `6000.0.58f2`,
//! IL2CPP (`GameAssembly.dll` plus `il2cpp_data`, metadata v31, no
//! anti-cheat). Loaded through `Unityforge.Shim.Melon`, the MelonLoader
//! entry `wanderburg-mod` and `nomanshome-mod` run on.
//!
//! Minimal v1 control plane: builtin ops and Unity selectors on port 17189
//! for live research until a research test asks for more.

use serde_json::json;
use unityforge::ModDef;

// 17189: 17172 to 17188 are held by the other modforge game crates
// (nomanshome-mod holds 17188).
const PORT: u16 = 17189;

static MOD_INFO: ModDef = ModDef {
    name: "ScrapScrapMod",
    version: "0.1.0",
    http_port: PORT,
    on_init: Some(on_init),
    on_tick: None,
    on_shutdown: Some(on_shutdown),
    tabs: &[],
};

unityforge::unityforge_mod!(MOD_INFO);

fn on_init() {
    unityforge::ops::register_builtins();
    unityforge::selector::register_builtins();

    if let Err(e) = unityforge::mono::invoke_static(
        "UnityEngine.Application",
        "set_runInBackground",
        &json!([true]),
    ) {
        unityforge::mono::log(
            unityforge::mono::LogLevel::Warn,
            &format!("scrapscrap-mod: set_runInBackground(true) failed: {e}"),
        );
    }

    let kind = unityforge::unity::runtime_kind()
        .map(|k| format!("{k:?}"))
        .unwrap_or_else(|| "<unset>".to_string());
    unityforge::mono::log(
        unityforge::mono::LogLevel::Info,
        &format!("scrapscrap-mod: ready (runtime={kind}), http on port {PORT}"),
    );
}

fn on_shutdown() {
    unityforge::mono::log(unityforge::mono::LogLevel::Info, "scrapscrap-mod: shutdown");
}
