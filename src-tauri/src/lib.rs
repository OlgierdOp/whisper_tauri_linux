mod recorder;
mod sounds;
mod transcriber;

use recorder::RecordingHandle;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, RunEvent,
};
use tauri_plugin_global_shortcut::GlobalShortcutExt;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum AppState {
    Idle,
    Recording,
    Processing,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Settings {
    model: String,
    language: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            model: "small".to_string(),
            language: "pl".to_string(),
        }
    }
}

struct AppData {
    state: AppState,
    recording_handle: Option<RecordingHandle>,
    settings: Settings,
}

#[tauri::command]
fn get_settings(data: tauri::State<'_, Mutex<AppData>>) -> Result<Settings, String> {
    let data = data.lock().map_err(|e| e.to_string())?;
    Ok(data.settings.clone())
}

#[tauri::command]
fn set_settings(
    data: tauri::State<'_, Mutex<AppData>>,
    model: String,
    language: String,
) -> Result<(), String> {
    let mut data = data.lock().map_err(|e| e.to_string())?;
    data.settings.model = model;
    data.settings.language = language;

    // Save settings to file
    save_settings(&data.settings)?;
    Ok(())
}

#[tauri::command]
fn get_state(data: tauri::State<'_, Mutex<AppData>>) -> Result<String, String> {
    let data = data.lock().map_err(|e| e.to_string())?;
    let state_str = match data.state {
        AppState::Idle => "idle",
        AppState::Recording => "recording",
        AppState::Processing => "processing",
    };
    Ok(state_str.to_string())
}

fn save_settings(settings: &Settings) -> Result<(), String> {
    let config_dir = dirs_config_dir().ok_or("Cannot determine config directory")?;
    std::fs::create_dir_all(&config_dir).map_err(|e| format!("Failed to create config dir: {e}"))?;
    let path = config_dir.join("settings.json");
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| format!("Failed to write settings: {e}"))
}

fn load_settings() -> Settings {
    let config_dir = match dirs_config_dir() {
        Some(d) => d,
        None => return Settings::default(),
    };
    let path = config_dir.join("settings.json");
    match std::fs::read_to_string(path) {
        Ok(json) => serde_json::from_str(&json).unwrap_or_default(),
        Err(_) => Settings::default(),
    }
}

fn dirs_config_dir() -> Option<std::path::PathBuf> {
    std::env::var("HOME")
        .ok()
        .map(|h| std::path::PathBuf::from(h).join(".config/whisper-tauri"))
}

fn toggle_recording(app: &AppHandle) {
    let data_state = app.state::<Mutex<AppData>>();
    let current_state = {
        let data = data_state.lock().unwrap();
        data.state
    };

    match current_state {
        AppState::Idle => {
            // Start recording
            match recorder::start_recording() {
                Ok(handle) => {
                    sounds::play_start_sound();
                    let mut data = data_state.lock().unwrap();
                    data.state = AppState::Recording;
                    data.recording_handle = Some(handle);
                    let _ = app.emit("recording-started", ());
                    update_tray_tooltip(app, "Whisper Tauri - Nagrywanie...");
                    eprintln!("[whisper-tauri] Recording started");
                }
                Err(e) => {
                    eprintln!("[whisper-tauri] Failed to start recording: {e}");
                    let _ = app.emit("error", format!("Błąd nagrywania: {e}"));
                }
            }
        }
        AppState::Recording => {
            // Stop recording and transcribe
            sounds::play_stop_sound();
            let handle = {
                let mut data = data_state.lock().unwrap();
                data.state = AppState::Processing;
                data.recording_handle.take()
            };
            let _ = app.emit("recording-stopped", ());
            update_tray_tooltip(app, "Whisper Tauri - Przetwarzanie...");
            eprintln!("[whisper-tauri] Recording stopped, processing...");

            if let Some(handle) = handle {
                let app_clone = app.clone();
                std::thread::spawn(move || {
                    match handle.stop() {
                        Ok(wav_path) if !wav_path.is_empty() => {
                            let (model, language) = {
                                let data = app_clone.state::<Mutex<AppData>>();
                                let data = data.lock().unwrap();
                                (data.settings.model.clone(), data.settings.language.clone())
                            };

                            match transcriber::transcribe(&wav_path, &model, &language) {
                                Ok(text) => {
                                    eprintln!("[whisper-tauri] Transcription: {text}");
                                    let _ = app_clone.emit("transcription-result", text.clone());

                                    if !text.is_empty() {
                                        if let Err(e) = transcriber::paste_text(&text) {
                                            eprintln!("[whisper-tauri] Paste error: {e}");
                                        }
                                    }
                                }
                                Err(e) => {
                                    eprintln!("[whisper-tauri] Transcription error: {e}");
                                    let _ = app_clone.emit("error", format!("Błąd transkrypcji: {e}"));
                                }
                            }
                        }
                        Ok(_) => {
                            eprintln!("[whisper-tauri] Empty WAV path");
                        }
                        Err(e) => {
                            eprintln!("[whisper-tauri] Recording stop error: {e}");
                            let _ = app_clone.emit("error", format!("Błąd: {e}"));
                        }
                    }

                    // Return to idle
                    let data = app_clone.state::<Mutex<AppData>>();
                    let mut data = data.lock().unwrap();
                    data.state = AppState::Idle;
                    update_tray_tooltip(&app_clone, "Whisper Tauri");
                });
            } else {
                let mut data = data_state.lock().unwrap();
                data.state = AppState::Idle;
                update_tray_tooltip(app, "Whisper Tauri");
            }
        }
        AppState::Processing => {
            // Ignore shortcut while processing
            eprintln!("[whisper-tauri] Still processing, ignoring shortcut");
        }
    }
}

fn update_tray_tooltip(app: &AppHandle, tooltip: &str) {
    if let Some(tray) = app.tray_by_id("main-tray") {
        let _ = tray.set_tooltip(Some(tooltip));
    }
}

pub fn run() {
    let settings = load_settings();

    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_shell::init())
        .manage(Mutex::new(AppData {
            state: AppState::Idle,
            recording_handle: None,
            settings,
        }))
        .invoke_handler(tauri::generate_handler![get_settings, set_settings, get_state])
        .setup(|app| {
            // Build tray menu
            let settings_item =
                MenuItem::with_id(app, "settings", "Ustawienia", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Zakończ", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&settings_item, &quit_item])?;

            // Build tray icon
            TrayIconBuilder::with_id("main-tray")
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Whisper Tauri")
                .menu(&menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "settings" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .build(app)?;

            // Register global shortcut Ctrl+Shift
            let app_handle = app.handle().clone();
            let shortcut = "Control+Shift+R";

            // Unregister first in case it's still registered from a previous run
            let _ = app.global_shortcut().unregister(shortcut);

            app.global_shortcut().on_shortcut(shortcut, move |_app, _shortcut, event| {
                if event.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                    toggle_recording(&app_handle);
                }
            })?;

            Ok(())
        })
        .on_window_event(|window, event| {
            // Hide window on close instead of quitting
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app_handle, event| {
            if let RunEvent::ExitRequested { api, .. } = event {
                api.prevent_exit();
            }
        });
}
