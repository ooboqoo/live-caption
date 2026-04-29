pub mod store;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AsrModel {
    QwenAsr,
    FunAsr,
}

impl Default for AsrModel {
    fn default() -> Self {
        Self::FunAsr
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub api_key: String,
    #[serde(default)]
    pub audio_device_id: Option<String>,
    #[serde(default)]
    pub asr_model: AsrModel,
    pub translation_enabled: bool,
    #[serde(default)]
    pub translation_only: bool,
    #[serde(default = "default_source_language")]
    pub source_language: String,
    pub target_language: String,
    pub font_size: u32,
    pub opacity: f32,
    #[serde(default = "default_shortcut_toggle")]
    pub shortcut_toggle: String,
}

fn default_shortcut_toggle() -> String {
    "CommandOrControl+Shift+K".to_string()
}

fn default_source_language() -> String {
    "en".to_string()
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            audio_device_id: None,
            asr_model: AsrModel::default(),
            translation_enabled: false,
            translation_only: false,
            source_language: default_source_language(),
            target_language: "zh".to_string(),
            font_size: 20,
            opacity: 0.85,
            shortcut_toggle: default_shortcut_toggle(),
        }
    }
}
