//! Odak/Pomodoro zamanlayıcısının saf durum makinesi (Modül E).
//!
//! Zaman dışarıdan verilir (monoton milisaniye). Kalan süre her zaman
//! `bitiş - şimdi` olarak hesaplanır; böylece döngü geç uyansa da sayım kaymaz.
//! Platform katmanı (`cova-platform::focus`) bunu `tokio::time` ile saniyede bir
//! çalıştırır ve ada gizliyken de doğru sayar.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Özel sürelerde izin verilen aralık (dakika).
pub const MIN_MINUTES: u16 = 1;
pub const MAX_MINUTES: u16 = 180;

const MINUTE_MS: u64 = 60_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FocusPreset {
    /// 25 dk odak, 5 dk mola.
    #[default]
    Classic,
    /// 50 dk odak, 10 dk mola.
    Long,
    /// Ayarlardaki özel süreler.
    Custom,
}

impl FocusPreset {
    /// Ön ayarın (odak, mola) süreleri, dakika.
    pub fn minutes(self, custom_focus: u16, custom_break: u16) -> (u16, u16) {
        match self {
            Self::Classic => (25, 5),
            Self::Long => (50, 10),
            Self::Custom => (
                custom_focus.clamp(MIN_MINUTES, MAX_MINUTES),
                custom_break.clamp(MIN_MINUTES, MAX_MINUTES),
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FocusPhase {
    #[default]
    Idle,
    Focus,
    Break,
}

/// Arayüze giden anlık durum (`focus://state`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FocusState {
    pub phase: FocusPhase,
    pub paused: bool,
    pub preset: FocusPreset,
    #[ts(type = "number")]
    pub total_ms: u64,
    #[ts(type = "number")]
    pub remaining_ms: u64,
    /// Bu oturumda tamamlanan odak blokları.
    pub completed_focus: u32,
}

/// Süre dolduğunda yayılan olay (`focus://finished`); arayüz 4 sn'lik bildirim
/// kapsülü gösterir.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FocusFinished {
    /// Biten aşama.
    pub phase: FocusPhase,
    /// Sıradaki aşama (odak bitince mola başlar, mola bitince boşa döner).
    pub next: FocusPhase,
    /// Ayarlarda ses açıksa `true`.
    pub sound: bool,
    /// Biten aşamanın tam süresi (ms). Odak istatistiği bununla tutulur.
    #[ts(type = "number")]
    pub duration_ms: u64,
}

/// Arayüzden gelen komutlar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum FocusCommand {
    Start { preset: FocusPreset },
    Pause,
    Resume,
    Stop,
    Skip,
}

#[derive(Debug, Clone, Default)]
pub struct FocusTimer {
    phase: FocusPhase,
    preset: FocusPreset,
    focus_ms: u64,
    break_ms: u64,
    total_ms: u64,
    /// Çalışırken bitiş anı (monoton ms).
    deadline: Option<u64>,
    /// Duraklatılmışken kalan süre.
    paused_remaining: Option<u64>,
    completed_focus: u32,
}

impl FocusTimer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_running(&self) -> bool {
        self.deadline.is_some()
    }

    fn begin(&mut self, phase: FocusPhase, now: u64) {
        self.phase = phase;
        self.total_ms = match phase {
            FocusPhase::Focus => self.focus_ms,
            FocusPhase::Break => self.break_ms,
            FocusPhase::Idle => 0,
        };
        self.paused_remaining = None;
        self.deadline = (phase != FocusPhase::Idle).then_some(now + self.total_ms);
    }

    /// Yeni bir odak bloğu başlatır (çalışan bloğun yerine geçer).
    pub fn start(&mut self, preset: FocusPreset, custom_focus: u16, custom_break: u16, now: u64) {
        let (f, b) = preset.minutes(custom_focus, custom_break);
        self.preset = preset;
        self.focus_ms = u64::from(f) * MINUTE_MS;
        self.break_ms = u64::from(b) * MINUTE_MS;
        self.begin(FocusPhase::Focus, now);
    }

    pub fn pause(&mut self, now: u64) {
        if let Some(end) = self.deadline.take() {
            self.paused_remaining = Some(end.saturating_sub(now));
        }
    }

    pub fn resume(&mut self, now: u64) {
        if let Some(rest) = self.paused_remaining.take() {
            self.deadline = Some(now + rest);
        }
    }

    pub fn stop(&mut self) {
        self.phase = FocusPhase::Idle;
        self.total_ms = 0;
        self.deadline = None;
        self.paused_remaining = None;
    }

    /// Aşamayı bitmiş sayar ve sıradakine geçer; bildirim üretmez.
    pub fn skip(&mut self, now: u64) {
        match self.phase {
            FocusPhase::Focus => self.begin(FocusPhase::Break, now),
            FocusPhase::Break | FocusPhase::Idle => self.stop(),
        }
    }

    /// Zamanı ilerletir. Süre dolduysa sıradaki aşamaya geçer ve olayı döndürür.
    pub fn tick(&mut self, now: u64, sound: bool) -> Option<FocusFinished> {
        let end = self.deadline?;
        if now < end {
            return None;
        }
        let finished = self.phase;
        let duration_ms = self.total_ms;
        let next = match finished {
            FocusPhase::Focus => {
                self.completed_focus += 1;
                // Mola, odak bloğunun bittiği andan sayılır (döngü geç uyansa da).
                self.begin(FocusPhase::Break, end);
                FocusPhase::Break
            }
            FocusPhase::Break | FocusPhase::Idle => {
                self.stop();
                FocusPhase::Idle
            }
        };
        Some(FocusFinished {
            phase: finished,
            next,
            sound,
            duration_ms,
        })
    }

    pub fn state(&self, now: u64) -> FocusState {
        let remaining_ms = match (self.deadline, self.paused_remaining) {
            (Some(end), _) => end.saturating_sub(now),
            (None, Some(rest)) => rest,
            (None, None) => 0,
        };
        FocusState {
            phase: self.phase,
            paused: self.paused_remaining.is_some(),
            preset: self.preset,
            total_ms: self.total_ms,
            remaining_ms,
            completed_focus: self.completed_focus,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: u64 = MINUTE_MS;

    #[test]
    fn presets_and_custom_bounds() {
        assert_eq!(FocusPreset::Classic.minutes(0, 0), (25, 5));
        assert_eq!(FocusPreset::Long.minutes(0, 0), (50, 10));
        assert_eq!(
            FocusPreset::Custom.minutes(0, 999),
            (MIN_MINUTES, MAX_MINUTES)
        );
    }

    #[test]
    fn focus_then_break_then_idle_without_drift() {
        let mut t = FocusTimer::new();
        t.start(FocusPreset::Classic, 0, 0, 1_000);
        assert_eq!(t.state(1_000).remaining_ms, 25 * M);
        assert_eq!(t.tick(1_000 + 25 * M - 1, true), None);
        // Döngü 3 sn geç uyanır: mola yine odağın bittiği andan sayılır.
        let late = 1_000 + 25 * M + 3_000;
        let ev = t.tick(late, true);
        assert_eq!(
            ev,
            Some(FocusFinished {
                phase: FocusPhase::Focus,
                next: FocusPhase::Break,
                sound: true,
                duration_ms: 25 * M,
            })
        );
        let s = t.state(late);
        assert_eq!(s.phase, FocusPhase::Break);
        assert_eq!(s.remaining_ms, 5 * M - 3_000);
        assert_eq!(s.completed_focus, 1);
        let ev = t.tick(1_000 + 30 * M, false);
        assert_eq!(ev.map(|e| e.next), Some(FocusPhase::Idle));
        assert_eq!(t.state(0).phase, FocusPhase::Idle);
        assert!(!t.is_running());
    }

    #[test]
    fn pause_freezes_and_resume_continues() {
        let mut t = FocusTimer::new();
        t.start(FocusPreset::Custom, 10, 2, 0);
        t.pause(4 * M);
        let paused = t.state(9 * M);
        assert!(paused.paused);
        assert_eq!(paused.remaining_ms, 6 * M, "duraklatılmışken sayım durur");
        assert_eq!(t.tick(20 * M, true), None);
        t.resume(20 * M);
        assert_eq!(t.state(21 * M).remaining_ms, 5 * M);
        assert!(t.tick(26 * M, true).is_some());
    }

    #[test]
    fn skip_and_stop() {
        let mut t = FocusTimer::new();
        t.start(FocusPreset::Long, 0, 0, 0);
        t.skip(M);
        let s = t.state(M);
        assert_eq!(s.phase, FocusPhase::Break);
        assert_eq!(s.total_ms, 10 * M);
        assert_eq!(s.completed_focus, 0, "atlanan blok tamamlanmış sayılmaz");
        t.skip(2 * M);
        assert_eq!(t.state(2 * M).phase, FocusPhase::Idle);
        t.start(FocusPreset::Classic, 0, 0, 0);
        t.stop();
        assert_eq!(
            t.state(0),
            FocusState {
                preset: FocusPreset::Classic,
                ..FocusState::default()
            }
        );
    }
}
