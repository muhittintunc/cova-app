//! Monitör listesi ve monitör bilgisi (ekran ve ön plan modülleri ortak kullanır).
//!
//! Monitörler cihaz adlarıyla (`\\.\DISPLAY1`) tanımlanır. Tauri'nin `Monitor::name`
//! değeri de aynı adı döndürdüğü için ada penceresinin monitörüyle doğrudan eşleşir.

use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;
use windows::core::BOOL;

use cova_core::fullscreen::PixelRect;

use crate::native_logic::from_wide;

/// Bir monitörün özeti.
#[derive(Debug, Clone)]
pub struct MonitorEntry {
    pub handle: HMONITOR,
    pub device: String,
    pub primary: bool,
    pub rect: PixelRect,
}

pub fn rect(r: RECT) -> PixelRect {
    PixelRect {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

/// `HMONITOR` için cihaz adı, birincil olup olmadığı ve sınırları.
pub fn describe(handle: HMONITOR) -> Option<MonitorEntry> {
    let mut info = MONITORINFOEXW {
        monitorInfo: MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFOEXW>() as u32,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: `cbSize` genişletilmiş yapıyı bildirir; Windows yalnızca bu yapıya yazar.
    let ok = unsafe { GetMonitorInfoW(handle, (&mut info as *mut MONITORINFOEXW).cast()) };
    if !ok.as_bool() {
        return None;
    }
    Some(MonitorEntry {
        handle,
        device: from_wide(&info.szDevice),
        primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
        rect: rect(info.monitorInfo.rcMonitor),
    })
}

unsafe extern "system" fn collect(
    handle: HMONITOR,
    _hdc: HDC,
    _clip: *mut RECT,
    data: LPARAM,
) -> BOOL {
    // SAFETY: `data`, `all()` içindeki ve bu çağrı süresince yaşayan Vec'i gösterir.
    if let Some(list) = unsafe { (data.0 as *mut Vec<HMONITOR>).as_mut() } {
        list.push(handle);
    }
    BOOL::from(true)
}

/// Bağlı tüm monitörler; birincil ilk sıradadır.
pub fn all() -> Vec<MonitorEntry> {
    let mut handles: Vec<HMONITOR> = Vec::new();
    // SAFETY: Geri çağırma yalnızca bu çağrı süresince çalışır ve `handles`'a yazar.
    let _ = unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(collect),
            LPARAM((&mut handles as *mut Vec<HMONITOR>) as isize),
        )
    };
    let mut out: Vec<MonitorEntry> = handles.into_iter().filter_map(describe).collect();
    out.sort_by(|a, b| b.primary.cmp(&a.primary).then(a.device.cmp(&b.device)));
    out
}
