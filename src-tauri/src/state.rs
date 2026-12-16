//! Uygulama boyunca paylaşılan durum.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use cova_core::island::PointerTracker;
use cova_core::license::Entitlements;
use cova_core::settings::{Settings, SettingsStore};
use cova_platform::PlatformServices;
use cova_platform::runtime::RuntimeHandle;
use parking_lot::Mutex;

use crate::productivity::Productivity;
use crate::settings_io::SettingsSaver;

pub struct AppState {
    pub services: PlatformServices,
    pub bridge: cova_bridge::Bridge,
    pub runtime: RuntimeHandle,
    pub settings: Mutex<Settings>,
    pub store: SettingsStore,
    pub saver: SettingsSaver,
    pub pointer: Arc<Mutex<PointerTracker>>,
    /// Adanın kenar yerleşimi ve süren yatay sürükleme.
    pub dock: Mutex<crate::window::DockState>,
    pub island_visible: AtomicBool,
    pub shutting_down: Arc<AtomicBool>,
    pub productivity: Arc<Productivity>,
    /// Rust'taki asıl özellik kapısı (§12.4).
    pub license: Mutex<Entitlements>,
}

impl AppState {
    pub fn settings(&self) -> Settings {
        self.settings.lock().clone()
    }

    pub fn is_visible(&self) -> bool {
        self.island_visible.load(Ordering::Relaxed)
    }
}
