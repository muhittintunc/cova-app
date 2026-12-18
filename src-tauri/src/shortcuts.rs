//! Global kısayollar (`tauri-plugin-global-shortcut`, §8.E; Adım 2/3).
//!
//! Beş eylem vardır: adayı aç/kapat, Akıllı Pano, Hızlı Not, Odak Stüdyosu ve
//! medya oynat/duraklat. Hepsi Ayarlar > Kısayollar'dan değiştirilebilir; boş metin
//! kısayolu kapatır. Başka bir uygulama aynı tuşları tutuyorsa kayıt başarısız
//! olur, ayar yine kaydedilir ve arayüz durumu gösterir.

use cova_core::model::MediaCommand;
use cova_core::settings::Settings;
use cova_core::shortcut::{ShortcutAction, ShortcutStatus};
use parking_lot::Mutex;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::state::AppState;

/// Son kayıt denemesinin sonucu; Ayarlar penceresi açılınca okunur.
static STATUS: Mutex<Vec<ShortcutStatus>> = Mutex::new(Vec::new());
/// Kayıtlı kısayollar ve eylemleri; işleyici basılan tuşu buradan çözer.
static BOUND: Mutex<Vec<(Shortcut, ShortcutAction)>> = Mutex::new(Vec::new());

/// Eklentiyi kurar. İşleyici basılan kısayolu kayıtlı eyleme eşler.
pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            let action = BOUND
                .lock()
                .iter()
                .find(|(s, _)| s.id() == shortcut.id())
                .map(|(_, a)| *a);
            if let Some(action) = action {
                run(app, action);
            }
        })
        .build()
}

fn run(app: &AppHandle, action: ShortcutAction) {
    tracing::debug!(?action, "global kısayol");
    match action {
        ShortcutAction::ToggleIsland => crate::toggle_island(app),
        ShortcutAction::Clipboard => crate::productivity::toggle_clipboard_search(app),
        ShortcutAction::Scratchpad => crate::productivity::toggle_scratchpad(app),
        // Kısayol işleyicisinde pencere oluşturmak ana iş parçacığını kilitler.
        ShortcutAction::Focus => {
            crate::open_window_async(app, "Odak Stüdyosu", crate::focus_window::open);
        }
        ShortcutAction::MediaPlayPause => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let media = std::sync::Arc::clone(&app.state::<AppState>().services.media);
                if let Err(e) = media.control(MediaCommand::TogglePlayPause).await {
                    tracing::debug!("medya kısayolu uygulanamadı: {e}");
                }
            });
        }
    }
}

/// Bütün kısayolları bırakıp ayardakileri yeniden kaydeder ve sonucu arayüze
/// bildirir (`shortcuts://status`; Hızlı Not için eski `scratchpad://shortcut`).
pub fn apply(app: &AppHandle, settings: &Settings) {
    let gs = app.global_shortcut();
    if let Err(e) = gs.unregister_all() {
        tracing::debug!("eski kısayollar bırakılamadı: {e}");
    }
    let mut bound = Vec::new();
    let mut status = Vec::new();
    for action in ShortcutAction::ALL {
        let text = settings.shortcut_for(action).to_owned();
        let registered = if text.is_empty() {
            false
        } else {
            match text.parse::<Shortcut>() {
                Ok(sc) => match gs.register(sc) {
                    Ok(()) => {
                        bound.push((sc, action));
                        true
                    }
                    Err(e) => {
                        tracing::warn!(?action, "kısayol kaydedilemedi ({text}): {e}");
                        false
                    }
                },
                Err(e) => {
                    tracing::warn!(?action, "kısayol çözümlenemedi ({text}): {e}");
                    false
                }
            }
        };
        status.push(ShortcutStatus {
            action,
            shortcut: text,
            registered,
        });
    }
    *BOUND.lock() = bound;
    if let Some(s) = status
        .iter()
        .find(|s| s.action == ShortcutAction::Scratchpad)
        && let Err(e) = app.emit(
            "scratchpad://shortcut",
            serde_json::json!({ "shortcut": s.shortcut, "registered": s.registered }),
        )
    {
        tracing::warn!("kısayol olayı gönderilemedi: {e}");
    }
    if let Err(e) = app.emit("shortcuts://status", &status) {
        tracing::warn!("kısayol olayı gönderilemedi: {e}");
    }
    *STATUS.lock() = status;
}

/// Kısayolların son kayıt durumu (Ayarlar > Kısayollar).
#[tauri::command]
pub fn shortcuts_status() -> Vec<ShortcutStatus> {
    STATUS.lock().clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ayardaki yazım (`Ctrl+Alt+Shift+Super+Tuş`) eklentinin çözümleyicisiyle uyumlu olmalı.
    #[test]
    fn settings_spelling_parses_for_the_plugin() {
        let mut ids = Vec::new();
        for a in ShortcutAction::ALL {
            let sc: Shortcut = a.default_shortcut().parse().unwrap();
            assert!(!ids.contains(&sc.id()), "{a:?}");
            ids.push(sc.id());
        }
        for text in ["Ctrl+Alt+Shift+Super+F24", "Super+Enter", "Ctrl+9"] {
            let normalized = cova_core::shortcut::normalize_shortcut(text).unwrap();
            assert!(normalized.parse::<Shortcut>().is_ok(), "{normalized}");
        }
    }
}
