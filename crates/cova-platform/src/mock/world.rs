//! Mock senaryo motoru (ARCHITECTURE.md §5.4).
//!
//! `World` saf bir durum makinesidir: zaman dışarıdan verilir, `step` ile ilerler ve
//! olay listesi döndürür. Ağ, iş parçacığı veya gerçek saat kullanmaz; bu yüzden
//! testlerde deterministik olarak koşturulabilir. `MockPlatform` onu bir zamanlayıcıyla
//! sürer ve olayları yayın kanallarına dağıtır.

use std::f32::consts::TAU;

use cova_core::ai::CLAUDE_PROVIDER;
use cova_core::model::{
    AiSourceStatus, AiUsage, AudioDevice, BluetoothEvent, CliSession, CliStatus, Confidence,
    DataSource, MediaCaps, MediaCommand, MediaSnapshot, MicState, MockScenario, Palette,
    PlaybackStatus, PowerState, PrivacyState, SessionPhase, TelemetrySample, TokenCounts,
    UsageWindowKind, VolumeState,
};

use super::catalog::{TRACKS, Track};
use super::rng::Rng;
use crate::error::PlatformError;
use crate::traits::{AiUpdate, AudioEvent};

const SEC: u64 = 1_000;
const MIN: u64 = 60 * SEC;
const TELEMETRY_EVERY: u64 = SEC;
const AI_EVERY: u64 = 5 * SEC;

/// Motorun ürettiği olaylar.
#[derive(Debug, Clone, PartialEq)]
pub enum WorldEvent {
    Media(Option<MediaSnapshot>),
    Audio(AudioEvent),
    Mic(MicState),
    Privacy(PrivacyState),
    Power(PowerState),
    Bluetooth(BluetoothEvent),
    Telemetry(TelemetrySample),
    Ai(AiUpdate),
}

#[derive(Debug, Clone, Copy)]
struct Profile {
    media_playing: bool,
    ai_start_pct: f32,
    ai_pct_per_sec: f32,
    ai_reset_in: u64,
    cpu_base: f32,
    /// (ilk tepe, periyot, süre) — CPU %92'ye çıkar.
    cpu_spikes: Option<(u64, u64, u64)>,
    battery: Option<(u8, bool)>,
    bluetooth: bool,
    meeting: bool,
    /// Gerçek zaman akışı (ScreenshotDemo'da sayılar sabit kalır).
    frozen: bool,
}

fn profile(s: MockScenario) -> Profile {
    match s {
        MockScenario::Calm => Profile {
            media_playing: true,
            ai_start_pct: 22.0,
            ai_pct_per_sec: 0.005,
            ai_reset_in: 3 * 60 * MIN,
            cpu_base: 8.0,
            cpu_spikes: None,
            battery: Some((80, true)),
            bluetooth: false,
            meeting: false,
            frozen: false,
        },
        MockScenario::Busy => Profile {
            media_playing: true,
            ai_start_pct: 46.0,
            ai_pct_per_sec: 0.02,
            ai_reset_in: 2 * 60 * MIN + 17 * MIN,
            cpu_base: 34.0,
            cpu_spikes: Some((30 * SEC, 75 * SEC, 15 * SEC)),
            battery: Some((23, false)),
            bluetooth: true,
            meeting: false,
            frozen: false,
        },
        MockScenario::Meeting => Profile {
            media_playing: false,
            ai_start_pct: 31.0,
            ai_pct_per_sec: 0.0,
            ai_reset_in: 4 * 60 * MIN,
            cpu_base: 26.0,
            cpu_spikes: None,
            battery: Some((64, false)),
            bluetooth: true,
            meeting: true,
            frozen: false,
        },
        MockScenario::LimitWarning => Profile {
            media_playing: true,
            ai_start_pct: 78.0,
            ai_pct_per_sec: 0.15,
            ai_reset_in: 40 * MIN,
            cpu_base: 15.0,
            cpu_spikes: None,
            battery: Some((55, true)),
            bluetooth: false,
            meeting: false,
            frozen: false,
        },
        MockScenario::ScreenshotDemo => Profile {
            media_playing: true,
            ai_start_pct: 64.0,
            ai_pct_per_sec: 0.0,
            ai_reset_in: 2 * 60 * MIN + 41 * MIN,
            cpu_base: 12.0,
            cpu_spikes: None,
            battery: Some((86, true)),
            bluetooth: false,
            meeting: false,
            frozen: true,
        },
    }
}

/// Mock dünyanın tüm durumu.
#[derive(Debug, Clone)]
pub struct World {
    scenario: MockScenario,
    p: Profile,
    started_ms: u64,
    rng: Rng,

    track_idx: usize,
    status: PlaybackStatus,
    position_ms: u64,
    position_at_ms: u64,

    volume: VolumeState,
    outputs: Vec<AudioDevice>,
    mic: MicState,
    privacy: PrivacyState,
    power: PowerState,
    last_power_step: u64,

    ai_window_start: u64,
    ai_resets_at: u64,
    ai_base_pct: f32,
    ai_active: bool,
    last_ai_emit: Option<u64>,

    telemetry: TelemetrySample,
    last_telemetry: Option<u64>,
    bt_connected: bool,
    next_bt_toggle: u64,
}

impl World {
    pub fn new(scenario: MockScenario, now: u64, seed: u64) -> Self {
        let p = profile(scenario);
        let (battery_pct, charging) = p.battery.unwrap_or((100, true));
        let mut w = Self {
            scenario,
            p,
            started_ms: now,
            rng: Rng::new(seed),
            track_idx: 0,
            status: if p.media_playing {
                PlaybackStatus::Playing
            } else {
                PlaybackStatus::Paused
            },
            position_ms: 37 * SEC,
            position_at_ms: now,
            volume: VolumeState {
                level: 0.42,
                muted: false,
            },
            outputs: vec![
                AudioDevice {
                    id: "mock-speakers".into(),
                    name: "Hoparlör (Realtek)".into(),
                    is_default: true,
                },
                AudioDevice {
                    id: "mock-headphones".into(),
                    name: "Kulaklık (Bluetooth)".into(),
                    is_default: false,
                },
            ],
            mic: MicState {
                muted: false,
                device_name: Some("Mikrofon dizisi".into()),
            },
            privacy: PrivacyState::default(),
            power: PowerState {
                has_battery: p.battery.is_some(),
                percent: p.battery.map(|_| battery_pct),
                charging,
            },
            last_power_step: now,
            ai_window_start: now,
            ai_resets_at: now + p.ai_reset_in,
            ai_base_pct: p.ai_start_pct,
            ai_active: true,
            last_ai_emit: None,
            telemetry: TelemetrySample {
                cpu_pct: p.cpu_base,
                ram_used_mb: 7_200,
                ram_total_mb: 16_384,
                net_rx_bps: 120_000,
                net_tx_bps: 18_000,
            },
            last_telemetry: None,
            bt_connected: false,
            next_bt_toggle: now + 20 * SEC,
        };
        w.ai_active = w.compute_ai_active(now);
        w.privacy = w.compute_privacy(now);
        w
    }

    pub fn scenario(&self) -> MockScenario {
        self.scenario
    }

    fn track(&self) -> Track {
        TRACKS[self.track_idx % TRACKS.len()]
    }

    fn elapsed(&self, now: u64) -> u64 {
        if self.p.frozen {
            0
        } else {
            now.saturating_sub(self.started_ms)
        }
    }

    // ───────────── Medya ─────────────

    fn current_position(&self, now: u64) -> u64 {
        if self.status == PlaybackStatus::Playing && !self.p.frozen {
            self.position_ms + now.saturating_sub(self.position_at_ms)
        } else {
            self.position_ms
        }
    }

    pub fn media_snapshot(&self, now: u64) -> Option<MediaSnapshot> {
        let t = self.track();
        Some(MediaSnapshot {
            session_id: format!("mock-{}", self.track_idx),
            title: t.title.into(),
            artist: t.artist.into(),
            album: Some(t.album.into()),
            source_app: t.source_app.into(),
            status: self.status,
            position_ms: self.current_position(now).min(t.duration_ms),
            duration_ms: t.duration_ms,
            position_at_ms: now,
            caps: MediaCaps {
                can_seek: true,
                can_next: true,
                can_previous: true,
                can_play_pause: true,
            },
            palette: Palette {
                primary: t.primary.into(),
                secondary: t.secondary.into(),
            },
            artwork_url: None,
        })
    }

    fn anchor(&mut self, now: u64) {
        self.position_ms = self.current_position(now);
        self.position_at_ms = now;
    }

    fn change_track(&mut self, forward: bool, now: u64) {
        let n = TRACKS.len();
        self.track_idx = if forward {
            (self.track_idx + 1) % n
        } else {
            (self.track_idx + n - 1) % n
        };
        self.position_ms = 0;
        self.position_at_ms = now;
    }

    pub fn control(
        &mut self,
        cmd: MediaCommand,
        now: u64,
    ) -> Result<Vec<WorldEvent>, PlatformError> {
        self.anchor(now);
        match cmd {
            MediaCommand::Play => self.status = PlaybackStatus::Playing,
            MediaCommand::Pause => self.status = PlaybackStatus::Paused,
            MediaCommand::TogglePlayPause => {
                self.status = if self.status == PlaybackStatus::Playing {
                    PlaybackStatus::Paused
                } else {
                    PlaybackStatus::Playing
                }
            }
            MediaCommand::Next => self.change_track(true, now),
            MediaCommand::Previous => {
                // Gerçek oynatıcılar gibi: 3 sn'den sonra önce parçanın başına döner.
                if self.position_ms > 3 * SEC {
                    self.position_ms = 0;
                } else {
                    self.change_track(false, now);
                }
            }
            MediaCommand::SeekTo { position_ms } => {
                let dur = self.track().duration_ms;
                if position_ms > dur {
                    return Err(PlatformError::InvalidArgument(format!(
                        "konum {position_ms} ms, süre {dur} ms"
                    )));
                }
                self.position_ms = position_ms;
            }
        }
        Ok(vec![WorldEvent::Media(self.media_snapshot(now))])
    }

    // ───────────── Ses ve mikrofon ─────────────

    pub fn volume(&self) -> VolumeState {
        self.volume
    }

    pub fn outputs(&self) -> Vec<AudioDevice> {
        self.outputs.clone()
    }

    pub fn set_volume(&mut self, level: f32) -> Result<WorldEvent, PlatformError> {
        if !level.is_finite() {
            return Err(PlatformError::InvalidArgument(
                "ses seviyesi sayı değil".into(),
            ));
        }
        self.volume.level = level.clamp(0.0, 1.0);
        Ok(WorldEvent::Audio(AudioEvent::Volume(self.volume)))
    }

    pub fn set_volume_muted(&mut self, muted: bool) -> WorldEvent {
        self.volume.muted = muted;
        WorldEvent::Audio(AudioEvent::Volume(self.volume))
    }

    pub fn set_default_output(&mut self, id: &str) -> Result<WorldEvent, PlatformError> {
        if !self.outputs.iter().any(|d| d.id == id) {
            return Err(PlatformError::DeviceNotFound(id.into()));
        }
        for d in &mut self.outputs {
            d.is_default = d.id == id;
        }
        Ok(WorldEvent::Audio(AudioEvent::Devices(self.outputs.clone())))
    }

    pub fn mic(&self) -> MicState {
        self.mic.clone()
    }

    pub fn set_mic_muted(&mut self, muted: bool) -> WorldEvent {
        self.mic.muted = muted;
        WorldEvent::Mic(self.mic.clone())
    }

    pub fn privacy(&self) -> PrivacyState {
        self.privacy.clone()
    }

    pub fn power(&self) -> PowerState {
        self.power
    }

    // ───────────── Senaryo zaman çizelgesi ─────────────

    fn compute_privacy(&self, now: u64) -> PrivacyState {
        let t = self.elapsed(now);
        let mut p = PrivacyState::default();
        if self.p.meeting {
            let c = t % (150 * SEC);
            if (10 * SEC..130 * SEC).contains(&c) {
                p.mic_in_use.push("Microsoft Teams".into());
            }
            if (20 * SEC..130 * SEC).contains(&c) {
                p.camera_in_use.push("Microsoft Teams".into());
            }
        } else if self.scenario == MockScenario::Busy {
            let c = t % (180 * SEC);
            if (40 * SEC..70 * SEC).contains(&c) {
                p.mic_in_use.push("Discord".into());
            }
        }
        p
    }

    fn compute_ai_active(&self, now: u64) -> bool {
        match self.scenario {
            MockScenario::Calm => self.elapsed(now) % (180 * SEC) < 60 * SEC,
            MockScenario::Meeting => false,
            MockScenario::Busy | MockScenario::LimitWarning | MockScenario::ScreenshotDemo => true,
        }
    }

    pub fn ai_update(&self, now: u64) -> AiUpdate {
        let secs = now.saturating_sub(self.ai_window_start) as f32 / 1000.0;
        let pct = if self.p.frozen {
            self.ai_base_pct
        } else {
            (self.ai_base_pct + secs * self.p.ai_pct_per_sec).min(100.0)
        };
        let weekly_pct = (pct * 0.38 + 9.0).min(100.0);
        // Demo token sayıları yüzdeyle birlikte büyür (2 milyon tokenlık bir blok varsayımı).
        let billable = (f64::from(pct) * 20_000.0) as u64;
        let tokens = TokenCounts {
            input: billable / 5,
            output: billable * 3 / 5,
            cache_creation: billable / 5,
            cache_read: billable * 4,
        };
        let mut session = AiUsage::new(
            CLAUDE_PROVIDER,
            UsageWindowKind::Session5h,
            DataSource::Mock,
            Confidence::Exact,
            now,
        );
        session.used_pct = Some(pct);
        session.resets_at_ms = Some(self.ai_resets_at);
        session.tokens = Some(tokens);
        let mut weekly = AiUsage::new(
            CLAUDE_PROVIDER,
            UsageWindowKind::Weekly,
            DataSource::Mock,
            Confidence::Exact,
            now,
        );
        weekly.used_pct = Some(weekly_pct);
        weekly.resets_at_ms = Some(self.ai_window_start + 4 * 24 * 60 * MIN);
        let block_start = self.ai_resets_at.saturating_sub(5 * 60 * MIN);
        AiUpdate {
            active: self.ai_active,
            readings: vec![session, weekly],
            cli: Some(CliSession {
                block_started_at_ms: block_start,
                resets_at_ms: self.ai_resets_at,
                last_activity_ms: if self.ai_active { now } else { block_start },
                tokens,
                messages: (pct * 2.0) as u32 + 1,
                model: Some("claude-demo-model".into()),
            }),
            plan: Some("Demo".into()),
            sources: vec![AiSourceStatus {
                source: DataSource::Mock,
                enabled: true,
                last_ok_ms: Some(now),
                error: None,
            }],
            cli_status: Some(CliStatus {
                phase: if self.ai_active {
                    SessionPhase::Working
                } else {
                    SessionPhase::Done
                },
                project: Some("cova-app".into()),
                since_ms: now,
            }),
        }
    }

    fn compute_telemetry(&mut self, now: u64) -> TelemetrySample {
        let t = self.elapsed(now);
        let ts = t as f32 / 1000.0;
        let spiking = self
            .p
            .cpu_spikes
            .is_some_and(|(first, period, len)| t >= first && (t - first) % period < len);
        let cpu = if spiking {
            92.0 + self.rng.noise(3.0)
        } else if self.p.frozen {
            self.p.cpu_base
        } else {
            self.p.cpu_base + 6.0 * (TAU * ts / 40.0).sin() + self.rng.noise(3.0)
        };
        let ram = 7_200.0 + 420.0 * (TAU * ts / 300.0).sin();
        let rx = if spiking {
            4_200_000.0
        } else {
            120_000.0 + self.rng.noise(60_000.0)
        };
        TelemetrySample {
            cpu_pct: cpu.clamp(0.0, 100.0),
            ram_used_mb: ram.max(0.0) as u64,
            ram_total_mb: 16_384,
            net_rx_bps: rx.max(0.0) as u64,
            net_tx_bps: (18_000.0 + self.rng.noise(8_000.0)).max(0.0) as u64,
        }
    }

    /// Dünyayı `now` anına ilerletir.
    pub fn step(&mut self, now: u64) -> Vec<WorldEvent> {
        let mut out = Vec::new();

        // Medya: parça bitince sonrakine geç.
        if self.status == PlaybackStatus::Playing
            && self.current_position(now) >= self.track().duration_ms
        {
            self.change_track(true, now);
            out.push(WorldEvent::Media(self.media_snapshot(now)));
        }

        // Telemetri: saniyede bir.
        if self
            .last_telemetry
            .is_none_or(|last| now.saturating_sub(last) >= TELEMETRY_EVERY)
        {
            self.last_telemetry = Some(now);
            self.telemetry = self.compute_telemetry(now);
            out.push(WorldEvent::Telemetry(self.telemetry));
        }

        // AI: pencere sıfırlama, etkinlik ve 5 sn'de bir okuma.
        let mut ai_changed = false;
        if now >= self.ai_resets_at && !self.p.frozen {
            self.ai_window_start = now;
            self.ai_resets_at = now + 5 * 60 * MIN;
            self.ai_base_pct = 0.0;
            ai_changed = true;
        }
        let active = self.compute_ai_active(now);
        if active != self.ai_active {
            self.ai_active = active;
            ai_changed = true;
        }
        if ai_changed
            || self
                .last_ai_emit
                .is_none_or(|last| now.saturating_sub(last) >= AI_EVERY)
        {
            self.last_ai_emit = Some(now);
            out.push(WorldEvent::Ai(self.ai_update(now)));
        }

        // Gizlilik.
        let privacy = self.compute_privacy(now);
        if privacy != self.privacy {
            self.privacy = privacy.clone();
            out.push(WorldEvent::Privacy(privacy));
        }

        // Batarya: deşarjda 20 sn'de %1 düşer, %15'te şarja girer, %80'de tekrar deşarj.
        if self.power.has_battery && !self.p.frozen {
            let interval = if self.power.charging {
                10 * SEC
            } else {
                20 * SEC
            };
            if now.saturating_sub(self.last_power_step) >= interval {
                self.last_power_step = now;
                if let Some(pct) = self.power.percent {
                    let next = if self.power.charging {
                        pct.saturating_add(1).min(100)
                    } else {
                        pct.saturating_sub(1)
                    };
                    let charging = match (self.power.charging, next) {
                        (false, n) if n <= 15 => true,
                        (true, n) if n >= 80 && self.p.battery.is_some_and(|(_, c)| !c) => false,
                        (c, _) => c,
                    };
                    self.power.percent = Some(next);
                    self.power.charging = charging;
                    out.push(WorldEvent::Power(self.power));
                }
            }
        }

        // Bluetooth: 20 sn sonra bağlanır, 2 dk'da bir bağlan/ayrıl.
        if self.p.bluetooth && now >= self.next_bt_toggle {
            self.bt_connected = !self.bt_connected;
            self.next_bt_toggle = now + 2 * MIN;
            let name = "Kablosuz Kulaklık".to_string();
            out.push(WorldEvent::Bluetooth(if self.bt_connected {
                BluetoothEvent::Connected {
                    name,
                    battery: Some(72),
                }
            } else {
                BluetoothEvent::Disconnected { name }
            }));
        }

        out
    }
}

/// Aşama 2: AI Kullanım Paneli için 45 günlük demo geçmişi (sabit tohumlu).
#[must_use]
pub fn demo_history(now: u64) -> cova_core::ai::history::UsageHistoryView {
    use cova_core::ai::history::UsageHistory;
    use cova_core::ai::jsonl::UsageEntry;
    let mut h = UsageHistory::new();
    let projects = ["cova-app", "ogrenciye-mobil", "notlar"];
    let models = ["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"];
    let hour = 60 * MIN;
    let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
    for d in 0..45u64 {
        for slot in 0..6u64 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            // Hafta sonları daha sakin.
            if (d % 7 >= 5) && !seed.is_multiple_of(3) {
                continue;
            }
            let ts = now.saturating_sub(d * 24 * hour + slot * 2 * hour + seed % hour);
            let scale = 1 + seed % 9;
            let i = usize::try_from(seed % 3).unwrap_or(0);
            let j = usize::try_from((seed >> 8) % 3).unwrap_or(0);
            h.add(&UsageEntry {
                ts_ms: ts,
                session_id: None,
                model: Some(models[j].into()),
                project: Some(projects[i].into()),
                tokens: TokenCounts {
                    input: 4_000 * scale,
                    output: 1_500 * scale,
                    cache_creation: 9_000 * scale,
                    cache_read: 60_000 * scale,
                },
            });
        }
    }
    h.view(now, 12)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(w: &mut World, from: u64, to: u64) -> Vec<WorldEvent> {
        let mut all = Vec::new();
        let mut t = from;
        while t <= to {
            all.extend(w.step(t));
            t += 250;
        }
        all
    }

    #[test]
    fn same_seed_same_story() {
        let mut a = World::new(MockScenario::Busy, 0, 42);
        let mut b = World::new(MockScenario::Busy, 0, 42);
        assert_eq!(run(&mut a, 0, 120_000), run(&mut b, 0, 120_000));
    }

    #[test]
    fn media_advances_to_next_track_at_end() {
        let mut w = World::new(MockScenario::Calm, 0, 1);
        let first = w.media_snapshot(0).map(|m| m.title);
        let dur = TRACKS[0].duration_ms;
        let events = run(&mut w, 0, dur);
        assert!(events.iter().any(|e| matches!(e, WorldEvent::Media(_))));
        assert_ne!(w.media_snapshot(dur).map(|m| m.title), first);
    }

    #[test]
    fn media_commands_work() {
        let mut w = World::new(MockScenario::Calm, 0, 1);
        w.control(MediaCommand::TogglePlayPause, 1_000).unwrap();
        assert_eq!(
            w.media_snapshot(1_000).map(|m| m.status),
            Some(PlaybackStatus::Paused)
        );
        let pos = w.media_snapshot(10_000).map(|m| m.position_ms);
        assert_eq!(pos, Some(38_000), "duraklatıldıktan sonra konum ilerlemez");
        w.control(MediaCommand::SeekTo { position_ms: 5_000 }, 10_000)
            .unwrap();
        assert_eq!(w.media_snapshot(10_000).map(|m| m.position_ms), Some(5_000));
        assert!(
            w.control(
                MediaCommand::SeekTo {
                    position_ms: u64::MAX
                },
                10_000
            )
            .is_err()
        );
        w.control(MediaCommand::Next, 11_000).unwrap();
        assert_eq!(w.track_idx, 1);
        w.control(MediaCommand::Previous, 11_500).unwrap();
        assert_eq!(w.track_idx, 0, "3 sn'den önce geri: önceki parça");
    }

    #[test]
    fn limit_warning_crosses_thresholds() {
        let mut w = World::new(MockScenario::LimitWarning, 0, 3);
        let pct_at = |w: &World, t| w.ai_update(t).readings[0].used_pct.unwrap_or(0.0);
        assert!(pct_at(&w, 0) < 80.0);
        assert!(pct_at(&w, 20_000) >= 80.0);
        assert!(pct_at(&w, 120_000) >= 95.0);
        assert!(pct_at(&w, 10 * 60 * 1000) <= 100.0);
        // Sıfırlama zamanı gelince pencere yeniden başlar.
        let events = w.step(40 * MIN + 1);
        assert!(events.iter().any(|e| matches!(e, WorldEvent::Ai(_))));
        assert!(pct_at(&w, 40 * MIN + 1) < 1.0);
    }

    #[test]
    fn busy_has_cpu_spike_bluetooth_and_battery_warning_path() {
        let mut w = World::new(MockScenario::Busy, 0, 9);
        let events = run(&mut w, 0, 200_000);
        let max_cpu = events
            .iter()
            .filter_map(|e| match e {
                WorldEvent::Telemetry(t) => Some(t.cpu_pct),
                _ => None,
            })
            .fold(0.0_f32, f32::max);
        assert!(max_cpu >= 85.0);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, WorldEvent::Bluetooth(BluetoothEvent::Connected { .. })))
        );
        let min_battery = events
            .iter()
            .filter_map(|e| match e {
                WorldEvent::Power(p) => p.percent,
                _ => None,
            })
            .min();
        assert!(min_battery.is_some_and(|p| p < 20));
    }

    #[test]
    fn meeting_turns_mic_and_camera_on() {
        let mut w = World::new(MockScenario::Meeting, 0, 1);
        assert!(w.privacy().mic_in_use.is_empty());
        run(&mut w, 0, 25_000);
        assert!(!w.privacy().mic_in_use.is_empty());
        assert!(!w.privacy().camera_in_use.is_empty());
        run(&mut w, 25_250, 140_000);
        assert!(w.privacy().mic_in_use.is_empty());
    }

    #[test]
    fn screenshot_demo_is_frozen() {
        let mut w = World::new(MockScenario::ScreenshotDemo, 0, 1);
        let a = w.ai_update(0).readings[0].used_pct;
        run(&mut w, 0, 60_000);
        assert_eq!(w.ai_update(60_000).readings[0].used_pct, a);
        assert_eq!(
            w.media_snapshot(0).map(|m| m.position_ms),
            w.media_snapshot(60_000).map(|m| m.position_ms)
        );
    }

    #[test]
    fn audio_and_mic_setters() {
        let mut w = World::new(MockScenario::Calm, 0, 1);
        assert!(w.set_volume(f32::NAN).is_err());
        w.set_volume(2.0).unwrap();
        assert_eq!(w.volume().level, 1.0);
        assert!(w.set_default_output("yok").is_err());
        w.set_default_output("mock-headphones").unwrap();
        assert!(
            w.outputs()
                .iter()
                .any(|d| d.id == "mock-headphones" && d.is_default)
        );
        w.set_mic_muted(true);
        assert!(w.mic().muted);
    }
}
