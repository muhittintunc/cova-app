//! Ayarlar > Lisans komutları.

use cova_core::license::LicenseView;
use tauri::AppHandle;

use crate::error::{CmdResult, CommandError};

#[tauri::command]
pub fn license_state(app: AppHandle) -> LicenseView {
    crate::license::view(&app)
}

#[tauri::command]
pub fn license_set_dev_unlock(app: AppHandle, on: bool) -> CmdResult<LicenseView> {
    crate::license::set_dev_unlock(&app, on)
}

/// Geliştirici anahtarı yerelde doğrulanır; satın alınan anahtar Polar'da bu
/// bilgisayar için etkinleştirilir. Anahtar yalnızca işletim sistemi kasasına yazılır.
#[tauri::command]
pub async fn license_activate(app: AppHandle, key: String) -> CmdResult<LicenseView> {
    crate::license::activate_key(&app, &key).await
}

/// "Bu bilgisayardan lisansı kaldır": cihaz hakkını Polar'da boşaltır.
#[tauri::command]
pub async fn license_deactivate_device(app: AppHandle) -> CmdResult<LicenseView> {
    crate::license::deactivate_this_device(&app).await
}

/// Lisansı hemen yeniden doğrular ("Şimdi doğrula").
#[tauri::command]
pub async fn license_revalidate(app: AppHandle) -> CmdResult<LicenseView> {
    if let Some(e) = crate::license::revalidate(&app, true).await {
        return Err(CommandError::License(e.key()));
    }
    Ok(crate::license::view(&app))
}

#[tauri::command]
pub fn license_clear_key(app: AppHandle) -> CmdResult<LicenseView> {
    crate::license::clear_key(&app)
}

/// "Pro'ya Geç": derlemede ayarlanmış satın alma sayfasını açar.
#[tauri::command]
pub fn license_open_purchase() -> CmdResult<()> {
    let url = crate::links::purchase_url().ok_or(CommandError::License("purchase_link_missing"))?;
    crate::links::open(&url)
}
