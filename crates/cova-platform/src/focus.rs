//! Odak/Pomodoro motoru (Modül E).
//!
//! Durum makinesi `cova_core::focus::FocusTimer` içindedir. Bu motor onu
//! `tokio::time` ile sürer: çalışırken her tam saniyede bir (ve bitiş anında) uyanır,
//! duruyorken yalnızca komut gelince uyanır. Zaman `tokio::time::Instant` ile ölçülür;
//! ada gizli olsa da, arayüz hiç çizilmese de sayım doğru kalır.

use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use tokio::sync::{Notify, broadcast};
use tokio::time::Instant;

use cova_core::focus::{FocusCommand, FocusFinished, FocusState, FocusTimer};
use cova_core::settings::FocusSettings;

const CHANNEL: usize = 16;
/// Bir saniye sınırına çok yakınsa iki kez uyanmamak için alt sınır.
const MIN_SLEEP_MS: u64 = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FocusEvent {
    State(FocusState),
    Finished(FocusFinished),
}

#[derive(Debug)]
pub struct FocusEngine {
    timer: Mutex<FocusTimer>,
    settings: Mutex<FocusSettings>,
    origin: Instant,
    tx: broadcast::Sender<FocusEvent>,
    wake: Notify,
}

impl FocusEngine {
    pub fn new(settings: FocusSettings) -> Arc<Self> {
        Arc::new(Self {
            timer: Mutex::new(FocusTimer::new()),
            settings: Mutex::new(settings),
            origin: Instant::now(),
            tx: broadcast::channel(CHANNEL).0,
            wake: Notify::new(),
        })
    }

    fn now(&self) -> u64 {
        u64::try_from(self.origin.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    pub fn subscribe(&self) -> broadcast::Receiver<FocusEvent> {
        self.tx.subscribe()
    }

    pub fn set_settings(&self, settings: FocusSettings) {
        *self.settings.lock() = settings;
    }

    pub fn state(&self) -> FocusState {
        self.timer.lock().state(self.now())
    }

    /// Komutu uygular, yeni durumu yayınlar ve döngüyü uyandırır.
    pub fn command(&self, cmd: FocusCommand) -> FocusState {
        let now = self.now();
        let state = {
            let mut t = self.timer.lock();
            match cmd {
                FocusCommand::Start { preset } => {
                    let s = self.settings.lock().clone();
                    t.start(preset, s.custom_focus_min, s.custom_break_min, now);
                }
                FocusCommand::Pause => t.pause(now),
                FocusCommand::Resume => t.resume(now),
                FocusCommand::Stop => t.stop(),
                FocusCommand::Skip => t.skip(now),
            }
            t.state(now)
        };
        let _ = self.tx.send(FocusEvent::State(state.clone()));
        self.wake.notify_one();
        state
    }

    /// Bir sonraki uyanmaya kalan süre; çalışmıyorsa `None`.
    fn next_sleep(&self) -> Option<Duration> {
        let t = self.timer.lock();
        if !t.is_running() {
            return None;
        }
        let remaining = t.state(self.now()).remaining_ms;
        let to_second = match remaining % 1000 {
            0 => 1000,
            r => r,
        };
        Some(Duration::from_millis(
            to_second.min(remaining).max(MIN_SLEEP_MS),
        ))
    }

    fn step(&self) {
        let now = self.now();
        let sound = self.settings.lock().sound;
        let (finished, state, running) = {
            let mut t = self.timer.lock();
            let f = t.tick(now, sound);
            (f, t.state(now), t.is_running())
        };
        if let Some(f) = finished {
            let _ = self.tx.send(FocusEvent::Finished(f));
        }
        if running || state.remaining_ms == 0 {
            let _ = self.tx.send(FocusEvent::State(state));
        }
    }

    /// Uygulama boyunca çalışan döngü.
    pub async fn run(self: Arc<Self>) {
        loop {
            match self.next_sleep() {
                Some(d) => {
                    tokio::select! {
                        () = tokio::time::sleep(d) => self.step(),
                        () = self.wake.notified() => {}
                    }
                }
                None => self.wake.notified().await,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cova_core::focus::{FocusPhase, FocusPreset};

    async fn drain_until_finished(rx: &mut broadcast::Receiver<FocusEvent>) -> FocusFinished {
        loop {
            if let FocusEvent::Finished(f) = rx.recv().await.unwrap() {
                return f;
            }
        }
    }

    #[tokio::test(start_paused = true)]
    async fn counts_down_in_rust_and_moves_to_break() {
        let engine = FocusEngine::new(FocusSettings::default());
        let mut rx = engine.subscribe();
        tokio::spawn(engine.clone().run());
        let s = engine.command(FocusCommand::Start {
            preset: FocusPreset::Classic,
        });
        assert_eq!(s.phase, FocusPhase::Focus);
        assert_eq!(s.remaining_ms, 25 * 60_000);

        tokio::time::sleep(Duration::from_millis(10_500)).await;
        let mid = engine.state();
        assert_eq!(mid.remaining_ms, 25 * 60_000 - 10_500);

        let f = drain_until_finished(&mut rx).await;
        assert_eq!(f.phase, FocusPhase::Focus);
        assert_eq!(f.next, FocusPhase::Break);
        assert!(f.sound);
        let after = engine.state();
        assert_eq!(after.phase, FocusPhase::Break);
        assert_eq!(after.completed_focus, 1);
        assert!(after.remaining_ms <= 5 * 60_000);
    }

    #[tokio::test(start_paused = true)]
    async fn pause_freezes_and_resume_continues() {
        let settings = FocusSettings {
            custom_focus_min: 2,
            custom_break_min: 1,
            sound: false,
            ..FocusSettings::default()
        };
        let engine = FocusEngine::new(settings);
        tokio::spawn(engine.clone().run());
        engine.command(FocusCommand::Start {
            preset: FocusPreset::Custom,
        });
        tokio::time::sleep(Duration::from_secs(30)).await;
        let paused = engine.command(FocusCommand::Pause);
        assert!(paused.paused);
        tokio::time::sleep(Duration::from_secs(600)).await;
        assert_eq!(engine.state().remaining_ms, paused.remaining_ms);
        let mut rx = engine.subscribe();
        engine.command(FocusCommand::Resume);
        let f = drain_until_finished(&mut rx).await;
        assert!(!f.sound);
        assert_eq!(engine.state().phase, FocusPhase::Break);
        engine.command(FocusCommand::Skip);
        assert_eq!(engine.state().phase, FocusPhase::Idle);
    }

    #[tokio::test(start_paused = true)]
    async fn emits_state_every_second_while_running() {
        let engine = FocusEngine::new(FocusSettings::default());
        let mut rx = engine.subscribe();
        tokio::spawn(engine.clone().run());
        engine.command(FocusCommand::Start {
            preset: FocusPreset::Long,
        });
        let mut states = 0;
        let deadline = Instant::now() + Duration::from_millis(3_100);
        while Instant::now() < deadline {
            tokio::select! {
                Ok(FocusEvent::State(_)) = rx.recv() => states += 1,
                () = tokio::time::sleep_until(deadline) => break,
            }
        }
        // Başlatma + 3 saniye işareti.
        assert!((3..=5).contains(&states), "{states}");
        engine.command(FocusCommand::Stop);
        assert_eq!(engine.state().phase, FocusPhase::Idle);
    }
}
