use std::path::PathBuf;
use std::sync::Arc;

use agent_voice_core::{
    default_data_dir, generate_integration_snippets, EngineStatus, IntegrationSnippet,
    SanitizePreview, SpeakRequest, SpeechHistoryItem, StructuredError, VoiceEngine, VoiceError,
    VoiceInfo, VoiceSettings,
};
use serde::Serialize;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

struct AppState {
    engine: Arc<VoiceEngine>,
}

fn map_err(err: VoiceError) -> StructuredError {
    err.to_structured()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppMeta {
    version: String,
    data_dir: String,
    cli_path: String,
    platform: String,
}

fn resolve_cli_binary_path() -> String {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = if cfg!(windows) {
                dir.join("agent-voice.exe")
            } else {
                dir.join("agent-voice")
            };
            if candidate.is_file() {
                return candidate.to_string_lossy().to_string();
            }
        }
    }
    if cfg!(windows) {
        "agent-voice.exe".to_string()
    } else {
        "agent-voice".to_string()
    }
}

#[tauri::command]
fn get_app_meta(state: State<'_, AppState>) -> AppMeta {
    AppMeta {
        version: env!("CARGO_PKG_VERSION").to_string(),
        data_dir: state.engine.data_dir().to_string_lossy().to_string(),
        cli_path: resolve_cli_binary_path(),
        platform: std::env::consts::OS.to_string(),
    }
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Result<VoiceSettings, StructuredError> {
    state.engine.get_settings().map_err(map_err)
}

#[tauri::command]
fn save_settings(
    state: State<'_, AppState>,
    settings: VoiceSettings,
) -> Result<VoiceSettings, StructuredError> {
    state.engine.save_settings(settings).map_err(map_err)
}

#[tauri::command]
fn set_muted(state: State<'_, AppState>, muted: bool) -> Result<VoiceSettings, StructuredError> {
    state.engine.set_muted(muted).map_err(map_err)
}

#[tauri::command]
fn list_voices(state: State<'_, AppState>) -> Result<Vec<VoiceInfo>, StructuredError> {
    state.engine.list_voices().map_err(map_err)
}

#[tauri::command]
fn preview_sanitize(
    state: State<'_, AppState>,
    raw_text: String,
) -> Result<SanitizePreview, StructuredError> {
    state.engine.preview_sanitize(&raw_text).map_err(map_err)
}

#[tauri::command]
fn speak(
    state: State<'_, AppState>,
    request: SpeakRequest,
) -> Result<SpeechHistoryItem, StructuredError> {
    state.engine.speak(request).map_err(map_err)
}

#[tauri::command]
fn stop_speaking(
    state: State<'_, AppState>,
    clear_queue: Option<bool>,
) -> Result<(), StructuredError> {
    state
        .engine
        .stop(clear_queue.unwrap_or(true))
        .map_err(map_err)
}

#[tauri::command]
fn get_status(state: State<'_, AppState>) -> Result<EngineStatus, StructuredError> {
    state.engine.get_status().map_err(map_err)
}

#[tauri::command]
fn list_history(
    state: State<'_, AppState>,
    query: Option<String>,
    source_filter: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<SpeechHistoryItem>, StructuredError> {
    state
        .engine
        .list_history(query.as_deref(), source_filter.as_deref(), limit.unwrap_or(100))
        .map_err(map_err)
}

#[tauri::command]
fn clear_history(state: State<'_, AppState>) -> Result<u64, StructuredError> {
    state.engine.clear_history().map_err(map_err)
}

#[tauri::command]
fn get_integration_snippets() -> Vec<IntegrationSnippet> {
    generate_integration_snippets(&resolve_cli_binary_path())
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let open_item = MenuItem::with_id(app, "tray_open", "Open Agent Voice", true, None::<&str>)?;
    let stop_item = MenuItem::with_id(app, "tray_stop", "Stop Speaking", true, None::<&str>)?;
    let mute_item = MenuItem::with_id(app, "tray_mute", "Mute / Unmute", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "tray_quit", "Quit Agent Voice", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&open_item, &stop_item, &mute_item, &quit_item])?;

    let mut builder = TrayIconBuilder::with_id("agent-voice-tray")
        .tooltip("Agent Voice — Local AI Speech Engine")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "tray_open" => show_main_window(app),
            "tray_stop" => {
                if let Some(state) = app.try_state::<AppState>() {
                    let _ = state.engine.stop(true);
                }
            }
            "tray_mute" => {
                if let Some(state) = app.try_state::<AppState>() {
                    if let Ok(settings) = state.engine.get_settings() {
                        let _ = state.engine.set_muted(!settings.muted);
                    }
                }
            }
            "tray_quit" => {
                if let Some(state) = app.try_state::<AppState>() {
                    state.engine.shutdown();
                }
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    let _ = builder.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let custom_dir = std::env::var("AGENT_VOICE_DATA_DIR")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(default_data_dir);

            let engine = VoiceEngine::open(Some(custom_dir))
                .map_err(|e| format!("Failed to initialize Agent Voice: {}", e))?;

            let handle_for_events = app.handle().clone();
            engine.set_event_listener(move |ev| {
                let _ = handle_for_events.emit("agent-voice://event", &ev);
            });

            app.manage(AppState { engine });
            let _ = setup_tray(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let minimize_to_tray = window
                    .app_handle()
                    .try_state::<AppState>()
                    .and_then(|st| st.engine.get_settings().ok())
                    .map(|s| s.minimize_to_tray)
                    .unwrap_or(false);

                if minimize_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_app_meta,
            get_settings,
            save_settings,
            set_muted,
            list_voices,
            preview_sanitize,
            speak,
            stop_speaking,
            get_status,
            list_history,
            clear_history,
            get_integration_snippets,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Agent Voice");
}
