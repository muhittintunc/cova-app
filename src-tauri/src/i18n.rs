//! Yerel menüler için çeviri. Arayüzle aynı JSON dosyaları kullanılır, böylece
//! metinler tek yerde tutulur (`src/i18n/*.json`).

use std::sync::LazyLock;

use cova_core::settings::Language;
use serde_json::Value;

static TR: LazyLock<Value> = LazyLock::new(|| parse(include_str!("../../src/i18n/tr.json")));
static EN: LazyLock<Value> = LazyLock::new(|| parse(include_str!("../../src/i18n/en.json")));

fn parse(raw: &str) -> Value {
    serde_json::from_str(raw).unwrap_or_else(|e| {
        tracing::error!("çeviri dosyası okunamadı: {e}");
        Value::Null
    })
}

/// `"tray.show"` gibi noktalı anahtarı çevirir. Bulunamazsa anahtarın kendisini döndürür.
pub fn t(lang: Language, key: &str) -> String {
    let root = match lang {
        Language::Tr => &*TR,
        Language::En => &*EN,
    };
    key.split('.')
        .try_fold(root, |v, part| v.get(part))
        .and_then(Value::as_str)
        .map_or_else(|| key.to_owned(), str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_and_falls_back() {
        assert_eq!(t(Language::Tr, "tray.quit"), "Cova'dan çık");
        assert_eq!(t(Language::En, "tray.quit"), "Quit Cova");
        assert_eq!(t(Language::En, "yok.boyle"), "yok.boyle");
    }
}
