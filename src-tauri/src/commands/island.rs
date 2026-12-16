use cova_core::dock::IslandPlacement;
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

/// Adanın kenarı ve pencere içindeki yatay merkezi (arayüz açılışta sorar; sonra
/// `island://placement` olayını dinler).
#[tauri::command]
pub fn island_get_placement(state: State<'_, AppState>) -> IslandPlacement {
    state.dock.lock().placement
}

/// Tutamaktan veya Alt+sürükle ile yatay sürüklemeyi başlatır.
#[tauri::command]
pub fn island_drag_start(app: AppHandle) {
    crate::window::drag_start(&app);
}

/// Sürüklemede imlecin yeni konumunu uygular (Rust imleci kendisi okur).
#[tauri::command]
pub fn island_drag_move(app: AppHandle) {
    crate::window::drag_move(&app);
}

/// Sürüklemeyi bitirir ve konumu kaydeder.
#[tauri::command]
pub fn island_drag_end(app: AppHandle) {
    crate::window::drag_end(&app);
}
