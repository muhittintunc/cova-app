//! "Kullanılamıyor" uygulamaları.
//!
//! Windows'ta yerel bir servis açılamazsa (ör. WinRT medya API'si kapalı bir
//! Windows N sürümü veya kısıtlı bir kurumsal makine) demo verisi göstermek
//! yanıltıcı olur. Bunun yerine bu uygulamalar boş durum bildirir ve komutları
//! açık bir `Unsupported` hatasıyla reddeder; arayüz ilgili modülü gizler.
//!
//! Yayın göndericileri yapı yaşadıkça tutulur: gönderici düşerse alıcılar
//! kapanır ve çalışma döngüsü o girdiyi dinlemeyi bırakır.

use async_trait::async_trait;
use tokio::sync::broadcast;

use cova_core::model::{
    AudioDevice, BluetoothEvent, BrightnessState, MediaCommand, MediaSnapshot, MicState,
    PowerState, PrivacyState, VolumeState,
};

use crate::error::PlatformError;
use crate::traits::{
    AudioEndpoints, AudioEvent, BluetoothMonitor, DisplayControl, ForegroundMonitor, MediaSource,
    MicrophoneControl, PowerMonitor, PrivacyMonitor,
};
use crate::types::{ForegroundInfo, MonitorInfo, MuteScope, Support};

const REASON: &str = "bu sistemde kullanılamıyor";

/// Tüm "kullanılamıyor" trait'lerini uygulayan tek yapı.
#[derive(Debug)]
pub struct Unavailable {
    media: broadcast::Sender<Option<MediaSnapshot>>,
    audio: broadcast::Sender<AudioEvent>,
    mic: broadcast::Sender<MicState>,
    privacy: broadcast::Sender<PrivacyState>,
    brightness: broadcast::Sender<BrightnessState>,
    power: broadcast::Sender<PowerState>,
    bluetooth: broadcast::Sender<BluetoothEvent>,
    foreground: broadcast::Sender<ForegroundInfo>,
}

impl Default for Unavailable {
    fn default() -> Self {
        Self {
            media: broadcast::channel(1).0,
            audio: broadcast::channel(1).0,
            mic: broadcast::channel(1).0,
            privacy: broadcast::channel(1).0,
            brightness: broadcast::channel(1).0,
            power: broadcast::channel(1).0,
            bluetooth: broadcast::channel(1).0,
            foreground: broadcast::channel(1).0,
        }
    }
}

#[async_trait]
impl MediaSource for Unavailable {
    fn subscribe(&self) -> broadcast::Receiver<Option<MediaSnapshot>> {
        self.media.subscribe()
    }
    async fn snapshot(&self) -> Result<Option<MediaSnapshot>, PlatformError> {
        Ok(None)
    }
    async fn control(&self, _cmd: MediaCommand) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(REASON))
    }
}

#[async_trait]
impl AudioEndpoints for Unavailable {
    fn set_default_support(&self) -> Support {
        Support::Unsupported
    }
    fn subscribe(&self) -> broadcast::Receiver<AudioEvent> {
        self.audio.subscribe()
    }
    async fn outputs(&self) -> Result<Vec<AudioDevice>, PlatformError> {
        Ok(Vec::new())
    }
    async fn set_default_output(&self, _id: &str) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(REASON))
    }
    async fn master_volume(&self) -> Result<VolumeState, PlatformError> {
        Err(PlatformError::Unsupported(REASON))
    }
    async fn set_master_volume(&self, _level: f32) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(REASON))
    }
    async fn set_master_muted(&self, _muted: bool) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(REASON))
    }
}

#[async_trait]
impl MicrophoneControl for Unavailable {
    fn subscribe(&self) -> broadcast::Receiver<MicState> {
        self.mic.subscribe()
    }
    async fn state(&self) -> Result<MicState, PlatformError> {
        Err(PlatformError::Unsupported(REASON))
    }
    async fn set_muted(&self, _muted: bool, _scope: MuteScope) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(REASON))
    }
}

impl PrivacyMonitor for Unavailable {
    fn subscribe(&self) -> broadcast::Receiver<PrivacyState> {
        self.privacy.subscribe()
    }
    fn current(&self) -> PrivacyState {
        PrivacyState::default()
    }
}

#[async_trait]
impl DisplayControl for Unavailable {
    fn brightness_support(&self) -> Support {
        Support::Unsupported
    }
    fn subscribe(&self) -> broadcast::Receiver<BrightnessState> {
        self.brightness.subscribe()
    }
    async fn monitors(&self) -> Result<Vec<MonitorInfo>, PlatformError> {
        Ok(Vec::new())
    }
    async fn brightness(&self, _monitor: &str) -> Result<Option<f32>, PlatformError> {
        Ok(None)
    }
    async fn set_brightness(&self, _monitor: &str, _level: f32) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(REASON))
    }
}

impl PowerMonitor for Unavailable {
    fn subscribe(&self) -> broadcast::Receiver<PowerState> {
        self.power.subscribe()
    }
    fn current(&self) -> PowerState {
        PowerState {
            has_battery: false,
            percent: None,
            charging: false,
        }
    }
}

impl BluetoothMonitor for Unavailable {
    fn subscribe(&self) -> broadcast::Receiver<BluetoothEvent> {
        self.bluetooth.subscribe()
    }
}

impl ForegroundMonitor for Unavailable {
    fn subscribe(&self) -> broadcast::Receiver<ForegroundInfo> {
        self.foreground.subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::broadcast::error::TryRecvError;

    #[tokio::test]
    async fn reports_empty_and_keeps_channels_open() {
        let u = Unavailable::default();
        assert_eq!(MediaSource::snapshot(&u).await.ok(), Some(None));
        assert!(
            AudioEndpoints::outputs(&u)
                .await
                .is_ok_and(|v| v.is_empty())
        );
        assert!(u.master_volume().await.is_err());
        assert!(u.control(MediaCommand::Next).await.is_err());
        assert_eq!(u.brightness_support(), Support::Unsupported);
        assert!(!PowerMonitor::current(&u).has_battery);
        let mut rx = MediaSource::subscribe(&u);
        assert!(
            matches!(rx.try_recv(), Err(TryRecvError::Empty)),
            "kanal açık kalmalı"
        );
    }
}
