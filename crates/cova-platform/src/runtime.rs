//! Platform olaylarını çekirdek modele bağlayan döngü (ARCHITECTURE.md §6.1).
//!
//! Windows/mock → `PlatformServices` → bu döngü → `IslandModel` → `EventSink`.
//! Tauri tarafı `EventSink`'i `app.emit` ile uygular; ölçüm aracı ve testler sayan
//! bir sink kullanır. Böylece veri akışının tamamı Tauri olmadan test edilebilir.

use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use serde::Serialize;
use tokio::sync::{broadcast, mpsc};

use cova_core::ai::notify::{AiNotice, AiNotifier};
use cova_core::ai::{AlertThresholds, Budget, StateInput, alert_for, build_state, plan_budget};
use cova_core::arbiter::{ArbiterThresholds, IslandModel};
use cova_core::fullscreen::{BorderlessMode, ForegroundState, VisibilityState, decide};
use cova_core::hud::HudGate;
use cova_core::model::{
    AiAlert, AiState, AlertLevel, AudioDevice, BrightnessState, CompactLayout, HudEvent, HudKind,
    HudMode, IslandSnapshot, MediaSnapshot, MicState, MockScenario, NotificationKind, PowerState,
    PrivacyState, TelemetrySample, UsageWindowKind, VolumeState,
};
use cova_core::settings::{ModuleConfig, Settings};

use crate::mock::now_ms;
use crate::traits::{AiProviderConfig, AiUpdate, AudioEvent};
use crate::types::{ForegroundInfo, Support};
use crate::{PlatformMode, PlatformServices};

/// Arayüze giden olaylar. Adlar `src/ipc/events.ts` ile aynıdır.
#[derive(Debug, Clone, PartialEq)]
pub enum UiEvent {
    Layout(CompactLayout),
    Media(Option<MediaSnapshot>),
    Ai(AiState),
    /// Uyarı seviyesi değişti (%80 amber, %95 kırmızı). Seviye düşünce de yayınlanır.
    AiAlert(AiAlert),
    /// Aşama 2: eşik geçildi ya da 5 saatlik pencere yenilendi. `desktop`
    /// Windows masaüstü bildirimi de gönderilsin mi demektir (Ayarlar > AI).
    AiNotice {
        notice: AiNotice,
        desktop: bool,
    },
    Telemetry(TelemetrySample),
    Volume(VolumeState),
    Outputs(Vec<AudioDevice>),
    Mic(MicState),
    Privacy(PrivacyState),
    Power(PowerState),
    Brightness(BrightnessState),
    Hud(HudEvent),
    Visibility(VisibilityState),
    Scenario(MockScenario),
}

impl UiEvent {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Layout(_) => "island://layout",
            Self::Media(_) => "media://snapshot",
            Self::Ai(_) => "ai://state",
            Self::AiAlert(_) => "ai://alert",
            Self::AiNotice { .. } => "ai://notice",
            Self::Telemetry(_) => "system://telemetry",
            Self::Volume(_) => "system://volume",
            Self::Outputs(_) => "system://outputs",
            Self::Mic(_) => "system://mic",
            Self::Privacy(_) => "system://privacy",
            Self::Power(_) => "system://power",
            Self::Brightness(_) => "system://brightness",
            Self::Hud(_) => "system://hud",
            Self::Visibility(_) => "island://visibility",
            Self::Scenario(_) => "dev://scenario",
        }
    }

    /// Olayın JSON yükü.
    pub fn payload(&self) -> Result<serde_json::Value, serde_json::Error> {
        fn v<T: Serialize>(t: &T) -> Result<serde_json::Value, serde_json::Error> {
            serde_json::to_value(t)
        }
        match self {
            Self::Layout(x) => v(x),
            Self::Media(x) => v(x),
            Self::Ai(x) => v(x),
            Self::AiAlert(x) => v(x),
            Self::AiNotice { notice, .. } => v(notice),
            Self::Telemetry(x) => v(x),
            Self::Volume(x) => v(x),
            Self::Outputs(x) => v(x),
            Self::Mic(x) => v(x),
            Self::Privacy(x) => v(x),
            Self::Power(x) => v(x),
            Self::Brightness(x) => v(x),
            Self::Hud(x) => v(x),
            Self::Visibility(x) => v(x),
            Self::Scenario(x) => v(x),
        }
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn pct_u8(p: f32) -> u8 {
    p.round().clamp(0.0, 100.0) as u8
}

/// Olayların gideceği yer.
pub trait EventSink: Send + Sync {
    fn emit(&self, event: &UiEvent);
}

/// Döngünün ayarlardan okuduğu kısım.
#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeConfig {
    pub modules: Vec<ModuleConfig>,
    pub arbiter: ArbiterThresholds,
    pub ai: AlertThresholds,
    /// Seçilen plana göre 5 saatlik token bütçesi (kesin yüzde yokken `~` tahmini için).
    pub budget: Option<Budget>,
    /// Eşik ve yenilenme bildirimleri masaüstüne de gitsin mi.
    pub desktop_notifications: bool,
    /// AI sağlayıcısına geçen ayarlar (özel `.claude` klasörü, Admin API).
    pub ai_provider: AiProviderConfig,
    pub telemetry_every: Duration,
    pub hud_mode: HudMode,
    pub borderless: BorderlessMode,
    pub blacklist: Vec<String>,
}

impl RuntimeConfig {
    pub fn from_settings(s: &Settings) -> Self {
        Self {
            modules: s.modules.clone(),
            arbiter: ArbiterThresholds {
                cpu_warn_pct: s.system.cpu_warn_pct,
                battery_warn_pct: s.system.battery_warn_pct,
            },
            ai: AlertThresholds {
                warn_pct: s.ai.warn_pct,
                critical_pct: s.ai.critical_pct,
            },
            budget: plan_budget(s.ai.plan, s.ai.session_token_budget),
            desktop_notifications: s.ai.desktop_notifications,
            ai_provider: AiProviderConfig {
                claude_dir_override: s.ai.claude_dir_override.clone(),
                admin_api_enabled: s.ai.admin_api_enabled,
            },
            telemetry_every: Duration::from_secs(1),
            hud_mode: s.system.hud_mode,
            borderless: s.fullscreen.borderless_mode,
            blacklist: s.fullscreen.blacklist.clone(),
        }
    }
}

#[derive(Debug)]
enum Cmd {
    Configure(RuntimeConfig),
    Scenario(MockScenario),
    MarkLocal(HudKind),
    IslandMonitor(String),
    Notify(NotificationKind),
}

/// Çalışan döngüye erişim.
#[derive(Debug, Clone)]
pub struct RuntimeHandle {
    snapshot: Arc<Mutex<IslandSnapshot>>,
    tx: mpsc::UnboundedSender<Cmd>,
}

impl RuntimeHandle {
    pub fn snapshot(&self) -> IslandSnapshot {
        self.snapshot.lock().clone()
    }

    /// Ayar değişikliklerini (modüller, eşikler) döngüye uygular.
    pub fn configure(&self, config: RuntimeConfig) {
        // Döngü bittiyse (uygulama kapanıyor) gönderim başarısız olur; önemsizdir.
        let _ = self.tx.send(Cmd::Configure(config));
    }

    /// Cova bir ses/parlaklık değişikliği yapmak üzere; HUD bu işarete göre açılır.
    /// Değişiklikten önce çağrılmalıdır.
    pub fn mark_local(&self, kind: HudKind) {
        let _ = self.tx.send(Cmd::MarkLocal(kind));
    }

    /// Adanın bulunduğu monitör (cihaz adı) değişti. Tam ekran kararı ve parlaklık
    /// hedefi buna göre yenilenir.
    pub fn set_island_monitor(&self, device_name: String) {
        let _ = self.tx.send(Cmd::IslandMonitor(device_name));
    }

    /// Bildirim kapsülünde 4 sn gösterilecek bir olay (ör. Pomodoro bitti).
    pub fn notify(&self, kind: NotificationKind) {
        let _ = self.tx.send(Cmd::Notify(kind));
    }

    /// Mock senaryo değiştiğinde arayüze bildirilmesi için.
    pub fn scenario_changed(&self, scenario: MockScenario) {
        let _ = self.tx.send(Cmd::Scenario(scenario));
    }
}

struct Inputs {
    media: broadcast::Receiver<Option<MediaSnapshot>>,
    ai: broadcast::Receiver<AiUpdate>,
    audio: broadcast::Receiver<AudioEvent>,
    mic: broadcast::Receiver<MicState>,
    privacy: broadcast::Receiver<PrivacyState>,
    power: broadcast::Receiver<PowerState>,
    bluetooth: broadcast::Receiver<cova_core::model::BluetoothEvent>,
    brightness: broadcast::Receiver<BrightnessState>,
    foreground: broadcast::Receiver<ForegroundInfo>,
}

/// Bir yayın kanalından sonraki değeri okur. Geride kalınırsa (lag) atlanan değerler
/// önemsizdir, çünkü her mesaj tam durumdur. Kanal kapanırsa `None` döner.
async fn next<T: Clone>(rx: &mut broadcast::Receiver<T>) -> Option<T> {
    loop {
        match rx.recv().await {
            Ok(v) => return Some(v),
            Err(broadcast::error::RecvError::Lagged(_)) => continue,
            Err(broadcast::error::RecvError::Closed) => return None,
        }
    }
}

/// Döngüyü hazırlar. Dönen `Future` bir tokio görevinde çalıştırılmalıdır.
/// Abonelikler burada, eş zamanlı olarak açılır; böylece hiçbir olay kaçmaz.
pub fn start(
    services: &PlatformServices,
    config: RuntimeConfig,
    sink: Arc<dyn EventSink>,
) -> (RuntimeHandle, impl Future<Output = ()> + Send + 'static) {
    let snapshot = Arc::new(Mutex::new(IslandSnapshot {
        demo_data: services.mode == PlatformMode::Mock,
        scenario: services.dev().scenario(),
        ..IslandSnapshot::default()
    }));
    let (tx, rx) = mpsc::unbounded_channel();
    let inputs = Inputs {
        media: services.media.subscribe(),
        ai: services.ai.subscribe(),
        audio: services.audio.subscribe(),
        mic: services.mic.subscribe(),
        privacy: services.privacy.subscribe(),
        power: services.power.subscribe(),
        bluetooth: services.bluetooth.subscribe(),
        brightness: services.display.subscribe(),
        foreground: services.foreground.subscribe(),
    };
    let handle = RuntimeHandle {
        snapshot: Arc::clone(&snapshot),
        tx,
    };
    let fut = run(services.clone(), config, sink, snapshot, inputs, rx);
    (handle, fut)
}

struct Loop {
    services: PlatformServices,
    config: RuntimeConfig,
    sink: Arc<dyn EventSink>,
    snapshot: Arc<Mutex<IslandSnapshot>>,
    model: IslandModel,
    last_ai: Option<AiUpdate>,
    /// Son yayınlanan uyarı (seviye + pencere); yalnızca değişince yeniden yayınlanır.
    last_alert: Option<(AlertLevel, Option<UsageWindowKind>)>,
    notifier: AiNotifier,
    hud: HudGate,
    island_monitor: String,
    /// Parlaklığı izlenen/ayarlanan monitörün `DisplayControl` kimliği.
    brightness_target: Option<String>,
    last_fg: Option<ForegroundInfo>,
}

impl Loop {
    fn send(&self, e: UiEvent) {
        self.sink.emit(&e);
    }

    fn relayout(&mut self) {
        let layout = self.model.layout(now_ms());
        let mut snap = self.snapshot.lock();
        if snap.layout != layout {
            snap.layout = layout.clone();
            drop(snap);
            self.send(UiEvent::Layout(layout));
        }
    }

    fn on_ai(&mut self, update: AiUpdate) {
        let now = now_ms();
        let state = build_state(
            StateInput {
                readings: &update.readings,
                active: update.active,
                cli: update.cli.clone(),
                plan: update.plan.clone(),
                sources: update.sources.clone(),
                budget: self.config.budget,
                cli_status: update.cli_status.clone(),
            },
            now,
            self.config.ai,
        );
        for notice in self.notifier.observe(&state.usages, self.config.ai, now) {
            let kind = match &notice {
                AiNotice::Threshold {
                    level,
                    used_pct,
                    estimated,
                    ..
                } => NotificationKind::AiLimit {
                    level: *level,
                    used_pct: pct_u8(*used_pct),
                    estimated: *estimated,
                },
                AiNotice::Reset => NotificationKind::AiReset,
            };
            self.model.notify(kind, now);
            self.send(UiEvent::AiNotice {
                notice,
                desktop: self.config.desktop_notifications,
            });
        }
        self.last_ai = Some(update);
        let alert = alert_for(&state.usages, self.config.ai);
        let key = (alert.level, alert.window);
        // İlk okumada uyarı yoksa olay gerekmez; arayüz `ai://state` ile başlar.
        let first_quiet = self.last_alert.is_none() && alert.level == AlertLevel::None;
        if self.last_alert != Some(key) {
            self.last_alert = Some(key);
            if !first_quiet {
                self.send(UiEvent::AiAlert(alert));
            }
        }
        self.model.set_ai(state.clone());
        self.snapshot.lock().ai = Some(state.clone());
        self.send(UiEvent::Ai(state));
    }

    fn on_media(&mut self, media: Option<MediaSnapshot>) {
        self.model.set_media(media.clone());
        self.snapshot.lock().media = media.clone();
        self.send(UiEvent::Media(media));
    }

    fn on_audio(&mut self, e: AudioEvent) {
        match e {
            AudioEvent::Volume(v) => {
                self.snapshot.lock().volume = Some(v);
                self.send(UiEvent::Volume(v));
                if let Some(h) = self.hud.on_volume(v, now_ms()) {
                    self.send(UiEvent::Hud(h));
                }
            }
            AudioEvent::Devices(d) => {
                self.snapshot.lock().outputs = d.clone();
                self.send(UiEvent::Outputs(d));
            }
        }
    }

    fn on_mic(&mut self, m: MicState) {
        self.snapshot.lock().mic = Some(m.clone());
        self.send(UiEvent::Mic(m));
    }

    fn on_privacy(&mut self, p: PrivacyState) {
        self.model.set_privacy(p.clone());
        self.snapshot.lock().privacy = p.clone();
        self.send(UiEvent::Privacy(p));
    }

    fn on_power(&mut self, p: PowerState) {
        self.model.on_power(&p, now_ms());
        self.snapshot.lock().power = Some(p);
        self.send(UiEvent::Power(p));
    }

    fn on_brightness(&mut self, b: BrightnessState) {
        if self.brightness_target.as_deref() != Some(b.monitor.as_str()) {
            return;
        }
        self.snapshot.lock().brightness = Some(b.clone());
        self.send(UiEvent::Brightness(b.clone()));
        if let Some(h) = self.hud.on_brightness(b, now_ms()) {
            self.send(UiEvent::Hud(h));
        }
    }

    /// Adanın monitörüne karşılık gelen parlaklık kimliğini bulur; yoksa birincil
    /// monitör. Parlaklık desteklenmiyorsa hedef yoktur ve arayüz kaydırıcıyı gizler.
    async fn retarget_brightness(&mut self) {
        let display = self.services.display.clone();
        let target = if display.brightness_support() == Support::Unsupported {
            None
        } else {
            match display.monitors().await {
                Ok(list) => list
                    .iter()
                    .find(|m| m.id == self.island_monitor)
                    .or_else(|| list.iter().find(|m| m.primary))
                    .or_else(|| list.first())
                    .map(|m| m.id.clone()),
                Err(e) => {
                    tracing::debug!("monitör listesi alınamadı: {e}");
                    None
                }
            }
        };
        let level = match &target {
            Some(id) => display.brightness(id).await.ok().flatten(),
            None => None,
        };
        self.brightness_target = target.clone();
        let state = target
            .zip(level)
            .map(|(monitor, level)| BrightnessState { monitor, level });
        self.snapshot.lock().brightness = state.clone();
        if let Some(b) = state {
            // İlk değer HUD açmaz; yalnızca kapıya ve arayüze bildirilir.
            let _ = self.hud.on_brightness(b.clone(), now_ms());
            self.send(UiEvent::Brightness(b));
        }
    }

    fn on_foreground(&mut self, fg: ForegroundInfo) {
        self.last_fg = Some(fg);
        self.revisit_visibility();
    }

    fn revisit_visibility(&mut self) {
        let next = match &self.last_fg {
            Some(fg) => {
                let state = ForegroundState {
                    exe: fg.exe.clone(),
                    kind: fg.fullscreen,
                    // Monitör bilinmiyorsa tek monitör varsayılır (güvenli taraf: gizle).
                    on_island_monitor: self.island_monitor.is_empty()
                        || fg.monitor.is_empty()
                        || fg.monitor.eq_ignore_ascii_case(&self.island_monitor),
                };
                decide(&state, self.config.borderless, &self.config.blacklist)
            }
            None => VisibilityState::default(),
        };
        let mut snap = self.snapshot.lock();
        if snap.visibility != next {
            snap.visibility = next;
            drop(snap);
            self.send(UiEvent::Visibility(next));
        }
    }

    fn on_telemetry(&mut self) {
        let t = self.services.telemetry.sample();
        self.model.on_telemetry(&t, now_ms());
        self.snapshot.lock().telemetry = Some(t);
        self.send(UiEvent::Telemetry(t));
    }

    fn configure(&mut self, config: RuntimeConfig) {
        self.model.set_modules(config.modules.clone());
        self.model.set_thresholds(config.arbiter);
        self.hud.set_mode(config.hud_mode);
        let ai_changed = config.ai != self.config.ai || config.budget != self.config.budget;
        if config.ai_provider != self.config.ai_provider {
            self.services.ai.configure(&config.ai_provider);
        }
        let fs_changed = config.borderless != self.config.borderless
            || config.blacklist != self.config.blacklist;
        self.config = config;
        if ai_changed && let Some(update) = self.last_ai.clone() {
            self.on_ai(update);
        }
        if fs_changed {
            self.revisit_visibility();
        }
    }

    async fn initial(&mut self) {
        let s = self.services.clone();
        if let Ok(m) = s.media.snapshot().await {
            self.on_media(m);
        }
        if let Ok(v) = s.audio.master_volume().await {
            self.on_audio(AudioEvent::Volume(v));
        }
        self.retarget_brightness().await;
        if let Ok(d) = s.audio.outputs().await {
            self.on_audio(AudioEvent::Devices(d));
        }
        if let Ok(m) = s.mic.state().await {
            self.on_mic(m);
        }
        self.on_privacy(s.privacy.current());
        self.on_power(s.power.current());
        self.on_ai(s.ai.latest());
        self.on_telemetry();
        self.relayout();
    }
}

async fn run(
    services: PlatformServices,
    config: RuntimeConfig,
    sink: Arc<dyn EventSink>,
    snapshot: Arc<Mutex<IslandSnapshot>>,
    mut inp: Inputs,
    mut cmds: mpsc::UnboundedReceiver<Cmd>,
) {
    let mut lp = Loop {
        model: IslandModel::new(config.modules.clone(), config.arbiter),
        hud: HudGate::new(config.hud_mode),
        island_monitor: String::new(),
        brightness_target: None,
        last_fg: None,
        services,
        config,
        sink,
        snapshot,
        last_ai: None,
        last_alert: None,
        notifier: AiNotifier::new(),
    };
    lp.services.ai.configure(&lp.config.ai_provider);
    lp.initial().await;

    let mut telemetry = tokio::time::interval(lp.config.telemetry_every);
    telemetry.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        // Bildirim süresi bitince veya CPU eşiği dolunca hakem yeniden çalışmalı.
        let wake_in = lp
            .model
            .next_deadline()
            .map(|d| Duration::from_millis(d.saturating_sub(now_ms()).max(1)))
            .unwrap_or(Duration::from_secs(3600));

        tokio::select! {
            m = next(&mut inp.media) => match m { Some(m) => lp.on_media(m), None => break },
            a = next(&mut inp.ai) => match a { Some(a) => lp.on_ai(a), None => break },
            a = next(&mut inp.audio) => match a { Some(a) => lp.on_audio(a), None => break },
            m = next(&mut inp.mic) => match m { Some(m) => lp.on_mic(m), None => break },
            p = next(&mut inp.privacy) => match p { Some(p) => lp.on_privacy(p), None => break },
            p = next(&mut inp.power) => match p { Some(p) => lp.on_power(p), None => break },
            b = next(&mut inp.bluetooth) => match b {
                Some(b) => lp.model.on_bluetooth(&b, now_ms()),
                None => break,
            },
            b = next(&mut inp.brightness) => match b {
                Some(b) => lp.on_brightness(b),
                None => break,
            },
            f = next(&mut inp.foreground) => match f {
                Some(f) => lp.on_foreground(f),
                None => break,
            },
            _ = telemetry.tick() => lp.on_telemetry(),
            c = cmds.recv() => match c {
                Some(Cmd::Configure(cfg)) => {
                    let every = cfg.telemetry_every;
                    let changed = every != lp.config.telemetry_every;
                    lp.configure(cfg);
                    if changed {
                        telemetry = tokio::time::interval(every);
                        telemetry.set_missed_tick_behavior(
                            tokio::time::MissedTickBehavior::Skip,
                        );
                    }
                }
                Some(Cmd::Scenario(s)) => {
                    lp.snapshot.lock().scenario = s;
                    lp.send(UiEvent::Scenario(s));
                }
                Some(Cmd::MarkLocal(kind)) => lp.hud.mark_local(kind, now_ms()),
                Some(Cmd::Notify(kind)) => lp.model.notify(kind, now_ms()),
                Some(Cmd::IslandMonitor(name)) => {
                    if name != lp.island_monitor {
                        lp.island_monitor = name;
                        lp.retarget_brightness().await;
                        lp.revisit_visibility();
                    }
                }
                None => break,
            },
            _ = tokio::time::sleep(wake_in) => {}
        }
        lp.relayout();
    }
    tracing::info!("platform döngüsü durdu");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PlatformMode;
    use cova_core::model::{ActivityKind, MediaCommand, PlaybackStatus};

    #[derive(Default)]
    struct Recorder(Mutex<Vec<UiEvent>>);

    impl EventSink for Recorder {
        fn emit(&self, event: &UiEvent) {
            self.0.lock().push(event.clone());
        }
    }

    fn setup(scenario: MockScenario) -> (PlatformServices, RuntimeHandle, Arc<Recorder>) {
        let services = PlatformServices::build(PlatformMode::Mock, scenario, 3);
        let rec = Arc::new(Recorder::default());
        let (handle, fut) = start(
            &services,
            RuntimeConfig::from_settings(&Settings::default()),
            rec.clone(),
        );
        tokio::spawn(fut);
        (services, handle, rec)
    }

    async fn settle() {
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }

    #[tokio::test]
    async fn initial_snapshot_is_complete() {
        let (_s, h, rec) = setup(MockScenario::Calm);
        settle().await;
        let snap = h.snapshot();
        assert!(snap.media.is_some());
        assert!(snap.ai.is_some());
        assert!(snap.volume.is_some());
        assert!(!snap.outputs.is_empty());
        assert!(snap.telemetry.is_some());
        let leading = snap.layout.leading.map(|a| a.kind);
        assert_eq!(leading, Some(ActivityKind::MediaPlaying));
        let names: Vec<_> = rec.0.lock().iter().map(UiEvent::name).collect();
        assert!(names.contains(&"island://layout"));
        assert!(names.contains(&"media://snapshot"));
    }

    #[tokio::test]
    async fn pausing_media_clears_media_from_layout() {
        let (s, h, _rec) = setup(MockScenario::Calm);
        settle().await;
        s.media.control(MediaCommand::Pause).await.unwrap();
        settle().await;
        let snap = h.snapshot();
        assert_eq!(snap.media.map(|m| m.status), Some(PlaybackStatus::Paused));
        assert_ne!(
            snap.layout.leading.map(|a| a.kind),
            Some(ActivityKind::MediaPlaying)
        );
    }

    #[tokio::test]
    async fn scenario_change_reaches_ui() {
        let (s, h, rec) = setup(MockScenario::Calm);
        settle().await;
        s.dev().set_scenario(MockScenario::Meeting);
        h.scenario_changed(MockScenario::Meeting);
        settle().await;
        let snap = h.snapshot();
        assert_eq!(snap.scenario, MockScenario::Meeting);
        assert!(rec.0.lock().iter().any(|e| e.name() == "dev://scenario"));
        assert_eq!(
            snap.media.map(|m| m.status),
            Some(PlaybackStatus::Paused),
            "toplantı senaryosunda müzik duraklatılmış başlar"
        );
    }

    fn events_named(rec: &Recorder, name: &str) -> Vec<UiEvent> {
        rec.0
            .lock()
            .iter()
            .filter(|e| e.name() == name)
            .cloned()
            .collect()
    }

    #[tokio::test]
    async fn hud_follows_mode_and_local_mark() {
        let (s, h, rec) = setup(MockScenario::Calm);
        settle().await;
        // Dışarıdan gelen değişiklik: varsayılan (yalnızca Cova) modda HUD yok.
        s.audio.set_master_volume(0.31).await.unwrap();
        settle().await;
        assert!(events_named(&rec, "system://hud").is_empty());

        h.mark_local(HudKind::Volume);
        settle().await;
        s.audio.set_master_volume(0.42).await.unwrap();
        settle().await;
        let huds = events_named(&rec, "system://hud");
        assert_eq!(huds.len(), 1);
        assert!(matches!(&huds[0], UiEvent::Hud(e) if e.kind == HudKind::Volume));

        h.mark_local(HudKind::Brightness);
        settle().await;
        s.display
            .set_brightness(crate::mock::MOCK_MONITOR, 0.2)
            .await
            .unwrap();
        settle().await;
        assert_eq!(events_named(&rec, "system://hud").len(), 2);
        assert_eq!(h.snapshot().brightness.map(|b| b.level), Some(0.2));
    }

    #[tokio::test]
    async fn hud_off_mode_shows_nothing() {
        let (s, h, rec) = setup(MockScenario::Calm);
        settle().await;
        let mut cfg = RuntimeConfig::from_settings(&Settings::default());
        cfg.hud_mode = HudMode::Off;
        h.configure(cfg);
        h.mark_local(HudKind::Volume);
        settle().await;
        s.audio.set_master_volume(0.9).await.unwrap();
        settle().await;
        assert!(events_named(&rec, "system://hud").is_empty());
    }

    #[tokio::test]
    async fn fullscreen_and_blacklist_drive_visibility() {
        use crate::types::FullscreenKind;
        use cova_core::fullscreen::{IslandVisibility, VisibilityReason};

        let (s, h, rec) = setup(MockScenario::Calm);
        settle().await;
        h.set_island_monitor(r"\\.\DISPLAY1".into());
        settle().await;

        // Başka monitördeki tam ekran oyun adayı etkilemez.
        s.mock.simulate_foreground(ForegroundInfo {
            exe: "game.exe".into(),
            fullscreen: FullscreenKind::ExclusiveD3D,
            monitor: r"\\.\DISPLAY2".into(),
        });
        settle().await;
        assert_eq!(h.snapshot().visibility, VisibilityState::default());

        s.mock.simulate_foreground(ForegroundInfo {
            exe: "game.exe".into(),
            fullscreen: FullscreenKind::Borderless,
            monitor: r"\\.\DISPLAY1".into(),
        });
        settle().await;
        assert_eq!(h.snapshot().visibility.state, IslandVisibility::Hidden);

        // Ayar: kenarlıksızda tıklama geçirgen + kara listeye `obs64.exe`.
        let mut cfg = RuntimeConfig::from_settings(&Settings::default());
        cfg.borderless = BorderlessMode::ClickThrough;
        cfg.blacklist = vec!["obs64.exe".into()];
        h.configure(cfg);
        settle().await;
        assert_eq!(
            h.snapshot().visibility.state,
            IslandVisibility::ClickThrough
        );

        s.mock.simulate_foreground(ForegroundInfo {
            exe: "obs64.exe".into(),
            fullscreen: FullscreenKind::None,
            monitor: r"\\.\DISPLAY2".into(),
        });
        settle().await;
        assert_eq!(h.snapshot().visibility.reason, VisibilityReason::Blacklist);

        s.mock.simulate_foreground(ForegroundInfo {
            exe: "explorer.exe".into(),
            fullscreen: FullscreenKind::None,
            monitor: r"\\.\DISPLAY1".into(),
        });
        settle().await;
        assert_eq!(h.snapshot().visibility, VisibilityState::default());
        assert_eq!(events_named(&rec, "island://visibility").len(), 4);
    }

    #[test]
    fn payloads_serialize() {
        let e = UiEvent::Volume(VolumeState {
            level: 0.5,
            muted: true,
        });
        assert_eq!(
            e.payload().unwrap(),
            serde_json::json!({"level": 0.5, "muted": true})
        );
    }
}
