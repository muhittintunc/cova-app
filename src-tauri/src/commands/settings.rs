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

/// Ayarları gizli alanlar çıkarılmış bir JSON yedeğine yazar (İndirilenler, yoksa
/// Masaüstü), dosyayı Gezgin'de gösterir ve yolunu döner.
#[tauri::command]
pub fn settings_export(app: AppHandle, state: State<'_, AppState>) -> CmdResult<String> {
    use tauri::Manager;
    let now = crate::diagnostics::now_secs();
    let text =
        cova_core::settings::export_backup(&state.settings(), env!("CARGO_PKG_VERSION"), now)?;
    let dir = crate::diagnostics::bundle_dir(
        app.path().download_dir().ok(),
        app.path().desktop_dir().ok(),
    );
    let path = dir.join(cova_core::settings::backup_file_name(now));
    cova_core::fsutil::write_atomic(&path, text.as_bytes()).map_err(|e| {
        crate::error::CommandError::Invalid(format!("yedek yazılamadı: {}", e.kind()))
    })?;
    tracing::info!("ayar yedeği dışa aktarıldı");
    crate::diagnostics::reveal(&path);
    Ok(path.display().to_string())
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub settings: Settings,
    /// Lisans izin vermediği için Free karşılığına çekilen özellikler.
    pub locked_features: Vec<cova_core::license::Feature>,
}

/// Yedek metnini doğrular ve uygular. Lisans bilgisi ve uzantı eşleşmesi değişmez;
/// Pro gerektiren değerler lisans yoksa Free karşılığına çekilir.
#[tauri::command]
pub fn settings_import(
    app: AppHandle,
    state: State<'_, AppState>,
    text: String,
) -> CmdResult<ImportResult> {
    let current = state.settings();
    let imported = cova_core::settings::import_backup(&text, &current)?;
    let mut patch = serde_json::to_value(&imported).map_err(cova_core::CoreError::from)?;
    if let Value::Object(map) = &mut patch {
        // Lisans ve eşleşme alanlarına dokunulmaz (birleştirme yamasında null = sil).
        map.remove("license");
        if let Some(Value::Object(bridge)) = map.get_mut("bridge") {
            bridge.remove("extensionId");
        }
    }
    let (settings, locked_features) = crate::apply_settings(&app, &patch, false)?;
    tracing::info!(locked = locked_features.len(), "ayar yedeği içe aktarıldı");
    Ok(ImportResult {
        settings,
        locked_features,
    })
}
