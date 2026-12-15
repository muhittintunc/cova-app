//! Olay tabanlı pano izleme (Modül E, Karar K9).
//!
//! Ayrı bir iş parçacığında yalnızca mesaj alan (`HWND_MESSAGE`) bir pencere açılır
//! ve `AddClipboardFormatListener` ile kaydolur. Her `WM_CLIPBOARDUPDATE` olayında:
//! 1. Dışlama biçimleri (`ExcludeClipboardContentFromMonitorProcessing`,
//!    `Clipboard Viewer Ignore`, `CanIncludeInClipboardHistory = 0`) varsa içerik
//!    **hiç okunmaz**; yalnızca "dışlandı" bilgisi yayınlanır.
//! 2. Aksi halde `CF_HDROP` veya `CF_UNICODETEXT` okunur; ön plandaki uygulamanın exe
//!    adı eklenir. Kara liste kararı `cova_core::clipboard::decide` içindedir.
//!
//! Yazma işlemleri aynı pencereyi pano sahibi olarak kullanır (`OpenClipboard(NULL)`
//! ile `SetClipboardData` başarısız olur).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::broadcast;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::System::Ole::{CF_HDROP, CF_UNICODETEXT};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VIRTUAL_KEY, VK_CONTROL, VK_V,
};
use windows::Win32::UI::Shell::{DROPFILES, DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetForegroundWindow, GetMessageW,
    GetWindowThreadProcessId, HWND_MESSAGE, MSG, RegisterClassW, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_CLIPBOARDUPDATE, WNDCLASSW,
};
use windows::core::w;

use cova_core::clipboard::{ClipboardCapture, MAX_CLIP_FILES, MAX_CLIP_TEXT_BYTES};

use super::foreground::process_image;
use crate::error::PlatformError;
use crate::native_logic::from_wide;
use crate::traits::ClipboardService;

const CHANNEL: usize = 32;
const OPEN_RETRIES: u32 = 6;
const OPEN_RETRY_DELAY: Duration = Duration::from_millis(15);

static TX: OnceLock<broadcast::Sender<ClipboardCapture>> = OnceLock::new();
/// Dinleyici penceresi (0: henüz yok).
static LISTENER: AtomicIsize = AtomicIsize::new(0);
/// Ayarlardan pano geçmişi kapatıldığında içerik hiç okunmaz.
static PAUSED: AtomicBool = AtomicBool::new(false);

struct Formats {
    exclude: u32,
    viewer_ignore: u32,
    can_include: u32,
}

fn formats() -> &'static Formats {
    static F: OnceLock<Formats> = OnceLock::new();
    F.get_or_init(|| {
        // SAFETY: Sabit adlarla biçim kaydı; aynı ad her zaman aynı kimliği döner.
        unsafe {
            Formats {
                exclude: RegisterClipboardFormatW(w!(
                    "ExcludeClipboardContentFromMonitorProcessing"
                )),
                viewer_ignore: RegisterClipboardFormatW(w!("Clipboard Viewer Ignore")),
                can_include: RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory")),
            }
        }
    })
}

fn available(format: u32) -> bool {
    // SAFETY: Salt okunur sorgu.
    format != 0 && unsafe { IsClipboardFormatAvailable(format) }.is_ok()
}

/// Pano açıkken çağrılmalıdır.
unsafe fn read_u32(format: u32) -> Option<u32> {
    // SAFETY: Tanıtıcı pano açıkken geçerlidir; boyut kontrolünden sonra okunur.
    unsafe {
        let handle = GetClipboardData(format).ok()?;
        let global = HGLOBAL(handle.0);
        if GlobalSize(global) < 4 {
            return None;
        }
        let ptr = GlobalLock(global) as *const u32;
        if ptr.is_null() {
            return None;
        }
        let value = ptr.read_unaligned();
        let _ = GlobalUnlock(global);
        Some(value)
    }
}

/// Pano açıkken çağrılmalıdır. `Err(())`: sınırı aşıyor.
unsafe fn read_text() -> Result<Option<String>, ()> {
    // SAFETY: Tanıtıcı pano açıkken geçerlidir; okunan uzunluk GlobalSize ile sınırlıdır.
    unsafe {
        let Ok(handle) = GetClipboardData(u32::from(CF_UNICODETEXT.0)) else {
            return Ok(None);
        };
        let global = HGLOBAL(handle.0);
        let bytes = GlobalSize(global);
        // UTF-16'da bir karakter en fazla 3 UTF-8 baytına denk gelir; kaba sınır.
        if bytes / 2 > MAX_CLIP_TEXT_BYTES {
            return Err(());
        }
        let ptr = GlobalLock(global) as *const u16;
        if ptr.is_null() {
            return Ok(None);
        }
        let units = std::slice::from_raw_parts(ptr, bytes / 2);
        let text = from_wide(units);
        let _ = GlobalUnlock(global);
        Ok(Some(text))
    }
}

/// Pano açıkken çağrılmalıdır.
unsafe fn read_files() -> Result<Vec<String>, ()> {
    // SAFETY: HDROP pano açıkken geçerlidir; her yol için tampon tam boyutta ayrılır.
    unsafe {
        let Ok(handle) = GetClipboardData(u32::from(CF_HDROP.0)) else {
            return Ok(Vec::new());
        };
        let hdrop = HDROP(handle.0);
        let count = DragQueryFileW(hdrop, u32::MAX, None);
        if count as usize > MAX_CLIP_FILES {
            return Err(());
        }
        let mut out = Vec::with_capacity(count as usize);
        for i in 0..count {
            let len = DragQueryFileW(hdrop, i, None) as usize;
            let mut buf = vec![0u16; len + 1];
            DragQueryFileW(hdrop, i, Some(&mut buf));
            out.push(from_wide(&buf[..len]));
        }
        Ok(out)
    }
}

fn foreground_exe() -> Option<String> {
    // SAFETY: Salt okunur pencere sorguları.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_invalid() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == GetCurrentProcessId() {
            return None;
        }
        process_image(pid)
    }
}

fn open(owner: Option<HWND>) -> bool {
    for _ in 0..OPEN_RETRIES {
        // SAFETY: Başarılı her açılış `close` ile kapatılır.
        if unsafe { OpenClipboard(owner) }.is_ok() {
            return true;
        }
        std::thread::sleep(OPEN_RETRY_DELAY);
    }
    false
}

fn close() {
    // SAFETY: Yalnızca `open` başarılı olduktan sonra çağrılır.
    let _ = unsafe { CloseClipboard() };
}

fn capture() -> Option<ClipboardCapture> {
    let f = formats();
    let mut cap = ClipboardCapture {
        foreground_exe: foreground_exe(),
        ..ClipboardCapture::default()
    };
    // Biçim sorguları pano açılmadan yapılabilir; dışlanan içerik hiç okunmaz.
    if available(f.exclude) || available(f.viewer_ignore) {
        cap.excluded_format = true;
        return Some(cap);
    }
    if !open(None) {
        tracing::debug!("pano meşgul, bu değişiklik atlandı");
        return None;
    }
    // SAFETY: Pano bu blok boyunca açıktır.
    unsafe {
        if available(f.can_include) {
            cap.can_include_in_history = read_u32(f.can_include);
        }
        if cap.can_include_in_history != Some(0) {
            match read_files() {
                Ok(files) => cap.files = files,
                Err(()) => cap.too_large = true,
            }
            if cap.files.is_empty() && !cap.too_large {
                match read_text() {
                    Ok(text) => cap.text = text,
                    Err(()) => cap.too_large = true,
                }
            }
        }
    }
    close();
    Some(cap)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_CLIPBOARDUPDATE {
        if PAUSED.load(Ordering::Relaxed) {
            return LRESULT(0);
        }
        if let (Some(tx), Some(cap)) = (TX.get(), capture()) {
            let _ = tx.send(cap);
        }
        return LRESULT(0);
    }
    // SAFETY: Varsayılan işleyiciye aynı argümanlarla devredilir.
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

fn listener_thread(ready: std::sync::mpsc::Sender<Result<isize, String>>) {
    // SAFETY: Pencere ve kayıt bu iş parçacığına bağlıdır; mesajlar aşağıdaki döngüde
    // yine bu iş parçacığında işlenir.
    unsafe {
        let instance = match GetModuleHandleW(None) {
            Ok(m) => m,
            Err(e) => {
                let _ = ready.send(Err(e.to_string()));
                return;
            }
        };
        let class = w!("CovaClipboardListener");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = match CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!("Cova Clipboard"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance.into()),
            None,
        ) {
            Ok(h) => h,
            Err(e) => {
                let _ = ready.send(Err(e.to_string()));
                return;
            }
        };
        if let Err(e) = AddClipboardFormatListener(hwnd) {
            let _ = ready.send(Err(e.to_string()));
            return;
        }
        let _ = ready.send(Ok(hwnd.0 as isize));
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            DispatchMessageW(&msg);
        }
    }
}

fn wide_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// `CF_HDROP` için DROPFILES başlığı + çift NUL ile biten geniş yollar.
fn hdrop_bytes(paths: &[String]) -> Vec<u8> {
    let header = std::mem::size_of::<DROPFILES>();
    let mut wide: Vec<u16> = Vec::new();
    for p in paths {
        wide.extend(p.encode_utf16());
        wide.push(0);
    }
    wide.push(0);
    let mut out = vec![0u8; header];
    let df = DROPFILES {
        pFiles: header as u32,
        fWide: true.into(),
        ..Default::default()
    };
    // SAFETY: `out` tam olarak `DROPFILES` boyutundadır; hizasız yazma kullanılır.
    unsafe { std::ptr::write_unaligned(out.as_mut_ptr().cast::<DROPFILES>(), df) };
    for u in wide {
        out.extend_from_slice(&u.to_le_bytes());
    }
    out
}

/// Windows panosu. `start` çağrılmadan da yazma yapılabilir; gerekirse dinleyici açılır.
#[derive(Debug)]
pub struct Win32Clipboard {
    tx: broadcast::Sender<ClipboardCapture>,
}

impl Win32Clipboard {
    pub fn new() -> Self {
        let tx = TX.get_or_init(|| broadcast::channel(CHANNEL).0).clone();
        Self { tx }
    }

    fn owner(&self) -> Result<HWND, PlatformError> {
        self.start()?;
        let raw = LISTENER.load(Ordering::SeqCst);
        if raw == 0 {
            return Err(PlatformError::Os("pano penceresi yok".into()));
        }
        Ok(HWND(raw as *mut core::ffi::c_void))
    }

    fn set(&self, format: u32, bytes: &[u8]) -> Result<(), PlatformError> {
        let owner = self.owner()?;
        if !open(Some(owner)) {
            return Err(PlatformError::Os("pano başka bir uygulamada açık".into()));
        }
        // SAFETY: Pano açıktır; bellek ayrılır, doldurulur ve başarıyla verilirse sahipliği
        // sisteme geçer, aksi halde serbest bırakılır.
        let result = unsafe {
            (|| -> Result<(), PlatformError> {
                EmptyClipboard().map_err(|e| PlatformError::Os(e.to_string()))?;
                let global = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1))
                    .map_err(|e| PlatformError::Os(e.to_string()))?;
                let ptr = GlobalLock(global) as *mut u8;
                if ptr.is_null() {
                    let _ = GlobalFree(Some(global));
                    return Err(PlatformError::Os("GlobalLock başarısız".into()));
                }
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
                let _ = GlobalUnlock(global);
                if let Err(e) = SetClipboardData(format, Some(HANDLE(global.0))) {
                    let _ = GlobalFree(Some(global));
                    return Err(PlatformError::Os(e.to_string()));
                }
                Ok(())
            })()
        };
        close();
        result
    }
}

impl Default for Win32Clipboard {
    fn default() -> Self {
        Self::new()
    }
}

fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    KEYBD_EVENT_FLAGS(0)
                },
                ..Default::default()
            },
        },
    }
}

#[async_trait]
impl ClipboardService for Win32Clipboard {
    fn subscribe(&self) -> broadcast::Receiver<ClipboardCapture> {
        self.tx.subscribe()
    }

    fn start(&self) -> Result<(), PlatformError> {
        static STARTED: OnceLock<Result<(), String>> = OnceLock::new();
        let r = STARTED.get_or_init(|| {
            let (ready_tx, ready_rx) = std::sync::mpsc::channel();
            std::thread::Builder::new()
                .name("cova-clipboard".into())
                .spawn(move || listener_thread(ready_tx))
                .map_err(|e| e.to_string())?;
            let hwnd = ready_rx.recv().map_err(|e| e.to_string())??;
            LISTENER.store(hwnd, Ordering::SeqCst);
            Ok(())
        });
        r.clone().map_err(PlatformError::Os)
    }

    fn set_paused(&self, paused: bool) {
        PAUSED.store(paused, Ordering::Relaxed);
    }

    async fn write_text(&self, text: &str) -> Result<(), PlatformError> {
        let wide = wide_nul(text);
        let bytes: Vec<u8> = wide.iter().flat_map(|u| u.to_le_bytes()).collect();
        self.set(u32::from(CF_UNICODETEXT.0), &bytes)
    }

    async fn write_files(&self, paths: &[String]) -> Result<(), PlatformError> {
        if paths.is_empty() {
            return Err(PlatformError::InvalidArgument("dosya yok".into()));
        }
        self.set(u32::from(CF_HDROP.0), &hdrop_bytes(paths))
    }

    fn send_paste(&self) -> Result<(), PlatformError> {
        let inputs = [
            key(VK_CONTROL, false),
            key(VK_V, false),
            key(VK_V, true),
            key(VK_CONTROL, true),
        ];
        // SAFETY: Girdi dizisi yerel ve doğru boyuttadır.
        let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
        if sent as usize == inputs.len() {
            Ok(())
        } else {
            Err(PlatformError::Os(
                "SendInput reddedildi (yükseltilmiş bir pencere olabilir)".into(),
            ))
        }
    }
}
