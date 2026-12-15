//! Ayar dosyasının yüklenmesi ve gecikmeli (debounce) kaydı (ARCHITECTURE.md §12.2).

use std::time::Duration;

use cova_core::settings::{Settings, SettingsStore};
use tokio::sync::mpsc;

/// Art arda gelen değişiklikler bu süre durulunca tek seferde yazılır.
const DEBOUNCE: Duration = Duration::from_millis(400);

#[derive(Debug, Clone)]
pub struct SettingsSaver {
    tx: mpsc::UnboundedSender<Settings>,
}

impl SettingsSaver {
    pub fn spawn(store: SettingsStore) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<Settings>();
        tauri::async_runtime::spawn(async move {
            while let Some(mut latest) = rx.recv().await {
                // Kanal kapanırsa veya süre dolarsa elde olan son hâl yazılır.
                while let Ok(Some(next)) = tokio::time::timeout(DEBOUNCE, rx.recv()).await {
                    latest = next;
                }
                if let Err(e) = store.save(&latest) {
                    tracing::error!("ayarlar kaydedilemedi: {e}");
                }
            }
        });
        Self { tx }
    }

    pub fn schedule(&self, settings: Settings) {
        if self.tx.send(settings).is_err() {
            tracing::warn!("ayar kaydedici durmuş; değişiklik çıkışta yazılacak");
        }
    }
}

/// Ayarları yükler. Okunamazsa varsayılanlarla devam eder (bozuk dosya yedeklenir).
pub fn load(store: &SettingsStore) -> Settings {
    match store.load() {
        Ok(outcome) => {
            if let Some(backup) = &outcome.recovered_backup {
                tracing::warn!("bozuk ayar dosyası yedeklendi: {}", backup.display());
            }
            if (outcome.migrated || outcome.first_run)
                && let Err(e) = store.save(&outcome.settings)
            {
                tracing::error!("ayarlar yazılamadı: {e}");
            }
            outcome.settings
        }
        Err(e) => {
            tracing::error!("ayarlar okunamadı, varsayılanlar kullanılıyor: {e}");
            Settings::default()
        }
    }
}
