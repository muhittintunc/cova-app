//! Ayar şeması göçleri.
//!
//! Göçler `serde_json::Value` üzerinde çalışır; böylece eski bir sürümün tipini kodda
//! tutmak gerekmez. Her göç `from` sürümünden `from + 1` sürümüne geçirir.

use serde_json::{Map, Value, json};

use super::schema::{SCHEMA_VERSION, ShortcutSettings};
use crate::CoreError;

type Migration = fn(&mut Map<String, Value>);

/// Göç sırasında başlangıç sürümünü taşıyan geçici alan; dosyaya yazılmaz.
const FROM_KEY: &str = "__migratedFrom";

/// `MIGRATIONS[i]`, sürüm `i + 1`'den `i + 2`'ye geçirir.
const MIGRATIONS: &[Migration] = &[
    v1_to_v2, v2_to_v3, v3_to_v4, v4_to_v5, v5_to_v6, v6_to_v7, v7_to_v8, v8_to_v9, v9_to_v10,
];

/// v1 → v2 (15 Aralık 2026 onayı):
/// - `shelf.dwellMs` eklendi (180 ms sürükleme bekleme eşiği),
/// - `ai.claudeDirOverride` eklendi (özel `.claude` dizini; varsayılan yok),
/// - `developer.mockMode` kaldırıldı (mock kararı artık platform/ortam değişkeninde).
fn v1_to_v2(root: &mut Map<String, Value>) {
    let shelf = root
        .entry("shelf")
        .or_insert_with(|| Value::Object(Map::new()));
    if let Value::Object(shelf) = shelf {
        shelf.entry("dwellMs").or_insert(json!(180));
    }
    if let Some(Value::Object(dev)) = root.get_mut("developer") {
        dev.remove("mockMode");
    }
}

/// v2 → v3 (Faz 2):
/// - `system.hudMode` eklendi (Karar K4-b: yalnızca Cova üzerinden yapılan değişimde),
/// - `fullscreen` bölümü eklendi (kenarlıksız tam ekran davranışı + kara liste).
fn v2_to_v3(root: &mut Map<String, Value>) {
    let system = root
        .entry("system")
        .or_insert_with(|| Value::Object(Map::new()));
    if let Value::Object(system) = system {
        system.entry("hudMode").or_insert(json!("cova_only"));
    }
    let fullscreen = root
        .entry("fullscreen")
        .or_insert_with(|| Value::Object(Map::new()));
    if let Value::Object(fs) = fullscreen {
        fs.entry("borderlessMode").or_insert(json!("hide"));
        fs.entry("blacklist").or_insert(json!([]));
    }
}

/// v3 → v4 (Faz 3): `bridge` bölümü eklendi; köprü varsayılan olarak kapalı.
fn v3_to_v4(root: &mut Map<String, Value>) {
    let bridge = root
        .entry("bridge")
        .or_insert_with(|| Value::Object(Map::new()));
    if let Value::Object(b) = bridge {
        b.entry("enabled").or_insert(json!(false));
        b.entry("extensionId").or_insert(Value::Null);
    }
}

/// v5 → v6 (Faz 5): `onboarding`, `updates` ve `license.keyHint` eklendi. Eski bir ayar
/// dosyası olan kullanıcı uygulamayı zaten kurmuştur; sihirbaz ona gösterilmez.
/// Yeni kurulumda dosya olmadığı için varsayılan (`completed = false`) geçerlidir.
fn v5_to_v6(root: &mut Map<String, Value>) {
    let onboarding = root
        .entry("onboarding")
        .or_insert_with(|| Value::Object(Map::new()));
    if let Value::Object(o) = onboarding {
        o.entry("completed").or_insert(json!(true));
    }
    let updates = root
        .entry("updates")
        .or_insert_with(|| Value::Object(Map::new()));
    if let Value::Object(u) = updates {
        u.entry("autoCheck").or_insert(json!(true));
    }
    if let Some(Value::Object(lic)) = root.get_mut("license") {
        lic.entry("keyHint").or_insert(Value::Null);
    }
}

/// v6 → v7 (16 Aralık 2026 tasarım güncellemesi): `general.dockEdge` ve
/// `general.horizontalOffset` eklendi. Yeni tasarımın kendisi alt kenar olduğu için
/// var olan kurulumlar da alt kenara, ortaya taşınır; eski üst yerleşim Ayarlar >
/// Genel'den tek seçimle geri alınabilir. `topMarginPx` korunur (üst kenarda geçerli).
fn v6_to_v7(root: &mut Map<String, Value>) {
    let general = root
        .entry("general")
        .or_insert_with(|| Value::Object(Map::new()));
    if let Value::Object(g) = general {
        g.entry("dockEdge").or_insert(json!("bottom"));
        g.entry("horizontalOffset").or_insert(json!(0.5));
    }
}

/// v7 → v8 (16 Aralık 2026, "kenardan bakan yaratık" ve Odak Stüdyosu):
/// - `focus.taskLabel` ve `focus.quietDuringFocus` eklendi,
/// - `license.autoLocked` eklendi.
///
/// Tutarsızlık düzeltmesi: Free sürüm ilk açılışta pano ve rafı yetki yüzünden
/// kapatıp diske `false` yazıyordu; Pro açılınca da kapalı kalıyorlardı. Free
/// kullanıcı bu ikisini kendisi hiç açamadığı için, Pro izi taşımayan bir dosyada
/// kapalı duran pano/raf "otomatik kilitlenmiş" sayılır ve Pro açılınca geri gelir.
/// `dockEdge` hiç yazılmamışsa alt kenar olur (v7 göçünü atlayan elle yazılmış
/// dosyalar için).
fn v7_to_v8(root: &mut Map<String, Value>) {
    if let Some(Value::Object(g)) = root.get_mut("general") {
        g.entry("dockEdge").or_insert(json!("bottom"));
    }
    let focus = root
        .entry("focus")
        .or_insert_with(|| Value::Object(Map::new()));
    if let Value::Object(f) = focus {
        f.entry("taskLabel").or_insert(json!(""));
        f.entry("quietDuringFocus").or_insert(json!(false));
    }

    let license = root.get("license").and_then(Value::as_object);
    let had_pro = license.is_some_and(|l| {
        l.get("devUnlock").and_then(Value::as_bool) == Some(true)
            || l.get("keyHint").is_some_and(|h| !h.is_null())
    });
    let mut auto_locked: Vec<Value> = Vec::new();
    // Lisans kilidi v6'da (Faz 5) geldi; daha eski bir dosyada kapalı olan pano
    // ya da raf kullanıcının kendi seçimidir.
    let before_license = root
        .get(FROM_KEY)
        .and_then(Value::as_u64)
        .is_some_and(|v| v < 6);
    if !had_pro && !before_license {
        let clipboard_off = root
            .get("clipboard")
            .and_then(|c| c.get("enabled"))
            .and_then(Value::as_bool)
            == Some(false);
        let module_off = |id: &str| {
            root.get("modules")
                .and_then(Value::as_array)
                .is_some_and(|ms| {
                    ms.iter().any(|m| {
                        m.get("id").and_then(Value::as_str) == Some(id)
                            && m.get("enabled").and_then(Value::as_bool) == Some(false)
                    })
                })
        };
        if module_off("shelf") {
            auto_locked.push(json!("drop_shelf"));
        }
        if clipboard_off || module_off("clipboard") {
            auto_locked.push(json!("clipboard_history"));
        }
    }
    let license = root
        .entry("license")
        .or_insert_with(|| Value::Object(Map::new()));
    if let Value::Object(l) = license {
        l.entry("autoLocked").or_insert(Value::Array(auto_locked));
    }
}

/// v8 → v9 (Aşama 2):
/// - `ai.plan`: elle bütçe girilmişse `custom` (değer korunur), yoksa `pro`,
/// - `ai.desktopNotifications`: açık,
/// - `license.trialStartedAt`: boş (deneme ilk açılışta başlar),
/// - Free artık raf ve panoyu sınırlı kullanabildiği için `autoLocked` içindeki
///   raf ve pano yeniden açılır.
fn v8_to_v9(root: &mut Map<String, Value>) {
    let ai = root
        .entry("ai")
        .or_insert_with(|| Value::Object(Map::new()));
    if let Value::Object(ai) = ai {
        let has_budget = ai
            .get("sessionTokenBudget")
            .and_then(Value::as_u64)
            .is_some_and(|b| b > 0);
        ai.entry("plan")
            .or_insert(json!(if has_budget { "custom" } else { "pro" }));
        ai.entry("desktopNotifications").or_insert(json!(true));
    }
    let mut restore: Vec<String> = Vec::new();
    let license = root
        .entry("license")
        .or_insert_with(|| Value::Object(Map::new()));
    if let Value::Object(l) = license {
        l.entry("trialStartedAt").or_insert(Value::Null);
        if let Some(Value::Array(locked)) = l.get_mut("autoLocked") {
            locked.retain(|f| {
                let s = f.as_str().unwrap_or_default();
                if s == "drop_shelf" || s == "clipboard_history" {
                    restore.push(s.to_owned());
                    false
                } else {
                    true
                }
            });
        }
    }
    for f in &restore {
        let module = if f == "drop_shelf" {
            "shelf"
        } else {
            "clipboard"
        };
        if let Some(Value::Array(ms)) = root.get_mut("modules") {
            for m in ms {
                if m.get("id").and_then(Value::as_str) == Some(module)
                    && let Value::Object(m) = m
                {
                    m.insert("enabled".into(), json!(true));
                }
            }
        }
        if f == "clipboard_history"
            && let Some(Value::Object(c)) = root.get_mut("clipboard")
        {
            c.insert("enabled".into(), json!(true));
        }
    }
}

/// v4 → v5 (Faz 4): `focus`, `clipboard` ve `scratchpad` bölümleri eklendi.
/// Pano varsayılan olarak açık, şifre yöneticileri kara listede; Hızlı Not
/// kısayolu `Alt+Shift+N`.
fn v4_to_v5(root: &mut Map<String, Value>) {
    let defaults = super::schema::Settings::default();
    for (key, value) in [
        ("focus", serde_json::to_value(&defaults.focus)),
        ("clipboard", serde_json::to_value(&defaults.clipboard)),
        ("scratchpad", serde_json::to_value(&defaults.scratchpad)),
    ] {
        let Ok(Value::Object(fresh)) = value else {
            continue;
        };
        let section = root.entry(key).or_insert_with(|| Value::Object(Map::new()));
        if let Value::Object(existing) = section {
            for (k, v) in fresh {
                existing.entry(k).or_insert(v);
            }
        }
    }
}

/// v9 → v10 (Adım 2/3): `shortcuts` bölümü eklendi (ada, pano, odak, medya).
/// Hızlı Not'un kısayolu yerinde kalır; yeni varsayılan onunla çakışırsa
/// `sanitized()` yeni olanı kapatır, kullanıcının seçimi korunur.
fn v9_to_v10(root: &mut Map<String, Value>) {
    let fresh = serde_json::to_value(ShortcutSettings::default())
        .ok()
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    let section = root
        .entry("shortcuts")
        .or_insert_with(|| Value::Object(Map::new()));
    if let Value::Object(existing) = section {
        for (k, v) in fresh {
            existing.entry(k).or_insert(v);
        }
    }
}

fn version_of(root: &Map<String, Value>) -> u32 {
    root.get("schemaVersion")
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        // Sürüm alanı olmayan dosya, ilk yayımlanan şema (v1) kabul edilir.
        .unwrap_or(1)
        .max(1)
}

/// Ham JSON'u güncel sürüme taşır. Döndürülen bool, bir göç yapılıp yapılmadığını söyler.
pub fn migrate(mut value: Value) -> Result<(Value, bool), CoreError> {
    let Value::Object(root) = &mut value else {
        return Err(CoreError::InvalidPatch("ayar kökü bir nesne değil".into()));
    };
    let found = version_of(root);
    if found > SCHEMA_VERSION {
        return Err(CoreError::SettingsTooNew {
            found,
            supported: SCHEMA_VERSION,
        });
    }
    let mut migrated = false;
    root.insert(FROM_KEY.into(), json!(found));
    for v in found..SCHEMA_VERSION {
        let idx = usize::try_from(v - 1).unwrap_or(usize::MAX);
        if let Some(step) = MIGRATIONS.get(idx) {
            step(root);
            migrated = true;
        }
    }
    root.remove(FROM_KEY);
    root.insert("schemaVersion".into(), json!(SCHEMA_VERSION));
    Ok((value, migrated))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{DockEdge, Settings};

    #[test]
    fn every_version_step_has_a_migration() {
        assert_eq!(
            MIGRATIONS.len(),
            usize::try_from(SCHEMA_VERSION - 1).unwrap()
        );
    }

    #[test]
    fn v1_file_is_upgraded() {
        let v1 = json!({
            "schemaVersion": 1,
            "general": { "language": "en" },
            "developer": { "mockMode": true, "mockScenario": "calm" }
        });
        let (v2, migrated) = migrate(v1).unwrap();
        assert!(migrated);
        assert_eq!(v2["schemaVersion"], SCHEMA_VERSION);
        assert_eq!(v2["shelf"]["dwellMs"], 180);
        assert!(v2["developer"].get("mockMode").is_none());
        let s: Settings = serde_json::from_value(v2).unwrap();
        assert_eq!(s.shelf.dwell_ms, 180);
        assert_eq!(s.ai.claude_dir_override, None);
    }

    #[test]
    fn v2_file_gets_hud_mode_and_fullscreen() {
        let v2 = json!({
            "schemaVersion": 2,
            "system": { "batteryWarnPct": 15 },
            "fullscreen": { "blacklist": ["game.exe"] }
        });
        let (v3, migrated) = migrate(v2).unwrap();
        assert!(migrated);
        assert_eq!(v3["system"]["hudMode"], "cova_only");
        assert_eq!(v3["system"]["batteryWarnPct"], 15, "var olan değer korunur");
        assert_eq!(v3["fullscreen"]["borderlessMode"], "hide");
        assert_eq!(v3["fullscreen"]["blacklist"], json!(["game.exe"]));
        let s: Settings = serde_json::from_value(v3).unwrap();
        assert_eq!(s.system.hud_mode, crate::model::HudMode::CovaOnly);
        assert_eq!(s.fullscreen.blacklist, vec!["game.exe".to_string()]);
    }

    #[test]
    fn v3_file_gets_disabled_bridge() {
        let v3 = json!({ "schemaVersion": 3, "ai": { "sessionTokenBudget": 500000 } });
        let (v4, migrated) = migrate(v3).unwrap();
        assert!(migrated);
        assert_eq!(v4["schemaVersion"], SCHEMA_VERSION);
        assert_eq!(v4["bridge"]["enabled"], false);
        assert_eq!(v4["ai"]["sessionTokenBudget"], 500000);
        let s: Settings = serde_json::from_value(v4).unwrap();
        assert!(!s.bridge.enabled);
        assert_eq!(s.bridge.extension_id, None);
    }

    #[test]
    fn v4_file_gets_productivity_defaults() {
        let v4 = json!({
            "schemaVersion": 4,
            "clipboard": { "enabled": false },
            "bridge": { "enabled": true }
        });
        let (v5, migrated) = migrate(v4).unwrap();
        assert!(migrated);
        assert_eq!(v5["schemaVersion"], SCHEMA_VERSION);
        assert_eq!(v5["clipboard"]["enabled"], false, "var olan değer korunur");
        assert_eq!(v5["clipboard"]["blacklist"][0], "1password.exe");
        assert_eq!(v5["scratchpad"]["shortcut"], "Alt+Shift+N");
        assert_eq!(v5["focus"]["preset"], "classic");
        assert_eq!(v5["bridge"]["enabled"], true);
        let s: Settings = serde_json::from_value(v5).unwrap();
        assert!(!s.clipboard.enabled);
        assert!(s.focus.sound);
    }

    #[test]
    fn v5_file_skips_onboarding() {
        let (v6, migrated) = migrate(json!({
            "schemaVersion": 5,
            "license": { "devUnlock": true }
        }))
        .unwrap();
        assert!(migrated);
        assert_eq!(v6["onboarding"]["completed"], true, "var olan kurulum");
        let s: Settings = serde_json::from_value(v6).unwrap();
        assert!(s.license.dev_unlock);
        assert_eq!(s.license.key_hint, None);
        assert!(s.updates.auto_check);
        assert!(!Settings::default().onboarding.completed, "yeni kurulum");
    }

    #[test]
    fn v6_file_docks_to_bottom_center() {
        let (v7, migrated) = migrate(json!({
            "schemaVersion": 6,
            "general": { "topMarginPx": 14, "widthScale": 1.2 }
        }))
        .unwrap();
        assert!(migrated);
        assert_eq!(v7["schemaVersion"], SCHEMA_VERSION);
        let s: Settings = serde_json::from_value(v7).unwrap();
        assert_eq!(s.general.dock_edge, DockEdge::Bottom);
        assert!((s.general.horizontal_offset - 0.5).abs() < f32::EPSILON);
        assert_eq!(s.general.top_margin_px, 14, "var olan değer korunur");
        assert!((s.general.width_scale - 1.2).abs() < f32::EPSILON);
    }

    #[test]
    fn v6_file_keeps_existing_dock_fields() {
        let (v7, _) = migrate(json!({
            "schemaVersion": 6,
            "general": { "dockEdge": "top", "horizontalOffset": 0.1 }
        }))
        .unwrap();
        assert_eq!(v7["general"]["dockEdge"], "top");
        assert_eq!(v7["general"]["horizontalOffset"], 0.1);
    }

    #[test]
    fn v7_free_install_marks_auto_locked_pro_defaults() {
        let (v8, migrated) = migrate(json!({
            "schemaVersion": 7,
            "general": { "horizontalOffset": 0.2 },
            "clipboard": { "enabled": false },
            "modules": [
                { "id": "shelf", "enabled": false, "priority": 3 },
                { "id": "clipboard", "enabled": false, "priority": 5 }
            ],
            "license": { "devUnlock": false, "keyHint": null }
        }))
        .unwrap();
        assert!(migrated);
        assert_eq!(v8["general"]["dockEdge"], "bottom");
        // v8 bunları "autoLocked" olarak işaretler; v9 Free'ye sınırlı raf ve pano
        // verdiği için yeniden açar.
        assert_eq!(v8["license"]["autoLocked"], json!([]));
        assert_eq!(v8["clipboard"]["enabled"], true);
        let s: Settings = serde_json::from_value(v8).unwrap();
        assert_eq!(s.focus.task_label, "");
        assert!(!s.focus.quiet_during_focus);
        assert!((s.general.horizontal_offset - 0.2).abs() < f32::EPSILON);
    }

    #[test]
    fn v7_pro_user_choice_is_respected() {
        let (v8, _) = migrate(json!({
            "schemaVersion": 7,
            "clipboard": { "enabled": false },
            "license": { "devUnlock": true },
            "focus": { "preset": "long" }
        }))
        .unwrap();
        assert_eq!(
            v8["license"]["autoLocked"],
            json!([]),
            "kullanıcı kendisi kapattı"
        );
        assert_eq!(v8["focus"]["preset"], "long");
        assert_eq!(v8["focus"]["quietDuringFocus"], false);
    }

    #[test]
    fn v8_budget_becomes_custom_plan_and_free_locks_are_lifted() {
        let (v9, migrated) = migrate(json!({
            "schemaVersion": 8,
            "ai": { "sessionTokenBudget": 120000, "warnPct": 70.0 },
            "clipboard": { "enabled": false },
            "modules": [
                { "id": "shelf", "enabled": false, "priority": 3 },
                { "id": "clipboard", "enabled": false, "priority": 5 },
                { "id": "media", "enabled": false, "priority": 1 }
            ],
            "license": { "autoLocked": ["drop_shelf", "clipboard_history"] }
        }))
        .unwrap();
        assert!(migrated);
        assert_eq!(v9["ai"]["plan"], "custom");
        assert_eq!(v9["ai"]["sessionTokenBudget"], 120_000);
        assert_eq!(v9["ai"]["desktopNotifications"], true);
        assert_eq!(v9["license"]["autoLocked"], json!([]));
        assert_eq!(v9["license"]["trialStartedAt"], Value::Null);
        assert_eq!(v9["clipboard"]["enabled"], true);
        let s: Settings = serde_json::from_value(v9).unwrap();
        assert_eq!(s.ai.plan, crate::ai::plan::ClaudePlan::Custom);
        assert!((s.ai.warn_pct - 70.0).abs() < f32::EPSILON);
        let enabled = |id| s.modules.iter().find(|m| m.id == id).unwrap().enabled;
        assert!(enabled(crate::model::ModuleId::Shelf));
        assert!(enabled(crate::model::ModuleId::Clipboard));
        assert!(
            !enabled(crate::model::ModuleId::Media),
            "kullanıcının seçimi"
        );
    }

    #[test]
    fn v8_without_budget_gets_pro_plan() {
        let (v9, _) = migrate(json!({
            "schemaVersion": 8,
            "ai": { "sessionTokenBudget": null },
            "license": { "autoLocked": [] }
        }))
        .unwrap();
        assert_eq!(v9["ai"]["plan"], "pro");
        let s: Settings = serde_json::from_value(v9).unwrap();
        assert_eq!(s.ai.plan, crate::ai::plan::ClaudePlan::Pro);
        assert_eq!(s.license.trial_started_at, None);
    }

    #[test]
    fn v9_gets_shortcuts_and_keeps_user_scratchpad_key() {
        let v9 = json!({
            "schemaVersion": 9,
            "scratchpad": { "shortcut": "Alt+Shift+V" },
            "shortcuts": { "focus": "" }
        });
        let (v10, migrated) = migrate(v9).unwrap();
        assert!(migrated);
        assert_eq!(v10["schemaVersion"], 10);
        assert_eq!(v10["shortcuts"]["toggleIsland"], "Alt+Shift+Space");
        assert_eq!(v10["shortcuts"]["focus"], "", "var olan değer ezilmez");
        let s: crate::settings::Settings = serde_json::from_value(v10).unwrap();
        let s = s.sanitized();
        assert_eq!(s.scratchpad.shortcut, "Alt+Shift+V");
        assert_eq!(s.shortcuts.clipboard, "", "çakışan yeni varsayılan kapanır");
        assert_eq!(s.shortcuts.media_play_pause, "Alt+Shift+P");
    }

    #[test]
    fn missing_version_counts_as_v1() {
        let (v, migrated) = migrate(json!({ "shelf": { "dwellMs": 250 } })).unwrap();
        assert!(migrated);
        assert_eq!(v["shelf"]["dwellMs"], 250, "var olan değer ezilmez");
    }

    #[test]
    fn current_version_is_untouched() {
        let (_, migrated) = migrate(json!({ "schemaVersion": SCHEMA_VERSION })).unwrap();
        assert!(!migrated);
    }

    #[test]
    fn newer_version_is_rejected() {
        assert!(matches!(
            migrate(json!({ "schemaVersion": 99 })),
            Err(CoreError::SettingsTooNew { found: 99, .. })
        ));
    }

    #[test]
    fn non_object_is_rejected() {
        assert!(migrate(json!([1, 2])).is_err());
    }
}
