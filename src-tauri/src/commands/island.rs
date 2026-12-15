use cova_core::model::{IslandSnapshot, LogicalRect};
use tauri::{AppHandle, State};

use crate::state::AppState;

#[tauri::command]
pub fn island_get_snapshot(state: State<'_, AppState>) -> IslandSnapshot {
    state.runtime.snapshot()
}

/// Arayüz adanın o anki dış sınırını (pencereye göre mantıksal piksel) bildirir.
/// Tıklama geçişi bu dikdörtgene göre açılıp kapanır.
#[tauri::command]
pub fn island_set_hit_region(state: State<'_, AppState>, rect: LogicalRect) {
    state.pointer.lock().set_region(rect);
}

#[tauri::command]
pub fn island_hide(app: AppHandle) {
    crate::set_island_visible(&app, false);
}
