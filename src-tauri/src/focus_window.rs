//! Odak Stüdyosu penceresi (16 Aralık 2026 tasarım güncellemesi).
//!
//! Pomodoro artık adanın içinde bir sekme değil, kendi penceresidir
//! (`index.html#/focus`): ön ayarlar, özel süre, görev etiketi, günlük/haftalık
//! istatistik ve "Rahatsız Etmeyin" seçeneği burada durur. Ada odak sürerken
//! yalnızca gözlerin çevresinde ince bir ilerleme halkası gösterir.
//!
//! Ayarlar penceresi gibi istek üzerine oluşturulur, kapanınca yok edilir; konumu
//! ve boyutu `window-state` eklentisiyle hatırlanır.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_window_state::{StateFlags, WindowExt};

use crate::error::CmdResult;
use crate::state::AppState;

pub const LABEL: &str = "focus";
/// Arayüzdeki rota (`src/main.tsx`).
pub const URL: &str = "index.html#/focus";

/// Pencereyi açar veya öne getirir.
pub fn open(app: &AppHandle) -> CmdResult<()> {
    if let Some(win) = app.get_webview_window(LABEL) {
        win.unminimize()?;
        win.show()?;
        win.set_focus()?;
        return Ok(());
    }
    let lang = app.state::<AppState>().settings().general.language;
    let title = crate::i18n::t(lang, "focusStudio.windowTitle");
    let win = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App(URL.into()))
        .title(title)
        .inner_size(560.0, 640.0)
        .min_inner_size(460.0, 520.0)
        .resizable(true)
        .center()
        .visible(false)
        .build()?;
    if let Err(e) = win.restore_state(StateFlags::POSITION | StateFlags::SIZE) {
        tracing::debug!("odak penceresinin konumu geri yüklenemedi: {e}");
    }
    win.show()?;
    win.set_focus()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_is_distinct_from_settings_routes() {
        assert!(URL.ends_with("#/focus"));
        assert_ne!(LABEL, crate::settings_window::LABEL);
        assert_ne!(LABEL, crate::window::ISLAND_LABEL);
    }
}
