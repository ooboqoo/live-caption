use serde::{Deserialize, Deserializer, Serialize};

/// DashScope sometimes returns `sentence_end` as a string `"false"` instead of
/// a boolean.  This deserializer accepts both forms.
fn deserialize_bool_or_string<'de, D>(deserializer: D) -> Result<Option<bool>, D::Error>
where
    D: Deserializer<'de>,
{
    let v = serde_json::Value::deserialize(deserializer)?;
    match v {
        serde_json::Value::Bool(b) => Ok(Some(b)),
        serde_json::Value::String(s) => match s.as_str() {
            "true" => Ok(Some(true)),
            "false" => Ok(Some(false)),
            _ => Ok(None),
        },
        serde_json::Value::Null => Ok(None),
        _ => Ok(None),
    }
}

#[derive(Debug, Serialize)]
pub struct WsMessage {
    pub header: WsHeader,
    pub payload: Option<WsPayload>,
}

#[derive(Debug, Serialize)]
pub struct WsHeader {
    pub action: String,
    pub task_id: String,
    pub streaming: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct WsPayload {
    pub task_group: String,
    pub task: String,
    pub function: String,
    pub model: String,
    pub parameters: WsParameters,
    pub input: serde_json::Value,
}

#[derive(Debug, Serialize)]
pub struct WsParameters {
    pub format: String,
    pub sample_rate: u32,
    pub source_language: Option<String>,
    pub transcription_enabled: bool,
    pub translation_enabled: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub translation_target_languages: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct ServerEvent {
    pub header: ServerHeader,
    pub payload: Option<ServerPayload>,
}

#[derive(Debug, Deserialize)]
pub struct ServerHeader {
    pub event: Option<String>,
    pub action: Option<String>,
    pub task_id: Option<String>,
    pub code: Option<String>,
    pub message: Option<String>,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ServerPayload {
    pub output: Option<OutputResult>,
}

#[derive(Debug, Deserialize)]
pub struct OutputResult {
    pub transcription: Option<SentenceResult>,
    #[serde(default)]
    pub translations: Vec<TranslationItem>,
    // Kept for compatibility with older local mocks / early protocol drafts.
    pub sentence: Option<SentenceResult>,
}

#[derive(Debug, Deserialize)]
pub struct SentenceResult {
    pub sentence_id: Option<i64>,
    #[serde(default, deserialize_with = "deserialize_bool_or_string")]
    pub sentence_end: Option<bool>,
    pub text: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TranslationItem {
    pub sentence_id: Option<i64>,
    #[serde(default, deserialize_with = "deserialize_bool_or_string")]
    pub sentence_end: Option<bool>,
    pub lang: Option<String>,
    pub text: Option<String>,
}

impl ServerHeader {
    pub fn event_name(&self) -> Option<&str> {
        self.event.as_deref().or(self.action.as_deref())
    }

    pub fn error_text(&self) -> String {
        self.error_message
            .clone()
            .or_else(|| self.message.clone())
            .or_else(|| self.error_code.clone())
            .or_else(|| self.code.clone())
            .unwrap_or_else(|| "unknown task failure".to_string())
    }
}

impl WsMessage {
    pub fn run_task(task_id: &str, translation_enabled: bool, target_language: &str) -> Self {
        let mut target_languages = Vec::new();
        if translation_enabled {
            target_languages.push(target_language.to_string());
        }

        Self {
            header: WsHeader {
                action: "run-task".to_string(),
                task_id: task_id.to_string(),
                streaming: Some("duplex".to_string()),
            },
            payload: Some(WsPayload {
                task_group: "audio".to_string(),
                task: "asr".to_string(),
                function: "recognition".to_string(),
                model: "gummy-realtime-v1".to_string(),
                parameters: WsParameters {
                    format: "pcm".to_string(),
                    sample_rate: 16000,
                    source_language: None,
                    transcription_enabled: true,
                    translation_enabled,
                    translation_target_languages: target_languages,
                },
                input: serde_json::json!({}),
            }),
        }
    }

    pub fn finish_task(task_id: &str) -> Self {
        Self {
            header: WsHeader {
                action: "finish-task".to_string(),
                task_id: task_id.to_string(),
                streaming: None,
            },
            payload: None,
        }
    }
}
