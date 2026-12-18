//! Ayarlar > AI komutları.

use std::path::Path;

use cova_core::ai::admin::{SECRET_NAME, check_admin_key};
use cova_core::ai::claude_dir::{ClaudeDirInfo, ClaudeDirOrigin, candidates};
use cova_core::ai::history::UsageHistoryView;
use serde_json::json;
use tauri::{AppHandle, Manager, State};

use crate::error::{CmdResult, CommandError};
use crate::state::AppState;

/// Kaynakları hemen yeniden okutur; bağlı uzantıdan da sayfayı yenilemesini ister.
#[tauri::command]
pub fn ai_refresh(state: State<'_, AppState>) {
    state.services.ai.refresh();
    state.bridge.request_refresh();
}

/// Şu an kullanılan `.claude` klasörü ve nereden geldiği.
#[tauri::command]
pub fn ai_claude_dir_info(state: State<'_, AppState>) -> Option<ClaudeDirInfo> {
    state.services.ai.claude_dir()
}

/// Kullanıcının seçtiği klasörü kaydetmeden önce denetler.
#[tauri::command]
pub fn ai_validate_claude_dir(path: String) -> ClaudeDirInfo {
    let chosen = candidates(Some(&path), None, None)
        .into_iter()
        .find(|c| c.origin == ClaudeDirOrigin::Custom);
    match chosen {
        Some(c) if c.dir.join("projects").is_dir() => ClaudeDirInfo {
            path: Some(c.dir.display().to_string()),
            origin: Some(ClaudeDirOrigin::Custom),
            note: None,
        },
        Some(c) if Path::new(&c.dir).is_dir() => ClaudeDirInfo {
            path: None,
            origin: None,
            note: Some(
                "Bu klasörde projects/ bulunamadı. Claude Code'un .claude klasörünü seçin."
                    .to_owned(),
            ),
        },
        _ => ClaudeDirInfo {
            path: None,
            origin: None,
            note: Some("Klasör bulunamadı.".to_owned()),
        },
    }
}

/// Admin anahtarı kasada kayıtlı mı. Anahtarın hiçbir parçası arayüze dönmez.
#[tauri::command]
pub fn ai_admin_key_stored(state: State<'_, AppState>) -> CmdResult<bool> {
    Ok(state.services.secrets.get(SECRET_NAME)?.is_some())
}

/// Admin anahtarını doğrular ve yalnızca işletim sistemi kasasına yazar.
/// Normal API anahtarı (`sk-ant-api…`) organizasyon uçlarında çalışmaz; bu
/// durumda açıklayıcı bir hata döner ve hiçbir şey kaydedilmez.
#[tauri::command]
pub fn ai_set_admin_key(app: AppHandle, key: String) -> CmdResult<()> {
    crate::license::require(&app, cova_core::license::Feature::AiAdminApi)?;
    let key = check_admin_key(&key).map_err(|m| CommandError::Invalid(m.to_owned()))?;
    let state = app.state::<AppState>();
    state.services.secrets.set(SECRET_NAME, &key)?;
    drop(key);
    crate::update_settings(&app, &json!({ "ai": { "adminApiEnabled": true } }))?;
    state.services.ai.refresh();
    Ok(())
}

/// Admin anahtarını kasadan siler ve Admin API okumasını kapatır.
#[tauri::command]
pub fn ai_clear_admin_key(app: AppHandle) -> CmdResult<()> {
    let state = app.state::<AppState>();
    state.services.secrets.delete(SECRET_NAME)?;
    crate::update_settings(&app, &json!({ "ai": { "adminApiEnabled": false } }))?;
    state.services.ai.refresh();
    Ok(())
}

/// Kullanım sayfasının sabit adresi. Bu komut başka bir adres açmaz.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const USAGE_PAGE_URL: &str = "https://claude.ai/settings/usage";

/// Claude Code CLI geçmişinin özeti (AI Kullanım Paneli). Kaynak yoksa `None`.
#[tauri::command]
pub fn ai_usage_history(state: State<'_, AppState>) -> Option<UsageHistoryView> {
    state.services.ai.usage_history()
}

/// AI Kullanım Paneli penceresini açar. `async`: Windows'ta senkron komuttan pencere
/// oluşturmak ana iş parçacığını kilitler (bkz. `open_window_async`).
#[tauri::command]
pub async fn ai_open_stats_window(app: AppHandle) -> CmdResult<()> {
    crate::ai_stats_window::open(&app)
}

/// Bayat köprü verisi için: varsayılan tarayıcıda Claude kullanım sayfasını açar.
#[tauri::command]
pub fn ai_open_usage_page() -> CmdResult<()> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer.exe")
            .arg(USAGE_PAGE_URL)
            .spawn()
            .map(|_| ())
            .map_err(|e| CommandError::Invalid(format!("tarayıcı açılamadı: {e}")))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err(cova_platform::PlatformError::Unsupported("yalnızca Windows'ta").into())
    }
}

#[cfg(test)]
mod tests {
    use super::USAGE_PAGE_URL;

    #[test]
    fn usage_page_is_fixed_claude_address() {
        assert_eq!(USAGE_PAGE_URL, "https://claude.ai/settings/usage");
    }
}
