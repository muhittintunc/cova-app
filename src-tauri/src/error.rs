//! Komutların arayüze döndürdüğü hata tipi. Arayüz bunu düz metin olarak alır.

use cova_core::CoreError;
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
