//! Anthropic Admin API (ARCHITECTURE.md §8.A, kaynak 2).
//!
//! Yalnızca organizasyon yöneticisi anahtarları (`sk-ant-admin…`) kullanım raporu
//! uçlarına erişebilir. Normal API anahtarları (`sk-ant-api…`) bu uçlarda reddedilir,
//! bu yüzden kaydetmeden önce açıkça uyarılır. Bu modül ağ kodu içermez: istek yolu
//! üretir ve yanıtları ayrıştırır.

use serde_json::Value;

use super::time::format_rfc3339;
use crate::model::{EpochMs, TokenCounts};

pub const API_BASE: &str = "https://api.anthropic.com";
pub const API_VERSION: &str = "2026-10-21";
pub const ADMIN_KEY_PREFIX: &str = "sk-ant-admin";
pub const API_KEY_PREFIX: &str = "sk-ant-api";
/// Credential Manager hedef adı.
pub const SECRET_NAME: &str = "cova.anthropic.admin";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    Admin,
    RegularApiKey,
    Unknown,
}

#[must_use]
pub fn classify_key(key: &str) -> KeyKind {
    let k = key.trim();
    if k.starts_with(ADMIN_KEY_PREFIX) {
        KeyKind::Admin
    } else if k.starts_with(API_KEY_PREFIX) {
        KeyKind::RegularApiKey
    } else {
        KeyKind::Unknown
    }
}

/// Kaydetmeden önce denetim. Hata metni kullanıcıya olduğu gibi gösterilir ve
/// anahtarın kendisini içermez.
pub fn check_admin_key(key: &str) -> Result<String, &'static str> {
    let k = key.trim();
    if k.chars().any(char::is_whitespace) || k.len() < 20 || k.len() > 512 {
        return Err("Anahtar biçimi geçersiz görünüyor.");
    }
    match classify_key(k) {
        KeyKind::Admin => Ok(k.to_owned()),
        KeyKind::RegularApiKey => Err(
            "Bu normal bir API anahtarı (sk-ant-api…). Kullanım raporu organizasyon uçlarındadır ve yalnızca Admin anahtarıyla (sk-ant-admin…) çalışır. Admin anahtarını Claude Console'da organizasyon ayarlarından bir yönetici oluşturabilir.",
        ),
        KeyKind::Unknown => {
            Err("Bu bir Anthropic Admin anahtarına benzemiyor; sk-ant-admin ile başlamalı.")
        }
    }
}

fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(char::from(b));
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Token raporunun kova genişliği.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BucketWidth {
    /// Saatlik; son 5 saat için.
    Hour,
    /// Günlük; ay toplamı için.
    Day,
}

impl BucketWidth {
    fn query(self) -> &'static str {
        match self {
            Self::Hour => "bucket_width=1h&limit=168",
            Self::Day => "bucket_width=1d&limit=31",
        }
    }
}

/// Token raporu isteği (yol + sorgu).
#[must_use]
pub fn usage_report_path(
    start_ms: EpochMs,
    end_ms: EpochMs,
    width: BucketWidth,
    page: Option<&str>,
) -> String {
    let mut p = format!(
        "/v1/organizations/usage_report/messages?starting_at={}&ending_at={}&{}",
        encode(&format_rfc3339(start_ms)),
        encode(&format_rfc3339(end_ms)),
        width.query(),
    );
    if let Some(page) = page {
        p.push_str("&page=");
        p.push_str(&encode(page));
    }
    p
}

/// Günlük maliyet raporu isteği.
#[must_use]
pub fn cost_report_path(start_ms: EpochMs, end_ms: EpochMs, page: Option<&str>) -> String {
    let mut p = format!(
        "/v1/organizations/cost_report?starting_at={}&ending_at={}&limit=31",
        encode(&format_rfc3339(start_ms)),
        encode(&format_rfc3339(end_ms)),
    );
    if let Some(page) = page {
        p.push_str("&page=");
        p.push_str(&encode(page));
    }
    p
}

/// Bir sayfanın toplamı.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UsagePage {
    pub tokens: TokenCounts,
    pub buckets: u32,
    pub next_page: Option<String>,
}

fn next_page(v: &Value) -> Option<String> {
    if v.get("has_more").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    v.get("next_page")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn u(v: &Value, k: &str) -> u64 {
    v.get(k).and_then(Value::as_u64).unwrap_or(0)
}

/// `usage_report/messages` yanıtı. Bilinmeyen alanlar yok sayılır.
pub fn parse_usage_report(body: &str) -> Result<UsagePage, String> {
    let v: Value = serde_json::from_str(body).map_err(|_| "Yanıt JSON değil".to_owned())?;
    let data = v
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| "Yanıtta data dizisi yok".to_owned())?;
    let mut page = UsagePage {
        next_page: next_page(&v),
        ..UsagePage::default()
    };
    for bucket in data {
        page.buckets = page.buckets.saturating_add(1);
        for r in bucket
            .get("results")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let cc = r.get("cache_creation").cloned().unwrap_or(Value::Null);
            page.tokens.add(&TokenCounts {
                input: u(r, "uncached_input_tokens"),
                output: u(r, "output_tokens"),
                cache_creation: u(&cc, "ephemeral_1h_input_tokens")
                    .saturating_add(u(&cc, "ephemeral_5m_input_tokens")),
                cache_read: u(r, "cache_read_input_tokens"),
            });
        }
    }
    Ok(page)
}

/// Ondalık sent metnini mikro dolara çevirir ("123.4567" sent → 1 234 567 µ$).
fn cents_to_micros(s: &str) -> Option<u64> {
    let s = s.trim();
    let (int, frac) = s.split_once('.').unwrap_or((s, ""));
    if int.is_empty()
        || !int.bytes().all(|b| b.is_ascii_digit())
        || !frac.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let mut f: String = frac.chars().take(4).collect();
    while f.len() < 4 {
        f.push('0');
    }
    int.parse::<u64>()
        .ok()?
        .checked_mul(10_000)?
        .checked_add(f.parse().ok()?)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CostPage {
    pub usd_micros: u64,
    pub next_page: Option<String>,
}

/// `cost_report` yanıtı; yalnızca USD toplanır.
pub fn parse_cost_report(body: &str) -> Result<CostPage, String> {
    let v: Value = serde_json::from_str(body).map_err(|_| "Yanıt JSON değil".to_owned())?;
    let data = v
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| "Yanıtta data dizisi yok".to_owned())?;
    let mut page = CostPage {
        next_page: next_page(&v),
        ..CostPage::default()
    };
    for bucket in data {
        for r in bucket
            .get("results")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let currency = r.get("currency").and_then(Value::as_str).unwrap_or("USD");
            if !currency.eq_ignore_ascii_case("USD") {
                continue;
            }
            let micros = match r.get("amount") {
                Some(Value::String(s)) => cents_to_micros(s),
                Some(Value::Number(n)) => {
                    n.as_f64().filter(|f| f.is_finite() && *f >= 0.0).map(|f| {
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let m = (f * 10_000.0).round() as u64;
                        m
                    })
                }
                _ => None,
            };
            page.usd_micros = page.usd_micros.saturating_add(micros.unwrap_or(0));
        }
    }
    Ok(page)
}

/// HTTP durum kodunu kullanıcıya gösterilecek metne çevirir.
#[must_use]
pub fn status_message(status: u16) -> String {
    match status {
        401 => "Admin anahtarı reddedildi (401). Anahtarı kontrol edin.".to_owned(),
        403 => "Bu anahtarın kullanım raporuna izni yok (403). Bireysel hesaplar ve Team planları Admin API'yi desteklemez.".to_owned(),
        404 => "Kullanım raporu ucu bulunamadı (404).".to_owned(),
        429 => "Çok sık istek (429); bir süre sonra yeniden denenecek.".to_owned(),
        s if s >= 500 => format!("Anthropic sunucusu yanıt vermedi ({s})."),
        s => format!("Beklenmeyen yanıt ({s})."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_and_checks_keys() {
        assert_eq!(classify_key("sk-ant-admin01-abc"), KeyKind::Admin);
        assert_eq!(classify_key(" sk-ant-api03-abc"), KeyKind::RegularApiKey);
        assert_eq!(classify_key("hello"), KeyKind::Unknown);
        let ok = check_admin_key(" sk-ant-admin01-0123456789abcdef ");
        assert_eq!(ok.as_deref(), Ok("sk-ant-admin01-0123456789abcdef"));
        let err = check_admin_key("sk-ant-api03-0123456789abcdef")
            .err()
            .unwrap_or_default();
        assert!(err.contains("organizasyon"));
        assert!(!err.contains("0123456789"), "hata anahtarı içermemeli");
        assert!(check_admin_key("sk-ant-admin01 with space").is_err());
    }

    #[test]
    fn builds_paths() {
        let p = usage_report_path(0, 3_600_000, BucketWidth::Hour, Some("page/2=="));
        assert!(p.starts_with(
            "/v1/organizations/usage_report/messages?starting_at=1970-01-01T00%3A00%3A00Z"
        ));
        assert!(p.contains("bucket_width=1h"));
        assert!(p.ends_with("&page=page%2F2%3D%3D"));
        assert!(
            usage_report_path(0, 1, BucketWidth::Day, None).contains("bucket_width=1d&limit=31")
        );
        assert!(cost_report_path(0, 1, None).starts_with("/v1/organizations/cost_report?"));
    }

    #[test]
    fn parses_usage_report() {
        let body = r#"{"data":[
            {"starting_at":"a","ending_at":"b","results":[
                {"uncached_input_tokens":100,"output_tokens":50,"cache_read_input_tokens":1000,
                 "cache_creation":{"ephemeral_1h_input_tokens":5,"ephemeral_5m_input_tokens":7},"model":"x","extra":1},
                {"uncached_input_tokens":1}]},
            {"starting_at":"c","ending_at":"d","results":[]}],
            "has_more":true,"next_page":"p2"}"#;
        let page = parse_usage_report(body).unwrap_or_default();
        assert_eq!(page.buckets, 2);
        assert_eq!(page.tokens.input, 101);
        assert_eq!(page.tokens.output, 50);
        assert_eq!(page.tokens.cache_creation, 12);
        assert_eq!(page.tokens.cache_read, 1000);
        assert_eq!(page.next_page.as_deref(), Some("p2"));
        assert!(parse_usage_report("{}").is_err());
        assert!(parse_usage_report("nope").is_err());
    }

    #[test]
    fn parses_cost_report_in_cents() {
        let body = r#"{"data":[{"results":[
            {"amount":"123.4567","currency":"USD"},
            {"amount":"0.5","currency":"USD"},
            {"amount":"999","currency":"EUR"},
            {"amount":2.25}]}],"has_more":false,"next_page":"ignored"}"#;
        let page = parse_cost_report(body).unwrap_or_default();
        // 123.4567 + 0.5 + 2.25 sent = 126.2067 sent = 1 262 067 µ$
        assert_eq!(page.usd_micros, 1_262_067);
        assert_eq!(page.next_page, None);
        assert_eq!(cents_to_micros("1"), Some(10_000));
        assert_eq!(cents_to_micros("-1"), None);
    }

    #[test]
    fn status_messages_do_not_leak_details() {
        assert!(status_message(401).contains("401"));
        assert!(status_message(503).contains("503"));
    }
}
