pub mod aliyun;
pub mod audio;
pub mod caption;
pub mod commands;
pub mod config;
pub mod error;

use caption::state::new_shared_state;
use caption::CaptionStatus;
use config::store::ConfigStore;
use std::sync::Once;
use tauri::{Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

static RUSTLS_INIT: Once = Once::new();

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    RUSTLS_INIT.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(new_shared_state())
        .invoke_handler(tauri::generate_handler![
            commands::get_config,
            commands::save_config,
            commands::get_audio_devices,
            commands::set_audio_device,
            commands::get_caption_status,
            commands::start_caption,
            commands::stop_caption,
        ])
        .setup(|app| {
            register_global_shortcut(app.handle())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                if window.label() == "main" {
                    std::process::exit(0);
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn register_global_shortcut(app: &tauri::AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let app_dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."));
    let store = ConfigStore::new(app_dir);
    let config = store.load().unwrap_or_default();

    if let Ok(shortcut) = config.shortcut_toggle.parse::<Shortcut>() {
        let handle = app.clone();
        app.global_shortcut().on_shortcut(shortcut, move |_app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                let handle = handle.clone();
                tauri::async_runtime::spawn(async move {
                    toggle_caption(&handle).await;
                });
            }
        })?;
        log::info!("Global shortcut registered: {}", config.shortcut_toggle);
    } else {
        log::warn!("Invalid shortcut string: {}", config.shortcut_toggle);
    }

    Ok(())
}

pub fn re_register_global_shortcut(app: &tauri::AppHandle, old_shortcut: &str, new_shortcut: &str) {
    if let Ok(old) = old_shortcut.parse::<Shortcut>() {
        let _ = app.global_shortcut().unregister(old);
    }

    if let Ok(shortcut) = new_shortcut.parse::<Shortcut>() {
        let handle = app.clone();
        let result = app.global_shortcut().on_shortcut(shortcut, move |_app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                let handle = handle.clone();
                tauri::async_runtime::spawn(async move {
                    toggle_caption(&handle).await;
                });
            }
        });
        match result {
            Ok(_) => log::info!("Global shortcut re-registered: {}", new_shortcut),
            Err(e) => log::warn!("Failed to register shortcut '{}': {}", new_shortcut, e),
        }
    } else {
        log::warn!("Invalid shortcut string: {}", new_shortcut);
    }
}

async fn toggle_caption(app: &tauri::AppHandle) {
    let state = app.state::<caption::state::SharedCaptionState>();
    let current_status = {
        let s = state.lock().await;
        s.status
    };

    match current_status {
        CaptionStatus::Running | CaptionStatus::Connecting => {
            let mut s = state.lock().await;
            if let Some(tx) = s.stop_tx.take() {
                let _ = tx.send(()).await;
            }
            if let Some(tx) = s.audio_stop_tx.take() {
                let _ = tx.send(());
            }
            s.status = CaptionStatus::Idle;
            let _ = app.emit("caption:status", CaptionStatus::Idle);
        }
        CaptionStatus::Idle | CaptionStatus::Error => {
            let _ = app.emit("caption:shortcut-toggle", "start");
        }
    }
}
