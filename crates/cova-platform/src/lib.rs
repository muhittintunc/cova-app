//! Cova platform katmanı (ARCHITECTURE.md §5).
//!
//! Uygulamanın geri kalanı yalnızca [`PlatformServices`] içindeki trait nesnelerini
//! görür. Hangi uygulamanın seçileceği [`PlatformMode`] ile belirlenir:
//! Linux'ta her zaman mock. Windows'ta Faz 2 itibarıyla medya (SMTC), ses, mikrofon,
//! gizlilik, parlaklık, güç, Bluetooth, ön plan, pencere ve telemetri yereldir; pano,
//! sürükle-bırak, süreç tarama, gizli anahtarlar ve AI sonraki fazlara kadar mock'tur.
//! Açılamayan yerel servisin yerine demo verisi değil, [`unavailable::Unavailable`]
//! konur. `COVA_MOCK=1` Windows'ta da tamamen mock'a geçer.

pub mod ai;
pub mod artwork;
pub mod error;
pub mod focus;
pub mod mock;
mod native_logic;
pub mod polar;
pub mod processes;
pub mod runtime;
pub mod telemetry;
pub mod traits;
pub mod types;
pub mod unavailable;

#[cfg(target_os = "windows")]
pub mod windows;

use std::sync::Arc;

use cova_core::model::MockScenario;

pub use error::PlatformError;
pub use mock::MockPlatform;
pub use traits::*;
pub use types::*;

/// Yerel masaüstü bildirimi gösterir (Windows toast). Diğer platformlarda
/// `Unsupported` döner; çağıran yalnızca günlüğe yazar.
pub fn desktop_notify(title: &str, body: &str) -> Result<(), PlatformError> {
    #[cfg(target_os = "windows")]
    {
        windows::show_toast(title, body)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (title, body);
        Err(PlatformError::Unsupported("masaüstü bildirimi"))
    }
}

/// Platform seçimi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformMode {
    /// Mevcut olan yerel uygulamalar; eksikler mock ile doldurulur.
    Native,
    /// Tamamen mock (geliştirme, testler, ekran görüntüsü).
    Mock,
}

impl PlatformMode {
    /// `COVA_MOCK=1` ortam değişkeni veya Windows dışı bir hedef mock'u seçer.
    pub fn from_env() -> Self {
        let forced = std::env::var("COVA_MOCK").is_ok_and(|v| v == "1" || v == "true");
        if forced || !cfg!(target_os = "windows") {
            Self::Mock
        } else {
            Self::Native
        }
    }
}

/// Uygulamanın kullandığı tüm platform servisleri.
#[derive(Clone)]
pub struct PlatformServices {
    pub mode: PlatformMode,
    pub media: Arc<dyn MediaSource>,
    pub audio: Arc<dyn AudioEndpoints>,
    pub mic: Arc<dyn MicrophoneControl>,
    pub privacy: Arc<dyn PrivacyMonitor>,
    pub display: Arc<dyn DisplayControl>,
    pub power: Arc<dyn PowerMonitor>,
    pub bluetooth: Arc<dyn BluetoothMonitor>,
    pub telemetry: Arc<dyn SystemTelemetry>,
    pub foreground: Arc<dyn ForegroundMonitor>,
    pub window: Arc<dyn WindowShell>,
    pub clipboard: Arc<dyn ClipboardService>,
    pub protected: Arc<dyn ProtectedData>,
    pub shelf_drop: Arc<dyn ShelfDropTarget>,
    pub processes: Arc<dyn ProcessScanner>,
    pub secrets: Arc<dyn SecretStore>,
    pub ai: Arc<dyn AiProvider>,
    /// Gerçek Claude sağlayıcısı (yerel modda). Çağıran `claude.run()` görevini
    /// başlatmalıdır; demo modunda `None`.
    pub claude: Option<ai::ClaudeProvider>,
    /// Demo verisini süren motor. Çağıran `mock.run()` görevini başlatmalıdır.
    pub mock: Arc<MockPlatform>,
    /// Gerçek telemetri mi kullanılıyor (tepside ve ölçüm raporunda gösterilir).
    pub native_telemetry: bool,
}

impl std::fmt::Debug for PlatformServices {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PlatformServices")
            .field("mode", &self.mode)
            .field("native_telemetry", &self.native_telemetry)
            .finish_non_exhaustive()
    }
}

impl PlatformServices {
    /// Servisleri kurar. `seed` mock senaryonun tekrarlanabilirliği içindir.
    pub fn build(mode: PlatformMode, scenario: MockScenario, seed: u64) -> Self {
        let mock = Arc::new(MockPlatform::new(scenario, seed));
        let mut s = Self::all_mock(mode, mock);
        if mode == PlatformMode::Native {
            match telemetry::SysinfoTelemetry::new() {
                Ok(t) => {
                    s.telemetry = Arc::new(t);
                    s.native_telemetry = true;
                }
                Err(e) => tracing::warn!("gerçek telemetri açılamadı, demo veri kullanılıyor: {e}"),
            }
            #[cfg(target_os = "windows")]
            s.wire_windows();
            s.wire_claude();
        }
        s
    }

    /// Gerçek Claude kullanım kaynaklarını bağlar (CLI günlükleri, süreç listesi,
    /// Admin API). Sır kasası `wire_windows` tarafından önceden kurulmuş olmalıdır.
    fn wire_claude(&mut self) {
        match processes::SysinfoProcesses::new() {
            Ok(p) => self.processes = Arc::new(p),
            Err(e) => tracing::warn!("süreç listesi okunamıyor, masaüstü algılama kapalı: {e}"),
        }
        let claude = ai::ClaudeProvider::new(
            self.processes.clone(),
            self.secrets.clone(),
            ai::ClaudeEnv::from_process(),
        );
        self.ai = Arc::new(claude.clone());
        self.claude = Some(claude);
    }

    /// Windows yerel servislerini kurar. Her servis bağımsızdır: biri açılamazsa
    /// yalnızca o servis "kullanılamıyor" olur, diğerleri çalışmaya devam eder.
    #[cfg(target_os = "windows")]
    fn wire_windows(&mut self) {
        use crate::artwork::ArtworkCache;
        use crate::unavailable::Unavailable;

        fn report<T>(name: &str, r: Result<T, PlatformError>) -> Option<T> {
            r.map_err(|e| tracing::warn!("{name} kullanılamıyor: {e}"))
                .ok()
        }

        let none = Arc::new(Unavailable::default());
        self.window = Arc::new(windows::Win32WindowShell);
        self.secrets = Arc::new(windows::CredentialStore);
        self.clipboard = Arc::new(windows::Win32Clipboard::new());
        self.protected = Arc::new(windows::Dpapi);
        self.shelf_drop = Arc::new(windows::OleShelfDrop::new());
        if let Err(e) = windows::ensure_mta() {
            tracing::error!("COM başlatılamadı, yerel servisler kapalı: {e}");
            self.media = none.clone();
            self.audio = none.clone();
            self.mic = none.clone();
            self.privacy = none.clone();
            self.display = none.clone();
            self.power = none.clone();
            self.bluetooth = none.clone();
            self.foreground = none;
            return;
        }

        self.media = match report(
            "SMTC medya",
            windows::SmtcMedia::new(ArtworkCache::new(ArtworkCache::default_dir())),
        ) {
            Some(m) => Arc::new(m),
            None => none.clone(),
        };
        match report("Core Audio", windows::CoreAudio::new()) {
            Some(a) => {
                let a = Arc::new(a);
                self.audio = a.clone();
                self.mic = a;
            }
            None => {
                self.audio = none.clone();
                self.mic = none.clone();
            }
        }
        self.privacy = match report("gizlilik izleyici", windows::RegistryPrivacy::new()) {
            Some(p) => Arc::new(p),
            None => none.clone(),
        };
        self.display = match report("parlaklık", windows::Brightness::new()) {
            Some(d) => Arc::new(d),
            None => none.clone(),
        };
        self.power = match report("güç durumu", windows::SystemPower::new()) {
            Some(p) => Arc::new(p),
            None => none.clone(),
        };
        self.bluetooth = match report("Bluetooth", windows::BluetoothWatcher::new()) {
            Some(b) => Arc::new(b),
            None => none.clone(),
        };
        self.foreground = match report("ön plan izleyici", windows::ForegroundWatcher::new()) {
            Some(f) => Arc::new(f),
            None => none,
        };
    }

    fn all_mock(mode: PlatformMode, mock: Arc<MockPlatform>) -> Self {
        Self {
            mode,
            media: mock.clone(),
            audio: mock.clone(),
            mic: mock.clone(),
            privacy: mock.clone(),
            display: mock.clone(),
            power: mock.clone(),
            bluetooth: mock.clone(),
            telemetry: mock.clone(),
            foreground: mock.clone(),
            window: mock.clone(),
            clipboard: mock.clone(),
            protected: mock.clone(),
            shelf_drop: mock.clone(),
            processes: mock.clone(),
            secrets: mock.clone(),
            ai: mock.clone(),
            claude: None,
            mock,
            native_telemetry: false,
        }
    }

    /// Geliştirici kontrolleri (senaryo değiştirme). Mock motor her modda bulunur.
    pub fn dev(&self) -> &dyn DevControls {
        self.mock.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_mode_wires_everything_to_mock() {
        let s = PlatformServices::build(PlatformMode::Mock, MockScenario::Calm, 1);
        assert!(!s.native_telemetry);
        assert_eq!(s.ai.id(), "claude");
        assert_eq!(s.dev().scenario(), MockScenario::Calm);
        s.dev().set_scenario(MockScenario::Meeting);
        assert_eq!(s.dev().scenario(), MockScenario::Meeting);
    }

    #[test]
    fn native_mode_uses_real_telemetry() {
        let s = PlatformServices::build(PlatformMode::Native, MockScenario::Calm, 1);
        assert!(s.native_telemetry);
        assert!(s.telemetry.sample().ram_total_mb > 0);
        assert!(
            s.claude.is_some(),
            "yerel modda gerçek Claude sağlayıcısı bağlanır"
        );
    }
}
