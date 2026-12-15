//! Core Audio: ana ses seviyesi, çıkış cihazları ve mikrofon (ARCHITECTURE.md §8.C).
//!
//! - Okuma/yazma çağrıları (`master_volume`, `set_master_volume`, `outputs`,
//!   `set_muted`) her seferinde `IMMDeviceEnumerator` açar; bu ucuzdur ve COM
//!   nesnelerini iş parçacıkları arasında taşıma ihtiyacını ortadan kaldırır.
//! - Bildirimler ayrı bir `cova-audio` iş parçacığında tutulur: varsayılan çıkış ve
//!   giriş uç noktalarına `IAudioEndpointVolumeCallback`, cihaz listesine
//!   `IMMNotificationClient` kaydedilir. Varsayılan cihaz değişince kayıtlar yeni
//!   cihaza taşınır. Olaylar doğrudan yayın kanallarına gider; yoklama yoktur.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::broadcast;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::{
    AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE, DEVICE_STATE_ACTIVE, EDataFlow, ERole, IMMDevice,
    IMMDeviceEnumerator, IMMNotificationClient, IMMNotificationClient_Impl, MMDeviceEnumerator,
    eCapture, eConsole, eRender,
};
use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, STGM_READ};
use windows::core::{PCWSTR, implement};

use cova_core::model::{AudioDevice, MicState, VolumeState};

use super::com::{ensure_mta, os, take_pwstr};
use super::policy_config;
use crate::error::PlatformError;
use crate::traits::{AudioEndpoints, AudioEvent, MicrophoneControl};
use crate::types::{MuteScope, Support};

const CHANNEL: usize = 32;
/// Cihaz olayları kısa sürede art arda gelir (ör. kulaklık takılınca 3–4 olay).
const DEBOUNCE: Duration = Duration::from_millis(150);

#[derive(Debug, Clone, Copy)]
enum Signal {
    /// Varsayılan cihaz değişti: bildirim kayıtlarını taşı.
    Rebind,
    /// Cihaz eklendi/çıkarıldı/durumu değişti: listeyi yeniden yayınla.
    Devices,
}

/// Core Audio uygulaması. `AudioEndpoints` ve `MicrophoneControl`'ü birlikte sağlar.
#[derive(Debug)]
pub struct CoreAudio {
    audio_tx: broadcast::Sender<AudioEvent>,
    mic_tx: broadcast::Sender<MicState>,
    policy_config: bool,
}

impl CoreAudio {
    pub fn new() -> Result<Self, PlatformError> {
        ensure_mta()?;
        // Açılışta bir kez sına: Core Audio yoksa (ör. ses hizmeti kapalı) hata döner ve
        // çağıran "kullanılamıyor" uygulamasına geçer.
        enumerator().map_err(os)?;
        let audio_tx = broadcast::channel(CHANNEL).0;
        let mic_tx = broadcast::channel(CHANNEL).0;
        let (sig_tx, sig_rx) = mpsc::channel();
        let (a, m) = (audio_tx.clone(), mic_tx.clone());
        std::thread::Builder::new()
            .name("cova-audio".into())
            .spawn(move || notification_worker(sig_rx, sig_tx, a, m))
            .map_err(|e| PlatformError::Os(e.to_string()))?;
        Ok(Self {
            audio_tx,
            mic_tx,
            policy_config: policy_config::available(),
        })
    }
}

fn enumerator() -> windows::core::Result<IMMDeviceEnumerator> {
    // SAFETY: Standart COM nesne oluşturma; MTA açıktır.
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

fn default_device(e: &IMMDeviceEnumerator, flow: EDataFlow) -> Option<IMMDevice> {
    // SAFETY: Geçerli bir sayaç arayüzü üzerinde salt okuma çağrısı. Cihaz yoksa
    // (ör. mikrofon takılı değil) `E_NOTFOUND` döner; bu durum `None` olur.
    unsafe { e.GetDefaultAudioEndpoint(flow, eConsole) }.ok()
}

fn endpoint_volume(device: &IMMDevice) -> windows::core::Result<IAudioEndpointVolume> {
    // SAFETY: `device` geçerlidir; etkinleştirme parametresi gerekmez.
    unsafe { device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) }
}

fn device_id(device: &IMMDevice) -> windows::core::Result<String> {
    // SAFETY: `GetId` COM ile ayrılmış bir metin döndürür; `take_pwstr` serbest bırakır.
    unsafe { device.GetId().map(|p| take_pwstr(p)) }
}

fn property_string(device: &IMMDevice, key: &PROPERTYKEY) -> Option<String> {
    // SAFETY: Özellik deposu salt okunur açılır; PROPVARIANT okunduktan sonra temizlenir
    // ve dönüştürülen metin `take_pwstr` ile serbest bırakılır.
    unsafe {
        let store = device.OpenPropertyStore(STGM_READ).ok()?;
        let mut value = store.GetValue(key).ok()?;
        let text = PropVariantToStringAlloc(&value).ok().map(|p| take_pwstr(p));
        let _ = PropVariantClear(&mut value);
        text.filter(|t| !t.is_empty())
    }
}

fn device_name(device: &IMMDevice) -> Option<String> {
    property_string(device, &PKEY_Device_FriendlyName)
}

fn read_volume(v: &IAudioEndpointVolume) -> windows::core::Result<VolumeState> {
    // SAFETY: Geçerli arayüz üzerinde salt okuma çağrıları.
    unsafe {
        Ok(VolumeState {
            level: v.GetMasterVolumeLevelScalar()?.clamp(0.0, 1.0),
            muted: v.GetMute()?.as_bool(),
        })
    }
}

fn list_outputs(e: &IMMDeviceEnumerator) -> windows::core::Result<Vec<AudioDevice>> {
    let default_id = default_device(e, eRender).and_then(|d| device_id(&d).ok());
    // SAFETY: Etkin çıkış cihazlarının listesi okunur; dizinler `GetCount` ile sınırlıdır.
    let collection = unsafe { e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) }?;
    let count = unsafe { collection.GetCount() }?;
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count {
        let device = unsafe { collection.Item(i) }?;
        let id = device_id(&device)?;
        let name = device_name(&device).unwrap_or_else(|| id.clone());
        out.push(AudioDevice {
            is_default: default_id.as_deref() == Some(id.as_str()),
            id,
            name,
        });
    }
    out.sort_by(|a, b| b.is_default.cmp(&a.is_default).then(a.name.cmp(&b.name)));
    Ok(out)
}

fn read_mic(e: &IMMDeviceEnumerator) -> MicState {
    match default_device(e, eCapture) {
        Some(device) => MicState {
            muted: endpoint_volume(&device)
                .and_then(|v| read_volume(&v))
                .map(|v| v.muted)
                .unwrap_or(false),
            device_name: device_name(&device),
        },
        None => MicState {
            muted: false,
            device_name: None,
        },
    }
}

// ───────────────────────────── Bildirimler ─────────────────────────────

#[implement(IAudioEndpointVolumeCallback)]
struct RenderVolumeCallback {
    tx: broadcast::Sender<AudioEvent>,
}

impl IAudioEndpointVolumeCallback_Impl for RenderVolumeCallback_Impl {
    fn OnNotify(&self, data: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        // SAFETY: Windows, çağrı süresince geçerli bir bildirim yapısı verir; boşsa atlanır.
        if let Some(d) = unsafe { data.as_ref() } {
            let _ = self.tx.send(AudioEvent::Volume(VolumeState {
                level: d.fMasterVolume.clamp(0.0, 1.0),
                muted: d.bMuted.as_bool(),
            }));
        }
        Ok(())
    }
}

#[implement(IAudioEndpointVolumeCallback)]
struct CaptureVolumeCallback {
    tx: broadcast::Sender<MicState>,
    name: Option<String>,
}

impl IAudioEndpointVolumeCallback_Impl for CaptureVolumeCallback_Impl {
    fn OnNotify(&self, data: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        // SAFETY: Yukarıdakiyle aynı.
        if let Some(d) = unsafe { data.as_ref() } {
            let _ = self.tx.send(MicState {
                muted: d.bMuted.as_bool(),
                device_name: self.name.clone(),
            });
        }
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct DeviceClient {
    signal: mpsc::Sender<Signal>,
}

impl IMMNotificationClient_Impl for DeviceClient_Impl {
    fn OnDeviceStateChanged(
        &self,
        _id: &PCWSTR,
        _state: DEVICE_STATE,
    ) -> windows::core::Result<()> {
        let _ = self.signal.send(Signal::Devices);
        Ok(())
    }

    fn OnDeviceAdded(&self, _id: &PCWSTR) -> windows::core::Result<()> {
        let _ = self.signal.send(Signal::Devices);
        Ok(())
    }

    fn OnDeviceRemoved(&self, _id: &PCWSTR) -> windows::core::Result<()> {
        let _ = self.signal.send(Signal::Devices);
        Ok(())
    }

    fn OnDefaultDeviceChanged(
        &self,
        _flow: EDataFlow,
        role: ERole,
        _id: &PCWSTR,
    ) -> windows::core::Result<()> {
        // Her değişim üç rol için ayrı bildirilir; yalnızca birini dinlemek yeterlidir.
        if role == eConsole {
            let _ = self.signal.send(Signal::Rebind);
        }
        Ok(())
    }

    fn OnPropertyValueChanged(
        &self,
        _id: &PCWSTR,
        _key: &PROPERTYKEY,
    ) -> windows::core::Result<()> {
        Ok(())
    }
}

/// Bir uç noktaya kaydedilmiş bildirim.
struct Binding {
    volume: IAudioEndpointVolume,
    callback: IAudioEndpointVolumeCallback,
}

impl Binding {
    fn unregister(self) {
        // SAFETY: Aynı geri çağırma nesnesi daha önce bu arayüze kaydedilmişti.
        if let Err(e) = unsafe { self.volume.UnregisterControlChangeNotify(&self.callback) } {
            tracing::debug!("ses bildirimi kaldırılamadı: {e}");
        }
    }
}

fn bind(device: &IMMDevice, callback: IAudioEndpointVolumeCallback) -> Option<Binding> {
    let volume = endpoint_volume(device).ok()?;
    // SAFETY: Geri çağırma nesnesi `Binding` içinde tutulur ve kayıt kaldırılana dek yaşar.
    match unsafe { volume.RegisterControlChangeNotify(&callback) } {
        Ok(()) => Some(Binding { volume, callback }),
        Err(e) => {
            tracing::warn!("ses bildirimi kaydedilemedi: {e}");
            None
        }
    }
}

fn notification_worker(
    rx: mpsc::Receiver<Signal>,
    signal: mpsc::Sender<Signal>,
    audio_tx: broadcast::Sender<AudioEvent>,
    mic_tx: broadcast::Sender<MicState>,
) {
    let e = match enumerator() {
        Ok(e) => e,
        Err(err) => {
            tracing::warn!("ses bildirimleri başlatılamadı: {err}");
            return;
        }
    };
    let client: IMMNotificationClient = DeviceClient { signal }.into();
    // SAFETY: `client` bu iş parçacığı boyunca yaşar ve çıkışta kaydı kaldırılır.
    if let Err(err) = unsafe { e.RegisterEndpointNotificationCallback(&client) } {
        tracing::warn!("cihaz değişim bildirimi kaydedilemedi: {err}");
    }

    let mut render: Option<Binding> = None;
    let mut capture: Option<Binding> = None;
    let mut rebind = true;
    loop {
        if rebind {
            if let Some(b) = render.take() {
                b.unregister();
            }
            if let Some(b) = capture.take() {
                b.unregister();
            }
            if let Some(device) = default_device(&e, eRender) {
                let cb = RenderVolumeCallback {
                    tx: audio_tx.clone(),
                };
                render = bind(&device, cb.into());
                if let Ok(v) = endpoint_volume(&device).and_then(|v| read_volume(&v)) {
                    let _ = audio_tx.send(AudioEvent::Volume(v));
                }
            }
            if let Some(device) = default_device(&e, eCapture) {
                let cb = CaptureVolumeCallback {
                    tx: mic_tx.clone(),
                    name: device_name(&device),
                };
                capture = bind(&device, cb.into());
            }
            let _ = mic_tx.send(read_mic(&e));
        }
        match list_outputs(&e) {
            Ok(list) => {
                let _ = audio_tx.send(AudioEvent::Devices(list));
            }
            Err(err) => tracing::debug!("çıkış listesi okunamadı: {err}"),
        }

        // Bir sonraki sinyali bekle, ardından kısa bir süre gelenleri birleştir.
        let first = match rx.recv() {
            Ok(s) => s,
            Err(_) => break,
        };
        rebind = matches!(first, Signal::Rebind);
        loop {
            match rx.recv_timeout(DEBOUNCE) {
                Ok(Signal::Rebind) => rebind = true,
                Ok(Signal::Devices) => {}
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    }

    for b in [render, capture].into_iter().flatten() {
        b.unregister();
    }
    // SAFETY: Yukarıda kaydedilen nesne.
    let _ = unsafe { e.UnregisterEndpointNotificationCallback(&client) };
}

// ───────────────────────────── Trait'ler ─────────────────────────────

fn finite_level(level: f32) -> Result<f32, PlatformError> {
    if level.is_finite() {
        Ok(level.clamp(0.0, 1.0))
    } else {
        Err(PlatformError::InvalidArgument(
            "ses seviyesi sayı değil".into(),
        ))
    }
}

fn default_render_volume() -> Result<IAudioEndpointVolume, PlatformError> {
    let e = enumerator().map_err(os)?;
    let device = default_device(&e, eRender)
        .ok_or_else(|| PlatformError::DeviceNotFound("varsayılan ses çıkışı".into()))?;
    endpoint_volume(&device).map_err(os)
}

#[async_trait]
impl AudioEndpoints for CoreAudio {
    fn set_default_support(&self) -> Support {
        if self.policy_config {
            Support::Partial
        } else {
            Support::Unsupported
        }
    }

    fn subscribe(&self) -> broadcast::Receiver<AudioEvent> {
        self.audio_tx.subscribe()
    }

    async fn outputs(&self) -> Result<Vec<AudioDevice>, PlatformError> {
        let e = enumerator().map_err(os)?;
        list_outputs(&e).map_err(os)
    }

    async fn set_default_output(&self, id: &str) -> Result<(), PlatformError> {
        if !self.policy_config {
            return Err(PlatformError::Unsupported(
                "varsayılan cihaz değiştirme bu Windows sürümünde yok",
            ));
        }
        let e = enumerator().map_err(os)?;
        let known = list_outputs(&e).map_err(os)?.iter().any(|d| d.id == id);
        if !known {
            return Err(PlatformError::DeviceNotFound(id.into()));
        }
        // Başarılı olursa `OnDefaultDeviceChanged` listeyi ve sesi yeniden yayınlar.
        policy_config::set_default_endpoint(id)
    }

    async fn master_volume(&self) -> Result<VolumeState, PlatformError> {
        read_volume(&default_render_volume()?).map_err(os)
    }

    async fn set_master_volume(&self, level: f32) -> Result<(), PlatformError> {
        let level = finite_level(level)?;
        let v = default_render_volume()?;
        // SAFETY: Geçerli arayüz; olay bağlamı GUID'i verilmez (boş işaretçi).
        unsafe { v.SetMasterVolumeLevelScalar(level, std::ptr::null()) }.map_err(os)
    }

    async fn set_master_muted(&self, muted: bool) -> Result<(), PlatformError> {
        let v = default_render_volume()?;
        // SAFETY: Yukarıdakiyle aynı.
        unsafe { v.SetMute(muted, std::ptr::null()) }.map_err(os)
    }
}

#[async_trait]
impl MicrophoneControl for CoreAudio {
    fn subscribe(&self) -> broadcast::Receiver<MicState> {
        self.mic_tx.subscribe()
    }

    async fn state(&self) -> Result<MicState, PlatformError> {
        let e = enumerator().map_err(os)?;
        Ok(read_mic(&e))
    }

    async fn set_muted(&self, muted: bool, scope: MuteScope) -> Result<(), PlatformError> {
        let e = enumerator().map_err(os)?;
        let devices: Vec<IMMDevice> = match scope {
            MuteScope::DefaultDevice => default_device(&e, eCapture).into_iter().collect(),
            MuteScope::AllCaptureDevices => {
                // SAFETY: Etkin giriş cihazları okunur; dizinler `GetCount` ile sınırlıdır.
                let c =
                    unsafe { e.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) }.map_err(os)?;
                let n = unsafe { c.GetCount() }.map_err(os)?;
                (0..n).filter_map(|i| unsafe { c.Item(i) }.ok()).collect()
            }
        };
        if devices.is_empty() {
            return Err(PlatformError::DeviceNotFound("mikrofon".into()));
        }
        for d in &devices {
            let v = endpoint_volume(d).map_err(os)?;
            // SAFETY: Geçerli arayüz.
            unsafe { v.SetMute(muted, std::ptr::null()) }.map_err(os)?;
        }
        // Varsayılan cihazın geri çağırması zaten yayınlar; kapsam "tümü" iken varsayılan
        // dışındaki cihazlar için de güncel durumu bir kez gönder.
        let _ = self.mic_tx.send(read_mic(&e));
        Ok(())
    }
}
