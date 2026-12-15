use std::path::PathBuf;

/// Çekirdek hata tipi.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("ayar dosyası okunamadı: {path}: {source}")]
    SettingsRead {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("ayar dosyası yazılamadı: {path}: {source}")]
    SettingsWrite {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("ayarlar ayrıştırılamadı: {0}")]
    SettingsParse(#[from] serde_json::Error),
    #[error("ayar şeması sürümü {found} desteklenmiyor (en yüksek {supported})")]
    SettingsTooNew { found: u32, supported: u32 },
    #[error("geçersiz ayar yaması: {0}")]
    InvalidPatch(String),
}
