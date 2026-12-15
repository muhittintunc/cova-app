//! Ön plan penceresi ve tam ekran algısı (ARCHITECTURE.md §7.7).
//!
//! `SetWinEventHook` ile ön plan değişimi (`EVENT_SYSTEM_FOREGROUND`) ve ön plan
//! penceresinin taşınması/boyutlanması (`EVENT_OBJECT_LOCATIONCHANGE`, yalnızca
//! ön plan penceresinin kendisi) dinlenir. Exclusive D3D tam ekran ve sunum modu
//! bazen pencere olayı üretmeden başladığı için 2 sn'lik bir zamanlayıcı
//! `SHQueryUserNotificationState` değerini de yoklar.
//!
//! Sınıflandırma (`classify`, `covers_monitor`, `is_shell_window`) ve politika
//! (`decide`) `cova-core::fullscreen` içindedir; bu modül yalnızca ham bilgiyi toplar.
//! Cova'nın kendi pencereleri ön plana geçtiğinde önceki durum korunur.

use std::sync::OnceLock;

use parking_lot::Mutex;
use tokio::sync::broadcast;
use windows::Win32::Foundation::{CloseHandle, HWND, RECT};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::Shell::SHQueryUserNotificationState;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_OBJECT_LOCATIONCHANGE, EVENT_SYSTEM_FOREGROUND, GetClassNameW,
    GetForegroundWindow, GetMessageW, GetWindowRect, GetWindowThreadProcessId, MSG, OBJID_WINDOW,
    SetTimer, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_TIMER,
};
use windows::core::PWSTR;

use cova_core::fullscreen::{
    FullscreenKind, classify, covers_monitor, is_shell_window, normalize_exe,
};

use super::monitors;
use crate::error::PlatformError;
use crate::native_logic::from_wide;
use crate::traits::ForegroundMonitor;
use crate::types::ForegroundInfo;

const CHANNEL: usize = 16;
const POLL_MS: u32 = 2000;

struct Emitter {
    tx: broadcast::Sender<ForegroundInfo>,
    own_pid: u32,
    last: Mutex<Option<ForegroundInfo>>,
    /// Son pencere ve exe adı: konum olaylarında süreci yeniden açmamak için.
    exe_cache: Mutex<(isize, String)>,
}

static EMITTER: OnceLock<Emitter> = OnceLock::new();

impl Emitter {
    fn exe_of(&self, hwnd: HWND, pid: u32) -> String {
        {
            let cache = self.exe_cache.lock();
            if cache.0 == hwnd.0 as isize && !cache.1.is_empty() {
                return cache.1.clone();
            }
        }
        let exe = process_image(pid)
            .map(|p| normalize_exe(&p))
            .unwrap_or_default();
        *self.exe_cache.lock() = (hwnd.0 as isize, exe.clone());
        exe
    }

    fn refresh(&self) {
        let Some(info) = self.compute() else { return };
        let mut last = self.last.lock();
        if last.as_ref() != Some(&info) {
            *last = Some(info.clone());
            drop(last);
            let _ = self.tx.send(info);
        }
    }

    fn compute(&self) -> Option<ForegroundInfo> {
        // SAFETY: Salt okunur pencere sorguları; tüm çıktılar yerel değişkenlere yazılır.
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_invalid() {
                return None;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == self.own_pid {
                return None;
            }
            let mut class = [0u16; 256];
            let len = GetClassNameW(hwnd, &mut class).max(0) as usize;
            let class = from_wide(&class[..len.min(class.len())]);
            let monitor = monitors::describe(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST));
            let mut rect = RECT::default();
            let covers = GetWindowRect(hwnd, &mut rect).is_ok()
                && monitor
                    .as_ref()
                    .is_some_and(|m| covers_monitor(monitors::rect(rect), m.rect));
            let quns = SHQueryUserNotificationState().map(|q| q.0).unwrap_or(0);
            let fullscreen: FullscreenKind = classify(quns, covers, is_shell_window(&class));
            Some(ForegroundInfo {
                exe: self.exe_of(hwnd, pid),
                fullscreen,
                monitor: monitor.map(|m| m.device).unwrap_or_default(),
            })
        }
    }
}

pub(super) fn process_image(pid: u32) -> Option<String> {
    // SAFETY: Tanıtıcı yalnızca sorgu hakkıyla açılır ve her yolda kapatılır.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as u32;
        let result = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(handle);
        result.ok()?;
        Some(from_wide(&buf[..(size as usize).min(buf.len())]))
    }
}

unsafe extern "system" fn on_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if event == EVENT_OBJECT_LOCATIONCHANGE {
        // SAFETY: Salt okunur sorgu.
        let foreground = unsafe { GetForegroundWindow() };
        if id_object != OBJID_WINDOW.0 || hwnd != foreground {
            return;
        }
    }
    if let Some(e) = EMITTER.get() {
        e.refresh();
    }
}

/// Ön plan izleyici. Kanca iş parçacığı uygulama boyunca yaşar.
#[derive(Debug)]
pub struct ForegroundWatcher {
    tx: broadcast::Sender<ForegroundInfo>,
}

impl ForegroundWatcher {
    pub fn new() -> Result<Self, PlatformError> {
        if let Some(e) = EMITTER.get() {
            return Ok(Self { tx: e.tx.clone() });
        }
        let tx = broadcast::channel(CHANNEL).0;
        let emitter = Emitter {
            tx: tx.clone(),
            // SAFETY: Basit süreç kimliği sorgusu.
            own_pid: unsafe { GetCurrentProcessId() },
            last: Mutex::new(None),
            exe_cache: Mutex::new((0, String::new())),
        };
        if EMITTER.set(emitter).is_err() {
            return EMITTER
                .get()
                .map(|e| Self { tx: e.tx.clone() })
                .ok_or(PlatformError::Os("ön plan izleyici başlatılamadı".into()));
        }
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<bool>();
        std::thread::Builder::new()
            .name("cova-foreground".into())
            .spawn(move || hook_thread(ready_tx))
            .map_err(|e| PlatformError::Os(e.to_string()))?;
        match ready_rx.recv() {
            Ok(true) => Ok(Self { tx }),
            _ => Err(PlatformError::Os("SetWinEventHook başarısız".into())),
        }
    }
}

fn hook_thread(ready: std::sync::mpsc::Sender<bool>) {
    let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
    // SAFETY: Kancalar ve zamanlayıcı bu iş parçacığına bağlıdır; geri çağırmalar
    // aşağıdaki mesaj döngüsünde, yine bu iş parçacığında çalışır.
    unsafe {
        let fg = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(on_event),
            0,
            0,
            flags,
        );
        let loc = SetWinEventHook(
            EVENT_OBJECT_LOCATIONCHANGE,
            EVENT_OBJECT_LOCATIONCHANGE,
            None,
            Some(on_event),
            0,
            0,
            flags,
        );
        let ok = !fg.is_invalid() && !loc.is_invalid();
        let _ = ready.send(ok);
        if !ok {
            return;
        }
        SetTimer(None, 1, POLL_MS, None);
        if let Some(e) = EMITTER.get() {
            e.refresh();
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_TIMER {
                if let Some(e) = EMITTER.get() {
                    e.refresh();
                }
                continue;
            }
            DispatchMessageW(&msg);
        }
    }
}

impl ForegroundMonitor for ForegroundWatcher {
    fn subscribe(&self) -> broadcast::Receiver<ForegroundInfo> {
        self.tx.subscribe()
    }
}
