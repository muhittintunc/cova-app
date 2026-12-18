//! Platform döngüsünün olaylarını Tauri olaylarına çevirir.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use cova_core::ai::notify::AiNotice;
use cova_core::fullscreen::IslandVisibility;
use cova_core::model::AlertLevel;
use cova_core::settings::Language;
use cova_platform::runtime::{EventSink, UiEvent};
use tauri::{AppHandle, Emitter, Manager};

use crate::i18n::t;
use crate::state::AppState;

pub struct TauriSink {
    app: AppHandle,
    suppressed: Arc<AtomicBool>,
}

impl TauriSink {
    pub fn new(app: AppHandle, suppressed: Arc<AtomicBool>) -> Self {
        Self { app, suppressed }
    }
}

impl TauriSink {
    fn desktop_notice(&self, notice: &AiNotice) {
        let lang = self
            .app
            .try_state::<AppState>()
            .map(|s| s.settings.lock().general.language)
            .unwrap_or_default();
        let (title, body) = desktop_text(lang, notice);
        if let Err(e) = cova_platform::desktop_notify(&title, &body) {
            tracing::debug!("masaüstü bildirimi gösterilmedi: {e}");
        }
    }
}

/// Bildirim metni; arayüzle aynı çeviri dosyalarından gelir.
pub fn desktop_text(lang: Language, notice: &AiNotice) -> (String, String) {
    match notice {
        AiNotice::Threshold {
            level,
            used_pct,
            estimated,
            ..
        } => {
            let pct = format!(
                "{}{}",
                if *estimated { "~" } else { "" },
                used_pct.round().clamp(0.0, 100.0) as u32
            );
            let key = if *level == AlertLevel::Red {
                "desktopNotify.criticalTitle"
            } else {
                "desktopNotify.warningTitle"
            };
            (
                t(lang, key).replace("{{pct}}", &pct),
                t(lang, "desktopNotify.thresholdBody"),
            )
        }
        AiNotice::Reset => (
            t(lang, "desktopNotify.resetTitle"),
            t(lang, "desktopNotify.resetBody"),
        ),
    }
}

impl EventSink for TauriSink {
    fn emit(&self, event: &UiEvent) {
        match event {
            // Görünürlük politikası arayüzden önce pencereye uygulanır: arayüz geç
            // kalsa bile tam ekran oyunda ada tıklama yakalamaz.
            UiEvent::Visibility(v) => self
                .suppressed
                .store(v.state != IslandVisibility::Visible, Ordering::Relaxed),
            // Tepsideki mikrofon onay işareti gerçek durumu göstersin.
            UiEvent::Mic(_) => crate::tray::refresh(&self.app),
            // Ayarlarda açıksa AI eşiği ve yenilenme Windows bildirimi olarak da gider.
            UiEvent::AiNotice {
                notice,
                desktop: true,
            } => self.desktop_notice(notice),
            _ => {}
        }
        match event.payload() {
            Ok(payload) => {
                if let Err(e) = self.app.emit(event.name(), payload) {
                    tracing::warn!("olay gönderilemedi ({}): {e}", event.name());
                }
            }
            Err(e) => tracing::warn!("olay yükü üretilemedi ({}): {e}", event.name()),
        }
    }
}
