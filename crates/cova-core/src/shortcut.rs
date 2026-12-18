//! Global kısayol metinleri (Hızlı Not, Modül E; Adım 2/3: ada, pano, odak, medya).
//!
//! Ayarlarda `Alt+Shift+N` biçiminde saklanır. Burada yalnızca biçim doğrulanır ve
//! tek bir yazıma getirilir; kaydı `tauri-plugin-global-shortcut` yapar. Kısayol en
//! az bir değiştirici ve tek bir tuş içermelidir; değiştiricisiz bir harf yazarken
//! her basışı yakalayacağı için reddedilir.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Hızlı Not'un varsayılan kısayolu.
pub const DEFAULT_SCRATCHPAD_SHORTCUT: &str = "Alt+Shift+N";
/// Adayı göster/gizle.
pub const DEFAULT_TOGGLE_ISLAND_SHORTCUT: &str = "Alt+Shift+Space";
/// Akıllı Pano'yu aç (arama kutusu odaklı).
pub const DEFAULT_CLIPBOARD_SHORTCUT: &str = "Alt+Shift+V";
/// Odak Stüdyosu penceresi.
pub const DEFAULT_FOCUS_SHORTCUT: &str = "Alt+Shift+F";
/// Medya oynat/duraklat. Kullanıcı bir tuş belirtmediği için `P` (play) seçildi.
pub const DEFAULT_MEDIA_SHORTCUT: &str = "Alt+Shift+P";

/// Global kısayolla tetiklenen eylemler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ShortcutAction {
    ToggleIsland,
    Clipboard,
    Scratchpad,
    Focus,
    MediaPlayPause,
}

impl ShortcutAction {
    /// Ayarlar ekranındaki sıra.
    pub const ALL: [Self; 5] = [
        Self::ToggleIsland,
        Self::Clipboard,
        Self::Scratchpad,
        Self::Focus,
        Self::MediaPlayPause,
    ];

    /// Aynı tuş birden çok eyleme yazılmışsa öncelik sırası: önce kalan kazanır.
    /// Hızlı Not en eski (v5) ve kullanıcının seçmiş olabileceği kısayol olduğu
    /// için ilk sıradadır; sonradan eklenen varsayılanlar onunla çakışırsa kapanır.
    pub const PRIORITY: [Self; 5] = [
        Self::Scratchpad,
        Self::ToggleIsland,
        Self::Clipboard,
        Self::Focus,
        Self::MediaPlayPause,
    ];

    pub const fn default_shortcut(self) -> &'static str {
        match self {
            Self::ToggleIsland => DEFAULT_TOGGLE_ISLAND_SHORTCUT,
            Self::Clipboard => DEFAULT_CLIPBOARD_SHORTCUT,
            Self::Scratchpad => DEFAULT_SCRATCHPAD_SHORTCUT,
            Self::Focus => DEFAULT_FOCUS_SHORTCUT,
            Self::MediaPlayPause => DEFAULT_MEDIA_SHORTCUT,
        }
    }
}

/// Bir kısayolun kayıt durumu (arayüz "kayıtlı / başka uygulamada / kapalı" gösterir).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ShortcutStatus {
    pub action: ShortcutAction,
    /// Boş metin: kısayol kapalı.
    pub shortcut: String,
    /// İşletim sistemi kaydı kabul etti mi (başka uygulama tutuyorsa `false`).
    pub registered: bool,
}

/// Ayardaki kısayolu temizler: boş metin "kapalı" demektir ve korunur; geçerli
/// metin tek yazıma getirilir; geçersiz metin eylemin varsayılanına döner.
pub fn sanitize_shortcut(raw: &str, action: ShortcutAction) -> String {
    if raw.trim().is_empty() {
        return String::new();
    }
    normalize_shortcut(raw).unwrap_or_else(|| action.default_shortcut().to_owned())
}

/// Aynı tuş kombinasyonu birden çok eyleme yazılmışsa öncelik sırasına göre ilkini
/// bırakır, sonrakileri kapatır (boş metin). Dilim `PRIORITY` sırasında verilir.
pub fn disable_duplicates(slots: &mut [&mut String]) {
    let mut taken: Vec<String> = Vec::new();
    for slot in slots.iter_mut() {
        if slot.is_empty() {
            continue;
        }
        if taken.iter().any(|t| t == slot.as_str()) {
            slot.clear();
        } else {
            taken.push(slot.to_string());
        }
    }
}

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

    #[test]
    fn defaults_are_valid_and_distinct() {
        let mut seen = Vec::new();
        for a in ShortcutAction::ALL {
            let d = a.default_shortcut();
            assert_eq!(normalize_shortcut(d).as_deref(), Some(d), "{a:?}");
            assert!(!seen.contains(&d), "{a:?} varsayılanı tekrar ediyor");
            seen.push(d);
        }
    }

    #[test]
    fn sanitize_keeps_empty_as_disabled_and_resets_invalid() {
        assert_eq!(sanitize_shortcut("", ShortcutAction::Focus), "");
        assert_eq!(sanitize_shortcut("   ", ShortcutAction::Focus), "");
        assert_eq!(
            sanitize_shortcut("shift+alt+f", ShortcutAction::Focus),
            "Alt+Shift+F"
        );
        assert_eq!(
            sanitize_shortcut("F", ShortcutAction::Clipboard),
            DEFAULT_CLIPBOARD_SHORTCUT
        );
    }

    #[test]
    fn duplicates_after_the_first_are_disabled() {
        let mut a = "Alt+Shift+V".to_owned();
        let mut b = String::new();
        let mut c = "Alt+Shift+V".to_owned();
        let mut d = "Alt+Shift+F".to_owned();
        disable_duplicates(&mut [&mut a, &mut b, &mut c, &mut d]);
        assert_eq!(a, "Alt+Shift+V");
        assert_eq!(b, "");
        assert_eq!(c, "");
        assert_eq!(d, "Alt+Shift+F");
    }
}
