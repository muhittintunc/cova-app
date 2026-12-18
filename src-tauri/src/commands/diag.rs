//! Tanılama paketi ve geri bildirim (Ayarlar > Hakkında).

use cova_core::settings::SCHEMA_VERSION;
use tauri::{AppHandle, Manager, State};

use crate::diagnostics::{self, BundleInfo};
use crate::error::{CmdResult, CommandError};
use crate::state::AppState;

fn os_label(state: &AppState) -> String {
    format!(
        "{} ({})",
        std::env::consts::OS,
        match state.services.mode {
            cova_platform::PlatformMode::Native => "native",
            cova_platform::PlatformMode::Mock => "mock",
        }
    )
}

/// Maskelenmiş ayarlar ve son günlüklerle tek bir `.zip` yazar; yolunu döner.
#[tauri::command]
pub fn diag_export_bundle(app: AppHandle, state: State<'_, AppState>) -> CmdResult<String> {
    let settings = serde_json::to_value(state.settings())
        .map_err(|e| CommandError::Invalid(format!("ayarlar okunamadı: {e}")))?;
    let monitors = app
        .available_monitors()
        .map(|list| {
            list.iter()
                .map(|m| {
                    let s = m.size();
                    let p = m.position();
                    format!(
                        "{}x{} @{} konum({}, {})",
                        s.width,
                        s.height,
                        m.scale_factor(),
                        p.x,
                        p.y
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let tier = format!("{:?}", state.license.lock().tier);
    let info = BundleInfo {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        os: os_label(&state),
        schema_version: SCHEMA_VERSION,
        tier,
        monitors,
    };
    let now = diagnostics::now_secs();
    let bytes = diagnostics::build_bundle(&settings, &info, &diagnostics::log_dir(), now)
        .map_err(CommandError::Invalid)?;
    let dir = diagnostics::bundle_dir(
        app.path().download_dir().ok(),
        app.path().desktop_dir().ok(),
    );
    let path = dir.join(cova_core::diag::bundle_file_name(now));
    cova_core::fsutil::write_atomic(&path, &bytes)
        .map_err(|e| CommandError::Invalid(format!("paket yazılamadı: {}", e.kind())))?;
    tracing::info!(bytes = bytes.len(), "tanılama paketi oluşturuldu");
    diagnostics::reveal(&path);
    Ok(path.display().to_string())
}

/// Derlemede ayarlanmış destek adresini (`COVA_SUPPORT_URL`) açar. `mailto:`
/// ise konu ve gövdeye yalnızca sürüm ve işletim sistemi eklenir; ayar veya
/// günlük gönderilmez. Adres ayarlanmamışsa hiçbir yere gidilmez.
#[tauri::command]
pub fn diag_open_feedback(state: State<'_, AppState>) -> CmdResult<()> {
    let support =
        crate::links::support_url().ok_or(CommandError::License("support_link_missing"))?;
    let target =
        cova_core::links::feedback_target(&support, env!("CARGO_PKG_VERSION"), &os_label(&state));
    crate::links::open(&target)
}
