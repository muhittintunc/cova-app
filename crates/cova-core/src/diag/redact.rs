//! Günlük satırlarından ve ayar dosyasından gizli bilgiyi maskeleme.
//!
//! Günlüğe yazılan her satır ve tanılama paketine giren her dosya buradan geçer.
//! Kurallar bilerek geniş tutulur: bir tanıtıcının yanlışlıkla maskelenmesi,
//! bir anahtarın dosyaya düşmesinden iyidir.

use serde_json::Value;

/// Maskelenen değerin yerine yazılan işaret.
pub const MASK: &str = "[gizli]";

/// Bu uzunluk ve üstündeki, hem harf hem rakam içeren base64url/hex dizileri
/// belirteç sayılır (köprü belirteci 43, SHA-256 özeti 64 karakterdir).
const TOKEN_MIN_LEN: usize = 32;

/// Değeri maskelenen anahtar sözcükleri (`anahtar=değer`, `"anahtar": "değer"`).
const SECRET_WORDS: [&str; 8] = [
    "token",
    "password",
    "passwd",
    "secret",
    "api_key",
    "apikey",
    "authorization",
    "cookie",
];

/// Önekleri bilinen anahtarlar: önek korunur, gerisi maskelenir.
const KEY_PREFIXES: [&str; 2] = ["sk-ant-", "COVA-"];

fn is_token_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
}

/// Bir satırdaki anahtarları, belirteçleri, gizli alan değerlerini ve kullanıcı
/// klasörü adlarını maskeler.
#[must_use]
pub fn redact(text: &str) -> String {
    let step = mask_prefixed_keys(text);
    let step = mask_secret_values(&step);
    let step = mask_long_tokens(&step);
    mask_user_dirs(&step)
}

fn mask_prefixed_keys(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < text.len() {
        let hit = KEY_PREFIXES.iter().find(|p| text[i..].starts_with(*p));
        if let Some(prefix) = hit {
            // Öncesi bir kelimenin parçasıysa (ör. "xsk-ant-") yine de maskelenir.
            let start = i + prefix.len();
            let mut end = start;
            while end < bytes.len() && (is_token_byte(bytes[end]) || bytes[end] == b'.') {
                end += 1;
            }
            out.push_str(prefix);
            if end > start {
                out.push_str(MASK);
            }
            i = end;
            continue;
        }
        let ch_len = text[i..].chars().next().map_or(1, char::len_utf8);
        out.push_str(&text[i..i + ch_len]);
        i += ch_len;
    }
    out
}

fn mask_secret_values(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut i = 0;
    while i < text.len() {
        let Some(word) = SECRET_WORDS.iter().find(|w| lower[i..].starts_with(*w)) else {
            i += text[i..].chars().next().map_or(1, char::len_utf8);
            continue;
        };
        // Sözcüğün devamı (ör. "tokenBudget", "token_count") ve ardındaki tırnak atlanır.
        let mut j = i + word.len();
        while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
            j += 1;
        }
        let name = &lower[i..j];
        // Sayısal anlamlı alanlar (bütçe, sayaç, uzunluk) gizli değildir.
        let numeric_name = [
            "budget", "count", "total", "len", "limit", "usage", "input", "output",
        ]
        .iter()
        .any(|n| name.contains(n));
        while j < bytes.len() && (bytes[j] == b'"' || bytes[j] == b'\'') {
            j += 1;
        }
        while j < bytes.len() && bytes[j] == b' ' {
            j += 1;
        }
        if numeric_name || j >= bytes.len() || !(bytes[j] == b'=' || bytes[j] == b':') {
            i = j.max(i + 1);
            continue;
        }
        j += 1;
        while j < bytes.len() && bytes[j] == b' ' {
            j += 1;
        }
        // "Bearer xyz" gibi şema sözcükleri değerin parçası sayılır.
        if lower[j..].starts_with("bearer ") || lower[j..].starts_with("basic ") {
            j += 6;
            while j < bytes.len() && bytes[j] == b' ' {
                j += 1;
            }
        }
        let quote =
            (j < bytes.len() && (bytes[j] == b'"' || bytes[j] == b'\'')).then_some(bytes[j]);
        if quote.is_some() {
            j += 1;
        }
        let start = j;
        while j < bytes.len() {
            let b = bytes[j];
            let stop = match quote {
                Some(q) => b == q,
                None => b == b' ' || b == b',' || b == b';' || b == b'}' || b == b')',
            };
            if stop {
                break;
            }
            j += 1;
        }
        if j > start {
            // Sayı ve mantık değerleri (`token: 42`, `secret: true`) maskelenmez.
            let value = &text[start..j];
            let plain =
                value.parse::<f64>().is_ok() || matches!(value, "true" | "false" | "null" | "None");
            if !plain {
                out.push_str(&text[copied..start]);
                out.push_str(MASK);
                copied = j;
            }
        }
        i = j.max(i + 1);
    }
    out.push_str(&text[copied..]);
    out
}

fn mask_long_tokens(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut i = 0;
    while i < bytes.len() {
        if !is_token_byte(bytes[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && (is_token_byte(bytes[i]) || bytes[i] == b'=') {
            i += 1;
        }
        let run = &text[start..i];
        let has_digit = run.bytes().any(|b| b.is_ascii_digit());
        let has_alpha = run.bytes().any(|b| b.is_ascii_alphabetic());
        if run.len() >= TOKEN_MIN_LEN && has_digit && has_alpha && run != MASK {
            out.push_str(&text[copied..start]);
            out.push_str(MASK);
            copied = i;
        }
    }
    out.push_str(&text[copied..]);
    out
}

/// `C:\Users\ad\…`, `/home/ad/…` ve `/Users/ad/…` içindeki kullanıcı adını maskeler.
fn mask_user_dirs(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let lower = text.to_ascii_lowercase();
    let mut copied = 0;
    let mut i = 0;
    while i < text.len() {
        let hit = ["\\users\\", "\\\\users\\\\", "/users/", "/home/"]
            .iter()
            .find(|p| lower[i..].starts_with(*p));
        let Some(prefix) = hit else {
            i += text[i..].chars().next().map_or(1, char::len_utf8);
            continue;
        };
        let start = i + prefix.len();
        let mut j = start;
        let bytes = text.as_bytes();
        while j < bytes.len() && !matches!(bytes[j], b'\\' | b'/' | b'"' | b' ' | b'\'') {
            j += 1;
        }
        let name = &text[start..j];
        // `C:\Users\Public` ve `Default` gibi ortak klasörler kişi adı değildir.
        if j > start
            && !matches!(
                name.to_ascii_lowercase().as_str(),
                "public" | "default" | "all users"
            )
        {
            out.push_str(&text[copied..start]);
            out.push_str("***");
            copied = j;
        }
        i = j.max(i + 1);
    }
    out.push_str(&text[copied..]);
    out
}

/// Ayar JSON'unda adı gizli alana benzeyen dize alanlarını tamamen, diğer dizeleri
/// `redact` kurallarıyla maskeler.
pub fn redact_json(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, v) in map.iter_mut() {
                let k = key.to_ascii_lowercase();
                let secret_name = [
                    "token", "secret", "password", "apikey", "api_key", "keyhint", "key_hint",
                    "hash",
                ]
                .iter()
                .any(|w| k.contains(w));
                if secret_name && v.is_string() {
                    *v = Value::String(MASK.to_owned());
                } else {
                    redact_json(v);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(redact_json),
        Value::String(s) => {
            let masked = redact(s);
            if masked != *s {
                *s = masked;
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_anthropic_and_license_keys_but_keeps_prefix() {
        let line = "anahtar sk-ant-admin01-AbC_def-123 ve COVA-DEV-0a1b.ff22 geçersiz";
        let out = redact(line);
        assert_eq!(out, "anahtar sk-ant-[gizli] ve COVA-[gizli] geçersiz");
    }

    #[test]
    fn masks_secret_field_values_in_kv_and_json_forms() {
        assert_eq!(redact("token=abc123 sonra"), "token=[gizli] sonra");
        assert_eq!(
            redact(r#"{"sessionToken": "xyz", "a": 1}"#),
            r#"{"sessionToken": "[gizli]", "a": 1}"#
        );
        assert_eq!(
            redact("Authorization: Bearer abc.def"),
            "Authorization: Bearer [gizli]"
        );
        assert_eq!(redact("password: 'p a s'"), "password: '[gizli]'");
    }

    #[test]
    fn leaves_numeric_and_count_fields_alone() {
        assert_eq!(redact("token=42"), "token=42");
        assert_eq!(
            redact("sessionTokenBudget: 88000"),
            "sessionTokenBudget: 88000"
        );
        assert_eq!(
            redact("output_tokens=1200 input_tokens: 5"),
            "output_tokens=1200 input_tokens: 5"
        );
        assert_eq!(redact("secret: true"), "secret: true");
    }

    #[test]
    fn masks_long_mixed_tokens_only() {
        let token = "q3Zx9_-kP0aB7cD2eF4gH6iJ8kL1mN3oP5qR7sT9uV";
        assert_eq!(redact(&format!("hello {token} ok")), "hello [gizli] ok");
        // Yalnız harfli uzun dizi (ör. uzantı kimliği) korunur.
        let ext = "abcdefghijklmnopabcdefghijklmnop";
        assert_eq!(redact(ext), ext);
        // Kısa dizi korunur.
        assert_eq!(redact("abc123"), "abc123");
    }

    #[test]
    fn masks_user_folder_names() {
        assert_eq!(
            redact(r"C:\Users\Muhittin\.claude\projects"),
            r"C:\Users\***\.claude\projects"
        );
        assert_eq!(redact("/home/ayse/.claude"), "/home/***/.claude");
        assert_eq!(redact(r"C:\Users\Public\x"), r"C:\Users\Public\x");
        assert_eq!(redact(r#""C:\\Users\\ali\\x""#), r#""C:\\Users\\***\\x""#);
    }

    #[test]
    fn redact_is_idempotent_and_keeps_unicode() {
        let line = "Ada açıldı · şğü token=abc";
        let once = redact(line);
        assert_eq!(redact(&once), once);
        assert!(once.contains("şğü"));
    }

    #[test]
    fn json_redaction_masks_secret_named_strings_and_paths() {
        let mut v = serde_json::json!({
            "license": { "keyHint": "…cdef", "tier": "free" },
            "ai": { "claudeDirOverride": "C:\\Users\\Muhittin\\.claude", "sessionTokenBudget": 88000 },
            "bridge": { "extensionId": "abcdefghijklmnopabcdefghijklmnop", "tokenHash": "deadbeef" },
            "list": ["sk-ant-api03-xyz"]
        });
        redact_json(&mut v);
        assert_eq!(v["license"]["keyHint"], MASK);
        assert_eq!(v["license"]["tier"], "free");
        assert_eq!(v["ai"]["claudeDirOverride"], "C:\\Users\\***\\.claude");
        assert_eq!(v["ai"]["sessionTokenBudget"], 88000);
        assert_eq!(
            v["bridge"]["extensionId"],
            "abcdefghijklmnopabcdefghijklmnop"
        );
        assert_eq!(v["bridge"]["tokenHash"], MASK);
        assert_eq!(v["list"][0], "sk-ant-[gizli]");
    }
}
