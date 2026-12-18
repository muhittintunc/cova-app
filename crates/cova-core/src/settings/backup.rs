//! Ayarları JSON olarak yedekleme ve geri yükleme (Adım 2/3).
//!
//! Dışa aktarılan dosyada gizli veya cihaza bağlı hiçbir şey bulunmaz:
//! - `license` bölümü (anahtar ipucu, deneme başlangıcı, geliştirici kilidi) çıkarılır,
//! - `bridge.extensionId` (eşleştirilmiş tarayıcı uzantısı) çıkarılır.
//!
//! API anahtarları, köprü belirteci ve sabitlenen pano öğeleri zaten ayar dosyasında
//! değil, işletim sisteminin anahtar zincirinde veya DPAPI ile şifreli dosyalarda
//! durur; bu yüzden dışa aktarıma hiç girmez.
//!
//! İçe aktarma; biçim işaretini, biçim sürümünü ve şema sürümünü denetler, eski
//! şemaları göç ettirir, her alanın tipini [`Settings`] ile doğrular ve sonucu
//! `sanitized()` ile geçerli aralıklara çeker. Lisans ve uzantı eşleşmesi içe
//! aktarmadan etkilenmez.

use serde_json::{Map, Value, json};

use super::migrate::migrate;
use super::schema::Settings;
use crate::CoreError;

/// Dosyanın Cova ayar yedeği olduğunu gösteren işaret.
pub const BACKUP_FORMAT: &str = "cova-settings";
/// Yedek biçiminin sürümü (şema sürümünden ayrıdır).
pub const BACKUP_FORMAT_VERSION: u64 = 1;
/// İçe aktarılacak en büyük dosya.
pub const MAX_BACKUP_BYTES: usize = 1024 * 1024;

/// Yedekten çıkarılan ve içe aktarmada korunan alanlar.
fn strip_private(settings: &mut Map<String, Value>) {
    settings.remove("license");
    if let Some(Value::Object(bridge)) = settings.get_mut("bridge") {
        bridge.remove("extensionId");
    }
}

/// Yedek dosyasının adı, ör. `cova-ayarlar-20261218-091500.json` (UTC).
pub fn backup_file_name(unix_secs: u64) -> String {
    let day = i64::try_from(unix_secs / 86_400).unwrap_or(0);
    let (y, m, d) = crate::ai::time::civil_from_days(day);
    let rem = unix_secs % 86_400;
    format!(
        "cova-ayarlar-{y:04}{m:02}{d:02}-{:02}{:02}{:02}.json",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// Ayarları gizli alanlar çıkarılmış, okunabilir bir JSON yedeğine çevirir.
pub fn export_backup(
    settings: &Settings,
    app_version: &str,
    exported_at_unix: u64,
) -> Result<String, CoreError> {
    let mut value = serde_json::to_value(settings)?;
    if let Value::Object(map) = &mut value {
        strip_private(map);
    }
    let doc = json!({
        "format": BACKUP_FORMAT,
        "formatVersion": BACKUP_FORMAT_VERSION,
        "appVersion": app_version,
        "exportedAtUnix": exported_at_unix,
        "settings": value,
    });
    Ok(serde_json::to_string_pretty(&doc)? + "\n")
}

fn invalid(msg: impl Into<String>) -> CoreError {
    CoreError::InvalidPatch(msg.into())
}

/// Yedeği doğrular ve içe aktarılacak ayarları döndürür. Dönen değerde `license`
/// ve `bridge.extensionId` alanları `current` ile aynıdır.
pub fn import_backup(text: &str, current: &Settings) -> Result<Settings, CoreError> {
    if text.len() > MAX_BACKUP_BYTES {
        return Err(invalid("yedek dosyası 1 MB sınırını aşıyor"));
    }
    let doc: Value = serde_json::from_str(text.trim_start_matches('\u{FEFF}'))
        .map_err(|e| invalid(format!("dosya JSON değil (satır {})", e.line())))?;
    let Value::Object(mut doc) = doc else {
        return Err(invalid("dosya bir Cova ayar yedeği değil"));
    };
    if doc.get("format").and_then(Value::as_str) != Some(BACKUP_FORMAT) {
        return Err(invalid("dosya bir Cova ayar yedeği değil"));
    }
    match doc.get("formatVersion").and_then(Value::as_u64) {
        Some(v) if (1..=BACKUP_FORMAT_VERSION).contains(&v) => {}
        Some(v) => {
            return Err(invalid(format!(
                "yedek biçimi {v} bu sürümde okunamıyor; Cova'yı güncelleyin"
            )));
        }
        None => return Err(invalid("yedek biçim sürümü eksik")),
    }
    let Some(Value::Object(settings)) = doc.remove("settings") else {
        return Err(invalid("yedekte ayar bölümü yok"));
    };
    if !settings.contains_key("schemaVersion") {
        return Err(invalid("yedekte şema sürümü yok"));
    }
    let (migrated, _) = migrate(Value::Object(settings))?;
    let Value::Object(mut map) = migrated else {
        return Err(invalid("ayar bölümü bir nesne değil"));
    };
    strip_private(&mut map);
    let mut imported: Settings = serde_json::from_value(Value::Object(map))
        .map_err(|e| invalid(format!("yedekteki bir ayar geçersiz: {e}")))?;
    imported.license = current.license.clone();
    imported
        .bridge
        .extension_id
        .clone_from(&current.bridge.extension_id);
    Ok(imported.sanitized())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::SCHEMA_VERSION;
    use crate::settings::schema::ThemeId;

    fn sample() -> Settings {
        let mut s = Settings::default();
        s.license.key_hint = Some("ABCD".into());
        s.license.dev_unlock = true;
        s.bridge.extension_id = Some("abcdefghijklmnopabcdefghijklmnop".into());
        s.focus.task_label = "Rapor".into();
        s
    }

    #[test]
    fn export_has_marker_and_no_private_fields() {
        let text = export_backup(&sample(), "1.2.3", 1_766_000_000).unwrap();
        let doc: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(doc["format"], BACKUP_FORMAT);
        assert_eq!(doc["formatVersion"], 1);
        assert_eq!(doc["appVersion"], "1.2.3");
        assert_eq!(doc["settings"]["schemaVersion"], SCHEMA_VERSION);
        assert!(doc["settings"].get("license").is_none());
        assert!(doc["settings"]["bridge"].get("extensionId").is_none());
        assert!(!text.contains("ABCD"));
        assert!(!text.contains("abcdefghijklmnop"));
        assert_eq!(doc["settings"]["focus"]["taskLabel"], "Rapor");
    }

    #[test]
    fn round_trip_keeps_current_license_and_extension() {
        let mut exported_from = sample();
        exported_from.appearance.theme = ThemeId::PureOled;
        exported_from.shortcuts.focus = String::new();
        let text = export_backup(&exported_from, "1", 0).unwrap();

        let mut current = Settings::default();
        current.license.key_hint = Some("WXYZ".into());
        current.bridge.extension_id = None;
        let imported = import_backup(&text, &current).unwrap();
        assert_eq!(imported.appearance.theme, ThemeId::PureOled);
        assert_eq!(imported.shortcuts.focus, "");
        assert_eq!(imported.focus.task_label, "Rapor");
        assert_eq!(imported.license, current.license);
        assert_eq!(imported.bridge.extension_id, None);
    }

    #[test]
    fn old_schema_is_migrated() {
        let text = json!({
            "format": BACKUP_FORMAT,
            "formatVersion": 1,
            "settings": { "schemaVersion": 4, "shelf": { "dwellMs": 250 } }
        })
        .to_string();
        let s = import_backup(&text, &Settings::default()).unwrap();
        assert_eq!(s.shelf.dwell_ms, 250);
        assert_eq!(s.schema_version, SCHEMA_VERSION);
        assert_eq!(s.shortcuts.toggle_island, "Alt+Shift+Space");
    }

    #[test]
    fn rejects_foreign_newer_and_malformed_files() {
        let cur = Settings::default();
        assert!(import_backup("not json", &cur).is_err());
        assert!(import_backup("[]", &cur).is_err());
        assert!(
            import_backup(r#"{"schemaVersion":10}"#, &cur).is_err(),
            "işaretsiz ham ayar dosyası"
        );
        let newer_format =
            json!({"format": BACKUP_FORMAT, "formatVersion": 2, "settings": {"schemaVersion": 1}});
        assert!(import_backup(&newer_format.to_string(), &cur).is_err());
        let newer_schema =
            json!({"format": BACKUP_FORMAT, "formatVersion": 1, "settings": {"schemaVersion": 99}});
        assert!(matches!(
            import_backup(&newer_schema.to_string(), &cur),
            Err(CoreError::SettingsTooNew { found: 99, .. })
        ));
        let bad_type = json!({"format": BACKUP_FORMAT, "formatVersion": 1,
            "settings": {"schemaVersion": SCHEMA_VERSION, "shelf": {"dwellMs": "çok"}}});
        let err = import_backup(&bad_type.to_string(), &cur)
            .unwrap_err()
            .to_string();
        assert!(err.contains("geçersiz"), "{err}");
        let huge = " ".repeat(MAX_BACKUP_BYTES + 1);
        assert!(import_backup(&huge, &cur).is_err());
    }

    #[test]
    fn imported_values_are_sanitized() {
        let text = json!({"format": BACKUP_FORMAT, "formatVersion": 1,
            "settings": {"schemaVersion": SCHEMA_VERSION, "shelf": {"dwellMs": 99_999},
                "shortcuts": {"clipboard": "V"}}})
        .to_string();
        let s = import_backup(&text, &Settings::default()).unwrap();
        assert!(s.shelf.dwell_ms < 99_999);
        assert_eq!(s.shortcuts.clipboard, "Alt+Shift+V");
    }

    #[test]
    fn file_name_uses_utc_timestamp() {
        assert_eq!(backup_file_name(0), "cova-ayarlar-19700101-000000.json");
        assert_eq!(
            backup_file_name(86_400 + 3_723),
            "cova-ayarlar-19700102-010203.json"
        );
    }
}
