//! Aktivite hakemi: Compact modda hangi iki şeyin görüneceğine karar verir
//! (ARCHITECTURE.md §6.3).

use std::collections::VecDeque;

use crate::model::{
    Activity, ActivityKind, AiState, AlertLevel, BluetoothEvent, CompactLayout, EpochMs,
    MediaSnapshot, ModuleId, Notification, NotificationKind, PlaybackStatus, PowerState,
    PrivacyDot, PrivacyState, TelemetrySample, Urgency,
};
use crate::settings::ModuleConfig;

/// Geçici bildirimlerin ekranda kalma süresi.
pub const NOTIFICATION_MS: u64 = 4_000;
/// CPU eşiğinin bu kadar süre aşılması gerekir.
pub const CPU_SUSTAIN_MS: u64 = 10_000;
/// Kuyrukta en fazla bu kadar bildirim tutulur; fazlası en eskiden atılır.
const MAX_QUEUED_NOTIFICATIONS: usize = 8;

/// Hakemin ayarlardan okuduğu eşikler.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArbiterThresholds {
    pub cpu_warn_pct: f32,
    pub battery_warn_pct: u8,
}

impl Default for ArbiterThresholds {
    fn default() -> Self {
        Self {
            cpu_warn_pct: 85.0,
            battery_warn_pct: 20,
        }
    }
}

/// Adanın Compact görünümünü besleyen girdilerin tümü.
#[derive(Debug, Clone)]
pub struct IslandModel {
    modules: Vec<ModuleConfig>,
    thresholds: ArbiterThresholds,
    media: Option<MediaSnapshot>,
    ai: Option<AiState>,
    cpu_high_since: Option<EpochMs>,
    privacy: PrivacyState,
    battery_warned: bool,
    notifications: VecDeque<Notification>,
    /// Ön sıradaki bildirimin gerçek bitiş zamanı (kuyrukta beklerken süre işlemez).
    shown_until: Option<EpochMs>,
    next_id: u64,
}

impl IslandModel {
    pub fn new(modules: Vec<ModuleConfig>, thresholds: ArbiterThresholds) -> Self {
        Self {
            modules,
            thresholds,
            media: None,
            ai: None,
            cpu_high_since: None,
            privacy: PrivacyState::default(),
            battery_warned: false,
            notifications: VecDeque::new(),
            shown_until: None,
            next_id: 1,
        }
    }

    pub fn set_modules(&mut self, modules: Vec<ModuleConfig>) {
        self.modules = modules;
    }

    pub fn set_thresholds(&mut self, t: ArbiterThresholds) {
        self.thresholds = t;
    }

    pub fn set_media(&mut self, media: Option<MediaSnapshot>) {
        self.media = media;
    }

    pub fn set_ai(&mut self, ai: AiState) {
        self.ai = Some(ai);
    }

    pub fn set_privacy(&mut self, privacy: PrivacyState) {
        self.privacy = privacy;
    }

    pub fn on_telemetry(&mut self, sample: &TelemetrySample, now: EpochMs) {
        if sample.cpu_pct >= self.thresholds.cpu_warn_pct {
            self.cpu_high_since.get_or_insert(now);
        } else {
            self.cpu_high_since = None;
        }
    }

    pub fn on_power(&mut self, power: &PowerState, now: EpochMs) {
        let Some(pct) = power.percent.filter(|_| power.has_battery) else {
            return;
        };
        if power.charging || pct > self.thresholds.battery_warn_pct {
            self.battery_warned = false;
            return;
        }
        if !self.battery_warned {
            self.battery_warned = true;
            self.push(NotificationKind::BatteryLow { percent: pct }, now);
        }
    }

    pub fn on_bluetooth(&mut self, event: &BluetoothEvent, now: EpochMs) {
        if !self.enabled(ModuleId::System) {
            return;
        }
        let kind = match event {
            BluetoothEvent::Connected { name, battery } => NotificationKind::BluetoothConnected {
                name: name.clone(),
                battery: *battery,
            },
            BluetoothEvent::Disconnected { name } => {
                NotificationKind::BluetoothDisconnected { name: name.clone() }
            }
        };
        self.push(kind, now);
    }

    /// Dışarıdan gelen geçici bildirim (ör. Pomodoro bitti). Diğerleri gibi 4 sn
    /// gösterilir ve sıraya girer.
    pub fn notify(&mut self, kind: NotificationKind, now: EpochMs) {
        self.push(kind, now);
    }

    fn push(&mut self, kind: NotificationKind, now: EpochMs) {
        if self.notifications.len() >= MAX_QUEUED_NOTIFICATIONS {
            self.notifications.pop_front();
            self.shown_until = None;
        }
        let id = self.next_id;
        self.next_id += 1;
        self.notifications.push_back(Notification {
            id,
            kind,
            expires_at_ms: now + NOTIFICATION_MS,
        });
        self.expire(now);
    }

    /// Süresi dolan bildirimleri atar; sıradakinin süresini şimdi başlatır.
    fn expire(&mut self, now: EpochMs) {
        loop {
            match (self.notifications.front_mut(), self.shown_until) {
                (None, _) => {
                    self.shown_until = None;
                    return;
                }
                (Some(front), None) => {
                    let until = now + NOTIFICATION_MS;
                    front.expires_at_ms = until;
                    self.shown_until = Some(until);
                    return;
                }
                (Some(_), Some(until)) if now >= until => {
                    self.notifications.pop_front();
                    self.shown_until = None;
                }
                (Some(_), Some(_)) => return,
            }
        }
    }

    /// Hakemin yeniden çalışması gereken bir sonraki an (bildirim bitişi, CPU eşiği).
    pub fn next_deadline(&self) -> Option<EpochMs> {
        let cpu = self.cpu_high_since.map(|s| s + CPU_SUSTAIN_MS);
        match (self.shown_until, cpu) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    fn enabled(&self, id: ModuleId) -> bool {
        self.modules.iter().any(|m| m.id == id && m.enabled)
    }

    fn priority(&self, id: ModuleId) -> u8 {
        self.modules
            .iter()
            .find(|m| m.id == id)
            .map(|m| m.priority)
            .unwrap_or(u8::MAX)
    }

    fn candidates(&self, now: EpochMs) -> Vec<Activity> {
        let mut out = Vec::new();
        if self.enabled(ModuleId::Media)
            && self
                .media
                .as_ref()
                .is_some_and(|m| m.status == PlaybackStatus::Playing)
        {
            out.push(Activity {
                module: ModuleId::Media,
                kind: ActivityKind::MediaPlaying,
                urgency: Urgency::Normal,
            });
        }
        if self.enabled(ModuleId::Ai)
            && let Some(ai) = &self.ai
        {
            let urgency = match ai.alert {
                AlertLevel::Red => Some(Urgency::Critical),
                AlertLevel::Amber => Some(Urgency::Elevated),
                AlertLevel::None if ai.active => Some(Urgency::Normal),
                AlertLevel::None => None,
            };
            if let Some(urgency) = urgency {
                let has_pct = ai.usages.iter().any(|u| u.used_pct.is_some());
                out.push(Activity {
                    module: ModuleId::Ai,
                    kind: if has_pct {
                        ActivityKind::AiUsage
                    } else {
                        ActivityKind::AiActive
                    },
                    urgency,
                });
            }
        }
        if self.enabled(ModuleId::System)
            && self
                .cpu_high_since
                .is_some_and(|since| now.saturating_sub(since) >= CPU_SUSTAIN_MS)
        {
            out.push(Activity {
                module: ModuleId::System,
                kind: ActivityKind::CpuHigh,
                urgency: Urgency::Elevated,
            });
        }
        out
    }

    /// Hakem kararı. `now` ile süresi dolan bildirimler de temizlenir.
    pub fn layout(&mut self, now: EpochMs) -> CompactLayout {
        self.expire(now);
        let mut cands = self.candidates(now);
        cands.sort_by(|a, b| {
            b.urgency
                .cmp(&a.urgency)
                .then_with(|| self.priority(a.module).cmp(&self.priority(b.module)))
        });
        cands.truncate(2);

        // Medya kapağı her zaman solda durur; diğerleri sağa yerleşir.
        let (leading, trailing) = match cands.as_slice() {
            [] => (None, None),
            [one] if one.module == ModuleId::Media => (Some(*one), None),
            [one] => (None, Some(*one)),
            [a, b] if b.module == ModuleId::Media => (Some(*b), Some(*a)),
            [a, b, ..] => (Some(*a), Some(*b)),
        };

        CompactLayout {
            leading,
            trailing,
            // Gizlilik noktası modül ayarlarından bağımsız olarak her zaman görünür.
            privacy: PrivacyDot {
                mic: !self.privacy.mic_in_use.is_empty(),
                camera: !self.privacy.camera_in_use.is_empty(),
            },
            notification: self.notifications.front().cloned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AiUsage, Confidence, DataSource, MediaCaps, Palette, UsageWindowKind};
    use crate::settings::default_modules;

    fn media(status: PlaybackStatus) -> MediaSnapshot {
        MediaSnapshot {
            session_id: "s".into(),
            title: "t".into(),
            artist: "a".into(),
            album: None,
            source_app: "Mock".into(),
            status,
            position_ms: 0,
            duration_ms: 1000,
            position_at_ms: 0,
            caps: MediaCaps {
                can_seek: true,
                can_next: true,
                can_previous: true,
                can_play_pause: true,
            },
            palette: Palette {
                primary: "#112233".into(),
                secondary: "#445566".into(),
            },
            artwork_url: None,
        }
    }

    fn ai(alert: AlertLevel, active: bool) -> AiState {
        let mut usage = AiUsage::new(
            "claude",
            UsageWindowKind::Session5h,
            DataSource::Mock,
            Confidence::Estimated,
            0,
        );
        usage.used_pct = Some(50.0);
        AiState {
            active,
            alert,
            usages: vec![usage],
            cli: None,
            plan: None,
            sources: Vec::new(),
            budget: None,
            cli_status: None,
        }
    }

    fn model() -> IslandModel {
        IslandModel::new(default_modules(), ArbiterThresholds::default())
    }

    #[test]
    fn empty_model_has_no_content() {
        assert!(!model().layout(0).has_content());
    }

    #[test]
    fn media_goes_leading_even_when_less_urgent() {
        let mut m = model();
        m.set_media(Some(media(PlaybackStatus::Playing)));
        m.set_ai(ai(AlertLevel::Red, true));
        let l = m.layout(0);
        assert_eq!(l.leading.map(|a| a.module), Some(ModuleId::Media));
        assert_eq!(l.trailing.map(|a| a.urgency), Some(Urgency::Critical));
    }

    #[test]
    fn paused_media_is_not_an_activity() {
        let mut m = model();
        m.set_media(Some(media(PlaybackStatus::Paused)));
        assert!(!m.layout(0).has_content());
    }

    #[test]
    fn disabled_module_is_skipped() {
        let mut mods = default_modules();
        for m in &mut mods {
            if m.id == ModuleId::Media {
                m.enabled = false;
            }
        }
        let mut m = IslandModel::new(mods, ArbiterThresholds::default());
        m.set_media(Some(media(PlaybackStatus::Playing)));
        assert!(m.layout(0).leading.is_none());
    }

    #[test]
    fn cpu_needs_sustained_load() {
        let mut m = model();
        let hot = TelemetrySample {
            cpu_pct: 92.0,
            ram_used_mb: 1,
            ram_total_mb: 2,
            net_rx_bps: 0,
            net_tx_bps: 0,
        };
        m.on_telemetry(&hot, 1_000);
        assert!(!m.layout(5_000).has_content());
        assert_eq!(m.next_deadline(), Some(11_000));
        m.on_telemetry(&hot, 11_000);
        assert_eq!(
            m.layout(11_000).trailing.map(|a| a.kind),
            Some(ActivityKind::CpuHigh)
        );
        let cool = TelemetrySample {
            cpu_pct: 10.0,
            ..hot
        };
        m.on_telemetry(&cool, 12_000);
        assert!(!m.layout(12_000).has_content());
    }

    #[test]
    fn three_candidates_keep_two_most_urgent() {
        let mut m = model();
        m.set_media(Some(media(PlaybackStatus::Playing)));
        m.set_ai(ai(AlertLevel::Amber, true));
        let hot = TelemetrySample {
            cpu_pct: 99.0,
            ram_used_mb: 1,
            ram_total_mb: 2,
            net_rx_bps: 0,
            net_tx_bps: 0,
        };
        m.on_telemetry(&hot, 0);
        let l = m.layout(CPU_SUSTAIN_MS);
        // AI ve CPU ikisi de Elevated; varsayılan öncelikte AI önde. Medya Normal → dışarıda.
        assert_eq!(l.leading.map(|a| a.module), Some(ModuleId::Ai));
        assert_eq!(l.trailing.map(|a| a.module), Some(ModuleId::System));
    }

    #[test]
    fn notifications_show_one_at_a_time_for_four_seconds() {
        let mut m = model();
        m.on_bluetooth(
            &BluetoothEvent::Connected {
                name: "Kulaklık".into(),
                battery: Some(80),
            },
            0,
        );
        m.on_bluetooth(
            &BluetoothEvent::Disconnected {
                name: "Fare".into(),
            },
            100,
        );
        let first = m.layout(100).notification.expect("first");
        assert_eq!(first.expires_at_ms, NOTIFICATION_MS);
        let second = m.layout(NOTIFICATION_MS).notification.expect("second");
        assert!(matches!(
            second.kind,
            NotificationKind::BluetoothDisconnected { .. }
        ));
        assert_eq!(second.expires_at_ms, 2 * NOTIFICATION_MS);
        assert!(m.layout(2 * NOTIFICATION_MS).notification.is_none());
        assert_eq!(m.next_deadline(), None);
    }

    #[test]
    fn battery_warns_once_per_discharge() {
        let mut m = model();
        let low = PowerState {
            has_battery: true,
            percent: Some(19),
            charging: false,
        };
        m.on_power(&low, 0);
        m.on_power(
            &PowerState {
                percent: Some(18),
                ..low
            },
            10,
        );
        let l = m.layout(10);
        assert!(matches!(
            l.notification.map(|n| n.kind),
            Some(NotificationKind::BatteryLow { percent: 19 })
        ));
        assert_eq!(m.notifications.len(), 1);
        m.on_power(
            &PowerState {
                charging: true,
                ..low
            },
            20,
        );
        m.on_power(&low, 30_000);
        assert_eq!(
            m.notifications.len(),
            1,
            "şarj sonrası yeni döngü yeni uyarı"
        );
    }

    #[test]
    fn privacy_dot_ignores_module_settings() {
        let mut m = IslandModel::new(Vec::new(), ArbiterThresholds::default());
        m.set_privacy(PrivacyState {
            mic_in_use: vec!["Teams".into()],
            camera_in_use: vec![],
        });
        let l = m.layout(0);
        assert!(l.privacy.mic);
        assert!(l.has_content());
    }

    #[test]
    fn inactive_ai_without_alert_is_hidden() {
        let mut m = model();
        m.set_ai(ai(AlertLevel::None, false));
        assert!(!m.layout(0).has_content());
        m.set_ai(ai(AlertLevel::None, true));
        assert_eq!(
            m.layout(0).trailing.map(|a| a.kind),
            Some(ActivityKind::AiUsage)
        );
    }
}
