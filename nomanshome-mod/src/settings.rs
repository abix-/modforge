use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use modforge::settings::Settings;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModSettings {
    #[serde(default)]
    pub backpack: BackpackSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackpackSettings {
    /// Multiplier applied to vanilla backpack capacity (base 25 -> 25*m, max 30 -> 30*m).
    #[serde(default = "default_multiplier")]
    pub multiplier: i32,
}

impl Default for BackpackSettings {
    fn default() -> Self {
        Self {
            multiplier: default_multiplier(),
        }
    }
}

fn default_multiplier() -> i32 {
    crate::backpack::DEFAULT_MULTIPLIER
}

const SETTINGS_FILE: &str = "settings.json";

static SETTINGS: OnceLock<Settings<ModSettings>> = OnceLock::new();

pub fn get() -> &'static Settings<ModSettings> {
    SETTINGS.get_or_init(|| Settings::load(SETTINGS_FILE))
}
