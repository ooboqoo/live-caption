use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use base64::{engine::general_purpose, Engine as _};
use futures_util::{SinkExt, StreamExt};
use tokio::sync::mpsc;
use tokio_tungstenite::{
    connect_async,
    tungstenite::{client::IntoClientRequest, Message},
};

use crate::aliyun::protocol::{
    AudioAppendEvent, ServerEvent, SessionFinishEvent, SessionUpdateEvent, QWEN_ASR_MODEL,
    QWEN_LIVE_TRANSLATE_MODEL,
};
use crate::caption::CaptionEvent;
use crate::error::AppError;

const WS_BASE_URL: &str = "wss://dashscope.aliyuncs.com/api-ws/v1/realtime";

pub struct AliyunWsClient {
    task_id: String,
    api_key: String,
    translation_enabled: bool,
    source_language: String,
    target_language: String,
}

impl AliyunWsClient {
    pub fn new(
        api_key: &str,
        translation_enabled: bool,
        source_language: &str,
        target_language: &str,
    ) -> Self {
        Self {
            task_id: uuid::Uuid::new_v4().simple().to_string(),
            api_key: api_key.to_string(),
            translation_enabled,
            source_language: source_language.to_string(),
            target_language: target_language.to_string(),
        }
    }

    pub async fn run(
        self,
        mut audio_rx: mpsc::Receiver<Vec<u8>>,
        caption_tx: mpsc::Sender<CaptionEvent>,
        ws_tx: mpsc::Sender<String>,
        mut stop_rx: mpsc::Receiver<()>,
    ) -> Result<(), AppError> {
        let model = self.model();
        let _ = ws_tx.send(format!("connecting {model} WebSocket")).await;
        let ws_url = format!("{WS_BASE_URL}?model={model}");
        let mut request = ws_url
            .as_str()
            .into_client_request()
            .map_err(|e| AppError::WebSocket(e.to_string()))?;
        let headers = request.headers_mut();
        headers.insert(
            "Authorization",
            format!("Bearer {}", self.api_key)
                .parse()
                .map_err(|e| AppError::WebSocket(format!("invalid Authorization header: {e}")))?,
        );
        if !self.translation_enabled {
            headers.insert(
                "OpenAI-Beta",
                "realtime=v1"
                    .parse()
                    .map_err(|e| AppError::WebSocket(format!("invalid OpenAI-Beta header: {e}")))?,
            );
        }
        headers.insert(
            "user-agent",
            "LiveCaption/0.1.0 (desktop)"
                .parse()
                .map_err(|e| AppError::WebSocket(format!("invalid user-agent header: {e}")))?,
        );

        let (ws_stream, _) = connect_async(request)
            .await
            .map_err(|e| AppError::WebSocket(e.to_string()))?;

        let (mut write, mut read) = ws_stream.split();
        let _ = ws_tx.send(format!("{model} WebSocket connected")).await;

        let session_update = if self.translation_enabled {
            SessionUpdateEvent::live_translate(
                self.next_event_id("session_update"),
                self.source_language.as_str(),
                self.target_language.as_str(),
            )
        } else {
            SessionUpdateEvent::asr(self.next_event_id("session_update"))
        };
        let json = serde_json::to_string(&session_update)?;
        write
            .send(Message::Text(json.into()))
            .await
            .map_err(|e| AppError::WebSocket(e.to_string()))?;
        let _ = ws_tx.send("session.update sent".to_string()).await;

        let mut audio_chunks_sent = 0usize;
        let mut audio_bytes_sent = 0usize;
        let mut last_source_sentence_id = None;

        loop {
            tokio::select! {
                Some(msg) = read.next() => {
                    let msg = msg.map_err(|e| AppError::WebSocket(e.to_string()))?;
                    match msg {
                        Message::Text(text) => {
                            eprintln!("[{model} recv] {}", text);
                            if let Ok(event) = serde_json::from_str::<ServerEvent>(&text) {
                                match event.event_type.as_str() {
                                    "session.created" => {
                                        let _ = ws_tx.send(format!("{model} session.created")).await;
                                    }
                                    "session.updated" => {
                                        let _ = ws_tx.send(format!("{model} session.updated")).await;
                                    }
                                    "input_audio_buffer.speech_started" => {
                                        last_source_sentence_id = None;
                                        let _ = ws_tx.send(format!("{model} speech_started")).await;
                                    }
                                    "input_audio_buffer.speech_stopped" => {
                                        let _ = ws_tx.send(format!("{model} speech_stopped")).await;
                                    }
                                    "conversation.item.input_audio_transcription.text"
                                    | "conversation.item.input_audio_transcription.completed" => {
                                        let parsed = Self::parse_source_result(&event);
                                        eprintln!("[{model}] parse_source_result={:?}", parsed);
                                        if let Some(caption) = parsed {
                                            if let Some(sentence_id) = caption.sentence_id {
                                                last_source_sentence_id = Some(sentence_id);
                                            }
                                            let _ = caption_tx.send(caption).await;
                                        }
                                    }
                                    "response.text.text"
                                    | "response.text.done"
                                    | "response.audio_transcript.text"
                                    | "response.audio_transcript.done" => {
                                        let parsed = Self::parse_translation_result(
                                            &event,
                                            last_source_sentence_id,
                                        );
                                        eprintln!("[{model}] parse_translation_result={:?}", parsed);
                                        if let Some(caption) = parsed {
                                            let _ = caption_tx.send(caption).await;
                                        }
                                    }
                                    "conversation.item.input_audio_transcription.failed" => {
                                        return Err(AppError::Api(Self::event_error_text(&event)));
                                    }
                                    "error" => {
                                        return Err(AppError::Api(Self::event_error_text(&event)));
                                    }
                                    "session.finished" => {
                                        let _ = ws_tx.send(format!("{model} session.finished")).await;
                                        break;
                                    }
                                    _ => {}
                                }
                            }
                        }
                        Message::Close(frame) => {
                            if let Some(frame) = frame {
                                return Err(AppError::WebSocket(format!(
                                    "connection closed: {} {}",
                                    frame.code, frame.reason
                                )));
                            }
                            break;
                        }
                        _ => {}
                    }
                }
                Some(audio_chunk) = audio_rx.recv() => {
                    let chunk_len = audio_chunk.len();
                    if audio_chunks_sent == 0 {
                        eprintln!("[{model}] sending first audio chunk: {} bytes", chunk_len);
                    }

                    let audio = general_purpose::STANDARD.encode(&audio_chunk);
                    let append_event = AudioAppendEvent::new(
                        self.next_event_id("audio"),
                        audio,
                    );
                    let json = serde_json::to_string(&append_event)?;
                    write
                        .send(Message::Text(json.into()))
                        .await
                        .map_err(|e| AppError::WebSocket(e.to_string()))?;
                    audio_chunks_sent += 1;
                    audio_bytes_sent += chunk_len;
                    if audio_chunks_sent == 1 || audio_chunks_sent % 50 == 0 {
                        let _ = ws_tx
                            .send(format!(
                                "audio sent chunks={} bytes={}",
                                audio_chunks_sent, audio_bytes_sent
                            ))
                            .await;
                    }
                }
                _ = stop_rx.recv() => {
                    let finish_event = SessionFinishEvent::new(self.next_event_id("finish"));
                    let json = serde_json::to_string(&finish_event)?;
                    let _ = write.send(Message::Text(json.into())).await;
                    let _ = ws_tx.send("session.finish sent".to_string()).await;
                    break;
                }
            }
        }

        Ok(())
    }

    fn parse_source_result(event: &ServerEvent) -> Option<CaptionEvent> {
        let is_final = event.event_type == "conversation.item.input_audio_transcription.completed";
        let text = if is_final {
            event.transcript.clone().unwrap_or_default()
        } else {
            let confirmed = event.text.as_deref().unwrap_or_default();
            let stash = event.stash.as_deref().unwrap_or_default();
            format!("{confirmed}{stash}")
        };

        if text.trim().is_empty() {
            return None;
        }

        Some(CaptionEvent {
            transcription: text,
            translation: None,
            is_final,
            sentence_id: event
                .item_id
                .as_deref()
                .map(Self::stable_sentence_id)
                .or(event.content_index),
            diagnostic: false,
        })
    }

    fn parse_translation_result(
        event: &ServerEvent,
        last_source_sentence_id: Option<i64>,
    ) -> Option<CaptionEvent> {
        let is_final = event.event_type == "response.text.done"
            || event.event_type == "response.audio_transcript.done";
        let translation = if is_final {
            event
                .text
                .clone()
                .or_else(|| event.transcript.clone())
                .unwrap_or_default()
        } else {
            let confirmed = event
                .text
                .as_deref()
                .or(event.transcript.as_deref())
                .unwrap_or_default();
            let stash = event.stash.as_deref().unwrap_or_default();
            format!("{confirmed}{stash}")
        };

        if translation.trim().is_empty() {
            return None;
        }

        Some(CaptionEvent {
            transcription: String::new(),
            translation: Some(translation),
            is_final,
            sentence_id: event
                .item_id
                .as_deref()
                .map(Self::stable_sentence_id)
                .or(last_source_sentence_id)
                .or_else(|| {
                    event
                        .response_id
                        .as_deref()
                        .map(Self::stable_sentence_id)
                        .or(event.content_index)
                }),
            diagnostic: false,
        })
    }

    fn model(&self) -> &'static str {
        if self.translation_enabled {
            QWEN_LIVE_TRANSLATE_MODEL
        } else {
            QWEN_ASR_MODEL
        }
    }

    fn next_event_id(&self, kind: &str) -> String {
        format!(
            "event_{}_{}_{}",
            self.task_id,
            kind,
            uuid::Uuid::new_v4().simple()
        )
    }

    fn stable_sentence_id(item_id: &str) -> i64 {
        let mut hasher = DefaultHasher::new();
        item_id.hash(&mut hasher);
        (hasher.finish() & 0x7fff_ffff) as i64
    }

    fn event_error_text(event: &ServerEvent) -> String {
        event
            .error
            .as_ref()
            .map(|error| error.text())
            .unwrap_or_else(|| format!("Qwen ASR event failed: {}", event.event_type))
    }
}
