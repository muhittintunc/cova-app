//! AI Kullanım Paneli penceresi (Aşama 2).
//!
//! Claude Code CLI geçmişinden günlük/haftalık/aylık token tüketimi ve proje/model
//! bazlı tahmini maliyet burada gösterilir (`index.html#/ai-stats`). Ada kabartısı
//! şişmesin diye ayrı bir penceredir; Odak Stüdyosu gibi istek üzerine açılır ve
//! kapanınca yok edilir.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_window_state::{StateFlags, WindowExt};

use crate::error::CmdResult;
use crate::state::AppState;

pub const LABEL: &str = "ai-stats";
/// Arayüzdeki rota (`src/app/route.ts`).
pub const URL: &str = "index.html#/ai-stats";

/// Pencereyi açar veya öne getirir.
pub fn open(app: &AppHandle) -> CmdResult<()> {
    if let Some(win) = app.get_webview_window(LABEL) {
        win.unminimize()?;
        win.show()?;
        win.set_focus()?;
        return Ok(());
    }
    let lang = app.state::<AppState>().settings().general.language;
    let title = crate::i18n::t(lang, "aiStats.windowTitle");
    let win = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App(URL.into()))
        .title(title)
        .inner_size(720.0, 680.0)
        .min_inner_size(520.0, 480.0)
        .resizable(true)
        .center()
        .visible(false)
        .build()?;
    if let Err(e) = win.restore_state(StateFlags::POSITION | StateFlags::SIZE) {
        tracing::debug!("AI paneli penceresinin konumu geri yüklenemedi: {e}");
    }
    win.show()?;
    win.set_focus()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_is_distinct() {
        assert!(URL.ends_with("#/ai-stats"));
        assert_ne!(LABEL, crate::focus_window::LABEL);
        assert_ne!(LABEL, crate::settings_window::LABEL);
        assert_ne!(LABEL, crate::window::ISLAND_LABEL);
    }
}
