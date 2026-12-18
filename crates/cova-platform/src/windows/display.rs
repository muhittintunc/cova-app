//! Ekran parlaklığı (ARCHITECTURE.md §8.E).
//!
//! İki yol vardır ve ikisi de `Support::Partial`'dır, çünkü her donanımda çalışmaz:
//! - **DDC/CI** (`dxva2`): harici monitörler. Monitör menüsünde DDC/CI kapalıysa veya
//!   bağlantı (bazı dock/HDMI çeviricileri) desteklemiyorsa okunamaz.
//! - **WMI** (`root\WMI`, `WmiMonitorBrightness`): dizüstü dahili paneller.
//!
//! WMI paneli `\\.\DISPLAYn` adına güvenilir biçimde eşlenemediği için, DDC/CI
//! yanıtı vermeyen ilk monitöre (birincilse öncelikle ona) atanır. Hiçbir yol
//! çalışmayan monitörde parlaklık `None` olur ve arayüz kaydırıcıyı göstermez.
//!
//! Tüm çağrılar tek bir `cova-display` iş parçacığında yapılır (DDC tanıtıcıları
//! iş parçacıkları arasında taşınmaz). Windows parlaklık değişimini bildirmediği
//! için değer yoklanır: WMI 2 sn'de bir (birkaç ms), DDC/CI 10 sn'de bir (I²C
//! yavaştır). Cova'nın kendi değişiklikleri anında yayınlanır.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use parking_lot::Mutex;
use tokio::sync::{broadcast, oneshot};
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, PHYSICAL_MONITOR, SetMonitorBrightness,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, CoSetProxyBlanket, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL,
    RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::System::Wmi::{
    IWbemClassObject, IWbemLocator, IWbemServices, WBEM_FLAG_FORWARD_ONLY,
    WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_FLAG_RETURN_WBEM_COMPLETE, WBEM_INFINITE, WbemLocator,
};
use windows::core::{BSTR, PCWSTR, w};

use cova_core::model::BrightnessState;

use super::com::{ensure_mta, os};
use super::monitors;
use crate::error::PlatformError;
use crate::native_logic::{ddc_to_level, level_to_ddc, level_to_percent, percent_to_level};
use crate::traits::DisplayControl;
use crate::types::{MonitorInfo, Support};

const CHANNEL: usize = 16;
const TICK: Duration = Duration::from_secs(2);
const DDC_POLL: Duration = Duration::from_secs(10);
const RESCAN: Duration = Duration::from_secs(30);

enum Req {
    Monitors(oneshot::Sender<Vec<MonitorInfo>>),
    Get(String, oneshot::Sender<Result<Option<f32>, PlatformError>>),
    Set(String, f32, oneshot::Sender<Result<(), PlatformError>>),
}

/// Parlaklık servisi.
#[derive(Debug)]
pub struct Brightness {
    req: Mutex<mpsc::Sender<Req>>,
    tx: broadcast::Sender<BrightnessState>,
}

impl Brightness {
    pub fn new() -> Result<Self, PlatformError> {
        ensure_mta()?;
        let tx = broadcast::channel(CHANNEL).0;
        let (req_tx, req_rx) = mpsc::channel();
        let t = tx.clone();
        std::thread::Builder::new()
            .name("cova-display".into())
            .spawn(move || Worker::new(t).run(req_rx))
            .map_err(|e| PlatformError::Os(e.to_string()))?;
        Ok(Self {
            req: Mutex::new(req_tx),
            tx,
        })
    }

    async fn ask<T>(
        &self,
        make: impl FnOnce(oneshot::Sender<T>) -> Req,
    ) -> Result<T, PlatformError> {
        let (tx, rx) = oneshot::channel();
        self.req
            .lock()
            .send(make(tx))
            .map_err(|_| PlatformError::Os("ekran iş parçacığı durdu".into()))?;
        rx.await
            .map_err(|_| PlatformError::Os("ekran iş parçacığı yanıt vermedi".into()))
    }
}

enum Backend {
    Ddc {
        handle: windows::Win32::Foundation::HANDLE,
        min: u32,
        max: u32,
    },
    Wmi,
}

struct Monitor {
    device: String,
    primary: bool,
    backend: Option<Backend>,
    physical: Vec<PHYSICAL_MONITOR>,
    last: Option<f32>,
    last_poll: Instant,
}

impl Drop for Monitor {
    fn drop(&mut self) {
        if !self.physical.is_empty() {
            // SAFETY: Bu dizi `GetPhysicalMonitorsFromHMONITOR` ile alındı ve bir kez kapatılır.
            let _ = unsafe { DestroyPhysicalMonitors(&self.physical) };
        }
    }
}

struct Worker {
    tx: broadcast::Sender<BrightnessState>,
    wmi: Option<IWbemServices>,
    monitors: Vec<Monitor>,
    last_scan: Instant,
}

impl Worker {
    fn new(tx: broadcast::Sender<BrightnessState>) -> Self {
        let wmi = wmi_connect();
        let mut w = Self {
            tx,
            wmi,
            monitors: Vec::new(),
            last_scan: Instant::now(),
        };
        w.rescan();
        w
    }

    fn run(mut self, rx: mpsc::Receiver<Req>) {
        loop {
            match rx.recv_timeout(TICK) {
                Ok(Req::Monitors(reply)) => {
                    self.rescan();
                    let _ = reply.send(self.infos());
                }
                Ok(Req::Get(id, reply)) => {
                    let _ = reply.send(self.get(&id));
                }
                Ok(Req::Set(id, level, reply)) => {
                    let _ = reply.send(self.set(&id, level));
                }
                Err(RecvTimeoutError::Timeout) => self.poll(),
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    }

    fn infos(&self) -> Vec<MonitorInfo> {
        self.monitors
            .iter()
            .map(|m| MonitorInfo {
                id: m.device.clone(),
                name: m.device.trim_start_matches(r"\\.\").to_string(),
                primary: m.primary,
            })
            .collect()
    }

    fn rescan(&mut self) {
        self.last_scan = Instant::now();
        let mut found: Vec<Monitor> = monitors::all()
            .into_iter()
            .map(|e| {
                let (backend, physical) = ddc_open(e.handle);
                Monitor {
                    device: e.device,
                    primary: e.primary,
                    backend,
                    physical,
                    last: None,
                    last_poll: Instant::now(),
                }
            })
            .collect();
        if let Some(svc) = &self.wmi
            && wmi_get(svc).is_some()
        {
            let target = found
                .iter()
                .position(|m| m.backend.is_none() && m.primary)
                .or_else(|| found.iter().position(|m| m.backend.is_none()));
            if let Some(i) = target {
                found[i].backend = Some(Backend::Wmi);
            }
        }
        // Önceki son değerleri koru; aksi halde yeniden taramada sahte değişim yayınlanır.
        for m in &mut found {
            m.last = self
                .monitors
                .iter()
                .find(|o| o.device == m.device)
                .and_then(|o| o.last);
        }
        self.monitors = found;
    }

    fn read(&self, m: &Monitor) -> Option<f32> {
        match m.backend.as_ref()? {
            Backend::Ddc { handle, .. } => ddc_get(*handle).map(|(_, v, _)| v),
            Backend::Wmi => self.wmi.as_ref().and_then(wmi_get),
        }
    }

    fn get(&mut self, id: &str) -> Result<Option<f32>, PlatformError> {
        let i = self.index(id)?;
        let level = self.read(&self.monitors[i]);
        self.monitors[i].last = level;
        Ok(level)
    }

    fn set(&mut self, id: &str, level: f32) -> Result<(), PlatformError> {
        if !level.is_finite() {
            return Err(PlatformError::InvalidArgument(
                "parlaklık sayı değil".into(),
            ));
        }
        let level = level.clamp(0.0, 1.0);
        let i = self.index(id)?;
        match self.monitors[i].backend.as_ref() {
            Some(Backend::Ddc { handle, min, max }) => {
                // SAFETY: Tanıtıcı bu iş parçacığında açıldı ve `Monitor` yaşadıkça geçerlidir.
                let ok = unsafe { SetMonitorBrightness(*handle, level_to_ddc(level, *min, *max)) };
                if ok == 0 {
                    return Err(PlatformError::Os("monitör DDC/CI komutunu reddetti".into()));
                }
            }
            Some(Backend::Wmi) => {
                let svc = self
                    .wmi
                    .as_ref()
                    .ok_or(PlatformError::Unsupported("WMI bağlantısı yok"))?;
                wmi_set(svc, level).map_err(|e| {
                    tracing::warn!("WMI parlaklık ayarlanamadı: {e}");
                    os(e)
                })?;
            }
            None => {
                return Err(PlatformError::Unsupported(
                    "bu monitörde parlaklık ayarı yok",
                ));
            }
        }
        self.monitors[i].last = Some(level);
        let _ = self.tx.send(BrightnessState {
            monitor: id.to_string(),
            level,
        });
        Ok(())
    }

    fn index(&self, id: &str) -> Result<usize, PlatformError> {
        self.monitors
            .iter()
            .position(|m| m.device.eq_ignore_ascii_case(id))
            .ok_or_else(|| PlatformError::DeviceNotFound(id.into()))
    }

    fn poll(&mut self) {
        if self.last_scan.elapsed() >= RESCAN {
            self.rescan();
        }
        for i in 0..self.monitors.len() {
            let due = match self.monitors[i].backend {
                Some(Backend::Ddc { .. }) => self.monitors[i].last_poll.elapsed() >= DDC_POLL,
                Some(Backend::Wmi) => true,
                None => false,
            };
            if !due {
                continue;
            }
            self.monitors[i].last_poll = Instant::now();
            let Some(level) = self.read(&self.monitors[i]) else {
                continue;
            };
            let m = &mut self.monitors[i];
            let changed = m.last.is_none_or(|l| (l - level).abs() > 0.004);
            let first = m.last.is_none();
            m.last = Some(level);
            if changed && !first {
                let _ = self.tx.send(BrightnessState {
                    monitor: m.device.clone(),
                    level,
                });
            }
        }
    }
}

// ───────────────────────────── DDC/CI ─────────────────────────────

fn ddc_get(handle: windows::Win32::Foundation::HANDLE) -> Option<(u32, f32, u32)> {
    let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
    // SAFETY: Geçerli fiziksel monitör tanıtıcısı ve yerel çıktı değişkenleri.
    let ok = unsafe { GetMonitorBrightness(handle, &mut min, &mut cur, &mut max) };
    (ok != 0 && max > min).then(|| (min, ddc_to_level(cur, min, max), max))
}

fn ddc_open(
    hmonitor: windows::Win32::Graphics::Gdi::HMONITOR,
) -> (Option<Backend>, Vec<PHYSICAL_MONITOR>) {
    let mut count = 0u32;
    // SAFETY: `hmonitor` az önce numaralandırıldı; sayı yerel değişkene yazılır.
    if unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(hmonitor, &mut count) }.is_err()
        || count == 0
    {
        return (None, Vec::new());
    }
    let mut physical = vec![PHYSICAL_MONITOR::default(); count as usize];
    // SAFETY: Dizi `count` öğe kadar ayrıldı.
    if unsafe { GetPhysicalMonitorsFromHMONITOR(hmonitor, &mut physical) }.is_err() {
        return (None, Vec::new());
    }
    let backend = physical.iter().find_map(|p| {
        ddc_get(p.hPhysicalMonitor).map(|(min, _, max)| Backend::Ddc {
            handle: p.hPhysicalMonitor,
            min,
            max,
        })
    });
    (backend, physical)
}

// ───────────────────────────── WMI ─────────────────────────────

fn wmi_connect() -> Option<IWbemServices> {
    let result = (|| -> windows::core::Result<IWbemServices> {
        // SAFETY: Standart WMI bağlantısı; proxy güvenliği WMI belgelerindeki gibi ayarlanır.
        unsafe {
            let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
            let svc = locator.ConnectServer(
                &BSTR::from(r"ROOT\WMI"),
                &BSTR::new(),
                &BSTR::new(),
                &BSTR::new(),
                0,
                &BSTR::new(),
                None,
            )?;
            CoSetProxyBlanket(
                &svc,
                RPC_C_AUTHN_WINNT,
                RPC_C_AUTHZ_NONE,
                PCWSTR::null(),
                RPC_C_AUTHN_LEVEL_CALL,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                None,
                EOAC_NONE,
            )?;
            Ok(svc)
        }
    })();
    match result {
        Ok(s) => Some(s),
        Err(e) => {
            tracing::info!("WMI parlaklık kullanılamıyor: {e}");
            None
        }
    }
}

fn wmi_first(svc: &IWbemServices, query: &str) -> windows::core::Result<Option<IWbemClassObject>> {
    // SAFETY: Salt okunur sorgu; sonuç dizisi tek öğelidir.
    unsafe {
        let rows = svc.ExecQuery(
            &BSTR::from("WQL"),
            &BSTR::from(query),
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        )?;
        let mut out = [None];
        let mut returned = 0u32;
        rows.Next(WBEM_INFINITE, &mut out, &mut returned).ok()?;
        Ok(if returned == 0 { None } else { out[0].take() })
    }
}

fn wmi_get(svc: &IWbemServices) -> Option<f32> {
    let row = wmi_first(
        svc,
        "SELECT CurrentBrightness FROM WmiMonitorBrightness WHERE Active=TRUE",
    )
    .ok()??;
    let mut value = VARIANT::default();
    // SAFETY: Özellik adı sabit; `value` çıktı olarak doldurulur ve Drop ile temizlenir.
    unsafe { row.Get(w!("CurrentBrightness"), 0, &mut value, None, None) }.ok()?;
    u32::try_from(&value).ok().map(percent_to_level)
}

fn wmi_set(svc: &IWbemServices, level: f32) -> windows::core::Result<()> {
    let Some(target) = wmi_first(
        svc,
        "SELECT __PATH FROM WmiMonitorBrightnessMethods WHERE Active=TRUE",
    )?
    else {
        return Err(windows::core::Error::from_hresult(
            windows::Win32::Foundation::E_FAIL,
        ));
    };
    // SAFETY: WMI yöntem çağrısı: sınıf tanımından giriş parametreleri örneklenir,
    // doldurulur ve hedef örneğin yolu ile çalıştırılır.
    unsafe {
        let mut path = VARIANT::default();
        target.Get(w!("__PATH"), 0, &mut path, None, None)?;
        let path = BSTR::try_from(&path)?;

        let mut class: Option<IWbemClassObject> = None;
        svc.GetObject(
            &BSTR::from("WmiMonitorBrightnessMethods"),
            WBEM_FLAG_RETURN_WBEM_COMPLETE,
            None,
            Some(&mut class),
            None,
        )?;
        let class = class.ok_or_else(|| {
            windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL)
        })?;
        let mut signature: Option<IWbemClassObject> = None;
        class.GetMethod(
            w!("WmiSetBrightness"),
            0,
            &mut signature,
            std::ptr::null_mut(),
        )?;
        let signature = signature.ok_or_else(|| {
            windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL)
        })?;
        let input = signature.SpawnInstance(0)?;
        // WMI `uint32` değerleri VT_I4 ister; VT_UI4 tür uyuşmazlığıyla
        // (WBEM_E_TYPE_MISMATCH) reddedilir ve parlaklık hiç değişmezdi.
        input.Put(w!("Timeout"), 0, &VARIANT::from(0i32), 0)?;
        let pct = u8::try_from(level_to_percent(level)).unwrap_or(100);
        input.Put(w!("Brightness"), 0, &VARIANT::from(pct), 0)?;
        svc.ExecMethod(
            &path,
            &BSTR::from("WmiSetBrightness"),
            WBEM_FLAG_RETURN_WBEM_COMPLETE,
            None,
            &input,
            None,
            None,
        )
    }
}

#[async_trait]
impl DisplayControl for Brightness {
    fn brightness_support(&self) -> Support {
        Support::Partial
    }

    fn subscribe(&self) -> broadcast::Receiver<BrightnessState> {
        self.tx.subscribe()
    }

    async fn monitors(&self) -> Result<Vec<MonitorInfo>, PlatformError> {
        self.ask(Req::Monitors).await
    }

    async fn brightness(&self, monitor: &str) -> Result<Option<f32>, PlatformError> {
        let id = monitor.to_string();
        self.ask(|tx| Req::Get(id, tx)).await?
    }

    async fn set_brightness(&self, monitor: &str, level: f32) -> Result<(), PlatformError> {
        let id = monitor.to_string();
        self.ask(|tx| Req::Set(id, level, tx)).await?
    }
}
