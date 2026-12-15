//! Ayarlar > Lisans komutları.

use cova_core::license::LicenseView;
use tauri::AppHandle;

use crate::error::CmdResult;

#[tauri::command]
pub fn license_state(app: AppHandle) -> LicenseView {
    crate::license::view(&app)
}

#[tauri::command]
pub fn license_set_dev_unlock(app: AppHandle, on: bool) -> CmdResult<LicenseView> {
    crate::license::set_dev_unlock(&app, on)
}

/// Anahtar yerelde doğrulanır, yalnızca işletim sistemi kasasına yazılır.
#[tauri::command]
pub fn license_activate(app: AppHandle, key: String) -> CmdResult<LicenseView> {
    crate::license::activate_key(&app, &key)
}

#[tauri::command]
pub fn license_clear_key(app: AppHandle) -> CmdResult<LicenseView> {
    crate::license::clear_key(&app)
}
