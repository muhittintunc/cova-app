//! Tarayıcı köprüsünün saf mantığı (ARCHITECTURE.md §9).
//!
//! Ağ kodu `cova-bridge` crate'indedir; burada yalnızca protokol tipleri ve
//! doğrulama, eşleştirme kodu, belirteç özeti ve hız sınırı vardır.

pub mod pairing;
pub mod protocol;
pub mod rate;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::model::EpochMs;

/// Dinlenen portlar, sırayla denenir.
pub const PORTS: [u16; 5] = [47631, 47632, 47633, 47634, 47635];
/// Bir çerçevenin en büyük boyutu.
pub const MAX_FRAME_BYTES: usize = 16 * 1024;
/// Saniyede en fazla mesaj.
pub const MAX_MSGS_PER_SEC: u32 = 10;
/// Bağlantı açıldıktan sonra `hello`/`pair` için süre.
pub const AUTH_TIMEOUT_MS: u64 = 3_000;
/// Belirteç özetinin Credential Manager hedef adı.
pub const TOKEN_SECRET_NAME: &str = "cova.bridge.token";

/// Ayarlar > AI > Tarayıcı köprüsü ekranının durumu (`bridge://status`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BridgeStatus {
    pub enabled: bool,
    /// Dinlenen port; köprü kapalıysa `None` (port açılmaz).
    pub listening_port: Option<u16>,
    /// Bir uzantıyla eşleştirilmiş mi (belirteç özeti kayıtlı).
    pub paired: bool,
    pub extension_id: Option<String>,
    /// Doğrulanmış bir uzantı şu an bağlı mı.
    pub connected: bool,
    pub claude_tab_open: bool,
    #[ts(type = "number | null")]
    pub last_update_ms: Option<EpochMs>,
    pub selectors_version: Option<String>,
    pub pairing: Option<PairingInfo>,
    /// Uzantı kullanım sayfasında beklenen öğeleri bulamadıysa son bildirim.
    /// Başarılı bir `usage.update` gelince temizlenir.
    pub selector_miss: Option<SelectorMiss>,
    /// Kullanıcıya gösterilecek son hata.
    pub error: Option<String>,
}

/// Uzantının bildirdiği "DOM eşleşmedi" durumu (`selector.miss`).
/// `selectors.json` güncellemesi gerekip gerekmediğini arayüzde göstermek içindir.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SelectorMiss {
    /// Okunamayan sayfa; şimdilik yalnızca `usage_page`.
    pub page: String,
    pub selectors_version: Option<String>,
    /// Sayfada bulunan ilerleme çubuğu sayısı (etiketlenemeyenler dahil).
    pub progress_found: u32,
    /// Sayfa metninde yüzde benzeri bir ifade görüldü mü.
    pub percent_text_found: bool,
    #[ts(type = "number")]
    pub at_ms: EpochMs,
}

/// Ekranda gösterilen eşleştirme kodu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PairingInfo {
    pub code: String,
    #[ts(type = "number")]
    pub expires_at_ms: EpochMs,
    pub attempts_left: u8,
}

/// `Origin: chrome-extension://<id>` başlığından uzantı kimliğini çıkarır.
/// Chromium uzantı kimlikleri 32 karakterdir ve yalnızca `a`–`p` harflerini içerir.
/// Edge de aynı şemayı kullanır.
#[must_use]
pub fn extension_id_from_origin(origin: &str) -> Option<String> {
    let id = origin.trim().strip_prefix("chrome-extension://")?;
    let id = id.strip_suffix('/').unwrap_or(id);
    (id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b))).then(|| id.to_owned())
}

/// Küçük harfli onaltılık gösterim.
#[must_use]
pub fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(char::from(HEX[usize::from(b >> 4)]));
        s.push(char::from(HEX[usize::from(b & 0x0f)]));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_parsing() {
        let id = "abcdefghijklmnopabcdefghijklmnop";
        assert_eq!(
            extension_id_from_origin(&format!("chrome-extension://{id}")).as_deref(),
            Some(id)
        );
        assert_eq!(
            extension_id_from_origin(&format!("chrome-extension://{id}/")).as_deref(),
            Some(id)
        );
        for bad in [
            "https://claude.ai",
            "chrome-extension://short",
            "chrome-extension://ABCDEFGHIJKLMNOPABCDEFGHIJKLMNOP",
            "chrome-extension://abcdefghijklmnopabcdefghijklmnoz",
            "moz-extension://abcdefghijklmnopabcdefghijklmnop",
            "",
        ] {
            assert_eq!(extension_id_from_origin(bad), None, "{bad}");
        }
    }

    #[test]
    fn hex() {
        assert_eq!(to_hex(&[0, 15, 255]), "000fff");
    }
}
