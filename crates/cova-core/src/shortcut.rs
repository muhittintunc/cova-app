//! Global kısayol metni (Hızlı Not, Modül E).
//!
//! Ayarlarda `Alt+Shift+N` biçiminde saklanır. Burada yalnızca biçim doğrulanır ve
//! tek bir yazıma getirilir; kaydı `tauri-plugin-global-shortcut` yapar. Kısayol en
//! az bir değiştirici ve tek bir tuş içermelidir; değiştiricisiz bir harf yazarken
//! her basışı yakalayacağı için reddedilir.

/// Hızlı Not'un varsayılan kısayolu.
pub const DEFAULT_SCRATCHPAD_SHORTCUT: &str = "Alt+Shift+N";

const MODIFIERS: [(&str, &[&str]); 4] = [
    ("Ctrl", &["ctrl", "control"]),
    ("Alt", &["alt", "option"]),
    ("Shift", &["shift"]),
    ("Super", &["super", "win", "meta", "cmd", "command"]),
];

fn key_name(raw: &str) -> Option<String> {
    let k = raw.trim();
    let upper = k.to_ascii_uppercase();
    if upper.len() == 1 && upper.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Some(upper);
    }
    if let Some(n) = upper.strip_prefix('F')
        && let Ok(n) = n.parse::<u8>()
        && (1..=24).contains(&n)
    {
        return Some(format!("F{n}"));
    }
    match upper.as_str() {
        "SPACE" => Some("Space".into()),
        "ENTER" | "RETURN" => Some("Enter".into()),
        _ => None,
    }
}

/// Kısayolu doğrular ve `Ctrl+Alt+Shift+Super+Tuş` sırasıyla yazar.
/// Geçersizse `None`.
pub fn normalize_shortcut(input: &str) -> Option<String> {
    let parts: Vec<&str> = input.split('+').map(str::trim).collect();
    let (key, mods) = parts.split_last()?;
    let key = key_name(key)?;
    let mut seen = [false; 4];
    for m in mods {
        let lower = m.to_ascii_lowercase();
        let idx = MODIFIERS
            .iter()
            .position(|(_, names)| names.contains(&lower.as_str()))?;
        if seen[idx] {
            return None;
        }
        seen[idx] = true;
    }
    if !seen.iter().any(|s| *s) {
        return None;
    }
    let mut out: Vec<String> = MODIFIERS
        .iter()
        .zip(seen)
        .filter(|(_, on)| *on)
        .map(|((name, _), _)| (*name).to_owned())
        .collect();
    out.push(key);
    Some(out.join("+"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_order_and_case() {
        assert_eq!(
            normalize_shortcut("shift+alt+n").as_deref(),
            Some("Alt+Shift+N")
        );
        assert_eq!(normalize_shortcut("Win + F5").as_deref(), Some("Super+F5"));
        assert_eq!(
            normalize_shortcut("control+Space").as_deref(),
            Some("Ctrl+Space")
        );
        assert_eq!(
            normalize_shortcut(DEFAULT_SCRATCHPAD_SHORTCUT).as_deref(),
            Some(DEFAULT_SCRATCHPAD_SHORTCUT)
        );
    }

    #[test]
    fn rejects_bare_keys_duplicates_and_nonsense() {
        assert_eq!(normalize_shortcut("N"), None);
        assert_eq!(normalize_shortcut("Alt+Alt+N"), None);
        assert_eq!(normalize_shortcut("Alt+Shift"), None);
        assert_eq!(normalize_shortcut("Alt+F25"), None);
        assert_eq!(normalize_shortcut("Hyper+N"), None);
        assert_eq!(normalize_shortcut(""), None);
    }
}
