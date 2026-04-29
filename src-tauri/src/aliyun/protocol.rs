use serde::{Deserialize, Serialize};

pub const QWEN_ASR_MODEL: &str = "qwen3-asr-flash-realtime";
pub const QWEN_LIVE_TRANSLATE_MODEL: &str = "qwen3-livetranslate-flash-realtime";
pub const FUN_ASR_MODEL: &str = "fun-asr-realtime";

#[derive(Debug, Serialize)]
pub struct SessionUpdateEvent {
    pub event_id: String,
    #[serde(rename = "type")]
    pub event_type: String,
    pub session: SessionConfig,
}

#[derive(Debug, Serialize)]
pub struct SessionConfig {
    pub modalities: Vec<String>,
    pub input_audio_format: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample_rate: Option<u32>,
    pub input_audio_transcription: InputAudioTranscription,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn_detection: Option<TurnDetection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translation: Option<TranslationConfig>,
}

#[derive(Debug, Serialize)]
pub struct InputAudioTranscription {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TurnDetection {
    #[serde(rename = "type")]
    pub detection_type: String,
    pub threshold: f32,
    pub silence_duration_ms: u32,
}

#[derive(Debug, Serialize)]
pub struct TranslationConfig {
    pub language: String,
}

#[derive(Debug, Serialize)]
pub struct AudioAppendEvent {
    pub event_id: String,
    #[serde(rename = "type")]
    pub event_type: String,
    pub audio: String,
}

#[derive(Debug, Serialize)]
pub struct SessionFinishEvent {
    pub event_id: String,
    #[serde(rename = "type")]
    pub event_type: String,
}

#[derive(Debug, Serialize)]
pub struct FunRunTaskEvent {
    pub header: FunClientHeader,
    pub payload: FunRunTaskPayload,
}

#[derive(Debug, Serialize)]
pub struct FunFinishTaskEvent {
    pub header: FunClientHeader,
    pub payload: FunFinishTaskPayload,
}

#[derive(Debug, Serialize)]
pub struct FunClientHeader {
    pub action: String,
    pub task_id: String,
    pub streaming: String,
}

#[derive(Debug, Serialize)]
pub struct FunRunTaskPayload {
    pub task_group: String,
    pub task: String,
    pub function: String,
    pub model: String,
    pub parameters: FunAsrParameters,
    pub input: serde_json::Value,
}

#[derive(Debug, Serialize)]
pub struct FunFinishTaskPayload {
    pub input: serde_json::Value,
}

#[derive(Debug, Serialize)]
pub struct FunAsrParameters {
    pub format: String,
    pub sample_rate: u32,
}

#[derive(Debug, Deserialize)]
pub struct ServerEvent {
    #[serde(rename = "type")]
    pub event_type: String,
    pub response_id: Option<String>,
    pub item_id: Option<String>,
    pub content_index: Option<i64>,
    pub text: Option<String>,
    pub stash: Option<String>,
    pub transcript: Option<String>,
    pub error: Option<ServerError>,
}

#[derive(Debug, Deserialize)]
pub struct ServerError {
    pub code: Option<String>,
    pub message: Option<String>,
    pub param: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct FunServerEvent {
    pub header: FunServerHeader,
    pub payload: Option<FunServerPayload>,
}

#[derive(Debug, Deserialize)]
pub struct FunServerHeader {
    pub event: Option<String>,
    pub task_id: Option<String>,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct FunServerPayload {
    pub output: Option<FunServerOutput>,
}

#[derive(Debug, Deserialize)]
pub struct FunServerOutput {
    pub sentence: Option<FunAsrSentence>,
}

#[derive(Debug, Deserialize)]
pub struct FunAsrSentence {
    pub begin_time: Option<i64>,
    pub end_time: Option<i64>,
    pub text: Option<String>,
    pub heartbeat: Option<bool>,
    pub sentence_end: Option<bool>,
}

impl SessionUpdateEvent {
    pub fn asr(event_id: String) -> Self {
        Self {
            event_id,
            event_type: "session.update".to_string(),
            session: SessionConfig {
                modalities: vec!["text".to_string()],
                input_audio_format: "pcm".to_string(),
                sample_rate: Some(16000),
                input_audio_transcription: InputAudioTranscription {
                    model: None,
                    language: None,
                },
                turn_detection: Some(TurnDetection {
                    detection_type: "server_vad".to_string(),
                    threshold: 0.0,
                    silence_duration_ms: 400,
                }),
                translation: None,
            },
        }
    }

    pub fn live_translate(
        event_id: String,
        source_language: &str,
        target_language: &str,
        source_transcription_enabled: bool,
    ) -> Self {
        Self {
            event_id,
            event_type: "session.update".to_string(),
            session: SessionConfig {
                modalities: vec!["text".to_string()],
                input_audio_format: "pcm".to_string(),
                sample_rate: None,
                input_audio_transcription: InputAudioTranscription {
                    model: source_transcription_enabled.then(|| QWEN_ASR_MODEL.to_string()),
                    language: Some(source_language.to_string()),
                },
                turn_detection: None,
                translation: Some(TranslationConfig {
                    language: target_language.to_string(),
                }),
            },
        }
    }
}

impl AudioAppendEvent {
    pub fn new(event_id: String, audio: String) -> Self {
        Self {
            event_id,
            event_type: "input_audio_buffer.append".to_string(),
            audio,
        }
    }
}

impl SessionFinishEvent {
    pub fn new(event_id: String) -> Self {
        Self {
            event_id,
            event_type: "session.finish".to_string(),
        }
    }
}

impl FunRunTaskEvent {
    pub fn new(task_id: String) -> Self {
        Self {
            header: FunClientHeader {
                action: "run-task".to_string(),
                task_id,
                streaming: "duplex".to_string(),
            },
            payload: FunRunTaskPayload {
                task_group: "audio".to_string(),
                task: "asr".to_string(),
                function: "recognition".to_string(),
                model: FUN_ASR_MODEL.to_string(),
                parameters: FunAsrParameters {
                    format: "pcm".to_string(),
                    sample_rate: 16000,
                },
                input: serde_json::json!({}),
            },
        }
    }
}

impl FunFinishTaskEvent {
    pub fn new(task_id: String) -> Self {
        Self {
            header: FunClientHeader {
                action: "finish-task".to_string(),
                task_id,
                streaming: "duplex".to_string(),
            },
            payload: FunFinishTaskPayload {
                input: serde_json::json!({}),
            },
        }
    }
}

impl ServerError {
    pub fn text(&self) -> String {
        match (&self.code, &self.message, &self.param) {
            (Some(code), Some(message), Some(param)) => format!("{code}: {message} ({param})"),
            (Some(code), Some(message), None) => format!("{code}: {message}"),
            (Some(code), None, _) => code.clone(),
            (None, Some(message), _) => message.clone(),
            _ => "unknown ASR error".to_string(),
        }
    }
}
