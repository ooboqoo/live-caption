pub mod aliyun;
pub mod audio;
pub mod caption;
pub mod commands;
pub mod config;
pub mod error;

use caption::state::new_shared_state;
use std::sync::Once;

static RUSTLS_INIT: Once = Once::new();

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    RUSTLS_INIT.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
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
