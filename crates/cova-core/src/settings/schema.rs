//! Ayar şeması (ARCHITECTURE.md §12.1).
//!
//! Her alan `#[serde(default)]` ile okunur: eski veya eksik dosyalar varsayılanlarla
//! tamamlanır, bilinmeyen alanlar yok sayılır.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ai::plan::ClaudePlan;
use crate::focus::{FocusPreset, MAX_MINUTES, MIN_MINUTES};
use crate::focus_log::clean_label;
use crate::fullscreen::{BorderlessMode, normalize_exe};
use crate::island::{DEFAULT_SHELF_DWELL_MS, MAX_SHELF_DWELL_MS, MIN_SHELF_DWELL_MS};
use crate::license::Feature;
use crate::model::{HudMode, MockScenario, ModuleId};
use crate::shortcut::{
    DEFAULT_CLIPBOARD_SHORTCUT, DEFAULT_FOCUS_SHORTCUT, DEFAULT_MEDIA_SHORTCUT,
    DEFAULT_SCRATCHPAD_SHORTCUT, DEFAULT_TOGGLE_ISLAND_SHORTCUT, ShortcutAction,
    disable_duplicates, sanitize_shortcut,
};

/// Güncel şema sürümü. Değiştirirken `migrate.rs` içine bir göç ekleyin.
pub const SCHEMA_VERSION: u32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Language {
    #[default]
    Tr,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ThemeId {
    #[default]
    ObsidianDark,
    FrostedGlass,
    PureOled,
    DynamicAlbumTint,
}

impl ThemeId {
    pub const ALL: [ThemeId; 4] = [
        ThemeId::ObsidianDark,
        ThemeId::FrostedGlass,
        ThemeId::PureOled,
        ThemeId::DynamicAlbumTint,
    ];

    /// i18n anahtarı (`theme.<key>`).
    pub const fn key(self) -> &'static str {
        match self {
            ThemeId::ObsidianDark => "obsidian_dark",
            ThemeId::FrostedGlass => "frosted_glass",
            ThemeId::PureOled => "pure_oled",
            ThemeId::DynamicAlbumTint => "dynamic_album_tint",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum MonitorPref {
    #[default]
    Primary,
    UnderCursor,
    Specific {
        name: String,
    },
}

/// Adanın yaslandığı ekran kenarı (şema v7). Varsayılan alt kenar: ada görev
/// çubuğunun hemen üstünde, çalışma alanının alt sınırına oturur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DockEdge {
    #[default]
    Bottom,
    Top,
}

/// Yatay konumun varsayılanı: kenarın ortası.
pub const DEFAULT_HORIZONTAL_OFFSET: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ModuleConfig {
    pub id: ModuleId,
    pub enabled: bool,
    /// Küçük sayı = yüksek öncelik.
    pub priority: u8,
}

/// Varsayılan modül sırası. Faz 1'de yalnızca AI, Medya ve Sistem arayüzde görünür.
pub fn default_modules() -> Vec<ModuleConfig> {
    ModuleId::ALL
        .iter()
        .enumerate()
        .map(|(i, id)| ModuleConfig {
            id: *id,
            enabled: true,
            priority: u8::try_from(i).unwrap_or(u8::MAX),
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct GeneralSettings {
    pub language: Language,
    pub autostart: bool,
    pub monitor: MonitorPref,
    /// Yalnızca üst kenarda kullanılır; alt kenarda ada çalışma alanına sıfır oturur.
    pub top_margin_px: u16,
    pub width_scale: f32,
    pub auto_hide: bool,
    pub reduced_motion: bool,
    /// Şema v7: yaslanılan kenar.
    pub dock_edge: DockEdge,
    /// Şema v7: kenar boyunca yatay konum; 0 sol, 0,5 orta, 1 sağ.
    pub horizontal_offset: f32,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            language: Language::Tr,
            autostart: false,
            monitor: MonitorPref::Primary,
            top_margin_px: 8,
            width_scale: 1.0,
            auto_hide: false,
            reduced_motion: false,
            dock_edge: DockEdge::Bottom,
            horizontal_offset: DEFAULT_HORIZONTAL_OFFSET,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct AppearanceSettings {
    pub theme: ThemeId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct AiSettings {
    pub warn_pct: f32,
    pub critical_pct: f32,
    /// Şema v9: abonelik planı. Hazır planlar 5 saatlik bütçeyi kendisi verir;
    /// `session_token_budget` yalnızca `Custom` ile kullanılır.
    pub plan: ClaudePlan,
    #[ts(type = "number | null")]
    pub session_token_budget: Option<u64>,
    /// Şema v9: %80/%95 ve yenilenme için Windows masaüstü bildirimi.
    pub desktop_notifications: bool,
    pub admin_api_enabled: bool,
    /// Ayarlar > AI'da seçilen özel `.claude` dizini (şema v2).
    pub claude_dir_override: Option<String>,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            warn_pct: 80.0,
            critical_pct: 95.0,
            plan: ClaudePlan::Pro,
            session_token_budget: None,
            desktop_notifications: true,
            admin_api_enabled: false,
            claude_dir_override: None,
        }
    }
}

/// Tarayıcı köprüsü (şema v4, ARCHITECTURE.md §9). Belirteç burada değil,
/// yalnızca özeti Credential Manager'da durur.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct BridgeSettings {
    /// Kapalıyken hiçbir port açılmaz.
    pub enabled: bool,
    /// Eşleştirilmiş uzantının kimliği; `Origin` denetiminde kullanılır.
    pub extension_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct ShelfSettings {
    /// Sürükleme bekleme eşiği (şema v2).
    pub dwell_ms: u32,
}

impl Default for ShelfSettings {
    fn default() -> Self {
        Self {
            dwell_ms: DEFAULT_SHELF_DWELL_MS,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct SystemSettings {
    pub battery_warn_pct: u8,
    pub cpu_warn_pct: f32,
    /// Ses/parlaklık HUD'u ne zaman görünür (şema v3, Karar K4).
    pub hud_mode: HudMode,
}

impl Default for SystemSettings {
    fn default() -> Self {
        Self {
            battery_warn_pct: 20,
            cpu_warn_pct: 85.0,
            hud_mode: HudMode::CovaOnly,
        }
    }
}

/// Tam ekran ve oyun modu (şema v3, §7.4).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct FullscreenSettings {
    pub borderless_mode: BorderlessMode,
    /// Ön plandayken adanın gizlendiği exe adları (küçük harf, ör. `valorant.exe`).
    pub blacklist: Vec<String>,
}

/// Kara listede tutulabilecek en fazla uygulama.
pub const MAX_BLACKLIST: usize = 64;

/// Odak/Pomodoro (şema v5, Modül E).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct FocusSettings {
    /// Son seçilen ön ayar; ada açılınca bununla başlar.
    pub preset: FocusPreset,
    /// "Özel" ön ayarın odak süresi (dakika).
    pub custom_focus_min: u16,
    /// "Özel" ön ayarın mola süresi (dakika).
    pub custom_break_min: u16,
    /// Süre dolunca kısa bir uyarı sesi çalınsın mı.
    pub sound: bool,
    /// Şema v8: "Bu oturum" görev etiketi (Odak Stüdyosu); geçmişe yazılır.
    pub task_label: String,
    /// Şema v8: odak bloğu sürerken Cova bildirimleri ve sesleri susar ("Rahatsız
    /// Etmeyin"). Windows'un kendi Rahatsız Etmeyin modu belgelenmiş bir API ile
    /// açılamadığı için Odak Stüdyosu onun ayar sayfasına da bağlantı verir.
    pub quiet_during_focus: bool,
}

impl Default for FocusSettings {
    fn default() -> Self {
        Self {
            preset: FocusPreset::Classic,
            custom_focus_min: 30,
            custom_break_min: 5,
            sound: true,
            task_label: String::new(),
            quiet_during_focus: false,
        }
    }
}

/// Akıllı Pano (şema v5, Modül E, Karar K9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct ClipboardSettings {
    /// Kapalıyken pano hiç dinlenmez.
    pub enabled: bool,
    /// Ön plandayken kopyalanan hiçbir şeyin kaydedilmediği exe adları.
    pub blacklist: Vec<String>,
}

/// Pano kara listesinin varsayılanı: yaygın şifre yöneticileri.
pub const DEFAULT_CLIPBOARD_BLACKLIST: [&str; 6] = [
    "1password.exe",
    "keepassxc.exe",
    "keepass.exe",
    "bitwarden.exe",
    "dashlane.exe",
    "enpass.exe",
];

impl Default for ClipboardSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            blacklist: DEFAULT_CLIPBOARD_BLACKLIST
                .iter()
                .map(|s| (*s).to_owned())
                .collect(),
        }
    }
}

/// Hızlı Not (şema v5, Modül E).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct ScratchpadSettings {
    /// Global kısayol, ör. `Alt+Shift+N`. Geçersizse varsayılana döner.
    pub shortcut: String,
}

impl Default for ScratchpadSettings {
    fn default() -> Self {
        Self {
            shortcut: DEFAULT_SCRATCHPAD_SHORTCUT.to_owned(),
        }
    }
}

/// Global kısayollar (şema v10, Adım 2/3). Hızlı Not'un kısayolu geriye dönük
/// uyum için `scratchpad.shortcut` alanında kalır. Boş metin: kısayol kapalı.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct ShortcutSettings {
    pub toggle_island: String,
    pub clipboard: String,
    pub focus: String,
    pub media_play_pause: String,
}

impl Default for ShortcutSettings {
    fn default() -> Self {
        Self {
            toggle_island: DEFAULT_TOGGLE_ISLAND_SHORTCUT.to_owned(),
            clipboard: DEFAULT_CLIPBOARD_SHORTCUT.to_owned(),
            focus: DEFAULT_FOCUS_SHORTCUT.to_owned(),
            media_play_pause: DEFAULT_MEDIA_SHORTCUT.to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct LicenseSettings {
    /// Dev/Owner Unlock (onaylı ek, §12.4): Ayarlar > Lisans'taki tek tık kilit açma.
    pub dev_unlock: bool,
    /// Kasadaki geliştirici anahtarının son 4 karakteri (şema v6). Anahtarın
    /// kendisi yalnızca işletim sistemi kasasında durur.
    pub key_hint: Option<String>,
    /// Şema v8: Free sürümde yetki yüzünden kendiliğinden kapatılan, varsayılanı
    /// açık özellikler (pano, raf). Pro açılınca yalnızca bunlar geri açılır;
    /// kullanıcının kendi kapattıkları kapalı kalır.
    pub auto_locked: Vec<Feature>,
    /// Şema v9: 7 günlük Pro denemesinin başladığı Unix saniyesi. Aynı değer
    /// işletim sistemi kasasında da tutulur; ayar dosyası silinince deneme
    /// yeniden başlamaz.
    #[ts(type = "number | null")]
    pub trial_started_at: Option<u64>,
}

/// Güncelleme denetimi (şema v6, §12.5). Güncelleme kaynağı yapılandırılmamış
/// derlemelerde hiçbir ağ çağrısı yapılmaz.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateSettings {
    /// Haftada bir otomatik denetim (kullanıcı kapatabilir).
    pub auto_check: bool,
    /// Son denetimin Unix saniyesi.
    #[ts(type = "number | null")]
    pub last_check_unix_s: Option<u64>,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            auto_check: true,
            last_check_unix_s: None,
        }
    }
}

/// İlk açılış sihirbazı (şema v6).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct OnboardingSettings {
    pub completed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct DeveloperSettings {
    pub mock_scenario: MockScenario,
}

impl Default for DeveloperSettings {
    fn default() -> Self {
        Self {
            mock_scenario: MockScenario::Busy,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct Settings {
    pub schema_version: u32,
    pub general: GeneralSettings,
    pub appearance: AppearanceSettings,
    pub modules: Vec<ModuleConfig>,
    pub ai: AiSettings,
    pub bridge: BridgeSettings,
    pub shelf: ShelfSettings,
    pub system: SystemSettings,
    pub fullscreen: FullscreenSettings,
    pub focus: FocusSettings,
    pub clipboard: ClipboardSettings,
    pub scratchpad: ScratchpadSettings,
    pub shortcuts: ShortcutSettings,
    pub license: LicenseSettings,
    pub onboarding: OnboardingSettings,
    pub updates: UpdateSettings,
    pub developer: DeveloperSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            general: GeneralSettings::default(),
            appearance: AppearanceSettings::default(),
            modules: default_modules(),
            ai: AiSettings::default(),
            bridge: BridgeSettings::default(),
            shelf: ShelfSettings::default(),
            system: SystemSettings::default(),
            fullscreen: FullscreenSettings::default(),
            focus: FocusSettings::default(),
            clipboard: ClipboardSettings::default(),
            scratchpad: ScratchpadSettings::default(),
            shortcuts: ShortcutSettings::default(),
            license: LicenseSettings::default(),
            onboarding: OnboardingSettings::default(),
            updates: UpdateSettings::default(),
            developer: DeveloperSettings::default(),
        }
    }
}

fn finite_or(v: f32, fallback: f32) -> f32 {
    if v.is_finite() { v } else { fallback }
}

impl Settings {
    /// Bir eylemin kısayol alanı (Hızlı Not'unki `scratchpad` bölümündedir).
    pub fn shortcut_slot(&mut self, action: ShortcutAction) -> &mut String {
        match action {
            ShortcutAction::ToggleIsland => &mut self.shortcuts.toggle_island,
            ShortcutAction::Clipboard => &mut self.shortcuts.clipboard,
            ShortcutAction::Scratchpad => &mut self.scratchpad.shortcut,
            ShortcutAction::Focus => &mut self.shortcuts.focus,
            ShortcutAction::MediaPlayPause => &mut self.shortcuts.media_play_pause,
        }
    }

    /// Bir eylemin kısayolu; boşsa kapalıdır.
    pub fn shortcut_for(&self, action: ShortcutAction) -> &str {
        match action {
            ShortcutAction::ToggleIsland => &self.shortcuts.toggle_island,
            ShortcutAction::Clipboard => &self.shortcuts.clipboard,
            ShortcutAction::Scratchpad => &self.scratchpad.shortcut,
            ShortcutAction::Focus => &self.shortcuts.focus,
            ShortcutAction::MediaPlayPause => &self.shortcuts.media_play_pause,
        }
    }

    /// Açık (boş olmayan) kısayollar, ayarlar ekranı sırasıyla.
    pub fn shortcut_bindings(&self) -> Vec<(ShortcutAction, String)> {
        ShortcutAction::ALL
            .into_iter()
            .map(|a| (a, self.shortcut_for(a).to_owned()))
            .filter(|(_, s)| !s.is_empty())
            .collect()
    }

    /// Değerleri geçerli aralıklara çeker ve modül listesini tamamlar.
    /// Kullanıcı elle bozuk bir dosya yazsa bile uygulama tutarlı kalır.
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        let d = Settings::default();
        self.schema_version = SCHEMA_VERSION;

        let g = &mut self.general;
        g.top_margin_px = g.top_margin_px.min(40);
        g.width_scale = finite_or(g.width_scale, 1.0).clamp(0.8, 1.4);
        g.horizontal_offset =
            finite_or(g.horizontal_offset, DEFAULT_HORIZONTAL_OFFSET).clamp(0.0, 1.0);

        let ai = &mut self.ai;
        ai.warn_pct = finite_or(ai.warn_pct, d.ai.warn_pct).clamp(1.0, 99.0);
        ai.critical_pct = finite_or(ai.critical_pct, d.ai.critical_pct).clamp(ai.warn_pct, 100.0);
        if ai
            .claude_dir_override
            .as_deref()
            .is_some_and(|p| p.trim().is_empty())
        {
            ai.claude_dir_override = None;
        }
        if ai.session_token_budget == Some(0) {
            ai.session_token_budget = None;
        }
        if self
            .bridge
            .extension_id
            .as_deref()
            .is_some_and(|id| id.len() != 32 || !id.bytes().all(|b| (b'a'..=b'p').contains(&b)))
        {
            self.bridge.extension_id = None;
        }

        self.shelf.dwell_ms = self
            .shelf
            .dwell_ms
            .clamp(MIN_SHELF_DWELL_MS, MAX_SHELF_DWELL_MS);
        self.system.battery_warn_pct = self.system.battery_warn_pct.clamp(5, 50);
        self.system.cpu_warn_pct = finite_or(self.system.cpu_warn_pct, 85.0).clamp(50.0, 100.0);

        // Kara liste: biçimi düzelt, boşları ve tekrarları at, sınırla.
        let mut exes: Vec<String> = Vec::new();
        for e in self.fullscreen.blacklist.iter().map(|e| normalize_exe(e)) {
            if !e.is_empty() && !exes.contains(&e) && exes.len() < MAX_BLACKLIST {
                exes.push(e);
            }
        }
        self.fullscreen.blacklist = exes;

        let f = &mut self.focus;
        f.custom_focus_min = f.custom_focus_min.clamp(MIN_MINUTES, MAX_MINUTES);
        f.custom_break_min = f.custom_break_min.clamp(MIN_MINUTES, MAX_MINUTES);
        f.task_label = clean_label(&f.task_label);

        let locked = &mut self.license.auto_locked;
        locked.sort();
        locked.dedup();

        let mut clip: Vec<String> = Vec::new();
        for e in self.clipboard.blacklist.iter().map(|e| normalize_exe(e)) {
            if !e.is_empty() && !clip.contains(&e) && clip.len() < MAX_BLACKLIST {
                clip.push(e);
            }
        }
        self.clipboard.blacklist = clip;

        for action in ShortcutAction::ALL {
            let slot = self.shortcut_slot(action);
            *slot = sanitize_shortcut(slot, action);
        }
        {
            let ShortcutSettings {
                toggle_island,
                clipboard,
                focus,
                media_play_pause,
            } = &mut self.shortcuts;
            // `ShortcutAction::PRIORITY` sırası.
            disable_duplicates(&mut [
                &mut self.scratchpad.shortcut,
                toggle_island,
                clipboard,
                focus,
                media_play_pause,
            ]);
        }

        // Modüller: tekrarları at, eksikleri sona ekle, öncelikleri 0..n yeniden numarala.
        let mut seen = Vec::new();
        self.modules.retain(|m| {
            if seen.contains(&m.id) {
                false
            } else {
                seen.push(m.id);
                true
            }
        });
        self.modules.sort_by_key(|m| m.priority);
        for id in ModuleId::ALL {
            if !seen.contains(&id) {
                self.modules.push(ModuleConfig {
                    id,
                    enabled: true,
                    priority: u8::MAX,
                });
            }
        }
        for (i, m) in self.modules.iter_mut().enumerate() {
            m.priority = u8::try_from(i).unwrap_or(u8::MAX);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Arayüz testleri varsayılan ayarları bu dosyadan okur. Şema değişince
    /// `COVA_UPDATE_FIXTURES=1 cargo test -p cova-core` ile yeniden üretilir.
    #[test]
    fn default_settings_fixture_is_current() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/default-settings.json");
        let expected = serde_json::to_string_pretty(&Settings::default()).unwrap() + "\n";
        if std::env::var("COVA_UPDATE_FIXTURES").is_ok() {
            std::fs::write(&path, &expected).unwrap();
        }
        // Windows'ta git CRLF ile çıkarabilir; satır sonları karşılaştırmaya girmez.
        let actual = std::fs::read_to_string(&path)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        assert_eq!(
            actual, expected,
            "tests/fixtures/default-settings.json güncel değil (COVA_UPDATE_FIXTURES=1)"
        );
    }

    /// Belgelenen varsayılanlar (README, Ayarlar, sihirbaz) kodla aynı kalmalı.
    #[test]
    fn documented_defaults() {
        let s = Settings::default();
        assert_eq!(s.general.dock_edge, DockEdge::Bottom);
        assert!((s.general.horizontal_offset - 0.5).abs() < f32::EPSILON);
        assert!(s.clipboard.enabled);
        assert_eq!(s.scratchpad.shortcut, "Alt+Shift+N");
        assert!(!s.focus.quiet_during_focus);
        assert!(s.license.auto_locked.is_empty());
    }

    #[test]
    fn shortcuts_sanitize_disable_and_resolve_conflicts() {
        let mut s = Settings::default();
        s.scratchpad.shortcut = "shift+alt+v".into();
        s.shortcuts.toggle_island = "Space".into();
        s.shortcuts.focus = String::new();
        s.shortcuts.media_play_pause = "ctrl+alt+p".into();
        let s = s.sanitized();
        // Hızlı Not, panonun varsayılanını aldı; pano kapanır.
        assert_eq!(s.scratchpad.shortcut, "Alt+Shift+V");
        assert_eq!(s.shortcuts.clipboard, "");
        // Geçersiz → varsayılan, boş → kapalı kalır, geçerli → tek yazım.
        assert_eq!(s.shortcuts.toggle_island, "Alt+Shift+Space");
        assert_eq!(s.shortcuts.focus, "");
        assert_eq!(s.shortcuts.media_play_pause, "Ctrl+Alt+P");
        let bound: Vec<ShortcutAction> =
            s.shortcut_bindings().into_iter().map(|(a, _)| a).collect();
        assert_eq!(
            bound,
            vec![
                ShortcutAction::ToggleIsland,
                ShortcutAction::Scratchpad,
                ShortcutAction::MediaPlayPause
            ]
        );
    }

    #[test]
    fn default_shortcuts_are_all_bound() {
        let s = Settings::default();
        assert_eq!(s.shortcut_bindings().len(), ShortcutAction::ALL.len());
        for a in ShortcutAction::ALL {
            assert_eq!(s.shortcut_for(a), a.default_shortcut());
        }
    }

    #[test]
    fn defaults_are_already_sane() {
        assert_eq!(Settings::default().sanitized(), Settings::default());
    }

    #[test]
    fn sanitize_clamps_and_repairs() {
        let mut s = Settings::default();
        s.general.width_scale = f32::NAN;
        s.general.top_margin_px = 500;
        s.general.horizontal_offset = 7.0;
        s.ai.warn_pct = 90.0;
        s.ai.critical_pct = 50.0;
        s.ai.claude_dir_override = Some("   ".into());
        s.shelf.dwell_ms = 10_000;
        s.fullscreen.blacklist = vec![
            r"C:\Games\Valorant.EXE".into(),
            "valorant.exe".into(),
            "  ".into(),
            "obs64".into(),
        ];
        s.modules = vec![
            ModuleConfig {
                id: ModuleId::Media,
                enabled: false,
                priority: 3,
            },
            ModuleConfig {
                id: ModuleId::Media,
                enabled: true,
                priority: 0,
            },
        ];
        s.focus.custom_focus_min = 0;
        s.focus.custom_break_min = 9_999;
        s.clipboard.blacklist = vec![r"C:\Apps\KeePassXC.exe".into(), "keepassxc".into()];
        s.scratchpad.shortcut = "N".into();
        s.focus.task_label = "  Rapor\nyazımı ".into();
        s.license.auto_locked = vec![
            Feature::DropShelf,
            Feature::ClipboardHistory,
            Feature::DropShelf,
        ];
        let s = s.sanitized();
        assert_eq!(s.focus.task_label, "Rapor yazımı");
        assert_eq!(
            s.license.auto_locked,
            vec![Feature::DropShelf, Feature::ClipboardHistory]
        );
        assert_eq!(s.focus.custom_focus_min, MIN_MINUTES);
        assert_eq!(s.focus.custom_break_min, MAX_MINUTES);
        assert_eq!(s.clipboard.blacklist, vec!["keepassxc.exe"]);
        assert_eq!(s.scratchpad.shortcut, DEFAULT_SCRATCHPAD_SHORTCUT);
        assert_eq!(s.general.width_scale, 1.0);
        assert_eq!(s.general.top_margin_px, 40);
        assert_eq!(s.general.horizontal_offset, 1.0);
        assert_eq!(s.ai.critical_pct, 90.0);
        assert_eq!(s.ai.claude_dir_override, None);
        assert_eq!(s.shelf.dwell_ms, MAX_SHELF_DWELL_MS);
        assert_eq!(s.fullscreen.blacklist, vec!["valorant.exe", "obs64.exe"]);
        assert_eq!(s.modules.len(), ModuleId::ALL.len());
        assert_eq!(s.modules[0].id, ModuleId::Media);
        assert!(!s.modules[0].enabled, "ilk kayıt korunur");
        let prios: Vec<u8> = s.modules.iter().map(|m| m.priority).collect();
        assert_eq!(prios, (0..7).collect::<Vec<u8>>());
    }

    #[test]
    fn unknown_fields_are_ignored_and_missing_ones_defaulted() {
        let s: Settings =
            serde_json::from_str(r#"{"schemaVersion":2,"general":{"language":"en"},"future":1}"#)
                .expect("parses");
        assert_eq!(s.general.language, Language::En);
        assert_eq!(s.appearance.theme, ThemeId::ObsidianDark);
    }
}
