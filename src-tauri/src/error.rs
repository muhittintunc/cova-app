//! Komutların arayüze döndürdüğü hata tipi. Arayüz bunu düz metin olarak alır.

use cova_core::CoreError;
use cova_core::license::Feature;
use cova_platform::PlatformError;
use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum CommandError {
    #[error(transparent)]
    Platform(#[from] PlatformError),
    #[error(transparent)]
    Core(#[from] CoreError),
    #[error("pencere işlemi başarısız: {0}")]
    Window(String),
    /// Kullanıcıya olduğu gibi gösterilecek doğrulama hatası.
    #[error("{0}")]
    Invalid(String),
    #[error("tarayıcı köprüsü: {0}")]
    Bridge(String),
    /// Arayüz `pro_required:<özellik>` önekini tanır ve Pro rozetini gösterir.
    #[error("pro_required:{}", feature_key(*.0))]
    Locked(Feature),
    /// Arayüz `license_error:<neden>` önekini çevirir.
    #[error("license_error:{0}")]
    License(&'static str),
}

fn feature_key(f: Feature) -> String {
    serde_json::to_value(f)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

impl From<tauri::Error> for CommandError {
    fn from(e: tauri::Error) -> Self {
        Self::Window(e.to_string())
    }
}

impl Serialize for CommandError {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

pub type CmdResult<T> = Result<T, CommandError>;
