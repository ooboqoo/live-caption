pub mod store;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub api_key: String,
    #[serde(default)]
    pub audio_device_id: Option<String>,
    pub translation_enabled: bool,
    pub target_language: String,
    pub font_size: u32,
    pub opacity: f32,
    #[serde(default = "default_shortcut_toggle")]
    pub shortcut_toggle: String,
}

fn default_shortcut_toggle() -> String {
    "CommandOrControl+Shift+K".to_string()
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            audio_device_id: None,
            translation_enabled: false,
            target_language: "en".to_string(),
            font_size: 20,
            opacity: 0.85,
            shortcut_toggle: default_shortcut_toggle(),
        }
    }
}
