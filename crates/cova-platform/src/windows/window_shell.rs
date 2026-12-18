use windows::Win32::Foundation::LPARAM;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, GWL_EXSTYLE, GetForegroundWindow, GetWindowLongPtrW,
    GetWindowThreadProcessId, IsIconic, IsWindow, SW_RESTORE, SetForegroundWindow,
    SetWindowLongPtrW, ShowWindow, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetWindow, GetWindowTextLengthW, GetWindowTextW, IsWindowVisible,
};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetWindowRect};
use windows::core::BOOL;

use crate::error::PlatformError;
use crate::native_logic::from_wide;
use crate::traits::WindowShell;
use crate::types::{AppWindow, RawWindow};

/// Win32 ile ada penceresi davranışları.
#[derive(Debug, Default)]
pub struct Win32WindowShell;

/// Uygulamalar sekmesinde en fazla bu kadar pencere listelenir.
const MAX_APP_WINDOWS: usize = 40;

unsafe extern "system" fn collect_top(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam`, `app_windows` içindeki yerel `Vec`'e işaret eder ve sayım
    // süresince yaşar.
    let list = unsafe { &mut *(lparam.0 as *mut Vec<HWND>) };
    list.push(hwnd);
    true.into()
}

/// Görev çubuğunda düğmesi olan sıradan bir uygulama penceresi mi?
fn is_switchable(h: HWND, own_pid: u32) -> Option<(String, u32)> {
    // SAFETY: Yalnızca okuma yapan sorgular; `h` sayımdan gelen bir üst düzey
    // penceredir (bu arada kapanmışsa sorgular başarısız olur ve atlanır).
    unsafe {
        if !IsWindowVisible(h).as_bool() {
            return None;
        }
        // Sahipli pencereler (iletişim kutuları) ve araç pencereleri görev
        // çubuğunda görünmez.
        if GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid()) {
            return None;
        }
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        if ex & (WS_EX_TOOLWINDOW.0 as isize) != 0 && ex & (WS_EX_APPWINDOW.0 as isize) == 0 {
            return None;
        }
        // Windows 11'de askıdaki UWP ve başka masaüstündeki pencereler "gizlenmiş"tir.
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(
            h,
            DWMWA_CLOAKED,
            std::ptr::from_mut(&mut cloaked).cast(),
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return None;
        }
        let len = GetWindowTextLengthW(h);
        if len <= 0 {
            return None;
        }
        let mut buf = vec![0u16; len as usize + 1];
        let n = GetWindowTextW(h, &mut buf);
        let title = from_wide(&buf[..(n.max(0) as usize).min(buf.len())]);
        if title.trim().is_empty() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&raw mut pid));
        if pid == own_pid {
            return None;
        }
        Some((title, pid))
    }
}

/// Yolun son parçası (`C:\...\chrome.exe` → `chrome.exe`).
fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/'])
        .next()
        .unwrap_or_default()
        .to_owned()
}

fn hwnd(w: RawWindow) -> HWND {
    HWND(w.0 as *mut core::ffi::c_void)
}

fn update_ex_style(w: RawWindow, set: isize, clear: isize) -> Result<(), PlatformError> {
    let h = hwnd(w);
    if h.0.is_null() {
        return Err(PlatformError::InvalidArgument(
            "boş pencere tanıtıcısı".into(),
        ));
    }
    // SAFETY: `h`, Tauri'nin verdiği ve uygulama boyunca yaşayan geçerli bir HWND'dir;
    // GetWindowLongPtrW/SetWindowLongPtrW yalnızca stil bitlerini okur/yazar.
    unsafe {
        let current = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let next = (current | set) & !clear;
        if next != current {
            SetWindowLongPtrW(h, GWL_EXSTYLE, next);
        }
    }
    Ok(())
}

impl WindowShell for Win32WindowShell {
    fn app_windows(&self) -> Vec<AppWindow> {
        let mut handles: Vec<HWND> = Vec::new();
        // SAFETY: Geri çağırma yalnızca yerel vektöre ekleme yapar; vektör çağrı
        // bitene kadar yaşar. Sayım Z sırasıyladır: en son kullanılan önce gelir.
        let own_pid = unsafe {
            let _ = EnumWindows(
                Some(collect_top),
                LPARAM(std::ptr::from_mut(&mut handles) as isize),
            );
            GetCurrentProcessId()
        };
        let mut out = Vec::new();
        for h in handles {
            let Some((title, pid)) = is_switchable(h, own_pid) else {
                continue;
            };
            let exe = super::foreground::process_image(pid)
                .map(|p| file_name(&p))
                .unwrap_or_default();
            // Masaüstünün kendisi (Explorer "Program Manager") bir uygulama değildir.
            if exe.eq_ignore_ascii_case("explorer.exe") && title == "Program Manager" {
                continue;
            }
            out.push(AppWindow {
                window: RawWindow(h.0 as isize),
                title,
                exe,
            });
            if out.len() >= MAX_APP_WINDOWS {
                break;
            }
        }
        out
    }

    fn pointer_in_window(&self, window: RawWindow) -> Option<(f64, f64)> {
        let h = hwnd(window);
        if h.0.is_null() {
            return None;
        }
        let mut cursor = POINT::default();
        let mut rect = RECT::default();
        // SAFETY: Yalnızca okuma yapan, her iş parçacığından çağrılabilen Win32
        // fonksiyonları; çıktılar yerel değişkenlere yazılır. Süreç monitör başına
        // DPI farkındadır, bu yüzden üçü de fiziksel piksel/aynı ölçekte döner.
        let dpi = unsafe {
            GetCursorPos(&raw mut cursor).ok()?;
            GetWindowRect(h, &raw mut rect).ok()?;
            GetDpiForWindow(h)
        };
        if dpi == 0 {
            return None;
        }
        let scale = f64::from(dpi) / 96.0;
        Some((
            f64::from(cursor.x - rect.left) / scale,
            f64::from(cursor.y - rect.top) / scale,
        ))
    }

    fn primary_button_down(&self) -> bool {
        // SAFETY: GetAsyncKeyState yan etkisizdir; en yüksek bit tuşun basılı olduğunu söyler.
        let state = unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) };
        (state as u16) & 0x8000 != 0
    }

    fn make_tool_window(&self, window: RawWindow) -> Result<(), PlatformError> {
        update_ex_style(
            window,
            (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) as isize,
            WS_EX_APPWINDOW.0 as isize,
        )
    }

    fn set_no_activate(&self, window: RawWindow, on: bool) -> Result<(), PlatformError> {
        let bit = WS_EX_NOACTIVATE.0 as isize;
        if on {
            update_ex_style(window, bit, 0)
        } else {
            update_ex_style(window, 0, bit)
        }
    }

    fn foreground_window(&self) -> Option<RawWindow> {
        // SAFETY: Salt okunur sorgu.
        let h = unsafe { GetForegroundWindow() };
        (!h.is_invalid()).then_some(RawWindow(h.0 as isize))
    }

    fn activate(&self, window: RawWindow) -> Result<(), PlatformError> {
        let h = hwnd(window);
        // SAFETY: Pencere önce `IsWindow` ile doğrulanır. Ön plan kısıtı aşılamazsa ön plan
        // iş parçacığına geçici olarak bağlanılır (yaygın, belgelenmiş yöntem) ve hemen
        // ayrılınır.
        unsafe {
            if h.0.is_null() || !IsWindow(Some(h)).as_bool() {
                return Err(PlatformError::InvalidArgument("pencere artık yok".into()));
            }
            if IsIconic(h).as_bool() {
                let _ = ShowWindow(h, SW_RESTORE);
            }
            if SetForegroundWindow(h).as_bool() {
                return Ok(());
            }
            let fg = GetForegroundWindow();
            let fg_thread = GetWindowThreadProcessId(fg, None);
            let me = GetCurrentThreadId();
            let attached = fg_thread != 0
                && fg_thread != me
                && AttachThreadInput(me, fg_thread, true).as_bool();
            let _ = BringWindowToTop(h);
            let ok = SetForegroundWindow(h).as_bool();
            let _ = SetFocus(Some(h));
            if attached {
                let _ = AttachThreadInput(me, fg_thread, false);
            }
            if ok {
                Ok(())
            } else {
                Err(PlatformError::Os("Windows ön plana geçişi reddetti".into()))
            }
        }
    }
}
