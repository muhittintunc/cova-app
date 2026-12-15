//! Güç ve pil durumu (ARCHITECTURE.md §8.E).
//!
//! `GetSystemPowerStatus` 3 sn'de bir yoklanır ve yalnızca değişince yayınlanır.
//! %20 eşiği ve "boşalma döngüsü başına bir uyarı" kuralı `cova-core` hakemindedir;
//! bu modül yalnızca ham durumu bildirir.

use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use tokio::sync::broadcast;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

use cova_core::model::PowerState;

use crate::error::PlatformError;
use crate::native_logic::power_from_raw;
use crate::traits::PowerMonitor;

const POLL: Duration = Duration::from_secs(3);
const CHANNEL: usize = 8;

fn read() -> Option<PowerState> {
    let mut raw = SYSTEM_POWER_STATUS::default();
    // SAFETY: Yerel yapıya yazar.
    unsafe { GetSystemPowerStatus(&mut raw) }.ok()?;
    Some(power_from_raw(
        raw.ACLineStatus,
        raw.BatteryFlag,
        raw.BatteryLifePercent,
    ))
}

/// Güç izleyici.
#[derive(Debug)]
pub struct SystemPower {
    tx: broadcast::Sender<PowerState>,
    current: Arc<Mutex<PowerState>>,
}

impl SystemPower {
    pub fn new() -> Result<Self, PlatformError> {
        let first = read().ok_or(PlatformError::Unsupported("güç durumu okunamadı"))?;
        let tx = broadcast::channel(CHANNEL).0;
        let current = Arc::new(Mutex::new(first));
        let (t, c) = (tx.clone(), Arc::clone(&current));
        std::thread::Builder::new()
            .name("cova-power".into())
            .spawn(move || {
                loop {
                    std::thread::sleep(POLL);
                    let Some(next) = read() else { continue };
                    let changed = {
                        let mut cur = c.lock();
                        let changed = *cur != next;
                        *cur = next;
                        changed
                    };
                    if changed {
                        let _ = t.send(next);
                    }
                }
            })
            .map_err(|e| PlatformError::Os(e.to_string()))?;
        Ok(Self { tx, current })
    }
}

impl PowerMonitor for SystemPower {
    fn subscribe(&self) -> broadcast::Receiver<PowerState> {
        self.tx.subscribe()
    }

    fn current(&self) -> PowerState {
        *self.current.lock()
    }
}
