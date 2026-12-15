use cova_core::settings::Settings;
use serde_json::Value;
use tauri::{AppHandle, State};

use crate::error::CmdResult;
use crate::state::AppState;

#[tauri::command]
pub fn settings_get(state: State<'_, AppState>) -> Settings {
    state.settings()
}

/// JSON birleştirme yaması (RFC 7396) uygular, doğrular, kaydeder ve yayınlar.
#[tauri::command]
pub fn settings_update(app: AppHandle, patch: Value) -> CmdResult<Settings> {
    crate::update_settings(&app, &patch)
}
