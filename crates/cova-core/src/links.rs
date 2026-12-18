//! Dışarıya açılan bağlantıların tek yapılandırma noktası (ARCHITECTURE.md §30.2).
//!
//! Destek/geri bildirim ve satın alma adresleri derleme sırasında
//! `COVA_SUPPORT_URL` ve `COVA_PURCHASE_URL` ortam değişkenleriyle verilir.
//! Verilmezse bağlantı yoktur: uygulama hiçbir varsayılan adres uydurmaz ve
//! gizli depo adresi koda gömülü değildir.

/// Bir adresin en fazla uzunluğu.
const MAX_LEN: usize = 512;

/// Derleme değişkenini doğrular: yalnızca `https://` veya `mailto:`; boşluk,
/// denetim karakteri, kullanıcı bilgisi (`@` içeren https ana bilgisayarı) yok.
#[must_use]
pub fn configured(raw: Option<&str>) -> Option<String> {
    let s = raw.map(str::trim).filter(|s| !s.is_empty())?;
    if s.len() > MAX_LEN || s.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    if let Some(rest) = s.strip_prefix("https://") {
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        let ok = !host.is_empty()
            && host.contains('.')
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
        return ok.then(|| s.to_owned());
    }
    if let Some(addr) = s.strip_prefix("mailto:") {
        let addr = addr.split('?').next().unwrap_or("");
        let ok = addr
            .split_once('@')
            .is_some_and(|(u, d)| !u.is_empty() && d.contains('.'));
        return ok.then(|| s.to_owned());
    }
    None
}

/// Geri bildirim için açılacak adres. `mailto:` ise konu ve gövdeye yalnızca
/// sürüm ve işletim sistemi eklenir; https adresi olduğu gibi açılır.
#[must_use]
pub fn feedback_target(support: &str, version: &str, os: &str) -> String {
    if !support.starts_with("mailto:") || support.contains('?') {
        return support.to_owned();
    }
    let subject = format!("Cova {version}: geri bildirim");
    let body = format!(
        "Ne oldu?\n\n\nNe bekliyordun?\n\n\n---\nSürüm: {version}\nSistem: {os}\nTanılama paketini (Ayarlar > Hakkında) ekleyebilirsin.\n"
    );
    format!(
        "{support}?subject={}&body={}",
        crate::diag::percent_encode(&subject),
        crate::diag::percent_encode(&body)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_and_mailto_are_accepted() {
        assert_eq!(configured(None), None);
        assert_eq!(configured(Some("  ")), None);
        assert_eq!(
            configured(Some(" https://cova.example.com/destek ")).as_deref(),
            Some("https://cova.example.com/destek")
        );
        assert!(configured(Some("mailto:destek@cova.example.com")).is_some());
        assert_eq!(configured(Some("http://cova.example.com")), None);
        assert_eq!(configured(Some("javascript:alert(1)")), None);
        assert_eq!(configured(Some("https://user@evil.example.com")), None);
        assert_eq!(configured(Some("https://a b.com")), None);
        assert_eq!(configured(Some("https://localhost/x")), None);
        assert_eq!(configured(Some("mailto:nobody")), None);
        assert_eq!(
            configured(Some(&format!("https://a.com/{}", "x".repeat(600)))),
            None
        );
    }

    #[test]
    fn mailto_gets_version_and_os_only() {
        let t = feedback_target(
            "mailto:destek@cova.example.com",
            "0.1.0",
            "windows (native)",
        );
        assert!(t.starts_with("mailto:destek@cova.example.com?subject=Cova%200.1.0"));
        assert!(t.contains("windows%20%28native%29"));
        assert!(!t.contains(' '));
        assert_eq!(
            feedback_target("https://cova.example.com/destek", "0.1.0", "x"),
            "https://cova.example.com/destek"
        );
    }
}
