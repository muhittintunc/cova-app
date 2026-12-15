//! Ada penceresi: yerleşim ve tıklama geçişi döngüsü (ARCHITECTURE.md §7).
//!
//! Pencere sabit boyutlu ve saydamdır. Adanın kendisi pencerenin üst ortasında çizilir;
//! geri kalan alan tıklamaları alttaki uygulamalara geçirmelidir. İşletim sistemi
//! piksel bazlı geçiş sunmadığı için imleç konumu yoklanır ve imleç adanın üzerine
//! gelince pencere tıklanabilir yapılır (`PointerTracker`).
//!
//! Faz 2: pencere seçilen monitörün üst ortasına üst boşluk ve genişlik ölçeğiyle
//! yerleşir; DPI değişiminde (`WM_DPICHANGED` → `ScaleFactorChanged`) ve monitör
//! takılıp çıkarıldığında yeniden konumlanır. Tam ekran politikası adayı
//! bastırdığında imleç döngüsü pencereyi her zaman tıklama geçirir tutar.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use cova_core::island::{PointerSample, PointerTracker};
use cova_core::model::PointerState;
use cova_core::settings::{MonitorPref, Settings};
use cova_platform::WindowShell;
use cova_platform::mock::now_ms;
use parking_lot::Mutex;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, Monitor, PhysicalPosition, WebviewWindow, WindowEvent,
};

use crate::state::AppState;

pub const ISLAND_LABEL: &str = "island";
/// Pencerenin mantıksal boyutu. Ada en geniş hâlinde bunun içine sığar; gölge ve
/// yay animasyonunun taşması için pay bırakılmıştır.
pub const WINDOW_WIDTH: f64 = 760.0;
pub const WINDOW_HEIGHT: f64 = 420.0;
/// Pencerenin üst kenarındaki bu şerit, sürüklenen dosya için rafı tetikler.
pub const DROP_ZONE_HEIGHT: f64 = 56.0;

pub fn island(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(ISLAND_LABEL)
}

fn pick_monitor(app: &AppHandle, pref: &MonitorPref) -> Option<Monitor> {
    let primary = || app.primary_monitor().ok().flatten();
    match pref {
        MonitorPref::Primary => primary(),
        MonitorPref::UnderCursor => app
            .cursor_position()
            .ok()
            .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten())
            .or_else(primary),
        MonitorPref::Specific { name } => app
            .available_monitors()
            .ok()
            .and_then(|ms| ms.into_iter().find(|m| m.name().is_some_and(|n| n == name)))
            .or_else(primary),
    }
}

/// Genişlik ölçeğine göre pencerenin mantıksal boyutu. Ada en büyük hâlinde
/// (ölçek 1.4) de pencereye sığsın diye pencere ölçekle birlikte büyür; küçültmede
/// pencere temel boyutta kalır.
pub fn window_size(width_scale: f32) -> (f64, f64) {
    let factor = f64::from(width_scale).max(1.0);
    (WINDOW_WIDTH * factor, WINDOW_HEIGHT * factor)
}

/// Pencereyi seçilen monitörün üst ortasına yerleştirir ve platform döngüsüne
/// adanın hangi monitörde olduğunu bildirir (parlaklık hedefi ve tam ekran
/// politikası bunu kullanır).
pub fn place(app: &AppHandle, settings: &Settings) -> Result<(), tauri::Error> {
    let Some(win) = island(app) else {
        return Ok(());
    };
    let Some(monitor) = pick_monitor(app, &settings.general.monitor) else {
        tracing::warn!("monitör bulunamadı; pencere yerinde bırakıldı");
        return Ok(());
    };
    let scale = monitor.scale_factor();
    let (width, height) = window_size(settings.general.width_scale);
    win.set_size(LogicalSize::new(width, height))?;
    let width_px = (width * scale).round() as i32;
    let pos = monitor.position();
    let size = monitor.size();
    let x = pos.x + (size.width as i32 - width_px) / 2;
    let y = pos.y + (f64::from(settings.general.top_margin_px) * scale).round() as i32
        - (8.0 * scale).round() as i32;
    win.set_position(PhysicalPosition::new(x, y.max(pos.y)))?;
    if let Some(state) = app.try_state::<AppState>() {
        state.pointer.lock().set_window_width(width);
        state
            .runtime
            .set_island_monitor(monitor.name().cloned().unwrap_or_default());
    }
    Ok(())
}

fn replace_later(app: &AppHandle) {
    let app = app.clone();
    // DPI değişiminde tao önerilen dikdörtgeni olay işleyicisinden sonra uygular;
    // yeniden konumlama ondan sonra yapılmalıdır.
    let spawned = std::thread::Builder::new()
        .name("cova-replace".into())
        .spawn(move || {
            std::thread::sleep(Duration::from_millis(60));
            let inner = app.clone();
            let result = app.run_on_main_thread(move || {
                let Some(state) = inner.try_state::<AppState>() else {
                    return;
                };
                if !state.is_visible() {
                    return;
                }
                if let Err(e) = place(&inner, &state.settings()) {
                    tracing::warn!("ada yeniden konumlanamadı: {e}");
                }
            });
            if let Err(e) = result {
                tracing::warn!("yeniden konumlama zamanlanamadı: {e}");
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("yeniden konumlama başlatılamadı: {e}");
    }
}

type MonitorSignature = Vec<(String, i32, i32, u32, u32, u64)>;

fn monitor_signature(app: &AppHandle) -> MonitorSignature {
    let mut sig: MonitorSignature = app
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let (p, s) = (m.position(), m.size());
            (
                m.name().cloned().unwrap_or_default(),
                p.x,
                p.y,
                s.width,
                s.height,
                m.scale_factor().to_bits(),
            )
        })
        .collect();
    sig.sort();
    sig
}

/// DPI değişimini ve monitör takma/çıkarma/çözünürlük değişimini izler.
/// Windows monitör listesi değişimini Tauri olayı olarak bildirmediği için liste
/// 3 sn'de bir karşılaştırılır (birkaç mikrosaniyelik bir sorgu).
pub fn watch_display_changes(app: &AppHandle, stop: Arc<AtomicBool>) {
    if let Some(win) = island(app) {
        let handle = app.clone();
        win.on_window_event(move |event| {
            if let WindowEvent::ScaleFactorChanged { .. } = event {
                replace_later(&handle);
            }
        });
    }
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("cova-monitors".into())
        .spawn(move || {
            let mut last = monitor_signature(&app);
            while !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_secs(3));
                let now = monitor_signature(&app);
                if now != last {
                    last = now;
                    tracing::info!("monitör düzeni değişti; ada yeniden konumlanıyor");
                    replace_later(&app);
                }
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("monitör izleyici başlatılamadı: {e}");
    }
}

/// İmleç döngüsünü ayrı bir iş parçacığında başlatır.
pub fn spawn_pointer_loop(
    app: AppHandle,
    tracker: Arc<Mutex<PointerTracker>>,
    shell: Arc<dyn WindowShell>,
    visible: impl Fn() -> bool + Send + 'static,
    suppressed: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
) {
    let spawned = std::thread::Builder::new()
        .name("cova-pointer".into())
        .spawn(move || {
            let mut click_through = true;
            let mut last_state = PointerState::default();
            while !stop.load(Ordering::Relaxed) {
                let Some(win) = island(&app) else {
                    break;
                };
                if !visible() {
                    std::thread::sleep(Duration::from_millis(250));
                    continue;
                }
                let sample = match (
                    app.cursor_position(),
                    win.outer_position(),
                    win.scale_factor(),
                ) {
                    (Ok(c), Ok(p), Ok(scale)) if scale > 0.0 => PointerSample {
                        now_ms: now_ms(),
                        x: (c.x - f64::from(p.x)) / scale,
                        y: (c.y - f64::from(p.y)) / scale,
                        primary_down: shell.primary_button_down(),
                    },
                    _ => {
                        std::thread::sleep(Duration::from_millis(250));
                        continue;
                    }
                };
                let decision = tracker.lock().step(sample);
                // Tam ekran/kara liste politikası adayı bastırdıysa imleç ne derse
                // desin pencere tıklamaları geçirir.
                let want = decision.click_through || suppressed.load(Ordering::Relaxed);
                if want != click_through {
                    match win.set_ignore_cursor_events(want) {
                        Ok(()) => click_through = want,
                        Err(e) => tracing::warn!("tıklama geçişi değiştirilemedi: {e}"),
                    }
                }
                let state = if suppressed.load(Ordering::Relaxed) {
                    PointerState::default()
                } else {
                    decision.state
                };
                if state != last_state {
                    last_state = state;
                    if let Err(e) = app.emit("island://pointer", state) {
                        tracing::warn!("imleç olayı gönderilemedi: {e}");
                    }
                }
                std::thread::sleep(Duration::from_millis(decision.next_poll.interval_ms()));
            }
        });
    if let Err(e) = spawned {
        tracing::error!("imleç döngüsü başlatılamadı: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_grows_with_width_scale_but_never_shrinks() {
        assert_eq!(window_size(1.0), (WINDOW_WIDTH, WINDOW_HEIGHT));
        assert_eq!(window_size(0.8), (WINDOW_WIDTH, WINDOW_HEIGHT));
        let (w, h) = window_size(1.4);
        assert!((w - WINDOW_WIDTH * 1.4).abs() < 0.01);
        assert!((h - WINDOW_HEIGHT * 1.4).abs() < 0.01);
        // En geniş ada (560 px) en büyük ölçekte pencereye sığar.
        assert!(560.0 * 1.4 <= w);
    }
}
