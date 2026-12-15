//! Hızlı Not'un global kısayolu (`tauri-plugin-global-shortcut`, §8.E).

use tauri::{AppHandle, Emitter};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

/// Eklentiyi kurar. İşleyici yalnızca tek kayıtlı kısayola (Hızlı Not) bağlıdır.
pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                crate::productivity::toggle_scratchpad(app);
            }
        })
        .build()
}

/// Eski kısayolu bırakır, yenisini kaydeder ve sonucu arayüze bildirir. Başka bir
/// uygulama aynı kısayolu tutuyorsa kayıt başarısız olur; ayar yine kaydedilir.
pub fn apply(app: &AppHandle, old: Option<&str>, new: &str) {
    let gs = app.global_shortcut();
    if let Some(old) = old
        && let Err(e) = gs.unregister(old)
    {
        tracing::debug!("eski kısayol bırakılamadı: {e}");
    }
    let ok = match gs.register(new) {
        Ok(()) => true,
        Err(e) => {
            tracing::warn!("Hızlı Not kısayolu kaydedilemedi ({new}): {e}");
            false
        }
    };
    if let Err(e) = app.emit(
        "scratchpad://shortcut",
        serde_json::json!({ "shortcut": new, "registered": ok }),
    ) {
        tracing::warn!("kısayol olayı gönderilemedi: {e}");
    }
}
