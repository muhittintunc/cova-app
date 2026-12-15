//! Ayarlar > Tarayıcı köprüsü komutları.

use cova_core::bridge::{BridgeStatus, PairingInfo};
use cova_platform::ExternalReading;
use serde_json::json;
use tauri::{AppHandle, Manager, State};

use crate::error::{CmdResult, CommandError};
use crate::state::AppState;

#[tauri::command]
pub fn bridge_status(state: State<'_, AppState>) -> BridgeStatus {
    state.bridge.status()
}

/// Köprüyü açar/kapatır ve ayara yazar. Açıkken yalnızca 127.0.0.1 dinlenir.
#[tauri::command]
pub async fn bridge_set_enabled(app: AppHandle, enabled: bool) -> CmdResult<BridgeStatus> {
    if enabled {
        crate::license::require(&app, cova_core::license::Feature::AiBridge)?;
    }
    crate::update_settings(&app, &json!({ "bridge": { "enabled": enabled } }))?;
    crate::bridge::apply(&app).await;
    Ok(app.state::<AppState>().bridge.status())
}

/// 5 dakika geçerli, 8 karakterlik tek kullanımlık eşleştirme kodu üretir.
#[tauri::command]
pub fn bridge_start_pairing(app: AppHandle, state: State<'_, AppState>) -> CmdResult<PairingInfo> {
    crate::license::require(&app, cova_core::license::Feature::AiBridge)?;
    state
        .bridge
        .start_pairing()
        .map_err(|e| CommandError::Bridge(e.to_string()))
}

#[tauri::command]
pub fn bridge_cancel_pairing(state: State<'_, AppState>) {
    state.bridge.cancel_pairing();
}

/// Eşleşmeyi kaldırır: belirteç özeti silinir, bağlı uzantı ayrılır.
#[tauri::command]
pub fn bridge_unpair(app: AppHandle) -> CmdResult<BridgeStatus> {
    let state = app.state::<AppState>();
    state
        .bridge
        .unpair()
        .map_err(|e| CommandError::Bridge(e.to_string()))?;
    state.services.ai.ingest(ExternalReading::Disconnected);
    crate::update_settings(&app, &json!({ "bridge": { "extensionId": null } }))?;
    Ok(state.bridge.status())
}
