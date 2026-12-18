//! Akıllı Pano'nun tek tıkla metin dönüşümleri (Adım 2/3).
//!
//! Dönüşümler saf fonksiyondur; sonucu panoya yazmak ve isteğe bağlı yapıştırmak
//! uygulama katmanının işidir. Cova panoya zaten yalnızca düz metin
//! (`CF_UNICODETEXT`) yazar; "düz metin" dönüşümü buna ek olarak görünmez ve
//! yönlendirme karakterlerini temizler.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TextTransform {
    /// Biçimsiz metin: görünmez karakterler atılır, bölünmez boşluk normal boşluk
    /// olur, satır sonları `\n`'e iner, satır sonundaki boşluklar silinir.
    Plain,
    /// Geçerli JSON'u iki boşluk girintiyle yazar.
    JsonPretty,
    Upper,
    Lower,
    /// Satır içindeki ardışık boşlukları teke indirir, satır başı/sonu boşluklarını
    /// ve art arda gelen boş satırları siler.
    CollapseWhitespace,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TransformError {
    #[error("metin geçerli JSON değil: {0}")]
    InvalidJson(String),
}

/// Görünmez biçim karakterleri: sıfır genişlikli boşluklar, BOM, yumuşak tire ve
/// yazım yönü işaretleri.
fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
    )
}

fn is_inline_space(c: char) -> bool {
    c != '\n' && c.is_whitespace()
}

fn plain(text: &str) -> String {
    let unified = text.replace("\r\n", "\n").replace('\r', "\n");
    let cleaned: String = unified
        .chars()
        .filter(|c| !is_invisible(*c))
        .map(|c| match c {
            '\u{00A0}' | '\u{2007}' | '\u{202F}' => ' ',
            other => other,
        })
        .collect();
    cleaned
        .split('\n')
        .map(|line| line.trim_end_matches(is_inline_space))
        .collect::<Vec<_>>()
        .join("\n")
}

fn collapse(text: &str) -> String {
    let unified = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<String> = Vec::new();
    for line in unified.split('\n') {
        let squeezed = line
            .split(is_inline_space)
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        if squeezed.is_empty() && lines.last().is_none_or(String::is_empty) {
            continue;
        }
        lines.push(squeezed);
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines.join("\n")
}

fn json_pretty(text: &str) -> Result<String, TransformError> {
    let trimmed = text.trim_start_matches('\u{FEFF}').trim();
    let value: serde_json::Value = serde_json::from_str(trimmed).map_err(|e| {
        TransformError::InvalidJson(format!("satır {}, sütun {}", e.line(), e.column()))
    })?;
    serde_json::to_string_pretty(&value).map_err(|e| TransformError::InvalidJson(e.to_string()))
}

fn upper(text: &str, turkish: bool) -> String {
    if !turkish {
        return text.to_uppercase();
    }
    text.chars()
        .map(|c| match c {
            'i' => "İ".to_owned(),
            'ı' => "I".to_owned(),
            other => other.to_uppercase().collect(),
        })
        .collect()
}

fn lower(text: &str, turkish: bool) -> String {
    if !turkish {
        return text.to_lowercase();
    }
    text.chars()
        .map(|c| match c {
            'I' => "ı".to_owned(),
            'İ' => "i".to_owned(),
            other => other.to_lowercase().collect(),
        })
        .collect()
}

/// Dönüşümü uygular. `turkish` açıkken büyük/küçük harf Türkçe kuralını izler
/// (i ↔ İ, ı ↔ I). Yalnızca JSON biçimlendirme başarısız olabilir.
pub fn apply(
    transform: TextTransform,
    text: &str,
    turkish: bool,
) -> Result<String, TransformError> {
    Ok(match transform {
        TextTransform::Plain => plain(text),
        TextTransform::JsonPretty => json_pretty(text)?,
        TextTransform::Upper => upper(text, turkish),
        TextTransform::Lower => lower(text, turkish),
        TextTransform::CollapseWhitespace => collapse(text),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_strips_invisible_and_normalizes_lines() {
        let src = "\u{FEFF}Mer\u{200B}haba\u{00A0}dünya  \r\n\u{202E}ikinci\u{00AD} satır\t\r\n";
        assert_eq!(
            apply(TextTransform::Plain, src, false).unwrap(),
            "Merhaba dünya\nikinci satır\n"
        );
    }

    #[test]
    fn plain_keeps_regular_text_unchanged() {
        let src = "a  b\n\n  girintili";
        assert_eq!(apply(TextTransform::Plain, src, false).unwrap(), src);
    }

    #[test]
    fn json_pretty_formats_valid_json() {
        let out = apply(
            TextTransform::JsonPretty,
            " {\"a\":1,\"b\":[true,null]} ",
            false,
        )
        .unwrap();
        assert_eq!(
            out,
            "{\n  \"a\": 1,\n  \"b\": [\n    true,\n    null\n  ]\n}"
        );
    }

    #[test]
    fn json_pretty_reports_position_without_echoing_content() {
        let err = apply(TextTransform::JsonPretty, "{\"gizli\": ", false).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("satır 1"), "{msg}");
        assert!(
            !msg.contains("gizli"),
            "hata metni içerik taşımamalı: {msg}"
        );
    }

    #[test]
    fn case_changes_follow_unicode_rules() {
        assert_eq!(
            apply(TextTransform::Upper, "straße ab", false).unwrap(),
            "STRASSE AB"
        );
        assert_eq!(apply(TextTransform::Lower, "ÇIĞ", false).unwrap(), "çiğ");
    }

    #[test]
    fn turkish_case_keeps_dotted_and_dotless_i() {
        assert_eq!(
            apply(TextTransform::Upper, "istanbul ılık", true).unwrap(),
            "İSTANBUL ILIK"
        );
        assert_eq!(
            apply(TextTransform::Lower, "İSTANBUL ILIK", true).unwrap(),
            "istanbul ılık"
        );
    }

    #[test]
    fn collapse_squeezes_spaces_and_blank_lines() {
        let src = "  bir   iki\t\tüç \r\n\r\n\r\n  dört  \n\n";
        assert_eq!(
            apply(TextTransform::CollapseWhitespace, src, false).unwrap(),
            "bir iki üç\n\ndört"
        );
    }
}
