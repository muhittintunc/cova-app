//! Faz 4 üretkenlik modülleri: Drop Shelf, Odak/Pomodoro, akıllı pano ve Hızlı Not
//! (ARCHITECTURE.md §8.C, §8.E, §7.6, Karar K9 ve K14).
//!
//! İş kuralları `cova-core` içindedir (raf FIFO, pano gizlilik filtresi, zamanlayıcı);
//! işletim sistemi erişimi `cova-platform` içindedir. Bu modül ikisini bağlar, geçici
//! dosyaları yönetir ve olayları arayüze yayınlar.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use cova_core::clipboard::{ClipHistory, ClipItem, ClipboardView, Decision, decide, parse_pinned};
use cova_core::focus::FocusPhase;
use cova_core::focus_log::{FocusLog, FocusSession, minutes_of};
use cova_core::fsutil::write_atomic;
use cova_core::license::{Entitlements, Feature};
use cova_core::model::NotificationKind;
use cova_core::settings::Language;
use cova_core::shelf::{
    DroppedContent, NewShelfItem, Shelf, ShelfItem, fragment_file_name, plan_drop,
};
use cova_core::text_transform::TextTransform;
#[cfg(not(target_os = "windows"))]
use cova_platform::PlatformError;
use cova_platform::focus::{FocusEngine, FocusEvent};
use cova_platform::{PlatformServices, RawWindow, ShelfDropEvent};
use parking_lot::Mutex;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::broadcast::error::RecvError;

use crate::error::{CmdResult, CommandError};
use crate::state::AppState;
use crate::window;

/// Raftaki geçici parçaların dosya adı öneki (`cova-shelf-<id>.<uzantı>`).
const SHELF_FILE_PREFIX: &str = "cova-shelf-";
/// Odak geçmişi dosyası (ayar klasöründe).
const FOCUS_LOG_FILE: &str = "focus-history.json";
/// Hızlı Not kayıt gecikmesi.
const SCRATCHPAD_DEBOUNCE: Duration = Duration::from_millis(500);
/// Hızlı Not en fazla 1 MB.
pub const MAX_SCRATCHPAD_BYTES: usize = 1024 * 1024;
/// Panoya yazdıktan sonra Ctrl+V göndermeden önceki bekleme; hedef uygulamanın
/// pano değişimini görmesine zaman tanır.
const PASTE_DELAY: Duration = Duration::from_millis(60);
/// WebView2 alt pencereleri geç oluştuğu için bırakma hedefi bir kez daha bağlanır.
#[cfg(target_os = "windows")]
const DROP_REATTACH_DELAY: Duration = Duration::from_millis(1500);

pub struct Productivity {
    shelf: Mutex<Shelf>,
    shelf_dir: PathBuf,
    /// Cova'nın kendi dışarı sürüklemesi sürerken kendi penceresine bırakılanlar yok sayılır.
    dragging_out: AtomicBool,
    clips: Mutex<ClipHistory>,
    pins_path: PathBuf,
    pins_persisted: AtomicBool,
    pub focus: Arc<FocusEngine>,
    /// Tamamlanan odak blokları (Odak Stüdyosu istatistikleri).
    focus_log: Mutex<FocusLog>,
    focus_log_path: PathBuf,
    scratch: Scratchpad,
    /// Adanın klavye odağını kimlerin tuttuğu (Hızlı Not, pano araması).
    keyboard: Mutex<KeyboardGrab>,
}

/// Odağı tutanlar bit bayrağıyla izlenir; son bırakan, odağı önceki pencereye iade eder.
#[derive(Default)]
struct KeyboardGrab {
    holders: u8,
    previous: Option<RawWindow>,
}

const HOLD_SCRATCHPAD: u8 = 1;
const HOLD_SEARCH: u8 = 2;
/// Asistan panelindeki yapılacaklar kutusu.
const HOLD_ASSISTANT: u8 = 4;

struct Scratchpad {
    path: PathBuf,
    text: Mutex<Option<String>>,
    /// Her düzenlemede artar; gecikmeli kayıt yalnızca son düzenlemeyi yazar.
    generation: AtomicU64,
    saved_generation: AtomicU64,
    open: AtomicBool,
}

impl Productivity {
    pub fn new(
        app: &AppHandle,
        services: &PlatformServices,
        settings: &cova_core::settings::Settings,
    ) -> Self {
        let config_dir = app
            .path()
            .app_config_dir()
            .unwrap_or_else(|_| std::env::temp_dir().join("app.cova.desktop"));
        let shelf_dir = app
            .path()
            .local_data_dir()
            .map(|d| d.join("Cova").join("shelf"))
            .unwrap_or_else(|_| std::env::temp_dir().join("Cova").join("shelf"));
        // Önceki oturumdan kalmış (ör. çökme) geçici parçalar silinir.
        remove_shelf_files(&shelf_dir);

        let me = Self {
            shelf: Mutex::new(Shelf::new()),
            shelf_dir,
            dragging_out: AtomicBool::new(false),
            clips: Mutex::new(ClipHistory::new()),
            pins_path: config_dir.join("clipboard-pins.bin"),
            pins_persisted: AtomicBool::new(false),
            focus: FocusEngine::new(settings.focus.clone()),
            focus_log: Mutex::new(load_focus_log(&config_dir.join(FOCUS_LOG_FILE))),
            focus_log_path: config_dir.join(FOCUS_LOG_FILE),
            scratch: Scratchpad {
                path: config_dir.join("scratchpad.md"),
                text: Mutex::new(None),
                generation: AtomicU64::new(0),
                saved_generation: AtomicU64::new(0),
                open: AtomicBool::new(false),
            },
            keyboard: Mutex::new(KeyboardGrab::default()),
        };
        me.load_pins(services);
        me
    }

    // ---------------------------------------------------------------- pano

    fn load_pins(&self, services: &PlatformServices) {
        // DPAPI yoksa (Linux/mock) sabitliler yalnızca bellekte kalır.
        if services.protected.protect(b"probe").is_err() {
            self.pins_persisted.store(false, Ordering::Relaxed);
            return;
        }
        self.pins_persisted.store(true, Ordering::Relaxed);
        let cipher = match std::fs::read(&self.pins_path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(e) => {
                tracing::warn!("sabitli pano dosyası okunamadı: {}", e.kind());
                return;
            }
        };
        match services.protected.unprotect(&cipher) {
            Ok(plain) => {
                let items = parse_pinned(&plain);
                tracing::info!(count = items.len(), "sabitli pano öğeleri yüklendi");
                self.clips.lock().restore_pinned(items);
            }
            // Başka bir kullanıcı/makinede şifrelenmiş olabilir; içerik loglanmaz.
            Err(_) => tracing::warn!("sabitli pano dosyası çözülemedi; yok sayıldı"),
        }
    }

    fn save_pins(&self, services: &PlatformServices) {
        if !self.pins_persisted.load(Ordering::Relaxed) {
            return;
        }
        let bytes = {
            let clips = self.clips.lock();
            if clips.pinned().is_empty() {
                None
            } else {
                match clips.pinned_bytes() {
                    Ok(b) => Some(b),
                    Err(e) => {
                        tracing::warn!("sabitli pano öğeleri hazırlanamadı: {e}");
                        return;
                    }
                }
            }
        };
        let Some(plain) = bytes else {
            if let Err(e) = std::fs::remove_file(&self.pins_path)
                && e.kind() != std::io::ErrorKind::NotFound
            {
                tracing::warn!("sabitli pano dosyası silinemedi: {}", e.kind());
            }
            return;
        };
        match services.protected.protect(&plain) {
            Ok(cipher) => {
                if let Err(e) = write_atomic(&self.pins_path, &cipher) {
                    tracing::warn!("sabitli pano dosyası yazılamadı: {}", e.kind());
                }
            }
            Err(e) => tracing::warn!("sabitli pano öğeleri şifrelenemedi: {e}"),
        }
    }

    pub fn clipboard_view(&self, enabled: bool) -> ClipboardView {
        let clips = self.clips.lock();
        let mut items: Vec<ClipItem> = clips.items().to_vec();
        // Sabitliler üstte; her grup kendi içinde en yeniden eskiye.
        items.sort_by_key(|i| !i.pinned);
        let limits = clips.limits();
        ClipboardView {
            items,
            pins_persisted: self.pins_persisted.load(Ordering::Relaxed),
            enabled,
            limit: limits.total.and_then(|t| u32::try_from(t).ok()),
            can_pin: clips.can_pin(),
        }
    }

    fn clip(&self, id: u64) -> CmdResult<ClipItem> {
        self.clips
            .lock()
            .get(id)
            .cloned()
            .ok_or_else(|| CommandError::Invalid("pano öğesi bulunamadı".into()))
    }

    // ---------------------------------------------------------------- raf

    pub fn shelf_items(&self) -> Vec<ShelfItem> {
        self.shelf.lock().items()
    }

    fn shelf_item(&self, id: u64) -> CmdResult<ShelfItem> {
        self.shelf
            .lock()
            .get(id)
            .cloned()
            .ok_or_else(|| CommandError::Invalid("raf öğesi bulunamadı".into()))
    }

    /// Bırakılan içeriği rafa ekler. Dönüş: reddedildiyse nedeni.
    fn accept_drop(&self, content: DroppedContent) -> Result<(), &'static str> {
        let plan = plan_drop(content);
        if let Some(reason) = plan.rejected {
            return Err(reason);
        }
        let mut new: Vec<NewShelfItem> = plan.files;
        let mut shelf = self.shelf.lock();
        if let Some(fragment) = plan.fragment {
            let name = fragment_file_name(shelf.peek_id(), fragment.extension);
            let path = self.shelf_dir.join(name);
            std::fs::create_dir_all(&self.shelf_dir)
                .and_then(|()| write_atomic(&path, &fragment.bytes))
                .map_err(|e| {
                    tracing::warn!("raf parçası yazılamadı: {}", e.kind());
                    "write_failed"
                })?;
            new.push(NewShelfItem {
                kind: fragment.kind,
                display_name: fragment.display_name,
                path: path.to_string_lossy().into_owned(),
                owned: true,
                preview: fragment.preview,
                size_bytes: Some(fragment.bytes.len() as u64),
            });
        }
        let outcome = shelf.push(new, cova_platform::mock::now_ms());
        drop(shelf);
        for item in outcome.evicted {
            delete_owned(&item);
        }
        Ok(())
    }

    /// Aşama 2: lisans sınırlarını raf ve panoya uygular. Bir şey çıktıysa `true`.
    pub fn apply_limits(&self, ent: &Entitlements) -> bool {
        let evicted = self.shelf.lock().set_capacity(ent.shelf_capacity());
        for item in &evicted {
            delete_owned(item);
        }
        let trimmed = self.clips.lock().set_limits(ent.clip_limits());
        !evicted.is_empty() || trimmed > 0
    }

    fn clear_shelf(&self) {
        let removed = self.shelf.lock().clear();
        for item in removed {
            delete_owned(&item);
        }
    }

    // ---------------------------------------------------------------- not

    fn scratchpad_text(&self) -> String {
        let mut guard = self.scratch.text.lock();
        if let Some(t) = guard.as_ref() {
            return t.clone();
        }
        let loaded = match std::fs::read_to_string(&self.scratch.path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => {
                tracing::warn!("Hızlı Not okunamadı: {}", e.kind());
                String::new()
            }
        };
        *guard = Some(loaded.clone());
        loaded
    }

    /// Bekleyen düzenleme varsa hemen yazar.
    pub fn flush_scratchpad(&self) {
        let generation = self.scratch.generation.load(Ordering::SeqCst);
        if self.scratch.saved_generation.load(Ordering::SeqCst) == generation {
            return;
        }
        let text = self.scratch.text.lock().clone();
        let Some(text) = text else {
            return;
        };
        match write_atomic(&self.scratch.path, text.as_bytes()) {
            Ok(()) => self
                .scratch
                .saved_generation
                .store(generation, Ordering::SeqCst),
            Err(e) => tracing::warn!("Hızlı Not kaydedilemedi: {}", e.kind()),
        }
    }

    /// Uygulama kapanırken: geçici raf parçaları silinir, not kaydedilir.
    pub fn shutdown(&self) {
        self.flush_scratchpad();
        self.clear_shelf();
        remove_shelf_files(&self.shelf_dir);
    }
}

fn delete_owned(item: &ShelfItem) {
    if !item.owned {
        return;
    }
    if let Err(e) = std::fs::remove_file(&item.path)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!("raf parçası silinemedi: {}", e.kind());
    }
}

fn remove_shelf_files(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name.to_string_lossy().starts_with(SHELF_FILE_PREFIX) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn emit<S: serde::Serialize + Clone>(app: &AppHandle, event: &str, payload: S) {
    if let Err(e) = app.emit(event, payload) {
        tracing::warn!("olay gönderilemedi ({event}): {e}");
    }
}

fn productivity(app: &AppHandle) -> Arc<Productivity> {
    Arc::clone(&app.state::<AppState>().productivity)
}

pub fn emit_shelf(app: &AppHandle) {
    emit(app, "shelf://items", productivity(app).shelf_items());
}

pub fn emit_clipboard(app: &AppHandle) {
    let state = app.state::<AppState>();
    let enabled = state.settings().clipboard.enabled;
    emit(
        app,
        "clipboard://items",
        state.productivity.clipboard_view(enabled),
    );
}

/// Arka plan görevlerini başlatır: pano, raf bırakma ve Pomodoro döngüsü.
pub fn start(app: &AppHandle) {
    let state = app.state::<AppState>();
    let services = state.services.clone();
    let p = Arc::clone(&state.productivity);
    let settings = state.settings();

    // Pomodoro: zamanlayıcı Rust'ta döner; ada gizliyken de saniye kaçmaz.
    tauri::async_runtime::spawn(Arc::clone(&p.focus).run());
    {
        let mut rx = p.focus.subscribe();
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(FocusEvent::State(s)) => emit(&app, "focus://state", s),
                    Ok(FocusEvent::Finished(f)) => {
                        if f.phase == FocusPhase::Focus {
                            record_focus(&app, f.duration_ms);
                        }
                        // 4 sn'lik kapsül Rust'taki bildirim hakeminden geçer; ses
                        // isteğe bağlıdır ve arayüzde çalınır.
                        app.state::<AppState>()
                            .runtime
                            .notify(NotificationKind::FocusFinished {
                                phase: f.phase,
                                next: f.next,
                            });
                        emit(&app, "focus://finished", f);
                    }
                    Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => break,
                }
            }
        });
    }

    // Pano: önce abone ol, sonra başlat (mock demo kopyaları kaçmasın).
    {
        let mut rx = services.clipboard.subscribe();
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                let capture = match rx.recv().await {
                    Ok(c) => c,
                    Err(RecvError::Lagged(n)) => {
                        tracing::debug!(skipped = n, "pano olayları gecikti");
                        continue;
                    }
                    Err(RecvError::Closed) => break,
                };
                let state = app.state::<AppState>();
                let cfg = state.settings().clipboard;
                match decide(capture, cfg.enabled, &cfg.blacklist) {
                    Decision::Record(clip) => {
                        state
                            .productivity
                            .clips
                            .lock()
                            .record(clip, cova_platform::mock::now_ms());
                        emit_clipboard(&app);
                    }
                    // Atlanan içeriğin kendisi asla loglanmaz veya gönderilmez.
                    Decision::Skip(reason) => {
                        tracing::debug!(?reason, "pano öğesi kaydedilmedi");
                        emit(&app, "clipboard://skipped", json!({ "reason": reason }));
                    }
                }
            }
        });
    }
    services.clipboard.set_paused(!settings.clipboard.enabled);
    if let Err(e) = services.clipboard.start() {
        tracing::warn!("pano izlenemiyor: {e}");
    }

    // Raf bırakma olayları (Karar K14).
    {
        let mut rx = services.shelf_drop.subscribe();
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                let event = match rx.recv().await {
                    Ok(e) => e,
                    Err(RecvError::Lagged(_)) => continue,
                    Err(RecvError::Closed) => break,
                };
                let p = productivity(&app);
                if p.dragging_out.load(Ordering::Relaxed) {
                    continue;
                }
                match event {
                    ShelfDropEvent::Enter => emit(&app, "shelf://drag", json!({ "active": true })),
                    ShelfDropEvent::Leave => emit(&app, "shelf://drag", json!({ "active": false })),
                    ShelfDropEvent::Drop(content) => {
                        emit(&app, "shelf://drag", json!({ "active": false }));
                        if crate::license::require(&app, Feature::DropShelf).is_err() {
                            emit(
                                &app,
                                "shelf://rejected",
                                json!({ "reason": "pro_required" }),
                            );
                            continue;
                        }
                        match p.accept_drop(content) {
                            Ok(()) => emit_shelf(&app),
                            Err(reason) => {
                                emit(&app, "shelf://rejected", json!({ "reason": reason }))
                            }
                        }
                    }
                }
            }
        });
    }
    attach_drop_target(app);
}

/// Ada penceresini kendi OLE bırakma hedefimize bağlar (yalnızca Windows).
fn attach_drop_target(app: &AppHandle) {
    #[cfg(target_os = "windows")]
    {
        fn attach(app: &AppHandle) {
            let Some(hwnd) = island_raw(app) else {
                return;
            };
            if let Err(e) = app.state::<AppState>().services.shelf_drop.attach(hwnd) {
                tracing::warn!("raf bırakma hedefi bağlanamadı: {e}");
            }
        }
        attach(app);
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(DROP_REATTACH_DELAY).await;
            let inner = app.clone();
            if let Err(e) = app.run_on_main_thread(move || attach(&inner)) {
                tracing::warn!("raf bırakma hedefi yeniden bağlanamadı: {e}");
            }
        });
    }
    #[cfg(not(target_os = "windows"))]
    {
        // Linux/mock: yerel bırakma yok; demo ve testler `simulate_drop` kullanır.
        let _ = app;
    }
}

/// Ayar değişince çağrılır.
pub fn settings_changed(
    app: &AppHandle,
    old: &cova_core::settings::Settings,
    new: &cova_core::settings::Settings,
) {
    let state = app.state::<AppState>();
    let p = &state.productivity;
    if old.focus != new.focus {
        p.focus.set_settings(new.focus.clone());
    }
    if old.clipboard != new.clipboard {
        state.services.clipboard.set_paused(!new.clipboard.enabled);
        if !new.clipboard.enabled {
            // Kapatınca sabitsiz geçmiş hemen silinir; sabitliler kalır.
            p.clips.lock().clear_unpinned();
        }
        emit_clipboard(app);
    }
    if old.scratchpad.shortcut != new.scratchpad.shortcut || old.shortcuts != new.shortcuts {
        crate::shortcuts::apply(app, new);
    }
}

pub fn island_raw(app: &AppHandle) -> Option<RawWindow> {
    #[cfg(target_os = "windows")]
    {
        let win = window::island(app)?;
        win.hwnd().ok().map(|h| RawWindow(h.0 as isize))
    }
    #[cfg(not(target_os = "windows"))]
    {
        window::island(app).map(|_| RawWindow(0))
    }
}

// ==================================================================== komutlar

#[tauri::command]
pub fn shelf_list(app: AppHandle) -> Vec<ShelfItem> {
    productivity(&app).shelf_items()
}

#[tauri::command]
pub fn shelf_remove(app: AppHandle, id: u64) -> Vec<ShelfItem> {
    let p = productivity(&app);
    if let Some(item) = p.shelf.lock().remove(id) {
        delete_owned(&item);
    }
    emit_shelf(&app);
    p.shelf_items()
}

#[tauri::command]
pub fn shelf_clear(app: AppHandle) -> Vec<ShelfItem> {
    let p = productivity(&app);
    p.clear_shelf();
    emit_shelf(&app);
    p.shelf_items()
}

/// Metin veya bağlantıyı rafa ekler (arayüzdeki HTML5 bırakma ve geliştirme modu).
#[tauri::command]
pub fn shelf_add_text(app: AppHandle, text: String) -> CmdResult<Vec<ShelfItem>> {
    crate::license::require(&app, Feature::DropShelf)?;
    let p = productivity(&app);
    p.accept_drop(DroppedContent::Text(text))
        .map_err(|r| CommandError::Invalid(format!("raf reddetti: {r}")))?;
    emit_shelf(&app);
    Ok(p.shelf_items())
}

/// Öğeyi panoya kopyalar: dosyalar `CF_HDROP`, metin ve bağlantılar `CF_UNICODETEXT`.
#[tauri::command]
pub async fn shelf_copy(app: AppHandle, id: u64) -> CmdResult<()> {
    crate::license::require(&app, Feature::DropShelf)?;
    let p = productivity(&app);
    let item = p.shelf_item(id)?;
    let clipboard = Arc::clone(&app.state::<AppState>().services.clipboard);
    use cova_core::shelf::ShelfKind;
    match item.kind {
        ShelfKind::Text | ShelfKind::Url if item.owned => {
            let text = read_fragment_text(&item)?;
            clipboard.write_text(&text).await?;
        }
        _ => {
            clipboard
                .write_files(std::slice::from_ref(&item.path))
                .await?
        }
    }
    Ok(())
}

/// Metin/bağlantı parçasının özgün metnini geçici dosyadan okur.
fn read_fragment_text(item: &ShelfItem) -> CmdResult<String> {
    let raw = std::fs::read_to_string(&item.path)
        .map_err(|e| CommandError::Invalid(format!("raf parçası okunamadı: {}", e.kind())))?;
    if item.kind == cova_core::shelf::ShelfKind::Url {
        // `.url` dosyası: `[InternetShortcut]` ve `URL=...` satırı.
        if let Some(url) = raw.lines().find_map(|l| l.strip_prefix("URL=")) {
            return Ok(url.trim().to_owned());
        }
    }
    Ok(raw)
}

/// Cova'dan başka bir uygulamaya yerel sürükleme (OLE `DoDragDrop`).
#[tauri::command]
pub fn shelf_start_drag_out(app: AppHandle, id: u64) -> CmdResult<()> {
    crate::license::require(&app, Feature::DropShelf)?;
    let item = productivity(&app).shelf_item(id)?;
    start_drag_out(&app, PathBuf::from(item.path))
}

#[cfg(target_os = "windows")]
fn start_drag_out(app: &AppHandle, path: PathBuf) -> CmdResult<()> {
    let win =
        window::island(app).ok_or_else(|| CommandError::Window("ada penceresi yok".into()))?;
    let p = productivity(app);
    p.dragging_out.store(true, Ordering::Relaxed);
    let app2 = app.clone();
    let result = app.run_on_main_thread(move || {
        let icon = drag::Image::Raw(include_bytes!("../icons/128x128.png").to_vec());
        let done_app = app2.clone();
        // `DoDragDrop` bırakılana veya iptal edilene kadar bu iş parçacığını bekletir.
        let r = drag::start_drag(
            &win,
            drag::DragItem::Files(vec![path]),
            icon,
            move |result, _pos| {
                productivity(&done_app)
                    .dragging_out
                    .store(false, Ordering::Relaxed);
                let dropped = matches!(result, drag::DragResult::Dropped);
                emit(&done_app, "shelf://drag-out", json!({ "dropped": dropped }));
            },
            drag::Options::default(),
        );
        if let Err(e) = r {
            productivity(&app2)
                .dragging_out
                .store(false, Ordering::Relaxed);
            tracing::warn!("dışarı sürükleme başlatılamadı: {e}");
            emit(&app2, "shelf://drag-out", json!({ "dropped": false }));
        }
    });
    if let Err(e) = result {
        p.dragging_out.store(false, Ordering::Relaxed);
        return Err(e.into());
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn start_drag_out(_app: &AppHandle, _path: PathBuf) -> CmdResult<()> {
    Err(PlatformError::Unsupported("dışarı sürükleme yalnızca Windows'ta").into())
}

// ---------------------------------------------------------------- Pomodoro

fn unix_now_s() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn load_focus_log(path: &Path) -> FocusLog {
    match std::fs::read(path) {
        Ok(bytes) => {
            let mut log = FocusLog::parse(&bytes);
            log.prune(unix_now_s());
            log
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => FocusLog::default(),
        Err(e) => {
            tracing::warn!("odak geçmişi okunamadı: {}", e.kind());
            FocusLog::default()
        }
    }
}

/// Biten odak bloğunu geçmişe yazar (görev etiketiyle) ve arayüze yayınlar.
fn record_focus(app: &AppHandle, duration_ms: u64) {
    let state = app.state::<AppState>();
    let label = state.settings().focus.task_label;
    let p = &state.productivity;
    let (bytes, sessions) = {
        let mut log = p.focus_log.lock();
        log.record(
            FocusSession {
                ended_unix_s: unix_now_s(),
                minutes: minutes_of(duration_ms),
                label,
            },
            unix_now_s(),
        );
        (log.to_json(), log.sessions().to_vec())
    };
    if let Err(e) = write_atomic(&p.focus_log_path, &bytes) {
        tracing::warn!("odak geçmişi yazılamadı: {}", e.kind());
    }
    emit(app, "focus://history", sessions);
}

#[tauri::command]
pub fn focus_history(app: AppHandle) -> Vec<FocusSession> {
    productivity(&app).focus_log.lock().sessions().to_vec()
}

/// Windows'un Rahatsız Etmeyin ayarını açar. Belgelenmiş bir API ile açılıp
/// kapatılamadığı için (Odak oturumu API'si sınırlı erişimlidir) kullanıcı
/// oradan tek tıkla açar.
#[tauri::command]
pub fn focus_open_dnd_settings() -> CmdResult<()> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer.exe")
            .arg("ms-settings:notifications")
            .spawn()
            .map(|_| ())
            .map_err(|e| CommandError::Invalid(format!("ayar sayfası açılamadı: {e}")))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err(PlatformError::Unsupported("yalnızca Windows'ta").into())
    }
}

#[tauri::command]
pub fn focus_state(app: AppHandle) -> cova_core::focus::FocusState {
    productivity(&app).focus.state()
}

#[tauri::command]
pub fn focus_command(
    app: AppHandle,
    command: cova_core::focus::FocusCommand,
) -> CmdResult<cova_core::focus::FocusState> {
    // Başlatılan ön ayar bir sonraki açılış için hatırlanır.
    if let cova_core::focus::FocusCommand::Start { preset } = &command {
        let current = app.state::<AppState>().settings().focus.preset;
        if current != *preset {
            crate::update_settings(&app, &json!({ "focus": { "preset": preset } }))?;
        }
    }
    Ok(productivity(&app).focus.command(command))
}

// ---------------------------------------------------------------- pano

#[tauri::command]
pub fn clipboard_list(app: AppHandle) -> ClipboardView {
    let enabled = app.state::<AppState>().settings().clipboard.enabled;
    productivity(&app).clipboard_view(enabled)
}

#[tauri::command]
pub fn clipboard_pin(app: AppHandle, id: u64, pinned: bool) -> CmdResult<ClipboardView> {
    crate::license::require(&app, Feature::ClipboardHistory)?;
    let state = app.state::<AppState>();
    let p = &state.productivity;
    {
        let mut clips = p.clips.lock();
        if pinned && !clips.can_pin() {
            // Free: en çok 4 sabit (toplam 5 öğe içinde). Arayüz "Pro'ya Geç" gösterir.
            return Err(CommandError::Locked(Feature::UnlimitedClipboard));
        }
        if !clips.set_pinned(id, pinned) {
            return Err(CommandError::Invalid("pano öğesi bulunamadı".into()));
        }
    }
    p.save_pins(&state.services);
    emit_clipboard(&app);
    Ok(p.clipboard_view(state.settings().clipboard.enabled))
}

#[tauri::command]
pub fn clipboard_remove(app: AppHandle, id: u64) -> ClipboardView {
    let state = app.state::<AppState>();
    let p = &state.productivity;
    let removed = p.clips.lock().remove(id);
    if removed.is_some_and(|i| i.pinned) {
        p.save_pins(&state.services);
    }
    emit_clipboard(&app);
    p.clipboard_view(state.settings().clipboard.enabled)
}

/// "Geçmişi temizle": sabitlenmemiş tüm öğeler silinir; sabitliler kalır.
#[tauri::command]
pub fn clipboard_clear(app: AppHandle) -> ClipboardView {
    let state = app.state::<AppState>();
    state.productivity.clips.lock().clear_unpinned();
    emit_clipboard(&app);
    state
        .productivity
        .clipboard_view(state.settings().clipboard.enabled)
}

async fn write_clip(app: &AppHandle, item: &ClipItem) -> CmdResult<()> {
    let clipboard = Arc::clone(&app.state::<AppState>().services.clipboard);
    match item.kind {
        cova_core::clipboard::ClipKind::Files => clipboard.write_files(&item.files).await?,
        cova_core::clipboard::ClipKind::Text => {
            clipboard
                .write_text(item.text.as_deref().unwrap_or_default())
                .await?;
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn clipboard_copy(app: AppHandle, id: u64) -> CmdResult<()> {
    crate::license::require(&app, Feature::ClipboardHistory)?;
    let item = productivity(&app).clip(id)?;
    write_clip(&app, &item).await
}

/// Öğeyi panoya yazar ve önceki ön plan penceresine Ctrl+V gönderir. Ada odak
/// almadığı (`WS_EX_NOACTIVATE`) için ön plan zaten kullanıcının uygulamasıdır;
/// Hızlı Not açıksa önce odak geri verilir.
#[tauri::command]
pub async fn clipboard_paste(app: AppHandle, id: u64) -> CmdResult<()> {
    crate::license::require(&app, Feature::ClipboardHistory)?;
    let item = productivity(&app).clip(id)?;
    write_clip(&app, &item).await?;
    paste_into_previous(&app).await
}

/// Klavye odağı adadaysa (Hızlı Not, arama) önce bırakılır, sonra Ctrl+V gider.
async fn paste_into_previous(app: &AppHandle) -> CmdResult<()> {
    if productivity(app).scratch.open.load(Ordering::Relaxed) {
        close_scratchpad(app);
    }
    release_keyboard(app, HOLD_SEARCH);
    tokio::time::sleep(PASTE_DELAY).await;
    app.state::<AppState>().services.clipboard.send_paste()?;
    Ok(())
}

/// Metin öğesini dönüştürüp panoya yazar; `paste` açıksa önceki pencereye yapıştırır.
/// Dönüşüm sonucu panoya yeni bir kopya olarak düşer ve geçmişe eklenir.
#[tauri::command]
pub async fn clipboard_copy_transformed(
    app: AppHandle,
    id: u64,
    transform: TextTransform,
    paste: bool,
) -> CmdResult<()> {
    crate::license::require(&app, Feature::ClipboardHistory)?;
    let item = productivity(&app).clip(id)?;
    let Some(text) = item.text.as_deref() else {
        return Err(CommandError::Invalid(
            "dönüşümler yalnızca metin öğelerinde çalışır".into(),
        ));
    };
    let turkish = app.state::<AppState>().settings().general.language == Language::Tr;
    let out = cova_core::text_transform::apply(transform, text, turkish)
        .map_err(|e| CommandError::Invalid(e.to_string()))?;
    let clipboard = Arc::clone(&app.state::<AppState>().services.clipboard);
    clipboard.write_text(&out).await?;
    if paste {
        paste_into_previous(&app).await?;
    }
    Ok(())
}

// ---------------------------------------------------------------- Hızlı Not

#[tauri::command]
pub fn scratchpad_load(app: AppHandle) -> String {
    productivity(&app).scratchpad_text()
}

/// Metni bellekte günceller; dosyaya 500 ms sessizlikten sonra atomik yazılır.
#[tauri::command]
pub fn scratchpad_save(app: AppHandle, text: String) -> CmdResult<()> {
    if text.len() > MAX_SCRATCHPAD_BYTES {
        return Err(CommandError::Invalid("not 1 MB sınırını aşıyor".into()));
    }
    let p = productivity(&app);
    *p.scratch.text.lock() = Some(text);
    let generation = p.scratch.generation.fetch_add(1, Ordering::SeqCst) + 1;
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(SCRATCHPAD_DEBOUNCE).await;
        if p.scratch.generation.load(Ordering::SeqCst) == generation {
            p.flush_scratchpad();
        }
    });
    Ok(())
}

#[tauri::command]
pub fn scratchpad_open(app: AppHandle) -> CmdResult<()> {
    open_scratchpad(&app);
    Ok(())
}

#[tauri::command]
pub fn scratchpad_close(app: AppHandle) {
    close_scratchpad(&app);
}

/// Global kısayolun işleyicisi.
pub fn toggle_scratchpad(app: &AppHandle) {
    if productivity(app).scratch.open.load(Ordering::Relaxed) {
        close_scratchpad(app);
    } else {
        open_scratchpad(app);
    }
}

/// §7.6: ilk tutan önceki ön plan penceresini kaydeder, `WS_EX_NOACTIVATE`'i
/// geçici kaldırır ve klavye odağını adaya verir. Sonraki tutanlar yalnızca
/// odağı tazeler; önceki pencere değişmez.
fn grab_keyboard(app: &AppHandle, who: u8) {
    let state = app.state::<AppState>();
    let own = island_raw(app);
    let first = {
        let mut g = state.productivity.keyboard.lock();
        let first = g.holders == 0;
        g.holders |= who;
        if first {
            g.previous = state
                .services
                .window
                .foreground_window()
                .filter(|w| Some(*w) != own);
        }
        first
    };
    if !state.is_visible() {
        crate::set_island_visible(app, true);
    }
    if first
        && let Some(raw) = own
        && let Err(e) = state.services.window.set_no_activate(raw, false)
    {
        tracing::warn!("ada odak alabilir yapılamadı: {e}");
    }
    if let Some(win) = window::island(app) {
        // Tıklama geçişi kapanır ki alan fareyle de kullanılabilsin; işaretçi
        // döngüsü bir sonraki adımda bölgeye göre yeniden karar verir.
        if let Err(e) = win.set_ignore_cursor_events(false) {
            tracing::debug!("tıklama geçişi kapatılamadı: {e}");
        }
        if let Err(e) = win.set_focus() {
            tracing::warn!("adaya odak verilemedi: {e}");
        }
    }
}

/// Son tutan bırakınca stili geri yükler ve odak hâlâ adadaysa önceki pencereye
/// iade eder. Tutmayan biri bırakırsa hiçbir şey olmaz.
fn release_keyboard(app: &AppHandle, who: u8) {
    let state = app.state::<AppState>();
    let previous = {
        let mut g = state.productivity.keyboard.lock();
        if g.holders & who == 0 {
            return;
        }
        g.holders &= !who;
        if g.holders != 0 {
            return;
        }
        g.previous.take()
    };
    let own = island_raw(app);
    // Kullanıcı bu arada başka bir uygulamaya geçtiyse odak geri çekilmez.
    let island_has_focus = own.is_some() && state.services.window.foreground_window() == own;
    if let Some(raw) = own
        && let Err(e) = state.services.window.set_no_activate(raw, true)
    {
        tracing::warn!("ada odak almaz hâle döndürülemedi: {e}");
    }
    if island_has_focus
        && let Some(prev) = previous
        && let Err(e) = state.services.window.activate(prev)
    {
        tracing::debug!("önceki pencereye odak verilemedi: {e}");
    }
}

fn open_scratchpad(app: &AppHandle) {
    if productivity(app).scratch.open.swap(true, Ordering::SeqCst) {
        return;
    }
    grab_keyboard(app, HOLD_SCRATCHPAD);
    emit(app, "scratchpad://state", json!({ "open": true }));
}

/// Notu kaydeder ve klavye odağını bırakır.
fn close_scratchpad(app: &AppHandle) {
    let p = productivity(app);
    if !p.scratch.open.swap(false, Ordering::SeqCst) {
        return;
    }
    p.flush_scratchpad();
    release_keyboard(app, HOLD_SCRATCHPAD);
    emit(app, "scratchpad://state", json!({ "open": false }));
}

// ---------------------------------------------------------------- pano araması

fn search_open(app: &AppHandle) -> bool {
    productivity(app).keyboard.lock().holders & HOLD_SEARCH != 0
}

/// Pano arama kutusu odak aldı: klavye adaya gelir (Hızlı Not ile aynı yol).
#[tauri::command]
pub fn clipboard_search_focus(app: AppHandle) {
    if !search_open(&app) {
        grab_keyboard(&app, HOLD_SEARCH);
    }
}

/// Arama bitti (Esc, sekme değişti, yapıştırma): odak önceki pencereye döner.
#[tauri::command]
pub fn clipboard_search_blur(app: AppHandle) {
    release_keyboard(&app, HOLD_SEARCH);
}

/// Asistan panelindeki metin kutusu odak aldı: klavye adaya gelir.
#[tauri::command]
pub fn assistant_input_focus(app: AppHandle) {
    let held = productivity(&app).keyboard.lock().holders & HOLD_ASSISTANT != 0;
    if !held {
        grab_keyboard(&app, HOLD_ASSISTANT);
    }
}

/// Asistan kutusu bırakıldı: odak önceki pencereye döner.
#[tauri::command]
pub fn assistant_input_blur(app: AppHandle) {
    release_keyboard(&app, HOLD_ASSISTANT);
}

/// Global kısayol: pano sekmesini arama kutusu odaklı açar; açıksa kapatır.
pub fn toggle_clipboard_search(app: &AppHandle) {
    if search_open(app) {
        release_keyboard(app, HOLD_SEARCH);
        emit(app, "clipboard://open", json!({ "open": false }));
    } else {
        grab_keyboard(app, HOLD_SEARCH);
        emit(app, "clipboard://open", json!({ "open": true }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_only_shelf_prefixed_files() {
        let dir = std::env::temp_dir().join(format!("cova-shelf-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("cova-shelf-1.txt"), "a").unwrap();
        std::fs::write(dir.join("keep.txt"), "b").unwrap();
        remove_shelf_files(&dir);
        assert!(!dir.join("cova-shelf-1.txt").exists());
        assert!(dir.join("keep.txt").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn url_fragment_reads_back_original_url() {
        let dir = std::env::temp_dir().join(format!("cova-frag-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cova-shelf-2.url");
        std::fs::write(&path, "[InternetShortcut]\r\nURL=https://example.com/a\r\n").unwrap();
        let item = ShelfItem {
            id: 2,
            kind: cova_core::shelf::ShelfKind::Url,
            display_name: "example.com".into(),
            path: path.to_string_lossy().into_owned(),
            owned: true,
            preview: None,
            size_bytes: None,
            added_at_ms: 0,
        };
        assert_eq!(read_fragment_text(&item).unwrap(), "https://example.com/a");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
