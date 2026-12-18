//! Ada penceresi: yerleşim ve tıklama geçişi döngüsü (ARCHITECTURE.md §7).
//!
//! Pencere sabit boyutlu ve saydamdır. Adanın kendisi pencerenin üst ortasında çizilir;
//! geri kalan alan tıklamaları alttaki uygulamalara geçirmelidir. İşletim sistemi
//! piksel bazlı geçiş sunmadığı için imleç konumu yoklanır ve imleç adanın üzerine
//! gelince pencere tıklanabilir yapılır (`PointerTracker`).
//!
//! Faz 2: pencere seçilen monitöre genişlik ölçeğiyle yerleşir; DPI değişiminde
//! (`WM_DPICHANGED` → `ScaleFactorChanged`) ve monitör takılıp çıkarıldığında yeniden
//! konumlanır. Tam ekran politikası adayı bastırdığında imleç döngüsü pencereyi her
//! zaman tıklama geçirir tutar.
//!
//! 16 Aralık 2026 tasarım güncellemesi: ada varsayılan olarak çalışma alanının alt
//! kenarına (görev çubuğunun hemen üstüne) oturur ve kenar boyunca sola-sağa
//! sürüklenebilir. Geometri `cova_core::dock` içindedir; burada yalnızca monitör
//! bilgisi okunur, pencere taşınır ve arayüze `island://placement` gönderilir.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use cova_core::dock::{self, DockInput, IslandPlacement, PhysRect};
use cova_core::island::{PointerSample, PointerTracker};
use cova_core::model::PointerState;
use cova_core::settings::{DockEdge, MonitorPref, Settings};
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

/// Adanın yerleşimi ve süren yatay sürükleme. `AppState::dock` içinde tutulur.
#[derive(Debug, Clone, Copy)]
pub struct DockState {
    pub placement: IslandPlacement,
    /// Sürüklemede o anki (henüz kaydedilmemiş) yatay konum.
    pub live_offset: Option<f32>,
    pub drag: Option<DragState>,
}

impl Default for DockState {
    fn default() -> Self {
        Self {
            placement: IslandPlacement {
                edge: DockEdge::Bottom,
                anchor_x: WINDOW_WIDTH / 2.0,
                dragging: false,
            },
            live_offset: None,
            drag: None,
        }
    }
}

/// Süren bir sürükleme: imleç ile ada merkezi arasındaki fark ve kullanılan monitör.
#[derive(Debug, Clone, Copy)]
pub struct DragState {
    pub grab_dx: f64,
    pub work_area: PhysRect,
    pub scale: f64,
    /// Kabuk sol tuşu en az bir kez basılı bildirdi mi? (Windows). Bildirdiyse
    /// tuş bırakılınca sürükleme imleç döngüsünde de biter; arayüzün `pointerup`
    /// olayı kaçsa bile konum kaydedilir.
    pub saw_button: bool,
}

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

fn work_area_of(monitor: &Monitor) -> PhysRect {
    let wa = monitor.work_area();
    let (pos, size) = (wa.position, wa.size);
    if size.width == 0 || size.height == 0 {
        // Bazı sürücüler çalışma alanı bildirmez; monitörün tamamı kullanılır.
        let (p, s) = (monitor.position(), monitor.size());
        return PhysRect {
            x: p.x,
            y: p.y,
            width: s.width,
            height: s.height,
        };
    }
    PhysRect {
        x: pos.x,
        y: pos.y,
        width: size.width,
        height: size.height,
    }
}

/// Pencereyi ayarlardaki kenar ve yatay konuma göre yerleştirir ve platform
/// döngüsüne adanın hangi monitörde olduğunu bildirir (parlaklık hedefi ve tam
/// ekran politikası bunu kullanır).
pub fn place(app: &AppHandle, settings: &Settings) -> Result<(), tauri::Error> {
    let offset = app
        .try_state::<AppState>()
        .and_then(|s| s.dock.lock().live_offset)
        .unwrap_or(settings.general.horizontal_offset);
    place_at(app, settings, offset)
}

fn place_at(app: &AppHandle, settings: &Settings, offset: f32) -> Result<(), tauri::Error> {
    let Some(win) = island(app) else {
        return Ok(());
    };
    let Some(monitor) = pick_monitor(app, &settings.general.monitor) else {
        tracing::warn!("monitör bulunamadı; pencere yerinde bırakıldı");
        return Ok(());
    };
    let (width, height) = window_size(settings.general.width_scale);
    let layout = dock::layout(&DockInput {
        work_area: work_area_of(&monitor),
        scale: monitor.scale_factor(),
        window_width: width,
        window_height: height,
        edge: settings.general.dock_edge,
        horizontal_offset: offset,
        top_margin_px: settings.general.top_margin_px,
    });
    win.set_size(LogicalSize::new(width, height))?;
    win.set_position(PhysicalPosition::new(layout.window_x, layout.window_y))?;
    if let Some(state) = app.try_state::<AppState>() {
        state.pointer.lock().set_drop_zone(layout.drop_zone);
        state
            .runtime
            .set_island_monitor(monitor.name().cloned().unwrap_or_default());
        let placement = {
            let mut dock = state.dock.lock();
            dock.placement = IslandPlacement {
                edge: settings.general.dock_edge,
                anchor_x: layout.anchor_x,
                dragging: dock.drag.is_some(),
            };
            dock.placement
        };
        if let Err(e) = app.emit("island://placement", placement) {
            tracing::warn!("yerleşim olayı gönderilemedi: {e}");
        }
    }
    Ok(())
}

/// Yatay sürüklemeyi başlatır (tutamak veya Alt+sürükle). İmleç ile ada merkezi
/// arasındaki fark saklanır ki ada imlecin altında zıplamasın.
pub fn drag_start(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let settings = state.settings();
    let (Some(monitor), Ok(cursor)) = (
        pick_monitor(app, &settings.general.monitor),
        app.cursor_position(),
    ) else {
        return;
    };
    let work_area = work_area_of(&monitor);
    let scale = monitor.scale_factor();
    let mut dock = state.dock.lock();
    let offset = dock
        .live_offset
        .unwrap_or(settings.general.horizontal_offset);
    dock.drag = Some(DragState {
        grab_dx: dock::grab_offset(work_area, scale, cursor.x, offset),
        work_area,
        scale,
        saw_button: false,
    });
    dock.live_offset = Some(offset);
    dock.placement.dragging = true;
    let placement = dock.placement;
    drop(dock);
    if let Err(e) = app.emit("island://placement", placement) {
        tracing::warn!("yerleşim olayı gönderilemedi: {e}");
    }
}

/// Sürüklemede imlece göre yeni konumu uygular (mıknatıs dahil). Sürükleme yoksa
/// bir şey yapmaz.
pub fn drag_move(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let Ok(cursor) = app.cursor_position() else {
        return;
    };
    let next = {
        let mut dock = state.dock.lock();
        let Some(drag) = dock.drag else {
            return;
        };
        let next = dock::offset_from_cursor(drag.work_area, drag.scale, cursor.x, drag.grab_dx);
        if dock.live_offset == Some(next) {
            return;
        }
        dock.live_offset = Some(next);
        next
    };
    if let Err(e) = place_at(app, &state.settings(), next) {
        tracing::warn!("ada taşınamadı: {e}");
    }
}

/// Sürüklemeyi bitirir ve konumu ayar dosyasına atomik olarak kaydeder.
pub fn drag_end(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let finished = {
        let mut dock = state.dock.lock();
        let Some(_) = dock.drag.take() else {
            return;
        };
        dock.placement.dragging = false;
        (dock.live_offset, dock.placement)
    };
    let (offset, placement) = finished;
    if let Err(e) = app.emit("island://placement", placement) {
        tracing::warn!("yerleşim olayı gönderilemedi: {e}");
    }
    let Some(offset) = offset else {
        return;
    };
    let saved = state.settings().general.horizontal_offset;
    if (saved - offset).abs() > f32::EPSILON {
        let patch = serde_json::json!({ "general": { "horizontalOffset": offset } });
        if let Err(e) = crate::update_settings(app, &patch) {
            tracing::warn!("ada konumu kaydedilemedi: {e}");
        }
    }
    state.dock.lock().live_offset = None;
}

/// İmleç döngüsünün sürüklemeye katkısı: sürükleme sürüyorsa konumu günceller;
/// kabuk sol tuşu bir kez basılı bildirdiyse bırakıldığında sürüklemeyi bitirir.
/// Sürükleme sürüyorsa `true` döner (pencere bu sırada tıklama geçirmemelidir).
fn pump_drag(app: &AppHandle, button_down: bool) -> bool {
    let Some(state) = app.try_state::<AppState>() else {
        return false;
    };
    let end = {
        let mut dock = state.dock.lock();
        let Some(drag) = dock.drag.as_mut() else {
            return false;
        };
        if button_down {
            drag.saw_button = true;
        }
        drag.saw_button && !button_down
    };
    if end {
        drag_end(app);
        false
    } else {
        drag_move(app);
        true
    }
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
            // Ada penceresi uygulama boyunca yaşar; tanıtıcı bir kez alınır.
            let raw = crate::productivity::island_raw(&app);
            while !stop.load(Ordering::Relaxed) {
                let Some(win) = island(&app) else {
                    break;
                };
                if !visible() {
                    std::thread::sleep(Duration::from_millis(250));
                    continue;
                }
                // Önce Win32'den doğrudan (ana iş parçacığına gitmeden); Windows dışında
                // Tauri getter'larına düşülür. Eskiden her adımda üç senkron getter
                // ~60 Hz'de ana iş parçacığını meşgul edip hover'da takılmaya yol açıyordu.
                let pos = raw.and_then(|r| shell.pointer_in_window(r)).or_else(|| {
                    match (
                        app.cursor_position(),
                        win.outer_position(),
                        win.scale_factor(),
                    ) {
                        (Ok(c), Ok(p), Ok(scale)) if scale > 0.0 => Some((
                            (c.x - f64::from(p.x)) / scale,
                            (c.y - f64::from(p.y)) / scale,
                        )),
                        _ => None,
                    }
                });
                let Some((x, y)) = pos else {
                    std::thread::sleep(Duration::from_millis(250));
                    continue;
                };
                let sample = PointerSample {
                    now_ms: now_ms(),
                    x,
                    y,
                    primary_down: shell.primary_button_down(),
                };
                let dragging = pump_drag(&app, sample.primary_down);
                let decision = tracker.lock().step(sample);
                // Tam ekran/kara liste politikası adayı bastırdıysa imleç ne derse
                // desin pencere tıklamaları geçirir. Yatay sürükleme sürerken imleç
                // adanın dışına kaysa bile pencere tıklanabilir kalır.
                let want =
                    !dragging && (decision.click_through || suppressed.load(Ordering::Relaxed));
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
                let poll = if dragging {
                    cova_core::island::PollRate::Near
                } else {
                    decision.next_poll
                };
                std::thread::sleep(Duration::from_millis(poll.interval_ms()));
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
