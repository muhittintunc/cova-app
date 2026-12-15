//! Platform döngüsünün olaylarını Tauri olaylarına çevirir.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use cova_core::fullscreen::IslandVisibility;
use cova_platform::runtime::{EventSink, UiEvent};
use tauri::{AppHandle, Emitter};

pub struct TauriSink {
    app: AppHandle,
    suppressed: Arc<AtomicBool>,
}

impl TauriSink {
    pub fn new(app: AppHandle, suppressed: Arc<AtomicBool>) -> Self {
        Self { app, suppressed }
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
