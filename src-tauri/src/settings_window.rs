//! Ayarlar Stüdyosu penceresi (ARCHITECTURE.md §7, §10).
//!
//! İstek üzerine oluşturulur, kapanınca yok edilir (bellek için). İlk açılış
//! sihirbazı aynı pencerede bir rotadır. Konum ve boyut `window-state` eklentisiyle
//! hatırlanır; ada penceresi bu eklentinin dışında tutulur.

use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_window_state::StateFlags;

use crate::error::CmdResult;
use crate::state::AppState;

pub const LABEL: &str = "settings";

/// Arayüzün tanıdığı rotalar; bilinmeyen bir değer genel bölüme düşer. `focus`
/// artık Ayarlar'ın bir bölümü değil, ayrı Odak Stüdyosu penceresidir (`open`
/// onu oraya yönlendirir).
const ROUTES: [&str; 13] = [
    "general",
    "appearance",
    "modules",
    "ai",
    "shelf",
    "system",
    "fullscreen",
    "clipboard",
    "notes",
    "shortcuts",
    "license",
    "about",
    "onboarding",
];

fn route_or_default(route: Option<&str>) -> &'static str {
    route
        .and_then(|r| ROUTES.iter().find(|x| **x == r).copied())
        .unwrap_or("general")
}

pub fn window_state_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_window_state::Builder::default()
        .with_state_flags(StateFlags::POSITION | StateFlags::SIZE)
        .with_denylist(&[crate::window::ISLAND_LABEL])
        .build()
}

/// Pencereyi açar veya öne getirip istenen bölüme götürür.
pub fn open(app: &AppHandle, route: Option<&str>) -> CmdResult<()> {
    if route == Some("focus") {
        return crate::focus_window::open(app);
    }
    let route = route_or_default(route);
    if let Some(win) = app.get_webview_window(LABEL) {
        win.emit("settings://navigate", route)?;
        win.unminimize()?;
        win.show()?;
        win.set_focus()?;
        return Ok(());
    }
    let lang = app.state::<AppState>().settings().general.language;
    let title = crate::i18n::t(lang, "studio.windowTitle");
    let win = WebviewWindowBuilder::new(
        app,
        LABEL,
        WebviewUrl::App(format!("index.html#/{route}").into()),
    )
    .title(title)
    .inner_size(900.0, 640.0)
    .min_inner_size(720.0, 520.0)
    .resizable(true)
    .center()
    .visible(false)
    .build()?;
    // Konum ve boyutu window-state eklentisi pencere oluşurken kendisi geri yükler;
    // ikinci bir restore_state, eklentinin kilidinde ana iş parçacığıyla
    // karşılıklı kilitlenmeye (donma) yol açıyordu.
    win.show()?;
    win.set_focus()?;
    Ok(())
}

pub fn close(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(LABEL)
        && let Err(e) = win.close()
    {
        tracing::warn!("ayarlar penceresi kapatılamadı: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_routes_fall_back() {
        assert_eq!(route_or_default(Some("license")), "license");
        assert_eq!(
            route_or_default(Some("focus")),
            "general",
            "Odak Stüdyosu ayrı penceredir"
        );
        assert_eq!(route_or_default(Some("../etc")), "general");
        assert_eq!(route_or_default(None), "general");
    }
}
