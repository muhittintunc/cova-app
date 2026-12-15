//! Evrensel medya: Windows System Media Transport Controls (ARCHITECTURE.md §8.B).
//!
//! `GlobalSystemMediaTransportControlsSessionManager` Spotify, tarayıcılar, Medya
//! Oynatıcı gibi medya oturumu açan her uygulamayı görür. Bir `cova-smtc` iş parçacığı
//! etkin oturumun olaylarına (`MediaPropertiesChanged`, `PlaybackInfoChanged`,
//! `TimelinePropertiesChanged`) ve yöneticinin `CurrentSessionChanged` olayına
//! abone olur; olaylar 80 ms birleştirilip tek bir anlık görüntü yayınlanır.
//! Olay göndermeyen uygulamalar için oturum varken 5 sn'de bir yenileme yapılır.
//!
//! Kapak görseli bu iş parçacığında okunur, `ArtworkCache` ile 256 px PNG'ye
//! küçültülür ve paleti çıkarılır. Aynı parça için tekrar okunmaz.

use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use async_trait::async_trait;
use parking_lot::Mutex;
use tokio::sync::broadcast;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionMediaProperties as Properties,
};
use windows::Storage::Streams::DataReader;

use cova_core::model::{MediaCaps, MediaCommand, MediaSnapshot, Palette, PlaybackStatus};
use cova_core::palette::fallback_palette;

use super::com::{ensure_mta, os};
use crate::artwork::{ArtworkCache, CachedArtwork, MAX_SOURCE_BYTES};
use crate::error::PlatformError;
use crate::mock::now_ms;
use crate::native_logic::{
    app_name_from_aumid, filetime_to_unix_ms, ms_to_ticks, playback_status, ticks_to_ms,
    timeline_position,
};
use crate::traits::MediaSource;

const CHANNEL: usize = 32;
const DEBOUNCE: Duration = Duration::from_millis(80);
const IDLE_REFRESH: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Signal {
    /// Etkin oturum değişti.
    Rebind,
    /// Etkin oturumun bilgisi değişti.
    Refresh,
}

/// SMTC uygulaması.
#[derive(Debug)]
pub struct SmtcMedia {
    manager: Manager,
    tx: broadcast::Sender<Option<MediaSnapshot>>,
    latest: Arc<Mutex<Option<MediaSnapshot>>>,
    signal: Mutex<mpsc::Sender<Signal>>,
}

impl SmtcMedia {
    pub fn new(cache: ArtworkCache) -> Result<Self, PlatformError> {
        ensure_mta()?;
        let manager = Manager::RequestAsync()
            .and_then(|op| op.get())
            .map_err(os)?;
        let tx = broadcast::channel(CHANNEL).0;
        let latest = Arc::new(Mutex::new(None));
        let (sig_tx, sig_rx) = mpsc::channel();

        let worker = Worker {
            manager: manager.clone(),
            session: None,
            tokens: None,
            tx: tx.clone(),
            latest: Arc::clone(&latest),
            cache,
            artwork_key: String::new(),
            artwork: None,
            signal: sig_tx.clone(),
        };
        std::thread::Builder::new()
            .name("cova-smtc".into())
            .spawn(move || worker.run(sig_rx))
            .map_err(|e| PlatformError::Os(e.to_string()))?;
        Ok(Self {
            manager,
            tx,
            latest,
            signal: Mutex::new(sig_tx),
        })
    }

    fn poke(&self) {
        let _ = self.signal.lock().send(Signal::Refresh);
    }
}

/// Oturum olay aboneliklerinin belirteçleri.
#[derive(Debug, Clone, Copy)]
struct Tokens {
    properties: i64,
    playback: i64,
    timeline: i64,
}

struct Worker {
    manager: Manager,
    session: Option<Session>,
    tokens: Option<Tokens>,
    tx: broadcast::Sender<Option<MediaSnapshot>>,
    latest: Arc<Mutex<Option<MediaSnapshot>>>,
    cache: ArtworkCache,
    /// Son okunan kapağın parçası (`uygulama|başlık|sanatçı|albüm`).
    artwork_key: String,
    artwork: Option<CachedArtwork>,
    signal: mpsc::Sender<Signal>,
}

impl Worker {
    fn run(mut self, rx: mpsc::Receiver<Signal>) {
        let sig = self.signal.clone();
        let handler = TypedEventHandler::new(move |_, _| {
            let _ = sig.send(Signal::Rebind);
            Ok(())
        });
        let manager_token = match self.manager.CurrentSessionChanged(&handler) {
            Ok(t) => Some(t),
            Err(e) => {
                tracing::warn!("SMTC oturum değişimi izlenemiyor: {e}");
                None
            }
        };

        let mut rebind = true;
        loop {
            if rebind {
                self.rebind();
            }
            self.publish();

            let first = match rx.recv_timeout(IDLE_REFRESH) {
                Ok(s) => s,
                Err(RecvTimeoutError::Timeout) => {
                    rebind = false;
                    if self.session.is_none() {
                        // Oturum yokken boşuna yayın yapma; yalnızca yeniden bağlanmayı dene.
                        rebind = true;
                    }
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => break,
            };
            rebind = first == Signal::Rebind;
            loop {
                match rx.recv_timeout(DEBOUNCE) {
                    Ok(Signal::Rebind) => rebind = true,
                    Ok(Signal::Refresh) => {}
                    Err(_) => break,
                }
            }
        }

        self.unbind();
        if let Some(t) = manager_token {
            let _ = self.manager.RemoveCurrentSessionChanged(t);
        }
    }

    fn unbind(&mut self) {
        if let (Some(s), Some(t)) = (self.session.take(), self.tokens.take()) {
            let _ = s.RemoveMediaPropertiesChanged(t.properties);
            let _ = s.RemovePlaybackInfoChanged(t.playback);
            let _ = s.RemoveTimelinePropertiesChanged(t.timeline);
        }
    }

    fn rebind(&mut self) {
        let current = self.manager.GetCurrentSession().ok();
        let same = match (&self.session, &current) {
            (Some(a), Some(b)) => a == b,
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        self.unbind();
        let Some(session) = current else {
            return;
        };
        match self.subscribe(&session) {
            Ok(tokens) => self.tokens = Some(tokens),
            Err(e) => tracing::debug!("SMTC oturum olayları bağlanamadı: {e}"),
        }
        self.session = Some(session);
    }

    fn subscribe(&self, session: &Session) -> windows::core::Result<Tokens> {
        let properties = session.MediaPropertiesChanged(&refresh_handler(self.signal.clone()))?;
        let playback = session.PlaybackInfoChanged(&refresh_handler(self.signal.clone()))?;
        let timeline = session.TimelinePropertiesChanged(&refresh_handler(self.signal.clone()))?;
        Ok(Tokens {
            properties,
            playback,
            timeline,
        })
    }

    fn publish(&mut self) {
        let snapshot = match self.session.clone() {
            Some(s) => match self.read(&s) {
                Ok(snap) => snap,
                Err(e) => {
                    tracing::debug!("SMTC okunamadı: {e}");
                    return;
                }
            },
            None => None,
        };
        let mut latest = self.latest.lock();
        if *latest != snapshot || snapshot.is_some() {
            latest.clone_from(&snapshot);
            drop(latest);
            let _ = self.tx.send(snapshot);
        }
    }

    fn read(&mut self, s: &Session) -> windows::core::Result<Option<MediaSnapshot>> {
        let props = s.TryGetMediaPropertiesAsync()?.get()?;
        let title = props.Title()?.to_string_lossy();
        let artist = props.Artist()?.to_string_lossy();
        let album = props.AlbumTitle()?.to_string_lossy();
        let aumid = s.SourceAppUserModelId()?.to_string_lossy();

        let info = s.GetPlaybackInfo()?;
        let status = playback_status(info.PlaybackStatus()?.0);
        if title.trim().is_empty() && status == PlaybackStatus::Stopped {
            // Kapanmış veya içeriği olmayan oturum: adada gösterilecek bir şey yok.
            return Ok(None);
        }
        let controls = info.Controls()?;

        let timeline = s.GetTimelineProperties()?;
        let start = ticks_to_ms(timeline.StartTime()?.Duration);
        let end = ticks_to_ms(timeline.EndTime()?.Duration);
        let raw_pos = ticks_to_ms(timeline.Position()?.Duration);
        let updated = filetime_to_unix_ms(timeline.LastUpdatedTime()?.UniversalTime);
        let duration = end.saturating_sub(start);
        let now = now_ms();
        let position = timeline_position(
            raw_pos.saturating_sub(start),
            updated,
            duration,
            status == PlaybackStatus::Playing,
            now,
        );

        let (palette, artwork_url) = self.artwork(&props, &aumid, &title, &artist, &album);

        Ok(Some(MediaSnapshot {
            session_id: aumid.clone(),
            title,
            artist,
            album: Some(album).filter(|a| !a.trim().is_empty()),
            source_app: app_name_from_aumid(&aumid),
            status,
            position_ms: position,
            duration_ms: duration,
            position_at_ms: now,
            caps: MediaCaps {
                can_seek: duration > 0 && controls.IsPlaybackPositionEnabled()?,
                can_next: controls.IsNextEnabled()?,
                can_previous: controls.IsPreviousEnabled()?,
                can_play_pause: controls.IsPlayPauseToggleEnabled()?
                    || controls.IsPlayEnabled()?
                    || controls.IsPauseEnabled()?,
            },
            palette,
            artwork_url,
        }))
    }

    /// Kapak ve paleti döndürür; aynı parça için önbellekteki sonucu kullanır.
    fn artwork(
        &mut self,
        props: &Properties,
        aumid: &str,
        title: &str,
        artist: &str,
        album: &str,
    ) -> (Palette, Option<String>) {
        let key = format!("{aumid}|{title}|{artist}|{album}");
        if key != self.artwork_key {
            self.artwork_key = key;
            self.artwork = match read_thumbnail(props) {
                Ok(Some(bytes)) => match self.cache.store(&bytes) {
                    Ok(art) => Some(art),
                    Err(e) => {
                        tracing::debug!("kapak işlenemedi: {e}");
                        None
                    }
                },
                Ok(None) => None,
                Err(e) => {
                    tracing::debug!("kapak okunamadı: {e}");
                    None
                }
            };
        }
        match &self.artwork {
            Some(a) => (
                a.palette.clone(),
                Some(a.path.to_string_lossy().into_owned()),
            ),
            None => (fallback_palette(), None),
        }
    }
}

/// Oturum olayları için "yenile" sinyali gönderen işleyici.
fn refresh_handler<A>(sig: mpsc::Sender<Signal>) -> TypedEventHandler<Session, A>
where
    A: windows_core::RuntimeType + 'static,
{
    TypedEventHandler::new(move |_, _| {
        let _ = sig.send(Signal::Refresh);
        Ok(())
    })
}

fn read_thumbnail(props: &Properties) -> windows::core::Result<Option<Vec<u8>>> {
    // Kapağı olmayan oturumlarda `Thumbnail` boş döner; bu bir hata değildir.
    let Ok(reference) = props.Thumbnail() else {
        return Ok(None);
    };
    let stream = reference.OpenReadAsync()?.get()?;
    let size = stream.Size()?;
    if size == 0 || size > MAX_SOURCE_BYTES as u64 {
        return Ok(None);
    }
    let reader = DataReader::CreateDataReader(&stream)?;
    // `size` yukarıda 16 MiB ile sınırlandı; u32'ye sığar.
    let loaded = reader.LoadAsync(size as u32)?.get()?;
    let mut buf = vec![0u8; loaded as usize];
    reader.ReadBytes(&mut buf)?;
    Ok(Some(buf))
}

fn command(manager: &Manager, cmd: MediaCommand) -> Result<(), PlatformError> {
    let s = manager
        .GetCurrentSession()
        .map_err(|_| PlatformError::DeviceNotFound("etkin medya oturumu".into()))?;
    let op = match cmd {
        MediaCommand::Play => s.TryPlayAsync(),
        MediaCommand::Pause => s.TryPauseAsync(),
        MediaCommand::TogglePlayPause => s.TryTogglePlayPauseAsync(),
        MediaCommand::Next => s.TrySkipNextAsync(),
        MediaCommand::Previous => s.TrySkipPreviousAsync(),
        MediaCommand::SeekTo { position_ms } => {
            let controls = s.GetPlaybackInfo().and_then(|i| i.Controls()).map_err(os)?;
            if !controls.IsPlaybackPositionEnabled().map_err(os)? {
                return Err(PlatformError::Unsupported(
                    "bu uygulama konum atlamayı desteklemiyor",
                ));
            }
            let timeline = s.GetTimelineProperties().map_err(os)?;
            let start = timeline.StartTime().map_err(os)?.Duration;
            let end = timeline.EndTime().map_err(os)?.Duration;
            let target = start
                .saturating_add(ms_to_ticks(position_ms))
                .min(end.max(start));
            s.TryChangePlaybackPositionAsync(target)
        }
    };
    let accepted = op.and_then(|o| o.get()).map_err(os)?;
    if accepted {
        Ok(())
    } else {
        Err(PlatformError::Os(
            "medya uygulaması komutu kabul etmedi".into(),
        ))
    }
}

#[async_trait]
impl MediaSource for SmtcMedia {
    fn subscribe(&self) -> broadcast::Receiver<Option<MediaSnapshot>> {
        self.tx.subscribe()
    }

    async fn snapshot(&self) -> Result<Option<MediaSnapshot>, PlatformError> {
        Ok(self.latest.lock().clone())
    }

    async fn control(&self, cmd: MediaCommand) -> Result<(), PlatformError> {
        let manager = self.manager.clone();
        // WinRT çağrıları uygulamaya gidip dönene kadar bekler; tokio iş parçacığını
        // bloklamamak için ayrı bir iş parçacığında yürütülür.
        tokio::task::spawn_blocking(move || command(&manager, cmd))
            .await
            .map_err(|e| PlatformError::Os(e.to_string()))??;
        self.poke();
        Ok(())
    }
}
