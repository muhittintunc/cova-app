//! Güncelleyici şablonunun saf kısmı (ARCHITECTURE.md §12.5, Karar K11).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Otomatik denetim aralığı: haftada bir.
pub const CHECK_INTERVAL_S: u64 = 7 * 24 * 60 * 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateInfo {
    pub version: String,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateStatus {
    /// Bu derlemede güncelleme kaynağı ve imza anahtarı var mı. Yoksa arayüz
    /// denetim düğmesini göstermez ve hiçbir ağ çağrısı yapılmaz.
    pub configured: bool,
    pub current_version: String,
    pub available: Option<UpdateInfo>,
    #[ts(type = "number | null")]
    pub last_check_unix_s: Option<u64>,
    pub error: Option<String>,
}

/// Otomatik denetim zamanı geldi mi.
#[must_use]
pub fn due(auto_check: bool, last_check: Option<u64>, now: u64) -> bool {
    auto_check && last_check.is_none_or(|t| now.saturating_sub(t) >= CHECK_INTERVAL_S || t > now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekly_schedule() {
        assert!(due(true, None, 100));
        assert!(!due(false, None, 100));
        assert!(!due(true, Some(100), 100 + CHECK_INTERVAL_S - 1));
        assert!(due(true, Some(100), 100 + CHECK_INTERVAL_S));
        assert!(
            due(true, Some(500), 100),
            "saat geri alınmışsa yeniden denetle"
        );
    }
}
