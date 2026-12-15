//! Cova tarayıcı köprüsü (ARCHITECTURE.md §9).
//!
//! Chrome/Edge uzantısı claude.ai kullanım sayfasını okur ve bu sunucuya bildirir.
//! Güvenlik kuralları:
//! - yalnızca `127.0.0.1` üzerinde, 47631–47635 portlarından ilk boş olanda dinlenir;
//!   köprü kapalıyken hiçbir port açılmaz,
//! - el sıkışmada `Host` yerel olmalı ve `Origin` bir uzantı (`chrome-extension://<id>`)
//!   olmalıdır; eşleştirmeden sonra yalnızca o uzantı kabul edilir,
//! - bağlantı 3 saniye içinde `pair` (tek kullanımlık kod) veya `hello` (belirteç) ile
//!   doğrulanmazsa kapatılır,
//! - belirteç 32 rastgele bayttır; Cova yalnızca SHA-256 özetini saklar,
//! - çerçeve ve mesaj en fazla 16 KB, bağlantı başına saniyede en fazla 10 mesaj.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use cova_core::bridge::pairing::{
    PairAttempt, PendingPairing, code_from_random, hash_token, token_from_random, verify_token,
};
use cova_core::bridge::protocol::{
    Inbound, Outbound, UsageSource, encode, parse_inbound, to_usages,
};
use cova_core::bridge::rate::RateLimiter;
use cova_core::bridge::{
    AUTH_TIMEOUT_MS, BridgeStatus, MAX_FRAME_BYTES, MAX_MSGS_PER_SEC, PairingInfo, SelectorMiss,
    extension_id_from_origin,
};
use cova_core::model::{AiUsage, EpochMs};
use futures_util::{SinkExt, StreamExt};
use parking_lot::Mutex;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, watch};
use tokio::time::{Instant, sleep_until, timeout};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::StatusCode;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

/// Aynı anda açık en fazla bağlantı (bir tarayıcıda birden çok profil olabilir).
pub const MAX_CONNECTIONS: usize = 4;
/// Bu süre boyunca hiç mesaj gelmezse bağlantı kapatılır (uzantı 20 sn'de bir ping atar).
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(90);
/// Hız sınırı bu kadar aşılırsa bağlantı kapatılır.
const MAX_RATE_DROPS: u32 = 50;

fn now_ms() -> EpochMs {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

/// Belirteç özetinin saklandığı yer (Windows'ta Credential Manager).
pub trait TokenVault: Send + Sync + std::fmt::Debug {
    fn load_hash(&self) -> Option<String>;
    fn store_hash(&self, hash: &str) -> Result<(), String>;
    fn clear(&self) -> Result<(), String>;
}

/// Bellekte tutan kasa (testler ve mock mod).
#[derive(Debug, Default)]
pub struct MemoryVault(Mutex<Option<String>>);

impl TokenVault for MemoryVault {
    fn load_hash(&self) -> Option<String> {
        self.0.lock().clone()
    }
    fn store_hash(&self, hash: &str) -> Result<(), String> {
        *self.0.lock() = Some(hash.to_owned());
        Ok(())
    }
    fn clear(&self) -> Result<(), String> {
        *self.0.lock() = None;
        Ok(())
    }
}

/// Uygulamaya giden olaylar.
#[derive(Debug, Clone)]
pub enum BridgeEvent {
    Usage {
        usages: Vec<AiUsage>,
        plan: Option<String>,
    },
    TabState {
        claude_tab_open: bool,
        focused: bool,
    },
    /// Yeni bir uzantı eşleşti; uygulama kimliği ayarlara yazmalı.
    Paired {
        extension_id: String,
    },
    Status(BridgeStatus),
}

#[derive(Debug, thiserror::Error)]
pub enum BridgeError {
    #[error("köprü kapalı")]
    NotRunning,
    #[error("47631–47635 portlarının hiçbiri açılamadı")]
    NoPort,
    #[error("rastgele sayı üretilemedi")]
    Random,
    #[error("belirteç kaydedilemedi: {0}")]
    Vault(String),
}

#[derive(Debug, Default)]
struct State {
    port: Option<u16>,
    shutdown: Option<watch::Sender<bool>>,
    pending: Option<PendingPairing>,
    extension_id: Option<String>,
    paired: bool,
    open: usize,
    authed: usize,
    claude_tab_open: bool,
    last_update_ms: Option<EpochMs>,
    selectors_version: Option<String>,
    selector_miss: Option<SelectorMiss>,
    error: Option<String>,
}

#[derive(Debug)]
struct Inner {
    state: Mutex<State>,
    vault: Arc<dyn TokenVault>,
    events: broadcast::Sender<BridgeEvent>,
    outbound: broadcast::Sender<Outbound>,
    /// Eşleştirme kaldırıldığında doğrulanmış bağlantıları kapatmak için.
    kick: watch::Sender<u64>,
    server_version: String,
}

impl Inner {
    fn status(&self) -> BridgeStatus {
        let now = now_ms();
        let s = self.state.lock();
        BridgeStatus {
            enabled: s.port.is_some(),
            listening_port: s.port,
            paired: s.paired,
            extension_id: s.extension_id.clone(),
            connected: s.authed > 0,
            claude_tab_open: s.claude_tab_open && s.authed > 0,
            last_update_ms: s.last_update_ms,
            selectors_version: s.selectors_version.clone(),
            pairing: s
                .pending
                .as_ref()
                .filter(|p| p.is_usable(now))
                .map(|p| PairingInfo {
                    code: p.code().to_owned(),
                    expires_at_ms: p.expires_at_ms,
                    attempts_left: p.attempts_left,
                }),
            selector_miss: s.selector_miss.clone(),
            error: s.error.clone(),
        }
    }

    fn publish_status(&self) {
        let _ = self.events.send(BridgeEvent::Status(self.status()));
    }
}

/// Köprü sunucusu. Ucuzca kopyalanır.
#[derive(Debug, Clone)]
pub struct Bridge {
    inner: Arc<Inner>,
}

impl Bridge {
    #[must_use]
    pub fn new(
        vault: Arc<dyn TokenVault>,
        server_version: &str,
        extension_id: Option<String>,
    ) -> Self {
        let (events, _) = broadcast::channel(64);
        let (outbound, _) = broadcast::channel(16);
        let (kick, _) = watch::channel(0);
        let paired = vault.load_hash().is_some();
        Self {
            inner: Arc::new(Inner {
                state: Mutex::new(State {
                    extension_id,
                    paired,
                    ..State::default()
                }),
                vault,
                events,
                outbound,
                kick,
                server_version: server_version.to_owned(),
            }),
        }
    }

    #[must_use]
    pub fn subscribe(&self) -> broadcast::Receiver<BridgeEvent> {
        self.inner.events.subscribe()
    }

    #[must_use]
    pub fn status(&self) -> BridgeStatus {
        self.inner.status()
    }

    /// Sunucuyu açar ve dinlenen portu döndürür. Zaten açıksa aynı portu döndürür.
    /// Testlerde `ports = [0]` ile işletim sistemi boş bir port seçer.
    pub async fn start(&self, ports: &[u16]) -> Result<u16, BridgeError> {
        if let Some(p) = self.inner.state.lock().port {
            return Ok(p);
        }
        let mut bound = None;
        for &p in ports {
            match TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, p))).await {
                Ok(l) => {
                    bound = Some(l);
                    break;
                }
                Err(e) => tracing::debug!(port = p, error = %e, "köprü portu dolu"),
            }
        }
        let Some(listener) = bound else {
            self.inner.state.lock().error = Some(BridgeError::NoPort.to_string());
            self.inner.publish_status();
            return Err(BridgeError::NoPort);
        };
        let port = listener.local_addr().map(|a| a.port()).unwrap_or_default();
        let (tx, rx) = watch::channel(false);
        {
            let mut s = self.inner.state.lock();
            s.port = Some(port);
            s.shutdown = Some(tx);
            s.error = None;
        }
        tokio::spawn(accept_loop(Arc::clone(&self.inner), listener, port, rx));
        tracing::info!(port, "tarayıcı köprüsü dinliyor (127.0.0.1)");
        self.inner.publish_status();
        Ok(port)
    }

    /// Sunucuyu ve tüm bağlantıları kapatır; port serbest kalır.
    pub fn stop(&self) {
        let mut s = self.inner.state.lock();
        if let Some(tx) = s.shutdown.take() {
            let _ = tx.send(true);
        }
        s.port = None;
        s.pending = None;
        drop(s);
        self.inner.publish_status();
    }

    /// Yeni tek kullanımlık kod üretir (öncekini geçersiz kılar).
    pub fn start_pairing(&self) -> Result<PairingInfo, BridgeError> {
        let mut bytes = [0u8; 8];
        getrandom::fill(&mut bytes).map_err(|_| BridgeError::Random)?;
        let now = now_ms();
        let mut s = self.inner.state.lock();
        if s.port.is_none() {
            return Err(BridgeError::NotRunning);
        }
        let p = PendingPairing::new(code_from_random(&bytes), now);
        let info = PairingInfo {
            code: p.code().to_owned(),
            expires_at_ms: p.expires_at_ms,
            attempts_left: p.attempts_left,
        };
        s.pending = Some(p);
        drop(s);
        self.inner.publish_status();
        Ok(info)
    }

    pub fn cancel_pairing(&self) {
        self.inner.state.lock().pending = None;
        self.inner.publish_status();
    }

    /// Belirteci siler, uzantı kimliğini unutur ve doğrulanmış bağlantıları kapatır.
    pub fn unpair(&self) -> Result<(), BridgeError> {
        self.inner.vault.clear().map_err(BridgeError::Vault)?;
        {
            let mut s = self.inner.state.lock();
            s.paired = false;
            s.extension_id = None;
            s.last_update_ms = None;
            s.claude_tab_open = false;
            s.selector_miss = None;
        }
        self.inner.kick.send_modify(|g| *g += 1);
        self.inner.publish_status();
        Ok(())
    }

    /// Bağlı uzantıdan kullanım sayfasını yeniden okumasını ister.
    pub fn request_refresh(&self) {
        let _ = self.inner.outbound.send(Outbound::RefreshRequest);
    }
}

async fn accept_loop(
    inner: Arc<Inner>,
    listener: TcpListener,
    port: u16,
    mut shutdown: watch::Receiver<bool>,
) {
    loop {
        tokio::select! {
            _ = shutdown.changed() => break,
            accepted = listener.accept() => {
                let Ok((stream, peer)) = accepted else { continue };
                if !peer.ip().is_loopback() {
                    continue;
                }
                {
                    let mut s = inner.state.lock();
                    if s.open >= MAX_CONNECTIONS {
                        tracing::warn!("köprü: bağlantı sınırı aşıldı");
                        continue;
                    }
                    s.open += 1;
                }
                let inner2 = Arc::clone(&inner);
                let sd = shutdown.clone();
                tokio::spawn(async move {
                    handle_connection(&inner2, stream, port, sd).await;
                    inner2.state.lock().open -= 1;
                });
            }
        }
    }
    tracing::info!(port, "tarayıcı köprüsü kapandı");
}

fn host_is_local(host: &str, port: u16) -> bool {
    host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}")
}

fn reject(status: StatusCode) -> ErrorResponse {
    let mut r = ErrorResponse::new(None);
    *r.status_mut() = status;
    r
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Auth {
    None,
    Authed,
}

async fn handle_connection(
    inner: &Arc<Inner>,
    stream: TcpStream,
    port: u16,
    mut shutdown: watch::Receiver<bool>,
) {
    let origin_id: Arc<Mutex<Option<String>>> = Arc::default();
    let cb_origin = Arc::clone(&origin_id);
    let cb_inner = Arc::clone(inner);
    let callback = move |req: &Request, resp: Response| -> Result<Response, ErrorResponse> {
        let header = |n: &str| {
            req.headers()
                .get(n)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
        };
        if !host_is_local(header("host"), port) {
            return Err(reject(StatusCode::FORBIDDEN));
        }
        let Some(id) = extension_id_from_origin(header("origin")) else {
            return Err(reject(StatusCode::FORBIDDEN));
        };
        let s = cb_inner.state.lock();
        let pairing_open = s.pending.as_ref().is_some_and(|p| p.is_usable(now_ms()));
        if !pairing_open && s.extension_id.as_deref().is_some_and(|known| known != id) {
            return Err(reject(StatusCode::FORBIDDEN));
        }
        drop(s);
        *cb_origin.lock() = Some(id);
        Ok(resp)
    };
    let config = WebSocketConfig::default()
        .max_message_size(Some(MAX_FRAME_BYTES))
        .max_frame_size(Some(MAX_FRAME_BYTES));
    let handshake = tokio_tungstenite::accept_hdr_async_with_config(stream, callback, Some(config));
    let ws = match timeout(Duration::from_millis(AUTH_TIMEOUT_MS), handshake).await {
        Ok(Ok(ws)) => ws,
        Ok(Err(e)) => {
            tracing::debug!(error = %e, "köprü el sıkışması reddedildi");
            return;
        }
        Err(_) => return,
    };
    let Some(ext_id) = origin_id.lock().clone() else {
        return;
    };
    let (mut tx, mut rx) = ws.split();
    let auth_deadline = Instant::now() + Duration::from_millis(AUTH_TIMEOUT_MS);
    let mut auth = Auth::None;
    let mut rate = RateLimiter::new(MAX_MSGS_PER_SEC, 1000);
    let mut drops = 0u32;
    let mut out_rx = inner.outbound.subscribe();
    let mut kick = inner.kick.subscribe();
    let version = inner.server_version.clone();

    macro_rules! send {
        ($msg:expr, $reply:expr) => {{
            let text = encode(&$msg, $reply, now_ms(), &version);
            if tx.send(Message::text(text)).await.is_err() {
                break;
            }
        }};
    }

    loop {
        tokio::select! {
            _ = shutdown.changed() => break,
            _ = kick.changed(), if auth == Auth::Authed => break,
            () = sleep_until(auth_deadline), if auth == Auth::None => {
                send!(Outbound::Error { code: "auth_timeout".into(), message: "pair or hello expected within 3 s".into() }, None);
                break;
            }
            out = out_rx.recv(), if auth == Auth::Authed => {
                if let Ok(msg) = out {
                    send!(msg, None);
                }
            }
            incoming = timeout(IDLE_TIMEOUT, rx.next()) => {
                let text = match incoming {
                    Err(_) | Ok(None) | Ok(Some(Err(_))) => break,
                    Ok(Some(Ok(Message::Close(_)))) => break,
                    Ok(Some(Ok(Message::Text(t)))) => t,
                    Ok(Some(Ok(Message::Ping(_) | Message::Pong(_)))) => continue,
                    Ok(Some(Ok(_))) => {
                        send!(Outbound::Error { code: "text_only".into(), message: "only text frames are accepted".into() }, None);
                        continue;
                    }
                };
                if !rate.allow(now_ms()) {
                    drops += 1;
                    if drops >= MAX_RATE_DROPS {
                        break;
                    }
                    continue;
                }
                let (env, msg) = match parse_inbound(text.as_str()) {
                    Ok(x) => x,
                    Err(e) => {
                        tracing::debug!(code = e.code(), "köprü: geçersiz mesaj atlandı");
                        send!(Outbound::Error { code: e.code().into(), message: e.message().into() }, None);
                        continue;
                    }
                };
                let reply = env.id.as_deref();
                if auth == Auth::None && !msg.allowed_before_auth() {
                    send!(Outbound::Error { code: "unauthorized".into(), message: "hello first".into() }, reply);
                    break;
                }
                match msg {
                    Inbound::Pair { code, .. } => match try_pair(inner, &code, &ext_id) {
                        Ok(token) => {
                            send!(Outbound::PairOk { token }, reply);
                            auth = authenticate(inner, auth);
                        }
                        Err((code, message, close)) => {
                            send!(Outbound::Error { code: code.into(), message }, reply);
                            if close {
                                break;
                            }
                        }
                    },
                    Inbound::Hello { token, .. } => {
                        let known = inner.state.lock().extension_id.clone();
                        let hash = inner.vault.load_hash();
                        let ok = known.as_deref() == Some(ext_id.as_str())
                            && hash.is_some_and(|h| verify_token(&token, &h));
                        if !ok {
                            send!(Outbound::Error { code: "bad_token".into(), message: "pair again".into() }, reply);
                            break;
                        }
                        send!(Outbound::HelloOk, reply);
                        auth = authenticate(inner, auth);
                    }
                    Inbound::UsageUpdate(update) => {
                        let now = now_ms();
                        let usages = to_usages(&update, now);
                        {
                            let mut s = inner.state.lock();
                            s.last_update_ms = Some(now);
                            s.selectors_version.clone_from(&update.selectors_version);
                            if update.source == UsageSource::UsagePage {
                                // Sayfa yeniden okunabildi: önceki "eşleşmedi" bildirimi geçersiz.
                                s.selector_miss = None;
                            }
                        }
                        let _ = inner.events.send(BridgeEvent::Usage { usages, plan: update.plan });
                        inner.publish_status();
                    }
                    Inbound::TabState { claude_tab_open, focused } => {
                        inner.state.lock().claude_tab_open = claude_tab_open;
                        let _ = inner.events.send(BridgeEvent::TabState { claude_tab_open, focused });
                        inner.publish_status();
                    }
                    Inbound::SelectorMiss { page, selectors_version, progress_found, percent_text_found } => {
                        tracing::info!(
                            page = page.as_str(),
                            selectors = selectors_version.as_deref().unwrap_or("?"),
                            progress_found,
                            percent_text_found,
                            "köprü: claude.ai sayfasında seçiciler eşleşmedi"
                        );
                        inner.state.lock().selector_miss = Some(SelectorMiss {
                            page: page.as_str().to_owned(),
                            selectors_version,
                            progress_found,
                            percent_text_found,
                            at_ms: now_ms(),
                        });
                        inner.publish_status();
                    }
                    Inbound::Ping => send!(Outbound::Pong, reply),
                    Inbound::Pong | Inbound::Unknown(_) => {}
                }
            }
        }
    }
    let _ = tx.close().await;
    if auth == Auth::Authed {
        let mut s = inner.state.lock();
        s.authed = s.authed.saturating_sub(1);
        if s.authed == 0 {
            s.claude_tab_open = false;
        }
        drop(s);
        inner.publish_status();
    }
}

fn authenticate(inner: &Inner, current: Auth) -> Auth {
    if current == Auth::None {
        inner.state.lock().authed += 1;
        inner.publish_status();
    }
    Auth::Authed
}

/// Eşleştirme denemesi. Hata: (kod, mesaj, bağlantı kapatılsın mı).
fn try_pair(
    inner: &Inner,
    code: &str,
    ext_id: &str,
) -> Result<String, (&'static str, String, bool)> {
    let now = now_ms();
    let outcome = {
        let mut s = inner.state.lock();
        let Some(p) = s.pending.as_mut() else {
            return Err(("not_pairing", "start pairing in Cova first".into(), true));
        };
        let outcome = p.check(code, now);
        if !matches!(outcome, PairAttempt::Wrong { .. }) {
            // Kabul, süre dolumu ve kilit: kod tek kullanımlıktır.
            s.pending = None;
        }
        outcome
    };
    let result = match outcome {
        PairAttempt::Accepted => {
            let mut bytes = [0u8; 32];
            if getrandom::fill(&mut bytes).is_err() {
                return Err(("internal", "random source failed".into(), true));
            }
            let token = token_from_random(&bytes);
            if let Err(e) = inner.vault.store_hash(&hash_token(&token)) {
                inner.state.lock().error = Some(BridgeError::Vault(e).to_string());
                inner.publish_status();
                return Err(("internal", "could not store token".into(), true));
            }
            {
                let mut s = inner.state.lock();
                s.paired = true;
                s.extension_id = Some(ext_id.to_owned());
                s.error = None;
            }
            let _ = inner.events.send(BridgeEvent::Paired {
                extension_id: ext_id.to_owned(),
            });
            Ok(token)
        }
        PairAttempt::Wrong { attempts_left } => Err((
            "pair_wrong",
            format!("wrong code, {attempts_left} attempts left"),
            false,
        )),
        PairAttempt::Expired => Err(("pair_expired", "code expired".into(), true)),
        PairAttempt::Locked => Err(("pair_locked", "too many attempts".into(), true)),
    };
    inner.publish_status();
    result
}
