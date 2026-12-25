#![allow(clippy::missing_safety_doc)]

static MOD_INFO: ueforge::ModDef = ueforge::ModDef {
    name: "DrudgeMod",
    version: "0.1.0",
    log_file: "drudge_mod.log",
    console_title: "Drudge Mod",
    console: cfg!(feature = "console"),
    on_unreal_init,
    on_shutdown,
    // Changes nothing in the game: no tabs, no watchers. The control
    // plane on port 31350 is the only surface.
    tabs: &[],
};

ueforge::ue4ss_mod!(MOD_INFO);

fn on_unreal_init() {
    ueforge::worker::spawn("drudge_mod/init", || unsafe { worker() });
}

// DRUDGE is UE 5.8 (exe carries ++UE5+Release-5.8). Nothing is measured
// on 5.8 yet: these are the 5.7 layouts and the ProcessEvent slot of the
// UE 5.4 games. tests/integration/research_ustruct_layout.rs measures
// the struct layout. Nothing may call ProcessEvent before its slot is
// measured too.
const PROCESS_EVENT_IDX: usize = 0x4D;
const G_OBJECTS_LAYOUT: ueforge::ue::GObjectsLayout =
    ueforge::ue::GObjectsLayout::WrappedChunkedUE5_7;
const STRUCT_LAYOUT: ueforge::ue::StructLayout = ueforge::ue::StructLayout::UE5_7;

unsafe fn worker() {
    ueforge::log!("drudge_mod init");

    let _rt =
        ueforge::ue::platform::resolve_and_init(PROCESS_EVENT_IDX, G_OBJECTS_LAYOUT, STRUCT_LAYOUT);

    ueforge::selector::register_builtins();
    ueforge::ops::register_builtins();
    ueforge::ops::register_with_resolver(ueforge::selector::resolve);
    ueforge::shutdown::register_builtins();

    ueforge::spawn(
        ueforge::Config {
            port: 31350,
            endpoint: "/debug",
            thread_name: "drudge-debug-http",
            auth_token: None,
        },
        |body| {
            let resp = ueforge::envelope::handle_request(
                body,
                &ueforge::ops::OP_REGISTRY,
                || serde_json::json!({"status": "ok"}),
            );
            serde_json::to_vec(&resp).unwrap_or_else(|_| b"{}".to_vec())
        },
        |msg| ueforge::log!("{}", msg),
    );

    ueforge::log!("drudge_mod ready, http on port 31350");
}

fn on_shutdown() {
    ueforge::log!("drudge_mod shutdown");
}
