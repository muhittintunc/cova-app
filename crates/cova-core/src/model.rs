//! Rust ile arayüz arasında paylaşılan veri tipleri.
//!
//! Her tip `ts-rs` ile `src/ipc/bindings/` altına TypeScript olarak üretilir
//! (`cargo test -p cova-core` çalıştığında). TS tarafında `any` olmaması için
//! tüm IPC yükleri buradan gelir.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::fullscreen::VisibilityState;

/// Unix epoch milisaniye.
pub type EpochMs = u64;

// ───────────────────────────── Ada ─────────────────────────────

/// Adanın üç ana durumu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum IslandMode {
    Idle,
    Compact,
    Expanded,
}

/// Kullanıcının açıp kapatabildiği modüller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ModuleId {
    Ai,
    Media,
    Shelf,
    System,
    Focus,
    Clipboard,
    Scratchpad,
}

impl ModuleId {
    pub const ALL: [ModuleId; 7] = [
        ModuleId::Ai,
        ModuleId::Media,
        ModuleId::Shelf,
        ModuleId::System,
        ModuleId::Focus,
        ModuleId::Clipboard,
        ModuleId::Scratchpad,
    ];
}

/// Pencere içindeki mantıksal (DPI'dan bağımsız) dikdörtgen.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LogicalRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl LogicalRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn contains(&self, px: f64, py: f64) -> bool {
        px >= self.x && px <= self.x + self.width && py >= self.y && py <= self.y + self.height
    }

    /// Her yönden `by` kadar büyütülmüş dikdörtgen.
    pub fn inflate(&self, by: f64) -> Self {
        Self::new(
            self.x - by,
            self.y - by,
            self.width + 2.0 * by,
            self.height + 2.0 * by,
        )
    }

    pub fn is_finite_and_positive(&self) -> bool {
        [self.x, self.y, self.width, self.height]
            .iter()
            .all(|v| v.is_finite())
            && self.width > 0.0
            && self.height > 0.0
    }
}

// ───────────────────────────── Medya ─────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PlaybackStatus {
    Playing,
    Paused,
    Stopped,
}

/// Albüm kapağından çıkarılan renkler (`#RRGGBB`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Palette {
    pub primary: String,
    pub secondary: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MediaCaps {
    pub can_seek: bool,
    pub can_next: bool,
    pub can_previous: bool,
    pub can_play_pause: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MediaSnapshot {
    pub session_id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    /// Kaynak uygulamanın görünen adı (ör. "Spotify").
    pub source_app: String,
    pub status: PlaybackStatus,
    #[ts(type = "number")]
    pub position_ms: u64,
    #[ts(type = "number")]
    pub duration_ms: u64,
    /// Konumun ölçüldüğü an; arayüz oynatma sırasında aradaki süreyi kendisi ekler.
    #[ts(type = "number")]
    pub position_at_ms: EpochMs,
    pub caps: MediaCaps,
    pub palette: Palette,
    /// Önbellekteki kapak görselinin yerel dosya yolu; arayüz `convertFileSrc` ile
    /// `asset:` adresine çevirir. Yoksa arayüz paletten gradyan çizer.
    pub artwork_url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum MediaCommand {
    Play,
    Pause,
    TogglePlayPause,
    Next,
    Previous,
    SeekTo {
        #[ts(type = "number")]
        position_ms: u64,
    },
}

// ───────────────────────────── AI ─────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DataSource {
    LocalCli,
    AdminApi,
    BrowserBridge,
    Mock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Confidence {
    Exact,
    Estimated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum UsageWindowKind {
    /// 5 saatlik oturum penceresi.
    Session5h,
    /// Haftalık, tüm modeller.
    Weekly,
    /// Haftalık, tek model ya da özellik (ör. "Opus"); adı `AiUsage::label`'da.
    WeeklyModel,
    /// Ay başından bu yana (Admin API maliyet raporu).
    Monthly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AlertLevel {
    None,
    Amber,
    Red,
}

/// Token toplamları. Hepsi tam sayı; kayan nokta yok.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TokenCounts {
    #[ts(type = "number")]
    pub input: u64,
    #[ts(type = "number")]
    pub output: u64,
    #[ts(type = "number")]
    pub cache_creation: u64,
    #[ts(type = "number")]
    pub cache_read: u64,
}

impl TokenCounts {
    /// Bütçeye sayılan token'lar: girdi + çıktı + önbelleğe yazma.
    /// Önbellekten okuma çok ucuz olduğu ve Claude Code'da milyonlara ulaştığı için
    /// bütçe tahmininde sayılmaz (ARCHITECTURE.md §22).
    #[must_use]
    pub fn billable(&self) -> u64 {
        self.input
            .saturating_add(self.output)
            .saturating_add(self.cache_creation)
    }

    #[must_use]
    pub fn total(&self) -> u64 {
        self.billable().saturating_add(self.cache_read)
    }

    pub fn add(&mut self, o: &TokenCounts) {
        self.input = self.input.saturating_add(o.input);
        self.output = self.output.saturating_add(o.output);
        self.cache_creation = self.cache_creation.saturating_add(o.cache_creation);
        self.cache_read = self.cache_read.saturating_add(o.cache_read);
    }
}

/// Bir sağlayıcının bir penceresi için tek bir okuma (ya da birleştirilmiş sonuç).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AiUsage {
    pub provider: String,
    pub window: UsageWindowKind,
    /// `WeeklyModel` için model/özellik adı (ör. "Opus"); diğerlerinde genelde yok.
    pub label: Option<String>,
    /// 0–100; yalnızca bir kaynak gerçekten verdiyse veya bütçeden tahmin edildiyse.
    pub used_pct: Option<f32>,
    pub tokens: Option<TokenCounts>,
    /// Mikro dolar (1 USD = 1 000 000); para için kayan nokta kullanılmaz.
    #[ts(type = "number | null")]
    pub cost_usd_micros: Option<u64>,
    #[ts(type = "number | null")]
    pub resets_at_ms: Option<EpochMs>,
    pub source: DataSource,
    pub confidence: Confidence,
    #[ts(type = "number")]
    pub observed_at_ms: EpochMs,
    /// Okuma 15 dakikadan eski (birleştirici doldurur; arayüz soluk gösterir).
    pub stale: bool,
}

impl AiUsage {
    /// Yalnızca zorunlu alanlarla bir okuma.
    #[must_use]
    pub fn new(
        provider: &str,
        window: UsageWindowKind,
        source: DataSource,
        confidence: Confidence,
        observed_at_ms: EpochMs,
    ) -> Self {
        Self {
            provider: provider.to_owned(),
            window,
            label: None,
            used_pct: None,
            tokens: None,
            cost_usd_micros: None,
            resets_at_ms: None,
            source,
            confidence,
            observed_at_ms,
            stale: false,
        }
    }
}

/// Yerel Claude Code (CLI) oturumunun özeti (`~/.claude/projects/` altındaki JSONL günlükleri).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CliSession {
    /// Etkin 5 saatlik bloğun başlangıcı (ilk mesajın saati, saat başına yuvarlanmış).
    #[ts(type = "number")]
    pub block_started_at_ms: EpochMs,
    /// Bloğun biteceği an (= tahmini yenilenme, `resets_at`).
    #[ts(type = "number")]
    pub resets_at_ms: EpochMs,
    #[ts(type = "number")]
    pub last_activity_ms: EpochMs,
    pub tokens: TokenCounts,
    pub messages: u32,
    /// En son kullanılan model (ör. "claude-demo-model").
    pub model: Option<String>,
}

/// AI verisinin nereden okunduğu ve durumu (Ayarlar > AI'da gösterilir).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AiSourceStatus {
    pub source: DataSource,
    pub enabled: bool,
    /// Son başarılı okuma.
    #[ts(type = "number | null")]
    pub last_ok_ms: Option<EpochMs>,
    /// Son hata, kullanıcıya gösterilebilir metin (anahtar veya yol içermez).
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AiState {
    /// Claude Desktop, CLI veya tarayıcı sekmesi şu an etkin mi.
    pub active: bool,
    pub usages: Vec<AiUsage>,
    pub alert: AlertLevel,
    /// Yerel CLI'nin etkin bloğu (yoksa `None`).
    pub cli: Option<CliSession>,
    /// Köprünün okuduğu plan adı (ör. "Max").
    pub plan: Option<String>,
    pub sources: Vec<AiSourceStatus>,
    /// Ayarlar > AI'daki plandan gelen 5 saatlik bütçe (Aşama 2); `None` = bütçe yok.
    pub budget: Option<crate::ai::plan::Budget>,
    /// Claude Code oturumunun durumu (yalnızca son 30 dakikada yazılmış oturum).
    pub cli_status: Option<CliStatus>,
}

/// Claude Code oturumunun son olaydan çıkarılan evresi (sezgisel, §27).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SessionPhase {
    /// Model yanıt üretiyor ya da bir araç çalışıyor.
    Working,
    /// Model bir araç çağırdı ve bir süredir sonuç gelmedi: büyük olasılıkla
    /// kullanıcı onayı bekleniyor.
    AwaitingApproval,
    /// Model sırasını bitirdi.
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CliStatus {
    pub phase: SessionPhase,
    /// Oturumun proje klasörünün adı (yolun son parçası).
    pub project: Option<String>,
    /// Son olayın zamanı.
    #[ts(type = "number")]
    pub since_ms: EpochMs,
}

/// `ai://alert`: uyarı seviyesi değiştiğinde bir kez gönderilir.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AiAlert {
    pub level: AlertLevel,
    /// Seviyeyi belirleyen pencere ve yüzde.
    pub window: Option<UsageWindowKind>,
    pub used_pct: Option<f32>,
    pub estimated: bool,
    #[ts(type = "number | null")]
    pub resets_at_ms: Option<EpochMs>,
}

// ───────────────────────────── Sistem ─────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct VolumeState {
    /// 0.0–1.0
    pub level: f32,
    pub muted: bool,
}

/// Bir monitörün parlaklığı (`system://brightness`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BrightnessState {
    /// Monitörün cihaz adı (Windows'ta `\\.\DISPLAY1`).
    pub monitor: String,
    /// 0.0–1.0
    pub level: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum HudKind {
    Volume,
    Brightness,
}

/// 1,5 saniyelik ses/parlaklık katmanı (`system://hud`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HudEvent {
    pub kind: HudKind,
    /// 0.0–1.0
    pub level: f32,
    pub muted: bool,
}

/// HUD ne zaman gösterilir (Karar K4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum HudMode {
    /// Yalnızca Cova üzerinden yapılan değişikliklerde (varsayılan, K4-b).
    #[default]
    CovaOnly,
    /// Her değişimde (Windows'un kendi göstergesiyle birlikte görünür).
    Always,
    Off,
}

impl HudMode {
    pub const ALL: [HudMode; 3] = [HudMode::CovaOnly, HudMode::Always, HudMode::Off];

    /// i18n anahtarı (`hud.<key>`).
    pub const fn key(self) -> &'static str {
        match self {
            HudMode::CovaOnly => "cova_only",
            HudMode::Always => "always",
            HudMode::Off => "off",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MicState {
    pub muted: bool,
    pub device_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PrivacyState {
    pub mic_in_use: Vec<String>,
    pub camera_in_use: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PowerState {
    pub has_battery: bool,
    pub percent: Option<u8>,
    pub charging: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TelemetrySample {
    pub cpu_pct: f32,
    #[ts(type = "number")]
    pub ram_used_mb: u64,
    #[ts(type = "number")]
    pub ram_total_mb: u64,
    #[ts(type = "number")]
    pub net_rx_bps: u64,
    #[ts(type = "number")]
    pub net_tx_bps: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum BluetoothEvent {
    Connected { name: String, battery: Option<u8> },
    Disconnected { name: String },
}

// ───────────────────────────── Aktiviteler ─────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Urgency {
    Ambient,
    Normal,
    Elevated,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ActivityKind {
    MediaPlaying,
    AiUsage,
    AiActive,
    CpuHigh,
}

/// Compact modda bir yuvaya aday olan kalıcı aktivite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Activity {
    pub module: ModuleId,
    pub kind: ActivityKind,
    pub urgency: Urgency,
}

/// Kapsülü birkaç saniyeliğine tamamen kaplayan geçici bildirim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum NotificationKind {
    BluetoothConnected {
        name: String,
        battery: Option<u8>,
    },
    BluetoothDisconnected {
        name: String,
    },
    BatteryLow {
        percent: u8,
    },
    /// Pomodoro aşaması bitti (Faz 4, §8.C).
    FocusFinished {
        phase: crate::focus::FocusPhase,
        next: crate::focus::FocusPhase,
    },
    /// Aşama 2: Claude kullanımı %80 ya da %95 eşiğini geçti.
    AiLimit {
        level: AlertLevel,
        /// Yuvarlanmış yüzde.
        #[serde(rename = "usedPct")]
        used_pct: u8,
        estimated: bool,
    },
    /// Aşama 2: 5 saatlik pencere yenilendi.
    AiReset,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Notification {
    #[ts(type = "number")]
    pub id: u64,
    pub kind: NotificationKind,
    #[ts(type = "number")]
    pub expires_at_ms: EpochMs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PrivacyDot {
    pub mic: bool,
    pub camera: bool,
}

/// Aktivite hakeminin çıktısı: Compact modda ne görünecek.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CompactLayout {
    pub leading: Option<Activity>,
    pub trailing: Option<Activity>,
    pub privacy: PrivacyDot,
    pub notification: Option<Notification>,
}

impl CompactLayout {
    /// Gösterilecek herhangi bir şey var mı (Idle'dan çıkma koşulu).
    pub fn has_content(&self) -> bool {
        self.leading.is_some()
            || self.trailing.is_some()
            || self.privacy.mic
            || self.privacy.camera
            || self.notification.is_some()
    }
}

/// Gözlerin bakış yönü: imleç adanın yakınındayken göz bebekleri ona döner.
/// Her eksen `-GAZE_STEPS..=GAZE_STEPS` aralığında kaba adımlarla bildirilir; böylece
/// imleç her kıpırdadığında değil, yalnızca yön değişince olay gider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Gaze {
    /// Negatif sol, pozitif sağ.
    pub x: i8,
    /// Negatif yukarı, pozitif aşağı.
    pub y: i8,
}

/// Bakış yönünün her eksendeki en büyük adımı.
pub const GAZE_STEPS: i8 = 2;

/// İmleç döngüsünün arayüze bildirdiği durum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PointerState {
    pub inside: bool,
    pub drag_hover: bool,
    /// İmleç yakındaysa gözlerin bakacağı yön; uzaktaysa `None` (gözler ortaya döner).
    pub gaze: Option<Gaze>,
}

/// Mock senaryoları (geliştirici modu).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum MockScenario {
    Calm,
    #[default]
    Busy,
    Meeting,
    LimitWarning,
    ScreenshotDemo,
}

impl MockScenario {
    pub const ALL: [MockScenario; 5] = [
        MockScenario::Calm,
        MockScenario::Busy,
        MockScenario::Meeting,
        MockScenario::LimitWarning,
        MockScenario::ScreenshotDemo,
    ];
}

/// Arayüzün açılışta tek seferde aldığı tam durum (`island_get_snapshot`).
/// Sonraki değişiklikler tek tek olay olarak gelir.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct IslandSnapshot {
    pub layout: CompactLayout,
    pub media: Option<MediaSnapshot>,
    pub ai: Option<AiState>,
    pub telemetry: Option<TelemetrySample>,
    pub volume: Option<VolumeState>,
    pub outputs: Vec<AudioDevice>,
    pub mic: Option<MicState>,
    pub privacy: PrivacyState,
    pub power: Option<PowerState>,
    pub brightness: Option<BrightnessState>,
    /// Tam ekran politikasının o anki kararı.
    pub visibility: VisibilityState,
    /// Gösterilen verinin demo (mock) olduğunu arayüze söyler.
    pub demo_data: bool,
    pub scenario: MockScenario,
}

/// Uygulama bilgisi (`app_info` komutu).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppInfo {
    pub version: String,
    /// Medya, ses ve AI verisi demo motorundan geliyor.
    pub demo_data: bool,
    /// CPU/RAM/ağ gerçek sistemden okunuyor.
    pub native_telemetry: bool,
    /// Ses çıkış cihazı Cova'dan değiştirilebilir mi (IPolicyConfig, `Support::Partial`).
    /// `false` ise arayüz cihazları yalnızca gösterir.
    pub output_switching: bool,
    /// Ayarlar > Lisans'taki tek tık kilit açma bu derlemede görünür mü.
    pub dev_unlock_available: bool,
    pub os: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_contains_and_inflate() {
        let r = LogicalRect::new(10.0, 10.0, 100.0, 20.0);
        assert!(r.contains(10.0, 10.0));
        assert!(r.contains(110.0, 30.0));
        assert!(!r.contains(9.9, 15.0));
        let big = r.inflate(5.0);
        assert!(big.contains(5.0, 5.0));
        assert!(!big.contains(4.9, 5.0));
    }

    #[test]
    fn rect_validation_rejects_nan_and_empty() {
        assert!(!LogicalRect::new(f64::NAN, 0.0, 1.0, 1.0).is_finite_and_positive());
        assert!(!LogicalRect::new(0.0, 0.0, 0.0, 1.0).is_finite_and_positive());
        assert!(LogicalRect::new(0.0, 0.0, 1.0, 1.0).is_finite_and_positive());
    }

    #[test]
    fn media_command_wire_format_is_tagged() {
        let json =
            serde_json::to_string(&MediaCommand::SeekTo { position_ms: 42 }).expect("serialize");
        assert_eq!(json, r#"{"type":"seek_to","position_ms":42}"#);
    }
}
