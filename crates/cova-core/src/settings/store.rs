//! Ayar dosyasını okuma/yazma. Yazma atomiktir: önce aynı klasördeki geçici dosyaya
//! yazılır, diske zorlanır, sonra hedefin üzerine yeniden adlandırılır.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::migrate::migrate;
use super::schema::Settings;
use crate::CoreError;

/// Yükleme sonucu.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadOutcome {
    pub settings: Settings,
    /// Dosya bozuktu veya okunamadıysa yedeğinin yolu.
    pub recovered_backup: Option<PathBuf>,
    /// Dosya eski bir sürümdendi ve güncellendi (yeniden yazılmalı).
    pub migrated: bool,
    /// Dosya hiç yoktu (ilk açılış).
    pub first_run: bool,
}

#[derive(Debug, Clone)]
pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Ayarları yükler. Bozuk dosyada hata döndürmez: dosyayı yedekler ve varsayılanlarla
    /// devam eder. Yalnızca yedekleme de başarısız olursa hata döner.
    pub fn load(&self) -> Result<LoadOutcome, CoreError> {
        let raw = match fs::read_to_string(&self.path) {
            Ok(raw) => raw,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(LoadOutcome {
                    settings: Settings::default(),
                    recovered_backup: None,
                    migrated: false,
                    first_run: true,
                });
            }
            Err(source) => {
                return Err(CoreError::SettingsRead {
                    path: self.path.clone(),
                    source,
                });
            }
        };

        let parsed = serde_json::from_str::<Value>(&raw)
            .map_err(CoreError::from)
            .and_then(migrate)
            .and_then(|(value, migrated)| {
                serde_json::from_value::<Settings>(value)
                    .map(|s| (s, migrated))
                    .map_err(CoreError::from)
            });

        match parsed {
            Ok((settings, migrated)) => Ok(LoadOutcome {
                settings: settings.sanitized(),
                recovered_backup: None,
                migrated,
                first_run: false,
            }),
            Err(_) => {
                let backup = self.backup_broken()?;
                Ok(LoadOutcome {
                    settings: Settings::default(),
                    recovered_backup: Some(backup),
                    migrated: false,
                    first_run: false,
                })
            }
        }
    }

    fn backup_broken(&self) -> Result<PathBuf, CoreError> {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let name = format!("settings.broken-{stamp}.json");
        let backup = self.path.with_file_name(name);
        fs::rename(&self.path, &backup).map_err(|source| CoreError::SettingsWrite {
            path: backup.clone(),
            source,
        })?;
        Ok(backup)
    }

    /// Atomik yazma.
    pub fn save(&self, settings: &Settings) -> Result<(), CoreError> {
        let write_err = |source| CoreError::SettingsWrite {
            path: self.path.clone(),
            source,
        };
        let dir = self
            .path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(dir).map_err(write_err)?;
        let json = serde_json::to_vec_pretty(settings)?;
        let tmp = self.path.with_extension("json.tmp");
        {
            let mut f = fs::File::create(&tmp).map_err(write_err)?;
            f.write_all(&json).map_err(write_err)?;
            f.sync_all().map_err(write_err)?;
        }
        // Windows'ta std::fs::rename MOVEFILE_REPLACE_EXISTING kullanır; hedef varsa ezilir.
        fs::rename(&tmp, &self.path).map_err(write_err)
    }
}

/// Arayüzden gelen kısmi ayarı (JSON Merge Patch, RFC 7396) uygular ve doğrular.
pub fn apply_patch(current: &Settings, patch: &Value) -> Result<Settings, CoreError> {
    if !patch.is_object() {
        return Err(CoreError::InvalidPatch("yama bir nesne olmalı".into()));
    }
    let mut base = serde_json::to_value(current)?;
    merge_patch(&mut base, patch);
    let next: Settings =
        serde_json::from_value(base).map_err(|e| CoreError::InvalidPatch(e.to_string()))?;
    Ok(next.sanitized())
}

fn merge_patch(target: &mut Value, patch: &Value) {
    match (target, patch) {
        (Value::Object(t), Value::Object(p)) => {
            for (k, v) in p {
                if v.is_null() {
                    t.remove(k);
                } else {
                    merge_patch(t.entry(k.clone()).or_insert(Value::Null), v);
                }
            }
        }
        (t, p) => *t = p.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::schema::{Language, ThemeId};
    use serde_json::json;

    #[test]
    fn missing_file_is_first_run() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path().join("settings.json"));
        let out = store.load().unwrap();
        assert!(out.first_run);
        assert_eq!(out.settings, Settings::default());
    }

    #[test]
    fn save_then_load_roundtrips() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path().join("nested/settings.json"));
        let mut s = Settings::default();
        s.appearance.theme = ThemeId::PureOled;
        store.save(&s).unwrap();
        assert!(!dir.path().join("nested/settings.json.tmp").exists());
        let out = store.load().unwrap();
        assert_eq!(out.settings, s);
        assert!(!out.migrated && !out.first_run);
    }

    #[test]
    fn broken_file_is_backed_up() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, "{ bozuk").unwrap();
        let out = SettingsStore::new(&path).load().unwrap();
        let backup = out.recovered_backup.expect("backup");
        assert!(backup.exists());
        assert!(!path.exists());
        assert_eq!(out.settings, Settings::default());
    }

    #[test]
    fn too_new_file_is_backed_up_not_lost() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, r#"{"schemaVersion": 42}"#).unwrap();
        let out = SettingsStore::new(&path).load().unwrap();
        assert!(out.recovered_backup.is_some());
    }

    #[test]
    fn old_file_reports_migration() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(
            &path,
            r#"{"schemaVersion": 1, "general": {"language": "en"}}"#,
        )
        .unwrap();
        let out = SettingsStore::new(&path).load().unwrap();
        assert!(out.migrated);
        assert_eq!(out.settings.general.language, Language::En);
        assert_eq!(out.settings.shelf.dwell_ms, 180);
    }

    #[test]
    fn patch_merges_nested_and_sanitizes() {
        let s = Settings::default();
        let next = apply_patch(
            &s,
            &json!({ "appearance": { "theme": "frosted_glass" }, "shelf": { "dwellMs": 5 } }),
        )
        .unwrap();
        assert_eq!(next.appearance.theme, ThemeId::FrostedGlass);
        assert_eq!(next.shelf.dwell_ms, 120);
        assert_eq!(next.general, s.general);
    }

    #[test]
    fn patch_with_wrong_type_is_rejected() {
        let err = apply_patch(
            &Settings::default(),
            &json!({ "appearance": { "theme": 7 } }),
        );
        assert!(matches!(err, Err(CoreError::InvalidPatch(_))));
        assert!(apply_patch(&Settings::default(), &json!("x")).is_err());
    }

    #[test]
    fn null_in_patch_clears_optional() {
        let mut s = Settings::default();
        s.ai.claude_dir_override = Some("D:/claude".into());
        let next = apply_patch(&s, &json!({ "ai": { "claudeDirOverride": null } })).unwrap();
        assert_eq!(next.ai.claude_dir_override, None);
    }
}
