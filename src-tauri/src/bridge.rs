//! Tarayıcı köprüsünü (cova-bridge) uygulamaya bağlar: belirteç özetini işletim
//! sistemi kasasında saklar, köprü okumalarını AI sağlayıcısına iletir ve köprü
//! durumunu arayüze yayınlar (ARCHITECTURE.md §9).

use std::sync::Arc;

use cova_bridge::{Bridge, BridgeEvent, TokenVault};
use cova_core::bridge::{PORTS, TOKEN_SECRET_NAME};
use cova_platform::{ExternalReading, SecretStore};
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;

/// Belirtecin SHA-256 özetini Credential Manager'da tutar; belirtecin kendisi
/// Cova'da hiç saklanmaz.
pub struct SecretVault(pub Arc<dyn SecretStore>);

impl std::fmt::Debug for SecretVault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SecretVault")
    }
}

impl TokenVault for SecretVault {
    fn load_hash(&self) -> Option<String> {
        match self.0.get(TOKEN_SECRET_NAME) {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!("köprü belirteç özeti okunamadı: {e}");
                None
            }
        }
    }

    fn store_hash(&self, hash: &str) -> Result<(), String> {
        self.0
            .set(TOKEN_SECRET_NAME, hash)
            .map_err(|e| e.to_string())
    }

    fn clear(&self) -> Result<(), String> {
        self.0.delete(TOKEN_SECRET_NAME).map_err(|e| e.to_string())
    }
}

/// Ayara göre köprüyü açar ya da kapatır. Kapalıyken hiçbir port dinlenmez.
pub async fn apply(app: &AppHandle) {
    let state = app.state::<AppState>();
    let enabled = state.settings().bridge.enabled;
    let bridge = state.bridge.clone();
    let running = bridge.status().listening_port.is_some();
    if enabled && !running {
        if let Err(e) = bridge.start(&PORTS).await {
            tracing::warn!("tarayıcı köprüsü açılamadı: {e}");
        }
    } else if !enabled && running {
        bridge.stop();
        state.services.ai.ingest(ExternalReading::Disconnected);
    }
}

/// Köprü olaylarını AI sağlayıcısına ve arayüze iletir.
pub fn spawn_forwarder(app: AppHandle, bridge: &Bridge) {
    let mut rx = bridge.subscribe();
    tauri::async_runtime::spawn(async move {
        let mut was_connected = false;
        loop {
            let event = match rx.recv().await {
                Ok(e) => e,
                Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                    tracing::debug!(n, "köprü olayları atlandı");
                    continue;
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            };
            let state = app.state::<AppState>();
            match event {
                BridgeEvent::Usage { usages, plan } => {
                    state
                        .services
                        .ai
                        .ingest(ExternalReading::Usages { usages, plan });
                }
                BridgeEvent::TabState {
                    claude_tab_open,
                    focused,
                } => state.services.ai.ingest(ExternalReading::TabState {
                    open: claude_tab_open,
                    focused,
                }),
                BridgeEvent::Paired { extension_id } => {
                    if let Err(e) = crate::update_settings(
                        &app,
                        &json!({ "bridge": { "extensionId": extension_id } }),
                    ) {
                        tracing::warn!("uzantı kimliği kaydedilemedi: {e}");
                    }
                }
                BridgeEvent::Status(status) => {
                    // Bağlantı kopunca sekme durumu da düşer; son okumalar ise
                    // 15 dakika sonra birleştiricide bayat işaretlenir.
                    if was_connected && !status.connected {
                        state.services.ai.ingest(ExternalReading::TabState {
                            open: false,
                            focused: false,
                        });
                    }
                    was_connected = status.connected;
                    if let Err(e) = app.emit("bridge://status", &status) {
                        tracing::warn!("köprü durumu gönderilemedi: {e}");
                    }
                }
            }
        }
    });
}
