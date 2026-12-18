//! Windows'a özgü uygulamalar. Bu modül yalnızca `target_os = "windows"` için derlenir.
//!
//! Faz 1: `WindowShell`. Faz 2: SMTC, Core Audio + IPolicyConfig, gizlilik, parlaklık,
//! güç, Bluetooth, ön plan/tam ekran (ARCHITECTURE.md §5.3). Faz 4: pano, DPAPI, raf
//! bırakma hedefi (§23).

mod audio;
mod bluetooth;
mod clipboard;
mod com;
mod credentials;
mod display;
mod dpapi;
mod drop_target;
mod foreground;
mod monitors;
mod policy_config;
mod power;
mod privacy;
mod smtc;
mod toast;
mod window_shell;

pub use audio::CoreAudio;
pub use bluetooth::BluetoothWatcher;
pub use clipboard::Win32Clipboard;
pub use com::ensure_mta;
pub use credentials::CredentialStore;
pub use display::Brightness;
pub use dpapi::Dpapi;
pub use drop_target::OleShelfDrop;
pub use foreground::ForegroundWatcher;
pub use power::SystemPower;
pub use privacy::RegistryPrivacy;
pub use smtc::SmtcMedia;
pub use toast::show_toast;
pub use window_shell::Win32WindowShell;
