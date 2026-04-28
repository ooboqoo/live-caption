use futures_util::{SinkExt, StreamExt};
use tokio::sync::mpsc;
use tokio_tungstenite::{
    connect_async,
    tungstenite::{client::IntoClientRequest, Message},
};

use crate::aliyun::protocol::{ServerEvent, WsMessage};
use crate::caption::CaptionEvent;
use crate::error::AppError;

const WS_URL: &str = "wss://dashscope.aliyuncs.com/api-ws/v1/inference";

pub struct AliyunWsClient {
    task_id: String,
    api_key: String,
    translation_enabled: bool,
    target_language: String,
}

impl AliyunWsClient {
    pub fn new(api_key: &str, translation_enabled: bool, target_language: &str) -> Self {
        Self {
            task_id: uuid::Uuid::new_v4().simple().to_string(),
            api_key: api_key.to_string(),
            translation_enabled,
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
        let _ = ws_tx.send("connecting WebSocket".to_string()).await;
        let mut request = WS_URL
            .into_client_request()
            .map_err(|e| AppError::WebSocket(e.to_string()))?;
        let headers = request.headers_mut();
        headers.insert(
            "Authorization",
            format!("bearer {}", self.api_key)
                .parse()
                .map_err(|e| AppError::WebSocket(format!("invalid Authorization header: {e}")))?,
        );
        headers.insert(
            "user-agent",
            "LiveCaption/0.1.0 (desktop)"
                .parse()
                .map_err(|e| AppError::WebSocket(format!("invalid user-agent header: {e}")))?,
        );
        headers.insert(
            "X-DashScope-DataInspection",
            "enable"
                .parse()
                .map_err(|e| AppError::WebSocket(format!("invalid data inspection header: {e}")))?,
        );

        let (ws_stream, _) = connect_async(request)
            .await
            .map_err(|e| AppError::WebSocket(e.to_string()))?;

        let (mut write, mut read) = ws_stream.split();
        let _ = ws_tx.send("WebSocket connected".to_string()).await;

        let run_task_msg = WsMessage::run_task(
            &self.task_id,
            self.translation_enabled,
            &self.target_language,
        );
        let json = serde_json::to_string(&run_task_msg)?;
        write
            .send(Message::Text(json.into()))
            .await
            .map_err(|e| AppError::WebSocket(e.to_string()))?;
        let _ = ws_tx.send("run-task sent".to_string()).await;

        let mut task_started = false;
        let mut audio_chunks_sent = 0usize;
        let mut audio_bytes_sent = 0usize;

        loop {
            tokio::select! {
                Some(msg) = read.next() => {
                    let msg = msg.map_err(|e| AppError::WebSocket(e.to_string()))?;
                    match msg {
                        Message::Text(text) => {
                            eprintln!("[WS recv] {}", text);
                            if let Ok(event) = serde_json::from_str::<ServerEvent>(&text) {
                                match event.header.event_name().unwrap_or_default() {
                                    "task-started" => {
                                        task_started = true;
                                        eprintln!("[WS] task-started, will begin sending audio");
                                        let _ = ws_tx.send("DashScope task-started".to_string()).await;
                                    }
                                    "result-generated" => {
                                        let parsed = Self::parse_result(&event);
                                        eprintln!("[WS] result-generated → parse_result={:?}", parsed);
                                        let _ = ws_tx.send("DashScope result-generated".to_string()).await;
                                        if let Some(caption) = parsed {
                                            let _ = caption_tx.send(caption).await;
                                        }
                                    }
                                    "task-finished" => {
                                        let _ = ws_tx.send("DashScope task-finished".to_string()).await;
                                        break;
                                    }
                                    "task-failed" => {
                                        let err_msg = event.header.error_text();
                                        return Err(AppError::Api(err_msg));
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
                Some(audio_chunk) = audio_rx.recv(), if task_started => {
                    let chunk_len = audio_chunk.len();
                    if audio_chunks_sent == 0 {
                        eprintln!("[WS] sending first audio chunk: {} bytes", chunk_len);
                    }
                    write
                        .send(Message::Binary(audio_chunk.into()))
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
                    let finish_msg = WsMessage::finish_task(&self.task_id);
                    let json = serde_json::to_string(&finish_msg)?;
                    let _ = write.send(Message::Text(json.into())).await;
                    break;
                }
            }
        }

        Ok(())
    }

    fn parse_result(event: &ServerEvent) -> Option<CaptionEvent> {
        let payload = event.payload.as_ref()?;
        let output = payload.output.as_ref()?;
        let sentence = output
            .transcription
            .as_ref()
            .or(output.sentence.as_ref())?;

        let text = sentence.text.clone().unwrap_or_default();
        let translation_item = output.translations.first();
        let is_final = sentence
            .sentence_end
            .or_else(|| translation_item.and_then(|t| t.sentence_end))
            .unwrap_or(false);
        let translation = translation_item
            .and_then(|t| t.text.clone());
        let sentence_id = sentence
            .sentence_id
            .or_else(|| translation_item.and_then(|t| t.sentence_id));

        if text.is_empty() && translation.as_deref().unwrap_or_default().is_empty() {
            return None;
        }

        Some(CaptionEvent {
            transcription: text,
            translation,
            is_final,
            sentence_id,
            diagnostic: false,
        })
    }
}
