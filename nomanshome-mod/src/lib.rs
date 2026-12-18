//! No Man's Home mod.
//!
//! No Man's Home (Steam AppID 3626760) is Unity 2022.3.62f2, IL2CPP
//! (`GameAssembly.dll` plus `il2cpp_data`, metadata v31). Loaded
//! through `Unityforge.Shim.Melon`, the MelonLoader entry
//! `contrabandpolice-mod` and `mechabellum-mod` run on.

use serde_json::json;
use unityforge::ModDef;

mod backpack;
mod settings;
mod slot_remap;

// 17188: 17172 to 17187 are held by the other Unity crates, poe2-mod,
// contrabandpolice-mod (17186), and pureskill-mod (17187).
const PORT: u16 = 17188;

static MOD_INFO: ModDef = ModDef {
    name: "NoMansHomeMod",
    version: "0.1.0",
    http_port: PORT,
    on_init: Some(on_init),
    on_tick: Some(on_tick),
    on_shutdown: Some(on_shutdown),
    tabs: &[],
};

unityforge::unityforge_mod!(MOD_INFO);

fn on_init() {
    unityforge::ops::register_builtins();
    unityforge::selector::register_builtins();

    let _ = settings::get();
    backpack::install();

    if let Err(e) = unityforge::mono::invoke_static(
        "UnityEngine.Application",
        "set_runInBackground",
        &json!([true]),
    ) {
        unityforge::mono::log(
            unityforge::mono::LogLevel::Warn,
            &format!("nomanshome-mod: set_runInBackground(true) failed: {e}"),
        );
    }

    let kind = unityforge::unity::runtime_kind()
        .map(|k| format!("{k:?}"))
        .unwrap_or_else(|| "<unset>".to_string());
    unityforge::mono::log(
        unityforge::mono::LogLevel::Info,
        &format!("nomanshome-mod: ready (runtime={kind}), http on port {PORT}"),
    );
}

fn on_tick(_now: f32) {
    backpack::tick();
}

fn on_shutdown() {
    backpack::shutdown();
    unityforge::mono::log(unityforge::mono::LogLevel::Info, "nomanshome-mod: shutdown");
}
