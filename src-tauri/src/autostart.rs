//! Oturum açılışında başlatma (`general.autostart`).

use tauri::AppHandle;
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

/// Otomatik başlatmada verilen bağımsız değişken; ileride sessiz açılış için.
pub const ARG: &str = "--autostart";

pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec![ARG]))
}

/// İşletim sistemindeki kaydı ayara uydurur. Başarısız olursa yalnızca loglanır;
/// ayar ekranı gerçek durumu `is_enabled` ile okur.
pub fn apply(app: &AppHandle, on: bool) {
    let launcher = app.autolaunch();
    let current = launcher.is_enabled().unwrap_or(!on);
    if current == on {
        return;
    }
    let result = if on {
        launcher.enable()
    } else {
        launcher.disable()
    };
    if let Err(e) = result {
        tracing::warn!(
            "otomatik başlatma {} yapılamadı: {e}",
            if on { "açık" } else { "kapalı" }
        );
    }
}

pub fn is_enabled(app: &AppHandle) -> Option<bool> {
    app.autolaunch().is_enabled().ok()
}
