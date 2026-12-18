//! Mock platform (ARCHITECTURE.md §5.4).
//!
//! Tüm platform trait'lerini tek bir `World` üzerinden uygular. Linux'ta geliştirme ve
//! testlerde, Windows'ta ise Faz 2'ye kadar yerel uygulaması olmayan modüllerde
//! kullanılır. Arayüzdeki her kontrol (oynat/duraklat, ses, mikrofon, senaryo) burada
//! gerçekten çalışır ve durumu değiştirir; boş fonksiyon yoktur.

mod catalog;
mod rng;
mod world;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use parking_lot::Mutex;
use tokio::sync::broadcast;

use cova_core::model::{
    AudioDevice, BluetoothEvent, BrightnessState, MediaCommand, MediaSnapshot, MicState,
    MockScenario, PowerState, PrivacyState, TelemetrySample, VolumeState,
};

use crate::error::PlatformError;
use cova_core::ai::claude_dir::ClaudeDirInfo;
use cova_core::model::{AiSourceStatus, DataSource};

use crate::traits::{
    AiProvider, AiUpdate, AudioEndpoints, AudioEvent, BluetoothMonitor, ClipboardService,
    DevControls, DisplayControl, ExternalReading, ForegroundMonitor, MediaSource,
    MicrophoneControl, PowerMonitor, PrivacyMonitor, ProcessScanner, ProtectedData, SecretStore,
    ShelfDropEvent, ShelfDropTarget, SystemTelemetry, WindowShell,
};
use crate::types::{ForegroundInfo, MonitorInfo, MuteScope, RawWindow, Support};
use cova_core::clipboard::ClipboardCapture;
use cova_core::shelf::DroppedContent;

pub use world::{World, WorldEvent};

/// Mock sağlayıcıya köprüden gelen veriler.
#[derive(Debug, Default)]
struct ExternalAi {
    usages: Vec<cova_core::model::AiUsage>,
    plan: Option<String>,
    tab_open: bool,
    tab_focused: bool,
    last_ok_ms: Option<u64>,
}

/// Mock dünyanın ilerleme aralığı.
pub const TICK: Duration = Duration::from_millis(250);
const CHANNEL: usize = 64;
/// Mock dünyadaki tek monitörün kimliği.
pub const MOCK_MONITOR: &str = "mock-primary";

/// Unix zamanı (ms). Arayüz konum tahmini için aynı saati kullanır.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug)]
struct Channels {
    media: broadcast::Sender<Option<MediaSnapshot>>,
    audio: broadcast::Sender<AudioEvent>,
    mic: broadcast::Sender<MicState>,
    privacy: broadcast::Sender<PrivacyState>,
    power: broadcast::Sender<PowerState>,
    bluetooth: broadcast::Sender<BluetoothEvent>,
    ai: broadcast::Sender<AiUpdate>,
    telemetry: broadcast::Sender<TelemetrySample>,
    clipboard: broadcast::Sender<ClipboardCapture>,
    shelf_drop: broadcast::Sender<ShelfDropEvent>,
    foreground: broadcast::Sender<ForegroundInfo>,
    brightness: broadcast::Sender<BrightnessState>,
}

impl Channels {
    fn new() -> Self {
        Self {
            media: broadcast::channel(CHANNEL).0,
            audio: broadcast::channel(CHANNEL).0,
            mic: broadcast::channel(CHANNEL).0,
            privacy: broadcast::channel(CHANNEL).0,
            power: broadcast::channel(CHANNEL).0,
            bluetooth: broadcast::channel(CHANNEL).0,
            ai: broadcast::channel(CHANNEL).0,
            telemetry: broadcast::channel(CHANNEL).0,
            clipboard: broadcast::channel(CHANNEL).0,
            shelf_drop: broadcast::channel(CHANNEL).0,
            foreground: broadcast::channel(CHANNEL).0,
            brightness: broadcast::channel(CHANNEL).0,
        }
    }
}

/// Mock platform. `Arc` içinde paylaşılır; `run` döngüsü bir tokio görevi olarak çalışır.
#[derive(Debug)]
pub struct MockPlatform {
    world: Mutex<World>,
    last_telemetry: Mutex<TelemetrySample>,
    brightness: Mutex<f32>,
    clipboard: Mutex<ClipboardCapture>,
    clipboard_seeded: std::sync::atomic::AtomicBool,
    clipboard_paused: std::sync::atomic::AtomicBool,
    secrets: Mutex<HashMap<String, String>>,
    /// Tarayıcı köprüsünden gelen okumalar; demo verisinin üstüne eklenir.
    external: Mutex<ExternalAi>,
    ch: Channels,
    seed: u64,
}

impl MockPlatform {
    pub fn new(scenario: MockScenario, seed: u64) -> Self {
        Self::at(scenario, seed, now_ms())
    }

    /// Testler için başlangıç zamanı verilebilen kurucu.
    pub fn at(scenario: MockScenario, seed: u64, now: u64) -> Self {
        let mut world = World::new(scenario, now, seed);
        let mut first = TelemetrySample {
            cpu_pct: 0.0,
            ram_used_mb: 0,
            ram_total_mb: 0,
            net_rx_bps: 0,
            net_tx_bps: 0,
        };
        for e in world.step(now) {
            if let WorldEvent::Telemetry(t) = e {
                first = t;
            }
        }
        Self {
            world: Mutex::new(world),
            last_telemetry: Mutex::new(first),
            brightness: Mutex::new(0.7),
            clipboard: Mutex::new(ClipboardCapture::default()),
            clipboard_seeded: std::sync::atomic::AtomicBool::new(false),
            clipboard_paused: std::sync::atomic::AtomicBool::new(false),
            secrets: Mutex::new(HashMap::new()),
            external: Mutex::new(ExternalAi::default()),
            ch: Channels::new(),
            seed,
        }
    }

    fn dispatch(&self, events: Vec<WorldEvent>) {
        // `send` yalnızca dinleyici yoksa hata verir; bu normaldir ve yok sayılır.
        for e in events {
            match e {
                WorldEvent::Media(m) => {
                    let _ = self.ch.media.send(m);
                }
                WorldEvent::Audio(a) => {
                    let _ = self.ch.audio.send(a);
                }
                WorldEvent::Mic(m) => {
                    let _ = self.ch.mic.send(m);
                }
                WorldEvent::Privacy(p) => {
                    let _ = self.ch.privacy.send(p);
                }
                WorldEvent::Power(p) => {
                    let _ = self.ch.power.send(p);
                }
                WorldEvent::Bluetooth(b) => {
                    let _ = self.ch.bluetooth.send(b);
                }
                WorldEvent::Ai(a) => {
                    let _ = self.ch.ai.send(self.with_external(a));
                }
                WorldEvent::Telemetry(t) => {
                    *self.last_telemetry.lock() = t;
                    let _ = self.ch.telemetry.send(t);
                }
            }
        }
    }

    /// Dünyayı verilen zamana ilerletir ve olayları yayınlar.
    pub fn tick_at(&self, now: u64) {
        let events = self.world.lock().step(now);
        self.dispatch(events);
    }

    /// Ön plan değişimini taklit eder (testlerde tam ekran politikasını sınamak için).
    pub fn simulate_foreground(&self, info: ForegroundInfo) {
        let _ = self.ch.foreground.send(info);
    }

    /// Telemetri akışı (`SystemTelemetry::sample` yalnızca son değeri döndürür).
    pub fn subscribe_telemetry(&self) -> broadcast::Receiver<TelemetrySample> {
        self.ch.telemetry.subscribe()
    }

    /// Senaryoyu belirli bir zamanda değiştirir ve tüm durumu yeniden yayınlar.
    pub fn set_scenario_at(&self, scenario: MockScenario, now: u64) {
        let (events, world_events) = {
            let mut w = self.world.lock();
            *w = World::new(scenario, now, self.seed);
            let snapshot = vec![
                WorldEvent::Media(w.media_snapshot(now)),
                WorldEvent::Audio(AudioEvent::Volume(w.volume())),
                WorldEvent::Audio(AudioEvent::Devices(w.outputs())),
                WorldEvent::Mic(w.mic()),
                WorldEvent::Privacy(w.privacy()),
                WorldEvent::Power(w.power()),
            ];
            (snapshot, w.step(now))
        };
        // Önceki senaryodan kalan bağlı Bluetooth cihazı kapatılır.
        let _ = self.ch.bluetooth.send(BluetoothEvent::Disconnected {
            name: "Kablosuz Kulaklık".into(),
        });
        self.dispatch(events);
        self.dispatch(world_events);
    }

    /// Dünyayı gerçek zamanla sürer. Dönmez; ayrı bir görevde çalıştırılır.
    pub async fn run(self: Arc<Self>) {
        let mut interval = tokio::time::interval(TICK);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            self.tick_at(now_ms());
        }
    }
}

#[async_trait]
impl MediaSource for MockPlatform {
    fn subscribe(&self) -> broadcast::Receiver<Option<MediaSnapshot>> {
        self.ch.media.subscribe()
    }

    async fn snapshot(&self) -> Result<Option<MediaSnapshot>, PlatformError> {
        Ok(self.world.lock().media_snapshot(now_ms()))
    }

    async fn control(&self, cmd: MediaCommand) -> Result<(), PlatformError> {
        let events = self.world.lock().control(cmd, now_ms())?;
        self.dispatch(events);
        Ok(())
    }
}

#[async_trait]
impl AudioEndpoints for MockPlatform {
    fn set_default_support(&self) -> Support {
        Support::Full
    }

    fn subscribe(&self) -> broadcast::Receiver<AudioEvent> {
        self.ch.audio.subscribe()
    }

    async fn outputs(&self) -> Result<Vec<AudioDevice>, PlatformError> {
        Ok(self.world.lock().outputs())
    }

    async fn set_default_output(&self, id: &str) -> Result<(), PlatformError> {
        let e = self.world.lock().set_default_output(id)?;
        self.dispatch(vec![e]);
        Ok(())
    }

    async fn master_volume(&self) -> Result<VolumeState, PlatformError> {
        Ok(self.world.lock().volume())
    }

    async fn set_master_volume(&self, level: f32) -> Result<(), PlatformError> {
        let e = self.world.lock().set_volume(level)?;
        self.dispatch(vec![e]);
        Ok(())
    }

    async fn set_master_muted(&self, muted: bool) -> Result<(), PlatformError> {
        let e = self.world.lock().set_volume_muted(muted);
        self.dispatch(vec![e]);
        Ok(())
    }
}

#[async_trait]
impl MicrophoneControl for MockPlatform {
    fn subscribe(&self) -> broadcast::Receiver<MicState> {
        self.ch.mic.subscribe()
    }

    async fn state(&self) -> Result<MicState, PlatformError> {
        Ok(self.world.lock().mic())
    }

    async fn set_muted(&self, muted: bool, _scope: MuteScope) -> Result<(), PlatformError> {
        // Mock dünyada tek mikrofon vardır; iki kapsam da aynı sonucu verir.
        let e = self.world.lock().set_mic_muted(muted);
        self.dispatch(vec![e]);
        Ok(())
    }
}

impl PrivacyMonitor for MockPlatform {
    fn subscribe(&self) -> broadcast::Receiver<PrivacyState> {
        self.ch.privacy.subscribe()
    }

    fn current(&self) -> PrivacyState {
        self.world.lock().privacy()
    }
}

#[async_trait]
impl DisplayControl for MockPlatform {
    fn brightness_support(&self) -> Support {
        Support::Full
    }

    fn subscribe(&self) -> broadcast::Receiver<BrightnessState> {
        self.ch.brightness.subscribe()
    }

    async fn monitors(&self) -> Result<Vec<MonitorInfo>, PlatformError> {
        Ok(vec![MonitorInfo {
            id: MOCK_MONITOR.into(),
            name: "Demo Ekran".into(),
            primary: true,
        }])
    }

    async fn brightness(&self, monitor: &str) -> Result<Option<f32>, PlatformError> {
        if monitor != MOCK_MONITOR {
            return Err(PlatformError::DeviceNotFound(monitor.into()));
        }
        Ok(Some(*self.brightness.lock()))
    }

    async fn set_brightness(&self, monitor: &str, level: f32) -> Result<(), PlatformError> {
        if monitor != MOCK_MONITOR {
            return Err(PlatformError::DeviceNotFound(monitor.into()));
        }
        if !level.is_finite() {
            return Err(PlatformError::InvalidArgument(
                "parlaklık sayı değil".into(),
            ));
        }
        let level = level.clamp(0.0, 1.0);
        *self.brightness.lock() = level;
        let _ = self.ch.brightness.send(BrightnessState {
            monitor: MOCK_MONITOR.into(),
            level,
        });
        Ok(())
    }
}

impl PowerMonitor for MockPlatform {
    fn subscribe(&self) -> broadcast::Receiver<PowerState> {
        self.ch.power.subscribe()
    }

    fn current(&self) -> PowerState {
        self.world.lock().power()
    }
}

impl BluetoothMonitor for MockPlatform {
    fn subscribe(&self) -> broadcast::Receiver<BluetoothEvent> {
        self.ch.bluetooth.subscribe()
    }
}

impl SystemTelemetry for MockPlatform {
    fn sample(&self) -> TelemetrySample {
        *self.last_telemetry.lock()
    }
}

impl ForegroundMonitor for MockPlatform {
    fn subscribe(&self) -> broadcast::Receiver<ForegroundInfo> {
        // Mock dünyada tam ekran uygulama yoktur; yayınları yalnızca
        // `simulate_foreground` yapar.
        self.ch.foreground.subscribe()
    }
}

impl WindowShell for MockPlatform {
    fn primary_button_down(&self) -> bool {
        false
    }

    fn make_tool_window(&self, _window: RawWindow) -> Result<(), PlatformError> {
        // Linux pencere yöneticilerinde araç penceresi kavramı Tauri'nin `skipTaskbar`
        // ayarıyla karşılanır; ek bir yerel çağrı gerekmez.
        Ok(())
    }

    fn set_no_activate(&self, _window: RawWindow, _on: bool) -> Result<(), PlatformError> {
        Ok(())
    }

    fn foreground_window(&self) -> Option<RawWindow> {
        None
    }

    fn activate(&self, _window: RawWindow) -> Result<(), PlatformError> {
        // Linux'ta pencere odağı Tauri'nin `set_focus` çağrısıyla verilir.
        Ok(())
    }
}

/// Demo modunda pano panelinin boş görünmemesi için örnek kopyalar. Biri kara
/// listedeki bir parola yöneticisinden gelir ve filtre tarafından atlanmalıdır.
fn demo_clips() -> Vec<ClipboardCapture> {
    let clip = |text: &str, app: &str| ClipboardCapture {
        text: Some(text.to_owned()),
        foreground_exe: Some(app.to_owned()),
        ..ClipboardCapture::default()
    };
    vec![
        clip("cargo test --workspace", "WindowsTerminal.exe"),
        clip("https://example.com/cova/dokumantasyon", "msedge.exe"),
        clip("demo-parola-asla-kaydedilmez", "KeePassXC.exe"),
        clip(
            "Toplantı notu: Cuma 14:00 tasarım incelemesi",
            "Notepad.exe",
        ),
    ]
}

impl MockPlatform {
    /// Testler ve demo için: başka bir uygulamada kopyalama yapılmış gibi davranır.
    pub fn simulate_copy(&self, capture: ClipboardCapture) {
        *self.clipboard.lock() = capture.clone();
        // Gerçek dinleyici gibi: duraklatılmışken pano yazılır ama okunmaz.
        if self
            .clipboard_paused
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            return;
        }
        let _ = self.ch.clipboard.send(capture);
    }

    /// Testler ve demo için: rafa bir içerik bırakılmış gibi davranır.
    pub fn simulate_drop(&self, content: DroppedContent) {
        let _ = self.ch.shelf_drop.send(ShelfDropEvent::Enter);
        let _ = self.ch.shelf_drop.send(ShelfDropEvent::Drop(content));
    }

    /// Mock panonun şu anki içeriği.
    pub fn clipboard_contents(&self) -> ClipboardCapture {
        self.clipboard.lock().clone()
    }
}

#[async_trait]
impl ClipboardService for MockPlatform {
    fn subscribe(&self) -> broadcast::Receiver<ClipboardCapture> {
        self.ch.clipboard.subscribe()
    }

    fn start(&self) -> Result<(), PlatformError> {
        use std::sync::atomic::Ordering;
        if !self.clipboard_seeded.swap(true, Ordering::SeqCst) {
            for c in demo_clips() {
                self.simulate_copy(c);
            }
        }
        Ok(())
    }

    fn set_paused(&self, paused: bool) {
        self.clipboard_paused
            .store(paused, std::sync::atomic::Ordering::Relaxed);
    }

    async fn write_text(&self, text: &str) -> Result<(), PlatformError> {
        self.simulate_copy(ClipboardCapture {
            text: Some(text.to_owned()),
            ..ClipboardCapture::default()
        });
        Ok(())
    }

    async fn write_files(&self, paths: &[String]) -> Result<(), PlatformError> {
        self.simulate_copy(ClipboardCapture {
            files: paths.to_vec(),
            ..ClipboardCapture::default()
        });
        Ok(())
    }

    fn send_paste(&self) -> Result<(), PlatformError> {
        tracing::info!("mock: Ctrl+V gönderildi (yalnızca Windows'ta gerçek yapıştırma yapılır)");
        Ok(())
    }
}

impl ProtectedData for MockPlatform {
    fn protect(&self, _plain: &[u8]) -> Result<Vec<u8>, PlatformError> {
        Err(PlatformError::Unsupported(
            "DPAPI yalnızca Windows'ta; sabitli öğeler bellekte kalır",
        ))
    }

    fn unprotect(&self, _cipher: &[u8]) -> Result<Vec<u8>, PlatformError> {
        Err(PlatformError::Unsupported(
            "DPAPI yalnızca Windows'ta; sabitli öğeler bellekte kalır",
        ))
    }
}

impl ShelfDropTarget for MockPlatform {
    fn subscribe(&self) -> broadcast::Receiver<ShelfDropEvent> {
        self.ch.shelf_drop.subscribe()
    }

    fn attach(&self, _window: RawWindow) -> Result<(), PlatformError> {
        // Linux'ta yerel bırakma hedefi yok; demo öğeleri `simulate_drop` ile gelir.
        Ok(())
    }
}

impl ProcessScanner for MockPlatform {
    fn any_running(&self, _exe_names: &[&str]) -> bool {
        false
    }
}

impl SecretStore for MockPlatform {
    fn get(&self, key: &str) -> Result<Option<String>, PlatformError> {
        Ok(self.secrets.lock().get(key).cloned())
    }

    fn set(&self, key: &str, value: &str) -> Result<(), PlatformError> {
        self.secrets.lock().insert(key.to_owned(), value.to_owned());
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<(), PlatformError> {
        self.secrets.lock().remove(key);
        Ok(())
    }
}

impl MockPlatform {
    /// Demo okumalarına köprü okumalarını ekler (birleştirici önceliği çözer).
    fn with_external(&self, mut a: AiUpdate) -> AiUpdate {
        let ext = self.external.lock();
        a.readings.extend(ext.usages.iter().cloned());
        if ext.plan.is_some() {
            a.plan.clone_from(&ext.plan);
        }
        a.active |= ext.tab_open && ext.tab_focused;
        if ext.last_ok_ms.is_some() {
            a.sources.push(AiSourceStatus {
                source: DataSource::BrowserBridge,
                enabled: true,
                last_ok_ms: ext.last_ok_ms,
                error: None,
            });
        }
        a
    }

    fn publish_ai(&self) {
        let _ = self.ch.ai.send(self.latest());
    }
}

impl AiProvider for MockPlatform {
    fn id(&self) -> &'static str {
        "claude"
    }

    fn subscribe(&self) -> broadcast::Receiver<AiUpdate> {
        self.ch.ai.subscribe()
    }

    fn latest(&self) -> AiUpdate {
        let a = self.world.lock().ai_update(now_ms());
        self.with_external(a)
    }

    fn usage_history(&self) -> Option<cova_core::ai::history::UsageHistoryView> {
        Some(world::demo_history(now_ms()))
    }

    fn refresh(&self) {
        self.publish_ai();
    }

    fn ingest(&self, reading: ExternalReading) {
        {
            let mut ext = self.external.lock();
            match reading {
                ExternalReading::Usages { usages, plan } => {
                    ext.usages = usages;
                    if plan.is_some() {
                        ext.plan = plan;
                    }
                    ext.last_ok_ms = Some(now_ms());
                }
                ExternalReading::TabState { open, focused } => {
                    ext.tab_open = open;
                    ext.tab_focused = focused;
                }
                ExternalReading::Disconnected => *ext = ExternalAi::default(),
            }
        }
        self.publish_ai();
    }

    fn claude_dir(&self) -> Option<ClaudeDirInfo> {
        Some(ClaudeDirInfo {
            path: None,
            origin: None,
            note: Some("Demo modunda yerel Claude Code klasörü okunmaz.".to_owned()),
        })
    }
}

impl DevControls for MockPlatform {
    fn scenario(&self) -> MockScenario {
        self.world.lock().scenario()
    }

    fn set_scenario(&self, scenario: MockScenario) {
        self.set_scenario_at(scenario, now_ms());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cova_core::model::PlaybackStatus;

    #[tokio::test]
    async fn control_broadcasts_media() {
        let p = MockPlatform::new(MockScenario::Calm, 1);
        let mut rx = MediaSource::subscribe(&p);
        MediaSource::control(&p, MediaCommand::Pause).await.unwrap();
        let snap = rx.recv().await.unwrap().unwrap();
        assert_eq!(snap.status, PlaybackStatus::Paused);
    }

    #[tokio::test]
    async fn volume_and_mic_roundtrip() {
        let p = MockPlatform::new(MockScenario::Calm, 1);
        let mut rx = AudioEndpoints::subscribe(&p);
        p.set_master_volume(0.9).await.unwrap();
        assert_eq!(
            rx.recv().await.unwrap(),
            AudioEvent::Volume(VolumeState {
                level: 0.9,
                muted: false
            })
        );
        p.set_muted(true, MuteScope::DefaultDevice).await.unwrap();
        assert!(p.state().await.unwrap().muted);
    }

    #[test]
    fn tick_emits_telemetry_and_scenario_switch_rebroadcasts() {
        let p = MockPlatform::at(MockScenario::Calm, 1, 0);
        let mut tel = p.subscribe_telemetry();
        p.tick_at(1_000);
        assert!(tel.try_recv().is_ok());

        let mut power = PowerMonitor::subscribe(&p);
        p.set_scenario_at(MockScenario::Busy, 2_000);
        assert_eq!(DevControls::scenario(&p), MockScenario::Busy);
        let pw = power.try_recv().unwrap();
        assert_eq!(pw.percent, Some(23));
    }

    #[tokio::test]
    async fn brightness_roundtrip_broadcasts() {
        let p = MockPlatform::new(MockScenario::Calm, 1);
        let mut rx = DisplayControl::subscribe(&p);
        p.set_brightness(MOCK_MONITOR, 1.4).await.unwrap();
        let b = rx.recv().await.unwrap();
        assert_eq!(b.level, 1.0);
        assert_eq!(p.brightness(MOCK_MONITOR).await.unwrap(), Some(1.0));
        assert!(p.set_brightness("baska", 0.5).await.is_err());
        assert!(p.set_brightness(MOCK_MONITOR, f32::NAN).await.is_err());
    }

    #[tokio::test]
    async fn secrets_and_clipboard() {
        let p = MockPlatform::new(MockScenario::Calm, 1);
        p.set("k", "v").unwrap();
        assert_eq!(SecretStore::get(&p, "k").unwrap(), Some("v".into()));
        p.delete("k").unwrap();
        assert_eq!(SecretStore::get(&p, "k").unwrap(), None);
        let mut rx = ClipboardService::subscribe(&p);
        p.write_text("merhaba").await.unwrap();
        assert_eq!(p.clipboard_contents().text.as_deref(), Some("merhaba"));
        assert_eq!(rx.recv().await.unwrap().text.as_deref(), Some("merhaba"));
        p.write_files(&["/tmp/a.txt".into()]).await.unwrap();
        assert_eq!(p.clipboard_contents().files, vec!["/tmp/a.txt".to_owned()]);
        assert!(p.protect(b"x").is_err());
    }
}
