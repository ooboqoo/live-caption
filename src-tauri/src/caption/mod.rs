pub mod state;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaptionEvent {
    pub transcription: String,
    pub translation: Option<String>,
    pub is_final: bool,
    pub sentence_id: Option<i64>,
    #[serde(default)]
    pub diagnostic: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CaptionStatus {
    Idle,
    Connecting,
    Running,
    Error,
}

impl CaptionEvent {
    pub fn diagnostic(message: impl Into<String>) -> Self {
        Self {
            transcription: message.into(),
            translation: None,
            is_final: false,
            sentence_id: None,
            diagnostic: true,
        }
    }
}
