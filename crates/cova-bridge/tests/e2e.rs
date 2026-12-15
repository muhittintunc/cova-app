//! Gerçek bir WebSocket istemcisiyle uçtan uca köprü testleri:
//! pair → hello → usage.update → birleştirici (ARCHITECTURE.md §9, Faz 3 kabul ölçütü).

// Bu dosyanın tamamı test kodudur; yardımcı fonksiyonlar da `#[test]` dışında kalır.
#![allow(clippy::panic)]

use std::sync::Arc;
use std::time::Duration;

use cova_bridge::{Bridge, BridgeEvent, MemoryVault, TokenVault};
use cova_core::ai::{AlertThresholds, StateInput, build_state};
use cova_core::bridge::pairing::hash_token;
use cova_core::model::{AlertLevel, Confidence, DataSource, UsageWindowKind};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

const EXT: &str = "abcdefghijklmnopabcdefghijklmnop";
const OTHER_EXT: &str = "ponmlkjihgfedcbaponmlkjihgfedcba";

async fn connect(port: u16, origin: &str) -> Result<Ws, String> {
    let mut req = format!("ws://127.0.0.1:{port}/")
        .into_client_request()
        .map_err(|e| e.to_string())?;
    req.headers_mut().insert(
        "Origin",
        HeaderValue::from_str(origin).map_err(|e| e.to_string())?,
    );
    tokio_tungstenite::connect_async(req)
        .await
        .map(|(ws, _)| ws)
        .map_err(|e| e.to_string())
}

async fn send(ws: &mut Ws, ty: &str, body: Value) {
    let msg = json!({ "v": 1, "type": ty, "id": "t1", "ts": 0, "body": body }).to_string();
    ws.send(Message::text(msg))
        .await
        .unwrap_or_else(|e| panic!("send: {e}"));
}

/// Sonraki metin mesajı; bağlantı kapandıysa `None`.
async fn recv(ws: &mut Ws) -> Option<Value> {
    loop {
        match timeout(Duration::from_secs(5), ws.next()).await.ok()?? {
            Ok(Message::Text(t)) => return serde_json::from_str(t.as_str()).ok(),
            Ok(Message::Close(_)) | Err(_) => return None,
            Ok(_) => {}
        }
    }
}

async fn expect_closed(ws: &mut Ws) {
    let closed = timeout(Duration::from_secs(5), async {
        loop {
            match ws.next().await {
                None | Some(Err(_)) | Some(Ok(Message::Close(_))) => return true,
                Some(Ok(_)) => {}
            }
        }
    })
    .await;
    assert_eq!(closed, Ok(true), "bağlantı kapanmalıydı");
}

async fn started(vault: Arc<MemoryVault>) -> (Bridge, u16) {
    let bridge = Bridge::new(vault, "0.1.0-test", None);
    let port = bridge
        .start(&[0])
        .await
        .unwrap_or_else(|e| panic!("start: {e}"));
    (bridge, port)
}

/// Eşleştirir ve belirteci döndürür.
async fn pair(bridge: &Bridge, port: u16) -> String {
    let info = bridge
        .start_pairing()
        .unwrap_or_else(|e| panic!("pairing: {e}"));
    let mut ws = connect(port, &format!("chrome-extension://{EXT}"))
        .await
        .unwrap_or_else(|e| panic!("{e}"));
    send(
        &mut ws,
        "pair",
        json!({ "code": info.code.to_lowercase(), "ext_version": "0.1.0" }),
    )
    .await;
    let reply = recv(&mut ws).await.unwrap_or_default();
    assert_eq!(reply["type"], "pair.ok", "{reply}");
    assert_eq!(reply["id"], "t1");
    reply["body"]["token"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

#[tokio::test]
async fn pair_hello_usage_reaches_aggregator() {
    let vault = Arc::new(MemoryVault::default());
    let (bridge, port) = started(Arc::clone(&vault)).await;
    let mut events = bridge.subscribe();

    let token = pair(&bridge, port).await;
    assert_eq!(token.len(), 64);
    // Cova belirtecin kendisini değil, yalnızca özetini saklar.
    assert_eq!(vault.load_hash(), Some(hash_token(&token)));
    assert!(bridge.status().paired);
    assert_eq!(bridge.status().extension_id.as_deref(), Some(EXT));
    assert!(bridge.status().pairing.is_none(), "kod tek kullanımlık");

    let mut ws = connect(port, &format!("chrome-extension://{EXT}"))
        .await
        .unwrap_or_else(|e| panic!("{e}"));
    send(
        &mut ws,
        "hello",
        json!({ "token": token, "ext_version": "0.1.0" }),
    )
    .await;
    let reply = recv(&mut ws).await.unwrap_or_default();
    assert_eq!(reply["type"], "hello.ok");
    assert_eq!(reply["body"]["wants"][0], "usage");

    send(&mut ws, "ping", json!({})).await;
    assert_eq!(recv(&mut ws).await.unwrap_or_default()["type"], "pong");

    send(
        &mut ws,
        "usage.update",
        json!({
            "plan": "Max",
            "source": "usage_page",
            "selectors_version": "2026.12.1",
            "windows": [
                { "kind": "session", "used_pct": 96.4, "resets_at": "2099-01-01T00:00:00Z" },
                { "kind": "weekly", "used_pct": 41 },
                { "kind": "weekly_model", "label": "Opus", "used_pct": 12 }
            ]
        }),
    )
    .await;

    let usages = timeout(Duration::from_secs(5), async {
        loop {
            if let Ok(BridgeEvent::Usage { usages, plan }) = events.recv().await {
                assert_eq!(plan.as_deref(), Some("Max"));
                return usages;
            }
        }
    })
    .await
    .unwrap_or_default();
    assert_eq!(usages.len(), 3);

    let now = usages[0].observed_at_ms;
    let state = build_state(
        StateInput {
            readings: &usages,
            active: true,
            ..StateInput::default()
        },
        now,
        AlertThresholds::default(),
    );
    let session = state
        .usages
        .iter()
        .find(|u| u.window == UsageWindowKind::Session5h)
        .unwrap_or_else(|| panic!("oturum penceresi yok"));
    assert_eq!(session.source, DataSource::BrowserBridge);
    assert_eq!(session.confidence, Confidence::Exact);
    assert_eq!(state.alert, AlertLevel::Red);
    assert_eq!(
        bridge.status().selectors_version.as_deref(),
        Some("2026.12.1")
    );
    assert!(bridge.status().connected);

    // Uygulama yenileme isteyebilir.
    bridge.request_refresh();
    assert_eq!(
        recv(&mut ws).await.unwrap_or_default()["type"],
        "refresh.request"
    );

    // Eşleştirmeyi kaldırmak bağlantıyı keser ve eski belirteci geçersiz kılar.
    bridge.unpair().unwrap_or_else(|e| panic!("{e}"));
    expect_closed(&mut ws).await;
    assert_eq!(vault.load_hash(), None);
    bridge.stop();
}

#[tokio::test]
async fn foreign_origins_and_hosts_are_rejected() {
    let (bridge, port) = started(Arc::default()).await;
    assert!(connect(port, "https://claude.ai").await.is_err());
    assert!(connect(port, "null").await.is_err());
    // Eşleştirmeden sonra yalnızca o uzantı bağlanabilir.
    let _ = pair(&bridge, port).await;
    assert!(
        connect(port, &format!("chrome-extension://{OTHER_EXT}"))
            .await
            .is_err()
    );
    assert!(
        connect(port, &format!("chrome-extension://{EXT}"))
            .await
            .is_ok()
    );

    // DNS yeniden bağlama: yerel olmayan Host başlığı.
    let mut req = format!("ws://127.0.0.1:{port}/")
        .into_client_request()
        .unwrap_or_else(|e| panic!("{e}"));
    req.headers_mut().insert(
        "Origin",
        HeaderValue::from_static("chrome-extension://abcdefghijklmnopabcdefghijklmnop"),
    );
    req.headers_mut()
        .insert("Host", HeaderValue::from_static("evil.example:47631"));
    assert!(tokio_tungstenite::connect_async(req).await.is_err());
    bridge.stop();
}

#[tokio::test]
async fn bad_token_and_unauthenticated_messages_close() {
    let vault = Arc::new(MemoryVault::default());
    let (bridge, port) = started(Arc::clone(&vault)).await;
    let token = pair(&bridge, port).await;

    let mut ws = connect(port, &format!("chrome-extension://{EXT}"))
        .await
        .unwrap_or_else(|e| panic!("{e}"));
    send(&mut ws, "hello", json!({ "token": "0".repeat(64) })).await;
    assert_eq!(
        recv(&mut ws).await.unwrap_or_default()["body"]["code"],
        "bad_token"
    );
    expect_closed(&mut ws).await;

    let mut ws = connect(port, &format!("chrome-extension://{EXT}"))
        .await
        .unwrap_or_else(|e| panic!("{e}"));
    send(
        &mut ws,
        "usage.update",
        json!({ "windows": [{ "kind": "session", "used_pct": 1 }] }),
    )
    .await;
    assert_eq!(
        recv(&mut ws).await.unwrap_or_default()["body"]["code"],
        "unauthorized"
    );
    expect_closed(&mut ws).await;

    // Kullanılmış kodla ikinci eşleştirme olmaz.
    let mut ws = connect(port, &format!("chrome-extension://{EXT}"))
        .await
        .unwrap_or_else(|e| panic!("{e}"));
    send(&mut ws, "pair", json!({ "code": "ABCDEFGH" })).await;
    assert_eq!(
        recv(&mut ws).await.unwrap_or_default()["body"]["code"],
        "not_pairing"
    );
    assert!(!token.is_empty());
    bridge.stop();
}

#[tokio::test]
async fn five_wrong_codes_lock_pairing() {
    let (bridge, port) = started(Arc::default()).await;
    let info = bridge.start_pairing().unwrap_or_else(|e| panic!("{e}"));
    let wrong = if info.code == "AAAAAAAA" {
        "BBBBBBBB"
    } else {
        "AAAAAAAA"
    };
    let mut ws = connect(port, &format!("chrome-extension://{EXT}"))
        .await
        .unwrap_or_else(|e| panic!("{e}"));
    for _ in 0..4 {
        send(&mut ws, "pair", json!({ "code": wrong })).await;
        assert_eq!(
            recv(&mut ws).await.unwrap_or_default()["body"]["code"],
            "pair_wrong"
        );
    }
    send(&mut ws, "pair", json!({ "code": wrong })).await;
    assert_eq!(
        recv(&mut ws).await.unwrap_or_default()["body"]["code"],
        "pair_locked"
    );
    expect_closed(&mut ws).await;
    assert!(bridge.status().pairing.is_none());
    assert!(!bridge.status().paired);
    bridge.stop();
}

#[tokio::test]
async fn silent_connection_is_closed_after_three_seconds() {
    let (bridge, port) = started(Arc::default()).await;
    let _ = bridge.start_pairing();
    let mut ws = connect(port, &format!("chrome-extension://{EXT}"))
        .await
        .unwrap_or_else(|e| panic!("{e}"));
    let started = std::time::Instant::now();
    assert_eq!(
        recv(&mut ws).await.unwrap_or_default()["body"]["code"],
        "auth_timeout"
    );
    expect_closed(&mut ws).await;
    let waited = started.elapsed();
    assert!(
        waited >= Duration::from_millis(2_500) && waited < Duration::from_secs(5),
        "{waited:?}"
    );
    bridge.stop();
}

#[tokio::test]
async fn oversized_frames_and_floods_are_limited() {
    let (bridge, port) = started(Arc::default()).await;
    let token = pair(&bridge, port).await;

    let mut ws = connect(port, &format!("chrome-extension://{EXT}"))
        .await
        .unwrap_or_else(|e| panic!("{e}"));
    send(&mut ws, "hello", json!({ "token": token })).await;
    assert_eq!(recv(&mut ws).await.unwrap_or_default()["type"], "hello.ok");
    // Saniyede en fazla 10 mesaj: aynı saniyedeki hello da sayılır, 30 ping'in 9'u yanıtlanır.
    for _ in 0..30 {
        send(&mut ws, "ping", json!({})).await;
    }
    let mut pongs = 0;
    while let Ok(Some(Ok(Message::Text(_)))) = timeout(Duration::from_millis(400), ws.next()).await
    {
        pongs += 1;
    }
    assert!((9..=10).contains(&pongs), "{pongs}");

    // 16 KB'ı aşan çerçeve bağlantıyı kapatır.
    let big = "x".repeat(17 * 1024);
    let _ = ws
        .send(Message::text(
            json!({ "v": 1, "type": "ping", "body": { "pad": big } }).to_string(),
        ))
        .await;
    expect_closed(&mut ws).await;
    bridge.stop();
}

#[tokio::test]
async fn stopped_bridge_releases_its_port() {
    let (bridge, port) = started(Arc::default()).await;
    assert_eq!(bridge.status().listening_port, Some(port));
    bridge.stop();
    assert_eq!(bridge.status().listening_port, None);
    assert!(bridge.start_pairing().is_err(), "kapalıyken kod üretilmez");
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(
        connect(port, &format!("chrome-extension://{EXT}"))
            .await
            .is_err()
    );
    let again = Bridge::new(Arc::new(MemoryVault::default()), "t", None);
    assert_eq!(
        again.start(&[port]).await.ok(),
        Some(port),
        "port serbest kaldı"
    );
    again.stop();
}

/// Durum yayınını bekler (olaylar eşzamansız işlenir).
async fn wait_status(
    bridge: &Bridge,
    pred: impl Fn(&cova_core::bridge::BridgeStatus) -> bool,
) -> bool {
    timeout(Duration::from_secs(5), async {
        loop {
            if pred(&bridge.status()) {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap_or(false)
}

#[tokio::test]
async fn selector_miss_is_reported_and_cleared_by_a_good_read() {
    let vault = Arc::new(MemoryVault::default());
    let (bridge, port) = started(Arc::clone(&vault)).await;
    let token = pair(&bridge, port).await;
    let mut ws = connect(port, &format!("chrome-extension://{EXT}"))
        .await
        .unwrap_or_else(|e| panic!("{e}"));
    send(&mut ws, "hello", json!({ "token": token })).await;
    assert_eq!(recv(&mut ws).await.unwrap_or_default()["type"], "hello.ok");

    send(
        &mut ws,
        "selector.miss",
        json!({
            "page": "usage_page",
            "selectors_version": "2026.12.1",
            "progress_found": 2,
            "percent_text_found": true
        }),
    )
    .await;
    assert!(wait_status(&bridge, |s| s.selector_miss.is_some()).await);
    let miss = bridge
        .status()
        .selector_miss
        .unwrap_or_else(|| unreachable!());
    assert_eq!(miss.page, "usage_page");
    assert_eq!(miss.selectors_version.as_deref(), Some("2026.12.1"));
    assert_eq!(miss.progress_found, 2);
    assert!(miss.percent_text_found);

    // Bilinmeyen sayfa reddedilir, bağlantı açık kalır.
    send(&mut ws, "selector.miss", json!({ "page": "somewhere" })).await;
    assert_eq!(
        recv(&mut ws).await.unwrap_or_default()["body"]["code"],
        "bad_body"
    );

    // Sohbet uyarısından gelen okuma sayfa sorununu çözmez.
    send(
        &mut ws,
        "usage.update",
        json!({ "source": "chat_banner", "windows": [{ "kind": "session", "used_pct": 50 }] }),
    )
    .await;
    assert!(wait_status(&bridge, |s| s.last_update_ms.is_some()).await);
    assert!(bridge.status().selector_miss.is_some());

    // Kullanım sayfası okunabilince bildirim temizlenir.
    send(
        &mut ws,
        "usage.update",
        json!({ "source": "usage_page", "windows": [{ "kind": "session", "used_pct": 51 }] }),
    )
    .await;
    assert!(wait_status(&bridge, |s| s.selector_miss.is_none()).await);
    bridge.stop();
}

#[tokio::test]
async fn selector_miss_requires_authentication() {
    let vault = Arc::new(MemoryVault::default());
    let (bridge, port) = started(vault).await;
    let mut ws = connect(port, &format!("chrome-extension://{EXT}"))
        .await
        .unwrap_or_else(|e| panic!("{e}"));
    send(&mut ws, "selector.miss", json!({ "page": "usage_page" })).await;
    assert_eq!(
        recv(&mut ws).await.unwrap_or_default()["body"]["code"],
        "unauthorized"
    );
    expect_closed(&mut ws).await;
    assert!(bridge.status().selector_miss.is_none());
    bridge.stop();
}
