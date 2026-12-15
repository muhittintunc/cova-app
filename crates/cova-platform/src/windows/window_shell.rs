use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, GWL_EXSTYLE, GetForegroundWindow, GetWindowLongPtrW,
    GetWindowThreadProcessId, IsIconic, IsWindow, SW_RESTORE, SetForegroundWindow,
    SetWindowLongPtrW, ShowWindow, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

use crate::error::PlatformError;
use crate::traits::WindowShell;
use crate::types::RawWindow;

/// Win32 ile ada penceresi davranışları.
#[derive(Debug, Default)]
pub struct Win32WindowShell;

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
