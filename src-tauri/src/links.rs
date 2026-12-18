//! Dış bağlantıların ve satış yapılandırmasının tek noktası (ARCHITECTURE.md §30.2).
//!
//! Hepsi derleme sırasında ortam değişkeniyle verilir (yerelde `set`, CI'da
//! depo değişkenleri). Verilmeyen bağlantı yoktur; uygulama adres uydurmaz.
//!
//! | Değişken | Ne işe yarar |
//! |---|---|
//! | `COVA_SUPPORT_URL` | "Sorun Bildir / Geri Bildirim" (`https://` veya `mailto:`) |
//! | `COVA_PURCHASE_URL` | "Pro'ya Geç" satın alma sayfası (`https://`) |
//! | `COVA_POLAR_ORG_ID` | Polar kuruluş kimliği (UUID); yoksa satın alınan lisans etkinleştirilemez |
//! | `COVA_POLAR_BENEFIT_ID` | İsteğe bağlı: yalnızca bu lisans avantajının anahtarları |
//! | `COVA_POLAR_SANDBOX` | `1` ise Polar sandbox ucu (deneme mağazası) |

use cova_core::links;
use cova_core::polar::PolarConfig;

use crate::error::{CmdResult, CommandError};

/// Destek / geri bildirim adresi.
pub fn support_url() -> Option<String> {
    links::configured(option_env!("COVA_SUPPORT_URL"))
}

/// Satın alma sayfası (yalnızca https).
pub fn purchase_url() -> Option<String> {
    links::configured(option_env!("COVA_PURCHASE_URL")).filter(|u| u.starts_with("https://"))
}

/// Polar lisans yapılandırması.
pub fn polar_config() -> Option<PolarConfig> {
    PolarConfig::from_env(
        option_env!("COVA_POLAR_ORG_ID"),
        option_env!("COVA_POLAR_BENEFIT_ID"),
        option_env!("COVA_POLAR_SANDBOX"),
    )
}

/// Doğrulanmış bir adresi varsayılan tarayıcıda veya e-posta uygulamasında açar.
/// Yalnızca bu modülün ve sabit adreslerin değerleriyle çağrılır.
pub fn open(url: &str) -> CmdResult<()> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer.exe")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| CommandError::Invalid(format!("bağlantı açılamadı: {e}")))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = url;
        Err(CommandError::Invalid(
            "bağlantılar yalnızca Windows'ta açılır".to_owned(),
        ))
    }
}
