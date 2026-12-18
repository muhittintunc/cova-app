//! Yalnızca platform katmanında kullanılan tipler (arayüze gitmeyenler).

/// Yerel pencere tanıtıcısı (Windows'ta HWND değeri).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawWindow(pub isize);

/// Görev çubuğunda görünen, geçiş yapılabilir bir uygulama penceresi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppWindow {
    pub window: RawWindow,
    pub title: String,
    /// Yürütülebilir dosyanın adı (`chrome.exe`); okunamazsa boş.
    pub exe: String,
}

/// Bir yeteneğin bu platformdaki desteği. `Unsupported` olan kontrol arayüzde gösterilmez.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support {
    Full,
    Partial,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MuteScope {
    DefaultDevice,
    AllCaptureDevices,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorInfo {
    pub id: String,
    pub name: String,
    pub primary: bool,
}

pub use cova_core::fullscreen::FullscreenKind;

/// Ön plandaki pencere hakkında platformun bildirdiği bilgi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForegroundInfo {
    /// Normalize edilmiş exe adı (`game.exe`); okunamazsa boş.
    pub exe: String,
    pub fullscreen: FullscreenKind,
    /// Pencerenin bulunduğu monitörün cihaz adı (`\\.\DISPLAY1`); bilinmiyorsa boş.
    pub monitor: String,
}
