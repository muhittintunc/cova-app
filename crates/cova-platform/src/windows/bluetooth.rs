//! Bluetooth bağlanma/ayrılma bildirimleri (ARCHITECTURE.md §8.E).
//!
//! Eşleştirilmiş klasik ve BLE cihazlar için bir `DeviceWatcher` açılır. Filtre
//! `IsConnected = True` içerdiği için Windows bağlanan cihazı `Added`, ayrılanı
//! `Removed` olarak bildirir; yoklama gerekmez.
//!
//! İlk numaralandırmadaki cihazlar (uygulama açılırken zaten bağlı olanlar) kapsül
//! göstermez; uç noktalar ad bazında `ConnectionTracker` ile sayılır. Pil yüzdesi Windows'un genel API'sinde
//! güvenilir olmadığı için `None` bildirilir.

use std::sync::Arc;

use parking_lot::Mutex;
use tokio::sync::broadcast;
use windows::Devices::Enumeration::{
    DeviceInformation, DeviceInformationKind, DeviceInformationUpdate, DeviceWatcher,
};
use windows::Foundation::TypedEventHandler;
use windows::core::{HSTRING, IInspectable};

use cova_core::model::BluetoothEvent;

use super::com::{ensure_mta, os};
use crate::error::PlatformError;
use crate::native_logic::ConnectionTracker;
use crate::traits::BluetoothMonitor;

const CHANNEL: usize = 16;

/// Eşleştirilmiş ve bağlı Bluetooth uç noktaları (klasik + BLE).
const AQS: &str = "(System.Devices.Aep.ProtocolId:=\"{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}\" \
OR System.Devices.Aep.ProtocolId:=\"{bb7bb05e-5972-42b5-94fc-76eaa7084d49}\") \
AND System.Devices.Aep.IsPaired:=System.StructuredQueryType.Boolean#True \
AND System.Devices.Aep.IsConnected:=System.StructuredQueryType.Boolean#True";

/// Bluetooth izleyici. `DeviceWatcher` yapı yaşadıkça çalışır.
pub struct BluetoothWatcher {
    tx: broadcast::Sender<BluetoothEvent>,
    watcher: Mutex<DeviceWatcher>,
}

impl std::fmt::Debug for BluetoothWatcher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BluetoothWatcher").finish_non_exhaustive()
    }
}

impl BluetoothWatcher {
    pub fn new() -> Result<Self, PlatformError> {
        ensure_mta()?;
        let tx = broadcast::channel(CHANNEL).0;
        let state = Arc::new(Mutex::new(ConnectionTracker::default()));
        let watcher = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(
            &HSTRING::from(AQS),
            None,
            DeviceInformationKind::AssociationEndpoint,
        )
        .map_err(os)?;

        let (s, t) = (Arc::clone(&state), tx.clone());
        watcher
            .Added(&TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(
                move |_, info| {
                    let info = info.ok()?;
                    let event = s
                        .lock()
                        .add(info.Id()?.to_string(), info.Name()?.to_string());
                    if let Some(e) = event {
                        let _ = t.send(e);
                    }
                    Ok(())
                },
            ))
            .map_err(os)?;

        let (s, t) = (Arc::clone(&state), tx.clone());
        watcher
            .Removed(
                &TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(
                    move |_, update| {
                        let id = update.ok()?.Id()?.to_string();
                        let event = s.lock().remove(&id);
                        if let Some(e) = event {
                            let _ = t.send(e);
                        }
                        Ok(())
                    },
                ),
            )
            .map_err(os)?;

        // Bu filtrede özellik değişimleri ilgilenmediğimiz alanlardır; yine de
        // Windows `Updated` işleyicisi olmadan `Added`/`Removed` göndermez.
        watcher
            .Updated(
                &TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(|_, _| Ok(())),
            )
            .map_err(os)?;

        let s = Arc::clone(&state);
        watcher
            .EnumerationCompleted(&TypedEventHandler::<DeviceWatcher, IInspectable>::new(
                move |_, _| {
                    s.lock().ready = true;
                    Ok(())
                },
            ))
            .map_err(os)?;

        watcher.Start().map_err(os)?;
        Ok(Self {
            tx,
            watcher: Mutex::new(watcher),
        })
    }
}

impl Drop for BluetoothWatcher {
    fn drop(&mut self) {
        let _ = self.watcher.lock().Stop();
    }
}

impl BluetoothMonitor for BluetoothWatcher {
    fn subscribe(&self) -> broadcast::Receiver<BluetoothEvent> {
        self.tx.subscribe()
    }
}
