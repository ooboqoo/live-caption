use std::fs::OpenOptions;
use std::io::Write;
use std::sync::mpsc as std_mpsc;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc;

use crate::aliyun::websocket::AliyunWsClient;
use crate::audio::capture::{list_input_devices, AudioCapture, AudioDeviceInfo};
#[cfg(target_os = "macos")]
use crate::audio::system_capture;
use crate::caption::state::SharedCaptionState;
use crate::caption::{CaptionEvent, CaptionStatus};
use crate::config::store::ConfigStore;
use crate::config::AppConfig;

#[tauri::command]
pub async fn get_config(app: AppHandle) -> Result<AppConfig, String> {
    let store = config_store(&app);
    store.load().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn save_config(app: AppHandle, config: AppConfig) -> Result<(), String> {
    let store = config_store(&app);
    let old_config = store.load().unwrap_or_default();
    store.save(&config).map_err(|e| e.to_string())?;
    let _ = app.emit("config:update", &config);

    if old_config.shortcut_toggle != config.shortcut_toggle {
        crate::re_register_global_shortcut(
            &app,
            &old_config.shortcut_toggle,
            &config.shortcut_toggle,
        );
    }
    Ok(())
}

#[tauri::command]
pub async fn get_audio_devices() -> Result<Vec<AudioDeviceInfo>, String> {
    list_input_devices().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_audio_device(app: AppHandle, device_id: String) -> Result<(), String> {
    let store = config_store(&app);
    let mut config = store.load().map_err(|e| e.to_string())?;
    config.audio_device_id = if device_id.is_empty() {
        None
    } else {
        Some(device_id)
    };
    store.save(&config).map_err(|e| e.to_string())?;
    let _ = app.emit("config:update", &config);
    Ok(())
}

#[tauri::command]
pub async fn get_caption_status(
    state: tauri::State<'_, SharedCaptionState>,
) -> Result<CaptionStatus, String> {
    let s = state.lock().await;
    Ok(s.status)
}

#[tauri::command]
pub async fn start_caption(
    app: AppHandle,
    state: tauri::State<'_, SharedCaptionState>,
) -> Result<(), String> {
    {
        let s = state.lock().await;
        if s.status == CaptionStatus::Running || s.status == CaptionStatus::Connecting {
            return Ok(());
        }
    }

    let store = config_store(&app);
    let config = store.load().map_err(|e| e.to_string())?;

    if config.api_key.is_empty() {
        let mut s = state.lock().await;
        s.status = CaptionStatus::Error;
        let _ = app.emit("caption:status", CaptionStatus::Error);
        return Err("请先配置 API Key".to_string());
    }

    let audio_device_id = config.audio_device_id.clone();
    let (capture_audio_tx, mut capture_audio_rx) = mpsc::channel::<Vec<u8>>(64);
    let (audio_tx, audio_rx) = mpsc::channel::<Vec<u8>>(64);
    let (capture_ready_tx, capture_ready_rx) = std_mpsc::channel::<Result<(), String>>();
    let (audio_stop_tx, audio_stop_rx) = std_mpsc::channel::<()>();

    start_capture_thread(
        audio_device_id,
        capture_audio_tx,
        capture_ready_tx,
        audio_stop_rx,
    );

    let capture_ready =
        tokio::task::spawn_blocking(move || capture_ready_rx.recv_timeout(Duration::from_secs(5)))
            .await
            .map_err(|e| e.to_string())?;

    match capture_ready {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            let mut s = state.lock().await;
            s.status = CaptionStatus::Error;
            let _ = app.emit("caption:status", CaptionStatus::Error);
            return Err(e);
        }
        Err(_) => {
            let mut s = state.lock().await;
            s.status = CaptionStatus::Error;
            let _ = app.emit("caption:status", CaptionStatus::Error);
            return Err("音频设备启动超时".to_string());
        }
    }

    let (stop_tx, stop_rx) = mpsc::channel::<()>(1);
    {
        let mut s = state.lock().await;
        if s.status == CaptionStatus::Running || s.status == CaptionStatus::Connecting {
            let _ = audio_stop_tx.send(());
            return Ok(());
        }

        s.status = CaptionStatus::Connecting;
        s.stop_tx = Some(stop_tx);
        s.audio_stop_tx = Some(audio_stop_tx.clone());
        let _ = app.emit("caption:status", CaptionStatus::Connecting);
    }

    let (caption_tx, mut caption_rx) = mpsc::channel::<CaptionEvent>(32);
    let (ws_tx, mut ws_rx) = mpsc::channel::<String>(32);

    let app_handle = app.clone();
    let app_for_audio = app.clone();
    let state_for_ws = state.inner().clone();
    let app_for_ws = app.clone();
    let audio_stop_for_ws = audio_stop_tx.clone();

    tokio::spawn(async move {
        let mut last_emit = Instant::now();
        let mut chunk_count = 0usize;
        let mut debug_dump = DebugPcmDump::new(cfg!(debug_assertions));
        let first_chunk_timer = tokio::time::sleep(Duration::from_secs(5));
        tokio::pin!(first_chunk_timer);

        loop {
            let chunk = tokio::select! {
                chunk = capture_audio_rx.recv() => {
                    let Some(chunk) = chunk else {
                        break;
                    };
                    chunk
                }
                _ = &mut first_chunk_timer, if chunk_count == 0 => {
                    let _ = app_for_audio.emit(
                        "caption:audio-source",
                        "ScreenCaptureKit 已启动，但 5 秒内没有收到系统音频数据",
                    );
                    first_chunk_timer
                        .as_mut()
                        .reset(tokio::time::Instant::now() + Duration::from_secs(86_400));
                    continue;
                }
            };

            chunk_count += 1;
            if chunk_count == 1 {
                let _ = app_for_audio.emit("caption:audio-source", "received first audio chunk");
            }
            debug_dump.write(&chunk);

            if last_emit.elapsed() >= Duration::from_millis(500) {
                let level = pcm_level(&chunk);
                let _ = app_for_audio.emit(
                    "caption:audio-level",
                    serde_json::json!({
                        "level": level,
                        "chunks": chunk_count,
                        "bytes": chunk.len(),
                        "dump_path": debug_dump.path(),
                        "dump_bytes": debug_dump.bytes_written,
                    }),
                );
                if chunk_count % 20 == 0 {
                    log::info!(
                        "audio capture active: chunks={}, bytes={}, level={:.4}",
                        chunk_count,
                        chunk.len(),
                        level
                    );
                }
                last_emit = Instant::now();
            }

            if audio_tx.send(chunk).await.is_err() {
                break;
            }
        }
    });

    // WebSocket task
    let ws_client = AliyunWsClient::new(
        &config.api_key,
        config.asr_model,
        config.translation_enabled,
        config.translation_only,
        &config.source_language,
        &config.target_language,
    );

    tokio::spawn(async move {
        {
            let mut s = state_for_ws.lock().await;
            s.status = CaptionStatus::Running;
            let _ = app_for_ws.emit("caption:status", CaptionStatus::Running);
        }

        let result = ws_client.run(audio_rx, caption_tx, ws_tx, stop_rx).await;
        let _ = audio_stop_for_ws.send(());

        {
            let mut s = state_for_ws.lock().await;
            match &result {
                Ok(_) => s.status = CaptionStatus::Idle,
                Err(_) => s.status = CaptionStatus::Error,
            }
            s.stop_tx = None;
            s.audio_stop_tx = None;
            if let Err(e) = &result {
                let _ = app_for_ws.emit("caption:error", e.to_string());
            }
            let _ = app_for_ws.emit("caption:status", s.status);
        }

        if let Err(e) = result {
            log::error!("WebSocket error: {}", e);
        }
    });

    // Caption event forwarding
    tokio::spawn(async move {
        while let Some(event) = caption_rx.recv().await {
            eprintln!("[caption forward] {:?}", event);
            let _ = app_handle.emit("caption:update", &event);
        }
        eprintln!("[caption forward] channel closed");
    });

    let app_for_ws_status = app.clone();
    tokio::spawn(async move {
        while let Some(message) = ws_rx.recv().await {
            let _ = app_for_ws_status.emit("caption:ws", message);
        }
    });

    Ok(())
}

#[tauri::command]
pub async fn stop_caption(
    app: AppHandle,
    state: tauri::State<'_, SharedCaptionState>,
) -> Result<(), String> {
    let mut s = state.lock().await;
    if let Some(tx) = s.stop_tx.take() {
        let _ = tx.send(()).await;
    }
    if let Some(tx) = s.audio_stop_tx.take() {
        let _ = tx.send(());
    }
    s.status = CaptionStatus::Idle;
    let _ = app.emit("caption:status", CaptionStatus::Idle);
    Ok(())
}

fn config_store(app: &AppHandle) -> ConfigStore {
    let app_dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."));
    ConfigStore::new(app_dir)
}

fn pcm_level(bytes: &[u8]) -> f32 {
    let mut peak = 0i32;
    for sample in bytes.chunks_exact(2) {
        let value = i16::from_le_bytes([sample[0], sample[1]]) as i32;
        let value = value.abs();
        peak = peak.max(value);
    }
    peak as f32 / i16::MAX as f32
}

fn start_capture_thread(
    audio_device_id: Option<String>,
    audio_tx: mpsc::Sender<Vec<u8>>,
    ready_tx: std_mpsc::Sender<Result<(), String>>,
    stop_rx: std_mpsc::Receiver<()>,
) {
    std::thread::spawn(move || {
        #[cfg(target_os = "macos")]
        if audio_device_id.is_none() {
            system_capture::run_until_stopped(audio_tx, ready_tx, stop_rx);
            return;
        }

        match AudioCapture::start(audio_device_id.as_deref(), audio_tx) {
            Ok(_capture) => {
                let _ = ready_tx.send(Ok(()));
                let _ = stop_rx.recv();
            }
            Err(e) => {
                let _ = ready_tx.send(Err(e.to_string()));
            }
        }
    });
}

struct DebugPcmDump {
    file: Option<std::fs::File>,
    bytes_written: usize,
    max_bytes: usize,
    path: Option<std::path::PathBuf>,
}

impl DebugPcmDump {
    fn new(enabled_by_default: bool) -> Self {
        let enabled = std::env::var("LIVE_CAPTION_DUMP_PCM")
            .map(|value| value == "1" || value.eq_ignore_ascii_case("true"))
            .unwrap_or(enabled_by_default);

        if !enabled {
            return Self {
                file: None,
                bytes_written: 0,
                max_bytes: 0,
                path: None,
            };
        }

        let path = std::path::PathBuf::from("/tmp/live-caption-16k-mono.pcm");
        let file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&path)
            .ok();

        if file.is_some() {
            log::info!("dumping 16k mono PCM to {}", path.display());
        }

        Self {
            file,
            bytes_written: 0,
            max_bytes: 16_000 * 2 * 10,
            path: Some(path),
        }
    }

    fn write(&mut self, bytes: &[u8]) {
        if self.bytes_written >= self.max_bytes {
            return;
        }

        let Some(file) = self.file.as_mut() else {
            return;
        };

        let remaining = self.max_bytes - self.bytes_written;
        let bytes = &bytes[..bytes.len().min(remaining)];
        if file.write_all(bytes).is_ok() {
            self.bytes_written += bytes.len();
        }
    }

    fn path(&self) -> Option<String> {
        self.path.as_ref().map(|path| path.display().to_string())
    }
}
