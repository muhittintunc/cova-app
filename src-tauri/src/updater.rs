//! Güncelleyici şablonu (ARCHITECTURE.md §12.5, Karar K11).
//!
//! Güncelleme kaynağı ve imza anahtarı derleme sırasında verilir:
//! `COVA_UPDATER_PUBKEY` (minisign genel anahtarı) ve `COVA_UPDATER_ENDPOINT`
//! (`latest.json` adresi, https). İkisi yoksa eklenti hiç yüklenmez, arayüz
//! denetim düğmesini göstermez ve hiçbir ağ çağrısı yapılmaz. Hangi sunucunun
//! kullanılacağı ve kod imzalama kararı K11'de sende.

use std::sync::LazyLock;

use cova_core::update::{UpdateInfo, UpdateStatus, due};
use parking_lot::Mutex;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::error::{CmdResult, CommandError};
use crate::state::AppState;

const PUBKEY: Option<&str> = option_env!("COVA_UPDATER_PUBKEY");
const ENDPOINT: Option<&str> = option_env!("COVA_UPDATER_ENDPOINT");

static PENDING: LazyLock<Mutex<Option<Update>>> = LazyLock::new(|| Mutex::new(None));
static LAST_ERROR: LazyLock<Mutex<Option<String>>> = LazyLock::new(|| Mutex::new(None));

#[must_use]
pub fn configured() -> bool {
    PUBKEY.is_some_and(|p| !p.trim().is_empty())
        && ENDPOINT.is_some_and(|e| e.trim().starts_with("https://"))
}

/// Yapılandırılmışsa eklentiyi döndürür.
pub fn plugin() -> Option<tauri::plugin::TauriPlugin<tauri::Wry, tauri_plugin_updater::Config>> {
    let pk = PUBKEY.filter(|_| configured())?;
    Some(tauri_plugin_updater::Builder::new().pubkey(pk).build())
}

fn now_unix_s() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub fn status(app: &AppHandle) -> UpdateStatus {
    UpdateStatus {
        configured: configured(),
        current_version: app.package_info().version.to_string(),
        available: PENDING.lock().as_ref().map(|u| UpdateInfo {
            version: u.version.clone(),
            notes: u.body.clone(),
        }),
        last_check_unix_s: app.state::<AppState>().settings().updates.last_check_unix_s,
        error: LAST_ERROR.lock().clone(),
    }
}

pub async fn check(app: &AppHandle) -> CmdResult<UpdateStatus> {
    if !configured() {
        return Ok(status(app));
    }
    let endpoint = ENDPOINT
        .and_then(|e| tauri::Url::parse(e.trim()).ok())
        .ok_or_else(|| CommandError::Invalid("güncelleme adresi geçersiz".into()))?;
    let result = async {
        app.updater_builder()
            .endpoints(vec![endpoint])?
            .build()?
            .check()
            .await
    }
    .await;
    match result {
        Ok(update) => {
            *PENDING.lock() = update;
            *LAST_ERROR.lock() = None;
        }
        Err(e) => {
            tracing::warn!("güncelleme denetlenemedi: {e}");
            *LAST_ERROR.lock() = Some(e.to_string());
        }
    }
    crate::update_settings(
        app,
        &json!({ "updates": { "lastCheckUnixS": now_unix_s() } }),
    )?;
    let s = status(app);
    if let Err(e) = app.emit("update://status", &s) {
        tracing::warn!("güncelleme olayı gönderilemedi: {e}");
    }
    Ok(s)
}

/// Bulunan güncellemeyi indirir, kurar ve uygulamayı yeniden başlatır. Yalnızca
/// kullanıcının düğmesiyle çağrılır.
pub async fn install(app: &AppHandle) -> CmdResult<()> {
    let update = PENDING
        .lock()
        .take()
        .ok_or_else(|| CommandError::Invalid("kurulacak güncelleme yok".into()))?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| CommandError::Invalid(format!("güncelleme kurulamadı: {e}")))?;
    app.restart();
}

/// Açılışta, haftalık otomatik denetim zamanı geldiyse arka planda denetler.
pub fn schedule(app: &AppHandle) {
    let s = app.state::<AppState>().settings().updates;
    if !configured() || !due(s.auto_check, s.last_check_unix_s, now_unix_s()) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = check(&app).await {
            tracing::warn!("otomatik güncelleme denetimi başarısız: {e}");
        }
    });
}
