//! Platform trait'leri (ARCHITECTURE.md §5.2).
//!
//! Uygulamanın geri kalanı yalnızca bu trait'leri görür. Her trait'in bir Windows
//! uygulaması (`windows/`, `#[cfg(target_os = "windows")]`) ve bir mock uygulaması
//! (`mock.rs`) vardır. Faz 2 itibarıyla medya, ses, mikrofon, gizlilik, ekran, güç,
//! Bluetooth ve ön plan izleme Windows'ta yereldir. Yerel bir servis açılamazsa
//! demo verisi değil, "kullanılamıyor" uygulaması (`unavailable.rs`) devreye girer.
//!
//! Asenkron metotlar `async-trait` ile tanımlanır; `dyn Trait` olarak saklanabilmeleri
//! için bu yaklaşım Faz 1'de sabitlendi.

use async_trait::async_trait;
use tokio::sync::broadcast;

use cova_core::ai::claude_dir::ClaudeDirInfo;
use cova_core::ai::history::UsageHistoryView;
use cova_core::model::{
    AiSourceStatus, AiUsage, AudioDevice, BluetoothEvent, BrightnessState, CliSession, CliStatus,
    MediaCommand, MediaSnapshot, MicState, MockScenario, PowerState, PrivacyState, TelemetrySample,
    VolumeState,
};

use cova_core::clipboard::ClipboardCapture;
use cova_core::shelf::DroppedContent;

use crate::error::PlatformError;
use crate::types::{ForegroundInfo, MonitorInfo, MuteScope, RawWindow, Support};

/// Medya oturumları (Windows'ta SMTC).
#[async_trait]
pub trait MediaSource: Send + Sync {
    /// Etkin oturum değiştiğinde (parça, durum, seek) tam anlık görüntü yayınlar.
    /// Oynatma sırasında konum her an yayınlanmaz; arayüz `position_at_ms` ile tahmin eder.
    fn subscribe(&self) -> broadcast::Receiver<Option<MediaSnapshot>>;
    async fn snapshot(&self) -> Result<Option<MediaSnapshot>, PlatformError>;
    async fn control(&self, cmd: MediaCommand) -> Result<(), PlatformError>;
}

#[derive(Debug, Clone, PartialEq)]
pub enum AudioEvent {
    Volume(VolumeState),
    Devices(Vec<AudioDevice>),
}

/// Ses çıkış cihazları ve ana ses seviyesi (Core Audio).
#[async_trait]
pub trait AudioEndpoints: Send + Sync {
    /// Varsayılan cihazı değiştirme belgelenmemiş IPolicyConfig ile yapılır (K13).
    fn set_default_support(&self) -> Support;
    fn subscribe(&self) -> broadcast::Receiver<AudioEvent>;
    async fn outputs(&self) -> Result<Vec<AudioDevice>, PlatformError>;
    async fn set_default_output(&self, id: &str) -> Result<(), PlatformError>;
    async fn master_volume(&self) -> Result<VolumeState, PlatformError>;
    async fn set_master_volume(&self, level: f32) -> Result<(), PlatformError>;
    async fn set_master_muted(&self, muted: bool) -> Result<(), PlatformError>;
}

/// Mikrofon susturma (IAudioEndpointVolume, eCapture).
#[async_trait]
pub trait MicrophoneControl: Send + Sync {
    fn subscribe(&self) -> broadcast::Receiver<MicState>;
    async fn state(&self) -> Result<MicState, PlatformError>;
    async fn set_muted(&self, muted: bool, scope: MuteScope) -> Result<(), PlatformError>;
}

/// Mikrofon/kamera şu an hangi uygulamalarca kullanılıyor.
pub trait PrivacyMonitor: Send + Sync {
    fn subscribe(&self) -> broadcast::Receiver<PrivacyState>;
    fn current(&self) -> PrivacyState;
}

/// Parlaklık ve monitörler. Faz 2'de arayüze bağlanır.
#[async_trait]
pub trait DisplayControl: Send + Sync {
    fn brightness_support(&self) -> Support;
    /// Parlaklık değişimleri (Cova dışından yapılanlar dahil).
    fn subscribe(&self) -> broadcast::Receiver<BrightnessState>;
    async fn monitors(&self) -> Result<Vec<MonitorInfo>, PlatformError>;
    async fn brightness(&self, monitor: &str) -> Result<Option<f32>, PlatformError>;
    async fn set_brightness(&self, monitor: &str, level: f32) -> Result<(), PlatformError>;
}

pub trait PowerMonitor: Send + Sync {
    fn subscribe(&self) -> broadcast::Receiver<PowerState>;
    fn current(&self) -> PowerState;
}

pub trait BluetoothMonitor: Send + Sync {
    fn subscribe(&self) -> broadcast::Receiver<BluetoothEvent>;
}

/// CPU, RAM, ağ. Çağıran örnekleme hızını belirler.
pub trait SystemTelemetry: Send + Sync {
    fn sample(&self) -> TelemetrySample;
}

/// Ön plan penceresi ve tam ekran algısı. Faz 2'de arayüze bağlanır.
pub trait ForegroundMonitor: Send + Sync {
    fn subscribe(&self) -> broadcast::Receiver<ForegroundInfo>;
}

/// Ada penceresinin yerel davranışları.
pub trait WindowShell: Send + Sync {
    /// Sol fare tuşu şu an basılı mı (sürükleme başlangıcı tespiti için).
    fn primary_button_down(&self) -> bool;
    /// Pencereyi Alt+Tab'dan gizler ve tıklanınca odak çalmamasını sağlar (§7.6).
    fn make_tool_window(&self, window: RawWindow) -> Result<(), PlatformError>;
    /// `WS_EX_NOACTIVATE` aç/kapat (Hızlı Not gibi klavye isteyen alanlar için).
    fn set_no_activate(&self, window: RawWindow, on: bool) -> Result<(), PlatformError>;
    /// Şu anki ön plan penceresi (Hızlı Not kapanınca odağı geri vermek için, §7.6).
    fn foreground_window(&self) -> Option<RawWindow>;
    /// Pencereyi ön plana getirip klavye odağını verir.
    fn activate(&self, window: RawWindow) -> Result<(), PlatformError>;
    /// İmlecin pencereye göre konumu (mantıksal piksel). İmleç döngüsü bunu ~60 Hz
    /// okur; Tauri'nin getter'ları her çağrıda ana iş parçacığına gidip gelip onu
    /// beklediği için Windows'ta doğrudan Win32'den okunur. Desteklenmiyorsa `None`
    /// (çağıran Tauri'ye düşer).
    fn pointer_in_window(&self, _window: RawWindow) -> Option<(f64, f64)> {
        None
    }
    /// Geçiş yapılabilir uygulama pencereleri, en son kullanılan önce (Uygulamalar
    /// sekmesi). Cova'nın kendi pencereleri listede yoktur. Desteklenmiyorsa boş.
    fn app_windows(&self) -> Vec<crate::types::AppWindow> {
        Vec::new()
    }
}

/// Pano izleme, yazma ve yapıştırma (Modül E).
#[async_trait]
pub trait ClipboardService: Send + Sync {
    /// Her pano değişiminde ham okuma. Gizlilik filtresi `cova_core::clipboard::decide`
    /// içindedir; platform yalnızca biçimleri ve ön plan uygulamasını bildirir.
    fn subscribe(&self) -> broadcast::Receiver<ClipboardCapture>;
    /// İzlemeyi başlatır (Windows: `AddClipboardFormatListener`). Tekrar çağrılabilir.
    fn start(&self) -> Result<(), PlatformError>;
    /// Duraklatılmışken pano değişimleri hiç okunmaz (ayarlarda kapalıyken).
    fn set_paused(&self, paused: bool);
    async fn write_text(&self, text: &str) -> Result<(), PlatformError>;
    /// Dosya yollarını `CF_HDROP` olarak yazar.
    async fn write_files(&self, paths: &[String]) -> Result<(), PlatformError>;
    /// Ön plandaki pencereye Ctrl+V gönderir (`SendInput`).
    fn send_paste(&self) -> Result<(), PlatformError>;
}

/// Kullanıcıya bağlı şifreleme (Windows DPAPI, Karar K9). Desteklenmeyen
/// platformlarda `Unsupported` döner ve sabitli pano öğeleri yalnızca bellekte kalır.
pub trait ProtectedData: Send + Sync {
    fn protect(&self, plain: &[u8]) -> Result<Vec<u8>, PlatformError>;
    fn unprotect(&self, cipher: &[u8]) -> Result<Vec<u8>, PlatformError>;
}

/// Rafa bırakma olayları (Karar K14: kendi OLE bırakma hedefimiz).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShelfDropEvent {
    /// Desteklenen bir içerik pencerenin üstüne geldi.
    Enter,
    /// İçerik bırakılmadan ayrıldı.
    Leave,
    Drop(DroppedContent),
}

/// Ada penceresine bırakma hedefi kaydeder.
pub trait ShelfDropTarget: Send + Sync {
    fn subscribe(&self) -> broadcast::Receiver<ShelfDropEvent>;
    /// Pencereye (ve WebView2 alt pencerelerine) bırakma hedefini bağlar. UI iş
    /// parçacığında çağrılmalıdır.
    fn attach(&self, window: RawWindow) -> Result<(), PlatformError>;
}

/// Çalışan süreçler arasında exe adı arama.
pub trait ProcessScanner: Send + Sync {
    fn any_running(&self, exe_names: &[&str]) -> bool;
}

/// İşletim sistemi kasası (Windows Credential Manager).
pub trait SecretStore: Send + Sync {
    fn get(&self, key: &str) -> Result<Option<String>, PlatformError>;
    fn set(&self, key: &str, value: &str) -> Result<(), PlatformError>;
    fn delete(&self, key: &str) -> Result<(), PlatformError>;
}

/// AI sağlayıcısının yayınladığı ham durum. `cova_core::ai::build_state` bunu
/// birleştirip arayüze giden `AiState`'e çevirir.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AiUpdate {
    /// Tüm kaynaklardan gelen okumalar; öncelik ve bayatlık birleştiricide çözülür.
    pub readings: Vec<AiUsage>,
    /// Aktiflik rozeti: masaüstü uygulaması açık, son 2 dakikada yazılmış bir CLI
    /// oturumu ya da odaktaki claude.ai sekmesi.
    pub active: bool,
    /// Yerel CLI günlüklerinden hesaplanan etkin 5 saatlik blok.
    pub cli: Option<CliSession>,
    /// Tarayıcı köprüsünün okuduğu plan adı (ör. "Max").
    pub plan: Option<String>,
    /// Kaynak başına son durum (ayarlar ekranında gösterilir).
    pub sources: Vec<AiSourceStatus>,
    /// Aşama 2: en son Claude Code oturumunun durumu.
    pub cli_status: Option<CliStatus>,
}

/// Ayarlardan sağlayıcıya geçen yapılandırma.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AiProviderConfig {
    /// Ayarlar > AI'da seçilen özel `.claude` klasörü.
    pub claude_dir_override: Option<String>,
    /// Admin API sorgulansın mı (anahtar ayrıca kasada olmalıdır).
    pub admin_api_enabled: bool,
}

/// Sağlayıcının dışından gelen okuma (bugün tarayıcı köprüsü).
#[derive(Debug, Clone, PartialEq)]
pub enum ExternalReading {
    Usages {
        usages: Vec<AiUsage>,
        plan: Option<String>,
    },
    TabState {
        open: bool,
        focused: bool,
    },
    /// Köprü kapandı ya da eşleşme kaldırıldı; köprü okumaları silinir.
    Disconnected,
}

/// Genişletilebilir AI sağlayıcı arayüzü (§8.A).
///
/// Yeni bir sağlayıcı (Gemini, ChatGPT, OpenRouter) eklemek için:
/// 1. `AiUsage::provider` alanına yeni bir kimlik (ör. `"gemini"`) veren bir tür yazın.
/// 2. Kendi kaynaklarını (API, yerel günlük) okuyup `AiUpdate` yayınlayın.
/// 3. `PlatformServices` içinde birden fazla sağlayıcıyı bir araya getiren bir
///    birleşik sağlayıcıya ekleyin; birleştirici okumaları `provider` alanına göre
///    ayrı tutar, arayüz de sağlayıcı başına satır çizer.
///
/// Varsayılan metotlar boştur; yalnızca ihtiyaç duyulanlar uygulanır.
pub trait AiProvider: Send + Sync {
    fn id(&self) -> &'static str;
    fn subscribe(&self) -> broadcast::Receiver<AiUpdate>;
    fn latest(&self) -> AiUpdate;
    /// Kaynakları hemen yeniden okur (Yenile düğmesi).
    fn refresh(&self) {}
    /// Ayarlar değişti.
    fn configure(&self, _config: &AiProviderConfig) {}
    /// Dış kaynaktan okuma ekler.
    fn ingest(&self, _reading: ExternalReading) {}
    /// Kullanılan `.claude` klasörü (ayarlar ekranı için).
    fn claude_dir(&self) -> Option<ClaudeDirInfo> {
        None
    }
    /// Aşama 2: günlüklerden çıkan günlük/haftalık/aylık özet.
    fn usage_history(&self) -> Option<UsageHistoryView> {
        None
    }
}

/// Yalnızca mock platformda bulunan geliştirici kontrolleri.
pub trait DevControls: Send + Sync {
    fn scenario(&self) -> MockScenario;
    fn set_scenario(&self, scenario: MockScenario);
}
