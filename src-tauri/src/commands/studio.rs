//! Ayarlar Stüdyosu, ilk açılış sihirbazı, otomatik başlatma ve güncelleyici.

use cova_core::settings::Settings;
use cova_core::update::UpdateStatus;
use serde::Serialize;
use serde_json::json;
use tauri::AppHandle;

use crate::error::CmdResult;

// Pencere açan/kapatan komutlar `async`tır: Windows'ta senkron komut ana iş
// parçacığında çalışır ve orada pencere oluşturmak uygulamayı kilitler (wry#583).

#[tauri::command]
pub async fn settings_open_window(app: AppHandle, route: Option<String>) -> CmdResult<()> {
    crate::settings_window::open(&app, route.as_deref())
}

/// Odak Stüdyosu penceresini açar (ada, tepsi ve Ayarlar'dan).
#[tauri::command]
pub async fn focus_open_window(app: AppHandle) -> CmdResult<()> {
    crate::focus_window::open(&app)
}

/// Sihirbaz bitti: bir daha gösterilmez ve pencere kapanır.
#[tauri::command]
pub async fn onboarding_finish(app: AppHandle) -> CmdResult<Settings> {
    let s = crate::update_settings(&app, &json!({ "onboarding": { "completed": true } }))?;
    crate::settings_window::close(&app);
    Ok(s)
}

#[tauri::command]
pub fn app_set_autostart(app: AppHandle, on: bool) -> CmdResult<Option<bool>> {
    crate::update_settings(&app, &json!({ "general": { "autostart": on } }))?;
    Ok(crate::autostart::is_enabled(&app))
}

/// İşletim sistemindeki gerçek kayıt; okunamazsa `null`.
#[tauri::command]
pub fn app_autostart_state(app: AppHandle) -> Option<bool> {
    crate::autostart::is_enabled(&app)
}

#[tauri::command]
pub fn update_status(app: AppHandle) -> UpdateStatus {
    crate::updater::status(&app)
}

#[tauri::command]
pub async fn update_check(app: AppHandle) -> CmdResult<UpdateStatus> {
    crate::updater::check(&app).await
}

#[tauri::command]
pub async fn update_install(app: AppHandle) -> CmdResult<()> {
    crate::updater::install(&app).await
}

/// Monitör seçimi listesi (Ayarlar > Genel). Ad, `MonitorPref::Specific` ile eşleşir.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub name: String,
    pub primary: bool,
    pub width: u32,
    pub height: u32,
}

#[tauri::command]
pub fn app_monitors(app: AppHandle) -> CmdResult<Vec<MonitorInfo>> {
    let primary = app.primary_monitor()?.and_then(|m| m.name().cloned());
    Ok(app
        .available_monitors()?
        .into_iter()
        .filter_map(|m| {
            let name = m.name()?.clone();
            let size = m.size();
            Some(MonitorInfo {
                primary: primary.as_ref() == Some(&name),
                name,
                width: size.width,
                height: size.height,
            })
        })
        .collect())
}
